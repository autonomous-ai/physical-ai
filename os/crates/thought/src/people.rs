//! What memory has of the people in view (contract 0.245), by the world's part of each (`known/<id>`, 0.609), which has it from `pai-memory`.
//!
//! Memory's own service is asked where the world has no word of somebody yet, as they first come into view, and behind a forget: nothing held before it is told
//! again, and the world's part counts once it says what memory itself has answered since.
use pai_bus::Bus;
use pai_bus::service::Client;
use pai_msgs::{MemoryOfPerson, MemoryTold, WorldKnown, known, memory_page};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::task::JoinHandle;

type Asked = Arc<dyn Fn(&str) -> Option<MemoryOfPerson> + Send + Sync>;

/// One person: what the world says of them, and what memory itself answered.
#[derive(Default)]
struct Held {
    /// The part as the world gave it last, and the same as memory has it.
    part: Option<Value>,
    by_world: Option<MemoryOfPerson>,
    by_memory: Option<MemoryOfPerson>,
    /// A forget came, and the world hasn't said yet what memory has answered since: till then its part may be from before.
    behind_a_forget: bool,
    /// Whether memory was asked since they first came, or since the last forget.
    asked: bool,
    /// The world says another thing than memory did behind the forget: memory has the last word.
    again: bool,
    /// What was had of them is from a world that names them no more: it stands until memory has answered.
    unsure: bool,
    asking: Option<JoinHandle<Option<MemoryOfPerson>>>,
}

impl Held {
    fn now(&self) -> Option<&MemoryOfPerson> {
        match self.behind_a_forget {
            true => self.by_memory.as_ref(),
            false => self.by_world.as_ref().or(self.by_memory.as_ref()),
        }
    }

    /// Takes what the world says of them, by `newer`, whether it gives another part than the one it is handed.
    fn hears(&mut self, newer: impl Fn(&mut Option<Value>) -> bool) {
        let is_new = newer(&mut self.part);
        if is_new {
            let known = self.part.clone().map(serde_json::from_value::<WorldKnown>);
            self.by_world = known.and_then(Result::ok).map(Into::into);
        }
        self.agrees();
        self.again |= self.behind_a_forget && self.by_memory.is_some() && is_new;
    }

    /// The world counts again once it says what memory answered behind the forget.
    fn agrees(&mut self) {
        if let (true, Some(world), Some(own)) =
            (self.behind_a_forget, &self.by_world, &self.by_memory)
        {
            let known = |page: &MemoryOfPerson| WorldKnown::from(page.clone());
            self.behind_a_forget = known(world) != known(own);
        }
    }
}

/// Everybody seen and known since the start.
pub struct People {
    ask: Asked,
    held: HashMap<String, Held>,
    /// The latest mark on memory/pages, independent of the one-shot event.
    forgot: Option<String>,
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

impl People {
    /// Memory's service is asked on `services`.
    pub fn new(services: &Bus) -> Self {
        let services = services.clone();
        Self::asking(move |id| told(&services, Some(id))?.person)
    }

    fn asking(ask: impl Fn(&str) -> Option<MemoryOfPerson> + Send + Sync + 'static) -> Self {
        Self {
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
            held.behind_a_forget = true;
            held.by_memory.take_if(|own| own.forgot != mark);
        }
    }

    /// Takes in what the world says since, by `newer` of a part and what was had of it, and asks memory for whoever of `ids` nothing is known of. The first ask
    /// for somebody is waited for, as the step that tells they came should know them; a later one,
    /// made when memory `spoke` and they are still not known, is not.
    pub async fn follow(
        &mut self,
        ids: &[String],
        spoke: bool,
        newer: impl Fn(&str, &mut Option<Value>) -> bool,
    ) {
        for id in ids {
            self.held.entry(id.clone()).or_default();
        }
        for (id, held) in &mut self.held {
            held.hears(|had| newer(&WorldKnown::part(id), had));
        }
        for id in ids {
            let held = self.held.get_mut(id).expect("held");
            if held.asking.is_some() || held.now().is_some() {
                continue;
            }
            let first = !std::mem::replace(&mut held.asked, true);
            if first || spoke {
                let (ask, id) = (Arc::clone(&self.ask), id.clone());
                let mut asking = tokio::task::spawn_blocking(move || ask(&id));
                if first && let Ok(told) = tokio::time::timeout(crate::day::WAIT, &mut asking).await
                {
                    held.by_memory = after(&self.forgot, told.ok().flatten());
                } else {
                    held.asking = Some(asking);
                }
            }
        }
        for (id, held) in &mut self.held {
            if held.asking.as_ref().is_some_and(JoinHandle::is_finished) {
                let asking = held.asking.take().expect("under way");
                let told = after(&self.forgot, asking.await.ok().flatten());
                held.unsure &= told.is_none();
                held.by_memory = told.or(held.by_memory.take());
                held.agrees();
            }
            // Whoever has gone is asked about behind a forget too: what they left there is told when they come back.
            let unknown =
                spoke && (held.unsure || held.behind_a_forget && held.by_memory.is_none());
            if held.asking.is_none() && (std::mem::take(&mut held.again) || unknown) {
                let (ask, id) = (Arc::clone(&self.ask), id.clone());
                held.asking = Some(tokio::task::spawn_blocking(move || ask(&id)));
            }
        }
    }

