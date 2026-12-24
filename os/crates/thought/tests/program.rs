//! pai-thought as the lamp runs it: the program started on a bus of its own, its model the
//! scripted stand-in on loopback, reached through a settings file as the voice's `second.json`
//! gives it. It steps on the clock once it has a picture, steps at once on the world's call, says
//! each step in the journal, and stops on SIGTERM.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{
    ActRequest, CallVerdict, Called, CalledWhy, GateAskStopRequest, HearingLine, LineBy,
    LineSource, MemoryForgot, MemoryForgotOne, MemoryPages, MoodState, PageCounts, SaidLine,
    StepCause as Cause, ThoughtListening, ThoughtStep, WorldEvent, WorldEventKind, WorldState,
};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const RECORD: &str = "seeing: a man at the desk\nlistening: nothing\npeople: one\nmood: calm\n\
awareness: he is busy\nthought: let him work\nhabits: none\naction selection: a glance\n\
learning: none yet\nactions:\n- body: glance {\"at\": \"face\"}\n";

/// A bus of its own under a short path in `/tmp`: a subscriber's socket path must fit a Unix
/// socket address.
fn root(prefix: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in("/tmp")
        .unwrap()
}

fn private(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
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

fn next_step(steps: &mut pai_bus::Subscriber, program: &mut Running) -> ThoughtStep {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(message) = steps.recv(Duration::from_millis(50)).unwrap() {
            assert_eq!(message.header.source, "thought");
            return message.parse().unwrap();
        }
        if let Some(status) = program.0.try_wait().unwrap() {
            panic!("pai-thought ended, {status}: {}", program.stderr());
        }
        if Instant::now() >= deadline {
            let _ = program.0.kill();
            panic!("no thought/step in 20 s: {}", program.stderr());
        }
    }
}

