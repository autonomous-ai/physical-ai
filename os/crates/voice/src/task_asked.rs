//! Whose the work handed over is, and that work a person stopped is no news.
//!
//! The stop itself is the talk's (`stop_agent_task`, `pai-mind`), asked of
//! `tasks/stop` by `pai-act`.
use serde_json::Value;
use std::{collections::VecDeque, sync::Mutex};

/// The reason, or code, a task the person stopped ends with (pai-tasks).
pub const STOPPED_BY_PERSON: &str = "stopped_by_person";

/// The work this voice started, each by its store and id, with the memory
/// id of the person whose yes started it (`agent_tasks::Asker::person`:
/// the lamp's owner, heard), or none (#8995), and what they asked for, as
/// "<agent>: <task>", with the request they asked it in (#10672,
/// [`asked_by`]).
// ponytail: memory only, the last HANDED_BY_MOST; work started before a
// restart, or from elsewhere, is nobody's. Keep it on disk if that matters.
type HandedBy = (String, u64, Option<String>, (String, u64));
static HANDED_BY: Mutex<VecDeque<HandedBy>> = Mutex::new(VecDeque::new());
const HANDED_BY_MOST: usize = 64;

/// Work `id` of `store` was started on `person`'s yes (none: not the
/// owner's, or not heard), asking for `asked` in the request `asked_in`.
pub(crate) fn keep_handed_by(
    store: &str,
    id: u64,
    person: Option<&str>,
    (asked, asked_in): (&str, u64),
) {
    if let Ok(mut all) = HANDED_BY.lock() {
        all.retain(|(kept, kept_id, _, _)| !(kept == store && *kept_id == id));
        if all.len() >= HANDED_BY_MOST {
            all.pop_front();
        }
        all.push_back((
            store.to_owned(),
            id,
            person.map(str::to_owned),
            (asked.to_owned(), asked_in),
        ));
    }
}

/// What `person` asked for in work `id` of `store`, and the request they
/// asked it in, when it was started on their own yes (#10672).
pub(crate) fn asked_by(store: &str, id: u64, person: &str) -> Option<(String, u64)> {
    HANDED_BY.lock().ok().and_then(|all| {
        all.iter()
            .find(|(kept, kept_id, by, _)| {
                kept == store && *kept_id == id && by.as_deref() == Some(person)
            })
            .map(|(_, _, _, asked)| asked.clone())
    })
}

/// Whether `value` says it ended for [`STOPPED_BY_PERSON`]: its `code` or
/// `reason`, or the end's words.
pub(crate) fn says_stopped_by_person(value: &Value) -> bool {
    ["code", "reason", "answer"]
        .iter()
        .any(|key| value[*key].as_str().map(str::trim) == Some(STOPPED_BY_PERSON))
}
