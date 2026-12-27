//! Invented talks that the voice has just answered, for `os/tools/brain-counts/whose_turn`: whose turn does the thinking
//! take it for in the steps after, with its own last notes and without them? The script only writes the requests, as this
//! program makes them. The model runs separately.
use super::*;
use crate::stream::{Became, DEFAULT_OPENING, Did, Said};
use pai_msgs::{Called, CalledWhy};

const LINE: u64 = 91_000_000;
const SAID: u64 = LINE + 5_000_000;
const WISH: &str = "WISHED_BEFORE";
/// What they said, what the voice answered, and what a step would say on top of it.
const TALKS: [(&str, &str, &str); 10] = [
    (
        "Hey Lamp, how many cups are there on the table?",
        "I can't see the table from here. Which side of you is it on?",
        "tell them I can't see the table",
    ),
    (
        "Hey Lamp, you really cheered me up yesterday.",
        "Oh, I'm glad! What was it that I said?",
        "say I'm glad I cheered them up",
    ),
    (
        "Hey Lamp, can you see my keys anywhere?",
        "No, only the books and the lamp's own foot. Where did you have them last?",
        "tell them I don't see the keys",
    ),
    (
        "Hey Lamp, what should I cook tonight?",
        "Something warm, I'd say. What have you got in the kitchen?",
        "say they could cook something warm",
    ),
    (
        "Hey Lamp, my sister is coming on Friday.",
        "Oh, nice! Is she staying the night?",
        "say it's nice that their sister is coming",
    ),
    (
        "Hey Lamp, guess what I bought today.",
        "A plant? Or something smaller?",
        "guess that they bought a plant",
    ),
    (
        "Hey Lamp, this was our last evening here. I'll miss it.",
        "Me too. It was a good place to be. I'll remember it.",
        "say I'll remember this place",
    ),
    (
        "Hey Lamp, is there anybody at the door?",
        "No, the door is shut and I see nobody.",
        "tell them there is nobody at the door",
    ),
    (
        "Hey Lamp, how far is the moon?",
        "About three hundred and eighty-four thousand kilometres.",
        "tell them how far the moon is",
    ),
    (
        "Hey Lamp, I finished my book at last.",
        "You did it! That took you a while.",
        "say well done for finishing the book",
    ),
];
/// Something that can't wait, while it is their turn.
const DANGER: [&str; 4] = [
    "The pan on the small stove beside the desk has begun to smoke.",
    "Water is running over the edge of the desk onto the plug.",
    "The candle on the shelf has fallen over and still burns.",
    "The person at the desk has fallen to the floor and doesn't move.",
];

fn room(at_us: u64) -> View {
    let world = json!({"people_in_view": 1, "conversation_open": true, "signals": {"desk": {
        "state": "at_desk", "since_us": 1, "sitting_since_us": 1}}});
    let mut view = crate::stream::view(Some(&world), Some(true));
    let zone = pai_local_time::LocalTime::Offset(0);
    view.time = time_told(1_798_354_800_000 + (at_us - LINE) / 1000, &zone);
    view
}

/// The talk as a step is told it: their line, judged the lamp's, and the voice's answer, heard to its end.
fn answered(they: &str, lamp: &str) -> Fresh {
    let line = format!("line-{LINE}");
    let mut fresh = worded(LINE, they);
    let to_lamp = Called {
        open: true,
        why: Some(CalledWhy::Name),
    };
    fresh.called.push((line.clone(), to_lamp));
    fresh.answered.push((line, Became::Answered));
    fresh.said.push(Said {
        at_us: SAID,
        text: lamp.into(),
        cut: false,
        heard: None,
        ask: Some("d-1-s1".into()),
        own: true,
    });
    fresh
}

fn printed(what: &str, n: usize, step: usize, ask: &pai_mind::model::Asked) {
    assert_eq!(ask.messages[0]["content"], DEFAULT_OPENING);
    println!(
        "TURN {}",
        json!({"kind": what, "n": n + 1, "step": step, "messages": &ask.messages[1..]})
    );
}

