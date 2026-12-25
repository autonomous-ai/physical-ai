//! Long work for the lamp's agent (`pai-tasks`), asked for either half of the mind. It moved here
//! whole from `pai-mind`, with the requests the voice sends (`crates/voice/src/agent_tasks.rs`).
//!
//! - An offer: `tasks/status` for the store's guard, then `tasks/prepare` with the work. It names no
//!   target: `pai-tasks` knows where the person's work goes, and says so. Nothing starts, and the
//!   asker reads the work back and asks the person.
//! - A start, on a later line's yes: `tasks/status`, then the `tasks/run` goal, a `confirm` of what
//!   was prepared. `pai-tasks` checks that yes itself, against `call/verdict`
//!   (`crates/tasks/src/runtime/bus_yes.rs`).
//!
//! - A stop, asked for by a person: `tasks/tasks_now` for the work going, `tasks/get_task` for what
//!   each is, then `tasks/stop`. With several going and none named, nothing is stopped and the asker
//!   is given them, to ask which.
//!
//! An offer is named by the ask that made it. One nobody says yes to lapses in `pai-tasks`: there
//! is no `tasks/cancel` here (contract 0.6).
//!
//! Signing a person's computer in goes the same way ([`Work::sign_in`]): `tasks/sign_in_start`,
//! `tasks/sign_in_state` and `tasks/sign_in_confirm`, whose yes `pai-tasks` checks as it does a
//! start's.
//!
//! Where work goes is set here too (`set_setting`'s `work_goes_to`).
use crate::BUS_NAME;
use crate::turns::{SignIn, Which};
use pai_bus::{Bus, Writer, action};
use pai_msgs::{AgentState, Claim, GoesTo, OFFICE, OWN_TARGET, ROBOT};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io,
    time::{Duration, Instant},
};

/// An offer is kept this long: a copy of pai-tasks' `CONFIRM_MS`, past which it has expired there.
pub const OFFERED_FOR: Duration = Duration::from_secs(120);
/// The longest one call about work (a prepare or a run, each with its status) waits for
/// pai-tasks, every try included: a copy of the voice's `agent_tasks::DEADLINE`, longer than
/// pai-tasks' own 1.1 s so that a change it is unsure of can be asked for again.
pub const TASK_LIMIT: Duration = Duration::from_millis(3_500);
/// What pai-tasks answers when it cannot say whether a change was made, or when it never began:
/// asked again, exactly, which gives back what was done if it was. Copies of the voice's
/// `ASK_AGAIN` and `AGAIN_AFTER` (`crates/voice/src/agent_tasks.rs`).
const ASK_AGAIN: [&str; 3] = ["uncertain", "busy", "timeout"];
const AGAIN_AFTER: Duration = Duration::from_millis(100);
/// pai-tasks, the one server whose answers about work are taken (`deploy/product/pai-tasks.service`).
const TASKS: &[Writer] = &[Writer::new("pai-tasks.service", "pai")];

/// One ask about work: its id, the line it came from, and its claim.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskAsk {
    pub id: String,
    pub cause: Option<String>,
    /// When that line ended, on the bus's clock, when that is known: a stop said since holds the work.
    pub line_us: Option<u64>,
    /// Memory's id of who asks, when the talk knows them.
    pub person: Option<String>,
    /// Where the person said this work goes: the robot, or a computer as `status` names it.
    pub on: Option<String>,
    pub claim: Claim,
}

/// Work pai-tasks prepared: its id and digest, which the confirm names.
#[derive(Debug, Clone)]
struct Offer {
    ask: String,
    id: u64,
    digest: String,
    at: Instant,
}

/// Why a start went no further, with pai-tasks' own code or one of these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotStarted {
    pub why: String,
    /// Whether the goal was sent: pai-tasks then tells its end on `robot/outcome` itself.
    pub sent: bool,
    /// Whether the offer still waits for a yes: it surely did not start.
    pub waits: bool,
}

/// Why no work was stopped, or may not have been.
#[derive(Debug, Clone, PartialEq)]
pub struct NotStopped {
    pub why: String,
    /// Whether the stop was sent: it may still take hold.
    pub sent: bool,
    /// The work going, `[{task, asked_by, work}]`, when the asker has to say which.
    pub going: Option<Value>,
}

/// pai-tasks, as the action layer asks it, and what it has prepared.
pub struct Work {
    bus: Bus,
    offers: Vec<Offer>,
}

impl Work {
    pub fn new(bus: Bus) -> Self {
        Self {
            bus,
            offers: Vec::new(),
        }
    }

    /// The work, in the person's words (private: only on the ask), prepared and not started: where
    /// it would go, as the asker may name it, or pai-tasks' short refusal code. pai-tasks chooses
    /// where, by what the person set (`work_goes_to`), unless they named a place for this work: then
    /// it goes there or is refused, never somewhere else.
    pub fn offer(&mut self, ask: &TaskAsk, work: &str) -> Result<String, String> {
        let id = &ask.id;
        let until = Instant::now() + TASK_LIMIT;
        let mut known = None;
        let named = match ask.on.as_deref() {
            None => None,
            Some(ROBOT) => Some((OWN_TARGET.to_owned(), None)),
            Some(on) => {
                let to = GoesTo::said(on).ok_or_else(|| "no_such_computer".to_owned())?;
                let (alias, agent) = there(known.insert(self.computers(until, id)?), &to)?;
                Some((alias, Some(agent)))
            }
        };
        let status = self.ask(until, &format!("{id}-s"), "status", &json!({}))?;
        let mut body = json!({"guard": guard(&status, "p")?, "text": work, "cause": ask.cause,
            "claim": ask.claim});
        if let Some(person) = &ask.person {
            body["person"] = json!(person);
        }
        if let Some((target, agent)) = &named {
            body["target"] = json!(target);
            if let Some(agent) = agent {
                body["engine"] = json!(agent);
            }
        }
        // The ask's bus call id is its ask id (contract 0.6).
        let prepared = (self.ask(until, id, "prepare", &body)).map_err(|code| {
            // A lamp that runs no agent of its own.
            let none_here = code == "target" && ask.on.as_deref() == Some(ROBOT);
            if none_here { NO_AGENT.to_owned() } else { code }
        })?;
        let (Some(task), Some(digest)) = (
            prepared["id"].as_u64(),
            prepared["prepared_digest"].as_str(),
        ) else {
            return Err("not_prepared".to_owned());
        };
        self.offers
            .retain(|offer| offer.at.elapsed() <= OFFERED_FOR);
        self.offers.push(Offer {
            ask: id.clone(),
            id: task,
            digest: digest.to_owned(),
            at: Instant::now(),
        });
        let alias = prepared["target_alias"].as_str().unwrap_or(OWN_TARGET);
        Ok(match alias {
            OWN_TARGET | OFFICE => alias.to_owned(),
            // Its alias is made from its own name, which is not told.
            _ => (known.or_else(|| self.computers(until, id).ok()))
                .and_then(|answer| {
                    let computers = pai_msgs::computers(&answer);
                    let on = computers.iter().find(|computer| computer.alias == alias)?;
                    Some(on.name.clone())
                })
                .unwrap_or_else(|| "their computer".to_owned()),
        })
    }

