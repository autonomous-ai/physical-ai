//! The services a client may call: each the lamp's own socket, asked as its
//! own program asks it. Every path is the one the lamp's units name, under
//! a runtime folder (`/run` on a lamp). What the program answers is the
//! response, an `error` of its own included. When the bridge itself cannot
//! get an answer (a socket that is not there, `no such socket`; no reply in
//! time; a request it cannot send) the call fails: the client is told a
//! `serviceCallFailure` with why, so every client raises it plainly.
//!
//! `think/fast` is a thin call too: one JSON line, `{"prompt", "system"?, "persona"?}`,
//! to pai-tasks' think socket (`/run/pai-tasks/think.sock` unless the
//! bridge is told another), answered `{"text"}` or `{"error"}` as it comes.
//! The bridge never looks for a key, token or relay itself: the lamp side
//! adds the lamp's own credential. `think/slow` is [`crate::slow`]'s.
//!
//! `skills/check`, `skills/push`, `skills/list` and `skills/remove` put a
//! skill folder on the lamp through the skills' manage helper, in developer
//! mode: [`crate::skills`]'s.
use pai_ipc::act_ask::{self, NotDone};
use serde_json::{Map, Value, json};
use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{UnixDatagram, UnixStream},
    time::Instant,
};

/// What a socket that is not there answers.
pub const NO_SUCH_SOCKET: &str = "no such socket";
/// Why `memory/call` fails, for now.
pub const MEMORY_CLOSED: &str = "memory isn't open to the kit yet";

/// The skill name a say goes under unless the caller gives another.
const SAY_SKILL: &str = "bridge";
/// How long a say may wait to be begun unless the caller says: the voice
/// refuses a say without it, and 30 s is pai-control's (`SAY_EXPIRES_MS`).
const SAY_EXPIRES_MS: u64 = 30_000;
/// The voice's own longest (`say::LONGEST_EXPIRY_MS`).
const SAY_LONGEST_EXPIRY_MS: u64 = 3_600_000;
/// The fields with which the voice refuses `exact` (`say::parse_from`):
/// with any of them, or with no `text`, a say gets no `exact` it was not
/// given.
const NOT_WITH_EXACT: [&str; 7] = [
    "exact", "cache", "made", "turn", "listen", "stream", "task_yes",
];
/// What a say could be in place of words, as the old voice took it.
const NOT_WORDS: [&str; 7] = [
    "note",
    "from",
    "sound",
    "clip",
    "recording",
    "turn",
    "listen",
];
/// The most bytes of a program's own name, with `program:` before it a claim's source.
const SAY_NAME_MOST: usize = 48;
/// How long past its expiry a say may take to be played out.
const SAY_PLAYS_WITHIN: Duration = Duration::from_secs(300);
/// How long a socket may take to accept a connection.
const CONNECT_WITHIN: Duration = Duration::from_secs(2);
/// How long a datagram may wait for room in the body's queue: a body that
/// stopped reading fails the call, never holds it.
const DATAGRAM_WITHIN: Duration = Duration::from_secs(1);
/// How long a one-line call may take to answer: an eyes' remember takes up
/// to about 6 s, a tool's call about 1.5 s.
pub(crate) const LINE_WITHIN: Duration = Duration::from_secs(30);
/// How long `think/fast` may take: the model answers in about a second.
const THINK_FAST_WITHIN: Duration = Duration::from_secs(30);
/// `robot/socket`'s wait for reply lines unless the caller says, and its most.
const SOCKET_WITHIN_MS: u64 = 5_000;
const SOCKET_LONGEST_MS: u64 = 600_000;
/// The most reply lines `robot/socket` returns, and bytes any reply may be.
const MOST_LINES: u64 = 1_000;
const MOST_REPLY_BYTES: u64 = 1024 * 1024;
/// The largest `tools.json` read (the voice takes 64 KiB).
const MOST_TOOLS_BYTES: u64 = 1024 * 1024;
/// Where the lamp's sockets are.
#[derive(Clone, Debug)]
pub struct Sockets {
    /// The voice's say socket.
    pub say: PathBuf,
    /// The body's datagram sockets.
    pub mood: PathBuf,
    pub gaze: PathBuf,
    /// The executive's folder and the skills' folder: each `call.sock` and
    /// `tools.json`.
    pub actions: PathBuf,
    pub skills: PathBuf,
    pub schedule: PathBuf,
    /// pai-memory's socket: not asked yet ([`MEMORY_CLOSED`]).
    pub memory: PathBuf,
    /// The tasks part's folder: `request.sock`.
    pub tasks: PathBuf,
    /// pai-tasks' think socket, `think/fast`'s.
    pub think_fast: PathBuf,
    /// The eyes' folder for `camera/image`'s file, `camera.jpg`: the frame
    /// `camera/jpeg` sends (`crate::camera_topic`).
    pub camera_image: PathBuf,
    /// Root's skills manage helper (`pai-skills-manage.socket`): the kit's
    /// skills ([`crate::skills`]).
    pub skills_manage: PathBuf,
}

impl Sockets {
    /// Each where the product's units put it, under `run` (`/run` on a lamp).
    pub fn under(run: &Path) -> Self {
        Self {
            say: run.join("pai-say/say.sock"),
            mood: run.join("pai-body/mood.sock"),
            gaze: run.join("pai-body/gaze.sock"),
            actions: run.join("pai-actions"),
            skills: run.join("pai-skills"),
            schedule: run.join("pai-schedule/call.sock"),
            memory: run.join("pai-memory/memory.sock"),
            tasks: run.join("pai-tasks"),
            think_fast: run.join("pai-tasks/think.sock"),
            camera_image: run.join(crate::camera_topic::FOLDER),
            skills_manage: run.join("pai-skills-manage/manage.sock"),
        }
    }

    /// The stream sockets `robot/socket` may reach: those the kit's own
    /// services call (voice/say, actions/call, skills/call, schedule/call,
    /// tasks/call, think/fast; eyes/who is a call on the bus, #10152), each
    /// as its line protocol is. No
    /// other socket: the helpers that restart the lamp or change its Wi-Fi,
    /// keys, settings, apps or skills are root's, never the kit's.
    pub fn streams(&self) -> [PathBuf; 6] {
        [
            self.say.clone(),
            self.actions.join("call.sock"),
            self.skills.join("call.sock"),
            self.schedule.clone(),
            self.tasks.join("request.sock"),
            self.think_fast.clone(),
        ]
    }
}

