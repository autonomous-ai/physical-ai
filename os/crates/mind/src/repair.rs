//! After a cut-in (the mind's checklist, test 161; `mind/decision`'s `repair`, contract): when the
//! person cut in on the mind's words, the next line is answered knowing it.
//!
//! - The mind keeps the decisions whose words went out ([`Spoken`]), the newest [`SPOKEN`], each
//!   for [`CUT_HEARD`].
//! - The voice ends those words with a `robot/outcome` (the mind's own say, or the reply the voice
//!   said for a line, which pai-world ends). One that is `cut` by the person
//!   ([`cut_by_the_person`]) marks its decision cut.
//! - The next line within [`CUT_HEARD`] of a cut decision is given [`CUT_NOTE`], once: the person
//!   may not have heard the rest, and what they say now comes first. Once the voice has told how
//!   much was heard, it is given what was heard and what was not instead ([`crate::held`]).
//!
//! Not yet: a `repair` decision of the mind's own when the cut leaves no words in a quiet room
//! (test 120), and where the words were cut (the voice doesn't tell it on `robot/outcome`).
use pai_msgs::{Actor, RobotOutcome, Went};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long after its words a cut decision is told to the next line: a line past this is a new
/// turn of the talk, not an answer to the cut.
pub const CUT_HEARD: Duration = Duration::from_secs(20);
/// Decisions kept whose words went out, the newest last.
pub const SPOKEN: usize = 8;
/// The voice's `by` for a person's cut-in on a say (`crates/voice/src/say/action/ask.rs`).
pub const BY_THE_PERSON: &str = "person";
/// pai-world's act for a reply the voice said (`crates/world/src/outcome.rs`).
pub const REPLY: &str = "reply";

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

/// Whether `outcome` ends the voice's words cut by the person: a say the person cut in on, or a
/// reply that stopped before its end. A cut by a higher claim or the asker's own cancel names
/// that source instead, and is no person's.
pub fn cut_by_the_person(outcome: &RobotOutcome) -> bool {
    outcome.who == Actor::Voice
        && outcome.outcome == Went::Cut
        && match outcome.by.as_deref() {
            Some(by) => by == BY_THE_PERSON,
            None => outcome.what == REPLY,
        }
}

/// The decisions whose words went out, and when.
#[derive(Default)]
pub struct Spoken {
    decisions: Mutex<VecDeque<(String, Instant)>>,
}

impl Spoken {
    /// `decision`'s words went out now.
    pub fn said(&self, decision: &str) {
        if let Ok(mut decisions) = self.decisions.lock() {
            decisions.push_back((decision.to_owned(), Instant::now()));
            while decisions.len() > SPOKEN {
                decisions.pop_front();
            }
        }
    }

    /// The decisions said within [`CUT_HEARD`].
    pub fn recent(&self) -> Vec<String> {
        self.decisions.lock().map_or_else(
            |_| Vec::new(),
            |decisions| {
                decisions
                    .iter()
                    .filter(|(_, at)| at.elapsed() <= CUT_HEARD)
                    .map(|(decision, _)| decision.clone())
                    .collect()
            },
        )
    }

    /// `decision` told of its cut: no later line is told it again.
    pub fn told(&self, decision: &str) {
        if let Ok(mut decisions) = self.decisions.lock() {
            decisions.retain(|(kept, _)| kept != decision);
        }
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
        // A say the person cut in on, and a reply that stopped.
        assert!(cut_by_the_person(&ended(
            Actor::Voice,
            "say.mind",
            Went::Cut,
            Some("person")
        )));
        assert!(cut_by_the_person(&ended(
            Actor::Voice,
            "reply",
            Went::Cut,
            None
        )));
        // A higher claim's cut, the mind's own cancel, words said whole, another actor's cut.
        for outcome in [
            ended(Actor::Voice, "say.mind", Went::Cut, Some("skill:reminders")),
            ended(Actor::Voice, "say.mind", Went::Cut, Some("pai-mind")),
            ended(Actor::Voice, "say.mind", Went::Cut, None),
            ended(Actor::Voice, "reply", Went::Did, None),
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
        spoken.told("d-3");
        assert!(!spoken.recent().contains(&"d-3".to_owned()));
    }
}
