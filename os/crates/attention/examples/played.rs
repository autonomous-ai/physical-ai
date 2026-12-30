//! Plays a recorded hour through this very `pai-attention`, once as the eyes told it and once with `straight` on each face
//! (contract: the narrow mark), and says how often the head is given somebody to follow. Counts alone: no id, no name, no word.
//!
//!     played FROM_MS TO_MS < world.jsonl        a line each: {"at": wall ms, "t": "world/state", "b": the view}, in order
//!
//! `pai-attention` reads `world/state` and nothing else, so that is all it needs. A record from before `straight` has none:
//! here it is worked out from `yaw` and the box, as `pai_eyes::facing::straight` does.
//! What it can't say: the head doesn't turn here. Whom it would have turned to stays where the camera saw them, and what it
//! would have seen by not turning is in no record. So it compares two ways of choosing over the same looks, no two rooms.
use pai_attention::{Attention, Why, WorldIn};
use pai_msgs::{Face, WorldView};
use std::collections::BTreeMap;
use std::io::BufRead;

/// `pai_eyes::gaze::LOOKING_AT_MOST_DEG`, and `facing.rs`' allowance toward the picture's edge.
const AT_MOST_DEG: f32 = 16.0;
const WIDE_DEG: f32 = 60.0;
const EDGE: f32 = 1.8;
/// A face off the middle by more than this share of half the picture is a turn somebody sees.
const FAR: f32 = 0.5;
/// The program looks at its own times again after this long with no new picture.
const REST_US: u64 = 20_000;
/// With no line for longer, the record has a hole, and nobody is asked what the lamp did in it.
const HOLE_US: u64 = 2_000_000;

fn straight(face: &Face) -> Option<bool> {
    face.facing?;
    let from_middle = (face.xmin + face.xmax - 1.0).abs().clamp(0.0, 1.0);
    let allowed = (WIDE_DEG * (1.0 + (EDGE - 1.0) * from_middle)).min(90.0);
    Some(face.yaw?.to_degrees().abs() <= AT_MOST_DEG * allowed / WIDE_DEG)
}

#[derive(Default)]
struct Told {
    /// Somebody else is the focus, by why.
    turned: BTreeMap<&'static str, u32>,
    /// The head is given a face where it had none, and of these far off the middle.
    begun: u32,
    far: u32,
    followed_us: u64,
    asked: u32,
}

struct Lamp {
    narrow: bool,
    attention: Attention,
    world: WorldIn,
    focus: Option<(String, Why)>,
    follows: bool,
    told: Told,
}

impl Lamp {
    fn new(narrow: bool) -> Self {
        Self {
            narrow,
            attention: Attention::new(),
            world: WorldIn::default(),
            focus: None,
            follows: false,
            told: Told::default(),
        }
    }

    fn step(&mut self, view: Option<&WorldView>, now_us: u64, since_us: u64, counts: bool) {
        let looked = view.is_some_and(|view| {
            let mut view = view.clone();
            for face in (view.signals.iter_mut())
                .filter_map(|signals| signals.faces.as_mut())
                .flat_map(|look| look.it.faces.faces.iter_mut())
            {
                face.straight = self.narrow.then(|| straight(face)).flatten();
            }
            self.world.feed(&mut self.attention, &view, now_us)
        });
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
        self.told.asked += u32::from(self.attention.ask(now_us, "played").is_some() && counts);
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
    let mut lamps = [Lamp::new(false), Lamp::new(true)];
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
            for lamp in &mut lamps {
                lamp.step(None, at, REST_US, counts);
            }
            counted_us += if counts { REST_US } else { 0 };
        }
        for lamp in &mut lamps {
            lamp.step(Some(view), now_us, now_us - at, counts);
        }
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
    println!("| an hour | as it was | with the narrow mark |\n|---|---:|---:|");
    let [was, now] = lamps.each_ref().map(|lamp| &lamp.told);
    for why in ["called", "heard", "speaking", "facing", "arrived"] {
        let of = |told: &Told| an_hour(told.turned.get(why).copied().unwrap_or(0));
        println!(
            "| somebody else is the focus: {why} | {} | {} |",
            of(was),
            of(now)
        );
    }
    println!(
        "| **the head is given a face, where it had none** | **{}** | **{}** |",
        an_hour(was.begun),
        an_hour(now.begun)
    );
    println!(
        "| of these, more than half way from the middle to the side | {} | {} |",
        an_hour(was.far),
        an_hour(now.far)
    );
    println!(
        "| turns asked for (`act/request`) | {} | {} |",
        an_hour(was.asked),
        an_hour(now.asked)
    );
    let share = |told: &Told| format!("{:.0}", 100.0 * told.followed_us as f64 / counted_us as f64);
    println!(
        "| of 100 of the time it follows a face | {} | {} |",
        share(was),
        share(now)
    );
}
