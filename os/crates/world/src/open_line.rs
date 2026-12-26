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
    /// It began in a talk with the lamp, or the lamp was called in it, and nobody has said yet that
    /// it was for somebody else.
    of_the_talk: bool,
}

impl OpenLine {
    fn being_said(&self, now_us: u64) -> bool {
        !self.ended && now_us.saturating_sub(self.said_us) <= TURN_US
    }
}

/// Each by its id: the next line can begin, and end, before the one before it is judged.
#[derive(Clone, Debug, Default)]
pub struct OpenLines(Vec<OpenLine>);

impl OpenLines {
    /// The line `turn` tells of, as it goes on or as it begins, with a talk `open` or not. The end of
    /// one whose beginning wasn't heard, or that is over already, changes nothing.
    pub fn told(&mut self, turn: &HearingTurn, open: bool, at_us: u64) {
        let ended = turn.state == TurnState::Ended;
        if let Some(line) = self.0.iter_mut().find(|line| line.line == turn.line) {
            line.said_us = at_us;
            line.ended = ended;
        } else if !ended {
            // Nobody says two at once: the one before has ended, though its end wasn't heard.
            for before in &mut self.0 {
                before.ended = true;
            }
            self.0.push(OpenLine {
                line: turn.line.clone(),
                said_us: at_us,
                ended,
                of_the_talk: open,
            });
        }
        // Nothing waits for the judgment of one that was of no talk.
        self.0.retain(|line| line.of_the_talk || !line.ended);
        if self.0.len() > PENDING_MOST {
            self.0.remove(0);
        }
    }

    /// The line somebody says now.
    pub fn being_said(&self, now_us: u64) -> Option<&str> {
        let mut said = self.0.iter().filter(|open| open.being_said(now_us));
        said.next_back().map(|open| open.line.as_str())
    }

    /// Whether somebody says another line than `line` now.
    pub fn another_is_said(&self, line: &str, now_us: u64) -> bool {
        (self.0.iter()).any(|open| open.line != line && open.being_said(now_us))
    }

    /// The lamp was called by its name.
    pub fn called(&mut self, now_us: u64) {
        for line in &mut self.0 {
            line.of_the_talk |= line.being_said(now_us);
        }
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

    /// Whether one of them keeps the talk open: while it is said, and from its end until it is judged.
    pub fn keep_the_talk(&self, now_us: u64) -> bool {
        (self.0.iter()).any(|line| line.of_the_talk && (line.ended || line.being_said(now_us)))
    }
}
