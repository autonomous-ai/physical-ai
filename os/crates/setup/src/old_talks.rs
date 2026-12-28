//! The old voice's records of talks, on a lamp whose build no longer has the
//! old voice: what the owner had goes on, two weeks at most, then gone.
//!
//! Two kinds and nothing else, by path under [`VOICE`]: a run's folder
//! `sessions/<32 hex>` (also one the old cleaner had already moved to
//! `sessions/.lamp-records-trash/`) and
//! `first-output/first-output-<run>.jsonl`. No link is followed.
//!
//! A "forget" the owner asked for that still waits ([`FORGET`]) is sent to
//! their account first. Until the server has taken all of it, nothing is
//! removed. Once no record and no forget is left, [`DONE`] is written and the
//! unit is not run again.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub const VOICE: &str = "/var/lib/pai/voice";
pub const FORGET: &str = "history-forget.json";
/// Where the old voice's second route has the account's address and the file
/// with the lamp's key.
pub const ACCOUNT: &str = "/etc/pai/voice/second.json";
/// Put by hand on a lamp whose owner has not agreed to any deletion (the test
/// lamp), before it takes a build with this job: while it is there, or can't
/// be asked about, no record is removed. A waiting forget still goes out.
pub const KEEP: &str = "/var/lib/pai/voice/keep-talks";
pub const DONE: &str = "/var/lib/pai/voice/onboarding/old-talks-done";

/// With one run a day, gone by 14 days of age.
const MOST_AGE: Duration = Duration::from_secs(13 * 24 * 60 * 60);
const TRASH: &str = ".lamp-records-trash";
const MOST_IDS_A_CALL: usize = 100;

/// The old voice's queue of forgets, as it wrote it.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Pending {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    lamp: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    epoch: Option<String>,
    #[serde(default)]
    all: BTreeSet<String>,
    #[serde(default)]
    ids: BTreeMap<String, BTreeSet<String>>,
}

impl Pending {
    fn is_empty(&self) -> bool {
        !self.lamp && self.all.is_empty() && self.ids.values().all(BTreeSet::is_empty)
    }

    /// The next call's body, as the old voice sent it.
    fn next(&self) -> Option<serde_json::Value> {
        if self.lamp {
            return Some(serde_json::json!({"all": true, "every_person": true}));
        }
        if let Some(person) = self.all.iter().next() {
            return Some(serde_json::json!({"all": true, "person": person}));
        }
        let ids = self.ids.values().find(|ids| !ids.is_empty())?;
        let ids: Vec<&String> = ids.iter().take(MOST_IDS_A_CALL).collect();
        Some(serde_json::json!({ "ids": ids }))
    }

    /// Takes off what `next` asked for.
    fn done(&mut self) {
        if self.lamp {
            self.lamp = false;
        } else if let Some(person) = self.all.pop_first() {
            self.ids.remove(&person);
        } else if let Some(ids) = self.ids.values_mut().find(|ids| !ids.is_empty()) {
            for _ in 0..MOST_IDS_A_CALL {
                ids.pop_first();
            }
        }
        self.ids.retain(|_, ids| !ids.is_empty());
    }
}

/// One delete posted to the account: `Ok` when the answer is 2xx. https only,
/// no redirect followed.
pub async fn post(url: &str, key: &str, body: Vec<u8>) -> Result<(), String> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let tls = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|error| error.to_string())?
    .with_root_certificates(roots)
    .with_no_client_auth();
    let answer = reqwest::Client::builder()
        .tls_backend_preconfigured(tls)
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| error.to_string())?
        .post(url)
        .header("x-api-key", key)
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if answer.status().is_success() {
        Ok(())
    } else {
        Err(format!("HTTP {}", answer.status().as_u16()))
    }
}

/// Why [`KEEP`] keeps every record.
#[derive(Debug, PartialEq, Eq)]
pub enum Keep {
    /// The file is there.
    There,
    /// It could not be asked about. Said at every run: on a lamp at home this
    /// would otherwise stay unseen for months.
    Unknown(String),
}

