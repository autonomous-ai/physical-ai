//! How the work the lamp handed over is going (`tasks/status`,
//! `docs/tasks.md`, "Progress on the bus"). Typed state only: the agent's
//! own words stay in the tasks part, which hands them over on its socket
//! when the lamp is about to say them, and never put them on the bus.
use crate::{ActFrom, Invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// Clock of the task store's observations, in milliseconds since boot.
/// On Linux this includes suspend time, unlike the bus clock of the request.
pub fn task_boot_ms() -> Option<u64> {
    #[cfg(target_os = "linux")]
    let id = rustix::time::ClockId::Boottime;
    #[cfg(not(target_os = "linux"))]
    let id = rustix::time::ClockId::Monotonic;
    let now = rustix::time::clock_gettime(id);
    let seconds = u64::try_from(now.tv_sec).ok()?;
    let nanos = u64::try_from(now.tv_nsec).ok()?;
    seconds.checked_mul(1000)?.checked_add(nanos / 1_000_000)
}

/// An agent's id as Harness gives it: a UUID for one on a computer, or
/// `cloud_` and 16 hex digits for a cloud one (Harness 0.4.27). The tasks
/// part's check of every agent id, and the voice's of one the memory kept
/// for a past task, which a follow-up names as its session (#10738).
pub fn harness_agent_id(value: &str) -> bool {
    harness_uuid(value)
        || value.strip_prefix("cloud_").is_some_and(|hex| {
            hex.len() == 16
                && hex
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
}

/// A UUID as Harness writes one: 36 characters, lowercase hex and hyphens.
pub fn harness_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
            }
        })
}

/// No more tasks than the tasks part keeps (`pai-tasks`, `MAX_TASKS`).
pub const TASK_STATUS_MOST_TASKS: usize = 16;
/// Last millisecond of 9999-12-31 UTC.
const MOST_UNIX_MS: u64 = 253_402_300_799_999;

/// How an agent stands, as Harness last listed it (`harness ps`). An agent
/// not in the list at all is `missing`: Harness leaves out one that has
/// stopped, and one that is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    Working,
    Idle,
    NeedsInput,
    Starting,
    Installing,
    Stopped,
    Offline,
    Failed,
    Unknown,
    Missing,
}

/// A cheap sign, read without any model from the agent's progress line,
/// that its work took a step forward. Words matched, not understood: a
/// sign is a hint for the policy, never a claim that the step happened.
/// The phrases behind each are in `pai-tasks` (`progress::SIGNS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    /// "tests pass", "all 42 tests passed".
    TestsPass,
    /// "build succeeds", "it compiles".
    BuildWorks,
    /// "fixed", "resolved".
    Fixed,
    /// "found the cause", "root cause".
    Found,
    /// "done", "finished", "implemented".
    Done,
    /// "opened a pull request", "PR #12".
    PullRequest,
}

/// One task handed over, as its agent was last read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaskProgress {
    /// The task's number in the tasks part's store: what `get_task` and
    /// `get_progress` take.
    pub task: u64,
    /// Who has the work, as the task's target names it on the bus
    /// (`lamp_tasks`' `EngineKind::bus_name`): `claude`, `codex`, `opencode`,
    /// `devin`, `devin_cloud` or `hermes`.
    pub engine: String,
    pub state: AgentState,
    /// Seconds since the task was handed over, if that was in this boot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_s: Option<u64>,
    /// When Harness last saw the agent do anything, in milliseconds since
    /// 1970 UTC, by the agent's machine's clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_active_unix_ms: Option<u64>,
    /// When the tasks part read this, in milliseconds since 1970 UTC.
    pub read_unix_ms: u64,
    /// How many times the agent's progress line has changed since the
    /// tasks part began to read it. The first line read is where counting
    /// begins, not a change.
    pub changes: u32,
    /// Whether the line changed at the read this message was made from.
    pub changed: bool,
    /// How much of the line was new at its latest change: the share of its
    /// words that were not in the line before, from 0 to 1.
    pub new_share: f32,
    /// Signs in the line at its latest change that were not in the line
    /// before it.
    pub signs: Vec<Sign>,
    /// Every sign seen in the line since the tasks part began to read it.
    pub signs_seen: Vec<Sign>,
}

