//! `memory/page` (the Dec 22 build's piece 13, #11876 c7959683023): what the
//! lamp remembers, as plain pages, for the stream's opening. `pai-memory`
//! keeps the pages (one for each day, each person, the place and itself) and
//! is their only writer. Its one named caller is `pai-thought.service`, which
//! puts yesterday's page and the person's page into the opening. The service
//! is private: only the server subscribes, and the reply goes to that caller
//! alone, as `memory/person`'s does.
//!
//! The ask is `{"page": "yesterday" | "today" | "place" | "self" | "learned" | "moments" | "asked" |
//! "asked_by_all"}`, or
//! `{"page": "person" | "learned", "who": SLOT}`. The answer is `{"page", "day", "text"}`:
//! `day` is the page's local day (`YYYY-MM-DD`) for a day's page, else null,
//! and `text` is the page as written, its newest lines when it is longer than
//! [`MOST_BYTES`]. An empty `text` means there is no such page yet; it is not
//! an error.
//!
//! `moments` is the moments kept for good (contract 0.103), oldest first:
//! `- YYYY-MM-DD HH:MM what happened (felt happy)` a line, never a picture.
//!
//! `asked` is what the person the lamp lives with, and somebody nobody could name, asked of it from
//! then on (contract 0.263, [`crate::memory_asked`]), one `- what they asked` a line, until it is taken
//! back. Answered from the store. Each of them stands in `each` as well ([`One`]), with when it was said
//! and, for one asked for a time, when it ends: it leaves the page then, which is asked for again.
//!
//! `asked_by_all` is the same of everybody, each line with whose it is, by name where the lamp has one:
//! for a moment with nobody there, when what one of them asked must hold too. `pai-thought.service`
//! alone may ask for it, and gives it whole only to a question whose answer is a skill's name, so nothing
//! on it is said aloud. In `each` a line has memory's id for whose it is: somebody's own go into a step's
//! moment while they are the one there, as the talk has them.
//!
//! `learned` is `pai-learn`'s list of what it has learned about the people
//! the lamp talks with (contract 0.100), one `- sentence` a line: with `who`, one person's, and
//! without, the room's, from what was said by nobody known. Written by
//! `memory/remember`'s `learned` op from `pai-learn.service` alone. Besides
//! the stream, `pai-mind.service` and `pai-learn.service` may ask for it.
use serde::{Deserialize, Serialize};

/// The service's name on the bus.
pub const SERVICE: &str = "memory/page";
/// Its message type.
pub const TYPE: &str = "pai_msgs/MemoryPage";
/// An answer's text is cut to its newest lines within this many bytes.
pub const MOST_BYTES: usize = 8 * 1024;
/// A person's slot is at most this long: memory's own person ids.
pub const MOST_WHO: usize = 32;

/// Which page is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    /// The newest day's page before today's.
    Yesterday,
    /// Today's page.
    Today,
    /// The place's page.
    Place,
    /// The lamp's own page.
    Myself,
    /// What `pai-learn` has learned from the room's talk (contract 0.100).
    Learned,
    /// What it has learned about one person, by memory's id for them.
    LearnedOf(String),
    /// The moments kept for good, a line each (contract 0.103).
    Moments,
    /// What was asked of the lamp from then on (contract 0.263).
    Asked,
    /// What everybody asked of it, for a moment with nobody there (contract 0.263).
    AskedByAll,
    /// One person's page, by memory's id for them (`owner` for the owner).
    Person(String),
}

