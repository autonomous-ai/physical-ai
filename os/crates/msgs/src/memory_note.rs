//! `memory/note` (the Dec 22 build, piece I, #12464 c7976733406): a note the
//! stream chose to keep, handed to `pai-memory` by `pai-act`, the shared action
//! layer and the one writer of each part's request. `pai-memory` writes it on
//! today's page, or on the person's page when it is about them, as the stream's
//! `note` action did before `pai-act`. The service is private: only `pai-memory`
//! subscribes, and the answer goes to the caller alone.
//!
//! The ask is `{"id", "cause", "what", "about"?}`: `id` is the act's own (the
//! one `robot/outcome` names), `cause` the step's, `what` the note as the stream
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
}

impl Note {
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
        Ok(())
    }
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
        }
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
