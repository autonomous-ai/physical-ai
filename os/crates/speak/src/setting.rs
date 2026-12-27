//! Whose voice the lamp speaks in, from the files setup and the owner keep: the voice's own
//! configuration, the lamp's language, the voice the owner chose, and a voice of the person's own at a
//! service they have a key for.
use crate::service::{Provider, Setting};
use pai_ipc::near::{Near, on_the_relay};
use pai_msgs::{
    chosen_voice::{ELEVENLABS_VOICES, fit_voice, of_language},
    own_voice::{
        ELEVENLABS_API, GEMINI_API, GEMINI_SPEECH_MODEL, GRADIUM_API, GRADIUM_SERVICE, HEYGEN_API,
        HEYGEN_SERVICE, fits_voice_id, speaks,
    },
    phonon,
};
use serde::Deserialize;
use std::{fs, io, path::PathBuf};

/// Where they are, and what the program is told beside them.
#[derive(Clone, Debug)]
pub struct Files {
    /// The voice's configuration (`second.json`), its fields for speech.
    pub config: PathBuf,
    /// Its key, where the unit is given it by itself: the configuration's own file is root's.
    pub key: Option<PathBuf>,
    /// The lamp's language, one code; English without it.
    pub language: PathBuf,
    /// The voice the owner chose, by name; the language's without it.
    pub voice: PathBuf,
    /// The folder with the person's own keys and voices, as the unit is given it.
    pub own: Option<PathBuf>,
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

/// The services a person can have a voice of their own at, in the order they are taken: one speaks.
/// Each with its files' name, its address and its model.
const OWN: [(Provider, &str, &str, &str); 4] = [
    (
        Provider::Gemini,
        "gemini_voice",
        GEMINI_API,
        GEMINI_SPEECH_MODEL,
    ),
    (Provider::Gradium, GRADIUM_SERVICE, GRADIUM_API, ""),
    (Provider::HeyGen, HEYGEN_SERVICE, HEYGEN_API, ""),
    // In the lamp's own model.
    (Provider::ElevenLabs, "elevenlabs", ELEVENLABS_API, ""),
];

/// `voices` with the relay's nearer server among them, and who named it: the lamp's own voice, the
/// last, is asked there first, and at the relay's own address as it can't begin there. A voice of the
/// person's own never goes there, and a lamp whose voice isn't at the relay has no nearer server.
pub fn with_nearer(voices: Vec<Setting>, near: &Near) -> Vec<(Setting, Option<Near>)> {
    let mut all: Vec<_> = voices.into_iter().map(|one| (one, None)).collect();
    if let Some((lamps, _)) = all.last()
        && on_the_relay(&lamps.base_url)
        && let Some(base_url) = near.now()
    {
        let there = Setting {
            base_url,
            ..lamps.clone()
        };
        all.insert(all.len() - 1, (there, Some(near.clone())));
    }
    all
}

/// What a file has in one line; nothing where there is none.
fn line(path: &PathBuf) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

impl Files {
    /// The voices as the files have them now, the first to speak first: read for each ask, so that a
    /// voice chosen now is the next answer's. The lamp's own comes after the person's, and says what
    /// theirs can't.
    pub fn voices(&self) -> io::Result<Vec<Setting>> {
        let lamps = self.read()?;
        let mut voices: Vec<Setting> = self.own(&lamps).into_iter().collect();
        voices.push(lamps);
        Ok(voices)
    }

    /// The lines whose sound is kept, in the lamp's language: what it says when it has no answer, what
    /// set-up says with no Wi-Fi or as the lamp goes off, what is said word for word, and the line with a
    /// place to turn.
    pub fn kept_lines(&self) -> Vec<String> {
        let language = line(&self.language).unwrap_or_else(|| "en".to_owned());
        let lines = pai_msgs::trouble::all(&language)
            .chain(pai_msgs::setup_lines::all(&language))
            .chain(pai_msgs::word_for_word::all(&language));
        let lines = lines.map(str::to_owned);
        lines.chain([pai_care::line_here(&language)]).collect()
    }