    /// The work the ask `of` offered, started: the `tasks/run` goal under this ask's id. An offer
    /// pai-tasks took, or may have taken, is spent; one that surely did not start waits on.
    pub fn start(&mut self, ask: &TaskAsk, of: &str) -> Result<(), NotStarted> {
        let not_sent = |why: String| NotStarted {
            waits: why != "not_offered",
            why,
            sent: false,
        };
        let at = self
            .offers
            .iter()
            .position(|offer| offer.ask == of)
            .ok_or_else(|| not_sent("not_offered".to_owned()))?;
        let until = Instant::now() + TASK_LIMIT;
        // Nothing is sent before this status answers, so its failure proves nothing ran.
        let status = self
            .ask(until, &format!("{}-c", ask.id), "status", &json!({}))
            .map_err(|_| not_sent("no_status".to_owned()))?;
        let confirm = confirm(&status, ask, &self.offers[at]).map_err(not_sent)?;
        let mut run =
            action::Client::new_private(&self.bus, "tasks/run", "pai_msgs/TasksRun", BUS_NAME)
                .map_err(|_| not_sent("not_there".to_owned()))?;
        // One try: a goal under another call id would be an ask nobody named.
        let left = until.saturating_duration_since(Instant::now());
        let code = match run.goal(&ask.id, &confirm, left) {
            Ok(Ok(_)) => {
                self.offers.remove(at);
                return Ok(());
            }
            Ok(Err(code)) => code,
            // pai-tasks is away: the goal never left.
            Err(error) if error.kind() == io::ErrorKind::NotConnected => {
                return Err(not_sent("not_there".to_owned()));
            }
            Err(error) => refusal(&error),
        };
        let waits = STILL_OFFERED.contains(&code.as_str());
        if !waits {
            self.offers.remove(at);
        }
        Err(NotStarted {
            why: code,
            sent: true,
            waits,
        })
    }

