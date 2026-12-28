//! Where speech to text is and whose key opens it: the voice's own settings file (`second.json`), read for the fields
//! of hearing alone. The key is a file of its own, never in the settings.
use crate::stream::{Service, socket};
use pai_ipc::near::{Near, on_the_relay};
use pai_msgs::HeardBy;
use serde::Deserialize;
use std::{fs, io, path::Path};

#[derive(Deserialize)]
struct File {
    llm_base_url: String,
    llm_credential_file: String,
    stt_base_url: Option<String>,
    stt_credential_file: Option<String>,
    stt_language: Option<String>,
    stt_model: Option<String>,
    /// "stream": a called line of the room is read a second time as it is said, and not whole at its pauses.
    stt_second: Option<String>,
}

/// Deepgram's own address, live and for a whole line. A person's own key goes nowhere else.
const LIVE: &str = "wss://api.deepgram.com/v1/listen";
const WHOLE: &str = "https://api.deepgram.com/v1/listen";
/// The person's own key for it, in the folder their keys are handed over in (`docs/own-keys.md`).
const THEIR_KEY: &str = "own_deepgram.key";

/// Speech to text as it is set.
pub struct Settings {
    /// Live, by the model the room's lines go to.
    pub live: Service,
    pub by: HeardBy,
    /// Live, by the better one, for a talk's lines and for what follows the lamp's name while somebody else talks: where the
    /// room's go to another (the product owner's split).
    pub talk: Option<Service>,
    /// The same for a called line's second reading, where it is read as it is said. None: whole, at its pauses.
    pub second: Option<Service>,
    /// For a whole line.
    pub whole: Service,
}

/// Reads `file`; the key is in `key_file` (the unit's credential on a lamp), or where the settings say. With a key of
/// the person's own in `own`, all their speech goes to Deepgram with it, and none to the relay.
pub fn read(file: &Path, key_file: Option<&Path>, own: Option<&Path>) -> io::Result<Settings> {
    let named = |path: &Path, error: io::Error| {
        io::Error::new(error.kind(), format!("{}: {error}", path.display()))
    };
    let text = fs::read_to_string(file).map_err(|error| named(file, error))?;
    let set: File = serde_json::from_str(&text)
        // Where, and never what: the file isn't the journal's to tell.
        .map_err(|error| io::Error::other(format!("{}: line {}", file.display(), error.line())))?;
    let written = set.stt_credential_file.unwrap_or(set.llm_credential_file);
    let key_file = key_file.unwrap_or(Path::new(&written));
    let key = fs::read_to_string(key_file).map_err(|error| named(key_file, error))?;
    let base = set.stt_base_url.unwrap_or(set.llm_base_url);
    let base = base.trim_end_matches('/');
    // The company's relay has its speech services one step further down.
    let relay = base.contains("campaign-api.autonomous.ai") && base.ends_with("/ai");
    let base = if relay {
        format!("{base}/v1")
    } else {
        base.to_owned()
    };
    // Under the split the room's lines go to Parakeet, and a talk's to Nova.
    let nova = "ws/audio/transcriptions";
    let (by, live) = match set.stt_model.as_deref() {
        Some("parakeet" | "split") => (HeardBy::Parakeet, "ws/parakeet/audio/transcriptions"),
        None | Some("" | "nova") => (HeardBy::Nova, nova),
        Some(_) => {
            return Err(io::Error::other(
                "stt_model is \"nova\", \"parakeet\" or \"split\"",
            ));
        }
    };
    let language = set.stt_language.filter(|language| !language.is_empty());
    let service = |base: &str, path: &'static str| Service {
        address: format!("{base}/{path}"),
        key: key.trim().to_owned(),
        signs: "Bearer",
        language: language.clone().unwrap_or_else(|| "en".into()),
        // Alone: with its acts' names beside them it wrote "Hey Lamp" right in 1 of 11, without in 7 (26 Dec).
        terms: vec!["Lamp".into(), "Hey Lamp".into()],
        path,
        near: Near::default(),
    };
    let lamps = Settings {
        live: service(&socket(&base), live),
        by,
        talk: (by == HeardBy::Parakeet).then(|| service(&socket(&base), nova)),
        second: (by == HeardBy::Parakeet && set.stt_second.as_deref() == Some("stream"))
            .then(|| service(&socket(&base), nova)),
        whole: service(&base, "audio/transcriptions"),
    };
    Ok(match own.and_then(theirs) {
        Some(key) => lamps.with(&key),
        None => lamps,
    })
}

