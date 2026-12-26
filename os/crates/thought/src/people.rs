//! What memory has of the people in view (contract 0.245): asked of memory's own service once, as
//! somebody it knows first comes into view, then followed on their topic (`memory/people/<person>`)
//! from `pai-memory` alone, as `pai-mind` has it (`pai_mind::pages`).
//!
//! A topic heard from its named writer brings only what is said from now on, so it is subscribed to
//! before memory is asked for what it is now. After a forget nothing held is told again: memory is
//! asked anew.
use pai_bus::service::Client;
use pai_bus::{Bus, Subscriber};
use pai_msgs::{MemoryOfPerson, MemoryTold, known, memory_page};
use serde_json::Value;
use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::time::Duration;
use tokio::task::JoinHandle;

type Asked = Arc<dyn Fn(&str) -> Option<MemoryOfPerson> + Send + Sync>;

/// One person's topic, what was last said on it, and what memory was asked.
struct Held {
    said: Option<Subscriber>,
    now: Option<MemoryOfPerson>,
    /// Whether memory was asked since they first came, or since the last forget.
    asked: bool,
    asking: Option<JoinHandle<Option<MemoryOfPerson>>>,
}

impl Held {
    /// Whether memory is to be asked: nothing is held, or it can't be followed.
    fn wants(&self) -> bool {
        self.now.is_none() || self.said.is_none()
    }

    fn read(&mut self, mark: Option<&str>) {
        let Some(said) = &mut self.said else { return };
        while let Ok(Some(message)) = said.recv(Duration::ZERO) {
            if let Ok(now) = message.parse::<MemoryOfPerson>()
                && mark.is_none_or(|mark| now.forgot == mark)
            {
                self.now = Some(now);
            }
        }
    }
}

/// Everybody seen and known since the start.
pub struct People {
    bus: Bus,
    ask: Asked,
    held: HashMap<String, Held>,
    /// The latest mark on memory/pages, independent of the one-shot event.
    forgot: Option<String>,
}

/// From memory alone, checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe(bus: &Bus, topic: &str) -> io::Result<Subscriber> {
    let (kind, writers) = (MemoryOfPerson::TYPE, MemoryOfPerson::WRITERS);
    bus.subscribe_from(topic, "thought", kind, writers)
}

/// Off Linux no kernel names a writer: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe(bus: &Bus, topic: &str) -> io::Result<Subscriber> {
    bus.subscribe_typed(topic, "thought", MemoryOfPerson::TYPE)
}

/// Memory's ids of those in view in `world`.
pub fn in_view(world: &Value) -> Vec<String> {
    let people = world["people"].as_array().into_iter().flatten();
    people
        .filter_map(|one| one["person"].as_str())
        .filter(|id| known::is_person_id(id))
        .map(str::to_owned)
        .collect()
}

fn told(services: &Bus, person: Option<&str>) -> Option<MemoryTold> {
    let (name, kind) = (memory_page::SERVICE, memory_page::TYPE);
    let memory = &[crate::day::MEMORY];
    let mut client = Client::new_private_from(services, name, kind, "thought", memory).ok()?;
    // Its own for each ask: a server answers an id it knows with what it answered then.
    let call = format!("in-view-{}", pai_bus::monotonic_us());
    let reply = client.call(&call, &MemoryTold::ask(person), crate::day::WAIT);
    serde_json::from_value(reply.ok()?).ok()
}

/// Read with the opening when memory changes. The prose page has lost the privacy
/// marks, so a named task may take wishes only from the typed answer.
pub fn room(services: &Bus, forgot: &str) -> Option<Vec<pai_msgs::memory_asked::Asked>> {
    let today = told(services, None)?.today;
    today.check().ok()?;
    (today.forgot == forgot).then_some(today.asked)
}

impl People {
    /// Their topics are on `bus`; memory's service is asked on `services`.
    pub fn new(bus: &Bus, services: &Bus) -> Self {
        let services = services.clone();
        Self::asking(bus, move |id| told(&services, Some(id))?.person)
    }

