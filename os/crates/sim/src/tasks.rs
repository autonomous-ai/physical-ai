//! `pai-sim run DIR --tasks`: a STAND-IN for pai-tasks, so a computer's
//! `agent.task` can be tried on the virtual lamp with the real pai-control
//! (docs/control.md, "A task for the lamp's agent"). No agent runs: each task
//! takes up one scripted tool on the virtual bus (`agent/step`) and then ends
//! (`tasks/status`, settled `idle`), told as the work there is on
//! `tasks/progress` too, by which `pai-act` knows whose acts are asked for
//! (contract 0.184); and every word it says is
//! [`STAND_IN`]. Product tasks do not accept this route.
//!
//! It answers pai-control's requests as pai-tasks does, on
//! `DIR/tasks/request.sock` (`status`, `targets`) and `DIR/tasks/app.sock`
//! (`prepare`, `confirm`), one JSON line each way; and `status` and
//! `targets` on the bus's private `tasks/status` and `tasks/targets` too,
//! as pai-tasks serves them to `pai-control.service` (#11774), pai-sim
//! named in its parts' table as standing in for `pai-tasks.service`.
//!
//! Brain v3's minds are answered as pai-tasks answers them (its `bus_tasks.rs`):
//! work is asked for on `tasks/request` ([`run`]). Each run ends with one end of
//! the tasks (`what: run`) under its ask's id: `did` once the scripted news has
//! ended, `cut` when it was stopped, `dropped` with the code of a refusal.
//!
//! A person's stop is answered too (`tasks_now`, `get_task`, `stop`), and ends
//! the work it names. `--tasks-for SECONDS` makes each task last so long, in
//! place of [`LASTS`], so there is something to stop, and `--tasks-stop-after
//! SECONDS` confirms a stop only so much later. With `--tasks-fail` each task that
//! isn't stopped ends as one its agent couldn't do. With `--tasks-in-turn` its agent does
//! one at a time, as OpenClaw, Codex and Claude Code do on the lamp: the next `waits_for` its
//! `turn` until all asked for before it are over.
use pai_bus::Bus;
use pai_msgs::{
    AgentStep, AgentStepKind, OFFICE, TaskProgress, TaskSettled, TaskStatus, TaskWork,
    TasksProgress, WaitsFor, WorkStatus,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod run;

/// What the stand-in says in every answer a team sees.
pub const STAND_IN: &str = "stand-in brain on the virtual lamp: no real agent ran";
/// Its store's id, as pai-tasks names a store.
const STORE: &str = "57a7d1e0000000000000000000000000";
const SESSION: &str = "virtual-lamp";
/// How often the work there is is told while nothing in it changes.
const TOLD_EVERY_US: u64 = 1_000_000;
/// How long a task's scripted news goes on.
pub const LASTS: Duration = Duration::from_secs(3);

/// Whether `pai-sim run` was asked for the stand-in.
pub fn wanted(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--tasks")
}

/// What the scripted agent is like.
#[derive(Clone, Debug)]
pub struct Agent {
    /// How long each task lasts: `--tasks-for SECONDS`, else [`LASTS`].
    pub lasts: Duration,
    /// How long after a stop its work ends: `--tasks-stop-after SECONDS`, as an agent that is slow to
    /// confirm it; the stop's own ask then has no answer. Else at once.
    pub stop_after: Duration,
    /// Each task ends as one it couldn't do: `--tasks-fail`.
    pub fails: bool,
    /// What it answers as a task ends: the words of `--tasks-answer FILE`.
    pub answer: Option<String>,
    /// It does one task at a time: `--tasks-in-turn`.
    pub in_turn: bool,
}

impl Default for Agent {
    fn default() -> Self {
        Self {
            lasts: LASTS,
            stop_after: Duration::ZERO,
            fails: false,
            answer: None,
            in_turn: false,
        }
    }
}

impl Agent {
    pub fn of(args: &[String]) -> io::Result<Self> {
        let is = |name: &str| args.iter().any(|arg| arg == name);
        let after = |name: &str| args.get(args.iter().position(|arg| arg == name)? + 1);
        let seconds = |name: &str| after(name)?.parse().ok().map(Duration::from_secs);
        Ok(Self {
            lasts: seconds("--tasks-for").unwrap_or(LASTS),
            stop_after: seconds("--tasks-stop-after").unwrap_or_default(),
            fails: is("--tasks-fail"),
            answer: after("--tasks-answer")
                .map(std::fs::read_to_string)
                .transpose()?,
            in_turn: is("--tasks-in-turn"),
        })
    }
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
    /// The work prepared: its digest, its words and who asked for it.
    prepared: HashMap<u64, (String, String, Option<String>)>,
    /// The work started: its words and where it stands.
    started: BTreeMap<u64, Work>,
    agent: Agent,
    /// The agent on [`OFFICE`] that new work goes to, when a person chose it.
    office_agent: Option<String>,
    /// `tasks/progress`, and the bus whose clock its times are on.
    progress: Option<(pai_bus::Publisher, Bus)>,
    /// The work it told last, and when.
    told: Vec<TaskWork>,
    told_us: Option<u64>,
}

impl Store {
    /// Tells the work there is on `tasks/progress`: when anything in it changed, and each second as it
    /// stands, as pai-tasks does (its `REPORT_EVERY`): a reader takes one it hasn't heard for a while as gone.
    fn tell_work(&mut self) {
        let Some((progress, clock)) = &mut self.progress else {
            return;
        };
        let work = (self.started.iter()).map(|(id, work)| work.told(*id));
        let mut tasks: Vec<_> = work.collect();
        let now_us = clock.now().monotonic_us;
        // As on the lamp, date the first observation of the end, once.
        for job in &mut tasks {
            if matches!(
                job.status,
                WorkStatus::Done | WorkStatus::Stopped | WorkStatus::Failed
            ) {
                job.ended_boot_ms = self
                    .told
                    .iter()
                    .find(|last| last.id == job.id && last.status == job.status)
                    .and_then(|last| last.ended_boot_ms)
                    .or_else(|| {
                        if clock.this_boot() == Some(crate::scene::BOOT_ID) {
                            Some(now_us / 1000)
                        } else {
                            pai_msgs::task_boot_ms()
                        }
                    });
            }
        }
        let lately =
            (self.told_us).is_some_and(|at_us| now_us.saturating_sub(at_us) < TOLD_EVERY_US);
        if lately && tasks == self.told {
            return;
        }
        let said = TasksProgress {
            store_id: STORE.to_owned(),
            since_us: None,
            tasks,
        };
        let told = said.check().is_ok() && (progress.publish_json(now_us, &said)).is_ok();
        if !told {
            eprintln!("pai-sim: --tasks: the work there is was not told");
        }
        (self.told, self.told_us) = (said.tasks, Some(now_us));
    }
}

/// One task that was started.
#[derive(Clone, Debug)]
struct Work {
    text: String,
    /// Memory's id of who asked for it.
    person: Option<String>,
    /// The line that asked for it, and when that ended: when it was started, for one with no line.
    cause: Option<String>,
    line_us: u64,
    /// The skill it runs, when it is one.
    skill: Option<String>,
    /// Where it is done, as `status` names the place.
    on: Option<String>,
    /// The ask that started it.
    ask: Option<String>,
    /// They asked to be told as it ends.
    tell: bool,
    then: Option<pai_msgs::TaskAnswer>,
    for_person: Option<String>,
    agent: Agent,
    /// How the work stands that its agent has to end before it begins with this.
    before: Vec<Arc<AtomicU8>>,
    /// [`GOING`], [`STOPPED`], [`ENDED`] or [`FAILED`], set once.
    stands: Arc<AtomicU8>,
    /// Whoever asked for it was told that it ended (contract 0.261).
    heard: Arc<AtomicBool>,
}

const GOING: u8 = 0;
const STOPPED: u8 = 1;
const ENDED: u8 = 2;
const FAILED: u8 = 3;
/// The number of the one word each work of its own ends with (`TaskWork::untold`).
const LAST_WORD: u64 = 1;

impl Work {
    fn going(&self) -> bool {
        self.stands.load(Ordering::Acquire) == GOING
    }

    /// Whether it hasn't begun, as its agent is still at work asked for before it.
    fn waits(&self) -> bool {
        let going = |stands: &Arc<AtomicU8>| stands.load(Ordering::Acquire) == GOING;
        self.going() && self.before.iter().any(going)
    }

    /// Whether whoever asked for it is owed a word: only a successful answer takes the delivery mode.
    /// Failures go to the caller even when no spoken answer was requested.
    fn owed(&self) -> bool {
        if self.heard.load(Ordering::Acquire) {
            return false;
        }
        match self.stands.load(Ordering::Acquire) {
            ENDED => self.then.map_or(self.cause.is_some(), |mode| {
                mode != pai_msgs::TaskAnswer::Silent
            }),
            FAILED => self.cause.is_some(),
            _ => false,
        }
    }

    /// Its agent's answer, whole, once it ended by itself.
    fn answered(&self) -> Option<&str> {
        let ended = [ENDED, FAILED].contains(&self.stands.load(Ordering::Acquire));
        let answer = self.agent.answer.as_deref();
        answer.map(str::trim).filter(|_| ended)
    }

    /// Itself as `tasks/progress` tells it.
    fn told(&self, id: u64) -> TaskWork {
        TaskWork {
            id,
            status: match self.stands.load(Ordering::Acquire) {
                GOING => WorkStatus::Started,
                STOPPED => WorkStatus::Stopped,
                FAILED => WorkStatus::Failed,
                _ => WorkStatus::Done,
            },
            waits_for: self.waits().then_some(WaitsFor::Turn),
            blocked_by: None,
            ask: self.ask.clone(),
            line_us: self.line_us,
            cause: self.cause.clone(),
            skill: self.skill.clone(),
            person: self.person.clone(),
            on: self.on.clone(),
            goal: Some(self.text.chars().take(80).collect()),
            note: self.answered().and_then(TaskWork::shown),
            why: None,
            untold: self.owed().then_some(LAST_WORD),
            asks: None,
            tell: self.tell,
            then: self.then,
            ended_boot_ms: None,
            for_person: self.for_person.clone(),
            stop_requested: false,
        }
    }

    /// Ends it `so`, if nothing ended it before.
    fn end(&self, so: u8) -> bool {
        self.stands
            .compare_exchange(GOING, so, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

/// pai-control, the caller of the two reads, as pai-tasks' table names it.
const CONTROL: pai_bus::Writer = pai_bus::Writer::new("pai-control.service", "pai");
/// The action layer, the caller of its ops for Brain v3's minds, as pai-tasks admits it
/// (`bus_tasks.rs`, `writers`).
const ACT: pai_bus::Writer = pai_bus::Writer::new("pai-act.service", "pai");
/// The talker, for `status {of: computer}`, and to say that somebody heard how their work ended.
const MIND: pai_bus::Writer = pai_bus::Writer::new("pai-mind.service", "pai");

/// Serves both sockets until pai-sim ends; the tasks' news on `bus`, and the
/// mind's runs' `act/progress` on `outcomes` (the scene's clock's bus, when
/// the lamp runs on one, else `bus` again).
pub fn serve(folder: &Path, bus: &Bus, outcomes: &Bus, agent: Agent) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let listen = |name: &str| -> io::Result<UnixListener> {
        let path = folder.join(name);
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path)?;
        listener.set_nonblocking(true)?;
        Ok(listener)
    };
    let (public, app) = (listen("request.sock")?, listen("app.sock")?);
    let mut doors = Doors::bind(outcomes, |name, type_name, callers| {
        pai_bus::service::Server::bind_private(bus, name, type_name, "tasks", callers)
    });
    if !doors.reads.is_empty() || doors.runs.is_some() {
        crate::units::standing_in("pai-tasks.service", "pai");
    }
    // On the outcomes' bus: `pai-act`, which reads it, hears the scene's clock alone on one.
    let mut progress = outcomes.publisher_declared(
        TasksProgress::TOPIC,
        &TasksProgress::declaration(),
        "tasks",
    )?;
    if outcomes.this_boot() == Some(crate::scene::BOOT_ID) {
        progress.stamp_monotonic_clock();
    }
    let store = Arc::new(Mutex::new(Store {
        next: 1,
        agent,
        progress: Some((progress, outcomes.clone())),
        ..Store::default()
    }));
    let steps = Arc::new(Mutex::new(bus.publisher_declared(
        AgentStep::TOPIC,
        &AgentStep::declaration(),
        "tasks",
    )?));
    let status = Arc::new(Mutex::new(bus.publisher_declared(
        TaskStatus::TOPIC,
        &TaskStatus::declaration(),
        "tasks",
    )?));
    loop {
        let mut idle = true;
        // What ended, or was stopped, since the last look.
        store.lock().expect("store").tell_work();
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

/// The stand-in's doors on the bus: each op's server and whether its route is
/// trusted, and what the minds ask for.
struct Doors {
    reads: Vec<(pai_bus::service::Server, bool)>,
    runs: Option<run::Door>,
}

impl Doors {
    /// The ops on the bus, as pai-tasks binds them (its `bus_tasks.rs`:
    /// `tasks/<op>`, `pai_msgs/Tasks<Op>`), each taken only from its callers
    /// as the table names them: pai-control's two reads, the talker's read and its word that
    /// somebody heard how their work ended, and the
    /// action layer's status, the three of a stop and where work goes, of
    /// which only the stop and a change of the last are on a trusted
    /// route. A door that can't be bound is said and left out.
    fn bind(
        outcomes: &Bus,
        service: impl Fn(&str, &str, &[pai_bus::Writer]) -> io::Result<pai_bus::service::Server>,
    ) -> Self {
        let mut reads = Vec::new();
        for (op, callers, trusted) in [
            ("status", &[CONTROL, ACT][..], false),
            ("targets", &[CONTROL, ACT, MIND][..], false),
            ("remote_default", &[ACT][..], true),
            ("remote_default_clear", &[ACT][..], true),
            ("tasks_now", &[ACT][..], false),
            ("get_task", &[ACT][..], false),
            ("stop", &[ACT][..], true),
            ("work_told", &[MIND][..], true),
            ("read", &[MIND][..], true),
        ] {
            let camel = |part: &str| format!("{}{}", part[..1].to_ascii_uppercase(), &part[1..]);
            let type_name = format!(
                "pai_msgs/Tasks{}",
                op.split('_').map(camel).collect::<String>()
            );
            match service(&format!("tasks/{op}"), &type_name, callers) {
                Ok(server) => reads.push((server, trusted)),
                Err(error) => {
                    eprintln!("pai-sim: --tasks: tasks/{op} is not served on the bus: {error}")
                }
            }
        }
        let runs = match run::Door::new(outcomes) {
            Ok(door) => Some(door),
            Err(error) => {
                eprintln!("pai-sim: --tasks: nothing asked for is taken on the bus: {error}");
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
                if answer.is_null() {
                    eprintln!("pai-sim: --tasks: a stop is taken, and confirmed later");
                    continue;
                }
                let answer = refused_as_code(answer);
                // Said for every ask that reaches a door: a stop that never shows here was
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
    let reply = reply(&request, on_app, store, |task, work| {
        tell(task, work, steps.clone(), status.clone(), |_| {})
    });
    writeln!(&stream, "{reply}")
}

/// Where work asked for goes: `on` as `status` names the place, else where the person's work goes.
fn place(store: &Mutex<Store>, on: Option<&str>) -> Result<String, &'static str> {
    let targets = reply(&json!({"op": "targets"}), true, store, |_, _| {});
    match on.map(str::to_owned).or(pai_msgs::work_goes_to(&targets)) {
        Some(on) if on != pai_msgs::ROBOT => {
            pai_msgs::computer_for(&targets, &on).map(|(computer, _)| computer.name)
        }
        _ => Ok(pai_msgs::ROBOT.to_owned()),
    }
}

/// One request's answer: pai-tasks' shapes, its route's rule (prepare and
/// confirm only on a trusted route: the app socket, or a mind's ask and the action
/// layer's stop on the bus), and `started` called for a confirmed task.
fn reply(
    request: &Value,
    on_app: bool,
    store: &Mutex<Store>,
    started: impl FnOnce(u64, Work),
) -> Value {
    let mut store = store.lock().expect("store");
    let refused =
        |code: &str, message: &str| json!({"ok": false, "error": code, "message": message});
    match request["op"].as_str() {
        Some("status") => json!({"ok": true, "store_id": STORE, "revision": store.revision,
            "summary": {"store_id": STORE, "revision": store.revision, "session_id": SESSION, "note": STAND_IN}}),
        Some("targets") => {
            let mut told = json!({"ok": true, "signed_in": "yes", "targets": [
                {"alias": "lamp", "engine": "openclaw", "note": STAND_IN},
                {"alias": OFFICE, "engine": "codex", "agents": ["codex", "claude"], "status": "online"}]});
            if let Some(agent) = &store.office_agent {
                told["remote_default"] = json!({"computer": OFFICE, "agent": agent});
            }
            told
        }
        Some(
            "prepare"
            | "confirm"
            | "stop"
            | "remote_default"
            | "remote_default_clear"
            | "work_told"
            | "read",
        ) if !on_app => refused("untrusted", "This operation requires pai-control's route."),
        Some("remote_default") => match request["agent"].as_str() {
            _ if request["computer"] != OFFICE => {
                refused("computer_unknown", "That computer is not one paired.")
            }
            Some(agent @ ("codex" | "claude")) => {
                store.office_agent = Some(agent.to_owned());
                json!({"ok": true, "remote_default": {"computer": OFFICE, "agent": agent}})
            }
            _ => refused("agent_not_there", "That agent is not known there now."),
        },
        Some("remote_default_clear") => {
            store.office_agent = None;
            json!({"ok": true, "remote_default": null})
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
            store.prepared.insert(
                id,
                (
                    digest.clone(),
                    text.to_owned(),
                    request["person"].as_str().map(str::to_owned),
                ),
            );
            let goes_to = match store.office_agent {
                Some(_) => OFFICE,
                None => pai_msgs::OWN_TARGET,
            };
            json!({"ok": true, "id": id, "prepared_digest": digest, "store_id": STORE, "revision": store.revision,
                "target_alias": request["target"].as_str().unwrap_or(goes_to)})
        }
        Some("confirm") => {
            let id = request["id"].as_u64().unwrap_or(0);
            match store.prepared.remove(&id) {
                Some((digest, text, person)) if request["prepared_digest"] == digest.as_str() => {
                    store.revision += 1;
                    let now_us = (store.progress.as_ref())
                        .map_or_else(pai_bus::monotonic_us, |(_, clock)| clock.now().monotonic_us);
                    let named = |field: &str| request[field].as_str().map(str::to_owned);
                    // A skill is the robot's own doing, and no agent's.
                    let agents = |work: &&Work| work.skill.is_none() && work.going();
                    let waits = store.agent.in_turn && request["skill"].is_null();
                    let before = store.started.values().filter(|_| waits).filter(agents);
                    let before = before.map(|work| Arc::clone(&work.stands));
                    let before = before.collect();
                    let work = Work {
                        text,
                        person,
                        cause: named("cause"),
                        line_us: request["line_us"].as_u64().unwrap_or(now_us),
                        skill: named("skill"),
                        on: named("on"),
                        ask: named("ask"),
                        tell: request["tell"] == true,
                        then: serde_json::from_value(request["then"].clone()).ok(),
                        for_person: named("for_person"),
                        agent: store.agent.clone(),
                        before,
                        stands: Arc::default(),
                        heard: Arc::default(),
                    };
                    store.started.insert(id, work.clone());
                    // Told before it is begun, so an act of it is never of unknown work.
                    store.tell_work();
                    started(id, work);
                    json!({"ok": true, "id": id, "queued": true, "prepared_digest": digest, "store_id": STORE, "revision": store.revision})
                }
                _ => refused(
                    "stale_confirmation",
                    "The exact prepared task needs a fresh spoken confirmation.",
                ),
            }
        }
        Some("read") => {
            let work = request["id"].as_u64().and_then(|id| store.started.get(&id));
            match work.filter(|_| request["store_id"] == STORE) {
                Some(work) => json!({"ok": true, "id": request["id"], "goal": work.text,
                    "note": work.answered()}),
                None => refused("not_found", "There is no such task."),
            }
        }
        Some("work_told") => {
            let (id, word) = (&request["id"], &request["word"]);
            let Some(work) = id.as_u64().and_then(|id| store.started.get(&id)) else {
                return refused("not_found", "There is no such task.");
            };
            if request["store_id"] != STORE {
                return refused("bad_store", "That work is of another store.");
            }
            if *word != LAST_WORD {
                return refused("not_found", "There is no such word of it.");
            }
            work.heard.store(true, Ordering::Release);
            let told = json!({"ok": true, "id": id, "word": word, "told": true});
            store.tell_work();
            told
        }
        Some("tasks_now") => {
            let now = |(id, work): (&u64, &Work)| {
                let state = match work.stands.load(Ordering::Acquire) {
                    GOING => "working",
                    STOPPED => "stopped",
                    FAILED => "failed",
                    _ => "idle",
                };
                json!({"task": id, "engine": "openclaw", "state": state, "note": STAND_IN})
            };
            json!({"ok": true, "tasks": store.started.iter().map(now).collect::<Vec<_>>()})
        }
        Some("get_task") => match store.started.get(&request["id"].as_u64().unwrap_or(0)) {
            Some(work) => {
                let mut task = json!({"id": request["id"], "no_news": false});
                if let Some(person) = request["person"].as_str() {
                    task["theirs"] = json!(work.person.as_deref() == Some(person));
                }
                json!({"ok": true, "task": task, "text": work.text})
            }
            None => refused("not_found", "There is no such task."),
        },
        Some("stop") => match store.started.get(&request["id"].as_u64().unwrap_or(0)) {
            Some(work) if work.going() && !store.agent.stop_after.is_zero() => {
                let (work, after) = (work.clone(), store.agent.stop_after);
                std::thread::spawn(move || {
                    std::thread::sleep(after);
                    work.end(STOPPED);
                });
                Value::Null
            }
            Some(work) if work.end(STOPPED) => {
                store.revision += 1;
                json!({"ok": true, "stop": "stopped"})
            }
            Some(_) => refused("not_running", "The task has ended."),
            None => refused("not_found", "There is no such task."),
        },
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
/// tool taken up at 1 s and done at 2 s, the end once it has lasted (settled, none
/// working), then `ended` called, with how it ended; a stop ends it at
/// once. So a reader of `tasks/status` (`pai-world`'s
/// `tasks_running`) sees the work begin and end, as pai-tasks' watch says it.
fn tell(
    task: u64,
    work: Work,
    steps: Arc<Mutex<pai_bus::Publisher>>,
    status: Arc<Mutex<pai_bus::Publisher>>,
    ended: impl FnOnce(u8) + Send + 'static,
) {
    std::thread::spawn(move || {
        let now_ms = || {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0)
        };
        while work.waits() {
            std::thread::sleep(Duration::from_millis(20));
        }
        let began = Instant::now();
        // Until it has gone on for `so_long`, or is stopped: whether it still goes.
        let goes_on = |so_long: Duration| {
            while work.going() && began.elapsed() < so_long {
                std::thread::sleep(Duration::from_millis(20));
            }
            work.going()
        };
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
        for (after, outcome) in [(1, "started"), (2, "finished")] {
            if goes_on(Duration::from_secs(after)) {
                let step = AgentStep {
                    what: AgentStepKind::Doing,
                    engine: Some("openclaw".to_owned()),
                    agent: None,
                    task: Some(task),
                    store_id: Some(STORE.to_owned()),
                    name: "stand_in".to_owned(),
                    outcome: outcome.to_owned(),
                    bytes_in: 0,
                    bytes_out: 0,
                    ms: 0,
                    at_unix_ms: now_ms(),
                };
                let mut steps = steps.lock().expect("steps");
                let _ = steps.publish_json(pai_ipc::monotonic_us(), &step);
            }
        }
        goes_on(work.agent.lasts);
        work.end(if work.agent.fails { FAILED } else { ENDED });
        let how = work.stands.load(Ordering::Acquire);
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
                    state: match how {
                        STOPPED => pai_msgs::AgentState::Stopped,
                        FAILED => pai_msgs::AgentState::Failed,
                        _ => pai_msgs::AgentState::Idle,
                    },
                    settled: true,
                    at_unix_ms: now_ms(),
                }],
            },
        );
        ended(how);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The work there is on `tasks/progress`, as `pai-act` weighs its acts by it: told before it begins, with its
    /// skill and the line that asked for it, or none when nobody did, and told as stopped after a stop.
    #[test]
    fn the_work_there_is_is_told_before_it_begins_and_once_it_is_stopped() {
        let root = crate::test_root().join(format!("lsm-task-work-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let declared = TasksProgress::declaration();
        let progress = (bus.publisher_declared(TasksProgress::TOPIC, &declared, "tasks")).unwrap();
        let mut read = bus
            .subscribe_typed(TasksProgress::TOPIC, "test_work", TasksProgress::TYPE)
            .unwrap();
        let store = Mutex::new(Store {
            next: 1,
            progress: Some((progress, bus.clone())),
            ..Store::default()
        });
        let mut newest = || {
            let message = read.recv(Duration::from_secs(5)).unwrap().expect("told");
            let said = message.parse::<TasksProgress>().unwrap();
            said.check().unwrap();
            said.tasks
        };
        let begin = |mut confirm: Value| {
            let prepare = json!({"op": "prepare", "text": "be a cat waking up"});
            let offered = reply(&prepare, true, &store, |_, _| {});
            confirm["op"] = json!("confirm");
            confirm["id"] = offered["id"].clone();
            confirm["prepared_digest"] = offered["prepared_digest"].clone();
            let mut began = None;
            reply(&confirm, true, &store, |id, _| began = Some(id));
            began.expect("begun")
        };
        let asked = begin(json!({"skill": "act-it-out", "cause": "l-1", "line_us": 90}));
        let work = newest().remove(0);
        assert_eq!((work.id, work.status), (asked, WorkStatus::Started));
        assert_eq!(work.skill.as_deref(), Some("act-it-out"));
        assert_eq!((work.cause.as_deref(), work.line_us), (Some("l-1"), 90));
        // Nobody asked: no line, and the time is its start's.
        begin(json!({"skill": "act-it-out"}));
        let own = newest().remove(1);
        assert_eq!(own.cause, None);
        assert!(own.line_us > 90);
        // One that ended is owed to whoever asked for it aloud, until they are told (0.261).
        let ended = begin(json!({"cause": "l-2"}));
        let started = newest();
        assert_eq!(started[2].untold, None);
        assert_eq!(started[2].ended_boot_ms, None);
        for (id, owed) in [(ended, Some(LAST_WORD)), (ended - 1, None)] {
            let mut store = store.lock().unwrap();
            assert!(store.started[&id].end(ENDED));
            store.tell_work();
            let ended_work = newest();
            assert_eq!(ended_work[id as usize - 1].untold, owed);
            let first = ended_work[id as usize - 1].ended_boot_ms.unwrap();
            store.told_us = None;
            store.tell_work();
            assert_eq!(newest()[id as usize - 1].ended_boot_ms, Some(first));
            store.started.get_mut(&(ended - 1)).unwrap().stands = Arc::default();
        }
        // Its agent's answer: its beginning there, and the whole of it read.
        let all = "a train, ".repeat(50);
        let answers = Some(all.clone());
        store
            .lock()
            .unwrap()
            .started
            .get_mut(&ended)
            .unwrap()
            .agent
            .answer = answers;
        store.lock().unwrap().tell_work();
        assert!(newest()[2].goes_on());
        let whole = json!({"op": "read", "store_id": STORE, "id": ended});
        assert_eq!(
            reply(&whole, true, &store, |_, _| {})["note"],
            json!(all.trim())
        );
        assert_eq!(reply(&whole, false, &store, |_, _| {})["ok"], false);
        let told = json!({"op": "work_told", "store_id": STORE, "id": ended, "word": LAST_WORD});
        assert_eq!(reply(&told, true, &store, |_, _| {})["told"], true);
        assert_eq!(newest()[2].untold, None);
        store.lock().unwrap().started.remove(&ended);
        reply(&json!({"op": "stop", "id": asked}), true, &store, |_, _| {});
        let mut store = store.lock().unwrap();
        store.tell_work();
        let now: Vec<_> = newest().iter().map(|work| work.status).collect();
        assert_eq!(now, [WorkStatus::Stopped, WorkStatus::Started]);
        let mut chosen = store.started[&own.id].clone();
        chosen.stands = Arc::new(AtomicU8::new(ENDED));
        chosen.for_person = Some("p-1234567890abcdef".into());
        chosen.then = Some(pai_msgs::TaskAnswer::Verbatim);
        let result = chosen.told(own.id);
        assert_eq!(result.untold, Some(LAST_WORD));
        assert_eq!(result.then, chosen.then);
        assert_eq!(result.for_person, chosen.for_person);
        chosen.for_person = None;
        chosen.cause = Some("l-3".into());
        chosen.then = Some(pai_msgs::TaskAnswer::Silent);
        assert_eq!(chosen.told(own.id).untold, None);
        chosen.stands.store(FAILED, Ordering::Release);
        assert_eq!(chosen.told(own.id).untold, Some(LAST_WORD));
        chosen.cause = None;
        chosen.then = Some(pai_msgs::TaskAnswer::Summary);
        assert_eq!(chosen.told(own.id).untold, None);
        // Nothing changed: nothing said again.
        store.tell_work();
        assert!(read.recv(Duration::from_millis(100)).unwrap().is_none());
        // A second later it is, as it stands.
        store.told_us = Some(0);
        store.tell_work();
        assert_eq!(
            read.recv(Duration::from_secs(5)).unwrap().map(|_| ()),
            Some(())
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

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
        let steps = publisher(AgentStep::TOPIC, AgentStep::declaration());
        let status = publisher(TaskStatus::TOPIC, TaskStatus::declaration());
        let mut read = bus
            .subscribe_typed(TaskStatus::TOPIC, "test_status", TaskStatus::TYPE)
            .unwrap();
        let (ended, end) = std::sync::mpsc::channel();
        let work = Work {
            text: "tidy my notes".to_owned(),
            person: None,
            cause: None,
            line_us: 1,
            skill: None,
            on: None,
            ask: None,
            tell: false,
            then: None,
            for_person: None,
            agent: Agent::default(),
            before: Vec::new(),
            stands: Arc::default(),
            heard: Arc::default(),
        };
        tell(7, work, steps, status, move |stopped| {
            let _ = ended.send(stopped);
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
        let stopped = end.recv_timeout(Duration::from_secs(5));
        assert_eq!(stopped, Ok(ENDED), "ended after its news, by itself");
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
        let none = |_: u64, _: Work| panic!("nothing starts");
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
            |task, work| started = Some((task, work.text)),
        );
        assert_eq!(confirmed["ok"], true);
        assert_eq!(started, Some((id, "tidy my notes".to_owned())));
    }

    /// Its agent does one at a time: the next waits for its turn, and one that waits is nobody's
    /// turn before it once it was stopped. A skill is the robot's own, and waits for none of them.
    #[test]
    fn an_agent_that_does_one_at_a_time_begins_with_the_next_as_one_ends() {
        let store = Mutex::new(Store {
            next: 1,
            agent: Agent::of(&["--tasks-in-turn".to_owned()]).unwrap(),
            ..Store::default()
        });
        let begin = |skill: Option<&str>| {
            let prepare = json!({"op": "prepare", "text": "tidy my notes"});
            let offered = reply(&prepare, true, &store, |_, _| {});
            let confirm = json!({"op": "confirm", "id": offered["id"],
                "prepared_digest": offered["prepared_digest"], "skill": skill});
            let mut work = None;
            reply(&confirm, true, &store, |_, begun| work = Some(begun));
            work.expect("begun")
        };
        let [first, second, third] = [begin(None), begin(None), begin(None)];
        let skill = begin(Some("act-it-out"));
        let waits = || [&first, &second, &third, &skill].map(Work::waits);
        assert_eq!(waits(), [false, true, true, false]);
        assert_eq!(second.told(2).waits_for, Some(WaitsFor::Turn));
        second.end(STOPPED);
        assert_eq!(waits(), [false, false, true, false]);
        first.end(ENDED);
        assert_eq!(waits(), [false; 4]);
        assert_eq!(third.told(3).waits_for, None);
    }
}
