//! [`Session`]: the [`AgentSession`] over Hermes' own API server (the
//! pinned v0.22.2 `gateway/platforms/api_server*.py`), its Runs API, on
//! loopback with the server's Bearer key. Synchronous: plain HTTP/1.1
//! ([`http`]), one thread per run following its SSE ([`follow`]), callers
//! waiting on a `Condvar` with their own deadline. Runs move only in
//! [`runs`].
//!
//! - Ready: `GET /health` 200 and `GET /v1/capabilities` (the key accepted,
//!   the Runs features there).
//! - A session for each hand-over: `POST /v1/runs {input, session_id}` with
//!   an `Idempotency-Key` (`work-<number>-<n>`, a run with no number
//!   `lamp-<task>-<n>`), which is the session's id too;
//!   202 names the run. Hermes makes the session by itself, and its run's
//!   thread deletes it at the run's end ([`sessions`]), and with it the
//!   pictures its tools gave it ([`PICTURES`]): nothing said or seen in one
//!   task is there in the next, and runs go on side by side.
//! - Done: the run's terminal event, or its status after a broken stream.
//!   A session its turn still holds past the settle (`409
//!   session_active_turn`) is asked for again at each later look, its
//!   refusal logged once; when a drop ended its run here, the run is asked
//!   to stop once (`POST /v1/runs/{id}/stop`, the only cancel Hermes' API
//!   has).
//! - A drop (the gateway gone mid-run) ends the run at once with
//!   [`crate::DROPPED`]; the same turn handed over again within [`STRAYS_FOR`]
//!   gets that ended run back, so nothing is ever run twice.
//! - Approvals: answered at once by policy (`once` only for the
//!   skill-start launcher, else `deny`), never `session`/`always`.

mod follow;
mod http;
pub(crate) mod runs;
mod sessions;

/// A scripted Hermes API server for tests, here and (feature `test-fake`)
/// in pai-tasks' tests of its direct path against this adapter.
#[cfg(any(test, feature = "test-fake"))]
#[doc(hidden)]
pub mod fake;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use self::follow::{Ctx, Shared};
use self::http::{HttpError, Req, Resp};
use self::sessions::{Kept, Sessions};
use crate::{AgentSession, Engine, Error, Outcome, Progress, RunId, Turn, TurnKind};

/// The API server's loopback address (`API_SERVER_HOST`/`PORT` defaults).
pub const SERVER_URL: &str = "http://127.0.0.1:8642";
/// Where the product keeps the API server's key (`API_SERVER_KEY`), 0600.
pub const KEY_PATH: &str = "/var/lib/pai-hermes-gateway/api-key";
/// Where pai-tasks keeps the ids of the sessions Hermes holds for it.
pub const STATE_PATH: &str = "/var/lib/pai-tasks/hermes-direct.json";
/// Hermes' own folder (`HERMES_HOME`).
pub const HOME: &str = "/var/lib/pai-hermes/.hermes";
/// Where in [`HOME`] Hermes keeps a file of each picture a tool gave it, the
/// robot's camera's among them, for a day (`cache_image_from_bytes`,
/// v0.22.2): the first when it is there, as its installer makes it, else the
/// second.
pub const PICTURES: [&str; 2] = ["image_cache", "cache/images"];
/// The memory disk shown to the gateway in place of the first of them, where
/// its pictures are while it runs (`pai_update::hermes_gateway::PICTURES_DIR`).
pub const PICTURES_IN_MEMORY: &str = "/run/pai-hermes-pictures";
/// The skill-start fence: the only command an approval may run.
pub const SKILL_START: &str = crate::openclaw::SKILL_START;
/// How long after a drop the same turn handed over again gets its ended
/// run back instead of a new run.
pub const STRAYS_FOR: Duration = Duration::from_secs(15 * 60);
/// The Runs features `GET /v1/capabilities` must say.
pub const NEEDED_FEATURES: [&str; 6] = [
    "run_submission",
    "run_status",
    "run_events_sse",
    "run_stop",
    "run_approval_response",
    "approval_events",
];

/// A numbered task's session is `work-<number>-<n>`: the lamp's plugin in
/// Hermes reads the number there, for the robot's tools.
pub const WORK_SESSION: &str = "work-";

