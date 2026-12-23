//! The turns: each device's one turn at a time, by [`pai_msgs::rank`]. Pure:
//! the bus is [`crate::Act`]'s.
//!
//! - **One turn per device:** the head (`body/move`), the voice (the
//!   talker), the skills, and the tasks, notes and timers. A request whose
//!   rank goes before the turn holding its device is given at once: its
//!   claim is higher, so the part cuts the one before, as it does today. One
//!   that doesn't is `busy`, except a step's later move, which follows its
//!   move before it.
//! - **The same id again renews** its turn and its claim: a reflex keeping
//!   its light or its look while its reason holds.
//! - **The light** takes every request: the ring keeps the newest of each
//!   asker, by claim.
//! - **Safety and privacy hold, nothing else:** an unheard or stale gate
//!   holds the lamp's own acts, a `gate/hold` holds its scope, the voice's
//!   mute and the slide hold its own speech, and while a paired computer
//!   holds the head (`body/lease`) the lamp's own minds wait for it. A talk
//!   answering a line waits for `pai-call`'s verdict on that line, and goes
//!   only if it's for the lamp. No pace, no cap, no kept rule: the brain
//!   decides when (the product owner, 23 Dec 2026).
//! - **The stream's words become the parts' names:** the five body words at
//!   the head of `what`, the light's words. That's the stream's own
//!   vocabulary, not the meaning of the rest.

use pai_msgs::{ActFor, ActFrom, ActRequest, ActionKind, GateHold, Output, Priority, Went, rank};
use serde_json::{Map, Value};
use std::collections::{HashMap, VecDeque};

/// How long a turn holds its device with no outcome: its claim's length.
/// An outcome is an event and may be lost.
pub const HOLDS_US: u64 = 10_000_000;
/// How long a talk answering a line waits for `pai-call`'s verdict on it:
/// the stream's own judgement of a line reaches `pai-call` with the same
/// step, so the verdict comes just after the request, and never later than
/// this (`pai-call`'s own window).
pub const VERDICT_WITHIN_US: u64 = 8_000_000;
/// The level a light takes when the request names only its colour.
pub const LEVEL: u8 = 3;
/// A turn to someone holds the head this long: the gaze's own turn to them
/// (`pai-body`'s gaze filter turns the head and settles in about this). It is
/// a turn's length, not a rate: a move passed over meanwhile is asked again
/// in the stream's next step if it still wants it.
pub const ATTENDS_US: u64 = 2_000_000;
/// What is asked at attention's claim when a turn to someone cuts a lower
/// move under way: `body/move` has no cancel, and the body's stronger claim
/// ends the move playing ("a stronger claim wins", `docs/body.md`), so the
/// head turns to the face at once.
pub const ATTENDS_MOVE: &str = "look_at_face";

/// Who attention holds in focus (`attention/focus`), as last said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Focused {
    /// The face held, or none.
    pub track: Option<String>,
    /// Why it is: `called`, `speaking`, `facing` or `arrived`.
    pub why: Option<String>,
    /// Since when that face is the focus.
    pub since_us: u64,
}

/// Whether `now` is a turn to someone after `last`: a new focus on a person
/// who called, arrived or spoke, or a call from the one already in focus.
/// Someone simply sitting there (`facing`) is no turn, and neither is the
/// same focus said again: a nod while a person talks still goes.
pub fn turns_to_someone(last: Option<&Focused>, now: &Focused) -> bool {
    if now.track.is_none() {
        return false;
    }
    let new_focus =
        last.is_none_or(|last| last.since_us != now.since_us || last.track != now.track);
    match now.why.as_deref() {
        Some("arrived" | "speaking") => new_focus,
        Some("called") => {
            new_focus || last.is_some_and(|last| last.why.as_deref() != Some("called"))
        }
        _ => false,
    }
}
/// The stream's body words, as its opening offers them, the longest first.
pub const BODY_WORDS: [&str; 5] = ["turn away", "glance", "lean", "look", "nod"];
/// Request ids remembered, so one said again after its turn is taken once.
const SEEN_MOST: usize = 256;

/// The devices, each with one turn at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Device {
    Head,
    Voice,
    Skills,
    Tasks,
    Memory,
    Timers,
}

/// The device a kind takes: none for the light, which takes every request,
/// nor for an intention, which stays in the stream. A kind added later (a
/// timer) takes the timers'.
pub fn device_of(kind: ActionKind) -> Option<Device> {
    match kind {
        ActionKind::Body => Some(Device::Head),
        ActionKind::Talk => Some(Device::Voice),
        ActionKind::Skill => Some(Device::Skills),
        ActionKind::Task => Some(Device::Tasks),
        ActionKind::Note => Some(Device::Memory),
        ActionKind::Light | ActionKind::Intention => None,
        #[allow(unreachable_patterns)]
        _ => Some(Device::Timers),
    }
}

/// The claim a rank is sent under: the parts cap what `pai-act` may claim at
/// `conversation` (`pai-body`'s door).
pub fn priority_of(from: ActFrom) -> Priority {
    match rank(from) {
        ..=4 => Priority::Conversation,
        5 => Priority::Skill,
        _ => Priority::Idle,
    }
}

/// What the gate, the world and the body say now: `None` is unheard or
/// stale.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gate {
    /// `gate/senses`' `open`.
    pub senses_open: Option<bool>,
    /// `gate/hold`'s scopes.
    pub hold: Option<GateHold>,
    /// `world/state`'s holds, by scope (the mute and the slide as `speak`).
    pub world_holds: Vec<String>,
    /// `body/lease` says a paired computer holds the head.
    pub head_leased: bool,
}

