//! Whom the lamp knows, today with the days before, and what it can do: the parts `known/<id>`, `today` and `can` (contract 0.609), of what memory and the
//! skills say of them. Memory's topics bring only what is said from now on, so each is listened to before memory is asked for what it is now.
//!
//! **A forget.** Memory moves its mark first, tells of the forget then, and says its pages again after that, each with the mark it was read under. So a page is
//! from after a forget for certain once memory has said, behind that forget, that the page's mark is the newest. Until then the part isn't gone through, and is
//! told to nobody.
use pai_bus::service::Client;
use pai_bus::{Bus, Message, Subscriber};
use pai_msgs::memory_told::{MEMORY_WRITERS, MemoryTold};
use pai_msgs::{
    MemoryOfPerson, MemoryPages, MemoryToday, MemoryWeek, SkillNow, SkillsBriefReply,
    SkillsBriefRequest, SkillsChanged, WorldCan, WorldKnown, WorldToday, memory_page,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// How long memory and the skills have for an answer, as for `pai-mind`. It is waited for on a thread of its own.
const WAIT: Duration = Duration::from_secs(2);

/// What is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Days,
    Person(String),
    Skills,
}

/// An answer to one.
#[derive(Clone, Debug)]
pub enum Told {
    Memory(Box<MemoryTold>),
    Skills(Box<SkillsBriefReply>),
}

/// Asks on the bus `services`, by the host's clock.
pub fn asks(services: Bus) -> impl Fn(&Ask) -> Option<Told> + Send + 'static {
    move |ask| {
        let call = format!("world-{}", pai_bus::monotonic_us());
        let (memory, kind) = (memory_page::SERVICE, memory_page::TYPE);
        match ask {
            Ask::Skills => {
                let (name, kind) = (SkillsBriefRequest::SERVICE, SkillsBriefRequest::STEM);
                let mut client =
                    Client::new_private(&services, name, kind, crate::PUBLISHER).ok()?;
                let all = serde_json::json!({"skill": "", "all": true});
                let reply = client.call(&call, &all, WAIT).ok()?;
                Some(Told::Skills(serde_json::from_value(reply).ok()?))
            }
            Ask::Days | Ask::Person(_) => {
                let who = match ask {
                    Ask::Person(id) => Some(id.as_str()),
                    _ => None,
                };
                let mut client = Client::new_private_from(
                    &services,
                    memory,
                    kind,
                    crate::PUBLISHER,
                    MEMORY_WRITERS,
                )
                .ok()?;
                let reply = client.call(&call, &MemoryTold::ask(who), WAIT).ok()?;
                Some(Told::Memory(serde_json::from_value(reply).ok()?))
            }
        }
    }
}

/// A page as memory last said it.
trait Page: DeserializeOwned {
    fn mark(&self) -> &str;
    fn fits(&self) -> bool;
}

macro_rules! page {
    ($($of:ty),*) => {$(
        impl Page for $of {
            fn mark(&self) -> &str {
                &self.forgot
            }
            fn fits(&self) -> bool {
                self.check().is_ok()
            }
        }
    )*};
}
page!(MemoryToday, MemoryWeek, MemoryOfPerson);

struct Followed<T> {
    said: Option<Subscriber>,
    /// The newest, and from when it is.
    now: Option<(T, u64)>,
}

impl<T: Page> Followed<T> {
    fn on(bus: &Bus, topic: &str, kind: &str) -> Self {
        let said = from(bus, topic, kind, MEMORY_WRITERS);
        if let Err(error) = &said {
            eprintln!("pai-world: a page of memory's is not followed: {error}");
        }
        Self {
            said: said.ok(),
            now: None,
        }
    }

    /// Whether it is another than before.
    fn is(&mut self, page: T, at_us: u64) -> bool {
        let newer = page.fits() && self.now.as_ref().is_none_or(|(_, at)| *at < at_us);
        if newer {
            self.now = Some((page, at_us));
        }
        newer
    }

    /// It under `mark`, the newest.
    fn under(&self, mark: &str) -> Option<&T> {
        (self.now.as_ref()).and_then(|(page, _)| (page.mark() == mark).then_some(page))
    }

