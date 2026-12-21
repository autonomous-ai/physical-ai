//! pai-call: was the lamp called? (Brain v3, `docs/call.md`).
//!
//! For each line a person begins (`hearing/turn`), one verdict on
//! `call/verdict`, said before the line's words are known, so the voice
//! sends a line to be transcribed only once it is called. A line is called:
//!
//! - by a **tap** on the head, let go no more than [`TAPPED_BEFORE_US`]
//!   before the line began, or while it is still being judged;
//! - in the conversation's **window**: begun within [`WINDOW_US`] of the
//!   lamp's words played to their end (the voice's `say` or `say.<skill>`
//!   on `robot/outcome`, ended `did`), with none of them cut since; or
//!   within [`CALL_CARRIES_US`] of a line called by its name or a tap;
//! - by its **name**: `pai-name` heard it at [`LEAST_SCORE`] or more,
//!   begun no earlier than [`NAME_BEFORE_US`] before the line and no later
//!   than [`NAME_WAIT_US`] into it.
//!
//! A tap or the window decides at once, at the line's first sign. The name
//! decides as soon as its hearing is read. A line with neither is not
//! called once [`NAME_WAIT_US`] has passed from its start. Each line is
//! judged exactly once, and a line first seen already ended is not judged:
//! its sound is gone.
//!
//! It never reads words. The voice's check for "Hey Lamp" in the
//! transcribed words is the bridge until the detector alone is good enough
//! (the PM, 21 Dec 08:10), and it stays in the voice, because it needs the
//! words this verdict comes before.
use pai_msgs::{CallVerdict, Called, CalledWhy, TurnState, Went};
use std::collections::VecDeque;

/// The bus name pai-call publishes under.
pub const PUBLISHER: &str = "call";
/// The bus name it reads its topics under.
pub const SUBSCRIBER: &str = "call";
/// Every name pai-call publishes under.
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
/// Every name it subscribes under.
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

/// The least a hearing scores to call the lamp: today's voice's bar
/// (`pai_voice::second_look::LEAST_SCORE`).
pub const LEAST_SCORE: f32 = 0.9;
/// The name counts for a line if it began to be heard no more than this
/// before the line began: the name is the first thing said, and the voice
/// takes a moment to be sure someone is speaking (today's voice's
/// `attention::NAME_BEFORE_US`).
pub const NAME_BEFORE_US: u64 = 1_500_000;
/// How long into a line its name may still be heard. The name opens the
/// line within today's voice's `attention::NAME_AT_THE_START_US` (1.3 s),
/// and `pai-name` says its hearing when the name is over. A first value, to
/// be set from the base microphone's recordings before this decides on a
/// lamp: the voice holds a line's sound this long when nothing calls it.
pub const NAME_WAIT_US: u64 = 2_000_000;
/// A line begun within this of the lamp's words played to their end goes
/// on with the conversation: the first builder's "at least 20 s" (today's
/// voice's `follows_on::WITHIN_US`).
pub const WINDOW_US: u64 = 20_000_000;
/// A line begun within this of a call is the call's ("Hey Lamp, what's the
/// weather" … "in Hanoi"): today's voice's `CALL_CARRIES_FOR`.
pub const CALL_CARRIES_US: u64 = 15_000_000;
/// A tap on the head calls a line begun no more than this after it: the tap
/// asks the lamp to listen, and the person may take a breath first (today's
/// voice's `attention::TAPPED_BEFORE_US`).
pub const TAPPED_BEFORE_US: u64 = 8_000_000;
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
}

/// Was the lamp called? Fed what is read, it gives each line's verdict
/// once ([`Call::take`]).
#[derive(Debug, Default)]
pub struct Call {
    lines: VecDeque<Line>,
    /// Each hearing of the name: when it began, and its score.
    hearings: VecDeque<(u64, f32)>,
    /// When each tap on the head was let go.
    taps: VecDeque<u64>,
    /// When the lamp's words last played to their end; none after a cut.
    words_ended_us: Option<u64>,
    /// When the last line called by name or a tap was judged.
    called_us: Option<u64>,
}

impl Call {
    pub fn new() -> Self {
        Self::default()
    }

    /// A line's state on `hearing/turn`: a line not seen before begins at
    /// `since_us`, unless it is first seen ended.
    pub fn turn(&mut self, line: &str, state: TurnState, since_us: u64) {
        if self.lines.iter().any(|known| known.id == line) {
            return;
        }
        self.lines.push_back(Line {
            id: line.to_owned(),
            start_us: since_us,
            // Its sound is gone: nothing waits on its verdict.
            judged: state == TurnState::Ended,
        });
        while self.lines.len() > LINES_KEPT {
            self.lines.pop_front();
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

    /// A tap on the head (`controls/touch`), let go at `at_us`.
    pub fn tapped(&mut self, at_us: u64) {
        self.taps.push_back(at_us);
        while self.taps.len() > TAPS_KEPT {
            self.taps.pop_front();
        }
    }

    /// How the lamp's words ended (the voice's `say` on `robot/outcome`):
    /// played to their end, the window opens from then; cut, it closes, so
    /// the first line after a stop is no follow-on.
    pub fn said(&mut self, went: Went, at_us: u64) {
        match went {
            Went::Did => self.words_ended_us = Some(at_us),
            Went::Cut => self.words_ended_us = None,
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
        let waiting: Vec<(usize, u64)> = self
            .lines
            .iter()
            .enumerate()
            .filter(|(_, line)| !line.judged)
            .map(|(index, line)| (index, line.start_us))
            .collect();
        for (index, start_us) in waiting {
            let Some((called, score)) = self.judge(start_us, now_us) else {
                continue;
            };
            if matches!(called.why, Some(CalledWhy::Name | CalledWhy::Touch)) {
                self.called_us = Some(now_us);
            }
            let line = &mut self.lines[index];
            line.judged = true;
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

    /// The verdict on a line begun at `start_us`, at `now_us`, and the best
    /// hearing of the name in its window, called or not (a near miss shows,
    /// for the detector's tuning). None while it can still be called by its
    /// name.
    fn judge(&self, start_us: u64, now_us: u64) -> Option<(Called, Option<f32>)> {
        let score = self
            .hearings
            .iter()
            .filter(|&&(began_us, _)| {
                began_us.saturating_add(NAME_BEFORE_US) >= start_us
                    && began_us <= start_us.saturating_add(NAME_WAIT_US)
            })
            .map(|&(_, score)| score)
            .reduce(f32::max);
        let tapped = self
            .taps
            .iter()
            .any(|&at_us| at_us <= now_us && at_us.saturating_add(TAPPED_BEFORE_US) >= start_us);
        let going_on = self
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
        } else if now_us >= start_us.saturating_add(NAME_WAIT_US) {
            None
        } else {
            return None;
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
