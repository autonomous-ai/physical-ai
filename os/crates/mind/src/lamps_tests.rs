use super::*;
use pai_msgs::{LampsHeard, LampsInvited, WorldEventKind};

fn entry(n: u64, kind: WorldEventKind) -> Happened {
    serde_json::from_value(
        json!({"n": n, "kind": kind, "at_us": n * 1_000_000, "since_us": n * 1_000_000}),
    )
    .unwrap()
}

fn heard(n: u64, to: Option<&str>, mine: bool, in_a_row: u32) -> Happened {
    Happened {
        lamp: Some(LampsHeard {
            id: "m1".into(),
            from: "lamp-1a2b".into(),
            to: to.map(str::to_owned),
            mine,
            text: "say \"hi\"".into(),
            in_a_row,
            at_us: n * 1_000_000,
        }),
        ..entry(n, WorldEventKind::LampSaid)
    }
}

fn wiggle() -> Vec<LampsAct> {
    vec![LampsAct {
        kind: LampsActKind::Body,
        what: "happy_wiggle".into(),
        args: Default::default(),
    }]
}

fn invited(n: u64, can: bool) -> Happened {
    Happened {
        invited: Some(LampsInvited {
            code: "ab12".into(),
            from: "lamp-1a2b".into(),
            mine: true,
            actions: wiggle(),
            start_us: 20_000_000,
            can,
            why_not: (!can).then(|| "clock_not_set".into()),
            at_us: n * 1_000_000,
        }),
        ..entry(n, WorldEventKind::LampInvited)
    }
}

fn plan(n: u64, state: LampsPlanState) -> Happened {
    Happened {
        plan: Some(LampsPlan {
            code: "ab12".into(),
            ask: "a-1".into(),
            at_us: n * 1_000_000,
            by: "lamp-1a2b".into(),
            with: vec!["lamp-1a2b".into()],
            index: 1,
            of: 2,
            actions: wiggle(),
            digest: None,
            start_us: 20_000_000,
            state,
            why: (state == LampsPlanState::Off).then(|| "a_person_stopped_it".into()),
        }),
        ..entry(n, WorldEventKind::LampsPlan)
    }
}

fn list(entries: Vec<Happened>) -> WorldHappened {
    WorldHappened {
        picture: None,
        n: entries.last().map_or(0, |last| last.n),
        entries,
    }
}

#[test]
fn a_lamps_words_are_told_as_a_lamps() {
    assert_eq!(
        told(&heard(1, Some("lamp-3c4d"), true, 4)).unwrap(),
        "lamp-1a2b (another lamp, not a person) said to you: \"say 'hi'\"; the 4th message between lamps \
         in a row, no person has spoken since"
    );
    assert_eq!(
        told(&heard(1, None, true, 1)).unwrap(),
        "lamp-1a2b (another lamp, not a person) said to every lamp here: \"say 'hi'\""
    );
    assert!(
        told(&heard(1, Some("lamp-a"), false, 1))
            .unwrap()
            .contains("said to lamp-a:")
    );
    assert_eq!(told(&entry(1, WorldEventKind::Touch)), None);
    assert_eq!(
        [1, 2, 3, 11, 22].map(nth),
        ["1st", "2nd", "3rd", "11th", "22nd"]
    );
}