    fn read(&mut self, mark: &mut Option<(String, u64)>) -> bool {
        let mut news = false;
        let said: Vec<_> = waiting(self.said.as_mut()).collect();
        for message in said {
            if let Ok(page) = message.parse::<T>() {
                marked(mark, page.mark(), message.header.at_us);
                news |= self.is(page, message.header.at_us);
            }
        }
        news
    }
}

/// From `writers` alone, as the kernel names them on a lamp.
fn from(
    bus: &Bus,
    topic: &str,
    kind: &str,
    writers: &'static [pai_bus::Writer],
) -> io::Result<Subscriber> {
    if cfg!(all(target_os = "linux", not(test))) {
        bus.subscribe_from(topic, crate::SUBSCRIBER, kind, writers)
    } else {
        bus.subscribe_typed(topic, crate::SUBSCRIBER, kind)
    }
}

fn waiting(said: Option<&mut Subscriber>) -> impl Iterator<Item = Message> + '_ {
    let mut said = said;
    std::iter::from_fn(move || said.as_mut()?.recv(Duration::ZERO).ok().flatten())
}

/// Memory's newest mark, and when it was said to be that.
fn marked(newest: &mut Option<(String, u64)>, mark: &str, at_us: u64) {
    if newest.as_ref().is_none_or(|(_, at)| *at <= at_us) {
        *newest = Some((mark.to_owned(), at_us));
    }
}

/// A start of the skills, and how often what they answer has changed since.
type Count = (String, u64);

/// What the three parts are made of.
pub struct Remembered {
    bus: Bus,
    pages: Option<Subscriber>,
    mark: Option<(String, u64)>,
    today: Followed<MemoryToday>,
    week: Followed<MemoryWeek>,
    people: BTreeMap<String, Followed<MemoryOfPerson>>,
    /// Memory's topics were looked through for whom it knows, and then the page of each of them was here. From then on whoever has no part is nobody it knows.
    looked_through: bool,
    everybody: bool,
    changed: Option<Subscriber>,
    /// The count of the skills' changes, and the one that `can` is from.
    skills: (Option<Count>, Option<Count>),
    /// The one they were asked under, whose answer is on its way.
    skills_asked: Option<Count>,
    can: Option<WorldCan>,
    /// How each skill stands, as they were last asked.
    stand: Option<BTreeMap<String, SkillNow>>,
    /// Asked and not answered yet, each with when.
    asked: Vec<(Ask, u64)>,
    ask: Sender<Ask>,
    told: Receiver<(Ask, Option<Told>)>,
    /// Something is another than what the parts have, or a forget came that they weren't gone through for.
    news: bool,
    forgot_us: Option<u64>,
}

impl Remembered {
    /// Memory's topics and the skills' are on `bus`; `asks` answers what they are now.
    pub fn on(bus: &Bus, asks: impl Fn(&Ask) -> Option<Told> + Send + 'static) -> io::Result<Self> {
        let (ask, to_ask) = channel::<Ask>();
        let (tell, told) = channel();
        std::thread::Builder::new()
            .name("world remembered".into())
            .spawn(move || {
                for one in to_ask {
                    let answer = asks(&one);
                    if tell.send((one, answer)).is_err() {
                        return;
                    }
                }
            })?;
        let (pages, changed) = (MemoryPages::TOPIC, SkillsChanged::TOPIC);
        Ok(Self {
            bus: bus.clone(),
            pages: from(bus, pages, MemoryPages::TYPE, MemoryPages::WRITERS).ok(),
            mark: None,
            today: Followed::on(bus, MemoryToday::TOPIC, MemoryToday::TYPE),
            week: Followed::on(bus, MemoryWeek::TOPIC, MemoryWeek::TYPE),
            people: BTreeMap::new(),
            looked_through: false,
            everybody: false,
            changed: from(bus, changed, SkillsChanged::TYPE, SkillsChanged::WRITERS).ok(),
            skills: (None, None),
            skills_asked: None,
            can: None,
            stand: None,
            asked: Vec::new(),
            ask,
            told,
            news: false,
            forgot_us: None,
        })
    }

