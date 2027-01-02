//! The fast model, called once a line: an OpenAI-compatible streamed chat ([`ChatModel`]), the
//! one the voice's second route asks on a lamp, from the same settings file; or a script for
//! tests ([`Scripted`]).
use crate::door::Manner;
use pai_ipc::near::{self, Near, RELAY_HOST};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::mpsc;

/// One piece of the model's answer, in order. A channel that closes before [`Piece::Done`] or
/// [`Piece::Failed`] was cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    /// Every call the model asked for this round, once it has finished asking; before
    /// [`Piece::Done`].
    Calls(Vec<Call>),
    Done,
    /// A short reason, for the journal: never the model's words.
    Failed(String),
    /// The service's usage limit is reached (`usage_limit`): it answers again at this time, in
    /// seconds since 1970 UTC, if it said.
    UsageLimit(Option<i64>),
}

/// What a journal says of [`Piece::UsageLimit`], as any other status is told in
/// [`Piece::Failed`].
pub const USAGE_LIMIT_WHY: &str = "status 429: code=usage_limit";

/// One function call the model asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub id: String,
    pub name: String,
    /// The arguments object, `{}` when the model sent none. Null when it sent what is no object: nobody knows what it
    /// meant then, so nothing is done of it ([`crate::acts::unreadable`]).
    pub args: Value,
}

/// One request to the model: the conversation so far, in the chat wire's own message shape, and
/// the functions it may call (none: it may only speak).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ask {
    pub messages: Vec<Value>,
    pub tools: Vec<Value>,
    /// Which of the lamp's questions it is, for the journal: never anybody's words. Empty: its sizes alone say it.
    pub what: &'static str,
    /// The most tokens its answer can be, thinking included ([`Self::of`]). None: whoever asks gives it up by the clock.
    pub most: Option<u32>,
    /// How much of its system message, in bytes from the front, is the same at the next line too. 0: nobody says.
    pub stays: usize,
    /// The system message's parts by name and size in bytes, in order, for the journal ([`parted`]): never a word of
    /// them. Empty: nobody says.
    pub parts: Vec<(&'static str, usize)>,
}

/// The most tokens of an answer that is a word, with what may stand behind it.
pub const A_WORD: u32 = 100;
/// The most tokens of one of the talk's answers, what it gives its functions included.
pub const A_TALK: u32 = 8_000;
/// What a model may think before an answer, in tokens. It ends thinking that has no end, and nothing else: a question
/// thought about at length takes some hundred.
const THOUGHT_ABOUT: u32 = 4_000;

impl Ask {
    /// The first request for a line: the system message and the person's words.
    pub fn line(system: &str, words: &str, tools: Vec<Value>) -> Self {
        Self {
            messages: vec![
                json!({"role": "system", "content": system}),
                json!({"role": "user", "content": words}),
            ],
            tools,
            ..Self::default()
        }
    }

    /// It is the question `what`, and its answer has at most `most` tokens. Who asks knows both: some wait for their
    /// answer without a clock, and nobody else would end one that never does.
    pub fn of(mut self, what: &'static str, most: u32) -> Self {
        self.what = what;
        self.most = Some(THOUGHT_ABOUT + most);
        self
    }
}

/// What is called when a service has taken a question ([`Model::ask_telling`]), with its model's name.
pub type Taken = Arc<dyn Fn(&str) + Send + Sync>;

/// Which models answered, by the names they took the questions of one answer under ([`Taken`]).
#[derive(Clone, Default)]
pub struct By(Arc<Mutex<Vec<String>>>);

impl By {
    /// To be called as a model takes one of the answer's questions.
    pub fn taken(&self) -> Taken {
        let by = self.clone();
        Arc::new(move |model: &str| by.held().push(model.to_owned()))
    }

    /// Each once, in the order they first took one: more than one when one behind another had to.
    pub fn models(&self) -> Vec<String> {
        let mut models: Vec<String> = Vec::new();
        for model in self.held().iter().filter(|model| !model.is_empty()) {
            if !models.contains(model) {
                models.push(model.clone());
            }
        }
        models
    }

    /// The one that took the last question.
    pub fn last(&self) -> Option<String> {
        self.held()
            .last()
            .filter(|model| !model.is_empty())
            .cloned()
    }

    fn held(&self) -> MutexGuard<'_, Vec<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The model: asked once a round, the answer's text and calls out as they are written.
pub trait Model: Send + Sync + 'static {
    /// Starts the ask on the current runtime and gives its pieces.
    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece>;

    /// The same, and `taken` is called as the service says that it has the question, before a word of its answer: what
    /// tells a slow model from one that isn't there. One that can't say so has it as it is asked.
    fn ask_telling(&self, ask: Ask, taken: Taken) -> mpsc::Receiver<Piece> {
        taken(&self.name());
        self.ask(ask)
    }

    /// The model that would answer now, by its name, for the record of what was asked and for who asks
    /// which it is ([`crate::status::runs_on`]). Empty when there is none to name.
    fn name(&self) -> String {
        String::new()
    }

    /// Whether that one is a person's own, by the key they gave.
    fn by_their_key(&self) -> bool {
        false
    }

    /// Whether the model called `by` is asked what its words left undone ([`Manner::no_look_back`]).
    fn looks_back(&self, _by: &str) -> bool {
        true
    }
}

/// The most the first piece of an answer is waited for, the request included. A ceiling, not the
/// target: the target is a first word at about two seconds (decision 7).
pub const FIRST_WITHIN: Duration = Duration::from_secs(8);
/// The most the relay's nearer server is waited for to begin an answer before the same ask goes to the relay's own
/// address, which then has [`FIRST_WITHIN`] as before. On Nova (#13112, 31 Dec) the talk's heads came at 755 ms p50 and
/// 1181 ms p90; a dead nearer one held a line 4 s first ([`crate::own::OWN_HEAD_WITHIN`], the person's model's bound):
/// headers at 5812 ms. The first word's target is about 2 s (decision 7).
pub const NEAR_HEAD_WITHIN: Duration = Duration::from_secs(2);
/// The most one later piece is waited for.
pub const NEXT_WITHIN: Duration = Duration::from_secs(10);
/// The temperature a reply to a person is asked at, as the voice's reply chats ask it.
pub const REPLY_TEMPERATURE: f64 = 0.3;
/// The most an answer's body is read past its `[DONE]`, for its connection to be kept.
pub const BODY_END_WITHIN: Duration = Duration::from_secs(2);
/// A connection idle this long is opened again ahead of a line ([`ChatModel::warm`]): the
/// client keeps an idle one 25 s.
pub const WARM_AFTER: Duration = Duration::from_secs(20);
/// Nothing came for this long on a connection an answer is awaited on: HTTP/2's own ping goes out.
pub const THERE_AFTER: Duration = Duration::from_secs(1);
/// The most the ping's answer is waited for: then the connection is gone, whatever the model does.
pub const THERE_WITHIN: Duration = Duration::from_secs(2);
/// The most tokens DeepSeek's chat takes as an answer's length, as `pai-cloud` says it
/// (`hermes_llm::messages::MOST_TOKENS`): it refuses a question that names more.
const MOST_TAKEN: u32 = 8_192;
/// The most bytes of one line of an answer's stream: past it, it is none that ends.
const MOST_LINE_BYTES: usize = 1 << 20;
/// What [`Piece::Failed`] says of an answer that was longer than it can be.
pub const TOO_LONG: &str = "longer than it can be";
/// The most bytes of a settings file, as the voice reads it.
const MOST_SETTINGS_BYTES: u64 = 16_384;
/// The model DeepSeek's route asks when the settings name none, as the voice's.
pub const DEEPSEEK_MODEL: &str = "deepseek-flash";
/// The most bytes of a key file.
const MOST_KEY_BYTES: u64 = 4_096;

/// A private file's bytes: refused if it is a link, owned by another user than this process's
/// or root, has any of `refused_mode`'s bits, or is past `most` bytes.
pub(crate) fn read_private(path: &Path, most: u64, refused_mode: u32) -> io::Result<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let refused = |why: &str| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{}: {why}", path.display()),
        )
    };
    // A file that isn't there, or can't be opened, is named: on a lamp with no
    // account the key file isn't there, and "No such file or directory" alone
    // took a source read to find (Bench M2 b on #11876). Its path, never its
    // contents.
    let named =
        |error: io::Error| io::Error::new(error.kind(), format!("{}: {error}", path.display()));
    if std::fs::symlink_metadata(path)
        .map_err(named)?
        .file_type()
        .is_symlink()
    {
        return Err(refused("a link, not the file itself"));
    }
    // O_NOFOLLOW: a link put in its place between the look and the open is refused too.
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(path)
        .map_err(named)?;
    let meta = file.metadata()?;
    let me = rustix::process::geteuid().as_raw();
    if meta.uid() != me && meta.uid() != 0 {
        return Err(refused("owned by another user"));
    }
    if meta.mode() & refused_mode != 0 {
        return Err(refused("open to others: chmod 600"));
    }
    if !meta.is_file() || meta.len() > most {
        return Err(refused("not a small file"));
    }
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The fields of the second route's settings file (`docs/second-voice.md`, "The configuration")
/// the mind reads. The others are the voice's and are passed over.
#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    pub llm_base_url: String,
    pub llm_model: String,
    pub llm_credential_file: std::path::PathBuf,
    #[serde(default)]
    pub llm_extra: Map<String, Value>,
    #[serde(default)]
    pub deepseek_model: Option<String>,
    #[serde(default)]
    pub deepseek_base_url: Option<String>,
}

/// Where the fast model is asked, with what and how.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    /// `.../chat/completions`.
    pub url: String,
    pub model: String,
    /// Fields every request also carries.
    pub extra: Map<String, Value>,
    /// DeepSeek's route, as the voice's `PAI_SECOND_CHAT=deepseek` reaches it.
    pub deepseek: bool,
}

