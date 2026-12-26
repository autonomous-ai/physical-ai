//! On the ReSpeaker Lite, a line is admitted only once speech to text
//! hears a word in it, whether it began with the lamp quiet or over its
//! voice (#12837, `docs/duplex-listening.md`, "On the ReSpeaker Lite").
//!
//! The Lite's chip lifts an empty room to about -30 dBFS, and the detector
//! opens lines on it that hear no words. Admitted at once, as everywhere
//! else, each such line cancels the request before it and takes its place:
//! on lamp-9e5f on 24 December those answers came 4.2 to 7.6 s after their
//! asks, against about 2.6 s on v1. So here a quiet-room line is held,
//! accepted by the admission but not yet a turn, while its blocks, its
//! pre-roll first and then each as it comes, in order, go to a
//! speech-to-text stream of the veto's own
//! ([`crate::stop_words::RelayEars::for_lite_lines`]):
//!
//! - **a word heard,** an interim result's or the last: admitted at once,
//!   with every block kept, as an ordinary admission carries its pre-roll.
//! - **no word by its end:** its words are asked for, and it stays held
//!   until they come. None: the room's, never admitted. Nothing is
//!   cancelled and no Start is sent; the answer in hand plays on.
//! - **no answer:** the stream could not be reached, failed, ended or was
//!   not given all the line ([`Answer::Lost`]): admitted then, as today.
//! - **another line begins while it waits for its words:** that line is
//!   decided as any line is and carried in the held one, its blocks after
//!   the held one's, on the same stream: one line, judged as above. A
//!   word in either part admits all of it; none is the room's only once
//!   every part's words have been answered with none. Admitted in the new
//!   line's place, the held line's request had none of a person's ask
//!   begun just after a wordless line (lamp-9e5f, 26 December).
//!
//! Nothing waits on a clock of its own: a result, the line's end and the
//! stream's own end are the only triggers.
//!
//! What the chip leaves of the lamp's own voice reaches the stream too, and
//! its speech to text hears the lamp's words in it: on Jerry, lamp-9e5f, on
//! 27 December at 02:01:35, a line over the answer was admitted at a word
//! of the answer itself, and the lamp cut itself off. So a line held while
//! the lamp's voice is heard counts as worded only at a word that is not
//! among the lamp's own words played by then, as the stop words keep them
//! ([`crate::stop_words::LampWords`], given at the same call, with the same
//! stamp, and judged with the same words). One holding only the lamp's own
//! words is the room's; a person's word the lamp has not said admits it as
//! before.
//!
//! A line begun over the lamp's voice is held the same way. The Lite
//! cancels the lamp's echo on its own chip, so the duplex mask finds no
//! echo of its own in what is left and takes it for a person over the
//! lamp: on lamp-9e5f, 462 yields (each a gap of zeros on the speaker) and
//! 362 commits in 354 answers, 48 of the 52 lines that cut an answer short
//! hearing no word. With the veto the mask yields to nothing (its
//! `room_talk`, set by the coordinator), so the answer plays on while the
//! line is held; at its first word it is admitted and the answer cancelled,
//! as a commit did; with none, the answer was never touched. Off the Lite,
//! or without the second voice's speech to text, there is no veto and
//! nothing here runs.
use crate::activity::ObservedAudio;
use crate::admission::{Accepted, InputAdmission, Step};
use crate::stop_words::{Answer, Ears, LampWords};

/// What becomes of the line held, at a block.
pub(super) enum Held {
    /// No word and no answer yet: kept.
    Kept,
    /// Admitted now, with every block kept; its End, if it came, to be
    /// handled as an admitted line's End is, right after.
    Admit(Accepted, Option<Box<ObservedAudio>>),
    /// The room's: never admitted. `ended` says whether its End was among
    /// the blocks kept, so nothing more of it is to drain.
    Dropped { ended: bool },
}

/// The line held: its number, what the admission accepted with every block
/// since, its End once it came, its first block's capture time, how many
/// of its parts' words were asked for and are not yet answered, and the
/// first block (its sequence) of each line carried in it, pre-roll and
/// all, whose part before has no answer yet; whether the lamp's voice was
/// heard while it was held, and how many of its results and answers had
/// only the lamp's own words.
struct Line {
    number: u64,
    accepted: Accepted,
    end: Option<ObservedAudio>,
    opened_us: u64,
    asked: usize,
    parts: std::collections::VecDeque<u64>,
    over: bool,
    own: usize,
}

impl Line {
    /// The last block it has.
    fn last_sequence(&self) -> u64 {
        self.end
            .as_ref()
            .or(self.accepted.audio.last())
            .map_or(0, |frame| frame.sequence)
    }
}

