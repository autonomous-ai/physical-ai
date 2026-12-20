//! `hearing/turn` and `hearing/line` from what the voice already says, with
//! the voice unchanged (Brain v3, `docs/brain-v3-contract.md`; beside the
//! outcome bridge, `outcome.rs`). When the voice comes to say them itself,
//! this part goes quiet ([`Hearing::voice_says_it`]) and is then deleted.
//!
//! - **The turn** comes from `voice/activity`, whether the person is
//!   speaking in the voice's listening turn (`PAI_EXPRESSION_OUT=on` on
//!   every lamp): a line opens at the first speech, pauses when speech
//!   stops, resumes when it starts again, and ends when the voice leaves
//!   listening, the person's words are heard whole, or the voice stops
//!   saying its activity. While a line is open the turn is said every
//!   100 ms, and once more as it ends.
//! - **The line** is said twice: as it opens (not final, with what is known
//!   of the call then: the name heard, or a touch) and when it is over
//!   (final, with the voice's verdict on it, `voice/turn`: answered is a line
//!   said to the lamp; held back, or no verdict, is not).
//!
//! No words, no names: ids, states and times only. A line's id is new
//! across restarts: this process's start tag and a count.
use pai_msgs::{
    Called, CalledWhy, HearingLine, HearingTurn, PersonActivity, Speech, TurnState, TurnVerdict,
    Voice, VoiceState, VoiceTurn,
};
use std::collections::VecDeque;

/// The turn is said this often while a line is open (the contract's 100 ms).
pub const TURN_EVERY_US: u64 = 100_000;
/// The voice says its activity every 100 ms while it listens: none for this
/// long, and the line is over (a voice that stopped leaves no line open).
pub const ACTIVITY_GONE_US: u64 = 1_000_000;
/// The name heard this soon before a line, or during it, called it.
pub const NAME_CALLS_US: u64 = 5_000_000;
/// A touch this soon before a line opened it (the voice listens at a tap).
pub const TOUCH_CALLS_US: u64 = 10_000_000;
/// A line whose words were heard whole waits this long for the voice's
/// verdict; with none by then it was not taken as said to the lamp.
pub const VERDICT_WAIT_US: u64 = 3_000_000;
/// At most this many lines wait for a verdict.
pub const WAITING_MOST: usize = 8;

/// The line that is open.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Open {
    line: String,
    /// The voice's session and request it was heard in.
    session: String,
    request: u64,
    state: TurnState,
    since_us: u64,
    start_us: u64,
    activity_at: u64,
    said_at: Option<u64>,
    /// What the line was last said to be called by.
    called: Called,
}

/// A line over, waiting for its verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Waiting {
    line: String,
    request: u64,
    start_us: u64,
    ended_at: u64,
}

/// The bridge's state.
#[derive(Clone, Debug, Default)]
pub struct Hearing {
    tag: String,
    serial: u64,
    open: Option<Open>,
    waiting: VecDeque<Waiting>,
    name_at: Option<u64>,
    touch_at: Option<u64>,
    quiet: bool,
    turns: Vec<HearingTurn>,
    lines: Vec<HearingLine>,
}

impl Hearing {
    /// The bridge, its ids carrying `tag` (the publisher's start tag: up to
    /// 16 of its letters and digits).
    pub fn new(tag: &str) -> Self {
        let tag: String = tag
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(16)
            .collect::<String>()
            .to_ascii_lowercase();
        Self {
            tag: if tag.is_empty() { "world".into() } else { tag },
            ..Self::default()
        }
    }

    /// The voice says the turn itself: from now on this bridge says nothing.
    pub fn voice_says_it(&mut self) {
        self.quiet = true;
        self.open = None;
        self.waiting.clear();
        self.turns.clear();
        self.lines.clear();
    }

    pub fn quiet(&self) -> bool {
        self.quiet
    }

    /// The turns and lines to say, oldest first.
    pub fn take(&mut self) -> (Vec<HearingTurn>, Vec<HearingLine>) {
        (
            std::mem::take(&mut self.turns),
            std::mem::take(&mut self.lines),
        )
    }

    /// The person's activity in the voice's listening turn (`voice/activity`).
    pub fn activity(&mut self, activity: &PersonActivity, at_us: u64) {
        if self.quiet {
            return;
        }
        let same = self.open.as_ref().is_some_and(|open| {
            open.session == activity.session_id && open.request == activity.request
        });
        if !same && self.open.is_some() {
            self.end(at_us);
        }
        if activity.speaking {
            match &mut self.open {
                None => self.begin(activity, at_us),
                Some(open) => {
                    open.activity_at = at_us;
                    if open.state == TurnState::Pausing {
                        open.state = TurnState::Resumed;
                        open.since_us = at_us;
                        open.said_at = None;
                    }
                }
            }
        } else if let Some(open) = &mut self.open {
            open.activity_at = at_us;
            if matches!(open.state, TurnState::Speaking | TurnState::Resumed) {
                open.state = TurnState::Pausing;
                open.since_us = at_us;
                open.said_at = None;
            }
        }
    }

    /// The voice's state (`voice/state`): out of listening, the line is over.
    pub fn voice_state(&mut self, state: &VoiceState, at_us: u64) {
        if state.state != Voice::Listening && self.open.is_some() {
            self.end(at_us);
        }
    }

    /// What was heard (`voice/heard`): words heard whole end their line.
    pub fn heard(&mut self, speech: &Speech, at_us: u64) {
        if !speech.finished {
            return;
        }
        let Some(request) = speech.request else {
            return;
        };
        if self
            .open
            .as_ref()
            .is_some_and(|open| open.request == request)
        {
            self.end(at_us);
        }
    }

