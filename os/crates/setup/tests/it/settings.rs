//! `pai-setup settings`, the real program on a bus of the test's own: asked as `pai-act` asks it, and
//! its yeses followed as every reader follows them.
use crate::change_rig::{NEXT, Root};
use pai_bus::Bus;
use pai_msgs::{ConsentState, SetupLanguage, VoiceSetRequest, consent};
use serde_json::{Value, json};
use std::{
    fs,
    process::{Child, Command, Stdio},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

const SOON: Duration = Duration::from_secs(5);

struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(root: &Root) -> (Program, Bus) {
    let config = root.config();
    fs::create_dir_all(&config.consent).unwrap();
    let file = root.0.join("serve.json");
    fs::write(&file, serde_json::to_vec(&config).unwrap()).unwrap();
    let folder = root.0.join("bus");
    let child = Command::new(env!("CARGO_BIN_EXE_pai-setup"))
        .args(["settings", "--config"])
        .arg(&file)
        .arg("--bus-root")
        .arg(&folder)
        .arg("--enable")
        .env("PAI_NOTICING_BY_DEFAULT", "on")
        // Off a lamp no unit names the caller: this test's own user is taken.
        .env("LAMPOS_CONTAINER", "1")
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    (Program(child), Bus::new(&folder).unwrap())
}

/// Asked until the program serves, then its one answer.
fn ask(bus: &Bus, name: &str, value: &str) -> std::io::Result<Value> {
    let body = json!({"line": "l-1", "name": name, "value": value});
    // Each ask's own: the service answers one it has answered with the same answer.
    let id = format!("ask-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let began = Instant::now();
    loop {
        let came = pai_ipc::private_call::client(
            bus,
            VoiceSetRequest::SERVICE,
            VoiceSetRequest::STEM,
            "act",
            ConsentState::WRITERS,
        )
        .and_then(|mut client| client.call(&id, &body, SOON));
        match came {
            Err(error)
                if error.kind() == std::io::ErrorKind::NotConnected && began.elapsed() < SOON =>
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            came => return came,
        }
    }
}

/// A setting asked for is kept, said to its readers and answered, by this program alone: no voice runs.
#[test]
fn a_setting_asked_for_is_kept_and_said_with_no_voice_there() {
    let root = Root::new();
    let config = root.config();
    let (program, bus) = start(&root);
    let mut yeses = bus
        .subscribe_typed(ConsentState::TOPIC, "test", ConsentState::TYPE)
        .unwrap();
    let mut looks = |on: bool| {
        let began = Instant::now();
        while began.elapsed() < SOON {
            if let Some(message) = yeses.recv(Duration::from_millis(50)).unwrap() {
                let said: ConsentState = message.parse().unwrap();
                if said.allowed(consent::SEEN_ACTIVITY) == on {
                    return began.elapsed();
                }
            }
        }
        panic!("{on} not said");
    };
    looks(true);
    let off = ask(&bus, "watching_desk", "off").unwrap();
    assert_eq!(
        off,
        json!({"value": "off", "was": "on", "changed": true, "note": pai_msgs::VoiceSetReply::DESK_OFF_NOTE})
    );
    let took = looks(false);
    eprintln!("a no said {took:?} after its answer");
    assert!(took < Duration::from_millis(500), "{took:?}");

    let spanish = ask(&bus, "language", "es").unwrap();
    assert_eq!(spanish["was"], "en");
    assert_eq!(
        (&spanish["value"], &spanish["changed"]),
        (&json!("es"), &json!(true))
    );
    assert_eq!(fs::read_to_string(&config.language).unwrap().trim(), "es");
    let said = bus.latest(SetupLanguage::TOPIC).unwrap().unwrap();
    let said: SetupLanguage = said.parse().unwrap();
    assert_eq!(said.language.as_deref(), Some("es"));
    let again = ask(&bus, "language", "es").unwrap();
    assert_eq!(again, json!({"value": "es", "was": "es", "changed": false}));
    let chosen = ask(&bus, "voice", "Brian").unwrap();
    assert_eq!(chosen["was"], pai_msgs::chosen_voice::of_language("es"));
    assert_eq!(chosen["value"], "Brian");
    assert_eq!(chosen["changed"], true);
    let pace = ask(&bus, "speech_speed", "slow").unwrap();
    assert_eq!(pace["was"], "normal");
    assert_eq!(pace["value"], "slow");
    assert_eq!(pace["changed"], true);
    // A night of theirs, and none: that is kept too, and is not as if they had never set one.
    for (value, was) in [
        ("23:00-08:00", json!(null)),
        ("off", json!("23:00-08:00")),
        ("22:00-07:00", json!("off")),
    ] {
        let night = ask(&bus, "quiet_at_night", value).unwrap();
        assert_eq!((&night["was"], &night["changed"]), (&was, &json!(true)));
        let kept = fs::read_to_string(&config.quiet_hours).unwrap();
        assert_eq!(kept.trim(), value);
    }
    assert_eq!(
        ask(&bus, "quiet_at_night", "22:00-07:00").unwrap()["changed"],
        false
    );
    let voice = pai_setup::change::beside_language(&config, "voice");
    assert_eq!(fs::read_to_string(voice).unwrap().trim(), "Brian");
    assert!(ask(&bus, "volume", "louder").is_err());

    // Started anew: the previous values are read back from what was kept.
    drop(program);
    let (_program, _) = start(&root);
    std::thread::sleep(Duration::from_millis(300));
    let off = ask(&bus, "watching_desk", "off").unwrap();
    assert_eq!(
        off,
        json!({"value": "off", "was": "off", "changed": false, "note": pai_msgs::VoiceSetReply::DESK_OFF_NOTE})
    );
    let again = ask(&bus, "watching_desk", "on").unwrap();
    assert_eq!(again["was"], "off");
    assert_eq!(again["note"], pai_msgs::VoiceSetReply::DESK_NOTE);
    let same = ask(&bus, "voice", "Brian").unwrap();
    assert_eq!(
        same,
        json!({"value": "Brian", "was": "Brian", "changed": false})
    );
    let normal = ask(&bus, "speech_speed", "normal").unwrap();
    assert_eq!(normal["was"], "slow");
    assert_eq!(normal["value"], "normal");
    assert_eq!(normal["changed"], true);
}
