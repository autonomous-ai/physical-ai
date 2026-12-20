//! pai-gate as the virtual lamp's scene runs it: on the scene clock
//! (`pai-sim scene-clock`), its `gate/senses` and `gate/hold` are stamped
//! as that clock's and at its time, so the scene's checks see one clock
//! (`one-clock`, `docs/brain-v3-acceptance.md`).
use pai_bus::Bus;
use pai_msgs::{GateHold, GateSenses};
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
