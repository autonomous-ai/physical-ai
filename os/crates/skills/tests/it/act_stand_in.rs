//! `pai-act` for this crate's tests: it answers `act/ask`, keeps every ask, and passes a light on
//! `light/request` as `pai-act` does, for a test's ring to take.
use pai_bus::{Bus, Writer, caller::Caller, service::Server};
use pai_msgs::{ActAskReply, ActRequest, ActionKind, Claim, Light, LightRequest, Priority};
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

/// It answers until it is dropped.
pub struct ActStandIn {
    asked: Arc<Mutex<Vec<ActRequest>>>,
    refuses: Arc<Mutex<Option<String>>>,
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
        let (asked, refuses, over) = (Arc::default(), Arc::default(), Arc::default());
        let mut stand_in = Self {
            asked: Arc::clone(&asked),
            refuses: Arc::clone(&refuses),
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
                let turn = if why.is_some() { "refused" } else { "given" };
                let said = ActAskReply {
                    turn: turn.into(),
                    why,
                    ..ActAskReply::default()
                };
                let _ = door.reply(request, Ok(json!(said)));
            }
        }));
        stand_in
    }

    /// Every ask from now on is refused for `why`, or taken again.
    pub fn refuse(&self, why: Option<&str>) {
        *self.refuses.lock().unwrap() = why.map(str::to_owned);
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
