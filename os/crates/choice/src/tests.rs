use super::*;
use serde_json::json;

const S: u64 = 1_000_000;

fn impulse(id: &str, skill: &str, kind: Kind, words: bool, since_s: u64, until_s: u64) -> Impulse {
    Impulse {
        id: id.into(),
        skill: skill.into(),
        kind,
        words,
        plain: kind == Kind::Owed,
        person: None,
        since_us: since_s * S,
        until_us: until_s * S,
        facts: Map::new(),
    }
}

fn hello(since_s: u64) -> Impulse {
    plain(impulse(
        "welcome-back-1",
        "welcome-back",
        Kind::Moment,
        true,
        since_s,
        since_s + 60,
    ))
}

/// The hello has a plain way: Welcome back's own (contract 0.8).
fn plain(mut impulse: Impulse) -> Impulse {
    impulse.plain = true;
    impulse
}

fn has_run(acts: &[Act], skill: &str, plain: bool) -> bool {
    acts.iter().any(
        |act| matches!(act, Act::RunSkill { skill: s, plain: p, .. } if s == skill && *p == plain),
    )
}

fn asks_mind(acts: &[Act]) -> bool {
    acts.iter().any(|act| matches!(act, Act::AskMind { .. }))
}

fn reminder(since_s: u64) -> Impulse {
    impulse(
        "reminders-1",
        "reminders",
        Kind::Owed,
        true,
        since_s,
        since_s + 7_200,
    )
}

fn open(open: Open) -> Opening {
    Opening {
        open: Some(open),
        gate: Gate::open(),
        ..Opening::default()
    }
}

/// A choice whose gate is open, holding nothing.
fn gated() -> Choice {
    let mut choice = Choice::new();
    choice.gate(Gate::open());
    choice
}

fn shown(choice: &mut Choice, now_s: u64, impulses: &[Impulse]) {
    choice.impulses(
        now_s * S,
        &SkillImpulses {
            impulses: impulses.to_vec(),
        },
    );
}

fn verdicts(acts: &[Act]) -> Vec<(String, &'static str, String)> {
    acts.iter()
        .filter_map(|act| match act {
            Act::Decided(d) => Some((
                d.impulse.clone(),
                match d.verdict {
                    Verdict::Go => "go",
                    Verdict::Wait => "wait",
                    Verdict::Dropped => "dropped",
                },
                d.why.clone(),
            )),
            _ => None,
        })
        .collect()
}

fn outcome(cause: &str, outcome: &str) -> RobotOutcome {
    RobotOutcome {
        ask: "say-9".into(),
        cause: Some(cause.into()),
        who: "voice".into(),
        what: "say".into(),
        outcome: outcome.into(),
        why: None,
    }
}

#[test]
fn the_rule_for_each_kind_and_opening() {
    let now = 10 * S;
    let rows = [
        (hello(5), Open::Arrived, Verdict::Go, "open"),
        (hello(5), Open::Settled, Verdict::Go, "open"),
        (hello(5), Open::ToMe, Verdict::Wait, "talking"),
        (hello(5), Open::Busy, Verdict::Wait, "talking"),
        (hello(5), Open::Paused, Verdict::Wait, "pausing"),
        (hello(5), Open::Away, Verdict::Dropped, "left"),
        (reminder(5), Open::ToMe, Verdict::Wait, "talking_to_lamp"),
        (reminder(5), Open::Busy, Verdict::Wait, "talking"),
        (reminder(5), Open::Paused, Verdict::Go, "open"),
        (reminder(5), Open::Away, Verdict::Go, "owed"),
        (reminder(5), Open::Settled, Verdict::Go, "open"),
    ];
    for (impulse, at, verdict, why) in rows {
        assert_eq!(
            decide(&impulse, &open(at), false, now),
            (verdict, why),
            "{} at {at:?}",
            impulse.id
        );
    }
}

#[test]
fn an_owed_impulse_goes_over_others_talk_once_it_has_waited_long() {
    let owed = reminder(0);
    let at = open(Open::Busy);
    assert_eq!(
        decide(&owed, &at, false, OWED_WAITS_AT_MOST - 1),
        (Verdict::Wait, "talking")
    );
    assert_eq!(
        decide(&owed, &at, false, OWED_WAITS_AT_MOST),
        (Verdict::Go, "waited_long")
    );
    // Never over someone talking to the lamp.
    assert_eq!(
        decide(&owed, &open(Open::ToMe), false, OWED_WAITS_AT_MOST * 10).0,
        Verdict::Wait
    );
}

#[test]
fn expired_is_dropped_and_a_hold_or_no_world_waits() {
    let held = Opening {
        holds: vec![("speak".into(), "muted".into())],
        ..open(Open::Settled)
    };
    assert_eq!(decide(&hello(0), &held, false, S), (Verdict::Wait, "held"));
    // What a person asked for passes a hold: the voice keeps its own mute.
    assert_eq!(decide(&reminder(0), &held, false, S), (Verdict::Go, "open"));
    let no_world = Opening {
        gate: Gate::open(),
        ..Opening::default()
    };
    assert_eq!(
        decide(&hello(0), &no_world, false, S),
        (Verdict::Wait, "no_world")
    );
    assert_eq!(
        decide(&hello(0), &open(Open::Settled), false, 60 * S),
        (Verdict::Dropped, "expired")
    );
}

#[test]
fn the_opening_is_read_from_the_grown_world_view_or_from_todays_fields() {
    let grown = json!({"open": "paused", "hold": []});
    assert_eq!(Opening::from_world(&grown).open, Some(Open::Paused));
    assert!(Opening::from_world(&grown).holds.is_empty());
    let held = json!({"open": "settled", "hold": [{"scope": "speak", "why": "slide"}]});
    assert_eq!(
        Opening::from_world(&held).holds,
        [("speak".to_owned(), "slide".to_owned())]
    );
    let today = |people: u8, talking: bool, to: &str, conversation: bool| {
        json!({"people_in_view": people, "someone_talking": talking, "talking_to": to,
               "conversation_open": conversation, "muted": false, "privacy": "open"})
    };
    assert_eq!(
        Opening::from_world(&today(0, false, "unknown", false)).open,
        Some(Open::Away)
    );
    assert_eq!(
        Opening::from_world(&today(1, false, "unknown", false)).open,
        Some(Open::Settled)
    );
    assert_eq!(
        Opening::from_world(&today(2, true, "each_other", false)).open,
        Some(Open::Busy)
    );
    assert_eq!(
        Opening::from_world(&today(1, true, "lamp", true)).open,
        Some(Open::ToMe)
    );
    let muted = json!({"people_in_view": 1, "someone_talking": false, "muted": true});
    assert_eq!(
        Opening::from_world(&muted).holds,
        [("speak".to_owned(), "muted".to_owned())]
    );
}

