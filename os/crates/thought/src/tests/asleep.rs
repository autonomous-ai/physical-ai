//! Nobody around for fifteen minutes, and it sleeps by itself ([`crate::sleep`]); somebody comes, calls or touches it, and it wakes.
use super::*;
use std::sync::Arc;

const MINUTE: u64 = 60_000_000;
const GONE_US: u64 = 5 * MINUTE;
/// As the world tells of the fifteenth minute after the last sign of somebody.
const LONG_US: u64 = GONE_US + 15 * MINUTE;

/// Nobody here since [`GONE_US`], with `more` over it.
fn nobody(more: serde_json::Value) -> View {
    let mut world = json!({"here": {"someone": false, "since_us": GONE_US}, "people_in_view": 0});
    pour(&mut world, more);
    of(world)
}

fn of(world: serde_json::Value) -> View {
    View {
        rang: None,
        ..crate::stream::view(Some(&world), Some(true))
    }
}

fn pour(into: &mut serde_json::Value, more: serde_json::Value) {
    match (into, more) {
        (serde_json::Value::Object(into), serde_json::Value::Object(more)) => {
            for (name, value) in more {
                pour(into.entry(name).or_insert(json!(null)), value);
            }
        }
        (into, more) => *into = more,
    }
}

fn stream(turns: Vec<Turn>) -> (Arc<Scripted>, Stream) {
    let model = Scripted::new(turns);
    (model.clone(), Stream::new(model, "opening".into()))
}

#[tokio::test]
async fn it_sleeps_once_nobody_has_been_around_for_fifteen_minutes() {
    let (_, mut stream) = stream(vec![]);
    let alone = nobody(json!({}));
    assert!(!stream.sleeps(LONG_US - 1, &alone, Some("")));
    assert!(stream.sleeps(LONG_US, &alone, Some("")));
    // Somebody comes, or is there across the room; or a hand and a word, by which somebody is here too.
    for around in [
        json!({"here": {"someone": true}}),
        json!({"people_in_view": 1}),
    ] {
        assert!(!stream.sleeps(LONG_US + 1, &nobody(around), Some("")));
        assert!(stream.sleeps(LONG_US + 2, &alone, Some("")));
    }
    // Heard, though nobody was seen: from then on it is as long again.
    let heard = |ms: u64| nobody(json!({"heard": {"spoke_ms_ago": ms}}));
    assert!(!stream.sleeps(LONG_US, &heard(899_999), Some("")));
    assert!(stream.sleeps(LONG_US, &heard(900_000), Some("")));
    let last = |us: u64| nobody(json!({"here": {"last_heard_us": us}}));
    assert!(!stream.sleeps(LONG_US, &last(GONE_US + 1), Some("")));
}

/// Something of theirs is left to do, or nobody knows who is there.
#[tokio::test]
async fn it_stays_awake_for_what_is_left_to_do() {
    let (_, mut stream) = stream(vec![]);
    let alone = || nobody(json!({}));
    let once = crate::once::Once {
        back: pai_msgs::memory_asked::TakeBack::of(None, 1),
        what: "a".into(),
        waits: "b".into(),
    };
    let once = View {
        once: vec![once],
        ..alone()
    };
    let talks = nobody(json!({"conversation_open": true}));
    let need = nobody(json!({"signals": {"in_need_us": 5}}));
    let shut = View {
        closed: true,
        ..alone()
    };
    let sent = View {
        sent_to_sleep: true,
        closed: true,
        ..alone()
    };
    let blind = of(json!({"people_in_view": 0}));
    let offline = View {
        awake: false,
        ..alone()
    };
    for (what, view) in [
        ("once", once),
        ("talk", talks),
        ("need", need),
        ("shut", shut),
        ("sent", sent),
        ("blind", blind),
        ("offline", offline),
    ] {
        assert!(!stream.sleeps(LONG_US, &view, Some("")), "{what}");
    }
    assert!(
        !stream.sleeps(LONG_US, &alone(), None),
        "what they asked isn't known"
    );
    assert!(stream.sleeps(LONG_US, &alone(), Some("")));
}

