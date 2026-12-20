//! The program's one clock for its own waits (`docs/skills.md`, "A test's
//! clock"): a skill's `for`, a clip's length, a held pose said again, a
//! light asked again, the Policy's 2.5 s, the voice's line and the reload.
//!
//! It is the host's monotonic clock, and stays so in production. With
//! `--clock-control` a test may skip it ahead ([`skip`]), so that it sits
//! through no real second it does not have to: the clock then runs on from
//! there at the host's pace, and every wait below wakes on it within
//! [`SLICE`]. Bus stamps, the freshness of what other parts said, a light's
//! claim and the socket timeouts against other parts stay on the host's
//! clocks, which those parts read too.
//!
//! On a scene's clock (`--clock-file FILE --clock-boot-id ID`, the virtual
//! lamp's `pai-sim scene-clock`) the clock is that file's instead
//! ([`follow`]): the skills' waits, the times of what it reads and says
//! on its topics (every `robot/outcome` among them), the freshness of what
//! others said and the time of day ([`wall_ms`]) are the scene's, as every
//! part on the scene judges them (`docs/brain-v3-contract.md`, "On a
//! scene's clock"). Its asks, tasks, a light's claim and the socket
//! timeouts stay on the host's clocks. On a
//! lamp there is no file, and nothing here changes.
use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

/// How far a test skipped the clock, in µs.
static SKIPPED_US: AtomicU64 = AtomicU64::new(0);
/// Whether a test drives the clock: only then do waits look at it in slices.
static STEPPED: AtomicBool = AtomicBool::new(false);

/// How soon a wait sees a skip.
pub const SLICE: Duration = Duration::from_millis(5);

/// From now on a test may skip the clock: waits look at it every [`SLICE`].
pub fn stepped() {
    STEPPED.store(true, Ordering::SeqCst);
}

/// Whether a test drives the clock.
pub fn is_stepped() -> bool {
    STEPPED.load(Ordering::SeqCst)
}

/// The most a test may skip in all: a year, so that the clock and any
/// wait counted from it stay far inside what an `Instant` and a µs count
/// hold.
pub const MOST_SKIPPED: Duration = Duration::from_secs(365 * 24 * 3_600);

/// Moves the clock `by` ahead at once, or refuses to, and leaves it, when
/// the total skipped would pass [`MOST_SKIPPED`].
pub fn skip(by: Duration) -> Result<(), String> {
    let most = u64::try_from(MOST_SKIPPED.as_micros()).unwrap_or(u64::MAX);
    let by_us = u64::try_from(by.as_micros()).unwrap_or(u64::MAX);
    SKIPPED_US
        .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |skipped| {
            skipped
                .checked_add(by_us)
                .filter(|total| *total <= most)
                .filter(|total| {
                    Instant::now()
                        .checked_add(Duration::from_micros(*total))
                        .is_some()
                        && pai_ipc::monotonic_us().checked_add(*total).is_some()
                })
        })
        .map(|_| ())
        .map_err(|skipped| {
            format!(
                "a skip of {by_us} µs after {skipped} µs passes the most a test may skip, {most} µs"
            )
        })
}

fn skipped() -> Duration {
    Duration::from_micros(SKIPPED_US.load(Ordering::SeqCst))
}

/// A scene's clock file, read at each use: `MONOTONIC_US WALL_MS`. A file
/// gone or half written mid-run (the scene's folder removed) holds the time
/// where it was, never sends it back (as `pai-gate` and `pai-posture`).
pub struct Reading {
    file: PathBuf,
    last: Mutex<(u64, u64)>,
    /// The host's `Instant` and the file's µs when it was first read, so
    /// that [`now`] can be an `Instant` that moves as the file moves.
    began: (Instant, u64),
}

impl Reading {
    fn read(file: &Path) -> Option<(u64, u64)> {
        let text = std::fs::read_to_string(file).ok()?;
        let mut words = text.split_whitespace();
        Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
    }

    /// The file as a clock, or why it is not one.
    pub fn attach(file: &Path) -> io::Result<Arc<Self>> {
        let first = Self::read(file).ok_or_else(|| {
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
            began: (Instant::now(), first.0),
        }))
    }

    /// `(monotonic_us, wall_ms)` now.
    pub fn now(&self) -> (u64, u64) {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(read) = Self::read(&self.file) {
            // Monotonic: a reading older than the last is not taken.
            if read.0 >= last.0 {
                *last = read;
            }
        }
        *last
    }
}

/// The scene's clock, once [`follow`] has been called.
static SCENE: OnceLock<Arc<Reading>> = OnceLock::new();

/// From now on the clock is `reading`'s: [`now_us`], [`now`] and
/// [`stamp_us`] read it, and every wait looks at it in slices, as under a
/// test's skips. Once only.
pub fn follow(reading: Arc<Reading>) -> Result<(), String> {
    SCENE
        .set(reading)
        .map_err(|_| "the clock already follows a file".to_owned())?;
    stepped();
    Ok(())
}

