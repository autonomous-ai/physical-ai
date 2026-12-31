//! pai-thought as the lamp runs it: the program started on a bus of its own, its model the
//! scripted stand-in on loopback, reached through a settings file as the voice's `second.json`
//! gives it. It steps on the clock once it has a picture, steps at once on the world's call, says
//! each step in the journal, and stops on SIGTERM.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{
    Called, CalledWhy, HearingLine, MemoryForgot, MemoryForgotOne, MemoryPages, PageCounts,
    StepCause as Cause, ThoughtStep, WorldEvent, WorldEventKind, WorldState,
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

/// The running program, ended if a test fails before it stops it, and its journal, read as it is written:
/// what nobody reads in time a program leaves out (`pai_ipc::log_relay`).
struct Running(Child, Option<thread::JoinHandle<String>>);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Running {
    fn new(mut program: Child) -> Self {
        let mut stderr = program.stderr.take().unwrap();
        let read = thread::spawn(move || {
            let mut text = Vec::new();
            let _ = stderr.read_to_end(&mut text);
            String::from_utf8_lossy(&text).into_owned()
        });
        Self(program, Some(read))
    }

    /// All of its journal, once it is over.
    fn stderr(&mut self) -> String {
        let read = self.1.take();
        read.map_or_else(String::new, |read| read.join().unwrap())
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

/// The world's list of what happened, as `pai-world` keeps it in each `world/state`: the thinking takes a line, a judgment and the lamp's words from there alone.
/// It lets nothing go at a forget, like a world that hasn't heard of it yet.
#[derive(Default)]
struct List(std::sync::Mutex<Vec<serde_json::Value>>);

impl List {
    fn tells(&self, kind: &str, id: Option<&str>, since_us: u64, what: serde_json::Value) {
        let mut entries = self.0.lock().unwrap();
        let mut told = serde_json::json!({"n": entries.len() + 1, "kind": kind, "at_us": monotonic_us(), "since_us": since_us, "ref": id});
        told[kind] = what;
        entries.push(told);
    }

    fn hears(&self, line: &HearingLine) {
        let heard = serde_json::to_value(pai_msgs::HappenedLine::of(line)).unwrap();
        self.tells("heard", Some(&line.line), line.start_us, heard);
    }

    /// `picture` with the list in it.
    fn on(&self, picture: &serde_json::Value) -> serde_json::Value {
        let entries = self.0.lock().unwrap();
        let mut picture = picture.clone();
        picture["happened"] = serde_json::json!({"n": entries.len(), "entries": *entries});
        let list: pai_msgs::WorldHappened =
            serde_json::from_value(picture["happened"].clone()).unwrap();
        list.check().unwrap();
        picture
    }
}

/// `picture` with somebody else turned to the lamp every 0.3 s, for a test that wants one thought after the other: with nothing it waits for none begins (the
/// product owner, 30 December).
fn stirring(picture: &serde_json::Value) -> serde_json::Value {
    let mut picture = picture.clone();
    let n = monotonic_us() / 300_000;
    picture["people"] = serde_json::json!([{"track": format!("t-{n}"), "visit": {"id": format!("v-{n}"), "spoken": false}, "facing": true, "person": format!("person-{n}")}]);
    picture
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
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    let mut events = bus
        .publisher_declared(
            WorldEvent::TOPIC,
            &WorldEvent::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    // The world's event for a line: a call, its ref the line.
    // Its name, which begins no thought by itself as the talk has it, and then a bang, which does and is told of both.
    let mut call = |line: &str| {
        for kind in [WorldEventKind::Called, WorldEventKind::SuddenSound] {
            let event = WorldEvent {
                kind,
                at_us: monotonic_us(),
                r#ref: Some(line.into()),
                since_us: None,
            };
            events.publish_json(event.at_us, &event).unwrap();
        }
    };
    // pai-world's picture, said again and again as it says it: a kept state that runs out.
    let picture = serde_json::json!({
        "people_in_view": 1, "muted": false, "quiet_hours": false, "privacy": "open"
    });
    let list = std::sync::Arc::new(List::default());
    world
        .publish_json(monotonic_us(), &list.on(&picture))
        .unwrap();
    let stop_world = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saying = {
        let stop = std::sync::Arc::clone(&stop_world);
        let list = std::sync::Arc::clone(&list);
        thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                // At once as something happens, as it says it: soon enough for this.
                thread::sleep(Duration::from_millis(20));
                let _ = world.publish_json(monotonic_us(), &list.on(&picture));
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
    let mut program = Running::new(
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
    list.hears(&HearingLine {
        name_in_line: None,
        words_before_name: false,
        since_name: false,
        another_voice: false,
        line: "line-7".into(),
        r#final: true,
        called: Called {
            open: true,
            why: Some(CalledWhy::Window),
        },
        who: None,
        face: None,
        seen_by: None,
        not_by: Vec::new(),
        faced: true,
        start_us: now - 1_000_000,
        words: Some("what time is it".into()),
        until_us: None,
        voices: Vec::new(),
        person_sure: None,
        sound: None,
        opened: None,
        care: false,
        harm: false,
        cut_answer: false,
        words_unknown: false,
        again: None,
        language: None,
        other_reading: None,
        first_words: None,
    });
    // The world has said the line before it says what came of it, however late its thread runs here.
    let said = || {
        let state = bus.latest(WorldState::TOPIC).unwrap();
        state.is_some_and(|state| state.json().unwrap().to_string().contains("line-7"))
    };
    while !said() {
        thread::sleep(Duration::from_millis(5));
    }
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
        // Red, not without end, when the call's step never comes.
        assert!(heard_at.elapsed() < Duration::from_secs(60), "{since:?}");
    };
    // The change names what caused it: the event's ref, the line's id.
    assert_eq!(second.cause_id.as_deref(), Some("line-7"));
    assert!(
        heard_at.elapsed() < Duration::from_secs(2),
        "{:?}",
        heard_at.elapsed()
    );
    // The stand-in was asked with the call in the moment, after the opening.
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
    // The opening, what was before with its record, and the moment.
    assert!(messages.len() >= 3, "{messages:?}");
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
        .publish_json(monotonic_us(), &MemoryForgotOne::default())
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
        for (text, answers) in [
            ("I let the party go", Some("line-7".to_owned())),
            ("Look, a bird", None),
        ] {
            let said = serde_json::json!({"text": text, "by": "lamp", "source": "reply", "answers": answers});
            list.tells("said", None, monotonic_us(), said);
        }
        let told = |words: &str| {
            let asked = standin.asked();
            (asked.iter()).any(|asked| asked.body.to_string().contains(words))
        };
        let by = Instant::now() + Duration::from_secs(5);
        while !told("Look, a bird") {
            assert!(Instant::now() < by, "its next words were never told");
            // Its own words begin no thought: they are told with the next.
            thread::sleep(Duration::from_millis(150));
            call("line-8");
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
    let say = |line: &str| {
        let now = monotonic_us();
        let said = HearingLine {
            name_in_line: None,
            words_before_name: false,
            since_name: false,
            another_voice: false,
            line: line.into(),
            r#final: true,
            called: Called {
                open: true,
                why: Some(CalledWhy::Window),
            },
            who: None,
            face: None,
            seen_by: None,
            not_by: Vec::new(),
            faced: false,
            start_us: now - 1_000_000,
            words: Some(line.into()),
            until_us: None,
            voices: Vec::new(),
            person_sure: None,
            sound: None,
            opened: None,
            care: false,
            harm: false,
            cut_answer: false,
            words_unknown: false,
            again: None,
            language: None,
            other_reading: None,
            first_words: None,
        };
        list.hears(&said);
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
        // On a slow disk the forget may be taken only now, and with it goes what waits by then: a bang that nothing comes of is made once more.
        let by = Instant::now() + Duration::from_secs(20);
        'called: loop {
            assert!(Instant::now() < by, "{round}: no step for the call");
            call(&after);
            while let Some(message) = steps.recv(Duration::from_secs(1)).unwrap() {
                let step: ThoughtStep = message.parse().unwrap();
                if step.cause_id.as_deref() == Some(after.as_str()) {
                    break 'called;
                }
            }
        }
        // The call's step after the forget, and the opening it was asked with, hold nothing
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

/// While something it waits for comes one after the other, the binary steps back to back, each step as soon as the last ends, with no pause and no clock. What it said and
/// did itself begins none, and is told in the next.
#[test]
fn steps_go_back_to_back_while_something_comes() {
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
            pai_msgs::ActRequest::READER,
            pai_msgs::ActRequest::TYPE,
        )
        .unwrap();
    let mut outcomes = pai_ipc::act_ends::ActEnds::on(&bus, "body").unwrap();
    let mut events = bus
        .publisher_declared(
            WorldEvent::TOPIC,
            &WorldEvent::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    let mut bang = || {
        // What it is to be told of comes on another topic, and may be read a look later.
        thread::sleep(Duration::from_millis(150));
        let event = WorldEvent {
            kind: WorldEventKind::SuddenSound,
            at_us: monotonic_us(),
            r#ref: None,
            since_us: None,
        };
        events.publish_json(event.at_us, &event).unwrap();
    };
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    // Muted, with the slide unknown: thinking goes on.
    let list = List::default();
    let picture = serde_json::json!({"people_in_view": 1, "muted": true, "privacy": "unknown"});
    // Said again and again, as pai-world says it: a kept state that runs out.
    let stop_world = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saying = {
        let stop = std::sync::Arc::clone(&stop_world);
        thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = world.publish_json(monotonic_us(), &stirring(&picture));
                thread::sleep(Duration::from_millis(200));
            }
            (world, picture)
        })
    };
    let mut program = Running::new(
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
    let (mut world, picture) = saying.join().unwrap();
    // What the step feels, then its one act, the record's glance, went to `pai-act` on `act/request`.
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut next_act = || loop {
        if let Some(message) = acts.recv(Duration::from_millis(50)).unwrap() {
            assert_eq!(message.header.source, "thought");
            break message.parse::<pai_msgs::ActRequest>().unwrap();
        }
        assert!(Instant::now() < deadline, "no act/request");
    };
    let feels = next_act();
    assert_eq!(
        feels.id,
        format!("{}-feel", feels.cause.as_deref().unwrap())
    );
    assert_eq!(feels.action.kind, pai_msgs::ActionKind::Feel);
    let act = next_act();
    assert_eq!(act.cause, feels.cause);
    assert_eq!(act.id, format!("{}-0", act.cause.as_deref().unwrap()));
    assert_eq!(act.from, pai_msgs::ActFrom::Thought);
    assert_eq!(act.action.kind, pai_msgs::ActionKind::Body);
    assert_eq!(act.action.what, "glance");
    // A line the lamp says is told in the moments after it, with how long ago.
    let line = serde_json::json!({"text": "Oh, you're back!", "by": "lamp", "source": "reply"});
    list.tells("said", None, monotonic_us(), line);
    // The same picture as before with that in it, and not with somebody new: nothing else begins a thought.
    world
        .publish_json(monotonic_us(), &list.on(&picture))
        .unwrap();
    bang();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !standin.asked().iter().any(|asked| {
        asked.body["messages"]
            .to_string()
            .contains("ago, you said: \\\"Oh, you're back!\\\"")
    }) {
        assert!(Instant::now() < deadline, "the lamp's own line never told");
        // It may have come behind the bang.
        thread::sleep(Duration::from_millis(300));
        world
            .publish_json(monotonic_us(), &list.on(&picture))
            .unwrap();
        bang();
    }
    // What came of the act it asked for is told in the moments after it.
    let did = serde_json::json!({"ask": act.id, "cause": null, "who": "body", "what": "move.look_at_face",
        "outcome": "did", "at_us": monotonic_us(), "took_ms": 300});
    let did: pai_msgs::RobotOutcome = serde_json::from_value(did).unwrap();
    outcomes.tell(monotonic_us(), &did).unwrap();
    bang();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !standin.asked().iter().any(|asked| {
        asked.body["messages"]
            .to_string()
            .contains("ago, your act: act glance (did, your ask)")
    }) {
        assert!(Instant::now() < deadline, "what the body did never told");
        // It may have come behind the bang.
        thread::sleep(Duration::from_millis(300));
        bang();
    }
    // Five more within a second or so, and no 5 s clock between them, which would be 25.
    assert!(
        began.elapsed() < Duration::from_secs(10),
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

/// Contract 0.265, in the program itself: the first words of a line, and a second later its better ones,
/// said again and again as `pai-hear` says them. The step after that is told of it once, and no later one
/// has the first words any more.
#[test]
fn a_lines_better_words_take_the_first_ones_place() {
    let root = root("thk");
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
    let models = files.path().join("models");
    private(&models, "pai-thought qwen/qwen4-35b-a3b\n");
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    let mut program = Running::new(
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
    let picture = serde_json::json!({"people_in_view": 1, "muted": false, "privacy": "open"});
    let asked = || -> Vec<String> {
        let asked = standin.asked().into_iter();
        (asked.map(|asked| asked.body["messages"].to_string())).collect()
    };
    let list = List::default();
    // It has begun to listen before anybody speaks.
    while asked().is_empty() {
        world
            .publish_json(monotonic_us(), &list.on(&picture))
            .unwrap();
        thread::sleep(Duration::from_millis(50));
    }
    thread::sleep(Duration::from_millis(500));
    let began_us = monotonic_us();
    let mut until = |again: &str, words: &str, told: &dyn Fn(&[String]) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !told(&asked()) {
            assert!(Instant::now() < deadline, "{words} never told: {}", {
                let _ = program.0.kill();
                program.stderr()
            });
            let line = serde_json::json!({"line": "l-1", "final": true, "called": {"open": false},
                "start_us": began_us, "words": words, "again": again});
            // The entry keeps its number, and says its better words from then on.
            let line: HearingLine = serde_json::from_value(line).unwrap();
            let entry = serde_json::json!({"n": 1, "kind": "heard", "at_us": began_us, "since_us": began_us, "ref": "l-1",
                "heard": pai_msgs::HappenedLine::of(&line)});
            *list.0.lock().unwrap() = vec![entry];
            world
                .publish_json(monotonic_us(), &stirring(&list.on(&picture)))
                .unwrap();
            thread::sleep(Duration::from_millis(100));
        }
    };
    const FIRST: &str = "King Lamb. Play some jazz.";
    const BETTER: &str = "Hey, Lamp. Play some jazz.";
    until("coming", FIRST, &|asked| {
        asked.iter().any(|asked| asked.contains(FIRST))
    });
    let note = "now read a second time and better";
    let first = |asked: &[String]| asked.iter().position(|asked| asked.contains(note));
    until("better", BETTER, &|asked| {
        first(asked).is_some_and(|n| asked.len() > n + 5)
    });
    let asked = asked();
    let after = &asked[first(&asked).unwrap()..];
    assert!(
        !after.iter().any(|asked| asked.contains(FIRST)),
        "{after:?}"
    );
    assert!(
        after.iter().all(|asked| asked.contains(BETTER)),
        "{after:?}"
    );
    assert!(!after[1..].iter().any(|asked| asked.contains(note)));
    let _ = program.0.kill();
}

/// Contract 0.180, in the program itself: what a step asks to know goes to no part, no step waits
/// for it, and a later step is told what came. Here `pai-search` isn't there, so it is told that.
/// The words are in no journal.
#[test]
fn what_it_asks_to_know_is_told_to_a_later_step() {
    let root = root("thk");
    let bus = Bus::new(root.path()).unwrap();
    let files = tempfile::tempdir().unwrap();
    let asks = format!("{RECORD}- search: small blue bird\n");
    let script = pai_model_standin::Script::parse(
        &serde_json::json!({
            "turns": [{"again": true, "first_ms": 10, "every_ms": 1, "say": asks}]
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
    let models = files.path().join("models");
    private(&models, "pai-thought qwen/qwen4-35b-a3b\n");
    let mut steps = bus
        .subscribe_typed(ThoughtStep::TOPIC, "test", ThoughtStep::TYPE)
        .unwrap();
    let mut acts = bus
        .subscribe_typed(
            pai_msgs::ActRequest::TOPIC,
            pai_msgs::ActRequest::READER,
            pai_msgs::ActRequest::TYPE,
        )
        .unwrap();
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    let mut program = Running::new(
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
    let picture = serde_json::json!({"people_in_view": 1, "muted": false, "privacy": "open"});
    let told = |words: &str| {
        (standin.asked().iter()).any(|asked| asked.body["messages"].to_string().contains(words))
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    while !told("you wanted to look up \\\"small blue bird\\\" on the web: it can't be asked now") {
        assert!(Instant::now() < deadline, "never told: {}", {
            let _ = program.0.kill();
            program.stderr()
        });
        world.publish_json(monotonic_us(), &picture).unwrap();
        let _ = steps.recv(Duration::from_millis(50)).unwrap();
    }
    while let Some(message) = acts.recv(Duration::ZERO).unwrap() {
        let act = message.parse::<pai_msgs::ActRequest>().unwrap();
        assert_ne!(act.action.kind, pai_msgs::ActionKind::Search);
    }
    let _ = program.0.kill();
    let stderr = program.stderr();
    assert!(
        stderr.contains("it looked something up on the web: it can't be asked now"),
        "{stderr}"
    );
    assert!(!stderr.contains("small blue bird"), "{stderr}");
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
                let _ = world.publish_json(now, &stirring(&picture));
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
    let mut program = Running::new(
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
                let mut skills = vec![
                    serde_json::json!({"skill":"move","asked":true,"does":"Move on request."}),
                    serde_json::json!({"skill":"dance","page":true,"does":"Dances."}),
                ];
                if count.load(Ordering::Relaxed) > 1 {
                    skills.push(serde_json::json!({"skill": "juggle", "page": true, "does": "Juggles light."}));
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
        assert!(
            !standin
                .asked()
                .last()
                .unwrap()
                .body
                .to_string()
                .contains("Move on request.")
        );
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

/// With nothing it waits for no step comes. A hand on its arm begins one, with somebody there or not, and a line that wasn't for it none. The program itself, from the bus to the step (`docs/when-it-thinks.md`, step 1).
#[test]
fn a_hand_begins_a_step_and_a_line_from_behind_none() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let root = root("tha");
    let bus = Bus::new(root.path()).unwrap();
    let files = tempfile::tempdir().unwrap();
    // It feels and wishes nothing: how an act of its own ended would be something new, and one thought more.
    let rests = RECORD.split("actions:").next().unwrap();
    let rests = rests.replace("mood: calm", "mood: still") + "actions: none";
    let turn = serde_json::json!({"again": true, "first_ms": 50, "every_ms": 1, "say": rests});
    let script = serde_json::json!({"turns": [turn]}).to_string();
    let standin =
        pai_model_standin::Standin::start(pai_model_standin::Script::parse(&script).unwrap())
            .unwrap();
    let (key, settings, models) = (
        files.path().join("key"),
        files.path().join("second.json"),
        files.path().join("models"),
    );
    private(&key, standin.token());
    let model = serde_json::json!({"llm_base_url": standin.base_url(), "llm_model": "the-voices-own", "llm_credential_file": key});
    private(&settings, &model.to_string());
    private(&models, "pai-thought qwen/qwen4-35b-a3b\n");
    let mut steps = bus
        .subscribe_typed(ThoughtStep::TOPIC, "test", ThoughtStep::TYPE)
        .unwrap();
    let source = WorldState::SOURCE;
    let mut world = bus
        .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), source)
        .unwrap();
    let mut events = bus
        .publisher_declared(WorldEvent::TOPIC, &WorldEvent::declaration(), source)
        .unwrap();
    let list = List::default();
    let (stop, there) = (AtomicBool::new(false), AtomicBool::new(false));
    // A hand was on its head for half a second, as last told then; before the first there is none.
    let touched_us = std::sync::atomic::AtomicU64::new(0);
    let picture = |someone: bool| {
        let mut world = serde_json::json!({"people_in_view": u8::from(someone), "muted": false, "quiet_hours": false, "privacy": "open",
            "here": {"someone": someone, "since_us": 1}});
        let at_us = touched_us.load(Ordering::Relaxed);
        if at_us > 0 {
            let off = monotonic_us() > at_us + 500_000;
            let since_us = if off { at_us + 500_000 } else { at_us };
            let touch = serde_json::json!({"stamp": {"clock_id": "c", "at_us": at_us, "sequence": 1}, "session_id": "s",
                "reader_session_id": "r", "enabled": true, "source": "head", "name": "head", "contact_id": at_us, "gesture": "touch",
                "when_speaking": "stop", "when_quiet": "notice", "when_asleep": null, "began_us": at_us, "observed_us": at_us,
                "released_us": null, "active_mask": 1, "active_names": ["head"], "position": null, "toward_pad": null,
                "distance": 0.0, "speed": 0.0});
            world["signals"] =
                serde_json::json!({"touch": touch, "head": {"hand": !off, "since_us": since_us}});
        }
        list.on(&world)
    };
    world.publish_json(monotonic_us(), &picture(false)).unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(Ordering::Relaxed) {
                let _ = world.publish_json(monotonic_us(), &picture(there.load(Ordering::Relaxed)));
                thread::sleep(Duration::from_millis(50));
            }
        });
        // However a check below ends, the scope's thread does too.
        let _stops = Stops(&stop);
        let mut program = Running::new(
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
        next_step(&mut steps, &mut program);
        // The steps that come until none has for a second and a half.
        let mut until_still = || {
            let mut came = Vec::new();
            while let Some(message) = steps.recv(Duration::from_millis(1_500)).unwrap() {
                came.push(message.parse::<ThoughtStep>().unwrap());
                assert!(came.len() < 9, "it thinks on with nothing new");
            }
            came
        };
        for (someone, arm, hand, line) in [
            (false, "arm-1", "hand-1", "line-1"),
            (true, "arm-2", "hand-2", "line-2"),
        ] {
            there.store(someone, Ordering::Relaxed);
            // Somebody who is there now is a change of its own. Then nothing is new, and nothing is asked.
            until_still();
            for id in [arm, hand, line] {
                let now = monotonic_us();
                if id != line {
                    let kind = if id == hand {
                        touched_us.store(now, Ordering::Relaxed);
                        WorldEventKind::Touch
                    } else {
                        WorldEventKind::HandOn
                    };
                    let event = WorldEvent {
                        kind,
                        at_us: now,
                        r#ref: Some(id.into()),
                        since_us: None,
                    };
                    events.publish_json(now, &event).unwrap();
                } else {
                    let line = serde_json::json!({"line": id, "final": true,
                        "called": {"open": false}, "faced": false, "start_us": now - 1_000_000, "words": format!("is anybody in, says {id}")});
                    let line: HearingLine = serde_json::from_value(line).unwrap();
                    list.hears(&line);
                    // Not said to it for all it knows: that one is told with the next.
                    list.tells("judged", Some(id), now, serde_json::json!({"open": false}));
                    let mut entries = list.0.lock().unwrap();
                    entries.last_mut().unwrap()["said_to"] = "not_known".into();
                }
                // One thought for the hand that its pads feel, with somebody there as well, begun once it is off and told of it; none for the
                // line, nor for a hand that the arm alone feels: that is its own move as often as not.
                let after = until_still();
                if id != hand {
                    assert!(after.is_empty(), "{someone} {id}: {after:?}");
                    continue;
                }
                assert_eq!(after.len(), 1, "{someone} {id}: {after:?}");
                assert!(after[0].at_us >= now + 500_000, "{someone} {id}: {after:?}");
                let asked = standin.asked().pop().unwrap().body;
                let moment = asked["messages"]
                    .as_array()
                    .unwrap()
                    .last()
                    .unwrap()
                    .to_string();
                assert!(moment.contains(id), "{someone} {id}: {moment}");
                assert!(moment.contains(arm), "{someone} {arm} is told: {moment}");
                let causes: Vec<_> = (after.iter())
                    .filter(|step| step.cause == Cause::Change)
                    .map(|step| step.cause_id.as_deref())
                    .collect();
                // It begins as what was waited for, once the hand is off.
                assert_eq!(causes, [None::<&str>; 0], "{someone} {id}");
            }
        }
    });
}

/// Says that it is over as it goes, however that comes.
struct Stops<'a>(&'a std::sync::atomic::AtomicBool);

impl Drop for Stops<'_> {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// After a power cut the lamp is up before its network is: the chat at start gets no answer, and the journal says so. The first step that gets
/// one takes it back, once, as the check that reads the newest such line would hold it for one that needs a restart (E26 on #13122, 29 Dec).
#[test]
fn a_model_it_couldnt_reach_at_start_is_said_to_answer_with_the_first_step() {
    let root = root("tha");
    let bus = Bus::new(root.path()).unwrap();
    let files = tempfile::tempdir().unwrap();
    let script = pai_model_standin::Script::parse(
        &serde_json::json!({
            "turns": [
                {"when": "say ok", "again": true, "status": 503},
                {"again": true, "first_ms": 10, "every_ms": 1, "say": RECORD}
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
    let stop_world = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saying = {
        let stop = std::sync::Arc::clone(&stop_world);
        thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let state = serde_json::json!({"people_in_view": 1});
                let _ = world.publish_json(monotonic_us(), &stirring(&state));
                thread::sleep(Duration::from_millis(200));
            }
        })
    };
    let mut program = Running::new(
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
    for _ in 0..3 {
        next_step(&mut steps, &mut program);
    }
    stop_world.store(true, std::sync::atomic::Ordering::Relaxed);
    saying.join().unwrap();
    let _ = program.0.kill();
    let stderr = program.stderr();
    let said = Vec::from_iter(
        stderr
            .lines()
            .filter(|line| line.starts_with("pai-thought: its model ")),
    );
    assert_eq!(said.len(), 2, "{stderr}");
    assert!(said[0].starts_with("pai-thought: its model can't be reached: "));
    assert_eq!(said[1], "pai-thought: its model answers by now");
}
