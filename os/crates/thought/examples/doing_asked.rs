//! For a count (`tools/brain-counts/one-act`): what a step is asked while the lamp is in the middle of an act, written by the real stream from two steps
//! before it. No model is asked: the steps' answers are given, and the last question is printed.
use pai_mind::model::{Ask, Model, Piece};
use pai_thought::stream::{Did, Fresh, Heard, Said, Stream, view};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// Half a day after the lamp's own start.
const NOW: u64 = 50_000_000_000;
const S: u64 = 1_000_000;

#[derive(Default)]
struct Given {
    acts: Mutex<String>,
    asked: Mutex<Vec<Value>>,
}

impl Model for Given {
    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        let (to, from) = mpsc::channel(2);
        if ask.what == "a step" {
            self.asked.lock().unwrap().push(json!(ask.messages));
            let acts = self.acts.lock().unwrap();
            let said = format!(
                "seeing: the desk\nlistening: nothing\nthe people: nobody new\nthe mood: still\nawareness: quiet\nthought: what is there to see\n\
                 attending: nothing\nhabits: nothing\naction selection: as below\nlearning: nothing\nmy notes: nothing\nactions:{acts}"
            );
            let _ = to.try_send(Piece::Text(said));
            let _ = to.try_send(Piece::Done);
        }
        from
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let file = std::env::args().nth(1).expect("a file of moments");
    let file: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let acts = serde_json::from_value(file["library"].clone()).unwrap();
    let opening = pai_thought::record::taught(pai_thought::stream::DEFAULT_OPENING, &acts);
    let acts = pai_mind::library::told(&acts).unwrap();
    let opening = format!("{opening}\n\nYour acts, by name, and what each shows:\n{acts}");
    println!("{}", json!({ "opening": opening }));
    for moment in file["moments"].as_array().unwrap() {
        let model = Arc::new(Given::default());
        let mut stream = Stream::new(model.clone(), opening.clone());
        let people = moment["people"].as_u64().unwrap();
        // How long ago, by now, each thing was.
        let at = |of: &Value| of["ago"].as_f64().map(|ago| NOW - (ago * 1e6) as u64);
        let mut last_us = NOW - 60 * S;
        for now_us in [NOW - 6 * S, NOW - 4 * S, NOW - 2 * S, NOW] {
            let new = |of: &Value| at(of).filter(|at| (last_us..now_us).contains(at));
            let doing = &moment["doing"];
            let runs = at(doing).filter(|at| *at <= now_us);
            let doing: Vec<Value> = runs
                .map(|since| json!({"who": "body", "what": doing["what"], "since_us": since, "asked_by": doing["asked_by"]}))
                .into_iter()
                .collect();
            let person = |n: u64| json!({"track": format!("scene{n}"), "here_s": 900, "near": true, "facing": true, "speaking": false, "known": false});
            let world = json!({
                "at_ms": now_us / 1_000, "muted": false, "quiet_hours": false, "privacy": "open", "hold": [],
                "people": (0..people).map(person).collect::<Vec<_>>(),
                "people_in_view": people, "facing_lamp": people, "known_in_view": 0, "conversation_open": people > 0,
                "someone_talking": false, "here": {"someone": people > 0, "since_us": NOW - 900 * S},
                "self": {"doing": doing, "posture": {"stand": "standing", "share": 70, "since_us": 1_000_000}},
                "signals": {"camera": true},
            });
            let mut seen = view(Some(&world), Some(true));
            seen.time = "10:41 on Tuesday 29 December 2026".into();
            seen.who = (0..people)
                .map(|n| {
                    format!(
                        "In view (scene{n}): somebody; who it is isn't known just now, for 15 min."
                    )
                })
                .collect();
            let mut fresh = Fresh::default();
            if let Some(at_us) = new(&moment["heard"]) {
                let text = moment["heard"]["words"].as_str().unwrap().to_owned();
                fresh.lines.push(format!("\"{text}\""));
                fresh.line_ids.push("line-1".into());
                fresh.worded = true;
                fresh.heard.push(Heard {
                    at_us,
                    line: "line-1".into(),
                    read: text.clone(),
                    text,
                    to_lamp: Some(true),
                });
            }
            if let Some(at_us) = new(&moment["said"]) {
                fresh.said = vec![Said {
                    at_us,
                    text: moment["said"]["words"].as_str().unwrap().to_owned(),
                    cut: false,
                    heard: None,
                    ask: None,
                    own: true,
                    due: false,
                    answers: Some("line-1".into()),
                }];
            }
            if new(&moment["event"]).is_some() {
                fresh
                    .events
                    .push(moment["event"]["what"].as_str().unwrap().to_owned());
            }
            if let Some(at_us) = new(&moment["over"]) {
                fresh.did.push(Did {
                    at_us,
                    ask: "own-1".into(),
                    what: format!("act {}", moment["over"]["what"].as_str().unwrap()),
                    went: "did".into(),
                });
            }
            // What the step before chose, when the act is its own idea.
            let own = moment["own"].as_str().filter(|_| now_us == NOW - 4 * S);
            *model.acts.lock().unwrap() =
                own.map_or(" none".to_owned(), |act| format!("\n- act: {act}"));
            last_us = now_us;
            stream.poll(now_us, &seen, fresh);
            // Its answer is there by the next look, which begins the step after it.
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        let asked = model.asked.lock().unwrap();
        // The opening is the same in each, and told once above.
        let messages = asked.last().unwrap().as_array().unwrap();
        assert_eq!(messages[0]["content"], json!(opening));
        println!("{}", json!({"n": moment["n"], "messages": messages[1..]}));
    }
}
