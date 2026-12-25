//! A lamp set up with nobody known gets a way back (#7876,
//! `PAI_FACE_LEARN_LATER`, `on` only): on lamp-e82d the owner's face was
//! never kept at setup, so every later conversation kept nothing. With the
//! eyes knowing nobody, one face in view seen saying a greeting, and the
//! lamp's answer to it over, the walk asks once, in its own words, "What
//! should I call you?" It is getting to know someone, never a consent
//! question.
//!
//! - **The answer** is a line like any other: the voice has no function of
//!   its own for it, to keep a face or to take a no.
//! - **The ask** is the walk's own line ([`ASK`], said as written, no chat):
//!   nothing is read from memory for it, and the second route keeps its
//!   exchange out of memory ([`is_ask`]).
//! - **Bounds**, kept in the walk's file ([`Kept`]): at most once in
//!   [`DAY_S`]; an ask left unanswered counts, and after [`MOST_UNANSWERED`]
//!   it is never asked again.
//! - **Never**: with a second face in view since the conversation began,
//!   on a first line that is more than a greeting (a task, a question), or
//!   past the conversation's first exchange.
//!
//! Effective only with `PAI_FACE_NO_ASK` and `PAI_REMEMBER_SPEAKER` on
//! too ([`switched`]); the three go on together. Off, nothing here runs.
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

/// The one line asked, as the walk's own.
pub(crate) const ASK: &str =
    "(Say only this, nothing before or after it: \"What should I call you?\")";

/// The ask's words.
pub(crate) const ASK_WORDS: &str = "What should I call you?";

/// At most one ask in this long.
pub const DAY_S: u64 = 86_400;

/// Asks left unanswered before it is never asked again.
pub const MOST_UNANSWERED: u8 = 3;

/// A line heard after this much quiet begins a new conversation.
pub const CONVERSATION_GAP_US: u64 = 60_000_000;

/// The lamp's answer to the greeting ended at least this long ago before it
/// asks: its own words are over, and the person has not gone on.
pub const PAUSE_US: u64 = 1_500_000;

/// Past this after the lamp's answer the moment has gone.
pub const MOMENT_US: u64 = 10_000_000;

/// A face read speaking this close to a line's end saw it said.
pub const LINE_SEEN_US: u64 = 6_000_000;

/// Whether `text` is the ask as the walk hands it to the second route: its
/// own line, so the turn reads no memory and keeps none.
pub fn is_ask(text: &str) -> bool {
    crate::onboarding::own_words(text) == Some(ASK_WORDS)
}

/// What is kept in the walk's file. An older build reads past it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// When it was last asked, in Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_at_unix_s: Option<u64>,
    /// Asks with no answer: counted as asked, given back on an answer.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unanswered: u8,
    /// A no to it, or "forget my face": never asked again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
}

fn is_zero(count: &u8) -> bool {
    *count == 0
}

impl Kept {
    /// Whether it is nothing: left out of the file.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether the bounds let it be asked at `now_s`.
    pub fn may_ask(&self, now_s: u64) -> bool {
        !self.stopped
            && self.unanswered < MOST_UNANSWERED
            && self
                .asked_at_unix_s
                .is_none_or(|at| now_s.saturating_sub(at) >= DAY_S)
    }

    /// Asked at `now_s`: unanswered until an answer gives it back.
    pub fn asked(&mut self, now_s: u64) {
        self.asked_at_unix_s = Some(now_s);
        self.unanswered = self.unanswered.saturating_add(1);
    }
}

/// The conversation as the walk hears it, for the moment to ask in.
#[derive(Clone, Debug, Default)]
pub struct Moment {
    /// The person's or the lamp's last words.
    last_us: Option<u64>,
    /// The person's lines this conversation.
    lines: u32,
    /// The first line was a greeting and nothing more.
    greeting: bool,
    /// A face was read speaking as the first line was said.
    seen_speaking: bool,
    /// A second face was in view since the conversation began.
    two_faces: bool,
    /// When the lamp's words after the first line last came.
    answered_us: Option<u64>,
    /// When it was asked in this conversation.
    asked_us: Option<u64>,
    /// The latest look with a face read speaking.
    speaking_us: Option<u64>,
}

impl Moment {
    /// A look: how many faces, and whether one read speaking.
    pub fn saw(&mut self, now_us: u64, faces: Option<usize>, speaking: bool) {
        if speaking {
            self.speaking_us = Some(now_us);
        }
        if faces.is_some_and(|faces| faces >= 2) && self.lines > 0 {
            self.two_faces = true;
        }
    }

    /// A line the person finished, at `now_us`: whether it says "forget my
    /// face", which stops the ask for good.
    pub fn heard(&mut self, text: &str, now_us: u64) -> bool {
        let words = words_of(text);
        let forget = said_forget_my_face(&words);
        if self
            .last_us
            .is_none_or(|last| now_us.saturating_sub(last) >= CONVERSATION_GAP_US)
        {
            let speaking_us = self.speaking_us;
            *self = Self {
                speaking_us,
                ..Self::default()
            };
        }
        self.lines = self.lines.saturating_add(1);
        self.last_us = Some(now_us);
        if self.lines == 1 {
            self.greeting = greeting_only(&words);
            self.seen_speaking = self
                .speaking_us
                .is_some_and(|at| now_us.saturating_sub(at) <= LINE_SEEN_US);
        }
        forget
    }

