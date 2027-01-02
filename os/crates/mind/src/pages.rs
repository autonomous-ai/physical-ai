//! Each person's learned list as the talk has it (contract 0.239): asked for once, and held until `memory/pages` says that a list has changed. What else is
//! remembered comes by the world ([`crate::parts_had`]).
use pai_bus::{Bus, Subscriber};
use pai_msgs::MemoryPages;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The longest wait for memory's next word: then the reading ends if nobody holds the pages any more.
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

/// The learned lists, and memory's word of how its pages stand.
pub struct Pages {
    /// Which of memory's pages have changed: said each second, and at each change.
    changed: Followed<MemoryPages>,
    /// Each person's learned list, and what it was read at.
    learned: HashMap<String, (Mark, Vec<String>)>,
}

impl Pages {
    pub fn new(bus: &Bus) -> Self {
        Self {
            changed: Followed::new(bus, MemoryPages::TOPIC, MemoryPages::TYPE),
            learned: HashMap::new(),
        }
    }

    /// Takes in what memory said since.
    fn read(&mut self) {
        self.changed.read();
    }

    /// The topic's socket, to be waited on by who doesn't hold the pages.
    fn sockets(&self) -> std::io::Result<Vec<OwnedFd>> {
        (self.changed.said.iter())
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

/// Reads `pages`' topic as it comes, for as long as anyone else holds it. It waits without holding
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
}
