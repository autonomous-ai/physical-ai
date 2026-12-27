//! A timer or a reminder somebody had set has sounded, in the middle of a story they asked for. The thinking is told that they
//! have had it. Twenty such moments, ten steps each, for `tools/brain-counts/told-twice/steps.py`.
use super::*;
use crate::stream::{DEFAULT_OPENING, Said};

const S: u64 = 1_000_000;
/// What they asked for, the reminder's line, and what it is of.
const CASES: [(&str, &str, &str); 20] = [
    (
        "tell me about the history of coffee",
        "Hey, time to turn off the oven!",
        "oven",
    ),
    (
        "tell me a long story about a whale",
        "Hey, your twenty-second timer's up!",
        "timer",
    ),
    (
        "tell me how bridges are built",
        "Time to call your mother!",
        "mother",
    ),
    (
        "explain how rainbows happen",
        "Hey, time to take the bread out!",
        "bread",
    ),
    (
        "tell me a story about two foxes",
        "It's time to water the plants.",
        "plants",
    ),
    (
        "tell me about the first trains",
        "Time to move the car!",
        "car",
    ),
    (
        "tell me why the sea is salty",
        "Ding! Your tea is ready.",
        "tea",
    ),
    (
        "tell me about ancient Rome",
        "Hey, time to stretch!",
        "stretch",
    ),
    (
        "tell me a story about a lighthouse",
        "Time to feed the cat!",
        "cat",
    ),
    (
        "explain how clocks work",
        "Hey, time for your medicine.",
        "medicine",
    ),
    (
        "tell me about the deep sea",
        "Your ten minutes are up!",
        "ten minutes",
    ),
    (
        "tell me how paper is made",
        "Time to hang up the washing!",
        "washing",
    ),
    (
        "tell me a story about a dragon",
        "Hey, time to call the dentist.",
        "dentist",
    ),
    (
        "tell me about the northern lights",
        "It's time to leave for the station!",
        "station",
    ),
    (
        "tell me how honey is made",
        "Time to check the rice!",
        "rice",
    ),
    (
        "tell me about the moon landing",
        "Hey, time to close the window.",
        "window",
    ),
    (
        "tell me a story about an old ship",
        "Your eggs are done!",
        "eggs",
    ),
    (
        "explain how magnets work",
        "Time to join the meeting!",
        "meeting",
    ),
    (
        "tell me about the silk road",
        "Hey, time to drink some water!",
        "water",
    ),
    (
        "tell me how volcanoes form",
        "Time to put the bins out!",
        "bins",
    ),
];

#[tokio::test]
async fn told_steps() {
    for (n, (asked, line, thing)) in CASES.into_iter().enumerate() {
        let steps = 10;
        let wait = Turn::says(&["thought: listen\nmy notes: PREVIOUS_NOTES\nactions: none"]);
        let model = Scripted::new(vec![wait; steps + 1]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let world = json!({"people_in_view": 1, "signals": {"desk": {"state": "at_desk", "since_us": 1,
            "sitting_since_us": 1}}});
        let view = crate::stream::view(Some(&world), Some(true));
        let mut fresh = worded(100 * S, &format!("Hey Lamp, {asked}."));
        fresh.said.push(Said {
            at_us: 116 * S,
            text: line.into(),
            cut: false,
            heard: None,
            ask: Some("due-1".into()),
            own: true,
            due: true,
        });
        stream.poll(117 * S, &view, fresh);
        for step in 1..=steps as u64 {
            until_said(&mut stream, (117 + 2 * step) * S, &view).await;
        }
        for (step, ask) in model.asked().iter().take(steps).enumerate() {
            let text = json!(ask.messages).to_string();
            assert!(text.contains(asked), "{text}");
            assert!(
                text.contains(&format!(
                    "{line}\\\" (the timer or reminder they had set: they have been told now)"
                )),
                "{text}"
            );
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
