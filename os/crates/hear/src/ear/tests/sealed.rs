//! A rig, not for the product (29 Dec): the real ear over an encrypted connection to a made-up speech to text, and packets dropped without an answer.
//! Linux, in a network of its own, with nft and the right to use it (a container with NET_ADMIN and no network, `ip link set lo up` first):
//! `READER=room OLD=lost CUT_S=600 AFTER_S=1020 cargo test -p pai-hear --lib sealed_case -- --nocapture`. What can be set stands at `sealed_case`.
//! At its end "UNREAD since it came back" lists the lines nobody read. Look for "senses shut" beside each: on a busy machine the rig's own gate comes late.
//! The certificates are made up and end on 28 January 2027.
use super::*;
use pai_ipc::near::{Near, Service as Of};
use pai_msgs::RelayNear;
use serde_json::Value;
use std::{
    collections::HashMap,
    net::SocketAddr,
    process::Command,
    sync::{
        OnceLock,
        atomic::{AtomicU32, AtomicU64, Ordering as Order},
    },
};
use tokio::{io::AsyncRead, io::AsyncWrite, net::TcpStream};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        crypto::ring::default_provider,
        pki_types::{CertificateDer, PrivatePkcs8KeyDer},
    },
};

/// The relay's port and the nearer server's, and how often each was opened live and asked for a whole line.
#[derive(Default)]
struct Wires {
    ports: [u16; 2],
    lives: [AtomicU32; 2],
    reads: [AtomicU32; 2],
}
static WIRES: OnceLock<Arc<Wires>> = OnceLock::new();
static NEAR: OnceLock<Near> = OnceLock::new();
/// It accepts, and says nothing.
static MUTE: AtomicBool = AtomicBool::new(false);
static UP: AtomicBool = AtomicBool::new(true);
static BEAT: AtomicU64 = AtomicU64::new(0);

fn set(var: &str, or: &str) -> String {
    std::env::var(var).unwrap_or_else(|_| or.to_owned())
}
fn secs(var: &str, or: u64) -> u64 {
    set(var, &or.to_string()).parse().unwrap()
}

/// As the lamp's own: one worker for all of the network.
pub(super) fn handle(name: &str, runtime: &tokio::runtime::Runtime) -> Handle {
    if !name.starts_with("sealed") {
        return runtime.handle().clone();
    }
    let one = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .thread_name("speech-to-text")
        .enable_all()
        .build()
        .unwrap();
    let handle = one.handle().clone();
    std::mem::forget(one);
    handle
}

async fn front(listener: TcpListener, tls: TlsAcceptor, live: SocketAddr, wires: Arc<Wires>, at: usize) {
    while let Ok((tcp, _)) = listener.accept().await {
        let (tls, wires) = (tls.clone(), wires.clone());
        tokio::spawn(async move {
            if MUTE.load(Order::Relaxed) {
                let _held = tcp;
                return std::future::pending().await;
            }
            let Ok(mut socket) = tls.accept(tcp).await else { return };
            let mut first = [0; 4];
            if socket.read_exact(&mut first).await.is_err() {
                return;
            }
            if &first == b"GET " {
                wires.lives[at].fetch_add(1, Order::Relaxed);
                let Ok(mut far) = TcpStream::connect(live).await else { return };
                if far.write_all(&first).await.is_ok() {
                    let _ = tokio::io::copy_bidirectional(&mut socket, &mut far).await;
                }
            } else {
                wholes(socket, first.to_vec(), &wires.reads[at]).await;
            }
        });
    }
}

