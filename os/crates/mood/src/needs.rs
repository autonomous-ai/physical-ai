//! The lamp's needs (Brain v3, piece 8; the hypothalamus in
//! `docs/brain-v3.md`): company, rest and curiosity build over hours and are
//! met. A talk meets company, sleep meets rest, and something new meets
//! curiosity.
//!
//! When company is high and the person at the desk is settled, the lamp
//! raises its own impulse (`kind: own`, `docs/brain-v3-contract.md`), one
//! small step at a time: a lean, then a look, and a line only once the
//! person looks back (facing the lamp and near). A lean nobody answers is the
//! end of it, and the need rests for hours after a line. The choice
//! (`pai-policy`) lets each step through at its moment, and its outcome says
//! when the next one may follow.
//!
//! Deterministic: time and what the world view says are supplied by the
//! caller. No I/O, no words, no names: numbers, states and ids only.
use crate::engine::{MINUTE_US, SECOND_US};
use pai_msgs::{ActFor, GateHold, Output};
pub use pai_msgs::{Fact, Impulse, ImpulseKind, Impulses, Needs};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const HOUR_US: u64 = 60 * MINUTE_US;
/// Company builds from met to full over four waking hours without a talk.
pub const COMPANY_FULL_US: u64 = 4 * HOUR_US;
/// Rest builds from met to full over sixteen waking hours.
pub const REST_FULL_US: u64 = 16 * HOUR_US;
/// Asleep, rest falls by half each hour: a night's sleep meets it.
pub const REST_HALF_LIFE_US: u64 = HOUR_US;
/// Curiosity builds from met to full over two hours with nothing new.
pub const CURIOSITY_FULL_US: u64 = 2 * HOUR_US;
/// Company at or above this, the lamp may want it: about three hours after
/// the last talk.
pub const COMPANY_HIGH: f64 = 0.75;
/// A touch meets some company and some curiosity.
const TOUCH_COMPANY: f64 = 0.3;
const TOUCH_CURIOSITY: f64 = 0.3;
/// Someone arriving is something new.
const ARRIVAL_CURIOSITY: f64 = 0.5;
/// A talk with the lamp is new too.
const TALK_CURIOSITY: f64 = 0.6;
/// A touch counts once: one newer than this many ms is taken as new.
const TOUCH_FRESH_MS: u64 = 2_000;

/// The person has been settled (or pausing) at the desk this long before
/// the lamp leans: never at the moment they sit down, which is the hello's.
pub const SETTLED_FOR_US: u64 = 30 * SECOND_US;
/// How long each step's impulse is held for the choice.
pub const LEAN_FOR_US: u64 = 60 * SECOND_US;
pub const LOOK_FOR_US: u64 = 30 * SECOND_US;
pub const LINE_FOR_US: u64 = 20 * SECOND_US;
/// After the look, how long the lamp waits to be looked back at.
pub const LOOK_BACK_US: u64 = 8 * SECOND_US;
/// The need rests this long after a line...
pub const REST_AFTER_LINE_US: u64 = 3 * HOUR_US;
/// ...after a lean and a look nobody answered...
pub const REST_AFTER_UNANSWERED_US: u64 = 2 * HOUR_US;
/// ...and after a step that never went (the moment passed, they left,
/// they began to talk, or a hold came).
pub const REST_AFTER_PASSED_US: u64 = 20 * MINUTE_US;

/// The skill names the three steps carry (`skills/run` and `mind/moment`).
pub const LEAN: &str = "company-lean";
pub const LOOK: &str = "company-look";
pub const LINE: &str = "company-line";

/// The topic the lamp's own impulses go on: the type of `skills/impulses`
/// (`pai_msgs::Impulses`), on a topic of pai-mood's own, so two writers
/// never replace each other's kept set.
pub const IMPULSES_TOPIC: &str = "mood/impulses";

/// Where the person is, as the needs weigh it: pai-mood's own reading of the
/// facts in `world/state` ([`open`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Open {
    Away,
    Busy,
    Settled,
    Arrived,
    Paused,
    ToMe,
}

