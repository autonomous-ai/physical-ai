//! What a person asked of the lamp from then on (`pai_msgs::memory_asked`), in the store's scope
//! beside theirs ([`Person::rules`]): never recalled, never told to anyone else, and gone with a
//! forget of the person. What the voice kept there before Brain v3 is on the same list.
use crate::Person;
use crate::pages::without;
use crate::server::Memory;
use pai_msgs::known;
use pai_msgs::memory_asked::{Asked, Keep, TakeBack};
use pai_msgs::memory_page::{Answer, Page, Timed, newest};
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
    Some(
        json!({"op": "remember", "person": scope.as_str(), "once": true,
        "at_unix_ms": ask.at_unix_ms, "text": ask.kept()}),
    )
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
    let all = kept(store, person, now_unix_ms)?;
    Some(all.into_iter().map(|(_, one)| one).collect())
}

/// How many of the room's wishes hold (`memory/rules`), and when one of them next ends by the clock alone;
/// none when the store couldn't read them. The rest of that topic is for released programs, and says nothing.
pub(crate) fn rules(
    store: &mut (impl Memory + ?Sized),
    now_unix_ms: u64,
) -> Option<(pai_msgs::Rules, Option<u64>)> {
    let all = kept(store, None, now_unix_ms)?;
    let ends = all.iter().filter_map(|(_, one)| one.until_unix_ms).min();
    let rules = pai_msgs::Rules {
        person: Person::EVERYONE.to_owned(),
        quiet: false,
        quiet_mornings: false,
        rules: u32::try_from(all.len()).unwrap_or(u32::MAX),
        hello: pai_msgs::Unprompted::default(),
        news: pai_msgs::Unprompted::default(),
        keep_light_on: false,
    };
    Some((rules, ends))
}

/// [`list`], each with when it was asked before it.
fn kept(
    store: &mut (impl Memory + ?Sized),
    person: Option<&str>,
    now_unix_ms: u64,
) -> Option<Vec<(u64, Asked)>> {
    kept_in(store, scope(person)?.as_str(), now_unix_ms)
}

/// [`kept`] of the scope `rules` ([`Person::rules`]).
fn kept_in(
    store: &mut (impl Memory + ?Sized),
    rules: &str,
    now_unix_ms: u64,
) -> Option<Vec<(u64, Asked)>> {
    let ask = json!({"op": "kept", "person": rules, "max_bytes": 16_384});
    let answer = store.answer(ask.to_string().as_bytes(), now_unix_ms);
    let answer: Value = serde_json::from_str(&answer.line).ok()?;
    let one = |one: &Value| {
        let asked = Asked::of_kept(one["id"].as_u64()?, one["text"].as_str()?);
        Some((one["at_unix_ms"].as_u64()?, asked))
    };
    let all: Option<Vec<_>> = answer["entries"].as_array()?.iter().map(one).collect();
    let mut all = all?;
    all.retain(|(_, one)| one.holds(now_unix_ms));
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
        Some(name) => kept(store, Some(&known::person_id(name)), now_unix_ms)?,
        None => Vec::new(),
    };
    let theirs = theirs.into_iter().map(|one| (OWNER.to_owned(), one));
    let rooms = kept(store, None, now_unix_ms)?;
    let rooms = (rooms.into_iter()).map(|one| ("somebody here".to_owned(), one));
    let lines = theirs.chain(rooms).collect();
    Some(written(&Page::Asked, lines, owner))
}

/// Whose the owner's lines are, on every page.
const OWNER: &str = "the person you live with";

/// The page of everybody's, for a moment with nobody there (contract 0.263): each line with whose it is,
/// the owner's without their name as on [`page`], and the others' by the name the eyes have for them.
/// None when the store couldn't read one of them.
pub fn page_of_all(
    store: &mut (impl Memory + ?Sized),
    owner: Option<&(String, Option<String>)>,
    names: &crate::told::Names,
    now_unix_ms: u64,
) -> Option<Answer> {
    let status = store.answer(br#"{"op":"status"}"#, now_unix_ms);
    let status: Value = serde_json::from_str(&status.line).ok()?;
    let people = status["people"].as_array()?.iter();
    let scopes = people.filter_map(|one| one["person"].as_str());
    let mut lines = Vec::new();
    for rules in scopes.filter(|scope| Person::is_rules(scope)) {
        let id = rules.replacen("r-", "p-", 1);
        // Asked before the eyes knew their face, the owner's stand under the id their name gives.
        let own = owner.is_some_and(|(kept, name)| {
            *kept == id || (name.as_deref()).is_some_and(|name| known::person_id(name) == id)
        });
        let whose: &str = match names.get(&id) {
            _ if own => OWNER,
            Some(name) => name,
            None if rules == "r-everyone" => "somebody you couldn't tell",
            None => "somebody you have no name for",
        };
        let theirs = kept_in(store, rules, now_unix_ms)?;
        lines.extend(theirs.into_iter().map(|one| (whose.to_owned(), one)));
    }
    let name = owner.and_then(|(_, name)| name.as_deref());
    Some(written(&Page::AskedByAll, lines, name))
}

/// `page` of `lines`, each with whose it is, without the name of `owner`.
fn written(page: &Page, lines: Vec<(String, (u64, Asked))>, owner: Option<&str>) -> Answer {
    let (mut text, mut timed) = (String::new(), Vec::new());
    for (by, (at_unix_ms, one)) in lines {
        let line = Timed {
            by,
            text: owner.map_or_else(|| one.text.clone(), |name| without(&one.text, name)),
            at_unix_ms,
            until_unix_ms: one.until_unix_ms.unwrap_or_default(),
        };
        text.push_str(&line.line());
        timed.extend(one.until_unix_ms.map(|_| line));
    }
    let text = newest(&text);
    timed.retain(|one| text.contains(&one.line()));
    Answer {
        page: page.name().to_owned(),
        day: None,
        text,
        timed,
    }
}