/// Whether the clock follows a scene's file.
pub fn follows() -> bool {
    SCENE.get().is_some()
}

/// Now, on this clock.
pub fn now() -> Instant {
    if let Some(scene) = SCENE.get() {
        let (began, began_us) = scene.began;
        let since = Duration::from_micros(scene.now().0.saturating_sub(began_us));
        return began.checked_add(since).unwrap_or(began);
    }
    let host = Instant::now();
    // Never past what an `Instant` holds: [`skip`] keeps the total small.
    host.checked_add(skipped()).unwrap_or(host)
}

/// Now in µs, on the host's monotonic clock and what was skipped, or on
/// the scene's clock when it follows one.
pub fn now_us() -> u64 {
    if let Some(scene) = SCENE.get() {
        return scene.now().0;
    }
    pai_ipc::monotonic_us().saturating_add(SKIPPED_US.load(Ordering::SeqCst))
}

/// A stamp for what the skills say on a topic of the contract's: the
/// host's monotonic clock, as every reader of it runs on, or the scene's
/// when it follows one. A test's skips never move it.
pub fn stamp_us() -> u64 {
    match SCENE.get() {
        Some(scene) => scene.now().0,
        None => pai_ipc::monotonic_us(),
    }
}

/// The wall clock in ms since 1970 that the time of day and the freshness
/// of what others said are judged by: the host's, or the scene's when the
/// clock follows one (its publishers stamp their wall time on it). Asks and
/// tasks keep the host's.
pub fn wall_ms() -> u64 {
    match SCENE.get() {
        Some(scene) => scene.now().1,
        None => std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            }),
    }
}

/// How long a poll for something else waits: no longer than a slice while
/// a test drives the clock, so that a skip is taken in at once.
pub fn poll(wait: Duration) -> Duration {
    if is_stepped() { wait.min(SLICE) } else { wait }
}

/// Sleeps `wait` on this clock.
pub fn sleep(wait: Duration) {
    if !is_stepped() {
        return std::thread::sleep(wait);
    }
    let until = now() + wait;
    loop {
        let left = until.saturating_duration_since(now());
        if left.is_zero() {
            return;
        }
        std::thread::sleep(left.min(SLICE));
    }
}

/// `receiver.recv_timeout(wait)`, the wait on this clock.
pub fn recv_timeout<T>(
    receiver: &mpsc::Receiver<T>,
    wait: Duration,
) -> Result<T, mpsc::RecvTimeoutError> {
    if !is_stepped() {
        return receiver.recv_timeout(wait);
    }
    let until = now() + wait;
    loop {
        let left = until.saturating_duration_since(now());
        if left.is_zero() {
            return Err(mpsc::RecvTimeoutError::Timeout);
        }
        match receiver.recv_timeout(left.min(SLICE)) {
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            done => return done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without a test driving it (no `stepped()` in this process), the
    /// clock is the host's: a sleep and a wait take their whole time.
    #[test]
    fn without_a_test_driving_it_a_wait_takes_its_whole_time() {
        assert!(!is_stepped());
        let wait = Duration::from_millis(120);
        let began = Instant::now();
        sleep(wait);
        assert!(began.elapsed() >= wait, "{:?}", began.elapsed());
        let (_keep, nothing) = mpsc::channel::<()>();
        let began = Instant::now();
        assert_eq!(
            recv_timeout(&nothing, wait),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
        assert!(began.elapsed() >= wait, "{:?}", began.elapsed());
        assert_eq!(poll(wait), wait);
    }

    /// A scene's clock file is read at each use, never goes back, and
    /// holds its last reading when the file goes; anything but two numbers
    /// is not a clock.
    #[test]
    fn a_scene_clock_file_is_read_at_each_use_and_never_goes_back() {
        let dir = std::env::temp_dir().join(format!("skills-clock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("scene-clock");
        std::fs::write(&file, "not a clock").unwrap();
        assert!(Reading::attach(&file).is_err());
        std::fs::write(&file, "5000000 1700000000000\n").unwrap();
        let reading = Reading::attach(&file).unwrap();
        assert_eq!(reading.now(), (5_000_000, 1_700_000_000_000));
        std::fs::write(&file, "7000000 1700000002000\n").unwrap();
        assert_eq!(reading.now(), (7_000_000, 1_700_000_002_000));
        std::fs::write(&file, "6000000 1700000001000\n").unwrap();
        assert_eq!(reading.now().0, 7_000_000, "never back");
        std::fs::remove_file(&file).unwrap();
        assert_eq!(reading.now().0, 7_000_000, "held when the file goes");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A skip the total cannot hold is refused and leaves the clock.
    #[test]
    fn a_skip_past_the_most_is_refused() {
        assert!(skip(Duration::MAX).is_err());
        assert!(skip(MOST_SKIPPED + Duration::from_micros(1)).is_err());
        assert_eq!(skipped(), Duration::ZERO);
    }
}
