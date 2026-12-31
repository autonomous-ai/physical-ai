//! The room's memory ([`crate::room_memory`]) beside today's looks, on the lamp, asking nobody (the PM on #13392, 1 January, 2:08): what it would have asked, and what today's looks find that
//! it calls known. An hour among people says more than films. Nothing the lamp does goes by it, and the journal has kinds and numbers alone: no word of a look, no place and no person.
//!
//! It has a thread of its own, as a picture takes it longer than the loop may wait, and is given one a second at the most; is it busy, that one is passed over and counted. Its pictures go
//! as the others do: with a shut camera and with a forget, all of them.
use crate::another::Grey;
use crate::describe::Ended;
use crate::room_memory::{Kind, Room};
use pai_msgs::head_settle::Pose;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::time::Instant;

/// The size the films were counted at.
const HIGH: usize = 96;
const WIDE: usize = 128;
/// One picture a second.
const EVERY_US: u64 = 1_000_000;
/// How often the journal says how much it was.
const SAID_EVERY_US: u64 = 3_600_000_000;
/// How long what the eyes said of a face or a body holds.
const SEEN_US: u64 = 2_000_000;

struct Picture {
    at_us: u64,
    jpeg: Vec<u8>,
    people: Vec<[f32; 4]>,
    pose: Option<Pose>,
}

/// What the memory said of one picture.
struct Said {
    at_us: u64,
    kind: Option<Kind>,
    took_us: u64,
    views: usize,
}

/// The way to its thread.
struct Way {
    give: SyncSender<Picture>,
    said: Receiver<Said>,
}

#[derive(Default)]
struct Hour {
    since_us: u64,
    pictures: u64,
    busy: u64,
    new: u64,
    back: u64,
    bare: u64,
    took_us: u64,
    longest_us: u64,
    views: usize,
    /// Looks of today that found something, or somebody, or nothing: how many the memory had asked for as well, of how many.
    looks: [[u64; 2]; 5],
}

/// What a look found, by kind.
const FOUND: [&str; 5] = ["new", "gone", "moved or changed", "people", "nothing"];

/// The memory beside the looks.
#[derive(Default)]
pub struct Beside {
    way: Option<Way>,
    given_us: Option<u64>,
    /// When it had something to ask or to tell, lately.
    asked: VecDeque<(u64, Kind)>,
    /// When a look was last asked, by its picture's time, and the one before it.
    looked_us: (u64, u64),
    hour: Hour,
}

impl Beside {
    /// A picture for the looks came. Nothing waits for it.
    pub fn sees(&mut self, at_us: u64, jpeg: &[u8], pose: Option<Pose>, world: &Value) {
        if (self.given_us).is_some_and(|given| at_us.saturating_sub(given) < EVERY_US) {
            return;
        }
        let picture = Picture {
            at_us,
            jpeg: jpeg.to_vec(),
            people: people(world, at_us),
            pose,
        };
        let way = self.way.get_or_insert_with(begins);
        match way.give.try_send(picture) {
            Ok(()) => {
                self.given_us = Some(at_us);
                self.hour.pictures += 1;
            }
            Err(TrySendError::Full(_)) => self.hour.busy += 1,
            // Its thread is gone; the next picture begins another.
            Err(TrySendError::Disconnected(_)) => self.way = None,
        }
    }

    /// The camera shut, or something was forgotten: its thread ends, and every picture with it.
    pub fn let_go(&mut self) {
        (self.way, self.given_us) = (None, None);
        self.asked.clear();
    }

    /// A look is asked of the picture taken at `at_us`.
    pub fn is_asked(&mut self, at_us: u64) {
        self.looked_us = (at_us, self.looked_us.0);
    }

    /// The look has `ended`, by its answer. What to say of it in the journal, and once an hour of all.
    pub fn compares(&mut self, ended: &Ended, now_us: u64) -> Vec<String> {
        self.hears();
        let mut lines = Vec::new();
        if let Some(found) = found(ended) {
            let (_, before) = self.looked_us;
            // Since the look before: what it had said until then was there for that one.
            let asked = self.asked.iter().filter(|(at_us, _)| *at_us > before);
            let first = asked.min_by_key(|(at_us, _)| *at_us).copied();
            self.hour.looks[found][1] += 1;
            self.hour.looks[found][0] += u64::from(first.is_some());
            let by_the_room = match first {
                Some((at_us, kind)) => {
                    let by_s = (self.looked_us.0 as f64 - at_us as f64) / 1e6;
                    format!("{} {by_s:.1} s before its picture", word(kind))
                }
                None => "nothing it doesn't know".to_owned(),
            };
            lines.push(format!(
                "a look found {}; the room's memory: {by_the_room}",
                FOUND[found]
            ));
        }
        if self.hour.since_us == 0 {
            self.hour.since_us = now_us;
        }
        if now_us.saturating_sub(self.hour.since_us) >= SAID_EVERY_US {
            lines.push(self.hour.told());
            self.hour = Hour {
                since_us: now_us,
                ..Hour::default()
            };
        }
        lines
    }

