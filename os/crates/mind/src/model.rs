//! The fast model, called once a line: an OpenAI-compatible streamed chat ([`ChatModel`]), the
//! one the voice's second route asks on a lamp, from the same settings file; or a script for
//! tests ([`Scripted`]).
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

/// One piece of the model's answer, in order. A channel that closes before [`Piece::Done`] or
/// [`Piece::Failed`] was cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Done,
    /// A short reason, for the journal: never the model's words.
    Failed(String),
}

/// A model asked once per line, with no tools: the system message and the person's words in, the
/// answer's text out as it is written.
pub trait Model: Send + Sync + 'static {
    /// Starts the ask on the current runtime and gives its pieces.
    fn ask(&self, system: String, words: String) -> mpsc::Receiver<Piece>;
}

/// The most the first piece of an answer is waited for, the request included. A ceiling, not the
/// target: the target is a first word at about two seconds (decision 7).
pub const FIRST_WITHIN: Duration = Duration::from_secs(8);
/// The most one later piece is waited for.
pub const NEXT_WITHIN: Duration = Duration::from_secs(10);
/// The temperature a reply to a person is asked at, as the voice's reply chats ask it.
pub const REPLY_TEMPERATURE: f64 = 0.3;
/// The model DeepSeek's route asks when the settings name none, as the voice's.
pub const DEEPSEEK_MODEL: &str = "deepseek-flash";
/// The company relay's host: its `.../ai` base takes `/v1`, and DeepSeek is reached under it.
const RELAY_HOST: &str = "campaign-api.autonomous.ai";
/// The most bytes of a key file.
const MOST_KEY_BYTES: u64 = 4_096;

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
    pub fn read(path: &Path) -> io::Result<Self> {
        let text = std::fs::read(path)?;
        serde_json::from_slice(&text).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {error}", path.display()),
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
        use std::io::Read;
        use std::os::unix::fs::PermissionsExt;
        let file = std::fs::File::open(&self.llm_credential_file)?;
        let meta = file.metadata()?;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the key file can be read by others: chmod 600",
            ));
        }
        let mut key = String::new();
        file.take(MOST_KEY_BYTES).read_to_string(&mut key)?;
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

/// The fast model over an OpenAI-compatible streamed chat completion: one request a line, with
/// no tools, its text read as it is written.
#[derive(Clone)]
pub struct ChatModel {
    client: reqwest::Client,
    route: Arc<Route>,
    authorization: Arc<String>,
}

fn tls() -> io::Result<rustls::ClientConfig> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| io::Error::other("TLS setup"))?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

impl ChatModel {
    /// From the second route's settings file.
    pub fn from_config(path: &Path) -> io::Result<Self> {
        let settings = Settings::read(path)?;
        Self::new(settings.route()?, &settings.key()?)
    }

    pub fn new(route: Route, key: &str) -> io::Result<Self> {
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(tls()?)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .read_timeout(NEXT_WITHIN)
            // A connection kept warm between lines, as the voice's chat keeps one.
            .pool_idle_timeout(Duration::from_secs(25))
            .pool_max_idle_per_host(1)
            .build()
            .map_err(|_| io::Error::other("the model's client"))?;
        Ok(Self {
            client,
            route: Arc::new(route),
            authorization: Arc::new(format!("Bearer {key}")),
        })
    }

    /// The model, for the journal: its name and which route, never an address or key.
    pub fn told(&self) -> String {
        format!(
            "{} ({})",
            self.route.model,
            if self.route.deepseek {
                "DeepSeek's route"
            } else {
                "llm"
            }
        )
    }