/// The veto, on the Lite with the second voice's speech to text only.
/// `lamp` holds the words of the reply `lamp_turn`, and `voice` is the
/// reply whose voice is heard now, if any.
pub(super) struct LiteVeto {
    ears: Box<dyn Ears>,
    held: Option<Line>,
    lamp: LampWords,
    lamp_turn: Option<u64>,
    voice: Option<u64>,
}

impl LiteVeto {
    pub(super) fn new(mut ears: Box<dyn Ears>) -> Self {
        ears.ready();
        Self {
            ears,
            held: None,
            lamp: LampWords::default(),
            lamp_turn: None,
            voice: None,
        }
    }

    /// The reply `turn` said `text`, to play at `at_us`: what the stop words
    /// are given ([`crate::stop_words::StopWords::lamp_said`]). Its words
    /// belong to that reply: another reply's go.
    pub(super) fn lamp_said(&mut self, turn: u64, text: &str, at_us: u64) {
        if self.lamp_turn != Some(turn) {
            self.lamp.clear();
            self.lamp_turn = Some(turn);
        }
        self.lamp.since(super::monotonic_us());
        self.lamp.said(text, at_us);
    }

    /// The reply whose voice is heard at this block, if any
    /// (`lamps_voice_heard`): the line held is over the lamp's voice if it
    /// is the reply whose words are kept.
    pub(super) fn voice_heard(&mut self, turn: Option<u64>) {
        self.voice = turn;
        let over = self.over();
        if let Some(held) = self.held.as_mut() {
            held.over |= over;
        }
    }

    /// Whether the lamp's voice heard now is the reply whose words are kept.
    fn over(&self) -> bool {
        self.voice.is_some() && self.voice == self.lamp_turn
    }

    /// The veto for this lamp: only with the ReSpeaker Lite on its USB and
    /// the second voice's speech to text configured, as the stop words'
    /// stream is. Decided once, at the coordinator's first start.
    pub(super) fn for_this_lamp() -> Option<Self> {
        #[cfg(test)]
        if let Some(veto) = TEST_VETO.with(|veto| veto.borrow_mut().take()) {
            return Some(veto);
        }
        if !crate::slide_wiring::respeaker_lite_here() {
            return None;
        }
        let config = match crate::language::hearing_config_from_env() {
            Ok(Some(config)) => config,
            Ok(None) => {
                eprintln!(
                    "pai-voice: the ReSpeaker Lite is present, but there is no speech to text without the second voice's configuration: every line is admitted as before (#12837)"
                );
                return None;
            }
            Err(error) => {
                eprintln!(
                    "pai-voice: the ReSpeaker Lite is present, but its speech to text cannot be configured ({error}): every line is admitted as before (#12837)"
                );
                return None;
            }
        };
        let config = crate::stop_words::with_key_terms(
            config,
            crate::stop_words::key_terms_from_environment(),
        );
        match crate::stop_words::RelayEars::for_lite_lines(config) {
            Ok(ears) => {
                eprintln!(
                    "pai-voice: the ReSpeaker Lite is present: a line, the lamp quiet or speaking, is admitted once speech to text hears a word in it (#12837)"
                );
                Some(Self::new(Box::new(ears)))
            }
            Err(error) => {
                eprintln!(
                    "pai-voice: the ReSpeaker Lite is present, but its lines cannot be heard ({error}): every line is admitted as before (#12837)"
                );
                None
            }
        }
    }

    /// Whether a line is held.
    pub(super) fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// The line held goes with the rest of its utterance, which the
    /// admission has let go (a Stop, spoken or by hand, the mute, a gap):
    /// never admitted, whatever is heard in it later. Whether one was held.
    pub(super) fn let_go(&mut self) -> bool {
        let Some(held) = self.held.take() else {
            return false;
        };
        self.ears.forget();
        self.ears.ready();
        eprintln!(
            "pai-voice: Lite line {}: let go with its utterance: not admitted (#12837)",
            held.number
        );
        true
    }

