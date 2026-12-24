//! The executive as the voice meets it: a directory, a list, a socket.
use pai_actions::{
    Executive,
    light::{BusLight, Light, STATE},
    server::{CALL_SOCKET, CATALOG_FILE, READY_FILE, serve, serve_with_clock},
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// A light that is what it was last asked to be.
struct Lit(pai_msgs::Light);
impl Lit {
    fn new() -> Self {
        Self(pai_msgs::Light::new(true, "warm", 3).unwrap())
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
        true
    }
}
/// No ring owner at all.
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

fn directory(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "lamp-actions-{name}-{}-{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos()
    ));
    std::fs::create_dir_all(&path).unwrap();
    path
}
fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let started = Instant::now();
    while !ready() {
        assert!(started.elapsed() < Duration::from_secs(5), "never: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn ask(home: &Path, line: &[u8]) -> Value {
    let mut stream = UnixStream::connect(home.join(CALL_SOCKET)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream.write_all(line).unwrap();
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer).unwrap();
    serde_json::from_str(&answer).unwrap()
}
fn names(home: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(home.join(CATALOG_FILE)).unwrap_or_default();
    serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|file| {
            Some(
                file["tools"]
                    .as_array()?
                    .iter()
                    .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
                    .collect(),
            )
        })
        .unwrap_or_default()
}

/// Whether what the ring's owner last said still holds by the bus's clock.
/// Expired here, it is past what the executive allows it as well.
fn owner_says(bus: &pai_bus::Bus) -> bool {
    bus.latest(STATE)
        .unwrap()
        .is_some_and(|state| !state.expired)
}

