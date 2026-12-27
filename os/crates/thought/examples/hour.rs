//! An hour at the desk as the thinking really goes through it: sixty steps in a row, each with what it noted, did and said
//! before, on a real model. Somebody works, and a new thing stands there from a third of the hour on. Nobody talks to it.
//! For `os/tools/brain-counts/hour/sixty.py`, which gives it the pictures and reads what it wrote.
//!
//! `hour --opening FILE --before JPG,JPG --after JPG,JPG --out FILE [--steps 60]`: each picture small, then large, as the eyes
//! give them. Or `--story FILE` in place of the two: `{"pictures": {NAME: [JPG, JPG]}, "steps": [{"at_s": 0, "picture": NAME,
//! "here": true, "events": ["arrived"], "heard": WORDS, "said": WORDS}]}`, one entry a step: what comes and goes, what somebody says to
//! the lamp, and what its voice says. With `"record"` beside `heard` that text is the step's own that hears it, and all before it are quiet:
//! the model is asked from the step after it on. `"answered": "whole"` or `"cut"` then says what became of the last line, and
//! `"cut_at"` beside `said` after how many characters it broke off. HOUR_SAY=`OLD=>NEW` tells every moment one sentence otherwise. LOOK_READ_URL and LOOK_READ_KEY from the environment, HOUR_MODEL for its name. One ask at a time.
use pai_mind::model::{Ask, ChatModel, Model, Piece, Route};
use pai_thought::stream::{
    Became, Did, Frame, Fresh, Heard, Out, Said, Stream, TURNED_TO_YOU, View, act_requests, view,
};
use serde_json::{Value, json};
use std::io::Write as _;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{Semaphore, mpsc};

/// The host's clock as the hour begins: far from its own beginning, as somebody was there before.
const BEGAN: u64 = 100_000_000_000;
/// The answer's length: a record has some 200 tokens.
const MOST: u32 = 500;

/// The step's asks on the real model, one at a time. What else the stream asks beside them, as where a thing stands, isn't
/// what is counted: it has no answer, as with a service that gives none.
struct OneAtATime {
    model: ChatModel,
    turn: Arc<Semaphore>,
    asked: Mutex<Vec<Value>>,
    /// The words of the line that is heard with a record given, and that record; none once it is told.
    given: Mutex<Option<(String, String)>>,
}

/// A step in which nothing happens.
const QUIET: &str = "seeing: the desk\nlistening: nothing\nthe people: one, at the desk\nthe mood: still\nawareness: quiet\nthought: \
    all is quiet\nattending: person, the one at the desk\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: nothing\n\
    actions: none";

/// A moment without the list of the notes it wrote in the last ten minutes, to ask what that list does (HOUR_UNLISTED).
fn unlisted(told: &str) -> String {
    let mut in_list = false;
    let kept = told.lines().filter(|line| {
        in_list =
            line.starts_with("Notes you asked to be kept") || in_list && line.starts_with("  - ");
        !in_list
    });
    kept.collect::<Vec<_>>().join("\n")
}

impl OneAtATime {
    fn put(&self, mut ask: Ask) -> mpsc::Receiver<Piece> {
        let (to, from) = mpsc::channel(256);
        if let Some(last) = ask.messages.last_mut() {
            let no_think = |words: &mut Value| {
                let told = words.as_str().unwrap_or_default();
                let told = match std::env::var_os("HOUR_UNLISTED") {
                    Some(_) => unlisted(told),
                    None => told.to_owned(),
                };
                *words = json!(format!("{told}\n/no_think"));
            };
            match last["content"].is_array() {
                true => no_think(&mut last["content"][0]["text"]),
                false => no_think(&mut last["content"]),
            }
        }
        let (model, turn) = (self.model.clone(), Arc::clone(&self.turn));
        tokio::spawn(async move {
            let Ok(_turn) = turn.acquire().await else {
                return;
            };
            let mut pieces = model.ask(ask);
            while let Some(piece) = pieces.recv().await {
                if to.send(piece).await.is_err() {
                    return;
                }
            }
        });
        from
    }
}