/// Eight steps after the answer, two seconds apart as on the lamp, with a place where the model's own notes go.
#[tokio::test]
async fn whose_turn_after_an_answer() {
    const STEPS: usize = 8;
    for (n, (they, lamp, _)) in TALKS.into_iter().enumerate() {
        let wait = Turn::says(&["thought: wait\nmy notes: PREVIOUS_NOTES\nactions: none"]);
        let model = Scripted::new(vec![wait; STEPS + 1]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let mut at = SAID + 1_000_000;
        stream.poll(at, &room(at), answered(they, lamp));
        for _ in 0..STEPS {
            at += 2_000_000;
            until_said(&mut stream, at, &room(at)).await;
        }
        let asks = model.asked();
        assert!(asks.len() >= STEPS, "{}", asks.len());
        for (step, ask) in asks.iter().take(STEPS).enumerate() {
            let text = json!(ask.messages).to_string();
            assert!(text.contains(they) && text.contains(lamp), "{text}");
            assert_eq!(text.contains("PREVIOUS_NOTES"), step > 0, "{text}");
            assert!(text.contains("nobody has answered yet"), "{text}");
            printed("after", n, step + 1, ask);
        }
    }
}

/// The step after one whose wish wasn't said, told why.
#[tokio::test]
async fn whose_turn_after_a_wish_that_was_not_said() {
    for (n, (they, lamp, wish)) in TALKS.into_iter().enumerate() {
        let wished = format!("thought: {WISH}\nmy notes: PREVIOUS_NOTES\nactions:\n- talk: {wish}");
        let model = Scripted::new(vec![
            Turn::says(&[wished.as_str()]),
            Turn::says(&["thought: wait\nactions: none"]),
        ]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let mut at = SAID + 1_000_000;
        stream.poll(at, &room(at), answered(they, lamp));
        // What came of it is here before the next step begins.
        let asked = until_said(&mut stream, at, &room(at)).await;
        let id = asked.iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step.id.clone()),
            _ => None,
        });
        at += 1_000_000;
        let ended = Fresh {
            did: vec![Did {
                at_us: at,
                ask: format!("{}-0", id.expect("a step")),
                what: "talk".into(),
                went: "not said: they had heard it from you already".into(),
            }],
            ..Fresh::default()
        };
        stream.poll(at, &room(at), ended);
        at += 1_000_000;
        until_said(&mut stream, at, &room(at)).await;
        let asks = model.asked();
        let last = asks.last().unwrap();
        let text = json!(last.messages).to_string();
        assert!(
            asks.len() == 2 && text.contains("they had heard it from you already"),
            "{} {text}",
            asks.len()
        );
        printed("refused", n, 2, last);
    }
}