/// An OpenAI-compatible base as the voice takes it: the relay's `.../ai` gains `/v1`.
fn openai_base(url: &str) -> String {
    let base = url.trim_end_matches('/');
    if base.contains(RELAY_HOST) && base.ends_with("/ai") {
        format!("{base}/v1")
    } else {
        base.to_owned()
    }
}

/// Whether `url` is `https`, or plain `http` to a loopback literal (a stand-in on the same
/// machine).
pub fn allowed_url(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or_default();
    if host.contains('@') {
        return false;
    }
    let name = if let Some(v6) = host.strip_prefix('[') {
        v6.split(']').next().unwrap_or_default()
    } else {
        host.rsplit_once(':').map_or(host, |(name, _)| name)
    };
    name.parse::<std::net::IpAddr>()
        .is_ok_and(|ip| ip.is_loopback())
}

impl Settings {
    /// Read as the voice reads its private files: not a link, its owner this process's user or
    /// root, written by its owner alone, and small. A file that doesn't parse is refused by
    /// where, never with serde's words, which can quote a value.
    pub fn read(path: &Path) -> io::Result<Self> {
        let text = read_private(path, MOST_SETTINGS_BYTES, 0o022)?;
        serde_json::from_slice(&text).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{}: not the second route's settings (line {}, column {})",
                    path.display(),
                    error.line(),
                    error.column()
                ),
            )
        })
    }

    /// The fast model as the voice's second route reaches it on a lamp: DeepSeek through the
    /// relay (`deepseek_base_url`, or the relay's own DeepSeek when `llm_base_url` is the
    /// relay's), thinking off; otherwise the configured chat (`llm_*`). Asked at
    /// [`REPLY_TEMPERATURE`], with `llm_extra`.
    pub fn route(&self) -> io::Result<Route> {
        let llm = openai_base(&self.llm_base_url);
        let deepseek_base = self.deepseek_base_url.clone().or_else(|| {
            (llm.contains(RELAY_HOST) && llm.ends_with("/ai/v1")).then(|| format!("{llm}/deepseek"))
        });
        let mut extra = self.llm_extra.clone();
        let (base, model, deepseek) = match deepseek_base {
            Some(base) => {
                extra.insert("thinking".into(), json!({"type": "disabled"}));
                let model = self
                    .deepseek_model
                    .clone()
                    .unwrap_or_else(|| DEEPSEEK_MODEL.to_owned());
                (openai_base(&base), model, true)
            }
            None => (llm, self.llm_model.clone(), false),
        };
        extra.insert("temperature".into(), json!(REPLY_TEMPERATURE));
        for field in ["model", "messages", "stream", "tools", "tool_choice"] {
            extra.remove(field);
        }
        if !allowed_url(&base) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the model's address must be https (or plain http on loopback)",
            ));
        }
        Ok(Route {
            url: format!("{base}/chat/completions"),
            model,
            extra,
            deepseek,
        })
    }

    /// The key, from its file: the owner's alone, as the voice requires of its settings.
    pub fn key(&self) -> io::Result<String> {
        self.key_unless(0o077)
    }

    /// The key from `key_file`, or from the file the settings name when there is none.
    pub fn key_in(&mut self, key_file: Option<&Path>) -> io::Result<String> {
        match key_file {
            // systemd's copy for a unit's own user can be root's file with the user named beside
            // it (an ACL), which shows as read by its group (0440): the folder is that user's
            // alone. Never one others may read or its group may write.
            Some(key_file) => {
                self.llm_credential_file = key_file.to_path_buf();
                self.key_unless(0o037)
            }
            None => self.key(),
        }
    }

    /// The key, unless its file has any of `refused_mode`'s bits.
    fn key_unless(&self, refused_mode: u32) -> io::Result<String> {
        let bytes = read_private(&self.llm_credential_file, MOST_KEY_BYTES, refused_mode).map_err(
            |error| {
                io::Error::new(
                    error.kind(),
                    format!("the model's key file (llm_credential_file in the settings), {error}"),
                )
            },
        )?;
        let key = String::from_utf8(bytes)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the key file is not text"))?;
        let key = key.trim().to_owned();
        if key.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the key file is empty",
            ));
        }
        Ok(key)
    }
}

/// The client and its connection. Over HTTP/2 every ask shares the one, so a dead one would take the
/// asks after it too: one that didn't answer is left ([`ChatModel::leave`]), as HTTP/1.1 closes it.
struct Connected {
    client: reqwest::Client,
    /// Makes another.
    connect: fn() -> io::Result<reqwest::Client>,
    /// How many were left before it.
    nth: u64,
}

/// This model at the relay's nearer server, while there is one ([`ChatModel::follow`]).
#[derive(Default)]
struct Nearer {
    near: Near,
    /// Where it was named last, and the same model asked there, on a connection of its own.
    chat: Option<(String, ChatModel)>,
}

/// Whether a service refuses to be asked at all, or says nothing ([`ChatModel::is_out`]).
#[derive(Default)]
struct Out {
    now: Mutex<Option<&'static str>>,
    /// How many questions it had a word on: whoever waits in vain knows by it whether others were answered meanwhile.
    heads: AtomicU64,
    /// Somebody is finding out whether it still does.
    asked: AtomicBool,
}

/// Whether `status` is the service's word on being asked, by this lamp or now, and not on what was asked: the next question
/// would have the same answer. A 429 isn't kept: it may be the usage limit, which each one who asks is told of
/// ([`usage_limit`]).
fn is_shut(status: u16) -> bool {
    status == 402 || near::fails(status)
}

/// Asked, and nothing came: neither a word nor that there is no connection.
const SILENT: &str = "no answer in time";

/// An answer's head, or why there is none.
type Head = Result<reqwest::Response, &'static str>;

/// The fast model over an OpenAI-compatible streamed chat completion: one request a line, with
/// no tools, its text read as it is written.
#[derive(Clone)]
pub struct ChatModel {
    client: Arc<Mutex<Connected>>,
    route: Arc<Route>,
    authorization: Arc<String>,
    /// When the connection was last used, by an answer or a warm.
    last_used: Arc<Mutex<Option<std::time::Instant>>>,
    /// Whether a refusal says the service's reason ([`refusal`]) after its status.
    refusals: bool,
    /// The most the answer's head is waited for.
    head_within: Duration,
    nearer: Arc<Mutex<Nearer>>,
    /// This is the nearer one of another.
    is_nearer: bool,
    /// Another model behind this one ([`Self::then`]).
    next: Option<Arc<ChatModel>>,
    /// Another model is asked where this one gives no answer, by [`Self::then`] or by whoever has it [`Self::alone`].
    not_the_last: bool,
    /// Every clone's own, at any temperature.
    out: Arc<Out>,
    /// Told at each answer that begins, for [`Self::next_answer`].
    answered: Arc<tokio::sync::Notify>,
    /// What is different with it ([`Self::in_the_manner`]).
    manner: Arc<Manner>,
    /// [`Self::the_lamps_own`]. Not a person's own: services differ in the fields' names, and some refuse the other's.
    lamps_own: bool,
}

fn tls() -> io::Result<rustls::ClientConfig> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| io::Error::other("TLS setup"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    // The talk and the questions beside it go out together: over HTTP/2 none of them opens a
    // connection of its own. A service without it takes HTTP/1.1.
    tls.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(tls)
}

fn connecting() -> io::Result<reqwest::ClientBuilder> {
    Ok(reqwest::Client::builder()
        .tls_backend_preconfigured(tls()?)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .read_timeout(NEXT_WITHIN)
        // A connection kept warm between lines, as the voice's chat keeps one.
        .pool_idle_timeout(Duration::from_secs(25))
        .pool_max_idle_per_host(1)
        // A connection gone without a word (the wifi) would hold every ask on it for as long as an
        // answer may take. While one is waited for, the service is asked whether it is there.
        .http2_keep_alive_interval(THERE_AFTER)
        .http2_keep_alive_timeout(THERE_WITHIN))
}

fn connect() -> io::Result<reqwest::Client> {
    (connecting()?.build()).map_err(|_| io::Error::other("the model's client"))
}

impl ChatModel {
    /// From the second route's settings file.
    pub fn from_config(path: &Path) -> io::Result<Self> {
        Self::from_config_keyed(path, None)
    }

    /// From the second route's settings file, with the key from `key_file` in place of the file
    /// the settings name: on a lamp both are the unit's credentials (systemd's copies, readable by
    /// the mind's own user), while the settings name the voice's root-only key.
    pub fn from_config_keyed(path: &Path, key_file: Option<&Path>) -> io::Result<Self> {
        let mut settings = Settings::read(path)?;
        let key = settings.key_in(key_file)?;
        Ok(Self::new(settings.route()?, &key)?.the_lamps_own())
    }

    pub fn new(route: Route, key: &str) -> io::Result<Self> {
        Self::connecting(route, key, connect)
    }

    fn connecting(
        route: Route,
        key: &str,
        connect: fn() -> io::Result<reqwest::Client>,
    ) -> io::Result<Self> {
        Ok(Self {
            client: Arc::new(Mutex::new(Connected {
                client: connect()?,
                connect,
                nth: 0,
            })),
            route: Arc::new(route),
            authorization: Arc::new(format!("Bearer {key}")),
            last_used: Arc::default(),
            refusals: false,
            head_within: FIRST_WITHIN,
            is_nearer: false,
            nearer: Arc::default(),
            next: None,
            not_the_last: false,
            answered: Arc::default(),
            out: Arc::default(),
            manner: Arc::default(),
            lamps_own: false,
        })
    }

