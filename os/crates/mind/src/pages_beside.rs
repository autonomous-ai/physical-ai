//! Memory's pages by the parts `today` and `known/<id>` of the world (contract 0.609), held against memory's own for one build: those still
//! decide, and the journal says of each time the talk took them whether both have the same. It never says what is on them, nor whose they are.
//! The skills by `can` and `signals.now.skills` are held against their own list the same way, whenever the talk asks for it anew.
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
use std::time::Instant;

/// How many takes wait to be held against the parts, at most: one more is let go of. Nobody waits for it.
const TAKES: usize = 16;

/// What the talk took, and when.
struct Took {
    at: Instant,
    what: What,
}

enum What {
    Pages {
        today: WorldToday,
        person: Option<(String, WorldKnown)>,
    },
    Skills(Listed),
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
            what: What::Pages {
                today,
                person: person.map(|(id, page)| (id.to_owned(), page.into())),
            },
        })
    }

    fn name(&self) -> &'static str {
        match self.what {
            What::Pages { .. } => "memory's pages",
            What::Skills(_) => "the skills",
        }
    }

    /// Each page by its name, and whether the parts have the same.
    fn held<'a>(
        &self,
        told: impl Fn(&str) -> Option<&'a Value>,
        stand: impl Fn() -> Option<Stand>,
    ) -> Vec<(&'static str, bool)> {
        fn of<T: DeserializeOwned>(part: Option<&Value>) -> Option<T> {
            serde_json::from_value(part?.clone()).ok()
        }
        let (its_today, person) = match &self.what {
            What::Pages { today, person } => (today, person),
            What::Skills(listed) => {
                let by_world = of::<WorldCan>(told(WorldCan::PART))
                    .zip(stand())
                    .map(|(can, now)| Listed::of(&json!({"skills": can.listed(&now)})));
                return vec![("all of them", by_world.as_ref() == Some(listed))];
            }
        };
        let today = of::<WorldToday>(told(WorldToday::PART));
        let mut all = vec![("today", today.as_ref() == Some(its_today))];
        if let Some((id, page)) = person {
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
}

impl Beside {
    pub fn begin(bus: &Bus, log: impl Fn(&str) + Send + 'static) -> io::Result<Self> {
        let parts = Reader::open(
            bus,
            "mind_pages",
            crate::bus_door::SOURCE,
            &[WorldToday::PART, WorldCan::PART],
        )?;
        let (takes, taken) = sync_channel(TAKES);
        let bus = bus.clone();
        std::thread::Builder::new()
            .name("mind-pages-beside".into())
            .spawn(move || holds(&bus, parts, &taken, &log))?;
        Ok(Self { takes })
    }

    /// The talk had `had` told, of `person` too.
    pub(crate) fn took(&self, person: Option<&str>, had: &Remembered) {
        if let Some(took) = Took::of(person, had) {
            let _ = self.takes.try_send(took);
        }
    }

    /// The talk was given `listed` by the skills themselves.
    pub(crate) fn listed(&self, listed: &Listed) {
        if listed.known {
            let _ = self.takes.try_send(Took {
                at: Instant::now(),
                what: What::Skills(listed.clone()),
            });
        }
    }
}

fn stand(bus: &Bus) -> Option<Stand> {
    let world = bus.latest(WorldState::TOPIC).ok()??;
    let mut world = world.parse::<Value>().ok().filter(|_| !world.expired)?;
    serde_json::from_value(world["signals"]["now"]["skills"].take()).ok()
}

fn holds(bus: &Bus, mut parts: Reader, taken: &Receiver<Took>, log: &impl Fn(&str)) {
    let mut open: Vec<Took> = Vec::new();
    loop {
        loop {
            match taken.try_recv() {
                Ok(took) => {
                    if let What::Pages {
                        person: Some((id, _)),
                        ..
                    } = &took.what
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
        open.retain(|took| {
            let pages = took.held(|name| parts.told(name), || stand(bus));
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
                "{}, by the world, {} ms later: {}",
                took.name(),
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
        let both = |took: Took| took.held(told, || None).into_iter().map(|(_, same)| same);
        assert!(both(took("- likes tea")).eq([true, true]));
        assert!(both(took("- likes coffee")).eq([true, false]));
        assert!(both(took("")).eq([true, false]));
        let nothing = took("").held(|_| None, || None);
        assert_eq!(nothing, [("today", false), ("who speaks", true)]);
        // Whoever may have set the lamp up isn't nobody, though nothing else is known of them: with no part they'd be refused as its owner.
        let mut new_owner = had("- 08:00 rain", "");
        new_owner.person.as_mut().unwrap().may_have_set_up = true;
        let new_owner = Took::of(Some(ANA), &new_owner).unwrap();
        let without = new_owner.held(
            |name| told(name).filter(|_| name == WorldToday::PART),
            || None,
        );
        assert_eq!(without, [("today", true), ("who speaks", false)]);
        // Memory didn't answer.
        assert!(Took::of(None, &Remembered::default()).is_none());
    }

    #[test]
    fn the_skills_by_the_world_are_the_list_the_talk_was_given_and_another_is_named() {
        let list = |turned: &str| {
            json!([{"skill": "stand-up", "does": "Tells you to stand up.", "by_itself": "I tell you to stretch.",
                    "turned": turned, "section": {"group": "Desk", "order": 1}, "on": ["walk"], "steps": ["stretch", "walk"],
                    "kinds": [{"kind": "stretch", "skill": "stretch-alone", "turned": "off", "seen": "self.sat"},
                        {"kind": "walk", "skill": "stand-up-alone", "turned": "on"}]},
                {"skill": "mail", "does": "Writes a mail.", "turned": "on", "page": true, "camera_waits": true}])
        };
        let given = Listed::of(&json!({"skills": list("on")}));
        let took = Took {
            at: Instant::now(),
            what: What::Skills(given),
        };
        let same = |turned: &str, stands: bool| {
            let skills: Vec<pai_msgs::SkillListed> = serde_json::from_value(list(turned)).unwrap();
            let can = serde_json::to_value(WorldCan::of(&skills)).unwrap();
            let told = |name: &str| (name == WorldCan::PART).then_some(&can);
            took.held(told, || stands.then(|| SkillNow::of(&skills)))
        };
        assert_eq!(same("on", true), [("all of them", true)]);
        assert_eq!(same("off", true), [("all of them", false)]);
        assert_eq!(
            same("on", false),
            [("all of them", false)],
            "nobody says how they stand"
        );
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