    /// How the skills stand, for `signals.now`; none before they have said it.
    pub fn skills(&self) -> Option<&BTreeMap<String, SkillNow>> {
        self.stand.as_ref()
    }

    /// What wakes the loop, beside its own.
    pub fn ears(&self) -> impl Iterator<Item = &Subscriber> {
        let days = [
            &self.pages,
            &self.changed,
            &self.today.said,
            &self.week.said,
        ];
        let people = self.people.values().map(|one| &one.said);
        days.into_iter().chain(people).flatten()
    }

    fn asks(&mut self, ask: Ask, now_us: u64) {
        if !self.asked.iter().any(|(asked, _)| *asked == ask) && self.ask.send(ask.clone()).is_ok()
        {
            self.asked.push((ask, now_us));
        }
    }

    /// Takes in what was said since. Memory says each second which mark is the newest: then, and on no clock of its own, it is asked for whatever isn't had under
    /// that mark, as it is at the start and where a message was lost.
    pub fn look(&mut self, now_us: u64) {
        let mut second = false;
        for message in waiting(self.pages.as_mut()) {
            if let Ok(pages) = message.parse::<MemoryPages>() {
                let was = self.mark.take();
                marked(&mut self.mark, &pages.forgot, message.header.at_us);
                // By this word the pages of that mark may be sure now.
                self.news |= was.is_none_or(|(mark, at)| {
                    mark != pages.forgot || self.forgot_us.is_some_and(|forgot| at < forgot)
                });
                second = true;
            }
        }
        self.news |= self.today.read(&mut self.mark);
        self.news |= self.week.read(&mut self.mark);
        for one in self.people.values_mut() {
            self.news |= one.read(&mut self.mark);
        }
        let mut counted = false;
        for message in waiting(self.changed.as_mut()) {
            if let Ok(changed) = message.parse::<SkillsChanged>() {
                (self.skills.0, counted) = (Some((changed.run, changed.n)), true);
            }
        }
        self.answers();
        if second {
            self.whoever_is_new();
            self.asks_for_what_is_missing(now_us);
        }
        // They say it each second too: so one that wasn't answered is asked again.
        if counted && self.skills.0 != self.skills.1 {
            if !self.asked.iter().any(|(asked, _)| *asked == Ask::Skills) {
                self.skills_asked.clone_from(&self.skills.0);
            }
            self.asks(Ask::Skills, now_us);
        }
    }

    fn answers(&mut self) {
        while let Ok((ask, answer)) = self.told.try_recv() {
            let at = (self.asked.iter()).position(|(asked, _)| *asked == ask);
            let Some((_, at_us)) = at.map(|at| self.asked.remove(at)) else {
                continue;
            };
            match (ask, answer) {
                (Ask::Days, Some(Told::Memory(told))) => {
                    marked(&mut self.mark, &told.today.forgot, at_us);
                    self.news |= self.today.is(told.today, at_us) | self.week.is(told.week, at_us);
                }
                (Ask::Person(id), Some(Told::Memory(told))) => {
                    if let (Some(page), Some(one)) = (told.person, self.people.get_mut(&id)) {
                        marked(&mut self.mark, &page.forgot, at_us);
                        self.news |= one.is(page, at_us);
                    }
                }
                (Ask::Skills, Some(Told::Skills(told))) if told.check().is_ok() => {
                    // Did they change once more meanwhile, they are asked again as they say their count next.
                    self.skills.1 = self.skills_asked.take();
                    self.stand = Some(SkillNow::of(&told.skills));
                    let can = Some(WorldCan::of(&told.skills));
                    self.news |= self.can != can;
                    self.can = can;
                }
                // Asked again at memory's next word, or the skills'.
                _ => {}
            }
        }
    }