    fn asking(
        bus: &Bus,
        ask: impl Fn(&str) -> Option<MemoryOfPerson> + Send + Sync + 'static,
    ) -> Self {
        Self {
            bus: bus.clone(),
            ask: Arc::new(ask),
            held: HashMap::new(),
            forgot: None,
        }
    }

    /// A page predating a missed forget is no longer usable, even when the
    /// first notice comes from the next run of memory. A restart alone does
    /// not change this mark. A pending answer is checked on arrival too.
    pub fn after_forget_mark(&mut self, mark: &str) {
        if self.forgot.as_deref() == Some(mark) {
            return;
        }
        self.forgot = Some(mark.to_owned());
        for held in self.held.values_mut() {
            if held.now.as_ref().is_some_and(|now| now.forgot != mark) {
                held.now = None;
            }
        }
    }

    /// Takes in what memory said since, and asks it for whoever of `ids` isn't held. The first ask
    /// for somebody is waited for, as the step that tells they came should know them; a later one,
    /// made when memory `spoke` and they are still not held, is not.
    pub async fn follow(&mut self, ids: &[String], spoke: bool) {
        for id in ids {
            if !self.held.contains_key(id) {
                let Some(topic) = pai_msgs::person_topic(id) else {
                    continue;
                };
                let said = subscribe(&self.bus, &topic);
                if let Err(error) = &said {
                    eprintln!("pai-thought: somebody's topic is not followed: {error}");
                }
                let held = Held {
                    said: said.ok(),
                    now: None,
                    asked: false,
                    asking: None,
                };
                self.held.insert(id.clone(), held);
            }
            let held = self.held.get_mut(id).expect("held");
            let first = !std::mem::replace(&mut held.asked, true);
            if held.asking.is_none() && held.wants() && (first || spoke) {
                let (ask, id) = (Arc::clone(&self.ask), id.clone());
                let mut asking = tokio::task::spawn_blocking(move || ask(&id));
                if first && let Ok(told) = tokio::time::timeout(crate::day::WAIT, &mut asking).await
                {
                    held.now = told.ok().flatten().filter(|page| {
                        self.forgot.as_ref().is_none_or(|mark| *mark == page.forgot)
                    });
                } else {
                    held.asking = Some(asking);
                }
            }
        }
        for held in self.held.values_mut() {
            if held.asking.as_ref().is_some_and(JoinHandle::is_finished) {
                let asking = held.asking.take().expect("under way");
                let told = asking.await.ok().flatten();
                // What the topic said meanwhile is the newer.
                if held.wants() {
                    held.now = told.filter(|page| {
                        self.forgot.as_ref().is_none_or(|mark| *mark == page.forgot)
                    });
                }
            }
            held.read(self.forgot.as_deref());
        }
    }

    /// What memory has of `id`, as it last said it.
    pub fn of(&self, id: &str) -> Option<MemoryOfPerson> {
        let now = self.held.get(id)?.now.as_ref()?;
        now.check().is_ok().then(|| now.clone())
    }

    /// A forget: nothing held, and no answer under way, is told again.
    pub fn forget(&mut self) {
        for held in self.held.values_mut() {
            // What is queued was said before it, and stands for nothing now.
            held.read(self.forgot.as_deref());
            (held.now, held.asked, held.asking) = (None, false, None);
        }
    }
}

/// The one learned page for a moment, only while that person is alone in view.
/// The private read runs beside the usual look at who arrived. No step waits for it.
pub struct Learned {
    ask: Arc<dyn Fn(String) -> Option<String> + Send + Sync>,
    mark: Option<(String, u64, String)>,
    who: Option<String>,
    note: Option<String>,
    reading: Option<JoinHandle<Option<String>>>,
    /// An older read can still finish after a change or forget. Drain it without using it.
    obsolete: bool,
}

