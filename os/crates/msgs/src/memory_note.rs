//! `memory/note` (the Dec 22 build, piece I, #12464 c7976733406): a note the
//! stream chose to keep, handed to `pai-memory` by `pai-act`, the shared action
//! layer and the one writer of each part's request. `pai-memory` writes it on
//! today's page, or on the person's page when it is about them. The service is private: only `pai-memory`
//! subscribes, and the answer goes to the caller alone.
//!
//! The ask is `{"id", "cause", "what", "about"?, "seen_with"?}`: `id` is the act's own (the
//! one end on `act/progress` names), `cause` the step's, `what` the note as the stream
//! wrote it, and `about` memory's id for the person it is about (`owner` for the
//! owner), or none for a note of the day. The answer is `{"taken", "why"?}`:
//! `taken` once the line is on its page, else `why` in a short code (`full`, a
//! page at its size; `none`, no pages kept; `failed`).
use serde::{Deserialize, Serialize};

/// The service's name on the bus.
pub const SERVICE: &str = "memory/note";
/// Its message type.
pub const TYPE: &str = "pai_msgs/MemoryNote";
/// A note is at most this many characters, as a page's line is cut to.
pub const MOST_CHARS: usize = 280;
/// An id or a cause is at most this many bytes.
pub const MOST_ID: usize = 96;

/// The ask.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub id: String,
    pub cause: String,
    pub what: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// Who was alone before the lamp as it saw this, by memory's id: the world's word, never the model's. It goes on
    /// their page too, with its day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_with: Option<String>,
}

impl Note {
    /// The arg of a `note` action that says [`Self::seen_with`].
    pub const SEEN_WITH: &str = "seen_with";

    /// The note a `note` action asks to be kept (`act/request`), under the act's `id` and its step's
    /// `cause`: its `what`, with `args.text` after a colon if it has one, as one line. It is about
    /// `args.about` when that is a person id as memory keeps them, else it is of the day. None when it
    /// has no words.
    pub fn of(id: &str, cause: &str, action: &crate::StepAction) -> Option<Self> {
        let arg = |name: &str| action.args.get(name).and_then(serde_json::Value::as_str);
        let what = action.what.trim();
        let more = arg("text").unwrap_or("").trim();
        let text = match (what.is_empty(), more.is_empty()) {
            (false, false) => format!("{what}: {more}"),
            (false, true) => what.to_owned(),
            (true, _) => more.to_owned(),
        };
        Some(Self {
            id: id.to_owned(),
            cause: cause.to_owned(),
            what: one_line(&text)?,
            about: arg("about")
                .filter(|who| crate::memory_page::person_id(who))
                .map(str::to_owned),
            seen_with: arg(Self::SEEN_WITH)
                .filter(|who| crate::known::is_person_id(who))
                .map(str::to_owned),
        })
    }

    /// Its own sense: an id and a cause of plain characters, a note of one line
    /// of 1 to [`MOST_CHARS`] characters, and `about` one of memory's person ids.
    pub fn check(&self) -> Result<(), crate::Invalid> {
        for (field, value) in [("id", &self.id), ("cause", &self.cause)] {
            let fits = (1..=MOST_ID).contains(&value.len())
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b));
            if !fits {
                return crate::invalid(format!("{field}: 1 to {MOST_ID} plain characters"));
            }
        }
        let chars = self.what.trim().chars().count();
        if chars == 0 || chars > MOST_CHARS {
            return crate::invalid(format!("what: 1 to {MOST_CHARS} characters"));
        }
        if self.what.chars().any(char::is_control) {
            return crate::invalid("what: one line, no control characters".into());
        }
        if let Some(who) = &self.about
            && !crate::memory_page::person_id(who)
        {
            return crate::invalid("about: one of memory's person ids".into());
        }
        if let Some(who) = &self.seen_with
            && !crate::known::is_person_id(who)
        {
            return crate::invalid("seen_with: memory's id of a known person".into());
        }
        Ok(())
    }
}

/// `text` as a page's one line: breaks, controls and direction marks out, cut to [`MOST_CHARS`].
/// None when nothing is left.
pub fn one_line(text: &str) -> Option<String> {
    let mut out = String::new();
    for word in text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
    {
        let word: String = word.chars().filter(|c| !turns(*c)).collect();
        if word.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&word);
    }
    if out.chars().count() > MOST_CHARS {
        out = out.chars().take(MOST_CHARS).collect();
        out = out.trim_end().to_owned();
    }
    (!out.is_empty()).then_some(out)
}

/// A mark that turns the direction of text, or a line or paragraph break of its own.
pub fn turns(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}')
        || ('\u{202a}'..='\u{202e}').contains(&c)
        || ('\u{2066}'..='\u{2069}').contains(&c)
}

/// The answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub taken: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note() -> Note {
        Note {
            id: "s-12-3".into(),
            cause: "s-12".into(),
            what: "the window is open".into(),
            about: None,
            seen_with: None,
        }
    }

    #[test]
    fn a_note_action_is_one_short_line_about_someone_or_of_the_day() {
        let of = |action: serde_json::Value| {
            let action = serde_json::from_value(action).unwrap();
            let note = Note::of("s-1-0", "s-1", &action)?;
            assert_eq!(note.check(), Ok(()));
            Some((note.about, note.what))
        };
        let owner = Some("owner".to_owned());
        for (action, about, what) in [
            (
                serde_json::json!({"kind": "note", "what": "the window was open"}),
                None,
                "the window was open",
            ),
            (
                serde_json::json!({"kind": "note", "what": "tea", "args": {"text": "she drinks it without sugar"}}),
                None,
                "tea: she drinks it without sugar",
            ),
            (
                serde_json::json!({"kind": "note", "what": "", "args": {"text": "two\nlines"}}),
                None,
                "two lines",
            ),
            (
                serde_json::json!({"kind": "note", "what": "likes tea", "args": {"about": "owner"}}),
                owner,
                "likes tea",
            ),
            (
                serde_json::json!({"kind": "note", "what": "a bad name", "args": {"about": "../place"}}),
                None,
                "a bad name",
            ),
        ] {
            assert_eq!(of(action), Some((about, what.to_owned())), "{what}");
        }
        assert_eq!(of(serde_json::json!({"kind": "note", "what": "  "})), None);
        let long = of(serde_json::json!({"kind": "note", "what": "x".repeat(MOST_CHARS + 50)}));
        assert_eq!(long.unwrap().1.chars().count(), MOST_CHARS);
    }

    #[test]
    fn a_note_is_one_line_with_a_plain_id_and_cause() {
        assert_eq!(note().check(), Ok(()));
        let owner = Note {
            about: Some("owner".into()),
            ..note()
        };
        assert_eq!(owner.check(), Ok(()));
        for bad in [
            Note {
                id: String::new(),
                ..note()
            },
            Note {
                cause: "s 12".into(),
                ..note()
            },
            Note {
                what: "  ".into(),
                ..note()
            },
            Note {
                what: "x".repeat(MOST_CHARS + 1),
                ..note()
            },
            Note {
                what: "two\nlines".into(),
                ..note()
            },
            Note {
                about: Some("The Owner".into()),
                ..note()
            },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
        let read: Note = serde_json::from_value(
            serde_json::json!({"id": "s-1-0", "cause": "s-1", "what": "tea"}),
        )
        .unwrap();
        assert_eq!(read.about, None);
        assert!(
            serde_json::from_value::<Note>(
                serde_json::json!({"id": "s-1-0", "cause": "s-1", "what": "tea", "more": 1})
            )
            .is_err()
        );
    }
}
