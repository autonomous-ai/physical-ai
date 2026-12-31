//! `world/state` in parts (contract 0.600). What `pai-world` knows lies in some parts that hardly ever change and some that do all the time, each a
//! topic of its own, said only when it changes. `world/state` goes out last and names the number of each. So eight messages are one moment, though the
//! bus promises no order between two topics, and whoever began later or missed one asks for it (`world/ask`).
//!
//! Every reader goes by [`PartsHeld`]: it hands a part out only as `world/state` names it now, and else none, never an old one.
use crate::{Invalid, PEOPLE_TOPICS, invalid, known::is_person_id, person_topic};
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// What `world/state` says of its parts: which of each is so now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldParts {
    /// When this `pai-world` began. Begun anew it counts from 1 again, and 3 of today isn't 3 of before.
    pub run_us: u64,
    /// The newest forget it knows of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
    /// Each part that there is, by its name, with its number.
    pub n: BTreeMap<String, u64>,
}

impl WorldParts {
    pub fn check(&self) -> Result<(), Invalid> {
        if self.run_us == 0 || self.n.values().any(|n| *n == 0) {
            return invalid("run_us and each part's number count from 1".into());
        }
        match self.n.keys().find(|name| !WorldPart::is_name(name)) {
            Some(name) => invalid(format!("{name:?} is no part")),
            None => Ok(()),
        }
    }
}

/// One part, whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldPart {
    pub name: String,
    pub run_us: u64,
    /// It rises when the part changes, and only then.
    pub n: u64,
    /// The newest forget that had been carried out in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
    pub body: Value,
}

impl WorldPart {
    pub const TYPE: &str = "pai_msgs/WorldPart";
    pub const VERSION: u32 = 1;
    /// `pai-world` alone. What stands in a part a mind takes for true, so its reader takes it from nobody else.
    pub const WRITERS: &[Writer] = &[Writer::new("pai-world.service", "pai")];
    /// Every part is a topic below this one, and none of them leaves the lamp.
    pub const TOPICS: &str = "world/part";
    /// Those there is one of. Whom it knows is `known/<id>` ([`Self::KNOWN`]).
    pub const NAMES: [&str; 6] = ["me", "can", "today", "room", "happened", "apps"];
    /// In front of a person's id: `people` are those in view, in `world/state`.
    pub const KNOWN: &str = "known/";
    /// The most bytes of one, as JSON: what a message of the bus takes, less its header. A longer one isn't sent at all.
    pub const BYTES_MOST: usize = pai_bus::MOST_BYTES - 2_000;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn is_name(name: &str) -> bool {
        Self::NAMES.contains(&name) || name.strip_prefix(Self::KNOWN).is_some_and(is_person_id)
    }

    /// The topic the part `name` is said on; none if there is no such part.
    pub fn topic(name: &str) -> Option<String> {
        if Self::NAMES.contains(&name) {
            return Some(format!("{}/{name}", Self::TOPICS));
        }
        let person = person_topic(name.strip_prefix(Self::KNOWN)?)?;
        let person = person.strip_prefix(PEOPLE_TOPICS)?;
        Some(format!("{}/known{person}", Self::TOPICS))
    }

    /// Whether `topic` is a part's, or anything else at or below [`Self::TOPICS`].
    pub fn is_topic(topic: &str) -> bool {
        (topic.strip_prefix(Self::TOPICS))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    fn bytes(&self) -> usize {
        serde_json::to_vec(self).map_or(usize::MAX, |json| json.len())
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if !Self::is_name(&self.name) {
            return invalid(format!("{:?} is no part", self.name));
        }
        if self.run_us == 0 || self.n == 0 {
            return invalid("run_us and n count from 1".into());
        }
        let bytes = self.bytes();
        if bytes > Self::BYTES_MOST {
            return invalid(format!(
                "{}: {bytes} bytes, and the bus takes {}",
                self.name,
                Self::BYTES_MOST
            ));
        }
        Ok(())
    }
}

/// `world/ask`, a private call: the parts one hasn't got as `world/state` names them.
pub struct WorldAsk;

impl WorldAsk {
    pub const NAME: &str = "world/ask";
    pub const STEM: &str = "pai_msgs/WorldAsk";
    pub const SERVER: &[Writer] = WorldPart::WRITERS;
    /// Who may ask: each program that reads a part, and nobody else.
    pub const CALLERS: &[Writer] = &[
        Writer::new("pai-thought.service", "root"),
        Writer::new("pai-mind.service", "pai"),
        Writer::new("pai-hear.service", "pai"),
        Writer::new("pai-skills.service", "pai"),
        Writer::new("pai-expression.service", "pai"),
        Writer::new("pai-act.service", "pai"),
        Writer::new("pai-body.service", "pai"),
        Writer::new("pai-control.service", "pai"),
    ];
}

/// A part that is wanted, and what one holds of it, if anything.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WantedPart {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<(u64, u64)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldAsked {
    pub parts: Vec<WantedPart>,
}

