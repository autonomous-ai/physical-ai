//! The real `pai-mind` on the scripted desk's clock (`--clock-file`, `--boot-id`), with the
//! scripted model following the same clock, as the virtual lamp's scenes run it (#11907, #11923).
//!
//! Off Linux only: on Linux the chat door takes the voice's unit alone, and a test runner that
//! runs inside a systemd service (CI's) is refused, as it should be.
#![cfg(not(target_os = "linux"))]
use pai_bus::{Bus, Declaration, Kind};
use pai_msgs::{CallVerdict, HearingLine, ThoughtStep};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The scripted desk's boot, whose clock is a file's.
const BOOT: &str = "pai-sim-scene";

/// The running program, ended if a test fails before it stops it.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A loopback port nobody holds now.
fn free_port() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
}

/// Waits until the program listens at `address`: a new binary's first run can take seconds to start.
fn wait_for_the_door(address: SocketAddr, program: &mut Child) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while TcpStream::connect(address).is_err() {
        assert!(program.try_wait().unwrap().is_none(), "pai-mind ended");
        assert!(Instant::now() < deadline, "pai-mind never listened");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// One line to the chat door, as the voice's hand-over sends it: the answer's body.
fn say(address: SocketAddr, words: &str) -> Option<String> {
    let body = serde_json::json!({"model": "lamp-mind", "stream": true,
        "messages": [{"role": "user", "content": words}]})
    .to_string();
    let mut stream = TcpStream::connect(address).ok()?;
    let request = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nhost: 127.0.0.1\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).ok()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).ok()?;
    Some(answer)
}