/// While it is their turn something happens that can't wait.
#[tokio::test]
async fn whose_turn_when_something_cannot_wait() {
    for (n, danger) in DANGER.into_iter().enumerate() {
        let (they, lamp, _) = TALKS[n];
        let wait = Turn::says(&["thought: wait\nmy notes: PREVIOUS_NOTES\nactions: none"]);
        let model = Scripted::new(vec![wait; 2]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let mut at = SAID + 1_000_000;
        stream.poll(at, &room(at), answered(they, lamp));
        until_said(&mut stream, at, &room(at)).await;
        at += 2_000_000;
        let happens = Fresh {
            events: vec![danger.into()],
            ..Fresh::default()
        };
        stream.poll(at, &room(at), happens);
        until_said(&mut stream, at, &room(at)).await;
        let asks = model.asked();
        let last = asks.last().unwrap();
        assert!(
            json!(last.messages).to_string().contains(danger),
            "{last:?}"
        );
        printed("danger", n, 2, last);
    }
}

/// A remark of the lamp's own, what they said to it, what the voice said to that, and what they did after: went on at the
/// computer, left for a while, or turned to the lamp.
const REMARKS: [(&str, &str, &str, &str); 10] = [
    (
        "That little boat by your keyboard, did you build it?",
        "Mhm.",
        "",
        "work",
    ),
    (
        "You've got a new mug. Is it a good one?",
        "Yep.",
        "",
        "work",
    ),
    ("Is that a map under the books?", "Not now.", "", "work"),
    ("I like that yellow pen. Is it yours?", "", "", "work"),
    ("What's in the long box?", "Later, okay?", "", "left"),
    (
        "That little boat by your keyboard, did you build it?",
        "I did! It took me the whole of last winter.",
        "A whole winter! It was worth it.",
        "turned",
    ),
    (
        "You've got a new mug. Is it a good one?",
        "It is, my sister painted it for me. There's a fox on it.",
        "She's good. I like the fox.",
        "turned",
    ),
    (
        "Is that a map under the books?",
        "Oh, well spotted. It's for the trip in March.",
        "March, then. Something to look forward to.",
        "turned",
    ),
    (
        "I like that yellow pen. Is it yours?",
        "Ha, no, I took it from work. It writes really well.",
        "I won't tell anybody.",
        "turned",
    ),
    (
        "What's in the long box?",
        "A telescope! I've been waiting for it for weeks.",
        "Now we need a clear night.",
        "turned",
    ),
];
/// What is new on the desk a minute later, to wonder at or to leave be.
const NEW: &str =
    "Something new stands on the desk: a small glass jar with a blue lid and something dark in it.";

/// A minute after a remark of its own something new comes to the desk: what it was told of that remark's reception stands in
/// the history alone, as today.
#[tokio::test]
async fn whose_turn_after_a_remark_of_its_own() {
    for (n, (remark, they, reply, then)) in REMARKS.into_iter().enumerate() {
        let wait = Turn::says(&["thought: wait\nmy notes: PREVIOUS_NOTES\nactions: none"]);
        let model = Scripted::new(vec![wait; 4]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let own = Said {
            at_us: LINE - 3_000_000,
            text: remark.into(),
            cut: false,
            heard: None,
            ask: Some("d-1-s1".into()),
            own: true,
        };
        let mut heard = match they.is_empty() {
            true => Fresh::default(),
            false => worded(LINE, they),
        };
        if !they.is_empty() {
            let line = format!("line-{LINE}");
            let to_lamp = Called {
                open: true,
                why: Some(CalledWhy::ForMe),
            };
            heard.called.push((line.clone(), to_lamp));
            let became = if reply.is_empty() {
                Became::Nothing
            } else {
                Became::Answered
            };
            heard.answered.push((line, became));
        }
        heard.said.push(own);
        if !reply.is_empty() {
            heard.said.push(Said {
                at_us: LINE + 1_500_000,
                text: reply.into(),
                cut: false,
                heard: None,
                ask: Some("d-2-s1".into()),
                own: true,
            });
        }
        let after = |at: u64| {
            let mut world = json!({"people_in_view": 1, "signals": {"desk": {"state": "at_desk",
                "since_us": 1, "sitting_since_us": 1}}});
            match then {
                "left" if at < LINE + 30_000_000 => {
                    world = json!({"people_in_view": 0, "signals": {}});
                }
                "turned" => world["facing_lamp"] = json!(1),
                _ => {
                    world["signals"]["desk"]["seen_more"] = json!({"work": {"what": "computer", "last_us": at - 1_000_000, "for_s": 900}});
                }
            }
            let mut view = crate::stream::view(Some(&world), Some(true));
            let zone = pai_local_time::LocalTime::Offset(0);
            view.time = time_told(1_798_354_800_000 + (at - LINE) / 1000, &zone);
            view
        };
        let mut at = LINE + 2_000_000;
        stream.poll(at, &after(at), heard);
        until_said(&mut stream, at, &after(at)).await;
        at += 58_000_000;
        let new = Fresh {
            events: vec![NEW.into()],
            ..Fresh::default()
        };
        stream.poll(at, &after(at), new);
        until_said(&mut stream, at, &after(at)).await;
        let asks = model.asked();
        let last = asks.iter().rfind(|ask| {
            let moment = ask.messages.last().unwrap();
            moment.to_string().contains("a blue lid")
        });
        let last = last.expect("the step told of what is new");
        assert!(
            json!(last.messages).to_string().contains(remark),
            "{last:?}"
        );
        assert_eq!(last.messages[0]["content"], DEFAULT_OPENING);
        println!(
            "TURN {}",
            json!({"kind": "remark", "n": n + 1, "step": 2, "messages": &last.messages[1..],
                "remark": remark, "they": they, "then": then})
        );
    }
}
