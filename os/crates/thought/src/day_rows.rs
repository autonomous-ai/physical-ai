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
use pai_world_text::text::{OURS, OWN_LIST, Source};
use serde_json::{Value, json};

/// What began a step, and the pictures it was shown, by when each was taken: never one itself.
pub(crate) struct Given<'a> {
    pub cause: &'static str,
    pub cause_id: Option<&'a str>,
    /// What was new, in one word ([`crate::stream::Stream::what_is_new`]).
    pub new: &'static str,
    /// The events that had come by then which always begin one, whatever `new` says ([`crate::stream::Fresh::begun_by`]).
    pub events: &'a [String],
    pub pictures: Vec<u64>,
    pub model: &'a str,
    /// The `world/state` its moment was worded from, whole; null when there was none.
    pub world: &'a Value,
    /// Where each piece of the whole question came from ([`from`]); empty where the question doesn't say.
    pub from: &'a [Source],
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
        "events": given.events,
        "round": 1,
        "model": given.model,
        "pictures": given.pictures,
        "from": match given.from {
            [] => from(ask, &[], &[]),
            from => from.to_vec(),
        },
    });
    about.row("asked", at_us, facts, json!({"messages": messages}), parts);
}

/// Where each piece of the whole question came from and how many letters it has, in the order it was sent (contract 0.603): `fixed` is what
/// of the text before the newest message isn't the lamp's own words, `newest` that message's own pieces.
pub(crate) fn from(ask: &Ask, fixed: &[(&'static str, String)], newest: &[Source]) -> Vec<Source> {
    let words = |message| words(message).as_str().unwrap_or_default();
    let Some((last, before)) = ask.messages.split_last() else {
        return Vec::new();
    };
    let mut from = Vec::new();
    for message in before {
        match message["role"] == "system" {
            true if newest.is_empty() => from.push(all_of("not said", words(message))),
            true => from.extend(of_a_page(words(message), fixed)),
            false => from.push(all_of(OWN_LIST, words(message))),
        }
    }
    match newest.is_empty() {
        true => from.push(all_of("not said", words(last))),
        false => from.extend(newest),
    }
    from
}

pub(crate) fn all_of(from: &'static str, words: &str) -> Source {
    Source {
        from,
        letters: words.chars().count(),
    }
}

/// Words of a page in which something that isn't the lamp's own was to stand and wasn't found: it may be among them, put otherwise.
const NOT_FOUND: &str = "ours, or a page not found in it";

/// A page's pieces: where `others` stand in it word for word, and the lamp's own words between them.
pub(crate) fn of_a_page(page: &str, others: &[(&'static str, String)]) -> Vec<Source> {
    let stands = |(from, words): &(&'static str, String)| {
        let at = page.find(words.as_str()).filter(|_| !words.is_empty())?;
        Some((at, at + words.len(), *from))
    };
    let mut stand: Vec<_> = others.iter().filter_map(stands).collect();
    let missing = others.iter().filter(|(_, words)| !words.is_empty()).count() > stand.len();
    let ours = if missing { NOT_FOUND } else { OURS };
    stand.sort_unstable();
    let (mut pieces, mut till) = (Vec::new(), 0);
    for (at, end, from) in stand {
        if at < till {
            continue;
        }
        pieces.push(all_of(ours, &page[till..at]));
        pieces.push(all_of(from, &page[at..end]));
        till = end;
    }
    pieces.push(all_of(ours, &page[till..]));
    pieces.retain(|piece| piece.letters > 0);
    pieces
}

/// A message's words: with pictures its content is a list, the words first, then each picture.
fn words(message: &Value) -> &Value {
    match &message["content"] {
        Value::Array(content) => &content[0]["text"],
        words => words,
    }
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
    messages.push(json!({"role": newest["role"], "content": words(newest)}));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The history and the opening are named, the newest moment is there in its own words, and no
    /// picture is.
    #[test]
    fn a_steps_text_is_kept_as_sent_without_its_pictures() {
        let ask = Ask {
            messages: vec![
                json!({"role": "system", "content": "you are a lämp, so"}),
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
        assert_eq!(messages[0]["content"], part("you are a lämp, so").1);
        assert_eq!(
            messages[3],
            json!({"role": "user", "content": "A new moment"})
        );
        assert!(!json!(messages).to_string().contains("base64"));
        let newest = [all_of(OURS, "A new "), all_of("world/state", "moment")];
        let fixed = [
            ("setup/character", "a lämp".to_owned()),
            ("memory/page", String::new()),
        ];
        let lost = [("memory/page", "not in it".to_owned())];
        let told = |fixed: &[(&'static str, String)], newest: &[Source]| -> Vec<(&str, usize)> {
            let pieces = from(&ask, fixed, newest);
            pieces.iter().map(|one| (one.from, one.letters)).collect()
        };
        assert_eq!(
            told(&fixed, &newest),
            [
                (OURS, 8),
                ("setup/character", 6),
                (OURS, 4),
                (OWN_LIST, 16),
                (OWN_LIST, 14),
                (OURS, 6),
                ("world/state", 6)
            ]
        );
        // A page that isn't found in it may stand among the lamp's own words.
        assert_eq!(told(&lost, &newest)[0], (NOT_FOUND, 18));
        // Of a question that doesn't say it, that's said.
        assert_eq!(told(&[], &[]).last(), Some(&("not said", 12)));
    }
}
