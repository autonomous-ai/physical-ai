//! The memory's nightly pass, done by the voice (`PAI_MEMORY_NIGHTLY`,
//! the memory owner's extraction plan C, step B, 3 Nov). The night runner
//! is adapted from the Tiers night (`tiers_night`, #5000, on Tiers' own
//! bounds from the first builder on #4710), ported to Days.
//!
//! pai-memory runs with no network, so the pass is split: for each known
//! person heard on an earlier day, the voice asks Days for that day's
//! bounded input (`nightly_prepare`), sends it to the lamp's model through
//! the relay (the same client the voice's replies use), and gives the
//! model's proposal back (`nightly_apply`), where Days checks each item
//! alone and keeps the good ones. The contract is
//! `docs/memory.md` "The nightly pass".
//!
//! Only with `PAI_MEMORY_NIGHTLY=on` in the voice's environment, the
//! memory's socket, the second route's file and its relay
//! (`deepseek_base_url`): then one thread of its own, which every
//! [`LOOK_EVERY`] does nothing unless all of these hold:
//!
//! - it is the lamp's night ([`NIGHT_FROM_HOUR`] to [`NIGHT_UNTIL_HOUR`],
//!   local);
//! - nobody is speaking to the lamp or being answered now ([`talk`], told
//!   by the voice's own loop at each pass);
//! - the privacy slide is open and has been told within [`OPEN_FRESH`]
//!   ([`privacy`], from the privacy gate);
//! - this night's calls, bytes and tokens are under [`NIGHT_CALLS`],
//!   [`NIGHT_BYTES`] and [`NIGHT_TOKENS`].
//!
//! Only a known person's own scope ([`pai_msgs::known::is_person_id`]):
//! never the room, a rules scope or a guest. The people are those the
//! eyes knew at the lamp ([`Lamp::at_lamp`]) when someone had spoken since
//! the night thread's last look (every [`LOOK_EVERY`], off the turn's
//! path; the memory's writer runs in the route workers, so this is how the
//! voice's own process learns who talked), on a day before today, at most
//! [`MOST_PENDING`] of them at once; held in memory only. Days itself gives only
//! the person's own records: their own words, and, for the lamp's news of
//! what became of work they handed to their agent (#10672), only each
//! task's ask (their words handing it over) and how it ended, never the
//! news line itself.
//!
//! A call is bounded by [`CALL_TIMEOUT`] and stops at once, the call in
//! flight dropped and nothing applied, when the slide closes; the batch is
//! asked again at a later look (Days gives the same job back). Speech does
//! not stop it: the call is away from the answers, on a connection of its
//! own, and what it brings is given to Days once no turn is open, so Days
//! has only the answers to serve meanwhile. A day is read when a reply was
//! read, never because a call was made: after a reply the voice cannot
//! read, or a call that timed out, nothing is applied, and the day is set
//! aside until the next local day, so the other days go on and nothing is
//! retried in a loop. With [`RETRY_ENVIRONMENT`] on, it is first asked
//! once more the same day, within the caps. Nothing of it is
//! ever said or shown: the module has no speech, ring or bus of its own.
//!
//! While a day waits and the night may not work, the journal says so, with
//! the reason, once each time the reason changes ([`Step::Waiting`]).
//!
//! With [`ANY_QUIET_ENVIRONMENT`] on too (#9396, on in the product, #9674), the hours
//! are dropped: at any hour, once a day has ended, at the first look where
//! nobody is talking and the slide and the budget hold, the budget counted
//! per local day with the same caps; weekly chapters follow the same gate.
//! Days is what knows which days are over and unread, however long ago
//! (`nightly_pending`, ids and days only): the voice asks it at the
//! thread's first look, when the local day turns and after each day read,
//! the oldest first; with no answer it asks again at each later look.
//! Off, the hours hold and Days is not asked.
//!
//! Off, none of it runs and [`stir`] and [`privacy`] are one atomic load. The day's words are held only for the call and never
//! journalled: the journal has counts per kind and reason, never text or a
//! person's id.
use futures_util::{FutureExt, future::LocalBoxFuture};
use pai_local_time::LocalTime;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

/// The whole pass: `on` only.
pub const ENVIRONMENT: &str = "PAI_MEMORY_NIGHTLY";
/// Patterns asked for and sent `patterns:true`: `on` only.
pub const PATTERNS_ENVIRONMENT: &str = "PAI_MEMORY_NIGHTLY_PATTERNS";
/// Feelings asked for and sent `feelings:true`: `on` only.
pub const FEELINGS_ENVIRONMENT: &str = "PAI_MEMORY_NIGHTLY_FEELINGS";
/// Weekly chapters (B2): `on` only, and only with [`ENVIRONMENT`] on. Each
/// known person heard in a week gets one call for that week's chapter, the
/// first night after it ends, after that night's days; and a recall of
/// theirs naming a day or span is told their chapters of it
/// ([`chapters_on`]).
pub const CHAPTERS_ENVIRONMENT: &str = "PAI_MEMORY_WEEKLY_CHAPTERS";
/// A day's call that timed out or gave a reply that did not read is asked
/// once more before its job is closed empty: `on` only (#9378).
pub const RETRY_ENVIRONMENT: &str = "PAI_NIGHTLY_RETRY_ONCE";
/// The night at any hour after a day ends, and every unread day asked of
/// Days (#9396): `on` only, with [`ENVIRONMENT`] on; off unless set.
pub const ANY_QUIET_ENVIRONMENT: &str = "PAI_NIGHTLY_ANY_QUIET";
/// Nightly summaries (#9395, on in the product, #9674): `on` only, and only with
/// [`ENVIRONMENT`] on. A known person with a day applied tonight gets one
/// call for their summary, after their days; the owner's days and summary
/// come first, and while they wait the night's last call is theirs.
pub const SUMMARY_ENVIRONMENT: &str = "PAI_MEMORY_NIGHTLY_SUMMARY";
/// A week waits for its chapter this many days after its Sunday at most.
pub const WEEKS_BACK: i64 = 7;
/// The drop reasons Days counts for a chapter; any other key is not read.
pub const CHAPTER_REASONS: [&str; 7] = [
    "shape",
    "unknown_source",
    "forgotten",
    "grounded",
    "private_kind",
    "full",
    "done",
];
/// The night's hours, local.
pub const NIGHT_FROM_HOUR: u8 = 3;
pub const NIGHT_UNTIL_HOUR: u8 = 6;
/// The privacy slide counts as open only when told so this recently.
pub const OPEN_FRESH: Duration = Duration::from_secs(1);
/// How often the thread looks whether it may work, with nothing in hand.
pub const LOOK_EVERY: Duration = Duration::from_secs(60);
/// The most one model call may take.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(60);
/// A night's calls, bytes (prompt and reply) and tokens at most. The
/// tokens are the relay's own count (`usage`) when it gives one, else one
/// token a byte; before a call, its prompt's bytes over [`BYTES_A_TOKEN`]
/// plus [`REPLY_TOKENS`] must fit what is left.
pub const NIGHT_CALLS: u32 = 16;
pub const NIGHT_BYTES: u64 = 1 << 20;
pub const NIGHT_TOKENS: u64 = 200_000;
pub const BYTES_A_TOKEN: u64 = 3;
pub const REPLY_TOKENS: u64 = 8_192;
/// How long the memory's socket is waited for a prepare or an apply.
pub const MEMORY_WAIT: Duration = Duration::from_secs(3);
/// A prepare's answer at most: Days' 64 KiB input and its framing.
pub const MOST_PREPARE_BYTES: u64 = 80 * 1024;
/// A model reply at most: what still fits Days' 64 KiB request line.
pub const MOST_REPLY_BYTES: usize = 60 * 1024;
/// Days' request line at most (`pai_memory::protocol::MOST_LINE_BYTES`).
pub const MOST_LINE_BYTES: usize = 64 * 1024;
/// People and days held for a pass at most, the oldest first: Days has the
/// rest, and is asked again after each day read.
pub const MOST_PENDING: usize = 32;
/// How often a call in flight looks whether it must stop.
const STOP_CHECK: Duration = Duration::from_millis(20);

