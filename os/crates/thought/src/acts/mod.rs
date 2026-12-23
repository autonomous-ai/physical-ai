//! The step's acts, carried out by the stream itself (the product owner's
//! ruling of 23 Dec 2026: "the brain decides, not rules"). `pai-choice` is
//! retired, and its code moved here whole: each action of a published
//! `thought/step` is written to its part's own request, and the parts don't
//! change.
//!
//! - `body`: `body/move`, by name ([`steps`]: the stream's five words, a
//!   step's moves following one another, the head's rest).
//! - `light`: `light/request`.
//! - `skill`: `skills/run`.
//! - `talk`: `mind/moment`'s `talk`: the talker words it. One that answers a
//!   line goes when the step's `listening` begins `for me:`, or
//!   `call/verdict` called that line.
//! - `task`: passed over until a task's prepare and confirm are agreed.
//! - `note`: `pai-memory` reads the step's notes itself. `intention`: the
//!   stream keeps it in its own history.
//!
//! Every hold `pai-choice` kept is kept: an unheard or stale gate, a hold of
//! the act's output, `world/state`'s holds, and a person's kept rule on what
//! speaks first ([`steps`]). Each act's id is `<step id>-<n>` and its cause
//! the step, so its one `robot/outcome` names both. The journal gets codes,
//! never words.
//!
//! [`Carrier::step`] takes each published step and [`Carrier::poll`] reads
//! what came and sends a step's next move when it's due. Neither blocks: the
//! asks that wait for an answer go on the Carrier's own thread.

pub mod rules;
pub mod steps;

use pai_bus::{Bus, Subscriber, service::Client};
use pai_local_time::LocalTime;
use pai_msgs::{GateHold, ThoughtStep, Went};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};

/// How this program names itself in its asks' claims.
pub const SOURCE: &str = "pai-thought";
/// How it names itself on the bus, as a publisher and as a caller, as the
/// rest of `pai-thought` does: a bus name is `[a-z][a-z0-9_]`.
const PUBLISHER: &str = "thought";
/// The talker's service and the skills', with the types they are declared as.
pub const MIND_MOMENT_SERVICE: &str = "mind/moment";
pub const MIND_MOMENT_TYPE: &str = "pai_msgs/MindMoment";
pub const SKILLS_RUN_SERVICE: &str = "skills/run";
pub const SKILLS_RUN_TYPE: &str = "pai_msgs/SkillsRun";
/// A kept topic not renewed in this long is taken as gone.
const STALE_US: u64 = 3_000_000;
/// The newest verdicts kept, by line, for a talk that answers a line.
const VERDICTS_KEPT: usize = 32;
/// A step's talk is worded and begun within this or not at all: words for
/// a moment that has passed read as a machine's (decision 7's "never past
/// 3").
pub const TALK_WITHIN_MS: u64 = 3_000;
/// The talker answers by its deadline; past this more, its answer is lost.
const TALK_ANSWER_GRACE_MS: u64 = 1_500;
/// How long an actor has to take or refuse a step's act.
const ACT_WAIT: Duration = Duration::from_millis(1_500);
/// What a step's `listening` begins with when the stream took a line as said
/// to the lamp (the opening's `record.md`, Hearing's rule).
pub const FOR_ME: &str = "for me:";

/// What the asks' thread sends back: a step's act, taken or refused by its
/// actor.
struct Answer {
    id: String,
    accepted: bool,
    why: String,
}

/// Each step's acts, carried out on the bus.
pub struct Carrier {
    steps: steps::Steps,
    kept: rules::Kept,
    local: Option<LocalTime>,
    note: Box<dyn Fn(String) + Send>,
    senses: Subscriber,
    hold: Subscriber,
    world: Subscriber,
    rules_in: Subscriber,
    verdicts: Subscriber,
    outcomes: Subscriber,
    lights: pai_bus::Publisher,
    actors: Sender<steps::Ask>,
    answers: Receiver<Answer>,
    senses_at: Option<(u64, bool)>,
    hold_at: Option<(u64, Vec<String>)>,
    /// `world/state`'s holds (with the mute and the slide as a hold on
    /// speaking) and whether the room is quiet, when it was last read.
    world_at: Option<(u64, Vec<String>, bool)>,
    /// `call/verdict`'s newest verdicts, by line: whether each was called.
    lines: VecDeque<(String, bool)>,
}

