//! Speech to text goes away, stays away and comes back: the ear has words again, without a restart.
use super::*;
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{
        LazyLock,
        atomic::{AtomicU8, Ordering as Order},
    },
};
use tokio::net::TcpStream;

const UP: u8 = 0;
/// Every connection is closed, the open ones too.
const RESET: u8 = 1;
/// Nothing comes back and nothing is closed: a network that swallows.
const SILENT: u8 = 2;

static MODES: LazyLock<Mutex<HashMap<String, Arc<AtomicU8>>>> = LazyLock::new(Mutex::default);

fn mode(name: &str) -> Arc<AtomicU8> {
    MODES.lock().unwrap().entry(name.to_owned()).or_default().clone()
}

/// `to`, or a wire to it that the test can cut.
pub(super) fn through(runtime: &tokio::runtime::Runtime, name: &str, to: SocketAddr) -> SocketAddr {
    if !name.starts_with("gone") {
        return to;
    }
    let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let at = listener.local_addr().unwrap();
    let mode = mode(name);
    runtime.spawn(async move {
        while let Ok((near, _)) = listener.accept().await {
            tokio::spawn(carry(near, to, mode.clone()));
        }
    });
    at
}

async fn carry(mut near: TcpStream, to: SocketAddr, mode: Arc<AtomicU8>) {
    let mut far = match mode.load(Order::Relaxed) {
        RESET => return,
        SILENT => None,
        _ => TcpStream::connect(to).await.ok(),
    };
    let (mut up, mut down) = ([0; 4096], [0; 4096]);
    // A wire that once swallowed stays dead, as a lost one does: only a new connection gets through.
    let mut dead = far.is_none();
    loop {
        match mode.load(Order::Relaxed) {
            RESET => return,
            SILENT => dead = true,
            _ => {}
        }
        let look = tokio::time::sleep(Duration::from_millis(50));
        match far.as_mut().filter(|_| !dead) {
            Some(far) => tokio::select! {
                got = near.read(&mut up) => match got { Ok(n) if n > 0 => { if mode.load(Order::Relaxed) == UP && far.write_all(&up[..n]).await.is_err() { return; } } _ => return },
                got = far.read(&mut down) => match got { Ok(n) if n > 0 => { if mode.load(Order::Relaxed) == UP && near.write_all(&down[..n]).await.is_err() { return; } } _ => return },
                () = look => {}
            },
            None => tokio::select! {
                got = near.read(&mut up) => if !matches!(got, Ok(n) if n > 0) { return },
                () = look => {}
            },
        }
    }
}

/// One thing said. None: no line came to its end; Some: whether it had words.
fn say(room: &mut Room) -> Option<bool> {
    while room.lines.recv(Duration::ZERO).unwrap().is_some() {}
    room.hears(1_000, true);
    room.hears(700, false);
    let by = Instant::now() + Duration::from_secs(15);
    while Instant::now() < by {
        room.hears(20, false);
        while let Some(message) = room.lines.recv(Duration::from_millis(20)).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            if line.r#final && line.words.is_some() {
                return Some(true);
            }
            if line.r#final {
                return Some(false);
            }
        }
    }
    None
}

fn gone(name: &str, how: u8, talk: bool) {
    let away = Duration::from_secs(std::env::var("GONE_S").map_or(60, |s| s.parse().unwrap()));
    let mut room = Room::new(name);
    let bus = Bus::new(&room.root).unwrap();
    let mut world = bus
        .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
        .unwrap();
    let mut tell = move || {
        let state = serde_json::json!({
            "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
            "talking_to": "unknown", "voices_recent": 0, "conversation_open": talk,
            "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
            "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1, "people": [],
        });
        world.publish_json(monotonic_us(), &state).unwrap();
        thread::sleep(Duration::from_millis(100));
    };
    room.senses(true);
    tell();
    assert_eq!(say(&mut room), Some(true), "{name}: words before");
    mode(name).store(how, Order::Relaxed);
    let began = Instant::now();
    let (mut said, mut ended, mut worded) = (0, 0, 0);
    while began.elapsed() < away {
        tell();
        let had = say(&mut room);
        said += 1;
        ended += u32::from(had.is_some());
        worded += u32::from(had == Some(true));
        thread::sleep(Duration::from_secs(if away.as_secs() > 300 { 20 } else { 3 }));
    }
    println!("{name}: away {} s: {said} said, {ended} lines ended, {worded} with words", away.as_secs());
    mode(name).store(UP, Order::Relaxed);
    let after: Vec<_> = (0..5)
        .map(|_| {
            tell();
            let had = say(&mut room);
            thread::sleep(Duration::from_secs(2));
            had
        })
        .collect();
    println!("{name}: back: {after:?}");
    assert!(after.contains(&Some(true)), "{name}: DEAF after the service came back");
}

