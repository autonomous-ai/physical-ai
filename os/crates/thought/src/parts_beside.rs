//! Whom the lamp knows and its last earlier day, by the parts of the world (`known/<id>` and `today`, contract 0.609) beside what the thinking asks memory for itself
//! (#13331, 31 December). Memory's own answers decide for this one train. What stands otherwise is written by its field, never with a name or a word.
use pai_bus::Bus;
use pai_ipc::world_parts::Reader;
use pai_msgs::memory_page::One;
use pai_msgs::{
    MemoryOfPerson, SkillListed, SkillNow, WorldCan, WorldKnown, WorldState, WorldToday,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Default)]
struct Shared {
    /// Whom to read of: everybody who has been in view.
    wanted: BTreeSet<String>,
    /// The parts as the world names them now.
    told: BTreeMap<String, Value>,
}

/// The parts, read on a thread of their own: asking for one that was missed waits for the answer.
pub struct Parts {
    shared: Arc<Mutex<Shared>>,
    /// The thread ends with it.
    _goes_on: Arc<()>,
}

impl Parts {
    pub fn read(bus: &Bus, reader: &str, source: &str, log: fn(&str)) -> std::io::Result<Self> {
        let mut parts = Reader::open(bus, reader, source, &[WorldToday::PART, WorldCan::PART])?;
        let (shared, goes_on) = (Arc::new(Mutex::new(Shared::default())), Arc::new(()));
        let (held, here) = (Arc::clone(&shared), Arc::downgrade(&goes_on));
        std::thread::Builder::new()
            .name(reader.to_owned())
            .spawn(move || {
                let mut unasked = None;
                while here.strong_count() > 0 {
                    let wanted = lock(&held).wanted.clone();
                    let names: Vec<String> = [WorldToday::PART, WorldCan::PART]
                        .into_iter()
                        .map(str::to_owned)
                        .chain(wanted.iter().map(|id| WorldKnown::part(id)))
                        .collect();
                    let read = (names.iter().try_for_each(|name| parts.also(name)))
                        .and_then(|()| parts.hears());
                    let why = match read {
                        Ok(_) => parts.unanswered().map(str::to_owned),
                        Err(error) => {
                            std::thread::sleep(WorldState::EVERY);
                            Some(error.to_string())
                        }
                    };
                    if why != unasked {
                        if let Some(why) = &why {
                            log(&format!("parts beside: {why}"));
                        }
                        unasked = why;
                    }
                    lock(&held).told = (names.into_iter())
                        .filter_map(|name| Some((name.clone(), parts.told(&name)?.clone())))
                        .collect();
                }
            })?;
        Ok(Self {
            shared,
            _goes_on: goes_on,
        })
    }

    /// Reads of `ids` as well from now on.
    pub fn of(&self, ids: &[String]) {
        let mut shared = lock(&self.shared);
        for id in ids {
            if !shared.wanted.contains(id) {
                shared.wanted.insert(id.clone());
            }
        }
    }

    pub fn told(&self, part: &str) -> Option<Value> {
        lock(&self.shared).told.get(part).cloned()
    }
}

fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What is held of the people in view, field by field: by memory's own word of each and by the world's part of each. Of somebody memory has nothing of, both have none.
pub fn people(
    all: &[(Option<MemoryOfPerson>, Option<Value>)],
) -> Vec<(&'static str, Value, Value)> {
    const FIELDS: [(&str, &str); 7] = [
        ("known: name", "name"),
        ("known: owner", "owner"),
        ("known: may have set up", "may_have_set_up"),
        ("known: about", "about"),
        ("known: week", "week"),
        ("known: last lines", "last"),
        ("known: asked", "asked"),
    ];
    let of = |known: WorldKnown| serde_json::to_value(known).unwrap_or_default();
    let topic: Vec<Value> = (all.iter())
        .map(|(memory, _)| {
            memory
                .clone()
                .map_or(Value::Null, |of_them| of(of_them.into()))
        })
        .collect();
    let world: Vec<Value> = (all.iter())
        .map(|(_, part)| part.clone().unwrap_or_default())
        .collect();
    (FIELDS.iter())
        .map(|(fact, field)| {
            // Of nobody in view, or of those whom nobody knows, nothing is said: that isn't "the same by both".
            let each = |all: &[Value]| {
                let each: Vec<Value> = all.iter().map(|one| one[*field].clone()).collect();
                match each.iter().all(Value::is_null) {
                    true => Value::Null,
                    false => Value::Array(each),
                }
            };
            (*fact, each(&topic), each(&world))
        })
        .collect()
}

