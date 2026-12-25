//! Memory's pages as the talk has them (contract 0.239): asked for once, then followed on their
//! topics as `pai-memory` says each change. A line, a moment and a talk find them here, so nobody
//! waits for memory, which may be busy with a search.
//!
//! A topic heard from its named writer brings only what is said from now on, never what stands on
//! it. So what a page is at the start comes from memory's own answer (`pai_msgs::MemoryTold`), the
//! topic subscribed to before it is asked. After a forget nothing held is told again: memory is
//! asked anew.
use crate::remembered::Remembered;
use pai_bus::{Bus, Subscriber};
use pai_msgs::memory_told::{MemoryOfPerson, MemoryToday, MemoryTold, MemoryWeek};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How often what memory said is taken off the queue while nobody talks: a full queue drops the
/// newest, which is the page as it is now.
const READ_EVERY: Duration = Duration::from_millis(500);

/// One topic and the newest said on it.
struct Followed<T> {
    said: Option<Subscriber>,
    now: Option<T>,
}

impl<T: DeserializeOwned> Followed<T> {
    fn new(bus: &Bus, topic: &str, kind: &str) -> Self {
        let said = subscribe(bus, topic, kind);
        if let Err(error) = &said {
            eprintln!("pai-mind: a page of memory's is not followed: {error}");
        }
        Self {
            said: said.ok(),
            now: None,
        }
    }

    fn read(&mut self) {
        let Some(said) = &mut self.said else { return };
        while let Ok(Some(message)) = said.recv(Duration::ZERO) {
            if let Ok(now) = message.parse() {
                self.now = Some(now);
            }
        }
    }

    /// What it is now; one that can't be followed is not held for the next.
    fn told(&mut self) -> Option<T>
    where
        T: Clone,
    {
        match self.said {
            Some(_) => self.now.clone(),
            None => self.now.take(),
        }
    }
}

/// From memory alone, checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe(bus: &Bus, topic: &str, kind: &str) -> std::io::Result<Subscriber> {
    bus.subscribe_from(topic, "mind", kind, pai_msgs::memory_told::MEMORY_WRITERS)
}

/// Off Linux no kernel names a writer: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe(bus: &Bus, topic: &str, kind: &str) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(topic, "mind", kind)
}

/// The week, today, and each person asked for since the start.
pub struct Pages {
    bus: Bus,
    week: Followed<MemoryWeek>,
    today: Followed<MemoryToday>,
    people: HashMap<String, Followed<MemoryOfPerson>>,
    /// The newest forget when they were last asked for.
    forgot_us: u64,
}

impl Pages {
    pub fn new(bus: &Bus) -> Self {
        Self {
            bus: bus.clone(),
            week: Followed::new(bus, MemoryWeek::TOPIC, MemoryWeek::TYPE),
            today: Followed::new(bus, MemoryToday::TOPIC, MemoryToday::TYPE),
            people: HashMap::new(),
            forgot_us: 0,
        }
    }

    /// Takes in what memory said since.
    fn read(&mut self) {
        self.week.read();
        self.today.read();
        self.people.values_mut().for_each(Followed::read);
    }

    /// What is remembered, of `person` too; `ask`ed of memory only for what isn't held.
    /// `forgot_us`: the newest forget.
    pub fn told(
        &mut self,
        person: Option<&str>,
        forgot_us: u64,
        ask: impl FnOnce() -> Option<MemoryTold>,
    ) -> Remembered {
        if let Some((id, topic)) = person.and_then(|id| Some((id, pai_msgs::person_topic(id)?)))
            && !self.people.contains_key(id)
        {
            let page = Followed::new(&self.bus, &topic, MemoryOfPerson::TYPE);
            self.people.insert(id.to_owned(), page);
        }
        self.read();
        if self.forgot_us != forgot_us {
            self.week.now = None;
            self.today.now = None;
            self.people.values_mut().for_each(|page| page.now = None);
        }
        let mut page = person.and_then(|id| self.people.get_mut(id));
        let held = self.week.now.is_some()
            && self.today.now.is_some()
            && page.as_ref().is_none_or(|page| page.now.is_some());
        if !held && let Some(told) = ask() {
            self.week.now = Some(told.week);
            self.today.now = Some(told.today);
            if let Some(page) = &mut page {
                page.now = told.person;
            }
        }
        self.forgot_us = forgot_us;
        Remembered {
            week: self.week.told(),
            person: page.and_then(Followed::told),
            today: self.today.told(),
        }
    }
}

