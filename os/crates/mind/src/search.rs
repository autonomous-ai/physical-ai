//! `web_search`: a function the model may call on a line, for what it cannot know itself (the
//! weather, today's news, a score, opening hours). It is asked of `pai-search` on the bus:
//! `search/ask` ([`SERVICE`]), a private service, as it carries the person's words, that names its
//! server's unit ([`SERVER`]). `pai-search` reaches DeepSeek's search through `pai-cloud`'s proxy,
//! which keeps the keys and the network, and ends each search by itself. No answer waits for it: the
//! talk says that it looks, and tells what came in a turn of its own ([`crate::looked`]).
//!
//! The ask is `{query}`; the answer `{results: [{title, url, text, date?}]}`, or none and why
//! (`docs/brain-v3-contract.md`).
//!
//! A search is a read, as a recall is: it changes nothing on the lamp, so it is not an act of the
//! decision and has no outcome. The model is told at most [`RESULTS`] results, each cut to
//! [`TEXT_CHARS`], or why there are none. The query is never logged.
use crate::model::Call;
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
/// Longer than `pai-cloud`'s proxy ever takes, which ends a person's search after 6 s: only a `pai-search` that is
/// stuck is let go by it.
pub const WITHIN: Duration = Duration::from_secs(15);
/// Results told to the model, and how much of each: all that `pai-search` passes on.
pub const RESULTS: usize = 5;
pub const TEXT_CHARS: usize = 1_000;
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
    /// As many are looked up already as `pai-cloud` allows, so it wasn't.
    pub const BUSY: &str = "busy";
    /// It was about here, and no area is set, or not any more.
    pub const NO_PLACE: &str = "no_place";
    /// The search found nothing.
    pub const NOTHING_FOUND: &str = "nothing_found";
}

/// How the model is told the function. Of 100 questions (26 Dec), five about "now" were asked with no
/// date and got pages 30 to 53 days old or with none; four about who holds an office weren't looked up.
pub const DESCRIPTION: &str = "Look up on the web what you cannot know yourself: weather, news, a score, opening hours, a price, who holds an office. At once, with no offer; ask only which place, if you can't tell.";

/// What is added where the call says itself what they hear meanwhile ([`say_of`]). Nothing else tells the model that its call speaks
/// for it. With this, whole, the call had the words in 11 of 11 (the lamp, 27 Dec); since it was gone the model wrote "Ooh, Berlin. Let me look.
/// One second." beside it in 40 of 46, and what was found was heard 2.4 s later for it (29 Dec, #13080). Whether it comes back with
/// this only the lamp's own model can show: our Qwen writes so little beside the call either way (5 and 3 of 45).
const SAYS: &str = " The few words that go with this call are its `say`, which they hear while it looks, so you write none beside it: \
words that you are looking, with no call, look nothing up.";

/// How the model is to tell what was found.
pub const TELLING: &str = "Say what you found in a sentence or two. A price you find may be out of \
date: say so. For Autonomous's own products, give only the price autonomous.ai's own product page \
shows; if someone looking at the page sees another, believe them and never argue.";

/// The function as the model is given it, the same whether an area is set or not. `says`: it is offered on a
/// person's line, and the call has the words they hear meanwhile.
pub fn tool(says: bool) -> Value {
    let mut properties = json!({"query": {"type": "string",
        "description": "a few words, with the place. For how things stand now add day, month and year; for a price, the country"}});
    // What the person means is independent of whether the app knows the area.
    properties["here"] = json!({"type": "boolean", "description": "true for where you stand"});
    let mut required = vec!["query", "here"];
    let mut description = DESCRIPTION.to_owned();
    if says {
        description.push_str(SAYS);
        // The words and the call were two things of the model's: of 20 look-ups by voice it said 12 times that it
        // looks, and in 5 of those it had called nothing (the test lamp, 26 Dec). So the call has them.
        properties["say"] = json!({"type": "string",
            "description": "two to four words they hear meanwhile, no answer yet"});
        required.push("say");
    }
    json!({"type": "function", "function": {
        "name": NAME,
        "description": description,
        "parameters": {"type": "object", "properties": properties, "required": required},
    }})
}

/// What a call asks to have looked up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub words: String,
    /// It is about where the lamp stands (`here`).
    pub here: bool,
}

