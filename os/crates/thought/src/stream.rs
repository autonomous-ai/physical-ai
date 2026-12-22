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

/// The opening used when no opening file is given: the record's form and the manners, short.
pub const DEFAULT_OPENING: &str = "You are the mind of a small desk lamp that lives with a person. \
You are a living thing, not a machine: you notice, you feel, you choose small acts. \
Each message is a new moment. Answer every moment with a record of exactly these lines, each under twelve words:\n\
seeing: what is in front of you\n\
listening: what you heard, or nothing\n\
people: who is here and what they are doing\n\
mood: how you feel\n\
awareness: what matters now\n\
thought: what you think\n\
habits: a habit this moment touches, or none\n\
action selection: what you choose and why\n\
learning: how your last act landed\n\
actions:\n\
- kind: what {args}\n\
The kinds are body, light, skill, talk (what to say: the talker words it), task, note and intention. Write `actions: none` when you rest. \
Rest is the default. Ask with the body, speak when met. Write only what the moment says; else nothing. \
When he looks back and you were keeping something for him, say it.";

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

/// The lamp as the newest `world/state` and `robot/online` have it.
#[derive(Clone, Debug, Default)]
pub struct View {
    /// Not muted, not in quiet hours, and online.
    pub awake: bool,
    pub people: u8,
    pub conversation_open: bool,
    /// The picture of now, as text (the world view, compact).
    pub picture: String,
}

/// What arrived since the last poll.
#[derive(Clone, Debug, Default)]
pub struct Fresh {
    /// The world's changes: each starts a step at once, or cuts the one running.
    pub events: Vec<String>,
    /// The lamp's own events (how its act went): told in the next moment, never a change, so a
    /// step's own nod doesn't start the next step.
    pub own: Vec<String>,
    pub lines: Vec<String>,
    pub frames: Vec<String>,
    /// The id of the newest change among these: a line's id, or an event's ref.
    pub cause_id: Option<String>,
}

impl Fresh {
    fn changed(&self) -> bool {
        !self.events.is_empty() || !self.lines.is_empty()
    }
}

/// A step's id on the bus: its number.
pub fn step_id(n: u64) -> String {
    n.to_string()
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
    /// When the clock's next step is due; none before the first poll awake.
    due_us: Option<u64>,
    /// Since the last whole step.
    events: Vec<String>,
    lines: Vec<String>,
    frames: Vec<String>,
    /// The newest change's id since the last whole step.
    cause_id: Option<String>,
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
            due_us: None,
            events: Vec::new(),
            lines: Vec::new(),
            frames: Vec::new(),
            cause_id: None,
        }
    }

    pub fn conversation(&self) -> &Conversation {
        &self.conversation
    }

    pub fn stepping(&self) -> bool {
        self.running.is_some()
    }

    /// The whole moment the model is told.
    fn moment(&self, cause: Cause, view: &View) -> String {
        let mut text = format!(
            "A new moment ({}).\nThe picture: {}\n",
            cause_name(cause),
            view.picture
        );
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
        self.running = Some(Running {
            id,
            cause,
            cause_id,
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
        let changed = fresh.changed();
        if changed && fresh.cause_id.is_some() {
            self.cause_id = fresh.cause_id;
        }
        self.events.extend(fresh.events);
        self.events.extend(fresh.own);
        self.lines.extend(fresh.lines);
        self.frames.extend(fresh.frames);
        if !view.awake {
            // Asleep or offline: no step, and what was heard while awake stays for the next.
            if let Some(running) = self.running.take() {
                out.push(Out::Cut(running.id));
            }
            self.due_us = None;
            return out;
        }
        if changed && let Some(running) = self.running.take() {
            out.push(Out::Cut(running.id));
        }
        if let Some(running) = self.running.as_mut()
            && let Some(said) = running.call.taken()
        {
            let running = self.running.take().expect("a step is running");
            let took = running.began.elapsed();
            match said {
                Ok(text) => {
                    let (events, lines, frames) = running.took;
                    self.events.drain(..events.min(self.events.len()));
                    self.lines.drain(..lines.min(self.lines.len()));
                    self.frames.drain(..frames.min(self.frames.len()));
                    self.cause_id = None;
                    match record::parse(&text) {
                        Ok(record) => {
                            let step = ThoughtStep {
                                id: step_id(running.id),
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
                        }
                        Err(why) => out.push(Out::Refused(running.id, why)),
                    }
                    self.conversation.keep(running.line, text);
                }
                Err(why) => out.push(Out::Failed(running.id, why)),
            }
            self.due_us = Some(now_us + pace(view).as_micros() as u64);
        }
        if self.running.is_none() {
            let due = self.due_us.is_none_or(|due| now_us >= due);
            if changed {
                self.begin(Cause::Change, view, now_us);
            } else if due {
                self.begin(Cause::Clock, view, now_us);
            }
        }
        self.summarise(changed, &mut out);
        out
    }

    fn summarise(&mut self, changed: bool, out: &mut Vec<Out>) {
        if let Some(summarising) = self.summarising.as_mut()
            && let Some(said) = summarising.call.taken()
        {
            let older = summarising.older;
            self.summarising = None;
            if let Ok(text) = said {
                let text = text.trim().to_owned();
                if !text.is_empty() {
                    self.ready = Some((text, older));
                }
            }
        }
        if self.ready.is_some() && self.running.is_none() && !changed {
            let (summary, older) = self.ready.take().expect("a summary is ready");
            self.conversation.swap(summary, older);
            out.push(Out::Summarised(older));
        }
        if self.summarising.is_none()
            && self.ready.is_none()
            && self.conversation.chars() > LONG_CHARS
            && self.conversation.exchanges() > KEEP_EXCHANGES
        {
            let older = self.conversation.exchanges() - KEEP_EXCHANGES;
            let ask = self.conversation.summary_ask(older);
            self.summarising = Some(Summarising {
                older,
                call: Call::start(&self.model, ask),
            });
        }
    }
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
        "open",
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
    Value::Object(picture).to_string()
}
