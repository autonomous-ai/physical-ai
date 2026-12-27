//! Additive bus front end. Only the owner mutates the store. No worker
//! or agent is awaited on the bus thread. Each `tasks/run` goal ends with
//! one end on `act/progress` (`docs/brain-v3-contract.md`), its `ask` the goal's
//! call id: refused is `dropped`, then `did`, `cut` or `failed` as it ends.
use super::*;
use crate::{
    protocol::Guard,
    skill_task::{self, SkillJob, SkillPort},
};
use pai_bus::{
    action::{self, Outcome},
    service::{self, Writer},
};
use pai_ipc::act_ends::ActEnds;
use pai_ipc::start_asks::{Starts, Weighed};
use pai_msgs::{Actor, RobotOutcome, TasksRequest, Went};
use std::collections::VecDeque;

#[path = "bus_yes.rs"]
mod yes;

#[path = "scheduled.rs"]
mod scheduled;

// The agent grant route in pai-control uses only these public reads.
// Its gated prepare, confirm and private result reads stay on its app path.
const CONTROL: &str = "pai-control.service";
const CONTROL_READS: &[&str] = &["status", "targets"];
const VOICE: &str = "pai-voice.service";
/// Brain v3's action layer: `pai-act` is the one writer of the parts' asks, so it asks
/// on the voice's route for a person who wants work stopped, what is going and `tasks/stop`; and for
/// one who says where their work goes, the computers and the default there (contract 0.167). Work is
/// asked for on `tasks/request`, by the mind itself.
const ACT: &str = "pai-act.service";
const ACT_OPS: &[&str] = &[
    "status",
    "tasks_now",
    "get_task",
    "stop",
    "targets",
    "remote_default",
    "remote_default_clear",
];
/// The talker: for a person's question about their computers (contract 0.188), and for the whole of
/// what their work said last, before it tells them (contract 0.312).
const MIND: &str = "pai-mind.service";
const MIND_READS: &[&str] = &["targets", "get_observation"];
/// And that somebody was told what came of their work, from the one who tells it; and, to tell it,
/// the whole of its words.
const MIND_TELLS: &[&str] = &["work_told", "read"];
/// What an agent asks the person whose work it does, from the door its calls come by
/// ([`crate::person_asks`]), and what they answered, from the action layer.
const PERSON_ASK: &[&str] = &["ask_person", "asked"];
const PERSON_ANSWER: &str = "answer_ask";
/// And, once a person has asked it to forget everything about them, that the agents' conversations go
/// too (contract 0.297).
const MIND_FORGETS: &str = "forget_sessions";
/// Signing a person's computer in by a spoken code ([`crate::sign_in`]), for the action layer alone:
/// the code and the address it gives are for the talk that says them, and an answer needs a person's
/// line (`yes`).
const SIGN_IN: &[&str] = &["sign_in_start", "sign_in_state", "sign_in_confirm"];
const SKILLS: &str = skill_task::CALLER_UNIT;
const READS: &[&str] = &[
    "status",
    "targets",
    "list",
    "get_task",
    "get_observation",
    "get_progress",
    "tasks_now",
    "work",
    "work_list",
];
const VOICE_OPS: &[&str] = &[
    "prepare",
    "session",
    "forget_sessions",
    "cancel",
    "stop",
    "observe",
    "claim_speech",
    "ack_speech",
    "told",
    "remote_default",
    "remote_default_clear",
];
const APP: &[&str] = &["app_engine_default", "app_engine_default_state"];

struct Endpoint {
    op: &'static str,
    server: service::Server,
}
struct Waiting {
    rx: Receiver<Result<Value, EngineError>>,
    reply_by: Option<Instant>,
    _slot: Option<StopReply>,
}
impl Waiting {
    fn submit(
        owner: &SyncSender<Work>,
        request: Request,
        route: Route,
        caller_deadline: Instant,
    ) -> Result<Self, &'static str> {
        let slot = if matches!(request, Request::Stop { .. }) {
            Some(StopReply::take().ok_or("busy")?)
        } else {
            None
        };
        let now = Instant::now();
        if caller_deadline <= now {
            return Err("expired");
        }
        let deadline = caller_deadline.min(now + request_bound(&request));
        // The owner checks deadline immediately before starting. A confirm
        // that passed that check may be committing after the client times
        // out. Keep the goal and receiver until the owner answers, so the
        // same call_id can recover the accepted goal on retry.
        let begins = matches!(request, Request::Confirm { .. } | Request::Start { .. });
        let reply_by = (!begins).then_some(deadline);
        let (response, rx) = mpsc::sync_channel(1);
        owner
            .try_send(Work {
                request,
                route,
                deadline,
                response,
            })
            .map_err(|_| "busy")?;
        Ok(Self {
            rx,
            reply_by,
            _slot: slot,
        })
    }
    fn take(&self) -> Option<Result<Value, String>> {
        match self.rx.try_recv() {
            Ok(result) => Some(result.map_err(|e| e.code.into())),
            Err(mpsc::TryRecvError::Empty)
                if self.reply_by.is_none_or(|end| Instant::now() < end) =>
            {
                None
            }
            Err(_) => Some(Err("uncertain".into())),
        }
    }
}
struct Confirmation {
    /// None for what is asked for on `tasks/request`.
    goal: Option<action::Goal>,
    /// The work it starts; one asked for there has none, and its number comes with the answer.
    id: Option<u64>,
    wait: Waiting,
    ask: RunAsk,
    accepted: Option<scheduled::Acceptance>,
}
/// One `tasks/run` goal as an ask (`docs/brain-v3-contract.md`): its id (the
/// goal's call id), its cause (the confirm's, when it carries one) and when it
/// came.
#[derive(Clone)]
struct RunAsk {
    id: String,
    cause: Option<String>,
    began_us: u64,
    /// The work it became, by its number, once there is one.
    task: Option<u64>,
}
enum Active {
    Task {
        id: u64,
        /// The store's revision once it was begun: an older report doesn't know it yet.
        begun: u64,
        last: Value,
        stop: Option<Waiting>,
    },
    Skill {
        job: SkillJob,
        stopping: bool,
        reported: bool,
    },
}
pub(super) struct Bridge {
    services: Vec<Endpoint>,
    run: action::Server,
    watch: bool,
    port: Option<SkillPort>,
    calls: Vec<(usize, service::Request, Waiting)>,
    confirmations: Vec<Confirmation>,
    active: BTreeMap<String, Active>,
    answers: VecDeque<(String, Value)>,
    /// Where each run's end is told, when it could be declared.
    outcomes: Option<ActEnds>,
    /// Each accepted goal's ask, by key.
    asks: BTreeMap<String, RunAsk>,
    /// The sign-in being asked about and the lines called for the lamp, for its answer.
    yeses: yes::Yeses,
    /// What either mind asks for (`tasks/request`), when that could be read.
    starts: Option<Starts>,
    scheduled: Option<scheduled::Starts>,
}

