use super::*;
use pai_msgs::{ActionDone, ActionOutcome, ActionReason, ActionServer};

struct Sound(u8, Option<UnixStream>);
impl Mixer for Sound {
    fn get(&mut self) -> io::Result<u8> {
        Ok(self.0)
    }
    fn set(&mut self, level: u8) -> io::Result<()> {
        self.0 = level;
        drop(self.1.take());
        Ok(())
    }
}
struct NoLight;
impl Light for NoLight {
    fn there(&mut self) -> bool {
        false
    }
    fn shown(&mut self) -> Option<pai_msgs::Light> {
        None
    }
    fn ask(&mut self, _: &pai_msgs::Light) -> bool {
        false
    }
}

#[test]
fn socket_call_answers_once_then_reports_without_private_input() {
    let root = std::path::PathBuf::from(format!(
        "/tmp/aa-{}-{}",
        std::process::id(),
        pai_ipc::monotonic_us()
    ));
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut input = bus
        .subscribe_typed(ActionDone::TOPIC, "t", ActionDone::TYPE)
        .unwrap();
    let reports = pai_ipc::actions_done::Reporter::new(&bus, ActionServer::Actions).unwrap();
    for (id, request, state, reason) in [
        (1, b"{\"op\":\"call\",\"name\":\"volume_up\",\"args\":{}}\n".as_slice(), ActionOutcome::Done, None),
        (2, b"{\"op\":\"call\",\"name\":\"private_appointment_words\",\"args\":{\"text\":\"private_person\"}}\n".as_slice(), ActionOutcome::Refused, Some(ActionReason::UnknownOperation)),
        (3, b"private_malformed_request\n".as_slice(), ActionOutcome::Refused, Some(ActionReason::BadRequest)),
    ] {
        let (mut client, server) = UnixStream::pair().unwrap();
        client.write_all(request).unwrap();
        let mut executive = Executive { sound: Some(crate::sound::Volume::new(Sound(50, None), 100)), light: None::<NoLight> };
        answer(Incoming::Socket(server), &mut executive, None, None, None, &Instant::now, &reports);
        let mut line = String::new();
        BufReader::new(client).read_line(&mut line).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["ok"], state == ActionOutcome::Done);
        let wire = input.recv(Duration::from_secs(2)).unwrap().unwrap();
        let event = ActionDone::from_message(&wire).unwrap();
        assert_eq!(event.request_id, id);
        assert_eq!(event.outcome, state);
        assert_eq!(event.reason, reason);
        assert!(!String::from_utf8_lossy(&wire.payload).contains("private"));
        assert!(input.recv(Duration::from_millis(25)).unwrap().is_none());
    }
    // Mutation can succeed before the final write fails. The receipt
    // must describe that failure, without claiming the action rolled back.
    // Close the caller during the mutation, after socket setup and parsing.
    let (mut client, server) = UnixStream::pair().unwrap();
    client
        .write_all(b"{\"op\":\"call\",\"name\":\"volume_up\",\"args\":{}}\n")
        .unwrap();
    let mut executive = Executive {
        sound: Some(crate::sound::Volume::new(Sound(50, Some(client)), 100)),
        light: None::<NoLight>,
    };
    answer(
        Incoming::Socket(server),
        &mut executive,
        None,
        None,
        None,
        &Instant::now,
        &reports,
    );
    let wire = input.recv(Duration::from_secs(2)).unwrap().unwrap();
    let event = ActionDone::from_message(&wire).unwrap();
    assert_eq!(executive.sound.as_ref().unwrap().observed(), Some(70));
    assert_eq!(event.request_id, 4);
    assert_eq!(event.operation, "volume_up");
    assert_eq!(event.outcome, ActionOutcome::Failed);
    assert_eq!(event.reason, Some(ActionReason::Io));
    assert!(input.recv(Duration::from_millis(25)).unwrap().is_none());
    drop(input);
    drop(reports);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn owner_effect_survives_reply_failure_beside_unchanged_legacy_receipt() {
    use pai_msgs::{ActionCapability, ActionDoneV2, ActionEffectResult, VolumeDirection};
    let root = tempfile::Builder::new()
        .prefix("avr-")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mut input = bus
        .subscribe_typed(ActionDone::TOPIC, "t", ActionDone::TYPE)
        .unwrap();
    let receipts = pai_ipc::actions_done::Reporter::new(&bus, ActionServer::Actions).unwrap();
    let evidence = pai_ipc::action_evidence::Reporter::new(
        &bus,
        ActionServer::Actions,
        &[ActionCapability::Volume],
    )
    .unwrap();
    let (mut client, server) = UnixStream::pair().unwrap();
    client
        .write_all(b"{\"op\":\"call\",\"name\":\"volume_up\",\"args\":{}}\n")
        .unwrap();
    let mut executive = Executive {
        sound: Some(crate::sound::Volume::new(Sound(50, Some(client)), 100).reporting(evidence)),
        light: None::<NoLight>,
    };
    answer(
        Incoming::Socket(server),
        &mut executive,
        None,
        None,
        None,
        &Instant::now,
        &receipts,
    );
    let mut seen_receipt = false;
    let mut seen_effect = false;
    for _ in 0..2 {
        let wire = input.recv(Duration::from_secs(2)).unwrap().unwrap();
        match ActionDoneV2::from_message(&wire).unwrap() {
            ActionDoneV2::Receipt(receipt) => {
                assert!(!seen_receipt);
                seen_receipt = true;
                assert_eq!(receipt.request_id, 1);
                assert_eq!(receipt.operation, "volume_up");
                assert_eq!(receipt.outcome, ActionOutcome::Failed);
                assert_eq!(receipt.reason, Some(ActionReason::Io));
                assert!(
                    serde_json::from_slice::<Value>(&wire.payload)
                        .unwrap()
                        .get("v2")
                        .is_none()
                );
            }
            ActionDoneV2::Observation(observation) => {
                assert!(!seen_effect);
                seen_effect = true;
                assert_eq!(
                    observation.v2.effect.effect_result,
                    ActionEffectResult::Applied
                );
                assert_eq!(observation.v2.effect.volume_direction, VolumeDirection::Up);
            }
        }
    }
    assert!(seen_receipt && seen_effect);
    assert!(input.recv(Duration::from_millis(25)).unwrap().is_none());
}

