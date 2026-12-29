//! The ear's open line (`hearing/turn`), for Light-ASD alone: which seconds the lips are read in. The eyes' own detector is sure of
//! near, clear voices only: on 28 Dec the lips of a face turned to the lamp were read in 92 of 102 loud lines and in 22 of 48 softer
//! ones, for the ear had a line and the eyes heard nobody (`tools/brain-counts/who-looks-who-speaks`, #13080). `pai-world` holds
//! what is read against the ear's lines, so the ear says when to read.
//!
//! It says no more than that. That a face is `speaking`, and since when its reads are put together for that, stays with the eyes' own
//! detector ([`crate::own_speech`]): by the ear's lines 48 of 181 that the face didn't say were named theirs, by its own 22.
//!
//! And only where the eyes listened and heard nobody. While the lamp speaks they don't listen, and what a person says over its voice
//! comes with part of it taken out: lips held against that may fit so badly that `pai-world` says nobody in view said it, of
//! somebody who sits right there (Reviewer 4 on #13080, 29 Dec). A line that began over the lamp's voice and goes on behind it begins
//! for the lips where the eyes listen again: from its first word on, whole seconds from before that were read late in 13 of 25 such
//! lines (Rooms 16).
use crate::own_speech::Heard;
use pai_bus::{Bus, Message};
use pai_msgs::{HearingTurn, TurnState};

#[derive(Default)]
pub struct EarsLine {
    /// The line open last, and when its first word began as the ear first told it: `since_us` is of its newest state.
    line: Option<(String, u64)>,
}

impl EarsLine {
    /// When the line began that a picture is in: the eyes' own, by what they `heard` as it was taken, else the ear's.
    /// They have listened without a break `since_us`.
    pub fn of_picture(
        &mut self,
        (heard, since_us): (Heard, u64),
        bus: Option<&Bus>,
        now_us: u64,
    ) -> Option<u64> {
        match heard {
            Heard::Line(began) => Some(began),
            Heard::Nobody => Some(self.began(bus?, now_us)?.max(since_us)),
            Heard::NotListening => None,
        }
    }

    /// When the line began in which somebody speaks at `now_us`, by what `bus` has kept.
    fn began(&mut self, bus: &Bus, now_us: u64) -> Option<u64> {
        self.told(bus.latest(HearingTurn::TOPIC).ok()??, now_us)
    }

    fn told(&mut self, message: Message, now_us: u64) -> Option<u64> {
        let lasts_us = HearingTurn::LASTS.as_micros() as u64;
        if now_us.saturating_sub(message.header.at_us) > lasts_us {
            return None;
        }
        self.of(message.parse().ok()?)
    }

    fn of(&mut self, turn: HearingTurn) -> Option<u64> {
        // A pause ends the reading a second later, as the end of a line does (`asd::LINE_TAIL_US`).
        let speaks = match turn.state {
            TurnState::Speaking | TurnState::Resumed | TurnState::GoesOn => true,
            TurnState::Pausing | TurnState::Ended => false,
        };
        if self
            .line
            .as_ref()
            .is_none_or(|(line, _)| *line != turn.line)
        {
            self.line = Some((turn.line, turn.since_us));
        }
        self.line
            .as_ref()
            .filter(|_| speaks)
            .map(|(_, began)| *began)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(line: &str, state: TurnState, since_us: u64) -> HearingTurn {
        HearingTurn {
            line: line.into(),
            state,
            since_us,
            request: None,
            words: None,
            began_after: false,
            a_voice: None,
        }
    }

    /// From its first word on, however often they pause, and not in the pauses.
    #[test]
    fn a_line_is_read_from_where_it_began_while_somebody_speaks() {
        use TurnState::*;
        let mut ear = EarsLine::default();
        for (line, state, since_us, began) in [
            ("l-1", Speaking, 100, Some(100)),
            ("l-1", Pausing, 300, None),
            ("l-1", Resumed, 500, Some(100)),
            ("l-1", GoesOn, 700, Some(100)),
            ("l-1", Ended, 900, None),
            ("l-2", GoesOn, 1_000, Some(1_000)),
        ] {
            assert_eq!(
                ear.of(turn(line, state, since_us)),
                began,
                "{line} {state:?}"
            );
        }
    }

    /// Said every 100 ms: an ear that went away leaves no line open.
    #[test]
    fn a_line_nobody_says_any_more_is_over() {
        let dir = std::env::temp_dir().join(format!("ears-line-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bus = Bus::new(&dir).unwrap();
        let mut ear = EarsLine::default();
        assert_eq!(ear.began(&bus, 1), None, "no ear at all");
        let mut says = bus
            .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "test")
            .unwrap();
        let at_us = pai_ipc::monotonic_us();
        let began = at_us - 200_000;
        says.publish_json(at_us, &turn("l-1", TurnState::Speaking, began))
            .unwrap();
        assert_eq!(ear.began(&bus, at_us + 400_000), Some(began));
        // Its own ears go first, and where they don't listen, as the lamp speaks, nobody is asked.
        // A line from before they listened again begins there.
        for (heard, line) in [
            ((Heard::Line(7), 5), Some(7)),
            ((Heard::Nobody, 5), Some(began)),
            ((Heard::Nobody, began + 90_000), Some(began + 90_000)),
            ((Heard::NotListening, 0), None),
        ] {
            assert_eq!(ear.of_picture(heard, Some(&bus), at_us), line, "{heard:?}");
        }
        assert_eq!(ear.of_picture((Heard::Nobody, 5), None, at_us), None);
        assert_eq!(ear.began(&bus, at_us + 600_000), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
