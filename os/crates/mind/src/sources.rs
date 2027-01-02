//! Where each piece of what the talk's model is asked came from, for the day's record (`from`, contract 0.603): beside the
//! question it says what stands in it from `world/state` and what from anywhere else. It decides nothing.
use crate::model::Ask;
use pai_world_text::text::{OURS, Source, WORLD};
use serde_json::Value;

/// What it keeps itself of the talk: lines, its own words, and what came of its acts, whichever way they came.
const OWN_LIST: &str = "pai-mind, its own list";
/// A question whose parts nobody has counted.
const NOT_SAID: &str = "not said";

/// How a message begins that nobody said and that says so.
const NOT_THEIRS: &str = "(For you to know, not said by anybody";

/// The topics behind a part of the system message ([`Ask::parts`]).
fn topics(part: &str) -> &'static str {
    match part {
        "who it is" => "ours and setup/character",
        "remembered" | "learned" => "memory/page",
        "room" | "sign-in" | "photo" | "aware" | "page" => WORLD,
        "time" => "the clock",
        "recall" => "memory/recall",
        "due" => "world/state and pai-mind, its own list",
        "work" => "world/state and tasks/progress",
        "settings" => "skills/changed and the settings",
        "this line" => "world/state and hearing/line",
        "lately" | "deeds" | "asked and offered" => OWN_LIST,
        _ => NOT_SAID,
    }
}

/// A message's words: with a picture its content is a list, and the words stand first in it.
fn words(message: &Value) -> &str {
    let content = &message["content"];
    let words = content.get(0).map_or(content, |first| &first["text"]);
    words.as_str().unwrap_or_default()
}

/// Each piece of `ask`'s messages in the order they are sent: its letters add up to all of them. The functions beside them
/// aren't in it.
pub(crate) fn of(ask: &Ask) -> Vec<Source> {
    let mut from = Vec::new();
    let mut put = |topic, words: &str| {
        let letters = words.chars().count();
        if letters > 0 {
            from.push(Source {
                from: topic,
                letters,
            });
        }
    };
    // What stands behind their line as a user's says of itself that nobody said it ([`crate::undone`]), or has no words: a
    // picture it had asked for ([`crate::see`]).
    let ours = |one: &Value| {
        let words = words(one);
        words.is_empty() || words.starts_with(NOT_THEIRS) || crate::undone::is_a_fact(words)
    };
    let last_said = (ask.messages.iter()).rposition(|one| one["role"] == "user" && !ours(one));
    for (at, message) in ask.messages.iter().enumerate() {
        let words = words(message);
        if ask.parts.is_empty() {
            put(NOT_SAID, words);
        } else if at == 0 {
            let mut rest = words;
            for (part, bytes) in &ask.parts {
                let mut end = rest.len().min(*bytes);
                while !rest.is_char_boundary(end) {
                    end -= 1;
                }
                let (piece, behind) = rest.split_at(end);
                put(topics(part), piece);
                rest = behind;
            }
            put(OURS, rest);
        } else {
            put(
                match message["role"].as_str() {
                    Some("user") if last_said == Some(at) => "hearing/line",
                    Some("user") if ours(message) => OURS,
                    Some("tool") => "what a call gave",
                    _ => OWN_LIST,
                },
                words,
            );
        }
    }
    from
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_letter_of_a_question_has_its_source() {
        let mut ask = Ask::line(
            "You are Lämp. It is nine. Ana is here. Now.",
            "What time is it?",
            Vec::new(),
        );
        ask.messages
            .insert(1, json!({"role": "assistant", "content": "Hello."}));
        ask.messages
            .push(json!({"role": "tool", "content": "{\"at\":9}"}));
        ask.messages
            .push(json!({"role": "user", "content": crate::undone::fact(true)}));
        ask.messages.push(json!({"role": "user", "content": [
            {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64,AAAA"}}
        ]}));
        let fact = crate::undone::fact(true).chars().count();
        ask.parts = vec![("who it is", 15), ("time", 11), ("room", 13)];
        let told = |ask: &Ask| -> Vec<(&str, usize)> {
            let from = of(ask);
            from.iter().map(|one| (one.from, one.letters)).collect()
        };
        assert_eq!(
            told(&ask),
            [
                ("ours and setup/character", 14),
                ("the clock", 11),
                (WORLD, 13),
                (OURS, 5),
                (OWN_LIST, 6),
                ("hearing/line", 16),
                ("what a call gave", 8),
                (OURS, fact)
            ]
        );
        ask.parts.clear();
        assert!(told(&ask).iter().all(|(from, _)| *from == NOT_SAID));
    }

    /// A part that gets a name in `begun.rs` gets its topic here.
    #[test]
    fn each_part_of_the_talk_has_its_topics() {
        let begun = include_str!("begun.rs");
        let names: Vec<&str> = (begun.split("parts.to(\"").skip(1))
            .filter_map(|rest| rest.split('"').next())
            .collect();
        assert!(names.len() >= 16, "{names:?}");
        for name in names {
            assert_ne!(topics(name), NOT_SAID, "{name}");
        }
    }
}
