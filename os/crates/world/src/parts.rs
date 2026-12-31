//! What the lamp knows in parts, as `pai-world` says them (contract 0.600): each on a topic of its own when it changes and only
//! then, and `world/state` last, which names the number of each. Whoever began later or missed one asks for it (`world/ask`).
use pai_bus::service::Server;
use pai_bus::{Bus, Publisher};
use pai_msgs::{WorldAnswer, WorldAsk, WorldAsked, WorldHappened, WorldPart, WorldParts};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How long it waits for a question before it looks again, and after a door that failed.
const LOOKS_EVERY: Duration = Duration::from_secs(1);

/// All parts there are now. Shared with whoever answers for them.
#[derive(Clone, Debug)]
pub struct Parts(Arc<Mutex<Held>>);

#[derive(Debug)]
struct Held {
    run_us: u64,
    forgot_us: Option<u64>,
    now: BTreeMap<String, WorldPart>,
    /// The highest number of any that is gone, and not whose it was: a name is a person's, who may have been forgotten. What comes new
    /// begins above it, as a reader may still hold the old one of that name.
    gone_n: u64,
    /// Those that have changed, or were gone through for a forget, since they were last said.
    unsaid: Vec<String>,
    /// The last word on each that is gone: the bus keeps what was said on a topic last, and that was about somebody.
    over: Vec<WorldPart>,
    /// The persons' parts that an earlier start of this program left there, and none of this one has taken the place of.
    left: Vec<String>,
}

