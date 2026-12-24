//! The usage-limit line with when the limit comes back (#7346), in the
//! owner's language and the lamp's local time.

use crate::language::Language;

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-17T00:00:00Z, 7 AM in Ho Chi Minh City, a Tuesday there.
    const RESET: i64 = 1_794_873_600;
    const HCM: i32 = 7 * 3_600;

    #[test]
    fn within_a_day_the_hour_is_said_in_english_and_vietnamese() {
        let now = RESET - 3 * 3_600;
        assert_eq!(
            line_at(None, RESET, now, HCM).as_deref(),
            Some("I've hit my usage limit. It comes back at 7 AM.")
        );
        assert_eq!(
            line_at(Some(Language::Vietnamese), RESET, now, HCM).as_deref(),
            Some("Mình hết hạn mức rồi, 7 giờ sáng sẽ có lại.")
        );
        let half = RESET + 12 * 3_600 + 30 * 60;
        assert_eq!(
            line_at(None, half, now, HCM).as_deref(),
            Some("I've hit my usage limit. It comes back at 7:30 PM.")
        );
        assert_eq!(
            line_at(Some(Language::Vietnamese), half, now, HCM).as_deref(),
            Some("Mình hết hạn mức rồi, 7 giờ 30 tối sẽ có lại.")
        );
    }

    #[test]
    fn past_a_day_the_day_is_said_and_a_past_reset_says_nothing() {
        let now = RESET - 2 * 86_400;
        assert_eq!(
            line_at(None, RESET, now, HCM).as_deref(),
            Some("I've hit my usage limit. It comes back on Tuesday.")
        );
        assert_eq!(
            line_at(Some(Language::Vietnamese), RESET, now, HCM).as_deref(),
            Some("Mình hết hạn mức rồi, thứ Ba sẽ có lại.")
        );
        assert_eq!(
            line_at(Some(Language::French), RESET, now, HCM).as_deref(),
            Some("J'ai atteint ma limite d'utilisation. Elle revient mardi.")
        );
        assert_eq!(
            line_at(
                Some(Language::French),
                RESET + 12 * 3_600 + 30 * 60,
                RESET - 3_600,
                HCM
            )
            .as_deref(),
            Some("J'ai atteint ma limite d'utilisation. Elle revient à 19 h 30.")
        );
        assert_eq!(
            line_at(Some(Language::Danish), RESET, now, HCM).as_deref(),
            Some("Jeg har nået min forbrugsgrænse. Den er tilbage på tirsdag.")
        );
        assert_eq!(
            line_at(
                Some(Language::Danish),
                RESET + 12 * 3_600 + 30 * 60,
                RESET - 3_600,
                HCM
            )
            .as_deref(),
            Some("Jeg har nået min forbrugsgrænse. Den er tilbage klokken 19.30.")
        );
        assert_eq!(
            line_at(Some(Language::Spanish), RESET, now, HCM).as_deref(),
            Some("Llegué a mi límite de uso. Vuelve el martes.")
        );
        assert_eq!(
            line_at(
                Some(Language::Spanish),
                RESET + 12 * 3_600 + 30 * 60,
                RESET - 3_600,
                HCM
            )
            .as_deref(),
            Some("Llegué a mi límite de uso. Vuelve a las 19:30.")
        );
        assert_eq!(line_at(None, RESET, RESET, HCM), None);
        assert_eq!(line_at(None, RESET, RESET + 60, HCM), None);
    }

    #[test]
    fn each_language_says_the_hour() {
        let now = RESET - 3_600;
        for language in [
            Language::Japanese,
            Language::Chinese,
            Language::Korean,
            Language::French,
            Language::Danish,
            Language::Spanish,
        ] {
            let line = line_at(Some(language), RESET, now, HCM).unwrap_or_default();
            assert!(line.contains('7'), "{language:?}: {line}");
        }
    }
}