/// Whole lines, one after the other on a connection that stays open, as a real server keeps it.
async fn wholes(mut socket: impl AsyncRead + AsyncWrite + Unpin, mut got: Vec<u8>, count: &AtomicU32) {
    let mut piece = [0; 8_192];
    loop {
        let whole = loop {
            let head = got.windows(4).position(|four| four == b"\r\n\r\n");
            let whole = head.map(|head| {
                let text = String::from_utf8_lossy(&got[..head]).to_lowercase();
                let length = text.split("content-length: ").nth(1).expect("a length");
                head + 4 + length.lines().next().unwrap().trim().parse::<usize>().unwrap()
            });
            if let Some(whole) = whole.filter(|whole| got.len() >= *whole) {
                break whole;
            }
            match socket.read(&mut piece).await {
                Ok(read @ 1..) => got.extend_from_slice(&piece[..read]),
                _ => return,
            }
        };
        got.drain(..whole);
        count.fetch_add(1, Order::Relaxed);
        let body = r#"{"results":{"channels":[{"alternatives":[{"transcript":"better words","words":[{"word":"better words","confidence":0.5}]}]}]}}"#;
        let answer = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}", body.len());
        if socket.write_all(answer.as_bytes()).await.is_err() {
            return;
        }
    }
}

/// The services as the lamp has them set, at the made-up relay, and at a nearer server where one is named.
pub(super) fn services(name: &str, runtime: &tokio::runtime::Runtime, live: SocketAddr, mut were: Services) -> Services {
    if !name.starts_with("sealed") {
        return were;
    }
    let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(include_bytes!("sealed/leaf.der").to_vec())],
            PrivatePkcs8KeyDer::from(include_bytes!("sealed/key.der").to_vec()).into(),
        )
        .unwrap();
    let tls = TlsAcceptor::from(Arc::new(config));
    let listeners = [0, 1].map(|_| runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap());
    let ports = [0, 1].map(|at: usize| listeners[at].local_addr().unwrap().port());
    let wires = Arc::new(Wires { ports, ..Default::default() });
    for (at, listener) in listeners.into_iter().enumerate() {
        runtime.spawn(front(listener, tls.clone(), live, wires.clone(), at));
    }
    assert!(WIRES.set(wires).is_ok());
    known(true);
    let near = Near::default();
    if set("NEAR", "none") != "none" {
        let (near, base) = (near.clone(), format!("https://near.test:{}", ports[1]));
        let says = move |read_us| {
            near.told(Of::Listening, &RelayNear { read_us, listening: Some(base.clone()), ..Default::default() });
        };
        says(1);
        // As pai-cloud: said again every 10 s; the relay is asked every minute, and names it whenever it can be reached.
        thread::spawn(move || {
            let mut read_us = 1;
            for n in 1_u64.. {
                thread::sleep(Duration::from_secs(10));
                if n % 6 == 0 && UP.load(Order::Relaxed) {
                    read_us = monotonic_us();
                }
                says(read_us);
            }
        });
    }
    let _ = NEAR.set(near.clone());
    let base = format!("stt.test:{}", ports[0]);
    let at = |service: &Service, scheme: &str, path: &'static str| Service {
        address: format!("{scheme}://{base}/{path}"),
        path,
        near: near.clone(),
        ..service.clone()
    };
    let whole = at(&were.whole, "https", "listen");
    let talk = at(&were.live, "wss", "called");
    were.live = at(&were.live, "wss", "listen");
    were.whole = whole;
    let nova = set("READER", "room") == "nova";
    were.talk = (!nova).then_some(talk);
    if nova {
        were.by = HeardBy::Nova;
    }
    were
}

fn known(on: bool) {
    let names = if on { " stt.test near.test" } else { "" };
    std::fs::write("/etc/hosts", format!("127.0.0.1 localhost{names}\n")).unwrap();
    std::fs::write("/etc/resolv.conf", "nameserver 127.0.0.2\n").unwrap();
}

fn nft(line: &str) {
    let status = Command::new("nft").arg(line).status().unwrap();
    assert!(status.success(), "nft {line}");
}

