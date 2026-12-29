//! The way to speech to text is cut, and comes back.
use super::*;
use std::{
    io::{Read, Write},
    net::{Shutdown, SocketAddr, TcpStream},
    sync::atomic::AtomicU8,
};

pub(super) const WHOLE: u8 = 0;
/// Nothing goes through, and nobody is told: what was sent comes through once the way is there again.
pub(super) const DROPS: u8 = 1;
/// Whoever comes is turned away at once; what is open hears nothing any more.
pub(super) const REFUSES: u8 = 2;
pub(super) static WAY: AtomicU8 = AtomicU8::new(WHOLE);

thread_local! {
    pub(super) static NEAR: pai_ipc::near::Near = pai_ipc::near::Near::default();
    pub(super) static AT: std::cell::Cell<u16> = const { std::cell::Cell::new(0) };
}

/// `pai-cloud` names the nearer server, or none, having asked the relay for the `n`th time.
fn nearer_is(near: bool, n: u64) {
    if std::env::var("NEAR").is_err() {
        return;
    }
    let url = near.then(|| format!("http://127.0.0.1:{}", AT.with(std::cell::Cell::get)));
    let now = pai_msgs::RelayNear {
        read_us: n,
        listening: url,
        ..Default::default()
    };
    NEAR.with(|near| near.told(pai_ipc::near::Service::Listening, &now));
}

pub(super) fn relay(to: SocketAddr) -> SocketAddr {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = door.local_addr().unwrap();
    thread::spawn(move || {
        for one in door.incoming() {
            let Ok(one) = one else { continue };
            if WAY.load(Ordering::SeqCst) == REFUSES {
                let _ = one.shutdown(Shutdown::Both);
                continue;
            }
            thread::spawn(move || {
                stands();
                let Ok(other) = TcpStream::connect(to) else {
                    return;
                };
                let (a, b) = (one.try_clone().unwrap(), other.try_clone().unwrap());
                thread::spawn(move || carries(a, b));
                carries(other, one);
            });
        }
    });
    at
}

fn stands() {
    while WAY.load(Ordering::SeqCst) != WHOLE {
        thread::sleep(Duration::from_millis(5));
    }
}

fn carries(mut from: TcpStream, mut to: TcpStream) {
    let mut piece = [0; 4096];
    loop {
        match from.read(&mut piece) {
            Ok(n @ 1..) => {
                stands();
                if to.write_all(&piece[..n]).is_err() {
                    break;
                }
            }
            _ => break,
        }
    }
    let _ = to.shutdown(Shutdown::Both);
    let _ = from.shutdown(Shutdown::Both);
}

fn talk_stays_open(bus: &Bus, stop: Arc<AtomicBool>) {
    let mut world = bus
        .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
        .unwrap();
    thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            let state = serde_json::json!({
                "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
                "talking_to": "unknown", "voices_recent": 0, "conversation_open": true,
                "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
                "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1, "people": [],
            });
            let _ = world.publish_json(monotonic_us(), &state);
            thread::sleep(Duration::from_millis(200));
        }
    });
}

/// Lines told as over within `within`: id, words.
fn overs(room: &mut Room, within: Duration, want: usize) -> Vec<(String, bool, bool)> {
    let (by, mut out) = (Instant::now() + within, Vec::new());
    while Instant::now() < by && out.len() < want {
        room.hears(20, false);
        while let Some(message) = room.lines.recv(Duration::from_millis(20)).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            if line.r#final && line.again.is_none_or(|again| again == ReadAgain::Coming) {
                out.push((line.line, line.words.is_some(), line.words_unknown));
            }
        }
    }
    out
}

struct With {
    named: bool,
    called: bool,
    stop: bool,
    others: bool,
}