/// One `tasks/run` ask's end (`act/progress`), with the confirm's cause when
/// it carried one (one that is no id is left out). A reason that is no
/// short code is left out; a failure with none says `failed`. A call id the
/// contract takes as no ask id (too long, or other than letters, digits and
/// `-_.:@`) gets no outcome: the message's own check refuses it, and the goal
/// is served as before.
fn tell(out: &mut Option<ActEnds>, ask: &RunAsk, went: Went, why: Option<&str>) {
    let Some(out) = out else { return };
    let at_us = pai_bus::monotonic_us();
    let why = why
        .map(|why| why.replace(' ', "_"))
        .filter(|why| pai_msgs::is_code(why))
        .or_else(|| (went == Went::Failed).then(|| "failed".to_owned()));
    let outcome = RobotOutcome {
        ask: ask.id.clone(),
        cause: ask.cause.clone().filter(|cause| pai_msgs::is_id(cause)),
        who: Actor::Tasks,
        what: "run".to_owned(),
        outcome: went,
        // A completed job changed from asked to done. Its words stay with the job.
        effect: (went == Went::Did && ask.task.is_some()).then_some(pai_msgs::Effect::Changed),
        changes: Vec::new(),
        why,
        by: None,
        by_ask: None,
        from: None,
        at_us,
        took_ms: at_us.saturating_sub(ask.began_us) / 1_000,
        undone: Vec::new(),
        heard: None,
    };
    if outcome.check().is_ok() {
        let _ = out.tell_for(at_us, &outcome, ask.task);
    }
}

/// The public action result keeps its shape. The part that asked
/// also needs the reason the work never got under way.
fn finish_ask(
    out: &mut Option<ActEnds>,
    ask: &RunAsk,
    outcome: Outcome,
    body: &Value,
    reason: Option<&str>,
) {
    let went = match outcome {
        Outcome::Succeeded => Went::Did,
        Outcome::Cancelled => Went::Cut,
        Outcome::Failed => Went::Failed,
    };
    let why = (went != Went::Did)
        .then(|| reason.or_else(|| body["state"].as_str()))
        .flatten();
    tell(out, ask, went, why);
}

/// Whether a confirm refused with `code` may have been committed all the same.
fn may_have_begun(code: &str) -> bool {
    matches!(code, "uncertain" | "storage")
}

fn parse(op: &str, body: &Value) -> Result<Request, &'static str> {
    let mut fields = body.as_object().ok_or("bad_request")?.clone();
    fields.entry("op").or_insert(json!(op));
    let request = Request::parse(&Value::Object(fields).to_string().into_bytes())?;
    if request.name() != op {
        return Err("wrong_operation");
    }
    // A Brain v3 ask's claim is the contract's `Claim`, checked as such.
    let claim = match &request {
        Request::Prepare { claim, .. } | Request::Confirm { claim, .. } => claim.as_ref(),
        _ => None,
    };
    if claim.is_some_and(|claim| claim.check().is_err()) {
        return Err("bad_request");
    }
    Ok(request)
}

fn route(request: &Request, unit: Option<&str>) -> Result<Route, &'static str> {
    match unit {
        // The action layer only for its own ops (`ACT_OPS`), in the route itself as well as in the
        // bus's writers, so neither alone admits it to more.
        Some(VOICE) if !request.app() && !MIND_TELLS.contains(&request.name()) => {
            Ok(if request.trusted() {
                Route::Voice
            } else {
                Route::Public
            })
        }
        Some(ACT)
            if !request.app()
                && (ACT_OPS.contains(&request.name()) || SIGN_IN.contains(&request.name())) =>
        {
            Ok(if request.trusted() {
                Route::Voice
            } else {
                Route::Public
            })
        }
        Some(APP_CALLER_UNIT) if request.app() => Ok(Route::App),
        Some(u) if UPDATE_CALLER_UNITS.contains(&u) && update_read_may(request) => {
            Ok(Route::UpdateRead)
        }
        Some(CONTROL) if PERSON_ASK.contains(&request.name()) => Ok(Route::Voice),
        Some(ACT) if request.name() == PERSON_ANSWER => Ok(Route::Voice),
        Some(CONTROL) if CONTROL_READS.contains(&request.name()) => Ok(Route::Public),
        Some(MIND) if MIND_READS.contains(&request.name()) => Ok(Route::Public),
        Some(MIND) if MIND_TELLS.contains(&request.name()) || request.name() == MIND_FORGETS => {
            Ok(Route::Voice)
        }
        _ => Err("untrusted"),
    }
}

