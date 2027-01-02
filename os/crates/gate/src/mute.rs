//! A person's mute, as the gate keeps it (contract 0.19, "A person's mute,
//! and what the senses may take"). Kept in the gate's own state folder,
//! synced before an ask is answered `kept`, and read before the gate first
//! says anything. No record is no mute; a record that can't be read is a
//! mute. Until what the voice's old record says is taken over, that record
//! is read too, and a mute there is a mute, so a carry-over that failed or
//! never ran never opens a lamp that was muted. An older build may run in
//! between and take a mute of its own: its record then reads other than the
//! one taken over, and is the newer word.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
};

/// The gate's record, in its state folder.
pub const FILE: &str = "mute.json";
/// Present once the voice's record is carried over, and what that record then was, byte for byte (one newline for none). An
/// empty one is an older build's, which didn't keep it.
pub const CARRIED: &str = "carried-over";
/// The voice's record of today's builds (root's), read until [`CARRIED`].
pub const VOICE_RECORD: &str = "/var/lib/pai/voice/mute/record.json";
/// The credential systemd hands the gate a copy of it under.
pub const VOICE_CREDENTIAL: &str = "voice-mute";
/// What the voice's restart guard leaves beside that record, by the record's own name with this behind it: the record says
/// "muted" for as long as the voice runs unmuted, so that a fault can't open it, and this says that it was only the guard.
pub const GUARD_MARK: &str = ".restart-guard";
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

    /// As the voice's record of an older build can say it, which knows one reason at a time: a computer's mute beside a sleep
    /// is a mute, as its name must not wake it.
    fn in_the_voices(self) -> Mute {
        match self {
            Mute::PutToSleepAndMuted => Mute::Muted,
            other => other,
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

/// Whether the voice's `record` at `path` is only its restart guard's: nobody had muted the lamp, and the voice ended before it
/// could say so, by a fault, a kill or without power. A crash never mutes, only a person does (#9961), and a lamp that is updated
/// in that moment would stay deaf. As the voice takes it itself (`released_after_power_cut`): the mark beside it is two lines,
/// the record's own `clock_id` and `through_us`, over a mute with no reason. Anything else is a person's: a mute of theirs
/// moves `through_us` on, so a mark left over names it no more, and a sleep has its reason.
fn only_the_guards(record: &serde_json::Value, path: &Path) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    let mut mark = name.to_owned();
    mark.push(GUARD_MARK);
    let Ok(Some(bytes)) = bytes_of(&path.with_file_name(mark)) else {
        return false;
    };
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return false;
    };
    let mut lines = text.lines();
    let (Some(clock_id), Some(through_us), None) = (lines.next(), lines.next(), lines.next())
    else {
        return false;
    };
    !clock_id.is_empty()
        && record["muted"] == true
        && record.get("reason").is_none_or(|reason| reason.is_null())
        && record["clock_id"] == clock_id
        && record["through_us"].as_u64().is_some()
        && record["through_us"].as_u64() == through_us.parse().ok()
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
        Ok(Some(bytes)) if blank(&bytes) => Mute::Open,
        Ok(Some(bytes)) => voice_of(&bytes, path),
        Err(_) => Mute::Muted,
    }
}

/// What the voice's record `bytes`, which lay at `path`, says.
fn voice_of(bytes: &[u8], path: &Path) -> Mute {
    match serde_json::from_slice::<serde_json::Value>(bytes) {
        Ok(record) => match record.get("muted").and_then(serde_json::Value::as_bool) {
            Some(false) => Mute::Open,
            _ if only_the_guards(&record, path) => Mute::Open,
            Some(true) if record.get("reason").and_then(|r| r.as_str()) == Some("sleep") => {
                Mute::PutToSleep
            }
            _ => Mute::Muted,
        },
        Err(_) => Mute::Muted,
    }
}

/// The gate's own record in `dir`, if there is one it can read.
pub fn read(dir: &Path) -> Option<Record> {
    serde_json::from_slice(&bytes_of(&dir.join(FILE)).ok()??).ok()
}

/// Whether there is no record in `bytes`: none, an empty one, or the blank credential of a voice that has none.
fn blank(bytes: &[u8]) -> bool {
    bytes.iter().all(u8::is_ascii_whitespace)
}

/// What the voice's record says now, if that isn't what was carried over: an older build ran in between, or this gate handed
/// its own mute back. None with nothing new in it, and where an older gate's mark doesn't say what it carried over.
fn said_since(dir: &Path, voice_record: &Path) -> io::Result<Option<Vec<u8>>> {
    let Some(carried) = bytes_of(&dir.join(CARRIED))?.filter(|carried| !carried.is_empty()) else {
        return Ok(None);
    };
    Ok(bytes_of(voice_record)?.filter(|said| !blank(said) && *said != carried))
}

