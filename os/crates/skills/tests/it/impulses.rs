//! Brain v3's impulses, through the program: the shipped Reminders skill,
//! with a reminder due and the room quiet, raises an owed impulse on
//! `skills/impulses` and says nothing by itself: the choice lets it through.
use pai_bus::{Bus, Kind};
use pai_msgs::{ClockStamp, Faces, ScheduleDue, ScheduleNotice, VoiceState};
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

/// On a scene's clock (`--clock-file`, `--clock-boot-id`, the virtual
/// lamp's `pai-sim scene-clock`): what the scene says, stamped minutes
/// behind the host's clock, raises the impulse all the same, and
/// `skills/impulses` and the run's `robot/outcome` are stamped on the
/// scene's clock and boot. `skills/run` stays on the host's clock: the
/// choice asks it there (`docs/brain-v3-contract.md`, "On a scene's
/// clock").
#[test]
fn on_a_scene_clock_the_impulse_and_its_outcome_are_the_scenes_and_the_ask_the_hosts() {
    let dir = tempfile::Builder::new()
        .prefix("is")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    let skills = root.join("skills");
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills/reminders");
    copy(&shipped, &skills.join("reminders"));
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
    let mut impulses = bus.subscribe("skills/impulses", "check").unwrap();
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
    for publisher in [&mut due, &mut voice, &mut faces] {
        publisher.stamp_monotonic_clock();
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut raised = None;
    let mut sequence = 0;
    while Instant::now() < deadline && raised.is_none() {
        sequence += 1;
        let now = scene_now().0;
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
                    raised = Some((message.header, value));
                    break;
                }
            }
        }
    }
    let (header, raised) = raised.expect("an impulse on skills/impulses from the scene's senses");
    // On the scene's clock and boot, minutes behind the host's.
    assert_eq!(header.clock.as_deref(), Some("scene-test"));
    let host_now = pai_bus::monotonic_us();
    assert!(
        header.at_us < host_now - behind_us / 2,
        "stamped on the host's clock: {} against {host_now}",
        header.at_us
    );
    let impulse = &raised["impulses"][0];
    assert_eq!(impulse["skill"], "reminders");
    // Owed for its time from the scene's now, not the host's.
    let until_us = impulse["until_us"].as_u64().unwrap();
    let raised_at = until_us - pai_skills::impulses::OWED_FOR_US;
    assert!(
        raised_at <= header.at_us && raised_at < host_now - behind_us / 2,
        "until_us {until_us} is not on the scene's clock"
    );

    // The choice asks on the host's clock, and is answered there.
    let id = impulse["id"].as_str().unwrap().to_owned();
    let mut client =
        pai_bus::service::Client::new_private(&host, "skills/run", "pai_msgs/SkillsRun", "test")
            .unwrap();
    let answer = client
        .call(
            "choice-s-1",
            &json!({"id": "choice-s-1", "cause": id, "skill": "reminders", "impulse": id,
                    "claim": {"source": "policy", "priority": "skill",
                              "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                              "until_us": pai_bus::monotonic_us() + 10_000_000},
                    "args": {"plain": true}}),
            Duration::from_secs(3),
        )
        .unwrap();
    assert_eq!(answer["accepted"], true, "{answer}");
    // Every outcome the run gives, until a quiet second: the impulse's own
    // and each act's (`say.reminders`, `move.reminders`, from the shared
    // teller when the run ends), all on the scene's clock and boot.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut told = Vec::new();
    while let Some(message) = outcomes.recv(Duration::from_secs(1)).unwrap() {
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
    assert!(
        told.iter()
            .any(|(_, outcome)| outcome["what"] == "say.reminders"),
        "no outcome for the run's saying: {told:?}"
    );
    let host_now = pai_bus::monotonic_us();
    for (header, outcome) in &told {
        assert_eq!(header.clock.as_deref(), Some("scene-test"), "{outcome}");
        assert!(header.at_us < host_now - behind_us / 2, "{outcome}");
        let at_us = outcome["at_us"].as_u64().unwrap();
        assert!(at_us < host_now - behind_us / 2, "{outcome}");
    }
}
