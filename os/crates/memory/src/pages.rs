//! What the lamp remembers as plain pages (the Dec 22 build's piece 13,
//! #11876 c7959683023): a page for each day, one for each person, one for
//! the place and one for itself, as Markdown in memory's own directory, under
//! [`DIR`]. `pai-memory` is their only writer.
//!
//! - **Written from the stream.** Each `note` action in a `thought/step`
//!   (`pai-thought`, the stream's one writer) adds one line to today's page,
//!   `- HH:MM what`, at the lamp's local time. Nothing else in the step is
//!   kept: not its nine answers, not its other actions.
//! - **Read for the opening** through the private service `memory/page`
//!   (`pai_msgs::memory_page`), whose one caller is `pai-thought`: yesterday's
//!   page, today's, the place's, its own, or one person's.
//! - **Tidied at night** by `pai-tasks`, later: it rewrites a day's page and
//!   folds what it learnt into the person, place and self pages, through
//!   memory, so the pages keep one writer.
//!
//! [`DIR`] is named so that no store ever takes it for a person: a person's
//! directory is lowercase ([`crate::Person::new`]), and a forget of a person
//! or of everyone walks only those.
use pai_bus::{Bus, Subscriber};
use pai_local_time::{LocalTime, civil};
use pai_msgs::memory_page::{self, Answer, Page};
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The pages' directory, inside memory's own.
pub const DIR: &str = "Pages";
/// The stream's topic (contract 0.33): one message a step.
pub const STEP: &str = "thought/step";
/// The action kind that becomes a line on today's page.
pub const NOTE: &str = "note";
/// A note's line is cut to this many characters.
pub const MOST_NOTE_CHARS: usize = 280;
/// The most notes taken from one step: the stream writes a few at most.
pub const MOST_NOTES_A_STEP: usize = 8;
/// A day's page is not grown past this many bytes; a note past it is
/// dropped and counted, until the night's tidy makes room.
pub const MOST_DAY_BYTES: u64 = 256 * 1024;
/// The bus name the watcher reads under.
const NAME: &str = "memory";
/// Nothing waiting: rest this long before looking again.
const REST: Duration = Duration::from_millis(50);

/// The pages, at `root` (memory's directory joined with [`DIR`]), on the
/// lamp's local day.
pub struct Pages {
    root: PathBuf,
    local: LocalTime,
}

impl Pages {
    /// The pages under `memory_dir`, made private (0700) if they are not
    /// there. `memory_dir` is memory's own directory, already checked as
    /// private by the store.
    pub fn open(memory_dir: &Path, local: LocalTime) -> io::Result<Self> {
        let root = memory_dir.join(DIR);
        for dir in [root.clone(), root.join("days"), root.join("people")] {
            match fs::DirBuilder::new().mode(0o700).create(&dir) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
            if !fs::symlink_metadata(&dir)?.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::NotADirectory,
                    "a page directory is not a directory",
                ));
            }
        }
        Ok(Self { root, local })
    }

    /// Where the pages are.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The local day of `unix_ms`, as `YYYY-MM-DD`.
    pub fn day_name(&self, unix_ms: u64) -> String {
        day_name(self.local.day(unix_ms))
    }

    fn day_file(&self, day: &str) -> PathBuf {
        self.root.join("days").join(format!("{day}.md"))
    }

    /// Add `text` to today's page as one line, `- HH:MM text`, at
    /// `at_unix_ms` where the lamp stands. The page starts with its day as a
    /// heading. Empty text adds nothing. True if a line was added.
    pub fn note(&self, at_unix_ms: u64, text: &str) -> io::Result<bool> {
        let Some(text) = one_line(text) else {
            return Ok(false);
        };
        let day = self.day_name(at_unix_ms);
        let minute = self.local.minute_of_day(at_unix_ms);
        let file = self.day_file(&day);
        let new = match fs::symlink_metadata(&file) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "a day's page is not a regular file",
                ));
            }
            Ok(metadata) if metadata.len() >= MOST_DAY_BYTES => return Ok(false),
            Ok(_) => false,
            Err(error) if error.kind() == io::ErrorKind::NotFound => true,
            Err(error) => return Err(error),
        };
        let mut out = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .open(&file)?;
        let mut line = String::new();
        if new {
            line.push_str(&format!("# {day}\n\n"));
        }
        line.push_str(&format!("- {:02}:{:02} {text}\n", minute / 60, minute % 60));
        // One write: a reader sees the line whole or not at all.
        out.write_all(line.as_bytes())?;
        out.sync_data()?;
        Ok(true)
    }

    /// The answer to `page`, at `now_unix_ms`.
    pub fn answer(&self, page: &Page, now_unix_ms: u64) -> io::Result<Answer> {
        let today = self.local.day(now_unix_ms);
        let (day, file) = match page {
            Page::Today => {
                let day = day_name(today);
                let file = self.day_file(&day);
                (Some(day), Some(file))
            }
            Page::Yesterday => match self.newest_before(today)? {
                Some(day) => {
                    let file = self.day_file(&day);
                    (Some(day), Some(file))
                }
                None => (None, None),
            },
            Page::Place => (None, Some(self.root.join("place.md"))),
            Page::Myself => (None, Some(self.root.join("self.md"))),
            Page::Person(who) => {
                if !memory_page::person_id(who) {
                    return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a person"));
                }
                (
                    None,
                    Some(self.root.join("people").join(format!("{who}.md"))),
                )
            }
        };
        let text = match file {
            Some(file) => read_page(&file)?,
            None => String::new(),
        };
        Ok(Answer {
            page: page.name().to_owned(),
            day: day.filter(|_| !text.is_empty()),
            text: memory_page::newest(&text),
        })
    }

    /// The newest day before `today` with a page.
    fn newest_before(&self, today: i64) -> io::Result<Option<String>> {
        let today = day_name(today);
        let mut newest: Option<String> = None;
        for entry in fs::read_dir(self.root.join("days"))? {
            let entry = entry?;
            let Some(day) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_suffix(".md"))
                .filter(|day| is_day_name(day))
                .map(str::to_owned)
            else {
                continue;
            };
            // `YYYY-MM-DD` sorts as the days do.
            if day < today
                && entry.file_type()?.is_file()
                && newest.as_ref().is_none_or(|newest| &day > newest)
            {
                newest = Some(day);
            }
        }
        Ok(newest)
    }

    /// Remove one person's page: a forget of everything kept under them.
    /// Their mentions on the day pages stay until the night's tidy.
    pub fn forget_person(&self, who: &str) -> io::Result<()> {
        if !memory_page::person_id(who) {
            return Ok(());
        }
        match fs::remove_file(self.root.join("people").join(format!("{who}.md"))) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Remove every page: a forget of everything the lamp remembers.
    pub fn forget_all(&self) -> io::Result<()> {
        for dir in [self.root.join("days"), self.root.join("people")] {
            for entry in fs::read_dir(&dir)? {
                let entry = entry?;
                if entry.file_type()?.is_file() {
                    fs::remove_file(entry.path())?;
                }
            }
        }
        for file in ["place.md", "self.md"] {
            match fs::remove_file(self.root.join(file)) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

/// `YYYY-MM-DD` for a count of days since 1970-01-01.
pub fn day_name(day: i64) -> String {
    let (year, month, day) = civil(day);
    format!("{year:04}-{month:02}-{day:02}")
}

fn is_day_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(at, b)| match at {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        })
}

/// A page as written: nothing for a page not there; a page that is not a
/// regular file, or is not text, is an error.
fn read_page(file: &Path) -> io::Result<String> {
    match fs::symlink_metadata(file) {
        Ok(metadata) if !metadata.is_file() => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "a page is not a regular file",
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(String::new()),
        Err(error) => return Err(error),
    }
    let bytes = fs::read(file)?;
    String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "a page is not text"))
}