/// The item kinds of an apply's answer, in Days' order.
pub const KINDS: [&str; 6] = ["episode", "fact", "profile", "pattern", "ahead", "feeling"];
/// The drop reasons Days counts; any other key is not read.
pub const REASONS: [&str; 18] = [
    "shape",
    "unknown_source",
    "forgotten",
    "lamp_words",
    "question",
    "restates",
    "private_kind",
    "range",
    "days",
    "date",
    "supersede",
    "profile_cap",
    "off",
    "too_many",
    "full",
    "fingerprint",
    "skip",
    "retire",
];

static ON: AtomicBool = AtomicBool::new(false);
static CHAPTERS: AtomicBool = AtomicBool::new(false);

/// Whether a recall is told chapters: [`CHAPTERS_ENVIRONMENT`] and
/// [`ENVIRONMENT`] both `on` when the voice started. Off, one load.
pub fn chapters_on() -> bool {
    CHAPTERS.load(Ordering::Relaxed)
}

/// A route's worker's own [`chapters_on`]: its recall runs there, in a
/// cleared environment where no night starts, so it reads
/// [`CHAPTERS_ENVIRONMENT`] and [`ENVIRONMENT`] itself, both `on` as
/// `worker_command` passes them. Only ever switches it on, never off.
pub fn chapters_from_environment() {
    let on = |name: &str| switched_on(pai_env::var(name).ok().as_deref());
    if on(ENVIRONMENT) && on(CHAPTERS_ENVIRONMENT) {
        CHAPTERS.store(true, Ordering::Relaxed);
    }
}
/// Speech or a line: each moves it on.
static STIRS: AtomicU64 = AtomicU64::new(0);
/// The slide closing: each time moves it on.
static SHUTS: AtomicU64 = AtomicU64::new(0);
static OPEN_AT_US: AtomicU64 = AtomicU64::new(0);
/// Someone is speaking to the lamp or being answered.
static TALKING: AtomicBool = AtomicBool::new(false);

/// Someone spoke, or a line was handed on: whoever the eyes know at the
/// lamp has a day to read. Off, one load.
pub fn stir() {
    if ON.load(Ordering::Relaxed) {
        STIRS.fetch_add(1, Ordering::Relaxed);
    }
}

/// Whether a person's turn is open now, from their first word to the end
/// of the answer, as the voice's loop knows it at each pass: the night
/// begins no call meanwhile. Off, one load.
pub fn talk(open: bool) {
    if ON.load(Ordering::Relaxed) {
        TALKING.store(open, Ordering::Relaxed);
    }
}

/// Held by the voice's loop: when it ends, however it ends, no turn is
/// open any more.
pub struct TalkEnds;
impl Drop for TalkEnds {
    fn drop(&mut self) {
        talk(false);
    }
}

/// The privacy gate's latest: open (input allowed) or not. Closed stops a
/// call in flight at once. Off, one load.
pub fn privacy(open: bool) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    if open {
        OPEN_AT_US.store(pai_ipc::monotonic_us(), Ordering::Relaxed);
    } else if OPEN_AT_US.swap(0, Ordering::Relaxed) != 0 {
        SHUTS.fetch_add(1, Ordering::Relaxed);
    }
}

/// Whether a switch's value is `on`.
pub fn switched_on(value: Option<&str>) -> bool {
    value == Some("on")
}

/// What the lamp is doing, as the night reads it.
pub trait Lamp: Send {
    /// Moves on with every stir ([`stir`]).
    fn stirs(&self) -> u64;
    /// Moves on with every closing of the slide.
    fn shuts(&self) -> u64;
    /// Someone is speaking to the lamp or being answered now ([`talk`]).
    fn talking(&self) -> bool;
    /// The slide open, and told so within [`OPEN_FRESH`].
    fn open(&self) -> bool;
    /// The memory's id of the known person the eyes see at the lamp now.
    fn at_lamp(&self) -> Option<String>;
    /// The lamp's owner's memory ids, none when it has no owner.
    fn owners(&self) -> Vec<String> {
        Vec::new()
    }
}

/// The lamp as [`stir`], [`talk`] and [`privacy`] tell it, and the eyes'
/// known answer.
pub struct Told;
impl Lamp for Told {
    fn stirs(&self) -> u64 {
        STIRS.load(Ordering::Relaxed)
    }
    fn shuts(&self) -> u64 {
        SHUTS.load(Ordering::Relaxed)
    }
    fn talking(&self) -> bool {
        TALKING.load(Ordering::Relaxed)
    }
    fn open(&self) -> bool {
        let at = OPEN_AT_US.load(Ordering::Relaxed);
        at != 0 && pai_ipc::monotonic_us().saturating_sub(at) < OPEN_FRESH.as_micros() as u64
    }
    fn at_lamp(&self) -> Option<String> {
        crate::known_faces::known_from_environment()
            .map(|name| crate::known_faces::memory_person(&name))
    }
    fn owners(&self) -> Vec<String> {
        crate::person::owner_ids()
    }
}