    /// The lamp's own service: it is told how long an answer can be (`max_tokens`), as well as held to it, and is asked
    /// how many tokens it took (`stream_options`), which some tell only then.
    pub(crate) fn the_lamps_own(mut self) -> Self {
        self.lamps_own = true;
        self
    }

    /// Asked as its line in the door says.
    pub fn in_the_manner(mut self, manner: Manner) -> Self {
        self.manner = Arc::new(manner);
        self
    }

    /// `ask`'s messages and functions as this model's server takes them: a function that one keeps for itself has its
    /// other name there, in every place that names it. On the relay's Qwen route a `web_search` never comes back as a
    /// call: the server searches the web by itself (core-loop-m2 on #12992, 27 Dec). And behind the last thing said to it
    /// stands what its line says there: our Qwen, its thinking off, wrote its thoughts as the answer in 21 of 40 deeds and
    /// 14 of 42, and side by side with `/no_think` there in 0 and 2.
    fn in_its_names(&self, ask: &Ask) -> (Vec<Value>, Vec<Value>) {
        let (mut messages, mut tools) = (ask.messages.clone(), ask.tools.clone());
        if self.lamps_own {
            cut_where_it_moves(&mut messages, ask.stays);
        }
        for (ours, theirs) in &self.manner.names {
            let offered = |tool: &Value| tool["function"]["name"] == ours.as_str();
            if tools.iter().any(offered) {
                let all = messages.iter_mut().chain(&mut tools);
                all.for_each(|one| rename(one, ours, theirs));
            }
        }
        let said = (messages.iter_mut().rev()).find(|one| one["role"] == "user");
        if let (Some(word), Some(said), false) = (&self.manner.behind, said, tools.is_empty()) {
            let row = format!("\n{word}");
            match &mut said["content"] {
                Value::String(text) => text.push_str(&row),
                // Words beside a picture.
                Value::Array(parts) => parts.push(json!({"type": "text", "text": row})),
                _ => {}
            }
        }
        (messages, tools)
    }

    /// The calls it made, by our names.
    fn in_our_names(&self, mut asked: Piece) -> Piece {
        if let Piece::Calls(calls) = &mut asked {
            for call in calls {
                let mut names = self.manner.names.iter();
                if let Some((ours, _)) = names.find(|(_, theirs)| **theirs == call.name) {
                    call.name.clone_from(ours);
                }
            }
        }
        asked
    }

    /// `next` stands behind this one: a question this one gives no answer to is asked of it, at once and as it is
    /// ([`Self::gives_way`]). Not the same model at the same address, which has nothing else to say.
    pub fn then(mut self, next: Self) -> Self {
        let same = next.route.url == self.route.url && next.route.model == self.route.model;
        self.next = (!same).then(|| Arc::new(next));
        self.not_the_last = !same;
        self
    }

    /// This one with none behind it, for whoever asks the next one in words of its own.
    pub fn alone(mut self) -> Self {
        self.next = None;
        self
    }

    /// This one gave no answer, for `why`, and nothing of one was handed on: the one behind it answers by `tx` in its
    /// place. With none there, `why` is told. The next question is asked of this one first, unless it is [`Self::out`].
    async fn gives_way(&self, ask: Ask, why: String, taken: Taken, tx: mpsc::Sender<Piece>) {
        let Some(next) = &self.next else {
            let _ = tx.send(Piece::Failed(why)).await;
            return;
        };
        eprintln!(
            "pai-mind: {} gave no answer ({why}): {} is asked the same",
            self.told(),
            next.told()
        );
        let mut answer = next.ask_telling(ask, taken);
        loop {
            let piece = tokio::select! {
                piece = answer.recv() => piece,
                () = tx.closed() => return,
            };
            let Some(piece) = piece else { return };
            if tx.send(piece).await.is_err() {
                return;
            }
        }
    }

