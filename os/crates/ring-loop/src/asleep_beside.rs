//! Whether the lamp sleeps, by `world/state`'s `now.asleep`, held beside `expression/state`'s own word.
//!
//! For one build both are read, and the old way, `expression/state`, decides alone ([`crate::ring_night`], [`crate::ring_update`]).
//! The journal says how they stand: at their first word, whenever the lamp falls asleep or wakes, with how far one was behind the other, and where they
//! go on saying two things. Then the old way goes, and this file with it.
use pai_bus::{Bus, Subscriber};
use pai_msgs::WorldState;
use serde::Deserialize;
use std::{io, time::Duration};

/// Its name on the bus.
const NAME: &str = "light_ring_asleep";

/// What `world/state` says of it, and no more of the world.
#[derive(Deserialize)]
struct Said {
    #[serde(default)]
    signals: Signals,
}

#[derive(Default, Deserialize)]
struct Signals {
    #[serde(default)]
    now: Now,
}

#[derive(Default, Deserialize)]
struct Now {
    #[serde(default)]
    asleep: Option<bool>,
}

/// The world's word, read as it comes.
pub struct ByTheWorld {
    states: Subscriber,
    /// The last, and until when it is good.
    last: Option<(Option<bool>, u64)>,
}

impl ByTheWorld {
    pub fn on(bus: &Bus) -> io::Result<Self> {
        Ok(Self {
            states: bus.subscribe_typed(WorldState::TOPIC, NAME, WorldState::TYPE)?,
            last: None,
        })
    }

    /// Whether the lamp sleeps, by the world as it stands at `now_us`; none while it doesn't say, which is
    /// never taken for "awake": read at a wrong place it would agree with a lamp that's awake for ever (Light and Welcome, #13392).
    pub fn says(&mut self, now_us: u64) -> Option<bool> {
        while let Ok(Some(state)) = self.states.recv(Duration::ZERO) {
            if state.header.source == WorldState::SOURCE
                && !state.expired
                && let Ok(said) = state.parse::<Said>()
            {
                let lasts_us = WorldState::LASTS.as_micros() as u64;
                self.last = Some((said.signals.now.asleep, now_us + lasts_us));
            }
        }
        self.last
            .filter(|(_, until_us)| now_us < *until_us)
            .and_then(|(asleep, _)| asleep)
    }
}

/// How the two stand to each other.
#[derive(Debug, Default)]
pub struct Beside {
    /// Since when they say two things.
    apart_us: Option<u64>,
    /// What both said when the journal was last told so.
    agreed: Option<bool>,
    /// The journal was told that they say two things.
    told: bool,
}

impl Beside {
    /// To be asked at each look: the journal's line, if there is one. One of the two is always a moment ahead, so that they differ counts once it has
    /// stood for as long as the world takes to say itself anew.
    pub fn look(&mut self, own: bool, world: Option<bool>, now_us: u64) -> Option<String> {
        if world == Some(own) {
            let apart_us = self.apart_us.take();
            let told = std::mem::take(&mut self.told);
            if self.agreed == Some(own) && !told {
                return None;
            }
            self.agreed = Some(own);
            let how = if own { "asleep" } else { "awake" };
            let ms = apart_us.map_or(0, |since| now_us.saturating_sub(since) / 1_000);
            return Some(format!(
                "asleep or not, by expression/state and world/state: the same by both, {how}, one {ms} ms behind the other"
            ));
        }
        let since_us = *self.apart_us.get_or_insert(now_us);
        let stood = u128::from(now_us.saturating_sub(since_us)) >= WorldState::EVERY.as_micros();
        if !stood || self.told {
            return None;
        }
        self.told = true;
        let what = match world {
            None => "NOT SAID by the world",
            Some(true) => "ANOTHER, asleep by the world alone",
            Some(false) => "ANOTHER, asleep by its own topic alone",
        };
        Some(format!(
            "asleep or not, by expression/state and world/state: {what}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::WorldNow;

    const MS: u64 = 1_000;

    #[test]
    fn each_turn_is_told_once_with_how_far_one_was_behind() {
        let mut beside = Beside::default();
        let first = beside.look(false, Some(false), 0).unwrap();
        assert!(first.contains("the same by both, awake"), "{first}");
        for at in 1..50 {
            assert_eq!(beside.look(false, Some(false), at * 100 * MS), None);
        }
        // It falls asleep: the world says so two looks later.
        assert_eq!(beside.look(true, Some(false), 5_000 * MS), None);
        assert_eq!(beside.look(true, Some(false), 5_100 * MS), None);
        let asleep = beside.look(true, Some(true), 5_200 * MS).unwrap();
        assert!(
            asleep.contains("both, asleep, one 200 ms behind"),
            "{asleep}"
        );
        assert_eq!(beside.look(true, Some(true), 5_300 * MS), None);
    }

    #[test]
    fn what_goes_on_differing_is_told_as_it_begins_and_as_it_ends() {
        for (own, world, what) in [
            (true, Some(false), "asleep by its own topic alone"),
            (false, Some(true), "asleep by the world alone"),
            (true, None, "NOT SAID"),
            (false, None, "NOT SAID"),
        ] {
            let mut beside = Beside::default();
            beside.look(own, Some(own), 0).unwrap();
            assert_eq!(beside.look(own, world, 100 * MS), None);
            assert_eq!(beside.look(own, world, 900 * MS), None, "not yet");
            let line = beside.look(own, world, 1_100 * MS).unwrap();
            assert!(line.contains(what), "{line}");
            assert_eq!(beside.look(own, world, 9_000 * MS), None, "once");
            let line = beside.look(own, Some(own), 9_100 * MS).unwrap();
            assert!(line.contains("the same by both"), "{line}");
        }
    }

    /// Read from what `pai-world` itself says, by its own type.
    #[test]
    fn the_worlds_word_is_read_and_runs_out() {
        let root = std::env::temp_dir().join(format!("ring-asleep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut world = ByTheWorld::on(&bus).unwrap();
        let mut says = bus
            .publisher_declared(
                WorldState::TOPIC,
                &WorldState::declaration(),
                WorldState::SOURCE,
            )
            .unwrap();
        assert_eq!(world.says(0), None, "nobody has said how it stands");
        for (asleep, wanted) in [
            (Some(true), Some(true)),
            (None, None),
            (Some(false), Some(false)),
        ] {
            let now = WorldNow {
                asleep,
                ..WorldNow::default()
            };
            says.publish_json(
                pai_bus::monotonic_us(),
                &serde_json::json!({"signals": {"now": now}}),
            )
            .unwrap();
            assert_eq!(world.says(1), wanted, "{asleep:?}");
        }
        let lasts_us = WorldState::LASTS.as_micros() as u64;
        assert_eq!(world.says(lasts_us), Some(false));
        assert_eq!(world.says(lasts_us + 1), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
