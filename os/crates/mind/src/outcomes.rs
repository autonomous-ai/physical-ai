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
//!   `pai-actions` ends with none (`list_reminders`, `pai_actions::server::has_outcome`): told at
//!   once, with no `state`, as `remember` is.
//! - The voice's end of the mind's own words is kept too: a cut by the person is what the next
//!   line is told of ([`Kept::cut_of`], `crate::repair`).
use pai_bus::Bus;
use pai_msgs::{RobotOutcome, Went};
use serde_json::Value;
use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// The most the words after a round's acts wait for those acts' outcomes, all of them together.
/// A setting's outcome comes as its reply does; a nod's at its end, about a second on.
pub const OUTCOME_WAIT: Duration = Duration::from_millis(1_500);
/// Outcomes kept, the newest last: a line asks at most [`crate::acts::MOST_ACTS`] acts, and
/// other parts' asks end on the same topic meanwhile.
pub const KEPT: usize = 64;
/// How long the reader waits for the next outcome before it looks again.
const READ_EVERY: Duration = Duration::from_millis(500);
/// The reader's name on the topic.
const SUBSCRIBER: &str = "mind";

/// The newest outcomes, by ask, and a wake for whoever waits on one.
#[derive(Default)]
pub struct Kept {
    outcomes: Mutex<VecDeque<RobotOutcome>>,
    arrived: Condvar,
    // A task can finish many ordinary outcomes before the next conversation.
    runs: Mutex<VecDeque<Run>>,
}

struct Run {
    ask: String,
    cause: String,
    accepted: bool,
    end: Option<Went>,
}

impl Kept {
    /// Register before sending. The actor can finish before the goal reply arrives.
    pub(crate) fn watch_run(&self, ask: &str, cause: &str) {
        if let Ok(mut runs) = self.runs.lock() {
            if runs.len() >= KEPT {
                runs.pop_front();
            }
            runs.push_back(Run {
                ask: ask.into(),
                cause: cause.into(),
                accepted: false,
                end: None,
            });
        }
    }

    pub(crate) fn run_reply(&self, ask: &str, accepted: bool) {
        if let Ok(mut runs) = self.runs.lock() {
            if accepted {
                if let Some(run) = runs.iter_mut().find(|run| run.ask == ask) {
                    run.accepted = true;
                }
            } else {
                runs.retain(|run| run.ask != ask);
            }
        }
    }

    /// Only the terminal state goes into the next prompt, once. No text from the agent.
    pub(crate) fn take_news(&self, system: &mut String) {
        if let Ok(mut runs) = self.runs.lock() {
            runs.retain(|run| {
                let (true, Some(end)) = (run.accepted, run.end) else { return true };
                system.push_str(match end {
                    Went::Did => "\n\nA previously confirmed agent task finished. Its answer is not included.",
                    Went::Failed => "\n\nA previously confirmed agent task failed.",
                    Went::Cut => "\n\nA previously confirmed agent task was stopped.",
                    Went::Dropped => "\n\nA previously confirmed agent task did not start.",
                });
                false
            });
        }
    }

    /// One outcome kept, the oldest let go past [`KEPT`]; anyone waiting is woken.
    pub fn keep(&self, outcome: RobotOutcome) {
        if outcome.who == pai_msgs::Actor::Tasks
            && outcome.what == "run"
            && let Ok(mut runs) = self.runs.lock()
            && let Some(run) = runs
                .iter_mut()
                .find(|run| run.ask == outcome.ask && outcome.cause.as_ref() == Some(&run.cause))
        {
            run.end.get_or_insert(outcome.outcome);
        }
        if let Ok(mut outcomes) = self.outcomes.lock() {
            outcomes.push_back(outcome);
            while outcomes.len() > KEPT {
                outcomes.pop_front();
            }
        }
        self.arrived.notify_all();
    }

