//! `memory/forgot` (the first builder, 10:5x on #2467): the real server on a
//! real socket, with a bus, tells each forget of everything kept under a
//! person after its answer, and nothing else.
use pai_memory::{Options, Server, Store, forgot::ForgotOut};
use pai_msgs::{MemoryForgot, MemoryForgotOne};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    thread,
    time::Duration,
};

/// 2026-10-13 12:00 UTC: the time the server is told it is.
const NOON: u64 = 1_791_892_800_000;

/// A directory of this test's own, under `/tmp` so that the bus's sockets'
/// paths fit in a Unix socket's address, as the bus's own tests do.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(format!("/tmp/lm{}{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ask(client: &mut BufReader<UnixStream>, request: Value) -> Value {
    client
        .get_mut()
        .write_all(format!("{request}\n").as_bytes())
        .unwrap();
    let mut line = String::new();
    client.read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

#[test]
fn a_forget_of_everything_kept_under_a_person_is_told_on_the_bus_and_nothing_else() {
    let scratch = Scratch::new("f");
    let root = scratch.0.join("b");
    fs::create_dir_all(&root).unwrap();
    let mut told = pai_bus::Bus::new(&root)
        .unwrap()
        .subscribe_typed(MemoryForgot::TOPIC, "t", MemoryForgot::TYPE)
        .unwrap();
    let mut told_one = pai_bus::Bus::new(&root)
        .unwrap()
        .subscribe_typed(MemoryForgotOne::TOPIC, "t", MemoryForgotOne::TYPE)
        .unwrap();
    let socket = scratch.0.join("m.sock");
    let server = Server::bind(&socket)
        .unwrap()
        .telling_forgets(ForgotOut::on(&root).unwrap());
    let stopper = server.stopper();
    let mut store = Store::open(
        Options {
            dir: scratch.0.join("store"),
            keep_days: 30,
            local: pai_memory::store::LocalTime::Offset(420),
        },
        NOON,
    )
    .unwrap();
    let serving = thread::spawn(move || {
        let mut now = NOON;
        server.run(
            &mut store,
            &mut || {
                now += 1;
                now
            },
            &mut |_| {},
        )
    });
    let stream = UnixStream::connect(&socket).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut client = BufReader::new(stream);
    let next = |told: &mut pai_bus::Subscriber, wait: Duration| {
        told.recv(wait)
            .unwrap()
            .map(|message| message.parse::<MemoryForgot>().unwrap())
    };

    let answered = ask(
        &mut client,
        json!({"op":"forget_all","person":"p-0123456789abcdef"}),
    );
    assert_eq!(answered["ok"], true, "{answered}");
    assert_eq!(
        next(&mut told, Duration::from_secs(5)),
        Some(MemoryForgot {
            person: Some("p-0123456789abcdef".into())
        })
    );
    let answered = ask(&mut client, json!({"op":"forget_all","person":null}));
    assert_eq!(answered["ok"], true, "{answered}");
    assert_eq!(
        next(&mut told, Duration::from_secs(5)),
        Some(MemoryForgot { person: None })
    );
    // One of an id memory doesn't make, which could be a name: that something
    // was forgotten is told, not whose.
    let answered = ask(&mut client, json!({"op":"forget_all","person":"mai"}));
    assert_eq!(answered["ok"], true, "{answered}");
    let one = told_one.recv(Duration::from_secs(5)).unwrap();
    assert_eq!(one.expect("told").parse::<Value>().unwrap(), json!({}));
    // A refused forget, that one, a forget of the last thing, and a status:
    // none told here.
    for request in [
        json!({"op":"forget_all","person":"NOT AN ID"}),
        json!({"op":"forget_last","person":"p-0123456789abcdef"}),
        json!({"op":"status","person":null}),
    ] {
        ask(&mut client, request);
    }
    assert_eq!(next(&mut told, Duration::from_millis(300)), None);
    drop(client);
    stopper.stop();
    serving.join().unwrap().unwrap();
}

/// Whoever wakes on `memory/forgot` and reads what is told of that person again must not get the old.
#[test]
fn what_is_told_of_a_person_is_emptied_before_their_forget_is_told() {
    const PERSON: &str = "p-0123456789abcdef";
    let scratch = Scratch::new("o");
    let root = scratch.0.join("b");
    fs::create_dir_all(&root).unwrap();
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut forgot = bus
        .subscribe_typed(MemoryForgot::TOPIC, "t", MemoryForgot::TYPE)
        .unwrap();
    let local = || pai_memory::store::LocalTime::Offset(420);
    let kept = scratch.0.join("store");
    let mut store = Store::open(
        Options {
            dir: kept.clone(),
            keep_days: 30,
            local: local(),
        },
        NOON,
    )
    .unwrap();
    let pages = pai_memory::pages::Pages::open(&kept, local(), 30).unwrap();
    pages.note_about(PERSON, NOON, "plays chess").unwrap();
    let socket = scratch.0.join("m.sock");
    let mut server = Server::bind(&socket)
        .unwrap()
        .telling_forgets(ForgotOut::on(&root).unwrap());
    server.keeping_pages(pages);
    let clock = pai_memory::ahead::Clock::Host;
    server.telling(pai_memory::told::ToldOut::on_clock(&root, clock).unwrap());
    let stopper = server.stopper();
    let serving =
        thread::spawn(move || server.run(&mut store, &mut || NOON, &mut |line| println!("{line}")));
    let stream = UnixStream::connect(&socket).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut client = BufReader::new(stream);
    let topic = pai_msgs::person_topic(PERSON).unwrap();
    let told = || bus.latest(&topic).unwrap().expect("told of them");
    // Answered once the server runs, so what it knew at its start has been told.
    ask(&mut client, json!({"op":"status","person":null}));
    let before = told().json().unwrap();
    assert!(
        before["about"].as_str().unwrap().contains("plays chess"),
        "{before}"
    );
    ask(&mut client, json!({"op":"forget_all","person":PERSON}));
    let said = forgot.recv(Duration::from_secs(5)).unwrap().unwrap();
    let after = told();
    let emptied = after.json().unwrap();
    let mark = &emptied["forgot"];
    assert_eq!(emptied, json!({"about":"","asked":[],"forgot":mark}));
    assert!(mark.is_string() && *mark != before["forgot"], "{emptied}");
    assert!(after.header.at_us <= said.header.at_us, "emptied first");
    drop(client);
    stopper.stop();
    serving.join().unwrap().unwrap();
}

/// On a scene's clock (the virtual lamp's) a forget is told at the scene's time and as its boot's, so
/// the models that run on it take it.
#[test]
fn on_a_scenes_clock_a_forget_is_told_at_the_scenes_time() {
    let scratch = Scratch::new("s");
    let root = scratch.0.join("b");
    fs::create_dir_all(&root).unwrap();
    let file = scratch.0.join("scene-clock");
    fs::write(&file, "7000000 1798020000000\n").unwrap();
    let clock = pai_memory::ahead::Clock::scene(&file, "scene").unwrap();
    let mut told = clock
        .bus(&root)
        .unwrap()
        .subscribe_typed(
            pai_msgs::MemoryForgotOne::TOPIC,
            "t",
            pai_msgs::MemoryForgotOne::TYPE,
        )
        .unwrap();
    let mut out = ForgotOut::on_clock(&root, clock).unwrap();
    let now_us = out.now_us();
    out.tell_one(now_us).unwrap();
    let message = told.recv(Duration::from_secs(5)).unwrap().expect("told");
    assert_eq!(message.header.at_us, 7_000_000);
}