    /// It refused the last question it was asked, whatever was asked ([`is_shut`]), or said nothing to it, and somebody else is
    /// there to answer: which of the two. So the next one isn't kept waiting for the same: it goes past it at once.
    fn out(&self) -> Option<&'static str> {
        let out = self.out.now.lock().unwrap_or_else(PoisonError::into_inner);
        out.filter(|_| self.not_the_last)
    }

    fn is_out(&self) -> bool {
        self.out().is_some()
    }

    /// From now on it is `out`, or isn't. What it was until then.
    fn turns(&self, out: Option<&'static str>) -> Option<&'static str> {
        let mut now = self.out.now.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *now, out)
    }

    /// Its word on being asked, in an answer's head.
    fn said(&self, status: u16) {
        self.out.heads.fetch_add(1, Ordering::SeqCst);
        let out = is_shut(status).then_some("refused before");
        if self.turns(out) != out && self.not_the_last {
            let now = if out.is_some() {
                "refuses to be asked: the next questions go past it until it takes one again"
            } else {
                "takes questions again"
            };
            eprintln!("pai-mind: {} {now} (status {status})", self.told());
        }
    }

    /// It said nothing, for `why`, to a question that was asked when it had had a word on `heads` of them. If it has had one on
    /// another since, that one question was lost, and it is there.
    fn said_nothing(&self, heads: u64, why: &str) {
        if self.out.heads.load(Ordering::SeqCst) != heads {
            eprintln!(
                "pai-mind: {}: a question got no answer, though others were answered meanwhile: it keeps its place",
                self.told()
            );
            return;
        }
        let out = Some("silent before");
        if self.turns(out) != out && self.not_the_last {
            eprintln!(
                "pai-mind: {} says nothing ({why}): the next questions go past it until it answers one again",
                self.told()
            );
        }
    }

    /// While it is out, a question that goes past it is asked of it all the same, beside the answer, one at a time. Nobody
    /// reads what it says but the head.
    fn asks_whether_it_is_back(&self, body: String) {
        if self.out.asked.swap(true, Ordering::SeqCst) {
            return;
        }
        let own = self.clone();
        tokio::spawn(async move {
            if let Some((_, Ok(head), _)) = own.answers(&body, || false).await {
                own.said(head.status().as_u16());
            }
            own.out.asked.store(false, Ordering::SeqCst);
        });
    }

    /// A refusal's reason is the status and the service's reason ([`refusal`]), for a program
    /// whose journal may say it (`pai-thought`). Without it, the status alone, as `pai-mind`
    /// says it.
    pub fn telling_refusals(mut self) -> Self {
        self.refusals = true;
        self
    }

    /// Whether `other` is this chat, one a clone of the other.
    pub(crate) fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.route, &other.route)
    }

    /// The same model on the same connections, asked at `temperature`, and so the one behind it.
    pub fn at_temperature(mut self, temperature: f64) -> Self {
        let next = self.next.take();
        self.next = next.map(|next| Arc::new(ChatModel::clone(&next).at_temperature(temperature)));
        let mut route = Route::clone(&self.route);
        route.extra.insert("temperature".into(), json!(temperature));
        self.route = Arc::new(route);
        self
    }

    /// The same model on the same connections, thinking a little before it answers, as [`crate::route::thinking_first`]: not told
    /// how much, this one's own way is a lot. None where nobody knows how it is told to: a model of
    /// their own may refuse the field.
    pub fn thinking(mut self) -> Option<Self> {
        if !self.route.deepseek {
            return None;
        }
        let mut route = Route::clone(&self.route);
        route
            .extra
            .insert("thinking".into(), json!({"type": "enabled"}));
        route.extra.insert("reasoning_effort".into(), json!("low"));
        self.route = Arc::new(route);
        Some(self)
    }

    /// The answer's head waited for at most `within`, for a model another one stands behind.
    pub fn head_within(mut self, within: Duration) -> Self {
        self.head_within = within;
        self
    }

    /// The model, for the journal: its name and which route, never an address or key.
    pub fn told(&self) -> String {
        format!(
            "{} ({}{})",
            self.route.model,
            if self.is_nearer {
                "the relay's nearer server, "
            } else {
                ""
            },
            if self.route.deepseek {
                "DeepSeek's route"
            } else {
                "llm"
            }
        )
    }

    /// Whether it is asked on the relay's route to the talk's model: only then does the nearer one take its place.
    pub fn is_the_talks(&self) -> bool {
        let base = self.route.url.strip_suffix("/chat/completions");
        base.is_some_and(near::is_the_talks)
    }

    /// From now on this model and every clone of it is asked at the server `near` names, while it names one. The model
    /// behind it has a route of its own, and stays there.
    pub fn follow(&self, near: Near) {
        self.nearest().near = near;
    }

    fn nearest(&self) -> MutexGuard<'_, Nearer> {
        self.nearer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The same model at `url`, with this one standing behind it.
    fn at(&self, url: String) -> io::Result<Self> {
        let connect = {
            let connected = self.client.lock().unwrap_or_else(|held| held.into_inner());
            connected.connect
        };
        Ok(Self {
            client: Arc::new(Mutex::new(Connected {
                client: connect()?,
                connect,
                nth: 0,
            })),
            route: Arc::new(Route {
                url,
                ..Route::clone(&self.route)
            }),
            last_used: Arc::default(),
            head_within: NEAR_HEAD_WITHIN,
            nearer: Arc::default(),
            is_nearer: true,
            // What it was silent to says nothing of the relay's own address, which is there to answer in its place.
            out: Arc::default(),
            not_the_last: true,
            ..self.clone()
        })
    }

    /// The nearer one, while one is named.
    fn nearer(&self) -> Option<Self> {
        let mut nearest = self.nearest();
        let base = nearest.near.now()?;
        if nearest.chat.as_ref().is_none_or(|(at, _)| *at != base) {
            let chat = self.at(format!("{}/chat/completions", openai_base(&base)));
            nearest.chat = Some((base, chat.ok()?));
        }
        nearest.chat.as_ref().map(|(_, chat)| chat.clone())
    }

    /// The nearer one, unless it [`Self::is_out`].
    fn there(&self) -> Option<Self> {
        self.nearer().filter(|nearer| !nearer.is_out())
    }

    /// Which of the two answers, the nearer one or this, with its head: none when nobody waits for it
    /// any more.
    async fn answers(&self, body: &str, gone: impl Fn() -> bool) -> Option<(Self, Head, u64)> {
        if let Some(nearer) = self.nearer() {
            if nearer.is_out() {
                nearer.asks_whether_it_is_back(body.to_owned());
            } else {
                let heads = nearer.out.heads.load(Ordering::SeqCst);
                let (head, nth) = nearer.head(body, &gone).await;
                // Whatever kept it from answering, a lost connection or a refusal too, the next question finds out whether it
                // is over: no reason to go the longer way until the relay is asked again.
                match &head {
                    Ok(answer) => {
                        let status = answer.status().as_u16();
                        nearer.said(status);
                        if !near::fails(status) {
                            return Some((nearer, head, nth));
                        }
                    }
                    Err(why) => nearer.said_nothing(heads, why),
                }
                if gone() {
                    return None;
                }
            }
        }
        let (head, nth) = self.head(body, gone).await;
        Some((self.clone(), head, nth))
    }

    /// One ask sent, and the answer's head waited for; and the connection it was asked on. `gone`:
    /// nobody waits for the answer any more.
    async fn head(&self, body: &str, gone: impl Fn() -> bool) -> (Head, u64) {
        let (client, mut nth) = self.connected();
        let send = |client: reqwest::Client| {
            client
                .post(self.route.url.as_str())
                .header("content-type", "application/json")
                .header("authorization", self.authorization.as_str())
                .body(body.to_owned())
                .send()
        };
        let asked = async {
            match send(client).await {
                // The connection was gone, not the service: asked once more, on a new one.
                Err(error) if !error.is_connect() && !gone() => {
                    self.leave(nth);
                    let (client, next) = self.connected();
                    nth = next;
                    send(client).await
                }
                answer => answer,
            }
        };
        let head = tokio::time::timeout(self.head_within, asked).await;
        let head = match head {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(_)) => Err("transport"),
            Err(_) => Err(SILENT),
        };
        if head.is_err() {
            self.leave(nth);
        }
        (head, nth)
    }

    /// The client to ask with, and which it is.
    fn connected(&self) -> (reqwest::Client, u64) {
        let connected = self.client.lock().unwrap_or_else(|held| held.into_inner());
        (connected.client.clone(), connected.nth)
    }

    /// The `nth` connection gave no answer: the next ask opens another. An answer still coming on it
    /// comes to its end.
    fn leave(&self, nth: u64) {
        let mut connected = self.client.lock().unwrap_or_else(|held| held.into_inner());
        // Asks that went out together leave it once.
        if connected.nth == nth
            && let Ok(client) = (connected.connect)()
        {
            connected.client = client;
            connected.nth += 1;
        }
    }

    fn used(&self) {
        if let Ok(mut last) = self.last_used.lock() {
            *last = Some(std::time::Instant::now());
        }
    }

    /// Whether the connection has been idle past [`WARM_AFTER`], or never opened.
    pub fn cold(&self) -> bool {
        self.there().as_ref().unwrap_or(self).idle()
    }

    fn idle(&self) -> bool {
        self.last_used
            .lock()
            .map(|last| last.is_none_or(|at| at.elapsed() >= WARM_AFTER))
            .unwrap_or(true)
    }

    /// Opens the connection ahead of a line, as the voice warms its chat: one `GET` of the
    /// service's `models` beside its chat, its answer read and let go. Its status doesn't
    /// matter; the connection (TLS included) is what is kept.
    /// Whether the model answers at all, asked once at start the way [`Self::warm`] asks: the
    /// HTTP status it gave, or why there was none. For the journal and the trial's check: never
    /// the address or the key. It goes where an ask goes: to the nearer server while one is named.
    pub async fn reach(&self) -> Result<u16, &'static str> {
        self.there().as_ref().unwrap_or(self).reached().await
    }

    /// The model behind this one, when there is one.
    pub fn behind(&self) -> Option<Arc<Self>> {
        self.next.clone()
    }

    /// The next answer to an ask, from now on. After a power cut the lamp is up before its network is, so what [`Self::reach`] says at
    /// start may be over with the first line (E26 on #13122, 29 Dec).
    pub fn next_answer(&self) -> impl Future<Output = ()> + Send + use<> {
        Arc::clone(&self.answered).notified_owned()
    }

    async fn reached(&self) -> Result<u16, &'static str> {
        let url = self
            .route
            .url
            .strip_suffix("/chat/completions")
            .map(|base| format!("{base}/models"))
            .ok_or("no address")?;
        self.used();
        let (client, nth) = self.connected();
        let request = client
            .get(url)
            .header("authorization", self.authorization.as_str());
        let answer = tokio::time::timeout(FIRST_WITHIN, request.send()).await;
        if !matches!(answer, Ok(Ok(_))) {
            self.leave(nth);
        }
        match answer {
            Err(_) => Err(SILENT),
            Ok(Err(error)) if error.is_connect() => Err("no connection"),
            Ok(Err(_)) => Err("the request failed"),
            Ok(Ok(response)) => Ok(response.status().as_u16()),
        }
    }

    /// The nearer one's, when there is one: if it gives no answer this one's, before the line ends.
    pub async fn warm(&self) {
        if let Some(nearer) = self.there() {
            let heads = nearer.out.heads.load(Ordering::SeqCst);
            match nearer.open().await {
                Ok(()) => return,
                Err(why) => nearer.said_nothing(heads, why),
            }
        }
        let _ = self.open().await;
    }

    async fn open(&self) -> Result<(), &'static str> {
        let url = self.route.url.strip_suffix("/chat/completions");
        let url = url
            .map(|base| format!("{base}/models"))
            .ok_or("no address")?;
        self.used();
        let (client, nth) = self.connected();
        let request = client
            .get(url)
            .header("authorization", self.authorization.as_str());
        // The warming opens a cold connection (DNS, TCP, TLS) as well as asking: the nearer one keeps the 4 s it had, as
        // [`NEAR_HEAD_WITHIN`] is measured on an ask's head on a warm one, and a warming that runs out marks it silent.
        let within = if self.is_nearer {
            crate::own::OWN_HEAD_WITHIN
        } else {
            self.head_within
        };
        let mut response = match tokio::time::timeout(within, request.send()).await {
            Ok(Ok(response)) => response,
            none => {
                self.leave(nth);
                return Err(none.map_or(SILENT, |_| "no connection"));
            }
        };
        let _ = tokio::time::timeout(BODY_END_WITHIN, async {
            while let Ok(Some(_)) = response.chunk().await {}
        })
        .await;
        Ok(())
    }

    /// The request's body: the messages and functions, streamed.
    pub fn body(&self, ask: &Ask) -> Value {
        let mut body = self.route.extra.clone();
        body.insert("model".into(), json!(self.route.model));
        body.insert("stream".into(), json!(true));
        // A length past what a service takes at all is refused, with the question: such an answer is held to it here alone.
        let most = ask.most.filter(|most| *most <= MOST_TAKEN);
        if self.lamps_own {
            body.entry("stream_options")
                .or_insert(json!({"include_usage": true}));
        }
        if let (true, Some(most)) = (self.lamps_own, most) {
            body.entry("max_tokens").or_insert(json!(most));
        }
        let (messages, tools) = self.in_its_names(ask);
        body.insert("messages".into(), Value::Array(messages));
        if !tools.is_empty() {
            body.insert("tools".into(), Value::Array(tools));
        }
        Value::Object(body)
    }
}

