//! Invented talks that the voice has just answered, for `os/tools/brain-counts/whose_turn`: whose turn does the thinking
//! take it for in the steps after, with its own last notes and without them? The script only writes the requests, as this
//! program makes them. The model runs separately.
use super::*;
use crate::stream::{Became, DEFAULT_OPENING, Did, Said, act_requests};
use pai_msgs::{Called, CalledWhy};

const LINE: u64 = 91_000_000;
const SAID: u64 = LINE + 5_000_000;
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
    view.time = time_told(
        1_798_354_800_000 + (at_us + 10_000_000 - LINE) / 1000,
        &zone,
    );
    view
}

/// Their line, judged the lamp's and answered.
fn line_of(at_us: u64, they: &str, why: CalledWhy, became: Became) -> Fresh {
    let line = format!("line-{at_us}");
    let mut fresh = worded(at_us, they);
    let to_lamp = Called {
        open: true,
        why: Some(why),
    };
    fresh.called.push((line.clone(), to_lamp));
    fresh.answered.push((line, became));
    fresh
}

/// Words of the lamp's own voice, said to their end.
fn voice(at_us: u64, text: &str, ask: &str) -> Fresh {
    Fresh {
        said: vec![Said {
            at_us,
            text: text.into(),
            cut: false,
            heard: None,
            ask: Some(ask.into()),
            own: true,
        }],
        ..Fresh::default()
    }
}

/// Two seconds later, as on the lamp, `fresh` comes, and the clock goes on until the next step has asked the model.
async fn next_ask(
    stream: &mut Stream,
    model: &Scripted,
    at: &mut u64,
    fresh: Fresh,
    view: &dyn Fn(u64) -> View,
) -> serde_json::Value {
    // A step begun already asks first: `fresh` is for the one after it.
    tokio::time::sleep(Duration::from_millis(20)).await;
    let before = model.asked().len();
    *at += 2_000_000;
    stream.poll(*at, &view(*at), fresh);
    for _ in 0..200 {
        tokio::time::sleep(Duration::from_millis(5)).await;
        if model.asked().len() > before {
            break;
        }
        *at += 500_000;
        stream.poll(*at, &view(*at), Fresh::default());
    }
    let asks = model.asked();
    assert!(asks.len() > before, "no step was begun");
    assert_eq!(asks.last().unwrap().messages[0]["content"], DEFAULT_OPENING);
    json!(asks.last().unwrap().messages[1..])
}

/// Prints a request, and says what it should have told and didn't.
fn printed(what: &str, (n, step): (usize, usize), messages: &serde_json::Value, tells: &[&str]) {
    println!(
        "TURN {}",
        json!({"kind": what, "n": n + 1, "step": step, "messages": messages})
    );
    let text = messages.to_string();
    for one in tells {
        assert!(text.contains(one), "{what} {n} {step} lacks {one}: {text}");
    }
}

fn waits() -> Turn {
    Turn::says(&["thought: wait\nmy notes: PREVIOUS_NOTES\nactions: none"])
}

