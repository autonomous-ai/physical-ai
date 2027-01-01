//! A scripted stand-in for the fast model, for the mind's tests (Brain v3's
//! test rig, part 3: `docs/brain-v3.md`, "The test rig").
//!
//! It answers the OpenAI-compatible `POST {base}/chat/completions` the voice's
//! second route calls today (`crates/voice/src/second_provider/net/chat.rs`),
//! streamed (`"stream": true`, server-sent events ending `data: [DONE]`) or
//! whole, and `GET {base}/models` for a client's warm. What it says comes from
//! a script, not a model: each request takes the first scripted turn that
//! fits it, so a test knows the words, the calls and their timing in advance.
//! Every request is kept in order of arrival ([`Standin::asked`]), so a test
//! can check what the mind sent: its prompt, its tools, the world view.
//!
//! A script is JSON:
//!
//! ```json
//! {"model": "lamp-mind", "turns": [
//!   {"when": "timer", "first_ms": 600, "every_ms": 40,
//!    "say": "One minute, starting now.",
//!    "calls": [{"name": "set_timer", "arguments": {"text": "timer", "seconds": 60}}]},
//!   {"role": "tool", "say": "Done."},
//!   {"when": "slow", "first_ms": 3500, "say": "Late on purpose."},
//!   {"when": "broken", "status": 503},
//!   {"when": "cut", "say": "This stops half way", "cut_after": 2},
//!   {"when": "never", "silent": true},
//!   {"again": true, "say": "Sorry, say that again?"}
//! ]}
//! ```
//!
//! - `when`: a turn fits a request whose last message's text holds these
//!   words (any case). With none, any text fits.
//! - `holds`: and holds each of these too (any case).
//! - `ends`: and whose last message's text ends with these (any case, any
//!   space at its end left out).
//! - `first`: and whose first message, what the model is told before anything, in one system message or
//!   more, holds these words (any case), so a program that asks its model two kinds of question gets
//!   each its own answer.
//! - `from_s`, `until_s`: and that comes in this part of the scene, in seconds since the clock was followed: from
//!   the one on, and before the other. So what the camera shows by a film is answered as it was answered at that
//!   second of it. On no clock a turn with either fits nothing.
//! - `role`: and whose last message is from this role (`user`, `tool`, ...).
//! - `again`: the turn fits every time. Otherwise it is used once, so a
//!   script reads as the conversation in order.
//! - `whole`: used once only by a caller that stayed for all of it. A program that lets a question go
//!   as its moment passes and asks it anew is then answered the same, as a model would.
//! - `first_ms`: how long until its first words or call (300 by default);
//!   `every_ms`: then between one word and the next (30 by default).
//! - `each`: more to say, a piece for each of these the request holds: `[{"when": "tea", "say":
//!   "Your tea is ready."}, ...]`, in the script's order, after `say`. So one answer can tell of
//!   as many things as it was asked to.
//! - `say`: the words, sent a word at a time. `calls`: the tools it asks
//!   for, each with its arguments, after the words.
//! - A failure in place of an answer: `status` (an HTTP error, 400 to 599),
//!   `cut_after` (the stream ends after that many chunks, with no `[DONE]`,
//!   as a dropped connection does), or `silent` (it never answers: the
//!   caller's own time limit is what is tested).
//!
//! A request no turn fits is answered 500, "no scripted turn answers", and
//! kept with no turn, so a test that strays fails at once and says where.
//!
//! On a desk played fast (the rig's part 1, `pai-sim scene`), the stand-in
//! follows the scene's clock ([`Standin::follow_clock`]): every wait is that
//! much of the scene, never more than that much real time.
//!
//! Loopback only, and only for a caller holding this stand-in's token as its
//! `Authorization: Bearer` key, as the second route sends its model key.
#![forbid(unsafe_code)]

use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How the message begins that shows the talk's model, behind its words, what it has done (`pai-mind`'s
/// `undone.rs`). No script knows of it, so the stand-in answers it by itself and keeps no word of it.
const UNDONE: &str = "What you have done with this so far";
/// The most a request head and body may be: a mind's prompt with the world
/// view and its tools is tens of kilobytes.
const MOST_HEAD_BYTES: usize = 16 * 1024;
const MOST_BODY_BYTES: usize = 4 * 1024 * 1024;
/// How long a caller has to send its whole request.
const REQUEST_WITHIN: Duration = Duration::from_secs(10);
/// How often a silent turn looks whether its caller has gone.
const SILENT_LOOK: Duration = Duration::from_millis(50);
/// How often a wait on a scene's clock reads it.
const CLOCK_LOOK: Duration = Duration::from_millis(2);

