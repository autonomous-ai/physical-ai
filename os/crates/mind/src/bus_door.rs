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
/// Memory's word that what it knows of the line's speaker is kept, recalled
/// when the line opened (`docs/memory.md`, "Recall ahead of the turn").
pub const AHEAD_TOPIC: &str = "memory/ahead";
/// Each skill's brief as `pai-skills` answered it, with when.
type Briefs = std::collections::HashMap<String, (Option<String>, std::time::Instant)>;

/// `pai-skills`, the one server whose briefs are taken.
pub const SKILLS: Writer = Writer::new("pai-skills.service", "pai");
/// How long `pai-skills` has to give a brief: off the answer's path only by being kept.
pub const BRIEF_LIMIT: Duration = Duration::from_millis(300);
/// A skill's brief is kept this long: a skill's manifest changes rarely, and no topic says so.
pub const BRIEF_KEPT: Duration = Duration::from_secs(600);
/// The most bytes of a brief (contract 0.7).
pub const BRIEF_MOST: usize = 300;

/// A brief as `skills/brief` answered it: one line of at most [`BRIEF_MOST`] bytes, else none.
pub fn brief_of(reply: &Value) -> Option<String> {
    reply["brief"]
        .as_str()
        .map(str::trim)
        .filter(|brief| {
            !brief.is_empty() && brief.len() <= BRIEF_MOST && !brief.contains(['\n', '\r'])
        })
        .map(str::to_owned)
}

/// How long memory has to answer a recall, inside [`crate::RECALL_WITHIN`].
pub const RECALL_LIMIT: Duration = Duration::from_millis(350);
/// The most recalled entries the model is told, and their bytes of text.
pub const RECALL_ENTRIES: u64 = 6;
pub const RECALL_BYTES: u64 = 1_500;

/// The world view and memory, read on the bus.
pub struct BusSenses {
    /// The topics read (the world view, the impulses), on the mind's clock.
    bus: Bus,
    /// Memory's ask and the skills' brief, on the host's clock, as their servers judge a request's
    /// time on their own.
    asks: Bus,
    recall: Mutex<Option<Client>>,
    calls: AtomicU64,
    /// `skills/brief`'s client, and each skill's brief as it answered, with when.
    briefs: Mutex<(Option<Client>, Briefs)>,
}

impl BusSenses {
    /// Topics on `bus`, and asks on the same bus.
    pub fn new(bus: Bus) -> Self {
        Self::reading(bus.clone(), bus)
    }

    /// Topics on `bus` (on a scene, the scene's clock), and asks on `asks` (the host's clock):
    /// a request stamped on another boot's clock is dropped by its server unseen.
    pub fn reading(bus: Bus, asks: Bus) -> Self {
        Self {
            bus,
            asks,
            recall: Mutex::new(None),
            calls: AtomicU64::new(0),
            briefs: Mutex::new((None, std::collections::HashMap::new())),
        }
    }

    /// On the host's clock, as `recall`: `pai-skills` judges a request's time on its own.
    fn brief_client(&self) -> io::Result<Client> {
        #[cfg(target_os = "linux")]
        let client = Client::new_private_from(
            &self.asks,
            "skills/brief",
            "pai_msgs/SkillsBrief",
            SOURCE,
            &[SKILLS],
        );
        #[cfg(not(target_os = "linux"))]
        let client =
            Client::new_private(&self.asks, "skills/brief", "pai_msgs/SkillsBrief", SOURCE);
        client
    }

