//! The day's record of what the lamp did and why (`memory/record`, contract 0.124): the rows of
//! `pai-thought`, `pai-mind` and `pai-act` in one file, in the order they came, under memory's own
//! directory, which no other program can enter.
//!
//! Each hour has a file, so the oldest goes whole and nothing is written again. A long text that
//! seldom changes ([`Part`]) is written once in each file that names it. The rows hold
//! people's words and are never logged.
//!
//! **Packed as it is written** (gzip), each row whole on the disk before the next: what a thought was told is
//! nearly what the one before it was, and written out plain a day's room was full after three hours (28 Dec,
//! #13006). A file is written by one run alone and never opened again to be added to, so one that a power loss
//! cut reads up to its last whole row, and what follows has a file of its own.
//!
//! **A forget takes them all, before the store forgets** ([`DayRecord::forget`]): nothing can tell
//! which text held it, and a stop in between leaves nothing behind. Words of an answer begun before a
//! forget aren't kept after it, only its ids and times. Nor are the words of a row told from facts
//! that didn't know of that forget yet, whenever it began ([`Row::forgot_us`]).
use flate2::{Compression, write::GzEncoder};
use pai_msgs::memory_record::{Part, Row, Withheld};
use serde_json::{Map, Value, json};
use std::collections::{HashSet, VecDeque};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Its directory, inside memory's own: named so that no store takes it for a person
/// ([`crate::pages::DIR`]).
pub const DIR: &str = pai_msgs::known::MEMORY_RECORD;
/// The most bytes it takes on the disk: past it the oldest hour goes.
pub const MOST_BYTES: u64 = 256 * 1024 * 1024;
/// There while a forget is under way, so one a stop or a power loss broke off is finished at the
/// next start.
const FORGETS: &str = "forgets";
const HOUR_MS: u64 = 60 * 60 * 1000;
/// How many hours' files are kept, the one being written included: never more than a day.
const HOURS: u64 = 24;
/// The most rows waiting for the disk.
const QUEUE: usize = 64;
/// How often the old files are looked at while no row comes, and a failure is said again.
const LOOKS: Duration = Duration::from_secs(60);

/// The record: rows are written on a thread of their own, since the disk may take its time and
/// memory's other callers wait for an answer.
pub struct DayRecord {
    day: Arc<Mutex<Day>>,
    to: SyncSender<(&'static str, Row)>,
}

impl DayRecord {
    /// The record under `memory_dir`, memory's own directory. `log` is told of a failure, never a
    /// word of a row.
    pub fn open(memory_dir: &Path, log: fn(&str)) -> io::Result<Self> {
        let day = Day::open(&memory_dir.join(DIR), MOST_BYTES, pai_ipc::monotonic_us())?;
        let day = Arc::new(Mutex::new(day));
        let (to, rows) = sync_channel(QUEUE);
        let written = day.clone();
        std::thread::Builder::new()
            .name("day-record".to_owned())
            .spawn(move || write(&written, &rows, log))?;
        Ok(Self { day, to })
    }

    /// Takes a row of `by`. False when too many wait for the disk.
    pub fn take(&self, by: &'static str, row: Row) -> bool {
        self.to.try_send((by, row)).is_ok()
    }

    /// Something is to be forgotten: every row goes now. One that can't go is tried again at each
    /// look, and no row is written until it has gone.
    pub fn forget(&self) -> io::Result<()> {
        held(&self.day).forget(pai_ipc::monotonic_us())
    }

    /// That forget is over: told to the lamp's other parts at `told_us`, the time on the message, or
    /// not at all, when nothing was forgotten. Called before it goes out, so that no part knows of it
    /// before this does.
    pub fn told(&self, told_us: Option<u64>) {
        held(&self.day).told(told_us);
    }
}

fn held(day: &Mutex<Day>) -> MutexGuard<'_, Day> {
    day.lock().unwrap_or_else(PoisonError::into_inner)
}