/// A script: the model's name it answers as, and its turns in order.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    #[serde(default = "Script::default_model")]
    pub model: String,
    pub turns: Vec<Turn>,
}

/// One scripted answer, and the requests it fits.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    #[serde(default)]
    pub when: Option<String>,
    #[serde(default)]
    pub holds: Vec<String>,
    #[serde(default)]
    pub ends: Option<String>,
    /// Words the request's first message holds: which question it is, when one model is asked several.
    #[serde(default)]
    pub first: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    /// The part of the scene it answers in, in seconds since its clock was followed.
    #[serde(default)]
    pub from_s: Option<f64>,
    #[serde(default)]
    pub until_s: Option<f64>,
    #[serde(default)]
    pub again: bool,
    #[serde(default)]
    pub whole: bool,
    #[serde(default = "Turn::default_first_ms")]
    pub first_ms: u64,
    #[serde(default = "Turn::default_every_ms")]
    pub every_ms: u64,
    #[serde(default)]
    pub say: String,
    #[serde(default)]
    pub each: Vec<Piece>,
    #[serde(default)]
    pub calls: Vec<Call>,
    #[serde(default)]
    pub status: Option<u16>,
    #[serde(default)]
    pub cut_after: Option<usize>,
    #[serde(default)]
    pub silent: bool,
}

/// Words said when the request holds `when` (any case).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    pub when: String,
    pub say: String,
}

/// A tool the scripted model asks for, and its arguments.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub name: String,
    #[serde(default = "Call::no_arguments")]
    pub arguments: Value,
}

impl Script {
    fn default_model() -> String {
        "lamp-mind".to_owned()
    }

    /// A script from its JSON; why not, in words.
    pub fn parse(text: &str) -> Result<Self, String> {
        let script: Self = serde_json::from_str(text).map_err(|e| format!("the script: {e}"))?;
        script.check()?;
        Ok(script)
    }

    /// A script from its file.
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("the script {}: {e}", path.display()))?;
        Self::parse(&text)
    }

    fn check(&self) -> Result<(), String> {
        if self.turns.is_empty() {
            return Err("the script has no turns".to_owned());
        }
        for (i, turn) in self.turns.iter().enumerate() {
            let failures = [turn.status.is_some(), turn.cut_after.is_some(), turn.silent]
                .iter()
                .filter(|&&on| on)
                .count();
            if failures > 1 {
                return Err(format!(
                    "turn {i}: one of status, cut_after and silent, not more"
                ));
            }
            if turn.status.is_some_and(|code| !(400..=599).contains(&code)) {
                return Err(format!("turn {i}: status is an HTTP error, 400 to 599"));
            }
            let answers = !turn.say.is_empty() || !turn.each.is_empty() || !turn.calls.is_empty();
            if !answers && turn.status.is_none() && !turn.silent {
                return Err(format!(
                    "turn {i}: say or calls, or a failure (status, silent)"
                ));
            }
            if let Some(call) = turn.calls.iter().find(|call| call.name.is_empty()) {
                return Err(format!("turn {i}: a call with no name ({call:?})"));
            }
        }
        Ok(())
    }
}

impl Turn {
    fn default_first_ms() -> u64 {
        300
    }

    fn default_every_ms() -> u64 {
        30
    }

    /// Whether it answers `at_s` into the scene.
    fn is_due(&self, at_s: Option<f64>) -> bool {
        (self.from_s.is_none() && self.until_s.is_none())
            || at_s.is_some_and(|at| {
                self.from_s.is_none_or(|from| at >= from)
                    && self.until_s.is_none_or(|until| at < until)
            })
    }

