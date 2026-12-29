//! The sessions Hermes holds for this lamp, one for each turn handed over.
//! A session holds the person's words, so it is written in a file before
//! its turn is handed over and stays there until Hermes has deleted it: one
//! left behind (the gateway gone, pai-tasks restarted, a turn still holding
//! it) is still known, and asked for again at each later look. The run
//! each turn was handed over as is kept there too, with the turn's task,
//! so a restarted pai-tasks follows it again (#13137, [`Handed`]).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::Logger;
use super::http::{self, HttpError, Req, Resp};
use super::runs::KEEP_ENDED;
use crate::RunId;

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct File {
    #[serde(default)]
    sessions: Vec<String>,
    /// The one conversation an earlier pai-tasks kept: deleted as the
    /// others are.
    #[serde(default, skip_serializing)]
    session_id: String,
    /// The newest runs handed over, kept past their sessions' delete.
    #[serde(default)]
    runs: Vec<Handed>,
}

/// A run Hermes took (its 202), as the file keeps it: pai-tasks' task (the
/// store's launch name), the session's key and the run's id. No words.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Handed {
    pub task: String,
    pub session: String,
    pub run: String,
}

pub(crate) struct Sessions {
    path: Option<PathBuf>,
    log: Logger,
    ids: Mutex<Vec<String>>,
    /// The run each session of this start was handed over as.
    runs: Mutex<HashMap<String, RunId>>,
    /// The newest runs handed over, in this start or an earlier one, at
    /// most [`KEEP_ENDED`]: written with the sessions.
    handed: Mutex<Vec<Handed>>,
    /// The sessions whose delete a turn refused in this start: the refusal
    /// is logged once.
    refused: Mutex<HashSet<String>>,
    /// The sessions whose run was asked to stop in this start: asked once.
    stopped: Mutex<HashSet<String>>,
}

