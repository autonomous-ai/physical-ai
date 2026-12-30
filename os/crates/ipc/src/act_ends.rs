//! Where a part tells how its acts go: `act/progress`, and nowhere else.
//!
//! And what it has (`act/holds/<part>`): written down before it says yes. The end is written there before
//! it is told, and stays for who missed it. So nobody has to guess who has an ask ([`find`]):
//! - A part that begins again finds what the last one left. One with its end written is told by that same
//!   end, one without ends as not known.
//! - Who asked and got no answer looks there. Held: its part tells the end. Ended: this is how. Neither:
//!   nobody has it.
use pai_bus::{Bus, Message, Publisher, Subscriber};
use pai_msgs::{ActHeldAsk, ActHolds, ActProgress, RobotOutcome, Went};
use std::{
    io,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    time::{Duration, Instant},
};

/// Why an ask ended whose part went without a word of it.
pub const NOT_KNOWN: &str = RobotOutcome::NOT_KNOWN;

/// The list a part keeps of the asks it has.
#[derive(Clone)]
pub struct Holds(Arc<Mutex<Kept>>);

struct Kept {
    bus: Bus,
    topic: String,
    out: Publisher,
    /// `act/progress`, once this part tells its ends.
    tells: Option<Publisher>,
    /// What the part has. It is right also when it couldn't be written.
    now: ActHolds,
    /// `now` isn't what is written.
    unwritten: bool,
    /// Something couldn't be written or told, and is tried again until it is.
    again: bool,
}

/// What couldn't be written or told is tried again this often, whether or not anything else ends.
const AGAIN: Duration = Duration::from_secs(1);

/// The lists of this process: a part with two doors keeps one.
static HERE: Mutex<Vec<Here>> = Mutex::new(Vec::new());

struct Here {
    root: PathBuf,
    part: String,
    kept: Weak<Mutex<Kept>>,
}

