//! A recording of the bus (`pai-bus record-all`) taken through pai-world's
//! own code again (Brain v3's test rig, part 2: `docs/brain-v3.md` "The test
//! rig"). The world view it gives at each moment pai-world said one is set
//! beside the one pai-world said then, so a replay can show it gives the
//! same world view, and a test can run a recorded desk through the world view
//! with no bus and no clock.
//!
//! The recording is read in its order (`n`). A message on one of pai-world's
//! topics is taken as [`read::feed`] takes it, judged by the clocks the
//! recording kept: its `recv_us`, and the wall clock the first line ties to it. A source gone, as the recorder heard it, is gone here
//! too, judged as [`read::look`] judges it: of the gone and back notices a
//! look gave a topic (one `recv_us`), only the last counts, so a publisher
//! that began again is no source gone (Builder 4's P2 on #11801). Each slide
//! reading is taken, where pai-world takes only a look's newest: the same,
//! as each reading replaces the one before. At each `world/state` pai-world said, the moment is taken at that
//! message's own stamp, with the quiet hours it said, and the two are set
//! side by side. `seq` is the publisher's count and is left out of both, and so are `people[].person`, which the eyes are asked for, and `news`: a
//! change is news once it has held a moment, counted from pai-world's own looks, which a
//! recording doesn't have, so the replay tells it a moment later. A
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

/// `state` as JSON, without what a replay can't give: the publisher's count, the news and since when somebody stirred, since when
/// it watched, whose face it was (asked of the eyes, not on the bus's topics), what had happened by the recording's first line, and a mind that is gone, as one
/// never heard is so by when pai-world began.
fn comparable(mut state: Value) -> Value {
    if let Value::Object(fields) = &mut state {
        fields.remove("seq");
        fields.remove("news");
        fields.remove("watching_s");
        fields.remove("happened");
        if let Some(Value::Array(people)) = fields.get_mut("people") {
            for person in people.iter_mut().filter_map(Value::as_object_mut) {
                person.remove("person");
            }
        }
        // By when pai-world itself looked.
        if let Some(Value::Object(lamp)) = fields.get_mut("self") {
            lamp.remove("ready_us");
        }
        if let Some(Value::Object(signals)) = fields.get_mut("signals") {
            // By a change that has held a moment, as `news`.
            signals.remove("stirred_us");
            for gone in signals
                .get_mut("gone")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                gone.as_object_mut().map(|gone| gone.remove("person"));
            }
            if (signals.get("mind")).is_some_and(|mind| mind["why"] == pai_msgs::MindState::GONE) {
                signals.remove("mind");
            }
        }
    }
    state
}

/// The gone and back notices of one look, as read: each topic's last one
/// decides, as in [`read::look`].
#[derive(Default)]
struct Notices {
    recv_us: u64,
    said: Vec<(Input, bool)>,
}

impl Notices {
    /// Takes the look's notices into `world`, and is empty again.
    fn apply(&mut self, world: &mut World) {
        let mut done: Vec<Input> = Vec::new();
        for &(input, _) in self.said.iter().rev() {
            if done.contains(&input) {
                continue;
            }
            done.push(input);
            let last_gone = self
                .said
                .iter()
                .rev()
                .find(|(said, _)| *said == input)
                .is_some_and(|(_, gone)| *gone);
            if last_gone {
                read::gone(world, input, self.recv_us);
            }
        }
        self.said.clear();
    }
}

/// Each `Input` by its topic.
fn input_of(topic: &str) -> Option<Input> {
    Input::ALL
        .into_iter()
        .find(|input| input.topic_and_type().0 == pai_bus::compat::native(topic))
}

/// Takes the recording read from `lines` through a new [`World`].
pub fn replay(lines: impl BufRead) -> io::Result<Replay> {
    replay_into(lines, None)
}

/// What `pai-world` would have said, written as it says it: `world/state` on a change and once a second, by the program's own cadence, and each of
/// `world/events` behind the state that has it. One JSON a line, `{"t", "at", "b"}`, `at` the wall clock in milliseconds.
struct Says<'a> {
    to: &'a mut dyn io::Write,
    cadence: crate::ViewCadence,
}

impl Says<'_> {
    fn say(
        &mut self,
        view: pai_msgs::WorldView,
        events: &[pai_msgs::WorldEvent],
        now: Clock,
    ) -> io::Result<()> {
        let at = now.now_unix_ms;
        if let Some(view) = self.cadence.take(view, now.now_us, !events.is_empty())
            && view.check().is_ok()
        {
            write!(self.to, "{{\"t\":\"world/state\",\"at\":{at},\"b\":")?;
            self.to
                .write_all(&crate::wire(view).map_err(io::Error::other)?)?;
            self.to.write_all(b"}\n")?;
        }
        for event in events {
            let row = serde_json::json!({"t": "world/events", "at": at, "b": event});
            writeln!(self.to, "{row}")?;
        }
        Ok(())
    }
}