impl Default for Sockets {
    fn default() -> Self {
        Self::under(Path::new("/run"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    VoiceSay,
    BodyMood,
    BodyGaze,
    ActionsCall,
    ActionsTools,
    SkillsCall,
    SkillsTools,
    ScheduleCall,
    MemoryCall,
    EyesWho,
    TasksCall,
    ThinkFast,
    ThinkSlow,
    LampSocket,
    AppsDeploy,
    AppsStart,
    AppsStop,
    AppsRemove,
    AppsList,
    AppsLogs,
    SkillsCheck,
    SkillsPush,
    SkillsList,
    SkillsRemove,
}

impl Service {
    /// Every service, in the order of their ids from 1.
    pub const ALL: [Self; 24] = [
        Self::VoiceSay,
        Self::BodyMood,
        Self::BodyGaze,
        Self::ActionsCall,
        Self::ActionsTools,
        Self::SkillsCall,
        Self::SkillsTools,
        Self::ScheduleCall,
        Self::MemoryCall,
        Self::EyesWho,
        Self::TasksCall,
        Self::ThinkFast,
        Self::ThinkSlow,
        Self::LampSocket,
        Self::AppsDeploy,
        Self::AppsStart,
        Self::AppsStop,
        Self::AppsRemove,
        Self::AppsList,
        Self::AppsLogs,
        Self::SkillsCheck,
        Self::SkillsPush,
        Self::SkillsList,
        Self::SkillsRemove,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::VoiceSay => "voice/say",
            Self::BodyMood => "body/mood",
            Self::BodyGaze => "body/gaze",
            Self::ActionsCall => "actions/call",
            Self::ActionsTools => "actions/tools",
            Self::SkillsCall => "skills/call",
            Self::SkillsTools => "skills/tools",
            Self::ScheduleCall => "schedule/call",
            Self::MemoryCall => "memory/call",
            Self::EyesWho => "eyes/who",
            Self::TasksCall => "tasks/call",
            Self::ThinkFast => "think/fast",
            Self::ThinkSlow => "think/slow",
            Self::LampSocket => "robot/socket",
            Self::AppsDeploy => "apps/deploy",
            Self::AppsStart => "apps/start",
            Self::AppsStop => "apps/stop",
            Self::AppsRemove => "apps/remove",
            Self::AppsList => "apps/list",
            Self::AppsLogs => "apps/logs",
            Self::SkillsCheck => "skills/check",
            Self::SkillsPush => "skills/push",
            Self::SkillsList => "skills/list",
            Self::SkillsRemove => "skills/remove",
        }
    }

    /// A deployed app's service, which `crate::apps` answers.
    pub fn is_app(self) -> bool {
        matches!(
            self,
            Self::AppsDeploy
                | Self::AppsStart
                | Self::AppsStop
                | Self::AppsRemove
                | Self::AppsList
                | Self::AppsLogs
        )
    }

    pub fn id(self) -> u32 {
        Self::ALL
            .iter()
            .position(|service| *service == self)
            .map_or(0, |index| index as u32 + 1)
    }

    pub fn of_id(id: u32) -> Option<Self> {
        let index = usize::try_from(id).ok()?.checked_sub(1)?;
        Self::ALL.get(index).copied()
    }
}

/// Call `service` with `request`, a JSON object. `Ok` is the program's own
/// reply, a response even when it carries an `error` of its own (a say the
/// voice refused, a tool that could not run). `Err` is the bridge failing
/// the call (no socket, no reply in time, a request it cannot send), which
/// the client is told as a `serviceCallFailure`.
pub(crate) async fn call(
    service: Service,
    shared: &std::sync::Arc<crate::Shared>,
    request: Map<String, Value>,
) -> Result<Value, String> {
    let sockets = &shared.config.sockets;
    let skills = &shared.config.skills;
    if crate::light::called(&request) {
        shared.lasting.asked().await;
    }
    match service {
        Service::VoiceSay => say(shared.config.bus.root(), &sockets.say, request).await,
        // A gesture or an own move is `pai-act`'s to ask of the body; a mood is the body's.
        Service::BodyMood => match crate::gestures::call(shared, &request).await? {
            Some(reply) => Ok(reply),
            None => datagram(&sockets.mood, &Value::Object(request)).await,
        },
        Service::BodyGaze => datagram(&sockets.gaze, &Value::Object(request)).await,
        Service::ActionsCall => actions_call(shared.config.bus.root(), sockets, request).await,
        Service::ActionsTools => actions_tools(shared.config.bus.root(), sockets).await,
        // `dance` is the lamp's own only where no skill of that name is listed.
        Service::SkillsCall
            if request.get("name").and_then(Value::as_str) == Some(crate::dance::NAME)
                && crate::dance::is_the_lamps(&tools(&sockets.skills).await) =>
        {
            crate::dance::call(shared, &request).await
        }
        Service::SkillsCall => tool_call(&sockets.skills, request).await,
        Service::SkillsTools => tools(&sockets.skills).await.map(crate::dance::listed),
        Service::ScheduleCall => schedule_call(shared.config.bus.root(), sockets, request).await,
        // Not for this cut: pai-memory's socket is its own user's alone
        // (0600), and a developer-mode way in comes later.
        Service::MemoryCall => Err(MEMORY_CLOSED.to_owned()),
        Service::EyesWho => eyes_who(shared.config.bus.root(), request, LINE_WITHIN).await,
        Service::TasksCall => {
            one_line(
                &sockets.tasks.join("request.sock"),
                &Value::Object(request),
                LINE_WITHIN,
            )
            .await
        }
        // `{"prompt", "system"?, "persona"?}` -> `{"text"}`, or `{"error"}`.
        Service::ThinkFast => {
            one_line(
                &sockets.think_fast,
                &Value::Object(request),
                THINK_FAST_WITHIN,
            )
            .await
        }
        // Admission returns task_id and store; progress and final words are
        // correlated on the separate think/slow/events channel.
        Service::ThinkSlow => crate::slow::service(shared, Value::Object(request)).await,
        Service::LampSocket => any_socket(shared.config.bus.root(), sockets, &request).await,
        // A skill folder put on the lamp, while the kit is on.
        Service::SkillsCheck => crate::skills::check(skills, &request).await,
        Service::SkillsPush => crate::skills::push(skills, &sockets.skills_manage, &request).await,
        Service::SkillsList => crate::skills::list(&sockets.skills_manage).await,
        Service::SkillsRemove => crate::skills::remove(&sockets.skills_manage, &request).await,
        // Answered by `crate::apps`, which holds the apps.
        Service::AppsDeploy
        | Service::AppsStart
        | Service::AppsStop
        | Service::AppsRemove
        | Service::AppsList
        | Service::AppsLogs => Err("an apps service is the bridge's own".into()),
    }
}

/// Why a socket could not be reached.
fn unreached(path: &Path, fault: &io::Error) -> String {
    match fault.kind() {
        io::ErrorKind::NotFound => NO_SUCH_SOCKET.to_owned(),
        io::ErrorKind::PermissionDenied => format!("permission denied: {}", path.display()),
        io::ErrorKind::ConnectionRefused => format!("nobody answers on {}", path.display()),
        _ => format!("{}: {fault}", path.display()),
    }
}

/// A reply that is not JSON, as the failure says it: its start only.
fn not_json(reply: &str) -> String {
    let start: String = reply.chars().take(200).collect();
    format!("the reply is not JSON: {start}")
}

type Reader = BufReader<tokio::io::Take<UnixStream>>;

/// A new connection to `path` with `line` sent on it, a line end added if
/// it has none, read from then on.
async fn send_line(path: &Path, line: &[u8]) -> Result<Reader, String> {
    let mut stream = match tokio::time::timeout(CONNECT_WITHIN, UnixStream::connect(path)).await {
        Ok(Ok(stream)) => stream,
        Ok(Err(fault)) => return Err(unreached(path, &fault)),
        Err(_) => {
            return Err(format!(
                "{} took no connection within {} s",
                path.display(),
                CONNECT_WITHIN.as_secs()
            ));
        }
    };
    let mut sent = line.to_vec();
    if !sent.ends_with(b"\n") {
        sent.push(b'\n');
    }
    stream
        .write_all(&sent)
        .await
        .map_err(|fault| format!("writing to {}: {fault}", path.display()))?;
    // One byte past the most, so a reply over it is told from one that ends
    // at it.
    Ok(BufReader::new(stream.take(MOST_REPLY_BYTES + 1)))
}

/// The next reply line without its line end, or `None` once the other side
/// has closed. A reply over [`MOST_REPLY_BYTES`] in all is an error, never
/// a line cut short taken for a whole one.
async fn next_line(reader: &mut Reader) -> io::Result<Option<String>> {
    let mut line = Vec::new();
    let read = reader.read_until(b'\n', &mut line).await?;
    if reader.get_ref().limit() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("the reply is over {MOST_REPLY_BYTES} bytes"),
        ));
    }
    if read == 0 {
        return Ok(None);
    }
    while line
        .last()
        .is_some_and(|byte| matches!(byte, b'\n' | b'\r'))
    {
        line.pop();
    }
    Ok(Some(String::from_utf8_lossy(&line).into_owned()))
}