#[test]
fn owner_effect_survives_apps_additional_level_read_failure() {
    use pai_msgs::{ActionCapability, ActionDoneV2, ActionEffectResult, VolumeDirection};
    struct ThirdReadFails {
        raw: u8,
        reads: u8,
    }
    impl Mixer for ThirdReadFails {
        fn get(&mut self) -> io::Result<u8> {
            self.reads += 1;
            if self.reads == 3 {
                Err(io::Error::other("app read failed"))
            } else {
                Ok(self.raw)
            }
        }
        fn set(&mut self, raw: u8) -> io::Result<()> {
            self.raw = raw;
            Ok(())
        }
    }
    let root = tempfile::Builder::new()
        .prefix("ava-")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mut input = bus
        .subscribe_typed(ActionDone::TOPIC, "t", ActionDone::TYPE)
        .unwrap();
    let reporter = pai_ipc::action_evidence::Reporter::new(
        &bus,
        ActionServer::Actions,
        &[ActionCapability::Volume],
    )
    .unwrap();
    let mut executive = Executive {
        sound: Some(
            crate::sound::Volume::new(ThirdReadFails { raw: 50, reads: 0 }, 100)
                .reporting(reporter),
        ),
        light: None::<NoLight>,
    };
    let response = executive
        .app_call("volume_step", &serde_json::json!({"step":"up"}))
        .unwrap();
    assert_eq!(response["ok"], false);
    assert_eq!(executive.sound.as_ref().unwrap().observed(), None);
    let wire = input.recv(Duration::from_secs(2)).unwrap().unwrap();
    let ActionDoneV2::Observation(observation) = ActionDoneV2::from_message(&wire).unwrap() else {
        panic!("owner effect")
    };
    assert_eq!(
        observation.v2.effect.effect_result,
        ActionEffectResult::Applied
    );
    assert_eq!(observation.v2.effect.volume_direction, VolumeDirection::Up);
    assert!(input.recv(Duration::from_millis(25)).unwrap().is_none());
}