#[test]
fn a_hello_and_a_reminder_at_one_opening_go_to_the_mind_together_hello_first() {
    let mut choice = gated();
    choice.world(open(Open::Arrived));
    shown(&mut choice, 10, &[reminder(8), hello(9)]);
    let acts = choice.step(10 * S);
    assert_eq!(
        verdicts(&acts),
        [
            ("welcome-back-1".into(), "go", "open".into()),
            ("reminders-1".into(), "go", "open".into())
        ]
    );
    assert!(acts.contains(&Act::AskMind {
        impulses: vec!["welcome-back-1".into(), "reminders-1".into()],
        opening: "arrived".into(),
        deadline_ms: MIND_BEGINS_WITHIN_MS,
    }));
}

#[test]
fn a_reminder_the_mind_does_not_begin_in_time_is_said_plain_and_kept_until_said() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 10, &[reminder(10)]);
    let acts = choice.step(10 * S);
    assert!(matches!(acts.last(), Some(Act::AskMind { .. })));
    // Nothing goes on the choice's own clock, past the deadline too: the
    // mind's answer comes by its deadline, and decides.
    assert!(
        choice
            .step(10 * S + MIND_BEGINS_WITHIN + 500_000)
            .is_empty()
    );
    // Not begun by its deadline: the mind answers with nothing taken, by it.
    let acts = choice.mind_answered(
        10 * S + MIND_BEGINS_WITHIN,
        &["reminders-1".into()],
        Some(&[]),
    );
    // No second go is told: the skill's ask names the impulse as its cause.
    assert!(verdicts(&acts).is_empty());
    assert!(acts.contains(&Act::RunSkill {
        skill: "reminders".into(),
        impulse: "reminders-1".into(),
        plain: true,
    }));
    // Within 3 s of the go (the plain way goes on the answer, at 2 s).
    // Under way: renewed, it is not asked again.
    shown(&mut choice, 13, &[reminder(10)]);
    assert!(choice.step(13 * S).is_empty());
    // Said: done, and a late renewal is not taken anew.
    choice.outcome(14 * S, &outcome("reminders-1", "did"));
    assert!(choice.step(14 * S).is_empty());
    shown(&mut choice, 15, &[reminder(10)]);
    assert!(choice.step(15 * S).is_empty());
    assert!(choice.is_idle());
}

#[test]
fn a_reminder_whose_say_was_cut_goes_again_at_the_next_opening() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 10, &[reminder(10)]);
    choice.step(10 * S);
    choice.mind_answered(
        11 * S,
        &["reminders-1".into()],
        Some(&["reminders-1".into()]),
    );
    choice.outcome(12 * S, &outcome("reminders-1", "cut"));
    // The person talks to the lamp: it waits, told once.
    choice.world(open(Open::ToMe));
    let acts = choice.step(13 * S);
    assert_eq!(
        verdicts(&acts),
        [("reminders-1".into(), "wait", "talking_to_lamp".into())]
    );
    assert!(choice.step(14 * S).is_empty());
    choice.world(open(Open::Paused));
    let acts = choice.step(20 * S);
    // It goes again, with no second `go` told (one go an impulse), by its
    // plain way: one impulse is asked of the mind once at most.
    assert!(verdicts(&acts).is_empty(), "{acts:?}");
    assert!(!asks_mind(&acts), "{acts:?}");
    assert!(has_run(&acts, "reminders", true), "{acts:?}");
}

#[test]
fn a_mind_that_is_not_there_hands_the_reminder_to_its_skill_at_once() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 10, &[reminder(10)]);
    choice.step(10 * S);
    let acts = choice.mind_answered(10 * S + 1_000, &["reminders-1".into()], None);
    assert!(acts.contains(&Act::RunSkill {
        skill: "reminders".into(),
        impulse: "reminders-1".into(),
        plain: true,
    }));
}

#[test]
fn a_hello_is_dropped_when_they_leave() {
    let mut choice = gated();
    choice.world(open(Open::ToMe));
    shown(&mut choice, 10, &[hello(10)]);
    assert_eq!(
        verdicts(&choice.step(10 * S)),
        [("welcome-back-1".into(), "wait", "talking".into())]
    );
    choice.world(open(Open::Away));
    assert_eq!(
        verdicts(&choice.step(11 * S)),
        [("welcome-back-1".into(), "dropped", "left".into())]
    );
    assert!(choice.is_idle());
    shown(&mut choice, 12, &[hello(10)]);
    assert!(choice.step(12 * S).is_empty());
}

#[test]
fn without_words_one_at_a_time_through_the_skill() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    let a = impulse("stretch-1", "stretch-break", Kind::Own, false, 1, 100);
    let b = impulse("sip-1", "sip-of-water", Kind::Own, false, 2, 100);
    shown(&mut choice, 10, &[a, b]);
    let acts = choice.step(10 * S);
    assert_eq!(
        verdicts(&acts),
        [
            ("stretch-1".into(), "go", "open".into()),
            ("sip-1".into(), "wait", "one_at_a_time".into())
        ]
    );
    assert!(acts.contains(&Act::RunSkill {
        skill: "stretch-break".into(),
        impulse: "stretch-1".into(),
        plain: false,
    }));
    choice.outcome(11 * S, &outcome("stretch-1", "did"));
    assert_eq!(
        verdicts(&choice.step(11 * S)),
        [("sip-1".into(), "go", "open".into())]
    );
}

