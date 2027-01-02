//! What the lamp remembers as plain pages (the Dec 22 build's piece 13,
//! #11876 c7959683023): a page for each day, one for each person, one for
//! the place and one for itself, as Markdown in memory's own directory, under
//! [`DIR`]. `pai-memory` is their only writer.
//!
//! - **Written from the stream's notes,** which `pai-act` hands over one at a time on the private
//!   service `memory/note`: each adds one line to today's page, `- HH:MM what`, at the lamp's local
//!   time, or to the page of the person it is about. The same again right after it stays that one
//!   line, `- HH:MM to HH:MM, N times: what`. Nothing else of a step comes here.
//! - **Read for the opening** through the private service `memory/page`
//!   (`pai_msgs::memory_page`), whose one caller is `pai-thought`: yesterday's
//!   page, today's, the place's, its own, or one person's.
//! - **Kept as long as memory's journal days** (`--keep-days`): an older
//!   day's page is removed, once a day.
//! - **Forgotten with the store:** a forget of everyone removes every page;
//!   a forget of one person removes their page and every day's page, since
//!   a day's page can't yet be told apart by person. A forget that removed
//!   anything else removes from the day's and people's pages each line that
//!   carries a record the store forgot ([`Pages::forget_records`]): a note holds
//!   words, never an id, so it goes by the record's distinctive words (#13092).
//! - **Tidied at night** by `pai-tasks`, later: it rewrites a day's page and
//!   folds what it learnt into the person, place and self pages, through
//!   memory, so the pages keep one writer.
//!
//! [`DIR`] is named so that no store ever takes it for a person: a person's
//! directory is lowercase ([`crate::Person::new`]), and a forget of a person
//! or of everyone walks only those.
use pai_bus::Bus;
use pai_local_time::{LocalTime, civil};
use pai_msgs::memory_moment::{self, Moment};
pub use pai_msgs::memory_note::one_line;
use pai_msgs::memory_note::turns;
use pai_msgs::memory_page::{self, Answer, Page};
use pai_msgs::routines;
use pai_msgs::{MemoryPages, PageCounts, WeekDay, memory_told};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The pages' directory, inside memory's own.
pub const DIR: &str = pai_msgs::known::MEMORY_PAGES;
/// A day's page is not grown past this many bytes; a note past it is
/// dropped and counted, until the night's tidy makes room.
pub const MOST_DAY_BYTES: u64 = 256 * 1024;
/// A person's page is not grown past this many bytes.
pub const MOST_PERSON_BYTES: u64 = 64 * 1024;
/// `pai-learn`'s list's page (contract 0.100), beside the place's and the lamp's own.
pub const LEARNED_FILE: &str = "learned.md";
/// The directory of each known person's own list, `<person>.md`.
pub const LEARNED_DIR: &str = "learned";
/// Holds the newest forget's mark ([`Pages::forgot`]), and nothing of what went.
const FORGOT_FILE: &str = "forgot";
/// Holds what people said of who set the lamp up ([`SetUp`]).
const SET_UP_FILE: &str = "set_up.json";
/// The most entries the `learned` page keeps, as `pai-learn`'s engine gives at most.
pub const MOST_LEARNED_ENTRIES: usize = 40;
/// The most characters of one entry of the `learned` page.
pub const MOST_LEARNED_ENTRY_CHARS: usize = 200;
/// The name memory says its counts under on the bus.
const NAME: &str = "memory";
/// The moments kept for good (contract 0.103), in a directory of their own:
/// each a picture, `<unix ms>.jpg`, and its page, `<unix ms>.md`.
pub const MOMENTS: &str = "moments";
/// The most bytes all moments take: at that, one more is refused `full`, and
/// none kept is dropped for it.
pub const MOST_MOMENTS_BYTES: u64 = 512 * 1024 * 1024;
/// A note may be written a little before memory keeps what it was of: a forgotten record's pages are
/// looked through from this long before it ([`Pages::forget_records`]).
const NOTE_LEAD_MS: u64 = 10 * 60 * 1000;
/// How long after a record its day's page lines still may be of it, for a word only the lamp's reply has and
/// for a record with no word or number ([`Pages::forget_records`]): such a line goes only from [`NOTE_LEAD_MS`]
/// before it to this long after. A trade-off, not a measure: a note written later (a brain's `Note` may come at any time) stays,
/// and a longer time takes more of other people's notes from the shared day's page.
const NOTE_LAG_MS: u64 = 5 * 60 * 1000;
/// Before this time (2025-01-01) the lamp's clock isn't set: no note is
/// written on a day of 1970.
pub const CLOCK_SET_UNIX_MS: u64 = 1_735_689_600_000;

/// The pages, at `root` (memory's directory joined with [`DIR`]), on the
/// lamp's local day.
pub struct Pages {
    root: PathBuf,
    local: LocalTime,
    /// A day's page older than this many days is removed, as memory's own
    /// journal days are (`--keep-days`).
    keep_days: u32,
    /// The day the pages were last pruned on, so they are pruned once a day.
    pruned: AtomicI64,
    /// The owner's name file, memory's own credential (`--owner-file`), read
    /// at each note so that the name is never written on a page
    /// ([`Self::without_name`]).
    owner_file: Option<PathBuf>,
    /// Held while a person's page is written: a note appended in place ([`Self::note_about`],
    /// from `memory/note`) and the routines written whole by a rename ([`Self::set_routines`])
    /// never cross, so no note goes to a page about to be replaced (Reviewers 1
    /// and 4 on #12584). A forget of a person or of everyone takes it too, so a page read before
    /// it is never renamed back after it.
    people: std::sync::Mutex<u64>,
    /// When something was last forgotten, on the wall clock, 0 for not since the start: set under
    /// `people`. A moment whose picture is from before it is refused ([`Self::moment`]).
    forgot_ms: AtomicU64,
    /// [`Self::forgot`].
    forgot: std::sync::Mutex<String>,
    // A single mind ask can move the mark twice (store, then pages).
    // The count publisher must not show the intermediate revision.
    pub(crate) publishing: std::sync::Mutex<()>,
    /// The `learned` list's mark ([`Self::list_mark`]).
    mark: AtomicU64,
    /// How often each page was written ([`Self::counts`]).
    counts: std::sync::Mutex<PageCounts>,
    /// Wakes [`tell`] when one moved.
    counted: std::sync::Condvar,
}

/// One record the store forgot, for the pages ([`Pages::forget_records`]): whose (for a room's line, who was seen
/// saying it), when it was said, and its
/// distinctive words ([`crate::search::content_words`]: a heard line's past the lamp's call,
/// [`crate::search::past_call`], and the record's own text, a kept thing's or an observation's), which reach
/// every later day, a number of three digits or more in the lamp's reply among them; the other words only the
/// lamp's reply has (`near`) and the numbers of one or two digits the person said past the call ("42",
/// [`crate::search::digit_runs`]), matched only at the time of it; none of them for a record without ("OK.").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gone {
    pub person: String,
    pub at_unix_ms: u64,
    pub words: Vec<String>,
    pub near: Vec<String>,
    pub numbers: Vec<String>,
}

/// What people said of who set the lamp up, by memory's ids alone (contract 0.366). It is kept in the pages'
/// folder, so all that empties that takes it too.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SetUp {
    /// Who said that it was them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Who said that it wasn't.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_by: Vec<String>,
}