/// Days' two nightly ops: each takes the request line and gives Days'
/// answer, or nothing when none came.
pub trait Memory: Send {
    fn prepare(&mut self, line: &Value) -> Option<Value>;
    fn apply(&mut self, line: &Value) -> Option<Value>;
    /// A weekly chapter's op (`weekly_prepare`, `weekly_apply`); none
    /// unless Days has them.
    fn weekly(&mut self, _line: &Value) -> Option<Value> {
        None
    }
    /// `nightly_pending` (#9396); none unless Days has it.
    fn pending(&mut self, _line: &Value) -> Option<Value> {
        None
    }
    /// A summary's op (`summary_prepare`, `summary_apply`); none unless
    /// Days has them.
    fn summary(&mut self, _line: &Value) -> Option<Value> {
        None
    }
}

/// Days on its socket.
pub struct Socket(pub PathBuf);
impl Memory for Socket {
    fn prepare(&mut self, line: &Value) -> Option<Value> {
        crate::tools::exchange_up_to(&self.0, line, MEMORY_WAIT, MOST_PREPARE_BYTES)
    }
    fn apply(&mut self, line: &Value) -> Option<Value> {
        crate::tools::exchange(&self.0, line, MEMORY_WAIT)
    }
    fn weekly(&mut self, line: &Value) -> Option<Value> {
        crate::tools::exchange_up_to(&self.0, line, MEMORY_WAIT, MOST_PREPARE_BYTES)
    }
    fn pending(&mut self, line: &Value) -> Option<Value> {
        crate::tools::exchange_up_to(&self.0, line, MEMORY_WAIT, MOST_PREPARE_BYTES)
    }
    fn summary(&mut self, line: &Value) -> Option<Value> {
        crate::tools::exchange_up_to(&self.0, line, MEMORY_WAIT, MOST_PREPARE_BYTES)
    }
}

/// The Monday (days since 1970-01-01) of the week of local day `day`.
pub fn monday_of(day: i64) -> i64 {
    // 1970-01-01 was a Thursday.
    day - (day + 3).rem_euclid(7)
}

/// The `nightly_prepare` line for `person`'s `day` (`YYYY-MM-DD`), after
/// record `after_id`; `settle:true` only with settling on, and
/// `knowledge:true` (#9425) only with [`PATTERNS_ENVIRONMENT`] on for the
/// lamp's owner ([`Lamp::owners`]): Days then lists their live patterns,
/// and one seen again grows. An older pai-memory refuses the field, so the
/// voice and the memory ship together.
pub fn prepare_line(
    person: &str,
    day: &str,
    after_id: u64,
    settle: bool,
    knowledge: bool,
) -> Value {
    let mut line = json!({"op":"nightly_prepare","person":person,"day":day,"after_id":after_id});
    if settle {
        line["settle"] = json!(true);
    }
    if knowledge {
        line["knowledge"] = json!(true);
    }
    line
}

/// The `nightly_apply` line: the switches passed through as the contract
/// says, and the proposal as the model gave it. A line over Days'
/// [`MOST_LINE_BYTES`] carries an empty proposal instead, which closes the
/// job with nothing kept.
pub fn apply_line(person: &str, job: &str, switches: Switches, proposal: Value) -> Value {
    let line = |proposal| {
        let mut line = json!({"op":"nightly_apply","person":person,"job":job,
            "patterns":switches.patterns,"feelings":switches.feelings,"proposal":proposal});
        if switches.settle {
            line["settle"] = json!(true);
        }
        line
    };
    let full = line(proposal);
    if full.to_string().len() < MOST_LINE_BYTES {
        full
    } else {
        line(json!({}))
    }
}

/// What a prepare gave: the job, the model's input, and where the next
/// batch of the day starts when there is one.
#[derive(Debug, PartialEq)]
pub struct Prepared {
    pub job: String,
    pub input: Value,
    /// The last record's id, when Days said `more:true`.
    pub more_after: Option<u64>,
}

/// A prepare Days refused, or answered not as the contract has it.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused;

/// A prepare's answer read: a job, `Ok(None)` for `"reason":"nothing"`,
/// or [`Refused`].
pub fn prepared_of(answer: &Value) -> Result<Option<Prepared>, Refused> {
    if answer["ok"] != true {
        return Err(Refused);
    }
    if answer.get("input").is_none() && answer["reason"] == "nothing" {
        return Ok(None);
    }
    let input = answer
        .get("input")
        .filter(|input| input.is_object())
        .ok_or(Refused)?;
    let job = input["job"]
        .as_str()
        .filter(|job| !job.is_empty())
        .ok_or(Refused)?;
    let records = input["records"].as_array().ok_or(Refused)?;
    let last = records
        .iter()
        .filter_map(|record| record["id"].as_u64())
        .max();
    let more_after = if input["more"] == true { last } else { None };
    Ok(Some(Prepared {
        job: job.to_owned(),
        input: input.clone(),
        more_after,
    }))
}

/// An apply's counts: accepted and dropped per kind ([`KINDS`]) and the
/// drop reasons ([`REASONS`]). Only these keys and whole numbers are read,
/// so nothing else of an answer can reach the journal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub accepted: [u64; 6],
    pub dropped: [u64; 6],
    pub reasons: [u64; 16],
}

impl Counts {
    pub fn of(answer: &Value) -> Option<Self> {
        if answer["ok"] != true {
            return None;
        }
        let read = |object: &Value, keys: &[&str], into: &mut [u64]| {
            for (key, count) in keys.iter().zip(into.iter_mut()) {
                *count = object[key].as_u64().unwrap_or(0);
            }
        };
        let mut counts = Self::default();
        read(&answer["accepted"], &KINDS, &mut counts.accepted);
        read(&answer["dropped"], &KINDS, &mut counts.dropped);
        read(&answer["reasons"], &REASONS, &mut counts.reasons);
        Some(counts)
    }

    pub fn accepted_total(&self) -> u64 {
        self.accepted.iter().sum()
    }

    pub fn dropped_total(&self) -> u64 {
        self.dropped.iter().sum()
    }

