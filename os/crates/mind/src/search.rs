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
pub const DESCRIPTION: &str = "Look something up on the web that you cannot know yourself: the \
weather, today's news, a score, opening hours, a price, who holds an office. One short query, with \
the place when it matters. The search doesn't know what day it is: \"now\" and \"today\" mean \
nothing to it, so for how things stand now the query needs the day, the month and the year. It \
doesn't know where you are either: for what differs from country to country, like a price, the \
query names the country. Asked for such a thing you search at once, and don't offer to. The one \
thing you ask first is which place they mean, when you can't tell: never search a place you guessed. \
What it finds comes about a second later, and you tell it then.";

/// What is added to [`DESCRIPTION`] while an area is set (`setup/place`). The area's name isn't told:
/// it goes to the model with a search that is about here, and with no other line.
pub const HERE: &str = " A person has set in the app which area you stand in, so nobody has to tell \
you. With `here` the search looks there: for the weather, what is near, or anything else about here \
with no other place named.";

/// What is added to [`DESCRIPTION`] where the call says itself what they hear meanwhile ([`say_of`]).
/// The words and the call were two things of the model's: of 20 look-ups by voice it said 12 times that it
/// looks, and in 5 of those it had called nothing (the test lamp, 26 Dec).
pub const SAYS: &str = " The few words that go with this call are its `say`, which they hear while it \
looks, so you write none beside it: words that you are looking, with no call, look nothing up.";

/// Which days a search is about. The search takes each word as it stands: "earthquake this week" went out as "this week
/// December 2026", and pages of 3 December were told as this week's on the 27th. Of 16 such lines the days stood in the
/// query of 8, and with this field in 14 (Qwen, 27 Dec). Only for an answer that changes from day to day: in a search for a
/// recipe the date finds worse pages.
pub const DAYS: &str = "Only when the answer changes from day to day: the day or days it is about, written out, 25 \
December 2026, or 21 to 27 December 2026 for this week. Empty when the answer would be the same on another day.";

/// How the model is to tell what was found.
pub const TELLING: &str = "Say what you found in a sentence or two. A price you find may be out of \
date: say so. For Autonomous's own products, give only the price autonomous.ai's own product page \
shows; if someone looking at the page sees another, believe them and never argue.";

/// The function as the model is given it. `placed`: the app has supplied an area. `says`:
/// it is offered on a person's line, and the call has the words they hear meanwhile.
pub fn tool(placed: bool, says: bool) -> Value {
    let mut properties = json!({"query": {"type": "string",
        "description": "What to search for, in a few words."}});
    let mut description = DESCRIPTION.to_owned();
    // What the person means is independent of whether the app knows the area.
    let here = if placed {
        description.push_str(HERE);
        "True when it is about where you stand: the area is added to the query."
    } else {
        "True when they mean the area where you stand and haven't named a place."
    };
    properties["here"] = json!({"type": "boolean", "description": here});
    properties["days"] = json!({"type": "string", "description": DAYS});
    let mut required = vec!["query", "here", "days"];
    if says {
        description.push_str(SAYS);
        properties["say"] = json!({"type": "string",
            "description": "What they hear meanwhile: two to four words of yours. More than that is \
                still being said when you have the answer, and holds it up. Nothing is found yet, so no \
                answer and no guess."});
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
    /// It is about where the lamp stands ([`HERE`]).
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

/// What the person hears while the first look among `calls` goes on, by that call itself: one on the
/// web, or one with its own eyes ([`crate::see`]).
pub fn say_of(calls: &[Call]) -> Option<&str> {
    let looks = |call: &&Call| [NAME, crate::see::NAME].contains(&call.name.as_str());
    let say = calls.iter().find(looks)?.args["say"].as_str()?.trim();
    (!say.is_empty()).then_some(say)
}

/// The call's query with its days ([`DAYS`]) behind it, unless they stand in it, trimmed and cut to
/// [`MOST_QUERY_CHARS`]; none if empty.
pub fn query_of(args: &Value) -> Option<Query> {
    let words = args["query"].as_str()?.trim();
    let days = args["days"].as_str().map(str::trim).unwrap_or_default();
    let searched = match words.contains(days) {
        true => words.to_owned(),
        false => format!("{words} {days}"),
    };
    (!words.is_empty()).then(|| Query {
        words: searched.chars().take(MOST_QUERY_CHARS).collect(),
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
        // The days stand behind it once, and none where the answer hangs on no day.
        let days = "21 to 27 December 2026";
        for query in ["earthquake", "earthquake 21 to 27 December 2026"] {
            let asked = asked(json!({"query": query, "days": days}));
            assert_eq!(asked.words, "earthquake 21 to 27 December 2026");
        }
        assert_eq!(
            asked(json!({"query": "pho broth", "days": " "})).words,
            "pho broth"
        );
        assert!(query_of(&json!({"query": "", "days": days})).is_none());
    }
}
