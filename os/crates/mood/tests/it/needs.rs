//! The lamp's needs, replayed on scenes (`tests/fixtures/needs/*.jsonl`).
//!
//! A scene is one JSON object a line. The first says what the scene shows
//! and the needs it starts from. Each later line is at a second:
//! - `world`: the `world/state` from then on, read again each second as
//!   pai-world says it;
//! - `asleep`: the lamp is asleep from then, or awake;
//! - `did`: the raised impulse of that skill ended with `did`, as a
//!   `robot/outcome` names it;
//! - `did_in_world`: the same, seen in the kept view's `self.last`;
//! - `expect`: what must hold at that second, after it is decided.
//!
//! The player steps one second at a time, so a scene of hours runs as the
//! lamp would live it, on a clock the test moves.
use pai_mood::needs::{Ended, ImpulseKind, Impulses, NeedsState, Seen};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::PathBuf};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/needs")
}

fn ended_name(ended: Option<Ended>) -> Value {
    match ended {
        None => Value::Null,
        Some(Ended::Said) => json!("said"),
        Some(Ended::Unanswered) => json!("unanswered"),
        Some(Ended::Passed) => json!("passed"),
    }
}

fn raised_id(impulses: &Impulses, skill: &str, scene: &str, at: u64) -> String {
    impulses
        .impulses
        .iter()
        .find(|impulse| impulse.skill == skill)
        .unwrap_or_else(|| panic!("{scene} at {at} s: no {skill} raised to be done"))
        .id
        .clone()
}

fn play(name: &str) {
    let text = fs::read_to_string(fixtures().join(name)).unwrap();
    let mut lines = text.lines().map(|line| {
        serde_json::from_str::<Value>(line).unwrap_or_else(|e| panic!("{name}: {e}: {line}"))
    });
    let head = lines.next().unwrap();
    assert!(
        head["scene"].is_string(),
        "{name}: the first line says the scene"
    );
    let start = &head["start"];
    let mut needs = NeedsState::new("scene", 0).with_levels(
        start["company"].as_f64().unwrap(),
        start["rest"].as_f64().unwrap(),
        start["curiosity"].as_f64().unwrap(),
    );
    let steps: Vec<Value> = lines.collect();
    let end = steps
        .iter()
        .filter_map(|s| s["at_s"].as_u64())
        .max()
        .unwrap();
    let mut world = Value::Null;
    let mut asleep = false;
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut seen_ids = std::collections::BTreeSet::new();
    let mut checked = 0;
    for at in 0..=end {
        needs.advance(at * 1_000_000, asleep);
        let here: Vec<&Value> = steps
            .iter()
            .filter(|s| s["at_s"].as_u64() == Some(at))
            .collect();
        let mut fed = false;
        for step in here.iter().filter(|s| s.get("expect").is_none()) {
            if let Some(next) = step.get("world") {
                world = next.clone();
                needs.world(Seen::from_world(&world));
                fed = true;
            }
            if let Some(value) = step["asleep"].as_bool() {
                asleep = value;
                needs.advance(at * 1_000_000, asleep);
            }
            if let Some(skill) = step["did"].as_str() {
                let id = raised_id(&needs.impulses(), skill, name, at);
                needs.did(&id);
            }
            if let Some(skill) = step["did_in_world"].as_str() {
                let id = raised_id(&needs.impulses(), skill, name, at);
                let mut kept = world.clone();
                kept["self"] = json!({"doing": [], "last": [
                    {"ask": "body-7", "cause": id, "act": "gesture", "outcome": "did"}
                ]});
                needs.world(Seen::from_world(&kept));
                fed = true;
            }
        }
        if !fed && !world.is_null() {
            needs.world(Seen::from_world(&world));
        }
        needs.decide();
        let impulses = needs.impulses();
        for impulse in &impulses.impulses {
            assert_eq!(
                impulse.kind,
                ImpulseKind::Own,
                "{name}: the lamp's own impulse"
            );
            assert!(!impulse.plain && impulse.person.is_none());
            assert!(impulse.until_us > impulse.since_us);
            if seen_ids.insert(impulse.id.clone()) {
                *counts.entry(impulse.skill.clone()).or_default() += 1;
            }
        }
        for step in here.iter().filter_map(|s| s.get("expect")) {
            checked += 1;
            let what = format!("{name} at {at} s");
            let raised = impulses.impulses.first();
            if let Some(want) = step.get("raised") {
                assert_eq!(
                    raised
                        .map(|impulse| json!(impulse.skill))
                        .unwrap_or(Value::Null),
                    *want,
                    "{what}: raised"
                );
            }
            if let Some(words) = step["words"].as_bool() {
                assert_eq!(raised.unwrap().words, words, "{what}: words");
            }
            if let Some(want) = step.get("ended") {
                assert_eq!(ended_name(needs.ended()), *want, "{what}: ended");
            }
            let levels = needs.needs();
            for (need, value) in [
                ("company", levels.company),
                ("rest", levels.rest),
                ("curiosity", levels.curiosity),
            ] {
                if let Some(min) = step[format!("{need}_min")].as_f64() {
                    assert!(
                        f64::from(value) >= min - 1e-6,
                        "{what}: {need} {value} < {min}"
                    );
                }
                if let Some(max) = step[format!("{need}_max")].as_f64() {
                    assert!(
                        f64::from(value) <= max + 1e-6,
                        "{what}: {need} {value} > {max}"
                    );
                }
            }
            if let Some(want) = step["counts"].as_object() {
                for (skill, count) in want {
                    assert_eq!(
                        counts.get(skill).copied().unwrap_or(0),
                        count.as_u64().unwrap(),
                        "{what}: times {skill} was raised"
                    );
                }
            }
        }
    }
    assert!(checked > 0, "{name}: a scene checks something");
}