/// An ask for one part, with the request's id and cause.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// `level`: how lively, 1 to 5, when the stream says (`body/move`'s own,
    /// for the body's curious moves); none, as the move is drawn.
    Move {
        id: String,
        cause: Option<String>,
        name: String,
        level: Option<u8>,
        priority: Priority,
    },
    /// `back`: the light given back to what the ring shows by itself (its
    /// claim asked again, already lapsed, with no id). `pattern` and
    /// `fade_ms` as `light/request` takes them; `lasts_us` the claim's
    /// length.
    Light {
        id: String,
        cause: Option<String>,
        light: Map<String, Value>,
        pattern: Option<Value>,
        fade_ms: Option<u64>,
        lasts_us: u64,
        back: bool,
        priority: Priority,
    },
    Talk {
        id: String,
        cause: Option<String>,
        what: String,
        answers: Option<String>,
    },
    Skill {
        id: String,
        cause: Option<String>,
        skill: String,
        args: Value,
        priority: Priority,
    },
    /// Not carried yet: a task, a note, a timer. Let go by the bus side
    /// until its part's ask is agreed.
    Other { id: String, kind: ActionKind },
}

impl Ask {
    pub fn id(&self) -> &str {
        match self {
            Self::Move { id, .. }
            | Self::Light { id, .. }
            | Self::Talk { id, .. }
            | Self::Skill { id, .. }
            | Self::Other { id, .. } => id,
        }
    }
}

/// What became of one request.
#[derive(Clone, Debug, PartialEq)]
pub enum Taken {
    /// Given its device: asked of its part.
    Given(Ask),
    /// The same id again, its turn renewed; `Some` when the part is asked
    /// again too (a light, whose claim the ring renews by its id).
    Renewed(Option<Ask>),
    /// A step's later move: it waits for the move before it.
    Follows,
    /// A talk answering a line: it waits for `pai-call`'s verdict.
    Waits,
    /// Passed over, with a short code: `busy`, `leased`, `held`, `shut`,
    /// `world_holds`, `not_for_lamp`, `unknown_move`, `empty`, `seen`,
    /// `not_ours`.
    Passed(&'static str),
}

/// A turn holding a device.
#[derive(Clone, Debug)]
struct Turn {
    id: String,
    cause: Option<String>,
    rank: u8,
    until_us: u64,
    /// A turn to someone: it holds the head its whole length, whatever
    /// became of the look asked under it.
    stays: bool,
}

/// The devices' turns.
#[derive(Debug, Default)]
pub struct Turns {
    held: HashMap<Device, Turn>,
    /// A step's later moves, in order, behind the move holding the head.
    following: VecDeque<ActRequest>,
    /// Talks answering a line, waiting for its verdict, each since when.
    waiting_verdict: VecDeque<(ActRequest, u64)>,
    seen: VecDeque<String>,
    /// The colour and level last asked: `dim` and `lift` go from it.
    shown: Option<(String, u8)>,
    /// The side the last glance went to: the next goes the other way.
    glanced_left: bool,
    /// The step's later moves passed over since last asked, each with its
    /// code: they waited behind a turn that ended or was taken.
    passed_over: Vec<(ActRequest, &'static str)>,
}

impl Turns {
    pub fn new() -> Self {
        Self::default()
    }

    /// One request at `now_us`, under `gate`. `verdict` is `pai-call`'s on a
    /// line: `Some(called)` once it said, `None` before.
    pub fn request(
        &mut self,
        request: &ActRequest,
        gate: &Gate,
        verdict: &dyn Fn(&str) -> Option<bool>,
        now_us: u64,
    ) -> Taken {
        let action = &request.action;
        if action.kind == ActionKind::Intention {
            return Taken::Passed("not_ours");
        }
        if let Some(why) = held(request, gate) {
            return Taken::Passed(why);
        }
        if let Some(taken) = self.renew(request, now_us) {
            return taken;
        }
        if self.seen.contains(&request.id) {
            return Taken::Passed("seen");
        }
        self.seen.push_back(request.id.clone());
        while self.seen.len() > SEEN_MOST {
            self.seen.pop_front();
        }
        if let Some(line) = &action.answers {
            match verdict(line) {
                Some(true) => {}
                Some(false) => return Taken::Passed("not_for_lamp"),
                None => {
                    self.waiting_verdict.push_back((request.clone(), now_us));
                    return Taken::Waits;
                }
            }
        }
        self.give(request, gate, now_us)
    }

    /// A request past its holds and its verdict: its device's turn, or why
    /// not.
    fn give(&mut self, request: &ActRequest, gate: &Gate, now_us: u64) -> Taken {
        let action = &request.action;
        let Some(device) = device_of(action.kind) else {
            return match self.ask(request) {
                Some(ask) => Taken::Given(ask),
                None => Taken::Passed("empty"),
            };
        };
        if action.kind == ActionKind::Body && body_word(&action.what).is_none() {
            return Taken::Passed(if action.what.trim().is_empty() {
                "empty"
            } else {
                "unknown_move"
            });
        }
        if device == Device::Head && gate.head_leased && rank(request.from) > 2 {
            return Taken::Passed("leased");
        }
        self.lapse(now_us);
        if let Some(turn) = self.held.get(&device) {
            let same_plan = action.kind == ActionKind::Body
                && request.cause.is_some()
                && request.cause == turn.cause
                && rank(request.from) == turn.rank;
            if same_plan {
                self.following.push_back(request.clone());
                return Taken::Follows;
            }
            if rank(request.from) >= turn.rank {
                return Taken::Passed("busy");
            }
            // A higher rank: what waited behind the turn it cuts goes too.
            if device == Device::Head {
                self.pass_following("busy");
            }
        }
        let Some(ask) = self.ask(request) else {
            return Taken::Passed("empty");
        };
        self.held.insert(
            device,
            Turn {
                id: request.id.clone(),
                cause: request.cause.clone(),
                rank: rank(request.from),
                until_us: now_us.saturating_add(lasts_us(request)),
                stays: false,
            },
        );
        Taken::Given(ask)
    }

    /// The same id again while its turn holds: the turn's claim renewed, and
    /// a light asked again under that id, so the ring keeps one ask and cuts
    /// nothing. None when it isn't a renewal.
    fn renew(&mut self, request: &ActRequest, now_us: u64) -> Option<Taken> {
        let kind = request.action.kind;
        if kind == ActionKind::Light {
            let seen = self.seen.contains(&request.id);
            return seen.then(|| Taken::Renewed(self.ask(request)));
        }
        let device = device_of(kind)?;
        let until = now_us.saturating_add(lasts_us(request));
        let turn = self
            .held
            .get_mut(&device)
            .filter(|turn| turn.id == request.id && turn.until_us > now_us)?;
        turn.until_us = until;
        Some(Taken::Renewed(None))
    }

