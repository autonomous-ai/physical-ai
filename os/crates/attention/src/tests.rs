//! The focus, worked out from the eyes' looks and the name heard, as the
//! lamp would see them.
use super::*;
use pai_msgs::Bodies;
use serde_json::{Value, json};

const S: u64 = 1_000_000;
const MS: u64 = 1_000;
const T0: u64 = 1_000 * S;

/// A face at `x` in the picture, `size` wide, as the eyes say it.
fn face(id: &str, x: f32, size: f32) -> Value {
    json!({ "id": id, "xmin": x - size / 2.0, "ymin": 0.3, "xmax": x + size / 2.0,
            "ymax": 0.3 + size, "confidence": 0.9 })
}

fn with(mut face: Value, key: &str, value: Value) -> Value {
    face[key] = value;
    face
}

fn speaking(face: Value) -> Value {
    with(face, "speaking", json!({ "state": "yes", "score": 0.05 }))
}

fn looking(face: Value) -> Value {
    with(face, "looking", json!(true))
}

fn look(attention: &mut Attention, at: u64, faces: Vec<Value>) {
    let faces: Faces = serde_json::from_value(json!({ "faces": faces })).unwrap();
    attention.faces(&faces, at);
}

fn focus(attention: &mut Attention, at: u64) -> (Option<String>, Option<Why>) {
    let focus = attention.focus(at);
    focus.check().unwrap();
    (focus.track, focus.why)
}

fn on(track: &str, why: Why) -> (Option<String>, Option<Why>) {
    (Some(track.to_owned()), Some(why))
}

#[test]
fn nobody_in_view_is_no_focus() {
    let mut attention = Attention::new();
    assert_eq!(focus(&mut attention, T0), (None, None));
    look(&mut attention, T0, vec![]);
    let said = attention.focus(T0 + S);
    assert_eq!((said.track, said.why, said.aim), (None, None, None));
    assert_eq!(said.since_us, T0);
}

#[test]
fn one_face_that_just_came_is_the_focus_because_it_arrived() {
    let mut attention = Attention::new();
    look(&mut attention, T0, vec![face("f1", 0.3, 0.2)]);
    let said = attention.focus(T0);
    assert_eq!(said.track.as_deref(), Some("f1"));
    assert_eq!(said.why, Some(Why::Arrived));
    let aim = said.aim.unwrap();
    assert!(
        (aim.x - 0.3).abs() < 1e-6 && (aim.y - 0.4).abs() < 1e-6,
        "{aim:?}"
    );
}

/// Finding 1 (#11876): the lamp makes no move of its own while it speaks. No
/// one called it, so nothing holds the one it talks to but this.
#[test]
fn while_the_lamp_speaks_only_a_call_takes_the_focus_from_a_face_in_view() {
    let mut attention = Attention::new();
    let (a, b) = (|| face("a", 0.2, 0.2), || face("b", 0.8, 0.2));
    attention.conversation(true);
    look(&mut attention, T0, vec![looking(a()), b()]);
    assert_eq!(focus(&mut attention, T0), on("a", Why::Facing));
    attention.lamp_speaks(true);
    // Someone beside them talks over the answer, then `a` looks away too.
    look(&mut attention, T0 + S, vec![looking(a()), speaking(b())]);
    assert_eq!(focus(&mut attention, T0 + S), on("a", Why::Facing));
    look(&mut attention, T0 + 2 * S, vec![a(), speaking(b())]);
    assert_eq!(focus(&mut attention, T0 + 2 * S).0.as_deref(), Some("a"));
    let aim = attention.aim(T0 + 2 * S).face.unwrap();
    assert!(aim.x < 0.0, "still aimed at a: {aim:?}");
    // Their call is a person's, and is turned to at once.
    attention.name_heard(T0 + 2 * S);
    assert_eq!(focus(&mut attention, T0 + 2 * S), on("b", Why::Called));
}

/// The words over, the focus goes by its order again.
#[test]
fn once_the_lamp_stops_speaking_the_one_who_speaks_is_the_focus() {
    let mut attention = Attention::new();
    let faces = || vec![looking(face("a", 0.2, 0.2)), speaking(face("b", 0.8, 0.2))];
    look(&mut attention, T0, vec![looking(face("a", 0.2, 0.2))]);
    assert_eq!(focus(&mut attention, T0), on("a", Why::Facing));
    attention.lamp_speaks(true);
    look(&mut attention, T0 + S, faces());
    assert_eq!(focus(&mut attention, T0 + S), on("a", Why::Facing));
    attention.lamp_speaks(false);
    look(&mut attention, T0 + 2 * S, faces());
    assert_eq!(focus(&mut attention, T0 + 2 * S), on("b", Why::Speaking));
}

#[test]
fn the_order_is_called_then_speaking_then_facing_then_arrived() {
    let mut attention = Attention::new();
    let old = || face("old", 0.2, 0.2);
    let new = || face("new", 0.8, 0.1);
    look(&mut attention, T0, vec![old()]);
    assert_eq!(focus(&mut attention, T0), on("old", Why::Arrived));
    // Someone else comes, and nobody speaks or looks: the newest arrival.
    look(&mut attention, T0 + S / 2, vec![old(), new()]);
    assert_eq!(focus(&mut attention, T0 + S / 2), on("new", Why::Arrived));
    // The old face turns to the lamp, as two looks have it: facing beats arriving.
    look(&mut attention, T0 + 3 * S / 4, vec![looking(old()), new()]);
    look(&mut attention, T0 + S, vec![looking(old()), new()]);
    assert_eq!(focus(&mut attention, T0 + S), on("old", Why::Facing));
    // The new one speaks: speaking beats facing.
    let t = T0 + 2 * S;
    look(&mut attention, t, vec![looking(old()), speaking(new())]);
    assert_eq!(focus(&mut attention, t), on("new", Why::Speaking));
    // Both speak, and the lamp's name is heard: the call goes to the larger
    // of the two mouths that move, and calling beats all.
    let t = T0 + 3 * S;
    look(&mut attention, t, vec![speaking(old()), speaking(new())]);
    attention.name_heard(t);
    assert_eq!(focus(&mut attention, t), on("old", Why::Called));
}

#[test]
fn the_caller_is_the_speaking_face_else_the_one_looking_else_the_largest() {
    let mut attention = Attention::new();
    let big = || face("big", 0.2, 0.4);
    let small = || face("small", 0.8, 0.1);
    look(&mut attention, T0, vec![big(), looking(small())]);
    attention.name_heard(T0);
    assert_eq!(focus(&mut attention, T0), on("small", Why::Called));

    let mut attention = Attention::new();
    look(&mut attention, T0, vec![big(), small()]);
    attention.name_heard(T0);
    assert_eq!(focus(&mut attention, T0), on("big", Why::Called));

    let mut attention = Attention::new();
    look(&mut attention, T0, vec![looking(big()), speaking(small())]);
    attention.name_heard(T0);
    assert_eq!(focus(&mut attention, T0), on("small", Why::Called));
}

#[test]
fn a_call_with_nobody_in_view_is_theirs_who_is_seen_next() {
    let mut attention = Attention::new();
    attention.name_heard(T0);
    assert_eq!(attention.focus(T0).why, None);
    look(&mut attention, T0 + S, vec![face("f1", 0.5, 0.2)]);
    assert_eq!(focus(&mut attention, T0 + S), on("f1", Why::Called));
    assert!(attention.ask(T0 + S, "boot").is_some(), "turned to");
    // Theirs alone, and over when a call heard then is.
    let late = T0 + CALLED_US + S;
    look(&mut attention, late, vec![face("f1", 0.5, 0.2)]);
    assert_eq!(focus(&mut attention, late), on("f1", Why::Arrived));
}

/// Nobody comes while the call lasts: who comes later didn't make it.
#[test]
fn a_call_nobody_was_seen_to_make_is_over_as_any_call() {
    let mut attention = Attention::new();
    attention.name_heard(T0);
    let late = T0 + CALLED_US + S;
    look(&mut attention, late, vec![face("f1", 0.5, 0.2)]);
    assert_eq!(focus(&mut attention, late), on("f1", Why::Arrived));
}

#[test]
fn the_caller_keeps_the_focus_while_the_conversation_is_open() {
    let mut attention = Attention::new();
    // A little larger than the other, so the call is its by size: two faces of
    // one size tie only up to f32 rounding, which would pick by noise.
    let caller = || face("caller", 0.2, 0.25);
    let other = || face("other", 0.8, 0.2);
    look(&mut attention, T0, vec![caller(), other()]);
    attention.name_heard(T0);
    attention.conversation(true);
    // Long after, the other one speaks; the conversation is still open.
    let t = T0 + 30 * S;
    look(&mut attention, t, vec![caller(), speaking(other())]);
    assert_eq!(focus(&mut attention, t), on("caller", Why::Called));
    // The conversation closes: the call is long past, so the speaker wins.
    attention.conversation(false);
    assert_eq!(focus(&mut attention, t), on("other", Why::Speaking));
}

#[test]
fn a_call_carries_for_a_while_with_no_conversation() {
    let mut attention = Attention::new();
    // A little larger than the other, so the call is its by size: two faces of
    // one size tie only up to f32 rounding, which would pick by noise.
    let caller = || face("caller", 0.2, 0.25);
    let other = || face("other", 0.8, 0.2);
    look(&mut attention, T0, vec![caller(), other()]);
    attention.name_heard(T0);
    let t = T0 + CALLED_US;
    look(&mut attention, t, vec![caller(), speaking(other())]);
    assert_eq!(focus(&mut attention, t), on("caller", Why::Called));
    let t = T0 + CALLED_US + S;
    look(&mut attention, t, vec![caller(), speaking(other())]);
    assert_eq!(focus(&mut attention, t), on("other", Why::Speaking));
}

#[test]
fn it_holds_its_face_against_an_equal_reason() {
    let mut attention = Attention::new();
    let a = || face("a", 0.2, 0.1);
    let b = || face("b", 0.8, 0.3);
    look(&mut attention, T0, vec![looking(a()), face("b", 0.8, 0.1)]);
    assert_eq!(focus(&mut attention, T0), on("a", Why::Facing));
    // b turns to the lamp too, and is larger: a keeps it.
    let t = T0 + 200 * MS;
    look(&mut attention, t, vec![looking(a()), looking(b())]);
    assert_eq!(focus(&mut attention, t), on("a", Why::Facing));
    // a looks away; with the same first sight as b it is still the newest
    // by its id, so it keeps a reason, arriving, and b's facing beats it.
    let t = T0 + 400 * MS;
    look(&mut attention, t, vec![a(), looking(b())]);
    assert_eq!(focus(&mut attention, t), on("a", Why::Facing), "one look");
    let t = T0 + 600 * MS;
    look(&mut attention, t, vec![a(), looking(b())]);
    assert_eq!(focus(&mut attention, t), on("b", Why::Facing));
}

#[test]
fn a_lapsed_call_is_not_said_as_called_but_as_the_reason_it_has_now() {
    let mut attention = Attention::new();
    // A little larger than the other, so the call is its by size: two faces of
    // one size tie only up to f32 rounding, which would pick by noise.
    let caller = || face("caller", 0.2, 0.25);
    let other = || face("other", 0.8, 0.2);
    look(&mut attention, T0, vec![caller(), other()]);
    attention.name_heard(T0);
    assert_eq!(focus(&mut attention, T0), on("caller", Why::Called));
    // The call lapses, and nobody speaks or looks. The focused face either has
    // a reason now, here the newest to come, or gives the focus up: it is never
    // said for a reason it no longer has.
    let t = T0 + CALLED_US + S;
    look(&mut attention, t, vec![caller(), other()]);
    assert_eq!(focus(&mut attention, t), on("caller", Why::Arrived));
    look(&mut attention, t + S, vec![caller()]);
    assert_eq!(focus(&mut attention, t + S), on("caller", Why::Arrived));
}