    fn fits(&self, last: &Last) -> bool {
        self.role.as_deref().is_none_or(|role| role == last.role)
            && self.when.as_deref().is_none_or(|words| last.holds(words))
            && self.holds.iter().all(|words| last.holds(words))
            && self.first.as_deref().is_none_or(|words| {
                let first = last.first.to_lowercase();
                first.contains(&words.to_lowercase())
            })
            && self.ends.as_deref().is_none_or(|words| {
                let text = last.text.trim_end().to_lowercase();
                text.ends_with(&words.to_lowercase())
            })
    }
}

impl Turn {
    /// This turn as it answers `last`: with a piece for [`Turn::each`] that it holds.
    fn answering(&self, last: &Last) -> Self {
        let mut turn = self.clone();
        for piece in self.each.iter().filter(|piece| last.holds(&piece.when)) {
            if !turn.say.is_empty() {
                turn.say.push(' ');
            }
            turn.say.push_str(&piece.say);
        }
        turn
    }
}

impl Call {
    fn no_arguments() -> Value {
        json!({})
    }
}

/// A request the stand-in was sent, in order of arrival.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    /// Milliseconds after the stand-in started.
    pub at_ms: u64,
    /// The scene's clock when it came, when the stand-in follows one
    /// ([`Standin::follow_clock`]): the same time the rig's recording stamps.
    pub scene_us: Option<u64>,
    /// The scripted turn that answered it; `None` when none fit, or the
    /// request was refused before a turn was looked for.
    pub turn: Option<usize>,
    /// The request's JSON body, as it came.
    pub body: Value,
}

/// The last message of a request: who said it, and its text; and the text of its first.
struct Last {
    role: String,
    text: String,
    /// The request's first message, with each system message that follows it: what the model is told comes in
    /// two, where it stays the same and where it moves.
    first: String,
}

impl Last {
    /// Whether its text holds these words, in any case.
    fn holds(&self, words: &str) -> bool {
        self.text.to_lowercase().contains(&words.to_lowercase())
    }

    fn of(body: &Value) -> Self {
        let messages = body["messages"].as_array();
        let last = messages.and_then(|all| all.last());
        let role = last
            .and_then(|message| message["role"].as_str())
            .unwrap_or("")
            .to_owned();
        let told = messages.into_iter().flatten().enumerate();
        let first: Vec<String> = told
            .take_while(|(at, message)| *at == 0 || message["role"] == "system")
            .map(|(_, message)| Self::text(Some(message)))
            .collect();
        Self {
            role,
            text: Self::text(last),
            first: first.join("\n"),
        }
    }

    /// A message's text: a string, or parts of which the text ones count.
    fn text(message: Option<&Value>) -> String {
        match message.map_or(&Value::Null, |message| &message["content"]) {
            Value::String(text) => text.clone(),
            Value::Array(parts) => parts
                .iter()
                .filter_map(|part| part["text"].as_str())
                .collect::<Vec<_>>()
                .join(" "),
            _ => String::new(),
        }
    }
}

/// What the stand-in shares between its connections.
/// Where one answer's waits count from ([`Shared::since`]).
struct Since {
    /// The scene's clock and its time then, when the stand-in follows one.
    scene: Option<(PathBuf, u64)>,
    real: Instant,
}

struct Shared {
    script: Script,
    used: Mutex<Vec<bool>>,
    asked: Mutex<Vec<Asked>>,
    record: Option<PathBuf>,
    token: String,
    started: Instant,
    stop: AtomicBool,
    clock: Mutex<Option<PathBuf>>,
    /// The scene's time as its clock was followed.
    began_us: Mutex<Option<u64>>,
    chat_at: Mutex<Option<String>>,
}

impl Shared {
    /// Whether a chat asked on `path` is answered ([`Standin::only_chat_at`]).
    fn chat_answers(&self, path: &str) -> bool {
        self.chat_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_deref()
            .map_or(path.ends_with("/chat/completions"), |at| path == at)
    }

    /// Whether a turn names what the talk is shown after its words ([`UNDONE`]).
    fn waits_for_undone(&self) -> bool {
        let used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        (self.script.turns.iter().enumerate()).any(|(i, turn)| {
            (turn.again || !used[i]) && turn.when.as_deref().is_some_and(|w| w.starts_with(UNDONE))
        })
    }