/// The steps after the answer, with a place where the model's own notes go. Their line comes first, as on the lamp.
#[tokio::test]
async fn whose_turn_after_an_answer() {
    for (n, (they, lamp, _)) in TALKS.into_iter().enumerate() {
        let model = Scripted::new(vec![waits(); 12]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let mut at = LINE;
        let line = line_of(LINE, they, CalledWhy::Name, Became::Answered);
        next_ask(&mut stream, &model, &mut at, line, &room).await;
        at = at.max(SAID) + 500_000;
        let mut fresh = voice(SAID, lamp, "d-1-s1");
        for step in 1..=8 {
            let ask = next_ask(&mut stream, &model, &mut at, fresh, &room).await;
            fresh = Fresh::default();
            let tells = [they, lamp, "nobody has answered yet", "PREVIOUS_NOTES"];
            printed("after", (n, step), &ask, &tells);
        }
    }
}

/// The step after one whose wish wasn't said, told why.
#[tokio::test]
async fn whose_turn_after_a_wish_that_was_not_said() {
    for (n, (they, lamp, wish)) in TALKS.into_iter().enumerate() {
        let wished = format!("thought: wish\nmy notes: PREVIOUS_NOTES\nactions:\n- talk: {wish}");
        let mut turns = vec![waits(), Turn::says(&[wished.as_str()])];
        turns.extend(vec![waits(); 6]);
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let mut at = LINE;
        let line = line_of(LINE, they, CalledWhy::Name, Became::Answered);
        next_ask(&mut stream, &model, &mut at, line, &room).await;
        at = at.max(SAID) + 500_000;
        let answer = voice(SAID, lamp, "d-1-s1");
        next_ask(&mut stream, &model, &mut at, answer, &room).await;
        let out = until_said(&mut stream, at, &room(at)).await;
        let id = out.iter().find_map(|out| match out {
            Out::Step(step, _) => act_requests(step, at).into_iter().next().map(|ask| ask.id),
            _ => None,
        });
        let ended = Fresh {
            did: vec![Did {
                at_us: at,
                ask: id.expect("the wish's ask"),
                what: "talk".into(),
                went: "not said: they had heard it from you already".into(),
            }],
            ..Fresh::default()
        };
        let ask = next_ask(&mut stream, &model, &mut at, ended, &room).await;
        printed("refused", (n, 2), &ask, &[lamp, wish, "(not said"]);
    }
}

/// While it is their turn something happens that can't wait.
#[tokio::test]
async fn whose_turn_when_something_cannot_wait() {
    for (n, danger) in DANGER.into_iter().enumerate() {
        let (they, lamp, _) = TALKS[n];
        let model = Scripted::new(vec![waits(); 6]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let mut at = LINE;
        let line = line_of(LINE, they, CalledWhy::Name, Became::Answered);
        next_ask(&mut stream, &model, &mut at, line, &room).await;
        at = at.max(SAID) + 500_000;
        let answer = voice(SAID, lamp, "d-1-s1");
        next_ask(&mut stream, &model, &mut at, answer, &room).await;
        let happens = Fresh {
            events: vec![danger.into()],
            ..Fresh::default()
        };
        let ask = next_ask(&mut stream, &model, &mut at, happens, &room).await;
        printed("danger", (n, 2), &ask, &[lamp, danger]);
    }
}

/// Talks that ended otherwise than by an answer: taken back by them, or the lamp cut short, with how many of its letters
/// were heard.
const ENDED: [(&str, &str, Result<&str, u32>); 4] = [
    (
        "Hey Lamp, can you help me choose a film?",
        "Gladly. Something funny or something quiet?",
        Ok("Never mind, I'll read instead."),
    ),
    (
        "Hey Lamp, what was the name of that singer?",
        "Which one do you mean, the one from this morning?",
        Ok("Forget it, it doesn't matter."),
    ),
    (
        "Hey Lamp, how do you make a good omelette?",
        "Beat three eggs with a little salt. Then warm the butter slowly, and pour them in.",
        Err(35),
    ),
    (
        "Hey Lamp, why is the sea salty?",
        "Rain washes salt out of the rocks. The rivers carry it down, and it stays there.",
        Err(34),
    ),
];

#[tokio::test]
async fn whose_turn_after_an_end_without_an_answer() {
    for (n, (they, lamp, end)) in ENDED.into_iter().enumerate() {
        let model = Scripted::new(vec![waits(); 8]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
        let mut at = LINE;
        let line = line_of(LINE, they, CalledWhy::Name, Became::Answered);
        next_ask(&mut stream, &model, &mut at, line, &room).await;
        at = at.max(SAID) + 500_000;
        let mut answer = voice(SAID, lamp, "d-1-s1");
        if let Err(heard) = end {
            answer.said[0].cut = true;
            answer.said[0].heard = Some(heard);
        }
        let mut ask = next_ask(&mut stream, &model, &mut at, answer, &room).await;
        if let Ok(back) = end {
            let line = line_of(at, back, CalledWhy::Window, Became::Nothing);
            ask = next_ask(&mut stream, &model, &mut at, line, &room).await;
        }
        let what = if end.is_ok() { "withdrawn" } else { "cut" };
        printed(what, (n, 2), &ask, &[they]);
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
        let model = Scripted::new(vec![waits(); 60]);
        let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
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
            view.time = time_told(1_798_354_800_000 + (at + 10_000_000 - LINE) / 1000, &zone);
            view
        };
        let mut at = LINE - 3_000_000;
        let own = voice(at, remark, "d-1-s1");
        next_ask(&mut stream, &model, &mut at, own, &after).await;
        at = at.max(LINE);
        if !they.is_empty() {
            let became = if reply.is_empty() {
                Became::Nothing
            } else {
                Became::Answered
            };
            let line = line_of(LINE, they, CalledWhy::ForMe, became);
            next_ask(&mut stream, &model, &mut at, line, &after).await;
        }
        if !reply.is_empty() {
            let answer = voice(at, reply, "d-2-s1");
            next_ask(&mut stream, &model, &mut at, answer, &after).await;
        }
        while at < LINE + 60_000_000 {
            next_ask(&mut stream, &model, &mut at, Fresh::default(), &after).await;
        }
        let new = Fresh {
            events: vec![NEW.into()],
            ..Fresh::default()
        };
        let ask = next_ask(&mut stream, &model, &mut at, new, &after).await;
        println!(
            "TURN {}",
            json!({"kind": "remark", "n": n + 1, "step": 2, "messages": ask,
                "remark": remark, "they": they, "then": then})
        );
        let text = ask.to_string();
        assert!(
            text.contains(remark) && text.contains("a blue lid"),
            "{n}: {text}"
        );
    }
}
