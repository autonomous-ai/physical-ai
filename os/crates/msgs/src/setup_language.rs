//! The owner's language on the bus (`setup/language`, #10709's A41): setup
//! publishes the language file's code (`/etc/pai/setup/language`, #4473)
//! at each change from the app and at each start of the lamp, since the bus
//! folder starts empty at boot. Kept, with no lifespan: the value stays
//! until setup publishes the next, and setup has no resident program to
//! renew it. A reader that finds none goes on as it did with no file.
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// The owner's language as setup keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupLanguage {
    /// One of setup's codes (`en`, `vi`, `ja`, `zh`, `ko`, `fr`, `da`,
    /// `es`), or none: no language file, or one that names none of them,
    /// which the voice takes as English.
    pub language: Option<String>,
}

impl SetupLanguage {
    pub const TYPE: &str = "pai_msgs/SetupLanguage";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "setup/language";
    /// Setup's codes (`pai_setup::serve::LANGUAGES`).
    pub const CODES: [&str; 8] = ["en", "vi", "ja", "zh", "ko", "fr", "da", "es"];

    /// The newest replaces the last; kept with no period and no lifespan.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    /// A language file's text as setup's code, exactly as setup writes it
    /// (one code, an ending newline or spaces aside); anything else none.
    pub fn of_text(text: Option<&str>) -> Self {
        let language = text
            .map(str::trim)
            .and_then(|code| Self::CODES.into_iter().find(|known| *known == code))
            .map(str::to_owned);
        Self { language }
    }

    /// Whether the owner's language is one the lamp speaks other than
    /// English: as `pai_body::first_stand::speaks_other_than_english` reads
    /// the file, none and `en` are English.
    pub fn other_than_english(&self) -> bool {
        self.language.as_deref().is_some_and(|code| code != "en")
    }

    pub fn check(&self) -> Result<(), crate::Invalid> {
        match &self.language {
            Some(code) if !Self::CODES.contains(&code.as_str()) => crate::invalid(format!(
                "a language is one of {}, or none",
                Self::CODES.join(", ")
            )),
            _ => Ok(()),
        }
    }
}

/// The owner's language's topic.
pub fn setup_language_topics() -> Vec<(&'static str, Declaration)> {
    vec![(SetupLanguage::TOPIC, SetupLanguage::declaration())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_setups_code_or_none_and_is_declared_and_found() {
        assert_eq!(
            SetupLanguage::of_text(Some("vi\n")).language.as_deref(),
            Some("vi")
        );
        for text in [None, Some(""), Some("klingon"), Some("VI"), Some("vi en")] {
            assert_eq!(
                SetupLanguage::of_text(text),
                SetupLanguage::default(),
                "{text:?}"
            );
        }
        assert!(!SetupLanguage::default().other_than_english());
        assert!(!SetupLanguage::of_text(Some("en")).other_than_english());
        for code in SetupLanguage::CODES
            .into_iter()
            .filter(|code| *code != "en")
        {
            assert!(
                SetupLanguage::of_text(Some(code)).other_than_english(),
                "{code}"
            );
            assert_eq!(SetupLanguage::of_text(Some(code)).check(), Ok(()));
        }
        let wrong = SetupLanguage {
            language: Some("xx".into()),
        };
        assert!(wrong.check().is_err());
        assert_eq!(
            serde_json::to_value(SetupLanguage::of_text(Some("ja"))).unwrap(),
            serde_json::json!({"language": "ja"})
        );
        assert_eq!(
            serde_json::from_str::<SetupLanguage>(r#"{"language":null}"#).unwrap(),
            SetupLanguage::default()
        );
        assert_eq!(
            crate::declaration_of(SetupLanguage::TOPIC),
            Some(SetupLanguage::declaration())
        );
    }
}
