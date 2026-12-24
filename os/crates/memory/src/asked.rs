//! What a person asked of the lamp from then on (`pai_msgs::memory_asked`), in the store's scope
//! beside theirs ([`Person::rules`]): never recalled, never told to anyone else, and gone with a
//! forget of the person. What the voice kept there before Brain v3 is on the same list.
use crate::Person;
use crate::server::Memory;
use pai_msgs::memory_asked::{Asked, Keep, TakeBack};
use serde_json::{Value, json};

/// The scope `person`'s list is in; the room's when nobody is named.
fn scope(person: Option<&str>) -> Option<Person> {
    match person {
        Some(id) => Person::new(id)?.rules(),
        None => Person::everyone().rules(),
    }
}

/// `body`, a [`Keep`], as the store's own write; none for any other shape.
pub(crate) fn keep(body: &Value) -> Option<Value> {
    let ask: Keep = serde_json::from_value(body.clone()).ok()?;
    ask.check().ok()?;
    let scope = scope(ask.person.as_deref())?;
    Some(json!({"op": "remember", "person": scope.as_str(),
        "at_unix_ms": ask.at_unix_ms, "text": ask.text}))
}

/// `body`, a [`TakeBack`], as the store's own forget of that one; none for any other shape.
pub(crate) fn take_back(body: &Value) -> Option<Value> {
    let ask: TakeBack = serde_json::from_value(body.clone()).ok()?;
    ask.check().ok()?;
    let scope = scope(ask.person.as_deref())?;
    Some(json!({"op": "forget", "person": scope.as_str(), "id": ask.id}))
}

/// Whether `line`, a request the store takes, takes back one thing asked of the lamp. That goes from
/// the list alone. Nothing that was said or seen is forgotten with it, so the day's record, what was
/// learned and the talk so far all stay.
pub(crate) fn takes_back(line: &Value) -> bool {
    line["op"] == "forget" && (line["person"].as_str()).is_some_and(|scope| scope.starts_with("r-"))
}

/// `person`'s list in `store`, the room's when nobody is named, oldest first; none when the store
/// couldn't read it. As much of it as the store gives of one scope: its newest 16 KiB.
pub fn list(
    store: &mut (impl Memory + ?Sized),
    person: Option<&str>,
    now_unix_ms: u64,
) -> Option<Vec<Asked>> {
    let ask = json!({"op": "kept", "person": scope(person)?.as_str(), "max_bytes": 16_384});
    let answer = store.answer(ask.to_string().as_bytes(), now_unix_ms);
    let answer: Value = serde_json::from_str(&answer.line).ok()?;
    answer["entries"]
        .as_array()?
        .iter()
        .map(|one| Some(Asked::of_kept(one["id"].as_u64()?, one["text"].as_str()?)))
        .collect()
}