#[test]
fn a_skill_that_refuses_is_asked_again_later() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    let a = impulse("stretch-1", "stretch-break", Kind::Own, false, 1, 100);
    shown(&mut choice, 10, &[a]);
    choice.step(10 * S);
    choice.skill_refused(10 * S, "stretch-1");
    assert_eq!(
        verdicts(&choice.step(11 * S)),
        [("stretch-1".into(), "wait", "again_soon".into())]
    );
    let acts = choice.step(10 * S + AGAIN_AFTER);
    assert!(verdicts(&acts).is_empty(), "no second go told: {acts:?}");
    assert!(has_run(&acts, "stretch-break", false));
}

#[test]
fn each_refusal_doubles_the_wait_up_to_five_minutes() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    let a = impulse("stretch-1", "stretch-break", Kind::Own, false, 1, 100_000);
    shown(&mut choice, 10, std::slice::from_ref(&a));
    let mut now = 10 * S;
    choice.step(now);
    let mut waits = Vec::new();
    for _ in 0..8 {
        choice.skill_refused(now, "stretch-1");
        let mut at = now;
        loop {
            at += S;
            shown(&mut choice, at / S, std::slice::from_ref(&a));
            if has_run(&choice.step(at), "stretch-break", false) {
                break;
            }
        }
        waits.push((at - now) / S);
        now = at;
    }
    assert_eq!(waits, [5, 10, 20, 40, 80, 160, 300, 300]);
}

#[test]
fn a_begun_act_with_no_outcome_is_decided_again() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 10, &[reminder(10)]);
    choice.step(10 * S);
    choice.mind_answered(
        11 * S,
        &["reminders-1".into()],
        Some(&["reminders-1".into()]),
    );
    assert!(choice.step(11 * S + OUTCOME_WITHIN - 1).is_empty());
    assert_eq!(
        verdicts(&choice.step(11 * S + OUTCOME_WITHIN)),
        [("reminders-1".into(), "wait", "no_outcome".into())]
    );
}

#[test]
fn a_decision_is_todays_decision_type_with_the_contracts_fields() {
    let decision = ChoiceDecision::new(
        &reminder(0),
        Verdict::Go,
        "open",
        Some(To::Mind),
        &open(Open::Paused),
    );
    let wire = serde_json::to_value(&decision).unwrap();
    // Today's readers parse it as a decision about something else.
    let today: pai_msgs::Decision = serde_json::from_value(wire.clone()).unwrap();
    today.check().unwrap();
    assert_eq!(today.about, "impulse");
    assert_eq!(today.choice, "go");
    assert_eq!(wire["impulse"], "reminders-1");
    assert_eq!(wire["verdict"], "go");
    assert_eq!(wire["to"], "mind");
    assert_eq!(wire["opening"], "paused");
    assert_eq!(wire["deadline_ms"], MIND_BEGINS_WITHIN_MS);
}

#[test]
fn an_owed_impulse_is_confirmed_said_from_the_kept_world_view() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 10, &[reminder(10)]);
    choice.step(10 * S);
    choice.mind_answered(
        11 * S,
        &["reminders-1".into()],
        Some(&["reminders-1".into()]),
    );
    let world = json!({"open": "settled", "self": {"last": [
        {"ask": "say-1", "cause": "welcome-back-0", "act": "say", "outcome": "cut", "why": null},
        {"ask": "say-2", "cause": "reminders-1", "act": "say", "outcome": "did", "why": null}
    ]}});
    let said = said_in_world(&world);
    assert_eq!(said.len(), 1);
    for done in &said {
        choice.outcome(12 * S, done);
    }
    assert!(choice.step(12 * S).is_empty());
    assert!(choice.is_idle());
}

#[test]
fn a_cut_still_in_the_world_views_list_never_undoes_a_newer_go() {
    let world = json!({"self": {"last": [
        {"ask": "say-1", "cause": "reminders-1", "act": "say", "outcome": "cut", "why": "talk"}
    ]}});
    assert!(said_in_world(&world).is_empty());
}

#[test]
fn the_gate_starts_shut_and_its_hold_never_holds_what_is_owed() {
    let at = |gate: Gate| Opening {
        gate,
        ..open(Open::Settled)
    };
    // Not heard: nothing of the lamp's own goes; what is owed does.
    assert_eq!(
        decide(&hello(0), &at(Gate::default()), false, S),
        (Verdict::Wait, "gate_unheard")
    );
    assert_eq!(
        decide(&reminder(0), &at(Gate::default()), false, S),
        (Verdict::Go, "open")
    );
    // Shut senses hold the lamp's own words; the voice keeps its own mute
    // for a reminder.
    let shut = Gate {
        senses_open: Some(false),
        hold: vec![],
    };
    assert_eq!(
        decide(&hello(0), &at(shut.clone()), false, S),
        (Verdict::Wait, "senses_shut")
    );
    assert_eq!(
        decide(&reminder(0), &at(shut.clone()), false, S).0,
        Verdict::Go
    );
    let lean = impulse("lean-1", "company-lean", Kind::Own, false, 0, 100);
    assert_eq!(decide(&lean, &at(shut), false, S).0, Verdict::Go);
    // Asleep: the lamp's own and the hello wait, the reminder goes.
    let asleep = Gate {
        senses_open: Some(true),
        hold: vec!["own".into()],
    };
    assert_eq!(
        decide(&hello(0), &at(asleep.clone()), false, S),
        (Verdict::Wait, "gate_holds")
    );
    assert_eq!(
        decide(&lean, &at(asleep.clone()), false, S),
        (Verdict::Wait, "gate_holds")
    );
    assert_eq!(
        decide(&reminder(0), &at(asleep), false, S),
        (Verdict::Go, "open")
    );
}

