//! pai-learn as the lamp runs it: its names on the bus, and the program
//! itself started on a bus of its own, fed a heard line and an act's
//! outcome as pai-voice and pai-world say them, and stopped as systemd
//! stops it.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{
    Actor, Called, CalledWhy, Diagnostic, HearingLine, LearnNote, NoteWhat, RobotOutcome, Went,
    WorldEvent,
};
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

/// Every name pai-learn takes on the bus is one the bus takes, checked by a
/// real publisher and subscriber, so the rule is never copied here.
#[test]
fn every_name_pai_learn_takes_on_the_bus_is_one_the_bus_takes() {
    let root = root("lbn");
    let bus = Bus::new(root.path()).unwrap();
    for name in pai_learn::PUBLISHERS {
        if let Err(error) =
            bus.publisher_declared(LearnNote::TOPIC, &LearnNote::declaration(), name)
        {
            panic!("the bus refuses publisher {name:?}: {error}");
        }
    }
    for name in pai_learn::SUBSCRIBERS {
        for (topic, type_name) in [
            (RobotOutcome::TOPIC, RobotOutcome::TYPE),
            (HearingLine::TOPIC, HearingLine::TYPE),
            (WorldEvent::TOPIC, WorldEvent::TYPE),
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

/// The program's own entry, against a bus of its own: a person speaks to
/// the lamp while its answer plays, the answer is cut, and pai-learn says
/// `cut_in` for it on `learn/notes` under its name, reports on
/// `diagnostics`, and on SIGTERM says that it stops on purpose and exits
/// with success.
#[test]
fn it_notes_a_cut_in_answer_and_stops_cleanly() {
    let root = root("lrn");
    let bus = Bus::new(root.path()).unwrap();
    let mut said = bus
        .subscribe_typed(LearnNote::TOPIC, "test", LearnNote::TYPE)
        .unwrap();
    let mut reports = bus
        .subscribe_typed(Diagnostic::TOPIC, "test", Diagnostic::TYPE)
        .unwrap();
    let mut lines = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    let mut outcomes = bus
        .publisher_declared(RobotOutcome::TOPIC, &RobotOutcome::declaration(), "voice")
        .unwrap();
    let mut learn = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-learn"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );

    // Its subscriptions are made when it has started: wait for its first
    // report, then speak.
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(message) = reports.recv(Duration::from_millis(50)).unwrap()
            && message.header.source == pai_learn::PUBLISHER
        {
            break;
        }
        if let Some(status) = learn.0.try_wait().unwrap() {
            panic!("pai-learn ended at its start, {status}: {}", learn.stderr());
        }
        assert!(
            Instant::now() < deadline,
            "no report from pai-learn in 20 s"
        );
    }
    let now = monotonic_us();
    lines
        .publish_json(
            now,
            &HearingLine {
                line: "line-2".into(),
                r#final: true,
                called: Called {
                    open: true,
                    why: Some(CalledWhy::Window),
                },
                who: None,
                start_us: now - 1_000_000,
            },
        )
        .unwrap();
    outcomes
        .publish_json(
            now,
            &RobotOutcome {
                ask: "ask-1".into(),
                cause: Some("line-1".into()),
                who: Actor::Voice,
                what: "say".into(),
                outcome: Went::Cut,
                why: Some("barge_in".into()),
                by: Some("voice".into()),
                at_us: now,
                took_ms: 3_000,
            },
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let note = loop {
        if let Some(message) = said.recv(Duration::from_millis(50)).unwrap() {
            break message;
        }
        assert!(Instant::now() < deadline, "no learn/notes in 10 s");
    };
    assert_eq!(note.header.source, pai_learn::PUBLISHER);
    let note: LearnNote = note.parse().unwrap();
    assert_eq!(
        note,
        LearnNote {
            after: "ask-1".into(),
            what: NoteWhat::CutIn,
            within_ms: 2_000,
        }
    );

    let sent = Command::new("kill")
        .args(["-TERM", &learn.0.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success(), "kill -TERM: {sent}");
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = learn.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "still running 10 s after TERM");
        thread::sleep(Duration::from_millis(20));
    };
    let stderr = learn.stderr();
    assert!(status.success(), "{status}: {stderr}");
    assert!(stderr.contains("stopped on purpose"), "{stderr}");

    let mut reported = Vec::new();
    while let Some(message) = reports.recv(Duration::from_millis(200)).unwrap() {
        if message.header.source == pai_learn::PUBLISHER {
            reported.push(message.parse::<Diagnostic>().unwrap());
        }
    }
    assert!(
        reported.last().is_some_and(Diagnostic::is_stopping),
        "{reported:?}"
    );
}