/// The light's functions are offered while the ring's owner says what it
/// shows, and for a grace after it stops (`LIGHT_GRACE`, here 300 ms). Here
/// it starts after the executive, shows what it is asked, and then goes:
/// the list follows it both ways.
#[test]
fn the_light_is_offered_when_its_owner_appears_and_withdrawn_when_it_goes() {
    let home = directory("light");
    let root = directory("light-bus");
    let stop = Arc::new(AtomicBool::new(false));
    // The executive's periods on a clock the test moves on: the list is
    // looked at again once the owner's change is on the bus and the test
    // has moved the clock by two seconds, not after two seconds of waiting.
    // Two seconds is the period docs/actions.md gives, so an executive that
    // looked again less often would fail here.
    let base = Instant::now();
    let ahead_ms = Arc::new(AtomicU64::new(0));
    let serving = {
        let (home, root, stop) = (home.clone(), root.clone(), stop.clone());
        let ahead_ms = ahead_ms.clone();
        std::thread::spawn(move || {
            // A short grace on the wall clock, which the test does not move:
            // what the owner said expires 600 ms after it stops, longer.
            let bus = pai_bus::Bus::new(&root).unwrap();
            let mut executive = Executive {
                light: Some(BusLight::graced(bus, Duration::from_millis(300)).unwrap()),
            };
            let now = move || base + Duration::from_millis(ahead_ms.load(Ordering::Acquire));
            serve_with_clock(&home, &mut executive, &stop, None, None, &now)
        })
    };
    let look_again = || {
        ahead_ms.fetch_add(2_000, Ordering::AcqRel);
    };
    let bus = pai_bus::Bus::new(&root).unwrap();
    until("ready", || home.join(READY_FILE).exists());
    assert!(names(&home).is_empty());
    assert_eq!(
        ask(&home, b"{\"op\":\"call\",\"name\":\"light_on\"}\n"),
        json!({"ok":false,"error":"I can't do that."})
    );

    // The ring's owner: says what it shows once a second, and shows what
    // it is asked for.
    let owner_stop = Arc::new(AtomicBool::new(false));
    let owner = {
        let (root, owner_stop) = (root.clone(), owner_stop.clone());
        std::thread::spawn(move || {
            let bus = pai_bus::Bus::new(&root).unwrap();
            let mut state = bus
                .publisher_declared(STATE, &pai_msgs::Light::declaration(), "ring")
                .unwrap();
            state.expires_after(Some(Duration::from_millis(600)));
            // A lamp that was left off, purple, at its third level.
            let mut shown = pai_msgs::Light::new(false, "purple", 3).unwrap();
            let mut tick = 0u64;
            while !owner_stop.load(Ordering::Acquire) {
                if let Ok(Some(wanted)) = bus.latest(pai_actions::light::WANTED)
                    && let Ok(wanted) = wanted.parse::<pai_msgs::Light>()
                {
                    shown = wanted;
                }
                tick += 1;
                state.publish_json(tick, &shown).unwrap();
                std::thread::sleep(Duration::from_millis(20));
            }
        })
    };
    until("the owner says what it shows", || owner_says(&bus));
    look_again();
    until("the light is offered", || names(&home).len() == 7);
    assert_eq!(
        ask(&home, b"{\"op\":\"call\",\"name\":\"light_on\"}\n"),
        json!({"ok":true,"result":{"result":"My light is on, purple.","next":pai_actions::SHORT_NEXT,"say":"Done."}})
    );
    assert_eq!(
        ask(
            &home,
            b"{\"op\":\"call\",\"name\":\"light_colour\",\"args\":{\"colour\":\"blue\"}}\n"
        )["result"]["result"],
        "My light is blue now."
    );
    // Warmer, through the socket as the voice asks it: blue is off the
    // warmth scale, so it becomes warm, said as what it is now (a warm
    // white); then a step cooler, white, said from and to (the first
    // builder, 17 Oct 14:16, and #1367's scene).
    assert_eq!(
        ask(&home, b"{\"op\":\"call\",\"name\":\"light_warmer\"}\n")["result"]["result"],
        "My light is warm white now."
    );
    assert_eq!(
        ask(&home, b"{\"op\":\"call\",\"name\":\"light_cooler\"}\n")["result"]["result"],
        "My light is a step cooler, from warm white to white."
    );
    assert_eq!(
        ask(
            &home,
            b"{\"op\":\"call\",\"name\":\"light_colour\",\"args\":{\"colour\":\"blue\"}}\n"
        )["result"]["result"],
        "My light is blue now."
    );
    // One word out of ten, and nothing else.
    for refused in [
        b"{\"op\":\"call\",\"name\":\"light_colour\",\"args\":{\"colour\":\"beige\"}}\n".as_slice(),
        b"{\"op\":\"call\",\"name\":\"light_colour\",\"args\":{\"colour\":\"blue\",\"rgb\":[1,2,3]}}\n".as_slice(),
        b"{\"op\":\"call\",\"name\":\"light_colour\"}\n".as_slice(),
    ] {
        assert_eq!(
            ask(&home, refused)["error"],
            "That is not a colour my light can show."
        );
    }
    assert_eq!(
        ask(&home, b"{\"op\":\"call\",\"name\":\"light_dimmer\"}\n")["result"]["result"],
        "My light is a step dimmer, at level 2 of 5."
    );
    // What is on the bus is the light by name, as the ring's owner reads it.
    let asked: pai_msgs::Light = pai_bus::Bus::new(&root)
        .unwrap()
        .latest(pai_actions::light::WANTED)
        .unwrap()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(asked, pai_msgs::Light::new(true, "blue", 2).unwrap());
    // The owner goes. What it last said goes stale, and after the grace
    // (`LIGHT_GRACE`, here 300 ms) the list empties.
    owner_stop.store(true, Ordering::Release);
    owner.join().unwrap();
    until("what the owner said has expired", || !owner_says(&bus));
    look_again();
    until("the light is withdrawn", || names(&home).is_empty());
    assert_eq!(
        ask(&home, b"{\"op\":\"call\",\"name\":\"light_off\"}\n"),
        json!({"ok":false,"error":"I can't do that."})
    );
    stop.store(true, Ordering::Release);
    serving.join().unwrap().unwrap();
    std::fs::remove_dir_all(home).unwrap();
    std::fs::remove_dir_all(root).unwrap();
}

/// A second executive on the same directory is refused while the first
/// answers, and takes over a socket nobody answers on.
#[test]
fn one_executive_to_a_directory() {
    let home = directory("one");
    let stop = Arc::new(AtomicBool::new(false));
    let serving = {
        let (home, stop) = (home.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut executive = Executive {
                light: None::<NoLight>,
            };
            serve(&home, &mut executive, &stop)
        })
    };
    until("ready", || home.join(READY_FILE).exists());
    let mut second = Executive {
        light: None::<NoLight>,
    };
    let refused = serve(&home, &mut second, &AtomicBool::new(true)).unwrap_err();
    assert_eq!(refused.kind(), std::io::ErrorKind::AddrInUse);
    stop.store(true, Ordering::Release);
    serving.join().unwrap().unwrap();
    // A socket file left by a process that died: taken over.
    drop(std::os::unix::net::UnixListener::bind(home.join(CALL_SOCKET)).unwrap());
    serve(&home, &mut second, &AtomicBool::new(true)).unwrap();
    std::fs::remove_dir_all(home).unwrap();
}

