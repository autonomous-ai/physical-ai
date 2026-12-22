//! pai-learn as the lamp runs it: its names on the bus, and the program
//! itself started on a bus of its own, fed a heard line and an act's
//! outcome as pai-voice and pai-world say them, and stopped as systemd
//! stops it.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{
    Actor, Called, CalledWhy, Diagnostic, HearingLine, LearnLessons, LearnNote, MemoryForgot,
    NoteWhat, RobotOutcome, StepAnswers, StepCause, ThoughtStep, Went, WorldEvent,
};
use std::io::Read;
use std::path::Path;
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
        if let Err(error) =
            bus.publisher_declared(LearnLessons::TOPIC, &LearnLessons::declaration(), name)
        {
            panic!("the bus refuses publisher {name:?} on learn/lessons: {error}");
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
        if let Err(error) = bus.subscribe_typed(ThoughtStep::TOPIC, name, ThoughtStep::TYPE) {
            panic!("the bus refuses subscriber {name:?} on thought/step: {error}");
        }
        if let Err(error) = bus.subscribe_typed(MemoryForgot::TOPIC, name, MemoryForgot::TYPE) {
            panic!("the bus refuses subscriber {name:?} on memory/forgot: {error}");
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
/// `cut_in` for it on `learn/notes` under its name; on Linux a step said by
/// anyone but `pai-thought.service` (this test) is no lesson on
/// `learn/lessons`, and off Linux, where no sender is named, it is one until
/// a forget;
/// it reports on `diagnostics`, and on SIGTERM says that it stops on purpose and exits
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
    let mut lessons = bus
        .subscribe_typed(LearnLessons::TOPIC, "test", LearnLessons::TYPE)
        .unwrap();
    let mut steps = bus
        .publisher_declared(ThoughtStep::TOPIC, &ThoughtStep::declaration(), "thought")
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

    // A step as pai-thought says one, but from this test. On Linux the
    // kernel names no `pai-thought.service`, so it is no lesson; off Linux
    // no sender is named and steps are read typed, so it is one. The
    // lessons are said all the same, from its start.
    steps
        .publish_json(
            monotonic_us(),
            &ThoughtStep {
                id: "step-9".into(),
                at_us: monotonic_us(),
                cause: StepCause::Clock,
                cause_id: None,
                answers: StepAnswers {
                    learning: "Cut in on: keep answers short.".into(),
                    ..Default::default()
                },
                actions: Vec::new(),
            },
        )
        .unwrap();
    let kept = lessons_for(&mut lessons, Duration::from_secs(2), |_| false);
    assert!(!kept.is_empty(), "no learn/lessons from its start");
    #[cfg(target_os = "linux")]
    assert!(
        kept.iter()
            .all(|said| said.seq == 0 && said.lessons.is_empty()),
        "a step from another writer made a lesson: {kept:?}"
    );
    #[cfg(not(target_os = "linux"))]
    {
        let learned = kept.last().unwrap();
        assert_eq!(learned.seq, 1, "{kept:?}");
        assert_eq!(learned.lessons.len(), 1, "{kept:?}");
        assert_eq!(learned.lessons[0].learned, "Cut in on: keep answers short.");
        // The act before the step was the cut answer.
        assert_eq!(learned.lessons[0].after.as_deref(), Some("ask-1"));
        // A forget: every lesson goes, said at once.
        let mut forgot = bus
            .publisher_declared(MemoryForgot::TOPIC, &MemoryForgot::declaration(), "memory")
            .unwrap();
        let asked = Instant::now();
        forgot
            .publish_json(monotonic_us(), &MemoryForgot { person: None })
            .unwrap();
        let after = lessons_for(&mut lessons, Duration::from_secs(5), |said| said.seq == 2);
        assert!(
            after
                .last()
                .is_some_and(|said| said.seq == 2 && said.lessons.is_empty()),
            "a forget left the lessons: {after:?}"
        );
        assert!(
            asked.elapsed() < Duration::from_secs(1),
            "said with none only after {:?}, not at once",
            asked.elapsed()
        );
    }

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

/// What pai-learn says on `learn/lessons` for `long`, or until one is
/// `enough`, each under its name.
fn lessons_for(
    lessons: &mut pai_bus::Subscriber,
    long: Duration,
    enough: impl Fn(&LearnLessons) -> bool,
) -> Vec<LearnLessons> {
    let until = Instant::now() + long;
    let mut kept = Vec::new();
    while Instant::now() < until {
        if let Some(message) = lessons.recv(Duration::from_millis(50)).unwrap() {
            assert_eq!(message.header.source, pai_learn::PUBLISHER);
            let said = message.parse::<LearnLessons>().unwrap();
            let done = enough(&said);
            kept.push(said);
            if done {
                break;
            }
        }
    }
    kept
}

/// Starts pai-learn on the bus at `bus_root`, on the clock in `clock` under
/// `boot`.
fn on_a_clock(bus_root: &Path, clock: &Path, boot: &str) -> Running {
    Running(
        Command::new(env!("CARGO_BIN_EXE_pai-learn"))
            .env_clear()
            .arg("--bus-root")
            .arg(bus_root)
            .arg("--clock-file")
            .arg(clock)
            .args(["--boot-id", boot])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    )
}

/// As the virtual lamp's scene runs it (`pai-sim scene-clock`): its notes
/// and its reports are stamped as the scene's, and the watch runs by the
/// scene's seconds. An outcome from a part still on the host's clock is
/// dated when it is read, so the line the person answers it with still finds
/// it; a line timed on the host's clock is passed over.
#[test]
fn on_a_scenes_clock_its_notes_are_the_scenes_and_a_host_outcome_is_dated_there() {
    const BOOT: &str = "pai-sim-scene";
    const AT_US: u64 = 5_000_000_000;
    let root = root("lsc");
    let bus_root = root.path().join("bus");
    let clock = root.path().join("scene-clock");
    let tick = |at_us: u64| {
        let next = root.path().join("next");
        std::fs::write(&next, format!("{at_us} 1766000000000\n")).unwrap();
        std::fs::rename(&next, &clock).unwrap();
    };
    tick(AT_US);
    let file = clock.clone();
    let now = move || -> u64 {
        let text = std::fs::read_to_string(&file).unwrap();
        text.split_whitespace().next().unwrap().parse().unwrap()
    };
    let scene = Bus::new(&bus_root)
        .unwrap()
        .clocks(|| 1_766_000_000_000, now.clone())
        .boot_id(Some(BOOT));
    let host = Bus::new(&bus_root).unwrap();
    let mut said = scene
        .subscribe_typed(LearnNote::TOPIC, "test", LearnNote::TYPE)
        .unwrap();
    let mut reports = scene
        .subscribe_typed(Diagnostic::TOPIC, "test", Diagnostic::TYPE)
        .unwrap();
    let mut lines = scene
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "world")
        .unwrap();
    lines.stamp_monotonic_clock();
    let mut host_lines = host
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "other")
        .unwrap();
    let mut outcomes = host
        .publisher_declared(RobotOutcome::TOPIC, &RobotOutcome::declaration(), "actions")
        .unwrap();
    let mut learn = on_a_clock(&bus_root, &clock, BOOT);

    // One scene second at a time, and no further until pai-learn has reported
    // in it, so a slow machine never runs the watch out: until it reports
    // `name` at `value` or more. Its reports are on the scene's clock.
    let mut until = |name: &str, value: u64, learn: &mut Running| {
        for _ in 0..3 {
            let deadline = Instant::now() + Duration::from_secs(20);
            let report: Diagnostic = loop {
                if let Some(message) = reports.recv(Duration::from_millis(50)).unwrap() {
                    assert_eq!(message.header.source, pai_learn::PUBLISHER);
                    assert_eq!(message.header.clock.as_deref(), Some(BOOT));
                    break message.parse().unwrap();
                }
                if let Some(status) = learn.0.try_wait().unwrap() {
                    panic!("pai-learn ended, {status}: {}", learn.stderr());
                }
                assert!(Instant::now() < deadline, "no report in 20 s");
            };
            let got = report.values.iter().find(|fact| fact.key == name);
            if got.is_some_and(|fact| fact.value.parse::<u64>().unwrap() >= value) {
                return;
            }
            tick(now() + 1_000_000);
        }
        panic!("{name} never {value}");
    };
    let line = |id: &str, start_us: u64| HearingLine {
        line: id.into(),
        r#final: true,
        called: Called {
            open: true,
            why: Some(CalledWhy::Window),
        },
        who: None,
        start_us,
    };
    until("received", 0, &mut learn);

    // A failed act told by a part on the host's clock, and a line timed on
    // it, which no act on the scene can be set against.
    let began = now();
    let host_us = monotonic_us();
    for ask in ["ask-1", "ask-2"] {
        outcomes
            .publish_json(
                host_us,
                &RobotOutcome {
                    ask: ask.into(),
                    cause: Some("line-1".into()),
                    who: Actor::Actions,
                    what: "set_timer".into(),
                    // The second went well, so no line answers it.
                    outcome: if ask == "ask-1" {
                        Went::Failed
                    } else {
                        Went::Did
                    },
                    why: (ask == "ask-1").then(|| "busy".into()),
                    by: None,
                    at_us: host_us,
                    took_ms: 40,
                },
            )
            .unwrap();
    }
    host_lines
        .publish_json(host_us, &line("line-host", host_us + 1_000_000))
        .unwrap();
    tick(now() + 1_000_000);
    until("watching", 2, &mut learn);
    tick(now() + 1_000_000);
    until("other_clock", 1, &mut learn);
    assert!(said.recv(Duration::from_millis(100)).unwrap().is_none());

    // The person asks again, on the scene.
    tick(now() + 1_000_000);
    let again = now();
    lines.publish_json(again, &line("line-2", again)).unwrap();
    let mut notes = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    while notes.len() < 2 {
        if let Some(message) = said.recv(Duration::from_millis(20)).unwrap() {
            assert_eq!(message.header.clock.as_deref(), Some(BOOT));
            assert!((AT_US..=now()).contains(&message.header.at_us));
            notes.push(message.parse::<LearnNote>().unwrap());
            continue;
        }
        assert!(Instant::now() < deadline, "{notes:?}: {}", learn.stderr());
        tick(now() + 200_000);
    }
    assert_eq!(
        (notes[0].after.as_str(), notes[0].what),
        ("ask-1", NoteWhat::Repeated)
    );
    let within = u64::from(notes[0].within_ms) * 1_000;
    assert!((1_000_000..=again - began).contains(&within), "{notes:?}");
    // The other ran its ten seconds of the scene out, not the host's.
    assert_eq!(
        (notes[1].after.as_str(), notes[1].what),
        ("ask-2", NoteWhat::WentOn)
    );
    assert!(now() - began >= pai_learn::WATCH_US);
}

#[test]
fn a_clock_file_without_its_boot_id_or_that_is_no_clock_is_refused() {
    let root = root("lcr");
    let none = root.path().join("none");
    let started = |more: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_pai-learn"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path().join("bus"))
            .arg("--clock-file")
            .arg(&none)
            .args(more)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .code()
    };
    assert_eq!(started(&[]), Some(2));
    assert_eq!(started(&["--boot-id", "pai-sim-scene"]), Some(1));
}
