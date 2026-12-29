//! The frames on the wire, lite's own (`io/lamps_io.py`), so that the two can exchange texts: JSON
//! over UDP, each message said a few times, a receipt from each lamp it is meant for, repeats
//! dropped by the sender's boot id and the message's id.
//!
//! Nothing is signed: whoever is on the network can send, under any name. So all of it is a
//! stranger's: one line, cut short, its size and its rate bounded. Every number here is plumbing.
use pai_msgs::{is_lamp_name, lamps_line};
use serde_json::{Map, Value, json};
use std::{
    collections::{HashSet, VecDeque},
    net::{IpAddr, SocketAddr},
    time::{Duration, Instant},
};

pub const PORT: u16 = 7756;
pub const ROUNDS: u32 = 5;
pub const ROUND: Duration = Duration::from_millis(250);
/// Characters of a text.
pub const MOST_CHARS: usize = 400;
/// Bytes of `data`, as JSON.
pub const MOST_DATA: usize = 1000;
pub const MOST_NAME: usize = 40;
pub const MOST_ID: usize = 40;
/// A datagram longer than this is not a lamp's: a text of 400 characters, all escaped, and its data.
pub const MOST_BYTES: usize = 4096;
const MOST_KNOWN: usize = 50;
const MOST_HAD: usize = 512;
const MOST_SENDING: usize = 8;
const WINDOW: Duration = Duration::from_secs(60);
/// New messages taken in within a minute: from one address, and from all.
const MOST_FROM_ONE: usize = 30;
const MOST_FROM_ALL: usize = 90;
/// A lamp says it is here this often, and is forgotten after [`STAYS`] of hearing nothing from it.
pub const HELLO: Duration = Duration::from_secs(30);
pub const STAYS: Duration = Duration::from_secs(90);
const MOST_HOP: u64 = 10_000;

/// A message to send. `data` is for the lamps' own code, never for a model.
#[derive(Clone, Debug, PartialEq)]
pub struct Outgoing {
    /// Never made twice: the caller's ask id.
    pub id: String,
    /// The one lamp meant; empty: all.
    pub to: String,
    pub text: String,
    pub data: Option<Value>,
}

/// A message heard, once.
#[derive(Clone, Debug, PartialEq)]
pub struct Incoming {
    /// The sender's boot id and message id: one message has one.
    pub id: String,
    pub from: String,
    pub addr: SocketAddr,
    pub to: String,
    /// Meant for this lamp, by name or as one of all.
    pub mine: bool,
    pub text: String,
    pub data: Option<Value>,
    /// The sender's wall clock when it said this, in seconds since 1970.
    pub sent_at: Option<f64>,
    /// Messages between lamps since a person last spoke, this one counted: a fact for the model.
    pub in_a_row: u64,
}

/// How a send ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Delivered {
    pub id: String,
    /// The lamps that said they have it, by name.
    pub to: Vec<String>,
    /// Every lamp heard of lately.
    pub others: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Datagram {
    pub to: SocketAddr,
    pub bytes: Vec<u8>,
}

/// Why a message was not sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Empty,
    DataTooLong,
    Busy,
}

impl Refused {
    pub fn code(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::DataTooLong => "too_long",
            Self::Busy => "busy",
        }
    }
}

/// A lamp's name as it is said on: letters, digits, `_`, `.` and `-`.
fn name_of(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .take(MOST_NAME)
        .collect()
}

/// `lamp-1a2b`, "Lamp 1A2B", `1a2b` and `lamp-1a2b.local` are one lamp.
pub fn same_lamp(a: &str, b: &str) -> bool {
    let bare = |n: &str| {
        let n = n.trim().to_lowercase();
        let n = n.strip_suffix(".local").unwrap_or(&n);
        let n: String = n.chars().filter(|c| c.is_alphanumeric()).collect();
        match n.strip_prefix("lamp") {
            Some(rest) if !rest.is_empty() => rest.to_owned(),
            _ => n,
        }
    };
    let a = bare(a);
    !a.is_empty() && a == bare(b)
}

struct Lamp {
    addr: SocketAddr,
    name: String,
    /// Another for each start of that lamp's program.
    boot: String,
    heard: Instant,
}

struct Sending {
    message: Outgoing,
    /// What it goes under on the network, short and never used twice; `message.id` stays the
    /// caller's whole.
    wire: String,
    hop: u64,
    rounds: u32,
    next: Instant,
    has: Vec<(SocketAddr, String)>,
}