    /// The journal's words: kinds and reasons with their counts.
    pub fn told(&self) -> String {
        format!(
            "accepted {} ({}), dropped {} ({}), reasons {}",
            self.accepted_total(),
            nonzero(&KINDS, &self.accepted),
            self.dropped_total(),
            nonzero(&KINDS, &self.dropped),
            self.reasons_told()
        )
    }

    /// The drop reasons counted, or `none`.
    pub fn reasons_told(&self) -> String {
        nonzero(&REASONS, &self.reasons)
    }
}

/// `keys` with their counts, those above 0 only, or `none`.
fn nonzero(keys: &[&str], counts: &[u64]) -> String {
    let said: Vec<String> = keys
        .iter()
        .zip(counts)
        .filter(|(_, count)| **count > 0)
        .map(|(key, count)| format!("{key} {count}"))
        .collect();
    if said.is_empty() {
        "none".to_owned()
    } else {
        said.join(", ")
    }
}

/// The two sensitive kinds' switches, passed through to apply, and
/// settle's (settling), passed to prepare and apply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Switches {
    pub patterns: bool,
    pub feelings: bool,
    pub settle: bool,
}

impl Switches {
    pub fn from_environment() -> Self {
        let on = |name| switched_on(pai_env::var(name).ok().as_deref());
        Self {
            patterns: on(PATTERNS_ENVIRONMENT),
            feelings: on(FEELINGS_ENVIRONMENT),
            settle: false,
        }
    }
}

/// What a model call gave: its text, and the tokens the service counted.
pub struct Reply {
    pub text: String,
    pub tokens: Option<u64>,
}

/// A model call in flight.
pub type Asked<'a> = LocalBoxFuture<'a, Option<Reply>>;

/// The night's model. Its future is dropped to stop a call in flight.
pub trait Model: Send {
    fn ask<'a>(&'a self, system: &'a str, input: &'a str) -> Asked<'a>;
}

/// The relay's DeepSeek, thinking off, as the memory's observation pass
/// asks it (`second_provider::worker::observer_at`).
pub struct Relay(pub crate::second_provider::net::Chat);
impl Model for Relay {
    fn ask<'a>(&'a self, system: &'a str, input: &'a str) -> Asked<'a> {
        use crate::second_provider::net::{ChatEvent, Message};
        async move {
            let mut stream = self
                .0
                .send(&[
                    Message::system(system.to_owned()),
                    Message::user(input.to_owned()),
                ])
                .await
                .ok()?;
            let mut text = String::new();
            while let Some(event) = stream.next().await.ok()? {
                match event {
                    ChatEvent::Text(piece) => {
                        text.push_str(&piece);
                        if text.len() > MOST_REPLY_BYTES {
                            return None;
                        }
                    }
                    ChatEvent::Done => break,
                    _ => {}
                }
            }
            let count = |pointer: &str| stream.usage()?.pointer(pointer)?.as_u64();
            let tokens = count("/prompt_tokens")
                .zip(count("/completion_tokens"))
                .map(|(prompt, completion)| prompt + completion);
            Some(Reply { text, tokens })
        }
        .boxed_local()
    }
}

/// A night's bounds.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub calls: u32,
    pub bytes: u64,
    pub tokens: u64,
    pub timeout: Duration,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            calls: NIGHT_CALLS,
            bytes: NIGHT_BYTES,
            tokens: NIGHT_TOKENS,
            timeout: CALL_TIMEOUT,
        }
    }
}

/// What one look did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The night may not work now, and why: nothing asked.
    Waiting(Why),
    /// This night's calls, bytes or tokens are spent.
    Spent,
    /// Nobody heard on an earlier day is waiting.
    NoWork,
    /// Days had nothing of that person's day.
    Nothing,
    /// Days refused the prepare, or gave no answer: that day is set aside
    /// until the next local day.
    Refused,
    /// The proposal was applied; Days' counts.
    Applied(Box<Counts>),
    /// A week's chapter was applied: kept or not, and Days' drop reasons
    /// ([`CHAPTER_REASONS`] only).
    Chapter { kept: bool, reasons: String },
    /// A person's summary was applied: kept or not, and Days' drop reasons
    /// ([`summary::SUMMARY_REASONS`] only).
    Summary { kept: bool, reasons: String },
    /// A chapter's or a summary's proposal could not be read, or its call
    /// timed out: applied empty, which closes the job with nothing kept.
    Emptied(Emptied),
    /// A day's proposal could not be read, or its call timed out: nothing
    /// applied, the day still unread and set aside until the next local day.
    Unread(Emptied),
    /// The call timed out or its reply did not read, a first time for this
    /// job ([`RETRY_ENVIRONMENT`]): nothing applied, asked once more at a
    /// later look, as after [`Step::Stopped`].
    Retrying(Emptied),
    /// Applied, but Days' answer was not read.
    Unanswered,
    /// The slide closed during the call: dropped, nothing
    /// applied, asked again at a later look.
    Stopped,
}

/// Why the night waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Not the lamp's night, without [`ANY_QUIET_ENVIRONMENT`].
    Hours,
    /// The privacy slide is closed, or nothing says it is open.
    Slide,
    /// Someone is speaking to the lamp or being answered.
    Talking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emptied {
    TimedOut,
    Unread,
}

pub struct Night<M, L, K> {
    pub memory: M,
    pub lamp: L,
    pub model: K,
    pub bounds: Bounds,
    pub switches: Switches,
    /// Unix ms.
    pub clock: Box<dyn Fn() -> u64 + Send>,
    pub local: LocalTime,
    night: i64,
    calls: u32,
    bytes: u64,
    tokens: u64,
    /// (local day, person) waiting for a pass, oldest day first.
    pending: BTreeSet<(i64, String)>,
    /// Each part-done (day, person)'s next batch: its after id. One per
    /// day, so a day the owner's goes ahead of resumes where it was.
    after: BTreeMap<(i64, String), u64>,
    /// Weekly chapters ([`CHAPTERS_ENVIRONMENT`]): off by default.
    pub chapters: bool,
    /// (the week's Monday, person) waiting for a chapter.
    weeks: BTreeSet<(i64, String)>,
    /// A day's failed call asked once more ([`RETRY_ENVIRONMENT`]): off by
    /// default.
    pub retry_once: bool,
    /// The jobs whose call failed once, each until it is applied, set aside
    /// or the local day turns (another job between them keeps it). In memory
    /// only: a restart may try a job afresh, never in a loop.
    failed_once: BTreeSet<String>,
    /// [`ANY_QUIET_ENVIRONMENT`]: off by default.
    pub any_quiet: bool,
    /// Days is to be asked which days are unread (`nightly_pending`).
    owed: bool,
    /// Days not read today for a reason of their own, each until the next
    /// local day: a call that failed, or a refusal.
    aside: BTreeSet<(i64, String)>,
    /// The wait last told in the journal, so each is told once.
    said: Option<Step>,
    /// Nightly summaries ([`SUMMARY_ENVIRONMENT`]): off by default.
    pub summaries: bool,
    /// People with a day applied tonight, waiting for their summary, and
    /// those whose summary was asked tonight.
    due: BTreeSet<String>,
    summed: BTreeSet<String>,
    /// The lamp's stirs at the last look.
    seen_stirs: u64,
    runtime: tokio::runtime::Runtime,
    pub log: Arc<dyn Fn(&str) + Send + Sync>,
}