/// [`replay`], and with `to` what it says is written there, and no moment kept.
pub fn replay_into(lines: impl BufRead, to: Option<&mut dyn io::Write>) -> io::Result<Replay> {
    let mut says = to.map(|to| Says {
        to,
        cadence: crate::ViewCadence::default(),
    });
    let mut world = World::new();
    let mut done = Replay::default();
    let mut made_on: Option<MadeOn> = None;
    // The quiet hours pai-world last said: the moments between are taken
    // with them.
    let mut quiet = false;
    let mut notices = Notices::default();
    for (index, text) in lines.lines().enumerate() {
        let number = index + 1;
        let text = text?;
        if text.trim().is_empty() {
            continue;
        }
        let line: Value = serde_json::from_str(&text).map_err(|error| invalid(number, error))?;
        if let Some(made) = line.get("recording") {
            made_on = Some(MadeOn {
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
            now_us: recv_us,
            now_unix_ms: made.recv_unix_ms + recv_us.saturating_sub(made.recv_us) / 1_000,
        };
        if let Some(notice) = line["notice"].as_str() {
            if notices.recv_us != recv_us {
                notices.apply(&mut world);
                notices.recv_us = recv_us;
            }
            if let Some(input) = line["topic"].as_str().and_then(input_of) {
                match notice {
                    "source_gone" => notices.said.push((input, true)),
                    "source_back" => notices.said.push((input, false)),
                    _ => {}
                }
            }
            continue;
        }
        // A look's notices end where its next line that is no notice begins.
        notices.apply(&mut world);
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
            if let Some(says) = &mut says {
                says.say(view, &world.take_events(), clock)?;
                continue;
            }
            // By way of its bytes, as the live one came: a number reads back as it was written.
            let replayed = serde_json::to_vec(&view)
                .and_then(|bytes| serde_json::from_slice(&bytes))
                .map_err(io::Error::other)?;
            done.moments.push(Moment {
                n,
                at_us: header.at_us,
                live: comparable(live),
                replayed: comparable(replayed),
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
        let view = world.view(recv_us, quiet);
        let events = world.take_events();
        if let Some(says) = &mut says {
            says.say(view, &events, clock)?;
        }
    }
    notices.apply(&mut world);
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{Voice, VoiceState};
    use serde_json::json;

    fn base64(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut text = String::new();
        for chunk in bytes.chunks(3) {
            let group = chunk
                .iter()
                .enumerate()
                .fold(0u32, |group, (index, &byte)| {
                    group | u32::from(byte) << (16 - 8 * index)
                });
            for index in 0..4 {
                if index <= chunk.len() {
                    text.push(ALPHABET[(group >> (18 - 6 * index) & 63) as usize] as char);
                } else {
                    text.push('=');
                }
            }
        }
        text
    }

    fn header(topic: &str, source: &str, at_us: u64) -> Value {
        json!({"topic": topic, "kind": "latest", "enc": "json", "source": source,
            "boot": "0123456789abcdef", "seq": 1, "at_us": at_us, "at_unix_ms": 1})
    }

    /// The voice listening, its source gone and back in one look (a
    /// publisher that began again), then a world view: as in `read::look`,
    /// only the last notice counts, so what it said is still known. With the
    /// gone alone, it is not.
    #[test]
    fn a_gone_and_a_back_in_one_look_are_a_source_that_began_again() {
        let voice = VoiceState::of(Voice::Listening);
        let mut live_world = World::new();
        live_world.voice_state(&voice, 1_000);
        let live = serde_json::to_value(live_world.view(2_000, false)).unwrap();
        let lines = |notices: &[&str]| {
            let mut lines = vec![
                json!({"recording": {"format": 1, "boot": null, "recv_us": 500, "recv_unix_ms": 1}}),
                json!({"n": 1, "recv_us": 1_000, "header": header(VoiceState::TOPIC, "voice", 1_000),
                    "payload_b64": base64(&serde_json::to_vec(&voice).unwrap())}),
            ];
            for (index, notice) in notices.iter().enumerate() {
                lines.push(
                    json!({"n": 2 + index, "recv_us": 1_500, "topic": VoiceState::TOPIC,
                    "notice": notice}),
                );
            }
            lines.push(json!({"n": 9, "recv_us": 2_000, "header": header(WorldState::TOPIC, PUBLISHER, 2_000),
                "payload_b64": base64(&serde_json::to_vec(&live).unwrap())}));
            lines
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        };
        let again = replay(lines(&["source_gone", "source_back"]).as_bytes()).unwrap();
        assert_eq!(again.moments.len(), 1);
        assert!(
            again.moments[0].same(),
            "{:?}",
            again.moments[0].differences()
        );
        let gone = replay(lines(&["source_gone"]).as_bytes()).unwrap();
        assert_eq!(gone.moments[0].differences(), ["conversation_open", "self"]);
    }
}
