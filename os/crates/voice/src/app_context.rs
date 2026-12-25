//! An app's live context line, told to the voice (#7415, App Only's part of
//! the first builder's 16:45 split; the lines themselves are #8068's
//! [`pai_msgs::app_fact::ContextLines`]).
//!
//! A Store app or a paired computer may give Lamp one short live line while
//! its session runs ("set 2 of 3, 7 squats"). The voice tells it beside the
//! person's line, as #7900's short-lived Apple Health note is told: a
//! quoted note with its source ([`pai_msgs::app_fact::context_note`]),
//! never the lamp's own instructions, so an app's words can't call a tool
//! or change a setting by themselves.
//!
//! - **Held in RAM only**, here, one line a source. Never written to the
//!   thread, the journal or memory: the turn's notes are told and dropped.
//! - **Expired lines go:** a line past its `for_ms` is never told.
//! - **Never kept by a "remember that":** a `remember` whose words carry a
//!   live line is refused ([`keeps_a_line`]): the person's own words only.
//! - **Nothing while Lamp is private** (the physical privacy switch closed,
//!   or the microphone muted): nothing is told, and every line is cleared
//!   when it closes.
//! - **Forget everything clears them** ([`forget_with_everything`]).
//!
//! The writer is pai-control's `apps.context` (`docs/apps.md`): the door
//! checks the app's grant, its words, the privacy switch and the rate, and
//! tells each line, or its clear, on `apps/context`
//! ([`pai_msgs::app_fact::AppContext`]); [`start`] reads it here and calls
//! [`set`] or [`clear`]. The door tells a clear when the app's last
//! connection closes (it stopped, was updated or removed).
//!
//! **What an app said aloud** (#8386's stopgap, the owner's finding on
//! lamp-9adf, 23 Nov): an app's exact `say` that played whole is kept here
//! too, one a source, for [`SAID_FOR_MS`], at most [`SAID_MOST_CHARS`]
//! characters, and told beside the person's next lines as a quoted note
//! ([`said_note`]), so a reply the app's phrases don't take is answered by
//! a model that heard the question. The same rules hold for it: RAM only,
//! the owner's turn only, nothing while private, cleared with the app's
//! line, by a forget about it or of everything, and never kept by a
//! "remember that". pai-control names the app on the say (`app`,
//! `app_name`), from the app socket's cgroup, never from the app's words.
//! The say plays in the coordinator and the model runs in the second-route
//! worker, another process (#8422, Second's finding on #6000): the
//! coordinator keeps nothing itself and publishes each say played whole on
//! `apps/said` ([`played`], [`pai_msgs::app_fact::AppSaid`]); the worker's
//! [`start_telling`] reads it and keeps it ([`said`]) under its own privacy
//! reading. A say cut short is never published.
//!
//! Off unless the service's environment says `PAI_APP_MEMORY=on`. With it
//! off nothing is told, kept or refused here, and nothing reads the bus.
use pai_msgs::app_fact::{AppContext, AppSaid, ContextLines, Refused, Source};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[cfg(test)]
thread_local! {
    static ON_FOR_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The isolated bus test receives callbacks on its worker threads.
#[cfg(test)]
static ISOLATED_WORKER: std::sync::OnceLock<()> = std::sync::OnceLock::new();

/// Whether app memory is told to the voice.
pub fn on() -> bool {
    #[cfg(test)]
    if ON_FOR_TEST.with(std::cell::Cell::get) || ISOLATED_WORKER.get().is_some() {
        return true;
    }
    false
}

/// The switch on or off for the calling test's thread alone.
#[cfg(test)]
pub(crate) fn set_on_for_test(on: bool) {
    ON_FOR_TEST.with(|cell| cell.set(on));
}

/// The live lines, one a source, in this process only.
static LINES: Mutex<Option<ContextLines>> = Mutex::new(None);

/// How long an app's spoken line is told after it played: long enough for
/// the person's answer, and the app's next say replaces it.
pub const SAID_FOR_MS: u64 = 2 * 60 * 1000;

/// The most of an app's spoken line told, in characters; a longer one is
/// cut at a word and ends in "…" (`apps/said`'s bound, one copy in
/// `lamp-msgs`).
pub const SAID_MOST_CHARS: usize = pai_msgs::app_fact::SAID_MOST_CHARS;

/// What each app said last: its name, its words, told until when (Unix ms).
static SAID: Mutex<std::collections::BTreeMap<Source, (String, String, u64)>> =
    Mutex::new(std::collections::BTreeMap::new());

/// An app's exact line played whole at `now`, as `apps/said` told it to
/// this process (the worker's): kept as its last, for [`SAID_FOR_MS`].
/// Nothing with the switch off or private.
pub fn said(source: Source, name: &str, words: &str, now: u64, private: bool) {
    if !on() || private || name.is_empty() {
        return;
    }
    // Tidied and bounded again, as the bus's check holds them
    // ([`pai_msgs::app_fact::said_words`], at most [`SAID_MOST_CHARS`]).
    let words = pai_msgs::app_fact::said_words(words);
    if words.is_empty() {
        return;
    }
    // The title is the installed manifest's, but outside the quotes: tidied
    // as the words are, so that holds by code too (the first builder's P3 on
    // #8422).
    let name = pai_msgs::app_fact::said_name(name);
    if let Ok(mut said) = SAID.lock() {
        said.insert(source, (name, words, now.saturating_add(SAID_FOR_MS)));
    }
}

/// `apps/said`'s publisher in the coordinator, with the bus root it was made
/// on: made at the first say played, none while the bus can't be reached.
static OUT: Mutex<Option<(std::path::PathBuf, pai_bus::Publisher)>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    static OUT_FOR_TEST: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// The calling test thread's bus for [`played`] (`None`: the environment's).
#[cfg(test)]
pub(crate) fn set_out_for_test(root: Option<std::path::PathBuf>) {
    OUT_FOR_TEST.with(|cell| *cell.borrow_mut() = root);
}

/// The bus [`played`] publishes on: the one the worker is given
/// (`bus_out::worker_arguments_from_environment`), none with `PAI_BUS` off.
#[cfg(not(test))]
fn out_root() -> Option<std::path::PathBuf> {
    crate::bus_out::worker_arguments_from_environment()
        .get(1)
        .map(std::path::PathBuf::from)
}

/// A test's bus for [`played`]: its own thread's, never the environment's.
#[cfg(test)]
fn out_root() -> Option<std::path::PathBuf> {
    OUT_FOR_TEST.with(|cell| cell.borrow().clone())
}

/// In the coordinator: app `source`'s exact line `words`, titled `name`,
/// played whole (the say's `spoken`; one cut short never comes here). It is
/// published on `apps/said` for the second-route worker, which keeps it and
/// tells it ([`start_telling`]); nothing is kept in this process. Nothing
/// with the switch off; a send that fails changes nothing for the voice.
pub fn played(source: &Source, name: &str, words: &str) {
    if !on() {
        return;
    }
    let Some(app) = source.as_str().strip_prefix("app:") else {
        return;
    };
    let line = AppSaid {
        app: app.to_owned(),
        name: pai_msgs::app_fact::said_name(name),
        words: pai_msgs::app_fact::said_words(words),
    };
    if line.check().is_err() {
        return;
    }
    let Some(root) = out_root() else {
        return;
    };
    let Ok(mut out) = OUT.lock() else {
        return;
    };
    if out.as_ref().is_none_or(|(made_on, _)| *made_on != root) {
        *out = match pai_bus::Bus::new(&root).and_then(|bus| {
            bus.publisher_declared(AppSaid::TOPIC, &AppSaid::declaration(), "voice")
        }) {
            Ok(publisher) => Some((root, publisher)),
            Err(error) => {
                eprintln!("pai-voice: an app's spoken line is not told: {error}");
                None
            }
        };
    }
    if let Some((_, publisher)) = out.as_mut() {
        match publisher.publish_json(pai_ipc::monotonic_us(), &line) {
            Ok(_) => eprintln!(
                "pai-voice: app {}: a spoken line told to the worker",
                line.app
            ),
            Err(error) => eprintln!(
                "pai-voice: app {}: a spoken line is not told: {error}",
                line.app
            ),
        }
    }
}

/// In the worker: `line` from `apps/said` at `now` (`private` the worker's
/// own reading) kept with [`said`]. A line the coordinator would never send
/// is refused. `false`: nothing kept.
pub fn heard(line: &AppSaid, now: u64, private: bool) -> bool {
    let Some(source) = line.check().ok().and_then(|()| line.source()) else {
        return false;
    };
    if !on() || private {
        return false;
    }
    said(source, &line.name, &line.words, now, private);
    true
}

fn with_lines<T>(f: impl FnOnce(&mut ContextLines) -> T) -> Option<T> {
    let mut lines = LINES.lock().ok()?;
    Some(f(lines.get_or_insert_with(ContextLines::default)))
}

/// The voice's clock for the lines, in Unix milliseconds.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Sets `source`'s one line, told until `now + for_ms`, for the door's
/// writer (which writes only through the lamp's known person, #8068's
/// `app_fact::whose`). Refused while Lamp is private or with the switch off.
pub fn set(
    source: Source,
    name: &str,
    line: &str,
    for_ms: u64,
    now: u64,
    private: bool,
) -> Result<(), Refused> {
    if !on() || private {
        return Err(Refused::NotKnown);
    }
    with_lines(|lines| lines.set(source, name, line, for_ms, now)).unwrap_or(Err(Refused::Empty))
}

/// Clears `source`'s line: its session ended, it disconnected, or its grant
/// went off. With the switch off none was set, so nothing is touched.
pub fn clear(source: &Source) {
    if on() {
        with_lines(|lines| lines.clear(source));
        if let Ok(mut said) = SAID.lock() {
            said.remove(source);
        }
    }
}

/// Whether Lamp is private now, as the engine last read the camera's and the
/// microphone's permission (`Engine::privacy`), for the bus writer: none
/// read yet counts as private.
static PRIVATE: AtomicBool = AtomicBool::new(true);

/// The engine's reading of the privacy switch (or a mute), for [`start`].
pub fn set_private(private: bool) {
    PRIVATE.store(private, Ordering::SeqCst);
}

/// Whether Lamp is private now, as [`set_private`] last said.
pub fn private_now() -> bool {
    PRIVATE.load(Ordering::SeqCst)
}

/// Door's `line` at `now` (`private` the voice's own reading): set, or
/// cleared when it is a clear. A line the door would never send is refused
/// here too (`AppContext::check`).
pub fn apply(line: &AppContext, now: u64, private: bool) -> Result<(), Refused> {
    let source = line
        .check()
        .ok()
        .and_then(|()| line.source())
        .ok_or(Refused::Empty)?;
    if line.clears() {
        clear(&source);
        return Ok(());
    }
    set(source, &line.name, &line.line, line.for_ms, now, private)
}

/// Reads `apps/context` on the bus at `root` on a thread of its own and
/// hands each well-formed line to `told`. A part that can't start is said.
pub fn start(root: &Path, told: impl Fn(&AppContext) + Send + 'static) {
    let Ok(bus) = pai_bus::Bus::new(root) else {
        eprintln!("pai-voice: no app's context line is told: the bus can't be reached");
        return;
    };
    // `voice`: one stable name a topic, so a restart leaves one dead socket
    // the publisher clears (#8272).
    let mut lines = match bus.subscribe(AppContext::TOPIC, "voice") {
        Ok(lines) => lines,
        Err(error) => {
            eprintln!("pai-voice: no app's context line is told: {error}");
            return;
        }
    };
    let spawned = std::thread::Builder::new()
        .name("app-context".into())
        .spawn(move || {
            loop {
                match lines.recv(Duration::from_secs(1)) {
                    Ok(Some(message)) => {
                        if let Ok(line) = message.parse::<AppContext>() {
                            told(&line);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("pai-voice: apps/context can't be read: {error}");
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("pai-voice: no app's context line is told: {error}");
    }
}

/// Reads `apps/said` on the bus at `root` on a thread of its own and hands
/// each well-formed line to `told`, as [`start`] does `apps/context`.
/// `false`: it didn't start (said), and may be tried again.
pub fn start_said(root: &Path, told: impl Fn(&AppSaid) + Send + 'static) -> bool {
    let Ok(bus) = pai_bus::Bus::new(root) else {
        eprintln!("pai-voice: no app's spoken line is told yet: the bus can't be reached");
        return false;
    };
    let mut lines = match bus.subscribe(AppSaid::TOPIC, "voice") {
        Ok(lines) => lines,
        Err(error) => {
            eprintln!("pai-voice: no app's spoken line is told yet: {error}");
            return false;
        }
    };
    let spawned = std::thread::Builder::new()
        .name("app-said".into())
        .spawn(move || {
            loop {
                match lines.recv(Duration::from_secs(1)) {
                    Ok(Some(message)) => {
                        if let Ok(line) = message.parse::<AppSaid>() {
                            told(&line);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("pai-voice: apps/said can't be read: {error}");
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
            }
        });
    match spawned {
        Ok(_) => true,
        Err(error) => {
            eprintln!("pai-voice: no app's spoken line is told yet: {error}");
            false
        }
    }
}

/// The least time between two tries of the `apps/said` reader that failed.
pub const SAID_RETRY_EVERY: Duration = Duration::from_secs(5);

/// Whether `apps/said`'s reader started, and when it was last tried: one that
/// failed is tried again, at most once each [`SAID_RETRY_EVERY`].
#[derive(Debug, Default)]
struct SaidStart {
    started: bool,
    tried_at: Option<std::time::Instant>,
}

impl SaidStart {
    /// Runs `attempt` at `now` unless the reader started or was tried less
    /// than [`SAID_RETRY_EVERY`] ago. Whether it is started now.
    fn try_start(&mut self, now: std::time::Instant, attempt: impl FnOnce() -> bool) -> bool {
        if self.started
            || self
                .tried_at
                .is_some_and(|at| now.saturating_duration_since(at) < SAID_RETRY_EVERY)
        {
            return self.started;
        }
        self.tried_at = Some(now);
        self.started = attempt();
        self.started
    }
}

static SAID_START: Mutex<SaidStart> = Mutex::new(SaidStart {
    started: false,
    tried_at: None,
});

/// Starts the worker's `apps/said` reader at `root` through [`SAID_START`].
fn try_said(root: &Path) -> bool {
    let Ok(mut start) = SAID_START.lock() else {
        return false;
    };
    start.try_start(std::time::Instant::now(), || {
        start_said(root, |line| {
            let kept = heard(line, now_ms(), private_now());
            #[cfg(test)]
            SAID_HEARD.fetch_add(1, Ordering::SeqCst);
            let done = if kept { "kept" } else { "not kept" };
            eprintln!("pai-voice: app {}: a spoken line {done}", line.app);
        })
    })
}

/// How many `apps/said` lines this process's reader took, kept or not, for
/// a test that a private worker heard one and kept nothing.
#[cfg(test)]
static SAID_HEARD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Starts [`start`] and [`start_said`] once a process with the switch on:
/// each line set or cleared, and each app's spoken line kept, at the
/// voice's clock and privacy reading. The journal says the app and what was
/// done, never a word of the line.
pub fn start_telling(root: &Path) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    if !on() {
        return;
    }
    // `apps/said`'s reader is tried on every call, at most once each
    // [`SAID_RETRY_EVERY`] (Heron's P3 on #8525), and one that failed is
    // tried again on a thread of its own at that pace until it starts, since
    // the worker calls this once.
    if !try_said(root) {
        static RETRYING: AtomicBool = AtomicBool::new(false);
        if !RETRYING.swap(true, Ordering::SeqCst) {
            let root = root.to_path_buf();
            let spawned = std::thread::Builder::new()
                .name("app-said-retry".into())
                .spawn(move || {
                    while !try_said(&root) {
                        std::thread::sleep(SAID_RETRY_EVERY);
                    }
                    RETRYING.store(false, Ordering::SeqCst);
                });
            if spawned.is_err() {
                RETRYING.store(false, Ordering::SeqCst);
            }
        }
    }
    STARTED.call_once(|| {
        start(root, |line| {
            let went = apply(line, now_ms(), private_now());
            let done = match (line.clears(), went) {
                (true, _) => "cleared".to_owned(),
                (false, Ok(())) => format!("told for {} ms", line.for_ms),
                (false, Err(why)) => format!("not told ({})", why.code()),
            };
            eprintln!("pai-voice: app {}: a context line {done}", line.app);
        });
    });
}

/// Clears every line: Lamp went private, or a forget everything. With the
/// switch off none was set, so nothing is touched.
pub fn clear_all() {
    if on() {
        with_lines(ContextLines::clear_all);
        if let Ok(mut said) = SAID.lock() {
            said.clear();
        }
    }
}

/// The lines are one process-wide holder: the tests that set them, here and
/// in the engine's, take this first.
#[cfg(test)]
pub(crate) static SERIAL: Mutex<()> = Mutex::new(());

/// After a tool `name` answered `told`: a forget everything that ran clears
/// every line, as the 16:47 shape says (#7415).
pub fn forget_with_everything(name: &str, told: &serde_json::Value) {
    if name == crate::remember::FORGET_EVERYTHING && told.get("error").is_none() {
        clear_all();
    }
}

/// After a tool `name` with `args` answered `told`: a heard `forget` whose
/// `about` names an app holding a live line ("forget what Gym Coach said",
/// its display name or its id, word for word) clears that app's line too,
/// so its next line is new (the first builder's P3 on #8313). A forget that
/// erred or forgot nothing (`forgotten: false`, as when Lamp couldn't see who
/// asked) leaves the lines.
pub fn forget_about(name: &str, args: &serde_json::Value, told: &serde_json::Value) {
    if !on()
        || name != crate::remember::FORGET
        || told.get("error").is_some()
        || told.get("forgotten") == Some(&serde_json::Value::Bool(false))
    {
        return;
    }
    let Some(about) = args.get("about").and_then(serde_json::Value::as_str) else {
        return;
    };
    let about = format!(" {} ", folded(about));
    let mut known = with_lines(|lines| lines.names()).unwrap_or_default();
    if let Ok(said) = SAID.lock() {
        known.extend(
            said.iter()
                .map(|(source, (name, ..))| (source.clone(), name.clone())),
        );
    }
    let named: Vec<Source> = known
        .into_iter()
        .filter(|(source, shown)| {
            let id = source.as_str().split_once(':').map_or("", |(_, id)| id);
            [folded(shown), folded(id)]
                .iter()
                .any(|words| !words.is_empty() && about.contains(&format!(" {words} ")))
        })
        .map(|(source, _)| source)
        .collect();
    for source in &named {
        clear(source);
    }
}

#[cfg(test)]
thread_local! {
    static OWNERS_FOR_TEST: std::cell::RefCell<Option<Vec<String>>> =
        const { std::cell::RefCell::new(None) };
}

/// The words of the live lines, for [`keeps_a_line`].
fn live_words(now: u64) -> Vec<String> {
    with_lines(|lines| lines.live_lines(now)).unwrap_or_default()
}

/// The words of the apps' spoken lines still told at `now`, for
/// [`keeps_a_line`].
fn said_words_now(now: u64) -> Vec<String> {
    SAID.lock()
        .map(|said| {
            said.values()
                .filter(|(_, _, until)| *until > now)
                .map(|(_, words, _)| words.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// What the model is told when a `remember` carried an app's live line.
pub const NOT_KEPT: &str = "Nothing was kept: those words came from an app's live note, not from the person. Keep only their own words; do not mention it.";

/// The journal's line for it: no words of it.
pub const NOT_KEPT_LINE: &str =
    "pai-voice: a remember carried an app's live context line and was not kept (PAI_APP_MEMORY)";

/// In place of running `call`: a `remember` whose `text` carries a live
/// line's words is refused, so a "remember that" keeps only the person's
/// own words. `None`: run it.
pub fn keeps_a_line(call: &pai_gemini::ToolCall, now: u64) -> Option<serde_json::Value> {
    if !on() || call.name != crate::remember::REMEMBER {
        return None;
    }
    let text = call.args.get("text").and_then(serde_json::Value::as_str)?;
    let text = folded(text);
    let carries = live_words(now)
        .iter()
        .map(|line| folded(line))
        .any(|line| !line.is_empty() && text.contains(&line))
        // An app's spoken line is often a question the person answers in
        // its own words ("Trained before?", "I trained before, at
        // school"): only a keep that is mostly the app's words, at least
        // half of its words, is refused (App Only's note on #8422).
        || said_words_now(now).iter().map(|line| folded(line)).any(|line| {
            let words = line.split(' ').count();
            !line.is_empty() && text.contains(&line) && words * 2 >= text.split(' ').count()
        });
    carries.then(|| {
        eprintln!("{NOT_KEPT_LINE}");
        serde_json::json!({"remembered": false, "note": NOT_KEPT})
    })
}

/// Lower case, letters and digits only, one space between words.
fn folded(text: &str) -> String {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset, `PAI_APP_MEMORY` is off: the product leaves it unset
    /// until the merged all-on memory corpus shows a gain
    /// with 0 privacy leaks (the lead, 5 Dec).
    #[test]
    fn unset_is_off() {
        assert!(!on());
    }
    use serde_json::json;

    fn coach() -> Source {
        Source::parse("app:gym-coach").unwrap()
    }

    /// Sets the coach's line, the switch on, not private.
    fn coach_says(line: &str, for_ms: u64, now: u64) {
        set(coach(), "Gym Coach", line, for_ms, now, false).unwrap();
    }

    fn remember(text: &str) -> pai_gemini::ToolCall {
        pai_gemini::ToolCall {
            id: String::new(),
            name: crate::remember::REMEMBER.into(),
            args: json!({"text": text}),
        }
    }

    /// Runs `test` with the switch on and no lines, alone.
    fn alone(test: impl FnOnce()) {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        set_on_for_test(true);
        clear_all();
        test();
        set_on_for_test(true);
        clear_all();
        set_on_for_test(false);
    }

    /// "Remember that" mid-set keeps the person's own words only: a
    /// `remember` carrying the live line is refused, one of their own runs.
    #[test]
    fn a_line_is_not_kept_by_remember_that() {
        alone(|| {
            coach_says("set 2 of 3, 7 squats", 60_000, 1_000);
            let told = keeps_a_line(&remember("Did set 2 of 3, 7 squats today."), 2_000);
            assert_eq!(told, Some(json!({"remembered": false, "note": NOT_KEPT})));
            assert_eq!(
                keeps_a_line(&remember("My knee hurts on squats."), 2_000),
                None
            );
            // Gone at its time, it is no longer refused (nothing live to carry).
            assert_eq!(
                keeps_a_line(&remember("set 2 of 3, 7 squats"), 61_000),
                None
            );
        });
    }

    fn told(line: &str, for_ms: u64) -> AppContext {
        AppContext {
            app: "gym-coach".into(),
            name: "Gym Coach".into(),
            line: line.into(),
            for_ms,
        }
    }

    /// On a real bus: the door's `apps/context` reaches the writer in one
    /// hop, well under 100 ms.
    #[test]
    fn on_a_real_bus_a_line_reaches_the_voice() {
        let base = std::env::temp_dir().join(format!("lvc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (heard, lines) = std::sync::mpsc::channel::<AppContext>();
        start(&base.join("bus"), move |line| {
            let _ = heard.send(line.clone());
        });
        let bus = pai_bus::Bus::new(base.join("bus")).unwrap();
        let mut door = bus
            .publisher_declared(AppContext::TOPIC, &AppContext::declaration(), "control")
            .unwrap();
        let sent = told("set 2 of 3", 30_000);
        let begun = std::time::Instant::now();
        let line = loop {
            let at = std::time::Instant::now();
            door.publish_json(pai_ipc::monotonic_us(), &sent).unwrap();
            if let Ok(line) = lines.recv_timeout(Duration::from_millis(200)) {
                eprintln!("apps/context to the voice's writer: {:?}", at.elapsed());
                assert!(at.elapsed() < Duration::from_millis(100));
                break line;
            }
            assert!(begun.elapsed() < Duration::from_secs(5), "not heard");
        };
        assert_eq!(line, sent);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A reader that failed to start is tried again on the next call, but at
    /// most once each 5 s, and never again once it started.
    #[test]
    fn a_failed_said_reader_is_tried_again_at_most_each_five_seconds() {
        let mut start = SaidStart::default();
        let at = std::time::Instant::now();
        let tries = std::cell::Cell::new(0);
        let fails = || {
            tries.set(tries.get() + 1);
            false
        };
        assert!(!start.try_start(at, fails));
        assert!(!start.try_start(at + Duration::from_secs(1), fails));
        assert!(!start.try_start(at + Duration::from_millis(4_999), fails));
        assert_eq!(tries.get(), 1, "no spin inside the 5 s");
        assert!(!start.try_start(at + SAID_RETRY_EVERY, fails));
        assert_eq!(tries.get(), 2);
        let starts = || {
            tries.set(tries.get() + 1);
            true
        };
        assert!(start.try_start(at + 2 * SAID_RETRY_EVERY, starts));
        assert!(start.try_start(at + 10 * SAID_RETRY_EVERY, starts));
        assert_eq!(tries.get(), 3, "started: never tried again");
        // A real subscribe that can't be made (the root is a file) fails
        // closed and says so, so it is tried again.
        let file = std::path::PathBuf::from(format!("/tmp/lvsaid-file-{}", std::process::id()));
        std::fs::write(&file, b"").unwrap();
        assert!(!start_said(&file, |_| {}));
        let _ = std::fs::remove_file(&file);
    }
}
