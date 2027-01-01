//! When somebody begins to speak, pauses, goes on and ends, from the sound alone. The numbers are the ones
//! `pai-voice` has in the product today (`activity.rs`, `coordinator/endpoint.rs`), so both can be compared on the
//! same sound.
//!
//! **Begin:** 60 ms of sure speech, or as much of the softer kind within the last 300 ms, which is kept and comes with
//! it. **End:** after 200 ms of quiet Smart Turn is asked whether the person is done. Its yes ends the line at 400 ms,
//! its no at 1.5 s, and one between at 1.2 s. With no judgement, or too little speech to ask about, 600 ms do. What
//! the mind says of a pause ([`Turn::judged`]) comes before all of these, also that it is asking: for as long as it says so
//! the line waits for the answer (contract 0.377). A mind that says nothing at all holds a pause no longer than the sound
//! does that is least sure, 1.5 s.
use crate::{
    speech::{Said, Speech},
    word::KEPT_US,
};
use pai_msgs::{CallPause, Finished};
use pai_turn_end_wire::{Classifier, Submit, Token};
use std::collections::VecDeque;

/// Samples in a block: 10 ms at 16 kHz.
pub const BLOCK: usize = 160;
pub const BLOCK_US: u64 = 10_000;

/// Kept from before a line, in blocks.
pub(crate) const LEAD: usize = 30;
/// As many are held for who speaks beside the lamp's voice: what is kept of the sound they are heard in.
pub(crate) const KEPT: usize = (KEPT_US / BLOCK_US) as usize;
/// Speech blocks that begin a line.
const BEGINS: u32 = 6;
/// For so long after its last sound the lamp may still be heard, as `pai-voice`'s `clear_after_blocks`.
pub(crate) const AUDIBLE_US: u64 = 30 * BLOCK_US;

/// Quiet blocks after which Smart Turn is asked.
pub(crate) const ASKED_AT: u16 = 20;
/// The same: quiet for so long is a pause.
pub(crate) const PAUSE_US: u64 = ASKED_AT as u64 * BLOCK_US;
/// Speech blocks a line needs for it to be asked at all, and for its yes to end the line early.
const ASKED_OF: u16 = 20;
const EARLY_OF: u16 = 50;
/// Its judgement: this and more is a yes, less than [`NO`] a no.
const YES: f32 = 0.9;
const NO: f32 = 0.5;
/// Quiet blocks that end a line: after its yes, after one between, after its no, and with none.
const YES_ENDS: u16 = 40;
const BETWEEN_ENDS: u16 = 120;
const NO_ENDS: u16 = 150;
const NONE_ENDS: u16 = 60;
/// How many quiet blocks the mind's word is good for that it is asking.
const ASKS_FOR: u16 = (CallPause::LASTS.as_micros() as u64 / BLOCK_US) as u16;
/// The longest line kept, in samples: two minutes. Sound that never pauses goes on as the next line.
const LONGEST: usize = 12_000 * BLOCK;

/// Whether somebody begins to speak in the last 300 ms, by the older detector alone: it has heard enough of them. A soft syllable or a
/// gap between two doesn't begin the count again.
fn speaks(said: impl Iterator<Item = Said>) -> bool {
    said.filter(|said| said.older).count() as u32 >= BEGINS
}

/// Whether it would begin a line by `pai-voice`'s rule too, where soft speech counts only in the last `silent` blocks,
/// those heard with the lamp silent. A line that begins without that is [faint](Turn::faint) until it is surely somebody
/// (#13224).
fn speaks_over_the_lamp(
    said: impl DoubleEndedIterator<Item = Said> + Clone,
    silent: usize,
) -> bool {
    let soft = said.clone().rev().take(silent);
    let speech = soft.filter(|said| said.older).count();
    let sure = said.rev().take_while(|said| said.sure).count();
    speech.max(sure) as u32 >= BEGINS
}

/// What a block of sound changed.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Nobody speaks.
    Quiet,
    /// Somebody began to speak at `spoke_us`. The sound from `at_us` on, a little before that, this block's too.
    Began {
        at_us: u64,
        spoke_us: u64,
        sound: Vec<i16>,
    },
    /// The line goes on, in speech or in a quiet too short to ask about.
    Goes,
    /// Quiet since `since_us`, long enough to be a pause. Once for each pause.
    Pauses { since_us: u64 },
    /// They went on after a pause.
    Resumed,
    /// The line is over; its last speech ended at `spoke_us`.
    Ended { spoke_us: u64 },
}

/// A line that began in the middle of another, and where that one ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Another {
    /// The last speech of the line before ended here, and so many seconds into its sound.
    pub spoke_us: u64,
    pub spoke: f64,
    /// The new line begins here, with this sound so far.
    pub at_us: u64,
    pub sound: Vec<i16>,
    /// They pause since, long enough for it to be a pause.
    pub pauses_since_us: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Judged {
    /// Not asked in this pause.
    Not,
    Asked(Token),
    Heard(f32),
    /// It can't judge this pause.
    Cannot,
}

/// What the mind says of this pause.
#[derive(Clone, Copy)]
enum Asked {
    /// Not asked, or it can't say: how it sounded decides.
    Nobody,
    /// No answer yet: it is waited for until there are so many quiet blocks.
    Waits(u16),
    No,
    Yes,
}

struct Open {
    /// When its sound begins.
    from_us: u64,
    sound: Vec<i16>,
    /// Which of its blocks are speech.
    speaks: Vec<bool>,
    /// It began by the sound beside the lamp's voice, as `mic2/audio` had too little: by that it goes on as well, or a sentence would be cut in
    /// pieces of 0.6 s. Any other line goes on by `mic2/audio` alone: what is left of the lamp's voice would hold it open.
    beside: bool,
    speech: u16,
    quiet: u16,
    /// The pause they are in was told.
    paused: bool,
    spoke_us: u64,
    judged: Judged,
    asked: Asked,
}

/// Whether how a pause sounded is still to come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sounding {
    Due,
    Ready,
    Never(&'static str),
}

/// One microphone's turns.
pub struct Turn {
    speech: Speech,
    judge: Box<dyn Classifier>,
    before: VecDeque<(u64, [i16; BLOCK], Said)>,
    /// Since when somebody speaks beside the lamp's voice, for the next block alone ([`Turn::speaks_since`]).
    since_us: Option<u64>,
    /// That block is speech by that sound.
    beside: bool,
    open: Option<Open>,
    /// How much of the newest line's sound had come by its last speech.
    spoke: usize,
    /// The pause that ended the newest line, where how it sounded was known: the answer itself may have ended it.
    judged: Option<u64>,
    utterance: u64,
    generation: u64,
    /// Whether the next block is heard with the lamp audible ([`Turn::lamp_audible`]).
    audible: bool,
    /// Blocks heard with the lamp silent, up to the newest.
    silent: usize,
    /// Of the newest line: it began while the lamp was audible, and nothing in it is surely somebody yet.
    faint: bool,
    /// Blocks in a row, up to the newest, that are surely speech. Counted while a line is open.
    sure: u32,
}