#[test]
fn it_steps_on_the_clock_and_at_once_on_the_worlds_call() {
    let root = root("thp");
    let bus = Bus::new(root.path()).unwrap();
    let files = tempfile::tempdir().unwrap();
    // The start's own chat takes the first turn and the first step the next; the second step
    // hears a line said to the lamp, and answers it.
    let for_me = RECORD.replace("listening: nothing", "listening: for me: he asks the time")
        + "- talk: tell him the time\n";
    let script = pai_model_standin::Script::parse(
        &serde_json::json!({
            "turns": [
                {"first_ms": 10, "every_ms": 1, "say": RECORD},
                {"first_ms": 10, "every_ms": 1, "say": RECORD},
                {"again": true, "first_ms": 10, "every_ms": 1, "say": for_me},
            ]
        })
        .to_string(),
    )
    .unwrap();
    let standin = pai_model_standin::Standin::start(script).unwrap();
    let key = files.path().join("key");
    private(&key, standin.token());
    let settings = files.path().join("second.json");
    private(
        &settings,
        &serde_json::json!({
            "llm_base_url": standin.base_url(),
            "llm_model": "the-voices-own",
            "llm_credential_file": key,
        })
        .to_string(),
    );
    // The owner's door: the stream's model with no base, so it asks the settings' own, the
    // stand-in's (the robot's line would send it to the relay's Qwen route).
    let models = files.path().join("models");
    private(&models, "pai-thought qwen/qwen4-35b-a3b\n");
    let mut steps = bus
        .subscribe_typed(ThoughtStep::TOPIC, "test", ThoughtStep::TYPE)
        .unwrap();
    let mut listening = bus
        .subscribe_typed(ThoughtListening::TOPIC, "test", ThoughtListening::TYPE)
        .unwrap();
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    let mut lines = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    let mut events = bus
        .publisher_declared(
            WorldEvent::TOPIC,
            &WorldEvent::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    // The world's event for a line: a call, its ref the line.
    let mut call = |line: &str| {
        let event = WorldEvent {
            kind: WorldEventKind::Called,
            at_us: monotonic_us(),
            r#ref: Some(line.into()),
            since_us: None,
        };
        events.publish_json(event.at_us, &event).unwrap();
    };
    // pai-world's picture, said again and again as it says it: a kept state that runs out.
    let picture = serde_json::json!({
        "people_in_view": 1, "muted": false, "quiet_hours": false, "privacy": "open"
    });
    world.publish_json(monotonic_us(), &picture).unwrap();
    let stop_world = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saying = {
        let stop = std::sync::Arc::clone(&stop_world);
        thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(200));
                let _ = world.publish_json(monotonic_us(), &picture);
            }
        })
    };
    // What it saw earlier today, from before this start.
    let seen_dir = files.path().join("seen");
    let seen_file = seen_dir.join("seen.jsonl");
    std::fs::create_dir(&seen_dir).unwrap();
    let wall_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let earlier = serde_json::json!({"at_ms": wall_ms - 60_000, "text": "He holds a cake."});
    private(&seen_file, &format!("{earlier}\n"));
    let mut program = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-thought"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path())
            .arg("--second-config")
            .arg(&settings)
            .arg("--models")
            .arg(&models)
            .arg("--seen-dir")
            .arg(&seen_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );

    // The first step comes on the clock, once there is a picture.
    let first = next_step(&mut steps, &mut program);
    assert!(first.id.ends_with("-1"), "{}", first.id);
    assert_eq!(first.cause, Cause::Clock);
    assert_eq!(first.cause_id, None);
    assert_eq!(first.answers.thought, "let him work");
    assert_eq!(first.actions.len(), 1);

    // A line heard, then the world's call for it: a step at once, well before the clock's 5 s.
    let now = monotonic_us();
    lines
        .publish_json(
            now,
            &HearingLine {
                line: "line-7".into(),
                r#final: true,
                called: Called {
                    open: true,
                    why: Some(CalledWhy::Window),
                },
                who: None,
                face: None,
                faced: true,
                start_us: now - 1_000_000,
                words: Some("what time is it".into()),
                sound: None,
                opened: None,
                care: false,
            },
        )
        .unwrap();
    thread::sleep(Duration::from_millis(100));
    call("line-7");
    let heard_at = Instant::now();
    // Nonstop: the step under way ends, and the next is the call's.
    let mut since = Vec::new();
    let second = loop {
        let step = next_step(&mut steps, &mut program);
        since.push(step.id.clone());
        if step.cause == Cause::Change {
            break step;
        }
    };
    // The change names what caused it: the event's ref, the line's id.
    assert_eq!(second.cause_id.as_deref(), Some("line-7"));
    // Whether the line was for the lamp, on its own topic, out before the step's record. It is
    // the answer of the step that told the line: nonstop, the call's or one just before it, never
    // the first.
    let said: ThoughtListening = listening
        .recv(Duration::ZERO)
        .unwrap()
        .expect("its answer for the line")
        .parse()
        .unwrap();
    assert_eq!((said.line.as_str(), said.for_me), ("line-7", true));
    let by = said.step.expect("a step said it");
    assert!(since.contains(&by), "{by} of {since:?}");
    assert!(
        heard_at.elapsed() < Duration::from_secs(2),
        "{:?}",
        heard_at.elapsed()
    );
    // The stand-in was asked with the call in the moment, after the history.
    let asked = standin.asked();
    // The line itself says that it was said by someone turned to the lamp.
    let told = |words: &str| {
        asked.iter().any(|asked| {
            let messages = asked.body["messages"].as_array().unwrap();
            messages
                .last()
                .and_then(|last| last["content"].as_str())
                .is_some_and(|last| last.contains("line-7") && last.contains(words))
        })
    };
    assert!(told("\"said_turned_to_you\":true"));
    assert!(!told("\"faced\""));
    let body = asked
        .iter()
        .map(|asked| &asked.body)
        .find(|body| {
            let last = body["messages"].as_array().unwrap().last().unwrap()["content"]
                .as_str()
                .unwrap()
                .to_owned();
            last.contains("called (line-7)")
        })
        .expect("the call's step was asked");
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(body["model"], "qwen/qwen4-35b-a3b");
    assert!(messages.len() >= 4, "{messages:?}");
    // The line itself was told in the first step to start after it came: nonstop, that may be
    // the call's or one just before it.
    assert!(asked.iter().any(|asked| {
        let moment = asked.body["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
            .to_owned();
        moment.contains("Heard since the last moment:\n  - ")
            && moment.contains("\"line\":\"line-7\"")
            // The line's own words are in the moment (contract 0.42).
            && moment.contains("\"words\":\"what time is it\"")
    }));

    // Memory forgets the person, with a line said just before it: the next step is asked with
    // nothing from before the forget. Off Linux only: there the kernel names this test as the
    // sender, not `pai-memory.service`, so the program rightly refuses it.
    let forgets_taken = cfg!(not(target_os = "linux"));
    // One thing forgotten first (contract 0.108): what it saw goes, and the conversation with it.
    if forgets_taken {
        assert!(
            std::fs::read_to_string(&seen_file)
                .unwrap()
                .contains("cake")
        );
        bus.publisher_declared(
            MemoryForgotOne::TOPIC,
            &MemoryForgotOne::declaration(),
            "memory",
        )
        .unwrap()
        .publish_json(monotonic_us(), &MemoryForgotOne {})
        .unwrap();
        let by = Instant::now() + Duration::from_secs(5);
        while !std::fs::read_to_string(&seen_file).unwrap().is_empty() {
            assert!(
                Instant::now() < by,
                "the day's descriptions are still there"
            );
            thread::sleep(Duration::from_millis(20));
        }
        // A step asked just before the forget may still be told of: the next ones hold nothing of it.
        let by = Instant::now() + Duration::from_secs(5);
        while (standin.asked().last()).is_none_or(|asked| asked.body.to_string().contains("line-7"))
        {
            assert!(Instant::now() < by, "the conversation went on");
            next_step(&mut steps, &mut program);
        }
        // The reply to a line from before it may name what was forgotten: it isn't told. The lamp's
        // next words are.
        let mut line = bus
            .publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice")
            .unwrap();
        for (text, answers) in [
            ("I let the party go", Some("line-7".to_owned())),
            ("Look, a bird", None),
        ] {
            let said = SaidLine {
                text: text.into(),
                by: LineBy::Lamp,
                source: LineSource::Reply,
                app: None,
                request: None,
                cut: false,
                scope: None,
                ask: None,
                own: None,
                answers,
            };
            line.publish_json(monotonic_us(), &said).unwrap();
        }
        let told = |words: &str| {
            let asked = standin.asked();
            (asked.iter()).any(|asked| asked.body.to_string().contains(words))
        };
        let by = Instant::now() + Duration::from_secs(5);
        while !told("Look, a bird") {
            assert!(Instant::now() < by, "its next words were never told");
            next_step(&mut steps, &mut program);
        }
        assert!(!told("I let the party go"));
        // Memory's mark of its last forget: this day has none of its own, so it can't tell
        // whether it was down for that one. It is let go, and the mark is kept beside it.
        bus.publisher_declared(MemoryPages::TOPIC, &MemoryPages::declaration(), "memory")
            .unwrap()
            .publish_json(
                monotonic_us(),
                &MemoryPages {
                    run: "18a".into(),
                    pages: PageCounts::default(),
                    forgot: "17f".into(),
                    at_us: monotonic_us(),
                },
            )
            .unwrap();
        let by = Instant::now() + Duration::from_secs(5);
        while std::fs::read_to_string(seen_dir.join("forgot"))
            .ok()
            .as_deref()
            != Some("17f")
        {
            assert!(Instant::now() < by, "memory's mark isn't kept");
            thread::sleep(Duration::from_millis(20));
        }
    }
    let mut forgets = bus
        .publisher_declared(MemoryForgot::TOPIC, &MemoryForgot::declaration(), "memory")
        .unwrap();
    let mut say = |line: &str| {
        let now = monotonic_us();
        let said = HearingLine {
            line: line.into(),
            r#final: true,
            called: Called {
                open: true,
                why: Some(CalledWhy::Window),
            },
            who: None,
            face: None,
            faced: false,
            start_us: now - 1_000_000,
            words: Some(line.into()),
            sound: None,
            opened: None,
            care: false,
        };
        lines.publish_json(now, &said).unwrap();
    };
    for round in 0..if forgets_taken { 10 } else { 0 } {
        // At a different point of the program's 50 ms look each time.
        thread::sleep(Duration::from_millis(5 * round));
        say(&format!("before-{round}"));
        forgets
            .publish_json(monotonic_us(), &MemoryForgot { person: None })
            .unwrap();
        thread::sleep(Duration::from_millis(200));
        let after = format!("after-{round}");
        say(&after);
        thread::sleep(Duration::from_millis(100));
        call(&after);
        while next_step(&mut steps, &mut program).cause_id.as_deref() != Some(after.as_str()) {}
        // The call's step after the forget, and the history it was asked with, hold nothing
        // from before it. (The line itself may come while the forget asks memory again, and is
        // then let go as said before the forget, so the call's event is what's looked for.)
        let asked = standin.asked();
        let messages = asked
            .iter()
            .map(|asked| asked.body["messages"].clone())
            .rfind(|messages| messages.to_string().contains(&format!("called ({after})")))
            .expect("the step after the forget was asked");
        assert!(
            !messages.to_string().contains("before-"),
            "{round}: {messages}"
        );
    }
    stop_world.store(true, std::sync::atomic::Ordering::Relaxed);
    saying.join().unwrap();

    let sent = Command::new("kill")
        .args(["-TERM", &program.0.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success(), "kill -TERM: {sent}");
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = program.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "still running 10 s after TERM");
        thread::sleep(Duration::from_millis(20));
    };
    let stderr = program.stderr();
    assert!(status.success(), "{status}: {stderr}");
    assert!(
        stderr.contains("pai-thought: its model answers (HTTP 200)"),
        "{stderr}"
    );
    assert!(
        stderr.contains(&format!(
            "pai-thought: step {}: clock, 1 actions, ",
            first.id
        )),
        "{stderr}"
    );
    assert!(
        stderr.contains(&format!(
            "pai-thought: step {}: change, 1 actions, ",
            second.id
        )),
        "{stderr}"
    );
    assert!(
        !forgets_taken
            || stderr.contains("pai-thought: memory forgot: the conversation starts afresh"),
        "{stderr}"
    );
    assert!(stderr.contains("stopped on purpose"), "{stderr}");
    // No words of the moment or the answer in the journal.
    assert!(
        !stderr.contains("line-7")
            && !stderr.contains("what time is it")
            && !stderr.contains("let him work"),
        "{stderr}"
    );
}

