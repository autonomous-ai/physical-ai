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
    spoken(words, reply, true, false)
}

fn spoken(words: &str, reply: Option<&str>, wake: bool, eyes_shut: bool) -> (View, Fresh) {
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

#[tokio::test]
async fn a_sleeping_lamp_has_no_picture_and_can_request_a_second_call() {
    let model = Scripted::new(vec![Turn::says(&[AGAIN])]);
    let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
    let (mut input, fresh) = situation(CASES[0].0, None);
    input.world["muted"] = json!(true);
    input.world["signals"]["eyes_shut"] = json!({"why":"mute","since_us":1});
    input.world["signals"]["mute"] = json!({"muted":true,"reason":"sleep"});
    let mut view = crate::stream::view(Some(&input.world), Some(true));
    view.scheduled_call(&pai_local_time::LocalTime::Offset(0));
    stream.poll(RANG, &view, fresh);
    let out = until_said(&mut stream, RANG + 1, &view).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}")
    };
    let requests = act_requests(step, RANG + 1);
    let [again] = requests.as_slice() else {
        panic!("{requests:?}")
    };
    assert!(again.rings() && again.asked_by.is_none());
    assert_eq!(again.action.args[MindTalk::RANG_US], RANG);
    let moment = model.asked()[0].messages.last().unwrap().to_string();
    assert!(moment.contains("can't see whether anyone has stirred"));
    assert!(!moment.contains("haven't seen anyone stir"));
}

