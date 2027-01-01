//! What is so now, out of the one picture (`world/state`), and not asked of its source a second time (the product owner, 31 December, #13331: "one single source of truth
//! for all programs").
//!
//! **For one build both are read, and the source still decides.** The journal says of each fact whether the two are the same as it is first asked, each time they come
//! apart and are the same again, and once an hour how often each was asked and how often they were apart ([`each_hour`]): that nothing was said would prove nothing. It
//! names the fact and never what it was. Then the source's way goes.
//!
//! What must hold also while `pai-world` hangs isn't here: a stop, a hand on the body, the voice where its word ends an act, and what is shut or muted, where "not known"
//! counts as private. Nor is how many faces there are where something private is to be read aloud: that is a permission.
use crate::clock;
use pai_bus::Bus;
use pai_msgs::{Activity, Face, Level, WorldState, WorldView};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

/// Each fact that is held beside its source, by the name it has in the journal.
pub const DESK: &str = "the desk, in a rest";
pub const QUIET: &str = "the quiet hours";
// A line each, so that one can go without the others.
#[rustfmt::skip]
const ALL: &[&str] = &[
    DESK,
    QUIET,
];

/// The picture, and how old it is.
pub struct Now {
    pub view: WorldView,
    age_ms: u64,
}

/// The picture as `pai-world` said it last, while it is good.
pub fn world(bus: &Bus) -> Option<Now> {
    let told = bus.latest(WorldState::TOPIC).ok()??;
    let age_ms = clock::wall_ms().saturating_sub(told.header.at_unix_ms);
    let view =
        (u128::from(age_ms) <= WorldState::LASTS.as_millis()).then(|| told.parse().ok())??;
    Some(Now { view, age_ms })
}

/// How many faces the eyes saw less than `lasts_us` before `now_us`, and none where they said nothing: an unknown desk is no empty one, though `people_in_view` is 0 for
/// both. The world keeps their last look for longer than a skill does.
pub fn faces(world: &WorldView, now_us: u64, lasts_us: u64) -> Option<usize> {
    let look = world.signals.as_ref()?.faces.as_ref()?;
    let is_good = now_us.saturating_sub(look.at_us) < lasts_us;
    is_good.then_some(look.it.faces.faces.len())
}

/// How many of `faces` show somebody by the eyes' own bar: the world leaves out what is a face to nobody (contract 0.247), and `humans/faces/tracked` has it still.
/// So where only such a one is seen, the desk is empty once the source's way is gone, and it was "somebody" before: that is on purpose. The other way round the world
/// keeps somebody it knew a look before, though their face gets unsure: there the two are apart for a look or two.
pub fn who_is_there(faces: &[Face]) -> usize {
    faces.iter().filter(|face| face.shows_someone()).count()
}

/// Whether a wake-up call that somebody set is due.
pub fn wakes(world: &WorldView) -> bool {
    let due = world.signals.as_ref().and_then(|now| now.due.as_ref());
    due.is_some_and(|notice| notice.wake)
}

/// Why the body can't move, by what `robot/health` said of it ([`crate::body_down`]), and `Some(None)` where it can. None where the world has no word of the health
/// itself, as when it has only just begun: that says nothing of the body.
pub fn body_down(world: &WorldView) -> Option<Option<String>> {
    let lamp = world.lamp.as_ref()?;
    lamp.health.as_ref()?;
    let Some(body) = lamp.unwell.iter().find(|one| one.part == "body") else {
        return Some(None);
    };
    // `pai-world`'s words for a part that `robot/health` lists as missing.
    if body.level == Level::Stale && body.says == "has never reported" {
        return Some(Some(crate::BODY_NOT_STARTED.into()));
    }
    Some(crate::body_unwell(body.level, &body.says))
}

/// What a picture says of whoever is at the desk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AtTheDesk {
    /// What they are doing, and whether the eyes know this sitting well enough to tell "leaning in" from how they sit.
    pub doing: Option<(Activity, bool)>,
    /// When somebody last stood up and left.
    pub stood_up_us: Option<u64>,
}