    /// The world has a part of those in `named` and of nobody else. Of whom it had and has no more memory may have nothing left, or that world has just begun: memory itself says what there is, and
    /// what was had of them stands until it has, or whoever sits there would be a stranger for a second (Reviewer 4 on #13392, 1 January).
    pub fn are_named(&mut self, named: &[String]) {
        for (id, held) in &mut self.held {
            if held.by_world.is_some() && !named.contains(id) {
                held.part = None;
                // Behind a forget what the world had may be from before it, and isn't told.
                let had = held.by_world.take().filter(|_| !held.behind_a_forget);
                held.by_memory = had.or(held.by_memory.take());
                (held.again, held.unsure) = (true, true);
            }
        }
    }

    /// What memory has of `id`.
    pub fn of(&self, id: &str) -> Option<MemoryOfPerson> {
        self.held.get(id)?.now().cloned()
    }

    /// The newest lines of everybody it was told of, those who have gone as well: what they left there is known only after the talk.
    pub fn last_lines(&self) -> Vec<pai_msgs::LastLine> {
        let all = self.held.keys().filter_map(|id| self.of(id));
        all.flat_map(|of| of.last).collect()
    }

    /// A forget: nothing held, and no answer under way, is told again.
    pub fn forget(&mut self) {
        for held in self.held.values_mut() {
            (held.by_memory, held.asking) = (None, None);
            (held.asked, held.again, held.unsure) = (false, false, false);
            held.behind_a_forget = true;
        }
    }
}

/// An answer read under another mark than the newest may be from before the forget. The world's part has no mark, and `pai-world` has checked it.
fn after(mark: &Option<String>, told: Option<MemoryOfPerson>) -> Option<MemoryOfPerson> {
    told.filter(|page| {
        page.check().is_ok() && mark.as_ref().is_none_or(|mark| *mark == page.forgot)
    })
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
    use std::time::Duration;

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

    /// The world's parts as they stand, by the name of each.
    type Parts = Arc<Mutex<HashMap<String, Value>>>;

    fn newer(parts: &Parts) -> impl Fn(&str, &mut Option<Value>) -> bool + use<> {
        let parts = Arc::clone(parts);
        move |name, was| {
            let parts = parts.lock().unwrap();
            let is = parts.get(name);
            let newer = is.is_some() && is != was.as_ref();
            if newer {
                *was = is.cloned();
            }
            newer
        }
    }

    fn says(parts: &Parts, page: &MemoryOfPerson) {
        let part = serde_json::to_value(WorldKnown::from(page.clone())).unwrap();
        (parts.lock().unwrap()).insert(WorldKnown::part(ANA), part);
    }

    fn about(people: &People) -> Option<String> {
        people.of(ANA).map(|of| of.about)
    }

    /// Follows until nothing is asked any more.
    async fn settles(people: &mut People, ids: &[String], spoke: bool, parts: &Parts) {
        people.follow(ids, spoke, newer(parts)).await;
        let over = async {
            while people.held.values().any(|held| held.asking.is_some()) {
                tokio::task::yield_now().await;
                people.follow(ids, false, newer(parts)).await;
            }
        };
        let over = tokio::time::timeout(Duration::from_secs(10), over).await;
        over.expect("memory's answer is taken in");
    }

    /// Somebody the world has is asked of nobody, and what it says of them is followed, also once they have gone. Whom it has no word of memory is asked about, once by itself and again when it
    /// is heard.
    #[tokio::test]
    async fn somebody_in_view_is_known_by_the_world_and_memory_is_asked_where_it_cant_say() {
        let ids =
            in_view(&json!({"people": [{"person": ANA}, {"person": "Ana"}, {"track": "f2"}]}));
        assert_eq!(ids, [ANA]);
        let parts = Parts::default();
        let answers = Arc::new(Mutex::new(vec![Some(of("- likes tea")), None]));
        let (given, asks) = (Arc::clone(&answers), Arc::new(Mutex::new(0)));
        let count = Arc::clone(&asks);
        let mut people = People::asking(move |id| {
            assert_eq!(id, ANA);
            *count.lock().unwrap() += 1;
            given.lock().unwrap().pop().flatten()
        });
        settles(&mut people, &ids, false, &parts).await;
        assert_eq!(about(&people), None, "memory didn't answer");
        settles(&mut people, &ids, false, &parts).await;
        assert_eq!(*asks.lock().unwrap(), 1, "not asked again by itself");
        settles(&mut people, &ids, true, &parts).await;
        assert_eq!(about(&people).as_deref(), Some("- likes tea"));
        for (words, in_view) in [("- likes coffee", &ids[..]), ("- likes cocoa", &[])] {
            says(&parts, &of(words));
            settles(&mut people, in_view, true, &parts).await;
            assert_eq!(about(&people).as_deref(), Some(words));
        }
        assert_eq!(*asks.lock().unwrap(), 2, "the world has them");
    }

    /// Behind a forget the world's part may still be from before it: memory itself is asked, and the part counts again once it says the same. What memory learns in the same moment is never lost.
    #[tokio::test]
    async fn behind_a_forget_the_world_counts_once_it_says_what_memory_does() {
        let ids = [ANA.to_owned()];
        let (parts, memory) = (Parts::default(), Arc::new(Mutex::new(of("- likes tea"))));
        let (given, asks) = (Arc::clone(&memory), Arc::new(Mutex::new(0)));
        let count = Arc::clone(&asks);
        let mut people = People::asking(move |_| {
            *count.lock().unwrap() += 1;
            Some(given.lock().unwrap().clone())
        });
        says(&parts, &of("- likes tea"));
        settles(&mut people, &ids, false, &parts).await;
        assert_eq!(
            (about(&people).as_deref(), *asks.lock().unwrap()),
            (Some("- likes tea"), 0)
        );
        let now = |about: &str| MemoryOfPerson {
            forgot: "2f".into(),
            ..of(about)
        };
        // The mark comes first, or the forget itself. The service may still give the page from before.
        people.after_forget_mark("2f");
        assert_eq!(about(&people), None);
        settles(&mut people, &ids, true, &parts).await;
        assert_eq!(about(&people), None, "an answer under the mark before");
        people.forget();
        *memory.lock().unwrap() = now("");
        settles(&mut people, &ids, true, &parts).await;
        assert_eq!(about(&people).as_deref(), Some(""), "not the world's tea");
        // Memory has learned more, and the world has gone past what it answered: it is asked once more, and both agree.
        *memory.lock().unwrap() = now("- likes coffee");
        says(&parts, &now("- likes coffee"));
        settles(&mut people, &ids, false, &parts).await;
        assert_eq!(about(&people).as_deref(), Some("- likes coffee"));
        let asked = *asks.lock().unwrap();
        says(&parts, &now("- likes cocoa"));
        settles(&mut people, &ids, true, &parts).await;
        assert_eq!(about(&people).as_deref(), Some("- likes cocoa"));
        assert_eq!(*asks.lock().unwrap(), asked, "the world counts again");
        people.after_forget_mark("2f");
        assert_eq!(
            about(&people).as_deref(),
            Some("- likes cocoa"),
            "the same mark is no forget"
        );
    }

    /// Memory has nothing left of somebody, and the world takes their part away: the old one isn't told on. Memory is asked what there is.
    #[tokio::test]
    async fn whom_the_world_has_no_more_is_asked_about() {
        let (parts, ids) = (Parts::default(), [ANA.to_owned()]);
        let answers = Arc::new(Mutex::new(vec![Some(of("")), None]));
        let mut people = People::asking(move |_| answers.lock().unwrap().pop().flatten());
        says(&parts, &of("- likes tea"));
        settles(&mut people, &ids, false, &parts).await;
        people.are_named(&ids);
        assert_eq!(about(&people).as_deref(), Some("- likes tea"));
        parts.lock().unwrap().clear();
        people.are_named(&[]);
        assert_eq!(
            about(&people).as_deref(),
            Some("- likes tea"),
            "no stranger meanwhile"
        );
        // Memory is busy: it is asked again once it is heard.
        settles(&mut people, &ids, false, &parts).await;
        people.are_named(&[]);
        assert_eq!(about(&people).as_deref(), Some("- likes tea"));
        settles(&mut people, &ids, true, &parts).await;
        assert_eq!(about(&people).as_deref(), Some(""));
        // Behind a forget nothing that the world had is told.
        says(&parts, &of("- likes cocoa"));
        settles(&mut people, &ids, false, &parts).await;
        people.forget();
        people.are_named(&[]);
        assert_eq!(about(&people), None);
    }

    /// Whoever had gone as the forget came is known again too, by their last lines.
    #[tokio::test]
    async fn who_has_gone_is_asked_about_behind_a_forget() {
        let (parts, ids) = (Parts::default(), [ANA.to_owned()]);
        let mut people = People::asking(|_| Some(of("- likes tea")));
        settles(&mut people, &ids, false, &parts).await;
        people.forget();
        settles(&mut people, &[], false, &parts).await;
        assert_eq!(about(&people), None);
        settles(&mut people, &[], true, &parts).await;
        assert_eq!(about(&people).as_deref(), Some("- likes tea"));
    }
}