impl<M: Memory, L: Lamp, K: Model> Night<M, L, K> {
    pub fn new(memory: M, lamp: L, model: K, local: LocalTime) -> std::io::Result<Self> {
        Ok(Self {
            memory,
            lamp,
            model,
            bounds: Bounds::default(),
            switches: Switches::default(),
            clock: Box::new(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as u64)
            }),
            local,
            night: i64::MIN,
            calls: 0,
            bytes: 0,
            tokens: 0,
            pending: BTreeSet::new(),
            after: BTreeMap::new(),
            chapters: false,
            weeks: BTreeSet::new(),
            retry_once: false,
            failed_once: BTreeSet::new(),
            any_quiet: false,
            owed: true,
            aside: BTreeSet::new(),
            said: None,
            summaries: false,
            due: BTreeSet::new(),
            summed: BTreeSet::new(),
            seen_stirs: 0,
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .enable_io()
                .build()?,
            log: Arc::new(|line| eprintln!("pai-voice: {line}")),
        })
    }

    /// This night's calls, bytes and tokens so far.
    pub fn spent(&self) -> (u32, u64, u64) {
        (self.calls, self.bytes, self.tokens)
    }

    /// How many person-days wait for a pass.
    pub fn waiting(&self) -> usize {
        self.pending.len()
    }

    /// Why no call may be made now; `None` when one may.
    fn in_the_way(&self) -> Option<Why> {
        if !self.lamp.open() {
            Some(Why::Slide)
        } else if self.lamp.talking() {
            Some(Why::Talking)
        } else {
            None
        }
    }

    /// `person` talked at `at_unix_ms`: their day waits for a pass. Only a
    /// known person's id ([`pai_msgs::known::is_person_id`]).
    pub fn note(&mut self, person: &str, at_unix_ms: u64) {
        self.note_day(person, self.local.day(at_unix_ms));
    }

    fn note_day(&mut self, person: &str, day: i64) {
        if pai_msgs::known::is_person_id(person) {
            self.pending.insert((day, person.to_owned()));
            self.note_week(person, day);
        }
    }

    /// The week of `person`'s local day `day` waits for its chapter.
    pub fn note_week(&mut self, person: &str, day: i64) {
        if self.chapters && pai_msgs::known::is_person_id(person) {
            self.weeks.insert((monday_of(day), person.to_owned()));
        }
    }

    /// Who talked since the last look, as days to pass: the known person
    /// at the lamp when the stirs moved on; at most [`MOST_PENDING`], the
    /// oldest kept.
    fn take_heard(&mut self, now: u64, today: i64) {
        let stirs = self.lamp.stirs();
        if stirs != self.seen_stirs {
            self.seen_stirs = stirs;
            if let Some(person) = self.lamp.at_lamp() {
                self.note(&person, now);
            }
        }
        self.pending.retain(|(day, _)| *day <= today);
        while self.pending.len() > MOST_PENDING {
            self.pending.pop_last();
        }
        self.weeks
            .retain(|(monday, _)| *monday + 6 >= today - WEEKS_BACK && *monday <= today);
        while self.weeks.len() > MOST_PENDING {
            self.weeks.pop_first();
        }
    }

    /// With [`ANY_QUIET_ENVIRONMENT`], at the first look, when the local day
    /// turns and after each day read: Days' days that are over and unread
    /// (`nightly_pending`) join the list, each from the record it was read
    /// to, but not one set aside today. No answer (Days not listening yet,
    /// at boot) leaves it owed for the next look; `ok:true` or an older
    /// memory's `unknown_op` ends it, the latter adding nothing. Off, Days
    /// is not asked.
    pub fn rebuild(&mut self) {
        if !self.any_quiet || !self.owed {
            return;
        }
        let Some(answer) = self.memory.pending(&json!({"op":"nightly_pending"})) else {
            return;
        };
        if answer["ok"] != true && answer["error"] != "unknown_op" {
            return;
        }
        self.owed = false;
        let Some(listed) = answer["pending"]
            .as_array()
            .filter(|_| answer["ok"] == true)
        else {
            return (self.log)(
                "nightly: the memory gave no pending days; who talked is this run's",
            );
        };
        let today = self.local.day((self.clock)());
        let before = self.pending.len();
        for item in listed {
            let (Some(person), Some(name)) = (item["person"].as_str(), item["day"].as_str()) else {
                continue;
            };
            let Some(day) = pai_local_time::day_of(name).filter(|day| *day < today) else {
                continue;
            };
            let key = (day, person.to_owned());
            if self.aside.contains(&key) {
                continue;
            }
            self.note_day(person, day);
            if let Some(after) = item["after_id"].as_u64().filter(|after| *after > 0)
                && self.pending.contains(&key)
            {
                self.after.insert(key, after);
            }
        }
        let added = self.pending.len() - before;
        if added > 0 {
            (self.log)(&format!(
                "nightly: {added} person-days waiting from the memory"
            ));
        }
    }

    /// How many person-weeks wait for a chapter.
    pub fn weeks_waiting(&self) -> usize {
        self.weeks.len()
    }

    /// The day `day` is done for `person`: its batches all applied, or set
    /// aside. Days is asked again what still waits.
    fn done(&mut self, day: i64, person: &str) {
        self.pending.remove(&(day, person.to_owned()));
        self.after.remove(&(day, person.to_owned()));
        self.owed = true;
    }

    /// The day `day` is not read today for `person`: Days still has it
    /// unread, and it is asked for again when the local day turns.
    fn set_aside(&mut self, day: i64, person: &str) {
        self.done(day, person);
        self.aside.insert((day, person.to_owned()));
    }

    /// One look: at most one batch prepared, asked and applied.
    pub fn step(&mut self) -> Step {
        let now = (self.clock)();
        let today = self.local.day(now);
        if today != self.night {
            self.night = today;
            (self.calls, self.bytes, self.tokens) = (0, 0, 0);
            self.due.clear();
            self.summed.clear();
            self.failed_once.clear();
            // What was set aside may be asked again.
            if self.any_quiet {
                self.aside.clear();
            } else {
                self.pending.append(&mut self.aside);
            }
            self.owed = true;
        }
        self.rebuild();
        self.take_heard(now, today);
        // With any_quiet, any hour: only days before today are passed.
        // HOOK (#9396, #9372): with PAI_DESK_OWNER_HOLD on, an any_quiet
        // look should also wait while someone is at the desk
        // (`crate::at_desk`), once #9372 merges; not wired yet.
        if !self.any_quiet
            && !(NIGHT_FROM_HOUR..NIGHT_UNTIL_HOUR).contains(&self.local.hour_of_day(now))
        {
            return self.waits(Step::Waiting(Why::Hours), today);
        }
        if let Some(why) = self.in_the_way() {
            return self.waits(Step::Waiting(why), today);
        }
        if self.calls >= self.bounds.calls
            || self.bytes >= self.bounds.bytes
            || self.tokens >= self.bounds.tokens
        {
            return self.waits(Step::Spent, today);
        }
        let owners = if self.summaries {
            self.lamp.owners()
        } else {
            Vec::new()
        };
        if let Some(person) = self.summary_next(today, &owners) {
            return self.summary(&person, owners.contains(&person));
        }
        // The night's last call is the owner's summary's while it may come:
        // theirs now if a day of theirs was applied, else no other work.
        if self.owner_waits(today, &owners) && self.calls + 1 >= self.bounds.calls {
            return match owners.iter().find(|owner| self.due.contains(*owner)) {
                Some(owner) => self.summary(owner, true),
                None => self.waits(Step::Spent, today),
            };
        }
        let next = if owners.is_empty() {
            self.pending.iter().find(|(day, _)| *day < today)
        } else {
            // The owner's days first.
            self.pending
                .iter()
                .filter(|(day, _)| *day < today)
                .min_by_key(|(day, person)| (!owners.contains(person), *day))
        };
        let Some((day, person)) = next.cloned() else {
            // The days done: a week over waits for its chapter.
            let week = self
                .weeks
                .iter()
                .find(|(monday, _)| *monday + 6 < today)
                .cloned();
            return match week {
                Some((monday, person)) if self.chapters => self.chapter(monday, &person),
                _ => self.waits(Step::NoWork, today),
            };
        };
        let after_id = self.after.get(&(day, person.clone())).copied().unwrap_or(0);
        let shuts = self.lamp.shuts();
        // Habits grow across nights for the owner only (#9425).
        let knowledge = self.switches.patterns && self.lamp.owners().contains(&person);
        let prepared = self
            .memory
            .prepare(&prepare_line(
                &person,
                &day_name(day),
                after_id,
                self.switches.settle,
                knowledge,
            ))
            .ok_or(Refused)
            .and_then(|answer| prepared_of(&answer));
        let prepared = match prepared {
            Ok(Some(prepared)) => prepared,
            Ok(None) => {
                // Nothing to read is no day to come back to; Days, asked,
                // does not list it, and if it ever did it is not looped on.
                self.done(day, &person);
                if self.any_quiet {
                    self.aside.insert((day, person));
                }
                return self.told(Step::Nothing);
            }
            Err(Refused) => {
                self.set_aside(day, &person);
                return self.told(Step::Refused);
            }
        };
        let mut system = crate::nightly_prompt::system(self.switches);
        if knowledge {
            system.push_str(crate::nightly_prompt::KNOWLEDGE_RULE);
        }
        let input = crate::nightly_prompt::user(&prepared.input);
        let (proposal, emptied) = match self.ask(&system, &input, shuts) {
            Ok(asked) => asked,
            Err(step) => return self.told(step),
        };
        if let Some(why) = emptied {
            // Nothing was read, so nothing is applied and the day stays
            // unread: a call made is not a day read.
            if self.retry_once && self.failed_once.insert(prepared.job.clone()) {
                // As an interrupted call: the day and its batch kept, and
                // Days gives the same job back at the next look.
                return self.told(Step::Retrying(why));
            }
            self.set_aside(day, &person);
            return self.told(Step::Unread(why));
        }
        // Applied: the job is no longer owed its retry.
        self.failed_once.remove(&prepared.job);
        let answer =
            self.memory
                .apply(&apply_line(&person, &prepared.job, self.switches, proposal));
        let Some(counts) = answer.as_ref().and_then(Counts::of) else {
            // Days knows whether it was applied: asked tomorrow if it was not.
            self.set_aside(day, &person);
            return self.told(Step::Unanswered);
        };
        if self.summaries && !self.summed.contains(&person) && counts.accepted_total() > 0 {
            self.due.insert(person.clone());
        }
        match prepared.more_after.filter(|after| *after > after_id) {
            Some(after) => {
                self.after.insert((day, person), after);
            }
            None => self.done(day, &person),
        }
        self.told(Step::Applied(Box::new(counts)))
    }

    /// One model call within the night's bounds: the proposal read (empty
    /// when unread or timed out, and why), or the step that ends it
    /// ([`Step::Spent`], [`Step::Stopped`]).
    fn ask(
        &mut self,
        system: &str,
        input: &str,
        shuts: u64,
    ) -> Result<(Value, Option<Emptied>), Step> {
        let size = (system.len() + input.len()) as u64;
        let reserve = size / BYTES_A_TOKEN + REPLY_TOKENS;
        if self.bytes + size + MOST_REPLY_BYTES as u64 > self.bounds.bytes
            || self.tokens + reserve > self.bounds.tokens
        {
            // Not asked: the job waits in Days, and the day for the next
            // night.
            self.calls = self.bounds.calls;
            return Err(Step::Spent);
        }
        if self.lamp.shuts() != shuts || !self.lamp.open() {
            return Err(Step::Stopped);
        }
        self.calls += 1;
        self.bytes += size;
        let (lamp, model, timeout) = (&self.lamp, &self.model, self.bounds.timeout);
        let asked = self.runtime.block_on(async {
            let call = tokio::time::timeout(timeout, model.ask(system, input));
            tokio::pin!(call);
            loop {
                tokio::select! {
                    biased;
                    done = &mut call => break Some(done),
                    () = tokio::time::sleep(STOP_CHECK) => {
                        if lamp.shuts() != shuts || !lamp.open() {
                            // The call in flight is dropped with this
                            // future: cancelled.
                            break None;
                        }
                    }
                }
            }
        });
        let (proposal, emptied) = match asked {
            None => return Err(Step::Stopped),
            Some(Err(_)) => {
                self.tokens += reserve;
                (json!({}), Some(Emptied::TimedOut))
            }
            Some(Ok(reply)) => {
                let (text, tokens) = reply.map_or((String::new(), None), |r| (r.text, r.tokens));
                self.bytes += text.len() as u64;
                self.tokens += tokens.unwrap_or(size + text.len() as u64);
                match proposal_of(&text) {
                    Some(proposal) => (proposal, None),
                    None => (json!({}), Some(Emptied::Unread)),
                }
            }
        };
        // Days answers one ask at a time, and the person's own go first:
        // what was read is given to it once no turn is open.
        while self.lamp.talking() && self.lamp.open() {
            std::thread::sleep(STOP_CHECK);
        }
        if self.lamp.shuts() != shuts || !self.lamp.open() {
            return Err(Step::Stopped);
        }
        Ok((proposal, emptied))
    }

    /// A week's chapter for `person`: prepared, asked and applied once;
    /// the week is let go whatever came of it.
    fn chapter(&mut self, monday: i64, person: &str) -> Step {
        let shuts = self.lamp.shuts();
        let line = json!({"op":"weekly_prepare","person":person,"week":day_name(monday)});
        let input = match self.memory.weekly(&line) {
            Some(answer) if answer["ok"] == true && answer["reason"] == "nothing" => {
                self.weeks.remove(&(monday, person.to_owned()));
                return self.told(Step::Nothing);
            }
            Some(answer)
                if answer["ok"] == true
                    && answer["input"]["job"]
                        .as_str()
                        .is_some_and(|job| !job.is_empty()) =>
            {
                answer["input"].clone()
            }
            _ => {
                self.weeks.remove(&(monday, person.to_owned()));
                return self.told(Step::Refused);
            }
        };
        let system = crate::nightly_prompt::chapter_system();
        let user = crate::nightly_prompt::chapter_user(&input);
        let (proposal, emptied) = match self.ask(system, &user, shuts) {
            Ok(asked) => asked,
            Err(step) => return self.told(step),
        };
        let applied = self
            .memory
            .weekly(&json!({"op":"weekly_apply","person":person,
            "job":input["job"],"proposal":proposal}));
        self.weeks.remove(&(monday, person.to_owned()));
        let step = match (emptied, applied) {
            (Some(emptied), _) => Step::Emptied(emptied),
            (None, Some(answer)) if answer["ok"] == true => Step::Chapter {
                kept: answer["accepted"] == 1,
                reasons: nonzero(
                    &CHAPTER_REASONS,
                    &CHAPTER_REASONS.map(|key| answer["reasons"][key].as_u64().unwrap_or(0)),
                ),
            },
            (None, _) => Step::Unanswered,
        };
        self.told(step)
    }

    /// A look that did nothing, and why: told in the journal once, until
    /// something else is. Why it may not work is told only while a day
    /// before `today` waits.
    fn waits(&mut self, step: Step, today: i64) -> Step {
        let unread = self.pending.iter().any(|(day, _)| *day < today);
        if self.said.as_ref() == Some(&step) || (matches!(step, Step::Waiting(_)) && !unread) {
            return step;
        }
        self.told(step)
    }

    fn told(&mut self, step: Step) -> Step {
        self.said = Some(step.clone());
        (self.log)(&format!(
            "nightly: {}; tonight {} of {} calls, {} of {} bytes, {} of {} tokens, {} waiting, {} set aside until tomorrow",
            told(&step),
            self.calls,
            self.bounds.calls,
            self.bytes,
            self.bounds.bytes,
            self.tokens,
            self.bounds.tokens,
            self.pending.len(),
            self.aside.len()
        ));
        step
    }

    /// Looks for ever: at once again after a batch applied, else every
    /// [`LOOK_EVERY`].
    pub fn run(mut self) {
        loop {
            let step = self.step();
            if !matches!(
                step,
                Step::Applied(_)
                    | Step::Chapter { .. }
                    | Step::Summary { .. }
                    | Step::Emptied(_)
                    | Step::Nothing
                    | Step::Unanswered
            ) {
                std::thread::sleep(LOOK_EVERY);
            }
        }
    }
}

