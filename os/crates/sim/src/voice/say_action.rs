//! The stand-in voice's `voice/say` on the bus, as the real voice serves it
//! (`crates/voice/src/say/action.rs`), for the virtual lamp's own parts: the
//! mind's words at a moment above all, which have no other way to be said.
//! A goal is a line (`text`), taken and said in its turn, one line at a time
//! with the say socket's. A goal with a `cause` or a `claim` is a Brain v3
//! ask (`docs/brain-v3-contract.md`, "An ask, a claim, an outcome"): checked
//! at the door, and once taken ended with exactly one `robot/outcome` under
//! its call id, on the bus's clock (the scene's, on a scene). A claimed ask
//! below a claim a say holds now is refused, `outranked`, and told `dropped`
//! by the holder. Only closed codes cross the bus: the words go on
//! `voice/line` alone, as the real voice's do.
//!
//! Who asks is not told apart as on a lamp: every part of a virtual lamp
//! runs as its developer, so the door lets in that user, and a claim is held
//! to what the voice takes from the mind (`person` only with a cause).

use super::{State, locked, tell, utter};
use crate::phonon_say::Phonon;
use pai_bus::{
    Bus, Publisher,
    action::{Goal, Outcome, Server},
    service::Writer,
};
use pai_msgs::{Actor, Claim, Priority, RobotOutcome, Went};
use serde_json::{Value, json};
use std::{
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

/// The action's name and type, as the real voice serves it.
pub const NAME: &str = "voice/say";
pub const TYPE: &str = "pai_msgs/Say";
/// A say's act, by name, on `robot/outcome`, as the real voice names it.
const WHAT: &str = "say";
/// Why a say a person stopped ended, as the real voice says it.
const INTERRUPTED: &str = "user_interrupted";
/// How long the door waits for a goal before it looks at its cancels and
/// ends again.
const POLL: Duration = Duration::from_millis(20);

/// A Brain v3 ask taken with its line: its id, cause and claim.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ask {
    pub id: String,
    pub cause: Option<String>,
    pub claim: Option<Claim>,
}

/// The clock a claim made on this host is on: the kernel's boot, or `host`
/// where the bus knows none (macOS), as `pai-mind` names it.
fn host_clock() -> &'static str {
    pai_bus::kernel_boot_id().unwrap_or("host")
}

/// The ask goal `call_id`'s `body` carries, checked at `now_us` on the
/// host's clock: none for today's, with neither a cause nor a claim; or why
/// it is refused, as a closed code (the real voice's `Ask::admit`).
pub(super) fn admit(call_id: &str, body: &Value, now_us: u64) -> Result<Option<Ask>, &'static str> {
    let cause = match body.get("cause") {
        None | Some(Value::Null) => None,
        Some(Value::String(cause)) if pai_msgs::is_id(cause) => Some(cause.clone()),
        Some(_) => return Err("invalid_cause"),
    };
    let claim = match body.get("claim") {
        None | Some(Value::Null) => None,
        Some(claim) => {
            Some(serde_json::from_value::<Claim>(claim.clone()).map_err(|_| "invalid_claim")?)
        }
    };
    if cause.is_none() && claim.is_none() {
        return Ok(None);
    }
    if !pai_msgs::is_id(call_id) {
        return Err("invalid_ask_id");
    }
    if let Some(claim) = &claim {
        if claim.check().is_err() || !pai_msgs::is_code(&claim.source) {
            return Err("invalid_claim");
        }
        if claim.priority == Priority::Person && cause.is_none() {
            return Err("person_needs_cause");
        }
        if claim.clock_id != host_clock() {
            return Err("claim_other_clock");
        }
        if claim.until_us <= now_us {
            return Err("claim_expired");
        }
        if claim.until_us - now_us > Claim::MOST_US {
            return Err("claim_too_long");
        }
    }
    Ok(Some(Ask {
        id: call_id.to_owned(),
        cause,
        claim,
    }))
}

/// The highest claim among `held` that holds at `now_us` and is above
/// `ask`'s: the holder an ask that cannot be taken names.
fn outranked_by<'a>(
    ask: &Ask,
    held: impl Iterator<Item = &'a Ask>,
    now_us: u64,
) -> Option<&'a Claim> {
    let mine = ask.claim.as_ref()?.priority;
    held.filter_map(|other| other.claim.as_ref())
        .filter(|claim| claim.holds_at(host_clock(), now_us) && claim.priority > mine)
        .max_by_key(|claim| claim.priority)
}

/// How a taken say ended: begun or not, and why it stopped, if it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ended {
    pub begun: bool,
    pub stopped: Option<&'static str>,
}

