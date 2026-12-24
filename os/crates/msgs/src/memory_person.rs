//! `memory/person` (#10709's A42; the PM's ruling, #10709, 21 Dec 11:20): a
//! person's name passes between programs only as a private service. Its
//! server is `pai-memory`, which already holds who people are. Its two named
//! callers are `pai-skills.service`, for a skill's read gate (is the owner in
//! view, #5288), and `pai-thought.service`, for the stream's opening (contract
//! 0.127). Only the server subscribes, and the reply goes to the caller
//! alone; the public receipt carries no name.
//!
//! The ask is `{"who": "owner"}`, the owner's name as typed at setup. The
//! answer is `{"name": "…"}`, or `{"name": null}` with no name. Memory reads
//! the name from its own systemd credential, a copy of
//! `/etc/pai/person/name` taken at its start, as `pai-skills` read it until
//! now.
use serde::{Deserialize, Serialize};

/// The service's name on the bus.
pub const SERVICE: &str = "memory/person";
/// Its message type.
pub const TYPE: &str = "pai_msgs/MemoryPerson";
/// The one person asked for: the owner.
pub const OWNER: &str = "owner";
/// A name longer than this, in characters, is no name: setup's own limit, as
/// the voice's `person::MOST_CHARS`.
pub const MOST_CHARS: usize = 64;
/// A name file is read up to this many bytes.
pub const MOST_BYTES: usize = 256;

/// The ask for the owner's name.
pub fn ask_owner() -> serde_json::Value {
    serde_json::json!({ "who": OWNER })
}

/// Whether `body` is exactly the ask for the owner's name.
pub fn asks_owner(body: &serde_json::Value) -> bool {
    body.as_object()
        .is_some_and(|ask| ask.len() == 1 && ask.get("who") == Some(&OWNER.into()))
}

/// The answer: the person's name, or none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub name: Option<String>,
}

impl Person {
    /// The name in a name file's `bytes`, as the voice takes it: one line,
    /// trimmed, 1 to [`MOST_CHARS`] characters, with no control character,
    /// line separator or direction mark. Anything else is none.
    pub fn of_file(bytes: &[u8]) -> Self {
        let name = (bytes.len() <= MOST_BYTES)
            .then(|| std::str::from_utf8(bytes).ok())
            .flatten()
            .map(str::trim)
            .filter(|name| fits(name))
            .map(str::to_owned);
        Self { name }
    }

    /// Whether an answer is one the server may give.
    pub fn check(&self) -> Result<(), crate::Invalid> {
        match &self.name {
            Some(name) if !fits(name) => crate::invalid(format!(
                "a name is 1 to {MOST_CHARS} characters on one line"
            )),
            _ => Ok(()),
        }
    }
}

fn fits(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= MOST_CHARS
        && !name.chars().any(breaks_or_turns)
}

fn breaks_or_turns(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{2028}' | '\u{2029}' | '\u{200e}' | '\u{200f}')
        || ('\u{202a}'..='\u{202e}').contains(&c)
        || ('\u{2066}'..='\u{2069}').contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_file_is_one_short_line_and_the_ask_is_exact() {
        assert_eq!(Person::of_file(b"Mai\n").name.as_deref(), Some("Mai"));
        assert_eq!(
            Person::of_file("  Thảo  ".as_bytes()).name.as_deref(),
            Some("Thảo")
        );
        let long = "a".repeat(MOST_CHARS + 1);
        for bytes in [
            &b""[..],
            b"\n",
            b"Mai\nAn",
            b"Ma\x07i",
            "Mai\u{202e}".as_bytes(),
            &[0xff, 0xfe],
            long.as_bytes(),
            &[b'a'; MOST_BYTES + 1],
        ] {
            assert_eq!(Person::of_file(bytes), Person::default(), "{bytes:?}");
        }
        assert!(Person::default().check().is_ok());
        assert!(Person::of_file(b"Mai").check().is_ok());
        let two_lines = Person {
            name: Some("Mai\nAn".into()),
        };
        assert!(two_lines.check().is_err());
        assert!(asks_owner(&ask_owner()));
        for other in [
            serde_json::json!({}),
            serde_json::json!({"who": "guest"}),
            serde_json::json!({"who": "owner", "op": "recall"}),
            serde_json::json!(["owner"]),
        ] {
            assert!(!asks_owner(&other), "{other}");
        }
        assert_eq!(
            serde_json::to_value(Person::default()).unwrap(),
            serde_json::json!({"name": null})
        );
    }
}
