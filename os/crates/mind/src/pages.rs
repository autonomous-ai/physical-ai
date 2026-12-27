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
use pai_msgs::MemoryPages;
use pai_msgs::memory_told::{MemoryOfPerson, MemoryToday, MemoryTold, MemoryWeek};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The longest wait for memory's next word: then a person first asked for meanwhile is waited for
/// too, and the reading ends if nobody holds the pages any more.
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

/// What a learned list was read at: this start of memory, how often the lists have changed since, and
/// the newest forget, as memory and as the talk know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark(String, u64, String, u64);

/// The week, today, and each person asked for since the start.
pub struct Pages {
    bus: Bus,
    week: Followed<MemoryWeek>,
    today: Followed<MemoryToday>,
    people: HashMap<String, Followed<MemoryOfPerson>>,
    /// Which of memory's pages have changed: said each second, and at each change.
    changed: Followed<MemoryPages>,
    /// Each person's learned list, and what it was read at.
    learned: HashMap<String, (Mark, Vec<String>)>,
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
            changed: Followed::new(bus, MemoryPages::TOPIC, MemoryPages::TYPE),
            learned: HashMap::new(),
            forgot_us: 0,
        }
    }

    /// Takes in what memory said since.
    fn read(&mut self) {
        self.week.read();
        self.today.read();
        self.changed.read();
        self.people.values_mut().for_each(Followed::read);
    }

    /// The topics' sockets, to be waited on by who doesn't hold the pages.
    fn sockets(&self) -> std::io::Result<Vec<OwnedFd>> {
        let people = self.people.values().map(|page| &page.said);
        [&self.week.said, &self.today.said, &self.changed.said]
            .into_iter()
            .chain(people)
            .flatten()
            .map(|said| said.as_fd().try_clone_to_owned())
            .collect()
    }

    /// The learned list of `person`, held until memory says that one has changed or something was
    /// forgotten: asked for at each question, it waited there behind the search for the question's
    /// words. Not held: what to [`Self::keep_learned`] it at once memory has answered, none while
    /// memory hasn't said how its pages stand.
    pub fn learned(&mut self, person: &str, forgot_us: u64) -> Result<Vec<String>, Option<Mark>> {
        self.read();
        let mark = self.changed.told().map(|now| {
            let (run, forgot) = (now.run, now.forgot);
            Mark(run, now.pages.learned, forgot, forgot_us)
        });
        match (self.learned.get(person), &mark) {
            (Some((at, list)), Some(mark)) if at == mark => Ok(list.clone()),
            _ => Err(mark),
        }
    }

    /// Holds the `list` of `person`, asked for at `mark`.
    pub fn keep_learned(&mut self, person: &str, mark: Mark, list: &[String]) {
        (self.learned).insert(person.to_owned(), (mark, list.to_owned()));
    }

    /// The marks do not tell which page is newer. If they differ, the
    /// only coherent source is a fresh answer from memory itself.
    fn agree(&self, person: Option<&str>) -> bool {
        let mut marks = self
            .changed
            .now
            .iter()
            .map(|pages| &pages.forgot)
            .chain(self.week.now.iter().map(|page| &page.forgot))
            .chain(self.today.now.iter().map(|page| &page.forgot))
            .chain(
                person
                    .and_then(|id| self.people.get(id)?.now.as_ref())
                    .map(|page| &page.forgot),
            );
        marks
            .next()
            .is_none_or(|first| marks.all(|mark| mark == first))
    }

    fn clear_pages(&mut self) {
        self.week.now = None;
        self.today.now = None;
        self.people.values_mut().for_each(|page| page.now = None);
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
        if self.forgot_us != forgot_us || !self.agree(person) {
            self.clear_pages();
        }
        self.forgot_us = forgot_us;
        let page = person.and_then(|id| self.people.get_mut(id));
        let held = self.week.now.is_some()
            && self.today.now.is_some()
            && page.as_ref().is_none_or(|page| page.now.is_some());
        if !held && let Some(told) = ask() {
            // A forget can arrive while the private read is in progress.
            self.changed.read();
            self.week.now = Some(told.week);
            self.today.now = Some(told.today);
            if let Some(page) = page {
                page.now = told.person;
            }
            if !self.agree(person) {
                self.clear_pages();
                return Remembered::default();
            }
        }
        let page = person.and_then(|id| self.people.get_mut(id));
        Remembered {
            week: self.week.told(),
            person: page.and_then(Followed::told),
            today: self.today.told(),
        }
    }
}

