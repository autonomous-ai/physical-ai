//! The room's memory ([`crate::room_memory`]) and everybody's own ([`crate::person_memory`]) beside today's looks, on the lamp, asking nobody (the PM on #13392, 1 January, 2:08): what they
//! would have asked, and what today's looks find that they call known, each by itself. An hour among people says more than films. Nothing the lamp does goes by it, and the journal has kinds and numbers alone: no word of a look, no place and no person.
//!
//! They have a thread of their own, as a picture takes them longer than the loop may wait, and are given one a second at the most; are they busy, that one is passed over and counted. Their
//! pictures go as the others do: with a shut camera and with a forget, all of them. What is kept of a person goes as the world has them here no more.
//!
//! Whom a picture is of the world says, by its number for a face. Whoever shows no face, an arm or a back, has none there: they are counted, and nothing is remembered of how they sit.
use crate::another::Grey;
use crate::describe::Ended;
use crate::person_memory::{self, Person, Sits};
use crate::room_memory::{Kind, Room};
use pai_msgs::head_settle::Pose;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::time::Instant;

/// The size the films were counted at.
const HIGH: usize = 96;
const WIDE: usize = 128;
/// The size the lamp's small pictures have, for those of people: theirs is cut out of it.
const LARGE_HIGH: usize = 240;
const LARGE_WIDE: usize = 320;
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
    people: Vec<Them>,
    /// Everybody the world has here now, in the picture or not, each by its number for them.
    here: Vec<String>,
    pose: Option<Pose>,
}

/// Somebody in the picture: the world's number for them, where their face is in view, and where they are, from the left, from the top, how wide, how high, in shares of it.
#[derive(Debug)]
struct Them {
    who: Option<String>,
    /// A body in view with no face on it.
    faceless: bool,
    edges: [f32; 4],
}

/// What the two said of one picture.
struct Said {
    at_us: u64,
    kind: Option<Kind>,
    /// How many were seen for the first time, how many in a way that is new, how many in another they have sat in before, and how many show no face.
    first: u64,
    sits: u64,
    again: u64,
    faceless: u64,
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
    first: u64,
    sits: u64,
    again: u64,
    faceless: u64,
    room: Looks,
    people: Looks,
}

/// Looks of today by what they found ([`FOUND`]): for how many a memory had something as well, for how many it had something soon after, and how many there were.
type Looks = [[u64; 3]; 7];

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

/// A look a memory had nothing for yet: what it found, and when its picture was taken.
struct Waits {
    found: usize,
    at_us: u64,
}

/// What one of the two memories had to ask or to tell, lately, and the looks it may still say something for.
#[derive(Default)]
struct Memory {
    said: VecDeque<(u64, &'static str)>,
    waits: VecDeque<Waits>,
}

/// The memories beside the looks.
#[derive(Default)]
pub struct Beside {
    way: Option<Way>,
    given_us: Option<u64>,
    room: Memory,
    people: Memory,
    /// When a look was last asked, by its picture's time, and the one before it.
    looked_us: (u64, u64),
    /// Whether that look is still under way. What ends without one was asked of nobody: a picture that shows nothing else.
    is_looking: bool,
    hour: Hour,
}

impl Memory {
    /// A look `found` something in the picture taken at `at_us`; the one before it was at `before_us`: what it had said until then was there for that one.
    fn compares(
        &mut self,
        name: &str,
        looks: &mut Looks,
        found: usize,
        (at_us, before_us): (u64, u64),
    ) -> Option<String> {
        looks[found][2] += 1;
        let Some(said) = self.first_within(before_us, at_us) else {
            self.waits.push_back(Waits { found, at_us });
            return None;
        };
        looks[found][0] += 1;
        Some(line(name, found, Some(said), at_us))
    }

    /// What it said first of the pictures after `after_us` and until `until_us`.
    fn first_within(&self, after_us: u64, until_us: u64) -> Option<(u64, &'static str)> {
        let within = |at_us: u64| after_us < at_us && at_us <= until_us;
        let said = self.said.iter().filter(|(at_us, _)| within(*at_us));
        said.min_by_key(|(at_us, _)| *at_us).copied()
    }

