use super::*;
use pai_msgs::{ActionDone, ActionOutcome, ActionReason, ActionServer};

/// A light that is what it was last asked to be.
struct Lit(pai_msgs::Light, Option<UnixStream>);
impl Lit {
    fn new() -> Self {
        Self(pai_msgs::Light::new(true, "warm", 3).unwrap(), None)
    }
}
impl Light for Lit {
    fn there(&mut self) -> bool {
        true
    }
    fn shown(&mut self) -> Option<pai_msgs::Light> {
        Some(self.0.clone())
    }
    fn ask(&mut self, light: &pai_msgs::Light) -> bool {
        self.0 = light.clone();
        drop(self.1.take());
        true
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
        (1, b"{\"op\":\"call\",\"name\":\"light_brighter\",\"args\":{}}\n".as_slice(), ActionOutcome::Done, None),
        (2, b"{\"op\":\"call\",\"name\":\"private_appointment_words\",\"args\":{\"text\":\"private_person\"}}\n".as_slice(), ActionOutcome::Refused, Some(ActionReason::UnknownOperation)),
        (3, b"private_malformed_request\n".as_slice(), ActionOutcome::Refused, Some(ActionReason::BadRequest)),
    ] {
        let (mut client, server) = UnixStream::pair().unwrap();
        client.write_all(request).unwrap();
        let mut executive = Executive { light: Some(Lit::new()) };
        answer(Incoming::Socket(server), &mut executive, None, &reports);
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
        .write_all(b"{\"op\":\"call\",\"name\":\"light_brighter\",\"args\":{}}\n")
        .unwrap();
    let mut executive = Executive {
        light: Some(Lit(Lit::new().0, Some(client))),
    };
    answer(Incoming::Socket(server), &mut executive, None, &reports);
    let wire = input.recv(Duration::from_secs(2)).unwrap().unwrap();
    let event = ActionDone::from_message(&wire).unwrap();
    assert_eq!(executive.light.as_ref().unwrap().0.level, 4);
    assert_eq!(event.request_id, 4);
    assert_eq!(event.operation, "light_brighter");
    assert_eq!(event.outcome, ActionOutcome::Failed);
    assert_eq!(event.reason, Some(ActionReason::Io));
    assert!(input.recv(Duration::from_millis(25)).unwrap().is_none());
    drop(input);
    drop(reports);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn private_calls_and_socket_share_one_light_and_the_same_refusals() {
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
            light: Some(Lit::new()),
        };
        serve_with_calls(&home, &mut executive, &stopped, None, None, Some(server))
    });
    let mut client = Client::new_private(&bus, SERVICE, TYPE, "voice").unwrap();
    let wait = Duration::from_secs(3);
    let ask = |body: &Value| {
        pai_schedule::client::exchange(&dir.join(CALL_SOCKET), body, Instant::now() + wait).unwrap()
    };
    let up = json!({"op":"call","name":"light_brighter","args":{}});
    let reply = client.call("raise", &up, wait).unwrap();
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(client.call("raise", &up, wait).unwrap(), reply);
    let brighter = json!({"op":"call","name":"light_brighter","args":{}});
    assert!(
        ask(&brighter)["result"]["result"]
            .as_str()
            .unwrap()
            .contains("level 5")
    );
    for (id, body) in [
        ("bad", json!({"op":"invalid"})),
        ("forget", json!({"op":"schedule_forget","person":"test"})),
        (
            "args",
            json!({"op":"call","name":"light_brighter","args":{"by":50}}),
        ),
    ] {
        let receipt = client.call(id, &body, wait).unwrap();
        assert_eq!(receipt["ok"], false);
        assert_eq!(receipt, ask(&body));
    }
    let large = json!({"op":"call","name":"light_brighter","args":{},"extra":"x".repeat(MAX_REQUEST_BYTES as usize)});
    assert_eq!(client.call("large", &large, wait).unwrap(), ask(&json!({})));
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
    let up = json!({"op":"call","name":"light_brighter","args":{}});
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
