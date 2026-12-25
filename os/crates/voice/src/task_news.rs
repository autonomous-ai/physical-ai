//! What came of a job somebody typed in the app, answered there (`docs/tasks.md`,
//! "Telling the person").
//!
//! A job asked for aloud is told by the brain (`pai-mind`, contract 0.261), and
//! nothing here says one. A thread of the voice's own reads the tasks part
//! ([`crate::agent_tasks`]) while a typed job is open, and gives what came of it
//! to `crate::messages`, once. What was given is kept in a file, so a restart
//! gives nothing twice.
//!
//! On whenever the tasks part is ([`crate::agent_tasks::ENVIRONMENT`]).
//! `PAI_TASKS_TOLD` names the file of what was told, [`DEFAULT_TOLD`]
//! unless set.
//!
//! Tasks marked `no_news` stay available to explicit task reads and their
//! delivery bridge, but never become unsolicited news here, including progress.
use crate::skill_words::{NewsWords, fill};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// The file of what was told.
pub const TOLD_ENVIRONMENT: &str = "PAI_TASKS_TOLD";
pub const DEFAULT_TOLD: &str = "/var/lib/pai/voice/tasks-told";
/// How often the tasks part is read.
const READ_EVERY: Duration = Duration::from_secs(10);
/// Each request to the tasks part, connecting included.
const ASK_DEADLINE: Duration = Duration::from_millis(1_500);
/// News older than this is not told unasked: the day it belonged to is over.
const OLDEST_MS: u64 = 12 * 3_600_000;
/// Within this the work has "just" finished; after it, it finished earlier.
const JUST_MS: u64 = 10 * 60_000;
/// The most of an agent's answer put before the model.
pub(crate) const MOST_ANSWER_CHARS: usize = 1_200;
/// The most of the task's own words.
pub(crate) const MOST_TASK_CHARS: usize = 300;
/// When a note is too long, the task's words are cut to this many first:
/// the person knows their task from a few words, and the gist is in the
/// answer. With a task of 300 characters the note kept 163 bytes of a
/// long answer; on lamp-4ace on 2026-10-15 at 08:02 the lamp then told a
/// 300-word story as only "the rest is waiting on your computer" (#757).
const TASK_CHARS_KEPT_FIRST: usize = 100;
/// At most this many finished tasks are given in one text.
pub const TOGETHER_MOST: usize = 3;
/// Nothing said by or to the lamp for this long before news is told.
pub const QUIET_US: u64 = 15_000_000;
/// The pause a line of the voice's own waits for, asked `at_pause`, after someone
/// spoke: nobody heard speaking for this long, and the turn over as long,
/// as a due reminder waits (`coordinator::reminder_quiet`).
pub const PAUSE_US: u64 = 1_000_000;
/// After the lamp's own words, news waits this long with nobody starting:
/// 1 s after the lamp stops is the person's turn to answer it, not a pause
/// (someone answering begins 0.2 to 1.5 s after), and a friend with news
/// lets them have it (the first builder on #1161).
pub const AFTER_LAMP_US: u64 = 3_000_000;
/// Speech heard this soon after the lamp's own words stop is their tail,
/// not someone starting: the detector fires on the lamp's own cancelled
/// voice, and the microphone took up to 270 ms to fall back to its floor
/// after a reply (`duplex-listening.md`). The duplex mask's wait before it
/// hears anyone in the clear (`Hearing::clear_after_blocks`, 10 ms each).
pub const PAI_TAIL_US: u64 =
    pai_audio::duplex::Hearing::EVALUATED.clear_after_blocks as u64 * 10_000;

/// Whether it is quiet enough now (`now_us`) to tell news: [`QUIET_US`]
/// since the last talk: the lamp's words, a person's, or any speech (`last_turn_us`); or, `at_pause`,
/// the first pause: [`PAUSE_US`] since the turn, with nobody heard speaking
/// for as long (`speech_paused`, as the coordinator judges it for a
/// reminder), and, unless anyone's speech (`last_speech_us`) was heard past
/// the tail of the lamp's own words (`lamp_spoke_us`, [`PAI_TAIL_US`]),
/// [`AFTER_LAMP_US`] since them.
pub fn quiet_for_news(
    at_pause: bool,
    now_us: u64,
    last_turn_us: u64,
    lamp_spoke_us: Option<u64>,
    last_speech_us: u64,
    speech_paused: bool,
) -> bool {
    let since_turn = now_us.saturating_sub(last_turn_us);
    if !at_pause {
        return since_turn >= QUIET_US;
    }
    let after_the_lamp = lamp_spoke_us.is_none_or(|spoke| {
        spoke.saturating_add(PAI_TAIL_US) < last_speech_us
            || now_us.saturating_sub(spoke) >= AFTER_LAMP_US
    });
    speech_paused && since_turn >= PAUSE_US && after_the_lamp
}

/// One piece of news, ready to tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct News {
    /// The tasks part's store, task and observation (or `hand-over`): what
    /// is told once.
    pub key: String,
    /// The note the model is given.
    pub note: String,
}

/// The file of what was told.
pub fn told_file() -> PathBuf {
    pai_env::var_os(TOLD_ENVIRONMENT)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from(DEFAULT_TOLD))
}

/// Keep `key` as told.
pub fn keep_told(file: &Path, key: &str) {
    let kept = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|mut file| writeln!(file, "{key}"));
    if let Err(error) = kept {
        eprintln!(
            "pai-voice: task news told, not kept in {}: {error}",
            file.display()
        );
    }
}

/// The store, task and observation that the news `key` tells
/// (`<store>:<task>:<observation>`); none for a hand-over or progress.
fn observation_of(key: &str) -> Option<(&str, u64, u64)> {
    let mut fields = key.rsplitn(3, ':');
    let observation = fields.next()?.parse().ok()?;
    let task = fields.next()?.parse().ok()?;
    Some((fields.next()?, task, observation))
}

/// What became of one `told` for the tasks part.
#[derive(Debug, PartialEq, Eq)]
enum Sent {
    /// Taken, taken before, or of nothing the tasks part still keeps: never
    /// sent again.
    Done,
    /// It couldn't be reached, or stayed busy: sent again at the next pass.
    Again,
}

/// How many times [`send_told`] reads the store and sends again in one pass,
/// while the tasks part changed in between or was busy.
const TOLD_TRIES: usize = 3;
/// Tell the tasks part in `directory`, on its trusted socket, that the news
/// `key` of a task's observation was heard (#1390): with
/// `pai-tasks serve --close-told` the harness the lamp started for it is
/// then closed. The model says the news in its own words, so no text is
/// claimed, as `claim_speech` would. News of another store than the one
/// kept now is of a task gone.
fn send_told(directory: &Path, key: &str) -> Sent {
    let Some((store, id, observation_id)) = observation_of(key) else {
        return Sent::Done;
    };
    for _ in 0..TOLD_TRIES {
        let Some(status) = ask(&directory.join("request.sock"), &json!({"op":"status"})) else {
            return Sent::Again;
        };
        if status["store_id"] != json!(store) {
            return Sent::Done;
        }
        let (Some(revision), Some(session)) = (
            status["revision"].as_u64(),
            status["summary"]["session_id"].as_str(),
        ) else {
            return Sent::Again;
        };
        let line = json!({"op":"told","guard":{"store_id":store,"revision":revision,
            "request_id":format!("voice-told-{id}-{observation_id}-{revision}")},
            "id":id,"observation_id":observation_id,"session_id":session});
        let Some(answer) = crate::tools::exchange_up_to(
            &directory.join("voice.sock"),
            &line,
            ASK_DEADLINE,
            crate::tools::MAX_TASKS_ANSWER_BYTES,
        ) else {
            return Sent::Again;
        };
        if answer["ok"] == json!(true) || answer["error"] == json!("already_told") {
            return Sent::Done;
        }
        // Changed since the read, not sure it was kept, or the tasks part
        // restarted in between (a new session) or was not taking requests:
        // read again. One kept meanwhile is then `already_told`.
        let code = answer["error"].as_str().unwrap_or_default();
        if ![
            "conflict",
            "uncertain",
            "busy",
            "timeout",
            "stale_session",
            "unavailable",
        ]
        .contains(&code)
        {
            eprintln!("pai-voice: the tasks part did not take the news heard ({key}): {code}");
            return Sent::Done;
        }
    }
    Sent::Again
}

/// Whether `key` is in the file of what was told: news told unasked, or
/// heard when the person asked.
pub(crate) fn was_told(file: &Path, key: &str) -> bool {
    read_told(file).contains(key)
}

fn read_told(file: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(file)
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// News for the answers to texts from the Autonomous app (#1673,
/// `crate::messages`): what there is now that the file says was not told,
/// read on a thread of its own every [`READ_EVERY`], so that a text never
/// waits on the tasks part. A reply that gives it keeps it as told, and the
/// voice's own reader, which reads the file at each pass, then lets it go
/// rather than telling it aloud after. Within one pass of that reader the
/// two can still both tell it.
pub struct ForTexts {
    directory: PathBuf,
    told_file: PathBuf,
    /// The tasks asked for by text ([`typed_file`]): only their news is
    /// given in a text.
    typed_file: PathBuf,
    read: Arc<Mutex<Vec<News>>>,
    stopping: Arc<AtomicBool>,
}

/// The tasks asked for and started by text in this process (#1673),
/// `<store>:<task>` each: only their news is given in a text, and the rest
/// is told at the lamp as before (the first builder, 19 Oct: another
/// person's work must not reach the owner's phone). Kept in [`typed_file`]
/// too, for a worker started again.
static TYPED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// The file of the tasks asked for by text, beside the file of what was told.
pub fn typed_file() -> PathBuf {
    told_file().with_file_name("tasks-typed")
}

/// Keep task `id` of `store` as one asked for and started by text.
pub fn keep_typed(store: &str, id: u64) {
    let task = format!("{store}:{id}");
    if let Ok(mut typed) = TYPED.lock() {
        typed.insert(task.clone());
    }
    let file = typed_file();
    let kept = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .and_then(|mut file| writeln!(file, "{task}"));
    if let Err(error) = kept {
        eprintln!(
            "pai-voice: a task asked for by text, not kept in {}: {error}",
            file.display()
        );
    }
}

/// Whether the news `key` (`<store>:<task>:<what>`) is of a task asked for
/// by text: in this process, or in `file`.
pub fn is_typed(key: &str, file: &Path) -> bool {
    let Some((task, _)) = key.rsplit_once(':') else {
        return false;
    };
    TYPED.lock().is_ok_and(|typed| typed.contains(task)) || read_told(file).contains(task)
}

impl Drop for ForTexts {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Relaxed);
    }
}

impl ForTexts {
    /// For the tasks part at `place`, keeping what is given in the voice's
    /// file of what was told; none if its thread can't start.
    pub fn for_tasks(place: &crate::agent_tasks::Place) -> Option<Self> {
        Self::start(&place.directory, told_file(), typed_file(), boot_clock)
    }

    /// Read the tasks part in `directory`, keeping what is given in
    /// `told_file`, on the clock `clock` reads.
    pub fn start(
        directory: &Path,
        told_file: PathBuf,
        typed_file: PathBuf,
        clock: fn() -> Option<BootClock>,
    ) -> Option<Self> {
        let read = Arc::new(Mutex::new(Vec::new()));
        let stopping = Arc::new(AtomicBool::new(false));
        {
            let socket = directory.join("request.sock");
            let (file, read, stopping) = (told_file.clone(), read.clone(), stopping.clone());
            std::thread::Builder::new()
                .name("pai-voice-text-news".into())
                .spawn(move || {
                    while !stopping.load(Ordering::Relaxed) {
                        if let Some(now) = clock() {
                            let news =
                                read_once(&socket, &now, &read_told(&file), &BTreeSet::new());
                            if let Ok(mut read) = read.lock() {
                                *read = news;
                            }
                        }
                        // In short steps, so that letting this go ends it soon.
                        let next = Instant::now() + READ_EVERY;
                        while Instant::now() < next && !stopping.load(Ordering::Relaxed) {
                            std::thread::sleep(Duration::from_millis(100));
                        }
                    }
                })
                .ok()?;
        }
        Some(Self {
            directory: directory.to_path_buf(),
            told_file,
            typed_file,
            read,
            stopping,
        })
    }

    /// The news not told yet, at most [`TOGETHER_MOST`]: the last read,
    /// less what the file says was told since. Never waits on the tasks
    /// part.
    pub fn untold(&self) -> Vec<News> {
        let told = read_told(&self.told_file);
        let Ok(read) = self.read.lock() else {
            return Vec::new();
        };
        read.iter()
            .filter(|news| !told.contains(&news.key) && is_typed(&news.key, &self.typed_file))
            .take(TOGETHER_MOST)
            .cloned()
            .collect()
    }

    /// The news `keys`, given in a reply: kept as told at once, and the
    /// tasks part told so once, on a thread of its own (with
    /// `pai-tasks serve --close-told` the harness its task started is then
    /// closed, as for news heard, #1390).
    pub fn given(&self, keys: &[String]) {
        for key in keys {
            keep_told(&self.told_file, key);
        }
        if let Ok(mut read) = self.read.lock() {
            read.retain(|news| !keys.contains(&news.key));
        }
        let (directory, keys) = (self.directory.clone(), keys.to_vec());
        let _ = std::thread::Builder::new()
            .name("pai-voice-text-news-told".into())
            .spawn(move || {
                for key in keys {
                    let _ = send_told(&directory, &key);
                }
            });
    }
}

/// The boot and its clock as the tasks part keeps them (`CLOCK_BOOTTIME`,
/// which `/proc/uptime` reads).
#[derive(Clone, Debug)]
pub struct BootClock {
    pub boot_id: String,
    pub ms: u64,
}

fn boot_clock() -> Option<BootClock> {
    let boot_id = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    let uptime = std::fs::read_to_string("/proc/uptime").ok()?;
    let seconds: f64 = uptime.split_whitespace().next()?.parse().ok()?;
    Some(BootClock {
        boot_id: boot_id.trim().to_owned(),
        ms: (seconds * 1_000.0) as u64,
    })
}

fn ask(socket: &Path, line: &Value) -> Option<Value> {
    crate::tools::exchange_up_to(
        socket,
        line,
        ASK_DEADLINE,
        crate::tools::MAX_TASKS_ANSWER_BYTES,
    )
    .filter(|answer| answer["ok"] == json!(true))
}

/// Immutable task metadata, either a list item or a `get_task` answer.
/// Older Tasks builds omit it; only an explicit boolean true opts out.
fn no_news(task: &Value) -> bool {
    task["no_news"].as_bool() == Some(true) || task["task"]["no_news"].as_bool() == Some(true)
}

