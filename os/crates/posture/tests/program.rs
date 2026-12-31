//! pai-posture as the lamp runs it: its names on the bus, and the program
//! itself started on a bus of its own, fed the body's topics as pai-body
//! says them, and stopped as systemd stops it.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{
    AskedStand, BodyLimits, BodyNow, Diagnostic, JointLimits, JointState, StandAsked, StandMotion,
};
use pai_posture::{BodyPosture, Stand};
use std::f64::consts::TAU;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// A bus of its own under a short path in `/tmp`: a subscriber's socket
/// path must fit a Unix socket address. Removed when the test ends.
fn root(prefix: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in("/tmp")
        .unwrap()
}

/// Every name pai-posture takes on the bus is one the bus takes, checked by
/// a real publisher and subscriber, so the rule is never copied here.
#[test]
fn every_name_pai_posture_takes_on_the_bus_is_one_the_bus_takes() {
    let root = root("pbn");
    let bus = Bus::new(root.path()).unwrap();
    for name in pai_posture::PUBLISHERS {
        if let Err(error) =
            bus.publisher_declared(BodyPosture::TOPIC, &BodyPosture::declaration(), name)
        {
            panic!("the bus refuses publisher {name:?}: {error}");
        }
    }
    for name in pai_posture::SUBSCRIBERS {
        for (topic, type_name) in [
            (JointState::TOPIC, JointState::TYPE),
            (BodyNow::TOPIC, BodyNow::TYPE),
            (BodyLimits::TOPIC, BodyLimits::TYPE),
            (pai_msgs::Hand::TOPIC, pai_msgs::Hand::TYPE),
        ] {
            if let Err(error) = bus.subscribe_typed(topic, name, type_name) {
                panic!("the bus refuses subscriber {name:?} on {topic}: {error}");
            }
        }
    }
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

fn radians(counts: f64) -> f64 {
    (counts - 2048.0) * TAU / 4096.0
}

/// lamp-fc4b's limits, as pai-body says them.
fn limits() -> BodyLimits {
    let joint = |name: &str, home, folded, stand| JointLimits {
        name: name.to_owned(),
        min: 0,
        max: 4_095,
        home,
        folded,
        stand,
    };
    BodyLimits {
        joints: vec![
            joint("base_yaw", Some(2_028), None, None),
            joint("shoulder", None, Some(2_048), Some(2_621)),
            joint("elbow", None, Some(1_946), Some(2_558)),
            joint("head_roll", Some(2_085), None, None),
            joint("head_pitch", Some(1_817), None, None),
        ],
        speed: 1_000.0,
        acceleration: 1_000.0,
        force: None,
        heat_stop: 69,
        stands: true,
        app_reach: false,
    }
}

/// The joints standing still at the stand pose.
fn standing() -> JointState {
    JointState {
        name: ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
            .map(str::to_owned)
            .to_vec(),
        position: [2_028.0, 2_621.0, 2_558.0, 2_085.0, 1_772.0]
            .map(radians)
            .to_vec(),
        velocity: vec![0.0; 5],
        effort: Vec::new(),
        commanded: Vec::new(),
    }
}

/// The program's own entry, against a bus of its own: the body's limits
/// kept before it starts and its joints said 25 times a second, it says the
/// lamp is standing on `body/posture` under its name, reports on
/// `diagnostics`, and on SIGTERM says that it stops on purpose and exits
/// with success.
#[test]
fn it_says_the_posture_from_the_body_and_stops_cleanly() {
    let root = root("pst");
    let bus = Bus::new(root.path()).unwrap();
    let mut said = bus
        .subscribe_typed(BodyPosture::TOPIC, "test", BodyPosture::TYPE)
        .unwrap();
    let mut reports = bus
        .subscribe_typed(Diagnostic::TOPIC, "test", Diagnostic::TYPE)
        .unwrap();
    let mut body_limits = bus
        .publisher_declared(BodyLimits::TOPIC, &BodyLimits::declaration(), "body")
        .unwrap();
    let mut joints = bus
        .publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")
        .unwrap();
    body_limits.publish_json(monotonic_us(), &limits()).unwrap();
    let mut posture = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-posture"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );

    let deadline = Instant::now() + Duration::from_secs(20);
    let first = loop {
        joints.publish_json(monotonic_us(), &standing()).unwrap();
        if let Some(message) = said.recv(Duration::from_millis(40)).unwrap() {
            break message;
        }
        if let Some(status) = posture.0.try_wait().unwrap() {
            panic!(
                "pai-posture ended at its start, {status}: {}",
                posture.stderr()
            );
        }
        assert!(Instant::now() < deadline, "no body/posture in 20 s");
    };
    assert_eq!(first.header.source, pai_posture::PUBLISHER);
    let first: BodyPosture = first.parse().unwrap();
    assert_eq!(first.check(), Ok(()));
    assert_eq!(
        (first.stand, first.share, first.moving),
        (Stand::Standing, 100, false),
        "{first:?}"
    );

    // A gesture brings both joints down a quarter of the way. The
    // controller hasn't started a fold; the joints still show the move.
    let mut motion = bus
        .publisher_declared(BodyNow::TOPIC, &BodyNow::declaration(), "body")
        .unwrap();
    let moving = BodyNow {
        ask: Some("act-1".into()),
        reflex: None,
        other: false,
        since_us: monotonic_us(),
        sits_since_us: None,
        arm_seat: None,
        stand_motion: Some(StandMotion::Still),
    };
    let mut swing = standing();
    swing.position[1] = radians(2048.0 + 0.75 * (2621.0 - 2048.0));
    swing.position[2] = radians(1946.0 + 0.75 * (2558.0 - 1946.0));
    swing.velocity[1..=2].fill(-0.5);
    loop {
        motion.publish_json(monotonic_us(), &moving).unwrap();
        joints.publish_json(monotonic_us(), &swing).unwrap();
        if let Some(message) = said.recv(Duration::from_millis(40)).unwrap() {
            let seen: BodyPosture = message.parse().unwrap();
            if seen.share == 75 {
                assert_eq!(seen.stand, Stand::Standing);
                assert_eq!(seen.since_us, first.since_us);
                assert!(seen.moving);
                break;
            }
        }
        assert!(Instant::now() < deadline, "no posture during the gesture");
    }

    let sent = Command::new("kill")
        .args(["-TERM", &posture.0.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success(), "kill -TERM: {sent}");
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = posture.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "still running 10 s after TERM");
        thread::sleep(Duration::from_millis(20));
    };
    let stderr = posture.stderr();
    assert!(status.success(), "{status}: {stderr}");
    assert!(stderr.contains("stopped on purpose"), "{stderr}");

    let mut reported = Vec::new();
    while let Some(message) = reports.recv(Duration::from_millis(200)).unwrap() {
        if message.header.source == pai_posture::PUBLISHER {
            reported.push(message.parse::<Diagnostic>().unwrap());
        }
    }
    assert!(
        reported
            .first()
            .is_some_and(|report| report.name == "posture" && !report.is_stopping()),
        "{reported:?}"
    );
    assert!(
        reported.last().is_some_and(Diagnostic::is_stopping),
        "{reported:?}"
    );
}

