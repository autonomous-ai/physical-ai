//! eighth, 29 Dec: sim-1's wire, with a slow state; the drop itself is nft's, on the wire's port. Not for a branch.
use super::*;
use std::{
    collections::HashMap,
    net::SocketAddr,
    process::Command,
    sync::{
        LazyLock,
        atomic::{AtomicBool as Flag, Ordering as Order},
    },
};
use tokio::net::TcpStream;

static SLOW: LazyLock<Mutex<HashMap<String, Arc<Flag>>>> = LazyLock::new(Mutex::default);
static PORTS: LazyLock<Mutex<HashMap<String, Vec<u16>>>> = LazyLock::new(Mutex::default);

fn slow(name: &str) -> Arc<Flag> {
    SLOW.lock().unwrap().entry(name.to_owned()).or_default().clone()
}

/// A delay line: what comes in goes out 1.5 s later while slow, in its order.
async fn pipe(mut from: tokio::net::tcp::OwnedReadHalf, mut to: tokio::net::tcp::OwnedWriteHalf, slow: Arc<Flag>) {
    let (tx, mut rx) = mpsc::unbounded_channel::<(tokio::time::Instant, Vec<u8>)>();
    tokio::spawn(async move {
        while let Some((due, bytes)) = rx.recv().await {
            tokio::time::sleep_until(due).await;
            if to.write_all(&bytes).await.is_err() {
                return;
            }
        }
    });
    let mut buffer = [0; 4096];
    while let Ok(read @ 1..) = from.read(&mut buffer).await {
        let late = if slow.load(Order::Relaxed) { 1500 } else { 0 };
        let due = tokio::time::Instant::now() + Duration::from_millis(late);
        if tx.send((due, buffer[..read].to_vec())).is_err() {
            return;
        }
    }
}

pub(super) fn through(runtime: &tokio::runtime::Runtime, name: &str, to: SocketAddr) -> SocketAddr {
    if !name.starts_with("gone") {
        return to;
    }
    let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let at = listener.local_addr().unwrap();
    PORTS.lock().unwrap().entry(name.to_owned()).or_default().push(at.port());
    let slow = slow(name);
    runtime.spawn(async move {
        while let Ok((near, _)) = listener.accept().await {
            let Ok(far) = TcpStream::connect(to).await else { continue };
            let ((a, b), (c, d)) = (near.into_split(), far.into_split());
            tokio::spawn(pipe(a, d, slow.clone()));
            tokio::spawn(pipe(c, b, slow.clone()));
        }
    });
    at
}

/// The address by a host's name, so that each connection looks it up.
pub(super) fn named(name: &str, scheme: &str, at: SocketAddr, path: &str) -> String {
    let host = if name.starts_with("gone") { "stt.test".to_owned() } else { at.ip().to_string() };
    format!("{scheme}://{host}:{}/{path}", at.port())
}

/// Whether the name is known: without it a lookup asks a resolver that isn't there, and fails at once.
fn known(on: bool) {
    let hosts = if on { "127.0.0.1 localhost stt.test\n" } else { "127.0.0.1 localhost\n" };
    std::fs::write("/etc/hosts", hosts).unwrap();
    std::fs::write("/etc/resolv.conf", "nameserver 127.0.0.2\noptions timeout:1 attempts:1\n").unwrap();
}

fn nft(line: &str) {
    let status = Command::new("nft").arg(line).status().unwrap();
    assert!(status.success(), "nft {line}");
}

/// Every packet to and from the wire is dropped as it arrives: nobody is told.
fn cut(name: &str, on: bool) {
    // One hosts file for the whole container: the run with names goes one test at a time.
    known(!on);
    let table = name.replace('-', "_");
    if !on {
        return nft(&format!("delete table inet {table}"));
    }
    nft(&format!("add table inet {table}"));
    nft(&format!("add chain inet {table} i {{ type filter hook input priority 0; }}"));
    for port in &PORTS.lock().unwrap()[name] {
        nft(&format!("add rule inet {table} i tcp dport {port} drop"));
        nft(&format!("add rule inet {table} i tcp sport {port} drop"));
    }
}

struct Full {
    name: &'static str,
    room: Room,
    world: Publisher,
    talk: bool,
    told: Instant,
    began: Instant,
    said: u32,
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
                let state = serde_json::json!({
                    "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
                    "talking_to": "unknown", "voices_recent": 0, "conversation_open": self.talk,
                    "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
                    "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1, "people": [],
                });
                self.world.publish_json(monotonic_us(), &state).unwrap();
                self.told = Instant::now();
            }
            self.take();
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    }

    /// Lines said for `secs`, then what came of them.
    fn talk_for(&mut self, phase: &str, secs: u64, closes_after: Option<u64>) {
        let (from, start) = (self.said, Instant::now());
        let opened = self.talk;
        while start.elapsed() < Duration::from_secs(secs) {
            if closes_after.is_some_and(|after| start.elapsed() >= Duration::from_secs(after)) {
                self.talk = false;
            }
            self.blocks(1_000, true);
            self.blocks(800, false);
            self.said += 1;
            self.blocks(2_200, false);
        }
        self.talk = opened;
        self.blocks(3_000, false);
        let of = from + 1..=self.said;
        let ended = of.clone().filter(|n| self.over.contains_key(n)).count();
        let worded = of.clone().filter(|n| self.over.get(n) == Some(&true)).count();
        println!("RESULT {} {phase} t={}s: said {} ended {ended} worded {worded}", self.name, self.began.elapsed().as_secs(), of.count());
    }
}

fn run(name: &'static str, talk: bool, closes: bool, quiet_cut: bool) {
    let secs = |var: &str, or: u64| std::env::var(var).map_or(or, |s| s.parse().unwrap());
    let (slow_s, cut_s) = (secs("SLOW_S", 180), secs("CUT_S", 600));
    known(true);
    let mut room = Room::new(name);
    let bus = Bus::new(&room.root).unwrap();
    let world = bus.publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world").unwrap();
    room.senses(true);
    let mut full = Full { name, room, world, talk, told: Instant::now(), began: Instant::now(), said: 0, over: HashMap::new() };
    full.talk_for("before", 20, None);
    slow(name).store(true, Order::Relaxed);
    full.talk_for("slow", slow_s, None);
    cut(name, true);
    slow(name).store(false, Order::Relaxed);
    if quiet_cut {
        full.talk_for("cut-first-40s", 40, None);
        full.blocks((cut_s - 40) * 1_000, false);
    } else {
        full.talk_for("cut", cut_s, closes.then_some(30));
    }
    cut(name, false);
    println!("PHASE {name} back t={}s", full.began.elapsed().as_secs());
    full.talk_for("back-0", 30, None);
    full.blocks(120_000, false);
    full.talk_for("back-3min", 30, None);
}

#[test]
fn gone_drop_room() {
    run("gone-room", false, false, false);
}

#[test]
fn gone_drop_talk() {
    run("gone-talk", true, false, false);
}

#[test]
fn gone_drop_talk_that_closes() {
    run("gone-shut", true, true, false);
}

#[test]
fn gone_drop_talk_then_quiet() {
    run("gone-hush", true, false, true);
}

#[test]
fn gone_drop_one_reader() {
    run("gone-nova", true, false, false);
}