/// Longest reconnect backoff.
const BACKOFF_MAX: Duration = Duration::from_secs(30);

#[derive(Clone, Debug)]
pub struct Config {
    /// `http://host:port` of the API server.
    pub url: String,
    pub key_path: PathBuf,
    /// The sessions' file; `None` keeps them in memory only.
    pub state_path: Option<PathBuf>,
    /// The folders its tools' pictures are in: [`PICTURES_IN_MEMORY`], and
    /// its [`PICTURES`].
    pub pictures: Vec<PathBuf>,
    /// The one command path the default approval policy allows.
    pub fence: PathBuf,
    /// The bound on each call that takes no deadline of its own (`send`,
    /// `abort`, `reset`, a status read, an approval answer).
    pub call_timeout: Duration,
    /// A run's stream with no byte this long is taken as broken (the
    /// server writes a keepalive every 10 s).
    pub stream_idle: Duration,
    /// Status reads left unanswered (not refused) this long end a run as
    /// dropped (V1's 30 s settle).
    pub settle: Duration,
    /// The pause between status reads while settling.
    pub poll: Duration,
    /// A ready session is looked at again (`/health`) after this long.
    pub recheck: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            url: SERVER_URL.to_owned(),
            key_path: PathBuf::from(KEY_PATH),
            state_path: Some(PathBuf::from(STATE_PATH)),
            pictures: std::iter::once(PathBuf::from(PICTURES_IN_MEMORY))
                .chain(PICTURES.map(|folder| PathBuf::from(HOME).join(folder)))
                .collect(),
            fence: PathBuf::from(SKILL_START),
            call_timeout: Duration::from_secs(10),
            stream_idle: Duration::from_secs(30),
            settle: Duration::from_secs(30),
            poll: Duration::from_millis(250),
            recheck: Duration::from_secs(5),
        }
    }
}

/// An `approval.request` of a run, as the policy sees it (the server's
/// `_approval_request_event`: the command already redacted).
#[derive(Clone, Debug)]
pub struct ApprovalRequest {
    pub request_id: String,
    pub command: String,
    pub description: String,
    pub pattern_keys: Vec<String>,
    /// The answers the server takes (`once`, `session`, `always`, `deny`).
    pub choices: Vec<String>,
    /// The whole event.
    pub raw: Value,
}

impl ApprovalRequest {
    pub(crate) fn from_event(evt: &Value) -> ApprovalRequest {
        let s = |k: &str| evt.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let list = |k: &str| {
            evt.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        };
        ApprovalRequest {
            request_id: s("request_id"),
            command: s("command"),
            description: s("description"),
            pattern_keys: list("pattern_keys"),
            choices: list("choices"),
            raw: evt.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Once,
    Deny,
}

impl Decision {
    /// The `choice` of `POST /v1/runs/{id}/approval`.
    pub fn word(self) -> &'static str {
        match self {
            Decision::Once => "once",
            Decision::Deny => "deny",
        }
    }
}

/// Answers an approval prompt at once, on the run's thread.
pub type ApprovalPolicy = Arc<dyn Fn(&ApprovalRequest) -> Decision + Send + Sync>;
/// Where log lines go (never the key).
pub type Logger = Arc<dyn Fn(&str) + Send + Sync>;

/// `once` only for exactly `fence` (by its path or its bare file name) run
/// with one or more plain-word arguments (no shell),
/// when the server offers `once`; `deny` for everything else.
pub fn fence_policy(fence: PathBuf) -> ApprovalPolicy {
    Arc::new(move |ask: &ApprovalRequest| {
        let fence = fence.to_string_lossy();
        let plain = |w: &str| {
            !w.is_empty()
                && w.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        };
        let shell = ask.command.chars().any(|c| {
            matches!(
                c,
                ';' | '|' | '&' | '$' | '`' | '>' | '<' | '\n' | '(' | ')' | '\'' | '"' | '\\'
            )
        });
        // The launcher by its full path, or by its bare name (it is on the
        // gateway's PATH).
        let bare = fence.rsplit('/').next().unwrap_or(&fence).to_owned();
        let mut words = ask.command.split_whitespace();
        let first = words.next();
        let launcher =
            first == Some(fence.as_ref()) || (!bare.is_empty() && first == Some(bare.as_str()));
        let args: Vec<&str> = words.collect();
        let allowed = !shell && launcher && !args.is_empty() && args.iter().all(|w| plain(w));
        let offered = ask.choices.is_empty() || ask.choices.iter().any(|c| c == "once");
        if allowed && offered {
            Decision::Once
        } else {
            Decision::Deny
        }
    })
}

fn house_log() -> Logger {
    Arc::new(|line: &str| eprintln!("pai-tasks: hermes gateway: {line}"))
}

/// Reconnect pacing: 1, 2, 4 ... 30 s after each failure (at most the
/// session's `backoff_most`), none after a success.
#[derive(Debug, Default)]
struct Backoff {
    fails: u32,
    next_at: Option<Instant>,
}

impl Backoff {
    fn fail(&mut self, most: Duration) {
        let delay = Duration::from_secs(1u64 << self.fails.min(5)).min(most);
        self.fails = self.fails.saturating_add(1);
        self.next_at = Some(Instant::now() + delay);
    }

