//! The stream's model from the door (`pai-models`, `docs/models.md`): before each call it asks the
//! bus's `models/route` for its line, so one line in the door swaps its model at the next step, and
//! no rule about model names lives here. The chat client is made again only when the line changes,
//! and said in the journal. The door not answering keeps the last line, said once; with no line
//! yet, the call fails and says why. `--model` with `--model-base` is a fixed line, for a test or
//! the virtual lamp's scripted model, and the door is not asked.
use crate::route;
use pai_bus::Bus;
use pai_bus::service::{Client, Writer};
use pai_mind::model::{Ask, ChatModel, Model, Piece, Settings};
use pai_msgs::model_route::{self, Answer, From};
use std::io;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::mpsc;

/// This program's name in the door.
pub const PROGRAM: &str = "pai-thought";
/// The door's one unit.
pub const DOOR: &[Writer] = &[Writer::new("pai-models.service", "pai")];
/// How long the door is waited for before a call: it answers from two small files.
pub const WAIT: Duration = Duration::from_millis(300);

/// A program's line: its model, the base it asks it on (none: the settings' own), and where the
/// line came from, for the journal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub model: String,
    pub base: Option<String>,
    pub from: String,
}

/// The line in the door's answer, or why there is none.
pub fn line_of(answer: &Answer) -> Result<Line, String> {
    answer
        .check()
        .map_err(|error| format!("the door's answer: {error:?}"))?;
    if answer.program != PROGRAM {
        return Err(format!("the door answered for {}", answer.program));
    }
    let Some(model) = &answer.model else {
        return Err(format!("no line for {PROGRAM} in the door"));
    };
    Ok(Line {
        model: model.clone(),
        base: answer.base.clone(),
        from: match answer.from {
            From::Robot => "the door: the robot's line",
            From::Owner => "the door: the owner's line",
            From::None => "the door",
        }
        .to_owned(),
    })
}

/// Where the line comes from.
pub enum Source {
    /// The door, asked before each call.
    Door(Box<Mutex<Client>>),
    /// A fixed line (`--model` with `--model-base`).
    Fixed(Line),
}

impl Source {
    /// The door on `bus`, from its one unit.
    pub fn door(bus: &Bus, source: &str) -> io::Result<Self> {
        Ok(Self::Door(Box::new(Mutex::new(Client::new_private_from(
            bus,
            model_route::SERVICE,
            model_route::TYPE,
            source,
            DOOR,
        )?))))
    }
}

/// The stream's model: the door's line, asked before each call.
pub struct DoorModel {
    settings: Settings,
    key: String,
    source: Source,
    current: Mutex<Option<(Line, ChatModel)>>,
    unanswered: AtomicBool,
    calls: AtomicU64,
}

impl DoorModel {
    /// The model on `settings` (the voice's `second.json`, for the key and a line with no base).
    pub fn new(settings: Settings, source: Source) -> io::Result<Self> {
        let key = settings.key()?;
        Ok(Self {
            settings,
            key,
            source,
            current: Mutex::new(None),
            unanswered: AtomicBool::new(false),
            calls: AtomicU64::new(0),
        })
    }

    fn asked(&self) -> Result<Line, String> {
        match &self.source {
            Source::Fixed(line) => Ok(line.clone()),
            Source::Door(client) => {
                let n = self.calls.fetch_add(1, Ordering::Relaxed);
                let mut client = client
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let answer = client
                    .call(
                        &format!("route-{n}"),
                        &serde_json::json!({ "program": PROGRAM }),
                        WAIT,
                    )
                    .map_err(|error| format!("{}: {error}", model_route::SERVICE))?;
                let answer: Answer = serde_json::from_value(answer)
                    .map_err(|error| format!("the door's answer: {error}"))?;
                line_of(&answer)
            }
        }
    }

    /// The chat for this call: the door's line now, the client made again when it changed; the
    /// last line when the door doesn't answer; an error with none yet.
    pub fn chat(&self) -> Result<ChatModel, String> {
        let asked = self.asked();
        let mut current = self
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match asked {
            Ok(line) => {
                self.unanswered.store(false, Ordering::Relaxed);
                if current.as_ref().is_none_or(|(last, _)| *last != line) {
                    let route =
                        route::route(&self.settings, &line).map_err(|error| error.to_string())?;
                    let path = route::told_path(&route.url);
                    let chat = ChatModel::new(route, &self.key)
                        .map_err(|error| error.to_string())?
                        .telling_refusals();
                    eprintln!(
                        "pai-thought: the stream's model is {} on {path} ({})",
                        chat.told(),
                        line.from
                    );
                    *current = Some((line, chat));
                }
            }
            Err(why) => {
                if current.is_none() {
                    return Err(format!("no model to ask: {why}"));
                }
                if !self.unanswered.swap(true, Ordering::Relaxed) {
                    eprintln!("pai-thought: the door didn't answer ({why}): its last line is kept");
                }
            }
        }
        Ok(current
            .as_ref()
            .map(|(_, chat)| chat.clone())
            .expect("a line is held"))
    }
}