impl Turn {
    pub fn new(judge: Box<dyn Classifier>, speech: Speech) -> Self {
        Self {
            speech,
            judge,
            before: VecDeque::with_capacity(KEPT),
            since_us: None,
            beside: false,
            open: None,
            spoke: 0,
            judged: None,
            utterance: 0,
            generation: 0,
            audible: false,
            silent: LEAD,
            faint: false,
            sure: 0,
        }
    }

    /// Whether the next block is heard with the lamp audible: its sound may still reach the microphone, or the voice
    /// has an answer in hand, sounding or standing still. Only for the next block; unsaid, it was silent.
    pub fn lamp_audible(&mut self, audible: bool) {
        self.audible = audible;
    }

    /// Whether the newest line began while the lamp was audible, and so far nothing in it is as sure to be a person as
    /// [`BEGINS`] blocks in a row scored [`SURE`]: it may be what is left of the lamp's voice (contract 0.616). The line is
    /// a line like any; whoever stands still for one can wait for its words.
    pub fn faint(&self) -> bool {
        self.faint
    }

    /// Since when somebody speaks beside the lamp's voice by the sound that keeps them, as the next block is heard: a line that begins has its
    /// sound from there on, as far as that is kept.
    pub fn speaks_since(&mut self, since_us: Option<u64>) {
        self.since_us = since_us;
    }

    /// Whether the next block is speech by that sound. It counts for a line's beginning as `mic2/audio`'s own does, and as little where the
    /// block is the lamp's own; and a line that began so goes on by it. Of 280 "Stop" over its voice 171 open a line by either, 139 by that one, and the lamp's own voice 7 for 5
    /// in 18 minutes (Sounds on #13392, 1 Jan).
    pub fn speaks_beside(&mut self, beside: bool) {
        self.beside = beside;
    }

    /// Whether a line is open.
    pub fn open(&self) -> bool {
        self.open.is_some()
    }

    /// Where the newest line's last speech ended in its sound, in seconds; still told once the line is over.
    pub fn spoke(&self) -> f64 {
        (self.spoke / BLOCK) as f64 * BLOCK_US as f64 / 1e6
    }

    /// Up to when it is decided whose sound it was, heard until `heard_us`: a line that is noticed next begins with what
    /// was before it.
    pub fn decided_us(&self, heard_us: u64) -> u64 {
        match self.before.front() {
            Some((at_us, ..)) if self.open.is_none() => {
                let lead = self.before.len().saturating_sub(LEAD);
                self.before.get(lead).map_or(*at_us, |(at_us, ..)| *at_us)
            }
            _ => heard_us,
        }
    }

    /// What was spoken of the open line's sound, `most` samples of it at most: its speech, with what lies in between where nobody
    /// paused. A soft syllable or a breath scores as no speech, and is the voice's as well: of somebody across a room more than half
    /// of a line was cut out as such, and too little was left to know them by. A line that a noise began, or that stays open
    /// while somebody thinks, holds seconds in which nobody speaks: those are the room's, and of nobody's voice.
    pub fn spoken(&self, most: usize) -> Vec<i16> {
        let Some(open) = &self.open else {
            return Vec::new();
        };
        let (mut spoken, mut between) = (Vec::new(), Vec::new());
        for (block, speaks) in open.sound.chunks_exact(BLOCK).zip(&open.speaks) {
            if spoken.len() >= most {
                break;
            }
            between.extend_from_slice(block);
            if *speaks {
                let paused = between.len() > usize::from(ASKED_AT) * BLOCK;
                if paused || spoken.is_empty() {
                    between.clear();
                    spoken.extend_from_slice(block);
                } else {
                    spoken.append(&mut between);
                }
            }
        }
        spoken.truncate(most.div_ceil(BLOCK).saturating_mul(BLOCK));
        spoken
    }

    /// Whether anybody spoke in the open line before `at_us`.
    pub fn spoke_before(&self, at_us: u64) -> bool {
        self.open.as_ref().is_some_and(|open| {
            let before = (at_us.saturating_sub(open.from_us) / BLOCK_US) as usize;
            open.speaks.iter().take(before).any(|speaks| *speaks)
        })
    }

    /// For how long somebody spoke in the open line between the two. Only speech that would hold a line counts: of things put down on
    /// the desk, however many, there is never as much together.
    pub fn spoken_us(&self, from_us: u64, to_us: u64) -> u64 {
        let Some(open) = &self.open else {
            return 0;
        };
        let block = |at_us: u64| (at_us.saturating_sub(open.from_us) / BLOCK_US) as usize;
        let to = block(to_us).min(open.speaks.len());
        let since = &open.speaks[block(from_us).min(to)..to];
        let mut holds = vec![false; since.len()];
        for (at, together) in since.windows(LEAD.min(since.len()).max(1)).enumerate() {
            if together.iter().filter(|speaks| **speaks).count() as u32 >= BEGINS {
                holds[at..at + together.len()].fill(true);
            }
        }
        let speech = since
            .iter()
            .zip(holds)
            .filter(|(speaks, holds)| **speaks && *holds);
        speech.count() as u64 * BLOCK_US
    }

    /// Since when the open line's sound is kept.
    pub fn from_us(&self) -> Option<u64> {
        self.open.as_ref().map(|open| open.from_us)
    }

    /// The open line's sound so far.
    pub fn sound(&self) -> &[i16] {
        self.open.as_ref().map_or(&[], |open| &open.sound)
    }

    /// The next block, heard from `at_us` on. `own`: whether what is left in it is the lamp's own sound, where that is
    /// known (`mic2/audio`, contract 0.266). Its own speech is nobody's: it begins no line and keeps none open. Of what
    /// isn't known whose it is, it isn't known that anybody spoke: that begins no line either, but one that is open
    /// goes on by it, as whoever speaks in it may still do so.
    pub fn hear(&mut self, at_us: u64, block: &[i16; BLOCK], own: Option<bool>) -> Step {
        let mut said = self.speech.of(block);
        let beside = std::mem::take(&mut self.beside);
        let by_it = self.open.as_ref().is_none_or(|open| open.beside);
        said.older |= beside && by_it;
        said.goes_on |= beside && by_it && own == Some(false);
        let nobodys = own == Some(true) || own.is_none() && self.open.is_none();
        let said = if nobodys { Said::default() } else { said };
        self.said(at_us, block, said)
    }

