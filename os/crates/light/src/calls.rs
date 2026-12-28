//! `light/call`: what a person asks of the lamp's own light, by its one tool
//! ([`crate::jobs`]), answered once the ring shows it. Only `pai-act` asks
//! here: every part's ask goes through it, and it alone weighs the gate.
//!
//! An ask is a new light on `light/command`, as the app's is, so
//! [`crate::Asks`] settles it with every other light. The answer waits for
//! `light/state` to say the ring took it, at most [`CONFIRM_WAIT`], and the
//! program's loop goes on meanwhile. One ask at a time: the next is worked out
//! from the light this one left.
use crate::{SOURCE, SceneClock, asks::Outcomes, jobs, jobs::Job, requests::PREVIEW};
use pai_bus::{
    Bus, Message, Publisher, Subscriber, Writer,
    service::{GUESSES_SAME_USER_CALLERS, Request, Server},
};
use pai_ipc::settled::Outcome;
use pai_msgs::{
    Actor, Change, Effect, Light, LightPattern, LightRequest, OutputCaps, Priority, RobotOutcome,
    Went, is_code, is_id,
};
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
/// The source of `pai-act`'s own claims.
const ACT: &str = "pai-act";
/// How long the ring has to show a light before its asker is told it could not
/// be confirmed.
pub const CONFIRM_WAIT: Duration = Duration::from_millis(600);

fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// The light by name, as the ring took it.
const STATE: &str = Light::TOPICS[1];
/// What the ring last drew at rest, from its own write receipts.
const DRAWN: &str = "light/drawn";

/// A light asked for to end by itself, for [`crate::Asks::light_for`] to hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Lit {
    pub id: String,
    /// Who asked, as the call's claim names them: each has one such light at a time.
    pub source: String,
    pub cause: Option<String>,
    pub light: Light,
    pub pattern: Option<LightPattern>,
    /// None: it ends by its `until` alone.
    pub seconds: Option<u64>,
    /// It ends by who is there, sooner than its time.
    pub until: Option<jobs::Until>,
    /// The rank `pai-act` gave its asker: a person's stands over the lamp's own ideas.
    pub priority: Priority,
    /// When a person asked for it, when that is known: a person's stop leaves it.
    pub said_us: Option<u64>,
}

/// One ask, its answer waiting for the ring.
struct Waiting {
    request: Request,
    began_us: u64,
    wanted: Light,
    then: Outcome,
    /// The light before it, in words.
    was: Option<String>,
}

/// What a change of it is told as.
const YOURS: &str = "your light";

/// `light` in words, and that another shows `over` it, if one does: asked for again it is no new light, and
/// they see one all the same.
fn as_it_shows(light: &Light, over: Option<&Light>) -> String {
    let over = match over {
        Some(over) if over != light => ", with another light shown over it",
        _ => "",
    };
    format!("{}{over}", light.in_words())
}

