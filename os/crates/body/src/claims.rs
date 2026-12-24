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
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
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
// Ownership, not the array index, decides who can close or renew a slot.
// A stale servo result cannot release the next tenant after a timeout.
#[derive(Default)]
struct Slot {
    owner: AtomicU64,
    until: AtomicU64,
    playing: AtomicU64,
}
impl Slot {
    fn finish(&self, ticket: u64) -> bool {
        self.owner
            .compare_exchange(ticket, 0, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    fn snapshot(&self) -> (u64, u64) {
        let key = self.owner.load(Ordering::Acquire);
        let until = self.until.load(Ordering::Acquire);
        if self.owner.load(Ordering::Acquire) == key {
            (key, until)
        } else {
            (0, 0)
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Deadlines([(u64, u64); LIMIT], u64);
impl Deadlines {
    pub const EMPTY: Self = Self([(0, 0); LIMIT], 0);
    fn read(slots: &[Slot; LIMIT]) -> Self {
        let at = monotonic_us();
        Self(std::array::from_fn(|i| slots[i].snapshot()), at)
    }
    pub(crate) fn until(&self, source: Source) -> Option<u64> {
        source.claim.map(|t| {
            let (key, until) = self.0[slot(t.ticket)];
            if key == t.ticket {
                until.max(t.until_us)
            } else {
                t.until_us
            }
        })
    }
    pub fn expired(&self, source: Option<Source>) -> bool {
        source
            .and_then(|s| self.until(s))
            .is_some_and(|until| until <= if self.1 == 0 { monotonic_us() } else { self.1 })
    }
}
fn slot(ticket: u64) -> usize {
    ticket as usize % LIMIT
}

struct Active {
    ask: BodyMoveRequest,
    start: u64,
    name: &'static str,
    unit: Option<String>,
}
impl Active {
    fn renew(&mut self, next: &BodyMoveRequest, unit: Option<&str>, deadline: &AtomicU64) -> bool {
        let old = &self.ask;
        let until = next.claim.until_us;
        if self.unit.as_deref() != unit
            || old.cause != next.cause
            || old.r#move != next.r#move
            || old.claim.priority != next.claim.priority
            || old.claim.source != next.claim.source
            || old.claim.clock_id != next.claim.clock_id
            || until <= old.claim.until_us
            || monotonic_us() >= old.claim.until_us
        {
            return false;
        }
        // A result sent while the worker waited for a call closes the slot.
        if deadline
            .compare_exchange(
                old.claim.until_us,
                until,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_err()
        {
            return false;
        }
        self.ask.claim.until_us = until;
        true
    }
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
    let clip = clips::LOOKS
        .iter()
        .find(|clip| clip.name == ask.r#move)
        .or_else(|| (ask.r#move == "look_at_face").then(|| clips::face_look([0.; 2])))
        .or_else(|| clips::named(&ask.r#move))
        .or_else(|| moves.named(&ask.r#move))?;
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
    if why == "dropped: no face in view" {
        "no_face"
    } else if why == "dropped: waiting for a hand" {
        "waiting"
    } else if why.contains("would tip") {
        "anti_tip"
    } else if why == crate::moves::REPLACED {
        "replaced"
    } else if why.contains("servo reads in a row were missed") {
        "blind"
    } else if why.contains("expired") {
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
        if glimpse.answered_name {
            emit(End {
                motion: Motion {
                    name: "called",
                    ticket: None,
                    since: at,
                },
                outcome: Went::Did,
                why: None,
                by: None,
                at,
            });
        }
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
    slots: Arc<[Slot; LIMIT]>,
    asks: mpsc::Receiver<Move>,
    results: mpsc::SyncSender<End>,
    legacy: mpsc::SyncSender<End>,
    ledger: Ledger,
    worker: Option<thread::JoinHandle<()>>,
    stop: mpsc::Sender<()>,
}
/// The Linux kit uses a symlink to a PTY. A real servo line never opts in.
pub fn simulated_port(unit: &str, device: &std::path::Path) -> bool {
    unit == "pai-sim"
        && cfg!(target_os = "linux")
        && pai_env::var_os("LAMPOS_CONTAINER").is_some_and(|v| v == "1")
        && device.canonicalize().is_ok_and(|p| {
            p.parent() == Some(std::path::Path::new("/dev/pts"))
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.parse::<u32>().is_ok())
        })
}

// The container has no service manager. The bus checks credentials, and
// on the worker we compare the kernel's executable to the installed peer.
// Neither the claimed source nor the process name grants authority.
fn peer(exe: &std::path::Path, body: &std::path::Path) -> Option<&'static str> {
    use std::os::unix::fs::MetadataExt;
    let actual = exe.metadata().ok()?;
    [
        ("pai-mind", "pai-mind.service"),
        ("pai-skills", "pai-skills.service"),
    ]
    .into_iter()
    .find_map(|(name, unit)| {
        let expected = body.with_file_name(name).metadata().ok()?;
        (actual.is_file() && actual.dev() == expected.dev() && actual.ino() == expected.ino())
            .then_some(unit)
    })
}

impl Door {
    pub fn open(moves: &Loaded, simulated: bool) -> io::Result<Self> {
        let bus = Bus::from_environment()?;
        let callers = [Writer::same_user()];
        let server = Server::bind(
            &bus,
            SERVICE,
            TYPE,
            "body",
            if simulated { &callers } else { CALLERS },
        )?;
        Self::start(
            &bus,
            server,
            Loaded {
                moves: moves.moves.clone(),
                refused: vec![],
            },
            simulated,
        )
    }

    pub(crate) fn start(
        bus: &Bus,
        mut server: Server,
        moves: Loaded,
        simulated: bool,
    ) -> io::Result<Self> {
        let mut publisher =
            bus.publisher_declared(RobotOutcome::TOPIC, &RobotOutcome::declaration(), "body")?;
        let (send, asks) = mpsc::sync_channel(LIMIT);
        let (results, ends) = mpsc::sync_channel::<End>(LIMIT);
        let (legacy, events) = mpsc::sync_channel::<End>(256);
        let (stop, done) = mpsc::channel();
        let slots = Arc::new(std::array::from_fn(|_| Slot::default()));
        let deadlines = slots.clone();
        let worker = thread::Builder::new()
            .name("body-move".into())
            .spawn(move || {
                let boot = monotonic_us();
                let mut serial = 0u64;
                let mut accepted = HashMap::<u64, Active>::new();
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
                        if let Some(Active { ask, start, .. }) =
                            accepted.remove(&end.motion.ticket.unwrap())
                        {
                            publish(end, Some((ask, start)));
                        }
                    }
                    // Allow the servo loop a full missed-wire window to
                    // report a more specific result before reclaiming a leak.
                    let now = monotonic_us();
                    accepted.retain(|&key, active| {
                        if now < active.ask.claim.until_us.saturating_add(500_000) {
                            return true;
                        }
                        let cell = &deadlines[slot(key)];
                        if !cell.finish(key) {
                            return true;
                        }
                        let playing = cell.playing.load(Ordering::Acquire) == key;
                        publish(
                            End {
                                motion: Motion {
                                    name: active.name,
                                    ticket: Some(key),
                                    since: active.start,
                                },
                                outcome: if playing { Went::Cut } else { Went::Dropped },
                                why: Some("expired"),
                                by: None,
                                at: now,
                            },
                            Some((active.ask.clone(), active.start)),
                        );
                        false
                    });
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
                            let unit = if simulated {
                                std::env::current_exe().ok().and_then(|body| {
                                    peer(
                                        &std::path::PathBuf::from(format!(
                                            "/proc/{}/exe",
                                            request.caller.pid
                                        )),
                                        &body,
                                    )
                                })
                            } else {
                                request.caller.unit.as_deref()
                            };
                            if request.call_id != ask.id
                                || recent.contains(&ask.id)
                                || accepted.values().any(|a| a.ask.id == ask.id)
                                || std::time::Instant::now() >= request.deadline
                            {
                                return false;
                            }
                            let Some(mut motion) = admitted(&ask, &moves, ticket, now, unit) else {
                                return false;
                            };
                            let id = ask.id.clone();
                            if let Some(first) = &ask.renews {
                                let Some((&key, act)) =
                                    accepted.iter_mut().find(|(_, a)| a.ask.id == *first)
                                else {
                                    return false;
                                };
                                let cell = &deadlines[slot(key)];
                                if cell.owner.load(Ordering::Acquire) != key
                                    || !act.renew(&ask, unit, &cell.until)
                                    || cell.owner.load(Ordering::Acquire) != key
                                {
                                    return false;
                                }
                            } else {
                                let Some(index) =
                                    (0..LIMIT).find(|&i| !accepted.keys().any(|&k| slot(k) == i))
                                else {
                                    return false;
                                };
                                let key = ticket * LIMIT as u64 + index as u64;
                                motion.2.claim.as_mut().unwrap().ticket = key;
                                deadlines[index]
                                    .until
                                    .store(ask.claim.until_us, Ordering::Release);
                                deadlines[index].owner.store(key, Ordering::Release);
                                if send.try_send(motion).is_err() {
                                    deadlines[index].finish(key);
                                    return false;
                                }
                                accepted.insert(
                                    key,
                                    Active {
                                        ask,
                                        start: now,
                                        name: motion.0.name,
                                        unit: unit.map(str::to_owned),
                                    },
                                );
                            }
                            recent.push_back(id);
                            if recent.len() > 128 {
                                recent.pop_front();
                            }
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
                for (
                    _,
                    Active {
                        ask, start, name, ..
                    },
                ) in accepted
                {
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
            slots,
            asks,
            results,
            legacy,
            ledger: Ledger::default(),
            worker: Some(worker),
            stop,
        })
    }

    pub fn deadlines(&self) -> Deadlines {
        Deadlines::read(&self.slots)
    }
    pub fn take(&self) -> Option<Move> {
        for motion in self.asks.try_iter().take(LIMIT) {
            let key = motion.2.claim?.ticket;
            if self.slots[slot(key)].owner.load(Ordering::Acquire) == key {
                return Some(motion);
            }
        }
        None
    }
    pub fn step(&mut self, glimpse: &Glimpse, news: &[ToldNews]) {
        if let Some(tag) = tag(glimpse.gesture_source) {
            self.slots[slot(tag.ticket)]
                .playing
                .store(tag.ticket, Ordering::Release);
        }
        self.ledger.step(glimpse, news, monotonic_us(), |end| {
            let tx = if let Some(key) = end.motion.ticket {
                if !self.slots[slot(key)].finish(key) {
                    return;
                }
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

#[cfg(test)]
mod simulated_tests {
    use super::*;
    #[test]
    fn only_an_installed_peer_can_speak_for_a_simulated_unit() {
        let root = std::env::temp_dir().join(format!("body-peer-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let body = root.join("pai-body");
        let mind = root.join("pai-mind");
        let skills = root.join("pai-skills");
        for file in [&body, &mind, &skills] {
            std::fs::write(file, b"fixture").unwrap();
        }
        assert_eq!(peer(&mind, &body), Some("pai-mind.service"));
        assert_eq!(peer(&skills, &body), Some("pai-skills.service"));
        assert_eq!(peer(&body, &body), None);
        assert!(!simulated_port("pai-sim", &body));
        std::fs::remove_dir_all(root).unwrap();
    }
}
