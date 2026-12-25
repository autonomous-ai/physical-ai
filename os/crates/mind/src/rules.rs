//! The mind's side of the twelve rules that stay in code (`docs/brain-v3-rules-in-code.md`).
//!
//! Each rule is owned by another program: the voice, the gate, the body, `pai-actions`, the
//! actors that act in a person's name. The mind must never be the way round one, whatever the
//! model writes. So these are checked here in code, before any ask, never in the prompt:
//!
//! - **A stop ends the acts too** (R1, R4, R5). When the answer is cut (the voice stops reading
//!   it: a person talked over the lamp, said "stop", or put a hand on its head) or a newer line
//!   comes, no act the model asked is asked of its actor any more: no nod after a stop.
//! - **The gate's hold** (R5's motion, R9, `gate/hold` as the world view carries it in `hold[]`).
//!   Each act is asked of `GateHold::holds` as a person's (`ActFor::Person`), never weighed here
//!   by scope: every act the mind calls in answer to a line is the person's, whatever its output,
//!   and contract 0.9 and 0.10 say no scope, `all` included, holds what a person asked. A person's
//!   turn is never held in part, so the lamp never answers and then won't do what it said. The
//!   body and the voice keep their own reflexes (a hand on the head) whatever the mind asks.
//! - **Only the lamp's own settings reach the model** (R11, R12). Of the settings' catalogs,
//!   the model is given only the lamp's volume, its light and the six timer and reminder
//!   functions. Those go through `pai-act` to their part; the voice's volume keeps the night's limits. Anything else
//!   offered there (a send, a forget, a rename, an install) is neither given
//!   nor asked: an act in a person's name needs that person's own yes at its tool, and a new one
//!   reaches the mind only by a change to this list.
//! - **A task for an agent waits for its person's yes** (R12, rows 33, 135 and 155). The one act
//!   in a person's name the mind has, in `tasks.rs`, not through `pai-actions`: its
//!   `start_agent_task` only prepares the work; `confirm_agent_task` starts it only on a later
//!   line, within 120 s, with no check of who said it (as today's voice, contract 0.6), and is
//!   offered to the model only while such a yes could count. A plain no drops it.
//!
//! The rest of the twelve are out of the mind's reach by how it is built: it plays no sound and
//! holds no speaker permit (R2, R3), opens no camera or microphone (R6 to R8), and asks the body
//! only for named moves, which the body bounds (R10).
use pai_msgs::{ActFor, GateHold, Output};
use serde_json::Value;

/// Why an act the model asked was not asked of its actor, as the model is told it.
pub mod why {
    /// The answer was cut: the person stopped it.
    pub const CUT: &str = "cut";
    /// A newer line came.
    pub const SUPERSEDED: &str = "superseded";
    /// The gate holds the act's scope.
    pub const HELD: &str = "held";
}

/// The timer and reminder functions `pai-schedule` offers (`pai_schedule::tools::NAMES`).
pub const SCHEDULE: [&str; 6] = [
    "set_timer",
    "set_reminder",
    "repeat_reminder",
    "list_reminders",
    "cancel_reminder",
    "snooze_reminder",
];

/// Whether a function may be given to the model: the lamp's own settings and light, and its timers
/// and reminders.
pub fn lamps_own(name: &str) -> bool {
    name == crate::acts::SET_SETTING
        || pai_msgs::is_their_face(name)
        || name == pai_light::jobs::LIGHT
        || SCHEDULE.contains(&name)
        // Moving one of the lamp's own reminders to another time: pai-schedule's seventh
        // function (`tools::MOVE`), as Schedule keeps the night's limits for it too.
        || name == "move_reminder"
}

/// The settings on offer that the model may be given.
pub fn settings(offered: &[Value]) -> Vec<Value> {
    offered
        .iter()
        .filter(|setting| setting["name"].as_str().is_some_and(lamps_own))
        .cloned()
        .collect()
}

/// The output a call of this function uses, if one the gate names: the body's moves, the light.
pub fn output(function: &str) -> Option<Output> {
    match function {
        crate::acts::ACT | crate::acts::LOOK | crate::acts::SET_POSE => Some(Output::Move),
        pai_light::jobs::LIGHT => Some(Output::Light),
        _ => None,
    }
}

/// The scopes the world view says are held (`hold[]`, each `{scope, why}`).
pub fn held(world: Option<&Value>) -> Vec<String> {
    world
        .and_then(|world| world["hold"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|hold| hold["scope"].as_str().map(str::to_owned))
        .collect()
}

/// The gate's hold as the world view carries it: its scopes, and the first one's why.
pub fn hold(world: Option<&Value>) -> GateHold {
    let why = world
        .and_then(|world| world["hold"].as_array())
        .and_then(|holds| holds.iter().find_map(|hold| hold["why"].as_str()))
        .map(str::to_owned);
    GateHold {
        scopes: held(world),
        why,
    }
}

/// Whether a call of this function, in a person's turn, is held now: as `GateHold::holds` says of
/// a person's act on its output. No scope holds one (contract 0.9), so this is the gate's own
/// answer, never the mind's reading of the scopes.
pub fn is_held(function: &str, hold: &GateHold) -> bool {
    output(function).is_some_and(|output| hold.holds(ActFor::Person, output))
}
