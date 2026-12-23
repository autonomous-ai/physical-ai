//! pai-call: was the lamp called? (Brain v3, `docs/call.md`).
//!
//! For each line a person begins (`hearing/turn`), one verdict on
//! `call/verdict`, said before the line's words are known. Its rules are
//! the voice's own under the product's simple call (the contract's "When a
//! line is called"). A line is called:
//!
//! - by a **tap**: a tap of the head or a press of the main button let go no
//!   more than [`TAPPED_BEFORE_US`] before the line began, or while it is
//!   still being judged; one that stopped the lamp's speech is no call, and
//!   one read more than [`TAP_FRESH_US`] after it was let go is not taken;
//! - in the conversation's **window**: begun while the lamp speaks, or
//!   within [`WINDOW_US`] of where its words ended, played to their end or
//!   cut (a stop keeps the window); or within [`CALL_CARRIES_US`] of the end
//!   of a line called by its name or a tap (a stop ends that carry);
//! - by its **name**: `pai-name` heard it at [`LEAST_SCORE`] or more, begun
//!   no earlier than [`NAME_BEFORE_US`] before the line and no later than
//!   [`NAME_AT_THE_START_US`] into it;
//! - with none of these, when it is **faced**: the stream's step says the
//!   line is for the lamp ([`for_the_lamp`]), and one person, the only one
//!   whose mouth moved, was turned to the lamp while they said it
//!   ([`FACED_LOOKS`]).
//!
//! A tap or the window decides at once, at the line's first sign. The name
//! decides as soon as its hearing is read. A line with neither is not
//! called once a hearing begun in time would have been said
//! ([`NAME_SAID_WITHIN_US`] after [`NAME_AT_THE_START_US`]), unless someone
//! was seen saying it to the lamp: that one waits for the stream, until
//! [`STREAM_WITHIN_US`] after its end. Each line is judged exactly once,
//! and a line first seen already ended is not judged: its sound is gone.
//!
//! It never reads a line's words, and it has no topic yet for a turn a paired
//! computer opened or the lamp opened itself: the voice calls those lines
//! itself. The voice's check for "Hey Lamp" in the transcribed words is the
//! bridge until the detector alone is good enough (the PM, 21 Dec 08:10),
//! and stays in the voice, because it needs the words.
use pai_msgs::{
    ActionKind, CallVerdict, Called, CalledWhy, Faces, SpeakingFrom, SpeakingState, ThoughtStep,
    TurnState, Voice, Went,
};
use std::collections::VecDeque;

/// The bus name pai-call publishes under.
pub const PUBLISHER: &str = "call";
/// The bus name it reads its topics under.
pub const SUBSCRIBER: &str = "call";
/// Every name pai-call publishes under.
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
/// Every name it subscribes under.
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

/// The least a hearing scores to call the lamp: the voice's bar.
pub const LEAST_SCORE: f32 = 0.9;
/// The name counts for a line if it began to be heard no more than this
/// before the line began: the name is the first thing said, and the voice
/// takes a moment to be sure someone is speaking. The voice's own.
pub const NAME_BEFORE_US: u64 = 1_500_000;
/// How far into a line a hearing of the name may begin and still be its
/// opening: the voice's widest, for "Hey, … Lamp." with a pause in it (a
/// played one was heard 1.93 s in, 26 Nov).
pub const NAME_AT_THE_START_US: u64 = 2_500_000;
/// `pai-name` says a hearing once its score falls, up to this long after it
/// began: a line waits this much longer for a hearing begun in time. This
/// and [`NAME_AT_THE_START_US`] make the one new number, the 3.3 s a line
/// nothing calls waits: the real-person session sets it.
pub const NAME_SAID_WITHIN_US: u64 = 800_000;
/// A line begun within this of where the lamp's words ended goes on with
/// the conversation: the product owner's 20 s window, which any answer
/// renews and a stop keeps.
pub const WINDOW_US: u64 = 20_000_000;
/// A line begun within this of the end of a call is the call's ("Hey Lamp,
/// what's the weather" … "in Hanoi"), before the lamp has spoken. A stop
/// ends it.
pub const CALL_CARRIES_US: u64 = 15_000_000;
/// A tap calls a line begun no more than this after it was let go: the tap
/// asks the lamp to listen, and the person may take a breath first.
pub const TAPPED_BEFORE_US: u64 = 8_000_000;
/// A tap let go longer ago than this, by the time it is read, is not taken.
pub const TAP_FRESH_US: u64 = 2_000_000;
/// A tap whose hand arrived no later than this after the lamp was last seen
/// speaking stopped it, and is no call.
pub const STOPPED_SPEECH_US: u64 = 40_000;
/// How the stream says, at the start of a step's `listening` answer, that a
/// line was said to the lamp (its record, `deploy/robots/lamp/thought/record.md`).
pub const FOR_ME: &str = "for me:";
/// A line someone was seen saying to the lamp waits this long after its end
/// for the stream's step: a step's 5 s pace with one person there, and about
/// 3 s for the step itself.
pub const STREAM_WITHIN_US: u64 = 8_000_000;
/// The mouth is judged over about the last second, so looks from this long
/// before the line count, and until [`LOOKS_AFTER_US`] past its end.
pub const LOOKS_BEFORE_US: u64 = 1_000_000;
/// See [`LOOKS_BEFORE_US`].
pub const LOOKS_AFTER_US: u64 = 500_000;
/// The fewest looks that see a person speaking to the lamp in a line; they
/// must also be at least half of the looks that see them speaking. The eyes
/// look every 0.25 to 0.6 s.
pub const FACED_LOOKS: usize = 2;
/// A line whose end is never said is given up this long after it began.
const LINE_LONGEST_US: u64 = 60_000_000;
/// Looks of the eyes remembered.
const LOOKS_KEPT: usize = 512;
/// Lines remembered, judged or not, so a line said again every 100 ms on
/// `hearing/turn` is judged once.
const LINES_KEPT: usize = 32;
/// Hearings of the name remembered.
const HEARINGS_KEPT: usize = 16;
/// Taps remembered.
const TAPS_KEPT: usize = 8;

