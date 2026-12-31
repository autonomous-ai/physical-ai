//! Memory's pages by the parts `today` and `known/<id>` of the world (contract 0.609), held against memory's own for one build: those still
//! decide, and the journal says of each time the talk took them whether both have the same. It never says what is on them, nor whose they are.
use crate::remembered::Remembered;
use pai_bus::Bus;
use pai_ipc::world_parts::Reader;
use pai_msgs::{WorldKnown, WorldState, WorldToday};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::io;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::time::Instant;

/// How many takes wait to be held against the parts, at most: one more is let go of. Nobody waits for it.
const TAKES: usize = 16;

/// The pages as the talk took them.
struct Took {
    at: Instant,
    today: WorldToday,
    person: Option<(String, WorldKnown)>,
}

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
}

impl Beside {
    pub fn begin(bus: &Bus, log: impl Fn(&str) + Send + 'static) -> io::Result<Self> {
        let parts = Reader::open(
            bus,
            "mind_pages",
            crate::bus_door::SOURCE,
            &[WorldToday::PART],
        )?;
        let (takes, taken) = sync_channel(TAKES);
        std::thread::Builder::new()
            .name("mind-pages-beside".into())
            .spawn(move || holds(parts, &taken, &log))?;
        Ok(Self { takes })
    }

    /// The talk had `had` told, of `person` too.
    pub(crate) fn took(&self, person: Option<&str>, had: &Remembered) {
        if let Some(took) = Took::of(person, had) {
            let _ = self.takes.try_send(took);
        }
    }
}

fn holds(mut parts: Reader, taken: &Receiver<Took>, log: &impl Fn(&str)) {
    let mut open: Vec<Took> = Vec::new();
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
            log(&format!("memory's pages, by the world: {error}"));
            std::thread::sleep(WorldState::EVERY);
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
        // Memory didn't answer.
        assert!(Took::of(None, &Remembered::default()).is_none());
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
