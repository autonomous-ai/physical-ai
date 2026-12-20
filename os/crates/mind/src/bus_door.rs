//! The mind on the bus: what it reads (`world/state`, `memory/recall`), where its decisions go
//! (`mind/decision`), and its own ask, `mind/hear`.
//!
//! `mind/hear` is private: the ask carries the person's words and the reply the lamp's answer.
//! In this first version the reply comes once, when the answer has ended, with its clauses in
//! order. Streaming them back over the bus waits for the voice to move from its chat door to this
//! ask; until then the chat door ([`crate::http`]) is the one that streams.
use crate::{DECISION_TOPIC, Decision, Decisions, HEAR_SERVICE, HEAR_TYPE, Line};
use crate::{Mind, Senses, WORLD_TOPIC};
use pai_bus::service::{Client, Request, Server, Writer};
use pai_bus::{Bus, Publisher};
use serde_json::{Value, json};
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

/// The name the mind publishes and asks under.
pub const SOURCE: &str = "mind";
/// The voice, the one caller of `mind/hear` on a lamp.
pub const VOICE: Writer = Writer::new("pai-voice.service", "root");
/// Memory, the one server whose recall is taken.
pub const MEMORY: Writer = Writer::new("pai-memory.service", "pai-memory");
/// Who may ask `mind/hear`: the voice; off Linux (the simulator on a developer's machine) also
/// the developer's own processes, as no kernel names a caller there.
#[cfg(target_os = "linux")]
pub const CALLERS: &[Writer] = &[VOICE];
#[cfg(not(target_os = "linux"))]
pub const CALLERS: &[Writer] = &[VOICE, Writer::same_user()];
/// How long memory has to answer a recall, inside [`crate::RECALL_WITHIN`].
pub const RECALL_LIMIT: Duration = Duration::from_millis(350);
/// The most recalled entries the model is told, and their bytes of text.
pub const RECALL_ENTRIES: u64 = 6;
pub const RECALL_BYTES: u64 = 1_500;

/// Memory's recall kept ahead of the turn (`pai-memory`, #11841): whether one is ready.
pub const AHEAD_TOPIC: &str = "memory/ahead";
/// How long the kept recall is waited for: it is kept, so it answers at once.
pub const AHEAD_LIMIT: Duration = Duration::from_millis(150);

/// Whether `memory/ahead` says a recall is ready for a known person, and is in date.
pub fn ahead_ready(message: Option<&pai_bus::Message>) -> bool {
    message
        .filter(|message| !message.expired)
        .and_then(|message| message.json().ok())
        .is_some_and(|ahead| ahead["state"] == "ready" && ahead["known"] == true)
}

/// The kept `about_me` as lines for the model: who they are, then what was kept of them.
pub fn ahead_lines(reply: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    let summary = reply["summary"]["text"]
        .as_str()
        .or_else(|| reply["summary"].as_str());
    if let Some(summary) = summary.filter(|text| !text.trim().is_empty()) {
        lines.push(format!("who they are: {summary}"));
    }
    for entry in reply["entries"].as_array().into_iter().flatten().take(12) {
        if let Some(text) = entry["text"]
            .as_str()
            .filter(|text| !text.trim().is_empty())
        {
            lines.push(format!("kept: {text}"));
        }
    }
    lines
}

/// The world view and memory, read on the bus.
pub struct BusSenses {
    bus: Bus,
    recall: Mutex<Option<Client>>,
    calls: AtomicU64,
}

impl BusSenses {
    pub fn new(bus: Bus) -> Self {
        Self {
            bus,
            recall: Mutex::new(None),
            calls: AtomicU64::new(0),
        }
    }

    fn client(&self) -> io::Result<Client> {
        #[cfg(target_os = "linux")]
        let client = Client::new_private_from(
            &self.bus,
            "memory/recall",
            "pai_msgs/Recall",
            SOURCE,
            &[MEMORY],
        );
        // Off Linux no reply's sender is named, and a named server's reply is never taken.
        #[cfg(not(target_os = "linux"))]
        let client = Client::new_private(&self.bus, "memory/recall", "pai_msgs/Recall", SOURCE);
        client
    }
}