impl Model for OneAtATime {
    fn ask(&self, mut ask: Ask) -> mpsc::Receiver<Piece> {
        let say = std::env::var("HOUR_SAY").ok();
        if let Some((old, new)) = say.as_deref().and_then(|say| say.split_once("=>")) {
            for message in &mut ask.messages {
                if let Some(words) = message["content"]
                    .as_str()
                    .map(|words| words.replace(old, new))
                {
                    message["content"] = json!(words);
                }
            }
        }
        if ["a step", "the day so far"].contains(&ask.what) {
            let moment = json!(ask.messages.last()).to_string();
            let mut given = self.given.lock().unwrap();
            let record = match given.take() {
                Some((words, record)) if moment.contains(&words) => Some(record),
                Some(waits) => {
                    *given = Some(waits);
                    Some(QUIET.to_owned())
                }
                None => None,
            };
            if let Some(record) = record {
                let (to, from) = mpsc::channel(2);
                let _ = to.try_send(Piece::Text(record));
                let _ = to.try_send(Piece::Done);
                return from;
            }
            self.asked.lock().unwrap().push(json!(ask.messages));
            return self.put(ask);
        }
        let (to, from) = mpsc::channel(1);
        let _ = to.try_send(Piece::Failed("not asked in this count".into()));
        from
    }
}

/// One step of what goes on in the room.
struct Moment {
    at_us: u64,
    /// The picture, small and large.
    picture: Option<(Vec<u8>, Vec<u8>)>,
    /// The pictures of the seconds before it, where something moves: small, a third of a second apart.
    moving: Vec<Vec<u8>>,
    /// Another picture than the one before.
    changed: bool,
    /// Since when somebody is there.
    here_us: Option<u64>,
    events: Vec<String>,
    /// What somebody says to the lamp.
    heard: Option<String>,
    /// What its voice says to them.
    said: Option<String>,
    /// After how many characters, spaces left out, that broke off.
    cut_at: Option<u32>,
    /// What became of the last line said to it, where it isn't answered at once.
    answered: Option<Became>,
    record: Option<String>,
}

fn world(now_us: u64, here_us: Option<u64>) -> Value {
    let Some(since_us) = here_us else {
        return json!({
            "at_ms": now_us / 1_000, "muted": false, "quiet_hours": false, "privacy": "open", "hold": [], "people": [],
            "people_in_view": 0, "facing_lamp": 0, "known_in_view": 0, "conversation_open": false, "someone_talking": false,
            "here": {"someone": false},
            "self": {"posture": {"stand": "standing", "share": 70, "since_us": BEGAN - 40_000_000}},
            "signals": {"camera": true},
        });
    };
    json!({
        "at_ms": now_us / 1_000, "muted": false, "quiet_hours": false, "privacy": "open", "hold": [],
        "people": [{"track": "scene0", "here_s": now_us.saturating_sub(since_us) / 1_000_000, "near": true, "facing": false,
            "speaking": false, "known": false}],
        "people_in_view": 1, "facing_lamp": 0, "known_in_view": 0, "conversation_open": false, "someone_talking": false,
        "here": {"someone": true, "since_us": since_us},
        "self": {"posture": {"stand": "standing", "share": 70, "since_us": BEGAN - 40_000_000}},
        "signals": {"camera": true, "desk": {"sitting_since_us": since_us}},
    })
}

