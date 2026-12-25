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

    fn read(&mut self) {
        let Some(said) = &mut self.said else { return };
        while let Ok(Some(message)) = said.recv(Duration::ZERO) {
            if let Ok(now) = message.parse() {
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

impl People {
    /// Their topics are on `bus`; memory's service is asked on `services`.
    pub fn new(bus: &Bus, services: &Bus) -> Self {
        let services = services.clone();
        Self::asking(bus, move |id| {
            let (name, kind) = (memory_page::SERVICE, memory_page::TYPE);
            let memory = &[crate::day::MEMORY];
            let mut client =
                Client::new_private_from(&services, name, kind, "thought", memory).ok()?;
            // Its own for each ask: a server answers an id it knows with what it answered then.
            let call = format!("in-view-{}", pai_bus::monotonic_us());
            let told = client.call(&call, &MemoryTold::ask(Some(id)), crate::day::WAIT);
            serde_json::from_value::<MemoryTold>(told.ok()?)
                .ok()?
                .person
        })
    }

    fn asking(
        bus: &Bus,
        ask: impl Fn(&str) -> Option<MemoryOfPerson> + Send + Sync + 'static,
    ) -> Self {
        Self {
            bus: bus.clone(),
            ask: Arc::new(ask),
            held: HashMap::new(),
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
                    held.now = told.ok().flatten();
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
                    held.now = told;
                }
            }
            held.read();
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
            held.read();
            (held.now, held.asked, held.asking) = (None, false, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Mutex;

    const ANA: &str = "p-0123456789abcdef";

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
}
