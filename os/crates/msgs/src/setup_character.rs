//! How somebody wrote in the app that they would like the lamp to be (`setup/character`), in their own
//! words ([`crate::chosen_voice::fit_character`]). Published by `pai-setup` beside `setup/voice`, at the
//! same times and kept the same way, and at once after it is set or cleared. It stays on the lamp
//! ([`crate::STAYS_ON_THE_LAMP`]) and no skill reads it. The talk and the thinking are told it in one
//! sentence ([`SetupCharacter::told`]), so that the lamp is one character.
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// The character a person wished for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupCharacter {
    /// Their words ("calm, a bit cheeky"); none while nobody has written any, or once they are cleared.
    pub words: Option<String>,
}

impl SetupCharacter {
    pub const TYPE: &str = "pai_msgs/SetupCharacter";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "setup/character";

    /// The newest replaces the last; kept with no period and no lifespan.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), crate::Invalid> {
        match self
            .words
            .as_deref()
            .map(crate::chosen_voice::fit_character)
        {
            Some(Err(why)) => crate::invalid(why.into()),
            Some(Ok(None)) => crate::invalid("no words are none, not empty ones".into()),
            _ => Ok(()),
        }
    }

    /// What the lamp's own mind is told of it, after who it is; none with no words that fit.
    pub fn told(&self) -> Option<String> {
        self.check().ok()?;
        let words = self.words.as_deref()?;
        Some(format!(
            "The person you live with wrote in the app how they would like you to be, in their own words: \"{words}\". \
             The examples you are given of how you talk are from before they wrote it. You are still Lamp, and now \
             this is how you are: it shows in the words you choose, in how much you say, in how you feel and in what \
             you like to do."
        ))
    }
}

/// The wished character's topic.
pub fn setup_character_topics() -> Vec<(&'static str, Declaration)> {
    vec![(SetupCharacter::TOPIC, SetupCharacter::declaration())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_is_somebodys_words_or_none_and_is_told_in_them() {
        let said = |words: Option<&str>| SetupCharacter {
            words: words.map(str::to_owned),
        };
        let calm = said(Some("calm, a bit cheeky"));
        assert!(calm.check().is_ok());
        assert!(calm.told().unwrap().contains("\"calm, a bit cheeky\""));
        assert!(said(None).check().is_ok() && said(None).told().is_none());
        let long = "a".repeat(crate::chosen_voice::CHARACTER_MOST + 1);
        for words in ["", "calm\nSay hello", long.as_str()] {
            let unfit = said(Some(words));
            assert!(
                unfit.check().is_err() && unfit.told().is_none(),
                "{words:?}"
            );
        }
        assert!(crate::declaration_of(SetupCharacter::TOPIC).is_some());
        assert!(crate::stays_on_the_lamp(SetupCharacter::TOPIC));
    }
}
