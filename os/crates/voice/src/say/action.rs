//! Private voice/say goals use the existing say queue. Only timing, opaque
//! goal IDs and fixed outcome names may go on the public action topics.
//!
//! Brain v3 (`docs/brain-v3-contract.md`, "An ask, a claim, an outcome"): a
//! goal may also carry a `cause` and a `claim`, checked at the door
//! ([`ask`]); taken, it ends with exactly one `robot/outcome` under its call
//! id. A claim lets no line jump the queue or cut another: it bounds when
//! its line may start, and a claimed ask below a claim another say holds
//! now is refused, `outranked`, and told `dropped` by the holder.
//!
//! A goal `gate/hold` holds is refused, [`gate::HELD`], and a Brain v3 ask
//! told `dropped` by the gate ([`gate`]): only the lamp's own say, never a
//! person's, one owed, or one its asker weighed already.
//!
//! A goal whose call has less than [`ANSWER_MARGIN`] left is refused,
//! [`TOO_LATE`], whatever it carries: its answer could reach the caller after
//! it stopped waiting, with the line said all the same.
use super::{
    Answer, Asked, CLOUD_UNIT, Caller, Cancel, Folders, MOST_WAITING, Outcome, Recordings, Request,
    STOPPED_BY_ASKER, TURN_SKILL, Watch, Words, owner_seen_alone, parse_from, prepare,
};
use ask::{Ask, End, Teller};
use gate::Gate;
use pai_bus::{
    Bus,
    action::{Outcome as ResultKind, Server},
    service::Writer,
};
use pai_msgs::Priority;
use serde_json::{Value, json};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const NAME: &str = "voice/say";
const TYPE: &str = "pai_msgs/Say";
const CONTROL: &str = "pai-control.service";
const POLL: Duration = Duration::from_millis(20);
/// The least time a goal's call must have left for its answer to reach the
/// caller in time. A goal taken in a call's last moments could be answered
/// after the caller stopped waiting: it would see no goal to cancel while
/// the line is said, and ask again. The bus answers a call in about 0.1 ms
/// at p50 and 0.3 ms at p95 (`docs/bus.md`, "the call alone"); this leaves
/// room for the status write that accepting makes, and is far below what
/// any caller gives a goal: 5 s from pai-body, pai-seen and pai-cloud, and
/// from pai-mind, its moment's first line the time left to the moment plus
/// 150 ms and every later one 3 s.
pub(super) const ANSWER_MARGIN: Duration = Duration::from_millis(20);
/// The refusal of a goal with less than [`ANSWER_MARGIN`] left: nothing is
/// said.
pub(super) const TOO_LATE: &str = "too_late";

mod ask;
mod gate;
mod talk;

#[derive(Clone)]
pub(super) struct Lines {
    pub ask: mpsc::Sender<Asked>,
    pub open: Arc<AtomicUsize>,
    pub recordings: Arc<Recordings>,
    pub folders: Arc<Folders>,
    /// What the speaker played of each answer.
    pub phrases: Arc<crate::phrases::Phrases>,
}

pub(super) struct Endpoint {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Endpoint {
    pub fn start(lines: Lines) -> io::Result<Self> {
        let bus = Bus::from_environment()?;
        let server = Server::bind_private(
            &bus,
            NAME,
            TYPE,
            crate::bus_out::SOURCE,
            &[
                Writer::new(CONTROL, "pai"),
                Writer::new(CLOUD_UNIT, "pai"),
                Writer::new("pai-body.service", "pai"),
                Writer::new("pai-skills.service", "pai"),
                Writer::new("pai-seen.service", "pai"),
                Writer::new("pai-voice.service", "root"),
                // Brain v3: the mind says its moments (the hello, the lamp's own line) here (#11867).
                Writer::new("pai-mind.service", "pai"),
                // The talks of either mind, a piece at a time ([`talk`]).
                Writer::new("pai-act.service", "pai"),
            ],
        )?;
        Self::serve(&bus, server, lines)
    }

