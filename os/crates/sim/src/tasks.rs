//! `pai-sim run DIR --tasks`: a STAND-IN for pai-tasks, so a computer's
//! `agent.task` can be tried on the virtual lamp with the real pai-control
//! (docs/control.md, "A task for the lamp's agent"). No agent runs: each task
//! gets two scripted steps on the virtual bus (`tasks/step`) and then ends
//! (`tasks/status`, settled `idle`), and every word it says is
//! [`STAND_IN`]. Product tasks do not accept this route.
//!
//! It answers pai-control's requests as pai-tasks does, on
//! `DIR/tasks/request.sock` (`status`, `targets`) and `DIR/tasks/app.sock`
//! (`prepare`, `confirm`), one JSON line each way; and `status` and
//! `targets` on the bus's private `tasks/status` and `tasks/targets` too,
//! as pai-tasks serves them to `pai-control.service` (#11774), pai-sim
//! named in its parts' table as standing in for `pai-tasks.service`.
//!
//! Brain v3's mind is answered as pai-tasks answers it (its `bus_tasks.rs`,
//! `MIND_OPS`): `tasks/status` and `tasks/prepare` on the bus, and the
//! `tasks/run` goal, a `confirm` of what was prepared ([`run`]). Each run
//! ends with one `robot/outcome` of the tasks (`what: run`), whose `ask` is
//! the goal's call id and whose `cause` is the confirm's: `did` once the
//! scripted news has ended, `dropped` with the code of a refused confirm.
use pai_bus::Bus;
use pai_msgs::{StepKind, TaskProgress, TaskSettled, TaskStatus, TaskStep};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

mod run;

/// What the stand-in says in every answer a team sees.
pub const STAND_IN: &str = "stand-in brain on the virtual lamp: no real agent ran";
/// Its store's id, as pai-tasks names a store.
const STORE: &str = "57a7d1e0000000000000000000000000";
const SESSION: &str = "virtual-lamp";

/// Whether `pai-sim run` was asked for the stand-in.
pub fn wanted(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--tasks")
}

/// Whether `pai-sim run` was told the REAL pai-tasks runs beside it (`--tasks-outside`, the container: tools/virtual-lamp/entrypoint.sh starts it on
/// `DIR/tasks/{request,app,voice}.sock`): no stand-in then, but pai-control is given the same `--tasks-dir`.
pub fn outside(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--tasks-outside")
}

/// Its sockets' folder, which pai-control is given as `--tasks-dir`.
pub fn folder(lamp: &Path) -> PathBuf {
    lamp.join("tasks")
}

#[derive(Default)]
struct Store {
    revision: u64,
    next: u64,
    prepared: HashMap<u64, (String, String)>,
}

/// pai-control, the caller of the two reads, as pai-tasks' table names it.
const CONTROL: pai_bus::Writer = pai_bus::Writer::new("pai-control.service", "pai");
/// Brain v3's mind, the caller of its three ops, as pai-tasks admits it today
/// (`bus_tasks.rs`, `writers`: `pai-mind.service` runs as root).
const MIND: pai_bus::Writer = pai_bus::Writer::new("pai-mind.service", "root");