    /// A skill on the robot started at once with the person's words (contract 0.188): the goal
    /// under this ask's id. Its number, which its acts name, is on `tasks/progress`.
    pub fn skill(&mut self, ask: &TaskAsk, skill: &str, words: &str) -> Result<(), NotStarted> {
        let not = |why: &str, sent: bool| NotStarted {
            why: why.to_owned(),
            sent,
            waits: false,
        };
        let mut body =
            json!({"skill": skill, "words": words, "cause": ask.cause, "claim": ask.claim});
        if let Some(person) = &ask.person {
            body["person"] = json!(person);
        }
        if let Some(line_us) = ask.line_us {
            body["line_us"] = json!(line_us);
        }
        let mut run =
            action::Client::new_private(&self.bus, "tasks/run", "pai_msgs/TasksRun", BUS_NAME)
                .map_err(|_| not("not_there", false))?;
        match run.goal(&ask.id, &body, TASK_LIMIT) {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(code)) => Err(not(&code, true)),
            Err(error) if error.kind() == io::ErrorKind::NotConnected => {
                Err(not("not_there", false))
            }
            Err(error) => Err(not(&refusal(&error), true)),
        }
    }

    /// The person's stop of work under way: what pai-tasks answered, `{stop, work}`.
    pub fn stop(&mut self, ask: &TaskAsk, which: Which) -> Result<Value, NotStopped> {
        let not = |why: &str, going: Option<Value>| NotStopped {
            why: why.to_owned(),
            sent: false,
            going,
        };
        let id = &ask.id;
        let until = Instant::now() + TASK_LIMIT;
        let read = |call: &str, op: &str, body: &Value| {
            self.ask(until, call, op, body)
                .map_err(|code| not(&code, None))
        };
        let status = read(&format!("{id}-s"), "status", &json!({}))?;
        let now = read(&format!("{id}-n"), "tasks_now", &json!({}))?;
        let mut ids = Vec::new();
        for task in now["tasks"].as_array().into_iter().flatten() {
            let ended = AgentState::deserialize(&task["state"]).is_ok_and(|state| {
                matches!(
                    state,
                    AgentState::Idle | AgentState::Stopped | AgentState::Failed
                )
            });
            ids.extend(task["task"].as_u64().filter(|_| !ended));
        }
        let look = |task: u64| {
            let mut body = json!({"id": task});
            if let Some(person) = &ask.person {
                body["person"] = json!(person);
            }
            let kept = read(&format!("{id}-g{task}"), "get_task", &body)?;
            // A kit program's own work: nobody handed it over.
            if kept["task"]["no_news"] == true {
                return Ok(None);
            }
            // What it is, in words, is for who asked for it alone.
            if kept["task"]["theirs"] != true {
                return Ok(Some(json!({"task": task, "asked_by": SOMEBODY})));
            }
            let work = kept["text"].as_str().unwrap_or_default();
            let work: String = work.chars().take(MOST_WORK).collect();
            Ok(Some(json!({"task": task, "asked_by": THEM, "work": work})))
        };
        // One named is looked at alone: nothing about the others stands in its way.
        let named = match which {
            Which::Task(task) if ids.contains(&task) => look(task)?,
            _ => None,
        };
        let one = match named {
            Some(one) => one,
            None => {
                let mut going = Vec::new();
                for task in ids {
                    going.extend(look(task)?);
                }
                match (which, going.as_slice()) {
                    (_, []) => return Err(not("nothing_running", None)),
                    (Which::Only, [only]) => only.clone(),
                    _ => return Err(not("which", Some(json!(going)))),
                }
            }
        };
        let guard = guard(&status, "x").map_err(|why| not(&why, None))?;
        let stop = json!({"guard": guard, "id": one["task"]});
        let answer = self.ask(until, id, "stop", &stop);
        let said = match &answer {
            Ok(answer) => answer["stop"].as_str().unwrap_or("unconfirmed"),
            // It was sent, and its engine has not confirmed it in the time a talk can wait.
            Err(code) if UNSURE.contains(&code.as_str()) => "unconfirmed",
            Err(code) => return Err(not(code, None)),
        };
        match said {
            "stopped" | "not_started" => {
                let mut told = json!({"stop": said, "asked_by": one["asked_by"]});
                if one["asked_by"] == THEM {
                    told["work"] = one["work"].clone();
                }
                Ok(told)
            }
            _ => Err(NotStopped {
                why: said.to_owned(),
                sent: matches!(said, "unconfirmed" | "unresolved"),
                going: None,
            }),
        }
    }

    /// The computers, as pai-tasks has them now.
    fn computers(&self, until: Instant, id: &str) -> Result<Value, String> {
        self.ask(until, &format!("{id}-t"), "targets", &json!({}))
    }

    /// Signing the person's computer in: what `pai-tasks` says of it now, for the asker alone, with
    /// the code to say or the account to ask about. The person's answer goes with their line.
    pub fn sign_in(&self, ask: &TaskAsk, what: SignIn) -> Result<Value, String> {
        let (op, body) = match what {
            SignIn::Start => ("sign_in_start", json!({})),
            SignIn::State => ("sign_in_state", json!({})),
            SignIn::Answer { id, yes } => {
                let answer = if yes { "yes" } else { "no" };
                let cause = ask.cause.as_deref().ok_or_else(|| "no_yes".to_owned())?;
                (
                    "sign_in_confirm",
                    json!({"id": id, "answer": answer, "cause": cause}),
                )
            }
        };
        let until = Instant::now() + TASK_LIMIT;
        let mut told = self.ask(until, &ask.id, op, &body)?;
        // The code comes from outside a moment after the start: waited for as long as one ask may be.
        let mut looks = 0;
        while told["sign_in"] == "starting"
            && until.saturating_duration_since(Instant::now()) > AGAIN_AFTER
        {
            std::thread::sleep(AGAIN_AFTER);
            looks += 1;
            let call = format!("{}-l{looks}", ask.id);
            told = self.ask(until, &call, "sign_in_state", &json!({}))?;
        }
        if let Some(told) = told.as_object_mut() {
            told.remove("ok");
        }
        Ok(told)
    }

    /// Where new work goes from now on (`work_goes_to`), and where it is then, as pai-tasks says:
    /// the robot itself, or one of the computers with the agent named, else that computer's own.
    pub fn goes_to(&self, id: &str, value: &str) -> Result<Value, String> {
        let until = Instant::now() + TASK_LIMIT;
        let before = self.computers(until, id)?;
        let kept = match GoesTo::said(value) {
            None => self.ask(until, id, "remote_default_clear", &json!({}))?,
            Some(to) => {
                let (alias, agent) = there(&before, &to)?;
                let set = json!({"computer": alias, "agent": agent});
                self.ask(until, id, "remote_default", &set)?
            }
        };
        let was = pai_msgs::work_goes_to(&before);
        let mut after = before;
        after["remote_default"] = kept["remote_default"].clone();
        let now = pai_msgs::work_goes_to(&after).ok_or_else(|| "not_confirmed".to_owned())?;
        let mut told = json!({"name": pai_msgs::WORK_GOES_TO, "value": now});
        if was.as_ref() == Some(&now) {
            told["already"] = json!(true);
        }
        Ok(told)
    }

    /// One request, its body kept whole (its guard's request id with it) on each try.
    fn ask(&self, until: Instant, call: &str, op: &str, body: &Value) -> Result<Value, String> {
        let named: String = (op.split('_'))
            .map(|word| format!("{}{}", word[..1].to_ascii_uppercase(), &word[1..]))
            .collect();
        let stem = format!("pai_msgs/Tasks{named}");
        let name = format!("tasks/{op}");
        // The person's words go on `prepare`: on a lamp, only pai-tasks' reply is taken.
        let mut client = pai_ipc::private_call::client(&self.bus, &name, &stem, BUS_NAME, TASKS)
            .map_err(|_| "unavailable".to_owned())?;
        tried(until, call, |id, left| match client.call(id, body, left) {
            Ok(reply) if reply["ok"] == false => {
                Err(reply["code"].as_str().unwrap_or("refused").to_owned())
            }
            Ok(reply) => Ok(reply),
            Err(error) => Err(refusal(&error)),
        })
    }
}

/// No agent there that could do the work.
const NO_AGENT: &str = "no_agent_there";

/// The computer a person named, by pai-tasks' own name for it, and the agent on it that does the
/// work: the one they named, else its own.
fn there(answer: &Value, to: &GoesTo) -> Result<(String, String), String> {
    let computers = pai_msgs::computers(answer);
    let computer = (computers.iter().find(|one| one.name == to.computer))
        .ok_or_else(|| "no_such_computer".to_owned())?;
    let agent = match &to.agent {
        Some(named) => computer.agents.iter().find(|agent| *agent == named),
        None => computer.agents.first(),
    };
    let agent = agent.ok_or_else(|| NO_AGENT.to_owned())?;
    Ok((computer.alias.to_owned(), (*agent).to_owned()))
}