#[test]
fn a_hold_holds_only_its_own_output_and_an_unknown_scope_is_passed_over() {
    let at = |hold: &[&str]| Opening {
        open: Some(Open::Settled),
        gate: Gate {
            senses_open: Some(true),
            hold: hold.iter().map(|scope| (*scope).to_owned()).collect(),
        },
        ..Opening::default()
    };
    let lean = impulse("lean-1", "company-lean", Kind::Own, false, 0, 100);
    let line = impulse("company-1", "company-line", Kind::Own, true, 0, 100);
    let go = |impulse: &Impulse, hold: &[&str]| decide(impulse, &at(hold), false, S).0;
    // A light hold holds no move, a move hold no words, a speak hold no move
    // (contract 0.9: each scope holds its own output only).
    assert_eq!(go(&lean, &["light"]), Verdict::Go);
    assert_eq!(go(&lean, &["move"]), Verdict::Wait);
    assert_eq!(go(&line, &["move"]), Verdict::Go);
    assert_eq!(go(&line, &["speak"]), Verdict::Wait);
    assert_eq!(go(&lean, &["speak"]), Verdict::Go);
    // A scope this version doesn't know is passed over, and the known ones
    // beside it still hold.
    assert_eq!(go(&lean, &["dim"]), Verdict::Go);
    assert_eq!(go(&lean, &["dim", "own"]), Verdict::Wait);
    // The world view's holds are asked the same way.
    let mut held = at(&[]);
    held.holds = vec![("light".into(), "night".into())];
    assert_eq!(decide(&lean, &held, false, S).0, Verdict::Go);
    // Nothing holds what is owed.
    assert_eq!(go(&reminder(0), &["all", "own", "speak"]), Verdict::Go);
}

#[test]
fn a_new_world_view_keeps_what_the_gate_said() {
    let mut choice = gated();
    choice.gate(Gate::open());
    choice.world(Opening::from_world(&json!({"open": "settled"})));
    assert_eq!(choice.opening().gate, Gate::open());
}

fn nod(cause: &str) -> RobotOutcome {
    RobotOutcome {
        ask: "move-1".into(),
        cause: Some(cause.into()),
        who: "body".into(),
        what: "move.nod".into(),
        outcome: "did".into(),
        why: None,
    }
}

#[test]
fn a_nod_never_discharges_a_reminder_only_words_said_do() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 0, &[reminder(0)]);
    choice.step(1);
    choice.mind_answered(1, &["reminders-1".into()], Some(&["reminders-1".into()]));
    choice.outcome(2, &nod("reminders-1"));
    assert!(!choice.is_idle());
    // Nor a nod in the world view's last acts.
    let world = json!({"self": {"last": [{"ask": "move-1", "cause": "reminders-1", "act": "move.nod", "outcome": "did"}]}});
    for done in said_in_world(&world) {
        choice.outcome(3, &done);
    }
    assert!(!choice.is_idle());
    // A voice line in the world view does.
    let world = json!({"self": {"last": [{"ask": "voice-line-9", "cause": "reminders-1", "act": "exact", "outcome": "did"}]}});
    for done in said_in_world(&world) {
        choice.outcome(4, &done);
    }
    choice.step(4);
    assert!(choice.is_idle());
    // A nod still ends a no-words impulse.
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(
        &mut choice,
        0,
        &[impulse("lean-1", "company-lean", Kind::Own, false, 0, 100)],
    );
    choice.step(1);
    choice.outcome(2, &nod("lean-1"));
    choice.step(2);
    assert!(choice.is_idle());
}

#[test]
fn a_reminder_held_after_its_go_is_not_said_plain_and_stays_owed() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 10, &[reminder(10)]);
    choice.step(10 * S);
    // Muted after the go: on the mind's answer at its deadline, no plain
    // words.
    choice.world(open(Open::ToMe));
    let at = 10 * S + MIND_BEGINS_WITHIN;
    assert!(
        choice
            .mind_answered(at, &["reminders-1".into()], Some(&[]))
            .is_empty()
    );
    let acts = choice.step(at);
    assert_eq!(
        verdicts(&acts),
        [("reminders-1".into(), "wait", "talking_to_lamp".into())]
    );
    assert!(!acts.iter().any(|act| matches!(act, Act::RunSkill { .. })));
    // Nor on the mind's no.
    let mut other = gated();
    other.world(open(Open::Settled));
    shown(&mut other, 10, &[reminder(10)]);
    other.step(10 * S);
    other.world(open(Open::ToMe));
    assert!(
        other
            .mind_answered(11 * S, &["reminders-1".into()], Some(&[]))
            .is_empty()
    );
    // Free again: it goes again, its go told once, by its plain way (the
    // mind is asked once at most).
    choice.world(open(Open::Settled));
    let acts = choice.step(20 * S);
    assert!(verdicts(&acts).is_empty(), "{acts:?}");
    assert!(!asks_mind(&acts), "{acts:?}");
    assert!(has_run(&acts, "reminders", true), "{acts:?}");
}

#[test]
fn with_no_mind_the_hello_goes_to_its_skill_to_say_it_its_own_way() {
    let mut choice = gated();
    choice.world(open(Open::Arrived));
    shown(&mut choice, 10, &[hello(10)]);
    choice.step(10 * S);
    let acts = choice.mind_answered(10 * S + 1_000, &["welcome-back-1".into()], None);
    assert!(verdicts(&acts).is_empty());
    assert!(has_run(&acts, "welcome-back", true));
}

#[test]
fn the_voices_outcome_of_the_minds_words_is_matched_through_its_decision() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 10, &[reminder(10)]);
    choice.step(10 * S);
    choice.mind_answered(
        11 * S,
        &["reminders-1".into()],
        Some(&["reminders-1".into()]),
    );
    choice.mind_decided(&json!({"id": "d-7", "cause": "moment", "cause_id": "reminders-1", "acts": [], "said": true}));
    choice.outcome(
        12 * S,
        &RobotOutcome {
            ask: "voice-line-3".into(),
            cause: Some("d-7".into()),
            who: "voice".into(),
            what: "reply".into(),
            outcome: "did".into(),
            why: None,
        },
    );
    choice.step(12 * S);
    assert!(choice.is_idle());
}

#[test]
fn plain_is_read_as_the_bool_or_the_first_drafts_string() {
    let read = |plain: Value| {
        let impulse: Impulse = serde_json::from_value(json!({
            "id": "r", "skill": "reminders", "kind": "owed", "words": true, "plain": plain,
            "since_us": 0, "until_us": 1
        }))
        .unwrap();
        impulse.plain
    };
    assert!(read(json!(true)));
    assert!(!read(json!(false)));
    assert!(read(json!("You asked me to remind you: {reminder}")));
    assert!(!read(Value::Null));
}

