//! One-shot body asks. Only the service thread touches RPC, JSON or the
//! outcome publisher. The servo thread takes at most one new ask per step.
use crate::{
    body::Glimpse,
    bus_out::ToldNews,
    clips::{self, Clip},
    moves::{Loaded, MoveTag, Priority, Source},
};
use pai_bus::{Bus, Writer, monotonic_us, service::Server};
use pai_msgs::{Actor, BodyMoveReply, BodyMoveRequest, Claim, GestureState, RobotOutcome, Went};
use serde_json::json;
use std::{
    collections::{HashMap, VecDeque},
    io,
    sync::mpsc,
    thread,
    time::Duration,
};

const SERVICE: &str = BodyMoveRequest::SERVICE;
const TYPE: &str = BodyMoveRequest::STEM;
pub(crate) const CALLERS: &[Writer] = &[
    Writer::new("pai-mind.service", "root"),
    Writer::new("pai-skills.service", "pai"),
];

fn tag(source: Option<Source>) -> Option<MoveTag> {
    source?.claim
}
pub fn expired(source: Option<Source>) -> bool {
    tag(source).is_some_and(|t| t.until_us <= monotonic_us())
}

type Owner = (Priority, Option<Source>);
/// Socket priorities are self-reported. They carry no authority to
/// claim a conversation, safety or person over a service request.
pub fn socket_rank(priority: Priority) -> Priority {
    priority.min(Priority::Skill)
}

/// Keep the existing arbitration untouched between two legacy asks.
pub(crate) fn wins(new: Owner, old: Owner, external: bool) -> Option<bool> {
    match (tag(new.1), tag(old.1)) {
        (None, None) => None,
        (None, Some(_)) => Some(socket_rank(new.0) > old.0),
        (Some(_), None) if external => Some(new.0 > socket_rank(old.0)),
        (Some(_), _) => Some(new.0 > old.0),
    }
}

pub type Move = (&'static Clip, Priority, Source);

fn admitted(
    ask: &BodyMoveRequest,
    moves: &Loaded,
    ticket: u64,
    now: u64,
    unit: Option<&str>,
) -> Option<Move> {
    let c = &ask.claim;
    let permitted = match unit {
        Some("pai-mind.service") => {
            c.priority <= Priority::Conversation
                || (c.priority == Priority::Person && ask.cause.is_some())
        }
        Some("pai-skills.service") => c.priority <= Priority::Skill,
        _ => false,
    };
    if !permitted
        || ask.check().is_err()
        || !pai_msgs::is_code(&c.source)
        || !c.holds_at(pai_bus::kernel_boot_id()?, now)
        || c.until_us - now > Claim::MOST_US
    {
        return None;
    }
    let clip = clips::named(&ask.r#move).or_else(|| moves.named(&ask.r#move))?;
    if crate::idle::is_move(clip) || clip.name == clips::CALLED.name {
        return None;
    }
    let mut source = Source::new(&c.source)?;
    source.claim = Some(MoveTag {
        ticket,
        until_us: c.until_us,
    });
    Some((clip, c.priority, source))
}

#[derive(Clone, Copy)]
struct Motion {
    name: &'static str,
    ticket: Option<u64>,
    since: u64,
}
#[derive(Clone, Copy)]
struct End {
    motion: Motion,
    outcome: Went,
    why: Option<&'static str>,
    by: Option<Source>,
    at: u64,
}

fn reason(why: &str) -> &'static str {
    if why.contains("expired") {
        "expired"
    } else if why.contains("hand") && !why.contains("handed") {
        "hand"
    } else if why.contains("paused") {
        "paused"
    } else if why.contains("asleep") {
        "asleep"
    } else if why.contains("joint could not keep up") {
        "servo"
    } else if why.contains("reach") {
        "reach"
    } else if why.contains("busy") || why.starts_with("ended: by") {
        "outranked"
    } else {
        "held"
    }
}

// Only fixed actor labels cross the bus, never the free-form socket source.
fn holder(why: &str, by: Option<Source>) -> Option<&'static str> {
    if why.contains("person") || reason(why) == "hand" || by.is_some_and(|s| s.as_str() == "person")
    {
        Some("person")
    } else if why.contains("conversation") {
        Some("voice")
    } else if why.contains("skill") || by.is_some_and(|s| s.as_str().starts_with("skill:")) {
        Some("skills")
    } else if why.contains("safety") {
        Some("safety")
    } else if by.is_some() || why.contains("idle") {
        Some("body")
    } else {
        None
    }
}