/// The answer. What is wanted and stands in neither list didn't fit any more, and is asked for once more.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldAnswer {
    pub parts: Vec<WorldPart>,
    /// Held as it is now, or there is no such part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nothing_new: Vec<String>,
}

impl WorldAnswer {
    /// The server's half: what it answers, from the parts it has.
    pub fn to<'a>(asked: &WorldAsked, has: impl Fn(&str) -> Option<&'a WorldPart>) -> Self {
        let mut answer = Self::default();
        let mut bytes = 0;
        for wanted in &asked.parts {
            match has(&wanted.name) {
                Some(part) if wanted.held != Some((part.run_us, part.n)) => {
                    // The first always, as a part that fits a message fits an answer with nothing else in it.
                    bytes += part.bytes();
                    if bytes <= WorldPart::BYTES_MOST || answer.parts.is_empty() {
                        answer.parts.push(part.clone());
                    }
                }
                _ => answer.nothing_new.push(wanted.name.clone()),
            }
        }
        answer
    }
}

/// The parts a program holds, and the one place that says whether one may be told.
#[derive(Debug, Default)]
pub struct PartsHeld {
    now: Option<(WorldParts, u64)>,
    /// The one `world/state` names and, once it has come, the one it will name next: until then what it was is still so.
    held: BTreeMap<String, Vec<WorldPart>>,
    /// The newest forget that this `pai-world` has told of, by its word or by any part: what is from before it is told no more, in no part.
    forgot_us: Option<u64>,
}

impl PartsHeld {
    /// `world/state` came, and holds until `until_us`. Without `parts` it is from a `pai-world` that has none.
    pub fn world(&mut self, parts: Option<WorldParts>, until_us: u64) {
        let Some(parts) = parts.filter(|parts| parts.check().is_ok()) else {
            *self = Self::default();
            return;
        };
        let same = (self.now.as_ref()).is_some_and(|(now, _)| now.run_us == parts.run_us);
        self.forgot_us = parts.forgot_us.max(self.forgot_us.filter(|_| same));
        // What was forgotten isn't kept here either, nor somebody who isn't among them any more.
        self.held.retain(|name, some| {
            let named = parts.n.get(name).copied();
            some.retain(|part| part.run_us == parts.run_us && named.is_some_and(|n| part.n >= n));
            !some.is_empty()
        });
        self.now = Some((parts, until_us));
        self.forgets();
    }

    /// A part came, by its topic or as an answer.
    pub fn part(&mut self, part: WorldPart) {
        // The same number behind a later forget: it was gone through for that, and nothing in it was of it.
        let order = |part: &WorldPart| (part.run_us, part.n, part.forgot_us);
        let some = self.held.get(&part.name).map_or(&[][..], Vec::as_slice);
        if part.check().is_err() || some.iter().any(|one| order(one) >= order(&part)) {
            return;
        }
        let now = self.now.as_ref().map(|(now, _)| now);
        // Also by a `pai-world` begun anew, whose word is still to come; what one from before says is over.
        if now.is_some_and(|now| now.run_us <= part.run_us) {
            self.forgot_us = self.forgot_us.max(part.forgot_us);
        }
        let some = self.held.entry(part.name.clone()).or_default();
        some.retain(|one| now.is_some_and(|now| Self::is_so(now, one)));
        some.push(part);
        self.forgets();
    }

    /// Lets go of all that is from before the newest forget, whichever part has told of that.
    fn forgets(&mut self) {
        let (Some((now, _)), forgot_us) = (&self.now, self.forgot_us) else {
            return;
        };
        self.held.retain(|_, some| {
            some.retain(|part| part.run_us != now.run_us || part.forgot_us >= forgot_us);
            !some.is_empty()
        });
    }

    fn is_so(now: &WorldParts, part: &WorldPart) -> bool {
        part.run_us == now.run_us && now.n.get(&part.name) == Some(&part.n)
    }

    /// The part `name` as `world/state` names it at `now_us`. None while that is another one, or nobody says how the world stands.
    pub fn told(&self, name: &str, now_us: u64) -> Option<&Value> {
        let (now, until_us) = self.now.as_ref()?;
        let part = self.held.get(name)?;
        let part = part.iter().find(|part| Self::is_so(now, part))?;
        (now_us < *until_us).then_some(&part.body)
    }

    /// Whether `world/state` names the part `name` at `now_us`, held here or not. None while nobody says how the world stands.
    pub fn names(&self, name: &str, now_us: u64) -> Option<bool> {
        let (now, until_us) = self.now.as_ref()?;
        (now_us < *until_us).then(|| now.n.contains_key(name))
    }

