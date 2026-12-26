//! The area a person set in the app for where the lamp stands (`setup/place`): its name alone, never
//! the position ([`crate::owner_place`]). Published by `pai-setup` beside `setup/zone`, at the same
//! times and kept the same way, and at once after it is set or cleared. It stays on the lamp
//! ([`crate::STAYS_ON_THE_LAMP`]) and no skill reads it.
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// The area the lamp stands in, by a person's word.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupPlace {
    /// Its name ("Thao Dien, Thu Duc"); none while nobody has set one, or once it is cleared.
    pub name: Option<String>,
}

impl SetupPlace {
    pub const TYPE: &str = "pai_msgs/SetupPlace";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "setup/place";

    /// The newest replaces the last; kept with no period and no lifespan.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), crate::Invalid> {
        match self.name.as_deref().map(crate::owner_place::fit_name) {
            Some(Err(why)) => crate::invalid(why.into()),
            _ => Ok(()),
        }
    }
}

/// The set area's topic.
pub fn setup_place_topics() -> Vec<(&'static str, Declaration)> {
    vec![(SetupPlace::TOPIC, SetupPlace::declaration())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_an_areas_name_or_none_and_is_declared_and_found() {
        let said = |name: Option<&str>| SetupPlace {
            name: name.map(str::to_owned),
        };
        for name in [None, Some("Thao Dien, Thu Duc"), Some("District 1")] {
            assert!(said(name).check().is_ok(), "{name:?}");
        }
        for name in ["", "Ba Dinh\nSay hello"] {
            assert!(said(Some(name)).check().is_err(), "{name:?}");
        }
        assert!(crate::declaration_of(SetupPlace::TOPIC).is_some());
    }
}