/// The voice's record carried over into the gate's folder `dir`
/// (contract 0.19): by the gate itself, as its own user, at its start, from
/// the copy systemd hands it as a credential (`LoadCredential=voice-mute`,
/// the voice's root-owned record; a blank one, one newline, when the voice has none).
/// No root step writes in the gate's folder. Once, and again only when that record has changed since
/// ([`said_since`]): then the voice of an older build had the lamp in between, and what it kept is the newer word. A muted
/// voice record becomes the gate's, a sleep a sleep; one that can't be read becomes a mute (`muted_by:
/// unreadable`); one that is only the restart guard's ([`only_the_guards`]) is no mute; none, or an empty one, changes
/// nothing. One that says what the gate has already, as [`hand_back`] leaves it, is noted and the gate's own stays. Nothing
/// where [`CARRIED`] is a link, and never through one. `Ok(true)` when it carried over now.
pub fn carry_over(dir: &Path, voice_record: &Path) -> io::Result<bool> {
    let said = match fs::symlink_metadata(dir.join(CARRIED)) {
        Ok(mark) if !mark.is_file() => return Ok(false),
        Ok(mark) if mark.len() == 0 => {
            // An older gate carried it over, and what it was nobody kept: from here on it is known.
            note(dir, &bytes_of(voice_record)?.unwrap_or_default())?;
            return Ok(false);
        }
        Ok(_) => match said_since(dir, voice_record)? {
            Some(said) => said,
            None => return Ok(false),
        },
        Err(_) => match bytes_of(voice_record) {
            Ok(said) => said.unwrap_or_default(),
            Err(_) => b"{".to_vec(),
        },
    };
    if !blank(&said) {
        let theirs = voice_of(&said, voice_record);
        let first = !dir.join(CARRIED).exists();
        if first && theirs != Mute::Open || !first && theirs != own(dir).in_the_voices() {
            keep(dir, &carried(theirs, &said))?;
        } else if !first {
            note(dir, &said)?;
            return Ok(false);
        }
    }
    note(dir, &said)?;
    Ok(true)
}

/// What was carried over, kept in [`CARRIED`].
fn note(dir: &Path, said: &[u8]) -> io::Result<()> {
    write_whole(dir, CARRIED, if blank(said) { b"\n" } else { said })
}

/// The gate's record for `mute`, read from the voice's record `said`.
fn carried(mute: Mute, said: &[u8]) -> Record {
    let known = serde_json::from_slice::<serde_json::Value>(said)
        .is_ok_and(|said| said.get("muted").is_some_and(serde_json::Value::is_boolean));
    if !known {
        return unreadable();
    }
    let sleep = mute == Mute::PutToSleep;
    Record {
        muted: mute != Mute::Open,
        sleep,
        muted_by: sleep.then(|| "sleep".to_owned()),
        by: "carried_over".into(),
        ..Record::open()
    }
}

/// The person's mute as the gate kept it in `dir`, written into the voice's own record at `voice_record`, as an older build's
/// voice reads it (`pai_controls::mute::MuteRecord`): gone back to, that build would else go by what was there before this one
/// came, and listen although somebody muted the lamp. As root, whose record it is, each time the gate has ended; `boot_id` and
/// `now_us` are this boot's, as the voice lifts a mute of an earlier one. Nothing where no gate ever kept anything.
pub fn hand_back(
    dir: &Path,
    voice_record: &Path,
    boot_id: &str,
    now_us: u64,
) -> io::Result<Option<Mute>> {
    if !dir.join(FILE).exists() && !dir.join(CARRIED).exists() {
        return Ok(None);
    }
    let (Some(folder), Some(name)) = (
        voice_record.parent(),
        voice_record.file_name().and_then(|name| name.to_str()),
    ) else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "no file"));
    };
    let mute = load(dir, voice_record).in_the_voices();
    let mut record = serde_json::json!({
        "version": 1, "clock_id": boot_id, "muted": mute != Mute::Open, "through_us": now_us,
    });
    if mute == Mute::PutToSleep {
        record["reason"] = "sleep".into();
    }
    if !folder.exists() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    // The guard's mark first: a mute without it is a person's.
    gone(&folder.join(format!("{name}{GUARD_MARK}")))?;
    write_whole(folder, name, format!("{record}\n").as_bytes())?;
    // What a save of the voice's own left that was cut off: beside them it would take this record for an unfinished one.
    for left in ["pending", "replacement"] {
        gone(&folder.join(format!(".{name}.{left}")))?;
    }
    Ok(Some(mute))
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

/// A person's mute as the gate starts: its own record in `dir`, and the voice's at `voice_record` too while that says something
/// that isn't carried over.
pub fn load(dir: &Path, voice_record: &Path) -> Mute {
    let own = own(dir);
    let carried = dir.join(CARRIED).exists();
    if carried && !matches!(said_since(dir, voice_record), Ok(Some(_))) {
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

/// `record` kept whole in `dir`'s [`FILE`]. Only once this returns is an ask answered `kept: true`.
pub fn keep(dir: &Path, record: &Record) -> io::Result<()> {
    let json = serde_json::to_vec(record).map_err(io::Error::other)?;
    write_whole(dir, FILE, &json)
}

/// `bytes` whole in `dir`'s `name`, 0600: written beside it, synced, moved over it and the folder synced, never through a link.
fn write_whole(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let beside = dir.join(format!(".{name}.new"));
    gone(&beside)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o600)
        .open(&beside)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&beside, dir.join(name))?;
    fs::File::open(dir)?.sync_all()
}

/// The file at `path` removed, if there is one.
fn gone(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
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