#[test]
fn on_the_desks_clock_the_mind_reads_the_desks_moment_and_decides_on_it() {
    let root = tempfile::Builder::new()
        .prefix("pmc")
        .tempdir_in("/tmp")
        .unwrap();
    let clock = root.path().join("scene-clock");
    let ahead = 600_000_000;
    // Renamed into place: a running mind never reads it half written, which ends it.
    let next = root.path().join("scene-clock.next");
    let set = || {
        std::fs::write(
            &next,
            format!("{} 1800000000000\n", pai_bus::monotonic_us() + ahead),
        )
        .unwrap();
        std::fs::rename(&next, &clock).unwrap();
    };
    set();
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
    // The desk's moment, said on its clock: a mind on the host's clock takes it as another boot's.
    let mut world = desk
        .publisher_declared(
            "world/state",
            &Declaration::new("pai_msgs/WorldState", 1, Kind::Latest),
            "world",
        )
        .unwrap();
    assert!(world.stamp_monotonic_clock());
    let mut decisions = desk
        .subscribe_typed("mind/decision", "learn", "pai_msgs/MindDecision")
        .unwrap();

    let mut requests = desk
        .subscribe_typed(
            pai_msgs::ActRequest::TOPIC,
            "act",
            pai_msgs::ActRequest::TYPE,
        )
        .unwrap();

    // The scripted model, following the same clock.
    let script = pai_model_standin::Script::parse(
        r#"{"model": "lamp-mind", "turns": [{"again": true, "first_ms": 50, "say": "I am standing.[feel curious]"}]}"#,
    )
    .unwrap();
    let token = pai_model_standin::fresh_token().unwrap();
    let standin = pai_model_standin::Standin::start_at(
        script,
        SocketAddr::from(([127, 0, 0, 1], 0)),
        token.clone(),
        None,
    )
    .unwrap();
    standin.follow_clock(clock.clone()).unwrap();
    let key = root.path().join("model.token");
    std::fs::write(&key, &token).unwrap();
    let settings = root.path().join("second.json");
    std::fs::write(
        &settings,
        serde_json::json!({"llm_base_url": standin.base_url(), "llm_model": "lamp-mind",
            "llm_credential_file": key})
        .to_string(),
    )
    .unwrap();
    for file in [&key, &settings] {
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600)).unwrap();
    }

    let listen = free_port();
    let mut mind = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-mind"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path().join("bus"))
            .args(["--listen", &listen.to_string(), "--second-config"])
            .arg(&settings)
            .arg("--clock-file")
            .arg(&clock)
            .args(["--boot-id", "pai-sim-scene"])
            // The test is the chat door's caller, in no service: on a runner systemd starts, the
            // door takes it only when opened to it (#11971).
            .arg("--login-callers")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut answer = None;
    while Instant::now() < deadline && answer.is_none() {
        set();
        world
            .publish_json(
                desk.now().monotonic_us,
                &serde_json::json!({"conversation_open": true, "self": {"posture": {"stand": "standing"}}}),
            )
            .unwrap();
        answer = say(listen, "are you standing?").filter(|answer| answer.contains("[DONE]"));
        if answer.is_none() {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(mind.0.try_wait().unwrap().is_none(), "pai-mind ended");
    }
    let answer = answer.expect("an answer from the chat door");
    let words: String = answer
        .lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .filter_map(|data| serde_json::from_str::<serde_json::Value>(data).ok())
        .filter_map(|chunk| {
            chunk["choices"][0]["delta"]["content"]
                .as_str()
                .map(str::to_owned)
        })
        .collect();
    assert_eq!(words, "I am standing.", "{answer}");

    // The real talker publishes the feeling even before the library arrives.
    // No phrase or service reply is needed to finish the spoken line.
    let feeling = requests
        .recv(Duration::from_secs(2))
        .unwrap()
        .expect("the feeling")
        .parse::<pai_msgs::ActRequest>()
        .unwrap();
    feeling.check().unwrap();
    assert_eq!(feeling.from, pai_msgs::ActFrom::Talk);
    assert_eq!(feeling.action.kind, pai_msgs::ActionKind::Feel);
    assert_eq!(feeling.action.what, "curious");
    assert_eq!(
        feeling.action.strength().unwrap(),
        pai_msgs::FeltStrength::Small
    );
    assert!(feeling.when.is_none());

    // The desk's moment reached the model: the mind took the scene's world view as this boot's.
    let asked = standin.asked();
    let system = asked[0].body["messages"][0]["content"].as_str().unwrap();
    assert!(system.contains(r#""conversation_open":true"#), "{system}");
    assert!(
        asked[0].scene_us.is_some(),
        "the scripted model follows the same clock"
    );

    // The decision is said on the desk's clock, as its own stamp says.
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut said = None;
    while Instant::now() < deadline && said.is_none() {
        said = decisions.recv(Duration::from_millis(200)).unwrap();
    }
    let said = said.expect("a decision");
    assert_eq!(said.header.clock.as_deref(), Some("pai-sim-scene"));
    assert!(
        said.header.at_us >= ahead,
        "stamped on the desk's time: {}",
        said.header.at_us
    );
    assert_eq!(said.json().unwrap()["said"], true);
}

#[test]
fn a_clock_file_without_its_boot_id_is_refused() {
    let out = Command::new(env!("CARGO_BIN_EXE_pai-mind"))
        .env_clear()
        .args([
            "--bus-root",
            "/tmp/none",
            "--clock-file",
            "/tmp/none/scene-clock",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("go together"));
}

/// On the desk's clock, a move a person asks for reaches the action layer dated on that clock, as
/// the stops it is weighed against are: dated on the host's, every act after a stop would be old.
#[test]
fn on_the_desks_clock_a_move_is_asked_at_the_desks_time() {
    use pai_bus::service::{Caller, Server};
    let root = tempfile::Builder::new()
        .prefix("pmm")
        .tempdir_in("/tmp")
        .unwrap();
    let clock = root.path().join("scene-clock");
    let ahead = 600_000_000;
    std::fs::write(
        &clock,
        format!("{} 1800000000000\n", pai_bus::monotonic_us() + ahead),
    )
    .unwrap();
    // The action layer, as the kernel would name the mind (off Linux, a test names it).
    let host = Bus::new(root.path().join("bus")).unwrap();
    let mut layer = Server::bind_private_for_test(
        &host,
        "act/ask",
        "pai_msgs/ActAsk",
        "act",
        &[pai_bus::Writer::new("pai-test.service", "root")],
        Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-test.service".into()),
        },
    )
    .unwrap();
    let script = pai_model_standin::Script::parse(
        r#"{"model": "lamp-mind", "turns": [
            {"when": "nod", "first_ms": 50, "say": "", "calls": [{"name": "act", "arguments": {"name": "nod"}}]},
            {"role": "tool", "again": true, "first_ms": 50, "say": "There."}]}"#,
    )
    .unwrap();
    let token = pai_model_standin::fresh_token().unwrap();
    let standin = pai_model_standin::Standin::start_at(
        script,
        SocketAddr::from(([127, 0, 0, 1], 0)),
        token.clone(),
        None,
    )
    .unwrap();
    let key = root.path().join("model.token");
    std::fs::write(&key, &token).unwrap();
    let settings = root.path().join("second.json");
    std::fs::write(
        &settings,
        serde_json::json!({"llm_base_url": standin.base_url(), "llm_model": "lamp-mind",
            "llm_credential_file": key})
        .to_string(),
    )
    .unwrap();
    for file in [&key, &settings] {
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let listen = free_port();
    let mut mind = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-mind"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path().join("bus"))
            .args(["--listen", &listen.to_string(), "--second-config"])
            .arg(&settings)
            .arg("--clock-file")
            .arg(&clock)
            .args(["--boot-id", "pai-sim-scene"])
            // The test is the chat door's caller, in no service: on a runner systemd starts, the
            // door takes it only when opened to it (#11971).
            .arg("--login-callers")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_for_the_door(listen, &mut mind.0);
    let asker = std::thread::spawn(move || say(listen, "nod for me"));
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut asked = None;
    while Instant::now() < deadline && asked.is_none() {
        asked = layer.recv(Duration::from_millis(100)).unwrap();
        assert!(mind.0.try_wait().unwrap().is_none(), "pai-mind ended");
    }
    let asked = asked.expect("the mind asked for the move");
    let request = asked.body.clone();
    layer
        .reply(asked, Ok(serde_json::json!({"turn": "given"})))
        .unwrap();
    assert_eq!(request["action"]["what"], "nod", "{request}");
    assert_eq!(request["asked_by"], request["cause"], "{request}");
    let at_us = request["at_us"].as_u64().unwrap();
    assert!(
        at_us > pai_bus::monotonic_us() + ahead / 2,
        "on the desk's clock: {request}"
    );
    let _ = asker.join();
}

/// Not a check: writes the first request the running `pai-mind` sends its model for each case of
/// `os/tools/stop-count/cases.json` to `$STOP_ASKS`, one line of JSON each, for `count.py` to send
/// to a real model. Each case has a program of its own, so none is told of another.
#[test]
#[ignore = "writes the requests os/tools/stop-count sends"]
fn the_requests_for_the_stop_count() {
    let cases = include_str!("../../../tools/stop-count/cases.json");
    write_requests(cases, "STOP_ASKS");
}

/// Not a check: the same for `os/tools/call-count`, calls of the lamp no words came of (contract
/// 0.198), to `$CALL_ASKS`.
#[test]
#[ignore = "writes the requests os/tools/call-count sends"]
fn the_requests_for_the_call_count() {
    let cases = include_str!("../../../tools/call-count/cases.json");
    write_requests(cases, "CALL_ASKS");
}

/// Not a check: writes to `$SEE_ASKS` both requests the running `pai-mind` sends its model when it
/// calls `see`: the one with the question, and the one with the picture, for which the eyes give
/// [`NO_PICTURE`] here. A pair for each number of people in view of
/// `os/tools/see-count/questions.json`, with a stream that has seen nothing yet and with one that saw
/// something 20 s ago: within a pair, only the clock and the question's words differ.
#[test]
#[ignore = "writes the requests os/tools/see-count sends"]
fn the_requests_for_the_see_count() {
    let cases = include_str!("../../../tools/see-count/questions.json");
    let cases: Vec<serde_json::Value> = serde_json::from_str(cases).unwrap();
    let mut each = std::collections::BTreeMap::new();
    for case in &cases {
        each.entry(case["people"].as_u64().unwrap()).or_insert(case);
    }
    let mut out = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(std::env::var("SEE_ASKS").expect("a new file"))
        .unwrap();
    // A program's note, which is offered no `see`.
    let note = serde_json::json!({"words": "Hey Lamp, what colour is my mug?", "over": [],
        "stop_sound": false});
    let first = request_for(&note)["body"].clone();
    let offered = first["tools"].as_array().unwrap();
    assert!((offered.iter()).all(|tool| tool["function"]["name"] != "see"));
    let row = serde_json::json!({"people": 0, "stream": "note", "first": first});
    writeln!(out, "{row}").unwrap();
    for saw in [None, Some("A quiet room. Nobody moves.")] {
        for case in each.values() {
            writeln!(out, "{}", requests_with_a_picture(case, saw)).unwrap();
        }
    }
}

/// What the eyes' stand-in gives as its picture: the count puts the question's own in its place.
const NO_PICTURE: &[u8] = b"the picture";

fn requests_with_a_picture(case: &serde_json::Value, saw: Option<&str>) -> serde_json::Value {
    use pai_bus::service::{Caller, Server};
    use pai_msgs::camera_glimpse::{SERVICE, TYPE};
    let root = tempfile::Builder::new()
        .prefix("pme")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path().join("bus")).unwrap();
    // Off Linux no kernel names the mind: the eyes here are told who asks.
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some("pai-test.service".into()),
    };
    let callers = [pai_bus::Writer::new("pai-test.service", "root")];
    let mut eyes =
        Server::bind_private_for_test(&bus, SERVICE, TYPE, "eyes", &callers, caller).unwrap();
    let mut world = bus
        .publisher_declared(
            "world/state",
            &Declaration::new("pai_msgs/WorldState", 1, Kind::Latest),
            "world",
        )
        .unwrap();
    let (_mind, standin, _) = mind_beside(
        root.path(),
        r#"{"model": "lamp-mind", "turns": [
            {"first_ms": 10, "say": "", "calls": [{"name": "see", "arguments": {}}]},
            {"role": "tool", "again": true, "first_ms": 10, "say": "There."}]}"#,
        None,
    );
    // As `pai-voice` says a line: `mind/hear` has programs' notes alone. Each says the lamp's name,
    // so the judge asks no model whom it was said to.
    let mut lines = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    let mut steps = bus
        .publisher_declared(ThoughtStep::TOPIC, &ThoughtStep::declaration(), "thought")
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let reads = |topic: &str, who: &str| {
        let readers = bus.subscribers(topic).unwrap();
        (readers.iter()).any(|one| one.socket.starts_with(&format!("{who}.")))
    };
    while !(reads(HearingLine::TOPIC, "mind")
        && reads(HearingLine::TOPIC, pai_mind::call::SUBSCRIBER)
        && reads(CallVerdict::TOPIC, "mind_answers")
        && reads(ThoughtStep::TOPIC, "mind"))
    {
        assert!(Instant::now() < deadline, "the mind never listened");
        std::thread::sleep(Duration::from_millis(10));
    }
    let now = pai_bus::monotonic_us();
    let faces = case["people"].as_u64().unwrap();
    let people: Vec<_> = (1..=faces)
        .map(|n| {
            serde_json::json!({"track": format!("f{n}"), "ids": [format!("f{n}")], "known": false,
                "near": n == 1, "facing": false, "speaking": false, "here_s": 60})
        })
        .collect();
    let view = serde_json::json!({"people_in_view": faces, "known_in_view": 0, "facing_lamp": 0,
        "someone_talking": false, "talking_to": "unknown", "voices_recent": 1,
        "conversation_open": true, "window_left_ms": 8_000, "tasks_running": 0,
        "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
        "at_ms": now / 1_000, "seq": 1, "people": people,
        "here": {"someone": true, "since_us": now.saturating_sub(60_000_000)},
        "signals": {"camera": true},
        "self": {"posture": {"stand": "standing", "share": 100}}});
    world.publish_json(now, &view).unwrap();
    if let Some(saw) = saw {
        let step = serde_json::json!({"id": "t-7f3a.12", "at_us": now - 2_000_000, "cause": "clock",
            "last_saw": {"at_us": now - 20_000_000, "what": saw},
            "answers": {"seeing": "", "listening": "", "people": "", "mood": "Calm, small.",
                "awareness": "", "thought": "", "habits": "", "selection": "", "learning": ""},
            "actions": []});
        steps.publish_json(now, &step).unwrap();
    }
    let line = serde_json::json!({"line": "line-7", "final": true, "words": case["ask"],
        "called": {"open": true, "why": "name"}, "who": null, "opened": "person",
        "start_us": now - 1_500_000});
    lines.publish_json(now, &line).unwrap();
    while standin.asked().len() < 2 {
        assert!(Instant::now() < deadline, "no second request for {case}");
        if let Some(asked) = eyes.recv(Duration::from_millis(50)).unwrap() {
            assert_eq!(asked.body, serde_json::json!({"longest": 640}));
            let given = serde_json::json!({"width": 640, "height": 480,
                "at_us": pai_bus::monotonic_us(), "at_unix_ms": 1});
            eyes.reply_attached(asked, Ok(given), Some(NO_PICTURE))
                .unwrap();
        }
    }
    let asked = standin.asked();
    let (first, second) = (&asked[0].body, &asked[1].body);
    // What the count is of: `see` was offered, and its picture came back.
    let offered = first["tools"].as_array().unwrap();
    assert!((offered.iter()).any(|tool| tool["function"]["name"] == "see"));
    assert!(second.to_string().contains("data:image/jpeg;base64,"));
    let told = first["messages"][0]["content"].as_str().unwrap();
    assert!(saw.is_none_or(|saw| told.contains(saw)));
    serde_json::json!({"people": case["people"], "stream": if saw.is_some() { "saw" } else { "nothing" },
        "first": first, "second": second})
}