#[test]
fn with_no_mind_two_fallbacks_go_one_at_a_time() {
    let mut choice = gated();
    choice.world(open(Open::Arrived));
    shown(&mut choice, 10, &[hello(10), reminder(10)]);
    choice.step(10 * S);
    let acts = choice.mind_answered(
        10 * S + 1_000,
        &["welcome-back-1".into(), "reminders-1".into()],
        None,
    );
    let runs: Vec<_> = acts
        .iter()
        .filter(|act| matches!(act, Act::RunSkill { .. }))
        .collect();
    assert_eq!(runs.len(), 1, "{acts:?}");
    // The reminder waits for the hello's run to end, then goes to its skill.
    assert!(
        choice
            .step(11 * S)
            .iter()
            .all(|act| !matches!(act, Act::RunSkill { .. }))
    );
    choice.outcome(12 * S, &outcome("welcome-back-1", "did"));
    let acts = choice.step(12 * S);
    assert!(acts.contains(&Act::RunSkill {
        skill: "reminders".into(),
        impulse: "reminders-1".into(),
        plain: true,
    }));
}

#[test]
fn the_hello_goes_once_an_hour_to_a_person_and_obeys_the_kept_rules() {
    let mut choice = gated();
    choice.world(open(Open::Arrived));
    let mut first = hello(10);
    first.person = Some(2);
    shown(&mut choice, 10, &[first.clone()]);
    choice.step(10 * S);
    choice.mind_answered(
        10 * S,
        &["welcome-back-1".into()],
        Some(&["welcome-back-1".into()]),
    );
    choice.outcome(11 * S, &outcome("welcome-back-1", "did"));
    choice.step(11 * S);
    let mut again = first.clone();
    again.id = "welcome-back-2".into();
    again.since_us = 20 * S;
    again.until_us = 80 * S;
    shown(&mut choice, 20, &[again]);
    assert_eq!(
        verdicts(&choice.step(20 * S)),
        [("welcome-back-2".into(), "dropped", "hello_this_hour".into())]
    );
    // A kept rule holds the hello, never a reminder.
    let mut ruled = gated();
    ruled.world(open(Open::Arrived));
    ruled.rules(true, true);
    shown(&mut ruled, 10, &[hello(10), reminder(10)]);
    let told = verdicts(&ruled.step(10 * S));
    assert!(
        told.contains(&("welcome-back-1".into(), "wait", "kept_rule".into())),
        "{told:?}"
    );
    assert!(
        told.contains(&("reminders-1".into(), "go", "open".into())),
        "{told:?}"
    );
}

#[test]
fn a_reminder_said_while_it_waits_is_ended_and_never_said_again() {
    let mut choice = gated();
    choice.world(open(Open::ToMe));
    shown(&mut choice, 10, &[reminder(10)]);
    choice.step(10 * S);
    // The voice said it on its own (its skill wait ran out): ended.
    choice.outcome(11 * S, &outcome("reminders-1", "did"));
    choice.world(open(Open::Settled));
    assert!(choice.step(12 * S).is_empty());
    assert!(choice.is_idle());
}

#[test]
fn a_moment_the_mind_words_two_impulses_in_ends_both() {
    let mut choice = gated();
    choice.world(open(Open::Arrived));
    let line = impulse("company-1", "company-line", Kind::Own, true, 10, 100);
    shown(&mut choice, 10, &[hello(10), line]);
    choice.step(10 * S);
    let both = ["welcome-back-1".to_owned(), "company-1".to_owned()];
    choice.mind_answered(11 * S, &both, Some(&both));
    choice.mind_decided(&json!({"id": "d-9", "cause": "moment", "cause_id": "welcome-back-1"}));
    choice.outcome(
        12 * S,
        &RobotOutcome {
            ask: "voice-line-1".into(),
            cause: Some("d-9".into()),
            who: "voice".into(),
            what: "exact".into(),
            outcome: "did".into(),
            why: None,
        },
    );
    choice.step(12 * S);
    assert!(choice.is_idle());
}

#[test]
fn a_reminder_the_mind_left_waits_for_the_hello_it_took() {
    let mut choice = gated();
    choice.world(open(Open::Arrived));
    shown(&mut choice, 10, &[hello(10), reminder(10)]);
    choice.step(10 * S);
    let acts = choice.mind_answered(
        11 * S,
        &["welcome-back-1".into(), "reminders-1".into()],
        Some(&["welcome-back-1".into()]),
    );
    assert!(
        acts.iter().all(|act| !matches!(act, Act::RunSkill { .. })),
        "{acts:?}"
    );
    choice.outcome(12 * S, &outcome("welcome-back-1", "did"));
    let acts = choice.step(12 * S);
    assert!(acts.contains(&Act::RunSkill {
        skill: "reminders".into(),
        impulse: "reminders-1".into(),
        plain: true,
    }));
}

#[test]
fn a_hellos_late_words_end_it_while_it_waits() {
    let mut choice = gated();
    choice.world(open(Open::Arrived));
    shown(&mut choice, 10, &[hello(10)]);
    choice.step(10 * S);
    // The mind's answer came as nothing taken (its accept was late).
    choice.mind_answered(11 * S, &["welcome-back-1".into()], Some(&[]));
    choice.mind_decided(&json!({"id": "d-3", "cause": "moment", "cause_id": "welcome-back-1"}));
    choice.outcome(
        12 * S,
        &RobotOutcome {
            ask: "voice-line-2".into(),
            cause: Some("d-3".into()),
            who: "voice".into(),
            what: "exact".into(),
            outcome: "did".into(),
            why: None,
        },
    );
    assert!(choice.step(20 * S).is_empty());
    assert!(choice.is_idle());
}