#[test]
fn a_face_keeps_the_focus_while_alone_and_gives_it_to_a_newcomer() {
    let mut attention = Attention::new();
    look(&mut attention, T0, vec![speaking(face("a", 0.2, 0.1))]);
    assert_eq!(focus(&mut attention, T0), on("a", Why::Speaking));
    // a stops speaking and is the only face: it keeps what it had.
    look(&mut attention, T0 + S, vec![face("a", 0.2, 0.1)]);
    assert_eq!(focus(&mut attention, T0 + S), on("a", Why::Arrived));
    // b comes: the newest arrival, and a has no reason left.
    let t = T0 + 2 * S;
    look(
        &mut attention,
        t,
        vec![face("a", 0.2, 0.1), face("b", 0.8, 0.1)],
    );
    assert_eq!(focus(&mut attention, t), on("b", Why::Arrived));
}

#[test]
fn a_face_gone_a_second_gives_the_focus_up() {
    let mut attention = Attention::new();
    let b = || face("b", 0.8, 0.2);
    look(&mut attention, T0, vec![looking(face("a", 0.2, 0.2)), b()]);
    assert_eq!(focus(&mut attention, T0), on("a", Why::Facing));
    // a leaves the picture; b stays. Half a second is not gone.
    look(&mut attention, T0 + 500 * MS, vec![b()]);
    assert_eq!(focus(&mut attention, T0 + 500 * MS), on("a", Why::Facing));
    look(&mut attention, T0 + GONE_US, vec![b()]);
    assert_eq!(focus(&mut attention, T0 + GONE_US), on("b", Why::Arrived));
    // b goes too.
    let t = T0 + GONE_US + GONE_US;
    assert_eq!(focus(&mut attention, t), (None, None));
}

#[test]
fn a_followed_track_keeps_the_focus_and_the_call() {
    let mut attention = Attention::new();
    look(
        &mut attention,
        T0,
        vec![face("f1", 0.5, 0.2), face("f2", 0.9, 0.1)],
    );
    attention.name_heard(T0);
    attention.conversation(true);
    assert_eq!(focus(&mut attention, T0), on("f1", Why::Called));
    let t = T0 + 300 * MS;
    let f3 = with(face("f3", 0.5, 0.2), "follows", json!("f1"));
    look(&mut attention, t, vec![f3, speaking(face("f2", 0.9, 0.1))]);
    let said = attention.focus(t);
    assert_eq!(said.track.as_deref(), Some("f3"));
    assert_eq!(said.why, Some(Why::Called));
    assert_eq!(said.since_us, T0, "the same person, focused since the call");
}

#[test]
fn it_is_said_on_change_at_most_each_tenth_and_once_a_second_otherwise() {
    let mut attention = Attention::new();
    look(&mut attention, T0, vec![face("a", 0.2, 0.2)]);
    assert!(attention.take(T0).is_some(), "the first is said at once");
    assert!(attention.take(T0 + 50 * MS).is_none());
    let b = || speaking(face("b", 0.8, 0.2));
    look(&mut attention, T0 + 50 * MS, vec![face("a", 0.2, 0.2), b()]);
    assert!(attention.take(T0 + 60 * MS).is_none(), "a change waits");
    let said = attention.take(T0 + 100 * MS).unwrap();
    assert_eq!(said.track.as_deref(), Some("b"));
    look(
        &mut attention,
        T0 + 900 * MS,
        vec![face("a", 0.2, 0.2), b()],
    );
    assert!(attention.take(T0 + 900 * MS).is_none(), "nothing changed");
    assert!(attention.take(T0 + 1_100 * MS).is_some(), "the heartbeat");
}

#[test]
fn a_box_outside_the_picture_is_clamped_into_it() {
    let mut attention = Attention::new();
    let edge = json!({ "id": "edge", "xmin": -0.2, "ymin": 0.8, "xmax": 0.2, "ymax": 1.4,
                       "confidence": 0.9 });
    look(&mut attention, T0, vec![edge]);
    let said = attention.focus(T0);
    said.check().unwrap();
    let aim = said.aim.unwrap();
    assert!(
        (aim.x - 0.1).abs() < 1e-6 && (aim.y - 0.9).abs() < 1e-6,
        "{aim:?}"
    );
}

#[test]
fn a_focus_without_its_reason_is_refused() {
    let nobody = Focus {
        track: None,
        why: None,
        since_us: 0,
        aim: None,
        line: None,
        at_us: 0,
    };
    nobody.check().unwrap();
    let no_why = Focus {
        track: Some("f1".into()),
        ..nobody.clone()
    };
    assert!(no_why.check().is_err());
    let nobodys_line = Focus {
        line: Some("l1".into()),
        ..nobody.clone()
    };
    assert!(nobodys_line.check().is_err());
    let outside = Focus {
        aim: Some(Aim { x: 1.5, y: 0.5 }),
        ..nobody
    };
    assert!(outside.check().is_err());
}

#[test]
fn the_focus_is_said_in_the_contracts_words() {
    let said = Focus {
        track: Some("f1".into()),
        why: Some(Why::Called),
        since_us: 5,
        aim: Some(Aim { x: 0.5, y: 0.25 }),
        line: None,
        at_us: 7,
    };
    assert_eq!(
        serde_json::to_value(&said).unwrap(),
        json!({ "track": "f1", "why": "called", "since_us": 5, "aim": { "x": 0.5, "y": 0.25 },
                "at_us": 7 })
    );
    let nobody = Focus {
        track: None,
        why: None,
        since_us: 5,
        aim: None,
        line: None,
        at_us: 7,
    };
    assert_eq!(
        serde_json::to_value(&nobody).unwrap(),
        json!({ "track": null, "why": null, "since_us": 5, "aim": null, "at_us": 7 })
    );
}

/// A line said again as called by the name, over half a second after it
/// opened (the name comes a moment after the first syllable): who called is
/// the face seen as the call is read, and the same line said again (its
/// final) picks no caller after the call has lapsed.
#[test]
fn a_called_line_takes_the_face_seen_as_it_is_read_once_per_line() {
    let mut attention = Attention::new();
    // The person speaking at the lamp, and another, larger, quiet face.
    let caller = || speaking(face("caller", 0.2, 0.2));
    let other = || face("other", 0.8, 0.25);
    for step in 0..=20 {
        look(
            &mut attention,
            T0 + step * 100 * MS,
            vec![caller(), other()],
        );
    }
    // The name lands 2 s into the line: read now, it finds the faces seen now.
    attention.line_called("w-line-1", T0 + 2 * S);
    assert_eq!(focus(&mut attention, T0 + 2 * S), on("caller", Why::Called));
    // Long after, only the other face in view: the line's final say is the
    // same line, so it does not make the other face the caller.
    let later = T0 + 60 * S;
    look(&mut attention, later, vec![other()]);
    attention.line_called("w-line-1", later);
    assert_ne!(focus(&mut attention, later).1, Some(Why::Called));
}

/// The aim's face, as `pai-body` takes it.
fn aimed(attention: &mut Attention, at: u64) -> Option<Sight> {
    attention.aim(at).face
}

/// Whether the head follows somebody.
fn goes_after(attention: &mut Attention, at: u64) -> bool {
    let gaze = attention.aim(at);
    gaze.face.is_some() && !gaze.let_go
}

/// The picture's side cuts a near face's box, and the head turns by where the whole face is: past
/// the side when more than half of it is outside. The focus still says a place in the picture.
#[test]
fn the_head_is_aimed_at_the_whole_of_a_face_the_pictures_side_cuts() {
    let half = 0.6 * pai_msgs::FACE_WIDE_BY_TALL / 2.0;
    for (at, middle) in [0.03, 0.95, 1.02].into_iter().enumerate() {
        let mut attention = Attention::new();
        let (left, right) = (f32::max(middle - half, 0.0), f32::min(middle + half, 1.0));
        let cut = with(face("f1", 0.5, 0.6), "xmin", json!(left));
        let cut = with(cut, "xmax", json!(right));
        look(&mut attention, T0, vec![cut]);
        let sight = aimed(&mut attention, T0).unwrap();
        let wanted = middle * 2.0 - 1.0;
        assert!(
            (sight.x - wanted).abs() < 1e-3,
            "{at}: {sight:?}, not {wanted}"
        );
        let focus = attention.focus(T0);
        assert_eq!(focus.check(), Ok(()), "{focus:?}");
    }
}

#[test]
fn the_head_is_aimed_at_the_focused_face_from_the_middle_of_the_picture() {
    let mut attention = Attention::new();
    // A face 0.2 high, its box from x 0.6 to 0.8 and y 0.3 to 0.5: its
    // middle (0.7, 0.4) is 0.4 right of the middle and 0.2 above it.
    look(&mut attention, T0, vec![face("f1", 0.7, 0.2)]);
    let sight = aimed(&mut attention, T0).unwrap();
    assert!(
        (sight.x - 0.4).abs() < 1e-5 && (sight.y + 0.2).abs() < 1e-5,
        "{sight:?}"
    );
    assert!(
        (sight.size - 0.2).abs() < 1e-5 && sight.turned == 0.0,
        "{sight:?}"
    );
    // Of two near faces, the one speaking is the focus, and the aim: not the
    // larger, which the eyes' own aim took.
    look(
        &mut attention,
        T0 + 250 * MS,
        vec![face("f1", 0.7, 0.3), speaking(face("f2", 0.2, 0.2))],
    );
    let sight = aimed(&mut attention, T0 + 250 * MS).unwrap();
    assert!((sight.x + 0.6).abs() < 1e-5, "{sight:?}");
}

#[test]
fn the_aim_is_in_the_shape_the_body_takes() {
    let gaze = Gaze {
        face: Some(Sight {
            x: 0.25,
            y: -0.5,
            size: 0.2,
            turned: 0.0,
        }),
        age_ms: None,
        let_go: false,
        thing: None,
    };
    // `pai_body::gaze::Seen`, as docs/body.md gives it for `body/gaze_command`.
    assert_eq!(
        serde_json::to_string(&gaze).unwrap(),
        r#"{"face":{"x":0.25,"y":-0.5,"size":0.2,"turned":0.0}}"#
    );
    assert_eq!(
        serde_json::to_string(&Gaze {
            face: None,
            age_ms: None,
            let_go: false,
            thing: None,
        })
        .unwrap(),
        r#"{"face":null}"#
    );
    // `pai_body::targets`: with the picture's age, once it is known.
    assert_eq!(
        serde_json::to_string(&Gaze {
            face: None,
            age_ms: Some(180),
            let_go: false,
            thing: None,
        })
        .unwrap(),
        r#"{"face":null,"age_ms":180}"#
    );
    // There, and the head isn't to follow them (contract 0.143).
    assert_eq!(
        serde_json::to_string(&Gaze {
            let_go: true,
            thing: None,
            ..gaze
        })
        .unwrap(),
        r#"{"face":{"x":0.25,"y":-0.5,"size":0.2,"turned":0.0},"let_go":true}"#
    );
    assert_eq!(Gaze::TOPIC, "body/gaze_command");
    assert_eq!(Gaze::TYPE, "pai_msgs/BodyGazeCommand");
}

/// The aim carries its picture's age, with the time since the look was read;
/// nothing once a look comes with none, as an older `pai-eyes`' does.
#[test]
fn an_aim_says_how_old_its_picture_is() {
    let mut attention = Attention::new();
    let aged = |age: Option<u32>| -> FacesAged {
        let mut said = json!({ "faces": [face("f1", 0.7, 0.3)] });
        if let Some(age) = age {
            said["age_ms"] = json!(age);
        }
        serde_json::from_value(said).unwrap()
    };
    attention.faces_aged(&aged(Some(180)), T0);
    let gaze = attention.aim(T0 + 4 * MS);
    assert!(gaze.face.is_some());
    assert_eq!(gaze.age_ms, Some(184));
    attention.faces_aged(&aged(None), T0 + 250 * MS);
    let gaze = attention.aim(T0 + 250 * MS);
    assert!(gaze.face.is_some());
    assert_eq!(gaze.age_ms, None);
}

