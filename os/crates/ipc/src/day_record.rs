//! What a program did in the last day, and why, in files on the lamp that only it and root read
//! (contract 0.124): one writer for `pai-mind`, `pai-thought` and `pai-act`, so that the day, the
//! room on the disk and a forget work the same in all three.
//!
//! A row is a line of JSON, added as a thing happens: `id`, `what`, `by`, `at_ms`, `at_us`, then the
//! row's own fields. Each hour has a file of its own, so the oldest goes whole and nothing is ever
//! written again. The long texts that seldom change ([`Part`]) are written once in each hour's file.
//!
//! The rows hold people's words. They are never logged, and [`DayRecord::forgot`] takes them all:
//! an answer begun before a forget has no more words written, only its ids and times.
//!
//! Nothing waits for the disk: a row goes to a thread of its own by a bounded queue, and one that
//! finds the queue full, or can't be written, is let go and counted in the journal.
use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::HashSet;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read as _, Seek as _, SeekFrom, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const HOUR_MS: u64 = 60 * 60 * 1000;
/// How many hours' files are kept, the one being written included: never more than a day.
const HOURS: u64 = 24;
/// The most rows waiting to be written.
const QUEUE: usize = 512;
/// How often the old files are looked at while nothing is written.
const LOOKS: Duration = Duration::from_secs(60);
/// The file with the mark of the last forget the rows have followed.
const FORGOT: &str = "forgot";

/// A long text that seldom changes, named by its hash: a row has `{"part": is}` in its place
/// ([`Part::named`]).
#[derive(Clone)]
pub struct Part {
    is: String,
    text: Arc<str>,
}

impl Part {
    pub fn of(text: &str) -> Self {
        let digest = Sha256::digest(text.as_bytes());
        Self {
            is: digest[..8]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            text: text.into(),
        }
    }

    pub fn named(&self) -> Value {
        json!({"part": self.is})
    }
}

/// One thing's rows: a step, an answer or an act, by its id.
#[derive(Clone)]
pub struct About {
    record: DayRecord,
    id: String,
    /// The forgets there had been when it began.
    epoch: u64,
    care: bool,
}

impl About {
    /// Its words are of self-harm (contract 0.121): no words of it are written.
    pub fn care(&mut self) {
        self.care = true;
    }

    /// Adds a row at `at_us`, on the lamp's one clock. `facts` are ids, times and codes, always
    /// written; `words` are all else, which a care turn or a forget holds back.
    pub fn row(
        &self,
        what: &'static str,
        at_us: u64,
        facts: Value,
        words: Value,
        parts: Vec<Part>,
    ) {
        self.record.send(Job::Row(Box::new(Row {
            id: self.id.clone(),
            what,
            at_ms: now_ms(),
            at_us,
            epoch: self.epoch,
            care: self.care,
            facts,
            words,
            parts,
        })));
    }
}

struct Row {
    id: String,
    what: &'static str,
    at_ms: u64,
    at_us: u64,
    epoch: u64,
    care: bool,
    facts: Value,
    words: Value,
    parts: Vec<Part>,
}

enum Job {
    Row(Box<Row>),
    Forgot { mark: String, epoch: u64 },
}

/// The day's rows of one program. Clones write to the same files.
#[derive(Clone)]
pub struct DayRecord {
    to: SyncSender<Job>,
    lost: Arc<AtomicU64>,
    epoch: Arc<AtomicU64>,
    /// The mark of the last forget followed.
    followed: Arc<Mutex<Option<String>>>,
}

impl DayRecord {
    /// The rows kept in `dir`, written as `by`, at most `most` bytes of them. `log` is given one
    /// line when rows are lost, never a word of them.
    pub fn open(dir: &Path, by: &'static str, most: u64, log: fn(&str)) -> io::Result<Self> {
        let day = Day::open(dir, by, most)?;
        let followed = Arc::new(Mutex::new(day.followed()));
        let (to, jobs) = sync_channel(QUEUE);
        let lost = Arc::new(AtomicU64::new(0));
        let counted = lost.clone();
        std::thread::Builder::new()
            .name("day-record".to_owned())
            .spawn(move || write(day, &jobs, &counted, log))?;
        Ok(Self {
            to,
            lost,
            epoch: Arc::default(),
            followed,
        })
    }

    /// The rows of the thing `id`, which begins now.
    pub fn about(&self, id: &str) -> About {
        About {
            record: self.clone(),
            id: id.to_owned(),
            epoch: self.epoch.load(Ordering::SeqCst),
            care: false,
        }
    }