#[test]
fn an_invitation_waits_until_it_is_answered_agreed_or_begun() {
    let open = list(vec![invited(8, true)]);
    assert_eq!(
        now(&open, 12_500_000),
        ["lamp-1a2b waits for your answer: happy wiggle together, code ab12, begins in 8 s."]
    );
    assert!(now(&open, 20_000_000).is_empty());
    assert!(
        now(&list(vec![invited(8, false)]), 9_000_000)[0]
            .ends_with("begins in 11 s; you can't join: clock not set.")
    );
    let mut answered = entry(9, WorldEventKind::Outcome);
    answered.went =
        serde_json::from_value(json!({"who": "lamps", "what": "decline.ab12", "outcome": "did"}))
            .unwrap();
    assert!(now(&list(vec![invited(8, true), answered]), 10_000_000).is_empty());
    let agreed = list(vec![invited(8, true), plan(9, LampsPlanState::Agreed)]);
    assert_eq!(
        now(&agreed, 15_000_000),
        ["You begin happy wiggle together with lamp-1a2b in 5 s, by itself (code ab12)."]
    );
    let off = list(vec![
        invited(8, true),
        plan(9, LampsPlanState::Agreed),
        plan(10, LampsPlanState::Off),
    ]);
    assert!(now(&off, 15_000_000).is_empty());
    assert_eq!(
        told(&off.entries[2]).unwrap(),
        "called off: happy wiggle together with lamp-1a2b: a person stopped it"
    );
    assert!(
        told(&invited(8, false))
            .unwrap()
            .ends_with("you can't: clock not set")
    );
}

#[test]
fn the_talker_is_told_of_lamps_only_when_there_are_some() {
    assert_eq!(note(None, 1), "");
    let quiet = json!({"happened": list(vec![entry(1, WorldEventKind::Touch)])});
    assert_eq!(note(Some(&quiet), 1), "");
    let world = json!({"happened": list(vec![heard(7, None, true, 1), invited(8, true)])});
    let said = note(Some(&world), 10_000_000);
    assert!(
        said.contains("- 3 s ago, lamp-1a2b (another lamp"),
        "{said}"
    );
    assert!(said.ends_with("begins in 10 s."), "{said}");
}

#[test]
fn a_call_becomes_one_act_or_a_code() {
    let call = |name: &str, args: Value| Call {
        id: "c".into(),
        name: name.into(),
        args,
    };
    let told = called(&call(TELL, json!({"text": " Lunch! ", "to": "lamp-1a2b"}))).unwrap();
    assert_eq!(
        (told.what.as_str(), &told.args["do"], &told.args["to"]),
        ("Lunch!", &json!("tell"), &json!("lamp-1a2b"))
    );
    let asked = called(&call(
        TOGETHER,
        json!({"do": "invite", "move": "nod", "light": "warm", "to": ""}),
    ))
    .unwrap();
    assert_eq!(
        (asked.what.as_str(), &asked.args["light"]),
        ("nod", &json!({"what": "warm"}))
    );
    assert!(!asked.args.contains_key("to"));
    let glow = called(&call(TOGETHER, json!({"do": "invite", "light": "warm"}))).unwrap();
    assert_eq!(
        (glow.what.as_str(), &glow.args["light"]),
        ("light", &json!({"what": "warm"}))
    );
    let joined = called(&call(TOGETHER, json!({"do": "join", "code": "ab12"}))).unwrap();
    assert_eq!(
        (joined.what.as_str(), &joined.args["do"]),
        ("ab12", &json!("join"))
    );
    for (args, why) in [
        (json!({"do": "invite", "move": "rm -rf"}), "unknown_move"),
        (json!({"do": "invite"}), "unknown_move"),
        (json!({"do": "invite", "light": "strobe"}), "unknown_move"),
        (json!({"do": "invite", "light": "settle"}), "unknown_move"),
        (json!({"do": "join"}), "no_code"),
        (json!({"do": "run", "code": "x"}), "do_what"),
        (json!({}), "do_what"),
    ] {
        assert_eq!(called(&call(TOGETHER, args)), Err(why));
    }
    assert_eq!(called(&call(TELL, json!({}))), Err("no_words"));
}

