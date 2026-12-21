//! `web_search`: a function the model may call on a line, for what it cannot know itself (the
//! weather, today's news, a score, opening hours). It is asked of `pai-search` on the bus:
//! `search/ask` ([`SERVICE`]), a private service, as it carries the person's words, that names its
//! server's unit ([`SERVER`]). `pai-search` reaches DeepSeek's search through `pai-cloud`'s proxy,
//! which keeps the keys and the network, and answers within 1.5 s or says it couldn't
//! (#11876, 21 Dec 12:21), so the mind's answer stays inside 2 to 3 s.
//!
//! The ask is `{query}`; the answer `{results: [{title, url, text}]}`, or none and why. Until the
//! contract's rows for `search/ask` land (voice-removals-b's `pai-search`), these names are the
//! mind's side of them, kept here only.
//!
//! A search is a read, as a recall is: it changes nothing on the lamp, so it is not an act of the
//! decision and has no outcome. The model is told at most [`RESULTS`] results, each cut to
//! [`TEXT_CHARS`], or why there are none, and words its answer in the next round. The query is
//! never logged.
use pai_bus::service::Writer;
use serde_json::{Value, json};
use std::time::Duration;

/// The function's name, as the model calls it (the voice's too).
pub const NAME: &str = "web_search";
/// `pai-search`'s service, and its messages' type stem.
pub const SERVICE: &str = "search/ask";
pub const TYPE: &str = "pai_msgs/SearchAsk";
/// The server a reply is taken from: `pai-search`'s unit.
pub const SERVER: Writer = Writer::new("pai-search.service", "pai");
/// A search's whole wait: `pai-search`'s 1.5 s, and the bus's way there and back.
pub const WITHIN: Duration = Duration::from_millis(1_800);
/// Results told to the model, and how much of each, as the voice's.
pub const RESULTS: usize = 3;
pub const TEXT_CHARS: usize = 500;
/// The longest query asked, as `pai-cloud`'s search's own bound (`MOST_QUERY_CHARS`).
pub const MOST_QUERY_CHARS: usize = 256;

/// Why a search gave the model nothing.
pub mod why {
    /// The call had no query.
    pub const NO_QUERY: &str = "no_query";
    /// `pai-search` isn't there, or refused the ask.
    pub const UNAVAILABLE: &str = "unavailable";
    /// No answer inside [`super::WITHIN`].
    pub const LATE: &str = "late";
    /// `pai-search` said it couldn't, or its answer couldn't be read.
    pub const FAILED: &str = "failed";
    /// The search found nothing.
    pub const NOTHING_FOUND: &str = "nothing_found";
}

/// How the model is told the function.
pub const DESCRIPTION: &str = "Look something up on the web that you cannot know yourself: the \
weather, today's news, a score, opening hours, a price. One short query, with the place and the \
month and year when they matter. Search at once when asked; never offer to search or ask first. \
Say what you found in a sentence or two. Never search a place you guessed: if you aren't sure \
which place they mean, ask first. A price you find may be out of date: say so. For Autonomous's \
own products, give only the price autonomous.ai's own product page shows; if someone looking at \
the page sees another, believe them and never argue.";

/// The function as the model is given it.
pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": NAME,
        "description": DESCRIPTION,
        "parameters": {"type": "object", "properties": {"query": {"type": "string",
            "description": "What to search for, in a few words."}}, "required": ["query"]},
    }})
}

/// The call's query, trimmed and cut to [`MOST_QUERY_CHARS`]; none if empty.
pub fn query_of(args: &Value) -> Option<String> {
    let query = args["query"].as_str()?.trim();
    (!query.is_empty()).then(|| query.chars().take(MOST_QUERY_CHARS).collect())
}

/// What the model is told of `pai-search`'s answer: at most [`RESULTS`] results, each its title,
/// address and text (`text`, or SearXNG's `content`) cut to [`TEXT_CHARS`]; its own why when it
/// gives one; else that nothing was found.
pub fn told(answer: &Value) -> Value {
    let cut = |text: &str, most: usize| text.trim().chars().take(most).collect::<String>();
    let results: Vec<Value> = answer["results"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|result| {
            let url = result["url"].as_str()?;
            Some(json!({
                "title": cut(result["title"].as_str().unwrap_or(url), TEXT_CHARS),
                "url": url,
                "text": cut(
                    result["text"]
                        .as_str()
                        .or_else(|| result["content"].as_str())
                        .unwrap_or_default(),
                    TEXT_CHARS,
                ),
            }))
        })
        .take(RESULTS)
        .collect();
    if results.is_empty() {
        let why = match answer["why"].as_str() {
            Some(why::LATE) => why::LATE,
            Some(_) => why::FAILED,
            None => why::NOTHING_FOUND,
        };
        return json!({"ok": false, "why": why});
    }
    json!({"ok": true, "results": results})
}

/// The ask of `search/ask` for `query`.
pub fn ask_of(query: &str) -> Value {
    json!({"query": query})
}