#[test]
fn a_face_across_the_room_is_the_focus_but_the_head_is_not_turned_to_it() {
    let mut attention = Attention::new();
    // 0.14 of the picture's height: a colleague across the office.
    look(&mut attention, T0, vec![face("far", 0.5, 0.14)]);
    assert_eq!(focus(&mut attention, T0), on("far", Why::Arrived));
    assert_eq!(aimed(&mut attention, T0), None);
    // Near enough, and the head goes to them.
    look(&mut attention, T0 + 250 * MS, vec![face("far", 0.5, 0.16)]);
    assert!(aimed(&mut attention, T0 + 250 * MS).is_some());
}

/// Who calls the lamp from across the room is looked at, for as long as their call lasts; the look
/// asked for it would else find nobody there, and the head would glance to any side.
#[test]
fn a_call_from_across_the_room_turns_the_head_to_them_while_it_lasts() {
    let mut attention = Attention::new();
    look(&mut attention, T0, vec![face("far", 0.7, 0.08)]);
    assert_eq!(aimed(&mut attention, T0), None);
    attention.name_heard(T0);
    assert_eq!(focus(&mut attention, T0), on("far", Why::Called));
    let sight = aimed(&mut attention, T0).unwrap();
    assert!((sight.x - 0.4).abs() < 1e-3, "{sight:?}");
    // The call is over, and they are somebody across the room again.
    let later = T0 + CALLED_US + 250 * MS;
    look(&mut attention, later, vec![face("far", 0.7, 0.08)]);
    assert_ne!(focus(&mut attention, later).1, Some(Why::Called));
    assert_eq!(aimed(&mut attention, later), None);
}

/// Called while the one in view is far off and neither speaks nor looks at the lamp: it may be them, and the head
/// turns to them. It may be somebody behind it too, so the call is still open for who comes into view.
#[test]
fn a_call_from_behind_is_theirs_once_they_are_seen_and_not_a_far_strangers() {
    for who in ["behind", "far"] {
        let mut attention = Attention::new();
        let person = |id: &str, near: bool| -> WorldPerson {
            serde_json::from_value(json!({
                "track": id, "ids": [id], "known": false, "near": near, "facing": false,
                "speaking": false, "here_s": 0
            }))
            .unwrap()
        };
        attention.people(&[person("far", false), person("behind", true)], T0);
        look(&mut attention, T0, vec![face("far", 0.7, 0.08)]);
        attention.name_heard(T0);
        assert_eq!(focus(&mut attention, T0), on("far", Why::Called));
        assert!(aimed(&mut attention, T0).is_some());
        let later = T0 + 2 * S;
        let mut faces = vec![face("far", 0.7, 0.08)];
        if who == "behind" {
            faces.push(face("behind", 0.2, 0.3));
        } else {
            faces = vec![looking(face("far", 0.7, 0.08))];
        }
        look(&mut attention, later, faces);
        assert_eq!(focus(&mut attention, later), on(who, Why::Called));
        assert!(aimed(&mut attention, later).is_some());
    }
}

/// Two people talk with each other beside the lamp for a minute, each looking at the other, their faces told under new ids
/// now and then. Once the room is busy with that the head stays where it is: no turn, no aim, for either of them. Who then
/// calls is turned to at once, who turns to the lamp is attended to, and in an open talk every speaker is again.
#[test]
fn people_who_talk_with_each_other_are_left_alone() {
    let turns = |busy: bool| {
        let mut attention = Attention::new();
        attention.here(Some(true));
        attention.room_busy(busy);
        let (mut turns, mut aims, mut there) = (0, 0, 0);
        for half in 0..120_u64 {
            let now = T0 + half * 500 * MS;
            let (left, right) = (
                face(&format!("a{}", half / 25), 0.2, 0.3),
                face(&format!("b{}", half / 35), 0.8, 0.3),
            );
            let left_speaks = half / 6 % 2 == 0;
            let faces = match left_speaks {
                true => vec![speaking(left), right],
                false => vec![left, speaking(right)],
            };
            look(&mut attention, now, faces);
            attention.line_heard(&format!("l-{}", half / 6), now);
            turns += usize::from(attention.ask(now, "boot").is_some());
            aims += usize::from(goes_after(&mut attention, now));
            // They are there all the same, for a look the lamp is asked for: whoever speaks.
            let sight = aimed(&mut attention, now);
            there += usize::from(sight.is_some_and(|sight| (sight.x < 0.0) == left_speaks));
        }
        (turns, aims, there, attention)
    };
    let (before, followed, _, _) = turns(false);
    assert!(before >= 20 && followed >= 100, "{before} {followed}");
    let (none, still, there, mut attention) = turns(true);
    assert_eq!((none, still, there), (0, 0, 120));

    let now = T0 + 61 * S;
    let both = || vec![speaking(face("a9", 0.2, 0.3)), face("b9", 0.8, 0.3)];
    look(&mut attention, now, both());
    attention.line_called("l-99", now);
    assert_eq!(focus(&mut attention, now), on("a9", Why::Called));
    assert!(attention.ask(now, "boot").is_some(), "called");

    let later = now + CALLED_US + 2 * S;
    look(&mut attention, later, both());
    assert_eq!(attention.focus(later).why, None);
    let turned = later + S;
    look(
        &mut attention,
        turned,
        vec![
            speaking(face("a9", 0.2, 0.3)),
            looking(face("b9", 0.8, 0.3)),
        ],
    );
    assert_eq!(focus(&mut attention, turned), on("b9", Why::Facing));

    attention.conversation(true);
    look(&mut attention, turned + S, both());
    assert_eq!(focus(&mut attention, turned + S), on("a9", Why::Speaking));
}

/// Somebody sits down beside another while the room is busy: no turn, and none minutes later when it gets quiet.
#[test]
fn who_sat_down_in_a_busy_room_is_no_news_once_it_is_quiet() {
    for busy in [false, true] {
        let mut attention = Attention::new();
        attention.here(Some(true));
        let mut turns = Vec::new();
        for s in 0..=600 {
            let now = T0 + s * S;
            attention.room_busy(busy && (1..540).contains(&s));
            let mut faces = vec![face("sat", 0.2, 0.3)];
            if s >= 10 {
                faces.push(face("new", 0.8, 0.4));
            }
            let there = |id: &str, since: u64| -> WorldPerson {
                serde_json::from_value(
                    json!({ "track": id, "ids": [id], "known": false, "near": true,
                    "facing": false, "speaking": false, "here_s": s - since }),
                )
                .unwrap()
            };
            let mut people = vec![there("sat", 0)];
            people.extend((s >= 10).then(|| there("new", 10)));
            attention.people(&people, now);
            look(&mut attention, now, faces);
            if attention.ask(now, "boot").is_some() {
                turns.push(s);
            }
        }
        assert_eq!(turns.iter().any(|s| *s >= 10), !busy, "{turns:?}");
    }
}

/// Only a back is in the picture, near it. In a busy room the head isn't aimed at that either, until its owner calls.
#[test]
fn a_back_near_it_in_a_busy_room_is_not_followed() {
    let mut attention = Attention::new();
    attention.here(Some(true));
    let back = body(&[(LEFT_SHOULDER, 0.75, 0.15), (RIGHT_SHOULDER, 0.3, 0.15)]);
    let aims = |attention: &mut Attention, now: u64| {
        bodies(attention, &back, now);
        look(attention, now, vec![]);
        {
            assert!(aimed(attention, now).is_some(), "there for a look");
            goes_after(attention, now)
        }
    };
    assert!(aims(&mut attention, T0));
    attention.room_busy(true);
    assert!(!aims(&mut attention, T0 + S));
    attention.conversation(true);
    assert!(aims(&mut attention, T0 + 2 * S));

    // Somebody was turned to it, and turns their back: for the second that the focus still holds them, it isn't followed either.
    attention.conversation(false);
    let later = T0 + 20 * S;
    look(&mut attention, later, vec![looking(face("f1", 0.5, 0.3))]);
    assert!(goes_after(&mut attention, later));
    assert!(!aims(&mut attention, later + 200 * MS));
}

/// Somebody comes to a lamp with nobody at it, in a room that is busy: they have come, and are turned to.
#[test]
fn who_comes_to_it_in_a_busy_room_is_turned_to() {
    let mut attention = Attention::new();
    attention.here(Some(false));
    attention.room_busy(true);
    look(&mut attention, T0, vec![]);
    attention.here(Some(true));
    look(&mut attention, T0 + S, vec![face("f1", 0.5, 0.3)]);
    assert!(attention.ask(T0 + S, "boot").is_some());
}

/// Called from behind it while somebody else sits there and looks at it: the head turns to them at the name, as it can't
/// know better yet. Once the line is over and nobody in view had said it, they are let go of, and whoever comes into
/// view next is the caller. So is the one who sat there, if they speak now after all.
#[test]
fn a_call_that_nobody_in_view_made_lets_go_of_who_was_guessed() {
    for who in ["behind", "guest"] {
        let mut attention = Attention::new();
        let guest = || looking(face("guest", 0.7, 0.3));
        look(&mut attention, T0, vec![guest()]);
        attention.line_called("l-1", T0);
        assert_eq!(focus(&mut attention, T0), on("guest", Why::Called));
        let over = T0 + 2 * S;
        look(&mut attention, over, vec![guest()]);
        // Somebody else, out of view, said another line meanwhile: that takes nothing from who called.
        attention.line_said("l-0", None);
        assert_eq!(focus(&mut attention, over), on("guest", Why::Called));
        attention.line_said("l-1", None);
        assert_eq!(focus(&mut attention, over), on("guest", Why::Facing));
        let later = over + 3 * S;
        look(&mut attention, later, vec![guest()]);
        assert_eq!(focus(&mut attention, later), on("guest", Why::Facing));
        let faces = match who {
            "behind" => vec![guest(), face("behind", 0.2, 0.3)],
            _ => vec![speaking(guest())],
        };
        look(&mut attention, later + S, faces);
        assert_eq!(focus(&mut attention, later + S), on(who, Why::Called));
        // Their next call is anybody's again.
        let next = later + 20 * S;
        look(&mut attention, next, vec![guest()]);
        attention.line_called("l-2", next);
        assert_eq!(focus(&mut attention, next), on("guest", Why::Called));
    }
}

#[test]
fn a_focused_face_missing_from_the_look_gives_no_aim_until_the_focus_moves() {
    let mut attention = Attention::new();
    look(&mut attention, T0, vec![speaking(face("f1", 0.3, 0.2))]);
    assert!(aimed(&mut attention, T0).is_some());
    // f1 drops out of a look while another face is near: the focus holds f1
    // for a second, and no aim is made from where f1 was.
    look(&mut attention, T0 + 250 * MS, vec![face("f2", 0.7, 0.2)]);
    assert_eq!(
        focus(&mut attention, T0 + 250 * MS),
        on("f1", Why::Speaking)
    );
    assert_eq!(aimed(&mut attention, T0 + 250 * MS), None);
    // Gone a second: the focus, and the aim, go to f2.
    look(&mut attention, T0 + 1_250 * MS, vec![face("f2", 0.7, 0.2)]);
    let sight = aimed(&mut attention, T0 + 1_250 * MS).unwrap();
    assert!((sight.x - 0.4).abs() < 1e-5, "{sight:?}");
    // A look with nobody: no face, so the body holds and lets go.
    look(&mut attention, T0 + 1_500 * MS, vec![]);
    assert_eq!(aimed(&mut attention, T0 + 1_500 * MS), None);
}

