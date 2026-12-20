//! Recall ahead of the turn (Brain v3, `docs/brain-v3.md`, the hippocampus:
//! "it recalls ahead of the turn").
//!
//! When a person's line opens, memory recalls for whoever is there at once,
//! and keeps the answer, so the mind reads it at the end of the line with no
//! search on the answer's path. The answer is a person's words, and no topic
//! carries those (`docs/brain-v3-contract.md`), so it stays in this process:
//! `memory/ahead` says only that it is ready, and `memory/recall` with
//! `{"ahead": true}` (the newest line) or `{"ahead": LINE}` gives what was
//! kept, privately, as any recall.
//!
//! - **A line opens** on `hearing/turn` (`speaking` with a line not seen
//!   before), once the voice says it; until then on `voice/activity`, the
//!   person's speech starting in a voice turn not seen before.
//! - **Who:** the known person the voice last remembered or recalled for,
//!   within [`NAMED_FOR_US`]: the voice names who speaks on each of those.
//!   Only while the world view counts one person in view and that person
//!   known (`world/state`'s `people_in_view` and `known_in_view` both 1); no
//!   world view, no recall. Their id never leaves this process; the topic says
//!   only `known`. No known person: nothing is recalled, as memory keeps
//!   nothing of a room's own.
//! - **Handed over only for that person:** `memory/recall` with `ahead` must
//!   name the person its turn is for (`"person"`), and gets what was kept only
//!   if it is the one it was recalled for; else `none`. So one known person's
//!   memory never goes into another's turn, whoever the voice named last. The
//!   eyes' own word on who is at the lamp (`eyes/who` `known`) is the better
//!   source for whom to recall, once pai-memory may ask it.
//! - **The recall** is memory's own `about_me` for that person (their summary
//!   and newest kept, preference and profile lines), one request on its own
//!   socket, served by the one loop that owns the store, in order with every
//!   other request.
//! - **Kept** until the next line opens or [`KEPT_FOR_US`] pass; a forget
//!   drops it at once.
use pai_bus::{Bus, Declaration, Kind, Publisher, Subscriber};
use pai_msgs::PersonActivity;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// The kept topic.
pub const TOPIC: &str = "memory/ahead";
pub const TYPE: &str = "pai_msgs/MemoryAhead";
/// `hearing/turn`, from the voice once it says it (the Brain v3 contract).
pub const HEARING_TURN: &str = "hearing/turn";
/// What one line's recall is kept for, at most.
pub const KEPT_FOR_US: u64 = 60_000_000;
/// The person the voice last named is taken as who speaks for this long.
pub const NAMED_FOR_US: u64 = 2 * 60_000_000;
/// The world view, read when a line opens.
pub const WORLD: &str = "world/state";
/// Said again this often when nothing changes.
pub const HEARTBEAT_US: u64 = 1_000_000;
/// How long memory's own socket is waited for: its server's patience.
const PATIENCE: Duration = Duration::from_secs(2);
/// The bus name the watcher reads and publishes under.
const NAME: &str = "memory";
/// Nothing waiting: rest this long before looking again.
const REST: Duration = Duration::from_millis(20);

/// Where a line's recall is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Recalling,
    Ready,
    /// No line kept, or its recall found nothing or failed.
    None,
}

/// `memory/ahead`: whether a line's recall is kept. No words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryAhead {
    pub line: Option<String>,
    /// Recalled for a person the eyes know (never who).
    pub known: bool,
    pub state: State,
    pub entries: u32,
    /// How long the recall took, once it is done.
    pub took_ms: Option<u32>,
    pub at_us: u64,
}

impl MemoryAhead {
    /// The newest replaces the last; said on change and each second.
    pub fn declaration() -> Declaration {
        Declaration::new(TYPE, 1, Kind::Latest).every(Duration::from_secs(1))
    }
}

/// What is kept, shared by the watcher and the `memory/recall` service.
#[derive(Debug, Default)]
pub struct Kept {
    line: Option<String>,
    who: Option<String>,
    /// The known person the voice last named, and when.
    named: Option<(String, u64)>,
    opened_us: u64,
    state: Option<State>,
    reply: Option<Value>,
    entries: u32,
    took_ms: Option<u32>,
}

pub type Shared = Arc<Mutex<Kept>>;

impl Kept {
    /// The voice asked about `person` at `now_us`: a person the eyes know is
    /// taken as who speaks.
    pub fn named(&mut self, person: &str, now_us: u64) {
        if pai_msgs::known::is_person_id(person) {
            self.named = Some((person.to_owned(), now_us));
        }
    }

