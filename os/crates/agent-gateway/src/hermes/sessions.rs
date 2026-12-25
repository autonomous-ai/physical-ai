//! The sessions Hermes holds for this lamp, one for each turn handed over.
//! A session holds the person's words, so it is written in a file before
//! its turn is handed over and stays there until Hermes has deleted it: one
//! left behind (the gateway gone, pai-tasks restarted) is still known, and
//! deleted at the next look.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::Logger;
use super::http::{self, HttpError, Req, Resp};

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct File {
    #[serde(default)]
    sessions: Vec<String>,
    /// The one conversation an earlier pai-tasks kept: deleted as the
    /// others are.
    #[serde(default, skip_serializing)]
    session_id: String,
}

pub(crate) struct Sessions {
    path: Option<PathBuf>,
    log: Logger,
    ids: Mutex<Vec<String>>,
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
    }

    fn save(&self, ids: &[String]) {
        let Some(path) = &self.path else {
            return;
        };
        let file = File {
            sessions: ids.to_vec(),
            ..File::default()
        };
        if let Err(e) = write_private(path, &serde_json::to_vec(&file).unwrap_or_default()) {
            (self.log)(&format!("keeping the sessions in {}: {e}", path.display()));
        }
    }
}

/// Why a session is still there.
pub(crate) enum Kept {
    /// Its turn has not let go of it yet.
    Busy(String),
    Failed(HttpError),
}

/// Deletes session `id` with every session Hermes went on in when it made
/// the conversation shorter: Hermes deletes the one it is asked for and
/// leaves the others, so the newest goes first.
pub(crate) fn delete(base: &str, key: &str, id: &str, within: Duration) -> Result<(), Kept> {
    let deadline = Instant::now() + within;
    let call = |method: &'static str, path: String| -> Result<Resp, Kept> {
        let req = Req::new(method, &path).header("Authorization", format!("Bearer {key}"));
        http::call(base, &req, deadline).map_err(Kept::Failed)
    };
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