/// What it can do and how each of that stands now: by the skills' own list and by the world's `can` and `signals.now.skills`. None before the skills have answered.
pub fn skills(
    listed: &[SkillListed],
    can: Option<Value>,
    world: &Value,
) -> Vec<(&'static str, Value, Value)> {
    if listed.is_empty() {
        return Vec::new();
    }
    let of = |it: serde_json::Result<Value>| it.unwrap_or_default();
    let stand = world["signals"]["now"]["skills"].clone();
    vec![
        (
            "skills: what it can do",
            of(serde_json::to_value(WorldCan::of(listed))),
            can.unwrap_or_default(),
        ),
        (
            "skills: how they stand",
            of(serde_json::to_value(SkillNow::of(listed))),
            stand,
        ),
    ]
}

/// All that anybody asked of the lamp and that stands: by memory's two lists, and by `today` and everybody's `known`. Each with whose it is, as one person's is told to nobody
/// else (Reviewer 5 on #13331), when it was asked and when it ends. `theirs` is the list of the person it lives with and of the room. On `everybodys` those stand once more,
/// without an id and without the words of what is between the two of them: there only the others' count.
pub fn wishes(
    theirs: &[One],
    everybodys: &[One],
    today: Option<&Value>,
    known: &[(String, Value)],
) -> (Value, Value) {
    let others = everybodys.iter().filter(|one| one.person.is_some());
    let own: BTreeSet<String> = (theirs.iter().chain(others))
        .map(|one| {
            let what = [
                json!(one.text),
                json!(one.at_unix_ms),
                json!(one.until_unix_ms),
            ];
            json!([one.person, what, one.secret, one.when]).to_string()
        })
        .collect();
    let parts = (known.iter()).map(|(id, part)| (Some(id.as_str()), part));
    let world: BTreeSet<String> = (today.map(|today| (None, today)).into_iter().chain(parts))
        .filter_map(|(id, part)| Some((id, part["asked"].as_array()?)))
        .flat_map(|(id, all)| all.iter().map(move |one| (id, one)))
        .map(|(id, one)| {
            let what = [&one["text"], &one["at_unix_ms"], &one["until_unix_ms"]];
            json!([id, what, one["secret"] == true, one["when"]]).to_string()
        })
        .collect();
    let of = |all: BTreeSet<String>| match all.is_empty() {
        true => Value::Null,
        false => json!(all),
    };
    (of(own), of(world))
}

/// Whom the world has a part of now, by memory's id.
pub fn all_known(world: &Value) -> Vec<String> {
    let names = world["parts"]["n"].as_object().into_iter().flatten();
    names
        .filter_map(|(name, _)| name.strip_prefix(pai_msgs::WorldPart::KNOWN))
        .map(str::to_owned)
        .collect()
}

