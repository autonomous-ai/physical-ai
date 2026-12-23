//! The turns: each device's one turn at a time, by [`pai_msgs::rank`]. Pure:
//! the bus is [`crate::Act`]'s.
//!
//! - **One turn per device:** the head (`body/move`), the voice (the
//!   talker), the skills, and the tasks, notes and timers. A request whose
//!   rank goes before the turn holding its device is given at once: its
//!   claim is higher, so the part cuts the one before, as it does today. One
//!   that doesn't is `busy`, except a step's later move, which follows its
//!   move before it.
//! - **The light** takes every request: the ring keeps the newest of each
//!   asker, by claim.
//! - **Safety and privacy hold, nothing else:** an unheard or stale gate
//!   holds the lamp's own acts, a `gate/hold` holds its scope, the voice's
//!   mute and the slide hold its own speech, and a talk answering a line goes
//!   only once `pai-call` says that line was for the lamp. No pace, no cap,
//!   no kept rule: the brain decides when (the product owner, 23 Dec 2026).
//! - **The stream's words become the parts' names:** the five body words at
//!   the head of `what`, the light's words. That's the stream's own
//!   vocabulary, not the meaning of the rest.

use pai_msgs::{ActFor, ActFrom, ActRequest, ActionKind, GateHold, Output, Priority, Went, rank};
use serde_json::{Map, Value};
use std::collections::{HashMap, VecDeque};

/// How long a turn holds its device with no outcome: its claim's length.
/// An outcome is an event and may be lost.
pub const HOLDS_US: u64 = 10_000_000;
/// The level a light takes when the request names only its colour.
pub const LEVEL: u8 = 3;
/// The stream's body words, as its opening offers them, the longest first.
pub const BODY_WORDS: [&str; 5] = ["turn away", "glance", "lean", "look", "nod"];
/// Request ids remembered, so one said again is taken once.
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

/// What the gate and the world say now: `None` is unheard or stale.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gate {
    /// `gate/senses`' `open`.
    pub senses_open: Option<bool>,
    /// `gate/hold`'s scopes.
    pub hold: Option<GateHold>,
    /// `world/state`'s holds, by scope (the mute and the slide as `speak`).
    pub world_holds: Vec<String>,
}

