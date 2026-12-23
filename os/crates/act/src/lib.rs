//! `pai-act`, the shared action layer (the design page's row 19, the
//! Curious Lamp, 23 Dec 2026). The lamp's own minds, the stream
//! (`pai-thought`), the reflexes (`pai-attention`, `pai-expression`) and the
//! talker, each say what they want done on `act/request`. `pai-act` gives
//! each device one turn at a time by one fixed rank ([`pai_msgs::rank`],
//! [`turns`]) and is the one writer of what the lamp's minds ask the parts:
//!
//! - `body`: `body/move`, by name.
//! - `light`: `light/request`.
//! - `talk`: `mind/moment`'s `talk`: the talker words it. The talker's own
//!   words (`from: talk`) go to the voice, `voice/say`.
//! - `skill`: `skills/run`.
//! - `task`, `note`, `timer`: passed over as not carried yet, until their
//!   parts' asks are agreed.
//!
//! It decides nothing about meaning: no word lists, no paces, no caps (the
//! product owner, 23 Dec 2026). Only safety and privacy hold: an unheard or
//! stale gate, a `gate/hold`, the mute and the slide. Each act's outcome
//! comes on `robot/outcome` under the request's id, and `act/turns` says
//! what became of each request, with codes and never words.
//!
//! A person's own paths (the app's light, a paired computer's moves) keep
//! their own ways to the parts, above the rank.

pub mod turns;

use pai_bus::{Bus, Subscriber, service::Client};
use pai_msgs::{ActRequest, ActTurn, GateHold, Priority, Went};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};

/// How it names itself in its asks' claims.
pub const SOURCE: &str = "pai-act";
/// How it names itself on the bus, as a publisher and a caller: a bus name
/// is `[a-z][a-z0-9_]`.
pub const BUS_NAME: &str = ActRequest::READER;
/// The talker's service and the skills', with the types they are declared as.
pub const MIND_MOMENT_SERVICE: &str = "mind/moment";
pub const MIND_MOMENT_TYPE: &str = "pai_msgs/MindMoment";
/// The voice's say, with its type, and the name the talker's words go under.
pub const VOICE_SAY_ACTION: &str = "voice/say";
pub const VOICE_SAY_TYPE: &str = "pai_msgs/Say";
const SAY_SKILL: &str = "mind";
/// How long the voice may keep the talker's words before they mean nothing.
const SAY_EXPIRES_MS: u64 = 10_000;
pub const SKILLS_RUN_SERVICE: &str = "skills/run";
pub const SKILLS_RUN_TYPE: &str = "pai_msgs/SkillsRun";
/// A kept topic not renewed in this long is taken as gone.
const STALE_US: u64 = 3_000_000;
/// The newest verdicts kept, by line, for a talk that answers a line.
const VERDICTS_KEPT: usize = 32;
/// A talk is worded and begun within this or not at all.
pub const TALK_WITHIN_MS: u64 = 3_000;
/// The talker answers by its deadline; past this more, its answer is lost.
const TALK_ANSWER_GRACE_MS: u64 = 1_500;
/// How long a part has to take or refuse an ask.
const ACT_WAIT: Duration = Duration::from_millis(1_500);
/// `gate/hold`'s one writer, as `gate/senses`' (`GateSenses::WRITERS`): what
/// holds the lamp for safety and privacy counts only from `pai-gate`.
pub const GATE_HOLD_WRITERS: &[pai_bus::Writer] =
    &[pai_bus::Writer::new("pai-gate.service", "pai")];
/// `body/lease`'s one writer, `pai-body` (#12570's `BodyLease::WRITERS`),
/// and its type: a `held` from anything else keeps no mind off the head.
pub const BODY_LEASE_WRITERS: &[pai_bus::Writer] =
    &[pai_bus::Writer::new("pai-body.service", "pai")];
pub const BODY_LEASE_TOPIC: &str = "body/lease";
pub const BODY_LEASE_TYPE: &str = "pai_msgs/BodyLease";

