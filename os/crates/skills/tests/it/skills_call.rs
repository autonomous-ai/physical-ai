//! #10709 F4 F5: pai-voice's calls to the skills (a tool call, a made
//! run, a stop) are served on the private `skills/call` as on `call.sock`:
//! the same line in, the same answer out, the same bytes.
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{Duration, Instant},
};

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// pai-skills with one tool skill (`wave`) in a folder of its own under
/// `/tmp` (a socket's whole path has to fit in 103 bytes), every socket
/// peer taken as the voice (`PAI_SKILLS_ANY_ASKER`), and `skills/call`
/// taking this test's own user, as the virtual lamp's container says it.
/// Its bus root and its tools folder, once `call.sock` is bound.
fn start(root: &Path) -> (Running, PathBuf, PathBuf) {
    let skills = root.join("skills");
    let wave = skills.join("wave");
    fs::create_dir_all(&wave).unwrap();
    fs::write(
        wave.join("SKILL.md"),
        "---\nname: wave\ndescription: A test.\n---\n",
    )
    .unwrap();
    fs::write(
        wave.join("skill.toml"),
        "tool = \"wave\"\n[[do]]\nsay = \"Say hello.\"\n[permissions]\nspeak = true\n",
    )
    .unwrap();
    let (bus, tools) = (root.join("bus"), root.join("tools"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env("PAI_SKILLS_ANY_ASKER", "on");
    command.env("LAMPOS_CONTAINER", "1");
    command.env_remove("PAI_LIGHT_REQUESTS");
    command.args([
        "--boot-id".as_ref(),
        "skills-call-test".as_ref(),
        "--dir".as_ref(),
        skills.as_os_str(),
        "--bus-root".as_ref(),
        bus.as_os_str(),
        "--actions-socket".as_ref(),
        root.join("actions.sock").as_os_str(),
        "--mood-socket".as_ref(),
        root.join("mood.sock").as_os_str(),
        "--tools-dir".as_ref(),
        tools.as_os_str(),
    ]);
    let running = Running(command.spawn().unwrap());
    let deadline = Instant::now() + Duration::from_secs(20);
    while !tools.join("call.sock").exists() {
        assert!(Instant::now() < deadline, "no call socket");
        std::thread::sleep(Duration::from_millis(50));
    }
    // `skills/call` is bound a moment after the socket.
    let stop = json!({"op": "cancel", "skill": "wave"});
    while on_bus(&bus, &stop, Duration::from_secs(1)).is_none() {
        assert!(Instant::now() < deadline, "no skills/call");
        std::thread::sleep(Duration::from_millis(50));
    }
    (running, bus, tools)
}

/// `line` on `call.sock` in `tools`, its answer line as written. A line past
/// the socket's bound is answered at the bound and the socket closed while
/// it is still being written, so a failed write still reads the answer
/// already sent (Reviewer 1's race on #12219: the write failed, and the
/// answer was taken for none).
fn on_socket(tools: &Path, line: &Value) -> Option<String> {
    let mut stream = UnixStream::connect(tools.join("call.sock")).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let _ = writeln!(stream, "{line}");
    let mut answer = String::new();
    BufReader::new(&stream).read_line(&mut answer).ok()?;
    let answer = answer.trim_end();
    (!answer.is_empty()).then(|| answer.to_owned())
}

/// The voice's caller of `skills/call` at `bus` made, as `make_soon` makes
/// it when the voice first reads the skills' tools: how long that took.
fn make(bus: &Path) -> Duration {
    use pai_ipc::skills_call::{SERVER, SKILLS_CALL, SKILLS_CALL_TYPE};
    let began = Instant::now();
    let within = Duration::from_secs(5);
    pai_ipc::private_call::make(bus, SKILLS_CALL, SKILLS_CALL_TYPE, SERVER, "voice", within)
        .unwrap();
    began.elapsed()
}

/// `line` on `skills/call` at `bus`, as the voice asks it, with the voice's
/// 8,192-byte answer bound.
fn on_bus(bus: &Path, line: &Value, within: Duration) -> Option<Value> {
    pai_ipc::skills_call::ask(bus, line, within, 8_192)
}

#[test]
fn the_voices_calls_are_answered_on_skills_call_as_on_its_socket() {
    let dir = tempfile::Builder::new()
        .prefix("sc")
        .tempdir_in("/tmp")
        .unwrap();
    let (_running, bus, tools) = start(dir.path());
    // A tool call through the main loop, a made run refused, a stop with
    // no run, and a call the socket cuts at its bound: each line's answer,
    // byte for byte.
    let long = "x".repeat(8_200);
    // The socket's answer to the cut line, kept to compare the bus's cut with.
    let mut cut = None;
    for line in [
        json!({"op": "call", "name": "no_such_tool", "args": {}, "spoken_ask": false}),
        json!({"op": "run", "skill": "no-such-made", "spoken_ask": true}),
        json!({"op": "cancel", "skill": "wave"}),
        json!({"op": "call", "name": "wave", "args": {"long": long}}),
    ] {
        let socket = on_socket(&tools, &line).expect("the socket's answer");
        let bus = on_bus(&bus, &line, Duration::from_secs(5)).expect("skills/call's answer");
        assert_eq!(bus.to_string(), socket, "{}", line["op"]);
        if line["args"]["long"].is_string() {
            cut = Some(socket);
        }
    }
    // A call past the bus's 60,000-byte message is the socket's cut line
    // too, in the same words (a Mac's socket may refuse so long a write, so
    // the cut line's answer above is the socket's, asked once).
    let past = json!({"op": "call", "name": "wave", "args": {"long": "x".repeat(70_000)}});
    let bus_cut = on_bus(&bus, &past, Duration::from_secs(5)).expect("skills/call's answer");
    assert_eq!(Some(bus_cut.to_string()), cut);
    assert_eq!(bus_cut["error"], "My skills did not answer in time.");
    // pai-skills' own cut: a body over the line bound sent whole (not as
    // the voice sends it) is answered in the same words.
    let whole = pai_ipc::private_call::ask(
        &bus,
        pai_ipc::skills_call::SKILLS_CALL,
        pai_ipc::skills_call::SKILLS_CALL_TYPE,
        pai_ipc::skills_call::SERVER,
        "voice",
        &json!({"op": "call", "name": "wave", "args": {"long": long}}),
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(Some(whole.to_string()), cut);
    // The requested audio's own ops stay on the socket: refused here, and
    // taken on `call.sock` (whatever it says of this made-up one).
    let audio = json!({"op": "audio_authorize", "offer": "none"});
    let refused = on_bus(&bus, &audio, Duration::from_secs(5)).unwrap();
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(
        refused["error"].as_str().unwrap().contains("call.sock"),
        "{refused}"
    );
    let socket = on_socket(&tools, &audio).expect("the socket's answer");
    assert!(!socket.contains("call.sock alone"), "{socket}");
    // The voice's tool call runs.
    let waved = on_bus(
        &bus,
        &json!({"op": "call", "name": "wave", "args": {}, "spoken_ask": true}),
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(waved["ok"], true, "{waved}");
}

/// The figures for the PR (rule 7): a voice's call as it waits today
/// (`call.sock`) and on `skills/call`, with pai-skills up, and with none
/// there (never started, and killed with its sockets left). Run with
/// `--ignored --nocapture`.
#[test]
#[ignore]
fn skills_call_timing() {
    const N: usize = 300;
    let line = json!({"op": "call", "name": "no_such_tool", "args": {}, "spoken_ask": false});
    let figures = |name: &str, mut each: Box<dyn FnMut() -> bool + '_>| {
        let mut took: Vec<Duration> = (0..N)
            .map(|_| {
                let began = Instant::now();
                assert!(each(), "{name}");
                began.elapsed()
            })
            .collect();
        took.sort();
        eprintln!(
            "{name}: n={N} p50={:?} p90={:?} p99={:?} max={:?}",
            took[N / 2],
            took[N * 9 / 10],
            took[N * 99 / 100],
            took[N - 1]
        );
    };
    let dir = tempfile::Builder::new()
        .prefix("st")
        .tempdir_in("/tmp")
        .unwrap();
    // The voice's caller is made off the turn (`skills_call::make_soon`, as
    // the voice first reads the skills' tools): its time, here first on this
    // bus, then on ten fresh ones (one caller a bus and service a process).
    eprintln!(
        "the voice's caller made, first in this process: {:?}",
        make(&dir.path().join("bus"))
    );
    let fresh: Vec<_> = (0..10)
        .map(|_| {
            let root = tempfile::Builder::new()
                .prefix("sm")
                .tempdir_in("/tmp")
                .unwrap();
            make(root.path())
        })
        .collect();
    eprintln!("the voice's caller made, ten fresh buses: {fresh:?}");
    let (running, bus, tools) = start(dir.path());
    let first = Instant::now();
    on_bus(&bus, &line, Duration::from_secs(5)).unwrap();
    eprintln!("skills/call, the first call: {:?}", first.elapsed());
    for _ in 0..20 {
        on_socket(&tools, &line).unwrap();
        on_bus(&bus, &line, Duration::from_secs(5)).unwrap();
    }
    figures(
        "healthy, call.sock",
        Box::new(|| on_socket(&tools, &line).is_some()),
    );
    figures(
        "healthy, skills/call",
        Box::new(|| on_bus(&bus, &line, Duration::from_millis(1_500)).is_some()),
    );
    drop(running);
    std::thread::sleep(Duration::from_millis(200));
    figures(
        "killed, call.sock",
        Box::new(|| on_socket(&tools, &line).is_none()),
    );
    figures(
        "killed, skills/call",
        Box::new(|| on_bus(&bus, &line, Duration::from_millis(1_500)).is_none()),
    );
    let none = tempfile::Builder::new()
        .prefix("sn")
        .tempdir_in("/tmp")
        .unwrap();
    eprintln!(
        "never started, skills/call, the voice's caller made: {:?}",
        make(none.path())
    );
    figures(
        "never started, call.sock",
        Box::new(|| on_socket(none.path(), &line).is_none()),
    );
    figures(
        "never started, skills/call",
        Box::new(|| on_bus(none.path(), &line, Duration::from_millis(1_500)).is_none()),
    );
}