/// A line as `hearing/turn` gave it.
#[derive(Debug)]
struct Line {
    id: String,
    start_us: u64,
    judged: bool,
    /// Begun while the lamp spoke.
    over_words: bool,
    /// Called by its name or a tap: its end starts the call's carry.
    a_call: bool,
    /// When it ended, once said.
    ended_us: Option<u64>,
    /// The stream took it as said to the lamp.
    for_the_lamp: bool,
}

/// One face in one look: when, who (by its passing id), whether it was
/// turned to the lamp and speaking, and whether that was taken from the
/// sound ([`SpeakingFrom::Heard`]).
#[derive(Debug)]
struct Look {
    at_us: u64,
    id: String,
    facing: bool,
    speaks: bool,
    heard: bool,
}

/// The lines `step` takes as said to the lamp: its `listening` answer begins
/// with [`FOR_ME`], and a `talk` of its answers the line. Both, because a
/// talk that names no line is given the newest one by `pai-thought`.
pub fn for_the_lamp(step: &ThoughtStep) -> impl Iterator<Item = &str> {
    let said = step
        .answers
        .listening
        .trim_start()
        .get(..FOR_ME.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(FOR_ME));
    step.actions
        .iter()
        .filter(move |action| said && action.kind == ActionKind::Talk)
        .filter_map(|action| action.answers.as_deref())
}

/// Was the lamp called? Fed what is read, it gives each line's verdict
/// once ([`Call::take`]).
#[derive(Debug, Default)]
pub struct Call {
    lines: VecDeque<Line>,
    /// Each hearing of the name: when it began, and its score.
    hearings: VecDeque<(u64, f32)>,
    /// When each tap that calls was let go.
    taps: VecDeque<u64>,
    /// Where the lamp's words last ended, played to their end or cut.
    words_ended_us: Option<u64>,
    /// The lamp speaks now (`voice/state`).
    speaking: bool,
    /// When the lamp was last seen speaking.
    speaking_seen_us: Option<u64>,
    /// Where the call's carry runs from: the end of the last line called by
    /// its name or a tap (its verdict, until its end is read). None after a
    /// stop.
    called_us: Option<u64>,
    /// The faces seen, look by look.
    looks: VecDeque<Look>,
}

impl Call {
    pub fn new() -> Self {
        Self::default()
    }

    /// A line's state on `hearing/turn`: a line not seen before begins at
    /// `since_us`, unless it is first seen ended. A call's end starts its
    /// carry.
    pub fn turn(&mut self, line: &str, state: TurnState, since_us: u64) {
        if let Some(known) = self.lines.iter_mut().find(|known| known.id == line) {
            if state == TurnState::Ended {
                known.ended_us.get_or_insert(since_us);
                if known.a_call && self.called_us.is_some() {
                    self.called_us = Some(since_us);
                }
            }
            return;
        }
        self.lines.push_back(Line {
            id: line.to_owned(),
            start_us: since_us,
            // Its sound is gone: nothing waits on its verdict.
            judged: state == TurnState::Ended,
            over_words: self.speaking,
            a_call: false,
            ended_us: None,
            for_the_lamp: false,
        });
        while self.lines.len() > LINES_KEPT {
            self.lines.pop_front();
        }
    }