/// What the asks' thread sends back: an act, taken or refused by its part.
struct Answer {
    id: String,
    accepted: bool,
    why: String,
}

/// The action layer on the bus.
pub struct Act {
    turns: turns::Turns,
    note: Box<dyn Fn(String) + Send>,
    requests: Subscriber,
    senses: Subscriber,
    hold: Subscriber,
    world: Subscriber,
    verdicts: Subscriber,
    outcomes: Subscriber,
    lease: Subscriber,
    lights: pai_bus::Publisher,
    told: pai_bus::Publisher,
    parts: Sender<turns::Ask>,
    /// The voice's own thread: the talker answers the parts' thread only once
    /// its words are taken, so the words can't wait behind that ask.
    voice: Sender<turns::Ask>,
    /// The talker's words asked of the voice, told once it answers.
    saying: Vec<ActRequest>,
    answers: Receiver<Answer>,
    senses_at: Option<(u64, bool)>,
    hold_at: Option<(u64, Vec<String>)>,
    world_at: Option<(u64, Vec<String>)>,
    /// `body/lease`, when last read: whether a paired computer holds the head.
    lease_at: Option<(u64, bool)>,
    /// `call/verdict`'s newest verdicts, by line: whether each was called.
    lines: VecDeque<(String, bool)>,
}

impl Act {
    /// Opens its readers (`act/request` from its writers alone, the gate,
    /// `world/state`, `call/verdict` from `pai-call` alone, `robot/outcome`)
    /// and its writers (`light/request`, `act/turns`, and the asks' thread)
    /// on `bus`. `note` is told what is worth a journal line: codes, never
    /// words.
    pub fn open(bus: &Bus, note: Box<dyn Fn(String) + Send>) -> io::Result<Self> {
        let (answers_in, answers) = mpsc::channel();
        Ok(Self {
            turns: turns::Turns::new(),
            note,
            requests: one_writer(
                bus,
                ActRequest::TOPIC,
                ActRequest::TYPE,
                ActRequest::WRITERS,
            )?,
            senses: one_writer(
                bus,
                pai_msgs::GateSenses::TOPIC,
                pai_msgs::GateSenses::TYPE,
                pai_msgs::GateSenses::WRITERS,
            )?,
            hold: one_writer(bus, GateHold::TOPIC, GateHold::TYPE, GATE_HOLD_WRITERS)?,
            world: bus.subscribe("world/state", BUS_NAME)?,
            verdicts: one_writer(
                bus,
                pai_msgs::CallVerdict::TOPIC,
                pai_msgs::CallVerdict::TYPE,
                pai_msgs::CallVerdict::WRITERS,
            )?,
            outcomes: bus.subscribe(pai_msgs::RobotOutcome::TOPIC, BUS_NAME)?,
            // The body's lease (`pai-body` alone): while a paired computer
            // holds the head, the lamp's own minds wait for it.
            lease: one_writer(bus, BODY_LEASE_TOPIC, BODY_LEASE_TYPE, BODY_LEASE_WRITERS)?,
            lights: bus.publisher_declared(
                pai_msgs::LightRequest::TOPIC,
                &pai_msgs::LightRequest::declaration(),
                BUS_NAME,
            )?,
            told: bus.publisher_declared(ActTurn::TOPIC, &ActTurn::declaration(), BUS_NAME)?,
            parts: parts(bus.clone(), answers_in.clone()),
            voice: voice(bus.clone(), answers_in),
            saying: Vec::new(),
            answers,
            senses_at: None,
            hold_at: None,
            world_at: None,
            lease_at: None,
            lines: VecDeque::new(),
        })
    }

