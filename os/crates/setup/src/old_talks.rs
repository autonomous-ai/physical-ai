//! The old voice's records of talks, on a lamp whose build no longer has the
//! old voice: what the owner had goes on, two weeks at most, then gone.
//!
//! Three kinds and nothing else, by path under [`VOICE`]: a run's folder
//! `sessions/<32 hex>` (also one the old cleaner had already moved to
//! `sessions/.lamp-records-trash/`) and
//! `first-output/first-output-<run>.jsonl`, and the folder of a moment somebody
//! marked, `marked/<unix ms>-<session id>`, gone 7 days after it was made, as
//! was promised (os/docs/marked.md). No link is followed.
//!
//! Nothing goes while the clock isn't synchronized. Known: a lamp has no
//! battery clock, so a talk from the first minute after weeks without power
//! carries an old time and can go early.
//!
//! Nothing is sent anywhere. The old voice's queue of "forgets"
//! (`history-forget.json`) lies where it is, not read and not touched.
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub const VOICE: &str = "/var/lib/pai/voice";
/// Put by hand on a lamp whose owner has not agreed to any deletion (the test
/// lamp), before it takes a build with this job: while it is there, or can't
/// be asked about, no record is removed.
pub const KEEP: &str = "/var/lib/pai/voice/keep-talks";

/// With one run a day, gone by 14 days of age.
const MOST_AGE: Duration = Duration::from_secs(13 * 24 * 60 * 60);
/// The same for a marked moment's 7 days, by the time in its folder's name.
const MARKED_AGE: Duration = Duration::from_secs(6 * 24 * 60 * 60);
const TRASH: &str = ".lamp-records-trash";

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
    /// Of those left, how many were old enough and could not be removed; the next run tries them again.
    pub stuck: usize,
    /// The clock isn't synchronized: nothing was removed.
    pub unset: bool,
}

/// One run. `synced`: the system says its clock is synchronized.
pub fn run(root: &Path, now: SystemTime, synced: bool) -> io::Result<Ran> {
    let at = |path: &str| root.join(path.trim_start_matches('/'));
    let voice = at(VOICE);
    let mut ran = Ran {
        keep: Keep::ask(&at(KEEP)),
        ..Ran::default()
    };
    ran.unset = ran.keep.is_none() && !synced;
    if ran.keep.is_some() || ran.unset {
        // Only for the journal: a folder that cannot be read counts none.
        ran.left = records(&voice).map_or(0, |records| records.len());
        return Ok(ran);
    }
    for (path, folder, marked) in records(&voice)? {
        let older = |than, most| now.duration_since(than).is_ok_and(|age| age > most);
        // A record that can't be read is kept and counted.
        let old = match marked {
            Some(made) => older(made, MARKED_AGE),
            None => newest(&path).is_ok_and(|newest| older(newest, MOST_AGE)),
        };
        let removed = old
            && if folder {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            }
            .is_ok();
        if removed {
            ran.removed += 1;
        } else {
            ran.left += 1;
            ran.stuck += usize::from(old);
        }
    }
    Ok(ran)
}

/// A record's path, whether it is a folder, and for a marked moment when it was
/// made.
type Record = (PathBuf, bool, Option<SystemTime>);

/// Every record there is.
fn records(voice: &Path) -> io::Result<Vec<Record>> {
    let mut found = Vec::new();
    let sessions = voice.join("sessions");
    for folder in [sessions.join(TRASH), sessions] {
        for (name, path, kind) in entries(&folder)? {
            if is_run(&name) && kind.is_dir() {
                found.push((path, true, None));
            }
        }
    }
    for (name, path, kind) in entries(&voice.join("first-output"))? {
        if name.starts_with("first-output-") && name.ends_with(".jsonl") && kind.is_file() {
            found.push((path, false, None));
        }
    }
    for (name, path, kind) in entries(&voice.join("marked"))? {
        // Only the old voice's own names: what somebody named by hand with a date
        // would else read as long ago.
        let made = name
            .split_once('-')
            .filter(|(ms, id)| {
                ms.len() == 13 && ms.bytes().all(|b| b.is_ascii_digit()) && is_run(id)
            })
            .and_then(|(ms, _)| ms.parse().ok())
            .and_then(|ms| SystemTime::UNIX_EPOCH.checked_add(Duration::from_millis(ms)));
        if let Some(made) = made
            && kind.is_dir()
        {
            found.push((path, true, Some(made)));
        }
    }
    Ok(found)
}

/// A session id: the name of a run's folder, and the second half of a mark's.
fn is_run(name: &str) -> bool {
    name.len() == 32 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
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