    /// Before the block heard from `at_us` on: the lamp itself sounded until `lamp_us`, in a line that a voice goes on with
    /// beside its words (`TurnState::GoesOn`). Whoever takes the lamp's voice out takes a softer one with it at times: a radio
    /// that never pauses was gone for half a second (on the virtual lamp, 26 Dec). So hearing none of theirs until then is no
    /// pause, and quiet counts from there on.
    pub fn lamp_sounded(&mut self, at_us: u64, lamp_us: u64) {
        if let Some(open) = self.open.as_mut() {
            let since = at_us.saturating_sub(lamp_us) / BLOCK_US;
            open.quiet = open.quiet.min(u16::try_from(since).unwrap_or(u16::MAX));
        }
    }

    /// Whether they have finished is asked of the mind, for the pause after `until_us`. Until it says
    /// something, be it that it is asking, the line stays open for as long as it does at most by its sound.
    pub fn ask(&mut self, until_us: u64) {
        if let Some(open) = self.in_pause(until_us) {
            open.asked = Asked::Waits(NO_ENDS);
        }
    }

    /// The answer about the pause after `until_us`. Finished: the line ends with the next block. Not finished: it stays
    /// open. Nobody can say: how it sounded decides. A later answer about the same pause takes the place of each, and
    /// one about any other says nothing.
    pub fn judged(&mut self, until_us: u64, finished: Finished) {
        if let Some(open) = self.in_pause(until_us) {
            open.asked = match (finished, open.asked) {
                (Finished::Yes, _) => Asked::Yes,
                (Finished::No, _) => Asked::No,
                (Finished::NotKnown, _) => Asked::Nobody,
                (Finished::Asked, Asked::Waits(_)) => {
                    Asked::Waits(open.quiet.saturating_add(ASKS_FOR))
                }
                // It has said something of this pause already.
                (Finished::Asked, said) => said,
            };
        }
    }

    /// How sure the ear is, by the sound alone, that they had finished at the pause since `until_us`, in hundredths. None while
    /// it is still asked, and where it can't say.
    pub fn sounded_finished(&self, until_us: u64) -> Option<u8> {
        let open = self.open.as_ref()?;
        match open.judged {
            Judged::Heard(done) if open.quiet > 0 && open.spoke_us == until_us => {
                Some((done.clamp(0.0, 1.0) * 100.0).round() as u8)
            }
            _ => None,
        }
    }

    /// What became of how the pause since `until_us` sounded, for whoever was told it without.
    pub fn sounding(&self, until_us: u64) -> Sounding {
        let Some(open) = &self.open else {
            return match self.judged {
                Some(of_us) if of_us == until_us => Sounding::Ready,
                _ => Sounding::Never("the line ended first"),
            };
        };
        if open.spoke_us != until_us || open.quiet == 0 {
            return Sounding::Never("they went on");
        }
        match open.judged {
            Judged::Heard(_) => Sounding::Ready,
            Judged::Cannot => Sounding::Never("it can't say"),
            Judged::Not if open.speech < ASKED_OF => Sounding::Never("too little speech"),
            Judged::Not | Judged::Asked(_) => Sounding::Due,
        }
    }

    /// The open line is for nobody who judges it: how it sounds ends it.
    pub fn asks_nobody(&mut self) {
        if let Some(open) = &mut self.open {
            open.asked = Asked::Nobody;
        }
    }

    /// The open line, if nobody has spoken in it since `until_us`.
    fn in_pause(&mut self, until_us: u64) -> Option<&mut Open> {
        (self.open.as_mut()).filter(|open| open.quiet > 0 && open.spoke_us == until_us)
    }

    /// Somebody else began to speak at `at_us`, in the middle of the open line: it was over there, and the rest is the open
    /// line now. None if nobody has spoken since, or nobody had before.
    pub fn another(&mut self, at_us: u64) -> Option<Another> {
        let open = self.open.as_mut()?;
        let first = (at_us.checked_sub(open.from_us)? / BLOCK_US) as usize;
        let (before, since) = open.speaks.split_at_checked(first)?;
        let spoke = 1 + before.iter().rposition(|speaks| *speaks)?;
        let speech = since.iter().filter(|speaks| **speaks).count();
        if speech == 0 {
            return None;
        }
        let over = Another {
            spoke_us: open.from_us + spoke as u64 * BLOCK_US,
            spoke: (spoke as u64 * BLOCK_US) as f64 / 1e6,
            at_us: open.from_us + first as u64 * BLOCK_US,
            pauses_since_us: (open.quiet >= ASKED_AT).then_some(open.spoke_us),
            sound: open.sound.split_off(first * BLOCK),
        };
        open.speaks.drain(..first);
        open.sound.clone_from(&over.sound);
        open.from_us = over.at_us;
        // Somebody else: nobody waits for words to know that.
        self.faint = false;
        open.speech = u16::try_from(speech).unwrap_or(u16::MAX);
        open.asked = Asked::Nobody;
        // What was asked of the pause was of both.
        open.judged = Judged::Not;
        self.judge.cancel();
        self.utterance += 1;
        let spoke = open.speaks.iter().rposition(|speaks| *speaks);
        self.spoke = spoke.map_or(0, |last| (last + 1) * BLOCK);
        Some(over)
    }

    /// The senses shut, or sound was lost: nothing heard before counts any more. When the open line's last speech
    /// ended, if one was open.
    pub fn forget(&mut self) -> Option<u64> {
        self.judge.cancel();
        self.before.clear();
        self.speech.forget();
        self.open.take().map(|open| open.spoke_us)
    }

    fn said(&mut self, at_us: u64, block: &[i16; BLOCK], said: Said) -> Step {
        self.silent = if std::mem::take(&mut self.audible) {
            0
        } else {
            (self.silent + 1).min(LEAD)
        };
        if self.open.is_some() {
            self.goes(at_us, block, said)
        } else {
            self.waits(at_us, block, said)
        }
    }

