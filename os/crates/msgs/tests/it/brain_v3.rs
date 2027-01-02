//! Brain v3's contract (`docs/brain-v3-contract.md`): each type is written
//! as the contract's shape, reads back, passes over a field it does not
//! know, refuses one it needs, and checks its sense; each topic and ask is
//! declared as the contract says and found by `declaration_of`.
use pai_bus::{Declaration, Kind};
use pai_msgs::*;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Debug};

/// `value` reads as `T`, checks, is written back as `value`, and reads
/// again with an unknown field added. Without each of `needed` it is
/// refused.
fn contract<T>(value: Value, needed: &[&str]) -> T
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    let read: T = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&read).unwrap(), value);
    let mut more = value.clone();
    more["from_a_newer_writer"] = json!(7);
    assert_eq!(serde_json::from_value::<T>(more).unwrap(), read);
    for field in needed {
        let mut less = value.clone();
        less.as_object_mut().unwrap().remove(*field);
        assert!(
            serde_json::from_value::<T>(less).is_err(),
            "read without {field}"
        );
    }
    read
}

fn declared(topic: &str, declaration: Declaration) {
    assert_eq!(declaration_of(topic), Some(declaration), "{topic}");
}

fn posture() -> Value {
    json!({"stand": "standing", "share": 100, "aim": {"yaw_rad": 0.4, "pitch_rad": -0.1},
           "moving": false, "at_us": 5, "since_us": 3,
           "asked": {"share": 30, "at_unix_ms": 1_797_763_919_208u64}, "by_hand": false})
}

#[test]
fn a_lease_is_the_contracts_kept_each_second_and_from_the_body_alone() {
    let held: BodyLease = contract(
        json!({"state": "held", "since_us": 5}),
        &["state", "since_us"],
    );
    assert_eq!((held.state, held.check()), (LeaseState::Held, Ok(())));
    let lost: BodyLease = contract(
        json!({"state": "free", "why": "lapsed", "since_us": 9}),
        &["state", "since_us"],
    );
    assert_eq!(lost.check(), Ok(()));
    let suspended: BodyLease = contract(
        json!({"state": "suspended", "since_us": 7}),
        &["state", "since_us"],
    );
    assert_eq!(suspended.state, LeaseState::Suspended);
    // Only a free body says why; a why is a code; a time is never 0.
    assert!(
        BodyLease {
            why: Some("hand".into()),
            ..held.clone()
        }
        .check()
        .is_err()
    );
    assert!(
        BodyLease {
            why: Some("a hand".into()),
            ..lost.clone()
        }
        .check()
        .is_err()
    );
    assert!(
        BodyLease {
            since_us: 0,
            ..held
        }
        .check()
        .is_err()
    );
    assert_eq!(BodyLease::WRITERS[0].unit, "pai-body.service");
    let declaration = BodyLease::declaration();
    assert_eq!(
        (
            declaration.kind,
            declaration.period_ms,
            declaration.lifespan_ms
        ),
        (Kind::Latest, Some(1_000), Some(3_000))
    );
    declared("body/lease", declaration);
}

