use super::*;
use crate::{Options, days::Days, forgot::ForgotOut, store::LocalTime};
use pai_bus::service::{Caller, Client};
use pai_msgs::MemoryForgot;
use serde_json::json;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::{fs::DirBuilderExt, net::UnixStream},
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
                unit: Some(MIND.unit.into()),
            };
            let allowed = rooted(allowed);
            service::Server::bind_private_for_test(&bus, name, ty, "memory", &allowed, caller)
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
    // #10709's A42: a person's name goes to `pai-skills` alone; this test's
    // callers are all the mind's, so it is refused, with nothing said.
    let mut person = client(&bus, Operation::Person);
    assert!(
        person
            .call("name1", &pai_msgs::memory_person::ask_owner(), WAIT)
            .is_err()
    );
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
    let erase = json!({"op":"forget_person","person":PERSON,"said":true});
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

/// Control can ask for one bit through the real private service. Nothing
/// else, even when attached to a valid owner check, reaches recall.
#[test]
fn control_only_gets_an_owner_bit() {
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!(
        "/tmp/lmc{}-{}",
        std::process::id(),
        pai_bus::monotonic_us()
    ));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let bus = Bus::new(scratch.0.join("b")).unwrap();
    let store_dir = scratch.0.join("store");
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&store_dir)
        .unwrap();
    let mut server = Server::bind(&scratch.0.join("m")).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(CONTROL.unit.into()),
            };
            let allowed: Vec<_> = allowed
                .iter()
                .map(|w| {
                    if *w == CONTROL {
                        Writer::new(CONTROL.unit, "root")
                    } else {
                        *w
                    }
                })
                .collect();
            service::Server::bind_private_for_test(&bus, name, ty, "memory", &allowed, caller)
        })
        .unwrap();
    let pages = crate::pages::Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    let owner = scratch.0.join("owner");
    fs::write(&owner, "Robin").unwrap();
    server.keeping_pages(pages.owner_file(Some(owner)));
    let stop = server.stopper();
    let worker = thread::spawn(move || {
        let mut store = Days::open(
            Options {
                dir: store_dir,
                keep_days: 30,
                local: LocalTime::Offset(0),
            },
            NOW,
        )
        .unwrap();
        server.run(&mut store, &mut || NOW, &mut |_| {}).unwrap();
    });
    let mut recall = client(&bus, Operation::Recall);
    let id = pai_msgs::known::person_id("Robin");
    for (person, yes) in [(id.as_str(), true), (PERSON, false)] {
        assert_eq!(
            recall
                .call(person, &json!({"is_owner":person}), WAIT)
                .unwrap(),
            json!({"owner":yes})
        );
    }
    for (i, body) in [
        json!({}),
        json!({"query":"tea"}),
        json!({"ahead":"q"}),
        json!({"op":"said_by"}),
        json!({"is_owner":"Robin"}),
        json!({"is_owner":null}),
        json!({"is_owner":id,"op":"recall"}),
        json!({"is_owner":id,"ahead":"q"}),
        json!({"is_owner":id,"query":"tea"}),
    ]
    .iter()
    .enumerate()
    {
        let why = recall.call(&format!("bad-{i}"), body, WAIT).unwrap_err();
        assert!(why.to_string().contains("not allowed"), "{why}");
    }
    stop.stop();
    worker.join().unwrap();
}

/// The mind recalls, keeps what it is asked to keep and journals the lines it
/// answers (Brain v3: the talk has no other writer), and has only one thing
/// of the room's forgotten (contract 0.105).
#[test]
fn the_mind_recalls_keeps_journals_and_forgets_one_thing_alone() {
    assert!(
        Operation::Recall
            .line(Some(MIND.unit), json!({"query":"tea"}))
            .is_ok()
    );
    for (body, op) in [
        (json!({"text":"x"}), "keep"),
        (json!({"op":"remember","text":"x"}), "keep"),
        (json!({"op":"append","heard":"h","said":"s"}), "append"),
        (
            json!({"op":"found","id":1,"at_unix_ms":1,"text":"t"}),
            "found",
        ),
    ] {
        let line = Operation::Remember.line(Some(MIND.unit), body).unwrap();
        let line: Value = serde_json::from_slice(&line).unwrap();
        assert_eq!(line["op"], op);
    }
    for body in [
        json!({"op":"recall","query":"tea"}),
        json!({"op":"forget_all"}),
        json!({"op":"kept"}),
    ] {
        assert!(Operation::Remember.line(Some(MIND.unit), body).is_err());
    }
    let about = json!({"op":"forget_about","about":[["tea"]]});
    assert!(
        Operation::Forget
            .line(Some(MIND.unit), about.clone())
            .is_ok()
    );
    for unit in [CLOUD.unit, CONTROL.unit, LEARN.unit] {
        assert!(Operation::Forget.line(Some(unit), about.clone()).is_err());
    }
    for body in [json!({"op":"forget_all"}), json!({"op":"forget","id":1})] {
        assert!(Operation::Forget.line(Some(MIND.unit), body).is_err());
    }
    for op in [Operation::Recall, Operation::Remember, Operation::Forget] {
        let (_, _, callers) = op.descriptor();
        assert!(callers.contains(&MIND));
    }
}