/// Reads `pages`' topics as they come, for as long as anyone else holds it.
pub fn keep(pages: &Arc<Mutex<Pages>>) {
    let pages = Arc::downgrade(pages);
    let reading = std::thread::Builder::new()
        .name("mind-pages".into())
        .spawn(move || {
            while let Some(pages) = pages.upgrade() {
                if let Ok(mut pages) = pages.lock() {
                    pages.read();
                }
                drop(pages);
                std::thread::sleep(READ_EVERY);
            }
        });
    if let Err(error) = reading {
        eprintln!("pai-mind: memory's pages are read only as it talks: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Publisher;
    use serde_json::json;

    const ANA: &str = "p-0123456789abcdef";

    fn today(text: &str) -> MemoryToday {
        MemoryToday {
            text: text.into(),
            ..Default::default()
        }
    }

    fn of(about: &str) -> MemoryOfPerson {
        MemoryOfPerson {
            about: about.into(),
            ..Default::default()
        }
    }

    fn all(about: Option<&str>, text: &str) -> Option<MemoryTold> {
        Some(MemoryTold {
            week: MemoryWeek::default(),
            person: about.map(of),
            today: today(text),
        })
    }

    fn unasked() -> Option<MemoryTold> {
        panic!("asked again")
    }

    /// Memory, saying a page on its topic.
    struct Says(Publisher, u64);

    impl Says {
        fn new(bus: &Bus, topic: &str, declared: &pai_bus::Declaration) -> Self {
            Self(
                bus.publisher_declared(topic, declared, "memory").unwrap(),
                0,
            )
        }
        fn say(&mut self, page: &impl serde::Serialize) {
            self.1 += 1;
            self.0.publish_json(self.1, &json!(page)).unwrap();
        }
    }

    /// Memory is asked once; from then on each change it says is told at the next line, and nobody
    /// waits. A person not asked for before is asked for once. After a forget nothing held is told,
    /// also when memory doesn't answer.
    #[test]
    fn it_asks_once_and_follows_what_memory_says_from_then_on() {
        let root = tempfile::Builder::new()
            .prefix("mpg")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut pages = Pages::new(&bus);
        assert_eq!(pages.told(None, 0, || None), Remembered::default());
        let told = pages.told(None, 0, || all(None, "- 08:00 rain"));
        assert_eq!(told.today, Some(today("- 08:00 rain")));
        assert_eq!(pages.told(None, 0, unasked), told);
        let mut says = Says::new(&bus, MemoryToday::TOPIC, &MemoryToday::declaration());
        says.say(&today("- 08:00 rain\n- 09:00 sun"));
        let told = pages.told(None, 0, unasked).today.unwrap();
        assert!(told.text.ends_with("09:00 sun"));

        let told = pages.told(Some(ANA), 0, || all(Some("- likes tea"), "- 09:00 sun"));
        assert_eq!(told.person, Some(of("- likes tea")));
        assert_eq!(pages.told(Some(ANA), 0, unasked), told);
        assert_eq!(pages.told(None, 0, unasked).person, None, "nobody's page");
        let topic = pai_msgs::person_topic(ANA).unwrap();
        let mut says_ana = Says::new(&bus, &topic, &MemoryOfPerson::declaration());
        says_ana.say(&of("- likes coffee"));
        let told = pages.told(Some(ANA), 0, unasked);
        assert_eq!(told.person, Some(of("- likes coffee")));

        // A forget: what memory emptied is empty, and what it took is not told from here.
        assert_eq!(pages.told(Some(ANA), 7, || None), Remembered::default());
        let told = pages.told(Some(ANA), 7, || all(Some(""), ""));
        assert_eq!(told.person, Some(of("")));
        assert_eq!(pages.told(Some(ANA), 7, unasked), told);
    }
}
