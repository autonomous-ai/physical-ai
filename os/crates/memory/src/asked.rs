//! What a person asked of the lamp from then on (`pai_msgs::memory_asked`), in the store's scope
//! beside theirs ([`Person::rules`]): never recalled, never told to anyone else, and gone with a
//! forget of the person. What the voice kept there before Brain v3 is on the same list.
use crate::Person;
use crate::server::Memory;
use pai_msgs::known;
use pai_msgs::memory_asked::{Asked, Keep, TakeBack};
use pai_msgs::memory_page::{Answer, Page, newest};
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
        "at_unix_ms": ask.at_unix_ms, "text": ask.kept()}))
}

/// `body`, a [`TakeBack`], as the store's own forget of that one; none for any other shape.
pub(crate) fn take_back(body: &Value) -> Option<Value> {
    let ask: TakeBack = serde_json::from_value(body.clone()).ok()?;
    ask.check().ok()?;
    let scope = scope(ask.person.as_deref())?;
    Some(json!({"op": "forget", "person": scope.as_str(), "id": ask.id}))
}

/// `person`'s list in `store`, the room's when nobody is named, oldest first; none when the store
/// couldn't read it. One whose time is past is left out. As much of it as the store gives of one scope:
/// its newest 16 KiB.
pub fn list(
    store: &mut (impl Memory + ?Sized),
    person: Option<&str>,
    now_unix_ms: u64,
) -> Option<Vec<Asked>> {
    let ask = json!({"op": "kept", "person": scope(person)?.as_str(), "max_bytes": 16_384});
    let answer = store.answer(ask.to_string().as_bytes(), now_unix_ms);
    let answer: Value = serde_json::from_str(&answer.line).ok()?;
    let all: Option<Vec<Asked>> = answer["entries"]
        .as_array()?
        .iter()
        .map(|one| Some(Asked::of_kept(one["id"].as_u64()?, one["text"].as_str()?)))
        .collect();
    let mut all = all?;
    all.retain(|one| one.holds(now_unix_ms));
    Some(all)
}

/// The page of it for the stream's opening (contract 0.263): what the lamp's owner asked, whose name
/// is `owner`, and what the room did, each line with whose it is. Their name is left out, as on
/// every page ([`crate::pages::without`]). None when the store couldn't read one of them: without
/// it, somebody's wish would seem taken back.
pub fn page(
    store: &mut (impl Memory + ?Sized),
    owner: Option<&str>,
    now_unix_ms: u64,
) -> Option<Answer> {
    let theirs = match owner {
        Some(name) => list(store, Some(&known::person_id(name)), now_unix_ms)?,
        None => Vec::new(),
    };
    let rooms = list(store, None, now_unix_ms)?;
    let ends = theirs.iter().chain(&rooms);
    let until_unix_ms = ends.filter_map(|one| one.until_unix_ms).min();
    let line = |by: &str, one: Asked| format!("- {by}: {}\n", one.text);
    let theirs = theirs
        .into_iter()
        .map(|one| line("the person you live with", one));
    let rooms = rooms.into_iter().map(|one| line("somebody here", one));
    let text: String = theirs.chain(rooms).collect();
    let text = owner.map_or_else(|| text.clone(), |name| crate::pages::without(&text, name));
    Some(Answer {
        page: Page::Asked.name().to_owned(),
        day: None,
        text: newest(&text),
        until_unix_ms,
    })
}
