//! The real `pai-mind` on the scripted desk's clock (`--clock-file`, `--boot-id`), with the
//! scripted model following the same clock, as the virtual lamp's scenes run it (#11907, #11923).
//!
//! Off Linux only: on Linux the chat door takes the voice's unit alone, and a test runner that
//! runs inside a systemd service (CI's) is refused, as it should be.
#![cfg(not(target_os = "linux"))]
use pai_bus::{Bus, Declaration, Kind};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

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

/// The answer's words, joined from the pieces they came in.
fn words(answer: &str) -> String {
    answer
        .lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .filter_map(|data| serde_json::from_str::<serde_json::Value>(data).ok())
        .filter_map(|chunk| {
            chunk["choices"][0]["delta"]["content"]
                .as_str()
                .map(str::to_owned)
        })
        .collect()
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

    // The scripted model, following the same clock.
    let script = pai_model_standin::Script::parse(
        r#"{"model": "lamp-mind", "turns": [{"again": true, "first_ms": 50, "say": "I am standing."}]}"#,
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
            .args(["--login-callers", "--no-thinking"])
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
    assert_eq!(words(&answer), "I am standing.", "{answer}");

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

/// On the desk's clock, a move the mind asks reaches the body with its claim on the host's clock
/// (the kernel's boot id and the host's monotonic time), as `pai-body` judges a claim on its own
/// clock and runs on the host's: never the scene's id, which the body would refuse (Reviewer 4's
/// HOLD on #11948).
#[test]
fn on_the_desks_clock_a_move_is_claimed_on_the_hosts_clock() {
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
    // The body, as the kernel would name the mind (off Linux, a test names it).
    let host = Bus::new(root.path().join("bus")).unwrap();
    let mut body = Server::bind_for_test(
        &host,
        "body/move",
        "pai_msgs/BodyMove",
        "body",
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
            {"when": "nod", "first_ms": 50, "say": "", "calls": [{"name": "move", "arguments": {"move": "nod"}}]},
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
            .args(["--login-callers", "--no-thinking"])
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
        asked = body.recv(Duration::from_millis(100)).unwrap();
        assert!(mind.0.try_wait().unwrap().is_none(), "pai-mind ended");
    }
    let asked = asked.expect("the mind asked the body to move");
    let claim = asked.body["claim"].clone();
    body.reply(asked, Ok(serde_json::json!({"accepted": true})))
        .unwrap();
    let host_boot = pai_bus::kernel_boot_id().unwrap_or("host");
    assert_eq!(claim["clock_id"], host_boot, "{claim}");
    let until = claim["until_us"].as_u64().unwrap();
    let now = pai_bus::monotonic_us();
    assert!(
        until > now && until < now + ahead,
        "on the host's clock: {until} against {now}"
    );
    let _ = asker.join();
}

/// The thinking half ends (here a topic it can't open), and the lamp goes on answering; once it can
/// think again it does, with nobody starting the program again (Reviewer 1's HOLD, c8035773412).
#[test]
fn a_line_is_answered_while_the_thinking_half_is_down_and_it_comes_back() {
    let root = tempfile::Builder::new()
        .prefix("pmd")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path().join("bus")).unwrap();
    // A file where the topic's folder goes: the rest thread has begun by then, and what it says
    // on `mood/state` has one writer after the thinking begins again too.
    let topic = root.path().join("bus/thought/attends");
    std::fs::create_dir_all(topic.parent().unwrap()).unwrap();
    std::fs::write(&topic, "").unwrap();
    let record = "seeing: a man at the desk\nlistening: nothing\npeople: one\nmood: calm\n\
awareness: he is busy\nthought: let him work\nhabits: none\naction selection: a glance\n\
learning: none yet\nactions:\n- body: glance {\"at\": \"face\"}\n";
    let script = pai_model_standin::Script::parse(
        &serde_json::json!({"turns": [
            {"when": "are you standing", "again": true, "first_ms": 10, "say": "I am standing."},
            {"again": true, "first_ms": 10, "every_ms": 1, "say": record}]})
        .to_string(),
    )
    .unwrap();
    let standin = pai_model_standin::Standin::start(script).unwrap();
    let write = |name: &str, text: &str| {
        let path = root.path().join(name);
        std::fs::write(&path, text).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        path
    };
    let key = write("key", standin.token());
    let settings = serde_json::json!({"llm_base_url": standin.base_url(), "llm_model": "lamp-mind",
        "llm_credential_file": key});
    let settings = write("second.json", &settings.to_string());
    let models = write("models", "pai-thought qwen/qwen4-35b-a3b\n");
    let mut steps = bus
        .subscribe_typed("thought/step", "test", "pai_msgs/ThoughtStep")
        .unwrap();
    let mut world = bus
        .publisher_declared(
            "world/state",
            &Declaration::new("pai_msgs/WorldState", 1, Kind::Latest),
            "world",
        )
        .unwrap();
    let listen = free_port();
    let mut mind = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-mind"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path().join("bus"))
            .args(["--listen", &listen.to_string(), "--second-config"])
            .arg(&settings)
            .arg("--models")
            .arg(&models)
            .arg("--login-callers")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_for_the_door(listen, &mut mind.0);
    // The journal, read as it comes: why the thinking ended.
    let journal = std::io::BufReader::new(mind.0.stderr.take().unwrap());
    let (said, why) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        use std::io::BufRead;
        for line in journal.lines().map_while(Result::ok) {
            let _ = said.send(line);
        }
    });
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let line = why
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("the journal says why the thinking ended");
        if line.contains("its thinking ended") {
            assert!(line.contains("thought/attends"), "{line}");
            break;
        }
    }
    let answer = say(listen, "are you standing?").expect("an answer");
    assert_eq!(words(&answer), "I am standing.", "{answer}");
    assert!(answer.contains("[DONE]"), "{answer}");
    assert!(steps.recv(Duration::ZERO).unwrap().is_none(), "it stepped");

    std::fs::remove_file(&topic).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    let picture = serde_json::json!({"people_in_view": 1, "privacy": "unknown"});
    while steps.recv(Duration::from_millis(100)).unwrap().is_none() {
        assert!(mind.0.try_wait().unwrap().is_none(), "pai-mind ended");
        assert!(
            Instant::now() < deadline,
            "it never thought again: {:#?}",
            why.try_iter().collect::<Vec<_>>()
        );
        world
            .publish_json(pai_bus::monotonic_us(), &picture)
            .unwrap();
    }
    assert_eq!(
        bus.publishers("mood/state").unwrap().len(),
        1,
        "the first thinking's rest thread ended with it"
    );
}
