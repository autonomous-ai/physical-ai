//! Where a part tells how its acts go: `act/progress`, and each end on `robot/outcome` too for as long
//! as somebody still reads that. One end goes in and both are made from it.
//!
//! And what it has (`act/holds/<part>`): written down before it says yes. The end is written there before
//! it is told, and stays for who missed it. So nobody has to guess who has an ask ([`find`]):
//! - A part that begins again finds what the last one left. One with its end written is told by that same
//!   end, one without ends as not known.
//! - Who asked and got no answer looks there. Held: its part tells the end. Ended: this is how. Neither:
//!   nobody has it.
use pai_bus::{Bus, Publisher, Subscriber};
use pai_msgs::{ActHeldAsk, ActHolds, ActProgress, RobotOutcome, Went};
use std::{
    io,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError, Weak},
    time::Instant,
};

/// Why an ask ended whose part went without a word of it.
pub const NOT_KNOWN: &str = "not_known";

/// The list a part keeps of the asks it has.
#[derive(Clone)]
pub struct Holds(Arc<Mutex<Kept>>);

struct Kept {
    bus: Bus,
    out: Publisher,
    now: ActHolds,
    /// The ends the last one of this part had written and may not have told.
    untold: Vec<ActProgress>,
}

/// The lists of this process: a part with two doors keeps one.
static HERE: Mutex<Vec<Here>> = Mutex::new(Vec::new());

struct Here {
    root: PathBuf,
    part: String,
    kept: Weak<Mutex<Kept>>,
}

impl Holds {
    /// `part`'s, and what the last one of it had.
    pub fn on(bus: &Bus, part: &str) -> io::Result<(Self, Vec<ActHeldAsk>)> {
        let mut here = HERE.lock().unwrap_or_else(PoisonError::into_inner);
        here.retain(|one| one.kept.strong_count() > 0);
        let same = here
            .iter()
            .find(|one| one.root == bus.root() && one.part == part);
        if let Some(kept) = same.and_then(|one| one.kept.upgrade()) {
            return Ok((Self(kept), Vec::new()));
        }
        let now = held(bus, part)?.unwrap_or_default();
        let left = now.asks.clone();
        let out = bus.publisher_declared(&ActHolds::topic(part), &ActHolds::declaration(), part)?;
        let mut kept = Kept {
            bus: bus.clone(),
            out,
            untold: now.telling.clone(),
            now,
        };
        // From here on whoever asks knows that this part keeps one.
        kept.said()?;
        let kept = Arc::new(Mutex::new(kept));
        here.push(Here {
            root: bus.root().to_owned(),
            part: part.to_owned(),
            kept: Arc::downgrade(&kept),
        });
        Ok((Self(kept), left))
    }

    /// Whose the last one's were, ended or not, they are nobody's any more.
    pub fn clear(&self) -> io::Result<()> {
        self.change(|list| list.asks.clear())
    }

    /// `ask` is this part's from here on. Said before the yes. False when `deadline`, until which its
    /// asker waits for one, has passed meanwhile: the asker may have looked before it stood here.
    pub fn takes(&self, ask: ActHeldAsk, deadline: Instant) -> io::Result<bool> {
        ask.check()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.0))?;
        // One that is asked again, or renewed, is the same ask.
        self.change(|list| {
            if !list.has(&ask.id) {
                list.asks.push(ask);
            }
        })?;
        Ok(Instant::now() < deadline)
    }

    /// `id` is this part's no more, and its end is somebody else's to tell.
    pub fn over(&self, id: &str) -> io::Result<()> {
        self.change(|list| list.asks.retain(|held| held.id != id))
    }

    /// What the last one of this part may not have told: once, to the first who asks.
    fn untold(&self) -> Vec<ActProgress> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut kept.untold)
    }

    /// Said on a change alone.
    fn change(&self, change: impl FnOnce(&mut ActHolds)) -> io::Result<()> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut now = kept.now.clone();
        change(&mut now);
        if now == kept.now {
            return Ok(());
        }
        let was = std::mem::replace(&mut kept.now, now);
        kept.said().inspect_err(|_| kept.now = was)
    }
}

