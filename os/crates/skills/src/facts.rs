//! What is so now, out of the one picture (`world/state`), and not asked of its source a second time (the product owner, 31 December, #13331: "one single source of truth
//! for all programs").
//!
//! **For one build both are read.** The source still decides, and where the world says something else, one line in the
//! journal names the fact and nothing of what it was. Then the source's way goes.
//!
//! What must hold also while `pai-world` hangs isn't here: a stop, a hand on the body, and what is shut or muted, where "not known" counts as private.
use crate::clock;
use pai_bus::Bus;
use pai_msgs::{Level, Step, VoiceState, WorldState, WorldView};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The picture as `pai-world` said it last, while it is good.
pub fn world(bus: &Bus) -> Option<WorldView> {
    let told = bus.latest(WorldState::TOPIC).ok()??;
    let age_ms = clock::wall_ms().saturating_sub(told.header.at_unix_ms);
    (u128::from(age_ms) <= WorldState::LASTS.as_millis()).then(|| told.parse().ok())?
}

/// How many faces the eyes saw less than `lasts_us` before `now_us`, and none where they said nothing: an unknown desk is no empty one, though `people_in_view` is 0 for
/// both. The world keeps their last look for longer than a skill does.
pub fn faces(world: &WorldView, now_us: u64, lasts_us: u64) -> Option<usize> {
    let look = world.signals.as_ref()?.faces.as_ref()?;
    let is_good = now_us.saturating_sub(look.at_us) < lasts_us;
    is_good.then_some(look.it.faces.faces.len())
}

/// What the voice is at, whole and with when it said so, and none where it says nothing: that is another thing than resting.
pub fn voice(world: &WorldView) -> Option<&Step<VoiceState>> {
    world.signals.as_ref()?.steps.voice.last()
}

/// Whether a wake-up call that somebody set is due.
pub fn wakes(world: &WorldView) -> bool {
    let due = world.signals.as_ref().and_then(|now| now.due.as_ref());
    due.is_some_and(|notice| notice.wake)
}

/// Why the body can't move, by what `robot/health` said of it ([`crate::body_down`]); none where it can, or nobody says.
pub fn body_down(world: &WorldView) -> Option<String> {
    let unwell = &world.lamp.as_ref()?.unwell;
    let body = unwell.iter().find(|one| one.part == "body")?;
    // `pai-world`'s words for a part that `robot/health` lists as missing.
    if body.level == Level::Stale && body.says == "has never reported" {
        return Some(crate::BODY_NOT_STARTED.into());
    }
    crate::body_unwell(body.level, &body.says)
}

/// Since when the world has said something else than the source, by the fact, and whether that was told.
static APART: Mutex<BTreeMap<&str, (u64, bool)>> = Mutex::new(BTreeMap::new());

/// `source`, as before; and one line, once until both agree again, where the world's word for the same is another.
pub fn beside<T: PartialEq>(fact: &'static str, source: T, world: Option<T>) -> T {
    told_if_apart(fact, source, world, 0)
}

/// The same for what is asked all the time: only once it has stood apart for longer than the world takes to say itself anew, as it is always a moment behind.
pub fn beside_always<T: PartialEq>(fact: &'static str, source: T, world: Option<T>) -> T {
    told_if_apart(fact, source, world, WorldState::EVERY.as_micros())
}

fn told_if_apart<T: PartialEq>(
    fact: &'static str,
    source: T,
    world: Option<T>,
    least_us: u128,
) -> T {
    let apart = world.is_none_or(|world| world != source);
    let mut all = APART.lock().unwrap_or_else(|all| all.into_inner());
    if is_new(&mut all, fact, apart, least_us, pai_ipc::monotonic_us()) {
        eprintln!("pai-skills: world/state says something else than the source: {fact}");
    }
    source
}

