//! The parts of the world the talk goes by (contract 0.600), read on a thread of their own, so that nobody waits for one: `today` and `can` from the start, whoever
//! speaks from then on. What isn't here the talk asks of whoever has it, as while `pai-world` is away.
use pai_bus::{Bus, monotonic_us};
use pai_ipc::world_parts::Reader;
use pai_msgs::{WorldCan, WorldState, WorldToday};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};

/// Those read from the start.
const FIRST: [&str; 2] = [WorldToday::PART, WorldCan::PART];

/// How many names wait to be read too, at most: one more is asked for again with the next line.
const NAMES: usize = 16;

#[derive(Default)]
struct Had {
    /// When the world's word is over.
    until_us: u64,
    parts: BTreeMap<String, Value>,
}

/// Its thread ends with it.
pub struct Parts {
    had: Arc<Mutex<Had>>,
    also: SyncSender<String>,
    /// Whether each was last taken from the world, for the journal.
    by_world: Mutex<BTreeMap<&'static str, bool>>,
}

impl Parts {
    pub fn begin(bus: &Bus, log: impl Fn(&str) + Send + 'static) -> io::Result<Self> {
        let source = crate::bus_door::SOURCE;
        let parts = Reader::open(bus, "mind_parts", source, &FIRST)?;
        let (had, (also, names)) = (Arc::default(), sync_channel(NAMES));
        let kept = Arc::clone(&had);
        std::thread::Builder::new()
            .name("mind-parts".into())
            .spawn(move || keeps(parts, &names, &kept, &log))?;
        Ok(Self {
            had,
            also,
            by_world: Mutex::default(),
        })
    }

    /// The part `name`; none where the world can't say it now. That it names no such part is no word that nothing is known: `pai-world` may have
    /// just begun, and of somebody memory only tells whoever asks, as of one who may have set the lamp up, it never gets one.
    pub(crate) fn told<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let had = self.had.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(part) = had.parts.get(name) else {
            let _ = self.also.try_send(name.to_owned());
            return None;
        };
        if monotonic_us() >= had.until_us {
            return None;
        }
        <T as serde::Deserialize>::deserialize(part).ok()
    }

    /// Tells the journal once it is another that `what` is taken from: the world, or whoever has it.
    pub(crate) fn taken(&self, what: &'static str, by_world: bool) {
        let mut before = self.by_world.lock().unwrap_or_else(PoisonError::into_inner);
        if before.insert(what, by_world) != Some(by_world) {
            let from = if by_world {
                "the world"
            } else {
                "whoever has them"
            };
            eprintln!("pai-mind: {what} are taken from {from}");
        }
    }
}