    /// The turn that answers `last`, marked used unless it fits again, or until it is [`Turn::whole`].
    fn take(&self, last: &Last) -> Option<usize> {
        let began = *(self.began_us.lock()).unwrap_or_else(PoisonError::into_inner);
        let now = self.clock().and_then(|path| scene_us(&path));
        let at_s = (began.zip(now)).map(|(began, now)| now.saturating_sub(began) as f64 / 1e6);
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        let at = self.script.turns.iter().enumerate().position(|(i, turn)| {
            (turn.again || !used[i]) && turn.is_due(at_s) && turn.fits(last)
        })?;
        used[at] = !self.script.turns[at].again && !self.script.turns[at].whole;
        Some(at)
    }

    /// The turn `at` was answered to its end, and its caller heard it all.
    fn heard_whole(&self, at: usize) {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        used[at] = !self.script.turns[at].again;
    }

    fn clock(&self) -> Option<PathBuf> {
        self.clock
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `span`, on the scene's clock when the stand-in follows one: until the
    /// clock has moved on by `span`, and never longer than `span` of real
    /// time (a scene played fast moves it faster; one that has ended stops
    /// it). Otherwise `span` of real time.
    fn wait(&self, span: Duration) {
        self.until(&self.since(), span);
    }

    /// Now, as the waits of one answer count from it: on the scene's clock
    /// when the stand-in follows one, and on the host's.
    fn since(&self) -> Since {
        Since {
            scene: self
                .clock()
                .and_then(|path| scene_us(&path).map(|at| (path, at))),
            real: Instant::now(),
        }
    }

    /// Until `at` after `since`: on the scene's clock when the stand-in
    /// follows one, never later than `at` of real time after it; otherwise
    /// `at` of real time after it. An answer's words each wait until their
    /// own time from its start, not a span after the word before: a scene
    /// clock moves a look at a time (`pai-sim`'s 200 ms), so a span shorter
    /// than a look, chained, would wait a whole look for every word, and a
    /// sentence's 30 ms between words would take seconds of the scene.
    fn until(&self, since: &Since, at: Duration) {
        let latest = since.real + at;
        let Some((path, start)) = &since.scene else {
            std::thread::sleep(latest.saturating_duration_since(Instant::now()));
            return;
        };
        let goal = start.saturating_add(u64::try_from(at.as_micros()).unwrap_or(u64::MAX));
        loop {
            if scene_us(path).is_some_and(|now| now >= goal) {
                return;
            }
            let left = latest.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            std::thread::sleep(CLOCK_LOOK.min(left));
        }
    }

    fn keep(&self, turn: Option<usize>, body: Value) {
        let at_ms = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let scene_us = self.clock().and_then(|path| scene_us(&path));
        let asked = Asked {
            at_ms,
            scene_us,
            turn,
            body,
        };
        if let Some(path) = &self.record {
            let line = json!({"at_ms": asked.at_ms, "scene_us": asked.scene_us, "turn": asked.turn, "body": asked.body});
            // A test reads what was kept; a line that could not be written
            // is said, and the answer still goes.
            if let Err(error) = append(path, &line) {
                eprintln!("model stand-in: {} not written: {error}", path.display());
            }
        }
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(asked);
    }
}

fn append(path: &Path, line: &Value) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt as _;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    // One write a line: the stream's step and its summary may ask at the same
    // moment, and a line written piece by piece mixes with the other's.
    file.write_all(format!("{line}\n").as_bytes())
}

/// A running stand-in. It stops when dropped.
pub struct Standin {
    address: SocketAddr,
    shared: Arc<Shared>,
}

impl Standin {
    /// A stand-in for `script` on a free loopback port, with a fresh token,
    /// keeping its requests in memory only.
    pub fn start(script: Script) -> io::Result<Self> {
        Self::start_at(
            script,
            SocketAddr::from(([127, 0, 0, 1], 0)),
            fresh_token()?,
            None,
        )
    }