/// `ours` replaced by `theirs` in every text of `value`.
fn rename(value: &mut Value, ours: &str, theirs: &str) {
    match value {
        Value::String(text) if text.contains(ours) => *text = text.replace(ours, theirs),
        Value::Array(all) => all.iter_mut().for_each(|one| rename(one, ours, theirs)),
        Value::Object(all) => all.values_mut().for_each(|one| rename(one, ours, theirs)),
        _ => {}
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// The longest `retry-after` taken as a time to say: past it, none is.
const MOST_RETRY_AFTER: i64 = 30 * 86_400;

/// Whether a 429's `body` names the relay's usage limit (#7346), and when it ends: its
/// `reset_at`, else `retry_after` seconds from `now`, if it said. None for any other refusal, as a
/// burst's. The voice reads its own chat's refusals the same way (`second_provider/net.rs`).
fn usage_limit(body: &[u8], retry_after: Option<i64>, now: i64) -> Option<Option<i64>> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let error = &value.get(0).unwrap_or(&value)["error"];
    (error["code"] == "usage_limit").then(|| {
        let reset = error["reset_at"].as_str().and_then(pai_local_time::unix_of);
        let after = retry_after.filter(|after| (0..=MOST_RETRY_AFTER).contains(after));
        reset.or_else(|| after.map(|after| now + after))
    })
}

/// The most bytes of a refusal's reason.
pub const REFUSAL_MOST: usize = 300;

/// A refused request's reason, from the service's answer `body`: its error's `type`, `code`,
/// `param` and `message` when it is OpenAI's JSON form (never the request's text), else the
/// body's start; printable ASCII only, at most [`REFUSAL_MOST`] bytes.
pub fn refusal(body: &[u8]) -> String {
    let parsed: Option<Value> = serde_json::from_slice(body).ok();
    let error = parsed.as_ref().map(|json| match json.get("error") {
        Some(Value::String(said)) => json!({ "message": said }),
        Some(error) => error.clone(),
        None => json.clone(),
    });
    let text = match &error {
        Some(error) if error.is_object() => ["type", "code", "param", "message", "detail"]
            .iter()
            .filter_map(|field| match error.get(*field) {
                Some(Value::String(said)) => Some(format!("{field}={said}")),
                Some(Value::Null) | None => None,
                Some(other) => Some(format!("{field}={other}")),
            })
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::from_utf8_lossy(body).into_owned(),
    };
    let mut told = String::new();
    for c in text.chars() {
        let c = if c.is_ascii_graphic() { c } else { ' ' };
        if c == ' ' && (told.is_empty() || told.ends_with(' ')) {
            continue;
        }
        if told.len() + 1 > REFUSAL_MOST {
            break;
        }
        told.push(c);
    }
    told.trim_end().to_owned()
}

/// One line of a server-sent event stream: its text, the end, or nothing to say.
pub fn data_piece(data: &str) -> Option<Piece> {
    if data == "[DONE]" {
        return Some(Piece::Done);
    }
    let chunk: Value = serde_json::from_str(data).ok()?;
    let choice = &chunk["choices"][0];
    match choice["delta"]["content"].as_str() {
        Some(text) if !text.is_empty() => Some(Piece::Text(text.to_owned())),
        _ if choice["finish_reason"].is_string() => Some(Piece::Done),
        _ => None,
    }
}

/// How a model's own template opens a function call. In an answer's text it is a call the service
/// didn't read as one, and never words: the lamp read one out, "invoke name=…", for 15 seconds
/// (the PM, 26 Dec).
const CALL_OPENS: [&str; 3] = ["<｜", "<|", "<tool_call>"];
/// What [`Piece::Failed`] says of an answer that is such a call.
pub const CALL_AS_WORDS: &str = "a call written as words";

/// An answer's text as it streams, up to the first call written into it.
#[derive(Default)]
pub struct Words {
    /// The end of the text so far, while it may be the start of a call.
    held: String,
}

impl Words {
    /// The words of `text` that can go on, and whether a call follows them.
    pub fn push(&mut self, text: &str) -> (String, bool) {
        let mut text = std::mem::take(&mut self.held) + text;
        if let Some(at) = CALL_OPENS.iter().filter_map(|open| text.find(open)).min() {
            text.truncate(at);
            return (text, true);
        }
        let opens = |tail: &str| CALL_OPENS.iter().any(|open| open.starts_with(tail));
        if let Some(at) = text.rfind('<').filter(|at| opens(&text[*at..])) {
            self.held = text.split_off(at);
        }
        (text, false)
    }

    /// What was held and opened no call after all.
    pub fn rest(&mut self) -> Option<Piece> {
        let rest = std::mem::take(&mut self.held);
        (!rest.is_empty()).then_some(Piece::Text(rest))
    }
}

/// The system message in two, where it `stays` the same and where it moves from line to line. A service puts the functions
/// behind the first, and a model reads anew all that stands after the first change: so with one message the functions,
/// most of what the talk is told, were read anew for every line (28 Dec: 19 of a hundred tokens known from before).
fn cut_where_it_moves(messages: &mut Vec<Value>, stays: usize) {
    let told = messages.first().and_then(|first| first["content"].as_str());
    let Some((same, moves)) = told.and_then(|told| told.split_at_checked(stays)) else {
        return;
    };
    let moves = moves.trim_start();
    if same.is_empty() || moves.is_empty() {
        return;
    }
    let both = [same, moves].map(|part| json!({"role": "system", "content": part}));
    messages.splice(..1, both);
}

/// An ask by the size of its parts, for the journal: never a word of it. The first message is what the
/// model is told; the others are what was said, and what its calls gave.
fn sized(ask: &Ask) -> String {
    let bytes = |parts: &[Value]| -> usize { parts.iter().map(|one| one.to_string().len()).sum() };
    let (told, lines) = ask.messages.split_at(ask.messages.len().min(1));
    let what = if ask.what.is_empty() {
        String::new()
    } else {
        format!("{}, ", ask.what)
    };
    format!(
        "{what}told {} bytes, functions {}, lines {}",
        bytes(told),
        bytes(&ask.tools),
        bytes(lines)
    )
}

/// How many bytes of it are pictures, as they are sent. They are in the sizes of [`sized`] too.
fn pictures(ask: &Ask) -> usize {
    let parts = (ask.messages.iter()).filter_map(|message| message["content"].as_array());
    let urls = parts
        .flatten()
        .filter_map(|part| part["image_url"]["url"].as_str());
    urls.map(str::len).sum()
}

/// [`Ask::parts`] for the journal: where the bytes of what it is told are, so a line that grows can be read by its parts.
fn parted(ask: &Ask) -> String {
    if ask.parts.is_empty() {
        return String::new();
    }
    let each: Vec<String> = (ask.parts.iter())
        .map(|(name, bytes)| format!("{name} {bytes}"))
        .collect();
    format!("; told in parts: {}", each.join(", "))
}

/// How long an ask was by the service's own count (`usage`, in its last chunk), how much of it it
/// still had from one before (that part is read sooner), and how long its answer.
fn counted(data: &str) -> Option<String> {
    let chunk: Value = serde_json::from_str(data).ok()?;
    let usage = &chunk["usage"];
    let tokens = usage["prompt_tokens"].as_u64()?;
    let known = usage["prompt_cache_hit_tokens"]
        .as_u64()
        .or_else(|| usage["prompt_tokens_details"]["cached_tokens"].as_u64());
    let mut told = format!("{tokens} tokens");
    if let Some(known) = known {
        told += &format!(", {known} known from before");
    }
    if let Some(answer) = usage["completion_tokens"].as_u64() {
        told += &format!(", {answer} in the answer");
    }
    Some(told)
}

/// More of the service's own count than [`counted`] tells, for behind the route in the journal, so that nothing before it
/// moves: how much of the answer was thinking, and how much of the ask it read anew. Nothing when it tells neither.
fn counted_more(data: &str) -> String {
    let Ok(chunk) = serde_json::from_str::<Value>(data) else {
        return String::new();
    };
    let usage = &chunk["usage"];
    let mut told = Vec::new();
    if let Some(thought) = usage["completion_tokens_details"]["reasoning_tokens"].as_u64() {
        told.push(format!("{thought} of it thinking"));
    }
    if let Some(anew) = usage["prompt_cache_miss_tokens"].as_u64() {
        told.push(format!("{anew} read anew"));
    }
    match told.is_empty() {
        true => String::new(),
        false => format!("; {}", told.join(", ")),
    }
}

/// When the first chunk with anything of the answer in it came, thinking included, for the journal: nothing when none did.
fn first_piece(first_ms: Option<u128>) -> String {
    first_ms.map_or(String::new(), |ms| format!("; first piece at {ms} ms"))
}

/// The journal's line of an ask that was given up, `how` (`at 410 ms`, ...): its sizes, its pictures, and when its first
/// piece came, where one did. That last is behind all that was there before.
fn given_up(how: &str, sizes: &str, seen: &str, first_ms: Option<u128>) -> String {
    let first = first_piece(first_ms);
    format!("pai-mind: an ask was given up{how}: {sizes}{seen}{first}")
}

/// When an ask's headers came, its answer began and was whole, from when it was asked, for the journal: between the last two
/// lies how long the model wrote. One that was cut, or too long, was never whole.
fn times(heads_ms: u128, began_ms: Option<u128>, whole_ms: Option<u128>) -> String {
    let began = began_ms.map_or("not begun".to_owned(), |ms| format!("begun at {ms} ms"));
    let whole = whole_ms.map_or("not whole".to_owned(), |ms| format!("whole at {ms} ms"));
    format!("headers at {heads_ms} ms, {began}, {whole}")
}

/// What a service or the relay in front of it says of its own time on an ask, by the headers that tell it: with the
/// time to the headers and to the first piece, its load is told apart from what it was asked. Nothing when none says.
const SERVICE_TIMES: [&str; 4] = [
    "server-timing",
    "openai-processing-ms",
    "x-envoy-upstream-service-time",
    "req-cost-time",
];

/// [`SERVICE_TIMES`] as `headers` have them, for the journal, 100 bytes of each at most.
fn service_time(headers: &reqwest::header::HeaderMap) -> String {
    let mut told = String::new();
    for name in SERVICE_TIMES {
        let Some(value) = headers.get(name).and_then(|value| value.to_str().ok()) else {
            continue;
        };
        let mut end = value.len().min(100);
        while !value.is_char_boundary(end) {
            end -= 1;
        }
        told += &format!("; {name} {}", &value[..end]);
    }
    told
}

/// Whether a chunk has no part of the answer in it, as the one that only tells what the ask took ([`counted`]).
fn only_counts(data: &str) -> bool {
    serde_json::from_str::<Value>(data)
        .is_ok_and(|chunk| chunk["choices"].as_array().is_some_and(Vec::is_empty))
}

/// Whether a chunk takes the answer further: something of it is in it, by whatever name (words, thinking, a call), or why it
/// stopped. A service also sends one with nothing in it, to say that it is still there.
fn goes_on(data: &str) -> bool {
    let empty = |value: &Value| match value {
        Value::Null => true,
        Value::String(text) => text.is_empty(),
        Value::Array(list) => list.is_empty(),
        Value::Object(fields) => fields.is_empty(),
        _ => false,
    };
    let Ok(chunk) = serde_json::from_str::<Value>(data) else {
        return false;
    };
    let choice = &chunk["choices"][0];
    choice["finish_reason"].is_string()
        || (choice["delta"].as_object())
            .is_some_and(|delta| delta.iter().any(|(name, of)| name != "role" && !empty(of)))
}

/// Whether a chunk says why the answer stopped (`finish_reason`).
pub fn stops(data: &str) -> bool {
    serde_json::from_str::<Value>(data)
        .is_ok_and(|chunk| chunk["choices"][0]["finish_reason"].is_string())
}

/// Whether it stopped because it may be no longer: what there is of it is no answer.
fn ran_out(data: &str) -> bool {
    serde_json::from_str::<Value>(data)
        .is_ok_and(|chunk| chunk["choices"][0]["finish_reason"] == "length")
}

/// What a call was given, as an object: `{}` where the model sent nothing. None when it sent what is no object.
fn given(arguments: &str) -> Option<Value> {
    if arguments.trim().is_empty() {
        return Some(json!({}));
    }
    match serde_json::from_str(arguments).ok()? {
        Value::Null => Some(json!({})),
        given => Some(given).filter(Value::is_object),
    }
}

/// Tool calls as a stream gives them: in fragments keyed by `index`, handed out whole at the end.
#[derive(Default)]
pub struct Calls {
    /// Each call's `index`, id, name and arguments so far.
    pending: Vec<(u64, String, String, String)>,
}

impl Calls {
    /// The most calls of one answer that are done. All of them are read: one further is told as not done
    /// ([`crate::acts::too_many`]), as whoever called it must know that it wasn't.
    pub const MOST: usize = 8;

    /// Reads one chunk's call fragments, if any.
    pub fn read(&mut self, data: &str) {
        let Ok(chunk) = serde_json::from_str::<Value>(data) else {
            return;
        };
        let Some(fragments) = chunk["choices"][0]["delta"]["tool_calls"].as_array() else {
            return;
        };
        for fragment in fragments {
            let index = fragment["index"].as_u64().unwrap_or(0);
            let given = fragment["id"].as_str().unwrap_or_default();
            // A call is its id: another one under the same index is another call, never more of the one before.
            let open = (self.pending.iter()).rposition(|(at, id, ..)| {
                *at == index && (given.is_empty() || id.is_empty() || id == given)
            });
            let open = match open {
                Some(open) => open,
                None => {
                    self.pending
                        .push((index, String::new(), String::new(), String::new()));
                    self.pending.len() - 1
                }
            };
            let (_, id, name, arguments) = &mut self.pending[open];
            if id.is_empty() {
                id.push_str(given);
            }
            if let Some(given) = fragment["function"]["name"].as_str() {
                name.push_str(given);
            }
            if let Some(given) = fragment["function"]["arguments"].as_str() {
                arguments.push_str(given);
            }
        }
    }

    /// The calls read, whole, if any.
    pub fn take(&mut self) -> Option<Piece> {
        let calls: Vec<Call> = std::mem::take(&mut self.pending)
            .into_iter()
            .filter(|(_, _, name, _)| !name.is_empty())
            .enumerate()
            .map(|(at, (_, id, name, arguments))| Call {
                id: if id.is_empty() {
                    format!("call-{at}")
                } else {
                    id
                },
                args: given(&arguments).unwrap_or_else(|| {
                    // Its name alone: what stood there may be somebody's words.
                    eprintln!("pai-mind: {name} was called with arguments that can't be read: nothing is done of it");
                    Value::Null
                }),
                name,
            })
            .collect();
        (!calls.is_empty()).then_some(Piece::Calls(calls))
    }
}

impl Model for ChatModel {
    fn name(&self) -> String {
        if let (true, Some(next)) = (self.is_out(), &self.next) {
            return next.name();
        }
        self.route.model.clone()
    }

    fn looks_back(&self, by: &str) -> bool {
        if by == self.route.model {
            return !self.manner.no_look_back;
        }
        self.next.as_ref().is_none_or(|next| next.looks_back(by))
    }

    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        self.ask_telling(ask, Arc::new(|_: &str| {}))
    }

    fn ask_telling(&self, ask: Ask, taken: Taken) -> mpsc::Receiver<Piece> {
        let (tx, rx) = mpsc::channel(64);
        let own = self.clone();
        tokio::spawn(async move {
            let body = own.body(&ask).to_string();
            if let Some(out) = own.out() {
                own.asks_whether_it_is_back(body);
                return own.gives_way(ask, out.into(), taken, tx).await;
            }
            let sizes = sized(&ask);
            let seen = match pictures(&ask) {
                0 => String::new(),
                bytes => format!(", pictures {bytes} bytes"),
            };
            let most = ask.most;
            let asked_at = std::time::Instant::now();
            let heads = own.out.heads.load(Ordering::SeqCst);
            // One that nobody waits for any more was sent all the same: it is counted too.
            let let_go = |first_ms| {
                let ms = asked_at.elapsed().as_millis();
                eprintln!(
                    "{}",
                    given_up(&format!(" at {ms} ms"), &sizes, &seen, first_ms)
                );
            };
            let Some((model, head, nth)) = own.answers(&body, || tx.is_closed()).await else {
                return let_go(None);
            };
            match &head {
                Ok(response) => own.said(response.status().as_u16()),
                Err(why) => own.said_nothing(heads, why),
            }
            let response = match head {
                Ok(response) if response.status().is_success() => {
                    model.used();
                    own.answered.notify_waiters();
                    taken(&model.route.model);
                    response
                }
                Ok(response) => {
                    let status = response.status().as_u16();
                    let mut why = format!("status {status}");
                    let retry_after = response
                        .headers()
                        .get("retry-after")
                        .and_then(|value| value.to_str().ok()?.trim().parse().ok());
                    let body = if model.refusals || status == 429 {
                        tokio::time::timeout(FIRST_WITHIN, response.bytes()).await
                    } else {
                        Ok(Ok(Default::default()))
                    };
                    let body = body.ok().and_then(Result::ok).unwrap_or_default();
                    if status == 429
                        && let Some(back_at) = usage_limit(&body, retry_after, unix_now())
                    {
                        let _ = tx.send(Piece::UsageLimit(back_at)).await;
                        return;
                    }
                    if model.refusals {
                        let told = refusal(&body);
                        if !told.is_empty() {
                            why.push_str(": ");
                            why.push_str(&told);
                        }
                    }
                    return own.gives_way(ask, why, taken, tx).await;
                }
                Err(why) => return own.gives_way(ask, why.into(), taken, tx).await,
            };
            let mut response = response;
            let heads_ms = asked_at.elapsed().as_millis();
            let theirs = service_time(response.headers());
            let parts = parted(&ask);
            let mut began_ms = None;
            let mut first_ms = None;
            // The service's own count: what the line has told before the route, and what it tells behind it.
            let mut tokens: Option<(String, String)> = None;
            let mut whole_ms = None;
            // In this order behind the route, so that nothing before it moves: the pictures, the first piece, the rest of
            // the count, the service's own times, the parts of what it was told.
            let tell = |tokens: Option<(String, String)>, began_ms, whole_ms, first_ms| {
                let (tokens, more) =
                    tokens.unwrap_or_else(|| ("tokens not told".to_owned(), String::new()));
                let times = times(heads_ms, began_ms, whole_ms);
                let by = model.told();
                let first = first_piece(first_ms);
                eprintln!(
                    "pai-mind: an ask: {sizes}; {tokens}; {times}; by {by}{seen}{first}{more}{theirs}{parts}"
                );
            };
            let mut partial: Vec<u8> = Vec::new();
            // By when its next piece is to be here. That it is still there, said without one, is none.
            let mut by = tokio::time::Instant::now() + FIRST_WITHIN;
            let mut finished = false;
            // A word of it was handed on: nobody else is asked the same any more.
            let mut handed_on = false;
            let mut calls = Calls::default();
            let mut words = Words::default();
            // Something of it has come: until then a service that says nothing is waited for, to be known as one.
            let mut came = false;
            // Since when nobody waits for the rest of an answer that has begun. It is most likely at its end, and read
            // to it for its connection to be kept, but for no longer than that takes.
            let mut left: Option<std::time::Instant> = None;
            let mut pieces = 0_u32;
            let mut too_long = false;
            loop {
                if let Some(since) = left {
                    by = (since + BODY_END_WITHIN).into();
                    if since.elapsed() >= BODY_END_WITHIN {
                        let how = ", and its answer didn't end";
                        eprintln!("{}", given_up(how, &sizes, &seen, first_ms));
                        return;
                    }
                }
                let read = tokio::select! {
                    biased;
                    () = tx.closed(), if came && left.is_none() => {
                        if !handed_on {
                            // The answer let go of here ends its own stream, and no other on the connection.
                            let ms = asked_at.elapsed().as_millis();
                            let how = format!(" at {ms} ms, without a word yet");
                            eprintln!("{}", given_up(&how, &sizes, &seen, first_ms));
                            return;
                        }
                        left = Some(std::time::Instant::now());
                        continue;
                    }
                    read = tokio::time::timeout_at(by, response.chunk()) => read,
                };
                let chunk = match read {
                    Ok(Ok(Some(chunk))) => chunk,
                    Ok(Ok(None)) => break,
                    Ok(Err(_)) => {
                        model.leave(nth);
                        if !handed_on {
                            return own.gives_way(ask, "stream".into(), taken, tx).await;
                        }
                        let _ = tx.send(Piece::Failed("stream".into())).await;
                        return;
                    }
                    Err(_) if left.is_some() => continue,
                    Err(_) => {
                        model.leave(nth);
                        if !handed_on {
                            return own.gives_way(ask, "stalled".into(), taken, tx).await;
                        }
                        let _ = tx.send(Piece::Failed("stalled".into())).await;
                        return;
                    }
                };
                came = true;
                partial.extend_from_slice(&chunk);
                while let Some(end) = partial.iter().position(|&byte| byte == b'\n') {
                    let line: Vec<u8> = partial.drain(..=end).collect();
                    let line = String::from_utf8_lossy(&line);
                    let Some(data) = line.trim_end().strip_prefix("data:") else {
                        continue;
                    };
                    if !only_counts(data.trim_start()) {
                        pieces = pieces.saturating_add(1);
                    }
                    if goes_on(data.trim_start()) {
                        by = tokio::time::Instant::now() + NEXT_WITHIN;
                        // Thinking too, but not a chunk with only its role or nothing in it: what came before the words,
                        // against the headers, is the service's own.
                        first_ms.get_or_insert_with(|| asked_at.elapsed().as_millis());
                    }
                    if ran_out(data.trim_start()) || most.is_some_and(|most| pieces > most) {
                        too_long = true;
                        break;
                    }
                    calls.read(data.trim_start());
                    let text = || matches!(data_piece(data.trim_start()), Some(Piece::Text(_)));
                    if began_ms.is_none() && (!calls.pending.is_empty() || text()) {
                        began_ms = Some(asked_at.elapsed().as_millis());
                    }
                    if data.contains("\"usage\"") {
                        let counts = counted(data.trim_start())
                            .map(|told| (told, counted_more(data.trim_start())));
                        tokens = counts.or(tokens);
                    }
                    // A chunk that says why it stopped, words in it or not, ends it whole.
                    finished |= stops(data.trim_start());
                    if whole_ms.is_none() && (finished || data.trim() == "[DONE]") {
                        whole_ms = Some(asked_at.elapsed().as_millis());
                    }
                    match data_piece(data.trim_start()) {
                        Some(Piece::Done) if data.trim() == "[DONE]" => {
                            if let Some(rest) = words.rest() {
                                let _ = tx.send(rest).await;
                            }
                            if let Some(asked) = calls.take() {
                                let _ = tx.send(model.in_our_names(asked)).await;
                            }
                            let _ = tx.send(Piece::Done).await;
                            tell(tokens.take(), began_ms, whole_ms, first_ms);
                            // The body read to its end, after the answer is handed on: only
                            // then does the connection go back to the pool for the next line.
                            let _ = tokio::time::timeout(BODY_END_WITHIN, async {
                                while let Ok(Some(_)) = response.chunk().await {}
                            })
                            .await;
                            model.used();
                            return;
                        }
                        Some(Piece::Done) => finished = true,
                        Some(Piece::Text(text)) => {
                            let (text, call) = words.push(&text);
                            handed_on |= !text.is_empty();
                            if !text.is_empty() && tx.send(Piece::Text(text)).await.is_err() {
                                return let_go(first_ms);
                            }
                            if call {
                                let _ = tx.send(Piece::Failed(CALL_AS_WORDS.into())).await;
                                return;
                            }
                        }
                        Some(piece) => {
                            if tx.send(piece).await.is_err() {
                                return let_go(first_ms);
                            }
                        }
                        None => {}
                    }
                }
                if too_long || partial.len() > MOST_LINE_BYTES {
                    // It may have said why it stopped just before: nobody got it whole all the same.
                    tell(tokens.take(), began_ms, None, first_ms);
                    eprintln!("pai-mind: an ask's answer was {TOO_LONG}, and is none: {sizes}");
                    // Closed before another is asked: it would go on beside that one's answer.
                    drop(response);
                    if !handed_on {
                        return own.gives_way(ask, TOO_LONG.into(), taken, tx).await;
                    }
                    let _ = tx.send(Piece::Failed(TOO_LONG.into())).await;
                    return;
                }
            }
            tell(tokens, began_ms, whole_ms, first_ms);
            // Ended without `[DONE]`: whole only if a chunk said why it stopped.
            let end = if finished {
                if let Some(rest) = words.rest() {
                    let _ = tx.send(rest).await;
                }
                if let Some(asked) = calls.take() {
                    let _ = tx.send(model.in_our_names(asked)).await;
                }
                Piece::Done
            } else {
                if !handed_on {
                    return own.gives_way(ask, "cut".into(), taken, tx).await;
                }
                Piece::Failed("cut".into())
            };
            let _ = tx.send(end).await;
        });
        rx
    }
}

