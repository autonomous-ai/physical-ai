//! The owner's language, said to a program in the welcome's and the hello's
//! `lamp` (`language`), so a program's own lines can follow it. One code
//! from setup's kept `setup/language` on the bus (#10709's A41: setup
//! publishes it at each start of the lamp and after each new language):
//! `en`, `vi`, `ja`, `zh`, `ko`, `fr` (#8381), `da` (#9703) or `es` (#10520).
//! None kept, no bus, or a value this build does not know is `en`, as the
//! voice takes no language file: a program never has to handle an absence.
//!
//! Read at each welcome and hello (the topic's kept value), so a language
//! the owner changes shows on the next connection, with no restart.
use pai_bus::Bus;
use pai_msgs::SetupLanguage;

/// The codes a program is told, English first.
pub const CODES: [&str; 8] = ["en", "vi", "ja", "zh", "ko", "fr", "da", "es"];

/// The language setup keeps on `bus`, or `en`. Read without a writer list:
/// setup's writers are one-shots, so its kept value is the one there is.
pub fn read(bus: &Bus) -> &'static str {
    bus.latest(SetupLanguage::TOPIC)
        .ok()
        .flatten()
        .and_then(|message| message.parse::<SetupLanguage>().ok())
        .and_then(|kept| kept.language)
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
        assert_eq!(read(&bus), "en", "none kept");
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
            assert_eq!(read(&bus), said, "{language}");
        }
        setup
            .publish_json(pai_ipc::monotonic_us(), &json!(["not", "a", "language"]))
            .unwrap();
        assert_eq!(read(&bus), "en", "not setup's shape");
    }
}
