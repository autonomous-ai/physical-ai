//! What each step was given and what came back, whole, in the lamp's own record of the day
//! (contract 0.124): so that a sentence out of the blue can be followed back to the step that asked
//! for it, and to the words, the facts and the time of the picture that step had in front of it.
//! It decides nothing, and nothing the stream does reads it.
//!
//! The rows are people's words: they go to `pai-memory` alone ([`pai_ipc::day_record`]), never to the
//! journal.
use pai_ipc::day_record::{About, part, world};
use pai_mind::model::Ask;
use pai_msgs::memory_record::Part;
use serde_json::{Value, json};

/// What began a step, and the pictures it was shown, by when each was taken: never one itself.
pub(crate) struct Given<'a> {
    pub cause: &'static str,
    pub cause_id: Option<&'a str>,
    /// What was new, in one word ([`crate::stream::Stream::what_is_new`]).
    pub new: &'static str,
    pub pictures: Vec<u64>,
    pub model: &'a str,
    /// The `world/state` its moment was worded from, whole; null when there was none.
    pub world: &'a Value,
}

/// The rows for what a step was given at `at_us`: the world behind it, then the text as sent. All
/// but the newest message were sent before, or seldom change, so each is written once an hour and
/// named by its hash.
pub(crate) fn given(about: &About, at_us: u64, given: &Given, ask: &Ask) {
    if !given.world.is_null() {
        let (world, parts) = world(given.world.clone());
        about.row("facts", at_us, json!({}), json!({"world": world}), parts);
    }
    let (messages, parts) = messages(ask);
    // How much is sent with it beside its words: the pictures alone, never what is in them.
    let pictures_kb = ask.messages.last().map_or(0, |newest| {
        let content = newest["content"].as_array().into_iter().flatten();
        let urls = content.filter_map(|part| part["image_url"]["url"].as_str());
        urls.map(str::len).sum::<usize>() / 1_024
    });
    let facts = json!({
        "pictures_kb": pictures_kb,
        "cause": given.cause,
        "cause_id": given.cause_id,
        "new": given.new,
        "round": 1,
        "model": given.model,
        "pictures": given.pictures,
    });
    about.row("asked", at_us, facts, json!({"messages": messages}), parts);
}

/// The row for a second question under the same id, asked after the first one's answer.
pub(crate) fn asked_again(about: &About, at_us: u64, ask: &Ask) {
    let (messages, parts) = messages(ask);
    let facts = json!({"round": 2});
    about.row("asked", at_us, facts, json!({"messages": messages}), parts);
}

/// The messages as sent, with the pictures left out and all but the newest named as parts.
fn messages(ask: &Ask) -> (Vec<Value>, Vec<Part>) {
    let Some((newest, before)) = ask.messages.split_last() else {
        return (Vec::new(), Vec::new());
    };
    let (mut messages, parts): (Vec<Value>, Vec<Part>) = before
        .iter()
        .map(|message| {
            let (part, named) = part(message["content"].as_str().unwrap_or_default());
            (json!({"role": message["role"], "content": named}), part)
        })
        .unzip();
    // With pictures its content is a list: the words first, then each picture.
    let words = match &newest["content"] {
        Value::Array(content) => &content[0]["text"],
        words => words,
    };
    messages.push(json!({"role": newest["role"], "content": words}));
    (messages, parts)
}

/// The row for how a step ended at `at_us`: `whole` or a code, with all the model wrote, if
/// anything came, and why it was let go, if it was. With when its first and its last words came, where anything did.
pub(crate) fn came_back(
    about: &About,
    at_us: u64,
    (took_ms, came): (u64, crate::stream::Came),
    ended: &'static str,
    text: Option<&str>,
    why: Option<&str>,
) {
    let mut facts = json!({"round": 1, "ended": ended, "took_ms": took_ms});
    let when = [
        ("first_ms", came.first_ms),
        ("acts_ms", came.acts_ms),
        ("last_ms", came.last_ms),
    ];
    for (name, ms) in when {
        if let Some(ms) = ms {
            facts[name] = ms.into();
        }
    }
    if came.letters > 0 {
        facts["letters"] = came.letters.into();
    }
    let words = json!({"text": text, "why": why});
    about.row("answered", at_us, facts, words, Vec::new());
}

/// The row for a look at a picture that ended at `at_us` ([`crate::describe`]): what it was asked for, by what the lamp itself could tell, when its
/// pictures were taken, and all the model wrote. One that wasn't asked, as nothing else was there, has none.
pub(crate) fn looked(about: &About, at_us: u64, looked: &crate::describe::Looked) {
    let facts = json!({
        "cause": looked.why.cause,
        "cells": looked.why.cells,
        "picture": looked.picture_us,
        "beside": looked.beside_us,
        "ended": looked.ended,
        "took_ms": looked.took_ms,
    });
    let (text, why) = match &looked.answer {
        Ok(text) => (Some(text), None),
        Err(why) => (None, Some(why)),
    };
    about.row(
        "looked",
        at_us,
        facts,
        json!({"text": text, "why": why}),
        Vec::new(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The history and the opening are named, the newest moment is there in its own words, and no
    /// picture is.
    #[test]
    fn a_steps_text_is_kept_as_sent_without_its_pictures() {
        let ask = Ask {
            messages: vec![
                json!({"role": "system", "content": "you are a lamp"}),
                json!({"role": "user", "content": "A moment (clock)"}),
                json!({"role": "assistant", "content": "seeing: a desk"}),
                json!({"role": "user", "content": crate::stream::with_pictures(
                    "A new moment",
                    &["data:image/jpeg;base64,AAAA"],
                )}),
            ],
            ..Ask::default()
        };
        let (messages, parts) = messages(&ask);
        assert_eq!(parts.len(), 3);
        assert_eq!(messages[0]["content"], part("you are a lamp").1);
        assert_eq!(
            messages[3],
            json!({"role": "user", "content": "A new moment"})
        );
        assert!(!json!(messages).to_string().contains("base64"));
    }
}
