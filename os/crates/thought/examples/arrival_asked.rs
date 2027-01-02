//! For a count (`tools/brain-counts/hello`), after `moment_asked.rs`: what the lamp is asked when somebody comes, written by the real stream from an empty desk on. No model is asked: the answers before it are given, and the
//! question is printed, each picture in it by the name of its file.
use pai_mind::model::{Ask, Model, Piece};
use pai_thought::stream::{DEFAULT_OPENING, Did, Frame, Fresh, Said, Stream, view};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// Half a day after the lamp's own start.
const NOW: u64 = 50_000_000_000;
const WALL_MS: u64 = 1_798_000_000_000;
const S: u64 = 1_000_000;

#[derive(Default)]
struct Given {
    asked: Mutex<Vec<(&'static str, Value)>>,
}

impl Model for Given {
    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        let (to, from) = mpsc::channel(2);
        self.asked
            .lock()
            .unwrap()
            .push((ask.what, json!(ask.messages)));
        let said = "seeing: the desk\nlistening: nothing\nthe people: as they are\nthe mood: calm, small\nawareness: quiet\nthought: all is quiet\nattending: nothing\nhabits: nothing\n\
                    action selection: no action\nlearning: nothing\nmy notes: nothing\nwaits for: another person; again in 10\nactions: none";
        let _ = to.try_send(Piece::Text(said.to_owned()));
        let _ = to.try_send(Piece::Done);
        from
    }
}

/// `text` with each picture of `files` by its name.
fn named(text: String, files: &[(String, String)]) -> String {
    files
        .iter()
        .fold(text, |text, (url, name)| text.replace(url, name))
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let file = std::env::args().nth(1).expect("a file of arrivals");
    let file: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let acts: pai_msgs::ActLibrary = serde_json::from_value(json!({"acts": file["acts"]})).unwrap();
    let opening = format!(
        "{}\n\nNo skill is available for a named task.\n\nYour acts, by name, and what each shows:\n{}",
        pai_thought::record::taught(DEFAULT_OPENING, &acts),
        pai_mind::library::told(&acts).expect("acts")
    );
    for one in file["arrivals"].as_array().unwrap() {
        let model = Arc::new(Given::default());
        let mut stream = Stream::new(model.clone(), opening.clone())
            .marked("run")
            .only_for_what_it_waits_for();
        let mut files: Vec<(String, String)> = Vec::new();
        let minute = one["minute"].as_u64().unwrap();
        // Each look: how many seconds before the moment itself, the picture, and who is there then, by their visit.
        for look in one["looks"].as_array().unwrap() {
            let at_us = NOW - look["ago_s"].as_u64().unwrap() * S;
            let since_us = look["since_ago_s"].as_u64().map(|ago| NOW - ago * S);
            let facing = look["facing"] == true;
            let people: Vec<Value> = (look["visit"].as_str().into_iter())
                .map(|visit| {
                    json!({"track": "f1", "here_s": (at_us - since_us.unwrap()) / S, "near": true, "facing": facing, "turned": if facing { "to" } else { "away" }, "speaking": false,
                        "known": false, "visit": {"id": visit, "spoken": look["spoken"] == true}})
                })
                .collect();
            let mut here = json!({"someone": !people.is_empty(), "since_us": since_us.unwrap_or(NOW - 3_600 * S)});
            // Since when nobody had been there, before they came: "before that you saw nobody for 15 min".
            if let Some(ago) = look["nobody_ago_s"].as_u64() {
                here["nobody_since_us"] = json!(NOW - ago * S);
            }
            let world = json!({
                "at_ms": at_us / 1_000, "muted": false, "quiet_hours": false, "privacy": "open", "hold": [], "room": "quiet",
                "people": people, "people_in_view": people.len(), "facing_lamp": usize::from(facing && !people.is_empty()), "known_in_view": 0,
                "conversation_open": false, "someone_talking": false,
                "here": here,
                "self": {"posture": {"stand": "standing", "share": 70, "since_us": S}},
                "signals": {"camera": true},
            });
            let mut seen = view(Some(&world), Some(true));
            let back_min = (NOW - at_us) / (60 * S);
            seen.wall_ms = Some(WALL_MS - (NOW - at_us) / 1_000);
            seen.time = format!(
                "{:02}:{:02} on Wednesday, 6 January 2027",
                (minute - back_min) / 60,
                (minute - back_min) % 60
            );
            seen.who = pai_thought::who::told(&world, None, |_| None);
            let path = look["picture"].as_str().unwrap();
            let jpeg = std::fs::read(path).expect(path);
            let frame = Frame {
                at_us,
                jpeg,
                changed_pct: Some(if look["event"].is_string() { 40 } else { 1 }),
                large: None,
                pose: None,
            };
            files.push((frame.data_url(), look["name"].as_str().unwrap().to_owned()));
            let mut fresh = Fresh {
                frames: vec![frame],
                ..Fresh::default()
            };
            if let Some(event) = look["event"].as_str() {
                fresh.events = vec![format!("{event} (f1)")];
                (fresh.begins, fresh.stirred, fresh.new) = (true, true, true);
                fresh.arrived = event == "arrived";
            }
            if let Some(words) = look["said"].as_str() {
                fresh.said = vec![Said {
                    at_us,
                    text: words.to_owned(),
                    cut: false,
                    heard: None,
                    ask: None,
                    own: true,
                    due: false,
                    answers: None,
                }];
            }
            if let Some(what) = look["did"].as_str() {
                fresh.did = vec![Did {
                    at_us,
                    ask: "act-0".into(),
                    what: what.to_owned(),
                    went: "did".into(),
                }];
            }
            stream.poll(at_us, &seen, fresh);
            for later in 1..8 {
                tokio::time::sleep(std::time::Duration::from_millis(3)).await;
                stream.poll(at_us + later * 100_000, &seen, Fresh::default());
            }
        }
        let asked = model.asked.lock().unwrap();
        let whole = asked
            .iter()
            .filter(|(what, _)| *what == "a thought")
            .count();
        let last = asked
            .iter()
            .rev()
            .find(|(what, _)| *what == "a thought")
            .map(|(_, messages)| messages.to_string());
        let kinds: Vec<&str> = asked.iter().map(|(what, _)| *what).collect();
        let messages: Value = last.map_or(Value::Null, |text| {
            serde_json::from_str(&named(text, &files)).unwrap()
        });
        println!(
            "{}",
            json!({"id": one["id"], "thoughts": whole, "kinds": kinds, "messages": messages})
        );
    }
}