/// An ask for one part, with the request's id and cause.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Move {
        id: String,
        cause: String,
        name: String,
        priority: Priority,
    },
    /// `back`: the light given back to what the ring shows by itself (its
    /// claim asked again, already lapsed, with no id).
    Light {
        id: String,
        cause: String,
        light: Map<String, Value>,
        back: bool,
        priority: Priority,
    },
    Talk {
        id: String,
        cause: String,
        what: String,
        answers: Option<String>,
    },
    Skill {
        id: String,
        cause: String,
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
    /// A step's later move: it waits for the move before it.
    Follows,
    /// Passed over, with a short code: `busy`, `held`, `shut`,
    /// `world_holds`, `not_for_lamp`, `unknown_move`, `empty`, `seen`,
    /// `not_ours`.
    Passed(&'static str),
}

/// A turn holding a device.
#[derive(Clone, Debug)]
struct Turn {
    id: String,
    cause: String,
    rank: u8,
    until_us: u64,
}

/// The devices' turns.
#[derive(Debug, Default)]
pub struct Turns {
    held: HashMap<Device, Turn>,
    /// A step's later moves, in order, behind the move holding the head.
    following: VecDeque<ActRequest>,
    seen: VecDeque<String>,
    /// The colour and level last asked: `dim` and `lift` go from it.
    shown: Option<(String, u8)>,
    /// The side the last glance went to: the next goes the other way.
    glanced_left: bool,
}

impl Turns {
    pub fn new() -> Self {
        Self::default()
    }

    /// One request at `now_us`, under `gate`. `for_lamp` says whether
    /// `pai-call` called a line for the lamp.
    pub fn request(
        &mut self,
        request: &ActRequest,
        gate: &Gate,
        for_lamp: &dyn Fn(&str) -> bool,
        now_us: u64,
    ) -> Taken {
        if self.seen.contains(&request.id) {
            return Taken::Passed("seen");
        }
        self.seen.push_back(request.id.clone());
        while self.seen.len() > SEEN_MOST {
            self.seen.pop_front();
        }
        let action = &request.action;
        if action.kind == ActionKind::Intention {
            return Taken::Passed("not_ours");
        }
        if let Some(why) = held(request, gate) {
            return Taken::Passed(why);
        }
        if let Some(line) = &action.answers
            && !for_lamp(line)
        {
            return Taken::Passed("not_for_lamp");
        }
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
        self.lapse(now_us);
        if let Some(turn) = self.held.get(&device) {
            let same_plan = action.kind == ActionKind::Body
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
                self.following.clear();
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
                until_us: now_us.saturating_add(HOLDS_US),
            },
        );
        Taken::Given(ask)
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
            .find_map(|(device, turn)| (turn.id == id).then_some(*device))?;
        self.held.remove(&device);
        if device != Device::Head {
            return None;
        }
        if !matches!(went, Went::Did) {
            self.following.clear();
            return None;
        }
        self.next_move(gate, now_us)
    }

    /// The turns past their claim, at `now_us`, let go; the head's next
    /// waiting move, if its turn lapsed, is returned to send.
    pub fn poll(&mut self, gate: &Gate, now_us: u64) -> Option<Ask> {
        let head_lapsed = self
            .held
            .get(&Device::Head)
            .is_some_and(|turn| turn.until_us <= now_us);
        self.lapse(now_us);
        if head_lapsed {
            return self.next_move(gate, now_us);
        }
        None
    }

    /// How many requests wait behind the head's turn.
    pub fn waiting(&self) -> usize {
        self.following.len()
    }

    fn lapse(&mut self, now_us: u64) {
        self.held.retain(|_, turn| turn.until_us > now_us);
    }

    /// The step's next move, given the head, unless the gate now holds it.
    fn next_move(&mut self, gate: &Gate, now_us: u64) -> Option<Ask> {
        while let Some(request) = self.following.pop_front() {
            if held(&request, gate).is_some() {
                self.following.clear();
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
                Some(Ask::Move {
                    id,
                    cause,
                    name: self.move_of(&word),
                    priority,
                })
            }
            ActionKind::Light => {
                let (light, back) = self.light_of(request)?;
                Some(Ask::Light {
                    id,
                    cause,
                    light,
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

/// Why the gate or the world holds a request now, if they do. Every sender
/// on `act/request` is the lamp's own mind: a person's own asks keep their
/// own paths, so nothing here is a person's.
fn held(request: &ActRequest, gate: &Gate) -> Option<&'static str> {
    let act = ActFor::Own;
    let output = match request.action.kind {
        ActionKind::Light => Output::Light,
        ActionKind::Talk => Output::Speak,
        _ => Output::Move,
    };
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
        }
    }

    fn no(_: &str) -> bool {
        false
    }

    fn yes(line: &str) -> bool {
        line == "line-7"
    }

    fn req(id: &str, cause: &str, from: &str, kind: &str, what: &str) -> ActRequest {
        serde_json::from_value(json!({"id": id, "at_us": 1, "cause": cause, "from": from,
            "action": {"kind": kind, "what": what}}))
        .unwrap()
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
        let taken = turns.request(
            &req("s1-0", "s1", "thought", "body", "nod"),
            &open(),
            &no,
            0,
        );
        assert!(
            matches!(given(&taken), Ask::Move { name, id, cause, priority }
                if name == "nod" && id == "s1-0" && cause == "s1" && *priority == Priority::Skill)
        );
        let taken = turns.request(
            &req("s1-1", "s1", "thought", "light", "warm"),
            &open(),
            &no,
            0,
        );
        assert!(
            matches!(given(&taken), Ask::Light { light, back: false, .. } if light["colour"] == "warm")
        );
        let taken = turns.request(
            &req("s1-2", "s1", "thought", "talk", "greet him"),
            &open(),
            &no,
            0,
        );
        assert!(
            matches!(given(&taken), Ask::Talk { what, answers: None, .. } if what == "greet him")
        );
        let taken = turns.request(
            &req("s1-3", "s1", "thought", "skill", "timer"),
            &open(),
            &no,
            0,
        );
        assert!(matches!(given(&taken), Ask::Skill { skill, .. } if skill == "timer"));
        let taken = turns.request(
            &req("e1", "e1", "expression", "light", "warm"),
            &open(),
            &no,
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
            &no,
            0,
        );
        assert!(
            matches!(given(&taken), Ask::Move { name, priority: Priority::Conversation, .. } if name == "look_at_face")
        );
        let taken = turns.request(
            &req("s1-4", "s1", "thought", "intention", "ask later"),
            &open(),
            &no,
            0,
        );
        assert_eq!(taken, Taken::Passed("not_ours"));
    }

    /// The rank decides on one device: turning to someone cuts the brain's
    /// move, the brain's move waits behind turning to someone, and breathing
    /// waits behind both. The outcome frees the device.
    #[test]
    fn the_rank_decides_who_goes_on_one_device() {
        let mut turns = Turns::new();
        let brain = req("s1-0", "s1", "thought", "body", "nod");
        assert!(matches!(
            turns.request(&brain, &open(), &no, 0),
            Taken::Given(_)
        ));
        let turn_to = req("a1", "f1", "attention", "body", "look");
        assert!(matches!(
            turns.request(&turn_to, &open(), &no, 10),
            Taken::Given(_)
        ));
        let breathe = req("e1", "e1", "expression", "body", "nod");
        assert_eq!(
            turns.request(&breathe, &open(), &no, 20),
            Taken::Passed("busy")
        );
        let brain2 = req("s2-0", "s2", "thought", "body", "nod");
        assert_eq!(
            turns.request(&brain2, &open(), &no, 30),
            Taken::Passed("busy")
        );
        assert_eq!(turns.outcome("a1", &Went::Did, &open(), 40), None);
        let brain3 = req("s3-0", "s3", "thought", "body", "nod");
        assert!(matches!(
            turns.request(&brain3, &open(), &no, 50),
            Taken::Given(_)
        ));
        // No outcome: the turn lapses with its claim.
        let late = req("e2", "e2", "expression", "body", "nod");
        assert!(matches!(
            turns.request(&late, &open(), &no, 50 + HOLDS_US),
            Taken::Given(_)
        ));
    }

    /// A step's later moves follow its first in order; a move cut, dropped
    /// or failed passes over what waits; a higher rank passes it over too.
    #[test]
    fn a_steps_moves_follow_one_another() {
        let mut turns = Turns::new();
        let lean = req("s1-0", "s1", "thought", "body", "lean");
        let look = req("s1-1", "s1", "thought", "body", "look");
        let nod = req("s1-2", "s1", "thought", "body", "nod");
        assert!(matches!(
            turns.request(&lean, &open(), &no, 0),
            Taken::Given(_)
        ));
        assert_eq!(turns.request(&look, &open(), &no, 0), Taken::Follows);
        assert_eq!(turns.request(&nod, &open(), &no, 0), Taken::Follows);
        let next = turns.outcome("s1-0", &Went::Did, &open(), 1).unwrap();
        assert!(matches!(next, Ask::Move { ref name, .. } if name == "look_at_face"));
        let next = turns.outcome("s1-1", &Went::Did, &open(), 2).unwrap();
        assert!(matches!(next, Ask::Move { ref name, .. } if name == "nod"));
        assert_eq!(turns.outcome("s1-2", &Went::Did, &open(), 3), None);
        for went in [Went::Cut, Went::Dropped, Went::Failed] {
            let mut turns = Turns::new();
            turns.request(&lean, &open(), &no, 0);
            turns.request(&look, &open(), &no, 0);
            assert_eq!(turns.outcome("s1-0", &went, &open(), 1), None, "{went:?}");
            assert_eq!(turns.waiting(), 0);
        }
        let mut turns = Turns::new();
        turns.request(&lean, &open(), &no, 0);
        turns.request(&look, &open(), &no, 0);
        let turn_to = req("a1", "f1", "attention", "body", "look");
        assert!(matches!(
            turns.request(&turn_to, &open(), &no, 1),
            Taken::Given(_)
        ));
        assert_eq!(turns.waiting(), 0, "a higher rank passes the plan over");
        // A lost outcome: the next move goes once the turn lapses.
        let mut turns = Turns::new();
        turns.request(&lean, &open(), &no, 0);
        turns.request(&look, &open(), &no, 0);
        assert_eq!(turns.poll(&open(), HOLDS_US - 1), None);
        assert!(turns.poll(&open(), HOLDS_US).is_some());
    }

    /// Safety and privacy hold the lamp's own acts; a talk answering a line
    /// goes only once it was called for the lamp; a request said again is
    /// taken once.
    #[test]
    fn safety_and_privacy_hold_and_nothing_else() {
        let nod = |id: &str, from: &str| req(id, id, from, "body", "nod");
        let talk = |id: &str| req(id, id, "thought", "talk", "say hi");
        assert_eq!(
            Turns::new().request(&nod("1", "thought"), &Gate::default(), &no, 0),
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
            Turns::new().request(&nod("3", "attention"), &asleep, &no, 0),
            Taken::Passed("held")
        );
        let shut = Gate {
            senses_open: Some(false),
            ..open()
        };
        assert_eq!(
            Turns::new().request(&talk("4"), &shut, &no, 0),
            Taken::Passed("shut")
        );
        assert!(matches!(
            Turns::new().request(&nod("5", "thought"), &shut, &no, 0),
            Taken::Given(_)
        ));
        let muted = Gate {
            world_holds: vec!["speak".into()],
            ..open()
        };
        assert_eq!(
            Turns::new().request(&talk("6"), &muted, &no, 0),
            Taken::Passed("world_holds")
        );
        let mut answering = talk("7");
        answering.action.answers = Some("line-7".into());
        assert_eq!(
            Turns::new().request(&answering, &open(), &no, 0),
            Taken::Passed("not_for_lamp")
        );
        assert!(matches!(
            Turns::new().request(&answering, &open(), &yes, 0),
            Taken::Given(_)
        ));
        let mut turns = Turns::new();
        assert!(matches!(
            turns.request(&nod("8", "thought"), &open(), &no, 0),
            Taken::Given(_)
        ));
        turns.outcome("8", &Went::Did, &open(), 1);
        assert_eq!(
            turns.request(&nod("8", "thought"), &open(), &no, 2),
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
        let mut turns = Turns::new();
        let mut moved = |n: u64, what: &str| match turns.request(
            &req(&format!("g{n}"), &format!("g{n}"), "thought", "body", what),
            &open(),
            &no,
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
            &no,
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
