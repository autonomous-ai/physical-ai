//! `pai-call` itself, on a bus: a line with no name is called once the
//! stream says it is for the lamp; one it doesn't is not. Off Linux only: there the program takes
//! `thought/listening` from `pai-thought`'s own unit, which no test is.
#![cfg(not(target_os = "linux"))]
use pai_bus::{Bus, Subscriber, monotonic_us};
use pai_msgs::{
    BodyNow, BodyPosture, CallKind, CallVerdict, CalledWhy, HearingLine, HearingTurn, RobotOutcome,
    SaidLine, StopHeard, ThoughtListening, VoiceState,
};
use serde_json::json;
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

fn verdict(verdicts: &mut Subscriber, within: Duration) -> Option<CallVerdict> {
    let message = verdicts.recv(within).unwrap()?;
    Some(message.parse().unwrap())
}

/// Says a 0.6 s line, then whether the stream takes it as for the lamp.
/// The verdict, and how long after that it came.
fn said(for_me: bool) -> (CallVerdict, Duration) {
    let root = std::path::PathBuf::from(format!("/tmp/pcall-{}-{for_me}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
    let mut turns = bus
        .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")
        .unwrap();
    let mut steps = bus
        .publisher_declared(
            ThoughtListening::TOPIC,
            &ThoughtListening::declaration(),
            "thought",
        )
        .unwrap();
    let _running = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-call"))
            .args(["--bus-root", root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let up_by = Instant::now() + Duration::from_secs(10);
    // The last topic it subscribes to.
    while bus.subscribers(ThoughtListening::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "pai-call never listened");
        sleep(Duration::from_millis(10));
    }
    let start_us = monotonic_us();
    let mut turn = |state: &str, since_us: u64| {
        let turn = json!({"line": "l-1", "state": state, "since_us": since_us});
        turns.publish_json(monotonic_us(), &turn).unwrap();
    };
    for _ in 0..6 {
        turn("speaking", start_us);
        sleep(Duration::from_millis(100));
    }
    turn("ended", monotonic_us());
    sleep(Duration::from_millis(100));
    let heard = json!({"step": "s-1", "line": "l-1", "for_me": for_me, "at_us": monotonic_us()});
    let asked = Instant::now();
    steps.publish_json(monotonic_us(), &heard).unwrap();
    let verdict = verdict(&mut verdicts, Duration::from_secs(20)).expect("a verdict");
    let took = asked.elapsed();
    let _ = std::fs::remove_dir_all(&root);
    (verdict, took)
}

#[test]
fn the_program_calls_a_line_the_stream_says_is_for_the_lamp_and_no_other() {
    let (for_me, took) = said(true);
    assert_eq!(for_me.line, "l-1");
    assert_eq!(for_me.called.why, Some(CalledWhy::ForMe));
    // A step's talk waits 150 ms for it.
    assert!(took < Duration::from_millis(150), "{took:?}");
    let (other, _) = said(false);
    assert!(!other.called.open, "{other:?}");
}

/// A stop and a pause the model hears while the lamp speaks, before any line
/// has begun: said within 100 ms, as their kind.
#[test]
fn the_program_says_a_stop_and_a_pause_as_soon_as_they_are_heard() {
    let root = std::path::PathBuf::from(format!("/tmp/pcall-{}-stop", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
    let mut voice = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let mut stops = bus
        .publisher_declared(StopHeard::TOPIC, &StopHeard::declaration(), "stop")
        .unwrap();
    let _running = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-call"))
            .args(["--bus-root", root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let up_by = Instant::now() + Duration::from_secs(10);
    while bus.subscribers(ThoughtListening::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "pai-call never listened");
        sleep(Duration::from_millis(10));
    }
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

/// "Go on" to a story the voice has just cut for it (a lamp, 25 Dec): the voice's own time of its
/// words' end, 5.5 ms before the line, calls it as it begins. Nothing on `robot/outcome` yet.
#[test]
fn the_program_calls_a_line_its_words_were_just_cut_for() {
    let root = std::path::PathBuf::from(format!("/tmp/pcall-{}-go-on", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
    let mut voice = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let mut turns = bus
        .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")
        .unwrap();
    let _running = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-call"))
            .args(["--bus-root", root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let up_by = Instant::now() + Duration::from_secs(10);
    while bus.subscribers(ThoughtListening::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "pai-call never listened");
        sleep(Duration::from_millis(10));
    }
    voice
        .publish_json(monotonic_us(), &json!({"state": "speaking"}))
        .unwrap();
    sleep(Duration::from_millis(200));
    // Read a while after it was said, as the line's start is.
    let cut_us = monotonic_us();
    sleep(Duration::from_millis(100));
    voice
        .publish_json(cut_us, &json!({"state": "listening"}))
        .unwrap();
    let turn = json!({"line": "l-10", "state": "speaking", "since_us": cut_us + 5_500});
    turns.publish_json(monotonic_us(), &turn).unwrap();
    let verdict = verdict(&mut verdicts, Duration::from_secs(5)).expect("a verdict");
    assert_eq!(verdict.line, "l-10");
    assert_eq!(verdict.called.why, Some(CalledWhy::Window));
    let _ = std::fs::remove_dir_all(&root);
}

/// An answer to a hello the lamp said by itself: `voice/state` never says "speaking" for it, so where it
/// ended is its outcome's to tell.
#[test]
fn the_program_calls_an_answer_to_a_hello_the_state_never_showed() {
    let root = std::path::PathBuf::from(format!("/tmp/pcall-{}-hello", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
    let mut lines = bus
        .publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice")
        .unwrap();
    let mut outcomes = bus
        .publisher_declared(RobotOutcome::TOPIC, &RobotOutcome::declaration(), "voice")
        .unwrap();
    let mut turns = bus
        .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")
        .unwrap();
    let _running = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-call"))
            .args(["--bus-root", root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let up_by = Instant::now() + Duration::from_secs(10);
    while bus.subscribers(ThoughtListening::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "pai-call never listened");
        sleep(Duration::from_millis(10));
    }
    let line = json!({"text": "Good morning.", "by": "lamp", "source": "exact", "ask": "hello-1"});
    lines.publish_json(monotonic_us(), &line).unwrap();
    sleep(Duration::from_millis(200));
    let ended_us = monotonic_us();
    let outcome = json!({"ask": "hello-1", "who": "voice", "what": "say", "outcome": "did", "at_us": ended_us, "took_ms": 200});
    outcomes.publish_json(ended_us, &outcome).unwrap();
    sleep(Duration::from_millis(200));
    let turn = json!({"line": "l-2", "state": "speaking", "since_us": ended_us + 100_000});
    turns.publish_json(monotonic_us(), &turn).unwrap();
    let verdict = verdict(&mut verdicts, Duration::from_secs(5)).expect("a verdict");
    assert_eq!(verdict.line, "l-2");
    assert_eq!(verdict.called.why, Some(CalledWhy::Window));
    let _ = std::fs::remove_dir_all(&root);
}

/// A stop heard beside a silent lamp whose joints turn: with a move that plays it is a stop, and
/// with nothing but its breath it is somebody's talk (contract 0.128).
#[test]
fn the_program_takes_a_stop_over_a_move_and_none_over_a_breath() {
    let root = std::path::PathBuf::from(format!("/tmp/pcall-{}-breath", std::process::id()));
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
    let _running = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-call"))
            .args(["--bus-root", root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let up_by = Instant::now() + Duration::from_secs(10);
    while bus.subscribers(ThoughtListening::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "pai-call never listened");
        sleep(Duration::from_millis(10));
    }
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
    let root = std::path::PathBuf::from(format!("/tmp/pcall-{}-settled", std::process::id()));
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
    let _running = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-call"))
            .args(["--bus-root", root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let up_by = Instant::now() + Duration::from_secs(10);
    while bus.subscribers(ThoughtListening::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "pai-call never listened");
        sleep(Duration::from_millis(10));
    }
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
        let first = verdict(&mut verdicts, Duration::from_secs(20)).expect("a verdict");
        assert!(first.called.open && !first.settled, "{first:?}");
        let over = json!({"line": line, "final": true, "called": {"open": false, "why": null},
            "who": null, "start_us": start_us, "words": words});
        let asked = Instant::now();
        lines.publish_json(monotonic_us(), &over).unwrap();
        let mut told = verdict(&mut verdicts, Duration::from_secs(20)).expect("a verdict");
        if kind.is_some() {
            assert_eq!((told.kind, told.settled), (kind, false), "said first");
            told = verdict(&mut verdicts, Duration::from_secs(20)).expect("a verdict");
        }
        let took = asked.elapsed();
        println!("{line} settled {took:?} after its words");
        assert_eq!((told.kind, told.settled), (kind, true), "{told:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
