//! Whether visits are counted (#1670, docs/eyes.md, "How familiar a
//! remembered person is"): only while the owner's opt-in to seen activity
//! stands, as the loop that sees for the skills holds it on its own thread
//! ([`pai_seen::standing::Standing`], docs/seen.md). The look loop reads it
//! at every turn and never waits: one lock no one holds for longer than a
//! comparison. Off until a yes; a no, or a yes not said again within 3 s,
//! turns it off.
/// A change the look loop acts on: visits counted from this turn, or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// Counted from this turn: the journal says so.
    Counted,
    /// Not counted from this turn: nothing is counted, written or said, and
    /// `humans/familiar` says nobody once, at once.
    Stopped,
}

/// Whether the look loop counts visits, as it last read [`Standing::on`](pai_seen::standing::Standing::on):
/// off as the eyes start.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counting {
    counted: bool,
}

impl Counting {
    /// At the top of each turn of the look loop, with whether the opt-in stands now:
    /// the change, if it is one.
    pub fn turn(&mut self, on: bool) -> Option<Turn> {
        if on == self.counted {
            return None;
        }
        self.counted = on;
        Some(if on { Turn::Counted } else { Turn::Stopped })
    }

    /// Whether visits are counted in this turn.
    pub fn counted(&self) -> bool {
        self.counted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Bus;
    use pai_msgs::{FamiliarLevel, HumanFamiliar};
    use pai_seen::standing::Standing;
    use std::time::Duration;

    /// A turn changes only on a change, and starts off.
    #[test]
    fn a_turn_is_a_change_only() {
        let mut counting = Counting::default();
        assert!(!counting.counted());
        assert_eq!(counting.turn(false), None);
        assert_eq!(counting.turn(true), Some(Turn::Counted));
        assert_eq!(counting.turn(true), None);
        assert!(counting.counted());
        assert_eq!(counting.turn(false), Some(Turn::Stopped));
        assert_eq!(counting.turn(false), None);
        assert!(!counting.counted());
    }

    /// Opting in and out while the eyes run, as their look loop does it
    /// (main.rs): each turn reads whether the opt-in stands, a level is said
    /// only while counted, and a stop says nobody at once. Nothing is said
    /// before the yes, and no level after a no until the next yes. Twice, so
    /// it comes back on and goes off again in the same run.
    #[test]
    fn opting_in_and_out_while_the_loop_runs_says_levels_only_while_counted() {
        let root = std::env::temp_dir().join(format!("visits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap().rescan_every(Duration::ZERO);
        let mut hears = bus
            .subscribe_typed(HumanFamiliar::TOPIC, "test", HumanFamiliar::TYPE)
            .unwrap();
        let mut out = crate::bus_out::BusOut::on(&bus).unwrap();
        out.say_familiar(&bus).unwrap();
        let standing = Standing::default();
        let mut counting = Counting::default();
        let mut turns = Vec::new();
        for step in 0..40u32 {
            match step {
                5 | 25 => standing.say(true),
                15 | 35 => standing.say(false),
                _ => {}
            }
            if let Some(turn) = counting.turn(standing.on()) {
                turns.push((step, turn));
                if turn == Turn::Stopped {
                    out.familiar(None, pai_bus::monotonic_us());
                }
            }
            if counting.counted() && step % 3 == 0 {
                out.familiar(Some(FamiliarLevel::Regular), pai_bus::monotonic_us());
            }
        }
        assert_eq!(
            turns,
            [
                (5, Turn::Counted),
                (15, Turn::Stopped),
                (25, Turn::Counted),
                (35, Turn::Stopped)
            ],
            "each in the very turn the opt-in changed"
        );
        let mut runs: Vec<(bool, usize)> = Vec::new();
        while let Some(message) = hears.recv(Duration::from_millis(100)).unwrap() {
            let level = message.parse::<HumanFamiliar>().unwrap().level.is_some();
            match runs.last_mut() {
                Some((was, count)) if *was == level => *count += 1,
                _ => runs.push((level, 1)),
            }
        }
        let shape: Vec<bool> = runs.iter().map(|(level, _)| *level).collect();
        assert_eq!(shape, [true, false, true, false], "{runs:?}");
        assert!(
            runs.iter().all(|(level, count)| *level || *count == 1),
            "{runs:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
