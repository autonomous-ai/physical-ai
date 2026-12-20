//! Brain v3: `pai-actions` obeys `gate/hold` (`src/gate.rs`). An act the
//! gate holds is not started: its caller is answered `held`, and its
//! `robot/outcome` is `dropped` with `by` the gate. This test's process is
//! no person's unit, so its asks are the lamp's.
use pai_bus::Bus;
use pai_msgs::{GateHold, RobotOutcome, Went};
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
fn an_act_the_gate_holds_is_dropped_by_the_gate_and_not_started() {
    let root = tempfile::Builder::new()
        .prefix("agh-")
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
    let mut gate = bus
        .publisher_declared(GateHold::TOPIC, &GateHold::declaration(), "gate")
        .unwrap();
    let hold = |scopes: &[&str]| GateHold {
        scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
        why: (!scopes.is_empty()).then(|| "asleep".to_owned()),
    };
    gate.publish_json(bus.now().monotonic_us, &hold(&["all"]))
        .unwrap();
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
            .stderr(Stdio::null())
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
    let raw = || fs::read_to_string(root.path().join("raw")).unwrap();
    // Held: answered `held`, the volume untouched.
    let reply = ask(
        &socket,
        json!({"op": "call", "name": "volume_up", "args": {}, "id": "ask-1", "cause": "i.1"}),
    );
    assert_eq!(
        (reply["ok"].clone(), reply["code"].clone()),
        (json!(false), json!("held")),
        "{reply}"
    );
    assert_eq!(raw().trim(), "50");
    // A `safety` claim that isn't a live warning from the part that warns is
    // held as any ask is: expired, on another clock, incomplete, or live but
    // from another caller (this test is not pai-skills). The mixer stays put.
    let boot = pai_bus::kernel_boot_id().unwrap_or("no boot id");
    let ahead = pai_ipc::monotonic_us() + 2_000_000;
    let safety = |id: &str, claim: Value| json!({"op": "call", "name": "volume_up", "args": {}, "id": id, "claim": claim});
    for ask_safety in [
        safety(
            "ask-w1",
            json!({"source": "skill:smoky-air", "priority": "safety",
            "clock_id": boot, "until_us": 1}),
        ),
        safety(
            "ask-w2",
            json!({"source": "skill:smoky-air", "priority": "safety",
            "clock_id": "another boot", "until_us": ahead}),
        ),
        safety("ask-w3", json!({"priority": "safety"})),
        safety(
            "ask-w4",
            json!({"source": "skill:smoky-air", "priority": "safety",
            "clock_id": boot, "until_us": ahead}),
        ),
    ] {
        let reply = ask(&socket, ask_safety);
        assert_eq!(reply["code"], "held", "{reply}");
    }
    assert_eq!(raw().trim(), "50");
    // `own` holds only an ask that says it is the idle life's.
    gate.publish_json(bus.now().monotonic_us, &hold(&["own"]))
        .unwrap();
    let idle = json!({"op": "call", "name": "volume_up", "args": {}, "id": "ask-2",
        "claim": {"source": "skill:idle", "priority": "idle", "clock_id": "c", "until_us": 1}});
    assert_eq!(ask(&socket, idle)["code"], "held");
    let owed = json!({"op": "call", "name": "volume_up", "args": {}, "id": "ask-3",
        "claim": {"source": "skill:reminders", "priority": "skill", "clock_id": "c", "until_us": 1}});
    assert_eq!(ask(&socket, owed)["ok"], true);
    // Let go: as before.
    gate.publish_json(bus.now().monotonic_us, &hold(&[]))
        .unwrap();
    let reply = ask(
        &socket,
        json!({"op": "call", "name": "volume_up", "args": {}, "id": "ask-4"}),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let mut outcomes = Vec::new();
    let until = Instant::now() + Duration::from_secs(5);
    while outcomes.len() < 8 && Instant::now() < until {
        if let Some(message) = told.recv(Duration::from_millis(100)).unwrap() {
            outcomes.push(message.parse::<RobotOutcome>().unwrap());
        }
    }
    let ended: Vec<(&str, Went, Option<&str>, Option<&str>)> = outcomes
        .iter()
        .map(|o| (o.ask.as_str(), o.outcome, o.why.as_deref(), o.by.as_deref()))
        .collect();
    assert_eq!(
        ended,
        [
            ("ask-1", Went::Dropped, Some("held"), Some("pai-gate")),
            ("ask-w1", Went::Dropped, Some("held"), Some("pai-gate")),
            ("ask-w2", Went::Dropped, Some("held"), Some("pai-gate")),
            ("ask-w3", Went::Dropped, Some("held"), Some("pai-gate")),
            ("ask-w4", Went::Dropped, Some("held"), Some("pai-gate")),
            ("ask-2", Went::Dropped, Some("held"), Some("pai-gate")),
            ("ask-3", Went::Did, None, None),
            ("ask-4", Went::Did, None, None),
        ]
    );
    assert!(outcomes.iter().all(|o| o.check().is_ok()));
}
