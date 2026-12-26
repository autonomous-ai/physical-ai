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
}

/// Speech to text as it is set.
pub struct Settings {
    /// Live, by the model the room's lines go to.
    pub live: Service,
    pub by: HeardBy,
    /// For a whole line.
    pub whole: Service,
    /// It is the relay's own: only then may a nearer server take its place.
    pub on_the_relay: bool,
}

/// Reads `file`; the key is in `key_file` (the unit's credential on a lamp), or where the settings say.
pub fn read(file: &Path, key_file: Option<&Path>) -> io::Result<Settings> {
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
    // Under the split the room's lines go to Parakeet.
    let (by, live) = match set.stt_model.as_deref() {
        Some("parakeet" | "split") => (HeardBy::Parakeet, "ws/parakeet/audio/transcriptions"),
        None | Some("" | "nova") => (HeardBy::Nova, "ws/audio/transcriptions"),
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
        language: language.clone().unwrap_or_else(|| "en".into()),
        // Alone: with its acts' names beside them it wrote "Hey Lamp" right in 1 of 11, without in 7 (26 Dec).
        terms: vec!["Lamp".into(), "Hey Lamp".into()],
        path,
        near: Near::default(),
    };
    Ok(Settings {
        live: service(&socket(&base), live),
        by,
        whole: service(&base, "audio/transcriptions"),
        on_the_relay: on_the_relay(&base),
    })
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
        let settings = read(&file, None);
        fs::remove_dir_all(&folder).unwrap();
        settings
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
            let set = set(name, more).unwrap();
            assert_eq!((set.by, set.live.address.as_str()), (by, live));
            assert_eq!(set.live.key, "the-key");
            assert!(!set.on_the_relay, "{name}");
            assert!(set.whole.address.ends_with("/audio/transcriptions"));
            assert_eq!(set.live.language, if name == "split" { "vi" } else { "en" });
        }
    }

    #[test]
    fn the_relay_has_its_speech_one_step_down() {
        let relay = r#","stt_base_url":"https://campaign-api.autonomous.ai/api/v1/ai""#;
        let set = set("relay", relay).unwrap();
        let whole = "https://campaign-api.autonomous.ai/api/v1/ai/v1/audio/transcriptions";
        assert_eq!(set.whole.address, whole);
        assert!(set.on_the_relay);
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