/// Drops every packet of these ports, and of these connections alone, by the client's port; nobody is told.
fn cut(ports: &[u16], connections: &[(u16, u16)], names: bool) {
    let _ = Command::new("nft").arg("delete table inet cut").output();
    known(!names);
    nft("add table inet cut");
    nft("add chain inet cut i { type filter hook input priority 0; }");
    if names {
        nft("add rule inet cut i udp dport 53 drop");
    }
    for port in ports {
        nft(&format!("add rule inet cut i tcp dport {port} drop"));
        nft(&format!("add rule inet cut i tcp sport {port} drop"));
    }
    for (ours, port) in connections {
        nft(&format!("add rule inet cut i tcp sport {ours} tcp dport {port} drop"));
        nft(&format!("add rule inet cut i tcp sport {port} tcp dport {ours} drop"));
    }
}

/// The client's side of every connection to these ports.
fn open_now(ports: &[u16]) -> Vec<(u16, u16)> {
    let port = |word: &str| u16::from_str_radix(word.split(':').nth(1).unwrap(), 16).unwrap();
    let table = std::fs::read_to_string("/proc/net/tcp").unwrap();
    let each = table.lines().skip(1).map(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        (port(words[1]), port(words[2]))
    });
    each.filter(|(_, to)| ports.contains(to)).collect()
}

#[derive(Default)]
struct Line {
    said_s: f64,
    began: Option<String>,
    /// Whether it had words, and how long after it was said.
    over: Option<(bool, f64)>,
    again: Option<(String, f64)>,
}

struct Full {
    room: Room,
    world: Publisher,
    talk: bool,
    calls: bool,
    told: Instant,
    start: Instant,
    known: HashMap<String, usize>,
    said: Vec<Line>,
}

impl Full {
    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    fn began(&mut self, id: &str) {
        if !self.known.contains_key(id) && let Some(at) = self.said.len().checked_sub(1) {
            self.known.insert(id.to_owned(), at);
            self.said[at].began.get_or_insert(id.to_owned());
        }
    }

    fn take(&mut self) {
        while let Some(message) = self.room.turns.recv(Duration::ZERO).unwrap() {
            let turn: Value = message.parse().unwrap();
            if turn["state"] == "speaking" && let Some(id) = turn["line"].as_str() {
                self.began(id);
            }
        }
        while let Some(message) = self.room.lines.recv(Duration::ZERO).unwrap() {
            let line: Value = message.parse().unwrap();
            let Some(id) = line["line"].as_str().map(str::to_owned) else { continue };
            self.began(&id);
            let (now, Some(at)) = (self.now(), self.known.get(&id).copied()) else { continue };
            if line["final"] != true {
                continue;
            }
            let after = now - self.said[at].said_s;
            if self.said[at].over.is_none() {
                self.said[at].over = Some((line["words"].is_string(), after));
                if self.calls {
                    self.room.called(&id);
                }
            }
            if self.calls && matches!(line["again"].as_str(), Some("better" | "none" | "not_read")) {
                // As the mind does: it has them.
                let had: CallVerdict = serde_json::from_value(serde_json::json!({
                    "line": id, "called": {"open": true, "why": "name"}, "waited_ms": 1, "at_us": 1,
                    "settled": true, "again": "had",
                }))
                .unwrap();
                had.check().unwrap();
                self.room.verdicts.publish_json(monotonic_us(), &had).unwrap();
            }
            if let Some(again) = line["again"].as_str() {
                self.said[at].again = Some((again.to_owned(), after));
            }
        }
    }

