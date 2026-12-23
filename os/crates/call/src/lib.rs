//! pai-call: was the lamp called? (Brain v3, `docs/call.md`).
//!
//! For each line a person begins (`hearing/turn`), one verdict on
//! `call/verdict`. Three things call a line faster than a thought could, by
//! the voice's own rules under the product's simple call (the contract's
//! "When a line is called"); for any other line the brain decides:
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
//! - with none of these, by the **brain**: the stream's step says the line is
//!   for the lamp ([`for_the_lamp`]). No rule of this program's weighs it.
//!
//! A tap or the window decides at once, at the line's first sign. The name
//! decides as soon as its hearing is read. A line with neither waits for the
//! stream, and is not called [`STREAM_WITHIN_US`] after its end. Each line is
//! judged exactly once, and a line first seen already ended is not judged:
//! its sound is gone.
//!
//! It never reads a line's words, and it has no topic yet for a turn a paired
//! computer opened or the lamp opened itself: the voice calls those lines
//! itself. The voice's check for "Hey Lamp" in the transcribed words is the
//! bridge until the detector alone is good enough (the PM, 21 Dec 08:10),
//! and stays in the voice, because it needs the words.
use pai_msgs::{ActionKind, CallVerdict, Called, CalledWhy, ThoughtStep, TurnState, Voice, Went};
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
/// A tap let go no more than this into a line calls it. A later one, while
/// the line waits for the stream, is for the next line.
pub const TAPPED_INTO_US: u64 = 3_300_000;
/// A tap let go longer ago than this, by the time it is read, is not taken.
pub const TAP_FRESH_US: u64 = 2_000_000;
/// A tap whose hand arrived no later than this after the lamp was last seen
/// speaking stopped it, and is no call.
pub const STOPPED_SPEECH_US: u64 = 40_000;
/// How the stream says, at the start of a step's `listening` answer, that a
/// line was said to the lamp (its record, `deploy/robots/lamp/thought/record.md`).
pub const FOR_ME: &str = "for me:";
/// A line waits this long after its end for the stream's step: a step's 5 s
/// pace with one person there, and about 3 s for the step itself.
pub const STREAM_WITHIN_US: u64 = 8_000_000;
/// A line whose end is never said is given up this long after it began.
const LINE_LONGEST_US: u64 = 60_000_000;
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

    /// A step of the stream (`thought/step`), for the lines still waiting.
    pub fn thought(&mut self, step: &ThoughtStep) {
        for answered in for_the_lamp(step) {
            if let Some(line) = self.lines.iter_mut().find(|line| line.id == answered) {
                line.for_the_lamp = true;
            }
        }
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
                self.called_us = Some(line.ended_us.unwrap_or(now_us));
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
        let tapped = self.taps.iter().any(|&at_us| {
            at_us <= start_us.saturating_add(TAPPED_INTO_US)
                && at_us.saturating_add(TAPPED_BEFORE_US) >= start_us
        });
        // Only what ended before the line began: what the lamp says while the
        // line waits for the stream is not a conversation it was begun in.
        let since = |at: Option<u64>, within: u64| {
            at.and_then(|at_us| start_us.checked_sub(at_us))
                .is_some_and(|gone_us| gone_us <= within)
        };
        let going_on = over_words
            || since(self.words_ended_us, WINDOW_US)
            || since(self.called_us, CALL_CARRIES_US);
        let why = if tapped {
            Some(CalledWhy::Touch)
        } else if going_on {
            Some(CalledWhy::Window)
        } else if score.is_some_and(|score| score >= LEAST_SCORE) {
            Some(CalledWhy::Name)
        } else if line.for_the_lamp {
            Some(CalledWhy::ForMe)
        } else {
            let until_us = line.ended_us.map_or_else(
                || start_us.saturating_add(LINE_LONGEST_US),
                |at_us| at_us.saturating_add(STREAM_WITHIN_US),
            );
            if now_us < until_us {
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
