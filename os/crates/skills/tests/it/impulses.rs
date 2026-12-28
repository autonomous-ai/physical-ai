//! Brain v3's `skills/run` and `skills/brief`, through the program: what the
//! gate holds is refused, and the mind is given a skill's brief and the list.
use crate::act_stand_in::ActStandIn;
use pai_bus::Bus;
use pai_msgs::{GateHold, VoiceState};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixListener,
    path::Path,
    process::{Child, Command},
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

/// Who keeps the owner's yes and who takes work, in `root`: the yes is there while `root/agreed` is.
/// Each line of work that came.
fn takes_work(root: &Path) -> std::sync::mpsc::Receiver<Value> {
    let (came, work) = std::sync::mpsc::channel();
    let agreed = root.join("agreed");
    let yes = UnixListener::bind(root.join("yes.sock")).unwrap();
    let tasks = UnixListener::bind(root.join("tasks.sock")).unwrap();
    let line = |stream: &std::os::unix::net::UnixStream| {
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).ok()?;
        serde_json::from_str::<Value>(&line).ok()
    };
    thread::spawn(move || {
        for stream in yes.incoming().flatten() {
            let _ = line(&stream);
            let _ = writeln!(&stream, "{}", json!({"agreed": agreed.exists()}));
        }
    });
    thread::spawn(move || {
        for stream in tasks.incoming().flatten() {
            let asked = line(&stream);
            let _ = writeln!(&stream, "{}", json!({"ok": true, "id": 7}));
            if let Some(asked) = asked {
                let _ = came.send(asked);
            }
        }
    });
    work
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
        word_us: None,
        told_to_wait: None,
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
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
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

/// A skill of the tests' own.
fn of_the_tests(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/skills")
        .join(name)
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
    // A core skill by a name the lamp once shipped is passed over, so it goes by another here.
    copy(&of_the_tests("seen-drink"), &skills.join("sees-a-drink"));
    let page = fs::read_to_string(skills.join("sees-a-drink/SKILL.md")).unwrap();
    let page = page.replace("name: seen-drink", "name: sees-a-drink");
    fs::write(skills.join("sees-a-drink/SKILL.md"), page).unwrap();
    copy(&shipped.join("smoky-air"), &skills.join("smoky-air"));
    let manifest: toml::Value =
        toml::from_str(&fs::read_to_string(skills.join("sees-a-drink/skill.toml")).unwrap())
            .unwrap();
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
    let given = ask(&mut client, "b1", json!({"skill": "sees-a-drink"})).unwrap();
    let reply: pai_msgs::SkillsBriefReply = serde_json::from_value(given).unwrap();
    assert_eq!(reply.brief.as_deref(), Some(written.as_str()));
    assert_eq!(reply.check(), Ok(()));
    // A skill with no brief: none, as `{"brief": null}`.
    let none = ask(&mut client, "b2", json!({"skill": "smoky-air"})).unwrap();
    assert_eq!(none, json!({"brief": null}));
    // Not the contract's shape: refused.
    assert!(ask(&mut client, "b3", json!({"skill": "Not A Skill"})).is_err());
    assert!(ask(&mut client, "b4", json!({"name": "sees-a-drink"})).is_err());
    // The stream's list for its opening (contract 0.36): every skill, what it does in one line, and its steps by name when it has several;
    // a list that names a skill is refused.
    let listed = ask(&mut client, "b5", json!({"skill": "", "all": true})).unwrap();
    let list: pai_msgs::SkillsBriefReply = serde_json::from_value(listed.clone()).unwrap();
    assert_eq!(list.check(), Ok(()));
    assert_eq!(list.brief, None);
    let mut names: Vec<&str> = list.skills.iter().map(|one| one.skill.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["sees-a-drink", "smoky-air"], "{listed}");
    for one in &list.skills {
        assert!(!one.does.is_empty() && !one.does.contains('\n'), "{listed}");
        assert!(!one.asked, "neither has a function: {listed}");
        assert_eq!(one.turned, Some(pai_msgs::SkillTurn::On), "{listed}");
    }
    // Turned off for a person (contract 0.296): the list says so at once.
    let mut turner = pai_bus::service::Client::new_private(
        &bus,
        pai_msgs::SkillsTurnRequest::SERVICE,
        pai_msgs::SkillsTurnRequest::STEM,
        "act",
    )
    .unwrap();
    let off = json!({"skills": ["sees-a-drink"], "to": "off"});
    let told = ask(&mut turner, "t1", off).unwrap();
    assert_eq!(told["skills"], json!({"sees-a-drink": "off"}));
    let listed = ask(&mut client, "b7", json!({"skill": "", "all": true})).unwrap();
    let list: pai_msgs::SkillsBriefReply = serde_json::from_value(listed.clone()).unwrap();
    for one in &list.skills {
        let stands = match one.skill.as_str() {
            "sees-a-drink" => pai_msgs::SkillTurn::Off,
            _ => pai_msgs::SkillTurn::On,
        };
        assert_eq!(one.turned, Some(stands), "{listed}");
    }
    let nobodys = json!({"skills": ["nobodys"], "to": "off"});
    assert_eq!(
        ask(&mut turner, "t2", nobodys).unwrap_err().to_string(),
        pai_msgs::SkillsTurnReply::NO_SKILL
    );
    assert!(
        ask(
            &mut client,
            "b6",
            json!({"skill": "sees-a-drink", "all": true})
        )
        .is_err()
    );
}