/// One JSON line to `path`, and its one reply line, as JSON.
pub(crate) async fn one_line(
    path: &Path,
    request: &Value,
    within: Duration,
) -> Result<Value, String> {
    let line = request.to_string().into_bytes();
    let asked = async {
        let mut reader = send_line(path, &line).await?;
        match next_line(&mut reader).await {
            Ok(Some(reply)) => serde_json::from_str(&reply).map_err(|_| not_json(&reply)),
            Ok(None) => Err("the socket closed with no reply".to_owned()),
            Err(fault) => Err(format!("reading the reply: {fault}")),
        }
    };
    tokio::time::timeout(within, asked)
        .await
        .unwrap_or_else(|_| Err(format!("no reply within {} ms", within.as_millis())))
}

/// `eyes/who`: `request` asked of the eyes on the bus at `root`, as
/// `pai-bridge.service` (the bus's private `eyes/who`, which takes the kit
/// while Connect SDK is on; #10152, no longer their who socket), and their
/// answer, within `within`. On a blocking thread: a call waits on its own
/// reply socket.
async fn eyes_who(
    root: &Path,
    request: Map<String, Value>,
    within: Duration,
) -> Result<Value, String> {
    let root = root.to_path_buf();
    let asked = tokio::task::spawn_blocking(move || {
        pai_ipc::eyes_who::ask(&root, EYES_WHO_SOURCE, &Value::Object(request), within)
    })
    .await
    .map_err(|_| "the ask of the eyes was lost".to_owned())?;
    asked.map_err(|error| match error.kind() {
        io::ErrorKind::TimedOut => format!("no reply within {} ms", within.as_millis()),
        io::ErrorKind::NotConnected
        | io::ErrorKind::NotFound
        | io::ErrorKind::ConnectionRefused => "the eyes are not on the bus".to_owned(),
        _ => format!("asking the eyes on the bus: {error}"),
    })
}

/// The bridge's name as it asks the eyes on the bus.
const EYES_WHO_SOURCE: &str = "bridge";

/// `voice/say`: the caller's fields over `{"skill":"bridge"}`, with the
/// voice's required `expires_in_ms` when none is given, and `text` said
/// exactly as written (`"exact": true`, pai-control's default for a
/// computer) unless the caller says `exact` itself: an exact line is
/// rendered straight to speech, no model, and waits only while the lamp
/// speaks, someone talks with it, an answer or a reminder is owed. The
/// voice's `begun` line is passed over and its outcome line returned, a
/// refusal included.
///
/// On a lamp without the old voice, no socket: its words are asked of `pai-act` ([`say_by_act`]).
async fn say(root: &Path, path: &Path, request: Map<String, Value>) -> Result<Value, String> {
    if matches!(path.try_exists(), Ok(false)) {
        return say_by_act(root, request).await;
    }
    let mut line = Map::new();
    line.insert("skill".into(), json!(SAY_SKILL));
    line.extend(request);
    line.entry("expires_in_ms")
        .or_insert_with(|| json!(SAY_EXPIRES_MS));
    if line.contains_key("text") && !NOT_WITH_EXACT.iter().any(|field| line.contains_key(*field)) {
        line.insert("exact".into(), json!(true));
    }
    let expires = line
        .get("expires_in_ms")
        .and_then(Value::as_u64)
        .unwrap_or(SAY_EXPIRES_MS)
        .min(SAY_LONGEST_EXPIRY_MS);
    let within = Duration::from_millis(expires) + SAY_PLAYS_WITHIN;
    let line = Value::Object(line).to_string().into_bytes();
    let asked = async {
        let mut reader = send_line(path, &line).await?;
        loop {
            match next_line(&mut reader).await {
                Ok(Some(text)) => {
                    let answer: Value = serde_json::from_str(&text).map_err(|_| not_json(&text))?;
                    if answer.get("outcome").is_some() {
                        return Ok(answer);
                    }
                }
                Ok(None) => return Err("the voice closed the connection with no outcome".into()),
                Err(fault) => return Err(format!("reading the voice's answer: {fault}")),
            }
        }
    };
    tokio::time::timeout(within, asked)
        .await
        .unwrap_or_else(|_| Err(format!("no outcome within {} s", within.as_secs())))
}

/// Set once whoever waits for a line is gone.
struct Left(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Drop for Left {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Release);
    }
}

/// Why a program's line isn't said while the lamp holds what nobody asked for, as while it sleeps: in
/// words which say nothing of what holds it.
const SAY_HELD: &str = "held: the lamp is not taking lines nobody asked for just now";

