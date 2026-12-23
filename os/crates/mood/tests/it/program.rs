use pai_bus::Bus;
use pai_msgs::MoodState;
use std::{
    fs,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

struct Owner(Child);
impl Drop for Owner {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-mood"));
    command.env_clear().arg("serve");
    command
}

#[test]
fn invalid_startup_preserves_an_existing_bus_byte_for_byte() {
    let root = tempfile::Builder::new()
        .prefix("mof")
        .tempdir_in("/tmp")
        .unwrap();
    fs::write(root.path().join("sentinel"), b"existing bus data\0").unwrap();
    let output = command()
        .args(["--zone", "not/a/zone", "--clock-id", ""])
        .arg("--bus-root")
        .arg(root.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(
        fs::read(root.path().join("sentinel")).unwrap(),
        b"existing bus data\0"
    );
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn binary_requires_an_explicit_local_zone() {
    let output = command()
        .args(["--clock-id", "test-host"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--zone is required"));
}

#[test]
fn a_live_owner_is_exclusive_and_publishes_no_actuator_topics() {
    let root = tempfile::Builder::new()
        .prefix("mop")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut output = bus
        .subscribe_typed(MoodState::TOPIC, "test", MoodState::TYPE)
        .unwrap();
    let args = [
        "--zone",
        "UTC",
        "--clock-id",
        "test-host",
        "--run-for-ms",
        "10000",
    ];
    let mut owner = Owner(
        command()
            .args(args)
            .arg("--bus-root")
            .arg(root.path())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let started = Instant::now();
    let state = loop {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "owner never published"
        );
        assert!(
            owner.0.try_wait().unwrap().is_none(),
            "owner exited before publishing"
        );
        if let Some(message) = output.recv(Duration::from_millis(50)).unwrap() {
            break message.parse::<MoodState>().unwrap();
        }
    };
    state.check().unwrap();
    assert_eq!(state.stamp.clock_id, "test-host");
    let second = command()
        .args(args)
        .arg("--bus-root")
        .arg(root.path())
        .output()
        .unwrap();
    assert!(!second.status.success());
    assert!(String::from_utf8_lossy(&second.stderr).contains("already has an owner"));
    for topic in [
        "expression/body",
        "expression/light",
        "body/move",
        "voice/say",
        "light/command",
    ] {
        assert!(
            !root.path().join(topic).exists(),
            "unexpected actuator topic {topic}"
        );
    }
}

#[test]
fn finite_run_reports_counts_and_can_be_restarted_without_private_state() {
    let root = tempfile::Builder::new()
        .prefix("mor")
        .tempdir_in("/tmp")
        .unwrap();
    let args = [
        "--zone",
        "UTC",
        "--clock-id",
        "test-host",
        "--run-for-ms",
        "100",
    ];
    for _ in 0..2 {
        let output = command()
            .args(args)
            .arg("--bus-root")
            .arg(root.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["enabled"], true);
        assert!(report["published"].as_u64().unwrap() > 0);
        assert_eq!(report["accepted"], 0);
    }
    assert!(!root.path().join("mood.json").exists());
    assert!(!root.path().join("memory").exists());
}

#[test]
fn stale_environment_cannot_disable_mood() {
    let zones: &[&str] = if cfg!(target_os = "linux") {
        &["UTC", "system"]
    } else {
        &["UTC"]
    };
    for zone in zones {
        let root = tempfile::Builder::new()
            .prefix("mon")
            .tempdir_in("/tmp")
            .unwrap();
        let output = command()
            .env("PAI_MOOD", "off")
            .env("PAI_MOOD_SEEMS", "off")
            .args([
                "--zone",
                zone,
                "--clock-id",
                "test-host",
                "--run-for-ms",
                "600",
            ])
            .arg("--bus-root")
            .arg(root.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{zone}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("\"enabled\":true"),
            "{zone}"
        );
        let state: MoodState = Bus::new(root.path())
            .unwrap()
            .latest(MoodState::TOPIC)
            .unwrap()
            .expect("a state said")
            .parse()
            .unwrap();
        assert!(state.check().is_ok(), "{zone}");
    }
}

/// On the virtual lamp's scene clock (`--clock-file`, `--boot-id`, as
/// `pai-bus` takes them), Mood's time is the scene's: three hours played in
/// a moment build three hours of company, and its states carry the scene's
/// clock.
#[test]
fn on_a_scene_clock_company_builds_over_the_scenes_hours() {
    let root = tempfile::Builder::new()
        .prefix("moc")
        .tempdir_in("/tmp")
        .unwrap();
    let clock = root.path().join("scene-clock");
    let start_us: u64 = 5_000_000;
    // Noon UTC, a waking hour.
    let wall_ms: u64 = 1_766_232_000_000;
    fs::write(&clock, format!("{start_us} {wall_ms}\n")).unwrap();
    let bus_root = root.path().join("bus");
    let mut owner = Owner(
        command()
            .args(["--zone", "UTC", "--run-for-ms", "20000"])
            .args([
                "--clock-file",
                clock.to_str().unwrap(),
                "--boot-id",
                "pai-sim-scene",
            ])
            .arg("--bus-root")
            .arg(&bus_root)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let latest = || -> Option<serde_json::Value> {
        Bus::new(&bus_root)
            .ok()?
            .latest(MoodState::TOPIC)
            .ok()??
            .json()
            .ok()
    };
    let waited = Instant::now();
    while latest().is_none() && waited.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let first = latest().expect("a first state");
    assert_eq!(first["stamp"]["clock_id"], "pai-sim-scene");
    assert_eq!(first["needs"]["company"], 0.0);
    // The scene moves on three hours at once.
    let hours = 3 * 3_600;
    fs::write(
        &clock,
        format!(
            "{} {}\n",
            start_us + hours * 1_000_000,
            wall_ms + hours * 1_000
        ),
    )
    .unwrap();
    let waited = Instant::now();
    let mut company = 0.0;
    while waited.elapsed() < Duration::from_secs(10) {
        if let Some(state) = latest() {
            company = state["needs"]["company"].as_f64().unwrap_or(0.0);
            if company > 0.0 {
                assert_eq!(state["stamp"]["at_us"], start_us + hours * 1_000_000);
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(company, 0.75, "three hours of four");
    let _ = owner.0.kill();
}

/// The whole program over a night, on the scene's clock: up at 21:59 in an
/// empty room, asleep once it is 22:00, awake again at 07:00, its needs in
/// every state. `pai-thought` steps only while `asleep` is false.
#[test]
fn it_sleeps_and_wakes_by_the_scenes_clock_and_always_says_its_needs() {
    let root = tempfile::Builder::new()
        .prefix("mow")
        .tempdir_in("/tmp")
        .unwrap();
    let clock = root.path().join("scene-clock");
    // 20 Dec 2025, 12:00 UTC, at 5 s of the scene's own clock.
    let (noon_us, noon_ms): (u64, u64) = (5_000_000, 1_766_232_000_000);
    let set = |minutes: u64| {
        // Whole or not at all: the program reads the file as it is written.
        let next = root.path().join("next-clock");
        let (us, ms) = (minutes * 60_000_000, minutes * 60_000);
        fs::write(&next, format!("{} {}\n", noon_us + us, noon_ms + ms)).unwrap();
        fs::rename(&next, &clock).unwrap();
        noon_us + us
    };
    // 20:30, so the room has been quiet for an hour and a half by 22:00.
    set(8 * 60 + 30);
    let bus_root = root.path().join("bus");
    let _owner = Owner(
        command()
            .args(["--zone", "UTC", "--run-for-ms", "30000"])
            .args([
                "--clock-file",
                clock.to_str().unwrap(),
                "--boot-id",
                "pai-sim-scene",
            ])
            .arg("--bus-root")
            .arg(&bus_root)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    // The first state said at or after `at_us`.
    let state_at = |at_us: u64| -> serde_json::Value {
        let waited = Instant::now();
        while waited.elapsed() < Duration::from_secs(10) {
            if let Some(state) = Bus::new(&bus_root)
                .ok()
                .and_then(|bus| bus.latest(MoodState::TOPIC).ok()?)
                .and_then(|message| message.json().ok())
                && state["stamp"]["at_us"].as_u64() >= Some(at_us)
            {
                return state;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no state at {at_us}");
    };
    state_at(noon_us);
    for (minutes, asleep) in [
        (9 * 60 + 59, false),
        (10 * 60, true),
        (18 * 60 + 59, true),
        (19 * 60, false),
    ] {
        let state = state_at(set(minutes));
        assert_eq!(state["asleep"], asleep, "{minutes} min past noon");
        for need in ["company", "rest", "curiosity"] {
            let value = state["needs"][need].as_f64().expect(need);
            assert!((0.0..=1.0).contains(&value), "{need} {value}");
        }
    }
}