    /// An act ended (`robot/outcome` names its id, and how it went), at
    /// `now_us`: its device is free. A move that didn't end done (cut,
    /// dropped, failed) ends its step's plan, so what waited after it is
    /// passed over; one that did lets the next go. Returns the next move to
    /// send, if any.
    pub fn outcome(&mut self, id: &str, went: &Went, gate: &Gate, now_us: u64) -> Option<Ask> {
        let device = self
            .held
            .iter()
            .find_map(|(device, turn)| (turn.id == id && !turn.stays).then_some(*device))?;
        self.held.remove(&device);
        if device != Device::Head {
            return None;
        }
        if !matches!(went, Went::Did) {
            self.pass_following("before_ended");
            return None;
        }
        self.next_move(gate, now_us)
    }

    /// A turn to someone at `now_us` (see [`turns_to_someone`]; `id` names
    /// it): the head is attention's for [`ATTENDS_US`]. A lower turn on the
    /// head (the stream's, a reflex's) is cut: the moves waiting behind it are
    /// passed over as `busy` ([`Turns::passed_over`]), and [`ATTENDS_MOVE`] is asked at
    /// attention's claim so the body ends the move under way. A free head is
    /// only marked, since the gaze turns it already. A person's app and a
    /// computer's lease keep the head.
    pub fn attend(&mut self, id: &str, gate: &Gate, now_us: u64) -> Option<Ask> {
        if gate.head_leased {
            return None;
        }
        self.lapse(now_us);
        let attention = rank(ActFrom::Attention);
        let cuts = match self.held.get(&Device::Head) {
            Some(turn) if turn.rank < attention => return None,
            Some(turn) => turn.rank > attention,
            None => false,
        };
        if cuts {
            self.pass_following("busy");
        }
        let ask = (cuts && held_as(ActFrom::Attention, Output::Move, gate).is_none()).then(|| {
            Ask::Move {
                id: id.to_owned(),
                cause: None,
                name: ATTENDS_MOVE.to_owned(),
                level: None,
                priority: priority_of(ActFrom::Attention),
            }
        });
        self.held.insert(
            Device::Head,
            Turn {
                id: id.to_owned(),
                cause: None,
                rank: attention,
                until_us: now_us.saturating_add(ATTENDS_US),
                stays: true,
            },
        );
        ask
    }

    /// The step's later moves passed over since last asked, each with its
    /// code (`busy`, `before_ended`, or the hold's), to be told on
    /// `act/turns`.
    pub fn passed_over(&mut self) -> Vec<(ActRequest, &'static str)> {
        std::mem::take(&mut self.passed_over)
    }

    fn pass_following(&mut self, why: &'static str) {
        let following = std::mem::take(&mut self.following);
        self.passed_over
            .extend(following.into_iter().map(|request| (request, why)));
    }

    /// At `now_us`: turns past their claim let go; each talk whose verdict
    /// came, or whose wait ran out, decided; and the head's next waiting move
    /// sent if its turn lapsed. Returns each, with the request it answers
    /// when it was one that waited.
    pub fn poll(
        &mut self,
        gate: &Gate,
        verdict: &dyn Fn(&str) -> Option<bool>,
        now_us: u64,
    ) -> Vec<(Option<ActRequest>, Taken)> {
        let mut done = Vec::new();
        let waiting = std::mem::take(&mut self.waiting_verdict);
        for (request, since) in waiting {
            let line = request.action.answers.as_deref().unwrap_or_default();
            let taken = match verdict(line) {
                Some(true) => match held(&request, gate) {
                    Some(why) => Taken::Passed(why),
                    None => self.give(&request, gate, now_us),
                },
                Some(false) => Taken::Passed("not_for_lamp"),
                None if now_us.saturating_sub(since) >= VERDICT_WITHIN_US => {
                    Taken::Passed("not_for_lamp")
                }
                None => {
                    self.waiting_verdict.push_back((request, since));
                    continue;
                }
            };
            done.push((Some(request), taken));
        }
        let head_lapsed = self
            .held
            .get(&Device::Head)
            .is_some_and(|turn| turn.until_us <= now_us);
        self.lapse(now_us);
        if head_lapsed && let Some(ask) = self.next_move(gate, now_us) {
            done.push((None, Taken::Given(ask)));
        }
        done
    }

    /// How many requests wait behind the head's turn.
    pub fn waiting(&self) -> usize {
        self.following.len()
    }

    fn lapse(&mut self, now_us: u64) {
        self.held.retain(|_, turn| turn.until_us > now_us);
    }

    /// The step's next move, given the head, unless the gate, the world or
    /// the lease now holds it.
    fn next_move(&mut self, gate: &Gate, now_us: u64) -> Option<Ask> {
        while let Some(request) = self.following.pop_front() {
            let why = held(&request, gate)
                .or((gate.head_leased && rank(request.from) > 2).then_some("leased"));
            if let Some(why) = why {
                self.passed_over.push((request, why));
                self.pass_following(why);
                return None;
            }
            if let Some(ask) = self.ask(&request) {
                self.held.insert(
                    Device::Head,
                    Turn {
                        id: request.id.clone(),
                        cause: request.cause.clone(),
                        rank: rank(request.from),
                        until_us: now_us.saturating_add(HOLDS_US),
                        stays: false,
                    },
                );
                return Some(ask);
            }
        }
        None
    }

