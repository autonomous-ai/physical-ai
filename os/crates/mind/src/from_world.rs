//! What the talk takes from `world/state`, as the very messages its own topics gave it: a line heard, a line of the lamp's, how
//! the work stands, what is due, what the voice is at. What reads them knows nothing of the world.
use pai_msgs::{
    Happened, HearingLine, ScheduleDue, ScheduleNotice, ScheduleStands, ScheduleTold, TaskWork,
    TasksFrom, TasksProgress, VoiceNow, WorldHappened,
};
use serde::Deserialize;
use std::collections::{BTreeMap, VecDeque};

/// The world's list of what happened, by far the longest of all it says: read by the one who goes through it alone.
#[derive(Default, Deserialize)]
pub(crate) struct WhatHappened {
    #[serde(default)]
    pub(crate) happened: Option<WorldHappened>,
}

/// What of `world/state` stands. The rest of it is passed over, as three threads read this ten times a second.
#[derive(Default, Deserialize)]
pub(crate) struct WhatStands {
    #[serde(default)]
    signals: Option<Signals>,
    #[serde(default, rename = "self")]
    lamp: Option<Lamp>,
}

#[derive(Default, Deserialize)]
struct Signals {
    #[serde(default)]
    voice: Option<VoiceNow>,
    #[serde(default)]
    schedule: Option<ScheduleStands>,
    #[serde(default)]
    due: Option<ScheduleNotice>,
    #[serde(default)]
    told: Vec<ScheduleTold>,
}

#[derive(Default, Deserialize)]
struct Lamp {
    #[serde(default)]
    tasks: Option<Vec<TaskWork>>,
    #[serde(default)]
    tasks_from: Option<TasksFrom>,
}

/// Something said, by whom, and when it was told.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Told {
    Heard(u64, Box<HearingLine>),
    Said(u64, Spoken),
}

/// A line of the lamp's as the talk keeps it: of `voice/line` what it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Spoken {
    /// All that was written for it, heard or not.
    pub text: String,
    pub by: pai_msgs::LineBy,
    pub app: Option<String>,
    pub own: Option<pai_msgs::OwnLine>,
    pub answers: Option<String>,
    pub ask: Option<String>,
    /// It was cut by the time it was told.
    pub cut: bool,
}

/// Which entries of the list were taken, so that each comes once however often the world is said.
#[derive(Default)]
pub(crate) struct Taken {
    /// The last number taken. Those of the list as it was first seen are from before: they come too, and whoever reads them
    /// knows by their time.
    n: u64,
    /// How the second reading of each line stood as it was taken last, by its number. A line that is over is called only then, or
    /// without its name, and read again from there on: that one was taken with no second reading in sight.
    again: BTreeMap<u64, Option<pai_msgs::ReadAgain>>,
    /// The asks of what nobody heard a word of: it has no entry of its own.
    unheard: VecDeque<String>,
}