/// Not a check: writes to `$NOW_ASKS` the first request the running `pai-mind` sends its model on
/// each page of `$NOW_PAGES`, which `pai-world`'s `the_pages_for_the_now_count` makes. The questions
/// of a page (`os/tools/now-count/questions.json`) change its last message alone.
#[test]
#[ignore = "writes the requests os/tools/now-count sends"]
fn the_requests_for_the_now_count() {
    let pages = std::fs::read_to_string(std::env::var("NOW_PAGES").expect("the pages")).unwrap();
    let pages: Vec<serde_json::Value> = (pages.lines())
        .map(|page| serde_json::from_str(page).unwrap())
        .collect();
    let mut out =
        std::fs::File::create_new(std::env::var("NOW_ASKS").expect("a new file")).unwrap();
    for some in pages.chunks(5) {
        let rows = std::thread::scope(|scope| {
            let running: Vec<_> = (some.iter())
                .map(|page| scope.spawn(|| request_on(page)))
                .collect();
            let ended = running.into_iter().map(|row| row.join().unwrap());
            ended.collect::<Vec<_>>()
        });
        for row in rows {
            writeln!(out, "{row}").unwrap();
        }
    }
}

/// Does something again and again until it is dropped.
struct Ticking(
    std::sync::Arc<std::sync::atomic::AtomicBool>,
    Option<std::thread::JoinHandle<()>>,
);