/// Every task the tasks part is watching, as last read
/// (`pai-tasks serve --progress`). Published at start with none, after
/// every read, when one joins or leaves the watch, and when one joins or
/// leaves `settled` (at the end of its two minutes with nothing else
/// happening), so the one kept value always holds all of them and an empty
/// list means nothing is being worked on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaskStatus {
    /// The tasks part's store: task numbers belong to it.
    pub store_id: String,
    /// Which run of the tasks part counted these changes: when it began to
    /// read progress, in milliseconds since 1970 UTC. Counts begin again at
    /// each run, so a change is named by its run and its count together.
    pub run: u64,
    pub tasks: Vec<TaskProgress>,
    /// Tasks being watched whose progress has not been read yet in this
    /// run: just handed over, or there when the run began, or every read of
    /// them has failed so far. Not in `tasks`; so `tasks` empty and this
    /// empty is nothing being worked on, and either alone is not (#793
    /// review, 2026-10-15). Added 2026-10-15; left out when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<u64>,
    /// Tasks the watch let go because their agent settled, for a while
    /// after (#1021): the tasks part's own look, while it is the task's
    /// latest read, found the agent finished
    /// (`idle`, with an answer), stopped to ask (`needs_input`), `stopped`
    /// or `failed`. A task is let go then, so `tasks` never shows that end
    /// when no `ps` read came between; this does, for a skill (Task news)
    /// to act on, per task. Not in `tasks` or `unread`. Added 2026-10-16;
    /// left out when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settled: Vec<TaskSettled>,
}

/// One task whose agent settled ([`TaskStatus::settled`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskSettled {
    pub task: u64,
    /// Who had the work, as the task's target names it.
    pub engine: String,
    /// `idle` (finished), `needs_input`, `stopped` or `failed`.
    pub state: AgentState,
    /// Always true: a trigger may name it (`field = "settled"`).
    pub settled: bool,
    /// When the tasks part found it settled, in milliseconds since 1970
    /// UTC.
    pub at_unix_ms: u64,
}

impl TaskSettled {
    pub fn check(&self) -> Result<(), Invalid> {
        if self.task == 0 {
            return Err(Invalid("a task's number is positive".into()));
        }
        if !engine_named(&self.engine) {
            return Err(Invalid(
                "an engine is 1..32 lowercase letters, digits or underscores".into(),
            ));
        }
        if !matches!(
            self.state,
            AgentState::Idle | AgentState::NeedsInput | AgentState::Stopped | AgentState::Failed
        ) {
            return Err(Invalid(
                "a settled state is idle, needs_input, stopped or failed".into(),
            ));
        }
        if !self.settled {
            return Err(Invalid("a settled task says settled".into()));
        }
        if self.at_unix_ms > MOST_UNIX_MS {
            return Err(Invalid("a time is within years 1970 through 9999".into()));
        }
        Ok(())
    }
}

pub(crate) fn engine_named(engine: &str) -> bool {
    !engine.is_empty()
        && engine.len() <= 32
        && engine
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

fn sorted_unique(signs: &[Sign]) -> bool {
    signs.windows(2).all(|pair| pair[0] < pair[1])
}

impl TaskProgress {
    pub fn check(&self) -> Result<(), Invalid> {
        if self.task == 0 {
            return Err(Invalid("a task's number is positive".into()));
        }
        if !engine_named(&self.engine) {
            return Err(Invalid(
                "an engine is 1..32 lowercase letters, digits or underscores".into(),
            ));
        }
        if self.read_unix_ms > MOST_UNIX_MS
            || self.last_active_unix_ms.is_some_and(|ms| ms > MOST_UNIX_MS)
        {
            return Err(Invalid("a time is within years 1970 through 9999".into()));
        }
        if !(0.0..=1.0).contains(&self.new_share) {
            return Err(Invalid(format!(
                "new_share is {}: from 0 to 1",
                self.new_share
            )));
        }
        if !sorted_unique(&self.signs) || !sorted_unique(&self.signs_seen) {
            return Err(Invalid("signs are listed once each, in order".into()));
        }
        if self
            .signs
            .iter()
            .any(|sign| !self.signs_seen.contains(sign))
        {
            return Err(Invalid("a new sign is also a sign seen".into()));
        }
        if self.changed && self.changes == 0 {
            return Err(Invalid("a changed line has been counted".into()));
        }
        Ok(())
    }
}

impl TaskStatus {
    pub const TYPE: &str = "pai_msgs/TaskStatus";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "tasks/status";

    /// A kept value, replaced when anything in it changes. No period is
    /// promised: its publisher says once a second that it is alive.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if !store_named(&self.store_id) {
            return Err(Invalid(
                "a store_id is 32 lowercase hexadecimal characters".into(),
            ));
        }
        if self.run == 0 {
            return Err(Invalid("a run is named by a positive number".into()));
        }
        if self.tasks.len() > TASK_STATUS_MOST_TASKS {
            return Err(Invalid(format!(
                "{} tasks: at most {TASK_STATUS_MOST_TASKS}",
                self.tasks.len()
            )));
        }
        if !self
            .tasks
            .windows(2)
            .all(|pair| pair[0].task < pair[1].task)
        {
            return Err(Invalid("tasks are listed once each, in order".into()));
        }
        if self.unread.len() > TASK_STATUS_MOST_TASKS
            || !self.unread.windows(2).all(|pair| pair[0] < pair[1])
            || self
                .unread
                .iter()
                .any(|task| self.tasks.iter().any(|read| read.task == *task))
        {
            return Err(Invalid(
                "unread tasks are listed once each, in order, and not among the tasks read".into(),
            ));
        }
        if self.settled.len() > TASK_STATUS_MOST_TASKS
            || !self
                .settled
                .windows(2)
                .all(|pair| pair[0].task < pair[1].task)
            || self.settled.iter().any(|settled| {
                self.tasks.iter().any(|read| read.task == settled.task)
                    || self.unread.contains(&settled.task)
            })
        {
            return Err(Invalid(
                "settled tasks are listed once each, in order, and not among the watched".into(),
            ));
        }
        self.settled.iter().try_for_each(TaskSettled::check)?;
        self.tasks.iter().try_for_each(TaskProgress::check)
    }
}

