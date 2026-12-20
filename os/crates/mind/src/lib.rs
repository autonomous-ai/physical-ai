//! Brain v3's mind, first version (`docs/brain-v3.md`, piece 6; `docs/brain-v3-contract.md`).
//!
//! One handler, [`Mind::hear`], serves two doors: the voice's existing hand-over, a loopback
//! chat-completions endpoint ([`http`], `docs/second-voice.md` "Local agent as the mind"), and the
//! bus ask `mind/hear` ([`bus_door`]). For each line it reads the kept `world/state`, asks
//! `memory/recall`, calls the fast model once ([`model`]), sends the answer out clause by clause
//! and publishes `mind/decision`. Long work for the lamp's agent goes to `pai-tasks` ([`tasks`]):
//! prepared on the model's call, started only on the same person's later yes (R12).
//!
//! The contract's mind types are not in `pai_msgs` yet, so [`Line`] and [`Decision`] are defined here,
//! with the contract's names and shapes, until they are.
pub mod acts;
pub mod bus_door;
pub mod caller;
pub mod clauses;
pub mod http;
pub mod model;
pub mod moment;
pub mod rules;
pub mod tasks;

use acts::Actors;
use model::{Ask, Call, Model, Piece};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tasks::{Offer, Prepared, TaskAsk, Tasks};
use tokio::sync::mpsc;

/// The topic each line's decision goes on.
pub const DECISION_TOPIC: &str = "mind/decision";
/// Its message type, as the contract names it.
pub const DECISION_TYPE: &str = "pai_msgs/MindDecision";
/// The bus ask the voice will hand a line over by.
pub const HEAR_SERVICE: &str = "mind/hear";
/// Its type stem.
pub const HEAR_TYPE: &str = "pai_msgs/MindHear";
/// The kept world view.
pub const WORLD_TOPIC: &str = "world/state";
/// The model's name on the chat door, as the voice asks for it.
pub const MODEL_NAME: &str = "lamp-mind";

/// How long a line waits for memory before it is answered without it: memory is asked on the
/// answer's path, and the answer's first word is due at about two seconds (decision 7).
pub const RECALL_WITHIN: Duration = Duration::from_millis(400);
/// The most of the world view, in bytes of JSON, the model is told.
pub const MOST_WORLD_BYTES: usize = 3_000;

/// A line as the handler takes it, from either door: from `mind/hear`'s ask
/// (`pai_msgs::MindHearRequest`), or the chat door's one user message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The line's id, carried to its decision.
    pub line: String,
    /// The person's words: only on this ask, never on a topic or in a log.
    pub words: String,
    /// The person's slot in the world view, when the voice knows it.
    pub who: Option<pai_msgs::PersonSlot>,
    pub start_us: u64,
}

impl From<pai_msgs::MindHearRequest> for Line {
    fn from(asked: pai_msgs::MindHearRequest) -> Self {
        Self {
            line: asked.line,
            words: asked.words,
            who: asked.who,
            start_us: asked.start_us,
        }
    }
}

/// This process's start, as a tag every id it makes carries (contract 0.2): a bus server answers
/// a repeated call id from what it kept, so an id made again after a restart would be answered
/// with the old act's reply and never done. The wall clock's milliseconds and the pid, in hex.
pub fn start_tag() -> &'static str {
    static TAG: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TAG.get_or_init(|| {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        format!("{ms:x}.{:x}", std::process::id())
    })
}

/// A new id: `<kind>-<start tag>-<n>`, never made twice in this process or after a restart.
pub fn new_id(kind: &str) -> String {
    static MADE: AtomicU64 = AtomicU64::new(0);
    format!(
        "{kind}-{}-{}",
        start_tag(),
        MADE.fetch_add(1, Ordering::SeqCst) + 1
    )
}

/// One act the mind asked of an actor: the actor, the verb, and a closed setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act {
    pub actor: String,
    pub verb: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
}

impl Act {
    pub fn new(actor: &str, verb: &str, setting: Option<String>) -> Self {
        Self {
            actor: actor.to_owned(),
            verb: verb.to_owned(),
            setting,
        }
    }
}