fn says(
    room: &mut Room,
    bus: &Bus,
    with: &With,
    names: &mut Publisher,
    stops: &mut Publisher,
    n: usize,
) {
    room.hears(400, true);
    if with.named {
        let name = serde_json::json!({"hearing": monotonic_us(), "score": 0.95, "ago_ms": 100});
        names.publish_json(monotonic_us(), &name).unwrap();
        thread::sleep(Duration::from_millis(30));
    }
    if with.stop {
        let stop = serde_json::json!({"score": 0.96, "ago_ms": 0, "word_us": monotonic_us(), "over": {"words": true}});
        stops.publish_json(monotonic_us(), &stop).unwrap();
        thread::sleep(Duration::from_millis(30));
    }
    room.hears(600, true);
    let open = bus
        .subscribers(HearingLine::TOPIC)
        .is_ok()
        .then(|| format!("run-line-{n}"))
        .unwrap();
    if with.called {
        let called = serde_json::json!({"line": open, "called": {"open": true, "why": "name"}, "waited_ms": 1, "at_us": monotonic_us(), "settled": false});
        room.verdicts.publish_json(monotonic_us(), &called).unwrap();
        thread::sleep(Duration::from_millis(30));
    }
    room.hears(400, false);
    if with.others {
        let turn: Option<HearingTurn> = room
            .turns
            .recv(Duration::ZERO)
            .unwrap()
            .and_then(|m| m.parse().ok());
        if let Some(turn) = turn.filter(|turn| turn.state == TurnState::Pausing) {
            let answer = serde_json::json!({"line": turn.line, "until_us": turn.since_us, "finished": "no", "others_follow": true, "at_us": monotonic_us()});
            let _ = room.pauses.publish_json(monotonic_us(), &answer);
        }
    }
    room.hears(1_900, false);
}

fn plays(name: &str, way: u8, with: &With, spoken: usize) -> String {
    WAY.store(WHOLE, Ordering::SeqCst);
    let also = std::env::var("ALSO").is_ok().then_some("vi");
    let mut room = Room::with(name, FOR_THE_LAMP, also, false);
    let bus = Bus::new(&room.root).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    let mut names = bus
        .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
        .unwrap();
    let mut stops = bus
        .publisher_declared(StopHeard::TOPIC, &StopHeard::declaration(), "stop")
        .unwrap();
    room.senses(true);
    nearer_is(true, 1);
    talk_stays_open(&bus, stop.clone());
    thread::sleep(Duration::from_millis(400));
    let mut out = format!("{name}: ");
    let mut n = 0;
    for _ in 0..2 {
        n += 1;
        says(&mut room, &bus, with, &mut names, &mut stops, n);
    }
    out += &format!(
        "before {} | ",
        overs(&mut room, Duration::from_secs(4), 2).len()
    );
    WAY.store(way, Ordering::SeqCst);
    for _ in 0..spoken {
        n += 1;
        says(&mut room, &bus, with, &mut names, &mut stops, n);
        thread::sleep(Duration::from_millis(400));
    }
    let done = overs(&mut room, Duration::from_secs(3), spoken).len();
    out += &format!("in the cut {done} of {spoken} | ");
    WAY.store(WHOLE, Ordering::SeqCst);
    // It is begun anew: none for a moment, then the same one again.
    nearer_is(false, 2);
    nearer_is(true, 3);
    let began = Instant::now();
    for _ in 0..3 {
        n += 1;
        says(&mut room, &bus, with, &mut names, &mut stops, n);
        thread::sleep(Duration::from_millis(400));
    }
    let after = overs(&mut room, Duration::from_secs(30), spoken + 3 - done);
    let read = after.iter().filter(|(_, words, _)| *words).count();
    out += &format!(
        "after: {} more over, {read} with words, {:.1} s",
        after.len(),
        began.elapsed().as_secs_f32()
    );
    stop.store(true, Ordering::Relaxed);
    out
}

#[test]
fn hearing_cut() {
    let only = std::env::var("ONLY").unwrap_or_default();
    for (what, with) in [
        (
            "named",
            With {
                named: true,
                called: false,
                stop: false,
                others: false,
            },
        ),
        (
            "called",
            With {
                named: true,
                called: true,
                stop: false,
                others: false,
            },
        ),
        (
            "stop",
            With {
                named: false,
                called: false,
                stop: true,
                others: false,
            },
        ),
        (
            "others",
            With {
                named: true,
                called: true,
                stop: false,
                others: true,
            },
        ),
        (
            "all",
            With {
                named: true,
                called: true,
                stop: true,
                others: true,
            },
        ),
    ] {
        for (kind, way) in [("r", REFUSES), ("d", DROPS)] {
            let name = format!("cut-{what}-{kind}");
            if name != only {
                continue;
            }
            eprintln!(
                "PLAY {}",
                plays(
                    &name,
                    way,
                    &with,
                    std::env::var("LINES").map_or(4, |n| n.parse().unwrap())
                )
            );
        }
    }
}