    /// A line opened at `now_us`, with one known person alone in view or
    /// not: what was kept for the line before goes. Who it is recalled for,
    /// if anyone is known.
    pub fn open(&mut self, line: &str, known_alone: bool, now_us: u64) -> Option<String> {
        let named = self.named.take();
        let who = named
            .as_ref()
            .filter(|(_, at)| known_alone && now_us.saturating_sub(*at) < NAMED_FOR_US)
            .map(|(person, _)| person.clone());
        *self = Kept {
            line: Some(line.to_owned()),
            who: who.clone(),
            named,
            opened_us: now_us,
            state: Some(if who.is_some() {
                State::Recalling
            } else {
                State::None
            }),
            ..Kept::default()
        };
        who
    }

    /// The recall for `line` came back (`None`: it failed). One for a line
    /// that is no longer the newest is dropped.
    pub fn recalled(&mut self, line: &str, reply: Option<Value>, now_us: u64) {
        if self.line.as_deref() != Some(line) {
            return;
        }
        let ok = reply.as_ref().filter(|reply| reply["ok"] == true);
        // The summary, if there is one, and each line.
        let entries = ok.map_or(0, |reply| {
            reply["entries"].as_array().map_or(0, Vec::len)
                + usize::from(reply["summary"].is_object())
        });
        self.took_ms =
            Some(u32::try_from(now_us.saturating_sub(self.opened_us) / 1_000).unwrap_or(u32::MAX));
        self.entries = u32::try_from(entries).unwrap_or(u32::MAX);
        if entries > 0 {
            self.state = Some(State::Ready);
            self.reply = reply;
        } else {
            self.state = Some(State::None);
            self.reply = None;
        }
    }

    /// Past [`KEPT_FOR_US`], nothing is kept. True if that changed anything.
    pub fn expire(&mut self, now_us: u64) -> bool {
        if self.line.is_some() && now_us.saturating_sub(self.opened_us) >= KEPT_FOR_US {
            *self = Kept {
                named: self.named.take(),
                ..Kept::default()
            };
            return true;
        }
        false
    }

    /// A forget: what was recalled may hold what was just forgotten, and the
    /// person forgotten may be the one named.
    pub fn forget(&mut self) {
        *self = Kept::default();
    }

    /// The topic's message.
    pub fn said(&self, now_us: u64) -> MemoryAhead {
        MemoryAhead {
            line: self.line.clone(),
            known: self.who.is_some(),
            state: self.state.unwrap_or(State::None),
            entries: self.entries,
            took_ms: self.took_ms,
            at_us: now_us,
        }
    }

    /// The answer to a recall asked `{"ahead": true}` (the newest line) or
    /// `{"ahead": LINE}` for `person`, the one whose turn it is: what was
    /// kept, as memory's own answer, only if it was recalled for that very
    /// person; else a code.
    pub fn answer(&self, ahead: &Value, person: Option<&str>) -> Result<Value, String> {
        let asked = match ahead {
            Value::Bool(true) => None,
            Value::String(line) => Some(line.as_str()),
            _ => return Err("bad_ahead".to_owned()),
        };
        if asked.is_some() && asked != self.line.as_deref() {
            return Err("none".to_owned());
        }
        // Another person's turn, or nobody named: never someone else's memory.
        if person.is_none() || person != self.who.as_deref() {
            return Err("none".to_owned());
        }
        match (self.state, &self.reply) {
            (Some(State::Ready), Some(reply)) => {
                let mut reply = reply.clone();
                reply["ahead"] = json!(self.line);
                Ok(reply)
            }
            (Some(State::Recalling), _) => Err("not_ready".to_owned()),
            _ => Err("none".to_owned()),
        }
    }
}

/// Lines opening, from the voice's topics.
#[derive(Debug, Default)]
pub struct Lines {
    last: Option<String>,
}

impl Lines {
    /// The line `voice/activity` opens, if any: the person's speech starting
    /// in a voice turn not seen before.
    pub fn activity(&mut self, activity: &PersonActivity) -> Option<String> {
        if !activity.speaking {
            return None;
        }
        self.new_line(format!("voice-{}-{}", activity.session_id, activity.turn))
    }

    /// The line `hearing/turn` opens, if any: `speaking` on a line not seen
    /// before.
    pub fn hearing_turn(&mut self, turn: &Value) -> Option<String> {
        if turn["state"] != "speaking" {
            return None;
        }
        self.new_line(turn["line"].as_str()?.to_owned())
    }

