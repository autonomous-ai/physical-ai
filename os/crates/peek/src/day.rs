//! `/day`: what the lamp did today and why (contract 0.126), in monitor mode alone. Memory keeps the
//! record and gives it to this program only (`memory/record_read`); the page shows it as it is, the
//! latest thing first, and keeps nothing.
use crate::{
    page::{STYLE, TURN_STYLE, WORDS_SHOWN, clock},
    view::escape,
};
use pai_bus::Bus;
use pai_msgs::memory_record::{LOOSE, MOST_BYTES, READ_SERVICE, READ_TYPE, Read, SERVER, Shown};
use serde_json::{Map, Value};
use std::{
    fmt::Write as _,
    io,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// `/day` outside monitor mode.
pub const NOT_HERE: &str = "What the lamp did is shown only in monitor mode.";
/// `/day` when memory gives nothing: a fixed sentence, never the error.
pub const UNREADABLE: &str = "The lamp's record of today could not be read.";
/// How long memory has to read a whole day.
const WITHIN: Duration = Duration::from_secs(20);

type Row = Map<String, Value>;

/// What the address asks for: one thing by its id, those before a time, or the latest. Nothing else of
/// it reaches memory or the page.
pub fn ask(of: Option<&str>, before: Option<&str>) -> Read {
    if let Some(id) = of.filter(|id| pai_msgs::is_id(id)) {
        return Read {
            id: Some(id.to_owned()),
            before_ms: None,
        };
    }
    Read {
        id: None,
        before_ms: Some(before.and_then(|ms| ms.parse().ok()).unwrap_or(u64::MAX)),
    }
}

/// Asks memory. It blocks: off the server's own thread.
pub fn read(bus: &Bus, ask: &Read) -> io::Result<Shown> {
    let mut client = pai_ipc::private_call::client(bus, READ_SERVICE, READ_TYPE, "peek", SERVER)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let (_, file) = client.call_attached(
        &format!("day-{now}"),
        &serde_json::to_value(ask)?,
        None,
        MOST_BYTES,
        WITHIN,
    )?;
    Ok(serde_json::from_slice(&file.unwrap_or_default())?)
}

pub fn page(ask: &Read, read: Result<&Shown, &str>) -> String {
    let mut body = String::new();
    let mut links = String::from("<p><a href=\"/\">the live page</a>");
    if ask.id.is_some() || ask.before_ms != Some(u64::MAX) {
        links.push_str(" · <a href=\"/day\">the latest</a>");
    }
    match read {
        Err(why) => {
            let _ = write!(body, "<div class=\"card\"><p>{}</p></div>", escape(why));
        }
        Ok(shown) => {
            let whole = ask.id.is_some();
            if shown.things.is_empty() {
                body.push_str("<div class=\"card\"><p>Nothing is kept of it.</p></div>");
            }
            for thing in &shown.things {
                body.push_str(&card(thing, &shown.parts, whole));
            }
            let earliest = shown.things.last().and_then(|thing| last_ms(thing));
            if let (true, false, Some(before)) = (shown.more, whole, earliest) {
                let _ = write!(links, " · <a href=\"/day?before={before}\">earlier</a>");
            }
        }
    }
    links.push_str("</p>");
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>pai-peek · what it did</title>\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><style>{STYLE}{TURN_STYLE}\
         pre{{white-space:pre-wrap;overflow-wrap:anywhere;margin:4px 0}}</style></head>\
         <body><div class=\"page\"><main><h2>What the lamp did, and why</h2>\
         <p class=\"words\">{WORDS_SHOWN}</p>\
         <p class=\"small\">Kept on this lamp for a day, and gone when anything is forgotten.</p>\
         {links}{body}{links}</main></div></body></html>"
    )
}

fn last_ms(thing: &[Row]) -> Option<u64> {
    thing.iter().filter_map(|row| number(row, "at_ms")).max()
}

fn number(row: &Row, name: &str) -> Option<u64> {
    row.get(name).and_then(Value::as_u64)
}

fn text<'a>(row: &'a Row, name: &str) -> &'a str {
    row.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// One thing: a line for each row, and with `whole` what the model was given behind it.
