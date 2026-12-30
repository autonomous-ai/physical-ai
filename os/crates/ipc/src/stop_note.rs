//! A unit's own word on why it stopped, for the crash report
//! (`docs/cloud.md`, "Health and crash reports"): a fixed name of why, and
//! the source line that decided it, or for a panic where it panicked.
//! Never a message, a payload or any text the unit was given.
//!
//! The unit writes it in its own runtime folder (`$RUNTIME_DIRECTORY`, the
//! unit's `RuntimeDirectory=`) as it stops; systemd runs `pai-cloud
//! exit-note` as the unit's `ExecStopPost=`, before it removes that folder,
//! and the note is taken into the exit note only when it names the run's
//! own main process ([`read`]). Any unit can: a fixed name from its own list
//! in [`pai_msgs::body_stop`] (only pai-body's so far), and the line where
//! it decided, with [`crate::site!`]. Writing one never fails a stop.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

/// The note's file in the unit's runtime folder.
pub const FILE: &str = "stop-note.json";
/// The most one crash report may be, in bytes: `pai-cloud`'s
/// `reports::MOST_BYTES` is this one. A note is a part of a report, so it
/// is the most a note may be and the most read too.
pub const MOST_BYTES: usize = 4_096;
/// The kind a panic's note says.
pub const PANIC: &str = "panic";

/// A line of this build's source: its path from the workspace's root, as
/// `file!()` gives it, and its line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Site {
    pub file: &'static str,
    pub line: u32,
}

impl From<&'static std::panic::Location<'static>> for Site {
    fn from(at: &'static std::panic::Location<'static>) -> Self {
        Self {
            file: at.file(),
            line: at.line(),
        }
    }
}

/// The [`Site`] where it is written.
#[macro_export]
macro_rules! site {
    () => {
        $crate::stop_note::Site {
            file: file!(),
            line: line!(),
        }
    };
}

/// A line of source as a note keeps it: read back as text, so checked
/// again where it is used (the crash report holds it to this build's own
/// files).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub file: String,
    pub line: u32,
}

/// What a note holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// The fixed name of why it stopped, or [`PANIC`].
    pub kind: String,
    /// Where it was decided, or where it panicked.
    pub at: Option<Line>,
    /// For a panic: whether it panicked on the process's main thread, never
    /// a thread's own name, which may be made of anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_thread: Option<bool>,
    /// The process that wrote it, held to the run's main process.
    pub pid: u32,
}

/// The unit's runtime folder: the first of `$RUNTIME_DIRECTORY`, which
/// systemd sets for every command of a unit with `RuntimeDirectory=`.
pub fn folder() -> Option<PathBuf> {
    let given = std::env::var_os("RUNTIME_DIRECTORY")?;
    let first = given.to_str()?.split(':').next()?;
    let path = PathBuf::from(first);
    (path.is_absolute() && !first.is_empty()).then_some(path)
}

/// Say that this process stops for `kind`, decided at `at`. Nothing when
/// the unit has no runtime folder.
pub fn write(kind: &str, at: Option<Site>) -> io::Result<()> {
    let Some(folder) = folder() else {
        return Ok(());
    };
    write_in(&folder, &note(kind, at))
}

fn line(site: Site) -> Line {
    Line {
        file: site.file.to_owned(),
        line: site.line,
    }
}

fn note(kind: &str, at: Option<Site>) -> Note {
    Note {
        kind: kind.to_owned(),
        at: at.map(line),
        main_thread: None,
        pid: std::process::id(),
    }
}

/// [`write`], in `folder`: whole, by a rename, readable by the note's
/// reader.
pub fn write_in(folder: &Path, note: &Note) -> io::Result<()> {
    let bytes = serde_json::to_vec(note)?;
    if bytes.len() > MOST_BYTES {
        return Err(io::Error::other("stop note too large"));
    }
    let temporary = folder.join(format!(".{FILE}.{}", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .mode(0o644)
        .open(&temporary)?;
    file.set_permissions(fs::Permissions::from_mode(0o644))?;
    file.write_all(&bytes)?;
    drop(file);
    fs::rename(&temporary, folder.join(FILE))
}

/// The note in `folder`, if it is a plain file of at most [`MOST_BYTES`]
/// written by `pid`, the run's main process; else none. A note of an
/// earlier run, or of another process, is never taken.
pub fn read(folder: &Path, pid: u32) -> Option<Note> {
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32)
        .open(folder.join(FILE))
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MOST_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MOST_BYTES {
        return None;
    }
    let note: Note = serde_json::from_slice(&bytes).ok()?;
    (pid != 0 && note.pid == pid).then_some(note)
}

/// Keep a panic's place in a note as well as whatever panic hook was there
/// before, which still runs after (the log relay's, a part's own): where it
/// panicked, from its `Location`, and whether on the main thread. Never the
/// panic's message or payload, never a thread's name. One line at the top
/// of a unit's `main`, after its log relay.
pub fn on_panic() {
    on_panic_in(folder());
}

/// [`on_panic`], its note kept in `folder`: none, nothing kept.
pub fn on_panic_in(folder: Option<PathBuf>) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(folder) = &folder {
            let mut note = note(PANIC, None);
            note.at = info.location().map(|at| Line {
                file: at.file().to_owned(),
                line: at.line(),
            });
            note.main_thread = Some(std::thread::current().name() == Some("main"));
            let _ = write_in(folder, &note);
        }
        before(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_read_back_only_for_its_own_process() {
        let folder = tempfile::tempdir().unwrap();
        let at = crate::site!();
        assert_eq!(at.file, "crates/ipc/src/stop_note.rs");
        let written = note("first_read_timeout", Some(at));
        write_in(folder.path(), &written).unwrap();
        let mode = fs::metadata(folder.path().join(FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o644);
        assert_eq!(read(folder.path(), std::process::id()), Some(written));
        // Another process's, or one of no process: not taken.
        assert_eq!(read(folder.path(), std::process::id() + 1), None);
        assert_eq!(read(folder.path(), 0), None);
        // Too long, not a note, or not a plain file: not taken.
        let path = folder.path().join(FILE);
        fs::write(&path, vec![b' '; MOST_BYTES + 1]).unwrap();
        assert_eq!(read(folder.path(), std::process::id()), None);
        fs::write(&path, b"Alice said s3cret").unwrap();
        assert_eq!(read(folder.path(), std::process::id()), None);
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink("/etc/hostname", &path).unwrap();
        assert_eq!(read(folder.path(), std::process::id()), None);
    }
}
