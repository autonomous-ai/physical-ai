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
//!   saw in [`FILE`] in its own state folder ([`DIRECTORY`]), and pai-cloud
//!   answers it on the bus's private [`SERVICE`], which pai-skills asks
//!   ([`read_here`], #10709 A43); pai-skills never opens the file. The
//!   reading holds the UTC day it was read on (the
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
//!   2xx answer with no header (not limited), or no answer on the bus
//!   (pai-cloud down, or not on this lamp).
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
};

/// The voice's share: half the day. The lead's plan
/// covers about two hours of one-to-one talk a day (#7347, 21:54), and the
/// first builder's mark for a busy desk is under half the allowance.
pub const DEFAULT_SHARE: f64 = 0.5;
/// pai-cloud's state folder, where the forwarder keeps [`FILE`].
pub const DIRECTORY: &str = "/var/lib/pai-cloud";
/// The reading.
pub const FILE: &str = "day-used.json";
/// The relay's header: how much of the lamp's day is used, 0 to 1.
pub const HEADER: &str = "x-usage-day-used";
/// The most bytes of [`FILE`] read.
const MOST_BYTES: u64 = 4096;
/// The reading on the bus (#10709 A43): pai-cloud's private service, one
/// empty call, the [`Reading`] it keeps as the reply (`{}` when it has none).
pub const SERVICE: &str = "cloud/day_used";
/// The calls' type on the bus.
pub const TYPE: &str = "pai_msgs/RelayDayUsed";
/// pai-cloud's unit, as `pai`: the only server whose reply pai-skills takes.
pub const SERVER: &[pai_bus::service::Writer] =
    &[pai_bus::service::Writer::new("pai-cloud.service", "pai")];
/// Who pai-cloud answers: pai-skills, as `pai` (off Linux, the developer's
/// own processes too, as every private service there).
#[cfg(target_os = "linux")]
pub const CALLERS: &[pai_bus::service::Writer] =
    &[pai_bus::service::Writer::new("pai-skills.service", "pai")];
#[cfg(not(target_os = "linux"))]
pub const CALLERS: &[pai_bus::service::Writer] = &[
    pai_bus::service::Writer::new("pai-skills.service", "pai"),
    pai_bus::service::Writer::same_user(),
];
/// How long pai-skills waits for the reading before a run: a local call,
/// well under a run's own start. Past it, not known, so let through.
pub const ASK_WITHIN: std::time::Duration = std::time::Duration::from_millis(500);

/// pai-skills' calls to [`SERVICE`], set once at its start ([`ask_on`]).
static CALLS: std::sync::OnceLock<pai_bus::service::Calls> = std::sync::OnceLock::new();

/// pai-skills asks the reading on `bus` from now on ([`read_here`]).
pub fn ask_on(bus: &pai_bus::Bus) {
    let _ = CALLS.set(pai_bus::service::Calls::new_private_from(
        bus, SERVICE, TYPE, "skills", SERVER,
    ));
}

/// The reading `calls` gets from pai-cloud within `within`: `None` when
/// nothing answers, the answer isn't a reading, or it holds none (`{}`).
pub fn asked(calls: &pai_bus::service::Calls, within: std::time::Duration) -> Option<Reading> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static ASKED: AtomicU64 = AtomicU64::new(0);
    let id = format!(
        "{}.day-used.{}",
        std::process::id(),
        ASKED.fetch_add(1, Ordering::Relaxed)
    );
    let (reply, _) = calls
        .call_attached(&id, &serde_json::json!({}), None, 0, within)
        .ok()?;
    if reply.as_object().is_some_and(serde_json::Map::is_empty) {
        return None;
    }
    serde_json::from_value(reply).ok()
}