fn sees(moment: &Moment) -> View {
    let now_us = moment.at_us;
    let minute = 10 * 60 + (now_us - BEGAN) / 60_000_000;
    let who = moment.here_us.map(|since| {
        let here = match now_us.saturating_sub(since) / 1_000_000 {
            seconds @ 0..60 => format!("{seconds} s"),
            seconds => format!("{} min", seconds / 60),
        };
        format!("In view (scene0): somebody; who it is isn't known just now, for {here}.")
    });
    View {
        time: format!(
            "{:02}:{:02} on Sunday 27 December 2026",
            minute / 60,
            minute % 60
        ),
        who: who.into_iter().collect(),
        ..view(Some(&world(now_us, moment.here_us)), Some(true))
    }
}

/// The words its voice makes of a wish: the wish goes to the model once more, as short as it comes.
async fn worded(model: &OneAtATime, wish: &str, seeing: &str) -> Option<String> {
    let system = "You are the voice of Lamp, a curious little desk lamp. Say what it wishes to say, in one short spoken \
        sentence to the person at the desk. Only the sentence.";
    // As the talk has them: the step's words for what it sees. Without, it answered "Is that a present?" with "I can't see any".
    let told = format!("What you see: {seeing}\nWhat you wish to say: {wish}");
    let mut pieces = model.put(Ask::line(system, &told, Vec::new()));
    let mut said = String::new();
    while let Some(piece) = pieces.recv().await {
        match piece {
            Piece::Text(text) => said.push_str(&text),
            Piece::Done => break,
            _ => return None,
        }
    }
    let said = said.trim().trim_matches('"').trim();
    (!said.is_empty()).then(|| said.to_owned())
}

/// What comes of what a step asked, as `act/progress` and `voice/line` tell it: all of it is done, and heard to its end.
async fn comes_of(
    model: &OneAtATime,
    step: &pai_msgs::ThoughtStep,
    at_us: u64,
) -> (Fresh, Vec<String>) {
    let (mut fresh, mut said) = (Fresh::default(), Vec::new());
    for request in act_requests(step, at_us) {
        let action = json!(request.action);
        let (kind, what) = (
            action["kind"].as_str().unwrap_or_default(),
            action["what"].as_str().unwrap_or_default(),
        );
        let of = match kind {
            "talk" => {
                let words = worded(model, what, &step.answers.seeing)
                    .await
                    .unwrap_or_else(|| what.to_owned());
                let line = json!({"text": words, "by": "skill", "source": "exact", "app": "mind", "cut": false, "ask": request.id});
                if let Ok(line) = serde_json::from_value(line) {
                    fresh.said.push(Said::told(&line, at_us + 1_000_000));
                }
                said.push(words);
                "talk".to_owned()
            }
            "body" => format!("move.{what}"),
            // A light with its time is asked by its function (0.195).
            "call" if what == "light" => format!(
                "light.{}",
                action["args"]["to"].as_str().unwrap_or_default()
            ),
            "light" => format!("light.{what}"),
            // A feeling, a note and what it only looks at: no outcome is told.
            _ => continue,
        };
        // A move beside its words goes with them, and is told as one of its own.
        for name in action["args"]["moves"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            fresh.did.push(Did {
                at_us: at_us + 2_000_000,
                ask: format!("{}-m", request.id),
                what: format!("move.{name}"),
                went: "did, your ask".into(),
            });
        }
        fresh.did.push(Did {
            at_us: at_us + 2_000_000,
            ask: request.id,
            what: of,
            went: "did, your ask".into(),
        });
    }
    (fresh, said)
}