    /// Hold the line `line` the admission just accepted: None, kept or let
    /// go as the room's, or the line back to be admitted now. Begun while
    /// another is held for its words, it is carried in that one, on its
    /// stream, its blocks after the held one's: the admission streams it
    /// now, so the held line goes on as it.
    pub(super) fn hold(&mut self, line: u64, mut accepted: Accepted) -> Option<Accepted> {
        // Its pre-roll may reach back into the held line's tail: those
        // blocks are heard and kept once.
        let begins = accepted
            .audio
            .first()
            .map_or(u64::MAX, |frame| frame.sequence);
        let after = self.held.as_ref().map_or(0, Line::last_sequence);
        accepted.audio.retain(|frame| frame.sequence > after);
        for frame in &accepted.audio {
            self.ears.hear(frame.captured_at_us, &frame.samples);
        }
        if accepted.ended {
            self.ears.finalize();
        }
        let asked = usize::from(accepted.ended);
        let over = self.over();
        match self.held.as_mut() {
            Some(held) => {
                eprintln!(
                    "pai-voice: Lite line {}: line {line} began before speech to text answered: carried in it, on its stream (#12837)",
                    held.number
                );
                let end = held.end.take();
                held.accepted.audio.extend(end);
                held.parts.push_back(begins);
                held.accepted.audio.append(&mut accepted.audio);
                held.accepted.candidate = accepted.candidate;
                held.accepted.basis = accepted.basis;
                held.accepted.ended = accepted.ended;
                held.asked += asked;
                held.over |= over;
            }
            None => {
                let opened_us = accepted
                    .audio
                    .first()
                    .map_or_else(super::monotonic_us, |frame| frame.captured_at_us);
                self.held = Some(Line {
                    number: line,
                    accepted,
                    end: None,
                    opened_us,
                    asked,
                    parts: Default::default(),
                    over,
                    own: 0,
                });
            }
        }
        match self.decide() {
            Held::Admit(accepted, _) => Some(accepted),
            // Let go as the room's, it had ended: nothing of it to drain.
            Held::Kept | Held::Dropped { .. } => None,
        }
    }

    /// One more block of the line held, its End with `ended`: heard, and
    /// kept; an End is kept apart, for the End's own handling once the line
    /// is admitted, and its words are asked for.
    pub(super) fn heard(&mut self, frame: ObservedAudio, ended: bool) {
        let Some(held) = self.held.as_mut() else {
            return;
        };
        self.ears.hear(frame.captured_at_us, &frame.samples);
        if ended {
            held.end = Some(frame);
            held.asked += 1;
            self.ears.finalize();
        } else {
            held.accepted.audio.push(frame);
        }
    }

    /// What becomes of the line held now.
    pub(super) fn decide(&mut self) -> Held {
        let Some(held) = self.held.as_mut() else {
            return Held::Kept;
        };
        let ended = held.accepted.ended || held.end.is_some();
        // Over the lamp's voice, its own words played by now are no
        // person's: what is left of its voice after the chip's canceller
        // is heard with words (Jerry, lamp-9e5f, 27 December 02:01:35,
        // #12837). What is heard is worded only at a word that is none of
        // them, its words read as the stop words read theirs.
        let now_us = super::monotonic_us();
        self.lamp.since(now_us);
        let lamp = if held.over {
            crate::stop_words::words(&self.lamp.played_by(now_us).join(" "))
        } else {
            Vec::new()
        };
        let mut own = 0;
        let mut worded = |said: &str| {
            let heard = crate::stop_words::words(said);
            let theirs = lamp.is_empty() || heard.iter().any(|word| !lamp.contains(word));
            own += usize::from(!heard.is_empty() && !theirs);
            !said.trim().is_empty() && theirs
        };
        let mut heard = std::iter::from_fn(|| self.ears.result()).any(|said| worded(&said.words));
        let mut lost = false;
        // Each part's answer, in order: one with none leaves the parts
        // still asked for to decide. A part with a line carried after it,
        // answered with none, is the room's, and its blocks before the
        // carried line's first are left out: the request starts at that
        // line's first block, its pre-roll's though the held line had it
        // too, block for block as that line's own would. Carried whole, its speech to text heard the
        // room's sound first, and its words came that much later (Jerry,
        // 26 December: 1.0 to 6.0 s of it, the last word 2.2 to 5.9 s
        // after the line's end, against about 1.2 s).
        while !heard && !lost {
            match self.ears.answer() {
                Some(Answer::Words(words)) if worded(&words) => heard = true,
                Some(Answer::Words(_)) => {
                    held.asked = held.asked.saturating_sub(1);
                    if let Some(next) = held.parts.pop_front() {
                        let next = held
                            .accepted
                            .audio
                            .partition_point(|frame| frame.sequence < next);
                        held.accepted.audio.drain(..next);
                        eprintln!(
                            "pai-voice: Lite line {}: a part with no word in it, {next} blocks, left out as the room's (#12837)",
                            held.number
                        );
                    }
                }
                Some(Answer::Lost) => lost = true,
                None => break,
            }
        }
        held.own += own;
        let (admit, why) = if heard {
            (true, "a word heard".to_owned())
        } else if lost {
            (true, "speech to text gave no answer".to_owned())
        } else if ended && held.asked == 0 && held.own > 0 {
            (
                false,
                format!(
                    "no word by its end but the lamp's own, in {} of what speech to text heard",
                    held.own
                ),
            )
        } else if ended && held.asked == 0 {
            (
                false,
                "no word by its end, and speech to text said none".to_owned(),
            )
        } else {
            return Held::Kept;
        };
        let ms = super::monotonic_us().saturating_sub(held.opened_us) / 1_000;
        let Line {
            number,
            accepted,
            end,
            ..
        } = self.held.take().expect("held");
        // The next line has a fresh stream.
        self.ears.forget();
        self.ears.ready();
        let verdict = if admit {
            "admitted"
        } else {
            "the room's: not admitted, nothing cancelled"
        };
        eprintln!(
            "pai-voice: Lite line {number}: {why}, {ms} ms after it opened: {verdict} (#12837)"
        );
        if admit {
            Held::Admit(accepted, end.map(Box::new))
        } else {
            Held::Dropped { ended }
        }
    }
}