/// A step in the journal's words: counts only, no word of the day and no
/// person's id.
fn told(step: &Step) -> String {
    match step {
        Step::Waiting(Why::Hours) => "waiting: it is not night yet".into(),
        Step::Waiting(Why::Slide) => "waiting: the privacy slide is closed".into(),
        Step::Waiting(Why::Talking) => {
            "waiting: someone is speaking to the lamp or being answered".into()
        }
        Step::Spent => "waiting for tomorrow: today's calls, bytes or tokens are spent".into(),
        Step::NoWork => "no day over is left to read".into(),
        Step::Nothing => "nothing of that day".into(),
        Step::Refused => "the memory refused the prepare; that day set aside".into(),
        Step::Applied(counts) => format!("applied, {}", counts.told()),
        Step::Chapter { kept, reasons } => format!(
            "a week's chapter {}, reasons {reasons}",
            if *kept { "kept" } else { "not kept" }
        ),
        Step::Summary { kept, reasons } => format!(
            "a person's summary {}, reasons {reasons}",
            if *kept { "kept" } else { "not kept" }
        ),
        Step::Emptied(Emptied::TimedOut) => "the model's call timed out; applied empty".into(),
        Step::Emptied(Emptied::Unread) => "the model's reply did not read; applied empty".into(),
        Step::Unread(Emptied::TimedOut) => {
            "the model's call timed out; the day stays unread".into()
        }
        Step::Unread(Emptied::Unread) => {
            "the model's reply did not read; the day stays unread".into()
        }
        Step::Retrying(Emptied::TimedOut) => {
            "the model's call timed out; asked once more at a later look".into()
        }
        Step::Retrying(Emptied::Unread) => {
            "the model's reply did not read; asked once more at a later look".into()
        }
        Step::Unanswered => "applied; the memory's answer did not read".into(),
        Step::Stopped => {
            "stopped: the privacy slide closed; the call dropped, nothing applied".into()
        }
    }
}

