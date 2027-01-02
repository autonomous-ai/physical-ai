//! What the lamp saw today, in words (the PM's 23:49 on #12464, point 5): each full description
//! of a picture, with its time and what the lamp felt, kept on the lamp's disk for one day and
//! then let go. The last few minutes stay in front of the stream ([`SeenDay::recent`]); the rest
//! of the day is looked up ("where did I put my keys?", [`SeenDay::look_up`]).
//!
//! The pictures themselves are never here. The words are about people, so they stay in one file
//! only root reads and are never logged. With memory's private scope only matching descriptions
//! go ([`SeenDay::forget_about`]). A full or missed forget takes the day ([`SeenDay::forget`]).
use pai_msgs::FeltKind;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// How long a description is kept.
pub const KEEPS_MS: u64 = 24 * 60 * 60 * 1000;
/// The longest description, in bytes; a longer one is cut at a character.
pub const MOST_BYTES: usize = 4096;
/// The most the day's descriptions take, in bytes of words: the oldest go first.
pub const MOST_DAY_BYTES: usize = 4 * 1024 * 1024;
/// How often the file is written afresh without what has been let go.
const TIDY_EVERY_MS: u64 = 10 * 60 * 1000;
const FILE: &str = "seen.jsonl";
/// Beside it, memory's mark of the last forget this day has been let go for (`memory/pages`'
/// `forgot`, contract 0.115).
const FORGOT: &str = "forgot";
/// And what the thinking waits for ([`crate::waits`]): the words of its hours may be about people, so it goes with every forget too.
const WAITS: &str = "waits.json";

/// What the lamp's newest step said it felt, as a description keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Felt {
    Calm,
    /// The step named no feeling this build knows.
    Unknown,
    #[serde(untagged)]
    Kind(FeltKind),
}

impl Felt {
    /// From what a step went out with (`felt`), and its mood answer: with none and nothing new to feel it
    /// was calm.
    pub fn of(felt: Option<FeltKind>, answer: &str) -> Self {
        match felt {
            Some(kind) => Self::Kind(kind),
            None if crate::feeling::known(answer) => Self::Calm,
            None => Self::Unknown,
        }
    }
}

/// One description.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    /// When its picture was taken, on the wall clock.
    pub at_ms: u64,
    /// When the newest picture that showed nothing else was taken (contract 0.123): `at_ms` until
    /// one has. How old the description is, is told from this.
    #[serde(default)]
    pub until_ms: u64,
    /// What the lamp felt then; absent when no step had yet said.
    pub felt: Option<Felt>,
    pub text: String,
}

/// A line of the file that only moves a description's `until_ms`, so the words aren't written again
/// for each picture that shows the same.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Still {
    at_ms: u64,
    until_ms: u64,
}

/// Its size only: the words are never printed.
impl std::fmt::Debug for Seen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Seen({} bytes at {})", self.text.len(), self.at_ms)
    }
}

/// The day's descriptions, oldest first, in memory and in its file.
pub struct SeenDay {
    path: PathBuf,
    day: VecDeque<Seen>,
    bytes: usize,
    tidied_ms: u64,
    /// The `at_ms` of the one last written: the latest by the clock is another when the clock was
    /// set back, or was behind after a start.
    written: Option<u64>,
    /// Whether the file holds something the day no longer does.
    stale: bool,
    /// What [`FORGOT`] holds.
    forgot: Option<String>,
}

impl SeenDay {
    /// The day kept in `dir`, which is made if it isn't there. A line cut by a power loss is
    /// left out.
    pub fn open(dir: &Path, now_ms: u64) -> io::Result<Self> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        let path = dir.join(FILE);
        let kept = match fs::read(&path) {
            Ok(kept) => kept,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        let mut day: Vec<Seen> = Vec::new();
        for line in kept.split(|byte| *byte == b'\n') {
            if let Ok(still) = serde_json::from_slice::<Still>(line) {
                if let Some(seen) = day.iter_mut().rev().find(|seen| seen.at_ms == still.at_ms) {
                    seen.until_ms = seen.until_ms.max(still.until_ms);
                }
            } else if let Ok(mut seen) = serde_json::from_slice::<Seen>(line) {
                seen.until_ms = seen.until_ms.max(seen.at_ms);
                day.push(seen);
            }
        }
        day.sort_by_key(|seen| seen.at_ms);
        let mut this = Self {
            path,
            bytes: day.iter().map(|seen| seen.text.len()).sum(),
            day: day.into(),
            tidied_ms: now_ms,
            written: None,
            stale: false,
            forgot: fs::read_to_string(dir.join(FORGOT)).ok(),
        };
        this.let_go(now_ms);
        // Written afresh at each start, so a cut last line never joins the next one.
        this.write_all()?;
        Ok(this)
    }

