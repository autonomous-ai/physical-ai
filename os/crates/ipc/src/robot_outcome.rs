//! An actor's own `robot/outcome` (Brain v3, piece 1: "every actor reports
//! how its act went", `docs/brain-v3-contract.md` "An ask, a claim, an
//! outcome"): each act an actor takes ends with exactly one outcome, said
//! by the actor itself.
//!
//! One teller per process, started once beside the actor's other
//! publishers ([`start`]). Until it is started, and in a process that never
//! starts it, [`begin`] and [`Act::end`] do nothing, so code shared with
//! tests and tools stays as it was. As with the receipts
//! (`actions_done`), the reply path only tries a bounded queue; one worker
//! does the bus I/O, and a full queue drops the outcome and counts it.
//!
//! Only closed names and short codes go out: the act's name as the actor's
//! fixed vocabulary has it, and a reason code, never a caller's words.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{Actor, RobotOutcome, Went, is_code, is_id, is_name};
use std::{
    io,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, SyncSender},
    },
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
}

static TELLER: OnceLock<Teller> = OnceLock::new();

/// Starts this process's teller: `robot/outcome` declared on `bus` as
/// `source`, said for `who`. Once per process; a second start is refused.
pub fn start(bus: &Bus, who: Actor, source: &str) -> io::Result<()> {
    let mut publisher =
        bus.publisher_declared(RobotOutcome::TOPIC, &RobotOutcome::declaration(), source)?;
    let (send, receive) = mpsc::sync_channel::<RobotOutcome>(QUEUE_CAPACITY);
    let teller = Teller {
        who,
        stem: format!("{}.{}", name_of(who), std::process::id()),
        send,
        next: AtomicU64::new(0),
        dropped: AtomicU64::new(0),
    };
    TELLER.set(teller).map_err(|_| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "robot/outcome is told already",
        )
    })?;
    crate::spawn_without_signals("robot-outcome", move || {
        while let Ok(outcome) = receive.recv() {
            if let Err(error) = publisher.publish_json(outcome.at_us, &outcome) {
                eprintln!("robot/outcome: not said: {error}");
            }
        }
    })?;
    Ok(())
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

fn name_of(who: Actor) -> &'static str {
    match who {
        Actor::Voice => "voice",
        Actor::Body => "body",
        Actor::Light => "light",
        Actor::Actions => "actions",
        Actor::Skills => "skills",
        Actor::Tasks => "tasks",
    }
}

/// One act under way. Ended once with [`Act::end`]; an act dropped without
/// an end says nothing (it was not an act after all: a read).
#[must_use]
pub struct Act {
    ask: String,
    cause: Option<String>,
    what: String,
    began_us: u64,
}

/// An act begins: `what` by its fixed name, `ask` the ask's id when the
/// ask carried one (else a new one of this actor's), `cause` as the ask
/// carried it. A name, id or cause that is not one by the contract's rules
/// is not used: a bad name makes the act unknown (`unknown`), a bad id a new
/// one, a bad cause none.
pub fn begin(what: &str, ask: Option<&str>, cause: Option<&str>) -> Act {
    begin_at(what, ask, cause, monotonic_us())
}

/// [`begin`], for an act that began at `began_us` on the monotonic clock:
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
    }
}

impl Act {
    /// The ask's id this act ends with.
    pub fn ask(&self) -> &str {
        &self.ask
    }

    /// Ends the act: `went`, with `why` (a short code; given for a failure)
    /// and `by` (who cut or outranked it; never for one that was done).
    pub fn end(self, went: Went, why: Option<&str>, by: Option<&str>) {
        let Some(teller) = TELLER.get() else {
            return;
        };
        let at_us = monotonic_us().max(1);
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
            why,
            by: by
                .filter(|by| went != Went::Did && is_code(by))
                .map(str::to_owned),
            at_us,
            took_ms: at_us.saturating_sub(self.began_us) / 1_000,
        };
        if outcome.check().is_err() {
            return;
        }
        if teller.send.try_send(outcome).is_err() {
            teller.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
