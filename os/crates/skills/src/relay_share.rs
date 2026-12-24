//! Skills' runs never take the voice's share of the lamp's day (#7342, the
//! follow-up to #7151's 20 runs a skill and 100 in all). Always on.
//!
//! Each `do.task` run is an agent session whose chats go through
//! pai-cloud's model forwarder (`pai_cloud::hermes_llm`, `127.0.0.1:7741`)
//! on the voice's key, so they spend the same daily allowance the voice
//! talks on. The relay says how much of that day is used on each HTTP answer
//! of a metered route: [`HEADER`], a number from 0 to 1, counted the way the
//! relay counts (cached tokens cheaper), absent when the lamp has no day
//! limit (Backend on #7347, live in production since 17 Nov).
//!
//! - **The reading** ([`Reading`]): the forwarder keeps the last value it
//!   saw in [`FILE`] in its state folder and serves it privately over
//!   [`DAY_USED_SERVICE`], with the UTC day it was read on (the
//!   day the allowance is counted in) and, for measuring a run, the day's
//!   count of the agent's chat answers and their tokens, as the relay's
//!   `usage` gives them. Numbers only: no word of a chat.
//! - **The bound** ([`refuses`]): a skill's run is refused before it is
//!   handed over (`task::would_refuse`, `task::begin`) once what is left of
//!   the day, `1 - used`, is at or below the voice's share, [`DEFAULT_SHARE`]. The share is of the
//!   relay's own count, never of a token number guessed here. The words are
//!   plain, for the voice to say when the owner asked for the run.
//! - **What it never does:** refuse the voice. The voice talks to the relay
//!   itself, and the forwarder only reads the header; it forwards every
//!   request as before, the owner's own agent tasks included.
//! - **Not known is let through:** no reading, one of another UTC day, a
//!   2xx answer with no header (not limited), or a file that can't be read.
//!   The relay's own limit still holds, and a broken reading must not stop
//!   every skill for good.
//! - **How fresh:** the reading is the forwarder's last answer's. The voice's
//!   own use since then is in the relay's count but not yet in the reading,
//!   so a run may start a little past the mark; its first chat brings the
//!   reading up to date and the next run is refused.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    sync::OnceLock,
    time::Duration,
};

/// The voice's share: half the day. The lead's plan
/// covers about two hours of one-to-one talk a day (#7347, 21:54), and the
/// first builder's mark for a busy desk is under half the allowance.
pub const DEFAULT_SHARE: f64 = 0.5;
/// The forwarder's last reading, available only to the skills worker.
pub const DAY_USED_SERVICE: &str = pai_msgs::CloudDayUsedRequest::SERVICE;
pub const DAY_USED_STEM: &str = pai_msgs::CloudDayUsedRequest::STEM;
static BUS: OnceLock<pai_bus::Bus> = OnceLock::new();
const CLOUD: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-cloud.service", "pai")];

/// Use the daemon's actual bus root and host clock, including on a virtual lamp.
pub fn use_bus(bus: &pai_bus::Bus) {
    BUS.get_or_init(|| bus.clone());
}
/// The reading.
pub const FILE: &str = "day-used.json";
/// The relay's header: how much of the lamp's day is used, 0 to 1.
pub const HEADER: &str = "x-usage-day-used";
/// The most bytes of [`FILE`] read.
const MOST_BYTES: u64 = 4096;
const DAY_MS: u64 = 86_400_000;

#[cfg(any(test, feature = "share-fixture"))]
thread_local! {
    /// The folder [`FILE`] is read from in a test of this thread.
    static DIRECTORY_HERE: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The reading's folder for this test's thread alone: in
/// this crate's tests, and in another's with the `share-fixture` feature
/// (pai-cloud's forwarder test, a dev-dependency only).
#[cfg(any(test, feature = "share-fixture"))]
pub fn set_here(directory: Option<&Path>) {
    DIRECTORY_HERE.with(|here| *here.borrow_mut() = directory.map(Path::to_path_buf));
}

/// The header's value as a share of the day used: a number from 0 to 1.
pub fn used_from(header: &str) -> Option<f64> {
    header
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|used| used.is_finite() && (0.0..=1.0).contains(used))
}

/// The UTC day of `ms` since 1970.
pub fn day_of(ms: u64) -> u64 {
    ms / DAY_MS
}