/// A manifest's `brief` is one line of 1 to 300 bytes: a longer one, or one
/// of two lines, keeps the skill from loading, with why.
#[test]
fn a_brief_longer_than_300_bytes_or_of_two_lines_is_refused() {
    let shipped = of_the_tests("seen-drink");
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
/// `act/progress` stamped on the scene's clock and boot, minutes behind the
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
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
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
/// skill whose trigger holds starts nothing, and nothing is kept: `skills/run` runs it, with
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
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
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
        "--say-socket".as_ref(),
        root.join("say.sock").as_os_str(),
    ]);
    let _running = Running(command.spawn().unwrap());
    thread::sleep(Duration::from_millis(500));

    // Its trigger holds: that is told, and nothing runs.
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
                    // Its trigger's run is told, never answered or run by itself.
                    assert!(
                        event["stage"] == "triggered" || event["stage"] == "asked",
                        "run by its trigger: {event}"
                    );
                    said |= event["stage"] == "asked";
                }
            }
        }
    }
    assert!(said, "its trigger was never told");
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
    let act = ActStandIn::on(&bus).speaks_at(&root.join("say.sock"));
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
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
        let stand = act.move_within(Duration::from_secs(2));
        let stand = stand.unwrap_or_else(|| panic!("{height}: no stand within 2 s"));
        assert_eq!(stand.action.what, "stand");
        assert_eq!(stand.action.args["share"], share);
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