    /// The request's body: the system message and the person's words, streamed.
    pub fn body(&self, system: &str, words: &str) -> Value {
        let mut body = self.route.extra.clone();
        body.insert("model".into(), json!(self.route.model));
        body.insert("stream".into(), json!(true));
        body.insert(
            "messages".into(),
            json!([{"role": "system", "content": system}, {"role": "user", "content": words}]),
        );
        Value::Object(body)
    }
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

impl Model for ChatModel {
    fn ask(&self, system: String, words: String) -> mpsc::Receiver<Piece> {
        let (tx, rx) = mpsc::channel(64);
        let model = self.clone();
        tokio::spawn(async move {
            let body = model.body(&system, &words).to_string();
            let request = model
                .client
                .post(model.route.url.as_str())
                .header("content-type", "application/json")
                .header("authorization", model.authorization.as_str())
                .body(body);
            let response = match tokio::time::timeout(FIRST_WITHIN, request.send()).await {
                Ok(Ok(response)) if response.status().is_success() => response,
                Ok(Ok(response)) => {
                    let why = format!("status {}", response.status().as_u16());
                    let _ = tx.send(Piece::Failed(why)).await;
                    return;
                }
                Ok(Err(_)) => {
                    let _ = tx.send(Piece::Failed("transport".into())).await;
                    return;
                }
                Err(_) => {
                    let _ = tx.send(Piece::Failed("no answer in time".into())).await;
                    return;
                }
            };
            let mut response = response;
            let mut partial: Vec<u8> = Vec::new();
            let mut within = FIRST_WITHIN;
            let mut finished = false;
            loop {
                let chunk = match tokio::time::timeout(within, response.chunk()).await {
                    Ok(Ok(Some(chunk))) => chunk,
                    Ok(Ok(None)) => break,
                    Ok(Err(_)) => {
                        let _ = tx.send(Piece::Failed("stream".into())).await;
                        return;
                    }
                    Err(_) => {
                        let _ = tx.send(Piece::Failed("stalled".into())).await;
                        return;
                    }
                };
                within = NEXT_WITHIN;
                partial.extend_from_slice(&chunk);
                while let Some(end) = partial.iter().position(|&byte| byte == b'\n') {
                    let line: Vec<u8> = partial.drain(..=end).collect();
                    let line = String::from_utf8_lossy(&line);
                    let Some(data) = line.trim_end().strip_prefix("data:") else {
                        continue;
                    };
                    match data_piece(data.trim_start()) {
                        Some(Piece::Done) if data.trim() == "[DONE]" => {
                            let _ = tx.send(Piece::Done).await;
                            return;
                        }
                        Some(Piece::Done) => finished = true,
                        Some(piece) => {
                            if tx.send(piece).await.is_err() {
                                return;
                            }
                        }
                        None => {}
                    }
                }
            }
            // Ended without `[DONE]`: whole only if a chunk said why it stopped.
            let end = if finished {
                Piece::Done
            } else {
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
    /// Nothing more, until the asker stops listening: a model that has hung.
    Hang,
}

/// One scripted answer: its pieces, a wait before each, and its end.
#[derive(Debug, Clone)]
pub struct Turn {
    pub pieces: Vec<String>,
    pub every: Duration,
    pub end: End,
}

impl Turn {
    /// An answer written in these pieces at once, ending whole.
    pub fn says(pieces: &[&str]) -> Self {
        Self {
            pieces: pieces.iter().map(|piece| (*piece).to_owned()).collect(),
            every: Duration::ZERO,
            end: End::Done,
        }
    }
    pub fn every(mut self, every: Duration) -> Self {
        self.every = every;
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
    pub system: String,
    pub words: String,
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
    pub fn asked(&self) -> Vec<Asked> {
        self.asked
            .lock()
            .map(|asked| asked.clone())
            .unwrap_or_default()
    }
}

impl Model for Scripted {
    fn ask(&self, system: String, words: String) -> mpsc::Receiver<Piece> {
        if let Ok(mut asked) = self.asked.lock() {
            asked.push(Asked { system, words });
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
            match turn.end {
                End::Done => drop(tx.send(Piece::Done).await),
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
    fn ask(&self, _system: String, _words: String) -> mpsc::Receiver<Piece> {
        let (tx, rx) = mpsc::channel(1);
        let _ = tx.try_send(Piece::Failed("no model settings".into()));
        rx
    }
}