/// Whether `id` is a store's id: 32 lowercase hexadecimal characters.
pub(crate) fn store_named(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// How a piece of work stands ([`TaskWork`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkStatus {
    Started,
    Done,
    Failed,
    /// It was handed over, and nobody can tell whether it began: it may be going on there.
    Unsure,
    Stopped,
}

/// What started work waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitsFor {
    /// An answer of the person's.
    Person,
    /// Its turn: `pai-tasks` has it, and it hasn't begun, as other work is before it or its agent has
    /// no room for more.
    Turn,
}

/// The most characters of `goal` and of `note` in a [`TaskWork`]. One that is
/// longer ends in `…` ([`TaskWork::goes_on`]): the whole of it is in `tasks/read` ([`TaskWords`]).
pub const TASK_WORK_MOST_CHARS: usize = 300;

/// One piece of work a person or the lamp's own thinking started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskWork {
    /// Its number, which its acts on the robot carry as `task`.
    pub id: u64,
    pub status: WorkStatus,
    /// When the task store first observed this end in this boot, by [`task_boot_ms`].
    /// Absent if it cannot be dated or the job resumed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_boot_ms: Option<u64>,
    /// The person asked to stop this live job. Its acts cease immediately.
    /// Only the agent's end or a confirmed cancellation makes it stopped.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stop_requested: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<WaitsFor>,
    /// While waiting for a turn, the number of the job whose open
    /// question occupies its place at the agent. No question text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_by: Option<u64>,
    /// The ask that started it, by which its asker knows that it began and
    /// what became of it: `tasks/request`'s id, else the `tasks/run` goal's.
    /// None for work from a program that names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
    /// When the line that asked for it ended, on the bus's clock; with no
    /// line, when it was asked for. A stop said since holds its acts. Work from
    /// before the lamp's start has [`Self::BEFORE_THIS_START`]: that clock is gone.
    pub line_us: u64,
    /// The id of that line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// The skill it runs, for work that is one: the robot's own doing, so a
    /// person's stop ends it between two moves too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    /// Memory's id of who asked ([`crate::known::is_person_id`]). Absent
    /// when nobody could tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// Where it is done, as `status` names the place: [`crate::ROBOT`] or a computer
    /// ([`crate::computers()`]). Absent when that computer is paired no more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    /// What it is for, in the words it was started with. Absent once the
    /// person had everything forgotten, as `person` and `note` are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// The work's own last word: what it asks while it waits for the person,
    /// what came of it once it is done or failed. Absent while it has said
    /// nothing, and for work a person stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Why it failed before its agent had it, as the tasks part names it
    /// (`folder_missing`, `busy`): then there is no `note`. Of work still under
    /// way [`Self::NOT_STOPPED`], even once its stop failure was heard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The number of that word (or [`Self::NEVER_BEGAN`], or a step's, [`Self::step`]) while whoever asked
    /// for the work aloud has not been told it: whoever tells it gives the
    /// number back (`tasks/work_told`). Absent once it was told, when there is
    /// nothing to tell, or the chosen delivery is silent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub untold: Option<u64>,
    /// The number of the question its agent waits with (`ask_person`, contract
    /// 0.312), told or not. A computer agent can also mark its final question
    /// (0.485). The work stays started and waits for the person. For unmarked
    /// work that ended, its last word is answerable for a short while.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<u64>,
    /// They asked to be told as it ends ([`TasksRequest::tell`]): its news is then an
    /// answer to them, which waits for less than news nobody asked for.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tell: bool,
    /// How to relay a complete result, when specified by this job (0.424).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then: Option<TaskAnswer>,
    /// Memory's id of the intended listener for a skill the lamp chose
    /// itself. Only for delivery of the result. Gives no authority to act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_person: Option<String>,
}