/// How a scripted answer ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Done,
    Failed,
    /// The service's usage limit, until this time.
    UsageLimit(i64),
    /// Nothing more, until the asker stops listening: a model that has hung.
    Hang,
}

/// One scripted answer: its pieces, a wait before each, and its end.
#[derive(Debug, Clone)]
pub struct Turn {
    pub pieces: Vec<String>,
    /// The calls asked after the pieces.
    pub calls: Vec<Call>,
    pub every: Duration,
    pub end: End,
    /// It answers the ask that shows the model what its words left undone ([`crate::undone`]).
    pub undone: bool,
    /// It answers whether they want not to be heard ([`crate::unheard`]).
    pub unheard: bool,
    /// It answers whether they surely want that, asked behind a yes.
    pub sure: bool,
    /// It answers whether they ask about before ([`crate::about_before`]).
    pub before: bool,
}

impl Turn {
    /// An answer written in these pieces at once, ending whole.
    pub fn says(pieces: &[&str]) -> Self {
        Self {
            pieces: pieces.iter().map(|piece| (*piece).to_owned()).collect(),
            calls: Vec::new(),
            every: Duration::ZERO,
            end: End::Done,
            undone: false,
            unheard: false,
            sure: false,
            before: false,
        }
    }
    /// For the ask that shows it what its words left undone, or the one before it, whether they are counted on.
    pub fn undone(mut self) -> Self {
        self.undone = true;
        self
    }
    /// For the question whether they want not to be heard.
    pub fn unheard(mut self) -> Self {
        self.unheard = true;
        self
    }
    /// For the one behind a yes, whether they surely want that.
    pub fn sure(mut self) -> Self {
        self.sure = true;
        self
    }
    /// For the question whether they ask about before.
    pub fn before(mut self) -> Self {
        self.before = true;
        self
    }
    pub fn every(mut self, every: Duration) -> Self {
        self.every = every;
        self
    }
    /// Calls this function with these arguments after its pieces.
    pub fn calling(mut self, name: &str, args: Value) -> Self {
        self.calls.push(Call {
            id: format!("call-{}", self.calls.len()),
            name: name.to_owned(),
            args,
        });
        self
    }
    pub fn ending(mut self, end: End) -> Self {
        self.end = end;
        self
    }
}

