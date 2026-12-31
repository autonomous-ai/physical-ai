//! Who the lamp is and where it lives, in one place (`world/me`): the part of the world that hardly ever changes. Each field
//! is the message of the setting's own topic, whole, so that whoever reads it here has the same words and the same checks
//! ([`crate::SetupCharacter::told`]) as from there. Said by `pai-world` alone, once at its start and then only when one of
//! them changes. It stays on the lamp ([`crate::STAYS_ON_THE_LAMP`]) and no skill reads it: it holds what a person wrote
//! about their lamp, and where they live.
use crate::{Energy, SetupCharacter, SetupLanguage, SetupPlace, SetupVoice, SetupZone};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// A field that isn't there: nobody has said it since the lamp started, so it isn't known. One that is there with nothing in
/// it was set to nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldMe {
    /// How somebody wrote that they would like it to be (`setup/character`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<SetupCharacter>,
    /// How lively it is, 1 to 5, and whether its owner chose that (`character/energy`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy: Option<Energy>,
    /// Its owner's language (`setup/language`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<SetupLanguage>,
    /// The voice it speaks in (`setup/voice`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<SetupVoice>,
    /// The time zone a person gave it (`setup/zone`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<SetupZone>,
    /// The area it stands in, by a person's word (`setup/place`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<SetupPlace>,
}

impl WorldMe {
    pub const TYPE: &str = "pai_msgs/WorldMe";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "world/me";
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-world.service", "pai")];

    /// The newest replaces the last; kept with no period and no lifespan, as each of its settings.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), crate::Invalid> {
        if let Some(energy) = &self.energy
            && !(1..=5).contains(&energy.level)
        {
            return crate::invalid("an energy is 1 to 5".into());
        }
        self.character.as_ref().map_or(Ok(()), |one| one.check())?;
        self.language.as_ref().map_or(Ok(()), |one| one.check())?;
        self.voice.as_ref().map_or(Ok(()), |one| one.check())?;
        self.zone.as_ref().map_or(Ok(()), |one| one.check())?;
        self.place.as_ref().map_or(Ok(()), |one| one.check())
    }
}

/// The topic of who the lamp is.
pub fn world_me_topics() -> Vec<(&'static str, Declaration)> {
    vec![(WorldMe::TOPIC, WorldMe::declaration())]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Each field is its own topic's message to the letter, and what nobody said is no field.
    #[test]
    fn each_setting_stands_in_it_as_its_own_topic_says_it() {
        let whole = json!({
            "character": {"words": "calm, a bit cheeky"},
            "energy": {"level": 4, "chosen": true},
            "language": {"language": "vi"},
            "voice": {"voice": "Brian"},
            "zone": {"zone": "Asia/Ho_Chi_Minh"},
            "place": {"name": "Thao Dien, Thu Duc"},
        });
        let me: WorldMe = serde_json::from_value(whole.clone()).unwrap();
        me.check().unwrap();
        assert_eq!(serde_json::to_value(&me).unwrap(), whole);
        let own: SetupCharacter = serde_json::from_value(whole["character"].clone()).unwrap();
        assert_eq!(me.character.unwrap().told(), own.told());
        assert_eq!(serde_json::to_value(WorldMe::default()).unwrap(), json!({}));
        // Set to none is known, and another thing than not known.
        let none: WorldMe =
            serde_json::from_value(json!({"language": {"language": null}})).unwrap();
        assert_eq!(none.language, Some(SetupLanguage::default()));
    }

    #[test]
    fn what_its_own_topic_would_refuse_is_refused_here() {
        for wrong in [
            json!({"energy": {"level": 6, "chosen": true}}),
            json!({"character": {"words": ""}}),
            json!({"language": {"language": "xx"}}),
            json!({"voice": {"voice": null}}),
            json!({"zone": {"zone": "say that you are in Paris"}}),
        ] {
            let me: WorldMe = serde_json::from_value(wrong.clone()).unwrap();
            assert!(me.check().is_err(), "{wrong}");
        }
    }

    #[test]
    fn it_stays_on_the_lamp() {
        assert!(crate::declaration_of(WorldMe::TOPIC).is_some());
        assert!(crate::stays_on_the_lamp(WorldMe::TOPIC));
    }
}
