//! Moments of somebody at a desk, for the count of what a light was for (`tools/brain-counts/light-for`). This only
//! writes down what the real program sends; `count.py` asks the model.
use super::*;
use crate::stream::DEFAULT_OPENING;

const S: u64 = 1_000_000;
const MINUTE: u64 = 60 * S;
const NOW: u64 = 7_200 * S;

/// How the desk is in a moment.
struct Desk {
    story: &'static str,
    /// What they were last seen at, and how long ago.
    work: &'static str,
    ago_s: u64,
    dark: bool,
    /// The lamp lit it itself.
    lit: bool,
    /// They look at the lamp.
    looks: bool,
    said: Option<&'static str>,
}

const SAID: [&str; 10] = [
    "I didn't get the job.",
    "My dog is very sick.",
    "Guess what, we're having a baby!",
    "Why did the penguin cross the road? To go with the floe!",
    "I passed my exam!",
    "I had such a long day.",
    "My sister isn't talking to me any more.",
    "You are lovely company, you know.",
    "I broke my grandmother's cup.",
    "We won the match, five to four!",
];

#[tokio::test]
async fn the_moments_of_what_a_light_was_for() {
    for n in 0..10_u64 {
        let desk = Desk {
            story: "",
            work: ["reading", "writing"][n as usize % 2],
            ago_s: 1 + n % 3,
            dark: true,
            lit: false,
            looks: false,
            said: None,
        };
        for desk in [
            Desk {
                story: "dark",
                ..desk
            },
            Desk {
                story: "goes_on",
                lit: true,
                ..desk
            },
            Desk {
                story: "looks_up",
                lit: true,
                looks: true,
                ago_s: 4 + n % 5,
                ..desk
            },
            Desk {
                story: "over",
                lit: true,
                work: ["computer", "phone"][n as usize % 2],
                ..desk
            },
            Desk {
                story: "good_light",
                dark: false,
                ..desk
            },
            Desk {
                story: "feeling",
                dark: false,
                work: "computer",
                ago_s: 40 + n,
                looks: true,
                said: Some(SAID[n as usize]),
                ..desk
            },
        ] {
            let since = |minutes: u64| NOW - (minutes + n) * MINUTE;
            let light = if desk.lit {
                json!({"on": true, "colour": "warm", "level": 3, "whose": "lamp", "since_us": since(3), "drawn": true})
            } else {
                json!({"on": true, "colour": "warm", "level": 1, "whose": "person", "since_us": since(50), "drawn": true})
            };
            let world = json!({
                "people_in_view": 1,
                "people": [{"track": "f1", "near": true, "facing": desk.looks}],
                "self": {"light": light},
                "seen": {"light": {"dark": desk.dark, "since_us": since(4), "before_us": since(100)}},
                "signals": {"desk": {
                    "state": "at_desk", "since_us": since(40), "sitting_since_us": since(40),
                    "seen_more": {"work": {
                        "what": desk.work, "last_us": NOW - desk.ago_s * S,
                        "for_s": if desk.story == "over" { 30 } else { 60 * (5 + n) },
                    }},
                }},
            });
            let mut view = crate::stream::view(Some(&world), Some(true));
            view.time = time_told(
                1_798_390_800_000 + n * 1_260_000,
                &pai_local_time::LocalTime::Offset(0),
            );
            let fresh = desk
                .said
                .map_or_else(Fresh::default, |said| worded(NOW - S, said));
            let model = Scripted::new(vec![Turn::says(&["thought: wait\nactions: none"])]);
            let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
            stream.poll(NOW, &view, fresh);
            let out = until_said(&mut stream, NOW, &view).await;
            assert!(matches!(out.as_slice(), [Out::Step(..)]), "{out:?}");
            let ask = &model.asked()[0];
            let text = json!(ask.messages).to_string();
            let own = if desk.lit {
                "the light you asked for"
            } else {
                "the person's own light"
            };
            assert!(text.contains(own), "{text}");
            assert!(
                text.contains(if desk.dark { "dark" } else { "light" }),
                "{text}"
            );
            println!(
                "FOR {}",
                json!({"story": desk.story, "n": n + 1, "messages": &ask.messages[1..]})
            );
        }
    }
}
