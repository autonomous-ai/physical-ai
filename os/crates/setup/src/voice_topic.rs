//! The voice the lamp speaks in, on the bus (`setup/voice`), published where the owner's language is
//! ([`crate::language_topic`]), and by the keys helper after each change of a person's own voice.
use crate::keys::{Service, Store};
use pai_bus::Bus;
use pai_msgs::{SetupVoice, chosen_voice, own_voice};
use std::io::{self, Read};
use std::path::Path;

/// The most bytes read of the chosen voice's file: one name.
const MOST_BYTES: u64 = 256;

/// The voice, as the voice itself picks it at its start: a person's own where that service speaks the lamp's language, else the one kept beside the
/// `language` file, else the language's. `own` is the folder of their own keys.
pub fn read(language: &Path, own: &Path) -> SetupVoice {
    let mut voice = selected(language, own);
    if voice
        .own
        .as_deref()
        .is_none_or(|name| name == Service::ElevenLabs.name())
    {
        voice.speed = Some(speed(language).to_owned());
    }
    voice
}

/// As in the answer to voice/set, no chosen pace means the voice's normal pace.
pub(crate) fn speed(language: &Path) -> &'static str {
    let kept = std::fs::read_to_string(language.with_file_name(pai_msgs::SPEECH_SPEED_FILE))
        .unwrap_or_default();
    pai_msgs::SPEECH_SPEEDS
        .into_iter()
        .find(|speed| *speed == kept.trim())
        .unwrap_or("normal")
}

fn selected(language: &Path, own: &Path) -> SetupVoice {
    let store = Store(own.to_owned());
    let code = crate::language_topic::read(language).language;
    if let Some(service) = Service::VOICES
        .into_iter()
        .filter(|service| own_voice::speaks(service.id(), code.as_deref()))
        .find(|service| store.has(*service))
    {
        return SetupVoice {
            speed: None,
            // Gemini's voices go by name; the others by an id that says nothing to a person.
            voice: (service == Service::GeminiVoice)
                .then(|| store.voice_id(service))
                .flatten(),
            own: Some(service.name().to_owned()),
        };
    }
    if pai_msgs::phonon::speaks(code.as_deref().unwrap_or_default())
        && let Some(voice) = store.phonon()
    {
        return SetupVoice {
            speed: None,
            voice: Some(voice.name.to_owned()),
            own: Some("Phonon".to_owned()),
        };
    }
    let mut kept = String::new();
    let chosen = std::fs::File::open(language.with_file_name("voice"))
        .and_then(|file| file.take(MOST_BYTES).read_to_string(&mut kept))
        .ok()
        .and_then(|_| chosen_voice::fit_voice(&kept).ok().flatten());
    let name = chosen
        .unwrap_or_else(|| chosen_voice::of_language(code.as_deref().unwrap_or("en")).to_owned());
    SetupVoice {
        speed: None,
        voice: Some(name),
        own: None,
    }
}

/// Publish it on `bus`, kept; what was published.
pub fn publish(bus: &Bus, language: &Path, own: &Path) -> io::Result<SetupVoice> {
    let voice = read(language, own);
    let mut publisher =
        bus.publisher_declared(SetupVoice::TOPIC, &SetupVoice::declaration(), "setup")?;
    publisher.publish_json(pai_ipc::monotonic_us(), &voice)?;
    Ok(voice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// What is said is what the lamp speaks in: the language's voice, then the one chosen, then the
    /// person's own over both, and back.
    #[test]
    fn the_voice_said_is_the_one_the_lamp_speaks_in() {
        let root = std::env::temp_dir().join(format!("sv-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let own = root.join("own");
        fs::create_dir_all(&own).unwrap();
        let bus = Bus::new(root.join("bus")).unwrap();
        let language = root.join("language");
        assert_eq!(read(&language, &own).speed.as_deref(), Some("normal"));
        fs::write(root.join("speech-speed"), "slow\n").unwrap();
        assert_eq!(
            publish(&bus, &language, &own).unwrap().speed.as_deref(),
            Some("slow")
        );
        let said = || -> (Option<String>, Option<String>) {
            publish(&bus, &language, &own).unwrap();
            let kept: SetupVoice = bus
                .latest(SetupVoice::TOPIC)
                .unwrap()
                .unwrap()
                .parse()
                .unwrap();
            assert!(kept.check().is_ok());
            (kept.voice, kept.own)
        };
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(said(), (some("Piper"), None));
        fs::write(&language, "vi\n").unwrap();
        assert_eq!(said(), (some("Ngan"), None));
        fs::write(root.join("voice"), "Brian\n").unwrap();
        assert_eq!(said(), (some("Brian"), None));
        fs::write(own.join(Service::HeyGen.key_file()), "made-up").unwrap();
        fs::write(own.join(Service::HeyGen.voice_file().unwrap()), "abc123\n").unwrap();
        assert_eq!(said(), (None, some("HeyGen")));
        // Gradium has no Vietnamese, so there the voice speaks in the lamp's own.
        fs::remove_file(own.join(Service::HeyGen.key_file())).unwrap();
        fs::write(own.join(Service::Gradium.key_file()), "made-up").unwrap();
        assert_eq!(said(), (some("Brian"), None));
        fs::write(&language, "en\n").unwrap();
        assert_eq!(said(), (None, some("Gradium")));
        fs::write(&language, "vi\n").unwrap();
        fs::write(root.join("voice"), "Nobody\n").unwrap();
        assert_eq!(said(), (some("Ngan"), None));
        // As in pai-speak, a kept English voice is inactive in Vietnamese.
        let local = pai_msgs::phonon::VOICES[0];
        Store(own.clone()).keep_phonon(local).unwrap();
        assert_eq!(said(), (some("Ngan"), None));
        fs::write(&language, "en\n").unwrap();
        assert_eq!(said(), (some(local.name), some("Phonon")));
        let _ = fs::remove_dir_all(&root);
    }
}