#[test]
fn with_no_world_view_a_reminder_goes_to_its_skill_not_the_mind() {
    let mut choice = gated();
    shown(&mut choice, 10, &[reminder(10)]);
    let acts = choice.step(10 * S);
    assert!(
        !acts.iter().any(|act| matches!(act, Act::AskMind { .. })),
        "{acts:?}"
    );
    assert!(acts.contains(&Act::RunSkill {
        skill: "reminders".into(),
        impulse: "reminders-1".into(),
        plain: true,
    }));
}

#[test]
fn a_gap_in_renewals_never_makes_a_second_go_for_an_act_under_way() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 10, &[reminder(10)]);
    choice.step(10 * S);
    choice.mind_answered(10 * S, &["reminders-1".into()], None);
    // The skills' set goes stale (shown as none), then comes back.
    shown(&mut choice, 14, &[]);
    assert!(choice.step(14 * S).is_empty());
    shown(&mut choice, 15, &[reminder(10)]);
    assert!(choice.step(15 * S).is_empty(), "no second go");
    choice.outcome(16 * S, &outcome("reminders-1", "did"));
    choice.step(16 * S);
    assert!(choice.is_idle());
}

#[test]
fn the_mind_and_the_skills_calls_never_share_an_id() {
    let threads: Vec<_> = (0..2)
        .map(|_| std::thread::spawn(|| (0..50).map(|_| run::call_id()).collect::<Vec<_>>()))
        .collect();
    let mut ids: Vec<String> = threads
        .into_iter()
        .flat_map(|t| t.join().unwrap())
        .collect();
    let all = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all);
    assert!(ids.iter().all(|id| id.len() <= 64));
}

#[test]
fn a_hello_the_mind_is_late_for_or_leaves_goes_plain_once() {
    // Late: not begun by the deadline, the mind answers so by it.
    let mut choice = gated();
    choice.world(open(Open::Arrived));
    shown(&mut choice, 10, &[hello(10)]);
    choice.step(10 * S);
    let at = 10 * S + MIND_BEGINS_WITHIN;
    let acts = choice.mind_answered(at, &["welcome-back-1".into()], Some(&[]));
    assert!(has_run(&acts, "welcome-back", true), "{acts:?}");
    // The mind is slow, not away: the next moment asks it again.
    choice.outcome(13 * S, &outcome("welcome-back-1", "did"));
    choice.step(13 * S);
    shown(&mut choice, 14, &[reminder(14)]);
    assert!(asks_mind(&choice.step(14 * S)));

    // Left: the mind answers without taking it.
    let mut choice = gated();
    choice.world(open(Open::Arrived));
    shown(&mut choice, 10, &[hello(10)]);
    choice.step(10 * S);
    let acts = choice.mind_answered(11 * S, &["welcome-back-1".into()], Some(&[]));
    assert!(has_run(&acts, "welcome-back", true), "{acts:?}");
    // Once: its plain way not said (the voice muted), it is let go.
    choice.outcome(12 * S, &outcome("welcome-back-1", "dropped"));
    assert_eq!(
        verdicts(&choice.step(13 * S)),
        Vec::<(String, &str, String)>::new()
    );
    assert!(choice.is_idle());

    // One with no plain way the mind leaves ends: the mind is asked once at
    // most, and nothing else can say it.
    let mut choice = gated();
    choice.world(open(Open::Settled));
    let line = impulse("company-1", "company-line", Kind::Own, true, 10, 100);
    shown(&mut choice, 10, &[line]);
    choice.step(10 * S);
    let acts = choice.mind_answered(11 * S, &["company-1".into()], Some(&[]));
    assert_eq!(
        verdicts(&acts),
        [("company-1".into(), "dropped", "mind_once".into())]
    );
}

#[test]
fn a_track_its_skill_let_go_is_pruned_once_its_act_ends() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    let a = impulse("stretch-1", "stretch-break", Kind::Own, false, 1, 100_000);
    shown(&mut choice, 10, &[a]);
    choice.step(10 * S);
    // The skill lets it go while its run is under way: kept until its end.
    shown(&mut choice, 11, &[]);
    assert!(!choice.is_idle());
    choice.outcome(12 * S, &outcome("stretch-1", "dropped"));
    choice.step(12 * S);
    assert!(choice.is_idle(), "pruned, never tried again");
}

/// How many times the impulse was started: by the mind (an answer that took
/// it) and by its skill (a run asked).
fn starts(mind: &[&[String]], acts: &[Act], skill: &str) -> usize {
    mind.iter().filter(|taken| !taken.is_empty()).count()
        + acts
            .iter()
            .filter(|act| matches!(act, Act::RunSkill { skill: s, .. } if s == skill))
            .count()
}

#[test]
fn a_reply_in_flight_at_the_window_never_makes_two_speakers() {
    let go = |choice: &mut Choice| {
        choice.world(open(Open::Settled));
        shown(choice, 10, &[reminder(10)]);
        choice.step(10 * S);
    };
    let ids = ["reminders-1".to_owned()];
    // Core Loop's timeline (#11915): the mind began late on its own side
    // (0.50 s), the voice took its words at 2.30 s on the choice's clock,
    // and its taken answer came after that. The choice keeps no clock of its
    // own for the mind: nothing goes at 2.25 s, and the answer is taken.
    let mut choice = gated();
    go(&mut choice);
    let mut acts = choice.step(10 * S + 2_250_000);
    acts.extend(choice.step(10 * S + 2_300_000));
    acts.extend(choice.mind_answered(10 * S + 2_350_000, &ids, Some(&ids)));
    acts.extend(choice.step(10 * S + 2_400_000));
    acts.extend(choice.step(10 * S + 5 * S));
    assert_eq!(starts(&[&ids], &acts, "reminders"), 1, "{acts:?}");
    // Its words said end it.
    choice.outcome(14 * S, &outcome("reminders-1", "did"));
    choice.step(14 * S);
    assert!(choice.is_idle());

    // Empty, arriving late: its plain way, once.
    let mut choice = gated();
    go(&mut choice);
    let mut acts = choice.mind_answered(10 * S + 2_350_000, &ids, Some(&[]));
    acts.extend(choice.step(10 * S + 2_400_000));
    acts.extend(choice.step(10 * S + 5 * S));
    assert_eq!(starts(&[&[]], &acts, "reminders"), 1, "{acts:?}");

    // Lost (no answer, nor when asked again): the mind may have begun it,
    // so no plain way goes; its outcome through the mind's decision ends it.
    let mut choice = gated();
    go(&mut choice);
    choice.mind_unknown(10 * S + 4 * S, &ids);
    let mut acts = choice.step(10 * S + 4 * S);
    acts.extend(choice.step(10 * S + 10 * S));
    assert_eq!(starts(&[], &acts, "reminders"), 0, "{acts:?}");
    choice.mind_decided(&json!({"id": "d-1", "cause": "moment", "cause_id": "reminders-1"}));
    choice.outcome(21 * S, &outcome("d-1", "did"));
    choice.step(21 * S);
    assert!(choice.is_idle());

    // Lost, and no outcome in the outcome window: decided again, and it
    // goes again after its wait.
    let mut choice = gated();
    go(&mut choice);
    choice.mind_unknown(14 * S, &ids);
    let mut acts = choice.step(14 * S + OUTCOME_WITHIN);
    assert_eq!(starts(&[], &acts, "reminders"), 0, "{acts:?}");
    assert_eq!(
        verdicts(&acts),
        [("reminders-1".into(), "wait", "no_outcome".into())]
    );
    acts = choice.step(14 * S + OUTCOME_WITHIN + AGAIN_AFTER);
    assert!(
        has_run(&acts, "reminders", true) || asks_mind(&acts),
        "{acts:?}"
    );
}

