//! `light/call`: what a person asks of the lamp's own light, by its one tool
//! ([`crate::jobs`]), answered once the ring shows it. Only `pai-act` asks
//! here: every part's ask goes through it, and it alone weighs the gate.
//!
//! An ask is a new light on `light/command`, as the app's is, so
//! [`crate::Asks`] settles it with every other light. The answer waits for
//! `light/state` to say the ring took it, at most [`CONFIRM_WAIT`], and the
//! program's loop goes on meanwhile. One ask at a time: the next is worked out
//! from the light this one left.
use crate::{SOURCE, SceneClock, asks::Outcomes, jobs, jobs::Job};
use pai_bus::{
    Bus, Message, Publisher, Subscriber, Writer,
    service::{GUESSES_SAME_USER_CALLERS, Request, Server},
};
use pai_ipc::settled::Outcome;
use pai_msgs::{Actor, Light, RobotOutcome, Went, is_code, is_id};
use std::{
    io,
    os::fd::{AsFd, BorrowedFd},
    time::Duration,
};

pub const SERVICE: &str = "light/call";
pub const TYPE: &str = "pai_msgs/LightCall";
/// Who may ask: `pai-act`, for whoever asked it.
pub const CALLERS: &[Writer] = &[Writer::new("pai-act.service", "pai")];
/// The only server its answers are taken from.
pub const SERVERS: &[Writer] = &[Writer::new("pai-light.service", "pai")];
/// How long the ring has to show a light before its asker is told it could not
/// be confirmed.
pub const CONFIRM_WAIT: Duration = Duration::from_millis(600);

/// The light by name, as the ring took it.
const STATE: &str = Light::TOPICS[1];
/// What the ring last drew at rest, from its own write receipts.
const DRAWN: &str = "light/drawn";

/// One ask, its answer waiting for the ring.
struct Waiting {
    request: Request,
    began_us: u64,
    wanted: Light,
    said: String,
}

pub struct Calls {
    bus: Bus,
    server: Server,
    /// Wakes the loop as the ring says its light.
    state: Subscriber,
    /// The newest light the ring said, as it reached here: the bus stores a
    /// value only after it has sent it, so on waking the stored one is still
    /// the one before.
    newest: Option<Message>,
    wanted: Publisher,
    outcomes: Outcomes,
    waiting: Option<Waiting>,
    /// The number of the next act whose ask carried no id.
    next: u64,
    pub answered: u64,
}

impl Calls {
    pub fn on(bus: &Bus, scene: Option<&SceneClock>) -> io::Result<Self> {
        let mut callers = CALLERS.to_vec();
        // Off a lamp no unit is named: this process's own user, as `pai-act`
        // takes its own private asks (its `callers`).
        let container = std::env::var("LAMPOS_CONTAINER").as_deref() == Ok("1");
        if GUESSES_SAME_USER_CALLERS || container {
            callers.push(Writer::same_user());
        }
        Self::with(
            bus,
            scene,
            Server::bind_private(bus, SERVICE, TYPE, SOURCE, &callers)?,
        )
    }

    fn with(bus: &Bus, scene: Option<&SceneClock>, server: Server) -> io::Result<Self> {
        Ok(Self {
            bus: bus.clone(),
            server,
            state: bus.subscribe_typed(STATE, SOURCE, Light::TYPE)?,
            newest: None,
            wanted: bus.publisher_declared(Light::TOPICS[0], &Light::declaration(), SOURCE)?,
            outcomes: match scene {
                Some(scene) => Outcomes::on_scene(bus, scene)?,
                None => Outcomes::on(bus)?,
            },
            waiting: None,
            next: 0,
            answered: 0,
        })
    }