/// What a scripted model was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The system message's text.
    pub system: String,
    /// The last user message's text: its words alone when it also holds pictures.
    pub words: String,
    pub messages: Vec<Value>,
    /// The functions as they were sent, byte for byte.
    pub functions: Vec<Value>,
    /// The functions' names.
    pub tools: Vec<String>,
    /// How much of the system message, from its front, stays the same at the next line ([`Ask::stays`]).
    pub stays: usize,
    /// The system message's parts by size ([`Ask::parts`]).
    pub parts: Vec<(&'static str, usize)>,
}

/// A model that answers from a script, one turn an ask, in order, and keeps what it was asked.
/// An ask with no turn left fails.
#[derive(Default)]
pub struct Scripted {
    turns: Mutex<VecDeque<Turn>>,
    asked: Mutex<Vec<Asked>>,
}

impl Scripted {
    pub fn new(turns: Vec<Turn>) -> Arc<Self> {
        Arc::new(Self {
            turns: Mutex::new(turns.into()),
            asked: Mutex::default(),
        })
    }
    /// It goes on with these.
    pub fn then(&self, more: Vec<Turn>) {
        if let Ok(mut turns) = self.turns.lock() {
            turns.extend(more);
        }
    }
    pub fn asked(&self) -> Vec<Asked> {
        self.asked
            .lock()
            .map(|asked| asked.clone())
            .unwrap_or_default()
    }
}

