//! What the lamp's old monitor kept (`pai-peek`, gone since 26 Dec 2026): the turns the lamp answered,
//! with their words, for whoever set it up to look back on. It promised to keep each for seven days. So
//! no more are written, each still goes at that age, and with the last one the file goes (the PM on
//! #12964).
//!
//! - **Whose** a turn is, nobody wrote down: "forget everything" of anybody takes them all
//!   ([`crate::forget_me`]).
//! - **Here and not in memory:** the folder is of the user `pai`, and `pai-memory` is another.
use serde::Deserialize;
use serde::de::IgnoredAny;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// On a lamp whose monitor was on as it went; on any other there is none.
pub const FILE: &str = "/var/lib/pai-peek/turns.jsonl";
/// What the monitor promised (#9211), and how often it looked.
const KEPT_MS: u64 = 7 * 24 * 60 * 60 * 1000;
const LOOKS: Duration = Duration::from_secs(60 * 60);

/// One look or one forget at a time: a look that had read what is forgotten would write it back.
static ALONE: Mutex<()> = Mutex::new(());

/// A kept turn, as far as its age goes: its steps, each with its time in milliseconds since 1970.
#[derive(Deserialize)]
struct Turn {
    steps: Vec<(u64, IgnoredAny)>,
}

/// The monitor's own second file, as it wrote the first again.
fn half(file: &Path) -> PathBuf {
    file.with_extension("jsonl.new")
}

fn remove(file: &Path) -> io::Result<bool> {
    match fs::remove_file(file) {
        Ok(()) => Ok(true),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(why) => Err(why),
    }
}

/// Every turn that is past its days at `now_ms` dropped, and one nobody can read, whose age nobody
/// can tell. When the next one is due; none when nothing is left, and the file is gone.
fn drop_old(file: &Path, now_ms: u64) -> io::Result<Option<u64>> {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let half = half(file);
    remove(&half)?;
    let kept = match File::open(file) {
        Ok(kept) => kept,
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(why) => return Err(why),
    };
    let mut stay = BufWriter::new(
        (OpenOptions::new().write(true).create_new(true))
            .mode(0o600)
            .open(&half)?,
    );
    let (mut next, mut dropped) = (None, false);
    for line in BufReader::new(kept).split(b'\n') {
        let line = line?;
        let turn = serde_json::from_slice::<Turn>(&line).ok();
        let began = turn.and_then(|turn| turn.steps.iter().map(|(at, _)| *at).min());
        match began.map(|began| began.saturating_add(KEPT_MS)) {
            Some(due) if due > now_ms => {
                stay.write_all(&line)?;
                stay.write_all(b"\n")?;
                next = Some(next.map_or(due, |next: u64| next.min(due)));
            }
            _ => dropped = true,
        }
    }
    let stay = stay.into_inner().map_err(io::IntoInnerError::into_error)?;
    if next.is_none() {
        remove(&half)?;
        remove(file)?;
    } else if dropped {
        stay.sync_all()?;
        fs::rename(&half, file)?;
    } else {
        remove(&half)?;
    }
    Ok(next)
}

/// All of them gone at once. Whether there were any.
pub fn forget(file: &Path) -> io::Result<bool> {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let half = remove(&half(file))?;
    Ok(remove(file)? || half)
}

/// Drops each turn in `file` as its days are over, on a thread of its own, until none is left.
pub fn keep_its_promise(file: &'static Path) -> io::Result<()> {
    if !file.try_exists()? {
        return Ok(());
    }
    let look = move || {
        let mut due = 0;
        loop {
            // None is written any more, so nothing is read before the next one is due.
            if let Some(now) = crate::clock::wall_ms().filter(|now| *now >= due) {
                match drop_old(file, now) {
                    Ok(Some(next)) => due = next,
                    Ok(None) => return,
                    Err(why) => eprintln!(
                        "pai-mind: what the old monitor kept can't be looked through: {}",
                        why.kind()
                    ),
                }
            }
            std::thread::sleep(LOOKS);
        }
    };
    let name = "mind-old-turns".into();
    std::thread::Builder::new().name(name).spawn(look).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = KEPT_MS / 7;

    /// A turn as the monitor wrote it, begun at `at`.
    fn turn(at: u64, words: &str) -> String {
        format!(
            r#"{{"request":4,"steps":[[{},{{"Said":"{words}"}}],[{at},"Began"]],"ended_at":null,"agent":null}}"#,
            at + 900
        ) + "\n"
    }

    fn kept(lines: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("turns.jsonl");
        fs::write(&file, lines).unwrap();
        (dir, file)
    }

    #[test]
    fn each_turn_goes_at_seven_days_and_the_file_with_the_last() {
        use std::os::unix::fs::PermissionsExt;
        let (old, new) = (turn(DAY, "old"), turn(3 * DAY, "new"));
        let (_dir, file) = kept(&format!("{old}half a li\n{new}"));
        fs::write(half(&file), "left over").unwrap();
        // Not a moment before: what can't be read is all that goes.
        assert_eq!(drop_old(&file, 8 * DAY - 1).unwrap(), Some(8 * DAY));
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            format!("{old}{new}"),
            "kept to the day"
        );
        assert_eq!(drop_old(&file, 8 * DAY).unwrap(), Some(10 * DAY));
        assert_eq!(fs::read_to_string(&file).unwrap(), new);
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert!(!half(&file).exists());
        assert_eq!(drop_old(&file, 10 * DAY).unwrap(), None);
        assert!(!file.exists() && !half(&file).exists());
        assert_eq!(drop_old(&file, 10 * DAY).unwrap(), None);
    }

    /// A lamp that doesn't know the time yet has an older one: nothing goes by it.
    #[test]
    fn a_clock_that_is_not_set_drops_nothing() {
        let lines = turn(20_000 * DAY, "yesterday");
        let (_dir, file) = kept(&lines);
        assert_eq!(drop_old(&file, 0).unwrap(), Some(20_007 * DAY));
        assert_eq!(fs::read_to_string(&file).unwrap(), lines);
    }

    #[test]
    fn a_forget_takes_them_all_and_says_whether_there_were_any() {
        let (_dir, file) = kept(&turn(DAY, "today"));
        fs::write(half(&file), "left over").unwrap();
        assert!(forget(&file).unwrap());
        assert!(!file.exists() && !half(&file).exists());
        assert!(!forget(&file).unwrap());
        assert_eq!(drop_old(&file, DAY).unwrap(), None);
    }
}
