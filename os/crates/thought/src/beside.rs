//! The room's memory ([`crate::room_memory`]) and everybody's own ([`crate::person_memory`]) beside today's looks, on the lamp, asking nobody (the PM on #13392, 1 January, 2:08): what they
//! would have asked, and what today's looks find that they call known, each by itself. An hour among people says more than films. Two things go by it ([`Beside::saw_it_too`], and with nobody here whether there is anything to look at, [`Beside::saw_a_spot`]), and the journal has kinds and numbers alone: no word of a look, no place and no person.
//!
//! They have a thread of their own, as a picture takes them longer than the loop may wait, and are given one a second at the most; are they busy, that one is passed over and counted. Their
//! pictures go as the others do: with a shut camera and with a forget, all of them. What is kept of the people goes as nobody is here any more.
//!
//! Whom a picture is of the world says, by the name of their visit: it is the same through a look aside, and another once they were away. Whoever shows no face, an arm or a back, has none there: they are counted, and nothing is remembered of how they sit.
use crate::another::Grey;
use crate::describe::Ended;
use crate::one_spot;
use crate::person_memory::{self, Person, Sits};
use crate::room_memory::{Kind, Room, Spot};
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
/// The most people it keeps the ways of; who hasn't been seen for longest goes first.
const PEOPLE_KEPT: usize = 8;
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
    /// Nobody is here any more, by the world, and nobody's face is in view.
    is_nobody: bool,
    pose: Option<Pose>,
}

/// Somebody in the picture: the name of their visit, where their face is in view, and where they are, from the left, from the top, how wide, how high, in shares of it.
#[derive(Debug)]
struct Them {
    who: Option<String>,
    /// A body in view with no face on it, or a face the world has no visit for yet: nothing is remembered of them.
    faceless: bool,
    edges: [f32; 4],
}

/// What the two said of one picture.
struct Said {
    at_us: u64,
    kind: Option<Kind>,
    /// What of it could be asked with the spot alone.
    alone: Option<Alone>,
    /// How many were seen for the first time, how many in a way that is new, how many in another they have sat in before, and how many show no face.
    first: u64,
    sits: u64,
    again: u64,
    faceless: u64,
    /// The picture was too small to cut people out of it.
    is_small: bool,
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
    small: u64,
    /// Of the new ones of the room's memory and of those that are back, each by itself: how many could be asked with the spot alone and beside what ([`Alone`], in its order), and how many not.
    /// Where nothing was ever known is in neither.
    alone: [[u64; 5]; 2],
    room: Looks,
    people: Looks,
}

/// Looks of today by what they found ([`FOUND`]): for how many a memory had something as well, for how many it had something soon after, how many there were, and of how many of
/// the first two it only saw somebody for the first time: a memory that begins anew all the time always has something.
type Looks = [[u64; 4]; 7];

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
    /// Whether a thing is gone or stands elsewhere.
    moved: bool,
    at_us: u64,
}

