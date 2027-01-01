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
/// The boot this gate runs in, for as long as it runs: taken away as it is stopped on purpose.
pub const RUNS: &str = "runs-in";
/// The voice's record of today's builds (root's), read until [`CARRIED`].
pub const VOICE_RECORD: &str = "/var/lib/pai/voice/mute/record.json";
/// The credential systemd hands the gate a copy of it under.
pub const VOICE_CREDENTIAL: &str = "voice-mute";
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
    /// The same, and a paired computer has it muted beside that: nothing is listened for, its name neither.
    PutToSleepAndMuted,
}

impl Mute {
    /// The stronger of two: any mute over none, and a plain mute over sleep,
    /// since a tap lifts sleep and a plain mute needs its own lift.
    fn with(self, other: Mute) -> Mute {
        match (self, other) {
            (Mute::Muted, _) | (_, Mute::Muted) => Mute::Muted,
            (Mute::PutToSleepAndMuted, _) | (_, Mute::PutToSleepAndMuted) => {
                Mute::PutToSleepAndMuted
            }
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
    /// A paired computer's mute (`voice/mute`'s `control`, `listen.set
    /// false` through pai-control): a person's mute too.
    #[serde(default)]
    pub control: bool,
    /// Who asked (`pai_msgs::GateMuteBy`), or `carried_over`.
    pub by: String,
    /// When, in milliseconds since 1970.
    pub at_ms: u64,
}

impl Record {
    /// Itself as `gate/muted` says it. With the slide closed the lamp is asleep, whoever muted it or
    /// nobody: that is the slide's to say, so nothing of it is kept. A person's plain mute stays one.
    pub fn says(&self, slide_closed: bool) -> pai_msgs::VoiceMute {
        if slide_closed && (self.sleep || !self.persons()) {
            return pai_msgs::VoiceMute {
                muted: true,
                reason: Some(pai_msgs::MuteReason::Sleep),
                muted_by: Some(pai_msgs::MutedBy::Sleep),
                control: self.muted && self.control,
                hears_name: false,
            };
        }
        let by = |by: &String| serde_json::from_value(serde_json::json!(by)).ok();
        let muted_by = self.muted_by.as_ref().and_then(by);
        pai_msgs::VoiceMute {
            muted: self.muted,
            reason: (self.muted && self.sleep).then_some(pai_msgs::MuteReason::Sleep),
            muted_by: match (self.muted, self.sleep) {
                (false, _) => None,
                (true, true) => Some(pai_msgs::MutedBy::Sleep),
                (true, false) => muted_by.filter(|by| *by != pai_msgs::MutedBy::Sleep),
            },
            control: self.muted && self.control,
            hears_name: self.mute() == Mute::PutToSleep,
        }
    }

    /// This one once a sleeping lamp heard its name. None with any mute beside the sleep: then it hears no name.
    pub fn woken(&self, at_ms: u64) -> Option<Record> {
        (self.mute() == Mute::PutToSleep).then(|| Record {
            by: "name".into(),
            at_ms,
            ..Record::open()
        })
    }

    /// The mute once `ask` is taken over this one (contract 0.19, 0.21). A person's and a paired
    /// computer's stand side by side: a computer lifts its own alone, and anybody else's lift both. Asleep
    /// never takes the place of a person's plain mute, since less lifts it.
    pub fn after(&self, ask: &pai_msgs::GateMuteRequest, at_ms: u64) -> Record {
        let name = |value: serde_json::Result<serde_json::Value>| {
            value
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
        };
        let by = name(serde_json::to_value(ask.by)).unwrap_or_else(|| "unknown".into());
        let asked = Record {
            muted: ask.muted,
            by,
            at_ms,
            ..Record::open()
        };
        let computer = ask.by == pai_msgs::GateMuteBy::Computer;
        match (computer, ask.muted) {
            (true, on) if self.persons() => Record {
                control: on,
                muted_by: (self.muted_by.clone()).or_else(|| Some("button".into())),
                ..self.clone()
            },
            (true, on) => Record {
                control: on,
                ..asked
            },
            (false, false) => asked,
            (false, true) => {
                let sleep = ask.reason == Some(pai_msgs::MuteReason::Sleep);
                if sleep && self.persons() {
                    return self.clone();
                }
                let said = ask.muted_by.and_then(|by| name(serde_json::to_value(by)));
                Record {
                    sleep,
                    muted_by: said
                        .or_else(|| Some(if sleep { "sleep" } else { "button" }.to_owned())),
                    control: self.muted && self.control,
                    ..asked
                }
            }
        }
    }

    /// This one once the slide is closed, if that changes it: a sleep is the slide's from then on,
    /// whoever asked for it, and ends with it.
    pub fn slide_closes(&self, at_ms: u64) -> Option<Record> {
        (self.muted && self.sleep).then(|| Record {
            by: "slide".into(),
            at_ms,
            ..Record::open()
        })
    }

    /// This one once the power went, if that changes it: a sleep ends with it, as the plug is the first thing anybody tries
    /// with a lamp that doesn't answer. A mute stays, a paired computer's beside the sleep too.
    pub fn power_ends(&self, at_ms: u64) -> Option<Record> {
        (self.muted && self.sleep).then(|| Record {
            muted: self.control,
            control: self.control,
            by: "power".into(),
            at_ms,
            ..Record::open()
        })
    }

    /// Muted by a person, and not by a paired computer alone, which gives no `muted_by`.
    fn persons(&self) -> bool {
        self.muted && (!self.control || self.sleep || self.muted_by.is_some())
    }

    /// No mute, as a lamp nobody muted starts.
    pub fn open() -> Record {
        Record {
            version: 1,
            muted: false,
            sleep: false,
            muted_by: None,
            control: false,
            by: "none".into(),
            at_ms: 0,
        }
    }

    /// What it shuts the senses for.
    pub fn mute(&self) -> Mute {
        match (self.muted, self.sleep) {
            (false, _) => Mute::Open,
            (true, true) if self.control => Mute::PutToSleepAndMuted,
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
        // The blank credential systemd hands over when the voice has no
        // record (`SetCredential=voice-mute:\n`): no record, as
        // [`carry_over`] reads it.
        Ok(Some(bytes)) if bytes.iter().all(u8::is_ascii_whitespace) => Mute::Open,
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

/// The gate's own record in `dir`, if there is one it can read.
pub fn read(dir: &Path) -> Option<Record> {
    serde_json::from_slice(&bytes_of(&dir.join(FILE)).ok()??).ok()
}

/// The voice's record carried over into the gate's folder `dir`, once
/// (contract 0.19): by the gate itself, as its own user, at its start, from
/// the copy systemd hands it as a credential (`LoadCredential=voice-mute`,
/// the voice's root-owned record; a blank one, one newline, when the voice has none).
/// No root step writes in the gate's folder. Nothing once [`CARRIED`] is
/// there in any form, a link included. A muted voice record becomes the
/// gate's, a sleep a sleep; one that can't be read becomes a mute (`muted_by:
/// unreadable`); none, or an empty one, leaves the gate with none. The mark
/// is made new, never through a link. `Ok(true)` when it carried over now.
pub fn carry_over(dir: &Path, voice_record: &Path) -> io::Result<bool> {
    if fs::symlink_metadata(dir.join(CARRIED)).is_ok() {
        return Ok(false);
    }
    let record = match bytes_of(voice_record) {
        Ok(None) => None,
        Ok(Some(bytes)) if bytes.iter().all(u8::is_ascii_whitespace) => None,
        Ok(Some(bytes)) => Some(
            serde_json::from_slice::<serde_json::Value>(&bytes)
                .ok()
                .and_then(|said| {
                    let muted = said.get("muted")?.as_bool()?;
                    let sleep =
                        muted && said.get("reason").and_then(|r| r.as_str()) == Some("sleep");
                    Some(Record {
                        muted,
                        sleep,
                        muted_by: sleep.then(|| "sleep".to_owned()),
                        by: "carried_over".into(),
                        ..Record::open()
                    })
                })
                .unwrap_or_else(unreadable),
        ),
        Err(_) => Some(unreadable()),
    };
    if let Some(record) = record {
        keep(dir, &record)?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o600)
        .open(dir.join(CARRIED))?;
    fs::File::open(dir)?.sync_all()?;
    Ok(true)
}

/// A record that couldn't be read: a mute, said so.
fn unreadable() -> Record {
    Record {
        muted: true,
        muted_by: Some("unreadable".into()),
        by: "carried_over".into(),
        ..Record::open()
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

/// The record that `mute`, as [`load`]ed, stands for: `kept` when it says so, else one that says why
/// none does, as that one couldn't be read.
pub fn standing(mute: Mute, kept: Option<Record>) -> Record {
    kept.filter(|kept| kept.mute() == mute)
        .unwrap_or_else(|| match mute {
            Mute::Open => Record::open(),
            Mute::Muted => unreadable(),
            Mute::PutToSleep | Mute::PutToSleepAndMuted => Record {
                control: mute == Mute::PutToSleepAndMuted,
                sleep: true,
                ..unreadable()
            },
        })
}

/// `record` kept whole in `dir`'s [`FILE`], 0600: written beside it, synced,
/// moved over it and the folder synced, never through a link. Only once this
/// returns is an ask answered `kept: true`.
pub fn keep(dir: &Path, record: &Record) -> io::Result<()> {
    put(
        dir,
        FILE,
        &serde_json::to_vec(record).map_err(io::Error::other)?,
    )
}

/// `bytes` as `name` in `dir`, all of them or none.
fn put(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let path = dir.join(name);
    let beside = dir.join(format!(".{name}.new"));
    match fs::remove_file(&beside) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o600)
        .open(&beside)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&beside, &path)?;
    fs::File::open(dir)?.sync_all()
}

/// Whether the power went while a gate ran: its mark ([`RUNS`]) is still in `dir`, of another boot than `boot`. An update, a program begun
/// again and a reboot each stop it first, and a gate that crashed begins again in the same boot. Not known is no.
pub fn power_went(dir: &Path, boot: &str) -> bool {
    bytes_of(&dir.join(RUNS))
        .ok()
        .flatten()
        .and_then(|mark| String::from_utf8(mark).ok())
        .is_some_and(|ran_in| !ran_in.trim().is_empty() && ran_in.trim() != boot)
}

/// The sleep kept in `dir` ended with the power, if one is: whether it was.
pub fn ends_with_the_power(dir: &Path, at_ms: u64) -> io::Result<bool> {
    match read(dir).and_then(|kept| kept.power_ends(at_ms)) {
        Some(awake) => keep(dir, &awake).map(|()| true),
        None => Ok(false),
    }
}

/// Marks in `dir` that a gate runs in `boot`, synced.
pub fn runs(dir: &Path, boot: &str) -> io::Result<()> {
    put(dir, RUNS, boot.as_bytes())
}

/// Takes that mark away: the gate is stopped on purpose.
pub fn stops(dir: &Path) -> io::Result<()> {
    match fs::remove_file(dir.join(RUNS)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => fs::File::open(dir)?.sync_all(),
    }
}

/// The mute as it stands, and whether it is on the disk yet.
#[derive(Debug)]
pub struct Standing {
    mute: Record,
    kept: bool,
}

impl Standing {
    /// The mute read at start.
    pub fn from(mute: Record) -> Standing {
        Standing { mute, kept: true }
    }

    /// The mute the senses go by.
    pub fn now(&self) -> &Record {
        &self.mute
    }

    /// `next` in `dir`, synced before it is answered as kept (contract 0.19). A mute stands before
    /// that, as closing is always safe, and also when it can't be written yet: `Ok(false)`, and
    /// [`Self::keep_in`] writes it once the disk takes it. A lift that can't be written lifts nothing.
    pub fn take(&mut self, dir: &Path, next: Record) -> io::Result<bool> {
        let written = keep(dir, &next);
        if let Err(error) = &written
            && !next.muted
        {
            return Err(io::Error::new(error.kind(), error.to_string()));
        }
        self.mute = next;
        self.kept = written.is_ok();
        Ok(self.kept)
    }

    /// `next`, which shuts no less than this one did: it stands at once, and [`Self::keep_in`] writes it.
    pub fn becomes(&mut self, next: Record) {
        self.mute = next;
        self.kept = false;
    }

    /// A mute that isn't written yet, written now if it can be: whether it was.
    pub fn keep_in(&mut self, dir: &Path) -> bool {
        if self.kept || keep(dir, &self.mute).is_err() {
            return false;
        }
        self.kept = true;
        true
    }
}