/// Stage 1, seam 1: what the body really plays, an ask or a reflex and never both.
#[test]
fn what_the_body_plays_now_is_one_ask_or_one_reflex() {
    let fields = &["since_us"];
    let ask: BodyNow = contract(
        json!({"ask": "step-7-1", "reflex": null, "other": false, "since_us": 9}),
        fields,
    );
    assert_eq!(ask.check(), Ok(()));
    let called: BodyNow = contract(
        json!({"ask": null, "reflex": BodyNow::CALLED, "other": false, "since_us": 9}),
        fields,
    );
    assert_eq!(called.check(), Ok(()));
    let nothing: BodyNow = contract(
        json!({"ask": null, "reflex": null, "other": false, "since_us": 9}),
        fields,
    );
    assert_eq!(nothing.check(), Ok(()));
    let other: BodyNow = contract(
        json!({"ask": null, "reflex": null, "other": true, "since_us": 9}),
        fields,
    );
    assert_eq!(other.check(), Ok(()));
    let sits: BodyNow = contract(
        json!({"ask": null, "reflex": null, "other": false, "since_us": 9, "sits_since_us": 7}),
        fields,
    );
    assert_eq!((sits.check(), sits.sits_since_us), (Ok(()), Some(7)));
    assert_eq!(nothing.arm_seat, None);
    let mut seated: BodyNow = contract(
        json!({"ask": null, "reflex": null, "other": false, "since_us": 9,
            "arm_seat":{"joint":"shoulder","reason":"hot_until_cool","head_hold_us":1_000_000,"since_us":10}}),
        fields,
    );
    assert_eq!(seated.check(), Ok(()));
    seated.arm_seat.as_mut().unwrap().since_us = 0;
    assert!(seated.check().is_err());
    assert_eq!(nothing.stand_motion, None);
    let still: BodyNow = contract(
        json!({"ask": "step-7-1", "reflex": null, "other": false, "since_us": 9, "stand_motion": "still"}),
        fields,
    );
    assert_eq!(still.stand_motion, Some(pai_msgs::StandMotion::Still));
    assert_eq!(still.check(), Ok(()));
    for bad in [
        BodyNow {
            sits_since_us: Some(0),
            ..sits
        },
        BodyNow {
            other: true,
            ..ask.clone()
        },
        BodyNow {
            other: true,
            ..called.clone()
        },
        BodyNow {
            reflex: called.reflex.clone(),
            ..ask.clone()
        },
        BodyNow {
            ask: Some("not an id".into()),
            ..ask.clone()
        },
        BodyNow { since_us: 0, ..ask },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    assert_eq!(BodyNow::WRITERS[0].unit, "pai-body.service");
    declared("body/now", BodyNow::declaration());
}

/// Contract 0.144: readings, and no word for them.
#[test]
fn the_bodys_motors_are_told_as_they_read() {
    let read: BodyMotors = contract(
        json!({"motors": [{"name": "elbow", "temperature_c": 48, "load": 0.25}],
            "folds_at_c": 69}),
        &["motors", "folds_at_c"],
    );
    assert_eq!(read.check(), Ok(()));
    let with = |change: fn(&mut BodyMotors)| {
        let mut said = read.clone();
        change(&mut said);
        said.check()
    };
    assert!(with(|said| said.motors.clear()).is_err());
    assert!(with(|said| said.motors[0].load = 1.5).is_err());
    assert!(with(|said| said.motors[0].name = "the elbow".into()).is_err());
    assert_eq!(BodyMotors::WRITERS[0].unit, "pai-body.service");
    declared("body/motors", BodyMotors::declaration());
}

#[test]
fn a_posture_is_the_contracts_and_kept_each_second() {
    let read: BodyPosture = contract(posture(), &["stand", "share", "aim", "moving", "at_us"]);
    assert_eq!(read.stand, Stand::Standing);
    assert_eq!(read.check(), Ok(()));
    // From a writer before 0.82: no since, no ask, still read.
    let mut older = posture();
    older.as_object_mut().unwrap().remove("since_us");
    older.as_object_mut().unwrap().remove("asked");
    older.as_object_mut().unwrap().remove("by_hand");
    let older: BodyPosture = serde_json::from_value(older).unwrap();
    assert_eq!(
        (older.since_us, older.asked, older.by_hand),
        (0, None, false)
    );
    assert_eq!(older.check(), Ok(()));
    // None asked is written as null.
    let none = BodyPosture {
        asked: None,
        ..read
    };
    assert_eq!(serde_json::to_value(none).unwrap()["asked"], Value::Null);
    for stand in ["folded", "rising", "standing", "folding"] {
        let mut value = posture();
        value["stand"] = json!(stand);
        serde_json::from_value::<BodyPosture>(value).unwrap();
    }
    let mut lying = posture();
    lying["stand"] = json!("lying");
    assert!(serde_json::from_value::<BodyPosture>(lying).is_err());
    for bad in [
        BodyPosture { share: 101, ..read },
        BodyPosture {
            aim: Aim {
                yaw_rad: f64::NAN,
                pitch_rad: 0.0,
            },
            ..read
        },
        BodyPosture {
            aim: Aim {
                yaw_rad: 0.0,
                pitch_rad: 7.0,
            },
            ..read
        },
        BodyPosture { at_us: 0, ..read },
        BodyPosture {
            since_us: 6,
            ..read
        },
        BodyPosture {
            asked: Some(AskedStand {
                share: 0,
                at_unix_ms: 1,
            }),
            ..read
        },
        BodyPosture {
            asked: Some(AskedStand {
                share: 101,
                at_unix_ms: 1,
            }),
            ..read
        },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    let declaration = BodyPosture::declaration();
    assert_eq!(
        (
            declaration.kind,
            declaration.period_ms,
            declaration.lifespan_ms
        ),
        (Kind::Latest, Some(1_000), Some(3_000))
    );
    assert_eq!(BodyPosture::TYPE, "pai_msgs/BodyPosture");
    declared("body/posture", declaration);
}

fn outcome() -> Value {
    json!({"ask": "say-17", "cause": "line-4", "who": "voice", "what": "say",
           "outcome": "cut", "why": "talked_over", "by": "person", "at_us": 9, "took_ms": 1200})
}

#[test]
fn a_talks_outcome_says_how_much_was_heard_and_no_other_does() {
    let mut value = outcome();
    value["heard"] = json!(41);
    let read: RobotOutcome = serde_json::from_value(value).unwrap();
    assert_eq!((read.heard, read.check()), (Some(41), Ok(())));
    let other: RobotOutcome = serde_json::from_value(outcome()).unwrap();
    let written = serde_json::to_value(&other).unwrap();
    assert!(written.get("heard").is_none());
}

#[test]
fn a_talks_piece_is_checked() {
    let piece = |value: Value| {
        let read: pai_msgs::TalkPiece = serde_json::from_value(value).unwrap();
        read.check()
    };
    for good in [
        json!({"talk": "t-1", "n": 1, "text": "Oh, "}),
        json!({"talk": "t-1", "n": 1, "text": "Type 1 2", "withheld": "sign_in"}),
        json!({"talk": "t-1", "n": 2, "marks": [{"id": "m-1", "at": 4}], "ended": "whole"}),
        json!({"talk": "t-1", "n": 1, "ended": "whole"}),
        json!({"talk": "t-1", "n": 3, "ended": "failed", "why": "usage_limit", "back_at": 9}),
    ] {
        assert_eq!(piece(good.clone()), Ok(()), "{good}");
    }
    let long = "a".repeat(pai_msgs::TalkPiece::MOST_BYTES + 1);
    for bad in [
        json!({"talk": "two words", "n": 1, "text": "a"}),
        json!({"talk": "t-1", "n": 0, "text": "a"}),
        json!({"talk": "t-1", "n": 1}),
        json!({"talk": "t-1", "n": 1, "text": "a", "ended": "cut"}),
        json!({"talk": "t-1", "n": 1, "text": "a", "why": "usage_limit"}),
        json!({"talk": "t-1", "n": 1, "text": long}),
    ] {
        assert!(piece(bad.clone()).is_err(), "{bad}");
    }
}

#[test]
fn an_outcome_is_the_contracts_one_event_for_every_actor() {
    let read: RobotOutcome = contract(
        outcome(),
        &["ask", "who", "what", "outcome", "at_us", "took_ms"],
    );
    assert_eq!((read.who, read.outcome), (Actor::Voice, Went::Cut));
    assert_eq!(read.check(), Ok(()));
    for who in ["voice", "body", "light", "actions", "skills", "tasks"] {
        for went in ["did", "dropped", "failed", "cut"] {
            let mut value = outcome();
            value["who"] = json!(who);
            value["outcome"] = json!(went);
            value.as_object_mut().unwrap().remove("by");
            let read: RobotOutcome = serde_json::from_value(value).unwrap();
            assert_eq!(read.check(), Ok(()), "{who} {went}");
        }
    }
    // The cause, why and by are absent when there is nothing to say.
    let plain: RobotOutcome = serde_json::from_value(
        json!({"ask": "a", "who": "body", "what": "move.nod", "outcome": "did",
               "at_us": 1, "took_ms": 0}),
    )
    .unwrap();
    assert_eq!(plain.check(), Ok(()));
    // Written as pai-world's bridge writes one: absent ids as null.
    assert_eq!(serde_json::to_value(&plain).unwrap()["cause"], Value::Null);
    for bad in [
        // A person's words are not an id, a name or a code.
        RobotOutcome {
            ask: "set a timer".into(),
            ..read.clone()
        },
        RobotOutcome {
            what: "Say".into(),
            ..read.clone()
        },
        RobotOutcome {
            why: Some("they talked over it".into()),
            ..read.clone()
        },
        RobotOutcome {
            outcome: Went::Did,
            ..read.clone()
        },
        RobotOutcome {
            by: Some("skill:Hello there".into()),
            ..read.clone()
        },
        RobotOutcome {
            outcome: Went::Failed,
            why: None,
            ..read.clone()
        },
        RobotOutcome {
            at_us: 0,
            ..read.clone()
        },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    // What it changed is said of an act that was done, and stands on its progress and in the list alike.
    for (effect, name) in [
        (Effect::Changed, "changed"),
        (Effect::Already, "already"),
        (Effect::Partly, "partly"),
        (Effect::Nothing, "nothing"),
    ] {
        let done = RobotOutcome {
            outcome: Went::Did,
            why: None,
            by: None,
            effect: Some(effect),
            ..read.clone()
        };
        assert_eq!(done.check(), Ok(()));
        let told = ActProgress::of(&done).unwrap();
        assert_eq!(told.check(), Ok(()));
        assert_eq!(serde_json::to_value(&told).unwrap()["effect"], name);
        assert_eq!(told.end().unwrap().effect, Some(effect));
        assert_eq!(HappenedAct::from(&done).effect, Some(effect));
        assert_eq!(Effect::of_reply(&json!({ "effect": name })), Some(effect));
        let cut = RobotOutcome {
            outcome: Went::Cut,
            ..done
        };
        assert!(cut.check().is_err(), "{name}");
        assert!(ActProgress::of(&cut).unwrap().check().is_err(), "{name}");
    }
    // What it was about, before and after, one of a reply or several, by a number or by words.
    let volume = json!({"thing": "your volume", "was": 60, "now": 50});
    let switch = json!({"thing": "sit-back skill", "was": "on", "now": "off", "kept": false});
    let one = Change::of_reply(&volume);
    let both = Change::of_reply(&json!({"skills": {}, "changes": [volume, switch]}));
    assert_eq!((one.len(), both.len()), (1, 2));
    assert_eq!(
        serde_json::to_value(&both).unwrap(),
        json!([volume, switch])
    );
    assert_eq!(
        Change::in_words(&both).unwrap(),
        "your volume: 60 -> 50; sit-back skill: on -> off, until you start again"
    );
    assert!(Change::of_reply(&json!({"value": 3, "was": 2})).is_empty());
    // One never set says nothing of how it was: the end goes without it, and is told.
    let never_set = json!({"changes": [{"thing": "your pace", "was": " ", "now": "slow"}, volume]});
    assert_eq!(Change::of_reply(&never_set), one);
    for outcome in [Went::Did, Went::Failed] {
        let end = RobotOutcome {
            outcome,
            why: (outcome == Went::Failed).then(|| "not_saved".into()),
            by: None,
            effect: None,
            changes: both.clone(),
            ..read.clone()
        };
        assert_eq!(end.check(), Ok(()));
        let told = ActProgress::of(&end).unwrap();
        assert_eq!(told.end().unwrap().changes, both);
        assert_eq!(HappenedAct::from(&end).changes, both);
        let mut nameless = end;
        nameless.changes[0].thing.clear();
        assert!(nameless.check().is_err());
    }
    let already = json!({"already": true});
    assert_eq!(Effect::of_reply(&already), Some(Effect::Already));
    assert_eq!(Effect::of_reply(&json!({"value": 3})), None);
    // Else by what was and is.
    let step = |was: u8, now: u8| json!({"thing": "your volume", "was": was, "now": now});
    for (changes, effect) in [
        (vec![step(60, 50)], Effect::Changed),
        (vec![step(60, 60)], Effect::Already),
        (vec![step(60, 50), step(60, 60)], Effect::Partly),
    ] {
        assert_eq!(
            Effect::of_reply(&json!({ "changes": changes })),
            Some(effect)
        );
    }
    // `by` is the claim's source: a part, or a skill as `skill:<name>`.
    let outranked = RobotOutcome {
        outcome: Went::Dropped,
        by: Some("skill:hello".into()),
        ..read.clone()
    };
    assert_eq!(outranked.check(), Ok(()));
    // A run that was done, without one of its steps; and no step is undone by being done.
    let light = Undone {
        what: "light".into(),
        outcome: Went::Failed,
        why: "not_reached".into(),
        by: None,
    };
    let danced = |step: Undone| RobotOutcome {
        undone: vec![step],
        ..read.clone()
    };
    assert_eq!(danced(light.clone()).check(), Ok(()));
    for bad in [
        Undone {
            outcome: Went::Did,
            ..light.clone()
        },
        Undone {
            why: "The ring was away".into(),
            ..light.clone()
        },
        Undone {
            what: String::new(),
            ..light
        },
    ] {
        assert!(danced(bad).check().is_err());
    }
    // `by_ask` is that one's ask, left out where there is none.
    assert!(
        serde_json::to_value(&outranked)
            .unwrap()
            .get("by_ask")
            .is_none()
    );
    let by_ask = |id: &str, by: Option<&str>| RobotOutcome {
        by: by.map(Into::into),
        by_ask: Some(id.into()),
        ..outranked.clone()
    };
    assert_eq!(by_ask("a1", Some("mind")).check(), Ok(()));
    assert!(by_ask("a1", None).check().is_err(), "an ask of nobody's");
    assert!(
        by_ask(&outranked.ask, Some("mind")).check().is_err(),
        "its own"
    );
    assert!(
        by_ask("the red one", Some("mind")).check().is_err(),
        "words"
    );
}

#[test]
fn a_turn_is_kept_while_its_line_is_open_and_lapses_after_three_periods() {
    let read: HearingTurn = contract(
        json!({"line": "line-4", "state": "pausing", "since_us": 3}),
        &["line", "state", "since_us"],
    );
    assert_eq!(read.state, TurnState::Pausing);
    assert_eq!(read.check(), Ok(()));
    assert_eq!(read.request, None);
    let numbered: HearingTurn = contract(
        json!({"line": "line-4", "state": "ended", "since_us": 3, "request": 7}),
        &["line", "state", "since_us"],
    );
    assert_eq!(numbered.request, Some(7));
    for state in ["speaking", "pausing", "ended", "resumed"] {
        serde_json::from_value::<HearingTurn>(json!({"line": "l", "state": state, "since_us": 1}))
            .unwrap();
    }
    // That it has none is known of an ended line (0.78) and in a pause, and never which it has.
    for (state, words, fits) in [
        ("ended", false, true),
        ("pausing", false, true),
        ("speaking", false, false),
        ("resumed", false, false),
        ("speaking", true, true),
    ] {
        let turn: HearingTurn = serde_json::from_value(
            json!({"line": "l", "state": state, "since_us": 1, "words": words}),
        )
        .unwrap();
        assert_eq!(turn.check().is_ok(), fits, "{state}");
    }
    assert!(
        HearingTurn {
            since_us: 0,
            ..read.clone()
        }
        .check()
        .is_err()
    );
    assert!(
        HearingTurn {
            line: String::new(),
            ..read
        }
        .check()
        .is_err()
    );
    let declaration = HearingTurn::declaration();
    assert_eq!(
        (
            declaration.kind,
            declaration.period_ms,
            declaration.lifespan_ms
        ),
        (Kind::Latest, None, Some(500))
    );
    declared("hearing/turn", declaration);
}

#[test]
fn a_models_use_says_when_it_opened_and_how_a_reread_ended() {
    let needed = ["model", "open", "why", "request"];
    let opened: SttUse = contract(
        json!({"model": "parakeet", "open": true, "why": "line", "request": 4}),
        &needed,
    );
    let reread: SttUse = contract(
        json!({"model": "nova", "open": false, "why": "reread", "request": 4,
               "from_us": 9, "took_ms": 480, "used": true}),
        &needed,
    );
    assert_eq!((opened.check(), reread.check()), (Ok(()), Ok(())));
    for wrong in [
        SttUse {
            took_ms: Some(1),
            ..opened
        },
        SttUse {
            used: Some(true),
            ..opened
        },
        SttUse {
            from_us: Some(1),
            ..opened
        },
        SttUse {
            took_ms: None,
            ..reread
        },
        SttUse {
            used: None,
            ..reread
        },
    ] {
        assert!(wrong.check().is_err(), "{wrong:?}");
    }
    declared(
        "voice/stt",
        Declaration::new("pai_msgs/SttUse", 1, Kind::Event),
    );
}

#[test]
fn a_line_has_its_words_and_says_why_exactly_when_called() {
    let read: HearingLine = contract(
        json!({"line": "line-4", "final": true, "called": {"open": true, "why": "name"},
               "who": 1, "start_us": 2, "words": "good morning",
               "sound": {"for_ms": 900, "over_room_db": 21}}),
        &["line", "final", "called", "start_us"],
    );
    assert!(read.r#final);
    assert_eq!(read.check(), Ok(()));
    for why in ["name", "window", "touch", "computer"] {
        let line: HearingLine = serde_json::from_value(json!({"line": "l", "final": false,
            "called": {"open": true, "why": why}, "start_us": 1}))
        .unwrap();
        assert_eq!(line.check(), Ok(()));
    }
    // How they sounded as they stopped is of a pause, in hundredths (contract 0.546).
    for (until_us, sure, right) in [
        (Some(3), 12, true),
        (Some(3), 101, false),
        (None, 12, false),
    ] {
        let line: HearingLine = serde_json::from_value(json!({"line": "l", "final": false,
            "called": {"open": false}, "start_us": 1, "words": "good", "until_us": until_us,
            "sound": {"for_ms": 900, "finished": sure}}))
        .unwrap();
        assert_eq!(line.check().is_ok(), right, "{until_us:?} {sure}");
    }
    // From where it was read, when that is before it began (contract 0.623).
    for (from_us, right) in [(0, false), (1, true), (2, true), (3, false)] {
        let line: HearingLine = serde_json::from_value(json!({"line": "l", "final": true,
            "called": {"open": false}, "start_us": 2, "words": "good", "read_from_us": from_us}))
        .unwrap();
        assert_eq!(line.check().is_ok(), right, "{from_us}");
    }
    // Its words so far, while it is still being said (contract 0.158).
    let so_far: HearingLine = serde_json::from_value(json!({"line": "l", "final": false,
        "called": {"open": false}, "start_us": 1, "words": "good"}))
    .unwrap();
    assert_eq!(so_far.check(), Ok(()));
    for (opened, read_as) in [
        ("person", OpenedBy::Person),
        ("touch", OpenedBy::Touch),
        ("computer", OpenedBy::Computer),
        ("typed", OpenedBy::Typed),
    ] {
        let line: HearingLine = serde_json::from_value(json!({"line": "l", "final": false,
            "called": {"open": false}, "start_us": 1, "words": "good", "opened": opened}))
        .unwrap();
        assert_eq!((line.opened, line.check()), (Some(read_as), Ok(())));
        // Who opened it is not who said it: only a typed one nobody said aloud.
        assert_eq!(line.said_aloud().is_some(), opened != "typed", "{opened}");
    }
    let not_called: HearingLine = serde_json::from_value(
        json!({"line": "l", "final": false, "called": {"open": false}, "start_us": 1}),
    )
    .unwrap();
    assert_eq!(not_called.check(), Ok(()));
    // The face of who said it is told beside their place, and a line without says nothing.
    assert_eq!(not_called.face, None);
    let placed: HearingLine = serde_json::from_value(json!({"line": "l", "final": false,
        "called": {"open": false}, "who": 0, "face": "f3", "start_us": 1}))
    .unwrap();
    assert_eq!(
        (placed.face.as_deref(), placed.check()),
        (Some("f3"), Ok(()))
    );
    // Words of self-harm are told as that, and a line without says nothing.
    assert!(!not_called.care);
    assert!(
        serde_json::to_value(&not_called)
            .unwrap()
            .get("care")
            .is_none()
    );
    let care = HearingLine {
        care: true,
        ..not_called
    };
    assert_eq!(serde_json::to_value(&care).unwrap()["care"], json!(true));
    // Words of harm are a care turn's, and only a sound that is over cut an answer.
    let with = |change: fn(&mut HearingLine)| {
        let mut line = care.clone();
        change(&mut line);
        line.check()
    };
    assert_eq!(with(|line| line.harm = true), Ok(()));
    assert!(with(|line| (line.harm, line.care) = (true, false)).is_err());
    let cut = |line: &mut HearingLine| (line.r#final, line.cut_answer) = (true, true);
    assert_eq!(with(cut), Ok(()));
    assert!(with(|line| line.cut_answer = true).is_err());
    let worded = |line: &mut HearingLine| {
        (line.r#final, line.cut_answer) = (true, true);
        line.words = Some("wait".into());
    };
    assert!(with(worded).is_err());
    // A slot is a number: a name is not read as one.
    assert!(
        serde_json::from_value::<HearingLine>(json!({"line": "l", "final": true,
            "called": {"open": false}, "who": "alice", "start_us": 1}))
        .is_err()
    );
    // They said it and have left: their place is somebody else's, their face isn't.
    let left = HearingLine {
        who: None,
        face: Some("f3".into()),
        ..read.clone()
    };
    left.check().unwrap();
    for bad in [
        HearingLine {
            called: Called {
                open: true,
                why: None,
            },
            ..read.clone()
        },
        HearingLine {
            called: Called {
                open: false,
                why: Some(CalledWhy::Touch),
            },
            ..read.clone()
        },
        HearingLine {
            r#final: false,
            ..read.clone()
        },
        HearingLine {
            words: Some(" ".into()),
            ..read.clone()
        },
        // Words not known are none, and known to be so once it is over.
        HearingLine {
            words_unknown: true,
            ..read.clone()
        },
        HearingLine {
            r#final: false,
            words: None,
            sound: None,
            words_unknown: true,
            ..read.clone()
        },
        // A second reading is of a line that is over, and only `none` has no words.
        HearingLine {
            again: Some(ReadAgain::None),
            ..read.clone()
        },
        HearingLine {
            words: None,
            again: Some(ReadAgain::Better),
            ..read.clone()
        },
        HearingLine {
            r#final: false,
            sound: None,
            faced: false,
            again: Some(ReadAgain::Coming),
            ..read.clone()
        },
        HearingLine {
            words: Some("a".repeat(HearingLine::WORDS_MOST + 1)),
            ..read.clone()
        },
        // Whether they faced the lamp is known once it is over.
        HearingLine {
            r#final: false,
            words: None,
            sound: None,
            faced: true,
            ..read.clone()
        },
        // An id that is no code.
        HearingLine {
            who: Some(0),
            face: Some("A face".into()),
            ..read.clone()
        },
        HearingLine {
            start_us: 0,
            ..read
        },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    declared("hearing/line", HearingLine::declaration());
}

/// In a home with two languages a line says in which one its words were read, and what the other reader made of it (0.540).
#[test]
fn a_line_read_in_two_languages_says_which_and_what_the_other_made_of_it() {
    let open = |value: Value| serde_json::from_value::<HearingLine>(value).unwrap();
    let line = json!({"line": "l-7", "final": true, "called": {"open": false}, "start_us": 5,
        "words": "mấy giờ rồi", "again": "better", "language": "vi",
        "other_reading": {"language": "en", "words": "Hey Lamp"}});
    let read = open(line.clone());
    assert_eq!(read.check(), Ok(()));
    assert_eq!(serde_json::to_value(&read).unwrap(), line);
    // At a pause, where the other reader found no word.
    let mut alone = line.clone();
    alone["other_reading"] = Value::Null;
    (alone["final"], alone["until_us"]) = (json!(false), json!(9));
    assert_eq!(open(alone).check(), Ok(()));
    // Whatever clears the words clears both.
    let mut cleared = line.clone();
    (cleared["words"], cleared["again"]) = (Value::Null, json!("none"));
    assert!(open(cleared.clone()).check().is_err());
    cleared["language"] = Value::Null;
    assert!(open(cleared.clone()).check().is_err());
    cleared["other_reading"] = Value::Null;
    assert_eq!(open(cleared).check(), Ok(()));
    for (key, value) in [
        ("language", json!("xx")),
        ("language", json!("en")),
        ("language", Value::Null),
        ("other_reading", json!({"language": "xx", "words": "a"})),
        ("other_reading", json!({"language": "en", "words": " "})),
    ] {
        let mut bad = line.clone();
        bad[key] = value;
        assert!(open(bad.clone()).check().is_err(), "{bad}");
    }
}

/// Where the better reader found no word, the line has none, and what the first reader had stands beside it (0.577).
#[test]
fn a_line_read_again_in_vain_keeps_what_its_first_reader_had() {
    let open = |value: Value| serde_json::from_value::<HearingLine>(value).unwrap();
    let line = json!({"line": "l-7", "final": true, "called": {"open": false}, "start_us": 5,
        "again": "none", "first_words": "and then she said"});
    let read = open(line.clone());
    assert_eq!((read.check(), &read.words), (Ok(()), &None));
    assert_eq!(serde_json::to_value(&read).unwrap(), line);
    for (key, value) in [
        ("again", json!("coming")),
        ("again", Value::Null),
        ("first_words", json!(" ")),
        ("words", json!("and then")),
    ] {
        let mut bad = line.clone();
        bad[key] = value;
        assert!(open(bad.clone()).check().is_err(), "{bad}");
    }
}

/// At a pause an open line's words say until when they are, and the answer names that pause.
#[test]
fn a_pause_is_asked_on_the_open_line_and_answered_on_a_topic_of_its_own() {
    let open = |value: Value| serde_json::from_value::<HearingLine>(value).unwrap();
    let line = json!({"line": "l-7", "final": false, "called": {"open": false},
        "start_us": 5, "words": "What time", "until_us": 9});
    assert_eq!(open(line.clone()).check(), Ok(()));
    assert_eq!(open(line.clone()).until_us, Some(9));
    // A short line can be noticed after its last word.
    let mut short = line.clone();
    short["until_us"] = json!(4);
    assert_eq!(open(short).check(), Ok(()));
    let mut sure = line.clone();
    sure["person_sure"] = json!(4);
    sure["sound"] = json!({"for_ms": 700, "voice": 7, "sure": 99});
    assert_eq!(open(sure).check(), Ok(()));
    for (key, value) in [
        ("person_sure", json!(101)),
        ("final", json!(true)),
        ("words", Value::Null),
        ("until_us", json!(0)),
        // How sure a voice's number is: of a number, and no more than wholly.
        ("sound", json!({"for_ms": 700, "voice": 7, "sure": 101})),
        ("sound", json!({"for_ms": 700, "sure": 99})),
        ("voices", json!([{"of": "l-6", "sure": 99}])),
    ] {
        let mut bad = line.clone();
        bad[key] = value;
        assert!(open(bad).check().is_err(), "{key}");
    }
    for (said, finished) in [
        ("yes", Finished::Yes),
        ("no", Finished::No),
        ("not_known", Finished::NotKnown),
        ("asked", Finished::Asked),
    ] {
        let read: CallPause = contract(
            json!({"line": "l-7", "until_us": 9, "finished": said, "at_us": 12}),
            &["line", "until_us", "finished", "at_us"],
        );
        assert_eq!((read.finished, read.check()), (finished, Ok(())));
        assert!(
            CallPause {
                at_us: 8,
                ..read.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            CallPause {
                until_us: 0,
                ..read
            }
            .check()
            .is_err()
        );
    }
    // For others so far, and waited for or asked about all the same (contract 0.389): it only never ends the line.
    for (finished, right) in [
        ("not_known", true),
        ("no", true),
        ("asked", true),
        ("yes", false),
    ] {
        let said = json!({"line": "l-7", "until_us": 9, "finished": finished, "to_others": true, "at_us": 12});
        let said: CallPause = serde_json::from_value(said).unwrap();
        assert_eq!(said.check().is_ok(), right, "{finished}");
    }
    // Over, and somebody else's: the answer under way stays (contract 0.506).
    for (leaves, finished, right) in [
        ("l-3", "not_known", true),
        ("l-7", "not_known", false),
        ("l-3", "no", false),
        ("", "not_known", false),
    ] {
        let said = json!({"line": "l-7", "until_us": 9, "finished": finished, "leaves": leaves, "at_us": 12});
        let said: CallPause = serde_json::from_value(said).unwrap();
        assert_eq!(said.check().is_ok(), right, "{leaves:?} {finished}");
    }
    // Others spoke on after whoever called: the line isn't over there (contract 0.450).
    let mut follow =
        json!({"line": "l-7", "until_us": 9, "finished": "no", "others_follow": true, "at_us": 12});
    let read: CallPause = contract(follow.clone(), &["line", "until_us", "finished", "at_us"]);
    assert_eq!((read.others_follow, read.check()), (true, Ok(())));
    follow["finished"] = json!("yes");
    let over: CallPause = serde_json::from_value(follow).unwrap();
    assert!(over.check().is_err());
    declared("call/pause", CallPause::declaration());
}

fn verdict() -> Value {
    json!({"line": "l-7", "called": {"open": true, "why": "name"}, "score": 0.9375,
           "waited_ms": 840, "at_us": 5})
}

#[test]
fn a_call_verdict_says_once_per_line_whether_it_was_called_and_why() {
    let read: CallVerdict = contract(verdict(), &["called", "waited_ms", "at_us"]);
    assert_eq!(read.check(), Ok(()));
    assert_eq!(read.called.why, Some(CalledWhy::Name));
    let mut for_me = verdict();
    for_me["called"]["why"] = json!("for_me");
    let for_me: CallVerdict = serde_json::from_value(for_me).unwrap();
    assert_eq!(
        (for_me.check(), for_me.called.why),
        (Ok(()), Some(CalledWhy::ForMe))
    );
    // Not called: no why, and no score when no hearing counted.
    let not: CallVerdict = contract(
        json!({"line": "l-8", "called": {"open": false}, "waited_ms": 2000, "at_us": 6}),
        &["called"],
    );
    assert_eq!(not.check(), Ok(()));
    assert_eq!(read.kind, None);
    for (kind, read_as) in [
        ("start", CallKind::Start),
        ("stop", CallKind::Stop),
        ("pause", CallKind::Pause),
    ] {
        let mut value = verdict();
        value["kind"] = json!(kind);
        let kinded: CallVerdict = contract(value.clone(), &["called", "waited_ms", "at_us"]);
        assert_eq!((kinded.kind, kinded.check()), (Some(read_as), Ok(())));
        // A stop or a pause may come before any line has begun; a call never.
        value.as_object_mut().unwrap().remove("line");
        let lineless: CallVerdict = contract(value, &["called", "waited_ms", "at_us"]);
        assert_eq!(lineless.line, "");
        assert_eq!(
            lineless.check().is_ok(),
            read_as != CallKind::Start,
            "{lineless:?}"
        );
    }
    // Settled (contract 0.114): of a line it names, for sure, a computer's too.
    let mut settled = verdict();
    settled["settled"] = json!(true);
    let settled: CallVerdict = contract(settled, &["called", "waited_ms", "at_us"]);
    assert!(settled.settled && !read.settled);
    assert!(!read.name_confirmed);
    assert!(
        serde_json::to_value(&read)
            .unwrap()
            .get("name_confirmed")
            .is_none()
    );
    let mut seems = read.clone();
    seems.called = serde_json::from_value(json!({"open": false})).unwrap();
    (seems.kind, seems.seems_for_it) = (None, true);
    assert_eq!(seems.check(), Ok(()));
    let mut known = seems.clone();
    known.settled = true;
    assert!(known.check().is_err(), "settled, it is known");
    seems.called = serde_json::from_value(json!({"open": true, "why": "for_me"})).unwrap();
    assert!(seems.check().is_err(), "called, it is known");
    let mut named = settled.clone();
    named.name_confirmed = true;
    assert_eq!(named.check(), Ok(()));
    assert!(serde_json::to_value(&named).unwrap()["name_confirmed"] == true);
    named.settled = false;
    assert!(named.check().is_err());
    named.settled = true;
    named.called.why = Some(CalledWhy::Typed);
    assert!(named.check().is_err());
    let computers = CallVerdict {
        called: Called {
            open: true,
            why: Some(CalledWhy::Computer),
        },
        ..settled.clone()
    };
    assert_eq!((settled.check(), computers.check()), (Ok(()), Ok(())));
    let nobodys = CallVerdict {
        line: String::new(),
        kind: Some(CallKind::Stop),
        ..settled
    };
    assert!(nobodys.check().is_err());
    let mut no_line = verdict();
    no_line.as_object_mut().unwrap().remove("line");
    let no_line: CallVerdict = serde_json::from_value(no_line).unwrap();
    assert!(no_line.check().is_err());
    let mut unknown = verdict();
    unknown["kind"] = json!("Stop");
    assert!(serde_json::from_value::<CallVerdict>(unknown).is_err());
    for bad in [
        CallVerdict {
            called: Called {
                open: true,
                why: None,
            },
            ..read.clone()
        },
        CallVerdict {
            called: Called {
                open: true,
                why: Some(CalledWhy::Computer),
            },
            ..read.clone()
        },
        CallVerdict {
            score: Some(1.2),
            ..read.clone()
        },
        CallVerdict {
            score: Some(f32::NAN),
            ..read.clone()
        },
        CallVerdict {
            line: String::new(),
            ..read.clone()
        },
        CallVerdict { at_us: 0, ..read },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    declared("call/verdict", CallVerdict::declaration());
    declared("voice/phrase", pai_msgs::VoicePhrase::declaration());
    declared("voice/sentence", pai_msgs::VoiceSentence::declaration());
    declared("voice/saying", pai_msgs::VoiceSaying::declaration());
    declared("voice/now", pai_msgs::VoiceNow::declaration());
    declared("voice/care", pai_msgs::VoiceCare::declaration());
}

fn reminder() -> Value {
    json!({"id": "imp-1", "skill": "reminders", "kind": "owed", "words": true,
           "plain": true, "person": 0, "since_us": 10, "until_us": 90,
           "facts": {"late_s": 30.5, "repeat": false, "due": "now"}})
}

#[test]
fn impulses_are_kept_while_any_stands_and_carry_facts_not_words() {
    let read: Impulses = contract(
        json!({"impulses": [reminder(),
            {"id": "imp-2", "skill": "hello", "kind": "moment", "words": true,
             "since_us": 10, "until_us": 20}]}),
        &["impulses"],
    );
    assert_eq!(read.check(), Ok(()));
    let owed = &read.impulses[0];
    assert_eq!(owed.kind, ImpulseKind::Owed);
    assert_eq!(owed.facts["late_s"], Fact::Number(30.5));
    assert_eq!(owed.facts["repeat"], Fact::Flag(false));
    assert_eq!(owed.facts["due"], Fact::State("now".into()));
    for field in ["id", "skill", "kind", "words", "since_us", "until_us"] {
        let mut less = reminder();
        less.as_object_mut().unwrap().remove(field);
        assert!(serde_json::from_value::<Impulse>(less).is_err(), "{field}");
    }
    let one = |impulse: Impulse| Impulses {
        impulses: vec![impulse],
    };
    let mut words_as_a_fact = owed.facts.clone();
    words_as_a_fact.insert("note".into(), Fact::State("call your mother".into()));
    let mut many = BTreeMap::new();
    for n in 0..=FACTS_MOST {
        many.insert(format!("f{n}"), Fact::Number(1.0));
    }
    // Contract 0.8: a moment with a plain way (the hello) may be plain too.
    assert_eq!(
        one(Impulse {
            kind: ImpulseKind::Moment,
            ..owed.clone()
        })
        .check(),
        Ok(())
    );
    for bad in [
        one(Impulse {
            kind: ImpulseKind::Own,
            ..owed.clone()
        }),
        one(Impulse {
            words: false,
            ..owed.clone()
        }),
        one(Impulse {
            skill: "Reminders".into(),
            ..owed.clone()
        }),
        one(Impulse {
            until_us: 9,
            ..owed.clone()
        }),
        one(Impulse {
            facts: words_as_a_fact,
            ..owed.clone()
        }),
        one(Impulse {
            facts: many,
            ..owed.clone()
        }),
        Impulses {
            impulses: vec![owed.clone(), owed.clone()],
        },
        Impulses {
            impulses: vec![owed.clone(); Impulses::MOST + 1],
        },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    // Contract 0.3: no words travel. A plain is a yes or no; words in its
    // place are refused, and null or absent reads as no.
    let mut words = reminder();
    words["plain"] = json!("It's time for your call.");
    assert!(serde_json::from_value::<Impulse>(words).is_err());
    let mut null = reminder();
    null["plain"] = Value::Null;
    assert!(!serde_json::from_value::<Impulse>(null).unwrap().plain);
    let not_plain = Impulse {
        plain: false,
        ..owed.clone()
    };
    assert!(
        !serde_json::to_string(&not_plain).unwrap().contains("plain"),
        "a no is left out"
    );
    let declaration = Impulses::declaration();
    assert_eq!(
        (
            declaration.kind,
            declaration.period_ms,
            declaration.lifespan_ms
        ),
        (Kind::Latest, None, Some(3_000))
    );
    declared("skills/impulses", declaration);
}

#[test]
fn an_impulse_decision_is_todays_decision_with_the_contracts_fields() {
    let go = ImpulseDecision::new(
        "imp-1",
        ImpulseVerdict::Go,
        "opening",
        Opening::Settled,
        Some((DecisionTo::Mind, 2_500)),
        3,
    );
    assert_eq!(go.check(), Ok(()));
    let value = serde_json::to_value(&go).unwrap();
    assert_eq!(value["about"], "impulse");
    assert_eq!(value["choice"], "go");
    assert_eq!(value["impulse"], "imp-1");
    assert_eq!(value["verdict"], "go");
    assert_eq!(value["to"], "mind");
    assert_eq!(value["opening"], "settled");
    assert_eq!(value["deadline_ms"], 2_500);
    let read: ImpulseDecision = contract(value.clone(), &["impulse", "verdict", "why", "opening"]);
    assert_eq!(read, go);
    // Today's readers read it as theirs.
    let today: Decision = serde_json::from_value(value).unwrap();
    assert_eq!(today, go.decision);
    assert_eq!(today.check(), Ok(()));
    // Today's decisions are not impulse decisions.
    let attention = json!({"about": "attention", "choice": "answer", "probability": 0.9,
        "answers": {}, "by": "rule", "took_ms": 1, "shadow": false});
    assert!(serde_json::from_value::<ImpulseDecision>(attention).is_err());
    let wait = ImpulseDecision::new(
        "imp-2",
        ImpulseVerdict::Wait,
        "busy",
        Opening::Busy,
        None,
        0,
    );
    assert_eq!(wait.check(), Ok(()));
    let dropped = ImpulseDecision::new(
        "imp-3",
        ImpulseVerdict::Dropped,
        "too_late",
        Opening::Away,
        None,
        0,
    );
    assert_eq!(dropped.check(), Ok(()));
    let mut not_about = go.clone();
    not_about.decision.about = "hello".into();
    let mut other_choice = go.clone();
    other_choice.decision.choice = "wait".into();
    for bad in [
        not_about,
        other_choice,
        ImpulseDecision {
            to: None,
            ..go.clone()
        },
        ImpulseDecision {
            deadline_ms: None,
            ..go.clone()
        },
        ImpulseDecision {
            to: Some(DecisionTo::Skill),
            ..wait.clone()
        },
        ImpulseDecision {
            why: "it was busy".into(),
            ..wait
        },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    assert_eq!(ImpulseDecision::TYPE, Decision::TYPE);
    declared("policy/decisions", ImpulseDecision::declaration());
}

#[test]
fn a_mind_decision_names_acts_and_never_words() {
    let read: MindDecision = contract(
        json!({"id": "mind-1", "cause": "line", "cause_id": "line-4",
               "acts": [{"actor": "voice", "verb": "say"},
                        {"actor": "body", "verb": "nod", "setting": "small"}],
               "said": true}),
        &["id", "cause", "cause_id", "said"],
    );
    assert_eq!(read.check(), Ok(()));
    let quiet: MindDecision = serde_json::from_value(json!({"id": "m", "cause": "moment",
        "cause_id": "imp-1", "said": false, "quiet": "busy"}))
    .unwrap();
    assert_eq!(quiet.check(), Ok(()));
    assert!(quiet.acts.is_empty());
    // Only a line's words or acts say that the talk's model answered (0.246).
    let line = |said: bool, acts: &[pai_msgs::MindAct], quiet: Option<&str>| MindDecision {
        said,
        acts: acts.to_vec(),
        quiet: quiet.map(str::to_owned),
        models: vec!["a-model".to_owned()],
        ..read.clone()
    };
    assert!(line(true, &[], None).model_answered());
    // "Sorry, my thoughts are slow just now": the lamp's own, as no model answered.
    let own = MindDecision {
        models: Vec::new(),
        ..line(true, &[], None)
    };
    assert_eq!(own.check(), Ok(()));
    assert!(
        !own.model_answered() && own.answered(),
        "they were told something"
    );
    assert!(line(false, &read.acts, Some("acted")).model_answered());
    let nothing = line(false, &[], Some("model_failed"));
    assert!(!nothing.model_answered() && !nothing.answered());
    let moment = MindDecision {
        cause: pai_msgs::MindCause::Moment,
        ..line(true, &[], None)
    };
    assert!(!moment.model_answered());
    let act = read.acts[1].clone();
    // All its acts, however many: a long story marks a move at many of its lines (hear-m2's, 24 Dec).
    let story = MindDecision {
        acts: vec![act.clone(); 19],
        ..read.clone()
    };
    assert_eq!(story.check(), Ok(()));
    // Why it put the lamp to sleep (0.622), also where it said nothing.
    let slept = MindDecision {
        sleeps: Some(pai_msgs::Sleeps::Unheard),
        ..line(false, &[], Some("no_words"))
    };
    assert_eq!(slept.check(), Ok(()));
    assert_eq!(
        serde_json::to_value(&slept).unwrap()["sleeps"],
        json!("unheard")
    );
    for bad in [
        MindDecision {
            cause: pai_msgs::MindCause::Moment,
            ..slept
        },
        MindDecision {
            quiet: Some("busy".into()),
            ..read.clone()
        },
        MindDecision {
            quiet: Some("they were busy".into()),
            said: false,
            ..read.clone()
        },
        MindDecision {
            acts: vec![MindAct {
                setting: Some("a little nod".into()),
                ..act
            }],
            ..read.clone()
        },
        MindDecision {
            also: vec![String::new()],
            ..read.clone()
        },
        MindDecision {
            says: vec![String::new()],
            ..read.clone()
        },
        MindDecision {
            models: vec!["a model".into()],
            ..read.clone()
        },
        MindDecision {
            over: Some(pai_msgs::AnswerOver::Whole),
            said: false,
            ..read.clone()
        },
        MindDecision {
            over: Some(pai_msgs::AnswerOver::Cut),
            ..moment
        },
        MindDecision {
            cause_id: String::new(),
            ..read
        },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    serde_json::from_value::<MindDecision>(json!({"id": "m", "cause": "repair",
        "cause_id": "say-1", "said": false}))
    .unwrap();
    declared("mind/decision", MindDecision::declaration());
}

fn state() -> Value {
    json!({"people_in_view": 1, "known_in_view": 1, "facing_lamp": 1, "someone_talking": false,
           "talking_to": "unknown", "voices_recent": 0, "conversation_open": false,
           "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
           "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1})
}

fn view() -> Value {
    let mut value = state();
    let more = json!({
        "unknown": [],
        "people": [{"track": "f1", "known": true, "familiar": "regular", "near": true,
                    "facing": true, "speaking": false, "here_s": 600}],
        "here": {"someone": true, "since_us": 2},
        "turn": {"state": "pausing", "since_us": 4},
        "self": {"doing": [{"who": "body", "what": "breath", "since_us": 3}], "last": [{"ask": "say-3", "cause": "imp-1", "act": "say", "outcome": "did"}],
                 "health": "ok", "posture": {"stand": "standing", "share": 100, "since_us": 0, "asked": null,
                             "by_hand": false},
                 "waiting": [{"kind": "mind", "since_us": 4}],
                 "hand": {"pushed": true, "since_us": 5},
                 "motors": {"motors": [{"name": "elbow", "temperature_c": 48, "was_c": 37}], "folds_at_c": 69},
                 "light": {"on": true, "colour": "blue", "level": 3, "pattern": "breathe",
                           "whose": "skill", "skill": "calm", "ask": "run-4", "since_us": 6,
                           "drawn": true}},
        "touch": {"kind": "stroke", "ms_ago": 2000},
        "air": {"feel": "fine", "co2_ppm": 900},
        "hold": [{"scope": "speak", "why": "quiet_hours"}],
        "heard": {"laughed_ms_ago": 1500, "called_ms_ago": 700},
        "seen": {"raised_hand_ms_ago": 900, "face_ms_ago": 90000, "face_at": {"x": 0.5, "y": 0.25}},
        "watching_s": 4200
    });
    for (key, field) in more.as_object().unwrap() {
        value[key] = field.clone();
    }
    value
}

#[test]
fn the_world_view_is_todays_state_with_the_additions_beside_it() {
    let read: WorldView = contract(view(), &["seq", "people_in_view"]);
    assert_eq!(read.check(), Ok(()));
    assert!(read.here.unwrap().someone);
    assert_eq!(read.turn.unwrap().state, TurnState::Pausing);
    let lamp = read.lamp.as_ref().unwrap();
    assert_eq!(lamp.posture.unwrap().stand, Stand::Standing);
    assert_eq!(
        lamp.hand,
        Some(SelfHand {
            pushed: true,
            since_us: 5
        })
    );
    // Today's readers read a view as today's state.
    let today: WorldState = serde_json::from_value(view()).unwrap();
    assert_eq!(today, read.state);
    // A view reads today's state, with nothing added, and writes it back
    // as it was.
    let bare: WorldView = serde_json::from_value(state()).unwrap();
    assert_eq!(bare, WorldView::from_state(today));
    let mut said = state();
    said["unknown"] = json!([]);
    assert_eq!(serde_json::to_value(&bare).unwrap(), said);
    let with = |change: &dyn Fn(&mut WorldView)| {
        let mut view = read.clone();
        change(&mut view);
        view
    };
    for bad in [
        with(&|v| v.people = vec![v.people[0].clone(); 2]),
        with(&|v| {
            v.people = (0..5)
                .map(|n| WorldPerson {
                    track: format!("f{n}"),
                    ..v.people[0].clone()
                })
                .collect()
        }),
        with(&|v| v.people[0].known = false),
        with(&|v| {
            let mut second = v.people[0].clone();
            second.track = "f99".into();
            v.people[0].ids = vec!["f9".into()];
            second.ids = vec!["f9".into()];
            v.people = vec![v.people[0].clone(), second];
        }),
        with(&|v| v.lamp.as_mut().unwrap().posture.as_mut().unwrap().share = 101),
        with(&|v| {
            let last = v.lamp.as_ref().unwrap().last[0].clone();
            v.lamp.as_mut().unwrap().last = vec![last; 9]
        }),
        with(&|v| v.lamp.as_mut().unwrap().last[0].ask = "no id".into()),
        with(&|v| v.lamp.as_mut().unwrap().last[0].cause = Some(String::new())),
        with(&|v| v.hold[0].why = String::new()),
        with(&|v| v.state.seq = 0),
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    assert_eq!(WorldView::TYPE, WorldState::TYPE);
    declared("world/state", WorldView::declaration());
}

#[test]
fn the_worlds_events_the_notes_and_the_gate_are_the_contracts() {
    let event: WorldEvent = contract(
        json!({"kind": "arrived", "at_us": 4, "ref": "f1"}),
        &["kind", "at_us"],
    );
    assert_eq!(event.check(), Ok(()));
    for kind in [
        "arrived",
        "left",
        "paused",
        "touch",
        "outcome",
        "hand_on",
        "hand_off",
        "face_came",
        "face_gone",
        "known",
        "facing",
        "facing_away",
        "near",
        "moved_back",
        "talking",
        "talking_over",
        "conversation",
        "conversation_over",
        "room_quiet",
        "room_busy",
        "air",
        "task_began",
        "task_ended",
        "muted",
        "unmuted",
        "slide_shut",
        "slide_open",
        "quiet_hours",
        "quiet_hours_over",
        "health",
        "laughed",
        "called",
        "faced_line",
        "hand_raised",
        "sudden_sound",
    ] {
        let event: WorldEvent = serde_json::from_value(json!({"kind": kind, "at_us": 1})).unwrap();
        assert_eq!(
            event.kind.is_the_lamps_own(),
            kind == "outcome" || kind == "task_began"
        );
        assert_eq!(
            event.kind.starts_a_step(),
            [
                "arrived",
                "left",
                "face_came",
                "known",
                "facing",
                "touch",
                "called",
                "laughed",
                "faced_line",
                "hand_raised",
                "sudden_sound"
            ]
            .contains(&kind),
            "{kind}"
        );
    }
    // When it began to be so (contract 0.115): never after it is told, and an
    // older pai-world doesn't say it.
    assert_eq!(event.since_us, None);
    for (since, fine) in [(event.at_us, true), (event.at_us + 1, false)] {
        let told = WorldEvent {
            since_us: Some(since),
            ..event.clone()
        };
        assert_eq!(told.check().is_ok(), fine, "{since}");
    }
    assert!(WorldEvent { at_us: 0, ..event }.check().is_err());
    declared("world/events", WorldEvent::declaration());

    let senses: GateSenses = contract(json!({"open": false, "why": "slide"}), &["open"]);
    assert_eq!(senses.check(), Ok(()));
    assert_eq!(
        GateSenses {
            open: true,
            why: None,
            name: false,
        }
        .check(),
        Ok(())
    );
    assert!(
        GateSenses {
            open: false,
            why: None,
            name: false,
        }
        .check()
        .is_err()
    );
    let hold: GateHold = contract(
        json!({"scopes": ["speak", "move"], "why": "sleep"}),
        &["scopes"],
    );
    assert_eq!(hold.check(), Ok(()));
    assert_eq!(
        GateHold {
            scopes: vec![],
            why: None,
            word_us: None,
            told_to_wait: None,
        }
        .check(),
        Ok(())
    );
    assert!(
        GateHold {
            why: None,
            ..hold.clone()
        }
        .check()
        .is_err()
    );
    assert!(
        GateHold {
            scopes: vec!["Speak".into()],
            ..hold
        }
        .check()
        .is_err()
    );
    for (topic, declaration, every, lasts) in [
        ("gate/senses", GateSenses::declaration(), 500, 1_500),
        ("gate/hold", GateHold::declaration(), 1_000, 3_000),
    ] {
        assert_eq!(
            (
                declaration.kind,
                declaration.period_ms,
                declaration.lifespan_ms
            ),
            (Kind::Latest, Some(every), Some(lasts))
        );
        declared(topic, declaration);
    }
}

#[test]
fn a_stop_is_asked_on_act_request_and_by_the_gate_alone() {
    let stop: GateStop = contract(
        json!({"id": "line-7", "by": "said", "at_us": 9}),
        &["id", "by", "at_us"],
    );
    assert_eq!(stop.check(), Ok(()));
    let touch: GateStop = contract(
        json!({"id": "touch-1", "by": "touch", "at_us": 9}),
        &["id", "by", "at_us"],
    );
    assert_eq!(touch.by, StopBy::Touch);
    assert!(
        GateStop {
            at_us: 0,
            ..stop.clone()
        }
        .check()
        .is_err()
    );
    assert!(
        GateStop {
            id: "a line".into(),
            ..stop.clone()
        }
        .check()
        .is_err()
    );
    assert!(stop.fresh(9 + 999_999) && !stop.fresh(9 + 1_000_000));
    assert_eq!(GateStop::WRITERS, GateSenses::WRITERS);
    // Since 0.151: one message for every reader, the same stop on both sides.
    for (stop, what, said_us) in [(&stop, "said", 9), (&touch, "touch", 9)] {
        let asks = stop.asks();
        assert_eq!(asks.check(), Ok(()));
        assert_eq!(
            (asks.action.what.as_str(), asks.said_us),
            (what, Some(said_us))
        );
        assert_eq!(pai_msgs::rank(asks.from), 1);
        let read = GateStop::of(&asks).expect("a stop");
        assert_eq!((&read.id, read.by, read.said()), (&stop.id, stop.by, 9));
        assert!(asks.action.answers.is_none());
        // Nobody else's, none without its time, and the gate asks nothing else.
        let mut thought = asks.clone();
        thought.from = ActFrom::Thought;
        let mut timeless = asks.clone();
        timeless.said_us = None;
        let mut later = asks.clone();
        later.said_us = Some(10);
        let mut nod = asks.clone();
        nod.action.kind = ActionKind::Body;
        let mut shout = asks.clone();
        shout.action.what = "shout".into();
        for wrong in [thought, timeless, later, nod, shout] {
            assert!(wrong.check().is_err(), "{wrong:?}");
        }
    }
    let gate = GateStop::WRITERS[0];
    assert!(pai_msgs::ActRequest::WRITERS.contains(&gate));
}

#[test]
fn each_ask_is_declared_as_the_bus_declares_a_service() {
    for (service, stem, request, reply) in [
        (
            MindHearRequest::SERVICE,
            MindHearRequest::STEM,
            (
                MindHearRequest::TOPIC,
                MindHearRequest::TYPE,
                MindHearRequest::declaration(),
            ),
            (
                MindHearReply::TOPIC,
                MindHearReply::TYPE,
                MindHearReply::declaration(),
            ),
        ),
        (
            MindMomentRequest::SERVICE,
            MindMomentRequest::STEM,
            (
                MindMomentRequest::TOPIC,
                MindMomentRequest::TYPE,
                MindMomentRequest::declaration(),
            ),
            (
                MindMomentReply::TOPIC,
                MindMomentReply::TYPE,
                MindMomentReply::declaration(),
            ),
        ),
        (
            SkillsRunRequest::SERVICE,
            SkillsRunRequest::STEM,
            (
                SkillsRunRequest::TOPIC,
                SkillsRunRequest::TYPE,
                SkillsRunRequest::declaration(),
            ),
            (
                SkillsRunReply::TOPIC,
                SkillsRunReply::TYPE,
                SkillsRunReply::declaration(),
            ),
        ),
        (
            BodyMoveRequest::SERVICE,
            BodyMoveRequest::STEM,
            (
                BodyMoveRequest::TOPIC,
                BodyMoveRequest::TYPE,
                BodyMoveRequest::declaration(),
            ),
            (
                BodyMoveReply::TOPIC,
                BodyMoveReply::TYPE,
                BodyMoveReply::declaration(),
            ),
        ),
    ] {
        // `pai_bus::service`: `<name>/request` of `<stem>Request` and
        // `<name>/reply` of `<stem>Reply`, version 1 events.
        assert_eq!(request.0, format!("{service}/request"));
        assert_eq!(reply.0, format!("{service}/reply"));
        assert_eq!(request.1, format!("{stem}Request"));
        assert_eq!(reply.1, format!("{stem}Reply"));
        assert_eq!(
            request.2,
            Declaration::new(&format!("{stem}Request"), 1, Kind::Event)
        );
        assert_eq!(
            reply.2,
            Declaration::new(&format!("{stem}Reply"), 1, Kind::Event)
        );
        declared(request.0, request.2);
        declared(reply.0, reply.2);
    }
    assert_eq!(
        [
            MindHearRequest::SERVICE,
            MindMomentRequest::SERVICE,
            SkillsRunRequest::SERVICE,
            BodyMoveRequest::SERVICE
        ],
        ["mind/hear", "mind/moment", "skills/run", "body/move"]
    );
}

#[test]
fn a_moment_takes_only_what_it_was_asked() {
    let ask: MindMomentRequest = contract(
        json!({"talk": {"id": "imp-1", "what": "greet him"}, "opening": "settled", "deadline_ms": 2500}),
        &["talk", "opening", "deadline_ms"],
    );
    assert_eq!(ask.check(), Ok(()));
    let mut empty = ask.clone();
    empty.talk.what.clear();
    let late = MindMomentRequest {
        deadline_ms: 0,
        ..ask.clone()
    };
    for bad in [empty, late] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    let answer: MindMomentReply = contract(
        json!({"taken": ["imp-1"], "said": true}),
        &["taken", "said"],
    );
    assert_eq!(answer.check_answers(&ask), Ok(()));
    // How it came out (stage 1, seam 3): the say that carries the words, or why there are none.
    let said = |said, why: Option<&str>, say: Option<&str>| MindMomentReply {
        taken: vec!["imp-1".into()],
        said,
        why: why.map(str::to_owned),
        say: say.map(str::to_owned),
    };
    assert_eq!(said(true, None, Some("d-1-s1")).check(), Ok(()));
    assert_eq!(said(false, Some("late"), None).check(), Ok(()));
    // The voice was asked and gave no answer.
    assert_eq!(said(false, Some("late"), Some("d-1-s1")).check(), Ok(()));
    for bad in [
        said(true, Some("late"), None),
        said(false, Some("Too late!"), None),
        said(true, None, Some("")),
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    let none = MindMomentReply {
        taken: vec![],
        said: false,
        ..Default::default()
    };
    assert_eq!(none.check_answers(&ask), Ok(()));
    assert!(
        MindMomentReply {
            taken: vec![],
            said: true,
            ..Default::default()
        }
        .check()
        .is_err()
    );
    assert!(
        MindMomentReply {
            taken: vec!["imp-9".into()],
            said: true,
            ..Default::default()
        }
        .check_answers(&ask)
        .is_err()
    );
}

fn claim() -> Value {
    json!({"source": "pai-policy", "priority": "skill", "clock_id": "boot-1", "until_us": 99})
}

#[test]
fn an_ask_to_an_actor_carries_an_id_a_cause_and_a_claim() {
    let run: SkillsRunRequest = contract(
        json!({"id": "run-1", "cause": "imp-2", "claim": claim(), "skill": "hello",
               "impulse": "imp-2", "args": {"warm": true}}),
        &["id", "claim", "skill"],
    );
    assert_eq!(run.check(), Ok(()));
    let move_: BodyMoveRequest = contract(
        json!({"id": "move-1", "claim": claim(), "move": "nod"}),
        &["id", "claim", "move"],
    );
    assert_eq!(move_.check(), Ok(()));
    let mut words = BTreeMap::new();
    words.insert("text".into(), Fact::State("say hi to Ann".into()));
    for bad in [
        SkillsRunRequest {
            claim: Claim {
                source: String::new(),
                ..run.claim.clone()
            },
            ..run.clone()
        },
        SkillsRunRequest {
            claim: Claim {
                clock_id: String::new(),
                ..run.claim.clone()
            },
            ..run.clone()
        },
        SkillsRunRequest {
            skill: "say hello".into(),
            ..run.clone()
        },
        SkillsRunRequest {
            args: words,
            ..run.clone()
        },
        SkillsRunRequest {
            cause: Some(String::new()),
            ..run
        },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    assert!(
        BodyMoveRequest {
            r#move: "Nod!".into(),
            ..move_
        }
        .check()
        .is_err()
    );
    let refused: SkillsRunReply =
        contract(json!({"accepted": false, "why": "held"}), &["accepted"]);
    assert_eq!(refused.check(), Ok(()));
    assert!(
        SkillsRunReply {
            accepted: false,
            why: None
        }
        .check()
        .is_err()
    );
    let moved: BodyMoveReply = contract(json!({"accepted": true}), &["accepted"]);
    assert_eq!(moved.check(), Ok(()));
    assert!(
        BodyMoveReply {
            accepted: false,
            why: Some("Busy".into())
        }
        .check()
        .is_err()
    );
}

/// Contract 0.3: what a person is doing is not in the world view. A view
/// that says it anyway is read without it and never writes it back.
#[test]
fn what_a_person_is_doing_stays_out_of_the_world_view() {
    let mut said = view();
    said["people"][0]["doing"] = json!("reading");
    let read: WorldView = serde_json::from_value(said).unwrap();
    assert_eq!(read.check(), Ok(()));
    let written = serde_json::to_value(&read).unwrap();
    assert!(written["people"][0].get("doing").is_none(), "{written}");
}

/// Every id is at most 64 bytes; every list is bounded, one past each bound
/// refused.
#[test]
fn ids_and_lists_are_bounded() {
    assert!(is_id(&"a".repeat(BRAIN_ID_MOST)));
    assert!(!is_id(&"a".repeat(BRAIN_ID_MOST + 1)));
    assert!(!is_id(""));
    assert!(is_code(&"a".repeat(BRAIN_CODE_MOST)));
    assert!(!is_code(&"a".repeat(BRAIN_CODE_MOST + 1)));
    assert!(is_name(&"a".repeat(BRAIN_NAME_MOST)));
    assert!(!is_name(&"a".repeat(BRAIN_NAME_MOST + 1)));
    let long = "a".repeat(BRAIN_ID_MOST + 1);
    let outcome: RobotOutcome = serde_json::from_value(outcome()).unwrap();
    assert!(
        RobotOutcome {
            ask: long.clone(),
            ..outcome
        }
        .check()
        .is_err()
    );

    // A moment is a talk (contract 0.447): its id is what the reply takes.
    let talk = MindTalk {
        id: "s1-0".into(),
        what: "greet him".into(),
        answers: None,
        args: Default::default(),
        // Work it offers (contract 0.109).
        task: Some("compare small sofas".into()),
        withheld: None,
        forgot_us: None,
    };
    let moment = |talk| MindMomentRequest {
        talk,
        opening: Opening::Settled,
        deadline_ms: 1,
    };
    let asked = moment(talk.clone());
    assert_eq!(asked.check(), Ok(()));
    let took = |ids: &[&str]| MindMomentReply {
        taken: ids.iter().map(|id| (*id).to_owned()).collect(),
        said: true,
        ..Default::default()
    };
    assert_eq!(took(&["s1-0"]).check_answers(&asked), Ok(()));
    assert!(took(&["s2-0"]).check_answers(&asked).is_err());
    assert!(took(&["s1-0", "s1-1"]).check().is_err());
    assert!(took(&[]).check().is_err());
    for bad in [
        MindTalk {
            what: " ".into(),
            ..talk.clone()
        },
        MindTalk {
            what: "x".repeat(MindTalk::WHAT_MOST + 1),
            ..talk.clone()
        },
        MindTalk {
            task: Some(" ".into()),
            ..talk.clone()
        },
        MindTalk {
            id: "".into(),
            ..talk
        },
    ] {
        let asked = moment(bad);
        assert!(asked.check().is_err(), "{asked:?}");
    }
    // What an older `pai-act` sent beside it is passed over, and an ask with no talk is none.
    let older = json!({"impulses": [], "opening": "settled", "deadline_ms": 1, "talk": asked.talk});
    assert_eq!(
        serde_json::from_value::<MindMomentRequest>(older).unwrap(),
        asked
    );
    let none = json!({"impulses": ["i1"], "opening": "settled", "deadline_ms": 1});
    assert!(serde_json::from_value::<MindMomentRequest>(none).is_err());

    // The gate's scopes and the view's holds, the lamp's acts under way and
    // what it waits on.
    let scopes = |n: usize| {
        (0..n)
            .map(|n| GateScope::EVERY[n % 5].as_str().to_owned())
            .collect::<Vec<_>>()
    };
    let hold = GateHold {
        scopes: scopes(GateHold::SCOPES_MOST),
        why: Some("sleep".into()),
        word_us: None,
        told_to_wait: None,
    };
    assert_eq!(hold.check(), Ok(()));
    let more = GateHold {
        scopes: scopes(GateHold::SCOPES_MOST + 1),
        ..hold
    };
    assert!(more.check().is_err());
    let view: WorldView = serde_json::from_value(view()).unwrap();
    let held = |n: usize| WorldView {
        hold: (0..n)
            .map(|_| WorldHold {
                scope: "speak".into(),
                why: "sleep".into(),
            })
            .collect(),
        ..view.clone()
    };
    assert_eq!(held(WorldView::HOLDS_MOST).check(), Ok(()));
    assert!(held(WorldView::HOLDS_MOST + 1).check().is_err());
    let lamp = view.lamp.clone().unwrap();
    let busy = |doing: usize, waiting: usize| WorldView {
        lamp: Some(WorldSelf {
            doing: vec![lamp.doing[0].clone(); doing],
            waiting: vec![lamp.waiting[0].clone(); waiting],
            ..lamp.clone()
        }),
        ..view.clone()
    };
    assert_eq!(
        busy(WorldSelf::LIST_MOST, WorldSelf::LIST_MOST).check(),
        Ok(())
    );
    assert!(busy(WorldSelf::LIST_MOST + 1, 0).check().is_err());
    assert!(busy(0, WorldSelf::LIST_MOST + 1).check().is_err());
    let ill = |parts: usize, says: &str| WorldView {
        lamp: Some(WorldSelf {
            unwell: vec![
                SelfUnwell {
                    part: "eyes".into(),
                    level: Level::Warn,
                    says: says.into(),
                    since_us: 1,
                };
                parts
            ],
            ..lamp.clone()
        }),
        ..view.clone()
    };
    let longest = "x".repeat(WorldSelf::SAYS_MOST);
    assert_eq!(ill(WorldSelf::LIST_MOST, &longest).check(), Ok(()));
    assert!(ill(WorldSelf::LIST_MOST + 1, "").check().is_err());
    assert!(ill(1, &format!("{longest}x")).check().is_err());
    assert!(ill(1, "two\nlines").check().is_err());
}

/// What is the matter with the lamp is for its own mind: no skill is given it and it doesn't leave.
#[test]
fn what_is_not_well_stays_on_the_lamp() {
    let said = json!({"self": {"health": "warn:eyes",
        "unwell": [{"part": "eyes", "level": "warn", "says": "the camera does not open", "since_us": 1}]}});
    let payload = serde_json::to_vec(&said).unwrap();
    let left = json!({"self": {"health": "warn:eyes"}});
    for cut in [
        WorldView::for_skills(WorldView::TOPIC, &payload),
        pai_msgs::leaving_the_lamp(WorldView::TOPIC, &payload),
    ] {
        assert_eq!(serde_json::from_slice::<Value>(&cut).unwrap(), left);
    }
}

/// The verdict's `by` is a name and its model's answers are bounded.
#[test]
fn an_impulse_decisions_by_and_answers_are_bounded() {
    let go = ImpulseDecision::new(
        "imp-1",
        ImpulseVerdict::Go,
        "opening",
        Opening::Settled,
        Some((DecisionTo::Mind, 2_500)),
        3,
    );
    let mut by_jev = go.clone();
    by_jev.decision.by = "typesafe/jev-1.13".into();
    assert_eq!(by_jev.check(), Ok(()));
    let mut by_words = go.clone();
    by_words.decision.by = "the policy, because".into();
    assert!(by_words.check().is_err());
    let answered = |n: usize| {
        let mut asked = go.clone();
        asked.decision.answers = (0..n).map(|n| (format!("q{n}"), 0.5)).collect();
        asked
    };
    assert_eq!(answered(ImpulseDecision::ANSWERS_MOST).check(), Ok(()));
    assert!(answered(ImpulseDecision::ANSWERS_MOST + 1).check().is_err());
    let mut asked_in_words = go;
    asked_in_words
        .decision
        .answers
        .insert("is it a good time?".into(), 0.5);
    assert!(asked_in_words.check().is_err());
}

/// Contract 0.6: a tasks act (`prepare`, `run`, `stop`, `cancel`) says one code,
/// `accepted` or its refusal's, and never its target.
#[test]
fn a_tasks_act_says_one_code_and_never_its_target() {
    let read: MindDecision = serde_json::from_value(json!({"id": "d-1", "cause": "line",
        "cause_id": "line-4", "said": true, "acts": [
            {"actor": "tasks", "verb": "prepare", "setting": "accepted"},
            {"actor": "tasks", "verb": "run", "setting": "no_yes"},
            {"actor": "tasks", "verb": "cancel"},
            {"actor": "tasks", "verb": "stop", "setting": "which"},
            {"actor": "body", "verb": "move", "setting": "nod"}]}))
    .unwrap();
    assert_eq!(read.check(), Ok(()));
    assert_eq!(read.acts[0].setting.as_deref(), Some("accepted"));
    // The 0.4 shape, a target and an answer, is no longer read.
    assert!(
        serde_json::from_value::<MindDecision>(json!({"id": "d-1", "cause": "line",
            "cause_id": "line-4", "said": true, "acts": [{"actor": "tasks", "verb": "run",
            "setting": {"target": "hermes", "answer": "accepted"}}]}))
        .is_err()
    );
    let task = read.acts[0].clone();
    for bad in [
        MindAct {
            verb: "start".into(),
            ..task.clone()
        },
        MindAct {
            setting: Some("they said no".into()),
            ..task
        },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
}

/// Contract 0.5: a renewal names the ask it renews, with an id of its own.
#[test]
fn a_renewal_names_the_ask_it_renews() {
    let renewal: BodyMoveRequest = contract(
        json!({"id": "move-2", "cause": "line-4", "claim": claim(), "renews": "move-1",
               "move": "nod"}),
        &["id", "claim", "move"],
    );
    assert_eq!(renewal.check(), Ok(()));
    assert!(
        BodyMoveRequest {
            renews: Some("move-2".into()),
            ..renewal.clone()
        }
        .check()
        .is_err(),
        "a renewal's id is fresh"
    );
    assert!(
        BodyMoveRequest {
            renews: Some("not an id".into()),
            ..renewal
        }
        .check()
        .is_err()
    );
    let run: SkillsRunRequest = contract(
        json!({"id": "run-2", "claim": claim(), "renews": "run-1", "skill": "hello"}),
        &["id", "claim", "skill"],
    );
    assert_eq!(run.check(), Ok(()));
    // A first ask says nothing of renewing.
    let first: SkillsRunRequest =
        serde_json::from_value(json!({"id": "run-1", "claim": claim(), "skill": "hello"})).unwrap();
    assert_eq!(first.renews, None);
    assert!(!serde_json::to_string(&first).unwrap().contains("renews"));
}

/// Contract 0.30: a skill may send the move itself, and an ask without one
/// says nothing of it.
#[test]
fn a_move_may_be_sent_whole() {
    let whole: BodyMoveRequest = contract(
        json!({"id": "move-3", "claim": claim(), "move": "perk",
               "drawn": {"step_ms": 120, "frames": [[0, 0, 0, 0, 0], [0, 0, 0, 0, 0]]}}),
        &["id", "claim", "move"],
    );
    assert_eq!(whole.check(), Ok(()));
    for frames in [1, DrawnMove::MOST_FRAMES + 1] {
        let drawn = DrawnMove {
            step_ms: 40,
            frames: vec![[0; 5]; frames],
            hand_over_at_ms: None,
            path: Default::default(),
            as_it_is: false,
        };
        let ask = BodyMoveRequest {
            drawn: Some(drawn),
            ..whole.clone()
        };
        assert!(ask.check().is_err(), "{frames} frames");
    }
    // For the lamp as it is: said only when it is so.
    assert!(!whole.drawn.as_ref().unwrap().as_it_is);
    assert!(!serde_json::to_string(&whole).unwrap().contains("as_it_is"));
    let glance: BodyMoveRequest = contract(
        json!({"id": "move-5", "claim": claim(), "move": "glance",
               "drawn": {"step_ms": 120, "frames": [[0, 0, 0, 0, 0], [0, 0, 0, 0, 0]], "as_it_is": true}}),
        &["id", "claim", "move"],
    );
    assert!(glance.drawn.unwrap().as_it_is);
    let named: BodyMoveRequest =
        serde_json::from_value(json!({"id": "move-4", "claim": claim(), "move": "nod"})).unwrap();
    assert_eq!(named.drawn, None);
    assert!(!serde_json::to_string(&named).unwrap().contains("drawn"));
    assert_eq!(named.asked_at_us, None);
    assert!(
        !serde_json::to_string(&named)
            .unwrap()
            .contains("asked_at_us")
    );
    // What it takes the place of: a move, nothing (null), or not said; the three stay apart.
    assert_eq!(named.instead, None);
    assert!(!serde_json::to_string(&named).unwrap().contains("instead"));
    for (sent, read, right) in [
        (json!("move-3"), Some(Some("move-3".to_owned())), true),
        (json!(null), Some(None), true),
        (
            json!("not an id"),
            Some(Some("not an id".to_owned())),
            false,
        ),
    ] {
        let ask: BodyMoveRequest = serde_json::from_value(
            json!({"id": "move-6", "claim": claim(), "move": "nod", "instead": sent}),
        )
        .unwrap();
        assert_eq!(ask.instead, read);
        assert_eq!(ask.check().is_ok(), right);
        assert_eq!(serde_json::to_value(&ask).unwrap()["instead"], sent);
    }
    // A curious move at the asker's level (piece Q): 1 to 5, or none.
    assert_eq!(named.level, None);
    assert!(!serde_json::to_string(&named).unwrap().contains("level"));
    let peek: BodyMoveRequest = serde_json::from_value(
        json!({"id": "move-5", "claim": claim(), "move": "peek", "level": 4}),
    )
    .unwrap();
    assert_eq!((peek.level, peek.check()), (Some(4), Ok(())));
    for level in [0, 6] {
        let ask = BodyMoveRequest {
            level: Some(level),
            ..peek.clone()
        };
        assert!(ask.check().is_err(), "level {level}");
    }
    // The body's own by name; every other move is an act of the library's, and comes drawn (0.357).
    for name in ["nod", "peek", "lean", "delight", "music_jazz", "idle"] {
        assert!(!BodyMoveRequest::is_own(name), "{name}");
    }
    for name in [
        "stand",
        "shift",
        "look_up",
        "aim_desk",
        "look",
        "glance",
        "turn away",
    ] {
        assert!(BodyMoveRequest::is_own(name), "{name}");
    }
}

/// Stage 1, seam 1: the end of one move is told from an ask by its own shape, never by a guess.
#[test]
fn a_moves_end_names_one_ask_and_is_never_taken_for_a_move() {
    let end: BodyMoveEnd = contract(json!({"id": "end-1", "end": "move-1"}), &["id", "end"]);
    assert_eq!(end.check(), Ok(()));
    let bad = BodyMoveEnd {
        end: "not an id".into(),
        ..end
    };
    assert!(bad.check().is_err());
    let ask = json!({"id": "move-1", "claim": claim(), "move": "nod"});
    assert!(serde_json::from_value::<BodyMoveEnd>(ask).is_err());
    let end = json!({"id": "end-1", "end": "move-1"});
    assert!(serde_json::from_value::<BodyMoveRequest>(end).is_err());
}

/// Contract 0.5: memory says whether it holds a recall for the open line,
/// with no words and no person's id, as `pai-memory` declares it.
#[test]
fn memory_ahead_says_where_the_recall_is_without_words() {
    let ready: MemoryAhead = contract(
        json!({"line": "line-4", "known": true, "state": "ready", "entries": 3,
               "took_ms": 120, "at_us": 9}),
        &["known", "state", "entries", "at_us"],
    );
    assert_eq!(ready.check(), Ok(()));
    let idle: MemoryAhead = serde_json::from_value(json!({"line": null, "known": false,
        "state": "none", "entries": 0, "took_ms": null, "at_us": 9}))
    .unwrap();
    assert_eq!(idle.check(), Ok(()));
    // An unknown person's open line is `none`, which still checks.
    let unknown: MemoryAhead = serde_json::from_value(json!({"line": "line-5", "known": false,
        "state": "none", "entries": 0, "took_ms": null, "at_us": 9}))
    .unwrap();
    assert_eq!(unknown.check(), Ok(()));
    for bad in [
        MemoryAhead {
            took_ms: None,
            ..ready.clone()
        },
        MemoryAhead {
            line: None,
            state: AheadState::Recalling,
            ..ready.clone()
        },
        MemoryAhead {
            state: AheadState::None,
            ..ready.clone()
        },
        // Contract 0.5: only for a known person in view.
        MemoryAhead {
            known: false,
            ..ready.clone()
        },
        MemoryAhead {
            known: false,
            state: AheadState::Recalling,
            took_ms: None,
            entries: 0,
            ..ready.clone()
        },
        MemoryAhead { at_us: 0, ..ready },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    assert_eq!(
        MemoryAhead::declaration(),
        Declaration::new("pai_msgs/MemoryAhead", 1, Kind::Latest)
            .every(std::time::Duration::from_secs(1))
    );
    declared("memory/ahead", MemoryAhead::declaration());
}

/// Contract 0.7: a skill's brief for the mind is a private ask, one line of
/// at most 300 bytes, or none.
#[test]
fn a_skills_brief_is_a_private_ask_of_one_line_or_none() {
    let ask: SkillsBriefRequest = contract(json!({"skill": "reminders"}), &["skill"]);
    assert_eq!(ask.check(), Ok(()));
    assert!(
        SkillsBriefRequest {
            skill: "Reminders!".into(),
            all: false,
        }
        .check()
        .is_err()
    );
    const { assert!(SkillsBriefRequest::PRIVATE) };
    let brief: SkillsBriefReply = contract(
        json!({"brief": "Say the reminder plainly, with its time, in one sentence."}),
        &[],
    );
    assert_eq!(brief.check(), Ok(()));
    let none: SkillsBriefReply = serde_json::from_value(json!({"brief": null})).unwrap();
    assert_eq!(none.check(), Ok(()));
    assert_eq!(
        serde_json::from_value::<SkillsBriefReply>(json!({})).unwrap(),
        none
    );
    for bad in [" ".to_owned(), "x".repeat(301), "two\nlines".to_owned()] {
        assert!(
            SkillsBriefReply {
                brief: Some(bad),
                skills: Vec::new()
            }
            .check()
            .is_err(),
            "a bad brief"
        );
    }
    // Contract 0.33: the stream's list for its opening, every skill with what it does and
    // its steps by name; a list names no skill, and each line is the brief's size.
    let all: SkillsBriefRequest = contract(json!({"skill": "", "all": true}), &["skill"]);
    assert_eq!(all.check(), Ok(()));
    let named: SkillsBriefRequest =
        serde_json::from_value(json!({"skill": "dance", "all": true})).unwrap();
    assert!(named.check().is_err());
    let list: SkillsBriefReply = contract(
        json!({"brief": null, "skills": [
            {"skill": "posture", "does": "Says which part to ease.", "on": ["neck", "trunk"]},
            {"skill": "dance", "does": "Dances to the music.", "asked": true}
        ]}),
        &[],
    );
    assert_eq!(list.check(), Ok(()));
    for bad in [
        json!({"skill": "Posture", "does": "x"}),
        json!({"skill": "posture", "does": " "}),
        json!({"skill": "posture", "does": "x".repeat(301)}),
        json!({"skill": "posture", "does": "x", "on": [""]}),
    ] {
        let reply: SkillsBriefReply =
            serde_json::from_value(json!({"brief": null, "skills": [bad]})).unwrap();
        assert!(reply.check().is_err(), "{reply:?}");
    }
    assert_eq!(SkillsBriefRequest::SERVICE, "skills/brief");
    assert_eq!(
        SkillsBriefRequest::declaration(),
        Declaration::new("pai_msgs/SkillsBriefRequest", 1, Kind::Event)
    );
    assert_eq!(
        SkillsBriefReply::declaration(),
        Declaration::new("pai_msgs/SkillsBriefReply", 1, Kind::Event)
    );
    declared("skills/brief/request", SkillsBriefRequest::declaration());
    declared("skills/brief/reply", SkillsBriefReply::declaration());
}

/// Contract 0.9: `gate/hold`'s scopes are `own`, `speak`, `move`, `light` and
/// `all`, and no scope ever holds what is owed or what a person asked.
#[test]
fn no_scope_holds_what_is_owed_or_what_a_person_asked() {
    let hold = |scopes: &[&str]| GateHold {
        scopes: scopes.iter().map(|s| s.to_string()).collect(),
        why: Some("asleep".into()),
        word_us: None,
        told_to_wait: None,
    };
    for scope in GateScope::EVERY {
        assert_eq!(GateScope::parse(scope.as_str()), Some(scope));
        let held = hold(&[scope.as_str()]);
        assert_eq!(held.check(), Ok(()));
        for output in [Output::Speak, Output::Move, Output::Light] {
            assert!(
                !held.holds(ActFor::Owed, output),
                "{scope:?} held an owed act"
            );
            assert!(
                !held.holds(ActFor::Person, output),
                "{scope:?} held a person's ask"
            );
        }
    }
    // The lamp's own acts: `own` and `all` hold every output, the others theirs.
    for scope in ["own", "all"] {
        for output in [Output::Speak, Output::Move, Output::Light] {
            assert!(hold(&[scope]).holds(ActFor::Own, output));
        }
    }
    let speak = hold(&["speak"]);
    assert!(speak.holds(ActFor::Own, Output::Speak));
    assert!(!speak.holds(ActFor::Own, Output::Move));
    assert!(!speak.holds(ActFor::Own, Output::Light));
    assert!(hold(&["move"]).holds(ActFor::Own, Output::Move));
    assert!(hold(&["light"]).holds(ActFor::Own, Output::Light));
    assert!(
        !GateHold {
            scopes: vec![],
            why: None,
            word_us: None,
            told_to_wait: None,
        }
        .holds(ActFor::Own, Output::Speak)
    );
    // A scope this version does not know is passed over, and the known ones
    // still hold: a newer gate never makes an older reader drop the hold.
    let newer = hold(&["own", "everything"]);
    assert_eq!(newer.check(), Ok(()));
    assert_eq!(newer.scope_list(), vec![GateScope::Own]);
    assert!(newer.holds(ActFor::Own, Output::Move));
    assert!(!hold(&["everything"]).holds(ActFor::Own, Output::Move));
    // Still a short code, as before.
    assert!(hold(&["Speak"]).check().is_err());
    // What pai-gate says while the lamp sleeps.
    let asleep: GateHold =
        serde_json::from_value(json!({"scopes": ["own"], "why": "asleep"})).unwrap();
    assert_eq!(asleep.check(), Ok(()));
    assert_eq!(asleep.scope_list(), vec![GateScope::Own]);
}

#[test]
fn the_decoded_look_is_announced_and_its_pixels_stay_in_the_ring() {
    // Contract 0.13: camera/decoded, kept, at least once a second, lasting 1 s.
    let read: CameraDecoded = contract(
        json!({"gen": 2, "frame": 811, "look": 205, "at_us": 9, "at_unix_ms": 1766246400000u64,
               "width": 1280, "height": 960, "filled": 3, "closed": false}),
        &[
            "gen",
            "frame",
            "look",
            "at_us",
            "at_unix_ms",
            "width",
            "height",
            "filled",
            "closed",
        ],
    );
    assert_eq!(read.check(), Ok(()));
    assert_eq!(read.slot(), 1);
    let declaration = CameraDecoded::declaration();
    assert_eq!(declaration.kind, Kind::Latest);
    declared("camera/decoded", declaration);
    // A closed ring says so with no look; an open one has a size and a time.
    let closed = CameraDecoded {
        width: 0,
        height: 0,
        at_us: 0,
        filled: 0,
        closed: true,
        ..read.clone()
    };
    assert_eq!(closed.check(), Ok(()));
    for bad in [
        CameraDecoded {
            r#gen: 0,
            ..read.clone()
        },
        CameraDecoded {
            filled: 4,
            ..read.clone()
        },
        CameraDecoded {
            width: 0,
            ..read.clone()
        },
        CameraDecoded {
            at_us: 0,
            ..read.clone()
        },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
}

#[test]
fn the_ring_is_handed_by_a_private_call_to_the_vision_programs_alone() {
    const { assert!(CameraRingRequest::PRIVATE) };
    assert_eq!(CameraRingRequest::SERVICE, "camera/ring");
    assert_eq!(CameraRingRequest::CALLERS.len(), 7);
    let asked: CameraRingRequest = contract(json!({}), &[]);
    assert_eq!(asked, CameraRingRequest::default());
    // The design's ring as the bench lays it out: a page for the ring's own
    // head, 16 JPEG slots of a page and 1 MiB, then 3 look slots of a page,
    // the planes and the full frame.
    let ring = json!({"accepted": true, "gen": 2, "layout": {
        "bytes": 28_655_616u64, "ring_head_bytes": 4096, "slot_head_bytes": 4096,
        "jpegs": {"at": 4096, "count": 16, "stride": 1_052_672},
        "looks": {"at": 16_846_848u64, "count": 3, "stride": 3_936_256},
        "planes": {"width": 320, "height": 256},
        "frame": {"width": 1280, "height": 960}}});
    let read: CameraRingReply = contract(ring, &["accepted"]);
    assert_eq!(read.check(), Ok(()));
    let layout = read.layout.clone().unwrap();
    assert_eq!(layout.jpeg_at(0), 8192);
    assert_eq!(layout.jpeg_at(17), 4096 + 1_052_672 + 4096);
    assert_eq!(layout.jpeg_most(), 1 << 20);
    assert_eq!(layout.planes_at(4), 16_846_848 + 3_936_256 + 4096);
    assert_eq!(layout.frame_at(4), layout.planes_at(4) + 245_760);
    assert_eq!(
        layout.frame_at(2) + layout.frame.bytes().unwrap(),
        layout.bytes
    );
    let closed = CameraRingReply {
        accepted: false,
        why: Some(CameraRingReply::CLOSED.into()),
        r#gen: None,
        layout: None,
    };
    assert_eq!(closed.check(), Ok(()));
    let laid = |change: fn(&mut RingLayout)| {
        let mut bad = read.clone();
        change(bad.layout.as_mut().unwrap());
        bad
    };
    for bad in [
        laid(|l| l.looks.count = 0),
        laid(|l| l.looks.count = 4),
        laid(|l| l.jpegs.at = 0),
        laid(|l| l.bytes -= 1),
        laid(|l| l.looks.stride -= 1),
        laid(|l| l.jpegs.stride = 4096),
        laid(|l| l.looks.at = 4096 + 15 * 1_052_672),
        laid(|l| l.looks.stride = u64::MAX),
        // Sizes so large their sums would wrap round to something small.
        laid(|l| {
            l.planes = Pixels {
                width: u32::MAX,
                height: u32::MAX,
            }
        }),
        laid(|l| l.jpegs.at = u64::MAX - 4096),
        CameraRingReply {
            layout: None,
            ..read.clone()
        },
        CameraRingReply {
            why: Some("closed".into()),
            ..read.clone()
        },
        CameraRingReply {
            why: None,
            ..closed.clone()
        },
        CameraRingReply {
            r#gen: Some(0),
            ..read.clone()
        },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    declared("camera/ring/request", CameraRingRequest::declaration());
    declared("camera/ring/reply", CameraRingReply::declaration());
}

#[test]
fn the_faces_marks_mouths_and_gazes_are_their_own_topics_and_stay_on_the_lamp() {
    let marks: FacesMarks = contract(
        json!({"frame": 811, "at_us": 9, "faces": [{"id": "f3", "marks":
            [[0.375, 0.3125], [0.5625, 0.3125], [0.5, 0.40625], [0.4375, 0.46875], [0.53125, 0.46875]]}]}),
        &["frame", "at_us", "faces"],
    );
    assert_eq!(marks.check(), Ok(()));
    let speaking: FacesSpeaking = contract(
        json!({"frame": 811, "at_us": 9, "faces": [{"id": "f3",
            "speaking": {"state": "yes", "score": 0.03125, "from": "mesh"}}]}),
        &["frame", "at_us", "faces"],
    );
    assert_eq!(speaking.check(), Ok(()));
    let gaze: FacesGaze = contract(
        json!({"frame": 811, "at_us": 9, "faces": [{"id": "f3", "angle_deg": 12.5}]}),
        &["frame", "at_us", "faces"],
    );
    assert_eq!(gaze.check(), Ok(()));
    for (topic, declaration) in [
        ("humans/faces/marks", FacesMarks::declaration()),
        ("humans/faces/speaking", FacesSpeaking::declaration()),
        ("humans/faces/gaze", FacesGaze::declaration()),
    ] {
        assert_eq!(declaration.kind, Kind::Latest);
        declared(topic, declaration);
        assert!(stays_on_the_lamp(topic), "{topic}");
    }
    // A face half out of the picture keeps its marks where the model put
    // them, but not past a picture beyond the edge, and never no number.
    let mut at_the_edge = marks.clone();
    at_the_edge.faces[0].marks[4] = [1.25, -0.125];
    assert_eq!(at_the_edge.check(), Ok(()));
    let mut outside = marks.clone();
    outside.faces[0].marks[4] = [2.5, 0.46875];
    let mut no_number = marks.clone();
    no_number.faces[0].marks[0] = [f32::NAN, 0.3125];
    assert!(no_number.check().is_err());
    let mut twice = gaze.clone();
    twice.faces.push(twice.faces[0].clone());
    let mut words = gaze.clone();
    words.faces[0].id = "the man at the desk".into();
    let mut wide = gaze.clone();
    wide.faces[0].angle_deg = 200.0;
    let mut late = gaze.clone();
    late.at_us = 0;
    assert!(outside.check().is_err());
    for bad in [twice, words, wide, late] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    let mut many = marks.clone();
    many.faces = (0..=VISION_FACES_MOST)
        .map(|n| FaceMarks {
            id: format!("f{n}"),
            marks: marks.faces[0].marks,
        })
        .collect();
    assert!(many.check().is_err());
    let mut unsure = speaking.clone();
    unsure.faces[0].speaking.score = f32::NAN;
    assert!(unsure.check().is_err());
}

#[test]
fn an_acts_name_is_its_verb_then_what_it_acted_on() {
    // Contract 0.10: the verb, then after a dot what it acted on where it
    // names one.
    for (verb, on, name) in [
        (RobotOutcome::SAY, None, "say"),
        (RobotOutcome::SAY, Some("sip-of-water"), "say.sip-of-water"),
        (RobotOutcome::MOVE, Some("nod"), "move.nod"),
        ("set_reminder", None, "set_reminder"),
    ] {
        assert_eq!(RobotOutcome::act(verb, on).as_deref(), Some(name));
        let did = RobotOutcome {
            what: name.into(),
            ..serde_json::from_value(outcome()).unwrap()
        };
        assert_eq!(did.check(), Ok(()), "{name}");
        assert_eq!((did.verb(), did.acted_on()), (verb, on));
    }
    // What it acted on may itself hold a dot: the verb ends at the first.
    let dotted = RobotOutcome::act("move", Some("curious.2")).unwrap();
    assert!(is_act_name(&dotted));
    // A verb with a dot, an empty part or words is no act's name.
    for (verb, on) in [
        ("move.nod", None),
        ("move.nod", Some("again")),
        ("", Some("nod")),
        ("move", Some("")),
        ("say", Some("Hello there")),
        ("Say", None),
    ] {
        assert_eq!(RobotOutcome::act(verb, on), None, "{verb:?} {on:?}");
    }
    for bad in ["move.", ".nod", ".", "Move.nod", "say hello"] {
        assert!(!is_act_name(bad), "{bad}");
        let sent = RobotOutcome {
            what: bad.into(),
            ..serde_json::from_value(outcome()).unwrap()
        };
        assert!(sent.check().is_err(), "{bad}");
    }
}

#[test]
fn the_choice_gives_a_go_by_kind_and_opening_as_the_contract_tables_it() {
    use ImpulseKind::{Moment, Owed, Own};
    use ImpulseVerdict::{Dropped, Go, Wait};
    use Opening::{Arrived, Away, Busy, Paused, Settled, ToMe};
    let impulse = |kind| Impulse {
        id: "imp-1".into(),
        skill: "reminders".into(),
        kind,
        words: true,
        plain: false,
        person: None,
        since_us: 1_000_000,
        until_us: 900_000_000,
        facts: BTreeMap::new(),
    };
    // "When the choice gives a go", row by row: moment, owed, own.
    let table = [
        (Away, [Dropped, Go, Wait]),
        (Arrived, [Go, Go, Go]),
        (Settled, [Go, Go, Go]),
        (Paused, [Wait, Go, Wait]),
        (Busy, [Wait, Wait, Wait]),
        (ToMe, [Wait, Wait, Wait]),
    ];
    let now = 2_000_000;
    for (opening, verdicts) in table {
        for (kind, verdict) in [Moment, Owed, Own].into_iter().zip(verdicts) {
            let (got, why) = impulse(kind).verdict(Some(opening), false, now);
            assert_eq!(got, verdict, "{kind:?} at {opening:?}");
            assert!(is_code(why));
            // One go at a time: while one is under way, another go waits.
            let busy = impulse(kind).verdict(Some(opening), true, now);
            if verdict == Go {
                assert_eq!(busy, (Wait, ImpulseDecision::ONE_AT_A_TIME));
            } else {
                assert_eq!(busy, (got, why));
            }
        }
    }
    // Owed, over others' talk: a go once it has waited 120 s, not before.
    let owed = impulse(Owed);
    let at_most = ImpulseDecision::OWED_WAITS_AT_MOST.as_micros() as u64;
    assert_eq!(
        owed.verdict(Some(Busy), false, owed.since_us + at_most - 1)
            .0,
        Wait
    );
    assert_eq!(
        owed.verdict(Some(Busy), false, owed.since_us + at_most),
        (Go, "waited_long")
    );
    // Never over the person talking to the lamp, however long.
    assert_eq!(
        owed.verdict(Some(ToMe), false, owed.since_us + 10 * at_most)
            .0,
        Wait
    );
    // No world view: what is owed goes, the rest waits.
    assert_eq!(owed.verdict(None, false, now), (Go, "owed"));
    assert_eq!(
        owed.verdict(None, true, now),
        (Wait, ImpulseDecision::ONE_AT_A_TIME)
    );
    for kind in [Moment, Own] {
        assert_eq!(impulse(kind).verdict(None, false, now), (Wait, "no_world"));
    }
    // Past its until_us it has lapsed.
    assert!(!owed.lapsed(owed.until_us - 1));
    assert!(owed.lapsed(owed.until_us));
    // The times, as the page gives them.
    use std::time::Duration;
    assert_eq!(ImpulseDecision::MIND_BEGINS_WITHIN, Duration::from_secs(2));
    assert_eq!(ImpulseDecision::FIRST_WORDS_WITHIN, Duration::from_secs(3));
    assert_eq!(
        ImpulseDecision::MIND_ANSWER_GRACE,
        Duration::from_millis(1_500)
    );
    assert_eq!(ImpulseDecision::MIND_AWAY_FOR, Duration::from_secs(30));
    assert_eq!(ImpulseDecision::AGAIN_AFTER, Duration::from_secs(5));
    assert_eq!(ImpulseDecision::AGAIN_AT_MOST, Duration::from_secs(300));
    assert_eq!(ImpulseDecision::OUTCOME_WITHIN, Duration::from_secs(30));
    assert_eq!(
        ImpulseDecision::OWED_WAITS_AT_MOST,
        Duration::from_secs(120)
    );
}

fn step() -> Value {
    json!({"id": "t-7f3a.12", "at_us": 41_000_000, "cause": "change", "cause_id": "line-9",
    "answers": {"seeing": "Someone at the desk, turned to me.", "listening": "They said good morning.",
        "people": "One person, near, awake.", "mood": "Glad.", "awareness": "Morning, standing.",
        "thought": "They greeted me.", "habits": "", "selection": "Look up and greet them back.",
        "learning": ""},
    "actions": [
        {"kind": "body", "what": "look_up"},
        {"kind": "light", "what": "warm", "args": {"colour": "warm", "level": 3}},
        {"kind": "talk", "what": "Greet them back.", "answers": "line-9"},
        {"kind": "intention", "what": "Ask about the trip once they sit."}
    ]})
}

#[test]
fn a_thought_step_is_the_contracts_with_nine_answers_and_its_actions() {
    let read: ThoughtStep = contract(step(), &["id", "at_us", "cause", "answers"]);
    // When its newest picture was taken (0.116): a time, or absent.
    let mut seen = step();
    seen["seen_at_us"] = json!(4);
    let seen: ThoughtStep = serde_json::from_value(seen).unwrap();
    assert!(seen.seen_at_us == Some(4) && seen.check().is_ok());
    let no_time = ThoughtStep {
        seen_at_us: Some(0),
        ..seen
    };
    assert!(no_time.check().is_err());
    // What it last saw, for a step shown no picture (0.123): never beside one, nor after the step.
    let mut blind = step();
    blind["last_saw"] = json!({"at_us": 4, "what": "a mug"});
    let blind: ThoughtStep = serde_json::from_value(blind).unwrap();
    assert!(blind.check().is_ok());
    for (seen_at_us, at_us, what) in [
        (Some(4), 4, "a mug"),
        (None, 0, "a mug"),
        (None, blind.at_us + 1, "a mug"),
        (None, 4, " "),
    ] {
        let wrong = ThoughtStep {
            seen_at_us,
            last_saw: Some(pai_msgs::StepSaw {
                at_us,
                what: what.into(),
            }),
            ..blind.clone()
        };
        assert!(wrong.check().is_err(), "{seen_at_us:?} {at_us} {what}");
    }
    // The feeling it holds, and since when (0.116): never after the step.
    let mut felt = step();
    felt["felt"] = json!({"kind": "happy", "since_us": 1_000_000});
    let felt: ThoughtStep = serde_json::from_value(felt).unwrap();
    assert_eq!(felt.felt.unwrap().kind, pai_msgs::FeltKind::Happy);
    assert!(felt.check().is_ok());
    for since_us in [0, felt.at_us + 1] {
        let mut wrong = felt.clone();
        wrong.felt.as_mut().unwrap().since_us = since_us;
        assert!(wrong.check().is_err(), "{since_us}");
    }
    // What it attends to, and since when (0.143): a thing by its name, nothing without one.
    let mut attends = step();
    attends["attends"] = json!({"to": "thing", "what": "the mug", "since_us": 1_000_000});
    let attends: ThoughtStep = serde_json::from_value(attends).unwrap();
    assert!(attends.check().is_ok());
    for (to, what, since_us) in [
        ("thing", None, 1),
        ("thing", Some(" \n"), 1),
        ("nothing", Some("the mug"), 1),
        ("person", None, 0),
        ("person", None, attends.at_us + 1),
    ] {
        let wrong = ThoughtStep {
            attends: serde_json::from_value(json!({"to": to, "what": what, "since_us": since_us}))
                .unwrap(),
            ..attends.clone()
        };
        assert!(wrong.check().is_err(), "{to} {what:?} {since_us}");
    }
    assert_eq!(read.check(), Ok(()));
    assert_eq!(read.cause, StepCause::Change);
    assert_eq!(read.actions[2].kind, ActionKind::Talk);
    assert_eq!(read.actions[1].args["level"], json!(3));
    let answers = step()["answers"].as_object().unwrap().clone();
    assert_eq!(answers.len(), 9);
    for field in answers.keys() {
        let mut less = step();
        less["answers"].as_object_mut().unwrap().remove(field);
        assert!(
            serde_json::from_value::<ThoughtStep>(less).is_err(),
            "read without {field}"
        );
    }
    for kind in [
        "body",
        "light",
        "skill",
        "talk",
        "task",
        "note",
        "intention",
    ] {
        let mut value = step();
        value["actions"] = json!([{"kind": kind, "what": "x"}]);
        let read: ThoughtStep = serde_json::from_value(value).unwrap();
        assert_eq!(read.check(), Ok(()), "{kind}");
    }
    // A timer (0.51): a label and whole seconds from now, 1 to a year.
    let timer = |args: Value| {
        let mut value = step();
        value["actions"] = json!([{"kind": "timer", "what": "tea", "args": args}]);
        serde_json::from_value::<ThoughtStep>(value)
            .unwrap()
            .check()
    };
    assert_eq!(timer(json!({"seconds": 600})), Ok(()));
    for bad in [
        json!({}),
        json!({"seconds": 0}),
        json!({"seconds": 1.5}),
        json!({"seconds": "600"}),
        json!({"seconds": ThoughtStep::TIMER_SECONDS_MOST + 1}),
    ] {
        assert!(timer(bad.clone()).is_err(), "{bad}");
    }
    // The stream never words a line: there is no `voice` kind.
    for kind in ["dance", "voice"] {
        let mut unknown = step();
        unknown["actions"] = json!([{"kind": kind, "what": "x"}]);
        assert!(
            serde_json::from_value::<ThoughtStep>(unknown).is_err(),
            "{kind}"
        );
    }
    // A step that only thought, started by the clock.
    let mut clock = step();
    clock["cause"] = json!("clock");
    clock.as_object_mut().unwrap().remove("cause_id");
    clock["actions"] = json!([]);
    let read: ThoughtStep = contract(clock, &["id", "at_us", "cause", "answers"]);
    assert_eq!(read.check(), Ok(()));
}

/// `act/now` holds ids and names, never words, and is `pai-act`'s alone.
#[test]
fn what_holds_the_lamp_now_is_ids_and_names() {
    use pai_msgs::ActNow;
    declared("act/now", ActNow::declaration());
    assert_eq!(ActNow::WRITERS, ActTurn::WRITERS);
    let now = |what: serde_json::Value| -> ActNow {
        serde_json::from_value(json!({
            "head": {"now": {"id": "s1-0", "from": "thought", "cause": "s1", "what": what,
                "since_us": 9}, "waiting": []},
            "voice": {"now": null, "waiting": []},
            "skills": {"now": null, "waiting": []}
        }))
        .unwrap()
    };
    assert_eq!(now(json!("nod")).check(), Ok(()));
    assert_eq!(now(json!(null)).check(), Ok(()));
    assert!(now(json!("say good night")).check().is_err());
}

/// `pai-act`'s own: `act/turns` is its alone, and the rank is one fixed
/// order, the reflexes before the talker, the talker before the stream, and
/// breathing last.
#[test]
fn the_action_layers_rank_is_one_fixed_order_and_act_turns_is_its_own() {
    declared("act/turns", ActTurn::declaration());
    assert_eq!(
        ActTurn::WRITERS,
        &[pai_bus::Writer::new("pai-act.service", "pai")]
    );
    let order = [
        ActFrom::App,
        ActFrom::Attention,
        ActFrom::Talk,
        ActFrom::Thought,
        ActFrom::Expression,
    ];
    for pair in order.windows(2) {
        assert!(rank(pair[0]) < rank(pair[1]), "{pair:?}");
    }
    let turn = |turn: &str, why: Option<&str>| ActTurn {
        id: "s1-0".into(),
        cause: Some("s1".into()),
        asked_by: None,
        of: None,
        from: ActFrom::Thought,
        kind: ActionKind::Body,
        turn: turn.into(),
        why: why.map(str::to_owned),
        at_us: 1,
    };
    assert_eq!(turn("given", None).check(), Ok(()));
    assert_eq!(turn("passed", Some("busy")).check(), Ok(()));
    let mut of_a_line = turn("given", None);
    of_a_line.of = Some("h-1.2-3".into());
    assert_eq!(of_a_line.check(), Ok(()));
    of_a_line.of = Some(String::new());
    assert!(of_a_line.check().is_err());
    for bad in [
        turn("passed", None),
        turn("passed", Some("he said no")),
        turn("passed", Some("not_for_lamp")),
        turn("given", Some("busy")),
        turn("maybe", None),
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
}

#[test]
fn a_thought_step_is_an_event_from_one_writer_that_stays_on_the_lamp() {
    let declaration = ThoughtStep::declaration();
    assert_eq!(declaration.kind, Kind::Event);
    declared("thought/step", declaration);
    assert!(stays_on_the_lamp(ThoughtStep::TOPIC));
    assert_eq!(ThoughtStep::WRITERS.len(), 1);
}

/// What the lamp attends to, kept, with none of the step's words (0.143).
#[test]
fn a_thought_attends_is_kept_and_has_no_words() {
    use pai_msgs::{AttendsTo, ThoughtAttends};
    let read: ThoughtAttends = contract(
        json!({"step": "s-1", "to": "thing", "since_us": 5, "seen_at_us": 4}),
        &["step", "to", "since_us"],
    );
    assert_eq!((read.check(), read.to), (Ok(()), AttendsTo::Thing));
    for (step, since_us, seen_at_us) in [("", 5, None), ("s-1", 0, None), ("s-1", 5, Some(0))] {
        let wrong = ThoughtAttends {
            step: step.into(),
            since_us,
            seen_at_us,
            ..read.clone()
        };
        assert!(wrong.check().is_err(), "{wrong:?}");
    }
    // Said again by a later step, never by an earlier one.
    for (said_at_us, right) in [(Some(9), true), (Some(4), false)] {
        let again = ThoughtAttends {
            said_at_us,
            ..read.clone()
        };
        assert_eq!(again.check().is_ok(), right, "{again:?}");
    }
    // Where the thing is, in that picture alone (0.134).
    let at = |x: f32, y: f32| Some(pai_msgs::Place { x, y });
    let placed = ThoughtAttends {
        at: at(0.46, 0.8),
        ..read.clone()
    };
    assert_eq!(placed.check(), Ok(()));
    let wrong = [
        ThoughtAttends {
            at: at(1.2, 0.5),
            ..read.clone()
        },
        ThoughtAttends {
            seen_at_us: None,
            ..placed.clone()
        },
        ThoughtAttends {
            to: AttendsTo::Person,
            ..placed
        },
    ];
    for wrong in wrong {
        assert!(wrong.check().is_err(), "{wrong:?}");
    }
}

#[test]
fn a_thought_steps_text_and_actions_are_bounded() {
    let read: ThoughtStep = serde_json::from_value(step()).unwrap();
    let mut clock_with_cause = read.clone();
    clock_with_cause.cause = StepCause::Clock;
    assert!(clock_with_cause.check().is_err());
    let mut no_id = read.clone();
    no_id.id = "a step".into();
    assert!(no_id.check().is_err());
    let mut no_time = read.clone();
    no_time.at_us = 0;
    assert!(no_time.check().is_err());
    let mut long = read.clone();
    long.answers.thought = "x".repeat(ThoughtStep::TEXT_MOST + 1);
    assert!(long.check().is_err());
    let mut at_most = read.clone();
    at_most.answers.thought = "x".repeat(ThoughtStep::TEXT_MOST);
    assert_eq!(at_most.check(), Ok(()));
    let mut two_lines = read.clone();
    two_lines.answers.seeing = "one\ntwo".into();
    assert!(two_lines.check().is_err());
    // A talk names the line it answers, by its id.
    assert_eq!(read.actions[2].answers.as_deref(), Some("line-9"));
    let mut own_talk = read.clone();
    own_talk.actions[2].answers = None;
    assert_eq!(own_talk.check(), Ok(()));
    let mut not_a_line = read.clone();
    not_a_line.actions[2].answers = Some("the last line".into());
    assert!(not_a_line.check().is_err());
    // Any other act names the line in which a person asked for it.
    let mut a_light_asked_for = read.clone();
    a_light_asked_for.actions[1].answers = Some("line-9".into());
    assert_eq!(a_light_asked_for.check(), Ok(()));
    let mut empty_what = read.clone();
    empty_what.actions[0].what = String::new();
    assert!(empty_what.check().is_err());
    let mut many = read.clone();
    many.actions = vec![read.actions[0].clone(); ThoughtStep::ACTIONS_MOST + 1];
    assert!(many.check().is_err());
    let mut bad_arg = read.clone();
    bad_arg.actions[1]
        .args
        .insert("Not A Code".into(), json!(1));
    assert!(bad_arg.check().is_err());
    let mut big_args = read.clone();
    big_args.actions[1].args.insert(
        "blob".into(),
        json!("x".repeat(ThoughtStep::ARGS_BYTES_MOST)),
    );
    assert!(big_args.check().is_err());
}

/// A program's own line for the schedule is an app's to ask, without a caller beside it, and as long
/// as the schedule takes one; any other call keeps the act's own limit.
#[test]
fn a_line_for_the_schedule_is_an_apps_and_as_long_as_the_schedule_takes() {
    let ask = |what: &str, from: &str, text: usize, caller: serde_json::Value| {
        let request: pai_msgs::ActRequest = serde_json::from_value(json!({
            "id": "k1", "at_us": 1, "cause": "k1", "asked_by": "k1", "from": from,
            "caller": caller,
            "action": {"kind": "call", "what": what, "args": {"text": "x".repeat(text)}}}))
        .unwrap();
        request.check().is_ok()
    };
    let most = pai_msgs::Actor::SCHEDULE_CHANGE_MOST - r#"{"text":""}"#.len();
    assert!(ask("schedule_change", "app", most, json!(null)));
    assert!(!ask("schedule_change", "app", most + 1, json!(null)));
    assert!(!ask("schedule_change", "talk", 1, json!(null)));
    assert!(!ask("schedule_change", "app", 1, json!({})));
    assert!(ask("set_timer", "app", 1, json!({})));
    assert!(!ask(
        "set_timer",
        "app",
        ThoughtStep::ARGS_BYTES_MOST,
        json!(null)
    ));
}

/// A paired computer's name comes from `pai-control` alone, a developer's program's from the bridge.
#[test]
fn a_computers_name_is_its_doors_to_give() {
    let may = pai_msgs::ActAskReply::may_name;
    let (control, bridge) = (Some("pai-control.service"), Some("pai-bridge.service"));
    let (paired, program) = (Some("control:c_1"), Some("skill:my-show#1"));
    assert!(may(control, paired) && !may(control, program) && may(control, None));
    assert!(may(bridge, program) && !may(bridge, paired));
    assert!(may(None, paired) && may(None, program));
}

/// A skill names itself under its own prefix, a computer always and never as the lamp. The app needs
/// no name, and what anyone else says is read by nobody.
#[test]
fn an_act_goes_under_its_askers_own_name() {
    let ask = |from: &str, source: serde_json::Value| {
        let mut args = serde_json::json!({});
        if !source.is_null() {
            args["source"] = source;
        }
        let request: pai_msgs::ActRequest = serde_json::from_value(serde_json::json!({
            "id": "a1", "at_us": 1, "from": from,
            "action": {"kind": "light", "what": "blue", "args": args}}))
        .unwrap();
        let checked = request.check().is_ok();
        checked.then(|| request.source().map(str::to_owned))
    };
    let named = |source: &str| Some(Some(source.to_owned()));
    assert_eq!(ask("computer", "control:c_1".into()), named("control:c_1"));
    assert_eq!(ask("computer", ().into()), None);
    let show = "skill:my-show#3fa9c1-2";
    assert_eq!(ask("computer", show.into()), named(show));
    assert_eq!(ask("computer", "build#3fa9".into()), named("build#3fa9"));
    let feelings = "expression-feeling";
    for lamps in [
        "cloud",
        "pai-act",
        "pai-light",
        "light",
        "light-theirs",
        "pai-act-said",
        "agent:7",
        "expression",
        feelings,
    ] {
        assert_eq!(ask("computer", lamps.into()), None, "{lamps}");
    }
    assert_eq!(ask("computer", "".into()), None);
    assert_eq!(ask("computer", "control:".into()), None);
    assert_eq!(ask("skill", "skill:tea".into()), named("skill:tea"));
    assert_eq!(ask("skill", ().into()), Some(None));
    assert_eq!(ask("skill", "control:c_1".into()), None);
    assert_eq!(ask("app", ().into()), named("cloud"));
    assert_eq!(ask("thought", "control:c_1".into()), Some(None));
}

/// An agent's act names its work and says nothing of who asked; no other act names one. Its door
/// asks for an agent alone, and the talker never does.
#[test]
fn an_agents_act_names_its_work_and_never_who_asked() {
    use pai_msgs::ActFrom;
    let ask = |from: &str, task: serde_json::Value, kind: &str, by: Option<&str>| {
        let request: pai_msgs::ActRequest = serde_json::from_value(serde_json::json!({
            "id": "a1", "at_us": 1, "from": from, "task": task, "asked_by": by,
            "action": {"kind": kind, "what": "nod"}}))
        .unwrap();
        request.check().is_ok()
    };
    assert!(ask("agent", 7.into(), "body", None));
    assert!(!ask("agent", 7.into(), "body", Some("line-1")));
    assert!(!ask("agent", 7.into(), "skill", None));
    assert!(!ask("agent", 0.into(), "body", None));
    assert!(!ask("agent", ().into(), "body", None));
    // Its light has its end: one with none would be the person's own.
    let light = |args: serde_json::Value, what: &str| {
        serde_json::from_value::<ActRequest>(serde_json::json!({"id": "l1", "at_us": 1,
            "from": "agent", "task": 7,
            "action": {"kind": "call", "what": what, "args": args}}))
        .unwrap()
        .check()
        .is_ok()
    };
    assert!(light(
        serde_json::json!({"to": "blue", "seconds": 5}),
        "light"
    ));
    assert!(!light(serde_json::json!({"to": "blue"}), "light"));
    assert!(!light(
        serde_json::json!({"text": "tea", "seconds": 5}),
        "set_timer"
    ));
    // A timer says whose it is, one person's or the room's, and is one of the schedule's own functions.
    let timer = |what: &str, caller: serde_json::Value| {
        let request: ActRequest =
            serde_json::from_value(serde_json::json!({"id": "t1", "at_us": 1,
            "from": "agent", "task": 7, "caller": caller,
            "action": {"kind": "call", "what": what, "args": {"text": "tea", "seconds": 5}}}))
            .unwrap();
        request.check().is_ok()
    };
    let person = "p-0123456789abcdef";
    let theirs = serde_json::json!({"asker": {"person": person}, "setter": person});
    assert!(timer("set_timer", theirs.clone()));
    assert!(timer("cancel_reminder", serde_json::json!({})));
    assert!(!timer("set_timer", serde_json::json!({"everyone": true})));
    assert!(!timer("schedule_change", theirs.clone()));
    assert!(!timer("volume_up", theirs));
    assert!(!ask("talk", 7.into(), "body", None));
    assert!(ask("talk", ().into(), "body", None));
    let may = pai_msgs::ActAskReply::may_ask;
    for (unit, from, asks) in [
        ("pai-mind.service", ActFrom::Talk, true),
        ("pai-mind.service", ActFrom::Agent, false),
        ("pai-control.service", ActFrom::Agent, true),
        ("pai-control.service", ActFrom::Talk, false),
        ("pai-control.service", ActFrom::App, true),
        ("pai-voice.service", ActFrom::Talk, false),
        ("pai-voice.service", ActFrom::App, false),
        ("pai-cloud.service", ActFrom::App, true),
        ("pai-cloud.service", ActFrom::Talk, false),
        ("pai-bridge.service", ActFrom::App, true),
        ("pai-bridge.service", ActFrom::Agent, false),
        ("pai-tasks.service", ActFrom::App, false),
        ("pai-tasks.service", ActFrom::Agent, true),
        ("pai-skills.service", ActFrom::Skill, true),
        ("pai-skills.service", ActFrom::Talk, false),
        ("pai-control.service", ActFrom::Computer, true),
        ("pai-cloud.service", ActFrom::Computer, false),
        ("pai-bridge.service", ActFrom::Computer, true),
        ("pai-bridge.service", ActFrom::Talk, false),
    ] {
        assert_eq!(may(Some(unit), from), asks, "{unit} {from:?}");
    }
}

/// `act/ask` says given, waits or refused: only what waits is behind another act, and a refusal
/// says why. A setting is the talker's to ask, never a step's.
#[test]
fn an_asked_act_is_given_waits_or_is_refused() {
    declared("act/ask/request", ActAskReply::request_declaration());
    declared("act/ask/reply", ActAskReply::declaration());
    for good in [
        json!({"turn": "given", "next": "Say it has begun.", "result": {"volume": 40}}),
        json!({"turn": "waits", "behind": "attention-1"}),
        json!({"turn": "waits"}),
        json!({"turn": "refused", "why": "leased"}),
    ] {
        let reply: ActAskReply = serde_json::from_value(good).unwrap();
        assert_eq!(reply.check(), Ok(()), "{reply:?}");
    }
    for bad in [
        json!({"turn": "busy"}),
        json!({"turn": "refused"}),
        json!({"turn": "given", "why": "held"}),
        json!({"turn": "given", "behind": "attention-1"}),
    ] {
        let reply: ActAskReply = serde_json::from_value(bad).unwrap();
        assert!(reply.check().is_err(), "{reply:?}");
    }
    let step = |kind: &str| -> ThoughtStep {
        serde_json::from_value(json!({"id": "s1", "at_us": 1, "cause": "clock",
        "answers": {"seeing": "", "listening": "", "people": "", "mood": "", "awareness": "",
            "thought": "", "habits": "", "selection": "", "learning": "", "notes": ""},
        "actions": [{"kind": kind, "what": "nod"}]}))
        .unwrap()
    };
    assert_eq!(step("body").check(), Ok(()));
    assert!(step("call").check().is_err());
}

/// Stage 1, seam 1: a move sent whole on `act/request` is a skill's own, or the glance at a sudden
/// sound, which its script would begin too late.
#[test]
fn a_skill_or_expression_sends_a_drawn_move_to_be_given_its_turn() {
    let ask = |from: &str, kind: &str, frames: usize| -> pai_msgs::ActRequest {
        serde_json::from_value(
            json!({"id": "run-1-0", "at_us": 9, "cause": "run-1", "from": from,
            "action": {"kind": kind, "what": "wave-to-you"},
            "drawn": {"step_ms": 40, "frames": vec![[0; 5]; frames]}}),
        )
        .unwrap()
    };
    assert_eq!(ask("skill", "body", 3).check(), Ok(()));
    assert_eq!(ask("expression", "body", 3).check(), Ok(()));
    assert!(ask("skill", "body", 1).check().is_err());
    assert!(ask("skill", "light", 3).check().is_err());
    for from in ["thought", "talk", "attention", "app"] {
        assert!(ask(from, "body", 3).check().is_err(), "{from}");
    }
}

/// A light over time goes beside the action, as a drawn move does: an action's own args hold 1 KB,
/// and one of all its frames is over 40.
#[test]
fn a_drawn_light_is_sent_whole_with_a_light() {
    let ask = |from: &str, kind: &str, frames: usize| -> pai_msgs::ActRequest {
        serde_json::from_value(
            json!({"id": "run-1-1", "at_us": 9, "cause": "run-1", "from": from,
            "action": {"kind": kind, "what": "red"},
            "drawn": {"step_ms": 100, "frames": vec![vec![[255; 3]; 32]; frames]}}),
        )
        .unwrap()
    };
    let most = pai_msgs::DrawnLight::MOST_FRAMES;
    assert_eq!(ask("skill", "light", most).check(), Ok(()));
    assert!(ask("skill", "light", most + 1).check().is_err());
    assert!(ask("skill", "body", most).check().is_err());
    assert!(ask("thought", "light", most).check().is_err());
}

/// An act may name the line in which a person asked for it. One without is the lamp's own idea, and
/// is as it was on the wire.
#[test]
fn an_act_says_which_line_a_person_asked_for_it_in() {
    let ask = |asked_by: Option<&str>| -> pai_msgs::ActRequest {
        let mut wire = serde_json::json!({"id": "r1-0", "at_us": 1, "cause": "r1", "from": "skill",
            "action": {"kind": "body", "what": "nod"}});
        if let Some(line) = asked_by {
            wire["asked_by"] = line.into();
        }
        serde_json::from_value(wire).unwrap()
    };
    let asked = ask(Some("l-7"));
    assert_eq!(asked.asked_by.as_deref(), Some("l-7"));
    assert_eq!(asked.check(), Ok(()));
    assert!(ask(Some("")).check().is_err());
    let own = ask(None);
    assert_eq!(own.check(), Ok(()));
    assert!(
        serde_json::to_value(&own)
            .unwrap()
            .get("asked_by")
            .is_none()
    );
}

/// A move or a light may name the phrase it goes with; a talk may not, and a
/// request without one is as it was on the wire.
#[test]
fn only_a_move_or_a_light_goes_with_a_phrase() {
    let ask = |kind: &str, when: serde_json::Value| -> pai_msgs::ActRequest {
        let mut wire = serde_json::json!({"id": "a1", "at_us": 1, "cause": null, "from": "talk",
            "action": {"kind": kind, "what": "nod"}});
        if !when.is_null() {
            wire["when"] = when;
        }
        serde_json::from_value(wire).unwrap()
    };
    let phrase = serde_json::json!({"of": "l-7", "mark": "m1"});
    assert!(ask("body", phrase.clone()).check().is_ok());
    assert!(ask("light", phrase.clone()).check().is_ok());
    assert!(ask("talk", phrase.clone()).check().is_err());
    assert!(
        ask("body", serde_json::json!({"of": "", "mark": "m1"}))
            .check()
            .is_err()
    );
    let plain = ask("body", serde_json::Value::Null);
    assert!(plain.check().is_ok());
    assert!(serde_json::to_value(&plain).unwrap().get("when").is_none());
}

/// Two lamps begin an act of the library at one moment; nothing else has one, and nobody names both.
#[test]
fn only_an_act_begins_at_a_moment() {
    let ask = |kind: &str, when: serde_json::Value| {
        serde_json::from_value::<pai_msgs::ActRequest>(
            json!({"id": "a1", "at_us": 1, "cause": null, "from": "talk",
            "action": {"kind": kind, "what": "nod"}, "when": when}),
        )
    };
    let act = ask("act", json!({"at_us": 7})).unwrap();
    assert_eq!((act.check(), act.moment_us()), (Ok(()), Some(7)));
    assert!(act.phrase().is_none());
    assert_eq!(
        serde_json::to_value(&act).unwrap()["when"],
        json!({"at_us": 7})
    );
    assert!(ask("body", json!({"at_us": 7})).unwrap().check().is_err());
    assert!(ask("act", json!({"at_us": 7, "of": "l-7", "mark": "m1"})).is_err());
}

/// An act of the library is told with what it is made of, and open only where its file says so.
#[test]
fn an_act_of_the_library_has_a_digest() {
    let act = |digest: &str| pai_msgs::NamedAct {
        name: "nod".into(),
        line: "It nods.".into(),
        digest: digest.into(),
        open: false,
        voice: None,
        voice_only: false,
        says: Vec::new(),
        reflex: false,
    };
    let good = act(&"0a".repeat(32));
    assert_eq!(good.check(), Ok(()));
    assert!(serde_json::to_value(&good).unwrap().get("open").is_none());
    for bad in ["", "0a", &"0A".repeat(32), &"zz".repeat(32)] {
        assert!(act(bad).check().is_err(), "{bad}");
    }
    // How the voice says its words (0.221): plain ones, as they go to it in brackets.
    let voiced = |voice: Option<&str>| pai_msgs::NamedAct {
        voice: voice.map(str::to_owned),
        voice_only: true,
        ..good.clone()
    };
    assert_eq!(voiced(Some("yawning, sleepy")).check(), Ok(()));
    for bad in [None, Some(""), Some(" "), Some("a] b"), Some("a\nb")] {
        assert!(voiced(bad).check().is_err(), "{bad:?}");
    }
    // What it says itself (0.256): plain words with the voice's tags, and a list of before has none.
    let says = |words: &str| pai_msgs::NamedAct {
        says: vec![words.into()],
        ..good.clone()
    };
    assert_eq!(says("[sleepy, soft] Mrrrow?").check(), Ok(()));
    for bad in ["", " ", "a\nb", &"a".repeat(481)] {
        assert!(says(bad).check().is_err(), "{bad:?}");
    }
    assert!(serde_json::to_value(&good).unwrap().get("says").is_none());
    // A reflex is the lamp's own: no agent and no computer is offered it.
    let hm = pai_msgs::NamedAct {
        name: "hm".into(),
        reflex: true,
        ..good.clone()
    };
    let library = pai_msgs::ActLibrary {
        acts: vec![good, hm],
    };
    assert_eq!(library.moves().collect::<Vec<_>>(), ["nod"]);
    assert!(!library.has_move("hm"));
}

/// The lamp's own notes alone come by it: a person's line is on `hearing/line` (contract 0.153).
#[test]
fn a_note_goes_to_the_mind_by_a_private_ask() {
    let ask: MindHearRequest = contract(
        json!({"line": "voice-1.2-3", "words": "Tell them the poem is ready."}),
        &["line", "words"],
    );
    assert_eq!((ask.check(), ask.care), (Ok(()), false));
    const { assert!(MindHearRequest::PRIVATE) };
    for bad in ["", " ", &"a".repeat(4_001)] {
        let words = bad.to_owned();
        assert!(
            MindHearRequest {
                words,
                ..ask.clone()
            }
            .check()
            .is_err()
        );
    }
    // The end of a line's second reading may have brought no words.
    let none = MindHearRequest {
        words: String::new(),
        again: true,
        ..ask.clone()
    };
    assert_eq!((none.check(), none.none_heard), (Ok(()), false));
    // Or was made, and there were none: said of nothing else.
    let none_heard = |ask: MindHearRequest| MindHearRequest {
        none_heard: true,
        ..ask
    };
    assert_eq!(none_heard(none.clone()).check(), Ok(()));
    let words = "And tomorrow?".to_owned();
    assert!(
        none_heard(MindHearRequest { words, ..none })
            .check()
            .is_err()
    );
    assert!(none_heard(ask).check().is_err());
    let taken: MindHearReply = contract(json!({"accepted": true}), &["accepted"]);
    assert_eq!(taken.check(), Ok(()));
}

/// `world/state`'s `happened`: an entry carries what its kind says and nothing else, its numbers grow, and
/// how a line was spoken is never in it. Its own three kinds are never on `world/events`.
#[test]
fn what_happened_carries_what_its_kind_says() {
    use pai_msgs::WorldHappened;
    let wire = serde_json::json!({"picture": {"at_us": 5}, "n": 814, "entries": [
        {"n": 812, "kind": "heard", "at_us": 9, "since_us": 7, "ref": "l7",
         "heard": {"words": "I need to focus.", "faced": true,
                   "called": {"open": true, "why": "window"}}},
        {"n": 813, "kind": "said", "at_us": 10, "since_us": 10, "ref": "a31",
         "said": {"text": "Okay.", "answers": "l7", "by": "lamp"}},
        {"n": 814, "kind": "arrived", "at_us": 11, "since_us": 11}]});
    let list: WorldHappened = serde_json::from_value(wire.clone()).unwrap();
    list.check().unwrap();
    assert_eq!(serde_json::to_value(&list).unwrap(), wire);
    let refused = |path: &str, value: serde_json::Value| {
        let mut wire = wire.clone();
        *wire.pointer_mut(path).unwrap() = value;
        serde_json::from_value::<WorldHappened>(wire)
            .unwrap()
            .check()
            .is_err()
    };
    assert!(
        refused("/entries/2/kind", serde_json::json!("said")),
        "said with nothing said"
    );
    assert!(
        refused("/entries/1/kind", serde_json::json!("arrived")),
        "words on an arrival"
    );
    assert!(refused("/entries/2/kind", serde_json::json!("talking")));
    assert!(
        refused("/entries/2/n", serde_json::json!(813)),
        "a number twice"
    );
    assert!(refused("/n", serde_json::json!(813)));
    assert!(refused("/entries/0/since_us", serde_json::json!(10)));
    assert!(refused("/entries/0/heard/words", serde_json::json!(" ")));
    assert!(refused("/entries/1/said/text", serde_json::json!("")));
    for kind in ["heard", "judged", "said"] {
        let event: WorldEvent =
            serde_json::from_value(serde_json::json!({"kind": kind, "at_us": 1})).unwrap();
        assert!(event.check().is_err(), "{kind}");
    }
}

/// What the mind says back to the world, and `world/state` carries whole (0.152).
#[test]
fn a_mind_state_has_a_why_exactly_while_it_cant_think() {
    use pai_msgs::{MindState, WorldState, WorldView};
    let read: MindState = contract(
        json!({
            "at_us": 9, "thinking": true, "since_us": 3,
            "attends": {"step": "s-1", "to": "thing", "since_us": 5, "seen_at_us": 4,
                        "at": {"x": 0.5, "y": 0.25}},
            "aware": {"at_us": 5, "what": "Sam is back."},
            "saw": {"at_us": 4, "what": "A mug by the window."},
            "withheld": {"at_us": 2, "why": "care"},
            "waits": [{"skill": "stuffy-air", "kind": "dusty", "since_us": 3}, {"skill": "quiet-focus", "since_us": 4, "people": ["p-1"]}],
            "said": [{"skill": "stuffy-air", "kind": "stuffy", "at_us": 4}],
        }),
        &["at_us", "thinking", "since_us"],
    );
    assert_eq!(read.check(), Ok(()));
    assert_eq!(MindState::gone(9).check(), Ok(()));
    assert_eq!(MindState::declaration().kind, Kind::Latest);
    declared("mind/state", MindState::declaration());
    assert_eq!(MindState::WRITERS, ThoughtStep::WRITERS);
    let off = |why: Option<&str>| MindState {
        thinking: false,
        why: why.map(str::to_owned),
        attends: None,
        ..read.clone()
    };
    assert_eq!(off(Some("offline")).check(), Ok(()));
    let wrong = [
        off(None),
        off(Some("tired")),
        MindState {
            why: Some("offline".into()),
            ..read.clone()
        },
        // It attends to nothing while it can't think, nor to what comes after it was said.
        MindState {
            attends: read.attends.clone(),
            ..off(Some("offline"))
        },
        MindState {
            at_us: 4,
            ..read.clone()
        },
        MindState {
            since_us: 0,
            ..read.clone()
        },
        // It noticed nothing that says nothing, nor from after it was said.
        MindState {
            aware: Some(pai_msgs::MindNotice {
                at_us: 5,
                what: " ".into(),
                forgot_us: None,
            }),
            ..read.clone()
        },
        MindState {
            saw: Some(pai_msgs::MindNotice {
                at_us: read.at_us + 1,
                what: "A mug.".into(),
                forgot_us: None,
            }),
            ..read.clone()
        },
        MindState {
            chose: vec![
                pai_msgs::MindReason {
                    step: "r1-7".into(),
                    notice: pai_msgs::MindNotice {
                        at_us: 5,
                        what: "Somebody came.".into(),
                        forgot_us: None,
                    },
                };
                pai_msgs::WorldSelf::LAST_MOST + 1
            ],
            ..read.clone()
        },
        MindState {
            said: vec![pai_msgs::MindSaid {
                at_us: read.at_us + 1,
                ..read.said[0].clone()
            }],
            ..read.clone()
        },
        // One skill waits once, and not since after it was said.
        MindState {
            waits: vec![read.waits[0].clone(), read.waits[0].clone()],
            ..read.clone()
        },
        MindState {
            waits: vec![pai_msgs::MindWish {
                since_us: read.at_us + 1,
                ..read.waits[0].clone()
            }],
            ..read.clone()
        },
        MindState {
            withheld: Some(pai_msgs::MindWithheld {
                at_us: read.at_us + 1,
                why: pai_msgs::memory_record::Withheld::Care,
            }),
            ..read.clone()
        },
    ];
    for wrong in wrong {
        assert!(wrong.check().is_err(), "{wrong:?}");
    }
    let state: WorldState = serde_json::from_value(state()).unwrap();
    let view = WorldView {
        signals: Some(pai_msgs::WorldSignals {
            mind: Some(read.clone()),
            ..Default::default()
        }),
        ..WorldView::from_state(state)
    };
    assert_eq!(view.check(), Ok(()));
    let said = serde_json::to_value(&view).unwrap();
    assert_eq!(
        said["signals"]["mind"],
        serde_json::to_value(&read).unwrap()
    );
}

/// What the talk says back to the world, and what the world makes of it (0.162).
#[test]
fn the_talk_says_which_line_it_answers_and_how_far_it_is() {
    use pai_msgs::{MindDecision, TalkState, WorldTalk};
    let read: TalkState = contract(
        json!({"at_us": 9, "answers": "h-1.2-3", "at_it": true, "said": "Once a fox ",
               "withheld": "care"}),
        &["at_us"],
    );
    assert_eq!(read.check(), Ok(()));
    declared("talk/state", TalkState::declaration());
    assert_eq!(TalkState::WRITERS, MindDecision::WRITERS);
    let nobody = TalkState {
        at_us: 9,
        ..Default::default()
    };
    assert_eq!(nobody.check(), Ok(()));
    let to_no_line = TalkState {
        answers: None,
        ..read.clone()
    };
    // A long answer is told from its beginning, as far as there is room, and no letter is cut in two.
    let mut long = read.clone();
    long.says(&"é".repeat(TalkState::SAID_MOST));
    assert!(long.said.starts_with("Once a fox é") && long.said.len() >= TalkState::SAID_MOST - 1);
    assert_eq!(long.check(), Ok(()));
    long.said.push_str("more");
    let at_no_time = TalkState { at_us: 0, ..read };
    for wrong in [to_no_line, at_no_time, long] {
        assert!(wrong.check().is_err());
    }
    let _: WorldTalk = contract(
        json!({"line": "h-1.2-3", "since_us": 5, "said": "Once a fox ", "withheld": "care"}),
        &["line", "since_us"],
    );
}

/// Contract 0.122: a stop says when it was asked, never later than the gate took it, and one kept
/// from a gate before it is read by when it was taken. Only a settled verdict says what a line was
/// over.
#[test]
fn a_stop_says_when_it_was_asked_and_a_settled_line_what_it_was_over() {
    declared(
        "gate/ask_stop/request",
        pai_msgs::GateAskStopRequest::declaration(),
    );
    declared(
        "gate/ask_stop/reply",
        pai_msgs::GateAskStopReply::declaration(),
    );
    declared(
        "gate/mute/request",
        pai_msgs::GateMuteRequest::declaration(),
    );
    declared("gate/mute/reply", pai_msgs::GateMuteReply::declaration());
    let stop = |said: serde_json::Value| -> GateStop {
        let mut stop = json!({"id": "line-1", "by": "said", "at_us": 9});
        if !said.is_null() {
            stop["said_us"] = said;
        }
        serde_json::from_value(stop).unwrap()
    };
    assert_eq!(
        (stop(json!(null)).check(), stop(json!(null)).said()),
        (Ok(()), 9)
    );
    assert_eq!((stop(json!(4)).check(), stop(json!(4)).said()), (Ok(()), 4));
    assert!(stop(json!(10)).check().is_err() && stop(json!(0)).check().is_err());
    let verdict = |settled: bool, over: serde_json::Value| -> CallVerdict {
        serde_json::from_value(json!({"line": "line-1", "called": {"open": false},
            "waited_ms": 1, "at_us": 9, "settled": settled, "over": over}))
        .unwrap()
    };
    assert_eq!(verdict(true, json!(["words", "move"])).check(), Ok(()));
    assert_eq!(verdict(false, json!([])).check(), Ok(()));
    assert!(verdict(false, json!(["move"])).check().is_err());
    assert!(verdict(true, json!(["move", "move"])).check().is_err());
    // A stop and a wait say when their line ended at once, as they end what was asked before that.
    let early = |kind| CallVerdict {
        kind: Some(kind),
        ended_us: Some(8),
        again: None,
        ..verdict(false, json!([]))
    };
    assert_eq!(early(CallKind::Stop).check(), Ok(()));
    assert_eq!(early(CallKind::Pause).check(), Ok(()));
    assert!(early(CallKind::Start).check().is_err());
}

/// A task's args (contract 0.185): a stop names a work by its number, or the only one going, and
/// who asks is memory's id. Both are the talk's, which has a person's line. Work and a skill are asked
/// for on `tasks/request` and nowhere else (0.217).
#[test]
fn the_talk_stops_work_and_says_who_asks_and_starts_none_here() {
    let good = |from: &str, args: serde_json::Value| {
        let ask = json!({"id": "a-1", "at_us": 5, "from": from, "cause": "l-1",
            "asked_by": "l-1", "action": {"kind": "task", "what": "stop", "args": args}});
        serde_json::from_value::<pai_msgs::ActRequest>(ask)
            .unwrap()
            .check()
            .is_ok()
    };
    let ana = "p-00000000000000aa";
    for (args, taken) in [
        (json!({"stop": true}), true),
        (json!({"stop": 7}), true),
        (json!({"stop": 7, "person": ana}), true),
        (json!({"sign_in": "start", "person": ana}), true),
        // What they said to an agent's question (contract 0.312).
        (
            json!({"answer": {"task": 7, "word": 5, "yes": true, "words": "Yes."}}),
            true,
        ),
        (json!({"person": ana}), false),
        (json!({"stop": false}), false),
        (json!({"stop": 0}), false),
        (json!({"stop": "poem"}), false),
        (json!({"stop": 7, "person": "Ana"}), false),
        (json!({"stop": 7, "person": null}), false),
        (json!({"on": "robot", "person": ana}), false),
        (json!({"skill": "look-for-things"}), false),
    ] {
        assert_eq!(good("talk", args.clone()), taken, "{args}");
        assert!(!good("thought", args.clone()), "{args}");
        assert!(!good("skill", args.clone()), "{args}");
    }
}

/// Contract 0.217: a skill is asked for by either mind alone, by its name and with its words; who
/// asked and when only with the line they asked it in. Other work is the talk's to ask for, for a
/// person's line, and goes where they said.
#[test]
fn both_minds_ask_for_a_skill_and_the_talk_for_other_work() {
    use pai_msgs::TasksRequest;
    let whole = json!({"id": "d-1-a1", "at_us": 9, "from": "talk", "skill": "look-for-things",
        "words": "Where are my keys?", "cause": "l-1", "line_us": 7,
        "person": "p-00000000000000aa"});
    let good = |change: serde_json::Value| {
        let mut ask = whole.clone();
        for (field, value) in change.as_object().unwrap() {
            ask[field] = value.clone();
        }
        serde_json::from_value::<TasksRequest>(ask).is_ok_and(|ask| ask.check().is_ok())
    };
    let own = json!({"from": "thought", "cause": null, "line_us": null, "person": null});
    for (change, taken) in [
        (json!({}), true),
        (json!({"line_us": null, "person": null}), true),
        (own, true),
        (json!({"from": "skill"}), false),
        (json!({"from": "agent"}), false),
        (json!({"skill": "Look for things"}), false),
        (json!({"words": " "}), false),
        (json!({"person": "Ana"}), false),
        (json!({"cause": null}), false),
        (json!({"cause": null, "line_us": null}), false),
        (json!({"skill": null}), true),
        (json!({"skill": null, "on": "robot"}), true),
        (json!({"skill": null, "on": "claude on Ana's laptop"}), true),
        (json!({"skill": null, "on": "Robot"}), false),
        (json!({"skill": null, "on": " "}), false),
        (json!({"on": "office"}), false),
        (json!({"skill": null, "from": "thought"}), false),
        (
            json!({"skill": null, "cause": null, "line_us": null}),
            false,
        ),
    ] {
        assert_eq!(good(change.clone()), taken, "{change}");
    }
    declared("tasks/request", TasksRequest::declaration());
}

/// Contract 0.324: the hearing can't know who said a line. `world/state` has it, in `signals.line` while
/// the line is open and in `happened` once it is over; what the line says of it itself stands.
#[test]
fn a_line_is_read_with_who_the_eyes_saw_saying_it() {
    let line = |whole: bool| -> HearingLine {
        serde_json::from_value(
            json!({"line": "l-2", "final": whole, "called": {"open": false},
            "start_us": 5, "words": "and mine"}),
        )
        .unwrap()
    };
    let heard = |id: &str, who: u8, face: &str| {
        json!({"n": who, "kind": "heard", "at_us": 9, "since_us": 9, "ref": id,
            "heard": {"words": "and mine", "who": who, "face": face, "faced": true}})
    };
    let open = json!({"signals": {"line": {"line": "l-2", "who": 0, "face": "f7"}}});
    let seen = line(false).as_seen_in(&open);
    seen.check().unwrap();
    assert_eq!((seen.who, seen.face.as_deref()), (Some(0), Some("f7")));
    let over = json!({"signals": {"line": {"line": "l-3", "who": 0, "face": "f9"}},
        "happened": {"entries": [heard("l-1", 0, "f1"), heard("l-2", 1, "f2"),
            {"n": 3, "kind": "judged", "ref": "l-2", "judged": {"open": true}}]}});
    let seen = line(true).as_seen_in(&over);
    seen.check().unwrap();
    assert_eq!((seen.who, seen.face.as_deref()), (Some(1), Some("f2")));
    assert!(seen.faced);
    // Not there, or said by the line itself.
    assert_eq!(line(true).as_seen_in(&json!({})), line(true));
    let own = HearingLine {
        who: Some(3),
        face: Some("f3".into()),
        ..line(true)
    };
    let seen = own.as_seen_in(&over);
    assert_eq!((seen.who, seen.face.as_deref()), (Some(3), Some("f3")));
}

/// The world has the line as it was open and hasn't read its end yet: that doesn't take away the number it has now.
#[test]
fn only_a_line_that_is_over_is_told_better_whose_voice_it_was() {
    let line: HearingLine = serde_json::from_value(json!({"line": "l-2", "final": true,
        "called": {"open": false}, "start_us": 5, "words": "and mine",
        "sound": {"for_ms": 900, "voice": 7}}))
    .unwrap();
    let voice = |world: serde_json::Value| {
        let seen = line.clone().as_seen_in(&world);
        seen.sound.unwrap().voice
    };
    let open = json!({"line": "l-2", "sound": {"for_ms": 500}});
    assert_eq!(voice(json!({"signals": {"line": open.clone()}})), Some(7));
    let over = |sound: serde_json::Value| {
        json!({"signals": {"line": open.clone()}, "happened": {"entries": [
            {"n": 1, "kind": "heard", "ref": "l-2", "heard": {"words": "and mine", "sound": sound}}]}})
    };
    assert_eq!(voice(over(json!({"for_ms": 900, "voice": 9}))), Some(9));
    assert_eq!(voice(over(json!({"for_ms": 900}))), None);
}

/// An older `pai-world` says no more than that a line opened nothing: that may have been a stop. What it says stands with
/// a judgment alone, and never against it.
#[test]
fn whom_a_line_was_for_is_never_guessed_from_what_it_opened() {
    let list = |judged: serde_json::Value| {
        let mut entry = json!({"n": 1, "kind": "heard", "at_us": 5, "since_us": 5, "ref": "l-1",
            "heard": {"words": "Stop.", "faced": false}});
        for (field, value) in judged.as_object().unwrap() {
            match field.as_str() {
                "called" => entry["heard"]["called"] = value.clone(),
                _ => entry[field] = value.clone(),
            }
        }
        let list: pai_msgs::WorldHappened =
            serde_json::from_value(json!({"n": 1, "entries": [entry]})).unwrap();
        let ok = list.check().is_ok();
        (ok, list.to_the_lamp(&list.entries[0]))
    };
    let (open, closed) = (json!({"open": true, "why": "name"}), json!({"open": false}));
    for (judged, says) in [
        (json!({}), None),
        (json!({"called": closed}), None),
        (json!({"called": closed, "said_to": "phone"}), Some(false)),
        (json!({"called": closed, "to_the_lamp": true}), Some(true)),
        (json!({"called": closed, "to_the_lamp": false}), Some(false)),
        (json!({"called": open}), Some(true)),
        (json!({"called": open, "to_the_lamp": true}), Some(true)),
    ] {
        assert_eq!(list(judged.clone()), (true, says), "{judged}");
    }
    for judged in [
        json!({"to_the_lamp": true}),
        json!({"called": open, "to_the_lamp": false}),
        json!({"called": closed, "to_the_lamp": true, "said_to": "phone"}),
    ] {
        assert!(!list(judged.clone()).0, "{judged}");
    }
}

#[test]
fn said_to_is_optional_and_only_for_settled_lines_not_addressed_to_the_lamp() {
    let mut v =
        json!({"line":"l-7","called":{"open":false},"waited_ms":200,"at_us":5,"settled":true});
    let check = |value: &Value| {
        let verdict: CallVerdict = serde_json::from_value(value.clone()).unwrap();
        verdict.check()
    };
    assert!(check(&v).is_ok());
    for to in [
        "person",
        "phone",
        "self",
        "pet",
        "radio",
        "own",
        "nobody",
        "not_known",
    ] {
        v["said_to"] = json!(to);
        let verdict: CallVerdict = serde_json::from_value(v.clone()).unwrap();
        assert!(verdict.check().is_ok());
        assert_eq!(serde_json::to_value(verdict).unwrap()["said_to"], to);
    }
    v["settled"] = json!(false);
    assert!(check(&v).is_err());
    v["settled"] = json!(true);
    for kind in ["pause", "stop"] {
        v["kind"] = json!(kind);
        assert!(check(&v).is_err());
    }
    v["kind"] = Value::Null;
    v["called"] = json!({"open":true,"why":"name"});
    assert!(check(&v).is_err());
}

/// Whether a skill's line fits is asked in one form (contract 0.394), and anything else in its place is refused.
#[test]
fn whether_a_line_fits_is_asked_in_one_form() {
    use pai_msgs::LineFits;
    let of = |body: serde_json::Value| LineFits::of(&body);
    let line = of(serde_json::json!({"fits": {"id": "a-1", "words": "Time for a break."}}));
    assert_eq!(line.unwrap().unwrap().id, "a-1");
    assert!(of(serde_json::json!({"impulses": []})).is_none());
    for bad in [
        serde_json::json!({"fits": {"id": "a 1", "words": ""}}),
        serde_json::json!({"fits": {"id": "a-1"}}),
        serde_json::json!({"fits": {"id": "a-1", "words": "x", "who": "p"}}),
        serde_json::json!({"fits": {"id": "a-1", "words": "x".repeat(100_000)}}),
    ] {
        assert!(of(bad).unwrap().is_err());
    }
}

/// Whoever takes a line out of the world's list has it as the ears said it, so nobody needs `hearing/line` beside it (contract 0.589).
/// `HappenedLine::of` doesn't build with a field that has no place; this shows that each has its own.
#[test]
fn a_line_comes_out_of_the_list_as_it_was_heard() {
    use pai_msgs::{Happened, HappenedLine, WorldEventKind};
    let whole = json!({"line": "l-1", "final": true, "called": {"open": true, "why": "name"}, "who": 1, "face": "face-3",
        "seen_by": "face", "faced": true, "start_us": 5, "words": "mấy giờ rồi", "words_before_name": true,
        "sound": {"for_ms": 900, "voice": 2, "sure": 90}, "voices": [{"of": "l-0", "voice": 2, "sure": 80}],
        "person_sure": 97, "opened": "person", "care": true, "harm": true, "again": "better", "language": "vi",
        "other_reading": {"language": "en", "words": "Hey Lamp"}});
    let nothing = json!({"line": "l-1", "final": true, "called": {"open": false}, "start_us": 5, "cut_answer": true,
        "again": "none", "first_words": "and then she said", "not_by": [4], "seen_by": "nobody_in_view"});
    let unread = json!({"line": "l-1", "final": true, "called": {"open": false}, "start_us": 5,
        "words_unknown": true, "again": "coming"});
    for said in [whole, nothing, unread] {
        let line: HearingLine = serde_json::from_value(said).unwrap();
        let entry = json!({"n": 1, "kind": WorldEventKind::Heard, "at_us": 9, "since_us": 5, "ref": "l-1",
            "heard": HappenedLine::of(&line)});
        let mut entry: Happened = serde_json::from_value(entry).unwrap();
        assert_eq!(entry.line().unwrap(), line);
        // What the mind made of it is its own word, and never comes back as the ears'.
        let settled = if line.called.open {
            json!({"open": false})
        } else {
            json!({"open": true, "why": "for_me"})
        };
        entry.heard.as_mut().unwrap().called = serde_json::from_value(settled).unwrap();
        assert_eq!(entry.line().unwrap(), line);
    }
}
