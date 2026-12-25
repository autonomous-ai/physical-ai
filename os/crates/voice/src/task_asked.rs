//! That work a person stopped is no news.
//!
//! The stop itself is the talk's (`stop_agent_task`, `pai-mind`), asked of
//! `tasks/stop` by `pai-act`.
use serde_json::Value;

/// The reason, or code, a task the person stopped ends with (pai-tasks).
pub const STOPPED_BY_PERSON: &str = "stopped_by_person";

/// Whether `value` says it ended for [`STOPPED_BY_PERSON`]: its `code` or
/// `reason`, or the end's words.
pub(crate) fn says_stopped_by_person(value: &Value) -> bool {
    ["code", "reason", "answer"]
        .iter()
        .any(|key| value[*key].as_str().map(str::trim) == Some(STOPPED_BY_PERSON))
}