    fn serve(bus: &Bus, mut server: Server, lines: Lines) -> io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let teller = Teller::start(bus);
        let gate = Gate::new(bus);
        let mut talks = talk::Talks::on(bus, lines.phrases.clone());
        let worker = thread::Builder::new()
            .name("voice-say-action".into())
            .spawn(move || {
                let mut active = Vec::<Pending>::new();
                while !stopping.load(Ordering::Acquire) {
                    // One bounded receive per side so a busy caller cannot starve
                    // cancellation or a result. The action server owns retries.
                    if let Ok(Some(cancel)) = server.recv_cancel(Duration::ZERO)
                        && let Some(pending) = active.iter().find(|p| p.id == cancel.goal_id)
                    {
                        pending.cancel.store(true, Ordering::Release);
                    }
                    active.retain_mut(|pending| !pending.finished(&mut server, &teller));
                    talks.read_verdicts();
                    let wait = if active.is_empty() {
                        Duration::from_millis(100)
                    } else {
                        POLL
                    };
                    match server.recv_goal(wait) {
                        Ok(Some(goal)) => {
                            // A line that ended during the wait holds no
                            // claim the goal must give way to.
                            active.retain_mut(|pending| !pending.finished(&mut server, &teller));
                            let taken = if talk::is_piece(&goal.body) {
                                talks.accept(&lines, &mut server, goal, &active, &teller, &gate)
                            } else {
                                lines.accept(&mut server, goal, &active, &teller, &gate)
                            };
                            if let Some(pending) = taken {
                                active.push(pending);
                            }
                        }
                        Ok(None) => {}
                        Err(_) => thread::sleep(POLL),
                    }
                }
                // Each open Brain v3 ask still ends with its one outcome:
                // its own, if it came, else `stopped`. Today's stop as before.
                active.retain_mut(|pending| {
                    pending.ask.is_none() || !pending.finished(&mut server, &teller)
                });
                for pending in active {
                    pending.cancel.store(true, Ordering::Release);
                    pending.tell(&teller, End::stopped(pending.begun));
                }
            })?;
        Ok(Self {
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

// Sharing the socket's limit prevents a second route from doubling the
// number of outstanding lines and render jobs.
struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(open: &Arc<AtomicUsize>) -> Option<Self> {
        open.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
            (n < MOST_WAITING).then_some(n + 1)
        })
        .ok()?;
        Some(Self(open.clone()))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn line(body: &Value, unit: &str) -> Result<Request, &'static str> {
    let caller = if unit == CLOUD_UNIT {
        Caller::Cloud
    } else {
        Caller::Other
    };
    let request = parse_from(&body.to_string(), caller).map_err(|_| "invalid say line")?;
    if request.skill == TURN_SKILL && unit != CONTROL {
        return Err("not allowed");
    }
    if request.line.act.is_some() && unit != ask::ACT {
        return Err("not allowed");
    }
    // This action speaks one line. In particular it never opens a turn,
    // changes a mute, reads a file supplied by a caller or accepts PCM.
    match request.words {
        Words::Note(_)
        | Words::Text(_)
        | Words::Agent { .. }
        | Words::Made(_)
        | Words::Exact(_) => Ok(request),
        _ => Err("expected a say line"),
    }
}

/// The `marks` taken out of a goal's `body`: where the phrases begin that
/// something goes with (contract 0.94). One that doesn't read is left out:
/// the line is said all the same.
fn marks(body: &mut Value) -> Option<Box<[pai_msgs::WordMark]>> {
    let Value::Array(given) = body.as_object_mut()?.remove("marks")? else {
        return None;
    };
    let read = given
        .into_iter()
        .filter_map(|mark| serde_json::from_value::<pai_msgs::WordMark>(mark).ok())
        .filter(|mark| mark.check().is_ok())
        .take(pai_msgs::WordMark::MOST);
    Some(read.collect())
}

/// The `answers_line` taken out of a goal's `body`: the heard line its words
/// answer (contract 0.146). One that is no id is left out, as a mark is.
fn answers_line(body: &mut Value) -> Option<Box<str>> {
    match body.as_object_mut()?.remove("answers_line")? {
        Value::String(line) if pai_msgs::is_id(&line) => Some(line.into()),
        _ => None,
    }
}

/// The rank `ask` was asked at, if it holds a claim.
fn priority_of(ask: Option<&Ask>) -> Option<Priority> {
    ask.and_then(|ask| ask.claim.as_ref())
        .map(|claim| claim.priority)
}

impl Lines {
    /// Take `goal` or refuse it, with `held` the says taken and not ended;
    /// a Brain v3 ask refused for a claim held above it, or for what `gate`
    /// holds, is told on `teller`.
    fn accept(
        &self,
        server: &mut Server,
        goal: pai_bus::action::Goal,
        held: &[Pending],
        teller: &Teller,
        gate: &Gate,
    ) -> Option<Pending> {
        if too_late(goal.deadline, Instant::now()) {
            let _ = server.refuse(goal, TOO_LATE);
            return None;
        }
        let read_at_us = pai_ipc::monotonic_us();
        let taken = goal
            .caller
            .unit
            .as_deref()
            .ok_or("not allowed")
            .and_then(|unit| {
                let (mut body, cause, claim) = ask::split(&goal.body)?;
                let (marks, answers) = (marks(&mut body), answers_line(&mut body));
                let mut request = line(&body, unit)?;
                (request.line.marks, request.line.answers) = (marks, answers);
                let ask = Ask::admit(&goal.call_id, cause, claim, unit, read_at_us)?;
                // Brain v3: the lamp's own say is not taken while the gate
                // holds its speech (`gate`). Read here, on the action's own
                // thread, never on the speaking path.
                let kept = gate.keeps(unit, priority_of(ask.as_ref()));
                Ok((request, ask, kept))
            });
        let (mut request, ask, kept) = match taken {
            Ok(taken) => taken,
            Err(why) => {
                let _ = server.refuse(goal, why);
                return None;
            }
        };
        // Its line names the ask on `voice/line`, so that its one outcome is
        // the voice's own.
        if let Some(ask) = &ask {
            request.line.ask = Some(ask.id.as_str().into());
        }
        request.line.for_person = priority_of(ask.as_ref()) == Some(Priority::Person);
        // A claim lapses at its `until_us`: its line may start no later,
        // as an asker's own start deadline only shortens the expiry.
        if let Some(until_us) = ask
            .as_ref()
            .and_then(|ask| ask.claim.as_ref())
            .map(|c| c.until_us)
        {
            request.start_before_us = Some(
                request
                    .start_before_us
                    .map_or(until_us, |deadline| deadline.min(until_us)),
            );
        }
        let expires_at_us = request.expires_at_us(read_at_us);
        if expires_at_us <= read_at_us {
            let _ = server.refuse(goal, "expired");
            return None;
        }
        if kept {
            let _ = server.refuse(goal, gate::HELD);
            if let Some(ask) = &ask {
                teller.tell(ask.ended(End::held(), read_at_us, pai_ipc::monotonic_us()));
            }
            return None;
        }
        if let Some(ask) = &ask
            && let Some(holder) =
                ask.outranked_by(held.iter().filter_map(|p| p.ask.as_ref()), read_at_us)
        {
            let end = End::outranked(holder);
            let _ = server.refuse(goal, "outranked");
            teller.tell(ask.ended(end, read_at_us, pai_ipc::monotonic_us()));
            return None;
        }
        let Some(slot) = Slot::take(&self.open) else {
            let _ = server.refuse(goal, "busy");
            return None;
        };
        let id = server.accept(goal).ok()?;
        let (answer, events) = mpsc::channel();
        let cancel = Cancel::default();
        let asked = Asked {
            expires_at_us,
            read_at_us,
            request,
            answer,
            cancel: cancel.clone(),
            gone: None,
            guard: None,
        };
        let lines = self.clone();
        // Rendering exact words can take seconds. Never block the action
        // server or the real-time coordinator on that work.
        let (send, receive) = mpsc::channel();
        let _ = thread::Builder::new()
            .name("voice-say-line".into())
            .spawn(move || {
                if let Some(outcome) = lines.speak(asked, events, &send) {
                    let _ = send.send(Answer::Done(outcome));
                }
            });
        Some(Pending {
            id,
            cancel,
            receive,
            _slot: slot,
            ask,
            asked_us: read_at_us,
            begun: false,
            heard: None,
        })
    }