/// `mind/decision`: names and closed settings, never words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub id: String,
    /// `line`, `moment` or `repair`; this version decides lines only.
    pub cause: String,
    pub cause_id: String,
    /// Every act asked, in order.
    pub acts: Vec<Act>,
    /// At least one clause went out.
    pub said: bool,
    /// Why it said nothing: one of [`quiet`]'s codes, never with `said` (the contract).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet: Option<String>,
}

/// What one line came to: its decision, and how the answer ended ([`ended`]), which the doors
/// read to end a whole answer as whole and a cut one as cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    pub decision: Decision,
    pub ended: &'static str,
}

/// How an answer ended: whole, or one of [`quiet`]'s codes.
pub mod ended {
    pub const WHOLE: &str = "whole";
}

/// Short codes for [`Decision::quiet`].
pub mod quiet {
    /// The line had no words.
    pub const NO_WORDS: &str = "no_words";
    /// The model failed, timed out or its stream was cut.
    pub const MODEL_FAILED: &str = "model_failed";
    /// The model answered with nothing to say.
    pub const MODEL_EMPTY: &str = "model_empty";
    /// The caller stopped reading the answer.
    pub const CUT: &str = "cut";
    /// A newer line came before this answer ended.
    pub const SUPERSEDED: &str = "superseded";
    /// It acted, and had nothing to say about it.
    pub const ACTED: &str = "acted";
}

/// What the mind reads of the lamp. Blocking: the mind calls it off its answer's task.
pub trait Senses: Send + Sync + 'static {
    /// The kept world view, if one is there and in date.
    fn world(&self) -> Option<Value>;
    /// What memory recalls for these words, one line each for the model; empty when memory is
    /// away or refuses.
    fn recall(&self, words: &str) -> Vec<String>;
    /// The impulses standing now (`skills/impulses` and `mood/impulses`, kept): none by default.
    fn impulses(&self) -> Vec<pai_msgs::Impulse> {
        Vec::new()
    }
}

/// Where decisions go: `mind/decision` on the bus, or a test's list.
pub trait Decisions: Send + Sync + 'static {
    fn publish(&self, decision: &Decision);
}

/// The mind: one handler for every door.
pub struct Mind {
    model: Arc<dyn Model>,
    senses: Arc<dyn Senses>,
    decisions: Arc<dyn Decisions>,
    actors: Arc<dyn Actors>,
    /// Where long work goes; none, and the model is offered no task function.
    tasks: Option<Arc<dyn Tasks>>,
    /// The work prepared last, until it is started, declined, lapses or another is prepared.
    offer: std::sync::Mutex<Option<Offer>>,
    /// Bumped, under the offer's lock, by every task start and every plain no, whether or not an
    /// offer was in the slot: a confirm whose run proved nothing ran puts its offer back only if
    /// no line revoked it meanwhile.
    revoked: AtomicU64,
    /// The newest line's turn: an older answer still running stops at its next piece.
    newest: AtomicU64,
    /// The newest moment: an older one still running says nothing more.
    moments: AtomicU64,
}

/// How the lamp is asked to speak. Short and plain: the voice says every word of it.
pub const PERSONA: &str = "You are the lamp: a small robot desk lamp on someone's desk, with a \
head that moves, a ring of light and a voice. You answer what was just said to you, out loud. \
Speak in one to three short sentences of plain spoken words: no lists, markup, emoji or stage \
directions. If you do not know, say so briefly. Never make up a live figure such as a price, a \
score or the weather. Use the moment below to answer about yourself and the room truthfully.";

/// The system message for one line: the persona, the moment and what memory recalled.
pub fn prompt(world: Option<&Value>, recalled: &[String]) -> String {
    let mut text = String::from(PERSONA);
    match world {
        Some(world) => {
            let mut json = world.to_string();
            if json.len() > MOST_WORLD_BYTES {
                let mut end = MOST_WORLD_BYTES;
                while !json.is_char_boundary(end) {
                    end -= 1;
                }
                json.truncate(end);
                json.push_str(" (cut)");
            }
            text.push_str(
                "\n\nThe moment, from the lamp's own senses and body (the world view, counts and \
                 states only):\n",
            );
            text.push_str(&json);
        }
        None => text.push_str("\n\nThe lamp's world view is not available now."),
    }
    if !recalled.is_empty() {
        text.push_str("\n\nWhat memory holds that may bear on this line, oldest first:");
        for line in recalled {
            text.push_str("\n- ");
            text.push_str(line);
        }
    }
    text
}

