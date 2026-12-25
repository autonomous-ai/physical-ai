//! `pai-act` for this crate's tests: it answers `act/ask`, keeps every ask, and passes a light on
//! `light/request` as `pai-act` does, for a test's ring to take. A move or an act it says done at once, or
//! as a test says.
use pai_bus::{Bus, Publisher, Writer, caller::Caller, service::Server};
use pai_msgs::{
    ActAskReply, ActRequest, ActionKind, Actor, Claim, Light, LightRequest, Priority, RobotOutcome,
    Went,
};
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

/// The boot its claims are on.
pub const BOOT: &str = "boot-test";

/// How a move ended, and why.
type End = (Went, Option<&'static str>);

/// It answers until it is dropped.
pub struct ActStandIn {
    asked: Arc<Mutex<Vec<ActRequest>>>,
    refuses: Arc<Mutex<Option<String>>>,
    /// How a move ends as soon as it is asked; none, once [`ActStandIn::end`] says.
    ends: Arc<Mutex<Option<End>>>,
    outcomes: Arc<Mutex<Publisher>>,
    over: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ActStandIn {
    pub fn on(bus: &Bus) -> Self {
        let us = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-skills.service".into()),
        };
        let mut door = Server::bind_private_for_test(
            bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            "act",
            &[Writer::new("pai-skills.service", "root")],
            us,
        )
        .unwrap();
        let mut lights = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "act")
            .unwrap();
        let outcomes = bus
            .publisher_declared(RobotOutcome::TOPIC, &RobotOutcome::declaration(), "act")
            .unwrap();
        let outcomes = Arc::new(Mutex::new(outcomes));
        let ends = Arc::new(Mutex::new(Some((Went::Did, None))));
        let (asked, refuses, over) = (Arc::default(), Arc::default(), Arc::default());
        let mut stand_in = Self {
            asked: Arc::clone(&asked),
            refuses: Arc::clone(&refuses),
            ends: Arc::clone(&ends),
            outcomes: Arc::clone(&outcomes),
            over: Arc::clone(&over),
            thread: None,
        };
        stand_in.thread = Some(std::thread::spawn(move || {
            let mut lit: HashMap<String, LightRequest> = HashMap::new();
            while !over.load(Ordering::SeqCst) {
                let Ok(Some(request)) = door.recv(Duration::from_millis(5)) else {
                    continue;
                };
                let ask: ActRequest = serde_json::from_value(request.body.clone()).unwrap();
                ask.check().unwrap();
                asked.lock().unwrap().push(ask.clone());
                let why = refuses.lock().unwrap().clone();
                let light = match ask.action.kind {
                    _ if why.is_some() => None,
                    ActionKind::Light => {
                        let light = light(&ask);
                        lit.insert(ask.id.clone(), light.clone());
                        Some(light)
                    }
                    ActionKind::Withdraw => lit.remove(&ask.action.what).map(|mut light| {
                        light.claim.until_us = pai_ipc::monotonic_us().saturating_sub(1);
                        light
                    }),
                    _ => None,
                };
                if let Some(light) = light {
                    lights
                        .publish_json(pai_ipc::monotonic_us(), &light)
                        .unwrap();
                }
                let moves = matches!(ask.action.kind, ActionKind::Act | ActionKind::Body);
                let end = (*ends.lock().unwrap()).filter(|_| moves && why.is_none());
                let turn = if why.is_some() { "refused" } else { "given" };
                let said = ActAskReply {
                    turn: turn.into(),
                    why,
                    ..ActAskReply::default()
                };
                let _ = door.reply(request, Ok(json!(said)));
                if let Some(end) = end {
                    tell(&outcomes, &ask, end);
                }
            }
        }));
        stand_in
    }

    /// Every ask from now on is refused for `why`, or taken again.
    pub fn refuse(&self, why: Option<&str>) {
        *self.refuses.lock().unwrap() = why.map(str::to_owned);
    }

    /// Every move from now on ends so as soon as it is asked, or, with none, stays under way.
    pub fn ends(&self, end: Option<End>) {
        *self.ends.lock().unwrap() = end;
    }

    /// The move `ask` ended.
    pub fn end(&self, ask: &ActRequest, end: End) {
        tell(&self.outcomes, ask, end);
    }

    /// The next move asked for, within 5 s.
    pub fn next_move(&self) -> Option<ActRequest> {
        self.move_within(Duration::from_secs(5))
    }

    /// The same, within `most`. What else was asked is left to [`ActStandIn::asked`].
    pub fn move_within(&self, most: Duration) -> Option<ActRequest> {
        let until = std::time::Instant::now() + most;
        loop {
            let mut asked = self.asked.lock().unwrap();
            let at = asked
                .iter()
                .position(|ask| matches!(ask.action.kind, ActionKind::Act | ActionKind::Body));
            if let Some(at) = at {
                return Some(asked.remove(at));
            }
            drop(asked);
            if std::time::Instant::now() >= until {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// What was asked since the last look.
    pub fn asked(&self) -> Vec<ActRequest> {
        std::mem::take(&mut *self.asked.lock().unwrap())
    }

    /// The lights asked for since the last look, a renewal left out: each its colour, `off`, or
    /// `back` as it was given back.
    pub fn lights(&self) -> Vec<String> {
        let mut last = (String::new(), None);
        let mut lights = Vec::new();
        for ask in self.asked() {
            let light = match ask.action.kind {
                ActionKind::Light => (ask.action.what, Some(ask.action.args)),
                ActionKind::Withdraw => ("back".into(), None),
                _ => continue,
            };
            if light != last {
                lights.push(light.0.clone());
                last = light;
            }
        }
        lights
    }
}

impl Drop for ActStandIn {
    fn drop(&mut self) {
        self.over.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The one end of `ask`, as the body's or an act's.
pub fn tell(outcomes: &Mutex<Publisher>, ask: &ActRequest, (outcome, why): End) {
    let verb = if ask.action.kind == ActionKind::Act {
        "act"
    } else {
        "move"
    };
    let told = RobotOutcome {
        ask: ask.id.clone(),
        cause: ask.cause.clone(),
        who: Actor::Body,
        what: RobotOutcome::act(verb, Some(&ask.action.what)).unwrap(),
        outcome,
        why: why.map(str::to_owned),
        by: None,
        by_ask: None,
        from: None,
        at_us: pai_ipc::monotonic_us(),
        took_ms: 0,
        undone: Vec::new(),
        heard: None,
    };
    let mut outcomes = outcomes.lock().unwrap();
    outcomes.publish_json(told.at_us, &told).unwrap();
}

fn light(ask: &ActRequest) -> LightRequest {
    let args = &ask.action.args;
    let number = |name: &str| args.get(name).and_then(serde_json::Value::as_u64);
    let off = ask.action.what == "off";
    LightRequest {
        claim: Claim {
            source: ask.source().unwrap().to_owned(),
            priority: Priority::Skill,
            clock_id: BOOT.into(),
            until_us: pai_ipc::monotonic_us() + number("lasts_ms").unwrap() * 1_000,
        },
        light: Light {
            on: !off,
            colour: if off { "warm" } else { &ask.action.what }.into(),
            level: number("level").unwrap() as u8,
        },
        pattern: args
            .get("pattern")
            .map(|pattern| serde_json::from_value(pattern.clone()).unwrap()),
        fade_ms: number("fade_ms").map(|ms| ms as u32),
        pixels: None,
        drawn: None,
        id: Some(ask.id.clone()),
        cause: ask.cause.clone(),
    }
}