fn keeps(mut parts: Reader, names: &Receiver<String>, had: &Mutex<Had>, log: &impl Fn(&str)) {
    let mut read = FIRST.map(str::to_owned).to_vec();
    let mut unanswered = None;
    loop {
        loop {
            match names.try_recv() {
                Ok(name) if read.contains(&name) => {}
                Ok(name) => match parts.also(&name) {
                    Ok(()) => read.push(name),
                    Err(error) => log(&format!("a part of the world: {error}")),
                },
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        match parts.hears() {
            Ok(true) => {}
            Ok(false) => continue,
            Err(error) => {
                log(&format!("the parts of the world: {error}"));
                std::thread::sleep(WorldState::EVERY);
                continue;
            }
        }
        if parts.unanswered() != unanswered.as_deref() {
            unanswered = parts.unanswered().map(str::to_owned);
            if let Some(why) = &unanswered {
                log(&format!("a part of the world wasn't given: {why}"));
            }
        }
        let mut had = had.lock().unwrap_or_else(PoisonError::into_inner);
        let lasts_us = u64::try_from(WorldState::LASTS.as_micros()).unwrap_or(u64::MAX);
        had.until_us = monotonic_us() + lasts_us;
        for name in &read {
            match parts.told(name) {
                Some(part) if had.parts.get(name) == Some(part) => {}
                Some(part) => {
                    had.parts.insert(name.clone(), part.clone());
                }
                None => {
                    had.parts.remove(name);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remembered::Remembered;
    use pai_msgs::{WorldKnown, WorldPart, WorldParts};
    use serde_json::json;
    use std::time::{Duration, Instant};

    const ANA: &str = "p-0123456789abcdef";
    const BEN: &str = "p-fedcba9876543210";

    /// What the world names is here soon after it is first asked for. Of one it names no part of it can't say, and with the world silent of nobody:
    /// then memory itself is asked.
    #[test]
    fn a_part_is_here_once_asked_for_and_goes_with_the_worlds_word() {
        let root = tempfile::Builder::new()
            .prefix("mph")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let parts = Parts::begin(&bus, |_| ()).unwrap();
        let (ana, ben) = (WorldKnown::part(ANA), WorldKnown::part(BEN));
        assert_eq!(parts.told::<WorldKnown>(&ana), None);
        let mut state = bus
            .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
            .unwrap();
        let topic = WorldPart::topic(&ana).unwrap();
        let mut known =
            (bus.publisher_declared(&topic, &WorldPart::declaration(), "world")).unwrap();
        let part = WorldPart {
            name: ana.clone(),
            run_us: 1,
            n: 1,
            forgot_us: None,
            body: json!({"about": "- likes tea"}),
        };
        let mut names = WorldParts {
            run_us: 1,
            forgot_us: None,
            n: BTreeMap::from([(ana.clone(), 1)]),
        };
        let began = Instant::now();
        let told = loop {
            known.publish_json(monotonic_us(), &part).unwrap();
            (state.publish_json(monotonic_us(), &json!({"parts": names}))).unwrap();
            if let Some(ana) = parts.told::<WorldKnown>(&ana) {
                break ana;
            }
            assert!(began.elapsed() < Duration::from_secs(10), "never here");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(told.about, "- likes tea");
        assert_eq!(parts.told::<WorldKnown>(&ben), None, "it names none");
        let had = |person| {
            let (had, all) = Remembered::by_world(&parts, person);
            all.then_some(had)
        };
        assert_eq!(had(Some(ANA)), None, "today isn't said");
        names.n.insert(WorldToday::PART.to_owned(), 1);
        let day = WorldPart {
            name: WorldToday::PART.to_owned(),
            body: json!({"day": "2026-12-31", "text": "- 08:00 rain", "days": [{"day": "2026-12-30", "text": "- sun"}]}),
            ..part
        };
        let topic = WorldPart::topic(WorldToday::PART).unwrap();
        let mut today =
            (bus.publisher_declared(&topic, &WorldPart::declaration(), "world")).unwrap();
        let ana_too = loop {
            today.publish_json(monotonic_us(), &day).unwrap();
            (state.publish_json(monotonic_us(), &json!({"parts": names}))).unwrap();
            if let Some(ana) = had(Some(ANA)) {
                break ana;
            }
            assert!(began.elapsed() < Duration::from_secs(10), "never here");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(ana_too.today.unwrap().text, "- 08:00 rain");
        assert_eq!(ana_too.week.unwrap().days.len(), 1);
        assert_eq!(ana_too.person.unwrap().about, "- likes tea");
        assert_eq!(had(Some(BEN)), None, "memory may know who that is");
        // Held against memory's own: the same, another, and nothing where one of the two doesn't say.
        let by_memory = |about: &str| Remembered {
            person: Some(pai_msgs::memory_told::MemoryOfPerson {
                about: about.into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let (world, _) = Remembered::by_world(&parts, Some(ANA));
        assert_eq!(world.same_person(&by_memory("- likes tea")), Some(true));
        assert_eq!(world.same_person(&by_memory("- likes coffee")), Some(false));
        assert_eq!(world.same_person(&Remembered::default()), None);
        assert!(had(None).is_some());
        std::thread::sleep(WorldState::LASTS + Duration::from_millis(100));
        assert_eq!(parts.told::<WorldKnown>(&ana), None, "the world is silent");
    }
}