    fn speak(
        &self,
        mut asked: Asked,
        events: mpsc::Receiver<Answer>,
        send: &mpsc::Sender<Answer>,
    ) -> Option<Outcome> {
        asked.request = match prepare(asked.request, &self.folders, &self.recordings) {
            Ok(request) => request,
            Err(why) => return Some(Outcome::Refused(why)),
        };
        if asked.cancel.load(Ordering::Acquire) {
            return Some(Outcome::Dropped(STOPPED_BY_ASKER.into()));
        }
        let now = pai_ipc::monotonic_us();
        if now >= asked.expires_at_us {
            return Some(Outcome::Expired);
        }
        let mut watch = match Watch::for_request(&asked.request, owner_seen_alone, now) {
            Ok(watch) => watch,
            Err(why) => return Some(Outcome::Refused(why.into())),
        };
        asked.guard = watch.as_ref().map(Watch::guard);
        if self.ask.send(asked).is_err() {
            return None;
        }
        loop {
            let event = if let Some(watch) = &mut watch {
                watch.refresh();
                events.recv_timeout(POLL)
            } else {
                events
                    .recv()
                    .map_err(|_| mpsc::RecvTimeoutError::Disconnected)
            };
            match event {
                Ok(Answer::Done(outcome)) => return Some(outcome),
                Ok(begun @ (Answer::Begun(_) | Answer::Sounded(_))) => {
                    let _ = send.send(begun);
                }
                Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return None;
                }
            }
        }
    }
}

struct Pending {
    id: String,
    cancel: Cancel,
    receive: mpsc::Receiver<Answer>,
    _slot: Slot,
    /// A Brain v3 ask's id, cause and claim; none for today's.
    ask: Option<Ask>,
    /// When its goal was read.
    asked_us: u64,
    /// Whether its turn has begun, as its feedback said.
    begun: bool,
    /// Of a talk: how many of its characters were heard, told before its end.
    heard: Option<Arc<AtomicU32>>,
}

impl Pending {
    /// Whether it has ended: its result sent, and a Brain v3 ask's one
    /// outcome handed to `teller`. Called until it says so, then dropped,
    /// so each ends once.
    fn finished(&mut self, server: &mut Server, teller: &Teller) -> bool {
        loop {
            let said = match self.receive.try_recv() {
                Ok(Answer::Begun(at_us)) => {
                    self.begun = true;
                    let _ = server.feedback(&self.id, &json!({"event":"begun","at_us":at_us}));
                    continue;
                }
                Ok(Answer::Sounded(at_us)) => {
                    if let Some(ask) = &self.ask {
                        teller.started(ask, self.asked_us, at_us);
                    }
                    continue;
                }
                Ok(Answer::Done(outcome)) => Some(outcome),
                Err(mpsc::TryRecvError::Empty) => return false,
                _ => {
                    if self.cancel.load(Ordering::Acquire) {
                        let _ = server.refuse_cancel(&self.id, "stop unconfirmed");
                    }
                    None
                }
            };
            let (kind, code) = said
                .as_ref()
                .map_or((ResultKind::Failed, "unavailable"), terminal);
            // finish also answers a pending cancel. Only the queue or the
            // ticket confirms a stop, never the cancellation flag alone.
            let _ = server.finish(&self.id, kind, &json!({"outcome":code}));
            let source = self.ask.as_ref().and_then(Ask::source);
            self.tell(teller, End::of(said.as_ref(), self.begun, source));
            return true;
        }
    }

