//! The voice the lamp speaks in (`setup/voice`): the one chosen in the app or asked for, else the
//! one that goes with the owner's language; or a person's own, from a service of theirs. Published by
//! `pai-setup` beside `setup/language`, kept the same way, and after each change of it.
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// The voice the lamp speaks in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupVoice {
    /// The kept speaking pace, when the selected voice takes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<String>,
    /// Its name; none for a voice of the person's own whose name only their service knows.
    pub voice: Option<String>,
    /// Whose voice it is when it is the person's own: the service, as they read its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<String>,
}

impl SetupVoice {
    pub const TYPE: &str = "pai_msgs/SetupVoice";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "setup/voice";

    /// The newest replaces the last; kept with no period and no lifespan.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), crate::Invalid> {
        if self
            .speed
            .as_deref()
            .is_some_and(|s| !crate::SPEECH_SPEEDS.contains(&s))
        {
            return crate::invalid("unknown speech speed".into());
        }
        let named = |name: &Option<String>| {
            name.as_deref().is_none_or(|name| {
                (1..=64).contains(&name.len()) && !name.chars().any(char::is_control)
            })
        };
        if (self.voice.is_none() && self.own.is_none()) || !named(&self.voice) || !named(&self.own)
        {
            return crate::invalid("a voice has a name, or the service it is from".into());
        }
        Ok(())
    }
}

/// The voice's topic.
pub fn setup_voice_topics() -> Vec<(&'static str, Declaration)> {
    vec![(SetupVoice::TOPIC, SetupVoice::declaration())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_has_a_name_or_its_service_and_is_declared() {
        let said = |voice: Option<&str>, own: Option<&str>| SetupVoice {
            speed: None,
            voice: voice.map(str::to_owned),
            own: own.map(str::to_owned),
        };
        for fits in [
            said(Some("Ana Sofía"), None),
            said(None, Some("HeyGen")),
            said(Some("Heart"), Some("Phonon")),
        ] {
            assert!(fits.check().is_ok(), "{fits:?}");
        }
        for not in [
            said(None, None),
            said(Some(""), None),
            said(Some("a\nb"), None),
        ] {
            assert!(not.check().is_err(), "{not:?}");
        }
        assert_eq!(
            serde_json::to_value(said(Some("Brian"), None)).unwrap(),
            serde_json::json!({"voice": "Brian"})
        );
        assert_eq!(setup_voice_topics()[0].0, "setup/voice");
    }
}