#[derive(Default)]
struct Ledger {
    playing: Option<Motion>,
    hand: bool,
}
impl Ledger {
    fn step(&mut self, glimpse: &Glimpse, news: &[ToldNews], at: u64, mut emit: impl FnMut(End)) {
        let current = glimpse.gesture.map(|name| Motion {
            name,
            ticket: tag(glimpse.gesture_source).map(|t| t.ticket),
            since: at,
        });
        let mut old = self.playing.take();
        // Use raw fates. The legacy gesture topic turns a stalled joint into
        // an ordinary Over, and omits a quiet hold altogether.
        let intake = news.iter().filter_map(|&((name, state, why), told)| {
            (state == GestureState::Dropped).then_some(((name, why.unwrap_or("dropped")), told))
        });
        for ((name, why), told) in intake.chain(glimpse.gesture_fates.iter_told()) {
            if why.starts_with("taken") {
                continue;
            }
            let ticket = tag(told.source).map(|t| t.ticket);
            let interrupted = old.is_some_and(|m| {
                m.name == name
                    && m.ticket == ticket
                    && (why.starts_with("ended")
                        || why == crate::body::QUIET_HELD
                        || reason(why) == "servo"
                        || ticket.is_some())
            });
            let motion = if interrupted {
                old.take().unwrap()
            } else {
                Motion {
                    name,
                    ticket,
                    since: at,
                }
            };
            let outcome = if reason(why) == "servo" {
                Went::Failed
            } else if interrupted {
                Went::Cut
            } else {
                Went::Dropped
            };
            emit(End {
                motion,
                outcome,
                why: Some(reason(why)),
                by: told
                    .by
                    .filter(|s| s.claim.is_some())
                    .or_else(|| holder(why, told.by).and_then(Source::new)),
                at,
            });
        }
        let same = old
            .zip(current)
            .is_some_and(|(a, b)| a.name == b.name && a.ticket == b.ticket);
        if !same && let Some(motion) = old {
            let cut = !glimpse.gesture_finished || glimpse.hand || current.is_some();
            emit(End {
                motion,
                outcome: if cut { Went::Cut } else { Went::Did },
                why: cut.then_some("interrupted"),
                by: if glimpse.hand {
                    Source::new("person")
                } else {
                    glimpse
                        .gesture_source
                        .filter(|s| s.claim.is_some())
                        .or_else(|| current.and_then(|_| Source::new("body")))
                },
                at,
            });
        }
        self.playing = if same { old } else { current };
        if glimpse.hand && !self.hand {
            emit(End {
                motion: Motion {
                    name: "yield",
                    ticket: None,
                    since: at,
                },
                outcome: Went::Did,
                why: Some("hand"),
                by: None,
                at,
            });
        }
        self.hand = glimpse.hand;
    }
}

// The server reserves a terminal slot for each accepted ask until it has
// collected that result. Legacy traffic cannot consume those slots.
const LIMIT: usize = 8;
pub struct Door {
    asks: mpsc::Receiver<Move>,
    results: mpsc::SyncSender<End>,
    legacy: mpsc::SyncSender<End>,
    ledger: Ledger,
    worker: Option<thread::JoinHandle<()>>,
    stop: mpsc::Sender<()>,
}
impl Door {
    pub fn open(moves: &Loaded) -> io::Result<Self> {
        let bus = Bus::from_environment()?;
        let server = Server::bind(&bus, SERVICE, TYPE, "body", CALLERS)?;
        Self::start(
            &bus,
            server,
            Loaded {
                moves: moves.moves.clone(),
                refused: vec![],
            },
        )
    }