/// Nonstop, the default: while awake, the binary steps back to back, each step as soon as the
/// last ends, with no event and no clock.
#[test]
fn nonstop_steps_back_to_back() {
    let root = root("thn");
    let bus = Bus::new(root.path()).unwrap();
    let files = tempfile::tempdir().unwrap();
    let script = pai_model_standin::Script::parse(
        &serde_json::json!({
            "turns": [{"again": true, "first_ms": 10, "every_ms": 1, "say": RECORD}]
        })
        .to_string(),
    )
    .unwrap();
    let standin = pai_model_standin::Standin::start(script).unwrap();
    let key = files.path().join("key");
    private(&key, standin.token());
    let settings = files.path().join("second.json");
    private(
        &settings,
        &serde_json::json!({
            "llm_base_url": standin.base_url(),
            "llm_model": "the-voices-own",
            "llm_credential_file": key,
        })
        .to_string(),
    );
    // The owner's door with no base, so the stream asks the stand-in, not the robot's line's relay.
    let models = files.path().join("models");
    private(&models, "pai-thought qwen/qwen4-35b-a3b\n");
    let mut steps = bus
        .subscribe_typed(ThoughtStep::TOPIC, "test", ThoughtStep::TYPE)
        .unwrap();
    let mut acts = bus
        .subscribe_typed(
            pai_msgs::ActRequest::TOPIC,
            "test_acts",
            pai_msgs::ActRequest::TYPE,
        )
        .unwrap();
    let mut outcomes = bus
        .publisher_declared(
            pai_msgs::RobotOutcome::TOPIC,
            &pai_msgs::RobotOutcome::declaration(),
            "body",
        )
        .unwrap();
    let mut notes = bus
        .publisher_declared(
            pai_msgs::LearnNote::TOPIC,
            &pai_msgs::LearnNote::declaration(),
            "learn",
        )
        .unwrap();
    let mut said = bus
        .publisher_declared(
            pai_msgs::SaidLine::TOPIC,
            &pai_msgs::SaidLine::declaration(),
            "voice",
        )
        .unwrap();
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    // Muted, with the slide unknown: thinking goes on, as the one sleep rule has it.
    let picture = serde_json::json!({"people_in_view": 1, "muted": true, "privacy": "unknown"});
    // Said again and again, as pai-world says it: a kept state that runs out.
    let stop_world = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saying = {
        let stop = std::sync::Arc::clone(&stop_world);
        thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = world.publish_json(monotonic_us(), &picture);
                thread::sleep(Duration::from_millis(200));
            }
        })
    };
    let mut program = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-thought"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path())
            .arg("--second-config")
            .arg(&settings)
            .arg("--models")
            .arg(&models)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let first = next_step(&mut steps, &mut program);
    let began = Instant::now();
    let mut last = first;
    for _ in 0..5 {
        last = next_step(&mut steps, &mut program);
    }
    stop_world.store(true, std::sync::atomic::Ordering::Relaxed);
    saying.join().unwrap();
    // Each step's one act, the record's glance, went to `pai-act` on `act/request`.
    let deadline = Instant::now() + Duration::from_secs(5);
    let act = loop {
        if let Some(message) = acts.recv(Duration::from_millis(50)).unwrap() {
            assert_eq!(message.header.source, "thought");
            break message.parse::<pai_msgs::ActRequest>().unwrap();
        }
        assert!(Instant::now() < deadline, "no act/request");
    };
    assert_eq!(act.id, format!("{}-0", act.cause.as_deref().unwrap()));
    assert_eq!(act.from, pai_msgs::ActFrom::Thought);
    assert_eq!(act.action.kind, pai_msgs::ActionKind::Body);
    assert_eq!(act.action.what, "glance");
    // A line the lamp says is told in the moments after it, with how long ago.
    let line = serde_json::json!({"text": "Oh, you're back!", "by": "lamp", "source": "reply"});
    said.publish_json(monotonic_us(), &line).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !standin.asked().iter().any(|asked| {
        asked.body["messages"]
            .to_string()
            .contains("ago, you said: \\\"Oh, you're back!\\\"")
    }) {
        assert!(Instant::now() < deadline, "the lamp's own line never told");
        thread::sleep(Duration::from_millis(50));
    }
    // What the body did is told in the moments after it.
    let did = serde_json::json!({"ask": "a-1", "cause": null, "who": "body", "what": "move.look_at_face",
        "outcome": "did", "at_us": monotonic_us(), "took_ms": 300});
    outcomes.publish_json(monotonic_us(), &did).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !standin.asked().iter().any(|asked| {
        asked.body["messages"]
            .to_string()
            .contains("ago: move.look_at_face (did)")
    }) {
        assert!(Instant::now() < deadline, "what the body did never told");
        thread::sleep(Duration::from_millis(50));
    }
    // What he did just after that look is told by the act it followed.
    let note = serde_json::json!({"after": "a-1", "what": "cut_in", "within_ms": 800});
    notes.publish_json(monotonic_us(), &note).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !standin.asked().iter().any(|asked| {
        asked.body["messages"]
            .to_string()
            .contains("ago: cut_in, 0.8 s after move.look_at_face")
    }) {
        assert!(
            Instant::now() < deadline,
            "what he did after its act never told"
        );
        thread::sleep(Duration::from_millis(50));
    }
    // Five more within a second or so: no 5 s clock between them.
    assert!(
        began.elapsed() < Duration::from_secs(3),
        "{:?}",
        began.elapsed()
    );
    assert!(last.id.ends_with("-6"), "{}", last.id);
    let _ = program.0.kill();
    let stderr = program.stderr();
    assert!(
        stderr.contains(
            "pai-thought: started, a step on thought/step as soon as the last ends while awake"
        ),
        "{stderr}"
    );
}