/// What one of the two memories had to ask or to tell, lately, and the looks it may still say something for.
#[derive(Default)]
struct Memory {
    said: VecDeque<(u64, &'static str)>,
    waits: VecDeque<Waits>,
    /// A look has found a thing gone or moved, and this one had something then too.
    saw_it_too: bool,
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
    /// What it had to say of a look between two looks, for the journal with the next.
    lines: Vec<String>,
    /// The newest picture the room's memory has answered for, and the newest in which it saw something it doesn't know.
    heard_us: Option<u64>,
    spot_us: u64,
    hour: Hour,
}

impl Memory {
    /// A look `found` something in the picture taken at `at_us`; the one before it was at `before_us`: what it had said until then was there for that one.
    fn compares(
        &mut self,
        name: &str,
        looks: &mut Looks,
        (found, moved): (usize, bool),
        (at_us, before_us): (u64, u64),
    ) -> Option<String> {
        looks[found][2] += 1;
        let Some(said) = self.first_within(before_us, at_us) else {
            self.waits.push_back(Waits {
                found,
                moved,
                at_us,
            });
            return None;
        };
        self.saw_it_too |= moved;
        looks[found][0] += 1;
        looks[found][3] += u64::from(said.1 == FIRST);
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
        for one in std::mem::take(&mut self.waits) {
            let (found, at_us) = (one.found, one.at_us);
            let until_us = at_us + LATER_US;
            let since = self.first_within(at_us, until_us);
            if since.is_none() && given_us.is_none_or(|given| given < until_us) {
                self.waits.push_back(one);
                continue;
            }
            self.saw_it_too |= one.moved && since.is_some();
            looks[found][1] += u64::from(since.is_some());
            looks[found][3] += u64::from(since.is_some_and(|(_, word)| word == FIRST));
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
            is_nobody: world["here"]["someone"] == false
                && world["people"].as_array().is_none_or(Vec::is_empty),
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
        (self.heard_us, self.spot_us) = (None, 0);
        (self.room, self.people) = (Memory::default(), Memory::default());
        self.lines.clear();
        self.is_looking = false;
    }

    /// Whether a look has found a thing gone or moved, and the room's memory saw something there as well, before it or up to [`LATER_US`] after: once for each. By the look's word alone it
    /// was 69 an hour, most of them its own head's doing (the PM on #13392, 1 January). It only ever brings a thought forward: what the memory doesn't know is told with the next.
    pub fn saw_it_too(&mut self) -> bool {
        self.hears();
        let lines = (self.room).waited(ROOM, &mut self.hour.room, self.given_us);
        self.lines.extend(lines);
        std::mem::take(&mut self.room.saw_it_too)
    }

    /// When the room's memory last saw something it doesn't know, or that is back or bare: 0 if never. None where it has answered for no picture of the last [`LATER_US`] before `at_us`: its thread
    /// is gone, or hasn't come to it, and that it says nothing then isn't that nothing is there.
    pub fn saw_a_spot(&mut self, at_us: u64) -> Option<u64> {
        self.hears();
        (self.heard_us)
            .filter(|heard| at_us.saturating_sub(*heard) <= LATER_US)
            .map(|_| self.spot_us)
    }

    /// A look is asked of the picture taken at `at_us`.
    pub fn is_asked(&mut self, at_us: u64) {
        self.looked_us = (at_us, self.looked_us.0);
        self.is_looking = true;
    }

    /// The look has `ended`, by its answer. What to say of it in the journal, and once an hour of all.
    pub fn compares(&mut self, ended: &Ended, now_us: u64) -> Vec<String> {
        self.hears();
        let mut lines = std::mem::take(&mut self.lines);
        let was_asked = std::mem::take(&mut self.is_looking);
        if let Some(found) = found(ended).filter(|_| was_asked) {
            let (at, hour) = (self.looked_us, &mut self.hour);
            let found = (found, has_moved(ended));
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
            hour.small += u64::from(said.is_small);
            let words = [
                (said.sits, "new"),
                (said.first, FIRST),
                (said.again, "back"),
            ];
            if let Some((_, word)) = words.into_iter().find(|(many, _)| *many > 0) {
                self.people.said.push_back((said.at_us, word));
            }
            self.heard_us = Some(said.at_us);
            let Some(kind) = said.kind else {
                continue;
            };
            self.spot_us = said.at_us;
            match kind {
                Kind::New => hour.new += 1,
                Kind::Back => hour.back += 1,
                Kind::Bare => hour.bare += 1,
            }
            let row = [Kind::New, Kind::Back].iter().position(|of| *of == kind);
            if let (Some(row), Some(alone)) = (row, said.alone) {
                hour.alone[row][alone as usize] += 1;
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
            let kinds = kinds.map(|(found, [too, later, all, first])| {
                let by = if *first > 0 {
                    format!(" ({first} by a first only)")
                } else {
                    String::new()
                };
                format!("{found} {too} + {later} of {all}{by}")
            });
            kinds.collect::<Vec<_>>().join(", ")
        };
        let alone = |[since, empty, older, somebody, none]: [u64; 5]| {
            let asked = since + empty + older;
            let all = asked + somebody + none;
            format!(
                "{asked} of {all} could be asked ({since} beside a picture from since somebody here came, {empty} from an empty place, {older} from before, {somebody} not for somebody in the picture from before, {none} for want of one)"
            )
        };
        format!(
            "beside the looks, an hour, each with how many of today's looks it had something for as well, + soon after, by what they found. The room's memory would have asked {} times and told {} \
             back and {} bare without asking; at places it knew, with that spot alone: of the new ones {}, of those that are back {}: {}. The people's saw {} for the first time, {} times somebody in a way that was new and {} times in another they had sat in before, and {} times somebody without a face or a visit, and {} pictures were too small for it: {}. {} pictures, {} \
             times too busy for one, {} views, {} ms each, {} at the most",
            self.new,
            self.back,
            self.bare,
            alone(self.alone[0]),
            alone(self.alone[1]),
            looks(&self.room),
            self.first,
            self.sits,
            self.again,
            self.faceless,
            self.small,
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
/// What it says of somebody it sees for the first time.
const FIRST: &str = "first";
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
            Some(match first_word(&new.what).as_str() {
                "new" => 0,
                "gone" => 1,
                _ => 2,
            })
        }
        Ended::Written { new: Some(new), .. } if new.who => Some(3),
        Ended::Written { .. } => Some(4),
    }
}

/// Whether it found that a thing is gone or stands elsewhere, also behind another find in the same line ("changed, the screen; moved, the cup"). One that only reads otherwise, a screen with
/// another page, is none: a friend beside them doesn't look up at each page.
/// Nor one that its own head may have moved, by looking from elsewhere ([`New::stood`](crate::describe::New::stood)): with somebody moving in the picture the memory had something for 69 of 100 looks that found nothing (Radio on #13392, 1 January).
fn has_moved(ended: &Ended) -> bool {
    let is = |part: &str| ["gone", "moved"].contains(&first_word(part).as_str());
    matches!(ended, Ended::Written { new: Some(new), .. } if new.thing && new.stood && new.what.split(';').any(is))
}

fn first_word(what: &str) -> String {
    let mut words = what.split(|c: char| !c.is_alphanumeric());
    let first = words.find(|word| !word.is_empty());
    first.unwrap_or_default().to_ascii_lowercase()
}

/// How each one here has sat, by the name of their visit, and when they were last seen.
#[derive(Default)]
struct Everybody(HashMap<String, (u64, Person)>);

impl Everybody {
    /// How many are seen for the first time, how many in a way that is new, how many in another they have sat in before, and how many show no face.
    fn sees(&mut self, picture: &Picture, points: &[u8]) -> [u64; 4] {
        if picture.is_nobody {
            self.0.clear();
        }
        let mut said = [0; 4];
        for them in &picture.people {
            said[3] += u64::from(them.faceless);
            let Some(who) = &them.who else {
                continue;
            };
            let theirs = person_memory::cut(points, LARGE_HIGH, LARGE_WIDE, them.edges);
            let [_, _, wide, high] = them.edges;
            let (seen_us, person) = self.0.entry(who.clone()).or_default();
            *seen_us = picture.at_us;
            match person.sees(picture.at_us, &theirs, high / wide.max(f32::EPSILON)) {
                Some(Sits::First) => said[0] += 1,
                Some(Sits::New) => said[1] += 1,
                Some(Sits::Back) => said[2] += 1,
                None => {}
            }
        }
        while self.0.len() > PEOPLE_KEPT {
            let longest = self.0.iter().min_by_key(|(_, (seen_us, _))| *seen_us);
            let Some(who) = longest.map(|(who, _)| who.clone()) else {
                break;
            };
            self.0.remove(&who);
        }
        said
    }
}

/// Whether what the room's memory saw at a place it knew could be asked with that spot alone ([`one_spot`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Alone {
    /// Beside a picture from since somebody who is in the newest one came: nobody who left before that is in it, whether the eyes had noticed them or not.
    Since,
    /// Beside one from while the world had nobody at the lamp: whoever sat far back may be in it unnoticed (core-loop-m2 on #13392).
    Empty,
    /// Beside an older one with somebody at the lamp, in which the eyes had noticed nobody who isn't here any more.
    Older,
    /// Each picture from before has somebody in it who may be somebody else than whoever is here now.
    SomebodyElse,
    /// No picture shows all of it as it was.
    NoBefore,
}

/// The pictures themselves of the views the room's memory has, by when they were taken, each with whoever was in it: by the name of their visit, none where the world had none. They go with the
/// room: with a shut camera, with a forget and with its thread.
#[derive(Default)]
struct Kept(HashMap<u64, Of>);

/// A view's picture, who was in it, and whether the world had nobody at the lamp then.
struct Of {
    jpeg: Vec<u8>,
    who: Vec<Option<String>>,
    is_nobody: bool,
}

impl Kept {
    /// The newest picture, if the room took it for a view; and only those it still has.
    fn keeps(&mut self, picture: &Picture, room: &Room) {
        let who = picture.people.iter().map(|them| them.who.clone());
        let now = Of {
            jpeg: picture.jpeg.clone(),
            who: who.collect(),
            is_nobody: picture.is_nobody,
        };
        self.0.insert(picture.at_us, now);
        self.0.retain(|at_us, _| room.remembers(*at_us));
    }

