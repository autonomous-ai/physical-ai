//! A recording of the bus (`pai-bus record-all`) taken through pai-world's
//! own code again (Brain v3's test rig, part 2: `docs/brain-v3.md` "The test
//! rig"). The world view it gives at each moment pai-world said one is set
//! beside the one pai-world said then, so a replay can show it gives the
//! same world view, and a test can run a recorded desk through the world view
//! with no bus and no clock.
//!
//! The recording is read in its order (`n`). A message on one of pai-world's
//! topics is taken as [`read::feed`] takes it, judged by the clocks the
//! recording kept: its `recv_us`, the wall clock the first line ties to it,
//! and the recording host's boot id, so the slide's lease is judged as the
//! lamp judged it. A source gone, as the recorder heard it, is gone here
//! too. At each `world/state` pai-world said, the moment is taken at that
//! message's own stamp, with the quiet hours it said, and the two are set
//! side by side. `seq` is the publisher's count and is left out of both. A
//! `world/state` stamped before the recording began (the value the topic
//! kept when the recorder subscribed) was made of messages the recording
//! never saw: it is said, and not compared.
use crate::read::{self, Clock, Counts, Input};
use crate::{PUBLISHER, World};
use pai_bus::{Header, Message};
use pai_msgs::WorldState;
use serde_json::Value;
use std::io::{self, BufRead};

/// One moment pai-world said, and what the replay gives for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    /// The recording's number for pai-world's message.
    pub n: u64,
    /// Its stamp: the moment it is of.
    pub at_us: u64,
    /// What pai-world said, without `seq`.
    pub live: Value,
    /// What the replay gives, without `seq`.
    pub replayed: Value,
    /// Stamped before the recording began: a value the topic kept, made of
    /// messages the recording never saw, so the replay cannot give it and
    /// it is not compared.
    pub before: bool,
}

impl Moment {
    /// The fields whose values differ, by name.
    pub fn differences(&self) -> Vec<String> {
        let (Value::Object(live), Value::Object(replayed)) = (&self.live, &self.replayed) else {
            return vec!["the whole message".into()];
        };
        let mut names: Vec<&String> = live.keys().chain(replayed.keys()).collect();
        names.sort();
        names.dedup();
        names
            .into_iter()
            .filter(|name| live.get(*name) != replayed.get(*name))
            .cloned()
            .collect()
    }

    pub fn same(&self) -> bool {
        self.live == self.replayed
    }

    /// Compared, and the same.
    pub fn holds(&self) -> bool {
        self.before || self.same()
    }
}

/// What a replay read and gave.
#[derive(Debug, Default)]
pub struct Replay {
    /// Each `world/state` pai-world said, in the recording's order.
    pub moments: Vec<Moment>,
    /// What the replay's reads took and passed over, as pai-world counts
    /// them.
    pub counts: Counts,
    /// Lines that were not a message the replay could read: a message on
    /// one of pai-world's topics whose payload was left out, or a line that
    /// is no line of a recording.
    pub passed_over: u64,
}

/// The first line of a recording: what it was made on.
struct MadeOn {
    boot: Option<String>,
    recv_us: u64,
    recv_unix_ms: u64,
}

fn invalid(line: usize, why: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("line {line}: {why}"))
}

/// The standard alphabet, with padding, as `pai-bus record` writes it.
fn unbase64(text: &str) -> Option<Vec<u8>> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let text = text.as_bytes();
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    for chunk in text.chunks(4) {
        let padding = chunk.iter().rev().take_while(|&&byte| byte == b'=').count();
        if padding > 2 {
            return None;
        }
        let mut group = 0u32;
        for &byte in &chunk[..4 - padding] {
            group = group << 6 | ALPHABET.iter().position(|&letter| letter == byte)? as u32;
        }
        group <<= 6 * padding;
        bytes.extend_from_slice(&group.to_be_bytes()[1..4 - padding]);
    }
    Some(bytes)
}