/// What the needs read from one `world/state`. Read from JSON so that the
/// world view before the contract's fields and after them both read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub open: Option<Open>,
    /// Someone faces the lamp and is near: the look is met.
    pub looked_back: bool,
    /// The newest touch, this many ms ago.
    pub touch_ms_ago: Option<u64>,
    pub quiet_hours: bool,
    /// The mute, or a slide not read open: nothing of the lamp's own at all.
    pub held: bool,
    /// What `gate/hold` holds, as the world view passes it on (`hold[]`'s
    /// scopes). Asked per step through [`pai_msgs::GateHold::holds`], never
    /// weighed here: a lean and a look are the lamp's own moves, a line its
    /// own speech (#11791's whole read, point 1).
    pub hold_scopes: Vec<String>,
    /// The ids of acts the kept view says were done: each `ask` and `cause`.
    pub done: Vec<String>,
}

/// Someone who came this recently has arrived; then they are settled.
const ARRIVED_US: u64 = 10_000_000;

/// The needs' own reading of the world's facts. None while it is not known
/// whether anyone is there.
fn open(world: &Value) -> Option<Open> {
    let here = &world["here"];
    let in_view = world["people_in_view"].as_u64();
    let talking = world["someone_talking"] == true;
    if world["turn"]["state"] == "pausing" {
        return Some(Open::Paused);
    }
    if world["talking_to"] == "lamp" || world["conversation_open"] == true {
        return Some(Open::ToMe);
    }
    if in_view.unwrap_or(0) == 0 && here["someone"] != true && !talking {
        return (here["someone"] == false || in_view.is_some()).then_some(Open::Away);
    }
    if talking || world["talking_to"] == "each_other" {
        return Some(Open::Busy);
    }
    let came = here["someone"] == true
        && here["since_us"]
            .as_u64()
            .zip(world["at_ms"].as_u64())
            .is_some_and(|(since, at)| (at * 1_000).saturating_sub(since) <= ARRIVED_US);
    Some(if came { Open::Arrived } else { Open::Settled })
}

impl Seen {
    pub fn from_world(world: &Value) -> Seen {
        let open = open(world);
        let looked_back = match world["people"].as_array() {
            Some(people) => people
                .iter()
                .any(|person| person["facing"] == true && person["near"] == true),
            // No people yet: a face turned to the lamp in view.
            None => world["facing_lamp"].as_u64().is_some_and(|n| n > 0),
        };
        // A slide closed, or not known (not read lately, or read with a
        // fault), holds: only a slide read open lets the lamp start its own
        // act (contract 0.2, the gate starts shut). A view without the field
        // holds too.
        let held = world["muted"] == true || world["privacy"] != "open";
        let hold_scopes = world["hold"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|hold| hold["scope"].as_str())
            .map(str::to_owned)
            .collect();
        let done = world["self"]["last"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|last| last["outcome"] == "did")
            .flat_map(|last| [last["ask"].as_str(), last["cause"].as_str()])
            .flatten()
            .map(str::to_owned)
            .collect();
        Seen {
            open,
            looked_back,
            touch_ms_ago: world["touch"]["ms_ago"].as_u64(),
            quiet_hours: world["quiet_hours"] == true,
            held,
            hold_scopes,
            done,
        }
    }

    fn settled(&self) -> bool {
        matches!(self.open, Some(Open::Settled | Open::Paused))
    }
}

/// Where the lamp's want for company is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Idle,
    /// The lean is raised; waiting for its outcome.
    Lean {
        id: String,
        since_us: u64,
        done: bool,
    },
    /// The look is raised; waiting for its outcome.
    Look {
        id: String,
        since_us: u64,
        done: bool,
    },
    /// The look was done; waiting to be looked back at.
    LookBack {
        since_us: u64,
    },
    /// The line is raised; waiting for it to be said.
    Line {
        id: String,
        since_us: u64,
        done: bool,
    },
}

/// How a want for company ended, for tests and the diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ended {
    Said,
    Unanswered,
    Passed,
}

/// The needs and the want for company. Fixed storage: three numbers, one
/// step and a few times. Nothing of anyone is kept.
#[derive(Clone, Debug)]
pub struct NeedsState {
    session: String,
    now_us: u64,
    company: f64,
    rest: f64,
    curiosity: f64,
    asleep: bool,
    seen: Seen,
    last_open: Option<Open>,
    settled_since: Option<u64>,
    last_touch_at: Option<u64>,
    step: Step,
    rest_until_us: u64,
    serial: u64,
    ended: Option<Ended>,
}