impl Model for DoorModel {
    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        match self.chat() {
            Ok(chat) => chat.ask(ask),
            Err(why) => {
                let (tx, rx) = mpsc::channel(1);
                let _ = tx.try_send(Piece::Failed(why));
                rx
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::caller::Caller;
    use pai_bus::service::Server;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;

    const THOUGHT: Writer = Writer::new("pai-thought.service", "root");
    /// The door as root: a test has no `pai` user to name (`day.rs` names memory so too).
    const TEST_DOOR: &[Writer] = &[Writer::new("pai-models.service", "root")];

    fn settings(dir: &std::path::Path) -> Settings {
        let key = dir.join("key");
        std::fs::write(&key, "k").unwrap();
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
        serde_json::from_value(json!({
            "llm_base_url": "https://voice.example/v1",
            "llm_model": "the-voices-own",
            "llm_credential_file": key,
        }))
        .unwrap()
    }

    fn client(bus: &Bus) -> Client {
        Client::new_private_from_naming(
            bus,
            model_route::SERVICE,
            model_route::TYPE,
            "thought",
            TEST_DOOR,
            Box::new(|_| {
                Some(Caller {
                    pid: std::process::id(),
                    uid: 0,
                    unit: Some("pai-models.service".to_owned()),
                })
            }),
        )
        .unwrap()
    }

    /// Through a real bus: the door's line is asked before each call, a new line swaps the model
    /// at the next call, and a door that stops answering keeps the last line.
    #[test]
    fn each_call_asks_the_door_and_a_swapped_line_takes_the_next_call() {
        let root = std::path::PathBuf::from(format!("/tmp/ltm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut server = Server::bind_private_for_test(
            &bus,
            model_route::SERVICE,
            model_route::TYPE,
            "models",
            &[THOUGHT],
            Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(THOUGHT.unit.into()),
            },
        )
        .unwrap();
        let door = std::thread::spawn(move || {
            for (model, from) in [("qwen/a", "robot"), ("qwen/b", "owner")] {
                let Ok(Some(request)) = server.recv(Duration::from_secs(5)) else {
                    return;
                };
                assert_eq!(request.body["program"], PROGRAM);
                let answer = json!({"program": PROGRAM, "model": model, "base": "https://x.example/v1", "from": from});
                server.reply(request, Ok(answer)).unwrap();
            }
        });
        let model = DoorModel::new(
            settings(&root),
            Source::Door(Box::new(Mutex::new(client(&bus)))),
        )
        .unwrap();
        assert!(model.chat().unwrap().told().contains("qwen/a"));
        assert!(model.chat().unwrap().told().contains("qwen/b"));
        door.join().unwrap();
        // The door is gone: the last line is kept.
        assert!(model.chat().unwrap().told().contains("qwen/b"));
        // With no line yet and no door, there is nothing to ask.
        let alone = DoorModel::new(
            settings(&root),
            Source::Door(Box::new(Mutex::new(client(&bus)))),
        )
        .unwrap();
        match alone.chat() {
            Err(why) => assert!(why.contains("no model to ask"), "{why}"),
            Ok(_) => panic!("a model with no line and no door"),
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_doors_answer_is_this_programs_line_or_none() {
        let line = line_of(
            &serde_json::from_value(
                json!({"program": PROGRAM, "model": "m", "base": null, "from": "owner"}),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!((line.model.as_str(), line.base), ("m", None));
        assert_eq!(line.from, "the door: the owner's line");
        let none: Answer = serde_json::from_value(
            json!({"program": PROGRAM, "model": null, "base": null, "from": "none"}),
        )
        .unwrap();
        assert!(line_of(&none).unwrap_err().contains("no line"));
        let other: Answer = serde_json::from_value(
            json!({"program": "pai-mind", "model": "m", "base": null, "from": "robot"}),
        )
        .unwrap();
        assert!(line_of(&other).is_err());
    }
}