    /// One turn of the loop at `now_us`, never blocking: reads what came,
    /// gives each new request its turn or passes it over, and sends a step's
    /// next move when its turn comes.
    pub fn poll(&mut self, now_us: u64) {
        self.read(now_us);
        let gate = self.gate(now_us);
        while let Ok(Some(message)) = self.requests.recv(Duration::ZERO) {
            let request = match message.parse::<ActRequest>() {
                Ok(request) if request.check().is_ok() => request,
                Ok(_) => {
                    (self.note)("act/request: a request out of its bounds, passed over".into());
                    continue;
                }
                Err(error) => {
                    (self.note)(format!("act/request not read: {error}"));
                    continue;
                }
            };
            let lines = &self.lines;
            let verdict = |line: &str| {
                lines
                    .iter()
                    .find(|(id, _)| id == line)
                    .map(|(_, open)| *open)
            };
            let taken = self.turns.request(&request, &gate, &verdict, now_us);
            self.taken(&request, taken, now_us);
        }
        let lines = &self.lines;
        let verdict = |line: &str| {
            lines
                .iter()
                .find(|(id, _)| id == line)
                .map(|(_, open)| *open)
        };
        for (request, taken) in self.turns.poll(&gate, &verdict, now_us) {
            match request {
                Some(request) => self.taken(&request, taken, now_us),
                None => {
                    if let turns::Taken::Given(ask) = taken {
                        (self.note)(format!("act/request {}: the next move goes", ask.id()));
                        self.send(ask, now_us);
                    }
                }
            }
        }
    }

    /// What became of a request: sent, told on `act/turns`, and journaled.
    fn taken(&mut self, request: &ActRequest, taken: turns::Taken, now_us: u64) {
        match taken {
            turns::Taken::Given(ask @ turns::Ask::Say { .. }) => {
                self.saying.push(request.clone());
                self.send(ask, now_us);
            }
            turns::Taken::Given(ask) => {
                self.tell(request, "given", None, now_us);
                self.send(ask, now_us);
            }
            turns::Taken::Renewed(ask) => {
                if let Some(ask) = ask {
                    self.send(ask, now_us);
                }
            }
            turns::Taken::Follows => self.tell(request, "follows", None, now_us),
            turns::Taken::Waits => self.tell(request, "waits", None, now_us),
            turns::Taken::Passed(why) => {
                (self.note)(format!(
                    "act/request {}: {:?} passed over ({why})",
                    request.id, request.action.kind
                ));
                // Off the lamp, `act/turns` never says a line wasn't for
                // the lamp: that would tell someone said something to
                // someone else. The journal keeps the exact reason.
                let told = if why == "not_for_lamp" { "held" } else { why };
                self.tell(request, "passed", Some(told), now_us);
            }
        }
    }

    /// One act to its part: the light on `light/request` at once, what isn't
    /// carried yet let go, the rest on the asks' thread.
    fn send(&mut self, ask: turns::Ask, now_us: u64) {
        match ask {
            turns::Ask::Light {
                id,
                cause,
                light,
                pattern,
                fade_ms,
                lasts_us,
                back,
                priority,
            } => {
                let shown = Shown {
                    light,
                    pattern,
                    fade_ms,
                    lasts_us,
                    back,
                };
                if let Err(error) = light_request(&id, cause.as_deref(), shown, priority)
                    .and_then(|request| self.lights.publish_json(pai_ipc::monotonic_us(), &request))
                {
                    (self.note)(format!("act/request {id}: light not sent: {error}"));
                }
            }
            turns::Ask::Other { id, kind } => {
                (self.note)(format!("act/request {id}: {kind:?} not carried yet"));
                let gate = self.gate(now_us);
                self.turns.outcome(&id, &Went::Dropped, &gate, now_us);
            }
            ask @ turns::Ask::Say { .. } => {
                let _ = self.voice.send(ask);
            }
            ask => {
                let _ = self.parts.send(ask);
            }
        }
    }

    /// What became of a request, on `act/turns`.
    fn tell(&mut self, request: &ActRequest, turn: &str, why: Option<&str>, now_us: u64) {
        let told = ActTurn {
            id: request.id.clone(),
            cause: request.cause.clone(),
            from: request.from,
            kind: request.action.kind,
            turn: turn.into(),
            why: why.map(str::to_owned),
            at_us: now_us,
        };
        if let Err(error) = told.check() {
            (self.note)(format!("act/turns {}: not said: {}", told.id, error.0));
            return;
        }
        if let Err(error) = self.told.publish_json(now_us, &told) {
            (self.note)(format!("act/turns not written: {error}"));
        }
    }