    /// A look of the eyes (`humans/faces/tracked`) at `at_us`.
    pub fn looked(&mut self, faces: &Faces, at_us: u64) {
        for face in &faces.faces {
            let speaks = |speaking: pai_msgs::Speaking| speaking.state == SpeakingState::Yes;
            self.looks.push_back(Look {
                at_us,
                id: face.follows.as_ref().unwrap_or(&face.id).clone(),
                facing: face.facing == Some(true),
                speaks: face.speaking.is_some_and(speaks),
                heard: face
                    .speaking
                    .is_some_and(|speaking| speaking.from == Some(SpeakingFrom::Heard)),
            });
        }
        while self.looks.len() > LOOKS_KEPT {
            self.looks.pop_front();
        }
    }

    /// A step of the stream (`thought/step`), for the lines still waiting.
    pub fn thought(&mut self, step: &ThoughtStep) {
        for answered in for_the_lamp(step) {
            if let Some(line) = self.lines.iter_mut().find(|line| line.id == answered) {
                line.for_the_lamp = true;
            }
        }
    }

    /// Whether a line begun at `start_us` and ended at `ended_us` (none: not
    /// yet) was said to the lamp's face: one person's mouth moved in it and
    /// nobody else's, and they were turned to the lamp ([`FACED_LOOKS`]), in
    /// one look at least that is this line's alone: in it or after it, and
    /// past what the mouth still shows of the line before
    /// ([`LOOKS_BEFORE_US`]). Else whoever said that one would be taken for
    /// the speaker of a short line by someone out of view.
    ///
    /// One face alone near the lamp is taken as speaking from the sound at
    /// first ([`SpeakingFrom::Heard`]), and as silent once its lips are read
    /// not to match it, 1 to 2 s into the line. So such a reading counts only
    /// when it held for at least half of the looks in the line: a voice from
    /// another desk doesn't, past a short line.
    fn faced(&self, start_us: u64, ended_us: Option<u64>) -> bool {
        let from_us = start_us.saturating_sub(LOOKS_BEFORE_US);
        let until_us = ended_us.map_or(u64::MAX, |at_us| at_us.saturating_add(LOOKS_AFTER_US));
        let before_us = self
            .lines
            .iter()
            .filter(|line| line.start_us < start_us)
            .filter_map(|line| line.ended_us)
            .max();
        let own_us = before_us.map_or(start_us, |at_us| {
            start_us.max(at_us.saturating_add(LOOKS_BEFORE_US))
        });
        let mut in_it = self
            .looks
            .iter()
            .filter(|look| look.speaks && (from_us..=until_us).contains(&look.at_us))
            .peekable();
        let Some(who) = in_it.peek().map(|look| look.id.as_str()) else {
            return false;
        };
        let (mut looks, mut facing, mut own, mut heard) = (0, 0, false, false);
        for look in in_it {
            if look.id != who {
                return false;
            }
            looks += 1;
            facing += usize::from(look.facing);
            own |= look.facing && look.at_us >= own_us;
            heard |= look.heard;
        }
        if heard {
            let line = start_us..=ended_us.unwrap_or(u64::MAX);
            let (mut seen, mut spoke) = (0, 0);
            for look in &self.looks {
                if look.id == who && line.contains(&look.at_us) {
                    seen += 1;
                    spoke += usize::from(look.speaks);
                }
            }
            if 2 * spoke < seen {
                return false;
            }
        }
        own && facing >= FACED_LOOKS && 2 * facing >= looks
    }

    /// The lamp's name heard (`name/heard`), begun at `began_us`.
    pub fn heard(&mut self, score: f32, began_us: u64) {
        if !score.is_finite() {
            return;
        }
        self.hearings.push_back((began_us, score.clamp(0.0, 1.0)));
        while self.hearings.len() > HEARINGS_KEPT {
            self.hearings.pop_front();
        }
    }

    /// A tap of the head or a press of the main button (`controls/touch`),
    /// its hand arrived at `began_us` and let go at `released_us`, read at
    /// `now_us`. True if it is taken as a call.
    pub fn tapped(&mut self, began_us: u64, released_us: u64, now_us: u64) -> bool {
        if now_us.saturating_sub(released_us) >= TAP_FRESH_US {
            return false;
        }
        let stopped_speech = self.speaking
            || self
                .speaking_seen_us
                .is_some_and(|seen| seen.saturating_add(STOPPED_SPEECH_US) >= began_us);
        if stopped_speech {
            return false;
        }
        self.taps.push_back(released_us);
        while self.taps.len() > TAPS_KEPT {
            self.taps.pop_front();
        }
        true
    }

