//! Brain v3's ask on `voice/say` (`docs/brain-v3-contract.md`, "An ask, a
//! claim, an outcome"): a goal may carry a `cause` and a `claim`
//! (`pai_msgs::Claim`) beside its line. Its id is the goal's bus call id.
//! Such an ask is checked at the door, and once taken it ends with exactly
//! one `robot/outcome` whose `ask` is that id. A goal with neither is
//! today's: it is taken, queued and told exactly as before, on the
//! action's result alone.
//!
//! Only closed codes cross the bus: never the words, never a reason's
//! sentence. The outcome is handed to its own thread through a bounded
//! queue, so neither the action's thread nor the speaking path ever waits
//! on the bus.
use crate::say::{
    ASKER_GONE, CARE_CUT, CARE_HELD, Outcome, SOMEONE_TALKING, STAYED_QUIET, STOPPED_BY_ASKER,
    STREAM_REPLACED, TURNED_AWAY,
};
use pai_bus::Bus;
use pai_msgs::{ActProgress, Actor, Claim, Priority, RobotOutcome, Went};
use serde_json::Value;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
};

/// The mind may claim up to `conversation`, or `person` with a cause, as
/// `pai-body` takes its claims (`crates/body/src/claims.rs`, `admitted`).
pub(super) const MIND: &str = "pai-mind.service";
/// Asks for the lamp's minds, and claims as the mind does.
pub(super) const ACT: &str = "pai-act.service";
/// A skill may claim up to `skill`, as `pai-body` takes its claims.
const SKILLS: &str = "pai-skills.service";
/// The touch controls speak for a person: any priority.
const CONTROLS: &str = "pai-controls.service";
/// A say's act, by name, on `robot/outcome`.
pub(super) const WHAT: &str = "say";
/// The outcomes waiting for the bus, at most: past this, one is counted
/// lost and never waited for.
pub(super) const QUEUE: usize = 64;

/// A Brain v3 ask taken with its line: its id, cause and claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Ask {
    pub id: String,
    pub cause: Option<String>,
    pub claim: Option<Claim>,
}

/// The goal's body without its `cause` and `claim`, for the line's own
/// check, and the two taken out (a null is none). A body that is not an
/// object goes on whole, to be refused as today.
pub(super) fn split(body: &Value) -> Result<(Value, Option<String>, Option<Claim>), &'static str> {
    let Value::Object(fields) = body else {
        return Ok((body.clone(), None, None));
    };
    let mut rest = fields.clone();
    let cause = match rest.remove("cause") {
        None | Some(Value::Null) => None,
        Some(Value::String(cause)) => Some(cause),
        Some(_) => return Err("invalid_cause"),
    };
    let claim = match rest.remove("claim") {
        None | Some(Value::Null) => None,
        Some(claim) => Some(serde_json::from_value(claim).map_err(|_| "invalid_claim")?),
    };
    Ok((Value::Object(rest), cause, claim))
}

/// Refuses `goal`. The part that says no to an ask tells its end, whatever the reason: its asker may
/// have stopped waiting for the answer (contract 0.336).
pub(super) fn refuse(
    server: &mut pai_bus::action::Server,
    goal: pai_bus::action::Goal,
    why: &str,
    teller: &Teller,
) {
    refuse_as(server, goal, why, End::refused(why), teller);
}

/// [`refuse`], with who or what stood in its way.
pub(super) fn refuse_as(
    server: &mut pai_bus::action::Server,
    goal: pai_bus::action::Goal,
    why: &str,
    end: End,
    teller: &Teller,
) {
    let ask = Ask::named(&goal);
    let _ = server.refuse(goal, why);
    if let Some(ask) = ask {
        let now_us = pai_ipc::monotonic_us();
        teller.tell(ask.ended(end, now_us, now_us));
    }
}

/// Takes `goal`, or tells that the server had no room for it.
pub(super) fn accept(
    server: &mut pai_bus::action::Server,
    goal: pai_bus::action::Goal,
    teller: &Teller,
) -> Option<String> {
    let ask = Ask::named(&goal);
    if let Some(ask) = &ask
        && !teller.takes(ask, goal.deadline)
    {
        refuse(server, goal, super::TOO_LATE, teller);
        return None;
    }
    let taken = server.accept(goal).ok();
    if let Some(ask) = ask.filter(|_| taken.is_none()) {
        let now_us = pai_ipc::monotonic_us();
        teller.tell(ask.ended(End::refused("busy"), now_us, now_us));
    }
    taken
}