    fn blocks(&mut self, ms: u64, loud: bool) {
        for _ in 0..ms / 20 {
            let next = Instant::now() + Duration::from_millis(20);
            let from = Instant::now();
            self.room.hears(20, loud);
            let waited = from.elapsed().as_millis();
            if waited > 200 {
                println!("STALL t={:.1}s: the ear took no sound for {waited} ms more than its queue holds", self.now());
            }
            BEAT.store(self.start.elapsed().as_secs(), Order::Relaxed);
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

    fn talk_for(&mut self, phase: &str, secs: u64) {
        let (from, start) = (self.said.len(), Instant::now());
        while start.elapsed() < Duration::from_secs(secs) {
            self.said.push(Line { said_s: self.now(), ..Default::default() });
            self.blocks(1_000, true);
            self.blocks(3_000, false);
        }
        self.tell(phase, from, self.said.len());
    }

    fn tell(&self, phase: &str, from: usize, to: usize) {
        let of = &self.said[from..to];
        let worded = of.iter().filter(|line| line.over.is_some_and(|over| over.0));
        let mut late: Vec<f64> = worded.clone().map(|line| line.over.unwrap().1).collect();
        late.sort_by(f64::total_cmp);
        let mut again: HashMap<&str, u32> = HashMap::new();
        for (how, _) in of.iter().filter_map(|line| line.again.as_ref()) {
            *again.entry(how).or_default() += 1;
        }
        let wires = WIRES.get().unwrap();
        let count = |of: &[AtomicU32; 2]| [of[0].load(Order::Relaxed), of[1].load(Order::Relaxed)];
        println!(
            "RESULT {phase} t={:.0}s: said {} began {} over {} READ {} (middle {:.1} s, slowest {:.1} s) again {again:?} | so far live {:?} whole {:?} (relay, nearer)",
            self.now(), of.len(), of.iter().filter(|line| line.began.is_some()).count(),
            of.iter().filter(|line| line.over.is_some()).count(), late.len(),
            late.get(late.len() / 2).unwrap_or(&0.0), late.last().unwrap_or(&0.0), count(&wires.lives), count(&wires.reads),
        );
    }
}

/// READER room, talk, nova; CALLED 1: each line is called; CUT_S; AFTER_S; OLD kept, or lost: what was open at the cut stays
/// dead, as behind a router that began anew; NEAR none, back, gone.
#[test]
fn sealed_case() {
    let (reader, near, lost) = (set("READER", "room"), set("NEAR", "none"), set("OLD", "kept") == "lost");
    let mut room = Room::new("sealed");
    let ports = WIRES.get().unwrap().ports;
    let bus = Bus::new(&room.root).unwrap();
    let world = bus.publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world").unwrap();
    room.senses(true);
    let start = Instant::now();
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(10));
            if start.elapsed().as_secs() > BEAT.load(Order::Relaxed) + 10 {
                println!("STANDS: the ear took no sound for 10 s, at t={}s", start.elapsed().as_secs());
            }
        }
    });
    let mut full = Full {
        room, world, talk: reader != "room", calls: set("CALLED", "0") == "1", told: start, start,
        known: HashMap::new(), said: Vec::new(),
    };
    full.talk_for("before", 24);
    println!("PHASE cut t={:.0}s, open at the cut: {}", full.now(), open_now(&ports).len());
    UP.store(false, Order::Relaxed);
    let at_once = open_now(&ports);
    let mute = set("CUT", "drop") == "mute";
    if mute {
        MUTE.store(true, Order::Relaxed);
        cut(&[], &at_once, false);
    } else {
        cut(&ports, &[], true);
    }
    full.talk_for("cut", secs("CUT_S", 60));
    let gone: &[u16] = if near == "gone" { &ports[1..] } else { &[] };
    let old = if lost { at_once } else { Vec::new() };
    cut(gone, &old, false);
    MUTE.store(false, Order::Relaxed);
    UP.store(true, Order::Relaxed);
    println!("PHASE back t={:.0}s, {} old connections stay dead", full.now(), old.len());
    let back = full.said.len();
    for minute in 1..=secs("AFTER_S", 300) / 60 {
        full.talk_for(&format!("back, minute {minute}"), 60);
    }
    full.blocks(12_000, false);
    let all = full.said.len();
    full.tell("ALL BEFORE AND IN THE CUT", 0, back);
    full.tell("ALL SINCE IT CAME BACK", back, all);
    let from = full.said[back].said_s;
    let unread: Vec<String> = full.said[back..].iter().filter(|line| !line.over.is_some_and(|over| over.0))
        .map(|line| format!("{:.0} s{}{}", line.said_s - from, if line.began.is_some() { "" } else { " (never began)" }, if line.over.is_some() { "" } else { " (never over)" })).collect();
    println!("UNREAD since it came back: {unread:?}");
    println!("DONE");
    std::process::exit(0);
}