impl TaskWork {
    /// The number of the word that it never reached its agent.
    pub const NEVER_BEGAN: u64 = 0;
    /// The number of the word that work still `started` reached step `k` (from 1) of its agent's
    /// plan: how it goes, never what came of it, which has its own number as it ends. Counted down
    /// from `u64::MAX`, which no observation's number comes near.
    pub fn step(k: u32) -> u64 {
        u64::MAX - u64::from(k)
    }

    /// The step `word` tells of ([`Self::step`]), if it is a step's.
    pub fn step_of(word: u64) -> Option<u32> {
        u32::try_from(u64::MAX - word).ok().filter(|k| *k > 0)
    }

    /// The `why` of work that goes on though a person asked for its stop: it
    /// couldn't be stopped (contract 0.333).
    pub const NOT_STOPPED: &str = "not_stopped";
    /// The `line_us` of work that was asked for before the lamp's start.
    pub const BEFORE_THIS_START: u64 = 0;

    /// `words` as `goal` and `note` have them: none when there are none, and ending in `…` when they
    /// are cut ([`TASK_WORK_MOST_CHARS`]).
    pub fn shown(words: &str) -> Option<String> {
        let words = words.trim();
        if words.chars().nth(TASK_WORK_MOST_CHARS).is_none() {
            return Some(words.to_owned()).filter(|words| !words.is_empty());
        }
        let kept = words.chars().take(TASK_WORK_MOST_CHARS - 1);
        Some(kept.chain(['…']).collect())
    }

    /// A replacement need not wait for the worker to confirm a stop.
    /// If it reports that the stop failed, the job is still in the way.
    pub fn awaiting_stop(&self) -> bool {
        self.status == WorkStatus::Started
            && self.stop_requested
            && self.why.as_deref() != Some(Self::NOT_STOPPED)
    }

    /// Permission to act ends with the request, even on a slow or failed stop.
    pub fn may_act(&self) -> bool {
        self.status == WorkStatus::Started
            && !self.stop_requested
            && self.why.as_deref() != Some(Self::NOT_STOPPED)
    }

    /// Bind the private progress read to the job's current audience. The talk
    /// decides who may hear it exactly as for the result. A forget clears the
    /// goal as well as the person, so it cannot turn a job into room work.
    pub fn step_for(&self) -> Option<&str> {
        self.goal.as_ref()?;
        (self.may_act() && self.waits_for.is_none()).then(|| {
            self.for_person
                .as_deref()
                .or(self.person.as_deref())
                .unwrap_or("room")
        })
    }

    /// The question its agent waits with at its work: none of work that ended, whose last word is told
    /// as any and may be answered all the same.
    pub fn waits_with(&self) -> Option<u64> {
        self.asks.filter(|_| self.may_act())
    }

    /// It waits for the person at the computer it is done on, with something no answer given to the lamp
    /// reaches: a prompt of that computer's own, which has no number here ([`Self::asks`]).
    pub fn asks_there(&self) -> bool {
        self.may_act()
            && self.waits_for == Some(WaitsFor::Person)
            && self.asks.is_none()
            && self.on.as_deref().is_some_and(|on| on != crate::ROBOT)
    }

    /// Whether `note` was cut, and `tasks/read` has more of it.
    pub fn goes_on(&self) -> bool {
        let note = self.note.as_deref().unwrap_or_default();
        note.ends_with('…') && note.chars().count() == TASK_WORK_MOST_CHARS
    }
}

/// A private `tasks/read` reply with `step_for`. Never carried on either shared topic.
/// The time is when the agent was read, not when it took the step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskStep {
    pub store_id: String,
    pub id: u64,
    pub about: String,
    pub read_unix_ms: u64,
}