    fn client(&self) -> io::Result<Client> {
        #[cfg(target_os = "linux")]
        let client = Client::new_private_from(
            &self.asks,
            "memory/recall",
            "pai_msgs/Recall",
            SOURCE,
            &[MEMORY],
        );
        // Off Linux no reply's sender is named, and a named server's reply is never taken.
        #[cfg(not(target_os = "linux"))]
        let client = Client::new_private(&self.asks, "memory/recall", "pai_msgs/Recall", SOURCE);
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

/// Whether what memory recalled ahead of the line goes into the model's call. Off until memory
/// hands it over only for a line its person was seen saying, and asks the eyes again as it does:
/// until then the mind takes only the recall for the line's own words (`docs/mind.md`).
pub const AHEAD_IN_THE_CALL: bool = false;

/// The ask for what memory recalled ahead of this line: by the line's own id, never the newest
/// line's (`{"ahead": true}`), so a recall kept for another line is never this one's.
pub fn ahead_ask(line: &str) -> Value {
    json!({"op": "recall", "ahead": line})
}

/// What memory recalled ahead of the line (its `about_me` for the one
/// known at the lamp) as lines for the model: who they are, then each kept,
/// preference or profile line.
pub fn ahead_lines(reply: &Value) -> Vec<String> {
    let summary = reply["summary"]["text"]
        .as_str()
        .filter(|text| !text.is_empty())
        .map(|text| format!("about them: {text}"));
    let facts = reply["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["kind"] == "observation")
        .filter_map(|entry| entry["text"].as_str().map(|text| format!("known: {text}")));
    summary
        .into_iter()
        .chain(recalled_lines(reply))
        .chain(facts)
        .collect()
}

impl BusSenses {
    /// Whether memory says it holds a recall for the line now ending.
    pub(crate) fn ahead_ready(&self) -> bool {
        self.bus
            .latest(AHEAD_TOPIC)
            .ok()
            .flatten()
            .filter(|message| !message.expired)
            .and_then(|message| message.json().ok())
            .is_some_and(|ahead| ahead["state"] == "ready")
    }
}

impl Senses for BusSenses {
    fn time(&self) -> Option<String> {
        crate::time::told_now()
    }
    fn world(&self) -> Option<Value> {
        let message = self.bus.latest(WORLD_TOPIC).ok()??;
        if message.expired {
            return None;
        }
        message.json().ok()
    }

    fn impulses(&self) -> Vec<pai_msgs::Impulse> {
        // The skills' and the lamp's own (pai-mood's), each a kept set of its writer's, in date.
        let now = crate::clock::now_us();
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

    fn doing(&self) -> Option<(String, f32)> {
        let message = self.bus.latest(pai_msgs::WorldDoing::TOPIC).ok()??;
        if message.expired {
            return None;
        }
        let doing = message.parse::<pai_msgs::WorldDoing>().ok()?;
        (doing.check().is_ok() && doing.kind != pai_msgs::WorldDoing::NONE)
            .then_some((doing.kind, doing.sure))
    }

    fn brief(&self, skill: &str) -> Option<String> {
        let Ok(mut held) = self.briefs.lock() else {
            return None;
        };
        let (client, kept) = &mut *held;
        if let Some((brief, at)) = kept.get(skill)
            && at.elapsed() < BRIEF_KEPT
        {
            return brief.clone();
        }
        if client.is_none() {
            *client = self.brief_client().ok();
        }
        let asked = client.as_mut()?.call(
            &crate::new_id("brief"),
            &json!({"skill": skill}),
            BRIEF_LIMIT,
        );
        match asked {
            Ok(reply) => {
                let brief = brief_of(&reply);
                kept.insert(skill.to_owned(), (brief.clone(), std::time::Instant::now()));
                brief
            }
            // Not served, or late: none this time, and asked again next moment.
            Err(_) => None,
        }
    }

    fn recall(&self, line: &str, words: &str) -> Vec<String> {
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
        // What memory recalled when this line opened, taken at once: no search
        // on the answer's path, asked by the line's own id. Left out of the call
        // for now ([`AHEAD_IN_THE_CALL`]).
        let mut lines = Vec::new();
        if AHEAD_IN_THE_CALL
            && self.ahead_ready()
            && let Ok(reply) = client.call(&crate::new_id("ahead"), &ahead_ask(line), RECALL_LIMIT)
        {
            lines = ahead_lines(&reply);
        }
        let id = crate::new_id("recall");
        let ask = json!({
            "op": "recall",
            "query": words,
            "limit": RECALL_ENTRIES,
            "max_bytes": RECALL_BYTES,
        });
        // Refused, away or late: answered without it.
        lines.extend(
            client
                .call(&id, &ask, RECALL_LIMIT)
                .map(|reply| recalled_lines(&reply))
                .unwrap_or_default(),
        );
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
                setting: act.setting.clone(),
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
        let mut publisher = bus.publisher_declared(DECISION_TOPIC, &declaration, SOURCE)?;
        if crate::clock::other() {
            // Its stamps are that clock's, so a reader on it judges them by it.
            publisher.stamp_monotonic_clock();
        }
        Ok(Self {
            publisher: Mutex::new(publisher),
        })
    }

    /// Keeps the mind listed as `mind/decision`'s publisher between decisions, until `stop` is
    /// set: a decision comes only with a line or a moment, and a publisher silent past the bus's
    /// lease is taken for gone (`pai-bus info` shows none, and its readers are told the source
    /// left). `every` stays under a third of the lease. Blocking: run it on a thread of its own.
    pub fn keep_alive(&self, every: Duration, stop: &AtomicBool) {
        while !stop.load(Ordering::SeqCst) {
            if let Ok(mut publisher) = self.publisher.lock() {
                // A failed refresh is tried again at the next tick.
                let _ = publisher.alive();
            }
            std::thread::sleep(every);
        }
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
                    let _ = publisher.publish_json(crate::clock::now_us(), &said);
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