    /// Of the looks it had nothing for: those it has said something for since, and those it had long enough for, by the newest picture it was given.
    fn waited(&mut self, name: &str, looks: &mut Looks, given_us: Option<u64>) -> Vec<String> {
        let mut lines = Vec::new();
        for Waits { found, at_us } in std::mem::take(&mut self.waits) {
            let until_us = at_us + LATER_US;
            let since = self.first_within(at_us, until_us);
            if since.is_none() && given_us.is_none_or(|given| given < until_us) {
                self.waits.push_back(Waits { found, at_us });
                continue;
            }
            looks[found][1] += u64::from(since.is_some());
            lines.push(line(name, found, since, at_us));
        }
        lines
    }

    /// Lets go of what no look can be held against any more.
    fn forgets(&mut self, before_us: u64) {
        let oldest = self.waits.iter().map(|one| one.at_us);
        let wanted_us = oldest.fold(before_us, u64::min);
        self.said.retain(|(at_us, _)| *at_us > wanted_us);
    }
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
            here: numbers(world),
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
        (self.room, self.people) = (Memory::default(), Memory::default());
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
            let (at, hour) = (self.looked_us, &mut self.hour);
            lines.extend(self.room.compares(ROOM, &mut hour.room, found, at));
            lines.extend(self.people.compares(PEOPLE, &mut hour.people, found, at));
        }
        let (given_us, hour) = (self.given_us, &mut self.hour);
        lines.extend(self.room.waited(ROOM, &mut hour.room, given_us));
        lines.extend(self.people.waited(PEOPLE, &mut hour.people, given_us));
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
            hour.first += said.first;
            hour.sits += said.sits;
            hour.again += said.again;
            hour.faceless += said.faceless;
            let words = [
                (said.sits, "new"),
                (said.first, "first"),
                (said.again, "back"),
            ];
            if let Some((_, word)) = words.into_iter().find(|(many, _)| *many > 0) {
                self.people.said.push_back((said.at_us, word));
            }
            let Some(kind) = said.kind else {
                continue;
            };
            match kind {
                Kind::New => hour.new += 1,
                Kind::Back => hour.back += 1,
                Kind::Bare => hour.bare += 1,
            }
            self.room.said.push_back((said.at_us, word(kind)));
        }
        self.room.forgets(self.looked_us.1);
        self.people.forgets(self.looked_us.1);
    }
}

impl Hour {
    fn told(&self) -> String {
        let looks = |looks: &Looks| {
            let kinds = FOUND.iter().zip(looks);
            let kinds =
                kinds.map(|(found, [too, later, all])| format!("{found} {too} + {later} of {all}"));
            kinds.collect::<Vec<_>>().join(", ")
        };
        format!(
            "beside the looks, an hour, each with how many of today's looks it had something for as well, + soon after, by what they found. The room's memory would have asked {} times and told {} \
             back and {} bare without asking: {}. The people's saw {} for the first time, {} times somebody in a way that was new and {} times in another they had sat in before, and {} times somebody without a face: {}. {} pictures, {} \
             times too busy for one, {} views, {} ms each, {} at the most",
            self.new,
            self.back,
            self.bare,
            looks(&self.room),
            self.first,
            self.sits,
            self.again,
            self.faceless,
            looks(&self.people),
            self.pictures,
            self.busy,
            self.views,
            self.took_us / self.pictures.max(1) / 1_000,
            self.longest_us / 1_000
        )
    }
}

/// The two, as the journal calls them.
const ROOM: &str = "the room's memory";
const PEOPLE: &str = "the people's";

