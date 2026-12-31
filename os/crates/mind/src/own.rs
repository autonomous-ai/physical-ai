//! The person's own model (docs/own-keys.md): with its key in the folder the app's keys are kept
//! in, the mind's answers are asked of it, as the voice's own chat asked it. The lamp's own model
//! answers when there is no key, and when the person's fails before its first word.
//!
//! On a lamp the folder is the unit's credentials, copied as it starts: the keys helper restarts it
//! when a key is set or removed in the app (`pai_setup::keys`, `Unit::Mind`). It is looked at as each
//! ask begins, so in a folder that changes meanwhile (a test's) a key counts from the next line. No key, address or word goes to the journal: only the service's
//! name and why it gave way.
use crate::model::{
    Ask, ChatModel, Model, Piece, REPLY_TEMPERATURE, Route, Taken, USAGE_LIMIT_WHY, read_private,
};
use pai_msgs::own_model::{Model as Service, PRECEDENCE, fits_model, https_url};
use pai_msgs::{Diagnostic, Level};
use serde_json::{Map, Value, json};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};
use tokio::sync::mpsc;

/// The most the person's model is waited for to begin answering, before the lamp's own is asked:
/// the voice's `OWN_HEAD_WITHIN`.
pub const OWN_HEAD_WITHIN: Duration = Duration::from_secs(4);
/// The most an answer of Anthropic's takes, which its chat asks to be set: as the voice sets it.
const ANTHROPIC_MAX_TOKENS: u32 = 4_096;
const MOST_FILE_BYTES: u64 = 4_096;

/// The person's model's part in the lamp's health, and its publisher's name (which takes no `-`).
pub const HEALTH: &str = "mind-model";
pub const HEALTH_PUBLISHER: &str = "mind_model";
/// The warnings, for a person: as the voice's `voice-keys` gave them.
pub const REFUSED_WORDS: &str = "your own model's key was refused, using the lamp's own";
pub const DOWN_WORDS: &str = "your own model couldn't answer, using the lamp's own";
pub const UNREAD_WORDS: &str = "your own model's settings couldn't be read, using the lamp's own";

/// The person's model, read from the folder.
#[derive(Debug)]
struct Own {
    service: Service,
    route: Route,
    key: String,
}

/// One of the folder's files, trimmed; none when it isn't there or is blank: the unit gives a blank
/// one for each the person hasn't set, as systemd starts no unit whose credential is missing. Read
/// by its group at most, as systemd's copy can show (`ChatModel::from_config_keyed`).
fn file(folder: &Path, name: &str) -> io::Result<Option<String>> {
    let bytes = match read_private(&folder.join(name), MOST_FILE_BYTES, 0o037) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let text = String::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    let text = text.trim();
    Ok((!text.is_empty()).then(|| text.to_owned()))
}

/// The first service with a key, in the order every user of the person's keys takes. A service
/// whose files can't be used is an error, not the next one: the person chose it.
fn read(folder: &Path) -> Result<Option<Own>, (Service, io::Error)> {
    for service in PRECEDENCE {
        match one(folder, service) {
            Ok(None) => {}
            Ok(own) => return Ok(own),
            Err(error) => return Err((service, error)),
        }
    }
    Ok(None)
}

fn one(folder: &Path, service: Service) -> io::Result<Option<Own>> {
    let id = service.id();
    let Some(key) = file(folder, &format!("{id}.key"))? else {
        return Ok(None);
    };
    // Only the OpenAI-compatible and DeepSeek's have an address of the person's.
    let given = match service {
        Service::OpenAiCompatible | Service::DeepSeek => file(folder, &format!("{id}.url"))?,
        _ => None,
    };
    let base = given
        .or_else(|| service.base().map(str::to_owned))
        .ok_or(io::ErrorKind::InvalidData)?;
    // A test's stand-in is on plain loopback.
    let stand_in = cfg!(test) && crate::model::allowed_url(&base);
    if !(https_url(&base) || stand_in) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let model = if service.has_model_file() {
        file(folder, &format!("{id}.model"))?.ok_or(io::ErrorKind::InvalidData)?
    } else {
        crate::model::DEEPSEEK_MODEL.to_owned()
    };
    if !fits_model(&model) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let base = service.chat_base(&base);
    let deepseek = service == Service::DeepSeek
        || service == Service::OpenAiCompatible
            && (model.to_ascii_lowercase().starts_with("deepseek")
                || base
                    .strip_prefix("https://")
                    .and_then(|at| at.split('/').next())
                    == Some("api.deepseek.com"));
    Ok(Some(Own {
        service,
        route: Route {
            url: format!("{base}/chat/completions"),
            model,
            extra: extra(service, deepseek),
            deepseek,
        },
        key,
    }))
}

