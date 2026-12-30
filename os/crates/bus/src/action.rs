//! Long-running work over two services and three topics. The actuator owner
//! polls both services, arbitrates goals and calls finish only after stopping.
//! All event observers see all goals. Correlate by goal_id, never by arrival.
use crate::{
    Bus, Declaration, Kind, Publisher, Subscriber,
    service::{self, Caller, Request, Writer},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io,
    os::fd::{AsFd, BorrowedFd},
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

/// What a cancel of a goal that has ended, or never was, is answered.
pub const UNKNOWN_GOAL: &str = "unknown goal";

#[must_use = "accept or refuse each goal immediately"]
pub struct Goal {
    /// Admission deadline inherited from the original goal service call.
    pub deadline: Instant,
    pub caller: Caller,
    pub call_id: String,
    pub body: Value,
    request: Request,
    server: String,
}

pub struct Cancel {
    pub caller: Caller,
    pub goal_id: String,
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Succeeded,
    Cancelled,
    Failed,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Feedback {
    pub goal_id: String,
    pub body: Value,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Completion {
    pub goal_id: String,
    pub outcome: Outcome,
    pub body: Value,
}

#[derive(Deserialize)]
struct Status {
    goals: Vec<String>,
}

#[derive(Deserialize)]
struct Cancellation {
    goal_id: String,
}

// Check the action itself before suffixes could turn an empty type or
// one-component name into a valid service invisible to action discovery.
fn validate<'a>(name: &str, stem: &'a str) -> io::Result<std::borrow::Cow<'a, str>> {
    let stem = crate::compat::schema_for(stem, crate::compat::native_robot());
    crate::name::topic(name)?;
    crate::name::type_name(&stem)?;
    if !name.contains('/') || !matches!(stem.rsplit_once('/'), Some(("pai_msgs", _))) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected an action named part/verb with type pai_msgs/Name",
        ));
    }
    // Preflight the longest pair before creating any goal declarations.
    crate::name::topic(&format!("{name}/cancel/request"))?;
    crate::name::type_name(&format!("{stem}CancelRequest"))?;
    Ok(stem)
}

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

// Bound both the latest snapshot and retained service requests. A caller
// retrying with the same call_id is already coalesced by the service.
const MAX_ACTIVE: usize = 256;
const MAX_CANCELS: usize = 8;

struct Active {
    owner: Caller,
    waiters: Vec<Request>,
}

impl Active {
    fn owned_by(&self, caller: &Caller) -> bool {
        // Off Linux (the simulator on a developer's machine) no kernel names a
        // unit: the goal is then its own process's. Never built for Linux.
        #[cfg(not(target_os = "linux"))]
        if self.owner.unit.is_none() && caller.unit.is_none() {
            return self.owner.pid == caller.pid && self.owner.uid == caller.uid;
        }
        self.owner.unit.is_some() && self.owner.unit == caller.unit && self.owner.uid == caller.uid
    }
}

pub struct Server {
    goals: service::Server,
    cancels: service::Server,
    feedback: Publisher,
    result: Publisher,
    status: Publisher,
    bus: Bus,
    active: BTreeMap<String, Active>,
    next: u64,
}

impl Server {
    pub fn bind(
        bus: &Bus,
        name: &str,
        type_name: &str,
        source: &str,
        allowed: &[Writer],
    ) -> io::Result<Self> {
        Self::open(bus, name, type_name, source, |_, n, t| {
            service::Server::bind(bus, n, t, source, allowed)
        })
    }

    #[cfg(any(test, feature = "test-seam"))]
    pub fn bind_for_test(
        bus: &Bus,
        name: &str,
        type_name: &str,
        source: &str,
        allowed: &[Writer],
        caller: Caller,
    ) -> io::Result<Self> {
        Self::open(bus, name, type_name, source, |_, n, t| {
            service::Server::bind_for_test(bus, n, t, source, allowed, caller.clone())
        })
    }

    /// Only the goal service carries private data. Keep the public
    /// feedback, result, status and cancellation free of private content.
    pub fn bind_private(
        bus: &Bus,
        name: &str,
        type_name: &str,
        source: &str,
        allowed: &[Writer],
    ) -> io::Result<Self> {
        Self::open(bus, name, type_name, source, |goal, n, t| {
            let bind = if goal {
                service::Server::bind_private
            } else {
                service::Server::bind
            };
            bind(bus, n, t, source, allowed)
        })
    }