/// `voice/say` through `pai-act`, the one door to the lamp's voice: the words as they are written, whatever `exact`
/// says, and by when they begin. When it is the line's turn is the lamp's to say, so `priority` and `quiet` change
/// nothing. What isn't words is refused, with why. A program that leaves has its line taken back.
async fn say_by_act(root: &Path, request: Map<String, Value>) -> Result<Value, String> {
    use pai_ipc::speak::{Ended, ProgramsLine, ask_for_a_program};
    let refused = |why: &str| Ok(json!({"outcome": "refused", "why": why}));
    if request.contains_key("cue") {
        return refused("this lamp has no hum");
    }
    if NOT_WORDS.iter().any(|field| request.contains_key(*field)) {
        return refused("this lamp says a program's text, and nothing else of it");
    }
    let words = request.get("text").and_then(Value::as_str).unwrap_or("");
    let most = pai_msgs::TalkPiece::MOST_BYTES;
    if words.trim().is_empty() || words.len() > most || words.chars().any(char::is_control) {
        return refused("text is 1 to 900 bytes, with no control characters");
    }
    let waits = match request.get("expires_in_ms") {
        None => SAY_EXPIRES_MS,
        Some(asked) => match asked.as_u64() {
            Some(ms @ 1..=SAY_LONGEST_EXPIRY_MS) => ms,
            _ => return refused("expires_in_ms is 1 to 3600000"),
        },
    };
    let named = |name: &&str| {
        (1..=SAY_NAME_MOST).contains(&name.len())
            && !name.contains(|c: char| c == ':' || c.is_control())
    };
    let program = (request.get("skill").and_then(Value::as_str)).filter(named);
    let (program, words) = (program.unwrap_or(SAY_SKILL).to_owned(), words.to_owned());
    let left = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (gone, root) = (std::sync::Arc::clone(&left), root.to_owned());
    let _left = Left(left);
    let waits = Duration::from_millis(waits);
    let within = waits + SAY_PLAYS_WITHIN;
    let ended = tokio::task::spawn_blocking(move || {
        let line = ProgramsLine {
            program: &program,
            words: &words,
            waits,
        };
        let until = std::time::Instant::now() + within;
        let gone = || gone.load(std::sync::atomic::Ordering::Acquire);
        ask_for_a_program(&pai_bus::Bus::new(root)?, "bridge", &line, until, &gone)
    })
    .await
    .map_err(|_| "the ask of the voice was lost".to_owned())?
    .map_err(|fault| match fault.kind() {
        io::ErrorKind::NotConnected
        | io::ErrorKind::NotFound
        | io::ErrorKind::ConnectionRefused => "the voice is not on the bus".to_owned(),
        _ => format!("asking for the voice on the bus: {fault}"),
    })?;
    // Another of the voices (`voice`) is the old voice's to take: here the line is said in the usual one.
    let other = request.get("voice").filter(|voice| {
        !voice.is_null() && voice.as_str().is_none_or(|name| !name.trim().is_empty())
    });
    let why = ended.why.as_deref();
    let mut said = match ended.outcome {
        Ended::SPOKEN => json!({"outcome": "spoken"}),
        "expired" => json!({"outcome": "expired"}),
        Ended::NOT_YET => return Err(format!("no outcome within {} s", within.as_secs())),
        _ if why == Some("shut") => json!({"outcome": "refused", "why": "the lamp is muted"}),
        _ if !ended.begun && matches!(why, Some("held" | "world_holds")) => {
            json!({"outcome": "refused", "why": SAY_HELD})
        }
        // The speech wasn't made: `pai.say` tries again on these words.
        _ if !ended.begun && why == Some("unavailable") => {
            json!({"outcome": "refused", "why": "not rendered: unavailable"})
        }
        "refused" => json!({"outcome": "refused", "why": why}),
        _ if ended.begun => json!({"outcome": "dropped", "why": why}),
        _ => json!({"outcome": "unsaid", "why": why}),
    };
    // Said, whole or in part, and not in the voice asked for: the answer says so.
    if let Some(asked) = other
        && matches!(said["outcome"].as_str(), Some("spoken" | "dropped"))
    {
        said["voice"] = json!("usual");
        said["asked"] = asked.clone();
    }
    Ok(said)
}

/// `body/mood`, `body/gaze`: the request as one datagram.
async fn datagram(path: &Path, request: &Value) -> Result<Value, String> {
    let bytes = request.to_string().into_bytes();
    let socket = UnixDatagram::unbound().map_err(|fault| format!("a datagram socket: {fault}"))?;
    match tokio::time::timeout(DATAGRAM_WITHIN, socket.send_to(&bytes, path)).await {
        Ok(Ok(_)) => Ok(json!({"sent": true})),
        Ok(Err(fault)) => Err(unreached(path, &fault)),
        Err(_) => Err(format!(
            "{} took no datagram within {} ms: its queue is full",
            path.display(),
            DATAGRAM_WITHIN.as_millis()
        )),
    }
}

/// `actions/call`, `skills/call`: `{"op":"call","name":…,"args":…}`, the
/// caller's fields as given, `op` and `args` filled in when left out.
async fn tool_call(folder: &Path, request: Map<String, Value>) -> Result<Value, String> {
    let mut line = Map::new();
    line.insert("op".into(), json!("call"));
    line.extend(request);
    line.entry("args").or_insert_with(|| json!({}));
    one_line(&folder.join("call.sock"), &Value::Object(line), LINE_WITHIN).await
}

/// The bridge's name as it asks on the bus for the speaker's volume.
const VOLUME_SOURCE: &str = "bridge";

/// `actions/call`: the speaker's volume is the voice's where the lamp has it so ([`volume`]),
/// timers and reminders the schedule's ([`timers`]), the light's seven the light's one tool
/// ([`crate::light`]); any other, and every one on an older lamp, is `pai-actions`'.
async fn actions_call(
    root: &Path,
    sockets: &Sockets,
    request: Map<String, Value>,
) -> Result<Value, String> {
    if let Some(name) = request.get("name").and_then(Value::as_str) {
        let args = request.get("args").cloned().unwrap_or_else(|| json!({}));
        if let Some(reply) = moved(root, sockets, name, args).await? {
            return Ok(reply);
        }
    }
    tool_call(&sockets.actions, request).await
}

/// The answer to a function `pai-actions` no longer does, from whoever does it now, and on a
/// lamp without it the refusal of any other; `None` for one it still does.
async fn moved(
    root: &Path,
    sockets: &Sockets,
    name: &str,
    args: Value,
) -> Result<Option<Value>, String> {
    if let Some(reply) = volume(root, name, args.clone()).await? {
        return Ok(Some(reply));
    }
    if let Some(reply) = crate::light::call(root, sockets, name, &args).await? {
        return Ok(Some(reply));
    }
    if let Some(reply) = timers(root, sockets, name, args).await? {
        return Ok(Some(reply));
    }
    // Where `pai-actions` is gone, what nobody else does is answered as it answered it.
    let gone = matches!(sockets.actions.join("call.sock").try_exists(), Ok(false));
    Ok(gone.then(|| json!({"ok": false, "error": "I can't do that."})))
}

/// What a line of the schedule's can ask without changing anything.
const SCHEDULE_READS: [&str; 5] = ["status", "list", "list_set", "get", "unscheduled_skills"];

/// The one name under which a program's own line of a change is asked of `act/ask`.
#[cfg(test)]
const SCHEDULE_CHANGE: &str = pai_msgs::Actor::SCHEDULE_CHANGE;

