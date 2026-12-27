//! Adapted from Quiet 2's fits_asked example (eacda5ac). Capture real stream questions with
//! synthetic linked-account names, desk history and speech. No provider is contacted.
use pai_mind::model::{Ask, Model, Piece};
use pai_thought::stream::{Frame, Fresh, Heard, Stream, view};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// Half a day after the lamp's own start.
const NOW: u64 = 50_000_000_000;

#[derive(Default)]
struct Given {
    sees: Mutex<String>,
    asked: Mutex<Vec<Value>>,
}

impl Model for Given {
    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        let (to, from) = mpsc::channel(2);
        let said = match ask.what {
            "whether a skill fits" => {
                self.asked.lock().unwrap().push(json!(ask.messages));
                "none".to_owned()
            }
            "a step" => format!(
                "seeing: {}\nlistening: nothing\nthe people: as seen\nthe mood: still\nawareness: quiet\nthought: all is quiet\n\
                 attending: person, the one at the desk\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: \
                 nothing\nactions: none",
                self.sees.lock().unwrap()
            ),
            _ => return from,
        };
        let _ = to.try_send(Piece::Text(said));
        let _ = to.try_send(Piece::Done);
        from
    }
}

fn minutes(value: &Value) -> Option<u64> {
    value.as_u64().map(|minutes| minutes * 60_000_000)
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let file = std::env::args().nth(1).expect("a file of moments");
    let file: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let skills = pai_thought::fits::skills(&json!({"skills": file["skills"]}));
    assert!(skills.len() > 5, "the skills aren't read: {}", skills.len());
    for moment in file["moments"].as_array().unwrap() {
        let model = Arc::new(Given::default());
        let mut stream = Stream::new(model.clone(), "steps".into());
        let mut skills = skills.clone();
        for skill in &mut skills {
            if let Some(ago) = minutes(&moment["last"][&skill.name]) {
                skill.did_ms = Some((NOW - ago) / 1_000);
            }
        }
        stream.may_pick(&skills, moment["page"].as_str());
        let sat = minutes(&moment["sat"]).unwrap();
        let clock = moment["clock"].as_u64().unwrap();
        for step in moment["steps"].as_array().unwrap() {
            let ago = minutes(&step["ago"]).unwrap();
            let now_us = NOW - ago;
            let since = NOW - sat;
            let when = |ago: &Value| minutes(ago).map(|ago| NOW - ago).filter(|at| *at <= now_us);
            let watched = (now_us - since) / 1_000_000 * 45 / 100;
            let mut world = json!({
                "at_ms": now_us / 1_000, "muted": false, "quiet_hours": false, "privacy": "open", "hold": [],
                "people": [{"track": "scene0", "here_s": (now_us - since) / 1_000_000, "near": true, "facing": false, "speaking": false,
                    "known": false}],
                "people_in_view": 1, "facing_lamp": 0, "known_in_view": 0, "conversation_open": false, "someone_talking": false,
                "here": {"someone": true, "since_us": since},
                "self": {"posture": {"stand": "standing", "share": 70, "since_us": 1_000_000}},
                "signals": {"camera": true, "desk": {"state": "at_desk", "since_us": since, "sitting_since_us": since,
                    "last_seen": {"since_us": since, "watched_s": watched, "drank_us": when(&moment["drank"]),
                        "ate_us": when(&moment["ate"])}}},
            });
            let minute = clock - ago / 60_000_000;
            let people = moment["people"].as_u64().unwrap();
            let known = moment["known"].as_u64().unwrap();
            let one = world["people"][0].clone();
            world["people"] = Value::Array(
                (0..people)
                    .map(|i| {
                        let mut person = one.clone();
                        person["known"] = json!(i < known);
                        person["track"] = json!(format!("scene{i}"));
                        person
                    })
                    .collect(),
            );
            world["people_in_view"] = json!(people);
            world["known_in_view"] = json!(known);
            if people == 0 {
                world["here"] = json!({"someone":false});
                world["signals"] = json!({"camera":true});
            }
            let mut seen = view(Some(&world), Some(true));
            seen.wall_ms = Some(now_us / 1_000);
            seen.linked = serde_json::from_value(moment["linked"].clone()).unwrap();
            seen.time = format!(
                "{:02}:{:02} on Sunday 27 December 2026",
                minute / 60,
                minute % 60
            );
            seen.who = (0..people)
                .map(|i| {
                    let who = if i < known {
                        "somebody you know"
                    } else {
                        "somebody you don't know"
                    };
                    format!(
                        "In view (scene{i}): {who}, for {} min.",
                        (now_us - since) / 60_000_000
                    )
                })
                .collect();
            *model.sees.lock().unwrap() = step["sees"].as_str().unwrap().to_owned();
            let picture = |at_us| Fresh {
                frames: vec![Frame {
                    at_us,
                    jpeg: vec![1],
                    changed_pct: Some(0),
                    large: None,
                }],
                ..Fresh::default()
            };
            let mut fresh = picture(now_us);
            if ago == 0
                && let Some(words) = moment["speech"].as_str()
            {
                fresh.heard.push(Heard {
                    at_us: now_us - moment["ago_s"].as_u64().unwrap() * 1_000_000,
                    line: "test-line".to_owned(),
                    text: words.to_owned(),
                    read: words.to_owned(),
                    to_lamp: moment["to_lamp"].as_bool(),
                });
            }
            stream.poll(now_us, &seen, fresh);
            for later in 1..8 {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                stream.poll(now_us + later * 100_000, &seen, Fresh::default());
            }
        }
        // The moment itself: a minute on, as time that passes is what it is asked by.
        let asked = model.asked.lock().unwrap();
        println!(
            "{}",
            json!({"name": moment["name"], "asks": asked.len(), "messages": asked.last()})
        );
    }
}
