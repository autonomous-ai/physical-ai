//! The opt-in said back, once each way (phase 0's seventh line, #6543, with
//! the lead's addition on it): [`ON_LINE`] when the opt-in turns on, and
//! [`OFF_LINE`] when it turns off, through the voice's say service
//! (docs/speaking-first.md, "the say service"), the path other parts use to
//! have the lamp say something. It goes on the bus, as a goal on the voice's
//! `voice/say` action ([`BusSay`]).
//!
//! - The on line is said when the opt-in goes from off to on: a kept yes
//!   this part takes ([`crate::opt_in::OptIn::on`]) that was not said back.
//! - The off line is said when it goes from on to off: the last thing said
//!   back was the on line, and the opt-in is now off. That includes a
//!   forget (`memory/forgot` turns the opt-in off), so the person hears the
//!   lamp stopped looking. A lamp whose on line was never said says no off
//!   line.
//! - **The default (#7767).** With `PAI_NOTICING_BY_DEFAULT` on, the
//!   default's yes ([`Kept::by_default`], no file, nobody's yes) is owed no
//!   line and needs none (the first builder's 18 Nov 18:38). Nor is the off line owed for a no the voice kept
//!   (a spoken stop, `"by":"voice"`): the voice's own answer said it, once
//!   (19 Nov 13:55, "say so in one line"). The app's off still hears it.
//! - Once the voice has begun a line (`{"event":"begun"}`) it counts as
//!   said, and what it was (on, for which yes, or off) is kept in
//!   `pai-seen`'s own state folder ([`Store::set_said`]), never beside the
//!   yes in the consent folder, so a restart says neither again. A person
//!   talking over it doesn't bring it back. A record left over after the yes
//!   was removed means nothing: the yes is what is read.
//! - Not begun (no say service, refused, expired, dropped before it
//!   began): asked again after [`RETRY_US`], while it is still the line
//!   owed.
//! - An ask still out when the line owed changes (a forget before the on
//!   line began, or another yes) is withdrawn: the say service's cancel
//!   ([`CANCEL_LINE`], the voice's `say::CANCEL_LINE`) on that ask's own
//!   connection, since a connection closed cancels nothing. Once its answer
//!   comes the line now owed is asked for. Withdrawn before it began, the on
//!   line was never said, so no off line is owed after it.
use crate::opt_in::{Said, Store};
use pai_msgs::consent::Kept;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Said word for word when the opt-in turns on (the first builder's wording
/// on #6543, without "or slouching": posture is no longer read).
pub const ON_LINE: &str =
    "I'll look now and then to see if you're eating or drinking. I keep none of the pictures.";
/// Said word for word when the opt-in turns off, a forget's included.
pub const OFF_LINE: &str = "Okay, I've stopped looking at the desk.";
/// The say service's `skill`: logged and traced only.
pub const SKILL: &str = "seen";
/// Above a skill's 5: an answer to the person's own setting.
pub const PRIORITY: u8 = 6;
/// Not begun within this, it is `expired`.
pub const EXPIRES_IN_MS: u64 = 120_000;
/// A line not begun is asked again this long after.
pub const RETRY_US: u64 = 120_000_000;
/// The line that says `said`.
pub fn line(said: Said) -> &'static str {
    match said {
        Said::On { .. } => ON_LINE,
        Said::Off => OFF_LINE,
    }
}

/// What became of an ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// The voice began the line.
    Begun,
    /// It never began: why.
    NotBegun(String),
}

/// The voice, as this part asks it to say a line.
pub trait Mouth {
    /// Ask for `line`, not waiting for it.
    fn ask(&mut self, line: &str);
    /// What became of the last ask, once known.
    fn heard(&mut self) -> Option<Heard>;
    /// Withdraw the last ask, not waiting: its answer still comes through
    /// [`Mouth::heard`].
    fn cancel(&mut self);
}

/// What one step did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Idle,
    /// A line was asked for: on or off.
    Asked(Said),
    /// An ask is out.
    Waiting,
    /// An ask out is no longer the line owed: its cancel was sent, and its
    /// answer is awaited.
    Withdrawn(Said),
    /// The voice began it; `Err` when keeping that failed (it is still not
    /// said again in this run).
    Said(Said, Result<(), String>),
    /// It never began: asked again after [`RETRY_US`].
    NotSaid(Said, String),
}

