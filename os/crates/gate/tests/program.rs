//! pai-gate as the virtual lamp's scene runs it: on the scene clock
//! (`pai-sim scene-clock`), its `gate/senses` and `gate/hold` are stamped
//! as that clock's and at its time, so the scene's checks see one clock
//! (`one-clock`, `docs/brain-v3-acceptance.md`).
use pai_bus::{Bus, Publisher, Subscriber};
use pai_msgs::{
    ActRequest, ClockStamp, ControlsState, GateAskStopRequest, GateHold, GateMaySay, GateSenses,
    GateStop, HoldTier, MaySay, PrivacySwitch, StopBy, VoiceMute,
};
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A bus of its own under a short path in `/tmp`: a subscriber's socket
/// path must fit a Unix socket address. Removed when the test ends.
fn root(prefix: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in("/tmp")
        .unwrap()
}

/// The running program, ended if a test fails before it stops it.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Running {
    fn stderr(&mut self) -> String {
        let mut text = String::new();
        if let Some(mut stderr) = self.0.stderr.take() {
            let _ = stderr.read_to_string(&mut text);
        }
        text
    }
}

/// The controls' word of the slide, read at `now`.
fn slide(closed: bool, now: u64) -> ControlsState {
    let stamp = ClockStamp {
        clock_id: "boot".into(),
        at_us: now,
        sequence: 1,
    };
    ControlsState {
        stamp: stamp.clone(),
        session_id: "controls".into(),
        enabled: true,
        ready: true,
        fault: None,
        buttons: Vec::new(),
        head_active: false,
        base_ready: true,
        base_held_us: None,
        base_tier: HoldTier::None,
        latest_stop: None,
        latest_mute: None,
        event_sequence: 0,
        rejected_inputs: 0,
        privacy: Some(PrivacySwitch {
            stamp,
            reader_session_id: "reader".into(),
            muted: Some(closed),
            fault: None,
        }),
        no_privacy_slide: false,
    }
}

#[test]
fn on_the_scene_clock_its_senses_and_hold_are_said_on_that_clock() {
    const BOOT: &str = "pai-sim-scene";
    const AT_US: u64 = 5_000_000_000;
    let root = root("gsc");
    let clock = root.path().join("scene-clock");
    std::fs::write(&clock, format!("{AT_US} 1766000000000\n")).unwrap();
    let file = clock.clone();
    let read = move || -> (u64, u64) {
        let text = std::fs::read_to_string(&file).unwrap();
        let mut words = text.split_whitespace();
        (
            words.next().unwrap().parse().unwrap(),
            words.next().unwrap().parse().unwrap(),
        )
    };
    let (wall, monotonic) = (read.clone(), read.clone());
    let bus = Bus::new(root.path().join("bus"))
        .unwrap()
        .clocks(move || wall().1, move || monotonic().0)
        .boot_id(Some(BOOT));
    let mut senses = bus
        .subscribe_typed(GateSenses::TOPIC, "test", GateSenses::TYPE)
        .unwrap();
    let mut hold = bus
        .subscribe_typed(GateHold::TOPIC, "test", GateHold::TYPE)
        .unwrap();
    let mut gate = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-gate"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path().join("bus"))
            .arg("--clock-file")
            .arg(&clock)
            .args(["--boot-id", BOOT])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    let first = |subscriber: &mut pai_bus::Subscriber, gate: &mut Running| loop {
        if let Some(message) = subscriber.recv(Duration::from_millis(100)).unwrap() {
            break message;
        }
        if let Some(status) = gate.0.try_wait().unwrap() {
            panic!("pai-gate ended at its start, {status}: {}", gate.stderr());
        }
        assert!(Instant::now() < deadline, "nothing said in 20 s");
    };
    for message in [first(&mut senses, &mut gate), first(&mut hold, &mut gate)] {
        assert_eq!(message.header.source, "gate");
        assert_eq!(message.header.clock.as_deref(), Some(BOOT));
        assert_eq!(message.header.at_us, AT_US);
    }
}

/// On a lamp there is no other clock: its senses are stamped as this boot's
/// monotonic clock's, so the eyes age an open from when it was given, not from
/// when they read it. A Mac names no boot, and then nothing is stamped.
#[test]
fn on_a_lamp_its_senses_say_which_clock_they_were_given_on() {
    let root = root("gsl");
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut senses = bus
        .subscribe_typed(GateSenses::TOPIC, "test", GateSenses::TYPE)
        .unwrap();
    let _gate = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-gate"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path().join("bus"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let said = senses.recv(Duration::from_secs(10)).unwrap().unwrap();
    assert_eq!(said.header.clock.as_deref(), bus.this_boot());
    assert!(!said.parse::<GateSenses>().unwrap().open);
}

