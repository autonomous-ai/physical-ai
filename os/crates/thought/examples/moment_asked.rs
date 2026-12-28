//! For a count (`tools/brain-counts/two-skills`), after Quiet 2's `fits_asked.rs`: what the lamp is asked when it looks whether one of its skills fits, written by the
//! real stream from a few steps before it. No model is asked: the steps' answers are given, and the question is printed.
//! `tools/brain-counts/three-airs/empty_chair.py` gives it the air too, and moments with nobody in view.
use pai_mind::model::{Ask, Model, Piece};
use pai_thought::stream::{Did, Frame, Fresh, Heard, Out, Said, Stream, view};
use serde_json::{Value, json};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// Half a day after the lamp's own start.
const NOW: u64 = 50_000_000_000;
const WALL_MS: u64 = 1_798_000_000_000;

#[derive(Default)]
struct Given {
    sees: Mutex<String>,
    empty: std::sync::atomic::AtomicBool,
    asked: Mutex<Vec<Value>>,
    /// What the next question whether a skill fits is answered with, for a pick before the moment.
    picks: Mutex<Option<String>>,
}

impl Model for Given {
    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        let (to, from) = mpsc::channel(2);
        let said = match ask.what {
            "whether a skill fits" => {
                self.asked.lock().unwrap().push(json!(ask.messages));
                (self.picks.lock().unwrap().take()).unwrap_or_else(|| "none".to_owned())
            }
            "a step" => {
                let (people, attending) = match self.empty.load(Relaxed) {
                    false => ("one, at the desk", "person, the one at the desk"),
                    true => ("nobody at the desk", "nothing"),
                };
                format!(
                    "seeing: {}\nlistening: nothing\nthe people: {people}\nthe mood: still\nawareness: quiet\nthought: all is quiet\n\
                     attending: {attending}\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: \
                     nothing\nactions: none",
                    self.sees.lock().unwrap()
                )
            }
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
            // Its last run was picked and held back: nothing of it began.
            if moment["held"]["skill"] == skill.name.as_str() {
                skill.did_parts = vec![
                    (pai_msgs::DidWhat::Spoke, pai_msgs::Went::Dropped),
                    (pai_msgs::DidWhat::Moved, pai_msgs::Went::Dropped),
                ];
            }
        }
        let model = Arc::new(Given::default());
        let mut stream = Stream::new(model.clone(), "steps".into());
        stream.may_pick(&skills, None);
        let sat = minutes(&moment["sat"]).unwrap();
        let clock = moment["clock"].as_u64().unwrap();
        let people = moment["people"].as_u64().unwrap();
        // A look every four minutes, one before anything was said and one as it was, and the moment itself.
        let mut looks = vec![12, 8, 4, 1, 0];
        let talk = moment["talk"].as_array().cloned().unwrap_or_default();
        looks.extend(talk.iter().filter_map(|line| line["ago"].as_u64()));
        looks.extend(moment["held"]["ago"].as_u64());
        for told in ["heard", "own"] {
            let ago = moment[told]["ago"].as_u64();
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
            // Nobody in view for so long: `null` where no face was seen since the lamp began to look, `sat` ago.
            let empty = moment.get("empty");
            let face_us = empty.map(|ago| minutes(ago).map(|ago| NOW - ago));
            // Somebody out of view is here while they have just said something to the lamp.
            let someone = empty.is_none() || moment["heard"]["to_lamp"] == true;
            model.empty.store(empty.is_some(), Relaxed);
            let mut world = json!({
                "at_ms": now_us / 1_000, "muted": false, "quiet_hours": false, "privacy": "open", "hold": [],
                "people": (0..people).map(person).collect::<Vec<_>>(),
                "people_in_view": people, "facing_lamp": 0, "known_in_view": 0, "conversation_open": false, "someone_talking": false,
                "here": {"someone": someone, "since_us": minutes(&moment["came"]).map_or(since, |ago| NOW - ago)},
                "self": {"posture": {"stand": "standing", "share": 70, "since_us": 1_000_000}},
                "signals": {"camera": true, "desk": {"state": "at_desk", "since_us": since, "sitting_since_us": since,
                    "last_seen": {"since_us": since, "watched_s": watched, "drank_us": when(&moment["drank"]),
                        "ate_us": when(&moment["ate"])}}},
            });
            if let Some(face_us) = face_us {
                world["signals"]["desk"] = json!({"state": "away", "for_s": (now_us - since) / 1_000_000, "sitting_s": 0, "baseline": false});
                world["seen"] =
                    json!({"face_ms_ago": face_us.map(|at| now_us.saturating_sub(at) / 1_000)});
                world["watching_s"] = json!((now_us - since) / 1_000_000);
            }
            // The last sign of anybody who was with it, and strangers' talk since, judged to be for one of them.
            if let Some(Some(last_us)) = face_us
                && !someone
            {
                world["here"]["last_sign_us"] = json!(last_us);
            }
            if let Some(ms) = moment["voices_ms"].as_u64() {
                world["heard"] = json!({"spoke_ms_ago": ms});
                let at_us = now_us - ms * 1_000;
                if !someone && face_us.flatten().is_none_or(|last_us| at_us > last_us) {
                    let of = json!({"at_us": at_us, "since_us": at_us, "ref": "line-9"});
                    let (mut heard, mut judged) = (of.clone(), of);
                    heard["n"] = json!(1);
                    heard["kind"] = json!("heard");
                    heard["heard"] = json!({"words": "pass me that one", "faced": false});
                    judged["n"] = json!(2);
                    judged["kind"] = json!("judged");
                    judged["judged"] = json!({"open": false});
                    judged["said_to"] = json!("person");
                    world["happened"] = json!({"n": 2, "entries": [heard, judged]});
                }
            }
            if let Some(light) = moment.get("light") {
                world["self"]["light"] = light.clone();
            }
            if let Some(air) = moment.get("air") {
                world["air"] = air.clone();
                for since in ["since_us", "stuffy_since_us"] {
                    if let Some(ago) = minutes(&air[since]) {
                        world["air"][since] = json!(NOW - ago);
                    }
                }
            }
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
            // What they do now was so for the last minute; before that they were at their desk.
            model.sees.lock().unwrap().clone_from(&match ago {
                _ if empty.is_some() => moment["sees"].as_str().unwrap().to_owned(),
                0 | 1 => moment["sees"].as_str().unwrap().to_owned(),
                _ => "somebody at the desk".to_owned(),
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
            // People's talk with each other, a line at a time, none of it to the lamp.
            for (n, line) in talk.iter().enumerate() {
                if let Some(at_us) = new(line) {
                    let (text, id) = (words(line), format!("talk-{n}"));
                    fresh.lines.push(format!("\"{text}\""));
                    fresh.line_ids.push(id.clone());
                    fresh.worded = true;
                    fresh.heard.push(Heard {
                        at_us,
                        line: id,
                        read: text.clone(),
                        text,
                        to_lamp: Some(false),
                    });
                }
            }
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
            let held = moment["held"]["ago"].as_u64() == Some(ago);
            if held {
                let pick = moment["held"]["skill"].as_str().unwrap();
                *model.picks.lock().unwrap() = Some(format!("{pick}: they sit in it"));
            }
            let mut outs = stream.poll(now_us, &seen, fresh);
            for later in 1..8 {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                outs.extend(stream.poll(now_us + later * 100_000, &seen, Fresh::default()));
            }
            if held {
                let ask = outs.iter().find_map(|out| match out {
                    Out::Fits(fit) => Some(fit.act_request()?.id),
                    _ => None,
                });
                let ended = Fresh {
                    did: vec![Did {
                        at_us: now_us + 900_000,
                        ask: ask.expect("the pick that is held back"),
                        what: "say".into(),
                        went: moment["held"]["went"].as_str().unwrap().into(),
                    }],
                    ..Fresh::default()
                };
                stream.poll(now_us + 900_000, &seen, ended);
            }
        }
        let asked = model.asked.lock().unwrap();
        println!(
            "{}",
            json!({"n": moment["n"], "asks": asked.len(), "messages": asked.last()})
        );
    }
}
