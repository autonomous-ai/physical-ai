//! The stream: one conversation with the model, kept open all day, one step at a time.
//!
//! The conversation starts with a fixed opening (the character, the person, yesterday's page
//! and the skills). Each step appends the new moment: the picture, the events and the lines heard
//! since the last step, and the frames. The model answers with a record ([`crate::record`]).
//! After its step, the moment is kept in the history as one short line, so the history grows by
//! a line and a record a step, never by a whole picture.
//!
//! When to step: at once on a change (an event of the world, a line heard), otherwise on the
//! clock while awake ([`pace`]). Never while asleep (muted, or in quiet hours) or offline. A new
//! change while a step runs cuts it: its request is dropped and its half answer with it, and the
//! next step's moment holds everything since the last whole step.
//!
//! When the history grows past [`LONG_CHARS`], a second call writes the day so far from the older
//! exchanges, and it is swapped in for them at a quiet moment: no step running, no change waiting.
use crate::record::{self, Refused};
use pai_mind::model::{Ask, Model, Piece};
pub use pai_msgs::StepCause as Cause;
use pai_msgs::ThoughtStep;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// The clock's step with someone in view and no conversation open: the stream is busiest when
/// the person is alone with the lamp.
pub const PACE_ALONE: Duration = Duration::from_secs(5);
/// While a conversation is open: the talker has the person; the stream keeps up.
pub const PACE_TALKING: Duration = Duration::from_secs(10);
/// With nobody in view.
pub const PACE_EMPTY: Duration = Duration::from_secs(15);
/// The most one step may take, request to its last word.
pub const STEP_WITHIN: Duration = Duration::from_secs(20);
/// The history's size, in characters, past which the older exchanges are summarised.
pub const LONG_CHARS: usize = 24_000;
/// The newest exchanges kept as they are when the older ones are summarised.
pub const KEEP_EXCHANGES: usize = 4;
/// The most lines, events or frames one moment carries; older ones are counted, not told.
pub const MOST_PER_MOMENT: usize = 12;
/// The most characters of a moment's line in the history.
pub const MOST_LINE_CHARS: usize = 300;
/// The most of each (events, lines, frames) kept between whole steps: while every step fails
/// (the relay at its limit all night), older ones are let go and counted, never kept without end.
pub const MOST_KEPT: usize = 4 * MOST_PER_MOMENT;
/// A change cuts a running step only this young. Older, the step finishes and the change starts
/// the next one at once, so a lively room can't cut every step before it lands.
pub const CUT_WITHIN: Duration = Duration::from_millis(1_500);

/// The opening used when no opening file is given: the robot's own files
/// (`os/deploy/robots/lamp/thought/`), in their order: who it is, its days in steps, its
/// manners, then the record it answers with, a blank line between them but for the first two,
/// which are one part. Who it is, `character.md`, is `pai-mind`'s too, so the lamp's thoughts and
/// its words come from one character. The day's parts (the person, yesterday's page and
/// the skills) go between the manners and the record once their pieces give them.
pub const DEFAULT_OPENING: &str = concat!(
    include_str!("../../../deploy/robots/lamp/thought/character.md"),
    include_str!("../../../deploy/robots/lamp/thought/steps.md"),
    "\n",
    include_str!("../../../deploy/robots/lamp/thought/manners.md"),
    "\n",
    include_str!("../../../deploy/robots/lamp/thought/record.md"),
);

const SUMMARY_SYSTEM: &str = "You keep the lamp's page for today. Write the day so far in at most \
150 words: who was here, what happened, what was said and done, what is still owed. Plain \
sentences, only what the moments say, no record lines.";

/// The cause's name, as `thought/step` writes it.
pub fn cause_name(cause: Cause) -> &'static str {
    match cause {
        Cause::Change => "change",
        Cause::Clock => "clock",
    }
}

/// The clock's step for what is in view.
pub fn pace(view: &View) -> Duration {
    if view.people == 0 {
        PACE_EMPTY
    } else if view.conversation_open {
        PACE_TALKING
    } else {
        PACE_ALONE
    }
}