/// Whether `fact` has now stood apart for `least_us`, for the first time since both last agreed.
fn is_new(
    all: &mut BTreeMap<&'static str, (u64, bool)>,
    fact: &'static str,
    apart: bool,
    least_us: u128,
    now_us: u64,
) -> bool {
    if !apart {
        all.remove(fact);
        return false;
    }
    let (since, told) = all.entry(fact).or_insert((now_us, false));
    let long = u128::from(now_us.saturating_sub(*since)) >= least_us;
    long && !std::mem::replace(told, long || *told)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::Health;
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
        assert_eq!(faces(&view(json!({})), 5, 2_000_000), None);
        let nobody = view(json!({"faces": {"at_us": 5, "faces": []}}));
        assert_eq!(faces(&nobody, 2_000_004, 2_000_000), Some(0));
        assert_eq!(faces(&nobody, 2_000_005, 2_000_000), None);
    }

    /// `pai-world` itself is told of the body, and the skill gives the same reason as from `robot/health`.
    #[test]
    fn the_body_is_down_for_the_same_reason() {
        let item = |level: &str, message: &str| json!([{"name": "voice", "level": "error", "message": "gone", "age_ms": 3}, {"name": "body", "level": level, "message": message, "age_ms": 9}]);
        for (items, missing, down) in [
            (json!([]), json!([]), false),
            (item("ok", ""), json!([]), false),
            (item("warn", "hot"), json!([]), false),
            (item("error", "stopped; down for 9 s"), json!([]), true),
            (item("error", "let go: give me a hand"), json!([]), true),
            (item("error", ""), json!([]), true),
            (item("stale", "quiet for 20 s"), json!([]), true),
            (json!([]), json!(["body"]), true),
        ] {
            let health =
                json!({"level": "error", "message": "x", "items": items, "missing": missing});
            let health: Health = serde_json::from_value(health).unwrap();
            let mut world = pai_world::World::new();
            world.health(&health, 5_000_000);
            let told = body_down(&world.view(5_100_000, false));
            assert_eq!(told, crate::body_down(Some(&health), None));
            assert_eq!(told.is_some(), down, "{told:?}");
        }
    }

    /// The voice says it on the bus and `pai-world` reads it: it is what it says, speaking also while it holds the rest of a line, and nothing once it is silent for 3 s.
    #[test]
    fn the_voice_is_at_what_it_says() {
        use pai_msgs::Voice;
        use pai_world::read::{Clock, Counts, Input, feed};
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let mut says = bus
            .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
            .unwrap();
        let (mut world, mut counts) = (pai_world::World::new(), Counts::default());
        let at = |view: &WorldView| voice(view).map(|step| step.it.with_what_it_holds());
        assert_eq!(at(&world.view(5, false)), None);
        for (n, (state, holds, is)) in (1..).zip([
            (Voice::Resting, false, Voice::Resting),
            (Voice::Listening, false, Voice::Listening),
            (Voice::Speaking, false, Voice::Speaking),
            (Voice::Listening, true, Voice::Speaking),
            (Voice::Thinking, false, Voice::Thinking),
        ]) {
            let now_us = n * 1_000_000;
            let state = VoiceState {
                holds,
                ..VoiceState::of(state)
            };
            says.publish_json(now_us, &state).unwrap();
            let message = bus.latest(VoiceState::TOPIC).unwrap().unwrap();
            let now_unix_ms = message.header.at_unix_ms;
            let clock = Clock {
                now_us,
                now_unix_ms,
            };
            feed(&mut world, Input::VoiceState, &message, clock, &mut counts);
            assert_eq!(at(&world.view(now_us, false)), Some(is));
        }
        assert_eq!(at(&world.view(5_000_000 + 3_000_001, false)), None);
    }

    #[test]
    fn it_is_told_once_and_not_while_the_world_is_on_its_way() {
        let every = WorldState::EVERY.as_micros();
        let us = every as u64;
        let mut all = BTreeMap::new();
        let mut at = |apart, at_us| is_new(&mut all, "the desk", apart, every, at_us);
        assert!(!at(true, 10) && !at(true, 9 + us) && at(true, 10 + us));
        assert!(!at(true, 9 * us) && !at(false, 10 * us));
        assert!(!at(true, 11 * us) && at(true, 13 * us));
        // One that is asked now and then is told at the first.
        let mut at = |apart, at_us| is_new(&mut all, "quiet hours", apart, 0, at_us);
        assert!(at(true, 5) && !at(true, 9 * us) && !at(false, 10 * us) && at(true, 11 * us));
    }
}
