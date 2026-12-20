use super::*;
use crate::{Options, days::Days, forgot::ForgotOut, store::LocalTime};
use pai_bus::service::{Caller, Client};
use pai_msgs::MemoryForgot;
use serde_json::json;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    thread,
};

const PERSON: &str = "p-0123456789abcdef";
const NOW: u64 = 1_791_892_800_000;
const WAIT: Duration = Duration::from_secs(5);

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn socket(path: &Path, body: Value) -> Value {
    let mut stream = UnixStream::connect(path).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    writeln!(stream, "{body}").unwrap();
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply).unwrap();
    serde_json::from_str(&reply).unwrap()
}

fn client(bus: &Bus, op: Operation) -> Client {
    // Every service private, forget too (a deletion request is private).
    let (name, ty, _) = op.descriptor();
    Client::new_private(bus, name, ty, "voice").unwrap()
}

#[test]
fn each_unit_has_only_its_own_operations() {
    let person = json!({"op":"forget_person","person":PERSON});
    let facts = json!({"op":"forget_app_facts","source":"app:gym-coach"});
    for (writer, input, allowed) in [
        (CLOUD, &person, true),
        (CLOUD, &facts, false),
        (CONTROL, &facts, true),
        (CONTROL, &person, false),
    ] {
        assert_eq!(
            Operation::Forget
                .line(Some(writer.unit), input.clone())
                .is_ok(),
            allowed
        );
        for op in [Operation::Remember, Operation::Recall] {
            assert!(op.line(Some(writer.unit), json!({})).is_err());
        }
        assert!(
            Operation::Forget
                .line(Some(writer.unit), json!({"op":"forget_all"}))
                .is_err()
        );
    }
    for bad in [
        json!({"op":"forget_person","person":"everyone"}),
        json!({"op":"forget_person","person":PERSON,"also":true}),
    ] {
        assert!(Operation::Forget.line(Some(CLOUD.unit), bad).is_err());
    }
    assert!(
        Operation::Forget
            .line(
                Some(CONTROL.unit),
                json!({"op":"forget_app_facts","source":"computer:dev-1"})
            )
            .is_err()
    );
    assert!(Operation::Forget.line(None, person).is_err());
    assert_eq!(
        Operation::Forget
            .result(r#"{"ok":true,"removed":1,"exchanges_token":13}"#)
            .unwrap(),
        json!({"ok":true,"removed":1})
    );
}

/// The tests that run a whole server over a Days store take turns: opening
/// a store is the slow part of their first call, and two at once on a busy
/// machine pushed one first call past its wait (Reviewer 4 on #11841).
fn one_store_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    static STORES: std::sync::Mutex<()> = std::sync::Mutex::new(());
    STORES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// The same bus, server loop, SQLite Days and socket protocol used in the
// application. Only the kernel's unit name is supplied on a non-systemd host.
#[test]
fn writes_replay_once_and_both_transports_invalidate_recall() {
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lms{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let path = scratch.0.join("m");
    let narrow = scratch.0.join("f");
    let bus_root = scratch.0.join("b");
    let bus = Bus::new(&bus_root).unwrap();
    let mut forgot = bus
        .subscribe_typed(MemoryForgot::TOPIC, "observer", MemoryForgot::TYPE)
        .unwrap();
    let mut server = Server::bind(&path)
        .unwrap()
        .forget_socket(&narrow, rustix::process::getegid().as_raw())
        .unwrap()
        .telling_forgets(ForgotOut::on(&bus_root).unwrap());
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(VOICE.unit.into()),
            };
            service::Server::bind_private_for_test(&bus, name, ty, "memory", allowed, caller)
        })
        .unwrap();
    let mut receipts = bus.subscribe("memory/remember/done", "watch").unwrap();
    let mut replies = bus.subscribe("memory/recall/reply", "watch").unwrap();
    let stop = server.stopper();
    let options = Options {
        dir: scratch.0.join("store"),
        keep_days: 30,
        local: LocalTime::Offset(0),
    };
    let worker = thread::spawn(move || {
        let mut store = Days::open(options, NOW).unwrap();
        let mut logs = Vec::new();
        server
            .run(&mut store, &mut || NOW, &mut |line| {
                logs.push(line.to_owned())
            })
            .unwrap();
        logs
    });
    // Memory serves once its store is open, which on a busy machine took
    // longer than one call's wait (it timed out at the base too, #11841).
    let deadline = std::time::Instant::now() + 4 * WAIT;
    while !scratch.0.join("ready").exists() {
        assert!(!worker.is_finished(), "memory ended before it was ready");
        assert!(std::time::Instant::now() < deadline, "memory never ready");
        thread::sleep(Duration::from_millis(10));
    }
    let mut remember = client(&bus, Operation::Remember);
    let mut recall = client(&bus, Operation::Recall);
    let mut forget = client(&bus, Operation::Forget);
    let keep = json!({"person":PERSON,"text":"private apricot","at_unix_ms":NOW});
    let read = json!({"person":PERSON,"query":"private"});
    assert_eq!(
        remember.call("", &keep, WAIT).unwrap_err().kind(),
        io::ErrorKind::InvalidInput
    );
    let first = remember.call("keep1", &keep, WAIT).unwrap();
    let receipt = receipts
        .recv(WAIT)
        .unwrap()
        .unwrap()
        .parse::<Value>()
        .unwrap();
    assert_eq!(receipt["status"], "ok");
    for word in [PERSON, "private apricot", "keep1"] {
        assert!(!receipt.to_string().contains(word));
    }
    assert!(first["id"].is_u64());
    assert_eq!(remember.call("keep1", &keep, WAIT).unwrap(), first);
    assert!(
        recall
            .call("wrong", &json!({"op":"forget_all","person":PERSON}), WAIT)
            .is_err()
    );
    assert!(
        forget
            .call(
                "wrong",
                &json!({"op":"remember","text":"other","at_unix_ms":NOW}),
                WAIT
            )
            .is_err()
    );
    let entries = recall.call("read1", &read, WAIT).unwrap();
    assert_eq!(entries["entries"].as_array().unwrap().len(), 1);
    assert!(entries.to_string().contains("private apricot"));
    assert!(replies.recv(Duration::from_millis(50)).unwrap().is_none());
    assert_eq!(
        recall
            .call(
                "other",
                &json!({"person":"p-1111111111111111","query":"private"}),
                WAIT
            )
            .unwrap()["entries"],
        json!([])
    );
    let erase = json!({"op":"forget_all","person":PERSON});
    let removed = forget.call("erase1", &erase, WAIT).unwrap();
    assert_eq!(removed["removed"], 1);
    assert!(forgot.recv(WAIT).unwrap().is_some());
    assert_eq!(
        recall.call("read1", &read, WAIT).unwrap()["entries"],
        json!([])
    );
    // A retry after a forget must neither restore the old entry nor remove
    // a new one. Both cached write receipts survive a socket transaction.
    assert_eq!(remember.call("keep1", &keep, WAIT).unwrap(), first);
    assert_eq!(
        socket(
            &path,
            json!({"op":"recall","person":PERSON,"query":"private"})
        )["entries"],
        json!([])
    );
    assert_eq!(
        socket(
            &path,
            json!({"op":"remember","person":PERSON,"text":"private cedar","at_unix_ms":NOW})
        )["ok"],
        true
    );
    assert_eq!(forget.call("erase1", &erase, WAIT).unwrap(), removed);
    assert!(forgot.recv(Duration::from_millis(50)).unwrap().is_none());
    assert!(
        recall
            .call("read2", &read, WAIT)
            .unwrap()
            .to_string()
            .contains("private cedar")
    );
    assert_eq!(socket(&path, erase)["removed"], 1);
    assert_eq!(
        recall.call("read2", &read, WAIT).unwrap()["entries"],
        json!([])
    );
    assert_eq!(remember.call("keep2", &keep, WAIT).unwrap()["ok"], true);
    assert!(
        recall
            .call("read3", &read, WAIT)
            .unwrap()
            .to_string()
            .contains("private apricot")
    );
    assert_eq!(
        socket(&narrow, json!({"op":"forget_person","person":PERSON}))["ok"],
        true
    );
    assert_eq!(
        recall.call("read3", &read, WAIT).unwrap()["entries"],
        json!([])
    );
    stop.stop();
    assert!(!worker.join().unwrap().join("\n").contains("private"));
}