/// Every piece of news there is now that has not been told or offered.
fn read_once(
    socket: &Path,
    now: &BootClock,
    told: &BTreeSet<String>,
    offered: &BTreeSet<String>,
) -> Vec<News> {
    // Read once there is news to put in words, not at each look.
    let words = std::cell::LazyCell::new(NewsWords::built_in);
    let mut news = Vec::new();
    let mut after = 0;
    loop {
        let Some(page) = ask(socket, &json!({"op":"list","after_id":after})) else {
            return news;
        };
        let store = page["store_id"].as_str().unwrap_or_default().to_owned();
        for item in page["items"].as_array().into_iter().flatten() {
            if no_news(item) {
                continue;
            }
            let Some(id) = item["id"].as_u64() else {
                continue;
            };
            // Work the person said yes to that went into one of their
            // earlier sessions (pai-tasks' `serve --reply-named`, #5535):
            // which one is told at once, so a wrong one is heard (the
            // Reviewer-lead's P2 on #5784 at 71bf964baa). Its finish is
            // news of its own, below.
            if let Some(session) = joined_hand_over(item, now) {
                let key = format!("{store}:{id}:joined");
                if !told.contains(&key)
                    && !offered.contains(&key)
                    && let Some(task) = ask(socket, &json!({"op":"get_task","id":id}))
                    && !no_news(&task)
                    && let Some(note) = note_joined(&words, &task, session)
                {
                    news.push(News { key, note });
                }
            }
            // A start that timed out, still being checked (pai-tasks'
            // `start_checking`, #8170): said as being checked, never as
            // failed, and once settled told by what became of it.
            if checking_hand_over(item, now) {
                let key = format!("{store}:{id}:checking");
                if !told.contains(&key)
                    && !offered.contains(&key)
                    && let Some(task) = ask(socket, &json!({"op":"get_task","id":id}))
                    && !no_news(&task)
                    && !crate::made_skill::is_brief(task["text"].as_str().unwrap_or_default())
                    && let Some(note) = note_checking(&words, &task)
                {
                    news.push(News { key, note });
                }
                continue;
            }
            // Work the person said yes to that never reached its agent is
            // news too: the lamp said it was handing it over.
            if let Some(failed) = failed_hand_over(item, now) {
                // A hand-over the person stopped (`crate::task_asked`): its
                // stop line was said, so it is never told as one that failed.
                if crate::task_asked::says_stopped_by_person(&item["dispatch"]) {
                    continue;
                }
                let key = format!("{store}:{id}:hand-over");
                // The computer has no such folder, or the engine isn't
                // signed in on it: pai-tasks says so only with `serve
                // --folder-missing` (#2840) and `serve --engines-ready`
                // (openharness#1788).
                let code = told_code(
                    item["dispatch"]["code"].as_str(),
                    item["dispatch"]["finished"]["monotonic_ms"].as_u64(),
                );
                if !told.contains(&key)
                    && !offered.contains(&key)
                    && let Some(task) = ask(socket, &json!({"op":"get_task","id":id}))
                    && !no_news(&task)
                    // A make handed to the lamp's agent
                    // (`PAI_MAKE_SKILL_AGENT`): the voice says what became
                    // of it, never this news.
                    && !crate::made_skill::is_brief(task["text"].as_str().unwrap_or_default())
                    && let Some(note) = note_failed(&words, &task, failed, code)
                {
                    news.push(News { key, note });
                }
                continue;
            }
            if item["observations"].as_u64().unwrap_or(0) == 0 {
                continue;
            }
            let Some(task) = ask(socket, &json!({"op":"get_task","id":id})) else {
                continue;
            };
            if no_news(&task) {
                continue;
            }
            let Some((observation_id, age_ms)) = newest_settled(&task, now) else {
                continue;
            };
            let key = format!("{store}:{id}:{observation_id}");
            // A skill's brief handed over before the lamp made skills
            // itself: its answer is files, never read out.
            if crate::made_skill::is_brief(task["text"].as_str().unwrap_or_default()) {
                continue;
            }
            if told.contains(&key) || offered.contains(&key) || age_ms > OLDEST_MS {
                continue;
            }
            let Some(observation) = ask(
                socket,
                &json!({"op":"get_observation","id":id,"observation_id":observation_id}),
            ) else {
                continue;
            };
            let mut data = observation["data"].clone();
            // Work the person stopped ends quietly: its stop line was
            // said already (`crate::task_asked`).
            if crate::task_asked::says_stopped_by_person(&data) {
                continue;
            }
            // The watch follows an idle answer and keeps the end the agent
            // went on to; Harness gives that answer with the earlier one at
            // its front (lamp-75c9, 2026-10-16, "…once it finishes.done"),
            // which was told already: only what came after is news.
            if let Some(earlier) = earlier_idle(&task, observation_id).and_then(|earlier_id| {
                ask(
                    socket,
                    &json!({"op":"get_observation","id":id,"observation_id":earlier_id}),
                )
            }) && let Some(rest) = went_on(
                earlier["data"]["answer"].as_str().unwrap_or_default(),
                data["answer"].as_str().unwrap_or_default(),
            ) {
                data["answer"] = json!(rest);
            }
            if let Some(note) = note(&words, &task, &data, age_ms) {
                news.push(News { key, note });
            }
        }
        match page["next_after_id"].as_u64() {
            Some(next) if next > after => after = next,
            _ => return news,
        }
    }
}

/// The newest observation before `observation_id` in which the task's agent
/// had finished with an answer: what a later answer may begin with.
fn earlier_idle(task: &Value, observation_id: u64) -> Option<u64> {
    task["observations"]
        .as_array()?
        .iter()
        .filter(|observation| observation["state"].as_str() == Some("idle"))
        .filter_map(|observation| observation["id"].as_u64())
        .filter(|id| *id < observation_id)
        .max()
}

/// What `answer` says after `earlier`, when it begins with it: the part of
/// the agent's answer that is new. None when it does not, or adds nothing.
fn went_on<'a>(earlier: &str, answer: &'a str) -> Option<&'a str> {
    let earlier = earlier.trim();
    let rest = answer.trim_start().strip_prefix(earlier)?.trim();
    (!earlier.is_empty() && !rest.is_empty()).then_some(rest)
}

/// The task's newest observation in which its agent had finished, stopped,
/// or stopped to ask, and how long ago it was seen: only one seen in this
/// boot can be dated.
fn newest_settled(task: &Value, now: &BootClock) -> Option<(u64, u64)> {
    task["observations"]
        .as_array()?
        .iter()
        .filter(|observation| {
            matches!(
                observation["state"].as_str(),
                Some("idle" | "needs-input" | "stopped" | "failed")
            )
        })
        .filter_map(|observation| {
            let seen = &observation["observed"];
            (seen["boot_id"].as_str() == Some(now.boot_id.as_str())).then_some(())?;
            Some((
                observation["id"].as_u64()?,
                now.ms.saturating_sub(seen["monotonic_ms"].as_u64()?),
            ))
        })
        .max_by_key(|(id, _)| *id)
}

/// Whether a task the person said yes to failed to reach its agent within
/// the last [`JUST_MS`] of this boot: `false` when it surely did not start,
/// `true` when it may have.
fn failed_hand_over(item: &Value, now: &BootClock) -> Option<bool> {
    let dispatch = &item["dispatch"];
    let unsure = match dispatch["state"].as_str()? {
        "not_sent" => false,
        // Still being checked (#8170): never a failure ([`checking_hand_over`]).
        "uncertain" if dispatch["code"].as_str() == Some(START_CHECKING) => return None,
        "uncertain" => true,
        // Said yes to, then never sent before its queued life ended
        // (`expired`, #8601, El's P2 on #8666: a task behind held ones in
        // the queue): told once as one that did not reach its agent. A
        // prepared task never said yes to expires too, and stays unsaid
        // (no `confirmed`, below).
        "invalidated" if dispatch["code"].as_str() == Some(EXPIRED) => false,
        // Said yes to, still queued when pai-tasks restarted (an update),
        // so never sent (`restart`): told once the same way. Only when the
        // yes was in this boot as well: across a reboot how long ago it was
        // asked is not known, and "just now" could be hours late. And only
        // when the yes is at most a queued life plus "just now" old
        // ([`YES_MS`]): a pai-tasks that stayed down for hours (its start
        // limit) and came back in the same boot ends the task at that late
        // start, and it is not told then. A task that was being sent at the
        // restart is `uncertain`, above.
        "invalidated"
            if dispatch["code"].as_str() == Some(RESTART)
                && dispatch["confirmed"]["boot_id"].as_str() == Some(now.boot_id.as_str())
                && dispatch["confirmed"]["monotonic_ms"]
                    .as_u64()
                    .is_some_and(|ms| now.ms.saturating_sub(ms) <= YES_MS) =>
        {
            false
        }
        _ => return None,
    };
    if dispatch["confirmed"].is_null() {
        return None;
    }
    let finished = &dispatch["finished"];
    (finished["boot_id"].as_str() == Some(now.boot_id.as_str())
        && now.ms.saturating_sub(finished["monotonic_ms"].as_u64()?) <= JUST_MS)
        .then_some(unsure)
}

/// pai-tasks' code for a task past its life before it was sent
/// (`pai_tasks::engine`'s `tick`).
const EXPIRED: &str = "expired";

/// pai-tasks' code for work a restart of it ended (`Engine::open`): a
/// queued task is `invalidated`, one being sent `uncertain`.
const RESTART: &str = "restart";

/// pai-tasks' queued life (`pai_tasks::engine::QUEUED_MS`, never linked
/// here; a test keeps the two the same).
const QUEUED_MS: u64 = 30 * 60_000;

/// The oldest yes a task that a restart ended is told for: a task waits in
/// the queue at most [`QUEUED_MS`], and it is told within [`JUST_MS`] of
/// the restart.
const YES_MS: u64 = QUEUED_MS + JUST_MS;

/// pai-tasks' code for a new start that timed out and is being checked
/// (#8170): its dispatch stays `uncertain`, and it is never sent again.
const START_CHECKING: &str = "start_checking";

/// Whether a task the person said yes to is a start that timed out, being
/// checked (#8170), ended within the last [`JUST_MS`] of this boot.
fn checking_hand_over(item: &Value, now: &BootClock) -> bool {
    let dispatch = &item["dispatch"];
    let finished = &dispatch["finished"];
    dispatch["state"].as_str() == Some("uncertain")
        && dispatch["code"].as_str() == Some(START_CHECKING)
        && !dispatch["confirmed"].is_null()
        && finished["boot_id"].as_str() == Some(now.boot_id.as_str())
        && finished["monotonic_ms"]
            .as_u64()
            .is_some_and(|ms| now.ms.saturating_sub(ms) <= JUST_MS)
}

/// A start being checked ([`checking_hand_over`]), fitted to one written
/// turn as a failed one is ([`note_failed`]).
fn note_checking(words: &NewsWords, task: &Value) -> Option<String> {
    let (asked, _) = quoted(asked_text(task)?, MOST_TASK_CHARS);
    let who = who(task);
    fitted(&asked, "", false, |asked, _, _| {
        unprompted(&fill(&words.checking, &[("asked", asked), ("who", who)]))
    })
}

/// The earlier session of the person's that a task they said yes to went
/// into within the last [`JUST_MS`] of this boot, as pai-tasks keeps it
/// (`dispatch.joined`: its `name`, its first `ask`); none for a new
/// session, or one the router chose, which keep none.
fn joined_hand_over<'a>(item: &'a Value, now: &BootClock) -> Option<&'a Value> {
    let dispatch = &item["dispatch"];
    if dispatch["state"].as_str()? != "accepted"
        || dispatch["confirmed"].is_null()
        || !dispatch["joined"].is_object()
    {
        return None;
    }
    let finished = &dispatch["finished"];
    (finished["boot_id"].as_str() == Some(now.boot_id.as_str())
        && now.ms.saturating_sub(finished["monotonic_ms"].as_u64()?) <= JUST_MS)
        .then_some(&dispatch["joined"])
}

/// The most of a joined session's name or first ask quoted in its note:
/// pai-tasks keeps 80 characters of an ask.
const MOST_SESSION_CHARS: usize = 80;

/// Which earlier session a task went into ([`joined_hand_over`]), fitted
/// to one written turn: by its name, or, with none, by what it was first
/// asked; none with neither.
fn note_joined(words: &NewsWords, task: &Value, session: &Value) -> Option<String> {
    let (asked, _) = quoted(asked_text(task)?, MOST_TASK_CHARS);
    let who = who(task);
    let said = |key: &str| {
        session[key]
            .as_str()
            .map(|text| quoted(text, MOST_SESSION_CHARS).0)
            .filter(|text| !text.is_empty())
    };
    let (line, slot, value) = match (said("name"), said("ask")) {
        (Some(name), _) => (&words.joined, "session", name),
        (None, Some(ask)) => (&words.joined_asked, "earlier", ask),
        (None, None) => return None,
    };
    // Closed, and reopened for it (pai-tasks):
    // said so, and whether its earlier conversation came back.
    let reopened = match session["resumed"].as_bool() {
        Some(true) => Some(&words.joined_reopened),
        Some(false) => Some(&words.joined_fresh),
        None => None,
    };
    fitted(&asked, "", false, |asked, _, _| {
        let said = fill(
            line,
            &[("asked", asked), ("who", who), (slot, value.as_str())],
        );
        unprompted(&match reopened {
            Some(reopened) => format!("{said} {reopened}"),
            None => said,
        })
    })
}

/// pai-tasks' code for a task refused at once because its agent is not the
/// lamp's default now (`pai_tasks::direct::NOT_DEFAULT`; pai-tasks is
/// only a dev-dependency here, so a test holds the two the same).
const NOT_DEFAULT_CODE: &str = "agent_not_lamp_default";
/// pai-tasks' last words for a task its agent switch ended
/// (`pai_tasks::direct::SWITCHED`, held the same by a test).
const SWITCHED_WORDS: &str =
    "This task ended because the lamp switched to another agent. Please ask again.";
/// pai-tasks' last words for a task whose stop it could not resolve in
/// time, ended `failed` with its end unknown (`pai_tasks::direct::LOST_TRACK`,
/// the exact text: pai-tasks gives no code for it).
const LOST_TRACK_WORDS: &str = "I lost track of this task after you asked me to stop it, so it may still be running. Please check on it.";