/// Serves both sockets until pai-sim ends; the tasks' news on `bus`, and the
/// mind's runs' `robot/outcome` on `outcomes` (the scene's clock's bus, when
/// the lamp runs on one, else `bus` again).
pub fn serve(folder: &Path, bus: &Bus, outcomes: &Bus) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let listen = |name: &str| -> io::Result<UnixListener> {
        let path = folder.join(name);
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path)?;
        listener.set_nonblocking(true)?;
        Ok(listener)
    };
    let (public, app) = (listen("request.sock")?, listen("app.sock")?);
    let mut doors = Doors::bind(
        outcomes,
        |name, type_name, callers| {
            pai_bus::service::Server::bind_private(bus, name, type_name, "tasks", callers)
        },
        |callers| pai_bus::action::Server::bind_private(bus, RUN, RUN_TYPE, "tasks", callers),
    );
    if !doors.reads.is_empty() || doors.runs.is_some() {
        crate::units::standing_in("pai-tasks.service", "pai");
    }
    // The doors take only the callers pai-sim's parts' table names, and only a `sim-paths` build
    // names them: without it the mind's `tasks/prepare` and `tasks/run` are refused or unanswered
    // with no line here (`timed_out` or `unavailable`, scene 11, #11876).
    if !cfg!(feature = "sim-paths") {
        eprintln!(
            "pai-sim: --tasks: built without `sim-paths`, so the mind's asks of the tasks (tasks/prepare, \
             tasks/run) are not answered; build every program with `--features pai-bus/sim-paths,pai-sim/sim-paths`"
        );
    }
    let store = Arc::new(Mutex::new(Store {
        next: 1,
        ..Store::default()
    }));
    let steps = Arc::new(Mutex::new(bus.publisher_declared(
        TaskStep::TOPIC,
        &TaskStep::declaration(),
        "tasks",
    )?));
    let status = Arc::new(Mutex::new(bus.publisher_declared(
        TaskStatus::TOPIC,
        &TaskStatus::declaration(),
        "tasks",
    )?));
    loop {
        let mut idle = true;
        if doors.tick(&store, &steps, &status) {
            idle = false;
        }
        for (listener, on_app) in [(&public, false), (&app, true)] {
            if let Ok((stream, _)) = listener.accept() {
                idle = false;
                let (store, steps, status) = (store.clone(), steps.clone(), status.clone());
                std::thread::spawn(move || {
                    let _ = answer(stream, on_app, &store, &steps, &status);
                });
            }
        }
        if idle {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// The `tasks/run` goal, as pai-tasks binds it.
const RUN: &str = "tasks/run";
const RUN_TYPE: &str = "pai_msgs/TasksRun";

/// The stand-in's doors on the bus: each op's server and whether its route is
/// trusted, and the mind's `tasks/run`.
struct Doors {
    reads: Vec<(pai_bus::service::Server, bool)>,
    runs: Option<run::Door>,
}

impl Doors {
    /// The ops on the bus, as pai-tasks binds them (its `bus_tasks.rs`:
    /// `tasks/<op>`, `pai_msgs/Tasks<Op>`), each taken only from its callers
    /// as the table names them: pai-control's two reads, and the mind's status
    /// and prepare, of which only the prepare is on a trusted route; and the
    /// mind's `tasks/run`. A door that can't be bound is said and left out.
    fn bind(
        outcomes: &Bus,
        service: impl Fn(&str, &str, &[pai_bus::Writer]) -> io::Result<pai_bus::service::Server>,
        action: impl FnOnce(&[pai_bus::Writer]) -> io::Result<pai_bus::action::Server>,
    ) -> Self {
        let mut reads = Vec::new();
        for (op, callers, trusted) in [
            ("status", &[CONTROL, MIND][..], false),
            ("targets", &[CONTROL][..], false),
            ("prepare", &[MIND][..], true),
        ] {
            let type_name = format!("pai_msgs/Tasks{}{}", op[..1].to_ascii_uppercase(), &op[1..]);
            match service(&format!("tasks/{op}"), &type_name, callers) {
                Ok(server) => reads.push((server, trusted)),
                Err(error) => {
                    eprintln!("pai-sim: --tasks: tasks/{op} is not served on the bus: {error}")
                }
            }
        }
        let runs = match action(&[MIND]).and_then(|server| run::Door::new(server, outcomes)) {
            Ok(door) => Some(door),
            Err(error) => {
                eprintln!("pai-sim: --tasks: {RUN} is not served on the bus: {error}");
                None
            }
        };
        Self { reads, runs }
    }

    /// One look at every door. Whether anything was done.
    fn tick(
        &mut self,
        store: &Mutex<Store>,
        steps: &Arc<Mutex<pai_bus::Publisher>>,
        status: &Arc<Mutex<pai_bus::Publisher>>,
    ) -> bool {
        let mut busy = false;
        for (server, trusted) in &mut self.reads {
            if let Ok(Some(request)) = server.recv(Duration::ZERO) {
                busy = true;
                let mut asked = request.body.clone();
                if let (Some(fields), Some(op)) = (
                    asked.as_object_mut(),
                    request.header.topic.rsplit('/').nth(1),
                ) {
                    fields.entry("op").or_insert(json!(op));
                }
                let answer = reply(&asked, *trusted, store, |_, _| {});
                let answer = refused_as_code(answer);
                // Said for every ask that reaches a door: a prepare that never shows here was
                // refused by the bus before it (no caller named, a build without `sim-paths`).
                match &answer {
                    Ok(_) => eprintln!(
                        "pai-sim: --tasks: {} answered",
                        request.header.topic.trim_end_matches("/request")
                    ),
                    Err(code) => {
                        eprintln!(
                            "pai-sim: --tasks: {} refused: {code}",
                            request.header.topic.trim_end_matches("/request")
                        )
                    }
                }
                let _ = server.reply(request, answer);
            }
        }
        if let Some(door) = &mut self.runs {
            busy |= door.tick(store, steps, status);
        }
        busy
    }
}

fn answer(
    stream: UnixStream,
    on_app: bool,
    store: &Mutex<Store>,
    steps: &Arc<Mutex<pai_bus::Publisher>>,
    status: &Arc<Mutex<pai_bus::Publisher>>,
) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line)?;
    let request: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
    let reply = reply(&request, on_app, store, |task, text| {
        tell(task, text, steps.clone(), status.clone(), || {})
    });
    writeln!(&stream, "{reply}")
}