impl Learned {
    pub fn new(services: &Bus) -> Self {
        let services = services.clone();
        Self::asking(move |id| {
            let client = Client::new_private_from(
                &services,
                memory_page::SERVICE,
                memory_page::TYPE,
                "thought",
                &[crate::day::MEMORY],
            )
            .ok()?;
            Self::read(client, id)
        })
    }

    fn read(mut client: Client, id: String) -> Option<String> {
        let call = format!("thought-learned-{}", pai_bus::monotonic_us());
        let page = memory_page::Page::LearnedOf(id);
        let reply = client.call(&call, &page.ask(), crate::day::WAIT).ok()?;
        crate::day::page_of(&page, &reply)?;
        Some(pai_mind::learned_note(&pai_mind::bus_door::learned_lines(
            &reply,
        )))
    }

    fn asking(ask: impl Fn(String) -> Option<String> + Send + Sync + 'static) -> Self {
        Self {
            ask: Arc::new(ask),
            mark: None,
            who: None,
            note: None,
            reading: None,
            obsolete: false,
        }
    }

    pub fn forget(&mut self) {
        self.who = None;
        self.note = None;
        self.obsolete = self.reading.is_some();
    }

    /// Use the whole view, including visitors without ids. A missing page is an empty answer.
    /// A failed read retries when memory speaks again, as for the opening's pages.
    pub fn follow(&mut self, world: &Value, heard: Option<&pai_msgs::MemoryPages>) {
        let who = pai_mind::remembered::alone_in_view(Some(world));
        let mut changed = self.who != who;
        if let Some(pages) = heard {
            let mark = (pages.run.clone(), pages.pages.learned, pages.forgot.clone());
            if self.mark.as_ref() != Some(&mark) {
                changed = true;
                self.mark = Some(mark);
            }
        }
        if changed {
            self.forget();
            self.who = who;
        }
        if let Some(id) = &self.who
            && self.reading.is_none()
            && self.note.is_none()
            && (changed || heard.is_some() || self.obsolete)
        {
            let (ask, id) = (self.ask.clone(), id.clone());
            self.obsolete = false;
            self.reading = Some(tokio::task::spawn_blocking(move || ask(id)));
        }
    }

