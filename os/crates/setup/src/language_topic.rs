//! The owner's language on the bus (`setup/language`, #10709's A41, the
//! PM's ruling on #10709 c7900384581): the language file's code, published
//! kept by `pai-setup language` at each start of the lamp
//! (`pai-setup-language.service`, in the target: the bus folder starts
//! empty at boot) and by the change helper after each new language from the
//! app. Setup has no resident program, so the value is kept, never renewed:
//! it stays until the next is published. `pai-skills` reads it in place of
//! the file, and the voice says a change once this tells of it; the voice,
//! control, the first stand and cloud still read the value from the file,
//! each to move in a PR of its own.
use pai_bus::Bus;
use pai_msgs::SetupLanguage;
use std::io::{self, Read};
use std::path::Path;

/// The most bytes of the language file read: one code.
const MOST_BYTES: u64 = 64;

/// The language `file` names, as setup's code or none (no file, or one
/// that names none of setup's codes).
pub fn read(file: &Path) -> SetupLanguage {
    let mut text = String::new();
    let read = std::fs::File::open(file)
        .and_then(|file| file.take(MOST_BYTES).read_to_string(&mut text))
        .is_ok();
    SetupLanguage::of_text(read.then_some(text.as_str()))
}

/// Publish `file`'s language on `bus`, kept; what was published.
pub fn publish(bus: &Bus, file: &Path) -> io::Result<SetupLanguage> {
    let language = read(file);
    let mut publisher =
        bus.publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")?;
    publisher.publish_json(pai_ipc::monotonic_us(), &language)?;
    Ok(language)
}

/// Publish all that setup keeps on `bus` of how the lamp speaks and where it
/// is: the area (`setup/place`), the language, the voice (`setup/voice`), how a
/// person would like it to be (`setup/character`) and the time zone (`setup/zone`), from the files `config` names. The language
/// and the zone published.
pub fn publish_all(
    bus: &Bus,
    config: &crate::serve::Config,
) -> io::Result<(SetupLanguage, pai_msgs::SetupZone)> {
    // First: a place a person cleared isn't told on because something else failed.
    crate::place_topic::publish(bus, config)?;
    let language = publish(bus, &config.language)?;
    crate::voice_topic::publish(bus, &config.language, Path::new(crate::keys::FOLDER))?;
    crate::character_topic::publish(bus, &config.language)?;
    Ok((language, crate::zone_topic::publish(bus, config)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A41: what is published is the file's code, kept for a reader that
    /// starts later; a file gone, or naming no code, publishes none, which a
    /// reader takes as English, as it took no file.
    #[test]
    fn the_language_files_code_is_kept_on_the_bus() {
        let root = std::env::temp_dir().join(format!("sl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(root.join("bus")).unwrap();
        let file = root.join("language");
        let kept = || -> SetupLanguage {
            bus.latest(SetupLanguage::TOPIC)
                .unwrap()
                .unwrap()
                .parse()
                .unwrap()
        };
        std::fs::write(&file, "vi\n").unwrap();
        assert_eq!(
            publish(&bus, &file).unwrap().language.as_deref(),
            Some("vi")
        );
        assert!(kept().other_than_english());
        std::fs::write(&file, "en").unwrap();
        assert_eq!(
            kept().language.as_deref(),
            Some("vi"),
            "kept until the next"
        );
        publish(&bus, &file).unwrap();
        assert_eq!(kept().language.as_deref(), Some("en"));
        assert!(!kept().other_than_english());
        std::fs::write(&file, "klingon").unwrap();
        publish(&bus, &file).unwrap();
        assert_eq!(kept(), SetupLanguage::default());
        std::fs::remove_file(&file).unwrap();
        publish(&bus, &file).unwrap();
        assert_eq!(kept(), SetupLanguage::default());
        let _ = std::fs::remove_dir_all(&root);
    }
}