/// Its last earlier day with a page: as memory's page of it has it, and as `today` has it.
pub fn earlier_day(page: Option<&(String, String)>, today: Option<&Value>) -> (Value, Value) {
    let day = |day: &str, text: &str| json!([day, text.trim()]);
    // With none in the week, the newest before it.
    let newest = |today: &Value| {
        let days = today["days"]
            .as_array()
            .and_then(|days| days.last().cloned());
        days.or_else(|| Some(today["earlier"].clone()))
    };
    let last = (today.and_then(newest))
        .and_then(|last| Some(day(last["day"].as_str()?, last["text"].as_str()?)));
    let page = page.filter(|(_, text)| !text.trim().is_empty());
    (
        page.map_or(Value::Null, |(of, text)| day(of, text)),
        last.unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ana() -> MemoryOfPerson {
        serde_json::from_value(json!({"name": "Ana", "owner": true, "about": "- Likes tea.", "asked": [], "forgot": "a1"})).unwrap()
    }

    /// The same person by both is the same in every field, memory's mark left out. Another word is another in its own field alone.
    #[test]
    fn whom_it_knows_is_held_field_by_field() {
        let part = serde_json::to_value(WorldKnown::from(ana())).unwrap();
        let mut other = part.clone();
        other["about"] = json!("- Likes coffee.");
        for (by_world, differs) in [(part, vec![]), (other, vec!["known: about"])] {
            let held = people(&[(Some(ana()), Some(by_world)), (None, None)]);
            let parted: Vec<_> = held
                .iter()
                .filter(|(_, topic, world)| topic != world)
                .map(|(fact, ..)| *fact)
                .collect();
            assert_eq!(parted, differs);
        }
    }

    /// A wish is the same by both with whose it is, its words, when it was asked and when it ends, in whatever order they stand. The owner's, which everybody's list has
    /// once more without its words, counts once.
    #[test]
    fn what_was_asked_of_it_is_held_with_whose_it_is_and_when() {
        let one = |person: Option<&str>, text: &str, at: u64| -> One {
            serde_json::from_value(json!({"by": "Ana", "person": person, "text": text, "at_unix_ms": at, "secret": text.starts_with("mine")})).unwrap()
        };
        let theirs = [
            one(Some("p-1"), "mine: wake me", 3),
            one(None, "speak softly", 5),
        ];
        let everybodys = [
            one(None, "between the two of us", 3),
            one(None, "speak softly", 5),
            one(Some("p-2"), "no music", 7),
        ];
        let today = json!({"asked": [{"id": 2, "text": "speak softly", "at_unix_ms": 5}]});
        let known = |whose: &str, at: u64| {
            let wake = json!({"asked": [{"id": 3, "text": "mine: wake me", "at_unix_ms": 3, "secret": true}]});
            let music = json!({"asked": [{"id": 1, "text": "no music", "at_unix_ms": at}]});
            [("p-1".to_owned(), wake), (whose.to_owned(), music)]
        };
        for (whose, at, same) in [("p-2", 7, true), ("p-2", 8, false), ("p-3", 7, false)] {
            let (own, world) = wishes(&theirs, &everybodys, Some(&today), &known(whose, at));
            assert_eq!(own == world, same, "{whose} {at}");
        }
        assert_eq!(wishes(&[], &[], None, &[]), (Value::Null, Value::Null));
        assert_eq!(
            all_known(&json!({"parts": {"n": {"me": 1, "known/p-1": 2}}})),
            ["p-1"]
        );
    }

    /// In an empty room, and with somebody neither knows, nothing is held: the count stays at 0.
    #[test]
    fn of_nobody_nothing_is_held() {
        for all in [vec![], vec![(None, None)]] {
            let held = people(&all);
            assert!(
                held.iter()
                    .all(|(_, own, world)| own.is_null() && world.is_null())
            );
        }
    }

    /// The skills' list and the world's two halves of it are the same, until one stands otherwise.
    #[test]
    fn its_skills_are_held_by_what_they_are_and_by_how_they_stand() {
        let listed: Vec<SkillListed> = serde_json::from_value(json!([{"skill": "water", "does": "Says to drink.", "when": "Nobody drank.", "did_ms": 5}])).unwrap();
        let can = serde_json::to_value(WorldCan::of(&listed)).unwrap();
        let world =
            |did_ms: u64| json!({"signals": {"now": {"skills": {"water": {"did_ms": did_ms}}}}});
        for (did_ms, differs) in [(5, vec![]), (6, vec!["skills: how they stand"])] {
            let held = skills(&listed, Some(can.clone()), &world(did_ms));
            let parted: Vec<_> = held
                .iter()
                .filter(|(_, own, by_world)| own != by_world)
                .map(|(fact, ..)| *fact)
                .collect();
            assert_eq!(parted, differs);
        }
        assert!(skills(&[], None, &Value::Null).is_empty());
    }

    #[test]
    fn the_last_earlier_day_is_the_newest_with_a_page() {
        let today = json!({"day": "2026-12-31", "text": "", "days": [{"day": "2026-12-28", "text": "Old."}, {"day": "2026-12-30", "text": "Rain.\n"}]});
        let page = ("2026-12-30".to_owned(), "Rain.".to_owned());
        let (own, world) = earlier_day(Some(&page), Some(&today));
        assert_eq!(own, world);
        assert_eq!(
            earlier_day(None, Some(&json!({"days": []}))),
            (Value::Null, Value::Null)
        );
    }
}
