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

/// Waits until the program's loop has started. Until then it answers an ask `busy`, and still
/// takes it, so the wait asks for a skill it doesn't have, on the host's clock.
fn wait_until_started(host: &Bus) {
    let deadline = Instant::now() + Duration::from_secs(20);
    for attempt in 0.. {
        let body = json!({"id": "warm", "cause": "warm", "skill": "no-such-skill", "impulse": null,
            "claim": {"source": "mind", "priority": "person",
                      "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                      "until_us": pai_bus::monotonic_us() + 10_000_000},
            "args": {}});
        let answer: Result<Value, _> =
            pai_bus::service::Client::new_private(host, "skills/run", "pai_msgs/SkillsRun", "test")
                .and_then(|mut client| {
                    client.call(&format!("warm-{attempt}"), &body, Duration::from_secs(3))
                });
        match answer {
            Ok(answer) if answer["why"] != "busy" => return,
            other => assert!(Instant::now() < deadline, "not started: {other:?}"),
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn hold(scope: &str) -> GateHold {
    GateHold {
        scopes: vec![scope.into()],
        why: Some("asleep".into()),
    }
}

/// The Dec 22 design: the stream picks when a skill runs, and a reminder the person set
/// keeps its own clock. Said once when Schedule says it's due, in its own words (`from:
/// schedule`), with no impulse raised, and never run on another part's word.
#[test]
fn a_due_reminder_is_said_when_due_and_raises_no_impulse() {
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
    let report = |sequence: u64, now: u64| ScheduleDue {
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
    let mut sequence = 0;
    let mut raised = Vec::new();
    while Instant::now() < deadline && says.lock().unwrap().is_empty() {
        sequence += 1;
        let now = pai_bus::monotonic_us();
        faces
            .publish_json(
                now,
                &json!({"faces": [{"id": "a1", "xmin": 0.25, "ymin": 0.25, "xmax": 0.75, "ymax": 0.5, "confidence": 0.9}]}),
            )
            .unwrap();
        voice
            .publish_json(now, &json!({"state": "resting"}))
            .unwrap();
        due.publish_json(now, &report(sequence, now)).unwrap();
        let wait_until = Instant::now() + Duration::from_millis(500);
        while Instant::now() < wait_until {
            if let Ok(Some(message)) = impulses.recv(Duration::from_millis(50)) {
                let value: Value = serde_json::from_slice(&message.payload).unwrap();
                if value["impulses"]
                    .as_array()
                    .is_some_and(|list| !list.is_empty())
                {
                    raised.push(value);
                }
            }
        }
    }
    // The same notice again starts nothing more: said once.
    for _ in 0..3 {
        sequence += 1;
        let now = pai_bus::monotonic_us();
        voice
            .publish_json(now, &json!({"state": "resting"}))
            .unwrap();
        due.publish_json(now, &report(sequence, now)).unwrap();
        thread::sleep(Duration::from_millis(300));
    }
    let asked: Vec<Value> = says
        .lock()
        .unwrap()
        .iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["from"], "schedule");
    assert!(raised.is_empty(), "an impulse raised: {raised:?}");

    // Never on another part's word: the stream's `skills/run` of it is refused.
    let mut client =
        pai_bus::service::Client::new_private(&bus, "skills/run", "pai_msgs/SkillsRun", "test")
            .unwrap();
    let claim = json!({"source": "policy", "priority": "skill",
        "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
        "until_us": pai_bus::monotonic_us() + 10_000_000});
    let answer = client
        .call(
            "stream-t-1",
            &json!({"id": "stream-t-1", "cause": null, "claim": claim, "skill": "reminders",
                    "impulse": null, "args": {}}),
            Duration::from_secs(3),
        )
        .unwrap();
    assert_eq!(answer["accepted"], false, "{answer}");
    assert_eq!(answer["why"], "gone");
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
    wait_until_started(&bus);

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
    // Each held ask ends once, at once, `dropped`, `held`, `by` the gate,
    // and leaves nothing open: the person's run ends with its own.
    let mut held = Vec::new();
    loop {
        let message = outcomes
            .recv(Duration::from_secs(10))
            .unwrap()
            .expect("the person's run ends with its outcome");
        let outcome: Value = serde_json::from_slice(&message.payload).unwrap();
        if outcome["ask"] == "own-1" || outcome["ask"] == "own-2" {
            assert_eq!(outcome["outcome"], "dropped", "{outcome}");
            assert_eq!(outcome["why"], "held", "{outcome}");
            assert_eq!(outcome["by"], "pai-gate", "{outcome}");
            assert_eq!(outcome["cause"], "line-1", "{outcome}");
            held.push(outcome["ask"].clone());
        }
        if outcome["ask"] == "person-1" {
            assert_eq!(outcome["cause"], "line-1");
            break;
        }
    }
    assert_eq!(held, [json!("own-1"), json!("own-2")]);
}

/// `skills/brief` (contract 0.7), through the program: the mind asks a
/// skill's brief and gets its manifest's line; a skill with none gets `{}`;
/// an ask not in the contract's shape is refused.
#[test]
fn the_mind_is_given_a_skills_brief_from_its_manifest() {
    let dir = tempfile::Builder::new()
        .prefix("br")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    let skills = root.join("skills");
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills");
    for skill in ["seen-drink", "reminders"] {
        copy(&shipped.join(skill), &skills.join(skill));
    }
    let manifest: toml::Value =
        toml::from_str(&fs::read_to_string(skills.join("seen-drink/skill.toml")).unwrap()).unwrap();
    let written = manifest["brief"].as_str().unwrap().to_owned();
    assert!(
        pai_msgs::SkillsBriefReply {
            brief: Some(written.clone()),
            skills: Vec::new(),
        }
        .check()
        .is_ok()
    );

    let bus = Bus::new(root.join("bus")).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env_remove("PAI_LIGHT_REQUESTS");
    // As the virtual lamp's container says it: no unit names this test's
    // processes, so skills/brief takes pai-skills' own user (on Linux too).
    command.env("LAMPOS_CONTAINER", "1");
    command.args([
        "--boot-id".as_ref(),
        "brief-test".as_ref(),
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
    wait_until_started(&bus);

    // The service is bound once the program is up: ask until it answers.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut client = loop {
        match pai_bus::service::Client::new_private(
            &bus,
            pai_msgs::SkillsBriefRequest::SERVICE,
            pai_msgs::SkillsBriefRequest::STEM,
            "mind",
        ) {
            Ok(client) => break client,
            Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(100)),
            Err(error) => panic!("skills/brief not served: {error}"),
        }
    };
    // Until the program has bound it, a call finds nobody, and until its
    // loop runs, it answers busy: ask again, each time with a fresh id (a
    // reply is kept by its call's id, so the same id gets the same answer).
    let mut attempt = 0;
    let mut ask = |client: &mut pai_bus::service::Client, id: &str, body: Value| loop {
        attempt += 1;
        match client.call(&format!("{id}-{attempt}"), &body, Duration::from_secs(2)) {
            Err(error)
                if Instant::now() < deadline
                    && (matches!(
                        error.kind(),
                        std::io::ErrorKind::NotFound
                            | std::io::ErrorKind::NotConnected
                            | std::io::ErrorKind::ConnectionRefused
                    ) || error.to_string() == "busy") =>
            {
                thread::sleep(Duration::from_millis(100))
            }
            other => break other,
        }
    };
    let given = ask(&mut client, "b1", json!({"skill": "seen-drink"})).unwrap();
    let reply: pai_msgs::SkillsBriefReply = serde_json::from_value(given).unwrap();
    assert_eq!(reply.brief.as_deref(), Some(written.as_str()));
    assert_eq!(reply.check(), Ok(()));
    // A skill with no brief: none, as `{"brief": null}`.
    let none = ask(&mut client, "b2", json!({"skill": "reminders"})).unwrap();
    assert_eq!(none, json!({"brief": null}));
    // Not the contract's shape: refused.
    assert!(ask(&mut client, "b3", json!({"skill": "Not A Skill"})).is_err());
    assert!(ask(&mut client, "b4", json!({"name": "seen-drink"})).is_err());
    // The stream's list for its opening (contract 0.36): every skill but Reminders (said when
    // due, never asked), what it does in one line, and its steps by name when it has several;
    // a list that names a skill is refused.
    let listed = ask(&mut client, "b5", json!({"skill": "", "all": true})).unwrap();
    let list: pai_msgs::SkillsBriefReply = serde_json::from_value(listed.clone()).unwrap();
    assert_eq!(list.check(), Ok(()));
    assert_eq!(list.brief, None);
    let mut names: Vec<&str> = list.skills.iter().map(|one| one.skill.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["seen-drink"], "{listed}");
    for one in &list.skills {
        assert!(!one.does.is_empty() && !one.does.contains('\n'), "{listed}");
    }
    assert!(
        ask(
            &mut client,
            "b6",
            json!({"skill": "seen-drink", "all": true})
        )
        .is_err()
    );
}

/// A manifest's `brief` is one line of 1 to 300 bytes: a longer one, or one
/// of two lines, keeps the skill from loading, with why.
#[test]
fn a_brief_longer_than_300_bytes_or_of_two_lines_is_refused() {
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills/seen-drink");
    let loaded = pai_skills::load(&shipped).unwrap();
    assert!(loaded.name == "seen-drink");
    for bad in [
        "a".repeat(301),
        "one line\\ntwo lines".to_owned(),
        " ".to_owned(),
    ] {
        let dir = tempfile::Builder::new()
            .prefix("bb")
            .tempdir_in("/tmp")
            .unwrap();
        let skill = dir.path().join("seen-drink");
        copy(&shipped, &skill);
        let file = skill.join("skill.toml");
        let text = fs::read_to_string(&file).unwrap();
        let start = text.find("\nbrief = \"").unwrap() + 1;
        let end = start + text[start..].find('\n').unwrap();
        let text = format!("{}brief = \"{bad}\"{}", &text[..start], &text[end..]);
        fs::write(&file, text).unwrap();
        let error = pai_skills::load(&skill).unwrap_err();
        assert!(error.contains("brief"), "{error}");
    }
}

/// On a scene's clock (`--clock-file`, `--clock-boot-id`, the virtual
/// lamp's `pai-sim scene-clock`): a run `skills/run` asks is told on
/// `robot/outcome` stamped on the scene's clock and boot, minutes behind the
/// host's. `skills/run` stays on the host's clock: the stream's actor asks it
/// there (`docs/brain-v3-contract.md`, "On a scene's clock").
#[test]
fn on_a_scene_clock_an_asked_runs_outcome_is_the_scenes_and_the_ask_the_hosts() {
    let dir = tempfile::Builder::new()
        .prefix("is")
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
    let listener = UnixListener::bind(root.join("say.sock")).unwrap();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(&stream).read_line(&mut line).is_ok() {
                let _ = writeln!(&stream, "{}", json!({"outcome": "spoken"}));
            }
        }
    });

    // The scene's clock: minutes behind the host's (at most half the host's
    // own time, on a machine just started), moving at its pace.
    let behind_us = (pai_bus::monotonic_us() / 2).min(300_000_000);
    assert!(behind_us > 10_000_000, "the host started under 20 s ago");
    let clock = root.join("scene-clock");
    let (began, began_us) = (Instant::now(), pai_bus::monotonic_us() - behind_us);
    let began_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
        - behind_us / 1_000;
    let scene_now = move || {
        let since = began.elapsed().as_micros() as u64;
        (began_us + since, began_ms + since / 1_000)
    };
    let write = {
        let clock = clock.clone();
        // Its folder goes with the test; the writer then stops.
        move || {
            let (us, ms) = scene_now();
            let new = clock.with_extension("new");
            fs::write(&new, format!("{us} {ms}\n")).is_ok() && fs::rename(&new, &clock).is_ok()
        }
    };
    assert!(write());
    {
        let write = write.clone();
        thread::spawn(move || {
            while write() {
                thread::sleep(Duration::from_millis(10));
            }
        });
    }
    let bus = Bus::new(root.join("bus"))
        .unwrap()
        .clocks(move || scene_now().1, move || scene_now().0)
        .boot_id(Some("scene-test"));
    let host = Bus::new(root.join("bus")).unwrap();
    let mut outcomes = bus.subscribe("robot/outcome", "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env_remove("PAI_LIGHT_REQUESTS");
    command.env("LAMPOS_CONTAINER", "1");
    command.args([
        "--boot-id".as_ref(),
        "impulses-test".as_ref(),
        "--clock-file".as_ref(),
        clock.as_os_str(),
        "--clock-boot-id".as_ref(),
        "scene-test".as_ref(),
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
    wait_until_started(&host);
    thread::sleep(Duration::from_millis(500));

    // The stream's actor asks on the host's clock, and is answered there,
    // once the program has bound the service.
    let deadline = Instant::now() + Duration::from_secs(10);
    let answer = loop {
        let body = json!({"id": "choice-s-1", "cause": "step-1", "skill": "small-wave",
                "impulse": null,
                "claim": {"source": "policy", "priority": "skill",
                          "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                          "until_us": pai_bus::monotonic_us() + 10_000_000},
                "args": {}});
        let answer: Result<Value, _> = pai_bus::service::Client::new_private(
            &host,
            "skills/run",
            "pai_msgs/SkillsRun",
            "test",
        )
        .and_then(|mut client| client.call("choice-s-1", &body, Duration::from_secs(3)));
        match answer {
            Ok(answer) => break answer,
            Err(error) => assert!(Instant::now() < deadline, "{error}"),
        }
        thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(answer["accepted"], true, "{answer}");
    // Every outcome the run gives, until a quiet second, on the scene's
    // clock and boot. A run `skills/run` let through is told once, by the
    // asks' side (#11926); the shared teller's own start on the scene's
    // clock is tested in `pai-ipc` (`tests/robot_outcome_clock.rs`).
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut told: Vec<(pai_bus::Header, Value)> = Vec::new();
    loop {
        let asked = told
            .iter()
            .any(|(_, outcome)| outcome["ask"] == "choice-s-1");
        let wait = if asked {
            Duration::from_secs(1)
        } else {
            deadline.saturating_duration_since(Instant::now())
        };
        let Some(message) = outcomes.recv(wait).unwrap() else {
            break;
        };
        let outcome: Value = serde_json::from_slice(&message.payload).unwrap();
        if outcome["who"] == "skills" {
            told.push((message.header, outcome));
        }
        assert!(Instant::now() < deadline, "outcomes never went quiet");
    }
    assert!(
        told.iter()
            .any(|(_, outcome)| outcome["ask"] == "choice-s-1"),
        "no outcome for the ask: {told:?}"
    );
    // A refused ask's outcome too: the wait's own asks, for a skill that isn't there.
    assert!(
        told.iter()
            .any(|(_, outcome)| outcome["ask"] == "warm" && outcome["outcome"] == "dropped"),
        "no outcome for the refused ask: {told:?}"
    );
    let host_now = pai_bus::monotonic_us();
    for (header, outcome) in &told {
        assert_eq!(header.clock.as_deref(), Some("scene-test"), "{outcome}");
        assert!(header.at_us < host_now - behind_us / 2, "{outcome}");
        let at_us = outcome["at_us"].as_u64().unwrap();
        assert!(at_us < host_now - behind_us / 2, "{outcome}");
    }
}

/// The Dec 22 design (piece 12): the stream picks when a skill runs. In the program a
/// skill whose trigger holds starts nothing: its run is offered; `skills/run` runs it, with
/// `args.on` naming which of its steps for a skill with several.
#[test]
fn a_skill_runs_only_when_asked_and_its_step_by_name() {
    let dir = tempfile::Builder::new()
        .prefix("iw")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    let skills = root.join("skills");
    let two = skills.join("two-steps");
    fs::create_dir_all(&two).unwrap();
    fs::write(
        two.join("SKILL.md"),
        "---\nname: two-steps\ndescription: A nod or a shake, by the step asked.\n---\n",
    )
    .unwrap();
    fs::write(
        two.join("skill.toml"),
        "[[trigger]]\nname = \"yes\"\ntopic = \"voice/state\"\nfield = \"state\"\nequals = \"resting\"\n\
         [[trigger]]\nname = \"no\"\ntopic = \"voice/state\"\nfield = \"state\"\nequals = \"speaking\"\n\
         [ask]\npolicy = \"nudge\"\n\
         [[do]]\non = \"yes\"\nbody = { gesture = \"nod\" }\n\
         [[do]]\non = \"no\"\nbody = { gesture = \"headshake\" }\n\
         [permissions]\ntopics = [\"voice/state\"]\nbody = true\n",
    )
    .unwrap();
    let bus = Bus::new(root.join("bus")).unwrap();
    let mut events = bus.subscribe("skills/events", "check").unwrap();
    let mut outcomes = bus.subscribe("robot/outcome", "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env_remove("PAI_LIGHT_REQUESTS");
    command.env("LAMPOS_CONTAINER", "1");
    command.args([
        "--boot-id".as_ref(),
        "impulses-when".as_ref(),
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

    // Its trigger holds: its run is offered (told asked), and nothing runs.
    let mut state = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut said = false;
    let mut step = 0;
    while Instant::now() < deadline && !said {
        step += 1;
        let which = if step % 2 == 0 { "speaking" } else { "resting" };
        state
            .publish_json(pai_bus::monotonic_us(), &json!({"state": which}))
            .unwrap();
        let until = Instant::now() + Duration::from_millis(300);
        while Instant::now() < until {
            if let Ok(Some(message)) = events.recv(Duration::from_millis(50)) {
                let event: Value = serde_json::from_slice(&message.payload).unwrap();
                if event["skill"] == "two-steps" {
                    // Its trigger's run is offered, never answered or run by itself.
                    assert!(
                        event["stage"] == "triggered" || event["stage"] == "asked",
                        "run by its trigger: {event}"
                    );
                    said |= event["stage"] == "asked";
                }
            }
        }
    }
    assert!(said, "its trigger's run was never offered");
    while let Some(message) = outcomes.recv(Duration::from_millis(200)).unwrap() {
        let outcome: Value = serde_json::from_slice(&message.payload).unwrap();
        assert_ne!(outcome["who"], "skills", "an act by its trigger: {outcome}");
    }

    // Asked: by its step's name. A name it doesn't have runs nothing.
    let mut client =
        pai_bus::service::Client::new_private(&bus, "skills/run", "pai_msgs/SkillsRun", "test")
            .unwrap();
    let ask = |client: &mut pai_bus::service::Client, id: &str, args: Value| {
        let claim = json!({"source": "policy", "priority": "skill",
            "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
            "until_us": pai_bus::monotonic_us() + 10_000_000});
        client
            .call(
                id,
                &json!({"id": id, "cause": "step-1", "claim": claim, "skill": "two-steps",
                        "impulse": null, "args": args}),
                Duration::from_secs(3),
            )
            .unwrap()
    };
    let answer = ask(&mut client, "w-2", json!({"on": "maybe"}));
    assert_eq!(answer["accepted"], false, "{answer}");
    assert_eq!(answer["why"], "not_runnable", "{answer}");
    let answer = ask(&mut client, "w-3", json!({"on": "yes"}));
    assert_eq!(answer["accepted"], true, "{answer}");
    let outcome = loop {
        let message = outcomes
            .recv(Duration::from_secs(10))
            .unwrap()
            .expect("the asked run ends with its outcome");
        let outcome: Value = serde_json::from_slice(&message.payload).unwrap();
        if outcome["ask"] == "w-3" {
            break outcome;
        }
    };
    assert_eq!(outcome["cause"], "step-1", "{outcome}");
}

/// A person's "stand up", asked by the mind as the Pose skill's function: the stand reaches the
/// body at once, whether or not the voice ever begins a line. The run's own note waited to be
/// begun under the mind's answer, so the stand was never made and every later ask found the run
/// still under way (the main test lamp, 23 Dec).
#[test]
fn a_persons_stand_reaches_the_body_without_waiting_for_a_line() {
    let dir = tempfile::Builder::new()
        .prefix("st")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    let pose = root.join("skills/pose");
    fs::create_dir_all(&pose).unwrap();
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills/pose");
    for file in ["SKILL.md", "skill.toml"] {
        fs::copy(shipped.join(file), pose.join(file)).unwrap();
    }
    // A voice that takes an ask and never begins it: the mind's own answer is playing.
    let listener = UnixListener::bind(root.join("say.sock")).unwrap();
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = asked.clone();
    thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming().flatten() {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            held.push(stream);
        }
    });
    let bus = Bus::new(root.join("bus")).unwrap();
    let mut outcomes = bus.subscribe("robot/outcome", "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env_remove("PAI_LIGHT_REQUESTS");
    command.env("LAMPOS_CONTAINER", "1");
    command.args([
        "--boot-id".as_ref(),
        "impulses-test".as_ref(),
        "--dir".as_ref(),
        root.join("skills").as_os_str(),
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
    wait_until_started(&bus);
    // Down, then up: the second is refused `under_way` when the first never ends.
    for (n, (height, share)) in [("sit", 30), ("normal", 100)].into_iter().enumerate() {
        let id = format!("d-1-a{n}");
        let deadline = Instant::now() + Duration::from_secs(10);
        let answer = loop {
            let body = json!({"id": id, "cause": "l-1", "skill": "pose", "impulse": null,
                "claim": {"source": "mind", "priority": "person",
                          "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                          "until_us": pai_bus::monotonic_us() + 10_000_000},
                "args": {"pose": height}});
            let answer: Result<Value, _> = pai_bus::service::Client::new_private(
                &bus,
                "skills/run",
                "pai_msgs/SkillsRun",
                "test",
            )
            .and_then(|mut client| client.call(&id, &body, Duration::from_secs(3)));
            match answer {
                Ok(answer) => break answer,
                Err(error) => assert!(Instant::now() < deadline, "{error}"),
            }
            thread::sleep(Duration::from_millis(100));
        };
        assert_eq!(answer["accepted"], true, "{height}: {answer}");
        // One that comes with the lamp: its note is a cue for a line the mind says itself.
        assert!(answer["next"].is_null(), "{height}: {answer}");
        let taken = Instant::now();
        loop {
            let kept = bus.latest(pai_msgs::StandAsked::TOPIC).unwrap();
            if kept.is_some_and(|kept| kept.parse::<pai_msgs::StandAsked>().unwrap().share == share)
            {
                break;
            }
            assert!(
                taken.elapsed() < Duration::from_secs(2),
                "{height}: no stand within 2 s"
            );
            thread::sleep(Duration::from_millis(10));
        }
        let told = loop {
            let message = outcomes
                .recv(Duration::from_secs(5))
                .unwrap()
                .expect("the run's end");
            let told: Value = serde_json::from_slice(&message.payload).unwrap();
            if told["ask"] == id.as_str() {
                break told;
            }
        };
        assert_eq!(told["outcome"], "did", "{told}");
        // Told once its outcome is out: a moment for the run to be let go.
        thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(
        asked.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "no line was asked"
    );
}

/// A run the lamp started itself, its line held by the voice as a talk goes on, gives way to a
/// person's ask for that skill (a dance held 5 minutes so on the test lamp, 24 Dec): the first ends
/// `superseded` with nothing made, and theirs is a run of its own. They get the dance they chose,
/// and a skill that is only its note gives it back. The lamp's own second ask is refused.
#[test]
fn a_run_held_by_its_line_gives_way_to_a_persons_ask() {
    let dir = tempfile::Builder::new()
        .prefix("hl")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    for skill in ["dance", "faq"] {
        copy(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../skills")
                .join(skill),
            &root.join("skills").join(skill),
        );
    }
    let body = std::os::unix::net::UnixDatagram::bind(root.join("mood.sock")).unwrap();
    // The voice: it holds each line until its asker takes it back.
    let listener = UnixListener::bind(root.join("say.sock")).unwrap();
    let (asked, waits) = std::sync::mpsc::channel();
    thread::spawn(move || {
        use std::io::{BufRead, Write};
        for mut stream in listener.incoming().flatten() {
            let mut lines = std::io::BufReader::new(stream.try_clone().unwrap()).lines();
            let _ = asked.send(lines.next().unwrap().unwrap());
            if lines.next().is_some_and(|line| line.is_ok()) {
                let why = pai_voice::say::STOPPED_BY_ASKER;
                let _ = writeln!(stream, "{}", json!({"outcome": "dropped", "why": why}));
            }
        }
    });
    let bus = Bus::new(root.join("bus")).unwrap();
    let mut outcomes = bus.subscribe("robot/outcome", "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env_remove("PAI_LIGHT_REQUESTS");
    command.env("LAMPOS_CONTAINER", "1");
    command.args([
        "--boot-id".as_ref(),
        "impulses-held".as_ref(),
        "--dir".as_ref(),
        root.join("skills").as_os_str(),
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
    wait_until_started(&bus);
    let ask = |id: &str, priority: &str, skill: &str, args: &Value| -> Value {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let body = json!({"id": id, "cause": format!("{id}-cause"), "skill": skill,
                "impulse": null, "args": args,
                "claim": {"source": "test", "priority": priority,
                          "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                          "until_us": pai_bus::monotonic_us() + 10_000_000}});
            let answer = pai_bus::service::Client::new_private(
                &bus,
                "skills/run",
                "pai_msgs/SkillsRun",
                "test",
            )
            .and_then(|mut client| client.call(id, &body, Duration::from_secs(3)));
            match answer {
                Ok(answer) => return answer,
                Err(error) => assert!(Instant::now() < deadline, "{error}"),
            }
            thread::sleep(Duration::from_millis(100));
        }
    };
    let mut told: Vec<Value> = Vec::new();
    for (skill, own, theirs) in [
        ("dance", json!({"style": "calm"}), json!({"style": "jazz"})),
        ("faq", json!({}), json!({})),
    ] {
        let id = |who: &str| format!("{skill}-{who}");
        let first = ask(&id("own"), "skill", skill, &own);
        assert_eq!(first["accepted"], true, "{first}");
        waits
            .recv_timeout(Duration::from_secs(5))
            .expect("its line never reached the voice");
        let again = ask(&id("again"), "skill", skill, &own);
        assert_eq!(again["why"], "under_way", "{again}");
        let persons = ask(&id("person"), "person", skill, &theirs);
        assert_eq!(persons["accepted"], true, "{persons}");
        if skill == "dance" {
            body.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut moved = [0; 512];
            loop {
                let read = body.recv(&mut moved).expect("the dance they chose");
                let moved = String::from_utf8_lossy(&moved[..read]).into_owned();
                assert!(!moved.contains("dance_chill") && !moved.contains("dance_waltz"));
                if moved.contains("dance_jazz") {
                    break;
                }
            }
        } else {
            assert!(persons["next"].is_string(), "its note is lost: {persons}");
        }
        while !told.iter().any(|told| told["ask"] == id("own")) {
            let message = outcomes
                .recv(Duration::from_secs(10))
                .unwrap()
                .expect("the first run's end");
            told.push(serde_json::from_slice(&message.payload).unwrap());
        }
        let ended: Vec<&Value> = told
            .iter()
            .filter(|told| told["ask"] == id("own"))
            .collect();
        assert_eq!(ended.len(), 1, "{told:?}");
        assert_eq!(ended[0]["outcome"], "dropped", "{told:?}");
        assert_eq!(ended[0]["why"], "superseded", "{told:?}");
        assert_eq!(ended[0]["cause"], format!("{skill}-own-cause"), "{told:?}");
    }
    assert!(
        waits.try_recv().is_err(),
        "a person's ask waited for a line"
    );
}

/// A person's "what can you do?", asked by the mind as the FAQ skill's function: the run is
/// nothing but its note, the lamp's own words on it, which goes back to the mind with the answer
/// to word itself. The voice is asked for no line, and the run ends at once.
#[test]
fn a_skill_that_is_only_its_note_gives_it_back_to_the_mind() {
    let dir = tempfile::Builder::new()
        .prefix("nt")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills/faq"),
        &root.join("skills/faq"),
    );
    let listener = UnixListener::bind(root.join("say.sock")).unwrap();
    listener.set_nonblocking(true).unwrap();
    let bus = Bus::new(root.join("bus")).unwrap();
    let mut outcomes = bus.subscribe("robot/outcome", "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env_remove("PAI_LIGHT_REQUESTS");
    command.env("LAMPOS_CONTAINER", "1");
    command.args([
        "--boot-id".as_ref(),
        "impulses-test".as_ref(),
        "--dir".as_ref(),
        root.join("skills").as_os_str(),
        "--bus-root".as_ref(),
        root.join("bus").as_os_str(),
        "--actions-socket".as_ref(),
        root.join("actions.sock").as_os_str(),
        "--say-socket".as_ref(),
        root.join("say.sock").as_os_str(),
    ]);
    let _running = Running(command.spawn().unwrap());
    wait_until_started(&bus);
    // Twice: the first is over by the second, never `under_way`.
    for id in ["d-1-a1", "d-2-a1"] {
        // Its start takes seconds, more on a busy machine.
        let deadline = Instant::now() + Duration::from_secs(60);
        let answer = loop {
            let body = json!({"id": id, "cause": "l-1", "skill": "faq", "impulse": null,
                "claim": {"source": "mind", "priority": "person",
                          "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                          "until_us": pai_bus::monotonic_us() + 10_000_000},
                "args": {"topic": "abilities"}});
            let answer: Result<Value, _> = pai_bus::service::Client::new_private(
                &bus,
                "skills/run",
                "pai_msgs/SkillsRun",
                "test",
            )
            .and_then(|mut client| client.call(id, &body, Duration::from_secs(3)));
            match answer {
                Ok(answer) if answer["why"] != "busy" => break answer,
                other => assert!(Instant::now() < deadline, "{other:?}"),
            }
            thread::sleep(Duration::from_millis(100));
        };
        assert_eq!(answer["accepted"], true, "{answer}");
        let note = answer["next"].as_str().unwrap();
        assert!(note.starts_with("Answer their question"), "{note}");
        assert!(note.contains("set timers and reminders"), "{note}");
        let told = loop {
            let message = outcomes
                .recv(Duration::from_secs(5))
                .unwrap()
                .expect("the run's end");
            let told: Value = serde_json::from_slice(&message.payload).unwrap();
            if told["ask"] == id {
                break told;
            }
        };
        assert_eq!(told["outcome"], "did", "{told}");
        assert_eq!(told["cause"], "l-1", "{told}");
    }
    assert!(listener.accept().is_err(), "no line was asked");
}

/// A developer's skill that moves and lights beside its note (the tutorial's pep talk), asked by
/// the mind as its function: the nod is made at once, and the note, what its developer wrote to
/// be said, goes back with the answer. The voice is asked for no line.
#[test]
fn an_installed_skills_note_beside_its_moves_goes_back_to_the_mind() {
    let dir = tempfile::Builder::new()
        .prefix("pt")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../sdk/guide/tutorials/skills/pep-talk"),
        &root.join("skills/pep-talk"),
    );
    let listener = UnixListener::bind(root.join("say.sock")).unwrap();
    listener.set_nonblocking(true).unwrap();
    // The body's socket for a clip.
    let body = std::os::unix::net::UnixDatagram::bind(root.join("mood.sock")).unwrap();
    body.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let bus = Bus::new(root.join("bus")).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env_remove("PAI_LIGHT_REQUESTS");
    command.env_remove("PAI_BODY_REQUESTS");
    command.env("LAMPOS_CONTAINER", "1");
    command.args([
        "--boot-id".as_ref(),
        "impulses-test".as_ref(),
        "--dir".as_ref(),
        root.join("skills").as_os_str(),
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
    wait_until_started(&bus);
    let deadline = Instant::now() + Duration::from_secs(60);
    let answer = loop {
        let body = json!({"id": "d-1-a1", "cause": "l-1", "skill": "pep-talk", "impulse": null,
            "claim": {"source": "mind", "priority": "person",
                      "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                      "until_us": pai_bus::monotonic_us() + 10_000_000},
            "args": {}});
        let answer: Result<Value, _> =
            pai_bus::service::Client::new_private(&bus, "skills/run", "pai_msgs/SkillsRun", "test")
                .and_then(|mut client| client.call("d-1-a1", &body, Duration::from_secs(3)));
        match answer {
            Ok(answer) if answer["why"] != "busy" => break answer,
            other => assert!(Instant::now() < deadline, "{other:?}"),
        }
        thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(answer["accepted"], true, "{answer}");
    let note = answer["next"].as_str().expect("its note");
    assert!(
        note.starts_with("Give the person a short pep talk"),
        "{note}"
    );
    let mut clip = [0; 512];
    let length = body.recv(&mut clip).expect("the nod, at once");
    let clip = String::from_utf8_lossy(&clip[..length]);
    assert!(clip.contains("nod"), "{clip}");
    assert!(listener.accept().is_err(), "no line was asked");
}

/// The tutorial's evening plan, whose work goes to an agent, asked by the mind as its function:
/// a person's ask starts it, and its note goes back so the lamp says what it is starting. The
/// lamp's own ask never does.
#[test]
fn a_persons_ask_starts_a_skills_work_and_the_lamps_own_never_does() {
    let dir = tempfile::Builder::new()
        .prefix("w")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    let guide = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../sdk/guide/tutorials/skills/evening-plan");
    let skill = root.join("skills/evening-plan");
    copy(&guide, &skill);
    copy(&guide.join("scripts"), &skill.join("scripts"));
    // Put on from the Store: only such a skill, or one its owner pushed, may carry a script.
    let installed = pai_skills::package::Installed {
        sha256: "ab".repeat(32),
        manifest: pai_skills::package::Manifest {
            format: 1,
            name: "evening-plan".into(),
            version: "1.0.0".into(),
            files: Vec::new(),
        },
        from_store: true,
    };
    fs::write(
        skill.join(pai_skills::package::INSTALLED_FROM),
        serde_json::to_vec(&installed).unwrap(),
    )
    .unwrap();
    let bus = Bus::new(root.join("bus")).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env("LAMPOS_CONTAINER", "1").args([
        "--boot-id".as_ref(),
        "impulses-test".as_ref(),
        "--dir".as_ref(),
        root.join("skills").as_os_str(),
        "--state-dir".as_ref(),
        root.as_os_str(),
        "--bus-root".as_ref(),
        root.join("bus").as_os_str(),
        "--actions-socket".as_ref(),
        root.join("actions.sock").as_os_str(),
        "--say-socket".as_ref(),
        root.join("say.sock").as_os_str(),
    ]);
    let _running = Running(command.spawn().unwrap());
    wait_until_started(&bus);
    let deadline = Instant::now() + Duration::from_secs(60);
    let ask = |id: &str, priority: &str| loop {
        let body = json!({"id": id, "cause": "l-1", "skill": "evening-plan", "impulse": null,
            "claim": {"source": "mind", "priority": priority,
                      "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                      "until_us": pai_bus::monotonic_us() + 10_000_000},
            "args": {}});
        let answer: Result<Value, _> =
            pai_bus::service::Client::new_private(&bus, "skills/run", "pai_msgs/SkillsRun", "test")
                .and_then(|mut client| client.call(id, &body, Duration::from_secs(3)));
        match answer {
            Ok(answer) if answer["why"] != "busy" => break answer,
            other => assert!(Instant::now() < deadline, "{other:?}"),
        }
        thread::sleep(Duration::from_millis(100));
    };
    let own = ask("d-1-a1", "skill");
    assert_eq!(own["accepted"], false, "{own}");
    assert_eq!(own["why"], "needs_owner", "{own}");
    let persons = ask("d-2-a1", "person");
    assert_eq!(persons["accepted"], true, "{persons}");
    let note = persons["next"].as_str().expect("what to say");
    assert!(note.contains("think it over"), "{note}");
}
