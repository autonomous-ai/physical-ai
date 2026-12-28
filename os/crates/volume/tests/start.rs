//! The service as the voice starts it, with the lamp's `amixer` played by a script: what it sets
//! back, what it reads, and one end on `act/progress` for each act. In a process of its own, whose
//! environment is this test's and which tells its outcomes once.
use pai_bus::{
    Bus,
    service::{Caller, Client, Server, Writer},
};
use pai_ipc::volume_call::{TYPE, VOLUME_CALL};
use pai_msgs::{Actor, Effect, RobotOutcome, SpeakerVolume, Went};
use pai_volume::service::{Place, Speaker, serve};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Child, Command},
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

const HOME: &str = "VOLUME_TEST_HOME";
const AMIXER: &str = r#"#!/bin/sh
printf '%s\n' "$3" >> "$VOLUME_TEST_HOME/log"
if [ "$3" = sget ]; then
    read -r raw < "$VOLUME_TEST_HOME/raw"
    printf '[%s%%]\n' "$raw"
else
    printf '%s\n' "${6%\%}" > "$VOLUME_TEST_HOME/raw"
fi
"#;

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The service's own process: nothing without the environment [`started`] gives it.
#[test]
fn serves_when_started_by_another_test() {
    let Some(home) = std::env::var_os(HOME) else {
        return;
    };
    let home = Path::new(&home);
    let place = Place {
        bus: home.join("bus"),
        mixer: Some(("fixture".into(), "Speaker".into())),
        kept: Some(home.join("kept")),
    };
    let bus = Bus::new(&place.bus).unwrap();
    pai_ipc::robot_outcome::start(&bus, Actor::Voice, "voice").unwrap();
    let control = place.speaker().unwrap();
    // As `pai-sound` does before it lets anything sound.
    control.over().unwrap();
    if home.join("warns").exists() {
        control.warns().unwrap();
    }
    let speaker = Speaker::open(&place, Some(control), &bus).unwrap();
    let caller = Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some("pai-act.service".into()),
    };
    let callers = &[Writer::new("pai-act.service", "root")];
    let mut server =
        Server::bind_private_for_test(&bus, VOLUME_CALL, TYPE, "volume", callers, caller).unwrap();
    serve(&mut server, speaker, &AtomicBool::new(false), &Instant::now).unwrap();
}

fn started(home: &Path) -> Process {
    Process(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "serves_when_started_by_another_test"])
            .env(HOME, home)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", home.join("bin").display()),
            )
            .env("PAI_OUTPUT_CAPS", "off")
            .env("PAI_REQUESTED_AUDIO", "off")
            .spawn()
            .unwrap(),
    )
}

fn home(raw: u8) -> tempfile::TempDir {
    let home = tempfile::tempdir_in("/tmp").unwrap();
    for folder in ["bin", "kept", "bus"] {
        fs::create_dir(home.path().join(folder)).unwrap();
    }
    fs::write(home.path().join("raw"), format!("{raw}\n")).unwrap();
    let script = home.path().join("bin/amixer");
    fs::write(&script, AMIXER).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    home
}