/// Sleep is parked (the product owner's, 23 Dec 2026): in the program itself, with no model and no
/// network, on a scene's clock, hours of nobody leave it awake.
#[test]
fn hours_with_nobody_leave_it_awake() {
    let root = root("ths");
    let files = tempfile::tempdir().unwrap();
    let clock = files.path().join("scene-clock");
    let set = |us: u64| {
        let next = files.path().join("next");
        std::fs::write(&next, format!("{us} {}", 1_766_500_000_000 + us / 1_000)).unwrap();
        std::fs::rename(next, &clock).unwrap();
    };
    const START: u64 = 100_000_000;
    set(START);
    let reading = pai_mind::clock::Reading::attach(&clock).unwrap();
    let (wall, monotonic) = (reading.clone(), reading);
    let bus = Bus::new(root.path())
        .unwrap()
        .clocks(move || wall.now().1, move || monotonic.now().0)
        .boot_id(Some("scene"));
    let mut program = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-thought"))
            .env_clear()
            .args(["--boot-id", "scene", "--bus-root"])
            .arg(root.path())
            .arg("--clock-file")
            .arg(&clock)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    // The newest state said at `now` or after, in the scene's time.
    let mut said = |now: u64| {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(message) = bus.latest(MoodState::TOPIC).unwrap()
                && let Some(state) = MoodState::fresh_in(&message, now)
                && state.stamp.at_us >= now
            {
                return state;
            }
            if let Some(status) = program.0.try_wait().unwrap() {
                panic!("pai-thought ended, {status}: {}", program.stderr());
            }
            assert!(Instant::now() < deadline, "no mood/state at {now}");
            thread::sleep(Duration::from_millis(10));
        }
    };
    let hour = 3_600 * 1_000_000;
    // Past the parked rule's 15 minutes, and a night on.
    for now in [START, START + hour / 4 + 1_000_000, START + 9 * hour] {
        set(now);
        let state = said(now);
        assert!(!state.asleep, "at {now}");
        assert!(state.awake > 0.0, "at {now}");
    }
}