impl Holds {
    /// `part`'s, and what the last one of it had. A part has one clock: a second door of it on another one
    /// is refused, as its ends would be told on the first one's and reach nobody who goes by the second.
    pub fn on(bus: &Bus, part: &str) -> io::Result<(Self, Vec<ActHeldAsk>)> {
        let mut here = HERE.lock().unwrap_or_else(PoisonError::into_inner);
        here.retain(|one| one.kept.strong_count() > 0);
        let same = here
            .iter()
            .find(|one| one.root == bus.root() && one.part == part);
        if let Some(kept) = same.and_then(|one| one.kept.upgrade()) {
            let there = kept.lock().unwrap_or_else(PoisonError::into_inner);
            if there.bus.this_boot() != bus.this_boot() {
                let why = format!("{part} tells its ends here already, on another clock");
                return Err(io::Error::new(io::ErrorKind::InvalidInput, why));
            }
            drop(there);
            return Ok((Self(kept), Vec::new()));
        }
        let now = held(bus, part)?.unwrap_or_default();
        let left = now.asks.clone();
        let out = bus.publisher_declared(&ActHolds::topic(part), &ActHolds::declaration(), part)?;
        let mut kept = Kept {
            bus: bus.clone(),
            topic: ActHolds::topic(part),
            out,
            tells: None,
            now,
            unwritten: true,
            again: false,
        };
        // From here on whoever asks knows that this part keeps one. Where it can't be written now, it is as soon as it
        // can: a part that couldn't begin for that would do nothing at all.
        let done = kept.write();
        let kept = Arc::new(Mutex::new(kept));
        let _ = Self(kept.clone()).see_to_it(
            &mut kept.lock().unwrap_or_else(PoisonError::into_inner),
            done,
        );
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

    /// `ask` is this part's from here on. Said before the yes. False when nothing of it may be done, and
    /// it is to be ended: `deadline`, until which its asker waits for the yes, has passed meanwhile (the
    /// asker may have looked before it stood here), or it couldn't be written down.
    pub fn takes(&self, ask: ActHeldAsk, deadline: Instant) -> bool {
        self.keeps(ask) && Instant::now() < deadline
    }

    /// [`Self::takes`], for a part that does it also where it can't be written down: with no room left in the
    /// bus's folder the lamp still answers. The list in memory has it, and it is written as soon as it can be. What
    /// is lost until then: a part that ends in the middle leaves nobody word of it.
    pub fn takes_also_unwritten(&self, ask: ActHeldAsk, deadline: Instant) -> bool {
        if ask.check().is_err() {
            return self.takes(ask, deadline);
        }
        let id = ask.id.clone();
        if let Err(error) = self.add(ask) {
            eprintln!("act/holds: {id} is taken, though it can't be written down: {error}");
        }
        Instant::now() < deadline
    }

    /// The same, for an ask nobody waits for a yes to.
    pub fn keeps(&self, ask: ActHeldAsk) -> bool {
        let id = ask.id.clone();
        self.add(ask)
            .inspect_err(|error| eprintln!("act/holds: {id} is refused, not written down: {error}"))
            .is_ok()
    }

    fn add(&self, ask: ActHeldAsk) -> io::Result<()> {
        ask.check()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.0))?;
        // One that is asked again, or renewed, is the same ask.
        self.change(|list| {
            if !list.has(&ask.id) {
                list.asks.push(ask);
            }
        })
    }

    /// Whether this part, or the last one of it, wrote down how `id` ended. By what is in memory: no file
    /// is read, so there is no doubt in it.
    pub fn knows_the_end_of(&self, id: &str) -> bool {
        self.lock().now.end_of(id).is_some()
    }

    /// `id` is this part's no more, and its end is somebody else's to tell.
    pub fn over(&self, id: &str) -> io::Result<()> {
        self.change(|list| list.asks.retain(|held| held.id != id))
    }

    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Said on a change alone.
    fn change(&self, change: impl FnOnce(&mut ActHolds)) -> io::Result<()> {
        let mut kept = self.lock();
        let was = kept.now.clone();
        change(&mut kept.now);
        kept.unwritten |= kept.now != was;
        let done = kept.write();
        self.see_to_it(&mut kept, done)
    }

    /// Tells every end that is due, `at_us` on the bus's clock if it is the one just come.
    fn tell(&self, just: Option<(&str, u64)>) -> io::Result<()> {
        let mut kept = self.lock();
        let done = kept.tell(just);
        self.see_to_it(&mut kept, done)
    }

    /// What wasn't `done` is tried again until it is, on its own: this may be the last thing the part has
    /// to do for hours.
    fn see_to_it(&self, kept: &mut Kept, done: io::Result<()>) -> io::Result<()> {
        if done.is_err() && !std::mem::replace(&mut kept.again, true) {
            let list = Arc::downgrade(&self.0);
            let tries = std::thread::Builder::new().spawn(move || {
                loop {
                    std::thread::sleep(AGAIN);
                    // Gone with its part: the next one goes by what is written.
                    let Some(list) = list.upgrade().map(Self) else {
                        return;
                    };
                    let mut kept = list.lock();
                    if kept.tell(None).is_ok() {
                        kept.again = false;
                        return;
                    }
                }
            });
            kept.again = tries.is_ok();
        }
        done
    }
}

impl Kept {
    /// Writes the list, unless it stands so already.
    fn write(&mut self) -> io::Result<()> {
        if !self.unwritten {
            return Ok(());
        }
        let at_us = self.bus.now().monotonic_us;
        let sent = self.out.publish_json(at_us, &self.now).map(drop);
        // Whether it is kept is read back: a publisher says a failed save once, and a failure to reach a
        // reader is one too.
        let kept = self.bus.latest(&self.topic).ok().flatten();
        let kept = kept.and_then(|kept| kept.parse::<ActHolds>().ok());
        self.unwritten = kept.as_ref() != Some(&self.now);
        match self.unwritten {
            true => sent.and(Err(io::Error::other("the list was not kept"))),
            false => Ok(()),
        }
    }

    fn tell(&mut self, just: Option<(&str, u64)>) -> io::Result<()> {
        let mut done = Ok(());
        let mut due = self.now.telling.clone().into_iter();
        // No more at once than the list keeps, so whoever misses one of them finds it there.
        for end in due.by_ref().take(ActHolds::ENDS_KEPT) {
            let Some(tells) = &mut self.tells else {
                return self.write();
            };
            let at_us = just
                .filter(|(id, _)| *id == end.id)
                .map_or(end.at_us, |(_, at_us)| at_us);
            match told(tells, at_us, &end) {
                Ok(()) => {
                    self.now.told(&end.id);
                    self.unwritten = true;
                }
                // The rest wait behind it, so they go out in their order.
                Err(error) => {
                    done = Err(error);
                    break;
                }
            }
        }
        if done.is_ok() && due.next().is_some() {
            done = Err(io::Error::other("the other ends are told next"));
        }
        done.and(self.write())
    }
}

