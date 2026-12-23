//! `memory/moment` (the PM's 23:49 on #12464, point 5; contract 0.103): a moment with strong
//! feeling, a birthday or big news, kept for good with its picture and the picture's full
//! description. The stream's model chooses it, and `pai-thought` hands it to `pai-memory` as it
//! happens, while it still has the picture. A private call (`docs/bus.md`, "Private calls"):
//! `pai-thought` alone may ask ([`CALLERS`]), and the picture goes as the ask's attachment, a
//! sealed memory file to memory alone, never on a topic.
//!
//! The ask is [`Moment`], with its JPEG attached, at most [`MOST_BYTES`]. The answer is
//! [`Answer`]: `taken` once the moment and its picture are kept, else `why` in a short code. An
//! `id` asked again is the same moment, kept once.
use crate::FeltKind;
use pai_bus::Writer;
use serde::{Deserialize, Serialize};

/// The service's name on the bus.
pub const SERVICE: &str = "memory/moment";
/// Its message type.
pub const TYPE: &str = "pai_msgs/MemoryMoment";
/// `pai-thought`, run as root: the only caller.
pub const CALLERS: &[Writer] = &[Writer::new("pai-thought.service", "root")];
/// `pai-memory`: the only server whose answers the stream takes.
pub const SERVER: &[Writer] = &[Writer::new("pai-memory.service", "pai-memory")];
/// The most bytes the attached JPEG has.
pub const MOST_BYTES: usize = 512 * 1024;
/// The most bytes of `what`, as a step's action has.
pub const MOST_WHAT: usize = 480;
/// The most bytes of `text`.
pub const MOST_TEXT: usize = 4096;
/// The most bytes of `id`.
pub const MOST_ID: usize = 96;

/// The ask. Its words are about people: they are never logged.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Moment {
    /// The step's id.
    pub id: String,
    /// When the picture was taken, in Unix milliseconds.
    pub at_unix_ms: u64,
    /// What the lamp felt, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub felt: Option<FeltKind>,
    /// What happened, in the stream's own words: one line.
    pub what: String,
    /// The picture's full description; empty when none could be written.
    #[serde(default)]
    pub text: String,
}

/// Its sizes only.
impl std::fmt::Debug for Moment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Moment({} at {}, {} + {} bytes)",
            self.id,
            self.at_unix_ms,
            self.what.len(),
            self.text.len()
        )
    }
}

impl Moment {
    pub fn check(&self) -> Result<(), crate::Invalid> {
        let plain = (1..=MOST_ID).contains(&self.id.len())
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b));
        if !plain {
            return crate::invalid(format!("id: 1 to {MOST_ID} plain characters"));
        }
        if self.what.trim().is_empty()
            || self.what.len() > MOST_WHAT
            || self.what.chars().any(char::is_control)
        {
            return crate::invalid(format!("what: one line of 1 to {MOST_WHAT} bytes"));
        }
        if self.text.len() > MOST_TEXT {
            return crate::invalid(format!("text: at most {MOST_TEXT} bytes"));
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

    #[test]
    fn a_moment_is_one_line_with_a_plain_id_and_its_words_never_print() {
        let moment = Moment {
            id: "s-12-3".into(),
            at_unix_ms: 1,
            felt: Some(FeltKind::Glad),
            what: "Mai's birthday, a cake with candles".into(),
            text: String::new(),
        };
        assert_eq!(moment.check(), Ok(()));
        assert!(!format!("{moment:?}").contains("Mai"));
        for (id, what, text) in [
            ("", "x", String::new()),
            ("s 1", "x", String::new()),
            ("s-1", " ", String::new()),
            ("s-1", "two\nlines", String::new()),
            ("s-1", "x", "x".repeat(MOST_TEXT + 1)),
        ] {
            let bad = Moment {
                id: id.into(),
                what: what.into(),
                text,
                ..moment.clone()
            };
            assert!(bad.check().is_err(), "{bad:?}");
        }
        let long = Moment {
            what: "x".repeat(MOST_WHAT + 1),
            ..moment
        };
        assert!(long.check().is_err());
    }
}