/// `schedule/call`: a line that only reads goes to the schedule's socket, and so does every line
/// on an older lamp. Any other is a change, asked of `act/ask` whole, so that the schedule checks
/// its guard and answers it as it would on its socket.
async fn schedule_call(
    root: &Path,
    sockets: &Sockets,
    line: Map<String, Value>,
) -> Result<Value, String> {
    use pai_schedule::tools as schedule;
    let op = line.get("op").and_then(Value::as_str).unwrap_or_default();
    let reads = SCHEDULE_READS.contains(&op)
        || (op == "call" && line.get("name").and_then(Value::as_str) == Some(schedule::LIST));
    if reads || actions_has(&sockets.actions, "set_timer").await {
        return one_line(&sockets.schedule, &Value::Object(line), LINE_WITHIN).await;
    }
    let root = root.to_path_buf();
    tokio::task::spawn_blocking(move || change_of_the_schedule(&root, Value::Object(line)))
        .await
        .map_err(|_| "the ask for the schedule was lost".to_owned())?
}

/// `line` asked of `act/ask` as a person's own app asks: the schedule's own reply, whole, or the
/// action layer's refusal with its code.
fn change_of_the_schedule(root: &Path, line: Value) -> Result<Value, String> {
    let why = match act_ask::schedule_change(root, VOLUME_SOURCE, &line, pai_schedule::door::WITHIN)
    {
        Ok(said) => return Ok(said),
        Err(NotDone::NotAsked(why)) => why,
        Err(_) => return Err("no answer came: the change may have been made".to_owned()),
    };
    let error = if why == "bad_request" {
        "that line is too long for the lamp to take"
    } else {
        "the lamp didn't change its timers"
    };
    Ok(json!({"ok": false, "code": why, "error": error}))
}

/// Whether `pai-actions` lists `name` among its functions: on a lamp from before the timers and
/// reminders became `pai-schedule`'s own (contract 0.173) it does.
pub(crate) async fn actions_has(folder: &Path, name: &str) -> bool {
    tools(folder).await.is_ok_and(|listed| {
        listed["tools"]
            .as_array()
            .is_some_and(|list| list.iter().any(|tool| tool["name"] == name))
    })
}

/// A timer's or reminder's function where `pai-schedule` does them; `None` for any other name,
/// and on an older lamp, where `pai-actions` still does. The list is read from the schedule's
/// socket; a change is asked of `act/ask` as a person's own app asks, for nobody by name, so what
/// is set is the room's, as it was.
async fn timers(
    root: &Path,
    sockets: &Sockets,
    name: &str,
    args: Value,
) -> Result<Option<Value>, String> {
    use pai_schedule::{door, tools as schedule};
    if !schedule::is_tool(name) || actions_has(&sockets.actions, name).await {
        return Ok(None);
    }
    if !schedule::changes(name) {
        let line = json!({"op": "call", "name": name, "args": args});
        return one_line(&sockets.schedule, &line, LINE_WITHIN)
            .await
            .map(Some);
    }
    let (root, name) = (root.to_path_buf(), name.to_owned());
    tokio::task::spawn_blocking(move || {
        let door = door::Door::new(root, VOLUME_SOURCE, pai_msgs::ActFrom::App);
        door.call(&name, &args, door::For::default(), door::WITHIN)
            .unwrap_or_else(|lost| lost.told())
    })
    .await
    .map(Some)
    .map_err(|_| "the ask for the timer was lost".to_owned())
}

/// `actions/tools`: `pai-actions`' functions, the volume's where the voice has it, and the
/// light's where there is one, so a program that looks for `volume_up` still finds it.
async fn actions_tools(root: &Path, sockets: &Sockets) -> Result<Value, String> {
    // A lamp without `pai-actions` has no list of its own: what the bridge serves is still told.
    let without = matches!(sockets.actions.join("tools.json").try_exists(), Ok(false));
    let mut listed = if without {
        json!({"tools": []})
    } else {
        tools(&sockets.actions).await?
    };
    let level = volume(root, pai_ipc::volume_call::LEVEL, json!({})).await;
    let none = || json!({"type": "object", "properties": {}});
    let listing = |name: &str, description: &str, parameters: Option<Value>| {
        let parameters = parameters.unwrap_or_else(none);
        json!({"name": name, "description": description, "parameters": parameters})
    };
    let mut moved = Vec::new();
    if level.is_ok_and(|level| level.is_some_and(|level| level["ok"] == true)) {
        let volume = pai_volume::catalog().into_iter();
        moved.extend(volume.map(|f| listing(f.name, f.description, f.parameters)));
    }
    if sockets.schedule.exists() {
        let schedule = pai_schedule::tools::catalog().into_iter();
        moved.extend(schedule.map(|f| listing(f.name, f.description, f.parameters)));
    }
    moved.extend(crate::light::listed(root));
    if let Some(list) = listed["tools"].as_array_mut() {
        for function in moved {
            if list.iter().all(|tool| tool["name"] != function["name"]) {
                list.push(function);
            }
        }
    }
    Ok(listed)
}

/// One of the speaker's volume functions, on a lamp whose voice has the volume (contract 0.174);
/// `None` for any other name, and on a lamp where nobody serves `volume/call`, which is how an
/// older one is told: there `pai-actions` still does them. The level is read from the voice; a
/// change is asked of `act/ask` as a person's own app asks, and the answer keeps the shape
/// `pai-actions` gave it.
async fn volume(root: &Path, name: &str, args: Value) -> Result<Option<Value>, String> {
    use pai_ipc::volume_call::{LEVEL, SERVER, TYPE, VOLUME_CALL};
    if name != LEVEL && !pai_msgs::Actor::VOLUME_CALLS.contains(&name) {
        return Ok(None);
    }
    let (root, name) = (root.to_path_buf(), name.to_owned());
    tokio::task::spawn_blocking(move || {
        let read = json!({"op": "call", "name": LEVEL, "args": {}});
        let level = match pai_ipc::private_call::ask(
            &root,
            VOLUME_CALL,
            TYPE,
            SERVER,
            VOLUME_SOURCE,
            &read,
            LINE_WITHIN,
        ) {
            Ok(level) => level,
            Err(error) => {
                return match error.kind() {
                    io::ErrorKind::NotConnected
                    | io::ErrorKind::NotFound
                    | io::ErrorKind::ConnectionRefused => Ok(None),
                    _ => Err(format!("asking the voice for the volume: {error}")),
                };
            }
        };
        if name == LEVEL {
            return Ok(Some(as_actions_said(level["ok"] == true, level)));
        }
        match act_ask::call(
            &root,
            VOLUME_SOURCE,
            pai_msgs::ActFrom::App,
            None,
            (&name, &args),
            LINE_WITHIN,
        ) {
            Ok(result) => Ok(Some(as_actions_said(true, json!({"result": result})))),
            Err(NotDone::Said(why)) => Ok(Some(json!({"ok": false, "error": why}))),
            Err(NotDone::NotAsked(why)) => Ok(Some(json!({
                "ok": false, "code": why, "error": "the lamp can't change its volume now"
            }))),
            Err(NotDone::Unknown) => Err("the lamp did not say whether its volume changed".into()),
        }
    })
    .await
    .map_err(|_| "the ask for the volume was lost".to_owned())?
}