impl NeedsState {
    /// `session` makes the impulse ids unique across restarts: the
    /// publisher's boot id, or any short tag.
    pub fn new(session: &str, now_us: u64) -> Self {
        let session = session
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(16)
            .collect::<String>()
            .to_ascii_lowercase();
        Self {
            session,
            now_us,
            company: 0.0,
            rest: 0.0,
            curiosity: 0.0,
            asleep: false,
            seen: Seen::default(),
            last_open: None,
            settled_since: None,
            last_touch_at: None,
            step: Step::Idle,
            rest_until_us: 0,
            serial: 0,
            ended: None,
        }
    }

    /// Start from given levels (tests and replays).
    pub fn with_levels(mut self, company: f64, rest: f64, curiosity: f64) -> Self {
        self.company = company.clamp(0.0, 1.0);
        self.rest = rest.clamp(0.0, 1.0);
        self.curiosity = curiosity.clamp(0.0, 1.0);
        self
    }

    pub fn needs(&self) -> Needs {
        Needs {
            company: round(self.company),
            rest: round(self.rest),
            curiosity: round(self.curiosity),
        }
    }

    pub fn step(&self) -> &Step {
        &self.step
    }

    /// How the last want for company ended, if one did.
    pub fn ended(&self) -> Option<Ended> {
        self.ended
    }

    pub fn rest_until_us(&self) -> u64 {
        self.rest_until_us
    }

    /// Time goes on: needs build while awake, and rest falls asleep. A clock
    /// that goes back is held where it was.
    pub fn advance(&mut self, now_us: u64, asleep: bool) {
        let elapsed = now_us.saturating_sub(self.now_us);
        self.now_us = self.now_us.max(now_us);
        if self.asleep {
            self.rest *= (-(elapsed as f64 / REST_HALF_LIFE_US as f64).min(64.0)).exp2();
        } else {
            let e = elapsed as f64;
            self.company = (self.company + e / COMPANY_FULL_US as f64).min(1.0);
            self.rest = (self.rest + e / REST_FULL_US as f64).min(1.0);
            self.curiosity = (self.curiosity + e / CURIOSITY_FULL_US as f64).min(1.0);
        }
        self.asleep = asleep;
        if asleep {
            self.end_quietly();
        }
    }

    /// One `world/state`, at the time it was read.
    pub fn world(&mut self, seen: Seen) {
        let now = self.now_us;
        let open = seen.open;
        // A talk with the lamp meets company, all of it, for as long as it lasts.
        if open == Some(Open::ToMe) {
            self.company = 0.0;
            if self.last_open != Some(Open::ToMe) {
                self.curiosity = (self.curiosity - TALK_CURIOSITY).max(0.0);
            }
        }
        if open == Some(Open::Arrived) && self.last_open != Some(Open::Arrived) {
            self.curiosity = (self.curiosity - ARRIVAL_CURIOSITY).max(0.0);
        }
        if let Some(ago) = seen.touch_ms_ago.filter(|ago| *ago <= TOUCH_FRESH_MS) {
            let at = now.saturating_sub(ago * 1_000);
            if self
                .last_touch_at
                .is_none_or(|last| at > last.saturating_add(TOUCH_FRESH_MS * 1_000))
            {
                self.last_touch_at = Some(at);
                self.company = (self.company - TOUCH_COMPANY).max(0.0);
                self.curiosity = (self.curiosity - TOUCH_CURIOSITY).max(0.0);
            }
        }
        if seen.settled() {
            self.settled_since.get_or_insert(now);
        } else {
            self.settled_since = None;
        }
        for id in &seen.done {
            self.did(id);
        }
        self.last_open = open;
        self.seen = seen;
    }

    /// An act ended with `did` (a `robot/outcome`): the step it names is done.
    pub fn did(&mut self, id: &str) {
        match &mut self.step {
            Step::Lean { id: own, done, .. }
            | Step::Look { id: own, done, .. }
            | Step::Line { id: own, done, .. }
                if own == id =>
            {
                *done = true;
            }
            _ => {}
        }
    }

