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
//!   An act whose scope is held is not asked: `move` holds the body's moves, `light` the light's
//!   settings, `all` every act. The gate's `own` (the lamp's own acts while it sleeps) never
//!   holds a person's line, which is the only cause the mind acts on.
//! - **Only the lamp's own settings reach the model** (R11, R12). Of `pai-actions`' catalog,
//!   the model is given only the lamp's volume, its light and the six timer and reminder
//!   functions. Those go through `pai-actions`, which keeps the night's limits. Anything else
//!   offered there (a send, a task for an agent, a forget, a rename, an install) is neither given
//!   nor asked: an act in a person's name needs that person's own yes at its tool, and a new one
//!   reaches the mind only by a change to this list.
//! - **A task for an agent waits for its person's yes** (R12, rows 33, 135 and 155). The one act
//!   in a person's name the mind has, in `tasks.rs`, not through `pai-actions`: its
//!   `start_agent_task` only prepares the work; `confirm_agent_task` starts it only on a later
//!   line, within 120 s, never on a placed person's yes other than the placed person who asked,
//!   and is offered to the model only while such a yes could count. A plain no drops it.
//!
//! The rest of the twelve are out of the mind's reach by how it is built: it plays no sound and
//! holds no speaker permit (R2, R3), opens no camera or microphone (R6 to R8), and asks the body
//! only for named moves, which the body bounds (R10).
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

/// The scope that holds every act.
pub const ALL: &str = "all";

/// The timer and reminder functions `pai-actions` offers (`actions/src/schedule.rs`, `NAMES`).
pub const SCHEDULE: [&str; 6] = [
    "set_timer",
    "set_reminder",
    "repeat_reminder",
    "list_reminders",
    "cancel_reminder",
    "snooze_reminder",
];

/// Whether a function `pai-actions` offers may be given to the model: the lamp's own volume and
/// light, and its timers and reminders.
pub fn lamps_own(name: &str) -> bool {
    name.starts_with("volume_") || name.starts_with("light_") || SCHEDULE.contains(&name)
}

/// The settings on offer that the model may be given.
pub fn settings(offered: &[Value]) -> Vec<Value> {
    offered
        .iter()
        .filter(|setting| setting["name"].as_str().is_some_and(lamps_own))
        .cloned()
        .collect()
}

/// The gate's scope a call of this function falls under, if any.
pub fn scope(function: &str) -> Option<&'static str> {
    match function {
        "move" => Some("move"),
        name if name.starts_with("light_") => Some("light"),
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

/// Whether a call of this function is held now.
pub fn is_held(function: &str, held: &[String]) -> bool {
    let own = scope(function);
    held.iter()
        .any(|scope| scope == ALL || own == Some(scope.as_str()))
}