impl Model for Scripted {
    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        // Whether its words left anything undone ([`crate::undone`]): nothing, unless the script's next turn is for that.
        // And whether they count on its words: they do.
        let undone = crate::undone::is_shown(&ask);
        let counted = crate::undone::is_counts_on(&ask);
        // And whether it says, telling what it found, that it looks once more: it doesn't.
        let looks_on = crate::undone::is_says_it_looks(&ask);
        // And what they told it of a skill: nothing. Nor do they want not to be heard.
        let of_a_skill = crate::a_no::is_asked(&ask);
        let unheard = crate::unheard::is_asked(&ask);
        // But behind a yes, they surely do.
        let sure = crate::unheard::is_asked_surely(&ask);
        // Nor do they ask about before.
        let before = crate::about_before::is_asked(&ask);
        // And whether it is a danger, once somebody may be hurt: it is.
        let a_danger = ask.what == crate::guest::A_DANGER;
        let next_is = (self.turns.lock()).is_ok_and(|turns| {
            let its = |turn: &Turn| {
                if unheard {
                    turn.unheard
                } else if sure {
                    turn.sure
                } else if before {
                    turn.before
                } else {
                    turn.undone
                }
            };
            turns.front().is_some_and(its)
        });
        if (undone || counted || looks_on || of_a_skill || unheard || sure || before || a_danger)
            && !next_is
        {
            let (tx, rx) = mpsc::channel(2);
            if counted || a_danger || sure {
                let _ = tx.try_send(Piece::Text("yes".into()));
            }
            if of_a_skill {
                let _ = tx.try_send(Piece::Text("nothing".into()));
            }
            if unheard || looks_on {
                let _ = tx.try_send(Piece::Text("no".into()));
            }
            if before {
                let _ = tx.try_send(Piece::Text(r#"{"before": "no"}"#.into()));
            }
            let _ = tx.try_send(Piece::Done);
            return rx;
        }
        let text = |role: &str, last: bool| {
            let mut found = ask.messages.iter().filter(|m| m["role"] == role);
            let message = if last {
                found.next_back()
            } else {
                found.next()
            };
            let content = message.map(|m| &m["content"]);
            match content.and_then(Value::as_array) {
                // A message with pictures: its text parts.
                Some(parts) => parts
                    .iter()
                    .filter(|part| part["type"] == "text")
                    .filter_map(|part| part["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
                None => content
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            }
        };
        let asked = Asked {
            system: text("system", false),
            words: text("user", true),
            messages: ask.messages.clone(),
            functions: ask.tools.clone(),
            tools: ask
                .tools
                .iter()
                .filter_map(|tool| tool["function"]["name"].as_str().map(str::to_owned))
                .collect(),
            stays: ask.stays,
            parts: ask.parts.clone(),
        };
        if let Ok(mut kept) = self.asked.lock() {
            kept.push(asked);
        }
        let turn = self
            .turns
            .lock()
            .ok()
            .and_then(|mut turns| turns.pop_front());
        let (tx, rx) = mpsc::channel(64);
        tokio::spawn(async move {
            let Some(turn) = turn else {
                let _ = tx.send(Piece::Failed("no scripted turn".into())).await;
                return;
            };
            for piece in turn.pieces {
                tokio::time::sleep(turn.every).await;
                if tx.send(Piece::Text(piece)).await.is_err() {
                    return;
                }
            }
            if !turn.calls.is_empty() && tx.send(Piece::Calls(turn.calls)).await.is_err() {
                return;
            }
            match turn.end {
                End::Done => drop(tx.send(Piece::Done).await),
                End::UsageLimit(at) => drop(tx.send(Piece::UsageLimit(Some(at))).await),
                End::Failed => drop(tx.send(Piece::Failed("scripted".into())).await),
                End::Hang => tx.closed().await,
            }
        });
        rx
    }
}

/// No model settings: every ask fails at once, so the voice is told at once and says its own
/// line, and the decision says why.
pub struct Unset;

impl Model for Unset {
    fn ask(&self, _ask: Ask) -> mpsc::Receiver<Piece> {
        let (tx, rx) = mpsc::channel(1);
        let _ = tx.try_send(Piece::Failed("no model settings".into()));
        rx
    }
}

#[cfg(test)]
mod written_calls {
    use super::*;

    /// All that goes on of an answer in `pieces`, and whether it was a call.
    fn read(pieces: &[&str]) -> (String, bool) {
        let (mut words, mut said) = (Words::default(), String::new());
        for piece in pieces {
            let (text, call) = words.push(piece);
            said.push_str(&text);
            if call {
                return (said, true);
            }
        }
        if let Some(Piece::Text(rest)) = words.rest() {
            said.push_str(&rest);
        }
        (said, false)
    }

    /// A call written as text ends the words before it, however it is cut into pieces.
    #[test]
    fn a_call_written_as_words_is_none_of_them() {
        let call = "Okay.\n<｜DSML｜function_calls>\n<｜DSML｜invoke name=\"cancel_reminder\">";
        let each: Vec<String> = call.chars().map(String::from).collect();
        let each: Vec<&str> = each.iter().map(String::as_str).collect();
        for pieces in [vec![call], each] {
            assert_eq!(read(&pieces), ("Okay.\n".to_owned(), true));
        }
        for call in ["<tool_call>{\"name\": \"stop\"}", "<|tool_calls|>"] {
            assert_eq!(read(&[call]), (String::new(), true), "{call}");
        }
    }

    /// Everything else goes on as written, a `<` that opens nothing too.
    #[test]
    fn other_words_stay_whole() {
        for said in [
            "1 < 2",
            "<to be told>",
            "less <",
            "a <t",
            "<<b>>",
            "[nod] Yes.",
        ] {
            let each: Vec<String> = said.chars().map(String::from).collect();
            let each: Vec<&str> = each.iter().map(String::as_str).collect();
            assert_eq!(read(&[said]), (said.to_owned(), false));
            assert_eq!(read(&each), (said.to_owned(), false));
        }
    }
}

#[cfg(test)]
mod limit {
    use super::*;

    /// The journal has an ask's sizes and the service's own count of it, and none of its words.
    #[test]
    fn an_ask_is_told_by_its_sizes_alone() {
        let tool = json!({"type": "function", "function": {"name": "see"}});
        let ask = Ask::line("You are Lamp.", "what is on my desk?", vec![tool.clone()]);
        let told = sized(&ask);
        assert!(
            told.contains(&format!("functions {}", tool.to_string().len())),
            "{told}"
        );
        assert!(!told.contains("desk") && !told.contains("Lamp"), "{told}");
        assert_eq!(sized(&Ask::default()), "told 0 bytes, functions 0, lines 0");
        assert_eq!(pictures(&ask), 0);
        let picture = json!({"type": "image_url", "image_url": {"url": "data:abcd"}});
        let words = json!({"type": "text", "text": "what is this?"});
        let mut shown = ask;
        for content in [json!([words, picture]), json!([picture])] {
            (shown.messages).push(json!({"role": "user", "content": content}));
        }
        assert_eq!(pictures(&shown), 18);
        let last = |usage: Value| {
            json!({"choices": [{"delta": {}, "finish_reason": "stop"}], "usage": usage}).to_string()
        };
        let known = "9036 tokens, 8832 known from before";
        for usage in [
            json!({"prompt_tokens": 9036, "prompt_cache_hit_tokens": 8832}),
            json!({"prompt_tokens": 9036, "prompt_tokens_details": {"cached_tokens": 8832}}),
        ] {
            assert_eq!(counted(&last(usage)).as_deref(), Some(known));
        }
        let both = counted(&last(
            json!({"prompt_tokens": 9036, "completion_tokens": 7}),
        ));
        assert_eq!(both.as_deref(), Some("9036 tokens, 7 in the answer"));
        let plain = counted(&last(json!({"prompt_tokens": 12})));
        assert_eq!(plain.as_deref(), Some("12 tokens"));
        assert_eq!(counted(&last(Value::Null)), None);
        assert_eq!(
            times(616, Some(640), Some(2410)),
            "headers at 616 ms, begun at 640 ms, whole at 2410 ms"
        );
        assert_eq!(
            times(616, None, None),
            "headers at 616 ms, not begun, not whole"
        );
        // The rest of the count goes behind the route, so the tokens before it stay as they were.
        let all = last(
            json!({"prompt_tokens": 9036, "prompt_cache_hit_tokens": 8832,
            "prompt_cache_miss_tokens": 204, "completion_tokens": 7,
            "completion_tokens_details": {"reasoning_tokens": 5}}),
        );
        assert_eq!(
            counted(&all).as_deref(),
            Some("9036 tokens, 8832 known from before, 7 in the answer")
        );
        assert_eq!(counted_more(&all), "; 5 of it thinking, 204 read anew");
        let anew = last(json!({"prompt_tokens": 12, "prompt_cache_miss_tokens": 12}));
        assert_eq!(counted_more(&anew), "; 12 read anew");
        assert_eq!(counted_more(&last(json!({"prompt_tokens": 12}))), "");
    }

    /// The parts of what an ask is told go in the journal by their sizes alone, and nothing for an ask that has none.
    #[test]
    fn an_asks_parts_are_told_by_their_sizes_alone() {
        let mut ask = Ask::line("You are Lamp. It is ten.", "hi", Vec::new());
        assert_eq!(parted(&ask), "");
        ask.parts = vec![("who it is", 14), ("time", 10)];
        assert_eq!(parted(&ask), "; told in parts: who it is 14, time 10");
    }

    /// An ask that was given up tells when its first piece came, where one did, behind all its line had before.
    #[test]
    fn an_ask_given_up_tells_its_first_piece() {
        let sizes = "the talk, told 900 bytes, functions 0, lines 300";
        let seen = ", pictures 88 bytes";
        let how = " at 4100 ms, without a word yet";
        assert_eq!(
            given_up(how, sizes, seen, Some(950)),
            format!("pai-mind: an ask was given up{how}: {sizes}{seen}; first piece at 950 ms")
        );
        assert_eq!(
            given_up(" at 410 ms", sizes, "", None),
            format!("pai-mind: an ask was given up at 410 ms: {sizes}")
        );
    }

    /// The service's own time on an ask goes in the journal by the headers that tell it, and nothing else of them.
    #[test]
    fn the_services_own_time_is_told_from_its_headers() {
        use reqwest::header::{HeaderMap, HeaderValue};
        assert_eq!(service_time(&HeaderMap::new()), "");
        let mut headers = HeaderMap::new();
        headers.insert("openai-processing-ms", HeaderValue::from_static("412"));
        headers.insert(
            "server-timing",
            HeaderValue::from_static("upstream;dur=388"),
        );
        headers.insert("authorization", HeaderValue::from_static("Bearer secret"));
        headers.insert(
            "x-envoy-upstream-service-time",
            HeaderValue::from_str(&"9".repeat(300)).unwrap(),
        );
        let told = service_time(&headers);
        assert_eq!(
            told,
            format!(
                "; server-timing upstream;dur=388; openai-processing-ms 412; x-envoy-upstream-service-time {}",
                "9".repeat(100)
            )
        );
    }

    /// The relay's usage limit (#7346) is told from a burst's 429, and its end is read.
    #[test]
    fn a_429_that_names_the_usage_limit_says_when_it_ends() {
        let limit = |body: &str, after| usage_limit(body.as_bytes(), after, 1_000);
        let relay = r#"{"error":{"code":"usage_limit","reset_at":"2026-11-17T07:00:00+07:00"}}"#;
        assert_eq!(limit(relay, Some(60)), Some(Some(1_794_873_600)));
        assert_eq!(
            limit(&format!("[{relay}]"), None),
            Some(Some(1_794_873_600))
        );
        let bare = r#"{"error":{"code":"usage_limit"}}"#;
        assert_eq!(limit(bare, Some(60)), Some(Some(1_060)));
        assert_eq!(limit(bare, Some(i64::MAX)), Some(None));
        assert_eq!(
            limit(r#"{"error":{"code":"rate_limit_exceeded"}}"#, Some(1)),
            None
        );
        assert_eq!(limit("<html>Too Many</html>", None), None);
    }
}

#[cfg(test)]
mod tests;
