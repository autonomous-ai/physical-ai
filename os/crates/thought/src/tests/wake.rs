//! Ten matched pairs for the thinking. The script only tests delivery of the fact
//! and admission of a choice. The live count runs the recorded requests separately.
use super::*;
use crate::stream::{DEFAULT_OPENING, Said, act_requests};
use pai_msgs::MindTalk;

pub(super) const RANG: u64 = 91_000_000;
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
    spoken(words, reply, true, false)
}

/// The lamp has called somebody at [`RANG`], and nobody has stirred.
pub(super) fn sleeps_on() -> (View, Fresh) {
    situation(CASES[0].0, None)
}

fn spoken(words: &str, reply: Option<&str>, wake: bool, eyes_shut: bool) -> (View, Fresh) {
    let mut fresh = reply.map_or_else(Fresh::default, |answer| worded(RANG + 1_000_000, answer));
    fresh.said.push(Said {
        answers: None,
        at_us: RANG,
        text: words.into(),
        cut: false,
        heard: None,
        ask: Some("wake-1".into()),
        own: true,
        due: false,
    });
    let mut world = json!({"people_in_view":0, "signals":{}});
    if !wake {
        world["people_in_view"] = json!(1);
        world["signals"]["desk"] = json!({
            "state":"at_desk","since_us":1,"sitting_since_us":1,
            "seen_more":{"work":{"what":"reading","last_us":RANG,"for_s":90}}
        });
    } else if eyes_shut {
        world["signals"]["eyes_shut"] = json!({"why":"desk","since_us":1});
    }
    if wake && reply.is_none() {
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
            let (view, fresh) = spoken(words, answered.then_some(answer), true, n == 9);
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
            if !answered {
                assert_eq!(
                    text.contains("can't see whether anyone has stirred"),
                    n == 9
                );
                assert_eq!(text.contains("haven't seen anyone stir"), n != 9);
            }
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
async fn waiting_keeps_the_unanswered_call_but_calling_again_spends_it() {
    let model = Scripted::new(vec![
        Turn::says(&["thought: give them a moment\nmy notes: Did they stir?\nactions: none"]),
        Turn::says(&[AGAIN]),
        Turn::says(&[AGAIN]),
    ]);
    let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
    let (view, fresh) = situation(CASES[0].0, None);
    stream.poll(RANG, &view, fresh);
    for (n, expected) in [false, true, false].into_iter().enumerate() {
        let at = RANG + (n as u64 + 1) * 1_000_000;
        let out = until_said(&mut stream, at, &view).await;
        let [Out::Step(step, _)] = out.as_slice() else {
            panic!("{out:?}")
        };
        assert_eq!(
            act_requests(step, at).iter().any(|req| req.rings()),
            expected
        );
    }
    assert!(
        json!(model.asked()[1].messages)
            .to_string()
            .contains("Did they stir?")
    );
    assert!(
        !model.asked()[2].messages.last().unwrap()["content"]
            .as_str()
            .unwrap()
            .contains("They asked you to wake them")
    );
}

/// Capture the next regular steps with a quiet room and no other acts.
/// Only a placeholder for the live model's own notes goes in the fixtures.
#[tokio::test]
async fn wake_later_moments() {
    for (n, (words, _)) in CASES.into_iter().enumerate() {
        later(n, words, true).await;
    }
    for (n, words) in [
        "Your tea is ready.",
        "Your timer for the pasta has finished.",
        "Remember to take the bins out.",
        "It's seven. Time to send your notes.",
        "It's time to water the plants.",
        "Your ten-minute break is over.",
        "Time to check the bread in the oven.",
        "Your meeting starts in five minutes.",
        "Your timer for the laundry just rang.",
        "It's time to put out the recycling.",
    ]
    .into_iter()
    .enumerate()
    {
        later(n, words, false).await;
    }
}

async fn later(n: usize, words: &str, wake: bool) {
    let wait = Turn::says(&["thought: wait\nmy notes: PREVIOUS_NOTES\nactions: none"]);
    let first_s = n as u64 + 2;
    // Keep the first five steps for comparison. Let a decision to wait run to three minutes.
    let offsets = [4, 10, 20, 35, 60, 90, 120, 150, 180 - first_s];
    let model = Scripted::new(vec![wait; offsets.len() + 1]);
    let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
    let (mut view, fresh) = spoken(words, None, wake, n == 9);
    let now = RANG + first_s * 1_000_000;
    stream.poll(now, &view, fresh);
    for elapsed in offsets {
        let at = now + elapsed * 1_000_000;
        view.time = time_told(
            1_798_354_800_000 + (at - RANG) / 1000,
            &pai_local_time::LocalTime::Offset(0),
        );
        let out = until_said(&mut stream, at, &view).await;
        let [Out::Step(_, _)] = out.as_slice() else {
            panic!("{out:?}")
        };
    }
    let _ = until_said(&mut stream, RANG + 181 * 1_000_000, &view).await;
    let asks = model.asked();
    assert_eq!(asks.len(), offsets.len() + 1);
    for (index, ask) in asks.iter().enumerate() {
        if !wake {
            let text = json!(ask.messages).to_string();
            assert!(!text.contains(MindTalk::WAKE_AGAIN));
            println!(
                "QUIET {}",
                json!({"pair":n+1,"step":index+1,"messages":&ask.messages[1..]})
            );
            continue;
        }
        if index == 0 {
            continue;
        }
        let text = json!(ask.messages).to_string();
        assert!(text.contains("PREVIOUS_NOTES") && text.contains(MindTalk::WAKE_AGAIN));
        let elapsed = crate::stream::ago((offsets[index - 1] + first_s) * 1_000_000);
        assert!(
            text.contains(&format!("has sounded once, {elapsed}.")),
            "{text}"
        );
        assert!(!text.contains("Nothing new since your last step"));
        println!(
            "LATER {}",
            json!({"pair":n+1,"step":index+1,"messages":&ask.messages[1..]})
        );
    }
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

/// Sent to sleep it rests, but not beside a wake-up call that nobody has answered.
#[tokio::test]
async fn a_call_nobody_answered_keeps_it_thinking_while_it_sleeps() {
    let quiet = "thought: give them a moment\nactions: none";
    for (reply, thinks_on) in [(None, true), (Some("I'm awake, thanks."), false)] {
        let model = Scripted::new((0..6).map(|_| Turn::says(&[quiet])).collect());
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let (mut view, fresh) = situation(CASES[0].0, reply);
        view.sent_to_sleep = true;
        stream.poll(RANG, &view, fresh);
        for n in 1..40 {
            stream.poll(RANG + n * 1_000_000, &view, Fresh::default());
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(model.asked().len() > 3, thinks_on, "{reply:?}");
    }
}