    fn hears(&mut self) {
        let Some(way) = &self.way else {
            return;
        };
        while let Ok(said) = way.said.try_recv() {
            let hour = &mut self.hour;
            hour.took_us += said.took_us;
            hour.longest_us = hour.longest_us.max(said.took_us);
            hour.views = said.views;
            let Some(kind) = said.kind else {
                continue;
            };
            match kind {
                Kind::New => hour.new += 1,
                Kind::Back => hour.back += 1,
                Kind::Bare => hour.bare += 1,
            }
            self.asked.push_back((said.at_us, kind));
        }
        while self
            .asked
            .front()
            .is_some_and(|(at_us, _)| *at_us <= self.looked_us.1)
        {
            self.asked.pop_front();
        }
    }
}

impl Hour {
    fn told(&self) -> String {
        let looks = (FOUND.iter().zip(&self.looks))
            .map(|(found, [too, all])| format!("{found} {too} of {all}"))
            .collect::<Vec<_>>();
        format!(
            "the room's memory, an hour: it would have asked {} times and told {} back and {} bare without asking; of today's looks it had something as well, by what they found: {}; {} \
             pictures, {} passed over, {} views, {} ms each, {} at the most",
            self.new,
            self.back,
            self.bare,
            looks.join(", "),
            self.pictures,
            self.busy,
            self.views,
            self.took_us / self.pictures.max(1) / 1_000,
            self.longest_us / 1_000
        )
    }
}

fn word(kind: Kind) -> &'static str {
    match kind {
        Kind::New => "new",
        Kind::Back => "back",
        Kind::Bare => "bare",
    }
}

/// What it found, as its place in [`FOUND`]. None of a first look at a place, and of one that failed: those found nothing that a memory could have known.
fn found(ended: &Ended) -> Option<usize> {
    match ended {
        Ended::Same { .. } => Some(4),
        Ended::Failed(_) | Ended::Written { new: None, .. } => None,
        Ended::Written { new: Some(new), .. } if new.thing => {
            let how = new
                .what
                .split(|c: char| !c.is_alphanumeric())
                .find(|word| !word.is_empty());
            Some(match how.map(str::to_ascii_lowercase).as_deref() {
                Some("new") => 0,
                Some("gone") => 1,
                _ => 2,
            })
        }
        Ended::Written { new: Some(new), .. } if new.who => Some(3),
        Ended::Written { .. } => Some(4),
    }
}

/// Its thread, until the way to it is gone.
fn begins() -> Way {
    let (give, given) = sync_channel::<Picture>(1);
    let (say, said) = sync_channel(64);
    let serve = move || {
        let mut room = Room::new(HIGH, WIDE);
        while let Ok(picture) = given.recv() {
            let began = Instant::now();
            let points = Grey::points(&picture.jpeg, HIGH, WIDE);
            let spot = points.and_then(|points| {
                room.sees(picture.at_us, &points, &picture.people, picture.pose)
            });
            let said = Said {
                at_us: picture.at_us,
                kind: spot.map(|spot| spot.kind),
                took_us: began.elapsed().as_micros() as u64,
                views: room.views(),
            };
            // Nobody has listened for a minute: that one isn't counted.
            if let Err(TrySendError::Disconnected(_)) = say.try_send(said) {
                return;
            }
        }
    };
    // Without a thread nothing is compared, and the lamp does all as before.
    let _ = std::thread::Builder::new().name("room".into()).spawn(serve);
    Way { give, said }
}