impl Parts {
    /// Of a `pai-world` that began at `run_us`.
    pub fn new(run_us: u64) -> Self {
        Self(Arc::new(Mutex::new(Held {
            run_us: run_us.max(1),
            forgot_us: None,
            now: BTreeMap::new(),
            gone_n: 0,
            unsaid: Vec::new(),
            over: Vec::new(),
            left: Vec::new(),
        })))
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The part `name` is `body` now, and `forgot_us` the newest forget that was carried out in it. Its number rises if that is
    /// another body than before. False if there is no such part or it is too long to be sent: then the one before stays as it is.
    pub fn is(&self, name: &str, body: Value, forgot_us: Option<u64>) -> bool {
        let held = &mut *self.held();
        let before = held.now.get(name);
        let same = before.is_some_and(|before| before.body == body);
        if same && before.is_some_and(|before| before.forgot_us >= forgot_us) {
            return true;
        }
        let part = WorldPart {
            name: name.to_owned(),
            run_us: held.run_us,
            n: before.map_or(held.gone_n, |before| before.n) + u64::from(!same),
            forgot_us: forgot_us.max(before.and_then(|before| before.forgot_us)),
            body,
        };
        if part.check().is_err() {
            return false;
        }
        held.now.insert(name.to_owned(), part);
        held.over.retain(|over| over.name != name);
        held.left.retain(|left| left != name);
        if !held.unsaid.iter().any(|unsaid| unsaid == name) {
            held.unsaid.push(name.to_owned());
        }
        true
    }

    /// What happened is a part, whole but for the picture, which is `raw`'s. Of a list too long for one message the oldest goes first, as from
    /// `world/state`: else its readers would keep the one before.
    pub fn happened(&self, mut list: WorldHappened) {
        list.picture = None;
        let forgot_us = list.forgot_us;
        while let Ok(body) = serde_json::to_value(&list) {
            if self.is("happened", body, forgot_us) || list.entries.is_empty() {
                return;
            }
            list.entries.remove(0);
        }
    }

    /// Persons' parts that the bus still keeps from an earlier start: whoever isn't known any more is taken out of theirs ([`Self::gone`]).
    pub fn left(&self, names: Vec<String>) {
        self.held().left = names;
    }

    /// There is no part `name` any more: somebody whom memory was told to forget. Its topic is said once more, empty.
    pub fn gone(&self, name: &str) {
        let held = &mut *self.held();
        let was = held.now.remove(name);
        let left = held.left.iter().any(|left| left == name);
        held.unsaid.retain(|unsaid| unsaid != name);
        held.left.retain(|left| left != name);
        if was.is_some() || left {
            held.gone_n = held.gone_n.max(was.map_or(0, |was| was.n)) + 1;
            held.over.push(WorldPart {
                name: name.to_owned(),
                run_us: held.run_us,
                n: held.gone_n,
                forgot_us: held.forgot_us,
                body: Value::Null,
            });
        }
    }

    /// The newest forget the world knows of. A part that wasn't gone through for it since is told to nobody.
    pub fn knows(&self, forgot_us: Option<u64>) {
        let held = &mut *self.held();
        held.forgot_us = held.forgot_us.max(forgot_us);
    }

    /// What is to be said now, before `world/state` names it.
    pub fn unsaid(&self) -> Vec<WorldPart> {
        let held = &mut *self.held();
        let names = std::mem::take(&mut held.unsaid);
        let over = std::mem::take(&mut held.over).into_iter();
        over.chain(names.iter().filter_map(|name| held.now.get(name).cloned()))
            .collect()
    }

    /// Which of each is so now, for `world/state`; none while there is no part.
    pub fn named(&self) -> Option<WorldParts> {
        let held = self.held();
        let n: BTreeMap<_, _> = (held.now.iter())
            .map(|(name, part)| (name.clone(), part.n))
            .collect();
        (!n.is_empty()).then(|| WorldParts {
            run_us: held.run_us,
            forgot_us: held.forgot_us,
            n,
        })
    }

    /// Of what is asked for, each that is another than the asker has.
    pub fn answer(&self, asked: &WorldAsked) -> WorldAnswer {
        let held = self.held();
        WorldAnswer::to(asked, |name| held.now.get(name))
    }

    /// Answers `world/ask` by `server` ([`asked_at`]) on a thread of its own, however busy the moment is.
    pub fn answers(&self, mut server: Server) -> io::Result<()> {
        let parts = self.clone();
        std::thread::Builder::new()
            .name("world ask".into())
            .spawn(move || {
                loop {
                    let request = match server.recv(LOOKS_EVERY) {
                        Ok(Some(request)) => request,
                        Ok(None) => continue,
                        Err(error) => {
                            eprintln!("pai-world: {}: {error}", WorldAsk::NAME);
                            std::thread::sleep(LOOKS_EVERY);
                            continue;
                        }
                    };
                    let answer = serde_json::from_value::<WorldAsked>(request.body.clone())
                        .map_err(|_| "no such question".to_owned())
                        .and_then(|asked| {
                            serde_json::to_value(parts.answer(&asked)).map_err(|e| e.to_string())
                        });
                    let _ = server.reply(request, answer);
                    // A retry reads anew: something may have been forgotten since.
                    server.forget_kept();
                }
            })?;
        Ok(())
    }
}

/// Where `world/ask` comes in, on `bus`: one on the host's clock, on a scene's desk too, as a call is over by that one.
pub fn asked_at(bus: &Bus, source: &str) -> io::Result<Server> {
    Server::bind_private(
        bus,
        WorldAsk::NAME,
        WorldAsk::STEM,
        source,
        WorldAsk::CALLERS,
    )
}

/// The topics the parts are said on, each opened as its part is first said.
#[derive(Default)]
pub struct Says(BTreeMap<String, Publisher>);

impl Says {
    /// Says `part`; `opened` is given each new topic's publisher.
    pub fn say(
        &mut self,
        bus: &Bus,
        source: &str,
        now_us: u64,
        part: &WorldPart,
        opened: impl FnOnce(&mut Publisher),
    ) -> io::Result<()> {
        let topic = WorldPart::topic(&part.name)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no such part"))?;
        let says = match self.0.entry(topic) {
            std::collections::btree_map::Entry::Occupied(says) => says.into_mut(),
            std::collections::btree_map::Entry::Vacant(free) => {
                let mut says =
                    bus.publisher_declared(free.key(), &WorldPart::declaration(), source)?;
                opened(&mut says);
                free.insert(says)
            }
        };
        says.publish_json(now_us, part).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{PartsHeld, WantedPart};
    use serde_json::json;

    fn n(part: &WorldPart) -> (&str, u64, Option<u64>) {
        (&part.name, part.n, part.forgot_us)
    }

    #[test]
    fn a_parts_number_rises_only_as_it_changes_and_it_is_said_only_then() {
        let parts = Parts::new(7);
        assert!(parts.named().is_none() && parts.unsaid().is_empty());
        assert!(parts.is("me", json!({}), None));
        assert_eq!(n(&parts.unsaid()[0]), ("me", 1, None));
        assert!(parts.is("me", json!({}), None));
        assert!(parts.unsaid().is_empty(), "the same is no news");
        parts.is("me", json!({"language": {"language": "vi"}}), None);
        parts.is("me", json!({"language": {"language": "ja"}}), None);
        let said = parts.unsaid();
        assert_eq!((said.len(), said[0].n), (1, 3), "said once, as it is now");
        let named = parts.named().unwrap();
        named.check().unwrap();
        assert_eq!((named.run_us, named.n["me"]), (7, 3));
    }

    /// Behind a forget each part is said once more, with the same number where nothing in it was of that; until then its readers
    /// have none.
    #[test]
    fn a_forget_goes_through_every_part_and_none_is_told_before() {
        let (parts, mut reader) = (Parts::new(7), PartsHeld::default());
        let moment = |parts: &Parts, reader: &mut PartsHeld| {
            for part in parts.unsaid() {
                reader.part(part);
            }
            reader.world(parts.named(), 100);
        };
        parts.is("me", json!({"a": 1}), None);
        moment(&parts, &mut reader);
        assert_eq!(reader.told("me", 1), Some(&json!({"a": 1})));
        parts.knows(Some(50));
        moment(&parts, &mut reader);
        assert_eq!(reader.told("me", 1), None, "not gone through yet");
        parts.is("me", json!({"a": 1}), Some(50));
        let again = parts.unsaid();
        assert_eq!(n(&again[0]), ("me", 1, Some(50)));
        reader.part(again[0].clone());
        assert_eq!(reader.told("me", 1), Some(&json!({"a": 1})));
    }

    #[test]
    fn what_is_no_part_or_too_long_leaves_the_one_before() {
        let parts = Parts::new(7);
        assert!(!parts.is("you", json!({}), None));
        assert!(parts.is("today", json!("short"), None));
        parts.unsaid();
        assert!(!parts.is("today", json!("x".repeat(pai_bus::MOST_BYTES)), None));
        assert!(parts.unsaid().is_empty());
        let asked = WorldAsked {
            parts: vec![WantedPart {
                name: "today".into(),
                held: None,
            }],
        };
        assert_eq!(parts.answer(&asked).parts[0].body, json!("short"));
        parts.gone("today");
        assert_eq!(parts.answer(&asked).nothing_new, ["today"]);
        assert!(parts.named().is_none());
        // Its topic is emptied, as the bus keeps the last word of one.
        let over = parts.unsaid();
        assert!(over.len() == 1 && over[0].body.is_null() && over[0].n == 2);
        assert!(parts.unsaid().is_empty());
        // A reader may still hold number 1 of it, and this is another.
        parts.is("today", json!("another day"), None);
        assert_eq!(parts.unsaid()[0].n, 3);
    }

    /// The list is said as it changes, and a new picture is no change of it. One too long for a message says the newest all the same.
    #[test]
    fn what_happened_is_a_part_however_long() {
        let parts = Parts::new(7);
        let entry = |n: u64, words: usize| json!({"n": n, "kind": "found", "at_us": n, "since_us": n, "found": {"what": "x".repeat(words), "thing": true}});
        let list = |entries: Vec<Value>, picture: u64| -> WorldHappened {
            serde_json::from_value(
                json!({"n": 200, "entries": entries, "picture": {"at_us": picture}}),
            )
            .unwrap()
        };
        parts.happened(list(vec![entry(1, 9)], 5));
        assert_eq!(n(&parts.unsaid()[0]), ("happened", 1, None));
        parts.happened(list(vec![entry(1, 9)], 6));
        assert!(parts.unsaid().is_empty());
        parts.happened(list((1..=200).map(|n| entry(n, 480)).collect(), 6));
        let said = parts.unsaid();
        said[0].check().unwrap();
        let entries = said[0].body["entries"].as_array().unwrap();
        assert!(entries.len() < 200 && entries.last().unwrap()["n"] == 200);
    }

    /// Whoever began later asks, and is given each part that is another than they have; a program that reads none is given nothing.
    #[test]
    fn whoever_missed_a_part_asks_for_it_and_a_stranger_is_refused() {
        use pai_bus::service::{Caller, Client, Writer, call_id};
        // Root stands for the lamp's own users, as not every computer has those: what is tried is who of the list is let in.
        let allowed: Vec<Writer> = (WorldAsk::CALLERS.iter())
            .map(|one| Writer::new(one.unit, "root"))
            .collect();
        for (unit, may) in [("pai-mind.service", true), ("pai-apps.service", false)] {
            let root = (tempfile::Builder::new().prefix("wpa"))
                .tempdir_in("/tmp")
                .unwrap();
            let bus = Bus::new(root.path()).unwrap();
            let caller = Caller {
                pid: 1,
                uid: 0,
                unit: Some(unit.to_owned()),
            };
            let server = Server::bind_private_for_test(
                &bus,
                WorldAsk::NAME,
                WorldAsk::STEM,
                "world",
                &allowed,
                caller,
            );
            let parts = Parts::new(7);
            parts.is("me", json!({"a": 1}), None);
            parts.answers(server.unwrap()).unwrap();
            let mut later = PartsHeld::default();
            later.world(parts.named(), 100);
            let mut client =
                Client::new_private(&bus, WorldAsk::NAME, WorldAsk::STEM, "later").unwrap();
            let mut ask = |held: &PartsHeld| {
                let asked = serde_json::to_value(held.wanted(|_| true)).unwrap();
                client.call(
                    &call_id("later"),
                    &asked,
                    Duration::from_secs(if may { 10 } else { 1 }),
                )
            };
            let answer = ask(&later);
            assert_eq!(answer.is_ok(), may, "{unit}: {answer:?}");
            let Ok(answer) = answer else { continue };
            for part in serde_json::from_value::<WorldAnswer>(answer).unwrap().parts {
                later.part(part);
            }
            assert_eq!(later.told("me", 1), Some(&json!({"a": 1})));
            assert!(later.wanted(|_| true).parts.is_empty());
        }
    }
}
