//! Brain v3's one picture: the engine keeps the newest `world/state` it is
//! given, beside the senses it still reads itself.
use pai_expression::{Catalogue, Engine, Input};
use pai_msgs::{ClockStamp, WorldView};

const CLOCK: &str = "world-test-boot";

fn view(people: u8, seq: u64) -> WorldView {
    serde_json::from_value(serde_json::json!({
        "people_in_view": people, "known_in_view": 0, "facing_lamp": people,
        "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
        "lamp_last_spoke_ms_ago": null, "lamp_last_spoke_kind": null,
        "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
        "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
        "at_ms": seq, "seq": seq
    }))
    .unwrap()
}

#[test]
fn the_engine_keeps_the_newest_world_view() {
    let catalogue = Catalogue::from_json(include_str!("../../rest-behaviours.json")).unwrap();
    let mut engine = Engine::new(catalogue, true, CLOCK).unwrap();
    assert!(engine.world().is_none());
    for (at_us, people, seq) in [(1_000, 1, 1), (2_000, 2, 2)] {
        let input = Input::World {
            stamp: ClockStamp {
                clock_id: CLOCK.into(),
                at_us,
                sequence: seq,
            },
            value: Box::new(view(people, seq)),
        };
        assert_eq!(input.topic(), "world/state");
        engine.ingest(at_us, input).unwrap();
    }
    let (at, seen) = engine.world().unwrap();
    assert_eq!((at, seen.state.people_in_view), (2_000, 2));
}
