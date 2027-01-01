//! `world/state`'s `unknown` (contract 0.607): per source never said, too late and gone.
use super::{MS, Replay, S, T0};
use crate::read::Input;
use pai_bus::Notice;
use serde_json::{Value, json};

/// What a lamp alone on a desk says of nothing going on, source by source.
fn word(input: Input, at: u64) -> (&'static str, Value) {
    match input {
        Input::Faces => ("eyes", json!({ "faces": [] })),
        Input::Familiar => ("eyes", json!({ "level": null })),
        Input::Presence => (
            "eyes",
            json!({ "someone": false, "someone_now": false, "nobody_s": 0 }),
        ),
        Input::VoiceState => ("voice", json!({ "state": "resting" })),
        Input::Mute => ("gate", json!({ "muted": false })),
        Input::Sound => (
            "ears",
            json!({"status": "scored", "model_id": "yamnet", "own_voice": "clear", "kinds": [],
            "scores": {"speech": 0.0, "music": 0.0, "laughter": 0.0},
            "window": {"start_us": at - S, "end_us": at - 20 * MS, "completed_us": at, "capture_epoch": 1}}),
        ),
        Input::Hands => (
            "controls",
            json!({"stamp": {"clock_id": "controls", "at_us": at, "sequence": 1},
            "session_id": "s1", "enabled": true, "sources": [], "latest": [], "event_sequence": 0,
            "rejected_inputs": 0}),
        ),
        Input::Tasks => ("tasks", json!({"store_id": "s", "run": 1, "tasks": []})),
        Input::GateHold => ("gate", json!({ "scopes": [] })),
        Input::Focus => (
            "attention",
            json!({"track": null, "why": null, "since_us": at, "aim": null, "at_us": at}),
        ),
        Input::Air => (
            "air",
            json!({"pm1_0": null, "pm2_5": null, "pm4_0": null, "pm10": null, "humidity": 40.0,
            "temperature": 24.0, "co2_ppm": 600, "feel": "fresh"}),
        ),
        Input::HearingHeard => ("hear", json!({"until_us": at})),
        other => unreachable!("{other:?}"),
    }
}

const SOURCES: [Input; 12] = [
    Input::HearingHeard,
    Input::Faces,
    Input::Familiar,
    Input::Presence,
    Input::VoiceState,
    Input::Mute,
    Input::Sound,
    Input::Hands,
    Input::Tasks,
    Input::GateHold,
    Input::Focus,
    Input::Air,
];

/// The names that go with a source, with nobody about, and how long its word lasts (none: said when it changes).
fn hangs_on(input: Input) -> (&'static [&'static str], Option<u64>) {
    match input {
        Input::Faces => (
            &[
                "people_in_view",
                "known_in_view",
                "facing_lamp",
                "people",
                "seen",
            ],
            Some(5 * S),
        ),
        // Nobody in view is nobody known, whatever the recogniser says.
        Input::Familiar => (&[], Some(5 * S)),
        Input::Presence => (&["here"], Some(3 * S)),
        Input::VoiceState => (
            &[
                "lamp_last_spoke_ms_ago",
                "lamp_last_spoke_kind",
                "conversation_open",
                "window_left_ms",
            ],
            Some(3 * S),
        ),
        Input::Mute => (&["muted"], Some(3 * S)),
        Input::Sound => (
            &["someone_talking", "voices_recent", "turn", "heard"],
            Some(3 * S),
        ),
        Input::HearingHeard => (
            &[
                "someone_talking",
                "voices_recent",
                "turn",
                "heard",
                "conversation_open",
            ],
            Some(S),
        ),
        Input::Hands => (&["touch"], Some(3 * S)),
        Input::Tasks => (&["tasks_running"], None),
        Input::GateHold => (&["hold"], Some(3 * S)),
        Input::Focus => (&["focus"], Some(3 * S)),
        // A reading holds for longer; the group goes when it does.
        Input::Air => (&["air"], None),
        other => unreachable!("{other:?}"),
    }
}

/// A world that has looked for more than a minute by `T0`.
fn begun() -> Replay {
    let mut run = Replay::new();
    run.world.view(T0 - 61 * S, false);
    run
}

fn says(run: &mut Replay, at: u64, but: Option<Input>) {
    for input in SOURCES {
        if Some(input) != but {
            let (source, value) = word(input, at);
            run.feed(input, source, at, value);
            assert_eq!(run.counts.unreadable, 0, "{input:?}");
        }
    }
}

fn unknown(run: &mut Replay, at: u64) -> Vec<String> {
    let mut names = run.world.view(at, false).unknown;
    names.sort();
    names
}

fn sorted(names: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    names.sort();
    names
}

fn gone(run: &mut Replay, input: Input) {
    let topic = input.topic_and_type().0;
    run.world
        .now_said
        .the_bus_says(topic, Some(true), &[Notice::SourceGone]);
}