/// The lamp as the newest `world/state`, `mood/state` and `robot/online` have it.
#[derive(Clone, Debug, Default)]
pub struct View {
    /// Awake ([`awake`]): only then does the stream step or keep what arrives.
    pub awake: bool,
    pub people: u8,
    pub conversation_open: bool,
    /// The picture of now, as text (the world view, compact).
    pub picture: String,
    /// The lamp's local time ([`time_told`]), "09:32 on Tuesday"; empty when the clock isn't set.
    pub time: String,
    /// The routines on the person's page due now (`day::due`), told after the time.
    pub due: Vec<String>,
}

/// The first moment the lamp's clock can be trusted: 2025-01-01 UTC. Before it, the clock was
/// never set (a lamp up before the network), and a time told would be wrong.
const CLOCK_SET_MS: u64 = 1_735_689_600_000;

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// The lamp's local time at `unix_ms` in `zone`, as each moment tells it: "09:32 on Tuesday".
/// Empty before the clock was set ([`CLOCK_SET_MS`]). The stream is never told the time
/// otherwise, and a routine "around 9:30 on weekdays" needs both.
pub fn time_told(unix_ms: u64, zone: &pai_local_time::LocalTime) -> String {
    let Some((minute, weekday)) = clock(unix_ms, zone) else {
        return String::new();
    };
    format!(
        "{:02}:{:02} on {}",
        minute / 60,
        minute % 60,
        WEEKDAYS[weekday]
    )
}

/// The local minute of the day and the weekday (0 is Monday) at `unix_ms`; none before the clock
/// was set ([`CLOCK_SET_MS`]).
pub fn clock(unix_ms: u64, zone: &pai_local_time::LocalTime) -> Option<(u16, usize)> {
    if unix_ms < CLOCK_SET_MS {
        return None;
    }
    // 1970-01-01 was a Thursday.
    let weekday = (zone.day(unix_ms) + 3).rem_euclid(7) as usize;
    Some((zone.minute_of_day(unix_ms), weekday))
}

/// Whether the lamp is awake for the stream, from the newest fresh `world/state` (`world`), the
/// `robot/online` word (`online`) and the newest fresh `mood/state`'s `asleep` (`mood_asleep`):
/// not muted, not in quiet hours, the privacy slide read open, no gate hold on the lamp's own
/// acts (`own`, held while it sleeps), online, and the mood fresh and awake. No fresh world or
/// mood is asleep.
pub fn awake(world: Option<&Value>, online: Option<bool>, mood_asleep: Option<bool>) -> bool {
    let Some(world) = world else {
        return false;
    };
    let flag = |field: &str| world[field].as_bool().unwrap_or(false);
    let own_held = world["hold"]
        .as_array()
        .is_some_and(|holds| holds.iter().any(|hold| hold["scope"] == "own"));
    !flag("muted")
        && !flag("quiet_hours")
        && world["privacy"] == "open"
        && !own_held
        && online != Some(false)
        && mood_asleep == Some(false)
}

/// The view from the newest fresh `world/state`, `robot/online` and `mood/state`'s `asleep`.
pub fn view(world: Option<&Value>, online: Option<bool>, mood_asleep: Option<bool>) -> View {
    let Some(state) = world else {
        return View::default();
    };
    View {
        awake: awake(world, online, mood_asleep),
        people: state["people_in_view"].as_u64().unwrap_or(0).min(255) as u8,
        conversation_open: state["conversation_open"].as_bool().unwrap_or(false),
        picture: picture(state),
        time: String::new(),
        due: Vec::new(),
    }
}

/// What arrived since the last poll.
#[derive(Clone, Debug, Default)]
pub struct Fresh {
    /// The world's changes: each starts a step at once, or cuts the one running.
    pub events: Vec<String>,
    /// The lamp's own events (how its act went): told in the next moment, never a change, so a
    /// step's own nod doesn't start the next step.
    pub own: Vec<String>,
    /// Each heard line as told, and beside it, in the same order, its `hearing/line` id.
    pub lines: Vec<String>,
    pub line_ids: Vec<String>,
    pub frames: Vec<String>,
    /// The id of the newest change among these: a line's id, or an event's ref.
    pub cause_id: Option<String>,
}

