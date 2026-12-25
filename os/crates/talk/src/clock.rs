//! The mind's clock: the host's monotonic clock and the kernel's boot id, or another clock to run
//! on (`--clock-file FILE --boot-id ID`), as the virtual lamp's scripted desk runs on its scene
//! clock (`pai-sim scene-clock DIR`: `DIR/scene-clock` and `pai-sim-scene`), as `pai-posture`,
//! `pai-attention` and `pai-world` take it (#11848, #11907, #11923).
//!
//! On another clock the bus takes the scene's messages as this boot's, the decision is stamped on
//! it, and the mind's own times (a line's `start_us`, an impulse's date) are its. What an actor
//! judges is not: a claim's `until_us` and `clock_id`, and the voice's `start_before_us`, stay on
//! the host's clock, as the actors run on it (`acts::Actors::clock`).
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// A clock file read at each use, its last good reading kept: a file gone or half there mid-run
/// (the scene's folder removed) holds the time where it was, never sends it back to nothing.
#[derive(Debug)]
pub struct Reading {
    file: PathBuf,
    last: Mutex<(u64, u64)>,
}

/// The file's `MONOTONIC_US WALL_MS`, if it holds two numbers.
pub fn read(file: &Path) -> Option<(u64, u64)> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut words = text.split_whitespace();
    Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
}

impl Reading {
    /// The clock in `file`, refused if it isn't one now.
    pub fn attach(file: &Path) -> io::Result<Arc<Self>> {
        let first = read(file).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "{} is not a clock: two numbers, MONOTONIC_US WALL_MS",
                    file.display()
                ),
            )
        })?;
        Ok(Arc::new(Self {
            file: file.to_owned(),
            last: Mutex::new(first),
        }))
    }

    /// `(monotonic_us, wall_ms)` now.
    pub fn now(&self) -> (u64, u64) {
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(read) = read(&self.file) {
            *last = read;
        }
        *last
    }
}

/// The other clock this process runs on, if any, with its boot id.
static OTHER: OnceLock<(Arc<Reading>, String)> = OnceLock::new();

/// From now on this process runs on `reading`, as boot `boot`. Once: a second is refused.
pub fn run_on(reading: Arc<Reading>, boot: &str) -> io::Result<()> {
    OTHER
        .set((reading, boot.to_owned()))
        .map_err(|_| io::Error::new(io::ErrorKind::AlreadyExists, "the clock is set already"))
}

/// Whether this process runs on another clock than the host's.
pub fn other() -> bool {
    OTHER.get().is_some()
}

/// Now, in microseconds on this process's monotonic clock.
pub fn now_us() -> u64 {
    OTHER
        .get()
        .map_or_else(pai_bus::monotonic_us, |(reading, _)| reading.now().0)
}

/// Now, in milliseconds since 1970 on this process's clock: the other clock's wall time, else the
/// host's. None only for a host clock set before 1970.
pub fn wall_ms() -> Option<u64> {
    match OTHER.get() {
        Some((reading, _)) => Some(reading.now().1),
        None => std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|since| u64::try_from(since.as_millis()).ok()),
    }
}

/// This process's clock's boot id.
pub fn boot_id() -> String {
    match OTHER.get() {
        Some((_, boot)) => boot.clone(),
        None => pai_bus::kernel_boot_id().unwrap_or("host").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_file_is_read_and_its_last_good_reading_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("scene-clock");
        assert!(Reading::attach(&file).is_err(), "no file: not a clock");
        std::fs::write(&file, "nope").unwrap();
        assert!(Reading::attach(&file).is_err(), "not two numbers");
        std::fs::write(&file, "600000000 1800000000000\n").unwrap();
        let reading = Reading::attach(&file).unwrap();
        assert_eq!(reading.now(), (600_000_000, 1_800_000_000_000));
        std::fs::write(&file, "600100000 1800000000100\n").unwrap();
        assert_eq!(reading.now(), (600_100_000, 1_800_000_000_100));
        // Gone, or half written, mid-run: the time holds where it was.
        std::fs::write(&file, "6001").unwrap();
        assert_eq!(reading.now(), (600_100_000, 1_800_000_000_100));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(reading.now(), (600_100_000, 1_800_000_000_100));
    }
}
