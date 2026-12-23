//! The choice on the bus: it reads `skills/impulses`, `world/state` and
//! `robot/outcome`, publishes `policy/decisions`, and asks `mind/moment` and
//! `skills/run`, each on a thread of its own so that a slow answer never
//! holds the next decision. It runs in pai-policy's process for as long as
//! the process does; with no impulse raised it only listens.
//!
//! It also carries out the stream's steps (`thought/step`, contract 0.33):
//! [`crate::steps`] decides each action, and the actors are asked here,
//! the light on `light/request`, the rest on a thread of their own.

use super::{
    Act, Choice, ChoiceDecision, MIND_BEGINS_WITHIN_MS, Opening, RobotOutcome, SkillImpulses,
};
use pai_bus::{Bus, Subscriber, service::Client};
use pai_local_time::LocalTime;
use serde_json::{Value, json};
use std::{
    io,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

/// The mind's service and the skills', with the types they are declared as.
pub const MIND_MOMENT_SERVICE: &str = "mind/moment";
pub const MIND_MOMENT_TYPE: &str = "pai_msgs/MindMoment";
pub const SKILLS_RUN_SERVICE: &str = "skills/run";
pub const SKILLS_RUN_TYPE: &str = "pai_msgs/SkillsRun";
pub const MIND_MOMENT: (&str, &str) = (MIND_MOMENT_SERVICE, MIND_MOMENT_TYPE);
pub const SKILLS_RUN: (&str, &str) = (SKILLS_RUN_SERVICE, SKILLS_RUN_TYPE);
/// The lamp's own needs' impulses (pai-mood), beside the skills'.
pub const MOOD_IMPULSES: &str = "mood/impulses";
/// How this part names itself on the bus.
const SOURCE: &str = "policy";
/// A kept topic not renewed in this long is taken as gone.
const STALE_US: u64 = 3_000_000;
/// One turn of the loop at most this long.
const TICK: Duration = Duration::from_millis(20);
/// How long the skills may take to answer.
const SKILL_WAIT: Duration = Duration::from_secs(2);
/// The newest verdicts kept, by line, for a talk that answers a line.
const VERDICTS_KEPT: usize = 32;
/// A step's talk is worded and begun within this or not at all: words for
/// a moment that has passed read as a machine's (decision 7's "never past
/// 3").
pub const TALK_WITHIN_MS: u64 = 3_000;
/// How long an actor has to take or refuse a step's act.
const ACT_WAIT: Duration = Duration::from_millis(1_500);

/// What a call's thread sends back.
enum Answer {
    Mind {
        asked: Vec<String>,
        reply: MindReply,
    },
    Skill {
        impulse: String,
        accepted: bool,
        why: String,
    },
    /// A step's act, taken or refused by its actor.
    Act {
        id: String,
        accepted: bool,
        why: String,
    },
}

/// What became of an ask of the mind.
#[derive(Debug, PartialEq)]
enum MindReply {
    /// Its answer: these impulses begun, the others left.
    Taken(Vec<String>),
    /// Not there: the ask was never sent, or refused unread.
    Away,
    /// Sent, and no answer to be had: it may have begun them.
    Unknown,
}

enum Ask {
    Mind {
        impulses: Vec<String>,
        opening: String,
        deadline_ms: u64,
        /// When the choice decided it: the time it waits here counts
        /// against its deadline.
        queued: Instant,
    },
    Skill {
        skill: String,
        impulse: String,
        plain: bool,
    },
}

/// The choice's own time: the host's clocks, or another clock's
/// ([`crate::clock`], `--clock-file`).
pub struct Time {
    pub monotonic_us: Box<dyn Fn() -> u64>,
    pub wall_ms: Box<dyn Fn() -> u64>,
    /// Another clock: what the choice publishes is stamped as that clock's,
    /// so a reader on it judges it by it.
    pub other: bool,
}

impl Time {
    /// The host's monotonic and wall clocks.
    pub fn host() -> Self {
        Time {
            monotonic_us: Box::new(pai_ipc::monotonic_us),
            wall_ms: Box::new(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |since| since.as_millis() as u64)
            }),
            other: false,
        }
    }
}

/// The loop on the host's clock, until `stop` says so ([`run_on`]).
pub fn run(
    bus: &Bus,
    local: Option<&LocalTime>,
    note: &dyn Fn(String),
    stop: &dyn Fn() -> bool,
) -> io::Result<()> {
    run_on(bus, bus, local, note, stop, &Time::host())
}