impl Carrier {
    /// Opens its readers on `topics` (`gate/senses`, `gate/hold`,
    /// `world/state`, `memory/rules`, `call/verdict` from `pai-call` alone,
    /// `robot/outcome`), its `light/request` writer and its asks' thread on
    /// `asks`, the host's clock, as every actor judges a claim. `local` is
    /// the lamp's local time, for the kept rules; without it such a rule
    /// holds all day. `note` is told what is worth a journal line: codes,
    /// never words.
    pub fn open(
        topics: &Bus,
        asks: &Bus,
        local: Option<LocalTime>,
        note: Box<dyn Fn(String) + Send>,
    ) -> io::Result<Self> {
        let name = "thought_acts";
        let (answers_in, answers) = mpsc::channel();
        Ok(Self {
            steps: steps::Steps::new(),
            kept: rules::Kept::default(),
            local,
            note,
            senses: topics.subscribe("gate/senses", name)?,
            hold: topics.subscribe("gate/hold", name)?,
            world: topics.subscribe("world/state", name)?,
            rules_in: topics.subscribe(pai_msgs::Rules::TOPIC, name)?,
            verdicts: one_writer(
                topics,
                pai_msgs::CallVerdict::TOPIC,
                pai_msgs::CallVerdict::TYPE,
                pai_msgs::CallVerdict::WRITERS,
            )?,
            outcomes: topics.subscribe(pai_msgs::RobotOutcome::TOPIC, name)?,
            // On the host's clock, as its claim is: `pai-light` judges it by
            // its own, the host's, on a scene too.
            lights: asks.publisher_declared(
                pai_msgs::LightRequest::TOPIC,
                &pai_msgs::LightRequest::declaration(),
                PUBLISHER,
            )?,
            actors: actor(asks.clone(), answers_in),
            answers,
            senses_at: None,
            hold_at: None,
            world_at: None,
            lines: VecDeque::new(),
        })
    }

    /// A step just published, at `now_us`: its acts, carried out. A talk
    /// that answers a line goes when the step's `listening` begins
    /// [`FOR_ME`] or `call/verdict` called that line.
    pub fn step(&mut self, step: &ThoughtStep, now_us: u64) {
        self.read(now_us);
        let gate = self.gate(now_us);
        let for_me = step
            .answers
            .listening
            .trim_start()
            .to_ascii_lowercase()
            .starts_with(FOR_ME);
        let lines = &self.lines;
        let for_lamp = |line: &str| for_me || lines.iter().any(|(id, open)| id == line && *open);
        for taken in self.steps.step(step, &gate, &for_lamp, now_us) {
            let ask = match taken {
                steps::Taken::Passed { kind, why } => {
                    (self.note)(format!(
                        "thought/step {}: {kind} passed over ({why})",
                        step.id
                    ));
                    continue;
                }
                steps::Taken::Follows { kind } => {
                    (self.note)(format!(
                        "thought/step {}: {kind} follows the step's move before it",
                        step.id
                    ));
                    continue;
                }
                steps::Taken::Asked(ask) => ask,
            };
            self.send(ask);
        }
    }

    /// Each turn of the stream's loop, at `now_us`, without blocking: reads
    /// what came (the gate, the world's holds, the kept rules, the verdicts,
    /// the acts' outcomes and answers) and sends a step's next move when
    /// it's due.
    pub fn poll(&mut self, now_us: u64) {
        self.read(now_us);
        let gate = self.gate(now_us);
        if let Some(ask) = self.steps.due(&gate, now_us) {
            (self.note)(format!("thought/step {}: the next move goes", ask.id()));
            self.send(ask);
        }
    }

    /// One act to its actor: the light on `light/request` at once, a task
    /// passed over, the rest on the asks' thread.
    fn send(&mut self, ask: steps::Ask) {
        match ask {
            steps::Ask::Light {
                id,
                cause,
                light,
                back,
            } => {
                // An event the ring arbitrates: the newest light stands, so
                // the light is free once it is sent.
                self.steps.outcome(&id, &Went::Did);
                if let Err(error) = light_request(&id, &cause, light, back)
                    .and_then(|request| self.lights.publish_json(pai_ipc::monotonic_us(), &request))
                {
                    (self.note)(format!("thought/step {id}: light not sent: {error}"));
                }
            }
            steps::Ask::Task { id, .. } => {
                // Not yet carried: a task is prepared and confirmed with
                // `pai-tasks` first.
                self.steps.outcome(&id, &Went::Did);
                (self.note)(format!("thought/step {id}: a task, not carried yet"));
            }
            ask => {
                let _ = self.actors.send(ask);
            }
        }
    }

