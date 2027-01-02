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
    /// What it said. It is ended first: what a running program says has no end.
    fn stderr(&mut self) -> String {
        let _ = self.0.kill();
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

/// The signals of `moment` and of its replay are the same but for who has gone.
fn but_for_gone(moment: &pai_world::replay::Moment) -> bool {
    let without = |state: &serde_json::Value| {
        let mut signals = state["signals"].clone();
        signals.as_object_mut().unwrap().remove("gone");
        signals
    };
    without(&moment.live) == without(&moment.replayed)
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
    let up_by = Instant::now() + Duration::from_secs(20);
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
        // messages were stamped. It ends with a moment of pai-world's, whose next
        // one is a second away: what the eyes said as it was just saying one may
        // have come before its look or after it, and no recording can tell which.
        let from = Instant::now();
        let mut just_said = false;
        while from.elapsed() < Duration::from_millis(1_300)
            || !just_said && from.elapsed() < Duration::from_secs(5)
        {
            just_said = false;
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
                    just_said = true;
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
    assert!(
        differing
            .iter()
            .any(|m| m.differences().contains(&"people_in_view".to_owned()))
    );
    assert!(
        differing
            .iter()
            // After them it differs in how the one it never saw was last seen (`signals.gone`), and with nobody in view in
            // when a face was last seen at all.
            .all(|m| {
                let seen = m.live["people_in_view"] == 0;
                let later = (m.differences().iter())
                    .all(|name| name == "signals" && but_for_gone(m) || name == "seen" && seen);
                m.differences().contains(&"people_in_view".to_owned()) || later
            }),
        "{:?}",
        differing
            .iter()
            .map(|m| m.differences())
            .collect::<Vec<_>>()
    );
}

/// Brain v3: `hearing/turn` is from `pai-hear`, and
/// pai-world only reads it. A turn said under the voice's name that pauses
/// shows in the world view as it is, wakes a reader of `world/events` with
/// the view already saying so, and pai-world says no turn or line of
/// its own.
#[test]
fn the_world_view_reads_the_voices_turn_and_says_none_itself() {
    use pai_msgs::{HearingLine, HearingTurn, TurnState, WorldEvent, WorldEventKind};
    let root = root("wbh");
    let bus = Bus::new(root.path()).unwrap();
    let mut heard_turns = bus.subscribe(HearingTurn::TOPIC, "test_turn").unwrap();
    let mut heard_lines = bus.subscribe(HearingLine::TOPIC, "test_line").unwrap();
    let mut states = bus.subscribe(WorldState::TOPIC, "test_state").unwrap();
    let mut voice = bus
        .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")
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
    let up_by = Instant::now() + Duration::from_secs(20);
    while states.recv(Duration::from_millis(50)).unwrap().is_none() {
        assert!(
            Instant::now() < up_by,
            "pai-world said no moment: {}",
            world.stderr()
        );
    }
    let mut news = bus
        .subscribe_typed(WorldEvent::TOPIC, "test_news", WorldEvent::TYPE)
        .unwrap();
    // The kept turn's state; none, said to be over or not kept now.
    let kept = || -> Option<String> {
        let kept: serde_json::Value = bus.latest(WorldState::TOPIC).unwrap()?.json().unwrap();
        kept["turn"]["state"].as_str().map(str::to_owned)
    };
    let mut paused = 0;
    let since = pai_bus::monotonic_us();
    // Ten pauses, and the kept state read the instant each event comes: said
    // the other way round, one of them would find the old state. The voice
    // says each state until the world has it, however busy the machine.
    for round in 0..20 {
        let state = [TurnState::Speaking, TurnState::Pausing][round % 2];
        let until = Instant::now() + Duration::from_secs(20);
        let mut taken = false;
        while !taken {
            assert!(Instant::now() < until, "round {round}: {}", world.stderr());
            let turn = HearingTurn {
                line: "voice-line-1".into(),
                state,
                since_us: since,
                request: Some(4),
                words: None,
                began_after: false,
                faint: false,
            };
            voice.publish_json(pai_bus::monotonic_us(), &turn).unwrap();
            while let Some(message) = news.recv(Duration::from_millis(60)).unwrap() {
                if message.parse::<WorldEvent>().unwrap().kind != WorldEventKind::Paused {
                    continue;
                }
                paused += 1;
                taken = true;
                assert_ne!(kept().as_deref(), Some("speaking"));
            }
            if state == TurnState::Speaking {
                taken = kept().as_deref() == Some("speaking");
            }
        }
    }
    assert_eq!(paused, 10, "one change, one event");
    // Every turn heard is the voice's, and no line was said at all.
    while let Some(message) = heard_turns.recv(Duration::ZERO).unwrap() {
        assert_eq!(message.header.source, "voice");
    }
    assert!(heard_lines.recv(Duration::ZERO).unwrap().is_none());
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
    // Renamed into place, as the virtual lamp does: a running program never reads it empty, which
    // ends it.
    let next = root.path().join("scene-clock.next");
    let set = |clock: &std::path::Path| {
        std::fs::write(
            &next,
            format!("{} 1800000000000\n", pai_bus::monotonic_us() + ahead),
        )
        .unwrap();
        std::fs::rename(&next, clock).unwrap();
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

/// The program says what happened on `world/state`, with a line's words, and one begun again gives higher
/// numbers than the last one did. It says once that nobody knows what was in between, and no line of the last one's (0.571).
#[test]
fn what_happened_is_said_and_its_numbers_outlast_a_restart() {
    use pai_msgs::{HearingLine, WorldEventKind, WorldView};
    let root = root("whp");
    let bus = Bus::new(root.path()).unwrap();
    let mut lists = bus
        .subscribe_typed(WorldView::TOPIC, "test", WorldView::TYPE)
        .unwrap();
    let mut voice = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    let mut numbers = Vec::new();
    for id in ["l-1", "l-2"] {
        let _world = Running(
            Command::new(env!("CARGO_BIN_EXE_pai-world"))
                .env_clear()
                .args(["--zone", "UTC", "--bus-root"])
                .arg(root.path())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let until = Instant::now() + Duration::from_secs(20);
        let mut said = false;
        loop {
            assert!(Instant::now() < until, "{id} was never told");
            let Some(message) = lists.recv(Duration::from_millis(100)).unwrap() else {
                continue;
            };
            let view: WorldView = message.parse().unwrap();
            view.check().unwrap();
            let list = view.happened.unwrap();
            let lines = list.entries.iter();
            let line = lines
                .clone()
                .find(|told| told.kind == WorldEventKind::Heard);
            if let Some(line) = line.filter(|line| line.r#ref.as_deref() == Some(id)) {
                let words = line.heard.as_ref().unwrap().words.as_deref();
                assert_eq!(words, Some("Hello there."));
                let kinds: Vec<_> = lines.map(|told| told.kind).collect();
                let (anew, heard) = (WorldEventKind::Anew, WorldEventKind::Heard);
                let expected = if id == "l-1" {
                    vec![heard]
                } else {
                    vec![anew, heard]
                };
                assert_eq!(kinds, expected);
                numbers.push(line.n);
                break;
            }
            // Its first list: it is up, and this one is its own.
            if !std::mem::replace(&mut said, true) {
                continue;
            }
            let at = pai_bus::monotonic_us();
            let line: HearingLine = serde_json::from_value(serde_json::json!({
                "line": id, "final": true, "called": {"open": false}, "start_us": at,
                "words": "Hello there."}))
            .unwrap();
            voice.publish_json(at, &line).unwrap();
        }
    }
    assert!(numbers[0] < numbers[1], "{numbers:?}");
}

/// Eyes on `eyes/known` for a test, as the real ones take waits: a wait for a count not theirs is
/// answered at once, any other at the next change or a heartbeat on. `None` stops answering.
type Knows = std::sync::Arc<std::sync::Mutex<(Option<serde_json::Value>, u64)>>;

fn eyes_that_know(bus: &Bus, knows: &Knows) {
    use pai_bus::service::{Caller, Server, Writer};
    use pai_msgs::known::{KNOWN_SERVICE, KNOWN_TYPE, KNOWN_WAIT, SUBSCRIBE_HEARTBEAT};
    let unit = "pai-world.service";
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some(unit.into()),
    };
    let allowed = [Writer::new(unit, "root")];
    let mut eyes =
        Server::bind_private_for_test(bus, KNOWN_SERVICE, KNOWN_TYPE, "eyes", &allowed, caller)
            .unwrap();
    let knows = std::sync::Arc::clone(knows);
    thread::spawn(move || {
        let mut held = Vec::new();
        loop {
            if let Ok(Some(call)) = eyes.recv(Duration::from_millis(5)) {
                held.push((call, Instant::now()));
            }
            let (answer, rev) = knows.lock().unwrap().clone();
            for (call, since) in std::mem::take(&mut held) {
                let theirs = call.body[KNOWN_WAIT] == rev;
                match &answer {
                    Some(answer) if !theirs || since.elapsed() >= SUBSCRIBE_HEARTBEAT => {
                        let mut answer = answer.clone();
                        answer["rev"] = rev.into();
                        let _ = eyes.reply(call, Ok(answer));
                    }
                    _ => held.push((call, since)),
                }
            }
            eyes.forget_kept();
        }
    });
}

/// Whose a face is, asked of the eyes (contract 0.159): memory's id on the person whose face it is
/// though another is nearer, gone with the eyes' next word or when they stop answering, and no
/// name, though these eyes say one.
#[test]
fn whose_a_face_is_comes_from_the_eyes_by_memorys_id_and_never_a_name() {
    let root = root("wkf");
    let bus = Bus::new(root.path()).unwrap();
    let person = "p-0123456789abcdef";
    let known = |face: serde_json::Value| {
        serde_json::json!({"name": "Generated Person", "id": person, "face": face, "held": false,
            "age_ms": 0, "names_rev": 0})
    };
    let knows: Knows = Default::default();
    *knows.lock().unwrap() = (Some(known("f2".into())), 1);
    eyes_that_know(&bus, &knows);
    let mut moments = bus
        .subscribe_typed(WorldState::TOPIC, "test", WorldState::TYPE)
        .unwrap();
    let mut eyes = bus
        .publisher_declared(
            pai_msgs::Faces::TOPIC,
            &pai_msgs::Faces::declaration(),
            "eyes",
        )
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
    let face = |id: &str, xmin: f32, tall: f32| {
        serde_json::json!({"id": id, "xmin": xmin, "ymin": 0.1, "xmax": xmin + 0.2,
            "ymax": 0.1 + tall, "confidence": 0.9, "facing": true})
    };
    let faces: pai_msgs::Faces = serde_json::from_value(
        serde_json::json!({"faces": [face("f1", 0.1, 0.5), face("f2", 0.6, 0.3)]}),
    )
    .unwrap();
    let whose = |message: &pai_bus::Message| -> Vec<Option<String>> {
        let said: serde_json::Value = message.json().unwrap();
        assert!(!said.to_string().contains("Generated"), "{said}");
        let people = said["people"].as_array().cloned().unwrap_or_default();
        let id = |one: &serde_json::Value| one["person"].as_str().map(str::to_owned);
        people.iter().map(id).collect()
    };
    let told = std::cell::RefCell::new(Vec::new());
    let mut until = |known: [Option<&str>; 2]| {
        let known = known.map(|id| id.map(str::to_owned));
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            eyes.publish_json(pai_bus::monotonic_us(), &faces).unwrap();
            while let Some(message) = moments.recv(Duration::from_millis(50)).unwrap() {
                let now = whose(&message);
                told.borrow_mut().push(now.clone());
                if now == known {
                    return;
                }
            }
            if Instant::now() >= deadline {
                panic!("never {known:?}: {}", world.stderr());
            }
        }
    };
    until([None, Some(person)]);
    // Said with no face to put it to: not known, never the nearest.
    *knows.lock().unwrap() = (Some(known(serde_json::Value::Null)), 2);
    until([None, None]);
    *knows.lock().unwrap() = (Some(known("f1".into())), 3);
    until([Some(person), None]);
    // Two known at once: each has their own id, and one that is no id is nobody's.
    let other = "p-00000000000000aa";
    let mut both = known("f1".into());
    both["faces"] = serde_json::json!([{"id": other, "face": "f2", "age_ms": 0}]);
    *knows.lock().unwrap() = (Some(both.clone()), 4);
    until([Some(person), Some(other)]);
    both["faces"][0]["id"] = "Generated Other".into();
    *knows.lock().unwrap() = (Some(both), 5);
    until([Some(person), None]);
    // The eyes are late with one answer: who is there stays known meanwhile.
    let answer = knows.lock().unwrap().0.take();
    let late = Instant::now() + pai_msgs::known::WAIT_WITHIN + Duration::from_millis(700);
    told.borrow_mut().clear();
    while Instant::now() < late {
        until([Some(person), None]);
    }
    let known = [Some(person.to_owned()), None];
    assert!(told.borrow().iter().all(|now| *now == known), "{told:?}");
    *knows.lock().unwrap() = (answer, 6);
    until([Some(person), None]);
    // The eyes stop answering: nobody is known.
    *knows.lock().unwrap() = (None, 7);
    until([None, None]);
}

/// Who the lamp is, the part `me`: what its settings had said before `pai-world` was up stands in it, each as its own topic has it.
/// Its number rises only as one of them changes, however often the energy is said again. Ended hard and begun anew it says the
/// same once more. That whoever began later is given it: `parts.rs`, as no kernel names a caller off Linux.
#[test]
fn who_the_lamp_is_is_a_part_said_only_as_a_setting_changes() {
    use pai_msgs::{
        Energy, PartsHeld, SetupCharacter, SetupLanguage, SetupPlace, WorldMe, WorldPart,
    };
    use serde_json::{Value, json};
    let root = root("wbm");
    let bus = Bus::new(root.path()).unwrap();
    let says = |topic: &str, declaration: pai_bus::Declaration, name: &str| {
        bus.publisher_declared(topic, &declaration, name).unwrap()
    };
    let mut character = says(
        SetupCharacter::TOPIC,
        SetupCharacter::declaration(),
        "setup",
    );
    let mut language = says(SetupLanguage::TOPIC, SetupLanguage::declaration(), "setup");
    let mut energy = says(Energy::TOPIC, Energy::declaration(), "cloud");
    let mut place = says(SetupPlace::TOPIC, SetupPlace::declaration(), "setup");
    let begin = || {
        Running(
            Command::new(env!("CARGO_BIN_EXE_pai-world"))
                .env_clear()
                .args(["--zone", "UTC", "--bus-root"])
                .arg(root.path())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        )
    };
    // As every program reads a part (contract 0.600).
    let wants = |held: &mut PartsHeld,
                 heard: &mut pai_bus::Subscriber,
                 states: &mut pai_bus::Subscriber,
                 whole: &Value| {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            while let Some(message) = heard.recv(Duration::ZERO).unwrap() {
                assert_eq!(message.header.source, pai_world::PUBLISHER);
                held.part(message.parse().unwrap());
            }
            if let Some(state) = states.recv(Duration::from_millis(50)).unwrap() {
                held.world(
                    state.parse::<pai_msgs::WorldView>().unwrap().parts,
                    u64::MAX,
                );
            }
            if held.told(WorldMe::PART, 1) == Some(whole) {
                return;
            }
            assert!(Instant::now() < until, "never so: {whole}, {held:?}");
        }
    };
    let now = pai_bus::monotonic_us;
    let words = json!({"words": "calm, a bit cheeky"});
    character.publish_json(now(), &words).unwrap();
    (language.publish_json(now(), &json!({"language": "vi"}))).unwrap();
    let lively = json!({"level": 4, "chosen": true});
    energy.publish_json(now(), &lively).unwrap();
    let mut whole = json!({"character": words, "energy": lively, "language": {"language": "vi"}});

    let topic = WorldPart::topic(WorldMe::PART).unwrap();
    let mut heard = (bus.subscribe_typed(&topic, "test_me", WorldPart::TYPE)).unwrap();
    let mut states = (bus.subscribe_typed(WorldState::TOPIC, "test_me", WorldState::TYPE)).unwrap();
    let mut held = PartsHeld::default();
    let first = begin();
    wants(&mut held, &mut heard, &mut states, &whole);
    for _ in 0..5 {
        energy.publish_json(now(), &lively).unwrap();
        thread::sleep(Duration::from_millis(100));
    }
    assert!(
        heard.recv(Duration::from_millis(300)).unwrap().is_none(),
        "the same is no news"
    );
    language
        .publish_json(now(), &json!({"language": null}))
        .unwrap();
    (place.publish_json(now(), &json!({"name": "Thao Dien, Thu Duc"}))).unwrap();
    whole["language"] = json!({"language": null});
    whole["place"] = json!({"name": "Thao Dien, Thu Duc"});
    wants(&mut held, &mut heard, &mut states, &whole);
    let me = WorldMe::of(held.told(WorldMe::PART, 1).unwrap()).unwrap();
    assert_eq!(
        me.language,
        Some(SetupLanguage::default()),
        "none chosen is known"
    );
    assert_eq!(me.voice, None, "nobody has said a voice");

    drop(first);
    let _again = begin();
    held = PartsHeld::default();
    wants(&mut held, &mut heard, &mut states, &whole);
}

/// On a scene's clock, which runs behind the computer's, it is ended twice within a moment: each start takes up the list of the one before. Its numbers went on
/// from the computer's clock, so the next start took them for some of a time to come and began with nothing (#13331, 31 December 2026).
#[test]
fn ended_twice_on_a_scenes_clock_it_still_goes_on_with_its_list() {
    use pai_msgs::{WorldEventKind, WorldView};
    let root = root("wbt");
    let clock = root.path().join("scene-clock");
    let behind_us = pai_bus::monotonic_us() / 2;
    let scene_us = move || pai_bus::monotonic_us() - behind_us;
    // Renamed into place: a running program never reads it empty.
    let next = root.path().join("scene-clock.next");
    let set = || {
        std::fs::write(&next, format!("{} 1800000000000\n", scene_us())).unwrap();
        std::fs::rename(&next, &clock).unwrap();
    };
    set();
    let desk = Bus::new(root.path().join("bus"))
        .unwrap()
        .clocks(|| 1_800_000_000_000, scene_us)
        .boot_id(Some("pai-sim-scene"));
    let mut states = (desk.subscribe_typed(WorldState::TOPIC, "test", WorldState::TYPE)).unwrap();
    for earlier in 0..3 {
        let mut world = Running(
            Command::new(env!("CARGO_BIN_EXE_pai-world"))
                .env_clear()
                .args(["--zone", "UTC", "--bus-root"])
                .arg(root.path().join("bus"))
                .arg("--clock-file")
                .arg(&clock)
                .args(["--boot-id", "pai-sim-scene"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let deadline = Instant::now() + Duration::from_secs(20);
        // The bus sends a message before it keeps it: with the third one the second is kept.
        let mut said = 0;
        while said < 3 {
            assert!(Instant::now() < deadline, "silent: {}", world.stderr());
            set();
            let Some(state) = states.recv(Duration::from_millis(50)).unwrap() else {
                continue;
            };
            let list = state.parse::<WorldView>().unwrap().happened.unwrap();
            let starts = (list.entries.iter()).filter(|one| one.kind == WorldEventKind::Anew);
            assert_eq!(starts.count(), earlier, "the starts before this one");
            said += 1;
        }
    }
}

/// Ended hard in the middle and begun anew, with nothing forgotten in between: what had happened is there with its words, each under its number. Where memory
/// has forgotten something meanwhile it's without them (contract 0.608). Off Linux alone: there the kernel names who may say memory's mark.
#[cfg(not(target_os = "linux"))]
#[test]
fn ended_hard_and_begun_anew_it_goes_on_with_what_had_happened() {
    use pai_msgs::{HearingLine, MemoryPages, PageCounts, WorldHappened, WorldView};
    use serde_json::json;
    let root = root("wba");
    let bus = Bus::new(root.path()).unwrap();
    let mut pages = bus
        .publisher_declared(MemoryPages::TOPIC, &MemoryPages::declaration(), "memory")
        .unwrap();
    let mut lines = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "hear")
        .unwrap();
    let mut states = (bus.subscribe_typed(WorldState::TOPIC, "test", WorldState::TYPE)).unwrap();
    let mut marks = |mark: &str| {
        let said = MemoryPages {
            run: "a1".into(),
            pages: PageCounts::default(),
            forgot: mark.into(),
            at_us: 1,
        };
        pages.publish_json(pai_bus::monotonic_us(), &said).unwrap();
    };
    let begin = || {
        Running(
            Command::new(env!("CARGO_BIN_EXE_pai-world"))
                .env_clear()
                .args(["--zone", "UTC", "--bus-root"])
                .arg(root.path())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        )
    };
    let mut until = |what: &str, so: &dyn Fn(&WorldHappened) -> bool| -> WorldHappened {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(state) = states.recv(Duration::from_millis(50)).unwrap()
                && let Some(list) = state.parse::<WorldView>().unwrap().happened
                && so(&list)
            {
                return list;
            }
            assert!(Instant::now() < deadline, "never: {what}");
        }
    };
    let anew = |list: &WorldHappened| {
        let kind = pai_msgs::WorldEventKind::Anew;
        list.entries.iter().filter(|one| one.kind == kind).count()
    };
    let heard = |list: &WorldHappened| -> Vec<(u64, Option<String>)> {
        let heard = list
            .entries
            .iter()
            .filter_map(|one| Some((one.n, one.heard.as_ref()?)));
        heard.map(|(n, line)| (n, line.words.clone())).collect()
    };
    marks("17f");
    let first = begin();
    until("memory's mark", &|list| {
        list.forgot_mark.as_deref() == Some("17f")
    });
    let now = pai_bus::monotonic_us();
    let line = json!({"line": "l-1", "final": true, "called": {"open": false}, "start_us": now, "opened": "person",
        "words": "The code is 4711.", "sound": {"for_ms": 700}});
    lines.publish_json(now, &line).unwrap();
    let before = heard(&until("the line", &|list| !heard(list).is_empty()));
    // The bus sends a message before it keeps it: the second one behind the line, and it's kept. Whoever said the line holds it as long (0.606).
    for _ in 0..2 {
        until("said once more", &|_| true);
    }
    drop(first);
    let second = begin();
    assert_eq!(heard(&until("begun anew", &|list| anew(list) == 1)), before);
    for _ in 0..2 {
        until("said once more", &|_| true);
    }
    drop(second);
    marks("180");
    let _third = begin();
    let list = until("begun anew again", &|list| anew(list) == 2);
    assert!(heard(&list).is_empty() && list.taken_back.contains(&before[0].0));
}

/// It tells systemd that its loop turns, so that one that hangs is ended (`WatchdogSec` in its unit).
#[test]
fn it_says_that_its_loop_turns() {
    let root = root("wbw");
    let path = root.path().join("notify");
    let systemd = std::os::unix::net::UnixDatagram::bind(&path).unwrap();
    systemd
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let _world = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-world"))
            .env_clear()
            .env("NOTIFY_SOCKET", &path)
            .env("WATCHDOG_USEC", "400000")
            .args(["--zone", "UTC", "--bus-root"])
            .arg(root.path().join("bus"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    for _ in 0..3 {
        let mut said = [0; 64];
        let long = systemd.recv(&mut said).unwrap();
        assert_eq!(&said[..long], b"WATCHDOG=1");
    }
}

/// Whom memory knows is a part of its own, from the program itself; forgotten while the program was gone, the part that the bus still keeps is emptied by the
/// next one. Not on Linux: there it takes memory's topics from memory's own unit alone, which a test isn't.
#[cfg(not(target_os = "linux"))]
#[test]
fn whom_it_knows_is_a_part_and_somebody_forgotten_meanwhile_has_none() {
    use pai_msgs::{MemoryOfPerson, MemoryPages, PageCounts, WorldKnown, WorldPart};
    const ANA: &str = "p-0123456789abcdef";
    let root = root("wbk");
    let bus = Bus::new(root.path()).unwrap();
    let mut pages = bus
        .publisher_declared(MemoryPages::TOPIC, &MemoryPages::declaration(), "memory")
        .unwrap();
    let topic = pai_msgs::person_topic(ANA).unwrap();
    let mut person = bus
        .publisher_declared(&topic, &MemoryOfPerson::declaration(), "memory")
        .unwrap();
    let mut knows = |about: &str, mark: &str| {
        let page = MemoryOfPerson {
            about: about.into(),
            forgot: mark.into(),
            ..MemoryOfPerson::default()
        };
        person.publish_json(pai_bus::monotonic_us(), &page).unwrap();
    };
    let part = WorldPart::topic(&WorldKnown::part(ANA)).unwrap();
    // Each second memory says its mark, until the part is as it should be.
    let mut until = |mark: &str, so: &dyn Fn(&WorldPart) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let said = MemoryPages {
                run: "a1".into(),
                pages: PageCounts::default(),
                forgot: mark.into(),
                at_us: 1,
            };
            pages.publish_json(pai_bus::monotonic_us(), &said).unwrap();
            let kept = bus.latest(&part).unwrap();
            if kept.is_some_and(|kept| so(&kept.parse().unwrap())) {
                return;
            }
            assert!(Instant::now() < deadline, "never under {mark}");
            thread::sleep(Duration::from_millis(50));
        }
    };
    let begin = || {
        Running(
            Command::new(env!("CARGO_BIN_EXE_pai-world"))
                .env_clear()
                .args(["--zone", "UTC", "--bus-root"])
                .arg(root.path())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        )
    };
    knows("likes tea", "17f");
    let first = begin();
    until("17f", &|part| part.body["about"] == "likes tea");
    drop(first);
    knows("", "180");
    let _next = begin();
    until("180", &|part| part.body.is_null());
}
