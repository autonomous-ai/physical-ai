//! Memory's pages by the parts `today` and `known/<id>` of the world (contract 0.609), held against memory's own for one build: those still
//! decide, and the journal says of each time the talk took them whether both have the same. It never says what is on them, nor whose they are.
//! The skills go by `can` and `signals.now.skills` alone ([`Beside::skills`]): their own list is only the way back, while the world is silent.
use crate::acts::Listed;
use crate::remembered::Remembered;
use pai_bus::Bus;
use pai_ipc::world_parts::Reader;
use pai_msgs::{SkillNow, WorldCan, WorldKnown, WorldState, WorldToday};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// How many takes wait to be held against the parts, at most: one more is let go of. Nobody waits for it.
const TAKES: usize = 16;

/// What the talk took, and when.
struct Took {
    at: Instant,
    today: WorldToday,
    person: Option<(String, WorldKnown)>,
}

/// How each skill stands, as the world says it now.
type Stand = BTreeMap<String, SkillNow>;

impl Took {
    /// None while memory didn't answer: there is nothing to hold against.
    fn of(person: Option<&str>, had: &Remembered) -> Option<Self> {
        let today = WorldToday::of(had.today.clone()?, had.week.clone()?);
        let person = person.zip(had.person.clone());
        Some(Self {
            at: Instant::now(),
            today,
            person: person.map(|(id, page)| (id.to_owned(), page.into())),
        })
    }

    /// Each page by its name, and whether the parts have the same.
    fn held<'a>(&self, told: impl Fn(&str) -> Option<&'a Value>) -> Vec<(&'static str, bool)> {
        fn of<T: DeserializeOwned>(part: Option<&Value>) -> Option<T> {
            serde_json::from_value(part?.clone()).ok()
        }
        let today = of::<WorldToday>(told(WorldToday::PART));
        let mut all = vec![("today", today.as_ref() == Some(&self.today))];
        if let Some((id, page)) = &self.person {
            // Of somebody of whom nothing is known there is no part.
            let known = of::<WorldKnown>(told(&WorldKnown::part(id))).unwrap_or_default();
            all.push(("who speaks", known == *page));
        }
        all
    }
}

/// Tells the thread that reads the parts what the talk took; it ends with this.
pub struct Beside {
    takes: SyncSender<Took>,
    bus: Bus,
    can: Can,
    /// Whether the skills last came from the world: the journal says it as it turns.
    by_world: Mutex<Option<bool>>,
}

/// What the skills can do, as the world names it now: none before it is known, and while the world is silent.
type Can = Arc<Mutex<Option<WorldCan>>>;

impl Beside {
    pub fn begin(bus: &Bus, log: impl Fn(&str) + Send + 'static) -> io::Result<Self> {
        let parts = Reader::open(
            bus,
            "mind_pages",
            crate::bus_door::SOURCE,
            &[WorldToday::PART, WorldCan::PART],
        )?;
        let (takes, taken) = sync_channel(TAKES);
        let can = Can::default();
        let (bus, held) = (bus.clone(), Arc::clone(&can));
        std::thread::Builder::new()
            .name("mind-pages-beside".into())
            .spawn(move || holds(parts, &held, &taken, &log))?;
        Ok(Self {
            takes,
            bus,
            can,
            by_world: Mutex::default(),
        })
    }

    /// The talk had `had` told, of `person` too.
    pub(crate) fn took(&self, person: Option<&str>, had: &Remembered) {
        if let Some(took) = Took::of(person, had) {
            let _ = self.takes.try_send(took);
        }
    }

    /// The skills by the world: what each can do, and how it stands by the newest word. None while either isn't known.
    pub(crate) fn skills(&self) -> Option<Listed> {
        let listed = {
            let can = self.can.lock().unwrap_or_else(PoisonError::into_inner);
            (can.as_ref().zip(stand(&self.bus))).map(|(can, now)| can.listed(&now))
        };
        let mut by_world = self.by_world.lock().unwrap_or_else(PoisonError::into_inner);
        if by_world.replace(listed.is_some()) != Some(listed.is_some()) {
            let from = match listed {
                Some(_) => "the world",
                None => "their own list, as the world doesn't tell of them",
            };
            eprintln!("pai-mind: the skills are taken from {from}");
        }
        listed.map(|listed| Listed::of(&json!({ "skills": listed })))
    }
}