    /// The outcome of `ask`, kept already or coming before `until`; none by then.
    pub fn wait(&self, ask: &str, until: Instant) -> Option<RobotOutcome> {
        let mut outcomes = self.outcomes.lock().ok()?;
        loop {
            if let Some(outcome) = outcomes.iter().rev().find(|outcome| outcome.ask == ask) {
                return Some(outcome.clone());
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            outcomes = self.arrived.wait_timeout(outcomes, left).ok()?.0;
        }
    }

    /// Which of `decisions` had its words cut by the person, the newest kept: the voice's
    /// outcome of the words caused by it ended `cut`, by `person` (a say the person cut in on),
    /// or a reply the voice said for it and stopped (pai-world's `reply`, which names no one).
    /// A cut by a higher claim or by the mind's own cancel is no person's.
    pub fn cut_of(&self, decisions: &[String]) -> Option<String> {
        let outcomes = self.outcomes.lock().ok()?;
        outcomes
            .iter()
            .rev()
            .filter(|outcome| crate::repair::cut_by_the_person(outcome))
            .find_map(|outcome| {
                outcome
                    .cause
                    .as_ref()
                    .filter(|cause| decisions.contains(cause))
                    .cloned()
            })
    }
}

/// The actors whose outcomes are taken, as their units run (`deploy/product`): those the mind asks,
/// pai-tasks among them (the run of an agent task), and the two that end its words. A writer left
/// out has its outcomes refused by the bus here, unseen.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const ACTORS: &[pai_bus::Writer] = &[
    pai_bus::Writer::new("pai-body.service", "pai"),
    pai_bus::Writer::new("pai-actions.service", "pai"),
    pai_bus::Writer::new("pai-skills.service", "pai"),
    pai_bus::Writer::new("pai-tasks.service", "pai"),
    // The voice ends the mind's words it says, and pai-world a reply the voice said for a line.
    pai_bus::Writer::new("pai-voice.service", "root"),
    pai_bus::Writer::new("pai-world.service", "pai"),
];

/// `robot/outcome`'s reader: on Linux it takes an outcome only from one of the actors.
#[cfg(target_os = "linux")]
fn subscribe(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    bus.subscribe_from(RobotOutcome::TOPIC, SUBSCRIBER, RobotOutcome::TYPE, ACTORS)
}

/// Off Linux no sender is named, so a writer list would take nothing.
#[cfg(not(target_os = "linux"))]
fn subscribe(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(RobotOutcome::TOPIC, SUBSCRIBER, RobotOutcome::TYPE)
}

/// Starts the thread that keeps each outcome on `bus` in `kept`, for as long as the mind runs.
/// The subscription is made here, so a bus that refuses it fails the start.
pub fn read(bus: &Bus, kept: Arc<Kept>) -> io::Result<()> {
    let subscriber = subscribe(bus)?;
    keep_from(subscriber, kept)
}

/// The reading thread, on a subscription already made (a test names its senders).
pub fn keep_from(mut subscriber: pai_bus::Subscriber, kept: Arc<Kept>) -> io::Result<()> {
    std::thread::Builder::new()
        .name("mind-outcomes".into())
        .spawn(move || {
            loop {
                match subscriber.recv(READ_EVERY) {
                    Ok(Some(message)) => {
                        if let Ok(outcome) = message.parse::<RobotOutcome>()
                            && outcome.check().is_ok()
                        {
                            kept.keep(outcome);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("pai-mind: robot/outcome: {error}");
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
                "pai-skills",
                include_str!("../../../deploy/product/pai-skills.service"),
            ),
            (
                "pai-tasks",
                include_str!("../../../deploy/product/pai-tasks.service"),
            ),
            (
                "pai-voice",
                include_str!("../../../deploy/product/pai-voice.service"),
            ),
            (
                "pai-world",
                include_str!("../../../deploy/product/pai-world.service"),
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
            at_us: 1,
            took_ms: 900,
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