/// Contract 0.115: `pai-skills` starts after the stream, then a skill is added. The opening takes
/// the list each time `skills/changed` says another count, and the list is asked for then alone.
/// Off Linux only: there the kernel names this test as the sender, not `pai-skills.service`.
#[cfg(not(target_os = "linux"))]
#[test]
fn a_skill_added_while_it_runs_reaches_the_opening() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    let root = root("ths");
    let bus = Bus::new(root.path()).unwrap();
    let files = tempfile::tempdir().unwrap();
    let script = serde_json::json!({
        "turns": [{"again": true, "first_ms": 10, "every_ms": 1, "say": RECORD}]
    });
    let script = pai_model_standin::Script::parse(&script.to_string()).unwrap();
    let standin = pai_model_standin::Standin::start(script).unwrap();
    let key = files.path().join("key");
    private(&key, standin.token());
    let settings = files.path().join("second.json");
    let reached = serde_json::json!({"llm_base_url": standin.base_url(),
        "llm_model": "the-voices-own", "llm_credential_file": key});
    private(&settings, &reached.to_string());
    let models = files.path().join("models");
    private(&models, "pai-thought qwen/qwen4-35b-a3b\n");
    let mut steps = bus
        .subscribe_typed(ThoughtStep::TOPIC, "test", ThoughtStep::TYPE)
        .unwrap();
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    // The count said each second or sooner, 0 for not up yet.
    let count = Arc::new(AtomicU64::new(0));
    let asked = Arc::new(AtomicU64::new(0));
    let saying = {
        let (stop, count, bus) = (Arc::clone(&stop), Arc::clone(&count), bus.clone());
        thread::spawn(move || {
            use pai_msgs::SkillsChanged;
            let picture = serde_json::json!({"people_in_view": 1, "privacy": "unknown"});
            let mut said = bus
                .publisher_declared(
                    SkillsChanged::TOPIC,
                    &SkillsChanged::declaration(),
                    "skills",
                )
                .unwrap();
            while !stop.load(Ordering::Relaxed) {
                let now = monotonic_us();
                let _ = world.publish_json(now, &picture);
                let n = count.load(Ordering::Relaxed);
                if n > 0 {
                    let run = "a".to_owned();
                    said.publish_json(now, &SkillsChanged { run, n, at_us: 1 })
                        .unwrap();
                }
                thread::sleep(Duration::from_millis(100));
            }
        })
    };
    let mut program = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-thought"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path())
            .arg("--second-config")
            .arg(&settings)
            .arg("--models")
            .arg(&models)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    // Its start gave up on the list: it steps without one.
    next_step(&mut steps, &mut program);
    assert!(!standin.asked()[0].body.to_string().contains("Dances"));
    let serving = {
        let (stop, count, asked) = (Arc::clone(&stop), Arc::clone(&count), Arc::clone(&asked));
        let mut server = pai_bus::service::Server::bind_private(
            &bus,
            pai_msgs::SkillsBriefRequest::SERVICE,
            pai_msgs::SkillsBriefRequest::STEM,
            "skills",
            &[pai_bus::Writer::same_user()],
        )
        .unwrap();
        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let Ok(Some(request)) = server.recv(Duration::from_millis(100)) else {
                    continue;
                };
                asked.fetch_add(1, Ordering::Relaxed);
                let mut skills = vec![serde_json::json!({"skill": "dance", "does": "Dances."})];
                if count.load(Ordering::Relaxed) > 1 {
                    skills.push(serde_json::json!({"skill": "juggle", "does": "Juggles light."}));
                }
                let answer = serde_json::json!({"brief": null, "skills": skills});
                server.reply(request, Ok(answer)).unwrap();
            }
        })
    };
    for (n, does) in [(1, "Dances."), (2, "Juggles light.")] {
        count.store(n, Ordering::Relaxed);
        let by = Instant::now() + Duration::from_secs(20);
        while !standin
            .asked()
            .last()
            .unwrap()
            .body
            .to_string()
            .contains(does)
        {
            assert!(Instant::now() < by, "{does}: not in the opening");
            next_step(&mut steps, &mut program);
        }
        assert_eq!(asked.load(Ordering::Relaxed), n, "asked once a change");
    }
    // The same count said again and again asks for nothing.
    for _ in 0..10 {
        next_step(&mut steps, &mut program);
    }
    assert_eq!(asked.load(Ordering::Relaxed), 2);
    stop.store(true, Ordering::Relaxed);
    saying.join().unwrap();
    serving.join().unwrap();
}