/// The mind may recall, and only recall.
#[test]
fn the_mind_recalls_and_never_writes_or_forgets() {
    assert!(
        Operation::Recall
            .line(Some(MIND.unit), json!({"query":"tea"}))
            .is_ok()
    );
    assert!(
        Operation::Remember
            .line(Some(MIND.unit), json!({"text":"x"}))
            .is_err()
    );
    assert!(
        Operation::Forget
            .line(Some(MIND.unit), json!({"op":"forget_all"}))
            .is_err()
    );
    let (_, _, callers) = Operation::Recall.descriptor();
    assert!(callers.contains(&MIND));
}

/// Recall ahead of the turn, through the application's own server loop,
/// Days store, socket and bus: the voice having named a known person, their
/// speech opening a voice turn is recalled at once and said ready on `memory/ahead` with no words; the
/// mind's `memory/recall` with `ahead` takes what was kept; a forget drops
/// it.
#[test]
fn a_line_opening_is_recalled_ahead_and_the_mind_takes_it() {
    use crate::ahead::{self, MemoryAhead, State};
    use pai_msgs::{ClockStamp, PersonActivity};
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lma{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let path = scratch.0.join("m");
    let bus_root = scratch.0.join("b");
    let bus = Bus::new(&bus_root).unwrap();
    let mut said = bus
        .subscribe_typed(ahead::TOPIC, "observer", ahead::TYPE)
        .unwrap();
    let mut server = Server::bind(&path).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(MIND.unit.into()),
            };
            service::Server::bind_private_for_test(&bus, name, ty, "memory", allowed, caller)
        })
        .unwrap();
    server.recalling_ahead(&bus_root).unwrap();
    let stop = server.stopper();
    let options = Options {
        dir: scratch.0.join("store"),
        keep_days: 30,
        local: LocalTime::Offset(0),
    };
    let worker = thread::spawn(move || {
        let mut store = Days::open(options, NOW).unwrap();
        server.run(&mut store, &mut || NOW, &mut |_| {}).unwrap();
    });
    let deadline = std::time::Instant::now() + 4 * WAIT;
    while !scratch.0.join("ready").exists() {
        assert!(!worker.is_finished(), "memory ended before it was ready");
        assert!(std::time::Instant::now() < deadline, "memory never ready");
        thread::sleep(Duration::from_millis(10));
    }
    let kept = socket(
        &path,
        json!({"op":"remember","person":PERSON,"text":"likes green tea","at_unix_ms":NOW}),
    );
    assert_eq!(kept["ok"], true, "{kept}");
    let mut recall = client(&bus, Operation::Recall);
    // As the mind asks: it holds a slot, never memory's id.
    let ahead = json!({"ahead": true});
    assert_eq!(
        recall.call("early", &ahead, WAIT).unwrap_err().to_string(),
        "none"
    );

    let mut voice = bus
        .publisher_declared(
            PersonActivity::TOPIC,
            &PersonActivity::declaration(),
            "voice",
        )
        .unwrap();
    let mut line = |turn: u64| {
        voice
            .publish_json(
                pai_ipc::monotonic_us(),
                &PersonActivity {
                    stamp: ClockStamp {
                        clock_id: "ahead-test".into(),
                        at_us: 1,
                        sequence: turn,
                    },
                    session_id: "s1".into(),
                    turn,
                    request: turn,
                    speaking: true,
                },
            )
            .unwrap();
    };
    // The voice says its activity every 100 ms while the person speaks; so
    // does this, until memory has said what is awaited (one message lasts
    // 300 ms, and a busy machine can pass it over). Never waits forever.
    fn until_said(
        said: &mut pai_bus::Subscriber,
        line: &mut dyn FnMut(u64),
        turn: u64,
        done: &dyn Fn(&MemoryAhead) -> bool,
    ) -> MemoryAhead {
        let deadline = std::time::Instant::now() + 4 * WAIT;
        let mut seen = Vec::new();
        loop {
            line(turn);
            while let Some(message) = said.recv(Duration::from_millis(100)).unwrap() {
                assert!(!String::from_utf8_lossy(&message.payload).contains("tea"));
                let ahead: MemoryAhead = message.parse().unwrap();
                if done(&ahead) {
                    return ahead;
                }
                seen.push(ahead);
            }
            assert!(std::time::Instant::now() < deadline, "not said: {seen:?}");
        }
    }
    // The voice named the person (the remember above), but no known person
    // is alone in view: a line is not recalled for them.
    let stranger = until_said(&mut said, &mut line, 3, &|ahead| ahead.line.is_some());
    assert_eq!(
        (stranger.line.as_deref(), stranger.known, stranger.state),
        (Some("voice-s1-3"), false, State::None)
    );
    // The world view counts one person in view, and known.
    let mut world = bus
        .publisher_declared(
            pai_msgs::WorldState::TOPIC,
            &pai_msgs::WorldState::declaration(),
            "lamp_world",
        )
        .unwrap();
    world
        .publish_json(
            pai_ipc::monotonic_us(),
            &json!({"people_in_view":1,"known_in_view":1}),
        )
        .unwrap();
    // The eyes know the person at the lamp: memory asks them once, as
    // pai-memory, when the line opens.
    let eyes = pai_ipc::eyes_who::fake_eyes(
        &bus_root,
        "pai-memory.service",
        vec![json!({"name": "Generated Person", "id": PERSON, "names_rev": 1, "rev": 1})],
    );
    // What was said before this line: nothing kept.
    while let Some(message) = said.recv(Duration::ZERO).unwrap() {
        assert_ne!(message.parse::<MemoryAhead>().unwrap().state, State::Ready);
    }
    let ready = until_said(&mut said, &mut line, 4, &|ahead| {
        ahead.state == State::Ready
    });
    assert_eq!(ready.line.as_deref(), Some("voice-s1-4"));
    assert!(ready.known && ready.entries >= 1, "{ready:?}");
    // From the line opening to the recall kept: what the mind no longer waits.
    eprintln!("recall ahead took {:?} ms", ready.took_ms);
    let answer = recall.call("mind1", &ahead, WAIT).unwrap();
    assert_eq!(answer["ahead"], "voice-s1-4");
    // Recalled for the one the eyes knew, asked once as `{"known":true}`.
    assert_eq!(eyes.join().unwrap(), [json!({"known": true})]);
    // A caller naming that person gets it too; one naming another known
    // person's turn gets nothing.
    let theirs = recall
        .call("voice1", &json!({"ahead": true, "person": PERSON}), WAIT)
        .unwrap();
    assert_eq!(theirs["ahead"], "voice-s1-4");
    assert_eq!(
        recall
            .call(
                "other1",
                &json!({"ahead": true, "person": "p-fedcba9876543210"}),
                WAIT
            )
            .unwrap_err()
            .to_string(),
        "none"
    );
    assert!(
        answer["entries"].to_string().contains("likes green tea"),
        "{answer}"
    );
    // The mind's own words recall still goes to the store.
    let found = recall
        .call("mind2", &json!({"person":PERSON,"query":"tea"}), WAIT)
        .unwrap();
    assert!(
        found["entries"].to_string().contains("green tea"),
        "{found}"
    );

    let gone = socket(&path, json!({"op":"forget_all"}));
    assert_eq!(gone["ok"], true, "{gone}");
    assert_eq!(
        recall.call("mind3", &ahead, WAIT).unwrap_err().to_string(),
        "none"
    );
    stop.stop();
    worker.join().unwrap();
}