/// Whether `unit`, by the name the kernel gives it, may claim `priority`,
/// with a cause or not, as `pai-body` takes a claim
/// (`crates/body/src/claims.rs`, `admitted`): the mind up to
/// `conversation`, or `person` with a cause (the line said to the lamp); a
/// skill up to `skill`; the touch controls, which speak for a person, any.
/// Any other unit carries no claim, as the body takes none from a unit it
/// does not name. Only the parts that speak for a person say `person`
/// (contract, "Who may say `person`"): the contract's third, "the app's
/// bridge", is not named by a unit yet, so none is taken for it.
pub(super) fn permitted(unit: &str, priority: Priority, caused: bool) -> Result<(), &'static str> {
    let most = match unit {
        MIND | ACT if priority == Priority::Person && !caused => return Err("person_needs_cause"),
        MIND | ACT if priority == Priority::Person => Priority::Person,
        MIND | ACT => Priority::Conversation,
        SKILLS => Priority::Skill,
        CONTROLS => Priority::Person,
        _ => Priority::Idle,
    };
    let named = [MIND, ACT, SKILLS, CONTROLS].contains(&unit);
    if named && priority <= most {
        Ok(())
    } else if priority == Priority::Person {
        Err("person_not_allowed")
    } else {
        Err("claim_not_allowed")
    }
}

impl Ask {
    /// The ask a goal called `call_id` by `unit` carries, checked at
    /// `now_us`: none for today's, with neither a cause nor a claim; or why
    /// it is refused. A claim names a code for its source, is within its
    /// unit's priority ([`permitted`]), is on this boot's clock, and holds
    /// from now for at most [`Claim::MOST_US`], as `pai-body` takes one.
    pub(super) fn admit(
        call_id: &str,
        cause: Option<String>,
        claim: Option<Claim>,
        unit: &str,
        now_us: u64,
    ) -> Result<Option<Self>, &'static str> {
        if cause.is_none() && claim.is_none() {
            return Ok(None);
        }
        if !pai_msgs::is_id(call_id) {
            return Err("invalid_ask_id");
        }
        if cause
            .as_deref()
            .is_some_and(|cause| !pai_msgs::is_id(cause))
        {
            return Err("invalid_cause");
        }
        if let Some(claim) = &claim {
            if claim.check().is_err() || !pai_msgs::is_code(&claim.source) {
                return Err("invalid_claim");
            }
            permitted(unit, claim.priority, cause.is_some())?;
            if pai_bus::kernel_boot_id() != Some(claim.clock_id.as_str()) {
                return Err("claim_other_clock");
            }
            if claim.until_us <= now_us {
                return Err("claim_expired");
            }
            if claim.until_us - now_us > Claim::MOST_US {
                return Err("claim_too_long");
            }
        }
        Ok(Some(Self {
            id: call_id.to_owned(),
            cause,
            claim,
        }))
    }

    /// The ask of a goal that is refused, by the name its asker knows it by, however little of the
    /// rest can be read. None without a cause or a claim, or with no id to name it by.
    fn named(goal: &pai_bus::action::Goal) -> Option<Self> {
        let given = |field| goal.body.get(field).filter(|value| !value.is_null());
        let cause = given("cause");
        (pai_msgs::is_id(&goal.call_id) && (cause.is_some() || given("claim").is_some())).then(
            || Self {
                id: goal.call_id.clone(),
                cause: (cause.and_then(Value::as_str))
                    .filter(|cause| pai_msgs::is_id(cause))
                    .map(str::to_owned),
                claim: None,
            },
        )
    }

    /// Its claim, while it holds at `now_us`.
    fn holds(&self, now_us: u64) -> Option<&Claim> {
        let boot = pai_bus::kernel_boot_id()?;
        self.claim
            .as_ref()
            .filter(|claim| claim.holds_at(boot, now_us))
    }

    /// The highest claim among `held` that still holds at `now_us` and is
    /// above this ask's: the holder an ask that cannot be taken names.
    /// None for an ask with no claim, or with none above it.
    pub(super) fn outranked_by<'a>(
        &self,
        held: impl Iterator<Item = &'a Ask>,
        now_us: u64,
    ) -> Option<&'a Claim> {
        let mine = self.claim.as_ref()?.priority;
        held.filter_map(|ask| ask.holds(now_us))
            .filter(|claim| claim.priority > mine)
            .max_by_key(|claim| claim.priority)
    }

    /// Its asker's source, as its claim names it.
    pub(super) fn source(&self) -> Option<&str> {
        self.claim.as_ref().map(|claim| claim.source.as_str())
    }

    /// Its one outcome: how it went `end`, asked at `asked_us`, ended at
    /// `at_us`.
    pub(super) fn ended(&self, end: End, asked_us: u64, at_us: u64) -> RobotOutcome {
        let End { outcome, why, by } = end;
        RobotOutcome {
            ask: self.id.clone(),
            cause: self.cause.clone(),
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
            heard: None,
        }
    }
}