    /// The gate and the world's holds as last read, at `now_us`: a kept
    /// topic gone stale is unheard.
    fn gate(&self, now_us: u64) -> turns::Gate {
        let fresh = |at: u64| now_us.saturating_sub(at) <= STALE_US;
        turns::Gate {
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
            world_holds: self
                .world_at
                .as_ref()
                .filter(|(at, _)| fresh(*at))
                .map(|(_, holds)| holds.clone())
                .unwrap_or_default(),
            head_leased: self
                .lease_at
                .as_ref()
                .is_some_and(|(at, held)| fresh(*at) && *held),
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
            self.world_at = Some((now_us, world_holds(&world)));
        }
        if let Some(lease) = newest::<Value>(&mut self.lease, &*self.note) {
            // The computer's hold stands while someone talks to the lamp too
            // (`suspended`): it ranks above speaking (the PM's 10:46).
            let held = matches!(lease["state"].as_str(), Some("held" | "suspended"));
            self.lease_at = Some((now_us, held));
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
        let gate = self.gate(now_us);
        let mut next = Vec::new();
        while let Ok(Some(message)) = self.outcomes.recv(Duration::ZERO) {
            if let Ok(outcome) = message.parse::<pai_msgs::RobotOutcome>() {
                next.extend(
                    self.turns
                        .outcome(&outcome.ask, &outcome.outcome, &gate, now_us),
                );
            }
        }
        while let Ok(answer) = self.answers.try_recv() {
            if let Some(at) = self.saying.iter().position(|said| said.id == answer.id) {
                let request = self.saying.swap_remove(at);
                let why = (!answer.accepted).then_some("refused");
                self.tell(&request, why.map_or("given", |_| "passed"), why, now_us);
            }
            if !answer.accepted {
                (self.note)(format!(
                    "act/request {}: refused ({})",
                    answer.id, answer.why
                ));
                self.turns
                    .outcome(&answer.id, &Went::Dropped, &gate, now_us);
            }
        }
        for ask in next {
            (self.note)(format!("act/request {}: the next move goes", ask.id()));
            self.send(ask, now_us);
        }
    }
}

/// `world/state`'s holds, by scope: `hold[]`, and the voice's mute and the
/// slide as a hold on speaking.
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

/// A topic read from its writers, as the kernel names them (Linux, every
/// lamp). Off Linux no kernel names a sender, so the check can't be made:
/// there it is read by its type alone.
#[cfg(target_os = "linux")]
fn one_writer(
    bus: &Bus,
    topic: &str,
    type_name: &str,
    writers: &'static [pai_bus::Writer],
) -> io::Result<Subscriber> {
    bus.subscribe_from(topic, BUS_NAME, type_name, writers)
}

#[cfg(not(target_os = "linux"))]
fn one_writer(
    bus: &Bus,
    topic: &str,
    type_name: &str,
    _writers: &'static [pai_bus::Writer],
) -> io::Result<Subscriber> {
    bus.subscribe_typed(topic, BUS_NAME, type_name)
}

/// An act's claim at `priority`, on the host's clock as every part judges a
/// claim, for as long as a turn holds ([`turns::HOLDS_US`]).
fn claim(priority: Priority) -> pai_msgs::Claim {
    pai_msgs::Claim {
        source: SOURCE.into(),
        priority,
        clock_id: pai_bus::kernel_boot_id().unwrap_or("host").to_owned(),
        until_us: pai_ipc::monotonic_us() + turns::HOLDS_US,
    }
}

/// A light as the action layer asks it: what the ring shows, how it moves
/// and fades, for how long, and whether it is given back.
struct Shown {
    light: serde_json::Map<String, Value>,
    pattern: Option<Value>,
    fade_ms: Option<u64>,
    lasts_us: u64,
    back: bool,
}

/// A light as `light/request`, checked as the ring checks it. One given
/// `back` is asked again with its time already passed and no id of its own:
/// it ends the light it gives back, and is never told as dropped.
fn light_request(
    id: &str,
    cause: Option<&str>,
    shown: Shown,
    priority: Priority,
) -> io::Result<pai_msgs::LightRequest> {
    let bad = |error: String| io::Error::new(io::ErrorKind::InvalidData, error);
    let mut claim = claim(priority);
    claim.until_us = pai_ipc::monotonic_us().saturating_add(shown.lasts_us);
    let mut asked = if shown.back {
        claim.until_us = pai_ipc::monotonic_us();
        json!({"claim": claim, "light": shown.light})
    } else {
        json!({"claim": claim, "light": shown.light, "id": id, "cause": cause})
    };
    if let Some(pattern) = shown.pattern {
        asked["pattern"] = pattern;
    }
    if let Some(fade_ms) = shown.fade_ms {
        asked["fade_ms"] = Value::from(fade_ms);
    }
    let request: pai_msgs::LightRequest =
        serde_json::from_value(asked).map_err(|error| bad(error.to_string()))?;
    request.check().map_err(|error| bad(error.0))?;
    Ok(request)
}

/// A thread that asks each act of its part in turn: the head (`body/move`),
/// the talker (`mind/moment`) and the skills (`skills/run`). What became of
/// each goes back as an [`Answer`]; how it went comes on `robot/outcome`.
fn parts(bus: Bus, answers: Sender<Answer>) -> Sender<turns::Ask> {
    let (asks_in, asks) = mpsc::channel::<turns::Ask>();
    let _ = thread::Builder::new()
        .name("act-parts".into())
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

/// A thread that asks the voice to say the talker's words (`voice/say`), one
/// after another.
fn voice(bus: Bus, answers: Sender<Answer>) -> Sender<turns::Ask> {
    let (asks_in, asks) = mpsc::channel::<turns::Ask>();
    let _ = thread::Builder::new()
        .name("act-voice".into())
        .spawn(move || {
            let mut client = None;
            for ask in asks {
                let id = ask.id().to_owned();
                let (accepted, why) = match say(&bus, &mut client, ask) {
                    Ok(Ok(_)) => (true, String::new()),
                    Ok(Err(why)) => (false, why),
                    Err(error) => {
                        // The client is in doubt: a new one next time.
                        client = None;
                        (false, error.to_string())
                    }
                };
                if answers.send(Answer { id, accepted, why }).is_err() {
                    return;
                }
            }
        });
    asks_in
}

/// The words asked of the voice as the talker asked them itself: exact, begun
/// soon or not at all, with their cause and a claim. The voice never takes an
/// ask past its deadline.
fn say(
    bus: &Bus,
    slot: &mut Option<pai_bus::action::Client>,
    ask: turns::Ask,
) -> io::Result<Result<String, String>> {
    let turns::Ask::Say {
        id,
        cause,
        words,
        answers,
        within_ms,
        priority,
    } = ask
    else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    if slot.is_none() {
        *slot = Some(pai_bus::action::Client::new_private(
            bus,
            VOICE_SAY_ACTION,
            VOICE_SAY_TYPE,
            BUS_NAME,
        )?);
    }
    let client = slot.as_mut().expect("made above");
    let start_before_us =
        pai_bus::monotonic_us().saturating_add(turns::SAY_WITHIN_MS.saturating_mul(1_000));
    let asked = json!({"skill": SAY_SKILL, "text": words, "exact": true, "answers": answers,
        "expires_in_ms": SAY_EXPIRES_MS, "start_before_us": start_before_us,
        "cause": cause, "claim": claim(priority)});
    client.goal(&id, &asked, Duration::from_millis(within_ms))
}

/// The parts' clients, each made when first needed and dropped when a call
/// fails.
struct Clients<'a> {
    body: &'a mut Option<Client>,
    skills: &'a mut Option<Client>,
    mind: &'a mut Option<Client>,
}

/// What a part's reply says: taken, or refused with its short code. A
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

/// One act asked of its part: taken, or refused with a short code.
fn act(bus: &Bus, clients: Clients<'_>, ask: turns::Ask) -> (bool, String) {
    use turns::Ask;
    match ask {
        Ask::Move {
            id,
            cause,
            name,
            level,
            priority,
        } => {
            let mut asked =
                json!({"id": id, "cause": cause, "claim": claim(priority), "move": name});
            if let Some(level) = level {
                asked["level"] = Value::from(level);
            }
            let reply = held(clients.body, || {
                Client::new(bus, "body/move", "pai_msgs/BodyMove", BUS_NAME)
            })
            .and_then(|client| client.call(&id, &asked, ACT_WAIT));
            taken(reply, clients.body)
        }
        Ask::Skill {
            id,
            cause,
            skill,
            args,
            priority,
        } => {
            let asked = json!({"id": id, "cause": cause, "claim": claim(priority),
                "skill": skill, "impulse": null, "args": args});
            let reply = held(clients.skills, || skills_client(bus))
                .and_then(|client| client.call(&id, &asked, ACT_WAIT));
            taken(reply, clients.skills)
        }
        Ask::Talk {
            id, what, answers, ..
        } => {
            // The talker words it (`mind/moment`'s `talk`): its reply takes
            // the talk's id, and says whether it spoke.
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
        // The light is sent at once, the words on the voice's thread, and the rest isn't
        // carried yet.
        Ask::Light { .. } | Ask::Say { .. } | Ask::Other { .. } => (false, "not_here".into()),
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
/// the kernel names it (it runs as root).
fn mind_client(bus: &Bus) -> io::Result<Client> {
    const MIND: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-mind.service", "root")];
    pai_ipc::private_call::client(bus, MIND_MOMENT_SERVICE, MIND_MOMENT_TYPE, BUS_NAME, MIND)
}

/// `skills/run` is private: on a lamp only pai-skills' answer is taken.
fn skills_client(bus: &Bus) -> io::Result<Client> {
    const SKILLS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-skills.service", "pai")];
    pai_ipc::private_call::client(bus, SKILLS_RUN_SERVICE, SKILLS_RUN_TYPE, BUS_NAME, SKILLS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    /// What holds the lamp for safety and privacy, and the head's lease, are
    /// taken from their one writer alone: a `held` from another unit is
    /// never read, so it keeps no mind off the head.
    #[test]
    fn a_lease_or_a_hold_from_another_unit_changes_nothing() {
        assert_eq!(
            BODY_LEASE_WRITERS,
            &[pai_bus::Writer::new("pai-body.service", "pai")]
        );
        assert_eq!(GATE_HOLD_WRITERS, pai_msgs::GateSenses::WRITERS);
        let root = std::path::PathBuf::from(format!("/tmp/pact-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root)
            .unwrap()
            .rescan_every(Duration::from_millis(5));
        // As root in the test, the one name a Mac can take: the writer list
        // is checked by unit, as on a lamp.
        const AS_ROOT: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-body.service", "root")];
        let as_body = Arc::new(AtomicBool::new(false));
        let naming = Arc::clone(&as_body);
        let mut reader = bus
            .subscribe_from_naming(
                BODY_LEASE_TOPIC,
                BUS_NAME,
                BODY_LEASE_TYPE,
                AS_ROOT,
                Box::new(move |_| {
                    let unit = if naming.load(Ordering::Acquire) {
                        "pai-body.service"
                    } else {
                        "pai-skills.service"
                    };
                    Some(pai_bus::caller::Caller {
                        pid: std::process::id(),
                        uid: 0,
                        unit: Some(unit.to_owned()),
                    })
                }),
            )
            .unwrap();
        let mut writer = bus
            .publisher_declared(
                BODY_LEASE_TOPIC,
                &pai_bus::Declaration::new(BODY_LEASE_TYPE, 1, pai_bus::Kind::Latest),
                "body",
            )
            .unwrap();
        let held = json!({"state": "held", "why": null, "since_us": 1});
        writer.publish_json(pai_ipc::monotonic_us(), &held).unwrap();
        assert!(
            reader.recv(Duration::from_millis(500)).unwrap().is_none(),
            "a lease from pai-skills was read"
        );
        as_body.store(true, Ordering::Release);
        writer.publish_json(pai_ipc::monotonic_us(), &held).unwrap();
        assert!(reader.recv(Duration::from_millis(500)).unwrap().is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn root(name: &str) -> std::path::PathBuf {
        let root = std::path::PathBuf::from(format!("/tmp/pact-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    /// `pai-act` as root in a test, the one name a Mac can take: its user is
    /// checked on a lamp.
    const AS_ACT: pai_bus::Writer = pai_bus::Writer::new("pai-act.service", "root");

    fn voice_door(bus: &Bus) -> pai_bus::action::Server {
        pai_bus::action::Server::bind_private_for_test(
            bus,
            VOICE_SAY_ACTION,
            VOICE_SAY_TYPE,
            "voice",
            &[AS_ACT],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap()
    }

    fn next_goal(door: &mut pai_bus::action::Server) -> pai_bus::action::Goal {
        for _ in 0..100 {
            if let Some(goal) = door.recv_goal(Duration::from_millis(100)).unwrap() {
                return goal;
            }
        }
        panic!("the voice was never asked");
    }

    /// The talker's words are asked of the voice as the talker asked them
    /// itself, and what the voice said to it comes back.
    #[test]
    fn the_words_are_asked_of_the_voice_with_their_cause_and_claim() {
        let root = root("say");
        let bus = Bus::new(&root).unwrap();
        let mut door = voice_door(&bus);
        let (answers_in, answers) = mpsc::channel();
        let asks = voice(bus, answers_in);
        let ask = |id: &str| turns::Ask::Say {
            id: id.into(),
            cause: Some("d-1".into()),
            words: "It's ten.".into(),
            answers: true,
            within_ms: 5_000,
            priority: Priority::Conversation,
        };
        asks.send(ask("d-1-s1")).unwrap();
        let goal = next_goal(&mut door);
        assert_eq!(goal.call_id, "d-1-s1");
        let body = &goal.body;
        assert_eq!(
            (&body["skill"], &body["text"]),
            (&json!("mind"), &json!("It's ten."))
        );
        assert_eq!(
            (&body["cause"], &body["answers"]),
            (&json!("d-1"), &json!(true))
        );
        assert_eq!(body["claim"]["source"], SOURCE);
        assert_eq!(body["claim"]["priority"], "conversation");
        door.accept(goal).unwrap();
        let answer = answers.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(answer.accepted && answer.id == "d-1-s1");
        asks.send(ask("d-1-s2")).unwrap();
        let goal = next_goal(&mut door);
        door.refuse(goal, "held").unwrap();
        let answer = answers.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((answer.accepted, answer.why.as_str()), (false, "held"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The stream's talk goes to the talker, which answers only once its own
    /// words are taken, and those come back in here: neither waits on the
    /// other. Off Linux, where a test can be the bus's named writers.
    #[cfg(not(target_os = "linux"))]
    #[test]
    fn a_talk_and_the_words_it_becomes_never_wait_on_each_other() {
        let root = root("round");
        let bus = Bus::new(&root)
            .unwrap()
            .rescan_every(Duration::from_millis(5));
        let mut act = Act::open(&bus, Box::new(|line| eprintln!("{line}"))).unwrap();
        let mut door = voice_door(&bus);
        let mut talker = pai_bus::service::Server::bind_private_for_test(
            &bus,
            MIND_MOMENT_SERVICE,
            MIND_MOMENT_TYPE,
            "mind",
            &[AS_ACT],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let mut told = bus
            .subscribe_typed(ActTurn::TOPIC, "mind", ActTurn::TYPE)
            .unwrap();
        let declared = |topic: &str, declaration: &pai_bus::Declaration, source: &str| {
            bus.publisher_declared(topic, declaration, source).unwrap()
        };
        let mut senses = declared(
            pai_msgs::GateSenses::TOPIC,
            &pai_msgs::GateSenses::declaration(),
            "gate",
        );
        let mut hold = declared(GateHold::TOPIC, &GateHold::declaration(), "gate");
        let mut asks = declared(ActRequest::TOPIC, &ActRequest::declaration(), "thought");
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let running = thread::spawn(move || {
            while !stopping.load(Ordering::Acquire) {
                let now = pai_ipc::monotonic_us();
                let _ = senses.publish_json(now, &json!({"open": true}));
                let _ = hold.publish_json(now, &json!({"scopes": []}));
                act.poll(now);
                thread::sleep(Duration::from_millis(10));
            }
        });
        thread::sleep(Duration::from_millis(200));
        let mut ask = |id: &str, cause: &str, from: &str, what: &str| {
            let request: ActRequest = serde_json::from_value(json!({"id": id, "at_us": 1,
                "cause": cause, "from": from, "action": {"kind": "talk", "what": what}}))
            .unwrap();
            asks.publish_json(pai_ipc::monotonic_us(), &request)
                .unwrap();
        };
        ask("s1-0", "s1", "thought", "greet him");
        let moment = talker
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("the talker is asked");
        // Before it answers, its words go in and are taken.
        ask("d1-s1", "d1", "talk", "Oh, hi.");
        let goal = next_goal(&mut door);
        assert_eq!(goal.body["text"], "Oh, hi.");
        door.accept(goal).unwrap();
        let given = loop {
            let turn = told
                .recv(Duration::from_secs(5))
                .unwrap()
                .expect("the talker is told");
            let turn = turn.parse::<ActTurn>().unwrap();
            if turn.id == "d1-s1" {
                break turn;
            }
        };
        assert_eq!(given.turn, "given");
        talker
            .reply(moment, Ok(json!({"taken": ["s1-0"], "said": true})))
            .unwrap();
        stop.store(true, Ordering::Release);
        running.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    fn warm() -> serde_json::Map<String, Value> {
        json!({"on": true, "colour": "warm", "level": 3})
            .as_object()
            .unwrap()
            .clone()
    }

    /// A light is an ask of its own, with its id and cause, so the ring
    /// tells how it went; a `settle` gives the light back with no id and its
    /// claim already lapsed, and is never told itself as dropped.
    #[test]
    fn a_settle_gives_the_light_back_with_no_id_of_its_own() {
        let shown = |back: bool, lasts_us: u64| Shown {
            light: warm(),
            pattern: None,
            fade_ms: None,
            lasts_us,
            back,
        };
        let asked = light_request(
            "s1-0",
            Some("s1"),
            shown(false, turns::HOLDS_US),
            Priority::Skill,
        )
        .unwrap();
        assert_eq!(asked.id.as_deref(), Some("s1-0"));
        assert_eq!(asked.cause.as_deref(), Some("s1"));
        assert_eq!(asked.claim.source, SOURCE);
        assert_eq!(asked.claim.priority, Priority::Skill);
        assert!(asked.claim.until_us > pai_ipc::monotonic_us());
        let back = light_request(
            "s2-0",
            Some("s2"),
            shown(true, turns::HOLDS_US),
            Priority::Idle,
        )
        .unwrap();
        assert_eq!(back.id, None);
        assert_eq!(back.cause, None);
        assert!(back.claim.until_us <= pai_ipc::monotonic_us());
        // Its own length, movement and fade, as the ring checks them.
        let mut notice = shown(false, 1_500_000);
        notice.pattern = Some(json!({"kind": "breathe", "period_ms": 4000, "low": 1}));
        notice.fade_ms = Some(1_000);
        let asked = light_request("n1", Some("arrive"), notice, Priority::Idle).unwrap();
        assert!(asked.claim.until_us <= pai_ipc::monotonic_us() + 1_500_000);
        assert!(asked.pattern.is_some());
        assert_eq!(asked.fade_ms, Some(1_000));
    }

    /// The world's holds: `hold[]` by scope, and the mute and the slide as a
    /// hold on speaking.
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
