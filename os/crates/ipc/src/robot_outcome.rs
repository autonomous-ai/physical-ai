//! An actor's own `robot/outcome` (Brain v3, piece 1: "every actor reports
//! how its act went", `docs/brain-v3-contract.md` "An ask, a claim, an
//! outcome"): each act an actor takes ends with exactly one outcome, said
//! by the actor itself.
//!
//! One teller per process, started once beside the actor's other
//! publishers ([`start`], or [`start_on_bus_clock`] for a process on a
//! scene's clock). Until it is started, and in a process that never
//! starts it, [`begin`] and [`Act::end`] do nothing, so code shared with
//! tests and tools stays as it was. As with the receipts
//! (`actions_done`), the reply path only tries a bounded queue; one worker
//! does the bus I/O, and a full queue drops the outcome and counts it.
//!
//! Only closed names and short codes go out: the act's name as the actor's
//! fixed vocabulary has it, and a reason code, never a caller's words.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{Actor, Change, Effect, RobotOutcome, Went, is_code, is_id, is_name};
use std::{
    io,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, SyncSender},
    },
    time::Instant,
};

/// At most this many outcomes wait for the worker.
pub const QUEUE_CAPACITY: usize = 64;

struct Teller {
    who: Actor,
    /// The id's stem: the actor's name and this process's id.
    stem: String,
    send: SyncSender<RobotOutcome>,
    next: AtomicU64,
    dropped: AtomicU64,
    /// Outcomes the contract's check refused: never sent.
    refused: AtomicU64,
    /// The asks this process has.
    holds: crate::act_ends::Holds,
    /// The monotonic clock an act's times are read on, in µs.
    clock: Box<dyn Fn() -> u64 + Send + Sync>,
}

static TELLER: OnceLock<Teller> = OnceLock::new();

/// Starts this process's teller: `robot/outcome` declared on `bus` as
/// `source`, said for `who`. Once per process; a second start is refused.
pub fn start(bus: &Bus, who: Actor, source: &str) -> io::Result<()> {
    begin_telling(bus, who, source, false)
}

/// [`start`], on `bus`'s own clocks (`docs/brain-v3-contract.md`, "On a
/// scene's clock"): an act's times are read on the bus's monotonic clock,
/// and every outcome's header names the bus's boot, so a reader on that
/// clock judges them by it. For a process whose bus follows a scene's
/// clock; on a lamp, [`start`].
pub fn start_on_bus_clock(bus: &Bus, who: Actor, source: &str) -> io::Result<()> {
    begin_telling(bus, who, source, true)
}

fn begin_telling(bus: &Bus, who: Actor, source: &str, on_bus_clock: bool) -> io::Result<()> {
    if TELLER.get().is_some() {
        return Err(already());
    }
    let mut ends = crate::act_ends::ActEnds::on(bus, source)?;
    let clock: Box<dyn Fn() -> u64 + Send + Sync> = if on_bus_clock {
        if !ends.stamp_monotonic_clock() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "robot/outcome on the bus's clock needs the bus's boot",
            ));
        }
        let bus = bus.clone();
        Box::new(move || bus.now().monotonic_us)
    } else {
        Box::new(monotonic_us)
    };
    let holds = ends.holds();
    let (send, receive) = mpsc::sync_channel::<RobotOutcome>(QUEUE_CAPACITY);
    // The worker first: a teller is installed only with a worker behind its
    // queue (Core Loop's P3 on #11829). If it is installed by another start
    // meanwhile, this one's sender goes and its worker ends.
    crate::spawn_without_signals("robot-outcome", move || {
        let mut first = true;
        while let Ok(outcome) = receive.recv() {
            match ends.tell(outcome.at_us, &outcome) {
                Ok(_) if first => {
                    first = false;
                    eprintln!("{}", first_said_line(&outcome));
                }
                Ok(_) => {}
                Err(error) => eprintln!("robot/outcome: not said: {error}"),
            }
        }
    })?;
    let stem = stem(who, std::process::id(), wall_ms());
    // Said once as it starts, so the journal tells a teller with nothing to
    // tell yet from one that never started: `robot/outcome` is an event, so
    // `pai-bus info` lists its publisher only for 3 s after one is said
    // (the PM's 12:00 data flow on build 10, item 4).
    let started = start_line(who, source, &stem, on_bus_clock);
    let teller = Teller {
        who,
        stem,
        send,
        next: AtomicU64::new(0),
        dropped: AtomicU64::new(0),
        refused: AtomicU64::new(0),
        holds,
        clock,
    };
    TELLER.set(teller).map_err(|_| already())?;
    eprintln!("{started}");
    Ok(())
}

