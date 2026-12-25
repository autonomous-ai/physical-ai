//! The judge as `pai-mind` runs it, on a bus, with no model: it hears a stop, and calls no line
//! that only a model can tell the listener of (`src/call/run/tests.rs` has one). Off Linux only: there the
//! program takes `stop/heard` from `pai-stop`'s unit, which no test is.
#![cfg(not(target_os = "linux"))]
use pai_bus::{Bus, Subscriber, monotonic_us};
use pai_mind::call::SUBSCRIBER;
use pai_msgs::{
    BodyNow, BodyPosture, CallKind, CallVerdict, HearingLine, HearingTurn, StopHeard, VoiceState,
};
use serde_json::json;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `pai-mind` with no model, and `more` options, once its judge reads the bus.
fn judge(bus: &Bus, root: &Path, more: &[&str]) -> Running {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let listen = door.local_addr().unwrap().to_string();
    drop(door);
    let mut running = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-mind"))
            .args(["--bus-root", root.to_str().unwrap(), "--listen", &listen])
            .args(more)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let up_by = Instant::now() + Duration::from_secs(10);
    // The last topic the judge subscribes to, by its name: the mind reads the lines too.
    let judges = || {
        let lines = bus.subscribers(HearingLine::TOPIC).unwrap();
        lines
            .iter()
            .any(|one| one.socket.starts_with(&format!("{SUBSCRIBER}.")))
    };
    while !judges() {
        assert!(running.0.try_wait().unwrap().is_none(), "pai-mind ended");
        assert!(Instant::now() < up_by, "the judge never listened");
        sleep(Duration::from_millis(10));
    }
    running
}

fn verdict(verdicts: &mut Subscriber, within: Duration) -> Option<CallVerdict> {
    let message = verdicts.recv(within).unwrap()?;
    Some(message.parse().unwrap())
}

