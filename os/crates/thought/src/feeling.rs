//! What a step's `the mood` answer names. The mind only says it: `pai-expression` holds it and shows
//! it (contract 0.175).
use pai_msgs::{FeelAsk, FeltKind, FeltStrength};

/// What it names, without how strong it is.
pub fn named(answer: &str) -> Option<Option<FeltKind>> {
    felt(answer).map(|felt| felt.map(|(kind, _)| kind))
}

/// The answer of a step with nothing new to feel: what is held goes on, and nothing is asked for.
pub const STILL: &str = "still";

/// Whether it is an answer the form has: a feeling's name, or [`STILL`].
pub fn known(answer: &str) -> bool {
    answer.trim().eq_ignore_ascii_case(STILL) || felt(answer).is_some()
}

/// What a step's mood answer says: the whole answer is the name, in any case, and after a comma how
/// strong it is ("happy, big"); a name alone is a small one. `Some(None)` is `calm`, however strong.
/// An empty answer and anything outside the twelve names and the three strengths say nothing: no word
/// is looked for in it.
pub fn felt(answer: &str) -> Option<Option<(FeltKind, FeltStrength)>> {
    let (name, strength) = match answer.split_once(',') {
        None => (answer, FeltStrength::Small),
        Some((name, strength)) => (
            name,
            match strength.trim().to_ascii_lowercase().as_str() {
                "small" => FeltStrength::Small,
                "medium" => FeltStrength::Medium,
                "big" => FeltStrength::Big,
                _ => return None,
            },
        ),
    };
    FeelAsk::named(name.trim()).map(|named| named.map(|kind| (kind, strength)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "happy, big": the strength after the name. Any other word there and it says nothing.
    #[test]
    fn a_step_says_how_strong_its_feeling_is() {
        for (answer, strength) in [
            ("happy", FeltStrength::Small),
            ("happy, small", FeltStrength::Small),
            (" Happy ,Medium", FeltStrength::Medium),
            ("happy, big", FeltStrength::Big),
        ] {
            assert_eq!(
                felt(answer),
                Some(Some((FeltKind::Happy, strength))),
                "{answer}"
            );
            assert_eq!(named(answer), Some(Some(FeltKind::Happy)), "{answer}");
        }
        assert_eq!(felt("calm, big"), Some(None));
        for answer in ["happy, very", "happy, big, sad", "big", "happy big", ","] {
            assert_eq!(felt(answer), None, "{answer}");
        }
    }

    /// It names nothing, so nothing is asked for, and it is no answer the form doesn't have.
    #[test]
    fn still_names_no_feeling_and_is_known() {
        for answer in ["still", " Still "] {
            assert_eq!(felt(answer), None);
            assert!(known(answer), "{answer}");
        }
        assert!(known("calm") && known("happy, big"));
        assert!(!known("") && !known("glad"));
    }

    #[test]
    fn only_an_answer_that_is_a_feelings_name_names_it() {
        for (kind, name) in FeltKind::NAMED {
            assert_eq!(named(name), Some(Some(kind)));
            assert_eq!(
                named(&format!(" {} ", name.to_uppercase())),
                Some(Some(kind))
            );
        }
        assert_eq!(named(" Calm"), Some(None));
        for answer in ["happy, they are back", "not happy", "glad", ""] {
            assert_eq!(named(answer), None, "{answer:?}");
        }
    }
}