/// Waits until one of `sockets` has something to read, or [`READ_EVERY`] is over.
fn wait(sockets: &[OwnedFd]) -> std::io::Result<()> {
    let most = Timespec::try_from(READ_EVERY).map_err(std::io::Error::other)?;
    let mut sockets: Vec<_> = sockets
        .iter()
        .map(|socket| PollFd::new(socket, PollFlags::IN))
        .collect();
    match poll(&mut sockets, Some(&most)) {
        Ok(_) | Err(rustix::io::Errno::INTR) => {}
        Err(error) => return Err(error.into()),
    }
    let broken = |flags: PollFlags| !flags.is_empty() && !flags.contains(PollFlags::IN);
    match sockets.iter().any(|socket| broken(socket.revents())) {
        true => Err(std::io::Error::other("a page's socket can't be read")),
        false => Ok(()),
    }
}

/// Reads `pages`' topics as they come, for as long as anyone else holds it. It waits without holding
/// them, so no talk waits for it.
pub fn keep(pages: &Arc<Mutex<Pages>>) {
    let pages = Arc::downgrade(pages);
    let reading = std::thread::Builder::new()
        .name("mind-pages".into())
        .spawn(move || {
            while let Some(held) = pages.upgrade() {
                let sockets = held.lock().ok().map(|mut pages| {
                    pages.read();
                    pages.sockets()
                });
                drop(held);
                // The pages' holder fell over: it tells nothing remembered from then on.
                let Some(sockets) = sockets else { return };
                if let Err(error) = sockets.and_then(|sockets| wait(&sockets)) {
                    eprintln!("pai-mind: memory's pages: {error}");
                    std::thread::sleep(READ_EVERY);
                }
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

    /// Each page is taken as memory says it, also with nobody talking and the pages free meanwhile:
    /// ten in turn, each said once the last was taken, take less than ten waits.
    #[test]
    fn a_page_is_taken_as_memory_says_it() {
        let root = tempfile::Builder::new()
            .prefix("mpk")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let pages = Arc::new(Mutex::new(Pages::new(&bus)));
        let mut says = Says::new(&bus, MemoryToday::TOPIC, &MemoryToday::declaration());
        keep(&pages);
        let began = std::time::Instant::now();
        for n in 0..10 {
            let page = today(&format!("- line {n}"));
            says.say(&page);
            while pages.lock().unwrap().today.now.as_ref() != Some(&page) {
                assert!(began.elapsed() < READ_EVERY * 20, "page {n} never came");
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        let took = began.elapsed();
        assert!(took < READ_EVERY * 5, "ten pages took {took:?}");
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

    /// The learned list is asked for once, and again once memory says that a list has changed, after a
    /// forget and after memory's new start. A change that comes while it is asked for is the newer.
    #[test]
    fn the_learned_list_is_held_until_memory_says_it_changed() {
        let root = tempfile::Builder::new()
            .prefix("mpl")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut pages = Pages::new(&bus);
        let list = ["likes tea".to_owned()];
        assert_eq!(pages.learned(ANA, 0), Err(None), "memory hasn't spoken");
        let mut says = Says::new(&bus, MemoryPages::TOPIC, &MemoryPages::declaration());
        let mut say = |run: &str, learned: u64, forgot: &str| {
            let pages = pai_msgs::PageCounts {
                learned,
                ..Default::default()
            };
            says.say(&json!({"run": run, "pages": pages, "forgot": forgot, "at_us": 1}));
        };
        say("a", 1, "f");
        let mark = pages.learned(ANA, 0).unwrap_err().unwrap();
        pages.keep_learned(ANA, mark.clone(), &list);
        assert_eq!(pages.learned(ANA, 0), Ok(list.to_vec()));
        assert!(
            pages.learned("p-fedcba9876543210", 0).is_err(),
            "hers alone"
        );
        say("a", 1, "f");
        assert!(pages.learned(ANA, 0).is_ok(), "nothing changed");
        for (run, learned, forgot, forgot_us) in [
            ("a", 2, "f", 0),
            ("a", 2, "g", 0),
            ("a", 2, "g", 7),
            ("b", 2, "g", 7),
        ] {
            say(run, learned, forgot);
            let now = pages.learned(ANA, forgot_us).unwrap_err().unwrap();
            // Read before the change, it is not held for what came after it.
            pages.keep_learned(ANA, mark.clone(), &list);
            assert!(pages.learned(ANA, forgot_us).is_err());
            pages.keep_learned(ANA, now, &list);
            assert!(pages.learned(ANA, forgot_us).is_ok());
        }
    }
    #[test]
    fn a_missed_forget_and_a_late_person_page_never_mix_two_marks() {
        let root = tempfile::Builder::new()
            .prefix("mpm")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut pages = Pages::new(&bus);
        let mut changed = Says::new(&bus, MemoryPages::TOPIC, &MemoryPages::declaration());
        let mut say = |run: &str, forgot: &str| {
            changed.say(&json!({"run":run,"pages":pai_msgs::PageCounts::default(),"forgot":forgot,"at_us":1}))
        };
        let snapshot = |mark: &str| {
            let mut reply = all(Some(mark), mark).unwrap();
            reply.week.forgot = mark.into();
            reply.today.forgot = mark.into();
            reply.person.as_mut().unwrap().forgot = mark.into();
            reply
        };
        say("a", "1");
        let old = pages.told(Some(ANA), 0, || Some(snapshot("1")));
        assert_eq!(old.person.as_ref().unwrap().about, "1");
        // Reopening the same memory is not a forget. Nothing to re-read.
        say("b", "1");
        assert_eq!(pages.told(Some(ANA), 0, unasked), old);
        let mut person = Says::new(
            &bus,
            &pai_msgs::person_topic(ANA).unwrap(),
            &MemoryOfPerson::declaration(),
        );
        let mut today = Says::new(&bus, MemoryToday::TOPIC, &MemoryToday::declaration());
        // No forget event. Today comes first. Even without an answer,
        // no mixing with the old week or a person's earlier page.
        today.say(&snapshot("2").today);
        assert_eq!(pages.told(Some(ANA), 0, || None), Remembered::default());
        say("b", "2");
        assert_eq!(
            pages.told(Some(ANA), 0, || Some(snapshot("1"))),
            Remembered::default()
        );
        let mut mixed = snapshot("2");
        mixed.person = snapshot("1").person;
        assert_eq!(
            pages.told(Some(ANA), 0, || Some(mixed)),
            Remembered::default()
        );
        let new = pages.told(Some(ANA), 0, || Some(snapshot("2")));
        assert_eq!(new.person.as_ref().unwrap().about, "2");
        person.say(&snapshot("1").person.unwrap());
        let safe = pages.told(Some(ANA), 0, || Some(snapshot("2")));
        assert_eq!(safe, new);
        assert_eq!(pages.told(Some(ANA), 0, unasked), new);
        // The mark alone is sufficient, even when the event and pages were missed.
        say("b", "3");
        assert_eq!(pages.told(Some(ANA), 0, || None), Remembered::default());
    }
}