    /// A request as its part's ask: None when there's nothing to send.
    fn ask(&mut self, request: &ActRequest) -> Option<Ask> {
        let action = &request.action;
        let id = request.id.clone();
        let cause = request.cause.clone();
        let priority = priority_of(request.from);
        let what = action.what.trim();
        match action.kind {
            ActionKind::Body => {
                let word = body_word(what)?;
                let level = action
                    .args
                    .get("level")
                    .and_then(Value::as_u64)
                    .filter(|level| (1..=5).contains(level))
                    .map(|level| level as u8);
                Some(Ask::Move {
                    id,
                    cause,
                    name: self.move_of(&word),
                    level,
                    priority,
                })
            }
            ActionKind::Light => {
                let (light, back) = self.light_of(request)?;
                Some(Ask::Light {
                    id,
                    cause,
                    light,
                    pattern: action.args.get("pattern").cloned(),
                    fade_ms: action.args.get("fade_ms").and_then(Value::as_u64),
                    lasts_us: lasts_us(request),
                    back,
                    priority,
                })
            }
            ActionKind::Talk if !what.is_empty() => Some(Ask::Talk {
                id,
                cause,
                what: what.to_owned(),
                answers: action.answers.clone(),
            }),
            ActionKind::Skill if !what.is_empty() => Some(Ask::Skill {
                id,
                cause,
                skill: what.to_owned(),
                args: Value::Object(action.args.clone().into_iter().collect()),
                priority,
            }),
            ActionKind::Talk | ActionKind::Skill | ActionKind::Intention => None,
            // A task, a note, and a kind added later (a timer).
            _ if !what.is_empty() => Some(Ask::Other {
                id,
                kind: action.kind,
            }),
            _ => None,
        }
    }

    /// A body word as a move `body/move` plays by name: `look` turns to the
    /// face in view, a `glance` goes left, then right, as a person's would,
    /// and `turn away` lowers the head. The body's own names go as they are.
    fn move_of(&mut self, word: &str) -> String {
        match word {
            "look" => "look_at_face".into(),
            "glance" => {
                self.glanced_left = !self.glanced_left;
                if self.glanced_left {
                    "look_left".into()
                } else {
                    "look_right".into()
                }
            }
            "turn away" => "look_down".into(),
            other => other.to_owned(),
        }
    }

    /// A light request as `light/request`'s `light`, and whether it is
    /// given back: `warm` (the lamp's resting amber at [`LEVEL`]), `dim` and
    /// `lift` (the light last asked, a step lower or higher), `settle` (given
    /// back) and `off`; or one of [`pai_msgs::Light::COLOURS`], at
    /// `args.level` (1 to [`pai_msgs::Light::BRIGHTEST`]) or [`LEVEL`].
    fn light_of(&mut self, request: &ActRequest) -> Option<(Map<String, Value>, bool)> {
        let action = &request.action;
        let what = action
            .what
            .trim()
            .trim_end_matches(|c: char| c.is_ascii_punctuation())
            .to_ascii_lowercase();
        let (colour, level) = self.shown.clone().unwrap_or(("warm".into(), LEVEL));
        let brightest = pai_msgs::Light::BRIGHTEST;
        let (on, colour, level, back) = match what.as_str() {
            "off" => (false, colour, level, false),
            "settle" => (true, colour, level, true),
            "dim" => (true, colour, level.saturating_sub(1).max(1), false),
            "lift" => (true, colour, (level + 1).min(brightest), false),
            named if pai_msgs::Light::COLOURS.contains(&named) => {
                let level = match action.args.get("level") {
                    None | Some(Value::Null) => LEVEL,
                    Some(level) => level
                        .as_u64()
                        .filter(|level| (1..=u64::from(brightest)).contains(level))
                        .map(|level| level as u8)?,
                };
                (true, named.to_owned(), level, false)
            }
            _ => return None,
        };
        if on && !back {
            self.shown = Some((colour.clone(), level));
        }
        let mut light = Map::new();
        light.insert("on".into(), Value::Bool(on));
        light.insert("colour".into(), Value::String(colour));
        light.insert("level".into(), Value::from(level));
        Some((light, back))
    }
}

/// How long a request's turn and claim last: `args.lasts_ms` when it says,
/// at most [`HOLDS_US`], else [`HOLDS_US`].
fn lasts_us(request: &ActRequest) -> u64 {
    request
        .action
        .args
        .get("lasts_ms")
        .and_then(Value::as_u64)
        .map_or(HOLDS_US, |ms| ms.saturating_mul(1_000).clamp(1, HOLDS_US))
}

/// Why the gate or the world holds a request now, if they do. A person's
/// own app is never held by the lamp's own holds; the lamp's minds are.
fn held(request: &ActRequest, gate: &Gate) -> Option<&'static str> {
    let output = match request.action.kind {
        ActionKind::Light => Output::Light,
        ActionKind::Talk => Output::Speak,
        _ => Output::Move,
    };
    held_as(request.from, output, gate)
}

/// Why an act of `from`'s on `output` is held, if it is.
fn held_as(from: ActFrom, output: Output, gate: &Gate) -> Option<&'static str> {
    if from == ActFrom::App {
        return None;
    }
    let act = ActFor::Own;
    let holds = match (&gate.hold, gate.senses_open) {
        (Some(hold), Some(_)) => hold.holds(act, output),
        // The gate unheard or stale holds everything the lamp starts by
        // itself.
        _ => true,
    };
    if holds {
        return Some("held");
    }
    if output == Output::Speak && gate.senses_open != Some(true) {
        return Some("shut");
    }
    let world = GateHold {
        scopes: gate.world_holds.clone(),
        why: None,
    };
    if world.holds(act, output) {
        return Some("world_holds");
    }
    None
}

