//! The list: what the lamp has learned about the people it talks with (the PM's 23:28 point 4 on
//! #12464). Its whole contract is "read what's new, write the list": the new talk and notes and
//! the current list in, the new list out, so another engine can take its place. This module is
//! the engine's model-free half: the ask made from what's new ([`ask`]) and the list read back from
//! the model's answer ([`read`]). `pai-learn list` runs it once against a model.
use serde_json::{Value, json};

/// The model's instructions, as they are sent.
pub const PROMPT: &str = include_str!("list-prompt.md");
/// The most entries a list keeps; past it the rest are dropped.
pub const MOST_ENTRIES: usize = 40;
/// The most characters of one entry; a longer one is cut at a character's edge.
pub const MOST_ENTRY_CHARS: usize = 200;
/// The most characters of one side of a line, or one note, sent to the model.
pub const MOST_SIDE_CHARS: usize = 1_000;
/// The most lines and notes, each, sent in one ask: the newest are kept.
pub const MOST_NEW: usize = 200;
/// The temperature the list is asked at: low, as it is a record, not a reply.
pub const TEMPERATURE: f64 = 0.2;

/// What the engine is given: [`ask`] takes the input's JSON as it is documented in
/// `docs/learn.md` ("The list"), with every field but `talk`, `notes` and `list` optional.
///
/// Refused when it isn't an object, or `talk`, `notes` or `list` isn't an array.
pub fn ask(input: &Value) -> Result<Vec<Value>, String> {
    let Some(object) = input.as_object() else {
        return Err("the input is not a JSON object".into());
    };
    let array = |name: &str| match object.get(name) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => Ok(items.clone()),
        Some(_) => Err(format!("`{name}` is not an array")),
    };
    let list: Vec<Value> = array("list")?
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| json!(cut(entry, MOST_ENTRY_CHARS)))
        .collect();
    let talk = newest(
        array("talk")?
            .iter()
            .filter_map(|line| said(line, &["heard", "said"]))
            .collect(),
    );
    let notes = newest(
        array("notes")?
            .iter()
            .filter_map(|note| said(note, &["text"]))
            .collect(),
    );
    let mut given = serde_json::Map::new();
    if let Some(now) = object.get("now").and_then(Value::as_str) {
        given.insert("now".into(), json!(now));
    }
    let who = object
        .get("who")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty());
    given.insert("who".into(), json!(who));
    given.insert("list".into(), Value::Array(list));
    given.insert("talk".into(), Value::Array(talk));
    given.insert("notes".into(), Value::Array(notes));
    Ok(vec![
        json!({"role": "system", "content": PROMPT}),
        json!({"role": "user", "content": Value::Object(given).to_string()}),
    ])
}

/// One line or note as it is sent: its text fields trimmed and cut, `at` and `feeling` when they
/// are text; none when none of `sides` has words.
fn said(item: &Value, sides: &[&str]) -> Option<Value> {
    let mut kept = serde_json::Map::new();
    for side in sides {
        if let Some(text) = item.get(side).and_then(Value::as_str) {
            let text = text.trim();
            if !text.is_empty() {
                kept.insert((*side).into(), json!(cut(text, MOST_SIDE_CHARS)));
            }
        }
    }
    if kept.is_empty() {
        return None;
    }
    for field in ["at", "feeling"] {
        if let Some(text) = item.get(field).and_then(Value::as_str) {
            kept.insert(field.into(), json!(cut(text.trim(), 64)));
        }
    }
    Some(Value::Object(kept))
}

/// The newest [`MOST_NEW`] of `items`, still oldest first.
fn newest(mut items: Vec<Value>) -> Vec<Value> {
    let from = items.len().saturating_sub(MOST_NEW);
    items.drain(..from);
    items
}

