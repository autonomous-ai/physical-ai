//! Whose voice the lamp speaks in, from the files setup and the owner keep: the voice's own
//! configuration, the lamp's language and the voice the owner chose.
use crate::service::{Provider, Setting};
use pai_msgs::chosen_voice::{ELEVENLABS_VOICES, fit_voice, of_language};
use serde::Deserialize;
use std::{fs, io, path::PathBuf};

/// Where they are, and what the program is told beside them.
#[derive(Clone, Debug)]
pub struct Files {
    /// The voice's configuration (`second.json`), its fields for speech.
    pub config: PathBuf,
    /// The lamp's language, one code; English without it.
    pub language: PathBuf,
    /// The voice the owner chose, by name; the language's without it.
    pub voice: PathBuf,
    /// The model a voice is spoken with, over the configuration's.
    pub model: Option<String>,
    /// How fast it speaks: 1.0 is the voice's own pace.
    pub speed: f64,
}

/// The configuration's fields this part reads. One it doesn't name is another part's.
#[derive(Deserialize)]
struct Config {
    llm_base_url: String,
    llm_credential_file: PathBuf,
    tts_base_url: Option<String>,
    tts_credential_file: Option<String>,
    tts_provider: Option<String>,
    tts_voice: Option<String>,
    tts_model: Option<String>,
}

/// The model ElevenLabs speaks the lamp's other languages with. Korean keeps English's, which ends a
/// Korean sentence as a Korean does.
const LANGUAGES_MODEL: &str = "eleven_flash_v2_5";
const KOREAN: &str = "ko";

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

/// What a file has in one line; nothing where there is none.
fn line(path: &PathBuf) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

impl Files {
    /// The setting as the files have it now: read for each ask, so that a voice chosen now is the
    /// next answer's.
    pub fn read(&self) -> io::Result<Setting> {
        let config: Config = serde_json::from_slice(&fs::read(&self.config)?)
            .map_err(|_| invalid("the voice's configuration can't be read"))?;
        let given = |field: Option<String>| field.filter(|value| !value.is_empty());
        let provider = match given(config.tts_provider).as_deref() {
            None | Some("openai") => Provider::OpenAi,
            Some("elevenlabs") => Provider::ElevenLabs,
            Some(_) => return Err(invalid("the voice's service is openai or elevenlabs")),
        };
        let key =
            given(config.tts_credential_file).map_or(config.llm_credential_file, PathBuf::from);
        let key = fs::read_to_string(key)?.trim_end().to_owned();
        let (voice, model) = match provider {
            Provider::OpenAi => ("nova", "tts-1"),
            Provider::ElevenLabs => (ELEVENLABS_VOICES[0].0, LANGUAGES_MODEL),
        };
        let mut setting = Setting {
            provider,
            base_url: given(config.tts_base_url).unwrap_or(config.llm_base_url),
            key,
            voice: given(config.tts_voice).unwrap_or(voice.to_owned()),
            model: self
                .model
                .clone()
                .or(given(config.tts_model))
                .unwrap_or(model.to_owned()),
            speed: self.speed,
        };
        if provider == Provider::ElevenLabs {
            let language = line(&self.language).unwrap_or_default();
            let its = of_language(&language);
            // A code this build doesn't know is English, whose voice is the configuration's.
            if its != of_language("") {
                setting.voice = its.to_owned();
                if language != KOREAN {
                    setting.model = LANGUAGES_MODEL.to_owned();
                }
            }
            let chosen = line(&self.voice).and_then(|name| fit_voice(&name).ok().flatten());
            setting.voice = chosen.unwrap_or(setting.voice);
        }
        Ok(setting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the files say, each as (voice, model).
    fn of(language: &str, chosen: &str, config: &str) -> io::Result<Setting> {
        let dir = tempfile::tempdir()?;
        let file = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::write(&path, text).map(|()| path)
        };
        let key = file("key", "k-1\n")?;
        let config = format!(
            r#"{{"llm_base_url":"https://a.example","llm_credential_file":{key:?},"llm_model":"m",{config}}}"#
        );
        let files = Files {
            config: file("second.json", &config)?,
            language: file("language", language)?,
            voice: file("voice", chosen)?,
            model: Some("eleven_v4_turbo".to_owned()),
            speed: 1.0,
        };
        files.read()
    }

    #[test]
    fn the_language_and_the_chosen_voice_set_who_speaks() {
        const CONFIG: &str =
            r#""tts_provider":"elevenlabs","tts_base_url":"https://b.example","tts_voice":"Piper""#;
        let voice = |language, chosen| {
            let setting = of(language, chosen, CONFIG).unwrap();
            assert_eq!(setting.base_url, "https://b.example");
            assert_eq!(setting.key, "k-1");
            (setting.voice, setting.model)
        };
        let is = |voice: &str, model: &str| (voice.to_owned(), model.to_owned());
        assert_eq!(voice("en\n", ""), is("Piper", "eleven_v4_turbo"));
        assert_eq!(voice("", ""), is("Piper", "eleven_v4_turbo"));
        assert_eq!(voice("xx", ""), is("Piper", "eleven_v4_turbo"));
        assert_eq!(voice("vi\n", ""), is(of_language("vi"), LANGUAGES_MODEL));
        for code in ["ja", "zh", "fr", "da", "es"] {
            assert_eq!(voice(code, ""), is(of_language(code), LANGUAGES_MODEL));
        }
        assert_eq!(voice("ko", ""), is(of_language("ko"), "eleven_v4_turbo"));
        let (chosen, _) = ELEVENLABS_VOICES[2];
        assert_eq!(voice("en", chosen), is(chosen, "eleven_v4_turbo"));
        assert_eq!(voice("vi", chosen), is(chosen, LANGUAGES_MODEL));
        // One this build doesn't have is left out.
        assert_eq!(voice("en", "Nobody"), is("Piper", "eleven_v4_turbo"));
    }

    #[test]
    fn a_configuration_without_a_service_is_openais_and_an_unknown_one_is_refused() {
        let setting = of("vi", "", r#""tts_provider":"""#).unwrap();
        assert!(setting.provider == Provider::OpenAi);
        assert_eq!(setting.base_url, "https://a.example");
        assert_eq!(setting.voice, "nova");
        assert!(of("en", "", r#""tts_provider":"other""#).is_err());
    }
}