    fn reset(&mut self) {
        *self = Backoff::default();
    }
}

struct Follower {
    run: RunId,
    session: String,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Follower {
    fn halt(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The lamp's turns on Hermes' API server, each in a session of its own.
pub struct Session {
    cfg: Config,
    shared: Arc<Shared>,
    policy: ApprovalPolicy,
    log: Logger,
    backoff: Backoff,
    /// The longest a failed check grows the backoff to: [`BACKOFF_MAX`]
    /// until pai-tasks sets it ([`AgentSession::set_backoff_most`]).
    backoff_most: Duration,
    last_why: String,
    /// The API key, read at each full check.
    key: String,
    /// Checked (health, capabilities) and not seen down
    /// since.
    up: bool,
    /// The last time the server was seen serving.
    checked_at: Option<Instant>,
    sessions: Arc<Sessions>,
    server_version: Option<String>,
    /// The `<n>` of the next `lamp-<task_id>-<n>`: seeded from the clock so
    /// a restarted pai-tasks never repeats an idempotency key.
    next_n: u64,
    /// Hand-overs whose reply never came, by task and words: sent again
    /// with the same key, so the server replays instead of running twice.
    unconfirmed: HashMap<(String, String), String>,
    followers: Vec<Follower>,
}

pub type HermesSession = Session;

impl Session {
    pub fn new(cfg: Config) -> Session {
        let next_n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(1);
        let sessions = Arc::new(Sessions::open(cfg.state_path.clone(), house_log()));
        Session {
            policy: fence_policy(cfg.fence.clone()),
            cfg,
            shared: Arc::new(Shared::default()),
            log: house_log(),
            backoff: Backoff::default(),
            backoff_most: BACKOFF_MAX,
            last_why: "not checked yet".to_owned(),
            key: String::new(),
            up: false,
            checked_at: None,
            sessions,
            server_version: None,
            next_n,
            unconfirmed: HashMap::new(),
            followers: Vec::new(),
        }
    }

    /// Answers approval prompts with `policy` instead of the fence policy.
    pub fn with_policy(mut self, policy: ApprovalPolicy) -> Session {
        self.policy = policy;
        self
    }

    pub fn with_logger(mut self, log: Logger) -> Session {
        self.log = log;
        self
    }

    /// Hermes' own version, from its last `/health`.
    pub fn server_version(&self) -> Option<&str> {
        self.server_version.as_deref()
    }

    fn log(&self, line: &str) {
        (self.log)(line);
    }

    fn call_deadline(&self) -> Instant {
        Instant::now() + self.cfg.call_timeout
    }

    /// One request with the key, its whole reply before `deadline` (at most
    /// the call timeout).
    fn http(&self, req: Req<'_>, deadline: Instant) -> Result<Resp, HttpError> {
        let deadline = deadline.min(self.call_deadline());
        let req = req.header("Authorization", format!("Bearer {}", self.key));
        http::call(&self.cfg.url, &req, deadline)
    }

    fn lost(e: HttpError) -> Error {
        match e {
            HttpError::Connect(why) => Error::NotReady(why),
            HttpError::Io(why) => Error::Lost(why),
        }
    }

    /// Health, and capabilities with the key.
    fn check(&mut self, deadline: Instant) -> Result<(), Error> {
        let key = std::fs::read_to_string(&self.cfg.key_path)
            .map(|t| t.trim().to_owned())
            .unwrap_or_default();
        if key.is_empty() {
            return Err(Error::NotReady(format!(
                "no API key yet in {}",
                self.cfg.key_path.display()
            )));
        }
        self.key = key;
        self.health(deadline)?;
        let caps = self
            .http(Req::new("GET", "/v1/capabilities"), deadline)
            .map_err(Self::lost)?;
        match caps.status {
            200 => {}
            401 | 403 => return Err(Error::Refused(caps.error_words())),
            _ => return Err(Error::NotReady(caps.error_words())),
        }
        let features = caps.json().get("features").cloned().unwrap_or(Value::Null);
        let missing: Vec<&str> = NEEDED_FEATURES
            .iter()
            .copied()
            .filter(|f| features.get(*f).and_then(Value::as_bool) != Some(true))
            .collect();
        if !missing.is_empty() {
            return Err(Error::Refused(format!(
                "the API server lacks {}",
                missing.join(",")
            )));
        }
        Ok(())
    }

    fn health(&mut self, deadline: Instant) -> Result<(), Error> {
        let health = http::call(
            &self.cfg.url,
            &Req::new("GET", "/health"),
            deadline.min(self.call_deadline()),
        )
        .map_err(|e| Error::NotReady(e.to_string()))?;
        let body = health.json();
        if health.status != 200 || body.get("status").and_then(Value::as_str) != Some("ok") {
            return Err(Error::NotReady(format!(
                "/health: {}",
                health.error_words()
            )));
        }
        self.server_version = body
            .get("version")
            .and_then(Value::as_str)
            .map(str::to_owned);
        Ok(())
    }

    fn mark_down(&mut self, why: &str) {
        self.up = false;
        self.checked_at = None;
        self.last_why = why.to_owned();
    }

    /// Serving before `deadline`. With `wait_backoff`, sleeps out a backoff
    /// that ends before the deadline; else answers at once.
    fn ensure(&mut self, deadline: Instant, wait_backoff: bool) -> Result<(), Error> {
        loop {
            let down = self.shared.lock().down.take();
            // A run thread saw the server gone: checked in full now (no
            // backoff yet: it may be back already).
            if let Some(why) = down
                && self.up
            {
                self.mark_down(&why);
            }
            if self.up {
                if self
                    .checked_at
                    .is_some_and(|at| at.elapsed() < self.cfg.recheck)
                {
                    return Ok(());
                }
                match self.health(deadline) {
                    Ok(()) => {
                        self.checked_at = Some(Instant::now());
                        return Ok(());
                    }
                    Err(e) => {
                        self.mark_down(&e.to_string());
                        self.backoff.fail(self.backoff_most);
                    }
                }
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(Error::NotReady(self.last_why.clone()));
            }
            if let Some(at) = self.backoff.next_at
                && at > now
            {
                if !wait_backoff {
                    return Err(Error::NotReady(format!(
                        "{} (next try in {} ms)",
                        self.last_why,
                        (at - now).as_millis()
                    )));
                }
                std::thread::sleep(at.min(deadline) - now);
                continue;
            }
            match self.check(deadline) {
                Ok(()) => {
                    if !self.up {
                        self.log(&format!(
                            "serving: Hermes {}",
                            self.server_version.as_deref().unwrap_or("?")
                        ));
                    }
                    self.up = true;
                    self.checked_at = Some(Instant::now());
                    self.backoff.reset();
                    self.shared.lock().down = None;
                    return Ok(());
                }
                Err(e) => {
                    self.mark_down(&e.to_string());
                    self.backoff.fail(self.backoff_most);
                    match e {
                        Error::Refused(_) => return Err(e),
                        _ if !wait_backoff => return Err(e),
                        _ => {}
                    }
                }
            }
        }
    }

    fn follow(&mut self, run: RunId, session: String, resumed: bool) {
        self.followers
            .retain(|f| f.thread.as_ref().is_some_and(|t| !t.is_finished()));
        let stop = Arc::new(AtomicBool::new(false));
        let ctx = Ctx {
            base: self.cfg.url.clone(),
            key: self.key.clone(),
            shared: self.shared.clone(),
            policy: self.policy.clone(),
            log: self.log.clone(),
            stop: stop.clone(),
            session: session.clone(),
            sessions: self.sessions.clone(),
            pictures: self.cfg.pictures.clone(),
            call_timeout: self.cfg.call_timeout,
            stream_idle: self.cfg.stream_idle,
            settle: self.cfg.settle,
            poll: self.cfg.poll,
            resumed,
        };
        let id = run.clone();
        let thread = std::thread::Builder::new()
            .name("hermes-run".to_owned())
            .spawn(move || follow::follow(ctx, id))
            .expect("spawn a run thread");
        self.followers.push(Follower {
            run,
            session,
            stop,
            thread: Some(thread),
        });
    }

    /// Deletes the sessions left behind: every one the file names that no
    /// run's thread has. One whose hand-over was never confirmed stays in
    /// the file: its run may still make it. One the gateway being gone left,
    /// or a turn still holds, is asked for again at the next look, a turn's
    /// refusal logged once; a run of this start a drop ended is asked to stop,
    /// once ([`follow::stop_dropped`]).
    fn clear_left(&mut self) -> Result<(), Error> {
        for id in self.sessions.held() {
            let followed = |f: &Follower| {
                f.session == id && f.thread.as_ref().is_some_and(|t| !t.is_finished())
            };
            if self.followers.iter().any(followed) {
                continue;
            }
            match sessions::delete(
                &self.cfg.url,
                &self.key,
                &id,
                &self.cfg.pictures,
                self.cfg.call_timeout,
            ) {
                Ok(()) if self.unconfirmed.values().any(|key| *key == id) => {}
                Ok(()) => self.sessions.gone(&id),
                Err(Kept::Busy(why)) => {
                    let first = self.sessions.refused(&id);
                    let stop = self.sessions.run_of(&id).map_or_else(String::new, |run| {
                        follow::stop_dropped(
                            &self.cfg.url,
                            &self.key,
                            &self.shared,
                            &self.sessions,
                            &id,
                            &run,
                            self.cfg.call_timeout,
                        )
                    });
                    if first || !stop.is_empty() {
                        self.log(&format!("session {id} not deleted yet: {why}{stop}"));
                    }
                }
                Err(Kept::Failed(e)) => return Err(Self::lost(e)),
            }
        }
        Ok(())
    }

    /// `POST /v1/runs/{id}/stop`: the server's reply status, or why not.
    fn stop_run(&self, run: &RunId, deadline: Instant) -> Result<Resp, Error> {
        let path = format!("/v1/runs/{}/stop", run.0);
        self.http(Req::new("POST", &path), deadline)
            .map_err(Self::lost)
    }
}

/// `task_id` as a plain word for the idempotency key.
fn plain(task_id: &str) -> String {
    task_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

impl AgentSession for Session {
    fn engine(&self) -> Engine {
        Engine::Hermes
    }

    fn ready(&mut self, within: Duration) -> Result<(), Error> {
        let deadline = Instant::now() + within;
        self.ensure(deadline, true)?;
        if let Err(e) = self.clear_left() {
            self.log(&format!("a session left behind is still there: {e}"));
        }
        Ok(())
    }

    fn reset_backoff(&mut self) {
        self.backoff.reset();
    }

    fn set_backoff_most(&mut self, most: Duration) {
        self.backoff_most = most.min(BACKOFF_MAX);
    }

    fn send(&mut self, turn: &Turn) -> Result<RunId, Error> {
        let pending = (turn.task_id.clone(), turn.message.clone());
        // Ended by a drop a moment ago: that run, never a second one.
        if let Some(run) = self.shared.lock().runs.dropped_turn(&pending, STRAYS_FOR) {
            self.log(&format!(
                "task {} was ended by a drop as {}; not handed over again",
                turn.task_id, run.0
            ));
            return Ok(run);
        }
        let deadline = self.call_deadline();
        self.ensure(deadline, false)?;
        let key = match self.unconfirmed.get(&pending) {
            Some(key) => key.clone(),
            None => {
                let n = self.next_n;
                self.next_n += 1;
                match turn.work {
                    Some(work) => format!("{WORK_SESSION}{work}-{n}"),
                    None => format!("lamp-{}-{n}", plain(&turn.task_id)),
                }
            }
        };
        let body = json!({"input": turn.message, "session_id": key});
        self.sessions.add(&key);
        let reply = self.http(
            Req::new("POST", "/v1/runs")
                .header("Idempotency-Key", key.clone())
                .json(&body),
            deadline,
        );
        let r = match reply {
            Ok(r) => r,
            Err(HttpError::Connect(why)) => {
                // Never sent: nothing to replay, and no session made (one
                // from an earlier send of it stays known).
                if !self.unconfirmed.contains_key(&pending) {
                    self.sessions.gone(&key);
                }
                self.mark_down(&why);
                self.backoff.fail(self.backoff_most);
                self.log(&format!("task {} not handed over: {why}", turn.task_id));
                return Err(Error::NotReady(why));
            }
            Err(HttpError::Io(why)) => {
                // The server may have it: the next send replays its key.
                self.unconfirmed.insert(pending, key.clone());
                self.checked_at = None;
                self.log(&format!(
                    "task {} not confirmed ({why}); the next send reuses {key}",
                    turn.task_id
                ));
                return Err(Error::Lost(why));
            }
        };
        match r.status {
            202 => {}
            401 | 403 => {
                self.mark_down(&r.error_words());
                return Err(Error::Refused(r.error_words()));
            }
            429 => return Err(Error::Full(r.error_words())),
            // Draining: try again.
            503 => return Err(Error::NotReady(r.error_words())),
            _ => {
                self.unconfirmed.remove(&pending);
                self.log(&format!(
                    "task {} not handed over: {}",
                    turn.task_id,
                    r.error_words()
                ));
                return Err(Error::Refused(r.error_words()));
            }
        }
        self.unconfirmed.remove(&pending);
        let Some(run) = r
            .json()
            .get("run_id")
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            return Err(Error::Refused(
                "the run was taken with no run_id".to_owned(),
            ));
        };
        let run = RunId(run);
        let replayed = r.header("Idempotency-Replayed") == Some("true");
        if self.shared.lock().runs.contains(&run) {
            return Ok(run);
        }
        self.shared
            .lock()
            .runs
            .register(run.clone(), &turn.task_id, &turn.message, turn.kind);
        self.sessions.ran(&key, &run, &turn.task_id);
        self.follow(run.clone(), key.clone(), false);
        self.log(&format!(
            "task {} handed over as {} (key {key}{})",
            turn.task_id,
            run.0,
            if replayed { ", replayed" } else { "" }
        ));
        Ok(run)
    }

    fn wait(&mut self, run: &RunId, within: Duration) -> Result<Outcome, Error> {
        let deadline = Instant::now() + within;
        let mut st = self.shared.lock();
        loop {
            if !st.runs.contains(run) {
                return Err(Error::UnknownRun(run.clone()));
            }
            if let Some(outcome) = st.runs.outcome(run) {
                return Ok(outcome);
            }
            let Some(wait) = deadline.checked_duration_since(Instant::now()) else {
                return Err(Error::TimedOut);
            };
            st = self
                .shared
                .cv
                .wait_timeout(st, wait)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    fn progress(&self, run: &RunId) -> Option<Progress> {
        self.shared.lock().runs.progress(run)
    }

    fn running(&self) -> Vec<Progress> {
        self.shared.lock().runs.running()
    }

    fn known(&self, task_id: &str) -> Option<RunId> {
        self.shared.lock().runs.known(task_id)
    }

    /// The run the file keeps for `task_id` ([`sessions::Handed`], written
    /// at its 202), followed again from its first event: its status ends
    /// it as Hermes says; any end that would be a drop (404, refused,
    /// interrupted, no status in the settle) ends it failed with its reason
    /// instead ([`follow`]). Nothing is sent: no run starts twice. `None`
    /// while Hermes is not up yet: the read is `observe_failed` then.
    fn resume(&mut self, task_id: &str) -> Option<RunId> {
        if let Some(run) = self.known(task_id) {
            return Some(run);
        }
        let handed = self.sessions.handed(task_id)?;
        self.ensure(self.call_deadline(), false).ok()?;
        let run = RunId(handed.run);
        {
            let mut st = self.shared.lock();
            st.runs.register(run.clone(), task_id, "", TurnKind::Spoken);
            st.runs.resumed(&run);
        }
        self.follow(run.clone(), handed.session.clone(), true);
        self.log(&format!(
            "task {task_id}: run {} (key {}) handed over before a restart; followed again",
            run.0, handed.session
        ));
        Some(run)
    }

    /// `POST /v1/runs/{id}/stop`, then a settle: the run's own end
    /// (`run.cancelled`) or its status read every [`Config::poll`], within
    /// [`Config::settle`]; ended here as aborted when the server has no
    /// such run any more (confirmed). No end within the settle (the server
    /// still says `stopping`): the run is left open and followed, so its
    /// later end, cancelled or not, is still read, and a later abort asks
    /// the server again (the Reviewer's P2 3 on #8996); never ended here
    /// with no word from the server.
    fn abort(&mut self, run: &RunId) -> Result<(), Error> {
        {
            let st = self.shared.lock();
            if !st.runs.contains(run) {
                return Err(Error::UnknownRun(run.clone()));
            }
            if !st.runs.is_open(run) {
                return Ok(());
            }
        }
        let deadline = self.call_deadline();
        self.ensure(deadline, false)?;
        let r = self.stop_run(run, deadline)?;
        match r.status {
            200 => {
                let body = r.json();
                let status = body.get("status").and_then(Value::as_str).unwrap_or("");
                if runs::TERMINAL.contains(&status) {
                    self.shared.lock().runs.on_status(run, &body);
                }
            }
            404 | 409 => {}
            401 | 403 => return Err(Error::Refused(r.error_words())),
            _ => return Err(Error::Lost(r.error_words())),
        }
        // The settle: the run's own end (its stream), or its status read
        // every `poll`, within `settle` (a stuck run's stream may be hung).
        let settle_by = Instant::now() + self.cfg.settle;
        let mut settled = false;
        loop {
            {
                let st = self.shared.lock();
                if !st.runs.is_open(run) {
                    settled = true;
                    break;
                }
                let Some(wait) = settle_by.checked_duration_since(Instant::now()) else {
                    break;
                };
                let _ = self
                    .shared
                    .cv
                    .wait_timeout(st, wait.min(self.cfg.poll))
                    .unwrap_or_else(|e| e.into_inner());
            }
            let path = format!("/v1/runs/{}", run.0);
            match self.http(Req::new("GET", &path), self.call_deadline()) {
                Ok(r) if r.status == 200 => {
                    self.shared.lock().runs.on_status(run, &r.json());
                }
                // Gone from the server: nothing runs it any more.
                Ok(r) if r.status == 404 => {
                    settled = true;
                    break;
                }
                _ => {}
            }
        }
        // Settled: closed by its end already, or gone (confirmed). Else
        // left open, still followed: no end yet, and none made up here.
        if settled {
            self.shared.lock().runs.abort(run);
            self.shared.cv.notify_all();
        }
        self.log(&format!(
            "abort {}: {}",
            run.0,
            if settled {
                "stopped"
            } else {
                "no end from the server yet; still followed"
            }
        ));
        Ok(())
    }

    /// Every turn has a session of its own, so there is none to begin again:
    /// the ones left behind are deleted, and a run under way goes on.
    fn reset(&mut self) -> Result<(), Error> {
        let deadline = self.call_deadline();
        self.ensure(deadline, false)?;
        self.clear_left()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        for f in &mut self.followers {
            f.halt();
        }
    }
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("url", &self.cfg.url)
            .field("up", &self.up)
            .field(
                "following",
                &self.followers.iter().map(|f| &f.run.0).collect::<Vec<_>>(),
            )
            .finish()
    }
}
