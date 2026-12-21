//! A person's mute, as the gate keeps it (contract 0.19, "A person's mute,
//! and what the senses may take"). Kept in the gate's own state folder,
//! synced before an ask is answered `kept`, and read before the gate first
//! says anything. No record is no mute; a record that can't be read is a
//! mute. Until the carry-over from the voice is marked done, the voice's old
//! record is read too, and a mute there is a mute, so a carry-over that
//! failed or never ran never opens a lamp that was muted.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

/// The gate's record, in its state folder.
pub const FILE: &str = "mute.json";
/// Present once the install step has carried the voice's record over.
pub const CARRIED: &str = "carried-over";
/// The voice's record of today's builds (root's), read until [`CARRIED`].
pub const VOICE_RECORD: &str = "/var/lib/pai/voice/mute/record.json";
/// The most bytes of a record read.
const MOST_BYTES: u64 = 4096;

/// What closes the senses for a person, if anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mute {
    /// No mute.
    Open,
    /// A person's mute (`why: "muted"`), or a record that can't be read.
    Muted,
    /// A person put the lamp to sleep (`why: "put_to_sleep"`): a mute a tap
    /// on the head lifts.
    PutToSleep,
}

impl Mute {
    /// The stronger of two: any mute over none, and a plain mute over sleep,
    /// since a tap lifts sleep and a plain mute needs its own lift.
    fn with(self, other: Mute) -> Mute {
        match (self, other) {
            (Mute::Muted, _) | (_, Mute::Muted) => Mute::Muted,
            (Mute::PutToSleep, _) | (_, Mute::PutToSleep) => Mute::PutToSleep,
            _ => Mute::Open,
        }
    }
}

/// The gate's record of a person's mute.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub version: u32,
    pub muted: bool,
    /// Put to sleep (`gate/mute`'s `reason: "sleep"`): a mute a tap on the
    /// head lifts.
    #[serde(default)]
    pub sleep: bool,
    /// Who or what muted, as `voice/mute` says it (`sleep`, `button`,
    /// `restart_guard`, `unreadable`; contract 0.21): the restart guard's
    /// mute stays apart from a person's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted_by: Option<String>,
    /// Who asked: `button`, `head`, `computer` or `voice`.
    pub by: String,
    /// When, in milliseconds since 1970.
    pub at_ms: u64,
}

impl Record {
    fn mute(&self) -> Mute {
        match (self.muted, self.sleep) {
            (false, _) => Mute::Open,
            (true, true) => Mute::PutToSleep,
            (true, false) => Mute::Muted,
        }
    }
}

/// A file's bytes: `Ok(None)` when there is none, an error when it can't be
/// read or is too large.
fn bytes_of(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(MOST_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MOST_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "too large"));
    }
    Ok(Some(bytes))
}

/// The gate's own record in `dir`.
fn own(dir: &Path) -> Mute {
    match bytes_of(&dir.join(FILE)) {
        Ok(None) => Mute::Open,
        Ok(Some(bytes)) => serde_json::from_slice::<Record>(&bytes)
            .map(|record| record.mute())
            .unwrap_or(Mute::Muted),
        Err(_) => Mute::Muted,
    }
}

/// The voice's record of today's builds (`pai_controls::mute::MuteRecord`):
/// `muted`, and `reason: "sleep"` for a lamp put to sleep. Read as plain
/// JSON, so the gate needs nothing of the controls' crate.
fn voice(path: &Path) -> Mute {
    match bytes_of(path) {
        Ok(None) => Mute::Open,
        Ok(Some(bytes)) => match serde_json::from_slice::<serde_json::Value>(&bytes) {
            Ok(record) => match record.get("muted").and_then(serde_json::Value::as_bool) {
                Some(false) => Mute::Open,
                Some(true) if record.get("reason").and_then(|r| r.as_str()) == Some("sleep") => {
                    Mute::PutToSleep
                }
                _ => Mute::Muted,
            },
            Err(_) => Mute::Muted,
        },
        Err(_) => Mute::Muted,
    }
}

/// A person's mute as the gate starts: its own record in `dir`, and the
/// voice's at `voice_record` too until the carry-over is marked done there.
pub fn load(dir: &Path, voice_record: &Path) -> Mute {
    let own = own(dir);
    if dir.join(CARRIED).exists() {
        own
    } else {
        own.with(voice(voice_record))
    }
}

/// `record` kept whole in `dir`'s [`FILE`], 0600: written beside it, synced,
/// moved over it and the folder synced, never through a link. Only once this
/// returns is an ask answered `kept: true`.
pub fn keep(dir: &Path, record: &Record) -> io::Result<()> {
    let path = dir.join(FILE);
    let beside = dir.join(format!(".{FILE}.new"));
    match fs::remove_file(&beside) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let json = serde_json::to_vec(record).map_err(io::Error::other)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o600)
        .open(&beside)?;
    file.write_all(&json)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&beside, &path)?;
    fs::File::open(dir)?.sync_all()
}
