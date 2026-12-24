use super::*;
use serde_json::json;

const NINE: &str = "seeing: desk
listening: voice: please wait
the people: one
the mood: quiet
awareness: 09:10
thought: nothing
habits: nothing
action selection: speak
learning: unchanged";

#[test]
fn labels_are_flexible_but_words_survive() {
    let reply = "```text\r\n1. **Seeing:** desk\r\n2) Listening： voice: please wait
- people: one
* **mood**: quiet
Awareness: 09:10

thought: nothing
habits: nothing
Action_Selection: speak
learning: unchanged
Actions:
- TALK: Nhắc về cuộc hẹn lúc 09:10.
- light: glow {\"level\":2,\"colour\":\"amber\"}
```";
    let parsed = parse(reply).unwrap();
    assert_eq!(
        parse(&format!("Here is the record.\n{reply}")).unwrap(),
        parsed
    );
    assert_eq!(parsed.answers, parse(NINE).unwrap().answers);
    assert_eq!(parsed.actions.len(), 2);
    assert_eq!(parsed.actions[0].kind, Kind::Talk);
    assert_eq!(parsed.actions[0].what, "Nhắc về cuộc hẹn lúc 09:10.");
    assert_eq!(json!(parsed.actions[0].args), json!({}));
    assert_eq!(parsed.actions[1].kind, Kind::Light);
    assert_eq!(parsed.actions[1].what, "glow");
    assert_eq!(
        json!(parsed.actions[1].args),
        json!({"level":2,"colour":"amber"})
    );
}

#[test]
fn every_kind_in_order_and_no_ninth_action() {
    let mut reply = format!("{NINE}\nactions:");
    for name in [
        "body",
        "light",
        "skill",
        "talk",
        "task",
        "note",
        "intention",
    ] {
        reply.push_str(&format!("\n- {name}: example"));
    }
    let actions = parse(&reply).unwrap().actions;
    assert_eq!(
        actions.iter().map(|a| a.kind).collect::<Vec<_>>(),
        [
            Kind::Body,
            Kind::Light,
            Kind::Skill,
            Kind::Talk,
            Kind::Task,
            Kind::Note,
            Kind::Intention
        ]
    );
    reply.push_str("\n- note: second");
    assert_eq!(parse(&reply).unwrap().actions.len(), MOST_ACTIONS);
    assert!(parse(&format!("{reply}\n- note: third")).is_err());
}

#[test]
fn observations_never_dispatch_and_rest_cannot_hide_an_action() {
    for tail in [
        "",
        "\nactions: nothing",
        "\nactions: none",
        "\nactions:\nnone",
        "\nActions: []",
    ] {
        assert!(parse(&format!("{NINE}{tail}")).unwrap().actions.is_empty());
    }
    assert_eq!(
        parse(&format!("{NINE}\nactions: body: nod"))
            .unwrap()
            .actions[0]
            .kind,
        Kind::Body
    );
    for bad in [
        "none\ntalk: no",
        "nothing\n- body: nod",
        "unknown: private",
        "body: nod\n- voice: private",
        "VOICE: private",
        "- unknown: private",
        "body: nod\nnone",
        "body: nod\n- unknown: private",
        "- body:",
        "- light: blue {",
        "note: test {} {}",
        "note: test {\"Not A Code\":1}",
        "talk: bad\tword",
        "body: nod\nactions: none",
    ] {
        let err = parse(&format!("{NINE}\nactions: {bad}")).unwrap_err();
        assert!(!err.to_string().contains("private"));
    }
}

#[test]
fn only_one_body_light_and_talk_but_multiple_notes() {
    for kind in ["body", "light", "talk"] {
        let reply = format!("{NINE}\nactions:\n- {kind}: one\n- note: two\n- {kind}: three");
        assert!(parse(&reply).is_err());
    }
    let reply = format!("{NINE}\nactions:\n- note: one\n- note: two");
    assert_eq!(parse(&reply).unwrap().actions.len(), 2);
}

#[test]
fn accepts_only_bounded_records_and_never_cuts_an_instruction() {
    for bad in [
        "",
        "unlabelled",
        "door: open\nthought: wait",
        "thought: wait\nextra prose",
        "thought: wait\nactions:\n- note: yes\nunknown: private",
        "actions: body: nod",
        "```\nseeing: a",
        "people: a\nthe people: b",
    ] {
        assert!(parse(bad).is_err());
    }
    for (n, valid) in [(160, true), (161, false)] {
        let what = "越".repeat(n);
        assert_eq!(
            parse(&format!("{NINE}\nactions: talk: {what}")).is_ok(),
            valid
        );
        assert_eq!(
            parse(&format!("seeing: {what}"))
                .unwrap()
                .answers
                .seeing
                .len(),
            480
        );
    }
    let args = json!({"value":"x".repeat(1024)});
    assert!(parse(&format!("{NINE}\nactions: skill: run {args}")).is_err());
    let args = json!({"a":1,"b":2,"c":3,"d":4,"e":5,"f":6,"g":7,"h":8,"i":9});
    assert!(parse(&format!("{NINE}\nactions: skill: run {args}")).is_err());
}

// Synthetic desk cases from tests-9674/trial3-answers, 01fee87f43.
// A/B/D are the 120 scored calls. C adds 40 observations. Action selection was prose.
#[test]
fn trial_three_replay() {
    let mut seen = std::collections::BTreeSet::new();
    let mut scored = 0;
    let mut refused = 0;
    let mut accepted_scored = 0;
    for row in include_str!("trial3.jsonl").lines() {
        let case: Value = serde_json::from_str(row).unwrap();
        let id = format!("{} {}", case["arm"], case["case"]);
        assert!(seen.insert(id.clone()));
        scored += usize::from(case["family"] != "C");
        let text = case["text"].as_str().unwrap();
        match parse(text) {
            Ok(record) => {
                accepted_scored += usize::from(case["family"] != "C");
                assert!(record.actions.is_empty(), "{id}");
                assert!(!record.answers.selection.is_empty(), "{id}");
                assert!(!record.answers.learning.is_empty(), "{id}");
            }
            Err(reason) => {
                assert_eq!(case["form_ok"], false, "{id} {reason}");
                refused += 1;
            }
        }
    }
    assert_eq!(accepted_scored, 103);
    assert_eq!((seen.len(), scored, refused), (160, 120, 18));
}