impl Page {
    /// The page `body` asks for, if it is exactly one of the asks.
    pub fn asked(body: &serde_json::Value) -> Option<Self> {
        let ask = body.as_object()?;
        let page = ask.get("page")?.as_str()?;
        match (page, ask.len()) {
            ("yesterday", 1) => Some(Self::Yesterday),
            ("today", 1) => Some(Self::Today),
            ("place", 1) => Some(Self::Place),
            ("self", 1) => Some(Self::Myself),
            ("learned", 1) => Some(Self::Learned),
            ("moments", 1) => Some(Self::Moments),
            ("asked", 1) => Some(Self::Asked),
            ("asked_by_all", 1) => Some(Self::AskedByAll),
            ("person" | "learned", 2) => {
                let who = ask.get("who")?.as_str()?;
                let of = if page == "person" {
                    Self::Person
                } else {
                    Self::LearnedOf
                };
                person_id(who).then(|| of(who.to_owned()))
            }
            _ => None,
        }
    }

    /// The ask's own word for this page.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Yesterday => "yesterday",
            Self::Today => "today",
            Self::Place => "place",
            Self::Myself => "self",
            Self::Learned | Self::LearnedOf(_) => "learned",
            Self::Moments => "moments",
            Self::Asked => "asked",
            Self::AskedByAll => "asked_by_all",
            Self::Person(_) => "person",
        }
    }

    /// The ask for this page.
    pub fn ask(&self) -> serde_json::Value {
        match self {
            Self::Person(who) | Self::LearnedOf(who) => {
                serde_json::json!({ "page": self.name(), "who": who })
            }
            page => serde_json::json!({ "page": page.name() }),
        }
    }
}

/// Whether `who` is a person id as memory keeps them: 1 to [`MOST_WHO`]
/// lowercase ASCII letters, digits, `_` or `-`. Nothing else names a file.
pub fn person_id(who: &str) -> bool {
    (1..=MOST_WHO).contains(&who.len())
        && who
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// The answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// The ask's word for the page.
    pub page: String,
    /// A day's page's local day, `YYYY-MM-DD`; null for any other page, and
    /// for a day with no page.
    pub day: Option<String>,
    /// The page, or its newest lines; empty when there is none.
    pub text: String,
    /// Of [`Page::Asked`] and [`Page::AskedByAll`], the lines on it, each with its times.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub each: Vec<One>,
}

/// One thing asked of the lamp, as a line of the page has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct One {
    /// Whose it is, in the page's words: "the person you live with".
    pub by: String,
    /// Memory's id for them: for a moment when they are the one there. None for somebody it couldn't tell,
    /// and on [`Page::AskedByAll`] for the person the lamp lives with, whose own are on [`Page::Asked`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    pub text: String,
    /// When they asked it.
    pub at_unix_ms: u64,
    /// When it ends; none for one that holds until it is taken back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_unix_ms: Option<u64>,
    /// Whether it stays between the lamp and them: `text` is for a moment with them alone, and the page's line
    /// has it without its words.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// What has to happen first, for one that is to be done once, then ([`crate::memory_asked::Keep::when`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// Memory's number for such a one, which the talk that does it names; none for any other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
}

impl One {
    /// Its line on the page, with the line's end.
    pub fn line(&self) -> String {
        format!("- {}: {}\n", self.by, self.for_others())
    }

    /// Its words as anybody may be told them.
    pub fn for_others(&self) -> &str {
        if self.secret {
            crate::memory_asked::TO_ITSELF
        } else {
            &self.text
        }
    }
}

impl Answer {
    /// Whether an answer is one the server may give.
    pub fn check(&self) -> Result<(), crate::Invalid> {
        if self.text.len() > MOST_BYTES {
            return crate::invalid(format!("a page's answer is at most {MOST_BYTES} bytes"));
        }
        // Each of them is a line of the page, so together they are no longer than it is.
        if self.each.iter().any(|one| !self.text.contains(&one.line())) {
            return crate::invalid("each thing asked is a line of its page".to_owned());
        }
        Ok(())
    }
}

/// The newest whole lines of `text` that fit in [`MOST_BYTES`]. A single line
/// longer than that is cut at a character boundary from its end.
pub fn newest(text: &str) -> String {
    newest_within(text, MOST_BYTES)
}

