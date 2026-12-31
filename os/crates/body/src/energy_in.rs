//! The energy level the character keeps (#6893, `crate::energy`). The body takes it from the world
//! ([`EnergySaid`]).
//!
//! [`EnergyIn`] is for the programs that still read it from `character/energy`. Read from the
//! topic's kept value at most once a second. A level outside 1 to 5 or a
//! message that does not read is not taken; a publisher gone keeps the last
//! level taken, not 1. Nothing said yet: level 1.
//! The message is `pai_msgs::Energy`, said by `pai-cloud`.

use pai_bus::{Bus, Message};
use pai_msgs::{Energy, WorldMe};
use std::time::{Duration, Instant};

pub const TOPIC: &str = Energy::TOPIC;
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// The level `message` says, if it says one from 1 to 5.
pub fn level_in(message: &Message) -> Option<u8> {
    message
        .parse::<Energy>()
        .ok()
        .map(|said| said.level)
        .filter(|level| (1..=5).contains(level))
}

/// The level the world last said: 0, which the body takes for 1, until it has said one. While it says none the last goes on.
#[derive(Debug, Default)]
pub struct EnergySaid(u8);

impl EnergySaid {
    /// `me` is who the lamp is, as last known (`pai_ipc::world_parts::Me::now`).
    pub fn level(&mut self, me: Option<&WorldMe>) -> u8 {
        if let Some(energy) = me.and_then(|me| me.energy) {
            self.0 = energy.level;
        }
        self.0
    }
}

/// A program's own end of `character/energy`.
pub struct EnergyIn {
    bus: Bus,
    looked: Option<Instant>,
    level: u8,
}

impl EnergyIn {
    pub fn on(bus: Bus) -> Self {
        Self {
            bus,
            looked: None,
            level: 1,
        }
    }

    /// The level last said. Never waits longer than a file read.
    pub fn level(&mut self) -> u8 {
        let now = Instant::now();
        if self.looked.is_none_or(|at| now - at >= LOOK_EVERY) {
            self.looked = Some(now);
            if let Some(level) = self
                .bus
                .latest(TOPIC)
                .ok()
                .flatten()
                .as_ref()
                .and_then(level_in)
            {
                self.level = level;
            }
        }
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Kind;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn root() -> std::path::PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "lamp-body-energy-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    /// Before the world has said it the lamp is as calm as it can be, and one begun anew that doesn't know yet changes nothing.
    #[test]
    fn the_level_is_the_worlds_and_calm_until_it_says_one() {
        let says = |body: serde_json::Value| WorldMe::of(&body).unwrap();
        let mut said = EnergySaid::default();
        for none in [None, Some(says(serde_json::json!({})))] {
            assert_eq!(crate::energy::taken(said.level(none.as_ref())), 1);
        }
        let four = says(serde_json::json!({"energy": {"level": 4, "chosen": true}}));
        assert_eq!(said.level(Some(&four)), 4);
        assert_eq!(said.level(Some(&says(serde_json::json!({})))), 4);
        assert_eq!(said.level(None), 4);
        let calm = says(serde_json::json!({"energy": {"level": 1, "chosen": true}}));
        assert_eq!(said.level(Some(&calm)), 1);
    }

    /// not a `pai_msgs::Energy` leaves the last one taken.
    /// unreadable leaves the last one taken.
    #[test]
    fn a_said_level_is_taken_and_a_bad_one_keeps_the_last() {
        let root = root();
        let bus = Bus::new(&root).unwrap();
        let mut energy = EnergyIn::on(Bus::new(&root).unwrap());
        assert_eq!(energy.level(), 1);
        let mut out = bus.publisher(TOPIC, Kind::Latest, "cloud").unwrap();
        let mut say = |value: serde_json::Value| {
            out.publish_json(1, &value).unwrap();
            energy.looked = None;
            energy.level()
        };
        assert_eq!(say(serde_json::json!({"level": 4, "chosen": true})), 4);
        for bad in [
            serde_json::json!({"level": 0, "chosen": true}),
            serde_json::json!({"level": 6, "chosen": false}),
            serde_json::json!({"chosen": true}),
        ] {
            assert_eq!(say(bad), 4);
        }
        assert_eq!(say(serde_json::json!({"level": 1, "chosen": false})), 1);
        let _ = std::fs::remove_dir_all(root);
    }
}