impl SetUp {
    fn let_go(&mut self, gone: impl Fn(&str) -> bool) {
        self.by.take_if(|id| gone(id));
        self.not_by.retain(|id| !gone(id));
    }
}

impl Pages {
    /// The pages under `memory_dir`, made private (0700) if they are not
    /// there. `memory_dir` is memory's own directory, already checked as
    /// private by the store.
    pub fn open(memory_dir: &Path, local: LocalTime, keep_days: u32) -> io::Result<Self> {
        let root = memory_dir.join(DIR);
        for dir in [
            root.clone(),
            root.join("days"),
            root.join("people"),
            root.join(LEARNED_DIR),
            root.join(MOMENTS),
        ] {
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
        let forgot = match fs::read_to_string(root.join(FORGOT_FILE)) {
            Ok(mark) if is_mark(&mark) => mark,
            // None yet, or none that can be read: a new one, so what was kept under another goes.
            _ => new_mark(&root, "")?,
        };
        Ok(Self {
            root,
            forgot: std::sync::Mutex::new(forgot),
            publishing: std::sync::Mutex::default(),
            local,
            keep_days: keep_days.max(1),
            pruned: AtomicI64::new(i64::MIN),
            owner_file: None,
            people: std::sync::Mutex::new(forgets_from()),
            forgot_ms: AtomicU64::new(0),
            mark: AtomicU64::new(now_unix_ms().saturating_mul(1_000)),
            counts: std::sync::Mutex::default(),
            counted: std::sync::Condvar::new(),
        })
    }

    /// The newest forget's mark, for `memory/pages` (contract 0.115): another one after each
    /// forget, and the same after a restart.
    pub fn forgot(&self) -> String {
        self.forgot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Something is being forgotten. On the disk before any page goes, so a forget cut short is
    /// told too. One that can't be written never stops the forget: the asker hears it failed.
    fn mark_forgot(&self) -> io::Result<()> {
        let mut forgot = self
            .forgot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *forgot = new_mark(&self.root, &forgot)?;
        Ok(())
    }

    /// How often each page was written since the start, for `memory/pages` (contract 0.115).
    pub fn counts(&self) -> PageCounts {
        *self
            .counts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn changed(&self, count: impl FnOnce(&mut PageCounts)) {
        count(
            &mut self
                .counts
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        self.counted.notify_all();
    }

    /// What was asked of the lamp from then on is another list now.
    pub fn asked_changed(&self) {
        self.changed(|n| n.asked += 1);
    }

    /// The counts once they are no longer `told`, or as they are when `most` has passed.
    fn counts_after(&self, told: &PageCounts, most: Duration) -> PageCounts {
        let counts = self
            .counts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *self
            .counted
            .wait_timeout_while(counts, most, |now| now == told)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0
    }

    /// A forget may have reached any page, also when it failed part way.
    fn all_changed(&self) {
        self.changed(|n| {
            for page in [
                &mut n.person,
                &mut n.yesterday,
                &mut n.today,
                &mut n.place,
                &mut n.myself,
                &mut n.learned,
                &mut n.moments,
                &mut n.asked,
            ] {
                *page += 1;
            }
        });
    }

    /// The local day turned: another page is today's, and another yesterday's.
    fn day_turned(&self) {
        self.changed(|n| {
            n.today += 1;
            n.yesterday += 1;
        });
    }

    /// Keep the owner's name, read from `file` at each note, off every page.
    pub fn owner_file(mut self, file: Option<PathBuf>) -> Self {
        self.owner_file = file;
        self
    }

    /// What people said of who set the lamp up; nothing when it can't be read.
    pub fn set_up(&self) -> SetUp {
        let kept = fs::read(self.root.join(SET_UP_FILE)).ok();
        kept.and_then(|kept| serde_json::from_slice(&kept).ok())
            .unwrap_or_default()
    }

    /// Keeps that `who` said it was them who set the lamp up, or that it wasn't.
    pub fn said_of_set_up(&self, who: &str, yes: bool) -> io::Result<()> {
        self.set_up_now(|kept| {
            kept.let_go(|id| id == who);
            match yes {
                true => kept.by = Some(who.to_owned()),
                false => kept.not_by.push(who.to_owned()),
            }
        })
    }

    /// Lets go what was said of it by anybody the eyes don't know any more, now that they have said whom
    /// they do: a face forgotten and given again under the same name has the same id, and may be somebody
    /// else's.
    pub fn set_up_among(&self, known: impl Fn(&str) -> bool) -> io::Result<()> {
        self.set_up_now(|kept| kept.let_go(|id| !known(id)))
    }

    fn set_up_now(&self, change: impl FnOnce(&mut SetUp)) -> io::Result<()> {
        // As a person's page: what a forget took is never written back.
        let _people = self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.change_set_up(change)
    }

    fn change_set_up(&self, change: impl FnOnce(&mut SetUp)) -> io::Result<()> {
        let before = self.set_up();
        let mut kept = before.clone();
        change(&mut kept);
        let file = self.root.join(SET_UP_FILE);
        if kept == before {
            Ok(())
        } else if kept == SetUp::default() {
            remove_if_there(&file)
        } else {
            replace(&file, &serde_json::to_vec(&kept)?)
        }
    }

    /// The owner's name now, as `memory/person` takes it; none without one.
    pub fn owner_name(&self) -> Option<String> {
        use std::io::Read as _;
        let file = self.owner_file.as_ref()?;
        let mut bytes = Vec::new();
        fs::File::open(file)
            .ok()?
            .take(pai_msgs::memory_person::MOST_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        pai_msgs::memory_person::Person::of_file(&bytes).name
    }

    /// `text` with the owner's name as "the person" ([`without`]): a
    /// person's name passes between programs only by `memory/person`, to
    /// `pai-skills` alone, and the pages go into the stream's opening.
    pub fn without_name(&self, text: &str) -> String {
        match self.owner_name() {
            Some(name) => without(text, &name),
            None => text.to_owned(),
        }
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
    /// heading. What the page's last line says already is told there, with from when to when and
    /// how often ([`timed`]): a thought that comes every other second in an empty room says the
    /// same each time, and line by line it pushed the morning out of what the talk is told of the
    /// day (#13038). No time is lost, so something that happened twice stands there as twice.
    /// Empty text adds nothing. True if the page has it.
    pub fn note(&self, at_unix_ms: u64, text: &str) -> io::Result<bool> {
        let Some(text) = one_line(&self.without_name(text)) else {
            return Ok(false);
        };
        // A lamp whose clock isn't set yet has no day to write on.
        if at_unix_ms < CLOCK_SET_UNIX_MS {
            return Ok(false);
        }
        self.prune(at_unix_ms)?;
        // Held to the end: a forget in between never has its lines written back.
        let _people = self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let day = self.day_name(at_unix_ms);
        let minute = self.local.minute_of_day(at_unix_ms);
        let now = format!("{:02}:{:02}", minute / 60, minute % 60);
        let file = self.day_file(&day);
        let new = match fs::symlink_metadata(&file) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "a day's page is not a regular file",
                ));
            }
            Ok(metadata) => {
                // One that power loss left in the middle of a letter is only added to.
                let page = String::from_utf8(fs::read(&file)?).unwrap_or_default();
                if let Some((before, since, times)) = last_says(&page, &text) {
                    let line = timed(since, &now, times.saturating_add(1), &text);
                    replace(&file, format!("{before}{line}").as_bytes())?;
                    self.changed(|n| n.today += 1);
                    return Ok(true);
                }
                if metadata.len() >= MOST_DAY_BYTES {
                    return Ok(false);
                }
                false
            }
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
        line.push_str(&timed(&now, &now, 1, &text));
        // One write: a reader sees the line whole or not at all.
        out.write_all(line.as_bytes())?;
        out.sync_data()?;
        self.changed(|n| n.today += 1);
        Ok(true)
    }

    /// Add `text` to `who`'s page as one line, `- YYYY-MM-DD text`, on the
    /// lamp's local day of `at_unix_ms`. The page starts with a heading of
    /// its own. A person's page stops taking notes at [`MOST_PERSON_BYTES`],
    /// until the night's tidy makes room. True if a line was added.
    pub fn note_about(&self, who: &str, at_unix_ms: u64, text: &str) -> io::Result<bool> {
        let Some(text) = one_line(&self.without_name(text)) else {
            return Ok(false);
        };
        if !memory_page::person_id(who) || at_unix_ms < CLOCK_SET_UNIX_MS {
            return Ok(false);
        }
        let _people = self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let file = self.root.join("people").join(format!("{who}.md"));
        let new = match fs::symlink_metadata(&file) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "a person's page is not a regular file",
                ));
            }
            Ok(metadata) if metadata.len() >= MOST_PERSON_BYTES => return Ok(false),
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
            line.push_str(&format!("# {who}\n\n"));
        }
        line.push_str(&format!("- {} {text}\n", self.day_name(at_unix_ms)));
        out.write_all(line.as_bytes())?;
        out.sync_data()?;
        self.changed(|n| n.person += 1);
        Ok(true)
    }

    /// A person's routines, written whole as their page's [`routines::HEADING`] section (the
    /// night's tidy, "Routines", the PM's 11:16 on #12464): each in the one form, a name taken out
    /// as from a note, at most [`routines::MOST`]. The section sits under the page's title, so the
    /// notes that follow are never inside it; no routines remove it. False when nothing was
    /// written: no fit person, or a page that would pass [`MOST_PERSON_BYTES`]. A routine is a
    /// fact the stream reads; nothing here decides an act.
    pub fn set_routines(&self, who: &str, list: &[routines::Routine]) -> io::Result<bool> {
        Ok(self.set_routines_since(who, list, None)?.unwrap_or(false))
    }

    /// The forgets counted so far ([`Self::tidy_read`]).
    pub fn forgets(&self) -> u64 {
        *self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// [`Self::set_routines`] for the night's tidy, which read the pages when the forgets were at
    /// `forgets` ([`Self::tidy_read`]): `None`, and nothing written, when anything was forgotten
    /// since, so routines drawn from pages a person had forgotten never come back (Reviewer 1 on
    /// #12638).
    pub fn set_routines_unless_forgotten(
        &self,
        who: &str,
        list: &[routines::Routine],
        forgets: u64,
    ) -> io::Result<Option<bool>> {
        self.set_routines_since(who, list, Some(forgets))
    }

    fn set_routines_since(
        &self,
        who: &str,
        list: &[routines::Routine],
        forgets: Option<u64>,
    ) -> io::Result<Option<bool>> {
        if !memory_page::person_id(who) {
            return Ok(Some(false));
        }
        // From the read to the rename, nothing else writes a person's page.
        let people = self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if forgets.is_some_and(|forgets| forgets != *people) {
            return Ok(None);
        }
        let file = self.root.join("people").join(format!("{who}.md"));
        let old = match fs::symlink_metadata(&file) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "a person's page is not a regular file",
                ));
            }
            Ok(_) => {
                let mut text = String::new();
                OpenOptions::new()
                    .read(true)
                    .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
                    .open(&file)?
                    .read_to_string(&mut text)?;
                text
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => format!("# {who}\n\n"),
            Err(error) => return Err(error),
        };
        let section: Vec<String> = list
            .iter()
            .filter_map(|routine| {
                let what = one_line(&self.without_name(&routine.what))?;
                let named = routines::Routine {
                    what,
                    ..routine.clone()
                };
                // Written only as the form reads back: what the name left must still be one.
                routines::Routine::parse(&named.to_string()).map(|_| named.to_string())
            })
            .take(routines::MOST)
            .collect();
        let new = with_routines(&old, &section);
        if new.len() as u64 > MOST_PERSON_BYTES {
            return Ok(Some(false));
        }
        let partial = self.root.join("people").join(format!(".{who}.md.new"));
        let _ = fs::remove_file(&partial);
        let mut out = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .open(&partial)?;
        out.write_all(new.as_bytes())?;
        out.sync_data()?;
        fs::rename(&partial, &file)?;
        self.changed(|n| n.person += 1);
        Ok(Some(true))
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
            // The store's own ([`crate::asked::page`]).
            Page::Asked | Page::AskedByAll => {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"));
            }
            Page::Place => (None, Some(self.root.join("place.md"))),
            Page::Myself => (None, Some(self.root.join("self.md"))),
            Page::Learned => (None, Some(self.learned_file(None)?)),
            Page::LearnedOf(who) => return self.learned_page(who).map(|(answer, _)| answer),
            Page::Moments => {
                return Ok(Answer {
                    page: page.name().to_owned(),
                    day: None,
                    text: memory_page::newest(&self.moments()?),
                    each: Vec::new(),
                });
            }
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
            each: Vec::new(),
        })
    }

    /// The pages of the [`memory_told::WEEK_DAYS`] before the day of `now_unix_ms` that have one
    /// (`memory/week`): the newest days whole first, within [`memory_told::WEEK_BYTES`] together,
    /// and of the one that no longer fits its newest whole lines.
    pub fn week(&self, now_unix_ms: u64) -> io::Result<Vec<WeekDay>> {
        let today = self.local.day(now_unix_ms);
        let mut room = memory_told::WEEK_BYTES;
        let mut days = Vec::new();
        for back in 1..=memory_told::WEEK_DAYS as i64 {
            let day = day_name(today - back);
            let text = read_page(&self.day_file(&day))?;
            if text.trim().is_empty() {
                continue;
            }
            let whole = text.len() <= room;
            let text = memory_page::newest_within(&text, room);
            room -= text.len();
            days.push(WeekDay { day, text });
            if !whole {
                break;
            }
        }
        days.reverse();
        Ok(days)
    }

    /// Everybody who has a page, by the name it is kept under.
    pub fn people(&self) -> io::Result<Vec<String>> {
        let mut found = Vec::new();
        for entry in fs::read_dir(self.root.join("people"))? {
            let name = entry?.file_name();
            found.extend(
                name.to_str()
                    .and_then(|name| name.strip_suffix(".md"))
                    .filter(|who| memory_page::person_id(who))
                    .map(str::to_owned),
            );
        }
        Ok(found)
    }

    /// `who`'s page whole; empty for none.
    pub fn page_of(&self, who: &str) -> io::Result<String> {
        if !memory_page::person_id(who) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a person"));
        }
        read_page(&self.root.join("people").join(format!("{who}.md")))
    }

    /// The night's tidy's read ([`routines::Read`]): `who`'s page and the pages of the last
    /// `days` days up to the day of `now_unix_ms` that have one, oldest first, each its newest
    /// whole lines within the read's bounds.
    pub fn tidy_read(&self, who: &str, days: u8, now_unix_ms: u64) -> io::Result<routines::Pages> {
        if !memory_page::person_id(who) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a person"));
        }
        // Read under the people lock, beside the forgets so far: the tidy's write hands them
        // back, and is refused if anything was forgotten in between.
        let people = self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let forgets = *people;
        let person = read_page(&self.root.join("people").join(format!("{who}.md")))?;
        let today = self.local.day(now_unix_ms);
        let mut pages = Vec::new();
        for back in (0..i64::from(days)).rev() {
            let day = day_name(today - back);
            let text = read_page(&self.day_file(&day))?;
            if !text.trim().is_empty() {
                pages.push(routines::DayPage {
                    day,
                    text: memory_page::newest_within(&text, routines::READ_DAY_BYTES),
                });
            }
        }
        drop(people);
        Ok(routines::Pages {
            person: memory_page::newest_within(&person, routines::READ_PERSON_BYTES),
            days: pages,
            forgets,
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

    /// Remove each day's page older than [`Self::keep_days`] before the day
    /// of `now_unix_ms`, once a day. True if it pruned today.
    pub fn prune(&self, now_unix_ms: u64) -> io::Result<bool> {
        let today = self.local.day(now_unix_ms);
        if self.pruned.swap(today, Ordering::Relaxed) == today {
            return Ok(false);
        }
        let oldest = day_name(today - i64::from(self.keep_days) + 1);
        // Yesterday's page is the newest before today, so an old one may have been it.
        self.changed(|n| n.yesterday += 1);
        for entry in fs::read_dir(self.root.join("days"))? {
            let entry = entry?;
            let old = entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_suffix(".md"))
                .is_some_and(|day| is_day_name(day) && day < oldest.as_str());
            if old && entry.file_type()?.is_file() {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(true)
    }

    /// A forget of everything kept under one person: their page, every
    /// day's page, their own learned list, the room's and every moment kept, since
    /// none of the last three can be told apart by person (no tidy strips one
    /// person's lines, and a picture may show them). What was learned from
    /// somebody else's own words stays theirs.
    pub fn forget_person(&self, who: &str) -> io::Result<()> {
        let marked = self.mark_forgot();
        let done = self.forget_person_now(who);
        self.all_changed();
        done.and(marked)
    }

    fn forget_person_now(&self, who: &str) -> io::Result<()> {
        let mut people = self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Counted first: a tidy that read before it writes nothing after ([`Self::tidy_read`]).
        *people = people.wrapping_add(1);
        self.forgot_ms.store(now_unix_ms(), Ordering::Relaxed);
        if memory_page::person_id(who) {
            match fs::remove_file(self.root.join("people").join(format!("{who}.md"))) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        self.change_set_up(|kept| kept.let_go(|id| id == who))?;
        remove_files(&self.root.join(MOMENTS))?;
        self.lists_moved();
        remove_if_there(&self.learned_file(None)?)?;
        if memory_page::person_id(who) {
            remove_if_there(&self.learned_file(Some(who))?)?;
        }
        remove_files(&self.root.join("days"))
    }

    /// Where a learned list is kept: `who`'s own, or the room's.
    fn learned_file(&self, who: Option<&str>) -> io::Result<PathBuf> {
        match who {
            None => Ok(self.root.join(LEARNED_FILE)),
            Some(who) if memory_page::person_id(who) => {
                Ok(self.root.join(LEARNED_DIR).join(format!("{who}.md")))
            }
            Some(_) => Err(io::Error::new(io::ErrorKind::InvalidInput, "not a person")),
        }
    }

    /// The lists' one mark: another after each forget that removed something,
    /// and after a start. `pai-learn` takes it before it reads the talk, and
    /// a list is kept only while it still stands, so a list made from what
    /// was since forgotten is never kept.
    pub fn list_mark(&self) -> u64 {
        self.mark.load(Ordering::Relaxed)
    }

    /// Something was forgotten, `from` on: the number of the oldest exchange that went. What was learned before that one
    /// was said can't be of it and stays, all else goes ([`Self::lists_without`]). Without a number nobody can tell, and
    /// every list goes.
    pub fn forget_list(&self, from: Option<u64>) -> io::Result<()> {
        let marked = self.mark_forgot();
        let done = match from {
            Some(from) => self.lists_without(|_, number| number >= from, Some(from)),
            None => self.forget_list_now(),
        };
        // A list that can't be written is no reason to keep what was to be forgotten.
        done.or_else(|_| self.forget_list_now()).and(marked)
    }

    /// Takes from each person's list the entries that go, by their words and their number. `pai-learn` reads the talk from
    /// its beginning for a list that lost one, or that had read as far as `from`: a forgotten line may have taken the place
    /// of an older one, or shared an entry with it. What stays is there meanwhile.
    fn lists_without(&self, goes: impl Fn(&str, u64) -> bool, from: Option<u64>) -> io::Result<()> {
        self.lists_moved();
        remove_if_there(&self.root.join(LEARNED_FILE))?;
        for entry in fs::read_dir(self.root.join(LEARNED_DIR))? {
            let file = entry?.path();
            if file.extension().is_none_or(|kind| kind != "md") {
                continue;
            }
            let mut list = LearnedList::of(&read_page(&file)?);
            let before = list.entries.len();
            list.entries.retain(|(entry, number)| !goes(entry, *number));
            if list.entries.len() == before && from.is_none_or(|from| list.through < from) {
                continue;
            }
            if list.entries.is_empty() {
                remove_if_there(&file)?;
            } else {
                list.through = 0;
                replace(&file, list.page().as_bytes())?;
            }
        }
        Ok(())
    }

    /// One thing was to be forgotten, and memory had none of it: what another part keeps of its own
    /// may still have it, so the mark moves, as `memory/forgot_one` is told. No page changed.
    pub fn forgot_elsewhere(&self) -> io::Result<()> {
        self.mark_forgot()
    }

    fn forget_list_now(&self) -> io::Result<()> {
        self.lists_moved();
        remove_if_there(&self.root.join(LEARNED_FILE))?;
        remove_files(&self.root.join(LEARNED_DIR))
    }

    /// No list begun before now is kept.
    fn lists_moved(&self) {
        self.mark.fetch_add(1, Ordering::Relaxed);
        self.changed(|n| n.learned += 1);
    }

    /// Read the sentences and their last exchange from the same file snapshot. Only
    /// the learner receives the position. Older pages have just the Markdown body.
    pub fn learned_page(&self, who: &str) -> io::Result<(Answer, Option<u64>)> {
        let page = read_page(&self.learned_file(Some(who))?)?;
        let through = LearnedList::of(&page).through;
        let (_, text) = LearnedList::parted(&page);
        Ok((
            Answer {
                page: Page::Learned.name().to_owned(),
                day: None,
                text: memory_page::newest(text),
                each: Vec::new(),
            },
            (through > 0).then_some(through),
        ))
    }

    /// `pai-learn`'s list (contract 0.100), `who`'s own or the room's, as its whole page, in
    /// place of the one before: a heading, then `- entry` a line, each one
    /// line, at most
    /// [`MOST_LEARNED_ENTRIES`] and [`MOST_LEARNED_ENTRY_CHARS`] characters
    /// each, empty ones dropped. Written to a new file and renamed over the
    /// old, so a reader sees the old list or the new one whole. No entry
    /// removes the page. Alone of the pages it holds the owner's own name
    /// (the PM's 02:14 on #12464, 24 Dec): it is where a wrong name is
    /// corrected. The number of entries kept.
    pub fn learned(&self, who: Option<&str>, list: &[String]) -> io::Result<usize> {
        self.learned_through(who, list, None)
    }

    /// One atomic replacement for the whole list and its position. Even a conversation
    /// with no lasting facts can be complete, so an empty list can have a position.
    pub fn learned_through(
        &self,
        who: Option<&str>,
        list: &[String],
        through: Option<u64>,
    ) -> io::Result<usize> {
        let entries: Vec<String> = list
            .iter()
            .filter_map(|entry| one_line(entry))
            .map(|entry| entry.chars().take(MOST_LEARNED_ENTRY_CHARS).collect())
            .take(MOST_LEARNED_ENTRIES)
            .collect();
        let file = self.learned_file(who)?;
        if entries.is_empty() && through.is_none() {
            return match fs::remove_file(&file) {
                Ok(()) => {
                    self.changed(|n| n.learned += 1);
                    Ok(0)
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
                Err(error) => Err(error),
            };
        }
        let page = match through {
            Some(through) if who.is_some() && through > 0 => {
                // An entry that stands as it was is of the lines it was made from. Another may be of any line read by now,
                // and of any entry it was given with.
                let before = LearnedList::of(&read_page(&file)?).entries;
                let newest = before
                    .iter()
                    .map(|(_, number)| *number)
                    .fold(through, u64::max);
                let number = |entry: &String| {
                    let same = before.iter().find(|(old, _)| old == entry);
                    same.map_or(newest, |(_, number)| *number)
                };
                let entries = entries.iter().map(|entry| (entry.clone(), number(entry)));
                LearnedList {
                    through,
                    entries: entries.collect(),
                }
                .page()
            }
            Some(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid learned position",
                ));
            }
            None => learned_text(entries.iter()),
        };
        replace(&file, page.as_bytes())?;
        self.changed(|n| n.learned += 1);
        Ok(entries.len())
    }

    fn moment_files(&self, at_unix_ms: u64) -> (PathBuf, PathBuf) {
        let dir = self.root.join(MOMENTS);
        (
            dir.join(format!("{at_unix_ms}.jpg")),
            dir.join(format!("{at_unix_ms}.md")),
        )
    }

    /// When each moment kept was, oldest first: those with a page. A picture
    /// whose page was never written is none.
    fn moment_times(&self) -> io::Result<Vec<u64>> {
        let mut times = Vec::new();
        for entry in fs::read_dir(self.root.join(MOMENTS))? {
            let name = entry?.file_name();
            times.extend(
                name.to_str()
                    .and_then(|name| name.strip_suffix(".md"))
                    .and_then(|at| at.parse::<u64>().ok()),
            );
        }
        times.sort_unstable();
        Ok(times)
    }

    /// Keep a moment for good (contract 0.103): its picture, then its page,
    /// `# YYYY-MM-DD HH:MM`, what the lamp felt, and the words, with the
    /// owner's name as "the person". The days' expiry never reaches it. The
    /// same moment again replaces itself. A short code when it isn't kept:
    /// `forgotten` for a picture from before the last forget, which was on
    /// its way here when something was forgotten and may show it.
    pub fn moment(&self, moment: &Moment, jpeg: &[u8]) -> Result<(), &'static str> {
        if moment.check().is_err() || moment.at_unix_ms < CLOCK_SET_UNIX_MS {
            return Err("bad_moment");
        }
        if jpeg.len() > memory_moment::MOST_BYTES || !jpeg.starts_with(&[0xff, 0xd8, 0xff]) {
            return Err("bad_picture");
        }
        // Held to the end, so no forget comes between this check and the page.
        let _people = self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if moment.at_unix_ms <= self.forgot_ms.load(Ordering::Relaxed) {
            return Err("forgotten");
        }
        let failed = |_| "failed";
        let mut held = 0;
        for entry in fs::read_dir(self.root.join(MOMENTS)).map_err(failed)? {
            held += entry
                .and_then(|entry| entry.metadata())
                .map_err(failed)?
                .len();
        }
        if held + (jpeg.len() + moment.text.len()) as u64 > MOST_MOMENTS_BYTES {
            return Err("full");
        }
        let at = moment.at_unix_ms;
        let minute = self.local.minute_of_day(at);
        let mut page = format!(
            "# {} {:02}:{:02}\n\n",
            self.day_name(at),
            minute / 60,
            minute % 60
        );
        if let Some(felt) = moment
            .feeling
            .and_then(|felt| serde_json::to_value(felt).ok())
        {
            page.push_str(&format!("Felt: {}\n\n", felt.as_str().unwrap_or_default()));
        }
        for line in moment.text.lines() {
            page.push_str(&one_line_whole(&self.without_name(line)));
            page.push('\n');
        }
        let (picture, words) = self.moment_files(at);
        replace(&picture, jpeg).map_err(failed)?;
        replace(&words, page.as_bytes()).map_err(failed)?;
        self.changed(|n| n.moments += 1);
        Ok(())
    }

    /// The moments kept, a line each, oldest first.
    fn moments(&self) -> io::Result<String> {
        let mut text = String::new();
        for at in self.moment_times()? {
            let page = read_page(&self.moment_files(at).1)?;
            let mut lines = page.lines().filter(|line| !line.is_empty());
            let when = lines.next().unwrap_or_default().trim_start_matches("# ");
            let mut what = lines.next().unwrap_or_default();
            let mut felt = String::new();
            if let Some(feeling) = what.strip_prefix("Felt: ") {
                felt = format!(" (felt {feeling})");
                what = lines.next().unwrap_or_default();
            }
            text.push_str(&format!("- {when} {what}{felt}\n"));
        }
        Ok(text)
    }

    /// Remove every line about any of `subjects` (key words, every one of a
    /// subject in the line) from every page: a forget about a thing
    /// (contract 0.105). Headings stay. Each page is replaced whole. Of the
    /// learned lists only the entries about it go; those made from what the
    /// store forgot of it went with that ([`Self::forget_list`]). How many
    /// lines went.
    pub fn forget_about(&self, subjects: &[Vec<String>]) -> io::Result<usize> {
        let marked = self.mark_forgot();
        let done = self.forget_about_now(subjects);
        self.all_changed();
        marked.and(done)
    }

    fn forget_about_now(&self, subjects: &[Vec<String>]) -> io::Result<usize> {
        // Held to the end and counted first, as in [`Self::forget_person`]: a tidy that read
        // before it writes nothing after, and no person's page is written in between.
        let mut people = self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *people = people.wrapping_add(1);
        self.forgot_ms.store(now_unix_ms(), Ordering::Relaxed);
        let mut files = vec![self.root.join("place.md"), self.root.join("self.md")];
        for dir in ["days", "people"] {
            for entry in fs::read_dir(self.root.join(dir))? {
                let file = entry?.path();
                if file.extension().is_some_and(|kind| kind == "md") {
                    files.push(file);
                }
            }
        }
        let mut gone = 0;
        // A moment about it goes whole, its picture first: a page is never
        // left without what it tells of.
        let moments = self
            .moment_times()?
            .into_iter()
            .map(|at| self.moment_files(at).1);
        let mut done = every_page(moments, |page| {
            let picture = page.with_extension("jpg");
            match read_or_remove(page)? {
                None => remove_if_there(&picture)?,
                Some(text) if crate::subjects::about_any(subjects, &text) => {
                    remove_if_there(&picture)?;
                    remove_if_there(page)?;
                }
                Some(_) => return Ok(()),
            }
            gone += 1;
            Ok(())
        });
        done = done.and(every_page(files, |file| {
            let Some(page) = read_or_remove(file)? else {
                return Ok(());
            };
            let kept: Vec<&str> = page
                .lines()
                .filter(|line| {
                    !line.starts_with("- ") || !crate::subjects::about_any(subjects, line)
                })
                .collect();
            let went = page.lines().count() - kept.len();
            if went > 0 {
                replace(file, format!("{}\n", kept.join("\n")).as_bytes())?;
                gone += went;
            }
            Ok(())
        }));
        let mut lists = vec![self.root.join(LEARNED_FILE)];
        for entry in fs::read_dir(self.root.join(LEARNED_DIR))? {
            lists.push(entry?.path());
        }
        let mut learned = 0;
        done = done.and(every_page(lists, |list| {
            learned += read_or_remove(list)?
                .unwrap_or_default()
                .lines()
                .filter(|line| line.starts_with("- ") && crate::subjects::about_any(subjects, line))
                .count();
            Ok(())
        }));
        if learned > 0 {
            done = done.and(
                self.lists_without(|entry, _| crate::subjects::about_any(subjects, entry), None),
            );
        }
        gone += learned;
        done.map(|()| gone)
    }

    /// Records the store forgot, each as [`Gone`]: from each page that may hold one only the lines that carry it
    /// go. A line carries a record when it shares one of the record's distinctive words
    /// ([`crate::search::content_words`], as [`Gone::words`] has them), on a day's page of the record's day or later,
    /// and on its person's page (a room's line: who was seen saying it, every person's when nobody was) in a note of
    /// that day or later or in a line with no day, read past the line's own day or time. A word only the lamp's
    /// reply has ([`Gone::near`]) takes a day's page line only of the record's time (as
    /// below) and a person's note only of the days of it (ten minutes before, its own, the next); a number of
    /// one or two digits the person said ([`Gone::numbers`]) a day's page line of the days its time reaches and
    /// such a note. A record with no word or number of the person's ("OK.", whatever its reply said) can't be
    /// told by its words (#8031): a day's page loses the lines whose time touches [`NOTE_LEAD_MS`] before it to
    /// [`NOTE_LAG_MS`] after (the day before or the next too, across midnight; a line with no time on such a day
    /// goes), never the whole page, which holds other people's notes too; its person's page, whose notes have
    /// only a day, loses the notes of those days. Under [`LocalTime::System`] a zone changed since the note was
    /// written is read in the new zone: a known limit. A
    /// routine stays unless it carries one. Without the records (the legacy store) nobody can tell, and every day's
    /// and person's page goes. A forget about a thing takes its lines by its words instead ([`Self::forget_about`]).
    pub fn forget_records(&self, records: Option<&[Gone]>) -> io::Result<()> {
        let marked = self.mark_forgot();
        let done = self.forget_records_now(records);
        // A forget may have reached these, also when it failed part way; the lists move with
        // [`Self::forget_list`].
        self.changed(|n| {
            n.person += 1;
            n.yesterday += 1;
            n.today += 1;
        });
        done.and(marked)
    }

    fn forget_records_now(&self, records: Option<&[Gone]>) -> io::Result<()> {
        // Held to the end and counted first, as in [`Self::forget_person`].
        let mut people = self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *people = people.wrapping_add(1);
        self.forgot_ms.store(now_unix_ms(), Ordering::Relaxed);
        let Some(records) = records else {
            return remove_files(&self.root.join("days"))
                .and(remove_files(&self.root.join("people")));
        };
        // The zone read once for the whole forget: under `--zone system` each reading looks at its files.
        let local = LocalTime::Zone(self.local.time_zone());
        let day_of = |at: u64| day_name(local.day(at));
        let reaches: Vec<Reach> = records
            .iter()
            .map(|gone| {
                let from = gone.at_unix_ms.saturating_sub(NOTE_LEAD_MS);
                let to = gone.at_unix_ms.saturating_add(NOTE_LAG_MS);
                // A day's page lines of the record's time, for the words only the lamp's reply has or a
                // record with no word or number at all: for each day its time reaches, its first and last
                // minute there, read minute by minute (a clock put back an hour reads 01:55 then 01:00).
                let mut window: Vec<(String, u16, u16)> = Vec::new();
                if !gone.near.is_empty() || (gone.words.is_empty() && gone.numbers.is_empty()) {
                    for step in 0..=(NOTE_LEAD_MS + NOTE_LAG_MS) / 60_000 {
                        let at = from.saturating_add(step * 60_000);
                        let (day, minute) = (day_of(at), local.minute_of_day(at));
                        match window.iter_mut().find(|(known, ..)| *known == day) {
                            Some((_, first, last)) => {
                                *first = (*first).min(minute);
                                *last = (*last).max(minute);
                            }
                            None => window.push((day, minute, minute)),
                        }
                    }
                }
                Reach {
                    from: day_of(from),
                    to: day_of(to),
                    own: day_of(gone.at_unix_ms),
                    next: day_name(local.day(gone.at_unix_ms) + 1),
                    window,
                }
            })
            .collect();
        // Whether `line`, on a page of `day` (none: a line with no day) for `who` (none: a day's page), carries one.
        let carries = |line: &str, day: Option<&str>, who: Option<&str>| {
            // What the line says, past its own day or time ("- 2026-10-13", "- 10:04 to 10:05, 2 times:").
            let said = said(line);
            let words = crate::search::content_words(said);
            let numbers = crate::search::digit_runs(said);
            records.iter().zip(&reaches).any(|(gone, reach)| {
                let theirs = who
                    .is_none_or(|who| gone.person == who || gone.person == crate::Person::EVERYONE);
                if !theirs || day.is_some_and(|day| day < reach.from.as_str()) {
                    return false;
                }
                // A person's note of the days of its time: of ten minutes before it, its own day or the next.
                let near_day = day
                    .is_some_and(|day| day == reach.from || day == reach.own || day == reach.next);
                // A short number the person said: a day's page of the days its time reaches, or such a note.
                let number_day = match who {
                    None => day.is_some_and(|day| day == reach.from || day == reach.to),
                    Some(_) => near_day,
                };
                // A word only the lamp's reply has: a day's page line of its time, or such a note.
                let near = match who {
                    None => day.is_some_and(|day| touches(line, day, &reach.window)),
                    Some(_) => near_day,
                };
                if gone.words.iter().any(|word| words.contains(word))
                    || (number_day && gone.numbers.iter().any(|number| numbers.contains(number)))
                    || (near && gone.near.iter().any(|word| words.contains(word)))
                {
                    return true;
                }
                // No word or number of the person's: the lines of its time, whatever the reply said.
                if !(gone.words.is_empty() && gone.numbers.is_empty()) {
                    return false;
                }
                match who {
                    Some(_) => day.is_some_and(|day| day <= reach.to.as_str()),
                    None => day.is_some_and(|day| touches(line, day, &reach.window)),
                }
            })
        };
        let days_done = every_page(pages_in(&self.root.join("days"))?, |file| {
            let Some(day) = file
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".md"))
                .filter(|day| is_day_name(day))
                .map(str::to_owned)
            else {
                return Ok(());
            };
            self.scrub(file, |line| carries(line, Some(&day), None))
        });
        let people_done = every_page(pages_in(&self.root.join("people"))?, |file| {
            let Some(who) = file
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".md"))
                .map(str::to_owned)
            else {
                return Ok(());
            };
            // A note is `- YYYY-MM-DD what` ([`Self::note_about`]); a routine or a line in no form has no day.
            self.scrub(file, |line| {
                let day = line
                    .strip_prefix("- ")
                    .and_then(|rest| rest.get(..10))
                    .filter(|day| is_day_name(day));
                carries(line, day, Some(&who))
            })
        });
        days_done.and(people_done)
    }

    /// `file` without each of its lines (`- ...`) that `goes`; removed when no line is left under its heading, or
    /// when it isn't text ([`read_or_remove`]).
    fn scrub(&self, file: &Path, goes: impl Fn(&str) -> bool) -> io::Result<()> {
        let Some(page) = read_or_remove(file)? else {
            return Ok(());
        };
        let kept: Vec<&str> = page
            .lines()
            .filter(|line| !line.starts_with("- ") || !goes(line))
            .collect();
        if kept.len() == page.lines().count() {
            return Ok(());
        }
        if kept.iter().any(|line| line.starts_with("- ")) {
            replace(file, format!("{}\n", kept.join("\n")).as_bytes())
        } else {
            remove_if_there(file)
        }
    }

    /// Remove every page: a forget of everything the lamp remembers.
    pub fn forget_all(&self) -> io::Result<()> {
        let marked = self.mark_forgot();
        let done = self.forget_all_now();
        self.all_changed();
        done.and(marked)
    }

    fn forget_all_now(&self) -> io::Result<()> {
        // A person's page being rewritten ([`Self::set_routines`]) is never put back over the
        // forget with the notes it read (Reviewer 1 on #12584).
        let mut people = self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *people = people.wrapping_add(1);
        self.forgot_ms.store(now_unix_ms(), Ordering::Relaxed);
        self.forget_list_now()?;
        remove_files(&self.root.join("days"))?;
        remove_files(&self.root.join("people"))?;
        remove_files(&self.root.join(MOMENTS))?;
        for file in ["place.md", "self.md", SET_UP_FILE] {
            match fs::remove_file(self.root.join(file)) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

/// `text` with the owner's name as "the person", wherever the whole name or
/// one of its parts of two or more letters stands as a whole word: as typed,
/// with its first letter capital, and in capitals when longer than two
/// letters (so "AN", which may be the article, stays). The longest forms go
/// first, so a whole name becomes one "the person".
pub fn without(text: &str, name: &str) -> String {
    let mut words: Vec<&str> = vec![name.trim()];
    words.extend(
        name.split_whitespace()
            .filter(|part| part.chars().count() >= 2),
    );
    let mut forms: Vec<String> = Vec::new();
    for word in words.into_iter().filter(|word| !word.is_empty()) {
        let mut chars = word.chars();
        let capital: String = chars
            .next()
            .map(|first| first.to_uppercase().chain(chars).collect())
            .unwrap_or_default();
        let mut each = vec![word.to_owned(), capital];
        if word.chars().count() > 2 {
            each.push(word.to_uppercase());
        }
        for form in each {
            if !form.is_empty() && !forms.contains(&form) {
                forms.push(form);
            }
        }
    }
    forms.sort_by_key(|form| std::cmp::Reverse(form.chars().count()));
    let mut out = text.to_owned();
    for form in &forms {
        let mut done = String::new();
        let mut rest = out.as_str();
        while let Some(at) = rest.find(form.as_str()) {
            let before = rest[..at].chars().next_back();
            let after = rest[at + form.len()..].chars().next();
            let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
            done.push_str(&rest[..at]);
            if word(before) || word(after) {
                done.push_str(form);
            } else {
                done.push_str("the person");
            }
            rest = &rest[at + form.len()..];
        }
        done.push_str(rest);
        out = done;
    }
    out
}

/// `file`, if it is there.
fn remove_if_there(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// `text` with its control and direction characters gone, whole.
fn one_line_whole(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() && !turns(*c))
        .collect()
}

/// `bytes` as the whole of `file`: written beside it, then renamed over it,
/// so a reader sees the old or the new whole.
fn replace(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let new = file.with_file_name(format!(".{name}.new"));
    match fs::remove_file(&new) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut out = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(&new)?;
    out.write_all(bytes)?;
    out.sync_data()?;
    fs::rename(&new, file)
}

/// A mark that isn't `last`, on the disk in `root`.
fn new_mark(root: &Path, last: &str) -> io::Result<String> {
    let mut at = forgets_from();
    let mut mark = format!("{at:x}");
    if mark == last {
        at = at.wrapping_add(1);
        mark = format!("{at:x}");
    }
    replace(&root.join(FORGOT_FILE), mark.as_bytes())?;
    // Its name too, so a power loss never brings the last one back.
    fs::File::open(root)?.sync_all()?;
    Ok(mark)
}

fn is_mark(text: &str) -> bool {
    !text.is_empty() && text.len() <= 16 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Each of `pages` through `each`, every one tried however an earlier one failed: a forget never stops at one
/// page. The first error is told after the last page.
fn every_page(
    pages: impl IntoIterator<Item = PathBuf>,
    mut each: impl FnMut(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let mut done = Ok(());
    for page in pages {
        let this = each(&page);
        done = done.and(this);
    }
    done
}

/// The paths in `dir`.
fn pages_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
    fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect()
}

/// [`read_page`] for a forget: a page that isn't text (half a letter a power cut left) can't be shown not to hold
/// what went, so it is removed, and None. Any other error is an error.
fn read_or_remove(file: &Path) -> io::Result<Option<String>> {
    match read_page(file) {
        Ok(text) => Ok(Some(text)),
        Err(error)
            if error.kind() == io::ErrorKind::InvalidData
                && fs::symlink_metadata(file).is_ok_and(|metadata| metadata.is_file()) =>
        {
            remove_if_there(file).map(|()| None)
        }
        Err(error) => Err(error),
    }
}

fn remove_files(dir: &Path) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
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

/// The days a forgotten record's time reaches ([`Pages::forget_records`]): from the first a note of it may be
/// on to the last, its own and the next (a person's note of a short number), and for a record with neither a
/// word nor a number each day's first and last minute of its time.
struct Reach {
    from: String,
    to: String,
    own: String,
    next: String,
    window: Vec<(String, u16, u16)>,
}

/// Whether a line of `day`'s page, as [`timed`] writes it, says a time that touches `window` (each day and its
/// first and last minute there); a line with no time in that form, on a day of it, may be of any time, and does.
fn touches(line: &str, day: &str, window: &[(String, u16, u16)]) -> bool {
    let Some(&(_, first, last)) = window.iter().find(|(known, ..)| known == day) else {
        return false;
    };
    match line.strip_prefix("- ").and_then(span) {
        // A clock put back between its first time and its last ("- 01:50 to 01:10"): to the day's end.
        Some((since, until, _)) => {
            let until = if until < since { 23 * 60 + 59 } else { until };
            until >= first && since <= last
        }
        None => true,
    }
}

/// A day's page line past its `- `, as [`timed`] writes it: the minute it says, until when, and what.
fn span(rest: &str) -> Option<(u16, u16, &str)> {
    let minute = |hh_mm: &str| {
        let (hours, minutes) = hh_mm.split_once(':')?;
        Some(hours.parse::<u16>().ok()? * 60 + minutes.parse::<u16>().ok()?)
    };
    let since = minute(rest.get(.."HH:MM".len())?)?;
    let mut rest = &rest["HH:MM".len()..];
    let mut until = since;
    if let Some(end) = rest
        .strip_prefix(" to ")
        .and_then(|after| after.get(.."HH:MM".len()))
        .and_then(minute)
    {
        until = end;
        rest = &rest[" to HH:MM".len()..];
    }
    if let Some((_, what)) = rest
        .strip_prefix(", ")
        .and_then(|after| after.split_once(" times: "))
        .filter(|(times, _)| times.parse::<u64>().is_ok())
    {
        return Some((since, until, what));
    }
    Some((since, until, rest.strip_prefix(' ').unwrap_or(rest)))
}

/// What a page's line says, past its `- ` and its day (`- YYYY-MM-DD`, a person's note) or time (a day's).
fn said(line: &str) -> &str {
    let Some(rest) = line.strip_prefix("- ") else {
        return line;
    };
    if rest.get(..10).is_some_and(is_day_name) {
        return rest[10..].trim_start();
    }
    span(rest).map_or(rest, |(_, _, what)| what)
}

/// A line of a day's page: `text` at `since`, or `times` times from then to `until`.
fn timed(since: &str, until: &str, times: u64, text: &str) -> String {
    match times {
        1 => format!("- {since} {text}\n"),
        _ if since == until => format!("- {since}, {times} times: {text}\n"),
        _ => format!("- {since} to {until}, {times} times: {text}\n"),
    }
}

/// When the last line of a day's `page` says `text`, as [`timed`] writes it: the page before that
/// line, since when it says so, and how often it did.
fn last_says<'a>(page: &'a str, text: &str) -> Option<(&'a str, &'a str, u64)> {
    let start = page.strip_suffix('\n')?.rfind('\n').map_or(0, |at| at + 1);
    let (before, line) = page.split_at(start);
    let (since, rest) = line.strip_prefix("- ")?.split_at_checked("HH:MM".len())?;
    let times = match rest.strip_suffix(&format!(" times: {text}\n")) {
        Some(when) => when.rsplit_once(", ")?.1.parse().ok()?,
        None => 1,
    };
    let until = rest
        .strip_prefix(" to ")
        .and_then(|rest| rest.get(.."HH:MM".len()))
        .filter(|_| times > 1)
        .unwrap_or(since);
    (timed(since, until, times, text) == line).then_some((before, since, times))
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

/// `page` with its [`routines::HEADING`] section (the heading and the routine lines right under
/// it) replaced by `lines` (none: the section goes), placed right under the page's title line, and
/// every other line kept in its order.
pub fn with_routines(page: &str, lines: &[String]) -> String {
    let mut kept = Vec::new();
    let mut inside = false;
    for line in page.lines() {
        if line.trim_end() == routines::HEADING {
            inside = true;
            continue;
        }
        // The section is its heading and the routine lines right under it: the first other line,
        // a note, a blank or a heading, ends it, so no note is ever taken for part of it.
        if inside && routines::Routine::parse(line).is_none() {
            inside = false;
        }
        if !inside {
            kept.push(line);
        }
    }
    // The old section's blank line after it, if any, went with it; one blank line is kept.
    let (title, rest) = match kept.split_first() {
        Some((first, rest)) if first.starts_with("# ") => (Some(*first), rest),
        _ => (None, &kept[..]),
    };
    let rest: Vec<&str> = rest
        .iter()
        .copied()
        .skip_while(|line| line.trim().is_empty())
        .collect();
    let mut out = String::new();
    if let Some(title) = title {
        out.push_str(title);
        out.push_str("\n\n");
    }
    if !lines.is_empty() {
        out.push_str(routines::HEADING);
        out.push('\n');
        for line in lines {
            out.push_str(line);
            out.push('\n');
        }
        out.push('\n');
    }
    for line in rest {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// The wall clock, in milliseconds since 1970: the pages' days are the
/// lamp's own, never a scene's.
/// Where the forgets are counted from in this process: its start, so a count read before a
/// restart never matches one after it.
fn forgets_from() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos() as u64)
}

pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Say on `memory/pages` (contract 0.115) how often each page was written, on a change and each
/// second, until `stop`: a reader asks `memory/page` again when a count moved, never on a clock.
pub fn tell(
    bus: &Bus,
    pages: Arc<Pages>,
    stop: Arc<AtomicBool>,
    log: fn(&str),
) -> io::Result<thread::JoinHandle<()>> {
    let mut out = bus.publisher_declared(MemoryPages::TOPIC, &MemoryPages::declaration(), NAME)?;
    thread::Builder::new()
        .name("memory-counts".to_owned())
        .spawn(move || {
            let snapshot = || {
                let _guard = pages
                    .publishing
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                (pages.counts(), pages.forgot())
            };
            let (counts, forgot) = snapshot();
            let mut said = MemoryPages {
                run: format!("{:x}", forgets_from()),
                pages: counts,
                forgot,
                at_us: pai_ipc::monotonic_us(),
            };
            let mut day = pages.local.day(now_unix_ms());
            let mut failed = false;
            while !stop.load(Ordering::Relaxed) {
                match out.publish_json(pai_ipc::monotonic_us(), &said) {
                    Ok(_) => failed = false,
                    Err(_) if !failed => {
                        failed = true;
                        log("a changed page could not be told on the bus (memory/pages)");
                    }
                    Err(_) => {}
                }
                let now = pages.counts_after(&said.pages, MemoryPages::EVERY);
                if now != said.pages || pages.forgot() != said.forgot {
                    (said.pages, said.forgot) = snapshot();
                    said.at_us = pai_ipc::monotonic_us();
                }
                let today = pages.local.day(now_unix_ms());
                if today != day {
                    day = today;
                    pages.day_turned();
                }
            }
        })
}

/// One person's learned list, as its page has it: how far the talk was read for it, and each entry with its number, the
/// newest exchange that it can have anything of.
struct LearnedList {
    through: u64,
    entries: Vec<(String, u64)>,
}

impl LearnedList {
    /// What stands in the page's comment, and its text.
    fn parted(page: &str) -> (&str, &str) {
        let parted = page.split_once('\n').and_then(|(comment, text)| {
            let comment = comment.strip_prefix("<!-- learned-through: ")?;
            Some((comment.strip_suffix(" -->")?, text))
        });
        parted.unwrap_or(("", page))
    }

    /// An entry without a number, from before there were any, can be of whatever was said.
    fn of(page: &str) -> Self {
        let (comment, text) = Self::parted(page);
        let (through, numbers) = comment.split_once("; entries:").unwrap_or((comment, ""));
        let mut numbers = numbers
            .split_whitespace()
            .map(|number| number.parse::<u64>());
        let entries = text.lines().filter_map(|line| line.strip_prefix("- "));
        Self {
            through: through.parse::<u64>().unwrap_or_default(),
            entries: entries
                .map(|entry| {
                    let number = numbers.next().and_then(Result::ok);
                    (entry.to_owned(), number.unwrap_or(u64::MAX))
                })
                .collect(),
        }
    }

    fn page(&self) -> String {
        let numbers: String = (self.entries.iter())
            .map(|(_, number)| format!(" {number}"))
            .collect();
        let text = learned_text(self.entries.iter().map(|(entry, _)| entry));
        format!(
            "<!-- learned-through: {}; entries:{numbers} -->\n{text}",
            self.through
        )
    }
}

/// The list as whoever asks for the page reads it.
fn learned_text<'a>(entries: impl Iterator<Item = &'a String>) -> String {
    let lines: String = entries.map(|entry| format!("- {entry}\n")).collect();
    if lines.is_empty() {
        lines
    } else {
        format!("# What the lamp has learned\n\n{lines}")
    }
}

#[cfg(test)]
mod tests;