    /// What the voice is doing (`voice/state`), read at `now_us`.
    pub fn voice(&mut self, state: Voice, now_us: u64) {
        self.speaking = state == Voice::Speaking;
        if self.speaking {
            self.speaking_seen_us = Some(now_us);
        }
    }

    /// How the lamp's words ended (the voice's acts on `robot/outcome`),
    /// at `at_us`. Played to their end or cut, the window runs from there:
    /// a stop keeps it. A stop ends the call's carry.
    pub fn said(&mut self, went: Went, at_us: u64) {
        match went {
            Went::Did => self.words_ended_us = Some(at_us),
            Went::Cut => {
                self.words_ended_us = Some(at_us);
                self.called_us = None;
            }
            Went::Dropped | Went::Failed => {}
        }
    }

    /// Lines begun and not judged yet.
    pub fn waiting(&self) -> usize {
        self.lines.iter().filter(|line| !line.judged).count()
    }

    /// The verdicts due at `now_us`, each line's once, in the order the
    /// lines began.
    pub fn take(&mut self, now_us: u64) -> Vec<CallVerdict> {
        let mut verdicts = Vec::new();
        for index in 0..self.lines.len() {
            let line = &self.lines[index];
            if line.judged {
                continue;
            }
            let start_us = line.start_us;
            let Some((called, score)) = self.judge(line, now_us) else {
                continue;
            };
            let a_call = matches!(called.why, Some(CalledWhy::Name | CalledWhy::Touch));
            if a_call {
                self.called_us = Some(now_us);
            }
            let line = &mut self.lines[index];
            line.judged = true;
            line.a_call = a_call;
            let waited_ms = now_us.saturating_sub(start_us) / 1_000;
            verdicts.push(CallVerdict {
                line: line.id.clone(),
                called,
                score,
                waited_ms: u32::try_from(waited_ms).unwrap_or(u32::MAX),
                at_us: now_us,
                // Start, stop or pause comes with Hearing's piece D.
                kind: None,
            });
        }
        verdicts
    }

    /// The verdict on `line` at `now_us`, and the best hearing of the name
    /// in its window, called or not (a near miss shows, for the detector's
    /// tuning). None while it can still be called.
    fn judge(&self, line: &Line, now_us: u64) -> Option<(Called, Option<f32>)> {
        let (start_us, over_words) = (line.start_us, line.over_words);
        let score = self
            .hearings
            .iter()
            .filter(|&&(began_us, _)| {
                began_us.saturating_add(NAME_BEFORE_US) >= start_us
                    && began_us <= start_us.saturating_add(NAME_AT_THE_START_US)
            })
            .map(|&(_, score)| score)
            .reduce(f32::max);
        let tapped = self
            .taps
            .iter()
            .any(|&at_us| at_us <= now_us && at_us.saturating_add(TAPPED_BEFORE_US) >= start_us);
        let going_on = over_words
            || self
                .words_ended_us
                .is_some_and(|ended_us| start_us.saturating_sub(ended_us) <= WINDOW_US)
            || self
                .called_us
                .is_some_and(|called_us| start_us.saturating_sub(called_us) <= CALL_CARRIES_US);
        let why = if tapped {
            Some(CalledWhy::Touch)
        } else if going_on {
            Some(CalledWhy::Window)
        } else if score.is_some_and(|score| score >= LEAST_SCORE) {
            Some(CalledWhy::Name)
        } else if line.for_the_lamp
            && line.ended_us.is_some()
            && self.faced(start_us, line.ended_us)
        {
            Some(CalledWhy::Faced)
        } else if now_us < start_us.saturating_add(NAME_AT_THE_START_US + NAME_SAID_WITHIN_US) {
            return None;
        } else {
            // Only a line said to the lamp's face waits on for the stream.
            let until_us = line.ended_us.map_or_else(
                || start_us.saturating_add(LINE_LONGEST_US),
                |at_us| at_us.saturating_add(STREAM_WITHIN_US),
            );
            let undecided = !line.for_the_lamp || line.ended_us.is_none();
            if now_us < until_us && undecided && self.faced(start_us, line.ended_us) {
                return None;
            }
            None
        };
        Some((
            Called {
                open: why.is_some(),
                why,
            },
            score,
        ))
    }
}

#[cfg(test)]
mod tests;