    pub(crate) fn start(bus: &Bus, mut server: Server, moves: Loaded) -> io::Result<Self> {
        let mut publisher =
            bus.publisher_declared(RobotOutcome::TOPIC, &RobotOutcome::declaration(), "body")?;
        let (send, asks) = mpsc::sync_channel(LIMIT);
        let (results, ends) = mpsc::sync_channel::<End>(LIMIT);
        let (legacy, events) = mpsc::sync_channel::<End>(256);
        let (stop, done) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("body-move".into())
            .spawn(move || {
                let boot = monotonic_us();
                let mut serial = 0u64;
                let mut accepted = HashMap::<u64, (BodyMoveRequest, u64, &'static str)>::new();
                let mut recent = VecDeque::new();
                let mut publish = |end: End, ask: Option<(BodyMoveRequest, u64)>| {
                    serial += 1;
                    let (id, cause, since) = ask.map_or_else(
                        || (format!("body-{boot}-{serial}"), None, end.motion.since),
                        |(a, start)| (a.id, a.cause, start),
                    );
                    let what = format!("move.{}", end.motion.name);
                    let value = RobotOutcome {
                        ask: id,
                        cause,
                        who: Actor::Body,
                        what: if pai_msgs::is_name(&what) {
                            what
                        } else {
                            "move.custom".into()
                        },
                        outcome: end.outcome,
                        why: end.why.map(str::to_owned),
                        by: end.by.map(|s| s.as_str().to_owned()),
                        at_us: end.at,
                        took_ms: end.at.saturating_sub(since) / 1000,
                    };
                    debug_assert!(value.check().is_ok());
                    if publisher.publish_json(end.at, &value).is_err() {
                        eprintln!("pai-body: outcome publish failed");
                    }
                };
                let mut ticket = 0;
                loop {
                    let stopping = done.try_recv().is_ok();
                    for end in ends.try_iter() {
                        if let Some((ask, start, _)) = accepted.remove(&end.motion.ticket.unwrap())
                        {
                            publish(end, Some((ask, start)));
                        }
                    }
                    for end in events.try_iter().take(256) {
                        publish(end, None);
                    }
                    if stopping {
                        break;
                    }
                    let request = match server.recv(Duration::from_millis(4)) {
                        Ok(Some(r)) => r,
                        Ok(None) => continue,
                        Err(_) => {
                            thread::park_timeout(Duration::from_millis(4));
                            continue;
                        }
                    };
                    let now = monotonic_us();
                    ticket += 1;
                    let ok = serde_json::from_value::<BodyMoveRequest>(request.body.clone())
                        .ok()
                        .is_some_and(|ask| {
                            if recent.contains(&ask.id)
                                || accepted.len() >= LIMIT
                                || accepted.values().any(|(a, _, _)| a.id == ask.id)
                            {
                                return false;
                            }
                            let Some(motion) =
                                admitted(&ask, &moves, ticket, now, request.caller.unit.as_deref())
                            else {
                                return false;
                            };
                            if std::time::Instant::now() >= request.deadline
                                || send.try_send(motion).is_err()
                            {
                                return false;
                            }
                            recent.push_back(ask.id.clone());
                            if recent.len() > 128 {
                                recent.pop_front();
                            }
                            accepted.insert(ticket, (ask, now, motion.0.name));
                            true
                        });
                    let _ = server.reply(
                        request,
                        Ok(json!(BodyMoveReply {
                            accepted: ok,
                            why: (!ok).then(|| "refused".into())
                        })),
                    );
                }
                for (_, (ask, start, name)) in accepted {
                    publish(
                        End {
                            motion: Motion {
                                name,
                                ticket: None,
                                since: start,
                            },
                            outcome: Went::Dropped,
                            why: Some("stopped"),
                            by: None,
                            at: monotonic_us(),
                        },
                        Some((ask, start)),
                    );
                }
            })?;
        Ok(Self {
            asks,
            results,
            legacy,
            ledger: Ledger::default(),
            worker: Some(worker),
            stop,
        })
    }

    pub fn take(&self) -> Option<Move> {
        self.asks.try_recv().ok()
    }
    pub fn step(&mut self, glimpse: &Glimpse, news: &[ToldNews]) {
        self.ledger.step(glimpse, news, monotonic_us(), |end| {
            let tx = if end.motion.ticket.is_some() {
                &self.results
            } else {
                &self.legacy
            };
            let _ = tx.try_send(end);
        });
    }
}
impl Drop for Door {
    fn drop(&mut self) {
        if let Some(motion) = self.ledger.playing.take() {
            let end = End {
                motion,
                outcome: Went::Failed,
                why: Some("stopped"),
                by: None,
                at: monotonic_us(),
            };
            let _ = if motion.ticket.is_some() {
                &self.results
            } else {
                &self.legacy
            }
            .try_send(end);
        }
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