impl Mind {
    pub fn new(
        model: Arc<dyn Model>,
        senses: Arc<dyn Senses>,
        decisions: Arc<dyn Decisions>,
        actors: Arc<dyn Actors>,
    ) -> Arc<Self> {
        Self::build(model, senses, decisions, actors, None)
    }

    /// [`Self::new`], with long work going to `tasks`.
    pub fn with_tasks(
        model: Arc<dyn Model>,
        senses: Arc<dyn Senses>,
        decisions: Arc<dyn Decisions>,
        actors: Arc<dyn Actors>,
        tasks: Arc<dyn Tasks>,
    ) -> Arc<Self> {
        Self::build(model, senses, decisions, actors, Some(tasks))
    }

    fn build(
        model: Arc<dyn Model>,
        senses: Arc<dyn Senses>,
        decisions: Arc<dyn Decisions>,
        actors: Arc<dyn Actors>,
        tasks: Option<Arc<dyn Tasks>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            model,
            senses,
            decisions,
            actors,
            tasks,
            offer: std::sync::Mutex::new(None),
            revoked: AtomicU64::new(0),
            newest: AtomicU64::new(0),
            moments: AtomicU64::new(0),
        })
    }

    /// One line: the moment and memory read, the model asked with the acts it may ask, each
    /// clause sent to `out` as soon as it is whole, each act asked of its actor, the model asked
    /// once more to word what the acts came to, and the decision published and returned. A newer
    /// line, from either door, stops this one at its next piece; a closed `out` stops it too.
    pub async fn hear(&self, line: Line, out: mpsc::Sender<String>) -> Heard {
        let turn = self.newest.fetch_add(1, Ordering::SeqCst) + 1;
        let id = new_id("d");
        let asked = std::time::Instant::now();
        let mut answer = Answer {
            out,
            said: false,
            acts: Vec::new(),
            spaced: true,
            after_acts: false,
            id: id.clone(),
            cause_id: line.line.clone(),
            told_acts: None,
            first: None,
            started: asked,
            fresh: None,
        };
        let ended = if line.words.trim().is_empty() {
            quiet::NO_WORDS
        } else {
            self.answer(turn, &id, &line, &mut answer).await
        };
        // Timing and how it ended, for the journal: never the words.
        eprintln!(
            "pai-mind: line {}: {ended}; first words {}, the end {} ms after it came; {} acts",
            line.line,
            answer.first.map_or("none".to_owned(), |first| format!(
                "{} ms",
                first.as_millis()
            )),
            asked.elapsed().as_millis(),
            answer.acts.len()
        );
        // Work offered in this answer waits for a yes only if the answer ended whole and said
        // something, as the voice's `may_confirm` takes a heard line: a read-back cut,
        // superseded or never said asked nothing.
        if let Some(fresh) = answer.fresh.take() {
            if ended == ended::WHOLE && answer.said {
                self.keep(fresh);
            } else {
                self.cancel_aside(fresh.prepared);
            }
        }
        let quiet = match ended {
            _ if answer.said => None,
            ended::WHOLE if answer.acts.is_empty() => Some(quiet::MODEL_EMPTY),
            ended::WHOLE => Some(quiet::ACTED),
            code => Some(code),
        };
        let decision = Decision {
            id,
            cause: "line".to_owned(),
            cause_id: line.line,
            acts: answer.acts,
            said: answer.said,
            quiet: quiet.map(str::to_owned),
        };
        // Said once its first words went: again, whole, only if it acted after them.
        if answer.told_acts != Some(decision.acts.len()) {
            self.decisions.publish(&decision);
        }
        Heard { decision, ended }
    }

    async fn answer(&self, turn: u64, id: &str, line: &Line, answer: &mut Answer) -> &'static str {
        let (world, recalled, offered) =
            tokio::join!(self.world(), self.recall(&line.words), self.settings());
        // Only the lamp's own settings reach the model, and only they may be asked (R11, R12).
        let settings = rules::settings(&offered);
        let mut system = prompt(world.as_ref(), &recalled);
        let mut tools = acts::tools(&settings);
        if let Some(tasks) = &self.tasks {
            let waiting = if self.declined(line, answer) {
                system.push_str("\n\n");
                system.push_str(tasks::DECLINED_NOTE);
                false
            } else if self.waiting(line) {
                system.push_str("\n\n");
                system.push_str(&tasks::pending_note(&tasks.target()));
                true
            } else {
                false
            };
            tools.extend(tasks::tools(waiting));
        }
        let mut ask = Ask::line(&system, &line.words, tools);
        // The first round may ask acts; the second only words what they came to.
        for round in 0..2 {
            let calls = match self.round(turn, ask.clone(), answer).await {
                Ok(calls) => calls,
                Err(code) => return code,
            };
            if calls.is_empty() || round == 1 {
                break;
            }
            let calls: Vec<Call> = calls.into_iter().take(acts::MOST_ACTS).collect();
            let results = self.act(turn, id, line, &settings, &calls, answer).await;
            answer.after_acts = true;
            if self.newest.load(Ordering::SeqCst) != turn {
                return quiet::SUPERSEDED;
            }
            if answer.out.is_closed() {
                return quiet::CUT;
            }
            ask.messages.push(serde_json::json!({
                "role": "assistant",
                "content": Value::Null,
                "tool_calls": calls.iter().map(|call| serde_json::json!({
                    "id": call.id, "type": "function",
                    "function": {"name": call.name, "arguments": call.args.to_string()},
                })).collect::<Vec<_>>(),
            }));
            for (call, result) in calls.iter().zip(results) {
                ask.messages.push(serde_json::json!({
                    "role": "tool", "tool_call_id": call.id, "content": result.to_string(),
                }));
            }
            ask.tools.clear();
        }
        ended::WHOLE
    }

    /// One round with the model: its text sent on as it comes (the voice cuts its own pieces, so
    /// its first sound waits for a few words, not a clause), and the calls it asked.
    async fn round(
        &self,
        turn: u64,
        ask: Ask,
        answer: &mut Answer,
    ) -> Result<Vec<Call>, &'static str> {
        let mut pieces = self.model.ask(ask);
        let mut calls = Vec::new();
        loop {
            let piece = pieces.recv().await;
            if self.newest.load(Ordering::SeqCst) != turn {
                return Err(quiet::SUPERSEDED);
            }
            match piece {
                Some(Piece::Text(text)) => {
                    if !self.send(answer, text).await {
                        return Err(quiet::CUT);
                    }
                }
                Some(Piece::Calls(asked)) => calls.extend(asked),
                Some(Piece::Done) => return Ok(calls),
                Some(Piece::Failed(why)) => {
                    // The reason is a short code of the client's (a status, `transport`,
                    // `stalled`), never the model's words.
                    eprintln!(
                        "pai-mind: line {}: the model failed: {why}",
                        answer.cause_id
                    );
                    return Err(quiet::MODEL_FAILED);
                }
                None => return Err(quiet::MODEL_FAILED),
            }
        }
    }

    /// One piece of text to the door. Before the first words, the decision is said: pai-world
    /// gives a reply to the decision said before it began (`world/src/outcome.rs`). Text after
    /// the acts that would run on from the words before them gets a space. False: the caller
    /// stopped reading.
    async fn send(&self, answer: &mut Answer, text: String) -> bool {
        if text.is_empty() {
            return true;
        }
        let visible = text.chars().any(|c| !c.is_whitespace());
        // Whitespace before the first words says nothing.
        if !visible && !answer.said {
            return true;
        }
        // Only the first words after the acts are spaced from those before them: a model streams
        // parts of words ("stand", "ing") and stops (",") with no space, and those stay as written.
        let after_acts = visible && std::mem::take(&mut answer.after_acts);
        let text = if after_acts && !answer.spaced && !text.starts_with(char::is_whitespace) {
            format!(" {text}")
        } else {
            text
        };
        if visible && !answer.said {
            answer.said = true;
            answer.told_acts = Some(answer.acts.len());
            self.decisions.publish(&Decision {
                id: answer.id.clone(),
                cause: "line".to_owned(),
                cause_id: answer.cause_id.clone(),
                acts: answer.acts.clone(),
                said: true,
                quiet: None,
            });
        }
        if answer.first.is_none() && visible {
            answer.first = Some(answer.asked_at());
        }
        answer.spaced = text.ends_with(char::is_whitespace);
        answer.out.send(text).await.is_ok()
    }

    /// Each call asked of its actor, in order, off the answer's task: what the model is told of
    /// each. Before each ask the rules are checked again (`rules`): once the answer is cut or a
    /// newer line has come, nothing more is asked, and an act whose scope the gate holds now is
    /// not asked. The holds are read afresh before each act (a local read of the newest world
    /// view), so a hold that began during the line's earlier acts (the lamp falling asleep, a
    /// hand on its head) holds the acts after it.
    async fn act(
        &self,
        turn: u64,
        id: &str,
        line: &Line,
        settings: &[Value],
        calls: &[Call],
        answer: &mut Answer,
    ) -> Vec<Value> {
        let cause = line.line.as_str();
        let mut results = Vec::new();
        for (at, call) in calls.iter().enumerate() {
            let not_asked = if answer.out.is_closed() {
                Some(rules::why::CUT)
            } else if self.newest.load(Ordering::SeqCst) != turn {
                Some(rules::why::SUPERSEDED)
            } else if rules::is_held(&call.name, &rules::held(self.world().await.as_ref())) {
                Some(rules::why::HELD)
            } else {
                None
            };
            if let Some(why) = not_asked {
                results.push(serde_json::json!({"ok": false, "why": why}));
                continue;
            }
            if let Some(tasks) = &self.tasks
                && matches!(call.name.as_str(), tasks::START_TASK | tasks::CONFIRM_TASK)
            {
                let ask = format!("{id}-a{}", at + 1);
                let (act, result) = self.task_call(tasks, call, ask, line, answer).await;
                answer.acts.extend(act);
                results.push(result);
                continue;
            }
            let actors = self.actors.clone();
            let (ask, cause, settings, call) = (
                format!("{id}-a{}", at + 1),
                cause.to_owned(),
                settings.to_vec(),
                call.clone(),
            );
            let done = tokio::task::spawn_blocking(move || {
                acts::act(actors.as_ref(), &settings, &call, &ask, &cause)
            })
            .await;
            match done {
                Ok((act, result)) => {
                    answer.acts.extend(act);
                    results.push(result);
                }
                Err(_) => results.push(serde_json::json!({"ok": false, "why": "failed"})),
            }
        }
        results
    }

    /// The person's plain no ([`tasks::plain_no`]) to the work waiting, on a line that could
    /// have said yes to it: dropped at once and cancelled in pai-tasks, as the voice's `declined`
    /// does, so a later yes starts nothing (R12, row 135). The model is told with
    /// [`tasks::DECLINED_NOTE`].
    fn declined(&self, line: &Line, answer: &mut Answer) -> bool {
        if !tasks::plain_no(&line.words) {
            return false;
        }
        let dropped = self.offer.lock().ok().and_then(|mut offer| {
            // A no revokes the offer even while a confirm has it out: bumped under the lock, so
            // a confirm's put-back sees it.
            self.revoked.fetch_add(1, Ordering::SeqCst);
            offer
                .as_ref()
                .is_some_and(|held| {
                    tasks::unconfirmable(held, &line.line, Duration::ZERO).is_none()
                })
                .then(|| offer.take())
                .flatten()
        });
        let Some(dropped) = dropped else {
            return false;
        };
        self.cancel_aside(dropped.prepared);
        answer
            .acts
            .push(Act::new("tasks", "cancel", Some("declined".to_owned())));
        true
    }

    /// Whether a yes on this line could start the prepared work waiting
    /// ([`tasks::unconfirmable`]), with time left for the model's answer
    /// ([`tasks::ANSWER_MARGIN`]): only then is the model told of it and offered
    /// [`tasks::CONFIRM_TASK`]. A lapsed offer is let go here, and its cancel put aside.
    fn waiting(&self, line: &Line) -> bool {
        let Ok(mut offer) = self.offer.lock() else {
            return false;
        };
        match offer.as_ref() {
            None => false,
            Some(held) if held.at.elapsed() <= tasks::CONFIRM_WITHIN => {
                tasks::unconfirmable(held, &line.line, tasks::ANSWER_MARGIN).is_none()
            }
            Some(_) => {
                if let Some(lapsed) = offer.take() {
                    self.cancel_aside(lapsed.prepared);
                }
                false
            }
        }
    }

    /// `fresh` kept as the offer waiting; one a line overlapping put there meanwhile is let go.
    fn keep(&self, fresh: Offer) {
        let replaced = match self.offer.lock() {
            Ok(mut offer) => offer.replace(fresh),
            Err(_) => Some(fresh),
        };
        if let Some(replaced) = replaced {
            self.cancel_aside(replaced.prepared);
        }
    }

    /// The cancel of prepared work on a thread of its own, as the voice's `cancel_aside`: a
    /// cancel refused or never answered never holds an answer.
    fn cancel_aside(&self, prepared: Prepared) {
        let Some(tasks) = self.tasks.clone() else {
            return;
        };
        let spawned = std::thread::Builder::new()
            .name("pai-mind-task-cancel".into())
            .spawn(move || tasks.cancel(&prepared));
        if spawned.is_err() {
            eprintln!("pai-mind: tasks: no thread to cancel prepared work; it lapses in pai-tasks");
        }
    }

    /// A task function the model called: its act for the decision (the answer's code as its
    /// setting) and what the model is told. [`tasks::START_TASK`] with its work is prepared by
    /// pai-tasks; any offer before it is let go first, whatever the prepare's answer, and the new
    /// one waits for a yes once this answer ends whole. [`tasks::CONFIRM_TASK`] takes the offer
    /// out, so no overlapping line can cancel it while it runs, only on a later line than the
    /// offer's, within [`tasks::CONFIRM_WITHIN`], with no check of who said it (R12, as the
    /// voice's `may_confirm` and contract 0.6's consent); otherwise nothing is asked. A run refused with a code that proves nothing ran
    /// ([`tasks::NOTHING_RAN`]) puts the offer back for the next yes, unless a start or a no
    /// revoked it meanwhile (then it is cancelled); any other end forgets it, never cancelled,
    /// since the work may run. Each ask carries its id, its cause (this line) and a claim at the
    /// person's priority, as the other acts' do.
    async fn task_call(
        &self,
        tasks: &Arc<dyn Tasks>,
        call: &Call,
        id: String,
        line: &Line,
        answer: &mut Answer,
    ) -> (Option<Act>, Value) {
        let (now, clock_id) = self.actors.clock();
        let ask = TaskAsk {
            id,
            cause: Some(line.line.clone()),
            claim: pai_msgs::Claim {
                source: "pai-mind".to_owned(),
                priority: pai_msgs::Priority::Person,
                clock_id,
                until_us: now.saturating_add(acts::CLAIM_US),
            },
        };
        let tasks = tasks.clone();
        let (verb, outcome) = if call.name == tasks::START_TASK {
            let Some(task) = call.args["task"]
                .as_str()
                .map(str::trim)
                .filter(|task| !task.is_empty())
                .map(str::to_owned)
            else {
                return (None, serde_json::json!({"ok": false, "why": "no_task"}));
            };
            let old = self.offer.lock().ok().and_then(|mut offer| {
                self.revoked.fetch_add(1, Ordering::SeqCst);
                offer.take()
            });
            for old in old.into_iter().chain(answer.fresh.take()) {
                self.cancel_aside(old.prepared);
            }
            let prepared = blocking(move || tasks.prepare(&ask, &task)).await;
            if let Ok(prepared) = &prepared {
                answer.fresh = Some(Offer {
                    line: line.line.clone(),
                    who: line.who,
                    prepared: prepared.clone(),
                    at: std::time::Instant::now(),
                });
            }
            ("prepare", prepared.map(drop))
        } else {
            let refused = |why: &str| {
                let act = Act::new("tasks", "run", Some(why.to_owned()));
                (Some(act), serde_json::json!({"ok": false, "why": why}))
            };
            if answer.fresh.is_some() {
                // Offered in this very answer: no yes has come yet.
                return refused(tasks::confirm_refused::SAME_LINE);
            }
            let mut generation = 0;
            let taken = self.offer.lock().ok().map(|mut offer| {
                // Read under the lock every revocation is bumped under.
                generation = self.revoked.load(Ordering::SeqCst);
                let why = match offer.as_ref() {
                    None => Some(tasks::confirm_refused::NO_OFFER),
                    Some(held) => tasks::unconfirmable(held, &line.line, Duration::ZERO),
                };
                match why {
                    None => offer.take().ok_or(tasks::confirm_refused::NO_OFFER),
                    Some(why) => Err(why),
                }
            });
            let offer = match taken.unwrap_or(Err(tasks::confirm_refused::NO_OFFER)) {
                Ok(offer) => offer,
                Err(why) => return refused(why),
            };
            let prepared = offer.prepared.clone();
            // Who offered and who said yes, by slot, for the record: consent checks neither
            // (contract 0.6).
            eprintln!(
                "pai-mind: tasks: line {}: a yes from slot {:?} starts the work offered by slot {:?}",
                line.line, line.who, offer.who
            );
            let ran = blocking(move || tasks.run(&ask, &prepared)).await;
            if let Err(code) = &ran
                && tasks::NOTHING_RAN.contains(&code.as_str())
            {
                let back = self.offer.lock().map(|mut held| {
                    let revoked = self.revoked.load(Ordering::SeqCst) != generation;
                    if held.is_none() && !revoked {
                        *held = Some(offer.clone());
                        true
                    } else {
                        false
                    }
                });
                if !back.unwrap_or(false) {
                    self.cancel_aside(offer.prepared);
                }
            }
            ("run", ran)
        };
        let code = outcome.as_ref().err().map(|code| tasks::short_code(code));
        let setting = code.clone().unwrap_or_else(|| "accepted".to_owned());
        let told = match code {
            None => serde_json::json!({"ok": true}),
            Some(why) => serde_json::json!({"ok": false, "why": why}),
        };
        (Some(Act::new("tasks", verb, Some(setting))), told)
    }

    async fn settings(&self) -> Vec<Value> {
        let actors = self.actors.clone();
        tokio::task::spawn_blocking(move || actors.settings())
            .await
            .unwrap_or_default()
    }

    async fn world(&self) -> Option<Value> {
        let senses = self.senses.clone();
        tokio::task::spawn_blocking(move || senses.world())
            .await
            .ok()
            .flatten()
    }

    async fn recall(&self, words: &str) -> Vec<String> {
        let senses = self.senses.clone();
        let words = words.to_owned();
        let asked = tokio::task::spawn_blocking(move || senses.recall(&words));
        match tokio::time::timeout(RECALL_WITHIN, asked).await {
            Ok(Ok(lines)) => lines,
            _ => Vec::new(),
        }
    }
}

/// One answer as it is made: where its clauses go, what is still to be cut, and what it did.
struct Answer {
    out: mpsc::Sender<String>,
    said: bool,
    acts: Vec<Act>,
    /// The text sent so far ends in whitespace, or none was sent.
    spaced: bool,
    /// The acts have run, and the next words are the first after them.
    after_acts: bool,
    id: String,
    cause_id: String,
    /// How many acts the decision held when it was said at the first words.
    told_acts: Option<usize>,
    /// How long after the line came its first words went.
    first: Option<std::time::Duration>,
    started: std::time::Instant,
    /// Work offered in this answer, kept as the offer once the answer ends whole.
    fresh: Option<Offer>,
}

/// A blocking ask of pai-tasks, off the answer's task.
async fn blocking<T: Send + 'static>(
    ask: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(ask)
        .await
        .unwrap_or_else(|_| Err("failed".to_owned()))
}

impl Answer {
    fn asked_at(&self) -> std::time::Duration {
        self.started.elapsed()
    }
}

#[cfg(test)]
mod tests;