/// The words of one piece of work, uncut: what `tasks/read` answers to `{store_id, id}`. They are
/// what [`TaskWork`] has, by the same rules: none once they were forgotten, or when it is no longer
/// there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskWords {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The agent wrote more than the tasks part keeps of an answer: the end isn't there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

impl TaskWords {
    /// Serves it, to the talk alone.
    pub const SERVICE: &str = "tasks/read";
    pub const TYPE: &str = "pai_msgs/TasksRead";
}

/// The work started since the lamp's start, open or ended, as far as the
/// tasks part keeps it (contract 0.184), and work from before it that whoever
/// asked aloud is still owed (contract 0.261). Work is here before it is handed
/// over, so what is said here since an act was asked names its work; the act
/// may still come first, as topics have no order. It says who asked and
/// what for, so it stays on the lamp ([`crate::STAYS_ON_THE_LAMP`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TasksProgress {
    /// The tasks part's store: task numbers belong to it.
    pub store_id: String,
    /// When this tasks part began, on the bus's clock: an ask from before it
    /// that no work here names was lost as the part before it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
    pub tasks: Vec<TaskWork>,
}

impl TasksProgress {
    pub const TYPE: &str = "pai_msgs/TasksProgress";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "tasks/progress";
    /// The tasks part alone says it.
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-tasks.service", "pai")];

    /// A kept value, replaced when anything in it changes.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let people = self.tasks.iter().filter_map(|work| work.person.as_deref());
        let mut words = self
            .tasks
            .iter()
            .flat_map(|work| [&work.goal, &work.note])
            .flatten();
        if !store_named(&self.store_id)
            || self.tasks.len() > TASK_STATUS_MOST_TASKS
            || !self.tasks.windows(2).all(|pair| pair[0].id < pair[1].id)
            || self.tasks.first().is_some_and(|work| work.id == 0)
            || !people.into_iter().all(crate::known::is_person_id)
            || self.tasks.iter().any(|work| {
                work.for_person.as_ref().is_some_and(|id| {
                    !crate::known::is_person_id(id)
                        || work.person.is_some()
                        || work.cause.is_some()
                        || work.skill.is_none()
                        || !matches!(work.then, Some(TaskAnswer::Verbatim | TaskAnswer::Summary))
                })
            })
            || (self.tasks.iter())
                .any(|work| work.ask.as_deref().is_some_and(|id| !crate::is_id(id)))
            || (self.tasks.iter()).any(|work| {
                let started = work.status == WorkStatus::Started;
                (work.stop_requested && !started)
                    || (work.ended_boot_ms.is_some()
                        && matches!(work.status, WorkStatus::Started | WorkStatus::Unsure))
                    || match work.why.as_deref() {
                        Some(TaskWork::NOT_STOPPED) => !started,
                        Some(why) => work.status != WorkStatus::Failed || !crate::is_code(why),
                        None => false,
                    }
            })
            || self.tasks.iter().any(|work| {
                work.blocked_by.is_some_and(|id| {
                    work.status != WorkStatus::Started
                        || work.waits_for != Some(WaitsFor::Turn)
                        || !self.tasks.iter().any(|other| {
                            other.id == id
                                && other.waits_for == Some(WaitsFor::Person)
                                && other.waits_with().is_some()
                        })
                })
            })
            || words.any(|words| words.chars().count() > TASK_WORK_MOST_CHARS)
        {
            return Err(Invalid(
                "tasks/progress: the store, a number, a person or the words".into(),
            ));
        }
        Ok(())
    }
}

/// What the worker needs from the occasion of a request (contract 0.424).
/// Flattened on tasks/request. None of this is a grant of permission.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskHandover {
    /// The person's line when the work is a paraphrase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// The one exchange that the request continues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<TaskExchange>,
    /// Why the lamp chose the work now, or when it fell due.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
    /// Applicable standing wishes, with their conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wishes: Vec<String>,
    /// The language in which to answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaks: Option<String>,
    /// How the final answer will be used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then: Option<TaskAnswer>,
    /// Memory's id of the intended listener for a skill the lamp chose
    /// itself. Only for delivery of the result. Gives no authority to act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_person: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskExchange {
    /// What the person said.
    pub they: String,
    /// What they heard the lamp say.
    pub you: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskAnswer {
    /// The lamp gives the answer in one or two sentences.
    Summary,
    /// Read the answer as written.
    Verbatim,
    /// No spoken result.
    Silent,
}

