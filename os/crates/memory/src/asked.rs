//! What a person asked of the lamp from then on (`pai_msgs::memory_asked`), in the store's scope
//! beside theirs ([`Person::rules`]): never recalled, never told to anyone else, and gone with a
//! forget of the person. What the voice kept there before Brain v3 is on the same list.
use crate::Person;
use crate::pages::without;
use crate::server::Memory;
use pai_msgs::known;
use pai_msgs::memory_asked::{Asked, KEEP, Keep, NO_START, TakeBack};
use pai_msgs::memory_page::{Answer, One, Page, newest};
use serde_json::{Value, json};
use std::collections::BTreeSet;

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
    let whose = scope(ask.person.as_deref())?;
    let mut line = json!({"op": KEEP, "person": whose.as_str(),
        "at_unix_ms": ask.at_unix_ms, "text": ask.kept()});
    if let Some(old) = &ask.takes {
        let whose = scope(old.person.as_deref())?;
        line["takes"] = json!({"person": whose.as_str(), "id": old.id});
    }
    Some(line)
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
/// its newest 16 KiB. Everybody's talk is told the room's, so what is between the lamp and whoever
/// asked it is there without its words ([`Asked::for_others`]).
pub fn list(
    store: &mut (impl Memory + ?Sized),
    person: Option<&str>,
    now_unix_ms: u64,
) -> Option<Vec<Asked>> {
    let told = match person {
        Some(_) => Asked::of_kept,
        None => Asked::for_others,
    };
    let all = kept(store, person, now_unix_ms, told)?;
    Some(all.into_iter().map(|(_, one)| one).collect())
}

/// How many of the room's wishes hold and whether anybody's keeps the body from starting at a noise
/// (`memory/rules`), and when one of them next ends by the clock alone; none when the store couldn't read
/// them. The rest of that topic is for released programs, and says nothing.
pub(crate) fn rules(
    store: &mut (impl Memory + ?Sized),
    now_unix_ms: u64,
) -> Option<(pai_msgs::Rules, Option<u64>)> {
    let all = kept(store, None, now_unix_ms, Asked::for_others)?;
    let marked = store.asked_with(NO_START).ok()?;
    let marked = (marked.iter()).map(|(id, text)| Asked::of_kept(*id, text));
    // One that waits for something is to be done once, then: it says nothing of how the body is.
    let still: Vec<_> = marked
        .filter(|one| one.no_start && one.when.is_none() && one.holds(now_unix_ms))
        .collect();
    let ends = all.iter().map(|(_, one)| one).chain(&still);
    let ends = ends.filter_map(|one| one.until_unix_ms).min();
    let rules = pai_msgs::Rules {
        person: Person::EVERYONE.to_owned(),
        quiet: false,
        quiet_mornings: false,
        rules: u32::try_from(all.len()).unwrap_or(u32::MAX),
        hello: pai_msgs::Unprompted::default(),
        news: pai_msgs::Unprompted::default(),
        keep_light_on: false,
        no_start: !still.is_empty(),
    };
    Some((rules, ends))
}

/// How a kept line is read: whole ([`Asked::of_kept`]), or as others may be told it.
type Told = fn(u64, &str) -> Asked;

/// [`list`] as `told` reads each, with when it was asked before it.
fn kept(
    store: &mut (impl Memory + ?Sized),
    person: Option<&str>,
    now_unix_ms: u64,
    told: Told,
) -> Option<Vec<(u64, Asked)>> {
    kept_in(store, scope(person)?.as_str(), now_unix_ms, told)
}

/// [`kept`] of the scope `rules` ([`Person::rules`]).
fn kept_in(
    store: &mut (impl Memory + ?Sized),
    rules: &str,
    now_unix_ms: u64,
    told: Told,
) -> Option<Vec<(u64, Asked)>> {
    let ask = json!({"op": "kept", "person": rules, "max_bytes": 16_384});
    let answer = store.answer(ask.to_string().as_bytes(), now_unix_ms);
    let answer: Value = serde_json::from_str(&answer.line).ok()?;
    let one = |one: &Value| {
        let asked = told(one["id"].as_u64()?, one["text"].as_str()?);
        let at_unix_ms = one["at_unix_ms"].as_u64()?;
        let at = Some(at_unix_ms);
        Some((
            at_unix_ms,
            Asked {
                at_unix_ms: at,
                ..asked
            },
        ))
    };
    let all: Option<Vec<_>> = answer["entries"].as_array()?.iter().map(one).collect();
    let mut all = all?;
    all.retain(|(_, one)| one.holds(now_unix_ms));
    Some(all)
}