/// The said-back's state across steps.
#[derive(Clone, Debug, Default)]
pub struct SaidBack {
    /// What an ask out is saying.
    asking: Option<Said>,
    /// What was said back in this run, kept or not.
    said_here: Option<Said>,
    /// A line not begun, and when it may be asked again.
    retry: Option<(Said, u64)>,
    /// The ask out was withdrawn.
    withdrawn: bool,
}

impl SaidBack {
    /// One step at `now_us`: `opted_in` as [`crate::opt_in::Step::stands`] says, `kept` as the
    /// store read it.
    pub fn step(
        &mut self,
        opted_in: bool,
        kept: &Kept,
        store: &impl Store,
        mouth: &mut impl Mouth,
        now_us: u64,
    ) -> Step {
        let owed = self.owed(opted_in, kept, store);
        if let Some(asked) = self.asking {
            return match mouth.heard() {
                None if !self.withdrawn && owed != Some(asked) => {
                    mouth.cancel();
                    self.withdrawn = true;
                    Step::Withdrawn(asked)
                }
                None => Step::Waiting,
                // Begun before the cancel reached it: it was said, if cut.
                Some(Heard::Begun) => {
                    self.asking = None;
                    self.withdrawn = false;
                    self.retry = None;
                    self.said_here = Some(asked);
                    Step::Said(
                        asked,
                        store.set_said(asked).map_err(|error| error.to_string()),
                    )
                }
                Some(Heard::NotBegun(why)) => {
                    self.asking = None;
                    // Withdrawn, the line now owed is asked at once.
                    self.retry = (!std::mem::take(&mut self.withdrawn))
                        .then(|| (asked, now_us.saturating_add(RETRY_US)));
                    Step::NotSaid(asked, why)
                }
            };
        }
        let Some(owed) = owed else {
            return Step::Idle;
        };
        if self
            .retry
            .is_some_and(|(line, at)| line == owed && now_us < at)
        {
            return Step::Idle;
        }
        mouth.ask(line(owed));
        self.asking = Some(owed);
        Step::Asked(owed)
    }

    /// The last line said back: in this run, else as kept.
    fn last(&self, store: &impl Store) -> Option<Said> {
        self.said_here.or_else(|| store.said())
    }

    /// The line owed now, if any: on for a kept yes not said back, off only
    /// after an on line was said.
    fn owed(&self, opted_in: bool, kept: &Kept, store: &impl Store) -> Option<Said> {
        let last = self.last(store);
        if opted_in && kept.by_default {
            // The default's on, a yes nobody gave, is said by nobody: no
            // told line under `PAI_NOTICING_BY_DEFAULT` (#7767, the first
            // builder's 18 Nov 18:38).
            return None;
        }
        if !opted_in && said_by_the_voice(kept) {
            // A spoken stop's no: the voice's own answer said it (#7767,
            // "say so in one line", the first builder's 19 Nov 13:55).
            return None;
        }
        if opted_in {
            let said = last.is_some_and(|last| last.is_on_for(kept));
            (!said).then(|| Said::on_for(kept))
        } else {
            matches!(last, Some(Said::On { .. })).then_some(Said::Off)
        }
    }
}

/// A no kept by the voice (a spoken stop), whose answer already said it.
fn said_by_the_voice(kept: &Kept) -> bool {
    kept.no && kept.by.as_deref() == Some(pai_msgs::consent::BY_VOICE)
}

/// The ask's one JSON line.
pub fn ask_line(line: &str) -> String {
    let ask = serde_json::json!({
        "skill": SKILL,
        "text": line,
        "priority": PRIORITY,
        "expires_in_ms": EXPIRES_IN_MS,
    });
    format!("{ask}\n")
}

/// The voice's say action on the bus (`voice/say`): a goal on its private
/// goal service, which takes
/// `pai-eyes.service` as a writer. "Begun" is the action's feedback
/// (`{"event":"begun"}`), and any other end is its result's `outcome`
/// (`refused`, `expired`, `dropped`, …). A withdrawn ask is the action's
/// cancel. Each ask runs on a thread of its own, so nothing waits for it.
pub struct BusSay {
    bus: pai_bus::Bus,
    answer: Option<Receiver<Heard>>,
    /// The last ask's withdrawal, read by its thread.
    withdrawn: Option<Arc<AtomicBool>>,
}