#[test]
fn with_every_source_there_the_list_is_empty_and_still_said() {
    let mut run = begun();
    says(&mut run, T0, None);
    let view = run.world.view(T0, false);
    assert_eq!(view.unknown, Vec::<String>::new());
    assert_eq!(serde_json::to_value(&view).unwrap()["unknown"], json!([]));
}

#[test]
fn a_source_that_never_said_anything_takes_its_names() {
    for input in SOURCES {
        let mut run = begun();
        says(&mut run, T0, Some(input));
        assert_eq!(
            unknown(&mut run, T0),
            sorted(hangs_on(input).0),
            "{input:?}"
        );
    }
}

#[test]
fn a_word_too_old_takes_its_names() {
    for input in SOURCES {
        let (names, Some(lasts)) = hangs_on(input) else {
            continue;
        };
        let mut run = begun();
        says(&mut run, T0, None);
        let at = T0 + lasts + MS;
        says(&mut run, at, Some(input));
        assert_eq!(unknown(&mut run, at), sorted(names), "{input:?}");
    }
}

#[test]
fn a_source_the_bus_gives_up_on_takes_its_names() {
    for input in SOURCES {
        // A reading of the air that still holds is one.
        if input == Input::Air {
            continue;
        }
        let mut run = begun();
        says(&mut run, T0, None);
        gone(&mut run, input);
        assert_eq!(
            unknown(&mut run, T0),
            sorted(hangs_on(input).0),
            "{input:?}"
        );
    }
}

/// Whether the hearing is there it says itself, ten times a second: that nobody says a line is only that nobody speaks.
#[test]
fn a_gone_source_takes_its_names() {
    let hearing = [
        "someone_talking",
        "voices_recent",
        "turn",
        "heard",
        "conversation_open",
    ];
    for (input, names) in [
        (Input::HearingHeard, &hearing[..]),
        (Input::HearingLine, &[]),
        (Input::HearingTurn, &[]),
        // Said only while something sounds.
        (Input::Played, &[]),
    ] {
        let mut run = begun();
        says(&mut run, T0, None);
        gone(&mut run, input);
        assert_eq!(unknown(&mut run, T0), sorted(names), "{input:?}");
    }
}

#[test]
fn a_face_nobody_can_say_is_known_or_not() {
    let mut run = begun();
    says(&mut run, T0, Some(Input::Familiar));
    run.feed(
        Input::Faces,
        "eyes",
        T0,
        json!({ "faces": [
        {"id": "f1", "xmin": 0.4, "ymin": 0.3, "xmax": 0.6, "ymax": 0.6, "confidence": 0.9}] }),
    );
    assert_eq!(run.counts.unreadable, 0);
    assert_eq!(unknown(&mut run, T0), sorted(&["known_in_view"]));
}

/// What is so by a source that still says it stays known. What the ears tell goes by whether they and the hearing are
/// there, and by nothing they say.
#[test]
fn a_yes_stays_known_and_what_the_ears_tell_goes_by_their_being_there() {
    let mut run = begun();
    says(&mut run, T0, None);
    let (source, mut speech) = word(Input::Sound, T0);
    speech["scores"]["speech"] = json!(0.9);
    run.feed(Input::Sound, source, T0, speech);
    run.feed(Input::Mute, "gate", T0, json!({ "muted": true }));
    gone(&mut run, Input::HearingHeard);
    gone(&mut run, Input::Mute);
    let names = unknown(&mut run, T0);
    assert!(!names.contains(&"muted".to_owned()), "{names:?}");
    for ears_tell in ["someone_talking", "voices_recent", "heard"] {
        assert!(names.contains(&ears_tell.to_owned()), "{names:?}");
    }
}

/// A room is taken for quiet by silence alone: without ears that is nobody's word.
#[test]
fn a_quiet_room_without_ears_is_not_known_to_be_quiet() {
    let mut run = begun();
    says(&mut run, T0, None);
    run.world.view(T0, false);
    let at = T0 + 600 * S;
    says(&mut run, at, None);
    assert_eq!(run.world.view(at, false).state.room, pai_msgs::Room::Quiet);
    assert_eq!(unknown(&mut run, at), Vec::<String>::new());
    says(&mut run, at + 4 * S, Some(Input::Sound));
    assert!(unknown(&mut run, at + 4 * S).contains(&"room".to_owned()));
}

/// Voices are counted over a minute: a world begun since can't say that there was none.
#[test]
fn in_its_first_minute_it_cannot_say_that_nobody_spoke() {
    let mut run = Replay::new();
    says(&mut run, T0, None);
    assert_eq!(unknown(&mut run, T0), sorted(&["voices_recent"]));
    says(&mut run, T0 + 61 * S, None);
    assert_eq!(unknown(&mut run, T0 + 61 * S), Vec::<String>::new());
}