#[test]
fn every_scene_is_played() {
    let mut names: Vec<String> = fs::read_dir(fixtures())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".jsonl"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 10, "a scene added needs its test below");
}

#[test]
fn a_lean_a_look_and_a_line_once_looked_back() {
    play("lean-look-line.jsonl");
}

#[test]
fn a_lean_nobody_answers_is_the_end_of_it() {
    play("lean-unanswered.jsonl");
}

#[test]
fn a_talk_meets_company() {
    play("talk-meets-company.jsonl");
}

#[test]
fn a_person_leaving_withdraws_the_lean() {
    play("leaves-mid-lean.jsonl");
}

#[test]
fn speaking_first_after_the_look_meets_the_want() {
    play("talk-after-look.jsonl");
}

#[test]
fn only_once_settled_and_never_at_night_or_held() {
    play("waits-to-settle.jsonl");
}

/// The gate holds a step only by its output, asked through
/// `GateHold::holds` (#11791's whole read, point 1).
#[test]
fn the_gate_holds_a_step_only_by_its_output() {
    play("hold-by-output.jsonl");
}

#[test]
fn sleep_meets_rest() {
    play("sleep-meets-rest.jsonl");
}

#[test]
fn a_slide_not_known_is_shut() {
    play("slide-unknown.jsonl");
}

#[test]
fn something_new_meets_curiosity() {
    play("new-meets-curiosity.jsonl");
}

#[test]
fn the_world_view_reads_before_and_after_the_contract() {
    // Today's fields only.
    let today = Seen::from_world(&json!({
        "people_in_view": 1, "facing_lamp": 1, "someone_talking": false,
        "talking_to": "unknown", "conversation_open": false, "muted": false,
        "privacy": "open", "quiet_hours": false
    }));
    assert_eq!(today.open, Some(pai_mood::needs::Open::Settled));
    assert!(today.looked_back && !today.held);
    // The slide read open is the only slide that doesn't hold.
    for privacy in [json!("closed"), json!("unknown"), Value::Null] {
        let seen = Seen::from_world(&json!({
            "people_in_view": 1, "facing_lamp": 1, "someone_talking": false,
            "talking_to": "unknown", "conversation_open": false, "muted": false,
            "privacy": privacy, "quiet_hours": false
        }));
        assert!(seen.held, "privacy {privacy} holds");
    }
    // The grown view: who is here, their line, people facing and near, a hold, `self.last`.
    let grown = Seen::from_world(&json!({
        "people_in_view": 1, "facing_lamp": 1,
        "here": {"someone": true, "since_us": 1},
        "turn": {"state": "pausing", "since_us": 2},
        "people": [{"track": 3, "facing": true, "near": false}],
        "hold": [{"scope": "all", "why": "slide"}],
        "self": {"last": [
            {"ask": "a1", "cause": "c1", "act": "gesture", "outcome": "did"},
            {"ask": "a2", "cause": "c2", "act": "gesture", "outcome": "cut"}
        ]}
    }));
    assert_eq!(grown.open, Some(pai_mood::needs::Open::Paused));
    assert!(
        !grown.looked_back,
        "facing but not near is not looking back"
    );
    assert!(grown.held);
    assert_eq!(grown.done, vec!["a1".to_owned(), "c1".to_owned()]);
}

#[test]
fn ids_are_new_across_restarts_and_carry_no_words() {
    let raise = |session: &str| {
        let mut needs = NeedsState::new(session, 0).with_levels(0.9, 0.0, 0.0);
        let world = json!({"here": {"someone": true, "since_us": 1}, "privacy": "open"});
        for at in 0..=30 {
            needs.advance(at * 1_000_000, false);
            needs.world(Seen::from_world(&world));
            needs.decide();
        }
        needs.impulses().impulses[0].clone()
    };
    let one = raise("0f3a9c21e0d84b77");
    let two = raise("7c11d2aa90b14e03");
    assert_ne!(one.id, two.id);
    assert!(
        one.id.len() <= 64
            && one
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
    );
    assert_eq!(
        one.facts.keys().cloned().collect::<Vec<_>>(),
        vec!["company".to_owned()]
    );
}