    /// The last forget's mark (`memory/pages`' `forgot`), another after each. One that isn't the one
    /// followed takes every row, also when the forget came while this program was down.
    pub fn forgot(&self, mark: &str) {
        let mut followed = self.followed.lock().unwrap_or_else(PoisonError::into_inner);
        if followed.as_deref() == Some(mark) {
            return;
        }
        *followed = Some(mark.to_owned());
        let epoch = self.epoch.fetch_add(1, Ordering::SeqCst) + 1;
        // Waited for, unlike a row: a forget is never let go.
        let mark = mark.to_owned();
        let _ = self.to.send(Job::Forgot { mark, epoch });
    }

    fn send(&self, job: Job) {
        if self.to.try_send(job).is_err() {
            self.lost.fetch_add(1, Ordering::SeqCst);
        }
    }
}

fn write(mut day: Day, jobs: &Receiver<Job>, lost: &AtomicU64, log: fn(&str)) {
    let mut told = 0;
    // A full disk fails every row: said once in a while, with how many.
    let mut said: Option<Instant> = None;
    loop {
        let done = match jobs.recv_timeout(LOOKS) {
            Ok(Job::Row(row)) => day.add(&row).inspect_err(|_| {
                lost.fetch_add(1, Ordering::SeqCst);
            }),
            Ok(Job::Forgot { mark, epoch }) => day.forget(&mark, epoch),
            Err(RecvTimeoutError::Timeout) => day.let_go(now_ms()),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let now = lost.load(Ordering::SeqCst);
        if (now != told || done.is_err()) && said.is_none_or(|at| at.elapsed() >= LOOKS) {
            told = now;
            said = Some(Instant::now());
            let why = done
                .err()
                .map_or(String::new(), |error| format!(": {error}"));
            log(&format!(
                "the day's record: {now} rows lost since the start{why}"
            ));
        }
    }
}

/// The files, and what the one being written holds.
struct Day {
    dir: PathBuf,
    by: &'static str,
    most: u64,
    /// The hour being written, its file, and the parts in it.
    now: Option<(u64, File, HashSet<String>)>,
    epoch: u64,
}

impl Day {
    fn open(dir: &Path, by: &'static str, most: u64) -> io::Result<Self> {
        DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        let mut day = Self {
            dir: dir.to_owned(),
            by,
            most,
            now: None,
            epoch: 0,
        };
        day.let_go(now_ms())?;
        Ok(day)
    }

    /// The last forget's mark, kept beside the rows. None: never told one, or it can't be read.
    fn followed(&self) -> Option<String> {
        fs::read_to_string(self.dir.join(FORGOT)).ok()
    }

    fn add(&mut self, row: &Row) -> io::Result<()> {
        let mut line = Map::new();
        line.insert("id".to_owned(), json!(row.id));
        line.insert("what".to_owned(), json!(row.what));
        line.insert("by".to_owned(), json!(self.by));
        line.insert("at_ms".to_owned(), json!(row.at_ms));
        line.insert("at_us".to_owned(), json!(row.at_us));
        let withheld = if row.care {
            Some("care")
        } else {
            (row.epoch < self.epoch).then_some("forgot")
        };
        if let Value::Object(facts) = &row.facts {
            line.extend(facts.clone());
        }
        if let Some(why) = withheld {
            line.insert("withheld".to_owned(), json!(why));
        } else if let Value::Object(words) = &row.words {
            line.extend(words.clone());
        }
        let hour = row.at_ms / HOUR_MS;
        if self.now.as_ref().is_none_or(|(of, ..)| *of != hour) {
            self.now = Some((hour, self.hour(hour)?, HashSet::new()));
            self.let_go(row.at_ms)?;
        }
        let Some((_, file, had)) = &mut self.now else {
            return Ok(());
        };
        let mut text = Vec::new();
        if withheld.is_none() {
            for part in row.parts.iter().filter(|part| !had.contains(&part.is)) {
                let of = json!({"what": "part", "by": self.by, "is": part.is, "text": &*part.text});
                serde_json::to_writer(&mut text, &of)?;
                text.push(b'\n');
            }
        }
        serde_json::to_writer(&mut text, &Value::Object(line))?;
        text.push(b'\n');
        if let Err(error) = file.write_all(&text) {
            // Opened again for the next row, which then starts on a line of its own.
            self.now = None;
            return Err(error);
        }
        if withheld.is_none() {
            had.extend(row.parts.iter().map(|part| part.is.clone()));
        }
        Ok(())
    }

    /// The file of `hour`, to add to. A last line cut by a power loss is ended first.
    fn hour(&self, hour: u64) -> io::Result<File> {
        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .mode(0o600)
            .open(self.dir.join(format!("day.{hour:010}.jsonl")))?;
        if file.metadata()?.len() > 0 {
            let mut last = [0];
            file.seek(SeekFrom::End(-1))?;
            file.read_exact(&mut last)?;
            if last != *b"\n" {
                file.write_all(b"\n")?;
            }
        }
        Ok(file)
    }

    /// The hours that have a file, the oldest first.
    fn hours(&self) -> io::Result<Vec<(u64, PathBuf)>> {
        let mut hours = Vec::new();
        for entry in fs::read_dir(&self.dir)? {
            let path = entry?.path();
            let hour = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_prefix("day.")?.strip_suffix(".jsonl"))
                .and_then(|hour| hour.parse().ok());
            hours.extend(hour.map(|hour| (hour, path)));
        }
        hours.sort();
        Ok(hours)
    }

    /// Lets go the files over a day old, and the oldest past the room there is; never the one being
    /// written. A clock set back makes a file no younger.
    fn let_go(&mut self, now_ms: u64) -> io::Result<()> {
        let hour = now_ms / HOUR_MS;
        let mut kept = Vec::new();
        for (of, path) in self.hours()? {
            if hour.abs_diff(of) >= HOURS {
                fs::remove_file(&path)?;
            } else {
                kept.push((of, fs::metadata(&path)?.len(), path));
            }
        }
        let mut held: u64 = kept.iter().map(|(_, bytes, _)| bytes).sum();
        for (of, bytes, path) in kept {
            if held <= self.most || of == hour {
                break;
            }
            fs::remove_file(&path)?;
            held -= bytes;
        }
        Ok(())
    }

    /// Every row goes, and only then is its `mark` kept: one that couldn't go is tried again at the
    /// next start.
    fn forget(&mut self, mark: &str, epoch: u64) -> io::Result<()> {
        self.epoch = epoch;
        self.now = None;
        for (_, path) in self.hours()? {
            fs::remove_file(&path)?;
        }
        let new = self.dir.join("forgot.new");
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&new)?;
        file.write_all(mark.as_bytes())?;
        file.sync_all()?;
        fs::rename(&new, self.dir.join(FORGOT))
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    /// A directory of this test's own, removed when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("pai-day-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }

        fn rows(&self) -> Vec<Value> {
            let day = Day {
                dir: self.0.clone(),
                by: "talker",
                most: 0,
                now: None,
                epoch: 0,
            };
            let mut rows = Vec::new();
            for (_, path) in day.hours().unwrap() {
                let text = fs::read_to_string(path).unwrap();
                rows.extend(
                    text.lines()
                        .filter_map(|line| serde_json::from_str(line).ok()),
                );
            }
            rows
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const NOON: u64 = 497_222 * HOUR_MS;

    fn row(id: &str, at_ms: u64, epoch: u64, parts: &[&Part]) -> Row {
        Row {
            id: id.to_owned(),
            what: "asked",
            at_ms,
            at_us: 7,
            epoch,
            care: false,
            facts: json!({"cause_id": "line-7"}),
            words: json!({"messages": ["what time is it"]}),
            parts: parts.iter().map(|&part| part.clone()).collect(),
        }
    }

    /// A row has its id, its facts and its words; a part is written once an hour, in the file of
    /// each hour that names it; only the owner reads the files.
    #[test]
    fn a_row_is_kept_with_its_parts_once_an_hour() {
        let folder = Folder::new("parts");
        let mut day = Day::open(&folder.0, "talker", u64::MAX).unwrap();
        let part = Part::of("you are a lamp");
        day.add(&row("d-1", NOON, 0, &[&part])).unwrap();
        day.add(&row("d-2", NOON + 1, 0, &[&part])).unwrap();
        day.add(&row("d-3", NOON + HOUR_MS, 0, &[&part])).unwrap();
        let rows = folder.rows();
        let what: Vec<&str> = rows
            .iter()
            .map(|row| row["what"].as_str().unwrap())
            .collect();
        assert_eq!(what, ["part", "asked", "asked", "part", "asked"]);
        assert_eq!(rows[0]["text"], "you are a lamp");
        assert_eq!(part.named()["part"], rows[0]["is"]);
        assert_eq!(
            (&rows[1]["id"], &rows[1]["by"]),
            (&json!("d-1"), &json!("talker"))
        );
        assert_eq!(rows[1]["cause_id"], "line-7");
        assert_eq!(rows[1]["messages"][0], "what time is it");
        for (_, path) in day.hours().unwrap() {
            assert_eq!(
                fs::metadata(path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        assert_eq!(
            fs::metadata(&folder.0).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    /// A forget takes every row and keeps its mark. An answer begun before it has no more words
    /// written, and a care turn never has any; both keep their ids.
    #[test]
    fn a_forget_takes_the_words_of_what_began_before_it() {
        let folder = Folder::new("forget");
        let mut day = Day::open(&folder.0, "talker", u64::MAX).unwrap();
        day.add(&row("d-1", NOON, 0, &[])).unwrap();
        day.forget("f-4", 1).unwrap();
        assert!(folder.rows().is_empty());
        assert_eq!(day.followed().as_deref(), Some("f-4"));
        let part = Part::of("the pages");
        day.add(&row("d-1", NOON, 0, &[&part])).unwrap();
        day.add(&row("d-2", NOON, 1, &[])).unwrap();
        let mut care = row("d-3", NOON, 1, &[&part]);
        care.care = true;
        day.add(&care).unwrap();
        let rows = folder.rows();
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert_eq!(
            (&rows[0]["withheld"], &rows[0]["messages"]),
            (&json!("forgot"), &Value::Null)
        );
        assert_eq!(rows[0]["cause_id"], "line-7");
        assert_eq!(rows[1]["messages"][0], "what time is it");
        assert_eq!(
            (&rows[2]["withheld"], &rows[2]["messages"]),
            (&json!("care"), &Value::Null)
        );
    }

    /// An hour's file goes whole: at a day, or the oldest when there is no more room, and never the
    /// one being written.
    #[test]
    fn the_oldest_hours_go() {
        let folder = Folder::new("old");
        let mut day = Day::open(&folder.0, "talker", u64::MAX).unwrap();
        for (id, hour) in [("d-1", 0), ("d-2", 1), ("d-3", 23)] {
            day.add(&row(id, NOON + hour * HOUR_MS, 0, &[])).unwrap();
        }
        let ids = || -> Vec<String> {
            let rows = folder.rows();
            rows.iter()
                .map(|row| row["id"].as_str().unwrap().to_owned())
                .collect()
        };
        assert_eq!(ids(), ["d-1", "d-2", "d-3"]);
        day.let_go(NOON + 24 * HOUR_MS).unwrap();
        assert_eq!(ids(), ["d-2", "d-3"]);
        day.most = 1;
        day.let_go(NOON + 23 * HOUR_MS).unwrap();
        assert_eq!(ids(), ["d-3"]);
    }

    /// A last line cut by a power loss costs that line alone.
    #[test]
    fn a_cut_line_does_not_join_the_next() {
        let folder = Folder::new("cut");
        let mut day = Day::open(&folder.0, "talker", u64::MAX).unwrap();
        day.add(&row("d-1", NOON, 0, &[])).unwrap();
        let (_, path) = day.hours().unwrap().remove(0);
        let mut file = OpenOptions::new().append(true).open(path).unwrap();
        file.write_all(b"{\"id\": \"d-2").unwrap();
        // Opened again, as at the next start.
        day.now = None;
        day.add(&row("d-3", NOON, 0, &[])).unwrap();
        let rows = folder.rows();
        assert_eq!(rows.last().unwrap()["id"], "d-3");
        assert_eq!(rows.len(), 2);
    }

    /// Through the thread: what is said once is followed once, and an answer begun before a forget
    /// loses its words there too.
    #[test]
    fn the_same_forget_is_followed_once() {
        let folder = Folder::new("thread");
        let record = DayRecord::open(&folder.0, "talker", u64::MAX, |_| {}).unwrap();
        record.forgot("f-2");
        let first = record.about("d-1");
        record.forgot("f-2");
        let words = || json!({"text": "hello"});
        first.row("answered", 1, json!({}), words(), Vec::new());
        record.forgot("f-3");
        first.row("ended", 2, json!({}), words(), Vec::new());
        record
            .about("d-2")
            .row("answered", 3, json!({}), words(), Vec::new());
        let by = Instant::now() + Duration::from_secs(5);
        while folder.rows().len() < 2 && Instant::now() < by {
            std::thread::sleep(Duration::from_millis(5));
        }
        let rows = folder.rows();
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert_eq!(
            (&rows[0]["id"], &rows[0]["withheld"]),
            (&json!("d-1"), &json!("forgot"))
        );
        assert_eq!(
            (&rows[1]["id"], &rows[1]["text"]),
            (&json!("d-2"), &json!("hello"))
        );
    }
}