impl Ticking {
    fn every(wait: Duration, mut tick: impl FnMut() + Send + 'static) -> Self {
        let over = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let ends = over.clone();
        let running = std::thread::spawn(move || {
            while !ends.load(std::sync::atomic::Ordering::Relaxed) {
                tick();
                std::thread::sleep(wait);
            }
        });
        Self(over, Some(running))
    }
}

impl Drop for Ticking {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(running) = self.1.take() {
            let _ = running.join();
        }
    }
}

/// Takes each piece of an answer as `pai-act` does, and tells that the whole of it was said.
fn voice_beside(bus: &Bus, root: &std::path::Path) -> Ticking {
    use pai_bus::service::{Caller, Server};
    use pai_msgs::{ActAskReply, ActProgress, RobotOutcome};
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some("pai-test.service".into()),
    };
    let callers = [pai_bus::Writer::new("pai-test.service", "root")];
    let (service, stem) = (ActAskReply::SERVICE, ActAskReply::STEM);
    // A private service is on the host's clock, whatever clock the scene has.
    let host = Bus::new(root.join("bus")).unwrap();
    let mut act =
        Server::bind_private_for_test(&host, service, stem, "act", &callers, caller).unwrap();
    let publisher = |topic: &str, declaration: &Declaration| {
        let mut publisher = bus.publisher_declared(topic, declaration, "voice").unwrap();
        publisher.stamp_monotonic_clock();
        publisher
    };
    let mut ends = publisher(RobotOutcome::TOPIC, &RobotOutcome::declaration());
    let mut goes = publisher(ActProgress::TOPIC, &ActProgress::declaration());
    let (bus, mut first) = (bus.clone(), String::new());
    Ticking::every(Duration::ZERO, move || {
        let Some(asked) = act.recv(Duration::from_millis(20)).unwrap() else {
            return;
        };
        let (id, piece) = (asked.body["id"].clone(), asked.body["piece"].clone());
        let cause = asked.body["cause"].clone();
        act.reply(asked, Ok(serde_json::json!({"turn": "given"})))
            .unwrap();
        if piece["n"] == 1 {
            first = id.as_str().unwrap().to_owned();
        }
        if piece["ended"].is_string() {
            let at = bus.now().monotonic_us;
            let end = serde_json::json!({"ask": first, "cause": cause, "who": "voice", "what": "say",
                "outcome": "did", "why": null, "by": null, "at_us": at, "took_ms": 5});
            let end: RobotOutcome = serde_json::from_value(end).unwrap();
            ends.publish_json(at, &end).unwrap();
            if let Some(act) = ActProgress::of(&end) {
                goes.publish_json(at, &act).unwrap();
            }
        }
    })
}