/// The voice's answer as `pai-actions` answered: a level in numbers beside `ok`, words under
/// `result`, a refusal as it came.
fn as_actions_said(ok: bool, mut reply: Value) -> Value {
    match reply["result"].take() {
        result if ok && result.get("level").is_some() => {
            json!({"ok": true, "level": result["level"]})
        }
        result if ok => json!({"ok": true, "result": result}),
        _ => reply,
    }
}

/// `actions/tools`, `skills/tools`: the folder's `tools.json`.
async fn tools(folder: &Path) -> Result<Value, String> {
    let path = folder.join("tools.json");
    let read = tokio::task::spawn_blocking(move || -> io::Result<Vec<u8>> {
        let file = std::fs::File::open(&path)?;
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(
            &mut std::io::Read::take(file, MOST_TOOLS_BYTES + 1),
            &mut bytes,
        )?;
        if bytes.len() as u64 > MOST_TOOLS_BYTES {
            return Err(io::Error::other("tools.json is over 1 MiB"));
        }
        Ok(bytes)
    })
    .await;
    match read {
        Ok(Ok(bytes)) => {
            serde_json::from_slice(&bytes).map_err(|_| "tools.json is not JSON".to_owned())
        }
        Ok(Err(fault)) if fault.kind() == io::ErrorKind::NotFound => Err("no such file".to_owned()),
        Ok(Err(fault)) => Err(format!("tools.json: {fault}")),
        Err(_) => Err("tools.json could not be read".to_owned()),
    }
}

fn matches_stream(requested: &Path, configured: &Path) -> bool {
    if requested.as_os_str() == configured.as_os_str() {
        return true;
    }
    // Never normalize separators, dot components, or arbitrary --run overrides.
    fn suffix(path: &Path) -> Option<&str> {
        path.to_str()?.strip_prefix("/run/")
    }
    let (Some(asked), Some(actual)) = (suffix(requested), suffix(configured)) else {
        return false;
    };
    [("lampos-", "pai-"), ("pai-", "lampos-")].iter().any(|(a, b)| {
        matches!((asked.strip_prefix(a), actual.strip_prefix(b)), (Some(x), Some(y)) if x == y)
    })
}