    /// Everybody who has a topic of memory's.
    fn whoever_is_new(&mut self) {
        self.looked_through = true;
        let Ok(names) = std::fs::read_dir(self.bus.root().join(pai_msgs::PEOPLE_TOPICS)) else {
            return;
        };
        for name in names.filter_map(|one| one.ok()?.file_name().into_string().ok()) {
            let topic = format!("{}/{name}", pai_msgs::PEOPLE_TOPICS);
            if let Some(id) = pai_msgs::person_of_topic(&topic)
                && !self.people.contains_key(&id)
            {
                let one = Followed::on(&self.bus, &topic, MemoryOfPerson::TYPE);
                self.people.insert(id, one);
            }
        }
    }

    fn asks_for_what_is_missing(&mut self, now_us: u64) {
        let Some((mark, _)) = self.mark.clone() else {
            return;
        };
        let nobody = |one: &Followed<MemoryOfPerson>| one.under(&mark).is_none();
        let people: Vec<_> = (self.people.iter())
            .filter(|(_, one)| nobody(one))
            .map(|(id, _)| Ask::Person(id.clone()))
            .collect();
        let days = self.today.under(&mark).is_none() || self.week.under(&mark).is_none();
        for ask in days.then_some(Ask::Days).into_iter().chain(people) {
            self.asks(ask, now_us);
        }
    }

