//! pai-attention as the virtual lamp runs it on a scene: the program itself
//! started on a bus of its own and on the scene's clock, fed the lamp's one
//! picture with the eyes' faces in it.
use pai_attention::{Focus, Gaze, Why};
use pai_bus::Bus;
use pai_msgs::WorldState;
use serde_json::{Value, json};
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

/// The lamp's one picture with `signals` in it, as pai-world says it.
fn picture(signals: Value) -> Value {
    json!({
        "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
        "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
        "lamp_last_spoke_ms_ago": null, "lamp_last_spoke_kind": null,
        "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
        "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
        "at_ms": 1, "seq": 1, "signals": signals,
    })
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
/// (`pai-sim scene-clock`): a picture with the eyes' faces, stamped on a clock file under its
/// boot id, reaches a pai-attention given `--clock-file` and `--boot-id` (one on
/// the host's clock passes them over as another boot's), and it says the
/// focus on that clock, at the file's time. After each look it aims the head
/// at the focused face on `body/gaze_command`, on that clock too, each aim
/// lasting the body's 250 ms.
#[test]
fn on_the_scene_clock_it_reads_the_scenes_faces_and_says_the_focus_on_its_time() {
    const BOOT: &str = "pai-sim-scene";
    const AT_US: u64 = 5_000_000_000;
    const WALL_MS: u64 = 1_766_000_000_000;
    let root = root("pac");
    let clock = root.path().join("scene-clock");
    // Renamed into place, as the virtual lamp does: a running program never reads it empty, which
    // ends it.
    let next = root.path().join("scene-clock.next");
    let tick = |us: u64| {
        std::fs::write(&next, format!("{us} {}\n", WALL_MS + (us - AT_US) / 1_000)).unwrap();
        std::fs::rename(&next, &clock).unwrap();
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
    let mut aims = bus
        .subscribe_typed(Gaze::TOPIC, "test", Gaze::TYPE)
        .unwrap();
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    world.stamp_monotonic_clock();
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
    let one = json!([{"id": "f1", "xmin": 0.2, "ymin": 0.3, "xmax": 0.4, "ymax": 0.5,
                      "confidence": 0.9}]);
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut at_us = AT_US;
    let (mut found, mut aimed) = (None, None);
    let (header, focus) = loop {
        at_us += 100_000;
        tick(at_us);
        let look = picture(json!({"faces": {"at_us": at_us, "faces": one}}));
        world.publish_json(at_us, &look).unwrap();
        if let Some(message) = said.recv(Duration::from_millis(40)).unwrap() {
            let focus: Focus = message.parse().unwrap();
            if focus.track.is_some() {
                found.get_or_insert((message.header, focus));
            }
        }
        while let Some(message) = aims.recv(Duration::ZERO).unwrap() {
            let gaze: Gaze = message.parse().unwrap();
            if gaze.face.is_some() {
                aimed.get_or_insert((message.header, gaze));
            }
        }
        if found.is_some() && aimed.is_some() {
            break found.take().unwrap();
        }
        if let Some(status) = attention.0.try_wait().unwrap() {
            panic!(
                "pai-attention ended at its start, {status}: {}",
                attention.stderr()
            );
        }
        assert!(
            Instant::now() < deadline,
            "no focus and aim on the scene's face in 20 s: focus {found:?}, aim {aimed:?}"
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
    // The aim: f1's middle (0.3, 0.4) is 0.4 left of the picture's middle
    // and 0.2 above it, 0.2 of its height; said by pai-attention, on the
    // scene's clock, lasting 250 ms.
    let (header, gaze) = aimed.unwrap();
    let sight = gaze.face.unwrap();
    assert!(
        (sight.x + 0.4).abs() < 1e-5
            && (sight.y + 0.2).abs() < 1e-5
            && (sight.size - 0.2).abs() < 1e-5,
        "{sight:?}"
    );
    assert_eq!(header.source, "attention");
    assert_eq!(header.clock.as_deref(), Some(BOOT));
    assert_eq!(header.expires_ms, Some(250));
    assert!((AT_US..=at_us).contains(&header.at_us), "{}", header.at_us);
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

/// The lamp's name rising in the picture (pai-name's first sign, still being said)
/// turns the focus to who calls: the larger of two faces, though the other
/// came first and is the focus.
#[test]
fn a_rising_name_in_the_picture_makes_the_caller_the_focus() {
    let root = root("par");
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut said = bus
        .subscribe_typed(Focus::TOPIC, "test", Focus::TYPE)
        .unwrap();
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    let mut attention = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-attention"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path().join("bus"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let f1 = json!({"id": "f1", "xmin": 0.6, "ymin": 0.3, "xmax": 0.75, "ymax": 0.45, "confidence": 0.9});
    let f2 =
        json!({"id": "f2", "xmin": 0.1, "ymin": 0.2, "xmax": 0.4, "ymax": 0.5, "confidence": 0.9});
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut seen_f1 = false;
    let mut called = false;
    while !called {
        let both = seen_f1;
        let at_us = pai_bus::monotonic_us();
        let mut signals = if both {
            json!({"faces": {"at_us": at_us, "faces": [f1, f2]}})
        } else {
            json!({"faces": {"at_us": at_us, "faces": [f1]}})
        };
        if both {
            signals["name"] = json!({"began_us": at_us - 100_000, "at_us": at_us, "sure_percent": 93, "rising": true});
        }
        world.publish_json(at_us, &picture(signals)).unwrap();
        while let Some(message) = said.recv(Duration::from_millis(40)).unwrap() {
            let focus: Focus = message.parse().unwrap();
            seen_f1 |= focus.track.as_deref() == Some("f1");
            called |=
                both && (focus.track.as_deref(), focus.why) == (Some("f2"), Some(Why::Called));
        }
        if let Some(status) = attention.0.try_wait().unwrap() {
            panic!("pai-attention ended, {status}: {}", attention.stderr());
        }
        assert!(
            Instant::now() < deadline,
            "no call from the rising name in 20 s (f1 seen: {seen_f1})"
        );
    }
}