/// A skill on the robot, asked for by either mind (`tasks/request`, contract
/// 0.217): `pai-tasks` starts it at once, with no offer before it. That it
/// began is on `tasks/progress`, by this ask's id ([`TaskWork::ask`]); that
/// it didn't is on `act/progress`, `dropped` and why. It says a person's
/// words, so it stays on the lamp ([`crate::STAYS_ON_THE_LAMP`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TasksRequest {
    #[serde(flatten)]
    pub handover: TaskHandover,
    pub id: String,
    pub at_us: u64,
    /// The mind that asks: [`ActFrom::Talk`] or [`ActFrom::Thought`].
    pub from: ActFrom,
    /// The skill to run. With none it is other work, for a person's line alone, from the talk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    /// Where they said that work is to be done ([`crate::place_named`]); with none it goes where their
    /// work goes. A skill is done on the robot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    /// What it is for: the person's words, or the thinking's own.
    pub words: String,
    /// The line a person asked for it in; none when the lamp starts it by
    /// itself. `pai-tasks` weighs the thinking's by `call/verdict`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// When that line ended, where the asker knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_us: Option<u64>,
    /// Memory's id of who said it ([`crate::known::is_person_id`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// They asked in that line to be told as it ends (contract 0.363).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tell: bool,
}

impl TasksRequest {
    pub const TYPE: &str = "pai_msgs/TasksRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "tasks/request";
    /// `pai-tasks`' name on this topic.
    pub const READER: &str = "tasks_starts";
    /// The two minds, as the kernel names them.
    pub const WRITERS: &[pai_bus::Writer] = &[
        pai_bus::Writer::new("pai-mind.service", "pai"),
        pai_bus::Writer::new("pai-thought.service", "root"),
    ];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let ids = [Some(&self.id), self.cause.as_ref()];
        let no_line =
            self.cause.is_none() && (self.line_us.is_some() || self.person.is_some() || self.tell);
        let person = self.person.as_deref();
        // The line that asks for work is its yes.
        let whose = match self.skill.as_deref() {
            Some(skill) => crate::is_skill(skill),
            None => self.from == ActFrom::Talk && self.cause.is_some(),
        };
        let place = self
            .on
            .as_deref()
            .is_none_or(|on| self.skill.is_none() && crate::place_named(on).as_deref() == Some(on));
        if !ids.into_iter().flatten().all(|id| crate::is_id(id))
            || !matches!(self.from, ActFrom::Talk | ActFrom::Thought)
            || !whose
            || !place
            || self.words.trim().is_empty()
            || no_line
            || (self.cause.is_none()
                && (self.handover.said.is_some() || self.handover.before.is_some()))
            || self.handover.for_person.as_ref().is_some_and(|id| {
                !crate::known::is_person_id(id)
                    || self.cause.is_some()
                    || self.skill.is_none()
                    || self.from != ActFrom::Thought
                    || !matches!(
                        self.handover.then,
                        Some(TaskAnswer::Summary | TaskAnswer::Verbatim)
                    )
            })
            || person.is_some_and(|id| !crate::known::is_person_id(id))
        {
            return Err(Invalid(
                "tasks/request: an id, a mind, its words, a skill or a person's line, a place, or who asked in no line".into(),
            ));
        }
        Ok(())
    }
}

/// How far signing a person's computer in has come (`tasks/sign_in`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignInStands {
    /// None since the tasks part started.
    #[default]
    None,
    /// Begun; no code yet.
    Starting,
    /// It waits for the person to type its code, or scan its QR.
    Code,
    /// They approved it on their computer: it waits for their yes to the account.
    Asking,
    /// They answered; how it went isn't known yet.
    Answered,
    Done,
    /// It ended without signing in: `why` says how.
    Failed,
}

/// Signing a person's computer in, as far as it has come. Never its code, its link or the account:
/// whoever says those asks the tasks part for them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskSignIn {
    pub stands: SignInStands,
    /// Which sign-in: none with [`SignInStands::None`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    /// When it came to stand so, on the bus's clock: with every sign-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
    /// It was started in the owner's app and is answered there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_app: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl TaskSignIn {
    pub const TYPE: &str = "pai_msgs/TaskSignIn";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "tasks/sign_in";
    /// The tasks part alone says it.
    pub const WRITERS: &[pai_bus::Writer] = TasksProgress::WRITERS;

    /// A kept value, replaced when anything in it changes.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let none = self.stands == SignInStands::None;
        if none != self.id.is_none()
            || none != self.since_us.is_none()
            || (self.stands == SignInStands::Failed) != self.why.is_some()
            || self.why.as_deref().is_some_and(|why| !crate::is_code(why))
        {
            return Err(Invalid(
                "tasks/sign_in: an id and a time with every sign-in, and why it failed, as a code"
                    .into(),
            ));
        }
        Ok(())
    }
}