/// The page of it for the stream's opening (contract 0.263): what the lamp's `owner` asked, known by
/// the typed name or by their own word ([`crate::told::owner_of`]), and what the room did, each line
/// with whose it is. Their name is left out, as on every page ([`crate::pages::without`]), and so are the
/// words of what is between the two of them: they are beside the line, for a moment with them alone. None when
/// the store couldn't read one of them: without it, somebody's wish would seem taken back.
pub fn page(
    store: &mut (impl Memory + ?Sized),
    owner: Option<&crate::told::Owner>,
    now_unix_ms: u64,
) -> Option<Answer> {
    let mut theirs = Vec::new();
    for id in owner.map(owners_ids).unwrap_or_default() {
        let kept = kept(store, Some(&id), now_unix_ms, Asked::of_kept)?;
        theirs.extend(kept.into_iter().map(|one| (id.clone(), one)));
    }
    theirs.sort_by_key(|(_, (at_unix_ms, _))| *at_unix_ms);
    let theirs = (theirs.into_iter()).map(|(id, one)| (OWNER.to_owned(), Some(id), one));
    let rooms = kept(store, None, now_unix_ms, Asked::for_others)?;
    let rooms = (rooms.into_iter()).map(|one| ("somebody here".to_owned(), None, one));
    let lines = theirs.chain(rooms).collect();
    Some(written(&Page::Asked, lines, name_of(owner)))
}

/// The ids an owner's wishes stand under: theirs, and the one their name gives, for what they asked
/// before the eyes knew their face.
fn owners_ids((id, name): &crate::told::Owner) -> BTreeSet<String> {
    let by_name = name.as_deref().map(known::person_id);
    by_name.into_iter().chain([id.clone()]).collect()
}

fn name_of(owner: Option<&crate::told::Owner>) -> Option<&str> {
    owner.and_then(|(_, name)| name.as_deref())
}

/// Whose the owner's lines are, on every page.
const OWNER: &str = "the person you live with";

/// Everybody's lists there are, the room's among them.
fn scopes(store: &mut (impl Memory + ?Sized), now_unix_ms: u64) -> Option<Vec<String>> {
    let status = store.answer(br#"{"op":"status"}"#, now_unix_ms);
    let status: Value = serde_json::from_str(&status.line).ok()?;
    let people = status["people"].as_array()?.iter();
    let scopes = people.filter_map(|one| one["person"].as_str());
    let scopes = scopes.filter(|scope| Person::is_rules(scope));
    Some(scopes.map(str::to_owned).collect())
}

/// The page of everybody's, for a moment with nobody there (contract 0.263): each line with whose it is,
/// the owner's without their name as on [`page`], and the others' by the name the eyes have for them.
/// What is between the lamp and one of them stands there without its words.
/// None when the store couldn't read one of them.
pub fn page_of_all(
    store: &mut (impl Memory + ?Sized),
    owner: Option<&crate::told::Owner>,
    names: &crate::told::Names,
    now_unix_ms: u64,
) -> Option<Answer> {
    let scopes = scopes(store, now_unix_ms)?;
    let own = owner.map(owners_ids).unwrap_or_default();
    let mut lines = Vec::new();
    for rules in &scopes {
        let id = rules.replacen("r-", "p-", 1);
        let whose: &str = match names.get(&id) {
            _ if own.contains(&id) => OWNER,
            Some(name) => name,
            None if rules == "r-everyone" => "somebody you couldn't tell",
            None => "somebody you have no name for",
        };
        let person = (whose != OWNER && rules != "r-everyone").then_some(id.clone());
        // Beside its line each has its own words and what it waits for, for a moment with them alone.
        let told = match person {
            Some(_) => Asked::of_kept,
            None => Asked::for_others,
        };
        let theirs = kept_in(store, rules, now_unix_ms, told)?;
        let theirs = theirs.into_iter();
        lines.extend(theirs.map(|one| (whose.to_owned(), person.clone(), one)));
    }
    Some(written(&Page::AskedByAll, lines, name_of(owner)))
}

/// `page` of `lines`, each with whose it is and memory's id for them, without the name of `owner`.
fn written(
    page: &Page,
    lines: Vec<(String, Option<String>, (u64, Asked))>,
    owner: Option<&str>,
) -> Answer {
    let (mut text, mut each) = (String::new(), Vec::new());
    for (by, person, (at_unix_ms, one)) in lines {
        let line = One {
            by,
            person,
            text: match owner {
                Some(name) => without(&one.text, name),
                None => one.text,
            },
            at_unix_ms,
            until_unix_ms: one.until_unix_ms,
            secret: one.secret,
            id: one.when.as_ref().map(|_| one.id),
            when: match (one.when, owner) {
                (Some(when), Some(name)) => Some(without(&when, name)),
                (when, _) => when,
            },
        };
        text.push_str(&line.line());
        each.push(line);
    }
    let text = newest(&text);
    each.retain(|one| text.contains(&one.line()));
    Answer {
        page: page.name().to_owned(),
        day: None,
        text,
        each,
    }
}