#[test]
fn gone_reset_in_the_room() {
    gone("gone-reset-room", RESET, false);
}

#[test]
fn gone_silent_in_the_room() {
    gone("gone-silent-room", SILENT, false);
}

#[test]
fn gone_reset_in_a_talk() {
    gone("gone-reset-talk", RESET, true);
}

#[test]
fn gone_silent_in_a_talk() {
    gone("gone-silent-talk", SILENT, true);
}

#[test]
fn gone_silent_one_reader_for_all() {
    gone("gone-silent-nova", SILENT, false);
}

#[test]
fn gone_reset_one_reader_for_all() {
    gone("gone-reset-nova", RESET, false);
}

/// A full room: a line every few seconds, before, while and after. Sound goes at the pace it is said.
struct Full {
    room: Room,
    tell: Box<dyn FnMut()>,
    told: Instant,
    /// The lines said so far: the next is `run-line-{said + 1}`.
    said: u32,
    /// Lines that came to their end: its number, whether it had words.
    over: HashMap<u32, bool>,
}

impl Full {
    fn take(&mut self) {
        while let Some(message) = self.room.lines.recv(Duration::ZERO).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            let number = line.line.rsplit('-').next().unwrap().parse().unwrap();
            if line.r#final {
                *self.over.entry(number).or_default() |= line.words.is_some();
            }
        }
    }

    fn blocks(&mut self, ms: u64, loud: bool) {
        for _ in 0..ms / 20 {
            let next = Instant::now() + Duration::from_millis(20);
            self.room.hears(20, loud);
            if self.told.elapsed() > Duration::from_millis(700) {
                (self.tell)();
                self.told = Instant::now();
            }
            self.take();
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    }

    /// One thing said; `cut` happens in the middle of it.
    fn utter(&mut self, cut: Option<(&str, u8)>) {
        self.blocks(500, true);
        if let Some((name, how)) = cut {
            mode(name).store(how, Order::Relaxed);
        }
        self.blocks(500, true);
        self.blocks(800, false);
        self.said += 1;
    }
}

fn busy(name: &'static str, how: u8, talk: bool) {
    let away = Duration::from_secs(std::env::var("GONE_S").map_or(60, |s| s.parse().unwrap()));
    let room = Room::new(name);
    let bus = Bus::new(&room.root).unwrap();
    let mut world = bus
        .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
        .unwrap();
    let tell = Box::new(move || {
        let state = serde_json::json!({
            "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
            "talking_to": "unknown", "voices_recent": 0, "conversation_open": talk,
            "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
            "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1, "people": [],
        });
        world.publish_json(monotonic_us(), &state).unwrap();
    });
    let mut full = Full { room, tell, told: Instant::now(), said: 0, over: HashMap::new() };
    (full.tell)();
    thread::sleep(Duration::from_millis(300));
    full.room.senses(true);
    full.utter(None);
    full.utter(None);
    full.blocks(2_000, false);
    assert!(full.over.values().any(|words| *words), "{name}: words before");
    let before = full.said;
    full.utter(Some((name, how)));
    let began = Instant::now();
    while began.elapsed() < away {
        full.utter(None);
    }
    mode(name).store(UP, Order::Relaxed);
    let back = Instant::now();
    let first_new = full.said + 1;
    let ended = (before + 1..first_new).filter(|line| full.over.contains_key(line)).count();
    let waiting = (first_new - before - 1) as usize - ended;
    let mut heard = None;
    while heard.is_none() && back.elapsed() < Duration::from_secs(180) {
        full.utter(None);
        heard = full.over.iter().any(|(line, words)| *line >= first_new && *words).then(|| back.elapsed());
    }
    full.blocks(3_000, false);
    println!(
        "{name}: away {} s, {} lines said meanwhile, {ended} ended, {waiting} still waiting; first NEW line with words {:?} after the return",
        away.as_secs(),
        first_new - before - 1,
        heard
    );
    assert!(heard.is_some_and(|after| after < Duration::from_secs(20)), "{name}: late or DEAF: {heard:?}");
}

#[test]
fn busy_refusing_in_the_room() {
    busy("gone-reset-full-room", RESET, false);
}

#[test]
fn busy_hanging_in_the_room() {
    busy("gone-silent-full-room", SILENT, false);
}

#[test]
fn busy_refusing_in_a_talk() {
    busy("gone-reset-full-talk", RESET, true);
}

#[test]
fn busy_hanging_in_a_talk() {
    busy("gone-silent-full-talk", SILENT, true);
}

#[test]
fn busy_refusing_one_reader() {
    busy("gone-reset-full-nova", RESET, false);
}

#[test]
fn busy_hanging_one_reader() {
    busy("gone-silent-full-nova", SILENT, false);
}