    fn new_line(&mut self, line: String) -> Option<String> {
        if self.last.as_deref() == Some(line.as_str()) {
            return None;
        }
        self.last = Some(line.clone());
        Some(line)
    }
}

/// What memory knows of `who`, on its own socket: its `about_me`.
pub fn recall(socket: &Path, who: &str) -> io::Result<Value> {
    let ask = json!({"op": "about_me", "person": who});
    let stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut line = ask.to_string();
    line.push('\n');
    (&stream).write_all(line.as_bytes())?;
    let mut answer = String::new();
    BufReader::new(&stream).read_line(&mut answer)?;
    serde_json::from_str(&answer).map_err(io::Error::from)
}

/// Starts the watcher: it reads the voice's topics on the bus at `root`,
/// recalls on `socket` when a line opens, keeps the answer in `kept` and
/// says `memory/ahead`, until `stop`.
pub fn watch(
    root: &Path,
    socket: PathBuf,
    kept: Shared,
    stop: Arc<AtomicBool>,
    clock: fn() -> u64,
) -> io::Result<thread::JoinHandle<()>> {
    let bus = Bus::new(root)?;
    let world = bus.clone();
    let activity = bus.subscribe_typed(PersonActivity::TOPIC, NAME, PersonActivity::TYPE)?;
    let turn = bus.subscribe(HEARING_TURN, NAME)?;
    let out = bus.publisher_declared(TOPIC, &MemoryAhead::declaration(), NAME)?;
    thread::Builder::new()
        .name("memory-ahead".to_owned())
        .spawn(move || {
            let known_alone = || {
                world
                    .latest(WORLD)
                    .ok()
                    .flatten()
                    .filter(|message| !message.expired)
                    .and_then(|message| message.json().ok())
                    .is_some_and(|state| {
                        state["people_in_view"].as_u64() == Some(1)
                            && state["known_in_view"].as_u64() == Some(1)
                    })
            };
            run(
                Voice { activity, turn },
                out,
                &socket,
                &kept,
                &stop,
                clock,
                &known_alone,
            )
        })
}

/// The voice's two topics a line opens on.
struct Voice {
    activity: Subscriber,
    turn: Subscriber,
}

fn run(
    mut voice: Voice,
    mut out: Publisher,
    socket: &Path,
    kept: &Shared,
    stop: &AtomicBool,
    clock: fn() -> u64,
    known_alone: &dyn Fn() -> bool,
) {
    let mut lines = Lines::default();
    let mut said: Option<(MemoryAhead, u64)> = None;
    while !stop.load(Ordering::Relaxed) {
        let mut opened = None;
        let mut any = false;
        while let Ok(Some(message)) = voice.activity.recv(Duration::ZERO) {
            any = true;
            if let Ok(newest) = message.parse::<PersonActivity>()
                && let Some(line) = lines.activity(&newest)
            {
                opened = Some(line);
            }
        }
        while let Ok(Some(message)) = voice.turn.recv(Duration::ZERO) {
            any = true;
            if let Ok(newest) = message.json()
                && let Some(line) = lines.hearing_turn(&newest)
            {
                opened = Some(line);
            }
        }
        let now = clock();
        if let Some(line) = opened {
            let known = known_alone();
            let who = kept
                .lock()
                .ok()
                .and_then(|mut kept| kept.open(&line, known, now));
            say(&mut out, kept, &mut said, clock(), true);
            if let Some(who) = who {
                let reply = recall(socket, &who).ok();
                if let Ok(mut kept) = kept.lock() {
                    kept.recalled(&line, reply, clock());
                }
                say(&mut out, kept, &mut said, clock(), true);
            }
        } else {
            let expired = kept.lock().is_ok_and(|mut kept| kept.expire(now));
            say(&mut out, kept, &mut said, now, expired);
        }
        if !any {
            thread::sleep(REST);
        }
    }
}

/// Says `memory/ahead` when it changed (or `now` is asked) and each second.
fn say(
    out: &mut Publisher,
    kept: &Shared,
    said: &mut Option<(MemoryAhead, u64)>,
    now_us: u64,
    changed: bool,
) {
    let Ok(message) = kept.lock().map(|kept| kept.said(now_us)) else {
        return;
    };
    let due = changed
        || said.as_ref().is_none_or(|(last, at)| {
            MemoryAhead {
                at_us: 0,
                ..last.clone()
            } != MemoryAhead {
                at_us: 0,
                ..message.clone()
            } || now_us.saturating_sub(*at) >= HEARTBEAT_US
        });
    if due {
        let _ = out.publish_json(now_us, &message);
        *said = Some((message, now_us));
    }
}

#[cfg(test)]
mod tests;
