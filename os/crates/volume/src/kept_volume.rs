//! The person's speaker level, kept across a power cut (#5551).
//!
//! A V2 lamp has no power button: it is unplugged, so it almost never gets
//! the clean shutdown at which `alsa-restore` stores the mixer, and
//! `/var/lib/alsa/asound.state` is never written. The softvol "Speaker"
//! control is made fresh at each boot, at 100 %, whatever the person chose.
//!
//! So `pai-voice` keeps the level itself: after each change the person
//! asks for (louder, quieter, unmute, the app's slider), once the changes
//! have stopped for [`QUIET_FOR`], the level is written to [`FILE`] in its
//! own durable folder (`PAI_OUTPUT_CAPS_DIR`, which the product reset
//! wipes), synced, then renamed into place. At its next start it sets the
//! control back to that level.
//!
//! A mute is the person's word too, so a start never undoes it: it is
//! written to [`MUTE`] before it is answered, with the level their unmute
//! goes back to, and gone once they unmute or turn it up. A temporary
//! limit (`set_limit`) is not the person's choice, so it is not kept.
//! With no file, nothing is set: a new or reset lamp keeps the level its
//! setup gave it (#5576's first volume).

use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

/// The file in the durable folder: one line, the raw level, 1 to 100.
pub const FILE: &str = "kept-volume";
/// Beside it while the person's mute stands: the level it goes back to. A
/// build from before it leaves it alone, and starts at the kept level.
pub const MUTE: &str = "kept-mute";
/// How long the level must stay unchanged before it is written: a held
/// "louder, louder, louder" is one write.
pub const QUIET_FOR: Duration = Duration::from_millis(1_500);
/// The start tries the control again while it fails (it is made by the
/// first open of the speaker, `pai-cmedia-speaker`): this often at first,
/// [`RESTORE_START_BY`] long, then once a second until it is set back or the
/// person says otherwise. Calls are answered meanwhile.
pub const RESTORE_START_BY: Duration = Duration::from_millis(3_400);
pub const RESTORE_EVERY: Duration = Duration::from_millis(250);

/// What the person left.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kept {
    Level(u8),
    /// Muted; the level their unmute goes back to.
    Muted(u8),
}

/// The level in a kept file's text, or none when it is not one.
pub fn parse(text: &str) -> Option<u8> {
    text.trim()
        .parse::<u8>()
        .ok()
        .filter(|level| (1..=100).contains(level))
}

fn level_in(directory: &Path, file: &str) -> Option<u8> {
    fs::read_to_string(directory.join(file))
        .ok()
        .as_deref()
        .and_then(parse)
}

/// What is kept in `directory`, if anything readable is.
pub fn read(directory: &Path) -> Option<Kept> {
    level_in(directory, MUTE)
        .map(Kept::Muted)
        .or_else(|| level_in(directory, FILE).map(Kept::Level))
}

/// Write `level` to `file` so a power cut leaves either the old one or the new one.
fn write(directory: &Path, file: &str, level: u8) -> io::Result<()> {
    if !(1..=100).contains(&level) {
        return Err(io::Error::other("a kept level is 1 to 100"));
    }
    let new = directory.join(format!("{file}.new"));
    let mut writing = fs::File::create(&new)?;
    writing.write_all(format!("{level}\n").as_bytes())?;
    writing.sync_all()?;
    drop(writing);
    fs::rename(&new, directory.join(file))?;
    fs::File::open(directory)?.sync_all()
}

/// The person's mute is over.
fn unkeep_mute(directory: &Path) -> io::Result<()> {
    match fs::remove_file(directory.join(MUTE)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => fs::File::open(directory)?.sync_all(),
    }
}

/// Told each level the person's change left.
pub trait Keep {
    fn keep(&mut self, level: u8);
    /// A mute with the level it goes back to, or none once it is over.
    fn mute(&mut self, own: Option<u8>);
}

/// Writes a level on its own thread, so a change is answered before the
/// write; a mute, and its end, at once, so no restart after the answer
/// undoes it.
pub struct Keeper {
    levels: mpsc::Sender<u8>,
    directory: PathBuf,
    muted: Option<u8>,
}