impl Fresh {
    fn changed(&self) -> bool {
        !self.events.is_empty() || !self.lines.is_empty()
    }
}

/// A step's id on the bus: this run's mark (when it started) and the step's number, so ids
/// stay unique across restarts as the contract asks; the number alone with no mark (tests).
pub fn step_id(run: &str, n: u64) -> String {
    if run.is_empty() {
        n.to_string()
    } else {
        format!("{run}-{n}")
    }
}

/// What a poll gave, for the bus and the journal.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// A whole step, checked by the contract, and how long its call took.
    Step(Box<ThoughtStep>, Duration),
    /// The model answered, but not with a record the contract takes.
    Refused(u64, Refused),
    /// The step's call failed: a short reason.
    Failed(u64, String),
    /// A new moment cut the step; its half answer is dropped.
    Cut(u64),
    /// The step left out this many body actions that named no move of the body's; the step
    /// itself goes on.
    Dropped(u64, usize),
    /// The day so far was swapped in for this many older exchanges.
    Summarised(usize),
}

/// The conversation: the opening, the day so far, and the exchanges since.
#[derive(Clone, Debug)]
pub struct Conversation {
    opening: String,
    summary: Option<String>,
    /// Each step's moment as one line, and the model's answer.
    history: Vec<(String, String)>,
}

impl Conversation {
    pub fn new(opening: String) -> Self {
        Self {
            opening,
            summary: None,
            history: Vec::new(),
        }
    }

    fn system(&self) -> String {
        match &self.summary {
            Some(summary) => format!("{}\n\nThe day so far:\n{summary}", self.opening),
            None => self.opening.clone(),
        }
    }

    /// The request for a step: the conversation so far, then the whole new moment.
    pub fn ask(&self, moment: &str) -> Ask {
        let mut messages = vec![json!({"role": "system", "content": self.system()})];
        for (line, answer) in &self.history {
            messages.push(json!({"role": "user", "content": line}));
            messages.push(json!({"role": "assistant", "content": answer}));
        }
        messages.push(json!({"role": "user", "content": moment}));
        Ask {
            messages,
            tools: Vec::new(),
        }
    }

    pub fn keep(&mut self, line: String, answer: String) {
        self.history.push((line, answer));
    }

    pub fn chars(&self) -> usize {
        self.history
            .iter()
            .map(|(line, answer)| line.len() + answer.len())
            .sum()
    }

    pub fn exchanges(&self) -> usize {
        self.history.len()
    }

    pub fn summary(&self) -> Option<&str> {
        self.summary.as_deref()
    }

    /// The request that writes the day so far from the first `older` exchanges.
    pub fn summary_ask(&self, older: usize) -> Ask {
        let mut text = String::new();
        if let Some(summary) = &self.summary {
            text.push_str("Earlier today:\n");
            text.push_str(summary);
            text.push_str("\n\n");
        }
        for (line, answer) in self.history.iter().take(older) {
            text.push_str(line);
            text.push('\n');
            text.push_str(answer);
            text.push_str("\n\n");
        }
        Ask {
            messages: vec![
                json!({"role": "system", "content": SUMMARY_SYSTEM}),
                json!({"role": "user", "content": text}),
            ],
            tools: Vec::new(),
        }
    }

    /// The day so far, in place of the first `older` exchanges.
    pub fn swap(&mut self, summary: String, older: usize) {
        let older = older.min(self.history.len());
        self.history.drain(..older);
        self.summary = Some(summary);
    }
}

/// A call in flight: its answer comes on `answer`; aborting `task` drops the request.
struct Call {
    task: JoinHandle<()>,
    answer: oneshot::Receiver<Result<String, String>>,
}