/// One request's answer: pai-tasks' shapes, its route's rule (prepare and
/// confirm only on a trusted route: the app socket, or the mind's prepare
/// and run on the bus), and `started` called for a confirmed task.
fn reply(
    request: &Value,
    on_app: bool,
    store: &Mutex<Store>,
    started: impl FnOnce(u64, String),
) -> Value {
    let mut store = store.lock().expect("store");
    let refused =
        |code: &str, message: &str| json!({"ok": false, "error": code, "message": message});
    match request["op"].as_str() {
        Some("status") => json!({"ok": true, "store_id": STORE, "revision": store.revision,
            "summary": {"store_id": STORE, "revision": store.revision, "session_id": SESSION, "note": STAND_IN}}),
        Some("targets") => {
            json!({"ok": true, "targets": [{"alias": "lamp", "engine": "openclaw", "note": STAND_IN}]})
        }
        Some("prepare" | "confirm") if !on_app => {
            refused("untrusted", "This operation requires pai-control's route.")
        }
        Some("prepare") => {
            let Some(text) = request["text"]
                .as_str()
                .filter(|text| !text.trim().is_empty())
            else {
                return refused("bad_text", "Task text or provisioned target is not valid.");
            };
            let id = store.next;
            store.next += 1;
            store.revision += 1;
            let digest = format!("stand-in-{id}");
            store.prepared.insert(id, (digest.clone(), text.to_owned()));
            json!({"ok": true, "id": id, "prepared_digest": digest, "store_id": STORE, "revision": store.revision})
        }
        Some("confirm") => {
            let id = request["id"].as_u64().unwrap_or(0);
            match store.prepared.remove(&id) {
                Some((digest, text)) if request["prepared_digest"] == digest.as_str() => {
                    store.revision += 1;
                    started(id, text);
                    json!({"ok": true, "id": id, "queued": true, "prepared_digest": digest, "store_id": STORE, "revision": store.revision})
                }
                _ => refused(
                    "stale_confirmation",
                    "The exact prepared task needs a fresh spoken confirmation.",
                ),
            }
        }
        _ => refused(
            "not_on_this_route",
            "The stand-in answers pai-control only.",
        ),
    }
}

/// An answer as pai-tasks gives it on the bus: a refusal is its code alone
/// (its `bus_tasks.rs`, `services`), never its words.
fn refused_as_code(answer: Value) -> Result<Value, String> {
    if answer["ok"] == false {
        Err(answer["error"].as_str().unwrap_or("refused").to_owned())
    } else {
        Ok(answer)
    }
}

