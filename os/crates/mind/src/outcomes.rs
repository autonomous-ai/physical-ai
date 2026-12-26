//! What each act came to (`robot/outcome`, contract "An ask, a claim, an outcome"; the mind's
//! checklist, test 35): an actor that takes an ask ends it with one outcome, and the model is told
//! an act is done only when that outcome says so, and that it failed when it says that.
//!
//! - The outcomes are kept by their `ask` as they come ([`Kept`]), read off the bus by one thread
//!   ([`read`]): on Linux only from the actors the mind asks.
//! - After a round's acts, the words that follow wait for those acts' outcomes together, up to
//!   [`OUTCOME_WAIT`] in all. An act still going then (a nod not yet over, a long skill) is told
//!   as started, never as done ([`told`]).
//! - An ask its actor refused has no outcome and is not waited for, nor is a read, which
//!   its actor ends with none (`list_reminders`, `crate::has_outcome`): told at
//!   once, with no `state`, as `remember` is.
//! - The voice's end of the mind's own words is kept too: a cut by the person is what the next
//!   line is told of ([`Kept::cut_of`], `crate::repair`).
use pai_bus::Bus;
use pai_msgs::{RobotOutcome, TasksProgress, Went};
use serde_json::Value;
use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// The most the words after a round's acts wait for those acts' outcomes, all of them together.
/// A setting's outcome comes as its reply does; a nod's at its end, about a second on.
pub const OUTCOME_WAIT: Duration = Duration::from_millis(1_500);
/// The most they wait for a motion's ([`crate::acts::goes_on`]) when the person has heard nothing
/// yet: it goes on for seconds, so a longer wait is only silence. Time for one refused at once.
pub const MOTION_WAIT: Duration = Duration::from_millis(300);
/// Outcomes kept, the newest last: a line asks at most [`crate::acts::MOST_ACTS`] acts, and
/// other parts' asks end on the same topic meanwhile.
pub const KEPT: usize = 64;
/// How long the reader waits for the next outcome before it looks again.
const READ_EVERY: Duration = Duration::from_millis(500);
/// The reader's name on the topic.
const SUBSCRIBER: &str = "mind";

/// What the actors said.
#[derive(Default)]
struct Said {
    /// The newest outcomes, by ask.
    outcomes: VecDeque<RobotOutcome>,
    /// The asks whose work began, as `tasks/progress` last had it.
    begun: Vec<String>,
}

/// What each ask came to, and a wake for whoever waits on one.
#[derive(Default)]
pub struct Kept {
    said: Mutex<Said>,
    arrived: Condvar,
}

impl Kept {
    /// One outcome kept, the oldest let go past [`KEPT`]; anyone waiting is woken.
    pub fn keep(&self, outcome: RobotOutcome) {
        if let Ok(mut said) = self.said.lock() {
            said.outcomes.push_back(outcome);
            while said.outcomes.len() > KEPT {
                said.outcomes.pop_front();
            }
        }
        self.arrived.notify_all();
    }

    /// The work there is now, as `tasks/progress` says it.
    pub fn works(&self, works: TasksProgress) {
        if let Ok(mut said) = self.said.lock() {
            said.begun = works
                .tasks
                .into_iter()
                .filter_map(|work| work.ask)
                .collect();
        }
        self.arrived.notify_all();
    }

    /// The outcome of `ask`, kept already or coming before `until`; none by then.
    pub fn wait(&self, ask: &str, until: Instant) -> Option<RobotOutcome> {
        self.wait_for(until, |said| said.of(ask).cloned())
    }

    /// Whether the skill asked for as `ask` began, or why it didn't, once `pai-tasks` said so; none
    /// when it hasn't by `until`.
    pub fn began(&self, ask: &str, until: Instant) -> Option<Result<(), String>> {
        self.wait_for(until, |said| {
            if said.begun.iter().any(|begun| begun == ask) {
                return Some(Ok(()));
            }
            // A work that began and ended has its outcome; it was no refusal.
            let outcome = said.of(ask)?;
            Some(match outcome.outcome {
                Went::Did | Went::Cut => Ok(()),
                _ => Err(outcome.why.clone().unwrap_or_else(|| "refused".to_owned())),
            })
        })
    }