impl Call {
    fn start(model: &Arc<dyn Model>, ask: Ask) -> Self {
        let (tx, answer) = oneshot::channel();
        let model = Arc::clone(model);
        let task = tokio::spawn(async move {
            let said = match tokio::time::timeout(STEP_WITHIN, whole(model, ask)).await {
                Ok(said) => said,
                Err(_) => Err("no whole answer in time".to_owned()),
            };
            let _ = tx.send(said);
        });
        Self { task, answer }
    }

    /// The answer once it has come.
    fn taken(&mut self) -> Option<Result<String, String>> {
        match self.answer.try_recv() {
            Ok(said) => Some(said),
            Err(oneshot::error::TryRecvError::Empty) => None,
            Err(oneshot::error::TryRecvError::Closed) => Some(Err("the call stopped".to_owned())),
        }
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        // The request and its stream go with the task.
        self.task.abort();
    }
}

/// The model's whole text for `ask`.
async fn whole(model: Arc<dyn Model>, ask: Ask) -> Result<String, String> {
    let mut pieces = model.ask(ask);
    let mut text = String::new();
    while let Some(piece) = pieces.recv().await {
        match piece {
            Piece::Text(words) => text.push_str(&words),
            Piece::Calls(_) => {}
            Piece::Done => return Ok(text),
            Piece::Failed(why) => return Err(why),
        }
    }
    Err("cut".to_owned())
}

struct Running {
    id: u64,
    cause: Cause,
    cause_id: Option<String>,
    /// The ids of the lines this moment told: a talk may answer only one of them.
    line_ids: Vec<String>,
    at_us: u64,
    began: Instant,
    line: String,
    /// How many of each buffer the moment took: the events, the lines and the frames.
    took: (usize, usize, usize),
    call: Call,
}

struct Summarising {
    older: usize,
    call: Call,
}

/// The stream's state between polls.
pub struct Stream {
    model: Arc<dyn Model>,
    conversation: Conversation,
    running: Option<Running>,
    summarising: Option<Summarising>,
    /// A summary come back, waiting for a quiet moment: its text and how many exchanges it holds.
    ready: Option<(String, usize)>,
    next_id: u64,
    /// This run's mark in every step's id.
    run: String,
    /// When the clock's next step is due; none before the first poll awake.
    due_us: Option<u64>,
    /// A change came while a step too old to cut ran: the next step starts at once.
    pending: bool,
    /// The history's length when a summary last failed: tried again only once it grows.
    summary_failed_at: Option<usize>,
    /// Since the last whole step.
    events: Vec<String>,
    lines: Vec<String>,
    line_ids: Vec<String>,
    frames: Vec<String>,
    /// How many were let go past [`MOST_KEPT`] since the last whole step.
    let_go: usize,
    /// The newest change's id since the last whole step.
    cause_id: Option<String>,
}

/// Lets the oldest go past [`MOST_KEPT`], and says how many, so a running step's count of what
/// it took moves with them.
fn keep_newest(items: &mut Vec<String>) -> usize {
    let over = items.len().saturating_sub(MOST_KEPT);
    items.drain(..over);
    over
}

fn told(items: &[String]) -> String {
    let from = items.len().saturating_sub(MOST_PER_MOMENT);
    let mut text = String::new();
    if from > 0 {
        text.push_str(&format!("  ({from} earlier, not told)\n"));
    }
    for item in &items[from..] {
        text.push_str("  - ");
        text.push_str(item);
        text.push('\n');
    }
    text
}

impl Stream {
    pub fn new(model: Arc<dyn Model>, opening: String) -> Self {
        Self {
            model,
            conversation: Conversation::new(opening),
            running: None,
            summarising: None,
            ready: None,
            next_id: 1,
            run: String::new(),
            due_us: None,
            pending: false,
            summary_failed_at: None,
            events: Vec::new(),
            lines: Vec::new(),
            line_ids: Vec::new(),
            frames: Vec::new(),
            let_go: 0,
            cause_id: None,
        }
    }

    /// Lets go of everything waiting for the next moment.
    fn forget(&mut self) {
        self.events.clear();
        self.lines.clear();
        self.line_ids.clear();
        self.frames.clear();
        self.let_go = 0;
        self.cause_id = None;
        self.pending = false;
    }