    /// Each part that is to be set, by its name, where `forgot_us` is the newest forget the world knows of; without a body there is none any more.
    pub fn parts(&mut self, forgot_us: Option<u64>) -> Vec<(String, Option<Value>)> {
        if !std::mem::take(&mut self.news) && self.forgot_us == forgot_us {
            return Vec::new();
        }
        let mut parts = Vec::new();
        self.forgot_us = forgot_us;
        // No words of a person's: a forget has nothing to take from it.
        if let Some(can) = &self.can {
            parts.push((WorldCan::PART.to_owned(), serde_json::to_value(can).ok()));
        }
        let sure = |(_, at): &&(String, u64)| forgot_us.is_none_or(|forgot| *at >= forgot);
        let Some((mark, _)) = self.mark.as_ref().filter(sure) else {
            return parts;
        };
        // The day comes with everybody and not before: whoever goes by the parts takes one who isn't named for somebody of whom nothing is known.
        self.everybody |=
            self.looked_through && (self.people.values()).all(|one| one.under(mark).is_some());
        if let (Some(today), Some(week)) = (self.today.under(mark), self.week.under(mark))
            && self.everybody
        {
            let today = WorldToday::of(today.clone(), week.clone());
            parts.push((
                WorldToday::PART.to_owned(),
                serde_json::to_value(today).ok(),
            ));
        }
        for (id, one) in &self.people {
            if let Some(page) = one.under(mark) {
                // That they are the owner, or may have set the lamp up, is something, also with no name and no word of them yet.
                let known = (page.owner || page.may_have_set_up || !page.nothing_known())
                    .then(|| WorldKnown::from(page.clone()));
                let known = known.and_then(|known| serde_json::to_value(known).ok());
                parts.push((WorldKnown::part(id), known));
            }
        }
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::Parts;
    use pai_bus::{Kind, Publisher};
    use pai_msgs::memory_told::{Chapter, LAST_BYTES, LAST_LINES, LastLine, WEEK_BYTES, WeekDay};
    use pai_msgs::{WorldPart, person_topic};
    use serde_json::json;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    const ANA: &str = "p-0123456789abcdef";
    const BEN: &str = "p-fedcba9876543210";
    /// Memory and the skills, as they are asked: what they hold now, and what they were asked.
    type Says = Arc<Mutex<Holds>>;

    #[derive(Default)]
    struct Holds {
        days: MemoryTold,
        people: BTreeMap<String, MemoryOfPerson>,
        skills: Vec<pai_msgs::SkillListed>,
        asked: Vec<Ask>,
    }

    struct Rig {
        _root: tempfile::TempDir,
        bus: Bus,
        says: Says,
        it: Remembered,
        out: BTreeMap<String, Publisher>,
    }

    impl Rig {
        fn new() -> Self {
            let root = (tempfile::Builder::new().prefix("wrm"))
                .tempdir_in("/tmp")
                .unwrap();
            let bus = Bus::new(root.path()).unwrap();
            let says = Says::default();
            let it = Self::begun(&bus, &says);
            Self {
                _root: root,
                bus,
                says,
                it,
                out: BTreeMap::new(),
            }
        }

        fn begun(bus: &Bus, says: &Says) -> Remembered {
            let says = Arc::clone(says);
            Remembered::on(bus, move |ask| {
                let mut says = says.lock().unwrap();
                says.asked.push(ask.clone());
                Some(match ask {
                    Ask::Skills => Told::Skills(Box::new(SkillsBriefReply {
                        brief: None,
                        skills: says.skills.clone(),
                    })),
                    Ask::Days => Told::Memory(Box::new(says.days.clone())),
                    Ask::Person(id) => Told::Memory(Box::new(MemoryTold {
                        person: says.people.get(id).cloned(),
                        ..says.days.clone()
                    })),
                })
            })
            .unwrap()
        }

        fn says(&mut self, topic: &str, kind: &str, at_us: u64, body: Value) {
            if !self.out.contains_key(topic) {
                let declared = pai_bus::Declaration::new(kind, 1, Kind::Latest);
                let out = self.bus.publisher_declared(topic, &declared, "memory");
                self.out.insert(topic.to_owned(), out.unwrap());
            }
            let out = self.out.get_mut(topic).unwrap();
            out.publish_json(at_us, &body).unwrap();
        }

        /// What memory answers of `id`.
        fn knows(&self, id: &str, page: MemoryOfPerson) {
            self.says.lock().unwrap().people.insert(id.to_owned(), page);
        }

        fn mark(&mut self, mark: &str, at_us: u64) {
            let pages = pai_msgs::PageCounts::default();
            let body = json!({"run": "a1", "pages": pages, "forgot": mark, "at_us": at_us});
            self.says(MemoryPages::TOPIC, MemoryPages::TYPE, at_us, body);
        }

        fn day(&mut self, text: &str, mark: &str, at_us: u64) {
            let today = json!(day(text, mark));
            self.says(MemoryToday::TOPIC, MemoryToday::TYPE, at_us, today);
            let week = json!({"days": [], "forgot": mark});
            self.says(MemoryWeek::TOPIC, MemoryWeek::TYPE, at_us, week);
        }

        /// The parts as they come until `name` is among them, or all that come in a while where it doesn't.
        fn until(
            &mut self,
            name: &str,
            now_us: u64,
            forgot_us: Option<u64>,
        ) -> BTreeMap<String, Option<Value>> {
            let (mut all, until) = (BTreeMap::new(), Instant::now() + Duration::from_secs(3));
            while !all.contains_key(name) && Instant::now() < until {
                self.it.look(now_us);
                all.extend(self.it.parts(forgot_us));
                std::thread::sleep(Duration::from_millis(1));
            }
            all
        }

        /// All that waits is taken in, and an answer as well.
        fn settled(
            &mut self,
            now_us: u64,
            forgot_us: Option<u64>,
        ) -> BTreeMap<String, Option<Value>> {
            let mut all = BTreeMap::new();
            for _ in 0..50 {
                self.it.look(now_us);
                all.extend(self.it.parts(forgot_us));
                std::thread::sleep(Duration::from_millis(1));
            }
            all
        }
    }

    fn day(text: &str, mark: &str) -> MemoryToday {
        MemoryToday {
            day: "2026-12-31".into(),
            text: text.into(),
            asked: Vec::new(),
            forgot: mark.into(),
        }
    }

    fn of(about: &str, mark: &str) -> MemoryOfPerson {
        MemoryOfPerson {
            about: about.into(),
            forgot: mark.into(),
            ..MemoryOfPerson::default()
        }
    }

    /// Begun late, it has all by asking; what is said since comes by itself; and nothing is asked twice while nothing is missing.
    #[test]
    fn it_asks_for_what_it_missed_and_then_hears_what_changes() {
        let mut rig = Rig::new();
        rig.says.lock().unwrap().days = MemoryTold {
            today: day("- they sang", "17f"),
            week: MemoryWeek {
                earlier: None,
                days: Vec::new(),
                forgot: "17f".into(),
            },
            person: None,
        };
        rig.knows(ANA, of("likes tea", "17f"));
        let person = person_topic(ANA).unwrap();
        rig.says(&person, MemoryOfPerson::TYPE, 1, json!(of("older", "17e")));
        rig.mark("17f", 10);
        let ana = WorldKnown::part(ANA);
        let mut parts = rig.until(&ana, 20, None);
        parts.extend(rig.settled(20, None));
        assert_eq!(parts["today"].as_ref().unwrap()["text"], "- they sang");
        assert_eq!(parts[&ana], Some(json!({"about": "likes tea"})));
        rig.says(
            &person,
            MemoryOfPerson::TYPE,
            30,
            json!(of("likes cocoa", "17f")),
        );
        rig.mark("17f", 31);
        let parts = rig.until(&ana, 32, None);
        assert_eq!(parts[&ana], Some(json!({"about": "likes cocoa"})));
        rig.mark("17f", 41);
        assert!(rig.settled(42, None).is_empty(), "the same is no news");
        assert_eq!(rig.says.lock().unwrap().asked.len(), 2, "one ask for each");
    }

    /// Begun anew, it has the day at once and her page a moment later: till then nobody is told the day, so that she isn't taken for a stranger.
    #[test]
    fn the_day_is_not_told_before_everybody_memory_knows_is_here() {
        let mut rig = Rig::new();
        let ana = person_topic(ANA).unwrap();
        // Her topic is there, and what stands on it is from before the newest mark.
        rig.says(&ana, MemoryOfPerson::TYPE, 1, json!(of("older", "17e")));
        rig.day("- they sang", "17f", 10);
        rig.mark("17f", 11);
        let none = rig.settled(12, None);
        assert!(none.is_empty(), "{none:?}");
        rig.says(
            &ana,
            MemoryOfPerson::TYPE,
            20,
            json!(of("likes tea", "17f")),
        );
        rig.mark("17f", 21);
        let parts = rig.until("today", 22, None);
        assert_eq!(
            parts[&WorldKnown::part(ANA)],
            Some(json!({"about": "likes tea"}))
        );
    }

    /// Behind a forget nothing is given before it is certain to be from after it, in whichever order memory's words come.
    #[test]
    fn a_forget_is_gone_through_before_any_of_it_is_told() {
        // The mark and the page it was read under may come before the forget's own word, or behind it.
        for page_at in [95, 105] {
            let mut rig = Rig::new();
            rig.day("- the code is 4", "17f", 10);
            rig.mark("17f", 11);
            assert!(rig.until("today", 12, None).contains_key("today"));
            // "Forget that", told at 100, and none of the pages is of the new mark yet.
            let none = rig.settled(101, Some(100));
            assert!(!none.contains_key("today"), "{none:?}");
            rig.day("- they sang", "180", page_at);
            let before = rig.settled(106, Some(100));
            assert_eq!(before.contains_key("today"), page_at > 100);
            rig.mark("180", 110);
            let mut parts = rig.settled(111, Some(100));
            parts.extend(before);
            assert_eq!(parts["today"].as_ref().unwrap()["text"], "- they sang");
        }
    }

    /// Nothing of the day changed by the forget: its part is gone through and keeps its number.
    #[test]
    fn a_page_that_a_forget_left_as_it_was_keeps_its_number() {
        let mut rig = Rig::new();
        let parts = Parts::new(7);
        let say = |rig: &mut Rig, now_us, forgot_us| {
            parts.knows(forgot_us);
            for (name, body) in rig.settled(now_us, forgot_us) {
                assert!(parts.is(&name, body.unwrap(), forgot_us));
            }
            let said = parts.unsaid().into_iter();
            said.map(|part| (part.name, part.n, part.forgot_us))
                .collect::<Vec<_>>()
        };
        rig.day("- they sang", "17f", 10);
        rig.mark("17f", 11);
        assert_eq!(say(&mut rig, 12, None), [("today".to_owned(), 1, None)]);
        rig.day("- they sang", "180", 105);
        rig.mark("180", 106);
        assert_eq!(
            say(&mut rig, 107, Some(100)),
            [("today".to_owned(), 1, Some(100))]
        );
    }

    /// Somebody whom memory was told to forget has no part any more, and one who is met later gets one.
    #[test]
    fn somebody_forgotten_has_no_part_and_somebody_new_gets_one() {
        let mut rig = Rig::new();
        let (ana, ben) = (person_topic(ANA).unwrap(), person_topic(BEN).unwrap());
        let kind = MemoryOfPerson::TYPE;
        rig.says(&ana, kind, 1, json!(of("likes tea", "17f")));
        rig.knows(ANA, of("likes tea", "17f"));
        rig.mark("17f", 10);
        let name = WorldKnown::part(ANA);
        assert!(rig.until(&name, 11, None)[&name].is_some());
        rig.knows(ANA, of("", "180"));
        rig.knows(BEN, of("has a boat", "180"));
        rig.says(&ana, kind, 21, json!(of("", "180")));
        rig.says(&ben, kind, 22, json!(of("has a boat", "180")));
        rig.mark("180", 23);
        let other = WorldKnown::part(BEN);
        let mut parts = rig.until(&other, 24, Some(20));
        parts.extend(rig.settled(24, Some(20)));
        assert_eq!(parts[&name], None);
        assert_eq!(parts[&other], Some(json!({"about": "has a boat"})));
        let owner = MemoryOfPerson {
            owner: true,
            ..of("", "180")
        };
        rig.says(&ana, kind, 31, json!(owner));
        let parts = rig.until(&name, 32, Some(20));
        assert_eq!(parts[&name], Some(json!({"owner": true})));
        // The first days with a new lamp: nobody is known to be its owner yet, and it may be them.
        let may_be = MemoryOfPerson {
            may_have_set_up: true,
            ..of("", "180")
        };
        rig.says(&ana, kind, 41, json!(may_be));
        let parts = rig.until(&name, 42, Some(20));
        assert_eq!(parts[&name], Some(json!({"may_have_set_up": true})));
    }

    /// The skills are asked for as they say that something changed, and how one stands is no news of what it can do.
    #[test]
    fn what_it_can_do_stays_the_same_however_a_skill_stands() {
        let skill = |did_ms: Option<u64>| -> pai_msgs::SkillListed {
            serde_json::from_value(
                json!({"skill": "drink-water", "does": "Reminds them to drink.", "did_ms": did_ms}),
            )
            .unwrap()
        };
        let mut rig = Rig::new();
        let kind = SkillsChanged::TYPE;
        let changed = |n: u64| json!({"run": "b2", "n": n, "at_us": 5});
        rig.says.lock().unwrap().skills = vec![skill(None)];
        rig.says(SkillsChanged::TOPIC, kind, 5, changed(1));
        let parts = rig.until("can", 6, None);
        let can = json!({"skills": [{"skill": "drink-water", "does": "Reminds them to drink."}]});
        assert_eq!(parts["can"], Some(can));
        rig.says.lock().unwrap().skills = vec![skill(Some(1_798_000_000_000))];
        rig.says(SkillsChanged::TOPIC, kind, 7, changed(2));
        assert!(rig.settled(8, None).is_empty());
        let stands = SkillNow {
            did_ms: Some(1_798_000_000_000),
            ..SkillNow::default()
        };
        assert_eq!(rig.it.skills().unwrap()["drink-water"], stands);
        assert_eq!(rig.says.lock().unwrap().asked, [Ask::Skills, Ask::Skills]);
    }

    /// A skill comes while the skills are being asked: the answer is from before it, so they are asked once more under the count that came meanwhile.
    #[test]
    fn a_skill_that_came_while_they_were_asked_is_asked_for_too() {
        let skill = |name: &str| -> pai_msgs::SkillListed {
            serde_json::from_value(json!({"skill": name, "does": "Something."})).unwrap()
        };
        let mut rig = Rig::new();
        let (answers, waits) = channel::<Vec<pai_msgs::SkillListed>>();
        rig.it = Remembered::on(&rig.bus, move |_| {
            let skills = waits.recv().ok()?;
            Some(Told::Skills(Box::new(SkillsBriefReply {
                brief: None,
                skills,
            })))
        })
        .unwrap();
        let changed = |n: u64| json!({"run": "b2", "n": n, "at_us": 5});
        let kind = SkillsChanged::TYPE;
        rig.says(SkillsChanged::TOPIC, kind, 5, changed(1));
        rig.it.look(6);
        rig.says(SkillsChanged::TOPIC, kind, 7, changed(2));
        rig.it.look(8);
        answers.send(vec![skill("drink-water")]).unwrap();
        assert!(rig.until("can", 9, None).contains_key("can"));
        // They say their count each second, changed or not.
        rig.says(SkillsChanged::TOPIC, kind, 10, changed(2));
        answers
            .send(vec![skill("drink-water"), skill("stretch")])
            .unwrap();
        let parts = rig.until("can", 11, None);
        let can = parts.get("can").cloned().flatten();
        assert_eq!(can.unwrap()["skills"].as_array().unwrap().len(), 2);
    }

    /// The longest that memory says of a day and of a person, each with a hundred wishes at their longest, fits its part.
    #[test]
    fn the_longest_fit_and_one_still_longer_is_none_rather_than_the_one_before() {
        let wish = |id| pai_msgs::memory_asked::Asked {
            until_unix_ms: Some(1_798_000_000_000),
            ..pai_msgs::memory_asked::Asked::of_kept(id, &"w".repeat(300))
        };
        let asked = |n| (0..n).map(wish).collect::<Vec<_>>();
        let page = "x".repeat(memory_page::MOST_BYTES);
        let days = WeekDay {
            day: "2026-12-30".into(),
            text: "y".repeat(WEEK_BYTES),
        };
        let today = WorldToday::of(
            MemoryToday {
                asked: asked(100),
                ..day(&page, "17f")
            },
            MemoryWeek {
                earlier: None,
                days: vec![days],
                forgot: "17f".into(),
            },
        );
        let line = LastLine {
            at_unix_ms: 1_798_000_000_000,
            heard: "h".repeat(LAST_BYTES),
            said: "s".repeat(LAST_BYTES),
            left: true,
        };
        let known = |wishes| {
            WorldKnown::from(MemoryOfPerson {
                week: Some(Chapter {
                    from: "2026-12-21".into(),
                    to: "2026-12-27".into(),
                    text: page.clone(),
                }),
                last: vec![line.clone(); LAST_LINES],
                asked: asked(wishes),
                ..of(&"a".repeat(pai_msgs::memory_told::ABOUT_BYTES), "17f")
            })
        };
        let parts = Parts::new(7);
        let ana = WorldKnown::part(ANA);
        assert!(parts.is(WorldToday::PART, json!(today), None));
        assert!(parts.is(&ana, json!(known(100)), None));
        assert!(!parts.is(&ana, json!(known(400)), None));
        parts.gone(&ana);
        assert!(!parts.named().unwrap().n.contains_key(&ana));
        let bytes = |body: &Value| serde_json::to_vec(body).unwrap().len();
        assert!(bytes(&json!(known(100))) < WorldPart::BYTES_MOST);
    }

    /// Whoever was forgotten while this program was gone: the bus still keeps their part, and it is emptied.
    #[test]
    fn a_part_left_by_an_earlier_start_is_emptied_once_nobody_is_known_there() {
        let parts = Parts::new(9);
        let (ana, ben) = (WorldKnown::part(ANA), WorldKnown::part(BEN));
        parts.left(vec![ana.clone(), ben.clone()]);
        assert!(parts.is(&ben, json!({"about": "has a boat"}), None));
        for _ in 0..2 {
            parts.gone(&ana);
        }
        let said = parts.unsaid();
        let said: Vec<_> = (said.iter())
            .map(|part| (part.name.as_str(), part.body.is_null()))
            .collect();
        assert_eq!(said, [(ana.as_str(), true), (ben.as_str(), false)]);
        assert_eq!(parts.named().unwrap().n.len(), 1);
    }
}
