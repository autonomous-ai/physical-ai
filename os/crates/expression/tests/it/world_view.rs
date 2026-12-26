//! Brain v3's one picture: the engine keeps the newest `world/state` it is
//! given, and every sense comes to it out of that (`world_in.rs`).
use pai_expression::world_in::WorldIn;
use pai_expression::{Catalogue, Engine, Input};
use pai_msgs::{ClockStamp, WorldView};
use serde_json::{Value, json};

const CLOCK: &str = "world-test-boot";

pub(crate) fn view(people: u8, seq: u64) -> WorldView {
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

/// The room comes to the engine out of the world view, as the voice's own
/// word for it did, and the view with it.
#[test]
fn the_room_is_an_input_out_of_the_world_view() {
    let stamp = ClockStamp {
        clock_id: CLOCK.into(),
        at_us: 1_000,
        sequence: 7,
    };
    let mut seen = view(1, 1);
    seen.state.room = pai_msgs::Room::Busy;
    let inputs = WorldIn::default().inputs(stamp.clone(), seen.clone());
    assert_eq!(
        inputs,
        [
            Input::Room {
                stamp: stamp.clone(),
                value: pai_msgs::RoomState {
                    state: pai_msgs::Room::Busy,
                    another_voice: None,
                },
            },
            Input::World {
                stamp,
                value: Box::new(seen),
            },
        ]
    );
}

/// The kinds of input the picture with `signals` in it gives, but the room and
/// the picture itself, which each gives.
fn given(world: &mut WorldIn, at_us: u64, signals: Value) -> Vec<Input> {
    let mut seen = view(1, at_us);
    seen.signals = Some(serde_json::from_value(signals).unwrap());
    seen.check().unwrap();
    let stamp = ClockStamp {
        clock_id: CLOCK.into(),
        at_us,
        sequence: at_us,
    };
    let mut inputs = world.inputs(stamp, seen);
    assert!(matches!(inputs.remove(0), Input::Room { .. }));
    assert!(matches!(inputs.pop(), Some(Input::World { .. })));
    for input in &inputs {
        input.check().unwrap();
        assert_eq!(input.stamp().at_us, at_us);
    }
    inputs
}

/// `pai-world` keeps what happened in the picture until the next and says the
/// picture at every change: each is given once.
#[test]
fn what_happened_is_given_once_however_often_the_picture_is_said() {
    let mut world = WorldIn::default();
    assert!(given(&mut world, 1_000_000, json!({})).is_empty());
    let happened = json!({
        "faces": { "at_us": 1_900_000, "faces": [], "age_ms": 80 },
        "name": { "began_us": 1_200_000, "at_us": 1_900_000, "sure_percent": 96 },
        "sudden": { "at_us": 1_900_000, "peak_db": -20.0, "floor_db": -50.0,
                    "loud_ms": 40, "short": true, "ago_ms": 60 },
        "own_light": { "on": true, "colour": "warm", "level": 3 },
        "turn": { "line": "l1", "state": "ended", "since_us": 1_900_000, "words": true },
    });
    let first = given(&mut world, 2_000_000, happened.clone());
    let topics: Vec<_> = first.iter().map(Input::topic).collect();
    assert_eq!(
        topics,
        [
            "humans/faces/tracked",
            "light/command",
            "name/heard",
            "ears/sudden",
            "hearing/turn"
        ]
    );
    let Input::Name { value, .. } = &first[2] else {
        panic!("the name");
    };
    // It began 700 ms before it was said, and is stamped as the picture was.
    assert_eq!(value.ago_ms, 700);
    assert!(given(&mut world, 2_100_000, happened).is_empty());
}

/// What the first picture holds happened before this program began, and wakes
/// nothing; the eyes' look and the person's light hold still. A hearing is the
/// lamp's name once, at the moment it is sure.
#[test]
fn what_happened_before_the_first_picture_is_over_and_each_hearing_is_its_name_once() {
    let mut world = WorldIn::default();
    let old = json!({
        "faces": { "at_us": 900_000, "faces": [] },
        "name": { "began_us": 200_000, "at_us": 900_000, "sure_percent": 96 },
        "own_light": { "on": true, "colour": "warm", "level": 3 },
        "turn": { "line": "l1", "state": "ended", "since_us": 900_000 },
    });
    let topics: Vec<_> = given(&mut world, 1_000_000, old)
        .iter()
        .map(Input::topic)
        .collect();
    assert_eq!(topics, ["humans/faces/tracked", "light/command"]);
    let mut hearing = |at_us: u64, which: u64, sure: u8, rising: bool| {
        let name = json!({ "hearing": which, "began_us": 1_900_000, "at_us": at_us, "sure_percent": sure, "rising": rising });
        given(&mut world, at_us, json!({ "name": name })).len()
    };
    // The last word of the third never comes: pai-name began again, and the next is a call too.
    let told = [
        (2_000_000, 1, 62, true, 0),
        (2_080_000, 1, 91, true, 1),
        (2_160_000, 1, 97, true, 0),
        (2_900_000, 1, 97, false, 0),
        (4_000_000, 2, 80, false, 0),
        (5_000_000, 3, 95, true, 1),
        (6_000_000, 4, 70, true, 0),
        (6_080_000, 4, 92, true, 1),
    ];
    for (at_us, which, sure, rising, calls) in told {
        assert_eq!(hearing(at_us, which, sure, rising), calls, "{at_us}");
    }
}

/// A line being said and the voice's mute go on: given with every picture, and
/// again from the same one, never at an earlier time than before. The mute and
/// the hands only where they are asked for.
#[test]
fn what_goes_on_is_given_for_as_long_as_the_picture_has_it() {
    let mut world = WorldIn::default();
    let goes_on = json!({
        "turn": { "line": "l1", "state": "speaking", "since_us": 900_000 },
        "mute": { "muted": true, "reason": "sleep" },
    });
    for at_us in [1_000_000, 1_100_000] {
        let inputs = given(&mut world, at_us, goes_on.clone());
        assert!(matches!(&inputs[..], [Input::Turn { .. }]), "{inputs:?}");
    }
    let mut seen = view(1, 1);
    seen.signals = Some(serde_json::from_value(goes_on).unwrap());
    let stamp = |at_us| ClockStamp {
        clock_id: CLOCK.into(),
        at_us,
        sequence: at_us,
    };
    (world.head, world.mute) = (true, true);
    let again = world.going_on(stamp(1_300_000), &seen);
    assert!(
        matches!(
            &again[..],
            [
                Input::Turn { .. },
                Input::Held { .. },
                Input::VoiceMute { .. }
            ]
        ),
        "{again:?}"
    );
    // A picture that was on its way meanwhile.
    let late = world.going_on(stamp(1_290_000), &seen);
    assert!(late.iter().all(|input| input.stamp().at_us == 1_300_000));
}

/// A hand that strokes the head has no time any more, so it isn't among the held (`WorldSignals::held`): it is on the
/// head all the same, and the lamp leans into it until the pet ends.
#[test]
fn a_hand_that_pets_the_head_is_on_it_until_the_pet_ends() {
    let hands = |signals: Value| {
        let mut seen = view(1, 1);
        seen.signals = Some(serde_json::from_value(signals).unwrap());
        let mut world = WorldIn::default();
        world.head = true;
        let stamp = ClockStamp {
            clock_id: CLOCK.into(),
            at_us: 1_000_000,
            sequence: 1,
        };
        world
            .going_on(stamp, &seen)
            .into_iter()
            .find_map(|input| match input {
                Input::Held { value, .. } => Some(value),
                _ => None,
            })
            .unwrap()
    };
    let [hand] = &hands(json!({
        "pat": {"contact_id": 7, "began_us": 500_000, "resting": false},
    }))[..] else {
        panic!("one hand");
    };
    assert_eq!(
        (hand.source, hand.contact_id),
        (pai_msgs::TouchSource::Head, Some(7))
    );
    assert!(hands(json!({})).is_empty());
}
