//! The virtual lamp's scene clock (`pai-sim scene-clock`): a file the scene
//! player moves, `MONOTONIC_US WALL_MS`, read at each use, and its boot id.
//!
//! Only `robot/outcome` follows it, as `pai-body`'s does, so a scene's checks
//! see one clock (`docs/brain-v3-contract.md`, "On a scene's clock"). Every
//! claim on a light, and so what is shown and until when, stays on the
//! host's.
use pai_bus::Bus;
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

/// A scene's time and boot id.
#[derive(Clone)]
pub struct SceneClock {
    reading: Arc<Reading>,
    boot: String,
}

/// The file, its last good reading kept: a file gone or half written mid-run
/// holds the time where it was.
struct Reading {
    path: PathBuf,
    last: Mutex<(u64, u64)>,
}

impl Reading {
    fn read(path: &Path) -> Option<(u64, u64)> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut words = text.split_whitespace();
        Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
    }

    /// `(monotonic_us, wall_ms)` now, or the last good reading.
    fn now(&self) -> (u64, u64) {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(read) = Self::read(&self.path) {
            *last = read;
        }
        *last
    }
}

impl SceneClock {
    /// The clock in `path`, under the boot id `boot`; refused unless the file
    /// holds a clock now.
    pub fn new(path: &Path, boot: &str) -> io::Result<Self> {
        let first = Reading::read(path).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "{} is not a clock: two numbers, MONOTONIC_US WALL_MS",
                    path.display()
                ),
            )
        })?;
        Ok(Self {
            reading: Arc::new(Reading {
                path: path.to_owned(),
                last: Mutex::new(first),
            }),
            boot: boot.to_owned(),
        })
    }

    /// The scene's monotonic time now.
    pub fn now_us(&self) -> u64 {
        self.reading.now().0
    }

    /// `bus` on this clock and boot id.
    pub fn bus(&self, bus: Bus) -> Bus {
        let (wall, monotonic) = (Arc::clone(&self.reading), Arc::clone(&self.reading));
        bus.clocks(move || wall.now().1, move || monotonic.now().0)
            .boot_id(Some(&self.boot))
    }
}