/// On another clock, as the virtual lamp's scripted desk plays it
/// (`pai-sim scene-clock`): the body's topics stamped on a clock file under
/// its boot id reach a pai-posture given `--clock-file` and `--boot-id`
/// (one on the host's clock passes them over as another boot's), and it says
/// the posture on that clock, at the file's time.
#[test]
fn on_the_scene_clock_it_reads_the_scene_and_says_the_posture_on_its_time() {
    const BOOT: &str = "pai-sim-scene";
    const AT_US: u64 = 5_000_000_000;
    let root = root("psc");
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
    let mut said = bus
        .subscribe_typed(BodyPosture::TOPIC, "test", BodyPosture::TYPE)
        .unwrap();
    let mut body_limits = bus
        .publisher_declared(BodyLimits::TOPIC, &BodyLimits::declaration(), "body")
        .unwrap();
    let mut joints = bus
        .publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")
        .unwrap();
    body_limits.stamp_monotonic_clock();
    joints.stamp_monotonic_clock();
    body_limits.publish_json(AT_US, &limits()).unwrap();
    let mut posture = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-posture"))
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
    let first = loop {
        joints.publish_json(AT_US, &standing()).unwrap();
        if let Some(message) = said.recv(Duration::from_millis(40)).unwrap() {
            break message;
        }
        if let Some(status) = posture.0.try_wait().unwrap() {
            panic!(
                "pai-posture ended at its start, {status}: {}",
                posture.stderr()
            );
        }
        assert!(Instant::now() < deadline, "no body/posture in 20 s");
    };
    assert_eq!(first.header.clock.as_deref(), Some(BOOT));
    assert_eq!(first.header.at_us, AT_US);
    let first: BodyPosture = first.parse().unwrap();
    assert_eq!(
        (first.stand, first.share, first.at_us),
        (Stand::Standing, 100, AT_US)
    );
}