    /// Move the want for company on. Call after `advance` and the inputs.
    pub fn decide(&mut self) {
        let now = self.now_us;
        // The gate holds a step only by its output, as `GateHold::holds`
        // says: the lean and the look are moves, the line is speech. The step
        // weighed is the one out or the one to come.
        let output = match self.step {
            Step::LookBack { .. } | Step::Line { .. } => Output::Speak,
            _ => Output::Move,
        };
        let gate = GateHold {
            scopes: self.seen.hold_scopes.clone(),
            why: None,
        };
        let calm = !self.asleep
            && !self.seen.held
            && !gate.holds(ActFor::Own, output)
            && !self.seen.quiet_hours;
        let settled = calm && self.seen.settled();
        let line_met = matches!(self.step, Step::Line { done: true, .. })
            || (matches!(self.step, Step::Line { .. }) && self.seen.open == Some(Open::ToMe));
        self.step = match std::mem::replace(&mut self.step, Step::Idle) {
            Step::Idle => {
                if settled
                    && self.company >= COMPANY_HIGH
                    && now >= self.rest_until_us
                    && self
                        .settled_since
                        .is_some_and(|since| now.saturating_sub(since) >= SETTLED_FOR_US)
                {
                    self.ended = None;
                    Step::Lean {
                        id: self.next_id("lean"),
                        since_us: now,
                        done: false,
                    }
                } else {
                    Step::Idle
                }
            }
            // The line was said, or the person began to talk once looked
            // back at: either way the want was met.
            Step::Line { .. } if line_met => {
                self.finish(Ended::Said, REST_AFTER_LINE_US);
                Step::Idle
            }
            // While a step is out, a talk or a person leaving ends it
            // quietly: the moment passed.
            _ if !settled => {
                self.finish(Ended::Passed, REST_AFTER_PASSED_US);
                Step::Idle
            }
            Step::Lean { done: true, .. } => Step::Look {
                id: self.next_id("look"),
                since_us: now,
                done: false,
            },
            Step::Look { done: true, .. } => Step::LookBack { since_us: now },
            Step::LookBack { .. } if self.seen.looked_back => Step::Line {
                id: self.next_id("line"),
                since_us: now,
                done: false,
            },
            Step::LookBack { since_us } if now >= since_us + LOOK_BACK_US => {
                self.finish(Ended::Unanswered, REST_AFTER_UNANSWERED_US);
                Step::Idle
            }
            Step::Lean { since_us, .. } if now >= since_us + LEAN_FOR_US => {
                self.finish(Ended::Passed, REST_AFTER_PASSED_US);
                Step::Idle
            }
            Step::Look { since_us, .. } if now >= since_us + LOOK_FOR_US => {
                self.finish(Ended::Passed, REST_AFTER_PASSED_US);
                Step::Idle
            }
            // Looked back at, and the line never came: as unanswered.
            Step::Line { since_us, .. } if now >= since_us + LINE_FOR_US => {
                self.finish(Ended::Unanswered, REST_AFTER_UNANSWERED_US);
                Step::Idle
            }
            step => step,
        };
    }

    /// The impulses true now: the step that is out, if any.
    pub fn impulses(&self) -> Impulses {
        let (id, skill, words, since_us, lasts) = match &self.step {
            Step::Lean {
                id,
                since_us,
                done: false,
            } => (id, LEAN, false, *since_us, LEAN_FOR_US),
            Step::Look {
                id,
                since_us,
                done: false,
            } => (id, LOOK, false, *since_us, LOOK_FOR_US),
            Step::Line {
                id,
                since_us,
                done: false,
            } => (id, LINE, true, *since_us, LINE_FOR_US),
            _ => return Impulses { impulses: vec![] },
        };
        let facts = BTreeMap::from([(
            "company".to_owned(),
            Fact::Number(f64::from(round(self.company))),
        )]);
        Impulses {
            impulses: vec![Impulse {
                id: id.clone(),
                skill: skill.into(),
                kind: ImpulseKind::Own,
                words,
                plain: false,
                person: None,
                since_us,
                until_us: since_us + lasts,
                facts,
            }],
        }
    }

    fn finish(&mut self, ended: Ended, rest_us: u64) {
        self.ended = Some(ended);
        self.rest_until_us = self.now_us.saturating_add(rest_us);
    }

    fn end_quietly(&mut self) {
        if self.step != Step::Idle {
            self.finish(Ended::Passed, REST_AFTER_PASSED_US);
            self.step = Step::Idle;
        }
    }

    fn next_id(&mut self, what: &str) -> String {
        self.serial += 1;
        format!("company-{}-{}-{what}", self.session, self.serial)
    }
}

fn round(value: f64) -> f32 {
    ((value.clamp(0.0, 1.0) * 100.0).round() / 100.0) as f32
}