    /// Keeps a description. An empty one is not kept: false. Nor is one in the same words as the
    /// last written, which is still so then.
    pub fn add(&mut self, at_ms: u64, felt: Option<Felt>, text: &str) -> io::Result<bool> {
        let text = cut(text.trim());
        if text.is_empty() {
            return Ok(false);
        }
        if self.last_written().is_some_and(|last| last.text == text) {
            return self
                .still(self.written.unwrap_or(at_ms), at_ms)
                .map(|()| false);
        }
        let seen = Seen {
            at_ms,
            until_ms: at_ms,
            felt,
            text: text.to_owned(),
        };
        let line = line_of(&seen)?;
        self.bytes += seen.text.len();
        // A description written beside the thought may end after a later picture's.
        let at = self.day.partition_point(|kept| kept.at_ms <= at_ms);
        self.day.insert(at, seen);
        self.written = Some(at_ms);
        private(OpenOptions::new().append(true), &self.path)?.write_all(&line)?;
        Ok(true)
    }

    fn last_written(&mut self) -> Option<&mut Seen> {
        let at_ms = self.written?;
        self.day.iter_mut().rev().find(|seen| seen.at_ms == at_ms)
    }

    /// The picture taken at `at_ms` shows nothing else than the one taken at `of_ms`, whose description
    /// this is: written for it, or still so when it was taken.
    pub fn still(&mut self, of_ms: u64, at_ms: u64) -> io::Result<()> {
        let of = |seen: &&mut Seen| (seen.at_ms..=seen.until_ms).contains(&of_ms);
        let Some(last) = (self.day.iter_mut().rev().find(of)).filter(|last| last.until_ms < at_ms)
        else {
            return Ok(());
        };
        last.until_ms = at_ms;
        let still = Still {
            at_ms: last.at_ms,
            until_ms: at_ms,
        };
        // The file's next tidying puts it into the description's own line.
        self.stale = true;
        private(OpenOptions::new().append(true), &self.path)?.write_all(&line_of(&still)?)
    }

    /// Lets go what was last seen so over a day before `now_ms`; call it often. The file follows within
    /// ten minutes.
    pub fn tick(&mut self, now_ms: u64) -> io::Result<()> {
        self.let_go(now_ms);
        // A clock set back must not hold the file's turn off.
        if self.stale && now_ms.abs_diff(self.tidied_ms) >= TIDY_EVERY_MS {
            // Before the write: a full disk is tried again in ten minutes, not at each look.
            self.tidied_ms = now_ms;
            self.write_all()?;
        }
        Ok(())
    }

    /// The descriptions still so in the last `within_ms`, oldest first: a desk that has looked the
    /// same for an hour is among them.
    pub fn recent(&self, now_ms: u64, within_ms: u64) -> impl Iterator<Item = &Seen> {
        let from = now_ms.saturating_sub(within_ms);
        self.day.iter().filter(move |seen| seen.until_ms >= from)
    }