/// What the forwarder last read of the lamp's day, and its count of the
/// agent's chat answers on it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reading {
    /// The UTC day, in days since 1970, all of this is for.
    pub day: u64,
    /// The relay's [`HEADER`] at the last answer that said: `None` when a
    /// 2xx answer came without one (no day limit) or none has said today.
    pub used: Option<f64>,
    /// When it was last read, milliseconds since 1970.
    pub at_ms: u64,
    /// The agent's chat answers forwarded today.
    pub answers: u64,
    /// Of them, those whose answer gave no `usage`.
    pub uncounted: u64,
    /// Their tokens asked with.
    pub prompt_tokens: u64,
    /// Of those, the ones the relay's cache held.
    pub cached_tokens: u64,
    /// Their tokens answered with.
    pub completion_tokens: u64,
}

impl Reading {
    /// Turned over to the UTC day of `now_ms`: a later (or earlier) day
    /// begins from nothing.
    pub fn roll(&mut self, now_ms: u64) {
        let day = day_of(now_ms);
        if self.day != day {
            *self = Reading {
                day,
                ..Reading::default()
            };
        }
    }

    /// An answer's [`HEADER`] at `now_ms`: `Some(value)` when it carried
    /// one (a value that isn't 0 to 1 is not kept), `None` when not; a
    /// successful answer without one says the lamp has no day limit.
    pub fn heard(&mut self, now_ms: u64, header: Option<&str>, success: bool) {
        self.roll(now_ms);
        match header {
            Some(header) => {
                if let Some(used) = used_from(header) {
                    self.used = Some(used);
                    self.at_ms = now_ms;
                }
            }
            None if success => {
                self.used = None;
                self.at_ms = now_ms;
            }
            None => {}
        }
    }

    /// One chat answer counted, with its `usage` if it gave one.
    pub fn counted(&mut self, usage: Option<&Value>) {
        self.answers = self.answers.saturating_add(1);
        let count = |pointer: &str| usage.and_then(|usage| usage.pointer(pointer)?.as_u64());
        let (Some(prompt), Some(completion)) =
            (count("/prompt_tokens"), count("/completion_tokens"))
        else {
            self.uncounted = self.uncounted.saturating_add(1);
            return;
        };
        let cached = count("/prompt_cache_hit_tokens")
            .or_else(|| count("/prompt_tokens_details/cached_tokens"))
            .unwrap_or(0);
        self.prompt_tokens = self.prompt_tokens.saturating_add(prompt);
        self.cached_tokens = self.cached_tokens.saturating_add(cached);
        self.completion_tokens = self.completion_tokens.saturating_add(completion);
    }
}