/// The local day `day` (days since 1970-01-01) as `YYYY-MM-DD`.
pub fn day_name(day: i64) -> String {
    let (year, month, date) = crate::local_time::civil(day);
    format!("{year:04}-{month:02}-{date:02}")
}

/// The model's text as one JSON object, a code fence around it allowed.
pub fn proposal_of(text: &str) -> Option<Value> {
    let text = text.trim();
    let text = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .and_then(|t| t.strip_suffix("```"))
        .unwrap_or(text)
        .trim();
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(Value::is_object)
}

/// From the voice's environment: with the switch, the memory's socket and
/// the second route's relay, the night's thread is started; otherwise
/// nothing, and why is said once when the switch is set.
/// Whether [`start_from_environment`] has started it in this process.
static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn start_from_environment() {
    if !switched_on(pai_env::var(ENVIRONMENT).ok().as_deref()) {
        return;
    }
    // Once per process: the coordinator asks at each conversation's start,
    // and a head sleep and wake begins a new one. Each start left a thread
    // and its relay client behind, sockets and all (the PM's 19:28 on
    // #11876: 68 wakes, the voice out of open files).
    if !crate::once::first(&STARTED) {
        return;
    }
    let said = |why: &str| eprintln!("pai-voice: nightly off: {why}");
    let Some(socket) = pai_env::var_os(crate::remember::ENVIRONMENT)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
    else {
        return said("no memory socket (PAI_MEMORY_SOCKET)");
    };
    let model = match relay_from_environment() {
        Ok(model) => model,
        Err(why) => return said(&why),
    };
    let local = match LocalTime::zone("system") {
        Ok(local) => local,
        Err(error) => return said(&error.to_string()),
    };
    let chapters = switched_on(pai_env::var(CHAPTERS_ENVIRONMENT).ok().as_deref());
    let retry_once = switched_on(pai_env::var(RETRY_ENVIRONMENT).ok().as_deref());
    let any_quiet = switched_on(pai_env::var(ANY_QUIET_ENVIRONMENT).ok().as_deref());
    // A recall finds the chapters already made even when no night runs.
    CHAPTERS.store(chapters, Ordering::Relaxed);
    let summaries = switched_on(pai_env::var(SUMMARY_ENVIRONMENT).ok().as_deref());
    start(
        &socket,
        model,
        local,
        Switches::from_environment(),
        (chapters, summaries),
        retry_once,
        any_quiet,
    );
}