/// A stop and a pause the model hears while the lamp speaks, before any line
/// has begun: said within 100 ms, as their kind.
#[test]
fn the_program_says_a_stop_and_a_pause_as_soon_as_they_are_heard() {
    let root = std::path::PathBuf::from(format!("/tmp/pjudge-{}-stop", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
    let mut voice = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let mut stops = bus
        .publisher_declared(StopHeard::TOPIC, &StopHeard::declaration(), "stop")
        .unwrap();
    let _running = judge(&bus, &root, &[]);
    let mut state = |state: &str| {
        voice
            .publish_json(monotonic_us(), &json!({"state": state}))
            .unwrap();
        sleep(Duration::from_millis(100));
    };
    // A hearing that doesn't say its word is a pause until the words tell.
    for (heard, kind) in [
        (
            json!({"score": 0.97, "ago_ms": 0, "word": "pause"}),
            CallKind::Pause,
        ),
        (
            json!({"score": 0.97, "ago_ms": 0, "word": "stop"}),
            CallKind::Stop,
        ),
        (json!({"score": 0.97, "ago_ms": 0}), CallKind::Pause),
    ] {
        state("listening");
        state("speaking");
        let asked = Instant::now();
        stops.publish_json(monotonic_us(), &heard).unwrap();
        let verdict = verdict(&mut verdicts, Duration::from_secs(5)).expect("a verdict");
        let took = asked.elapsed();
        println!("{kind:?} said {took:?} after it was heard");
        assert_eq!(verdict.kind, Some(kind));
        assert!(!verdict.called.open, "{verdict:?}");
        // The lamp has 1 s for the whole stop; a loaded computer took 240 ms for this part.
        assert!(took < Duration::from_millis(500), "{took:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// A stop heard beside a silent lamp whose joints turn: with a move that plays it is a stop, and
/// with nothing but its breath it is somebody's talk (contract 0.128).
#[test]
fn the_program_takes_a_stop_over_a_move_and_none_over_a_breath() {
    let root = std::path::PathBuf::from(format!("/tmp/pjudge-{}-breath", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
    let mut postures = bus
        .publisher_declared(BodyPosture::TOPIC, &BodyPosture::declaration(), "posture")
        .unwrap();
    let mut body = bus
        .publisher_declared(BodyNow::TOPIC, &BodyNow::declaration(), "body")
        .unwrap();
    let mut stops = bus
        .publisher_declared(StopHeard::TOPIC, &StopHeard::declaration(), "stop")
        .unwrap();
    let _running = judge(&bus, &root, &[]);
    let posture = json!({
        "stand": "standing", "share": 100, "aim": {"yaw_rad": 0.0, "pitch_rad": 0.0},
        "moving": true, "at_us": 1, "since_us": 1, "asked": null, "by_hand": false,
    });
    for (ask, taken) in [(None, false), (Some("m-1"), true)] {
        postures.publish_json(monotonic_us(), &posture).unwrap();
        let now = json!({"ask": ask, "reflex": null, "other": false, "since_us": 1});
        body.publish_json(monotonic_us(), &now).unwrap();
        sleep(Duration::from_millis(100));
        let heard = json!({"score": 0.97, "ago_ms": 0, "word": "stop"});
        stops.publish_json(monotonic_us(), &heard).unwrap();
        let within = Duration::from_millis(if taken { 5_000 } else { 500 });
        let kind = verdict(&mut verdicts, within).and_then(|verdict| verdict.kind);
        assert_eq!(kind, taken.then_some(CallKind::Stop), "{ask:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// What the voice waits for before it asks a model anything (contract 0.114):
/// a line's words in, its settled verdict out, after the stop they said.
#[test]
fn the_program_settles_a_line_as_soon_as_its_words_are_in() {
    let root = std::path::PathBuf::from(format!("/tmp/pjudge-{}-settled", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
    let mut voice = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let mut turns = bus
        .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")
        .unwrap();
    let mut lines = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    let _running = judge(&bus, &root, &[]);
    voice
        .publish_json(monotonic_us(), &json!({"state": "speaking"}))
        .unwrap();
    sleep(Duration::from_millis(100));
    for (line, words, kind) in [
        ("l-1", "Stop the timer.", None),
        ("l-2", "Stop.", Some(CallKind::Stop)),
    ] {
        let start_us = monotonic_us();
        let turn = json!({"line": line, "state": "speaking", "since_us": start_us});
        turns.publish_json(start_us, &turn).unwrap();
        let over = json!({"line": line, "final": true, "called": {"open": false, "why": null},
            "who": null, "start_us": start_us, "words": words});
        let asked = Instant::now();
        lines.publish_json(monotonic_us(), &over).unwrap();
        let mut told = verdict(&mut verdicts, Duration::from_secs(20)).expect("a verdict");
        assert_eq!((told.kind, told.settled), (kind, false), "said first");
        // One nobody could be asked about is said early once more, not called, before it is settled.
        while !told.settled {
            assert_eq!(told.kind, kind, "{told:?}");
            told = verdict(&mut verdicts, Duration::from_secs(20)).expect("a verdict");
        }
        let took = asked.elapsed();
        println!("{line} settled {took:?} after its words");
        assert_eq!((told.kind, told.settled), (kind, true), "{told:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// With the chat door's port taken it has no door, and still judges a stop and takes the lines that
/// are the lamp's: on a lamp nobody uses the door.
#[test]
fn with_its_port_taken_it_still_judges_a_stop() {
    let root = std::path::PathBuf::from(format!("/tmp/pjudge-{}-port", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
    let mut voice = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let mut stops = bus
        .publisher_declared(StopHeard::TOPIC, &StopHeard::declaration(), "stop")
        .unwrap();
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().to_string();
    let mut running = judge(&bus, &root, &["--listen", &port]);
    // Up whole: this one starts after the door is tried.
    let up_by = Instant::now() + Duration::from_secs(10);
    let answers = || {
        let readers = bus.subscribers(CallVerdict::TOPIC).unwrap();
        readers
            .iter()
            .any(|one| one.socket.starts_with("mind_answers."))
    };
    while !answers() {
        let ended = running.0.try_wait().unwrap();
        assert!(ended.is_none(), "pai-mind ended: {ended:?}");
        assert!(Instant::now() < up_by, "it never read the verdicts");
        sleep(Duration::from_millis(10));
    }
    voice
        .publish_json(monotonic_us(), &json!({"state": "speaking"}))
        .unwrap();
    sleep(Duration::from_millis(100));
    let heard = json!({"score": 0.97, "ago_ms": 0, "word": "stop"});
    stops.publish_json(monotonic_us(), &heard).unwrap();
    let said = verdict(&mut verdicts, Duration::from_secs(5)).expect("a verdict");
    assert_eq!(said.kind, Some(CallKind::Stop), "{said:?}");
    assert!(running.0.try_wait().unwrap().is_none(), "pai-mind ended");
    let _ = std::fs::remove_dir_all(&root);
}

/// A lamp whose model has no settings and no key (blank credentials, as its unit gives them) can't
/// answer, and still stops when it is told to; and asked to end, it ends by itself.
#[test]
fn with_no_key_it_still_judges_a_stop_and_ends_when_asked() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::path::PathBuf::from(format!("/tmp/pjudge-{}-nokey", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let blank = root.with_extension("blank");
    std::fs::write(&blank, "\n").unwrap();
    std::fs::set_permissions(&blank, std::fs::Permissions::from_mode(0o600)).unwrap();
    let blank = blank.to_str().unwrap();
    let mut verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
    let mut voice = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let mut stops = bus
        .publisher_declared(StopHeard::TOPIC, &StopHeard::declaration(), "stop")
        .unwrap();
    let mut running = judge(
        &bus,
        &root,
        &["--second-config", blank, "--key-file", blank],
    );
    voice
        .publish_json(monotonic_us(), &json!({"state": "speaking"}))
        .unwrap();
    sleep(Duration::from_millis(100));
    let heard = json!({"score": 0.97, "ago_ms": 0, "word": "stop"});
    stops.publish_json(monotonic_us(), &heard).unwrap();
    let said = verdict(&mut verdicts, Duration::from_secs(5)).expect("a verdict");
    assert_eq!(said.kind, Some(CallKind::Stop), "{said:?}");

    let asked = Command::new("kill")
        .args(["-TERM", &running.0.id().to_string()])
        .status()
        .unwrap();
    assert!(asked.success(), "kill -TERM: {asked}");
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = running.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "still running 10 s after TERM");
        sleep(Duration::from_millis(20));
    };
    assert!(status.success(), "{status}");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_file(blank);
}
