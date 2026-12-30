//! How many of the thinking's steps would still have been asked, had each begun only once something had changed? A replay over a recording of
//! the bus, by the very function the lamp would go by ([`pai_msgs::world_differs::ToldWorld`]). A measurement: nothing on a lamp runs this.
//!
//!     gzip -dc BUS*.jsonl.gz | cargo run --release -p pai-msgs --example world_changes
//!
//! With `-- --moves` it prints each fact that moved, with the lamp's clock.
//! With `-- --ids` it prints in place of the table the id of each step that would have been asked, one a line, for a script that asks what came of the others.
//!
//! Reads one message a line: `{"t", "at", "b"}` or a recorder's `{"header", "payload_b64"}`, `world/state` and `thought/step` whole. A step begun by a
//! change is asked as today. One begun by the clock is asked if the world's picture as it began differs from the one the last step that was asked
//! had. **What it can't see:** a camera picture that differs, and what a step not asked would have changed itself. So it is the world's half alone.
//! Prints counts and the names of facts, no word, no time of day.
use pai_msgs::world_differs::ToldWorld;
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::io::BufRead;

/// The steps are told as they end, so the pictures of the last while are kept to find the one each began with.
const KEPT_US: u64 = 180_000_000;

fn bytes(text: &str) -> Vec<u8> {
    let (mut out, mut held, mut bits) = (Vec::with_capacity(text.len() * 3 / 4), 0_u32, 0);
    for c in text.bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        held = held << 6 | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    out
}

/// The topic and the body, of a line of either kind.
fn message(line: &str) -> Option<(String, Value)> {
    // Most lines are other topics': not one is opened for nothing.
    if !line.contains("world/state") && !line.contains("thought/step") {
        return None;
    }
    let one: Value = serde_json::from_str(line).ok()?;
    if let Some(coded) = one["payload_b64"].as_str() {
        let body = serde_json::from_slice(&bytes(coded)).ok()?;
        return Some((one["header"]["topic"].as_str()?.to_owned(), body));
    }
    Some((one["t"].as_str()?.to_owned(), one["b"].clone()))
}

#[derive(Default)]
struct Count {
    /// The pictures of the last while, by the lamp's own clock.
    worlds: VecDeque<(u64, ToldWorld)>,
    /// What the last step that was asked had.
    had: Option<ToldWorld>,
    by_change: u32,
    by_clock: u32,
    unknown: u32,
    asked: u32,
    /// The ids of all that would have been asked, those begun by a change among them.
    ids: Vec<String>,
    facts: BTreeMap<&'static str, (u32, u32)>,
    first_us: Option<u64>,
    last_us: u64,
}

impl Count {
    fn take(&mut self, topic: &str, body: &Value) {
        if topic == "world/state" {
            let Some(at_us) = body["at_ms"].as_u64().map(|ms| ms * 1_000) else {
                return;
            };
            // Begun anew: its clock may be another boot's.
            if self.worlds.back().is_some_and(|(last, _)| at_us < *last) {
                self.worlds.clear();
            }
            let told = ToldWorld::of(body);
            // The same as before says nothing more, but that it was still so.
            if self.worlds.back().is_none_or(|(_, last)| *last != told) {
                self.worlds.push_back((at_us, told));
            }
            while self.worlds.len() > 1 && self.worlds[1].0 + KEPT_US < at_us {
                self.worlds.pop_front();
            }
        } else if topic == "thought/step" {
            let Some(at_us) = body["at_us"].as_u64() else {
                return;
            };
            let clock = body["cause"] == "clock";
            let id = body["id"].as_str().unwrap_or("?").to_owned();
            let now = (self.worlds.iter().rev()).find(|(from, _)| *from <= at_us);
            let Some(now) = now.map(|(_, told)| told.clone()) else {
                self.unknown += 1;
                return;
            };
            self.first_us.get_or_insert(at_us);
            self.last_us = self.last_us.max(at_us);
            if !clock {
                self.by_change += 1;
                self.ids.push(id);
                self.had = Some(now);
                return;
            }
            self.by_clock += 1;
            let changed = match &self.had {
                Some(had) => had.differs(&now),
                None => vec!["the first one"],
            };
            if changed.is_empty() {
                return;
            }
            self.asked += 1;
            self.ids.push(id);
            for name in &changed {
                let count = self.facts.entry(name).or_default();
                count.0 += 1;
                count.1 += u32::from(changed.len() == 1);
            }
            self.had = Some(now);
        }
    }

