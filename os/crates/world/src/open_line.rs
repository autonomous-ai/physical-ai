//! The line somebody is saying (`hearing/turn`), and whether it is part of a talk with the lamp. The
//! hearing says a turn for every line in the room, a television's too, so that one is open doesn't
//! yet make it one said to the lamp: it is of the talk it began in, or of the call that came in it.
use crate::contract::TURN_US;
use pai_msgs::{HearingTurn, TurnState};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenLine {
    line: String,
    /// When the hearing last said it.
    said_us: u64,
    ended: bool,
    /// It began in a talk with the lamp, or the lamp was called in it, and nobody has said yet that
    /// it was for somebody else.
    of_the_talk: bool,
}

impl OpenLine {
    /// The line `turn` tells of: `was` as it goes on, or a new one, begun with a talk `open` or not.
    /// None for the end of one whose beginning wasn't heard.
    pub fn told(was: Option<Self>, turn: &HearingTurn, open: bool, at_us: u64) -> Option<Self> {
        let ended = turn.state == TurnState::Ended;
        match was.filter(|was| was.line == turn.line) {
            Some(was) => Some(Self {
                said_us: at_us,
                ended,
                ..was
            }),
            None => (!ended).then(|| Self {
                line: turn.line.clone(),
                said_us: at_us,
                ended,
                of_the_talk: open,
            }),
        }
    }

    pub fn is(&self, line: &str) -> bool {
        self.line == line
    }

    fn being_said(&self, now_us: u64) -> bool {
        !self.ended && now_us.saturating_sub(self.said_us) <= TURN_US
    }

    /// The lamp was called by its name.
    pub fn called(&mut self, now_us: u64) {
        self.of_the_talk |= self.being_said(now_us);
    }

    /// Nobody says it any more: it waits for its words, or to be judged.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Whether it keeps the talk open: while it is said, and from its end until it is judged.
    pub fn keeps_the_talk(&self, now_us: u64) -> bool {
        self.of_the_talk && (self.ended || self.being_said(now_us))
    }
}