/// Of `world`, a `world/state` as it came: whether a skill's run was noticed hangs on it ([`crate::Engine`]), and nothing where it can't be read.
pub fn at_the_desk(world: &Value) -> AtTheDesk {
    let signals = &world["signals"];
    let doing = serde_json::from_value::<Activity>(signals["desk"]["state"].clone()).ok();
    AtTheDesk {
        doing: doing.map(|state| (state, signals["desk"]["baseline"] == true)),
        stood_up_us: signals["stood_up"]["at_us"].as_u64(),
    }
}

/// The parts this lamp has none of, as [`crate::parts_lacked`] has them of `robot/health`. Only `pai-air` ever says that, so the air is all the world has of it. None
/// where it has no reading and nobody has said that there is no sensor: then it doesn't know.
pub fn parts_lacked(world: &WorldView) -> Option<BTreeSet<String>> {
    let no_sensor = world.air_unavailable == Some(pai_msgs::AirUnavailable::SensorNotFitted);
    (no_sensor || world.air.is_some())
        .then(|| no_sensor.then(|| "air".to_owned()).into_iter().collect())
}

/// When somebody last asked for the most light there is, on the wall clock.
pub fn most_light_ms(world: &WorldView) -> Option<u64> {
    world.signals.as_ref()?.now.most_light_asked_ms
}

/// How one fact has stood beside its source since the start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Beside {
    asked: u64,
    apart: u64,
    /// There was no `world/state` to ask.
    alone: u64,
    /// Since when the two are apart.
    since_us: Option<u64>,
}

impl Beside {
    /// The two were asked at `now_us`: `same` as each other, or there was no world. What the journal is to say of it.
    fn asked(&mut self, same: Option<bool>, age_ms: u64, now_us: u64) -> Option<String> {
        let first = self.asked == self.alone;
        self.asked += 1;
        match same {
            None => {
                self.alone += 1;
                None
            }
            Some(true) => match self.since_us.take() {
                Some(since) => Some(format!(
                    "the same again after {} ms",
                    now_us.saturating_sub(since) / 1_000
                )),
                None => first.then(|| "the same".into()),
            },
            Some(false) => {
                self.apart += 1;
                let begins = self.since_us.is_none();
                self.since_us.get_or_insert(now_us);
                begins.then(|| format!("not the same, by a world/state {age_ms} ms old"))
            }
        }
    }
}

static BESIDE: Mutex<BTreeMap<&str, Beside>> = Mutex::new(BTreeMap::new());

/// `source`, as before, held against what `told` finds in the world.
pub fn beside<T: PartialEq>(
    fact: &'static str,
    source: T,
    world: Option<&Now>,
    told: impl FnOnce(&WorldView) -> T,
) -> T {
    let same = world.map(|world| told(&world.view) == source);
    let mut all = BESIDE.lock().unwrap_or_else(|all| all.into_inner());
    let age_ms = world.map_or(0, |world| world.age_ms);
    let says = (all.entry(fact).or_default()).asked(same, age_ms, pai_ipc::monotonic_us());
    if let Some(says) = says {
        eprintln!("pai-skills: world/state beside the source: {fact}: {says}");
    }
    source
}

/// A fact by the world, which alone decides. Its source is asked only while the world says nothing: then somebody's wake-up call is still what
/// it is. Not for what ends an act or what one is built on: by the world a word that has just changed is a moment late.
pub fn by_world<T>(
    bus: &Bus,
    told: impl FnOnce(&WorldView) -> T,
    its_source: impl FnOnce() -> T,
) -> T {
    match world(bus) {
        Some(now) => told(&now.view),
        None => its_source(),
    }
}

const HOUR_US: u64 = 3_600_000_000;

/// Says once an hour how each fact has stood since the start, one that was never asked too. `told_us` is when it last did.
pub fn each_hour(told_us: &mut u64) {
    let now_us = pai_ipc::monotonic_us();
    if now_us.saturating_sub(*told_us) >= HOUR_US {
        *told_us = now_us;
        let all = BESIDE.lock().unwrap_or_else(|all| all.into_inner());
        eprintln!(
            "pai-skills: world/state beside the source, since the start: {}",
            in_words(&all)
        );
    }
}