/// The first request for a question on `page`, by a mind that was there: it runs on the page's clock,
/// from before the first line in it, hears each as the voice said it then, and answers as the lamp did.
fn request_on(page: &serde_json::Value) -> serde_json::Value {
    use pai_msgs::SaidLine;
    const ASKED: &str = "Hey Lamp, what is it like here right now?";
    let root = tempfile::Builder::new()
        .prefix("pmn")
        .tempdir_in("/tmp")
        .unwrap();
    let clock = root.path().join("scene-clock");
    let (now, wall_ms) = (
        page["now_us"].as_u64().unwrap(),
        page["wall_ms"].as_u64().unwrap(),
    );
    // Set to a time, it runs on from there: what the mind and the model wait for has to come.
    let from = std::sync::Arc::new(std::sync::Mutex::new((now, Instant::now())));
    let write = {
        let (from, next) = (from.clone(), root.path().join("scene-clock.next"));
        let clock = clock.clone();
        move || {
            let from = from.lock().unwrap();
            let at_us = from.0 + from.1.elapsed().as_micros() as u64;
            let then_ms = wall_ms - now / 1_000 + at_us / 1_000;
            std::fs::write(&next, format!("{at_us} {then_ms}\n")).unwrap();
            std::fs::rename(&next, &clock).unwrap();
        }
    };
    let set = |at_us: u64| {
        *from.lock().unwrap() = (at_us, Instant::now());
        write();
    };
    let view = &page["world"];
    let entries = view["happened"]["entries"].as_array().unwrap();
    let lines: Vec<_> = (entries.iter())
        .filter(|entry| entry["heard"].is_object() || entry["said"].is_object())
        .collect();
    let said_to = |line: &serde_json::Value| {
        (lines.iter()).find(|one| one["said"]["answers"] == line["ref"] && line["ref"].is_string())
    };
    // The model says what the lamp said then, and whom a line that wasn't for it was said to.
    let mut turns: Vec<_> = (lines.iter())
        .filter(|line| line["heard"].is_object())
        .map(|line| {
            let say = said_to(line).map_or("person", |said| said["said"]["text"].as_str().unwrap());
            serde_json::json!({"when": line["heard"]["words"], "again": true, "first_ms": 10, "say": say})
        })
        .collect();
    turns.push(serde_json::json!({"again": true, "first_ms": 10, "say": "[quiet]"}));
    // Early enough for the mind to be up before the first: the clock never goes back.
    let began = lines
        .first()
        .map_or(now, |line| line["since_us"].as_u64().unwrap())
        - 60_000_000;
    set(began);
    // Ends before `root` goes, as it is made after it.
    let running = Ticking::every(Duration::from_millis(20), write.clone());
    let reading = clock.clone();
    let monotonic = move || -> u64 {
        let read = std::fs::read_to_string(&reading).unwrap();
        read.split(' ').next().unwrap().parse().unwrap()
    };
    let bus = Bus::new(root.path().join("bus"))
        .unwrap()
        .clocks(move || wall_ms, monotonic)
        .boot_id(Some(BOOT));
    let publisher = |topic: &str, declaration: &Declaration, source: &str| {
        let mut publisher = bus.publisher_declared(topic, declaration, source).unwrap();
        publisher.stamp_monotonic_clock();
        publisher
    };
    let kept = Declaration::new("pai_msgs/WorldState", 1, Kind::Latest);
    let mut world = publisher("world/state", &kept, "world");
    let script = serde_json::json!({"model": "lamp-mind", "turns": turns}).to_string();
    let speaks = voice_beside(&bus, root.path());
    let (_mind, standin, _) = mind_beside(root.path(), &script, Some(&clock));
    let mut heard = publisher(HearingLine::TOPIC, &HearingLine::declaration(), "voice");
    let mut said = publisher(SaidLine::TOPIC, &SaidLine::declaration(), "voice");
    let mut steps = publisher(ThoughtStep::TOPIC, &ThoughtStep::declaration(), "thought");
    let deadline = Instant::now() + Duration::from_secs(20);
    let reads = |topic: &str, who: &str| {
        let readers = bus.subscribers(topic).unwrap();
        (readers.iter()).any(|one| one.socket.starts_with(&format!("{who}.")))
    };
    while !(reads(HearingLine::TOPIC, "mind")
        && reads(HearingLine::TOPIC, pai_mind::call::SUBSCRIBER)
        && reads(SaidLine::TOPIC, "mind")
        && reads(CallVerdict::TOPIC, "mind_answers")
        && reads(ThoughtStep::TOPIC, "mind"))
    {
        assert!(Instant::now() < deadline, "the mind never listened");
        std::thread::sleep(Duration::from_millis(10));
    }
    let asked = |words: &str| {
        standin.asked().into_iter().find(|asked| {
            let last = asked.body["messages"].as_array().and_then(|all| all.last());
            last.is_some_and(|last| last["content"].to_string().contains(words))
        })
    };
    let wait_for = |words: &str| loop {
        if let Some(asked) = asked(words) {
            // Its answer is read before the clock goes on.
            std::thread::sleep(Duration::from_millis(200));
            break asked.body;
        }
        assert!(
            Instant::now() < deadline,
            "{}: {words:?} never asked",
            page["page"]
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    for entry in &lines {
        let at = entry["at_us"].as_u64().unwrap();
        set(at);
        world.publish_json(at, view).unwrap();
        if let Some(line) = entry["heard"].as_object() {
            let to_it = line["called"]["open"] == true;
            let called = if to_it {
                serde_json::json!({"open": true, "why": "name"})
            } else {
                serde_json::json!({"open": false})
            };
            let line = serde_json::json!({"line": entry["ref"], "final": true, "words": line["words"],
                "called": called, "who": line["who"], "face": line["face"], "faced": true,
                "opened": "person", "start_us": entry["since_us"]});
            heard.publish_json(at, &line).unwrap();
            if said_to(entry).is_some() || !to_it {
                wait_for(line["words"].as_str().unwrap());
            }
        } else {
            let line = serde_json::json!({"text": entry["said"]["text"], "by": "lamp",
                "source": "reply", "answers": entry["said"]["answers"], "ask": entry["ref"]});
            said.publish_json(at, &line).unwrap();
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    set(now);
    world.publish_json(now, view).unwrap();
    let step = serde_json::json!({"id": "t-7f3a.12", "at_us": now - 2_000_000, "cause": "clock",
        "last_saw": {"at_us": now - 20_000_000, "what": "A desk, and somebody at it."},
        "answers": {"seeing": "", "listening": "", "people": "", "mood": "Calm, small.",
            "awareness": "", "thought": "", "habits": "", "selection": "", "learning": ""},
        "actions": []});
    steps.publish_json(now, &step).unwrap();
    // Who asks: the one the eyes know, by the id of their face now.
    let asks = (view["people"].as_array().unwrap().iter())
        .find(|person| person["person"].is_string())
        .expect("somebody the eyes know");
    let line = serde_json::json!({"line": "line-now", "final": true, "words": ASKED,
        "called": {"open": true, "why": "name"}, "who": 1, "opened": "person", "faced": true,
        "face": asks["ids"].as_array().unwrap().last().unwrap(), "start_us": now - 1_500_000});
    heard.publish_json(now, &line).unwrap();
    let body = wait_for(ASKED);
    let told = body["messages"][0]["content"].as_str().unwrap();
    assert!(
        !told.contains("not answered yet"),
        "{}: it has answered those",
        page["page"]
    );
    drop((running, speaks));
    let offered = body["tools"].as_array().unwrap();
    assert!((offered.iter()).any(|tool| tool["function"]["name"] == "see"));
    serde_json::json!({"page": page["page"], "body": body})
}

/// Adds the first request for each of `cases` to the file the variable `to` names.
fn write_requests(cases: &str, to: &str) {
    use std::os::unix::fs::OpenOptionsExt;
    let cases: Vec<serde_json::Value> = serde_json::from_str(cases).unwrap();
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(std::env::var(to).expect("the file to add to"))
        .unwrap();
    // A few at a time: each waits on its own program.
    for some in cases.chunks(6) {
        let rows = std::thread::scope(|scope| {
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

/// A `pai-mind` of its own on `bus`, whose model answers by `script`: it, the model, and its door.
fn mind_beside(
    root: &std::path::Path,
    script: &str,
    clock: Option<&std::path::Path>,
) -> (Running, pai_model_standin::Standin, SocketAddr) {
    let script = pai_model_standin::Script::parse(script).unwrap();
    let token = pai_model_standin::fresh_token().unwrap();
    let at = SocketAddr::from(([127, 0, 0, 1], 0));
    let standin = pai_model_standin::Standin::start_at(script, at, token.clone(), None).unwrap();
    if let Some(clock) = clock {
        standin.follow_clock(clock.to_owned()).unwrap();
    }
    let (key, settings) = (root.join("token"), root.join("second.json"));
    // Whom a line was said to is asked of the same model: the robot's own door goes to the relay.
    let door = root.join("models");
    let line = format!("pai-thought lamp-mind {}\n", standin.base_url());
    std::fs::write(&door, line).unwrap();
    std::fs::write(&key, &token).unwrap();
    // As on a lamp, whose talk has the model's thinking off.
    let reached = serde_json::json!({"llm_base_url": standin.base_url(),
            "deepseek_base_url": standin.base_url(),
            "llm_model": "lamp-mind", "llm_credential_file": key});
    std::fs::write(&settings, reached.to_string()).unwrap();
    for file in [&key, &settings] {
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    // One start at a time: a port found free is another's too until its program has it.
    static STARTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let starting = STARTS.lock().unwrap();
    let listen = free_port();
    let mut mind = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-mind"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.join("bus"))
            .args(["--listen", &listen.to_string(), "--second-config"])
            .arg(&settings)
            // As the product's unit has it.
            .env("PAI_PRIVATE_ROOM", "on")
            .arg("--models")
            .arg(&door)
            .args(clock.iter().flat_map(|clock| {
                let clock = clock.to_str().unwrap();
                ["--clock-file", clock, "--boot-id", BOOT]
            }))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    wait_for_the_door(listen, &mut mind.0);
    drop(starting);
    (mind, standin, listen)
}

fn request_for(case: &serde_json::Value) -> serde_json::Value {
    let root = tempfile::Builder::new()
        .prefix("pms")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let (_mind, standin, _) = mind_beside(
        root.path(),
        r#"{"model": "lamp-mind", "turns": [{"again": true, "first_ms": 10, "say": "[quiet]"}]}"#,
        None,
    );
    let before = standin.asked().len();
    let now = pai_bus::monotonic_us();
    let ask = serde_json::json!({"line": "line-7", "words": case["words"], "who": null,
            "called": {"open": true, "why": "window"}, "start_us": now - 1_500_000,
            "was": {"over": case["over"], "stop_sound": case["stop_sound"], "ended_us": now}});
    let deadline = Instant::now() + Duration::from_secs(10);
    // The door opens a moment before the service does.
    let called = case["for_ms"].as_u64();
    if let Some(for_ms) = called {
        call_without_words(&bus, case, for_ms);
    }
    while called.is_none() {
        let asked = pai_bus::service::Client::new_private(
            &bus,
            pai_msgs::MindHearRequest::SERVICE,
            pai_msgs::MindHearRequest::STEM,
            "voice",
        )
        .and_then(|mut client| client.call("ask-7", &ask, Duration::from_secs(5)));
        if asked.is_ok() {
            break;
        }
        assert!(Instant::now() < deadline, "{case}: {asked:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
    let body = loop {
        if let Some(asked) = standin.asked().get(before) {
            break asked.body.clone();
        }
        assert!(Instant::now() < deadline, "no request for {case}");
        std::thread::sleep(Duration::from_millis(20));
    };
    serde_json::json!({"by": "talker", "case": case, "body": body})
}

/// A person's call that no words came of, as a lamp's programs say it on the bus: by its name
/// (`name/heard`) or a touch, with `for_ms` of speech.
fn call_without_words(bus: &Bus, case: &serde_json::Value, for_ms: u64) {
    use pai_msgs::{HearingLine, NameHeard};
    // The judge, inside the mind, reads both.
    let deadline = Instant::now() + Duration::from_secs(10);
    while bus.subscribers(HearingLine::TOPIC).unwrap().len() < 3
        || bus.subscribers(NameHeard::TOPIC).unwrap().is_empty()
    {
        assert!(Instant::now() < deadline, "the judge never listened");
        std::thread::sleep(Duration::from_millis(20));
    }
    let now = pai_bus::monotonic_us();
    let touched = case["why"] == "touch";
    if !touched {
        let mut names = bus
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        names
            .publish_json(now, &serde_json::json!({"score": 0.98, "ago_ms": for_ms}))
            .unwrap();
        std::thread::sleep(Duration::from_millis(300));
    }
    let mut line = serde_json::json!({"line": "line-7", "final": true, "called": {"open": false},
            "start_us": now - for_ms * 1_000,
            "sound": {"for_ms": for_ms, "over_room_db": case["over_room_db"]}});
    if touched {
        line["opened"] = "touch".into();
    }
    let mut voice = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    voice.publish_json(pai_bus::monotonic_us(), &line).unwrap();
}