#[test]
fn an_ask_with_no_answer_at_all_is_decided_again_in_the_outcome_window() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 10, &[reminder(10)]);
    choice.step(10 * S);
    // The call never ended: no plain way meanwhile.
    assert!(choice.step(10 * S + OUTCOME_WITHIN - 1).is_empty());
    let acts = choice.step(10 * S + OUTCOME_WITHIN);
    assert_eq!(
        verdicts(&acts),
        [("reminders-1".into(), "wait", "no_outcome".into())]
    );
    assert!(!acts.iter().any(|act| matches!(act, Act::RunSkill { .. })));
}

/// One impulse is asked of the mind once at most (the 14:20 double hello on
/// build 12, #11876): a line the mind leaves, with no plain way, ends at its
/// next opening, `mind_once`, and is never asked of the mind again.
#[test]
fn a_line_the_mind_leaves_with_no_plain_way_is_never_asked_again() {
    let mut choice = gated();
    choice.world(open(Open::Settled));
    let line = impulse("company-1", "company-line", Kind::Own, true, 1, 100_000);
    shown(&mut choice, 10, std::slice::from_ref(&line));
    assert!(asks_mind(&choice.step(10 * S)));
    let mut told = verdicts(&choice.mind_answered(10 * S, &["company-1".into()], Some(&[])));
    for second in 11..60 {
        shown(&mut choice, second, std::slice::from_ref(&line));
        let acts = choice.step(second * S);
        assert!(!asks_mind(&acts), "asked again at {second} s: {acts:?}");
        assert!(!acts.iter().any(|act| matches!(act, Act::RunSkill { .. })));
        told.extend(verdicts(&acts));
    }
    assert_eq!(told, [("company-1".into(), "dropped", "mind_once".into())]);
}

/// The 14:20 double hello on build 12 (#11876): the mind took the hello, the
/// voice cut its words in a busy room, and the choice asked the mind again at
/// the next opening, so "welcome back" was said twice. Taken and not said,
/// its moment has passed: never the mind again, and never its plain way.
#[test]
fn a_hello_the_mind_took_and_was_cut_is_never_said_again() {
    let mut choice = gated();
    choice.world(open(Open::Arrived));
    shown(&mut choice, 10, &[hello(10)]);
    assert!(asks_mind(&choice.step(10 * S)));
    choice.mind_answered(
        10 * S + 500_000,
        &["welcome-back-1".into()],
        Some(&["welcome-back-1".into()]),
    );
    choice.outcome(11 * S, &outcome("welcome-back-1", "cut"));
    for second in 12..60 {
        choice.world(open(if second < 20 {
            Open::Busy
        } else {
            Open::Settled
        }));
        shown(&mut choice, second, &[hello(10)]);
        let acts = choice.step(second * S);
        assert!(!asks_mind(&acts), "asked again at {second} s: {acts:?}");
        assert!(
            !acts.iter().any(|act| matches!(act, Act::RunSkill { .. })),
            "{acts:?}"
        );
    }
    // A lost answer is taken as begun: the same holds.
    let mut lost = gated();
    lost.world(open(Open::Arrived));
    shown(&mut lost, 10, &[hello(10)]);
    lost.step(10 * S);
    lost.mind_unknown(12 * S, &["welcome-back-1".into()]);
    lost.outcome(13 * S, &outcome("welcome-back-1", "cut"));
    for second in 14..60 {
        shown(&mut lost, second, &[hello(10)]);
        let acts = lost.step(second * S);
        assert!(!asks_mind(&acts) && !acts.iter().any(|act| matches!(act, Act::RunSkill { .. })));
    }
}

#[test]
fn every_decision_reads_as_the_contracts_impulse_decision() {
    let at = open(Open::Settled);
    let none = Opening {
        gate: Gate::open(),
        ..Opening::default()
    };
    for (verdict, to, opening) in [
        (Verdict::Go, Some(To::Mind), &at),
        (Verdict::Go, Some(To::Skill), &none),
        (Verdict::Wait, None, &at),
        (Verdict::Dropped, None, &none),
    ] {
        let decision = ChoiceDecision::new(&reminder(0), verdict, "open", to, opening);
        let read: pai_msgs::ImpulseDecision =
            serde_json::from_value(serde_json::to_value(&decision).unwrap()).unwrap();
        read.check().unwrap();
    }
}

fn outcome_of(ask: &str, cause: &str, outcome: &str) -> RobotOutcome {
    RobotOutcome {
        ask: ask.into(),
        cause: Some(cause.into()),
        who: "skills".into(),
        what: "run".into(),
        outcome: outcome.into(),
        why: None,
    }
}

