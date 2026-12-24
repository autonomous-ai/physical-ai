//! The frames on the wire, lite's own (`io/lamps_io.py`), so that the two can exchange texts: JSON
//! over UDP, each message said a few times, a receipt from each lamp it is meant for, repeats
//! dropped by the sender's boot id and the message's id.
//!
//! Nothing is signed: whoever is on the network can send, under any name. So all of it is a
//! stranger's: one line, cut short, its size and its rate bounded. Every number here is plumbing.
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
const GONE: Duration = Duration::from_secs(3600);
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

/// One line, control and format characters removed, at most `most` characters.
pub fn line(text: &str, most: usize) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
    };
    let plain: String = text
        .chars()
        .map(|c| if hidden(c) { ' ' } else { c })
        .collect();
    let joined = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    joined.chars().take(most).collect()
}

/// A lamp's name as it is said on: letters, digits, `_`, `.` and `-`.
fn name_of(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))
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
    heard: Instant,
}

struct Sending {
    message: Outgoing,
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
    sending: Vec<Sending>,
    in_a_row: u64,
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
            sending: Vec::new(),
            in_a_row: 0,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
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

    /// A person spoke to this lamp: what it sends now is not an answer to a lamp.
    pub fn person_spoke(&mut self) {
        self.in_a_row = 0;
    }

    /// Takes a message to send; [`Link::tick`] says it, and how it ended.
    pub fn send(&mut self, mut message: Outgoing, now: Instant) -> Result<(), Refused> {
        message.id = line(&message.id, MOST_ID);
        message.to = line(&message.to, MOST_NAME);
        message.text = line(&message.text, MOST_CHARS);
        if message.id.is_empty() || message.text.is_empty() {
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
        self.sending.push(Sending {
            message,
            hop,
            rounds: 0,
            next: now,
            has: Vec::new(),
        });
        Ok(())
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
                self.known
                    .retain(|l| now.saturating_duration_since(l.heard) <= GONE);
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
            frame.insert("id".into(), json!(sending.message.id));
            frame.insert("to".into(), json!(sending.message.to));
            frame.insert("text".into(), json!(sending.message.text));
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
    /// new, and the receipt to send back.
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
        let Some(boot) = word("boot").map(|b| line(b, MOST_ID)) else {
            return nothing;
        };
        if boot == self.boot {
            return nothing;
        }
        let Some(name) = word("name") else {
            return nothing;
        };
        let name = match name_of(name) {
            n if n.is_empty() => from.ip().to_string(),
            n => n,
        };
        if let Some(got) = word("got") {
            // Only a receipt for something of ours, still being said, says anything.
            let mut ours = false;
            for sending in &mut self.sending {
                if sending.message.id == got && sending.has.len() < MOST_KNOWN {
                    ours = true;
                    if !sending.has.iter().any(|(a, _)| *a == from) {
                        sending.has.push((from, name.clone()));
                    }
                }
            }
            if ours {
                self.know(from, name, now);
            }
            return nothing;
        }
        let Some(mid) = word("id").map(|i| line(i, MOST_ID)) else {
            return nothing;
        };
        let text = line(word("text").unwrap_or_default(), MOST_CHARS);
        if mid.is_empty() || boot.is_empty() || text.is_empty() {
            return nothing;
        }
        let data = match frame.get("data") {
            None | Some(Value::Null) => None,
            Some(d) if d.is_object() && d.to_string().len() <= MOST_DATA => Some(d.clone()),
            Some(_) => return nothing,
        };
        let to = line(word("to").unwrap_or_default(), MOST_NAME);
        let mine = to.is_empty() || same_lamp(&to, &self.name);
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
        self.know(from, name, now);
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

    fn know(&mut self, addr: SocketAddr, name: String, now: Instant) {
        if let Some(lamp) = self.known.iter_mut().find(|l| l.addr == addr) {
            lamp.name = name;
            lamp.heard = now;
            return;
        }
        if self.known.len() >= MOST_KNOWN
            && let Some(oldest) = (0..self.known.len()).min_by_key(|&i| self.known[i].heard)
        {
            self.known.swap_remove(oldest);
        }
        self.known.push(Lamp {
            addr,
            name,
            heard: now,
        });
    }
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