/// The most engines [`TaskEngines`] lists: the lamp's own (OpenClaw,
/// Hermes, Codex, Claude Code), with room for the next ones.
pub const TASK_ENGINES_MOST: usize = 8;

/// Why an engine's kept session is not ready, from a fixed list
/// (pai-tasks' `pai_agent_gateway::Error`, #10724). Never the gateway's
/// own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineNotReady {
    /// Not up or not serving yet (starting, or down).
    NotReady,
    /// Up, but it refused the session (sign-in, protocol, scope).
    Refused,
    /// The connection broke.
    Lost,
    /// The look ran out of time.
    TimedOut,
    /// Serving, its kept session busy with a change.
    Busy,
    /// The kept session is being made again (a reset).
    Resetting,
    /// Any other.
    Other,
}

/// One engine of the lamp's own, as pai-tasks last looked at it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineReadiness {
    /// As `tasks/status` names engines: `openclaw`, `hermes`, `codex` or
    /// `claude`.
    pub engine: String,
    /// Its session is up and takes turns now.
    pub ready: bool,
    /// Why not, when not ready and looked at; absent when ready.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<EngineNotReady>,
    /// Since when not ready, in milliseconds since 1970 UTC; absent when
    /// ready or not looked at yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_unix_ms: Option<u64>,
}

/// The lamp's own engines' health and readiness and the engine choice
/// (`tasks/engines`, #10724 step 1): the lamp's default agent now and, for
/// each engine with a session in pai-tasks, whether it is ready, why not
/// and since when. Published by `pai-tasks serve --progress` at start and
/// on each change, never on a timer. Names from fixed lists and numbers only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskEngines {
    /// The engine the lamp's work runs on (the owner's choice in the app,
    /// else the build's), as pai-tasks last read one; absent until one is
    /// read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// Each engine with a session in pai-tasks, in pai-tasks' order.
    pub engines: Vec<EngineReadiness>,
}

impl TaskEngines {
    pub const TYPE: &str = "pai_msgs/TaskEngines";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "tasks/engines";

    /// A kept value, replaced when it changes: no period, as `tasks/status`.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self
            .default
            .as_deref()
            .is_some_and(|name| !engine_named(name))
        {
            return Err(Invalid(
                "an engine is 1..32 lowercase letters, digits or underscores".into(),
            ));
        }
        if self.engines.len() > TASK_ENGINES_MOST {
            return Err(Invalid(format!(
                "{} engines: at most {TASK_ENGINES_MOST}",
                self.engines.len()
            )));
        }
        for (at, one) in self.engines.iter().enumerate() {
            if !engine_named(&one.engine) {
                return Err(Invalid(
                    "an engine is 1..32 lowercase letters, digits or underscores".into(),
                ));
            }
            if self.engines[..at].iter().any(|e| e.engine == one.engine) {
                return Err(Invalid("engines are listed once each".into()));
            }
            if one.ready && (one.why.is_some() || one.since_unix_ms.is_some()) {
                return Err(Invalid("a ready engine has no why and no since".into()));
            }
            if one.since_unix_ms.is_some_and(|ms| ms > MOST_UNIX_MS) {
                return Err(Invalid("a time is within years 1970 through 9999".into()));
            }
        }
        Ok(())
    }
}

/// The tasks part's optional topics, apart from the first topics.
pub fn tasks_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (TaskStatus::TOPIC, TaskStatus::declaration()),
        (TasksProgress::TOPIC, TasksProgress::declaration()),
        (TasksRequest::TOPIC, TasksRequest::declaration()),
        (TaskSignIn::TOPIC, TaskSignIn::declaration()),
        (TaskEngines::TOPIC, TaskEngines::declaration()),
    ]
}

