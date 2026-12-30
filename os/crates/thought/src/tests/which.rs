//! Which event began a thought stands in the day's record beside `new`. Without it 7 to 9 thoughts an hour of a replay were begun by one that nobody could name (the PM on
//! #13196, 30 December): that one was lost on the way, or that `pai-world` had begun anew, says itself nowhere else.
use super::*;
use crate::stream::Heard;

#[tokio::test]
async fn the_record_names_the_events_that_begin_a_thought() {
    let (hand, kept) = pai_ipc::day_record::DayRecord::for_test();
    let model = Scripted::new((0..9).map(|_| Turn::says(&[RECORD])).collect());
    let stream = Stream::new(model, "opening".into()).only_for_what_it_waits_for();
    let mut stream = stream.marked("r1").recorded(hand, "qwen");
    let begun = |by: &[&str]| Fresh {
        begins: !by.is_empty(),
        begun_by: by.iter().map(|by| (*by).to_owned()).collect(),
        ..Fresh::default()
    };
    for (at_s, by) in [
        (1, &[][..]),
        (20, &["one was lost"]),
        (40, &["arrived", "known"]),
        (60, &[]),
    ] {
        stream.poll(at_s * 1_000_000, &awake(), begun(by));
        goes_on(&mut stream, at_s + 1, &awake()).await;
    }
    // A talk that is over begins one only where something was said to it, and the stream says so itself.
    let over = |heard: Vec<Heard>| Fresh {
        talk_over: true,
        heard,
        ..Fresh::default()
    };
    let called = Heard {
        at_us: 81_000_000,
        line: "line-1".into(),
        text: "Hey Lamp, are you there?".into(),
        read: "Hey Lamp, are you there?".into(),
        to_lamp: Some(true),
    };
    for (at_s, heard) in [(70, vec![]), (82, vec![called])] {
        stream.poll(at_s * 1_000_000, &awake(), over(heard));
        goes_on(&mut stream, at_s + 1, &awake()).await;
    }
    let told: Vec<_> = kept
        .try_iter()
        .filter(|row| row.what == "asked")
        .map(|row| (row.facts["new"].clone(), row.facts["events"].clone()))
        .collect();
    assert_eq!(
        told,
        [
            (json!("first"), json!([])),
            (json!("event"), json!(["one was lost"])),
            (json!("event"), json!(["arrived", "known"])),
            (json!("a talk"), json!(["conversation_over"])),
        ]
    );
}