/// What pai-cloud answers a call with: the reading in its state folder
/// `dir`, or `{}` with none.
pub fn answer(dir: &Path) -> Value {
    read(dir)
        .and_then(|reading| serde_json::to_value(reading).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

/// pai-cloud's side of [`SERVICE`]: each call answered with the reading in
/// `dir` ([`answer`]), read fresh, until `stop`. A failed exchange (a caller
/// gone) never stops it.
pub fn serve(
    mut server: pai_bus::service::Server,
    dir: &Path,
    stop: &std::sync::atomic::AtomicBool,
) {
    const TICK: std::time::Duration = std::time::Duration::from_millis(200);
    while !stop.load(std::sync::atomic::Ordering::Acquire) {
        match server.recv(TICK) {
            Ok(Some(call)) => {
                let _ = server.reply(call, Ok(answer(dir)));
            }
            Ok(None) => {}
            Err(_) => std::thread::sleep(TICK),
        }
    }
}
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

#[cfg(any(test, feature = "share-fixture"))]
fn directory() -> std::path::PathBuf {
    DIRECTORY_HERE
        .with(|here| here.borrow().clone())
        .unwrap_or_else(|| std::path::PathBuf::from(DIRECTORY))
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

/// The reading as pai-skills knows it: asked of pai-cloud on the bus
/// ([`ask_on`]), within [`ASK_WITHIN`]; `None` with no bus or no answer.
/// In a test, the file in the thread's folder ([`set_here`]).
pub fn read_here() -> Option<Reading> {
    #[cfg(any(test, feature = "share-fixture"))]
    if DIRECTORY_HERE.with(|here| here.borrow().is_some()) {
        return read(&directory());
    }
    asked(CALLS.get()?, ASK_WITHIN)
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

/// [`refuses`] in this process: [`DEFAULT_SHARE`] and the reading in
/// [`DIRECTORY`]; `None` with the switch off, whatever the reading.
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

    /// pai-cloud answers pai-skills alone, as `pai`, and pai-skills takes
    /// pai-cloud's replies alone, as `pai` (#10709 A43).
    #[test]
    fn the_day_used_is_pai_skills_asking_pai_cloud() {
        assert!(
            CALLERS
                .iter()
                .any(|writer| writer.unit == "pai-skills.service" && writer.user == "pai")
        );
        assert_eq!(
            SERVER
                .iter()
                .map(|writer| (writer.unit, writer.user))
                .collect::<Vec<_>>(),
            [("pai-cloud.service", "pai")]
        );
    }

    /// #10709 A43: pai-skills asks the reading of pai-cloud on the bus's
    /// private `cloud/day_used`, and refuses a run by it as by the file.
    /// Nothing kept is `{}`, not known; a caller pai-cloud doesn't name is
    /// refused; with pai-cloud gone, not known, so the run is let through.
    /// The callers and the server are [`CALLERS`]' and [`SERVER`]'s units as
    /// root here: a test host has no `pai` user, and a writer whose user is
    /// unknown matches nobody.
    #[test]
    fn the_reading_is_asked_of_pai_cloud_on_the_bus() {
        use pai_bus::service::{Caller, Calls, Server, Writer};
        const AS_ROOT: &[Writer] = &[Writer::new("pai-skills.service", "root")];
        const SERVER_AS_ROOT: &[Writer] = &[Writer::new("pai-cloud.service", "root")];
        use std::sync::{Arc, atomic::AtomicBool};
        fn named(unit: &str) -> Caller {
            Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(unit.into()),
            }
        }
        // A short root: a Unix socket's address holds about 100 bytes.
        let root = tempfile::tempdir_in(std::fs::canonicalize("/tmp").unwrap()).unwrap();
        let state = tempfile::tempdir().unwrap();
        let bus = pai_bus::Bus::new(root.path().join("bus")).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let start = |caller: Caller| {
            let server =
                Server::bind_private_for_test(&bus, SERVICE, TYPE, "cloud", AS_ROOT, caller)
                    .unwrap();
            let (dir, stop) = (state.path().to_path_buf(), stop.clone());
            std::thread::spawn(move || serve(server, &dir, &stop))
        };
        let asking = Calls::new_private_from_naming(
            &bus,
            SERVICE,
            TYPE,
            "skills",
            SERVER_AS_ROOT,
            Arc::new(|| Box::new(|_| Some(named("pai-cloud.service")))),
        );
        let wait = std::time::Duration::from_secs(3);
        let serving = start(named("pai-skills.service"));
        // Nothing kept yet: not known.
        assert_eq!(asked(&asking, wait), None);
        // The forwarder's reading, past the voice's share: refused.
        keep(state.path(), &reading(Some(0.6))).unwrap();
        let got = asked(&asking, wait).unwrap();
        assert_eq!(got.used, Some(0.6));
        assert!(refuses(Some(&got), DEFAULT_SHARE, NOW).is_some());
        stop.store(true, std::sync::atomic::Ordering::Release);
        serving.join().unwrap();
        // pai-cloud gone: not known, let through.
        assert_eq!(asked(&asking, std::time::Duration::from_millis(300)), None);
        // A caller pai-cloud doesn't list is refused before it reads.
        stop.store(false, std::sync::atomic::Ordering::Release);
        let serving = start(named("pai-voice.service"));
        assert_eq!(asked(&asking, wait), None);
        stop.store(true, std::sync::atomic::Ordering::Release);
        serving.join().unwrap();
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
