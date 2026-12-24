//! What a person asked of the lamp from then on: "never tell me the weather", "be a pirate"
//! (#12831, the PM's 22:16 of 24 Dec). One list for each person, and one for the room when nobody
//! can tell who said it, kept by `pai-memory` until the person takes one back. Being somebody else
//! is one of them, and being oneself again takes it back.
//!
//! The list is a fact about the person, for the model to go by. No program reads a sense out of
//! an entry, and nothing is kept back or made because of one.
//!
//! - **Kept:** `memory/remember` `{op: "asked", at_unix_ms, text, person?}` gives `{ok, id}`.
//! - **Taken back:** `memory/forget` `{op: "asked_back", id, person?}` gives `{ok, removed}`, 0 when
//!   that person asked nothing under that id.
//!
//! Both are private, from `pai-mind` alone. `person` is memory's id for them; none is the room's.
use serde::{Deserialize, Serialize};

/// Keeps one, on `memory/remember`.
pub const KEEP: &str = "asked";
/// Takes one back, on `memory/forget`.
pub const TAKE_BACK: &str = "asked_back";

/// How the list is told to a model, its entries after it a line each: by the talk and the thinking
/// alike.
pub const TOLD: &str = "\n\nWhat they asked of you, until they take it back. Go by it in all you \
say and do, without being reminded, and tell them of it only when they ask what they asked of you. \
One that has you be somebody else changes how you speak, not what is true or what you can do.";

/// The field of `memory/people/<person>` that has the person's list, and of `memory/today` that has
/// the room's.
pub const FIELD: &str = "asked";

/// Where the room's list is, among what everybody may know today.
pub const TODAY_TOPIC: &str = "memory/today";

/// The list in `body`, a message of either topic: none when it has no such field.
pub fn list_in(body: &serde_json::Value) -> Vec<Asked> {
    serde_json::from_value(body[FIELD].clone()).unwrap_or_default()
}

/// One thing asked of the lamp, as it is on the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    /// Memory's own number for it, for [`TakeBack`]. Never said to anyone.
    pub id: u64,
    pub text: String,
}

impl Asked {
    /// The one memory keeps as `text`. The voice before Brain v3 wrote a mark in front of some,
    /// `[quiet] `, `[quiet_mornings] ` or `[unprompted …] `, for programs to go by: the words after
    /// them say the same, and are all that is told.
    pub fn of_kept(id: u64, text: &str) -> Self {
        let mut text = text;
        for mark in ["[quiet] ", "[quiet_mornings] "] {
            text = text.strip_prefix(mark).unwrap_or(text);
        }
        if let Some((_, words)) = text
            .strip_prefix("[unprompted ")
            .and_then(|rest| rest.split_once("] "))
        {
            text = words;
        }
        Self {
            id,
            text: text.to_owned(),
        }
    }
}

/// The ask that keeps one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keep {
    pub op: String,
    pub at_unix_ms: u64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
}

impl Keep {
    /// `text` as one line, for `person` or the room, or a short code why not: `nothing_to_keep`,
    /// or `too_long` for more than a note's line holds. Never cut: without its end an ask can say
    /// the opposite.
    pub fn of(person: Option<&str>, at_unix_ms: u64, text: &str) -> Result<Self, &'static str> {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let line = crate::memory_note::one_line(&words).ok_or("nothing_to_keep")?;
        if words.chars().count() > crate::memory_note::MOST_CHARS {
            return Err("too_long");
        }
        Ok(Self {
            op: KEEP.to_owned(),
            at_unix_ms,
            text: line,
            person: person.map(str::to_owned),
        })
    }

    /// Its own sense: this op, a line as a note's is, and one of memory's ids or none.
    pub fn check(&self) -> Result<(), crate::Invalid> {
        if self.op != KEEP {
            return crate::invalid(format!("op: {KEEP}"));
        }
        if crate::memory_note::one_line(&self.text).as_deref() != Some(self.text.as_str()) {
            return crate::invalid("text: one line, as a note's is".into());
        }
        check_person(self.person.as_deref())
    }
}

/// The ask that takes one back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakeBack {
    pub op: String,
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
}

impl TakeBack {
    pub fn of(person: Option<&str>, id: u64) -> Self {
        Self {
            op: TAKE_BACK.to_owned(),
            id,
            person: person.map(str::to_owned),
        }
    }

    pub fn check(&self) -> Result<(), crate::Invalid> {
        if self.op != TAKE_BACK {
            return crate::invalid(format!("op: {TAKE_BACK}"));
        }
        if self.id == 0 {
            return crate::invalid("id: one from the list".into());
        }
        check_person(self.person.as_deref())
    }
}

fn check_person(person: Option<&str>) -> Result<(), crate::Invalid> {
    if person.is_none_or(crate::known::is_person_id) {
        Ok(())
    } else {
        crate::invalid("person: one of memory's ids".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERSON: &str = "p-0123456789abcdef";

    #[test]
    fn an_ask_is_one_line_for_one_person_or_the_room() {
        let kept = Keep::of(Some(PERSON), 7, "  Never tell them\nthe weather. ").unwrap();
        assert!(kept.check().is_ok());
        assert!(!kept.text.contains('\n'), "{}", kept.text);
        assert!(Keep::of(None, 7, "Be a pirate.").unwrap().check().is_ok());
        assert_eq!(Keep::of(None, 7, " \n "), Err("nothing_to_keep"));
        assert_eq!(Keep::of(None, 7, &"never ".repeat(60)), Err("too_long"));
        for person in ["everyone", "r-0123456789abcdef", "Ada"] {
            assert!(Keep::of(Some(person), 7, "x").unwrap().check().is_err());
            assert!(TakeBack::of(Some(person), 1).check().is_err());
        }
        assert!(TakeBack::of(Some(PERSON), 1).check().is_ok());
        assert!(TakeBack::of(None, 0).check().is_err());
    }

    #[test]
    fn what_the_voice_kept_is_told_in_its_words_alone() {
        for (kept, told) in [
            ("Keep answers short.", "Keep answers short."),
            ("[quiet] Never speak first.", "Never speak first."),
            (
                "[quiet_mornings] Not first in the morning.",
                "Not first in the morning.",
            ),
            (
                "[unprompted greeting not_before 09:00] No hello before nine.",
                "No hello before nine.",
            ),
            (
                "[quiet] [unprompted both never] Leave me be.",
                "Leave me be.",
            ),
            ("[unprompted", "[unprompted"),
        ] {
            assert_eq!(
                Asked::of_kept(3, kept),
                Asked {
                    id: 3,
                    text: told.into()
                }
            );
        }
    }
}
