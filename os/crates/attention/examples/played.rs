//! Plays a recorded hour through this very `pai-attention` and says how often the head is given somebody to follow and is asked to
//! turn. Counts alone: no id, no name, no word. Two builds of it over the same hour can be laid side by side.
//!
//!     played FROM_MS TO_MS < world.jsonl        a line each: {"at": wall ms, "t": "world/state", "b": the view}, in order
//!
//! `pai-attention` reads `world/state` and nothing else, so that is all it needs.
//! What it can't say: the head doesn't turn here. Whom it would have turned to stays where the camera saw them, and what it
//! would have seen by not turning is in no record. So it compares two ways of choosing over the same looks, no two rooms.
use pai_attention::{Attention, Why, WorldIn};
use pai_msgs::WorldView;
use std::collections::BTreeMap;
use std::io::BufRead;

/// A face off the middle by more than this share of half the picture is a turn somebody sees.
const FAR: f32 = 0.5;
/// The program looks at its own times again after this long with no new picture.
const REST_US: u64 = 20_000;
/// With no line for longer, the record has a hole, and nobody is asked what the lamp did in it.
const HOLE_US: u64 = 2_000_000;

#[derive(Default)]
struct Told {
    /// Somebody else is the focus, by why.
    turned: BTreeMap<&'static str, u32>,
    /// The head is given a face where it had none, and of these far off the middle.
    begun: u32,
    far: u32,
    followed_us: u64,
    /// Turns asked for, by why.
    asked: BTreeMap<String, u32>,
}

struct Lamp {
    attention: Attention,
    world: WorldIn,
    focus: Option<(String, Why)>,
    follows: bool,
    told: Told,
}

impl Lamp {
    fn new() -> Self {
        Self {
            attention: Attention::new(),
            world: WorldIn::default(),
            focus: None,
            follows: false,
            told: Told::default(),
        }
    }

    fn step(&mut self, view: Option<&WorldView>, now_us: u64, since_us: u64, counts: bool) {
        let looked = view.is_some_and(|view| self.world.feed(&mut self.attention, view, now_us));
        let was = self.follows;
        if looked {
            let gaze = self.attention.aim(now_us);
            let face = gaze.face.filter(|_| !gaze.let_go);
            self.follows = face.is_some();
            if let Some(face) = face.filter(|_| !was && counts) {
                self.told.begun += 1;
                self.told.far += u32::from(face.x.abs() > FAR);
            }
        } else if self.attention.looks_stopped(now_us) {
            self.follows = false;
        }
        if was && counts {
            self.told.followed_us += since_us;
        }
        if let Some(ask) = self.attention.ask(now_us, "played").filter(|_| counts) {
            let why = ask.action.args["why"].as_str().unwrap_or_default();
            *self.told.asked.entry(why.to_owned()).or_default() += 1;
        }
        if let Some(focus) = self.attention.take(now_us) {
            let now = focus.track.zip(focus.why);
            if let Some((track, why)) = &now
                && counts
                && self.focus.as_ref().is_none_or(|(held, _)| held != track)
            {
                *self.told.turned.entry(why.code()).or_default() += 1;
            }
            self.focus = now;
        }
    }
}

fn main() {
    let times: Vec<u64> = (std::env::args().skip(1))
        .filter_map(|one| one.parse().ok())
        .collect();
    let [from, to] = times[..] else {
        eprintln!("usage: played FROM_MS TO_MS < world.jsonl");
        std::process::exit(2);
    };
    let mut lamp = Lamp::new();
    let (mut offset, mut last, mut seen, mut unread, mut holes) = (None, None, 0_u64, 0_u32, 0_u32);
    let mut counted_us = 0_u64;
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(row) = serde_json::from_str::<serde_json::Value>(&line) else {
            unread += 1;
            continue;
        };
        if row["t"] != "world/state" {
            continue;
        }
        let view = serde_json::from_value::<WorldView>(row["b"].clone());
        let (Some(at_ms), Ok(view)) = (row["at"].as_f64(), &view) else {
            if unread == 0 {
                eprintln!("the first line not read: {:?}", view.err());
            }
            unread += 1;
            continue;
        };
        // On the lamp's own clock, as the stamps inside are, by the first look told; the record's times are the wall's.
        let wall_us = (at_ms * 1_000.0) as u64;
        let look_us =
            (view.signals.as_ref()).and_then(|signals| Some(signals.faces.as_ref()?.at_us));
        if offset.is_none() {
            offset = look_us.map(|at| wall_us.saturating_sub(at));
        }
        let Some(behind) = offset else { continue };
        let now_us = wall_us.saturating_sub(behind);
        let counts = (from..to).contains(&(at_ms as u64));
        let mut at = last.unwrap_or(now_us);
        if now_us < at {
            unread += 1;
            continue;
        }
        if now_us - at > HOLE_US {
            holes += u32::from(counts);
            at = now_us;
        }
        // Its own times between two pictures, as `main.rs` looks at them.
        while now_us - at > REST_US {
            at += REST_US;
            lamp.step(None, at, REST_US, counts);
            counted_us += if counts { REST_US } else { 0 };
        }
        lamp.step(Some(view), now_us, now_us - at, counts);
        counted_us += if counts { now_us - at } else { 0 };
        last = Some(now_us);
        seen += u64::from(counts);
    }
    if seen == 0 {
        eprintln!("NOTHING READ in that time");
        std::process::exit(1);
    }
    let hours = counted_us as f64 / 3.6e9;
    let an_hour = |n: u32| format!("{:.0}", f64::from(n) / hours);
    println!(
        "{seen} pictures in {:.1} min, {holes} holes, {unread} lines not read\n",
        hours * 60.0
    );
    println!("| an hour | |\n|---|---:|");
    let told = &lamp.told;
    for why in ["called", "heard", "speaking", "facing", "arrived"] {
        let n = an_hour(told.turned.get(why).copied().unwrap_or(0));
        println!("| somebody else is the focus: {why} | {n} |");
        let n = an_hour(told.asked.get(why).copied().unwrap_or(0));
        println!("| · turns asked for (`act/request`): {why} | {n} |");
    }
    println!(
        "| **turns asked for, all** | **{}** |",
        an_hour(told.asked.values().sum())
    );
    println!(
        "| the head is given a face, where it had none | {} |",
        an_hour(told.begun)
    );
    println!(
        "| of these, more than half way from the middle to the side | {} |",
        an_hour(told.far)
    );
    let share = 100.0 * told.followed_us as f64 / counted_us as f64;
    println!("| of 100 of the time it follows a face | {share:.0} |");
}