    pub async fn ready(&mut self) -> Option<&str> {
        if self.reading.as_ref().is_some_and(JoinHandle::is_finished) {
            let reading = self.reading.take().expect("finished");
            if !self.obsolete {
                self.note = reading.await.ok().flatten();
            }
        }
        self.note.as_deref().filter(|note| !note.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Mutex;

    const ANA: &str = "p-0123456789abcdef";

    #[tokio::test]
    async fn the_stream_asks_for_the_same_page_and_words_as_the_talker() {
        use memory_page::{Page, SERVICE, TYPE};
        use pai_bus::Writer;
        use pai_bus::service::{Caller, Server};
        let root = tempfile::Builder::new()
            .prefix("tl")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let caller = |unit: &str| Caller {
            pid: std::process::id(),
            uid: 0,
            unit: Some(unit.to_owned()),
        };
        let mut server = Server::bind_private_for_test(
            &bus,
            SERVICE,
            TYPE,
            "memory",
            &[Writer::new("pai-thought.service", "root")],
            caller("pai-thought.service"),
        )
        .unwrap();
        let service = std::thread::spawn(move || {
            for text in ["- Likes tea.", "- Likes coffee."] {
                let req = server.recv(Duration::from_secs(3)).unwrap().unwrap();
                assert_eq!(req.body, Page::LearnedOf(ANA.into()).ask());
                server
                    .reply(req, Ok(json!({"page":"learned","text":text})))
                    .unwrap();
            }
        });
        const NAMED: &[Writer] = &[Writer::new("pai-memory.service", "root")];
        let mut list = Learned::asking(move |id| {
            let client = Client::new_private_from_naming(
                &bus,
                SERVICE,
                TYPE,
                "thought",
                NAMED,
                Box::new(move |_| Some(caller("pai-memory.service"))),
            )
            .unwrap();
            Learned::read(client, id)
        });
        let world = json!({"people":[{"person":ANA}]});
        for (n, text) in [(1, "Likes tea."), (2, "Likes coffee.")] {
            let began = std::time::Instant::now();
            list.follow(&world, Some(&mark(n)));
            let first = finish(&mut list).await.unwrap();
            let elapsed = began.elapsed();
            assert_eq!(first, pai_mind::learned_note(&[text.into()]));
            let began = std::time::Instant::now();
            list.follow(&world, None);
            assert_eq!(list.ready().await, Some(first.as_str()));
            eprintln!(
                "list {n} through private bus {elapsed:?}, reused {:?}",
                began.elapsed()
            );
        }
        service.join().unwrap();
    }

    fn mark(learned: u64) -> pai_msgs::MemoryPages {
        pai_msgs::MemoryPages {
            run: "a".into(),
            forgot: "1".into(),
            pages: pai_msgs::PageCounts {
                learned,
                ..Default::default()
            },
            at_us: 1,
        }
    }

    async fn finish(list: &mut Learned) -> Option<String> {
        tokio::time::timeout(Duration::from_secs(3), async {
            while list.reading.as_ref().is_some_and(|ask| !ask.is_finished()) {
                tokio::task::yield_now().await;
            }
            list.ready().await.map(str::to_owned)
        })
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn a_persons_list_follows_only_them_and_the_latest_correction() {
        let alone = json!({"people":[{"person":ANA}]});
        let mut list = Learned::asking({
            let replies = Mutex::new(vec![None, Some("corrected".into()), Some("first".into())]);
            move |id| {
                assert_eq!(id, ANA);
                replies.lock().unwrap().pop().unwrap()
            }
        });
        list.follow(&alone, Some(&mark(1)));
        assert_eq!(finish(&mut list).await.as_deref(), Some("first"));
        list.follow(&alone, Some(&mark(1)));
        assert!(list.reading.is_none());
        assert_eq!(list.ready().await, Some("first"));
        list.follow(&alone, Some(&mark(2)));
        assert_eq!(finish(&mut list).await.as_deref(), Some("corrected"));
        list.follow(
            &json!({"people":[{"person":ANA}, {"track":"visitor"}]}),
            None,
        );
        assert_eq!(list.ready().await, None);
        list.follow(&json!({"people":[{"track":"visitor"}]}), None);
        assert!(list.reading.is_none());
        list.follow(&alone, None);
        assert_eq!(
            finish(&mut list).await,
            None,
            "a failed read has no fallback"
        );
        list.follow(&alone, None);
        assert!(list.reading.is_none(), "wait for memory before retrying");
    }

    #[tokio::test]
    async fn a_late_answer_cannot_cross_a_change_of_person_or_a_forget() {
        const BEN: &str = "p-00000000000000bb";
        let alone = |id| json!({"people":[{"person":id}]});
        for next in [ANA, BEN] {
            let (release, wait) = std::sync::mpsc::channel();
            let wait = Mutex::new(Some(wait));
            let mut list = Learned::asking(move |id| {
                if let Some(wait) = wait.lock().unwrap().take() {
                    assert_eq!(id, ANA);
                    wait.recv_timeout(Duration::from_secs(3)).unwrap();
                    return Some("obsolete".into());
                }
                assert_eq!(id, next);
                Some("fresh".into())
            });
            list.follow(&alone(ANA), None);
            assert_eq!(list.ready().await, None, "the read cannot hold up the step");
            if next == ANA {
                list.forget();
            }
            list.follow(&alone(next), None);
            release.send(()).unwrap();
            assert_eq!(finish(&mut list).await, None);
            list.follow(&alone(next), None);
            assert_eq!(finish(&mut list).await.as_deref(), Some("fresh"));
        }
    }

    fn of(about: &str) -> MemoryOfPerson {
        MemoryOfPerson {
            about: about.into(),
            forgot: "17f".into(),
            ..Default::default()
        }
    }

    /// Memory is asked once for somebody in view, and from then on what it says is followed. After a
    /// forget it is asked anew, and what it said before is not told. While it doesn't answer it is
    /// asked again only when it is heard.
    #[tokio::test]
    async fn somebody_in_view_is_asked_for_once_and_followed_from_then_on() {
        let root = tempfile::Builder::new().prefix("tpp").tempdir_in("/tmp");
        let root = root.unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let answers = Arc::new(Mutex::new(vec![Some(of("- likes tea")), None]));
        let (given, asks) = (Arc::clone(&answers), Arc::new(Mutex::new(0)));
        let count = Arc::clone(&asks);
        let mut people = People::asking(&bus, move |id| {
            assert_eq!(id, ANA);
            *count.lock().unwrap() += 1;
            given.lock().unwrap().pop().flatten()
        });
        let ids =
            in_view(&json!({"people": [{"person": ANA}, {"person": "Ana"}, {"track": "f2"}]}));
        assert_eq!(ids, [ANA]);
        people.follow(&ids, false).await;
        assert_eq!(people.of(ANA), None, "memory didn't answer");
        people.follow(&ids, false).await;
        assert_eq!(*asks.lock().unwrap(), 1, "not asked again by itself");
        people.follow(&ids, true).await;
        let answered = async {
            while people.of(ANA).is_none() {
                tokio::task::yield_now().await;
                people.follow(&ids, false).await;
            }
        };
        let answered = tokio::time::timeout(Duration::from_secs(10), answered).await;
        answered.expect("memory's answer is taken in");
        assert_eq!(people.of(ANA), Some(of("- likes tea")));
        assert_eq!(*asks.lock().unwrap(), 2);

        let topic = pai_msgs::person_topic(ANA).unwrap();
        let declared = MemoryOfPerson::declaration();
        let mut memory = bus.publisher_declared(&topic, &declared, "memory").unwrap();
        memory.publish_json(1, &of("- likes coffee")).unwrap();
        // Nobody in view: it is followed all the same.
        people.follow(&[], true).await;
        assert_eq!(people.of(ANA), Some(of("- likes coffee")));

        // One said just before a forget goes with it.
        memory.publish_json(2, &of("- likes cocoa")).unwrap();
        people.forget();
        assert_eq!(people.of(ANA), None);
        answers.lock().unwrap().push(Some(of("")));
        people.follow(&ids, false).await;
        assert_eq!(people.of(ANA), Some(of("")), "asked anew");
        assert_eq!(*asks.lock().unwrap(), 3);
    }
    #[tokio::test]
    async fn a_delayed_page_or_private_answer_cannot_restore_a_forgotten_person() {
        let root = tempfile::Builder::new()
            .prefix("tpm")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut people = People::asking(&bus, |_| Some(of("old")));
        let ids = [ANA.to_owned()];
        people.follow(&ids, false).await;
        assert_eq!(people.of(ANA), Some(of("old")));
        let mut memory = bus
            .publisher_declared(
                &pai_msgs::person_topic(ANA).unwrap(),
                &MemoryOfPerson::declaration(),
                "memory",
            )
            .unwrap();
        people.after_forget_mark("2f");
        assert_eq!(people.of(ANA), None);
        people.follow(&ids, true).await;
        assert_eq!(
            people.of(ANA),
            None,
            "the service still returned the old page"
        );
        let new = MemoryOfPerson {
            forgot: "2f".into(),
            ..of("new")
        };
        memory.publish_json(1, &new).unwrap();
        people.follow(&ids, false).await;
        assert_eq!(people.of(ANA), Some(new.clone()));
        memory.publish_json(2, &of("old")).unwrap();
        people.follow(&ids, false).await;
        assert_eq!(people.of(ANA), Some(new.clone()));
        people.after_forget_mark("2f");
        assert_eq!(people.of(ANA), Some(new));
    }
}