/// A body request's word: one of [`BODY_WORDS`] as `what` begins ("glance
/// at the door" is `glance`), or one of the body's own names
/// ([`pai_msgs::BodyMoveRequest::NAMED`]), with spaces or not. None for
/// anything else. `look` and `lean` go toward the person, so each is taken
/// bare or with an aim toward ("look at …", "lean in", "lean toward …");
/// another aim after them ("look away", "lean back") is passed over, since
/// the head would go the opposite way.
pub fn body_word(what: &str) -> Option<String> {
    let what = what.trim().to_ascii_lowercase();
    let what = what.trim_end_matches(|c: char| c.is_ascii_punctuation());
    let named = what.replace(' ', "_");
    if pai_msgs::BodyMoveRequest::NAMED.contains(&named.as_str()) {
        return Some(named);
    }
    let what = what.replace('_', " ");
    let (word, rest) = BODY_WORDS.iter().find_map(|word| {
        let rest = what.strip_prefix(*word)?;
        (rest.is_empty() || rest.starts_with(|c: char| !c.is_ascii_alphanumeric()))
            .then_some((*word, rest.trim_start()))
    })?;
    let toward = |aims: &[&str]| {
        rest.is_empty()
            || aims
                .iter()
                .any(|aim| rest == *aim || rest.starts_with(&format!("{aim} ")))
    };
    match word {
        "look" if !toward(&["at"]) => None,
        "lean" if !toward(&["in", "toward", "towards", "forward", "closer"]) => None,
        _ => Some(word.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn open() -> Gate {
        Gate {
            senses_open: Some(true),
            hold: Some(GateHold {
                scopes: vec![],
                why: None,
            }),
            world_holds: vec![],
            head_leased: false,
        }
    }

    /// No verdict yet on any line.
    fn unjudged(_: &str) -> Option<bool> {
        None
    }

    /// `line-7` called for the lamp, `line-8` not.
    fn judged(line: &str) -> Option<bool> {
        match line {
            "line-7" => Some(true),
            "line-8" => Some(false),
            _ => None,
        }
    }

    fn req(id: &str, cause: &str, from: &str, kind: &str, what: &str) -> ActRequest {
        serde_json::from_value(json!({"id": id, "at_us": 1, "cause": cause, "from": from,
            "action": {"kind": kind, "what": what}}))
        .unwrap()
    }

    fn focused(track: Option<&str>, why: Option<&str>, since_us: u64) -> Focused {
        Focused {
            track: track.map(str::to_owned),
            why: why.map(str::to_owned),
            since_us,
        }
    }

    /// A turn to someone is a new focus on a person who called, arrived or
    /// spoke, or a call from the one already held. Someone sitting there, the
    /// same focus said again each second, and nobody are no turn.
    #[test]
    fn a_turn_to_someone_is_a_new_focus_on_who_called_arrived_or_spoke() {
        let sitting = focused(Some("t1"), Some("facing"), 5);
        assert!(!turns_to_someone(None, &sitting));
        assert!(!turns_to_someone(None, &focused(None, None, 5)));
        let arrived = focused(Some("t1"), Some("arrived"), 5);
        assert!(turns_to_someone(None, &arrived));
        assert!(!turns_to_someone(Some(&arrived), &arrived), "said again");
        let speaking = focused(Some("t1"), Some("speaking"), 5);
        assert!(
            !turns_to_someone(Some(&sitting), &speaking),
            "the one held starts to talk"
        );
        let other = focused(Some("t2"), Some("speaking"), 9);
        assert!(
            turns_to_someone(Some(&speaking), &other),
            "someone else speaks"
        );
        let called = focused(Some("t1"), Some("called"), 5);
        assert!(
            turns_to_someone(Some(&speaking), &called),
            "the one held calls"
        );
        assert!(!turns_to_someone(Some(&called), &called));
    }

    /// The rank decides on the head: a turn to someone (3) cuts the stream's
    /// move (5) under way, with a look at attention's claim, and passes over
    /// what waited behind it. Through the turn the stream's moves are busy,
    /// whatever became of the look; after it, they go again.
    #[test]
    fn a_turn_to_someone_takes_the_head_from_the_lamps_own_moves() {
        let mut turns = Turns::new();
        let (gate, no) = (open(), &unjudged);
        let nod = req("s1-0", "s1", "thought", "body", "nod");
        assert!(matches!(turns.request(&nod, &gate, no, 0), Taken::Given(_)));
        let lean = req("s1-1", "s1", "thought", "body", "lean");
        assert_eq!(turns.request(&lean, &gate, no, 1), Taken::Follows);
        let ask = turns.attend("attends-1", &gate, 100);
        assert!(
            matches!(&ask, Some(Ask::Move { id, name, priority: Priority::Conversation, cause: None, .. })
                if id == "attends-1" && name == ATTENDS_MOVE)
        );
        let passed = turns.passed_over();
        assert_eq!(
            passed
                .iter()
                .map(|(r, why)| (r.id.as_str(), *why))
                .collect::<Vec<_>>(),
            [("s1-1", "busy")]
        );
        assert_eq!(turns.waiting(), 0);
        let glance = req("s2-0", "s2", "thought", "body", "glance");
        assert_eq!(
            turns.request(&glance, &gate, no, 200),
            Taken::Passed("busy")
        );
        // The cut nod's outcome and the look's own change nothing of the turn.
        assert_eq!(turns.outcome("s1-0", &Went::Cut, &gate, 300), None);
        assert_eq!(turns.outcome("attends-1", &Went::Dropped, &gate, 300), None);
        let again = req("s3-0", "s3", "expression", "body", "nod");
        assert_eq!(turns.request(&again, &gate, no, 400), Taken::Passed("busy"));
        // A person's app goes over it.
        let app = req("a1", "a", "app", "body", "nod");
        assert!(matches!(
            turns.request(&app, &gate, no, 500),
            Taken::Given(_)
        ));
        let mut turns = Turns::new();
        turns.attend("attends-2", &gate, 0);
        let later = req("s4-0", "s4", "thought", "body", "glance");
        assert!(matches!(
            turns.request(&later, &gate, no, ATTENDS_US),
            Taken::Given(_)
        ));
    }

    /// A free head is only marked: the gaze turns it, so nothing is asked.
    /// An app's turn and a computer's lease keep the head through a turn to
    /// someone.
    #[test]
    fn a_turn_to_someone_asks_nothing_of_a_free_head_and_leaves_an_app_its_own() {
        let (gate, no) = (open(), &unjudged);
        let mut turns = Turns::new();
        assert_eq!(turns.attend("attends-1", &gate, 0), None);
        let nod = req("s1-0", "s1", "thought", "body", "nod");
        assert_eq!(turns.request(&nod, &gate, no, 10), Taken::Passed("busy"));
        let mut turns = Turns::new();
        let app = req("a1", "a", "app", "body", "nod");
        assert!(matches!(turns.request(&app, &gate, no, 0), Taken::Given(_)));
        assert_eq!(turns.attend("attends-2", &gate, 10), None);
        // The app's turn ended: the head is free, not attention's.
        assert!(turns.outcome("a1", &Went::Did, &gate, 20).is_none());
        assert!(matches!(
            turns.request(&nod, &gate, no, 30),
            Taken::Given(_)
        ));
        let leased = Gate {
            head_leased: true,
            ..open()
        };
        let mut turns = Turns::new();
        assert_eq!(turns.attend("attends-3", &leased, 0), None);
        assert_eq!(
            turns.request(&nod, &leased, no, 10),
            Taken::Passed("leased")
        );
    }

    fn given(taken: &Taken) -> &Ask {
        match taken {
            Taken::Given(ask) => ask,
            other => panic!("{other:?}"),
        }
    }

    /// Each kind goes to its part with the request's id and cause, under the
    /// claim its rank is sent at.
    #[test]
    fn each_kind_goes_to_its_part() {
        let mut turns = Turns::new();
        let no = &unjudged;
        let taken = turns.request(&req("s1-0", "s1", "thought", "body", "nod"), &open(), no, 0);
        assert!(
            matches!(given(&taken), Ask::Move { name, id, cause, priority, .. }
                if name == "nod" && id == "s1-0" && cause.as_deref() == Some("s1") && *priority == Priority::Skill)
        );
        let taken = turns.request(
            &req("s1-1", "s1", "thought", "light", "warm"),
            &open(),
            no,
            0,
        );
        assert!(
            matches!(given(&taken), Ask::Light { light, back: false, lasts_us, .. }
                if light["colour"] == "warm" && *lasts_us == HOLDS_US)
        );
        let taken = turns.request(
            &req("s1-2", "s1", "thought", "talk", "greet him"),
            &open(),
            no,
            0,
        );
        assert!(
            matches!(given(&taken), Ask::Talk { what, answers: None, .. } if what == "greet him")
        );
        let taken = turns.request(
            &req("s1-3", "s1", "thought", "skill", "timer"),
            &open(),
            no,
            0,
        );
        assert!(matches!(given(&taken), Ask::Skill { skill, .. } if skill == "timer"));
        let taken = turns.request(
            &req("e1", "e1", "expression", "light", "warm"),
            &open(),
            no,
            0,
        );
        assert!(matches!(
            given(&taken),
            Ask::Light {
                priority: Priority::Idle,
                ..
            }
        ));
        let taken = turns.request(
            &req("a1", "f1", "attention", "body", "look"),
            &open(),
            no,
            0,
        );
        assert!(
            matches!(given(&taken), Ask::Move { name, priority: Priority::Conversation, .. }
                if name == "look_at_face")
        );
        let taken = turns.request(
            &req("s1-4", "s1", "thought", "intention", "ask later"),
            &open(),
            no,
            0,
        );
        assert_eq!(taken, Taken::Passed("not_ours"));
    }

    /// The rank decides on one device: turning to someone cuts the brain's
    /// move, the brain's move waits behind turning to someone, and breathing
    /// waits behind both. The outcome frees the device.
    #[test]
    fn the_rank_decides_who_goes_on_one_device() {
        let no = &unjudged;
        let mut turns = Turns::new();
        let brain = req("s1-0", "s1", "thought", "body", "nod");
        assert!(matches!(
            turns.request(&brain, &open(), no, 0),
            Taken::Given(_)
        ));
        let turn_to = req("a1", "f1", "attention", "body", "look");
        assert!(matches!(
            turns.request(&turn_to, &open(), no, 10),
            Taken::Given(_)
        ));
        let breathe = req("e1", "e1", "expression", "body", "nod");
        assert_eq!(
            turns.request(&breathe, &open(), no, 20),
            Taken::Passed("busy")
        );
        let brain2 = req("s2-0", "s2", "thought", "body", "nod");
        assert_eq!(
            turns.request(&brain2, &open(), no, 30),
            Taken::Passed("busy")
        );
        assert_eq!(turns.outcome("a1", &Went::Did, &open(), 40), None);
        let brain3 = req("s3-0", "s3", "thought", "body", "nod");
        assert!(matches!(
            turns.request(&brain3, &open(), no, 50),
            Taken::Given(_)
        ));
        // No outcome: the turn lapses with its claim.
        let late = req("e2", "e2", "expression", "body", "nod");
        assert!(matches!(
            turns.request(&late, &open(), no, 50 + HOLDS_US),
            Taken::Given(_)
        ));
    }

    /// While a paired computer holds the head, every move of the lamp's own
    /// minds is `leased`, turning to someone too; the light still goes.
    #[test]
    fn a_leased_head_takes_no_move_of_the_lamps_own() {
        let leased = Gate {
            head_leased: true,
            ..open()
        };
        let no = &unjudged;
        for (id, from, what) in [
            ("a1", "attention", "look"),
            ("s1-0", "thought", "nod"),
            ("e1", "expression", "nod"),
        ] {
            assert_eq!(
                Turns::new().request(&req(id, id, from, "body", what), &leased, no, 0),
                Taken::Passed("leased"),
                "{from}"
            );
        }
        let light = req("s1-1", "s1", "thought", "light", "warm");
        assert!(matches!(
            Turns::new().request(&light, &leased, no, 0),
            Taken::Given(_)
        ));
        // What waited behind the head's turn is passed over once it's leased.
        let mut turns = Turns::new();
        turns.request(
            &req("s2-0", "s2", "thought", "body", "lean"),
            &open(),
            no,
            0,
        );
        turns.request(&req("s2-1", "s2", "thought", "body", "nod"), &open(), no, 0);
        assert_eq!(turns.outcome("s2-0", &Went::Did, &leased, 1), None);
    }

    /// The body's own curious moves go by their names, "perk up" as
    /// `perk_up`, with `args.level` from 1 to 5 carried, and none otherwise.
    #[test]
    fn a_moves_liveliness_is_carried_only_from_one_to_five() {
        let no = &unjudged;
        let mut peek: ActRequest = serde_json::from_value(json!({"id": "c1", "at_us": 1,
            "cause": "c", "from": "thought", "action": {"kind": "body", "what": "nod",
            "args": {"level": 4}}}))
        .unwrap();
        assert!(matches!(
            given(&Turns::new().request(&peek, &open(), no, 0)),
            Ask::Move { level: Some(4), .. }
        ));
        for (n, level) in [json!(0), json!(6), json!("high")].into_iter().enumerate() {
            peek.id = format!("c-{n}");
            peek.action.args.insert("level".into(), level);
            assert!(matches!(
                given(&Turns::new().request(&peek, &open(), no, 0)),
                Ask::Move { level: None, .. }
            ));
        }
        // Spoken with a space, a body name is the body's own.
        let named = pai_msgs::BodyMoveRequest::NAMED;
        if named.contains(&"perk_up") {
            assert_eq!(body_word("perk up").as_deref(), Some("perk_up"));
        }
    }

    /// A person's own app ranks above the lamp's own minds: the lamp's holds
    /// never hold it, and the lease (its own, often) never takes its move.
    #[test]
    fn a_persons_app_is_neither_held_nor_leased() {
        let no = &unjudged;
        let app = req("p1", "p1", "app", "body", "nod");
        assert!(matches!(
            Turns::new().request(&app, &Gate::default(), no, 0),
            Taken::Given(_)
        ));
        let leased = Gate {
            head_leased: true,
            ..open()
        };
        assert!(matches!(
            Turns::new().request(&app, &leased, no, 0),
            Taken::Given(_)
        ));
        let mut turns = Turns::new();
        turns.request(&req("s1-0", "s1", "thought", "body", "nod"), &open(), no, 0);
        assert!(
            matches!(turns.request(&app, &open(), no, 1), Taken::Given(_)),
            "rank 2 cuts 5"
        );
    }

    /// A step's later moves follow its first in order; a move cut, dropped
    /// or failed passes over what waits; a higher rank passes it over too.
    #[test]
    fn a_steps_moves_follow_one_another() {
        let no = &unjudged;
        let mut turns = Turns::new();
        let lean = req("s1-0", "s1", "thought", "body", "lean");
        let look = req("s1-1", "s1", "thought", "body", "look");
        let nod = req("s1-2", "s1", "thought", "body", "nod");
        assert!(matches!(
            turns.request(&lean, &open(), no, 0),
            Taken::Given(_)
        ));
        assert_eq!(turns.request(&look, &open(), no, 0), Taken::Follows);
        assert_eq!(turns.request(&nod, &open(), no, 0), Taken::Follows);
        let next = turns.outcome("s1-0", &Went::Did, &open(), 1).unwrap();
        assert!(matches!(next, Ask::Move { ref name, .. } if name == "look_at_face"));
        let next = turns.outcome("s1-1", &Went::Did, &open(), 2).unwrap();
        assert!(matches!(next, Ask::Move { ref name, .. } if name == "nod"));
        assert_eq!(turns.outcome("s1-2", &Went::Did, &open(), 3), None);
        for went in [Went::Cut, Went::Dropped, Went::Failed] {
            let mut turns = Turns::new();
            turns.request(&lean, &open(), no, 0);
            turns.request(&look, &open(), no, 0);
            assert_eq!(turns.outcome("s1-0", &went, &open(), 1), None, "{went:?}");
            assert_eq!(turns.waiting(), 0);
            // Each one passed over is told, so every request has its line.
            let passed = turns.passed_over();
            assert_eq!(passed.len(), 1);
            assert_eq!(
                (passed[0].0.id.as_str(), passed[0].1),
                ("s1-1", "before_ended")
            );
        }
        let mut turns = Turns::new();
        turns.request(&lean, &open(), no, 0);
        turns.request(&look, &open(), no, 0);
        let turn_to = req("a1", "f1", "attention", "body", "look");
        assert!(matches!(
            turns.request(&turn_to, &open(), no, 1),
            Taken::Given(_)
        ));
        assert_eq!(turns.waiting(), 0, "a higher rank passes the plan over");
        assert_eq!(turns.passed_over()[0].1, "busy");
        // A lost outcome: the next move goes once the turn lapses.
        let mut turns = Turns::new();
        turns.request(&lean, &open(), no, 0);
        turns.request(&look, &open(), no, 0);
        assert!(turns.poll(&open(), no, HOLDS_US - 1).is_empty());
        assert_eq!(turns.poll(&open(), no, HOLDS_US).len(), 1);
    }

    /// The same id again renews its turn and claim: a light is asked again
    /// under that id; a look keeps the head past its first claim. Once its
    /// turn is over, the same id is taken once.
    #[test]
    fn the_same_id_again_renews_its_turn() {
        let no = &unjudged;
        let mut turns = Turns::new();
        let glow = req("e1", "feel", "expression", "light", "warm");
        assert!(matches!(
            turns.request(&glow, &open(), no, 0),
            Taken::Given(_)
        ));
        assert!(matches!(
            turns.request(&glow, &open(), no, 500_000),
            Taken::Renewed(Some(Ask::Light { ref id, .. })) if id == "e1"
        ));
        let look = req("a1", "f1", "attention", "body", "look");
        assert!(matches!(
            turns.request(&look, &open(), no, 0),
            Taken::Given(_)
        ));
        assert_eq!(
            turns.request(&look, &open(), no, HOLDS_US - 1),
            Taken::Renewed(None)
        );
        let brain = req("s1-0", "s1", "thought", "body", "nod");
        assert_eq!(
            turns.request(&brain, &open(), no, HOLDS_US + 1),
            Taken::Passed("busy"),
            "the renewed look still holds the head"
        );
        turns.outcome("a1", &Went::Did, &open(), HOLDS_US + 2);
        assert_eq!(
            turns.request(&look, &open(), no, HOLDS_US + 3),
            Taken::Passed("seen")
        );
        // A light's own length and movement, as light/request takes them.
        let mut notice: ActRequest = serde_json::from_value(json!({"id": "n1", "at_us": 1,
            "cause": "arrive", "from": "expression", "action": {"kind": "light", "what": "warm",
            "args": {"lasts_ms": 1500, "fade_ms": 800, "pattern": {"kind": "breathe"}}}}))
        .unwrap();
        assert!(matches!(
            given(&Turns::new().request(&notice, &open(), no, 0)),
            Ask::Light {
                lasts_us: 1_500_000,
                fade_ms: Some(800),
                pattern: Some(_),
                ..
            }
        ));
        notice.action.args.insert("lasts_ms".into(), json!(60_000));
        notice.id = "n2".into();
        assert!(matches!(
            given(&Turns::new().request(&notice, &open(), no, 0)),
            Ask::Light {
                lasts_us: HOLDS_US,
                ..
            }
        ));
    }

    /// A talk answering a line waits for `pai-call`'s verdict: it goes once
    /// the line is called for the lamp, and is passed over if it isn't, or if
    /// no verdict comes within `VERDICT_WITHIN_US`.
    #[test]
    fn a_talk_answering_a_line_waits_for_its_verdict() {
        let answering = |id: &str, line: &str| {
            let mut talk = req(id, id, "thought", "talk", "answer him");
            talk.action.answers = Some(line.into());
            talk
        };
        let mut turns = Turns::new();
        assert!(matches!(
            turns.request(&answering("t1", "line-7"), &open(), &judged, 0),
            Taken::Given(_)
        ));
        assert_eq!(
            turns.request(&answering("t2", "line-8"), &open(), &judged, 0),
            Taken::Passed("not_for_lamp")
        );
        // The verdict comes just after the request.
        let mut turns = Turns::new();
        assert_eq!(
            turns.request(&answering("t3", "line-7"), &open(), &unjudged, 0),
            Taken::Waits
        );
        assert!(turns.poll(&open(), &unjudged, 1).is_empty());
        let done = turns.poll(&open(), &judged, 24_000);
        assert!(
            matches!(&done[..], [(Some(request), Taken::Given(Ask::Talk { .. }))] if request.id == "t3")
        );
        // Never judged: passed over once the wait runs out.
        let mut turns = Turns::new();
        turns.request(&answering("t4", "line-9"), &open(), &unjudged, 0);
        assert!(
            turns
                .poll(&open(), &unjudged, VERDICT_WITHIN_US - 1)
                .is_empty()
        );
        let done = turns.poll(&open(), &unjudged, VERDICT_WITHIN_US);
        assert!(matches!(
            &done[..],
            [(Some(_), Taken::Passed("not_for_lamp"))]
        ));
        // Called, but the gate shut meanwhile: held.
        let mut turns = Turns::new();
        turns.request(&answering("t5", "line-7"), &open(), &unjudged, 0);
        let done = turns.poll(&Gate::default(), &judged, 1);
        assert!(matches!(&done[..], [(Some(_), Taken::Passed("held"))]));
    }

    /// Safety and privacy hold the lamp's own acts; a request said again
    /// after its turn is taken once.
    #[test]
    fn safety_and_privacy_hold_and_nothing_else() {
        let no = &unjudged;
        let nod = |id: &str, from: &str| req(id, id, from, "body", "nod");
        let talk = |id: &str| req(id, id, "thought", "talk", "say hi");
        assert_eq!(
            Turns::new().request(&nod("1", "thought"), &Gate::default(), no, 0),
            Taken::Passed("held")
        );
        let asleep = Gate {
            hold: Some(GateHold {
                scopes: vec!["own".into()],
                why: Some("asleep".into()),
            }),
            ..open()
        };
        assert_eq!(
            Turns::new().request(&nod("3", "attention"), &asleep, no, 0),
            Taken::Passed("held")
        );
        let shut = Gate {
            senses_open: Some(false),
            ..open()
        };
        assert_eq!(
            Turns::new().request(&talk("4"), &shut, no, 0),
            Taken::Passed("shut")
        );
        assert!(matches!(
            Turns::new().request(&nod("5", "thought"), &shut, no, 0),
            Taken::Given(_)
        ));
        let muted = Gate {
            world_holds: vec!["speak".into()],
            ..open()
        };
        assert_eq!(
            Turns::new().request(&talk("6"), &muted, no, 0),
            Taken::Passed("world_holds")
        );
        let mut turns = Turns::new();
        assert!(matches!(
            turns.request(&nod("8", "thought"), &open(), no, 0),
            Taken::Given(_)
        ));
        turns.outcome("8", &Went::Did, &open(), 1);
        assert_eq!(
            turns.request(&nod("8", "thought"), &open(), no, 2),
            Taken::Passed("seen")
        );
    }

    /// The stream's words: the body's at the head of `what`, with `look` and
    /// `lean` only toward; a glance goes one way then the other; the light's
    /// words go from the light last asked.
    #[test]
    fn the_streams_words_become_the_parts_names() {
        for (what, name) in [
            ("nod", Some("nod")),
            ("glance at the door", Some("glance")),
            ("Look at him.", Some("look")),
            ("look away", None),
            ("look out of the window", None),
            ("look down", Some("look_down")),
            ("lean in", Some("lean")),
            ("lean toward her", Some("lean")),
            ("lean", Some("lean")),
            ("lean back", None),
            ("lean away", None),
            ("turn away from the window", Some("turn away")),
            ("headshake", Some("headshake")),
            ("nodding slowly", None),
            ("wave", None),
        ] {
            assert_eq!(body_word(what).as_deref(), name, "{what}");
        }
        let no = &unjudged;
        let mut turns = Turns::new();
        let mut moved = |n: u64, what: &str| match turns.request(
            &req(&format!("g{n}"), &format!("g{n}"), "thought", "body", what),
            &open(),
            no,
            n * HOLDS_US,
        ) {
            Taken::Given(Ask::Move { name, .. }) => name,
            other => panic!("{other:?}"),
        };
        let first = moved(0, "glance");
        let second = moved(1, "glance");
        let third = moved(2, "turn away");
        assert_eq!(
            [first, second, third],
            ["look_left", "look_right", "look_down"]
        );
        let mut turns = Turns::new();
        let mut light = |n: u64, word: &str| match turns.request(
            &req(&format!("l{n}"), "l", "thought", "light", word),
            &open(),
            no,
            n,
        ) {
            Taken::Given(Ask::Light { light, back, .. }) => Some((light["level"].clone(), back)),
            Taken::Passed(_) => None,
            other => panic!("{other:?}"),
        };
        assert_eq!(light(0, "warm"), Some((json!(3), false)));
        assert_eq!(light(1, "lift"), Some((json!(4), false)));
        assert_eq!(light(2, "dim"), Some((json!(3), false)));
        assert_eq!(light(3, "settle"), Some((json!(3), true)));
        assert_eq!(light(4, "sparkle"), None);
    }
}
