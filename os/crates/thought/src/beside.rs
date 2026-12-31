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
/// How long after a look's picture the memory may still say it: a thing has to lie still first, by the side for five seconds.
const LATER_US: u64 = 8_000_000;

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
    /// Looks of today by what they found ([`FOUND`]): for how many the memory had something as well, for how many it had something soon after, and how many there were.
    looks: [[u64; 3]; 7],
}

/// What a look found, by kind. The last has no older picture beside it: the lamp took the place for new.
const FOUND: [&str; 7] = [
    "new",
    "gone",
    "moved or changed",
    "people",
    "what somebody does",
    "nothing",
    "a place for the first time",
];

/// A look the memory had nothing for yet: what it found, and when its picture was taken.
struct Waits {
    found: usize,
    at_us: u64,
}

/// The memory beside the looks.
#[derive(Default)]
pub struct Beside {
    way: Option<Way>,
    given_us: Option<u64>,
    /// When it had something to ask or to tell, lately.
    asked: VecDeque<(u64, Kind)>,
    /// When a look was last asked, by its picture's time, and the one before it.
    looked_us: (u64, u64),
    /// Whether that look is still under way. What ends without one was asked of nobody: a picture that shows nothing else.
    is_looking: bool,
    /// Looks it may still say something for.
    waits: VecDeque<Waits>,
    hour: Hour,
}

impl Beside {
    /// A picture for the looks came. Nothing waits for it.
    pub fn sees(&mut self, at_us: u64, jpeg: &[u8], pose: Option<Pose>, world: &Value) {
        // Heard with each picture: a minute without a look would fill the way back, and the newest word would be lost.
        self.hears();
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
        self.waits.clear();
        self.is_looking = false;
    }

    /// A look is asked of the picture taken at `at_us`.
    pub fn is_asked(&mut self, at_us: u64) {
        self.looked_us = (at_us, self.looked_us.0);
        self.is_looking = true;
    }

    /// The look has `ended`, by its answer. What to say of it in the journal, and once an hour of all.
    pub fn compares(&mut self, ended: &Ended, now_us: u64) -> Vec<String> {
        self.hears();
        let mut lines = Vec::new();
        let was_asked = std::mem::take(&mut self.is_looking);
        if let Some(found) = found(ended).filter(|_| was_asked) {
            let (at_us, before) = self.looked_us;
            // Since the look before: what it had said until then was there for that one.
            let had = self.first_within(before, at_us);
            self.hour.looks[found][2] += 1;
            match had {
                Some((said_us, kind)) => {
                    self.hour.looks[found][0] += 1;
                    lines.push(line(found, Some((kind, said_us)), at_us));
                }
                None => self.waits.push_back(Waits { found, at_us }),
            }
        }
        lines.extend(self.waited());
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

    /// What it said first of the pictures after `after_us` and until `until_us`.
    fn first_within(&self, after_us: u64, until_us: u64) -> Option<(u64, Kind)> {
        let within = |at_us: u64| after_us < at_us && at_us <= until_us;
        let said = self.asked.iter().filter(|(at_us, _)| within(*at_us));
        said.min_by_key(|(at_us, _)| *at_us).copied()
    }

    /// Of the looks it had nothing for: those it has said something for since, and those it had long enough for.
    fn waited(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        for Waits { found, at_us } in std::mem::take(&mut self.waits) {
            let until_us = at_us + LATER_US;
            let since = self.first_within(at_us, until_us);
            if since.is_none() && self.given_us.is_none_or(|given| given < until_us) {
                self.waits.push_back(Waits { found, at_us });
                continue;
            }
            self.hour.looks[found][1] += u64::from(since.is_some());
            let said = since.map(|(said_us, kind)| (kind, said_us));
            lines.push(line(found, said, at_us));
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
        let oldest = self.waits.iter().map(|one| one.at_us);
        let wanted_us = oldest.fold(self.looked_us.1, u64::min);
        while self
            .asked
            .front()
            .is_some_and(|(at_us, _)| *at_us <= wanted_us)
        {
            self.asked.pop_front();
        }
    }
}

impl Hour {
    fn told(&self) -> String {
        let looks = (FOUND.iter().zip(&self.looks))
            .map(|(found, [too, later, all])| format!("{found} {too} + {later} of {all}"))
            .collect::<Vec<_>>();
        format!(
            "the room's memory, an hour: it would have asked {} times and told {} back and {} bare without asking; of today's looks it had something as well, + soon after, by what they found: {}; {} \
             pictures, {} times too busy for one, {} views, {} ms each, {} at the most",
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

/// What the journal says of one look whose picture was taken at `at_us`: what it `found`, and what the memory `said`, of which picture.
fn line(found: usize, said: Option<(Kind, u64)>, at_us: u64) -> String {
    let by_the_room = match said {
        Some((kind, said_us)) => {
            let by_s = said_us.abs_diff(at_us) as f64 / 1e6;
            let side = if said_us > at_us { "after" } else { "before" };
            format!("{} {by_s:.1} s {side} its picture", word(kind))
        }
        None => "nothing it doesn't know".to_owned(),
    };
    format!(
        "a look found {}; the room's memory: {by_the_room}",
        FOUND[found]
    )
}

fn word(kind: Kind) -> &'static str {
    match kind {
        Kind::New => "new",
        Kind::Back => "back",
        Kind::Bare => "bare",
    }
}

/// What it found, as its place in [`FOUND`]. None of one that failed.
fn found(ended: &Ended) -> Option<usize> {
    match ended {
        Ended::Same { .. } => Some(5),
        Ended::Failed(_) => None,
        Ended::Written { new: None, .. } => Some(6),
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

        // Until it had time to say something, nobody says that it hadn't.
        let at_us = sees(&mut beside, true, 3);
        beside.is_asked(at_us);
        let told = beside.compares(&finds("moved, the mouse", true, false), at_us);
        assert!(told.is_empty(), "{told:?}");
        let at_us = sees(&mut beside, true, 9);
        beside.is_asked(at_us);
        let first = Ended::Written {
            at_ms: 0,
            text: String::new(),
            new: None,
        };
        let told = beside.compares(&first, at_us);
        assert_eq!(
            told,
            ["a look found moved or changed; the room's memory: nothing it doesn't know"]
        );
        // The cup goes behind that look's picture: said after it.
        let at_us = sees(&mut beside, false, 6);
        beside.is_asked(at_us);
        let told = beside.compares(&Ended::Failed(String::new()), at_us);
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(
            told[0].starts_with("a look found a place for the first time; the room's memory: ")
                && told[0].ends_with(" s after its picture"),
            "{told:?}"
        );
        let looks = beside.hour.looks;
        assert_eq!(
            (looks[0], looks[2], looks[6]),
            ([1, 0, 1], [0, 0, 1], [0, 1, 1])
        );
        // Neither a thing nor who is there: what somebody does has a row of its own.
        assert_eq!(found(&finds("they stretch", false, false)), Some(4));
        // A picture that shows nothing else is asked of nobody, and is no look.
        let told = beside.compares(&Ended::Same { of_ms: 0, at_ms: 0 }, at_us);
        assert!(told.is_empty() && beside.hour.looks == looks, "{told:?}");

        // An hour on it says how much it was, and counts anew.
        let told = beside.compares(&Ended::Failed(String::new()), at_us + SAID_EVERY_US);
        assert!(
            told[0].contains("new 1 + 0 of 1, gone 0 + 0 of 0, moved or changed 0 + 0 of 1"),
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