/// The voice's say action (`say::action`'s name and message stem).
pub const SAY_ACTION: &str = "voice/say";
pub const SAY_STEM: &str = "pai_msgs/Say";
/// How this part names itself on the bus.
const SAY_SOURCE: &str = "seen";
/// How long the goal and cancel services may take to answer.
const SAY_CALL_WAIT: Duration = Duration::from_secs(5);
/// One wait for the action's feedback or result.
const SAY_POLL: Duration = Duration::from_millis(50);

impl BusSay {
    pub fn new(bus: pai_bus::Bus) -> Self {
        Self {
            bus,
            answer: None,
            withdrawn: None,
        }
    }
}

/// A call id of this process's own.
fn say_call_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "seen-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// One ask as a goal, waited on until it begins or ends.
fn ask_on_bus(bus: &pai_bus::Bus, line: &str, withdrawn: &AtomicBool) -> Heard {
    // The feedback and result are subscribed here, before the goal, so
    // neither can come before this client hears them.
    let mut client =
        match pai_bus::action::Client::new_private(bus, SAY_ACTION, SAY_STEM, SAY_SOURCE) {
            Ok(client) => client,
            Err(error) => return Heard::NotBegun(format!("no say action: {error}")),
        };
    if withdrawn.load(Ordering::Acquire) {
        return Heard::NotBegun("withdrawn before it was asked".into());
    }
    let body: serde_json::Value = match serde_json::from_str(ask_line(line).trim()) {
        Ok(body) => body,
        Err(error) => return Heard::NotBegun(format!("the ask: {error}")),
    };
    let call = say_call_id();
    let goal = match client.goal(&call, &body, SAY_CALL_WAIT) {
        Ok(Ok(goal)) => goal,
        Ok(Err(reason)) => return Heard::NotBegun(format!("refused: {reason}")),
        Err(error) => return Heard::NotBegun(format!("the say action: {error}")),
    };
    let until = Instant::now() + Duration::from_millis(EXPIRES_IN_MS) + Duration::from_secs(10);
    let mut cancel_sent = false;
    loop {
        if !cancel_sent && withdrawn.load(Ordering::Acquire) {
            cancel_sent = true;
            // A refused or lost cancel leaves the ask to its own end.
            let _ = client.cancel(&format!("{call}-cancel"), &goal, SAY_CALL_WAIT);
        }
        if let Ok(Some(feedback)) = client.feedback(SAY_POLL)
            && feedback.goal_id == goal
            && feedback
                .body
                .get("event")
                .and_then(serde_json::Value::as_str)
                == Some("begun")
        {
            // Begun is enough: the line is being said.
            return Heard::Begun;
        }
        if let Ok(Some(result)) = client.result(Duration::ZERO)
            && result.goal_id == goal
        {
            let outcome = result
                .body
                .get("outcome")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("ended");
            // Spoken with its feedback missed is still said.
            return if outcome == "spoken" {
                Heard::Begun
            } else {
                Heard::NotBegun(outcome.to_owned())
            };
        }
        if Instant::now() >= until {
            return Heard::NotBegun("the say action never answered".into());
        }
    }
}

impl Mouth for BusSay {
    fn ask(&mut self, line: &str) {
        let (tell, answer) = mpsc::channel();
        let bus = self.bus.clone();
        let line = line.to_owned();
        let withdrawn = Arc::new(AtomicBool::new(false));
        let its = Arc::clone(&withdrawn);
        std::thread::spawn(move || {
            let _ = tell.send(ask_on_bus(&bus, &line, &its));
        });
        self.answer = Some(answer);
        self.withdrawn = Some(withdrawn);
    }

    fn cancel(&mut self) {
        if let Some(withdrawn) = self.withdrawn.as_ref() {
            withdrawn.store(true, Ordering::Release);
        }
    }

    fn heard(&mut self) -> Option<Heard> {
        let answer = self.answer.as_ref()?;
        let heard = match answer.try_recv() {
            Ok(heard) => heard,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Heard::NotBegun("the ask was lost".into()),
        };
        self.answer = None;
        self.withdrawn = None;
        Some(heard)
    }
}