/// `state` as JSON, without the publisher's count.
fn without_seq(mut state: Value) -> Value {
    if let Value::Object(fields) = &mut state {
        fields.remove("seq");
    }
    state
}

/// Each `Input` by its topic.
fn input_of(topic: &str) -> Option<Input> {
    Input::ALL
        .into_iter()
        .find(|input| input.topic_and_type().0 == pai_bus::compat::native(topic))
}

/// Takes the recording read from `lines` through a new [`World`].
pub fn replay(lines: impl BufRead) -> io::Result<Replay> {
    let mut world = World::new();
    let mut done = Replay::default();
    let mut made_on: Option<MadeOn> = None;
    // The quiet hours pai-world last said: the moments between are taken
    // with them.
    let mut quiet = false;
    for (index, text) in lines.lines().enumerate() {
        let number = index + 1;
        let text = text?;
        if text.trim().is_empty() {
            continue;
        }
        let line: Value = serde_json::from_str(&text).map_err(|error| invalid(number, error))?;
        if let Some(made) = line.get("recording") {
            made_on = Some(MadeOn {
                boot: made["boot"].as_str().map(str::to_owned),
                recv_us: made["recv_us"].as_u64().unwrap_or(0),
                recv_unix_ms: made["recv_unix_ms"].as_u64().unwrap_or(0),
            });
            continue;
        }
        let made = made_on
            .as_ref()
            .ok_or_else(|| invalid(number, "a recording begins with what it was made on"))?;
        let recv_us = line["recv_us"].as_u64().unwrap_or(made.recv_us);
        let clock = Clock {
            boot: made.boot.as_deref(),
            now_us: recv_us,
            now_unix_ms: made.recv_unix_ms + recv_us.saturating_sub(made.recv_us) / 1_000,
        };
        if let Some(notice) = line["notice"].as_str() {
            if notice == "source_gone"
                && let Some(input) = line["topic"].as_str().and_then(input_of)
            {
                read::gone(&mut world, input, recv_us);
            }
            continue;
        }
        let Some(header) = line.get("header") else {
            // A topic's declaration, or a line of something else.
            if line.get("declaration").is_none() {
                done.passed_over += 1;
            }
            continue;
        };
        let header: Header =
            serde_json::from_value(header.clone()).map_err(|error| invalid(number, error))?;
        let n = line["n"].as_u64().unwrap_or(0);
        let payload = match line["payload_b64"].as_str() {
            Some(text) => {
                unbase64(text).ok_or_else(|| invalid(number, "payload_b64 is not base64"))?
            }
            None => {
                if input_of(&header.topic).is_some() {
                    done.passed_over += 1;
                }
                continue;
            }
        };
        if pai_bus::compat::native(&header.topic) == WorldState::TOPIC && header.source == PUBLISHER
        {
            let live: Value =
                serde_json::from_slice(&payload).map_err(|error| invalid(number, error))?;
            quiet = live["quiet_hours"].as_bool().unwrap_or(quiet);
            let view = world.view(header.at_us, quiet);
            let replayed = serde_json::to_value(view).map_err(io::Error::other)?;
            done.moments.push(Moment {
                n,
                at_us: header.at_us,
                live: without_seq(live),
                replayed: without_seq(replayed),
                before: header.at_us < made.recv_us,
            });
            continue;
        }
        let Some(input) = input_of(&header.topic) else {
            continue;
        };
        let message = Message {
            header,
            payload,
            gap: line["gap"].as_u64().unwrap_or(0),
            publisher_restarted: line["restarted"].as_bool().unwrap_or(false),
            expired: false,
        };
        read::feed(&mut world, input, &message, clock, &mut done.counts);
        // pai-world takes a moment after every look, which moves what runs
        // out by age; so does the replay, after every message it takes.
        let _ = world.view(recv_us, quiet);
        let _ = world.take_outcomes();
        let _ = world.take_events();
    }
    Ok(done)
}