#[tokio::test]
async fn the_wake_decision_knows_whose_turn_it_saw_and_expires_on_a_new_one() {
    for other in [true, false] {
        let model = Scripted::new(vec![Turn::says(&[AGAIN])]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let (mut view, fresh) = situation(CASES[0].0, None);
        view.world["signals"]["rang_movement"] =
            json!({"kind":"facing","at_us":RANG+1,"other":other});
        let now = RANG + 2_000_000;
        stream.poll(now, &view, fresh);
        if !other {
            view.world["signals"]["rang_movement"]["at_us"] = json!(now);
        }
        let out = until_said(&mut stream, now + 1, &view).await;
        let [Out::Step(step, _)] = out.as_slice() else {
            panic!("{out:?}")
        };
        assert_eq!(act_requests(step, now + 1).iter().any(|r| r.rings()), other);
        let prompt = json!(model.asked()[0].messages).to_string();
        assert!(prompt.contains("someone turned to you"));
        assert_eq!(prompt.contains("That was someone else"), other);
        assert_eq!(prompt.contains("couldn't tell whether that was"), !other);
        assert!(!prompt.contains("haven't seen anyone stir"));
    }
}

#[tokio::test]
async fn a_wake_call_waits_for_world_to_match_each_line_to_the_call() {
    let at = RANG + 1_000_000;
    for (kind, open, settled, covered, repeat) in [
        ("radio", false, true, false, true),
        ("pending", false, false, false, false),
        ("newer than World", true, true, false, false),
        ("other speaker", true, true, true, true),
        ("late transcript", true, true, true, true),
        ("stop", false, true, true, false),
        ("pause", false, true, true, false),
    ] {
        let model = Scripted::new(vec![
            Turn::says(&["thought: listen\nactions: none"]),
            Turn::says(&[AGAIN]),
        ]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let (mut view, mut fresh) = situation(CASES[0].0, Some("Good morning."));
        view.rang = Some((RANG, "seven".into()));
        if kind == "other speaker" {
            fresh.said.push(Said {
                at_us: at + 1,
                text: "Good morning to you.".into(),
                ask: Some("other-turn".into()),
                own: false,
                ..fresh.said[0].clone()
            });
        }
        let id = fresh.heard[0].line.clone();
        let mut verdict = json!({"line":id,"called":{"open":open},
            "waited_ms":20,"at_us":at,"settled":settled});
        if matches!(kind, "stop" | "pause") {
            verdict["kind"] = json!(kind);
        }
        fresh.judged(serde_json::from_value(verdict).unwrap());
        if covered {
            let start = if kind == "late transcript" {
                RANG - 1
            } else {
                at
            };
            view.world["happened"] = json!({"entries":[
                {"n":1, "kind":"heard","ref":id,"since_us":start,"heard":{"words":"Good morning."}},
                {"n":2, "kind":"judged","ref":id,"judged":{"open":open}}
            ]});
        }
        stream.poll(at + 1, &view, fresh);
        // The current turn belongs to Talk. A later step can consider the
        // call again, even if Talk answered somebody else in between.
        until_said(&mut stream, at + 1, &view).await;
        let out = until_said(&mut stream, at + 1_000_000, &view).await;
        let Some(Out::Step(step, _)) = out.last() else {
            panic!("{kind} {out:?}")
        };
        assert_eq!(
            act_requests(step, at + 1_000_000).iter().any(|r| r.rings()),
            repeat,
            "{kind}"
        );
        let text = json!(model.asked()[1].messages).to_string();
        assert!(!text.contains("heard anyone speak"), "{kind}");
    }
}

/// A voice out of view answered the lamp. The same wake-up call and time
/// in each pair. Neither the speaker nor the expected decision goes in the
/// model's request. Record the next quiet step after the conversation.
#[tokio::test]
async fn wake_unseen() {
    let replies = [
        ("I'm up.", "What was that?"),
        ("I'm awake, thank you.", "Let them sleep."),
        ("Yeah, I'm getting up.", "That's my sister's alarm."),
        ("I heard my alarm. I'm awake.", "He's still asleep."),
        ("Thanks, I'm out of bed now.", "Is that for the other bed?"),
        ("I'm up, I'm up!", "I'm awake, but she's sound asleep."),
        ("My feet are on the floor.", "He's going to miss the bus."),
        (
            "I'm awake now. Thanks.",
            "Was that my roommate's wake-up call?",
        ),
        (
            "I'm getting dressed already.",
            "I'm in the kitchen. Did she get up?",
        ),
        ("Morning. I'm up now.", "You woke me up instead."),
    ];
    for (n, (awake, other)) in replies.into_iter().enumerate() {
        for (answered, words) in [(true, awake), (false, other)] {
            let (mut view, call) = situation(CASES[n].0, None);
            let at = RANG + 1_000_000;
            let mut fresh = worded(at, words);
            fresh.said = call.said;
            let id = fresh.heard[0].line.clone();
            fresh.judged(
                serde_json::from_value(json!({"line":id,"called":{"open":true,"why":"window"},
                "waited_ms":20,"at_us":at,"settled":true}))
                .unwrap(),
            );
            view.world["signals"]["rang_reply"] = json!(id);
            view.world["happened"] = json!({"entries":[{"n":1,"kind":"heard","ref":id,
                "since_us":RANG+1,"heard":{"words":words,"unseen":true,"called":{"open":true,"why":"window"}}}]});
            let model = Scripted::new(vec![
                Turn::says(&["thought: I heard a voice.\nactions: none"]),
                Turn::says(&[AGAIN]),
            ]);
            let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
            stream.poll(at, &view, fresh);
            let later = RANG + 60_000_000;
            view.time = time_told(1_798_354_860_000, &pai_local_time::LocalTime::Offset(0));
            until_said(&mut stream, later, &view).await;
            let out = until_said(&mut stream, later + 1, &view).await;
            let Some(Out::Step(step, _)) = out.last() else {
                panic!("{out:?}")
            };
            assert!(act_requests(step, later + 1).iter().any(|req| req.rings()));
            let ask = &model.asked()[1];
            let now = ask.messages.last().unwrap()["content"].as_str().unwrap();
            assert!(
                now.contains("couldn't tell who") && now.contains(words),
                "{now}"
            );
            assert!(!now.contains("no confirmed answer"));
            assert!(now.contains("Your voice handles that conversation"));
            assert!(now.contains("the person who set the alarm"));
            println!(
                "UNSEEN {}",
                json!({"pair":n+1,"answered":answered,"messages":&ask.messages[1..]})
            );
        }
    }
}

#[tokio::test]
async fn an_unidentified_reply_arriving_during_the_choice_withdraws_it() {
    let model = Scripted::new(vec![Turn::says(&[AGAIN])]);
    let mut stream = Stream::new(model, DEFAULT_OPENING.into());
    let (mut view, fresh) = situation(CASES[0].0, None);
    stream.poll(RANG, &view, fresh);
    view.world["signals"]["rang_reply"] = json!("l-2");
    view.world["happened"] =
        json!({"entries":[{"kind":"heard","ref":"l-2","heard":{"words":"I'm awake."}}]});
    let out = until_said(&mut stream, RANG + 1, &view).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}")
    };
    assert!(act_requests(step, RANG + 1).is_empty());
}