    /// A stand-in for `script` at `address` (loopback only), answering only
    /// `token`, and appending each request to `record` as a JSON line
    /// (`{"at_ms", "turn", "body"}`) as well.
    pub fn start_at(
        script: Script,
        address: SocketAddr,
        token: String,
        record: Option<PathBuf>,
    ) -> io::Result<Self> {
        script.check().map_err(io::Error::other)?;
        if !address.ip().is_loopback() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the model stand-in listens on loopback only",
            ));
        }
        if token.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the model stand-in needs a token",
            ));
        }
        let listener = TcpListener::bind(address)?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Shared {
            used: Mutex::new(vec![false; script.turns.len()]),
            script,
            asked: Mutex::new(Vec::new()),
            record,
            token,
            started: Instant::now(),
            stop: AtomicBool::new(false),
            clock: Mutex::new(None),
            began_us: Mutex::new(None),
            chat_at: Mutex::new(None),
        });
        let serving = shared.clone();
        std::thread::Builder::new()
            .name("model-standin".to_owned())
            .spawn(move || serve(&listener, &serving))?;
        Ok(Self { address, shared })
    }

    /// Where a client points its OpenAI-compatible base URL.
    pub fn base_url(&self) -> String {
        format!("http://{}/v1", self.address)
    }

    /// From now on, a chat is answered on `path` alone and any other path is a 404, as a real service answers a wrong address.
    pub fn only_chat_at(&self, path: &str) {
        *self
            .shared
            .chat_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(path.to_owned());
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// The key a caller sends as `Authorization: Bearer`.
    pub fn token(&self) -> &str {
        &self.shared.token
    }

    /// From now on, waits on the scene's clock in `path` (the rig's part 1,
    /// `pai_sim::scene::Clock`: `monotonic_us wall_ms`), so a scene played
    /// fast sees the scripted timing in its own time: a turn's `first_ms` is
    /// that much of the scene, never more than that much real time. Each
    /// request is kept with the scene's time it came at.
    pub fn follow_clock(&self, path: PathBuf) -> io::Result<()> {
        let began = scene_us(&path).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{}: not a scene clock (monotonic_us wall_ms)",
                    path.display()
                ),
            )
        })?;
        *(self.shared.began_us.lock()).unwrap_or_else(PoisonError::into_inner) = Some(began);
        *self
            .shared
            .clock
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(path);
        Ok(())
    }

    /// Every request so far, in order of arrival.
    pub fn asked(&self) -> Vec<Asked> {
        self.shared
            .asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The turns no request has used yet (those that fit again aside): a
    /// test that ends with any left did not have the conversation it meant.
    pub fn unused(&self) -> Vec<usize> {
        let used = self
            .shared
            .used
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        (0..used.len())
            .filter(|&i| !used[i] && !self.shared.script.turns[i].again)
            .collect()
    }
}

impl Drop for Standin {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        // Wakes the accept loop, which then sees the stop.
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_millis(200));
    }
}

/// The scene clock's monotonic time in `path` (its first number).
fn scene_us(path: &Path) -> Option<u64> {
    std::fs::read_to_string(path)
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// A token from the system's random source.
pub fn fresh_token() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn serve(listener: &TcpListener, shared: &Arc<Shared>) {
    for stream in listener.incoming() {
        if shared.stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok(mut stream) = stream else { continue };
        let shared = shared.clone();
        let _ = std::thread::Builder::new()
            .name("model-standin-call".to_owned())
            .spawn(move || {
                // A caller that went away mid-answer is not the stand-in's
                // failure: it is often what the test is about.
                let _ = one(&mut stream, &shared);
            });
    }
}

struct Request {
    method: String,
    path: String,
    bearer: Option<String>,
    body: Vec<u8>,
}

fn one(stream: &mut TcpStream, shared: &Shared) -> io::Result<()> {
    let request = match read_request(stream, Instant::now() + REQUEST_WITHIN) {
        Ok(request) => request,
        Err(why) => return answer(stream, 400, &why),
    };
    if !same(request.bearer.as_deref().unwrap_or(""), &shared.token) {
        return answer(stream, 401, "this stand-in's token is needed");
    }
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", path) if path.ends_with("/models") => {
            let body =
                json!({"object": "list", "data": [{"id": shared.script.model, "object": "model"}]});
            whole(stream, 200, &body)
        }
        ("POST", path) if shared.chat_answers(path) => {
            let body: Value = match serde_json::from_slice(&request.body) {
                Ok(body) => body,
                Err(error) => return answer(stream, 400, &format!("not JSON: {error}")),
            };
            let last = Last::of(&body);
            // Whether the talk's words left anything undone: nothing, unless a turn is for that.
            if last.text.starts_with(UNDONE) && !shared.waits_for_undone() {
                let nothing = Turn {
                    say: "nothing".to_owned(),
                    ..Turn::default()
                };
                return reply(stream, shared, 0, &nothing, body["stream"] == true);
            }
            let Some(at) = shared.take(&last) else {
                let text: String = last.text.chars().take(120).collect();
                shared.keep(None, body);
                return answer(
                    stream,
                    500,
                    &format!("no scripted turn answers: {} {text:?}", last.role),
                );
            };
            let streamed = body["stream"] == true;
            shared.keep(Some(at), body);
            let turn = shared.script.turns[at].answering(&last);
            reply(stream, shared, at, &turn, streamed)?;
            shared.heard_whole(at);
            Ok(())
        }
        ("GET" | "POST", _) => answer(stream, 404, "only /chat/completions and /models"),
        _ => answer(stream, 405, "GET or POST"),
    }
}

