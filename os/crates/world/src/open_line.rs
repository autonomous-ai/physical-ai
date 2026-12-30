//! The lines of a talk with the lamp that aren't over (`hearing/turn`): the one somebody is saying,
//! and those that wait for their words or to be judged. The hearing says a turn for every line in the
//! room, a television's too, so that one is open doesn't yet make it one said to the lamp: it is of
//! the talk it began in, or of the call that came in it.
use crate::PENDING_MOST;
use crate::contract::TURN_US;
use pai_msgs::{HearingTurn, TurnState};

#[derive(Clone, Debug, PartialEq, Eq)]
struct OpenLine {
    line: String,
    /// When the hearing last said it.
    said_us: u64,
    ended: bool,
    /// It is said by a voice that was there before somebody called the lamp, and goes on (0.331): a radio's,
    /// say. It is of no talk with the lamp, until somebody calls in the middle of it.
    goes_on: bool,
    /// It began in a talk with the lamp, or the lamp was called in it, and nobody has said yet that
    /// it was for somebody else.
    of_the_talk: bool,
    /// The line whose call alone made it one of the talk: its own, or one that was called in as this one began.
    by_the_call: Option<String>,
}

impl OpenLine {
    fn being_said(&self, now_us: u64) -> bool {
        !self.ended && now_us.saturating_sub(self.said_us) <= TURN_US
    }

    fn is_talk(&self) -> bool {
        self.of_the_talk && !self.goes_on
    }
}

/// Each by its id: the next line can begin, and end, before the one before it is judged.
#[derive(Clone, Debug, Default)]
pub struct OpenLines(Vec<OpenLine>);

impl OpenLines {
    /// The line `turn` tells of, as it goes on or as it begins, with a talk `open` or not, and that by the call in the line `by` alone. The
    /// end of one whose beginning wasn't heard, or that is over already, changes nothing.
    pub fn told(&mut self, turn: &HearingTurn, open: bool, by: Option<&str>, at_us: u64) {
        let ended = turn.state == TurnState::Ended;
        let goes_on = turn.state == TurnState::GoesOn;
        if let Some(line) = self.0.iter_mut().find(|line| line.line == turn.line) {
            line.said_us = at_us;
            line.ended = ended;
            line.goes_on = goes_on || ended && line.goes_on;
        } else if !ended {
            // Nobody says two at once: the one before has ended, though its end wasn't heard.
            for before in &mut self.0 {
                before.ended = true;
            }
            self.0.push(OpenLine {
                line: turn.line.clone(),
                said_us: at_us,
                ended,
                goes_on,
                of_the_talk: open,
                by_the_call: by.filter(|_| open).map(str::to_owned),
            });
        }
        // Nothing waits for the judgment of one that was of no talk.
        self.0.retain(|line| line.is_talk() || !line.ended);
        if self.0.len() > PENDING_MOST {
            self.0.remove(0);
        }
    }

    /// Whether somebody says another line than `line` now.
    pub fn another_is_said(&self, line: &str, now_us: u64) -> bool {
        (self.0.iter()).any(|open| open.line != line && open.being_said(now_us))
    }

    /// The lamp was called by its name in `line`. Another one said beside it, by whoever began to speak in the same
    /// moment, is none of that call.
    pub fn called(&mut self, line: &str) {
        for open in (self.0.iter_mut()).filter(|open| open.line == line) {
            if !open.of_the_talk || open.by_the_call.is_some() {
                (open.of_the_talk, open.by_the_call) = (true, Some(line.to_owned()));
            }
        }
    }

    /// The call in `line` was none after all, and they still say it: it is what it was before. False once it has ended: then it is
    /// judged for good in a moment.
    pub fn not_called(&mut self, line: &str) -> bool {
        let mut open = self.0.iter().filter(|open| open.line == line);
        let Some(open) = open.next() else { return true };
        if open.ended {
            return false;
        }
        self.drew_in(line);
        true
    }

    /// The call in `line` was none: what only that call had made one of the talk is of none, `line` itself and whatever began meanwhile. Among
    /// people the next line begins at once, and it kept the talk open for 10 s where the call had stood for 2 (29 Dec, #13080).
    pub fn drew_in(&mut self, line: &str) {
        for open in &mut self.0 {
            if open.by_the_call.as_deref() == Some(line) {
                (open.of_the_talk, open.by_the_call) = (false, None);
            }
        }
        self.0.retain(|line| line.is_talk() || !line.ended);
    }

    /// Nothing more is to come of `line`.
    pub fn done(&mut self, line: &str) {
        self.0.retain(|open| open.line != line);
    }

    /// The hearing is gone: only a line whose words are there, by `whole`, is still judged.
    pub fn hearing_gone(&mut self, whole: impl Fn(&str) -> bool) {
        self.0.retain(|line| whole(&line.line));
    }

    /// The mind is gone, which judges each line once: only one still being said is judged by the next.
    pub fn mind_gone(&mut self) {
        self.0.retain(|line| !line.ended);
    }

    /// Whether one of them has ended and its words, by `whole`, aren't there yet.
    pub fn owes_words(&self, whole: impl Fn(&str) -> bool) -> bool {
        self.0.iter().any(|line| line.ended && !whole(&line.line))
    }

    /// Whether the line somebody says now is one of a talk with the lamp.
    pub fn said_in_a_talk(&self, now_us: u64) -> bool {
        (self.0.iter()).any(|line| line.is_talk() && line.being_said(now_us))
    }

    /// Whether one of them keeps a talk open that no call alone has made it one of.
    pub fn of_a_talk_by_itself(&self, now_us: u64) -> bool {
        (self.0.iter())
            .filter(|line| line.is_talk() && line.by_the_call.is_none())
            .any(|line| line.ended || line.being_said(now_us))
    }

    /// Whether one of them keeps the talk open: while it is said, and from its end until it is judged.
    pub fn keep_the_talk(&self, now_us: u64) -> bool {
        (self.0.iter()).any(|line| line.is_talk() && (line.ended || line.being_said(now_us)))
    }
}
