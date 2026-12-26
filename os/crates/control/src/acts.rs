//! What this door asks of `pai-act`, for an agent at its work (`crate::tools`)
//! and for a paired computer (`crate::parts`): the ask (`act/ask`), and how the
//! act went (`act/progress`, by the ask's id).
use pai_bus::{Bus, Subscriber, service::Calls};
use pai_msgs::{
    ActAskReply, ActFrom, ActLibrary, ActNow, ActProgress, ActRequest, ActionKind, RobotOutcome,
    StepAction,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{SyncSender, TrySendError, sync_channel},
    },
    time::{Duration, Instant},
};

/// Who answers `act/ask`, as the kernel names it.
const ACT_SERVER: &[pai_bus::Writer] = ActNow::WRITERS;
/// The name this door asks and listens under.
pub const SOURCE: &str = "control";
/// How long `pai-act` has to say what becomes of an ask: its own wait for the
/// part it asks, and the way there and back.
const ASK_WAIT: Duration = Duration::from_secs(6);
/// How often a wait looks up from one topic to the other.
pub const LOOK: Duration = Duration::from_millis(20);
/// The asks a [`Lane`] holds while `pai-act` has the one before them.
const LANE: usize = 32;

/// The way to `pai-act`.
#[derive(Clone)]
pub struct Acts {
    bus: Bus,
    calls: Calls,
}

/// An ask made now, with no line and no work to its name.
pub fn request(
    id: &str,
    from: ActFrom,
    kind: ActionKind,
    what: &str,
    args: BTreeMap<String, Value>,
) -> ActRequest {
    ActRequest {
        id: id.to_owned(),
        at_us: pai_bus::monotonic_us().max(1),
        cause: None,
        asked_by: None,
        from,
        action: StepAction {
            kind,
            what: what.to_owned(),
            answers: None,
            args,
        },
        when: None,
        withheld: None,
        forgot_us: None,
        drawn: None,
        work: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
    }
}

impl Acts {
    pub fn new(bus: &Bus) -> Self {
        let calls = Calls::new_private_from(
            bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            SOURCE,
            ACT_SERVER,
        );
        Self::with_calls(bus, calls)
    }

    /// Asked with these calls (a test's, their server named in the kernel's
    /// place).
    pub(crate) fn with_calls(bus: &Bus, calls: Calls) -> Self {
        let bus = bus.clone();
        Self { bus, calls }
    }

    /// The acts there are, as `pai-act` keeps them on `act/library`; none while it is away.
    pub fn library(&self) -> Option<ActLibrary> {
        let message = self.bus.latest(ActLibrary::TOPIC).ok()??;
        (!message.expired).then(|| message.parse().ok())?
    }

    /// The bus it asks on.
    pub fn bus(&self) -> &Bus {
        &self.bus
    }

    /// What `pai-act` says becomes of `request`, or why it said nothing.
    pub fn ask(&self, request: &ActRequest) -> Result<ActAskReply, String> {
        self.send(request)
            .map_err(|error| unsaid(&error).to_owned())
    }

    /// [`Self::ask`], with why it said nothing as the bus tells it: only an
    /// ask that timed out may have been done all the same.
    pub fn send(&self, request: &ActRequest) -> io::Result<ActAskReply> {
        let asked = json!(request);
        // A call of its own each time: a light is asked again under its one
        // id, and the bus answers a call id it has seen by itself.
        let (answer, _) = (self.calls).call_attached(&new_id(), &asked, None, 0, ASK_WAIT)?;
        serde_json::from_value::<ActAskReply>(answer)
            .ok()
            .filter(|reply| reply.check().is_ok())
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    /// The ends of acts from here on: taken before an ask, no quick end is
    /// missed.
    pub fn ends(&self) -> io::Result<Ends> {
        let bus = &self.bus;
        Ok(Ends {
            acts: pai_ipc::act_ends::subscribe(bus, SOURCE)?,
            alive: bus.subscribe_typed(ActNow::TOPIC, SOURCE, ActNow::TYPE)?,
        })
    }
}

/// The code for an ask `pai-act` said nothing readable of.
pub fn unsaid(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::InvalidData => "unreadable",
        _ => "away",
    }
}

/// The ends of acts, and the word that `pai-act` is there to bring them on.
pub struct Ends {
    acts: Subscriber,
    alive: Subscriber,
}

impl Ends {
    /// How the act `id` went, once `pai-act` has it. No time is set for an
    /// act: it is waited for as long as `act/now` is fresh by its own word and
    /// has it under way or waiting. An act that is cut leaves `act/now` at
    /// once, and its part tells the end just after. So the end was lost, and
    /// how it went is not known, only when `pai-act` still says it has not the
    /// act a whole [`ActNow::EVERY`] after it first said so.
    pub fn wait(&mut self, id: &str) -> Result<RobotOutcome, &'static str> {
        let mut heard = Instant::now();
        let mut without = None;
        let mut over = false;
        // What was said before `pai-act` answered may not have it yet.
        while let Ok(Some(_)) = self.alive.recv(Duration::ZERO) {}
        loop {
            match self.acts.recv(LOOK) {
                Ok(Some(message)) => {
                    if let Ok(act) = message.parse::<ActProgress>()
                        && act.id == id
                        && let Some(end) = act.end()
                    {
                        return Ok(end);
                    }
                    continue;
                }
                Ok(None) if over => return Err("uncertain"),
                Ok(None) => {}
                Err(_) => return Err("away"),
            }
            while let Ok(Some(said)) = self.alive.recv(Duration::ZERO) {
                heard = Instant::now();
                let Ok(now) = said.parse::<ActNow>() else {
                    continue;
                };
                if has(&now, id) {
                    without = None;
                    continue;
                }
                let at_us = said.header.at_us;
                let first = *without.get_or_insert(at_us);
                over = u128::from(at_us.saturating_sub(first)) >= ActNow::EVERY.as_micros();
            }
            if heard.elapsed() > ActNow::LASTS {
                return Err("away");
            }
        }
    }
}

/// Whether `pai-act` has the act `id` under way or waiting.
fn has(now: &ActNow, id: &str) -> bool {
    [&now.head, &now.voice, &now.skills]
        .iter()
        .flat_map(|queue| queue.now.iter().chain(&queue.waiting))
        .any(|held| held.id == id)
}

/// An act's id: this door's boot and process, and its place, so none is asked
/// twice.
pub fn new_id() -> String {
    static ASKED: AtomicU64 = AtomicU64::new(0);
    static BEGAN: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let began = BEGAN.get_or_init(pai_bus::monotonic_us);
    let n = ASKED.fetch_add(1, Ordering::Relaxed);
    format!("door-{}-{began}-{n}", std::process::id())
}

type Job = Box<dyn FnOnce(&Acts) + Send>;

/// Asks made one after another, in the order given, off the door's lock.
pub struct Lane(SyncSender<Job>);

impl Lane {
    pub fn new(acts: &Acts) -> Self {
        let (jobs, taken) = sync_channel::<Job>(LANE);
        let acts = acts.clone();
        std::thread::spawn(move || taken.into_iter().for_each(|job| job(&acts)));
        Self(jobs)
    }

    /// False when it holds all it can: `pai-act` answers none of them.
    pub fn ask(&self, job: impl FnOnce(&Acts) + Send + 'static) -> bool {
        !matches!(self.0.try_send(Box::new(job)), Err(TrySendError::Full(_)))
    }
}