/// The camera closed on someone in view: the body is told once that nobody
/// is there, also while the lamp speaks, and nothing more until a look.
#[test]
fn looks_that_stop_on_someone_owe_one_aim_at_nobody() {
    for speaks in [false, true] {
        let mut attention = Attention::new();
        attention.lamp_speaks(speaks);
        assert!(!attention.looks_stopped(T0), "never looked");
        look(&mut attention, T0, vec![face("f1", 0.7, 0.2)]);
        assert!(aimed(&mut attention, T0).is_some());
        assert!(!attention.looks_stopped(T0 + LOOKS_STOPPED_US - 1));
        let stopped = T0 + LOOKS_STOPPED_US;
        assert!(attention.looks_stopped(stopped), "speaks: {speaks}");
        assert_eq!(attention.focus(stopped).track, None, "speaks: {speaks}");
        assert!(!attention.looks_stopped(stopped + LOOKS_STOPPED_US), "once");
        // The camera opens on them again, and closes again: owed again.
        let again = stopped + 60_000 * MS;
        look(&mut attention, again, vec![face("f2", 0.7, 0.2)]);
        assert!(aimed(&mut attention, again).is_some());
        assert!(attention.looks_stopped(again + LOOKS_STOPPED_US));
        // Nobody in the last look: nothing is owed.
        look(&mut attention, again + 250 * MS, vec![]);
        assert_eq!(aimed(&mut attention, again + 250 * MS), None);
        assert!(!attention.looks_stopped(again + 10 * LOOKS_STOPPED_US));
    }
}

#[test]
fn a_rising_name_turns_the_focus_to_who_calls_for_a_glance() {
    let mut attention = Attention::new();
    // Two near faces: f1 arrived first and is the focus; f2 is the one
    // whose mouth moves as the lamp's name begins.
    look(&mut attention, T0, vec![face("f1", 0.7, 0.2)]);
    assert_eq!(focus(&mut attention, T0), on("f1", Why::Arrived));
    look(
        &mut attention,
        T0 + 250 * MS,
        vec![face("f1", 0.7, 0.2), speaking(face("f2", 0.3, 0.2))],
    );
    attention.conversation(false);
    attention.name_rising(120, T0 + 300 * MS);
    look(
        &mut attention,
        T0 + 500 * MS,
        vec![face("f1", 0.7, 0.2), face("f2", 0.3, 0.2)],
    );
    // f2 no longer speaks, and is still the focus: it called.
    assert_eq!(focus(&mut attention, T0 + 500 * MS), on("f2", Why::Called));
    let sight = aimed(&mut attention, T0 + 500 * MS).unwrap();
    assert!((sight.x + 0.4).abs() < 1e-5, "{sight:?}");
    // A first sign alone is a glance: 2 s on, f2 is no caller.
    for k in 1..=9 {
        look(
            &mut attention,
            T0 + 500 * MS + k * 250 * MS,
            vec![face("f1", 0.7, 0.2), face("f2", 0.3, 0.2)],
        );
    }
    let later = T0 + 2_750 * MS;
    assert_ne!(focus(&mut attention, later).1, Some(Why::Called));
}

#[test]
fn a_rising_name_then_its_line_keeps_the_caller_and_a_late_one_is_no_call() {
    let mut attention = Attention::new();
    look(&mut attention, T0, vec![speaking(face("f2", 0.3, 0.2))]);
    attention.name_rising(100, T0 + 50 * MS);
    attention.line_called("line-1", T0 + 600 * MS);
    for k in 1..=20 {
        look(
            &mut attention,
            T0 + k * 250 * MS,
            vec![face("f2", 0.3, 0.2)],
        );
    }
    // The line's call holds 15 s, past the rising name's 2 s.
    assert_eq!(focus(&mut attention, T0 + 5 * S), on("f2", Why::Called));
    // The line's call is not cut short by a later first sign of the same face.
    attention.name_rising(100, T0 + 5 * S);
    for k in 21..=40 {
        look(
            &mut attention,
            T0 + k * 250 * MS,
            vec![face("f2", 0.3, 0.2)],
        );
    }
    assert_eq!(focus(&mut attention, T0 + 10 * S), on("f2", Why::Called));

    // A first sign 1.6 s old is no call.
    let mut attention = Attention::new();
    look(
        &mut attention,
        T0,
        vec![face("f1", 0.7, 0.2), speaking(face("f2", 0.3, 0.2))],
    );
    attention.name_rising(RISING_FRESH_MS + 100, T0 + 50 * MS);
    assert_ne!(focus(&mut attention, T0 + 50 * MS).1, Some(Why::Called));
}

/// Reviewer 1's P1 on #12008: a near miss that picks another face is a
/// glance; the one the line called, in an open conversation, is the focus
/// again once it is over.
#[test]
fn a_near_miss_on_another_face_gives_the_callers_focus_back_after_the_glance() {
    let mut attention = Attention::new();
    // A calls the lamp by its name, and a conversation opens.
    look(&mut attention, T0, vec![speaking(face("a", 0.3, 0.2))]);
    attention.line_called("line-1", T0 + 100 * MS);
    attention.conversation(true);
    look(
        &mut attention,
        T0 + 250 * MS,
        vec![face("a", 0.3, 0.2), looking(face("b", 0.7, 0.2))],
    );
    assert_eq!(focus(&mut attention, T0 + 250 * MS), on("a", Why::Called));
    // Something like the name: A neither speaks nor faces the lamp, B faces
    // it, so B is picked, and glanced at.
    attention.name_rising(100, T0 + 300 * MS);
    look(
        &mut attention,
        T0 + 500 * MS,
        vec![face("a", 0.3, 0.2), looking(face("b", 0.7, 0.2))],
    );
    assert_eq!(focus(&mut attention, T0 + 500 * MS), on("b", Why::Called));
    // 2 s on, A's call counts again, B still facing.
    for k in 1..=9 {
        look(
            &mut attention,
            T0 + 500 * MS + k * 250 * MS,
            vec![face("a", 0.3, 0.2), looking(face("b", 0.7, 0.2))],
        );
    }
    assert_eq!(focus(&mut attention, T0 + 2_750 * MS), on("a", Why::Called));
}

/// Reviewer 1's P3 on #12008: a first sign that picks the line's caller
/// ends a glance at another face at once.
#[test]
fn a_first_sign_for_the_lines_caller_ends_a_glance_at_another_face() {
    let mut attention = Attention::new();
    look(&mut attention, T0, vec![speaking(face("a", 0.3, 0.2))]);
    attention.line_called("line-1", T0 + 100 * MS);
    attention.conversation(true);
    let both = |a_speaks: bool| {
        let a = face("a", 0.3, 0.2);
        vec![
            if a_speaks { speaking(a) } else { a },
            looking(face("b", 0.7, 0.2)),
        ]
    };
    look(&mut attention, T0 + 250 * MS, both(false));
    // A near miss picks B, who faces the lamp: glanced at.
    attention.name_rising(100, T0 + 300 * MS);
    look(&mut attention, T0 + 500 * MS, both(false));
    assert_eq!(focus(&mut attention, T0 + 500 * MS), on("b", Why::Called));
    // A says the name, speaking: the next sign picks A, the line's caller,
    // and the head goes back to A at once, not 2 s on.
    look(&mut attention, T0 + 750 * MS, both(true));
    attention.name_rising(100, T0 + 800 * MS);
    look(&mut attention, T0 + 1_000 * MS, both(false));
    assert_eq!(focus(&mut attention, T0 + 1_000 * MS), on("a", Why::Called));
}

/// hear-m2's P2 and Reviewer 1's P3 on #12048: while the lamp speaks to A,
/// whom nobody called it for, a near miss of the name picked from B's moving
/// mouth makes no glance; A keeps the head.
#[test]
fn while_the_lamp_speaks_a_near_miss_makes_no_glance() {
    let mut attention = Attention::new();
    let both = |b_speaks: bool| {
        let b = face("b", 0.8, 0.2);
        vec![
            looking(face("a", 0.2, 0.2)),
            if b_speaks { speaking(b) } else { b },
        ]
    };
    attention.conversation(true);
    look(&mut attention, T0, vec![looking(face("a", 0.2, 0.2))]);
    assert_eq!(focus(&mut attention, T0), on("a", Why::Facing));
    attention.lamp_speaks(true);
    look(&mut attention, T0 + 250 * MS, both(true));
    assert_eq!(focus(&mut attention, T0 + 250 * MS), on("a", Why::Facing));
    attention.name_rising(100, T0 + 300 * MS);
    for k in 1..=10 {
        look(&mut attention, T0 + 300 * MS + k * 250 * MS, both(false));
        assert_eq!(
            focus(&mut attention, T0 + 300 * MS + k * 250 * MS),
            on("a", Why::Facing),
            "look {k}"
        );
    }
}

/// A glance that began just before the lamp spoke gives the head back once
/// it is over, though the lamp now speaks: B held only by the lapsed call.
#[test]
fn a_glance_over_while_the_lamp_speaks_gives_the_focus_back() {
    let mut attention = Attention::new();
    let both = |b_speaks: bool| {
        let b = face("b", 0.8, 0.2);
        vec![
            looking(face("a", 0.2, 0.2)),
            if b_speaks { speaking(b) } else { b },
        ]
    };
    look(&mut attention, T0, vec![looking(face("a", 0.2, 0.2))]);
    look(&mut attention, T0 + 250 * MS, both(true));
    attention.name_rising(100, T0 + 300 * MS);
    look(&mut attention, T0 + 500 * MS, both(false));
    assert_eq!(focus(&mut attention, T0 + 500 * MS), on("b", Why::Called));
    // The lamp begins to speak, to A; B is quiet.
    attention.lamp_speaks(true);
    for k in 1..=10 {
        look(&mut attention, T0 + 500 * MS + k * 250 * MS, both(false));
    }
    assert_eq!(focus(&mut attention, T0 + 3 * S), on("a", Why::Facing));
}

/// The surest of `seen`, as the lamp's one picture has it.
fn bodies(attention: &mut Attention, seen: &Bodies, at: u64) {
    let surest = (seen.bodies.iter()).max_by(|a, b| a.score.total_cmp(&b.score));
    attention.body(surest.map(|body| (body, at)));
}

/// One person's points as the eyes' body model says them: each named point
/// at its place, sure, and every other point unsure.
fn body(points: &[(usize, f32, f32)]) -> Bodies {
    let mut keypoints = vec![json!({ "x": 0.5, "y": 0.5, "score": 0.05 }); 17];
    for &(at, x, y) in points {
        keypoints[at] = json!({ "x": x, "y": y, "score": 0.8 });
    }
    serde_json::from_value(json!({
        "stamp": 1_766_000_000.0,
        "bodies": [{ "score": 0.6, "keypoints": keypoints }],
        "model": "movenet-lightning-i16-1",
    }))
    .unwrap()
}

const LEFT_SHOULDER: usize = 5;
const RIGHT_SHOULDER: usize = 6;
const NOSE: usize = 0;

/// The product owner's case (#12464, 23 Dec 14:45): close to the lamp,
/// leaning on the desk, the picture cut at the chin. No face, but the
/// shoulders are near the top: the head is aimed at the picture's top edge
/// above them, so it tilts up, and once the face is in the look it is the
/// face that is aimed at.
#[test]
fn a_person_whose_face_is_above_the_picture_is_looked_up_at_until_the_face_is_in_it() {
    let mut attention = Attention::new();
    bodies(
        &mut attention,
        &body(&[(LEFT_SHOULDER, 0.75, 0.15), (RIGHT_SHOULDER, 0.3, 0.15)]),
        T0,
    );
    look(&mut attention, T0 + 20 * MS, vec![]);
    let sight = aimed(&mut attention, T0 + 20 * MS).unwrap();
    assert!((sight.x - 0.05).abs() < 1e-5, "{sight:?}");
    assert_eq!(sight.y, -1.0, "{sight:?}");
    // The shoulders 0.45 of the width apart are 0.6 of the height: a face
    // of about 0.3.
    assert!((sight.size - 0.3).abs() < 1e-5, "{sight:?}");
    assert_eq!(focus(&mut attention, T0 + 20 * MS), (None, None));
    // The head has tilted up: the face is in the look, and it takes over.
    bodies(&mut attention, &body(&[(NOSE, 0.5, 0.35)]), T0 + 250 * MS);
    look(&mut attention, T0 + 270 * MS, vec![face("f1", 0.5, 0.2)]);
    let sight = aimed(&mut attention, T0 + 270 * MS).unwrap();
    assert!(
        sight.x.abs() < 1e-5 && (sight.y + 0.2).abs() < 1e-5,
        "{sight:?}"
    );
}