impl Kept {
    fn said(&mut self) -> io::Result<()> {
        let at_us = self.bus.now().monotonic_us;
        self.out.publish_json(at_us, &self.now).map(drop)
    }
}

/// The parts the voice may be, by the names they tell under.
pub const VOICE: &[&str] = &["voice", "speak"];

/// Where an ask stands, by the lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Where {
    /// A part has it, or is about to tell its end.
    Held,
    /// Its end was told, and this is it.
    Ended(Box<ActProgress>),
    /// On no list. Once its asker's time for an answer is over that is final: no part takes one later.
    /// An end told longer ago than the part keeps ([`ActHolds::ENDS_KEPT`]) is not found either.
    Nobody,
    /// None of these parts keeps a list, so nobody can say.
    NoList,
    /// A list couldn't be read now.
    Unreadable,
}

/// Where the ask `id` stands with `parts`. Whoever also listens to the ends reads them after this.
pub fn find(bus: &Bus, parts: &[&str], id: &str) -> Where {
    let (mut found, mut unreadable) = (Where::NoList, false);
    for part in parts {
        match held(bus, part) {
            Ok(Some(list)) if list.has(id) => return Where::Held,
            Ok(Some(list)) => match list.end_of(id) {
                Some(end) => return Where::Ended(Box::new(end.clone())),
                None => found = Where::Nobody,
            },
            Ok(None) => {}
            Err(_) => unreadable = true,
        }
    }
    if unreadable { Where::Unreadable } else { found }
}

/// What `part` has now, by its own word: none when it never kept a list.
pub fn held(bus: &Bus, part: &str) -> io::Result<Option<ActHolds>> {
    let kept = bus.latest(&ActHolds::topic(part))?;
    kept.map(|kept| kept.parse().map_err(io::Error::other))
        .transpose()
}

pub struct ActEnds {
    outcome: Publisher,
    progress: Publisher,
    holds: Holds,
}

impl ActEnds {
    /// Both topics declared on `bus` as `source`. An end the last one of this part had written is told as
    /// it stands. What it left open ends here, unless this process has read its list already
    /// ([`Holds::on`]): then it is that reader's.
    pub fn on(bus: &Bus, source: &str) -> io::Result<Self> {
        let (holds, left) = Holds::on(bus, source)?;
        let mut ends = Self {
            outcome: bus.publisher_declared(
                RobotOutcome::TOPIC,
                &RobotOutcome::declaration(),
                source,
            )?,
            progress: bus.publisher_declared(
                ActProgress::TOPIC,
                &ActProgress::declaration(),
                source,
            )?,
            holds,
        };
        for end in ends.holds.untold() {
            ends.publish(end.at_us, &end)?;
        }
        for ask in left {
            ends.left(bus, &ask)?;
        }
        Ok(ends)
    }

    /// The list of what this part has, for whoever takes its asks.
    pub fn holds(&self) -> Holds {
        self.holds.clone()
    }

    /// The end of an ask the last one of this part had: how it went, nobody knows any more.
    pub fn left(&mut self, bus: &Bus, ask: &ActHeldAsk) -> io::Result<()> {
        let at_us = bus.now().monotonic_us.max(1);
        let end = RobotOutcome {
            ask: ask.id.clone(),
            cause: ask.cause.clone(),
            who: ask.who,
            what: ask.what.clone(),
            outcome: Went::Failed,
            why: Some(NOT_KNOWN.to_owned()),
            by: None,
            by_ask: None,
            from: None,
            at_us,
            took_ms: at_us.saturating_sub(ask.at_us) / 1_000,
            undone: Vec::new(),
            heard: None,
        };
        self.tell(at_us, &end)
    }

    /// Both stamped on the bus's own clock, for a scene; whether both can be.
    pub fn stamp_monotonic_clock(&mut self) -> bool {
        self.outcome.stamp_monotonic_clock() & self.progress.stamp_monotonic_clock()
    }