    /// The descriptions that say most of `about`, at most `most`, the best first and of two as
    /// good the newer: a word few of them hold counts for more, so no list of words is needed.
    pub fn look_up(&self, about: &str, most: usize) -> Vec<&Seen> {
        let mut asked: Vec<String> = words(about).collect();
        asked.sort();
        asked.dedup();
        let held: Vec<Vec<bool>> = self
            .day
            .iter()
            .map(|seen| {
                let said: Vec<String> = words(&seen.text).collect();
                asked
                    .iter()
                    .map(|word| said.iter().any(|said| same(word, said)))
                    .collect()
            })
            .collect();
        let worth: Vec<f64> = (0..asked.len())
            .map(|word| {
                let holding = held.iter().filter(|held| held[word]).count();
                ((1 + held.len()) as f64 / (1 + holding) as f64).ln() + 0.01
            })
            .collect();
        let mut found: Vec<(f64, &Seen)> = held
            .iter()
            .zip(&self.day)
            .filter(|(held, _)| held.contains(&true))
            .map(|(held, seen)| {
                let score = held
                    .iter()
                    .zip(&worth)
                    .filter_map(|(held, worth)| held.then_some(worth))
                    .sum();
                (score, seen)
            })
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.at_ms.cmp(&a.1.at_ms)));
        found.into_iter().take(most).map(|(_, seen)| seen).collect()
    }

    /// The whole day, oldest first, for `pai-learn` to go through before it is let go.
    pub fn all(&self) -> impl Iterator<Item = &Seen> {
        self.day.iter()
    }

    /// What the thinking waited for when it was last written down, if nothing was forgotten since and it is of this day.
    pub fn waited_for(&self, now_ms: u64) -> Option<serde_json::Value> {
        let kept = fs::read(self.path.with_file_name(WAITS)).ok()?;
        let kept: serde_json::Value = serde_json::from_slice(&kept).ok()?;
        let of_today = now_ms.saturating_sub(kept["at_ms"].as_u64()?) < KEEPS_MS;
        of_today.then_some(kept)
    }

    /// Writes it down for a new start of the program; nothing takes it away.
    pub fn waits_for(&self, waits: Option<&serde_json::Value>) -> io::Result<()> {
        let path = self.path.with_file_name(WAITS);
        match waits {
            Some(waits) => write_whole(&path, waits.to_string().as_bytes()),
            None => match fs::remove_file(path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            },
        }
    }

    /// Only a continuous change is safe to apply selectively. Rewrite the
    /// descriptions before their mark. A failed rewrite must not leave the
    /// previous file usable as the new day.
    pub fn forget_about(
        &mut self,
        change: &pai_msgs::thought_forget::ForgetChange,
    ) -> io::Result<()> {
        if self.missed(&change.before) {
            self.forget()?;
        } else {
            self.waits_for(None)?;
            self.written = None;
            self.day.retain(|seen| !change.matches(&seen.text));
            self.bytes = self.day.iter().map(|s| s.text.len()).sum();
            self.write_all().or_else(|_| self.forget())?;
        }
        self.forgotten(&change.after)
    }

    /// Something was forgotten: every description goes, from the disk too, at once.
    pub fn forget(&mut self) -> io::Result<()> {
        self.waits_for(None)?;
        self.day.clear();
        self.written = None;
        self.bytes = 0;
        // A disk too full to write the empty file afresh still lets the old one go.
        self.write_all().or_else(|_| fs::remove_file(&self.path))
    }

    /// Whether something was forgotten that this day hasn't been let go for, by memory's `mark` of
    /// its last forget. Without a mark of its own the day can't tell, so it was.
    pub fn missed(&self, mark: &str) -> bool {
        self.forgot.as_deref() != Some(mark)
    }

    /// The day has been let go for the forget `mark` stands for. Only after [`Self::forget`]: a
    /// stop between the two lets the day go once more, never keeps it.
    pub fn forgotten(&mut self, mark: &str) -> io::Result<()> {
        write_whole(&self.path.with_file_name(FORGOT), mark.as_bytes())?;
        self.forgot = Some(mark.to_owned());
        Ok(())
    }

    fn let_go(&mut self, now_ms: u64) {
        let before = self.day.len();
        self.day
            .retain(|seen| now_ms.saturating_sub(seen.until_ms) < KEEPS_MS);
        self.bytes = self.day.iter().map(|seen| seen.text.len()).sum();
        while self.bytes > MOST_DAY_BYTES
            && let Some(gone) = self.day.pop_front()
        {
            self.bytes -= gone.text.len();
        }
        self.stale |= self.day.len() < before;
    }

    /// The file afresh, whole or not at all.
    fn write_all(&mut self) -> io::Result<()> {
        let mut text = Vec::new();
        for seen in &self.day {
            text.extend(line_of(seen)?);
        }
        write_whole(&self.path, &text)?;
        self.stale = false;
        Ok(())
    }
}

/// `path` holding `bytes`, whole or not at all.
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let new = path.with_extension("new");
    let mut file = private(OpenOptions::new().write(true).truncate(true), &new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&new, path)
}

/// `path` opened as `options` say, made for root alone if it isn't there.
fn private(options: &mut OpenOptions, path: &Path) -> io::Result<File> {
    options.create(true).mode(0o600).open(path)
}

fn line_of(line: &impl Serialize) -> io::Result<Vec<u8>> {
    let mut line = serde_json::to_vec(line)?;
    line.push(b'\n');
    Ok(line)
}

fn cut(text: &str) -> &str {
    let mut end = text.len().min(MOST_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].trim_end()
}

fn words(text: &str) -> impl Iterator<Item = String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
}