/// The journal's line as a teller starts: the actor, the source its
/// outcomes are declared as, the stem of the ids it makes, and the clock.
pub fn start_line(who: Actor, source: &str, stem: &str, on_bus_clock: bool) -> String {
    format!(
        "robot/outcome: {} tells its own outcomes as {source}, ids {stem}.N, on {} clock",
        name_of(who),
        if on_bus_clock {
            "the bus's"
        } else {
            "the host's"
        }
    )
}

/// The journal's line for the first outcome a teller has said: by then
/// `robot/outcome` is proven on this process's bus, once.
pub fn first_said_line(outcome: &RobotOutcome) -> String {
    let went = serde_json::to_value(outcome.outcome)
        .ok()
        .and_then(|went| went.as_str().map(str::to_owned))
        .unwrap_or_default();
    format!(
        "robot/outcome: the first said: {} {} {went}, {} ms",
        name_of(outcome.who),
        outcome.what,
        outcome.took_ms
    )
}

fn already() -> io::Error {
    io::Error::new(
        io::ErrorKind::AlreadyExists,
        "robot/outcome is told already",
    )
}

fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(0))
}

/// An id's stem: the actor, this process's id and when it started (the wall
/// clock in ms, base 36), so a restarted actor that gets the same pid never
/// gives an id twice (Core Loop's P1 on #11829; the contract wants ids
/// unique across restarts). With the count after it, an id stays within the
/// contract's 64 characters: at most 8 + 1 + 10 + 1 + 13 + 1 + 13.
pub fn stem(who: Actor, pid: u32, started_ms: u64) -> String {
    format!("{}.{pid}.{}", name_of(who), base36(started_ms))
}

