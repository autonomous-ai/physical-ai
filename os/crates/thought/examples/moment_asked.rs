//! For a count (`tools/brain-counts/two-skills`), after Quiet 2's `fits_asked.rs`: what the lamp is asked when it looks whether one of its skills fits, written by the
//! real stream from a few steps before it. No model is asked: the steps' answers are given, and the question is printed.
use pai_mind::model::{Ask, Model, Piece};
use pai_thought::stream::{Frame, Fresh, Heard, Said, Stream, view};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// Half a day after the lamp's own start.
const NOW: u64 = 50_000_000_000;
const WALL_MS: u64 = 1_798_000_000_000;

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
                "seeing: {}\nlistening: nothing\nthe people: one, at the desk\nthe mood: still\nawareness: quiet\nthought: all is quiet\n\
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
    for moment in file["moments"].as_array().unwrap() {
        let mut skills = pai_thought::fits::skills(&json!({"skills": file["skills"]}));
        assert!(skills.len() > 5, "the skills aren't read: {}", skills.len());
        for skill in &mut skills {
            skill.did_ms = minutes(&moment["did"][&skill.name]).map(|ago| WALL_MS - ago / 1_000);
        }
        let model = Arc::new(Given::default());
        let mut stream = Stream::new(model.clone(), "steps".into());
        stream.may_pick(&skills, None);
        let sat = minutes(&moment["sat"]).unwrap();
        let clock = moment["clock"].as_u64().unwrap();
        let people = moment["people"].as_u64().unwrap();
        // A look every four minutes, one before anything was said and one as it was, and the moment itself.
        // What it sees now it has seen for so long.
        let so = moment["so"].as_u64().unwrap_or(1);
        let mut looks = vec![so, 12, 8, 4, 1, 0];
        for told in ["heard", "own", "no"] {
            let ago = moment[told]["ago"].as_u64();
            // Told before they came, it would be told at the first look there is, minutes ago.
            assert!(
                ago.is_none_or(|ago| ago * 60_000_000 <= sat),
                "{told}: before they sat down"
            );
            looks.extend(ago.into_iter().flat_map(|ago| [ago + 1, ago]));
        }
        looks.retain(|ago| ago * 60_000_000 <= sat);
        looks.sort_unstable_by(|one, other| other.cmp(one));
        looks.dedup();
        let mut last_us = 0;
        for ago in looks {
            let now_us = NOW - ago * 60_000_000;
            let since = NOW - sat;
            let when = |ago: &Value| minutes(ago).map(|ago| NOW - ago).filter(|at| *at <= now_us);
            let watched = (now_us - since) / 1_000_000 * 45 / 100;
            let person = |n: u64| {
                json!({"track": format!("scene{n}"), "here_s": (now_us - since) / 1_000_000, "near": true, "facing": false,
                    "speaking": false, "known": false})
            };
            let world = json!({
                "at_ms": now_us / 1_000, "muted": false, "quiet_hours": false, "privacy": "open", "hold": [],
                "people": (0..people).map(person).collect::<Vec<_>>(),
                "people_in_view": people, "facing_lamp": 0, "known_in_view": 0, "conversation_open": false, "someone_talking": false,
                "here": {"someone": true, "since_us": since},
                "self": {"posture": {"stand": "standing", "share": 70, "since_us": 1_000_000}},
                "signals": {"camera": true, "desk": {"state": "at_desk", "since_us": since, "sitting_since_us": since,
                    "last_seen": {"since_us": since, "watched_s": watched, "drank_us": when(&moment["drank"]),
                        "ate_us": when(&moment["ate"])}}},
            });
            let minute = clock - ago;
            let mut seen = view(Some(&world), Some(true));
            seen.wall_ms = Some(WALL_MS - ago * 60_000);
            seen.time = format!(
                "{:02}:{:02} on {} December 2026",
                minute / 60,
                minute % 60,
                moment["day"].as_str().unwrap()
            );
            seen.who = (0..people)
                .map(|n| {
                    let for_min = (now_us - since) / 60_000_000;
                    format!("In view (scene{n}): somebody; who it is isn't known just now, for {for_min} min.")
                })
                .collect();
            // Before that they were at their desk.
            model.sees.lock().unwrap().clone_from(&match ago <= so {
                true => moment["sees"].as_str().unwrap().to_owned(),
                false => "somebody at the desk".to_owned(),
            });
            let mut fresh = Fresh {
                frames: vec![Frame {
                    at_us: now_us,
                    jpeg: vec![1],
                    changed_pct: Some(0),
                    large: None,
                    pose: None,
                }],
                ..Fresh::default()
            };
            // Two seconds before its minute: the look at that minute is told it.
            let new = |of: &Value| {
                let at_us = NOW - minutes(&of["ago"])? - 2_000_000;
                (last_us..now_us).contains(&at_us).then_some(at_us)
            };
            let words = |of: &Value| of["words"].as_str().unwrap().to_owned();
            for (told, id) in [("no", "line-0"), ("heard", "line-1")] {
                let Some(at_us) = new(&moment[told]) else {
                    continue;
                };
                let text = words(&moment[told]);
                fresh.lines.push(format!("\"{text}\""));
                fresh.line_ids.push(id.into());
                fresh.worded = true;
                fresh.heard.push(Heard {
                    // A no comes behind the question.
                    at_us: at_us + u64::from(told == "no") * 1_000_000,
                    line: id.into(),
                    read: text.clone(),
                    text,
                    to_lamp: Some(told == "no" || moment[told]["to_lamp"] == true),
                });
            }
            if let Some(at_us) = new(&moment["own"]) {
                fresh.said = vec![Said {
                    at_us,
                    text: words(&moment["own"]),
                    cut: false,
                    heard: None,
                    ask: None,
                    own: true,
                    due: false,
                    answers: None,
                }];
            }
            last_us = now_us;
            stream.poll(now_us, &seen, fresh);
            for later in 1..8 {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                stream.poll(now_us + later * 100_000, &seen, Fresh::default());
            }
        }
        let asked = model.asked.lock().unwrap();
        println!(
            "{}",
            json!({"n": moment["n"], "asks": asked.len(), "messages": asked.last()})
        );
    }
}