/// The product's own light scenes and point light, asked one after the other as people do: "movie light" while the head is still
/// down for "reading light", and the turn to the left just after the look ahead. Each comes at once, and the run before it ends for
/// it. They were refused as under way, for a minute and for two.
#[test]
fn another_scene_is_made_while_the_head_is_still_down_for_the_first() {
    let dir = tempfile::Builder::new()
        .prefix("ia")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    let product = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills");
    for skill in ["light-scenes", "point-light"] {
        copy(&product.join(skill), &root.join("skills").join(skill));
    }
    let bus = Bus::new(root.join("bus")).unwrap();
    let act = ActStandIn::on(&bus);
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env("LAMPOS_CONTAINER", "1");
    command.args([
        "--boot-id".as_ref(),
        "impulses-again".as_ref(),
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
    let scene = |scene: &str| ("light-scenes", json!({ "scene": scene }));
    let point = |toward: &str| ("point-light", json!({ "toward": toward }));
    let asks = [
        (scene("reading"), ["white", "4"], true),
        (scene("focus"), ["white", "3"], true),
        (scene("movie"), ["warm", "1"], false),
        (point("ahead"), ["white", "4"], true),
        (point("left"), ["white", "4"], true),
    ];
    let mut slowest = Duration::ZERO;
    for (n, ((skill, args), light, poses)) in asks.into_iter().enumerate() {
        let id = format!("d-1-a{n}");
        let body = json!({"id": id, "cause": "l-1", "skill": skill, "impulse": null,
            "claim": {"source": "mind", "priority": "person",
                      "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                      "until_us": pai_bus::monotonic_us() + 10_000_000},
            "args": args});
        let begun = Instant::now();
        let answer: Value =
            pai_bus::service::Client::new_private(&bus, "skills/run", "pai_msgs/SkillsRun", "test")
                .and_then(|mut client| client.call(&id, &body, Duration::from_secs(3)))
                .unwrap();
        slowest = slowest.max(begun.elapsed());
        assert_eq!(answer["accepted"], true, "{skill} {args}: {answer}");
        // What to do with the picture goes with it; a cue for a line beside the act is the mind's own.
        let note = answer["next"].as_str().unwrap_or_default();
        assert_eq!(note.contains("`found`"), skill == "point-light", "{answer}");
        thread::sleep(Duration::from_millis(700));
        let asked = act.asked();
        let to = asked.iter().filter(|ask| ask.action.what == "light");
        let lit: Vec<&Value> = to.map(|ask| &ask.action.args["to"]).collect();
        assert_eq!(lit, light, "{skill} {args}");
        let down = asked.iter().any(|ask| ask.action.what == "pose");
        assert_eq!(down, poses, "{skill} {args}: {asked:?}");
    }
    assert!(
        slowest < Duration::from_millis(800),
        "a person waits: {slowest:?}"
    );
    let mut ends = Vec::new();
    while let Some(message) = outcomes.recv(Duration::from_millis(300)).unwrap() {
        let told: Value = serde_json::from_slice(&message.payload).unwrap();
        if told["ask"]
            .as_str()
            .is_some_and(|ask| ask.starts_with("d-1-a"))
        {
            ends.push((
                told["ask"].clone(),
                told["outcome"].clone(),
                told["why"].clone(),
                told["by"].clone(),
            ));
        }
    }
    let superseded = |n: usize| {
        (
            json!(format!("d-1-a{n}")),
            json!("cut"),
            json!("superseded"),
            json!("person"),
        )
    };
    assert_eq!(ends[..2], [superseded(0), superseded(1)], "{ends:?}");
    assert_eq!(ends[3], superseded(3), "{ends:?}");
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
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tutorial = here.join("../../../sdk/guide/tutorials/skills/pep-talk");
    copy(
        &here.join("tests/skills/curtsy"),
        &root.join("skills/curtsy"),
    );
    copy(&tutorial, &root.join("skills/pep-talk"));
    let only_its_note = "tool = \"pep_talk\"\n[permissions]\nspeak = true\n\
        [[do]]\nsay = \"Give them a short pep talk in your own words.\"\n";
    fs::write(root.join("skills/pep-talk/skill.toml"), only_its_note).unwrap();
    // The voice: it holds each line until its asker takes it back.
    let listener = UnixListener::bind(root.join("say.sock")).unwrap();
    let (asked, waits) = std::sync::mpsc::channel();
    thread::spawn(move || {
        use std::io::{BufRead, Write};
        for mut stream in listener.incoming().flatten() {
            let mut lines = std::io::BufReader::new(stream.try_clone().unwrap()).lines();
            let _ = asked.send(lines.next().unwrap().unwrap());
            if lines.next().is_some_and(|line| line.is_ok()) {
                let why = pai_skills::lines::STOPPED_BY_ASKER;
                let _ = writeln!(stream, "{}", json!({"outcome": "dropped", "why": why}));
            }
        }
    });
    let bus = Bus::new(root.join("bus")).unwrap();
    let act = ActStandIn::on(&bus).speaks_at(&root.join("say.sock"));
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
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
        ("curtsy", json!({"style": "calm"}), json!({"style": "jazz"})),
        ("pep-talk", json!({}), json!({})),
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
        if skill == "curtsy" {
            // The dance they chose, and never one of the first run's.
            let moved = act.next_move().expect("the dance they chose");
            assert_eq!(moved.action.what, "music_jazz");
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
    let _act = ActStandIn::on(&bus).speaks_at(&root.join("say.sock"));
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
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

/// Somebody said "not today" of a skill and asks for it again: they are told that it is off, and until when, so the refusal
/// says so. A skill that runs by its function and one that is a watch are refused in two places. One that is on and can't be
/// run is still `not_runnable`.
#[test]
fn a_skill_that_is_off_is_refused_as_off() {
    let dir = tempfile::Builder::new()
        .prefix("of")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    for skill in ["faq", "guard-mode", "stand-up"] {
        let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills");
        copy(&ours.join(skill), &root.join("skills").join(skill));
    }
    let bus = Bus::new(root.join("bus")).unwrap();
    let _act = ActStandIn::on(&bus).speaks_at(&root.join("say.sock"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env("LAMPOS_CONTAINER", "1");
    command.args([
        "--boot-id".as_ref(),
        "impulses-off".as_ref(),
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
    // Its start takes seconds, more on a busy machine.
    let deadline = Instant::now() + Duration::from_secs(60);
    let ask = |service: &str, stem: &str, id: &str, body: &Value| loop {
        let answer: Result<Value, _> =
            pai_bus::service::Client::new_private(&bus, service, stem, "test")
                .and_then(|mut client| client.call(id, body, Duration::from_secs(3)));
        match answer {
            Ok(answer) if answer["why"] != "busy" => break answer,
            other => assert!(Instant::now() < deadline, "{service}: {other:?}"),
        }
        thread::sleep(Duration::from_millis(100));
    };
    let run = |id: &str, skill: &str, args: Value| {
        let body = json!({"id": id, "cause": "l-1", "skill": skill, "impulse": null,
            "claim": {"source": "mind", "priority": "person",
                      "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                      "until_us": pai_bus::monotonic_us() + 10_000_000},
            "args": args});
        ask("skills/run", "pai_msgs/SkillsRun", id, &body)
    };
    let mut n = 0;
    for to in ["off_until_tomorrow", "off"] {
        let both = json!({"skills": ["faq", "guard-mode"], "to": to});
        let turn = pai_msgs::SkillsTurnRequest::SERVICE;
        let stem = pai_msgs::SkillsTurnRequest::STEM;
        ask(turn, stem, &format!("t-{to}"), &both);
        for (skill, args) in [
            ("faq", json!({"topic": "abilities"})),
            ("guard-mode", json!({"turn": "on"})),
        ] {
            n += 1;
            let answer = run(&format!("d-{n}-a1"), skill, args);
            assert_eq!(answer["accepted"], false, "{skill}: {answer}");
            assert_eq!(answer["why"], to, "{skill}: {answer}");
        }
    }
    let both = json!({"skills": ["faq", "guard-mode"], "to": "on"});
    let turn = pai_msgs::SkillsTurnRequest::SERVICE;
    ask(turn, pai_msgs::SkillsTurnRequest::STEM, "t-on", &both);
    let answer = run("d-9-a1", "faq", json!({"topic": "abilities"}));
    assert_eq!(answer["accepted"], true, "{answer}");
    let answer = run("d-10-a1", "guard-mode", json!({"turn": "sideways"}));
    assert_eq!(answer["why"], "not_runnable", "{answer}");

    // One kind of a skill is off, and just that one is asked for (Welcome, 28 Dec). The skill itself is on.
    let one = json!({"skills": ["stretch-break"], "to": "off_until_tomorrow"});
    ask(turn, pai_msgs::SkillsTurnRequest::STEM, "t-one", &one);
    let answer = run("d-11-a1", "stand-up", json!({"on": "stretch"}));
    assert_eq!(answer["why"], "off_until_tomorrow", "{answer}");
    let answer = run("d-12-a1", "stand-up", json!({"on": "nothing-of-its"}));
    assert_eq!(answer["why"], "not_runnable", "{answer}");
}

/// Start the real program with just a saved folder, without a writer,
/// a voice process, a tools index or a pending-install record.
#[test]
fn an_existing_desk_glow_reaches_act_through_skills_run() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path();
    crate::made::stored(
        &root.join("skills"),
        "desk-glow",
        r#"asks = ["desk glow on"]
version = "1.0.0"
[permissions]
light = true
[[do]]
light = { colour = "warm" }
"#,
    );
    let bus = Bus::new(root.join("bus")).unwrap();
    let act = ActStandIn::on(&bus);
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env("LAMPOS_CONTAINER", "1");
    command.env(pai_skills::installed::ASKS_ENVIRONMENT, "on");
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
    let body = json!({"id": "glow", "cause": "ask", "skill": "desk-glow", "impulse": null,
        "claim": {"source": "mind", "priority": "person",
                  "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                  "until_us": pai_bus::monotonic_us() + 10_000_000},
        "args": {}});
    let answer: Value =
        pai_bus::service::Client::new_private(&bus, "skills/run", "pai_msgs/SkillsRun", "test")
            .unwrap()
            .call("glow", &body, Duration::from_secs(3))
            .unwrap();
    assert_eq!(answer["accepted"], true, "{answer}");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let lights = act.lights();
        if !lights.is_empty() {
            assert_eq!(lights[0], "warm");
            break;
        }
        assert!(Instant::now() < deadline, "no light request reached act");
        thread::sleep(Duration::from_millis(20));
    }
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
    let bus = Bus::new(root.join("bus")).unwrap();
    let act = ActStandIn::on(&bus).speaks_at(&root.join("say.sock"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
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
    let nod = act.next_move().expect("the nod, at once");
    assert_eq!(nod.action.what, "nod");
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
        "--yes-socket".as_ref(),
        root.join("yes.sock").as_os_str(),
        "--tasks-socket".as_ref(),
        root.join("tasks.sock").as_os_str(),
    ]);
    let work = takes_work(root);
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
    // Without its owner's yes nothing starts, so nobody is told that it has.
    let waits = ask("d-2-a0", "person");
    assert_eq!(waits["accepted"], false, "{waits}");
    assert_eq!(waits["why"], "needs_owners_yes", "{waits}");
    fs::write(root.join("agreed"), "").unwrap();
    let persons = ask("d-2-a1", "person");
    assert_eq!(persons["accepted"], true, "{persons}");
    let note = persons["next"].as_str().expect("what to say");
    assert!(note.contains("think it over"), "{note}");
    let came = work
        .recv_timeout(Duration::from_secs(20))
        .expect("the work");
    assert_eq!(came["skill"], "evening-plan", "{came}");
}

/// A skill made here has no function of its own: a person starts it by its name or its words, and its
/// work goes on that ask as well, by an agent or by its script alone. The lamp's own ask never does it.
#[test]
fn a_persons_ask_starts_the_work_of_a_skill_made_here() {
    let dir = tempfile::Builder::new()
        .prefix("m")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    for (name, step) in [
        (
            "count-it",
            "task = { task = \"Count it.\", run = \"scripts/main.py\" }",
        ),
        ("say-it", "run = \"scripts/main.py\""),
    ] {
        let skill = root.join("skills").join(name);
        fs::create_dir_all(skill.join("scripts")).unwrap();
        fs::write(skill.join("scripts/main.py"), "print('3')\n").unwrap();
        fs::write(
            skill.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: Made here.\nmade: here\n---\n"),
        )
        .unwrap();
        fs::write(
            skill.join("skill.toml"),
            format!(
                "asks = [\"please {}\"]\nkind = \"installable\"\nversion = \"1.0.0\"\n\
                 grants = [\"speak\"]\n[[do]]\n{step}\n",
                name.replace('-', " ")
            ),
        )
        .unwrap();
        // Put on by the manage helper: a script made here loads only with its record, not the Store's.
        let installed = pai_skills::package::Installed {
            sha256: "ef".repeat(32),
            manifest: pai_skills::package::Manifest {
                format: 1,
                name: name.into(),
                version: "1.0.0".into(),
                files: Vec::new(),
            },
            from_store: false,
        };
        fs::write(
            skill.join(pai_skills::package::INSTALLED_FROM),
            serde_json::to_vec(&installed).unwrap(),
        )
        .unwrap();
    }
    let bus = Bus::new(root.join("bus")).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command
        .env("LAMPOS_CONTAINER", "1")
        .env("PAI_MADE_SKILL_ASKS", "on")
        .env("PAI_MADE_SCRIPTS", "on")
        .args([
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
            "--yes-socket".as_ref(),
            root.join("yes.sock").as_os_str(),
            "--tasks-socket".as_ref(),
            root.join("tasks.sock").as_os_str(),
        ]);
    let work = takes_work(root);
    let _running = Running(command.spawn().unwrap());
    wait_until_started(&bus);
    let deadline = Instant::now() + Duration::from_secs(60);
    let ask = |id: &str, priority: &str, skill: &str| loop {
        let body = json!({"id": id, "cause": "l-1", "skill": skill, "impulse": null,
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
    for (n, skill) in ["count-it", "say-it"].into_iter().enumerate() {
        let own = ask(&format!("d-{n}-own"), "skill", skill);
        assert_eq!(own["why"], "needs_owner", "{own}");
        // Without its owner's yes nothing starts, so nobody is told that it has.
        let waits = ask(&format!("d-{n}-waits"), "person", skill);
        assert_eq!(waits["accepted"], false, "{waits}");
        assert_eq!(waits["why"], "needs_owners_yes", "{waits}");
    }
    assert!(work.try_recv().is_err(), "nothing came before the yes");
    fs::write(root.join("agreed"), "").unwrap();
    for (n, (skill, op)) in [("count-it", "skill_task"), ("say-it", "skill_run")]
        .into_iter()
        .enumerate()
    {
        let persons = ask(&format!("d-{n}-theirs"), "person", skill);
        assert_eq!(persons["accepted"], true, "{persons}");
        let next = persons["next"].as_str().expect("what to say");
        assert!(next.starts_with("You've started this."), "{next}");
        let came = work
            .recv_timeout(Duration::from_secs(20))
            .expect("its work");
        assert_eq!(
            (&came["skill"], &came["op"]),
            (&json!(skill), &json!(op)),
            "{came}"
        );
    }
}

/// The lamp may read its owner the day's calendar at a moment it picks itself (contract 0.326); the
/// check that they are there, alone, is the read's own. A person's ask for one isn't answered here. One
/// with its own time (contract 0.358) runs at it, and one without can't be run as if it had.
#[test]
fn a_skill_that_reads_a_linked_service_runs_when_the_lamp_picks_it() {
    let dir = tempfile::Builder::new()
        .prefix("rd")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    let skill = root.join("skills/morning-agenda");
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills/morning-agenda");
    copy(&shipped, &skill);
    let timed = root.join("skills/agenda-at-eight");
    copy(&shipped, &timed);
    let page = fs::read_to_string(shipped.join("SKILL.md")).unwrap();
    let page = page.replace("name: morning-agenda", "name: agenda-at-eight");
    fs::write(timed.join("SKILL.md"), page).unwrap();
    fs::write(
        timed.join("skill.toml"),
        "kind = \"installable\"\nversion = \"1.0.0\"\n[permissions]\nspeak = true\n\
         services = { google_calendar = \"read\" }\n\
         [schedule]\nkind = \"daily\"\ntime = \"08:00\"\n\
         [[do]]\nread = { service = \"google_calendar\", what = \"events\", day = \"today\" }\n",
    )
    .unwrap();
    // A time can authorize the run, never a write to a linked service.
    let mail = root.join("skills/mail-at-eight");
    fs::create_dir_all(&mail).unwrap();
    fs::write(
        mail.join("SKILL.md"),
        "---\nname: mail-at-eight\ndescription: Send a test message.\n---\n",
    )
    .unwrap();
    fs::write(mail.join("skill.toml"), r#"kind = "installable"
version = "1.0.0"
[permissions]
services = { gmail = "write" }
[schedule]
kind = "days"
time = "08:00"
days = ["monday", "friday"]
[[do]]
write = { service = "gmail", action = "send_mail", to = ["test@example.test"], subject = "Test", text = "Test" }
"#).unwrap();
    let bus = Bus::new(root.join("bus")).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command
        .env("LAMPOS_CONTAINER", "1")
        .env("PAI_SKILL_WRITES", "on")
        .env("PAI_SKILL_READS", "on")
        .args([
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
    let ask = |id: &str, priority: &str, skill: &str, args: Value| loop {
        let body = json!({"id": id, "cause": "step-1-fits", "skill": skill, "impulse": null,
            "claim": {"source": "policy", "priority": priority,
                      "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                      "until_us": pai_bus::monotonic_us() + 10_000_000},
            "args": args});
        let answer: Result<Value, _> =
            pai_bus::service::Client::new_private(&bus, "skills/run", "pai_msgs/SkillsRun", "test")
                .and_then(|mut client| client.call(id, &body, Duration::from_secs(3)));
        match answer {
            Ok(answer) if answer["why"] != "busy" => break answer,
            other => assert!(Instant::now() < deadline, "{other:?}"),
        }
        thread::sleep(Duration::from_millis(100));
    };
    let its_time = || json!({"at_its_time": true});
    for (id, skill, args) in [
        ("r-1", "morning-agenda", json!({})),
        ("r-2", "morning-agenda", its_time()),
        ("r-3", "agenda-at-eight", json!({})),
        ("r-write", "mail-at-eight", its_time()),
    ] {
        let persons = ask(id, "person", skill, args);
        assert_eq!(persons["why"], "needs_owner", "{id}: {persons}");
    }
    let own = ask("r-4", "skill", "morning-agenda", json!({}));
    assert_eq!(own["accepted"], true, "{own}");
    let at_eight = ask("r-5", "person", "agenda-at-eight", its_time());
    assert_eq!(at_eight["accepted"], true, "{at_eight}");
}
