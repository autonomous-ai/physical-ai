//! A scene's clock for the schedule's topics (`--clock-file FILE
//! --clock-boot-id ID`, the virtual lamp's `pai-sim scene-clock`). On a scene
//! every reader of `schedule/due` (`pai-skills`, `pai-world`, the choice) runs
//! on the scene's clock and passes over a value stamped on another boot, so a
//! reminder that fell due raised no owed impulse there. With it, `schedule/due`
//! and `diagnostics` are stamped on the scene's clock and boot; the store, the
//! due times and `schedule/call` stay on the host's, as every ask does (the
//! contract's "On a scene's clock"). A scene that sets a reminder plays at real
//! time, so the two clocks keep step.
use pai_bus::Bus;
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

/// A clock file (`MONOTONIC_US WALL_MS`), read at each use, and its boot id.
#[derive(Debug)]
pub struct SceneClock {
    file: PathBuf,
    boot: String,
    /// The last good reading: a file gone or half written mid-run holds the
    /// time where it was, never sends it back to nothing.
    last: Mutex<(u64, u64)>,
}

impl SceneClock {
    /// The scene's clock in `file`, under the boot id `boot`.
    pub fn attach(file: &Path, boot: &str) -> io::Result<Arc<Self>> {
        if boot.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "--clock-boot-id is empty",
            ));
        }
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
            boot: boot.to_owned(),
            last: Mutex::new(first),
        }))
    }

    /// `(monotonic_us, wall_ms)` now, on the scene's clock.
    pub fn now(&self) -> (u64, u64) {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(reading) = read(&self.file) {
            *last = reading;
        }
        *last
    }

    /// The bus at `root` on this clock: what is published there is stamped
    /// as this clock's boot.
    pub fn bus(self: &Arc<Self>, root: &Path) -> io::Result<Bus> {
        let (wall, monotonic) = (Arc::clone(self), Arc::clone(self));
        Ok(Bus::new(root)?
            .clocks(move || wall.now().1, move || monotonic.now().0)
            .boot_id(Some(&self.boot)))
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
    fn a_clock_file_is_read_at_each_use_and_keeps_its_last_good_reading() {
        let dir = std::env::temp_dir().join(format!("schedule-scene-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("scene-clock");
        std::fs::write(&file, "5000000 1797966000000\n").unwrap();
        let clock = SceneClock::attach(&file, "pai-sim-scene").unwrap();
        assert_eq!(clock.now(), (5_000_000, 1_797_966_000_000));
        std::fs::write(&file, "6000000 1797966001000\n").unwrap();
        assert_eq!(clock.now(), (6_000_000, 1_797_966_001_000));
        std::fs::write(&file, "half").unwrap();
        assert_eq!(clock.now(), (6_000_000, 1_797_966_001_000));
        assert!(SceneClock::attach(&dir.join("none"), "pai-sim-scene").is_err());
        assert!(SceneClock::attach(&file, "").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A lamp's schedule is never on a scene's clock: no unit that starts it
    /// passes the pair (Reviewer 1 on #12419). Only the virtual lamp does.
    #[test]
    fn no_lamp_unit_puts_the_schedule_on_a_scene_s_clock() {
        for (unit, text) in [
            (
                "product",
                include_str!("../../../deploy/product/pai-schedule.service"),
            ),
            (
                "lamp-4ace",
                include_str!("../../../deploy/lamp-4ace/pai-schedule.service"),
            ),
            (
                "lamp-52e6",
                include_str!("../../../deploy/lamp-52e6/pai-schedule.service"),
            ),
        ] {
            let starts: Vec<&str> = text
                .lines()
                .filter(|line| line.trim_start().starts_with("ExecStart="))
                .collect();
            assert!(!starts.is_empty(), "{unit}: no ExecStart");
            for line in starts {
                assert!(line.contains("pai-schedule serve"), "{unit}: {line}");
                for flag in ["--clock-file", "--clock-boot-id"] {
                    assert!(!line.contains(flag), "{unit} passes {flag}: {line}");
                }
            }
        }
    }
}
