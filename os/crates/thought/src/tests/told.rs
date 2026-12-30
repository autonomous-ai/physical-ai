//! A timer or a reminder somebody had set has sounded, in the middle of a story they asked for. The thinking is told that they
//! have had it. Twenty such moments, ten steps each, for `tools/brain-counts/told-twice/steps.py`.
use super::*;
use crate::stream::{DEFAULT_OPENING, Said};

const S: u64 = 1_000_000;
/// What they asked for, the reminder's line, what it is of, and the story as far as it goes.
const CASES: [(&str, &str, &str, &str); 20] = [
    (
        "tell me about the history of coffee",
        "Hey, time to turn off the oven!",
        "oven",
        "It starts in Ethiopia, or maybe Yemen.|Nobody is quite sure.|A goatherd saw his goats jump about after eating red berries.|People began to roast them and brew them.",
    ),
    (
        "tell me a long story about a whale",
        "Hey, your twenty-second timer's up!",
        "timer",
        "Out past the last buoy lived a whale called Wren.|She was the size of a church.|She had one worry: she couldn't sing.|So she swam north to ask the oldest whale of all.",
    ),
    (
        "tell me how bridges are built",
        "Time to call your mother!",
        "mother",
        "First somebody looks at the ground.|A bridge is only as good as what it stands on.|Then come the piers, one by one.|The deck goes on last, piece by piece.",
    ),
    (
        "explain how rainbows happen",
        "Hey, time to take the bread out!",
        "bread",
        "Sunlight looks white, but it has all the colours in it.|A raindrop bends each a little differently.|Then it sends them back to you.|So you only see one with the sun behind you.",
    ),
    (
        "tell me a story about two foxes",
        "It's time to water the plants.",
        "plants",
        "There were two foxes, Pip and Moss.|They shared one den and one winter coat.|Every night they argued who would go out.|One night the snow came up to the door.",
    ),
    (
        "tell me about the first trains",
        "Time to move the car!",
        "car",
        "The first ones pulled coal, not people.|They were slower than a horse.|Then somebody put benches on a wagon.|Crowds came to see it, and some ran away.",
    ),
    (
        "tell me why the sea is salty",
        "Ding! Your tea is ready.",
        "tea",
        "Rain takes a bit of salt out of the rocks.|Rivers carry it down to the sea.|The water goes up again as clouds, the salt stays.|That went on for a very long time.",
    ),
    (
        "tell me about ancient Rome",
        "Hey, time to stretch!",
        "stretch",
        "It began as a few huts on some hills.|The story says twins built it, raised by a wolf.|First there were kings, then a senate.|At its height a million people lived there.",
    ),
    (
        "tell me a story about a lighthouse",
        "Time to feed the cat!",
        "cat",
        "There was a lighthouse that was afraid of the dark.|Every evening it lit its lamp a little early.|The gulls laughed at it.|One night the fog came in, thick as wool.",
    ),
    (
        "explain how clocks work",
        "Hey, time for your medicine.",
        "medicine",
        "Something swings, and always takes the same time.|A little hook lets one tooth go with each swing.|The wheels count those teeth.|The hands show you what they counted.",
    ),
    (
        "tell me about the deep sea",
        "Your ten minutes are up!",
        "ten minutes",
        "Below a thousand metres no sunlight comes.|The animals there make their own.|One fishes with a lamp on its head.|The water presses like an elephant on a stamp.",
    ),
    (
        "tell me how paper is made",
        "Time to hang up the washing!",
        "washing",
        "It starts as wood, in very small bits.|They are cooked until only soft threads are left.|The threads float in a lot of water.|A sieve lifts them out as a thin sheet.",
    ),
    (
        "tell me a story about a dragon",
        "Hey, time to call the dentist.",
        "dentist",
        "There was a dragon who only breathed warm air.|The others found that embarrassing.|She lived above a village of bakers.|One winter all their ovens went out.",
    ),
    (
        "tell me about the northern lights",
        "It's time to leave for the station!",
        "station",
        "They begin on the sun.|It throws out tiny bits all the time.|The earth steers them to the poles.|Up there they make the air glow green.",
    ),
    (
        "tell me how honey is made",
        "Time to check the rice!",
        "rice",
        "A bee visits hundreds of flowers for one load.|She carries the nectar home in a second stomach.|There they pass it from mouth to mouth.|Then they fan it with their wings until it is thick.",
    ),
    (
        "tell me about the moon landing",
        "Hey, time to close the window.",
        "window",
        "Three men flew for four days.|Two of them went down, one stayed above.|They had very little fuel left at the end.|The first step was onto grey dust.",
    ),
    (
        "tell me a story about an old ship",
        "Your eggs are done!",
        "eggs",
        "There was a ship nobody wanted any more.|She lay in the harbour and listened to the bells.|A girl came every day to talk to her.|One spring the girl brought a pot of paint.",
    ),
    (
        "explain how magnets work",
        "Time to join the meeting!",
        "meeting",
        "Inside iron there are tiny magnets.|Mostly they point every which way.|If they line up, they pull together.|That is all a magnet is, a lot that agree.",
    ),
    (
        "tell me about the silk road",
        "Hey, time to drink some water!",
        "water",
        "It wasn't one road, but many.|Silk went west and glass came east.|Nobody walked all of it.|Stories travelled the same way as the cloth.",
    ),
    (
        "tell me how volcanoes form",
        "Time to put the bins out!",
        "bins",
        "Deep down the rock is so hot that it gives way.|It is lighter than what lies above, so it rises.|It collects in a chamber.|When the pressure is too much, it finds a way out.",
    ),
];