/// A person's stop in a line nobody settled as called (contract 0.122): the running program asks
/// `pai-gate` once, with the line and when it was asked, and sends the step's other act only once
/// the gate has answered.
#[test]
fn a_stop_in_a_line_is_asked_of_the_gate_before_the_steps_other_acts() {
    use pai_bus::service::{Caller, Server};
    let root = root("tst");
    let bus = Bus::new(root.path()).unwrap();
    let files = tempfile::tempdir().unwrap();
    let stop = RECORD
        .replace("listening: nothing", "listening: for me: he wants quiet")
        .replace("- body:", "- stop: the dance\n- body:");
    let script = serde_json::json!({"turns": [
        {"first_ms": 10, "every_ms": 1, "say": RECORD},
        {"again": true, "first_ms": 10, "every_ms": 1, "say": stop},
    ]});
    let script = pai_model_standin::Script::parse(&script.to_string()).unwrap();
    let standin = pai_model_standin::Standin::start(script).unwrap();
    let (key, settings) = (files.path().join("key"), files.path().join("second.json"));
    private(&key, standin.token());
    private(
        &settings,
        &serde_json::json!({"llm_base_url": standin.base_url(), "llm_model": "the-voices-own",
            "llm_credential_file": key})
        .to_string(),
    );
    let models = files.path().join("models");
    private(&models, "pai-thought qwen/qwen4-35b-a3b\n");
    let mut steps = bus
        .subscribe_typed(ThoughtStep::TOPIC, "test", ThoughtStep::TYPE)
        .unwrap();
    let mut acts = bus
        .subscribe_typed(ActRequest::TOPIC, "test", ActRequest::TYPE)
        .unwrap();
    // The gate, as the kernel would name the stream (off a lamp, a test names it).
    let mut gate = Server::bind_private_for_test(
        &bus,
        GateAskStopRequest::SERVICE,
        GateAskStopRequest::STEM,
        "gate",
        GateAskStopRequest::CALLERS,
        Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-thought.service".into()),
        },
    )
    .unwrap();
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    let mut lines = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    let picture = serde_json::json!({
        "people_in_view": 1, "muted": false, "quiet_hours": false, "privacy": "open"
    });
    let mut program = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-thought"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path())
            .arg("--second-config")
            .arg(&settings)
            .arg("--models")
            .arg(&models)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut said_line = None;
    let by = Instant::now() + Duration::from_secs(20);
    let (ask, answered_us) = loop {
        if Instant::now() >= by {
            let _ = program.0.kill();
            panic!("no stop asked in 20 s: {}", program.stderr());
        }
        world.publish_json(monotonic_us(), &picture).unwrap();
        // The line, once it thinks: so it is told in a step, not before the first.
        if said_line.is_none() && steps.recv(Duration::ZERO).unwrap().is_some() {
            let start_us = monotonic_us() - 1_000_000;
            let line = HearingLine {
                face: None,
                faced: false,
                line: "line-7".into(),
                r#final: true,
                called: Called {
                    open: false,
                    why: None,
                },
                who: None,
                start_us,
                words: Some("that's enough".into()),
                sound: None,
                opened: None,
                care: false,
            };
            lines.publish_json(monotonic_us(), &line).unwrap();
            said_line = Some(start_us);
        }
        if let Some(request) = gate.recv(Duration::from_millis(50)).unwrap() {
            let ask: GateAskStopRequest = serde_json::from_value(request.body.clone()).unwrap();
            // A gate that takes its time: the step's other acts wait for it.
            thread::sleep(Duration::from_millis(100));
            let answered_us = monotonic_us();
            gate.reply(request, Ok(serde_json::json!({"said": true})))
                .unwrap();
            break (ask, answered_us);
        }
    };
    assert_eq!(ask.check(), Ok(()));
    assert_eq!(ask.line, "line-7");
    // Nobody said when it ended here, so it is as old as its start.
    assert_eq!(Some(ask.said_us), said_line);
    // The step that asked for the stop sends its glance once the gate has answered, so the stop
    // doesn't end it, and never the stop itself.
    let stopping = loop {
        let step = next_step(&mut steps, &mut program);
        let stops = |act: &pai_msgs::StepAction| act.kind == pai_msgs::ActionKind::Stop;
        if step.actions.iter().any(stops) {
            break step.id;
        }
    };
    let glance = loop {
        let message = acts.recv(Duration::from_secs(5)).unwrap().expect("an act");
        let act: ActRequest = message.parse().unwrap();
        assert_ne!(act.action.kind, pai_msgs::ActionKind::Stop);
        if act.cause.as_deref() == Some(stopping.as_str()) {
            break act;
        }
    };
    assert_eq!(glance.action.what, "glance");
    assert!(
        glance.at_us >= answered_us,
        "{} < {answered_us}",
        glance.at_us
    );
}