#[test]
fn private_calls_and_socket_share_one_mixer_and_the_same_refusals() {
    use pai_bus::service::{Caller, Client};
    use serde_json::json;
    let root = tempfile::tempdir_in("/tmp").unwrap();
    let bus = pai_bus::Bus::new(root.path().join("b")).unwrap();
    let dir = root.path().join("actions");
    let caller = Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some("pai-voice.service".into()),
    };
    let server =
        Server::bind_private_for_test(&bus, SERVICE, TYPE, "actions", CALLERS, caller).unwrap();
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let home = dir.clone();
    let handle = std::thread::spawn(move || {
        let mut executive = Executive {
            sound: Some(crate::sound::Volume::new(Sound(50, None), 100)),
            light: None::<NoLight>,
        };
        serve_with_calls(
            &home,
            &mut executive,
            &stopped,
            None,
            None,
            None,
            None,
            None,
            Some(server),
        )
    });
    let mut client = Client::new_private(&bus, SERVICE, TYPE, "voice").unwrap();
    let wait = Duration::from_secs(3);
    let ask = |body: &Value| {
        pai_schedule::client::exchange(&dir.join(CALL_SOCKET), body, Instant::now() + wait).unwrap()
    };
    let up = json!({"op":"call","name":"volume_up","args":{}});
    let reply = client.call("raise", &up, wait).unwrap();
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(client.call("raise", &up, wait).unwrap(), reply);
    let level = json!({"op":"call","name":"volume_level","args":{}});
    assert_eq!(ask(&level)["level"]["volume"], 70);
    assert_eq!(client.call("read", &level, wait).unwrap(), ask(&level));
    for (id, body) in [
        ("bad", json!({"op":"invalid"})),
        ("caps", json!({"op":"caps_get"})),
        ("forget", json!({"op":"schedule_forget","person":"test"})),
        (
            "args",
            json!({"op":"call","name":"volume_up","args":{"by":50}}),
        ),
    ] {
        let receipt = client.call(id, &body, wait).unwrap();
        assert_eq!(receipt["ok"], false);
        assert_eq!(receipt, ask(&body));
    }
    let large = json!({"op":"call","name":"volume_up","args":{},"extra":"x".repeat(MAX_REQUEST_BYTES as usize)});
    assert_eq!(client.call("large", &large, wait).unwrap(), ask(&json!({})));
    assert_eq!(ask(&level)["level"]["volume"], 70);
    // The same volume as a setting (contract 0.167): told as it is now, and whether it was so.
    let mut set = |id: &str, name: &str, value: &str| {
        let args = json!({"name": name, "value": value});
        let body = json!({"op": "call", "name": "set_setting", "args": args});
        client.call(id, &body, wait).unwrap()
    };
    let now = |value: u8| json!({"name": "volume", "value": value});
    assert_eq!(set("s1", "volume", "40")["result"], now(40));
    let again = set("s2", "volume", "40");
    assert_eq!(again["result"]["already"], true, "{again}");
    assert_eq!(set("s3", "volume", "mute")["result"], now(0));
    assert_eq!(set("s4", "volume", "unmute")["result"], now(40));
    for (id, name, value) in [("s5", "volume", "101"), ("s6", "reports", "off")] {
        assert_eq!(set(id, name, value)["ok"], false, "{name} {value}");
    }
    assert_eq!(ask(&level)["level"]["volume"], 40);
    stop.store(true, Ordering::Release);
    handle.join().unwrap().unwrap();
}

/// `pai-act` is an `actions/call` caller, for what the lamp's minds ask; a unit the list does not
/// name is refused before the executive, the talker's own included (contract 0.161).
#[test]
fn private_calls_take_pai_act_and_refuse_a_stranger() {
    use pai_bus::service::{Caller, Client};
    use serde_json::json;
    let root = tempfile::tempdir_in("/tmp").unwrap();
    let bus = pai_bus::Bus::new(root.path().join("b")).unwrap();
    let wait = Duration::from_secs(3);
    let up = json!({"op":"call","name":"volume_up","args":{}});
    let as_unit = |unit: &str| Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some(unit.into()),
    };
    let ask = |id: &'static str| {
        let bus = bus.clone();
        let up = up.clone();
        std::thread::spawn(move || {
            Client::new_private(&bus, SERVICE, TYPE, "act")
                .unwrap()
                .call(id, &up, wait)
        })
    };

    // `pai-act` runs as pai; a development host has no pai account, so its asks come as root here,
    // with the rest of the list as it is.
    assert!(CALLERS.contains(&pai_bus::Writer::new("pai-act.service", "pai")));
    let callers: Vec<pai_bus::Writer> = CALLERS
        .iter()
        .map(|writer| match writer.unit {
            "pai-act.service" => pai_bus::Writer::new(writer.unit, "root"),
            _ => *writer,
        })
        .collect();
    let mut server = Server::bind_private_for_test(
        &bus,
        SERVICE,
        TYPE,
        "actions",
        &callers,
        as_unit("pai-act.service"),
    )
    .unwrap();
    let asked = ask("act");
    let request = server.recv(wait).unwrap().expect("pai-act is taken");
    assert_eq!(request.caller.unit.as_deref(), Some("pai-act.service"));
    server.reply(request, Ok(json!({"ok": true}))).unwrap();
    assert_eq!(asked.join().unwrap().unwrap(), json!({"ok": true}));
    drop(server);

    let mut server = Server::bind_private_for_test(
        &bus,
        SERVICE,
        TYPE,
        "actions",
        CALLERS,
        as_unit("pai-mind.service"),
    )
    .unwrap();
    let denied = ask("stranger");
    assert!(server.recv(Duration::from_millis(500)).unwrap().is_none());
    assert_eq!(
        denied.join().unwrap().unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
}
