//! Whether a reply only asks the person to wait, or ends promising a check
//! it never called.
//!
//! This never sends input or grants speech. The coordinator decides whether
//! one continuation can still be asked of the voice that said the phrase.

pub(crate) const ENVIRONMENT: &str = "PAI_HOLDING_ANSWER";
pub(crate) const FLAG: &str = "--holding-answer";
pub(crate) const NOTE: &str = "Go on: you said you would, so say it now.";

pub(crate) fn on() -> bool {
    enabled(pai_env::var(ENVIRONMENT).ok().as_deref())
}

fn enabled(value: Option<&str>) -> bool {
    value == Some("on")
}

pub(crate) fn arguments_from_environment() -> Vec<String> {
    arguments(pai_env::var(ENVIRONMENT).ok().as_deref())
}

fn arguments(value: Option<&str>) -> Vec<String> {
    if enabled(value) {
        vec![FLAG.to_owned()]
    } else {
        Vec::new()
    }
}

pub(crate) fn take(flags: &[String]) -> (bool, &[String]) {
    match flags.first().map(String::as_str) {
        Some(FLAG) => (true, &flags[1..]),
        _ => (false, flags),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_explicit_on_value_enables_holding_answers() {
        for value in [None, Some(""), Some("off"), Some("true"), Some("ON")] {
            assert!(!enabled(value));
        }
        assert!(enabled(Some("on")));
    }

    #[test]
    fn holding_worker_arguments_are_empty_unless_on_and_preserve_the_following_flags() {
        for value in [None, Some(""), Some("off"), Some("true"), Some("ON")] {
            assert!(arguments(value).is_empty(), "{value:?}");
        }
        let mut flags = arguments(Some("on"));
        assert_eq!(flags, [FLAG]);
        flags.push("--camera".into());
        let (on, rest) = take(&flags);
        assert!(on);
        assert_eq!(rest, ["--camera"]);
        let (on, rest) = take(&flags[1..]);
        assert!(!on);
        assert_eq!(rest, ["--camera"]);
    }
}