/// How a say ended, in the outcome's closed words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct End {
    pub outcome: Went,
    pub why: Option<String>,
    pub by: Option<String>,
}

impl End {
    fn new(outcome: Went, why: impl Into<String>, by: Option<String>) -> Self {
        Self {
            outcome,
            why: Some(why.into()),
            by,
        }
    }

    /// What became of a taken say, `None` when the voice went without
    /// telling, once its turn had `begun` or not; `asker` is its claim's
    /// source, for its own cancel. Said whole is `did`. Begun and stopped
    /// is `cut` (by `person` for a cut-in, by the asker for its own
    /// cancel), never begun is `dropped`, and begun with no end told is
    /// `failed`.
    pub(super) fn of(outcome: Option<&Outcome>, begun: bool, asker: Option<&str>) -> Self {
        let stopped = if begun { Went::Cut } else { Went::Dropped };
        match outcome {
            Some(Outcome::Spoken) => Self {
                outcome: Went::Did,
                why: None,
                by: None,
            },
            Some(Outcome::Dropped(why)) if why == STOPPED_BY_ASKER => {
                Self::new(stopped, "cancelled", asker.map(str::to_owned))
            }
            Some(Outcome::Dropped(why)) if begun => Self::new(
                Went::Cut,
                reason(why, "interrupted"),
                (why == "user_interrupted").then(|| "person".to_owned()),
            ),
            Some(Outcome::Dropped(why)) => Self::new(Went::Dropped, reason(why, "dropped"), None),
            Some(Outcome::Expired) => Self::new(Went::Dropped, "expired", None),
            Some(Outcome::Refused(why)) => Self::new(Went::Dropped, reason(why, "refused"), None),
            Some(Outcome::Unsaid(why)) => Self::new(Went::Dropped, reason(why, "unsaid"), None),
            _ if begun => Self::new(Went::Failed, "unavailable", None),
            _ => Self::new(Went::Dropped, "unavailable", None),
        }
    }

    /// A say still open as the voice's say action stops.
    pub(super) fn stopped(begun: bool) -> Self {
        let outcome = if begun { Went::Failed } else { Went::Dropped };
        Self::new(outcome, "stopped", None)
    }

    /// Not taken, for the reason its asker is given.
    pub(super) fn refused(why: &str) -> Self {
        Self::new(Went::Dropped, reason(why, "refused"), None)
    }

    /// A claimed ask below a claim held now: not taken, by its holder.
    pub(super) fn outranked(holder: &Claim) -> Self {
        Self::new(Went::Dropped, "outranked", Some(holder.source.clone()))
    }

    /// An ask `gate/hold` holds: not taken, by the gate.
    pub(super) fn held() -> Self {
        Self::new(
            Went::Dropped,
            super::gate::HELD,
            Some(super::gate::BY.to_owned()),
        )
    }
}

/// A reason the voice gives in words, as a closed code: the sentences of
/// the say's own refusals and cuts by name, a reason that is a code already
/// (`user_interrupted`, `privacy_muted`) as it is, and any other as
/// `fallback`. A sentence never reaches the bus.
fn reason(why: &str, fallback: &str) -> String {
    let code = match why {
        STOPPED_BY_ASKER => "cancelled",
        ASKER_GONE => "asker_gone",
        CARE_HELD | CARE_CUT => "held",
        SOMEONE_TALKING => "someone_talking",
        TURNED_AWAY => "turned_away",
        STAYED_QUIET => "stayed_quiet",
        STREAM_REPLACED => "replaced",
        "the lamp is paused" => "paused",
        "the lamp is muted" => "muted",
        "the lamp is speaking" => "speaking",
        "the lamp is listening" => "listening",
        "the lamp owes an answer" => "answer_owed",
        "a reminder is said first" => "reminder_first",
        "the lamp spoke a moment ago" => "spoke_just_now",
        "the voice has gone" => "voice_gone",
        "not allowed" => "not_allowed",
        "invalid say line" => "invalid_line",
        why if pai_msgs::is_code(why) => why,
        _ => fallback,
    };
    code.to_owned()
}

/// What is told of a say: its first sound, or its end.
pub(super) enum Told {
    Started(ActProgress),
    End(RobotOutcome),
}