impl Query {
    /// The words as they are searched. One about here begins with the area a person set and its
    /// country, so that the cut to [`MOST_QUERY_CHARS`] never takes them: none with no area set.
    pub fn searched(&self, area: Option<&str>, country: Option<&str>) -> Option<String> {
        if !self.here {
            return Some(self.words.clone());
        }
        let country = country.map(|country| format!(", {country}"));
        let asked = format!("{}{}: {}", area?, country.unwrap_or_default(), self.words);
        Some(asked.chars().take(MOST_QUERY_CHARS).collect())
    }
}

/// Whether `call` is a look, on the web or with its own eyes.
pub(crate) fn looks(call: &Call) -> bool {
    [NAME, crate::see::NAME].contains(&call.name.as_str()) || crate::acts::has_a_look(call)
}

/// What the person hears while the first look among `calls` goes on, by that call itself: one on the
/// web, or one with its own eyes ([`crate::see`]). With no look, what the body acts say as they are done, in
/// their order ([`crate::acts::tools`]).
pub fn say_of(calls: &[Call]) -> Option<String> {
    let say = match calls.iter().find(|call| looks(call)) {
        Some(look) => said(look),
        None => (calls.iter().filter(|call| crate::acts::goes_on(&call.name)))
            .map(said)
            .filter(|say| !say.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
    };
    (!say.is_empty()).then_some(say)
}

/// What `call` itself says as it is done: its `say`, trimmed; empty if it has none.
fn said(call: &Call) -> String {
    call.args["say"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// Whether `call` came with words of its own ([`say_of`]).
pub fn has_say(call: &Call) -> bool {
    !said(call).is_empty()
}

/// Whether `call` is a look: on the web, or with its own eyes ([`crate::see`]), a skill's too.
pub fn looks(call: &Call) -> bool {
    [NAME, crate::see::NAME].contains(&call.name.as_str()) || crate::acts::has_a_look(call)
}

/// The call's query, trimmed and cut to [`MOST_QUERY_CHARS`]; none if empty.
pub fn query_of(args: &Value) -> Option<Query> {
    let words = args["query"].as_str()?.trim();
    (!words.is_empty()).then(|| Query {
        words: words.chars().take(MOST_QUERY_CHARS).collect(),
        here: args["here"] == true,
    })
}

/// Told as the date of a page that has none. Left out, nobody said that its age isn't known, and the
/// price on such a page was told as today's (the test lamp, 27 Dec).
pub const NO_DATE: &str = "not known";

/// What the model is told of `pai-search`'s answer: at most [`RESULTS`] results, each its title,
/// address, text (`text`, or SearXNG's `content`) cut to [`TEXT_CHARS`], and the page's date, or that it
/// isn't known ([`NO_DATE`]); its own why when it gives one; else that nothing was found.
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
                "date": cut(result["date"].as_str().unwrap_or(NO_DATE), TEXT_CHARS),
            }))
        })
        .take(RESULTS)
        .collect();
    if results.is_empty() {
        let why = match answer["why"].as_str() {
            Some(why::LATE) => why::LATE,
            Some(why::BUSY) => why::BUSY,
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The area stands before the words, so a long question never loses it; elsewhere it isn't added.
    #[test]
    fn a_query_about_here_begins_with_the_area_and_no_other_has_it() {
        let asked = |args: Value| query_of(&args).unwrap();
        let area = Some("Ba Dinh, Hanoi");
        let here = asked(json!({"query": " rain tonight ", "here": true}));
        let says = |country| here.searched(area, country).unwrap();
        assert_eq!(
            says(Some("Vietnam")),
            "Ba Dinh, Hanoi, Vietnam: rain tonight"
        );
        assert_eq!(says(None), "Ba Dinh, Hanoi: rain tonight");
        assert_eq!(here.searched(None, Some("Vietnam")), None);
        let there = asked(json!({"query": "rain in Hue"}));
        assert_eq!(there.searched(area, None).unwrap(), "rain in Hue");
        let long = asked(json!({"query": "x".repeat(999), "here": true}));
        let long = long.searched(area, None).unwrap();
        assert!(long.starts_with("Ba Dinh, Hanoi: x") && long.chars().count() == MOST_QUERY_CHARS);
        assert!(query_of(&json!({"query": " ", "here": true})).is_none());
    }
}