fn writers(op: &str) -> Vec<Writer> {
    if op == "answer" {
        return vec![Writer::new(SKILLS, "pai")];
    }
    if PERSON_ASK.contains(&op) {
        return vec![Writer::new(CONTROL, "pai")];
    }
    if SIGN_IN.contains(&op) || op == PERSON_ANSWER {
        return vec![Writer::new(ACT, "pai")];
    }
    if MIND_TELLS.contains(&op) {
        return vec![Writer::new(MIND, "pai")];
    }
    let mut writers = if APP.contains(&op) {
        vec![Writer::new(APP_CALLER_UNIT, "pai")]
    } else {
        vec![Writer::new(VOICE, "root")]
    };
    if op == "app_engine_default_state" {
        writers.extend(UPDATE_CALLER_UNITS.map(|unit| Writer::new(unit, "root")));
    }
    if CONTROL_READS.contains(&op) {
        writers.push(Writer::new(CONTROL, "pai"));
    }
    if MIND_READS.contains(&op) || op == MIND_FORGETS {
        writers.push(Writer::new(MIND, "pai"));
    }
    if ACT_OPS.contains(&op) {
        writers.push(Writer::new(ACT, "pai"));
    }
    writers
}
fn stem(op: &str) -> String {
    let mut name = String::from("pai_msgs/Tasks");
    for word in op.strip_prefix("app_").unwrap_or(op).split('_') {
        name.push_str(&word[..1].to_ascii_uppercase());
        name.push_str(&word[1..]);
    }
    name
}

/// The store's guard as it stands, for the request `request_id`.
fn guard_now(current: &Mutex<Report>, request_id: String) -> io::Result<Guard> {
    let report = current
        .lock()
        .map_err(|_| io::Error::other("tasks report"))?;
    Ok(Guard {
        store_id: report.summary["store_id"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        revision: report.summary["revision"].as_u64().unwrap_or_default(),
        request_id,
    })
}

/// `tasks/request`, from either mind alone.
#[cfg(all(target_os = "linux", not(test)))]
fn asks(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    let (kind, writers) = (TasksRequest::TYPE, TasksRequest::WRITERS);
    bus.subscribe_from(TasksRequest::TOPIC, TasksRequest::READER, kind, writers)
}

/// Read typed off a lamp, as the verdicts are ([`yes::subscribe`]).
#[cfg(not(all(target_os = "linux", not(test))))]
fn asks(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(
        TasksRequest::TOPIC,
        TasksRequest::READER,
        TasksRequest::TYPE,
    )
}

/// `tasks/request` and what a start is weighed by, each from its own writers.
fn starts(bus: &Bus) -> Option<Starts> {
    let subscribe = |bus: &Bus, topic: &str, kind: &str, writers: &'static [pai_bus::Writer]| {
        yes::subscribe(bus, topic, "tasks_starts", kind, writers)
    };
    asks(bus)
        .and_then(|asks| Starts::open(asks, bus, subscribe))
        .inspect_err(|error| eprintln!("pai-tasks: {}: {error}", TasksRequest::TOPIC))
        .ok()
}

impl Bridge {
    pub(super) fn bind(
        bus: &Bus,
        app: bool,
        watch: bool,
        port: Option<SkillPort>,
    ) -> io::Result<Self> {
        let mut services = Vec::new();
        let mut allowed = writers("confirm");
        if port.is_some() {
            allowed.extend(writers("answer"))
        }
        for &op in READS
            .iter()
            .chain(VOICE_OPS)
            .chain(SIGN_IN)
            .chain(MIND_TELLS)
            .chain(PERSON_ASK)
            .chain(&[PERSON_ANSWER])
            .chain(if app { APP } else { &[] })
            .chain(if port.is_some() { &["answer"][..] } else { &[] })
        {
            let server = service::Server::bind_private(
                bus,
                &format!("tasks/{op}"),
                &stem(op),
                "tasks",
                &writers(op),
            )?;
            services.push(Endpoint { op, server });
        }
        let run =
            action::Server::bind_private(bus, "tasks/run", "pai_msgs/TasksRun", "tasks", &allowed)?;
        let outcomes = ActEnds::on(bus, "tasks")
            .inspect_err(|error| eprintln!("pai-tasks: act/progress: {error}"))
            .ok();
        Ok(Self {
            services,
            run,
            watch,
            port,
            calls: vec![],
            confirmations: vec![],
            active: BTreeMap::new(),
            answers: VecDeque::new(),
            // A delivered request needs a durable receipt and one end, even
            // when the owner refuses it before a task number exists.
            starts: outcomes.as_ref().and_then(|_| starts(bus)),
            outcomes,
            asks: BTreeMap::new(),
            yeses: yes::Yeses::bind(bus),
            scheduled: watch.then(|| scheduled::Starts::open(bus)).transpose()?,
        })
    }