/// The same word, or one the other's beginning, of three letters or more: "key" and "keys".
fn same(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    short == long || (short.chars().count() >= 3 && long.starts_with(short))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const NOON: u64 = 1_798_000_000_000;
    const MINUTE: u64 = 60_000;

    fn texts<'a>(seen: impl IntoIterator<Item = &'a Seen>) -> Vec<&'a str> {
        seen.into_iter().map(|seen| seen.text.as_str()).collect()
    }

    /// Kept across a restart with its time and feeling, a line cut by a power loss left out and
    /// the next one whole after it, in a file only its owner reads.
    #[test]
    fn a_day_is_kept_across_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().join("thought");
        let mut day = SeenDay::open(&dir, NOON).unwrap();
        assert!(
            day.add(NOON, Some(Felt::Kind(FeltKind::Happy)), " he holds a cake ")
                .unwrap()
        );
        assert!(
            !day.add(NOON + 1, None, "he holds a cake").unwrap(),
            "the same scene"
        );
        assert!(!day.add(NOON + 2, None, "  ").unwrap());
        let path = dir.join(FILE);
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        private(OpenOptions::new().append(true), &path)
            .unwrap()
            .write_all(b"{\"at_ms\":17980")
            .unwrap();
        let mut day = SeenDay::open(&dir, NOON + MINUTE).unwrap();
        assert!(day.add(NOON + MINUTE, None, "he left").unwrap());
        let day = SeenDay::open(&dir, NOON + MINUTE).unwrap();
        assert_eq!(texts(day.all()), ["he holds a cake", "he left"]);
        assert_eq!(
            day.all().next().unwrap().felt,
            Some(Felt::Kind(FeltKind::Happy))
        );
        assert!(!format!("{:?}", day.all().next().unwrap()).contains("cake"));
    }

    /// A scene that stays says until when it was seen so, in the file too and after a restart; and
    /// its day runs from then.
    #[test]
    fn a_scene_that_stays_says_until_when() {
        let dir = tempfile::tempdir().unwrap();
        let mut day = SeenDay::open(dir.path(), NOON).unwrap();
        day.add(NOON, Some(Felt::Calm), "an empty desk").unwrap();
        day.still(NOON, NOON + MINUTE).unwrap();
        day.still(NOON, NOON + 2 * MINUTE).unwrap();
        let path = dir.path().join(FILE);
        let on_disk = fs::read_to_string(&path).unwrap();
        assert_eq!(on_disk.matches("an empty desk").count(), 1);
        assert!(on_disk.contains("\"felt\":\"calm\""), "{on_disk}");
        let mut day = SeenDay::open(dir.path(), NOON + 3 * MINUTE).unwrap();
        let seen = day.all().next().unwrap();
        assert_eq!((seen.at_ms, seen.until_ms), (NOON, NOON + 2 * MINUTE));
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 1);
        day.tick(NOON + KEEPS_MS + MINUTE).unwrap();
        assert_eq!(day.all().count(), 1);
        day.tick(NOON + KEEPS_MS + 2 * MINUTE).unwrap();
        assert_eq!(day.all().count(), 0);
    }

    /// The clock was set back: a description from later than now stays in the day, and the same
    /// words are still kept once.
    #[test]
    fn a_clock_set_back_keeps_no_words_twice() {
        let dir = tempfile::tempdir().unwrap();
        let mut day = SeenDay::open(dir.path(), NOON).unwrap();
        day.add(NOON + 60 * MINUTE, None, "he waves").unwrap();
        for n in 0..8 {
            day.add(NOON + n * MINUTE, None, "a man types").unwrap();
        }
        assert_eq!(texts(day.all()), ["a man types", "he waves"]);
        assert_eq!(day.all().next().unwrap().until_ms, NOON + 7 * MINUTE);
    }

    /// An older build's line, with no `until_ms`, was seen at its own time; a feeling is one of
    /// the known ones, calm, or not known.
    #[test]
    fn an_older_line_is_read_and_a_feeling_is_told_apart() {
        let dir = tempfile::tempdir().unwrap();
        let old = format!("{{\"at_ms\":{NOON},\"felt\":null,\"text\":\"a mug\"}}\n");
        fs::write(dir.path().join(FILE), old).unwrap();
        let day = SeenDay::open(dir.path(), NOON + MINUTE).unwrap();
        let seen = day.all().next().unwrap();
        assert_eq!((seen.until_ms, seen.felt), (NOON, None));
        let sad = Some(FeltKind::Sad);
        for (held, answer, felt, line) in [
            (None, "Calm", Felt::Calm, "\"calm\""),
            (sad, "sad", Felt::Kind(FeltKind::Sad), "\"sad\""),
            (sad, "still", Felt::Kind(FeltKind::Sad), "\"sad\""),
            (None, "still", Felt::Calm, "\"calm\""),
            (None, "wistful, a little", Felt::Unknown, "\"unknown\""),
        ] {
            assert_eq!(Felt::of(held, answer), felt);
            assert_eq!(serde_json::to_string(&felt).unwrap(), line);
            assert_eq!(serde_json::from_str::<Felt>(line).unwrap(), felt);
        }
    }

    /// Gone a day after its picture, from the disk too, and a day too big lets its oldest go.
    #[test]
    fn a_description_goes_after_a_day() {
        let dir = tempfile::tempdir().unwrap();
        let mut day = SeenDay::open(dir.path(), NOON).unwrap();
        day.add(NOON, None, "a red mug").unwrap();
        day.add(NOON + MINUTE, None, "a blue book").unwrap();
        day.tick(NOON + KEEPS_MS - 1).unwrap();
        assert_eq!(day.all().count(), 2);
        day.tick(NOON + KEEPS_MS).unwrap();
        assert_eq!(texts(day.all()), ["a blue book"]);
        let on_disk = fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(!on_disk.contains("mug") && on_disk.contains("book"));

        let long = "é".repeat(MOST_BYTES);
        for n in 0..=(MOST_DAY_BYTES / MOST_BYTES) as u64 + 1 {
            let at = NOON + KEEPS_MS + n;
            day.add(at, None, &format!("{n} {long}")).unwrap();
        }
        assert!(day.all().all(|seen| seen.text.len() <= MOST_BYTES));
        day.tick(NOON + KEEPS_MS + MINUTE).unwrap();
        let bytes: usize = day.all().map(|seen| seen.text.len()).sum();
        assert!(bytes <= MOST_DAY_BYTES && bytes > MOST_DAY_BYTES / 2);
        assert!(
            !texts(day.all()).contains(&"a blue book"),
            "the oldest first"
        );
    }

    /// A description that ends after a later picture's still takes its place in time.
    #[test]
    fn the_last_minutes_come_in_the_order_seen() {
        let dir = tempfile::tempdir().unwrap();
        let mut day = SeenDay::open(dir.path(), NOON).unwrap();
        day.add(NOON, None, "an empty desk").unwrap();
        day.add(NOON + 9 * MINUTE, None, "he waves").unwrap();
        day.add(NOON + 8 * MINUTE, None, "he sits down").unwrap();
        let recent = day.recent(NOON + 10 * MINUTE, 5 * MINUTE);
        assert_eq!(texts(recent), ["he sits down", "he waves"]);
        // A desk that has looked the same for an hour is as recent as its newest picture.
        day.add(NOON + 20 * MINUTE, None, "the desk again").unwrap();
        day.still(NOON + 20 * MINUTE, NOON + 80 * MINUTE).unwrap();
        let recent = day.recent(NOON + 81 * MINUTE, 5 * MINUTE);
        assert_eq!(texts(recent), ["the desk again"]);
        // Of two places, the one it looked at is still so, not the one last written.
        day.add(NOON + 90 * MINUTE, None, "the door").unwrap();
        day.still(NOON + 20 * MINUTE, NOON + 99 * MINUTE).unwrap();
        let recent = day.recent(NOON + 100 * MINUTE, 5 * MINUTE);
        assert_eq!(texts(recent), ["the desk again"]);
    }

    /// "Where did I put my keys?": the ones that hold the rare word first, the newest of them
    /// on top; what holds none of the words isn't given.
    #[test]
    fn the_day_is_looked_up_by_what_is_asked() {
        let dir = tempfile::tempdir().unwrap();
        let mut day = SeenDay::open(dir.path(), NOON).unwrap();
        for (minute, text) in [
            (0, "a man puts a bunch of keys in the drawer"),
            (1, "a man types, my mug beside the screen"),
            (2, "one key by the red mug"),
            (3, "a man types"),
            (4, "Anh ấy để chìa khóa trên bàn"),
        ] {
            day.add(NOON + minute * MINUTE, None, text).unwrap();
        }
        let found = texts(day.look_up("Where did I put my keys?", 2));
        assert_eq!(found[0], "a man puts a bunch of keys in the drawer");
        assert_eq!(found.len(), 2);
        assert_eq!(
            texts(day.look_up("keys", 5)),
            [
                "one key by the red mug",
                "a man puts a bunch of keys in the drawer"
            ]
        );
        assert_eq!(
            texts(day.look_up("chìa khóa", 5)),
            ["Anh ấy để chìa khóa trên bàn"]
        );
        assert!(day.look_up("umbrella", 5).is_empty());
        assert!(day.look_up("", 5).is_empty());
    }

    #[test]
    fn a_scoped_forget_survives_restart_and_a_mark_gap_takes_the_day() {
        let dir = tempfile::tempdir().unwrap();
        let mut day = SeenDay::open(dir.path(), NOON).unwrap();
        day.forgotten("a").unwrap();
        day.add(NOON, None, "two red mugs").unwrap();
        day.add(NOON + 1, None, "the keys on the table").unwrap();
        day.add(NOON + 2, None, "a blue mug").unwrap();
        let mut change = pai_msgs::thought_forget::ForgetChange {
            before: "a".into(),
            after: "b".into(),
            about: vec![vec!["red".into(), "mug".into()]],
        };
        day.forget_about(&change).unwrap();
        drop(day);
        let mut day = SeenDay::open(dir.path(), NOON + 3).unwrap();
        assert_eq!(texts(day.all()), ["the keys on the table", "a blue mug"]);
        assert!(!day.missed("b"));
        change.before = "c".into();
        change.after = "d".into();
        day.forget_about(&change).unwrap();
        let day = SeenDay::open(dir.path(), NOON + 4).unwrap();
        assert_eq!(day.all().count(), 0);
        assert!(!day.missed("d"));
    }

    /// A forget the program was down for: memory's mark is another one than the day was last let go
    /// for. The same mark after a restart is no forget, and a day with no mark can't tell.
    #[test]
    fn a_forget_it_was_down_for_is_seen_by_the_mark() {
        let dir = tempfile::tempdir().unwrap();
        let mut day = SeenDay::open(dir.path(), NOON).unwrap();
        assert!(day.missed("17f"), "no mark yet");
        day.forget().unwrap();
        day.forgotten("17f").unwrap();
        day.add(NOON, None, "a letter on the desk").unwrap();
        assert!(!day.missed("17f"));
        let mut day = SeenDay::open(dir.path(), NOON + 1).unwrap();
        assert!(!day.missed("17f") && day.missed("180"));
        // Let go, and stopped before the mark was written: it's let go again, never kept.
        day.forget().unwrap();
        assert!(SeenDay::open(dir.path(), NOON + 2).unwrap().missed("180"));
        let mode = fs::metadata(dir.path().join(FORGOT)).unwrap().permissions();
        assert_eq!(mode.mode() & 0o777, 0o600);
    }

    /// What it waits for lies beside the day over a new start, and goes with every forget, with one thing forgotten as well.
    #[test]
    fn what_it_waits_for_goes_with_a_forget() {
        let dir = tempfile::tempdir().unwrap();
        let mut day = SeenDay::open(dir.path(), NOON).unwrap();
        let waits =
            serde_json::json!({"at_ms": NOON, "hours": [[NOON, 900, "whether they are back"]]});
        let file = dir.path().join(WAITS);
        for scoped in [false, true] {
            day.waits_for(Some(&waits)).unwrap();
            let again = SeenDay::open(dir.path(), NOON).unwrap();
            assert_eq!(again.waited_for(NOON + MINUTE), Some(waits.clone()));
            assert_eq!(again.waited_for(NOON + KEEPS_MS), None);
            match scoped {
                true => day
                    .forget_about(&pai_msgs::thought_forget::ForgetChange {
                        before: "a".into(),
                        after: "b".into(),
                        about: vec![vec!["red".into(), "mug".into()]],
                    })
                    .unwrap(),
                false => day.forget().unwrap(),
            }
            assert!(!file.exists() && day.waited_for(NOON).is_none(), "{scoped}");
        }
        day.waits_for(None).unwrap();
    }

    /// A forget leaves nothing, in memory or on the disk, and the day goes on after it.
    #[test]
    fn a_forget_takes_the_whole_day() {
        let dir = tempfile::tempdir().unwrap();
        let mut day = SeenDay::open(dir.path(), NOON).unwrap();
        day.add(NOON, None, "a letter on the desk").unwrap();
        day.forget().unwrap();
        assert_eq!(day.all().count(), 0);
        assert_eq!(fs::read(dir.path().join(FILE)).unwrap(), b"");
        assert!(day.add(NOON + 1, None, "a letter on the desk").unwrap());
        assert_eq!(
            SeenDay::open(dir.path(), NOON + 2).unwrap().all().count(),
            1
        );
    }
}
