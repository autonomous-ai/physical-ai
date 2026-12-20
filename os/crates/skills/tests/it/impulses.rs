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
                    let _ = writeln!(&stream, "{}", json!({"outcome": "spoken"}));
                }
            }
        });
    }

    let bus = Bus::new(root.join("bus")).unwrap();
    let mut impulses = bus.subscribe("skills/impulses", "check").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    command.env_remove("PAI_LIGHT_REQUESTS");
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
    assert_eq!(impulse["plain"], pai_skills::impulses::PLAIN_REMINDER);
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
}
