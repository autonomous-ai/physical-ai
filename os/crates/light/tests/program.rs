//! The real `pai-light` on a bus of its own: what is asked comes out on
//! `light/show`, a loser is told, an ask ends with one end on `act/progress`, and
//! killed and started again it goes on with the person's light
//! (`docs/light.md`).
use pai_bus::{Bus, kernel_boot_id, monotonic_us};
use pai_msgs::{
    Actor, Claim, Light, LightOutranked, LightReached, LightRequest, LightShow, Priority,
    RobotOutcome, Went,
};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Program(Child);

impl Program {
    fn start(root: &std::path::Path) -> Self {
        Self::start_with(root, &[])
    }

    fn start_with(root: &std::path::Path, more: &[&std::ffi::OsStr]) -> Self {
        Self(
            Command::new(env!("CARGO_BIN_EXE_pai-light"))
                .arg("--bus-root")
                .arg(root)
                .args(more)
                // No unit names a caller here: `light/call` takes this user's own.
                .env("LAMPOS_CONTAINER", "1")
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        )
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn request(source: &str, priority: Priority, colour: &str, for_us: u64) -> LightRequest {
    LightRequest {
        claim: Claim {
            source: source.into(),
            priority,
            clock_id: kernel_boot_id().unwrap().into(),
            until_us: monotonic_us() + for_us,
        },
        light: Light::new(true, colour, 3).unwrap(),
        pattern: None,
        fade_ms: None,
        pixels: None,
        drawn: None,
        id: None,
        cause: None,
    }
}

/// The newest `light/show` that `wanted` takes, within 5 s.
fn shown(bus: &Bus, wanted: impl Fn(&LightShow) -> bool) -> LightShow {
    let started = Instant::now();
    loop {
        let last = bus.latest(LightShow::TOPIC).unwrap();
        if let Some(show) = last.and_then(|message| message.parse::<LightShow>().ok())
            && wanted(&show)
        {
            show.check().unwrap();
            return show;
        }
        assert!(started.elapsed() < Duration::from_secs(5), "never said");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn colour(show: &LightShow) -> Option<&str> {
    show.request
        .as_ref()
        .map(|request| request.light.colour.as_str())
}

#[test]
fn what_is_asked_is_settled_and_a_killed_one_goes_on_with_the_persons_light() {
    let root = tempfile::Builder::new()
        .prefix("lt-")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut person = bus
        .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
        .unwrap();
    let mut asks = bus
        .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
        .unwrap();
    let mut lost = bus.subscribe(LightOutranked::TOPIC, "test").unwrap();
    let program = Program::start(root.path());
    // Nobody has asked since the lamp started: the drawer keeps its own.
    let first = shown(&bus, |_| true);
    assert_eq!((first.person, first.request), (None, None));
    let last = bus.latest(LightShow::TOPIC).unwrap().unwrap();
    assert_eq!(last.header.expires_ms, Some(LightShow::LASTS_MS));

    let blue = Light::new(true, "blue", 2).unwrap();
    person.publish_json(1, &blue).unwrap();
    let show = shown(&bus, |show| show.person.is_some());
    assert_eq!(show.person.as_ref(), Some(&blue));

    // Two ask: the higher is shown, the other is told, and shown once the
    // first lapses, on time and unasked.
    let low = request("skill:low", Priority::Skill, "red", 20_000_000);
    asks.publish_json(1, &low).unwrap();
    shown(&bus, |show| colour(show) == Some("red"));
    let high = request("control:c_1", Priority::Person, "green", 600_000);
    asks.publish_json(2, &high).unwrap();
    shown(&bus, |show| colour(show) == Some("green"));
    let told = lost.recv(Duration::from_secs(5)).unwrap().unwrap();
    let told: LightOutranked = told.parse().unwrap();
    assert_eq!(
        (told.source.as_str(), told.by.as_str()),
        ("skill:low", "control:c_1")
    );
    shown(&bus, |show| colour(show) == Some("red"));
    let late = monotonic_us().saturating_sub(high.claim.until_us);
    assert!(late < 1_000_000, "the next light {late} us after the lapse");

    // Killed: the next one has the person's light from the bus and no
    // request until it is asked again.
    drop(program);
    let taken = shown(&bus, |_| true).taken_at_us;
    let _program = Program::start(root.path());
    let show = shown(&bus, |show| show.taken_at_us != taken);
    assert_eq!((show.person.as_ref(), show.request), (Some(&blue), None));
    // The person's light ends a request that began before it.
    let again = request("skill:low", Priority::Skill, "red", 20_000_000);
    asks.publish_json(3, &again).unwrap();
    shown(&bus, |show| colour(show) == Some("red"));
    let off = Light::new(false, "blue", 2).unwrap();
    person.publish_json(2, &off).unwrap();
    let show = shown(&bus, |show| show.person.as_ref() == Some(&off));
    assert_eq!(show.request, None);
}

/// An ask that comes after its own time, from somebody whose newer light shows: it ends by itself, and the newer light
/// stays for all of its own time. Whoever really gives their light back names it, or no ask at all.
#[test]
fn a_late_ask_leaves_the_newer_light_of_its_asker() {
    let root = tempfile::Builder::new()
        .prefix("ll-")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut asks = bus
        .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
        .unwrap();
    let mut ends = pai_ipc::act_ends::ends(&bus, "test").unwrap();
    let _program = Program::start(root.path());
    shown(&bus, |_| true);
    let asked = |id: &str, colour: &str, for_us: u64| LightRequest {
        id: Some(id.into()),
        ..request("skill:tea", Priority::Skill, colour, for_us)
    };
    let late = asked("old", "red", 0);
    let newer = asked("new", "green", 4_000_000);
    asks.publish_json(1, &newer).unwrap();
    shown(&bus, |show| colour(show) == Some("green"));
    asks.publish_json(2, &late).unwrap();
    let mut end = || {
        let end = ends.recv(Duration::from_secs(5)).unwrap().expect("no end");
        let end: RobotOutcome = end.parse().unwrap();
        (end.ask, end.outcome, end.why)
    };
    let (ask, went, why) = end();
    assert_eq!(
        (ask.as_str(), went, why.as_deref()),
        ("old", Went::Dropped, Some("expired"))
    );
    let still = bus.latest(LightShow::TOPIC).unwrap().unwrap();
    assert_eq!(colour(&still.parse().unwrap()), Some("green"));
    assert_eq!(end().0, "new");
    let lasted = monotonic_us().saturating_sub(newer.claim.until_us);
    assert!(monotonic_us() >= newer.claim.until_us, "it ended early");
    assert!(lasted < 1_000_000, "{lasted}");

    // Given back by its own name, it goes at once.
    asks.publish_json(3, &asked("next", "blue", 20_000_000))
        .unwrap();
    shown(&bus, |show| colour(show) == Some("blue"));
    asks.publish_json(4, &asked("next", "blue", 0)).unwrap();
    shown(&bus, |show| show.request.is_none());
}

/// An ask with an `id` ends with one end on `act/progress`: done once its light
/// was drawn and lapsed, on time and unasked, and told as the program stops.
#[test]
fn an_ask_ends_with_one_outcome_that_says_how_it_went() {
    let root = tempfile::Builder::new()
        .prefix("lo-")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut asks = bus
        .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
        .unwrap();
    let mut ring = bus
        .publisher_declared(LightReached::TOPIC, &LightReached::declaration(), "ring")
        .unwrap();
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "test").unwrap();
    let mut program = Program::start(root.path());
    shown(&bus, |_| true);
    let mut next = || -> RobotOutcome {
        let message = outcomes.recv(Duration::from_secs(5)).unwrap();
        let outcome: RobotOutcome = message.expect("an outcome").parse().unwrap();
        outcome.check().unwrap();
        outcome
    };

    let mut glow = request("skill:glow", Priority::Skill, "red", 700_000);
    glow.id = Some("glow.1".into());
    glow.cause = Some("impulse.7".into());
    asks.publish_json(1, &glow).unwrap();
    shown(&bus, |show| colour(show) == Some("red"));
    let drawn = LightReached {
        source: "skill:glow".into(),
        light: glow.light.clone(),
    };
    ring.publish_json(1, &drawn).unwrap();
    let went = next();
    assert_eq!((went.ask.as_str(), went.who), ("glow.1", Actor::Light));
    assert_eq!(went.cause.as_deref(), Some("impulse.7"));
    assert_eq!(went.what, "light.red");
    assert_eq!((went.outcome, went.why, went.by), (Went::Did, None, None));
    let late = went.at_us.saturating_sub(glow.claim.until_us);
    assert!(late < 1_000_000, "told {late} us after the lapse");
    assert!((500..5_000).contains(&went.took_ms), "{}", went.took_ms);

    // A light that is off is named so. The ring never says it drew it, and
    // the program stops while it holds.
    let mut off = request("skill:glow", Priority::Skill, "red", 20_000_000);
    off.light.on = false;
    off.id = Some("glow.2".into());
    asks.publish_json(2, &off).unwrap();
    shown(&bus, |show| {
        show.request.as_ref().is_some_and(|asked| !asked.light.on)
    });
    let pid = nix::unistd::Pid::from_raw(program.0.id().try_into().unwrap());
    nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGTERM).unwrap();
    assert!(program.0.wait().unwrap().success());
    let went = next();
    assert_eq!(
        (went.ask.as_str(), went.what.as_str()),
        ("glow.2", "light.off")
    );
    assert_eq!(
        (went.outcome, went.why.as_deref()),
        (Went::Dropped, Some("stopped"))
    );
    assert!(outcomes.recv(Duration::ZERO).unwrap().is_none(), "one each");
}

/// On a scene's clock only the outcome is the scene's: its time, stamped as
/// its boot's (`one-clock`). The claim is still the host's: it holds and
/// lapses there, and how long the ask took is measured there.
#[test]
fn on_a_scene_the_outcome_is_the_scenes_and_the_claim_the_hosts() {
    let root = tempfile::Builder::new()
        .prefix("ls-")
        .tempdir_in("/tmp")
        .unwrap();
    let bus_root = root.path().join("b");
    std::fs::create_dir(&bus_root).unwrap();
    let file = root.path().join("scene-clock");
    let flags = [
        "--clock-file".as_ref(),
        file.as_os_str(),
        "--boot-id".as_ref(),
    ];
    // Not a clock, or one flag alone: refused at start.
    std::fs::write(&file, "soon").unwrap();
    let refused = |more: &[&std::ffi::OsStr]| {
        let status = Program::start_with(&bus_root, more).0.wait().unwrap();
        assert!(!status.success());
        status.code()
    };
    assert_eq!(
        refused(&[&flags[..], &["pai-sim-scene".as_ref()]].concat()),
        Some(1)
    );
    assert_eq!(refused(&flags[..2]), Some(2));

    std::fs::write(&file, "5000000 1000").unwrap();
    let bus = Bus::new(&bus_root).unwrap();
    let mut asks = bus
        .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
        .unwrap();
    // Read on the scene's clock: to the host's, its stamps are another boot's.
    let scene = pai_light::SceneClock::new(&file, "pai-sim-scene").unwrap();
    let read = scene.bus(Bus::new(&bus_root).unwrap());
    let mut outcomes = pai_ipc::act_ends::ends(&read, "test").unwrap();
    let _program = Program::start_with(
        &bus_root,
        &[&flags[..], &["pai-sim-scene".as_ref()]].concat(),
    );
    shown(&bus, |_| true);
    let mut glow = request("skill:glow", Priority::Skill, "red", 700_000);
    glow.id = Some("glow.1".into());
    asks.publish_json(1, &glow).unwrap();
    let show = shown(&bus, |show| colour(show) == Some("red"));
    let taken = show.taken_at_us.unwrap();
    assert!(taken <= monotonic_us() && taken + 700_000 >= glow.claim.until_us - 200_000);
    // The scene moves on while the light holds.
    std::fs::write(&file, "9000000 5000").unwrap();
    let message = outcomes
        .recv(Duration::from_secs(5))
        .unwrap()
        .expect("an outcome");
    assert_eq!(
        (message.header.clock.as_deref(), message.header.at_us),
        (Some("pai-sim-scene"), 9_000_000)
    );
    assert!(monotonic_us() >= glow.claim.until_us, "before its lapse");
    let went: RobotOutcome = message.parse().unwrap();
    assert_eq!((went.ask.as_str(), went.at_us), ("glow.1", 9_000_000));
    assert!((500..5_000).contains(&went.took_ms), "{}", went.took_ms);
}

/// A light asked for, as `pai-act` asks it: the ring takes it and says
/// so, and only then is it answered, once, with its end. How long that takes is
/// printed (`--nocapture`), with a skill's light settled meanwhile.
#[test]
fn a_light_asked_for_by_name_is_answered_when_the_ring_shows_it() {
    let root = tempfile::Builder::new()
        .prefix("ln-")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut ring = bus
        .publisher_declared(Light::TOPICS[1], &Light::declaration(), "voice")
        .unwrap();
    ring.publish_json(1, &Light::new(true, "warm", 2).unwrap())
        .unwrap();
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "test").unwrap();
    let mut shows = bus.subscribe(LightShow::TOPIC, "ring").unwrap();
    let _program = Program::start(root.path());
    shown(&bus, |_| true);
    // The ring: it takes the person's light as `light/show` says it.
    let drawing = std::thread::spawn(move || {
        let mut at_us = Vec::new();
        while at_us.len() < 20 {
            let message = shows
                .recv(Duration::from_secs(5))
                .unwrap()
                .expect("a light");
            let show: LightShow = message.parse().unwrap();
            let Some(person) = show.person else { continue };
            if at_us.last().is_none_or(|(last, _)| *last != person) {
                ring.publish_json(monotonic_us(), &person).unwrap();
                at_us.push((person, monotonic_us()));
            }
        }
        at_us
    });
    let mut act =
        pai_bus::service::Client::new_private(&bus, "light/call", "pai_msgs/LightCall", "act")
            .unwrap();
    let (mut asked, mut answered) = (Vec::new(), Vec::new());
    for turn in 0..20 {
        let colour = if turn % 2 == 0 { "blue" } else { "red" };
        let id = format!("ask-{turn}");
        let body = serde_json::json!({"op": "call", "name": "light",
            "args": {"to": colour}, "id": id, "cause": "line-1"});
        let began = monotonic_us();
        asked.push(began);
        let told = act.call(&id, &body, Duration::from_secs(2)).unwrap();
        answered.push(monotonic_us() - began);
        assert_eq!(
            told["result"]["result"],
            format!("My light is {colour} now.")
        );
        let end = outcomes.recv(Duration::from_secs(2)).unwrap().unwrap();
        let end: RobotOutcome = end.parse().unwrap();
        assert_eq!(
            (end.ask, end.who, end.what.as_str(), end.outcome),
            (
                id,
                Actor::Light,
                format!("light.{colour}").as_str(),
                Went::Did
            )
        );
    }
    let drew = drawing.join().unwrap();
    let mut to_ring: Vec<u64> = asked
        .iter()
        .zip(&drew)
        .map(|(asked, (_, at))| at - asked)
        .collect();
    to_ring.sort_unstable();
    answered.sort_unstable();
    println!(
        "ask to the ring: median {} us, worst {} us; ask to the answer: median {} us, worst {} us",
        to_ring[10], to_ring[19], answered[10], answered[19]
    );
}
