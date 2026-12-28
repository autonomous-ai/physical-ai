//! What somebody tells the lamp about something it does by itself: to leave it for today, to stop it for good, to do it again, or none of
//! these. A skill had it say "How about a sip of water?", they said "Not today, thanks.", it said "Okay.", and an hour later it asked
//! again. A look back at such an answer ([`crate::undone`]) asks what there is to do, and to an offer nothing was. So where that did
//! nothing, this is asked by itself, of the words alone, and its word turns the skill.

use crate::model::Ask;
use serde_json::json;
use std::time::Duration;

const QUESTION: &str = include_str!("a_no.md");
/// The words it may answer with.
pub(crate) const WORDS: [&str; 4] = ["today", "ever", "again", "nothing"];

/// What came before their words.
pub(crate) enum Before {
    /// The skill's own words, and how long ago they were said.
    Said(String, Duration),
    /// They had told it to leave that skill, so long ago, and it did.
    Left(Duration),
}

/// The question, of `they`, their words, about what a skill `does`.
pub(crate) fn question(does: &str, before: &Before, they: &str) -> Ask {
    let quoted = |words: &str| {
        let words = words.trim().replace('"', "'").replace(['\n', '\r'], " ");
        format!("\"{words}\"")
    };
    let ago = |since: &Duration| crate::now::for_how_long(since.as_micros() as u64);
    let before = match before {
        Before::Said(words, since) => format!("{} ago it said: {}", ago(since), quoted(words)),
        Before::Left(since) => format!(
            "{} ago they told it to leave that, and it does.",
            ago(since)
        ),
    };
    // Each place is filled once, the last first: words that look like one stay words.
    let (rest, end) = QUESTION.split_once("{they}").unwrap_or((QUESTION, ""));
    let rest = rest
        .replacen("{before}", &before.replace("{does}", "{ does }"), 1)
        .replacen("{does}", does.trim(), 1);
    Ask {
        messages: vec![json!({"role": "user", "content": rest + &quoted(they) + end.trim_end()})],
        ..Ask::default()
    }
}

/// Whether an ask is that question.
pub(crate) fn is_asked(ask: &Ask) -> bool {
    let end = QUESTION.rsplit("{they}").next().unwrap_or_default();
    let last = (ask.messages.last()).and_then(|last| last["content"].as_str());
    last.is_some_and(|last| last.ends_with(end.trim_end()))
}

/// What `word` turns the skill to; none where it was none of these.
pub(crate) fn to(word: &str) -> Option<&'static str> {
    match word {
        "today" => Some("off_until_tomorrow"),
        "ever" => Some("off"),
        "again" => Some("on"),
        _ => None,
    }
}