    fn wait_for<T>(&self, until: Instant, found: impl Fn(&Said) -> Option<T>) -> Option<T> {
        let mut said = self.said.lock().ok()?;
        loop {
            if let Some(found) = found(&said) {
                return Some(found);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            said = self.arrived.wait_timeout(said, left).ok()?.0;
        }
    }

    /// Which of `decisions` had its words cut by the person, the newest kept: the voice's
    /// outcome of the words caused by it ended `cut`, by `person` (a say the person cut in on),
    /// or a reply the voice said for it and stopped (pai-world's `reply`, which names no one).
    /// A cut by a higher claim or by the mind's own cancel is no person's. Nor is such a reply once the
    /// voice said the decision's words to their end: a talk that made room was cut there by the mind,
    /// and its rest said after it (contract 0.275).
    pub fn cut_of(&self, decisions: &[String]) -> Option<String> {
        let said = self.said.lock().ok()?;
        said.outcomes
            .iter()
            .rev()
            .filter(|outcome| crate::repair::cut_by_the_person(outcome))
            .find_map(|outcome| {
                outcome
                    .cause
                    .as_ref()
                    .filter(|cause| decisions.contains(cause))
                    .filter(|cause| outcome.what != crate::repair::REPLY || !said.whole(cause))
                    .cloned()
            })
    }
}

impl Said {
    fn of(&self, ask: &str) -> Option<&RobotOutcome> {
        let mut newest = self.outcomes.iter().rev();
        newest.find(|outcome| outcome.ask == ask)
    }

    /// Whether the words of `decision` were said to their end, by the voice's own word of the last of them.
    fn whole(&self, decision: &str) -> bool {
        let mut newest = self.outcomes.iter().rev();
        newest
            .find(|end| {
                end.who == pai_msgs::Actor::Voice
                    && end.what != crate::repair::REPLY
                    && end.cause.as_deref() == Some(decision)
            })
            .is_some_and(|end| end.outcome == Went::Did)
    }
}

/// The actors whose outcomes are taken, as their units run (`deploy/product`): those the mind asks,
/// pai-tasks among them (the run of an agent task), pai-light (how a light asked for went, contract
/// 0.28), and the two that end its words. A writer left out has its outcomes refused by the bus
/// here, unseen.
#[cfg_attr(any(not(target_os = "linux"), test), allow(dead_code))]
const ACTORS: &[pai_bus::Writer] = &[
    pai_bus::Writer::new("pai-body.service", "pai"),
    pai_bus::Writer::new("pai-actions.service", "pai"),
    pai_bus::Writer::new("pai-schedule.service", "pai"),
    pai_bus::Writer::new("pai-skills.service", "pai"),
    pai_bus::Writer::new("pai-tasks.service", "pai"),
    // How each light asked with an `id` went: the main test lamp's mind refused them all
    // (23 Dec 06:47, Builder 3's journal read on #12464).
    pai_bus::Writer::new("pai-light.service", "pai"),
    // Who says the mind's words ends them: `pai-speak`, and the old voice until it goes. And pai-world a reply the
    // voice said for a line.
    pai_bus::Writer::new("pai-voice.service", "root"),
    pai_bus::Writer::new("pai-speak.service", "pai"),
    // The volume: with it left out, "turn it down" is heard as only begun.
    pai_bus::Writer::new("pai-sound.service", "pai"),
    pai_bus::Writer::new("pai-world.service", "pai"),
    // An ask passed over, which no part will tell the end of (contract 0.115).
    pai_bus::Writer::new("pai-act.service", "pai"),
];

/// `tasks/progress`' reader, by its one writer.
#[cfg(target_os = "linux")]
fn subscribe_works(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    let (topic, kind) = (TasksProgress::TOPIC, TasksProgress::TYPE);
    bus.subscribe_from(topic, SUBSCRIBER, kind, TasksProgress::WRITERS)
}

/// Off Linux no sender is named, so a writer list would take nothing.
#[cfg(not(target_os = "linux"))]
fn subscribe_works(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(TasksProgress::TOPIC, SUBSCRIBER, TasksProgress::TYPE)
}

/// `robot/outcome`'s reader: on Linux it takes an outcome only from one of the actors.
#[cfg(all(target_os = "linux", not(test)))]
pub(crate) fn subscribe(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    bus.subscribe_from(RobotOutcome::TOPIC, SUBSCRIBER, RobotOutcome::TYPE, ACTORS)
}

/// Off Linux, and in a test, no sender is named, so a writer list would take nothing.
#[cfg(any(not(target_os = "linux"), test))]
pub(crate) fn subscribe(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(RobotOutcome::TOPIC, SUBSCRIBER, RobotOutcome::TYPE)
}

/// Starts the thread that keeps each outcome on `bus` in `kept`, for as long as the mind runs.
/// The subscription is made here, so a bus that refuses it fails the start.
pub fn read(bus: &Bus, kept: Arc<Kept>) -> io::Result<()> {
    let subscriber = subscribe(bus)?;
    keep_from(subscriber, kept)
}

/// As [`read`], the work there is (`tasks/progress`), from `pai-tasks` alone.
pub fn read_works(bus: &Bus, kept: Arc<Kept>) -> io::Result<()> {
    let subscriber = subscribe_works(bus)?;
    each(subscriber, "mind-works", move |works: TasksProgress| {
        kept.works(works);
    })
}

/// The reading thread, on a subscription already made (a test names its senders).
pub fn keep_from(subscriber: pai_bus::Subscriber, kept: Arc<Kept>) -> io::Result<()> {
    each(subscriber, "mind-outcomes", move |outcome: RobotOutcome| {
        if outcome.check().is_ok() {
            kept.keep(outcome);
        }
    })
}

/// Gives each message of `subscriber` to `take`, on a thread of that `name`.
fn each<T: serde::de::DeserializeOwned>(
    mut subscriber: pai_bus::Subscriber,
    name: &str,
    take: impl Fn(T) + Send + 'static,
) -> io::Result<()> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            loop {
                match subscriber.recv(READ_EVERY) {
                    Ok(Some(message)) => {
                        if let Ok(said) = message.parse() {
                            take(said);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("pai-mind: {}: {error}", subscriber.topic());
                        std::thread::sleep(READ_EVERY);
                    }
                }
            }
        })
        .map(|_| ())
}