/// A recall's entries as lines for the model, oldest first: an exchange's two sides, or a kept
/// thing.
pub fn recalled_lines(reply: &Value) -> Vec<String> {
    let Some(entries) = reply["entries"].as_array() else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| match entry["kind"].as_str() {
            Some("kept") => entry["text"].as_str().map(|text| format!("kept: {text}")),
            Some("exchange") => {
                let side = |name: &str| entry[name].as_str().filter(|text| !text.is_empty());
                match (side("heard"), side("said")) {
                    (None, None) => None,
                    (heard, said) => Some(format!(
                        "earlier, heard: {}; said: {}",
                        heard.unwrap_or("-"),
                        said.unwrap_or("-")
                    )),
                }
            }
            _ => None,
        })
        .collect()
}

impl Senses for BusSenses {
    fn world(&self) -> Option<Value> {
        let message = self.bus.latest(WORLD_TOPIC).ok()??;
        if message.expired {
            return None;
        }
        message.json().ok()
    }

    fn impulses(&self) -> Vec<pai_msgs::Impulse> {
        // The skills' and the lamp's own (pai-mood's), each a kept set of its writer's, in date.
        let now = pai_bus::monotonic_us();
        [pai_msgs::Impulses::TOPIC, "mood/impulses"]
            .into_iter()
            .filter_map(|topic| self.bus.latest(topic).ok().flatten())
            .filter(|message| !message.expired)
            .filter_map(|message| message.parse::<pai_msgs::Impulses>().ok())
            // Held to the contract's checks: an unchecked fact's free text never reaches the model.
            .filter(|set| set.check().is_ok())
            .flat_map(|set| set.impulses)
            .filter(|impulse| impulse.until_us > now)
            .collect()
    }

    fn recall(&self, words: &str) -> Vec<String> {
        let Ok(mut held) = self.recall.lock() else {
            return Vec::new();
        };
        if held.is_none() {
            *held = self.client().ok();
        }
        let Some(client) = held.as_mut() else {
            return Vec::new();
        };
        let _ = self.calls.fetch_add(1, Ordering::SeqCst);
        let mut lines = Vec::new();
        // What memory recalled ahead of the turn, for the known person speaking (contract 0.5):
        // taken at once, with no search on the answer's path, when it says it is ready.
        if ahead_ready(self.bus.latest(AHEAD_TOPIC).ok().flatten().as_ref()) {
            let ask = json!({"op": "recall", "ahead": true});
            if let Ok(reply) = client.call(&crate::new_id("recall"), &ask, AHEAD_LIMIT) {
                lines.extend(ahead_lines(&reply));
            }
        }
        let ask = json!({
            "op": "recall",
            "query": words,
            "limit": RECALL_ENTRIES,
            "max_bytes": RECALL_BYTES,
        });
        // Refused, away or late: answered without it.
        if let Ok(reply) = client.call(&crate::new_id("recall"), &ask, RECALL_LIMIT) {
            for line in recalled_lines(&reply) {
                if !lines.contains(&line) {
                    lines.push(line);
                }
            }
        }
        lines
    }
}

