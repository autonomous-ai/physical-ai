//! A moment with strong feeling, a birthday or big news, kept for good with its picture and the
//! picture's full description (the PM's 23:49 on #12464, point 5; contract 0.103). The stream's
//! model chooses it, and `pai-thought` hands it to `pai-memory` as it happens, while it still has
//! the picture: a private `memory/remember` ask whose body is [`Moment`] and whose attachment is
//! the JPEG, at most [`MOST_BYTES`] (`docs/bus.md`, "Attachments"). The picture goes to memory
//! alone, never on a topic. Memory answers once both are kept, or refuses with a short code.
use crate::FeltKind;
use pai_bus::Writer;
use serde::{Deserialize, Serialize};

/// The service's name on the bus.
pub const SERVICE: &str = "memory/remember";
/// Its message type.
pub const TYPE: &str = "pai_msgs/Remember";
/// The body's `op`.
pub const OP: &str = "moment";
/// `pai-memory`: the only server whose answers the stream takes.
pub const SERVER: &[Writer] = &[Writer::new("pai-memory.service", "pai-memory")];
/// The most bytes the attached JPEG has.
pub const MOST_BYTES: usize = 512 * 1024;
/// The most bytes of `text`: what happened, and a full description.
pub const MOST_TEXT: usize = 4800;

/// The ask. Its words are about people: they are never logged.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Moment {
    /// [`OP`].
    pub op: String,
    /// When the picture was taken, in Unix milliseconds.
    pub at_unix_ms: u64,
    /// What the lamp felt, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feeling: Option<FeltKind>,
    /// What happened, in the stream's own words, on the first line; then the picture's full
    /// description, when one could be written.
    pub text: String,
}

/// Its size only.
impl std::fmt::Debug for Moment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Moment({} bytes at {})",
            self.text.len(),
            self.at_unix_ms
        )
    }
}

impl Moment {
    pub fn check(&self) -> Result<(), crate::Invalid> {
        if self.op != OP {
            return crate::invalid(format!("op: {OP}"));
        }
        if self.text.trim().is_empty() || self.text.len() > MOST_TEXT {
            return crate::invalid(format!("text: 1 to {MOST_TEXT} bytes"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_has_its_op_and_words_that_never_print() {
        let moment = Moment {
            op: OP.into(),
            at_unix_ms: 1,
            feeling: Some(FeltKind::Happy),
            text: "Mai's birthday\nA cake with candles.".into(),
        };
        assert_eq!(moment.check(), Ok(()));
        assert!(!format!("{moment:?}").contains("Mai"));
        assert_eq!(
            serde_json::to_value(&moment).unwrap(),
            serde_json::json!({"op": "moment", "at_unix_ms": 1, "feeling": "happy",
                "text": "Mai's birthday\nA cake with candles."})
        );
        for (op, text) in [
            ("remember", "x".to_owned()),
            (OP, " ".to_owned()),
            (OP, "x".repeat(MOST_TEXT + 1)),
        ] {
            let bad = Moment {
                op: op.into(),
                text,
                ..moment.clone()
            };
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }
}