/// The refusal code a failed hand-over is told by: Harness not running
/// only when it was refused within
/// [`crate::skill_words::NOT_READY_WITHIN_MS`] of the lamp's start, at
/// `refused_ms` on pai-tasks' boot clock; past it, none, so the plain
/// failure is told, as before (El's P2 on #7351). OpenClaw's Gateway not
/// ready is told as not ready at any time (#8601): lamp-update stops it on
/// a lamp whose default isn't OpenClaw, so a cold start long after boot is
/// the usual case, and pai-tasks gives it up only after its own hold.
fn told_code(code: Option<&str>, refused_ms: Option<u64>) -> Option<&str> {
    match code {
        Some("harness_not_running") if !crate::skill_words::not_ready_told(refused_ms) => None,
        code => code,
    }
}

/// A hand-over that did not reach its agent, fitted to one written turn
/// like other news ([`fitted`]): the task's words are cut first
/// (reviewer-two's P2 on #2875). A missing folder's note with a computer
/// name that leaves no room says "their computer"; still over, it is told
/// as a plain failure. So is an engine not signed in on the computer.
fn note_failed(
    words: &NewsWords,
    task: &Value,
    unsure: bool,
    code: Option<&str>,
) -> Option<String> {
    let (asked, _) = quoted(asked_text(task)?, MOST_TASK_CHARS);
    let who = who(task);
    let say = |line: &str, computer: &str| {
        fitted(&asked, "", false, |asked, _, _| {
            unprompted(&fill(
                line,
                &[("asked", asked), ("who", who), ("computer", computer)],
            ))
        })
    };
    let refused = match code {
        Some("folder_missing") => Some(&words.failed_folder),
        Some("engine_signed_out") => Some(&words.failed_signed_out),
        Some("engine_no_prompt") => Some(&words.failed_no_prompt),
        // A session the person named that is busy (#5535, `serve
        // --reply-named`) is told as a busy routed one.
        Some("agent_busy" | "session_busy" | "reply_not_idle") => Some(&words.failed_busy),
        // A named session that is closed or only stopped (#5535, the first
        // builder's ruling on #5784's follow-up): how to open it again, or
        // a new one in the same project; nothing is started on its own.
        Some("session_closed" | "session_stopped") => Some(&words.failed_closed),
        // Reopening it could not be confirmed yet:
        // the same, and that they may try again in a moment.
        Some("session_resume_unconfirmed") => Some(&words.failed_closed_soon),
        // The lamp is still getting ready: its OpenClaw Gateway did not
        // answer in time, or Harness is not running yet (#7282). Told so
        // at once, not as a hand-over that could not be started.
        Some("openclaw_gateway_not_ready" | "harness_not_running") => Some(&words.failed_not_ready),
        // The lamp's kept session got stuck under it and is being restarted
        // (#7906 sign 5): ended at once, the person asks again later.
        Some("one_session_stuck") => Some(&words.failed_stuck),
        // OpenClaw is not the lamp's agent now (the lamp runs Hermes):
        // refused at once by pai-tasks, told as that, never as a
        // hand-over that failed.
        Some(NOT_DEFAULT_CODE) => Some(&words.failed_not_default),
        // A start that timed out, checked, and never begun (#8170).
        Some("not_started") => Some(&words.failed_not_started),
        _ => None,
    };
    // ...or checked, and not sure it began (#8170): never said as failed.
    if unsure && code == Some("start_unsure") {
        return say(&words.start_unsure, "");
    }
    if let Some(line) = refused
        && !unsure
    {
        let note = say(line, &their_computer(task)).or_else(|| say(line, "their computer"));
        if note.is_some() {
            return note;
        }
    }
    let line = if unsure {
        &words.failed_unsure
    } else {
        &words.failed
    };
    say(line, "")
}

/// News said unprompted, as the voice frames it: "(Nobody has spoken. "
/// opens it, which `messages` reads, and ")" closes it.
pub(crate) fn unprompted(words: &str) -> String {
    format!("(Nobody has spoken. {words})")
}

/// Who the work went to, as the person calls them: the name the voice knows
/// the engine's agent by (`agent_tasks::KINDS`), so every engine it hands
/// work to is named in its news (a Hermes task was told as Claude Code's);
/// Claude Code, the default target's, for a task naming no known engine.
pub(crate) fn who(task: &Value) -> &'static str {
    // The lamp's own engine is never named to the person (the owner,
    // #7930): the lamp did it.
    if on_the_lamp(task) {
        return crate::agent_tasks::OWN_ENGINE;
    }
    engine_of(task)
        .as_str()
        .and_then(crate::agent_tasks::name_of)
        .unwrap_or("Claude Code")
}

/// Where to find the rest of a task's answer, without naming the device.
pub(crate) fn their_computer(task: &Value) -> String {
    if engine_of(task) == "devin-cloud" {
        return "the Devin session in Harness".to_owned();
    }
    if on_the_lamp(task) {
        return "the lamp".to_owned();
    }
    "their computer".to_owned()
}

/// Whether the work was done on the lamp itself, by OpenClaw or Hermes
/// there (`pai-tasks`, #5978, #6226), or by another of the lamp's own
/// engines as the tasks part last said them (Codex, Claude Code run
/// directly, #9646, #9647; `crate::agent_tasks::lamp_engines`), so a
/// computer someone named `lamp` by hand is still no lamp.
pub(crate) fn on_the_lamp(task: &Value) -> bool {
    *alias_of(task) == crate::agent_tasks::PAI_TARGET
        && engine_of(task).as_str().is_some_and(|engine| {
            engine == "hermes"
                || engine == "openclaw"
                || crate::agent_tasks::lamp_engines()
                    .iter()
                    .any(|own| own == engine)
        })
}

/// Where the task's work is, as a `get_task` answer names it: the machine
/// its named session was found on (`task.dispatch.joined_on`, #5978) when
/// the lamp's hand-over joined one on a computer, else its target's alias
/// (`task.target_alias`, or `target_alias` as a shaped entry names it).
fn alias_of(task: &Value) -> &Value {
    let joined = &task["task"]["dispatch"]["joined_on"]["alias"];
    if joined.is_string() {
        return joined;
    }
    let alias = &task["task"]["target_alias"];
    if alias.is_string() {
        alias
    } else {
        &task["target_alias"]
    }
}

/// The engine of the agent doing the work: the joined session's (#5978),
/// else the launch target's.
fn engine_of(task: &Value) -> &Value {
    let joined = &task["task"]["dispatch"]["joined_on"]["engine"];
    if joined.is_string() {
        joined
    } else {
        &task["target"]["engine"]
    }
}

/// What a note of work done on the lamp itself adds (#5978): the person
/// hears that the lamp did it, here, and never which agent ran it (the
/// owner, #7930, [`crate::agent_tasks::NO_AGENT_NAME`]).
static ON_THE_LAMP: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    format!(
        " It was done here on the lamp itself, not on their computer: say so in the same breath (\"I did it here on the lamp\"). {}",
        crate::agent_tasks::NO_AGENT_NAME
    )
});

/// Whether it was a skill the lamp's agent does by its page (contract 0.200), with the lamp's own
/// body and light: its end is the lamp's own words, not news of somebody's work. Told as news, "I
/// did it here on the lamp" sounded like another lamp (the PM's test, 25 Dec).
fn by_its_page(task: &Value) -> bool {
    task["task"]["skill"].is_string() || task["skill"].is_string()
}

/// At most `most` characters of `text` on one line, with no double quotes
/// to end the note's quotation early.
pub(crate) fn quoted(text: &str, most: usize) -> (String, bool) {
    let flat: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('"', "'");
    let cut = flat.chars().count() > most;
    (flat.chars().take(most).collect(), cut)
}

/// Whether settled look `data` is a task pai-tasks lost track of after
/// the person's stop: `failed` (or `stopped`) with [`LOST_TRACK_WORDS`] as
/// its last words.
fn lost_track(data: &Value) -> bool {
    matches!(data["state"].as_str(), Some("failed" | "stopped"))
        && data["answer"].as_str().map(str::trim) == Some(LOST_TRACK_WORDS)
}

/// What the model is told, for the agent's state; none when there is
/// nothing to tell.
fn note(words: &NewsWords, task: &Value, data: &Value, age_ms: u64) -> Option<String> {
    let who = who(task);
    // A question task (`agent_tasks::QUESTION`) is told as its answer.
    let question = crate::agent_tasks::question_of(task["text"].as_str()?).is_some();
    let computer = their_computer(task);
    let lamp = on_the_lamp(task) && data["state"] == "idle";
    let (asked, _) = quoted(asked_text(task)?, MOST_TASK_CHARS);
    let (answer, cut) = quoted(
        data["answer"].as_str().unwrap_or_default(),
        MOST_ANSWER_CHARS,
    );
    let cut = cut || data["truncated"] == json!(true);
    let when = if age_ms <= JUST_MS {
        &words.just
    } else {
        &words.while_ago
    };
    // Devin Cloud is read as done whether or not it asked something
    // (openharness#1449, `harness::state_of`): a question in its answer is
    // said, with where they answer it, not told as a result (Jarvis's P2 on
    // #2240).
    let (no_question_cut, no_question) = if task["target"]["engine"] == "devin-cloud" {
        let asks = fill(&words.asks, &[("computer", &computer)]);
        (
            fill(&words.and_no_question_asks, &[("asks", &asks)]),
            fill(&words.no_question_asks, &[("asks", &asks)]),
        )
    } else {
        (words.and_no_question.clone(), words.no_question.clone())
    };
    let state = match data["state"].as_str()? {
        "idle" if !answer.is_empty() => "idle",
        state @ ("needs-input" | "stopped" | "failed") => state,
        _ => return None,
    };
    // Stopped or failed by the lamp's agent switch: pai-tasks gives its
    // fixed words as the task's last (`direct::SWITCHED`).
    let switched = matches!(state, "stopped" | "failed")
        && data["answer"].as_str().map(str::trim) == Some(SWITCHED_WORDS);
    // Said as the lamp's exact line in its language, never a prompt the chat
    // model words (`agent_switch_told::ended_note`).
    if switched {
        return crate::agent_switch_told::ended_note(crate::language::now());
    }
    // Its stop was never resolved, so its end is unknown (pai-tasks'
    // `direct::LOST_TRACK`, the Reviewer's P2 1 on #8996): Task news'
    // `lost_track` line, said whole. Never a stop told, and never the
    // lamp's own words quoted as the agent's.
    if lost_track(data) {
        let line = fill(&words.lost_track, &[("asked", &asked), ("who", who)]);
        return Some(unprompted(&format!(
            "Say only this, once, in the conversation's language: \"{line}\" Add nothing else, and call nothing more."
        )));
    }
    let say = |asked: &str, answer: &str, more: &str| {
        let said = format!("{answer}{more}");
        if by_its_page(task) && state != "needs-input" {
            let last = match said.as_str() {
                "" => String::new(),
                said => format!(" What you have to say at its end: \"{said}\"."),
            };
            let how = match state {
                "idle" if age_ms <= JUST_MS => {
                    "You have just finished what they asked you for".to_owned()
                }
                "idle" => "A while ago you finished what they asked you for, and you have not told them yet".to_owned(),
                _ => "You didn't get to the end of what they asked you for".to_owned(),
            };
            return unprompted(&format!(
                "{how}: \"{asked}\". You did it yourself, with your own body and light.{last} Say it now, in one or two short spoken sentences."
            ));
        }
        let (line, no_question, waiting) = match state {
            // Cut: the gist first, from what is kept, then where the rest is.
            "idle" if !more.is_empty() => {
                let line = if question {
                    &words.answered_cut
                } else {
                    &words.done_cut
                };
                (line, no_question_cut.as_str(), String::new())
            }
            "idle" => (
                if question {
                    &words.answered
                } else {
                    &words.done
                },
                no_question.as_str(),
                String::new(),
            ),
            "needs-input" if said.is_empty() => {
                (&words.asking, "", waiting(words, who, &computer, ""))
            }
            "needs-input" => (
                &words.asking_said,
                "",
                waiting(words, who, &computer, answer),
            ),
            _ => (&words.stopped, "", String::new()),
        };
        let filled = fill(
            line,
            &[
                ("who", who),
                ("when", when),
                ("asked", asked),
                ("answer", &said),
                ("computer", &computer),
                ("no_question", no_question),
                ("waiting", &waiting),
            ],
        );
        if lamp {
            unprompted(&format!("{filled}{}", *ON_THE_LAMP))
        } else {
            unprompted(&filled)
        }
    };
    fitted(&asked, &answer, cut, say)
}

/// What the person asked, as the news says it: a question task's own
/// question (`agent_tasks::question_of`), any other task's text.
fn asked_text(task: &Value) -> Option<&str> {
    let text = task["text"].as_str()?;
    Some(crate::agent_tasks::question_of(text).unwrap_or(text))
}

/// What the model is told to say while the agent waits for the person
/// (`needs-input`), in both the news and `check_agent_task`. Harness
/// 0.4.6's `show` carries no question while it waits (probed 2026-10-15,
/// #770): `answer` is empty or the previous answer. So the model is never
/// asked to voice a question it was not given.
pub(crate) fn waiting(words: &NewsWords, who: &str, computer: &str, answer: &str) -> String {
    let line = if answer.is_empty() {
        &words.waiting
    } else {
        &words.waiting_said
    };
    fill(line, &[("who", who), ("computer", computer)])
}

/// Said after an answer that was cut.
const GOES_ON: &str = " …(it goes on)";