    /// What to ask for, of the parts that `reads` names: each that `world/state` has another of.
    pub fn wanted(&self, reads: impl Fn(&str) -> bool) -> WorldAsked {
        let Some((now, _)) = &self.now else {
            return WorldAsked::default();
        };
        let parts = now.n.keys().filter(|name| reads(name));
        let parts = parts.filter_map(|name| {
            let held = self.held.get(name).map_or(&[][..], Vec::as_slice);
            (!held.iter().any(|part| Self::is_so(now, part))).then(|| WantedPart {
                name: name.clone(),
                held: held.last().map(|part| (part.run_us, part.n)),
            })
        });
        WorldAsked {
            parts: parts.collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const BEN: &str = "known/p-0123456789abcdef";

    fn part(name: &str, run_us: u64, n: u64, forgot_us: Option<u64>) -> WorldPart {
        WorldPart {
            name: name.into(),
            run_us,
            n,
            forgot_us,
            body: json!(format!("{name} {run_us}.{n}")),
        }
    }

    fn now(run_us: u64, forgot_us: Option<u64>, n: &[(&str, u64)]) -> Option<WorldParts> {
        Some(WorldParts {
            run_us,
            forgot_us,
            n: n.iter().map(|(name, n)| ((*name).to_owned(), *n)).collect(),
        })
    }

    fn names(asked: &WorldAsked) -> Vec<&str> {
        asked.parts.iter().map(|part| part.name.as_str()).collect()
    }

    #[test]
    fn a_part_is_told_only_as_the_world_names_it() {
        let mut held = PartsHeld::default();
        held.part(part("today", 5, 1, None));
        assert_eq!(held.told("today", 10), None, "nobody has said what is so");
        held.world(now(5, None, &[("me", 1), ("today", 1)]), 100);
        assert_eq!(held.told("today", 10), Some(&json!("today 5.1")));
        assert_eq!(names(&held.wanted(|_| true)), ["me"]);
        assert_eq!(names(&held.wanted(|name| name == "today")), [""; 0]);
        // The next one overtakes the word that names it: until then it is as it was. So with the one behind that.
        held.part(part("today", 5, 2, None));
        held.part(part("today", 5, 3, None));
        assert_eq!(held.told("today", 10), Some(&json!("today 5.1")));
        held.world(now(5, None, &[("me", 1), ("today", 3)]), 100);
        assert_eq!(held.told("today", 10), Some(&json!("today 5.3")));
        // It comes behind that word: in between there is none, and it is asked for.
        held.world(now(5, None, &[("me", 1), ("today", 4)]), 100);
        assert_eq!(held.told("today", 10), None);
        assert_eq!(names(&held.wanted(|_| true)), ["me", "today"]);
        held.part(part("today", 5, 4, None));
        assert_eq!(held.told("today", 10), Some(&json!("today 5.4")));
        // One that comes late is older than what it has.
        held.part(part("today", 5, 1, None));
        assert_eq!(held.told("today", 10), Some(&json!("today 5.4")));
        // Nobody says how the world stands any more.
        assert_eq!(held.told("today", 100), None);
        held.world(None, 200);
        assert_eq!(held.told("today", 150), None);
    }

    #[test]
    fn the_same_number_of_a_world_begun_anew_is_another() {
        let mut held = PartsHeld::default();
        held.world(now(5, None, &[("me", 3)]), 100);
        held.part(part("me", 5, 3, None));
        held.world(now(7, None, &[("me", 3)]), 100);
        assert_eq!(held.told("me", 10), None);
        assert_eq!(names(&held.wanted(|_| true)), ["me"]);
        held.part(part("me", 7, 3, None));
        assert_eq!(held.told("me", 10), Some(&json!("me 7.3")));
        // What the one before had sent comes too late.
        held.part(part("me", 5, 9, None));
        assert_eq!(held.told("me", 10), Some(&json!("me 7.3")));
    }

    #[test]
    fn what_is_forgotten_is_in_no_part_from_the_word_on() {
        let mut held = PartsHeld::default();
        held.world(now(5, None, &[(BEN, 1), ("today", 4)]), 100);
        held.part(part("today", 5, 4, None));
        held.part(part(BEN, 5, 1, None));
        // The forget is known, and the part as it is behind it still on its way.
        held.world(now(5, Some(50), &[("today", 5)]), 100);
        assert!(held.held.is_empty());
        assert_eq!((held.told("today", 60), held.told(BEN, 60)), (None, None));
        // One from before it isn't taken up again.
        held.part(part("today", 5, 5, None));
        assert!(held.held.is_empty());
        held.part(part("today", 5, 5, Some(50)));
        assert_eq!(held.told("today", 60), Some(&json!("today 5.5")));
        // Another part says it before the world does: from then on nothing from before it is told, in no part.
        held.part(part("room", 5, 1, Some(60)));
        assert_eq!(held.told("today", 60), None);
        assert_eq!(names(&held.wanted(|_| true)), ["today"]);
        // Gone through for it, with nothing of it in it: the same number.
        held.part(part("today", 5, 5, Some(60)));
        assert_eq!(held.told("today", 60), Some(&json!("today 5.5")));
        held.part(part("today", 5, 6, Some(70)));
        assert_eq!(held.told("today", 60), None);
        assert!(!format!("{held:?}").contains("5.5"));
        held.world(now(5, Some(70), &[("today", 6)]), 100);
        assert_eq!(held.told("today", 80), Some(&json!("today 5.6")));
        // One that has only changed leaves it as it was until then.
        held.part(part("today", 5, 7, Some(70)));
        assert_eq!(held.told("today", 80), Some(&json!("today 5.6")));
        // A `pai-world` begun anew knows of no forget: what it says is told all the same.
        held.part(part("today", 9, 1, None));
        assert_eq!(held.told("today", 80), Some(&json!("today 5.6")));
        held.world(now(9, None, &[("today", 1)]), 100);
        assert_eq!(held.told("today", 80), Some(&json!("today 9.1")));
        // One that does tells of it by its part already.
        held.part(part("today", 11, 1, Some(90)));
        assert_eq!(held.told("today", 95), None);
        held.world(now(11, Some(90), &[("today", 1)]), 100);
        assert_eq!(held.told("today", 95), Some(&json!("today 11.1")));
    }

    #[test]
    fn the_answer_has_what_is_new_as_much_as_fits() {
        let long = |name: &str| WorldPart {
            body: json!("x".repeat(WorldPart::BYTES_MOST - 200)),
            ..part(name, 5, 2, None)
        };
        let has = [part("me", 5, 1, None), long("today"), long("happened")];
        let find = |name: &str| has.iter().find(|part| part.name == name);
        let mut held = PartsHeld::default();
        held.world(now(5, None, &[("me", 1), ("today", 2), ("happened", 2)]), 9);
        held.part(part("me", 5, 1, None));
        // Asked until nothing is wanted, each comes once, and none is too long for the bus.
        let mut rounds = 0;
        while let asked = held.wanted(|_| true)
            && !asked.parts.is_empty()
        {
            let answer = WorldAnswer::to(&asked, find);
            assert!(serde_json::to_vec(&answer).unwrap().len() < pai_bus::MOST_BYTES);
            assert_eq!(answer.parts.len(), 1);
            answer.parts.into_iter().for_each(|part| held.part(part));
            rounds += 1;
        }
        assert_eq!(rounds, 2);
        let asked = WorldAsked {
            parts: vec![
                WantedPart {
                    name: "me".into(),
                    held: Some((5, 1)),
                },
                WantedPart {
                    name: "room".into(),
                    held: None,
                },
            ],
        };
        let answer = WorldAnswer::to(&asked, find);
        assert_eq!((answer.parts.len(), answer.nothing_new.len()), (0, 2));
    }

    /// A message longer than the bus takes isn't sent, and its reader would keep the old one without a word: so a part is held to that before.
    #[test]
    fn the_longest_part_goes_over_the_bus_and_a_longer_one_is_refused() {
        let root = std::env::temp_dir().join(format!("parts-{}", std::process::id()));
        let bus = pai_bus::Bus::new(&root).unwrap();
        let topic = WorldPart::topic(BEN).unwrap();
        let mut reads = bus
            .subscribe_typed(&topic, "test", WorldPart::TYPE)
            .unwrap();
        let mut writes = bus
            .publisher_declared(&topic, &WorldPart::declaration(), "lamp_world")
            .unwrap();
        let mut most = part(BEN, 5, 1, Some(u64::MAX));
        most.body = json!("");
        let room = WorldPart::BYTES_MOST - most.bytes();
        most.body = json!("x".repeat(room));
        assert_eq!(most.check(), Ok(()));
        writes.publish_json(1, &most).unwrap();
        let came = reads.recv(std::time::Duration::from_secs(5)).unwrap();
        assert_eq!(came.unwrap().parse::<WorldPart>().unwrap(), most);
        most.body = json!("x".repeat(room + 1));
        assert!(most.check().is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn each_part_has_a_topic_of_its_own_that_stays_on_the_lamp() {
        let names = WorldPart::NAMES.into_iter().chain([BEN]);
        for name in names {
            let topic = WorldPart::topic(name).unwrap();
            assert!(crate::stays_on_the_lamp(&topic), "{topic}");
        }
        for none in ["now", "raw", "known", "known/ben", "world/me", ""] {
            assert!(!WorldPart::is_name(none) && WorldPart::topic(none).is_none());
        }
        assert!(!crate::stays_on_the_lamp("world/parted"));
    }
}