/// The admission's `step` at a block, as the veto leaves it: a block of
/// the line held is kept with it (no step); the held line admitted, or
/// released and not yet taken, is a candidate deciding now
/// (`lite_released`); the room's is drained as an accepted line not sent.
/// A new line's candidate while one is held is the coordinator's to decide
/// as ever, and is carried in the held one ([`LiteVeto::hold`]). With no
/// line held or released, `step` as it was.
pub(super) fn lite_step(
    step: Step,
    veto: Option<&mut LiteVeto>,
    released: &mut Option<Accepted>,
    end: &mut Option<ObservedAudio>,
    admission: &mut InputAdmission,
) -> std::io::Result<Step> {
    // Released, it is taken at the candidate's decision; a block before
    // then is its own, and its End waits for it.
    if let Some(accepted) = released.as_mut() {
        match step {
            Step::Audio(frame) => accepted.audio.push(frame),
            Step::End(frame) => *end = Some(frame),
            _ => {}
        }
        return Ok(Step::Candidate(accepted.candidate));
    }
    // Admitted, the line's End is handled as any admitted line's: the
    // admission has nothing newer at the block after an End.
    if let Some(frame) = end.take() {
        return Ok(Step::End(frame));
    }
    let Some(veto) = veto.filter(|veto| veto.holding()) else {
        return Ok(step);
    };
    let step = match step {
        Step::Audio(frame) => {
            veto.heard(frame, false);
            Step::None
        }
        Step::End(frame) => {
            veto.heard(frame, true);
            Step::None
        }
        // The admission only has a new candidate once the held line has
        // ended. It goes on to be decided, and the held line is decided
        // with it once it is carried in it: never released, or let go,
        // while the candidate waits in the admission.
        Step::Candidate(candidate) => return Ok(Step::Candidate(candidate)),
        step => step,
    };
    Ok(match veto.decide() {
        Held::Kept => step,
        Held::Admit(accepted, its_end) => {
            let candidate = accepted.candidate;
            *released = Some(accepted);
            *end = its_end.map(|frame| *frame);
            Step::Candidate(candidate)
        }
        Held::Dropped { ended } => {
            if !ended {
                admission.discard_stream_until_end(super::monotonic_us())?;
            }
            step
        }
    })
}

/// The veto a coordinator's cycle uses, put back for the next cycle when
/// it ends however it ends: its stream's thread is started once. Decided
/// once, on the first cycle.
pub(super) struct Kept(Option<LiteVeto>);

#[cfg(not(test))]
static KEPT: std::sync::Mutex<Option<Option<LiteVeto>>> = std::sync::Mutex::new(None);

impl Kept {
    pub(super) fn take() -> Self {
        // A test's coordinator has its own ears, or none, never the
        // process's.
        #[cfg(test)]
        let veto = LiteVeto::for_this_lamp();
        #[cfg(not(test))]
        let veto = KEPT
            .lock()
            .ok()
            .and_then(|mut kept| kept.get_or_insert_with(LiteVeto::for_this_lamp).take());
        Self(veto.map(|mut veto| {
            // A line held in a cycle that ended is no line of this one, nor
            // the words of its replies.
            veto.let_go();
            veto.lamp.clear();
            veto.lamp_turn = None;
            veto.voice = None;
            veto
        }))
    }