    #[cfg(any(test, feature = "test-seam"))]
    pub fn bind_private_for_test(
        bus: &Bus,
        name: &str,
        type_name: &str,
        source: &str,
        allowed: &[Writer],
        caller: Caller,
    ) -> io::Result<Self> {
        Self::open(bus, name, type_name, source, |goal, n, t| {
            let bind = if goal {
                service::Server::bind_private_for_test
            } else {
                service::Server::bind_for_test
            };
            bind(bus, n, t, source, allowed, caller.clone())
        })
    }

    fn open(
        bus: &Bus,
        name: &str,
        stem: &str,
        source: &str,
        bind: impl Fn(bool, &str, &str) -> io::Result<service::Server>,
    ) -> io::Result<Self> {
        let stem = validate(name, stem)?;
        let goals = bind(true, &format!("{name}/goal"), &format!("{stem}Goal"))?;
        let cancels = bind(false, &format!("{name}/cancel"), &format!("{stem}Cancel"))?;
        // A new client may submit and finish inside the usual rescan period.
        let bus = bus.clone().rescan_every(Duration::ZERO);
        let publisher = |suffix: &str, kind| {
            let declaration = Declaration::new(&format!("{stem}{suffix}"), 1, kind);
            bus.publisher_declared(
                &format!("{name}/{}", suffix.to_lowercase()),
                &declaration,
                source,
            )
        };
        let mut server = Self {
            goals,
            cancels,
            feedback: publisher("Feedback", Kind::Event)?,
            result: publisher("Result", Kind::Event)?,
            status: publisher("Status", Kind::Latest)?,
            bus,
            active: BTreeMap::new(),
            next: 0,
        };
        // It takes goals also where that can't be told yet.
        let _ = server.snapshot();
        Ok(server)
    }

    fn snapshot(&mut self) -> io::Result<()> {
        let goals: Vec<_> = self.active.keys().collect();
        self.status
            .publish_json(self.bus.now().monotonic_us, &json!({"goals":goals}))?;
        Ok(())
    }

