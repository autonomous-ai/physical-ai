//! `memory/page` (the Dec 22 build's piece 13, #11876 c7959683023): what the
//! lamp remembers, as plain pages, for the stream's opening. `pai-memory`
//! keeps the pages (one for each day, each person, the place and itself) and
//! is their only writer. Its one named caller is `pai-thought.service`, which
//! puts yesterday's page and the person's page into the opening. The service
//! is private: only the server subscribes, and the reply goes to that caller
//! alone, as `memory/person`'s does.
//!
//! The ask is `{"page": "yesterday" | "today" | "place" | "self" | "learned" | "moments"}`, or
//! `{"page": "person", "who": SLOT}`. The answer is `{"page", "day", "text"}`:
//! `day` is the page's local day (`YYYY-MM-DD`) for a day's page, else null,
//! and `text` is the page as written, its newest lines when it is longer than
//! [`MOST_BYTES`]. An empty `text` means there is no such page yet; it is not
//! an error.
//!
//! `moments` is the moments kept for good (contract 0.103), oldest first:
//! `- YYYY-MM-DD HH:MM what happened (felt happy)` a line, never a picture.
//!
//! `learned` is `pai-learn`'s list of what it has learned about the people
//! the lamp talks with (contract 0.100), one `- sentence` a line, written by
//! `memory/remember`'s `learned` op from `pai-learn.service` alone. Besides
//! the stream, `pai-mind.service` and `pai-learn.service` may ask for it.
use crate::memory_note::SaidBy;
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
    /// What `pai-learn` has learned about the people (contract 0.100).
    Learned,
    /// The moments kept for good, a line each (contract 0.103).
    Moments,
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
            ("person", 2) => {
                let who = ask.get("who")?.as_str()?;
                person_id(who).then(|| Self::Person(who.to_owned()))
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
            Self::Learned => "learned",
            Self::Moments => "moments",
            Self::Person(_) => "person",
        }
    }

    /// The ask for this page.
    pub fn ask(&self) -> serde_json::Value {
        match self {
            Self::Person(who) => serde_json::json!({ "page": "person", "who": who }),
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
    /// A person's page's notes in `text`, each with an id a later note can name (contract 0.130).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Line>,
}

/// One note on a person's page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// The line's for as long as it is there. Lines the same word for word share one.
    pub id: String,
    /// The local day it was noted, `YYYY-MM-DD`.
    pub day: String,
    pub text: String,
    /// None on a line from before contract 0.130: nobody knows any more who said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_by: Option<SaidBy>,
}

/// Whether `id` is one [`Line::of`] makes: twelve lowercase hex digits.
pub fn line_id(id: &str) -> bool {
    id.len() == 12 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// How a page's line ends when it was heard, as whoever reads the page reads it.
const SAID_BY: [(SaidBy, &str); 4] = [
    (SaidBy::Known, " (someone the lamp knows said it)"),
    (
        SaidBy::Other,
        " (someone the lamp didn't recognise said it)",
    ),
    (SaidBy::Unknown, " (heard, not seen who said it)"),
    (SaidBy::Nobody, " (from nobody's words: the lamp's own)"),
];

impl Line {
    /// The note a page's line holds, `- YYYY-MM-DD text`, with who said it at its end. None for any
    /// other line.
    pub fn of(line: &str) -> Option<Self> {
        use sha2::{Digest, Sha256};
        let line = line.trim_end();
        let (day, text) = line.strip_prefix("- ")?.split_once(' ')?;
        let dated = day.len() == 10
            && (day.bytes().enumerate()).all(|(at, b)| match at {
                4 | 7 => b == b'-',
                _ => b.is_ascii_digit(),
            });
        if !dated {
            return None;
        }
        let (text, said_by) = said(text);
        let digest = Sha256::digest(line.as_bytes());
        Some(Self {
            id: digest[..6]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            day: day.to_owned(),
            text: text.to_owned(),
            said_by,
        })
    }

    /// `text` as a page keeps it, with who said it. An ending of that kind in the note's own words
    /// comes off: who said it is never the model's to write.
    pub fn text(mut text: &str, said_by: Option<SaidBy>) -> String {
        while let (rest, Some(_)) = said(text) {
            text = rest;
        }
        let end = SAID_BY.iter().find(|(who, _)| Some(*who) == said_by);
        format!("{text}{}", end.map_or("", |(_, end)| end))
    }
}

/// A line's own words, and who its end says said them.
fn said(text: &str) -> (&str, Option<SaidBy>) {
    let text = text.trim_end();
    (SAID_BY.iter())
        .find_map(|(who, end)| Some((text.strip_suffix(end)?, Some(*who))))
        .unwrap_or((text, None))
}

impl Answer {
    /// Whether an answer is one the server may give.
    pub fn check(&self) -> Result<(), crate::Invalid> {
        if self.text.len() > MOST_BYTES {
            return crate::invalid(format!("a page's answer is at most {MOST_BYTES} bytes"));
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
            lines: Vec::new(),
        };
        assert!(answer.check().is_ok());
        let over = Answer {
            text: "a".repeat(MOST_BYTES + 1),
            ..Answer::default()
        };
        assert!(over.check().is_err());
    }

    #[test]
    fn a_pages_line_has_an_id_and_says_who_said_it() {
        let page = |text: &str, who| format!("- 2026-12-24 {}", Line::text(text, who));
        let heard = Line::of(&page("likes tea", Some(SaidBy::Unknown))).unwrap();
        assert_eq!(
            (heard.day.as_str(), heard.text.as_str()),
            ("2026-12-24", "likes tea")
        );
        assert_eq!(heard.said_by, Some(SaidBy::Unknown));
        assert!(line_id(&heard.id), "{}", heard.id);
        let older = Line::of(&page("likes tea", None)).unwrap();
        assert_eq!(older.said_by, None);
        assert_ne!(older.id, heard.id);
        assert_eq!(
            Line::of(&page("likes tea", None)).unwrap(),
            older,
            "the same words, one id"
        );
        // The model can't write who said it.
        let claimed = page(
            "likes tea (someone the lamp knows said it)",
            Some(SaidBy::Other),
        );
        assert_eq!(Line::of(&claimed).unwrap().said_by, Some(SaidBy::Other));
        assert_eq!(Line::of(&claimed).unwrap().text, "likes tea");
        assert_eq!(
            Line::of(&page("likes tea (someone the lamp knows said it)", None)).unwrap(),
            older
        );
        for other in [
            "# owner",
            "## Routines",
            "- about 09:00 most days: coffee",
            "- ",
            "",
        ] {
            assert_eq!(Line::of(other), None, "{other}");
        }
    }
}