/// What shows over the person's own light.
#[derive(Clone, Debug, Default)]
pub struct Above {
    /// The light held for as long as they are there: a step they ask for goes from it.
    pub lives_by: Option<Light>,
    /// Whichever light that is no sign of the lamp's own.
    pub light: Option<Light>,
    /// Whether somebody is there. None while the world doesn't say.
    pub someone: Option<bool>,
    /// Whether the eyes have seen the place empty.
    pub seen_empty: bool,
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
    /// The newest light asked for a while, until it is taken.
    lit: Option<Lit>,
    /// An asker that takes its light for a while back, until it is answered.
    back: Option<Request>,
    /// The number of the next act whose ask carried no id.
    next: u64,
    pub answered: u64,
    /// When a person last asked for the most light there is, as [`LightShow::more_at_ms`].
    pub more_at_ms: Option<u64>,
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
            lit: None,
            back: None,
            next: 0,
            answered: 0,
            more_at_ms: None,
        })
    }

    /// The light asked for in the last look to end by itself, if one was.
    pub fn for_a_while(&mut self) -> Option<Lit> {
        self.lit.take()
    }

    /// Answers an ask of the last look to take a light for a while back (`op: "withdraw"`), if there
    /// was one: `end`s it by its asker and its id, any of the asker's where it names none.
    pub fn taken_back(&mut self, end: impl FnOnce(&str, Option<&str>) -> bool) {
        if let Some(request) = self.back.take() {
            let source = request.body["claim"]["source"].as_str().unwrap_or_default();
            let of = request.body["of"].as_str();
            // Work that ends without a light has none to take back: that is no refusal.
            let line = if end(source, of) || of.is_none() {
                serde_json::json!({"ok": true})
            } else {
                serde_json::json!({"ok": false, "code": "over"})
            };
            self.reply(request, line);
        }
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
    pub fn look(&mut self, now_us: u64, above: Above) -> bool {
        let Above {
            lives_by,
            light: over,
            someone,
            seen_empty,
        } = above;
        while let Ok(Some(said)) = self.state.recv(Duration::ZERO) {
            self.newest = Some(said);
        }
        if let Some(waiting) = self.waiting.take() {
            let outcome = if self.shown().as_ref() == Some(&waiting.wanted) {
                waiting.then
            } else if since(waiting.began_us, now_us) >= CONFIRM_WAIT {
                Outcome::Failed(jobs::UNCONFIRMED.into())
            } else {
                self.waiting = Some(waiting);
                return false;
            };
            let now = waiting.wanted.in_words();
            let change = waiting.was.map(|was| Change::of(YOURS, &was, &now));
            self.answer(waiting.request, &outcome, change, waiting.began_us, now_us);
        }
        let request = match self.server.recv(Duration::ZERO) {
            Ok(Some(request)) => request,
            Ok(None) => return false,
            Err(error) => {
                eprintln!("pai-light: {SERVICE}: {error}");
                return false;
            }
        };
        if request.body["op"] == "withdraw" {
            self.back = Some(request);
            return false;
        }
        if !self.takes(&request, now_us) {
            let failed = Outcome::Failed("This comes too late.".into());
            self.answer(request, &failed, None, now_us, now_us);
            return false;
        }
        if request.body["name"] != jobs::LIGHT {
            let failed = Outcome::Failed("I can't do that.".into());
            self.answer(request, &failed, None, now_us, now_us);
            return false;
        }
        let args = &request.body["args"];
        if !args[jobs::WHOLE].is_null() && request.body["claim"]["source"] != PREVIEW {
            let failed = Outcome::Failed(jobs::NO_SUCH.into());
            self.answer(request, &failed, None, now_us, now_us);
            return false;
        }
        let shown = self.shown();
        let covered = lives_by.is_some() || self.covered();
        let from = lives_by.filter(|_| shown.is_some() && jobs::goes_from_what_shows(args));
        let base = from.or(shown);
        let was = base.as_ref().map(|base| as_it_shows(base, over.as_ref()));
        let more = !request.body["said_us"].is_null() && jobs::wants_most(args, base.as_ref());
        let mut job = jobs::job(args, base, covered);
        if more {
            let now_ms = wall_ms();
            self.more_at_ms = Some(now_ms);
            if self.held_down(now_ms) {
                let line = jobs::NO_LIMIT_NOW.to_owned();
                job = match job {
                    Job::Ask { light, .. } => Job::Ask { light, said: line },
                    Job::Over(_) => Job::Over(Outcome::Done(line)),
                };
            }
        }
        if let (Job::Ask { light, .. }, Some(asked)) = (&job, jobs::asked(args))
            && asked.ends()
        {
            // For no one: it would be over as it began, and its asker told that it was done.
            if let Some(why) = asked
                .until
                .and_then(|until| until.for_no_one(someone, !light.on, seen_empty))
            {
                let failed = Outcome::Failed(why.into());
                self.answer(request, &failed, None, now_us, now_us);
                return false;
            }
            self.begin(request, light.clone(), &asked, now_us);
            return false;
        }
        match job {
            Job::Ask { light, said } => {
                if self.wanted.publish_json(now_us, &light).is_err() {
                    let failed = Outcome::Failed("I could not ask for my light to change.".into());
                    self.answer(request, &failed, None, now_us, now_us);
                    return false;
                }
                self.waiting = Some(Waiting {
                    request,
                    began_us: now_us,
                    // The same light over a glow is another one to see, and `was` says so.
                    then: if was.as_ref() == Some(&light.in_words()) {
                        Outcome::Already(said)
                    } else {
                        Outcome::Done(said)
                    },
                    wanted: light,
                    was,
                });
                true
            }
            Job::Over(outcome) => {
                let change = was.map(|was| Change::of(YOURS, &was, &was));
                self.answer(request, &outcome, change, now_us, now_us);
                false
            }
        }
    }

    /// Whether something limits the light now (`output/caps`), as the night does.
    fn held_down(&self, now_ms: u64) -> bool {
        let caps = self.bus.latest(OutputCaps::TOPIC).ok().flatten();
        let caps = caps.and_then(|caps| caps.parse::<OutputCaps>().ok());
        caps.is_some_and(|caps| {
            (caps.entries.iter())
                .any(|cap| cap.active_at(now_ms) && cap.light_channel_max.is_some())
        })
    }

    /// Hand on a light that ends by itself, and answer at once: its one end is told as it is over.
    fn begin(&mut self, request: Request, light: Light, asked: &jobs::Asked, now_us: u64) {
        let (pattern, light) = match asked.pattern.map(|kind| jobs::pattern(kind, light.clone())) {
            None => (None, light),
            Some(Some((pattern, light))) => (Some(pattern), light),
            // Off, which moves in no way.
            Some(None) => {
                let failed = Outcome::Failed(jobs::NO_SUCH.into());
                self.answer(request, &failed, None, now_us, now_us);
                return;
            }
        };
        let (id, cause) = self.names(&request, now_us);
        let said = jobs::for_a_while_line(&light, asked.seconds, asked.until);
        let mut line = Outcome::Done(said).line_for("light");
        self.with_light(&mut line);
        let said_us = request.body["said_us"].as_u64();
        // The lamp's own mind asks as `pai-act` itself, which has short lights of its own under
        // that name: they and this one don't end each other. Nor do one that a person asked for and an
        // idea of the lamp's own: theirs stays on top.
        let mind = if said_us.is_some() {
            LightRequest::THEIRS
        } else if asked.until == Some(jobs::Until::Someone) {
            LightRequest::AWAY
        } else {
            LightRequest::OWN
        };
        let source = request.body["claim"]["source"]
            .as_str()
            .filter(|source| *source != ACT)
            .unwrap_or(mind)
            .to_owned();
        self.lit = Some(Lit {
            id,
            source,
            cause,
            light,
            pattern,
            seconds: asked.seconds,
            until: asked.until,
            priority: serde_json::from_value(request.body["claim"]["priority"].clone())
                .unwrap_or(Priority::Idle),
            said_us,
        });
        self.reply(request, line);
    }

    /// A call that names its ask is the light's from here on, until its end is told. Whether its asker
    /// still waits.
    fn takes(&self, request: &Request, now_us: u64) -> bool {
        let field = |name: &str| {
            let text = request.body[name].as_str();
            text.filter(|text| is_id(text)).map(str::to_owned)
        };
        let Some(id) = field("id") else { return true };
        let ask = pai_msgs::ActHeldAsk {
            id,
            cause: field("cause"),
            who: Actor::Light,
            what: jobs::LIGHT.to_owned(),
            at_us: now_us,
        };
        self.outcomes.takes(ask, request.deadline)
    }

    /// The ask's id, or one of this program's where it carries none, and its cause.
    fn names(&mut self, request: &Request, began_us: u64) -> (String, Option<String>) {
        let field = |name: &str| {
            let text = request.body[name].as_str();
            text.filter(|text| is_id(text)).map(str::to_owned)
        };
        let id = field("id").unwrap_or_else(|| {
            self.next += 1;
            format!("light.call.{began_us}.{}", self.next)
        });
        (id, field("cause"))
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
        let drawn = drawn.as_ref().and_then(light_in);
        (self.shown().zip(drawn)).is_some_and(|(shown, drawn)| shown != drawn)
    }

    /// The answer to `request`, and the act's one end on `act/progress` under
    /// the asker's id and cause. `change`: the light before and after, told where it was done.
    fn answer(
        &mut self,
        request: Request,
        outcome: &Outcome,
        change: Option<Change>,
        began_us: u64,
        now_us: u64,
    ) {
        let to = (request.body["name"] == jobs::LIGHT)
            .then(|| jobs::asked(&request.body["args"]))
            .flatten()
            .map(|asked| asked.to);
        let (id, cause) = self.names(&request, began_us);
        let (went, why, effect) = match (&to, outcome) {
            (None, _) => (Went::Dropped, Some("unknown_operation"), None),
            (_, Outcome::Failed(_)) => (Went::Failed, Some("uncertain"), None),
            _ => (Went::Did, None, Effect::of(change.as_slice())),
        };
        let change = change.filter(|_| went == Went::Did);
        let told = self.outcomes.publish(now_us, |at_us| RobotOutcome {
            ask: id,
            cause,
            who: Actor::Light,
            what: RobotOutcome::act(jobs::LIGHT, to.as_deref())
                .unwrap_or_else(|| jobs::LIGHT.to_owned()),
            outcome: went,
            effect,
            changes: change.clone().into_iter().collect(),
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
        self.with_light(&mut line);
        if let Some(change) = change {
            change.beside(&mut line["result"]);
        }
        self.reply(request, line);
    }

    /// The light now, beside what was done.
    fn with_light(&self, line: &mut serde_json::Value) {
        let result = line
            .get_mut("result")
            .and_then(serde_json::Value::as_object_mut);
        if let (Some(now), Some(result)) = (self.shown(), result) {
            result.insert("light".to_owned(), serde_json::json!(now));
        }
    }

    fn reply(&mut self, request: Request, line: serde_json::Value) {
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