/// An hour asleep, with things that happen: its model is asked nothing. Then somebody comes, and in that very look a thought begins, told of all of it.
#[tokio::test]
async fn asleep_it_asks_nothing_and_wakes_in_the_look_somebody_comes_in() {
    let rests = Turn::says(&["actions: none\n"]);
    let (model, mut stream) = stream(vec![rests.clone(), rests.clone(), rests]);
    let there = nobody(json!({"here": {"someone": true, "since_us": 1}, "people_in_view": 1}));
    stream.poll(1_000_000, &there, Fresh::default());
    until_said(&mut stream, 1_100_000, &there).await;
    let mut asked = model.asked().len();
    let mut slept = false;
    for second in 0..3_600 {
        let now_us = LONG_US + second * 1_000_000;
        let mut view = nobody(json!({}));
        slept |= stream.sleeps(now_us, &view, Some(""));
        (view.asleep, view.awake) = (slept, !slept);
        assert!(slept || second < 5, "{second}");
        let mut fresh = Fresh::default();
        if second == 1_800 {
            fresh.events.push("the air has turned stuffy".into());
        }
        stream.poll(now_us, &view, fresh);
        if second < 5 {
            tokio::time::sleep(Duration::from_millis(5)).await;
            asked = model.asked().len();
        }
    }
    assert_eq!(model.asked().len(), asked, "asleep");
    let now_us = LONG_US + 3_600 * 1_000_000;
    assert!(!stream.sleeps(now_us, &there, Some("")));
    stream.poll(now_us, &there, Fresh::default());
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_eq!(model.asked().len(), asked + 1, "it wakes");
    let words = model.asked()[asked].words.clone();
    assert!(
        words.contains("you were asleep for 1 h, as nobody was around"),
        "{words}"
    );
    assert!(words.contains("the air has turned stuffy"), "{words}");
    assert!(!words.contains("couldn't"), "{words}");
}