    fn told(&self) -> String {
        let hours = (self.last_us - self.first_us.unwrap_or(self.last_us)) as f64 / 3.6e9;
        let (all, still) = (self.by_change + self.by_clock, self.by_change + self.asked);
        let an_hour = |n: u32| {
            if hours > 0.0 {
                f64::from(n) / hours
            } else {
                0.0
            }
        };
        let mut text = format!(
            "{all} steps in {hours:.2} h, {} more with no picture of the world to go by\n\n| | steps | an hour |\n|---|---:|---:|\n\
             | today | {all} | {:.0} |\n| … begun by a change: asked as today | {} | {:.0} |\n| … by the clock | {} | {:.0} |\n\
             | **… of these the world had changed since the last one asked** | **{}** | **{:.0}** |\n| **asked by the world's half** | **{still}** | **{:.0}** |\n\n\
             | what had changed, of those by the clock | steps | it alone |\n|---|---:|---:|\n",
            self.unknown,
            an_hour(all),
            self.by_change,
            an_hour(self.by_change),
            self.by_clock,
            an_hour(self.by_clock),
            self.asked,
            an_hour(self.asked),
            an_hour(still),
        );
        let mut facts: Vec<_> = self.facts.iter().collect();
        facts.sort_by_key(|(name, (n, _))| (std::cmp::Reverse(*n), **name));
        for (name, (n, alone)) in facts {
            text.push_str(&format!("| {name} | {n} | {alone} |\n"));
        }
        text
    }
}

/// Each fact that moved from one picture of the world to the next, by the lamp's clock: what `facts_moved.py` is held against.
fn moves() {
    let mut last: Option<(u64, ToldWorld)> = None;
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Some((topic, body)) = message(&line) else {
            continue;
        };
        let Some(at_ms) = body["at_ms"].as_u64().filter(|_| topic == "world/state") else {
            continue;
        };
        let now = ToldWorld::of(&body);
        for name in last
            .iter()
            .filter(|(was, _)| *was <= at_ms)
            .flat_map(|(_, had)| had.differs(&now))
        {
            println!("{at_ms} {name}");
        }
        last = Some((at_ms, now));
    }
}

fn main() {
    if std::env::args().any(|one| one == "--moves") {
        return moves();
    }
    let mut count = Count::default();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if let Some((topic, body)) = message(&line) {
            count.take(&topic, &body);
        }
    }
    if std::env::args().any(|one| one == "--ids") {
        println!("{}", count.ids.join("\n"));
    } else {
        print!("{}", count.told());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_step_is_asked_again_once_the_world_has_changed() {
        let mut count = Count::default();
        let room = |at_ms: u64, someone: bool| json!({"at_ms": at_ms, "seq": at_ms, "here": {"someone": someone}, "conversation_open": false});
        let mut say = |topic: &str, body: Value| count.take(topic, &body);
        let step = |at_ms: u64, cause: &str| json!({"id": format!("s-{at_ms}"), "at_us": at_ms * 1_000, "cause": cause});
        say("thought/step", step(5, "clock"));
        for n in 0..20 {
            say("world/state", room(1_000 + n * 1_000, n >= 10));
        }
        // The first; nothing since; somebody came, told late but begun before it; now it's new; nothing; an event; nothing.
        for (at, cause) in [
            (2_000, "clock"),
            (5_000, "clock"),
            (10_500, "clock"),
            (11_500, "clock"),
            (14_000, "clock"),
            (15_000, "change"),
            (16_000, "clock"),
        ] {
            say("thought/step", step(at, cause));
        }
        assert_eq!(
            (count.by_clock, count.asked, count.by_change, count.unknown),
            (6, 2, 1, 1)
        );
        assert_eq!(count.ids, ["s-2000", "s-11500", "s-15000"]);
        assert_eq!(
            count.facts,
            BTreeMap::from([("somebody is here", (1, 1)), ("the first one", (1, 1))])
        );
        assert!(
            count
                .told()
                .contains("| **asked by the world's half** | **3** |"),
            "{}",
            count.told()
        );
    }

    #[test]
    fn a_line_of_either_kind_is_read() {
        let plain = r#"{"t":"world/state","at":1,"b":{"at_ms":7}}"#;
        assert_eq!(
            message(plain).unwrap(),
            ("world/state".to_owned(), json!({"at_ms": 7}))
        );
        let coded =
            r#"{"header":{"topic":"world/state","at_unix_ms":1},"payload_b64":"eyJhdF9tcyI6N30="}"#;
        assert_eq!(
            message(coded).unwrap(),
            ("world/state".to_owned(), json!({"at_ms": 7}))
        );
        assert!(message(r#"{"t":"voice/line","at":1,"b":{}}"#).is_none());
    }
}