fn in_words(all: &BTreeMap<&str, Beside>) -> String {
    let one = |fact: &&str| match all.get(fact) {
        None => format!("{fact}: never asked"),
        Some(one) => format!(
            "{fact}: asked {}, not the same {}, no world/state {}",
            one.asked, one.apart, one.alone
        ),
    };
    ALL.iter().map(one).collect::<Vec<_>>().join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::Health;
    use serde_json::json;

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
            assert_eq!(told, Some(crate::body_down(Some(&health), None)));
            assert_eq!(told.flatten().is_some(), down);
        }
        // Nobody has said how the lamp is: a picture that has only just begun.
        assert_eq!(body_down(&pai_world::World::new().view(5, false)), None);
    }

    /// `pai-world` itself is told of a lamp with no air sensor, of one that has it, and of one where nobody knows yet.
    #[test]
    fn it_lacks_the_same_parts() {
        let health = |message: &str| -> Health {
            let items = json!([{"name": "air", "level": "ok", "message": message, "age_ms": 9}]);
            serde_json::from_value(
                json!({"level": "ok", "message": "", "items": items, "missing": []}),
            )
            .unwrap()
        };
        let none = health("not fitted: no air sensor has answered since start");
        let mut world = pai_world::World::new();
        let told = |world: &mut pai_world::World| parts_lacked(&world.view(5_100_000, false));
        assert_eq!(told(&mut world), None);
        world.health(&health(""), 5_000_000);
        assert_eq!(
            told(&mut world),
            None,
            "no reading yet, and nobody says that there is none"
        );
        world.health(&none, 5_000_000);
        assert_eq!(told(&mut world), Some(crate::parts_lacked(&none)));
        assert!(told(&mut world).unwrap().contains("air"));
    }

    /// The world says that nobody is to be woken, and the source that somebody is: the world's word counts as long as it speaks, and three seconds after its last
    /// one the source is asked again.
    #[test]
    fn the_world_decides_and_its_source_only_while_it_is_silent() {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let is = || by_world(&bus, wakes, || true);
        assert!(is(), "no world yet");
        let mut says = bus
            .publisher_declared(
                WorldState::TOPIC,
                &WorldState::declaration(),
                WorldState::SOURCE,
            )
            .unwrap();
        says.publish_json(1, &view(json!({}))).unwrap();
        assert!(!is());
        std::thread::sleep(WorldState::LASTS + std::time::Duration::from_millis(50));
        assert!(is(), "the world has fallen silent");
    }

    /// A far, unsure face shows nobody to the eyes' own bar: the world hasn't got it, and the source is held against the world without it.
    #[test]
    fn a_face_that_shows_nobody_is_no_difference() {
        use pai_msgs::{Faces, FacesAged};
        for (confidence, ymax, there) in [(0.9, 0.45, 1), (0.9, 0.44, 1), (0.3, 0.44, 0)] {
            let said = json!({"faces": [{"id": "f-1", "confidence": confidence, "xmin": 0.4, "ymin": 0.4, "xmax": 0.44, "ymax": ymax, "facing": false}]});
            let look: FacesAged = serde_json::from_value(said).unwrap();
            let Faces { faces: all } = &look.faces;
            assert_eq!((all.len(), who_is_there(all)), (1, there));
            let mut world = pai_world::World::new();
            world.look(look, 1_000_000);
            assert_eq!(
                faces(&world.view(1_000_100, false), 1_000_100, 2_000_000),
                Some(there)
            );
        }
    }

    /// That the two are the same is said as it is first asked, and each time they come apart and together again; without a world nothing is known.
    #[test]
    fn the_journal_says_that_they_are_the_same_too() {
        let mut desk = Beside::default();
        assert_eq!(desk.asked(None, 0, 1_000), None);
        assert_eq!(desk.asked(Some(true), 3, 2_000).unwrap(), "the same");
        assert_eq!(desk.asked(Some(true), 3, 3_000), None);
        let says = desk.asked(Some(false), 40, 4_000);
        assert_eq!(says.unwrap(), "not the same, by a world/state 40 ms old");
        assert_eq!(desk.asked(Some(false), 60, 24_000), None);
        let says = desk.asked(Some(true), 5, 104_000);
        assert_eq!(says.unwrap(), "the same again after 100 ms");
        let all = BTreeMap::from([(DESK, desk)]);
        let words = in_words(&all);
        for one in [
            "the desk, in a rest: asked 6, not the same 2, no world/state 1",
            "the quiet hours: never asked",
        ] {
            assert!(words.contains(one), "{words}");
        }
    }
}