/// When the model is sure of the head's own points but no face was found
/// (turned away, in shadow), the head is aimed at them.
#[test]
fn a_person_whose_head_the_body_model_sees_is_aimed_at_their_head() {
    let mut attention = Attention::new();
    bodies(
        &mut attention,
        &body(&[
            (NOSE, 0.4, 0.1),
            (LEFT_SHOULDER, 0.6, 0.4),
            (RIGHT_SHOULDER, 0.2, 0.4),
        ]),
        T0,
    );
    look(&mut attention, T0 + 20 * MS, vec![]);
    let sight = aimed(&mut attention, T0 + 20 * MS).unwrap();
    assert!(
        (sight.x + 0.2).abs() < 1e-5 && (sight.y + 0.8).abs() < 1e-5,
        "{sight:?}"
    );
}

/// No person aim when the person is across the room, when their body was
/// read too long ago, when the look has a face in it (even one too far to
/// turn to: faces decide then), or when nothing says where the head is.
#[test]
fn a_person_far_away_or_long_ago_or_beside_a_face_is_not_aimed_at() {
    let mut attention = Attention::new();
    // Shoulders 0.1 of the width apart: someone across the office.
    bodies(
        &mut attention,
        &body(&[(LEFT_SHOULDER, 0.55, 0.5), (RIGHT_SHOULDER, 0.45, 0.5)]),
        T0,
    );
    look(&mut attention, T0 + 20 * MS, vec![]);
    assert_eq!(aimed(&mut attention, T0 + 20 * MS), None);
    // Near, but read 600 ms before the look.
    let near = body(&[(LEFT_SHOULDER, 0.75, 0.15), (RIGHT_SHOULDER, 0.25, 0.15)]);
    bodies(&mut attention, &near, T0 + S);
    look(&mut attention, T0 + S + 600 * MS, vec![]);
    assert_eq!(aimed(&mut attention, T0 + S + 600 * MS), None);
    // Near and fresh, but a face across the room is in the look.
    bodies(&mut attention, &near, T0 + 2 * S);
    look(
        &mut attention,
        T0 + 2 * S + 20 * MS,
        vec![face("far", 0.5, 0.1)],
    );
    assert_eq!(aimed(&mut attention, T0 + 2 * S + 20 * MS), None);
    // Only a hand: nothing says where the head is.
    bodies(&mut attention, &body(&[(9, 0.5, 0.5)]), T0 + 3 * S);
    look(&mut attention, T0 + 3 * S + 20 * MS, vec![]);
    assert_eq!(aimed(&mut attention, T0 + 3 * S + 20 * MS), None);
    // Nobody in the run: none.
    let nobody: Bodies = serde_json::from_value(
        json!({ "stamp": 1_766_000_000.0, "bodies": [], "model": "movenet-lightning-i16-1" }),
    )
    .unwrap();
    bodies(&mut attention, &nobody, T0 + 4 * S);
    look(&mut attention, T0 + 4 * S + 20 * MS, vec![]);
    assert_eq!(aimed(&mut attention, T0 + 4 * S + 20 * MS), None);
}

/// The turns asked of the shared action layer, as `(cause, what)`.
fn asked(attention: &mut Attention, at: u64) -> Option<(String, String)> {
    attention.ask(at, "0f3c-boot").map(|request| {
        request.check().unwrap();
        assert_eq!(request.from, ActFrom::Attention);
        assert_eq!(request.action.kind, ActionKind::Body);
        // The shape `pai-act` takes (#12651): the why in `args`, the turn's
        // length, and the one cause, so a second person's turn follows.
        let why = request.action.args["why"].as_str().unwrap().to_owned();
        assert_eq!(request.cause.as_deref(), Some(TURN_CAUSE));
        assert_eq!(request.action.args["lasts_ms"], json!(TURN_MS));
        (why, request.action.what)
    })
}

/// Someone comes to an empty desk, as `world/state`'s `here` tells it.
fn comes(attention: &mut Attention) {
    attention.here(Some(false));
    attention.here(Some(true));
}

/// Turning to someone is asked once each time the focus moves to a person
/// who came, speaks or calls, never for one who only faces the lamp, and
/// not again while the same person is held for the same reason.
#[test]
fn a_turn_is_asked_once_when_the_focus_moves_to_someone_who_came_speaks_or_calls() {
    let mut attention = Attention::new();
    assert_eq!(asked(&mut attention, T0), None);
    // f1 comes: one turn, for arriving.
    comes(&mut attention);
    look(&mut attention, T0, vec![face("f1", 0.5, 0.2)]);
    let turn = || ("arrived".to_owned(), "look".to_owned());
    assert_eq!(asked(&mut attention, T0), Some(turn()));
    // Still there: nothing more.
    look(&mut attention, T0 + 250 * MS, vec![face("f1", 0.5, 0.2)]);
    assert_eq!(asked(&mut attention, T0 + 250 * MS), None);
    // f2 comes and speaks: the focus moves, and one turn for speaking.
    look(
        &mut attention,
        T0 + 500 * MS,
        vec![face("f1", 0.5, 0.2), speaking(face("f2", 0.2, 0.2))],
    );
    assert_eq!(
        asked(&mut attention, T0 + 500 * MS).map(|(cause, _)| cause),
        Some("speaking".to_owned())
    );
    // f2 calls the lamp: a call always asks again.
    attention.line_called("hey lamp", T0 + 600 * MS);
    assert_eq!(
        asked(&mut attention, T0 + 600 * MS).map(|(cause, _)| cause),
        Some("called".to_owned())
    );
    assert_eq!(asked(&mut attention, T0 + 700 * MS), None);
}

/// Someone who never leaves is turned to at each call, not their first only
/// (Reviewer 1 on #12786). The call being over asks nothing by itself.
#[test]
fn someone_who_stays_in_view_is_turned_to_at_their_next_call() {
    let called = || Some(("called".to_owned(), "look".to_owned()));
    // Alone, they are held for facing in between. With another person who
    // faces the lamp, that one is the focus in between, and asks no turn.
    for other in [false, true] {
        let mut attention = Attention::new();
        let faces = |caller: Value| {
            let mut faces = vec![caller];
            faces.extend(other.then(|| looking(face("f2", 0.8, 0.1))));
            faces
        };
        look(&mut attention, T0, faces(looking(face("f1", 0.3, 0.3))));
        attention.line_called("first", T0);
        assert_eq!(asked(&mut attention, T0), called(), "other: {other}");
        let over = T0 + CALLED_US + S;
        let caller = face("f1", 0.3, 0.3);
        look(
            &mut attention,
            over,
            faces(if other { caller } else { looking(caller) }),
        );
        let held = if other { "f2" } else { "f1" };
        assert_eq!(focus(&mut attention, over), on(held, Why::Facing));
        assert_eq!(asked(&mut attention, over), None, "other: {other}");
        let again = over + S;
        look(&mut attention, again, faces(looking(face("f1", 0.3, 0.3))));
        attention.line_called("second", again);
        assert_eq!(asked(&mut attention, again), called(), "other: {other}");
        assert_eq!(asked(&mut attention, again + 100 * MS), None);
    }
}

/// One call is one turn. A dancing head loses the caller's face and finds it again, and the same
/// call asked for the head again: it cut the dance they had just asked for. Their next call asks,
/// and so does their next line.
#[test]
fn a_caller_lost_and_found_is_not_turned_to_again_for_the_same_call() {
    let mut attention = Attention::new();
    let why = |attention: &mut Attention, at| asked(attention, at).map(|(why, _)| why);
    let there = || vec![looking(face("f1", 0.3, 0.3))];
    attention.conversation(true);
    // The first sign of the name asks the turn, and the line's call takes over from it.
    look(&mut attention, T0, there());
    attention.name_rising(400, T0);
    assert_eq!(why(&mut attention, T0).as_deref(), Some("called"));
    attention.line_called("dance", T0 + 300 * MS);
    assert_eq!(why(&mut attention, T0 + 300 * MS), None);
    for lost in [T0 + 2 * S, T0 + 6 * S] {
        look(&mut attention, lost, vec![]);
        assert_eq!(why(&mut attention, lost), None);
        look(&mut attention, lost + S, there());
        assert_eq!(focus(&mut attention, lost + S), on("f1", Why::Called));
        assert_eq!(why(&mut attention, lost + S), None, "the same call");
    }
    // Lost once more, and they call again.
    look(&mut attention, T0 + 9 * S, vec![]);
    assert_eq!(why(&mut attention, T0 + 9 * S), None);
    look(&mut attention, T0 + 10 * S, there());
    attention.line_called("again", T0 + 10 * S);
    let again = why(&mut attention, T0 + 10 * S);
    assert_eq!(again.as_deref(), Some("called"));
}

/// Each call by the name is one turn, also while they still talk: a short line can be over before
/// this part has asked anything for it, and one said over the lamp's own words begins no turn. A
/// line turned to as it began is turned to again once it calls: only that turn waits for nobody.
#[test]
fn every_call_is_one_turn_also_while_they_talk() {
    let mut attention = Attention::new();
    let there = || vec![looking(face("f1", 0.3, 0.3))];
    let look_asked = |attention: &mut Attention, at| {
        let args = attention.ask(at, "0f3c-boot")?.action.args;
        Some((args["why"].clone(), args.get("line").cloned()))
    };
    let turn = |why: &str, line: &str| Some((json!(why), Some(json!(line))));
    look(&mut attention, T0, there());
    attention.line_called("first", T0);
    assert_eq!(look_asked(&mut attention, T0), turn("called", "first"));
    attention.conversation(true);
    // Called and settled before the next ask.
    let at = T0 + 4 * S;
    look(&mut attention, at, there());
    attention.line_called("quick", at);
    attention.line_settled("quick");
    assert_eq!(look_asked(&mut attention, at), turn("called", "quick"));
    assert_eq!(look_asked(&mut attention, at + 100 * MS), None, "once");
    // Turned to as the line began, and as it calls.
    let at = T0 + 8 * S;
    look(&mut attention, at, there());
    attention.line_heard("heard", at);
    assert_eq!(look_asked(&mut attention, at), turn("heard", "heard"));
    attention.line_called("heard", at + 200 * MS);
    assert_eq!(
        look_asked(&mut attention, at + 200 * MS),
        turn("called", "heard")
    );
    assert_eq!(look_asked(&mut attention, at + 300 * MS), None, "once");
    // Over the lamp's own words.
    let at = T0 + 12 * S;
    look(&mut attention, at, there());
    attention.lamp_speaks(true);
    attention.line_heard("over", at);
    assert_eq!(look_asked(&mut attention, at), None);
    attention.line_called("over", at + 200 * MS);
    assert_eq!(
        look_asked(&mut attention, at + 200 * MS),
        turn("called", "over")
    );
}

/// A call that is over stays over. The lamp's own words, minutes later, open a talk again, and with it that call
/// came back: the head was taken for it at each line of a skill, and the skill's own move let go as `busy`
/// (37 of 50 on the virtual lamp, 27 Dec).
#[test]
fn a_call_that_is_over_isnt_called_again_by_the_lamps_own_words() {
    let mut attention = Attention::new();
    let looks = |attention: &mut Attention, at| {
        look(attention, at, vec![face("f1", 0.3, 0.3)]);
        let asked = attention.ask(at, "0f3c-boot")?;
        Some(asked.action.args["why"].clone())
    };
    attention.line_called("light", T0);
    attention.conversation(true);
    assert_eq!(looks(&mut attention, T0), Some(json!("called")));
    // As long as they talk it lasts, however long.
    for s in 1..60 {
        assert_eq!(looks(&mut attention, T0 + s * S), None, "{s} s");
    }
    attention.conversation(false);
    for s in 60..120 {
        assert_eq!(looks(&mut attention, T0 + s * S), None, "{s} s");
    }
    // A skill's line: the talk is open while it is said.
    attention.lamp_speaks(true);
    attention.conversation(true);
    assert_eq!(looks(&mut attention, T0 + 120 * S), None);
    attention.lamp_speaks(false);
    assert_eq!(looks(&mut attention, T0 + 123 * S), None);
    // Their next call turns the head as ever.
    attention.line_called("again", T0 + 125 * S);
    assert_eq!(looks(&mut attention, T0 + 125 * S), Some(json!("called")));
}