/// `robot/socket`: `line` (a JSON value, or a string sent as it is) to one of
/// the kit's stream sockets ([`Sockets::streams`], named exactly: any other
/// path is refused before anything connects), and every reply line until it
/// closes, `lines` lines came (1,000 at most) or `timeout_ms` passed (5 s
/// unless given, 10 min at most). Each line as JSON, or as a string when it
/// is not JSON. A wait that runs out with no line fails the call; one that
/// runs out after some says `"timed_out": true` with them. A reply over
/// 1 MiB in all fails it.
async fn any_socket(
    root: &Path,
    sockets: &Sockets,
    request: &Map<String, Value>,
) -> Result<Value, String> {
    let Some(path) = request.get("path").and_then(Value::as_str) else {
        return Err("path is the socket's absolute path".into());
    };
    let path = Path::new(path);
    if !path.is_absolute() {
        return Err("path is the socket's absolute path".into());
    }
    let streams = sockets.streams();
    // Resolve a release-old spelling only to an exact, configured stream.
    // Always dial the configured path, never a path supplied by a client.
    let Some(path) = streams.iter().find(|stream| matches_stream(path, stream)) else {
        let named: Vec<String> = streams
            .iter()
            .map(|stream| stream.display().to_string())
            .collect();
        return Err(format!(
            "{}: robot/socket reaches only the kit's sockets: {}",
            path.display(),
            named.join(", ")
        ));
    };
    let line = match request.get("line") {
        Some(Value::String(text)) => text.clone().into_bytes(),
        Some(value) => value.to_string().into_bytes(),
        None => return Err("line is what to send: JSON, or a string sent as it is".into()),
    };
    // A change of the schedule's asked of its socket itself goes where `schedule/call`'s does.
    // A line with no `op` is no line of the schedule's: its socket refuses it, as before.
    if path == &sockets.schedule
        && let Ok(Value::Object(asked)) = serde_json::from_slice(&line)
        && asked.get("op").is_some_and(Value::is_string)
    {
        let reply = schedule_call(root, sockets, asked).await?;
        return Ok(json!({"lines": [reply]}));
    }
    // A line for the voice asked of its socket itself, on a lamp where that is gone: as `voice/say`'s.
    if *path == sockets.say
        && matches!(path.try_exists(), Ok(false))
        && let Ok(Value::Object(asked)) = serde_json::from_slice(&line)
    {
        let reply = say_by_act(root, asked).await?;
        return Ok(json!({"lines": [reply]}));
    }
    // The same asked of `pai-actions`' socket itself goes where `actions/call`'s does.
    if *path == sockets.actions.join("call.sock")
        && let Ok(asked) = serde_json::from_slice::<Value>(&line)
        && asked["op"] == "call"
        && let Some(name) = asked["name"].as_str()
        && let Some(reply) = moved(root, sockets, name, asked["args"].clone()).await?
    {
        return Ok(json!({"lines": [reply]}));
    }
    let within = Duration::from_millis(
        request
            .get("timeout_ms")
            .and_then(Value::as_u64)
            .unwrap_or(SOCKET_WITHIN_MS)
            .clamp(1, SOCKET_LONGEST_MS),
    );
    let most = request
        .get("lines")
        .and_then(Value::as_u64)
        .unwrap_or(MOST_LINES)
        .clamp(1, MOST_LINES);
    let until = Instant::now() + within;
    let mut reader = match tokio::time::timeout_at(until, send_line(path, &line)).await {
        Ok(reader) => reader?,
        Err(_) => return Err(format!("no connection within {} ms", within.as_millis())),
    };
    let mut lines = Vec::new();
    let mut timed_out = false;
    while (lines.len() as u64) < most {
        match tokio::time::timeout_at(until, next_line(&mut reader)).await {
            Ok(Ok(Some(text))) => {
                lines.push(serde_json::from_str(&text).unwrap_or(Value::String(text)));
            }
            Ok(Ok(None)) => break,
            // A reply over the most, or a read that broke: what came is not
            // the whole of it.
            Ok(Err(fault)) => return Err(format!("reading the reply: {fault}")),
            Err(_) => {
                if lines.is_empty() {
                    return Err(format!("no reply line within {} ms", within.as_millis()));
                }
                timed_out = true;
                break;
            }
        }
    }
    let mut answer = json!({"lines": lines});
    if timed_out {
        answer["timed_out"] = json!(true);
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_service_has_one_id_and_the_names_are_the_designs() {
        for (index, service) in Service::ALL.iter().enumerate() {
            assert_eq!(service.id(), index as u32 + 1);
            assert_eq!(Service::of_id(service.id()), Some(*service));
        }
        assert_eq!(Service::of_id(0), None);
        assert_eq!(Service::of_id(Service::ALL.len() as u32 + 1), None);
        let names: Vec<&str> = Service::ALL.iter().map(|service| service.name()).collect();
        assert_eq!(
            names,
            [
                "voice/say",
                "body/mood",
                "body/gaze",
                "actions/call",
                "actions/tools",
                "skills/call",
                "skills/tools",
                "schedule/call",
                "memory/call",
                "eyes/who",
                "tasks/call",
                "think/fast",
                "think/slow",
                "robot/socket",
                "apps/deploy",
                "apps/start",
                "apps/stop",
                "apps/remove",
                "apps/list",
                "apps/logs",
                "skills/check",
                "skills/push",
                "skills/list",
                "skills/remove",
            ]
        );
    }

    /// `eyes/who` is asked of the eyes on the bus, the request as the
    /// call's body and their answer as it is; eyes not there, or not
    /// answering in time, fail the call, said.
    #[test]
    fn eyes_who_is_asked_on_the_bus() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let root = pai_ipc::eyes_who::test_root();
        let eyes = pai_ipc::eyes_who::fake_eyes_by(&root, "pai-bridge.service", 2, |asked| {
            (asked != &serde_json::json!({"who": true}))
                .then(|| serde_json::json!({"people": ["Lan"]}))
        });
        let mut request = Map::new();
        request.insert("list".into(), Value::Bool(true));
        assert_eq!(
            runtime
                .block_on(eyes_who(&root, request, Duration::from_secs(2)))
                .unwrap(),
            serde_json::json!({"people": ["Lan"]})
        );
        // Held, never answered: the call's own bound.
        let mut request = Map::new();
        request.insert("who".into(), Value::Bool(true));
        assert_eq!(
            runtime.block_on(eyes_who(&root, request.clone(), Duration::from_millis(150))),
            Err("no reply within 150 ms".to_owned())
        );
        assert_eq!(
            eyes.join().unwrap(),
            [
                serde_json::json!({"list": true}),
                serde_json::json!({"who": true})
            ]
        );
        assert_eq!(
            runtime.block_on(eyes_who(
                &root.join("gone"),
                request,
                Duration::from_millis(150)
            )),
            Err("the eyes are not on the bus".to_owned())
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// On a lamp whose voice has the volume, a change goes to `act/ask` as an app's and comes
    /// back in the shape `pai-actions` gave; with nobody on `volume/call`, an older lamp, the
    /// call is left to `pai-actions`.
    #[test]
    fn the_volume_is_asked_of_the_lamp_it_is() {
        use pai_ipc::{private_call::fake_server, volume_call};
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let root = pai_ipc::eyes_who::test_root();
        std::fs::create_dir(&root).unwrap();
        pai_bus::Bus::new(&root).unwrap();
        assert_eq!(
            runtime.block_on(volume(&root, "volume_up", json!({}))),
            Ok(None)
        );
        assert_eq!(
            runtime.block_on(volume(&root, "set_timer", json!({}))),
            Ok(None)
        );
        let level = json!({"volume": 70, "raw": 70, "max_volume": 100});
        let read = json!({"ok": true, "result": {"level": level}});
        let voice = fake_server(
            &root,
            (volume_call::VOLUME_CALL, volume_call::TYPE),
            "pai-voice.service",
            3,
            move |_| Some(read.clone()),
        );
        let mut answers = [
            json!({"turn": "given", "result": {"result": "Louder."}}),
            json!({"turn": "refused", "why": "refused", "result": {"error": "No."}}),
        ]
        .into_iter();
        let act = fake_server(
            &root,
            (pai_msgs::ActAskReply::SERVICE, pai_msgs::ActAskReply::STEM),
            "pai-act.service",
            2,
            move |_| answers.next(),
        );
        let ask = |name| runtime.block_on(volume(&root, name, json!({}))).unwrap();
        assert_eq!(
            ask("volume_level"),
            Some(json!({"ok": true, "level": level}))
        );
        assert_eq!(
            ask("volume_up"),
            Some(json!({"ok": true, "result": {"result": "Louder."}}))
        );
        assert_eq!(ask("volume_up"), Some(json!({"ok": false, "error": "No."})));
        let asked = act.join().unwrap();
        assert_eq!(asked[0]["from"], "app");
        assert_eq!(asked[0]["action"]["what"], "volume_up");
        assert_eq!(voice.join().unwrap().len(), 3);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A timer's change goes to `act/ask` for nobody by name; on a lamp whose `pai-actions` still
    /// lists it, it is left there.
    #[test]
    fn a_timer_is_asked_of_the_lamp_it_is() {
        use pai_ipc::private_call::fake_server;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let root = pai_ipc::eyes_who::test_root();
        std::fs::create_dir(&root).unwrap();
        pai_bus::Bus::new(&root).unwrap();
        let sockets = Sockets::under(&root.join("run"));
        std::fs::create_dir_all(&sockets.actions).unwrap();
        let list = sockets.actions.join("tools.json");
        std::fs::write(&list, r#"{"tools":[{"name":"set_timer"}]}"#).unwrap();
        let args = json!({"text": "tea", "seconds": 60});
        let ask = || runtime.block_on(timers(&root, &sockets, "set_timer", args.clone()));
        assert_eq!(ask(), Ok(None));
        std::fs::write(&list, r#"{"tools":[]}"#).unwrap();
        let act = fake_server(
            &root,
            (pai_msgs::ActAskReply::SERVICE, pai_msgs::ActAskReply::STEM),
            "pai-act.service",
            1,
            |_| Some(json!({"turn": "given", "result": {"id": 1}})),
        );
        assert_eq!(ask(), Ok(Some(json!({"ok": true, "result": {"id": 1}}))));
        let asked = act.join().unwrap();
        assert_eq!(asked[0]["from"], "app");
        assert_eq!(asked[0]["action"]["what"], "set_timer");
        assert!(asked[0].get("caller").is_none());
        let _ = std::fs::remove_dir_all(root);
    }

    /// A change on the schedule's line is asked whole under one name and the schedule's reply
    /// handed back; a read goes to its socket, which isn't there here.
    #[test]
    fn a_schedules_own_change_is_asked_whole() {
        use pai_ipc::private_call::fake_server;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let root = pai_ipc::eyes_who::test_root();
        std::fs::create_dir(&root).unwrap();
        pai_bus::Bus::new(&root).unwrap();
        let sockets = Sockets::under(&root.join("run"));
        let ask = |line: Value| {
            let Value::Object(line) = line else {
                unreachable!()
            };
            runtime.block_on(schedule_call(&root, &sockets, line))
        };
        assert!(ask(json!({"op": "status"})).is_err());
        assert!(ask(json!({"op": "unscheduled_skills"})).is_err());
        let said = json!({"ok": false, "code": "conflict", "error": "read again"});
        let answer = json!({"turn": "given", "result": said});
        let act = fake_server(
            &root,
            (pai_msgs::ActAskReply::SERVICE, pai_msgs::ActAskReply::STEM),
            "pai-act.service",
            1,
            move |_| Some(answer.clone()),
        );
        let line = json!({"op": "cancel", "id": 3,
            "guard": {"store_id": "s", "revision": 1, "request_id": "r"}});
        assert_eq!(ask(line.clone()), Ok(said));
        let asked = act.join().unwrap();
        assert_eq!(asked[0]["action"]["what"], SCHEDULE_CHANGE);
        assert_eq!(asked[0]["action"]["args"], line);
        assert_eq!(asked[0]["from"], "app");
        let _ = std::fs::remove_dir_all(root);
    }

    /// The largest change the schedule itself takes, and its reply: whether `act/ask` carries them.
    #[test]
    fn the_schedules_largest_change_and_reply_are_measured() {
        use pai_schedule::engine::{Engine, Persistence};
        use pai_schedule::protocol::{Guard, Request};
        use pai_schedule::time::{ClockSample, When};
        #[derive(Default)]
        struct Memory(Option<Vec<u8>>);
        impl Persistence for Memory {
            fn load(&self) -> std::io::Result<Option<Vec<u8>>> {
                Ok(self.0.clone())
            }
            fn commit(&mut self, bytes: &[u8]) -> std::io::Result<()> {
                self.0 = Some(bytes.to_vec());
                Ok(())
            }
        }
        let now = ClockSample {
            unix_ms: 1_798_000_000_000,
            boot_ms: 1,
            boot_id: "measure".into(),
            wall_trusted: true,
        };
        let store = "0123456789abcdef0123456789abcdef";
        let mut engine = Engine::open(Memory::default(), "Etc/UTC", &now, store).unwrap();
        // Quotes are the longest a byte of text grows to; Vietnamese goes as it is.
        for text in ["\"".repeat(300), "Nhắc".repeat(50)] {
            let guard = Guard {
                store_id: engine.store_id().into(),
                revision: engine.revision(),
                request_id: format!("{:r>64}", engine.revision()),
            };
            let request = Request::Set {
                wake: false,
                guard,
                text,
                person: Some(format!("p-{}", "0".repeat(16))),
                when: When::At {
                    time: "23:59".into(),
                    day: Some("tomorrow".into()),
                    zone: Some("America/Argentina/ComodRivadavia".into()),
                    fold: None,
                },
            };
            let line = serde_json::to_vec(&request).unwrap();
            assert_eq!(Request::parse(&line), Ok(request.clone()));
            let reply = engine.answer(request, &now);
            let reply = match reply {
                Ok(reply) => reply,
                Err(fault) => panic!("the schedule refused it: {} {}", fault.code, fault.message),
            };
            let args: Value = serde_json::from_slice(&line).unwrap();
            let asked = json!({"id": "bridge-1", "at_us": 1, "asked_by": "bridge-1", "from": "app",
                "action": {"kind": "call", "what": SCHEDULE_CHANGE, "args": args}});
            let asked: pai_msgs::ActRequest = serde_json::from_value(asked).unwrap();
            println!(
                "line {} bytes, reply {} bytes, act takes it: {}",
                line.len(),
                reply.to_string().len(),
                asked.check().is_ok()
            );
        }
        // The other shape, `op` `call`, with every field it may carry, each at a plain length.
        let id = "i".repeat(pai_msgs::BRAIN_ID_MOST);
        let person = format!("p-{}", "0".repeat(16));
        let line = json!({"op": "call", "name": "set_reminder", "id": id, "cause": id,
            "args": {"text": "\"".repeat(300), "time": "23:59", "day": "tomorrow",
                "zone": "America/Argentina/ComodRivadavia", "fold": "earlier"},
            "caller": {"asker": {"person": person, "owner": true}, "setter": person, "everyone": true}});
        assert!(pai_schedule::tools::Ask::of(&line).is_some());
        let size = line.to_string().len();
        let asked = json!({"id": "bridge-1", "at_us": 1, "asked_by": "bridge-1", "from": "app",
            "action": {"kind": "call", "what": SCHEDULE_CHANGE, "args": line}});
        let asked: pai_msgs::ActRequest = serde_json::from_value(asked).unwrap();
        println!(
            "call line {size} bytes, act takes it: {}, id most {}",
            asked.check().is_ok(),
            id.len()
        );
        // `claim` is let by too, whatever it holds: the line's own limit is the only one.
        let mut line = asked.action.args.clone().into_iter().collect::<Map<_, _>>();
        line.insert(
            "claim".into(),
            json!({"source": "s".repeat(64), "priority": "person",
                "clock_id": "0".repeat(36), "until_us": u64::MAX}),
        );
        let line = Value::Object(line);
        assert!(pai_schedule::tools::Ask::of(&line).is_some());
        let mut claimed = asked.clone();
        claimed.action.args = line.as_object().unwrap().clone().into_iter().collect();
        let size = line.to_string().len();
        println!(
            "call line with claim {size} bytes, act takes it: {}",
            claimed.check().is_ok()
        );
    }

    #[test]
    fn old_socket_names_resolve_only_to_the_configured_product_stream() {
        let actual = Path::new("/run/pai-schedule/call.sock");
        let old = Path::new("/run").join(format!("{}schedule/call.sock", "lampos-"));
        assert!(matches_stream(&old, actual));
        assert!(matches_stream(actual, &old));
        for bad in [
            "/run/pai-schedule/./call.sock",
            "/run/pai-schedule/../pai-skills/call.sock",
            "/run/pai-schedule//call.sock",
            "/tmp/pai-schedule/call.sock",
        ] {
            assert!(!matches_stream(Path::new(bad), &old));
        }
    }

    #[test]
    fn the_sockets_are_where_the_product_units_put_them() {
        let sockets = Sockets::default();
        assert_eq!(sockets.say, Path::new("/run/pai-say/say.sock"));
        assert_eq!(sockets.mood, Path::new("/run/pai-body/mood.sock"));
        assert_eq!(sockets.gaze, Path::new("/run/pai-body/gaze.sock"));
        assert_eq!(
            sockets.actions.join("call.sock"),
            Path::new("/run/pai-actions/call.sock")
        );
        assert_eq!(
            sockets.skills.join("tools.json"),
            Path::new("/run/pai-skills/tools.json")
        );
        assert_eq!(sockets.schedule, Path::new("/run/pai-schedule/call.sock"));
        assert_eq!(sockets.memory, Path::new("/run/pai-memory/memory.sock"));
        assert_eq!(
            sockets.tasks.join("request.sock"),
            Path::new("/run/pai-tasks/request.sock")
        );
        assert_eq!(sockets.think_fast, Path::new("/run/pai-tasks/think.sock"));
        assert_eq!(sockets.camera_image, Path::new("/run/pai-eyes-image"));
        assert_eq!(
            sockets.skills_manage,
            Path::new("/run/pai-skills-manage/manage.sock")
        );
    }
}