/// The voice's teller of `robot/outcome`: one thread does the bus I/O,
/// fed by a queue of at most [`QUEUE`]. [`Teller::tell`] only tries the
/// queue, so it never waits; one that does not fit is counted lost.
pub(super) struct Teller {
    queue: Option<mpsc::SyncSender<Told>>,
    lost: Arc<AtomicU64>,
    worker: Option<thread::JoinHandle<()>>,
    /// The asks the voice has.
    holds: Option<pai_ipc::act_ends::Holds>,
}

impl Teller {
    /// Declared on `bus` as the voice's source. One that cannot be declared
    /// is said once, and the say action goes on without telling.
    pub(super) fn start(bus: &Bus) -> Self {
        match pai_ipc::act_ends::ActEnds::on(bus, crate::bus_out::SOURCE) {
            Ok(mut ends) => {
                let holds = ends.holds();
                let mut teller = Self::with(move |told: &Told| {
                    let written = match told {
                        Told::Started(act) => ends.goes_on(act),
                        Told::End(outcome) => ends.tell(outcome.at_us, outcome),
                    };
                    if written.is_err() {
                        eprintln!("pai-voice: how a say goes was not published");
                    }
                });
                teller.holds = Some(holds);
                teller
            }
            Err(error) => {
                eprintln!("pai-voice: robot/outcome unavailable, says are not told: {error}");
                Self::none()
            }
        }
    }

    /// A teller that hands each outcome to `sink` on its own thread.
    pub(super) fn with(mut sink: impl FnMut(&Told) + Send + 'static) -> Self {
        let (queue, outcomes) = mpsc::sync_channel::<Told>(QUEUE);
        let worker = thread::Builder::new()
            .name("voice-say-outcome".into())
            .spawn(move || {
                for told in outcomes {
                    sink(&told);
                }
            });
        match worker {
            Ok(worker) => Self {
                queue: Some(queue),
                lost: Arc::default(),
                worker: Some(worker),
                holds: None,
            },
            Err(error) => {
                eprintln!("pai-voice: robot/outcome unavailable, says are not told: {error}");
                Self::none()
            }
        }
    }

    fn none() -> Self {
        Self {
            queue: None,
            lost: Arc::default(),
            worker: None,
            holds: None,
        }
    }

    /// The first sound of `ask`, asked at `asked_us`, was heard at `at_us`.
    pub(super) fn started(&self, ask: &Ask, asked_us: u64, at_us: u64) {
        let took_ms = at_us.saturating_sub(asked_us) / 1_000;
        let ids = (ask.id.as_str(), ask.cause.as_deref());
        let act = ActProgress::started(ids, pai_msgs::ActSort::Speech, WHAT.into(), at_us, took_ms);
        self.hand(Told::Started(act));
    }

    /// Hand `outcome` to the bus thread, never waiting: one that does not
    /// pass its check, or does not fit, is said and counted, and lost.
    pub(super) fn tell(&self, outcome: RobotOutcome) {
        let checked = outcome.check();
        debug_assert!(checked.is_ok(), "{outcome:?}");
        if checked.is_err() {
            eprintln!("pai-voice: a say's outcome did not pass its check; not told");
            return;
        }
        self.hand(Told::End(outcome));
    }

    /// `ask` is the voice's from here on, until its end is told. Whether its asker still waits for
    /// the yes, until `deadline`.
    fn takes(&self, ask: &Ask, deadline: std::time::Instant) -> bool {
        let Some(holds) = &self.holds else {
            return true;
        };
        let held = pai_msgs::ActHeldAsk {
            id: ask.id.clone(),
            cause: ask.cause.clone(),
            who: Actor::Voice,
            what: WHAT.into(),
            at_us: pai_ipc::monotonic_us().max(1),
        };
        holds.takes(held, deadline).unwrap_or_else(|error| {
            eprintln!("pai-voice: an ask is not on the list: {error}");
            true
        })
    }

    fn hand(&self, told: Told) {
        let Some(queue) = &self.queue else {
            return;
        };
        if queue.try_send(told).is_err() {
            let lost = self.lost.fetch_add(1, Ordering::Relaxed) + 1;
            if lost.is_power_of_two() {
                eprintln!("pai-voice: robot/outcome's queue is full; {lost} outcomes not told");
            }
        }
    }

    /// How many outcomes did not fit the queue.
    #[cfg(test)]
    pub(super) fn lost(&self) -> u64 {
        self.lost.load(Ordering::Relaxed)
    }
}

impl Drop for Teller {
    /// What waits in the queue is told before the teller goes.
    fn drop(&mut self) {
        self.queue.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
