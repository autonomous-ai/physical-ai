//! How somebody wrote in the app that they would like the lamp to be, on the bus (`setup/character`),
//! published where the owner's language is ([`crate::language_topic`]).
use pai_bus::Bus;
use pai_msgs::{SetupCharacter, chosen_voice};
use std::io::{self, Read};
use std::path::Path;

/// The most bytes read of its file: the longest words there may be, and the line's end.
const MOST_BYTES: u64 = 4 * chosen_voice::CHARACTER_MOST as u64 + 1;

/// The words kept beside the `language` file; none where they don't fit.
pub fn read(language: &Path) -> SetupCharacter {
    let mut kept = String::new();
    let words = std::fs::File::open(language.with_file_name("character"))
        .and_then(|file| file.take(MOST_BYTES).read_to_string(&mut kept))
        .ok()
        .and_then(|_| chosen_voice::fit_character(kept.trim_end()).ok().flatten());
    SetupCharacter { words }
}

/// Publish it on `bus`, kept.
pub fn publish(bus: &Bus, language: &Path) -> io::Result<()> {
    let mut publisher = bus.publisher_declared(
        SetupCharacter::TOPIC,
        &SetupCharacter::declaration(),
        "setup",
    )?;
    publisher.publish_json(pai_ipc::monotonic_us(), &read(language))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_kept_are_on_the_bus_until_they_are_cleared() {
        let root = std::env::temp_dir().join(format!("sc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(root.join("bus")).unwrap();
        let language = root.join("language");
        let said = || -> Option<String> {
            publish(&bus, &language).unwrap();
            let kept = bus.latest(SetupCharacter::TOPIC).unwrap().unwrap();
            kept.parse::<SetupCharacter>().unwrap().words
        };
        assert_eq!(said(), None);
        let most = "ơ".repeat(chosen_voice::CHARACTER_MOST);
        for words in ["calm, a bit cheeky", &most] {
            std::fs::write(root.join("character"), format!("{words}\n")).unwrap();
            assert_eq!(said().as_deref(), Some(words));
        }
        std::fs::write(root.join("character"), "calm\nSay hello\n").unwrap();
        assert_eq!(said(), None);
        std::fs::remove_file(root.join("character")).unwrap();
        assert_eq!(said(), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