/// What the journal says of one look whose picture was taken at `at_us`: what it `found`, and what the memory of that `name` `said`, of which picture.
fn line(name: &str, found: usize, said: Option<(u64, &str)>, at_us: u64) -> String {
    let memory = match said {
        Some((said_us, word)) => {
            let by_s = said_us.abs_diff(at_us) as f64 / 1e6;
            let side = if said_us > at_us { "after" } else { "before" };
            format!("{word} {by_s:.1} s {side} its picture")
        }
        None => "nothing it doesn't know".to_owned(),
    };
    format!("a look found {}; {name}: {memory}", FOUND[found])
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

/// How each one here has sat, by the world's number for them.
#[derive(Default)]
struct Everybody(HashMap<String, Person>);

impl Everybody {
    /// How many are seen for the first time, how many in a way that is new, how many in another they have sat in before, and how many show no face.
    fn sees(&mut self, picture: &Picture, points: &[u8]) -> [u64; 4] {
        self.0.retain(|who, _| picture.here.contains(who));
        let mut said = [0; 4];
        for them in &picture.people {
            said[3] += u64::from(them.faceless);
            let Some(who) = &them.who else {
                continue;
            };
            let theirs = person_memory::cut(points, LARGE_HIGH, LARGE_WIDE, them.edges);
            let [_, _, wide, high] = them.edges;
            let person = self.0.entry(who.clone()).or_default();
            match person.sees(picture.at_us, &theirs, high / wide.max(f32::EPSILON)) {
                Some(Sits::First) => said[0] += 1,
                Some(Sits::New) => said[1] += 1,
                Some(Sits::Back) => said[2] += 1,
                None => {}
            }
        }
        said
    }
}

/// Their thread, until the way to it is gone.
fn begins() -> Way {
    let (give, given) = sync_channel::<Picture>(1);
    let (say, said) = sync_channel(64);
    let serve = move || {
        let (mut room, mut everybody) = (Room::new(HIGH, WIDE), Everybody::default());
        while let Ok(picture) = given.recv() {
            let began = Instant::now();
            let spot = Grey::points(&picture.jpeg, HIGH, WIDE).and_then(|points| {
                let people: Vec<_> = picture.people.iter().map(|them| them.edges).collect();
                room.sees(picture.at_us, &points, &people, picture.pose)
            });
            let points = Grey::points(&picture.jpeg, LARGE_HIGH, LARGE_WIDE);
            let sits = points.map(|points| everybody.sees(&picture, &points));
            let [first, sits, again, faceless] = sits.unwrap_or_default();
            let said = Said {
                at_us: picture.at_us,
                kind: spot.map(|spot| spot.kind),
                first,
                sits,
                again,
                faceless,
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

/// The world's numbers for all it has here.
fn numbers(world: &Value) -> Vec<String> {
    let people = world["people"].as_array().into_iter().flatten();
    people
        .filter_map(|one| one["track"].as_str().map(str::to_owned))
        .collect()
}

/// The world's number for the face the eyes have as `id`: who only looked down for a moment has another id, and the same number.
fn number(world: &Value, id: &str) -> Option<String> {
    let mut people = world["people"].as_array()?.iter();
    let has = |one: &&Value| {
        let ids = one["ids"].as_array().into_iter().flatten();
        one["track"] == id || ids.into_iter().any(|one| one == id)
    };
    people.find(has)?["track"].as_str().map(str::to_owned)
}

/// Where the eyes have somebody in the picture taken at `at_us`: about each face what a body below it takes, down to the picture's edge; and the points of a body, where no face is on it.
fn people(world: &Value, at_us: u64) -> Vec<Them> {
    let signals = &world["signals"];
    let lately = |said: &Value| {
        let said_us = said["at_us"].as_u64();
        said_us.is_some_and(|said_us| said_us.abs_diff(at_us) <= SEEN_US)
    };
    let share = |value: &Value| value.as_f64().map(|value| value as f32);
    // Only as far as the picture goes.
    let within = |[left, top, right, low]: [f32; 4]| {
        let [left, top, right, low] = [left, top, right, low].map(|at| at.clamp(0.0, 1.0));
        [left, top, right - left, low - top]
    };
    let mut all: Vec<Them> = Vec::new();
    let faces = (signals["faces"]["faces"].as_array()).filter(|_| lately(&signals["faces"]));
    for face in faces.into_iter().flatten() {
        let edges = ["xmin", "ymin", "xmax", "ymax"].map(|edge| share(&face[edge]));
        if let [Some(left), Some(top), Some(right), Some(low)] = edges {
            let (wide, high) = (right - left, low - top);
            all.push(Them {
                who: face["id"].as_str().and_then(|id| number(world, id)),
                faceless: false,
                edges: within([left - wide, top - high / 2.0, right + wide, 1.0]),
            });
        }
    }
    let points = (signals["body"]["keypoints"].as_array()).filter(|_| lately(&signals["body"]));
    let points: Vec<_> = (points.into_iter().flatten())
        .filter(|point| share(&point["score"]).is_some_and(|score| score >= 0.3))
        .filter_map(|point| Some((share(&point["x"])?, share(&point["y"])?)))
        .collect();
    if points.len() > 1 {
        let least = |of: fn(&(f32, f32)) -> f32| points.iter().map(of).fold(1.0, f32::min);
        let most = |of: fn(&(f32, f32)) -> f32| points.iter().map(of).fold(0.0, f32::max);
        let (left, right) = (least(|at| at.0), most(|at| at.0));
        let edges = within([left, least(|at| at.1), right, most(|at| at.1)]);
        let middle = (left + right) / 2.0;
        let has_a_face = all.iter().any(|them| {
            let [from, _, wide, _] = them.edges;
            (from..from + wide).contains(&middle)
        });
        // Below a face it is theirs, and the room only wants to know where somebody is.
        all.push(Them {
            who: None,
            faceless: !has_a_face,
            edges,
        });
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

    /// Gives it a picture a second, and its thread is done with one before the next comes.
    fn sees(beside: &mut Beside, second: &mut u64, jpeg: &[u8], world: &Value, times: u64) -> u64 {
        for _ in 0..times {
            beside.sees(*second * S, jpeg, None, world);
            let until = Instant::now() + Duration::from_secs(20);
            let all = beside.hour.took_us;
            while beside.hour.took_us == all && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(2));
                beside.hears();
            }
            *second += 1;
        }
        *second * S
    }

    /// Only what is said of that one of the two.
    fn of(name: &str, told: Vec<String>) -> Vec<String> {
        let mut told = told;
        told.retain(|line| line.contains(name));
        told
    }

    /// It sees a desk, a cup comes, a look finds it: the memory had asked as well. Nothing comes, and a look finds something all the same: it hadn't.
    #[test]
    fn what_a_look_finds_is_held_against_the_memory() {
        let (mut beside, mut second, nobody) = (Beside::default(), 1, json!({}));
        let picture = |cup: bool| crate::both::tests::office((0, 0), false, cup.then_some(40));
        let (empty, cup) = (picture(false), picture(true));
        beside.is_asked(1);
        let at_us = sees(&mut beside, &mut second, &empty, &nobody, 4);
        beside.is_asked(at_us);
        let at_us = sees(&mut beside, &mut second, &cup, &nobody, 6);
        beside.is_asked(at_us);
        let told = of(
            ROOM,
            beside.compares(&finds("new, a cup, at the left", true, false), at_us),
        );
        assert!(
            told[0].starts_with("a look found new; the room's memory: new "),
            "{told:?}"
        );
        assert!(!told[0].contains("cup"), "no word of a look");

        // Until it had time to say something, nobody says that it hadn't.
        let at_us = sees(&mut beside, &mut second, &cup, &nobody, 3);
        beside.is_asked(at_us);
        let told = beside.compares(&finds("moved, the mouse", true, false), at_us);
        assert_eq!(of(ROOM, told), Vec::<String>::new());
        let at_us = sees(&mut beside, &mut second, &cup, &nobody, 9);
        beside.is_asked(at_us);
        let first = Ended::Written {
            at_ms: 0,
            text: String::new(),
            new: None,
        };
        let told = of(ROOM, beside.compares(&first, at_us));
        assert_eq!(
            told,
            ["a look found moved or changed; the room's memory: nothing it doesn't know"]
        );
        // The cup goes behind that look's picture: said after it.
        let at_us = sees(&mut beside, &mut second, &empty, &nobody, 6);
        beside.is_asked(at_us);
        let told = of(ROOM, beside.compares(&Ended::Failed(String::new()), at_us));
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(
            told[0].starts_with("a look found a place for the first time; the room's memory: ")
                && told[0].ends_with(" s after its picture"),
            "{told:?}"
        );
        let looks = beside.hour.room;
        assert_eq!(
            (looks[0], looks[2], looks[6]),
            ([1, 0, 1], [0, 0, 1], [0, 1, 1])
        );
        // A picture that shows nothing else is asked of nobody, and is no look.
        let told = beside.compares(&Ended::Same { of_ms: 0, at_ms: 0 }, at_us);
        assert!(told.is_empty() && beside.hour.room == looks, "{told:?}");

        // An hour on it says how much it was, and counts anew.
        let told = beside.compares(&Ended::Failed(String::new()), at_us + SAID_EVERY_US);
        let sum = told.last().unwrap();
        assert!(
            sum.contains("new 1 + 0 of 1, gone 0 + 0 of 0, moved or changed 0 + 0 of 1"),
            "{told:?}"
        );
        assert_eq!(beside.hour.pictures, 0);
        beside.let_go();
        assert!(
            beside.way.is_none() && beside.room.said.is_empty() && beside.room.waits.is_empty()
        );
    }

    /// Somebody at the desk sits otherwise, and a look finds what they do: theirs had it. A new number for the same face is nobody new, and who isn't here any more is forgotten.
    #[test]
    fn how_somebody_sits_is_held_against_what_a_look_says_they_do() {
        // Their face in the middle of the picture, as `track` has it; what is below it is another once they sit otherwise.
        let world = |second: u64, id: &str| {
            json!({
                "people": [{"track": "f1", "ids": ["f1", "f4"]}],
                "signals": {"faces": {"at_us": second * S, "faces": [{"id": id, "xmin": 0.4, "ymin": 0.2, "xmax": 0.6, "ymax": 0.5}]}},
            })
        };
        let (mut beside, mut second) = (Beside::default(), 1);
        let (one, other) = (
            crate::both::tests::office((0, 0), false, None),
            crate::both::tests::office((0, 0), false, Some(130)),
        );
        let mut goes = |beside: &mut Beside, jpeg: &[u8], id: &str, times: u64| {
            let mut at_us = 0;
            for _ in 0..times {
                let now = world(second, id);
                at_us = sees(beside, &mut second, jpeg, &now, 1);
            }
            at_us
        };
        let at_us = goes(&mut beside, &one, "f1", 4);
        beside.is_asked(1);
        beside.is_asked(at_us);
        goes(&mut beside, &one, "f4", 4);
        assert_eq!(
            (beside.hour.first, beside.hour.sits),
            (1, 0),
            "the same one by another number"
        );
        let at_us = goes(&mut beside, &other, "f4", 6);
        beside.is_asked(at_us);
        let told = of(
            PEOPLE,
            beside.compares(&finds("they drink now", false, false), at_us),
        );
        assert_eq!(
            (beside.hour.first, beside.hour.sits, beside.hour.faceless),
            (1, 1, 0)
        );
        assert!(
            told.len() == 1
                && told[0].starts_with("a look found what somebody does; the people's: new "),
            "{told:?}"
        );
        assert_eq!(beside.hour.people[4], [1, 0, 1]);

        let picture = |here: &[&str]| Picture {
            at_us: S,
            jpeg: Vec::new(),
            people: Vec::new(),
            here: here.iter().map(|who| (*who).to_owned()).collect(),
            pose: None,
        };
        let mut everybody = Everybody::default();
        everybody.0.insert("f1".into(), Person::default());
        everybody.sees(&picture(&["f1", "f2"]), &[]);
        assert_eq!(everybody.0.len(), 1, "here, if not in the picture");
        everybody.sees(&picture(&["f2"]), &[]);
        assert!(everybody.0.is_empty());
    }

    #[test]
    fn who_is_in_the_picture_the_eyes_say() {
        let world = json!({
            "people": [{"track": "f0", "ids": ["f0", "f1"]}],
            "signals": {
                "faces": {"at_us": 5 * S, "faces": [
                    {"id": "f1", "xmin": 0.4, "ymin": 0.2, "xmax": 0.5, "ymax": 0.4},
                    {"id": "f9", "xmin": 0.0, "ymin": 0.0, "xmax": 0.1, "ymax": 0.2}]},
                "body": {"at_us": 5 * S, "score": 0.8, "keypoints": [
                    {"x": 0.7, "y": 0.5, "score": 0.9}, {"x": 0.9, "y": 0.8, "score": 0.9}, {"x": 0.1, "y": 0.1, "score": 0.1}]},
            },
        });
        let there = people(&world, 6 * S);
        let near = |one: [f32; 4], other: [f32; 4]| {
            one.iter().zip(other).all(|(a, b)| (a - b).abs() < 1e-3)
        };
        assert_eq!(there.len(), 3);
        assert_eq!(there[0].who.as_deref(), Some("f0"), "by the world's number");
        assert!(near(there[0].edges, [0.3, 0.1, 0.3, 0.9]), "{there:?}");
        // Not past the picture's edge; and nobody's by a face the world has no number for.
        assert!(
            near(there[1].edges, [0.0, 0.0, 0.2, 1.0])
                && there[1].who.is_none()
                && !there[1].faceless
        );
        assert!(
            near(there[2].edges, [0.7, 0.5, 0.2, 0.3]) && there[2].faceless,
            "{there:?}"
        );
        assert_eq!(numbers(&world), ["f0"]);
        assert!(people(&world, 20 * S).is_empty(), "long ago");
        assert!(people(&Value::Null, 0).is_empty());
    }
}