/// Whether the caller hung up. It sends nothing after its request.
fn gone(stream: &TcpStream) -> io::Result<bool> {
    stream.set_nonblocking(true)?;
    let there = stream.peek(&mut [0u8; 1]);
    stream.set_nonblocking(false)?;
    match there {
        Ok(read) => Ok(read == 0),
        Err(error) => Ok(error.kind() != io::ErrorKind::WouldBlock),
    }
}

/// The scripted answer of turn `at`.
fn reply(
    stream: &mut TcpStream,
    shared: &Shared,
    at: usize,
    turn: &Turn,
    streamed: bool,
) -> io::Result<()> {
    if turn.silent {
        // Held open, answering nothing, until the caller goes or the
        // stand-in stops.
        stream.set_read_timeout(Some(SILENT_LOOK))?;
        let mut byte = [0u8; 1];
        while !shared.stop.load(Ordering::SeqCst) {
            match stream.read(&mut byte) {
                Ok(0) => return Ok(()),
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) => {}
                Err(e) => return Err(e),
            }
        }
        return Ok(());
    }
    if let Some(code) = turn.status {
        shared.wait(Duration::from_millis(turn.first_ms));
        return answer(stream, code, "a scripted failure");
    }
    let id = format!("standin-{at}");
    if !streamed {
        shared.wait(Duration::from_millis(turn.first_ms));
        let calls: Vec<Value> = turn
            .calls
            .iter()
            .enumerate()
            .map(|(i, call)| call_json(at, i, call, false))
            .collect();
        let mut message =
            json!({"role": "assistant", "content": (!turn.say.is_empty()).then_some(&turn.say)});
        if !calls.is_empty() {
            message["tool_calls"] = Value::Array(calls);
        }
        let body = json!({
            "id": id, "object": "chat.completion", "created": 0, "model": shared.script.model,
            "choices": [{"index": 0, "message": message, "finish_reason": finish(turn)}],
        });
        return whole(stream, 200, &body);
    }
    stream.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n",
    )?;
    stream.flush()?;
    let chunk = |delta: Value, finish: Option<&str>| {
        json!({
            "id": id, "object": "chat.completion.chunk", "created": 0, "model": shared.script.model,
            "choices": [{"index": 0, "delta": delta, "finish_reason": finish}],
        })
    };
    let mut events: Vec<(Duration, String)> = Vec::new();
    let mut wait = Duration::from_millis(turn.first_ms);
    for (i, word) in turn.say.split_inclusive(' ').enumerate() {
        let mut delta = json!({"content": word});
        if i == 0 {
            delta["role"] = json!("assistant");
        }
        events.push((wait, chunk(delta, None).to_string()));
        wait = Duration::from_millis(turn.every_ms);
    }
    for (i, call) in turn.calls.iter().enumerate() {
        let delta = json!({"tool_calls": [call_json(at, i, call, true)]});
        events.push((wait, chunk(delta, None).to_string()));
        wait = Duration::from_millis(turn.every_ms);
    }
    events.push((
        Duration::ZERO,
        chunk(json!({}), Some(finish(turn))).to_string(),
    ));
    events.push((Duration::ZERO, "[DONE]".to_owned()));
    // Each event at its own time from the answer's start (`Shared::until`).
    let since = shared.since();
    let mut at = Duration::ZERO;
    for (sent, (wait, data)) in events.into_iter().enumerate() {
        if turn.cut_after == Some(sent) {
            // Ends as a dropped connection does: no closing chunk.
            return stream.shutdown(std::net::Shutdown::Both);
        }
        at += wait;
        shared.until(&since, at);
        if turn.whole && gone(stream)? {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let event = format!("data: {data}\n\n");
        write!(stream, "{:x}\r\n{event}\r\n", event.len())?;
        stream.flush()?;
    }
    stream.write_all(b"0\r\n\r\n")?;
    stream.flush()
}