/// The part says it is well, with what it can do now and how many calls it
/// answered, for the lamp's health.
#[test]
fn its_report_says_what_it_can_do_and_how_much_it_did() {
    use pai_actions::server::report;
    let none = report(&[], 0);
    assert_eq!(none.level, pai_msgs::Level::Ok);
    let value = |d: &pai_msgs::Diagnostic, key: &str| {
        d.values
            .iter()
            .find(|fact| fact.key == key)
            .map(|fact| fact.value.clone())
    };
    assert_eq!(value(&none, "can_do").as_deref(), Some("nothing now"));
    assert_eq!(value(&none, "answered").as_deref(), Some("0"));
    assert_eq!(none.name, "actions");
}

/// A caller is taken as soon as it connects, not at the end of the server's
/// wait for one (`IDLE`): calls a moment apart, as the voice makes them, are
/// each answered well inside it (#1806; a sleep there kept each call waiting
/// up to 50 ms). While nobody calls, the server still wakes for its health
/// report and its stop flag.
#[test]
fn a_caller_is_answered_at_once_and_an_idle_server_still_reports_and_stops() {
    use pai_actions::server::{IDLE, REPORT_EVERY};
    let home = directory("idle");
    // A short root: a Unix socket's address holds 103 bytes.
    let root = PathBuf::from(format!("/tmp/la-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut heard = bus
        .subscribe_typed(
            pai_msgs::Diagnostic::TOPIC,
            "test",
            pai_msgs::Diagnostic::TYPE,
        )
        .unwrap();
    let health = bus
        .publisher_declared(
            pai_msgs::Diagnostic::TOPIC,
            &pai_msgs::Diagnostic::declaration(),
            "actions",
        )
        .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    // The report's period on a clock the test moves on.
    let base = Instant::now();
    let ahead_ms = Arc::new(AtomicU64::new(0));
    let serving = {
        let (home, stop) = (home.clone(), stop.clone());
        let ahead_ms = ahead_ms.clone();
        std::thread::spawn(move || {
            let mut executive = Executive {
                light: Some(Lit::new()),
            };
            let now = move || base + Duration::from_millis(ahead_ms.load(Ordering::Acquire));
            serve_with_clock(&home, &mut executive, &stop, Some(health), None, &now)
        })
    };
    until("ready", || home.join(READY_FILE).exists());
    let report = |heard: &mut pai_bus::Subscriber| -> pai_msgs::Diagnostic {
        heard
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("a health report")
            .parse()
            .unwrap()
    };
    let answered = |report: &pai_msgs::Diagnostic| {
        report
            .values
            .iter()
            .find(|fact| fact.key == "answered")
            .map(|fact| fact.value.clone())
    };
    assert_eq!(answered(&report(&mut heard)).as_deref(), Some("0"));

    // Ten calls, each a moment after the last answer, while the server
    // waits for its next caller.
    let mut took = Vec::new();
    for call in 0..10 {
        std::thread::sleep(Duration::from_millis(5));
        let name = if call % 2 == 0 {
            "light_brighter"
        } else {
            "light_dimmer"
        };
        let started = Instant::now();
        let answer = ask(
            &home,
            format!("{{\"op\":\"call\",\"name\":\"{name}\"}}\n").as_bytes(),
        );
        took.push(started.elapsed());
        assert_eq!(answer["ok"], true, "{answer}");
    }
    took.sort();
    let middle = took[took.len() / 2];
    assert!(
        middle < IDLE / 2,
        "the middle call took {middle:?}, against IDLE {IDLE:?}: {took:?}"
    );

    // Nobody calls. A period on, it says it is well again, with the ten.
    ahead_ms.fetch_add(REPORT_EVERY.as_millis() as u64, Ordering::AcqRel);
    assert_eq!(answered(&report(&mut heard)).as_deref(), Some("10"));

    // And it stops within a few of its waits.
    let stopping = Instant::now();
    stop.store(true, Ordering::Release);
    until("the server stops", || serving.is_finished());
    assert!(
        stopping.elapsed() < Duration::from_secs(1),
        "{:?}",
        stopping.elapsed()
    );
    serving.join().unwrap().unwrap();
    std::fs::remove_dir_all(home).unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
