//! pai-attention as the virtual lamp runs it on a scene: the program itself
//! started on a bus of its own and on the scene's clock, fed the eyes' faces
//! as the scene's stand-in eyes say them.
use pai_attention::{Focus, Why};
use pai_bus::Bus;
use pai_msgs::Faces;
use serde_json::json;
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

/// On another clock, as the virtual lamp's scripted desk plays it
/// (`pai-sim scene-clock`): the eyes' faces stamped on a clock file under its
/// boot id reach a pai-attention given `--clock-file` and `--boot-id` (one on
/// the host's clock passes them over as another boot's), and it says the
/// focus on that clock, at the file's time.
#[test]
fn on_the_scene_clock_it_reads_the_scenes_faces_and_says_the_focus_on_its_time() {
    const BOOT: &str = "pai-sim-scene";
    const AT_US: u64 = 5_000_000_000;
    const WALL_MS: u64 = 1_766_000_000_000;
    let root = root("pac");
    let clock = root.path().join("scene-clock");
    let tick = |us: u64| {
        std::fs::write(&clock, format!("{us} {}\n", WALL_MS + (us - AT_US) / 1_000)).unwrap();
    };
    tick(AT_US);
    let file = clock.clone();
    let read = move || -> (u64, u64) {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut words = text.split_whitespace();
        (
            words.next().and_then(|w| w.parse().ok()).unwrap_or(AT_US),
            words.next().and_then(|w| w.parse().ok()).unwrap_or(WALL_MS),
        )
    };
    let (wall, monotonic) = (read.clone(), read.clone());
    let bus = Bus::new(root.path().join("bus"))
        .unwrap()
        .clocks(move || wall().1, move || monotonic().0)
        .boot_id(Some(BOOT));
    let mut said = bus
        .subscribe_typed(Focus::TOPIC, "test", Focus::TYPE)
        .unwrap();
    let mut faces = bus
        .publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")
        .unwrap();
    faces.stamp_monotonic_clock();
    let mut attention = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-attention"))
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
    // One face in view, said every 100 ms of the scene's time, the clock
    // moving on with it: a focus said again only after its least gap.
    let one = json!({"faces": [{"id": "f1", "xmin": 0.2, "ymin": 0.3, "xmax": 0.4,
                                 "ymax": 0.5, "confidence": 0.9}]});
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut at_us = AT_US;
    let (header, focus) = loop {
        at_us += 100_000;
        tick(at_us);
        faces.publish_json(at_us, &one).unwrap();
        if let Some(message) = said.recv(Duration::from_millis(40)).unwrap() {
            let focus: Focus = message.parse().unwrap();
            if focus.track.is_some() {
                break (message.header, focus);
            }
        }
        if let Some(status) = attention.0.try_wait().unwrap() {
            panic!(
                "pai-attention ended at its start, {status}: {}",
                attention.stderr()
            );
        }
        assert!(
            Instant::now() < deadline,
            "no focus on the scene's face in 20 s"
        );
    };
    assert_eq!(header.clock.as_deref(), Some(BOOT));
    assert!(
        (AT_US..=at_us).contains(&header.at_us),
        "{} not on the scene's clock",
        header.at_us
    );
    assert_eq!(focus.at_us, header.at_us);
    assert_eq!(
        (focus.track.as_deref(), focus.why),
        (Some("f1"), Some(Why::Arrived))
    );
}

#[test]
fn a_clock_file_without_its_boot_id_is_refused() {
    let status = Command::new(env!("CARGO_BIN_EXE_pai-attention"))
        .env_clear()
        .args(["--bus-root", "/tmp", "--clock-file", "/tmp/none"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}
