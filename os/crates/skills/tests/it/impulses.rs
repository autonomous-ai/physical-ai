//! Brain v3's impulses, through the program: the shipped Reminders skill,
//! with a reminder due and the room quiet, raises an owed impulse on
//! `skills/impulses` and says nothing by itself: the choice lets it through.
use pai_bus::{Bus, Kind};
use pai_msgs::{ClockStamp, Faces, GateHold, ScheduleDue, ScheduleNotice, VoiceState};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixListener,
    path::Path,
    process::{Child, Command},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

fn hold(scope: &str) -> GateHold {
    GateHold {
        scopes: vec![scope.into()],
        why: Some("asleep".into()),
    }
}

#[test]
fn a_due_reminder_raises_an_owed_impulse_and_says_nothing_by_itself() {
    let dir = tempfile::Builder::new()
        .prefix("im")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    let skills = root.join("skills");
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills/reminders");
    copy(&shipped, &skills.join("reminders"));

    // Any say asked is recorded, and answered spoken.
    let says = Arc::new(Mutex::new(Vec::<String>::new()));
    let listener = UnixListener::bind(root.join("say.sock")).unwrap();
    {
        let says = says.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut line = String::new();
                if BufReader::new(&stream).read_line(&mut line).is_ok() {
                    says.lock().unwrap().push(line);
                    // A say takes a moment, as the voice's does.
                    thread::sleep(Duration::from_millis(500));
                    let _ = writeln!(&stream, "{}", json!({"outcome": "spoken"}));
                }
            }
        });
    }

    let bus = Bus::new(root.join("bus")).unwrap();
    let mut impulses = bus.subscribe("skills/impulses", "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env_remove("PAI_LIGHT_REQUESTS");
    // As the virtual lamp's container says it: no unit names this test's
    // processes, so skills/run takes pai-skills' own user (on Linux too).
    command.env("LAMPOS_CONTAINER", "1");
    command.args([
        "--boot-id".as_ref(),
        "impulses-test".as_ref(),
        "--dir".as_ref(),
        skills.as_os_str(),
        "--bus-root".as_ref(),
        root.join("bus").as_os_str(),
        "--actions-socket".as_ref(),
        root.join("actions.sock").as_os_str(),
        "--mood-socket".as_ref(),
        root.join("mood.sock").as_os_str(),
        "--say-socket".as_ref(),
        root.join("say.sock").as_os_str(),
    ]);
    let _running = Running(command.spawn().unwrap());
    thread::sleep(Duration::from_millis(500));

    let mut due = bus
        .publisher_declared(ScheduleDue::TOPIC, &ScheduleDue::declaration(), "schedule")
        .unwrap();
    let mut voice = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let mut faces = bus
        .publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")
        .unwrap();
    assert_eq!(ScheduleDue::declaration().kind, Kind::Latest);

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut raised: Option<Value> = None;
    let mut sequence = 0;
    while Instant::now() < deadline && raised.is_none() {
        sequence += 1;
        let now = pai_bus::monotonic_us();
        let report = ScheduleDue {
            stamp: ClockStamp {
                clock_id: "schedule".into(),
                at_us: now,
                sequence,
            },
            store_id: "0123456789abcdef0123456789abcdef".into(),
            revision: 3,
            enabled: true,
            ready: true,
            pending: 1,
            waiting_for_clock: 0,
            oldest: Some(ScheduleNotice {
                id: 188,
                delivery: 1,
                due_unix_ms: 1_792_130_400_000,
                late_by_ms: None,
                late: false,
            }),
        };
        faces
            .publish_json(
                now,
                &json!({"faces": [{"id": "a1", "xmin": 0.25, "ymin": 0.25, "xmax": 0.75, "ymax": 0.5, "confidence": 0.9}]}),
            )
            .unwrap();
        voice
            .publish_json(now, &json!({"state": "resting"}))
            .unwrap();
        due.publish_json(now, &report).unwrap();
        let wait_until = Instant::now() + Duration::from_millis(500);
        while Instant::now() < wait_until {
            if let Ok(Some(message)) = impulses.recv(Duration::from_millis(50)) {
                let value: Value = serde_json::from_slice(&message.payload).unwrap();
                if value["impulses"]
                    .as_array()
                    .is_some_and(|list| !list.is_empty())
                {
                    raised = Some(value);
                    break;
                }
            }
        }
    }
    let raised = raised.expect("an impulse on skills/impulses");
    let impulse = &raised["impulses"][0];
    assert_eq!(impulse["skill"], "reminders");
    assert_eq!(impulse["kind"], "owed");
    assert_eq!(impulse["words"], true);
    // No words on the topic (contract 0.3): plain is a bool.
    assert_eq!(impulse["plain"], true);
    // Renewed each second while raised.
    let again = impulses
        .recv(Duration::from_millis(1_500))
        .unwrap()
        .expect("renewed");
    let again: Value = serde_json::from_slice(&again.payload).unwrap();
    assert_eq!(again["impulses"][0]["id"], impulse["id"]);
    // Nothing said by its own timer.
    thread::sleep(Duration::from_millis(500));
    assert!(
        says.lock().unwrap().is_empty(),
        "{:?}",
        says.lock().unwrap()
    );

    // The choice's go for its plain way: the skill's own run, the look and
    // the voice's own reminder (`from: schedule`), so the voice is its one
    // speaker; then its outcome, the impulse as its cause, and the impulse
    // let go once said.
    let id = impulse["id"].as_str().unwrap().to_owned();
    let mut outcomes = bus.subscribe("robot/outcome", "check").unwrap();
    let mut client =
        pai_bus::service::Client::new_private(&bus, "skills/run", "pai_msgs/SkillsRun", "test")
            .unwrap();
    let claim = |until_us: u64| {
        json!({"source": "policy", "priority": "skill",
               "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"), "until_us": until_us})
    };
    let ask = |client: &mut pai_bus::service::Client, call: &str, claim: Value| {
        client
            .call(
                call,
                &json!({"id": call, "cause": id, "claim": claim, "skill": "reminders",
                        "impulse": id, "args": {"plain": true}}),
                Duration::from_secs(3),
            )
            .unwrap()
    };
    // A lapsed claim runs nothing.
    let refused = ask(&mut client, "choice-t-1", claim(1));
    assert_eq!(refused["accepted"], false, "{refused}");
    assert_eq!(refused["why"], "claim_lapsed");
    // The gate holds all of the lamp's own: what is owed still goes.
    let mut gate = bus
        .publisher_declared(GateHold::TOPIC, &GateHold::declaration(), "gate")
        .unwrap();
    gate.publish_json(pai_bus::monotonic_us(), &hold("all"))
        .unwrap();
    let asked_at = Instant::now();
    let answer = ask(
        &mut client,
        "choice-t-2",
        claim(pai_bus::monotonic_us() + 10_000_000),
    );
    assert_eq!(answer["accepted"], true, "{answer}");
    // Answered at once: the ask wakes the program's loop (on a lamp the
    // loop otherwise looks every 250 ms at most).
    let took = asked_at.elapsed();
    eprintln!("skills/run answered in {took:?}");
    assert!(took < Duration::from_millis(200), "{took:?}");
    // A second ask while its run is under way starts nothing.
    let again = ask(
        &mut client,
        "choice-t-3",
        claim(pai_bus::monotonic_us() + 10_000_000),
    );
    assert_eq!(again["why"], "under_way", "{again}");
    let outcome = loop {
        let message = outcomes
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("an outcome");
        let outcome: Value = serde_json::from_slice(&message.payload).unwrap();
        if outcome["who"] == "skills" {
            break outcome;
        }
    };
    assert_eq!(outcome["ask"], "choice-t-2");
    assert_eq!(outcome["cause"], id.as_str());
    assert_eq!(outcome["what"], "say");
    assert_eq!(outcome["outcome"], "did");
    let asked: Vec<Value> = says
        .lock()
        .unwrap()
        .iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["from"], "schedule");
    // Said: the impulse is let go.
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let message = impulses
            .recv(Duration::from_millis(500))
            .unwrap()
            .expect("impulses");
        let value: Value = serde_json::from_slice(&message.payload).unwrap();
        if value["impulses"]
            .as_array()
            .is_some_and(|list| list.is_empty())
        {
            break;
        }
        assert!(Instant::now() < deadline, "still raised: {value}");
    }
}