impl Keeper {
    pub fn start(directory: PathBuf) -> Self {
        Self::start_with(directory, QUIET_FOR)
    }

    fn start_with(directory: PathBuf, quiet_for: Duration) -> Self {
        let (levels, heard) = mpsc::channel::<u8>();
        let mut written = level_in(&directory, FILE);
        let muted = level_in(&directory, MUTE);
        let folder = directory.clone();
        std::thread::spawn(move || {
            while let Ok(mut level) = heard.recv() {
                // The newest level, once the changes have stopped.
                loop {
                    match heard.recv_timeout(quiet_for) {
                        Ok(newer) => level = newer,
                        Err(mpsc::RecvTimeoutError::Timeout) => break,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
                if written == Some(level) {
                    continue;
                }
                match write(&directory, FILE, level) {
                    Ok(()) => written = Some(level),
                    Err(error) => {
                        eprintln!("pai-volume: the volume {level} is not kept: {error}")
                    }
                }
            }
        });
        Self {
            levels,
            directory: folder,
            muted,
        }
    }
}

impl Keep for Keeper {
    fn keep(&mut self, level: u8) {
        let _ = self.levels.send(level);
    }

    fn mute(&mut self, own: Option<u8>) {
        if own == self.muted {
            return;
        }
        let kept = match own {
            Some(level) => write(&self.directory, MUTE, level),
            None => unkeep_mute(&self.directory),
        };
        match kept {
            Ok(()) => self.muted = own,
            Err(error) => eprintln!("pai-volume: the mute's change is not kept: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_kept_level_is_one_whole_number_from_1_to_100() {
        assert_eq!(parse("56\n"), Some(56));
        assert_eq!(parse(" 1 "), Some(1));
        assert_eq!(parse("100"), Some(100));
        for refused in ["", "0", "101", "-3", "56%", "loud", "5 6"] {
            assert_eq!(parse(refused), None, "{refused:?}");
        }
    }

    #[test]
    fn a_written_level_is_read_back_and_a_bad_one_is_never_written() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(read(folder.path()), None);
        write(folder.path(), FILE, 56).unwrap();
        assert_eq!(read(folder.path()), Some(Kept::Level(56)));
        write(folder.path(), FILE, 30).unwrap();
        assert_eq!(read(folder.path()), Some(Kept::Level(30)));
        assert!(!folder.path().join("kept-volume.new").exists());
        for refused in [0, 101] {
            assert!(write(folder.path(), FILE, refused).is_err());
        }
        assert_eq!(read(folder.path()), Some(Kept::Level(30)));
    }

    #[test]
    fn the_keeper_writes_the_newest_level_once_the_changes_stop() {
        let folder = tempfile::tempdir().unwrap();
        let mut keeper = Keeper::start_with(folder.path().into(), Duration::from_millis(100));
        for level in [60, 70, 80] {
            keeper.keep(level);
        }
        assert_eq!(
            read(folder.path()),
            None,
            "written before the changes stopped"
        );
        let started = Instant::now();
        while read(folder.path()) != Some(Kept::Level(80)) {
            assert!(started.elapsed() < Duration::from_secs(5), "never written");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A mute is on the disk before it is answered, and a level written after it doesn't end it.
    #[test]
    fn a_mute_is_kept_at_once_until_the_person_ends_it() {
        let folder = tempfile::tempdir().unwrap();
        let mut keeper = Keeper::start(folder.path().into());
        keeper.mute(Some(45));
        assert_eq!(read(folder.path()), Some(Kept::Muted(45)));
        write(folder.path(), FILE, 45).unwrap();
        assert_eq!(read(folder.path()), Some(Kept::Muted(45)));
        // The next process knows of it, and ends it.
        let mut next = Keeper::start(folder.path().into());
        next.mute(None);
        assert_eq!(read(folder.path()), Some(Kept::Level(45)));
        next.mute(None);
    }
}