    pub fn goal_fd(&self) -> BorrowedFd<'_> {
        self.goals.as_fd()
    }
    pub fn cancel_fd(&self) -> BorrowedFd<'_> {
        self.cancels.as_fd()
    }

    pub fn recv_goal(&mut self, timeout: Duration) -> io::Result<Option<Goal>> {
        Ok(self.goals.recv(timeout)?.map(|mut request| Goal {
            deadline: request.deadline,
            caller: request.caller.clone(),
            call_id: request.call_id.clone(),
            body: request.body.take(),
            request,
            server: self.status.boot().into(),
        }))
    }

    fn check(&self, goal: &Goal) -> io::Result<()> {
        if goal.server != self.status.boot() {
            return Err(invalid("goal belongs to another server"));
        }
        Ok(())
    }

    pub fn refuse(&mut self, goal: Goal, reason: &str) -> io::Result<()> {
        self.check(&goal)?;
        let no = Ok(json!({"accepted":false,"reason":reason}));
        answer(&mut self.goals, goal.request, no)
    }

    pub fn accept(&mut self, goal: Goal) -> io::Result<String> {
        self.check(&goal)?;
        if self.active.len() >= MAX_ACTIVE {
            self.refuse(goal, "busy")?;
            return Err(io::ErrorKind::WouldBlock.into());
        }
        self.next += 1;
        let id = format!("{}-{}", self.status.boot(), self.next);
        self.active.insert(
            id.clone(),
            Active {
                owner: goal.request.caller.clone(),
                waiters: Vec::new(),
            },
        );
        // Which goals are active is told for whoever looks. That it can't be kept is no reason to do less.
        let _ = self.snapshot();
        let yes = Ok(json!({"accepted":true,"goal_id":id}));
        if let Err(error) = answer(&mut self.goals, goal.request, yes) {
            self.active.remove(&id);
            let _ = self.snapshot();
            return Err(error);
        }
        Ok(id)
    }

    /// A positive reply stays pending until finish. Unknown goals cannot
    /// confirm a stop. Only the first pending request signals the worker.
    pub fn recv_cancel(&mut self, timeout: Duration) -> io::Result<Option<Cancel>> {
        let Some(mut request) = self.cancels.recv(timeout)? else {
            return Ok(None);
        };
        let Ok(Cancellation { goal_id }) = serde_json::from_value(request.body.take()) else {
            answer(
                &mut self.cancels,
                request,
                Err("invalid cancellation".into()),
            )?;
            return Ok(None);
        };
        let Some(active) = self.active.get_mut(&goal_id) else {
            answer(&mut self.cancels, request, Err(UNKNOWN_GOAL.into()))?;
            return Ok(None);
        };
        if !active.owned_by(&request.caller) {
            answer(&mut self.cancels, request, Err("not allowed".into()))?;
            return Ok(None);
        }
        let waiters = &mut active.waiters;
        if waiters.len() >= MAX_CANCELS {
            answer(
                &mut self.cancels,
                request,
                Err("too many cancellations".into()),
            )?;
            return Ok(None);
        }
        let stop = waiters.is_empty().then(|| Cancel {
            caller: request.caller.clone(),
            goal_id,
        });
        waiters.push(request);
        Ok(stop)
    }

    /// Reject all pending stops without completing the goal. The reason is public.
    pub fn refuse_cancel(&mut self, goal_id: &str, reason: &str) -> io::Result<()> {
        let active = self
            .active
            .get_mut(goal_id)
            .ok_or(io::ErrorKind::NotFound)?;
        if active.waiters.is_empty() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let mut sent = Ok(());
        for request in active.waiters.drain(..) {
            sent = sent.and(answer(&mut self.cancels, request, Err(reason.into())));
        }
        sent
    }

    pub fn feedback(&mut self, goal_id: &str, body: &Value) -> io::Result<()> {
        if !self.active.contains_key(goal_id) {
            return Err(io::ErrorKind::NotFound.into());
        }
        self.feedback.publish_json(
            self.bus.now().monotonic_us,
            &json!({"goal_id":goal_id,"body":body}),
        )?;
        Ok(())
    }

    /// Call only when the work is over. Even a send reporting an I/O error
    /// can have reached a listener. Never publish that result a second time.
    pub fn finish(&mut self, goal_id: &str, outcome: Outcome, body: &Value) -> io::Result<()> {
        let active = self.active.remove(goal_id).ok_or(io::ErrorKind::NotFound)?;
        let before = self.result.totals().published;
        let mut sent = self
            .result
            .publish_json(
                self.bus.now().monotonic_us,
                &json!({"goal_id":goal_id,"outcome":outcome,"body":body}),
            )
            .map(|_| ());
        if self.result.totals().published == before
            && matches!(&sent, Err(e) if e.kind() == io::ErrorKind::InvalidInput)
        {
            // Oversize is rejected before any send. Let the owner shrink it.
            self.active.insert(goal_id.into(), active);
            return sent;
        }
        sent = sent.and(self.snapshot());
        for request in active.waiters {
            let stopped = Ok(json!({"stopped":true}));
            sent = sent.and(answer(&mut self.cancels, request, stopped));
        }
        sent
    }
}

/// Answers whoever asked. One that has left, or can't be reached, is no failure of the server's: its other work
/// goes on, and the service keeps the answer for one that asks again.
fn answer(
    asked: &mut service::Server,
    request: Request,
    answer: Result<Value, String>,
) -> io::Result<()> {
    match asked.reply(request, answer) {
        Err(error) if error.kind() != io::ErrorKind::InvalidInput => Ok(()),
        done => done,
    }
}

struct Heard {
    feedback: Subscriber,
    result: Subscriber,
}

pub struct Client {
    goals: service::Client,
    cancels: service::Client,
    /// None of a client that only asks ([`Client::asking_private`]).
    heard: Option<Heard>,
    bus: Bus,
    status_topic: String,
    status_type: String,
}