fn base36(mut n: u64) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    loop {
        out.push(DIGITS[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// Now on the teller's clock in µs: the host's monotonic clock until it
/// is started, or when started with [`start`].
pub fn now_us() -> u64 {
    TELLER
        .get()
        .map_or_else(monotonic_us, |teller| (teller.clock)())
}

/// Whether this process tells its outcomes.
pub fn started() -> bool {
    TELLER.get().is_some()
}

/// Outcomes dropped because the queue was full.
pub fn dropped() -> u64 {
    TELLER
        .get()
        .map_or(0, |teller| teller.dropped.load(Ordering::Relaxed))
}

/// Outcomes the contract's check refused, never sent.
pub fn refused() -> u64 {
    TELLER
        .get()
        .map_or(0, |teller| teller.refused.load(Ordering::Relaxed))
}

/// Counts one outcome lost, and says so in the journal the first time
/// (sim-2's P3 on #11829: each act ends with exactly one outcome, so a lost
/// one is never silent).
fn lost(count: &AtomicU64, why: &str) {
    if count.fetch_add(1, Ordering::Relaxed) == 0 {
        eprintln!("robot/outcome: an outcome was not said ({why}); counted from here");
    }
}

fn name_of(who: Actor) -> &'static str {
    match who {
        Actor::Voice => "voice",
        Actor::Body => "body",
        Actor::Light => "light",
        Actor::Actions => "actions",
        Actor::Skills => "skills",
        Actor::Tasks => "tasks",
        Actor::Schedule => "schedule",
        Actor::Apps => "apps",
    }
}

/// `ask` is this process's from here on, until its [`Act::end`]. Called before anything of it is done or
/// answered. False when its asker's `deadline` has passed: then it is ended, not done. An act nobody
/// asked for by an id is on no list.
pub fn holds(what: &str, ask: Option<&str>, cause: Option<&str>, deadline: Instant) -> bool {
    let (Some(teller), Some(ask)) = (TELLER.get(), ask.filter(|ask| is_id(ask))) else {
        return true;
    };
    let held = pai_msgs::ActHeldAsk {
        id: ask.to_owned(),
        cause: cause.filter(|cause| is_id(cause)).map(str::to_owned),
        who: teller.who,
        what: Some(what)
            .filter(|what| is_name(what))
            .unwrap_or("unknown")
            .to_owned(),
        at_us: (teller.clock)().max(1),
    };
    teller.holds.takes(held, deadline)
}

/// One act under way. Ended once with [`Act::end`]; an act dropped without
/// an end says nothing (it was not an act after all: a read).
#[must_use]
pub struct Act {
    ask: String,
    cause: Option<String>,
    what: String,
    began_us: u64,
    effect: Option<Effect>,
    changes: Vec<Change>,
}

/// An act begins: `what` by its fixed name, `ask` the ask's id when the
/// ask carried one (else a new one of this actor's), `cause` as the ask
/// carried it. A name, id or cause that is not one by the contract's rules
/// is not used: a bad name makes the act unknown (`unknown`), a bad id a new
/// one, a bad cause none.
pub fn begin(what: &str, ask: Option<&str>, cause: Option<&str>) -> Act {
    begin_at(what, ask, cause, now_us())
}

/// [`begin`], for an act that began at `began_us` on the teller's clock
/// ([`now_us`]):
/// for an actor that knows the act's name only once it has read the ask.
pub fn begin_at(what: &str, ask: Option<&str>, cause: Option<&str>, began_us: u64) -> Act {
    let ask = ask
        .filter(|ask| is_id(ask))
        .map(str::to_owned)
        .unwrap_or_else(|| {
            TELLER.get().map_or_else(String::new, |teller| {
                let n = teller.next.fetch_add(1, Ordering::Relaxed) + 1;
                format!("{}.{n}", teller.stem)
            })
        });
    Act {
        ask,
        cause: cause.filter(|cause| is_id(cause)).map(str::to_owned),
        what: if is_name(what) {
            what.to_owned()
        } else {
            "unknown".to_owned()
        },
        began_us,
        effect: None,
        changes: Vec::new(),
    }
}

impl Act {
    /// The ask's id this act ends with.
    pub fn ask(&self) -> &str {
        &self.ask
    }

    /// What it changed, for the end of one that was done (contract 0.420).
    pub fn with_effect(self, effect: Option<Effect>) -> Self {
        Self { effect, ..self }
    }

    /// What it was about, before and after, for its end: only what everybody may know.
    pub fn with_changes(self, changes: Vec<Change>) -> Self {
        Self { changes, ..self }
    }

    /// Ends the act: `went`, with `why` (a short code; given for a failure)
    /// and `by` (who cut or outranked it; never for one that was done).
    pub fn end(self, went: Went, why: Option<&str>, by: Option<&str>) {
        let Some(teller) = TELLER.get() else {
            return;
        };
        let at_us = (teller.clock)().max(1);
        let why = why
            .filter(|why| is_code(why))
            .map(str::to_owned)
            .or_else(|| (went == Went::Failed).then(|| "uncertain".to_owned()));
        let outcome = RobotOutcome {
            ask: self.ask,
            cause: self.cause,
            who: teller.who,
            what: self.what,
            outcome: went,
            effect: self.effect.filter(|_| went == Went::Did),
            changes: self.changes,
            why,
            by: by
                .filter(|by| went != Went::Did && is_code(by))
                .map(str::to_owned),
            by_ask: None,
            from: None,
            at_us,
            took_ms: at_us.saturating_sub(self.began_us) / 1_000,
            undone: Vec::new(),
            heard: None,
        };
        if outcome.check().is_err() {
            lost(&teller.refused, "the contract's check refused it");
            return;
        }
        if teller.send.try_send(outcome).is_err() {
            lost(&teller.dropped, "its queue was full");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_teller_says_it_started_and_its_first_outcome_once_in_the_journal() {
        assert_eq!(
            start_line(Actor::Tasks, "tasks", "tasks.42.m1x", false),
            "robot/outcome: tasks tells its own outcomes as tasks, ids tasks.42.m1x.N, on the host's clock"
        );
        assert_eq!(
            start_line(Actor::Skills, "skills", "skills.7.a", true),
            "robot/outcome: skills tells its own outcomes as skills, ids skills.7.a.N, on the bus's clock"
        );
        let outcome = RobotOutcome {
            ask: "actions.9.b.1".into(),
            cause: None,
            who: Actor::Actions,
            what: "set_timer".into(),
            outcome: Went::Did,
            effect: None,
            changes: Vec::new(),
            why: None,
            by: None,
            by_ask: None,
            from: None,
            at_us: 5,
            took_ms: 46,
            undone: Vec::new(),
            heard: None,
        };
        assert_eq!(
            first_said_line(&outcome),
            "robot/outcome: the first said: actions set_timer did, 46 ms"
        );
    }

    #[test]
    fn an_act_before_the_teller_starts_says_nothing_and_keeps_its_ids() {
        // No teller in this test process: nothing to say, nothing breaks.
        let act = begin("volume_up", Some("ask-1"), Some("line.7"));
        assert_eq!(act.ask(), "ask-1");
        act.end(Went::Did, None, None);
        let unnamed = begin("Not A Name", Some("has spaces"), Some("x y"));
        assert_eq!(unnamed.what, "unknown");
        assert_eq!(unnamed.cause, None);
        assert!(!started());
    }

    /// Core Loop's P1 on #11829: two starts with one pid give two stems, and
    /// the longest id there can be is still an id.
    #[test]
    fn a_restart_with_the_same_pid_gives_other_ids_within_64_characters() {
        let first = stem(Actor::Actions, 42, 1_797_760_000_000);
        let again = stem(Actor::Actions, 42, 1_797_760_000_001);
        assert_ne!(first, again);
        let longest = format!("{}.{}", stem(Actor::Actions, u32::MAX, u64::MAX), u64::MAX);
        assert!(is_id(&longest), "{longest} ({} characters)", longest.len());
    }
}