    /// The asks `open` as the tasks part starts: each ends here as its work does, as if it had begun now.
    /// Whoever held the goal lost it with the last run, so no goal is told, as of a skill's.
    /// Of the asks the last run had (`left`), one with no work kept never became any: it ends here.
    pub(super) fn take_up(
        &mut self,
        open: Vec<crate::engine::OpenAsk>,
        left: Vec<pai_msgs::ActHeldAsk>,
    ) {
        for left in &left {
            if open.iter().any(|one| one.ask == left.id) {
                continue;
            }
            let ask = RunAsk {
                id: left.id.clone(),
                cause: left.cause.clone(),
                began_us: left.at_us,
                task: None,
            };
            let not_known = Some(pai_ipc::act_ends::NOT_KNOWN);
            tell(&mut self.outcomes, &ask, Went::Failed, not_known);
        }
        for one in open {
            let key = format!("{}/{}", TasksRequest::TOPIC, one.ask);
            let task = Active::Task {
                id: one.task,
                begun: 0,
                last: Value::Null,
                stop: None,
            };
            self.active.insert(key.clone(), task);
            // Receipt time survives a service restart. The person's line
            // can be much older than the ask, for example after a lookup.
            let began_us = left
                .iter()
                .find(|held| held.id == one.ask)
                .map_or(one.line_us, |held| held.at_us);
            let ask = RunAsk {
                id: one.ask,
                cause: one.cause,
                began_us,
                task: Some(one.task),
            };
            self.asks.insert(key, ask);
        }
    }

    fn services(&mut self, owner: &SyncSender<Work>) {
        for i in (0..self.calls.len()).rev() {
            if let Some(result) = self.calls[i].2.take() {
                let (index, req, _) = self.calls.swap_remove(i);
                // Its question given to be asked: an answer to it needs a line after this.
                if SIGN_IN.contains(&self.services[index].op)
                    && let Ok(view) = &result
                    && view["sign_in"] == "asking"
                    && let Some(id) = view["id"].as_u64()
                {
                    self.yeses.asking(id, Instant::now());
                }
                let _ = self.services[index].server.reply(req, result);
            }
        }
        // One poll for all short services on an idle tick. Never wait
        // for a request while a socket or action could need attention.
        let ready = {
            let mut fds: Vec<_> = self
                .services
                .iter()
                .map(|ep| PollFd::new(&ep.server, PollFlags::IN))
                .collect();
            let zero = Timespec {
                tv_sec: 0,
                tv_nsec: 0,
            };
            if !matches!(poll(&mut fds, Some(&zero)), Ok(n) if n > 0) {
                return;
            }
            fds.iter()
                .enumerate()
                .filter_map(|(i, fd)| fd.revents().contains(PollFlags::IN).then_some(i))
                .collect::<Vec<_>>()
        };
        for index in ready {
            let endpoint = &mut self.services[index];
            let Ok(Some(req)) = endpoint.server.recv(Duration::ZERO) else {
                continue;
            };
            if endpoint.op == "answer" {
                let answer = self
                    .answers
                    .iter()
                    .find(|(id, _)| Some(id.as_str()) == req.body["goal_id"].as_str())
                    .map(|(_, body)| body.clone())
                    .ok_or_else(|| "not_found".to_owned());
                let _ = endpoint.server.reply(req, answer);
                continue;
            }
            let result = (|| {
                if self.calls.len() >= REQUEST_QUEUE {
                    return Err("busy");
                }
                let request = parse(endpoint.op, &req.body)?;
                let route = route(&request, req.caller.unit.as_deref())?;
                if let Request::SignInConfirm { id, cause, .. } = &request {
                    self.yeses.sign_in(*id, Some(cause), Instant::now())?;
                }
                Waiting::submit(owner, request, route, req.deadline)
            })();
            match result {
                Ok(wait) => self.calls.push((index, req, wait)),
                Err(e) => {
                    let _ = endpoint.server.reply(req, Err(e.into()));
                }
            }
        }
    }

    /// `ask` is this part's from here on, until its end is told. False when it couldn't be written down.
    fn keeps(&self, ask: &RunAsk) -> bool {
        let Some(outcomes) = self.outcomes.as_ref().filter(|_| pai_msgs::is_id(&ask.id)) else {
            return true;
        };
        let held = pai_msgs::ActHeldAsk {
            id: ask.id.clone(),
            cause: ask.cause.clone().filter(|cause| pai_msgs::is_id(cause)),
            who: Actor::Tasks,
            what: "run".to_owned(),
            at_us: ask.began_us.max(1),
        };
        outcomes.holds().keeps(held)
    }