    /// Marks every step's id with `run` (this start's time), so ids stay unique across restarts.
    pub fn marked(mut self, run: &str) -> Self {
        self.run = run.to_owned();
        self
    }

    pub fn conversation(&self) -> &Conversation {
        &self.conversation
    }

    /// Put `opening` in the place of the conversation's opening, keeping its history and the day so
    /// far: memory's pages came later, or changed (`day::Refresh`).
    pub fn set_opening(&mut self, opening: String) {
        self.conversation.opening = opening;
    }

    /// Start the conversation afresh on `opening`, after memory forgot (`memory/forgot`): a step
    /// under way is cut and its half answer dropped, a summary asked or waiting is dropped, and
    /// nothing told before is kept, not the history, the day so far or what waits for the next
    /// moment. Step ids go on, unique. The cut step's id, if one ran.
    pub fn afresh(&mut self, opening: String) -> Option<Out> {
        let cut = self.running.take().map(|running| Out::Cut(running.id));
        self.summarising = None;
        self.ready = None;
        self.summary_failed_at = None;
        self.pending = false;
        self.events.clear();
        self.lines.clear();
        self.line_ids.clear();
        self.frames.clear();
        self.let_go = 0;
        self.cause_id = None;
        self.conversation = Conversation::new(opening);
        cut
    }

    pub fn stepping(&self) -> bool {
        self.running.is_some()
    }

    /// The whole moment the model is told.
    fn moment(&self, cause: Cause, view: &View) -> String {
        let mut text = format!("A new moment ({}).\n", cause_name(cause));
        if !view.time.is_empty() {
            text.push_str(&format!("It is {}.\n", view.time));
        }
        for routine in &view.due {
            text.push_str(&format!("A routine due now, from their page: {routine}\n"));
        }
        text.push_str(&format!("The picture: {}\n", view.picture));
        if !self.events.is_empty() {
            text.push_str("Events since the last moment:\n");
            text.push_str(&told(&self.events));
        }
        if !self.lines.is_empty() {
            text.push_str("Heard since the last moment:\n");
            text.push_str(&told(&self.lines));
        }
        if !self.frames.is_empty() {
            text.push_str("Frames:\n");
            text.push_str(&told(&self.frames));
        }
        if self.let_go > 0 {
            text.push_str(&format!(
                "({} more since the last moment, not kept)\n",
                self.let_go
            ));
        }
        text
    }

    /// The moment as it stays in the history: one line, the picture left out.
    fn line(&self, cause: Cause) -> String {
        let mut parts = vec![format!("A moment ({})", cause_name(cause))];
        if !self.events.is_empty() {
            parts.push(format!("events: {}", self.events.join("; ")));
        }
        if !self.lines.is_empty() {
            parts.push(format!("heard: {}", self.lines.join("; ")));
        }
        if !self.frames.is_empty() {
            parts.push(format!("{} frames", self.frames.len()));
        }
        parts.join(". ").chars().take(MOST_LINE_CHARS).collect()
    }

    fn begin(&mut self, cause: Cause, view: &View, now_us: u64) {
        let ask = self.conversation.ask(&self.moment(cause, view));
        let id = self.next_id;
        self.next_id += 1;
        let cause_id = match cause {
            Cause::Change => self.cause_id.clone(),
            Cause::Clock => None,
        };
        self.pending = false;
        self.running = Some(Running {
            id,
            cause,
            cause_id,
            line_ids: self.line_ids.clone(),
            at_us: now_us,
            began: Instant::now(),
            line: self.line(cause),
            took: (self.events.len(), self.lines.len(), self.frames.len()),
            call: Call::start(&self.model, ask),
        });
    }

