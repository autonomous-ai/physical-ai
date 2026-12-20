//! The choice on the bus: it reads `skills/impulses`, `world/state` and
//! `robot/outcome`, publishes `policy/decisions`, and asks `mind/moment` and
//! `skills/run`, each on a thread of its own so that a slow answer never
//! holds the next decision. It runs in pai-policy's process for as long as
//! the process does; with no impulse raised it only listens.

use super::{
    Act, Choice, ChoiceDecision, MIND_BEGINS_WITHIN_MS, Opening, RobotOutcome, SkillImpulses,
};
use pai_bus::{Bus, Subscriber, service::Client};
use pai_local_time::LocalTime;
use serde_json::{Value, json};
use std::{
    io,
    sync::Arc,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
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

/// What a call's thread sends back.
enum Answer {
    Mind {
        asked: Vec<String>,
        taken: Option<Vec<String>>,
    },
    Skill {
        impulse: String,
        accepted: bool,
        why: String,
    },
}

enum Ask {
    Mind {
        impulses: Vec<String>,
        opening: String,
        deadline_ms: u64,
    },
    Skill {
        skill: String,
        impulse: String,
        plain: bool,
    },
}

/// Starts the choice on a thread of its own. `note` is told what is worth
/// a line in the journal: decisions and failures, never words.
/// `local` is the lamp's local time, for the people's kept rules about the
/// time of day (`memory/rules`); without it such a rule holds all day.
pub fn spawn(
    bus: Bus,
    local: Option<Arc<LocalTime>>,
    note: impl Fn(String) + Send + 'static,
) -> io::Result<thread::JoinHandle<()>> {
    thread::Builder::new().name("choice".into()).spawn(move || {
        // A failed start is tried again: the choice never stops for good
        // while its process runs.
        loop {
            if let Err(error) = run(&bus, local.as_deref(), &note, &|| false) {
                note(format!(
                    "the choice stopped, starting again in 5 s: {error}"
                ));
            }
            thread::sleep(Duration::from_secs(5));
        }
    })
}

/// The loop, until `stop` says so.
pub fn run(
    bus: &Bus,
    local: Option<&LocalTime>,
    note: &dyn Fn(String),
    stop: &dyn Fn() -> bool,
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
    // The mind's decisions on a moment name the impulse they word, so the
    // voice's outcome of those words (caused by the decision) is matched.
    let mut minds = bus.subscribe("mind/decision", "policy_choice")?;
    let mut decisions = bus.publisher_declared(
        ChoiceDecision::TOPIC,
        &pai_msgs::Decision::declaration(),
        SOURCE,
    )?;
    let (answers_in, answers) = mpsc::channel();
    let mind = caller(bus.clone(), answers_in.clone());
    let skills = caller(bus.clone(), answers_in);
    let mut choice = Choice::new();
    let mut world_at = None::<u64>;
    while !stop() {
        let now = pai_ipc::monotonic_us();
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
            let all = SkillImpulses {
                impulses: sources
                    .iter()
                    .flat_map(|(_, held)| held.iter().flat_map(|(_, set)| set.impulses.clone()))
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
        let unix_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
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
                choice.outcome(now, &outcome);
            }
        }
        let mut acts = Vec::new();
        while let Ok(answer) = answers.try_recv() {
            match answer {
                Answer::Mind { asked, taken } => {
                    acts.extend(choice.mind_answered(now, &asked, taken.as_deref()));
                }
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
            }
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
            } => {
                let body =
                    json!({"impulses": impulses, "opening": opening, "deadline_ms": deadline_ms});
                // The mind's answer is read a while past its deadline: to
                // words the voice took too late it answers once it has
                // stopped them. A timeout is a mind too slow (nothing taken),
                // never one away: only a call that fails is.
                let limit = Duration::from_millis(
                    deadline_ms.min(MIND_BEGINS_WITHIN_MS) + super::MIND_ANSWER_GRACE_MS,
                );
                let reply = held(&mut mind, || mind_client(bus))
                    .and_then(|client| client.call(&call_id, &body, limit));
                let taken = match reply {
                    Ok(reply) => Some(
                        reply["taken"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|id| id.as_str().map(str::to_owned))
                            .collect(),
                    ),
                    Err(error) => {
                        // A failed call leaves the client in doubt: a new one next time.
                        mind = None;
                        (error.kind() == io::ErrorKind::TimedOut).then(Vec::new)
                    }
                };
                Answer::Mind {
                    asked: impulses,
                    taken,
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

/// `mind/moment`: public, as pai-mind serves it.
fn mind_client(bus: &Bus) -> io::Result<Client> {
    Client::new(bus, MIND_MOMENT_SERVICE, MIND_MOMENT_TYPE, SOURCE)
}

/// `skills/run` is private: where the lamp's user `pai` is (every lamp),
/// only pai-skills' answer is taken, as the kernel names it. The virtual
/// lamp's container and a test machine have no such user, and off Linux no
/// kernel names a server: there it is a private call to the one server bound.
fn skills_client(bus: &Bus) -> io::Result<Client> {
    #[cfg(target_os = "linux")]
    if pai_bus::caller::uid_named("pai").is_some() {
        const SKILLS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-skills.service", "pai")];
        return Client::new_private_from(bus, SKILLS_RUN_SERVICE, SKILLS_RUN_TYPE, SOURCE, SKILLS);
    }
    Client::new_private(bus, SKILLS_RUN_SERVICE, SKILLS_RUN_TYPE, SOURCE)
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
