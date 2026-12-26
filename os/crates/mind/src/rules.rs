//! The mind's side of the twelve rules that stay in code (`docs/brain-v3-rules-in-code.md`).
//!
//! Each rule is owned by another program: the voice, the gate, the body, `pai-actions`, the
//! actors that act in a person's name. The mind must never be the way round one, whatever the
//! model writes. So these are checked here in code, before any ask, never in the prompt:
//!
//! - **A stop ends the acts too** (R1, R4, R5). When the answer is cut (the voice stops reading
//!   it: a person talked over the lamp, said "stop", or put a hand on its head) or a newer line
//!   comes, no act the model asked is asked of its actor any more: no nod after a stop.
//! - **No hold is read here** (`gate/hold`, R5, R9). Every act the mind calls in answer to a line is
//!   that person's, whatever its output, and no scope holds what a person asked (contract 0.9 and
//!   0.10). What the lamp says or does by itself is weighed by the part that begins it.
//! - **Only the lamp's own settings reach the model** (R11, R12). Of the settings' catalogs,
//!   the model is given only the lamp's volume, its light and the six timer and reminder
//!   functions. Those go through `pai-act` to their part; the voice's volume keeps the night's limits. Anything else
//!   offered there (a send, a forget, a rename, an install) is neither given
//!   nor asked: an act in a person's name needs that person's own yes at its tool, and a new one
//!   reaches the mind only by a change to this list.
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
        // Moving one of the lamp's own reminders to another time, and how long a timer still
        // runs: pai-schedule's seventh and eighth functions, as Schedule keeps the night's limits for them too.
        || [pai_schedule::tools::MOVE, pai_schedule::tools::CHANGE_TIMER].contains(&name)
}

/// The settings on offer that the model may be given.
pub fn settings(offered: &[Value]) -> Vec<Value> {
    offered
        .iter()
        .filter(|setting| setting["name"].as_str().is_some_and(lamps_own))
        .cloned()
        .collect()
}
