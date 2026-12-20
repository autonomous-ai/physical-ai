//! pai-posture as the lamp runs it: its names on the bus, and the program
//! itself started on a bus of its own, fed the body's two topics as pai-body
//! says them, and stopped as systemd stops it.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{BodyLimits, Diagnostic, JointLimits, JointState};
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
            (BodyLimits::TOPIC, BodyLimits::TYPE),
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