/// A decision as the contract's `pai_msgs::MindDecision`.
pub fn contract(decision: &Decision) -> Result<pai_msgs::MindDecision, String> {
    use pai_msgs::{Actor, MindAct, MindCause, MindDecision};
    let cause = match decision.cause.as_str() {
        "line" => MindCause::Line,
        "moment" => MindCause::Moment,
        "repair" => MindCause::Repair,
        other => return Err(format!("cause {other}")),
    };
    let acts = decision
        .acts
        .iter()
        .map(|act| {
            let actor = match act.actor.as_str() {
                "voice" => Actor::Voice,
                "body" => Actor::Body,
                "light" => Actor::Light,
                "actions" => Actor::Actions,
                "skills" => Actor::Skills,
                "tasks" => Actor::Tasks,
                other => return Err(format!("actor {other}")),
            };
            Ok(MindAct {
                actor,
                verb: act.verb.clone(),
                setting: act.setting.clone().map(Into::into),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(MindDecision {
        id: decision.id.clone(),
        cause,
        cause_id: decision.cause_id.clone(),
        acts,
        said: decision.said,
        quiet: decision.quiet.clone(),
    })
}

/// `mind/decision` on the bus.
pub struct BusDecisions {
    publisher: Mutex<Publisher>,
}

impl BusDecisions {
    pub fn new(bus: &Bus) -> io::Result<Self> {
        let declaration = pai_msgs::MindDecision::declaration();
        let publisher = bus.publisher_declared(DECISION_TOPIC, &declaration, SOURCE)?;
        Ok(Self {
            publisher: Mutex::new(publisher),
        })
    }
}

impl Decisions for BusDecisions {
    fn publish(&self, decision: &Decision) {
        // Held to the contract's own type and checks before it goes out.
        let checked = contract(decision).and_then(|said| {
            said.check().map_err(|error| error.to_string())?;
            Ok(said)
        });
        match checked {
            Ok(said) => {
                if let Ok(mut publisher) = self.publisher.lock() {
                    let _ = publisher.publish_json(pai_bus::monotonic_us(), &said);
                }
            }
            Err(why) => eprintln!("pai-mind: decision {} not published: {why}", decision.id),
        }
        eprintln!(
            "pai-mind: decision {} for {}: said {}, quiet {}",
            decision.id,
            decision.cause_id,
            decision.said,
            decision.quiet.as_deref().unwrap_or("-")
        );
    }
}

/// Serves `mind/hear` until `stop` is set or the bus fails: each ask is answered by the same
/// handler as the chat door, on `runtime`, and replied to when its answer has ended. Blocking:
/// run it on a thread of its own.
pub fn serve_hear(
    bus: &Bus,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> io::Result<()> {
    let mut server = Server::bind_private(bus, HEAR_SERVICE, HEAR_TYPE, SOURCE, CALLERS)?;
    let (done_tx, done_rx) = std::sync::mpsc::channel::<(Request, Result<Value, String>)>();
    while !stop.load(Ordering::SeqCst) {
        while let Ok((request, outcome)) = done_rx.try_recv() {
            // A caller gone before its answer is its own loss: the door, and the chat door
            // beside it, go on.
            if let Err(error) = server.reply(request, outcome) {
                eprintln!(
                    "pai-mind: mind/hear: an answer not delivered: {}",
                    error.kind()
                );
            }
        }
        let request = match server.recv(Duration::from_millis(20)) {
            Ok(request) => request,
            Err(error) => {
                eprintln!("pai-mind: mind/hear: a request not read: {}", error.kind());
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        let Some(request) = request else {
            continue;
        };
        let asked = serde_json::from_value::<pai_msgs::MindHearRequest>(request.body.clone());
        let line = match asked {
            Ok(asked) if asked.check().is_ok() => Line::from(asked),
            _ => {
                if let Err(error) = server.reply(request, Err("bad_request".into())) {
                    eprintln!(
                        "pai-mind: mind/hear: a refusal not delivered: {}",
                        error.kind()
                    );
                }
                continue;
            }
        };
        let mind = mind.clone();
        let done = done_tx.clone();
        runtime.spawn(async move {
            let (tx, mut rx) = mpsc::channel::<String>(16);
            // The handler sends the model's text as it comes; this door replies with clauses.
            let gather = async move {
                let mut cutter = crate::clauses::Clauses::default();
                let mut clauses = Vec::new();
                while let Some(piece) = rx.recv().await {
                    clauses.extend(cutter.push(piece.as_str()));
                }
                clauses.extend(cutter.finish());
                clauses
            };
            let (heard, clauses) = tokio::join!(mind.hear(line, tx), gather);
            let reply = json!({
                "accepted": true,
                "clauses": clauses,
                "decision": heard.decision.id,
                "said": heard.decision.said,
                "ended": heard.ended,
            });
            let _ = done.send((request, Ok(reply)));
        });
    }
    Ok(())
}
