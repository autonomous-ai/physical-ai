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
//! then not recorded. Every product topic is declared. A service's `request`
//! is listened to only once its server has started: the folder it listens in
//! is its own to make, and one made here, by root on a bench, would keep a
//! private service out of it. A call sent before then has nobody to take it,
//! and is not recorded.
//!
//! `recv_us` is the bus's monotonic clock when the message was read: the
//! host's, or the scripted desk's with `--clock-file` and `--boot-id`
//! (`pai-sim scene`'s `DIR/scene-clock` and `pai-sim-scene`). A message
//! stamped by another boot is passed over by the bus as expired, so a desk
//! is recorded only on its own clock.
//!
//! **The order.** Every look takes what waits on each topic, and the look's
//! messages are put in the order their publishers stamped them, when the
//! stamp is on this host's clock. A header whose `clock` names another boot
//! (the scripted desk's moved clock, `sim/src/scene.rs`) is not on it, and
//! neither is one that names none and is more than [`ON_THIS_CLOCK_WITHIN`]
//! behind the look or ahead of its end (a clock that was not said, or a
//! stamp of 0). Such a message is placed where its window began, at the end
//! of the look before: after all that look read, and before anything
//! stamped on this clock since. So an input on the desk's clock comes before
//! the world view pai-world made from it, even when both wait in one look.
//! A message stamped on this clock after its look began waits for the next
//! look's order, so a topic drained before another cannot put a later
//! message ahead of an earlier one. Messages of one topic keep the order the
//! topic gave them. The notices go after the look's messages. The bound: a
//! message on another clock is in order to within one look (a few
//! milliseconds) against messages on this clock it is not the cause of.
use crate::Failure;
use pai_bus::{Bus, Declaration, Message, Notice, Subscriber};
use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

/// How often the bus is looked at again for a topic not yet recorded.
pub const LOOK_FOR_TOPICS: Duration = Duration::from_millis(500);
/// Nothing waiting on any topic: rest this long before looking again.
const REST: Duration = Duration::from_millis(5);
/// At most this many messages are taken from one topic in one look.
const MOST_AT_ONCE: usize = 256;
/// A stamp with no `clock` this far behind the look, or ahead of its end, is
/// taken to be on a clock that was not said, not this host's.
pub const ON_THIS_CLOCK_WITHIN: u64 = 30_000_000;

/// One topic being read.
struct Ear {
    subscriber: Subscriber,
    /// The declaration last written for it.
    declared: Option<Declaration>,
}

/// One message read, before it has its number.
struct Heard {
    ear: usize,
    message: Box<Message>,
    /// When the look that read it began.
    read_us: u64,
    /// Its place: its stamp, when that is on this host's clock, else
    /// `read_us`.
    place: u64,
    /// Stamped on this host's clock.
    on_this_clock: bool,
}

/// The window of one look: it opened when the look before ended
/// (`since_us`), the look began at `read_us` and ended at `end_us`.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub since_us: u64,
    pub read_us: u64,
    pub end_us: u64,
}

/// Where a message read in `window` goes, and whether its stamp is on this
/// host's clock (`this_boot`'s): its stamp if so, else where the window
/// opened.
pub fn place(header: &pai_bus::Header, window: Window, this_boot: Option<&str>) -> (u64, bool) {
    let other_clock = header
        .clock
        .as_deref()
        .is_some_and(|clock| Some(clock) != this_boot);
    let at = header.at_us;
    let near =
        at != 0 && at <= window.end_us && at.saturating_add(ON_THIS_CLOCK_WITHIN) >= window.read_us;
    if !other_clock && near {
        (at, true)
    } else {
        (window.since_us, false)
    }
}

/// A look's messages, with those that waited from the look before, in
/// order: those written now, and those stamped on this clock after the look
/// began, which wait for the next. With `ending`, none waits. The sort is
/// stable, so a topic's messages keep their order.
fn arrange(mut heard: Vec<Heard>, read_us: u64, ending: bool) -> (Vec<Heard>, Vec<Heard>) {
    heard.sort_by_key(|item| item.place);
    if ending {
        return (heard, Vec::new());
    }
    heard
        .into_iter()
        .partition(|item| !(item.on_this_clock && item.place > read_us))
}

