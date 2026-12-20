//! pai-world as the lamp runs it: its names on the bus, and the program
//! itself started with its switch on and stopped as systemd stops it
//! (#9161, Reviewer-three: `pai-world` as a publisher name was refused, so
//! it could not start, and the tests of its parts never started it).
use pai_bus::Bus;
use pai_msgs::{Diagnostic, WorldState};
use std::io::{self, Read};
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

/// Every name pai-world takes on the bus is one the bus takes. The bus's
/// own check (`[a-z][a-z0-9_]{0,31}`) is reached through a real publisher
/// and subscriber, so the rule is never copied here.
#[test]
fn every_name_lamp_world_takes_on_the_bus_is_one_the_bus_takes() {
    let root = root("wbn");
    let bus = Bus::new(root.path()).unwrap();
    for name in pai_world::PUBLISHERS {
        if let Err(error) =
            bus.publisher_declared(WorldState::TOPIC, &WorldState::declaration(), name)
        {
            panic!("the bus refuses publisher {name:?}: {error}");
        }
    }
    for name in pai_world::SUBSCRIBERS {
        if let Err(error) = bus.subscribe_typed(WorldState::TOPIC, name, WorldState::TYPE) {
            panic!("the bus refuses subscriber {name:?}: {error}");
        }
    }
}

#[test]
fn the_old_publisher_name_is_refused_by_the_bus() {
    let root = root("wbo");
    let bus = Bus::new(root.path()).unwrap();
    let error = bus
        .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "pai-world")
        .err()
        .unwrap();
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{error}");
    assert!(error.to_string().contains("publisher name"), "{error}");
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

/// The program's own entry, against a bus of its own:
/// it starts, says one moment on `world/state` under its name, reports on
/// `diagnostics`, and on SIGTERM (systemd's stop) says that it stops on
/// purpose and exits with success.
#[test]
fn it_starts_says_the_moment_and_stops_cleanly() {
    let root = root("wst");
    let bus = Bus::new(root.path()).unwrap();
    let mut moments = bus
        .subscribe_typed(WorldState::TOPIC, "test", WorldState::TYPE)
        .unwrap();
    let mut reports = bus
        .subscribe_typed(Diagnostic::TOPIC, "test", Diagnostic::TYPE)
        .unwrap();
    let mut world = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-world"))
            .env_clear()
            .args(["--zone", "UTC", "--bus-root"])
            .arg(root.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );

    let deadline = Instant::now() + Duration::from_secs(20);
    let first = loop {
        if let Some(message) = moments.recv(Duration::from_millis(100)).unwrap() {
            break message;
        }
        if let Some(status) = world.0.try_wait().unwrap() {
            panic!("pai-world ended at its start, {status}: {}", world.stderr());
        }
        assert!(Instant::now() < deadline, "no world/state in 20 s");
    };
    assert_eq!(first.header.source, pai_world::PUBLISHER);
    let moment: WorldState = first.parse().unwrap();
    assert!(moment.check().is_ok(), "{moment:?}");

    let sent = Command::new("kill")
        .args(["-TERM", &world.0.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success(), "kill -TERM: {sent}");
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = world.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "still running 10 s after TERM");
        thread::sleep(Duration::from_millis(20));
    };
    let stderr = world.stderr();
    assert!(status.success(), "{status}: {stderr}");
    assert!(stderr.contains("stopped on purpose"), "{stderr}");

    // Its reports: well while it ran, and stopping on purpose last.
    let mut said = Vec::new();
    while let Some(message) = reports.recv(Duration::from_millis(200)).unwrap() {
        if message.header.source == pai_world::PUBLISHER {
            said.push(message.parse::<Diagnostic>().unwrap());
        }
    }
    assert!(
        said.first()
            .is_some_and(|report| report.name == "world" && !report.is_stopping()),
        "{said:?}"
    );
    assert!(said.last().is_some_and(Diagnostic::is_stopping), "{said:?}");
}