/// What they asked of it is read once for each list, and only a list of which every line holds lets it sleep.
#[tokio::test]
async fn what_they_asked_of_it_is_asked_about_once() {
    let fails = Turn {
        end: End::Failed,
        ..Turn::says(&[])
    };
    for (turn, sleeps) in [
        (Turn::says(&["Ana: Call me: holds"]), true),
        (Turn::says(&["Ana: Call me: awake"]), false),
        (fails, false),
    ] {
        let (model, mut stream) = stream(vec![turn, Turn::says(&["Ana: Call me: holds"])]);
        let alone = nobody(json!({}));
        assert!(!stream.sleeps(LONG_US - 1, &alone, Some("- Ana: Call me Doctor.")));
        assert_eq!(model.asked().len(), 0, "not before it is time");
        for look in 0..20 {
            stream.sleeps(LONG_US + look, &alone, Some("- Ana: Call me Doctor."));
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(
            stream.sleeps(LONG_US + 20, &alone, Some("- Ana: Call me Doctor.")),
            sleeps
        );
        assert_eq!(model.asked().len(), 1, "once");
        assert!(
            json!(model.asked()[0].messages)
                .to_string()
                .contains("Call me Doctor.")
        );
        // Another list is another question.
        for look in 21..40 {
            stream.sleeps(LONG_US + look, &alone, Some("- Ana: Call me Captain."));
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(stream.sleeps(LONG_US + 40, &alone, Some("- Ana: Call me Captain.")));
        assert_eq!(model.asked().len(), 2);
    }
}

/// Forgotten, the list it was answered for is nowhere any more, and the next one is asked about anew.
#[tokio::test]
async fn a_forget_lets_go_of_what_they_asked() {
    let (model, mut stream) = stream(vec![
        Turn::says(&["Ana: Call me: holds"]),
        Turn::says(&["Ana: Call me: awake"]),
    ]);
    let (alone, asked) = (nobody(json!({})), "- Ana: Call me Doctor.");
    for sleeps in [true, false] {
        for look in 0..20 {
            stream.sleeps(LONG_US + look, &alone, Some(asked));
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(stream.sleeps(LONG_US + 20, &alone, Some(asked)), sleeps);
        stream.afresh("opening".into());
    }
    assert_eq!(model.asked().len(), 2);
}

/// With no answer it isn't asked again in the same absence, though the world tells how long ago somebody spoke in whole milliseconds, and so
/// another moment at each look (Rooms 16 on #13331, 31 December: 20 asks in 20 looks). Once somebody has been around, it is.
#[tokio::test]
async fn one_that_failed_is_not_asked_again_until_somebody_was_around() {
    let fails = Turn {
        end: End::Failed,
        ..Turn::says(&[])
    };
    let (model, mut stream) = stream(vec![fails.clone(), fails.clone(), fails]);
    let spoke_us = LONG_US;
    let looks = |stream: &mut Stream, from_us: u64, look: u64| {
        let now_us = from_us + look * 100_003;
        let view = nobody(json!({"heard": {"spoke_ms_ago": (now_us - spoke_us) / 1_000}}));
        assert!(!stream.sleeps(now_us, &view, Some("- Ana: Call me Doctor.")));
    };
    for look in 0..20 {
        looks(&mut stream, spoke_us + 16 * MINUTE, look);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(model.asked().len(), 1);
    let there = nobody(json!({"here": {"someone": true}, "people_in_view": 1}));
    stream.sleeps(
        spoke_us + 17 * MINUTE,
        &there,
        Some("- Ana: Call me Doctor."),
    );
    for look in 0..20 {
        looks(&mut stream, spoke_us + 40 * MINUTE, look);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(model.asked().len(), 2);
}

/// It called somebody and nobody has stirred: it stays awake for the second call. The view knows of the call only once the clock has been read
/// ([`View::scheduled_call`]), so `main` asks whether it sleeps behind that.
#[tokio::test]
async fn it_stays_awake_for_a_wake_up_call_nobody_has_answered() {
    for rang in [true, false] {
        let (_, mut stream) = stream(vec![Turn::says(&["actions: none\n"]); 40]);
        let (mut view, fresh) = wake::sleeps_on();
        view.world["here"] = json!({"someone": false, "since_us": 1});
        if !rang {
            view.rang = None;
        }
        let now_us = wake::RANG + 16 * MINUTE;
        stream.poll(now_us, &view, fresh);
        // It sleeps between two thoughts, once the one under way has ended.
        let mut slept = false;
        for look in 1..20 {
            tokio::time::sleep(Duration::from_millis(5)).await;
            let mut now = view.clone();
            slept |= stream.sleeps(now_us + look, &view, Some(""));
            (now.asleep, now.awake) = (slept, !slept);
            stream.poll(now_us + look, &now, Fresh::default());
        }
        assert_eq!(slept, !rang);
    }
}

/// A long night asleep with more than it keeps for one thought: each thing that came is told once, and none is let go. Nothing else begins a thought, also where the answer takes longer
/// than the next thing to come: then it had thought twice each time, the second time of one thing or two.
#[tokio::test]
async fn a_long_night_asleep_loses_nothing() {
    const CAME: usize = 200;
    // The answer is there after so many looks, three of them for each thing that comes.
    for slow in [1, 3, 7, 20] {
        let (model, stream) = stream(vec![Turn::says(&["actions: none\n"]); 60]);
        let mut stream = stream.only_for_what_it_waits_for();
        let alone = nobody(json!({}));
        stream.poll(1_000_000, &alone, Fresh::default());
        until_said(&mut stream, 1_100_000, &alone).await;
        let before = model.asked().len();
        let mut now_us = LONG_US;
        assert!(stream.sleeps(now_us, &alone, Some("")));
        for n in 0..CAME {
            now_us += MINUTE;
            for look in 0..3 {
                let mut view = nobody(json!({}));
                assert!(
                    stream.sleeps(now_us + look, &view, Some("")),
                    "it sleeps on"
                );
                (view.asleep, view.awake) = (true, stream.takes_in_asleep(now_us + look));
                let mut fresh = Fresh::default();
                if look == 0 {
                    fresh
                        .events
                        .push(format!("the air has turned, number {n};"));
                }
                stream.poll(now_us + look, &view, fresh);
                if (3 * n + look as usize).is_multiple_of(slow) {
                    tokio::time::sleep(Duration::from_millis(3)).await;
                }
            }
        }
        let asleep = model.asked().len() - before;
        let there =
            nobody(json!({"here": {"someone": true, "since_us": now_us}, "people_in_view": 1}));
        for look in 10..30 {
            assert!(!stream.sleeps(now_us + look, &there, Some("")));
            stream.poll(now_us + look, &there, Fresh::default());
            tokio::time::sleep(Duration::from_millis(3)).await;
        }
        let thoughts: Vec<_> = (model.asked()[before..].iter())
            .map(|one| json!(one.messages.last()).to_string())
            .collect();
        for n in 0..CAME {
            let told = (thoughts.iter())
                .filter(|text| text.contains(&format!("number {n};")))
                .count();
            assert_eq!(told, 1, "number {n}, {slow}");
        }
        assert!(
            asleep <= CAME / crate::stream::MOST_PER_MOMENT,
            "{asleep} thoughts asleep, {slow}"
        );
    }
}

/// An hour it had named comes while it sleeps by itself, as it does for whoever was sent to sleep: it thinks once then, and sleeps on (Reviewer 6 on #13392, 1 January).
#[tokio::test]
async fn an_hour_it_named_comes_asleep_too() {
    let named = RECORD.replace(
        "actions:",
        "waits for: at 22:10 whether they are back\nactions:",
    );
    let (model, stream) = stream(vec![
        Turn::says(&[&named]),
        Turn::says(&[RECORD]),
        Turn::says(&[RECORD]),
    ]);
    let mut stream = stream.only_for_what_it_waits_for();
    let at = |minute: u16| View {
        clock: Some((minute, 2)),
        ..nobody(json!({}))
    };
    stream.poll(1_000_000, &at(21 * 60), Fresh::default());
    until_said(&mut stream, 1_100_000, &at(21 * 60)).await;
    let before = model.asked().len();
    let mut thoughts = vec![];
    for minute in 60..100 {
        let now_us = minute * MINUTE;
        for look in 0..3 {
            let mut view = at(21 * 60 + minute as u16);
            assert!(
                stream.sleeps(now_us + look, &view, Some("")),
                "it sleeps on"
            );
            (view.asleep, view.awake) = (true, stream.takes_in_asleep(now_us + look));
            stream.poll(now_us + look, &view, Fresh::default());
            tokio::time::sleep(Duration::from_millis(3)).await;
        }
        if model.asked().len() > before + thoughts.len() {
            thoughts.push(minute);
        }
    }
    assert_eq!(thoughts.len(), 1, "{thoughts:?}");
    assert!((69..=71).contains(&thoughts[0]), "{thoughts:?}");
}