    /// Whether the question of this spot alone can be put together. No picture of one person goes to the model beside one of somebody else: the room is remembered for hours, and whoever was in it
    /// then may have left. So one from before counts only if all who are in it are in the newest one too, by their visits; with somebody in it of whom the world has no visit it doesn't.
    fn asks(&self, picture: &Picture, spot: &Spot) -> Option<Alone> {
        // What is bare is told, and nobody is asked.
        if spot.place.is_none() || spot.kind == Kind::Bare {
            return None;
        }
        let is_here = |who: &Option<String>| {
            who.is_some() && picture.people.iter().any(|them| them.who == *who)
        };
        let came = picture
            .people
            .iter()
            .filter_map(|them| came_us(them.who.as_deref()?));
        let came_us = came.min();
        let mut alone = Alone::NoBefore;
        for was in &spot.was {
            let Some(of) = self.0.get(&was.at_us) else {
                continue;
            };
            let by = if !of.who.iter().all(is_here) {
                Alone::SomebodyElse
            } else if came_us.is_some_and(|came_us| came_us <= was.at_us) {
                Alone::Since
            } else if of.is_nobody {
                Alone::Empty
            } else {
                Alone::Older
            };
            // The best of them, and of those alike the newest.
            if by >= alone {
                continue;
            }
            let apart_us = picture.at_us.saturating_sub(was.at_us);
            let both = [of.jpeg.as_slice(), &picture.jpeg];
            if by == Alone::SomebodyElse
                || one_spot::asks(both, was.aside, &spot.points, WIDE, apart_us).is_some()
            {
                alone = by;
            }
        }
        Some(alone)
    }
}

/// When a visit began, by its name (`visit-<when>-<id>`, contract 0.481).
fn came_us(visit: &str) -> Option<u64> {
    let (since, _) = visit.strip_prefix("visit-")?.split_once('-')?;
    since.parse().ok()
}

/// Their thread, until the way to it is gone.
fn begins() -> Way {
    let (give, given) = sync_channel::<Picture>(1);
    let (say, said) = sync_channel(64);
    let serve = move || {
        let (mut room, mut everybody) = (Room::new(HIGH, WIDE), Everybody::default());
        let mut kept = Kept::default();
        while let Ok(picture) = given.recv() {
            let began = Instant::now();
            let spot = Grey::points(&picture.jpeg, HIGH, WIDE).and_then(|points| {
                let people: Vec<_> = picture.people.iter().map(|them| them.edges).collect();
                room.sees(picture.at_us, &points, &people, picture.pose)
            });
            let alone = spot.as_ref().and_then(|spot| kept.asks(&picture, spot));
            kept.keeps(&picture, &room);
            let points = Grey::points(&picture.jpeg, LARGE_HIGH, LARGE_WIDE);
            let is_small = points.is_none();
            let sits = points.map(|points| everybody.sees(&picture, &points));
            let [first, sits, again, faceless] = sits.unwrap_or_default();
            let said = Said {
                at_us: picture.at_us,
                kind: spot.map(|spot| spot.kind),
                alone,
                first,
                sits,
                again,
                faceless,
                is_small,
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

/// The name of the visit of whoever has the face the eyes have as `id`. By `track` whoever comes just after another was lost could go on as them.
fn visit(world: &Value, id: &str) -> Option<String> {
    let mut people = world["people"].as_array()?.iter();
    let has = |one: &&Value| {
        let ids = one["ids"].as_array().into_iter().flatten();
        one["track"] == id || ids.into_iter().any(|one| one == id)
    };
    people.find(has)?["visit"]["id"].as_str().map(str::to_owned)
}

/// Where somebody is in the picture taken at `at_us`, from the left, from the top, how wide, how high, in shares of it: as far as the eyes have a face or a body of them.
pub fn boxes(world: &Value, at_us: u64) -> Vec<[f32; 4]> {
    let all = people(world, at_us).into_iter();
    all.map(|them| them.edges).collect()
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
            let who = face["id"].as_str().and_then(|id| visit(world, id));
            all.push(Them {
                faceless: who.is_none(),
                who,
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
                first: false,
                stood: true,
                who,
                anybody: false,
                others: false,
                known: false,
                twice: false,
                near: false,
                at_us: 0,
                within_us: 0,
                forgot_us: 0,
            }),
        }
    }

    /// What the room's memory has seen is known by its picture, and where it hasn't answered lately nobody takes its silence for a word.
    #[test]
    fn a_memory_that_has_not_answered_has_not_said_that_nothing_is_there() {
        let (mut beside, mut second, nobody) = (Beside::default(), 1, json!({}));
        let picture = |cup: bool| crate::both::tests::office((0, 0), false, cup.then_some(40));
        assert_eq!(beside.saw_a_spot(S), None, "it has seen nothing yet");
        let at_us = sees(&mut beside, &mut second, &picture(false), &nobody, 4);
        let first = beside.saw_a_spot(at_us).unwrap();
        assert!(first < at_us - S, "the room itself, and then nothing");
        let came_us = at_us;
        let at_us = sees(&mut beside, &mut second, &picture(true), &nobody, 6);
        let cup = beside.saw_a_spot(at_us).unwrap();
        assert!((came_us..at_us).contains(&cup), "{cup}");
        assert_eq!(
            beside.saw_a_spot(at_us + LATER_US),
            None,
            "its thread is behind"
        );
        beside.let_go();
        assert_eq!(beside.saw_a_spot(at_us), None);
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
            ([1, 0, 1, 0], [0, 0, 1, 0], [0, 1, 1, 0])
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
        // The cup came where it had seen the desk before, and went: each could be asked with that spot alone, and is counted by itself.
        let alone = "of the new ones 1 of 1 could be asked (0 beside a picture from since somebody here came, 0 from an empty place, 1 from before, 0 not for somebody in the picture from before, 0 for want of one), of those that are back 1 of 1 could be asked";
        assert!(sum.contains(alone), "{sum}");
        assert_eq!(beside.hour.pictures, 0);
        beside.let_go();
        assert!(
            beside.way.is_none() && beside.room.said.is_empty() && beside.room.waits.is_empty()
        );
    }

    /// Somebody takes the cup away, and today's look says so before the memory can, as a spot has to lie still first: it's said a moment later, once, and with no other look between. Not where
    /// the look says that something is "changed", nor where the memory saw nothing.
    #[test]
    fn a_moved_thing_that_the_memory_saw_too_is_said_once() {
        let picture = |cup: bool| crate::both::tests::office((0, 0), false, cup.then_some(40));
        let (empty, cup, nobody) = (picture(false), picture(true), json!({}));
        for (what, then, stood, both) in [
            ("gone, the cup", &empty, true, 1),
            ("moved, the cup", &empty, true, 1),
            // Its own head looked from elsewhere.
            ("moved, the cup", &empty, false, 0),
            ("changed, the screen; moved, the cup", &empty, true, 1),
            ("changed, the screen", &empty, true, 0),
            ("moved, the cup", &cup, true, 0),
        ] {
            let (mut beside, mut second) = (Beside::default(), 1);
            beside.is_asked(1);
            let at_us = sees(&mut beside, &mut second, &cup, &nobody, 4);
            beside.is_asked(at_us);
            beside.compares(&Ended::Same { of_ms: 0, at_ms: 0 }, at_us);
            let at_us = sees(&mut beside, &mut second, then, &nobody, 1) - S;
            beside.is_asked(at_us);
            let mut found = finds(what, true, false);
            if let Ended::Written { new: Some(new), .. } = &mut found {
                new.stood = stood;
            }
            beside.compares(&found, at_us);
            assert!(!beside.saw_it_too(), "{what}: too early for the memory");
            let mut said = 0;
            for _ in 0..12 {
                sees(&mut beside, &mut second, then, &nobody, 1);
                said += u32::from(beside.saw_it_too());
            }
            assert_eq!(said, both, "{what}");
            let line = beside.compares(&Ended::Failed(String::new()), second * S);
            assert_eq!(of(ROOM, line).len(), 1, "the journal still has it");
        }
    }

    /// Somebody at the desk sits otherwise, and a look finds what they do: theirs had it. A new number for the same face is nobody new, and who isn't here any more is forgotten.
    #[test]
    fn how_somebody_sits_is_held_against_what_a_look_says_they_do() {
        // Their face in the middle of the picture, as `track` has it; what is below it is another once they sit otherwise.
        // No id: their face is lost for a moment, and the world has nobody in view.
        let world = |second: u64, id: &str| match id {
            "" => {
                json!({"people": [], "here": {"someone": true}, "signals": {"faces": {"at_us": second * S, "faces": []}}})
            }
            id => json!({
                "people": [{"track": "f1", "ids": ["f1", "f4"], "visit": {"id": "visit-1-f1"}}],
                "signals": {"faces": {"at_us": second * S, "faces": [{"id": id, "xmin": 0.4, "ymin": 0.2, "xmax": 0.6, "ymax": 0.5}]}},
            }),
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
        goes(&mut beside, &one, "", 2);
        goes(&mut beside, &one, "f4", 4);
        assert_eq!(
            (beside.hour.first, beside.hour.sits),
            (1, 0),
            "they looked down, and are back with another id"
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
        assert_eq!(beside.hour.people[4], [1, 0, 1, 0]);

        // It goes back to how they sat before; then nobody is here any more, and they come again.
        goes(&mut beside, &one, "f1", 6);
        assert_eq!(
            (beside.hour.first, beside.hour.sits, beside.hour.again),
            (1, 1, 1)
        );
        let gone = json!({"people": [], "here": {"someone": false}});
        sees(&mut beside, &mut second, &one, &gone, 1);
        for _ in 0..2 {
            let now = world(second, "f1");
            sees(&mut beside, &mut second, &one, &now, 1);
        }
        assert_eq!(
            (beside.hour.first, beside.hour.sits),
            (2, 1),
            "nothing is kept of whoever left"
        );
        assert_eq!(beside.hour.small, 0);
    }

    /// A cup comes: the spot can be asked alone, beside the picture of the desk without it. Not if only somebody who has left is in that one, or somebody of whom the world has no visit; with the same one
    /// in both it can. And what the room forgets goes here too.
    #[test]
    fn no_picture_of_one_goes_beside_one_of_another() {
        let jpeg = |cup: bool| crate::both::tests::office((0, 0), false, cup.then_some(40));
        let them = |who: Option<&str>| Them {
            who: who.map(str::to_owned),
            faceless: false,
            // At the rim, away from the cup.
            edges: [0.9, 0.5, 0.1, 0.5],
        };
        // Since the first second, and since the cup came.
        let (ana, ben) = (Some("visit-1000000-f1"), Some("visit-6000000-f2"));
        for (before, now, is_nobody, right) in [
            (vec![], vec![], true, Alone::Empty),
            (vec![], vec![them(ben)], true, Alone::Empty),
            (vec![them(ana)], vec![them(ana)], false, Alone::Since),
            (vec![], vec![them(ana)], false, Alone::Since),
            // Somebody was at the lamp before they came, and the eyes had them in no box.
            (vec![], vec![them(ben)], false, Alone::Older),
            (vec![], vec![], false, Alone::Older),
            (vec![them(ana)], vec![them(ben)], false, Alone::SomebodyElse),
            (vec![them(ana)], vec![], false, Alone::SomebodyElse),
            (
                vec![them(None)],
                vec![them(None)],
                false,
                Alone::SomebodyElse,
            ),
        ] {
            let (mut room, mut kept) = (Room::new(HIGH, WIDE), Kept::default());
            let mut said = Vec::new();
            for second in 1..12 {
                let cup = second > 5;
                let picture = Picture {
                    at_us: second * S,
                    jpeg: jpeg(cup),
                    people: if cup { &now } else { &before }
                        .iter()
                        .map(|one| them(one.who.as_deref()))
                        .collect(),
                    is_nobody: is_nobody && !cup,
                    pose: None,
                };
                let points = Grey::points(&picture.jpeg, HIGH, WIDE).unwrap();
                let people: Vec<_> = picture.people.iter().map(|them| them.edges).collect();
                let spot = room.sees(picture.at_us, &points, &people, None);
                said.extend(spot.and_then(|spot| kept.asks(&picture, &spot)));
                kept.keeps(&picture, &room);
                assert_eq!(
                    kept.0.len(),
                    room.views(),
                    "the pictures of its views, and no others"
                );
            }
            assert_eq!(said, [right], "{before:?} {now:?}");
        }
    }

    /// Many come by: who hasn't been seen for longest goes, and whoever sits there stays.
    #[test]
    fn it_keeps_the_ways_of_a_few() {
        let mut everybody = Everybody::default();
        let points = vec![0; LARGE_HIGH * LARGE_WIDE];
        for second in 1..30 {
            let them = |who: String| Them {
                who: Some(who),
                faceless: false,
                edges: [0.3, 0.2, 0.3, 0.8],
            };
            let picture = Picture {
                at_us: second * S,
                jpeg: Vec::new(),
                people: vec![them("sits there".into()), them(format!("passes {second}"))],
                is_nobody: false,
                pose: None,
            };
            everybody.sees(&picture, &points);
        }
        assert_eq!(everybody.0.len(), PEOPLE_KEPT);
        assert!(everybody.0.contains_key("sits there") && !everybody.0.contains_key("passes 1"));
    }

    #[test]
    fn who_is_in_the_picture_the_eyes_say() {
        let world = json!({
            "people": [{"track": "f0", "ids": ["f0", "f1"], "visit": {"id": "visit-1-f0"}}],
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
        assert_eq!(
            there[0].who.as_deref(),
            Some("visit-1-f0"),
            "by their visit"
        );
        assert!(near(there[0].edges, [0.3, 0.1, 0.3, 0.9]), "{there:?}");
        // Not past the picture's edge; and nobody's by a face the world has no number for.
        assert!(
            near(there[1].edges, [0.0, 0.0, 0.2, 1.0])
                && there[1].who.is_none()
                && there[1].faceless
        );
        assert!(
            near(there[2].edges, [0.7, 0.5, 0.2, 0.3]) && there[2].faceless,
            "{there:?}"
        );
        assert!(people(&world, 20 * S).is_empty(), "long ago");
        assert!(people(&Value::Null, 0).is_empty());
    }
}