#[test]
fn a_clock_file_without_its_boot_id_is_refused() {
    let status = Command::new(env!("CARGO_BIN_EXE_pai-posture"))
        .env_clear()
        .args(["--bus-root", "/tmp", "--clock-file", "/tmp/none"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}

/// On the scene clock only the scene's body is read. The virtual lamp's real
/// pai-body says its own servos too, stamped with no clock: at the scene's
/// speed 1 the bus can't pass those over by age, and they came in between
/// the scene's (`lamp stands` read as folded). Here, after each standing the
/// scene says, an unstamped body says folded five times, and every posture
/// said is standing. Folded would be the newest reading: with the scene's
/// last, the test passed without the check 7 times in 10 (#11936).
#[test]
fn on_the_scene_clock_only_the_scenes_body_is_read() {
    const BOOT: &str = "pai-sim-scene";
    const AT_US: u64 = 5_000_000_000;
    let root = root("pso");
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
    let mut said = bus
        .subscribe_typed(BodyPosture::TOPIC, "test", BodyPosture::TYPE)
        .unwrap();
    // The scene's body, stamped as the scene clock's.
    let mut scene_limits = bus
        .publisher_declared(BodyLimits::TOPIC, &BodyLimits::declaration(), "body")
        .unwrap();
    let mut scene_joints = bus
        .publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")
        .unwrap();
    scene_limits.stamp_monotonic_clock();
    scene_joints.stamp_monotonic_clock();
    // The real body, stamped with no clock, as pai-body publishes.
    let mut real_joints = bus
        .publisher_declared(JointState::TOPIC, &JointState::declaration(), "realbody")
        .unwrap();
    let mut folded = standing();
    folded.position = [2_028.0, 2_048.0, 1_946.0, 2_085.0, 1_817.0]
        .map(radians)
        .to_vec();
    scene_limits.publish_json(AT_US, &limits()).unwrap();
    let mut posture = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-posture"))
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
    let mut postures = Vec::new();
    // The scene moves its clock a look at a time, 200 ms, as `pai-sim
    // scene` does, so the posture is said again each scene second.
    let mut look = 0u64;
    while postures.len() < 5 {
        look += 1;
        let at = AT_US + look * 200_000;
        // Renamed into place, as the virtual lamp does: a running program
        // never reads it empty, which ends it.
        let next = clock.with_extension("next");
        std::fs::write(&next, format!("{at} {}\n", 1_766_000_000_000 + look * 200)).unwrap();
        std::fs::rename(&next, &clock).unwrap();
        // The scene first, then the real body: pai-posture keeps the newest
        // of each batch, so only passing the real body over keeps it standing.
        scene_joints.publish_json(at, &standing()).unwrap();
        for _ in 0..5 {
            real_joints.publish_json(at, &folded).unwrap();
        }
        while let Some(message) = said.recv(Duration::from_millis(40)).unwrap() {
            postures.push(message.parse::<BodyPosture>().unwrap());
        }
        if let Some(status) = posture.0.try_wait().unwrap() {
            panic!(
                "pai-posture ended at its start, {status}: {}",
                posture.stderr()
            );
        }
        assert!(
            Instant::now() < deadline,
            "too few postures in 20 s: {postures:?}"
        );
    }
    assert!(
        postures
            .iter()
            .all(|posture| (posture.stand, posture.share) == (Stand::Standing, 100)),
        "{postures:?}"
    );
}

/// The main lamp on 23 Dec: `body/stand_asked {"share":30}` kept by the bus
/// since 20 Dec, from `pai-skills`' pose skill. pai-posture, started after it,
/// says that ask on `body/posture` with the time it was said, and a new ask
/// within a second or so; 100, the stand as made, is no ask. The body itself isn't here: only its topics.
#[test]
fn it_says_the_stand_a_person_asked_as_the_bus_keeps_it() {
    let root = root("psa");
    let bus = Bus::new(root.path()).unwrap();
    let mut said = bus
        .subscribe_typed(BodyPosture::TOPIC, "test", BodyPosture::TYPE)
        .unwrap();
    let mut body_limits = bus
        .publisher_declared(BodyLimits::TOPIC, &BodyLimits::declaration(), "body")
        .unwrap();
    let mut joints = bus
        .publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")
        .unwrap();
    let mut asks = bus
        .publisher_declared(StandAsked::TOPIC, &StandAsked::declaration(), "skills")
        .unwrap();
    body_limits.publish_json(monotonic_us(), &limits()).unwrap();
    asks.publish_json(monotonic_us(), &StandAsked::theirs(30))
        .unwrap();
    let kept = bus.latest(StandAsked::TOPIC).unwrap().unwrap();
    let asked_at = kept.header.at_unix_ms;
    let mut posture = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-posture"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    // The first posture said with an ask, and then the first with `share`.
    let mut until = |share: u8, within: Duration| -> BodyPosture {
        let deadline = Instant::now() + within;
        loop {
            joints.publish_json(monotonic_us(), &standing()).unwrap();
            if let Some(message) = said.recv(Duration::from_millis(40)).unwrap() {
                let posture: BodyPosture = message.parse().unwrap();
                assert_eq!(posture.check(), Ok(()), "{posture:?}");
                if posture.asked.map(|asked| asked.share) == Some(share) {
                    return posture;
                }
            }
            if let Some(status) = posture.0.try_wait().unwrap() {
                panic!("pai-posture ended, {status}: {}", posture.stderr());
            }
            assert!(
                Instant::now() < deadline,
                "no body/posture asking {share} in time"
            );
        }
    };
    let first = until(30, Duration::from_secs(20));
    assert_eq!(
        first.asked,
        Some(AskedStand {
            share: 30,
            at_unix_ms: asked_at
        })
    );
    assert_eq!(first.stand, Stand::Standing);
    assert!(
        first.since_us > 0 && first.since_us <= first.at_us,
        "{first:?}"
    );
    asks.publish_json(monotonic_us(), &StandAsked::theirs(60))
        .unwrap();
    let again = until(60, Duration::from_secs(3));
    assert!(again.asked.unwrap().at_unix_ms >= asked_at);
    // The same stand all along: when it began to stand is kept.
    assert_eq!(again.since_us, first.since_us);
}