/// What a recording took, said when it ends.
#[derive(Default)]
struct Took {
    messages: u64,
    skipped: u64,
    notices: u64,
    missed: u64,
    topics: usize,
    refused: usize,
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

/// A service's `request` nobody has listened to yet: to subscribe would make
/// its `subs` folder, which its server must own to start. Looked at again. A
/// service has its `reply` beside it; a plain topic that ends the same
/// (`act/request`, `light/request`) has none, and is recorded at once.
fn waits_for_its_server(bus: &Bus, topic: &str) -> bool {
    let there = |topic: &str| fs::symlink_metadata(bus.root().join(topic)).is_ok();
    topic.strip_suffix("/request").is_some_and(|service| {
        there(&format!("{service}/reply")) && !there(&format!("{topic}/subs"))
    })
}

/// Subscribes to every topic on `bus` not yet read, a service's `request`
/// once its server listens ([`waits_for_its_server`]). A topic this process
/// may not read (a private one) is said once and left.
fn listen(
    bus: &Bus,
    ears: &mut Vec<Ear>,
    seen: &mut HashSet<String>,
    refused: &mut usize,
) -> io::Result<()> {
    for topic in bus.topics()? {
        if seen.contains(&topic.name) || waits_for_its_server(bus, &topic.name) {
            continue;
        }
        seen.insert(topic.name.clone());
        match bus.subscribe(&topic.name, "record") {
            Ok(subscriber) => ears.push(Ear {
                subscriber,
                declared: None,
            }),
            Err(error) => {
                *refused += 1;
                eprintln!(
                    "pai-bus: record-all: {} is not recorded: {error}",
                    topic.name
                );
            }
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
    let recv_unix_ms = bus.now().unix_ms;
    let first = serde_json::json!({"recording": {
        "format": 1,
        "boot": bus.this_boot(),
        "recv_us": bus.now().monotonic_us,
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
    let this_boot = bus.this_boot().map(str::to_owned);
    // Messages stamped on this clock after their look began: they go into
    // the next look's order.
    let mut waiting: Vec<Heard> = Vec::new();
    let mut ending = false;
    // Where the next look's window opens: the end of the look before.
    let mut since_us = bus.now().monotonic_us;
    loop {
        if until.is_some_and(|until| Instant::now() >= until) {
            // One last look, writing all that waits.
            ending = true;
        }
        if looked_for.is_none_or(|at| at.elapsed() >= LOOK_FOR_TOPICS) {
            listen(bus, &mut ears, &mut seen, &mut took.refused)?;
            took.topics = ears.len();
            looked_for = Some(Instant::now());
        }
        let read_us = bus.now().monotonic_us;
        let mut read = Vec::new();
        let mut notices = Vec::new();
        for (index, ear) in ears.iter_mut().enumerate() {
            for _ in 0..MOST_AT_ONCE {
                match ear.subscriber.recv(Duration::ZERO) {
                    Ok(Some(message)) => read.push((index, message)),
                    Ok(None) => break,
                    Err(error) => {
                        eprintln!("pai-bus: record-all: {}: {error}", ear.subscriber.topic());
                        break;
                    }
                }
            }
            for notice in ear.subscriber.notices() {
                notices.push((index, notice));
            }
        }
        let end_us = bus.now().monotonic_us;
        let window = Window {
            since_us,
            read_us,
            end_us,
        };
        since_us = end_us;
        let mut heard = std::mem::take(&mut waiting);
        for (ear, message) in read {
            let (place, on_this_clock) = place(&message.header, window, this_boot.as_deref());
            heard.push(Heard {
                ear,
                message: Box::new(message),
                read_us,
                place,
                on_this_clock,
            });
        }
        if heard.is_empty() && notices.is_empty() {
            if ending {
                break;
            }
            thread::sleep(REST);
            continue;
        }
        let (heard, later) = arrange(heard, read_us, ending);
        waiting = later;
        lines.clear();
        for item in &heard {
            n += 1;
            took.missed += item.message.gap;
            if message_lines(
                &mut ears[item.ear],
                &item.message,
                n,
                item.read_us,
                media,
                &mut lines,
            )? {
                took.messages += 1;
            } else {
                took.skipped += 1;
            }
        }
        for (ear, notice) in &notices {
            n += 1;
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
        if ending && waiting.is_empty() {
            break;
        }
    }
    eprintln!(
        "pai-bus: record-all: {} messages ({} payloads left out), {} notices, from {} topics ({} refused) in {}, {} missed{}",
        took.messages,
        took.skipped,
        took.notices,
        took.topics,
        took.refused,
        file.display(),
        took.missed,
        if full { ", file full" } else { "" }
    );
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{Header, Kind};

    fn header(topic: &str, at_us: u64, clock: Option<&str>) -> Header {
        Header {
            topic: topic.into(),
            kind: Kind::Event,
            enc: pai_bus::JSON.into(),
            type_name: None,
            source: "test".into(),
            boot: "0123456789abcdef".into(),
            seq: 1,
            at_us,
            at_unix_ms: 1,
            expires_ms: None,
            clock: clock.map(str::to_owned),
        }
    }

    fn heard(header: Header, window: Window) -> Heard {
        let (place, on_this_clock) = place(&header, window, Some("host"));
        Heard {
            ear: 0,
            message: Box::new(Message {
                header,
                payload: Vec::new(),
                gap: 0,
                publisher_restarted: false,
                expired: false,
            }),
            read_us: window.read_us,
            place,
            on_this_clock,
        }
    }

    fn topics(list: &[Heard]) -> Vec<&str> {
        list.iter()
            .map(|item| item.message.header.topic.as_str())
            .collect()
    }

    /// Builder 4's P1 on #11799: the desk's input, stamped on the scene's
    /// clock minutes ahead, and pai-world's world view made from it, on this
    /// host's clock, both waiting in one look: the input comes first.
    #[test]
    fn an_input_on_another_clock_comes_before_the_view_made_from_it() {
        let window = Window {
            since_us: 1_000_000,
            read_us: 1_005_000,
            end_us: 1_006_000,
        };
        let ahead = 1_000_000 + 600_000_000;
        let (now, later) = arrange(
            vec![
                // Drained first: the world view, on this clock.
                heard(header("world/state", 1_003_000, Some("host")), window),
                // Then the scene's face, on its own clock.
                heard(header("humans/faces/tracked", ahead, Some("scene")), window),
            ],
            window.read_us,
            false,
        );
        assert_eq!(topics(&now), ["humans/faces/tracked", "world/state"]);
        assert!(later.is_empty());
    }

    /// A stamp with no clock that is far from this host's time is another
    /// clock's too; one near it is this host's.
    #[test]
    fn a_stamp_far_from_this_clock_is_placed_where_its_window_opened() {
        let window = Window {
            since_us: 50_000_000,
            read_us: 50_005_000,
            end_us: 50_006_000,
        };
        assert_eq!(
            place(&header("a", 50_004_000, None), window, Some("host")),
            (50_004_000, true)
        );
        assert_eq!(
            place(&header("a", 7, None), window, Some("host")),
            (50_000_000, false)
        );
        assert_eq!(
            place(&header("a", 0, None), window, Some("host")),
            (50_000_000, false)
        );
        assert_eq!(
            place(&header("a", 99_000_000, None), window, Some("host")),
            (50_000_000, false)
        );
        assert_eq!(
            place(
                &header("a", 50_004_000, Some("scene")),
                window,
                Some("host")
            ),
            (50_000_000, false)
        );
    }

    /// Builder 4's P2: a message stamped on this clock after the look began
    /// (its topic drained after another's) waits for the next look, so it
    /// never goes ahead of an earlier message read then; at the end nothing
    /// waits.
    #[test]
    fn a_message_stamped_after_its_look_began_waits_for_the_next() {
        let window = Window {
            since_us: 1_000,
            read_us: 2_000,
            end_us: 3_000,
        };
        let list = || {
            vec![
                heard(header("late", 2_500, Some("host")), window),
                heard(header("early", 1_500, Some("host")), window),
            ]
        };
        let (now, later) = arrange(list(), window.read_us, false);
        assert_eq!(topics(&now), ["early"]);
        assert_eq!(topics(&later), ["late"]);
        let (now, later) = arrange(list(), window.read_us, true);
        assert_eq!(topics(&now), ["early", "late"]);
        assert!(later.is_empty());
    }
}