/// `act`, out on `act/progress`.
fn told(tells: &mut Publisher, at_us: u64, act: &ActProgress) -> io::Result<()> {
    let sent = tells.publish_json(at_us, act)?;
    match tells.failing() && sent.delivered == 0 {
        true => Err(io::Error::other("act/progress can't be used")),
        false => Ok(()),
    }
}

/// The parts the voice may be, by the names they tell under.
pub const VOICE: &[&str] = &["voice", "speak"];

/// Where an ask stands, by the lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Where {
    /// A part has it.
    Held,
    /// This is its end, told or about to be.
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
    holds: Holds,
}

impl ActEnds {
    /// `act/progress` declared on `bus` as `source`. An end the last one of this part had written is told as
    /// it stands. What it left open ends here, unless this process has read its list already
    /// ([`Holds::on`]): then it is that reader's.
    pub fn on(bus: &Bus, source: &str) -> io::Result<Self> {
        let (holds, left) = Holds::on(bus, source)?;
        {
            let mut kept = holds.lock();
            if kept.tells.is_none() {
                let declared = ActProgress::declaration();
                kept.tells = Some(bus.publisher_declared(ActProgress::TOPIC, &declared, source)?);
            }
        }
        let mut ends = Self { holds };
        // What can't be told now is tried again.
        let _ = ends.holds.tell(None);
        for ask in left {
            let _ = ends.left(bus, &ask);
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
            effect: None,
            changes: Vec::new(),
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

    /// The end `id` has already, told once more as it stands, for whoever asks for the same again; whether
    /// it has one.
    pub fn tells_again(&mut self, id: &str) -> bool {
        let Some(end) = self.holds.lock().now.end_of(id).cloned() else {
            return false;
        };
        let _ = self.holds.change(|list| list.ends(end));
        // What can't be told now is tried again.
        let _ = self.holds.tell(None);
        true
    }

    /// Stamped on the bus's own clock, for a scene; whether it can be.
    pub fn stamp_monotonic_clock(&mut self) -> bool {
        let mut kept = self.holds.lock();
        (kept.tells.as_mut()).is_some_and(Publisher::stamp_monotonic_clock)
    }

    /// An act that waits or started. It is on no list: whoever misses it hears its end.
    pub fn goes_on(&mut self, act: &ActProgress) -> io::Result<()> {
        let mut kept = self.holds.lock();
        kept.tells
            .as_mut()
            .map_or(Ok(()), |tells| tells.publish_json(act.at_us, act).map(drop))
    }

    /// `end`, told.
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
        // Told also when it can't be written now: whoever waits for it would wait on.
        let _ = self.holds.change(|list| list.ends(progress.clone()));
        self.holds.tell(Some((&progress.id, at_us)))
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

/// The ends alone that `act/progress` tells, each as [`RobotOutcome`]: for a test that asks how an act
/// went, whoever tells it.
pub struct Ends(Subscriber);

/// [`Ends`], as `name` reads them from here on.
pub fn ends(bus: &Bus, name: &str) -> io::Result<Ends> {
    bus.subscribe_typed(ActProgress::TOPIC, name, ActProgress::TYPE)
        .map(Ends)
}

impl Ends {
    /// The next end, or none within `wait`: its message as it came, with the end in it.
    pub fn recv(&mut self, wait: Duration) -> io::Result<Option<Message>> {
        let until = Instant::now() + wait;
        while let Some(message) = (self.0).recv(until.saturating_duration_since(Instant::now()))? {
            let act: ActProgress = message.parse().map_err(io::Error::other)?;
            if let Some(end) = act.end() {
                let payload = serde_json::to_vec(&end)?;
                return Ok(Some(Message { payload, ..message }));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{ActStatus, Actor, Went};

    /// One end in, one out, of the same act and the same moment: a skill's run and work too. Who reads
    /// the ends alone hears each, and not what only began.
    #[test]
    fn an_end_is_told_once_whoever_did_it() {
        let root = std::env::temp_dir().join(format!("act-ends-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut alone = super::ends(&bus, "alone").unwrap();
        let mut new = bus.subscribe(ActProgress::TOPIC, "test").unwrap();
        let mut ends = ActEnds::on(&bus, "body").unwrap();
        let end = |who, ask: &str, outcome, why: Option<&str>| RobotOutcome {
            ask: ask.into(),
            cause: Some("line-1".into()),
            who,
            what: "move.nod".into(),
            outcome,
            effect: None,
            changes: Vec::new(),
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
            let begins = ActProgress {
                status: ActStatus::Started,
                began: true,
                why: None,
                ..ActProgress::of(end).unwrap()
            };
            ends.goes_on(&begins).unwrap();
            ends.tell_for(90, end, (n == 0).then_some(7)).unwrap();
        }
        let wait = Duration::from_millis(200);
        for end in &told {
            let heard: RobotOutcome = alone.recv(wait).unwrap().unwrap().parse().unwrap();
            assert_eq!(heard, *end);
        }
        assert!(alone.recv(Duration::ZERO).unwrap().is_none());
        let mut heard = || -> ActProgress {
            let began: ActProgress = new.recv(wait).unwrap().unwrap().parse().unwrap();
            assert_eq!(began.status, ActStatus::Started);
            new.recv(wait).unwrap().unwrap().parse().unwrap()
        };
        let acts: Vec<ActProgress> = told.iter().map(|_| heard()).collect();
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

    /// The virtual lamp's voice opened second, on the scene's clock, and told its ends on the host's:
    /// nobody heard them. The second door says so now.
    #[test]
    fn a_part_has_one_clock() {
        let root = std::env::temp_dir().join(format!("act-clock-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let scenes = Bus::new(&root).unwrap().boot_id(Some("a-scene"));
        let voice = ActEnds::on(&bus, "voice").unwrap();
        assert!(ActEnds::on(&bus, "voice").is_ok());
        assert!(ActEnds::on(&scenes, "voice").is_err());
        assert!(ActEnds::on(&scenes, "sound").is_ok());
        drop(voice);
        assert!(ActEnds::on(&scenes, "voice").is_ok(), "the first is gone");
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
            assert!(ends.holds().takes(ask(id), soon()));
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
        assert!(holds.takes(ask("a-4"), soon()));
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
            effect: None,
            changes: Vec::new(),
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
            assert!(ends.holds().takes(ask("a-1"), soon()));
            assert!(ends.holds().takes(ask("a-2"), soon()));
            // Another ask's end in between changes nothing of it.
            ends.tell(90, &did("a-2").end().unwrap()).unwrap();
            let its = did("a-1");
            match stops {
                "before it is written" => {}
                "after" => ends.tell(90, &its.end().unwrap()).unwrap(),
                _ => {
                    ends.holds.change(|list| list.ends(its.clone())).unwrap();
                    if stops == "as it is told" {
                        ends.goes_on(&its).unwrap();
                    }
                }
            }
            // Once it is written, that is its end for whoever looks.
            let found = match stops {
                "before it is written" => Where::Held,
                _ => Where::Ended(Box::new(its)),
            };
            assert_eq!(at("a-1"), found, "{stops}");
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
        assert!(ends.holds().takes(ask("open"), soon()));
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

    /// The list can't be written for a while: nothing is taken meanwhile, also the second time, when the
    /// publisher says nothing about it any more. What ended meanwhile is written with the next change
    /// (Rooms A's cases).
    #[test]
    fn what_cant_be_written_down_is_not_taken() {
        use std::os::unix::fs::PermissionsExt as _;
        let root = std::env::temp_dir().join(format!("act-full-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut ends = ActEnds::on(&bus, "body").unwrap();
        assert!(ends.holds().takes(ask("open"), soon()));
        let folder = root.join(ActHolds::topic("body"));
        let may = |mode| {
            std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        may(0o500);
        for id in ["a-1", "a-2", "a-3"] {
            assert!(!ends.holds().takes(ask(id), soon()), "{id}");
            assert_eq!(find(&bus, &["body"], id), Where::Nobody, "{id}");
        }
        assert!(ends.tell(90, &did("open").end().unwrap()).is_err());
        assert_eq!(find(&bus, &["body"], "open"), Where::Held);
        may(0o700);
        // Nothing else ends, and the part goes on: it is written all the same.
        let open = Where::Ended(Box::new(did("open")));
        within_10_s(|| find(&bus, &["body"], "open") == open);
        for id in ["a-1", "a-2", "a-3"] {
            let mut no = did(id).end().unwrap();
            (no.outcome, no.why) = (Went::Dropped, Some("busy".into()));
            ends.tell(91, &no).unwrap();
        }
        let left = held(&bus, "body").unwrap().unwrap();
        assert_eq!((left.asks, left.telling), (Vec::new(), Vec::new()));
        assert_eq!(find(&bus, &["body"], "open"), open);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn within_10_s(mut so: impl FnMut() -> bool) {
        let from = Instant::now();
        while !so() {
            assert!(from.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// `act/progress` can't be used as the part's last end comes. Who looks finds it, and it is told once
    /// the topic is back, with nothing else to do for the part (Rooms A's case).
    #[test]
    fn an_end_that_couldnt_go_out_goes_out_by_itself() {
        let root = std::env::temp_dir().join(format!("act-owed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut heard = bus.subscribe(ActProgress::TOPIC, "test").unwrap();
        let mut ends = ActEnds::on(&bus, "body").unwrap();
        assert!(ends.holds().takes(ask("a-1"), soon()));
        let (topic, away) = (root.join(ActProgress::TOPIC), root.join("away"));
        std::fs::rename(&topic, &away).unwrap();
        std::fs::write(&topic, "no topic").unwrap();
        assert!(ends.tell(90, &did("a-1").end().unwrap()).is_err());
        let its = Where::Ended(Box::new(did("a-1")));
        assert_eq!(find(&bus, &["body"], "a-1"), its);
        assert!(heard.recv(Duration::ZERO).unwrap().is_none());
        {
            // No try falls in between.
            let _still = ends.holds.lock();
            std::fs::remove_file(&topic).unwrap();
            std::fs::rename(&away, &topic).unwrap();
        }
        let mut told = None;
        within_10_s(|| {
            told = heard.recv(Duration::ZERO).unwrap();
            told.is_some()
        });
        assert_eq!(told.unwrap().parse::<ActProgress>().unwrap(), did("a-1"));
        assert_eq!(find(&bus, &["body"], "a-1"), its);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `act/progress` can't be used for as long as it takes the part to end more asks than it keeps told
    /// ends of. Each stays to be told, over a new start too, until it is; and once the list is too long
    /// to be written, the part takes nothing more (Rooms A's case).
    #[test]
    fn however_many_ends_cant_go_out_none_is_taken_for_told() {
        let root = std::env::temp_dir().join(format!("act-many-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut heard = bus.subscribe(ActProgress::TOPIC, "test").unwrap();
        let mut ends = ActEnds::on(&bus, "body").unwrap();
        let (topic, away) = (root.join(ActProgress::TOPIC), root.join("away"));
        std::fs::rename(&topic, &away).unwrap();
        std::fs::write(&topic, "no topic").unwrap();
        let mut taken = Vec::new();
        while ends
            .holds()
            .takes(ask(&format!("e-{}", taken.len())), soon())
        {
            let id = format!("e-{}", taken.len());
            assert!(ends.tell(90, &did(&id).end().unwrap()).is_err());
            taken.push(id);
            assert!(taken.len() < 10_000, "a list has a size");
        }
        assert!(taken.len() > 2 * ActHolds::ENDS_KEPT, "{}", taken.len());
        for id in &taken[..taken.len() - 1] {
            let its = Where::Ended(Box::new(did(id)));
            assert_eq!(find(&bus, &["body"], id), its);
        }
        assert!(heard.recv(Duration::ZERO).unwrap().is_none());
        // The next one of the part begins while it still can't tell any.
        let written = held(&bus, "body").unwrap().unwrap().telling.len();
        drop(ends);
        std::fs::remove_file(&topic).unwrap();
        std::fs::rename(&away, &topic).unwrap();
        let _next = ActEnds::on(&bus, "body").unwrap();
        let mut told: Vec<String> = Vec::new();
        within_10_s(|| {
            while let Some(message) = heard.recv(Duration::ZERO).unwrap() {
                let end: ActProgress = message.parse().unwrap();
                told.push(end.id);
            }
            told.len() >= written
        });
        assert_eq!(told, taken[..written], "each once, in their order");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// One whose asker no longer waits is known as such only once it stands on the list: the asker may
    /// have looked before.
    #[test]
    fn an_ask_taken_past_its_time_says_so() {
        let root = std::env::temp_dir().join(format!("act-late-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let ends = ActEnds::on(&bus, "body").unwrap();
        assert!(!ends.holds().takes(ask("late"), Instant::now()));
        assert!(held(&bus, "body").unwrap().unwrap().has("late"));
        let mut unnamed = ask("a-9");
        unnamed.what = "Nod now".into();
        assert!(!ends.holds().takes(unnamed, soon()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