#[cfg(test)]
mod request_tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn a_steps_word_is_known_by_its_number_and_no_other_is() {
        for k in [1, 2, u32::MAX] {
            assert_eq!(TaskWork::step_of(TaskWork::step(k)), Some(k));
        }
        for word in [TaskWork::NEVER_BEGAN, 1, 42, u64::MAX] {
            assert_eq!(TaskWork::step_of(word), None, "{word}");
        }
    }

    #[test]
    fn a_listener_is_only_for_an_autonomous_spoken_result() {
        let id = "p-1234567890abcdef";
        let wire = json!({"id":"s-1","at_us":1,"from":"thought","skill":"story","words":"Tell a story","then":"summary","for_person":id});
        let mut ask: TasksRequest = serde_json::from_value(wire.clone()).unwrap();
        ask.check().unwrap();
        assert_eq!(json!(ask), wire);
        ask.cause = Some("line-2".into());
        assert!(ask.check().is_err());
        ask.cause = None;
        ask.handover.then = Some(TaskAnswer::Silent);
        assert!(ask.check().is_err());
        ask.handover.then = Some(TaskAnswer::Verbatim);
        ask.handover.for_person = Some("a guest".into());
        assert!(ask.check().is_err());
    }

    #[test]
    fn only_an_observed_end_has_a_date() {
        let mut progress: TasksProgress = serde_json::from_value(json!({
            "store_id":"0".repeat(32), "tasks":[{"id":7,"line_us":1,"status":"done"}]
        }))
        .unwrap();
        progress.check().unwrap();
        assert!(json!(progress.tasks[0]).get("ended_boot_ms").is_none());
        progress.tasks[0].ended_boot_ms = Some(42);
        progress.check().unwrap();
        assert_eq!(json!(progress.tasks[0])["ended_boot_ms"], 42);
        for status in [WorkStatus::Started, WorkStatus::Unsure] {
            progress.tasks[0].status = status;
            assert!(progress.check().is_err());
        }
    }

    #[test]
    fn asking_to_stop_live_work_does_not_report_an_end() {
        let mut progress: TasksProgress = serde_json::from_value(json!({
            "store_id":"0".repeat(32), "tasks":[{"id":7,"line_us":1,"status":"started"}]
        }))
        .unwrap();
        progress.check().unwrap();
        assert!(progress.tasks[0].may_act());
        assert!(json!(progress.tasks[0]).get("stop_requested").is_none());
        progress.tasks[0].stop_requested = true;
        progress.check().unwrap();
        let wire = json!(progress);
        assert_eq!(wire["tasks"][0]["stop_requested"], true);
        assert_eq!(wire["tasks"][0]["status"], "started");
        assert!(!progress.tasks[0].may_act());
        progress.tasks[0].why = Some(TaskWork::NOT_STOPPED.into());
        progress.check().unwrap();
        progress.tasks[0].why = Some("unrelated".into());
        assert!(progress.check().is_err());
        progress.tasks[0].why = None;
        progress.tasks[0].status = WorkStatus::Stopped;
        assert!(progress.check().is_err());
        progress.tasks[0].stop_requested = false;
        progress.check().unwrap();
        assert!(!progress.tasks[0].may_act());
    }

    #[test]
    fn handover_is_optional_and_flat_on_the_wire() {
        let mut wire =
            json!({"id":"d-1","at_us":1,"from":"talk","words":"Find books","cause":"l-1"});
        let plain: TasksRequest = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(json!(plain), wire);
        wire["said"] = json!("Which is shortest?");
        wire["before"] = json!({"they":"Books on bees","you":"Shall I compare them?"});
        wire["because"] = json!("The person accepted.");
        wire["wishes"] = json!(["Large print"]);
        wire["speaks"] = json!("English");
        wire["then"] = json!("summary");
        let mut ask: TasksRequest = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(json!(ask), wire);
        ask.check().unwrap();
        ask.cause = None;
        ask.skill = Some("story".into());
        ask.from = ActFrom::Thought;
        assert!(ask.check().is_err());
    }

    /// Only a person's line can have asked to be told as the work ends; left out, nothing is said of it.
    #[test]
    fn only_a_line_asks_to_be_told() {
        let ask = |cause: Value, tell: bool| {
            let mut ask = json!({"id": "d-1-a1", "at_us": 1, "from": "talk", "skill": "look-for-things",
                "words": "Where are my keys?", "cause": cause});
            if tell {
                ask["tell"] = json!(true);
            }
            serde_json::from_value::<TasksRequest>(ask).unwrap()
        };
        assert!(ask(json!("l-1"), true).check().is_ok());
        assert!(ask(Value::Null, true).check().is_err());
        let plain = ask(Value::Null, false);
        assert!(plain.check().is_ok());
        assert!(json!(plain).get("tell").is_none());
    }
}