/// A thing told again in the same words is one kept thing, of the day it was last said, and a recall gives
/// it with that day. The same words of somebody else, or of nobody known, are another thing. A wish is
/// kept once.
#[test]
fn what_is_said_again_is_one_thing_of_the_last_time_for_whoever_said_it() {
    use pai_msgs::memory_asked::Keep;
    const OTHER: &str = "p-fedcba9876543210";
    const DAY: u64 = 86_400_000;
    const DENTIST: &str = "The dentist is on Friday.";
    let _turn = one_store_at_a_time();
    let dir = PathBuf::from(format!("/tmp/lmt{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let scratch = Scratch(dir.clone());
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let options = Options {
        dir: scratch.0.clone(),
        keep_days: 30,
        local: LocalTime::Offset(0),
    };
    let mut store = Days::open(options, NOW).unwrap();
    let ask = |store: &mut Days, op: Operation, body: Value| -> Value {
        let line = op.line(Some(MIND.unit), body).unwrap();
        let answer = crate::days_protocol::answer(store, &line, NOW);
        op.result(&answer.line).unwrap()
    };
    let said = |store: &mut Days, who: Option<&str>, at: u64, text: &str| {
        let mut body = json!({"op": "remember", "text": text, "at_unix_ms": at});
        if let Some(who) = who {
            body["speaker"] = who.into();
        }
        assert_eq!(ask(store, Operation::Remember, body)["ok"], true);
    };
    let kept = |store: &mut Days| -> Vec<(u64, Value, String)> {
        let body = json!({"with_room": true, "fused": true, "person": PERSON, "query": "dentist"});
        let found = ask(store, Operation::Recall, body);
        let all = found["entries"].as_array().unwrap().iter();
        let of = |e: &Value| {
            (
                e["at_unix_ms"].as_u64().unwrap(),
                e["speaker"].clone(),
                e["text"].as_str().unwrap().to_owned(),
            )
        };
        all.filter(|e| e["kind"] == "kept").map(of).collect()
    };
    let (first, last) = (NOW - 20 * DAY, NOW - 6 * DAY);
    said(&mut store, Some(PERSON), first, DENTIST);
    said(&mut store, Some(PERSON), last, "the dentist is on friday");
    assert_eq!(
        kept(&mut store),
        [(last, json!("this"), "the dentist is on friday".to_owned())]
    );
    // Somebody else's Friday, and one nobody was seen to say, are their own.
    said(&mut store, Some(OTHER), last + 1, DENTIST);
    said(&mut store, None, last + 2, DENTIST);
    said(&mut store, None, last + 3, DENTIST);
    let all = kept(&mut store);
    let whose: Vec<_> = all
        .iter()
        .map(|(at, whose, _)| (*at, whose.clone()))
        .collect();
    assert_eq!(
        whose,
        [
            (last, json!("this")),
            (last + 1, json!("other")),
            (last + 3, Value::Null)
        ]
    );
    let wish = |store: &mut Days, text| {
        let keep = serde_json::to_value(Keep::of(Some(PERSON), NOW, text).unwrap()).unwrap();
        ask(store, Operation::Remember, keep)["id"]
            .as_u64()
            .unwrap()
    };
    let quiet = wish(&mut store, "Never sing.");
    assert_eq!(wish(&mut store, "never sing"), quiet);
    assert_ne!(wish(&mut store, "Always sing."), quiet);
}

/// What the talk keeps or corrects is kept whole or not at all, and it is told which: the end of what
/// somebody said is not lost behind an "I'll keep that". Bytes count, as they are what is held.
#[test]
fn what_the_talk_keeps_is_kept_whole_or_not_at_all() {
    let _turn = one_store_at_a_time();
    let dir = PathBuf::from(format!("/tmp/lmholds{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let scratch = Scratch(dir.clone());
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let options = Options {
        dir: scratch.0.clone(),
        keep_days: 30,
        local: LocalTime::Offset(0),
    };
    let mut store = Days::open(options, NOW).unwrap();
    let ask = |store: &mut Days, body: Value| {
        let line = Operation::Remember.line(Some(MIND.unit), body).unwrap();
        let answer = crate::days_protocol::answer(store, &line, NOW);
        Operation::Remember.result(&answer.line)
    };
    let kept = |store: &mut Days| -> Vec<String> {
        let line = json!({"op": "kept", "max_bytes": 16_384}).to_string();
        let answer = crate::days_protocol::answer(store, line.as_bytes(), NOW);
        let answer: Value = serde_json::from_str(&answer.line).unwrap();
        let all = answer["entries"].as_array().unwrap().iter();
        all.map(|e| e["text"].as_str().unwrap().to_owned())
            .collect()
    };
    let most = crate::store::TEXT_BYTES;
    let (fits, longer) = ("ờ".repeat(most / 3), "ờ".repeat(most / 3 + 1));
    let id = ask(&mut store, json!({"text": fits, "at_unix_ms": NOW})).unwrap()["id"].clone();
    let right =
        |text: &str| json!({"text": text, "at_unix_ms": NOW, "replaces": id, "shown": [id]});
    for body in [json!({"text": longer, "at_unix_ms": NOW}), right(&longer)] {
        assert_eq!(ask(&mut store, body), Err("too_long".to_owned()));
        assert_eq!(kept(&mut store), std::slice::from_ref(&fits));
    }
    // Spaces that aren't kept don't count.
    let spaced = format!("  she  is   called Hannah{}", " ".repeat(most));
    assert_eq!(ask(&mut store, right(&spaced)).unwrap()["ok"], true);
    assert_eq!(kept(&mut store), ["she is called Hannah"]);
}

/// What a person asked of the lamp is kept beside their own things, for the mind alone and in its
/// one shape; the other list is another person's or the room's, and one can't be taken back there.
#[test]
fn what_was_asked_of_the_lamp_is_kept_for_that_person_until_they_take_it_back() {
    use pai_msgs::memory_asked::{Keep, TakeBack};
    let _turn = one_store_at_a_time();
    let dir = PathBuf::from(format!("/tmp/lma{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let scratch = Scratch(dir.clone());
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let options = Options {
        dir,
        keep_days: 30,
        local: LocalTime::Offset(0),
    };
    let mut store = Days::open(options, NOW).unwrap();
    let ask = |store: &mut Days, op: Operation, body: Value| -> Value {
        let line = op.line(Some(MIND.unit), body).unwrap();
        let answer = crate::days_protocol::answer(store, &line, NOW);
        op.result(&answer.line).unwrap()
    };
    let keep = |person, text| serde_json::to_value(Keep::of(person, NOW, text).unwrap()).unwrap();
    let back = |person, id| serde_json::to_value(TakeBack::of(person, id)).unwrap();
    let told = |store: &mut Days, person| -> Vec<String> {
        let list = crate::asked::list(store, person, NOW).unwrap();
        list.into_iter().map(|one| one.text).collect()
    };
    for (person, text) in [
        (Some(PERSON), "Never tell them the weather."),
        (Some(PERSON), "Be a pirate."),
        (None, "Keep answers short."),
    ] {
        ask(&mut store, Operation::Remember, keep(person, text));
    }
    assert_eq!(
        told(&mut store, Some(PERSON)),
        ["Never tell them the weather.", "Be a pirate."]
    );
    assert_eq!(told(&mut store, None), ["Keep answers short."]);
    // The stream's page of it says whose each is, and leaves the owner's name out as every page
    // does; with no owner known, it is the room's alone.
    let ana = pai_msgs::known::person_id("Ana");
    ask(
        &mut store,
        Operation::Remember,
        keep(Some(&ana), "Call me Ana, not Banana."),
    );
    let page = |store: &mut Days, owner: Option<&crate::told::Owner>| {
        crate::asked::page(store, owner, NOW).unwrap().text
    };
    let typed = (ana.clone(), Some("Ana".to_owned()));
    let rooms = "- somebody here: Keep answers short.\n";
    assert_eq!(
        page(&mut store, Some(&typed)),
        format!("- the person you live with: Call me the person, not Banana.\n{rooms}")
    );
    assert_eq!(page(&mut store, None), rooms);
    // Known by their own word (contract 0.366), with a name for the eyes or none; and what they asked
    // before the eyes knew their face stands there too.
    let theirs = "- the person you live with: Never tell them the weather.\n\
                  - the person you live with: Be a pirate.\n";
    let unnamed = (PERSON.to_owned(), None);
    assert_eq!(page(&mut store, Some(&unnamed)), format!("{theirs}{rooms}"));
    let named = (PERSON.to_owned(), Some("Ana".to_owned()));
    let both = page(&mut store, Some(&named));
    assert!(
        both.contains(theirs) && both.contains("Call me the person"),
        "{both}"
    );
    // What is between the lamp and whoever asked it: whole for them, and on no list that others are told.
    for person in [Some(PERSON), None] {
        let secret = Keep::of(person, NOW, "Leave out the party.").unwrap();
        let secret = serde_json::to_value(secret.secret(true)).unwrap();
        ask(&mut store, Operation::Remember, secret);
    }
    let hidden = pai_msgs::memory_asked::TO_ITSELF;
    assert_eq!(
        told(&mut store, Some(PERSON)).last().unwrap(),
        "Leave out the party."
    );
    assert_eq!(told(&mut store, None).last().unwrap(), hidden);
    // The page's text is for the opening, whoever is there. Beside its line the owner's has its words, for a
    // moment with them alone.
    let theirs = crate::asked::page(&mut store, Some(&unnamed), NOW).unwrap();
    assert_eq!(theirs.check(), Ok(()));
    assert!(!theirs.text.contains("party"), "{}", theirs.text);
    assert_eq!(theirs.text.matches(hidden).count(), 2, "{}", theirs.text);
    let whole = theirs.each.iter().filter(|one| one.text.contains("party"));
    let whole: Vec<_> = whole
        .map(|one| (one.person.as_deref(), one.secret))
        .collect();
    assert_eq!(whole, [(Some(PERSON), true)]);
    let names = crate::told::Names::default();
    let all = crate::asked::page_of_all(&mut store, None, &names, NOW).unwrap();
    assert_eq!(all.text.matches(hidden).count(), 2, "{}", all.text);
    assert!(!all.text.contains("party"));
    // Nor is a visitor's lost: it has its words and what it waits for, beside a line that hides them.
    let once = Keep::once(Some(PERSON), NOW, "when I'm back", "call the bank").unwrap();
    let once = serde_json::to_value(once.secret(true)).unwrap();
    let id = ask(&mut store, Operation::Remember, once)["id"]
        .as_u64()
        .unwrap();
    let all = crate::asked::page_of_all(&mut store, None, &names, NOW).unwrap();
    assert!(!all.text.contains("bank"), "{}", all.text);
    let waits: Vec<_> = (all.each.iter())
        .filter_map(|one| Some((one.person.as_deref(), one.when.as_deref()?, one.id)))
        .collect();
    assert_eq!(waits, [(Some(PERSON), "when I'm back", Some(id))]);
    ask(&mut store, Operation::Forget, back(Some(PERSON), id));
    // Taken back by its number, as any other: by whoever's line said so, or by the stream once somebody heard it.
    for (person, unit) in [(Some(PERSON), MIND.unit), (None, THOUGHT.unit)] {
        let list = crate::asked::list(&mut store, person, NOW).unwrap();
        let back = back(person, list.last().unwrap().id);
        let line = Operation::Forget.line(Some(unit), back).unwrap();
        let answer = crate::days_protocol::answer(&mut store, &line, NOW);
        let gone = Operation::Forget.result(&answer.line).unwrap();
        assert_eq!(gone["removed"], 1);
    }
    // The stream has no other forget, and keeps nothing for anybody.
    for (op, body) in [
        (
            Operation::Forget,
            json!({"op": "forget_about", "about": [["party"]]}),
        ),
        (
            Operation::Forget,
            json!({"op": "forget_person", "person": PERSON, "said": true}),
        ),
        (Operation::Forget, json!({"op": "forget_all"})),
        (Operation::Forget, json!({})),
        (Operation::Remember, keep(None, "Be loud.")),
    ] {
        assert!(op.line(Some(THOUGHT.unit), body.clone()).is_err(), "{body}");
    }
    // One for a time is told until the clock is past it, and by nobody after.
    let quiet = Keep::of(Some(&ana), NOW, "Say nothing until noon.").unwrap();
    let quiet = serde_json::to_value(quiet.until(Some(NOW + 60_000))).unwrap();
    ask(&mut store, Operation::Remember, quiet);
    for (at, holds) in [(NOW, true), (NOW + 59_999, true), (NOW + 60_000, false)] {
        let list = crate::asked::list(&mut store, Some(&ana), at).unwrap();
        let theirs = list.iter().any(|one| one.text == "Say nothing until noon.");
        let page = crate::asked::page(&mut store, Some(&typed), at).unwrap();
        assert_eq!(
            (theirs, page.text.contains("Say nothing until noon.")),
            (holds, holds)
        );
        // It says when that was asked and when it ends, so whoever has it asks again then.
        let quiet = (page.each.iter()).find(|one| one.text == "Say nothing until noon.");
        let times = quiet.map(|one| (one.at_unix_ms, one.until_unix_ms));
        assert_eq!(times, holds.then_some((NOW, Some(NOW + 60_000))));
        assert_eq!(
            page.each.len(),
            page.text.lines().count(),
            "each line of it"
        );
        assert_eq!(page.check(), Ok(()));
    }
    // One that takes another's place comes as that one goes, whosever list it stood on.
    let listed = |store: &mut Days, person| crate::asked::list(store, person, NOW).unwrap();
    let instead = |store: &mut Days, person, text, whose, old| {
        let wish = Keep::of(person, NOW, text).unwrap();
        let wish = wish.in_place_of(Some(TakeBack::of(whose, old)));
        ask(
            store,
            Operation::Remember,
            serde_json::to_value(wish).unwrap(),
        )
    };
    let short = listed(&mut store, None)[0].id;
    let long = instead(&mut store, None, "Keep answers long.", None, short);
    assert_eq!(told(&mut store, None), ["Keep answers long."]);
    // Said again in its own words, it stays.
    let long = long["id"].as_u64().unwrap();
    let again = instead(&mut store, None, "Keep answers long.", None, long);
    assert_eq!(again["id"], long);
    assert_eq!(told(&mut store, None), ["Keep answers long."]);
    // The room's becomes theirs; and in the words of one they have already, that one alone is left.
    let sing = "Sing at noon.";
    instead(&mut store, Some(PERSON), sing, None, long);
    assert!(told(&mut store, None).is_empty());
    let theirs = listed(&mut store, Some(PERSON));
    let sings = theirs.last().unwrap();
    assert_eq!((theirs.len(), sings.text.as_str()), (3, sing));
    let whose = Some(PERSON);
    let left = instead(&mut store, whose, "Be a pirate.", whose, sings.id);
    assert_eq!(left["id"], theirs[1].id);
    let both = ["Never tell them the weather.", "Be a pirate."];
    assert_eq!(told(&mut store, whose), both);
    // One that is gone already was changed since they were told of it: nothing is kept beside what holds now.
    let wish = Keep::of(None, NOW, "Keep answers short.").unwrap();
    let wish = wish.in_place_of(Some(TakeBack::of(None, long)));
    let line = Operation::Remember.line(Some(MIND.unit), serde_json::to_value(wish).unwrap());
    let stale = crate::days_protocol::answer(&mut store, &line.unwrap(), NOW);
    let why = Operation::Remember.result(&stale.line);
    assert_eq!(why, Err(pai_msgs::memory_asked::CHANGED_SINCE.to_owned()));
    assert!(told(&mut store, None).is_empty());
    // What can't be kept takes nothing with it.
    ask(
        &mut store,
        Operation::Remember,
        keep(None, "Keep answers short."),
    );
    let short = listed(&mut store, None)[0].id;
    let late = json!({"op":"asked","at_unix_ms":u64::MAX,"text":"Keep answers long.",
        "takes":{"op":"asked_back","id":short}});
    let line = Operation::Remember.line(Some(MIND.unit), late).unwrap();
    let refused = crate::days_protocol::answer(&mut store, &line, NOW);
    assert!(refused.line.contains("bad_time"), "{}", refused.line);
    assert_eq!(told(&mut store, None), ["Keep answers short."]);
    // Nor does a write that fails halfway: the old one can't be erased, so the new one isn't there.
    let block =
        "CREATE TEMP TRIGGER stays BEFORE DELETE ON entries BEGIN SELECT RAISE(ABORT,'no'); END;";
    store.db.execute_batch(block).unwrap();
    let wish = Keep::of(None, NOW, "Keep answers long.").unwrap();
    let wish = wish.in_place_of(Some(TakeBack::of(None, short)));
    let wish = serde_json::to_value(wish).unwrap();
    let line = Operation::Remember.line(Some(MIND.unit), wish).unwrap();
    let failed = crate::days_protocol::answer(&mut store, &line, NOW);
    assert!(failed.line.contains(r#""ok":false"#), "{}", failed.line);
    assert_eq!(told(&mut store, None), ["Keep answers short."]);
    store.db.execute_batch("DROP TRIGGER stays").unwrap();
    let pirate = crate::asked::list(&mut store, Some(PERSON), NOW).unwrap()[1].id;
    let gone = ask(&mut store, Operation::Forget, back(None, pirate));
    assert_eq!(gone["removed"], 0, "the room asked nothing under that id");
    let gone = ask(&mut store, Operation::Forget, back(Some(PERSON), pirate));
    assert_eq!(gone["removed"], 1);
    assert_eq!(
        told(&mut store, Some(PERSON)),
        ["Never tell them the weather."]
    );
    // Nobody else's to ask, and no other shape.
    for unit in [THOUGHT.unit, LEARN.unit, CLOUD.unit] {
        assert!(
            Operation::Remember
                .line(Some(unit), keep(None, "x"))
                .is_err()
        );
        // The stream takes back what was asked for once, and asks for nothing.
        let takes_back = Operation::Forget.line(Some(unit), back(None, 1)).is_ok();
        assert_eq!(takes_back, unit == THOUGHT.unit, "{unit}");
    }
    for body in [
        json!({"op":"asked","text":"x"}),
        json!({"op":"asked","at_unix_ms":NOW,"text":"x","person":"r-0123456789abcdef"}),
        json!({"op":"asked","at_unix_ms":NOW,"text":"x","source_ids":[1]}),
        json!({"op":"asked","at_unix_ms":NOW,"text":"x","takes":{"op":"asked_back","id":0}}),
        json!({"op":"asked","at_unix_ms":NOW,"text":"x","takes":{"op":"forget","id":1}}),
    ] {
        assert!(Operation::Remember.line(Some(MIND.unit), body).is_err());
    }
    drop(scratch);
}

/// `allowed` with the mind and the action layer as root: these tests name their caller by uid 0,
/// as a host that builds this has no `pai`.
fn rooted(allowed: &[Writer]) -> Vec<Writer> {
    let root = |writer: &Writer| match *writer == MIND || *writer == ACT {
        true => Writer::new(writer.unit, "root"),
        false => *writer,
    };
    allowed.iter().map(root).collect()
}

/// What the mind journals is recalled by its words, each entry said as the
/// room's (`speaker: "unknown"`) when no person is named, and as the person's
/// own (`"this"`) when one is: through the application's server loop, Days store
/// and bus, the mind as the caller.
#[test]
fn the_minds_lines_are_recalled_and_say_whose_they_are() {
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lmm{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let bus_root = scratch.0.join("b");
    let bus = Bus::new(&bus_root).unwrap();
    let mut server = Server::bind(&scratch.0.join("m")).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(MIND.unit.into()),
            };
            service::Server::bind_private_for_test(
                &bus,
                name,
                ty,
                "memory",
                &rooted(allowed),
                caller,
            )
        })
        .unwrap();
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
    let mut remember = client(&bus, Operation::Remember);
    let mut recall = client(&bus, Operation::Recall);
    let heard = "I'm Sam, and my dog is called Biscuit";
    let line = json!({"op":"append","at_unix_ms":NOW - 60_000,"heard":heard,"said":"Hello Sam!"});
    assert_eq!(remember.call("line1", &line, WAIT).unwrap()["ok"], true);
    let keep = json!({"person":PERSON,"at_unix_ms":NOW - 1_000,"text":"takes tea with honey"});
    assert_eq!(remember.call("keep1", &keep, WAIT).unwrap()["ok"], true);
    let room = recall
        .call("read1", &json!({"query":"dog called"}), WAIT)
        .unwrap();
    let entries = room["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["speaker"], "unknown");
    assert_eq!(entries[0]["kind"], "exchange");
    assert_eq!(entries[0]["heard"], heard);
    let theirs = recall
        .call("read2", &json!({"person":PERSON,"query":"tea"}), WAIT)
        .unwrap();
    let entries = theirs["entries"].as_array().unwrap();
    assert!(!entries.is_empty());
    assert!(entries.iter().all(|entry| entry["speaker"] == "this"));
    assert!(theirs.to_string().contains("tea with honey"));
    // A person's own is never the room's, nor the room's theirs.
    assert_eq!(
        recall.call("read3", &json!({"query":"tea"}), WAIT).unwrap()["entries"],
        json!([])
    );
    stop.stop();
    worker.join().unwrap();
}

/// Contract 0.239: another known person's entry has their name and never their id; one with no name,
/// and one there is no room for in a message of the bus, says only that it is another's.
#[test]
fn an_entry_another_said_has_their_name_and_no_id() {
    const NAMELESS: &str = "p-00000000000000bb";
    let entry = |id: Option<&str>| {
        let mut entry = json!({"kind": "exchange", "heard": "I sing", "speaker": "this"});
        if let Some(id) = id {
            entry["speaker"] = json!("other");
            entry["speaker_id"] = json!(id);
        }
        entry
    };
    let name_of = |id: &str| (id == PERSON).then_some("Dmitri");
    let mut reply =
        json!({"ok": true, "entries": [entry(Some(PERSON)), entry(Some(NAMELESS)), entry(None)]});
    named(&mut reply, name_of);
    assert_eq!(reply["entries"][0]["name"], "Dmitri");
    assert_eq!(reply["entries"][1]["speaker"], "other");
    assert!(reply["entries"][1].get("name").is_none(), "{reply}");
    assert!(reply["entries"][2].get("name").is_none(), "{reply}");
    assert!(!reply.to_string().contains("p-0"), "{reply}");
    // Full to the last byte but for one name.
    let mut full = json!({"ok": true, "entries": [entry(Some(PERSON)), entry(Some(PERSON))]});
    let left = crate::days_protocol::ROOM_ANSWER - full.to_string().len();
    full["entries"][0]["heard"] = json!("a".repeat(left + "I sing".len() - 20));
    named(&mut full, name_of);
    assert_eq!(full["entries"][0]["name"], "Dmitri");
    assert!(full["entries"][1].get("name").is_none());
    assert!(!full.to_string().contains(PERSON));
    // A refusal, and an answer with no entries, stay what they are.
    let mut none = json!({"ok": true, "entries": []});
    named(&mut none, name_of);
    assert_eq!(none, json!({"ok": true, "entries": []}));
}

/// A store that counts how often everybody it knows is asked for, as each look at all that is told
/// does once.
struct Looks(Days, std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl Memory for Looks {
    fn answer(&mut self, line: &[u8], now_unix_ms: u64) -> protocol::Answer {
        let ask: Value = serde_json::from_slice(line).unwrap();
        if ask["op"] == "status" {
            self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        self.0.answer(line, now_unix_ms)
    }

    fn written_of(&mut self, id: &str) -> io::Result<crate::told::Written> {
        Memory::written_of(&mut self.0, id)
    }
}

/// The mind keeps a line of every answer, and a recall may wait behind it: memory doesn't read all
/// that is told again for one. A thing kept is told, and at midnight the next ask, whichever it is
/// and by either way in, finds the new day, with no quiet minute needed.
#[test]
fn a_line_kept_reads_nothing_again_and_the_first_ask_of_a_day_tells_it() {
    use std::sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    };
    const DAY_MS: u64 = 86_400_000;
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lmt{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let bus_root = scratch.0.join("b");
    let bus = Bus::new(&bus_root).unwrap();
    let path = scratch.0.join("m");
    let mut server = Server::bind(&path).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(MIND.unit.into()),
            };
            let allowed = rooted(allowed);
            service::Server::bind_private_for_test(&bus, name, ty, "memory", &allowed, caller)
        })
        .unwrap();
    let options = Options {
        dir: scratch.0.join("store"),
        keep_days: 30,
        local: LocalTime::Offset(0),
    };
    let store = Days::open(options, NOW).unwrap();
    server.keeping_pages(
        crate::pages::Pages::open(&scratch.0.join("store"), LocalTime::Offset(0), 30).unwrap(),
    );
    server.telling(crate::told::ToldOut::on_clock(&bus_root, crate::ahead::Clock::Host).unwrap());
    let stop = server.stopper();
    let looks = Arc::new(AtomicUsize::new(0));
    let now = Arc::new(AtomicU64::new(NOW));
    let mut counted = Looks(store, Arc::clone(&looks));
    let clock = Arc::clone(&now);
    let worker = thread::spawn(move || {
        let mut clock = || clock.load(Ordering::Relaxed);
        server.run(&mut counted, &mut clock, &mut |_| {}).unwrap();
    });
    let looked = || looks.load(Ordering::Relaxed);
    // What is told comes after the answer, so the next answer is there only once it is told.
    let settled = |recall: &mut Client, id: &str| {
        recall.call(id, &json!({"query":"dog"}), 4 * WAIT).unwrap();
    };
    let day = || bus.latest("memory/today").unwrap().unwrap().json().unwrap()["day"].clone();
    let mut remember = client(&bus, Operation::Remember);
    let mut recall = client(&bus, Operation::Recall);
    settled(&mut recall, "start");
    assert_eq!(looked(), 1, "at the start");
    let first = day();

    let line = json!({"op":"append","at_unix_ms":NOW,"heard":"hello","said":"Hi!"});
    assert_eq!(remember.call("line1", &line, WAIT).unwrap()["ok"], true);
    settled(&mut recall, "after a line");
    assert_eq!(looked(), 1, "a line kept changes nothing of it");
    // Whoever said one has it on their own topic at once, and nothing else is read for it.
    let line = json!({"op":"append","at_unix_ms":NOW,"heard":"my test is tomorrow","said":"Good luck!",
        "speaker":PERSON});
    assert_eq!(remember.call("line2", &line, WAIT).unwrap()["ok"], true);
    settled(&mut recall, "after a line of somebody's");
    assert_eq!(looked(), 1, "their topic alone");
    let theirs = bus.latest(&pai_msgs::person_topic(PERSON).unwrap());
    let theirs = theirs.unwrap().unwrap().json().unwrap();
    assert_eq!(theirs["last"][0]["heard"], "my test is tomorrow");
    let keep = json!({"person":PERSON,"at_unix_ms":NOW,"text":"takes tea with honey"});
    assert_eq!(remember.call("keep1", &keep, WAIT).unwrap()["ok"], true);
    settled(&mut recall, "after a thing kept");
    assert_eq!(looked(), 2, "a thing kept may");
    assert_eq!(day(), first);

    now.store(NOW + DAY_MS, Ordering::Relaxed);
    settled(&mut recall, "over midnight");
    settled(&mut recall, "and after");
    assert_eq!(looked(), 3, "once for the day");
    let second = day();
    assert_ne!(second, first);
    now.store(NOW + 2 * DAY_MS, Ordering::Relaxed);
    assert_eq!(
        socket(&path, json!({"op":"recall","query":"dog"}))["ok"],
        true
    );
    settled(&mut recall, "after the socket's");
    assert_eq!(looked(), 4);
    assert_ne!(day(), second);
    stop.stop();
    worker.join().unwrap();
}

/// A lamp that comes from an older build has a month of lines that no find by meaning knows. As the
/// lamp runs it, the tiers beside the store, they are all made findable at the model's own pace,
/// not some each quiet minute, and nobody has to ask for it. One line the model fails on is left
/// out, and isn't tried again and again.
#[test]
fn an_older_builds_lines_are_all_made_findable_with_nobody_asking() {
    use crate::{semantic::local, store::Person, tiers};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lmo{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let (_bus, server) = the_minds(&scratch);
    let dir = scratch.0.join("store");
    let options = Options {
        dir: dir.clone(),
        keep_days: 30,
        local: LocalTime::Offset(0),
    };
    let mut store = Days::open(options, NOW).unwrap();
    let lines = 3 * local::QUEUE;
    let known = Person::new(PERSON).unwrap();
    for n in 0..lines {
        let whose = if n % 2 == 0 {
            Person::everyone()
        } else {
            known.clone()
        };
        let heard = if n == 5 {
            "it fails"
        } else {
            "the dog is well"
        };
        store.append(&whose, NOW, heard, "Good.", &[]).unwrap();
    }
    let made = Arc::new(AtomicUsize::new(0));
    let asked = Arc::clone(&made);
    let embed = move |text: &str| {
        asked.fetch_add(1, Ordering::Relaxed);
        (text != "it fails")
            .then(|| vec![1.0])
            .ok_or("no".to_owned())
    };
    let backend = local::Local::new("test", Box::new(embed)).with_exchanges(true);
    store.enable_semantic(Box::new(backend)).unwrap();
    let options = tiers::Options::new(dir.clone(), tiers::Mode::Shadow, LocalTime::Offset(0));
    let mut store = tiers::Tiered::start(store, options);
    let stop = server.stopper();
    let worker = thread::spawn(move || {
        // What the loop's quiet minute does first; from here on the model's own pace drives it.
        store.idle().unwrap();
        server.run(&mut store, &mut || NOW, &mut |_| {}).unwrap();
    });
    let db = rusqlite::Connection::open(dir.join(crate::days::DATABASE)).unwrap();
    let findable = || -> usize {
        let count = "SELECT count(*) FROM semantic_vectors";
        db.query_row(count, [], |r| r.get(0)).unwrap()
    };
    let until = std::time::Instant::now() + 4 * WAIT;
    while findable() < lines - 1 {
        assert!(
            std::time::Instant::now() < until,
            "{} of {lines}",
            findable()
        );
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(100));
    assert_eq!(made.load(Ordering::Relaxed), lines, "each line once");
    stop.stop();
    worker.join().unwrap();
}

/// A bus in `scratch`, and memory's services on it, called as the mind.
fn the_minds(scratch: &Scratch) -> (Bus, Server) {
    let bus = Bus::new(scratch.0.join("b")).unwrap();
    let mut server = Server::bind(&scratch.0.join("m")).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(MIND.unit.into()),
            };
            let allowed = rooted(allowed);
            service::Server::bind_private_for_test(&bus, name, ty, "memory", &allowed, caller)
        })
        .unwrap();
    (bus, server)
}

/// Recall ahead of the turn, through the application's own server loop,
/// Days store, socket and bus: a line the voice places on the one known
/// person alone in view is recalled at once and said ready on
/// `memory/ahead` with no words; the mind's `memory/recall` with that line
/// takes what was kept, and nothing else does; a forget drops it, and so
/// does another person at the lamp.
#[test]
fn a_line_opening_is_recalled_ahead_and_the_mind_takes_it() {
    use crate::ahead::{self, MemoryAhead, State};
    use pai_msgs::{Called, HearingLine};
    use std::sync::{Arc, Mutex};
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
            service::Server::bind_private_for_test(
                &bus,
                name,
                ty,
                "memory",
                &rooted(allowed),
                caller,
            )
        })
        .unwrap();
    server
        .recalling_ahead(&bus_root, ahead::Clock::Host)
        .unwrap();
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
    let ahead = |line: &str| json!({"ahead": line});
    assert_eq!(
        recall
            .call("early", &ahead("l-1"), WAIT)
            .unwrap_err()
            .to_string(),
        "none"
    );

    // The world view counts one person in view, and known, at slot 0, said
    // every 100 ms as pai-world says it (a message lasts 3 s, and a busy
    // runner can pass one over), until the test ends.
    let mut world = bus
        .publisher_declared(
            pai_msgs::WorldState::TOPIC,
            &pai_msgs::WorldState::declaration(),
            "lamp_world",
        )
        .unwrap();
    let world_on = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let world_said = {
        let world_on = Arc::clone(&world_on);
        thread::spawn(move || {
            while world_on.load(std::sync::atomic::Ordering::SeqCst) {
                world
                    .publish_json(
                        pai_ipc::monotonic_us(),
                        &json!({"people_in_view":1,"known_in_view":1,"people":[{"known":true}]}),
                    )
                    .unwrap();
                thread::sleep(Duration::from_millis(100));
            }
        })
    };
    // The eyes know that person at the lamp, until `at_lamp` changes; every
    // ask is kept to look at.
    let at_lamp = Arc::new(Mutex::new(Some(PERSON.to_owned())));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let _eyes = {
        let (at_lamp, asked) = (Arc::clone(&at_lamp), Arc::clone(&asked));
        pai_ipc::eyes_who::fake_eyes_by(&bus_root, "pai-memory.service", usize::MAX, move |body| {
            asked.lock().unwrap().push(body.clone());
            let who = at_lamp.lock().unwrap().clone();
            Some(who.map_or(
                json!({"known": false}),
                |id| json!({"name": "Generated Person", "id": id, "names_rev": 1, "rev": 1}),
            ))
        })
    };

    let mut voice = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    let mut line = |id: &str, who: Option<u8>| {
        voice
            .publish_json(
                pai_ipc::monotonic_us(),
                &HearingLine {
                    name_in_line: None,
                    words_before_name: false,
                    since_name: false,
                    another_voice: false,
                    line: id.into(),
                    r#final: false,
                    called: Called {
                        open: false,
                        why: None,
                    },
                    who,
                    face: None,
                    faced: false,
                    start_us: 1,
                    until_us: None,
                    person_sure: None,
                    words: None,
                    sound: None,
                    opened: None,
                    care: false,
                    harm: false,
                    cut_answer: false,
                    words_unknown: false,
                    again: None,
                },
            )
            .unwrap();
    };
    // The voice says the line again while the person speaks; so does this,
    // until memory has said what is awaited (a busy machine can pass one
    // over). Never waits forever.
    fn until_said(
        said: &mut pai_bus::Subscriber,
        line: &mut dyn FnMut(&str, Option<u8>),
        id: &str,
        who: Option<u8>,
        done: &dyn Fn(&MemoryAhead) -> bool,
    ) -> MemoryAhead {
        let deadline = std::time::Instant::now() + 4 * WAIT;
        let mut seen: Vec<MemoryAhead> = Vec::new();
        let mut placed = std::time::Instant::now();
        loop {
            // Memory asks the eyes once per placement: when they answered too late (a busy
            // machine), the voice takes the placement back and places the line again. Not
            // sooner than memory can have answered, or a placement is left over for later.
            if who.is_some()
                && placed.elapsed() > Duration::from_secs(1)
                && seen
                    .last()
                    .is_some_and(|last| last.line.as_deref() == Some(id) && !last.known)
            {
                line(id, None);
                thread::sleep(Duration::from_millis(50));
                placed = std::time::Instant::now();
            }
            line(id, who);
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
    // A line the voice places on nobody (someone off camera speaks while the
    // known person sits there): nothing is recalled, and the eyes are not
    // asked.
    let unplaced = until_said(&mut said, &mut line, "l-3", None, &|ahead| {
        ahead.line.as_deref() == Some("l-3")
    });
    assert_eq!((unplaced.known, unplaced.state), (false, State::None));
    assert!(asked.lock().unwrap().is_empty());
    assert_eq!(
        recall
            .call("off", &ahead("l-3"), WAIT)
            .unwrap_err()
            .to_string(),
        "none"
    );

    // A line placed on the known person alone in view.
    let ready = until_said(&mut said, &mut line, "l-4", Some(0), &|ahead| {
        ahead.line.as_deref() == Some("l-4") && ahead.state == State::Ready
    });
    assert_eq!(ready.line.as_deref(), Some("l-4"));
    assert!(ready.known && ready.entries >= 1, "{ready:?}");
    // From the line opening to the recall kept: what the mind no longer waits.
    eprintln!("recall ahead took {:?} ms", ready.took_ms);
    let answer = recall.call("mind1", &ahead("l-4"), WAIT).unwrap();
    assert_eq!(answer["ahead"], "l-4");
    assert!(
        answer["entries"].to_string().contains("likes green tea"),
        "{answer}"
    );
    // Asked only as `{"known":true}`.
    assert!(
        asked
            .lock()
            .unwrap()
            .iter()
            .all(|body| *body == json!({"known": true}))
    );
    // Another line's id, or the newest line, gets nothing.
    for wrong in [ahead("l-3"), json!({"ahead": true})] {
        assert_eq!(
            recall.call("wrong", &wrong, WAIT).unwrap_err().to_string(),
            "none",
            "{wrong}"
        );
    }
    // A caller naming that person gets it too; one naming another known
    // person's turn gets nothing.
    let theirs = recall
        .call("voice1", &json!({"ahead": "l-4", "person": PERSON}), WAIT)
        .unwrap();
    assert_eq!(theirs["ahead"], "l-4");
    assert_eq!(
        recall
            .call(
                "other1",
                &json!({"ahead": "l-4", "person": "p-fedcba9876543210"}),
                WAIT
            )
            .unwrap_err()
            .to_string(),
        "none"
    );
    // The mind's own words recall still goes to the store.
    let found = recall
        .call("mind2", &json!({"person":PERSON,"query":"tea"}), WAIT)
        .unwrap();
    assert!(
        found["entries"].to_string().contains("green tea"),
        "{found}"
    );
    // A forget drops what was kept.
    let gone = socket(&path, json!({"op":"forget_all"}));
    assert_eq!(gone["ok"], true, "{gone}");
    assert_eq!(
        recall
            .call("mind3", &ahead("l-4"), WAIT)
            .unwrap_err()
            .to_string(),
        "none"
    );

    // Kept again for the next line; then the person leaves and another
    // known person sits down within the same line: what was kept goes.
    let kept = socket(
        &path,
        json!({"op":"remember","person":PERSON,"text":"likes green tea","at_unix_ms":NOW}),
    );
    assert_eq!(kept["ok"], true, "{kept}");
    until_said(&mut said, &mut line, "l-5", Some(0), &|ahead| {
        ahead.line.as_deref() == Some("l-5") && ahead.state == State::Ready
    });
    assert!(recall.call("mind4", &ahead("l-5"), WAIT).is_ok());
    *at_lamp.lock().unwrap() = Some("p-fedcba9876543210".to_owned());
    // The world view still shows one known person there: the eyes alone
    // tell that it is someone else.
    let dropped = until_said(&mut said, &mut line, "l-5", Some(0), &|ahead| {
        ahead.line.as_deref() == Some("l-5") && ahead.state == State::None
    });
    assert!(!dropped.known, "{dropped:?}");
    assert_eq!(
        recall
            .call("mind5", &ahead("l-5"), WAIT)
            .unwrap_err()
            .to_string(),
        "none"
    );
    world_on.store(false, std::sync::atomic::Ordering::SeqCst);
    world_said.join().unwrap();
    stop.stop();
    worker.join().unwrap();
}

/// #10709's A42: the owner's name is read from memory's credential at each
/// ask, a fit name or none, and `memory/person` names `pai-skills` alone.
#[test]
fn the_owners_name_is_memorys_credential_and_only_skills_asks_it() {
    let root = PathBuf::from(format!("/tmp/lmp{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let (name, ty, callers) = Operation::Person.descriptor();
    assert_eq!(
        (name, ty),
        (
            pai_msgs::memory_person::SERVICE,
            pai_msgs::memory_person::TYPE
        )
    );
    assert_eq!(callers.len(), 1);
    assert_eq!(callers[0].unit, "pai-skills.service");
    let server = Server::bind(&scratch.0.join("m")).unwrap();
    assert_eq!(
        server.owner_person(),
        pai_msgs::memory_person::Person::default()
    );
    let file = scratch.0.join("owner");
    let server = server.owner_file(file.clone());
    assert_eq!(server.owner_person().name, None, "no file yet");
    fs::write(&file, "Mai\n").unwrap();
    assert_eq!(server.owner_person().name.as_deref(), Some("Mai"));
    fs::write(&file, "\n").unwrap();
    assert_eq!(server.owner_person().name, None, "setup's blank fallback");
    fs::write(&file, "Mai\nAn\n").unwrap();
    assert_eq!(server.owner_person().name, None, "two lines");
}

/// Piece 13: `memory/page` answers the stream (`pai-thought`) alone, from
/// the pages, and a note `pai-act` hands over is on today's page when the
/// stream next asks for it.
#[test]
fn a_steps_note_is_on_todays_page_and_only_the_stream_reads_it() {
    let _turn = one_store_at_a_time();
    // The stream, the talk and one that may not, as a lamp's kernel names them. The library itself refuses another
    // uid for the stream; on the virtual lamp it admits the part pai-sim's table names (`sim-paths`).
    for (unit, uid, answered) in [
        (THOUGHT.unit, 0, true),
        (MIND.unit, 0, true),
        (CLOUD.unit, 0, false),
    ] {
        let root = PathBuf::from(format!(
            "/tmp/lmg{}{}{}",
            std::process::id(),
            u8::from(answered),
            uid
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        let scratch = Scratch(root);
        let path = scratch.0.join("m");
        let bus_root = scratch.0.join("b");
        let bus = Bus::new(&bus_root).unwrap();
        let store_dir = scratch.0.join("store");
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&store_dir)
            .unwrap();
        let mut server = Server::bind(&path).unwrap();
        server
            .bind_with(|op| {
                let (name, ty, allowed) = op.descriptor();
                let unit = if op == Operation::Note {
                    ACT.unit
                } else {
                    unit
                };
                let caller = Caller {
                    pid: std::process::id(),
                    uid,
                    unit: Some(unit.into()),
                };
                service::Server::bind_private_for_test(
                    &bus,
                    name,
                    ty,
                    "memory",
                    &rooted(allowed),
                    caller,
                )
            })
            .unwrap();
        let pages = crate::pages::Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
        server.keeping_pages(pages);
        let stop = server.stopper();
        let options = Options {
            dir: store_dir.clone(),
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
        let mut page = client(&bus, Operation::Page);
        let today = json!({"page": "today"});
        if answered {
            let mut note = client(&bus, Operation::Note);
            let ask = json!({"id": "s-1-0", "cause": "s-1", "what": "the window is open"});
            assert_eq!(note.call("n1", &ask, WAIT).unwrap(), json!({"taken": true}));
            let answer = page.call("p1", &today, WAIT).unwrap();
            let text = answer["text"].as_str().unwrap_or_default();
            assert!(text.contains(" the window is open\n"), "{text:?}");
            assert_eq!(answer["page"], "today");
            assert!(answer["day"].as_str().is_some_and(|day| day.len() == 10));
            // A bad ask is refused; no page yet is an empty text.
            assert!(
                page.call("bad", &json!({"page": "tomorrow"}), WAIT)
                    .is_err()
            );
            let place = page.call("place", &json!({"page": "place"}), WAIT).unwrap();
            assert_eq!(place["text"], "");
            // What each of them asked is the thinking's alone: the talk would say it aloud.
            let all = page.call("all", &json!({"page": "asked_by_all"}), WAIT);
            assert_eq!(all.is_ok(), unit == THOUGHT.unit);
            // All that is told before a talk is the talk's alone.
            let told = pai_msgs::MemoryTold::ask(None);
            assert_eq!(page.call("told", &told, WAIT).is_ok(), unit == MIND.unit);
            // Of one person the thinking is told too (0.245), and no more (`told::one_alone`).
            let ana = pai_msgs::MemoryTold::ask(Some("p-0123456789abcdef"));
            let told = page.call("ana", &ana, WAIT).unwrap();
            assert!(told["person"].is_object(), "{told}");
        } else {
            // Anyone but the stream is refused, with nothing said.
            assert!(page.call("v1", &today, WAIT).is_err());
        }
        stop.stop();
        worker.join().unwrap();
    }
    let (_, _, callers) = Operation::Page.descriptor();
    assert_eq!(callers, &[THOUGHT, MIND, LEARN]);
}

/// `pai-learn` (contract 0.100) reads the talk that's new, writes its list as the `learned`
/// page and reads it back, and does nothing else: through the application's server loop, Days
/// store and bus, `pai-learn` as the caller.
#[test]
fn learn_reads_whats_new_and_keeps_its_list_as_the_learned_page() {
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lml{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let path = scratch.0.join("m");
    let bus = Bus::new(scratch.0.join("b")).unwrap();
    let store_dir = scratch.0.join("store");
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&store_dir)
        .unwrap();
    let mut server = Server::bind(&path).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(LEARN.unit.into()),
            };
            service::Server::bind_private_for_test(&bus, name, ty, "memory", allowed, caller)
        })
        .unwrap();
    let pages = crate::pages::Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    let owner = scratch.0.join("owner");
    fs::write(&owner, "Robin").unwrap();
    server.keeping_pages(pages.owner_file(Some(owner)));
    let stop = server.stopper();
    let options = Options {
        dir: store_dir,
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
    // Two lines of the room's, as the mind journals them (here by the socket).
    for (n, heard) in ["I'm Sam", "My dog is called Biscuit"].iter().enumerate() {
        let line = json!({"op":"append","at_unix_ms":NOW - 60_000 + n as u64,"heard":heard,"said":"Nice!"});
        assert_eq!(socket(&path, line)["ok"], true);
    }
    let mut recall = client(&bus, Operation::Recall);
    let mut remember = client(&bus, Operation::Remember);
    let mut page = client(&bus, Operation::Page);
    let new = recall
        .call("a1", &json!({"op":"said_after","after":0,"limit":10}), WAIT)
        .unwrap();
    let exchanges = new["exchanges"].as_array().unwrap();
    assert_eq!(exchanges.len(), 2, "{new}");
    assert_eq!(exchanges[0]["heard"], "I'm Sam");
    let after = exchanges[0]["id"].as_u64().unwrap();
    let newer = recall
        .call("a2", &json!({"op":"said_after","after":after}), WAIT)
        .unwrap();
    assert_eq!(newer["exchanges"].as_array().unwrap().len(), 1);
    // Its list, written whole and read back.
    let mark = |remember: &mut service::Client, id: &str| {
        remember
            .call(id, &json!({"op":"learned","begin":true}), WAIT)
            .unwrap()["from"]
            .as_u64()
            .unwrap()
    };
    let from = mark(&mut remember, "b1");
    let entries = ["The person is called Sam.", "Has a dog called Biscuit."];
    let list = json!({"op":"learned","from":from,"list":entries});
    assert_eq!(
        remember.call("l1", &list, WAIT).unwrap(),
        json!({"ok":true,"kept":2})
    );
    let learned = page.call("p1", &json!({"page":"learned"}), WAIT).unwrap();
    assert_eq!(
        learned["text"],
        "# What the lamp has learned\n\n- The person is called Sam.\n- Has a dog called Biscuit.\n"
    );
    let said = recall.call("i1", &json!({"op":"said_by","back":1}), WAIT);
    assert_eq!(said.unwrap()["said"]["everyone"], after);
    // One person's list is their own, beside the room's.
    let theirs = json!({"op":"learned","from":from,"person":PERSON,"list":["Plays chess."]});
    assert!(remember.call("t1", &theirs, WAIT).is_ok());
    let ask = json!({"page":"learned","who":PERSON});
    let their_page = page.call("t2", &ask, WAIT).unwrap();
    assert!(
        their_page["text"].to_string().contains("chess"),
        "{their_page}"
    );
    let room = page.call("t3", &json!({"page":"learned"}), WAIT).unwrap();
    assert_eq!(room["text"], learned["text"]);
    assert!(room.get("who").is_none());
    assert_eq!(their_page.get("who"), Some(&Value::Null));
    assert_eq!(their_page.get("through"), Some(&Value::Null));
    assert!(room.get("through").is_none());
    let mut progress = theirs.clone();
    progress["through"] = json!(17);
    remember.call("save17", &progress, WAIT).unwrap();
    let saved = page.call("load17", &ask, WAIT).unwrap();
    assert_eq!(saved["through"], 17);
    assert_eq!(saved["text"], their_page["text"]);
    let mut bad = list.clone();
    bad["through"] = json!(17);
    assert!(remember.call("room17", &bad, WAIT).is_err());
    progress["through"] = json!("17");
    assert!(remember.call("bad17", &progress, WAIT).is_err());
    let robin = pai_msgs::known::person_id("Robin");
    let first = page
        .call("t4", &json!({"page":"learned","who":robin}), WAIT)
        .unwrap();
    assert_eq!(first["who"], "Robin");
    assert_eq!(first["text"], "");
    // A forget that finds nothing leaves the list and its mark.
    let none = socket(&path, json!({"op":"forget","id":9_999}));
    assert_eq!(none["removed"], 0, "{none}");
    assert_eq!(mark(&mut remember, "b2"), from);
    // A forget of one thing takes the list, and a list begun before it is never kept.
    let one = socket(&path, json!({"op":"forget_last"}));
    assert_eq!(one["ok"], true, "{one}");
    let text = |page: &mut service::Client, id: &str| {
        page.call(id, &json!({"page":"learned"}), WAIT).unwrap()["text"].clone()
    };
    assert_eq!(text(&mut page, "p2"), "");
    progress["through"] = json!(19);
    assert!(remember.call("stale19", &progress, WAIT).is_err());
    let cleared = page.call("clear19", &ask, WAIT).unwrap();
    assert_eq!(cleared["text"], "");
    assert_eq!(cleared["through"], Value::Null);
    let late = remember.call("l2", &list, WAIT).unwrap_err();
    assert!(late.to_string().contains("forgotten"), "{late}");
    assert_eq!(text(&mut page, "p3"), "");
    let from = mark(&mut remember, "b3");
    let list = json!({"op":"learned","from":from,"list":entries});
    assert!(remember.call("l3", &list, WAIT).is_ok());
    // So does a forget of any one person.
    let person = socket(
        &path,
        json!({"op":"forget_person","person":"p-0123456789abcdef"}),
    );
    assert_eq!(person["ok"], true, "{person}");
    assert_eq!(text(&mut page, "p4"), "");
    assert!(remember.call("l4", &list, WAIT).is_err());
    // Nothing else: no search, no other write, no forget, no list of another shape.
    for (n, body) in [
        json!({"query":"dog"}),
        json!({"op":"recall","query":"dog"}),
        json!({"op":"kept"}),
    ]
    .iter()
    .enumerate()
    {
        assert!(recall.call(&format!("r{n}"), body, WAIT).is_err(), "{body}");
    }
    for (n, body) in [
        json!({"text":"x"}),
        json!({"op":"append","heard":"x","at_unix_ms":NOW}),
        json!({"op":"learned","list":["Sam"]}),
        json!({"op":"learned","begin":false}),
        json!({"op":"learned","from":from,"list":"Sam"}),
        json!({"op":"learned","from":from,"list":[1]}),
        json!({"op":"learned","from":from,"list":[],"person":"../a"}),
        json!({"op":"learned","from":from,"list":[],"person":null}),
    ]
    .iter()
    .enumerate()
    {
        assert!(
            remember.call(&format!("w{n}"), body, WAIT).is_err(),
            "{body}"
        );
    }
    let (_, _, callers) = Operation::Forget.descriptor();
    assert!(!callers.contains(&LEARN));
    stop.stop();
    worker.join().unwrap();
}

/// A note the stream keeps reaches memory from `pai-act`, the one writer of each part's request
/// (the Dec 22 build, piece I): onto today's page, or the owner's when it is about them. A note
/// that isn't one line is a bad request, and with no pages kept it is answered `none`.
#[test]
fn a_note_from_the_action_layer_is_on_its_page() {
    let root = PathBuf::from(format!("/tmp/lmn{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let store_dir = scratch.0.join("store");
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&store_dir)
        .unwrap();
    let pages = crate::pages::Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    let at = 1_791_892_800_000;
    let day = json!({"id": "s-7-2", "cause": "s-7", "what": "the window is open"});
    let about = json!({"id": "s-7-3", "cause": "s-7", "what": "likes tea black", "about": "owner"});
    for ask in [&day, &about] {
        assert_eq!(
            take_note(ask, Some(&pages), at),
            Ok(json!({"taken": true})),
            "{ask}"
        );
    }
    let read = |dir: &str| -> String {
        fs::read_dir(store_dir.join(crate::pages::DIR).join(dir))
            .unwrap()
            .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
            .collect()
    };
    let days = read("days");
    assert!(days.contains(" the window is open\n"), "{days:?}");
    assert!(
        !days.contains("likes tea"),
        "a note about him stays off the day's page"
    );
    assert!(read("people").contains("likes tea black"));
    let bad = json!({"id": "s-7-4", "cause": "s-7", "what": "two\nlines"});
    assert_eq!(
        take_note(&bad, Some(&pages), at),
        Err("bad_request".to_owned())
    );
    assert_eq!(
        take_note(&day, None, at),
        Ok(json!({"taken": false, "why": "none"}))
    );
}

/// `memory/note` names `pai-act` alone: the stream itself, which writes the step, is refused, so
/// a note reaches a page only through the action layer.
#[test]
fn only_the_action_layer_may_write_a_note() {
    let _turn = one_store_at_a_time();
    let (name, ty, callers) = Operation::Note.descriptor();
    assert_eq!(
        (name, ty),
        (pai_msgs::memory_note::SERVICE, pai_msgs::memory_note::TYPE)
    );
    assert_eq!(callers, &[ACT]);
    let root = PathBuf::from(format!("/tmp/lmo{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let bus = Bus::new(scratch.0.join("b")).unwrap();
    let mut server = Server::bind(&scratch.0.join("m")).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(THOUGHT.unit.into()),
            };
            service::Server::bind_private_for_test(&bus, name, ty, "memory", allowed, caller)
        })
        .unwrap();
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
    let mut note = client(&bus, Operation::Note);
    let ask = json!({"id": "s-7-2", "cause": "s-7", "what": "the window is open"});
    assert!(note.call("t1", &ask, WAIT).is_err());
    stop.stop();
    worker.join().unwrap();
}

/// The first reply is a question, before even a page is touched. After a
/// correction the same words match its history, not the current list.
fn together(client: &mut Client, key: &str, body: &Value) -> Value {
    let (mut reply, lines) = client
        .call_attached(key, body, None, pai_bus::MOST_BYTES, WAIT)
        .unwrap();
    assert_eq!(reply, json!({"ok":false, "why":"together"}));
    reply["together"] = serde_json::from_slice(&lines.unwrap()).unwrap();
    reply
}

#[test]
fn a_forget_checks_what_else_is_on_the_line_before_anything_goes() {
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lmix{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let path = scratch.0.join("m");
    let (bus, mut server) = the_minds(&scratch);
    let options = Options {
        dir: scratch.0.join("store"),
        keep_days: 30,
        local: LocalTime::Offset(0),
    };
    let dir = options.dir.clone();
    let mut store = Days::open(options, NOW).unwrap();
    let pages = crate::pages::Pages::open(&dir, LocalTime::Offset(0), 30).unwrap();
    let now = crate::pages::now_unix_ms();
    assert!(pages.note(now, "Delivered walnuts.").unwrap());
    server.keeping_pages(pages);
    let stop = server.stopper();
    let worker = thread::spawn(move || {
        server.run(&mut store, &mut || NOW, &mut |_| {}).unwrap();
    });
    let mut forget = client(&bus, Operation::Forget);
    let mut remember = client(&bus, Operation::Remember);
    let mut page = client(&bus, Operation::Page);
    let mut keep = |key: &str, text: &str| {
        let body = json!({"op":"remember","at_unix_ms":NOW,"speaker":PERSON,"text":text});
        assert_eq!(remember.call(key, &body, WAIT).unwrap()["ok"], true);
    };
    let entries = || {
        socket(&path, json!({"op":"kept","max_bytes":16384}))["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["text"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let ask = |words: Value, whole: Value| json!({"op":"forget_about","about":[words],"whole":whole,"speaker":PERSON});
    let word = ask(json!(["walnut"]), json!([]));
    let allergy = "They are allergic to walnuts.";
    let list = "Shopping list: walnuts, rice, soap";
    let left = "Shopping list: rice, soap";
    keep("a", allergy);
    keep("b", list);
    let paused = together(&mut forget, "first", &word);
    assert_eq!(paused["why"], "together");
    assert_eq!(paused["ok"], false);
    let lines = &paused["together"];
    assert_eq!(lines[0]["text"], allergy);
    assert_eq!(lines[1]["text"], list);
    assert_eq!(entries(), [allergy, list]);
    assert!(
        page.call("today", &json!({"page":"today"}), WAIT)
            .unwrap()
            .to_string()
            .contains("walnuts")
    );
    let old = &lines[1]["number"];
    let correct = json!({"op":"remember","at_unix_ms":NOW,"text":left,"speaker":PERSON,"replaces":old,"shown":[old]});
    let mut change = client(&bus, Operation::Remember);
    assert_eq!(change.call("fix", &correct, WAIT).unwrap()["ok"], true);
    assert!(
        forget
            .call("stale", &ask(json!(["walnuts"]), json!([old])), WAIT)
            .is_err()
    );
    assert_eq!(entries(), [allergy, left]);
    let all = ask(json!(["walnut"]), json!([lines[0]["number"]]));
    // The allergy, the retired list and the note on the page.
    assert_eq!(forget.call("retry", &all, WAIT).unwrap()["removed"], 3);
    assert_eq!(entries(), [left]);
    assert!(
        !page
            .call("after", &json!({"page":"today"}), WAIT)
            .unwrap()
            .to_string()
            .contains("walnuts")
    );
    // Neither the erased words nor a second write on a delayed retry.
    assert!(
        forget
            .call_attached("first", &word, None, pai_bus::MOST_BYTES, WAIT)
            .is_err()
    );
    assert_eq!(forget.call("retry", &all, WAIT).unwrap()["removed"], 3);
    keep("c", "Walnuts!");
    assert_eq!(forget.call("alone", &word, WAIT).unwrap()["removed"], 1);
    assert_eq!(entries(), [left]);
    keep("d", allergy);
    keep("e", list);
    let narrow = ask(json!(["allergic", "walnuts"]), json!([]));
    let paused = together(&mut forget, "narrow", &narrow);
    assert_eq!(paused["together"].as_array().unwrap().len(), 1);
    let one = ask(
        json!(["allergic", "walnuts"]),
        json!([paused["together"][0]["number"]]),
    );
    assert_eq!(forget.call("only", &one, WAIT).unwrap()["removed"], 1);
    assert_eq!(entries(), [left, list]);
    assert_eq!(
        forget
            .call(
                "person",
                &json!({"op":"forget_person","person":PERSON,"said":true}),
                WAIT
            )
            .unwrap()["ok"],
        true
    );
    assert!(entries().is_empty());
    keep("f", "Rice");
    keep("g", "Soap");
    keep("h", "Walnuts");
    assert_eq!(forget.call("single", &word, WAIT).unwrap()["removed"], 1);
    assert_eq!(entries(), ["Rice", "Soap"]);
    assert!(socket(&path, json!({"op":"forget_all"}))["ok"] == true);
    assert!(entries().is_empty());
    stop.stop();
    worker.join().unwrap();
}

/// "Forget about the party" (contract 0.105): from the mind alone, what the room kept and said
/// with all of the words goes, and the pages' lines about it; the rest stays, a known person's
/// own things too; and `pai-learn` can't bring it back with a list it was already making.
#[test]
fn the_mind_has_one_thing_of_the_rooms_forgotten_everywhere() {
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lmf{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let path = scratch.0.join("m");
    let bus = Bus::new(scratch.0.join("b")).unwrap();
    let store_dir = scratch.0.join("store");
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&store_dir)
        .unwrap();
    let mut server = Server::bind(&path).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let unit = if op == Operation::Remember {
                LEARN
            } else {
                MIND
            };
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(unit.unit.into()),
            };
            service::Server::bind_private_for_test(
                &bus,
                name,
                ty,
                "memory",
                &rooted(allowed),
                caller,
            )
        })
        .unwrap();
    let pages = crate::pages::Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    // Today's page is read on the real clock.
    let today = crate::pages::now_unix_ms();
    for note in [
        "They talked of the recheck party.",
        "They sat with a coffee.",
    ] {
        assert!(pages.note(today, note).unwrap());
    }
    let pages_dir = pages.root().to_owned();
    server.keeping_pages(pages);
    let server = server.telling_forgets(ForgotOut::on(&scratch.0.join("b")).unwrap());
    let stop = server.stopper();
    let options = Options {
        dir: store_dir.clone(),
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
    for (n, line) in [
        json!({"op":"append","heard":"The recheck party is on Friday","said":"Fun!"}),
        json!({"op":"append","heard":"I'm at a party tonight","said":"Enjoy it."}),
        json!({"op":"append","person":PERSON,"heard":"My recheck party plan","said":"Ok."}),
        json!({"op":"remember","text":"The recheck parties need a cake."}),
        json!({"op":"remember","text":"The dog is called Biscuit."}),
    ]
    .into_iter()
    .enumerate()
    {
        let mut line = line;
        line["at_unix_ms"] = (NOW - 60_000 + n as u64).into();
        assert_eq!(socket(&path, line)["ok"], true);
    }
    let mut forget = client(&bus, Operation::Forget);
    let watch = |topic, ty| {
        Bus::new(scratch.0.join("b"))
            .unwrap()
            .subscribe_typed(topic, "watch", ty)
            .unwrap()
    };
    let mut one = watch(
        pai_msgs::MemoryForgotOne::TOPIC,
        pai_msgs::MemoryForgotOne::TYPE,
    );
    let mut all = watch(MemoryForgot::TOPIC, MemoryForgot::TYPE);
    // Nothing but the one ask, in its one shape.
    for (n, body) in [
        json!({"op":"forget_all"}),
        json!({"op":"forget","id":1}),
        json!({"op":"forget_person","person":PERSON}),
        json!({"op":"forget_person","person":PERSON,"said":false}),
        json!({"op":"forget_person","person":"everyone","said":true}),
        json!({"op":"forget_person","person":null,"said":true}),
        json!({"op":"forget_about","about":[]}),
        json!({"op":"forget_about","about":[[]]}),
        json!({"op":"forget_about","about":[[" "]]}),
        json!({"op":"forget_about","about":[["party"]],"person":PERSON}),
        json!({"op":"forget_about","about":[["party"]],"speaker":1}),
    ]
    .iter()
    .enumerate()
    {
        assert!(forget.call(&format!("n{n}"), body, WAIT).is_err(), "{body}");
    }
    let mut remember = client(&bus, Operation::Remember);
    let begin = json!({"op":"learned","begin":true});
    let from = remember.call("b1", &begin, WAIT).unwrap()["from"].clone();
    // With who asked it, as the mind sends it when it knows.
    let ask = json!({"op":"forget_about","about":[["Recheck","party"]],"speaker":PERSON});
    let mut page = client(&bus, Operation::Page);
    let before = page.call("p1", &json!({"page":"today"}), WAIT).unwrap();
    assert!(before.to_string().contains("recheck"), "{before}");
    // The kept line also says the party needs a cake. Nothing goes before
    // the talk includes it by the number memory showed it.
    let paused = together(&mut forget, "review", &ask);
    assert_eq!(paused["why"], "together");
    assert_eq!(
        paused["together"][0]["text"],
        "The recheck parties need a cake."
    );
    assert_eq!(
        page.call("untouched", &json!({"page":"today"}), WAIT)
            .unwrap(),
        before
    );
    assert!(one.recv(Duration::ZERO).unwrap().is_none());
    let mut confirmed = ask.clone();
    confirmed["whole"] = json!([paused["together"][0]["number"]]);
    // The line, the kept thing and the day's note.
    assert_eq!(
        forget.call("f1", &confirmed, WAIT).unwrap(),
        json!({"ok":true,"removed":3})
    );
    assert_eq!(forget.call("f2", &ask, WAIT).unwrap()["removed"], 0);
    // Told once for each that was done, found or not, never for a refused one, and never what it
    // was about; `memory/forgot` isn't said (contract 0.108).
    for _ in 0..2 {
        let told = one.recv(WAIT).unwrap().expect("memory/forgot_one is said");
        assert_eq!(told.parse::<Value>().unwrap(), json!({}));
    }
    assert!(one.recv(Duration::from_millis(200)).unwrap().is_none());
    assert!(all.recv(Duration::ZERO).unwrap().is_none());
    let mut recall = client(&bus, Operation::Recall);
    let found = recall
        .call("r1", &json!({"query":"recheck party"}), WAIT)
        .unwrap()
        .to_string();
    assert!(!found.contains("echeck"), "{found}");
    assert!(found.contains("a party tonight"), "{found}");
    let theirs = socket(
        &path,
        json!({"op":"recall","person":PERSON,"query":"recheck party"}),
    );
    assert!(
        theirs.to_string().contains("My recheck party plan"),
        "{theirs}"
    );
    // Under the same id too: the answer from before the forget isn't given again.
    let today = page.call("p1", &json!({"page":"today"}), WAIT).unwrap()["text"].to_string();
    assert!(
        today.contains("coffee") && !today.contains("recheck"),
        "{today}"
    );
    // A list begun before it was forgotten is refused.
    let list = json!({"op":"learned","from":from,"list":["Plans a recheck party."]});
    let late = remember.call("l1", &list, WAIT).unwrap_err();
    assert!(late.to_string().contains("forgotten"), "{late}");
    // One thing asked over the socket, as the voice does, is told the same way; a refused one isn't.
    let theirs = |person| json!({"op":"exchanges_forget","person":person,"about":[["recheck"]]});
    assert_ne!(socket(&path, theirs(Value::Null))["ok"], true);
    assert_eq!(socket(&path, theirs(json!(PERSON)))["ok"], true);
    assert!(one.recv(WAIT).unwrap().is_some());
    assert!(one.recv(Duration::from_millis(200)).unwrap().is_none());
    assert!(all.recv(Duration::ZERO).unwrap().is_none());
    // The pages' mark moves with each (contract 0.115), also when memory had none of it, for a
    // part that was down then; not for a refused one.
    let mark = || std::fs::read_to_string(pages_dir.join("forgot")).unwrap();
    let had = mark();
    let none = socket(&path, theirs(json!(PERSON)));
    assert_eq!((&none["ok"], &none["removed"]), (&json!(true), &json!(0)));
    let moved = mark();
    assert_ne!(moved, had);
    assert_ne!(socket(&path, theirs(Value::Null))["ok"], true);
    assert_eq!(mark(), moved);
    // "Forget everything about me" (contract 0.297): what they were seen saying in the room, their own
    // and what they asked of the lamp go, and it is told whose. What somebody else said stays.
    const OTHER: &str = "p-00000000000000bb";
    for (n, line) in [
        json!({"op":"append","speaker":PERSON,"heard":"My sister is a sailor","said":"Oh!"}),
        json!({"op":"remember","speaker":PERSON,"text":"Their sister sails to Norway."}),
        json!({"op":"append","speaker":OTHER,"heard":"I can't sail at all","said":"Same."}),
        json!({"op":"remember","person":format!("r-{}", &PERSON[2..]),"text":"Never sing."}),
    ]
    .into_iter()
    .enumerate()
    {
        let mut line = line;
        line["at_unix_ms"] = (NOW - 50_000 + n as u64).into();
        assert_eq!(socket(&path, line)["ok"], true, "{n}");
    }
    let me = json!({"op":"forget_person","person":PERSON,"said":true});
    // A page that won't go: it isn't told as gone, and asking again finishes it.
    let stuck = store_dir.join("Pages/learned.md");
    let _ = fs::remove_file(&stuck);
    fs::create_dir(&stuck).unwrap();
    assert!(forget.call("stuck", &me, WAIT).is_err());
    fs::remove_dir(&stuck).unwrap();
    assert!(all.recv(WAIT).unwrap().is_some(), "the store has let go");
    let wish = json!({"op":"remember","person":format!("r-{}", &PERSON[2..]),
        "at_unix_ms":NOW - 40_000,"text":"Never sing."});
    assert_eq!(socket(&path, wish)["ok"], true);
    let answer = forget.call("me", &me, WAIT).unwrap();
    // Nobody's name was typed in at setup here.
    assert_eq!(
        (&answer["ok"], &answer["rules"], &answer["owner"]),
        (&json!(true), &json!(1), &json!(false)),
        "{answer}"
    );
    // The party line is the room's, with nobody beside it: it stays, and the answer says so.
    assert_eq!(answer["unseen"], true, "{answer}");
    let told = all.recv(WAIT).unwrap().expect("memory/forgot is said");
    let told = told.parse::<MemoryForgot>().unwrap();
    assert_eq!(told.person.as_deref(), Some(PERSON));
    let left = |person: &str| {
        let kept = json!({"op":"recall","person":person,"query":"sister sail sailor Norway plan"});
        socket(&path, kept).to_string()
    };
    let room = left("everyone");
    assert!(
        room.contains("can't sail") && !room.contains("ister"),
        "{room}"
    );
    assert!(!left(PERSON).contains("plan"), "{}", left(PERSON));
    stop.stop();
    worker.join().unwrap();
}

/// Who set the lamp up is known also under another name: the eyes keep their id when it changes, and
/// it isn't the new name's (contract 0.297).
#[test]
fn an_owner_under_a_new_name_is_still_the_owner_when_all_of_theirs_is_forgotten() {
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lmo{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let (bus_root, store_dir) = (scratch.0.join("b"), scratch.0.join("store"));
    let bus = Bus::new(&bus_root).unwrap();
    let mut server = Server::bind(&scratch.0.join("m")).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(MIND.unit.into()),
            };
            let allowed = rooted(allowed);
            service::Server::bind_private_for_test(&bus, name, ty, "memory", &allowed, caller)
        })
        .unwrap();
    let options = Options {
        dir: store_dir.clone(),
        keep_days: 30,
        local: LocalTime::Offset(0),
    };
    let mut store = Days::open(options, NOW).unwrap();
    let owner = scratch.0.join("owner");
    fs::write(&owner, "Mai").unwrap();
    assert_ne!(pai_msgs::known::person_id("Mai"), PERSON);
    let pages = crate::pages::Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    server.keeping_pages(pages.owner_file(Some(owner)));
    server.telling(crate::told::ToldOut::on_clock(&bus_root, crate::ahead::Clock::Host).unwrap());
    let said = json!({"people": ["Mai"], "ids": [PERSON]});
    let _eyes = pai_ipc::eyes_who::fake_eyes(&bus_root, "pai-memory.service", vec![said; 40]);
    let stop = server.stopper();
    let worker = thread::spawn(move || {
        server.run(&mut store, &mut || NOW, &mut |_| {}).unwrap();
    });
    let mut forget = client(&bus, Operation::Forget);
    let mut owns = |person: &str, n: usize| {
        let ask = json!({"op":"forget_person","person":person,"said":true});
        forget
            .call(&format!("{person}-{n}"), &ask, 4 * WAIT)
            .unwrap()["owner"]
            .clone()
    };
    // The eyes are asked for the names after an ask of memory: one of the next has them.
    assert!((0..40).any(|n| owns(PERSON, n) == true));
    assert_eq!(owns("p-00000000000000bb", 0), false);
    stop.stop();
    worker.join().unwrap();
}

/// Somebody's own word that they set the lamp up is taken from the mind alone, of a face the eyes know,
/// while nobody is known to have: no yes takes the place of an owner (contract 0.366).
#[test]
fn a_word_of_who_set_it_up_is_taken_while_nobody_is_known_to_have() {
    const FRIEND: &str = "p-fedcba9876543210";
    let _turn = one_store_at_a_time();
    for unit in [MIND.unit, THOUGHT.unit] {
        let root = PathBuf::from(format!("/tmp/lms{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        let scratch = Scratch(root);
        let (bus_root, store_dir) = (scratch.0.join("b"), scratch.0.join("store"));
        let bus = Bus::new(&bus_root).unwrap();
        let mut server = Server::bind(&scratch.0.join("m")).unwrap();
        server
            .bind_with(|op| {
                let (name, ty, allowed) = op.descriptor();
                let caller = Caller {
                    pid: std::process::id(),
                    uid: 0,
                    unit: Some(unit.into()),
                };
                let allowed = rooted(allowed);
                service::Server::bind_private_for_test(&bus, name, ty, "memory", &allowed, caller)
            })
            .unwrap();
        let options = Options {
            dir: store_dir.clone(),
            keep_days: 30,
            local: LocalTime::Offset(0),
        };
        let mut store = Days::open(options, NOW).unwrap();
        let pages = crate::pages::Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
        server.keeping_pages(pages);
        let told = crate::told::ToldOut::on_clock(&bus_root, crate::ahead::Clock::Host).unwrap();
        server.telling(told);
        let said = json!({"people": ["Binh", "Chi"], "ids": [PERSON, FRIEND]});
        let _eyes = pai_ipc::eyes_who::fake_eyes(&bus_root, "pai-memory.service", vec![said; 80]);
        let stop = server.stopper();
        let worker = thread::spawn(move || {
            server.run(&mut store, &mut || NOW, &mut |_| {}).unwrap();
        });
        let mut remember = client(&bus, Operation::Remember);
        let mut n = 0;
        let mut say = |body: &Value| {
            n += 1;
            remember
                .call(&format!("s-{n}"), body, 4 * WAIT)
                .map_err(|why| why.to_string())
        };
        let of = |person: &str, yes: bool| json!({"op": "set_up", "person": person, "yes": yes});
        if unit != MIND.unit {
            let why = say(&of(PERSON, true)).unwrap_err();
            assert!(why.contains("not allowed"), "{why}");
        } else {
            for bad in [json!({"op": "set_up", "person": PERSON}), of("Binh", true)] {
                assert!(say(&bad).is_err(), "{bad}");
            }
            assert!(
                say(&of("p-00000000000000bb", true)).is_err(),
                "nobody the eyes know"
            );
            // The eyes may miss an ask on a busy computer: one of the next has them.
            assert!((0..20).any(|_| say(&of(FRIEND, false)).is_ok()));
            assert!(say(&of(PERSON, true)).is_ok());
            let why = say(&of(FRIEND, true)).unwrap_err();
            assert!(why.contains("known_already"), "{why}");
            let mut recall = client(&bus, Operation::Recall);
            for (who, owner) in [(PERSON, true), (FRIEND, false)] {
                let answer = recall
                    .call(who, &json!({"is_owner": who}), 4 * WAIT)
                    .unwrap();
                assert_eq!(answer["owner"], owner, "{who}");
            }
        }
        stop.stop();
        worker.join().unwrap();
    }
}

/// The stream hands memory a moment with its picture attached (contract 0.103): both are kept,
/// and told as a line of the `moments` page. It writes nothing else.
#[test]
fn the_stream_has_a_moment_kept_with_its_picture() {
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lmk{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let bus = Bus::new(scratch.0.join("b")).unwrap();
    let store_dir = scratch.0.join("store");
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&store_dir)
        .unwrap();
    let mut server = Server::bind(&scratch.0.join("m")).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(THOUGHT.unit.into()),
            };
            service::Server::bind_private_for_test(&bus, name, ty, "memory", allowed, caller)
        })
        .unwrap();
    let pages = crate::pages::Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    let kept_in = store_dir.join("Pages/moments");
    server.keeping_pages(pages);
    let stop = server.stopper();
    let options = Options {
        dir: store_dir,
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
    let mut remember = client(&bus, Operation::Remember);
    let ask =
        json!({"op":"moment","at_unix_ms":NOW,"feeling":"happy","text":"A birthday\nA cake."});
    let mut jpeg = vec![0xff, 0xd8, 0xff];
    jpeg.resize(200_000, 7);
    let (answer, _) = remember
        .call_attached("m1", &ask, Some(&jpeg), 0, WAIT)
        .unwrap();
    assert_eq!(answer, json!({"ok":true}));
    assert_eq!(fs::read(kept_in.join(format!("{NOW}.jpg"))).unwrap(), jpeg);
    let mut page = client(&bus, Operation::Page);
    let told = page.call("p1", &json!({"page":"moments"}), WAIT).unwrap();
    let told = told["text"].as_str().unwrap();
    assert!(told.ends_with("A birthday (felt happy)\n"), "{told}");
    // The stream's own hand-over (`pai_thought::moment::hand`), as `pai-thought` sends it.
    let ready = pai_thought::moment::Ready {
        id: "s-7".into(),
        moment: pai_msgs::memory_moment::Moment {
            op: pai_msgs::memory_moment::OP.into(),
            at_unix_ms: NOW + 1_000,
            feeling: Some(pai_msgs::FeltKind::Happy),
            text: "She got the job\nShe holds a letter up.".into(),
        },
        jpeg: jpeg.clone(),
    };
    assert_eq!(pai_thought::moment::hand(&mut remember, &ready), Ok(()));
    let file = kept_in.join(format!("{}.jpg", NOW + 1_000));
    assert_eq!(fs::read(file).unwrap(), jpeg);
    let told = page.call("p2", &json!({"page":"moments"}), WAIT).unwrap();
    let told = told["text"].as_str().unwrap();
    assert!(told.ends_with("She got the job (felt happy)\n"), "{told}");
    // No picture, another write, or a field of its own: refused.
    assert!(remember.call("m2", &ask, WAIT).is_err());
    for (n, body) in [
        json!({"op":"remember","text":"x"}),
        json!({"op":"append","heard":"x","at_unix_ms":NOW}),
        json!({"op":"learned","begin":true}),
        json!({"op":"moment","at_unix_ms":NOW,"text":"x","person":PERSON}),
    ]
    .iter()
    .enumerate()
    {
        assert!(
            remember
                .call_attached(&format!("w{n}"), body, Some(&jpeg), 0, WAIT)
                .is_err(),
            "{body}"
        );
    }
    stop.stop();
    worker.join().unwrap();
}

/// `memory/record` (contract 0.124): a row handed over as the three programs do it
/// (`pai_ipc::day_record`) is on the day's record under its writer's name, a forget by any way takes
/// it all, and nobody but the three may write one.
#[test]
fn a_row_handed_over_is_kept_until_a_forget() {
    let _turn = one_store_at_a_time();
    let (_, _, callers) = Operation::Record.descriptor();
    assert_eq!(callers, &[THOUGHT, MIND, ACT]);
    let root = PathBuf::from(format!("/tmp/lmd{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let bus = Bus::new(scratch.0.join("b")).unwrap();
    let store_dir = scratch.0.join("store");
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&store_dir)
        .unwrap();
    let mut server = Server::bind(&scratch.0.join("m")).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(MIND.unit.into()),
            };
            service::Server::bind_private_for_test(
                &bus,
                name,
                ty,
                "memory",
                &rooted(allowed),
                caller,
            )
        })
        .unwrap();
    let record = crate::day_record::DayRecord::open(&store_dir, |_| {}).unwrap();
    server.keeping_record(record);
    let stop = server.stopper();
    let kept_in = store_dir.join(crate::day_record::DIR);
    let options = Options {
        dir: store_dir,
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
    let kept = || -> Vec<Value> {
        fs::read_dir(&kept_in)
            .unwrap()
            .flat_map(|file| {
                let text = fs::read_to_string(file.unwrap().path()).unwrap_or_default();
                text.lines()
                    .filter_map(|line| serde_json::from_str(line).ok())
                    .collect::<Vec<Value>>()
            })
            .collect()
    };
    let hand = pai_ipc::day_record::DayRecord::open(&bus, "mind", |_| {}).unwrap();
    // Longer than a bus message, as a whole prompt can be.
    let prompt = "what time is it ".repeat(8_000);
    let words = json!({"messages": [prompt]});
    let about = hand.about("d-1");
    about.row("asked", 7, json!({"cause_id": "line-7"}), words, Vec::new());
    let until = std::time::Instant::now() + WAIT;
    while kept().is_empty() && std::time::Instant::now() < until {
        thread::sleep(Duration::from_millis(5));
    }
    let rows = kept();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (&rows[0]["id"], &rows[0]["by"]),
        (&json!("d-1"), &json!("talker"))
    );
    assert_eq!(rows[0]["words"]["messages"][0], prompt);
    // Nothing in the store is about it, and the record goes all the same.
    let mut forget = client(&bus, Operation::Forget);
    let ask = json!({"op": "forget_about", "about": [["party"]]});
    forget.call("f1", &ask, WAIT).unwrap();
    assert!(kept().is_empty());
    let mut bare = client(&bus, Operation::Record);
    assert!(bare.call("r1", &json!({}), WAIT).is_err(), "no row");
    stop.stop();
    worker.join().unwrap();
}

/// The night's tidy writes a person's routines through `memory/routines`, from `pai-tasks` alone
/// ("Routines"): the section is written whole, lines not in the form are a bad request, and the
/// service names `pai-tasks` alone.
#[test]
fn the_tidys_routines_are_the_persons_section_and_only_tasks_may_write_them() {
    let root = PathBuf::from(format!("/tmp/lmr{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let store_dir = scratch.0.join("store");
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&store_dir)
        .unwrap();
    let pages = crate::pages::Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    let forgets = pages.forgets();
    let ask = json!({"who": "owner", "routines": ["- 09:30 mon-fri: coffee", "- 07:00 daily: stretch"], "forgets": forgets});
    assert_eq!(
        take_routines(&ask, Some(&pages)),
        Ok(json!({"taken": true}))
    );
    let page = fs::read_to_string(
        store_dir
            .join(crate::pages::DIR)
            .join("people")
            .join("owner.md"),
    )
    .unwrap();
    assert_eq!(pai_msgs::routines::of_page(&page).len(), 2, "{page}");
    let prose =
        json!({"who": "owner", "routines": ["coffee around 9:30 on weekdays"], "forgets": forgets});
    assert_eq!(
        take_routines(&prose, Some(&pages)),
        Err("bad_request".to_owned())
    );
    assert_eq!(
        take_routines(&ask, None),
        Ok(json!({"taken": false, "why": "none"}))
    );
    // The tidy's read on the same service: the person's page, with its routines, and no day yet.
    let read = read_for_tidy(&json!({"who": "owner", "days": 14}), Some(&pages)).unwrap();
    let read: pai_msgs::routines::Pages = serde_json::from_value(read).unwrap();
    assert!(
        read.person.contains("- 09:30 mon-fri: coffee"),
        "{}",
        read.person
    );
    assert!(read.days.is_empty());
    for bad in [
        json!({"who": "owner", "days": 0}),
        json!({"who": "owner", "days": 15}),
        json!({"who": "../owner", "days": 14}),
        json!({"who": "owner", "days": 14, "more": 1}),
    ] {
        assert_eq!(
            read_for_tidy(&bad, Some(&pages)),
            Err("bad_request".to_owned()),
            "{bad}"
        );
    }
    assert_eq!(
        read_for_tidy(&json!({"who": "owner", "days": 14}), None),
        Err("none".to_owned())
    );
    // A forget between the tidy's read and its write: the write is refused, and the page the
    // person had forgotten is not made again (Reviewer 1 on #12638).
    let before = read.forgets;
    pages.forget_person("owner").unwrap();
    let late = json!({"who": "owner", "routines": ["- 09:30 mon-fri: coffee"], "forgets": before});
    assert_eq!(
        take_routines(&late, Some(&pages)),
        Ok(json!({"taken": false, "why": "forgotten"}))
    );
    assert!(
        !store_dir
            .join(crate::pages::DIR)
            .join("people")
            .join("owner.md")
            .exists()
    );
    let missing = json!({"who": "owner", "routines": []});
    assert_eq!(
        take_routines(&missing, Some(&pages)),
        Err("bad_request".to_owned())
    );
    let (name, ty, callers) = Operation::Routines.descriptor();
    assert_eq!(
        (name, ty),
        (pai_msgs::routines::SERVICE, pai_msgs::routines::TYPE)
    );
    assert_eq!(callers, &[TASKS]);
}

/// Contract 0.239: `pai-mind` puts a thing right by the number a recall gave it. It is the only one
/// of its writes that reaches past the room, and nobody else's `replaces` changes its meaning.
#[test]
fn only_the_minds_correction_goes_by_the_number_of_a_line() {
    let ask = json!({"op": "remember", "at_unix_ms": NOW, "text": "she is called Hannah",
        "replaces": 7, "shown": [7]});
    let op_of = |unit: &str, ask: &Value| {
        let line = Operation::Remember.line(Some(unit), ask.clone()).unwrap();
        serde_json::from_slice::<Value>(&line).unwrap()["op"].clone()
    };
    assert_eq!(op_of(MIND.unit, &ask), "correct");
    let plain = json!({"at_unix_ms": NOW, "text": "she is called Hannah"});
    assert_eq!(op_of(MIND.unit, &plain), "keep");
    let itself =
        json!({"op": "correct", "at_unix_ms": NOW, "text": "x", "replaces": 7, "shown": [7]});
    assert!(Operation::Remember.line(Some(MIND.unit), itself).is_err());
}

/// The night (contract 0.295), through the application's server loop, Days store and bus, with
/// `pai-learn` as the caller: what is owed, the text of each job, and what is kept of the answers.
#[test]
fn learn_has_the_days_that_are_over_written_down_and_nothing_twice() {
    use pai_msgs::memory_night::{Ask, Kept, Owed};
    const DAY: u64 = 86_400_000;
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lni{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let path = scratch.0.join("m");
    let bus = Bus::new(scratch.0.join("b")).unwrap();
    let store_dir = scratch.0.join("store");
    let mut make = fs::DirBuilder::new();
    make.mode(0o700).create(&store_dir).unwrap();
    let mut server = Server::bind(&path).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(LEARN.unit.into()),
            };
            service::Server::bind_private_for_test(&bus, name, ty, "memory", allowed, caller)
        })
        .unwrap();
    let pages = crate::pages::Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    server.keeping_pages(pages);
    let stop = server.stopper();
    let options = Options {
        dir: store_dir,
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
    // As the mind keeps them, with the room and who said each: two of last week, one of today.
    for (at, heard) in [
        (NOW - 4 * DAY, "I play the viola in an orchestra"),
        (NOW - 3 * DAY, "I am building a kayak from cedar"),
        (NOW - 60_000, "I like lemon in my tea"),
    ] {
        let line =
            json!({"op":"append","at_unix_ms":at,"heard":heard,"said":"Nice!","speaker":PERSON});
        assert_eq!(socket(&path, line)["ok"], true);
    }
    let mut night = client(&bus, Operation::Night);
    let mut calls = 0;
    let mut ask = |body: Value, said: Option<Value>| {
        calls += 1;
        let said = said.map(|said| said.to_string().into_bytes());
        let (answer, text) = night.call_attached(
            &format!("n{calls}"),
            &body,
            said.as_deref(),
            128 * 1024,
            WAIT,
        )?;
        let text = text.map(|text| serde_json::from_slice::<Value>(&text).unwrap());
        Ok::<_, io::Error>((answer, text))
    };
    let body = |ask: Ask| serde_json::to_value(ask).unwrap();
    let person = || PERSON.to_owned();
    let owed = |answer: (Value, Option<Value>)| serde_json::from_value::<Owed>(answer.0).unwrap();
    let kept = |answer: (Value, Option<Value>)| serde_json::from_value::<Kept>(answer.0).unwrap();
    // Two days over, today not, and nothing else before they are read.
    let first = owed(ask(body(Ask::Owed {}), None).unwrap());
    assert_eq!(first.days.len(), 2, "{first:?}");
    assert!(first.weeks.is_empty(), "{first:?}");
    for day in &first.days {
        let day_ask = Ask::Day {
            person: person(),
            day: day.day.clone(),
            after_id: day.after_id,
        };
        let input = ask(body(day_ask), None).unwrap().1.unwrap();
        let record = &input["records"][0];
        let fact = json!({"kind":"habit","claim":record["heard"],"cites":[record["id"]],"strength":"said"});
        let job = input["job"].as_str().unwrap().to_owned();
        let keep = body(Ask::Keep {
            person: person(),
            job,
        });
        // Without what the model said there is nothing to keep, and the day stays owed.
        assert!(ask(keep.clone(), None).is_err());
        let kept = kept(ask(keep, Some(json!({"facts":[fact]}))).unwrap());
        assert_eq!((kept.accepted, kept.dropped), (1, 0), "{kept:?}");
    }
    // Now their week.
    let then = owed(ask(body(Ask::Owed {}), None).unwrap());
    assert!(then.days.is_empty(), "{then:?}");
    assert_eq!(then.weeks.len(), 1, "{then:?}");
    let week = Ask::Week {
        person: person(),
        week: then.weeks[0].week.clone(),
    };
    let input = ask(body(week), None).unwrap().1.unwrap();
    let items = input["items"].as_array().unwrap();
    let cites: Vec<&Value> = items.iter().map(|item| &item["id"]).collect();
    let text = "They play the viola and are building a kayak from cedar.";
    let said = json!({"chapter": {"text": text, "cites": cites}});
    let job = input["job"].as_str().unwrap().to_owned();
    let keep = body(Ask::Keep {
        person: person(),
        job,
    });
    let kept = kept(ask(keep, Some(said)).unwrap());
    assert_eq!(kept.accepted, 1, "{kept:?}");
    assert_eq!(
        owed(ask(body(Ask::Owed {}), None).unwrap()),
        Owed::default()
    );
    // Nothing else: no op of the store's own, no other field, no job of another kind.
    for other in [
        json!({"op":"nightly_pending"}),
        json!({"op":"forget_all"}),
        json!({"op":"owed","person":PERSON}),
        json!({"op":"day","person":PERSON}),
        json!({"op":"keep","person":PERSON,"job":"x1"}),
    ] {
        assert!(ask(other.clone(), Some(json!({}))).is_err(), "{other}");
    }
    stop.stop();
    worker.join().unwrap();
}

/// The talk's two requests over a real local bus. Repeated synthetic lines
/// keep the seeded vectors reproducible. Only query inference is timed.
/// Use the pinned model and tokenizer from deploy/product/models.json.
#[test]
#[ignore = "local timing with the product's semantic model"]
fn time_spoken_recall_over_bus() {
    use crate::semantic::local::{Local, Model};
    use sha2::{Digest, Sha256};
    use std::sync::mpsc;
    use std::time::Instant;

    struct Timed(Days, mpsc::Sender<u128>);
    impl crate::server::Memory for Timed {
        fn answer(&mut self, line: &[u8], now: u64) -> crate::protocol::Answer {
            let start = Instant::now();
            let answer = crate::days_protocol::answer(&mut self.0, line, now);
            self.1.send(start.elapsed().as_micros()).unwrap();
            answer
        }
    }
    let _turn = one_store_at_a_time();
    let root = PathBuf::from(format!("/tmp/lmr96-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let bus = Bus::new(scratch.0.join("b")).unwrap();
    let mut server = Server::bind(&scratch.0.join("m")).unwrap();
    server
        .bind_with(|op| {
            let (name, ty, allowed) = op.descriptor();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(MIND.unit.into()),
            };
            service::Server::bind_private_for_test(
                &bus,
                name,
                ty,
                "memory",
                &rooted(allowed),
                caller,
            )
        })
        .unwrap();
    let dir = PathBuf::from(pai_env::var("PAI_MEMORY_SEMANTIC_MODEL").unwrap());
    let pins: Value =
        serde_json::from_str(include_str!("../../../../../deploy/product/models.json")).unwrap();
    let digest = |file: &str| {
        pins["models"]
            .as_array()
            .unwrap()
            .iter()
            .find(|pin| pin["path"] == format!("/opt/pai/memory/models/semantic/{file}"))
            .unwrap()["sha256"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let model = Model::open(&dir, &digest("model.onnx"), &digest("tokenizer.json")).unwrap();
    let phrases = [
        "I put the violin beside the blue suitcase in the attic",
        "Please check my calendar for a meeting after lunch",
        "Do you remember who I met for coffee in the garden?",
        "I take the train at seven when I visit my sister",
        "The bread is in the oven and the timer is on",
        "Tell me when the light on my desk turns red",
        "Can you find the notebook from my morning meeting?",
        "I left the umbrella by the door at work",
        "There are two bags on the floor near my window",
        "Where did we leave the invitation to the party?",
        "My jacket needs a button and the coat needs mending",
        "I need a ticket for my trip to the coast",
    ];
    let vectors: Vec<Vec<u8>> = phrases
        .iter()
        .map(|p| {
            model
                .embed(p)
                .unwrap()
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect()
        })
        .collect();
    let (record, store_time) = mpsc::channel();
    let (report, model_time) = mpsc::channel();
    let mut store = Days::open(
        Options {
            dir: scratch.0.join("store"),
            keep_days: 30,
            local: LocalTime::Offset(0),
        },
        NOW,
    )
    .unwrap();
    store
        .enable_semantic(Box::new(
            Local::new(
                "fixture",
                Box::new(move |text| {
                    let started = Instant::now();
                    let result = model.embed(text);
                    report.send(started.elapsed().as_micros()).unwrap();
                    result
                }),
            )
            .with_exchanges(true),
        ))
        .unwrap();
    store.enable_recall_fused();
    store.enable_correction_pull();
    let tx = store.db.transaction().unwrap();
    for person in ["everyone", PERSON] {
        tx.execute("INSERT OR IGNORE INTO people(person) VALUES(?1)", [person])
            .unwrap();
    }
    {
        let mut entry = tx.prepare("INSERT INTO entries(person,id,kind,at_unix_ms,day,heard,said,text,used_unix_ms,active) VALUES(?1,?2,'exchange',?3,'2026-10-13',?4,'All right.','',?3,1)").unwrap();
        let mut search = tx
            .prepare("INSERT INTO search(rowid,body) VALUES(?1,?2)")
            .unwrap();
        let mut speaker = tx
            .prepare("INSERT INTO speakers(rid,speaker) VALUES(?1,?2)")
            .unwrap();
        let mut vector = tx
            .prepare("INSERT INTO semantic_vectors(rid,model,vector) VALUES(?1,'fixture',?2)")
            .unwrap();
        for i in 0..9600 {
            let room = i < 9000;
            let id = if room { i + 1 } else { i - 8999 };
            let at = NOW - (9600 - i) as u64 * 6000;
            let k = i % phrases.len();
            entry
                .execute(rusqlite::params![
                    if room { "everyone" } else { PERSON },
                    id,
                    at,
                    phrases[k]
                ])
                .unwrap();
            let rid = tx.last_insert_rowid();
            search.execute(rusqlite::params![rid, phrases[k]]).unwrap();
            vector.execute(rusqlite::params![rid, vectors[k]]).unwrap();
            if room && i % 3 == 0 {
                speaker.execute(rusqlite::params![rid, PERSON]).unwrap();
            }
        }
    }
    tx.commit().unwrap();
    let stop = server.stopper();
    let worker = thread::spawn(move || {
        server
            .run(&mut Timed(store, record), &mut || NOW, &mut |_| {})
            .unwrap()
    });
    let mut recall = client(&bus, Operation::Recall);
    let mut serial = 0;
    for (case, query) in [
        ("topic", "Where did I put the violin?"),
        (
            "wide",
            "Tell me about my meeting and the ticket for the train to work",
        ),
        ("miss", "Does anyone own a telescope?"),
    ] {
        let mut replies = [None, None];
        for run in 0..11 {
            for (phase, words) in [true, false].into_iter().enumerate() {
                let body = json!({"op":"recall","person":PERSON,"query":query,"with_room":true,
                   "fused":true,"words_first":words,"limit":200,"max_bytes":32768,
                   "recall_v2":true,"stem":true,"told_first":true});
                serial += 1;
                let id = format!("q{serial}");
                let start = Instant::now();
                let mut answer = recall.call(&id, &body, Duration::from_secs(30)).unwrap();
                let us = start.elapsed().as_micros();
                let store = store_time.recv_timeout(WAIT).unwrap();
                let embed = if words {
                    0
                } else {
                    model_time.recv_timeout(WAIT).unwrap()
                };
                assert_eq!(answer["ok"], true);
                let count = answer["entries"].as_array().unwrap().len();
                assert_eq!(count, if words && case == "miss" { 0 } else { 200 });
                // Only the measurement varies. The result itself must stay identical.
                let wait = answer.as_object_mut().unwrap().remove("vector_wait_us");
                if words {
                    assert!(wait.is_none());
                } else {
                    let wait = wait.unwrap().as_u64().unwrap();
                    assert!(u128::from(wait) <= store);
                    eprintln!("VECTOR96 {case} {run} {wait}");
                }
                let hash = format!("{:x}", Sha256::digest(answer.to_string().as_bytes()));
                assert_eq!(replies[phase].get_or_insert_with(|| hash.clone()), &hash);
                eprintln!("BUS96 {case} {run} {phase} {count} {us} {store} {embed} {hash}");
            }
        }
    }
    stop.stop();
    worker.join().unwrap();
}