/// `text` as one line: whitespace runs, line breaks included, become one
/// space; control and direction characters go; at most [`MOST_NOTE_CHARS`]
/// characters. None if nothing is left.
pub fn one_line(text: &str) -> Option<String> {
    let mut out = String::new();
    for word in text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
    {
        let word: String = word.chars().filter(|c| !turns(*c)).collect();
        if word.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&word);
    }
    if out.chars().count() > MOST_NOTE_CHARS {
        out = out.chars().take(MOST_NOTE_CHARS).collect();
        out = out.trim_end().to_owned();
    }
    (!out.is_empty()).then_some(out)
}

fn turns(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}')
        || ('\u{202a}'..='\u{202e}').contains(&c)
        || ('\u{2066}'..='\u{2069}').contains(&c)
}

/// The notes in one `thought/step`: each action of kind `note`, as its
/// `what`, with its `args` text if it has one (`args.text`), at most
/// [`MOST_NOTES_A_STEP`]. Every other field of the step is passed over.
pub fn notes(step: &Value) -> Vec<String> {
    let Some(actions) = step.get("actions").and_then(Value::as_array) else {
        return Vec::new();
    };
    actions
        .iter()
        .filter(|action| action.get("kind").and_then(Value::as_str) == Some(NOTE))
        .filter_map(|action| {
            let what = action.get("what").and_then(Value::as_str).unwrap_or("");
            let more = action
                .get("args")
                .and_then(|args| args.get("text"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let text = match (what.trim().is_empty(), more.trim().is_empty()) {
                (false, false) => format!("{what}: {more}"),
                (false, true) => what.to_owned(),
                (true, false) => more.to_owned(),
                (true, true) => return None,
            };
            one_line(&text)
        })
        .take(MOST_NOTES_A_STEP)
        .collect()
}

/// The wall clock, in milliseconds since 1970: the pages' days are the
/// lamp's own, never a scene's.
pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Watch `thought/step` on the bus at `root`, adding each step's notes to
/// today's page, until `stop`. A step's own time is not trusted for the day:
/// a line is written at the lamp's clock when it arrives.
pub fn watch(
    root: &Path,
    pages: Arc<Pages>,
    stop: Arc<AtomicBool>,
    log: fn(&str),
) -> io::Result<thread::JoinHandle<()>> {
    let bus = Bus::new(root)?;
    let steps = bus.subscribe(STEP, NAME)?;
    thread::Builder::new()
        .name("memory-pages".to_owned())
        .spawn(move || run(steps, &pages, &stop, log))
}

fn run(mut steps: Subscriber, pages: &Pages, stop: &AtomicBool, log: fn(&str)) {
    let mut failed = false;
    while !stop.load(Ordering::Relaxed) {
        let mut any = false;
        while let Ok(Some(message)) = steps.recv(Duration::ZERO) {
            any = true;
            let Ok(step) = message.json() else { continue };
            let at = now_unix_ms();
            for note in notes(&step) {
                match pages.note(at, &note) {
                    Ok(_) => failed = false,
                    // Said once until a write works again; never the words.
                    Err(_) if !failed => {
                        failed = true;
                        log("a note could not be added to today's page");
                    }
                    Err(_) => {}
                }
            }
        }
        if !any {
            thread::sleep(REST);
        }
    }
}

#[cfg(test)]
mod tests;
