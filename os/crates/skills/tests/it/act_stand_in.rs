//! `pai-act` for this crate's tests: it answers `act/ask`, keeps every ask, and passes a light on
//! `light/request` as `pai-act` does, for a test's ring to take. A move or an act it says done at once, or
//! as a test says.
use pai_bus::{Bus, Publisher, Writer, caller::Caller, service::Server};
use pai_msgs::{
    ActAskReply, ActProgress, ActRequest, ActionKind, Actor, Claim, Light, LightRequest, Priority,
    RobotOutcome, Went,
};
use serde_json::json;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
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
    starts: Arc<Mutex<Publisher>>,
    /// The pretend voice a line is said at; none, once [`ActStandIn::says`] says.
    voice: Arc<Mutex<Option<PathBuf>>>,
    bus: Bus,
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
        let starts = bus
            .publisher_declared(ActProgress::TOPIC, &ActProgress::declaration(), "act")
            .unwrap();
        let starts = Arc::new(Mutex::new(starts));
        let voice: Arc<Mutex<Option<PathBuf>>> = Arc::default();
        let ends = Arc::new(Mutex::new(Some((Went::Did, None))));
        let (asked, refuses, over) = (Arc::default(), Arc::default(), Arc::default());
        let mut stand_in = Self {
            asked: Arc::clone(&asked),
            refuses: Arc::clone(&refuses),
            ends: Arc::clone(&ends),
            outcomes: Arc::clone(&outcomes),
            starts: Arc::clone(&starts),
            voice: Arc::clone(&voice),
            bus: bus.clone(),
            over: Arc::clone(&over),
            thread: None,
        };
        // The lines under way, by their ask, to take back.
        let said_now: Arc<Mutex<HashMap<String, UnixStream>>> = Arc::default();
        stand_in.thread = Some(std::thread::spawn(move || {
            let mut lit: HashMap<String, LightRequest> = HashMap::new();
            while !over.load(Ordering::SeqCst) {
                let Ok(Some(request)) = door.recv(Duration::from_millis(5)) else {
                    continue;
                };
                let ask: ActRequest = serde_json::from_value(request.body.clone()).unwrap();
                ask.check().unwrap();
                let speaks_at = voice.lock().unwrap().clone();
                let line = ask.action.kind == ActionKind::Talk
                    || said_now.lock().unwrap().contains_key(&ask.action.what);
                // A line is seen at the pretend voice, where there is one.
                if !(line && speaks_at.is_some()) {
                    asked.lock().unwrap().push(ask.clone());
                }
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
                let goes = line && why.is_none();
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
                let Some(at) = speaks_at.filter(|_| goes) else {
                    continue;
                };
                if ask.action.kind == ActionKind::Withdraw {
                    if let Some(mut line) = said_now.lock().unwrap().remove(&ask.action.what) {
                        let _ = writeln!(line, "{}", pai_voice::say::CANCEL_LINE);
                    }
                    continue;
                }
                let (starts, outcomes) = (Arc::clone(&starts), Arc::clone(&outcomes));
                let Ok(stream) = UnixStream::connect(&at) else {
                    says(&outcomes, &ask, (Went::Failed, Some("not_reached")));
                    continue;
                };
                let taken_back_by = stream.try_clone().unwrap();
                said_now
                    .lock()
                    .unwrap()
                    .insert(ask.id.clone(), taken_back_by);
                let said_now = Arc::clone(&said_now);
                std::thread::spawn(move || {
                    let end = say_at(stream, &ask, &starts);
                    said_now.lock().unwrap().remove(&ask.id);
                    says(&outcomes, &ask, end);
                });
            }
        }));
        stand_in
    }

    /// Every line from now on is said at the pretend voice's socket `at`, and every sound played there.
    pub fn speaks_at(self, at: &Path) -> Self {
        let voice = at.to_owned();
        drop(pai_ipc::speak::fake_speak(
            &self.bus,
            "pai-skills.service",
            move |ask| {
                let mut ask = ask.clone();
                if let Some(file) = ask.as_object_mut().and_then(|ask| ask.remove("file")) {
                    ask["sound"] = file;
                }
                let Ok(mut stream) = UnixStream::connect(&voice) else {
                    return "dropped";
                };
                let _ = writeln!(stream, "{ask}");
                let told = BufReader::new(stream).lines().map_while(Result::ok);
                let mut told =
                    told.filter_map(|line| serde_json::from_str::<serde_json::Value>(&line).ok());
                let end = told.find_map(|told| told["outcome"].as_str().map(str::to_owned));
                match end.as_deref() {
                    Some("spoken" | "said" | "played") => "spoken",
                    Some("refused") => "refused:busy",
                    _ => "dropped",
                }
            },
        ));
        *self.voice.lock().unwrap() = Some(at.to_owned());
        self
    }

    /// The voice begins the line `ask`.
    pub fn begins(&self, ask: &ActRequest) {
        begins(&self.starts, ask);
    }

    /// The line `ask` ended.
    pub fn says(&self, ask: &ActRequest, end: End) {
        says(&self.outcomes, ask, end);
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

/// The line `ask` said at the pretend voice, `voice`: its start is told as the voice tells it, and how it ended comes
/// back.
fn say_at(mut voice: UnixStream, ask: &ActRequest, starts: &Mutex<Publisher>) -> End {
    let skill = ask
        .source()
        .and_then(|source| source.strip_prefix("skill:"));
    let by_us = ask.action.args[ActRequest::BEGINS_BY].as_u64().unwrap();
    let left_ms = by_us.saturating_sub(pai_ipc::monotonic_us()) / 1_000;
    let mut line = json!({"skill": skill, "expires_in_ms": left_ms, "start_before_us": by_us,
        "priority": if ask.goes_first() { 8 } else { 5 }});
    match &ask.piece {
        Some(piece) => {
            line["text"] = json!(piece.text);
            line["exact"] = json!(true);
        }
        None => line["note"] = json!(ask.action.what),
    }
    let _ = writeln!(voice, "{line}");
    for told in BufReader::new(voice).lines().map_while(Result::ok) {
        let told: serde_json::Value = serde_json::from_str(&told).unwrap();
        if told["event"] == "begun" {
            begins(starts, ask);
        }
        let Some(outcome) = told["outcome"].as_str() else {
            continue;
        };
        return match outcome {
            "spoken" | "said" => (Went::Did, None),
            "expired" => (Went::Dropped, Some("late")),
            _ if told["why"] == pai_voice::say::STOPPED_BY_ASKER => {
                (Went::Dropped, Some("withdrawn"))
            }
            _ => (Went::Dropped, Some("dropped")),
        };
    }
    (Went::Failed, Some("unsaid"))
}

fn begins(starts: &Mutex<Publisher>, ask: &ActRequest) {
    let now_us = pai_ipc::monotonic_us();
    let of = (ask.id.as_str(), ask.cause.as_deref());
    let told = ActProgress::started(of, Actor::Voice, "say".into(), now_us, 0).unwrap();
    starts.lock().unwrap().publish_json(now_us, &told).unwrap();
}

fn says(outcomes: &Mutex<Publisher>, ask: &ActRequest, end: End) {
    tell_of(outcomes, ask, (Actor::Voice, "say".into()), end);
}

/// The one end of `ask`, as the body's or an act's.
pub fn tell(outcomes: &Mutex<Publisher>, ask: &ActRequest, end: End) {
    let verb = if ask.action.kind == ActionKind::Act {
        "act"
    } else {
        "move"
    };
    let what = RobotOutcome::act(verb, Some(&ask.action.what)).unwrap();
    tell_of(outcomes, ask, (Actor::Body, what), end);
}

fn tell_of(
    outcomes: &Mutex<Publisher>,
    ask: &ActRequest,
    (who, what): (Actor, String),
    (outcome, why): End,
) {
    let told = RobotOutcome {
        ask: ask.id.clone(),
        cause: ask.cause.clone(),
        who,
        what,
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