impl Client {
    pub fn new(bus: &Bus, name: &str, stem: &str, source: &str) -> io::Result<Self> {
        let stem = validate(name, stem)?;
        let goals =
            service::Client::new(bus, &format!("{name}/goal"), &format!("{stem}Goal"), source)?;
        Self::open(bus, name, &stem, source, goals, true)
    }

    pub fn new_private(bus: &Bus, name: &str, stem: &str, source: &str) -> io::Result<Self> {
        Self::private(bus, name, stem, source, true)
    }

    /// [`Self::new_private`] for a caller that never reads how its goals go: it hears no feedback and
    /// no result. Listening and not reading leaves both queues full, and every later one counted as lost.
    pub fn asking_private(bus: &Bus, name: &str, stem: &str, source: &str) -> io::Result<Self> {
        Self::private(bus, name, stem, source, false)
    }

    fn private(bus: &Bus, name: &str, stem: &str, source: &str, hears: bool) -> io::Result<Self> {
        let stem = validate(name, stem)?;
        let goals = service::Client::new_private(
            bus,
            &format!("{name}/goal"),
            &format!("{stem}Goal"),
            source,
        )?;
        Self::open(bus, name, &stem, source, goals, hears)
    }

    fn open(
        bus: &Bus,
        name: &str,
        stem: &str,
        source: &str,
        goals: service::Client,
        hears: bool,
    ) -> io::Result<Self> {
        let cancels = service::Client::new(
            bus,
            &format!("{name}/cancel"),
            &format!("{stem}Cancel"),
            source,
        )?;
        let heard = if hears {
            Some(Heard {
                feedback: bus.subscribe_typed(
                    &format!("{name}/feedback"),
                    source,
                    &format!("{stem}Feedback"),
                )?,
                result: bus.subscribe_typed(
                    &format!("{name}/result"),
                    source,
                    &format!("{stem}Result"),
                )?,
            })
        } else {
            None
        };
        Ok(Self {
            goals,
            cancels,
            heard,
            bus: bus.clone(),
            status_topic: format!("{name}/status"),
            status_type: format!("{stem}Status"),
        })
    }

    pub fn goal(
        &mut self,
        call_id: &str,
        body: &Value,
        timeout: Duration,
    ) -> io::Result<Result<String, String>> {
        let reply = self.goals.call(call_id, body, timeout)?;
        match reply["accepted"].as_bool() {
            Some(true) => reply["goal_id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .map(|id| Ok(id.to_owned())),
            Some(false) => reply["reason"]
                .as_str()
                .map(|reason| Err(reason.to_owned())),
            None => None,
        }
        .ok_or_else(|| invalid("invalid goal reply"))
    }

    pub fn cancel(&mut self, call_id: &str, goal_id: &str, timeout: Duration) -> io::Result<()> {
        let reply = self
            .cancels
            .call(call_id, &json!({"goal_id":goal_id}), timeout)?;
        if reply["stopped"] != true {
            return Err(invalid("stop not confirmed"));
        }
        Ok(())
    }

    pub fn feedback(&mut self, timeout: Duration) -> io::Result<Option<Feedback>> {
        receive(&mut self.heard()?.feedback, timeout)
    }

    pub fn result(&mut self, timeout: Duration) -> io::Result<Option<Completion>> {
        receive(&mut self.heard()?.result, timeout)
    }

    fn heard(&mut self) -> io::Result<&mut Heard> {
        self.heard
            .as_mut()
            .ok_or_else(|| io::ErrorKind::Unsupported.into())
    }

    /// Last known snapshot. An empty list before the first publication.
    pub fn status(&self) -> io::Result<Vec<String>> {
        let Some(message) = self.bus.latest(&self.status_topic)? else {
            return Ok(Vec::new());
        };
        if message.header.type_name.as_ref() != Some(&self.status_type) {
            return Err(invalid("wrong status type"));
        }
        Ok(serde_json::from_slice::<Status>(&message.payload)?.goals)
    }
}

fn receive<T: serde::de::DeserializeOwned>(
    subscriber: &mut Subscriber,
    timeout: Duration,
) -> io::Result<Option<T>> {
    subscriber
        .recv(timeout)?
        .map(|m| serde_json::from_slice(&m.payload).map_err(io::Error::from))
        .transpose()
}