    /// One look: takes what arrived, and starts, cuts or ends a step. Call it often (every
    /// 50 ms or so), on the runtime that runs the model's calls.
    pub fn poll(&mut self, now_us: u64, view: &View, fresh: Fresh) -> Vec<Out> {
        let mut out = Vec::new();
        if !view.awake {
            // Asleep or offline: no step, and what arrives now is never told, not even later.
            if let Some(running) = self.running.take() {
                out.push(Out::Cut(running.id));
            }
            // Falling asleep (a mute, the slide shut) forgets what was waiting too: nothing
            // said before it is told once the lamp wakes.
            self.forget();
            self.due_us = None;
            return out;
        }
        let changed = fresh.changed();
        if changed && fresh.cause_id.is_some() {
            self.cause_id = fresh.cause_id;
        }
        self.events.extend(fresh.events);
        self.events.extend(fresh.own);
        self.lines.extend(fresh.lines);
        self.line_ids.extend(fresh.line_ids);
        self.frames.extend(fresh.frames);
        let let_go = (
            keep_newest(&mut self.events),
            keep_newest(&mut self.lines),
            keep_newest(&mut self.frames),
        );
        keep_newest(&mut self.line_ids);
        self.let_go += let_go.0 + let_go.1 + let_go.2;
        if let Some(running) = self.running.as_mut() {
            running.took.0 = running.took.0.saturating_sub(let_go.0);
            running.took.1 = running.took.1.saturating_sub(let_go.1);
            running.took.2 = running.took.2.saturating_sub(let_go.2);
        }
        if changed {
            match &self.running {
                Some(running) if running.began.elapsed() < CUT_WITHIN => {
                    let running = self.running.take().expect("a step is running");
                    out.push(Out::Cut(running.id));
                }
                Some(_) => self.pending = true,
                None => {}
            }
        }
        if let Some(running) = self.running.as_mut()
            && let Some(said) = running.call.taken()
        {
            let running = self.running.take().expect("a step is running");
            let took = running.began.elapsed();
            match said {
                Ok(text) => {
                    self.taken(running.took);
                    match record::parse(&text).and_then(|record| {
                        answered(record, &running.line_ids, running.cause, &running.cause_id)
                    }) {
                        Ok(record) => {
                            if record.dropped > 0 {
                                out.push(Out::Dropped(running.id, record.dropped));
                            }
                            let step = ThoughtStep {
                                id: step_id(&self.run, running.id),
                                at_us: running.at_us,
                                cause: running.cause,
                                cause_id: running.cause_id,
                                answers: record.answers,
                                actions: record.actions,
                            };
                            match step.check() {
                                Ok(()) => out.push(Out::Step(Box::new(step), took)),
                                Err(_) => out.push(Out::Refused(
                                    running.id,
                                    Refused("a step the contract refuses"),
                                )),
                            }
                            self.conversation.keep(running.line, text);
                        }
                        // A refused answer is not kept: the model isn't shown it as its own turn.
                        Err(why) => out.push(Out::Refused(running.id, why)),
                    }
                }
                Err(why) => {
                    // A request the service refuses (a 4xx) is let go with its moment, so the
                    // next step never sends it again; a step that failed on the way (no answer,
                    // a 5xx) keeps its moment for the next. Neither touches the history.
                    if refused(&why) {
                        self.taken(running.took);
                    }
                    out.push(Out::Failed(running.id, why));
                }
            }
            self.due_us = Some(now_us + pace(view).as_micros() as u64);
        }
        if self.running.is_none() {
            let due = self.due_us.is_none_or(|due| now_us >= due);
            if changed || self.pending {
                self.begin(Cause::Change, view, now_us);
            } else if due {
                self.begin(Cause::Clock, view, now_us);
            }
        }
        self.summarise(changed, &mut out);
        out
    }

    /// Lets go of what a moment took (`took`: its events, lines and frames), once it was
    /// answered or refused.
    fn taken(&mut self, took: (usize, usize, usize)) {
        let (events, lines, frames) = took;
        self.events.drain(..events.min(self.events.len()));
        self.lines.drain(..lines.min(self.lines.len()));
        self.line_ids.drain(..lines.min(self.line_ids.len()));
        self.frames.drain(..frames.min(self.frames.len()));
        self.let_go = 0;
        if !self.pending {
            self.cause_id = None;
        }
    }

