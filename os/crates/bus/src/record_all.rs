//! `pai-bus record-all FILE`: every topic on the bus, in one file, in the
//! order the messages came (Brain v3's test rig, part 2: `docs/brain-v3.md`
//! "The test rig", "a recorder that keeps the order of arrival").
//!
//! `record` writes a file per topic from a thread per topic, so which of two
//! topics' messages came first is lost. Here one thread reads every topic,
//! each message gets the next number (`n`, from 1) as it is read, and a
//! replay, or a reader such as the why tool, takes them in that order.
//!
//! The lines, one JSON object each, whole lines only:
//! - first, what the recording was made on: `{"recording": {"format": 1,
//!   "boot": the kernel's boot id or null, "recv_us", "recv_unix_ms"}}`, so a
//!   reader can judge a header's `clock` as the lamp did and turn `recv_us`
//!   into the wall clock;
//! - a topic's declaration before its first message, and again when it
//!   changes, as `record` writes it: `{"topic", "declaration"}`;
//! - a message: `{"n", "recv_us", "header", "payload_b64"}`, with
//!   `"gap": N` when N messages of its publisher were missed before it and
//!   `"restarted": true` when its publisher began again. A payload that is
//!   not JSON (sound, a picture) is left out unless `--media on`:
//!   `{"n", "recv_us", "header", "payload_skipped": BYTES}`;
//! - what the bus said of a topic's source, as this recorder heard it:
//!   `{"n", "recv_us", "topic", "notice": "source_gone" | "source_back" |
//!   "late" | "on_time"}`.
//!
//! The bus is looked at again every [`LOOK_FOR_TOPICS`] for topics that
//! appeared. A topic shows once it is declared, subscribed to or published;
//! one that is never declared shows only with its first message, which is
//! then not recorded. Every product topic is declared.
//!
//! `recv_us` is this process's monotonic clock when the message was read.
//! Every look takes what waits on each topic; within one look, the messages
//! go in the order their publishers stamped them (`header.at_us`, the host's
//! monotonic clock; a stamp of 0, which says no clock, counts as the time it
//! was read), and the notices after them.
use crate::Failure;
use pai_bus::{Bus, Declaration, Message, Notice, Subscriber, kernel_boot_id, monotonic_us};
use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How often the bus is looked at again for a topic not yet recorded.
pub const LOOK_FOR_TOPICS: Duration = Duration::from_millis(500);
/// Nothing waiting on any topic: rest this long before looking again.
const REST: Duration = Duration::from_millis(5);
/// At most this many messages are taken from one topic in one look.
const MOST_AT_ONCE: usize = 256;

/// One topic being read.
struct Ear {
    subscriber: Subscriber,
    /// The declaration last written for it.
    declared: Option<Declaration>,
}

/// One thing read in a look, before it has its number.
enum Heard {
    Message { ear: usize, message: Box<Message> },
    Notice { ear: usize, notice: Notice },
}

impl Heard {
    /// Its place in the look: a message by its stamp, a notice after every
    /// message.
    fn order(&self, read_us: u64) -> (u8, u64) {
        match self {
            Heard::Message { message, .. } => {
                let at = message.header.at_us;
                (0, if at == 0 { read_us } else { at })
            }
            Heard::Notice { .. } => (1, 0),
        }
    }
}

/// What a recording took, said when it ends.
#[derive(Default)]
struct Took {
    messages: u64,
    skipped: u64,
    notices: u64,
    missed: u64,
    topics: usize,
}

pub fn notice_word(notice: Notice) -> &'static str {
    match notice {
        Notice::SourceGone => "source_gone",
        Notice::SourceBack => "source_back",
        Notice::Late => "late",
        Notice::OnTime => "on_time",
        // A kind of notice the bus may add later.
        _ => "other",
    }
}

/// Subscribes to every topic on `bus` not yet read. A topic this process
/// may not read (a private one) is said once and left.
fn listen(bus: &Bus, ears: &mut Vec<Ear>, seen: &mut HashSet<String>) -> io::Result<()> {
    for topic in bus.topics()? {
        if !seen.insert(topic.name.clone()) {
            continue;
        }
        match bus.subscribe(&topic.name, "record") {
            Ok(subscriber) => ears.push(Ear {
                subscriber,
                declared: None,
            }),
            Err(error) => eprintln!(
                "pai-bus: record-all: {} is not recorded: {error}",
                topic.name
            ),
        }
    }
    Ok(())
}