/// The reading in `dir`'s [`FILE`], or `None`: no file, one too large or
/// one that isn't a reading.
pub fn read(dir: &Path) -> Option<Reading> {
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(dir.join(FILE))
        .ok()?;
    let mut bytes = Vec::new();
    file.take(MOST_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MOST_BYTES {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

/// Missing or late replies have the same meaning as an unreadable meter.
/// Never read another program's state directory as a fallback.
pub fn read_here() -> Option<Reading> {
    #[cfg(any(test, feature = "share-fixture"))]
    if let Some(dir) = DIRECTORY_HERE.with(|here| here.borrow().clone()) {
        return read(&dir);
    }
    read_from(BUS.get()?)
}

fn read_from(bus: &pai_bus::Bus) -> Option<Reading> {
    let mut client = pai_bus::service::Client::new_private_from(
        bus,
        DAY_USED_SERVICE,
        DAY_USED_STEM,
        "skills",
        CLOUD,
    )
    .ok()?;
    request(&mut client)
}

fn request(client: &mut pai_bus::service::Client) -> Option<Reading> {
    // A reused ID could replay the previous reading after the meter changed.
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let id = format!(
        "day.{}.{}.{}",
        std::process::id(),
        pai_ipc::monotonic_us(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let answer = client
        .call(
            &id,
            &serde_json::json!(pai_msgs::CloudDayUsedRequest {}),
            Duration::from_millis(25),
        )
        .ok()?;
    serde_json::from_value(answer).ok()
}

/// `reading` kept whole in `dir`'s [`FILE`], 0600: written beside it and
/// moved over it, never through a link. Not synced: one lost to a power cut
/// is read again at the next answer.
pub fn keep(dir: &Path, reading: &Reading) -> io::Result<()> {
    let path = dir.join(FILE);
    let beside = dir.join(format!(".{FILE}.new"));
    match fs::remove_file(&beside) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let json = serde_json::to_vec(reading).map_err(io::Error::other)?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o600)
        .open(&beside)?;
    file.write_all(&json)?;
    drop(file);
    fs::rename(&beside, &path)
}

/// Why a skill's run is refused at `now_ms` with the voice keeping `share`
/// of the day, by `reading`, in words the lamp can say; `None` when the
/// day's rest is above the share or isn't known.
pub fn refuses(reading: Option<&Reading>, share: f64, now_ms: u64) -> Option<String> {
    let reading = reading?;
    if reading.day != day_of(now_ms) {
        return None;
    }
    let used = reading.used?;
    // At or below the share: `1 - used <= share`, kept clear of a float's
    // last bit so exactly the share is refused.
    if 1.0 - used > share + 1e-9 {
        return None;
    }
    Some(format!(
        "the lamp has used {}% of its thinking for today, and the last {}% is kept \
         for talking, so skills' runs wait until its day starts again",
        percent(used),
        percent(share)
    ))
}

fn percent(share: f64) -> u64 {
    (share * 100.0).round().clamp(0.0, 100.0) as u64
}

/// Apply [`DEFAULT_SHARE`] to a fresh private reading from the forwarder.
pub fn would_refuse(now_ms: u64) -> Option<String> {
    refuses(read_here().as_ref(), DEFAULT_SHARE, now_ms)
}

/// One run's line for the journal, from the reading `before` it was handed
/// over and `after` it ended: the day used at each, and the agent's chat
/// answers and tokens between them. Every agent chat in that time is in
/// it, an owner's agent task run beside it too, and the day used counts
/// the voice's use as well; the header is read as each chat is asked, so
/// the run's last chat is not in the day used after it.
pub fn run_line(before: Option<&Reading>, after: Option<&Reading>) -> String {
    let used = |reading: Option<&Reading>| match reading {
        None => "no reading".to_owned(),
        Some(Reading { used: None, .. }) => "not limited".to_owned(),
        Some(Reading {
            used: Some(used), ..
        }) => format!("{used:.3}"),
    };
    let mut line = format!(
        "the relay's day used {} before its run and {} after",
        used(before),
        used(after)
    );
    if let Some(after) = after {
        let zero = Reading::default();
        // A run across a UTC midnight is counted from the new day's start.
        let before = before
            .filter(|before| before.day == after.day)
            .unwrap_or(&zero);
        let less = |a: u64, b: u64| a.saturating_sub(b);
        line.push_str(&format!(
            "; the agent's chats meanwhile: {} answers ({} gave no count), {} prompt tokens \
             ({} from the cache), {} completion tokens",
            less(after.answers, before.answers),
            less(after.uncounted, before.uncounted),
            less(after.prompt_tokens, before.prompt_tokens),
            less(after.cached_tokens, before.cached_tokens),
            less(after.completion_tokens, before.completion_tokens),
        ));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_meter_ignores_an_untrusted_service_named_cloud() {
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        let mut server = pai_bus::service::Server::bind_private(
            &bus,
            DAY_USED_SERVICE,
            DAY_USED_STEM,
            "cloud",
            &[pai_bus::Writer::same_user()],
        )
        .unwrap();
        let caller = std::thread::spawn(move || read_from(&bus));
        // The socket owner's uid may already exclude this process. Even if
        // it matches, a reply without the cloud unit must be discarded.
        if let Some(ask) = server.recv(Duration::from_millis(100)).unwrap() {
            let _ = server.reply(ask, Ok(serde_json::json!(reading(Some(0.95)))));
        }
        assert!(caller.join().unwrap().is_none());
    }

    #[test]
    fn private_meter_rechecks_the_bound_and_does_not_reuse_late_readings() {
        use pai_bus::{
            Bus, Writer,
            service::{Client, Server},
        };
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut server = Server::bind_private(
            &bus,
            DAY_USED_SERVICE,
            DAY_USED_STEM,
            "cloud",
            &[Writer::same_user()],
        )
        .unwrap();
        let (release, wait) = std::sync::mpsc::channel();
        let fetch = || {
            let start = std::time::Instant::now();
            let mut client =
                Client::new_private(&bus, DAY_USED_SERVICE, DAY_USED_STEM, "skills").unwrap();
            let result = request(&mut client);
            eprintln!("day_used fetch took {:?}", start.elapsed());
            result
        };
        let worker = std::thread::spawn(move || {
            for used in [0.49, 0.50, 0.90, 0.15] {
                let ask = server.recv(Duration::from_secs(2)).unwrap().unwrap();
                assert_eq!(ask.body, serde_json::json!({}));
                if used == 0.90 {
                    wait.recv_timeout(Duration::from_secs(2)).unwrap();
                }
                let _ = server.reply(ask, Ok(serde_json::json!(reading(Some(used)))));
            }
        });
        let first = fetch().unwrap();
        assert!(refuses(Some(&first), DEFAULT_SHARE, NOW).is_none());
        let second = fetch().unwrap();
        assert!(refuses(Some(&second), DEFAULT_SHARE, NOW).is_some());
        assert!(fetch().is_none());
        release.send(()).unwrap();
        assert_eq!(fetch().unwrap().used, Some(0.15));
        worker.join().unwrap();
    }

    const NOW: u64 = 20_774 * DAY_MS + 3_600_000;

    fn reading(used: Option<f64>) -> Reading {
        Reading {
            day: day_of(NOW),
            used,
            at_ms: NOW - 1000,
            ..Reading::default()
        }
    }

    #[test]
    fn a_run_is_refused_once_the_rest_is_the_voices_share() {
        assert_eq!(refuses(Some(&reading(Some(0.499))), 0.5, NOW), None);
        let refused = refuses(Some(&reading(Some(0.5))), 0.5, NOW).expect("at the share");
        assert!(
            refused.contains("used 50% of its thinking for today"),
            "{refused}"
        );
        assert!(
            refused.contains("the last 50% is kept for talking"),
            "{refused}"
        );
        assert!(refuses(Some(&reading(Some(0.7))), 0.5, NOW).is_some());
        assert!(refuses(Some(&reading(Some(1.0))), 0.5, NOW).is_some());
        // Another share: 0.3 keeps the last 30%.
        assert_eq!(refuses(Some(&reading(Some(0.69))), 0.3, NOW), None);
        assert!(refuses(Some(&reading(Some(0.7))), 0.3, NOW).is_some());
    }

    #[test]
    fn what_is_not_known_lets_a_run_through() {
        assert_eq!(refuses(None, 0.5, NOW), None);
        assert_eq!(refuses(Some(&reading(None)), 0.5, NOW), None);
        let mut yesterday = reading(Some(0.95));
        yesterday.day -= 1;
        assert_eq!(refuses(Some(&yesterday), 0.5, NOW), None);
    }

    #[test]
    fn the_header_is_read_and_a_new_day_begins_from_nothing() {
        let mut kept = Reading::default();
        kept.heard(NOW, Some("0.412"), true);
        assert_eq!(
            (kept.day, kept.used, kept.at_ms),
            (day_of(NOW), Some(0.412), NOW)
        );
        // Out of range is not kept, nor is a refusal without the header.
        kept.heard(NOW + 1, Some("1.2"), true);
        kept.heard(NOW + 2, None, false);
        assert_eq!((kept.used, kept.at_ms), (Some(0.412), NOW));
        kept.counted(Some(&serde_json::json!({
            "prompt_tokens": 9000, "completion_tokens": 120, "prompt_cache_hit_tokens": 8000
        })));
        kept.counted(Some(&serde_json::json!({
            "prompt_tokens": 100, "completion_tokens": 5,
            "prompt_tokens_details": {"cached_tokens": 64}
        })));
        kept.counted(None);
        assert_eq!(
            (
                kept.answers,
                kept.uncounted,
                kept.prompt_tokens,
                kept.cached_tokens
            ),
            (3, 1, 9100, 8064)
        );
        assert_eq!(kept.completion_tokens, 125);
        // A successful answer with no header: no day limit.
        kept.heard(NOW + 3, None, true);
        assert_eq!(kept.used, None);
        kept.heard(NOW + DAY_MS, Some("0.010"), true);
        assert_eq!(
            kept,
            Reading {
                day: day_of(NOW) + 1,
                used: Some(0.01),
                at_ms: NOW + DAY_MS,
                ..Reading::default()
            }
        );
    }

    #[test]
    fn a_reading_is_kept_whole_and_read_back() {
        let dir = std::env::temp_dir().join(format!("relay-share-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(read(&dir), None);
        let mut kept = reading(Some(0.25));
        kept.counted(None);
        keep(&dir, &kept).unwrap();
        assert_eq!(read(&dir), Some(kept.clone()));
        let mode = fs::metadata(dir.join(FILE)).unwrap().permissions();
        assert_eq!(
            std::os::unix::fs::PermissionsExt::mode(&mode) & 0o777,
            0o600
        );
        fs::write(dir.join(FILE), b"not a reading").unwrap();
        assert_eq!(read(&dir), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_runs_line_gives_the_day_used_and_its_tokens() {
        let mut before = reading(Some(0.412));
        before.counted(Some(
            &serde_json::json!({"prompt_tokens": 10, "completion_tokens": 1}),
        ));
        let mut after = before.clone();
        after.used = Some(0.431);
        after.counted(Some(&serde_json::json!({
            "prompt_tokens": 9000, "completion_tokens": 120, "prompt_cache_hit_tokens": 8000
        })));
        after.counted(None);
        assert_eq!(
            run_line(Some(&before), Some(&after)),
            "the relay's day used 0.412 before its run and 0.431 after; the agent's chats \
             meanwhile: 2 answers (1 gave no count), 9000 prompt tokens (8000 from the cache), \
             120 completion tokens"
        );
        assert_eq!(
            run_line(None, None),
            "the relay's day used no reading before its run and no reading after"
        );
    }
}