    /// The gate, the world's holds and the kept rules as last read, at
    /// `now_us`: a kept topic gone stale is unheard.
    fn gate(&self, now_us: u64) -> steps::Gate {
        let fresh = |at: u64| now_us.saturating_sub(at) <= STALE_US;
        let world = self.world_at.as_ref().filter(|(at, ..)| fresh(*at));
        let room_quiet = world.is_none_or(|(_, _, quiet)| *quiet);
        let unix_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        let offset = self
            .local
            .as_ref()
            .map(|local| local.offset_minutes_at(unix_ms));
        steps::Gate {
            senses_open: self
                .senses_at
                .as_ref()
                .filter(|(at, _)| fresh(*at))
                .map(|(_, open)| *open),
            hold: self
                .hold_at
                .as_ref()
                .filter(|(at, _)| fresh(*at))
                .map(|(_, scopes)| GateHold {
                    scopes: scopes.clone(),
                    why: None,
                }),
            world_holds: world.map(|(_, holds, _)| holds.clone()).unwrap_or_default(),
            rule_holds_own: self
                .kept
                .hold(rules::Kind::Unprompted, unix_ms, offset, room_quiet),
        }
    }

    /// Everything that came since the last read, at `now_us`.
    fn read(&mut self, now_us: u64) {
        if let Some(read) = newest::<Value>(&mut self.senses, &*self.note) {
            self.senses_at = Some((now_us, read["open"] == true));
        }
        if let Some(read) = newest::<Value>(&mut self.hold, &*self.note) {
            let scopes = read["scopes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|scope| scope.as_str().map(str::to_owned))
                .collect();
            self.hold_at = Some((now_us, scopes));
        }
        if let Some(world) = newest::<Value>(&mut self.world, &*self.note) {
            self.world_at = Some((
                now_us,
                world_holds(&world),
                world["someone_talking"] != true,
            ));
        }
        if let Some(rules) = newest::<pai_msgs::Rules>(&mut self.rules_in, &*self.note) {
            self.kept.set(rules);
        }
        while let Ok(Some(message)) = self.verdicts.recv(Duration::ZERO) {
            if let Ok(verdict) = message.parse::<pai_msgs::CallVerdict>() {
                self.lines.retain(|(id, _)| *id != verdict.line);
                self.lines.push_back((verdict.line, verdict.called.open));
                while self.lines.len() > VERDICTS_KEPT {
                    self.lines.pop_front();
                }
            }
        }
        while let Ok(Some(message)) = self.outcomes.recv(Duration::ZERO) {
            if let Ok(outcome) = message.parse::<pai_msgs::RobotOutcome>() {
                let passed = self.steps.outcome(&outcome.ask, &outcome.outcome);
                if passed > 0 {
                    (self.note)(format!(
                        "thought/step {}: the move went {:?}, the {passed} after it passed over",
                        outcome.ask, outcome.outcome
                    ));
                }
            }
        }
        while let Ok(answer) = self.answers.try_recv() {
            if !answer.accepted {
                (self.note)(format!(
                    "thought/step {}: refused ({})",
                    answer.id, answer.why
                ));
                self.steps.outcome(&answer.id, &Went::Dropped);
            }
        }
    }
}

/// `world/state`'s holds, by scope, as `pai-choice` read them: `hold[]`,
/// and the voice's mute and the slide as a hold on speaking.
fn world_holds(world: &Value) -> Vec<String> {
    let mut holds: Vec<String> = world["hold"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|hold| hold["scope"].as_str().unwrap_or("all").to_owned())
        .collect();
    if world["muted"] == true || world["privacy"] == "closed" {
        holds.push("speak".into());
    }
    holds
}

/// The newest message waiting on a kept topic, read as `T`.
fn newest<T: serde::de::DeserializeOwned>(
    subscriber: &mut Subscriber,
    note: &dyn Fn(String),
) -> Option<T> {
    let mut newest = None;
    while let Ok(Some(message)) = subscriber.recv(Duration::ZERO) {
        match serde_json::from_slice(&message.payload) {
            Ok(read) => newest = Some(read),
            Err(error) => note(format!("{} not read: {error}", subscriber.topic())),
        }
    }
    newest
}

/// A topic read from its one writer, as the kernel names it (Linux, every
/// lamp). Off Linux no kernel names a sender, so the check can't be made:
/// there it is read by its type alone, as every one-writer reader reads it
/// on a Mac.
#[cfg(target_os = "linux")]
fn one_writer(
    bus: &Bus,
    topic: &str,
    type_name: &str,
    writers: &'static [pai_bus::Writer],
) -> io::Result<Subscriber> {
    bus.subscribe_from(topic, "thought_acts", type_name, writers)
}

#[cfg(not(target_os = "linux"))]
fn one_writer(
    bus: &Bus,
    topic: &str,
    type_name: &str,
    _writers: &'static [pai_bus::Writer],
) -> io::Result<Subscriber> {
    bus.subscribe_typed(topic, "thought_acts", type_name)
}

/// A step's claim: the lamp's own act, at `skill`, on the host's clock as
/// every actor judges a claim, for as long as [`steps::HOLDS_US`].
fn own_claim() -> pai_msgs::Claim {
    pai_msgs::Claim {
        source: SOURCE.into(),
        priority: pai_msgs::Priority::Skill,
        clock_id: pai_bus::kernel_boot_id().unwrap_or("host").to_owned(),
        until_us: pai_ipc::monotonic_us() + steps::HOLDS_US,
    }
}

/// A step's light as `light/request`, checked as the ring checks it. One
/// given `back` is asked again with its time already passed and no id of its
/// own: it ends the light it gives back, and is never told as dropped.
fn light_request(
    id: &str,
    cause: &str,
    light: serde_json::Map<String, Value>,
    back: bool,
) -> io::Result<pai_msgs::LightRequest> {
    let bad = |error: String| io::Error::new(io::ErrorKind::InvalidData, error);
    let mut claim = own_claim();
    let asked = if back {
        claim.until_us = pai_ipc::monotonic_us();
        json!({"claim": claim, "light": light})
    } else {
        json!({"claim": claim, "light": light, "id": id, "cause": cause})
    };
    let request: pai_msgs::LightRequest =
        serde_json::from_value(asked).map_err(|error| bad(error.to_string()))?;
    request.check().map_err(|error| bad(error.0))?;
    Ok(request)
}

/// A thread that asks each step's acts of their actors in turn: the head
/// (`body/move`), the talker (`mind/moment`) and the skills (`skills/run`).
/// What became of each goes back as an [`Answer`]; how it went comes on
/// `robot/outcome`.
fn actor(bus: Bus, answers: Sender<Answer>) -> Sender<steps::Ask> {
    let (asks_in, asks) = mpsc::channel::<steps::Ask>();
    let _ = thread::Builder::new()
        .name("thought-acts".into())
        .spawn(move || {
            let mut body = None::<Client>;
            let mut skills = None::<Client>;
            let mut mind = None::<Client>;
            for ask in asks {
                let id = ask.id().to_owned();
                let clients = Clients {
                    body: &mut body,
                    skills: &mut skills,
                    mind: &mut mind,
                };
                let (accepted, why) = act(&bus, clients, ask);
                if answers.send(Answer { id, accepted, why }).is_err() {
                    return;
                }
            }
        });
    asks_in
}

/// The actors' clients, each made when first needed and dropped when a
/// call fails.
struct Clients<'a> {
    body: &'a mut Option<Client>,
    skills: &'a mut Option<Client>,
    mind: &'a mut Option<Client>,
}