/// `--story`'s file.
fn told(file: &[u8]) -> Result<Vec<Moment>, String> {
    let file: Value = serde_json::from_slice(file).map_err(|why| why.to_string())?;
    let read = |path: &Value| {
        let path = path.as_str().unwrap_or_default();
        std::fs::read(path).map_err(|why| format!("{path}: {why}"))
    };
    let (mut story, mut before, mut here_us) = (Vec::new(), None, None);
    for step in file["steps"].as_array().into_iter().flatten() {
        let at_us = BEGAN + step["at_s"].as_u64().unwrap_or(0) * 1_000_000;
        let name = step["picture"].as_str();
        let picture = match name {
            Some(name) => {
                let both = &file["pictures"][name];
                Some((read(&both[0])?, read(&both[1])?))
            }
            None => None,
        };
        here_us = (step["here"] == true).then(|| here_us.unwrap_or(at_us));
        let events = step["events"].as_array().into_iter().flatten();
        let moving = step["moving"].as_array().into_iter().flatten();
        let moving =
            moving.map(|name| read(&file["pictures"][name.as_str().unwrap_or_default()][0]));
        story.push(Moment {
            at_us,
            picture,
            moving: moving.collect::<Result<_, _>>()?,
            changed: before.is_some_and(|before| before != name),
            here_us,
            events: events
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            heard: step["heard"].as_str().map(str::to_owned),
            said: step["said"].as_str().map(str::to_owned),
            cut_at: step["cut_at"]
                .as_u64()
                .and_then(|at| u32::try_from(at).ok()),
            answered: match step["answered"].as_str() {
                Some("whole") => Some(Became::Answered),
                Some("cut") => Some(Became::Answered),
                _ => None,
            },
            record: step["record"].as_str().map(str::to_owned),
        });
        before = Some(name);
    }
    Ok(story)
}

async fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let given = |name: &str| {
        let at = args.iter().position(|arg| arg == name);
        at.and_then(|at| args.get(at + 1)).cloned()
    };
    let need = |name: &str| given(name).ok_or(format!("{name} is missing"));
    let env = |name: &str| std::env::var(name).map_err(|_| format!("{name} is not set"));
    let read = |path: &str| std::fs::read(path).map_err(|why| format!("{path}: {why}"));
    let picture = |name: &str| -> Result<(Vec<u8>, Vec<u8>), String> {
        let both = need(name)?;
        let (small, large) = both
            .split_once(',')
            .ok_or("two pictures, a comma between")?;
        Ok((read(small)?, read(large)?))
    };
    let opening = String::from_utf8(read(&need("--opening")?)?).map_err(|why| why.to_string())?;
    let story: Vec<Moment> = match given("--story") {
        Some(file) => told(&read(&file)?)?,
        None => {
            let (before, after) = (picture("--before")?, picture("--after")?);
            let steps: u64 = given("--steps")
                .map_or(Ok(60), |n| n.parse())
                .map_err(|_| "--steps")?;
            let moment = |n| Moment {
                at_us: BEGAN + n * 60_000_000,
                picture: Some(if n < steps / 3 {
                    before.clone()
                } else {
                    after.clone()
                }),
                moving: Vec::new(),
                changed: n == steps / 3,
                here_us: Some(BEGAN - 60_000_000),
                events: Vec::new(),
                heard: None,
                said: None,
                cut_at: None,
                answered: None,
                record: None,
            };
            (0..steps).map(moment).collect()
        }
    };
    let new_from = (story.iter().find(|moment| moment.changed)).map(|moment| moment.at_us);
    let mut out = std::fs::File::create(need("--out")?).map_err(|why| why.to_string())?;
    let route = Route {
        url: env("LOOK_READ_URL")?,
        model: env("HOUR_MODEL")?,
        extra: json!({"stream_options": {"include_usage": true}, "reasoning_effort": "none", "max_tokens": MOST, "temperature": pai_mind::model::REPLY_TEMPERATURE})
            .as_object()
            .cloned()
            .unwrap_or_default(),
        deepseek: false,
    };
    let model = Arc::new(OneAtATime {
        model: ChatModel::new(route, &env("LOOK_READ_KEY")?).map_err(|why| why.to_string())?,
        turn: Arc::new(Semaphore::new(1)),
        asked: Mutex::default(),
        given: Mutex::default(),
    });
    let given = |moment: &Moment| moment.heard.clone().zip(moment.record.clone());
    *model.given.lock().unwrap() = story.iter().find_map(given);
    let mut last_line = String::new();
    let mut stream = Stream::new(model.clone(), opening).marked("hour");
    let (mut fresh, mut failed) = (Fresh::default(), 0);
    // The last thing heard, so that the quiet since is told.
    fresh.worded = true;
    for (n, moment) in story.iter().enumerate() {
        let now_us = moment.at_us;
        let seen = sees(moment);
        let frame = moment.picture.iter().map(|(small, large)| Frame {
            at_us: now_us,
            jpeg: small.clone(),
            changed_pct: Some(if moment.changed { 8 } else { 0 }),
            large: Some(large.clone()),
        });
        let before = moment.moving.len() as u64;
        fresh
            .frames
            .extend((0..).zip(&moment.moving).map(|(n, small)| Frame {
                at_us: now_us - (before - n) * 333_000,
                jpeg: small.clone(),
                changed_pct: Some(8),
                large: None,
            }));
        fresh.frames.extend(frame);
        fresh.events.extend(moment.events.iter().cloned());
        if let Some(words) = &moment.heard {
            let line = format!("line-{n}");
            let told = json!({"line": line, "words": words, "called": {"open": true, "why": "name"}, (TURNED_TO_YOU): true});
            fresh.lines.push(told.to_string());
            fresh.line_ids.push(line.clone());
            fresh.worded = true;
            fresh.heard.push(Heard {
                at_us: now_us,
                line: line.clone(),
                read: words.clone(),
                text: words.clone(),
                to_lamp: Some(true),
            });
            if moment.record.is_none() {
                fresh.answered.push((line.clone(), Became::Answered));
            }
            last_line = line;
        }
        if let Some(words) = &moment.said {
            let ask = format!("answer-{n}");
            fresh.cut.extend(moment.cut_at.map(|at| (ask.clone(), at)));
            let line = json!({"text": words, "by": "lamp", "source": "reply", "cut": moment.cut_at.is_some(), "ask": ask});
            let line = serde_json::from_value(line).map_err(|why| why.to_string())?;
            fresh.said.push(Said::told(&line, now_us));
        }
        if let Some(became) = moment.answered {
            fresh.answered.push((last_line.clone(), became));
        }
        let mut came = stream.poll(now_us, &seen, std::mem::take(&mut fresh));
        // The step's own deadline is the stream's (`STEP_WITHIN`): this only ends a wait for a step that never began.
        for _ in 0..3_000 {
            if !came.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
            came = stream.poll(now_us, &seen, Fresh::default());
        }
        let mut row = json!({"n": n});
        for one in came {
            match one {
                Out::Step(step, _) => {
                    let (next, said) = comes_of(&model, &step, now_us).await;
                    fresh = next;
                    // A step begins as the one before it ends, with the picture of then.
                    let seen_us = step.seen_at_us.unwrap_or(BEGAN);
                    row["new_thing"] = json!(new_from.is_some_and(|from| seen_us >= from));
                    row["step"] = json!(step);
                    row["said"] = json!(said);
                }
                Out::Failed(_, why) => row["failed"] = json!(why),
                Out::Refused(_, why) => row["refused"] = json!(format!("{why:?}")),
                Out::Summarised(entries) => row["page"] = json!(entries),
                _ => {}
            }
        }
        failed = if row["step"].is_null() && row["refused"].is_null() {
            failed + 1
        } else {
            0
        };
        writeln!(out, "{row}").map_err(|why| why.to_string())?;
        if failed == 2 {
            return Err(format!("two steps in a row had no answer: {row}"));
        }
        if failed == 1 {
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    }
    let asked = model.asked.lock().unwrap();
    let last = asked.last().cloned().unwrap_or_default();
    writeln!(out, "{}", json!({"asks": asked.len(), "last": last})).map_err(|why| why.to_string())
}

fn main() -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    runtime.map_err(|why| why.to_string())?.block_on(run())
}