fn noted(after: &str, what: pai_msgs::NoteWhat) -> pai_msgs::LearnNote {
    pai_msgs::LearnNote {
        after: after.into(),
        what,
        within_ms: 800,
    }
}

/// The contract's `learn/notes` line (the PM's 01:17, with Reviewer 1's
/// HOLD on #12017): a note only makes the lamp's own starts more careful.
/// `pai-learn` says `cut_in` only for an act that was `cut`: that impulse is
/// dropped (`not_wanted`), never tried again, and the skill's own impulses
/// wait [`NOT_WANTED_WAIT`], doubling with each such note in a row, until one
/// of its acts is welcome (`went_on`). `left` does the same. `repeated`, a note
/// on an act nobody let through here and anything owed change nothing.
#[test]
fn a_note_that_the_person_did_not_want_it_makes_the_skills_own_starts_wait() {
    use pai_msgs::NoteWhat;
    let own = |id: &str, since_s: u64| {
        impulse(
            id,
            "stretch-break",
            Kind::Own,
            false,
            since_s,
            since_s + 7_200,
        )
    };
    let mut choice = gated();
    choice.world(open(Open::Settled));
    // The lamp starts its own stretch; the person talks over it: `cut`.
    shown(&mut choice, 10, &[own("stretch-1", 1)]);
    assert!(has_run(&choice.step(10 * S), "stretch-break", false));
    choice.outcome(12 * S, &outcome_of("run-1", "stretch-1", "cut"));
    // Before the note, the cut alone would try `stretch-1` again 5 s on.
    let told = choice.note(13 * S, &noted("run-1", NoteWhat::CutIn));
    assert_eq!(
        verdicts(&told),
        [("stretch-1".into(), "dropped", "not_wanted".into())]
    );
    // The skill still raising it starts nothing: it is over.
    shown(&mut choice, 20, &[own("stretch-1", 1)]);
    assert!(verdicts(&choice.step(20 * S)).is_empty());
    // The skill's next own impulse waits ten minutes from the note.
    shown(&mut choice, 30, &[own("stretch-2", 30)]);
    assert_eq!(
        verdicts(&choice.step(30 * S)),
        [("stretch-2".into(), "wait", "not_wanted_lately".into())]
    );
    let after = 13 + NOT_WANTED_WAIT / S;
    shown(&mut choice, after, &[own("stretch-2", 30)]);
    let acts = choice.step(after * S);
    assert_eq!(verdicts(&acts), [("stretch-2".into(), "go", "open".into())]);
    // Cut again: the wait doubles, twenty minutes.
    choice.outcome((after + 2) * S, &outcome_of("run-2", "stretch-2", "cut"));
    choice.note((after + 3) * S, &noted("run-2", NoteWhat::CutIn));
    let soon = after + 3 + NOT_WANTED_WAIT / S + 60;
    shown(&mut choice, soon, &[own("stretch-3", soon)]);
    assert_eq!(
        verdicts(&choice.step(soon * S)),
        [("stretch-3".into(), "wait", "not_wanted_lately".into())]
    );
    let later = after + 3 + 2 * NOT_WANTED_WAIT / S;
    shown(&mut choice, later, &[own("stretch-3", soon)]);
    assert_eq!(
        verdicts(&choice.step(later * S)),
        [("stretch-3".into(), "go", "open".into())]
    );
    // Welcome this time: `went_on` clears it, and the next goes at once.
    choice.outcome((later + 2) * S, &outcome_of("run-3", "stretch-3", "did"));
    assert!(
        choice
            .note((later + 12) * S, &noted("run-3", NoteWhat::WentOn))
            .is_empty()
    );
    let next = later + 20;
    shown(&mut choice, next, &[own("stretch-4", next)]);
    assert_eq!(
        verdicts(&choice.step(next * S)),
        [("stretch-4".into(), "go", "open".into())]
    );

    // `left` after an act that was done: the skill waits too.
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 10, &[own("stretch-1", 1)]);
    choice.step(10 * S);
    choice.outcome(12 * S, &outcome_of("run-1", "stretch-1", "did"));
    choice.note(15 * S, &noted("run-1", NoteWhat::Left));
    shown(&mut choice, 30, &[own("stretch-2", 30)]);
    assert_eq!(
        verdicts(&choice.step(30 * S)),
        [("stretch-2".into(), "wait", "not_wanted_lately".into())]
    );

    // `repeated`, and a note on an ask the choice never let through, change
    // nothing.
    let mut choice = gated();
    choice.world(open(Open::Settled));
    shown(&mut choice, 10, &[own("stretch-1", 1)]);
    choice.step(10 * S);
    choice.outcome(12 * S, &outcome_of("run-1", "stretch-1", "failed"));
    assert!(
        choice
            .note(13 * S, &noted("run-1", NoteWhat::Repeated))
            .is_empty()
    );
    assert!(
        choice
            .note(13 * S, &noted("someone-elses-ask", NoteWhat::CutIn))
            .is_empty()
    );
    shown(&mut choice, 30, &[own("stretch-2", 30)]);
    assert_eq!(
        verdicts(&choice.step(30 * S)),
        [("stretch-2".into(), "go", "open".into())]
    );

    // Nothing owed is touched: a reminder cut in on goes on as before, and
    // the next reminder goes.
    let mut choice = gated();
    choice.world(open(Open::Settled));
    let owed = |id: &str, since_s: u64| {
        impulse(id, "reminders", Kind::Owed, false, since_s, since_s + 7_200)
    };
    shown(&mut choice, 10, &[owed("reminders-1", 1)]);
    assert!(has_run(&choice.step(10 * S), "reminders", true));
    choice.outcome(12 * S, &outcome_of("run-r1", "reminders-1", "cut"));
    assert!(
        choice
            .note(13 * S, &noted("run-r1", NoteWhat::CutIn))
            .is_empty()
    );
    shown(
        &mut choice,
        20,
        &[owed("reminders-1", 1), owed("reminders-2", 20)],
    );
    let acts = choice.step(20 * S);
    assert!(
        verdicts(&acts)
            .iter()
            .all(|(_, verdict, why)| *verdict != "dropped" && why != "not_wanted_lately"),
        "{:?}",
        verdicts(&acts)
    );
}
