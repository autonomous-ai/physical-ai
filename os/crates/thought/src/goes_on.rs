//! The lamp's thoughts as one text that goes on: each is asked with the whole text of the one before and what is new behind it, so that the service need read only that
//! (the PM on #13331, 31 December: a state-space model takes up a text only from a point where its server saved it, and never from the middle).
//!
//! - **The words are today's.** The first text is the request as [`crate::stream::Conversation::ask`] builds it. What is put behind it is the time so far as it reads by
//!   then, where it wasn't told so yet, and the new moment. An act that came to its end, or a line that turned out to be for somebody else, is told again as it reads now.
//! - **None of its own records stands in it,** as in no request: the model writes again what it sees it wrote (855 steps with one thought, 25 December, #12964).
//! - **Its pictures are the newest thought's alone,** in a message of their own at the end: one of somebody who has gone isn't sent again.
//! - **It begins anew** once it is long, or no thought came for a while, or the opening is another. After a forget there is none, as it lives in the conversation
//!   that a forget ends (`Stream::afresh`).

use serde_json::{Value, json};

/// How long it gets, in bytes, before it begins anew: about what the model's service keeps of one lamp.
pub const MOST_BYTES: usize = 80_000;
/// How long the service is taken to keep it: behind a longer rest it would all be read anew, so the shorter text of a new one is asked.
pub const KEPT_US: u64 = 120_000_000;

/// The text a whole thought was asked with, without its pictures.
#[derive(Clone, Debug, PartialEq)]
pub struct GoesOn {
    opening: String,
    messages: Vec<Value>,
    /// The time so far, each entry as it was told last.
    told: Vec<String>,
    at_us: u64,
}

/// What a thought is asked with, in parts.
pub struct Now<'a> {
    pub opening: &'a str,
    /// The request as it would be alone, without its pictures.
    pub alone: Vec<Value>,
    /// The time so far, an entry each, the oldest first, and the last thought's notes.
    pub history: Vec<String>,
    pub notes: Option<String>,
    pub moment: &'a str,
    pub at_us: u64,
}

fn user(words: String) -> Value {
    json!({"role": "user", "content": words})
}

fn bytes(messages: &[Value]) -> usize {
    (messages.iter())
        .map(|message| message["content"].as_str().map_or(0, str::len))
        .sum()
}

impl GoesOn {
    /// The text of the next thought: `before` with what is new behind it, or one that begins anew.
    pub fn next(before: Option<&Self>, now: Now<'_>) -> Self {
        let goes_on = before
            .filter(|before| {
                before.opening == now.opening && now.at_us.saturating_sub(before.at_us) <= KEPT_US
            })
            .map(|before| {
                let mut messages = before.messages.clone();
                messages.extend(before.adds(&now));
                messages
            })
            .filter(|messages| bytes(messages) <= MOST_BYTES);
        Self {
            messages: goes_on.unwrap_or(now.alone),
            opening: now.opening.to_owned(),
            told: now.history,
            at_us: now.at_us,
        }
    }

    /// What has come since: earlier entries that read otherwise by now, the newest with the notes, the moment.
    fn adds(&self, now: &Now<'_>) -> Vec<Value> {
        let is_told = |entry: &String| self.told.contains(entry);
        let mut added = Vec::new();
        if let Some((newest, earlier)) = now.history.split_last() {
            let otherwise: Vec<&str> = (earlier.iter())
                .filter(|entry| !is_told(entry))
                .map(String::as_str)
                .collect();
            if !otherwise.is_empty() {
                let words = otherwise.join("\n");
                added.push(user(format!(
                    "Of your time so far, this is how it reads by now:\n{words}"
                )));
            }
            let newest = (!is_told(newest)).then(|| newest.clone());
            let last: Vec<String> = newest.into_iter().chain(now.notes.clone()).collect();
            if !last.is_empty() {
                added.push(user(last.join("\n")));
            }
        }
        added.push(user(now.moment.to_owned()));
        added
    }

