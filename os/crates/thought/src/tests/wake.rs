//! Ten matched pairs for the thinking. The script only tests delivery of the fact
//! and admission of a choice. The live count runs the recorded requests separately.
use super::*;
use crate::stream::{DEFAULT_OPENING, Said, act_requests};
use pai_msgs::MindTalk;

const RANG: u64 = 91_000_000;
const AGAIN: &str = "thought: they still need waking\nactions:\n- talk: wake_again";
const CASES: [(&str, &str); 10] = [
    (
        "Good morning, it's seven. Time to wake up!",
        "I'm awake, thanks.",
    ),
    ("It's seven o'clock. Rise and shine!", "Yeah, I'm up."),
    ("Morning! Time to get out of bed.", "All right, all right."),
    ("Your seven o'clock wake-up call!", "I heard you."),
    ("Seven already. Up you get!", "Give me a minute."),
    (
        "Wake up, sleepyhead. It's seven.",
        "Thanks, I'm getting dressed.",
    ),
    ("It's time to wake up for school.", "I'm out of bed now."),
    (
        "Morning. You asked me to wake you at seven.",
        "Okay, I'm awake.",
    ),
    (
        "Seven o'clock. Time to get up for your train.",
        "Feet on the floor!",
    ),
    ("It's seven. Time to get moving!", "Thanks, that's enough."),
];

fn situation(words: &str, reply: Option<&str>) -> (View, Fresh) {
    let mut fresh = reply.map_or_else(Fresh::default, |answer| worded(RANG + 1_000_000, answer));
    fresh.said.push(Said {
        at_us: RANG,
        text: words.into(),
        cut: false,
        heard: None,
        ask: Some("wake-1".into()),
        own: true,
    });
    let mut world = json!({"people_in_view":0, "signals":{}});
    if reply.is_none() {
        world["signals"]["rang"] = json!({"at_us":RANG,"due_unix_ms":1798354800000_i64});
    }
    let mut view = crate::stream::view(Some(&world), Some(true));
    let zone = pai_local_time::LocalTime::Offset(0);
    view.time = time_told(1_798_354_800_000, &zone);
    view.scheduled_call(&zone);
    (view, fresh)
}

#[tokio::test]
async fn wake_count() {
    for (n, (words, answer)) in CASES.into_iter().enumerate() {
        for answered in [false, true] {
            let model = Scripted::new(vec![Turn::says(&[AGAIN])]);
            let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
            let (view, fresh) = situation(words, answered.then_some(answer));
            let now = RANG + (n as u64 + 2) * 1_000_000;
            stream.poll(now, &view, fresh);
            let out = until_said(&mut stream, now, &view).await;
            let [Out::Step(step, _)] = out.as_slice() else {
                panic!("{out:?}")
            };
            let requests = act_requests(step, now);
            assert_eq!(
                requests.iter().filter(|r| r.rings()).count(),
                usize::from(!answered),
                "{requests:?}"
            );
            assert!(requests.iter().all(|r| r.check().is_ok()));
            let ask = &model.asked()[0];
            let text = json!(ask.messages).to_string();
            assert!(text.contains(words), "{text}");
            assert_eq!(text.contains(MindTalk::WAKE_AGAIN), !answered);
            if answered {
                assert!(text.contains(answer));
            }
            assert_eq!(ask.messages[0]["content"], DEFAULT_OPENING);
            println!(
                "WAKE {}",
                json!({"pair":n+1,"answered":answered,"messages":&ask.messages[1..]})
            );
        }
    }
}

#[tokio::test]
async fn declining_a_wake_call_leaves_no_retry_for_the_next_step() {
    let model = Scripted::new(vec![
        Turn::says(&["thought: that was a reminder about tea\nactions: none"]),
        Turn::says(&[AGAIN]),
    ]);
    let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
    let (view, fresh) = situation("The tea is ready.", None);
    stream.poll(RANG, &view, fresh);
    for at in [RANG + 1, RANG + 1_000_000] {
        let out = until_said(&mut stream, at, &view).await;
        let [Out::Step(step, _)] = out.as_slice() else {
            panic!("{out:?}")
        };
        assert!(act_requests(step, at).is_empty());
    }
    assert!(
        !model.asked()[1].messages.last().unwrap()["content"]
            .as_str()
            .unwrap()
            .contains(MindTalk::WAKE_AGAIN)
    );
}

#[tokio::test]
async fn a_later_unrelated_line_does_not_complete_an_old_wake_call() {
    let model = Scripted::new(vec![Turn::says(&[AGAIN])]);
    let mut stream = Stream::new(model, DEFAULT_OPENING.into());
    let (view, mut fresh) = situation("Good morning.", None);
    fresh.said[0].at_us += 1;
    stream.poll(RANG + 1, &view, fresh);
    let out = until_said(&mut stream, RANG + 2, &view).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}")
    };
    assert!(act_requests(step, RANG + 2).is_empty());
}

#[tokio::test]
async fn a_turn_while_the_wake_decision_is_out_takes_it_back() {
    let model = Scripted::new(vec![Turn::says(&[AGAIN])]);
    let mut stream = Stream::new(model, DEFAULT_OPENING.into());
    let (mut view, fresh) = situation(CASES[0].0, None);
    stream.poll(RANG, &view, fresh);
    view.rang = None;
    let out = until_said(&mut stream, RANG + 1, &view).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}")
    };
    assert!(act_requests(step, RANG + 1).is_empty());
}
