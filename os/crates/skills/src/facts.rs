//! What is so now, out of the one picture (`world/state`), and not asked of its source a second time (the product owner, 31 December, #13331: "one single source of truth
//! for all programs").
//!
//! **For one build both are read.** The source still decides, and where the world says something else for longer than it takes to say itself anew, one line in the
//! journal names the fact and nothing of what it was. Then the source's way goes.
//!
//! What must hold also while `pai-world` hangs isn't here: a stop, a hand on the body, and what is shut or muted, where "not known" counts as private.
use crate::clock;
use pai_bus::Bus;
use pai_msgs::{WorldState, WorldView};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The picture as `pai-world` said it last, while it is good.
pub fn world(bus: &Bus) -> Option<WorldView> {
    let told = bus.latest(WorldState::TOPIC).ok()??;
    let age_ms = clock::wall_ms().saturating_sub(told.header.at_unix_ms);
    (u128::from(age_ms) <= WorldState::LASTS.as_millis()).then(|| told.parse().ok())?
}

/// How many faces the eyes saw within `lasts_ms` before `now_us`, and none where they said nothing: an unknown desk is no empty one, though `people_in_view` is 0 for
/// both. The world keeps their last look for longer than a skill does.
pub fn faces(world: &WorldView, now_us: u64, lasts_ms: u64) -> Option<usize> {
    let look = world.signals.as_ref()?.faces.as_ref()?;
    let is_good = now_us.saturating_sub(look.at_us) < lasts_ms * 1_000;
    is_good.then(|| look.it.faces.faces.len())
}

/// Whether a wake-up call that somebody set is due.
pub fn wakes(world: &WorldView) -> bool {
    let due = world.signals.as_ref().and_then(|now| now.due.as_ref());
    due.is_some_and(|notice| notice.wake)
}

/// Since when the world has said something else than the source, by the fact, and whether that was told.
static APART: Mutex<BTreeMap<&str, (u64, bool)>> = Mutex::new(BTreeMap::new());

/// `source`, as before; and one line where the world's word for the same is another.
pub fn beside<T: PartialEq>(fact: &'static str, source: T, world: Option<T>) -> T {
    let apart = world.is_none_or(|world| world != source);
    let mut all = APART.lock().unwrap_or_else(|all| all.into_inner());
    if is_new(&mut all, fact, apart, pai_ipc::monotonic_us()) {
        eprintln!("pai-skills: world/state says something else than the source: {fact}");
    }
    source
}

/// Whether `fact` has now stood apart for longer than the world takes to say itself anew, for the first time since both last agreed.
fn is_new(
    all: &mut BTreeMap<&'static str, (u64, bool)>,
    fact: &'static str,
    apart: bool,
    now_us: u64,
) -> bool {
    if !apart {
        all.remove(fact);
        return false;
    }
    let (since, told) = all.entry(fact).or_insert((now_us, false));
    let long = u128::from(now_us.saturating_sub(*since)) > WorldState::EVERY.as_micros();
    long && !std::mem::replace(told, long || *told)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn view(signals: Value) -> WorldView {
        serde_json::from_value(json!({"people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
            "conversation_open": false, "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
            "at_ms": 1, "seq": 1, "signals": signals}))
        .unwrap()
    }

    /// The eyes see nobody, or say nothing: both are 0 `people_in_view`, and only the first is an empty desk.
    #[test]
    fn an_unknown_desk_is_no_empty_one() {
        assert_eq!(faces(&view(json!({})), 5, 2_000), None);
        let nobody = view(json!({"faces": {"at_us": 5, "faces": []}}));
        assert_eq!(faces(&nobody, 2_000_004, 2_000), Some(0));
        assert_eq!(faces(&nobody, 2_000_005, 2_000), None);
    }

    #[test]
    fn it_is_told_once_and_not_while_the_world_is_on_its_way() {
        let every = WorldState::EVERY.as_micros() as u64;
        let mut all = BTreeMap::new();
        let mut at = |apart, us| is_new(&mut all, "faces", apart, us);
        assert!(!at(true, 10) && !at(true, 10 + every) && at(true, 11 + every));
        assert!(!at(true, 9 * every) && !at(false, 10 * every));
        assert!(!at(true, 11 * every) && at(true, 13 * every));
    }
}