/// The task's news, scripted: the task working on `tasks/status` at once, a
/// call at 1 s, a reply at 2 s, the end at 3 s (settled, none working), then
/// `ended` called. So a reader of `tasks/status` (`pai-world`'s
/// `tasks_running`) sees the work begin and end, as pai-tasks' watch says it.
fn tell(
    task: u64,
    text: String,
    steps: Arc<Mutex<pai_bus::Publisher>>,
    status: Arc<Mutex<pai_bus::Publisher>>,
    ended: impl FnOnce() + Send + 'static,
) {
    std::thread::spawn(move || {
        let now_ms = || {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0)
        };
        let asked: String = text.chars().take(80).collect();
        let _ = status.lock().expect("status").publish_json(
            pai_ipc::monotonic_us(),
            &TaskStatus {
                store_id: STORE.to_owned(),
                run: 1,
                tasks: vec![TaskProgress {
                    task,
                    engine: "openclaw".to_owned(),
                    state: pai_msgs::AgentState::Working,
                    working_s: Some(0),
                    last_active_unix_ms: None,
                    read_unix_ms: now_ms(),
                    changes: 0,
                    changed: false,
                    new_share: 0.0,
                    signs: Vec::new(),
                    signs_seen: Vec::new(),
                }],
                unread: Vec::new(),
                settled: Vec::new(),
            },
        );
        let step = |n: u32, kind: StepKind, tool: &str, args: String, result: String| TaskStep {
            task,
            engine: "openclaw".to_owned(),
            n,
            at_unix_ms: now_ms(),
            kind,
            tool: tool.to_owned(),
            args,
            result,
            ok: Some(true),
            store_id: Some(STORE.to_owned()),
        };
        std::thread::sleep(Duration::from_secs(1));
        let _ = steps.lock().expect("steps").publish_json(
            pai_ipc::monotonic_us(),
            &step(
                1,
                StepKind::Call,
                "stand_in",
                asked.clone(),
                STAND_IN.to_owned(),
            ),
        );
        std::thread::sleep(Duration::from_secs(1));
        let _ = steps.lock().expect("steps").publish_json(
            pai_ipc::monotonic_us(),
            &step(
                2,
                StepKind::Reply,
                "",
                String::new(),
                format!("{STAND_IN}. You asked: {asked}"),
            ),
        );
        std::thread::sleep(Duration::from_secs(1));
        let _ = status.lock().expect("status").publish_json(
            pai_ipc::monotonic_us(),
            &TaskStatus {
                store_id: STORE.to_owned(),
                run: 1,
                tasks: Vec::new(),
                unread: Vec::new(),
                settled: vec![TaskSettled {
                    task,
                    engine: "openclaw".to_owned(),
                    state: pai_msgs::AgentState::Idle,
                    settled: true,
                    at_unix_ms: now_ms(),
                }],
            },
        );
        ended();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The run's news on `tasks/status`: the task working at once, then none working and it settled, then `ended`. A
    /// reader of the kept value (`pai-world`'s `tasks_running`) sees the work begin and end (#11876, the System 2 arrows).
    #[test]
    fn a_runs_news_says_it_working_then_settled_before_it_ends() {
        let root = crate::test_root().join(format!("lsm-task-news-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let publisher = |topic: &str, declaration| {
            Arc::new(Mutex::new(
                bus.publisher_declared(topic, &declaration, "tasks")
                    .unwrap(),
            ))
        };
        let steps = publisher(TaskStep::TOPIC, TaskStep::declaration());
        let status = publisher(TaskStatus::TOPIC, TaskStatus::declaration());
        let mut read = bus
            .subscribe_typed(TaskStatus::TOPIC, "test_status", TaskStatus::TYPE)
            .unwrap();
        let (ended, end) = std::sync::mpsc::channel();
        tell(7, "tidy my notes".to_owned(), steps, status, move || {
            let _ = ended.send(());
        });
        let mut said = Vec::new();
        while said.len() < 2 {
            let message = read
                .recv(Duration::from_secs(10))
                .unwrap()
                .expect("the task's news on tasks/status");
            said.push(message.parse::<TaskStatus>().unwrap());
        }
        let working = &said[0];
        assert_eq!(working.tasks.len(), 1);
        assert_eq!(
            (working.tasks[0].task, working.tasks[0].state),
            (7, pai_msgs::AgentState::Working)
        );
        assert!(working.settled.is_empty());
        let done = &said[1];
        assert!(done.tasks.is_empty(), "none working at the end");
        assert_eq!(done.settled.len(), 1);
        assert_eq!(done.settled[0].task, 7);
        end.recv_timeout(Duration::from_secs(5))
            .expect("ended after its news");
        for news in &said {
            news.check().unwrap();
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_stand_in_answers_as_lamp_tasks_and_starts_only_what_was_prepared_on_the_app_socket() {
        let store = Mutex::new(Store {
            next: 1,
            ..Store::default()
        });
        let none = |_: u64, _: String| panic!("nothing starts");
        let status = reply(&json!({"op": "status"}), false, &store, none);
        assert_eq!(status["summary"]["session_id"], SESSION);
        let targets = reply(&json!({"op": "targets"}), false, &store, none);
        assert_eq!(targets["targets"][0]["engine"], "openclaw");
        // Prepare and confirm: the app socket's alone.
        let public = reply(&json!({"op": "prepare", "text": "x"}), false, &store, none);
        assert_eq!(public["ok"], false);
        let prepared = reply(
            &json!({"op": "prepare", "text": "tidy my notes"}),
            true,
            &store,
            none,
        );
        let (id, digest) = (
            prepared["id"].as_u64().unwrap(),
            prepared["prepared_digest"].clone(),
        );
        let wrong = reply(
            &json!({"op": "confirm", "id": id, "prepared_digest": "other"}),
            true,
            &store,
            none,
        );
        assert_eq!(wrong["error"], "stale_confirmation");
        // The wrong digest let it go: prepared again, then confirmed.
        let prepared = reply(
            &json!({"op": "prepare", "text": "tidy my notes"}),
            true,
            &store,
            none,
        );
        let (id, digest2) = (
            prepared["id"].as_u64().unwrap(),
            prepared["prepared_digest"].clone(),
        );
        assert_ne!(digest, digest2);
        let mut started = None;
        let confirmed = reply(
            &json!({"op": "confirm", "id": id, "prepared_digest": digest2}),
            true,
            &store,
            |task, text| started = Some((task, text)),
        );
        assert_eq!(confirmed["ok"], true);
        assert_eq!(started, Some((id, "tidy my notes".to_owned())));
    }
}