    fn waits(&mut self, at_us: u64, block: &[i16; BLOCK], said: Said) -> Step {
        let since_us = self.since_us.take();
        if self.before.len() == KEPT {
            self.before.pop_front();
        }
        self.before.push_back((at_us, *block, said));
        let lead = self.before.len().saturating_sub(LEAD);
        let said = self.before.range(lead..).map(|(_, _, said)| *said);
        if !speaks(said.clone()) {
            return Step::Quiet;
        }
        self.faint = !speaks_over_the_lamp(said.clone(), self.silent);
        self.sure = said.clone().rev().take_while(|said| said.sure).count() as u32;
        let by_audio = speaks(said.clone().map(|said| Said {
            older: said.in_audio,
            ..said
        }));
        let speaks: Vec<bool> = said.map(|said| said.older).collect();
        let speech = speaks.iter().filter(|speaks| **speaks).count();
        self.utterance += 1;
        let first = self.before.range(lead..).find(|(_, _, said)| said.older);
        let first_us = first.map_or(at_us, |(at_us, ..)| *at_us);
        // Who has spoken beside the lamp's voice for longer has their sound from there on, with as much before it as any line. What was speech
        // is counted from the lead on: before that it was taken for the lamp's own.
        let from = since_us.map_or(lead, |since_us| {
            let since = (self.before).partition_point(|(at_us, ..)| *at_us < since_us);
            lead.min(since.saturating_sub(LEAD - BEGINS as usize))
        });
        self.before.drain(..from);
        let speaks = [vec![false; lead - from], speaks].concat();
        let began_us = self.before.front().map_or(at_us, |(at_us, ..)| *at_us);
        let sound: Vec<i16> = (self.before.drain(..))
            .flat_map(|(_, block, _)| block)
            .collect();
        self.spoke = sound.len();
        self.open = Some(Open {
            from_us: began_us,
            sound: sound.clone(),
            speaks,
            beside: !by_audio,
            speech: speech as u16,
            quiet: 0,
            paused: false,
            spoke_us: at_us + BLOCK_US,
            judged: Judged::Not,
            asked: Asked::Nobody,
        });
        Step::Began {
            at_us: began_us,
            spoke_us: first_us,
            sound,
        }
    }