    fn goal(&mut self, owner: &SyncSender<Work>, goal: action::Goal) -> io::Result<()> {
        let mut ask = RunAsk {
            id: goal.call_id.clone(),
            cause: goal.body["cause"].as_str().map(str::to_owned),
            began_us: pai_bus::monotonic_us(),
            task: None,
        };
        if !self.keeps(&ask) || Instant::now() >= goal.deadline {
            tell(&mut self.outcomes, &ask, Went::Dropped, Some("too_late"));
            return self.run.refuse(goal, "too_late");
        }
        if goal.caller.unit.as_deref() == Some(SKILLS) {
            let job = self
                .port
                .as_ref()
                .ok_or("disabled")
                .and_then(|port| port.reserve(goal.body.clone()));
            return match job {
                Ok(job) => {
                    let key = match self.run.accept(goal) {
                        Ok(key) => key,
                        Err(error) => {
                            // The job was never begun: nothing ran.
                            let why = if error.kind() == io::ErrorKind::WouldBlock {
                                "busy"
                            } else {
                                "unavailable"
                            };
                            tell(&mut self.outcomes, &ask, Went::Dropped, Some(why));
                            return Ok(());
                        }
                    };
                    self.asks.insert(key.clone(), ask);
                    job.begin();
                    self.active.insert(
                        key,
                        Active::Skill {
                            job,
                            stopping: false,
                            reported: false,
                        },
                    );
                    Ok(())
                }
                Err(e) => {
                    tell(&mut self.outcomes, &ask, Went::Dropped, Some(e));
                    self.run.refuse(goal, e)
                }
            };
        }
        let result = (|| {
            if !self.watch {
                return Err("watch_disabled");
            }
            let mut request = parse("confirm", &goal.body)?;
            let route = route(&request, goal.caller.unit.as_deref())?;
            let (id, cause) = match &mut request {
                Request::Confirm { id, cause, ask, .. } => {
                    // As on its outcome: a call id the contract takes as no ask's isn't told.
                    *ask = Some(goal.call_id.clone()).filter(|id| pai_msgs::is_id(id));
                    (*id, cause.clone())
                }
                _ => return Err("bad_request"),
            };
            if self.confirmations.len() >= REQUEST_QUEUE
                || self.confirmations.iter().any(|c| c.id == Some(id))
                || self
                    .active
                    .values()
                    .any(|a| matches!(a,Active::Task{id:other,..} if *other==id))
            {
                return Err("busy");
            }
            Ok((
                id,
                cause,
                Waiting::submit(owner, request, route, goal.deadline)?,
            ))
        })();
        match result {
            Ok((id, cause, wait)) => {
                (ask.cause, ask.task) = (cause, Some(id));
                self.confirmations.push(Confirmation {
                    goal: Some(goal),
                    accepted: None,
                    id: Some(id),
                    wait,
                    ask,
                });
            }
            Err(reason) => {
                tell(&mut self.outcomes, &ask, Went::Dropped, Some(reason));
                self.run.refuse(goal, reason)?
            }
        }
        Ok(())
    }

    /// Work or a skill asked for on `tasks/request`, now that it is known whose start it is. The ask itself
    /// is the guard: its id is the request's, so the same ask twice is one run, and nothing the
    /// asker read before it matters.
    fn start(
        &mut self,
        owner: &SyncSender<Work>,
        current: &Mutex<Report>,
        asked: Weighed,
        accepted: Option<scheduled::Acceptance>,
    ) {
        let (asked, may) = asked;
        let ask = RunAsk {
            id: asked.id.clone(),
            cause: asked.cause.clone(),
            began_us: pai_bus::monotonic_us(),
            task: None,
        };
        // What was set for a time is the schedule's until it begins: refused, it stays due and is offered
        // again under the same id, so before that it has no end here and stands on no list.
        if accepted.is_none() {
            // Asked again after its end: it has that one and no other, so nothing is begun under it.
            if (self.outcomes.as_mut()).is_some_and(|ends| ends.tells_again(&ask.id)) {
                return;
            }
            // A replay while the first request is being decided or followed
            // belongs to that request. A second refusal could end it early.
            if self.confirmations.iter().any(|c| c.ask.id == ask.id)
                || self.asks.values().any(|active| active.id == ask.id)
            {
                return;
            }
            if !self.keeps(&ask) {
                return tell(&mut self.outcomes, &ask, Went::Dropped, Some("busy"));
            }
        }
        let sent = may.and_then(|()| {
            if !self.watch {
                return Err("watch_disabled");
            }
            if self.confirmations.len() >= REQUEST_QUEUE {
                return Err("busy");
            }
            let request = Request::Start {
                occasion: Some(Box::new(crate::handover::Occasion::new(
                    &asked,
                    accepted.is_some(),
                ))),
                guard: guard_now(current, asked.id).map_err(|_| "unavailable")?,
                skill: asked.skill,
                on: asked.on,
                words: asked.words,
                cause: asked.cause,
                line_us: asked.line_us,
                person: asked.person,
                tell: asked.tell,
            };
            let until = Instant::now() + request_bound(&request);
            Waiting::submit(
                owner,
                request,
                if accepted.is_some() {
                    Route::Scheduled
                } else {
                    Route::Voice
                },
                until,
            )
        });
        match sent {
            Ok(wait) => self.confirmations.push(Confirmation {
                goal: None,
                accepted,
                id: None,
                wait,
                ask,
            }),
            // A scheduled request stays due until the owner can take it.
            Err(why) => match accepted {
                Some(back) => {
                    let _ = back.try_send(Err(why.to_owned()));
                }
                None => tell(&mut self.outcomes, &ask, Went::Dropped, Some(why)),
            },
        }
    }