/// `skills/run` asks the gate before it takes an ask: the lamp's own is
/// refused `held`, again and again and never `under_way`, so no ask is left
/// open for a run never made; a person's, by its claim, runs.
#[test]
fn a_held_skills_run_is_refused_and_leaves_no_ask_open() {
    let dir = tempfile::Builder::new()
        .prefix("ih")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    let skills = root.join("skills");
    let wave = skills.join("small-wave");
    fs::create_dir_all(&wave).unwrap();
    fs::write(
        wave.join("SKILL.md"),
        "---\nname: small-wave\ndescription: A small nod.\n---\n",
    )
    .unwrap();
    fs::write(
        wave.join("skill.toml"),
        "[trigger]\ntopic = \"fixture/state\"\nfield = \"ready\"\nequals = true\n\
         [ask]\npolicy = \"nudge\"\n\
         [[do]]\nbody = { gesture = \"nod\" }\n\
         [permissions]\ntopics = [\"fixture/state\"]\nbody = true\n",
    )
    .unwrap();
    let bus = Bus::new(root.join("bus")).unwrap();
    let mut gate = bus
        .publisher_declared(GateHold::TOPIC, &GateHold::declaration(), "gate")
        .unwrap();
    let mut outcomes = bus.subscribe("robot/outcome", "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env_remove("PAI_LIGHT_REQUESTS");
    command.env("LAMPOS_CONTAINER", "1");
    command.args([
        "--boot-id".as_ref(),
        "impulses-held".as_ref(),
        "--dir".as_ref(),
        skills.as_os_str(),
        "--bus-root".as_ref(),
        root.join("bus").as_os_str(),
        "--actions-socket".as_ref(),
        root.join("actions.sock").as_os_str(),
        "--mood-socket".as_ref(),
        root.join("mood.sock").as_os_str(),
        "--say-socket".as_ref(),
        root.join("say.sock").as_os_str(),
    ]);
    let _running = Running(command.spawn().unwrap());

    let mut ask = |call: &str, priority: &str| {
        // The service is there once the program is.
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            gate.publish_json(pai_bus::monotonic_us(), &hold("own"))
                .unwrap();
            let claim = json!({"source": "check", "priority": priority,
                "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                "until_us": pai_bus::monotonic_us() + 10_000_000});
            let body = json!({"id": call, "cause": "line-1", "claim": claim,
                "skill": "small-wave", "impulse": null, "args": {}});
            let answer: Result<Value, _> = pai_bus::service::Client::new_private(
                &bus,
                "skills/run",
                "pai_msgs/SkillsRun",
                "test",
            )
            .and_then(|mut client| client.call(call, &body, Duration::from_secs(3)));
            match answer {
                Ok(answer) => return answer,
                Err(error) => assert!(Instant::now() < deadline, "{error}"),
            }
            thread::sleep(Duration::from_millis(100));
        }
    };
    for call in ["own-1", "own-2"] {
        let answer = ask(call, "skill");
        assert_eq!(answer["accepted"], false, "{answer}");
        assert_eq!(answer["why"], "held", "{answer}");
    }
    let answer = ask("person-1", "person");
    assert_eq!(answer["accepted"], true, "{answer}");
    loop {
        let message = outcomes
            .recv(Duration::from_secs(10))
            .unwrap()
            .expect("the person's run ends with its outcome");
        let outcome: Value = serde_json::from_slice(&message.payload).unwrap();
        assert!(
            outcome["ask"] != "own-1" && outcome["ask"] != "own-2",
            "{outcome}"
        );
        if outcome["ask"] == "person-1" {
            assert_eq!(outcome["cause"], "line-1");
            break;
        }
    }
}