/// The relay's model as the second route's file names it: the relay's own
/// credential, never a person's own key.
pub fn relay_from_environment() -> Result<Relay, String> {
    let config = match crate::second_config::load_from_env().and_then(|config| {
        config
            .map(|c| c.with_environment(|n| pai_env::var_os(n)))
            .transpose()
    }) {
        Ok(Some(config)) => config,
        Ok(None) => return Err("no second route (PAI_VOICE_SECOND_CONFIG)".into()),
        Err(error) => return Err(format!("the second route's file: {error}")),
    };
    relay_of(&config)
}

/// [`relay_from_environment`] for a second route's file already read.
pub fn relay_of(config: &crate::second_config::SecondConfig) -> Result<Relay, String> {
    let Some(base) = config.hosted.deepseek_base_url.clone() else {
        return Err("the second route has no relay (deepseek_base_url)".into());
    };
    crate::second_provider::net::Chat::deepseek_at(
        &base,
        &config.hosted.deepseek_model,
        config.llm_key.expose(),
        Arc::new(Vec::new),
        false,
    )
    .map(Relay)
    .map_err(|error| error.to_string())
}

fn start(
    socket: &Path,
    model: Relay,
    local: LocalTime,
    switches: Switches,
    (chapters, summaries): (bool, bool),
    retry_once: bool,
    any_quiet: bool,
) {
    ON.store(true, Ordering::Relaxed);
    let mut night = match Night::new(Socket(socket.to_owned()), Told, model, local) {
        Ok(night) => night,
        Err(error) => {
            ON.store(false, Ordering::Relaxed);
            return eprintln!("pai-voice: nightly off: {error}");
        }
    };
    night.switches = switches;
    night.chapters = chapters;
    night.retry_once = retry_once;
    night.any_quiet = any_quiet;
    night.summaries = summaries;
    if summaries {
        eprintln!(
            "pai-voice: nightly summaries on: one a person with a day applied, the owner first ({SUMMARY_ENVIRONMENT})"
        );
    }
    if switches.settle {
        eprintln!(
            "pai-voice: nightly settle on: each new fact or profile line settled against the person's similar older items in the same call (settle)"
        );
    }
    let spawned = std::thread::Builder::new()
        .name("pai-voice-nightly".into())
        .spawn(move || night.run());
    match spawned {
        Ok(_) if any_quiet => eprintln!(
            "pai-voice: nightly on: every day over and unread, the oldest first, whenever nobody is talking and the slide is open, at most {NIGHT_CALLS} calls, {NIGHT_BYTES} bytes and {NIGHT_TOKENS} tokens a day; patterns {}, feelings {}, weekly chapters {} (PAI_MEMORY_NIGHTLY, PAI_NIGHTLY_ANY_QUIET)",
            if switches.patterns { "on" } else { "off" },
            if switches.feelings { "on" } else { "off" },
            if chapters { "on" } else { "off" },
        ),
        Ok(_) => eprintln!(
            "pai-voice: nightly on: {NIGHT_FROM_HOUR:02}:00 to {NIGHT_UNTIL_HOUR:02}:00, whenever nobody is talking and the slide is open, at most {NIGHT_CALLS} calls, {NIGHT_BYTES} bytes and {NIGHT_TOKENS} tokens a night; patterns {}, feelings {}, weekly chapters {} (PAI_MEMORY_NIGHTLY)",
            if switches.patterns { "on" } else { "off" },
            if switches.feelings { "on" } else { "off" },
            if chapters { "on" } else { "off" },
        ),
        Err(error) => {
            ON.store(false, Ordering::Relaxed);
            eprintln!("pai-voice: nightly off: {error}");
        }
    }
}

#[path = "nightly_summary.rs"]
pub mod summary;

#[cfg(test)]
#[path = "nightly_tests.rs"]
mod tests;