    fn summarise(&mut self, changed: bool, out: &mut Vec<Out>) {
        if let Some(summarising) = self.summarising.as_mut()
            && let Some(said) = summarising.call.taken()
        {
            let older = summarising.older;
            self.summarising = None;
            match said.map(|text| text.trim().to_owned()) {
                Ok(text) if !text.is_empty() => self.ready = Some((text, older)),
                // Failed or empty: tried again only once the history has grown, never each poll.
                _ => self.summary_failed_at = Some(self.conversation.exchanges()),
            }
        }
        if self.ready.is_some() && self.running.is_none() && !changed {
            let (summary, older) = self.ready.take().expect("a summary is ready");
            self.conversation.swap(summary, older);
            out.push(Out::Summarised(older));
        }
        if self.summarising.is_none()
            && self.ready.is_none()
            && self
                .summary_failed_at
                .is_none_or(|at| self.conversation.exchanges() > at)
            && self.conversation.chars() > LONG_CHARS
            && self.conversation.exchanges() > KEEP_EXCHANGES
        {
            let older = self.conversation.exchanges() - KEEP_EXCHANGES;
            let ask = self.conversation.summary_ask(older);
            self.summary_failed_at = None;
            self.summarising = Some(Summarising {
                older,
                call: Call::start(&self.model, ask),
            });
        }
    }
}

/// Whether a step's failure is the service refusing the request itself (`status 4xx`), not a
/// failure on the way: a timeout (408) or too many requests (429) is the way, not the request.
pub fn refused(why: &str) -> bool {
    let code: String = why
        .strip_prefix("status ")
        .unwrap_or("")
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    code.len() == 3 && code.starts_with('4') && code != "408" && code != "429"
}

/// A talk names the line it answers (contract 0.33, `StepAction::answers`), so `pai-choice`
/// says it only once `pai-call` took that line as for the lamp. The model may name it in the
/// talk's args (`{"answers": "line-9"}`), and it must be a line this moment told. With none
/// named, a talk answers the line that started its step, or else the newest line this moment
/// told, so a reply in a clock step after a line is held to `pai-call` too. Only a talk in a
/// moment that told no line is the lamp's own, answering nobody.
fn answered(
    mut record: record::Record,
    told: &[String],
    cause: Cause,
    cause_id: &Option<String>,
) -> Result<record::Record, Refused> {
    let started_by_a_line = match (cause, cause_id) {
        (Cause::Change, Some(id)) if told.contains(id) => Some(id.clone()),
        _ => told.last().cloned(),
    };
    for action in &mut record.actions {
        if action.kind != record::Kind::Talk {
            continue;
        }
        match action.args.remove("answers") {
            Some(Value::String(line)) if told.contains(&line) => action.answers = Some(line),
            Some(_) => return Err(Refused("a talk answering a line the moment didn't tell")),
            None => action.answers = started_by_a_line.clone(),
        }
    }
    Ok(record)
}

/// The picture of now, compact, from `world/state`'s JSON: the fields that say who is here and
/// what is going on, the rest left out.
pub fn picture(world: &Value) -> String {
    let mut picture = serde_json::Map::new();
    for field in [
        "people_in_view",
        "known_in_view",
        "facing_lamp",
        "someone_talking",
        "talking_to",
        "conversation_open",
        "room",
        "people",
        "here",
        "turn",
        "focus",
        "touch",
        "air",
    ] {
        if let Some(value) = world.get(field)
            && !value.is_null()
        {
            picture.insert(field.to_owned(), value.clone());
        }
    }
    if let Some(mood) = world.get("self").and_then(|lamp| lamp.get("mood")) {
        picture.insert("mood".to_owned(), mood.clone());
    }
    if let Some(doing) = world.get("self").and_then(|lamp| lamp.get("doing")) {
        picture.insert("doing".to_owned(), doing.clone());
    }
    // The needs (company, rest, curiosity), as the mood counts them (Mood's piece 21).
    if let Some(needs) = world.get("self").and_then(|lamp| lamp.get("needs")) {
        picture.insert("needs".to_owned(), needs.clone());
    }
    Value::Object(picture).to_string()
}