/// A run's answers after which the offer still stands, so a later yes may start it: refused by the
/// bus or pai-tasks' route (`not_allowed`, `untrusted`, `watch_disabled`, `bad_request`,
/// `wrong_operation`), for want of a yes (`no_yes`, `same_line`, `not_called`), or by its owner
/// before anything began (the rest). After any other there is nothing for a yes to start: either the
/// offer is gone there (`not_offered`, `lapsed`, `expired`, `not_found`, `stale_confirmation`), or
/// the work may have begun (`uncertain`, `storage`, `timed_out`, `unavailable`, `failed`, and `busy`,
/// which pai-tasks also answers when its goal can't be taken after the owner committed the confirm).
const STILL_OFFERED: [&str; 13] = [
    "not_allowed",
    "untrusted",
    "watch_disabled",
    "bad_request",
    "wrong_operation",
    "no_yes",
    "same_line",
    "not_called",
    "bad_guard",
    "conflict",
    "request_conflict",
    "stale_session",
    "not_confirmed",
];

/// How much of a work's own words its asker is given to name it by.
const MOST_WORK: usize = 200;
/// Who asked for a work, as its asker now is told: they did, or somebody, who may be anybody.
const THEM: &str = "them";
const SOMEBODY: &str = "somebody";
/// What a stop that was sent comes back with when no answer came in time.
const UNSURE: [&str; 4] = ["uncertain", "unavailable", "timeout", "timed_out"];

/// `once` tried with the time left before `until`, and again, as the voice's `ask_until_sure`,
/// while pai-tasks answers one of [`ASK_AGAIN`] and more than [`AGAIN_AFTER`] is left after the
/// try, under call ids `call`, `call-a1`, `call-a2`, ...: the bus keeps each call id's reply and
/// gives it back, so a try under the same id would never reach pai-tasks.
fn tried<T>(
    until: Instant,
    call: &str,
    mut once: impl FnMut(&str, Duration) -> Result<T, String>,
) -> Result<T, String> {
    let left = || until.saturating_duration_since(Instant::now());
    let mut tries = 0;
    loop {
        let id = match tries {
            0 => call.to_owned(),
            n => format!("{call}-a{n}"),
        };
        tries += 1;
        match once(&id, left()) {
            Err(code) if ASK_AGAIN.contains(&code.as_str()) && left() > AGAIN_AFTER => {
                std::thread::sleep(AGAIN_AFTER);
            }
            done => return done,
        }
    }
}

/// A refused call's short code: the server's reason (`not allowed` is `not_allowed`), or
/// `unavailable` for a pai-tasks away, late or saying more than a code.
fn refusal(error: &io::Error) -> String {
    let code = error.to_string().replace(' ', "_");
    if pai_msgs::is_code(&code) {
        code
    } else {
        "unavailable".to_owned()
    }
}

/// A copy of the voice's `nonce()`: request ids that a restarted layer never gives again.
fn nonce() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos())
}

/// The store's guard from a status answer, as the voice makes it, its request id unique and within
/// pai-tasks' 64 bytes.
fn guard(status: &Value, step: &str) -> Result<Value, String> {
    match (status["store_id"].as_str(), status["revision"].as_u64()) {
        (Some(store), Some(revision)) => Ok(json!({"store_id": store, "revision": revision,
            "request_id": format!("act-{step}-{}", nonce())})),
        _ => Err("no_store".to_owned()),
    }
}