    /// A Brain v3 ask's one outcome, `end`, handed to `teller`: nothing for
    /// today's asks.
    fn tell(&self, teller: &Teller, end: End) {
        if let Some(ask) = &self.ask {
            teller.tell(pai_msgs::RobotOutcome {
                heard: self
                    .heard
                    .as_ref()
                    .map(|heard| heard.load(Ordering::Acquire)),
                ..ask.ended(end, self.asked_us, pai_ipc::monotonic_us())
            });
        }
    }
}

/// Whether a goal whose call ends at `deadline` has too little time left at
/// `now` for its answer to reach the caller ([`ANSWER_MARGIN`]).
fn too_late(deadline: Instant, now: Instant) -> bool {
    deadline.saturating_duration_since(now) < ANSWER_MARGIN
}

fn terminal(outcome: &Outcome) -> (ResultKind, &'static str) {
    match outcome {
        Outcome::Spoken => (ResultKind::Succeeded, "spoken"),
        Outcome::Dropped(why) if why == STOPPED_BY_ASKER => (ResultKind::Cancelled, "cancelled"),
        Outcome::Dropped(_) => (ResultKind::Failed, "dropped"),
        Outcome::Expired => (ResultKind::Failed, "expired"),
        Outcome::Refused(_) => (ResultKind::Failed, "refused"),
        Outcome::Unsaid(_) => (ResultKind::Failed, "unsaid"),
        _ => (ResultKind::Failed, "unavailable"),
    }
}

#[cfg(test)]
mod tests;