/// A turn for a call names the call's line, also when the caller is found only once it is over and
/// they say another: `pai-act` then knows whether what plays is its answer. The name's first sign
/// has no line yet.
#[test]
fn a_turn_for_a_call_names_the_line_that_called() {
    let look_asked = |attention: &mut Attention, at| {
        let args = attention.ask(at, "0f3c-boot").unwrap().action.args;
        (args["why"].clone(), args.get("line").cloned())
    };
    let mut attention = Attention::new();
    attention.conversation(true);
    attention.line_called("dance", T0);
    assert!(attention.ask(T0, "0f3c-boot").is_none(), "nobody in view");
    look(&mut attention, T0 + S, vec![looking(face("f1", 0.3, 0.3))]);
    let asked = look_asked(&mut attention, T0 + S);
    assert_eq!(asked, (json!("called"), Some(json!("dance"))));

    let mut attention = Attention::new();
    look(&mut attention, T0, vec![looking(face("f1", 0.3, 0.3))]);
    attention.name_rising(400, T0);
    assert_eq!(look_asked(&mut attention, T0), (json!("called"), None));
}

/// Someone who only faces the lamp is the focus, but no turn: sitting there
/// is no reason to hold the head against the stream's moves.
#[test]
fn someone_who_only_faces_the_lamp_asks_no_turn() {
    let mut attention = Attention::new();
    comes(&mut attention);
    look(&mut attention, T0, vec![face("f1", 0.7, 0.2)]);
    assert!(asked(&mut attention, T0).is_some());
    // f2, looking at the lamp, comes while f1 stays: f2 becomes the focus
    // for facing, which beats f1's arriving, and asks nothing.
    look(
        &mut attention,
        T0 + 250 * MS,
        vec![face("f1", 0.7, 0.2), looking(face("f2", 0.3, 0.2))],
    );
    assert_eq!(focus(&mut attention, T0 + 250 * MS), on("f2", Why::Facing));
    assert_eq!(asked(&mut attention, T0 + 250 * MS), None);
}

/// The same person who left and comes back is turned to again. Each ask's id
/// is its own, and carries the boot.
#[test]
fn someone_who_comes_back_is_turned_to_again_under_a_new_id() {
    let mut attention = Attention::new();
    comes(&mut attention);
    look(&mut attention, T0, vec![face("f1", 0.5, 0.2)]);
    let first = attention.ask(T0, "0f3c-boot").unwrap();
    look(&mut attention, T0 + 2 * S, vec![]);
    assert!(attention.ask(T0 + 2 * S, "0f3c-boot").is_none());
    comes(&mut attention);
    look(&mut attention, T0 + 3 * S, vec![face("f1", 0.5, 0.2)]);
    let again = attention.ask(T0 + 3 * S, "0f3c-boot").unwrap();
    assert_eq!(first.id, format!("attention-0f3cboot-{T0}-1"));
    assert_eq!(again.id, format!("attention-0f3cboot-{}-2", T0 + 3 * S));
}

/// Someone who comes to an empty desk already looking at the lamp has come: they are turned to
/// once, and sitting there facing it asks nothing more (the virtual lamp's first-arrival-awake,
/// 24 Dec: the head never moved).
#[test]
fn someone_who_comes_already_facing_the_lamp_is_turned_to_once() {
    let mut attention = Attention::new();
    let there = || vec![looking(face("f1", 0.3, 0.3))];
    for came in [T0, T0 + 20 * S] {
        comes(&mut attention);
        look(&mut attention, came, there());
        assert_eq!(focus(&mut attention, came), on("f1", Why::Facing));
        assert_eq!(asked(&mut attention, came).unwrap().0, "arrived");
        for later in 1..8 {
            look(&mut attention, came + later * S, there());
            assert_eq!(asked(&mut attention, came + later * S), None, "{later}");
        }
        look(&mut attention, came + 10 * S, vec![]);
        assert_eq!(asked(&mut attention, came + 10 * S), None);
    }
}

/// Somebody at the desk who reads, and looks up again, is not met again
/// (Reviewer 5 on #12831: the camera loses their face for longer than
/// [`GONE_US`] each time). `here` keeps them for a minute, so it tells them from
/// somebody who left and comes back, who is turned to once.
#[test]
fn a_face_that_comes_back_to_a_desk_never_left_asks_no_turn() {
    for facing in [true, false] {
        let there = |track| {
            let seen = face(track, 0.3, 0.3);
            vec![if facing { looking(seen) } else { seen }]
        };
        let mut attention = Attention::new();
        comes(&mut attention);
        look(&mut attention, T0, there("f1"));
        assert_eq!(asked(&mut attention, T0).unwrap().0, "arrived");
        // Out of view for 11 s, twice, and back with another track.
        for (back, track) in [(T0 + 12 * S, "f2"), (T0 + 24 * S, "f3")] {
            look(&mut attention, back - 11 * S, vec![]);
            assert_eq!(asked(&mut attention, back - S), None);
            attention.here(Some(true));
            for later in 0..4 {
                let at = back + later * 250 * MS;
                look(&mut attention, at, there(track));
                assert_eq!(asked(&mut attention, at), None, "{track} {facing}");
            }
            // They look down, then up, in view all along.
            let at = back + S;
            look(&mut attention, at, vec![face(track, 0.3, 0.3)]);
            assert_eq!(asked(&mut attention, at), None, "{track} {facing}");
        }
        // Gone, then somebody comes.
        look(&mut attention, T0 + 30 * S, vec![]);
        assert_eq!(asked(&mut attention, T0 + 90 * S), None);
        comes(&mut attention);
        look(&mut attention, T0 + 100 * S, there("f4"));
        assert_eq!(asked(&mut attention, T0 + 100 * S).unwrap().0, "arrived");
        assert_eq!(asked(&mut attention, T0 + 100 * S + MS), None);
    }
}

/// The eyes can have a face before `here` says that someone came, and `here`
/// can be known late or not at all: one look as they come, none for somebody
/// who was there when this program began.
#[test]
fn a_face_seen_before_here_says_they_came_is_turned_to_as_it_does() {
    let there = || vec![looking(face("f1", 0.3, 0.3))];
    let mut attention = Attention::new();
    attention.here(Some(false));
    look(&mut attention, T0, there());
    assert_eq!(asked(&mut attention, T0), None);
    attention.here(Some(true));
    let at = T0 + 100 * MS;
    assert_eq!(asked(&mut attention, at).unwrap().0, "arrived");
    assert_eq!(asked(&mut attention, at + MS), None);

    let mut attention = Attention::new();
    for (at, here) in [(T0, None), (T0 + 100 * MS, Some(true))] {
        attention.here(here);
        look(&mut attention, at, there());
        assert_eq!(asked(&mut attention, at), None);
    }
}

/// Started again on the same boot, its count begins again but its ids don't:
/// `pai-act` would pass over a turn whose id it has seen.
#[test]
fn a_restart_on_the_same_boot_makes_no_id_twice() {
    let first_turn = |at: u64| {
        let mut attention = Attention::new();
        comes(&mut attention);
        look(&mut attention, at, vec![face("f1", 0.5, 0.2)]);
        attention.ask(at, "0f3c-boot").unwrap()
    };
    let (before, after) = (first_turn(T0), first_turn(T0 + 60 * S));
    assert_ne!(before.id, after.id);
    // The longest id still holds in the contract's 64 bytes.
    first_turn(u64::MAX).check().unwrap();
}

/// Reviewer 1 on #12879: the room makes sounds with no words, hundreds in an
/// hour on the test lamp (hear-m2, c8029332083), and each begins a line. With
/// the stream on a thing, none of them asks a look at whoever faces the lamp
/// nor brings the head back. A mouth seen to speak does both at once, in a
/// line already begun too, and so does a call.
#[test]
fn a_sound_of_the_room_takes_nobody_while_the_stream_is_elsewhere() {
    let mut attention = Attention::new();
    let there = || looking(face("a", 0.3, 0.3));
    look(&mut attention, T0, vec![there()]);
    assert_eq!(asked(&mut attention, T0), None);
    let mut at = T0 + S;
    for sound in 0..20 {
        at = T0 + (1 + 10 * sound) * S;
        attends(&mut attention, at, "s-1", "thing");
        assert!(!follows(&mut attention, at, vec![there()]));
        attention.line_heard(&format!("sound-{sound}"), at);
        assert_eq!(asked(&mut attention, at), None, "a look at {sound}");
        assert!(!follows(&mut attention, at, vec![there()]), "{sound}");
        attention.line_settled(&format!("sound-{sound}"));
    }
    attention.line_heard("l1", at);
    assert_eq!(asked(&mut attention, at), None);
    let at = at + 200 * MS;
    look(&mut attention, at, vec![speaking(there())]);
    attention.line_heard("l1", at);
    assert_eq!(asked(&mut attention, at).unwrap().0, "heard");
    assert!(follows(&mut attention, at, vec![speaking(there())]));
    attention.line_settled("l1");
    let at = at + S;
    attends(&mut attention, at, "s-1", "thing");
    assert!(!follows(&mut attention, at, vec![there()]));
    attention.line_called("l2", at);
    assert_eq!(asked(&mut attention, at).unwrap().0, "called");
    assert!(follows(&mut attention, at, vec![there()]));
}

fn attends(attention: &mut Attention, at: u64, step: &str, to: &str) {
    let said = serde_json::from_value(json!({
        "step": step, "to": to, "since_us": 1,
    }))
    .unwrap();
    attention.attends(&said, at);
}

/// Whether the head follows someone after a look with `faces`.
fn follows(attention: &mut Attention, at: u64, faces: Vec<Value>) -> bool {
    look(attention, at, faces);
    let aim = attention.aim(at);
    assert!(aim.face.is_some(), "whoever is there is always said");
    !aim.let_go
}

/// #12872, piece 4: someone sits at the desk and the stream looks at the mug.
/// The head lets them go and they stay the focus; it comes back for their
/// words, for their call, and when the stream comes back to them.
#[test]
fn while_the_stream_attends_to_a_thing_the_head_does_not_follow_who_is_there() {
    for to in ["thing", "nothing"] {
        let mut attention = Attention::new();
        let there = || looking(face("a", 0.3, 0.3));
        assert!(follows(&mut attention, T0, vec![there()]));
        attends(&mut attention, T0 + S, "s-1", to);
        assert!(!follows(&mut attention, T0 + S, vec![there()]), "{to}");
        assert_eq!(focus(&mut attention, T0 + S), on("a", Why::Facing));
        // Said again each second, however long: still there.
        for second in 2..600 {
            attends(&mut attention, T0 + second * S, "s-1", to);
            assert!(!follows(&mut attention, T0 + second * S, vec![there()]));
        }
        let t = T0 + 600 * S;
        assert!(follows(&mut attention, t, vec![speaking(there())]));
        attends(&mut attention, t + S, "s-1", to);
        assert!(!follows(&mut attention, t + S, vec![there()]));
        attends(&mut attention, t + 2 * S, "s-2", "person");
        assert!(follows(&mut attention, t + 2 * S, vec![there()]));
        attends(&mut attention, t + 3 * S, "s-3", to);
        assert!(!follows(&mut attention, t + 3 * S, vec![there()]));
        // A line nobody's mouth is seen to say may be a sound of the room.
        attention.line_heard("l1", t + 3 * S);
        assert!(!follows(&mut attention, t + 3 * S, vec![there()]));
        attention.name_heard(t + 3 * S);
        assert!(follows(&mut attention, t + 3 * S, vec![there()]));
    }
}