fn finish(turn: &Turn) -> &'static str {
    if turn.calls.is_empty() {
        "stop"
    } else {
        "tool_calls"
    }
}

/// A call as the API writes it: streamed with its index, its arguments as
/// a JSON string in both.
fn call_json(turn: usize, i: usize, call: &Call, streamed: bool) -> Value {
    let mut value = json!({
        "id": format!("call_{turn}_{i}"),
        "type": "function",
        "function": {"name": call.name, "arguments": call.arguments.to_string()},
    });
    if streamed {
        value["index"] = json!(i);
    }
    value
}

/// A stream read only until `until`: each read waits at most the time left.
struct Until<'a> {
    stream: &'a TcpStream,
    until: Instant,
}

impl Read for Until<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "the request took too long",
            ));
        }
        self.stream.set_read_timeout(Some(left))?;
        let mut stream = self.stream;
        stream.read(buffer)
    }
}

/// A request head and its body, within the bounds above and by `until`; why
/// not, in words.
fn read_request(stream: &TcpStream, until: Instant) -> Result<Request, String> {
    let reader = Until { stream, until };
    let mut reader = BufReader::new(reader.take((MOST_HEAD_BYTES + MOST_BODY_BYTES) as u64));
    let mut line = String::new();
    let mut head_bytes = 0usize;
    let mut read_line = |reader: &mut BufReader<_>, line: &mut String| -> Result<(), String> {
        line.clear();
        let n = reader.read_line(line).map_err(|e| format!("read: {e}"))?;
        head_bytes += n;
        if n == 0 || head_bytes > MOST_HEAD_BYTES {
            return Err("a request head that ends early or is too long".to_owned());
        }
        Ok(())
    };
    read_line(&mut reader, &mut line)?;
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return Err("no request line".to_owned());
    };
    let (method, path) = (
        method.to_owned(),
        target.split('?').next().unwrap_or("").to_owned(),
    );
    let (mut length, mut bearer) = (0usize, None);
    loop {
        read_line(&mut reader, &mut line)?;
        let header = line.trim_end_matches(['\r', '\n']);
        if header.is_empty() {
            break;
        }
        let Some((name, value)) = header.split_once(':') else {
            return Err("a header with no colon".to_owned());
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            length = value
                .parse()
                .map_err(|_| "a bad Content-Length".to_owned())?;
        } else if name.eq_ignore_ascii_case("authorization") {
            bearer = value
                .strip_prefix("Bearer ")
                .map(|token| token.trim().to_owned());
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err("a chunked request body is not read here".to_owned());
        } else if name.eq_ignore_ascii_case("content-encoding") {
            return Err("a compressed request body is not read here".to_owned());
        }
    }
    if length > MOST_BODY_BYTES {
        return Err(format!("a body over {MOST_BODY_BYTES} bytes"));
    }
    let mut body = vec![0; length];
    reader
        .read_exact(&mut body)
        .map_err(|e| format!("body: {e}"))?;
    Ok(Request {
        method,
        path,
        bearer,
        body,
    })
}

/// A whole JSON answer.
fn whole(stream: &mut TcpStream, status: u16, body: &Value) -> io::Result<()> {
    let body = body.to_string();
    // One write: a caller's first read then holds the whole head.
    let text = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        reason(status),
        body.len()
    );
    stream.write_all(text.as_bytes())?;
    stream.flush()
}

/// A short answer that is not the model's: an error, as the API words one.
fn answer(stream: &mut TcpStream, status: u16, why: &str) -> io::Result<()> {
    whole(stream, status, &json!({"error": {"message": why}}))
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Error",
    }
}

/// Whether `given` is `token`, in a time that does not depend on where they
/// first differ.
fn same(given: &str, token: &str) -> bool {
    let (a, b) = (given.as_bytes(), token.as_bytes());
    if a.len() != b.len() || b.is_empty() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests;