/// What the model is told of an act its actor took (`taken`, `{ok: true, ...}`), once its outcome
/// came or the wait ended: done only on `did`; not done, with the actor's reason or how it went,
/// otherwise; and started, not done, while no outcome has come.
pub fn told(mut taken: Value, outcome: Option<&RobotOutcome>) -> Value {
    match outcome {
        Some(outcome) if outcome.outcome == Went::Did => taken["state"] = "done".into(),
        Some(outcome) => {
            let went = match outcome.outcome {
                Went::Did => "did",
                Went::Dropped => "dropped",
                Went::Failed => "failed",
                Went::Cut => "cut",
            };
            taken["ok"] = false.into();
            taken["state"] = went.into();
            taken["why"] = outcome.why.as_deref().unwrap_or(went).into();
        }
        None => taken["state"] = "started".into(),
    }
    // A run that was done may still have a step that wasn't: which one matters is the model's.
    if let Some(outcome) = outcome.filter(|outcome| !outcome.undone.is_empty()) {
        taken["undone"] = serde_json::json!(outcome.undone);
    }
    taken
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every actor the mind asks writes its own `robot/outcome`, and the mind takes each, as its
    /// product unit runs it: pai-tasks' was refused until it was listed (the agent task's run).
    #[test]
    fn every_actor_the_mind_asks_is_taken_as_its_unit_runs() {
        let units = [
            (
                "pai-body",
                include_str!("../../../deploy/product/pai-body.service"),
            ),
            (
                "pai-actions",
                include_str!("../../../deploy/product/pai-actions.service"),
            ),
            (
                "pai-schedule",
                include_str!("../../../deploy/product/pai-schedule.service"),
            ),
            (
                "pai-skills",
                include_str!("../../../deploy/product/pai-skills.service"),
            ),
            (
                "pai-tasks",
                include_str!("../../../deploy/product/pai-tasks.service"),
            ),
            (
                "pai-light",
                include_str!("../../../deploy/product/pai-light.service"),
            ),
            (
                "pai-voice",
                include_str!("../../../crates/voice/pai-voice.service"),
            ),
            (
                "pai-speak",
                include_str!("../../../deploy/product/pai-speak.service"),
            ),
            (
                "pai-sound",
                include_str!("../../../deploy/product/pai-sound.service"),
            ),
            (
                "pai-world",
                include_str!("../../../deploy/product/pai-world.service"),
            ),
            (
                "pai-act",
                include_str!("../../../deploy/product/pai-act.service"),
            ),
        ];
        for (name, unit) in units {
            let user = unit
                .lines()
                .find_map(|line| line.strip_prefix("User="))
                .unwrap_or("root")
                .trim();
            let unit_name = format!("{name}.service");
            assert!(
                ACTORS
                    .iter()
                    .any(|writer| writer.unit == unit_name && writer.user == user),
                "{unit_name} as {user}"
            );
        }
        assert_eq!(ACTORS.len(), units.len());
    }
    use pai_msgs::Actor;
    use serde_json::json;

    fn outcome(ask: &str, went: Went, why: Option<&str>) -> RobotOutcome {
        RobotOutcome {
            ask: ask.into(),
            cause: Some("l-1".into()),
            who: Actor::Body,
            what: "nod".into(),
            outcome: went,
            why: why.map(Into::into),
            by: None,
            by_ask: None,
            from: None,
            at_us: 1,
            took_ms: 900,
            undone: Vec::new(),
            heard: None,
        }
    }

    #[test]
    fn done_only_on_did_and_a_failure_says_why() {
        let taken = json!({"ok": true});
        let did = outcome("d-a1", Went::Did, None);
        assert_eq!(
            told(taken.clone(), Some(&did)),
            json!({"ok": true, "state": "done"})
        );
        // A dance whose move never reached the body, with its light shown.
        let lit = RobotOutcome {
            undone: vec![pai_msgs::Undone {
                what: "move.dance_chill".into(),
                outcome: Went::Failed,
                why: "not_reached".into(),
                by: None,
            }],
            ..did
        };
        assert_eq!(
            told(taken.clone(), Some(&lit)),
            json!({"ok": true, "state": "done", "undone": [
                {"what": "move.dance_chill", "outcome": "failed", "why": "not_reached"}]})
        );
        let failed = outcome("d-a1", Went::Failed, Some("stalled"));
        assert_eq!(
            told(taken.clone(), Some(&failed)),
            json!({"ok": false, "state": "failed", "why": "stalled"})
        );
        let dropped = outcome("d-a1", Went::Dropped, None);
        assert_eq!(
            told(taken.clone(), Some(&dropped)),
            json!({"ok": false, "state": "dropped", "why": "dropped"})
        );
        assert_eq!(told(taken, None), json!({"ok": true, "state": "started"}));
    }

    #[test]
    fn a_wait_takes_an_outcome_kept_before_it_or_coming_during_it() {
        let kept = Arc::new(Kept::default());
        kept.keep(outcome("early", Went::Did, None));
        let soon = Instant::now() + Duration::from_millis(50);
        assert_eq!(kept.wait("early", soon).unwrap().ask, "early");
        let later = Arc::clone(&kept);
        let teller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            later.keep(outcome("late", Went::Failed, None));
        });
        let started = Instant::now();
        let got = kept.wait("late", started + Duration::from_secs(2));
        teller.join().unwrap();
        assert_eq!(got.unwrap().outcome, Went::Failed);
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "woken, not timed out"
        );
        let none = Instant::now();
        assert!(
            kept.wait("never", none + Duration::from_millis(40))
                .is_none()
        );
        assert!(none.elapsed() >= Duration::from_millis(40));
    }

    /// An outcome said on the bus is kept by its ask; one the contract's check refuses is not.
    #[test]
    fn an_outcome_on_the_bus_is_kept_by_its_ask() {
        let root = tempfile::Builder::new()
            .prefix("mo")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let kept = Arc::new(Kept::default());
        let subscriber = bus
            .subscribe_typed(RobotOutcome::TOPIC, SUBSCRIBER, RobotOutcome::TYPE)
            .unwrap();
        keep_from(subscriber, Arc::clone(&kept)).unwrap();
        let mut body = bus
            .publisher_declared(RobotOutcome::TOPIC, &RobotOutcome::declaration(), "body")
            .unwrap();
        let mut unchecked = outcome("bad ask", Went::Did, None);
        unchecked.what = "nod".into();
        body.publish_json(1, &unchecked).unwrap();
        body.publish_json(2, &outcome("l-9-a1", Went::Did, None))
            .unwrap();
        let until = Instant::now() + Duration::from_secs(2);
        assert_eq!(kept.wait("l-9-a1", until).unwrap().outcome, Went::Did);
        assert!(kept.wait("bad ask", Instant::now()).is_none());
    }

    #[test]
    fn only_the_newest_are_kept() {
        let kept = Kept::default();
        for n in 0..KEPT + 3 {
            kept.keep(outcome(&format!("a{n}"), Went::Did, None));
        }
        let now = Instant::now();
        assert!(kept.wait("a0", now).is_none());
        assert!(kept.wait("a2", now).is_none());
        assert!(kept.wait("a3", now).is_some());
        assert!(kept.wait(&format!("a{}", KEPT + 2), now).is_some());
    }
}