/// Where the thing is goes with the aim, from the picture's middle and with
/// that picture's age, for as long as nothing calls the head back (0.134). It is
/// one look until the stream gives a place in a newer picture.
#[test]
fn the_place_of_the_thing_goes_with_the_aim_until_someone_speaks() {
    let mut attention = Attention::new();
    let said = |step: &str, x: f32| {
        let said: ThoughtAttends = serde_json::from_value(json!({
            "step": step, "to": "thing", "since_us": 1, "seen_at_us": 1, "at": {"x": x, "y": 0.5},
        }))
        .unwrap();
        said.check().unwrap();
        said
    };
    look(&mut attention, T0, vec![]);
    assert_eq!(attention.aim(T0).thing, None);
    attention.attends_aged(&said("s-1", 0.75), Some(1_500 * MS), None, None, T0 + S);
    let thing = |x: f32, age_ms: u32, look: u32| {
        Some(Thing {
            x,
            y: 0.0,
            age_ms,
            look,
            named_ms: None,
        })
    };
    assert_eq!(attention.aim(T0 + S).thing, thing(0.5, 1_500, 1));
    // Said again a second later, its picture is a second older.
    attention.attends_aged(&said("s-1", 0.75), Some(2_500 * MS), None, None, T0 + 2 * S);
    assert_eq!(attention.aim(T0 + 2 * S).thing, thing(0.5, 2_500, 1));
    let there = || looking(face("a", 0.3, 0.3));
    look(&mut attention, T0 + 2 * S, vec![speaking(there())]);
    assert_eq!(attention.aim(T0 + 2 * S).thing, None);
    // They stop, and the stream turns to another thing.
    look(&mut attention, T0 + 9 * S, vec![there()]);
    let _ = attention.aim(T0 + 9 * S);
    attention.attends_aged(&said("s-2", 0.25), Some(S), None, None, T0 + 10 * S);
    look(&mut attention, T0 + 10 * S, vec![there()]);
    let aim = attention.aim(T0 + 10 * S);
    assert_eq!((aim.thing, aim.let_go), (thing(-0.5, 1_000, 2), true));
    // Someone speaks for ten seconds, and the stream names the same thing
    // again, in a picture of now: a new look, at that picture's own age.
    let spoken = T0 + 20 * S;
    for at in 0..10 {
        let at = T0 + (11 + at) * S;
        attention.attends_aged(&said("s-2", 0.25), Some(at - T0 - 9 * S), None, None, at);
        look(&mut attention, at, vec![speaking(there())]);
        assert_eq!(attention.aim(at).thing, None);
    }
    for at in 1..=6 {
        let at = spoken + at * S;
        attention.attends_aged(&said("s-2", 0.25), Some(at - T0 - 9 * S), None, None, at);
        look(&mut attention, at, vec![there()]);
        let _ = attention.aim(at);
    }
    let newer = ThoughtAttends {
        seen_at_us: Some(2),
        said_at_us: Some(3),
        ..said("s-2", 0.5)
    };
    let at = spoken + 8 * S;
    attention.attends_aged(&newer, Some(S), Some(S), None, at);
    look(&mut attention, at, vec![there()]);
    assert_eq!(attention.aim(at).thing, thing(0.0, 1_000, 3));
    attention.attends_aged(&newer, Some(2 * S), Some(2 * S), None, at + S);
    assert_eq!(attention.aim(at + S).thing, thing(0.0, 2_000, 3));
}

/// The stream names the thing it looks at in other words, and where that is isn't known yet: the head stays where it was, and is told of
/// one look for each place found. To nothing, to a person, or a thing named first of all, nothing is kept (#13080, 29 Dec).
#[test]
fn a_thing_not_found_yet_is_not_let_go_of() {
    let said = |step: &str, to: &str, at: Option<f32>| -> ThoughtAttends {
        let mut said = json!({ "step": step, "to": to, "since_us": 1 });
        if let Some(x) = at {
            said["seen_at_us"] = json!(u64::from(step.as_bytes()[2]));
            said["at"] = json!({ "x": x, "y": 0.5 });
        }
        let said: ThoughtAttends = serde_json::from_value(said).unwrap();
        said.check().unwrap();
        said
    };
    let mut attention = Attention::new();
    look(&mut attention, T0, vec![]);
    let mut looks = |step: &str, to: &str, at: Option<f32>, now_us: u64| {
        let age = at.map(|_| S);
        attention.attends_aged(&said(step, to, at), age, None, None, now_us);
        let thing = attention.aim(now_us).thing;
        thing.map(|thing| (thing.x, thing.age_ms, thing.look))
    };
    assert_eq!(
        looks("s-1", "thing", None, T0),
        None,
        "none was found before"
    );
    assert_eq!(
        looks("s-1", "thing", Some(0.75), T0 + S),
        Some((0.5, 1_000, 1))
    );
    // In other words, twice, and then it is found: one look more, which a head that is on it already doesn't turn for.
    assert_eq!(
        looks("s-2", "thing", None, T0 + 2 * S),
        Some((0.5, 2_000, 1))
    );
    assert_eq!(
        looks("s-3", "thing", None, T0 + 3 * S),
        Some((0.5, 3_000, 1))
    );
    assert_eq!(
        looks("s-3", "thing", Some(0.5), T0 + 4 * S),
        Some((0.0, 1_000, 2))
    );
    // To nothing it lets go, and what was before that is over.
    assert_eq!(looks("s-4", "nothing", None, T0 + 5 * S), None);
    assert_eq!(looks("s-5", "thing", None, T0 + 6 * S), None);
    assert_eq!(
        looks("s-5", "thing", Some(0.75), T0 + 7 * S),
        Some((0.5, 1_000, 3))
    );
    assert_eq!(looks("s-6", "person", None, T0 + 8 * S), None);
    // Said no more for longer than a word of the world's lasts: nothing is kept either.
    assert_eq!(
        looks("s-7", "thing", Some(0.75), T0 + 9 * S),
        Some((0.5, 1_000, 4))
    );
    assert_eq!(looks("s-8", "thing", None, T0 + 60 * S), None);
}

/// Someone who comes is looked at: the stream chose the mug before it knew of
/// them. Once it has thought again and still chooses it, the head goes back.
#[test]
fn someone_new_is_looked_at_though_the_stream_attends_to_a_thing() {
    let mut attention = Attention::new();
    look(&mut attention, T0, vec![]);
    let _ = attention.aim(T0);
    attends(&mut attention, T0 + S, "s-1", "thing");
    let came = || face("a", 0.3, 0.3);
    assert!(follows(&mut attention, T0 + 2 * S, vec![came()]));
    attends(&mut attention, T0 + 2 * S, "s-1", "thing");
    assert!(follows(&mut attention, T0 + 2 * S + 100 * MS, vec![came()]));
    attends(&mut attention, T0 + 3 * S, "s-2", "thing");
    assert!(!follows(&mut attention, T0 + 3 * S, vec![came()]));
}

/// A conversation keeps the head with them until it closes, however quiet its
/// end. The stream goes on saying where the mug is at each step meanwhile, so
/// as it closes the head has a place in a picture of now, and one the body can
/// still turn to (Builder 4 on #12887).
#[test]
fn after_a_long_conversation_the_thing_has_a_place_in_a_picture_of_now() {
    let mut attention = Attention::new();
    let there = || vec![looking(face("a", 0.3, 0.3))];
    look(&mut attention, T0, there());
    // They are the focus before the stream turns to the thing.
    attention.aim(T0);
    let say = |attention: &mut Attention, at: u64| {
        let since = at - T0;
        let said: ThoughtAttends = serde_json::from_value(json!({
            "step": "s-1", "to": "thing", "since_us": 1, "said_at_us": since,
            "seen_at_us": since, "at": {"x": 0.75, "y": 0.5},
        }))
        .unwrap();
        said.check().unwrap();
        // Its step began, and its picture was taken, half a second ago.
        attention.attends_aged(&said, Some(500 * MS), Some(500 * MS), None, at);
        look(attention, at, there());
    };
    say(&mut attention, T0 + 2 * S);
    assert!(attention.aim(T0 + 2 * S).thing.is_some());
    attention.conversation(true);
    for at in 3..23 {
        say(&mut attention, T0 + at * S);
        assert_eq!(attention.aim(T0 + at * S).thing, None);
    }
    attention.conversation(false);
    let at = T0 + 23 * S;
    say(&mut attention, at);
    let aim = attention.aim(at);
    assert_eq!(aim.thing.map(|thing| thing.age_ms), Some(500));
    assert!(aim.let_go);
}

/// The same, with the times the stream says: a step that had begun before they
/// came doesn't know of them, though it ends after. The next one saw them, says
/// `still`, and the head goes back to the thing. Someone leaving takes it nowhere.
#[test]
fn the_head_goes_back_to_the_thing_once_a_step_that_saw_them_still_chooses_it() {
    let mut attention = Attention::new();
    let said: ThoughtAttends =
        serde_json::from_value(json!({ "step": "s-1", "to": "thing", "since_us": 1 })).unwrap();
    look(&mut attention, T0, vec![]);
    let came = || vec![face("a", 0.3, 0.3)];
    attention.attends_aged(&said, None, Some(S), None, T0 + S);
    assert!(follows(&mut attention, T0 + 2 * S, came()));
    // Begun a second before they came, and read half a second after.
    let t = T0 + 2 * S + 500 * MS;
    attention.attends_aged(&said, None, Some(1_500 * MS), None, t);
    assert!(follows(&mut attention, t, came()), "it can't know of them");
    let t = T0 + 4 * S;
    look(&mut attention, t - 500 * MS, came());
    attention.attends_aged(&said, None, Some(S), None, t);
    assert!(!follows(&mut attention, t, came()));
    // They leave: nothing calls the head back from the thing.
    look(&mut attention, t + 2 * S, vec![]);
    attention.attends_aged(&said, None, Some(3 * S), None, t + 2 * S);
    assert_eq!(focus(&mut attention, t + 2 * S), (None, None));
    assert!(attention.elsewhere(t + 2 * S));
}

/// A conversation is with a person, and while the lamp speaks it looks at who
/// it speaks to. A stream that stops saying what it attends to holds nothing.
#[test]
fn a_talk_and_a_silent_stream_give_the_head_back() {
    let mut attention = Attention::new();
    let there = || looking(face("a", 0.3, 0.3));
    look(&mut attention, T0, vec![there()]);
    let _ = attention.aim(T0);
    attends(&mut attention, T0 + S, "s-1", "nothing");
    assert!(!follows(&mut attention, T0 + S, vec![there()]));
    attention.conversation(true);
    assert!(follows(&mut attention, T0 + S, vec![there()]));
    attention.conversation(false);
    attention.lamp_speaks(true);
    assert!(follows(&mut attention, T0 + S, vec![there()]));
    attention.lamp_speaks(false);
    assert!(!follows(&mut attention, T0 + S + 100 * MS, vec![there()]));
    assert!(!follows(&mut attention, T0 + 2 * S, vec![there()]));
    assert!(!follows(&mut attention, T0 + 3 * S, vec![there()]));
    assert!(follows(&mut attention, T0 + 5 * S, vec![there()]));
}