fn write(day: &Mutex<Day>, rows: &Receiver<(&'static str, Row)>, log: fn(&str)) {
    let mut said = None::<Instant>;
    loop {
        let done = match rows.recv_timeout(LOOKS) {
            Ok((by, row)) => held(day).add(by, &row),
            Err(RecvTimeoutError::Timeout) => held(day).tidy(crate::pages::now_unix_ms()),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if let Err(error) = done
            && said.is_none_or(|at| at.elapsed() >= LOOKS)
        {
            said = Some(Instant::now());
            log(&format!("the day's record: {error}"));
        }
    }
}

/// The file being written.
struct Now {
    hour: u64,
    name: String,
    file: GzEncoder<File>,
    /// What it takes on the disk.
    bytes: u64,
    /// The parts in it, by their hash.
    had: HashSet<String>,
}

/// A file that nothing is added to any more.
struct Kept {
    /// When its first row was, on the wall clock.
    at_ms: u64,
    name: String,
    bytes: u64,
}

impl Kept {
    fn hour(&self) -> u64 {
        self.at_ms / HOUR_MS
    }
}

/// The file whose first row is at `at_ms`. An older build takes the number for an hour, and one long past: put back on, it
/// lets these files go at its first look, so nothing of them outlives a forget that it is told of.
fn named(at_ms: u64) -> String {
    format!("day.{at_ms:013}.jsonl")
}

struct Day {
    dir: PathBuf,
    most: u64,
    now: Option<Now>,
    /// The other files, the oldest first.
    old: VecDeque<Kept>,
    /// When this began, and when something was last forgotten, on the host's clock.
    opened_us: u64,
    forgot_us: u64,
    /// The time on the last forget's message, and whether one is under way that isn't told yet: a
    /// part that doesn't know of it still holds what was forgotten.
    told_us: u64,
    untold: bool,
    /// A forget whose files haven't all gone.
    owes: bool,
}

impl Day {
    fn open(dir: &Path, most: u64, opened_us: u64) -> io::Result<Self> {
        DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        let mut day = Self {
            dir: dir.to_owned(),
            most,
            now: None,
            old: VecDeque::new(),
            opened_us,
            forgot_us: 0,
            told_us: 0,
            untold: false,
            owes: false,
        };
        day.list()?;
        // Not done yet, it is owed as ever: no row is written before it.
        day.owes = day.dir.join(FORGETS).try_exists().unwrap_or(true);
        if day.owes {
            let _ = day.take_all();
        }
        Ok(day)
    }

    /// Reads which files there are; none is being written after it.
    fn list(&mut self) -> io::Result<()> {
        self.now = None;
        let mut old = Vec::new();
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let number = (name
                .strip_prefix("day.")
                .and_then(|name| name.strip_suffix(".jsonl")))
            .and_then(|number| number.parse::<u64>().ok());
            if let Some(number) = number {
                old.push(Kept {
                    // A build before this one named its file, a plain one, by the hour.
                    at_ms: match number < HOUR_MS {
                        true => number * HOUR_MS,
                        false => number,
                    },
                    bytes: entry.metadata()?.len(),
                    name,
                });
            }
        }
        old.sort_unstable_by_key(|kept| kept.at_ms);
        self.old = old.into();
        Ok(())
    }

    fn add(&mut self, by: &str, row: &Row) -> io::Result<()> {
        if self.owes {
            self.take_all()?;
        }
        let hour = row.at_ms / HOUR_MS;
        if self.now.as_ref().is_none_or(|now| now.hour != hour) {
            self.begin(row.at_ms)?;
            self.tidy(row.at_ms)?;
        }
        // Whether a forget came as an answer under way when memory began isn't known here, so its
        // words aren't kept either.
        let withheld = if let Some(why) = row.withheld {
            Some(match why {
                Withheld::Care => "care",
                Withheld::Forgot => "forgot",
                Withheld::SignIn => "sign_in",
                Withheld::BetweenUs => "between_us",
                Withheld::PrivateRead => "private_read",
            })
        } else if row.began_us <= self.forgot_us
            || (row.forgot_us).is_some_and(|knows_us| self.untold || knows_us < self.told_us)
        {
            Some("forgot")
        } else {
            (row.began_us <= self.opened_us).then_some("restart")
        };
        let Some(had) = self.now.as_ref().map(|now| &now.had) else {
            return Ok(());
        };
        let new: Vec<&Part> = row
            .parts
            .iter()
            .filter(|part| withheld.is_none() && !had.contains(&part.is))
            .collect();
        let mut text = Vec::new();
        for part in &new {
            line(
                &mut text,
                &json!({"what": "part", "by": by, "is": part.is, "text": part.text}),
            )?;
        }
        line(&mut text, &Value::Object(fields(by, row, withheld)))?;
        self.room_for(text.len() as u64)?;
        let Some(now) = &mut self.now else {
            return Ok(());
        };
        // Whole on the disk before the next one, and not kept in the packer.
        let written = (now.file.write_all(&text))
            .and_then(|()| now.file.flush())
            .and_then(|()| now.file.get_ref().metadata());
        match written {
            Ok(file) => {
                now.bytes = file.len();
                now.had.extend(new.iter().map(|part| part.is.clone()));
                Ok(())
            }
            Err(error) => {
                // The next row begins another file; one without a row is not left behind.
                let empty = (now.bytes == 0).then(|| now.name.clone());
                self.list()?;
                if let Some(empty) = empty {
                    gone(&self.dir.join(&empty))?;
                    self.old.retain(|kept| kept.name != empty);
                }
                Err(error)
            }
        }
    }

    /// Begins the file of the hour that `at_ms` is in, by the time of its first row.
    fn begin(&mut self, at_ms: u64) -> io::Result<()> {
        self.list()?;
        let mut first_ms = at_ms;
        let (name, file) = loop {
            let name = named(first_ms);
            let made = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(self.dir.join(&name));
            match made {
                Ok(file) => break (name, file),
                // Never added to: another run's, or this one's from before a clock was set back.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => first_ms += 1,
                Err(error) => return Err(error),
            }
        };
        self.now = Some(Now {
            hour: at_ms / HOUR_MS,
            name,
            file: GzEncoder::new(file, Compression::default()),
            bytes: 0,
            had: HashSet::new(),
        });
        Ok(())
    }

    /// The oldest files go until `more` bytes fit, which is what a row takes at most. An hour that alone fills the room
    /// takes no more.
    fn room_for(&mut self, more: u64) -> io::Result<()> {
        let now = self.now.as_ref().map_or(0, |now| now.bytes);
        while now + more + self.old.iter().map(|kept| kept.bytes).sum::<u64>() > self.most {
            let Some(oldest) = self.old.front() else {
                return Err(io::Error::other("no more room this hour"));
            };
            gone(&self.dir.join(&oldest.name))?;
            self.old.pop_front();
        }
        Ok(())
    }

    /// Lets go the hours over a day old. A clock set back makes none of them younger.
    fn tidy(&mut self, now_ms: u64) -> io::Result<()> {
        if self.owes {
            return self.take_all();
        }
        let now = now_ms / HOUR_MS;
        if self
            .now
            .as_ref()
            .is_some_and(|at| now.abs_diff(at.hour) >= HOURS)
        {
            self.list()?;
        }
        while let Some(at) = self
            .old
            .iter()
            .position(|kept| now.abs_diff(kept.hour()) >= HOURS)
        {
            gone(&self.dir.join(&self.old[at].name))?;
            self.old.remove(at);
        }
        Ok(())
    }

    fn told(&mut self, told_us: Option<u64>) {
        self.untold = false;
        self.told_us = told_us.unwrap_or(0).max(self.told_us);
    }

    fn forget(&mut self, at_us: u64) -> io::Result<()> {
        self.forgot_us = at_us;
        self.untold = true;
        self.owes = true;
        // Without it the files still go now; only a stop just here would leave them.
        let marked = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(self.dir.join(FORGETS))
            .and_then(|_| self.settle());
        self.take_all()?;
        marked
    }

    /// What was made or removed in the directory is on the disk.
    fn settle(&self) -> io::Result<()> {
        File::open(&self.dir)?.sync_all()
    }

    fn take_all(&mut self) -> io::Result<()> {
        self.list()?;
        while let Some(kept) = self.old.front() {
            gone(&self.dir.join(&kept.name))?;
            self.old.pop_front();
        }
        self.settle()?;
        gone(&self.dir.join(FORGETS))?;
        self.owes = false;
        Ok(())
    }
}

/// A row as its line has it. What the row says of itself is apart from what its facts and words
/// say, which can have fields of the same names (an act's own `what`, a stop's own `by`).
fn fields(by: &str, row: &Row, withheld: Option<&str>) -> Map<String, Value> {
    let mut line = Map::new();
    for (name, value) in [
        ("id", json!(row.id)),
        ("what", json!(row.what)),
        ("by", json!(by)),
        ("at_ms", json!(row.at_ms)),
        ("at_us", json!(row.at_us)),
        ("facts", json!(row.facts)),
    ] {
        line.insert(name.to_owned(), value);
    }
    match withheld {
        Some(why) => line.insert("withheld".to_owned(), json!(why)),
        None => line.insert("words".to_owned(), json!(row.words)),
    };
    line
}

fn line(text: &mut Vec<u8>, value: &Value) -> io::Result<()> {
    serde_json::to_writer(&mut *text, value)?;
    text.push(b'\n');
    Ok(())
}

fn gone(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The rows in `file` as text: of a packed one, up to its last whole row where its end is missing.
#[cfg(test)]
pub(crate) fn unpacked(file: &Path) -> String {
    use std::io::Read as _;
    let bytes = fs::read(file).unwrap_or_default();
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return String::from_utf8_lossy(&bytes).into_owned();
    }
    let (mut text, mut some) = (Vec::new(), [0; 4096]);
    let mut packed = flate2::read::GzDecoder::new(&bytes[..]);
    while let Ok(read @ 1..) = packed.read(&mut some) {
        text.extend_from_slice(&some[..read]);
    }
    String::from_utf8_lossy(&text).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    const NOON: u64 = 497_222 * HOUR_MS;

    /// A directory of the test's own, removed when it ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("pai-day-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }

        fn rows(&self) -> Vec<Value> {
            let mut files: Vec<PathBuf> = fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            files.sort();
            files
                .iter()
                .flat_map(|file| {
                    let text = unpacked(file);
                    text.lines()
                        .filter_map(|line| serde_json::from_str(line).ok())
                        .collect::<Vec<_>>()
                })
                .collect()
        }

        fn ids(&self) -> Vec<String> {
            let rows = self.rows();
            rows.iter()
                .filter_map(|row| row["id"].as_str().map(str::to_owned))
                .collect()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn row(id: &str, at_ms: u64, began_us: u64, parts: &[&Part]) -> Row {
        let object = |value: Value| value.as_object().unwrap().clone();
        Row {
            id: id.to_owned(),
            what: "asked".to_owned(),
            at_ms,
            at_us: 7,
            began_us,
            forgot_us: None,
            withheld: None,
            facts: object(json!({"cause_id": "line-7", "what": "nod", "by": "said"})),
            words: object(json!({"messages": ["what time is it"]})),
            parts: parts.iter().map(|&part| part.clone()).collect(),
        }
    }

    fn lamp() -> Part {
        Part {
            is: "ab12".into(),
            text: "you are a lamp".into(),
        }
    }

    /// A row has its id, who it is of, its facts and its words; a part is written once in each
    /// hour's file that names it; only the owner may read them.
    #[test]
    fn a_row_is_kept_with_its_parts_once_an_hour() {
        let folder = Folder::new("parts");
        let mut day = Day::open(&folder.0, u64::MAX, 1).unwrap();
        let part = lamp();
        day.add("talker", &row("d-1", NOON, 5, &[&part])).unwrap();
        day.add("stream", &row("s-2", NOON + 1, 5, &[&part]))
            .unwrap();
        day.add("talker", &row("d-3", NOON + HOUR_MS, 5, &[&part]))
            .unwrap();
        let rows = folder.rows();
        let what: Vec<&str> = rows
            .iter()
            .map(|row| row["what"].as_str().unwrap())
            .collect();
        assert_eq!(what, ["part", "asked", "asked", "part", "asked"]);
        assert_eq!(
            (&rows[0]["is"], &rows[0]["text"]),
            (&json!("ab12"), &json!("you are a lamp"))
        );
        assert_eq!(
            (&rows[2]["id"], &rows[2]["by"]),
            (&json!("s-2"), &json!("stream"))
        );
        assert_eq!(rows[1]["facts"]["cause_id"], "line-7");
        // Its own fields are not those of what it tells.
        assert_eq!(
            (&rows[1]["facts"]["what"], &rows[1]["facts"]["by"]),
            (&json!("nod"), &json!("said"))
        );
        assert_eq!(rows[1]["words"]["messages"][0], "what time is it");
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&folder.0), 0o700);
        for entry in fs::read_dir(&folder.0).unwrap() {
            assert_eq!(mode(&entry.unwrap().path()), 0o600);
        }
    }

    /// A forget takes every row. What began before it, or before memory itself, has no more words
    /// kept, and a care turn never has any; each keeps its ids.
    #[test]
    fn a_forget_takes_the_words_of_what_began_before_it() {
        let folder = Folder::new("forget");
        let mut day = Day::open(&folder.0, u64::MAX, 10).unwrap();
        day.add("talker", &row("d-0", NOON, 9, &[&lamp()])).unwrap();
        assert_eq!(folder.rows()[0]["withheld"], "restart");
        day.add("talker", &row("d-1", NOON, 11, &[])).unwrap();
        assert_eq!(folder.rows()[1]["words"]["messages"][0], "what time is it");
        day.forget(20).unwrap();
        assert!(folder.rows().is_empty());
        day.add("talker", &row("d-1", NOON, 11, &[&lamp()]))
            .unwrap();
        day.add("talker", &row("d-2", NOON, 21, &[])).unwrap();
        let mut care = row("d-3", NOON, 21, &[]);
        care.withheld = Some(Withheld::Care);
        care.words.clear();
        day.add("talker", &care).unwrap();
        let rows = folder.rows();
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert_eq!(rows[0]["withheld"], "forgot");
        assert_eq!(
            (&rows[0]["words"], &rows[0]["facts"]["cause_id"]),
            (&Value::Null, &json!("line-7"))
        );
        assert_eq!(rows[1]["words"]["messages"][0], "what time is it");
        assert_eq!(rows[1]["withheld"], Value::Null);
        assert_eq!(rows[2]["withheld"], "care");
        let mut private = row("d-4", NOON, 22, &[]);
        private.withheld = Some(Withheld::BetweenUs);
        private.words.clear();
        day.add("talker", &private).unwrap();
        assert_eq!(folder.rows()[3]["withheld"], "between_us");
        assert!(folder.rows()[3]["words"].is_null());
    }

    /// What begins after a forget may still be told from what didn't know of it: no words of it are
    /// kept until all it was told from does, by the time on the forget's own message. A forget that
    /// came to nothing leaves the last one's time.
    #[test]
    fn a_row_told_from_before_a_forget_keeps_no_words_whenever_it_began() {
        let folder = Folder::new("knows");
        let mut day = Day::open(&folder.0, u64::MAX, 1).unwrap();
        let kept = |day: &mut Day, id: &str, knows_us: Option<u64>| {
            let mut row = row(id, NOON, 1_000, &[]);
            row.forgot_us = knows_us;
            day.add("talker", &row).unwrap();
            let rows = folder.rows();
            let last = rows.last().unwrap();
            assert_eq!(last["id"], id);
            last["withheld"].is_null()
        };
        assert!(kept(&mut day, "none yet", Some(3)));
        day.forget(20).unwrap();
        assert!(!kept(&mut day, "not told yet", Some(19)));
        day.told(Some(25));
        for (id, knows_us, has) in [
            ("older", 24, false),
            ("this", 25, true),
            ("start", 30, true),
        ] {
            assert_eq!(kept(&mut day, id, Some(knows_us)), has, "{id}");
        }
        assert!(kept(&mut day, "of no such facts", None));
        day.forget(40).unwrap();
        day.told(None);
        assert!(kept(&mut day, "nothing was forgotten", Some(25)));
        assert!(!kept(&mut day, "the one before", Some(24)));
    }

    /// A forget that couldn't take a file is owed: nothing is written until it has gone, and the
    /// next look takes it.
    #[test]
    fn a_forget_that_failed_is_tried_again() {
        let folder = Folder::new("owed");
        let mut day = Day::open(&folder.0, u64::MAX, 1).unwrap();
        day.add("talker", &row("d-1", NOON, 5, &[])).unwrap();
        // A directory in the place of an hour's file can't be removed as one.
        let stuck = folder.0.join(named(3 * HOUR_MS));
        fs::create_dir(&stuck).unwrap();
        assert!(day.forget(10).is_err());
        assert!(day.add("talker", &row("d-2", NOON, 11, &[])).is_err());
        // Also when memory starts again before it could.
        let mut day = Day::open(&folder.0, u64::MAX, 1).unwrap();
        assert!(day.add("talker", &row("d-2", NOON, 11, &[])).is_err());
        fs::remove_dir(&stuck).unwrap();
        day.tidy(NOON).unwrap();
        assert!(folder.rows().is_empty());
        day.add("talker", &row("d-3", NOON, 11, &[])).unwrap();
        assert_eq!(folder.ids(), ["d-3"]);
        assert!(!folder.0.join(FORGETS).exists());
    }

    /// An hour's file goes whole at a day, and the oldest when there is no more room. One hour
    /// never takes more than the room there is.
    #[test]
    fn the_record_keeps_to_a_day_and_to_its_room() {
        let folder = Folder::new("old");
        let mut day = Day::open(&folder.0, u64::MAX, 1).unwrap();
        for (id, hour) in [("d-1", 0), ("d-2", 1), ("d-3", 23)] {
            day.add("act", &row(id, NOON + hour * HOUR_MS, 5, &[]))
                .unwrap();
        }
        assert_eq!(folder.ids(), ["d-1", "d-2", "d-3"]);
        day.tidy(NOON + 24 * HOUR_MS).unwrap();
        assert_eq!(folder.ids(), ["d-2", "d-3"]);
        day.most = 1_000;
        let mut lost = 0;
        for n in 0..200 {
            let row = row(&format!("e-{n}"), NOON + 23 * HOUR_MS, 5, &[]);
            lost += usize::from(day.add("act", &row).is_err());
        }
        assert!(lost > 0);
        let bytes: u64 = fs::read_dir(&folder.0)
            .unwrap()
            .map(|entry| entry.unwrap().metadata().unwrap().len())
            .sum();
        assert!(bytes <= 1_000, "{bytes}");
        let ids = folder.ids();
        assert!(
            !ids.contains(&"d-2".to_owned()),
            "the older hour went first: {ids:?}"
        );
        assert_eq!(ids[0], "d-3");
    }

    /// A row cut by a power loss costs that row alone: each one before it was whole on the disk, with no end written to the
    /// file, and what comes next has a file of its own, also in the same hour and at the same moment.
    #[test]
    fn a_cut_row_costs_itself_alone() {
        let folder = Folder::new("cut");
        let mut day = Day::open(&folder.0, u64::MAX, 1).unwrap();
        let file = folder.0.join(named(NOON));
        let size = || fs::metadata(&file).unwrap().len();
        day.add("act", &row("d-1", NOON, 5, &[])).unwrap();
        let first = size();
        day.add("act", &row("d-2", NOON + 1, 5, &[&lamp()]))
            .unwrap();
        let both = size();
        assert_eq!(folder.ids(), ["d-1", "d-2"]);
        // As with the power gone: nothing more is written to it.
        std::mem::forget(day);
        let cut = OpenOptions::new().write(true).open(&file).unwrap();
        cut.set_len(first + (both - first) / 2).unwrap();
        let mut day = Day::open(&folder.0, u64::MAX, 1).unwrap();
        day.add("act", &row("d-3", NOON, 5, &[])).unwrap();
        assert_eq!(folder.ids(), ["d-1", "d-3"]);
    }

    /// What each thought was told is nearly what the one before it was: packed, it takes a small part of its room, and it
    /// is on the disk row by row.
    #[test]
    fn what_hardly_changes_takes_little_room() {
        let folder = Folder::new("packed");
        let mut day = Day::open(&folder.0, u64::MAX, 1).unwrap();
        let mut told: Vec<String> = (0..100_u64)
            .map(|n| format!("{:x}", n.wrapping_mul(0x9e37_79b9_7f4a_7c15)))
            .collect();
        let mut plain = 0;
        for n in 0..50 {
            told.remove(0);
            told.push(format!("something new, the {n}th"));
            let mut row = row(&format!("s-{n}"), NOON + n, 5, &[]);
            row.words.insert("world".into(), json!(told));
            plain += serde_json::to_vec(&row).unwrap().len() as u64;
            day.add("stream", &row).unwrap();
        }
        let rows = folder.rows();
        assert_eq!(rows.len(), 50);
        assert_eq!(rows[49]["words"]["world"], json!(told));
        let packed = fs::metadata(folder.0.join(named(NOON))).unwrap().len();
        assert!(packed * 8 < plain, "{packed} of {plain}");
    }

    /// The files of a build before this one, plain and named by the hour, are aged and forgotten as this one's are. And put
    /// back on, that build takes this one's for hours long past, which it lets go at once.
    #[test]
    fn neither_build_leaves_the_others_files_behind() {
        let folder = Folder::new("builds");
        let hour = NOON / HOUR_MS;
        let older = |hour: u64| folder.0.join(format!("day.{hour:010}.jsonl"));
        let mut day = Day::open(&folder.0, u64::MAX, 1).unwrap();
        fs::write(older(hour - 1), "{\"id\": \"o-1\"}\n").unwrap();
        fs::write(older(hour), "{\"id\": \"o-2\"}\n").unwrap();
        day.add("act", &row("d-1", NOON, 5, &[])).unwrap();
        assert_eq!(folder.ids(), ["o-1", "o-2", "d-1"]);
        day.tidy(NOON + 23 * HOUR_MS).unwrap();
        assert_eq!(folder.ids(), ["o-2", "d-1"]);
        day.forget(10).unwrap();
        assert!(folder.rows().is_empty());
        let name = named(NOON);
        let its = name.strip_prefix("day.").unwrap();
        let its: u64 = its.strip_suffix(".jsonl").unwrap().parse().unwrap();
        assert!(its.abs_diff(hour) >= HOURS);
    }
}