    /// An act that waits or started, told on `act/progress` alone: the old topic has only ends.
    pub fn goes_on(&mut self, act: &ActProgress) -> io::Result<()> {
        self.progress.publish_json(act.at_us, act).map(drop)
    }

    /// `end`, told on both.
    pub fn tell(&mut self, at_us: u64, end: &RobotOutcome) -> io::Result<()> {
        self.tell_for(at_us, end, None)
    }

    /// [`Self::tell`], for an act of the work `task`. On the part's list first: whatever stops this part
    /// from here on, the ask has this end and no other.
    pub fn tell_for(
        &mut self,
        at_us: u64,
        end: &RobotOutcome,
        task: Option<u64>,
    ) -> io::Result<()> {
        let act = ActProgress::of(end).ok_or(io::ErrorKind::InvalidInput)?;
        let progress = ActProgress { task, ..act };
        let written = self.holds.change(|list| list.ends(progress.clone()));
        self.publish(at_us, &progress).and(written)
    }

    /// One topic that can't be written keeps nothing from the other.
    fn publish(&mut self, at_us: u64, act: &ActProgress) -> io::Result<()> {
        let end = act.end().ok_or(io::ErrorKind::InvalidInput)?;
        let old = self.outcome.publish_json(at_us, &end).map(drop);
        let told = old.and(self.progress.publish_json(at_us, act).map(drop));
        // After it is out: who finds it among the ends could have heard it.
        told.and(self.holds.change(|list| list.told(&act.id)))
    }
}

/// `act/progress` as `name` reads it: on a lamp, only from the parts that do the acts, as the kernel
/// names them.
#[cfg(all(target_os = "linux", not(any(test, feature = "test-seam"))))]
pub fn subscribe(bus: &Bus, name: &str) -> io::Result<Subscriber> {
    let (topic, kind) = (ActProgress::TOPIC, ActProgress::TYPE);
    bus.subscribe_from(topic, name, kind, ActProgress::WRITERS)
}

