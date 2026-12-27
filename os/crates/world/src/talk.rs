//! Whether the room is quiet or busy: `world/state`'s `room`.
//!
//! In a busy room people talk to each other, and a lamp that answers whatever seems meant for it
//! answers them. That is told from two things alone: a line somebody said (`hearing/line`), and
//! for whom it was (`call/verdict`). It was the old voice's own to say (`room/state`, from
//! its `room_told.rs`, where each of these numbers was measured); now it doesn't matter which program
//! hears.
use pai_msgs::{Room, SaidTo};
use std::collections::VecDeque;

/// With no talk between people for this long the room is quiet, whatever one person says to the lamp.
const QUIET_AFTER_US: u64 = 300_000_000;
/// This many lines not for the lamp within [`MINUTE_US`], and the room is busy.
const BUSY_RUN: usize = 3;
/// The same from a room known to be quiet: a meeting that begins in one is not taken for talk with it.
const QUIET_ENDS_RUN: usize = 2;
/// A run falls within it, and busy ends this long after the last of the talk, or after the first line
/// for the lamp since.
const MINUTE_US: u64 = 60_000_000;

/// For whom a line was that a person said, as far as the room goes by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum For {
    TheLamp,
    APerson,
    ThePhone,
    /// Themselves, or a pet: a person spoke, and it is no talk between people.
    NoTalk,
    /// Nobody could tell. That is neither a talk nor none.
    NotKnown,
}

impl For {
    /// None of what no person in the room said: a radio, the lamp's own voice, a sound taken for words.
    pub fn of(to_the_lamp: bool, said_to: Option<SaidTo>) -> Option<Self> {
        if to_the_lamp {
            return Some(Self::TheLamp);
        }
        match said_to.unwrap_or(SaidTo::NotKnown) {
            SaidTo::Person => Some(Self::APerson),
            SaidTo::Phone => Some(Self::ThePhone),
            SaidTo::Themselves | SaidTo::Pet => Some(Self::NoTalk),
            SaidTo::NotKnown => Some(Self::NotKnown),
            SaidTo::Radio | SaidTo::Own | SaidTo::Nobody => None,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Talk {
    since_us: Option<u64>,
    /// When the newest lines of the run were said.
    run: VecDeque<u64>,
    last_us: Option<u64>,
    /// The first line for the lamp since the last talk.
    called_us: Option<u64>,
    busy: Option<bool>,
}

impl Talk {
    /// A line was for the lamp.
    pub fn for_the_lamp(&mut self, at_us: u64) {
        self.run.clear();
        self.called_us = self.called_us.or(Some(at_us));
    }

    /// One was for another person. Said `over` the lamp's own words it goes on with the talk of a busy
    /// room, and makes none: somebody may have cut in. So does one of which nobody could tell.
    pub fn for_somebody_else(&mut self, at_us: u64, over: bool) {
        self.last_us = Some(at_us);
        self.called_us = None;
        if !over {
            self.run.truncate(BUSY_RUN - 1);
            self.run.push_front(at_us);
        }
    }

    pub fn room(&mut self, now_us: u64) -> Room {
        let since = *self.since_us.get_or_insert(now_us);
        let ended = |from: u64, after: u64| now_us.saturating_sub(from) >= after;
        let run = match self.busy {
            Some(false) => QUIET_ENDS_RUN,
            _ => BUSY_RUN,
        };
        let first = self.run.get(run - 1).zip(self.run.front());
        if first.is_some_and(|(first, last)| last.saturating_sub(*first) <= MINUTE_US) {
            self.busy = Some(true);
            self.run.clear();
        } else if match self.busy {
            Some(true) => ended(self.called_us.or(self.last_us).unwrap_or(since), MINUTE_US),
            _ => ended(self.last_us.unwrap_or(since), QUIET_AFTER_US),
        } {
            self.busy = Some(false);
            self.run.clear();
        }
        match self.busy {
            None => Room::Unknown,
            Some(true) => Room::Busy,
            Some(false) => Room::Quiet,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    #[test]
    fn a_room_is_busy_while_people_talk_to_each_other_and_a_minute_after() {
        let mut talk = Talk::default();
        assert_eq!(talk.room(0), Room::Unknown);
        talk.for_somebody_else(10 * S, false);
        talk.for_somebody_else(30 * S, false);
        assert_eq!(talk.room(30 * S), Room::Unknown, "two can be chance");
        talk.for_somebody_else(60 * S, false);
        assert_eq!(talk.room(60 * S), Room::Busy);
        // One of them turns to the lamp: a minute from there, however often they go on.
        talk.for_the_lamp(110 * S);
        talk.for_the_lamp(150 * S);
        assert_eq!(talk.room(169 * S), Room::Busy);
        assert_eq!(talk.room(170 * S), Room::Quiet);
        // From quiet, two within a minute.
        talk.for_somebody_else(200 * S, false);
        talk.for_somebody_else(261 * S, false);
        assert_eq!(talk.room(261 * S), Room::Quiet, "more than a minute apart");
        talk.for_somebody_else(300 * S, false);
        assert_eq!(talk.room(300 * S), Room::Busy);
        assert_eq!(
            talk.room(360 * S),
            Room::Quiet,
            "nobody said anything since"
        );
    }

    #[test]
    fn a_room_not_known_is_quiet_after_five_minutes_whatever_one_says_to_the_lamp() {
        let mut talk = Talk::default();
        talk.room(0);
        talk.for_the_lamp(200 * S);
        assert_eq!(talk.room(299 * S), Room::Unknown);
        assert_eq!(talk.room(300 * S), Room::Quiet);
    }

    #[test]
    fn a_line_over_the_lamps_words_keeps_a_busy_room_busy_and_makes_none() {
        let mut talk = Talk::default();
        for at in 1..6 {
            talk.for_somebody_else(at * S, true);
        }
        assert_eq!(talk.room(6 * S), Room::Unknown);
        for at in 10..13 {
            talk.for_somebody_else(at * S, false);
        }
        assert_eq!(talk.room(12 * S), Room::Busy);
        talk.for_somebody_else(60 * S, true);
        assert_eq!(talk.room(119 * S), Room::Busy);
        assert_eq!(talk.room(120 * S), Room::Quiet);
    }
}