fn raw(home: &Path) -> String {
    fs::read_to_string(home.join("raw"))
        .unwrap()
        .trim()
        .to_owned()
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn said(bus: &Bus) -> Option<SpeakerVolume> {
    let kept = bus.latest(SpeakerVolume::TOPIC).unwrap()?;
    Some(kept.parse().unwrap())
}

fn ask(bus: &Bus, id: &str, body: Value) -> Value {
    Client::new_private(bus, VOLUME_CALL, TYPE, "act")
        .unwrap()
        .call(id, &body, Duration::from_secs(5))
        .unwrap()
}

#[test]
fn the_start_sets_the_kept_level_back_and_each_act_ends_once() {
    let home = home(80);
    fs::write(home.path().join("kept/kept-volume"), "40\n").unwrap();
    let bus = Bus::new(home.path().join("bus")).unwrap();
    let mut told = pai_ipc::act_ends::ends(&bus, "t").unwrap();
    let _service = started(home.path());
    until("the level said", || said(&bus).is_some());
    assert_eq!(raw(home.path()), "40");
    assert_eq!(said(&bus).unwrap().volume, 40);
    let log = fs::read_to_string(home.path().join("log")).unwrap();
    // The write and its readback: the level said needs no read of its own.
    assert_eq!(log.lines().collect::<Vec<_>>(), ["-q", "sget"]);

    let up = json!({"op":"call","name":"volume_up","args":{},"id":"ask-7","cause":"line.3"});
    assert_eq!(ask(&bus, "one", up)["ok"], true);
    // A read is no act.
    let level = json!({"op":"call","name":"volume_level","args":{}});
    assert_eq!(ask(&bus, "two", level)["result"]["level"]["raw"], 60);
    // Muted twice: the second changes nothing, and its end says so.
    for id in ["ask-8", "ask-9"] {
        let mute = json!({"op":"call","name":"volume_mute","args":{},"id":id});
        assert_eq!(ask(&bus, id, mute)["ok"], true);
    }
    let wrong = json!({"op":"call","name":"volume_to","args":{"volume":101}});
    assert_eq!(ask(&bus, "three", wrong)["ok"], false);
    let mut outcomes = Vec::new();
    while let Some(message) = told.recv(Duration::from_millis(500)).unwrap() {
        outcomes.push(message.parse::<RobotOutcome>().unwrap());
    }
    assert_eq!(outcomes.len(), 4, "{outcomes:?}");
    let up = &outcomes[0];
    assert_eq!(up.ask, "ask-7");
    assert_eq!(up.cause.as_deref(), Some("line.3"));
    assert_eq!((up.who, up.outcome), (Actor::Voice, Went::Did));
    assert_eq!(up.what, "volume_up");
    let effects: Vec<_> = outcomes.iter().map(|end| end.effect).collect();
    let (changed, already) = (Some(Effect::Changed), Some(Effect::Already));
    assert_eq!(effects, [changed, changed, already, None], "{outcomes:?}");
    assert_eq!(outcomes[3].outcome, Went::Dropped);
    assert_eq!(outcomes[3].why.as_deref(), Some("bad_request"));
}

/// A person's mute is never undone by a restart, and their unmute gives back their level.
#[test]
fn a_restart_leaves_the_persons_mute_and_its_level() {
    for mute in [
        json!({"op":"call","name":"volume_mute","args":{}}),
        json!({"op":"call","name":"volume_to","args":{"volume":0}}),
    ] {
        let home = home(45);
        let bus = Bus::new(home.path().join("bus")).unwrap();
        let service = started(home.path());
        until("the level said", || said(&bus).is_some());
        assert_eq!(ask(&bus, "mute", mute)["ok"], true);
        // Killed right after the answer; the codec comes up loud, as a boot leaves it.
        drop(service);
        fs::write(home.path().join("raw"), "80\n").unwrap();
        let _again = started(home.path());
        until("muted again", || raw(home.path()) == "0");
        let unmute = json!({"op":"call","name":"volume_unmute","args":{}});
        assert_eq!(ask(&bus, "unmute", unmute)["ok"], true);
        assert_eq!(raw(home.path()), "45");
        assert!(!home.path().join("kept/kept-mute").exists());
    }
}

/// The program is killed in the middle of a warning: the person's level is back at the next start, also one they chose while it
/// was raised, and also on a lamp where nobody has ever changed it.
#[test]
fn a_program_killed_in_the_middle_of_a_warning_leaves_the_persons_volume() {
    for chosen in [None, Some(60)] {
        let home = home(45);
        let bus = Bus::new(home.path().join("bus")).unwrap();
        fs::write(home.path().join("warns"), "").unwrap();
        let service = started(home.path());
        until("raised, and the level said", || {
            raw(home.path()) == "100" && said(&bus).is_some()
        });
        assert_eq!(said(&bus).unwrap().volume, 45, "nobody is told of another");
        if let Some(level) = chosen {
            let to = json!({"op":"call","name":"volume_to","args":{"volume":level}});
            assert_eq!(ask(&bus, "to", to)["ok"], true);
            assert_eq!(raw(home.path()), "100", "the warning goes on");
        }
        drop(service);
        assert_eq!(raw(home.path()), "100");
        fs::remove_file(home.path().join("warns")).unwrap();
        let _again = started(home.path());
        let own = chosen.unwrap_or(45).to_string();
        until("as it was", || raw(home.path()) == own);
    }
}