    fn goes(&mut self, at_us: u64, block: &[i16; BLOCK], said: Said) -> Step {
        let Some(open) = self.open.as_mut() else {
            return Step::Quiet;
        };
        open.sound.extend_from_slice(block);
        self.sure = if said.sure { self.sure + 1 } else { 0 };
        self.faint &= self.sure < BEGINS;
        let speaks = said.goes_on;
        open.speaks.push(speaks);
        while let Some(outcome) = self.judge.poll() {
            if open.judged == Judged::Asked(outcome.token) {
                open.judged = (outcome.result)
                    .map_or(Judged::Cannot, |verdict| Judged::Heard(verdict.probability));
            }
        }
        if speaks {
            let paused = std::mem::take(&mut open.paused);
            open.speech = open.speech.saturating_add(1);
            open.quiet = 0;
            open.spoke_us = at_us + BLOCK_US;
            self.spoke = open.sound.len();
            open.asked = Asked::Nobody;
            if open.judged != Judged::Not {
                open.judged = Judged::Not;
                self.judge.cancel();
            }
            if open.sound.len() < LONGEST {
                return if paused { Step::Resumed } else { Step::Goes };
            }
        }
        let longest = open.sound.len() >= LONGEST;
        if !longest {
            open.quiet = open.quiet.saturating_add(1);
        }
        if open.quiet >= ASKED_AT && open.speech >= ASKED_OF && open.judged == Judged::Not {
            self.generation += 1;
            let token = Token {
                utterance: self.utterance,
                generation: self.generation,
                check: 0,
            };
            open.judged = match self.judge.submit(token, &open.sound) {
                Submit::Accepted => Judged::Asked(token),
                // Asked again with the next block.
                Submit::Busy => Judged::Not,
                Submit::Unavailable => Judged::Cannot,
            };
        }
        let ends_at = match open.judged {
            Judged::Heard(done) if done >= YES && open.speech >= EARLY_OF => YES_ENDS,
            Judged::Heard(done) if done >= YES => NONE_ENDS,
            Judged::Heard(done) if done >= NO => BETWEEN_ENDS,
            Judged::Heard(_) => NO_ENDS,
            _ => NONE_ENDS,
        };
        let over = match open.asked {
            Asked::Nobody => open.quiet >= ends_at,
            Asked::Waits(until) => open.quiet >= until,
            Asked::No => false,
            Asked::Yes => true,
        };
        if over || longest {
            let spoke_us = open.spoke_us;
            self.judged = matches!(open.judged, Judged::Heard(_)).then_some(spoke_us);
            self.judge.cancel();
            self.open = None;
            return Step::Ended { spoke_us };
        }
        if open.quiet == ASKED_AT && !open.paused {
            open.paused = true;
            return Step::Pauses {
                since_us: open.spoke_us,
            };
        }
        Step::Goes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_turn_end_wire::{Availability, Outcome, Verdict};
    use std::sync::{Arc, Mutex};

    /// Answers each ask at once with what it was given, or can't.
    #[derive(Clone, Default)]
    struct Judge(Arc<Mutex<Answers>>);

    #[derive(Default)]
    struct Answers {
        done: Option<f32>,
        asked: Option<Token>,
        asks: usize,
    }

    impl Classifier for Judge {
        fn submit(&mut self, token: Token, _: &[i16]) -> Submit {
            let mut judge = self.0.lock().unwrap();
            judge.asks += 1;
            if judge.done.is_none() {
                return Submit::Unavailable;
            }
            judge.asked = Some(token);
            Submit::Accepted
        }
        fn poll(&mut self) -> Option<Outcome> {
            let mut judge = self.0.lock().unwrap();
            let token = judge.asked.take()?;
            let probability = judge.done?;
            Some(Outcome {
                token,
                worker: 1,
                request: 1,
                result: Ok(Verdict {
                    probability,
                    ..Verdict::default()
                }),
            })
        }
        fn availability(&self) -> Availability {
            Availability::Ready
        }
        fn cancel(&mut self) {
            self.0.lock().unwrap().asked = None;
        }
    }

    struct Heard {
        turn: Turn,
        judge: Judge,
        at: u64,
    }

    impl Heard {
        fn new(done: Option<f32>) -> Self {
            let judge = Judge::default();
            judge.0.lock().unwrap().done = done;
            Self {
                turn: Turn::new(Box::new(judge.clone()), Speech::older()),
                judge,
                at: 0,
            }
        }

        /// `blocks` of sound scored `score`: the steps that aren't `Quiet` or `Goes`, with the block each came at.
        fn hears(&mut self, blocks: usize, score: f32) -> Vec<(usize, Step)> {
            let mut steps = Vec::new();
            for block in 1..=blocks {
                let said = Said {
                    sure: score >= 0.8,
                    ..Said::by_all(score >= 0.35)
                };
                let step = self.turn.said(self.at * BLOCK_US, &[1; BLOCK], said);
                self.at += 1;
                if !matches!(step, Step::Quiet | Step::Goes) {
                    steps.push((block, step));
                }
            }
            steps
        }

        /// Speaks for a second, then is quiet: after how many quiet blocks the line ends.
        fn ends_after(&mut self, speech: usize) -> usize {
            assert_eq!(self.hears(speech, 0.9).len(), 1);
            let steps = self.hears(400, 0.0);
            let Some((at, Step::Ended { .. })) = steps.last() else {
                panic!("{steps:?}")
            };
            *at
        }
    }

    /// Music is a voice to the older detector alone: it begins a line, and doesn't keep one open. What Silero alone hears does neither.
    #[test]
    fn a_line_begins_by_the_older_detector_and_goes_on_where_both_hear_somebody() {
        let music = Said {
            older: true,
            ..Said::default()
        };
        let silero_alone = Said::default();
        let mut room = Heard::new(Some(1.0));
        let mut of = |blocks: usize, said: Said| {
            let mut steps = Vec::new();
            for _ in 0..blocks {
                steps.push(room.turn.said(room.at * BLOCK_US, &[1; BLOCK], said));
                room.at += 1;
            }
            steps
        };
        let began = |steps: &[Step]| steps.iter().any(|step| matches!(step, Step::Began { .. }));
        let ended = |steps: &[Step]| steps.iter().any(|step| matches!(step, Step::Ended { .. }));
        assert!(!began(&of(200, silero_alone)));
        assert!(
            began(&of(BEGINS as usize, music)),
            "the older one begins it"
        );
        of(50, Said::by_all(true));
        assert!(
            ended(&of(200, music)),
            "they have finished, and music goes on"
        );
    }

    #[test]
    fn a_yes_that_comes_late_and_ends_the_line_was_there() {
        let mut heard = Heard::new(Some(0.99));
        heard.hears(100, 0.9);
        // Asked after 200 ms of quiet, it answers 250 ms later.
        heard.hears(20, 0.0);
        let until_us = (heard.at - 20) * BLOCK_US;
        let token = heard.judge.0.lock().unwrap().asked.take();
        heard.hears(25, 0.0);
        assert_eq!(heard.turn.sounding(until_us), Sounding::Due);
        heard.judge.0.lock().unwrap().asked = token;
        let steps = heard.hears(1, 0.0);
        assert!(matches!(steps[..], [(1, Step::Ended { .. })]), "{steps:?}");
        assert_eq!(heard.turn.sounding(until_us), Sounding::Ready);
    }

    #[test]
    fn what_became_of_how_a_pause_sounded_is_known() {
        let mut heard = Heard::new(Some(0.99));
        assert_eq!(heard.hears(100, 0.9).len(), 1);
        heard.hears(10, 0.0);
        let until_us = (heard.at - 10) * BLOCK_US;
        assert_eq!(heard.turn.sounding(until_us), Sounding::Due);
        heard.hears(12, 0.0);
        assert_eq!(heard.turn.sounding(until_us), Sounding::Ready);
        heard.hears(1, 0.9);
        let went_on = Sounding::Never("they went on");
        assert_eq!(heard.turn.sounding(until_us), went_on);
        heard.hears(400, 0.0);
        let ended = Sounding::Never("the line ended first");
        assert_eq!(heard.turn.sounding(until_us), ended);

        let mut short = Heard::new(Some(0.99));
        short.hears(10, 0.9);
        short.hears(5, 0.0);
        let until_us = (short.at - 5) * BLOCK_US;
        let little = Sounding::Never("too little speech");
        assert_eq!(short.turn.sounding(until_us), little);
    }

    #[test]
    fn a_line_begins_with_the_sound_before_it_and_a_knock_begins_none() {
        let mut heard = Heard::new(None);
        assert_eq!(heard.hears(100, 0.0), []);
        assert_eq!(heard.hears(5, 0.9), []);
        assert_eq!(heard.hears(100, 0.0), []);
        let steps = heard.hears(6, 0.9);
        let [
            (
                6,
                Step::Began {
                    at_us,
                    spoke_us,
                    sound,
                },
            ),
        ] = &steps[..]
        else {
            panic!("{steps:?}")
        };
        // 300 ms, the sixth speech block's own 10 ms among them.
        assert_eq!(*at_us, (heard.at - 30) * BLOCK_US);
        assert_eq!(*spoke_us, (heard.at - 6) * BLOCK_US);
        assert_eq!(sound.len(), 30 * BLOCK);
        assert_eq!(heard.turn.sound().len(), 30 * BLOCK);
    }

    /// A radio talks, and somebody speaks into it: theirs is a line of its own, which ends as any other.
    #[test]
    fn one_who_speaks_into_an_open_line_begins_another() {
        let mut heard = Heard::new(None);
        heard.hears(400, 0.9);
        heard.hears(10, 0.0);
        heard.hears(100, 0.9);
        let another = heard.turn.another(410 * BLOCK_US).unwrap();
        assert_eq!(
            (another.spoke_us, another.at_us, another.pauses_since_us),
            (400 * BLOCK_US, 410 * BLOCK_US, None)
        );
        assert!((another.spoke - 4.0).abs() < 1e-9, "{}", another.spoke);
        assert_eq!(another.sound.len(), 100 * BLOCK);
        assert_eq!(heard.turn.sound(), another.sound);
        assert_eq!(heard.turn.spoken(usize::MAX).len(), 100 * BLOCK);
        let steps = heard.hears(60, 0.0);
        let since_us = 510 * BLOCK_US;
        assert_eq!(
            steps,
            [
                (20, Step::Pauses { since_us }),
                (60, Step::Ended { spoke_us: since_us })
            ]
        );
        assert_eq!(heard.turn.another(500 * BLOCK_US), None, "no line is open");
    }

    /// Somebody has spoken beside the lamp's voice for a second as their line begins: it has their sound from there on, and is dated and counted as
    /// it always was. Nothing else of it is another, and no line begins by it.
    #[test]
    fn who_spoke_beside_the_lamps_voice_has_their_beginning() {
        let begun = |since: Option<u64>| {
            let mut heard = Heard::new(None);
            heard.turn.speaks_since(since.map(|block| block * BLOCK_US));
            assert_eq!(heard.hears(200, 0.0), [], "it begins none");
            heard.turn.speaks_since(since.map(|block| block * BLOCK_US));
            heard.hears(5, 0.9);
            heard.turn.speaks_since(since.map(|block| block * BLOCK_US));
            let mut steps = heard.hears(1, 0.9);
            let Some((
                _,
                Step::Began {
                    at_us,
                    spoke_us,
                    sound,
                },
            )) = steps.pop()
            else {
                panic!("no line: {steps:?}");
            };
            assert_eq!(spoke_us, 200 * BLOCK_US, "dated as ever");
            assert_eq!(sound.len() / BLOCK, (206 - at_us / BLOCK_US) as usize);
            assert_eq!(heard.turn.spoken(usize::MAX).len(), 6 * BLOCK);
            at_us / BLOCK_US
        };
        assert_eq!(begun(None), 176);
        assert_eq!(begun(Some(199)), 175);
        assert_eq!(begun(Some(100)), 76);
        assert_eq!(begun(Some(0)), 0);
        // Nothing of the line before is in it.
        let mut heard = Heard::new(None);
        heard.hears(100, 0.9);
        assert!(!heard.hears(60, 0.0).is_empty());
        heard.hears(20, 0.0);
        heard.hears(5, 0.9);
        heard.turn.speaks_since(Some(50 * BLOCK_US));
        let steps = heard.hears(1, 0.9);
        assert!(
            matches!(&steps[..], [(1, Step::Began { at_us, .. })] if *at_us >= 160 * BLOCK_US),
            "{steps:?}"
        );
    }

    /// Speech that only the sound beside the lamp's voice has begins a line, too, and none where the block is the lamp's own or nobody knows whose
    /// it is. That line goes on by it, and ends as it does. One that began by `mic2/audio` isn't held open by it.
    #[test]
    fn speech_heard_beside_the_lamps_voice_alone_begins_a_line() {
        let hears = |heard: &mut Heard, block: u64, loud: i16, beside: bool, own| {
            heard.turn.speaks_beside(beside);
            heard.turn.hear(block * BLOCK_US, &[loud; BLOCK], own)
        };
        let ends = |heard: &mut Heard, from: u64, beside: u64| {
            (from..from + 300).find(|block| {
                let beside = *block < beside;
                matches!(
                    hears(heard, *block, 0, beside, Some(false)),
                    Step::Ended { .. }
                )
            })
        };
        for (own, begins) in [(Some(false), true), (Some(true), false), (None, false)] {
            let mut heard = Heard::new(None);
            let began = (0..6).find(|block| {
                matches!(hears(&mut heard, *block, 0, true, own), Step::Began { .. })
            });
            assert_eq!(began, begins.then_some(5), "{own:?}");
        }
        // While the lamp is audible it's faint: nobody stands still for it before a word is read.
        let mut heard = Heard::new(None);
        for block in 0..6 {
            heard.turn.lamp_audible(true);
            hears(&mut heard, block, 0, true, Some(false));
        }
        assert!(heard.turn.open() && heard.turn.faint());
        let mut heard = Heard::new(None);
        (0..6).for_each(|block| drop(hears(&mut heard, block, 0, true, Some(false))));
        assert_eq!(ends(&mut heard, 6, 150), Some(209), "0.6 s behind it");
        let mut heard = Heard::new(None);
        (0..100).for_each(|block| drop(hears(&mut heard, block, 1, true, Some(false))));
        assert_eq!(ends(&mut heard, 100, 400), Some(159), "by its own sound");
    }

    /// Things put down on the desk behind somebody's last word are nobody who speaks on, however many: they are too little together to
    /// begin a line, and so for a line of its own (Arena on #13038, 28 Dec).
    #[test]
    fn knocks_are_nobody_who_speaks() {
        for (gap, spoke) in [(24, 6), (25, 0), (40, 0)] {
            let mut heard = Heard::new(None);
            heard.hears(100, 0.9);
            heard.hears(20, 0.0);
            let mut alone = Heard::new(None);
            for heard in [&mut heard, &mut alone] {
                heard.hears(3, 0.9);
                heard.hears(gap, 0.0);
                heard.hears(3, 0.9);
            }
            let spoken = |from: u64, to: u64| {
                heard.turn.spoken_us(from * BLOCK_US, to * BLOCK_US) / BLOCK_US
            };
            assert_eq!(spoken(110, 400), spoke, "{gap}");
            assert_eq!(alone.turn.open(), spoke > 0, "{gap}");
            assert_eq!((spoken(0, 100), spoken(300, 400)), (100, 0));
        }
    }

    /// Over the lamp's voice, or with an answer in hand, soft speech still begins a line, and the line is faint until 60 ms
    /// in a row in it are surely speech. A sure one isn't, nor a soft one once the lamp has been silent for as long as it
    /// takes (#13224).
    #[test]
    fn a_line_begun_softly_over_the_lamps_voice_is_faint() {
        let audible = |heard: &mut Heard, blocks: usize, score: f32| {
            (0..blocks)
                .flat_map(|_| {
                    heard.turn.lamp_audible(true);
                    heard.hears(1, score)
                })
                .collect::<Vec<_>>()
        };
        // Soft over its voice: a line as ever, and faint until they speak up.
        let mut soft = Heard::new(None);
        assert!(matches!(
            audible(&mut soft, 6, 0.5)[..],
            [(1, Step::Began { .. })]
        ));
        assert!(soft.turn.faint());
        for _ in 0..3 {
            audible(&mut soft, 5, 0.9);
            audible(&mut soft, 1, 0.5);
        }
        assert!(soft.turn.faint(), "never 60 ms in a row");
        audible(&mut soft, 5, 0.9);
        assert!(soft.turn.faint());
        audible(&mut soft, 1, 0.9);
        assert!(!soft.turn.faint(), "they spoke up");
        audible(&mut soft, 3, 0.4);
        assert!(!soft.turn.faint(), "and it stays so");
        // Sure speech over its voice, a person's or a "stop".
        let mut sure = Heard::new(None);
        audible(&mut sure, 6, 0.9);
        assert!(sure.turn.open() && !sure.turn.faint());
        // The same soft sound with the lamp silent, from the first or once it has been.
        let mut alone = Heard::new(None);
        alone.hears(6, 0.5);
        assert!(alone.turn.open() && !alone.turn.faint());
        let mut after = Heard::new(None);
        audible(&mut after, 1, 0.0);
        after.hears(6, 0.5);
        assert!(after.turn.open() && !after.turn.faint());
    }

    /// A knock begins the line, the mind holds it open, and the voice comes three seconds later.
    #[test]
    fn what_was_spoken_is_speech_alone() {
        let mut heard = Heard::new(None);
        heard.hears(100, 0.0);
        heard.hears(10, 0.9);
        heard.hears(20, 0.0);
        heard.turn.judged(110 * BLOCK_US, Finished::No);
        heard.hears(280, 0.0);
        assert_eq!(heard.turn.spoken(usize::MAX).len(), 10 * BLOCK);
        heard.hears(50, 0.9);
        assert_eq!(heard.turn.spoken(usize::MAX).len(), 60 * BLOCK);
        assert_eq!(heard.turn.spoken(20 * BLOCK).len(), 20 * BLOCK);
        assert!(heard.turn.sound().len() > 360 * BLOCK);
    }

    /// Somebody across the room: of each syllable only the loud part scores as speech. What lies between is theirs, a pause isn't.
    #[test]
    fn what_lies_between_two_syllables_is_the_voices_too() {
        let mut heard = Heard::new(None);
        for _ in 0..4 {
            heard.hears(6, 0.9);
            heard.hears(19, 0.0);
        }
        assert_eq!(heard.turn.spoken(usize::MAX).len(), (3 * 25 + 6) * BLOCK);
        heard.hears(1, 0.0);
        heard.hears(6, 0.9);
        assert_eq!(heard.turn.spoken(usize::MAX).len(), (3 * 25 + 12) * BLOCK);
        assert_eq!(heard.turn.spoken(10 * BLOCK).len(), 10 * BLOCK);
    }

    /// Heard late, in the pause after it. With nobody before it or after it, there are no two lines.
    #[test]
    fn another_line_may_pause_already_and_needs_speech_on_both_sides() {
        let mut heard = Heard::new(Some(0.2));
        heard.hears(200, 0.9);
        let asks = heard.judge.0.lock().unwrap().asks;
        heard.hears(30, 0.0);
        assert_eq!(heard.turn.another(0), None);
        assert_eq!(heard.turn.another(210 * BLOCK_US), None);
        assert_eq!(heard.judge.0.lock().unwrap().asks, asks + 1);
        let another = heard.turn.another(100 * BLOCK_US).unwrap();
        assert_eq!(another.pauses_since_us, Some(200 * BLOCK_US));
        heard.hears(1, 0.0);
        let asked = heard.judge.0.lock().unwrap().asks;
        assert_eq!(asked, asks + 2, "of its own sound alone");
    }

    /// A radio beside the lamp's own words is lost in them. Quiet counts from the lamp's last sound on, however many phrases
    /// it says, and also where it is told a little late that it sounded.
    #[test]
    fn under_the_lamps_own_words_nobody_can_hear_that_a_voice_beside_them_paused() {
        for late in [0, 30] {
            let mut heard = Heard::new(None);
            assert!(matches!(
                heard.hears(30, 0.9)[..],
                [(6, Step::Began { .. })]
            ));
            let mut sounded_us = 0;
            let mut steps = Vec::new();
            for _phrase in 0..5 {
                for (blocks, sounds) in [(100, true), (30, false)] {
                    for _ in 0..blocks {
                        let at_us = heard.at * BLOCK_US;
                        let now_us = at_us + BLOCK_US;
                        if sounds {
                            sounded_us = now_us;
                        }
                        let told_us = sounded_us.min(now_us.saturating_sub(late * BLOCK_US));
                        heard.turn.lamp_sounded(at_us, told_us);
                        steps.extend(heard.hears(1, 0.0));
                    }
                }
            }
            // One pause of theirs, told once.
            assert!(matches!(steps[..], [(1, Step::Pauses { .. })]), "{steps:?}");
            assert!(heard.turn.open());
            // Heard through the lamp's words, it goes on.
            assert!(matches!(heard.hears(5, 0.9)[..], [(1, Step::Resumed)]));
            // Not heard once the lamp is silent either, it has stopped.
            assert!(matches!(
                heard.hears(60, 0.0)[..],
                [(20, Step::Pauses { .. }), (60, Step::Ended { .. })]
            ));
        }
    }

    /// The lamp's first words, before anybody can tell them from a person's, begin no line. A line that a person began
    /// goes on through such sound, and only the lamp's own ends it.
    #[test]
    fn sound_that_may_be_anybodys_begins_no_line_and_keeps_one_open() {
        let mut heard = Heard::new(None);
        let mut speech = |blocks: usize, own| -> Vec<Step> {
            let steps = (0..blocks).map(|_| {
                heard.at += 1;
                heard.turn.hear(heard.at * BLOCK_US, &[1; BLOCK], own)
            });
            let told = |step: &Step| !matches!(step, Step::Quiet | Step::Goes);
            steps.filter(told).collect()
        };
        assert_eq!(speech(200, None), []);
        assert!(matches!(speech(10, Some(false))[..], [Step::Began { .. }]));
        assert_eq!(speech(200, None), []);
        assert!(matches!(
            speech(60, Some(true))[..],
            [Step::Pauses { .. }, Step::Ended { .. }]
        ));
    }

    #[test]
    fn soft_syllables_with_gaps_begin_a_line_too() {
        let mut heard = Heard::new(None);
        for _ in 0..5 {
            assert_eq!(heard.hears(1, 0.4), []);
            assert_eq!(heard.hears(3, 0.1), []);
        }
        assert!(matches!(heard.hears(1, 0.4)[..], [(1, Step::Began { .. })]));
    }

    #[test]
    fn how_long_a_quiet_ends_a_line_is_what_smart_turn_made_of_it() {
        for (done, speech, quiet) in [
            (Some(0.95), 100, 40),
            (Some(0.7), 100, 120),
            (Some(0.2), 100, 150),
            (None, 100, 60),
            // Under half a second a yes doesn't hurry it, and a scrap isn't asked about.
            (Some(0.95), 30, 60),
            (Some(0.2), 10, 60),
        ] {
            let mut heard = Heard::new(done);
            assert_eq!(heard.ends_after(speech), quiet, "{done:?} {speech}");
            assert_eq!(
                heard.judge.0.lock().unwrap().asks,
                usize::from(speech >= 20)
            );
            assert!(!heard.turn.open());
        }
    }

    #[test]
    fn a_pause_is_told_once_and_going_on_after_it_asks_anew() {
        let mut heard = Heard::new(Some(0.2));
        heard.hears(100, 0.9);
        let spoke_us = heard.at * BLOCK_US;
        assert_eq!(
            heard.hears(100, 0.0),
            [(20, Step::Pauses { since_us: spoke_us })]
        );
        assert_eq!(heard.hears(50, 0.9), [(1, Step::Resumed)]);
        // Too short for a pause: nothing is said of it.
        assert_eq!(heard.hears(19, 0.0), []);
        assert_eq!(heard.hears(10, 0.9), []);
        let spoke_us = heard.at * BLOCK_US;
        assert_eq!(
            heard.hears(150, 0.0),
            [
                (20, Step::Pauses { since_us: spoke_us }),
                (150, Step::Ended { spoke_us })
            ]
        );
        assert_eq!(heard.judge.0.lock().unwrap().asks, 2);
    }

    #[test]
    fn how_they_sounded_is_told_of_the_pause_they_are_in_alone() {
        for (done, told) in [(Some(0.954), Some(95)), (Some(0.0), Some(0)), (None, None)] {
            let mut heard = Heard::new(done);
            heard.hears(100, 0.9);
            let until_us = heard.at * BLOCK_US;
            heard.hears(19, 0.0);
            assert_eq!(heard.turn.sounded_finished(until_us), None, "not asked yet");
            heard.hears(3, 0.0);
            assert_eq!(heard.turn.sounded_finished(until_us), told);
            assert_eq!(heard.turn.sounded_finished(until_us - BLOCK_US), None);
            // They go on: what it sounded like is nothing of this any more.
            heard.hears(10, 0.9);
            assert_eq!(heard.turn.sounded_finished(until_us), None);
        }
    }

    #[test]
    fn the_minds_answer_about_a_pause_comes_before_how_it_sounded() {
        // However sure the sound is that they have finished, or that they haven't.
        for done in [Some(0.95), Some(0.2), None] {
            let mut heard = Heard::new(done);
            heard.hears(100, 0.9);
            let until_us = heard.at * BLOCK_US;
            // Said of no pause: nothing to say it of.
            heard.turn.judged(until_us, Finished::Yes);
            assert_eq!(heard.hears(20, 0.0).len(), 1);
            heard.turn.ask(until_us);
            assert!(heard.hears(100, 0.0).is_empty(), "nobody has answered");
            heard.turn.judged(until_us, Finished::No);
            heard.turn.judged(until_us - BLOCK_US, Finished::Yes);
            assert!(heard.hears(500, 0.0).is_empty(), "they haven't finished");
            // They go on, and pause again: the answer to the first pause is none to this one.
            assert!(matches!(heard.hears(50, 0.9)[..], [(1, Step::Resumed)]));
            let next_us = heard.at * BLOCK_US;
            heard.hears(20, 0.0);
            heard.turn.ask(next_us);
            heard.turn.judged(until_us, Finished::Yes);
            assert!(heard.hears(100, 0.0).is_empty(), "an older pause");
            heard.turn.judged(next_us, Finished::Yes);
            assert!(matches!(heard.hears(1, 0.0)[..], [(1, Step::Ended { .. })]));

            // Nobody can say: as it sounded, from where the pause is.
            let mut heard = Heard::new(done);
            heard.hears(100, 0.9);
            let until_us = heard.at * BLOCK_US;
            heard.hears(20, 0.0);
            heard.turn.ask(until_us);
            heard.hears(100, 0.0);
            heard.turn.judged(until_us, Finished::NotKnown);
            let at = if done == Some(0.2) { 30 } else { 1 };
            let steps = heard.hears(100, 0.0);
            assert!(
                matches!(steps[..], [(n, Step::Ended { .. })] if n == at),
                "{steps:?}"
            );
        }
    }

    /// A model that hangs says nothing for 8 s (`FIRST_WITHIN` in `pai-mind`): nobody stands before a silent lamp for it.
    #[test]
    fn a_mind_that_says_nothing_holds_the_line_no_longer_than_its_sound_does() {
        for done in [Some(0.95), Some(0.2), None] {
            let mut heard = Heard::new(done);
            heard.hears(100, 0.9);
            let until_us = heard.at * BLOCK_US;
            heard.hears(20, 0.0);
            heard.turn.ask(until_us);
            let steps = heard.hears(500, 0.0);
            assert!(
                matches!(steps[..], [(130, Step::Ended { .. })]),
                "{steps:?}"
            );
        }
    }

    /// A model that takes a moment cuts nobody off: the line waits for as long as the mind says that it is asking, and
    /// no longer.
    #[test]
    fn while_the_mind_says_that_it_is_asking_the_line_waits_for_the_answer() {
        for done in [Some(0.95), Some(0.2), None] {
            for answer in [None, Some(Finished::Yes), Some(Finished::No)] {
                let mut heard = Heard::new(done);
                heard.hears(100, 0.9);
                let until_us = heard.at * BLOCK_US;
                heard.hears(20, 0.0);
                heard.turn.ask(until_us);
                for _ in 0..6 {
                    heard.turn.judged(until_us, Finished::Asked);
                    // One of another pause says nothing of this one.
                    heard.turn.judged(until_us - BLOCK_US, Finished::NotKnown);
                    assert!(heard.hears(50, 0.0).is_empty(), "no answer yet");
                }
                let ends_at = match answer {
                    // It hangs: as long as its last word is good for.
                    None => 100,
                    Some(answer) => {
                        heard.turn.judged(until_us, answer);
                        // Late, and taken for nothing.
                        heard.turn.judged(until_us, Finished::Asked);
                        1
                    }
                };
                let steps = heard.hears(500, 0.0);
                if answer == Some(Finished::No) {
                    assert!(steps.is_empty(), "{steps:?}");
                } else {
                    assert!(
                        matches!(steps[..], [(n, Step::Ended { .. })] if n == ends_at),
                        "{answer:?}: {steps:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_yes_after_a_no_ends_the_same_pause() {
        let mut heard = Heard::new(Some(0.2));
        heard.hears(100, 0.9);
        let until_us = heard.at * BLOCK_US;
        heard.hears(20, 0.0);
        heard.turn.ask(until_us);
        for _ in 0..3 {
            heard.turn.judged(until_us, Finished::No);
            assert!(heard.hears(100, 0.0).is_empty());
        }
        heard.turn.judged(until_us, Finished::Yes);
        assert!(matches!(heard.hears(1, 0.0)[..], [(1, Step::Ended { .. })]));
    }

    #[test]
    fn sound_that_never_pauses_goes_on_as_the_next_line() {
        let mut heard = Heard::new(None);
        let steps = heard.hears(12_010, 0.9);
        assert!(
            matches!(
                steps[..],
                [
                    (6, Step::Began { .. }),
                    (12_000, Step::Ended { .. }),
                    (12_006, Step::Began { .. })
                ]
            ),
            "{:?}",
            steps.iter().map(|(at, _)| at).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_shut_microphone_leaves_nothing_of_what_it_heard() {
        let mut heard = Heard::new(Some(0.95));
        heard.hears(100, 0.9);
        assert_eq!(heard.turn.forget(), Some(heard.at * BLOCK_US));
        assert_eq!(heard.turn.forget(), None);
        assert!(heard.turn.sound().is_empty());
        let steps = heard.hears(6, 0.9);
        let [(6, Step::Began { sound, .. })] = &steps[..] else {
            panic!("{steps:?}")
        };
        assert_eq!(sound.len(), 6 * BLOCK);
    }
}
