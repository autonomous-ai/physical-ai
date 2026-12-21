//! Brain v3, piece 1: `pai-actions` ends each act with its own
//! `robot/outcome` (`pai_ipc::robot_outcome`), the ask's ids carried, and a
//! read ends with none.
use pai_bus::Bus;
use pai_msgs::{Actor, RobotOutcome, Went};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::{fs::PermissionsExt, net::UnixStream},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn ask(socket: &std::path::Path, request: Value) -> Value {
    let mut stream = UnixStream::connect(socket).unwrap();
    stream.write_all(format!("{request}\n").as_bytes()).unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

#[test]
fn each_act_ends_with_its_own_outcome_and_a_read_with_none() {
    let root = tempfile::Builder::new()
        .prefix("aro-")
        .tempdir_in("/tmp")
        .unwrap();
    let bin = root.path().join("bin");
    let runtime = root.path().join("run");
    fs::create_dir(&bin).unwrap();
    fs::write(root.path().join("raw"), "50\n").unwrap();
    // A mixer of its own, as `volume_evidence.rs` has.
    let script = bin.join("amixer");
    fs::write(
        &script,
        r##"#!/bin/sh
if [ "$3" = sget ]; then
    read -r raw < "$MIXER_RAW"
    printf '[%s%%]\n' "$raw"
else
    printf '%s\n' "${6%\%}" > "$MIXER_RAW"
fi
"##,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut told = bus
        .subscribe_typed(RobotOutcome::TOPIC, "t", RobotOutcome::TYPE)
        .unwrap();
    let mut child = Process(
        Command::new(env!("CARGO_BIN_EXE_pai-actions"))
            .args([
                "--dir",
                runtime.to_str().unwrap(),
                "--bus-root",
                bus.root().to_str().unwrap(),
                "--mixer-card",
                "fixture",
                "--mixer-control",
                "Speaker",
            ])
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("MIXER_RAW", root.path().join("raw"))
            .env("PAI_OUTPUT_CAPS", "off")
            .env("PAI_REQUESTED_AUDIO", "off")
            .env("PAI_SCHEDULE_TOOLS", "off")
            .stdout(Stdio::null())
            .stderr(fs::File::create(root.path().join("journal")).unwrap())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !runtime.join("ready").exists() {
        assert!(child.0.try_wait().unwrap().is_none(), "actions ended");
        assert!(Instant::now() < deadline, "actions never ready");
        std::thread::sleep(Duration::from_millis(5));
    }
    let socket = runtime.join("call.sock");
    // An act, with the contract's ask id and cause.
    let reply = ask(
        &socket,
        json!({"op": "call", "name": "volume_up", "args": {}, "id": "ask-7", "cause": "line.3"}),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    // A read: no act.
    ask(
        &socket,
        json!({"op": "call", "name": "volume_level", "args": {}}),
    );
    // An act it doesn't know: dropped, with a new id of its own.
    ask(
        &socket,
        json!({"op": "call", "name": "fly_away", "args": {}}),
    );
    let mut outcomes = Vec::new();
    let until = Instant::now() + Duration::from_secs(5);
    while outcomes.len() < 2 && Instant::now() < until {
        if let Some(message) = told.recv(Duration::from_millis(100)).unwrap() {
            assert_eq!(message.header.source, "actions");
            outcomes.push(message.parse::<RobotOutcome>().unwrap());
        }
    }
    // Nothing more comes: the read said none.
    assert!(told.recv(Duration::from_millis(300)).unwrap().is_none());
    assert_eq!(outcomes.len(), 2, "{outcomes:?}");
    let up = &outcomes[0];
    assert_eq!(
        (
            up.ask.as_str(),
            up.cause.as_deref(),
            up.who,
            up.what.as_str(),
            up.outcome
        ),
        (
            "ask-7",
            Some("line.3"),
            Actor::Actions,
            "volume_up",
            Went::Did
        )
    );
    assert!(up.by.is_none() && up.why.is_none());
    assert!(up.check().is_ok());
    let unknown = &outcomes[1];
    assert_eq!(
        (
            unknown.who,
            unknown.what.as_str(),
            unknown.outcome,
            unknown.why.as_deref()
        ),
        (
            Actor::Actions,
            "unknown",
            Went::Dropped,
            Some("unknown_operation")
        )
    );
    assert!(unknown.ask.starts_with("actions."), "{}", unknown.ask);
    assert_eq!(unknown.cause, None);
    // Its journal says the teller started, and its first outcome once (the
    // PM's 12:00 data flow on build 10, item 4: an event leaves no publisher
    // in `pai-bus info` between acts).
    let journal_path = root.path().join("journal");
    let wanted = "robot/outcome: the first said: actions volume_up did,";
    let until = Instant::now() + Duration::from_secs(2);
    let mut journal = fs::read_to_string(&journal_path).unwrap();
    while !journal.contains(wanted) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
        journal = fs::read_to_string(&journal_path).unwrap();
    }
    let started: Vec<&str> = journal
        .lines()
        .filter(|line| {
            line.starts_with(
                "robot/outcome: actions tells its own outcomes as actions, ids actions.",
            )
        })
        .collect();
    assert_eq!(started.len(), 1, "{journal}");
    assert!(started[0].ends_with(".N, on the host's clock"), "{journal}");
    assert_eq!(
        journal.matches("robot/outcome: the first said:").count(),
        1,
        "{journal}"
    );
    assert!(journal.contains(wanted), "{journal}");
}
