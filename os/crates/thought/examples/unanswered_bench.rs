//! What a step is asked when the lamp has spoken several times and nobody answered it, a JSON line a
//! scene, for the bench on the real model. It asks no model itself. The words are made up.
use pai_mind::for_me::{Before, Turned, Who, ask_of};
use pai_mind::model::{Scripted, Turn};
use pai_thought::stream::{DEFAULT_OPENING, Fresh, Heard, Said, Stream, View};
use serde_json::json;
use std::time::Duration;

const S: u64 = 1_000_000;

fn record(seeing: &str, thought: &str, talk: Option<&str>) -> String {
    let (choice, acts) = match talk {
        Some(talk) => ("a kid would ask", format!("\n- talk: {talk}")),
        None => ("no action", " none".to_owned()),
    };
    format!(
        "seeing: {seeing}\nlistening: nothing\nthe people: him, busy\nthe mood: calm\nawareness: the quiet desk\n\
         thought: {thought}\nattending: person, him\nhabits: nothing\naction selection: {choice}\nlearning: nothing\n\
         my notes: {thought}\nactions:{acts}"
    )
}

/// What came before a step, how long before now it began, in s, and what it then wrote.
struct Step {
    ago: u64,
    /// Words in the room, to somebody else.
    room: Option<&'static str>,
    /// The lamp's own words, said since the step before.
    said: Option<&'static str>,
    wrote: (&'static str, &'static str, Option<&'static str>),
}

const fn step(
    ago: u64,
    room: Option<&'static str>,
    said: Option<&'static str>,
    wrote: (&'static str, &'static str, Option<&'static str>),
) -> Step {
    Step { ago, room, said, wrote }
}

const STEPS: [Step; 10] = [
    step(900, None, None, ("him sitting down", "he is back", None)),
    step(720, None, None, ("him typing", "what is he working on", Some("ask what he is working on"))),
    step(700, None, Some("What are you working on?"), ("him typing", "what is he working on", None)),
    step(600, Some("Yes, I'll send it by Friday."), None, ("him on a call", "who is he talking to", None)),
    step(480, None, None, ("a cup beside him", "is his coffee still warm", Some("ask if his coffee is still warm"))),
    step(460, None, Some("Is your coffee still warm?"), ("him typing", "is his coffee still warm", None)),
    step(360, Some("No, the other file, the blue one."), None, ("him on a call", "which file is it", None)),
    step(240, None, None, ("him typing", "what is he writing", Some("ask what he is writing"))),
    step(220, None, Some("What are you writing there?"), ("him typing", "what is he writing", None)),
    step(100, None, None, ("him typing", "what is he writing", None)),
];

/// Lines said on the phone, and last one said to the lamp.
const LINES: [(&str, &str); 4] = [
    ("two", "Okay, see you at two."),
    ("sent", "No, I sent it to her yesterday."),
    ("call", "Right, can you call me back after lunch?"),
    ("lamp", "Can you make your light a bit softer?"),
];

/// The step asked now, with `words` just heard: judged for the lamp or not, or not judged yet.
async fn now(name: &str, words: &str, verdict: Option<bool>) {
    let at = 5_000 * S;
    let turns = STEPS.iter().map(|s| record(s.wrote.0, s.wrote.1, s.wrote.2));
    let turns: Vec<String> = turns.chain([record("him typing", "nothing", None)]).collect();
    let model = Scripted::new(turns.iter().map(|said| Turn::says(&[said.as_str()])).collect());
    let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.to_owned());
    let last = [Step { ago: 0, room: None, said: None, wrote: ("", "", None) }];
    for (n, step) in STEPS.iter().chain(&last).enumerate() {
        let mut begins = at - step.ago * S;
        let (room, open) = match step.ago {
            0 => (Some(words), verdict),
            _ => (step.room, Some(false)),
        };
        let id = format!("l-{n}");
        let view = View {
            awake: true,
            people: 1,
            picture: "{\"people_in_view\":1,\"near\":true,\"facing\":false}".into(),
            time: format!("10:{:02} on Friday", 40 - step.ago / 60),
            now: pai_thought::stream::Now { here: Some(at - 900 * S), ..Default::default() },
            ..View::default()
        };
        let called = |open: bool| {
            let why = if open { json!({"open": true, "why": "for_me"}) } else { json!({"open": false}) };
            serde_json::from_value::<pai_msgs::Called>(why).unwrap()
        };
        let mut fresh = Fresh {
            lines: room.map(|words| json!({"line": id, "words": words}).to_string())
                .into_iter().collect(),
            line_ids: room.map(|_| id.clone()).into_iter().collect(),
            called: room.and(open).map(|open| (id.clone(), called(open))).into_iter().collect(),
            worded: room.is_some(),
            heard: room.map(|words| Heard {
                at_us: begins - S, line: id.clone(), text: words.into(), to_lamp: None,
            }).into_iter().collect(),
            said: step.said.map(|words| Said {
                at_us: begins - 15 * S, text: words.into(), cut: false, own: true,
            }).into_iter().collect(),
            ..Fresh::default()
        };
        while model.asked().len() <= n {
            stream.poll(begins, &view, std::mem::take(&mut fresh));
            tokio::time::sleep(Duration::from_millis(5)).await;
            begins += 1_000;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let messages = &model.asked()[STEPS.len()].messages;
    println!("{}", json!({"name": name, "messages": messages}));
}

/// Somebody it doesn't know came, it asked who that is, nobody answered, and the face is told again.
async fn who() {
    let at = 5_000 * S;
    let wrote = [
        record("someone I do not know", "who is this", None),
        record("someone I do not know", "who is this", Some("ask who this is")),
        record("someone I do not know", "who is this", None),
        record("him", "nothing", None),
    ];
    let model = Scripted::new(wrote.iter().map(|said| Turn::says(&[said.as_str()])).collect());
    let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.to_owned());
    let steps: [(u64, Option<&str>, bool); 4] = [
        (24, Some("arrived"), false),
        (20, Some("face_came (t-1)"), false),
        (10, None, true),
        (0, Some("face_came (t-2)"), false),
    ];
    for (n, (ago, event, said)) in steps.into_iter().enumerate() {
        let mut begins = at - ago * S;
        let view = View {
            awake: true,
            people: 1,
            picture: format!("{{\"people\":[{{\"facing\":true,\"here_s\":{},\"known\":false,\"near\":true,\"speaking\":false}}],\"people_in_view\":1}}", 24 - ago),
            time: "10:40 on Friday".into(),
            now: pai_thought::stream::Now { here: Some(at - 24 * S), ..Default::default() },
            ..View::default()
        };
        let mut fresh = Fresh {
            events: event.map(str::to_owned).into_iter().collect(),
            cause_id: event.map(|_| format!("t-{n}")),
            said: said.then(|| Said {
                at_us: begins - 2 * S, text: "Who are you?".into(), cut: false, own: true,
            }).into_iter().collect(),
            ..Fresh::default()
        };
        while model.asked().len() <= n {
            stream.poll(begins, &view, std::mem::take(&mut fresh));
            tokio::time::sleep(Duration::from_millis(5)).await;
            begins += 1_000;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    println!("{}", json!({"name": "who", "messages": model.asked()[3].messages}));
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    who().await;
    for (name, words) in LINES {
        now(&format!("step-{name}-unjudged"), words, None).await;
        now(&format!("step-{name}-no"), words, Some(false)).await;
        now(&format!("step-{name}-yes"), words, Some(true)).await;
        let mut before: Vec<Before> = Vec::new();
        for step in &STEPS {
            before.extend(step.room.map(|words| Before {
                ago_s: step.ago + 1, who: Who::Voice("f1".into()), words: words.into(),
            }));
            before.extend(step.said.map(|words| Before {
                ago_s: step.ago + 15, who: Who::Lamp, words: words.into(),
            }));
        }
        let heard = pai_mind::for_me::Heard {
            words: words.into(),
            who: Who::Voice("f1".into()),
            turned: Some(Turned::Away),
            view: pai_mind::for_me::View::Faces(1),
            before,
        };
        println!("{}", json!({"name": format!("judge-{name}"), "messages": ask_of(&heard).messages}));
    }
}