/// Where the eyes have somebody in the picture taken at `at_us`: about each face what a body below it takes, down to the picture's edge, and the points of a body.
fn people(world: &Value, at_us: u64) -> Vec<[f32; 4]> {
    let signals = &world["signals"];
    let lately = |said: &Value| {
        let said_us = said["at_us"].as_u64();
        said_us.is_some_and(|said_us| said_us.abs_diff(at_us) <= SEEN_US)
    };
    let number = |value: &Value| value.as_f64().map(|value| value as f32);
    let mut all = Vec::new();
    let faces = signals["faces"]["faces"]
        .as_array()
        .filter(|_| lately(&signals["faces"]));
    for face in faces.into_iter().flatten() {
        let edges = ["xmin", "ymin", "xmax", "ymax"].map(|edge| number(&face[edge]));
        if let [Some(left), Some(top), Some(right), Some(low)] = edges {
            let (wide, high) = (right - left, low - top);
            let above = (top - high / 2.0).max(0.0);
            all.push([left - wide, above, 3.0 * wide, 1.0 - above]);
        }
    }
    let points = signals["body"]["keypoints"]
        .as_array()
        .filter(|_| lately(&signals["body"]));
    let points: Vec<_> = (points.into_iter().flatten())
        .filter(|point| number(&point["score"]).is_some_and(|score| score >= 0.3))
        .filter_map(|point| Some((number(&point["x"])?, number(&point["y"])?)))
        .collect();
    if points.len() > 1 {
        let edge = |of: fn(&(f32, f32)) -> f32, least: bool| {
            let all = points.iter().map(of);
            if least {
                all.fold(1.0, f32::min)
            } else {
                all.fold(0.0, f32::max)
            }
        };
        let (left, top) = (edge(|at| at.0, true), edge(|at| at.1, true));
        all.push([
            left,
            top,
            edge(|at| at.0, false) - left,
            edge(|at| at.1, false) - top,
        ]);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::describe::New;
    use serde_json::json;
    use std::time::Duration;

    const S: u64 = 1_000_000;

    fn finds(what: &str, thing: bool, who: bool) -> Ended {
        Ended::Written {
            at_ms: 0,
            text: String::new(),
            new: Some(New {
                what: what.into(),
                thing,
                who,
                anybody: false,
                others: false,
                twice: false,
                near: false,
                at_us: 0,
                within_us: 0,
                forgot_us: 0,
            }),
        }
    }

    /// It sees a desk, a cup comes, a look finds it: the memory had asked as well. Nothing comes, and a look finds something all the same: it hadn't.
    #[test]
    fn what_a_look_finds_is_held_against_the_memory() {
        let mut beside = Beside::default();
        let picture = |cup: bool| crate::both::tests::office((0, 0), false, cup.then_some(40));
        let mut second = 1;
        let mut sees = |beside: &mut Beside, cup: bool, times: u64| {
            for _ in 0..times {
                beside.sees(second * S, &picture(cup), None, &json!({}));
                // Its thread is done with one before the next comes.
                let until = Instant::now() + Duration::from_secs(20);
                let all = beside.hour.took_us;
                while beside.hour.took_us == all && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(2));
                    beside.hears();
                }
                second += 1;
            }
            second * S
        };
        beside.is_asked(1);
        let at_us = sees(&mut beside, false, 4);
        beside.is_asked(at_us);
        sees(&mut beside, true, 5);
        let at_us = sees(&mut beside, true, 1);
        beside.is_asked(at_us);
        let told = beside.compares(&finds("new, a cup, at the left", true, false), at_us);
        assert!(
            told[0].starts_with("a look found new; the room's memory: new "),
            "{told:?}"
        );
        assert!(!told[0].contains("cup"), "no word of a look");

        let at_us = sees(&mut beside, true, 3);
        beside.is_asked(at_us);
        let told = beside.compares(&finds("moved, the mouse", true, false), at_us);
        assert_eq!(
            told,
            ["a look found moved or changed; the room's memory: nothing it doesn't know"]
        );
        assert_eq!(beside.hour.looks, [[1, 1], [0, 0], [0, 1], [0, 0], [0, 0]]);

        // An hour on it says how much it was, and counts anew.
        let told = beside.compares(&Ended::Same { of_ms: 0, at_ms: 0 }, at_us + SAID_EVERY_US);
        assert!(
            told[1].contains("new 1 of 1, gone 0 of 0, moved or changed 0 of 1"),
            "{told:?}"
        );
        assert_eq!(beside.hour.pictures, 0);
        beside.let_go();
        assert!(beside.way.is_none() && beside.asked.is_empty());
    }

    #[test]
    fn who_is_in_the_picture_the_eyes_say() {
        let world = json!({"signals": {
            "faces": {"at_us": 5 * S, "faces": [{"id": "f1", "xmin": 0.4, "ymin": 0.2, "xmax": 0.5, "ymax": 0.4}]},
            "body": {"at_us": 5 * S, "score": 0.8, "keypoints": [
                {"x": 0.7, "y": 0.5, "score": 0.9}, {"x": 0.9, "y": 0.8, "score": 0.9}, {"x": 0.1, "y": 0.1, "score": 0.1}]},
        }});
        let there = people(&world, 6 * S);
        let near = |one: [f32; 4], other: [f32; 4]| {
            one.iter().zip(other).all(|(a, b)| (a - b).abs() < 1e-3)
        };
        assert_eq!(there.len(), 2);
        assert!(
            near(there[0], [0.3, 0.1, 0.3, 0.9]) && near(there[1], [0.7, 0.5, 0.2, 0.3]),
            "{there:?}"
        );
        assert!(people(&world, 20 * S).is_empty(), "long ago");
        assert!(people(&Value::Null, 0).is_empty());
    }
}
