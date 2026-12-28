//! The old voice's records of talks, on a lamp whose build no longer has the
//! old voice: what the owner had goes on, two weeks at most, then gone.
//!
//! Two kinds and nothing else, by path under [`VOICE`]: a run's folder
//! `sessions/<32 hex>` (also one the old cleaner had already moved to
//! `sessions/.lamp-records-trash/`) and
//! `first-output/first-output-<run>.jsonl`. No link is followed.
//!
//! Once no record is left and the old voice's unit is gone, [`DONE`] is
//! written and the unit is not run again.
//! Nothing is sent anywhere, and the old voice's other files are not touched.
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub const VOICE: &str = "/var/lib/pai/voice";
/// Put by hand on a lamp whose owner has not agreed to any deletion (the test
/// lamp), before it takes a build with this job: while it is there, or can't
/// be asked about, no record is removed. An empty file counts.
pub const KEEP: &str = "/var/lib/pai/voice/keep-talks";
pub const DONE: &str = "/var/lib/pai/voice/onboarding/old-talks-done";
/// The old voice's unit. While a lamp has it, it may run again and write
/// records, however it stands now, so the job is never done with that lamp.
pub const OLD_VOICE: &str = "/etc/systemd/system/pai-voice.service";

/// With one run a day, gone by 14 days of age.
const MOST_AGE: Duration = Duration::from_secs(13 * 24 * 60 * 60);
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
}

/// One run. `clock_set`: the clock has been set from the network this boot
/// (`pai_ipc::clock_synced`). Until then an age says nothing, as one read by a
/// clock that stands ahead would take a new record for an old one.
pub fn run(root: &Path, now: SystemTime, clock_set: bool) -> io::Result<Ran> {
    let at = |path: &str| root.join(path.trim_start_matches('/'));
    let voice = at(VOICE);
    let mut ran = Ran {
        keep: Keep::ask(&at(KEEP)),
        ..Ran::default()
    };
    if ran.keep.is_some() || !clock_set {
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
        let removed = if folder {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        // One that can't be removed is left and counted, and the rest go.
        match removed {
            Ok(()) => ran.removed += 1,
            Err(_) => ran.left += 1,
        }
    }
    let gone = fs::symlink_metadata(at(OLD_VOICE))
        .is_err_and(|error| error.kind() == io::ErrorKind::NotFound);
    if ran.left == 0 && gone {
        let done = at(DONE);
        if let Some(folder) = done.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(done, b"")?;
    }
    Ok(ran)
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
