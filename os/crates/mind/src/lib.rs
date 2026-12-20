//! Brain v3's mind, first version (`docs/brain-v3.md`, piece 6; `docs/brain-v3-contract.md`).
//!
//! One handler, [`Mind::hear`], serves two doors: the voice's existing hand-over, a loopback
//! chat-completions endpoint ([`http`], `docs/second-voice.md` "Local agent as the mind"), and the
//! bus ask `mind/hear` ([`bus_door`]). For each line it reads the kept `world/state`, asks
//! `memory/recall`, calls the fast model once ([`model`]), sends the answer out clause by clause
//! and publishes `mind/decision`.
//!
//! The contract's mind types are not in `pai_msgs` yet, so [`Line`] and [`Decision`] are defined here,
//! with the contract's names and shapes, until they are.
pub mod bus_door;
pub mod clauses;
pub mod http;
pub mod model;

use clauses::Clauses;
use model::{Model, Piece};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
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

/// Why the person's line opened a turn (`hearing/line`'s `called`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Called {
    pub open: bool,
    #[serde(default)]
    pub why: Option<String>,
}

/// `mind/hear`'s ask, as the contract shapes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// The line's id, carried to its decision.
    pub line: String,
    /// The person's words: only on this ask, never on a topic or in a log.
    pub words: String,
    #[serde(default)]
    pub who: Option<String>,
    #[serde(default)]
    pub called: Called,
    #[serde(default)]
    pub start_us: u64,
}

/// One act the mind asked of an actor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Act {
    pub actor: String,
    pub verb: String,
    pub setting: Value,
}

/// `mind/decision`: names and closed settings, never words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub id: String,
    /// `line`, `moment` or `repair`; this version decides lines only.
    pub cause: String,
    pub cause_id: String,
    /// Empty in this version: the model is called once, with no tools.
    pub acts: Vec<Act>,
    /// At least one clause went out.
    pub said: bool,
    /// Why it said nothing, or stopped: one of [`quiet`]'s codes.
    pub quiet: Option<String>,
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
}

/// What the mind reads of the lamp. Blocking: the mind calls it off its answer's task.
pub trait Senses: Send + Sync + 'static {
    /// The kept world view, if one is there and in date.
    fn world(&self) -> Option<Value>;
    /// What memory recalls for these words, one line each for the model; empty when memory is
    /// away or refuses.
    fn recall(&self, words: &str) -> Vec<String>;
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
    /// The newest line's turn: an older answer still running stops at its next piece.
    newest: AtomicU64,
    /// Decisions made, for their ids.
    made: AtomicU64,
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
    ) -> Arc<Self> {
        Arc::new(Self {
            model,
            senses,
            decisions,
            newest: AtomicU64::new(0),
            made: AtomicU64::new(0),
        })
    }

    /// One line: the moment and memory read, the model asked once, each clause sent to `out` as
    /// soon as it is whole, and the decision published and returned. A newer line, from either
    /// door, stops this one at its next piece; a closed `out` stops it too.
    pub async fn hear(&self, line: Line, out: mpsc::Sender<String>) -> Decision {
        let turn = self.newest.fetch_add(1, Ordering::SeqCst) + 1;
        let (said, quiet) = if line.words.trim().is_empty() {
            (false, Some(quiet::NO_WORDS))
        } else {
            self.answer(turn, &line.words, &out).await
        };
        let decision = Decision {
            id: format!("d-{}", self.made.fetch_add(1, Ordering::SeqCst) + 1),
            cause: "line".to_owned(),
            cause_id: line.line,
            acts: Vec::new(),
            said,
            quiet: quiet.map(str::to_owned),
        };
        self.decisions.publish(&decision);
        decision
    }

    async fn answer(
        &self,
        turn: u64,
        words: &str,
        out: &mpsc::Sender<String>,
    ) -> (bool, Option<&'static str>) {
        let (world, recalled) = tokio::join!(self.world(), self.recall(words));
        let system = prompt(world.as_ref(), &recalled);
        let mut pieces = self.model.ask(system, words.to_owned());
        let mut clauses = Clauses::default();
        let mut said = false;
        loop {
            let piece = pieces.recv().await;
            if self.newest.load(Ordering::SeqCst) != turn {
                return (said, Some(quiet::SUPERSEDED));
            }
            let (ready, end) = match piece {
                Some(Piece::Text(text)) => (clauses.push(&text), None),
                Some(Piece::Done) => {
                    let rest = clauses.finish().into_iter().collect();
                    (rest, Some(None))
                }
                Some(Piece::Failed(_)) | None => (Vec::new(), Some(Some(quiet::MODEL_FAILED))),
            };
            for clause in ready {
                if out.send(clause).await.is_err() {
                    return (said, Some(quiet::CUT));
                }
                said = true;
            }
            match end {
                None => {}
                Some(None) if !said => return (false, Some(quiet::MODEL_EMPTY)),
                Some(quiet) => return (said, quiet),
            }
        }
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

#[cfg(test)]
mod tests;