/// The standard alphabet, with padding, as `pai-bus record-all` writes it.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let group = chunk
            .iter()
            .enumerate()
            .fold(0u32, |group, (index, &byte)| {
                group | u32::from(byte) << (16 - 8 * index)
            });
        for index in 0..4 {
            if index <= chunk.len() {
                text.push(ALPHABET[(group >> (18 - 6 * index) & 63) as usize] as char);
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// Brain v3's test rig: the real pai-world on a bus of its own, its topics
/// recorded in the order they came as `pai-bus record-all` records them, and
/// the replay (`pai_world::replay`) gives the world view pai-world said at
/// every moment it said one. The same recording with one message of the
/// eyes taken out does not: the check can tell.
#[test]
fn a_recording_replayed_gives_the_world_view_pai_world_said() {
    use pai_msgs::{Face, Faces};
    let root = root("wrp");
    let bus = Bus::new(root.path()).unwrap();
    let mut ears = [
        bus.subscribe(Faces::TOPIC, "record").unwrap(),
        bus.subscribe(WorldState::TOPIC, "record").unwrap(),
    ];
    let unix_ms = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    };
    let mut lines = vec![
        serde_json::json!({"recording": {"format": 1, "boot": pai_bus::kernel_boot_id(),
            "recv_us": pai_bus::monotonic_us(), "recv_unix_ms": unix_ms()}})
        .to_string(),
    ];
    let mut eyes = bus
        .publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")
        .unwrap();
    let mut world = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-world"))
            .env_clear()
            .args(["--zone", "UTC", "--bus-root"])
            .arg(root.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let face = |id: &str| Face {
        id: id.into(),
        xmin: 0.2,
        ymin: 0.2,
        xmax: 0.4,
        ymax: 0.5,
        confidence: 0.9,
        yaw: None,
        facing: Some(true),
        pitch: None,
        looking: None,
        speaking: None,
        follows: None,
    };
    // pai-world is up once it says its first moment (it says one each
    // second): the eyes speak only then, so a start slowed by a busy machine
    // never misses their first message. What came before is not recorded.
    let up_by = Instant::now() + Duration::from_secs(10);
    'up: while Instant::now() < up_by {
        for ear in &mut ears {
            while let Some(message) = ear.recv(Duration::ZERO).unwrap() {
                if message.header.topic == WorldState::TOPIC {
                    break 'up;
                }
            }
        }
        thread::sleep(Duration::from_millis(5));
    }
    for ear in &mut ears {
        while ear.recv(Duration::ZERO).unwrap().is_some() {}
    }
    let mut n = 0u64;
    // What pai-world said, and the line of the eyes' message with two faces.
    let (mut moments, mut two_at) = (0, None);
    let started = Instant::now();
    for (step, people) in [1usize, 2, 0, 1].into_iter().enumerate() {
        let list = (0..people)
            .map(|index| face(&format!("f{step}{index}")))
            .collect();
        eyes.publish_json(pai_bus::monotonic_us(), &Faces { faces: list })
            .unwrap();
        // Listen as record-all does: every topic each look, in the order the
        // messages were stamped.
        let until = Instant::now() + Duration::from_millis(1_300);
        while Instant::now() < until {
            let read_us = pai_bus::monotonic_us();
            let mut heard = Vec::new();
            for ear in &mut ears {
                while let Some(message) = ear.recv(Duration::ZERO).unwrap() {
                    heard.push(message);
                }
            }
            heard.sort_by_key(|message| message.header.at_us);
            for message in heard {
                n += 1;
                if message.header.topic == WorldState::TOPIC {
                    moments += 1;
                }
                if message.header.topic == Faces::TOPIC && people == 2 {
                    two_at = Some(lines.len());
                }
                lines.push(
                    serde_json::json!({"n": n, "recv_us": read_us, "header": message.header,
                        "payload_b64": base64(&message.payload)})
                    .to_string(),
                );
            }
            thread::sleep(Duration::from_millis(5));
        }
        if let Some(status) = world.0.try_wait().unwrap() {
            panic!("pai-world ended, {status}: {}", world.stderr());
        }
    }
    assert!(started.elapsed() < Duration::from_secs(20));
    assert!(moments >= 4, "pai-world said {moments} moments");
    let replayed = pai_world::replay::replay(lines.join("\n").as_bytes()).unwrap();
    let compared: Vec<_> = replayed.moments.iter().filter(|m| !m.before).collect();
    assert!(compared.len() >= 4, "{} compared", compared.len());
    for moment in &compared {
        assert!(moment.same(), "n {}: {:?}", moment.n, moment.differences());
    }
    // Every count of people pai-world said is in it: 1, 2, 0 and 1 again.
    let counts: Vec<u64> = compared
        .iter()
        .map(|moment| moment.live["people_in_view"].as_u64().unwrap())
        .collect();
    let mut changes = counts.clone();
    changes.dedup();
    assert_eq!(changes, [1, 2, 0, 1], "{counts:?}");
    // Without the eyes' message with two faces, the replay can't give the
    // moments that held two people, and says so.
    let mut cut = lines.clone();
    cut.remove(two_at.unwrap());
    let replayed = pai_world::replay::replay(cut.join("\n").as_bytes()).unwrap();
    let differing: Vec<_> = replayed
        .moments
        .iter()
        .filter(|m| !m.before && !m.same())
        .collect();
    assert!(!differing.is_empty());
    assert!(
        differing
            .iter()
            .all(|m| m.differences().contains(&"people_in_view".to_owned())),
        "{:?}",
        differing
            .iter()
            .map(|m| m.differences())
            .collect::<Vec<_>>()
    );
}

/// Brain v3 (`hearing.rs`), through the program on a bus: a voice that
/// speaks, pauses and goes quiet, as `voice/activity` says it today, is said
/// as the contract's `hearing/turn` (speaking, pausing, ended, one line id)
/// and `hearing/line` (as it opens, and final with the voice's verdict); and
/// the world view reads that turn, so it says `paused` while the person
/// pauses.
#[test]
fn the_voices_activity_is_said_as_the_contracts_turn_and_line() {
    use pai_msgs::{
        ClockStamp, HearingLine, HearingTurn, PersonActivity, TurnState, TurnVerdict, VoiceTurn,
    };
    let root = root("wbh");
    let bus = Bus::new(root.path()).unwrap();
    let mut heard_turns = bus.subscribe(HearingTurn::TOPIC, "test_turn").unwrap();
    let mut heard_lines = bus.subscribe(HearingLine::TOPIC, "test_line").unwrap();
    let mut states = bus.subscribe(WorldState::TOPIC, "test_state").unwrap();
    let mut activity = bus
        .publisher_declared(
            PersonActivity::TOPIC,
            &PersonActivity::declaration(),
            "voice",
        )
        .unwrap();
    let mut verdicts = bus
        .publisher_declared(VoiceTurn::TOPIC, &VoiceTurn::declaration(), "voice")
        .unwrap();
    let mut world = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-world"))
            .env_clear()
            .args(["--zone", "UTC", "--bus-root"])
            .arg(root.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    // Up once it says its first moment.
    let up_by = Instant::now() + Duration::from_secs(10);
    while states.recv(Duration::from_millis(50)).unwrap().is_none() {
        assert!(
            Instant::now() < up_by,
            "pai-world said no moment: {}",
            world.stderr()
        );
    }
    let say = |activity: &mut pai_bus::Publisher, speaking: bool| {
        let now = pai_bus::monotonic_us();
        let value = PersonActivity {
            stamp: ClockStamp {
                clock_id: "boot".into(),
                at_us: now,
                sequence: now,
            },
            session_id: "voice-1".into(),
            turn: 1,
            request: 4,
            speaking,
        };
        activity.publish_json(now, &value).unwrap();
    };
    let (mut turns, mut lines, mut opens) = (Vec::new(), Vec::new(), Vec::new());
    let mut listen = |for_ms: u64,
                      speaking: Option<bool>,
                      turns: &mut Vec<HearingTurn>,
                      lines: &mut Vec<HearingLine>,
                      opens: &mut Vec<String>| {
        let until = Instant::now() + Duration::from_millis(for_ms);
        while Instant::now() < until {
            if let Some(speaking) = speaking {
                say(&mut activity, speaking);
            }
            thread::sleep(Duration::from_millis(100));
            while let Some(message) = heard_turns.recv(Duration::ZERO).unwrap() {
                assert_eq!(message.header.source, pai_world::HEARING);
                turns.push(message.parse::<HearingTurn>().unwrap());
            }
            while let Some(message) = heard_lines.recv(Duration::ZERO).unwrap() {
                lines.push(message.parse::<HearingLine>().unwrap());
            }
            while let Some(message) = states.recv(Duration::ZERO).unwrap() {
                let state: serde_json::Value = message.json().unwrap();
                if let Some(open) = state["open"].as_str() {
                    opens.push(open.to_owned());
                }
            }
        }
    };
    // Speaking for 0.5 s, paused for 0.7 s, then the voice says nothing more.
    listen(500, Some(true), &mut turns, &mut lines, &mut opens);
    listen(700, Some(false), &mut turns, &mut lines, &mut opens);
    listen(1_500, None, &mut turns, &mut lines, &mut opens);
    verdicts
        .publish_json(
            pai_bus::monotonic_us(),
            &VoiceTurn {
                request: 4,
                verdict: TurnVerdict::Answered,
            },
        )
        .unwrap();
    listen(500, None, &mut turns, &mut lines, &mut opens);
    let mut said: Vec<TurnState> = turns.iter().map(|turn| turn.state).collect();
    said.dedup();
    assert_eq!(
        said,
        [TurnState::Speaking, TurnState::Pausing, TurnState::Ended],
        "{turns:?}"
    );
    assert!(
        turns
            .iter()
            .all(|turn| turn.line == turns[0].line && turn.check().is_ok())
    );
    assert_eq!(
        lines.iter().map(|line| line.r#final).collect::<Vec<_>>(),
        [false, true],
        "{lines:?}"
    );
    assert!(lines.iter().all(|line| line.line == turns[0].line));
    assert!(lines[1].called.open, "answered: said to the lamp");
    assert!(opens.iter().any(|open| open == "paused"), "{opens:?}");
    assert!(world.0.try_wait().unwrap().is_none(), "{}", world.stderr());
}

/// One run of the real pai-world on `root`, given `extra` arguments, while a
/// face is said on the scripted desk's clock (ten minutes ahead of this
/// host's, under its own boot id, as `pai-sim scene` keeps it): the people
/// in view pai-world says, read on that same clock.
fn people_seen_on_the_desks_clock(name: &str, with_the_desks_clock: bool) -> Option<u64> {
    use pai_msgs::{Face, Faces};
    let root = root(name);
    let clock = root.path().join("scene-clock");
    let ahead = 600_000_000;
    let set = |clock: &std::path::Path| {
        std::fs::write(
            clock,
            format!("{} 1800000000000\n", pai_bus::monotonic_us() + ahead),
        )
        .unwrap();
    };
    set(&clock);
    let reading = clock.clone();
    let monotonic = move || -> u64 {
        std::fs::read_to_string(&reading)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let desk = Bus::new(root.path().join("bus"))
        .unwrap()
        .clocks(|| 1_800_000_000_000, monotonic)
        .boot_id(Some("pai-sim-scene"));
    let mut moments = desk
        .subscribe_typed(WorldState::TOPIC, "test", WorldState::TYPE)
        .unwrap();
    let mut eyes = desk
        .publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")
        .unwrap();
    assert!(eyes.stamp_monotonic_clock());
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-world"));
    command
        .env_clear()
        .args(["--zone", "UTC", "--bus-root"])
        .arg(root.path().join("bus"));
    if with_the_desks_clock {
        command
            .arg("--clock-file")
            .arg(&clock)
            .args(["--boot-id", "pai-sim-scene"]);
    }
    let mut world = Running(
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let face = Face {
        id: "f1".into(),
        xmin: 0.2,
        ymin: 0.2,
        xmax: 0.4,
        ymax: 0.5,
        confidence: 0.9,
        yaw: None,
        facing: Some(true),
        pitch: None,
        looking: None,
        speaking: None,
        follows: None,
    };
    // Long enough for a first moment with the face; without the desk's clock
    // it never comes, so that run waits less.
    let wait = if with_the_desks_clock { 10 } else { 3 };
    let deadline = Instant::now() + Duration::from_secs(wait);
    let mut seen = None;
    while Instant::now() < deadline {
        set(&clock);
        eyes.publish_json(
            desk.now().monotonic_us,
            &Faces {
                faces: vec![face.clone()],
            },
        )
        .unwrap();
        while let Some(message) = moments.recv(Duration::from_millis(100)).unwrap() {
            if message.header.source == pai_world::PUBLISHER {
                let state: serde_json::Value = message.json().unwrap();
                seen = state["people_in_view"].as_u64();
                if seen == Some(1) {
                    // Said on the desk's clock, as its own stamp says.
                    assert_eq!(message.header.clock.as_deref(), Some("pai-sim-scene"));
                    return seen;
                }
            }
        }
        if let Some(status) = world.0.try_wait().unwrap() {
            panic!("pai-world ended, {status}: {}", world.stderr());
        }
    }
    seen
}

/// Brain v3's rig, "the loop on the scene clock" (Brain Loop's 0 of 6): with
/// `--clock-file` and `--boot-id`, pai-world takes the scripted desk's face,
/// stamped on the desk's clock, and says the moment on that clock. Without
/// them the face is another boot's, passed over as expired, and nobody is in
/// view.
#[test]
fn on_the_desks_clock_pai_world_sees_the_desks_person() {
    assert_eq!(people_seen_on_the_desks_clock("wsc1", true), Some(1));
    assert_ne!(people_seen_on_the_desks_clock("wsc2", false), Some(1));
}