impl Sessions {
    pub(crate) fn open(path: Option<PathBuf>, log: Logger) -> Sessions {
        let file: File = path
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let mut ids = file.sessions;
        ids.push(file.session_id);
        ids.retain(|id| !id.is_empty());
        Sessions {
            path,
            log,
            ids: Mutex::new(ids),
            runs: Mutex::default(),
            handed: Mutex::new(file.runs),
            refused: Mutex::default(),
            stopped: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<String>> {
        self.ids.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn held(&self) -> Vec<String> {
        self.lock().clone()
    }

    pub(crate) fn add(&self, id: &str) {
        let mut ids = self.lock();
        if !ids.iter().any(|held| held == id) {
            ids.push(id.to_owned());
            self.save(&ids);
        }
    }

    pub(crate) fn gone(&self, id: &str) {
        let mut ids = self.lock();
        ids.retain(|held| held != id);
        self.save(&ids);
        drop(ids);
        lock(&self.runs).remove(id);
        lock(&self.refused).remove(id);
        lock(&self.stopped).remove(id);
    }

    /// Session `id` was handed over as `run`, for pai-tasks' task `task`:
    /// written in the file at once, before the run is followed.
    pub(crate) fn ran(&self, id: &str, run: &RunId, task: &str) {
        lock(&self.runs).insert(id.to_owned(), run.clone());
        let ids = self.lock();
        {
            let mut handed = lock(&self.handed);
            handed.retain(|kept| kept.run != run.0);
            handed.push(Handed {
                task: task.to_owned(),
                session: id.to_owned(),
                run: run.0.clone(),
            });
            let over = handed.len().saturating_sub(KEEP_ENDED);
            handed.drain(..over);
        }
        self.save(&ids);
    }

    /// The newest run kept for `task`, from this start or an earlier one.
    pub(crate) fn handed(&self, task: &str) -> Option<Handed> {
        lock(&self.handed)
            .iter()
            .rev()
            .find(|kept| kept.task == task)
            .cloned()
    }

    pub(crate) fn run_of(&self, id: &str) -> Option<RunId> {
        lock(&self.runs).get(id).cloned()
    }

    /// A turn refused `id`'s delete: whether for the first time.
    pub(crate) fn refused(&self, id: &str) -> bool {
        lock(&self.refused).insert(id.to_owned())
    }

    /// Whether `id`'s run is to be asked to stop now: the first time only.
    pub(crate) fn stop_once(&self, id: &str) -> bool {
        lock(&self.stopped).insert(id.to_owned())
    }

    fn save(&self, ids: &[String]) {
        let Some(path) = &self.path else {
            return;
        };
        let file = File {
            sessions: ids.to_vec(),
            runs: lock(&self.handed).clone(),
            ..File::default()
        };
        if let Err(e) = write_private(path, &serde_json::to_vec(&file).unwrap_or_default()) {
            (self.log)(&format!("keeping the sessions in {}: {e}", path.display()));
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Why a session is still there.
pub(crate) enum Kept {
    /// Its turn has not let go of it yet.
    Busy(String),
    Failed(HttpError),
}

/// Deletes session `id` with every session Hermes went on in when it made
/// the conversation shorter: Hermes deletes the one it is asked for and
/// leaves the others, so the newest goes first. Before that the pictures its
/// tools gave it, in `folders`: only the conversation says which files are
/// its own.
pub(crate) fn delete(
    base: &str,
    key: &str,
    id: &str,
    folders: &[PathBuf],
    within: Duration,
) -> Result<(), Kept> {
    let deadline = Instant::now() + within;
    let call = |method: &'static str, path: String| -> Result<Resp, Kept> {
        let req = Req::new(method, &path).header("Authorization", format!("Bearer {key}"));
        http::call(base, &req, deadline).map_err(Kept::Failed)
    };
    let mut read_so_far = 0;
    loop {
        let page = call(
            "GET",
            format!(
                "/api/sessions/{id}/messages?include_compacted=true&order=oldest&limit={PAGE}&offset={read_so_far}"
            ),
        )?;
        // Not read, its pictures' names would go with it: asked again later.
        if !matches!(page.status, 200 | 404) {
            return Err(Kept::Failed(HttpError::Io(page.error_words())));
        }
        let page = page.json();
        for name in pictures(&page.to_string()) {
            for folder in folders {
                // Not there: gone already, or in another folder.
                let _ = std::fs::remove_file(folder.join(name));
            }
        }
        let returned = page["data"].as_array().map_or(0, Vec::len);
        if returned < PAGE {
            break;
        }
        read_so_far += returned;
    }
    loop {
        let read = call(
            "GET",
            format!("/api/sessions/{id}/messages?limit=1&order=latest"),
        )?;
        let body = read.json();
        let newest = body
            .get("session_id")
            .and_then(Value::as_str)
            .filter(|_| read.status == 200)
            .unwrap_or(id);
        let deleted = call("DELETE", format!("/api/sessions/{newest}"))?;
        match deleted.status {
            200 | 404 if newest == id => return Ok(()),
            200 => {}
            409 => return Err(Kept::Busy(deleted.error_words())),
            _ => return Err(Kept::Failed(HttpError::Io(deleted.error_words()))),
        }
    }
}

/// The messages read at a time.
const PAGE: usize = 200;

/// The names of Hermes' picture files in `text`, as it names them itself:
/// `img_`, twelve hexadecimal digits and the picture's kind. A name only,
/// never a path: what a conversation says is an agent's word.
fn pictures(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("img_").filter_map(|(at, start)| {
        let id = at + start.len();
        let dot = id + 12;
        let of_its_own = text.get(id..dot)?.bytes().all(|b| b.is_ascii_hexdigit());
        let kind = text.get(dot..)?.strip_prefix('.')?;
        let long = kind.bytes().take_while(u8::is_ascii_alphanumeric).count();
        (of_its_own && long > 0).then(|| &text[at..dot + 1 + long])
    })
}

/// Writes `bytes` to `path` as a 0600 file, whole or not at all.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let tmp = path.with_extension("json.tmp");
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        open.mode(0o600);
    }
    let mut f = open.open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}