pub struct Link {
    name: String,
    /// Tells its own broadcasts, which come back, from those of others.
    boot: String,
    /// Where a message for all goes: the broadcast addresses, or the virtual lamps'.
    to: Vec<SocketAddr>,
    known: Vec<Lamp>,
    had: HashSet<String>,
    had_order: VecDeque<String>,
    taken: VecDeque<(Instant, IpAddr, bool)>,
    /// When each new name of the last minute was taken.
    named: VecDeque<(Instant, IpAddr)>,
    sending: Vec<Sending>,
    in_a_row: u64,
    /// Messages taken to send: the last one's wire id.
    wired: u64,
    /// When [`Link::hello`] next says this lamp is here; none before the first.
    said_hello: Option<Instant>,
    /// Nobody here reads what other lamps say.
    unread: bool,
}

impl Link {
    pub fn new(name: &str, boot: &str, to: Vec<SocketAddr>) -> Self {
        Self {
            name: name_of(name),
            boot: boot.to_owned(),
            to,
            known: Vec::new(),
            had: HashSet::new(),
            had_order: VecDeque::new(),
            taken: VecDeque::new(),
            named: VecDeque::new(),
            sending: Vec::new(),
            in_a_row: 0,
            wired: 0,
            said_hello: None,
            unread: false,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether anybody here reads the texts heard. While nobody does, none is taken and none receipted: its sender is not told
    /// that this lamp got it.
    pub fn set_read(&mut self, read: bool) {
        self.unread = !read;
    }

    /// The broadcast addresses as they are now: the network can change under a running lamp.
    pub fn set_to(&mut self, to: Vec<SocketAddr>) {
        self.to = to;
    }

    /// The names of the lamps heard of.
    pub fn others(&self) -> Vec<String> {
        let mut names: Vec<String> = self.known.iter().map(|l| l.name.clone()).collect();
        names.sort();
        names.dedup();
        names
    }

    /// "I am here", its boot and name and nothing else: at the first call, then every [`HELLO`].
    pub fn hello(&mut self, now: Instant) -> Vec<Datagram> {
        if self
            .said_hello
            .is_some_and(|at| now.saturating_duration_since(at) < HELLO)
        {
            return Vec::new();
        }
        self.said_hello = Some(now);
        self.to_all(&self.hello_frame())
    }

    /// "I am leaving", said once on the way out: to all, and to each lamp heard of.
    pub fn bye(&self) -> Vec<Datagram> {
        let bytes = json!({"boot": self.boot, "name": self.name, "bye": true})
            .to_string()
            .into_bytes();
        self.to_all(&bytes)
    }

    fn hello_frame(&self) -> Vec<u8> {
        json!({"boot": self.boot, "name": self.name})
            .to_string()
            .into_bytes()
    }

    fn to_all(&self, bytes: &[u8]) -> Vec<Datagram> {
        let mut to = self.to.clone();
        for lamp in &self.known {
            if !to.contains(&lamp.addr) {
                to.push(lamp.addr);
            }
        }
        to.into_iter()
            .map(|to| Datagram {
                to,
                bytes: bytes.to_vec(),
            })
            .collect()
    }

    /// Drops the lamps not heard from for [`STAYS`].
    pub fn forget(&mut self, now: Instant) {
        self.known
            .retain(|l| now.saturating_duration_since(l.heard) < STAYS);
    }

    /// A person spoke to this lamp: what it sends now is not an answer to a lamp.
    pub fn person_spoke(&mut self) {
        self.in_a_row = 0;
    }

    /// Takes a message to send; [`Link::tick`] says it, and how it ended.
    pub fn send(&mut self, mut message: Outgoing, now: Instant) -> Result<(), Refused> {
        message.to = lamps_line(&message.to, MOST_NAME);
        message.text = lamps_line(&message.text, MOST_CHARS);
        // Only a frame for the lamps' own code goes without a text: lite drops such a one unread.
        if message.id.is_empty() || message.text.is_empty() && message.data.is_none() {
            return Err(Refused::Empty);
        }
        if message
            .data
            .as_ref()
            .is_some_and(|d| !d.is_object() || d.to_string().len() > MOST_DATA)
        {
            return Err(Refused::DataTooLong);
        }
        if self.sending.len() >= MOST_SENDING {
            return Err(Refused::Busy);
        }
        let hop = self.in_a_row;
        if message.data.is_none() {
            self.in_a_row = (self.in_a_row + 1).min(MOST_HOP);
        }
        self.wired += 1;
        self.sending.push(Sending {
            message,
            wire: self.wired.to_string(),
            hop,
            rounds: 0,
            next: now,
            has: Vec::new(),
        });
        Ok(())
    }

    /// A person said stop: no text is said again, and one not yet said never is. Each ends at the
    /// next [`Link::tick`] with who has it so far.
    pub fn cut(&mut self, now: Instant) {
        for sending in &mut self.sending {
            if sending.message.data.is_none() {
                sending.rounds = ROUNDS;
                sending.next = now;
            }
        }
    }

    /// When [`Link::tick`] next has something to do.
    pub fn next_tick(&self) -> Option<Instant> {
        self.sending.iter().map(|s| s.next).min()
    }

    /// The datagrams due by `now`, and the sends that have ended. `wall`: seconds since 1970.
    pub fn tick(&mut self, now: Instant, wall: f64) -> (Vec<Datagram>, Vec<Delivered>) {
        let mut out = Vec::new();
        let mut ended = Vec::new();
        let mut index = 0;
        while index < self.sending.len() {
            if self.sending[index].next > now {
                index += 1;
                continue;
            }
            if self.sending[index].rounds == ROUNDS {
                let sending = self.sending.remove(index);
                self.forget(now);
                let mut to: Vec<String> = sending.has.into_iter().map(|(_, n)| n).collect();
                to.sort();
                to.dedup();
                ended.push(Delivered {
                    id: sending.message.id,
                    to,
                    others: self.others(),
                });
                continue;
            }
            let sending = &mut self.sending[index];
            sending.rounds += 1;
            sending.next = now + ROUND;
            let mut frame = Map::new();
            frame.insert("boot".into(), json!(self.boot));
            frame.insert("name".into(), json!(self.name));
            frame.insert("at".into(), json!(wall));
            frame.insert("id".into(), json!(sending.wire));
            frame.insert("to".into(), json!(sending.message.to));
            if !sending.message.text.is_empty() {
                frame.insert("text".into(), json!(sending.message.text));
            }
            frame.insert("hop".into(), json!(sending.hop));
            if let Some(data) = &sending.message.data {
                frame.insert("data".into(), data.clone());
            }
            let bytes = Value::Object(frame).to_string().into_bytes();
            let mut to = self.to.clone();
            let meant = &sending.message.to;
            for lamp in &self.known {
                if !to.contains(&lamp.addr)
                    && !sending.has.iter().any(|(a, _)| *a == lamp.addr)
                    && (meant.is_empty() || same_lamp(meant, &lamp.name))
                {
                    to.push(lamp.addr);
                }
            }
            out.extend(to.into_iter().map(|to| Datagram {
                to,
                bytes: bytes.clone(),
            }));
            index += 1;
        }
        (out, ended)
    }

    /// One datagram from a lamp on this network (the caller checks that): what was heard, if it is
    /// new, and what to send back: the receipt, or a hello to a lamp met for the first time.
    pub fn receive(
        &mut self,
        bytes: &[u8],
        from: SocketAddr,
        now: Instant,
        wall: f64,
    ) -> (Option<Incoming>, Option<Datagram>) {
        let nothing = (None, None);
        if bytes.len() > MOST_BYTES {
            return nothing;
        }
        let Ok(Value::Object(frame)) = serde_json::from_slice::<Value>(bytes) else {
            return nothing;
        };
        let word = |key: &str| frame.get(key).and_then(Value::as_str);
        let Some(boot) = word("boot").map(|b| lamps_line(b, MOST_ID)) else {
            return nothing;
        };
        if boot == self.boot {
            return nothing;
        }
        let Some(name) = word("name") else {
            return nothing;
        };
        // A name the bus would refuse is nobody: nothing of it is taken or answered.
        if !is_lamp_name(name) {
            return nothing;
        }
        let name = name.to_owned();
        if let Some(got) = word("got") {
            // Only a receipt for something of ours, still being said, says anything.
            let mut ours = false;
            for sending in &mut self.sending {
                if sending.wire == got && sending.has.len() < MOST_KNOWN {
                    ours = true;
                    if !sending.has.iter().any(|(a, _)| *a == from) {
                        sending.has.push((from, name.clone()));
                    }
                }
            }
            if ours {
                self.know(from, name, &boot, now);
            }
            return nothing;
        }
        let Some(mid) = word("id").map(|i| lamps_line(i, MOST_ID)) else {
            // No message and no receipt: a lamp saying it is here, or leaving.
            if boot.is_empty() || frame.contains_key("text") || frame.contains_key("data") {
                return nothing;
            }
            if frame.get("bye").and_then(Value::as_bool) == Some(true) {
                self.known.retain(|l| l.addr != from || l.boot != boot);
                return nothing;
            }
            // Answered once, so that the two find each other at once; the answer's answer is
            // from a lamp already known, so it ends there.
            let answer = self.know(from, name, &boot, now).then(|| Datagram {
                to: from,
                bytes: self.hello_frame(),
            });
            return (None, answer);
        };
        let text = lamps_line(word("text").unwrap_or_default(), MOST_CHARS);
        if mid.is_empty() || boot.is_empty() {
            return nothing;
        }
        let data = match frame.get("data") {
            None | Some(Value::Null) => None,
            Some(d) if d.is_object() && d.to_string().len() <= MOST_DATA => Some(d.clone()),
            Some(_) => return nothing,
        };
        if text.is_empty() && data.is_none() {
            return nothing;
        }
        let to = lamps_line(word("to").unwrap_or_default(), MOST_NAME);
        let mine = to.is_empty() || same_lamp(&to, &self.name);
        if self.unread && data.is_none() {
            self.know(from, name, &boot, now);
            return nothing;
        }
        let id = format!("{boot}.{mid}");
        let mut heard = None;
        if !self.had.contains(&id) {
            if !self.room(from.ip(), data.is_some(), now) {
                return nothing; // and no receipt: it was not taken in
            }
            self.had.insert(id.clone());
            self.had_order.push_back(id.clone());
            while self.had_order.len() > MOST_HAD {
                if let Some(old) = self.had_order.pop_front() {
                    self.had.remove(&old);
                }
            }
            if mine && data.is_none() {
                let hop = frame.get("hop").and_then(Value::as_u64).unwrap_or(0);
                self.in_a_row = hop.min(MOST_HOP) + 1;
            }
            heard = Some(Incoming {
                id,
                from: name.clone(),
                addr: from,
                to,
                mine,
                text,
                data,
                sent_at: frame
                    .get("at")
                    .and_then(Value::as_f64)
                    .filter(|at| (at - wall).abs() < 86_400.0),
                in_a_row: self.in_a_row,
            });
        }
        self.know(from, name, &boot, now);
        let receipt = mine.then(|| Datagram {
            to: from,
            bytes: json!({"boot": self.boot, "name": self.name, "at": wall, "got": mid})
                .to_string()
                .into_bytes(),
        });
        (heard, receipt)
    }

    /// Whether a new message from `from` is within the limits, and counts it. Texts and data are
    /// counted apart, so a chatty lamp can't keep a stop of a dance from being heard.
    fn room(&mut self, from: IpAddr, data: bool, now: Instant) -> bool {
        while self
            .taken
            .front()
            .is_some_and(|(at, _, _)| now.saturating_duration_since(*at) >= WINDOW)
        {
            self.taken.pop_front();
        }
        let kind = || self.taken.iter().filter(|(_, _, d)| *d == data);
        if kind().count() >= MOST_FROM_ALL
            || kind().filter(|(_, a, _)| *a == from).count() >= MOST_FROM_ONE
        {
            return false;
        }
        self.taken.push_back((now, from, data));
        true
    }

    /// Whether this is a lamp not known until now, or one that has started again.
    ///
    /// A lamp already known always passes. A **new name** (a lamp not known, or a known one under another) is taken at most
    /// [`MOST_FROM_ALL`] a minute, [`MOST_FROM_ONE`] of them from one address, so that what is told of who is here changes no more often; and a full table takes nobody
    /// new until one of it is forgotten, so that no flood of names pushes a neighbour out.
    fn know(&mut self, addr: SocketAddr, name: String, boot: &str, now: Instant) -> bool {
        while (self.named.front())
            .is_some_and(|(at, _)| now.saturating_duration_since(*at) >= WINDOW)
        {
            self.named.pop_front();
        }
        let ip = addr.ip();
        let room = self.named.len() < MOST_FROM_ALL
            && self.named.iter().filter(|(_, from)| *from == ip).count() < MOST_FROM_ONE;
        // One place for each address, so that one computer cannot fill the table from its ports. A lamp sends from one port;
        // on loopback, where only the ones named in `LAMPS_TO` are heard, the tests' lamps share the address.
        let same = |l: &Lamp| l.addr == addr || (!ip.is_loopback() && l.addr.ip() == ip);
        if let Some(lamp) = self.known.iter_mut().find(|l| same(l)) {
            lamp.addr = addr;
            let again = lamp.boot != boot;
            if lamp.name != name && room {
                lamp.name = name;
                self.named.push_back((now, ip));
            }
            lamp.heard = now;
            boot.clone_into(&mut lamp.boot);
            return again;
        }
        if !room || self.known.len() >= MOST_KNOWN {
            return false;
        }
        self.named.push_back((now, ip));
        self.known.push(Lamp {
            addr,
            name,
            boot: boot.to_owned(),
            heard: now,
        });
        true
    }
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
