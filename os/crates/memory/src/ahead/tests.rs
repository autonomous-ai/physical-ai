use super::*;
use pai_msgs::ClockStamp;

fn activity(session: &str, turn: u64, speaking: bool) -> PersonActivity {
    PersonActivity {
        stamp: ClockStamp {
            clock_id: "ahead-test".into(),
            at_us: 1,
            sequence: 1,
        },
        session_id: session.into(),
        turn,
        request: turn,
        speaking,
    }
}

fn reply(entries: usize) -> Value {
    let entries: Vec<Value> = (0..entries)
        .map(|n| json!({"kind":"kept","id":n,"text":"likes green tea"}))
        .collect();
    json!({"ok": true, "entries": entries})
}

#[test]
fn a_line_opens_once_on_speech_in_a_new_turn_or_a_new_hearing_line() {
    let mut lines = Lines::default();
    assert_eq!(lines.activity(&activity("s", 1, false)), None);
    assert_eq!(
        lines.activity(&activity("s", 1, true)).as_deref(),
        Some("voice-s-1")
    );
    // The same turn again, speaking or paused: the same line.
    assert_eq!(lines.activity(&activity("s", 1, true)), None);
    assert_eq!(lines.activity(&activity("s", 1, false)), None);
    assert_eq!(
        lines.activity(&activity("s", 2, true)).as_deref(),
        Some("voice-s-2")
    );
    // hearing/turn, once the voice says it.
    assert_eq!(
        lines.hearing_turn(&json!({"line":"l9","state":"pausing","since_us":1})),
        None
    );
    assert_eq!(
        lines
            .hearing_turn(&json!({"line":"l9","state":"speaking","since_us":1}))
            .as_deref(),
        Some("l9")
    );
    assert_eq!(
        lines.hearing_turn(&json!({"line":"l9","state":"speaking","since_us":2})),
        None
    );
}

const PERSON: &str = "p-0123456789abcdef";

#[test]
fn only_a_person_the_eyes_know_is_named_and_only_for_a_while() {
    let mut kept = Kept::default();
    kept.named("everyone", 0);
    assert_eq!(kept.open("a", true, 10), None);
    assert_eq!(kept.said(10).state, State::None);
    assert!(!kept.said(10).known);
    kept.named(PERSON, 100);
    assert_eq!(kept.open("b", true, 200).as_deref(), Some(PERSON));
    assert!(kept.said(200).known);
    // Still named for the next line, until its time runs out.
    assert_eq!(kept.open("c", true, 300).as_deref(), Some(PERSON));
    assert_eq!(kept.open("d", true, 100 + NAMED_FOR_US), None);
    // Not one known person alone in view: nobody is recalled for, though one
    // was named.
    assert_eq!(kept.open("f", false, 400), None);
    assert!(!kept.said(400).known);
    // A forget drops who was named too.
    kept.named(PERSON, 0);
    assert!(kept.open("g", true, 1).is_some());
    kept.forget();
    assert_eq!(kept.open("e", true, 1), None);
}

#[test]
fn a_kept_recall_is_answered_for_its_line_until_the_next_line_or_its_time() {
    let mut kept = Kept::default();
    kept.named(PERSON, 0);
    assert_eq!(
        kept.answer(&json!(true), Some(PERSON)),
        Err("none".to_owned())
    );
    assert_eq!(kept.said(5).state, State::None);
    kept.open("a", true, 1_000);
    assert_eq!(
        kept.answer(&json!(true), Some(PERSON)),
        Err("not_ready".to_owned())
    );
    assert_eq!(kept.said(5).state, State::Recalling);
    kept.recalled("a", Some(reply(2)), 31_000);
    let said = kept.said(40_000);
    assert_eq!(
        (said.line.as_deref(), said.state, said.entries, said.took_ms),
        (Some("a"), State::Ready, 2, Some(30))
    );
    // No words and no id on the topic.
    let text = serde_json::to_string(&said).unwrap();
    assert!(!text.contains("tea") && !text.contains(PERSON), "{text}");
    let answer = kept.answer(&json!(true), Some(PERSON)).unwrap();
    assert_eq!(answer["entries"].as_array().unwrap().len(), 2);
    assert_eq!(answer["ahead"], "a");
    assert!(kept.answer(&json!("a"), Some(PERSON)).is_ok());
    // Only for the person it was recalled for: another's turn, or a turn
    // for nobody named, gets nothing.
    assert_eq!(
        kept.answer(&json!(true), Some("p-fedcba9876543210")),
        Err("none".to_owned())
    );
    assert_eq!(kept.answer(&json!(true), None), Err("none".to_owned()));
    assert_eq!(
        kept.answer(&json!("b"), Some(PERSON)),
        Err("none".to_owned())
    );
    assert_eq!(
        kept.answer(&json!(3), Some(PERSON)),
        Err("bad_ahead".to_owned())
    );
    // A summary counts as one.
    kept.open("s", true, 2_000);
    kept.recalled(
        "s",
        Some(json!({"ok":true,"summary":{"text":"x"},"entries":[]})),
        3_000,
    );
    assert_eq!(
        (kept.said(0).state, kept.said(0).entries),
        (State::Ready, 1)
    );
    // A recall of a line no longer the newest is dropped.
    kept.open("b", true, 50_000);
    kept.recalled("a", Some(reply(1)), 60_000);
    assert_eq!(
        kept.answer(&json!(true), Some(PERSON)),
        Err("not_ready".to_owned())
    );
    // Nothing found, or the recall failed: nothing to answer.
    kept.recalled("b", Some(reply(0)), 60_000);
    assert_eq!(kept.said(60_000).state, State::None);
    kept.open("c", true, 70_000);
    kept.recalled("c", None, 80_000);
    assert_eq!(
        kept.answer(&json!(true), Some(PERSON)),
        Err("none".to_owned())
    );
    // Its time passes: nothing is kept, and who was named stays.
    kept.open("d", true, 100_000);
    kept.recalled("d", Some(reply(1)), 110_000);
    assert!(!kept.expire(100_000 + KEPT_FOR_US - 1));
    assert!(kept.expire(100_000 + KEPT_FOR_US));
    assert_eq!(kept.said(0).line, None);
    assert!(kept.open("e", true, 100_000 + KEPT_FOR_US).is_some());
    kept.recalled("e", Some(reply(1)), 1);
    kept.forget();
    assert_eq!(
        kept.answer(&json!(true), Some(PERSON)),
        Err("none".to_owned())
    );
}