/// The lines of one message, its declaration first if that is new.
fn message_lines(
    ear: &mut Ear,
    message: &Message,
    n: u64,
    read_us: u64,
    media: bool,
    out: &mut Vec<u8>,
) -> io::Result<bool> {
    if let Some(declaration) = ear.subscriber.declaration().cloned()
        && ear.declared.as_ref() != Some(&declaration)
    {
        out.extend_from_slice(b"{\"topic\":");
        serde_json::to_writer(&mut *out, ear.subscriber.topic())?;
        out.extend_from_slice(b",\"declaration\":");
        serde_json::to_writer(&mut *out, &declaration)?;
        out.extend_from_slice(b"}\n");
        ear.declared = Some(declaration);
    }
    out.extend_from_slice(format!("{{\"n\":{n},\"recv_us\":{read_us},\"header\":").as_bytes());
    serde_json::to_writer(&mut *out, &message.header)?;
    if message.gap > 0 {
        out.extend_from_slice(format!(",\"gap\":{}", message.gap).as_bytes());
    }
    if message.publisher_restarted {
        out.extend_from_slice(b",\"restarted\":true");
    }
    let kept = media || matches!(message.header.enc.as_str(), pai_bus::JSON | pai_bus::NONE);
    if kept {
        out.extend_from_slice(b",\"payload_b64\":\"");
        crate::base64(&message.payload, out);
        out.extend_from_slice(b"\"}\n");
    } else {
        out.extend_from_slice(
            format!(",\"payload_skipped\":{}}}\n", message.payload.len()).as_bytes(),
        );
    }
    Ok(kept)
}

pub fn record_all(
    bus: &Bus,
    file: &Path,
    lasting: Option<Duration>,
    megabytes: f64,
    media: bool,
) -> Result<ExitCode, Failure> {
    let most = (megabytes * 1024.0 * 1024.0) as u64;
    // A recording is never written over or into: each is its own file.
    let mut out_file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)?;
    let recv_unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        });
    let first = serde_json::json!({"recording": {
        "format": 1,
        "boot": kernel_boot_id(),
        "recv_us": monotonic_us(),
        "recv_unix_ms": recv_unix_ms,
    }});
    let mut first_line = serde_json::to_vec(&first).map_err(io::Error::from)?;
    first_line.push(b'\n');
    out_file.write_all(&first_line)?;
    let mut bytes = first_line.len() as u64;
    let until = lasting.map(|lasting| Instant::now() + lasting);
    let mut ears: Vec<Ear> = Vec::new();
    let mut seen = HashSet::new();
    let mut looked_for = None::<Instant>;
    let mut took = Took::default();
    let mut n = 0u64;
    let mut lines = Vec::new();
    let mut full = false;
    while until.is_none_or(|until| Instant::now() < until) {
        if looked_for.is_none_or(|at| at.elapsed() >= LOOK_FOR_TOPICS) {
            listen(bus, &mut ears, &mut seen)?;
            took.topics = ears.len();
            looked_for = Some(Instant::now());
        }
        let read_us = monotonic_us();
        let mut heard = Vec::new();
        for (index, ear) in ears.iter_mut().enumerate() {
            for _ in 0..MOST_AT_ONCE {
                match ear.subscriber.recv(Duration::ZERO) {
                    Ok(Some(message)) => heard.push(Heard::Message {
                        ear: index,
                        message: Box::new(message),
                    }),
                    Ok(None) => break,
                    Err(error) => {
                        eprintln!("pai-bus: record-all: {}: {error}", ear.subscriber.topic());
                        break;
                    }
                }
            }
            for notice in ear.subscriber.notices() {
                heard.push(Heard::Notice { ear: index, notice });
            }
        }
        if heard.is_empty() {
            thread::sleep(REST);
            continue;
        }
        heard.sort_by_key(|item| item.order(read_us));
        lines.clear();
        for item in &heard {
            n += 1;
            match item {
                Heard::Message { ear, message } => {
                    took.missed += message.gap;
                    if message_lines(&mut ears[*ear], message, n, read_us, media, &mut lines)? {
                        took.messages += 1;
                    } else {
                        took.skipped += 1;
                    }
                }
                Heard::Notice { ear, notice } => {
                    took.notices += 1;
                    lines.extend_from_slice(
                        format!("{{\"n\":{n},\"recv_us\":{read_us},\"topic\":").as_bytes(),
                    );
                    serde_json::to_writer(&mut lines, ears[*ear].subscriber.topic())
                        .map_err(io::Error::from)?;
                    lines.extend_from_slice(
                        format!(",\"notice\":\"{}\"}}\n", notice_word(*notice)).as_bytes(),
                    );
                }
            }
        }
        if bytes + lines.len() as u64 > most {
            eprintln!(
                "pai-bus: record-all: {} has reached {megabytes} MiB: nothing more is recorded",
                file.display()
            );
            full = true;
            break;
        }
        // One write for the look: the file is whole lines whenever this
        // process is killed.
        out_file.write_all(&lines)?;
        bytes += lines.len() as u64;
    }
    eprintln!(
        "pai-bus: record-all: {} messages ({} payloads left out), {} notices, from {} topics in {}, {} missed{}",
        took.messages,
        took.skipped,
        took.notices,
        took.topics,
        file.display(),
        took.missed,
        if full { ", file full" } else { "" }
    );
    Ok(ExitCode::SUCCESS)
}