/// What an actor's reply says: taken, or refused with its short code. A
/// failed call leaves the client in doubt: a new one next time.
fn taken(reply: io::Result<Value>, slot: &mut Option<Client>) -> (bool, String) {
    match reply {
        Ok(reply) if reply["accepted"] == true || reply["ok"] == true => (true, String::new()),
        Ok(reply) => (false, reply["why"].as_str().unwrap_or("refused").to_owned()),
        Err(error) => {
            *slot = None;
            (false, error.to_string())
        }
    }
}

/// One act asked of its actor: taken, or refused with a short code.
fn act(bus: &Bus, clients: Clients<'_>, ask: steps::Ask) -> (bool, String) {
    use steps::Ask;
    match ask {
        Ask::Move { id, cause, name } => {
            let asked = json!({"id": id, "cause": cause, "claim": own_claim(), "move": name});
            let reply = held(clients.body, || {
                Client::new(bus, "body/move", "pai_msgs/BodyMove", PUBLISHER)
            })
            .and_then(|client| client.call(&id, &asked, ACT_WAIT));
            taken(reply, clients.body)
        }
        Ask::Skill {
            id,
            cause,
            skill,
            args,
        } => {
            let asked = json!({"id": id, "cause": cause, "claim": own_claim(),
                "skill": skill, "impulse": null, "args": args});
            let reply = held(clients.skills, || skills_client(bus))
                .and_then(|client| client.call(&id, &asked, ACT_WAIT));
            taken(reply, clients.skills)
        }
        Ask::Talk {
            id, what, answers, ..
        } => {
            // The talker words it (`mind/moment`'s `talk`, contract 0.33):
            // its reply takes the talk's id, and says whether it spoke.
            let talk = json!({"id": id, "what": what, "answers": answers});
            let asked = json!({"impulses": [], "opening": "settled",
                "deadline_ms": TALK_WITHIN_MS, "talk": talk});
            let limit = Duration::from_millis(TALK_WITHIN_MS + TALK_ANSWER_GRACE_MS);
            match held(clients.mind, || mind_client(bus))
                .and_then(|client| client.call(&id, &asked, limit))
            {
                Ok(reply) if taken_of(&reply).contains(&id) && reply["said"] == true => {
                    (true, String::new())
                }
                Ok(_) => (false, "not_said".into()),
                Err(error) => {
                    *clients.mind = None;
                    (false, error.to_string())
                }
            }
        }
        // The light is sent at once, and tasks aren't carried yet.
        Ask::Light { .. } | Ask::Task { .. } => (false, "not_here".into()),
    }
}