/// Its one outcome's kind, reason and by: said whole is `did`; stopped by
/// its asker is `cut` once begun and `dropped` before; begun too late is
/// `dropped`, `expired`.
pub(super) fn went(ended: Ended, ask: &Ask) -> (Went, Option<String>, Option<String>) {
    let asker = ask.claim.as_ref().map(|claim| claim.source.clone());
    match (ended.begun, ended.stopped) {
        (true, None) => (Went::Did, None, None),
        (true, Some(INTERRUPTED)) => (
            Went::Cut,
            Some(INTERRUPTED.to_owned()),
            Some("person".to_owned()),
        ),
        (true, Some(why)) => (Went::Cut, Some(why.to_owned()), asker),
        (false, Some("cancelled")) => (Went::Dropped, Some("cancelled".to_owned()), asker),
        (false, why) => (
            Went::Dropped,
            Some(why.unwrap_or("dropped").to_owned()),
            None,
        ),
    }
}

/// What a line is said with: the voice's `voice/line` and `voice/state`, its
/// bus, and Phonon when the container speaks through it.
#[derive(Clone)]
struct Voices {
    lines: Arc<Mutex<Publisher>>,
    state: Arc<Mutex<State>>,
    bus: Bus,
    phonon: Option<Arc<Phonon>>,
}

/// One say taken and not yet ended.
struct Taken {
    goal: String,
    ask: Option<Ask>,
    asked_us: u64,
    cancel: Arc<AtomicBool>,
}

/// Says `body`'s line once its turn comes, unless `cancelled` first or its
/// time to start (`start_before_us` on the host's clock, its claim's
/// `until_us`, `expires_in_ms` from `taken`) is past by then.
fn speak(
    body: &Value,
    ask: Option<&Ask>,
    taken: Instant,
    cancelled: &Arc<AtomicBool>,
    voices: &Voices,
) -> Ended {
    let not_begun = |why| Ended {
        begun: false,
        stopped: Some(why),
    };
    let turn = Arc::clone(&locked(&voices.state).turn);
    let _turn = loop {
        match turn.try_lock() {
            Ok(guard) => break guard,
            Err(std::sync::TryLockError::Poisoned(poisoned)) => break poisoned.into_inner(),
            Err(_) if cancelled.load(Ordering::SeqCst) => return not_begun("cancelled"),
            Err(_) => thread::sleep(POLL),
        }
    };
    if cancelled.load(Ordering::SeqCst) {
        return not_begun("cancelled");
    }
    let start_by = [
        body["start_before_us"].as_u64(),
        ask.and_then(|ask| ask.claim.as_ref())
            .map(|claim| claim.until_us),
    ];
    let late = start_by
        .into_iter()
        .flatten()
        .any(|by| pai_ipc::monotonic_us() >= by)
        || body["expires_in_ms"]
            .as_u64()
            .is_some_and(|ms| taken.elapsed() >= Duration::from_millis(ms));
    if late {
        return not_begun("expired");
    }
    let at_us = voices.bus.now().monotonic_us;
    tell(&voices.lines, body, ask.map(|ask| ask.id.as_str()), at_us);
    locked(&voices.state).begin(cancelled);
    utter(body, cancelled, voices.phonon.as_deref());
    let by_a_person = locked(&voices.state).end();
    Ended {
        begun: true,
        stopped: if by_a_person {
            Some(INTERRUPTED)
        } else {
            cancelled.load(Ordering::SeqCst).then_some("cancelled")
        },
    }
}

/// The door's own: its outcomes' publisher, on the bus's clock.
struct Door {
    server: Server,
    outcomes: Publisher,
    bus: Bus,
}

impl Door {
    fn tell(
        &mut self,
        ask: &Ask,
        (outcome, why, by): (Went, Option<String>, Option<String>),
        asked_us: u64,
    ) {
        let at_us = self.bus.now().monotonic_us;
        let value = RobotOutcome {
            ask: ask.id.clone(),
            cause: ask.cause.clone(),
            who: Actor::Voice,
            what: WHAT.into(),
            outcome,
            why,
            by: by.filter(|_| outcome != Went::Did),
            by_ask: None,
            from: None,
            at_us,
            took_ms: at_us.saturating_sub(asked_us) / 1_000,
            undone: Vec::new(),
        };
        debug_assert!(value.check().is_ok(), "{value:?}");
        if self.outcomes.publish_json(at_us, &value).is_err() {
            eprintln!("pai-sim: the stand-in voice's robot/outcome was not said");
        }
    }
}

