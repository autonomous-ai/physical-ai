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

    #[test]
    fn whole_holding_phrases_accept_case_spacing_and_terminal_punctuation() {
        for phrase in [
            "Let me think",
            "One moment.",
            "give me a second!",
            "  LET ME\nTHINK...  ",
            "Just a moment.",
            "Let me think for a second.",
            "Let me check that one.",
            "let me check",
            "Let me look that up…",
            "Let me find out!",
        ] {
            assert!(holding_only(phrase), "{phrase}");
        }
        for phrase in [
            "",
            "  ...",
            "Let me see",
            "  LET ME\nSEE…  ",
            "Let me see. It is yellow.",
            "One moment of silence",
            "Give me a second opinion",
            "Let me think about your answer: four.",
            "\"Let me think\"",
            "I said let me see",
            "Let me see: four",
            "one moment; the answer is four",
            "Let me think. Let me think.",
            // A check with its answer is no holding answer. "Let me look."
            // and "Let me check the light" moved to the promises (#4711):
            // a promise left unkept with no call is what the continuation
            // is for.
            "Let me check: it's $1,895.",
            "Let me check that one. It's about $1,800.",
        ] {
            assert!(!holding_only(phrase), "{phrase}");
        }
    }

    #[test]
    fn a_last_sentence_promising_a_check_is_a_holding_answer() {
        for phrase in [
            // The first builder's lamp-4ace run, 31 Oct (#4711).
            "Let me look.",
            "Let me see how it's going.",
            "Hmm, \"Aaron Chan\" — do you mean the Aeron chair? Let me check the price.",
            // #4684's price lines, the promises (that run's first two made
            // their search, so the call keeps them out).
            "Let me check.",
            "I'll check that for you.",
            "Hmm — Herman Miller's Aeron, right? Let me look.",
            "I’ll look it up",
            "Let me check the light",
            "Let me see if it's open.",
        ] {
            assert!(holding_only(phrase), "{phrase}");
        }
        for phrase in [
            // #4684's price lines, the answers.
            "$499 on Autonomous's own page for the ErgoChair Pro.",
            "Four hundred ninety-nine dollars, straight from Autonomous's own page.",
            "Then $449 it is — …I'm not going to argue with the page.",
            "Ah, then 449 it is — the page in front of you wins. My search must've pulled an older price.",
            // A check followed by its answer.
            "Let me check. It's $1,895.",
            "Let me check — it's $1,895.",
            "Let me check... it's 499.",
            // A bare "let me see" may ask to be shown something.
            "Let me see.",
            "Let me see it.",
            "Let me see that!",
            // A question, alone or last.
            "Do you mean the Aeron chair?",
            "Let me check the price, shall I?",
            "Let me know if you need anything.",
            "\"Let me check\"",
            "Let me checkmate you.",
            // An opener followed by more than a short object is no promise.
            "Sounds fun! I'll look forward to it.",
            "I'll check in on you tomorrow.",
            "Let me check the price and it's 499 dollars.",
            "It's 391. I'll check again if you like.",
            "Let me see if it's open and tell you what I think.",
        ] {
            assert!(!holding_only(phrase), "{phrase}");
        }
    }

    #[test]
    fn full_width_terminators_end_a_sentence_and_a_question() {
        for phrase in [
            "Let me check the price。",
            "It's a chair。Let me check the price。",
            "Do you mean the Aeron chair？Let me check！",
        ] {
            assert!(holding_only(phrase), "{phrase}");
        }
        for phrase in [
            "Let me check the price？",
            "Let me check。It's 499。",
            "Let me check！It's 499.",
        ] {
            assert!(!holding_only(phrase), "{phrase}");
        }
    }
}
