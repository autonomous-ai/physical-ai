//! Whether a skill fits, asked behind the newest thought (the PM on #13331, 31 December). The service finds again what a text has in common with one it has just read, from the first
//! letter on; the question has the same day so far as the thought, but its list of skills stood in front of that and is another each time, so the whole day was read anew.
//!
//! - **The thought's words whole, just as they were sent,** and without its pictures, which stood behind them. None of its answer.
//! - **Behind it the question in today's words,** all but the day so far, of which only what has come since, or reads otherwise by now, is told again.
//! - **Asked as ever** where there is no whole thought of the last two minutes, or others are in view than then, or nobody: what one of them asked for
//!   privately stands in a thought while that one alone is there, and somebody who isn't seen may hear what comes of it. A forget, a shut camera, a line let go of and what somebody in distress has said leave none to stand behind.

use crate::day_rows::all_of;
use pai_world_text::text::{OWN_LIST, Source};
use serde_json::{Value, json};

/// How long the service is taken to keep a thought's text: behind an older one the longer text would be read anew whole.
pub const KEPT_US: u64 = 120_000_000;

/// Who is in view: those whom it knows, and how many in all.
pub type There = (Vec<String>, u8);

/// The words a whole thought was asked with.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    messages: Vec<Value>,
    /// Where each piece of them came from (contract 0.603).
    from: Vec<Source>,
    /// The time so far, each entry as it was told.
    told: Vec<String>,
    there: There,
    at_us: u64,
}

impl Asked {
    /// A thought asked at `at_us` with `messages`, whose pieces came from `from`, that was told the entries `told`.
    pub fn new(
        (messages, from): (&[Value], &[Source]),
        told: Vec<String>,
        there: There,
        at_us: u64,
    ) -> Self {
        let words = |message: &Value| match message["content"].as_array() {
            Some(parts) => json!({"role": message["role"], "content": parts[0]["text"]}),
            None => message.clone(),
        };
        Self {
            messages: messages.iter().map(words).collect(),
            from: from.to_vec(),
            told,
            there,
            at_us,
        }
    }

    /// The question `what`, whose pieces came from `its`, behind this thought, and where each piece of it all came from; with what has come of `entries` since; none where it is asked by itself.
    pub fn then(
        &self,
        entries: &[String],
        (what, its): (&str, Vec<Source>),
        there: &There,
        now_us: u64,
    ) -> Option<(Vec<Value>, Vec<Source>)> {
        if *there != self.there || now_us.saturating_sub(self.at_us) > KEPT_US {
            return None;
        }
        // Each entry told stands for one: a second with the very same words is new.
        let mut told: Vec<&String> = self.told.iter().collect();
        let since: Vec<&str> = (entries.iter())
            .filter(|entry| match told.iter().position(|told| told == entry) {
                Some(n) => {
                    told.remove(n);
                    false
                }
                None => true,
            })
            .map(String::as_str)
            .collect();
        let (mut messages, mut from) = (self.messages.clone(), self.from.clone());
        let mut add = |words: String| messages.push(json!({"role": "user", "content": words}));
        if !since.is_empty() {
            let since = format!(
                "Of your day so far, what has come since or reads otherwise by now, oldest first:\n{}",
                since.join("\n")
            );
            from.push(all_of(OWN_LIST, &since));
            add(since);
        }
        add(what.to_owned());
        from.extend(its);
        Some((messages, from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_world_text::text::{OURS, WORLD};

    const S: u64 = 1_000_000;

    fn there(who: &[&str], all: u8) -> There {
        (who.iter().map(|&who| who.to_owned()).collect(), all)
    }

    fn entries(of: &[&str]) -> Vec<String> {
        of.iter().map(|&entry| entry.to_owned()).collect()
    }

    fn thought() -> Asked {
        let messages = [
            json!({"role": "system", "content": "You are a lamp."}),
            json!({"role": "user", "content": [{"type": "text", "text": "It is 13:41."},
                {"type": "image_url", "image_url": {"url": "data:a"}}]}),
        ];
        let told = entries(&["13:39 a cup", "13:40 a look (asked)"]);
        let from = [(OURS, 15), (WORLD, 12)].map(|(from, letters)| Source { from, letters });
        Asked::new((&messages, &from), told, there(&["sam"], 1), 10 * S)
    }

    /// The question's own words, and that they are the lamp's.
    fn what() -> (&'static str, Vec<Source>) {
        ("Does one fit?", vec![all_of(OURS, "Does one fit?")])
    }

    /// The thought's words without its picture, then what has come since or reads otherwise, then the question.
    #[test]
    fn the_question_stands_behind_the_thought() {
        let day = entries(&["13:39 a cup", "13:40 a look (did)", "13:41 a bang"]);
        let (asked, from) = thought()
            .then(&day, what(), &there(&["sam"], 1), 20 * S)
            .unwrap();
        let words: Vec<_> = asked.iter().map(|m| m["content"].as_str()).collect();
        assert_eq!(
            words,
            [
                Some("You are a lamp."),
                Some("It is 13:41."),
                Some(
                    "Of your day so far, what has come since or reads otherwise by now, oldest first:\n13:40 a look (did)\n13:41 a bang"
                ),
                Some("Does one fit?"),
            ]
        );
        let from: Vec<_> = from.iter().map(|one| (one.from, one.letters)).collect();
        assert_eq!(
            from,
            [(OURS, 15), (WORLD, 12), (OWN_LIST, 112), (OURS, 13)],
            "each letter of it all has its source"
        );
        let letters: usize = words.iter().flatten().map(|w| w.chars().count()).sum();
        assert_eq!(from.iter().map(|(_, n)| n).sum::<usize>(), letters);
        let same = entries(&["13:39 a cup"]);
        let sam = there(&["sam"], 1);
        let asked = thought().then(&same, what(), &sam, 20 * S);
        assert_eq!(asked.unwrap().0.len(), 3, "nothing has come since");
        let twice = entries(&["13:39 a cup", "13:39 a cup"]);
        let asked = thought().then(&twice, what(), &sam, 20 * S);
        assert_eq!(asked.unwrap().0.len(), 4, "the same once more is new");
    }

    /// Behind an older thought, or with somebody else there than then, it is asked by itself.
    #[test]
    fn it_stands_behind_no_thought_that_is_old_or_of_others() {
        let asked = |who: &There, at_s: u64| thought().then(&[], what(), who, at_s * S).is_some();
        assert!(asked(&there(&["sam"], 1), 130) && !asked(&there(&["sam"], 1), 131));
        for (others, why) in [
            (there(&[], 0), "they went, and somebody unseen may hear it"),
            (there(&["sam"], 2), "somebody joined"),
            (there(&["kim"], 1), "somebody else"),
            (there(&[], 1), "somebody it doesn't know"),
        ] {
            assert!(!asked(&others, 20), "{why}");
        }
    }
}