impl Taken {
    /// What is new in `happened`, the oldest first.
    pub(crate) fn news(&mut self, happened: &WorldHappened) -> Vec<Told> {
        // The world began again without its last picture: it counts from the start.
        if happened.n < self.n {
            *self = Self::default();
        }
        let mut news = Vec::new();
        for entry in &happened.entries {
            let new = entry.n > self.n;
            let again = entry.heard.as_ref().map(|heard| heard.again);
            if let Some(again) = again
                && (new || self.again.get(&entry.n).is_some_and(|had| *had != again))
                && let Some(line) = entry.line()
            {
                self.again.insert(entry.n, again);
                news.push(Told::Heard(entry.at_us, Box::new(line)));
            }
            if new && let Some(said) = spoken(entry, &happened.unheard) {
                // Cut since, `at_us` is when it was cut.
                news.push(Told::Said(entry.since_us, said));
            }
        }
        // Forgotten, or gave way: its second reading comes to nobody.
        (self.again).retain(|n, _| happened.entries.iter().any(|entry| entry.n == *n));
        for written in &happened.unheard {
            let (Some(ask), Some(said)) = (&written.r#ref, &written.said) else {
                continue;
            };
            let told = written.n > 0 && written.n <= self.n;
            let heard = (happened.entries.iter())
                .any(|entry| entry.said.is_some() && entry.r#ref.as_ref() == Some(ask));
            if told || heard || self.unheard.contains(ask) || said.text.is_empty() {
                continue;
            }
            self.unheard.push_back(ask.clone());
            if self.unheard.len() > WorldHappened::ENTRIES_MOST {
                self.unheard.pop_front();
            }
            news.extend(spoken(written, &[]).map(|said| Told::Said(written.since_us, said)));
        }
        self.n = happened.n;
        news
    }
}

/// What the lamp said in `entry`, whole: where it was cut, as it was written.
fn spoken(entry: &Happened, unheard: &[Happened]) -> Option<Spoken> {
    let said = entry.said.as_ref()?;
    let written = (unheard.iter())
        .find(|one| one.r#ref.is_some() && one.r#ref == entry.r#ref)
        .and_then(|one| one.said.as_ref());
    Some(Spoken {
        text: written.unwrap_or(said).text.clone(),
        by: said.by,
        app: said.app.clone(),
        own: said.own,
        answers: said.answers.clone(),
        ask: entry.r#ref.clone(),
        cut: said.cut,
    })
}

impl WhatStands {
    pub(crate) fn voice(&self) -> Option<&VoiceNow> {
        self.signals.as_ref()?.voice.as_ref()
    }

    /// `tasks/progress`, while the tasks part says anything.
    pub(crate) fn works(&self) -> Option<TasksProgress> {
        let lamp = self.lamp.as_ref()?;
        let from = lamp.tasks_from.clone()?;
        Some(TasksProgress {
            store_id: from.store_id,
            since_us: from.since_us,
            tasks: lamp.tasks.clone()?,
        })
    }

    /// `schedule/due` itself, while the schedule says anything. Its clock is the world's, and how late a notice is by now stands
    /// nowhere in it: whoever tells one asks the schedule for it.
    pub(crate) fn schedule_due(&self, at_us: u64) -> Option<ScheduleDue> {
        let signals = self.signals.as_ref()?;
        let ScheduleStands {
            store_id,
            revision,
            enabled,
            ready,
            pending,
            waiting_for_clock,
            skill,
            yours,
            missed_skill,
        } = signals.schedule.clone()?;
        let due = ScheduleDue {
            stamp: pai_msgs::ClockStamp {
                clock_id: "world".to_owned(),
                at_us,
                sequence: 0,
            },
            store_id,
            revision,
            enabled,
            ready,
            pending,
            waiting_for_clock,
            oldest: signals.due.clone(),
            told: signals.told.clone(),
            skill,
            yours,
            missed_skill,
        };
        due.check().is_ok().then_some(due)
    }

    /// Which run of the tasks part said [`Self::works`].
    pub(crate) fn works_by(&self) -> Option<&str> {
        self.lamp.as_ref()?.tasks_from.as_ref()?.boot.as_deref()
    }
}

/// `world/state` for the thread `name`: on a lamp from `pai-world` alone, checked by the kernel, as what it is told there can set
/// the lamp to work.
#[cfg(all(target_os = "linux", not(test)))]
pub(crate) fn subscribe(bus: &pai_bus::Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    const WORLD: &[pai_bus::service::Writer] =
        &[pai_bus::service::Writer::new("pai-world.service", "pai")];
    bus.subscribe_from(crate::WORLD_TOPIC, name, "pai_msgs/WorldState", WORLD)
}

#[cfg(not(all(target_os = "linux", not(test))))]
pub(crate) fn subscribe(bus: &pai_bus::Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe(crate::WORLD_TOPIC, name)
}

/// One thing that stands in the world, for a reader that is to have it as it changes and again each second: the world itself is
/// said ten times a second, and most of that is of other things.
pub(crate) struct Standing<T> {
    last: Option<T>,
    given: std::time::Instant,
}

impl<T: Clone + PartialEq> Standing<T> {
    const AGAIN: std::time::Duration = std::time::Duration::from_secs(1);

    pub(crate) fn new() -> Self {
        Self {
            last: None,
            given: std::time::Instant::now(),
        }
    }

    /// `now`, if it is news or its second is over. While nobody says it nothing is given, and it is news when it is back.
    pub(crate) fn news(&mut self, now: Option<T>) -> Option<T> {
        let now = now?;
        if self.last.as_ref() == Some(&now) && self.given.elapsed() < Self::AGAIN {
            return None;
        }
        (self.last, self.given) = (Some(now.clone()), std::time::Instant::now());
        Some(now)
    }
}

/// One thing that stands, as the world tells it, and by its own topic for as long as the world tells nothing of it: what falls
/// due while `pai-world` is away is told all the same.
pub(crate) struct Reads<T> {
    world: pai_bus::Subscriber,
    itself: pai_bus::Subscriber,
    of_world: fn(&WhatStands) -> Option<T>,
    of_itself: fn(&pai_bus::Message) -> Option<T>,
    stands: Standing<T>,
    /// When the world last told it, or this began.
    told: std::time::Instant,
    /// The newest that its own topic said and nobody was given. How the work stands is said only as it changes: let go of in the moment
    /// before the world counts as silent, an agent that is done would be told of never.
    held: Option<T>,
}

impl<T: Clone + PartialEq> Reads<T> {
    pub(crate) fn on(
        world: pai_bus::Subscriber,
        of_world: fn(&WhatStands) -> Option<T>,
        itself: pai_bus::Subscriber,
        of_itself: fn(&pai_bus::Message) -> Option<T>,
    ) -> Self {
        Self {
            world,
            itself,
            of_world,
            of_itself,
            stands: Standing::new(),
            told: std::time::Instant::now(),
            held: None,
        }
    }

    /// What there is to take in now, if anything.
    pub(crate) fn next(&mut self) -> std::io::Result<Option<T>> {
        let at_once = std::time::Duration::ZERO;
        let mut failed = None;
        loop {
            match self.world.recv(at_once) {
                Ok(Some(message)) => {
                    let part = message.parse::<WhatStands>().ok();
                    let now = part.and_then(|part| (self.of_world)(&part));
                    if now.is_some() {
                        self.told = std::time::Instant::now();
                    }
                    if let Some(news) = self.stands.news(now) {
                        return Ok(Some(news));
                    }
                }
                Ok(None) => break,
                Err(error) => {
                    failed = Some(error);
                    break;
                }
            }
        }
        // Read all the while, so that nothing old stands there once it is asked.
        while let Some(message) = self.itself.recv(at_once)? {
            self.held = (self.of_itself)(&message).filter(|_| !message.expired);
        }
        let silent = self.told.elapsed() > pai_msgs::WorldState::LASTS;
        let itself = silent.then(|| self.held.take()).flatten();
        match (itself, failed) {
            (None, Some(error)) => Err(error),
            (itself, _) => Ok(itself),
        }
    }

    /// Whose messages wake whoever waits for the next.
    pub(crate) fn both(&self) -> [&pai_bus::Subscriber; 2] {
        [&self.world, &self.itself]
    }
}

/// `pai-world` itself on a test's bus, between what the programs say and the talk that takes it from the world.
#[cfg(test)]
pub(crate) struct InTheWorld {
    world: pai_world::World,
    ears: Vec<(pai_world::read::Input, pai_bus::Subscriber)>,
    out: pai_bus::Publisher,
}

#[cfg(test)]
impl InTheWorld {
    pub(crate) fn on(bus: &pai_bus::Bus) -> Self {
        use pai_world::read::Input;
        // Nobody says here how much of a line was heard: the talk hears that from the voice itself.
        let ears = [
            Input::HearingLine,
            Input::Line,
            Input::Answers,
            Input::Due,
            Input::Work,
        ];
        let ear = |input: Input| {
            (
                input,
                bus.subscribe(input.topic_and_type().0, "world").unwrap(),
            )
        };
        let world = pai_bus::Declaration::new("pai_msgs/WorldState", 1, pai_bus::Kind::Latest);
        Self {
            world: pai_world::World::new(),
            ears: ears.map(ear).into(),
            out: (bus.publisher_declared(crate::WORLD_TOPIC, &world, "world")).unwrap(),
        }
    }

    /// Takes in what was said on the bus, and says how the world is with it.
    pub(crate) fn tells(&mut self) {
        pai_world::read::look(&mut self.world, &mut self.ears, &mut Default::default());
        let now = crate::clock::now_us();
        let view = self.world.view(now, false);
        self.out.publish_json(now, &view).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const S: u64 = 1_000_000;

    fn part(world: Value) -> WhatStands {
        serde_json::from_value(world).unwrap()
    }

    fn list(n: u64, entries: Value) -> WorldHappened {
        serde_json::from_value(json!({"n": n, "entries": entries})).unwrap()
    }

    fn heard(n: u64, again: Option<&str>, words: &str) -> Value {
        let mut heard = json!({"words": words, "faced": false, "person_sure": 97});
        if let Some(again) = again {
            heard["again"] = json!(again);
        }
        json!({"n": n, "kind": "heard", "at_us": 9 * S, "since_us": 8 * S, "ref": format!("l-{n}"), "heard": heard})
    }

    fn line(id: &str, again: Option<&str>, words: &str) -> HearingLine {
        let mut line = json!({"line": id, "final": true, "called": {"open": false}, "start_us": 8 * S,
            "words": words, "person_sure": 97});
        if let Some(again) = again {
            line["again"] = json!(again);
        }
        serde_json::from_value(line).unwrap()
    }

    fn said(n: u64, ask: &str, text: &str, cut: bool) -> Value {
        json!({"n": n, "kind": "said", "at_us": 9 * S, "since_us": 9 * S, "ref": ask,
            "said": {"text": text, "by": "lamp", "answers": "l-1", "cut": cut}})
    }

    /// Played without `pai-world` on 31 Dec: none of seven timers was told.
    #[test]
    fn what_stands_comes_by_its_own_topic_while_the_world_is_silent() {
        let dir = tempfile::tempdir().unwrap();
        let bus = pai_bus::Bus::new(dir.path().join("bus")).unwrap();
        let mut reads = Reads::on(
            subscribe(&bus, "works").unwrap(),
            WhatStands::works,
            crate::outcomes::subscribe_works(&bus, "works").unwrap(),
            |message| message.parse().ok(),
        );
        let latest = |kind| pai_bus::Declaration::new(kind, 1, pai_bus::Kind::Latest);
        let mut world =
            (bus.publisher_declared(crate::WORLD_TOPIC, &latest("pai_msgs/WorldState"), "world"))
                .unwrap();
        let mut itself =
            (bus.publisher_declared(TasksProgress::TOPIC, &TasksProgress::declaration(), "tasks"))
                .unwrap();
        let works = |store: &str| TasksProgress {
            store_id: store.into(),
            since_us: None,
            tasks: Vec::new(),
        };
        let told = json!({"self": {"tasks": [], "tasks_from": {"store_id": "by the world"}}});
        world.publish_json(pai_bus::monotonic_us(), &told).unwrap();
        let mut says = |store| {
            itself
                .publish_json(pai_bus::monotonic_us(), &works(store))
                .unwrap();
        };
        says("itself");
        // The world tells it, and so it's the world's word alone.
        assert_eq!(reads.next().unwrap(), Some(works("by the world")));
        assert_eq!(reads.next().unwrap(), None);
        // Said once, as the world has just gone: it waits until the world counts as silent.
        says("changed");
        assert_eq!(reads.next().unwrap(), None);
        reads.told -= pai_msgs::WorldState::LASTS * 2;
        assert_eq!(reads.next().unwrap(), Some(works("changed")));
        // Silent for longer than its word is good for.
        reads.told -= pai_msgs::WorldState::LASTS * 2;
        says("itself");
        assert_eq!(reads.next().unwrap(), Some(works("itself")));
        assert_eq!(reads.next().unwrap(), None);
        // Back again.
        let told = json!({"self": {"tasks": [], "tasks_from": {"store_id": "back"}}});
        world.publish_json(pai_bus::monotonic_us(), &told).unwrap();
        says("itself");
        assert_eq!(reads.next().unwrap(), Some(works("back")));
        assert_eq!(reads.next().unwrap(), None);
    }

    /// However often the world is said, each line comes once, and once more as its second reading ends: also where that brought
    /// the same words.
    #[test]
    fn a_line_comes_once_and_again_as_its_second_reading_ends() {
        let mut taken = Taken::default();
        let first = list(1, json!([heard(1, Some("coming"), "Add six")]));
        let told = |of: HearingLine| vec![Told::Heard(9 * S, Box::new(of))];
        assert_eq!(
            taken.news(&first),
            told(line("l-1", Some("coming"), "Add six"))
        );
        assert_eq!(taken.news(&first), []);
        for (n, how) in [(1, "not_read"), (3, "better")] {
            if n > 1 {
                let coming = list(n, json!([heard(n, Some("coming"), "Add six")]));
                assert_eq!(taken.news(&coming).len(), 1);
            }
            let ended = list(n, json!([heard(n, Some(how), "Add six")]));
            let id = format!("l-{n}");
            assert_eq!(taken.news(&ended), told(line(&id, Some(how), "Add six")));
            assert_eq!(taken.news(&ended), []);
        }
    }

    /// Called only by its words, or behind its end, a line is read again once it has been told: its better words come all the same.
    #[test]
    fn a_line_called_behind_its_end_comes_again_with_its_better_words() {
        for coming_was_seen in [true, false] {
            let mut taken = Taken::default();
            let mut comes = |again: Option<&str>, words: &str| {
                let news = taken.news(&list(1, json!([heard(1, again, words)])));
                assert_eq!(
                    news,
                    [Told::Heard(9 * S, Box::new(line("l-1", again, words)))]
                );
                let once = list(1, json!([heard(1, again, words)]));
                assert_eq!(taken.news(&once), [], "{again:?}");
            };
            comes(None, "Can it fry?");
            if coming_was_seen {
                comes(Some("coming"), "Can it fry?");
            }
            comes(Some("better"), "Can it fly?");
        }
    }

    /// Of an answer cut short the talk has all that was written, whether some of it was heard or none.
    #[test]
    fn what_was_cut_comes_as_it_was_written_and_once() {
        let whole = "It is six. Shall I set a timer?";
        let written = |ask: &str| {
            let mut one = said(0, ask, whole, true);
            one["n"] = json!(0);
            one["said"]["ended"] = json!({"heard": 7});
            one
        };
        let texts = |news: Vec<Told>| -> Vec<(Option<String>, String)> {
            let said = news.into_iter().map(|one| match one {
                Told::Said(_, said) => (said.ask, said.text),
                Told::Heard(..) => panic!("nobody was heard"),
            });
            said.collect()
        };
        let mut taken = Taken::default();
        let happened = json!({"n": 1, "entries": [said(1, "a-1", "It is six.", true)],
            "unheard": [written("a-1"), written("a-2")]});
        let world: WhatHappened = serde_json::from_value(json!({"happened": happened})).unwrap();
        let happened = world.happened.unwrap();
        let news = texts(taken.news(&happened));
        let all = ["a-1", "a-2"].map(|ask| (Some(ask.to_owned()), whole.to_owned()));
        assert_eq!(news, all);
        assert_eq!(texts(taken.news(&happened)), []);
    }

    /// The work and the schedule put together from the world are the messages they came from.
    #[test]
    fn the_work_and_what_is_due_are_the_same_out_of_the_world() {
        let store = "a".repeat(32);
        let works = json!({"store_id": store, "since_us": 4, "tasks": [
            {"id": 3, "status": "started", "ask": "a-1", "line_us": 7}]});
        let due = json!({"stamp": {"clock_id": "boot", "at_us": 100, "sequence": 1}, "store_id": store,
            "revision": 2, "enabled": true, "ready": true, "pending": 1, "waiting_for_clock": 0, "missed_skill": true,
            "oldest": {"id": 1, "delivery": 1, "late": false, "late_by_ms": 40, "due_unix_ms": 1000,
                "words": {"kind": "timer", "text": "eggs"}}});
        let works: TasksProgress = serde_json::from_value(works).unwrap();
        let due: ScheduleDue = serde_json::from_value(due).unwrap();
        let oldest = ScheduleNotice {
            late_by_ms: None,
            ..due.oldest.clone().unwrap()
        };
        let world = part(json!({
            "self": {"tasks": works.tasks, "tasks_from": {"store_id": works.store_id, "since_us": works.since_us}},
            "signals": {"schedule": ScheduleStands::of(&due), "due": oldest.clone()}}));
        assert_eq!(world.works().unwrap(), works);
        // But for its clock and how late it is by now, which is no news.
        let same = ScheduleDue {
            stamp: world.schedule_due(5).unwrap().stamp,
            oldest: Some(oldest),
            ..due
        };
        assert_eq!(world.schedule_due(5), Some(same));
    }

    /// The world is said ten times a second: what stands in it is given as it changes, and else once a second.
    #[test]
    fn what_stands_is_given_as_it_changes() {
        let mut stands = Standing::new();
        assert_eq!(stands.news(None), None);
        assert_eq!(stands.news(Some(1)), Some(1));
        assert_eq!(stands.news(Some(1)), None);
        assert_eq!(stands.news(Some(2)), Some(2));
        stands.given = std::time::Instant::now() - Standing::<i32>::AGAIN;
        assert_eq!(stands.news(Some(2)), Some(2));
    }
}