    pub(super) fn as_mut(&mut self) -> Option<&mut LiteVeto> {
        self.0.as_mut()
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        #[cfg(not(test))]
        if let Some(veto) = self.0.take()
            && let Ok(mut kept) = KEPT.lock()
        {
            *kept = Some(Some(veto));
        }
    }
}

#[cfg(test)]
thread_local! {
    /// A loop test's veto, in place of the Lite and its stream: taken by
    /// the next coordinator cycle to start.
    pub(super) static TEST_VETO: std::cell::RefCell<Option<LiteVeto>> =
        const { std::cell::RefCell::new(None) };
}

/// What a scripted line hears ([`Scripted`]).
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(super) enum Heard {
    /// A word, "lamp", as an interim result, once this many of its blocks
    /// are heard, and the same once its words are asked for.
    WordAfter(usize),
    /// These words, once its words are asked for.
    Said(&'static str),
    /// These words, asked for, given only once a line carried in it has
    /// begun: an answer slower than the next line's start.
    Slow(&'static str),
    /// No answer, once its words are asked for.
    Lost,
    /// Nothing, ever.
    Never,
}

/// A stand-in for the veto's stream: each line, from its first block heard
/// after the last was forgotten, hears the next of `lines`; a word after
/// its first block once they run out. A line carried in one whose words
/// were asked for, the stream kept, hears the next too. `begun` counts the
/// lines heard on streams of their own.
#[cfg(test)]
pub(super) struct Scripted {
    lines: std::collections::VecDeque<Heard>,
    line: Option<Heard>,
    blocks: usize,
    asked: bool,
    fresh: bool,
    /// A [`Heard::Slow`] line's answer, once a line is carried in it.
    late: Option<Answer>,
    pub(super) begun: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

#[cfg(test)]
impl Scripted {
    pub(super) fn hearing(lines: impl IntoIterator<Item = Heard>) -> Self {
        Self {
            lines: lines.into_iter().collect(),
            line: None,
            blocks: 0,
            asked: false,
            fresh: true,
            late: None,
            begun: Default::default(),
        }
    }
}

#[cfg(test)]
impl Ears for Scripted {
    fn ready(&mut self) {}
    fn hear(&mut self, _: u64, _: &[i16]) {
        if self.fresh || self.asked {
            if self.fresh {
                self.begun.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            } else if let Some(Heard::Slow(words)) = self.line {
                self.late = Some(Answer::Words(words.into()));
            }
            self.fresh = false;
            self.line = Some(self.lines.pop_front().unwrap_or(Heard::WordAfter(1)));
            self.blocks = 0;
            self.asked = false;
        }
        self.blocks += 1;
    }
    fn finalize(&mut self) {
        self.asked = true;
    }
    fn words(&mut self) -> Option<String> {
        None
    }
    fn result(&mut self) -> Option<crate::stop_words::Said> {
        let Some(Heard::WordAfter(after)) = self.line else {
            return None;
        };
        (self.blocks >= after).then(|| {
            self.line = Some(Heard::Said("lamp"));
            crate::stop_words::Said {
                words: "lamp".into(),
                decides: false,
            }
        })
    }
    fn answer(&mut self) -> Option<Answer> {
        if let Some(answer) = self.late.take() {
            return Some(answer);
        }
        let answer = match self.line? {
            Heard::Said(words) if self.asked => Answer::Words(words.into()),
            Heard::Lost if self.asked => Answer::Lost,
            _ => return None,
        };
        self.line = None;
        Some(answer)
    }
    fn forget(&mut self) {
        self.fresh = true;
        self.late = None;
    }
    fn rest(&mut self) {
        self.forget();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::ObservedAudio;
    use crate::admission::{AcceptanceBasis, Candidate, CandidateId, CaptureLineage};

    const BLOCK: usize = pai_audio::CAPTURE_SAMPLES;

    fn frame(sequence: u64) -> ObservedAudio {
        ObservedAudio {
            sequence,
            captured_at_us: sequence * 10_000,
            samples: [sequence as i16; BLOCK],
        }
    }

    fn candidate(id: u64) -> Candidate {
        Candidate {
            id: CandidateId::for_test(id),
            capture: CaptureLineage {
                worker: pai_turn_owner::BootId::new([7; 16]).unwrap(),
                epoch: 1,
                dsp_epoch: 1,
                privacy_generation: 1,
            },
            displaced_owner: None,
            trigger_sequence: 30,
            trigger_read_at_us: 300_000,
            first_read_at_us: 10_000,
            decision_deadline_us: 500_000,
        }
    }

    /// A line accepted with its pre-roll, blocks 1 to 30.
    fn accepted() -> Accepted {
        Accepted {
            candidate: candidate(1),
            basis: AcceptanceBasis::DirectedSessionVadOnly,
            audio: (1..=30).map(frame).collect(),
            ended: false,
        }
    }

    /// The next line, candidate 2, accepted with its pre-roll, blocks 51
    /// to 90: it reaches back ten blocks into a line that ended at 60.
    fn the_next() -> Accepted {
        Accepted {
            candidate: candidate(2),
            basis: AcceptanceBasis::DirectedSessionVadOnly,
            audio: (51..=90).map(frame).collect(),
            ended: false,
        }
    }

    /// A veto hearing one line as `heard`, holding it.
    fn holding(heard: Heard) -> LiteVeto {
        let mut veto = LiteVeto::new(Box::new(Scripted::hearing([heard])));
        assert!(veto.hold(30, accepted()).is_none());
        assert!(veto.holding());
        veto
    }

    /// What the veto leaves of each step, in order, and what it released
    /// with its End.
    struct Steps {
        steps: Vec<Step>,
        released: Option<Accepted>,
        end: Option<ObservedAudio>,
    }

    fn told(veto: &mut LiteVeto, steps: impl IntoIterator<Item = Step>) -> Steps {
        let (mut released, mut end) = (None, None);
        let mut admission = InputAdmission::default();
        let steps = steps
            .into_iter()
            .map(|step| {
                lite_step(step, Some(veto), &mut released, &mut end, &mut admission).unwrap()
            })
            .collect();
        Steps {
            steps,
            released,
            end,
        }
    }

    /// The line's blocks after its pre-roll, through `last`, its End last.
    fn to_its_end(last: u64) -> Vec<Step> {
        (31..=last)
            .map(|sequence| {
                if sequence == last {
                    Step::End(frame(sequence))
                } else {
                    Step::Audio(frame(sequence))
                }
            })
            .collect()
    }

    fn sequences(accepted: &Accepted) -> Vec<u64> {
        accepted.audio.iter().map(|frame| frame.sequence).collect()
    }

    #[test]
    fn a_lines_first_word_admits_it_at_once_with_every_block_in_order() {
        let mut veto = holding(Heard::WordAfter(40));
        let told = told(
            &mut veto,
            (31..=41).map(|sequence| Step::Audio(frame(sequence))),
        );
        // Kept through its 39th block, admitted at its 40th; the block
        // before the release is taken is its own too.
        assert!(
            told.steps[..9]
                .iter()
                .all(|step| matches!(step, Step::None))
        );
        assert!(told.steps[9..].iter().all(
            |step| matches!(step, Step::Candidate(candidate) if candidate.trigger_sequence == 30)
        ));
        assert!(!veto.holding());
        let admitted = told.released.unwrap();
        assert_eq!(sequences(&admitted), (1..=41).collect::<Vec<_>>());
        assert!(!admitted.ended && told.end.is_none());
    }

    #[test]
    fn a_line_with_no_word_by_its_end_and_none_in_its_words_is_never_admitted() {
        let mut veto = holding(Heard::Said(" "));
        let told = told(&mut veto, to_its_end(60));
        assert!(told.steps.iter().all(|step| matches!(step, Step::None)));
        assert!(!veto.holding());
        assert!(told.released.is_none() && told.end.is_none());
    }

    #[test]
    fn a_line_whose_words_come_at_its_end_is_admitted_whole_with_its_end() {
        let mut veto = holding(Heard::Said("what time is it"));
        let mut steps = to_its_end(60);
        steps.extend([Step::None, Step::None]);
        let told = told(&mut veto, steps);
        assert!(
            told.steps[..29]
                .iter()
                .all(|step| matches!(step, Step::None))
        );
        assert!(matches!(told.steps[29], Step::Candidate(_)));
        // The release is taken by the coordinator before the next block in
        // a run; here it is left, so the step stays the candidate.
        assert!(matches!(told.steps[30], Step::Candidate(_)));
        let admitted = told.released.unwrap();
        assert_eq!(sequences(&admitted), (1..60).collect::<Vec<_>>());
        assert!(matches!(told.end, Some(frame) if frame.sequence == 60));
    }

    #[test]
    fn a_line_with_no_answer_from_speech_to_text_is_admitted() {
        let mut veto = holding(Heard::Lost);
        let told = told(&mut veto, to_its_end(60));
        assert!(matches!(told.steps.last(), Some(Step::Candidate(_))));
        assert!(!veto.holding());
        assert_eq!(
            sequences(&told.released.unwrap()),
            (1..60).collect::<Vec<_>>()
        );
    }

    /// lamp-9e5f, 26 December: a wordless line held for its words, and a
    /// person's begun before they came. The new line's candidate goes on to
    /// be decided; accepted, it is carried in the held line on its stream,
    /// and its first word admits both, every block once, in order, as the
    /// new line's candidate. The held line was admitted in its place.
    #[test]
    fn a_line_begun_while_another_waits_for_its_words_is_carried_in_it() {
        let mut veto = LiteVeto::new(Box::new(Scripted::hearing([
            Heard::Slow(""),
            Heard::WordAfter(34),
        ])));
        assert!(veto.hold(30, accepted()).is_none());
        let mut steps = to_its_end(60);
        steps.push(Step::Candidate(candidate(2)));
        let before = told(&mut veto, steps);
        assert!(
            before.steps[..30]
                .iter()
                .all(|step| matches!(step, Step::None))
        );
        assert!(
            matches!(before.steps[30], Step::Candidate(candidate) if candidate.id == CandidateId::for_test(2))
        );
        assert!(veto.holding() && before.released.is_none());
        // Its pre-roll after the held line's End heard, the held line's
        // slow answer of none comes, and the word four blocks on, at the
        // 34th block its stream hears.
        assert!(veto.hold(80, the_next()).is_none());
        let told = told(
            &mut veto,
            (91..=95).map(|sequence| Step::Audio(frame(sequence))),
        );
        assert!(matches!(
            told.steps[..3],
            [Step::None, Step::None, Step::None]
        ));
        assert!(
            matches!(told.steps[3], Step::Candidate(candidate) if candidate.id == CandidateId::for_test(2))
        );
        assert!(!veto.holding());
        let admitted = told.released.unwrap();
        assert_eq!(admitted.candidate.id, CandidateId::for_test(2));
        // The held line's part, answered with none, is the room's: left
        // out, the line is admitted with the blocks the carried line would
        // have had alone, its pre-roll into the held line's tail with them.
        assert_eq!(sequences(&admitted), (51..=95).collect::<Vec<_>>());
        assert!(told.end.is_none());
    }

    /// The held line's part with no answer yet when the carried line's
    /// first word comes: nothing is known of it, so it is kept, every
    /// block in order.
    #[test]
    fn a_held_part_not_yet_answered_is_admitted_with_the_line_carried_in_it() {
        let mut veto = LiteVeto::new(Box::new(Scripted::hearing([
            Heard::Never,
            Heard::WordAfter(34),
        ])));
        assert!(veto.hold(30, accepted()).is_none());
        told(&mut veto, to_its_end(60));
        assert!(veto.hold(80, the_next()).is_none());
        let told = told(
            &mut veto,
            (91..=95).map(|sequence| Step::Audio(frame(sequence))),
        );
        assert!(matches!(told.steps[3], Step::Candidate(_)));
        assert_eq!(
            sequences(&told.released.unwrap()),
            (1..=95).collect::<Vec<_>>()
        );
    }

    /// Both parts wordless: the held line is the room's only once each
    /// part's words have been answered with none, the earlier's though it
    /// came after the next began.
    #[test]
    fn a_line_and_the_one_carried_in_it_both_wordless_are_the_rooms() {
        let mut veto = LiteVeto::new(Box::new(Scripted::hearing([
            Heard::Slow(""),
            Heard::Said(""),
        ])));
        assert!(veto.hold(30, accepted()).is_none());
        told(&mut veto, to_its_end(60));
        assert!(veto.holding());
        assert!(veto.hold(80, the_next()).is_none());
        let told = told(
            &mut veto,
            (91..=100).map(|sequence| {
                if sequence == 100 {
                    Step::End(frame(sequence))
                } else {
                    Step::Audio(frame(sequence))
                }
            }),
        );
        assert!(told.steps.iter().all(|step| matches!(step, Step::None)));
        assert!(!veto.holding());
        assert!(told.released.is_none() && told.end.is_none());
    }

    /// Six wordless lines, each begun while the one before waited for its
    /// words, carried one in the next. Each part's none, come as the next
    /// is carried, leaves that part out with its blocks: the held line is
    /// never more than the last part, from its first block, pre-roll and
    /// all. The last part's none makes the line the room's. What a held
    /// line takes to the provider's queue is bounded by the speech to
    /// text's answers, not by a count of parts (Jerry, lamp-9e5f, 26
    /// December 23:13:38: a held line with one carried in it, admitted
    /// 5014 ms after it opened).
    #[test]
    fn wordless_lines_carried_one_in_the_next_leave_only_the_last_part_held() {
        let mut veto = LiteVeto::new(Box::new(Scripted::hearing([
            Heard::Slow(""),
            Heard::Slow(""),
            Heard::Slow(""),
            Heard::Slow(""),
            Heard::Slow(""),
            Heard::Said(""),
        ])));
        assert!(veto.hold(30, accepted()).is_none());
        told(&mut veto, to_its_end(60));
        assert!(veto.holding());
        // Line `part` reaches back ten blocks into the one before, which
        // ended at its block 60 × `part`, and ends at 60 × (`part` + 1).
        for part in 1..=5u64 {
            let first = 60 * part - 9;
            let last = 60 * (part + 1);
            let line = Accepted {
                candidate: candidate(part + 1),
                basis: AcceptanceBasis::DirectedSessionVadOnly,
                audio: (first..=last).map(frame).collect(),
                ended: true,
            };
            assert!(veto.hold(last, line).is_none());
            if part < 5 {
                let held = veto.held.as_ref().expect("still held");
                assert!(held.parts.is_empty(), "{part}");
                assert_eq!(held.asked, 1, "{part}");
                assert_eq!(
                    sequences(&held.accepted),
                    (first..=last).collect::<Vec<_>>(),
                    "{part}"
                );
            }
        }
        assert!(!veto.holding());
    }

    /// A line over the lamp's voice is accepted on the duplex basis: held
    /// and judged as a quiet one is, by its first word, and admitted with
    /// its basis as it was accepted.
    #[test]
    fn a_line_over_the_lamps_voice_is_judged_by_its_first_word_as_a_quiet_one() {
        let over = || Accepted {
            basis: AcceptanceBasis::DirectedSessionDuplex,
            ..accepted()
        };
        let judged = |heard: Heard| {
            let mut veto = LiteVeto::new(Box::new(Scripted::hearing([heard])));
            assert!(veto.hold(30, over()).is_none());
            let told = told(&mut veto, to_its_end(60));
            assert!(!veto.holding());
            told.released
        };
        let worded = judged(Heard::WordAfter(40)).unwrap();
        assert_eq!(worded.basis, AcceptanceBasis::DirectedSessionDuplex);
        assert_eq!(sequences(&worded), (1..60).collect::<Vec<_>>());
        assert!(judged(Heard::Said("")).is_none());
        assert!(judged(Heard::Lost).is_some());
    }

    /// Jerry, lamp-9e5f, 27 December 02:01:35: over the lamp's voice, a
    /// line heard only as the lamp's own words played by then is the
    /// room's, by its interim word and its last; one with a word the lamp
    /// has not said is admitted at it. Its words count only while the voice
    /// of the reply that said them is heard.
    #[test]
    fn a_line_of_only_the_lamps_own_words_over_its_voice_is_never_admitted() {
        let judged = |says: &str, voice: Option<u64>| {
            let mut veto = LiteVeto::new(Box::new(Scripted::hearing([Heard::WordAfter(40)])));
            veto.lamp_said(7, says, crate::scenario_clock::monotonic_us());
            veto.voice_heard(voice);
            assert!(veto.hold(30, accepted()).is_none());
            let told = told(&mut veto, to_its_end(60));
            assert!(!veto.holding());
            told.released
        };
        assert!(judged("Your Lamp is on.", Some(7)).is_none());
        assert!(judged("It is on.", Some(7)).is_some());
        // Quiet, or another reply's voice: not the lamp's words heard.
        assert!(judged("Your Lamp is on.", None).is_some());
        assert!(judged("Your Lamp is on.", Some(8)).is_some());
    }

    /// The lamp's words still to play are not heard yet: a person who says
    /// them first is a person.
    #[test]
    fn the_lamps_words_still_to_play_are_no_echo_yet() {
        let mut veto = LiteVeto::new(Box::new(Scripted::hearing([Heard::WordAfter(40)])));
        veto.lamp_said(
            7,
            "Your lamp is on.",
            crate::scenario_clock::monotonic_us() + 60_000_000,
        );
        veto.voice_heard(Some(7));
        assert!(veto.hold(30, accepted()).is_none());
        assert!(told(&mut veto, to_its_end(60)).released.is_some());
    }

    #[test]
    fn the_next_line_hears_afresh() {
        let mut veto = LiteVeto::new(Box::new(Scripted::hearing([
            Heard::Said(""),
            Heard::WordAfter(1),
        ])));
        assert!(veto.hold(30, accepted()).is_none());
        told(&mut veto, to_its_end(60));
        assert!(!veto.holding());
        assert!(veto.hold(90, accepted()).is_some());
    }
}