    /// The socket to wait on: the ring's word while an ask waits for it, and
    /// the next ask otherwise.
    pub fn socket(&self) -> BorrowedFd<'_> {
        if self.waiting.is_some() {
            self.state.as_fd()
        } else {
            self.server.as_fd()
        }
    }

    /// How long until the ask that waits, if any, is given up.
    pub fn rest(&self, now_us: u64) -> Duration {
        self.waiting.as_ref().map_or(Duration::MAX, |waiting| {
            CONFIRM_WAIT.saturating_sub(since(waiting.began_us, now_us))
        })
    }

    /// Answer the ask that waits, once the ring shows its light or its time is
    /// up, and take the next, at `now_us`. True when a light was asked for: it
    /// is on `light/command`, to be settled at once.
    pub fn look(&mut self, now_us: u64) -> bool {
        while let Ok(Some(said)) = self.state.recv(Duration::ZERO) {
            self.newest = Some(said);
        }
        if let Some(waiting) = self.waiting.take() {
            let outcome = if self.shown().as_ref() == Some(&waiting.wanted) {
                Outcome::Done(waiting.said)
            } else if since(waiting.began_us, now_us) >= CONFIRM_WAIT {
                Outcome::Failed(jobs::UNCONFIRMED.into())
            } else {
                self.waiting = Some(waiting);
                return false;
            };
            self.answer(waiting.request, &outcome, waiting.began_us, now_us);
        }
        let request = match self.server.recv(Duration::ZERO) {
            Ok(Some(request)) => request,
            Ok(None) => return false,
            Err(error) => {
                eprintln!("pai-light: {SERVICE}: {error}");
                return false;
            }
        };
        if request.body["name"] != jobs::LIGHT {
            let failed = Outcome::Failed("I can't do that.".into());
            self.answer(request, &failed, now_us, now_us);
            return false;
        }
        match jobs::job(&request.body["args"], self.shown(), self.covered()) {
            Job::Ask { light, said } => {
                if self.wanted.publish_json(now_us, &light).is_err() {
                    let failed = Outcome::Failed("I could not ask for my light to change.".into());
                    self.answer(request, &failed, now_us, now_us);
                    return false;
                }
                self.waiting = Some(Waiting {
                    request,
                    began_us: now_us,
                    wanted: light,
                    said,
                });
                true
            }
            Job::Over(outcome) => {
                self.answer(request, &outcome, now_us, now_us);
                false
            }
        }
    }

    /// The light the ring says it shows, while it says it.
    fn shown(&self) -> Option<Light> {
        self.newest
            .as_ref()
            .filter(|said| !said.header.expired_by(&self.bus.now()))
            .and_then(light_in)
    }

    /// Whether something is drawn over the person's light. The newest drawn
    /// counts whatever its age: during a turn the ring draws the turn's faces
    /// and says nothing of its light.
    fn covered(&self) -> bool {
        let drawn = self.bus.latest(DRAWN).ok().flatten();
        match (drawn.as_ref().and_then(light_in), self.shown()) {
            (Some(drawn), Some(shown)) => drawn != shown,
            _ => false,
        }
    }

    /// The answer to `request`, and the act's one end on `robot/outcome` under
    /// the asker's id and cause.
    fn answer(&mut self, request: Request, outcome: &Outcome, began_us: u64, now_us: u64) {
        let field = |name: &str| request.body[name].as_str().map(str::to_owned);
        let to = (request.body["name"] == jobs::LIGHT)
            .then(|| jobs::asked(&request.body["args"]))
            .flatten();
        let id = field("id").filter(|id| is_id(id)).unwrap_or_else(|| {
            self.next += 1;
            format!("light.call.{began_us}.{}", self.next)
        });
        let (went, why) = match (&to, outcome) {
            (None, _) => (Went::Dropped, Some("unknown_operation")),
            (_, Outcome::Failed(_)) => (Went::Failed, Some("uncertain")),
            _ => (Went::Did, None),
        };
        let told = self.outcomes.publish(now_us, |at_us| RobotOutcome {
            ask: id,
            cause: field("cause").filter(|cause| is_id(cause)),
            who: Actor::Light,
            what: RobotOutcome::act(jobs::LIGHT, to.as_deref())
                .unwrap_or_else(|| jobs::LIGHT.to_owned()),
            outcome: went,
            why: why.filter(|why| is_code(why)).map(str::to_owned),
            by: None,
            by_ask: None,
            from: None,
            at_us,
            took_ms: now_us.saturating_sub(began_us) / 1_000,
            undone: Vec::new(),
            heard: None,
        });
        if !told {
            eprintln!("pai-light: {SERVICE}: an end was not told");
        }
        // The few words after it go by what was asked: "Brighter.", or "Done.".
        let mut line = outcome.line_for(&format!("light_{}", to.unwrap_or_default()));
        let result = line
            .get_mut("result")
            .and_then(serde_json::Value::as_object_mut);
        if let (Some(now), Some(result)) = (self.shown(), result) {
            result.insert("light".to_owned(), serde_json::json!(now));
        }
        self.answered += 1;
        if let Err(error) = self.server.reply(request, Ok(line)) {
            eprintln!("pai-light: {SERVICE}: an answer was not sent: {error}");
        }
    }
}

fn since(from_us: u64, now_us: u64) -> Duration {
    Duration::from_micros(now_us.saturating_sub(from_us))
}

/// The light a message says, if there is such a light.
fn light_in(message: &Message) -> Option<Light> {
    let light = message.parse::<Light>().ok()?;
    light.check().ok()?;
    Some(light)
}

#[cfg(test)]
#[path = "calls_tests.rs"]
mod tests;