#[test]
fn who_has_what_it_sent_is_told_by_name() {
    let sent = |more: Value| {
        let mut said = json!({"id": "a-1", "got": [], "others": [], "at_us": 1});
        said.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        told(&Happened {
            sent: serde_json::from_value(said).unwrap(),
            ..entry(1, WorldEventKind::LampsSent)
        })
        .unwrap()
    };
    let told = |rest: &str| format!("what you sent the lamps: {rest}");
    assert_eq!(
        sent(json!({"got": ["lamp-a", "lamp-b"]})),
        told("lamp-a, lamp-b has it")
    );
    assert_eq!(
        sent(json!({"others": ["lamp-c"]})),
        told("no lamp has it; heard lately: lamp-c")
    );
    let no = json!({"joined": ["lamp-a"], "declined": [{"name": "lamp-b", "why": "too_late"}], "got": ["lamp-a", "lamp-b"]});
    assert_eq!(sent(no), told("lamp-a said yes; lamp-b said no: too late"));
}

#[test]
fn a_long_text_in_letters_of_many_bytes_is_cut_and_not_refused() {
    let act = action(TELL_OP, &"đ".repeat(400), None, None);
    assert!(act.check().is_ok() && act.what.len() == ThoughtStep::TEXT_MOST);
}

/// Agreed, its code is in the talker's note, so a later "call it off" has it; over or off, it is no use.
#[test]
fn the_code_is_told_while_there_is_something_to_stop() {
    let agreed = list(vec![plan(1, LampsPlanState::Agreed)]);
    let world = json!({"happened": agreed});
    // Waiting for its start, and playing.
    for now_us in [5_000_000, 21_000_000] {
        assert!(note(Some(&world), now_us).contains("(code ab12)"));
    }
    // Ended: its end alone is told, and no code from any of its lines.
    for state in [LampsPlanState::Off, LampsPlanState::Over] {
        let all = vec![
            invited(1, true),
            plan(2, LampsPlanState::Agreed),
            plan(3, state),
        ];
        let note = note(Some(&json!({"happened": list(all)})), 25_000_000);
        assert!(
            !note.contains("ab12") && !note.contains(", agreed:"),
            "{note}"
        );
        assert_eq!(
            note.matches("happy wiggle together with").count(),
            1,
            "{note}"
        );
    }
    // An invitation that waits for an answer has its code once, with how long is left.
    let open = json!({"happened": list(vec![invited(1, true)])});
    assert_eq!(note(Some(&open), 5_000_000).matches("ab12").count(), 1);
}

/// Asked for "cool white together", the talker had no such name, and chose `settle` (a real lamp, 25 Dec).
#[test]
fn every_colour_can_be_asked_for_together_and_is_told_by_how_it_looks() {
    let tool = tools(&crate::library::todays()).remove(1);
    assert!(
        tool["function"]["parameters"]["properties"]
            .get("move")
            .is_none()
    );
    let light = &tool["function"]["parameters"]["properties"]["light"];
    assert_eq!(light["enum"], json!(together_lights()));
    let looks = LOOKS.to_lowercase();
    for name in together_lights() {
        assert!(looks.contains(name), "{name}");
        let args = json!({"do": "invite", "light": name});
        let asked = called(&Call {
            id: "c".into(),
            name: TOGETHER.into(),
            args,
        })
        .unwrap();
        assert_eq!(asked.args["light"], json!({"what": name}));
    }
    assert_eq!(together_lights().len(), pai_msgs::Light::COLOURS.len() + 2);
    assert!(looks.contains("cool white"));
}

/// Only what its file opens to other lamps is offered to do together, and the thinking is told which.
#[test]
fn only_open_acts_are_offered_together() {
    let mut library = (*crate::library::of(&[("nod", "Nods."), ("hide", "Hides.")])).clone();
    library.acts[0].open = true;
    let tool = tools(&library).remove(1);
    let named = &tool["function"]["parameters"]["properties"]["move"]["enum"];
    assert_eq!(named, &json!(["nod"]));
    assert_eq!(
        crate::library::told_with_lamps(&library).unwrap(),
        "nod: Nods. Other lamps can do it with you.\nhide: Hides."
    );
}
