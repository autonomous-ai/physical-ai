//! The checks on the provider file every installed lamp has.
use pai_gemini::{
    Error, GOOGLE_ENDPOINT, MAX_CONTEXT_TOKENS, MAX_THINKING_BUDGET, SessionConfig, ThinkingLevel,
    Timeouts, valid_credential,
};
use serde_json::json;
use std::time::Duration;

const LEVELS: [(&str, ThinkingLevel); 4] = [
    ("MINIMAL", ThinkingLevel::Minimal),
    ("LOW", ThinkingLevel::Low),
    ("MEDIUM", ThinkingLevel::Medium),
    ("HIGH", ThinkingLevel::High),
];

fn configuration() -> SessionConfig {
    SessionConfig::new("wss://proxy.example/live").unwrap()
}

fn model(name: &str) -> SessionConfig {
    configuration().model(name).unwrap()
}

#[test]
fn an_endpoint_is_wss_and_carries_no_credential() {
    for endpoint in [
        "ws://localhost/live",
        "https://localhost/live",
        "wss://user:password@host/live",
        "wss://host/live?key=secret",
        "wss://host/live#secret",
        "wss:///live",
    ] {
        assert!(SessionConfig::new(endpoint).is_err(), "{endpoint}");
    }
    assert!(SessionConfig::new(GOOGLE_ENDPOINT).is_ok());
    assert!(configuration().model("model/../escape").is_err());
    assert!(configuration().voice("").is_err());
    assert!(configuration().voice("Kore").is_ok());
}

#[test]
fn a_credential_fits_in_a_header() {
    let long = "k".repeat(4_097);
    for value in [
        "",
        " leading",
        "trailing ",
        "bad\r\nHeader: injected",
        "a\0b",
        "a\u{7f}b",
        "clé",
        &long,
    ] {
        assert!(!valid_credential(value), "{value:?}");
    }
    assert!(valid_credential("test-only"));
    assert!(valid_credential(&long[1..]));
}

#[test]
fn both_waits_are_finite_and_no_answer_ends_first() {
    let takes = |response, unanswered| {
        configuration()
            .timeouts(Timeouts {
                response,
                unanswered,
            })
            .is_ok()
    };
    let second = Duration::from_secs(1);
    assert!(takes(second * 30, None));
    assert!(takes(second * 30, Some(second)));
    assert!(!takes(Duration::ZERO, None));
    assert!(!takes(second * 301, None));
    assert!(!takes(second, Some(second)));
    assert!(!takes(second, Some(Duration::ZERO)));
    assert!(configuration().timeouts(Timeouts::default()).is_ok());
}

#[test]
fn a_thinking_budget_is_bounded_and_never_with_a_level() {
    for budget in [0, 512, MAX_THINKING_BUDGET] {
        assert!(configuration().thinking_budget(budget).is_ok());
    }
    assert!(
        configuration()
            .thinking_budget(MAX_THINKING_BUDGET + 1)
            .is_err()
    );
    // One or the other: a level after a budget, or a budget after a level.
    let extended = || model("gemini-3.8-live-extended-thinking");
    assert!(
        extended()
            .thinking_budget(0)
            .unwrap()
            .thinking_level(ThinkingLevel::Low)
            .is_err()
    );
    assert!(
        extended()
            .thinking_level(ThinkingLevel::Low)
            .unwrap()
            .thinking_budget(0)
            .is_err()
    );
}

#[test]
fn a_context_bound_must_shrink_the_history() {
    assert!(configuration().context_window(6_000, 3_000).is_ok());
    for (trigger, target) in [
        (3_000, 3_000),
        (3_000, 6_000),
        (6_000, 0),
        (MAX_CONTEXT_TOKENS + 1, 3_000),
    ] {
        assert!(configuration().context_window(trigger, target).is_err());
    }
}

#[test]
fn thinking_levels_parse_and_serialize_only_explicit_protocol_values() {
    for (text, level) in LEVELS {
        assert_eq!(text.parse::<ThinkingLevel>().unwrap(), level);
        assert_eq!(
            serde_json::from_value::<ThinkingLevel>(json!(text)).unwrap(),
            level
        );
        assert_eq!(serde_json::to_value(level).unwrap(), json!(text));
    }
    for text in [
        "",
        "low",
        " Low",
        "LOW ",
        "0",
        "AUTO",
        "THINKING_LEVEL_UNSPECIFIED",
        "LOW\n",
    ] {
        assert_eq!(
            text.parse::<ThinkingLevel>().unwrap_err(),
            Error::InvalidConfiguration
        );
        assert!(serde_json::from_value::<ThinkingLevel>(json!(text)).is_err());
    }
    for value in [json!(null), json!(1), json!({}), json!(["LOW"])] {
        assert!(serde_json::from_value::<ThinkingLevel>(value).is_err());
    }
}

#[test]
fn known_incompatible_requests_fail_also_when_the_model_changes_after() {
    for (_, level) in LEVELS {
        assert!(configuration().thinking_level(level).is_err());
        let aliased = model("proxy-model-alias").thinking_level(level).unwrap();
        assert!(aliased.clone().model("gemini-3.8-live").is_err());
        let extended = "gemini-3.8-live-extended-thinking";
        let refused = level == ThinkingLevel::Minimal;
        assert_eq!(model(extended).thinking_level(level).is_err(), refused);
        assert_eq!(aliased.model(extended).is_err(), refused);
    }
    // A name that only contains a known one inherits nothing from it.
    for alias in [
        "my-gemini-3.8-live-alias",
        "proxy-native-audio-test",
        "proxy-extended-thinking-test",
        "proxy-2.5-test",
    ] {
        assert!(model(alias).thinking_level(ThinkingLevel::Minimal).is_ok());
    }
}

#[test]
fn language_tags_are_bounded() {
    for language in [
        "en",
        "vi",
        "en-US",
        "vi-VN",
        "cmn-CN",
        "zh-Hant-TW",
        "es-419",
        "EN-us",
    ] {
        assert!(configuration().language_code(language).is_ok());
    }
    for language in [
        "",
        "en_US",
        " en-US",
        "en-US ",
        "en\nUS",
        "en\0",
        "-en",
        "en-",
        "en--US",
        "12-US",
        "éñ-US",
        "e-US",
        "abcdefghi-US",
        "en-abcdefghi",
        "en-u-ca-gregory",
    ] {
        assert!(
            configuration().language_code(language).is_err(),
            "accepted {language:?}"
        );
    }
    let limit = format!("eng{}-abcde", "-abcdefgh".repeat(6));
    assert_eq!(limit.len(), 63);
    assert!(configuration().language_code(&limit).is_ok());
    assert!(configuration().language_code(&(limit + "f")).is_err());
}
