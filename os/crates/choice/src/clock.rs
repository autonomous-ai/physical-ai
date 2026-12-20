//! Another clock to run on (`--clock-file FILE --boot-id ID`), as the
//! virtual lamp's scripted desk gives one (`pai-sim scene-clock`): a file of
//! `MONOTONIC_US WALL_MS`, read at each use, under its own boot id. The
//! choice's topics and its own times then follow it; its asks and claims
//! stay on the host's clock, the one every actor runs on (as pai-mind's do).
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The clock file read at each use, its last good reading kept: a file gone
/// or half there mid-run (the scene's folder removed) holds the time where
/// it was, never sends it back to nothing.
#[derive(Debug)]
pub struct Reading {
    file: PathBuf,
    last: Mutex<(u64, u64)>,
}

impl Reading {
    /// The file as a clock, or an error if it is not one now.
    pub fn attach(file: &Path) -> std::io::Result<Arc<Self>> {
        let first = read(file).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                    "{} is not a clock: two numbers, MONOTONIC_US WALL_MS",
                    file.display()
                ),
            )
        })?;
        Ok(Arc::new(Reading {
            file: file.to_path_buf(),
            last: Mutex::new(first),
        }))
    }

    /// `(monotonic_us, wall_ms)` now.
    pub fn now(&self) -> (u64, u64) {
        let Ok(mut last) = self.last.lock() else {
            return (0, 0);
        };
        if let Some(read) = read(&self.file) {
            *last = read;
        }
        *last
    }
}

fn read(file: &Path) -> Option<(u64, u64)> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut words = text.split_whitespace();
    Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_the_time_and_a_bad_read_keeps_the_last() {
        let dir = std::env::temp_dir().join(format!("pai-choice-clock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("scene-clock");
        assert!(Reading::attach(&file).is_err());
        std::fs::write(&file, "5000000 1797000000000\n").unwrap();
        let clock = Reading::attach(&file).unwrap();
        assert_eq!(clock.now(), (5_000_000, 1_797_000_000_000));
        std::fs::write(&file, "6000000 1797000001000").unwrap();
        assert_eq!(clock.now(), (6_000_000, 1_797_000_001_000));
        std::fs::write(&file, "7000").unwrap();
        assert_eq!(clock.now(), (6_000_000, 1_797_000_001_000));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
