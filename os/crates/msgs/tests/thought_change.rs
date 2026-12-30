//! Two snapshots as pai-thought receives them. A change must work in both
//! directions, and remain visible even when clocks and sensor values drift.
//! The other half is the event path in pai-thought. A face lost for one
//! look, the ordering of a group and a changing track are poor substitutes
//! for held arrival, departure and distance events. This tests only the
//! snapshot comparison, never whether an event was delivered.
use pai_msgs::{WorldView, world_differs::ToldWorld};
use serde_json::{Value, json};

fn room() -> Value {
    json!({
        "people_in_view":1, "known_in_view":0, "facing_lamp":0, "someone_talking":false,
        "talking_to":"unknown", "voices_recent":1, "conversation_open":true,
        "lamp_last_spoke_ms_ago":3000, "lamp_last_spoke_kind":"answer",
        "window_left_ms":17000, "tasks_running":0, "privacy":"open", "muted":false,
        "quiet_hours":false, "room":"quiet", "at_ms":100000, "seq":1, "watching_s":50,
        "people":[{"track":"f1", "known":false, "near":true, "facing":false,
                   "turned":"away", "speaking":false, "here_s":5}],
        "here":{"someone":true, "since_us":1},
        "heard":{"spoke_ms_ago":4000},
        "seen":{"face_ms_ago":0, "face_at":{"x":0.5,"y":0.4},
                "light":{"dark":false,"since_us":1}},
        "air":{"feel":"fine", "co2_ppm":900, "dust":"not_elevated", "pm2_5_ug_m3":8.0},
        "self":{"light":{"on":true,"colour":"blue","level":3,"whose":"person","drawn":true},
                "timers":{"items":[],"more":0}}
    })
}

fn later() -> Value {
    let mut v = room();
    v["at_ms"] = json!(101000);
    v["seq"] = json!(2);
    v["watching_s"] = json!(51);
    v["window_left_ms"] = json!(16000);
    v["lamp_last_spoke_ms_ago"] = json!(4000);
    v["people"][0]["here_s"] = json!(6);
    v["heard"]["spoke_ms_ago"] = json!(5000);
    v["seen"]["face_at"]["x"] = json!(0.51);
    v["air"]["co2_ppm"] = json!(902);
    v["air"]["pm2_5_ug_m3"] = json!(8.3);
    v
}

fn read(v: Value) -> ToldWorld {
    let w: WorldView = serde_json::from_value(v).unwrap();
    w.check().unwrap();
    ToldWorld::of(&serde_json::to_value(w).unwrap())
}

fn compare(reason: &str, a: Value, b: Value, expected: bool) {
    let (a, b) = (read(a), read(b));
    for (before, after) in [(&a, &b), (&b, &a)] {
        assert_eq!(!before.differs(after).is_empty(), expected, "{reason}");
    }
}

#[test]
fn a_second_later_at_the_same_desk() {
    compare("same", room(), room(), false);
    let mut first = room();
    first["news"] = json!("a face came into view just now");
    let mut next = later();
    next["news"] = json!("a face came into view 1 s ago");
    compare("age in the news", first, next, false);
    compare(
        "time, face position and readings within bands",
        room(),
        later(),
        false,
    );
}

#[test]
fn a_person_turns_speaks_or_leaves() {
    let mut v = later();
    v["facing_lamp"] = json!(1);
    v["people"][0]["facing"] = json!(true);
    v["people"][0]["turned"] = json!("to");
    compare("turn event", room(), v, false);

    let mut v = later();
    v["someone_talking"] = json!(true);
    v["people"][0]["speaking"] = json!(true);
    compare("speaking event", room(), v, false);

    let mut v = later();
    v["people_in_view"] = json!(0);
    v["people"] = json!([]);
    compare("out of view, still here", room(), v.clone(), false);
    let mut gone = v.clone();
    gone["here"]["someone"] = json!(false);
    compare("left", v, gone, true);
}

#[test]
fn two_people_at_the_same_desk() {
    let mut both = room();
    both["people_in_view"] = json!(2);
    both["someone_talking"] = json!(true);
    both["people"][0]["speaking"] = json!(true);
    let mut other = both["people"][0].clone();
    other["track"] = json!("f2");
    other["speaking"] = json!(false);
    both["people"].as_array_mut().unwrap().push(other);
    let mut swapped = both.clone();
    swapped["people"].as_array_mut().unwrap().reverse();
    compare("same people reordered", both.clone(), swapped, false);
    let mut speaker = both.clone();
    speaker["people"][0]["speaking"] = json!(false);
    speaker["people"][1]["speaking"] = json!(true);
    compare("different speaker, same totals", both, speaker, false);
}