/// The fields each service is asked with, as the voice asks it: another one may refuse a field it
/// does not know.
fn extra(service: Service, deepseek: bool) -> Map<String, Value> {
    let fields = match service {
        _ if deepseek && service == Service::DeepSeek => {
            json!({"thinking": {"type": "disabled"}, "temperature": REPLY_TEMPERATURE})
        }
        _ if deepseek => json!({"thinking": {"type": "disabled"}}),
        Service::OpenRouter => {
            json!({"provider": {"sort": "latency"}, "reasoning": {"effort": "minimal"}})
        }
        Service::Gemini => json!({"reasoning_effort": "minimal"}),
        Service::Anthropic => json!({"max_tokens": ANTHROPIC_MAX_TOKENS}),
        _ => json!({}),
    };
    match fields {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}

/// What the folder's files looked like when last read: each one's name, change time and size.
type Looked = Vec<(String, Option<(SystemTime, u64)>)>;

fn look(folder: &Path) -> Looked {
    let mut names = Vec::new();
    for service in PRECEDENCE {
        for end in ["key", "url", "model"] {
            names.push(format!("{}.{end}", service.id()));
        }
    }
    names
        .into_iter()
        .map(|name| {
            let seen = std::fs::symlink_metadata(folder.join(&name))
                .ok()
                .and_then(|meta| Some((meta.modified().ok()?, meta.len())));
            (name, seen)
        })
        .collect()
}

/// The person's model as last read: the service's name for the journal, and its chat.
type Theirs = Option<(&'static str, ChatModel)>;

/// The folder as last read, and what the lamp's health says of it: none with no key.
struct Kept {
    looked: Looked,
    theirs: Theirs,
    health: Option<Diagnostic>,
}

/// Well, with the person's model answering.
fn well() -> Diagnostic {
    Diagnostic::ok(HEALTH).with("uses", "own")
}

/// The person's own model when they have one, else the lamp's.
#[derive(Clone)]
pub struct OwnFirst {
    /// None: only ever the lamp's.
    folder: Option<Arc<PathBuf>>,
    lamps: ChatModel,
    kept: Arc<Mutex<Option<Kept>>>,
}

impl OwnFirst {
    pub fn new(folder: Option<PathBuf>, lamps: ChatModel) -> Self {
        Self {
            folder: folder.map(Arc::new),
            lamps,
            kept: Arc::default(),
        }
    }

    /// The person's model now: read again only when a file of the folder changed.
    fn theirs(&self) -> Theirs {
        let folder = self.folder.as_ref()?;
        let looked = look(folder);
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = &*kept
            && kept.looked == looked
        {
            return kept.theirs.clone();
        }
        let had = kept.as_ref().is_some_and(|kept| kept.theirs.is_some());
        let read = read(folder);
        // Changed while it was read: one key could go with another's address. The lamp's own takes
        // this one, and the next ask reads the folder again.
        if look(folder) != looked {
            return None;
        }
        let mut health = None;
        let theirs = match read {
            Ok(None) => {
                if had {
                    eprintln!("pai-mind: the person's own model is gone: the lamp's own answers");
                }
                None
            }
            Ok(Some(own)) => {
                let id = own.service.id();
                match ChatModel::new(own.route, &own.key) {
                    Ok(chat) => {
                        health = Some(well());
                        eprintln!("pai-mind: the person's own model answers ({id})");
                        Some((id, chat.head_within(OWN_HEAD_WITHIN)))
                    }
                    Err(_) => {
                        health = Some(Diagnostic::new(Level::Warn, HEALTH, UNREAD_WORDS));
                        None
                    }
                }
            }
            Err((service, error)) => {
                health = Some(Diagnostic::new(Level::Warn, HEALTH, UNREAD_WORDS));
                eprintln!(
                    "pai-mind: the person's own model can't be read ({}: {}): the lamp's own answers",
                    service.id(),
                    error.kind()
                );
                None
            }
        };
        *kept = Some(Kept {
            looked,
            theirs: theirs.clone(),
            health,
        });
        theirs
    }

    /// What the lamp's health says of the person's model now: none when they have none.
    pub fn health(&self) -> Option<Diagnostic> {
        self.theirs();
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.as_ref()?.health.clone()
    }

    /// `chat`'s last ask went so: kept for [`Self::health`], unless the key changed since.
    fn went(&self, chat: &ChatModel, health: Diagnostic) {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = &mut *kept
            && kept.theirs.as_ref().is_some_and(|(_, now)| now.same(chat))
        {
            kept.health = Some(health);
        }
    }

    /// The chat the next line is asked of, for its connection to be opened ahead.
    pub fn next(&self) -> ChatModel {
        self.theirs()
            .map_or_else(|| self.lamps.clone(), |(_, chat)| chat)
    }
}

impl Model for OwnFirst {
    fn name(&self) -> String {
        match self.theirs() {
            Some((_, theirs)) => theirs.name(),
            None => self.lamps.name(),
        }
    }

    fn by_their_key(&self) -> bool {
        self.theirs().is_some()
    }

    fn looks_back(&self, by: &str) -> bool {
        let theirs = self.theirs().is_some_and(|(_, theirs)| theirs.name() == by);
        theirs || self.lamps.looks_back(by)
    }

    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        self.ask_telling(ask, Arc::new(|_: &str| {}))
    }

    fn ask_telling(&self, ask: Ask, taken: Taken) -> mpsc::Receiver<Piece> {
        let Some((id, theirs)) = self.theirs() else {
            return self.lamps.ask_telling(ask, taken);
        };
        let (tx, rx) = mpsc::channel(64);
        let first_asked = self.clone();
        tokio::spawn(async move {
            let mut answer = theirs.ask_telling(ask.clone(), Arc::clone(&taken));
            // Nothing is handed on before its first word or call, so an answer that gives way
            // was never begun: it isn't said twice.
            let first = tokio::select! {
                first = answer.recv() => first,
                () = tx.closed() => return,
            };
            let mut next = match first {
                Some(piece @ (Piece::Text(_) | Piece::Calls(_))) => {
                    first_asked.went(&theirs, well());
                    Some(piece)
                }
                ended => {
                    let why = match ended {
                        Some(Piece::Failed(why)) => why,
                        Some(Piece::UsageLimit(_)) => USAGE_LIMIT_WHY.to_owned(),
                        Some(_) => "an answer with no word".to_owned(),
                        None => "cut".to_owned(),
                    };
                    eprintln!(
                        "pai-mind: the person's own model ({id}) gave no answer ({why}): the lamp's own answers this one"
                    );
                    answer = first_asked.lamps.ask_telling(ask, taken);
                    let first = tokio::select! {
                        first = answer.recv() => first,
                        () = tx.closed() => None,
                    };
                    // With no status, it may be the lamp's own link that is down: the person's
                    // model is blamed only once the lamp's own has answered.
                    let answered = matches!(first, Some(Piece::Text(_) | Piece::Calls(_)));
                    if why.starts_with("status ") || answered {
                        let refused = why == "status 401" || why == "status 403";
                        let words = if refused { REFUSED_WORDS } else { DOWN_WORDS };
                        let warning = Diagnostic::new(Level::Warn, HEALTH, words);
                        first_asked.went(&theirs, warning.with("uses", "lamp"));
                    }
                    first
                }
            };
            while let Some(piece) = next {
                if tx.send(piece).await.is_err() {
                    return;
                }
                next = tokio::select! {
                    next = answer.recv() => next,
                    () = tx.closed() => return,
                };
            }
        });
        rx
    }
}

#[cfg(test)]
mod tests;