/// Serves `voice/say` on `asks`, forever: each line said in its turn with the
/// say socket's, told on `voice/line` and `voice/state` as theirs are, and
/// ended on `robot/outcome`, on `bus`. The goals are taken on `asks`, the
/// host's clock, as the mind sends them and every actor judges an ask
/// (contract 0.12); only what is said follows a scene's clock on `bus`. Served
/// on the scene's clock, an ask stamped on the host's was judged by the two
/// wall clocks, which a scene sets apart (`--at`, or played fast), and dropped
/// as stale unseen: the mind's moment then read `quiet: late`.
pub(super) fn serve(
    asks: &Bus,
    bus: &Bus,
    lines: Arc<Mutex<Publisher>>,
    state: Arc<Mutex<State>>,
    phonon: Option<Arc<Phonon>>,
) -> io::Result<()> {
    let callers = [Writer::same_user()];
    let server = Server::bind_private(asks, NAME, TYPE, "voice", &callers)?;
    let mut outcomes =
        bus.publisher_declared(RobotOutcome::TOPIC, &RobotOutcome::declaration(), "voice")?;
    if bus.this_boot() == Some(crate::scene::BOOT_ID) {
        outcomes.stamp_monotonic_clock();
    }
    let mut door = Door {
        server,
        outcomes,
        bus: bus.clone(),
    };
    let voices = Voices {
        lines,
        state,
        bus: bus.clone(),
        phonon,
    };
    let (done, ended) = mpsc::channel::<(String, Ended)>();
    let mut active: Vec<Taken> = Vec::new();
    loop {
        if let Ok(Some(cancel)) = door.server.recv_cancel(Duration::ZERO)
            && let Some(taken) = active.iter().find(|taken| taken.goal == cancel.goal_id)
        {
            taken.cancel.store(true, Ordering::SeqCst);
        }
        while let Ok((goal, how)) = ended.try_recv() {
            let Some(at) = active.iter().position(|taken| taken.goal == goal) else {
                continue;
            };
            let taken = active.remove(at);
            let (result, body) = match how {
                Ended { stopped: None, .. } => (Outcome::Succeeded, json!({"outcome": "spoken"})),
                Ended {
                    stopped: Some("cancelled"),
                    ..
                } => (
                    Outcome::Cancelled,
                    json!({"outcome": "dropped", "why": "cancelled"}),
                ),
                Ended {
                    stopped: Some(why), ..
                } => (Outcome::Failed, json!({"outcome": "dropped", "why": why})),
            };
            let _ = door.server.finish(&goal, result, &body);
            if let Some(ask) = &taken.ask {
                door.tell(ask, went(how, ask), taken.asked_us);
            }
        }
        match door.server.recv_goal(POLL) {
            Ok(Some(goal)) => {
                if let Some(taken) = take(&mut door, goal, &active, &done, &voices) {
                    active.push(taken);
                }
            }
            Ok(None) => {}
            Err(_) => thread::sleep(POLL),
        }
    }
}

/// Takes `goal`, or refuses it with a closed code; a taken one is said on
/// its own thread, which tells `done` how it ended.
fn take(
    door: &mut Door,
    goal: Goal,
    active: &[Taken],
    done: &mpsc::Sender<(String, Ended)>,
    voices: &Voices,
) -> Option<Taken> {
    let body = goal.body.clone();
    let asked_us = door.bus.now().monotonic_us;
    if body["text"]
        .as_str()
        .is_none_or(|text| text.trim().is_empty())
    {
        let _ = door.server.refuse(goal, "no_text");
        return None;
    }
    let ask = match admit(&goal.call_id, &body, pai_ipc::monotonic_us()) {
        Ok(ask) => ask,
        Err(why) => {
            let _ = door.server.refuse(goal, why);
            return None;
        }
    };
    if let Some(ask) = &ask
        && let Some(holder) = outranked_by(
            ask,
            active.iter().filter_map(|taken| taken.ask.as_ref()),
            pai_ipc::monotonic_us(),
        )
    {
        let by = holder.source.clone();
        let _ = door.server.refuse(goal, "outranked");
        door.tell(
            ask,
            (Went::Dropped, Some("outranked".to_owned()), Some(by)),
            asked_us,
        );
        return None;
    }
    let id = door.server.accept(goal).ok()?;
    let cancel = Arc::new(AtomicBool::new(false));
    let (spoken, done, voices) = (Arc::clone(&cancel), done.clone(), voices.clone());
    let (goal, its_ask, taken) = (id.clone(), ask.clone(), Instant::now());
    thread::spawn(move || {
        let how = speak(&body, its_ask.as_ref(), taken, &spoken, &voices);
        let _ = done.send((goal, how));
    });
    Some(Taken {
        goal: id,
        ask,
        asked_us,
        cancel,
    })
}

#[cfg(test)]
mod tests;
