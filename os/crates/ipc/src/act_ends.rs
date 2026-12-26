//! Where a part tells how its acts go: `act/progress`, and each end on `robot/outcome` too for as long
//! as somebody still reads that. One end goes in and both are made from it.
//!
//! And what it has (`act/holds/<part>`): written down before it says yes, struck off once the end is
//! told. So nobody has to guess who has an ask:
//! - A part that begins again finds what the last one left, and ends it.
//! - Who asked and got no answer looks there. Held: its part tells the end. Not held: nobody has it.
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
        let left = held(bus, part)?.unwrap_or_default().asks;
        let out = bus.publisher_declared(&ActHolds::topic(part), &ActHolds::declaration(), part)?;
        let now = ActHolds { asks: left.clone() };
        let mut kept = Kept {
            bus: bus.clone(),
            out,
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
        self.change(Vec::clear)
    }

    /// `ask` is this part's from here on. Said before the yes. False when `deadline`, until which its
    /// asker waits for one, has passed meanwhile: the asker may have looked before it stood here.
    pub fn takes(&self, ask: ActHeldAsk, deadline: Instant) -> io::Result<bool> {
        ask.check()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.0))?;
        // One that is asked again, or renewed, is the same ask.
        self.change(|asks| {
            if asks.iter().all(|held| held.id != ask.id) {
                asks.push(ask);
            }
        })?;
        Ok(Instant::now() < deadline)
    }

    /// The end of `id` is told, or it was no ask of this part's after all.
    pub fn over(&self, id: &str) -> io::Result<()> {
        self.change(|asks| asks.retain(|held| held.id != id))
    }

    /// Said on a change alone.
    fn change(&self, change: impl FnOnce(&mut Vec<ActHeldAsk>)) -> io::Result<()> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut now = kept.now.clone();
        change(&mut now.asks);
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

/// Whether one of `parts` has the ask `id`; none when none of them keeps a list, so that nobody knows.
/// Asked once its asker's time for an answer is over, it is final: no part takes one later. Whoever
/// reads the ends after this has the end of one that is struck off.
pub fn has(bus: &Bus, parts: &[&str], id: &str) -> Option<bool> {
    let mut known = None;
    for part in parts {
        if let Ok(Some(held)) = held(bus, part) {
            if held.has(id) {
                return Some(true);
            }
            known = Some(false);
        }
    }
    known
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
    /// Both topics declared on `bus` as `source`. What the last one of this part left open ends here,
    /// unless this process has read its list already ([`Holds::on`]): then it is that reader's.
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

    /// [`Self::tell`], for an act of the work `task`. One topic that can't be written keeps nothing
    /// from the other. Struck off the list after, so that the end is out for whoever finds it gone.
    pub fn tell_for(
        &mut self,
        at_us: u64,
        end: &RobotOutcome,
        task: Option<u64>,
    ) -> io::Result<()> {
        let old = self.outcome.publish_json(at_us, end).map(drop);
        let act = ActProgress::of(end).ok_or(io::ErrorKind::InvalidInput)?;
        let progress = ActProgress { task, ..act };
        let told = old.and(self.progress.publish_json(at_us, &progress).map(drop));
        told.and(self.holds.over(&end.ask))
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

    /// Written down before the yes, struck off once the end is told, and there while its part is dead.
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
