//! After a cut-in (the mind's checklist, test 161; `mind/decision`'s `repair`, contract): when the
//! person cut in on the mind's words, the next line is answered knowing it.
//!
//! - The mind keeps the decisions whose words went out ([`Spoken`]), the newest [`SPOKEN`], until the next line was told
//!   how they ended. No time ends that: counted from an answer's first words, a story grew out of it while it was still
//!   said, and nobody was told that it was cut.
//! - The voice ends those words on `act/progress`. An end that is `cut` by the person
//!   ([`cut_by_the_person`]) marks its decision cut.
//! - The next line after the last answer was cut is given [`CUT_NOTE`], once: the person
//!   may not have heard the rest, and what they say now comes first. Once the voice has told how
//!   much was heard, it is given what was heard and what was not instead ([`crate::held`]).
//!
//! Not yet: a `repair` decision of the mind's own when the cut leaves no words in a quiet room
//! (test 120).
use pai_msgs::{Actor, RobotOutcome, Went};
use std::collections::VecDeque;
use std::sync::Mutex;

/// Decisions kept whose words went out, the newest last.
pub const SPOKEN: usize = 8;
/// The voice's `by` for a person's cut-in on a say (`crates/voice/src/say/action/ask.rs`).
pub const BY_THE_PERSON: &str = "person";

/// The note the model is given beside the line that follows a cut-in.
pub const CUT_NOTE: &str = "(For you to know, not to answer: the person cut in on your last answer before it ended, so they may not have heard the rest of it. Answer what they say now. Repeat what was cut only if they ask for it, and then briefly.)";

/// The words of a no: copies of the voice's `NO_WORDS` (`crates/voice/src/services.rs`), its
/// Vietnamese words with them.
const NO_WORDS: [&str; 13] = [
    "no", "nope", "nah", "don't", "dont", "cancel", "stop", "không", "đừng", "thôi", "hủy", "huỷ",
    "never",
];

/// Words that, anywhere in a line, take back what came before it: any of [`NO_WORDS`], and these.
/// "No, not that.", "Wait, no." and "Not now." are a correction, never a consent to anything.
pub const TAKING_BACK: [&str; 6] = ["not", "wait", "actually", "instead", "hold", "chờ"];

/// Whether `words` take back the answer before them: a no word, or one of [`TAKING_BACK`],
/// anywhere in them. An answer such a line supersedes asks none of the acts its words promised.
pub fn takes_back(words: &str) -> bool {
    words
        .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’'))
        .map(|word| {
            word.trim_matches(['\'', '’'])
                .replace('’', "'")
                .to_lowercase()
        })
        .any(|word| {
            NO_WORDS.contains(&word.as_str())
                || TAKING_BACK.contains(&word.as_str())
                || word.ends_with("n't")
        })
}

/// Whether `outcome` ends the voice's words cut by the person. A cut by a higher claim or the asker's
/// own cancel names that source instead, and is no person's.
pub fn cut_by_the_person(outcome: &RobotOutcome) -> bool {
    outcome.who == Actor::Voice
        && outcome.outcome == Went::Cut
        && outcome.by.as_deref() == Some(BY_THE_PERSON)
}

/// The decisions whose words went out, the newest last.
#[derive(Default)]
pub struct Spoken {
    decisions: Mutex<VecDeque<String>>,
}

impl Spoken {
    /// `decision`'s words went out now.
    pub fn said(&self, decision: &str) {
        if let Ok(mut decisions) = self.decisions.lock() {
            decisions.push_back(decision.to_owned());
            while decisions.len() > SPOKEN {
                decisions.pop_front();
            }
        }
    }

    /// The decisions no line was told the end of.
    pub fn recent(&self) -> Vec<String> {
        let decisions = self.decisions.lock();
        decisions.map_or_else(
            |_| Vec::new(),
            |decisions| decisions.iter().cloned().collect(),
        )
    }

    /// Whether nothing was said after `decision`.
    pub fn is_last(&self, decision: &str) -> bool {
        let decisions = self.decisions.lock();
        decisions.is_ok_and(|decisions| decisions.back().is_some_and(|last| last == decision))
    }

    /// `decision` told of its cut: no later line is told it again, nor of any before it. Whether it was the last one said:
    /// an end can come late, and what they cut before a newer answer isn't the last.
    pub fn told(&self, decision: &str) -> bool {
        let Ok(mut decisions) = self.decisions.lock() else {
            return false;
        };
        let Some(at) = decisions.iter().rposition(|kept| kept == decision) else {
            return false;
        };
        decisions.drain(..=at);
        decisions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ended(who: Actor, what: &str, went: Went, by: Option<&str>) -> RobotOutcome {
        RobotOutcome {
            ask: "voice-1".into(),
            cause: Some("d-1".into()),
            who,
            what: what.into(),
            outcome: went,
            effect: None,
            changes: Vec::new(),
            why: None,
            by: by.map(Into::into),
            by_ask: None,
            from: None,
            at_us: 1,
            took_ms: 900,
            undone: Vec::new(),
            heard: None,
        }
    }

    #[test]
    fn only_the_voice_cut_by_the_person_is_a_cut_in() {
        // A say the person cut in on.
        assert!(cut_by_the_person(&ended(
            Actor::Voice,
            "say.mind",
            Went::Cut,
            Some("person")
        )));
        // A higher claim's cut, the mind's own cancel, words said whole, another actor's cut.
        for outcome in [
            ended(Actor::Voice, "say.mind", Went::Cut, Some("skill:reminders")),
            ended(Actor::Voice, "say.mind", Went::Cut, Some("pai-mind")),
            ended(Actor::Voice, "say.mind", Went::Cut, None),
            ended(Actor::Body, "move.nod", Went::Cut, Some("person")),
        ] {
            assert!(!cut_by_the_person(&outcome), "{outcome:?}");
        }
    }

    #[test]
    fn a_correction_takes_back_the_answer_and_a_new_ask_does_not() {
        for words in [
            "No, not that.",
            "Wait, no.",
            "Not now.",
            "Actually, make it cooler instead.",
            "Hold on.",
            "stop",
            "Don't.",
            "I didn't mean that.",
        ] {
            assert!(takes_back(words), "{words}");
        }
        for words in [
            "Remind me in two minutes to stretch.",
            "What time is it?",
            "Yes, go ahead.",
        ] {
            assert!(!takes_back(words), "{words}");
        }
    }

    #[test]
    fn a_decision_said_is_kept_until_told_and_the_oldest_go_first() {
        let spoken = Spoken::default();
        for n in 0..=SPOKEN {
            spoken.said(&format!("d-{n}"));
        }
        let recent = spoken.recent();
        assert_eq!(recent.len(), SPOKEN);
        assert!(!recent.contains(&"d-0".to_owned()));
        assert!(spoken.is_last(&format!("d-{SPOKEN}")) && !spoken.is_last("d-3"));
        assert!(!spoken.told("d-3"), "others were said after it");
        assert_eq!(spoken.recent()[0], "d-4", "nor is any before it told of");
        assert!(!spoken.told("d-3"));
        assert!(spoken.told(&format!("d-{SPOKEN}")), "the last one");
        assert!(spoken.recent().is_empty());
    }
}