fn card(thing: &[Row], parts: &Row, whole: bool) -> String {
    let mut html = String::from("<div class=\"card turn\">");
    let first = thing.first();
    let id = first.map_or("", |row| text(row, "id"));
    let _ = write!(
        html,
        "<div class=\"turn-head\"><b>{}</b>",
        clock(first.and_then(|row| number(row, "at_ms")).unwrap_or(0))
    );
    if !whole && !LOOSE.contains(&id) && pai_msgs::is_id(id) {
        let _ = write!(
            html,
            "<a href=\"/day?of={0}\">{0}, all of it</a>",
            escape(id)
        );
    } else {
        let _ = write!(html, "<span>{}</span>", escape(id));
    }
    html.push_str("</div><table>");
    let began = first.and_then(|row| number(row, "at_us")).unwrap_or(0);
    for row in thing {
        let after = number(row, "at_us").unwrap_or(0).saturating_sub(began) / 1000;
        let _ = write!(
            html,
            "<tr><td class=\"small\">+{after} ms</td><td><span class=\"badge {}\">{}</span></td>\
             <td class=\"small\">{}</td><td>{}{}</td></tr>",
            match text(row, "by") {
                "stream" => "badge-amber",
                "talker" => "badge-blue",
                _ => "badge-teal",
            },
            escape(text(row, "by")),
            escape(text(row, "id")),
            told(row),
            if whole {
                given(row, parts)
            } else {
                String::new()
            },
        );
    }
    html.push_str("</table></div>");
    html
}

/// What a row says, as one line. One of a kind this page doesn't know is shown as it is.
fn told(row: &Row) -> String {
    let empty = Map::new();
    let of = |name: &str| row.get(name).and_then(Value::as_object).unwrap_or(&empty);
    let (facts, words) = (of("facts"), of("words"));
    let fact = |name: &str| facts.get(name).map(plain).unwrap_or_default();
    let word = |name: &str| words.get(name).map(plain).unwrap_or_default();
    let why = |why: String| match why.is_empty() {
        true => why,
        false => format!(" ({why})"),
    };
    let what = text(row, "what");
    let mut line = match what {
        "verdict" => {
            let called = facts.get("called").unwrap_or(&Value::Null);
            let to = if called["open"] == true {
                "said to the lamp"
            } else {
                "not said to the lamp"
            };
            format!(
                "{to}{}, name heard {}",
                why(plain(&called["why"])),
                fact("score")
            )
        }
        "facts" => format!(
            "looked at the world{}",
            match fact("missing").as_str() {
                "" | "[]" => String::new(),
                missing => format!(", without {missing}"),
            }
        ),
        "asked" => format!(
            "asked {}, round {}, because of {} {}",
            fact("model"),
            fact("round"),
            fact("cause"),
            fact("cause_id")
        ),
        "answered" => format!(
            "answered: {} {} ({}{}, {} ms)",
            word("text"),
            calls(words.get("calls")),
            fact("ended"),
            // The stream's own reason is among its words.
            why(fact("why") + &word("why")),
            fact("took_ms")
        ),
        "result" => format!("{} came to {}", fact("call"), word("result")),
        "ended" => match word("sent").as_str() {
            "" => format!("said nothing{}", why(fact("quiet"))),
            sent => format!("to the voice: {sent}"),
        },
        "said" if facts.contains_key("elsewhere") => "said it aloud".to_owned(),
        "said" => format!("said aloud: {}", word("text")),
        "turn" => format!(
            "{} {}: {}{}",
            fact("kind"),
            fact("name"),
            fact("turn"),
            why(fact("why"))
        ),
        "did" => {
            // Who cut it, and what a move came from that nobody asked by an id.
            let note = |name: &str, says: &str| match fact(name).as_str() {
                "" => String::new(),
                told => format!(", {says} {told}"),
            };
            format!(
                "{} {}: {}{}{}{}",
                fact("who"),
                fact("what"),
                fact("outcome"),
                why(fact("why")),
                note("by", "by"),
                note("from", "from")
            )
        }
        "stop" => format!("stopped by {}", fact("by")),
        _ => format!("{what}: {}", plain(&Value::Object(facts.clone()))),
    };
    if let Some(why) = row.get("withheld") {
        let _ = write!(line, " · words left out: {}", plain(why));
    }
    if row.contains_key("too_long") {
        line.push_str(" · its words are too long for this page");
    }
    escape(&line)
}

/// The acts a model called, each with what it was called with.
fn calls(calls: Option<&Value>) -> String {
    let calls = calls.and_then(Value::as_array).into_iter().flatten();
    calls
        .map(|call| format!("→ {} {}", plain(&call["name"]), plain(&call["args"])))
        .collect::<Vec<_>>()
        .join(" ")
}