#[cfg(test)]
mod bus_say_tests {
    use super::*;
    use pai_bus::action::{Outcome as Kind, Server};
    use pai_bus::service::{Caller, Writer};
    use serde_json::json;

    const WAIT: Duration = Duration::from_secs(10);

    /// A bus of its own, and the voice's say action on it as a test server
    /// that takes every caller as `pai-eyes.service`.
    struct Fixture(pai_bus::Bus);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let root = format!(
                "/tmp/seensay{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            std::fs::create_dir(&root).unwrap();
            Self(pai_bus::Bus::new(root).unwrap())
        }
        fn voice(&self) -> Server {
            Server::bind_private_for_test(
                &self.0,
                SAY_ACTION,
                SAY_STEM,
                "voice",
                // The product's writer is `pai-eyes.service` as `pai`; the
                // test seam names the caller, and `root` is a user every
                // test machine has.
                &[Writer::new("pai-eyes.service", "root")],
                Caller {
                    pid: 1,
                    uid: 0,
                    unit: Some("pai-eyes.service".into()),
                },
            )
            .unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0.root());
        }
    }

    /// The mouth's answer, waited for.
    fn heard(mouth: &mut BusSay) -> Heard {
        let until = Instant::now() + WAIT;
        loop {
            if let Some(heard) = mouth.heard() {
                return heard;
            }
            assert!(Instant::now() < until, "no answer");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The goal is the ask, word for word; "begun" is said.
    #[test]
    fn a_line_begun_by_the_voice_is_said() {
        let bus = Fixture::new();
        let mut voice = bus.voice();
        let mut mouth = BusSay::new(bus.0.clone());
        mouth.ask(OFF_LINE);
        let goal = voice.recv_goal(WAIT).unwrap().expect("a goal");
        let asked: serde_json::Value = serde_json::from_str(ask_line(OFF_LINE).trim()).unwrap();
        assert_eq!(goal.body, asked);
        let id = voice.accept(goal).unwrap();
        voice
            .feedback(&id, &json!({"event":"begun","at_us":1}))
            .unwrap();
        assert_eq!(heard(&mut mouth), Heard::Begun);
        voice
            .finish(&id, Kind::Succeeded, &json!({"outcome":"spoken"}))
            .unwrap();
    }

    /// A refused goal, and one that ended unsaid, are not said, with why.
    #[test]
    fn a_line_refused_or_ended_unsaid_is_not_said() {
        let bus = Fixture::new();
        let mut voice = bus.voice();
        let mut mouth = BusSay::new(bus.0.clone());
        mouth.ask(ON_LINE);
        let goal = voice.recv_goal(WAIT).unwrap().expect("a goal");
        voice.refuse(goal, "busy").unwrap();
        assert_eq!(heard(&mut mouth), Heard::NotBegun("refused: busy".into()));
        mouth.ask(ON_LINE);
        let goal = voice.recv_goal(WAIT).unwrap().expect("a goal");
        let id = voice.accept(goal).unwrap();
        voice
            .finish(&id, Kind::Failed, &json!({"outcome":"expired"}))
            .unwrap();
        assert_eq!(heard(&mut mouth), Heard::NotBegun("expired".into()));
    }

    /// Spoken with its feedback missed is still said.
    #[test]
    fn a_line_spoken_is_said_without_its_feedback() {
        let bus = Fixture::new();
        let mut voice = bus.voice();
        let mut mouth = BusSay::new(bus.0.clone());
        mouth.ask(ON_LINE);
        let goal = voice.recv_goal(WAIT).unwrap().expect("a goal");
        let id = voice.accept(goal).unwrap();
        voice
            .finish(&id, Kind::Succeeded, &json!({"outcome":"spoken"}))
            .unwrap();
        assert_eq!(heard(&mut mouth), Heard::Begun);
    }

    /// A withdrawn ask is the action's cancel, for that goal; its end still
    /// answers.
    #[test]
    fn a_withdrawn_line_is_cancelled_on_the_action() {
        let bus = Fixture::new();
        let mut voice = bus.voice();
        let mut mouth = BusSay::new(bus.0.clone());
        mouth.ask(ON_LINE);
        let goal = voice.recv_goal(WAIT).unwrap().expect("a goal");
        let id = voice.accept(goal).unwrap();
        mouth.cancel();
        let cancel = voice.recv_cancel(WAIT).unwrap().expect("a cancel");
        assert_eq!(cancel.goal_id, id);
        voice
            .finish(&id, Kind::Cancelled, &json!({"outcome":"cancelled"}))
            .unwrap();
        assert_eq!(heard(&mut mouth), Heard::NotBegun("cancelled".into()));
    }

    /// No voice on the bus: not said, and the mouth doesn't hang.
    #[test]
    fn with_no_voice_nothing_is_said() {
        let bus = Fixture::new();
        let mut mouth = BusSay::new(bus.0.clone());
        mouth.ask(ON_LINE);
        assert!(matches!(heard(&mut mouth), Heard::NotBegun(_)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io;

    /// The said-back record, in memory.
    #[derive(Default)]
    struct Memory {
        said: RefCell<Option<Said>>,
        keeps_nothing: bool,
    }

    impl Store for Memory {
        fn said(&self) -> Option<Said> {
            *self.said.borrow()
        }
        fn set_said(&self, said: Said) -> io::Result<()> {
            if self.keeps_nothing {
                return Err(io::Error::other("read-only"));
            }
            *self.said.borrow_mut() = Some(said);
            Ok(())
        }
    }

    /// The voice, as told.
    #[derive(Default)]
    struct Voice {
        asked: Vec<String>,
        next: Option<Heard>,
        cancels: usize,
    }

    impl Mouth for Voice {
        fn ask(&mut self, line: &str) {
            self.asked.push(line.to_owned());
        }
        fn heard(&mut self) -> Option<Heard> {
            self.next.take()
        }
        fn cancel(&mut self) {
            self.cancels += 1;
        }
    }

    fn yes(at: u64) -> Kept {
        Kept {
            yes: true,
            by: Some("app".into()),
            at_unix_s: Some(at),
            ..Kept::default()
        }
    }

    fn on(at: u64) -> Said {
        Said::On {
            for_at_unix_s: Some(at),
        }
    }

    #[test]
    fn the_default_says_no_on_line_and_a_spoken_stop_no_second_off() {
        let by_default = Kept {
            yes: true,
            by: Some(pai_msgs::consent::BY_DEFAULT.into()),
            by_default: true,
            ..Kept::default()
        };
        let no = |by: &str| Kept {
            no: true,
            by: Some(by.into()),
            at_unix_s: Some(9),
            ..Kept::default()
        };
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        assert_eq!(
            back.step(true, &by_default, &store, &mut voice, 0),
            Step::Idle
        );
        assert!(voice.asked.is_empty(), "{:?}", voice.asked);
        // A spoken stop after it, and after an on line said before the
        // switch: the voice's answer is the one line.
        let voice_no = no(pai_msgs::consent::BY_VOICE);
        assert_eq!(
            back.step(false, &voice_no, &store, &mut voice, 1),
            Step::Idle
        );
        store.set_said(on(7)).unwrap();
        let mut back = SaidBack::default();
        assert_eq!(
            back.step(false, &voice_no, &store, &mut voice, 2),
            Step::Idle
        );
        assert!(voice.asked.is_empty(), "{:?}", voice.asked);
        // The app's off is heard nowhere else: said once.
        say(
            &mut back,
            false,
            &no(pai_msgs::consent::BY_APP),
            &store,
            &mut voice,
            3,
            Said::Off,
        );
        assert_eq!(voice.asked, [OFF_LINE]);
        // A person's own yes still hears the on line.
        say(&mut back, true, &yes(11), &store, &mut voice, 5, on(11));
        assert_eq!(voice.asked, [OFF_LINE, ON_LINE]);
    }

    #[test]
    fn said_once_when_turned_on_and_not_again() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 0),
            Step::Idle
        );
        assert!(voice.asked.is_empty(), "never on: neither line");
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 1),
            Step::Asked(on(7))
        );
        assert_eq!(voice.asked, [ON_LINE]);
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 2),
            Step::Waiting
        );
        voice.next = Some(Heard::Begun);
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 3),
            Step::Said(on(7), Ok(()))
        );
        assert_eq!(store.said(), Some(on(7)));
        for now in 4..100 {
            assert_eq!(
                back.step(true, &yes(7), &store, &mut voice, now),
                Step::Idle
            );
        }
        assert_eq!(voice.asked.len(), 1, "said once");
    }

    #[test]
    fn a_restart_while_on_says_nothing_again() {
        let store = Memory::default();
        *store.said.borrow_mut() = Some(on(7));
        let mut voice = Voice::default();
        let mut restarted = SaidBack::default();
        for now in 0..10 {
            assert_eq!(
                restarted.step(true, &yes(7), &store, &mut voice, now),
                Step::Idle
            );
        }
        assert!(voice.asked.is_empty());
    }

    #[test]
    fn not_begun_is_asked_again_later_only() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        back.step(true, &yes(7), &store, &mut voice, 0);
        voice.next = Some(Heard::NotBegun("expired".into()));
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 1),
            Step::NotSaid(on(7), "expired".into())
        );
        assert_eq!(back.step(true, &yes(7), &store, &mut voice, 2), Step::Idle);
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 1 + RETRY_US),
            Step::Asked(on(7))
        );
        assert_eq!(voice.asked.len(), 2);
        assert_eq!(store.said(), None);
    }

    #[test]
    fn a_said_back_not_kept_is_still_not_said_again_in_this_run() {
        let store = Memory {
            keeps_nothing: true,
            ..Memory::default()
        };
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        back.step(true, &yes(7), &store, &mut voice, 0);
        voice.next = Some(Heard::Begun);
        assert!(matches!(
            back.step(true, &yes(7), &store, &mut voice, 1),
            Step::Said(_, Err(_))
        ));
        for now in 2..50 {
            back.step(true, &yes(7), &store, &mut voice, now);
        }
        assert_eq!(voice.asked.len(), 1);
        // Nor the off line twice.
        say(
            &mut back,
            false,
            &Kept::default(),
            &store,
            &mut voice,
            50,
            Said::Off,
        );
        for now in 60..100 {
            back.step(false, &Kept::default(), &store, &mut voice, now);
        }
        assert_eq!(voice.asked, [ON_LINE, OFF_LINE]);
    }

    #[test]
    fn turned_off_it_says_so_once_and_not_again_on_restart() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        say(&mut back, true, &yes(7), &store, &mut voice, 0, on(7));
        // The yes taken back in the app.
        say(
            &mut back,
            false,
            &Kept::default(),
            &store,
            &mut voice,
            10,
            Said::Off,
        );
        assert_eq!(voice.asked, [ON_LINE, OFF_LINE]);
        assert_eq!(store.said(), Some(Said::Off));
        for now in 20..100 {
            assert_eq!(
                back.step(false, &Kept::default(), &store, &mut voice, now),
                Step::Idle
            );
        }
        // A restart while off.
        let mut restarted = SaidBack::default();
        for now in 0..10 {
            assert_eq!(
                restarted.step(false, &Kept::default(), &store, &mut voice, now),
                Step::Idle
            );
        }
        assert_eq!(voice.asked.len(), 2, "said once each way");
        // On again later: the on line again, then off again.
        say(&mut restarted, true, &yes(9), &store, &mut voice, 20, on(9));
        say(
            &mut restarted,
            false,
            &Kept::default(),
            &store,
            &mut voice,
            30,
            Said::Off,
        );
        assert_eq!(voice.asked, [ON_LINE, OFF_LINE, ON_LINE, OFF_LINE]);
    }

    #[test]
    fn a_forget_says_the_off_line() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        say(&mut back, true, &yes(7), &store, &mut voice, 0, on(7));
        // A forget: the opt-in is off, whether or not the voice has
        // removed the kept yes yet.
        say(&mut back, false, &yes(7), &store, &mut voice, 10, Said::Off);
        assert_eq!(voice.asked, [ON_LINE, OFF_LINE]);
        // A yes given again after it is said back again.
        assert_eq!(
            back.step(true, &yes(9), &store, &mut voice, 20),
            Step::Asked(on(9))
        );
    }

    #[test]
    fn no_off_line_when_the_on_line_was_never_said() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        back.step(true, &yes(7), &store, &mut voice, 0);
        voice.next = Some(Heard::NotBegun("no say service".into()));
        back.step(true, &yes(7), &store, &mut voice, 1);
        for now in [2, 3, 2 + RETRY_US] {
            assert_eq!(
                back.step(false, &Kept::default(), &store, &mut voice, now),
                Step::Idle
            );
        }
        assert_eq!(voice.asked, [ON_LINE]);
    }

    #[test]
    fn an_off_line_not_begun_is_asked_again_while_still_off() {
        let store = Memory::default();
        *store.said.borrow_mut() = Some(on(7));
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        let off = Kept::default();
        assert_eq!(
            back.step(false, &off, &store, &mut voice, 0),
            Step::Asked(Said::Off)
        );
        voice.next = Some(Heard::NotBegun("refused".into()));
        back.step(false, &off, &store, &mut voice, 1);
        assert_eq!(back.step(false, &off, &store, &mut voice, 2), Step::Idle);
        // On again before the retry: no off line owed, and the yes kept
        // since is the one said back, so nothing.
        assert_eq!(back.step(true, &yes(7), &store, &mut voice, 3), Step::Idle);
        assert_eq!(
            back.step(false, &off, &store, &mut voice, 1 + RETRY_US),
            Step::Asked(Said::Off)
        );
    }

    #[test]
    fn a_forget_before_the_on_line_begins_withdraws_it_and_says_no_off_line() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 0),
            Step::Asked(on(7))
        );
        // The voice busy: a forget comes while the on line is still queued.
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 1),
            Step::Withdrawn(on(7))
        );
        assert_eq!(voice.cancels, 1);
        // Cancelled once, then its answer awaited.
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 2),
            Step::Waiting
        );
        assert_eq!(voice.cancels, 1);
        voice.next = Some(Heard::NotBegun("dropped: stopped by its asker".into()));
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 3),
            Step::NotSaid(on(7), "dropped: stopped by its asker".into())
        );
        // The on line never began: no off line is owed, now or later.
        for now in [4, 5, 4 + RETRY_US] {
            assert_eq!(
                back.step(false, &Kept::default(), &store, &mut voice, now),
                Step::Idle
            );
        }
        assert_eq!(voice.asked, [ON_LINE]);
        assert_eq!(store.said(), None);
    }

    #[test]
    fn a_withdrawn_on_line_that_had_begun_is_said_and_the_off_line_follows() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        back.step(true, &yes(7), &store, &mut voice, 0);
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 1),
            Step::Withdrawn(on(7))
        );
        // It began before the cancel reached it: said, if cut.
        voice.next = Some(Heard::Begun);
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 2),
            Step::Said(on(7), Ok(()))
        );
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 3),
            Step::Asked(Said::Off)
        );
        assert_eq!(voice.asked, [ON_LINE, OFF_LINE]);
    }

    #[test]
    fn another_yes_while_the_on_line_is_queued_asks_for_the_new_one_at_once() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        back.step(true, &yes(7), &store, &mut voice, 0);
        assert_eq!(
            back.step(true, &yes(8), &store, &mut voice, 1),
            Step::Withdrawn(on(7))
        );
        voice.next = Some(Heard::NotBegun("dropped: stopped by its asker".into()));
        back.step(true, &yes(8), &store, &mut voice, 2);
        // A withdrawn line waits no retry.
        assert_eq!(
            back.step(true, &yes(8), &store, &mut voice, 3),
            Step::Asked(on(8))
        );
        assert_eq!(voice.cancels, 1);
    }

    #[test]
    fn another_yes_is_said_back() {
        let store = Memory::default();
        *store.said.borrow_mut() = Some(on(7));
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        assert_eq!(
            back.step(true, &yes(8), &store, &mut voice, 0),
            Step::Asked(on(8))
        );
    }

    #[test]
    fn the_ask_and_its_answers() {
        assert_eq!(line(Said::Off), OFF_LINE);
        assert_eq!(line(on(1)), ON_LINE);
        assert!(OFF_LINE.len() <= 900);
        let ask: serde_json::Value = serde_json::from_str(ask_line(ON_LINE).trim()).unwrap();
        assert_eq!(ask["skill"], SKILL);
        assert_eq!(ask["text"], ON_LINE);
        assert_eq!(ask["priority"], PRIORITY);
        assert_eq!(ask["expires_in_ms"], EXPIRES_IN_MS);
        assert!(ask.get("note").is_none(), "word for word, not a note");
        assert!(ask_line(ON_LINE).ends_with('\n'));
        assert!(ON_LINE.len() <= 900);
    }
}