impl Keep {
    /// Only "not found" lets the two weeks go on.
    fn ask(path: &Path) -> Option<Self> {
        match fs::symlink_metadata(path) {
            Ok(_) => Some(Self::There),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => Some(Self::Unknown(error.to_string())),
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Ran {
    pub removed: usize,
    pub left: usize,
    /// Set when [`KEEP`] stopped the run: nothing was removed.
    pub keep: Option<Keep>,
    /// Why a waiting forget could not be sent; nothing was removed then.
    pub forget_waits: Option<String>,
}

/// Posts one delete to the account.
pub type Send<'a> = dyn FnMut(&str, &str, &[u8]) -> Result<(), String> + 'a;

/// One run. `send` posts one delete to the account: the address, the lamp's
/// key and the body; `Ok` only when the server took it.
pub fn run(root: &Path, now: SystemTime, send: &mut Send<'_>) -> io::Result<Ran> {
    let at = |path: &str| root.join(path.trim_start_matches('/'));
    let voice = at(VOICE);
    let mut ran = Ran {
        keep: Keep::ask(&at(KEEP)),
        ..Ran::default()
    };
    ran.forget_waits = forget(root, &voice.join(FORGET), send).err();
    if ran.keep.is_some() || ran.forget_waits.is_some() {
        // Only for the journal: a folder that cannot be read counts none.
        ran.left = records(&voice).map_or(0, |records| records.len());
        return Ok(ran);
    }
    for (path, folder) in records(&voice)? {
        // A record that can't be read is kept and counted.
        let old = newest(&path)
            .is_ok_and(|newest| now.duration_since(newest).is_ok_and(|age| age > MOST_AGE));
        if !old {
            ran.left += 1;
            continue;
        }
        if folder {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
        ran.removed += 1;
    }
    if ran.left == 0 {
        let done = at(DONE);
        if let Some(folder) = done.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(done, b"")?;
    }
    Ok(ran)
}

/// Sends what waits, one call at a time, and keeps the file at what is left.
fn forget(root: &Path, file: &Path, send: &mut Send<'_>) -> Result<(), String> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("{FORGET}: {error}")),
    };
    let mut pending: Pending =
        serde_json::from_slice(&bytes).map_err(|error| format!("{FORGET}: {error}"))?;
    if pending.is_empty() {
        return Ok(());
    }
    let (url, key) = account(root)?;
    while let Some(body) = pending.next() {
        send(&url, &key, body.to_string().as_bytes())?;
        pending.done();
        let bytes = serde_json::to_vec(&pending).map_err(|error| error.to_string())?;
        let new = file.with_extension("json.new");
        fs::write(&new, bytes)
            .and_then(|()| {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&new, fs::Permissions::from_mode(0o600))
            })
            .and_then(|()| fs::rename(&new, file))
            .map_err(|error| format!("{FORGET}: {error}"))?;
    }
    Ok(())
}

/// The delete's address and the lamp's key. Only an https address of the
/// account is asked, as the old voice did.
fn account(root: &Path) -> Result<(String, String), String> {
    #[derive(Deserialize)]
    struct Account {
        llm_base_url: String,
        llm_credential_file: PathBuf,
    }
    let at = |path: &Path| root.join(path.strip_prefix("/").unwrap_or(path));
    let bytes = fs::read(at(Path::new(ACCOUNT))).map_err(|error| format!("{ACCOUNT}: {error}"))?;
    let account: Account =
        serde_json::from_slice(&bytes).map_err(|error| format!("{ACCOUNT}: {error}"))?;
    let base = account.llm_base_url.trim().trim_end_matches('/');
    if !base.starts_with("https://") {
        return Err(format!("{ACCOUNT}: the address is not https"));
    }
    let base = base.strip_suffix("/v1").unwrap_or(base);
    let key = fs::read_to_string(at(&account.llm_credential_file))
        .map_err(|error| format!("the lamp's key: {error}"))?;
    Ok((
        format!("{base}/history/turns/delete"),
        key.trim().to_owned(),
    ))
}

/// Every record there is: its path, and whether it is a folder.
fn records(voice: &Path) -> io::Result<Vec<(PathBuf, bool)>> {
    let mut found = Vec::new();
    let sessions = voice.join("sessions");
    for folder in [sessions.join(TRASH), sessions] {
        for (name, path, kind) in entries(&folder)? {
            let session =
                name.len() == 32 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            if session && kind.is_dir() {
                found.push((path, true));
            }
        }
    }
    for (name, path, kind) in entries(&voice.join("first-output"))? {
        if name.starts_with("first-output-") && name.ends_with(".jsonl") && kind.is_file() {
            found.push((path, false));
        }
    }
    Ok(found)
}

/// A folder's entries; none if it is not there or is a link.
fn entries(folder: &Path) -> io::Result<Vec<(String, PathBuf, fs::FileType)>> {
    match fs::symlink_metadata(folder) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Ok(Vec::new()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if let Ok(name) = entry.file_name().into_string() {
            found.push((name, entry.path(), entry.file_type()?));
        }
    }
    Ok(found)
}

/// The newest change to the record or to anything in it.
fn newest(path: &Path) -> io::Result<SystemTime> {
    let metadata = fs::symlink_metadata(path)?;
    let mut newest_so_far = metadata.modified()?;
    if metadata.is_dir() {
        for entry in fs::read_dir(path)? {
            newest_so_far = newest_so_far.max(newest(&entry?.path())?);
        }
    }
    Ok(newest_so_far)
}

#[cfg(test)]
mod tests;