fn stand(bus: &Bus) -> Option<Stand> {
    let world = bus.latest(WorldState::TOPIC).ok()??;
    let mut world = world.parse::<Value>().ok().filter(|_| !world.expired)?;
    serde_json::from_value(world["signals"]["now"]["skills"].take()).ok()
}

fn holds(mut parts: Reader, can: &Can, taken: &Receiver<Took>, log: &impl Fn(&str)) {
    let mut open: Vec<Took> = Vec::new();
    let mut can_do: Option<Value> = None;
    loop {
        loop {
            match taken.try_recv() {
                Ok(took) => {
                    if let Some((id, _)) = &took.person
                        && let Err(error) = parts.also(&WorldKnown::part(id))
                    {
                        log(&format!("who speaks, by the world: {error}"));
                    }
                    open.push(took);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        if let Err(error) = parts.hears() {
            log(&format!("the parts of the world: {error}"));
            std::thread::sleep(WorldState::EVERY);
        }
        // Read again as another is said, and not with each word of the world.
        let told = parts.told(WorldCan::PART);
        if told != can_do.as_ref() {
            can_do = told.cloned();
            let known = (can_do.clone()).and_then(|can| serde_json::from_value(can).ok());
            *can.lock().unwrap_or_else(PoisonError::into_inner) = known;
        }
        open.retain(|took| {
            let pages = took.held(|name| parts.told(name));
            let same = pages.iter().all(|(_, same)| *same);
            // One of the two is always some milliseconds ahead: only what still differs after the world's word is over is told as another.
            if !same && took.at.elapsed() <= WorldState::LASTS {
                return true;
            }
            let each = pages.iter().map(|(name, same)| match same {
                true => format!("{name} the same"),
                false => format!("{name} NOT the same"),
            });
            log(&format!(
                "memory's pages, by the world, {} ms later: {}",
                took.at.elapsed().as_millis(),
                each.collect::<Vec<_>>().join(", ")
            ));
            false
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::memory_told::{MemoryOfPerson, MemoryToday, MemoryWeek};
    use pai_msgs::{WorldPart, WorldParts};
    use serde_json::json;
    use std::collections::BTreeMap;
    use std::time::Duration;

    const ANA: &str = "p-0123456789abcdef";

    fn had(text: &str, about: &str) -> Remembered {
        Remembered {
            week: Some(MemoryWeek::default()),
            person: Some(MemoryOfPerson {
                about: about.into(),
                ..Default::default()
            }),
            today: Some(MemoryToday {
                text: text.into(),
                ..Default::default()
            }),
        }
    }

    #[test]
    fn a_page_the_world_has_otherwise_is_named_and_an_empty_one_needs_no_part() {
        let took = |about| Took::of(Some(ANA), &had("- 08:00 rain", about)).unwrap();
        let today = json!({"day": "", "text": "- 08:00 rain"});
        let ana = json!({"about": "- likes tea"});
        let known = WorldKnown::part(ANA);
        let told = |name: &str| match name {
            WorldToday::PART => Some(&today),
            name if name == known => Some(&ana),
            _ => None,
        };
        let both = |took: Took| took.held(told).into_iter().map(|(_, same)| same);
        assert!(both(took("- likes tea")).eq([true, true]));
        assert!(both(took("- likes coffee")).eq([true, false]));
        assert!(both(took("")).eq([true, false]));
        let nothing = took("").held(|_| None);
        assert_eq!(nothing, [("today", false), ("who speaks", true)]);
        // Whoever may have set the lamp up isn't nobody, though nothing else is known of them: with no part they'd be refused as its owner.
        let mut new_owner = had("- 08:00 rain", "");
        new_owner.person.as_mut().unwrap().may_have_set_up = true;
        let new_owner = Took::of(Some(ANA), &new_owner).unwrap();
        let without = new_owner.held(|name| told(name).filter(|_| name == WorldToday::PART));
        assert_eq!(without, [("today", true), ("who speaks", false)]);
        // Memory didn't answer.
        assert!(Took::of(None, &Remembered::default()).is_none());
    }

    /// The talk's list is the skills' own, put together again from the world, and follows each word of it. With no word of how they stand it isn't known.
    #[test]
    fn the_skills_by_the_world_are_their_own_list_and_go_with_its_newest_word() {
        let list = |turned: &str| {
            json!([{"skill": "stand-up", "does": "Tells you to stand up.", "by_itself": "I tell you to stretch.",
                    "turned": turned, "section": {"group": "Desk", "order": 1}, "on": ["walk"], "steps": ["stretch", "walk"],
                    "kinds": [{"kind": "stretch", "skill": "stretch-alone", "turned": "off", "seen": "self.sat"},
                        {"kind": "walk", "skill": "stand-up-alone", "turned": "on"}]},
                {"skill": "mail", "does": "Writes a mail.", "turned": "on", "page": true, "camera_waits": true}])
        };
        let root = (tempfile::Builder::new().prefix("mpc"))
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let beside = Beside::begin(&bus, |_| {}).unwrap();
        assert_eq!(beside.skills(), None);
        let mut state = bus
            .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
            .unwrap();
        let topic = WorldPart::topic(WorldCan::PART).unwrap();
        let mut can = (bus.publisher_declared(&topic, &WorldPart::declaration(), "world")).unwrap();
        let mut says = |turned: Option<&str>| {
            let skills: Vec<pai_msgs::SkillListed> =
                serde_json::from_value(list(turned.unwrap_or("on"))).unwrap();
            let part = WorldPart {
                name: WorldCan::PART.into(),
                run_us: 1,
                n: 1,
                forgot_us: None,
                body: serde_json::to_value(WorldCan::of(&skills)).unwrap(),
            };
            let names = WorldParts {
                run_us: 1,
                forgot_us: None,
                n: BTreeMap::from([(WorldCan::PART.to_owned(), 1)]),
            };
            let now = turned.map(|_| SkillNow::of(&skills));
            let world = json!({"parts": names, "signals": {"now": {"skills": now}}});
            can.publish_json(pai_bus::monotonic_us(), &part).unwrap();
            state.publish_json(pai_bus::monotonic_us(), &world).unwrap();
        };
        let given = |turned: &str| Some(Listed::of(&json!({"skills": list(turned)})));
        let until = Instant::now() + Duration::from_secs(20);
        while beside.skills() != given("on") {
            assert!(Instant::now() < until, "the world's skills never came");
            says(Some("on"));
            std::thread::sleep(Duration::from_millis(20));
        }
        // What they can do is the same part; how they stand is read as it's asked, so nobody waits for a thread.
        says(Some("off"));
        assert_eq!(beside.skills(), given("off"));
        says(None);
        assert_eq!(beside.skills(), None, "nobody says how they stand");
        says(Some("on"));
        assert_eq!(beside.skills(), given("on"));
        std::thread::sleep(WorldState::LASTS + Duration::from_millis(200));
        assert_eq!(beside.skills(), None, "the world is silent");
    }

    /// Somebody is first heard after this began: their part is read from then on.
    #[test]
    fn the_journal_says_that_both_are_the_same_and_no_word_of_the_pages() {
        let root = tempfile::Builder::new()
            .prefix("mpb")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let (says, heard) = std::sync::mpsc::channel();
        let beside = Beside::begin(&bus, move |line| says.send(line.to_owned()).unwrap()).unwrap();
        beside.took(Some(ANA), &had("- 08:00 rain", "- likes tea"));
        let mut state = bus
            .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
            .unwrap();
        let bodies = [
            (
                WorldToday::PART.to_owned(),
                json!({"day": "", "text": "- 08:00 rain"}),
            ),
            (WorldKnown::part(ANA), json!({"about": "- likes tea"})),
        ];
        let mut parts = bodies.map(|(name, body)| {
            let topic = WorldPart::topic(&name).unwrap();
            let on = (bus.publisher_declared(&topic, &WorldPart::declaration(), "world")).unwrap();
            let part = WorldPart {
                name,
                run_us: 1,
                n: 1,
                forgot_us: None,
                body,
            };
            (on, part)
        });
        let names = WorldParts {
            run_us: 1,
            forgot_us: None,
            n: BTreeMap::from([(WorldToday::PART.to_owned(), 1), (WorldKnown::part(ANA), 1)]),
        };
        let line = loop {
            for (on, part) in &mut parts {
                on.publish_json(pai_bus::monotonic_us(), part).unwrap();
            }
            (state.publish_json(pai_bus::monotonic_us(), &json!({"parts": names}))).unwrap();
            if let Ok(line) = heard.recv_timeout(Duration::from_millis(20)) {
                break line;
            }
        };
        assert!(
            line.ends_with("ms later: today the same, who speaks the same"),
            "{line}"
        );
        assert!(!line.contains("tea") && !line.contains(ANA));
    }
}