    /// The request's messages, with the pictures of this moment behind them.
    pub fn asked(&self, images: &[&str]) -> Vec<Value> {
        let mut messages = self.messages.clone();
        if !images.is_empty() {
            let parts: Vec<Value> = (images.iter())
                .map(|url| json!({"type": "image_url", "image_url": {"url": url}}))
                .collect();
            messages.push(json!({"role": "user", "content": parts}));
        }
        messages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now<'a>(history: &[&str], moment: &'a str, at_s: u64) -> Now<'a> {
        Now {
            opening: "You are a lamp.",
            alone: vec![user(format!("alone: {history:?} {moment}"))],
            history: history.iter().map(|&entry| entry.to_owned()).collect(),
            notes: Some("Your notes: the box".into()),
            moment,
            at_us: at_s * 1_000_000,
        }
    }

    fn words(text: &GoesOn) -> Vec<&str> {
        (text.messages.iter())
            .map(|message| message["content"].as_str().unwrap())
            .collect()
    }

    /// The next text begins with the whole one before, and has each new thing once: an earlier entry only where it reads otherwise by now.
    #[test]
    fn it_goes_on_from_the_whole_text_before() {
        let first = GoesOn::next(None, now(&["13:40 a cup"], "It is 13:41.", 10));
        assert_eq!(words(&first), ["alone: [\"13:40 a cup\"] It is 13:41."]);
        let entries = ["13:40 a cup", "13:41 a look (asked)"];
        let second = GoesOn::next(Some(&first), now(&entries, "It is 13:42.", 20));
        assert!(second.messages.starts_with(&first.messages));
        assert_eq!(
            words(&second)[1..],
            ["13:41 a look (asked)\nYour notes: the box", "It is 13:42."]
        );
        let entries = ["13:40 a cup", "13:41 a look (did)", "13:42 a bang"];
        let third = GoesOn::next(Some(&second), now(&entries, "It is 13:43.", 30));
        assert!(third.messages.starts_with(&second.messages));
        assert_eq!(
            words(&third)[3..],
            [
                "Of your time so far, this is how it reads by now:\n13:41 a look (did)",
                "13:42 a bang\nYour notes: the box",
                "It is 13:43."
            ]
        );
        // Its oldest entries went onto the page of the day: they stand in the text already.
        let fourth = GoesOn::next(Some(&third), now(&entries[2..], "It is 13:44.", 40));
        assert_eq!(words(&fourth)[6..], ["Your notes: the box", "It is 13:44."]);
    }

    /// Too long, too long ago, or with another opening it is asked as it would be alone.
    #[test]
    fn it_begins_anew() {
        let first = GoesOn::next(None, now(&[], "one", 10));
        let anew = |text: &GoesOn| text.messages.len() == 1;
        assert!(!anew(&GoesOn::next(Some(&first), now(&[], "two", 130))));
        assert!(anew(&GoesOn::next(Some(&first), now(&[], "two", 131))));
        let long = "x".repeat(MOST_BYTES);
        assert!(anew(&GoesOn::next(Some(&first), now(&[], &long, 20))));
        let mut other = now(&[], "two", 20);
        other.opening = "You are another lamp.";
        assert!(anew(&GoesOn::next(Some(&first), other)));
    }

    /// Its pictures are the newest moment's alone, behind all the words, so the next text begins with every word of this one.
    #[test]
    fn no_picture_goes_on() {
        let first = GoesOn::next(None, now(&[], "one", 10));
        let asked = first.asked(&["data:a", "data:b"]);
        assert_eq!(asked.len(), 2);
        assert_eq!(asked[1]["content"].as_array().unwrap().len(), 2);
        let second = GoesOn::next(Some(&first), now(&[], "two", 20)).asked(&["data:c"]);
        assert!(second.starts_with(&asked[..1]));
        assert!(!json!(second).to_string().contains("data:a"));
        assert_eq!(first.asked(&[]).len(), 1);
    }
}