/// `text`'s first `most` characters.
fn cut(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

/// The new list from the model's answer: its JSON object's `list`, also inside a code fence or
/// after words, each entry trimmed, cut at [`MOST_ENTRY_CHARS`], empty and repeated ones dropped,
/// at most [`MOST_ENTRIES`]. Refused, with no list, when the answer holds no such object or an
/// entry that isn't text: the old list then stands.
pub fn read(answer: &str) -> Result<Vec<String>, String> {
    let start = answer.find('{').ok_or("the answer holds no JSON object")?;
    let end = answer.rfind('}').ok_or("the answer holds no JSON object")?;
    if end < start {
        return Err("the answer holds no JSON object".into());
    }
    let object: Value = serde_json::from_str(&answer[start..=end])
        .map_err(|_| "the answer's JSON doesn't parse".to_owned())?;
    let entries = object
        .get("list")
        .and_then(Value::as_array)
        .ok_or("the answer's JSON has no `list` array")?;
    let mut list: Vec<String> = Vec::new();
    for entry in entries {
        // An entry that isn't text is a broken answer, never an empty list (Reviewer 4 on
        // #12783).
        let entry = entry
            .as_str()
            .ok_or("an entry of the answer's list is not text")?;
        let entry = cut(entry.trim(), MOST_ENTRY_CHARS);
        if !entry.is_empty() && !list.contains(&entry) {
            list.push(entry);
        }
        if list.len() == MOST_ENTRIES {
            break;
        }
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(ask: &[Value]) -> Value {
        serde_json::from_str(ask[1]["content"].as_str().unwrap()).unwrap()
    }

    #[test]
    fn the_ask_carries_the_prompt_the_list_and_whats_new() {
        let input = json!({
            "now": "Wed 23 Dec 2026 23:40",
            "list": ["The person is called Sam.", "  "],
            "talk": [
                {"at": "Wed 23 Dec 21:10", "heard": " My dog is called Biscuit ", "said": "Lovely!",
                 "feeling": "happy", "person": 3},
                {"heard": "", "said": ""}
            ],
            "notes": [{"text": "Sam leaned back and sighed", "feeling": "caring"}]
        });
        let ask = ask(&input).unwrap();
        assert_eq!(ask[0]["role"], "system");
        assert_eq!(ask[0]["content"], PROMPT);
        let given = given(&ask);
        assert_eq!(given["now"], "Wed 23 Dec 2026 23:40");
        assert_eq!(given["list"], json!(["The person is called Sam."]));
        assert_eq!(
            given["talk"],
            json!([{"at": "Wed 23 Dec 21:10", "heard": "My dog is called Biscuit",
                    "said": "Lovely!", "feeling": "happy"}]),
            "only the documented fields, and no line with no words"
        );
        assert_eq!(
            given.get("who"),
            Some(&Value::Null),
            "no name inferred from the list"
        );
        assert_eq!(given["notes"][0]["text"], "Sam leaned back and sighed");
    }

    #[test]
    fn a_missing_name_keeps_the_speaker_distinct_from_a_person_in_their_story() {
        for who in [Value::Null, json!("   ")] {
            let ask = ask(&json!({
                "who":who, "list":["The person is Kai."],
                "talk":[{"heard":"My colleague Kai left today. I run the shop."}]
            }))
            .unwrap();
            let body = given(&ask);
            assert_eq!(body.get("who"), Some(&Value::Null));
            assert_eq!(
                body["talk"][0]["heard"],
                "My colleague Kai left today. I run the shop."
            );
            let prompt = ask[0]["content"].as_str().unwrap();
            assert!(prompt.contains("one identified speaker"));
            assert!(prompt.contains("someone in the story"));
        }
    }

    /// The M10 kit's night (#13165, board v434; its people and lines are invented, rid 20 and 21
    /// seeded in Vietnamese on purpose): the prompt as the model is told it, with its whitespace
    /// made single spaces, and the list of the ask made from `list` and one seeded line.
    fn told_with(list: &str, heard: &str) -> String {
        let ask = ask(
            &json!({"list": [list], "talk": [{"at": "Tue 29 Dec 2026 09:30", "heard": heard}]}),
        )
        .unwrap();
        assert_eq!(given(&ask)["list"], json!([list]));
        let prompt = ask[0]["content"].as_str().unwrap();
        prompt.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// One answer took "flying to Reykjavik on Friday" (rid 13) off the list for the next line, a
    /// ticket bought to Đà Lạt (rid 20), as if that changed it.
    #[test]
    fn the_prompt_says_a_new_plan_of_the_same_kind_is_an_entry_of_its_own() {
        let told = told_with(
            "Is flying to Reykjavik on Friday 1 January 2027.",
            "Hôm nay tôi mua vé đi Đà Lạt.",
        );
        for rule in [
            "Something new of the same kind, such as another trip or another thing bought, is an entry of its own",
            "it never takes an older entry's place",
        ] {
            assert!(told.contains(rule), "{rule}");
        }
    }

    /// The answer after it reworded the Đà Lạt entry with nothing new from rid 21, so memory
    /// numbered that entry 21 as well as the one rid 21 made (`entries: 21 15 17 21 22`).
    #[test]
    fn the_prompt_says_an_entry_that_still_holds_keeps_its_own_words() {
        let told = told_with(
            "Bought a ticket to Đà Lạt on Tuesday 29 December 2026.",
            "Chiều nay tôi gặp thầy Lâm ở thư viện.",
        );
        for rule in [
            "carry over every entry that still holds, in its own words",
            "change an entry's words only when the new talk changes what it says",
        ] {
            assert!(told.contains(rule), "{rule}");
        }
    }

    /// The rule that a line's `at` is the day it was said, read for its relative days: both night
    /// lists of the M10 kit on #13165 (30 Dec) dated a lunch moved on 27 December on that day and
    /// kept "next week" from a line said on 28 December. A guard on the prompt's words only; what
    /// the model makes of them is measured on a lamp.
    #[test]
    fn the_prompt_says_a_plans_day_is_read_from_the_day_its_line_was_said() {
        let told = told_with(
            "Is having lunch with Henrik at the Lighthouse Café.",
            "Lunch with Henrik moved to the Orchard Inn.",
        );
        for rule in [
            "A line's `at` is the day it was said, not the day of what it tells",
            "from that line's `at`, not from `now`",
        ] {
            assert!(told.contains(rule), "{rule}");
        }
    }

    #[test]
    fn only_the_newest_lines_are_sent_and_long_ones_are_cut() {
        let talk: Vec<Value> = (0..MOST_NEW + 5)
            .map(|n| json!({"heard": format!("line {n} {}", "x".repeat(2_000))}))
            .collect();
        let given = given(&ask(&json!({"talk": talk})).unwrap());
        let sent = given["talk"].as_array().unwrap();
        assert_eq!(sent.len(), MOST_NEW);
        assert!(sent[0]["heard"].as_str().unwrap().starts_with("line 5 "));
        assert_eq!(
            sent[0]["heard"].as_str().unwrap().chars().count(),
            MOST_SIDE_CHARS
        );
        assert_eq!(given["list"], json!([]));
    }

    #[test]
    fn an_input_that_isnt_the_documented_shape_is_refused() {
        assert!(ask(&json!([])).is_err());
        assert!(ask(&json!({"talk": "hi"})).is_err());
        assert!(ask(&json!({"list": {}})).is_err());
        assert!(ask(&json!({})).is_ok());
    }

    #[test]
    fn the_list_is_read_from_the_answer_fenced_or_not() {
        let fenced = "Here it is:\n```json\n{\"list\": [\" The person is called Sam. \", \"\", \
                      \"Has a dog called Biscuit.\", \"The person is called Sam.\"]}\n```";
        assert_eq!(
            read(fenced).unwrap(),
            ["The person is called Sam.", "Has a dog called Biscuit."]
        );
        assert_eq!(read("{\"list\": []}").unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_list_past_its_bounds_is_cut() {
        let long: Vec<String> = (0..MOST_ENTRIES + 3)
            .map(|n| format!("{n} {}", "y".repeat(300)))
            .collect();
        let list = read(&json!({ "list": long }).to_string()).unwrap();
        assert_eq!(list.len(), MOST_ENTRIES);
        assert!(list.iter().all(|e| e.chars().count() == MOST_ENTRY_CHARS));
    }

    #[test]
    fn an_answer_with_no_list_is_refused_and_the_old_list_stands() {
        for answer in [
            "",
            "no",
            "} {",
            "{\"items\": []}",
            "{\"list\": \"Sam\"}",
            "{bad json}",
            "{\"list\": [1, 2]}",
            "{\"list\": [\"Sam\", null]}",
        ] {
            assert!(read(answer).is_err(), "{answer:?}");
        }
    }
}