/// The ids a talker's answer says it took.
fn taken_of(reply: &Value) -> Vec<String> {
    reply["taken"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect()
}

/// The client in `slot`, made by `make` when there is none.
fn held(
    slot: &mut Option<Client>,
    make: impl FnOnce() -> io::Result<Client>,
) -> io::Result<&mut Client> {
    if slot.is_none() {
        *slot = Some(make()?);
    }
    Ok(slot.as_mut().expect("made above"))
}

/// `mind/moment` is private: on a lamp only pai-mind's answer is taken, as
/// the kernel names it (it runs as root). Elsewhere it is a private call to
/// the one server bound.
fn mind_client(bus: &Bus) -> io::Result<Client> {
    const MIND: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-mind.service", "root")];
    pai_ipc::private_call::client(bus, MIND_MOMENT_SERVICE, MIND_MOMENT_TYPE, PUBLISHER, MIND)
}

/// `skills/run` is private: on a lamp only pai-skills' answer is taken, as
/// the kernel names it. Elsewhere it is a private call to the one server
/// bound.
fn skills_client(bus: &Bus) -> io::Result<Client> {
    const SKILLS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-skills.service", "pai")];
    pai_ipc::private_call::client(bus, SKILLS_RUN_SERVICE, SKILLS_RUN_TYPE, PUBLISHER, SKILLS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warm() -> serde_json::Map<String, Value> {
        json!({"on": true, "colour": "warm", "level": 3})
            .as_object()
            .unwrap()
            .clone()
    }

    /// A step's light is an ask of its own, with its id and its step as the
    /// cause, so the ring tells how it went. A `settle` gives the light back
    /// with no id and its claim already lapsed: it ends the light it gives
    /// back, and is never told itself as a light the ring dropped.
    #[test]
    fn a_settle_gives_the_light_back_with_no_id_of_its_own() {
        let asked = light_request("s1-0", "s1", warm(), false).unwrap();
        assert_eq!(asked.id.as_deref(), Some("s1-0"));
        assert_eq!(asked.cause.as_deref(), Some("s1"));
        assert!(asked.claim.until_us > pai_ipc::monotonic_us());
        assert_eq!(asked.claim.source, SOURCE);
        let back = light_request("s2-0", "s2", warm(), true).unwrap();
        assert_eq!(back.id, None);
        assert_eq!(back.cause, None);
        assert!(back.claim.until_us <= pai_ipc::monotonic_us());
    }

    /// The world's holds as `pai-choice` read them: `hold[]` by scope, and
    /// the mute and the slide as a hold on speaking.
    #[test]
    fn the_worlds_holds_name_their_scopes_and_the_mute_holds_speech() {
        assert!(world_holds(&json!({})).is_empty());
        assert_eq!(
            world_holds(&json!({"hold": [{"scope": "move", "why": "asleep"}, {"why": "x"}]})),
            ["move", "all"]
        );
        assert_eq!(world_holds(&json!({"muted": true})), ["speak"]);
        assert_eq!(world_holds(&json!({"privacy": "closed"})), ["speak"]);
    }
}