/// The `tasks/run` goal's confirm, from a fresh status, with the ask's cause and claim (contract
/// 0.6): refused before it is sent when the status has no store or no session, as the voice refuses.
fn confirm(status: &Value, ask: &TaskAsk, offer: &Offer) -> Result<Value, String> {
    let session = status["summary"]["session_id"]
        .as_str()
        .ok_or_else(|| "no_session".to_owned())?;
    let mut confirm = json!({"op": "confirm", "guard": guard(status, "r")?, "id": offer.id,
        "prepared_digest": offer.digest, "session_id": session, "cause": ask.cause,
        "claim": ask.claim});
    if let Some(line_us) = ask.line_us {
        confirm["line_us"] = json!(line_us);
    }
    if let Some(person) = &ask.person {
        confirm["person"] = json!(person);
    }
    Ok(confirm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::service::Server;
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    };

    /// pai-tasks as far as an ask reaches it, on a bus of its own. Each request is kept, and
    /// `says` answers a prepare and a goal.
    struct Agent {
        bus: Bus,
        root: std::path::PathBuf,
        seen: Arc<Mutex<Vec<(String, Value)>>>,
        stop: Arc<AtomicBool>,
        serving: Option<std::thread::JoinHandle<()>>,
    }

    type Says = fn(&str, usize) -> Result<Value, &'static str>;

    impl Agent {
        /// `says("prepare", n)` for the nth prepare, `says("run", n)` for the nth goal.
        fn new(name: &str, says: Says) -> Self {
            let root = std::path::PathBuf::from(format!("/tmp/pact-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let bus = Bus::new(&root).unwrap();
            let callers = [Writer::same_user()];
            let bind = |op: &str, stem: &str| {
                Server::bind_private(&bus, &format!("tasks/{op}"), stem, "tasks", &callers).unwrap()
            };
            let mut status = bind("status", "pai_msgs/TasksStatus");
            let mut prepare = bind("prepare", "pai_msgs/TasksPrepare");
            let mut reads = [
                (bind("tasks_now", "pai_msgs/TasksTasksNow"), "now"),
                (bind("get_task", "pai_msgs/TasksGetTask"), "get"),
                (bind("stop", "pai_msgs/TasksStop"), "stop"),
                (bind("targets", "pai_msgs/TasksTargets"), "targets"),
                (bind("remote_default", "pai_msgs/TasksRemoteDefault"), "set"),
                (
                    bind("remote_default_clear", "pai_msgs/TasksRemoteDefaultClear"),
                    "clear",
                ),
                (
                    bind("sign_in_start", "pai_msgs/TasksSignInStart"),
                    "sign_in_start",
                ),
                (
                    bind("sign_in_state", "pai_msgs/TasksSignInState"),
                    "sign_in",
                ),
                (
                    bind("sign_in_confirm", "pai_msgs/TasksSignInConfirm"),
                    "signed",
                ),
            ];
            let mut run = action::Server::bind_private(
                &bus,
                "tasks/run",
                "pai_msgs/TasksRun",
                "tasks",
                &callers,
            )
            .unwrap();
            let seen = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let serving = std::thread::spawn({
                let (seen, stop) = (seen.clone(), stop.clone());
                move || {
                    let (mut prepares, mut goals) = (0, 0);
                    while !stop.load(Ordering::SeqCst) {
                        let tick = Duration::from_millis(2);
                        if let Some(request) = status.recv(tick).unwrap() {
                            let answer = json!({"ok": true, "store_id": "s", "revision": 1,
                                "summary": {"session_id": "sess"}});
                            status.reply(request, Ok(answer)).unwrap();
                        }
                        if let Some(request) = prepare.recv(tick).unwrap() {
                            let answer = says("prepare", prepares).map_err(str::to_owned);
                            prepares += 1;
                            seen.lock()
                                .unwrap()
                                .push((request.call_id.clone(), request.body.clone()));
                            prepare.reply(request, answer).unwrap();
                        }
                        for (server, what) in &mut reads {
                            while let Some(request) = server.recv(Duration::ZERO).unwrap() {
                                let id = request.body["id"].as_u64().unwrap_or(0) as usize;
                                if ["stop", "set", "signed"].contains(what) {
                                    let kept = (request.call_id.clone(), request.body.clone());
                                    seen.lock().unwrap().push(kept);
                                }
                                let answer = says(what, id).map_err(str::to_owned);
                                server.reply(request, answer).unwrap();
                            }
                        }
                        if let Some(goal) = run.recv_goal(tick).unwrap() {
                            let kept = (goal.call_id.clone(), goal.body.clone());
                            seen.lock().unwrap().push(kept);
                            match says("run", goals) {
                                Ok(said) => {
                                    let key = run.accept(goal).unwrap();
                                    run.feedback(&key, &said).unwrap();
                                }
                                Err(why) => run.refuse(goal, why).unwrap(),
                            }
                            goals += 1;
                        }
                    }
                }
            });
            Self {
                bus,
                root,
                seen,
                stop,
                serving: Some(serving),
            }
        }

        fn seen(&self) -> Vec<(String, Value)> {
            self.seen.lock().unwrap().clone()
        }
    }

    impl Drop for Agent {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(serving) = self.serving.take() {
                let _ = serving.join();
            }
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn ask(id: &str, line: &str) -> TaskAsk {
        TaskAsk {
            id: id.to_owned(),
            cause: Some(line.to_owned()),
            line_us: Some(90),
            person: Some(ANA.to_owned()),
            on: None,
            claim: crate::claim(pai_msgs::Priority::Person),
        }
    }

    fn prepared() -> Result<Value, &'static str> {
        Ok(json!({"ok": true, "id": 9, "prepared_digest": "d"}))
    }

    const ANA: &str = "p-00000000000000aa";

    /// pai-tasks with works of these states: 7 Ana's, 9 somebody's, 8 a kit program's own.
    fn works(what: &str, id: usize, states: [&str; 3]) -> Result<Value, &'static str> {
        Ok(match (what, id) {
            ("now", _) => json!({"ok": true, "tasks": [{"task": 9, "state": states[2]},
                {"task": 8, "state": states[1]}, {"task": 7, "state": states[0]}]}),
            ("get", 7) => json!({"ok": true, "task": {"theirs": true}, "text": "write a poem"}),
            ("get", 8) => json!({"ok": true, "task": {"no_news": true}, "text": "a kit's"}),
            ("get", _) => json!({"ok": true, "task": {"theirs": false}, "text": "fix the parser"}),
            _ => json!({"ok": true, "id": id, "stop": if id == 9 { "remote" } else { "stopped" }}),
        })
    }

    /// The only work going is stopped by the ask's own id; one that ended, or a kit program's, is
    /// not among it.
    #[test]
    fn the_only_work_going_is_stopped() {
        let agent = Agent::new("stop", |what, id| {
            works(what, id, ["working", "working", "idle"])
        });
        let mut work = Work::new(agent.bus.clone());
        let said = work.stop(&ask("s-1", "l-1"), Which::Only).unwrap();
        assert_eq!(
            said,
            json!({"stop": "stopped", "asked_by": "them", "work": "write a poem"})
        );
        let seen = agent.seen();
        assert_eq!(seen.len(), 1, "{seen:?}");
        assert_eq!((seen[0].0.as_str(), &seen[0].1["id"]), ("s-1", &json!(7)));
    }

    /// With several going and none named, or one that isn't going, nothing is stopped and the asker
    /// is given them; named, that one is asked, and an answer that stopped nothing is told as it is.
    #[test]
    fn of_several_works_the_person_says_which() {
        let agent = Agent::new("which", |what, id| {
            works(what, id, ["working", "working", "needs_input"])
        });
        let mut work = Work::new(agent.bus.clone());
        for which in [Which::Only, Which::Task(8), Which::Task(3)] {
            let not = work.stop(&ask("s-1", "l-1"), which).unwrap_err();
            assert_eq!((not.why.as_str(), not.sent), ("which", false));
            // The words of a work go to who asked for it alone.
            let going = json!([{"task": 9, "asked_by": "somebody"},
                {"task": 7, "asked_by": "them", "work": "write a poem"}]);
            assert_eq!(not.going, Some(going));
        }
        assert!(agent.seen().is_empty());
        let not = work.stop(&ask("s-2", "l-2"), Which::Task(9)).unwrap_err();
        assert_eq!((not.why.as_str(), not.sent), ("remote", false));
    }

    /// Anyone may stop any work, and a work that can't be read stands in the way of none but itself.
    #[test]
    fn somebodys_work_is_stopped_without_its_words() {
        let agent = Agent::new("theirs", |what, id| match (what, id) {
            ("get", 7) => Err("not_found"),
            ("stop", _) => Ok(json!({"ok": true, "id": id, "stop": "stopped"})),
            _ => works(what, id, ["working", "idle", "working"]),
        });
        let mut work = Work::new(agent.bus.clone());
        let said = work.stop(&ask("s-1", "l-1"), Which::Task(9)).unwrap();
        assert_eq!(said, json!({"stop": "stopped", "asked_by": "somebody"}));
        let not = work.stop(&ask("s-2", "l-2"), Which::Only).unwrap_err();
        assert_eq!((not.why.as_str(), not.sent), ("not_found", false));
    }

    /// Nothing going is said so; a stop its engine hasn't confirmed is not said to have worked.
    #[test]
    fn a_stop_never_claims_more_than_pai_tasks_said() {
        let idle = Agent::new("idle", |what, id| {
            works(what, id, ["idle", "failed", "stopped"])
        });
        let not = Work::new(idle.bus.clone()).stop(&ask("s-1", "l-1"), Which::Only);
        assert_eq!(not.unwrap_err().why, "nothing_running");
        let slow = Agent::new("slow", |what, id| match what {
            "stop" => Err("uncertain"),
            _ => works(what, id, ["working", "idle", "idle"]),
        });
        // The same from an agent that answers only once the ask has given up.
        let late = Agent::new("late", |what, id| {
            if what == "stop" {
                std::thread::sleep(TASK_LIMIT);
            }
            works(what, id, ["working", "idle", "idle"])
        });
        for agent in [&slow, &late] {
            let not = Work::new(agent.bus.clone()).stop(&ask("s-2", "l-2"), Which::Only);
            let not = not.unwrap_err();
            assert_eq!((not.why.as_str(), not.sent), ("unconfirmed", true));
        }
    }

    /// The asker is given what pai-tasks says of the sign-in, and the person's answer goes with their
    /// own line: without one nothing is sent.
    #[test]
    fn a_sign_ins_answer_goes_with_the_persons_line() {
        let agent = Agent::new("sign", |what, id| match (what, id) {
            // The code isn't there at once.
            ("sign_in_start", _) => Ok(json!({"ok": true, "sign_in": "starting", "id": 7})),
            ("sign_in", _) => {
                Ok(json!({"ok": true, "sign_in": "code", "id": 7, "code": "12345678"}))
            }
            ("signed", 7) => Ok(json!({"ok": true, "sign_in": "answered", "id": 7})),
            _ => Err("not_called"),
        });
        let work = Work::new(agent.bus.clone());
        let code = json!({"sign_in": "code", "id": 7, "code": "12345678"});
        for what in [SignIn::Start, SignIn::State] {
            assert_eq!(work.sign_in(&ask("s-1", "l-1"), what), Ok(code.clone()));
        }
        let yes = |id| SignIn::Answer { id, yes: true };
        let mut nobody = ask("s-2", "l-2");
        nobody.cause = None;
        assert_eq!(work.sign_in(&nobody, yes(7)), Err("no_yes".to_owned()));
        assert!(agent.seen().is_empty());
        let answered = json!({"sign_in": "answered", "id": 7});
        assert_eq!(work.sign_in(&ask("s-3", "l-3"), yes(7)), Ok(answered));
        let sent = json!({"id": 7, "answer": "yes", "cause": "l-3"});
        assert_eq!(agent.seen(), [("s-3".to_owned(), sent)]);
        // What pai-tasks refuses is told as it said it.
        assert_eq!(
            work.sign_in(&ask("s-4", "l-3"), yes(8)),
            Err("not_called".to_owned())
        );
    }

    /// An offer starts nothing. A start names it by its ask, with the yes's own line, and goes under
    /// its own id; a yes pai-tasks refuses leaves it for the next one, and one it took is spent.
    #[test]
    fn offered_work_starts_once_on_the_yes_pai_tasks_takes() {
        let agent = Agent::new("tk", |on, n| match (on, n) {
            ("run", 0) => Err("not_called"),
            _ => prepared(),
        });
        let mut work = Work::new(agent.bus.clone());
        let target = work.offer(&ask("o-1", "l-1"), "tidy my notes");
        assert_eq!(target.as_deref(), Ok(OWN_TARGET));
        let seen = agent.seen();
        assert_eq!(seen.len(), 1, "prepared, and nothing run: {seen:?}");
        assert_eq!(seen[0].0, "o-1");
        assert_eq!(seen[0].1["text"], "tidy my notes");
        assert_eq!(seen[0].1.get("target"), None, "pai-tasks chooses where");
        assert_eq!(seen[0].1["cause"], "l-1");
        assert_eq!(seen[0].1["claim"]["source"], crate::SOURCE);

        // Sent, and so told by pai-tasks; and still waiting for a yes.
        let not = |why: &str, sent| {
            Err(NotStarted {
                why: why.to_owned(),
                sent,
                waits: sent,
            })
        };
        let other = work.start(&ask("s-0", "l-2"), "o-9");
        assert_eq!(other, not("not_offered", false), "never sent");
        let first = work.start(&ask("s-1", "l-2"), "o-1");
        assert_eq!(first, not("not_called", true));
        assert_eq!(work.start(&ask("s-2", "l-3"), "o-1"), Ok(()));
        let again = work.start(&ask("s-3", "l-4"), "o-1");
        assert_eq!(again, not("not_offered", false), "spent");

        let goals: Vec<_> = agent.seen().split_off(1);
        let ids: Vec<_> = goals.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["s-1", "s-2"]);
        assert_eq!(goals[1].1["cause"], "l-3", "the line with the yes");
        assert_eq!(goals[1].1["id"], 9);
        assert_eq!(goals[1].1["prepared_digest"], "d");
        assert_eq!(
            (&goals[1].1["line_us"], &goals[1].1["person"]),
            (&json!(90), &json!(ANA))
        );
    }

    /// A skill goes once, as the person said it, with no offer before it; the number pai-tasks says
    /// it runs under is the work's. A refusal is pai-tasks' own word.
    #[test]
    fn a_skill_starts_at_once_and_its_number_comes_back() {
        let agent = Agent::new("ts", |on, n| match (on, n) {
            ("run", 0) => Ok(json!({"id": 12, "state": "working"})),
            _ => Err("camera_not_allowed"),
        });
        let mut work = Work::new(agent.bus.clone());
        let words = "Where are my keys?";
        let asked = TaskAsk {
            line_us: Some(90),
            ..ask("k-1", "l-1")
        };
        let first = work.skill(&asked, "look-for-things", words);
        assert_eq!(first, Ok(()));
        let next = work.skill(&ask("k-2", "l-2"), "look-for-things", words);
        let next = next.unwrap_err();
        assert_eq!(
            (next.why.as_str(), next.sent, next.waits),
            ("camera_not_allowed", true, false)
        );
        let seen = agent.seen();
        assert_eq!(seen.len(), 2, "one goal each, and nothing prepared");
        let claim = &seen[0].1["claim"];
        assert_eq!(claim["source"], crate::SOURCE);
        assert_eq!(
            seen[0],
            (
                "k-1".to_owned(),
                json!({"skill": "look-for-things", "words": words, "cause": "l-1",
                    "claim": claim, "person": ANA, "line_us": 90})
            )
        );
    }

    /// A person's stop ends a skill in its agent, once, though it came before pai-tasks said the skill,
    /// and the end of that ask names the stop.
    #[test]
    fn a_persons_stop_ends_a_skill_in_its_agent() {
        let agent = Agent::new("person", |what, id| match what {
            "run" => Ok(json!({"id": 7, "state": "working"})),
            _ => works(what, id, ["working", "working", "working"]),
        });
        let mut act = crate::Act::open(&agent.bus, Box::new(|_| {})).unwrap();
        let (topic, kind) = (pai_msgs::RobotOutcome::TOPIC, pai_msgs::RobotOutcome::TYPE);
        let mut ends = agent.bus.subscribe_typed(topic, "world", kind).unwrap();
        let now = pai_ipc::monotonic_us();
        (act.senses_at, act.hold_at) = (Some((now, true)), Some((now, Vec::new())));
        act.turns.line_ended("l-1", now);
        let start: pai_msgs::ActRequest = serde_json::from_value(json!({"id": "k-1", "at_us": now,
            "cause": "l-1", "asked_by": "l-1", "from": "talk", "action": {"kind": "task",
                "what": "Do your dance.", "args": {"skill": "a-dance"}}}))
        .unwrap();
        let gate = act.gate(now);
        let taken = act.turns.request(&start, &gate, &|_| Some(true), now);
        act.taken(&start, taken, now);
        for (id, after) in [("l-2", 1), ("l-3", 2)] {
            let stop = pai_msgs::GateStop {
                id: id.to_owned(),
                by: pai_msgs::StopBy::Said,
                at_us: now + after,
                said_us: Some(now + after),
            };
            act.stop(&stop, now + after);
        }
        let declared = pai_msgs::TasksProgress::declaration();
        let topic = pai_msgs::TasksProgress::TOPIC;
        let mut said = (agent.bus.publisher_declared(topic, &declared, "tasks")).unwrap();
        let progress = json!({"store_id": "a".repeat(32), "tasks": [{"id": 7, "status": "started",
            "line_us": now, "cause": "l-1", "skill": "a-dance"}]});
        said.publish_json(now, &progress).unwrap();
        let mut told = Vec::new();
        let until = Instant::now() + Duration::from_secs(5);
        while told.is_empty() && Instant::now() < until {
            act.poll(pai_ipc::monotonic_us());
            while let Some(end) = ends.recv(Duration::from_millis(5)).unwrap() {
                let end: pai_msgs::RobotOutcome = end.parse().unwrap();
                told.push((end.what, end.cause, end.outcome));
            }
        }
        let seen: Vec<_> = agent.seen().into_iter().map(|(_, body)| body).collect();
        assert_eq!(seen.len(), 2, "the skill, and one stop: {seen:?}");
        assert_eq!(seen[0]["skill"], "a-dance");
        assert_eq!(seen[1]["id"], 7);
        let stop = (
            "stop".to_owned(),
            Some("l-3".to_owned()),
            pai_msgs::Went::Did,
        );
        assert_eq!(told, [stop]);
    }

    /// An act of work that is over is passed over, and its end names the work; work nobody knows is
    /// named on none. One that can't go yet is told to wait, and that is no end.
    #[test]
    fn an_acts_end_names_the_work_it_was_for() {
        use pai_msgs::{ActProgress, ActStatus, TasksProgress};
        let agent = Agent::new("named", |_, _| Err("conflict"));
        let mut act = crate::Act::open(&agent.bus, Box::new(|_| {})).unwrap();
        let (topic, kind) = (ActProgress::TOPIC, ActProgress::TYPE);
        let mut ends = agent.bus.subscribe_typed(topic, "world", kind).unwrap();
        let now = pai_ipc::monotonic_us();
        let said: TasksProgress = serde_json::from_value(json!({"store_id": "a".repeat(32),
            "tasks": [{"id": 7, "status": "done", "line_us": now, "cause": "l-1"}]}))
        .unwrap();
        act.turns.works_are(said);
        for (id, task) in [("n-1", 7), ("n-2", 8)] {
            let nod: pai_msgs::ActRequest = serde_json::from_value(json!({"id": id, "at_us": now,
                "cause": "l-1", "from": "agent", "task": task,
                "action": {"kind": "body", "what": "nod"}}))
            .unwrap();
            let gate = act.gate(now);
            let taken = act.turns.request(&nod, &gate, &|_| Some(true), now);
            act.taken(&nod, taken, now);
        }
        let nod: pai_msgs::ActRequest = serde_json::from_value(json!({"id": "n-3", "at_us": now,
            "cause": "l-1", "from": "talk", "action": {"kind": "body", "what": "nod"}}))
        .unwrap();
        act.taken(&nod, crate::turns::Taken::Waits, now);
        let mut next = || {
            let end = ends.recv(Duration::from_secs(2)).unwrap().unwrap();
            let end: ActProgress = end.parse().unwrap();
            end.check().unwrap();
            (end.id, end.status, end.began, end.task)
        };
        let let_go = |id: &str, task| (id.to_owned(), ActStatus::Stopped, false, task);
        assert_eq!(next(), let_go("n-1", Some(7)));
        assert_eq!(next(), let_go("n-2", None));
        assert_eq!(next(), ("n-3".to_owned(), ActStatus::Waits, false, None));
    }

    /// An offer pai-tasks no longer has waits for no yes: the lamp can only offer the work again.
    /// One whose owner refused before anything began waits on.
    #[test]
    fn an_offer_waits_only_while_a_yes_can_start_it() {
        let agent = Agent::new("tg", |on, n| match (on, n) {
            ("run", 0) => Err("conflict"),
            ("run", _) => Err("not_offered"),
            _ => prepared(),
        });
        let mut work = Work::new(agent.bus.clone());
        work.offer(&ask("o-1", "l-1"), "tidy my notes").unwrap();
        for (id, why, sent, waits) in [
            ("s-1", "conflict", true, true),
            ("s-2", "not_offered", true, false),
            ("s-3", "not_offered", false, false),
        ] {
            let not = work.start(&ask(id, id), "o-1").unwrap_err();
            assert_eq!((not.why.as_str(), not.sent, not.waits), (why, sent, waits));
        }
    }

    /// An end that may follow a start spends the offer: the work may be running.
    #[test]
    fn work_that_may_have_started_is_never_started_again() {
        let agent = Agent::new("tu", |on, _| match on {
            "run" => Err("uncertain"),
            _ => prepared(),
        });
        let mut work = Work::new(agent.bus.clone());
        work.offer(&ask("o-1", "l-1"), "tidy my notes").unwrap();
        let first = work.start(&ask("s-1", "l-2"), "o-1").unwrap_err();
        assert_eq!((first.why.as_str(), first.sent), ("uncertain", true));
        let again = work.start(&ask("s-2", "l-3"), "o-1").unwrap_err();
        assert_eq!((again.why.as_str(), again.sent), ("not_offered", false));
    }

    /// Work that goes to a computer is said to go there by the name status lists it under.
    #[test]
    fn work_for_a_computer_is_told_by_its_listed_name() {
        let agent = Agent::new("tl", |on, _| match on {
            "targets" => paired(),
            _ => Ok(json!({"ok": true, "id": 9, "prepared_digest": "d",
                "target_alias": "ana-s-mac"})),
        });
        let on = Work::new(agent.bus.clone()).offer(&ask("o-1", "l-1"), "Build me a weather app");
        assert_eq!(on.as_deref(), Ok("computer 2"));
    }

    /// Work a person named a place for goes there, with the agent there; one that isn't there is
    /// refused, and nothing is prepared anywhere else.
    #[test]
    fn work_named_for_a_place_goes_there_or_nowhere() {
        let agent = Agent::new("on", |on, n| match (on, n) {
            ("targets", _) => paired(),
            ("prepare", 3) => Err("target"),
            _ => Ok(json!({"ok": true, "id": 9, "prepared_digest": "d",
                "target_alias": "ana-s-mac"})),
        });
        let mut work = Work::new(agent.bus.clone());
        let mut offer = |id: &str, on: &str| {
            let on = Some(on.to_owned());
            work.offer(
                &TaskAsk {
                    on,
                    ..ask(id, "l-1")
                },
                "tidy my notes",
            )
        };
        for (n, on) in ["computer 2", "claude on computer 2"].iter().enumerate() {
            let went = offer(&format!("o-{n}"), on);
            assert_eq!(went.as_deref(), Ok("computer 2"));
        }
        for (id, on, why) in [
            ("o-2", "computer 7", "no_such_computer"),
            ("o-3", "claude on office", "no_agent_there"),
        ] {
            assert_eq!(offer(id, on), Err(why.to_owned()));
        }
        offer("o-4", "robot").unwrap();
        // A lamp with no agent of its own.
        assert_eq!(offer("o-5", "robot"), Err("no_agent_there".to_owned()));
        let seen = agent.seen();
        let went: Vec<_> = (seen.iter())
            .map(|(id, body)| {
                (
                    id.as_str(),
                    body["target"].as_str(),
                    body["engine"].as_str(),
                )
            })
            .collect();
        assert_eq!(
            went,
            [
                ("o-0", Some("ana-s-mac"), Some("codex")),
                ("o-1", Some("ana-s-mac"), Some("claude")),
                ("o-4", Some("lamp"), None),
                ("o-5", Some("lamp"), None),
            ]
        );
    }

    fn paired() -> Result<Value, &'static str> {
        Ok(
            json!({"ok": true, "targets": [{"alias": "lamp", "engine": "hermes"},
            {"alias": "office", "engine": "codex"},
            {"alias": "ana-s-mac", "engine": "codex", "agents": ["codex", "claude"]}]}),
        )
    }

    /// Where work goes is what pai-tasks kept, and a computer that isn't there changes nothing.
    #[test]
    fn work_goes_where_pai_tasks_keeps_it() {
        let agent = Agent::new("to", |what, _| match what {
            "targets" => paired(),
            "set" => Ok(json!({"ok": true,
                "remote_default": {"computer": "ana-s-mac", "agent": "claude"}})),
            _ => Ok(json!({"ok": true, "remote_default": null})),
        });
        let work = Work::new(agent.bus.clone());
        assert_eq!(
            work.goes_to("s-1", "claude on computer 2"),
            Ok(json!({"name": "work_goes_to", "value": "claude on computer 2"}))
        );
        let seen = agent.seen();
        assert_eq!(seen[0].0, "s-1");
        assert_eq!(
            seen[0].1,
            json!({"computer": "ana-s-mac", "agent": "claude"})
        );
        assert_eq!(
            work.goes_to("s-2", "computer 7"),
            Err("no_such_computer".to_owned())
        );
        assert_eq!(agent.seen().len(), 1, "nothing asked");
        assert_eq!(
            work.goes_to("s-3", "robot"),
            Ok(json!({"name": "work_goes_to", "value": "robot", "already": true}))
        );
    }

    /// A prepare pai-tasks is unsure of is asked again, whole, under a call id of its own.
    #[test]
    fn an_unsure_prepare_is_asked_again_exactly() {
        let agent = Agent::new("ta", |_, n| match n {
            0 => Err("uncertain"),
            _ => prepared(),
        });
        let mut work = Work::new(agent.bus.clone());
        work.offer(&ask("o-1", "l-1"), "tidy my notes").unwrap();
        let seen = agent.seen();
        assert_eq!((seen[0].0.as_str(), seen[1].0.as_str()), ("o-1", "o-1-a1"));
        assert_eq!(seen[0].1, seen[1].1, "the same body, its guard with it");
    }
}