#[test]
fn a_talk_closes_or_a_timer_is_changed() {
    let mut v = later();
    v["window_left_ms"] = json!(0);
    v["conversation_open"] = json!(false);
    compare("talk", room(), v, true);

    let mut v = later();
    v["self"]["timers"]["items"] = json!([{
        "id":1, "kind":"timer", "text":"tea", "set_unix_ms":100000,
        "due_unix_ms":160000, "due_local":"1970-01-01T00:02"
    }]);
    compare("timer added", room(), v.clone(), true);
    let mut postponed = v.clone();
    postponed["self"]["timers"]["items"][0]["due_unix_ms"] = json!(220000);
    postponed["self"]["timers"]["items"][0]["due_local"] = json!("1970-01-01T00:03");
    compare("same number, different due time", v, postponed, true);
}

#[test]
fn changes_in_the_room_and_on_the_lamp() {
    for (why, pointer, value) in [
        ("muted", "/muted", json!(true)),
        ("quiet hours", "/quiet_hours", json!(true)),
        ("noise", "/room", json!("busy")),
        ("dark", "/seen/light/dark", json!(true)),
        ("ring", "/self/light/level", json!(4)),
        ("carbon dioxide", "/air/feel", json!("stuffy")),
        ("dust", "/air/dust", json!("dusty")),
        ("air reading lost", "/air", Value::Null),
    ] {
        let mut v = later();
        *v.pointer_mut(pointer).unwrap() = value;
        compare(why, room(), v, true);
    }
}

#[test]
fn a_computers_light_starts_breathing_at_the_same_colour_and_level() {
    let mut first = room();
    first["self"]["light"]["whose"] = json!("computer");
    let mut v = later();
    v["self"]["light"]["whose"] = json!("computer");
    v["self"]["light"]["pattern"] = json!("breathe");
    compare("pattern", first, v, true);
}

#[test]
fn no_one_chose_a_light() {
    let mut v = room();
    v["self"]["light"] = Value::Null;
    let mut glow = later();
    glow["self"]["light"]["whose"] = json!("mood");
    compare("first glow", v.clone(), glow.clone(), false);
    compare("light lost", room(), v, true);
    compare("external light replaced", room(), glow, true);
}

#[test]
fn face_tracking_does_not_start_a_thought_by_itself() {
    let mut a = room();
    let mut b = later();
    a["people"][0]["visit"] = json!({"id":"visit-1-f1"});
    b["people"][0]["visit"] = json!({"id":"visit-1-f1"});
    b["people"][0]["track"] = json!("f2");
    compare("same visit", a.clone(), b.clone(), false);
    b["people"][0]["visit"] = json!({"id":"visit-2-f2"});
    compare("visit edge belongs to events", a.clone(), b, false);
    let mut back = a.clone();
    back["people"][0]["near"] = json!(false);
    compare("distance is a held event", a, back, false);
}

#[test]
fn music_and_a_hand_have_edges_but_time_alone_does_not() {
    let mut a = room();
    a["heard"]["music_playing_s"] = json!(0);
    compare("music begins", room(), a.clone(), true);
    let mut b = later();
    b["heard"]["music_playing_s"] = json!(1);
    compare("music continues", a, b, false);
    let mut first = room();
    first["self"]["hand"] = json!({"pushed":false,"since_us":0});
    let mut next = later();
    next["self"]["hand"] = json!({"pushed":true,"since_us":100000000});
    compare("hand", first, next, true);
}

#[test]
fn which_skill_has_the_ring_matters_but_its_animation_does_not() {
    let mut a = room();
    let mut b = later();
    for v in [&mut a, &mut b] {
        v["self"]["light"]["whose"] = json!("skill");
        v["self"]["light"]["skill"] = json!("one");
    }
    b["self"]["light"]["level"] = json!(5);
    compare("frame", a.clone(), b.clone(), false);
    b["self"]["light"]["skill"] = json!("two");
    compare("owner", a, b, true);
}
