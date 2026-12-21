//! The real `pai-light` on a bus of its own: what is asked comes out on
//! `light/show`, a loser is told, an ask ends with one `robot/outcome`, and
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
        Self(
            Command::new(env!("CARGO_BIN_EXE_pai-light"))
                .arg("--bus-root")
                .arg(root)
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

/// An ask with an `id` ends with one `robot/outcome`: done once its light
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
    let mut outcomes = bus.subscribe(RobotOutcome::TOPIC, "test").unwrap();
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