/// On a lamp the slide is `pai-controls`' to tell: a gate that hears another program say that it is
/// open keeps the senses shut.
#[cfg(target_os = "linux")]
#[test]
fn a_slide_another_program_tells_of_opens_nothing() {
    let root = root("gwr");
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut senses = bus
        .subscribe_typed(GateSenses::TOPIC, "test", GateSenses::TYPE)
        .unwrap();
    let mut other = bus
        .publisher_declared(
            ControlsState::TOPIC,
            &ControlsState::declaration(),
            "controls",
        )
        .unwrap();
    let _gate = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-gate"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path().join("bus"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    // Told all along, until the gate has said its word five times.
    let (mut said, up) = (0, Instant::now());
    while said < 5 {
        assert!(up.elapsed() < Duration::from_secs(20), "said {said} times");
        let now = pai_bus::monotonic_us();
        other.publish_json(now, &slide(false, now)).unwrap();
        if let Some(word) = senses.recv(Duration::from_millis(50)).unwrap() {
            assert!(!word.parse::<GateSenses>().unwrap().open);
            said += 1;
        }
    }
}

/// A gate that heard its slide open, and what hears its word.
fn opened(prefix: &str) -> (tempfile::TempDir, Running, Subscriber, Publisher) {
    let root = root(prefix);
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut senses = bus
        .subscribe_typed(GateSenses::TOPIC, "test", GateSenses::TYPE)
        .unwrap();
    let mut controls = bus
        .publisher_declared(ControlsState::TOPIC, &ControlsState::declaration(), "test")
        .unwrap();
    let gate = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-gate"))
            .env_clear()
            .env("LAMPOS_CONTAINER", "1")
            .arg("--bus-root")
            .arg(root.path().join("bus"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    // Said until the gate is up and has heard it, as the controls do.
    let up = Instant::now();
    while senses
        .recv(Duration::from_millis(100))
        .unwrap()
        .is_none_or(|said| !said.parse::<GateSenses>().unwrap().open)
    {
        assert!(up.elapsed() < Duration::from_secs(10), "never open");
        let now = pai_bus::monotonic_us();
        controls.publish_json(now, &slide(false, now)).unwrap();
    }
    (root, gate, senses, controls)
}

/// A gate stopped on purpose shuts the senses as it goes: its last open is not waited out.
#[test]
fn a_gate_that_is_stopped_shuts_the_senses_at_once() {
    let (_root, mut gate, mut senses, _controls) = opened("gst");
    let from = Instant::now();
    let pid = gate.0.id().to_string();
    assert!(Command::new("kill").arg(pid).status().unwrap().success());
    let shut = loop {
        let said = senses.recv(Duration::from_secs(2)).unwrap();
        let said: GateSenses = said.expect("no shut said").parse().unwrap();
        if !said.open {
            break said;
        }
    };
    println!("a stopped gate's shut: {:?}", from.elapsed());
    assert_eq!(shut.why.as_deref(), Some(GateSenses::STOPPING));
    assert!(from.elapsed() < GateSenses::LASTS);
    // Named by the kernel only while it runs, so it is still there as its word comes.
    assert!(gate.0.try_wait().unwrap().is_none(), "gone too soon");
    assert!(gate.0.wait().unwrap().success());
}

/// A shut is said three times at once, for one lost on a full queue, and an open twice a second.
#[test]
fn a_shut_is_said_three_times_and_an_open_twice_a_second() {
    let (_root, _gate, mut senses, mut controls) = opened("gsa");
    let mut said_in = |open: bool, within: Duration| {
        let from = Instant::now();
        let mut said = 0;
        while let Some(left) = within.checked_sub(from.elapsed()) {
            if let Some(word) = senses.recv(left).unwrap() {
                said += usize::from(word.parse::<GateSenses>().unwrap().open == open);
            }
        }
        said
    };
    let mut tell = |closed: bool| {
        let now = pai_bus::monotonic_us();
        controls.publish_json(now, &slide(closed, now)).unwrap();
    };
    tell(true);
    assert!(said_in(false, Duration::from_millis(400)) >= 3);
    // Told over and over, as the controls do: it opens once it is steady.
    let mut opens = 0;
    for _ in 0..14 {
        tell(false);
        opens += said_in(true, Duration::from_millis(100));
    }
    assert!((2..=4).contains(&opens), "{opens}");
}

/// The eyes' camera goes by this word: the slide closed is said at once, not
/// with the next second's.
#[test]
fn the_slide_closed_shuts_the_senses_at_once() {
    let (_root, _gate, mut senses, mut controls) = opened("gsn");
    let mut took = Vec::new();
    for turn in 0..20 {
        let closed = turn % 2 == 0;
        let from = Instant::now();
        loop {
            // As the controls say it, every 20 ms.
            let now = pai_bus::monotonic_us();
            controls.publish_json(now, &slide(closed, now)).unwrap();
            let said = senses.recv(Duration::from_millis(20)).unwrap();
            if said.is_some_and(|said| said.parse::<GateSenses>().unwrap().open != closed) {
                break;
            }
            assert!(from.elapsed() < Duration::from_secs(2), "never said");
        }
        took.push(from.elapsed());
    }
    took.sort();
    println!("a slide's change to gate/senses: {took:?}");
    // The median: one slow turn of a busy machine is not the gate's.
    assert!(
        took[took.len() / 2] < Duration::from_millis(500),
        "{took:?}"
    );
}

#[test]
fn a_clock_file_without_its_boot_id_is_refused() {
    let status = Command::new(env!("CARGO_BIN_EXE_pai-gate"))
        .env_clear()
        .args(["--bus-root", "/tmp", "--clock-file", "/tmp/none"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}

/// Contract 0.122: the running program takes an ask to stop, says it on
/// `act/request` once (0.151), and tells a repeated one that the lamp is stopped. One
/// from the future is refused.
#[test]
fn an_ask_to_stop_is_acknowledged_and_said_once() {
    let root = root("gas");
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut stops = bus
        .subscribe_typed(ActRequest::TOPIC, "test", ActRequest::TYPE)
        .unwrap();
    let mut gate = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-gate"))
            .env_clear()
            // A test is no unit: its own user may ask, as in the virtual lamp.
            .env("LAMPOS_CONTAINER", "1")
            .arg("--bus-root")
            .arg(root.path().join("bus"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut client = pai_bus::service::Client::new_private(
        &bus,
        GateAskStopRequest::SERVICE,
        GateAskStopRequest::STEM,
        "test",
    )
    .unwrap();
    let said_us = pai_bus::monotonic_us();
    let mut ask = |id: &str, said_us: u64| {
        client.call(
            id,
            &serde_json::to_value(GateAskStopRequest {
                line: "line-1".into(),
                said_us,
            })
            .unwrap(),
            Duration::from_millis(500),
        )
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    let first = loop {
        match ask("ask-1", said_us) {
            Ok(reply) => break reply,
            Err(error) => {
                if Instant::now() > deadline || gate.0.try_wait().unwrap().is_some() {
                    // Ended first, or its output would never end.
                    let _ = gate.0.kill();
                    panic!("{error}: {}", gate.stderr());
                }
            }
        }
    };
    assert_eq!(first["said"], true, "{first}");
    let said = stops.recv(Duration::from_secs(5)).unwrap();
    let stop = GateStop::read(&said.expect("asked on act/request")).expect("a stop");
    assert_eq!((stop.id.as_str(), stop.by), ("line-1", StopBy::Said));
    assert_eq!(stop.said(), said_us);
    assert_eq!(ask("ask-2", said_us).unwrap()["said"], false);
    assert!(ask("ask-3", pai_bus::monotonic_us() + 60_000_000).is_err());
    assert!(stops.recv(Duration::from_millis(200)).unwrap().is_none());
}

/// `gate/mute` against the program itself: a mute is answered once it is on
/// disk and the senses say `muted`; the gate killed and started again is still
/// muted; a lift opens it, and a lift that gives a reason is refused.
#[test]
fn a_mute_asked_is_kept_across_a_gate_killed_and_lifted_only_by_asking() {
    use pai_msgs::{
        ClockStamp, ControlsState, GateMuteBy, GateMuteReply, GateMuteRequest, HoldTier, MutedBy,
        PrivacySwitch, VoiceMute,
    };
    let root = tempfile::Builder::new()
        .prefix("gm")
        .tempdir_in("/tmp")
        .unwrap();
    let state = root.path().join("state");
    std::fs::create_dir(&state).unwrap();
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut senses = bus
        .subscribe_typed(GateSenses::TOPIC, "test", GateSenses::TYPE)
        .unwrap();
    let start = || {
        Running(
            Command::new(env!("CARGO_BIN_EXE_pai-gate"))
                .env_clear()
                .env("LAMPOS_CONTAINER", "1")
                .arg("--bus-root")
                .arg(root.path().join("bus"))
                .arg("--state-dir")
                .arg(&state)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        )
    };
    let mut asked = 0;
    let mut ask = |muted: bool, muted_by: Option<MutedBy>| {
        let body = serde_json::to_value(GateMuteRequest {
            muted,
            reason: None,
            muted_by,
            by: GateMuteBy::Button,
        })
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            asked += 1;
            // A client of its own for each: the gate it asks may be a new one.
            let answer = pai_bus::service::Client::new_private(
                &bus,
                GateMuteRequest::SERVICE,
                GateMuteRequest::STEM,
                "test",
            )
            .unwrap()
            .call(&format!("ask-{asked}"), &body, Duration::from_secs(1));
            match answer {
                Ok(reply) => return Ok(serde_json::from_value::<GateMuteReply>(reply).unwrap()),
                Err(error) if error.to_string().contains("gate/mute takes") => return Err(()),
                Err(error) => assert!(Instant::now() < deadline, "{error}"),
            }
        }
    };
    // The controls, whose slide is open: nothing but a mute shuts the senses.
    let mut controls = bus
        .publisher_declared(ControlsState::TOPIC, &ControlsState::declaration(), "test")
        .unwrap();
    let stamp = || ClockStamp {
        clock_id: "boot".into(),
        at_us: pai_bus::monotonic_us(),
        sequence: 1,
    };
    let open_slide = || ControlsState {
        stamp: stamp(),
        session_id: "controls".into(),
        enabled: true,
        ready: true,
        fault: None,
        buttons: Vec::new(),
        head_active: false,
        base_ready: true,
        base_held_us: None,
        base_tier: HoldTier::None,
        latest_stop: None,
        latest_mute: None,
        event_sequence: 0,
        rejected_inputs: 0,
        privacy: Some(PrivacySwitch {
            stamp: stamp(),
            reader_session_id: "reader".into(),
            muted: Some(false),
            fault: None,
        }),
        no_privacy_slide: false,
    };
    let mut senses_say = |want: (bool, Option<&str>)| {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            controls
                .publish_json(pai_bus::monotonic_us(), &open_slide())
                .unwrap();
            let said = senses.recv(Duration::from_millis(200)).unwrap();
            let said = said.and_then(|said| said.parse::<GateSenses>().ok());
            if said
                .as_ref()
                .is_some_and(|said| (said.open, said.why.as_deref()) == want)
            {
                return;
            }
            assert!(Instant::now() < deadline, "never said {want:?}: {said:?}");
        }
    };
    let kept = |muted| Ok(GateMuteReply { muted, kept: true });
    // The mute on its own, as the readers of it have it.
    let muted_says = || {
        let said = bus.latest(VoiceMute::GATE_TOPIC).unwrap().expect("said");
        let said: VoiceMute = said.parse().unwrap();
        (said.muted, said.muted_by)
    };
    let first = start();
    assert_eq!(ask(true, Some(MutedBy::Button)), kept(true));
    assert!(state.join("mute.json").exists());
    drop(first);
    let _second = start();
    senses_say((false, Some("muted")));
    assert_eq!(muted_says(), (true, Some(MutedBy::Button)));
    assert_eq!(ask(false, Some(MutedBy::Button)), Err(()));
    senses_say((false, Some("muted")));
    assert_eq!(ask(false, None), kept(false));
    senses_say((true, None));
    assert_eq!(muted_says(), (false, None));
}

/// The slide against the program itself: closed, the lamp is asleep, also with a gate begun again
/// meanwhile, which says so before it hears the controls. Opened, it is awake, whoever had put it to
/// sleep, and also if the power went while it was closed: that sleep isn't on the disk any more.
#[test]
fn a_closed_slide_puts_it_to_sleep_and_opening_it_wakes_it() {
    let root = root("gsl");
    let state = root.path().join("state");
    std::fs::create_dir(&state).unwrap();
    // A hand had put it to sleep, on a gate that ran before.
    let asleep =
        r#"{"version":1,"muted":true,"sleep":true,"muted_by":"sleep","by":"head","at_ms":1}"#;
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut mutes = bus
        .subscribe_typed(VoiceMute::GATE_TOPIC, "test", VoiceMute::TYPE)
        .unwrap();
    let mut controls = bus
        .publisher_declared(ControlsState::TOPIC, &ControlsState::declaration(), "test")
        .unwrap();
    let start = || {
        Running(
            Command::new(env!("CARGO_BIN_EXE_pai-gate"))
                .env_clear()
                .env("LAMPOS_CONTAINER", "1")
                .arg("--bus-root")
                .arg(root.path().join("bus"))
                .arg("--state-dir")
                .arg(&state)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        )
    };
    // All that is said until the lamp is `asleep`, or not, the slide being told all along.
    let mut until = |closed: Option<bool>, asleep: bool| {
        let (mut said, end) = (Vec::new(), Instant::now() + Duration::from_secs(20));
        while said.last() != Some(&asleep) {
            assert!(Instant::now() < end, "closed {closed:?}: {said:?}");
            if let Some(closed) = closed {
                let now = pai_bus::monotonic_us();
                controls.publish_json(now, &slide(closed, now)).unwrap();
            }
            if let Some(word) = mutes.recv(Duration::from_millis(50)).unwrap() {
                said.push(word.parse::<VoiceMute>().unwrap().asleep());
            }
        }
        said
    };
    let first = start();
    until(Some(false), false);
    until(Some(true), true);
    drop(first);
    let second = start();
    assert_eq!(
        until(None, true),
        [true],
        "asleep before it hears the controls"
    );
    assert_eq!(
        until(Some(true), true),
        [true],
        "never awake while it is closed"
    );
    until(Some(false), false);
    drop(second);

    std::fs::write(state.join("mute.json"), asleep).unwrap();
    let _third = start();
    until(Some(true), true);
    let end = Instant::now() + Duration::from_secs(10);
    while !std::fs::read_to_string(state.join("mute.json"))
        .unwrap()
        .contains(r#""muted":false"#)
    {
        assert!(Instant::now() < end, "the sleep is still on the disk");
        std::thread::sleep(Duration::from_millis(20));
    }
    until(Some(false), false);
}

/// Killed and begun again, the gate asks for no quiet of its own: before it hears the controls it says
/// nothing of what may be said, and then what stood before. A lamp put to sleep sleeps since then, so an
/// alarm that sounds isn't ended.
#[test]
fn a_gate_begun_again_ends_nothing_that_is_said() {
    let root = root("gbe");
    let state = root.path().join("state");
    std::fs::create_dir(&state).unwrap();
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut told = bus
        .subscribe_typed(GateMaySay::TOPIC, "test", GateMaySay::TYPE)
        .unwrap();
    let mut senses = bus
        .subscribe_typed(GateSenses::TOPIC, "test", GateSenses::TYPE)
        .unwrap();
    let mut controls = bus
        .publisher_declared(ControlsState::TOPIC, &ControlsState::declaration(), "test")
        .unwrap();
    let start = || {
        Running(
            Command::new(env!("CARGO_BIN_EXE_pai-gate"))
                .env_clear()
                .env("LAMPOS_CONTAINER", "1")
                .arg("--bus-root")
                .arg(root.path().join("bus"))
                .arg("--state-dir")
                .arg(&state)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        )
    };
    // The first word of what may be said, the slide being told open all along.
    let mut first = |told: &mut Subscriber| {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            assert!(Instant::now() < end, "nothing said");
            let now = pai_bus::monotonic_us();
            controls.publish_json(now, &slide(false, now)).unwrap();
            if let Some(word) = told.recv(Duration::from_millis(50)).unwrap() {
                break word.parse::<GateMaySay>().unwrap();
            }
        }
    };
    let asleep =
        r#"{"version":1,"muted":true,"sleep":true,"muted_by":"sleep","by":"head","at_ms":1}"#;
    for (kept, may) in [(None, MaySay::All), (Some(asleep), MaySay::Set)] {
        if let Some(kept) = kept {
            std::fs::write(state.join("mute.json"), kept).unwrap();
        }
        let gate = start();
        let before = loop {
            let said = first(&mut told);
            if said.may == may {
                break said;
            }
        };
        assert_eq!(before.ends_before_us.is_some(), kept.is_some());
        // The bus sends a word before it keeps it, and one killed in between leaves the word before it.
        let end = Instant::now() + Duration::from_secs(20);
        while bus
            .latest(GateMaySay::TOPIC)
            .unwrap()
            .is_none_or(|last| last.parse::<GateMaySay>().unwrap() != before)
        {
            assert!(Instant::now() < end, "the word isn't kept");
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(gate);
        // The controls' last word is good a moment longer, and a gate begun within it knows the slide at once.
        while bus
            .latest(ControlsState::TOPIC)
            .unwrap()
            .is_some_and(|last| !last.expired)
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        while told.recv(Duration::from_millis(100)).unwrap().is_some() {}
        while senses.recv(Duration::from_millis(100)).unwrap().is_some() {}
        let _again = start();
        // It is up, its senses shut since it knows of no slide yet.
        let shut = senses.recv(Duration::from_secs(20)).unwrap().expect("up");
        assert!(!shut.parse::<GateSenses>().unwrap().open);
        assert!(told.recv(Duration::from_millis(300)).unwrap().is_none());
        assert_eq!(first(&mut told), before);
    }
}

/// The program itself, put to sleep: the name that sent it to sleep, told once more as it is over, wakes nothing, and
/// called anew it hears at once. A gate begun again meanwhile sleeps on, and hears its name as well.
#[test]
fn a_sleeping_lamp_wakes_at_its_name_and_not_at_the_one_before() {
    use pai_msgs::{GateMuteBy, GateMuteRequest, MuteReason, MutedBy, NameHeard};
    let root = root("gn");
    let state = root.path().join("state");
    std::fs::create_dir(&state).unwrap();
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut senses = bus
        .subscribe_typed(GateSenses::TOPIC, "test", GateSenses::TYPE)
        .unwrap();
    let mut controls = bus
        .publisher_declared(ControlsState::TOPIC, &ControlsState::declaration(), "test")
        .unwrap();
    let mut names = bus
        .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "test")
        .unwrap();
    let start = || {
        Running(
            Command::new(env!("CARGO_BIN_EXE_pai-gate"))
                .env_clear()
                .env("LAMPOS_CONTAINER", "1")
                .arg("--bus-root")
                .arg(root.path().join("bus"))
                .arg("--state-dir")
                .arg(&state)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        )
    };
    let mut says = |want: (bool, bool)| {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let now = pai_bus::monotonic_us();
            controls.publish_json(now, &slide(false, now)).unwrap();
            let said = senses.recv(Duration::from_millis(100)).unwrap();
            let said = said.and_then(|said| said.parse::<GateSenses>().ok());
            if (said.as_ref()).is_some_and(|said| (said.open, said.name) == want) {
                return;
            }
            assert!(Instant::now() < deadline, "never said {want:?}: {said:?}");
        }
    };
    let mut heard = |hearing: u64| {
        let name = NameHeard {
            hearing,
            score: 0.97,
            ago_ms: 0,
            rising: false,
            greeted: None,
        };
        names.publish_json(pai_bus::monotonic_us(), &name).unwrap();
    };
    let first = start();
    says((true, false));
    let called_us = pai_bus::monotonic_us();
    let body = serde_json::to_value(GateMuteRequest {
        muted: true,
        reason: Some(MuteReason::Sleep),
        muted_by: Some(MutedBy::Sleep),
        by: GateMuteBy::Said,
    })
    .unwrap();
    let (service, stem) = (GateMuteRequest::SERVICE, GateMuteRequest::STEM);
    pai_bus::service::Client::new_private(&bus, service, stem, "test")
        .unwrap()
        .call("sleep-1", &body, Duration::from_secs(5))
        .unwrap();
    says((false, true));
    // "Hey Lamp, go to sleep": the hearing of that name is over only now.
    heard(called_us);
    std::thread::sleep(Duration::from_millis(400));
    says((false, true));
    drop(first);
    let reads = || {
        let all = bus.subscribers(NameHeard::TOPIC).unwrap();
        all.iter().any(|one| one.listening)
    };
    // The first one's last words may still be on their way: the second is there once it reads what is heard.
    let deadline = Instant::now() + Duration::from_secs(20);
    while reads() {
        assert!(Instant::now() < deadline, "the first gate is gone");
        std::thread::sleep(Duration::from_millis(5));
    }
    let _second = start();
    while !reads() {
        assert!(Instant::now() < deadline, "the second gate reads the names");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(300));
    says((false, true));
    heard(0);
    let called = Instant::now();
    says((true, false));
    assert!(
        called.elapsed() < Duration::from_secs(2),
        "{:?}",
        called.elapsed()
    );
    eprintln!("woke {:?} after its name", called.elapsed());
    // Awake it stays, also with the gate begun once more.
    let kept = std::fs::read_to_string(state.join("mute.json")).unwrap();
    assert!(kept.contains("\"name\""), "{kept}");
}

/// The same with an ear beside it: a sound that is only a little like its name opens the ears of the sleeping lamp, and what was
/// said decides. Nobody spoke, or it was a cough: it sleeps on. That a line for the lamp wakes it is told by `pai-mind.service`
/// alone, which no test is (`a_sound_like_its_name_opens_its_ears_and_what_was_said_decides`).
#[test]
fn a_sleeping_lamp_pricks_up_its_ears_until_the_ear_knows_that_nobody_spoke_to_it() {
    use pai_msgs::{HearingHeard, HearingTurn, NameHeard, OpenLine, StopSettled};
    let root = root("gp");
    let state = root.path().join("state");
    std::fs::create_dir(&state).unwrap();
    let kept =
        r#"{"version":1,"muted":true,"sleep":true,"muted_by":"sleep","by":"said","at_ms":1}"#;
    std::fs::write(state.join("mute.json"), kept).unwrap();
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut senses = (bus.subscribe_typed(GateSenses::TOPIC, "test", GateSenses::TYPE)).unwrap();
    let publisher = |topic, declaration| bus.publisher_declared(topic, &declaration, "test");
    let mut controls = publisher(ControlsState::TOPIC, ControlsState::declaration()).unwrap();
    let mut names = publisher(NameHeard::TOPIC, NameHeard::declaration()).unwrap();
    let mut turns = publisher(HearingTurn::TOPIC, HearingTurn::declaration()).unwrap();
    // Somebody is there to judge a line, though nobody is told anything here.
    let mut mind = publisher(StopSettled::TOPIC, StopSettled::declaration()).unwrap();
    let mut listened = publisher(HearingHeard::TOPIC, HearingHeard::declaration()).unwrap();
    let gate = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-gate"))
            .env_clear()
            .env("LAMPOS_CONTAINER", "1")
            .arg("--bus-root")
            .arg(root.path().join("bus"))
            .arg("--state-dir")
            .arg(&state)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    // The ear has listened up to `until_us`, with `line` open there.
    let tells = std::cell::RefCell::new(|until_us: u64, line: Option<&str>| {
        let now = pai_bus::monotonic_us();
        controls.publish_json(now, &slide(false, now)).unwrap();
        let line = line.map(|id| OpenLine {
            id: id.into(),
            start_us: 1,
        });
        let heard = HearingHeard { until_us, line };
        listened.publish_json(now, &heard).unwrap();
        let _ = mind.alive();
    });
    let mut says = |until_us: u64, line: Option<&str>, want: (bool, Option<&str>)| {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            (tells.borrow_mut())(until_us, line);
            let said = senses.recv(Duration::from_millis(50)).unwrap();
            let said = said.and_then(|said| said.parse::<GateSenses>().ok());
            if (said.as_ref()).is_some_and(|said| (said.open, said.why.as_deref()) == want) {
                return;
            }
            assert!(Instant::now() < deadline, "never said {want:?}: {said:?}");
        }
    };
    let asleep = (false, Some(GateSenses::PUT_TO_SLEEP));
    let listens = (true, Some(GateSenses::LIKE_ITS_NAME));
    // It has slept for a while, and nobody spoke: `hearing/turn` is said only in a line, so by now it looks as if nobody gave it.
    let slept = Instant::now();
    while slept.elapsed() < Duration::from_millis(3_500) {
        says(1, None, asleep);
    }
    let mut heard = |score: f32| {
        let at = pai_bus::monotonic_us();
        let name = NameHeard {
            hearing: at,
            score,
            ago_ms: 0,
            rising: false,
            greeted: None,
        };
        names.publish_json(at, &name).unwrap();
        at
    };
    // As sure as a call can be, and nobody spoke.
    let over_us = heard(0.97);
    let began = Instant::now();
    says(over_us, None, listens);
    eprintln!("its ears are open {:?} after the sound", began.elapsed());
    let began = Instant::now();
    says(over_us + 1, None, asleep);
    eprintln!("and shut {:?} after nobody spoke", began.elapsed());
    // Only a little like it: nothing opens.
    let little_us = heard(0.5);
    let since = Instant::now();
    while since.elapsed() < Duration::from_millis(300) {
        says(little_us, None, asleep);
    }
    let over_us = heard(0.92);
    says(over_us, None, listens);
    let now = pai_bus::monotonic_us();
    let turn = serde_json::json!({"line": "l-1", "state": "speaking", "since_us": now});
    turns.publish_json(now, &turn).unwrap();
    says(over_us + 1, Some("l-1"), listens);
    // The gate gets no time for a while, and the ear is there all along: the call isn't lost.
    let signal = |name: &str| {
        let pid = gate.0.id().to_string();
        let sent = Command::new("kill").args([name, &pid]).status().unwrap();
        assert!(sent.success(), "{name}");
    };
    signal("-STOP");
    let since = Instant::now();
    while since.elapsed() < Duration::from_millis(2_500) {
        (tells.borrow_mut())(over_us + 1, Some("l-1"));
        std::thread::sleep(Duration::from_millis(50));
    }
    signal("-CONT");
    let kept = || std::fs::read_to_string(state.join("mute.json")).unwrap();
    assert!(kept().contains("\"sleep\":true"), "{}", kept());
    // "Lamp?", and no reader could write it.
    let now = pai_bus::monotonic_us();
    let bare =
        serde_json::json!({"line": "l-1", "state": "ended", "since_us": now, "words": false});
    turns.publish_json(now, &bare).unwrap();
    says(over_us + 2, None, (true, None));
    assert!(!kept().contains("\"sleep\":true"), "{}", kept());
}

/// Put to sleep, then the lamp ends in one way and begins anew in another boot: what the gate says of its mute then.
fn after(ended_by: &str, turned_off: bool, sleep: bool) -> pai_msgs::VoiceMute {
    use pai_msgs::{GateMuteBy, GateMuteRequest, MuteReason, VoiceMute};
    let root = root("gp");
    let state = root.path().join("state");
    std::fs::create_dir(&state).unwrap();
    std::fs::write(root.path().join("clock"), "5000000 1767200000000").unwrap();
    // `/run` is empty after a boot, so each has a bus of its own.
    let begins = |boot: &str| {
        let folder = root.path().join(boot);
        let bus = Bus::new(&folder).unwrap();
        let gate = Running(
            Command::new(env!("CARGO_BIN_EXE_pai-gate"))
                .env_clear()
                .env("LAMPOS_CONTAINER", "1")
                .arg("--bus-root")
                .arg(&folder)
                .arg("--state-dir")
                .arg(&state)
                .arg("--clock-file")
                .arg(root.path().join("clock"))
                .args(["--boot-id", boot])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        (bus, gate)
    };
    // The controls, whose slide is open: till then the gate calls no lamp awake.
    let said = |bus: &Bus| {
        let deadline = Instant::now() + Duration::from_secs(20);
        let (topic, declared) = (ControlsState::TOPIC, ControlsState::declaration());
        let mut controls = bus.publisher_declared(topic, &declared, "test").unwrap();
        loop {
            let _ = controls.publish_json(5_000_000, &slide(false, 5_000_000));
            let latest = bus.latest(VoiceMute::GATE_TOPIC).ok().flatten();
            if let Some(mute) = latest.and_then(|one| one.parse::<VoiceMute>().ok()) {
                return mute;
            }
            assert!(Instant::now() < deadline, "the gate never said its mute");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let (bus, mut gate) = begins("one");
    said(&bus);
    let ask = serde_json::to_value(GateMuteRequest {
        muted: true,
        reason: sleep.then_some(MuteReason::Sleep),
        muted_by: None,
        by: GateMuteBy::Button,
    })
    .unwrap();
    let (name, stem) = (GateMuteRequest::SERVICE, GateMuteRequest::STEM);
    let mut client = pai_bus::service::Client::new_private(&bus, name, stem, "test").unwrap();
    let answer = client.call("ask-1", &ask, Duration::from_secs(20)).unwrap();
    assert_eq!(answer["kept"], true, "{answer}");
    let pid = gate.0.id().to_string();
    let sent = Command::new("kill").args([ended_by, &pid]).status();
    assert!(sent.unwrap().success());
    gate.0.wait().unwrap();
    if turned_off {
        let asked = Command::new(env!("CARGO_BIN_EXE_pai-gate"))
            .arg("--turned-off")
            .arg(&state)
            .status();
        assert!(asked.unwrap().success());
    }
    let (bus, _gate) = begins("two");
    said(&bus)
}

/// Pulled from the wall, or turned off, a lamp that was put to sleep wakes as it has power again, and one that was muted stays muted. A
/// reboot and an update stop the gate first and ask nothing: in the night nobody finds it awake for that.
#[test]
fn a_sleep_ends_with_the_power_and_with_no_reboot_and_a_mute_with_neither() {
    assert!(!after("-KILL", false, true).muted, "the plug ends a sleep");
    assert!(!after("-TERM", true, true).muted, "so does turning it off");
    assert!(after("-TERM", false, true).asleep(), "a reboot doesn't");
    for (ended_by, turned_off) in [("-KILL", false), ("-TERM", false), ("-TERM", true)] {
        let mute = after(ended_by, turned_off, false);
        assert!(mute.muted && !mute.asleep(), "{ended_by}: {mute:?}");
    }
}