fn plain(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// What the model was given, folded: each message, the world, the functions it was offered.
fn given(row: &Row, parts: &Row) -> String {
    let mut html = String::new();
    let Some(words) = row.get("words").and_then(Value::as_object) else {
        return html;
    };
    let mut fold = |name: &str, text: &str| {
        let _ = write!(
            html,
            "<details><summary>{}</summary><pre>{}</pre></details>",
            escape(name),
            escape(text)
        );
    };
    for message in words
        .get("messages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let role = message["role"].as_str().unwrap_or("message");
        let content = message.get("content").unwrap_or(message);
        let mut said = spelled(content, parts);
        // A round's own calls, and what they came to, are on the message beside its content.
        if let Some(calls) = message.get("tool_calls") {
            let _ = write!(said, "\n{calls:#}");
        }
        fold(role, &said);
    }
    for name in ["world", "offered"] {
        if let Some(value) = words.get(name).filter(|value| !value.is_null()) {
            fold(name, &spelled(value, parts));
        }
    }
    html
}

/// A text as the model had it: its pieces one after another, a long one from `parts`.
fn spelled(value: &Value, parts: &Row) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(pieces) => pieces.iter().map(|piece| spelled(piece, parts)).collect(),
        Value::Object(fields) => {
            let part = fields.get("part").and_then(Value::as_str);
            match part.and_then(|is| parts.get(is)).and_then(Value::as_str) {
                Some(text) => text.to_owned(),
                None => match fields.get("text").and_then(Value::as_str) {
                    Some(text) => text.to_owned(),
                    None => format!("{value:#}"),
                },
            }
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn shown() -> Shown {
        serde_json::from_value(json!({
            "things": [[
                {"id": "line-7", "what": "verdict", "by": "act", "at_ms": 1000, "at_us": 5_000,
                    "facts": {"line": "line-7", "called": {"open": true, "why": "name"}, "score": 0.9},
                    "words": {}},
                {"id": "d-1", "what": "asked", "by": "talker", "at_ms": 1010, "at_us": 15_000,
                    "facts": {"round": 1, "model": "m", "cause": "line", "cause_id": "line-7"},
                    "words": {"messages": [{"role": "system", "content": [{"part": "ab"}, " Now."]},
                        {"role": "user", "content": "<b>nod</b>"}]}},
                {"id": "d-1", "what": "answered", "by": "talker", "at_ms": 1500, "at_us": 505_000,
                    "facts": {"round": 1, "ended": "whole", "took_ms": 490},
                    "words": {"text": "Sure.", "why": "late", "calls": [{"name": "nod", "args": {"times": 2}}]}},
                {"id": "d-1-a1", "what": "did", "by": "act", "at_ms": 2000, "at_us": 1_005_000,
                    "facts": {"who": "body", "what": "move.nod", "outcome": "cut", "why": null, "by": "person", "from": "other"}, "words": {}},
            ]],
            "parts": {"ab": "You are a lamp."},
            "more": true
        }))
        .unwrap()
    }

    /// The latest: a line for each row, a link to all of it, and to what was earlier. No word of it
    /// is taken for the page's own.
    #[test]
    fn the_latest_things_are_told_a_line_each() {
        let html = page(&ask(None, None), Ok(&shown()));
        for told in [
            "said to the lamp (name), name heard 0.9",
            "asked m, round 1, because of line line-7",
            "answered: Sure. → nod {&quot;times&quot;:2} (whole (late), 490 ms)",
            "body move.nod: cut, by person, from other",
            "+1000 ms",
            "href=\"/day?of=line-7\"",
            "href=\"/day?before=2000\"",
        ] {
            assert!(html.contains(told), "{told}: {html}");
        }
        assert!(!html.contains("You are a lamp."), "{html}");
    }

    /// One thing: what the model was given is there whole, its long parts too, as text.
    #[test]
    fn one_thing_has_what_the_model_was_given() {
        let html = page(&ask(Some("d-1"), None), Ok(&shown()));
        assert!(html.contains("<pre>You are a lamp. Now.</pre>"), "{html}");
        assert!(html.contains("&lt;b&gt;nod&lt;/b&gt;"), "{html}");
        assert!(!html.contains("<b>nod</b>"), "{html}");
        assert!(!html.contains("earlier"), "{html}");
    }

    /// Words left out are said to be, and an address that is no id asks for the latest.
    #[test]
    fn words_left_out_are_said_to_be() {
        let row = json!({"id": "d-2", "what": "answered", "by": "talker", "withheld": "care",
            "at_ms": 1, "at_us": 1, "facts": {"ended": "whole", "took_ms": 3}});
        let one: Shown = serde_json::from_value(json!({"things": [[row]]})).unwrap();
        let html = page(&ask(None, Some("9")), Ok(&one));
        assert!(html.contains("words left out: care"), "{html}");
        assert_eq!(ask(Some("<b>"), None).before_ms, Some(u64::MAX));
        assert_eq!(ask(None, Some("9")).before_ms, Some(9));
        assert!(page(&ask(None, None), Err(NOT_HERE)).contains(NOT_HERE));
    }
}