/// Off Linux, and in a test, no sender is named, so a writer list would take nothing.
#[cfg(not(all(target_os = "linux", not(any(test, feature = "test-seam")))))]
pub fn subscribe(bus: &Bus, name: &str) -> io::Result<Subscriber> {
    bus.subscribe_typed(ActProgress::TOPIC, name, ActProgress::TYPE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{ActStatus, Actor, Went};
    use std::time::Duration;

    /// One end in, one on each topic, of the same act and the same moment: a skill's run and work too.
    #[test]
    fn one_end_is_told_on_both_topics_whoever_did_it() {
        let root = std::env::temp_dir().join(format!("act-ends-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut old = bus.subscribe(RobotOutcome::TOPIC, "test").unwrap();
        let mut new = bus.subscribe(ActProgress::TOPIC, "test").unwrap();
        let mut ends = ActEnds::on(&bus, "body").unwrap();
        let end = |who, ask: &str, outcome, why: Option<&str>| RobotOutcome {
            ask: ask.into(),
            cause: Some("line-1".into()),
            who,
            what: "move.nod".into(),
            outcome,
            why: why.map(str::to_owned),
            by: None,
            by_ask: None,
            from: None,
            at_us: 90,
            took_ms: 4,
            undone: Vec::new(),
            heard: None,
        };
        let told = [
            end(Actor::Body, "a-1", Went::Did, None),
            end(Actor::Body, "a-2", Went::Dropped, Some("held")),
            end(Actor::Tasks, "a-3", Went::Did, None),
            end(Actor::Skills, "a-4", Went::Cut, Some("stopped")),
        ];
        for (n, end) in told.iter().enumerate() {
            ends.tell_for(90, end, (n == 0).then_some(7)).unwrap();
        }
        let wait = Duration::from_millis(200);
        for end in &told {
            let heard: RobotOutcome = old.recv(wait).unwrap().unwrap().parse().unwrap();
            assert_eq!(heard, *end);
        }
        let mut heard = || -> ActProgress { new.recv(wait).unwrap().unwrap().parse().unwrap() };
        let acts: Vec<ActProgress> = told.iter().map(|_| heard()).collect();
        // A reader of the new topic has the same end.
        for (act, end) in acts.iter().zip(&told) {
            assert_eq!(act.end().as_ref(), Some(end));
        }
        let (first, second) = (&acts[0], &acts[1]);
        assert_eq!(
            (first.id.as_str(), first.status, first.began, first.task),
            ("a-1", ActStatus::Done, true, Some(7))
        );
        assert_eq!(
            (
                second.id.as_str(),
                second.status,
                second.began,
                second.why.as_deref()
            ),
            ("a-2", ActStatus::Stopped, false, Some("held"))
        );
        assert!(new.recv(Duration::from_millis(20)).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn ask(id: &str) -> ActHeldAsk {
        ActHeldAsk {
            id: id.into(),
            cause: Some("line-1".into()),
            who: Actor::Body,
            what: "move.nod".into(),
            at_us: 40,
        }
    }

    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(5)
    }

    /// Written down before the yes, an open one no more once its end is told, and there while its part is
    /// dead.
    #[test]
    fn a_part_that_begins_again_ends_what_the_last_one_had() {
        let root = std::env::temp_dir().join(format!("act-holds-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        assert_eq!(held(&bus, "body").unwrap(), None, "no list yet");
        let mut ends = ActEnds::on(&bus, "body").unwrap();
        for id in ["a-1", "a-2", "a-3"] {
            assert!(ends.holds().takes(ask(id), soon()).unwrap());
        }
        let had = |bus: &Bus| -> Vec<String> {
            let had = held(bus, "body").unwrap().unwrap();
            had.asks.into_iter().map(|ask| ask.id).collect()
        };
        let mut told = bus.subscribe(ActProgress::TOPIC, "test").unwrap();
        ends.left(&bus, &ask("a-2")).unwrap();
        assert_eq!(had(&bus), ["a-1", "a-3"]);
        drop(ends);
        assert_eq!(had(&bus), ["a-1", "a-3"], "its part is dead");
        // Another part's are its own.
        let voice = ActEnds::on(&bus, "voice").unwrap();
        assert_eq!(had(&bus), ["a-1", "a-3"]);
        drop(voice);
        let next = ActEnds::on(&bus, "body").unwrap();
        assert!(had(&bus).is_empty());
        let mut ended = Vec::new();
        while let Some(message) = told.recv(Duration::from_millis(50)).unwrap() {
            let act: ActProgress = message.parse().unwrap();
            let end = act.end().unwrap();
            end.check().unwrap();
            assert_eq!(
                (end.outcome, end.why.as_deref()),
                (Went::Failed, Some(NOT_KNOWN))
            );
            ended.push(end.ask);
        }
        assert_eq!(ended, ["a-2", "a-1", "a-3"], "each once");
        // A part whose work outlives it reads its list first: no teller of its own ends what goes on.
        drop(next);
        let (_, first) = Holds::on(&bus, "body").unwrap();
        assert!(first.is_empty());
        let (holds, _) = Holds::on(&bus, "body").unwrap();
        assert!(holds.takes(ask("a-4"), soon()).unwrap());
        drop(holds);
        let (_list, left) = Holds::on(&bus, "body").unwrap();
        assert_eq!(left, [ask("a-4")]);
        let _teller = ActEnds::on(&bus, "body").unwrap();
        assert_eq!(had(&bus), ["a-4"]);
        assert!(told.recv(Duration::from_millis(50)).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn did(id: &str) -> ActProgress {
        let end = RobotOutcome {
            ask: id.into(),
            cause: Some("line-1".into()),
            who: Actor::Body,
            what: "move.nod".into(),
            outcome: Went::Did,
            why: None,
            by: None,
            by_ask: None,
            from: None,
            at_us: 90,
            took_ms: 4,
            undone: Vec::new(),
            heard: None,
        };
        ActProgress::of(&end).unwrap()
    }

    /// A part can stop at any point of an end: before it is written, before it is told, and before it is
    /// known as told. Each ask has one end all the same, and who missed it finds it (Rooms A's cases).
    #[test]
    fn a_part_that_stops_in_the_middle_of_an_end_tells_that_one() {
        for stops in [
            "before it is written",
            "before it is told",
            "as it is told",
            "after",
        ] {
            let root = std::env::temp_dir().join(format!("act-mid-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let bus = Bus::new(&root).unwrap();
            let mut heard = bus.subscribe(ActProgress::TOPIC, "test").unwrap();
            let mut ends = ActEnds::on(&bus, "body").unwrap();
            let at = |id: &str| find(&bus, &["body"], id);
            assert!(ends.holds().takes(ask("a-1"), soon()).unwrap());
            assert!(ends.holds().takes(ask("a-2"), soon()).unwrap());
            let its = did("a-1");
            match stops {
                "before it is written" => {}
                "after" => ends.tell(90, &its.end().unwrap()).unwrap(),
                _ => {
                    ends.holds.change(|list| list.ends(its.clone())).unwrap();
                    if stops == "as it is told" {
                        ends.progress.publish_json(90, &its).unwrap();
                    }
                }
            }
            if stops != "after" {
                assert_eq!(at("a-1"), Where::Held, "{stops}: its end is to come");
            }
            // Another ask's end in between changes nothing of it.
            ends.tell(90, &did("a-2").end().unwrap()).unwrap();
            drop(ends);
            let _next = ActEnds::on(&bus, "body").unwrap();
            let mut its_ends = Vec::new();
            while let Some(message) = heard.recv(Duration::from_millis(50)).unwrap() {
                let end: ActProgress = message.parse().unwrap();
                its_ends.extend((end.id == "a-1").then_some(end));
            }
            its_ends.dedup();
            assert_eq!(its_ends.len(), 1, "{stops}: {its_ends:?}");
            assert_eq!(
                its_ends[0].status == ActStatus::Failed,
                stops == "before it is written",
                "{stops}"
            );
            // Who heard none of it finds the same.
            assert_eq!(at("a-1"), Where::Ended(Box::new(its_ends.remove(0))));
            assert_eq!(at("a-2"), Where::Ended(Box::new(did("a-2"))));
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    /// Never taken, taken, no list and one that can't be read are four things. An open ask stays on the
    /// list however many others end.
    #[test]
    fn where_an_ask_stands_is_never_guessed() {
        let root = std::env::temp_dir().join(format!("act-where-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let at = |id: &str| find(&bus, &["voice", "speak"], id);
        assert_eq!(at("open"), Where::NoList);
        let mut ends = ActEnds::on(&bus, "speak").unwrap();
        assert_eq!(at("open"), Where::Nobody);
        assert!(ends.holds().takes(ask("open"), soon()).unwrap());
        for n in 0..=ActHolds::ENDS_KEPT {
            ends.tell(90, &did(&format!("e-{n}")).end().unwrap())
                .unwrap();
        }
        assert_eq!(at("open"), Where::Held);
        assert_eq!(at("e-0"), Where::Nobody, "only the last ones are kept");
        assert_eq!(at("e-1"), Where::Ended(Box::new(did("e-1"))));
        let mut broken = bus
            .publisher_declared(&ActHolds::topic("voice"), &ActHolds::declaration(), "test")
            .unwrap();
        broken.publish_json(1, &"no list").unwrap();
        assert_eq!(at("never"), Where::Unreadable);
        assert_eq!(at("open"), Where::Held);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// One whose asker no longer waits is known as such only once it stands on the list: the asker may
    /// have looked before.
    #[test]
    fn an_ask_taken_past_its_time_says_so() {
        let root = std::env::temp_dir().join(format!("act-late-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let ends = ActEnds::on(&bus, "body").unwrap();
        assert!(!ends.holds().takes(ask("late"), Instant::now()).unwrap());
        assert!(held(&bus, "body").unwrap().unwrap().has("late"));
        let mut unnamed = ask("a-9");
        unnamed.what = "Nod now".into();
        assert!(ends.holds().takes(unnamed, soon()).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
