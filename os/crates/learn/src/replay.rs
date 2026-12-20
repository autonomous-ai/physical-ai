//! A recording of the bus (`pai-bus record-all`) taken through pai-learn's
//! own code (Brain v3's test rig): the notes pai-learn would have said, in
//! the recording's order, with no bus and no clock.
//!
//! The recording is read in its order. A message on `robot/outcome`,
//! `hearing/line` or `world/events` is taken as pai-learn takes it, at the
//! time the recorder took it (`recv_us`, else the message's own stamp), and
//! after each message the watches that ran out by then are closed. Acts
//! still watched when the recording ends are left unnoted and counted.
use crate::Learn;
use pai_msgs::{HearingLine, LearnNote, RobotOutcome, WorldEvent};
use serde_json::Value;
use std::io::{self, BufRead};

/// What a replay read and gave.
#[derive(Debug, Default)]
pub struct Replay {
    /// Each note pai-learn would have said: the recording's number for the
    /// message after which it was made, and the note.
    pub notes: Vec<(u64, LearnNote)>,
    /// Each `learn/notes` the recording holds, as said live.
    pub said: Vec<LearnNote>,
    /// Messages taken on pai-learn's three topics.
    pub taken: u64,
    /// Messages on those topics that were not their type, or did not
    /// check.
    pub unreadable: u64,
    /// Acts still watched when the recording ended.
    pub watching: usize,
}

fn invalid(line: usize, why: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("line {line}: {why}"))
}

/// The standard alphabet, with padding, as `pai-bus record` writes it.
pub fn unbase64(text: &str) -> Option<Vec<u8>> {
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

/// Takes the recording read from `lines` through a new [`Learn`].
pub fn replay(lines: impl BufRead) -> io::Result<Replay> {
    let mut learn = Learn::new();
    let mut done = Replay::default();
    for (index, text) in lines.lines().enumerate() {
        let number = index + 1;
        let text = text?;
        if text.trim().is_empty() {
            continue;
        }
        let line: Value = serde_json::from_str(&text).map_err(|error| invalid(number, error))?;
        let Some(header) = line.get("header") else {
            // What the recording was made on, a declaration, a notice.
            continue;
        };
        let topic = header["topic"].as_str().unwrap_or("");
        let topic = pai_bus::compat::native(topic);
        let Some(payload) = line["payload_b64"].as_str() else {
            continue;
        };
        let payload =
            unbase64(payload).ok_or_else(|| invalid(number, "payload_b64 is not base64"))?;
        let at_us = line["recv_us"]
            .as_u64()
            .or_else(|| header["at_us"].as_u64())
            .unwrap_or(0);
        let n = line["n"].as_u64().unwrap_or(number as u64);
        let taken = match topic {
            RobotOutcome::TOPIC => match serde_json::from_slice::<RobotOutcome>(&payload) {
                Ok(outcome) if outcome.check().is_ok() => {
                    learn.outcome(&outcome, at_us);
                    true
                }
                _ => false,
            },
            HearingLine::TOPIC => match serde_json::from_slice::<HearingLine>(&payload) {
                Ok(line) if line.check().is_ok() => {
                    learn.line(&line);
                    true
                }
                _ => false,
            },
            WorldEvent::TOPIC => match serde_json::from_slice::<WorldEvent>(&payload) {
                Ok(event) if event.check().is_ok() => {
                    learn.event(&event);
                    true
                }
                _ => false,
            },
            LearnNote::TOPIC => {
                if let Ok(note) = serde_json::from_slice::<LearnNote>(&payload) {
                    done.said.push(note);
                }
                continue;
            }
            _ => continue,
        };
        if taken {
            done.taken += 1;
        } else {
            done.unreadable += 1;
        }
        learn.tick(at_us);
        done.notes
            .extend(learn.take().into_iter().map(|note| (n, note)));
    }
    done.watching = learn.watching();
    Ok(done)
}