/// The note `say` makes, cut to what one written turn may hold
/// (`pai_gemini::wire::MAX_NOTE_BYTES`). The transport refuses a longer
/// one as `InvalidConfiguration`, and the provider worker ends on that
/// refusal: on lamp-4ace on 2026-10-15 the voice ended so 4 ms after
/// committing news, three times in three.
/// The task's words are cut to [`TASK_CHARS_KEPT_FIRST`] first, then the
/// agent's answer, then the rest of the task's words, by whole characters,
/// and a cut answer is said to go on. A note that fits is exactly what
/// `say` makes.
fn fitted(
    asked: &str,
    answer: &str,
    cut: bool,
    say: impl Fn(&str, &str, &str) -> String,
) -> Option<String> {
    let (asked_chars, answer_chars) = (asked.chars().count(), answer.chars().count());
    let (mut asked_kept, mut answer_kept) = (asked_chars, answer_chars);
    loop {
        let more = if cut || answer_kept < answer_chars {
            GOES_ON
        } else {
            ""
        };
        let text = say(
            &asked.chars().take(asked_kept).collect::<String>(),
            &answer.chars().take(answer_kept).collect::<String>(),
            more,
        );
        // A character is at least one byte: leaving out this many is enough
        // for what is over, or more than enough.
        let over = text.len().saturating_sub(pai_gemini::wire::MAX_NOTE_BYTES);
        if over == 0 {
            return Some(text);
        }
        if asked_kept > TASK_CHARS_KEPT_FIRST {
            asked_kept = asked_kept.saturating_sub(over).max(TASK_CHARS_KEPT_FIRST);
        } else if answer_kept > 0 {
            answer_kept = answer_kept.saturating_sub(over);
        } else if asked_kept > 0 {
            asked_kept = asked_kept.saturating_sub(over);
        } else {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        os::unix::net::UnixListener,
        sync::mpsc,
    };

    /// Task news' own words, as the repository has them.
    /// pai-tasks' code for a folder that isn't on the computer (#2840).
    const FOLDER: Option<&str> = Some("folder_missing");

    fn own() -> NewsWords {
        NewsWords::built_in()
    }

    /// #7930 (the owner): news of work the lamp's own engine did never
    /// names that engine, and carries the one rule; a task about Hermes
    /// keeps "Hermes" in its own words.
    #[test]
    fn the_lamps_own_engine_is_never_named_in_its_news() {
        let task = json!({"text":"Research Hermes, the Greek god, in three lines",
            "target":{"engine":"openclaw"},"task":{"target_alias":"lamp"}});
        assert_eq!(who(&task), crate::agent_tasks::OWN_ENGINE);
        assert!(ON_THE_LAMP.contains(crate::agent_tasks::NO_AGENT_NAME));
        // #8729: news keeps the strict rule; only the hand-over's
        // description has the exception for a person asking.
        assert!(!ON_THE_LAMP.contains("unless asked"));
        assert!(!ON_THE_LAMP.contains(crate::agent_tasks::NO_AGENT_NAME_UNLESS_ASKED));
        assert!(!ON_THE_LAMP.contains("OpenClaw") && !ON_THE_LAMP.contains("Hermes"));
        let (asked, _) = quoted(asked_text(&task).unwrap(), MOST_TASK_CHARS);
        assert!(asked.contains("Hermes"), "{asked}");
        let computer = json!({"text":"Fix the parser","target":{"engine":"claude"},
            "task":{"target_alias":"coding"}});
        assert_eq!(who(&computer), "Claude Code");
    }

    /// A question task (`agent_tasks::QUESTION`) that finished is told as
    /// its answer, "Devin says…", quoting the person's own question with
    /// neither the opening nor the past-work line; cut, with
    /// the cut words. Any other task is told as before, and a question that
    /// failed quotes the question too.
    #[test]
    fn a_finished_question_task_is_told_as_its_answer() {
        use crate::agent_tasks::{PAST_WORK, QUESTION};
        let words = own();
        for engine in ["devin-cloud", "devin"] {
            let records = PAST_WORK;
            let mut asked = task(engine, json!([]));
            asked["text"] = json!(format!(
                "{QUESTION} what did Devin build last week? {records}"
            ));
            let done =
                json!({"state":"idle","answer":"A settings page and two fixes.","truncated":false});
            let note = super::note(&words, &asked, &done, 0).unwrap();
            assert!(
                note.contains("Devin just answered the question they asked it: \"what did Devin build last week?\"")
                    && note.contains("Its answer: \"A settings page and two fixes.\"")
                    && note.contains("\"Devin says…\""),
                "{note}"
            );
            for left_out in [QUESTION, records, "finished the task"] {
                assert!(!note.contains(left_out), "{left_out}: {note}");
            }
            let long = json!({"state":"idle","answer":"A settings page.","truncated":true});
            let cut = super::note(&words, &asked, &long, 0).unwrap();
            assert!(
                cut.contains("Its answer is long; it begins: \"A settings page."),
                "{cut}"
            );
            assert!(cut.contains("\"Devin says…\""), "{cut}");
            let failed = super::note_failed(&words, &asked, false, None).unwrap();
            assert!(
                failed.contains("\"what did Devin build last week?\""),
                "{failed}"
            );
            assert!(!failed.contains(QUESTION), "{failed}");
        }
        let work = task("claude", json!([]));
        let done = json!({"state":"idle","answer":"Lumi, Sunny and Archie.","truncated":false});
        let note = super::note(&words, &work, &done, 0).unwrap();
        assert!(note.contains("finished the task they gave it"), "{note}");
        assert!(!note.contains("says…"), "{note}");
    }

    fn task(engine: &str, observations: Value) -> Value {
        json!({"ok":true,"text":"Suggest three \"friendly\" names for a desk lamp",
            "target":{"engine":engine,"machine_id":"c533fbfda3de5f8f1fdb6619ae2e30b5","project":"pai-tasks"},
            "observations":observations})
    }
    fn seen(id: u64, state: &str, boot: &str, ms: u64) -> Value {
        json!({"id":id,"state":state,"observed":{"boot_id":boot,"monotonic_ms":ms}})
    }
    const NOW: u64 = 50_000_000;
    fn now() -> BootClock {
        BootClock {
            boot_id: "boot-a".into(),
            ms: NOW,
        }
    }

    #[test]
    fn the_newest_finished_look_in_this_boot_is_the_news_and_work_in_progress_is_not() {
        let observations = json!([
            seen(1, "working", "boot-a", NOW - 9_000),
            seen(2, "idle", "boot-a", NOW - 5_000),
            seen(3, "working", "boot-a", NOW - 1_000),
        ]);
        assert_eq!(
            newest_settled(&task("claude", observations), &now()),
            Some((2, 5_000))
        );
        // A look from before the lamp last started cannot be dated: not news.
        let earlier = json!([seen(1, "idle", "boot-b", 10)]);
        assert_eq!(newest_settled(&task("claude", earlier), &now()), None);
        let asking = json!([
            seen(1, "idle", "boot-a", 10),
            seen(4, "needs-input", "boot-a", NOW)
        ]);
        assert_eq!(newest_settled(&task("codex", asking), &now()), Some((4, 0)));
    }

    #[test]
    fn an_answer_that_went_on_is_told_from_where_the_earlier_one_ended() {
        let earlier = "The sleep is running in the background, and I'll reply once it finishes.";
        assert_eq!(
            went_on(
                earlier,
                "The sleep is running in the background, and I'll reply once it finishes.done"
            ),
            Some("done")
        );
        assert_eq!(
            went_on(earlier, &format!("{earlier}\n\nAll done.")),
            Some("All done.")
        );
        // Not the same beginning, the same answer, or nothing earlier: as is.
        assert_eq!(went_on(earlier, "Done: slept 90 s."), None);
        assert_eq!(went_on(earlier, earlier), None);
        assert_eq!(went_on("", "done"), None);
        // Only an earlier finished answer is looked at, the newest before.
        let observations = json!([
            seen(1, "idle", "boot-a", 10),
            seen(2, "needs-input", "boot-a", 20),
            seen(3, "idle", "boot-a", 30),
            seen(5, "idle", "boot-a", 50),
        ]);
        let task = task("claude", observations);
        assert_eq!(earlier_idle(&task, 5), Some(3));
        assert_eq!(earlier_idle(&task, 3), Some(1));
        assert_eq!(earlier_idle(&task, 1), None);
    }

    #[test]
    fn the_note_names_the_agent_quotes_safely_and_says_how_fresh_it_is() {
        let finished = json!({"state":"idle","answer":"Here are three:\n\n1. **Lumi**\n2. \"Sunny\"\n3. Archie","truncated":false});
        let note = note(&own(), &task("claude", json!([])), &finished, 60_000).unwrap();
        assert!(
            note.contains("Claude Code just finished the task"),
            "{note}"
        );
        assert!(
            note.contains("\"Suggest three 'friendly' names for a desk lamp\""),
            "{note}"
        );
        assert!(
            note.contains("1. **Lumi** 2. 'Sunny' 3. Archie\""),
            "{note}"
        );
        assert!(!note.contains("(it goes on)"));
        let later = super::note(&own(), &task("codex", json!([])), &finished, JUST_MS + 1).unwrap();
        assert!(later.contains("Codex a while ago"), "{later}");
        // Asking, and stopped.
        // Asking with words: waiting on their computer, by name; what it
        // last said may be passed on only if it is a question.
        let asking = json!({"state":"needs-input","answer":"Which folder?"});
        let waits = super::note(&own(), &task("claude", json!([])), &asking, 0).unwrap();
        assert!(
            waits.contains("Claude Code is waiting for them on their computer")
                && waits.contains("What it last said: \"Which folder?\"")
                && waits.contains("you may pass it on")
                && !waits.contains("ask its question"),
            "{waits}"
        );
        let stopped = json!({"state":"stopped","answer":"I could not reach the repository.","truncated":true});
        let told = super::note(&own(), &task("claude", json!([])), &stopped, 0).unwrap();
        assert!(told.contains("stopped without finishing") && told.contains("(it goes on)"));
        // An idle agent with nothing to say, or one at work: nothing to tell.
        assert_eq!(
            super::note(
                &own(),
                &task("claude", json!([])),
                &json!({"state":"idle","answer":" "}),
                0
            ),
            None
        );
        assert_eq!(
            super::note(
                &own(),
                &task("claude", json!([])),
                &json!({"state":"working","answer":"x"}),
                0
            ),
            None
        );
        // A long answer is cut and says so.
        let long = json!({"state":"idle","answer":"word ".repeat(400)});
        let long = super::note(&own(), &task("claude", json!([])), &long, 0).unwrap();
        assert!(
            long.contains("(it goes on)") && long.len() <= pai_gemini::wire::MAX_NOTE_BYTES,
            "{}",
            long.len()
        );
    }

    /// Every note is one written turn, which the transport takes only up
    /// to `MAX_NOTE_BYTES`; a longer one is refused as
    /// `InvalidConfiguration`, which ends the provider worker, as the voice
    /// ended 4 ms after committing news on lamp-4ace on 2026-10-15. Long answers
    /// and long tasks, in letters of one byte or of several, fit and are
    /// taken as a note; a note that fits is as it was.
    #[test]
    fn every_note_fits_in_one_written_turn() {
        let english = "Here is what I found and changed, file by file. ".repeat(40);
        let vietnamese = "Đây là những gì tôi đã tìm thấy và sửa, từng tệp một. ".repeat(40);
        // One byte over is refused.
        let over = "x".repeat(pai_gemini::wire::MAX_NOTE_BYTES + 1);
        assert!(!pai_gemini::wire::note_fits(&over));
        let asks = [
            "Suggest three names for a desk lamp".to_owned(),
            "Đề xuất ba cái tên thân thiện cho một chiếc đèn bàn. ".repeat(10),
        ];
        for asked in &asks {
            for answer in [&english, &vietnamese] {
                for state in ["idle", "needs-input", "stopped"] {
                    for age_ms in [0, JUST_MS + 1] {
                        let task = json!({"text": asked, "target": {"engine": "claude"}});
                        let data = json!({"state": state, "answer": answer});
                        let told = note(&own(), &task, &data, age_ms).unwrap();
                        assert!(
                            told.len() <= pai_gemini::wire::MAX_NOTE_BYTES,
                            "{state}: {} bytes",
                            told.len()
                        );
                        assert!(pai_gemini::wire::note_fits(&told));
                        assert!(told.contains("(it goes on)"), "{told}");
                        assert!(told.ends_with(".)"), "{told}");
                    }
                }
            }
        }
        // As on lamp-4ace: a task of about a hundred characters and an
        // answer of six hundred, well within what is taken of each. The
        // note of both whole is over the bound: the answer is cut to fit.
        let asked = "Ask Claude Code on my office computer to look at why the build is slow and tell me what it finds";
        let answer =
            "The build spends most of its time compiling the same dependencies again. ".repeat(8);
        assert!(answer.chars().count() < MOST_ANSWER_CHARS);
        let told = note(
            &own(),
            &json!({"text": asked, "target": {"engine": "claude"}}),
            &json!({"state": "idle", "answer": answer}),
            0,
        )
        .unwrap();
        assert!(pai_gemini::wire::note_fits(&told));
        assert!(told.contains("(it goes on)"), "{told}");
        assert!(told.contains("\"Ask Claude Code on my office computer to look at why the build is slow and tell me what it finds\""));
        // A note that fits is exactly as before.
        let finished = json!({"state":"idle","answer":"Lumi, Sunny and Archie.","truncated":false});
        assert_eq!(
            note(&own(), &task("claude", json!([])), &finished, 0).unwrap(),
            "(Nobody has spoken. News from work you handed over for the person. Claude Code just finished the task they gave it: \
             \"Suggest three 'friendly' names for a desk lamp\". What it came back with: \"Lumi, Sunny and Archie.\". \
             Tell them now, the way a good chief of staff tells the person they work for: one or two natural spoken sentences, \
             starting with something like \"Oh, Claude Code just finished…\" (or \"earlier\" if it was a while ago), then the gist of the result in plain words. \
             Do not read out code, lists, file paths or links; if there is more than fits, say the rest is on their computer. No question at the end.)"
        );
    }

    /// Harness 0.4.6 in auto mode, waiting on a question (#770): `show`
    /// says `needs-input` with no question text. The person is told the
    /// agent, by name, is waiting for them on their computer, and the
    /// model is never asked to voice a question it was not given.
    #[test]
    fn an_agent_waiting_with_no_question_is_told_as_waiting_on_their_computer() {
        let waiting = json!({"state":"needs-input","answer":"","truncated":false});
        for (engine, who) in [
            ("claude", "Claude Code"),
            ("codex", "Codex"),
            ("opencode", "OpenCode"),
            ("hermes", "Hermes"),
            ("openclaw", "OpenClaw"),
        ] {
            let told = note(&own(), &task(engine, json!([])), &waiting, 0).unwrap();
            assert_eq!(
                told,
                format!(
                    "(Nobody has spoken. News from work you handed over for the person. {who} has stopped and is waiting for them about the task they gave it: \
                     \"Suggest three 'friendly' names for a desk lamp\". \
                     Tell them once, in one short sentence, that {who} is waiting for them on their computer and that they can answer it there. \
                     It did not say what it is asking: do not ask a question for it or guess one.)"
                )
            );
            assert!(!told.contains("What it last said") && !told.contains("ask its question"));
        }
    }

    /// News names the agent of every engine the voice hands work to: a
    /// Hermes task was told as Claude Code's. A task naming no engine the
    /// voice knows is the default target's, Claude Code.
    #[test]
    fn news_names_every_engine_the_voice_hands_work_to() {
        for (engine, name) in [
            ("claude", "Claude Code"),
            ("codex", "Codex"),
            ("opencode", "OpenCode"),
            ("devin", "Devin"),
            ("devin-cloud", "Devin"),
            ("hermes", "Hermes"),
            ("openclaw", "OpenClaw"),
        ] {
            assert_eq!(who(&json!({"target":{"engine":engine}})), name, "{engine}");
        }
        assert_eq!(who(&json!({"target":{}})), "Claude Code");
        assert_eq!(who(&json!({"target":{"engine":"cursor"}})), "Claude Code");
    }

    /// The other states' notes are byte for byte what they were before
    /// #770 (idle is pinned in `every_note_fits_in_one_written_turn`).
    #[test]
    fn a_stop_or_a_failure_is_told_as_before() {
        for state in ["stopped", "failed"] {
            let data = json!({"state":state,"answer":"I could not reach the repository.","truncated":false});
            assert_eq!(
                note(&own(), &task("claude", json!([])), &data, 0).unwrap(),
                "(Nobody has spoken. News from work you handed over for the person. Claude Code stopped without finishing the task they gave it: \
                 \"Suggest three 'friendly' names for a desk lamp\". What it last said: \"I could not reach the repository.\". \
                 Tell them in one short, plain sentence, without alarm.)"
            );
        }
    }

    /// On lamp-4ace on 2026-10-15 at 08:02 a 300-word story was told as only
    /// "the rest is waiting on your computer" (#757): the note kept 163 bytes
    /// of it after a long task, and asked for the gist only in passing. A
    /// cut answer now keeps the task's words to a hundred characters first,
    /// keeps more of the answer, and asks for the gist in one line before
    /// where the rest is.
    #[test]
    fn a_long_result_keeps_enough_for_a_gist_and_asks_for_it_first() {
        let story =
            "Every night, when the office emptied, the desk lamp hummed a little tune to itself. "
                .repeat(20);
        let long_task =
            "Write me a short story of about three hundred words about a desk lamp that \
                         learns to sing at night when everyone has gone home, with a happy ending, \
                         something gentle I could read to my daughter before bed, and keep the \
                         words simple enough for a six year old to follow along"
                .to_owned();
        assert!(long_task.chars().count() > 250);
        for asked in [long_task.as_str(), "Write a story about a lamp"] {
            for age_ms in [0, JUST_MS + 1] {
                let told = note(
                    &own(),
                    &json!({"text": asked, "target": {"engine": "claude"}}),
                    &json!({"state": "idle", "answer": story}),
                    age_ms,
                )
                .unwrap();
                assert!(pai_gemini::wire::note_fits(&told));
                // The gist first, in one line, then where the rest is.
                assert!(
                    told.contains("then its gist in one plain line from that beginning")
                        && told
                            .contains("then that the rest is on their computer. Never only that."),
                    "{told}"
                );
                // At least 300 characters of the story to make it from,
                // even after a long task.
                let kept = told
                    .split("it begins: \"")
                    .nth(1)
                    .and_then(|rest| rest.split(" …(it goes on)").next())
                    .unwrap();
                assert!(
                    kept.chars().count() >= 300,
                    "{} kept: {told}",
                    kept.chars().count()
                );
                // The task's words are cut to a hundred characters, no fewer.
                let quoted_task = told
                    .split("finished the task they gave it: \"")
                    .nth(1)
                    .and_then(|rest| rest.split('"').next())
                    .unwrap();
                assert_eq!(
                    quoted_task.chars().count(),
                    asked.chars().count().min(TASK_CHARS_KEPT_FIRST),
                    "{told}"
                );
            }
        }
        // A question or a stop that is cut is as it was: the task first,
        // then the answer, by the same rule.
        let asking = note(
            &own(),
            &json!({"text": long_task, "target": {"engine": "codex"}}),
            &json!({"state": "needs-input", "answer": story}),
            0,
        )
        .unwrap();
        assert!(
            asking.contains("is waiting for them on their computer"),
            "{asking}"
        );
        assert!(!asking.contains("gist"), "{asking}");
    }

    /// A local Tasks stand-in with recorded reads and a joined worker on drop.
    struct NoNewsSocket {
        socket: PathBuf,
        requests: Arc<Mutex<Vec<Value>>>,
        worker: Option<std::thread::JoinHandle<()>>,
    }

    impl NoNewsSocket {
        fn new(name: &str, reply: impl Fn(&Value) -> Value + Send + 'static) -> Self {
            // Keep the Unix socket path short on macOS as well as Linux.
            let socket = PathBuf::from(format!(
                "/tmp/lv-no-news-{name}-{}.sock",
                std::process::id()
            ));
            let _ = std::fs::remove_file(&socket);
            let listener = UnixListener::bind(&socket).unwrap();
            let requests = Arc::new(Mutex::new(Vec::new()));
            let recorded = requests.clone();
            let worker = std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let mut stream = stream.unwrap();
                    let mut line = String::new();
                    BufReader::new(&stream).read_line(&mut line).unwrap();
                    let request: Value = serde_json::from_str(&line).unwrap();
                    if request["op"] == "fixture_stop" {
                        writeln!(stream, "{{\"ok\":true}}").unwrap();
                        return;
                    }
                    recorded.lock().unwrap().push(request.clone());
                    writeln!(stream, "{}", reply(&request)).unwrap();
                }
            });
            Self {
                socket,
                requests,
                worker: Some(worker),
            }
        }
    }

    impl Drop for NoNewsSocket {
        fn drop(&mut self) {
            let _ = ask(&self.socket, &json!({"op":"fixture_stop"}));
            let _ = self.worker.take().unwrap().join();
            let _ = std::fs::remove_file(&self.socket);
        }
    }

    #[test]
    fn no_news_suppresses_every_kind_and_keeps_pagination_and_ordinary_news() {
        // Each group contains joined + final, checking, failed hand-over,
        // and each settled state. The first page is entirely suppressed;
        // the following pages contain false and absent ordinary controls.
        for list_marks_it in [true, false] {
            let fixture = NoNewsSocket::new(
                if list_marks_it { "list" } else { "detail" },
                move |request| {
                    let kind = |id: u64| (id - 1) % 7;
                    let state = |id: u64| match kind(id) {
                        4 => "needs-input",
                        5 => "stopped",
                        6 => "failed",
                        _ => "idle",
                    };
                    let metadata = |id: u64| {
                        let mut item = json!({"id":id,"observations":1,"dispatch":{
                            "state":"accepted", "confirmed":{"boot_id":"boot-a"},
                            "finished":{"boot_id":"boot-a","monotonic_ms":NOW - 1_000}}});
                        match kind(id) {
                            0 => item["dispatch"]["joined"] = json!({"name":"Docs"}),
                            1 => {
                                item["dispatch"]["state"] = json!("uncertain");
                                item["dispatch"]["code"] = json!("start_checking");
                            }
                            2 => item["dispatch"]["state"] = json!("not_sent"),
                            _ => {}
                        }
                        if id <= 7 {
                            item["no_news"] = json!(true);
                        } else if id <= 14 {
                            item["no_news"] = json!(false);
                        }
                        item
                    };
                    match request["op"].as_str().unwrap() {
                        "list" => {
                            let after = request["after_id"].as_u64().unwrap();
                            let ids = (after + 1)..=(after + 7);
                            let items: Vec<_> = ids
                                .map(|id| {
                                    let mut item = metadata(id);
                                    if !list_marks_it {
                                        item.as_object_mut().unwrap().remove("no_news");
                                    }
                                    item
                                })
                                .collect();
                            json!({"ok":true,"store_id":"s1","items":items,
                                "next_after_id":if after < 14 { json!(after + 7) } else { Value::Null }})
                        }
                        "get_task" => {
                            let id = request["id"].as_u64().unwrap();
                            let mut task =
                                task("claude", json!([seen(1, state(id), "boot-a", NOW - 1_000)]));
                            task["task"] = metadata(id);
                            task
                        }
                        "get_observation" => {
                            let id = request["id"].as_u64().unwrap();
                            json!({"ok":true,"data":{"state":state(id),
                                "answer":"Lumi, Sunny and Archie.","truncated":false}})
                        }
                        _ => panic!("unexpected request: {request}"),
                    }
                },
            );
            let news = read_once(&fixture.socket, &now(), &BTreeSet::new(), &BTreeSet::new());
            let keys: Vec<_> = news.iter().map(|news| news.key.as_str()).collect();
            assert_eq!(
                keys,
                [
                    "s1:8:joined",
                    "s1:8:1",
                    "s1:9:checking",
                    "s1:10:hand-over",
                    "s1:11:1",
                    "s1:12:1",
                    "s1:13:1",
                    "s1:14:1",
                    "s1:15:joined",
                    "s1:15:1",
                    "s1:16:checking",
                    "s1:17:hand-over",
                    "s1:18:1",
                    "s1:19:1",
                    "s1:20:1",
                    "s1:21:1"
                ],
                "list_marks_it={list_marks_it}"
            );
            let requests = fixture.requests.lock().unwrap().clone();
            let pages: Vec<_> = requests
                .iter()
                .filter(|request| request["op"] == "list")
                .map(|request| request["after_id"].as_u64().unwrap())
                .collect();
            assert_eq!(pages, [0, 7, 14]);
            assert!(!requests.iter().any(|request| {
                request["id"].as_u64().is_some_and(|id| id <= 7)
                    && (list_marks_it || request["op"] == "get_observation")
            }));
            // Suppression belongs to news, not the read protocol: the task
            // and its answer remain available to explicit reads/the bridge.
            let task = ask(&fixture.socket, &json!({"op":"get_task","id":1})).unwrap();
            assert_eq!(task["task"]["no_news"], true);
            assert!(task["text"].is_string());
            let observation = ask(
                &fixture.socket,
                &json!({"op":"get_observation","id":1,"observation_id":1}),
            )
            .unwrap();
            assert_eq!(observation["data"]["answer"], "Lumi, Sunny and Archie.");
        }
    }

    #[test]
    fn each_piece_of_news_is_offered_once_and_told_news_is_kept() {
        let root = std::env::temp_dir().join(format!("task-news-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let socket = root.join("request.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        // The tasks part: two tasks, one with news, one still at work.
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                let asked: Value = serde_json::from_str(&line).unwrap();
                let answer = match (asked["op"].as_str().unwrap(), asked["id"].as_u64()) {
                    ("list", _) => json!({"ok":true,"store_id":"s1","items":[
                        {"id":1,"observations":1},{"id":2,"observations":1},{"id":3,"observations":0}]}),
                    ("get_task", Some(1)) => {
                        task("claude", json!([seen(1, "idle", "boot-a", NOW - 1_000)]))
                    }
                    ("get_task", Some(2)) => {
                        task("claude", json!([seen(2, "working", "boot-a", NOW - 1_000)]))
                    }
                    ("get_observation", Some(1)) => {
                        json!({"ok":true,"data":{"state":"idle","answer":"Lumi, Sunny and Archie.","truncated":false}})
                    }
                    _ => json!({"ok":false}),
                };
                writeln!(stream, "{answer}").unwrap();
            }
        });
        let told = BTreeSet::new();
        let mut offered = BTreeSet::new();
        let news = read_once(&socket, &now(), &told, &offered);
        assert_eq!(news.len(), 1);
        assert_eq!(news[0].key, "s1:1:1");
        assert!(news[0].note.contains("Lumi, Sunny and Archie."));
        offered.insert(news[0].key.clone());
        assert!(read_once(&socket, &now(), &told, &offered).is_empty());
        // Told before a restart: not told again.
        let told = BTreeSet::from(["s1:1:1".to_owned()]);
        assert!(read_once(&socket, &now(), &told, &BTreeSet::new()).is_empty());
        // Too old to tell unasked.
        let late = BootClock {
            boot_id: "boot-a".into(),
            ms: NOW + OLDEST_MS,
        };
        assert!(read_once(&socket, &late, &BTreeSet::new(), &BTreeSet::new()).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    fn test_clock() -> Option<BootClock> {
        Some(now())
    }

    #[test]
    fn news_for_texts_is_read_beside_them_and_kept_told_once_given() {
        let root = std::env::temp_dir().join(format!("task-news-texts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let socket = root.join("request.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                let asked: Value = serde_json::from_str(&line).unwrap();
                let answer = match (asked["op"].as_str().unwrap(), asked["id"].as_u64()) {
                    ("list", _) => json!({"ok":true,"store_id":"s1","items":[
                        {"id":1,"observations":1},{"id":2,"observations":1}]}),
                    ("get_task", Some(id)) => {
                        task("claude", json!([seen(id, "idle", "boot-a", NOW - 1_000)]))
                    }
                    ("get_observation", Some(1)) => {
                        json!({"ok":true,"data":{"state":"idle","answer":"Lumi, Sunny and Archie.","truncated":false}})
                    }
                    ("get_observation", Some(2)) => {
                        json!({"ok":true,"data":{"state":"idle","answer":"Someone else's work.","truncated":false}})
                    }
                    _ => json!({"ok":false}),
                };
                writeln!(stream, "{answer}").unwrap();
            }
        });
        let told = root.join("told");
        // Task 1 was asked for by text; task 2 at the lamp, by anyone: its
        // news is told there, never given in a text (the first builder,
        // 19 Oct).
        let typed = root.join("typed");
        std::fs::write(&typed, "s1:1\n").unwrap();
        let texts = ForTexts::start(&root, told.clone(), typed.clone(), test_clock).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while texts.untold().is_empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        let untold = texts.untold();
        assert_eq!(untold.len(), 1);
        assert_eq!(untold[0].key, "s1:1:1");
        assert!(
            untold[0].note.starts_with("(Nobody has spoken. "),
            "{}",
            untold[0].note
        );
        let typed = crate::messages::typed(&untold[0].note);
        assert!(!typed.contains("Nobody has spoken"), "{typed}");
        assert!(typed.starts_with("(News from work"), "{typed}");
        assert!(typed.contains("Lumi, Sunny and Archie."), "{typed}");
        texts.given(&["s1:1:1".to_owned()]);
        assert!(texts.untold().is_empty());
        assert!(was_told(&told, "s1:1:1"));
        // The voice's reader reads the same file: the text's news is not
        // offered aloud, and the other task's still is, at the lamp.
        let aloud = read_once(&socket, &now(), &read_told(&told), &BTreeSet::new());
        let keys: Vec<&str> = aloud.iter().map(|news| news.key.as_str()).collect();
        assert_eq!(keys, ["s1:2:2"]);
        drop(texts);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// #8601 (El's P2 on #8666): a task said yes to that passed its queued
    /// life before it was sent (`invalidated` `expired`: a task behind held
    /// ones) is told once, as one that did not reach its agent, under its
    /// one hand-over key; a prepared task never said yes to that expired is
    /// not news.
    #[test]
    fn an_expired_hand_over_said_yes_to_is_told_once() {
        let item = |state: &str, confirmed: bool, boot: &str, ms: u64| {
            json!({"id":3,"observations":0,"dispatch":{"state":state,
                "confirmed": if confirmed { json!({"boot_id":boot}) } else { Value::Null },
                "finished":{"boot_id":boot,"monotonic_ms":ms}}})
        };
        // #8601 (El's P2 on #8666): said yes to and expired before it was
        // sent, told once as not reaching its agent; prepared and never said
        // yes to, not news. A restart's end: see the test below.
        let ended = |code: &str, confirmed: bool| {
            let mut item = item("invalidated", confirmed, "boot-a", NOW - 5_000);
            item["dispatch"]["code"] = json!(code);
            item
        };
        assert_eq!(
            failed_hand_over(&ended("expired", true), &now()),
            Some(false)
        );
        assert_eq!(failed_hand_over(&ended("expired", false), &now()), None);
        let told =
            note_failed(&own(), &task("openclaw", json!([])), false, Some("expired")).unwrap();
        assert!(
            told.contains("did not reach") && told.contains("offer to try again"),
            "{told}"
        );
    }

    /// A task said yes to that was still queued when pai-tasks restarted
    /// (`invalidated` `restart`, an update) is told once, as one that did
    /// not reach its agent, under its one hand-over key; never said yes to,
    /// or said yes to before a reboot (how long ago is not known), it is
    /// not news. Told is kept in the file, so a restart of the voice does
    /// not tell it again.
    #[test]
    fn a_hand_over_said_yes_to_that_a_restart_ended_is_told_once() {
        let ended = |confirmed: Value, code: &str| {
            json!({"id":3,"observations":0,"dispatch":{"state":"invalidated",
                "code":code,"confirmed":confirmed,
                "finished":{"boot_id":"boot-a","monotonic_ms":NOW - 5_000}}})
        };
        assert_eq!(QUEUED_MS, pai_tasks::engine::QUEUED_MS);
        let yes = json!({"boot_id":"boot-a","monotonic_ms":NOW - 60_000});
        assert_eq!(
            failed_hand_over(&ended(yes.clone(), "restart"), &now()),
            Some(false)
        );
        // A yes a whole queued life plus "just now" old is still told.
        let edge = json!({"boot_id":"boot-a","monotonic_ms":NOW - YES_MS});
        assert_eq!(
            failed_hand_over(&ended(edge, "restart"), &now()),
            Some(false)
        );
        // A yes in this boot but older (pai-tasks stayed down past its
        // start limit, then started hours later): silent.
        let old = json!({"boot_id":"boot-a","monotonic_ms":NOW - YES_MS - 1});
        assert_eq!(failed_hand_over(&ended(old, "restart"), &now()), None);
        // A yes with no time on it: silent.
        assert_eq!(
            failed_hand_over(&ended(json!({"boot_id":"boot-a"}), "restart"), &now()),
            None
        );
        assert_eq!(
            failed_hand_over(&ended(Value::Null, "restart"), &now()),
            None
        );
        assert_eq!(
            failed_hand_over(&ended(json!({"boot_id":"boot-z"}), "restart"), &now()),
            None
        );
        // Past "just now" of the restart: not told unasked.
        let mut late = ended(yes, "restart");
        late["dispatch"]["finished"]["monotonic_ms"] = json!(NOW - JUST_MS - 1);
        assert_eq!(failed_hand_over(&late, &now()), None);
        let told =
            note_failed(&own(), &task("openclaw", json!([])), false, Some("restart")).unwrap();
        assert!(
            told.contains("did not reach") && told.contains("offer to try again"),
            "{told}"
        );
        // Read from pai-tasks as the voice reads it: offered once; once
        // kept as told, a voice started again (reading the same file) does
        // not offer it again.
        let root = std::env::temp_dir().join(format!("task-news-restart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let socket = root.join("request.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let item = ended(
            json!({"boot_id":"boot-a","monotonic_ms":NOW - 60_000}),
            "restart",
        );
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                let asked: Value = serde_json::from_str(&line).unwrap();
                let answer = match asked["op"].as_str().unwrap() {
                    "list" => json!({"ok":true,"store_id":"s1","items":[item.clone()]}),
                    "get_task" => task("openclaw", json!([])),
                    _ => json!({"ok":false}),
                };
                writeln!(stream, "{answer}").unwrap();
            }
        });
        let file = root.join("told");
        let first = read_once(&socket, &now(), &read_told(&file), &BTreeSet::new());
        let keys: Vec<&str> = first.iter().map(|news| news.key.as_str()).collect();
        assert_eq!(keys, ["s1:3:hand-over"]);
        assert!(first[0].note.contains("did not reach"), "{}", first[0].note);
        keep_told(&file, &first[0].key);
        assert!(read_once(&socket, &now(), &read_told(&file), &BTreeSet::new()).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn work_said_yes_to_that_never_reached_its_agent_is_told_soon_after() {
        let item = |state: &str, confirmed: bool, boot: &str, ms: u64| {
            json!({"id":3,"observations":0,"dispatch":{"state":state,
                "confirmed": if confirmed { json!({"boot_id":boot}) } else { Value::Null },
                "finished":{"boot_id":boot,"monotonic_ms":ms}}})
        };
        assert_eq!(
            failed_hand_over(&item("not_sent", true, "boot-a", NOW - 5_000), &now()),
            Some(false)
        );
        assert_eq!(
            failed_hand_over(&item("uncertain", true, "boot-a", NOW - 5_000), &now()),
            Some(true)
        );
        // Never said yes to, long ago, another boot, or started: not news.
        assert_eq!(
            failed_hand_over(&item("not_sent", false, "boot-a", NOW), &now()),
            None
        );
        assert_eq!(
            failed_hand_over(&item("not_sent", true, "boot-a", NOW - JUST_MS - 1), &now()),
            None
        );
        assert_eq!(
            failed_hand_over(&item("not_sent", true, "boot-b", NOW), &now()),
            None
        );
        assert_eq!(
            failed_hand_over(&item("accepted", true, "boot-a", NOW), &now()),
            None
        );
        let told = note_failed(&own(), &task("claude", json!([])), false, None).unwrap();
        assert!(
            told.contains("did not reach Claude Code") && told.contains("offer to try again"),
            "{told}"
        );
        assert!(
            note_failed(&own(), &task("codex", json!([])), true, None)
                .unwrap()
                .contains("may not have reached Codex")
        );
    }

    /// `serve --folder-missing` (#2840): a hand-over Harness refused for a
    /// folder that isn't on the computer is told as that, in plain words,
    /// naming the computer; only a sure failure is.
    #[test]
    fn a_hand_over_to_a_missing_folder_says_the_folder_is_not_on_that_computer() {
        let told = note_failed(&own(), &task("claude", json!([])), false, FOLDER).unwrap();
        assert!(
            told.contains("did not reach Claude Code")
                && told.contains("the folder it works in isn't on their computer")
                && told.contains("no technical words or paths")
                && !told.contains("pai-tasks"),
            "{told}"
        );
        // Not sure it didn't start: told as before.
        assert_eq!(
            note_failed(&own(), &task("claude", json!([])), true, FOLDER),
            note_failed(&own(), &task("claude", json!([])), true, None)
        );
    }

    /// `serve --reply-named` (#5535): a session the person named that is
    /// busy is told as a busy one, as the router's pick is; the other ends
    /// of a named session are told as a plain failure.
    #[test]
    fn a_busy_named_session_is_told_as_busy_and_its_other_ends_as_a_failure() {
        let busy = note_failed(
            &own(),
            &task("claude", json!([])),
            false,
            Some("agent_busy"),
        );
        assert!(
            busy.as_deref().is_some_and(|told| told.contains("is busy")),
            "{busy:?}"
        );
        for code in ["session_busy", "reply_not_idle"] {
            assert_eq!(
                note_failed(&own(), &task("claude", json!([])), false, Some(code)),
                busy,
                "{code}"
            );
        }
        let plain = note_failed(&own(), &task("claude", json!([])), false, None);
        for code in [
            "session_not_found",
            "session_ambiguous",
            "reply_off",
            "reply_named_off",
        ] {
            assert_eq!(
                note_failed(&own(), &task("claude", json!([])), false, Some(code)),
                plain,
                "{code}"
            );
        }
    }

    /// `serve --reply-named` (#5535), the first builder's ruling on #5784's
    /// follow-up: a named session that is closed (`session_closed`, Harness's
    /// `NOT_RUNNING`) or only stopped (`session_stopped`) is told with the
    /// plain line of how to open it again or start a new one, never as a
    /// plain failure; one the lamp can't be sure of is told as before.
    #[test]
    fn a_closed_named_session_is_told_how_to_open_it_again() {
        const LINE: &str = "That session is closed. Open it in the Harness app and ask me again, or I can start a new one in the same project.";
        let plain = note_failed(&own(), &task("claude", json!([])), false, None);
        for code in ["session_closed", "session_stopped"] {
            let told = note_failed(&own(), &task("claude", json!([])), false, Some(code));
            assert!(
                told.as_deref().is_some_and(|told| told.contains(LINE)),
                "{code}: {told:?}"
            );
            assert_ne!(told, plain, "{code}");
            assert_eq!(
                note_failed(&own(), &task("claude", json!([])), true, Some(code)),
                note_failed(&own(), &task("claude", json!([])), true, None),
                "{code}"
            );
        }
    }

    /// #7906 sign 5: a spoken task ended as the lamp's kept session got
    /// stuck and was restarted under it (`one_session_stuck`) is told the
    /// owner's line once, never as a plain failure.
    #[test]
    fn a_task_ended_by_a_stuck_restart_is_told_to_ask_again_in_a_few_minutes() {
        let task = task("openclaw", json!([]));
        let told = note_failed(&own(), &task, false, Some("one_session_stuck")).unwrap();
        assert!(told.contains(crate::skill_words::STUCK_LINE), "{told}");
        assert_eq!(
            crate::skill_words::STUCK_LINE,
            "I can't handle that right now; please ask me again in a few minutes."
        );
        assert_ne!(Some(told), note_failed(&own(), &task, false, None));
    }

    /// A task for OpenClaw refused at once because OpenClaw is not the
    /// lamp's agent now (pai-tasks' `agent_not_lamp_default`) is told the
    /// lamp's short line, never as a hand-over that did not reach its agent.
    #[test]
    fn a_task_for_an_agent_not_the_lamps_now_is_told_so() {
        assert_eq!(NOT_DEFAULT_CODE, pai_tasks::direct::NOT_DEFAULT);
        assert_eq!(SWITCHED_WORDS, pai_tasks::direct::SWITCHED);
        let task = task("openclaw", json!([]));
        let code = told_code(Some(pai_tasks::direct::NOT_DEFAULT), Some(3_600_000));
        let told = note_failed(&own(), &task, false, code).unwrap();
        assert!(
            told.contains(crate::skill_words::NOT_DEFAULT_LINE)
                && !told.contains("did not reach")
                && !told.contains("offer to try again"),
            "{told}"
        );
        assert_eq!(
            crate::skill_words::NOT_DEFAULT_LINE,
            "OpenClaw isn't the lamp's agent right now."
        );
        assert_ne!(Some(told), note_failed(&own(), &task, false, None));
    }

    /// A task whose stop the tasks part lost track of (failed, its last words
    /// pai-tasks' `direct::LOST_TRACK`, the Reviewer's P2 1 on #8996) is
    /// told Task news' `lost_track` line, said whole: never a stop told and
    /// never those words quoted as the agent's; nor its short line "has
    /// stopped". Another failure keeps the plain words.
    #[test]
    fn a_task_whose_stop_was_lost_track_of_is_told_so() {
        // The words are the tasks part's own: a change there must fail here.
        assert_eq!(LOST_TRACK_WORDS, pai_tasks::direct::LOST_TRACK);
        let task = task("hermes", json!([]));
        let data = json!({"state":"failed","answer":LOST_TRACK_WORDS,"truncated":false});
        let told = super::note(&own(), &task, &data, 0).unwrap();
        let asked = quoted(asked_text(&task).unwrap(), MOST_TASK_CHARS).0;
        let line = own()
            .lost_track
            .replace("{asked}", &asked)
            .replace("{who}", who(&task));
        assert!(told.contains(&line), "{told}");
        assert!(told.contains("Say only this, once"), "{told}");
        assert!(!told.contains("stopped without finishing"), "{told}");
        assert!(!told.contains("What it last said"), "{told}");
        assert!(!told.contains(LOST_TRACK_WORDS), "{told}");
        let other = json!({"state":"failed","answer":"I could not reach the repository."});
        let told = super::note(&own(), &task, &other, 0).unwrap();
        assert!(told.contains("What it last said"), "{told}");
    }

    /// A task ended by the lamp's agent switch (its last words pai-tasks'
    /// `direct::SWITCHED`, stopped or failed) is told the lamp's short line,
    /// never as a plain stop; another stop keeps the plain words.
    #[test]
    fn a_task_ended_by_the_agent_switch_is_told_to_ask_again() {
        let task = task("openclaw", json!([]));
        for state in ["stopped", "failed"] {
            let data =
                json!({"state":state,"answer":pai_tasks::direct::SWITCHED,"truncated":false});
            let told = super::note(&own(), &task, &data, 0).unwrap();
            // The lamp's exact line, said as written: never a prompt for
            // the chat model to word (lamp, Hermes to OpenClaw: the model
            // answered with its own small talk).
            assert_eq!(
                crate::own_line::own_words(&told),
                Some(crate::skill_words::SWITCHED_LINE),
                "{state}: {told}"
            );
            assert_eq!(
                Some(told),
                crate::agent_switch_told::ended_note(crate::language::now())
            );
        }
        let other = json!({"state":"stopped","answer":"I could not reach the repository.","truncated":false});
        let plain = super::note(&own(), &task, &other, 0).unwrap();
        assert!(
            !plain.contains(crate::skill_words::SWITCHED_LINE),
            "{plain}"
        );
        assert!(plain.contains("stopped without finishing"), "{plain}");
    }

    /// openharness#3606: a named session that was
    /// closed and reopened for the work is said reopened, and whether it
    /// starts fresh; one whose reopening wasn't confirmed is told closed,
    /// and to try again in a moment.
    #[test]
    fn a_reopened_named_session_is_said_reopened_and_an_unconfirmed_one_closed() {
        let task = task("claude", json!([]));
        let open = note_joined(&own(), &task, &json!({"name":"docs"})).unwrap();
        assert!(!open.contains("reopened"), "{open}");
        let back = note_joined(&own(), &task, &json!({"name":"docs","resumed":true})).unwrap();
        assert!(back.contains("\"I reopened that session\""), "{back}");
        assert!(
            back.contains("\"docs\"") && !back.contains("fresh"),
            "{back}"
        );
        let fresh = note_joined(&own(), &task, &json!({"ask":"Fix it","resumed":false})).unwrap();
        assert!(fresh.contains("\"I reopened that session\""), "{fresh}");
        assert!(
            fresh.contains("starts fresh, without the earlier conversation"),
            "{fresh}"
        );
        let soon = note_failed(&own(), &task, false, Some("session_resume_unconfirmed")).unwrap();
        assert!(soon.contains("That session is closed. Open it in the Harness app and ask me again, or I can start a new one in the same project. Or try again in a moment."), "{soon}");
    }

    /// `serve --reply-named` (#5535), the Reviewer-lead's P2 on #5784 at
    /// 71bf964baa: work said yes to that went into one of the person's
    /// earlier sessions is told at once, naming that session by its name,
    /// or else by what it was first asked, so a wrong one is heard: once,
    /// beside its later finish, never for a new session, one not said yes
    /// to, or one from long ago.
    #[test]
    fn work_that_joined_an_earlier_session_names_that_session_once() {
        let root = std::env::temp_dir().join(format!("task-news-joined-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let socket = root.join("request.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let joined = |id: u64, joined: Value, confirmed: bool, ms: u64| {
            json!({"id":id,"observations": if id == 1 { 1 } else { 0 },"dispatch":{"state":"accepted",
                "confirmed": if confirmed { json!({"boot_id":"boot-a"}) } else { Value::Null },
                "finished":{"boot_id":"boot-a","monotonic_ms":ms},"joined":joined}})
        };
        let items = json!([
            joined(
                1,
                json!({"name":"Docs-Update","ask":"Update the setup page"}),
                true,
                NOW - 5_000
            ),
            joined(
                2,
                json!({"ask":"Write a short book program."}),
                true,
                NOW - 5_000
            ),
            // A new session the lamp started: no `joined`.
            joined(3, Value::Null, true, NOW - 5_000),
            joined(4, json!({"name":"Docs-Update"}), false, NOW - 5_000),
            joined(5, json!({"name":"Docs-Update"}), true, NOW - JUST_MS - 1),
        ]);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                let asked: Value = serde_json::from_str(&line).unwrap();
                let answer = match (asked["op"].as_str().unwrap(), asked["id"].as_u64()) {
                    ("list", _) => json!({"ok":true,"store_id":"s1","items":items}),
                    ("get_task", Some(1)) => {
                        task("claude", json!([seen(1, "idle", "boot-a", NOW - 1_000)]))
                    }
                    ("get_task", Some(_)) => task("claude", json!([])),
                    ("get_observation", Some(1)) => {
                        json!({"ok":true,"data":{"state":"idle","answer":"Lumi, Sunny and Archie.","truncated":false}})
                    }
                    _ => json!({"ok":false}),
                };
                writeln!(stream, "{answer}").unwrap();
            }
        });
        let news = read_once(&socket, &now(), &BTreeSet::new(), &BTreeSet::new());
        let keys: Vec<&str> = news.iter().map(|news| news.key.as_str()).collect();
        assert_eq!(keys, ["s1:1:joined", "s1:1:1", "s1:2:joined"]);
        let named = &news[0].note;
        assert!(
            named.starts_with("(Nobody has spoken. ")
                && named.contains("\"Docs-Update\"")
                && !named.contains("Update the setup page")
                && named.contains("wrong one")
                && named.contains("Claude Code"),
            "{named}"
        );
        let asked = &news[2].note;
        assert!(
            asked.contains("asked to \"Write a short book program.\"")
                && asked.contains("wrong one")
                && !asked.contains("Docs-Update"),
            "{asked}"
        );
        for note in [named, asked] {
            assert!(!note.contains("lamp-") && !note.contains('/'), "{note}");
        }
        // Told once: offered or told, not again; the finish is its own.
        let offered: BTreeSet<String> = keys.iter().map(|key| (*key).to_owned()).collect();
        assert!(read_once(&socket, &now(), &BTreeSet::new(), &offered).is_empty());
        let told = BTreeSet::from(["s1:1:joined".to_owned(), "s1:2:joined".to_owned()]);
        let keys: Vec<String> = read_once(&socket, &now(), &told, &BTreeSet::new())
            .into_iter()
            .map(|news| news.key)
            .collect();
        assert_eq!(keys, ["s1:1:1"]);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// `serve --engines-ready` (openharness#1788): a hand-over refused as
    /// the engine isn't signed in on the computer is told as that, naming
    /// the computer; only a sure failure is, and any other code is told as
    /// a plain failure.
    #[test]
    fn a_hand_over_to_an_engine_signed_out_says_it_is_not_signed_in_there() {
        let signed_out = Some("engine_signed_out");
        let told = note_failed(&own(), &task("codex", json!([])), false, signed_out).unwrap();
        assert!(
            told.contains("did not reach Codex, as it isn't signed in on their computer")
                && told.contains("it has to be signed in there first")
                && !told.contains("pai-tasks"),
            "{told}"
        );
        assert_eq!(
            note_failed(&own(), &task("codex", json!([])), true, signed_out),
            note_failed(&own(), &task("codex", json!([])), true, None)
        );
        // No retry helps one Harness can't start with work: said so, and no
        // retry offered (the Reviewer-lead's P3 on #4033).
        let no_prompt = note_failed(
            &own(),
            &task("codex", json!([])),
            false,
            Some("engine_no_prompt"),
        )
        .unwrap();
        assert!(
            no_prompt.contains("trying again won't help")
                && no_prompt.contains("has to be updated first")
                && !no_prompt.contains("offer to try again"),
            "{no_prompt}"
        );
    }

    /// A hand-over not sent as the lamp is still getting ready (its
    /// OpenClaw Gateway not answering yet, or Harness not running yet,
    /// #7282) is told with the not-ready sentence, not as one that did not
    /// reach its agent.
    #[test]
    fn a_hand_over_to_a_lamp_still_getting_ready_is_told_so() {
        for code in ["openclaw_gateway_not_ready", "harness_not_running"] {
            let told =
                note_failed(&own(), &task("openclaw", json!([])), false, Some(code)).unwrap();
            assert!(
                told.contains(crate::skill_words::NOT_READY_LINE)
                    && !told.contains("did not reach")
                    && !told.contains("offer to try again"),
                "{code}: {told}"
            );
        }
    }

    /// El's P2 on #7351: a not-ready refusal is told as one only within
    /// the start window; one past it (a Gateway or Harness that stays
    /// down) is told as the plain failure, never "give me a minute" for
    /// good. Other codes pass as they are.
    #[test]
    fn a_not_ready_refusal_past_the_start_window_is_told_as_a_plain_failure() {
        let window = crate::skill_words::NOT_READY_WITHIN_MS;
        {
            let code = "harness_not_running";
            assert_eq!(told_code(Some(code), Some(60_000)), Some(code));
            assert_eq!(told_code(Some(code), Some(window)), Some(code));
            assert_eq!(told_code(Some(code), Some(window + 1)), None);
            assert_eq!(told_code(Some(code), None), None);
            let plain = note_failed(
                &own(),
                &task("openclaw", json!([])),
                false,
                told_code(Some(code), Some(3_600_000)),
            )
            .unwrap();
            assert!(
                !plain.contains(crate::skill_words::NOT_READY_LINE),
                "{code}: {plain}"
            );
        }
        assert_eq!(
            told_code(Some("folder_missing"), Some(3_600_000)),
            Some("folder_missing")
        );
        assert_eq!(told_code(None, Some(1)), None);
    }

    /// #8601: OpenClaw's Gateway not ready is told with the not-ready line
    /// whatever the lamp's uptime: lamp-update stops the Gateway on a lamp
    /// whose default isn't OpenClaw, so its cold start hours after boot is
    /// the usual case, and the person hears why, not a plain failure.
    #[test]
    fn a_gateway_not_ready_refusal_is_told_as_not_ready_whatever_the_uptime() {
        let code = "openclaw_gateway_not_ready";
        for refused in [Some(60_000), Some(3_600_000), Some(86_400_000), None] {
            let told = told_code(Some(code), refused);
            assert_eq!(told, Some(code), "{refused:?}");
            let said = note_failed(&own(), &task("openclaw", json!([])), false, told).unwrap();
            assert!(
                said.contains(crate::skill_words::NOT_READY_LINE)
                    && !said.contains("did not reach"),
                "{refused:?}: {said}"
            );
        }
    }

    /// Reviewer-two's P2 on #2875: a valid task of 250 three-byte
    /// characters made a missing folder's note of 1,043 bytes, which Live
    /// refuses after the news is marked told. Each failed note fits one
    /// written turn, cut on whole characters, and keeps its explanation,
    /// with the shipped words and with the longest a skill may give.
    #[test]
    fn a_failed_hand_over_note_fits_one_written_turn_whatever_the_task() {
        let most = pai_gemini::wire::MAX_NOTE_BYTES;
        let mut long = task("claude", json!([]));
        long["text"] = json!("界".repeat(250));
        let mut longest = own();
        longest.failed_folder = format!(
            "{} \"{{asked}}\" {{who}} {{computer}}: the folder isn't there.",
            "x".repeat(840)
        );
        assert!(longest.failed_folder.len() <= 900);
        // The longest words leave no room for the task's: they are cut away.
        for (words, kept) in [(own(), true), (longest, false)] {
            for (unsure, folder) in [(false, true), (false, false), (true, false)] {
                let told =
                    note_failed(&words, &long, unsure, folder.then_some("folder_missing")).unwrap();
                assert!(told.len() <= most, "{} bytes", told.len());
                assert!(told.ends_with(')'), "{told}");
                assert_eq!(told.contains('界'), kept || !folder, "{told}");
                if folder {
                    assert!(told.contains("their computer"), "{told}");
                    assert!(
                        told.contains("isn't on") || told.contains("the folder isn't there"),
                        "{told}"
                    );
                }
            }
        }
        // A short one is as before: nothing cut.
        let short = note_failed(&own(), &task("claude", json!([])), false, FOLDER).unwrap();
        assert!(short.contains("Suggest three 'friendly' names for a desk lamp"));
    }

    /// #8170: a start that timed out and is being checked is never told
    /// as failed: it is said as being checked, with no retry offered. Once
    /// settled, not started is said plainly, and not sure never as failed.
    #[test]
    fn a_start_being_checked_is_never_told_as_failed() {
        let item = |code: &str, ms: u64| {
            json!({"id":3,"observations":0,"dispatch":{"state":"uncertain","code":code,
                "confirmed":{"boot_id":"boot-a"},
                "finished":{"boot_id":"boot-a","monotonic_ms":ms}}})
        };
        let checking = item("start_checking", NOW - 5_000);
        assert_eq!(failed_hand_over(&checking, &now()), None);
        assert!(checking_hand_over(&checking, &now()));
        assert!(!checking_hand_over(
            &item("start_checking", NOW - JUST_MS - 1),
            &now()
        ));
        assert!(!checking_hand_over(
            &item("start_unsure", NOW - 5_000),
            &now()
        ));
        assert_eq!(
            failed_hand_over(&item("start_unsure", NOW - 5_000), &now()),
            Some(true)
        );
        let task = task("claude", json!([]));
        let said = note_checking(&own(), &task).unwrap();
        // The ruling's honest line (#8240, 04:16): not sure yet, told if it
        // does; never "did not start" before the window ends.
        assert!(said.contains("not sure yet whether it started"), "{said}");
        assert!(said.contains("I'll tell you if it does."), "{said}");
        assert!(
            said.contains("never that it did not start or failed"),
            "{said}"
        );
        assert!(!said.contains("offer to try again"), "{said}");
        let unsure = note_failed(&own(), &task, true, Some("start_unsure")).unwrap();
        assert!(unsure.contains("not sure"), "{unsure}");
        assert!(unsure.contains("never that it failed"), "{unsure}");
        assert!(!unsure.contains("did not reach"), "{unsure}");
        let never = note_failed(&own(), &task, false, Some("not_started")).unwrap();
        assert!(never.contains("did not start"), "{never}");
        assert!(never.contains("fifteen minutes"), "{never}");
        // The built-in words are the skill's own.
        let built_in = NewsWords::built_in();
        assert_eq!(own().checking, built_in.checking);
        assert_eq!(own().failed_not_started, built_in.failed_not_started);
        assert_eq!(own().start_unsure, built_in.start_unsure);
    }

    /// #560, V1's third lesson: Harness accepted work and its agent never
    /// answered (V1 held the run 15 minutes and said nothing). pai-tasks'
    /// watch keeps no look that is not settled, so a task whose agent reads
    /// `offline`, or idle with nothing asked, has no look to tell; past its start
    /// window pai-tasks keeps its never-begun read as `failed` with nothing
    /// answered (`pai_tasks::engine`'s `never_began`, its own test). Here
    /// work accepted half an hour ago whose one kept look is that: the
    /// person hears, once, that it stopped without finishing.
    #[test]
    fn work_whose_agent_never_answers_after_it_was_accepted_is_told() {
        let root = std::env::temp_dir().join(format!("task-news-silent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let socket = root.join("request.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        const ACCEPTED: u64 = NOW - 30 * 60_000;
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                let asked: Value = serde_json::from_str(&line).unwrap();
                let answer = match (asked["op"].as_str().unwrap(), asked["id"].as_u64()) {
                    ("list", _) => json!({"ok":true,"store_id":"s1","items":[
                        {"id":4,"observations":1,"dispatch":{"state":"accepted",
                            "confirmed":{"boot_id":"boot-a"},
                            "finished":{"boot_id":"boot-a","monotonic_ms":ACCEPTED}}}]}),
                    ("get_task", Some(4)) => {
                        task("claude", json!([seen(1, "failed", "boot-a", NOW - 60_000)]))
                    }
                    ("get_observation", Some(4)) => json!({"ok":true,"data":{"state":"failed",
                        "answer":"","truncated":false,"tools":0}}),
                    _ => json!({"ok":false}),
                };
                writeln!(stream, "{answer}").unwrap();
            }
        });
        let news = read_once(&socket, &now(), &BTreeSet::new(), &BTreeSet::new());
        let again = read_once(
            &socket,
            &now(),
            &BTreeSet::from(["s1:4:1".to_owned()]),
            &BTreeSet::new(),
        );
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            news.len(),
            1,
            "half an hour without an answer from the agent is news"
        );
        assert_eq!(news[0].key, "s1:4:1");
        assert!(news[0].note.contains("Claude Code"), "{}", news[0].note);
        assert!(again.is_empty(), "told once");
    }

    /// The reviewer on #1425: the tasks part restarted between the voice's
    /// `status` and its `told`, so the `told` names the old session and is
    /// refused as `stale_session`. The store is read again, and the `told`
    /// sent with the new session is taken.
    #[test]
    fn a_told_refused_across_a_restart_of_the_tasks_part_is_sent_again() {
        let root = std::env::temp_dir().join(format!("task-told-restart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let (sent, lines) = mpsc::channel();
        for (name, answers) in [
            (
                "request.sock",
                vec![
                    json!({"ok":true,"store_id":"s1","revision":4,"summary":{"session_id":"old"}}),
                    json!({"ok":true,"store_id":"s1","revision":4,"summary":{"session_id":"new"}}),
                ],
            ),
            (
                "voice.sock",
                vec![
                    json!({"ok":false,"error":"stale_session"}),
                    json!({"ok":true,"told":true}),
                ],
            ),
        ] {
            let listener = UnixListener::bind(root.join(name)).unwrap();
            let sent = sent.clone();
            std::thread::spawn(move || {
                for (stream, answer) in listener.incoming().zip(answers) {
                    let mut stream = stream.unwrap();
                    let mut line = String::new();
                    BufReader::new(&stream).read_line(&mut line).unwrap();
                    let _ = sent.send(serde_json::from_str::<Value>(&line).unwrap());
                    writeln!(stream, "{answer}").unwrap();
                }
            });
        }
        assert_eq!(send_told(&root, "s1:2:4"), Sent::Done);
        let told: Vec<Value> = lines
            .try_iter()
            .filter(|line| line["op"] == "told")
            .collect();
        assert_eq!(told.len(), 2);
        assert_eq!(
            (told[0]["session_id"].clone(), told[1]["session_id"].clone()),
            (json!("old"), json!("new"))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// When news is first told, stepping every 100 ms from `from` to 40 s
    /// on: a person speaks over `person`, the lamp over `lamp` (start and
    /// end), and the turn lasts while either does. In tenths of a second
    /// after `from`.
    fn first_told(
        at_pause: bool,
        from: u64,
        person: &[(u64, u64)],
        lamp: &[(u64, u64)],
    ) -> Option<u64> {
        const S: u64 = 1_000_000;
        let last = |spans: &[(u64, u64)], now: u64| {
            spans
                .iter()
                .filter(|(start, _)| *start <= now)
                .map(|(_, end)| (*end).min(now))
                .max()
        };
        (from..=from + 40 * S).step_by(100_000).find_map(|now| {
            let speech = last(person, now).unwrap_or(0);
            let spoke = last(lamp, now);
            let turn = speech.max(spoke.unwrap_or(0));
            let paused = now.saturating_sub(speech) >= PAUSE_US;
            quiet_for_news(at_pause, now, turn, spoke, speech, paused)
                .then_some((now - from) / 100_000)
        })
    }

    /// The first builder on #1161: 1 s after the lamp's own reply is the
    /// person's turn, not a pause. The lamp's reply ends; the person starts
    /// at 1.2 s and talks 2 s: the news waits for that line to end and 1 s
    /// more (4.2 s), never told at 1 s. Nobody starts: it is told 3 s after
    /// the lamp's words (`AFTER_LAMP_US`), not at 1 s.
    #[test]
    fn after_the_lamps_own_words_news_waits_for_the_persons_turn() {
        const S: u64 = 1_000_000;
        let ended = 200 * S;
        let lamp = [(ended - 4 * S, ended)];
        let answered = [
            (ended - 6 * S, ended - 5 * S),
            (ended + 1_200_000, ended + 3_200_000),
        ];
        assert_eq!(first_told(true, ended, &answered, &lamp), Some(42));
        let asked = [(ended - 6 * S, ended - 5 * S)];
        assert_eq!(first_told(true, ended, &asked, &lamp), Some(30));
        // The reviewer on #1161: the lamp's own voice, scored as speech for
        // 0.2 s after its words end while the microphone falls back to its
        // floor, is not someone starting: still 3 s, not 1.2 s.
        let echoed = [(ended - 6 * S, ended - 5 * S), (ended, ended + 200_000)];
        assert_eq!(first_told(true, ended, &echoed, &lamp), Some(30));
        // A quick "yes" begun inside that tail and ending past it is the
        // person's: told 1 s after it, at 1.6 s.
        let yes = [
            (ended - 6 * S, ended - 5 * S),
            (ended + 250_000, ended + 600_000),
        ];
        assert_eq!(first_told(true, ended, &yes, &lamp), Some(16));
        // Without the switch, 15 s after the last turn either way.
        assert_eq!(first_told(false, ended, &asked, &lamp), Some(150));
    }

    /// #1854: news of Devin's work names Devin, as each engine's names its
    /// own agent; an engine the voice doesn't know is Claude Code, as before.
    #[test]
    fn news_names_the_agent_each_engine_is() {
        for (engine, name) in [
            ("claude", "Claude Code"),
            ("codex", "Codex"),
            ("opencode", "OpenCode"),
            ("devin", "Devin"),
            ("devin-cloud", "Devin"),
            ("a_later_engine", "Claude Code"),
        ] {
            assert_eq!(who(&json!({"target":{"engine":engine}})), name, "{engine}");
        }
        // A question in Devin Cloud's answer is said, with where it's
        // answered; other engines' news is as before.
        let task =
            |engine: &str| json!({"text":"Reply in the release thread","target":{"engine":engine}});
        let done = json!({"state":"idle","answer":"Which release do you mean, 2.1 or 2.2?"});
        let cloud = note(&own(), &task("devin-cloud"), &done, 0).unwrap();
        assert!(
            cloud.contains("If its answer asks them something"),
            "{cloud}"
        );
        assert!(
            cloud.contains("answer it in the Devin session in Harness"),
            "{cloud}"
        );
        let plain = note(&own(), &task("claude"), &done, 0).unwrap();
        assert!(!plain.contains("asks them something"), "{plain}");
        // Devin Cloud's work is on no computer of theirs.
        assert_eq!(
            their_computer(&json!({"target":{"engine":"devin-cloud"},"target_alias":"devin"})),
            "the Devin session in Harness"
        );
        assert_eq!(
            their_computer(&json!({"target":{"engine":"devin"},"target_alias":"devin"})),
            "their computer"
        );
    }

    /// #5978: work done on the lamp itself is told as done here on the
    /// lamp, and the rest as on the lamp; work on a computer as before.
    #[test]
    fn work_done_on_the_lamp_is_told_as_done_here() {
        let done =
            json!({"state":"idle","answer":"A short poem about the rain.","truncated":false});
        let fetched = |joined: Value| {
            json!({"text":"Write a poem","target":{"engine":"hermes"},
            "task":{"target_alias":"lamp","dispatch":{"joined_on":joined}}})
        };
        assert!(on_the_lamp(&fetched(Value::Null)));
        assert_eq!(their_computer(&fetched(Value::Null)), "the lamp");
        // The lamp's own engine is never named (the owner, #7930).
        assert_eq!(who(&fetched(Value::Null)), crate::agent_tasks::OWN_ENGINE);
        let elsewhere = fetched(json!({"alias":"office","machine_id":"m","engine":"codex"}));
        assert!(!on_the_lamp(&elsewhere));
        assert_eq!(their_computer(&elsewhere), "their computer");
        assert_eq!(who(&elsewhere), "Codex");
        let on = |alias: &str, engine: &str| json!({"text":"Write a poem","target":{"engine":engine},"target_alias":alias});
        let lamp = note(&own(), &on("lamp", "hermes"), &done, 0).unwrap();
        assert!(!lamp.contains("Hermes"), "{lamp}");
        assert!(lamp.ends_with(&format!("{})", *ON_THE_LAMP)), "{lamp}");
        assert_eq!(their_computer(&on("lamp", "hermes")), "the lamp");
        let office = note(&own(), &on("office", "claude"), &done, 0).unwrap();
        assert!(!office.contains("on the lamp"), "{office}");
        assert_eq!(their_computer(&on("office", "claude")), "their computer");
        // A computer someone named `lamp` by hand is no lamp.
        assert_eq!(their_computer(&on("lamp", "claude")), "their computer");
    }

    /// #9646, #9647: work done by Codex or Claude Code on the lamp itself
    /// (one of the lamp's own engines, as the tasks part said them) is told
    /// as done here on the lamp, never naming it; without it among the
    /// lamp's engines, a computer named `lamp` by hand stays a computer.
    #[test]
    fn work_done_by_codex_or_claude_on_the_lamp_is_told_as_done_here() {
        let done =
            json!({"state":"idle","answer":"A short poem about the rain.","truncated":false});
        for (engine, name) in [("codex", "Codex"), ("claude", "Claude Code")] {
            let on =
                json!({"text":"Write a poem","target":{"engine":engine},"target_alias":"lamp"});
            crate::agent_tasks::tests::lamp_engines_here(Some(&["hermes"]));
            assert!(!on_the_lamp(&on), "{engine}");
            assert_eq!(their_computer(&on), "their computer");
            crate::agent_tasks::tests::lamp_engines_here(Some(&[engine, "hermes"]));
            assert!(on_the_lamp(&on), "{engine}");
            assert_eq!(who(&on), crate::agent_tasks::OWN_ENGINE);
            assert_eq!(their_computer(&on), "the lamp");
            let lamp = note(&own(), &on, &done, 0).unwrap();
            assert!(!lamp.contains(name), "{lamp}");
            assert!(lamp.ends_with(&format!("{})", *ON_THE_LAMP)), "{lamp}");
            crate::agent_tasks::tests::lamp_engines_here(None);
        }
    }

    /// A skill the agent did by its page ends in the lamp's own words, whole or not; other work
    /// done here is news as before.
    #[test]
    fn a_skill_done_by_its_page_ends_as_the_lamps_own_doing() {
        let done = json!({"state":"idle","truncated":false,
            "answer":"That was me, a cat who slept too long."});
        let work = |task: Value| {
            json!({"text":"be a cat waking up","task":task,"target":{"engine":"openclaw"},
                "target_alias":"lamp"})
        };
        let skill = work(json!({"skill":"act-it-out"}));
        let own_words = note(&own(), &skill, &done, 0).unwrap();
        for has in [
            "be a cat waking up",
            "That was me, a cat",
            "with your own body and light",
        ] {
            assert!(own_words.contains(has), "{own_words}");
        }
        for not in [
            "News from work",
            "on the lamp",
            crate::agent_tasks::OWN_ENGINE,
        ] {
            assert!(!own_words.contains(not), "{own_words}");
        }
        assert!(
            own_words.contains("You have just finished what"),
            "{own_words}"
        );
        let late = note(&own(), &skill, &done, JUST_MS + 1).unwrap();
        assert!(
            late.contains("(Nobody has spoken. A while ago you finished what they asked you for, and you have not told them yet: \"be a cat"),
            "{late}"
        );
        let other = note(&own(), &work(json!({})), &done, 0).unwrap();
        assert!(other.contains(&*ON_THE_LAMP), "{other}");
        for state in ["failed", "stopped"] {
            let ended = json!({"state":state,"answer":"","truncated":false});
            let told = note(&own(), &skill, &ended, 0).unwrap();
            assert!(told.contains("You didn't get to the end"), "{told}");
            assert!(!told.contains(crate::agent_tasks::OWN_ENGINE), "{told}");
        }
    }

    /// #6226: work done by OpenClaw on the lamp itself is told as done
    /// here on the lamp, as Hermes's, never naming either (#7930).
    #[test]
    fn work_done_by_openclaw_on_the_lamp_is_told_as_done_here() {
        let done =
            json!({"state":"idle","answer":"A short poem about the rain.","truncated":false});
        let on =
            json!({"text":"Write a poem","target":{"engine":"openclaw"},"target_alias":"lamp"});
        assert!(on_the_lamp(&on));
        assert_eq!(who(&on), crate::agent_tasks::OWN_ENGINE);
        assert_eq!(their_computer(&on), "the lamp");
        let lamp = note(&own(), &on, &done, 0).unwrap();
        assert!(!lamp.contains("OpenClaw"), "{lamp}");
        assert!(lamp.ends_with(&format!("{})", *ON_THE_LAMP)), "{lamp}");
        let office =
            json!({"text":"Write a poem","target":{"engine":"openclaw"},"target_alias":"office"});
        assert!(!on_the_lamp(&office));
        assert_eq!(their_computer(&office), "their computer");
    }

    /// "Stop that task" (`crate::task_asked`): a task that ended
    /// `stopped_by_person` is never told as stopped or failed, nor its
    /// hand-over as one that failed: its stop line was said already. An
    /// ordinary stop beside it is still told.
    #[test]
    fn stop_news_never_tells_a_task_the_person_stopped() {
        let root = std::env::temp_dir().join(format!("task-news-stop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let socket = root.join("request.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                let asked: Value = serde_json::from_str(&line).unwrap();
                let answer = match (asked["op"].as_str().unwrap(), asked["id"].as_u64()) {
                    ("list", _) => json!({"ok":true,"store_id":"s-news-stop","items":[
                        {"id":1,"observations":1},
                        {"id":2,"observations":1},
                        {"id":3,"observations":0,"dispatch":{"state":"not_sent",
                            "code":crate::task_asked::STOPPED_BY_PERSON,"confirmed":{"monotonic_ms":NOW - 2_000},
                            "finished":{"boot_id":"boot-a","monotonic_ms":NOW - 1_000}}}]}),
                    ("get_task", Some(1)) => {
                        task("claude", json!([seen(1, "stopped", "boot-a", NOW - 1_000)]))
                    }
                    ("get_task", Some(2)) => {
                        task("codex", json!([seen(2, "stopped", "boot-a", NOW - 1_000)]))
                    }
                    ("get_task", Some(3)) => task("claude", json!([])),
                    ("get_observation", Some(1)) => json!({"ok":true,"data":{"state":"stopped",
                        "answer":"","code":crate::task_asked::STOPPED_BY_PERSON,"truncated":false}}),
                    ("get_observation", Some(2)) => json!({"ok":true,"data":{"state":"stopped",
                        "answer":"I could not reach the repository.","truncated":false}}),
                    _ => json!({"ok":false}),
                };
                writeln!(stream, "{answer}").unwrap();
            }
        });
        let news = read_once(&socket, &now(), &BTreeSet::new(), &BTreeSet::new());
        let keys: Vec<&str> = news.iter().map(|news| news.key.as_str()).collect();
        assert_eq!(keys, ["s-news-stop:2:2"], "{news:?}");
        std::fs::remove_dir_all(root).unwrap();
    }
}
