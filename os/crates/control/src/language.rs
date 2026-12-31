//! The owner's language, said to a program in the welcome's and the hello's
//! `lamp` (`language`), so a program's own lines can follow it. One code
//! from setup's kept `setup/language` on the bus (#10709's A41: setup
//! publishes it at each start of the lamp and after each new language):
//! `en`, `vi`, `ja`, `zh`, `ko`, `fr` (#8381), `da` (#9703) or `es` (#10520).
//! None kept, no bus, or a value this build does not know is `en`, as the
//! voice takes no language file: a program never has to handle an absence.
//!
//! Read at each welcome and hello, so a language the owner changes shows on the next connection, with no restart: from
//! `world/state`'s `me`, and from the topic itself only for as long as the world hasn't said one since it began. Taken for
//! "none" then, a program in a Vietnamese home would be told English for as long as it stays connected.
use pai_bus::Bus;
use pai_msgs::{SetupLanguage, WorldMe};

/// The codes a program is told, English first.
pub const CODES: [&str; 8] = ["en", "vi", "ja", "zh", "ko", "fr", "da", "es"];

/// The language by `me`, or while that has none, the one setup keeps on `bus`; else `en`. The topic is read without a
/// writer list: setup's writers are one-shots, so its kept value is the one there is.
pub fn read(me: Option<WorldMe>, bus: &Bus) -> &'static str {
    let kept = || (bus.latest(SetupLanguage::TOPIC).ok()?)?.parse().ok();
    me.and_then(|me| me.language)
        .or_else(kept)
        .and_then(|kept: SetupLanguage| kept.language)
        .and_then(|code| CODES.into_iter().find(|known| *known == code))
        .unwrap_or(CODES[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_kept_code_is_said_as_it_is_and_the_rest_is_english() {
        let dir = crate::npu::tests::Dir::new();
        let bus = Bus::new(&dir.0).unwrap();
        assert_eq!(read(None, &bus), "en", "none kept");
        let mut setup = bus
            .publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")
            .unwrap();
        for (language, said) in [
            (json!("vi"), "vi"),
            (json!("ja"), "ja"),
            (json!("zh"), "zh"),
            (json!("ko"), "ko"),
            (json!("fr"), "fr"),
            (json!("da"), "da"),
            (json!("es"), "es"),
            (json!("en"), "en"),
            (json!(null), "en"),
            (json!("de"), "en"),
            (json!("VI"), "en"),
        ] {
            setup
                .publish_json(pai_ipc::monotonic_us(), &json!({ "language": language }))
                .unwrap();
            assert_eq!(read(None, &bus), said, "{language}");
        }
        setup
            .publish_json(pai_ipc::monotonic_us(), &json!(["not", "a", "language"]))
            .unwrap();
        assert_eq!(read(None, &bus), "en", "not setup's shape");
    }

    /// What the world says goes, also that none is set; what it hasn't said yet is no "none".
    #[test]
    fn the_worlds_word_goes_and_its_silence_is_no_word() {
        let dir = crate::npu::tests::Dir::new();
        let bus = Bus::new(&dir.0).unwrap();
        let mut setup = bus
            .publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")
            .unwrap();
        let vietnamese = json!({"language": "vi"});
        setup
            .publish_json(pai_ipc::monotonic_us(), &vietnamese)
            .unwrap();
        let me = |said: serde_json::Value| WorldMe::of(&said);
        assert_eq!(
            read(me(json!({"language": {"language": "ja"}})), &bus),
            "ja"
        );
        assert_eq!(
            read(me(json!({"language": {"language": null}})), &bus),
            "en"
        );
        assert_eq!(read(me(json!({})), &bus), "vi");
        assert_eq!(read(None, &bus), "vi");
    }
}