/// "I heard you" (the living lamp's piece 2, contract 0.142): someone who has
/// sat there facing the lamp begins a line, without its name. They are looked
/// at from its first sound, once for the line, and again at their next.
#[test]
fn someone_already_there_is_turned_to_as_each_line_of_theirs_begins() {
    let heard = || Some(("heard".to_owned(), "look".to_owned()));
    let mut attention = Attention::new();
    let there = || vec![looking(face("f1", 0.3, 0.3))];
    look(&mut attention, T0, there());
    assert_eq!(asked(&mut attention, T0), None, "facing is no turn");
    attention.take(T0);
    let mut at = T0 + S;
    for line in ["l1", "l2"] {
        look(&mut attention, at, there());
        attention.line_heard(line, at);
        let said = attention.take(at).expect("said at once, not in a second");
        said.check().unwrap();
        assert_eq!(
            (said.why, said.line.as_deref()),
            (Some(Why::Heard), Some(line))
        );
        let request = attention.ask(at, "0f3c-boot").unwrap();
        request.check().unwrap();
        assert_eq!(request.action.args["why"], json!("heard"));
        assert_eq!(request.action.args["line"], json!(line));
        // The turn is said each 100 ms while the line is open: one look.
        attention.line_heard(line, at + 100 * MS);
        assert_eq!(asked(&mut attention, at + 100 * MS), None);
        // It is settled what the line was: they are let go, and the same
        // line said late takes nobody again.
        attention.line_settled(line);
        attention.line_heard(line, at + 200 * MS);
        assert_eq!(focus(&mut attention, at + 200 * MS), on("f1", Why::Facing));
        assert_eq!(asked(&mut attention, at + 200 * MS), None);
        at += S / 2;
    }
    // In an open conversation the one who called stays `called`, and is still
    // looked at as their next line begins.
    attention.conversation(true);
    look(&mut attention, at, there());
    attention.line_called("l3", at);
    assert_eq!(asked(&mut attention, at).unwrap().0, "called");
    attention.line_settled("l3");
    attention.line_heard("l4", at + 100 * MS);
    let said = attention.focus(at + 100 * MS);
    assert_eq!(
        (said.why, said.line.as_deref()),
        (Some(Why::Called), Some("l4"))
    );
    assert_eq!(asked(&mut attention, at + 100 * MS), heard());
}

/// Who says a line is a face that speaks, else one that looks at the lamp;
/// someone only in view may not be the voice at all, so nobody is turned to.
#[test]
fn a_line_is_said_by_the_mouth_that_moves_else_by_who_looks_else_by_nobody() {
    let mut attention = Attention::new();
    let quiet = || face("quiet", 0.8, 0.3);
    comes(&mut attention);
    look(&mut attention, T0, vec![quiet()]);
    assert_eq!(asked(&mut attention, T0).unwrap().0, "arrived");
    attention.line_heard("l1", T0);
    assert_eq!(focus(&mut attention, T0), on("quiet", Why::Arrived));
    assert_eq!(asked(&mut attention, T0), None);
    // One who looks at the lamp is picked first; a mouth seen moving later in
    // the same line corrects it, and is kept when it rests between words.
    let (a, b) = (|| looking(face("a", 0.2, 0.3)), || face("b", 0.7, 0.2));
    let at = T0 + S;
    look(&mut attention, at, vec![a(), b()]);
    attention.line_heard("l2", at);
    assert_eq!(focus(&mut attention, at), on("a", Why::Heard));
    look(&mut attention, at + 200 * MS, vec![a(), speaking(b())]);
    attention.line_heard("l2", at + 200 * MS);
    assert_eq!(focus(&mut attention, at + 200 * MS), on("b", Why::Heard));
    look(&mut attention, at + 400 * MS, vec![a(), b()]);
    attention.line_heard("l2", at + 400 * MS);
    assert_eq!(focus(&mut attention, at + 400 * MS), on("b", Why::Heard));
    // Another line's end is not this one's.
    attention.line_settled("l1");
    assert_eq!(focus(&mut attention, at + 400 * MS), on("b", Why::Heard));
}

/// The motor's sound cut the lamp's own words (finding 1, #11876): over them
/// a line begun turns nobody, and one still open as they end does. The name's
/// first sign has turned the head to them already: no second look for it.
#[test]
fn a_line_turns_nobody_while_the_lamp_speaks_nor_after_its_names_first_sign() {
    let mut attention = Attention::new();
    let there = || vec![looking(face("f1", 0.3, 0.3))];
    look(&mut attention, T0, there());
    attention.lamp_speaks(true);
    attention.line_heard("l1", T0);
    assert_eq!(asked(&mut attention, T0), None);
    attention.lamp_speaks(false);
    attention.line_heard("l1", T0 + 100 * MS);
    assert_eq!(asked(&mut attention, T0 + 100 * MS).unwrap().0, "heard");
    attention.line_settled("l1");
    let at = T0 + S / 2;
    look(&mut attention, at, there());
    attention.name_rising(200, at);
    assert_eq!(asked(&mut attention, at).unwrap().0, "called");
    attention.line_heard("l2", at + 20 * MS);
    assert_eq!(asked(&mut attention, at + 20 * MS), None);
}

/// Its name, said with a mouth that is seen to move, by the smaller of two who look at it. By the time the line is judged the mouth is
/// shut: who said it is known, and isn't guessed anew by who sits nearer (#13080, 29 Dec).
#[test]
fn who_was_seen_to_say_the_line_is_the_caller_when_it_is_judged() {
    let mut attention = Attention::new();
    let small = || looking(face("a", 0.2, 0.2));
    let large = || looking(face("b", 0.7, 0.4));
    look(&mut attention, 0, vec![small(), large()]);
    assert_eq!(focus(&mut attention, 0), on("b", Why::Facing));
    look(&mut attention, 250_000, vec![speaking(small()), large()]);
    attention.line_heard("l-1", 250_000);
    assert_eq!(focus(&mut attention, 250_000), on("a", Why::Heard));
    look(&mut attention, 1_500_000, vec![small(), large()]);
    attention.line_called("l-1", 1_500_000);
    attention.line_settled("l-1");
    assert_eq!(focus(&mut attention, 1_500_000), on("a", Why::Called));
}

/// A sound taken for a line, and nobody's mouth moves: it stays with whom it is with, though a larger face looks at it too. A mouth
/// that moves still says who it is, and a call by its name still goes to the larger one.
#[test]
fn a_sound_is_no_reason_to_turn_to_a_larger_face() {
    let small = || looking(face("a", 0.2, 0.2));
    let large = || looking(face("b", 0.7, 0.4));
    let with_a = || {
        let mut attention = Attention::new();
        look(&mut attention, 0, vec![small()]);
        assert_eq!(focus(&mut attention, 0), on("a", Why::Facing));
        look(&mut attention, 250_000, vec![small(), large()]);
        assert_eq!(focus(&mut attention, 250_000), on("a", Why::Facing));
        attention
    };
    let mut attention = with_a();
    attention.line_heard("l-1", 300_000);
    assert_eq!(focus(&mut attention, 300_000), on("a", Why::Heard));
    attention.line_settled("l-1");
    assert_eq!(focus(&mut attention, 400_000), on("a", Why::Facing));

    let mut attention = with_a();
    look(&mut attention, 500_000, vec![small(), speaking(large())]);
    attention.line_heard("l-1", 500_000);
    assert_eq!(focus(&mut attention, 500_000), on("b", Why::Heard));

    let mut attention = with_a();
    attention.line_called("l-1", 500_000);
    assert_eq!(focus(&mut attention, 500_000), on("b", Why::Called));
}

/// Somebody looks at it, and one look alone says that they don't, or can't tell: it stays with them, though the one beside them looks at it
/// too. A second look that says so is a turn. And who only just looks up is the one who calls (#13080, 29 Dec).
#[test]
fn one_look_alone_is_no_turn() {
    let turned = |id: &str, x: f32, to: Value| with(face(id, x, 0.2), "looking", to);
    let mut attention = Attention::new();
    look(&mut attention, 0, vec![turned("a", 0.2, json!(true))]);
    assert_eq!(focus(&mut attention, 0), on("a", Why::Facing));
    let at_a = [
        json!(true),
        json!(false),
        json!(true),
        json!(null),
        json!(true),
    ];
    for (n, to) in at_a.into_iter().enumerate() {
        let at = 250_000 * (n as u64 + 1);
        look(
            &mut attention,
            at,
            vec![turned("a", 0.2, to), turned("b", 0.7, json!(true))],
        );
        assert_eq!(focus(&mut attention, at), on("a", Why::Facing), "{n}");
    }
    for (at, with) in [(1_750_000, "a"), (2_000_000, "b")] {
        look(
            &mut attention,
            at,
            vec![
                turned("a", 0.2, json!(false)),
                turned("b", 0.7, json!(true)),
            ],
        );
        assert_eq!(focus(&mut attention, at), on(with, Why::Facing), "{at}");
    }

    let mut attention = Attention::new();
    let beside = || turned("b", 0.7, json!(false));
    look(
        &mut attention,
        0,
        vec![turned("a", 0.2, json!(false)), beside()],
    );
    look(
        &mut attention,
        250_000,
        vec![
            turned("a", 0.2, json!(true)),
            with(beside(), "ymax", json!(0.9)),
        ],
    );
    attention.name_rising(300, 250_000);
    assert_eq!(
        focus(&mut attention, 250_000),
        on("a", Why::Called),
        "they look up as they call"
    );
}

/// Somebody at the desk talks with a colleague: the lamp looks up at the first of it and not again at each sentence, until they
/// say something to it, call it or have been away. Whoever else speaks gets their look.
#[test]
fn who_goes_on_talking_with_somebody_else_is_not_looked_at_anew() {
    let two = |talks: Option<&str>| {
        ["a", "b"].map(|id| {
            let one = with(
                face(id, if id == "a" { 0.3 } else { 0.7 }, 0.2),
                "facing",
                json!(false),
            );
            if talks == Some(id) {
                speaking(one)
            } else {
                one
            }
        })
    };
    // Whose sentence each is, whom it was for, whether they are turned to as it begins.
    let lines = [
        ("a", Some(false), true),
        ("a", Some(false), false),
        ("a", None, false),
        ("b", Some(false), true),
        ("b", None, false),
        // What was for the lamp after all is known only behind it, and the next is looked at from its first sound.
        ("a", Some(true), false),
        ("a", Some(false), true),
        ("a", Some(false), false),
    ];
    let mut attention = Attention::new();
    let mut at = T0;
    look(&mut attention, at, two(None).to_vec());
    for (n, (who, the_lamp, turned)) in lines.into_iter().enumerate() {
        let line = format!("l{n}");
        for _ in 0..3 {
            at += 250 * MS;
            look(&mut attention, at, two(Some(who)).to_vec());
            attention.line_heard(&line, at);
        }
        let (track, why) = focus(&mut attention, at);
        let looks =
            track.as_deref() == Some(who) && matches!(why, Some(Why::Heard | Why::Speaking));
        assert_eq!(looks, turned, "{n}: {track:?} {why:?}");
        attention.line_was_for(&line, the_lamp);
        attention.line_settled(&line);
        for _ in 0..3 {
            at += 250 * MS;
            look(&mut attention, at, two(None).to_vec());
        }
    }
    // Called by name it turns to them whatever they talked of, and from then on they are looked at again.
    let says = |attention: &mut Attention, at: u64, line: &str| {
        look(attention, at, two(Some("a")).to_vec());
        attention.line_heard(line, at);
    };
    at += S;
    says(&mut attention, at, "l9");
    attention.line_called("l9", at);
    assert_eq!(focus(&mut attention, at), on("a", Why::Called));
    attention.line_settled("l9");
    // In a talk with the lamp each sentence gets its look, whomever it is for.
    for talk in [true, false] {
        attention.conversation(talk);
        at += 30 * S;
        let [first, next] = ["first", "next"].map(|which| format!("{which}, in a talk: {talk}"));
        says(&mut attention, at, &first);
        focus(&mut attention, at);
        attention.line_was_for(&first, Some(false));
        attention.line_settled(&first);
        at += 250 * MS;
        says(&mut attention, at, &next);
        let turned = attention.line_of("a").as_ref() == Some(&next);
        assert_eq!(turned, talk, "{next}");
    }
    // Whom a line was for is told once the next has begun: it holds for the one after that.
    attention.line_was_for("next, in a talk: false", Some(true));
    at += 250 * MS;
    says(&mut attention, at, "one");
    at += 250 * MS;
    says(&mut attention, at, "two");
    attention.line_was_for("one", Some(false));
    at += 250 * MS;
    says(&mut attention, at, "three");
    assert_eq!(attention.line_of("a"), None);
    // Away for a while, and back: they are news.
    at += 30 * S;
    look(&mut attention, at, vec![]);
    focus(&mut attention, at);
    says(&mut attention, at + S, "back");
    assert_eq!(focus(&mut attention, at + S), on("a", Why::Heard));
}