    fn cancel(
        &mut self,
        key: &str,
        owner: &SyncSender<Work>,
        current: &Mutex<Report>,
    ) -> io::Result<()> {
        match self.active.get_mut(key) {
            Some(Active::Skill { stopping, .. }) => *stopping = true,
            Some(Active::Task { id, stop, .. }) if stop.is_none() => {
                let guard = guard_now(current, random_id()?)?;
                match Waiting::submit(
                    owner,
                    Request::Stop {
                        guard,
                        id: *id,
                        wait_ms: None,
                    },
                    Route::Voice,
                    Instant::now() + STOP_REQUEST_DEADLINE,
                ) {
                    Ok(wait) => *stop = Some(wait),
                    Err(e) => self.run.refuse_cancel(key, e)?,
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn tick(&mut self, owner: &SyncSender<Work>, current: &Mutex<Report>) {
        self.yeses.read();
        self.services(owner);
        let asked = (self.starts.as_mut()).map(|starts| starts.look(pai_bus::monotonic_us()));
        for asked in asked.into_iter().flatten() {
            self.start(owner, current, asked, None);
        }
        if let Some((ask, accepted)) = self.scheduled.as_mut().and_then(scheduled::Starts::take) {
            self.start(owner, current, (ask, Ok(())), Some(accepted));
        }
        if let Ok(Some(goal)) = self.run.recv_goal(Duration::ZERO) {
            let _ = self.goal(owner, goal);
        }
        for i in (0..self.confirmations.len()).rev() {
            if let Some(answer) = self.confirmations[i].wait.take() {
                let Confirmation {
                    goal,
                    id,
                    mut ask,
                    accepted,
                    ..
                } = self.confirmations.swap_remove(i);
                if let Some(accepted) = accepted {
                    // No start, no acknowledgement. An already committed delivery
                    // gets its missing acknowledgement but no second outcome.
                    match &answer {
                        Ok(v) if v["ok"] == true => {
                            let _ = accepted.try_send(Ok(()));
                            if v["already_started"] == true {
                                continue;
                            }
                        }
                        other => {
                            let why = other.as_ref().err().map_or("not_confirmed", String::as_str);
                            let _ = accepted.try_send(Err(why.to_owned()));
                            continue;
                        }
                    }
                    // It has begun, so it is this part's from here on. Could it not be written down, its
                    // end is told all the same.
                    let _ = self.keeps(&ask);
                }
                // The owner committed a confirm it answered `ok`: if the goal can't be
                // taken then, the work may run anyway, so it is `failed`, `uncertain`.
                let refused = match answer {
                    // No goal is told how it goes: its key is no goal's.
                    Ok(v) if v["ok"] == true => {
                        ask.task = ask.task.or(v["id"].as_u64());
                        match goal.map_or_else(
                            || Ok(format!("{}/{}", TasksRequest::TOPIC, ask.id)),
                            |goal| self.run.accept(goal),
                        ) {
                            Ok(key) => {
                                self.asks.insert(key.clone(), ask.clone());
                                self.active.insert(
                                    key,
                                    Active::Task {
                                        id: id.or(v["id"].as_u64()).unwrap_or_default(),
                                        begun: v["revision"].as_u64().unwrap_or_default(),
                                        last: Value::Null,
                                        stop: None,
                                    },
                                );
                                None
                            }
                            Err(_) => {
                                let why = Some("uncertain");
                                tell(&mut self.outcomes, &ask, Went::Failed, why);
                                None
                            }
                        }
                    }
                    Err(code) => {
                        let _ = goal.map(|goal| self.run.refuse(goal, &code));
                        // As `actions/done` tells it (runtime.rs): a storage error can follow
                        // a commit, so neither proves the work did not start.
                        if may_have_begun(&code) {
                            let why = Some("uncertain");
                            tell(&mut self.outcomes, &ask, Went::Failed, why);
                            None
                        } else {
                            Some(code)
                        }
                    }
                    _ => {
                        let _ = goal.map(|goal| self.run.refuse(goal, "not_confirmed"));
                        Some("not_confirmed".to_owned())
                    }
                };
                if let Some(why) = refused {
                    tell(&mut self.outcomes, &ask, Went::Dropped, Some(&why));
                }
            }
        }
        if let Ok(Some(cancel)) = self.run.recv_cancel(Duration::ZERO) {
            let _ = self.cancel(&cancel.goal_id, owner, current);
        }
        self.active.retain(|key, active| {
            let Some((outcome, body, reason)) =
                active.advance(key, &mut self.run, current, &mut self.answers)
            else {
                return true;
            };
            let _ = self.run.finish(key, outcome, &body);
            if let Some(ask) = self.asks.remove(key) {
                finish_ask(&mut self.outcomes, &ask, outcome, &body, reason.as_deref());
            }
            false
        });
    }
}

impl Active {
    fn advance(
        &mut self,
        key: &str,
        run: &mut action::Server,
        current: &Mutex<Report>,
        answers: &mut VecDeque<(String, Value)>,
    ) -> Option<(Outcome, Value, Option<String>)> {
        match self {
            Self::Skill {
                job,
                stopping,
                reported,
            } => {
                // The runner registers its lane only after validation and
                // setup. Keep looking if the cancel beat registration.
                if *stopping {
                    job.cancel();
                }
                if !*reported && job.ready.load(Ordering::Acquire) {
                    *reported = true;
                    let _ = run.feedback(key, &json!({"state":"getting_ready"}));
                }
                let answer = match job.answer.try_recv() {
                    Ok(answer) => answer,
                    Err(mpsc::TryRecvError::Empty) => return None,
                    Err(_) => json!({"ok":false,"error":"unavailable"}),
                };
                let outcome = if answer[skill_task::STOPPED] == true {
                    Outcome::Cancelled
                } else if answer["ok"] == true {
                    Outcome::Succeeded
                } else {
                    Outcome::Failed
                };
                if answers.len() >= REQUEST_QUEUE {
                    answers.pop_front();
                }
                answers.push_back((key.to_owned(), answer));
                Some((outcome, json!({"answer":"tasks/answer"}), None))
            }
            Self::Task {
                id,
                begun,
                last,
                stop,
            } => {
                if let Some(wait) = stop {
                    let result = wait.take()?;
                    *stop = None;
                    if matches!(result,Ok(ref v) if matches!(v["stop"].as_str(),Some("stopped"|"not_started")))
                    {
                        return Some((Outcome::Cancelled, json!({"state":"cancelled"}), None));
                    }
                    let _ = run.refuse_cancel(key, "stop_unconfirmed");
                }
                let report = current.lock().ok()?;
                if report.summary["revision"]
                    .as_u64()
                    .is_some_and(|at| at < *begun)
                {
                    return None;
                }
                let (state, observation, why) = report
                    .actions
                    .get(id)
                    .cloned()
                    .unwrap_or(("missing", None, None));
                let progress = report
                    .status
                    .as_ref()
                    .and_then(|(_, s)| s.tasks.iter().find(|t| t.task == *id));
                let body = json!({
                    "state":state,"id":*id,"observation_id":observation,
                    "changes":progress.map(|p|p.changes),"working_s":progress.and_then(|p|p.working_s)
                });
                drop(report);
                match state {
                    "answered" => Some((Outcome::Succeeded, body, None)),
                    "failed" | "missing" => Some((Outcome::Failed, body, why)),
                    "cancelled" => Some((Outcome::Cancelled, body, None)),
                    _ => {
                        if *last != body && run.feedback(key, &body).is_ok() {
                            *last = body;
                        }
                        None
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    /// The action layer stops work and says where work goes, beside the voice, on the voice's route,
    /// and nothing else: it starts none.
    fn the_action_layer_may_stop_work_and_start_none() {
        let mind = Writer::new(MIND, "pai");
        let act = Writer::new(ACT, "pai");
        for op in ACT_OPS {
            assert_eq!(writers(op).contains(&mind), MIND_READS.contains(op), "{op}");
            assert!(writers(op).contains(&act), "{op}");
        }
        for op in [
            "prepare",
            "confirm",
            "cancel",
            "forget_sessions",
            "session",
            "list",
            "answer",
        ] {
            assert_eq!(writers(op).contains(&mind), op == MIND_FORGETS, "{op}");
            assert!(!writers(op).contains(&act), "{op}");
        }
        let confirm = parse(
            "confirm",
            &json!({"id":1,"guard":{"store_id":"s","revision":0,"request_id":"r"},
                "prepared_digest":"d","session_id":"x","cause":"l-1",
                "claim":{"source":"pai-act","priority":"person","clock_id":"b","until_us":1}}),
        )
        .unwrap();
        for unit in [MIND, ACT] {
            assert!(route(&confirm, Some(unit)).is_err(), "{unit}");
        }
        assert_eq!(route(&confirm, Some(VOICE)), Ok(Route::Voice));
        // The route admits it only for its own ops.
        assert!(route(&parse("forget_sessions", &json!({})).unwrap(), Some(ACT)).is_err());
        // A claim that is not the contract's `Claim` is refused.
        let bad = parse(
            "confirm",
            &json!({"id":1,"guard":{"store_id":"s","revision":0,"request_id":"r"},
                "prepared_digest":"d","session_id":"x",
                "claim":{"source":"","priority":"person","clock_id":"b","until_us":1}}),
        );
        assert_eq!(bad.unwrap_err(), "bad_request");
        let Request::Confirm { cause, claim, .. } = &confirm else {
            panic!("a confirm")
        };
        assert_eq!(cause.as_deref(), Some("l-1"));
        assert_eq!(claim.as_ref().unwrap().source, "pai-act");
    }

    /// The talker reads the computers for a person's question, and has the agents' conversations
    /// forgotten when they ask to be. It asks nothing else.
    #[test]
    fn the_talker_reads_the_computers_and_what_work_said_and_has_the_sessions_forgotten() {
        let mind = Writer::new(MIND, "pai");
        for op in READS.iter().chain(VOICE_OPS).chain(APP).chain(&["answer"]) {
            let may = MIND_READS.contains(op) || *op == MIND_FORGETS;
            assert_eq!(writers(op).contains(&mind), may, "{op}");
        }
        assert_eq!(
            route(&Request::ForgetSessions {}, Some(MIND)),
            Ok(Route::Voice)
        );
        assert_eq!(route(&Request::Targets {}, Some(MIND)), Ok(Route::Public));
        assert!(route(&Request::Status {}, Some(MIND)).is_err());
    }

    #[test]
    fn operation_and_authority_are_separate() {
        assert!(parse("status", &json!({"op":"forget_sessions"})).is_err());
        assert!(parse("status", &json!({"caller":VOICE})).is_err());
        assert_eq!(route(&Request::Status {}, Some(CONTROL)), Ok(Route::Public));
        assert!(
            route(
                &Request::GetObservation {
                    id: 1,
                    observation_id: 1
                },
                Some(CONTROL)
            )
            .is_err()
        );
        let trusted = parse("forget_sessions", &json!({})).unwrap();
        assert_eq!(route(&trusted, Some(VOICE)), Ok(Route::Voice));
        for unit in [
            None,
            Some(SKILLS),
            Some(APP_CALLER_UNIT),
            Some("pai-play.service"),
        ] {
            assert!(route(&trusted, unit).is_err());
        }
        let read = parse("app_engine_default_state", &json!({})).unwrap();
        for unit in UPDATE_CALLER_UNITS {
            assert_eq!(route(&read, Some(unit)), Ok(Route::UpdateRead));
        }
        assert_eq!(route(&read, Some(APP_CALLER_UNIT)), Ok(Route::App));
        assert!(route(&read, Some(VOICE)).is_err());
        // Signing in is the action layer's alone on the bus: not the voice's, the app's or a mind's.
        for op in SIGN_IN {
            let body = match *op {
                "sign_in_confirm" => json!({"id": 1, "answer": "yes", "cause": "line-1"}),
                _ => json!({}),
            };
            let request = parse(op, &body).unwrap();
            assert_eq!(route(&request, Some(ACT)), Ok(Route::Voice));
            for unit in [CONTROL, MIND, SKILLS, APP_CALLER_UNIT] {
                assert!(route(&request, Some(unit)).is_err(), "{op} {unit}");
            }
            assert_eq!(writers(op), [Writer::new(ACT, "pai")]);
        }
        // The whole of what work said last is read by who tells it, and by nobody beside the voice.
        let whole = json!({"id": 1, "observation_id": 2});
        let whole = parse("get_observation", &whole).unwrap();
        assert_eq!(route(&whole, Some(MIND)), Ok(Route::Public));
        for unit in [CONTROL, ACT, SKILLS, APP_CALLER_UNIT] {
            assert!(route(&whole, Some(unit)).is_err(), "{unit}");
        }
        // An agent's question comes by its door, and the person's answer by the action layer.
        for (op, body, from) in [
            (
                "ask_person",
                json!({"id": 1, "question": "Shall I send it?"}),
                CONTROL,
            ),
            ("asked", json!({"id": 1, "word": 2}), CONTROL),
            (
                "ask_person",
                json!({"run":"run-1","skill":"desk","until_us":33,"question":"Send?","say":["Ben"]}),
                CONTROL,
            ),
            (
                "asked",
                json!({"run":"run-1","id":1,"word":2,"finish":true}),
                CONTROL,
            ),
            (
                PERSON_ANSWER,
                json!({"id": 1, "word": 2, "words": "Yes.", "yes": true, "line_us": 3}),
                ACT,
            ),
        ] {
            let request = parse(op, &body).unwrap();
            for unit in [CONTROL, ACT, MIND, SKILLS, APP_CALLER_UNIT] {
                assert_eq!(
                    route(&request, Some(unit)).is_ok(),
                    unit == from,
                    "{op} {unit}"
                );
            }
            assert_eq!(writers(op), [Writer::new(from, "pai")]);
        }
        // That they were told what came of their work is the mind's word alone.
        let told = json!({"store_id": "s", "id": 1, "word": 2});
        let told = parse("work_told", &told).unwrap();
        assert_eq!(route(&told, Some(MIND)), Ok(Route::Voice));
        for unit in [CONTROL, ACT, SKILLS, APP_CALLER_UNIT] {
            assert!(route(&told, Some(unit)).is_err(), "{unit}");
        }
        assert_eq!(writers("work_told"), [Writer::new(MIND, "pai")]);
        // So are the whole words of work, which are whose it is.
        let read = parse("read", &json!({"store_id": "s", "id": 1})).unwrap();
        assert_eq!(route(&read, Some(MIND)), Ok(Route::Voice));
        assert!(route(&read, Some(CONTROL)).is_err() && route(&read, Some(ACT)).is_err());
        let link = json!({"store_id":"s","beside":"mind-first-a2","person":"p-0123456789abcdef"});
        let first = parse("read", &link).unwrap();
        assert_eq!(route(&first, Some(MIND)), Ok(Route::Voice));
        for unit in [CONTROL, ACT, SKILLS, APP_CALLER_UNIT, VOICE] {
            assert!(route(&first, Some(unit)).is_err(), "{unit}");
        }
        let mut mixed = link;
        mixed["id"] = json!(1);
        assert!(parse("read", &mixed).is_err());
        assert!(parse("read", &json!({"store_id":"s","beside":"mind-first-a2"})).is_err());
        assert_eq!(writers("read"), [Writer::new(MIND, "pai")]);
        assert_eq!(stem("read"), pai_msgs::TaskWords::TYPE);
        for op in READS.iter().chain(VOICE_OPS).chain(APP) {
            assert!(!op.contains("sign_in"));
            assert!(stem(op).strip_prefix("pai_msgs/").unwrap().len() <= 25);
        }
    }

    #[test]
    fn admission_is_bounded_and_owner_errors_are_codes_only() {
        let (tx, rx) = mpsc::sync_channel(1);
        let submit = || {
            Waiting::submit(
                &tx,
                Request::Status {},
                Route::Public,
                Instant::now() + Duration::from_secs(5),
            )
        };
        let pending = submit().unwrap();
        assert!(pending.take().is_none());
        assert!(matches!(submit(), Err("busy")));
        let work = rx.recv().unwrap();
        assert!(work.deadline <= Instant::now() + REQUEST_DEADLINE);
        work.response
            .send(Err(EngineError {
                code: "stale_session",
                message: "private words",
            }))
            .unwrap();
        assert_eq!(pending.take(), Some(Err("stale_session".into())));
    }
}

#[cfg(test)]
#[path = "bus_transport_tests.rs"]
mod bus_transport_tests;