    /// The voice of the person's own, if there is one that speaks the lamp's language.
    fn own(&self, lamps: &Setting) -> Option<Setting> {
        let folder = self.own.as_ref()?;
        let language = line(&self.language);
        let phonon = line(&folder.join(phonon::CHOSEN_CREDENTIAL));
        if let Some(voice) = phonon.and_then(|name| phonon::voice(&name))
            && phonon::speaks(language.as_deref().unwrap_or_default())
        {
            return Some(Setting {
                provider: Provider::Phonon,
                base_url: phonon::SOCKET.to_owned(),
                key: String::new(),
                voice: voice.name.to_owned(),
                model: String::new(),
                speed: lamps.speed,
            });
        }
        OWN.into_iter()
            .find_map(|(provider, name, base_url, model)| {
                let key = line(&folder.join(format!("own_{name}.key")))?;
                // Where the lamp doesn't speak with ElevenLabs, a key for it is another part's.
                let theirs = provider == Provider::ElevenLabs;
                if theirs && lamps.provider != provider || !speaks(name, language.as_deref()) {
                    return None;
                }
                let voice = line(&folder.join(format!("own_{name}.voice")))
                    .filter(|voice| fits_voice_id(name, voice));
                if voice.is_none() {
                    eprintln!("pai-speak: a key for {name} is there, and no voice with it");
                }
                Some(Setting {
                    provider,
                    base_url: base_url.to_owned(),
                    key,
                    voice: voice?,
                    model: if theirs { &lamps.model } else { model }.to_owned(),
                    speed: lamps.speed,
                })
            })
    }

    /// The lamp's own voice.
    fn read(&self) -> io::Result<Setting> {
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
        let key = self.key.as_ref().unwrap_or(&key);
        let key = fs::read_to_string(key)?.trim_end().to_owned();
        let (voice, model) = if provider == Provider::OpenAi {
            ("nova", "tts-1")
        } else {
            (ELEVENLABS_VOICES[0].0, LANGUAGES_MODEL)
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
            speed: match line(&self.language.with_file_name(pai_msgs::SPEECH_SPEED_FILE)).as_deref()
            {
                Some("slow") => 0.8,
                Some("normal") => 1.0,
                Some("fast") => 1.2,
                _ => self.speed,
            },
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
            key: None,
            language: file("language", language)?,
            voice: file("voice", chosen)?,
            own: None,
            model: Some("eleven_v4_turbo".to_owned()),
            speed: 1.0,
        };
        files.read()
    }

    /// With no internet set-up still says that no Wi-Fi is there, and when it is safe to unplug the lamp.
    #[test]
    fn set_ups_lines_are_kept_in_the_lamps_language() {
        let dir = tempfile::tempdir().unwrap();
        let language = dir.path().join("language");
        for (code, last) in [
            ("en\n", pai_msgs::GOING_TO_SLEEP),
            ("vi\n", "Mình đi ngủ đây."),
        ] {
            fs::write(&language, code).unwrap();
            let files = Files {
                config: PathBuf::new(),
                key: None,
                language: language.clone(),
                voice: PathBuf::new(),
                own: None,
                model: None,
                speed: 1.0,
            };
            let kept = files.kept_lines();
            assert!(kept.iter().any(|line| line.starts_with(last)), "{kept:?}");
            let of_set_up = pai_msgs::setup_lines::all(code.trim());
            assert!(
                of_set_up
                    .into_iter()
                    .all(|line| kept.iter().any(|kept| kept == line))
            );
        }
    }