/// The person's own key, if they gave one. One that can't be read is said, by its kind alone.
fn theirs(folder: &Path) -> Option<String> {
    let key = match fs::read_to_string(folder.join(THEIR_KEY)) {
        Ok(key) => key.trim().to_owned(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            eprintln!(
                "pai-hear: the person's own key can't be read: {}",
                error.kind()
            );
            String::new()
        }
    };
    (!key.is_empty()).then_some(key)
}

impl Settings {
    /// The same at the nearer server that `named` gives, while it names one: only where the sound goes to the relay as
    /// it is. An address the settings pin elsewhere, or a person's own key, never gives way.
    pub fn nearer(self, named: impl FnOnce() -> Near) -> Self {
        if !on_the_relay(&self.whole.address) {
            return self;
        }
        // Each reader by its name: one more can't be left at the far server without a word.
        let Self {
            live,
            by,
            talk,
            second,
            whole,
        } = self;
        let near = named();
        let at = |service: Service| Service {
            near: near.clone(),
            ..service
        };
        Self {
            live: at(live),
            by,
            talk: talk.map(at),
            second: second.map(at),
            whole: at(whole),
        }
    }

    /// The same with the person's own `key`. Deepgram has no Parakeet, so its Nova hears the room's lines too.
    fn with(self, key: &str) -> Self {
        let at = |address: &str, service: Service| Service {
            address: address.to_owned(),
            key: key.to_owned(),
            signs: "Token",
            ..service
        };
        eprintln!("pai-hear: speech to text by Deepgram, with the person's own key");
        Self {
            live: at(LIVE, self.live),
            by: HeardBy::Nova,
            talk: None,
            second: None,
            whole: at(WHOLE, self.whole),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(name: &str, more: &str) -> io::Result<Settings> {
        let folder = std::env::temp_dir().join(format!("hear-set-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (file, key) = (folder.join("second.json"), folder.join("key"));
        fs::write(&key, "the-key\n").unwrap();
        let text = format!(
            r#"{{"llm_base_url":"https://example.com/ai/","llm_model":"m","llm_credential_file":{key:?}{more}}}"#
        );
        fs::write(&file, text).unwrap();
        let settings = read(&file, None, None);
        fs::remove_dir_all(&folder).unwrap();
        settings
    }

    /// The relay names a nearer server for speech to text.
    fn near() -> Near {
        let near = Near::default();
        let now = pai_msgs::RelayNear {
            read_us: 1,
            listening: Some("https://near.example.invalid/v1".into()),
            ..Default::default()
        };
        near.told(pai_ipc::near::Service::Listening, &now);
        near
    }

    /// A called line's second reading as it is said goes where a talk's lines go; with one reader for all there is no second.
    #[test]
    fn a_second_reading_as_it_is_said_goes_to_the_better_reader() {
        for (model, there) in [("split", true), ("nova", false)] {
            let more = format!(r#","stt_model":"{model}","stt_second":"stream""#);
            let set = set(&format!("second-{model}"), &more).unwrap();
            let at = set.second.map(|second| second.address);
            assert_eq!(at, set.talk.map(|talk| talk.address), "{model}");
            assert_eq!(at.is_some(), there, "{model}");
        }
    }

    #[test]
    fn the_model_set_is_the_one_asked_and_the_key_is_read_from_its_file() {
        for (name, more, by, live) in [
            (
                "none",
                "",
                HeardBy::Nova,
                "wss://example.com/ai/ws/audio/transcriptions",
            ),
            (
                "split",
                r#","stt_model":"split","stt_language":"vi""#,
                HeardBy::Parakeet,
                "wss://example.com/ai/ws/parakeet/audio/transcriptions",
            ),
            (
                "own",
                r#","stt_base_url":"http://127.0.0.1:9/v1""#,
                HeardBy::Nova,
                "ws://127.0.0.1:9/v1/ws/audio/transcriptions",
            ),
        ] {
            let set = set(name, more)
                .unwrap()
                .nearer(|| panic!("{name}: not the relay's own"));
            assert_eq!((set.by, set.live.address.as_str()), (by, live));
            assert_eq!(set.live.key, "the-key");
            assert!(set.second.is_none(), "{name}: read whole unless it is set");
            let talk = set.talk.map(|talk| (talk.address, talk.language));
            let split = (
                "wss://example.com/ai/ws/audio/transcriptions".to_owned(),
                "vi".to_owned(),
            );
            assert_eq!(talk, (by == HeardBy::Parakeet).then_some(split));
            assert!(set.whole.address.ends_with("/audio/transcriptions"));
            assert_eq!(set.live.language, if name == "split" { "vi" } else { "en" });
        }
    }

    #[test]
    fn with_a_key_of_their_own_all_goes_to_deepgram() {
        let folder = std::env::temp_dir().join(format!("hear-own-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (file, key) = (folder.join("second.json"), folder.join("key"));
        fs::write(&key, "the-key").unwrap();
        // The lamp's own way is the relay, and it has a nearer server: their sound and key go to neither.
        let text = r#"{"llm_base_url":"https://campaign-api.autonomous.ai/api/v1/ai","llm_credential_file":"","stt_model":"split","stt_language":"vi"}"#;
        fs::write(&file, text).unwrap();
        let read = || {
            let set = read(&file, Some(&key), Some(&folder)).unwrap();
            set.nearer(near)
        };
        assert!(read().live.nearer().is_some());
        // None given, or an empty one.
        assert_eq!(read().live.key, "the-key");
        let own = folder.join("own_deepgram.key");
        fs::write(&own, "\n").unwrap();
        assert_eq!(
            (read().whole.key, read().whole.signs),
            ("the-key".into(), "Bearer")
        );
        fs::write(&own, "their-key\n").unwrap();
        let theirs = read();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(
            (theirs.live.address.as_str(), theirs.by),
            (LIVE, HeardBy::Nova)
        );
        assert_eq!(theirs.whole.address, WHOLE);
        for service in [theirs.live, theirs.whole] {
            assert!(service.nearer().is_none());
            assert_eq!(
                (service.key.as_str(), service.signs),
                ("their-key", "Token")
            );
            assert_eq!((service.language.as_str(), service.terms.len()), ("vi", 2));
        }
    }

    #[test]
    fn the_relay_has_its_speech_one_step_down() {
        let relay =
            r#","stt_base_url":"https://campaign-api.autonomous.ai/api/v1/ai","stt_model":"split""#;
        let set = set("relay", relay).unwrap();
        let whole = "https://campaign-api.autonomous.ai/api/v1/ai/v1/audio/transcriptions";
        assert_eq!(set.whole.address, whole);
        let set = set.nearer(near);
        // The room's lines and a talk's, each by its own reader.
        let (live, _) = set.live.nearer().unwrap();
        assert_eq!(
            live.address,
            "wss://near.example.invalid/v1/ws/parakeet/audio/transcriptions"
        );
        let (talk, _) = set.talk.unwrap().nearer().unwrap();
        assert_eq!(
            talk.address,
            "wss://near.example.invalid/v1/ws/audio/transcriptions"
        );
        let (whole, _) = set.whole.nearer().unwrap();
        let there = "https://near.example.invalid/v1/audio/transcriptions";
        assert_eq!(
            (whole.address.as_str(), whole.key.as_str()),
            (there, "the-key")
        );
    }

    #[test]
    fn a_fault_in_the_settings_is_told_without_what_they_hold() {
        let error = set("model", r#","stt_model":"other""#).err().unwrap();
        assert!(!error.to_string().contains("the-key"));
        let error = set("broken", r#","stt_model":5"#)
            .err()
            .unwrap()
            .to_string();
        assert!(error.ends_with("second.json: line 1"), "{error}");
    }
}