/// The loop, until `stop` says so. Its topics are read and said on
/// `topics`, by `time`; its asks (`mind/moment`, `skills/run`) and their
/// claims go on `asks`, on the host's clock, as every actor's server judges
/// a request by its own clock. `note` is told what is worth a line in the
/// journal: decisions and failures, never words. `local` is the lamp's local
/// time, for the people's kept rules about the time of day
/// (`memory/rules`); without it such a rule holds all day.
pub fn run_on(
    bus: &Bus,
    asks: &Bus,
    local: Option<&LocalTime>,
    note: &dyn Fn(String),
    stop: &dyn Fn() -> bool,
    time: &Time,
) -> io::Result<()> {
    // The people's kept rules about speaking first (`memory/rules`), as the
    // old gate obeyed them: the hello and the lamp's own ideas, never a
    // reminder.
    let mut rules_in = bus.subscribe(pai_msgs::Rules::TOPIC, "policy_choice")?;
    let mut kept = crate::rules::Kept::default();
    // The skills' impulses and the lamp's own needs' (`mood/impulses`, the
    // same type): each topic's set replaces only its own.
    let mut sources = Vec::new();
    for topic in [SkillImpulses::TOPIC, MOOD_IMPULSES] {
        sources.push((
            bus.subscribe(topic, "policy_choice")?,
            None::<(u64, SkillImpulses)>,
        ));
    }
    let mut world = bus.subscribe("world/state", "policy_choice")?;
    // The gate (contract 0.2: it starts shut, so nothing goes until it is
    // heard; each is renewed every second and taken as unheard when stale).
    let mut senses = bus.subscribe("gate/senses", "policy_choice")?;
    let mut hold = bus.subscribe("gate/hold", "policy_choice")?;
    let mut senses_at = None::<(u64, bool)>;
    let mut hold_at = None::<(u64, Vec<String>)>;
    let mut outcomes = bus.subscribe(RobotOutcome::TOPIC, "policy_choice")?;
    // What happened after each act (`pai-learn`): a note only makes the
    // lamp's own starts more careful (`Choice::note`).
    let mut notes = bus.subscribe(pai_msgs::LearnNote::TOPIC, "policy_choice")?;
    // The mind's decisions on a moment name the impulse they word, so the
    // voice's outcome of those words (caused by the decision) is matched.
    let mut minds = bus.subscribe("mind/decision", "policy_choice")?;
    // The stream's steps, and whether each line was for the lamp.
    // Each from its one writer, as the kernel names it: a step or a verdict
    // from any other unit is never carried out.
    let mut thought = steps_reader(bus)?;
    let mut verdicts = one_writer(
        bus,
        pai_msgs::CallVerdict::TOPIC,
        pai_msgs::CallVerdict::TYPE,
        pai_msgs::CallVerdict::WRITERS,
    )?;
    let mut lines = std::collections::VecDeque::<(String, bool)>::new();
    // Steps read, in order, with when: one waits a moment for the verdict on
    // the line it answers, and those after it wait their turn.
    let mut read = std::collections::VecDeque::<(pai_msgs::ThoughtStep, u64)>::new();
    let mut decisions = bus.publisher_declared(
        ChoiceDecision::TOPIC,
        &pai_msgs::Decision::declaration(),
        SOURCE,
    )?;
    // On the host's clock, as its claim is: `pai-light` judges it by its
    // own, the host's, on a scene too.
    let mut lights = asks.publisher_declared(
        pai_msgs::LightRequest::TOPIC,
        &pai_msgs::LightRequest::declaration(),
        SOURCE,
    )?;
    let (answers_in, answers) = mpsc::channel();
    if time.other {
        decisions.stamp_monotonic_clock();
    }
    let mind = caller(asks.clone(), answers_in.clone());
    let skills = caller(asks.clone(), answers_in.clone());
    let actors = actor(asks.clone(), answers_in);
    let mut steps = crate::steps::Steps::new();
    let mut choice = Choice::new();
    let mut world_at = None::<u64>;
    while !stop() {
        let now = (time.monotonic_us)();
        let mut changed = false;
        for (subscriber, held) in &mut sources {
            if let Some(read) = newest::<SkillImpulses>(subscriber, note) {
                *held = Some((now, read));
                changed = true;
            } else if held
                .as_ref()
                .is_some_and(|(at, _)| now.saturating_sub(*at) > STALE_US)
            {
                *held = None;
                changed = true;
            }
        }
        if changed {
            // Only what is owed to a person goes this way (a reminder, a
            // timer, a task's news). The lamp's own ideas and the hello are
            // the stream's to start now (the Dec 22 design: it decides
            // when, and its steps are carried out in `crate::steps`), so
            // they are read and never let through.
            let all = SkillImpulses {
                impulses: sources
                    .iter()
                    .flat_map(|(_, held)| held.iter().flat_map(|(_, set)| set.impulses.clone()))
                    .filter(|impulse| impulse.kind == super::Kind::Owed)
                    .collect(),
            };
            choice.impulses(now, &all);
        }
        if let Some(read) = newest::<Value>(&mut world, note) {
            choice.world(Opening::from_world(&read));
            // What the kept world view says was done: an owed impulse is
            // confirmed said from it too, if its outcome event was lost.
            for done in super::said_in_world(&read) {
                choice.outcome(now, &done);
            }
            world_at = Some(now);
        } else if world_at.is_some_and(|at| now.saturating_sub(at) > STALE_US) {
            choice.world(Opening::default());
            world_at = None;
        }
        if let Some(read) = newest::<Value>(&mut senses, note) {
            senses_at = Some((now, read["open"] == true));
        }
        if let Some(read) = newest::<Value>(&mut hold, note) {
            let scopes = read["scopes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|scope| scope.as_str().map(str::to_owned))
                .collect();
            hold_at = Some((now, scopes));
        }
        if let Some(rules) = newest::<pai_msgs::Rules>(&mut rules_in, note) {
            kept.set(rules);
        }
        let unix_ms = (time.wall_ms)();
        let offset = local.map(|local| local.offset_minutes_at(unix_ms));
        let quiet = matches!(
            choice.opening().open,
            Some(super::Open::Settled | super::Open::Arrived | super::Open::Away)
        );
        choice.rules(
            kept.hold(crate::rules::Kind::Hello, unix_ms, offset, quiet),
            kept.hold(crate::rules::Kind::Unprompted, unix_ms, offset, quiet),
        );
        let fresh = |at: u64| now.saturating_sub(at) <= STALE_US;
        choice.gate(match (&senses_at, &hold_at) {
            (Some((at, open)), Some((held_at, scopes))) if fresh(*at) && fresh(*held_at) => {
                super::Gate {
                    senses_open: Some(*open),
                    hold: scopes.clone(),
                }
            }
            _ => super::Gate::default(),
        });
        while let Ok(Some(message)) = minds.recv(Duration::ZERO) {
            if let Ok(decision) = serde_json::from_slice::<Value>(&message.payload) {
                choice.mind_decided(&decision);
            }
        }
        while let Ok(Some(message)) = outcomes.recv(Duration::ZERO) {
            if let Ok(outcome) = serde_json::from_slice::<RobotOutcome>(&message.payload) {
                // The contract's four (`pai_msgs::Went`); one not known is
                // taken as done, as before it was read.
                let went = match outcome.outcome.as_str() {
                    "dropped" => pai_msgs::Went::Dropped,
                    "failed" => pai_msgs::Went::Failed,
                    "cut" => pai_msgs::Went::Cut,
                    _ => pai_msgs::Went::Did,
                };
                let passed = steps.outcome(&outcome.ask, &went);
                if passed > 0 {
                    note(format!(
                        "thought/step {}: the move went {}, the {passed} after it passed over",
                        outcome.ask, outcome.outcome
                    ));
                }
                choice.outcome(now, &outcome);
            }
        }
        let mut noted = Vec::new();
        while let Ok(Some(message)) = notes.recv(Duration::ZERO) {
            match message.parse::<pai_msgs::LearnNote>() {
                Ok(learned) if learned.check().is_ok() => noted.extend(choice.note(now, &learned)),
                Ok(_) => note("learn/notes: a note out of its bounds, passed over".into()),
                Err(error) => note(format!("learn/notes not read: {error}")),
            }
        }
        let mut acts = noted;
        while let Ok(answer) = answers.try_recv() {
            match answer {
                Answer::Mind { asked, reply } => match reply {
                    MindReply::Taken(taken) => {
                        acts.extend(choice.mind_answered(now, &asked, Some(&taken)));
                    }
                    MindReply::Away => acts.extend(choice.mind_answered(now, &asked, None)),
                    MindReply::Unknown => {
                        note(format!(
                            "mind/moment: no answer for {asked:?}: taken as begun"
                        ));
                        choice.mind_unknown(now, &asked);
                    }
                },
                Answer::Skill {
                    impulse,
                    accepted,
                    why,
                } => {
                    if !accepted {
                        note(format!("skills/run refused {impulse}: {why}"));
                        choice.skill_refused(now, &impulse);
                    }
                }
                Answer::Act { id, accepted, why } => {
                    if !accepted {
                        note(format!("thought/step {id}: refused ({why})"));
                        steps.outcome(&id, &pai_msgs::Went::Dropped);
                    }
                }
            }
        }
        while let Ok(Some(message)) = verdicts.recv(Duration::ZERO) {
            if let Ok(verdict) = message.parse::<pai_msgs::CallVerdict>() {
                lines.retain(|(id, _)| *id != verdict.line);
                lines.push_back((verdict.line, verdict.called.open));
                while lines.len() > VERDICTS_KEPT {
                    lines.pop_front();
                }
            }
        }
        // What holds the stream's acts now: the gate, the world view's holds
        // and the people's kept rules, as the impulse path reads them
        // (`decide`).
        let step_gate = crate::steps::Gate {
            senses_open: senses_at
                .as_ref()
                .filter(|(at, _)| now.saturating_sub(*at) <= STALE_US)
                .map(|(_, open)| *open),
            hold: hold_at
                .as_ref()
                .filter(|(at, _)| now.saturating_sub(*at) <= STALE_US)
                .map(|(_, scopes)| pai_msgs::GateHold {
                    scopes: scopes.clone(),
                    why: None,
                }),
            world_holds: (choice.opening().holds.iter())
                .map(|(scope, _)| scope.clone())
                .collect(),
            rule_holds_own: choice.opening().rule_holds_own,
        };
        while let Ok(Some(message)) = thought.recv(Duration::ZERO) {
            match message.parse::<pai_msgs::ThoughtStep>() {
                Ok(step) if step.check().is_ok() => read.push_back((step, now)),
                Ok(_) => {
                    note("thought/step: a step out of its bounds, passed over".into());
                }
                Err(error) => note(format!("thought/step not read: {error}")),
            }
        }
        let judged = |line: &str| lines.iter().any(|(id, _)| id == line);
        while read.front().is_some_and(|(step, read_us)| {
            !crate::steps::awaits_verdict(step, &judged, *read_us, now)
        }) {
            let Some((step, _)) = read.pop_front() else {
                break;
            };
            let gate = step_gate.clone();
            let for_lamp = |line: &str| lines.iter().any(|(id, open)| id == line && *open);
            for taken in steps.step(&step, &gate, &for_lamp, now) {
                let ask = match taken {
                    crate::steps::Taken::Passed { kind, why } => {
                        note(format!(
                            "thought/step {}: {kind} passed over ({why})",
                            step.id
                        ));
                        continue;
                    }
                    crate::steps::Taken::Follows { kind } => {
                        note(format!(
                            "thought/step {}: {kind} follows the step's move before it",
                            step.id
                        ));
                        continue;
                    }
                    crate::steps::Taken::Asked(ask) => ask,
                };
                match ask {
                    crate::steps::Ask::Light {
                        id,
                        cause,
                        light,
                        back,
                    } => {
                        // An event the ring arbitrates: the newest light
                        // stands, so the light is free once it is sent.
                        steps.outcome(&id, &pai_msgs::Went::Did);
                        if let Err(error) =
                            light_request(&id, &cause, light, back).and_then(|request| {
                                lights.publish_json(pai_ipc::monotonic_us(), &request)
                            })
                        {
                            note(format!("thought/step {id}: light not sent: {error}"));
                        }
                    }
                    crate::steps::Ask::Task { id, .. } => {
                        // Not yet carried here: a task is prepared and
                        // confirmed with `pai-tasks` first, agreed on #11876.
                        steps.outcome(&id, &pai_msgs::Went::Did);
                        note(format!("thought/step {id}: a task, not carried yet"));
                    }
                    ask => {
                        let opening = choice.opening().open.map_or("settled", |open| open.name());
                        let _ = actors.send((ask, opening));
                    }
                }
            }
        }
        // The moving step's next move, a beat after the one before ended.
        if let Some(ask) = steps.due(&step_gate, now) {
            note(format!("thought/step {}: the next move goes", ask.id()));
            let opening = choice.opening().open.map_or("settled", |open| open.name());
            let _ = actors.send((ask, opening));
        }
        acts.extend(choice.step(now));
        for act in acts {
            match act {
                Act::Decided(decision) => {
                    note(format!(
                        "{} {}: {} ({}) at {}",
                        decision.skill,
                        decision.impulse,
                        decision.choice,
                        decision.why,
                        decision.opening
                    ));
                    if let Err(error) = decisions.publish_json(now, &decision) {
                        note(format!("policy/decisions not written: {error}"));
                    }
                }
                Act::AskMind {
                    impulses,
                    opening,
                    deadline_ms,
                } => {
                    let _ = mind.send(Ask::Mind {
                        impulses,
                        opening,
                        deadline_ms,
                        queued: Instant::now(),
                    });
                }
                Act::RunSkill {
                    skill,
                    impulse,
                    plain,
                } => {
                    let _ = skills.send(Ask::Skill {
                        skill,
                        impulse,
                        plain,
                    });
                }
            }
        }
        thread::sleep(TICK);
    }
    Ok(())
}

/// The newest message waiting on a kept topic, read as `T`.
fn newest<T: serde::de::DeserializeOwned>(
    subscriber: &mut Subscriber,
    note: &dyn Fn(String),
) -> Option<T> {
    let mut newest = None;
    while let Ok(Some(message)) = subscriber.recv(Duration::ZERO) {
        match serde_json::from_slice::<T>(&message.payload) {
            Ok(value) => newest = Some(value),
            Err(error) => note(format!("{} not read: {error}", subscriber.topic())),
        }
    }
    newest
}

/// The stream's steps, from `pai-thought` alone (`ThoughtStep::WRITERS`).
fn steps_reader(bus: &Bus) -> io::Result<Subscriber> {
    use pai_msgs::ThoughtStep;
    one_writer(
        bus,
        ThoughtStep::TOPIC,
        ThoughtStep::TYPE,
        ThoughtStep::WRITERS,
    )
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
    bus.subscribe_from(topic, "policy_choice", type_name, writers)
}

#[cfg(not(target_os = "linux"))]
fn one_writer(
    bus: &Bus,
    topic: &str,
    type_name: &str,
    _writers: &'static [pai_bus::Writer],
) -> io::Result<Subscriber> {
    bus.subscribe_typed(topic, "policy_choice", type_name)
}

/// A step's claim: the lamp's own act, at `skill`, on the host's clock as
/// every actor judges a claim, for as long as [`crate::steps::HOLDS_US`].
fn own_claim() -> pai_msgs::Claim {
    pai_msgs::Claim {
        source: "pai-choice".into(),
        priority: pai_msgs::Priority::Skill,
        clock_id: pai_bus::kernel_boot_id().unwrap_or("host").to_owned(),
        until_us: pai_ipc::monotonic_us() + crate::steps::HOLDS_US,
    }
}

/// A step's light as `light/request`, checked as the ring checks it. One
/// given `back` is asked again with its time already passed, which gives
/// the ring back to what it shows by itself.
fn light_request(
    id: &str,
    cause: &str,
    light: serde_json::Map<String, Value>,
    back: bool,
) -> io::Result<pai_msgs::LightRequest> {
    let bad = |error: String| io::Error::new(io::ErrorKind::InvalidData, error);
    let mut claim = own_claim();
    let asked = if back {
        // Given back with no id of its own (`pai-light`: "a light given back
        // without one ends the ask it gives back"): the light it ends says
        // how it went, and the give-back is no ask of its own, so it is
        // never told as a dropped light.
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
/// What became of each goes back as an [`Answer::Act`]; how it went comes on
/// `robot/outcome`.
fn actor(bus: Bus, answers: Sender<Answer>) -> Sender<(crate::steps::Ask, &'static str)> {
    let (asks_in, asks) = mpsc::channel::<(crate::steps::Ask, &'static str)>();
    let _ = thread::Builder::new()
        .name("choice-acts".into())
        .spawn(move || {
            let mut body = None::<Client>;
            let mut skills = None::<Client>;
            let mut mind = None::<Client>;
            for (ask, opening) in asks {
                let id = ask.id().to_owned();
                let clients = Clients {
                    body: &mut body,
                    skills: &mut skills,
                    mind: &mut mind,
                };
                let (accepted, why) = act(&bus, clients, ask, opening);
                if answers.send(Answer::Act { id, accepted, why }).is_err() {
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

/// One act asked of its actor at `opening`: taken, or refused with a short
/// code.
fn act(bus: &Bus, clients: Clients<'_>, ask: crate::steps::Ask, opening: &str) -> (bool, String) {
    use crate::steps::Ask;
    match ask {
        Ask::Move { id, cause, name } => {
            let asked = json!({"id": id, "cause": cause, "claim": own_claim(), "move": name});
            let reply = held(clients.body, || {
                Client::new(bus, "body/move", "pai_msgs/BodyMove", SOURCE)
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
            let asked = json!({"impulses": [], "opening": opening,
                "deadline_ms": TALK_WITHIN_MS, "talk": talk});
            let limit = Duration::from_millis(TALK_WITHIN_MS + super::MIND_ANSWER_GRACE_MS);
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
        // The light is sent on the loop's own thread, and tasks aren't
        // carried here yet.
        Ask::Light { .. } | Ask::Task { .. } => (false, "not_here".into()),
    }
}

/// A thread that makes one service's calls in turn.
fn caller(bus: Bus, answers: Sender<Answer>) -> Sender<Ask> {
    let (asks_in, asks) = mpsc::channel::<Ask>();
    let _ = thread::Builder::new()
        .name("choice-calls".into())
        .spawn(move || call_each(&bus, asks, &answers));
    asks_in
}

fn call_each(bus: &Bus, asks: Receiver<Ask>, answers: &Sender<Answer>) {
    let mut mind = None::<Client>;
    let mut skills = None::<Client>;
    for ask in asks {
        let call_id = call_id();
        let answer = match ask {
            Ask::Mind {
                impulses,
                opening,
                deadline_ms,
                queued,
            } => {
                let reply = ask_mind(bus, &mut mind, &call_id, &opening, &impulses, {
                    let window = Duration::from_millis(deadline_ms.min(MIND_BEGINS_WITHIN_MS));
                    window.saturating_sub(queued.elapsed())
                });
                Answer::Mind {
                    asked: impulses,
                    reply,
                }
            }
            Ask::Skill {
                skill,
                impulse,
                plain,
            } => {
                // An ask to an actor (the contract's "an ask, a claim, an
                // outcome"): its id, its cause (the impulse) and today's
                // claim, at the priority of what the choice lets through.
                let now = pai_ipc::monotonic_us();
                let claim = pai_msgs::Claim {
                    source: SOURCE.into(),
                    priority: pai_msgs::Priority::Skill,
                    // The host's boot, as every part on one lamp names its
                    // clock (the mind's too), or `host` where none is known.
                    clock_id: pai_bus::kernel_boot_id().unwrap_or("host").to_owned(),
                    until_us: now + pai_msgs::Claim::MOST_US,
                };
                let body = json!({"id": call_id, "cause": impulse, "claim": claim,
                    "skill": skill, "impulse": impulse, "args": {"plain": plain}});
                let reply = held(&mut skills, || skills_client(bus))
                    .and_then(|client| client.call(&call_id, &body, SKILL_WAIT));
                let (accepted, why) = match reply {
                    Ok(reply) if reply["accepted"] == true => (true, String::new()),
                    Ok(reply) => (false, reply["why"].as_str().unwrap_or("refused").to_owned()),
                    Err(error) => {
                        skills = None;
                        (false, error.to_string())
                    }
                };
                Answer::Skill {
                    impulse,
                    accepted,
                    why,
                }
            }
        };
        if answers.send(answer).is_err() {
            return;
        }
    }
}

/// One ask of `mind/moment`, with `left` of its window. The body's deadline
/// is what is left of the window as the ask is sent, and the mind counts it
/// from the bus's stamp on the ask, so the choice and the mind keep one
/// deadline. The answer comes by then. A first ask never sent, or refused
/// unread, is a mind not there. Once it was sent, only an answer from the
/// mind that had it settles it: see [`ask_again`].
fn ask_mind(
    bus: &Bus,
    slot: &mut Option<Client>,
    call_id: &str,
    opening: &str,
    impulses: &[String],
    left: Duration,
) -> MindReply {
    let left_ms = left.as_millis() as u64;
    if left_ms == 0 {
        // Its window passed while it waited here: never sent, never begun.
        return MindReply::Taken(Vec::new());
    }
    let body = json!({"impulses": impulses, "opening": opening, "deadline_ms": left_ms});
    let limit = left + Duration::from_millis(super::MIND_ANSWER_GRACE_MS);
    match held(slot, || mind_client(bus)).and_then(|c| c.call(call_id, &body, limit)) {
        Ok(reply) => MindReply::Taken(taken_of(&reply)),
        Err(error) => {
            // A failed call leaves the client in doubt: a new one next time.
            *slot = None;
            match mind_error(&error) {
                MindError::NotSent => MindReply::Away,
                MindError::Lost => ask_again(bus, slot, call_id, opening),
            }
        }
    }
}

/// A sent ask whose answer was lost, asked again under the same call id. The
/// mind may have begun the words before it stopped or the answer went
/// astray, so only what that same mind answered settles it: the bus gives
/// back what its server kept under the id, or the answer still to come. The
/// second ask names no impulse, so any other server (a mind restarted since,
/// with fresh tables, or one that never had the first) refuses it unread,
/// as `MindMomentRequest::check` refuses an empty list, and begins nothing.
/// Anything but that answer, a refusal or no server included, is unknown,
/// never a mind not there: the first ask was sent.
fn ask_again(bus: &Bus, slot: &mut Option<Client>, call_id: &str, opening: &str) -> MindReply {
    let body = json!({"impulses": [], "opening": opening, "deadline_ms": 1});
    let limit = Duration::from_millis(super::MIND_ASK_AGAIN_MS);
    match held(slot, || mind_client(bus)).and_then(|c| c.call(call_id, &body, limit)) {
        Ok(reply) => MindReply::Taken(taken_of(&reply)),
        Err(_) => {
            *slot = None;
            MindReply::Unknown
        }
    }
}

/// The impulses an answer of the mind says it took.
fn taken_of(reply: &Value) -> Vec<String> {
    reply["taken"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect()
}

/// What a failed ask of the mind says of the words.
#[derive(Debug, PartialEq)]
enum MindError {
    /// Never sent (no server, or a socket not its server's), or refused
    /// before the mind read it: nothing was begun.
    NotSent,
    /// Sent, and no answer had: the mind may have begun the words.
    Lost,
}

fn mind_error(error: &io::Error) -> MindError {
    match error.kind() {
        io::ErrorKind::NotConnected | io::ErrorKind::PermissionDenied => MindError::NotSent,
        // The door's own refusals, before the mind was asked.
        io::ErrorKind::Other if matches!(error.to_string().as_str(), "bad_request" | "busy") => {
            MindError::NotSent
        }
        _ => MindError::Lost,
    }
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

/// `mind/moment` is private, as `skills/run` is: where the lamp's user `pai`
/// is (every lamp), only pai-mind's answer is taken, as the kernel names it
/// (it runs as root). Elsewhere, and off Linux, where no kernel names a
/// server, it is a private call to the one server bound. Off Linux only a
/// private door names its caller, by its reply socket: a public ask was
/// refused there as `not allowed`.
fn mind_client(bus: &Bus) -> io::Result<Client> {
    const MIND: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-mind.service", "root")];
    pai_ipc::private_call::client(bus, MIND_MOMENT_SERVICE, MIND_MOMENT_TYPE, SOURCE, MIND)
}

/// `skills/run` is private: where the lamp's user `pai` is (every lamp),
/// only pai-skills' answer is taken, as the kernel names it. The virtual
/// lamp's container and a test machine have no such user, and off Linux no
/// kernel names a server: there it is a private call to the one server bound
/// (`pai_ipc::private_call::client`).
fn skills_client(bus: &Bus) -> io::Result<Client> {
    const SKILLS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-skills.service", "pai")];
    pai_ipc::private_call::client(bus, SKILLS_RUN_SERVICE, SKILLS_RUN_TYPE, SOURCE, SKILLS)
}

/// A tag of this process's start: its wall-clock milliseconds in hex, so
/// an id made after a restart is never one made before it.
pub fn start_tag() -> &'static str {
    static TAG: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TAG.get_or_init(|| {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        format!("{ms:x}-{:x}", std::process::id())
    })
}

/// A call's id: never made twice, by either service's thread, across this
/// process's restarts too (contract 0.2): a server answers a repeated call id
/// from what it kept.
pub fn call_id() -> String {
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    format!("choice-{}-{n}", start_tag())
}

#[cfg(test)]
mod step_lights {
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
        let back = light_request("s2-0", "s2", warm(), true).unwrap();
        assert_eq!(back.id, None);
        assert_eq!(back.cause, None);
        assert!(back.claim.until_us <= pai_ipc::monotonic_us());
        assert_eq!(back.claim.source, "pai-choice");
    }
}

#[cfg(test)]
mod step_writers {
    use super::*;
    use pai_msgs::ThoughtStep;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    /// The choice takes a step from `pai-thought` alone and a verdict from
    /// `pai-call` alone, by the kernel's names: a step another unit writes on
    /// `thought/step` is never read, so none of its actions is carried out.
    #[test]
    fn a_step_from_another_unit_is_never_carried_out() {
        assert_eq!(
            ThoughtStep::WRITERS,
            &[pai_bus::Writer::new("pai-thought.service", "root")]
        );
        assert_eq!(
            pai_msgs::CallVerdict::WRITERS,
            &[pai_bus::Writer::new("pai-call.service", "pai")]
        );
        let root = std::path::PathBuf::from(format!("/tmp/lpw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root)
            .unwrap()
            .rescan_every(Duration::from_millis(5));
        let as_thought = Arc::new(AtomicBool::new(false));
        let naming = Arc::clone(&as_thought);
        // The reader `run_on` opens, its senders named as a test may name them.
        let mut reader = bus
            .subscribe_from_naming(
                ThoughtStep::TOPIC,
                "policy_choice",
                ThoughtStep::TYPE,
                ThoughtStep::WRITERS,
                Box::new(move |_| {
                    let unit = if naming.load(Ordering::Acquire) {
                        "pai-thought.service"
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
            .publisher_declared(ThoughtStep::TOPIC, &ThoughtStep::declaration(), "thought")
            .unwrap();
        let step = |id: &str| ThoughtStep {
            id: id.into(),
            at_us: 1,
            cause: pai_msgs::StepCause::Change,
            cause_id: None,
            answers: pai_msgs::StepAnswers::default(),
            actions: serde_json::from_value(json!([{"kind": "body", "what": "nod"}])).unwrap(),
        };
        writer
            .publish_json(pai_ipc::monotonic_us(), &step("forged"))
            .unwrap();
        assert!(
            reader.recv(Duration::from_millis(500)).unwrap().is_none(),
            "a step from pai-skills was read"
        );
        as_thought.store(true, Ordering::Release);
        writer
            .publish_json(pai_ipc::monotonic_us(), &step("real"))
            .unwrap();
        let read = reader
            .recv(Duration::from_millis(500))
            .unwrap()
            .expect("pai-thought's step");
        let read = read.parse::<ThoughtStep>().unwrap();
        assert_eq!(read.id, "real");
        let mut steps = crate::steps::Steps::new();
        let gate = crate::steps::Gate {
            senses_open: Some(true),
            hold: Some(pai_msgs::GateHold {
                scopes: vec![],
                why: None,
            }),
            ..crate::steps::Gate::default()
        };
        assert_eq!(steps.step(&read, &gate, &|_| false, 0).len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod mind_asks {
    use super::*;
    use pai_bus::{Writer, caller::Caller, service::Server};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };

    fn bus(name: &str) -> (Bus, std::path::PathBuf) {
        let root = std::path::PathBuf::from(format!("/tmp/lpm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root)
            .unwrap()
            .rescan_every(Duration::from_millis(5));
        (bus, root)
    }

    /// How the stand-in mind behaves with the asks it reads.
    #[derive(Clone, Copy)]
    enum Acts {
        /// Answers each ask, taking all it names, this long after reading it.
        After(Duration),
        /// Never answers.
        Never,
        /// Stops once it has read the first ask, with no answer: its socket
        /// goes.
        Vanishes,
        /// Stops once it has read the first ask, and a fresh mind binds in
        /// its place, with fresh tables, and answers every ask at once with
        /// nothing taken.
        Restarts,
    }

    fn bind(bus: &Bus) -> Server {
        Server::bind_private_for_test(
            bus,
            MIND_MOMENT_SERVICE,
            MIND_MOMENT_TYPE,
            "mind",
            &[Writer::new("pai-test.service", "root")],
            Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-test.service".into()),
            },
        )
        .unwrap()
    }

    /// The mind's door, as `pai-mind` keeps it: an ask that isn't a
    /// `MindMomentRequest` (an empty list of impulses) is refused unread.
    fn read(
        server: &mut Server,
        request: pai_bus::service::Request,
        refused: &AtomicUsize,
    ) -> Option<pai_bus::service::Request> {
        let asked = serde_json::from_value::<pai_msgs::MindMomentRequest>(request.body.clone());
        if asked.is_ok_and(|asked| asked.check().is_ok()) {
            return Some(request);
        }
        refused.fetch_add(1, Ordering::Relaxed);
        server.reply(request, Err("bad_request".into())).unwrap();
        None
    }

    /// A stand-in mind acting as `acts` says, counting the asks its handler
    /// was given, and those its door refused.
    fn mind(
        bus: &Bus,
        acts: Acts,
        stop: Arc<AtomicBool>,
    ) -> (thread::JoinHandle<()>, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        let mut server = bind(bus);
        let handled = Arc::new(AtomicUsize::new(0));
        let refused = Arc::new(AtomicUsize::new(0));
        let (count, door) = (handled.clone(), refused.clone());
        let bus = bus.clone();
        let thread = thread::spawn(move || {
            let mut held = Vec::new();
            while !stop.load(Ordering::Relaxed) {
                if let Ok(Some(request)) = server.recv(Duration::from_millis(10))
                    && let Some(request) = read(&mut server, request, &door)
                {
                    count.fetch_add(1, Ordering::Relaxed);
                    match acts {
                        Acts::Vanishes => return,
                        Acts::Restarts => {
                            drop(request);
                            drop(server);
                            server = bind(&bus);
                            while !stop.load(Ordering::Relaxed) {
                                if let Ok(Some(request)) = server.recv(Duration::from_millis(10))
                                    && let Some(request) = read(&mut server, request, &door)
                                {
                                    count.fetch_add(1, Ordering::Relaxed);
                                    let body = json!({"taken": [], "said": false});
                                    server.reply(request, Ok(body)).unwrap();
                                }
                            }
                            return;
                        }
                        _ => held.push((Instant::now(), request)),
                    }
                }
                if let Acts::After(after) = acts {
                    while held.first().is_some_and(|(at, _)| at.elapsed() >= after) {
                        let (_, request) = held.remove(0);
                        let taken = request.body["impulses"].clone();
                        // A private door answers every ask joined under the
                        // id: one whose caller gave up and went is its own
                        // loss, as pai-mind logs it and goes on.
                        let _ = server.reply(request, Ok(json!({"taken": taken, "said": true})));
                    }
                }
            }
        });
        (thread, handled, refused)
    }

    fn ask(bus: &Bus, left: Duration) -> MindReply {
        let mut slot = None;
        let impulses = ["welcome-1".to_owned()];
        ask_mind(bus, &mut slot, &call_id(), "arrived", &impulses, left)
    }

    #[test]
    fn an_answer_lost_on_its_way_is_asked_again_under_its_call_id_and_taken() {
        let (bus, root) = bus("again");
        let stop = Arc::new(AtomicBool::new(false));
        // Answered after the first call gave up (100 ms and the grace).
        let late = Duration::from_millis(100 + super::super::MIND_ANSWER_GRACE_MS + 200);
        let (server, handled, _) = mind(&bus, Acts::After(late), stop.clone());
        let reply = ask(&bus, Duration::from_millis(100));
        stop.store(true, Ordering::Relaxed);
        server.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(reply, MindReply::Taken(vec!["welcome-1".into()]));
        // One moment: the second ask joined the first, never a second moment.
        assert_eq!(handled.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn an_answer_never_had_is_unknown_never_nothing_taken() {
        let (bus, root) = bus("never");
        let stop = Arc::new(AtomicBool::new(false));
        let (server, handled, _) = mind(&bus, Acts::Never, stop.clone());
        let reply = ask(&bus, Duration::from_millis(100));
        stop.store(true, Ordering::Relaxed);
        server.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(reply, MindReply::Unknown);
        assert_eq!(handled.load(Ordering::Relaxed), 1);
    }

    /// The mind had the ask, maybe began the words, and stopped before it
    /// answered: gone, or bound again with fresh tables. Neither is a mind
    /// that declined, so no plain way may follow (Core Loop's P1 on #11915).
    #[test]
    fn a_mind_gone_or_restarted_after_it_had_the_ask_is_unknown_never_away() {
        for (name, acts) in [("vanish", Acts::Vanishes), ("restart", Acts::Restarts)] {
            let (bus, root) = bus(name);
            let stop = Arc::new(AtomicBool::new(false));
            let (server, handled, refused) = mind(&bus, acts, stop.clone());
            let reply = ask(&bus, Duration::from_millis(100));
            stop.store(true, Ordering::Relaxed);
            server.join().unwrap();
            let _ = std::fs::remove_dir_all(&root);
            assert_eq!(reply, MindReply::Unknown, "{name}");
            // The fresh mind was never handed an ask: the second names no
            // impulse, and its door refused it unread.
            assert_eq!(handled.load(Ordering::Relaxed), 1, "{name}");
            if name == "restart" {
                assert_eq!(
                    refused.load(Ordering::Relaxed),
                    1,
                    "the fresh door's refusal"
                );
            }
        }
    }

    #[test]
    fn no_mind_is_away_and_a_window_gone_in_the_queue_is_never_sent() {
        let (bus, root) = bus("away");
        assert_eq!(ask(&bus, Duration::from_millis(100)), MindReply::Away);
        let stop = Arc::new(AtomicBool::new(false));
        let (server, handled, _) = mind(&bus, Acts::After(Duration::ZERO), stop.clone());
        assert_eq!(ask(&bus, Duration::ZERO), MindReply::Taken(Vec::new()));
        thread::sleep(Duration::from_millis(50));
        stop.store(true, Ordering::Relaxed);
        server.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(handled.load(Ordering::Relaxed), 0);
    }
}
