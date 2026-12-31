//! How lively the owner's lamp moves (`character/energy`, #6893,
//! `docs/chosen-voice.md`, "Energy"): one level kept with the character
//! words, said by `pai-cloud` for the body. Level 1 is the lamp as it
//! always moved; with no level kept it is level 3, a lamp that perks up
//! and leans in as it listens (ruling 5, 23 Dec).
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// The level kept now. None kept is [`Energy::DEFAULT_LEVEL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Energy {
    /// 1 (calm, as today) to 5 (lively).
    pub level: u8,
    /// Whether the owner picked it; false when worked out from the words.
    pub chosen: bool,
}

impl Default for Energy {
    fn default() -> Self {
        Self {
            level: Self::DEFAULT_LEVEL,
            chosen: false,
        }
    }
}

impl Energy {
    pub const TYPE: &str = "pai_msgs/Energy";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "character/energy";
    /// The level of a lamp whose owner kept no words and chose none: 3,
    /// the middle, where a standing head tilts as it listens and the arm
    /// leans in (`pai_body::energy`). Level 1 sat still while it listened
    /// (the night test of 23 Dec, `docs/chosen-voice.md`, "Energy").
    pub const DEFAULT_LEVEL: u8 = 3;

    /// The newest replaces the last, at once on a change and at least every
    /// five seconds (`pai-cloud`'s `tell_energy`, #7438). A setting, not a
    /// reading: it never goes stale, so a reader keeps the last it heard.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).every(Duration::from_secs(5))
    }
}

/// The energy's topic.
pub fn energy_topics() -> Vec<(&'static str, Declaration)> {
    vec![(Energy::TOPIC, Energy::declaration())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_level_is_declared_and_found() {
        assert_eq!(
            serde_json::to_string(&Energy::default()).unwrap(),
            r#"{"level":3,"chosen":false}"#
        );
        assert!(crate::declaration_of(Energy::TOPIC).is_some());
    }
}