    /// The lamp's words, at `now_us`.
    pub fn lamp_said(&mut self, now_us: u64) {
        if self.lines > 0 {
            self.answered_us = Some(now_us);
        }
        self.last_us = Some(now_us);
    }

    /// Whether now is the moment: the conversation's first line only a
    /// greeting, a face seen saying it, no second face since, the lamp's
    /// answer over a moment ago, not asked yet.
    pub fn is_now(&self, now_us: u64) -> bool {
        self.lines == 1
            && self.greeting
            && self.seen_speaking
            && !self.two_faces
            && self.asked_us.is_none()
            && self.answered_us.is_some_and(|at| {
                let since = now_us.saturating_sub(at);
                (PAUSE_US..=MOMENT_US).contains(&since)
            })
    }

    /// Asked now.
    pub fn asked(&mut self, now_us: u64) {
        self.asked_us = Some(now_us);
        self.last_us = Some(now_us);
    }
}

/// The words of a line, lower case, letters, digits and apostrophes.
fn words_of(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace('’', "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether the words are a greeting and nothing more: "Hi", "Hey lamp,
/// good morning!", "Hello, how are you?". A question or a task is not.
fn greeting_only(words: &[String]) -> bool {
    const GREETING: &[&str] = &[
        "hi",
        "hey",
        "hello",
        "hiya",
        "howdy",
        "yo",
        "morning",
        "afternoon",
        "evening",
        "good",
        "there",
        "lamp",
        "how",
        "are",
        "you",
        "doing",
        "what's",
        "up",
        "again",
        "buddy",
        "friend",
    ];
    const OPENS: &[&str] = &[
        "hi", "hey", "hello", "hiya", "howdy", "yo", "good", "morning",
    ];
    words
        .first()
        .is_some_and(|first| OPENS.contains(&first.as_str()))
        && words.iter().all(|word| GREETING.contains(&word.as_str()))
}

/// Whether the words ask to forget their face.
fn said_forget_my_face(words: &[String]) -> bool {
    words
        .windows(3)
        .any(|three| three[0] == "forget" && three[1] == "my" && three[2] == "face")
}

/// How many people the eyes know, kept fresh by a thread of its own:
/// `None` until the eyes answer.
pub(crate) type Known = Arc<Mutex<Option<usize>>>;

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    #[test]
    fn the_ask_is_the_walks_own_line() {
        assert_eq!(crate::onboarding::fixed_words(ASK), Some(ASK_WORDS));
        assert!(is_ask(&crate::onboarding::own_line(ASK.to_owned())));
        assert!(!is_ask(ASK));
        assert!(!is_ask(crate::onboarding::skill::WHO_YOU_ARE_NO_ASK));
    }

    #[test]
    fn a_greeting_is_only_a_greeting() {
        for line in [
            "Hi.",
            "Hey lamp, good morning!",
            "Hello, how are you?",
            "Hi there",
        ] {
            assert!(greeting_only(&words_of(line)), "{line}");
        }
        for line in [
            "Hi, set a timer for ten minutes.",
            "What's the weather?",
            "Hey, what time is it?",
            "",
        ] {
            assert!(!greeting_only(&words_of(line)), "{line}");
        }
    }

    #[test]
    fn once_a_day_and_three_unanswered_then_never() {
        let mut kept = Kept::default();
        assert!(kept.may_ask(1_000));
        kept.asked(1_000);
        assert!(!kept.may_ask(1_000 + DAY_S - 1));
        assert!(kept.may_ask(1_000 + DAY_S));
        kept.asked(1_000 + DAY_S);
        kept.asked(1_000 + 2 * DAY_S);
        assert_eq!(kept.unanswered, MOST_UNANSWERED);
        assert!(!kept.may_ask(1_000 + 30 * DAY_S));
        let stopped = Kept {
            stopped: true,
            ..Kept::default()
        };
        assert!(!stopped.may_ask(u64::MAX));
    }

    #[test]
    fn the_moment_is_after_the_greeting_turn() {
        let mut moment = Moment::default();
        moment.saw(0, Some(1), true);
        assert!(!moment.heard("Hi lamp.", S));
        assert!(!moment.is_now(2 * S), "the lamp has not answered");
        moment.lamp_said(2 * S);
        assert!(!moment.is_now(2 * S + PAUSE_US - 1));
        assert!(moment.is_now(2 * S + PAUSE_US));
        assert!(!moment.is_now(2 * S + MOMENT_US + 1));
        moment.asked(4 * S);
        assert!(!moment.is_now(4 * S + PAUSE_US));
        assert!(!moment.heard("I don't mind, call me Sam.", 6 * S));
        // A second line is no longer the moment.
        assert!(!moment.is_now(8 * S));
    }
}