/// Not a check: writes the request the running `pai-thought` sends its model for the step that is
/// told each case of `os/tools/stop-count/cases.json` to `$STOP_ASKS`, one line of JSON each, for
/// `count.py` to send to a real model. Each case has a program of its own.
#[test]
#[ignore = "writes the requests os/tools/stop-count sends"]
fn the_requests_for_the_stop_count() {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../tools/stop-count/cases.json")).unwrap();
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(std::env::var("STOP_ASKS").expect("STOP_ASKS, the file to add to"))
        .unwrap();
    // A few at a time: each waits on its own program.
    for some in cases.chunks(6) {
        let rows = thread::scope(|scope| {
            let running: Vec<_> = some
                .iter()
                .map(|case| scope.spawn(|| request_for(case)))
                .collect();
            let ended = running.into_iter().map(|row| row.join().unwrap());
            ended.collect::<Vec<_>>()
        });
        for row in rows {
            writeln!(out, "{row}").unwrap();
        }
    }
}

/// The body of the step that was told `case`'s line, settled as not called: the stream's to judge.
fn request_for(case: &serde_json::Value) -> serde_json::Value {
    let root = root("tsc");
    let bus = Bus::new(root.path()).unwrap();
    let files = tempfile::tempdir().unwrap();
    let script = serde_json::json!({"turns": [
        {"again": true, "first_ms": 300, "every_ms": 1, "say": RECORD},
    ]});
    let script = pai_model_standin::Script::parse(&script.to_string()).unwrap();
    let standin = pai_model_standin::Standin::start(script).unwrap();
    let (key, settings) = (files.path().join("key"), files.path().join("second.json"));
    private(&key, standin.token());
    let reached = serde_json::json!({"llm_base_url": standin.base_url(),
        "llm_model": "the-voices-own", "llm_credential_file": key});
    private(&settings, &reached.to_string());
    let models = files.path().join("models");
    private(&models, "pai-thought qwen/qwen4-35b-a3b\n");
    let mut steps = bus
        .subscribe_typed(ThoughtStep::TOPIC, "test", ThoughtStep::TYPE)
        .unwrap();
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    let mut lines = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    let mut verdicts = bus
        .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
        .unwrap();
    let picture = serde_json::json!({
        "people_in_view": 1, "muted": false, "quiet_hours": false, "privacy": "open"
    });
    let _program = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-thought"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path())
            .arg("--second-config")
            .arg(&settings)
            .arg("--models")
            .arg(&models)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut said = false;
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        assert!(Instant::now() < deadline, "no request for {case}");
        world.publish_json(monotonic_us(), &picture).unwrap();
        if !said && steps.recv(Duration::from_millis(20)).unwrap().is_some() {
            said = true;
            let now = monotonic_us();
            let not_called = serde_json::json!({"open": false});
            let verdict = serde_json::json!({"line": "line-7", "called": not_called,
                "score": null, "waited_ms": 0, "at_us": now, "kind": null, "settled": true,
                "over": case["over"], "stop_sound": case["stop_sound"], "ended_us": now});
            let line = serde_json::json!({"line": "line-7", "final": true, "called": not_called,
                "who": null, "start_us": now - 1_500_000, "words": case["words"]});
            // Its verdict first, so that the step is told both.
            verdicts.publish_json(now, &verdict).unwrap();
            thread::sleep(Duration::from_millis(150));
            lines.publish_json(monotonic_us(), &line).unwrap();
        }
        let told = standin.asked().into_iter().find(|asked| {
            let last = asked.body["messages"].as_array().and_then(|all| all.last());
            last.is_some_and(|last| last["content"].to_string().contains("line-7"))
        });
        if let Some(asked) = told {
            return serde_json::json!({"by": "stream", "case": case, "body": asked.body});
        }
        thread::sleep(Duration::from_millis(20));
    }
}