    /// A voice of the person's own speaks first, one alone, and the lamp's own after it.
    #[test]
    fn a_persons_own_voice_comes_before_the_lamps() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::write(&path, text).unwrap();
            path
        };
        let key = file("key", "k-1");
        let config = format!(
            r#"{{"llm_base_url":"https://a.example","llm_credential_file":{key:?},"tts_provider":"elevenlabs"}}"#
        );
        let files = Files {
            config: file("second.json", &config),
            key: None,
            language: dir.path().join("language"),
            voice: dir.path().join("voice"),
            own: Some(dir.path().to_owned()),
            model: Some("eleven_v4_turbo".to_owned()),
            speed: 1.0,
        };
        let voices = || -> Vec<(Provider, String, String, String)> {
            let voices = files.voices().unwrap().into_iter();
            voices
                .map(|one| (one.provider, one.key, one.voice, one.model))
                .collect()
        };
        let is = |provider, key: &str, voice: &str, model: &str| {
            (provider, key.to_owned(), voice.to_owned(), model.to_owned())
        };
        let lamps = is(Provider::ElevenLabs, "k-1", "Piper", "eleven_v4_turbo");
        let lamps = (lamps.0, lamps.1, ELEVENLABS_VOICES[0].0.to_owned(), lamps.3);
        assert_eq!(voices(), std::slice::from_ref(&lamps));
        file("own_elevenlabs.key", "e-1\n");
        // A key alone says no voice.
        assert_eq!(voices(), std::slice::from_ref(&lamps));
        file("own_elevenlabs.voice", "abc123\n");
        let theirs = is(Provider::ElevenLabs, "e-1", "abc123", "eleven_v4_turbo");
        assert_eq!(voices(), [theirs.clone(), lamps.clone()]);
        file("own_gradium.key", "g-1");
        file("own_gradium.voice", "a-b_c");
        let gradium = is(Provider::Gradium, "g-1", "a-b_c", "");
        assert_eq!(voices(), [gradium, lamps]);
        // Vietnamese isn't one of Gradium's.
        file("language", "vi\n");
        assert_eq!(voices()[0].1, "e-1");
        file("own_gemini_voice.key", "m-1");
        file("own_gemini_voice.voice", "Kore");
        assert_eq!(
            voices()[0],
            is(Provider::Gemini, "m-1", "Kore", GEMINI_SPEECH_MODEL)
        );
        assert_eq!(voices().len(), 2);
        // The one made on the lamp comes first, and speaks English alone.
        file(phonon::CHOSEN_CREDENTIAL, "freya\n");
        assert_eq!(voices()[0].1, "m-1");
        file("language", "en");
        assert_eq!(voices()[0], is(Provider::Phonon, "", "Freya", ""));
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

    #[test]
    fn only_the_lamps_own_voice_at_the_relay_is_asked_at_the_nearer_server() {
        let voice = |provider, base_url: &str| Setting {
            provider,
            base_url: base_url.to_owned(),
            key: "k".to_owned(),
            voice: "v".to_owned(),
            model: "m".to_owned(),
            speed: 1.0,
        };
        let theirs = voice(Provider::Gradium, GRADIUM_API);
        let relays = voice(
            Provider::ElevenLabs,
            "https://campaign-api.autonomous.ai/api/v1/ai",
        );
        let there = "https://near.example.invalid/api/v1/ai/v1";
        let near = Near::default();
        let asked = |voices: &[&Setting]| -> Vec<(String, bool)> {
            let voices = voices.iter().map(|&voice| voice.clone()).collect();
            let all = with_nearer(voices, &near).into_iter();
            all.map(|(voice, near)| (voice.base_url, near.is_some()))
                .collect()
        };
        let own = (relays.base_url.clone(), false);
        assert_eq!(asked(&[&relays]), std::slice::from_ref(&own));
        let now = pai_msgs::RelayNear {
            read_us: 1,
            speech: Some(there.to_owned()),
            ..Default::default()
        };
        near.told(pai_ipc::near::Service::Speech, &now);
        let nearer = (there.to_owned(), true);
        assert_eq!(asked(&[&relays]), [nearer.clone(), own.clone()]);
        let gradium = (GRADIUM_API.to_owned(), false);
        assert_eq!(asked(&[&theirs, &relays]), [gradium.clone(), nearer, own]);
        assert_eq!(asked(&[&theirs]), [gradium]);
        assert!(asked(&[]).is_empty());
    }
}