/// As [`newest`], within `most` bytes.
pub fn newest_within(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_owned();
    }
    let mut start = text.len() - most;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let tail = &text[start..];
    // Drop a line cut at its front, unless it is the only one.
    match tail.find('\n') {
        Some(at) if at + 1 < tail.len() => tail[at + 1..].to_owned(),
        _ => tail.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_ask_is_exact_and_a_person_is_named_by_a_plain_id() {
        assert_eq!(
            Page::asked(&json!({"page": "yesterday"})),
            Some(Page::Yesterday)
        );
        assert_eq!(Page::asked(&json!({"page": "today"})), Some(Page::Today));
        assert_eq!(Page::asked(&json!({"page": "place"})), Some(Page::Place));
        assert_eq!(
            Page::asked(&json!({"page": "learned"})),
            Some(Page::Learned)
        );
        let theirs = json!({"page": "learned", "who": "p-0123456789abcdef"});
        let page = Page::LearnedOf("p-0123456789abcdef".into());
        assert_eq!((page.ask(), Page::asked(&theirs)), (theirs, Some(page)));
        assert_eq!(
            Page::asked(&json!({"page": "learned", "who": "../a"})),
            None
        );
        assert_eq!(Page::asked(&json!({"page": "self"})), Some(Page::Myself));
        assert_eq!(
            Page::asked(&json!({"page": "person", "who": "owner"})),
            Some(Page::Person("owner".into()))
        );
        for page in [
            Page::Yesterday,
            Page::Today,
            Page::Place,
            Page::Myself,
            Page::Person("p-1a2b".into()),
        ] {
            assert_eq!(Page::asked(&page.ask()), Some(page));
        }
        for other in [
            json!({}),
            json!({"page": "tomorrow"}),
            json!({"page": "yesterday", "who": "owner"}),
            json!({"page": "person"}),
            json!({"page": "person", "who": "../owner"}),
            json!({"page": "person", "who": "Owner"}),
            json!({"page": "person", "who": ""}),
            json!({"page": "person", "who": "a".repeat(MOST_WHO + 1)}),
            json!(["yesterday"]),
        ] {
            assert_eq!(Page::asked(&other), None, "{other}");
        }
    }

    #[test]
    fn a_long_page_answers_its_newest_whole_lines() {
        let short = "# 2026-12-21\n\n- 09:00 one\n";
        assert_eq!(newest(short), short);
        let mut long = String::from("# 2026-12-21\n\n");
        for i in 0..2_000 {
            long.push_str(&format!("- 09:00 note {i}\n"));
        }
        let cut = newest(&long);
        assert!(cut.len() <= MOST_BYTES);
        assert!(cut.starts_with("- 09:00 note "), "{}", &cut[..40]);
        assert!(cut.ends_with("- 09:00 note 1999\n"));
        let one = "é".repeat(MOST_BYTES);
        let cut = newest(&one);
        assert!(cut.len() <= MOST_BYTES && cut.chars().all(|c| c == 'é'));
        let answer = Answer {
            page: "today".into(),
            day: Some("2026-12-22".into()),
            text: cut,
            each: Vec::new(),
        };
        assert!(answer.check().is_ok());
        let over = Answer {
            text: "a".repeat(MOST_BYTES + 1),
            ..Answer::default()
        };
        assert!(over.check().is_err());
        let one = One {
            by: "somebody here".into(),
            person: None,
            text: "Hum.".into(),
            at_unix_ms: 1,
            until_unix_ms: Some(2),
            secret: false,
            when: None,
            id: None,
        };
        let mut asked = Answer {
            text: one.line(),
            each: vec![one],
            ..Answer::default()
        };
        assert!(asked.check().is_ok());
        asked.each[0].secret = true;
        assert!(asked.check().is_err(), "its words are on no page");
        asked.text = asked.each[0].line();
        assert!(asked.check().is_ok() && !asked.text.contains("Hum."));
        asked.text.clear();
        assert!(asked.check().is_err());
    }
}