    /// The voice's verdict on a turn (`voice/turn`): its line, final.
    pub fn verdict(&mut self, turn: &VoiceTurn, at_us: u64) {
        if self
            .open
            .as_ref()
            .is_some_and(|open| open.request == turn.request)
        {
            self.end(at_us);
        }
        if let Some(at) = self.waiting.iter().position(|w| w.request == turn.request) {
            let waiting = self.waiting.remove(at).expect("found");
            let called = match turn.verdict {
                TurnVerdict::Answered => self
                    .called_between(waiting.start_us, waiting.ended_at)
                    .unwrap_or(Called {
                        open: true,
                        why: Some(CalledWhy::Window),
                    }),
                TurnVerdict::HeldBack => not_called(),
            };
            self.say_line(&waiting.line, true, called, waiting.start_us);
        }
    }

    /// Its name heard (`name/heard`). Heard while a line is open (the name
    /// often comes a moment after the first speech opened it), the line is
    /// said again, not final, now called: a reader turns to the caller at
    /// once, not when the line is over.
    pub fn name_heard(&mut self, at_us: u64) {
        self.name_at = Some(at_us);
        self.called_now(CalledWhy::Name);
    }

    /// A hand on the lamp (`controls/touch`): as the name.
    pub fn touch(&mut self, at_us: u64) {
        self.touch_at = Some(at_us);
        self.called_now(CalledWhy::Touch);
    }

    fn called_now(&mut self, why: CalledWhy) {
        if self.quiet {
            return;
        }
        let Some(open) = &mut self.open else {
            return;
        };
        if open.called.open {
            return;
        }
        open.called = Called {
            open: true,
            why: Some(why),
        };
        let (line, called, start_us) = (open.line.clone(), open.called, open.start_us);
        self.say_line(&line, false, called, start_us);
    }

    /// Time goes on: the open line's turn is said every 100 ms, a line whose
    /// voice went quiet ends, and a line that waited long enough for its
    /// verdict is said as not called.
    pub fn tick(&mut self, now_us: u64) {
        if self.quiet {
            return;
        }
        if self
            .open
            .as_ref()
            .is_some_and(|open| now_us.saturating_sub(open.activity_at) >= ACTIVITY_GONE_US)
        {
            self.end(now_us);
        }
        if let Some(open) = &mut self.open
            && open
                .said_at
                .is_none_or(|at| now_us.saturating_sub(at) >= TURN_EVERY_US)
        {
            open.said_at = Some(now_us);
            self.turns.push(HearingTurn {
                line: open.line.clone(),
                state: open.state,
                since_us: open.since_us,
                request: Some(open.request),
            });
        }
        while let Some(first) = self.waiting.front() {
            if now_us.saturating_sub(first.ended_at) < VERDICT_WAIT_US {
                break;
            }
            let waiting = self.waiting.pop_front().expect("front");
            self.say_line(&waiting.line, true, not_called(), waiting.start_us);
        }
    }

    fn begin(&mut self, activity: &PersonActivity, at_us: u64) {
        self.serial += 1;
        let tag = if self.tag.is_empty() {
            "world"
        } else {
            &self.tag
        };
        let line = format!("{tag}-line-{}", self.serial);
        let called = self.called(at_us).unwrap_or_else(not_called);
        self.say_line(&line, false, called, at_us);
        self.open = Some(Open {
            called,
            line,
            session: activity.session_id.clone(),
            request: activity.request,
            state: TurnState::Speaking,
            since_us: at_us,
            start_us: at_us,
            activity_at: at_us,
            said_at: None,
        });
    }

    /// The open line ends at `at_us`: its turn is said once more, as ended,
    /// and it waits for its verdict.
    fn end(&mut self, at_us: u64) {
        let Some(open) = self.open.take() else {
            return;
        };
        self.turns.push(HearingTurn {
            line: open.line.clone(),
            state: TurnState::Ended,
            since_us: at_us.max(open.since_us),
            request: Some(open.request),
        });
        self.waiting.push_back(Waiting {
            line: open.line,
            request: open.request,
            start_us: open.start_us,
            ended_at: at_us,
        });
        while self.waiting.len() > WAITING_MOST {
            let dropped = self.waiting.pop_front().expect("over");
            self.say_line(&dropped.line, true, not_called(), dropped.start_us);
        }
    }

    /// What called a line begun at `start_us`, if anything is known to: the
    /// name heard just before it or since, else a touch just before it.
    fn called(&self, start_us: u64) -> Option<Called> {
        self.called_between(start_us, u64::MAX)
    }

    /// As [`Self::called`], for a line that ended at `until_us`: a name or a
    /// touch after its end is the next line's, never this one's.
    fn called_between(&self, start_us: u64, until_us: u64) -> Option<Called> {
        let near = |at: Option<u64>, before: u64| {
            at.is_some_and(|at| at.saturating_add(before) >= start_us && at <= until_us)
        };
        if near(self.name_at, NAME_CALLS_US) {
            Some(Called {
                open: true,
                why: Some(CalledWhy::Name),
            })
        } else if near(self.touch_at, TOUCH_CALLS_US) {
            Some(Called {
                open: true,
                why: Some(CalledWhy::Touch),
            })
        } else {
            None
        }
    }

    fn say_line(&mut self, line: &str, r#final: bool, called: Called, start_us: u64) {
        let said = HearingLine {
            line: line.to_owned(),
            r#final,
            called,
            who: None,
            start_us: start_us.max(1),
        };
        if said.check().is_ok() {
            self.lines.push(said);
        }
    }
}

fn not_called() -> Called {
    Called {
        open: false,
        why: None,
    }
}

#[cfg(test)]
mod tests;
