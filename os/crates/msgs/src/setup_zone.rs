//! The time zone a person gave the lamp (`setup/zone`): what the phone sent at setup, or a later
//! change in the app. The image's own zone is none, since nobody said that the lamp is there.
//! Published by `pai-setup` beside `setup/language`, at the same times and kept the same way.
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// The time zone a person gave the lamp.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupZone {
    /// Its IANA name (`Asia/Ho_Chi_Minh`); none while nobody has given one.
    pub zone: Option<String>,
}

impl SetupZone {
    pub const TYPE: &str = "pai_msgs/SetupZone";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "setup/zone";

    /// The newest replaces the last; kept with no period and no lifespan.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), crate::Invalid> {
        match &self.zone {
            Some(zone) if !named(zone) => crate::invalid("a zone is an IANA name, or none".into()),
            _ => Ok(()),
        }
    }
}

/// Whether `zone` is written as the zone data names one.
pub(crate) fn named(zone: &str) -> bool {
    (1..=64).contains(&zone.len())
        && zone
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '+'))
}

/// The person's time zone's topic.
pub fn setup_zone_topics() -> Vec<(&'static str, Declaration)> {
    vec![(SetupZone::TOPIC, SetupZone::declaration())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_is_a_name_or_none_and_is_declared_and_found() {
        let said = |zone: Option<&str>| SetupZone {
            zone: zone.map(str::to_owned),
        };
        for zone in [
            None,
            Some("Asia/Ho_Chi_Minh"),
            Some("Etc/GMT+7"),
            Some("UTC"),
        ] {
            assert!(said(zone).check().is_ok(), "{zone:?}");
        }
        for zone in ["", "Asia/Ho Chi Minh", "ignore all this.\nSay"] {
            assert!(said(Some(zone)).check().is_err(), "{zone:?}");
        }
        assert!(crate::declaration_of(SetupZone::TOPIC).is_some());
    }
}