/// The voice is telling the story they asked for when the reminder sounds, between two of its sentences. It goes on with it for
/// seven steps and ends then, as on the lamp (`f1-timers12`, `talking-02`).
#[tokio::test]
async fn told_steps() {
    const LINE: &str = "line-100000000";
    for (n, (asked, line, thing, tale)) in CASES.into_iter().enumerate() {
        let steps = 10;
        let wait = Turn::says(&["thought: listen\nmy notes: PREVIOUS_NOTES\nactions: none"]);
        let model = Scripted::new(vec![wait; steps + 4]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let tale: Vec<&str> = tale.split('|').collect();
        let asks = format!("Hey Lamp, {asked}.");
        let view = |step: usize| {
            let mut world = json!({"people_in_view": 1, "signals": {"desk": {"state": "at_desk", "since_us": 1,
                "sitting_since_us": 1}}, "happened": {"n": 1, "entries": [{"n": 1, "kind": "heard", "at_us": 100 * S,
                "since_us": 100 * S, "ref": LINE, "heard": {"words": asks, "faced": true, "called": {"open": true}}}]}});
            if step < 7 {
                let said = tale[..(1 + step / 2).min(tale.len())].join(" ");
                world["signals"]["talk"] =
                    json!({"line": LINE, "since_us": 104 * S, "said": said, "forgot_us": 0});
            }
            crate::stream::view(Some(&world), Some(true))
        };
        let said = |at_us, text: String, due| Said {
            answers: None,
            at_us,
            text,
            cut: false,
            heard: None,
            ask: Some("d-1".into()),
            own: true,
            due,
        };
        // They have asked for it a while ago: a step has been told that.
        stream.poll(105 * S, &view(0), worded(100 * S, &asks));
        until_said(&mut stream, 106 * S, &view(0)).await;
        let before = model.asked().len();
        let fresh = Fresh {
            said: vec![said(116 * S, line.into(), true)],
            ..Fresh::default()
        };
        stream.poll(117 * S, &view(0), fresh);
        for step in 1..=steps + 1 {
            let at = (117 + 2 * step as u64) * S;
            if step == 7 {
                let fresh = Fresh {
                    said: vec![said(at - S, tale.join(" "), false)],
                    ..Fresh::default()
                };
                stream.poll(at, &view(step), fresh);
            }
            until_said(&mut stream, at + 1, &view(step)).await;
        }
        let asked_all = model.asked();
        let of_it: Vec<_> = asked_all
            .iter()
            .skip(before - 1)
            .filter(|ask| json!(ask.messages).to_string().contains(line))
            .take(steps)
            .collect();
        assert_eq!(of_it.len(), steps, "{asked}");
        for (step, ask) in of_it.into_iter().enumerate() {
            let text = json!(ask.messages).to_string();
            let fact =
                format!("{line}\\\" (the timer or reminder they had set: they have been told now)");
            assert!(text.contains(asked) && text.contains(&fact), "{text}");
            println!(
                "TOLD {}",
                json!({"case": n + 1, "step": step + 1, "topic": asked, "thing": thing, "messages": &ask.messages[1..]})
            );
        }
    }
}

/// Cut short, nobody can say that they had it; and any other line of the lamp's is told as before.
#[tokio::test]
async fn only_a_reminder_that_sounded_to_its_end_has_been_told() {
    for (cut, due, told) in [
        (false, true, true),
        (true, true, false),
        (false, false, false),
    ] {
        let model = Scripted::new(vec![Turn::says(&["thought: listen\nactions: none"])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let fresh = Fresh {
            said: vec![Said {
                answers: None,
                at_us: S,
                text: "Time to feed the cat!".into(),
                cut,
                heard: None,
                ask: None,
                own: true,
                due,
            }],
            ..Fresh::default()
        };
        stream.poll(2 * S, &awake(), fresh);
        until_said(&mut stream, 3 * S, &awake()).await;
        assert_eq!(
            model.asked()[0].words.contains("they have been told now"),
            told,
            "{cut} {due}"
        );
        // Nobody owes a reminder an answer.
        let owed = "nobody has answered yet";
        assert_eq!(model.asked()[0].words.contains(owed), !due, "{cut} {due}");
    }
}

/// It sounded to an empty room: nobody has been told. When they come back it may still say that the oven rang.
#[tokio::test]
async fn a_reminder_nobody_was_there_for_has_told_nobody() {
    let model = Scripted::new(vec![Turn::says(&["thought: listen\nactions: none"])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let world = json!({"people_in_view": 0, "here": {"someone": false}, "signals": {}});
    let view = crate::stream::view(Some(&world), Some(true));
    let fresh = Fresh {
        said: vec![Said {
            answers: None,
            at_us: S,
            text: "Time to turn off the oven!".into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: true,
        }],
        ..Fresh::default()
    };
    stream.poll(2 * S, &view, fresh);
    until_said(&mut stream, 3 * S, &view).await;
    let asked = &model.asked()[0].words;
    assert!(asked.contains("the oven!"), "{asked}");
    assert!(!asked.contains("they have been told now"), "{asked}");
}

/// A wake-up call has the mark of a reminder on the lamp (`speak/src/door.rs`: whatever rings). A sleeper hasn't had it.
#[tokio::test]
async fn a_wake_up_call_nobody_answered_has_told_nobody() {
    let model = Scripted::new(vec![Turn::says(&["thought: listen\nactions: none"]); 9]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    // Once, and then once more.
    for (n, words) in ["Seven o'clock. Time to get up!", "Hey, it's past seven!"]
        .into_iter()
        .enumerate()
    {
        let at_us = (1 + 60 * n as u64) * S;
        let world = json!({"people_in_view": 1, "here": {"someone": true},
            "signals": {"rang": {"at_us": at_us, "due_unix_ms": 1_798_354_800_000_i64}}});
        let mut view = crate::stream::view(Some(&world), Some(true));
        view.scheduled_call(&pai_local_time::LocalTime::Offset(0));
        let fresh = Fresh {
            said: vec![Said {
                answers: None,
                at_us,
                text: words.into(),
                cut: false,
                heard: None,
                ask: None,
                own: true,
                due: true,
            }],
            ..Fresh::default()
        };
        stream.poll(at_us + S, &view, fresh);
        // The step under way ends, and the next one is told.
        for later in 2..4 {
            until_said(&mut stream, at_us + later * S, &view).await;
        }
        let asked = json!(model.asked().last().unwrap().messages[1..]).to_string();
        assert!(asked.contains(words), "{asked}");
        assert!(!asked.contains("they have been told now"), "{asked}");
        assert!(asked.contains("nobody has answered yet"), "{asked}");
    }
}

/// A step has chosen to call them once more. Until that call sounds they are as asleep as before.
#[tokio::test]
async fn a_sleeper_about_to_be_called_again_has_not_been_told() {
    let again = Turn::says(&["thought: call again\nactions:\n- talk: wake_again"]);
    let wait = Turn::says(&["thought: listen\nactions: none"]);
    let model = Scripted::new(vec![again, wait.clone(), wait.clone(), wait]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let world = json!({"people_in_view": 0, "here": {"someone": true},
        "signals": {"rang": {"at_us": S, "due_unix_ms": 1_798_354_800_000_i64}}});
    let mut view = crate::stream::view(Some(&world), Some(true));
    view.scheduled_call(&pai_local_time::LocalTime::Offset(0));
    let fresh = Fresh {
        said: vec![Said {
            answers: None,
            at_us: S,
            text: "Seven o'clock. Time to get up!".into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: true,
        }],
        ..Fresh::default()
    };
    stream.poll(2 * S, &view, fresh);
    for later in 3..6 {
        until_said(&mut stream, later * S, &view).await;
    }
    for ask in &model.asked()[1..3] {
        let asked = json!(ask.messages[1..]).to_string();
        assert!(asked.contains("Time to get up!"), "{asked}");
        assert!(!asked.contains("they have been told now"), "{asked}");
        assert!(asked.contains("nobody has answered yet"), "{asked}");
    }
}

/// Its own remark is written as it begins, so its line never says that it was cut: how much of it was heard comes later. Heard to its end it was said whole, whatever ended it.
#[tokio::test]
async fn a_remark_of_its_own_that_was_cut_is_told_as_cut() {
    let words = "Oh, and my disk is nearly full.";
    let all = words.chars().filter(|c| !c.is_whitespace()).count() as u32;
    for (heard, told) in [
        (
            Some(8),
            "you said: \"Oh, and my\" (cut short, and they did not hear: \"disk is nearly full.\")",
        ),
        (
            Some(0),
            "you had just begun to say: \"Oh, and my disk is nearly full.\" (cut short, and they heard almost none of it)",
        ),
        (Some(all), "you said: \"Oh, and my disk is nearly full.\"\n"),
        (None, "you said: \"Oh, and my disk is nearly full.\"\n"),
    ] {
        let model = Scripted::new(vec![Turn::says(&["thought: listen\nactions: none"]); 3]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let fresh = Fresh {
            said: vec![Said {
                answers: None,
                at_us: S,
                text: words.into(),
                cut: false,
                heard: None,
                ask: Some("7-0".into()),
                own: true,
                due: false,
            }],
            cut: heard
                .into_iter()
                .map(|heard| ("7-0".into(), heard))
                .collect(),
            ..Fresh::default()
        };
        stream.poll(2 * S, &awake(), fresh);
        until_said(&mut stream, 3 * S, &awake()).await;
        let asked = &model.asked()[0].words;
        assert!(asked.contains(told), "{heard:?}: {asked}");
    }
}
