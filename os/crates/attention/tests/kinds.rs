//! `pai-attention` by the kinds of its row (#13080): what the eyes, the ears and the judge say goes through `pai-world` itself, and what that
//! tells goes to the attention, as on the lamp. The eyes can be as poor as by day: a look misses a face, a face comes back under another
//! passing id, which way it is turned flickers, and lips are hardly ever read. What a person would do is written with each kind, and
//! was before the first run.
//!
//! By itself it asks what the program makes of eyes that miss nothing and read every mouth: there each one has to be right. Poorer eyes
//! are for a count: `KINDS_EYES=0.011,0.073,0.12 cargo test -p pai-attention --test kinds -- --nocapture` takes how often a look misses a face,
//! takes its turn wrongly, and reads lips that move (the first two as on 28 December, by `how_steady.py`), and prints the table and what each wrong one did.
use pai_attention::{Attention, WorldIn};
use pai_bus::{Header, Kind, Message};
use pai_msgs::WorldView;
use pai_world::read::{Clock, Counts, Input, feed};
use pai_world::{World, known::KnownFace};
use serde_json::{Value, json};

const MS: u64 = 1_000;
const S: u64 = 1_000 * MS;
const T0: u64 = 1_000 * S;
const TICK: u64 = 50 * MS;
/// Of each kind, for a count; without one ten.
const EACH: u64 = 90;

/// A small generator, the same on every machine.
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn chance(&mut self, of: f64) -> bool {
        self.next() < of
    }
    fn between(&mut self, from: f64, to: f64) -> f64 {
        from + (to - from) * self.next()
    }
    fn ms(&mut self, from: u64, to: u64) -> u64 {
        self.between(from as f64, to as f64) as u64 * MS
    }
}

struct Person {
    x: f64,
    height: f64,
    here: bool,
    facing: bool,
    /// Their lips are moving; the eyes read them now and then only.
    speaks: bool,
    /// Memory's id, for one the eyes know by name.
    known: Option<&'static str>,
    id: String,
    missed: u32,
    seen: bool,
    /// When this passing id was first seen: a name takes the eyes a second.
    since: u64,
}

struct Room {
    dice: Dice,
    /// How often a look misses a face, takes its turn wrongly, and reads moving lips.
    eyes: [f64; 3],
    now: u64,
    look_at: u64,
    voice_at: u64,
    ids: u32,
    people: Vec<Person>,
    lamp: &'static str,
    turn: Option<(String, &'static str, u64)>,
    world: World,
    counts: Counts,
    world_in: WorldIn,
    attention: Attention,
    seq: u64,
    /// Whom it attended to at each tick: the person by where the focus is.
    went: Vec<(u64, Option<usize>)>,
    turns: Vec<(u64, String)>,
}

impl Room {
    fn new(seed: u64) -> Self {
        let set = std::env::var("KINDS_EYES").unwrap_or_else(|_| "0,0,1".into());
        let mut set = set.split(',').map(|one| one.parse().unwrap());
        Self {
            eyes: std::array::from_fn(|_| set.next().unwrap()),
            dice: Dice(seed.wrapping_mul(7_919) + 17),
            now: T0,
            look_at: T0,
            voice_at: T0,
            ids: 0,
            people: Vec::new(),
            lamp: "resting",
            turn: None,
            world: World::new(),
            counts: Counts::default(),
            world_in: WorldIn::default(),
            attention: Attention::new(),
            seq: 0,
            went: Vec::new(),
            turns: Vec::new(),
        }
    }

    fn person(&mut self, x: f64, height: f64, facing: bool) -> usize {
        self.people.push(Person {
            x,
            height,
            here: true,
            facing,
            speaks: false,
            known: None,
            id: String::new(),
            missed: 9,
            seen: false,
            since: 0,
        });
        self.people.len() - 1
    }

    fn say(&mut self, input: Input, source: &str, value: Value) {
        self.seq += 1;
        let (topic, type_name) = input.topic_and_type();
        let message = Message {
            header: Header {
                topic: topic.into(),
                kind: Kind::Event,
                enc: pai_bus::JSON.into(),
                type_name: type_name.map(Into::into),
                source: source.into(),
                boot: "0123456789abcdef".into(),
                seq: self.seq,
                at_us: self.now,
                at_unix_ms: 1_900_000_000_000,
                expires_ms: None,
                clock: None,
            },
            payload: serde_json::to_vec(&value).unwrap(),
            gap: 0,
            publisher_restarted: false,
            expired: false,
        };
        let clock = Clock {
            now_us: self.now,
            now_unix_ms: 1_900_000_000_000,
        };
        feed(&mut self.world, input, &message, clock, &mut self.counts);
        assert_eq!(self.counts.unreadable, 0, "{topic}: {value}");
    }

    fn look(&mut self) {
        let mut faces = Vec::new();
        let mut known = Vec::new();
        for at in 0..self.people.len() {
            let miss = self.dice.chance(self.eyes[0]);
            let person = &mut self.people[at];
            person.seen = person.here && !miss;
            if !person.seen {
                person.missed += 1;
                continue;
            }
            // Out of the looks for most of a second, it's a new passing id, which follows the old one by its place.
            let mut follows = None;
            if person.missed > 2 {
                self.ids += 1;
                let was = std::mem::replace(&mut person.id, format!("f{}", self.ids));
                follows = (person.missed < 6 && !was.is_empty()).then_some(was);
                person.since = self.now;
            }
            person.missed = 0;
            let half = person.height * 0.3;
            // As often as on 28 December: of one who looks at it a look says otherwise 7 times where of one turned away it does once, and
            // now and then it can't tell.
            let wrong = self.eyes[1] * if person.facing { 1.0 } else { 0.17 };
            let facing = person.facing != self.dice.chance(wrong);
            let facing = (!self.dice.chance(wrong * 0.3)).then_some(facing);
            let mut face = json!({"id": person.id, "xmin": (person.x - half).max(0.0), "xmax": (person.x + half).min(1.0), "ymin": 0.3,
                "ymax": 0.3 + person.height, "confidence": 0.9, "yaw": null, "facing": facing});
            if let Some(was) = follows {
                face["follows"] = was.into();
            }
            if person.speaks && self.dice.chance(self.eyes[2]) {
                face["speaking"] = json!({"state": "yes", "score": 1.0});
            }
            if let Some(whose) = person.known
                && self.now - person.since > S
            {
                known.push(KnownFace {
                    face: person.id.clone(),
                    person: whose.into(),
                });
            }
            faces.push(face);
        }
        let near = |person: &Person| person.seen && person.height >= 0.1;
        let someone = self.people.iter().any(near);
        self.world.known_faces(known);
        self.say(
            Input::Presence,
            "eyes",
            json!({"someone": someone, "someone_now": someone, "nobody_s": 0}),
        );
        self.say(Input::Faces, "eyes", json!({"faces": faces, "age_ms": 120}));
    }

    /// Goes on for `for_us`, `each` tick first.
    fn goes_on(&mut self, for_us: u64, mut each: impl FnMut(&mut Self)) {
        let until = self.now + for_us;
        while self.now < until {
            self.now += TICK;
            each(self);
            if self.now >= self.look_at {
                self.look();
                self.look_at = self.now + self.dice.ms(200, 320);
            }
            if self.now >= self.voice_at {
                self.say(Input::VoiceState, "voice", json!({"state": self.lamp}));
                self.voice_at = self.now + 500 * MS;
            }
            if let Some((line, state, since)) = self.turn.clone() {
                self.say(
                    Input::HearingTurn,
                    "hear",
                    json!({"line": line, "state": state, "since_us": since}),
                );
            }
            let view = self.world.view(self.now, false);
            let _ = self.world.take_events();
            let view: WorldView =
                serde_json::from_slice(&serde_json::to_vec(&view).unwrap()).unwrap();
            if self.world_in.feed(&mut self.attention, &view, self.now) {
                self.attention.aim(self.now);
            }
            if let Some(turn) = self.attention.ask(self.now, "boot") {
                self.turns
                    .push((self.now, turn.action.args["why"].to_string()));
            }
            let focus = self.attention.focus(self.now);
            let who = focus.aim.map(|aim| {
                let far = |person: &Person| (person.x - f64::from(aim.x)).abs();
                (0..self.people.len())
                    .min_by(|a, b| far(&self.people[*a]).total_cmp(&far(&self.people[*b])))
                    .unwrap()
            });
            self.went.push((self.now, who));
        }
    }

    fn waits(&mut self, for_us: u64) {
        self.goes_on(for_us, |_| {});
    }

    fn lamp(&mut self, state: &'static str) {
        self.lamp = state;
        self.voice_at = self.now;
    }

    /// `who` says a line for `for_us`; called by its name, said to somebody else, or a stop. Judged 0.6 to 1.0 s after its end.
    fn says(&mut self, who: Option<usize>, line: &str, for_us: u64, what: &str) {
        let began = self.now;
        if let Some(who) = who {
            self.people[who].speaks = true;
        }
        self.turn = Some((line.into(), "speaking", began));
        if what == "call" {
            self.waits(350 * MS);
            self.say(
                Input::NameHeard,
                "name",
                json!({"score": 0.97, "ago_ms": 300, "rising": true}),
            );
            self.waits(for_us - 350 * MS);
        } else {
            self.waits(for_us);
        }
        if let Some(who) = who {
            self.people[who].speaks = false;
        }
        self.turn = Some((line.into(), "ended", began));
        self.waits(100 * MS);
        self.turn = None;
        let words = (what != "noise").then_some("some words");
        self.say(
            Input::HearingLine,
            "hear",
            json!({"line": line, "final": true, "called": {"open": false, "why": null}, "who": null, "start_us": began, "words": words}),
        );
        let after = self.dice.ms(500, 900);
        self.waits(after);
        let open = matches!(what, "call" | "stop");
        let kind = match what {
            "call" => Some("start"),
            "stop" => Some("stop"),
            _ => None,
        };
        if what != "noise" {
            let why = open.then_some(if what == "call" { "name" } else { "window" });
            self.say(
                Input::Verdict,
                "mind",
                json!({"line": line, "called": {"open": open, "why": why}, "score": null, "waited_ms": 900, "at_us": self.now,
                    "kind": kind, "settled": true}),
            );
        }
    }

    /// The share of the time from `from` to now in which it attended to `who`.
    fn with(&self, who: Option<usize>, from: u64) -> f64 {
        let its = self.went.iter().filter(|(at, _)| *at > from);
        let (all, right) = its.fold((0, 0), |(all, right), (_, had)| {
            (all + 1, right + usize::from(*had == who))
        });
        f64::from(right as u32) / f64::from(all.max(1) as u32)
    }

    /// How long after `from` it first attended to `who`.
    fn after(&self, who: Option<usize>, from: u64) -> Option<u64> {
        let mut its = self.went.iter().filter(|(at, _)| *at > from);
        its.find(|(_, had)| *had == who)
            .map(|(at, _)| (*at - from) / MS)
    }
}

type Verdict = Result<(), String>;
type Play = fn(u64) -> Verdict;

fn right(ok: bool, room: &Room, what: impl FnOnce() -> String) -> Verdict {
    if ok {
        return Ok(());
    }
    let mut said = what();
    let mut last = None;
    for (at, who) in &room.went {
        if last != Some(*who) {
            said += &format!(" · {:.1}s→{who:?}", (*at - T0) as f64 / 1e6);
            last = Some(*who);
        }
    }
    Err(said)
}

/// One of up to three calls it by its name and looks at it; the others are busy and may sit nearer.
/// A person looks at whoever called within a second of the name, and stays for what they say next.
fn a_call(seed: u64) -> Verdict {
    let mut room = Room::new(seed);
    let others = seed % 3;
    let height = room.dice.between(0.14, 0.24);
    let caller = room.person(0.25, height, false);
    for n in 0..others {
        let height = room.dice.between(0.12, 0.3);
        room.person(0.6 + 0.3 * n as f64, height, false);
    }
    let first = room.dice.ms(5_000, 9_000);
    room.waits(first);
    room.people[caller].facing = true;
    let began = room.now;
    room.says(Some(caller), "l-1", 1_200 * MS, "call");
    let heard = room.now;
    room.waits(5 * S);
    let soon = room.after(Some(caller), began);
    let stays = room.with(Some(caller), heard);
    right(
        soon.is_some_and(|ms| ms <= 1_500) && stays >= 0.9,
        &room,
        || {
            format!(
                "{others} others, there after {soon:?} ms, then {:.0} in 100",
                stays * 100.0
            )
        },
    )
}

/// Somebody at the lamp gets up and walks past it, out of the looks now and then. A person's eyes go along with them.
fn a_face_that_moves(seed: u64) -> Verdict {
    let mut room = Room::new(seed);
    let height = room.dice.between(0.15, 0.25);
    let who = room.person(0.15, height, true);
    room.waits(4 * S);
    let other = room
        .dice
        .chance(0.5)
        .then(|| room.person(0.92, 0.13, false));
    room.waits(S);
    let speed = room.dice.between(0.1, 0.35);
    let turned = room.dice.chance(0.5);
    room.people[who].facing = turned;
    let from = room.now;
    room.goes_on(((0.6 / speed) * 1e6) as u64, |room| {
        room.people[who].x += speed * TICK as f64 / 1e6;
    });
    let stays = room.with(Some(who), from);
    right(stays >= 0.9, &room, || {
        format!(
            "beside {other:?}, turned {turned}, {:.0} in 100",
            stays * 100.0
        )
    })
}

/// It is called by one who looks at it, while two others talk to each other, their lips read as seldom as the caller's. Or by one who
/// doesn't look up from what they do, while somebody else looks at it and says nothing.
fn a_call_among_others(seed: u64) -> Verdict {
    let mut room = Room::new(seed);
    let height = room.dice.between(0.14, 0.24);
    let looks = !seed.is_multiple_of(3);
    let caller = room.person(0.2, height, false);
    let height = room.dice.between(0.12, 0.28);
    let other = room.person(0.55, height, !looks);
    if looks {
        let height = room.dice.between(0.12, 0.28);
        room.person(0.85, height, false);
    }
    room.waits(6 * S);
    room.people[caller].facing = looks;
    room.people[other].speaks = looks;
    let began = room.now;
    room.says(Some(caller), "l-1", 1_200 * MS, "call");
    room.people[other].speaks = false;
    let heard = room.now;
    room.waits(4 * S);
    let soon = room.after(Some(caller), began);
    let stays = room.with(Some(caller), heard);
    right(
        soon.is_some_and(|ms| ms <= 1_500) && stays >= 0.9,
        &room,
        || {
            format!(
                "the caller looks {looks}, there after {soon:?} ms, then {:.0} in 100",
                stays * 100.0
            )
        },
    )
}

/// One talks with the lamp, and the one beside them looks up, or says something to somebody else. It stays with the first;
/// and goes to the second as they call it.
fn two_people(seed: u64) -> Verdict {
    let mut room = Room::new(seed);
    let height = room.dice.between(0.14, 0.24);
    let first = room.person(0.3, height, true);
    let height = room.dice.between(0.12, 0.28);
    let second = room.person(0.7, height, false);
    room.waits(6 * S);
    room.says(Some(first), "l-1", 1_500 * MS, "call");
    room.lamp("speaking");
    room.waits(3 * S);
    room.lamp("resting");
    room.waits(S);
    // They read what the lamp shows, or look at the other one: not all who talk with it look at it all the time.
    room.people[first].facing = room.dice.chance(0.6);
    room.people[second].facing = room.dice.chance(0.5);
    let from = room.now;
    room.says(Some(second), "l-2", 1_500 * MS, "other");
    room.waits(2 * S);
    let stays = room.with(Some(first), from);
    room.people[second].facing = true;
    let called = room.now;
    room.says(Some(second), "l-3", 1_200 * MS, "call");
    room.waits(3 * S);
    let goes = room.after(Some(second), called);
    right(
        stays >= 0.9 && goes.is_some_and(|ms| ms <= 1_500),
        &room,
        || {
            format!(
                "the first turned to it {}, larger {}, with the first {:.0} in 100, to the second after {goes:?} ms",
                room.people[first].facing,
                room.people[first].height > room.people[second].height,
                stays * 100.0
            )
        },
    )
}

/// It tells them something, and they say stop. A person falls silent and still looks at them.
fn after_a_stop(seed: u64) -> Verdict {
    let mut room = Room::new(seed);
    let height = room.dice.between(0.14, 0.24);
    let who = room.person(0.35, height, true);
    if seed % 2 == 1 {
        let (height, facing) = (room.dice.between(0.12, 0.28), room.dice.chance(0.5));
        room.person(0.75, height, facing);
    }
    room.waits(6 * S);
    room.says(Some(who), "l-1", 1_500 * MS, "call");
    room.lamp("speaking");
    room.waits(6 * S);
    room.people[who].facing = room.dice.chance(0.7);
    room.turn = None;
    let from = room.now;
    room.says(Some(who), "l-2", 500 * MS, "stop");
    room.lamp("resting");
    room.waits(4 * S);
    let stays = room.with(Some(who), from);
    right(stays >= 0.9, &room, || {
        format!("with them {:.0} in 100", stays * 100.0)
    })
}

/// Who was with it goes. A person lets go within two seconds and doesn't stare at whoever else happens to sit there; and looks up
/// when they are back.
fn somebody_leaves(seed: u64) -> Verdict {
    let mut room = Room::new(seed);
    let height = room.dice.between(0.14, 0.24);
    let who = room.person(0.3, height, true);
    if seed % 2 == 1 {
        let height = room.dice.between(0.12, 0.2);
        room.person(0.75, height, false);
    }
    room.waits(6 * S);
    if room.dice.chance(0.5) {
        room.says(Some(who), "l-1", 1_500 * MS, "call");
        room.waits(3 * S);
    }
    room.people[who].here = false;
    let left = room.now;
    let away = room.dice.ms(3_000, 40_000);
    room.waits(away);
    let still = (room.went.iter()).any(|(at, had)| *at > left + 2 * S && *had == Some(who));
    room.people[who].here = true;
    let back = room.now;
    room.waits(3 * S);
    let again = room.after(Some(who), back);
    right(!still && again.is_some_and(|ms| ms <= 2_000), &room, || {
        format!("let go: {}, looked up after {again:?} ms", !still)
    })
}

/// A door, or a noise that the ears first take for a voice. A person who is with somebody may glance and stays with them; and doesn't
/// turn to somebody else for it.
fn a_sound(seed: u64) -> Verdict {
    let mut room = Room::new(seed);
    let height = room.dice.between(0.14, 0.24);
    let who = room.person(0.3, height, true);
    let (height, facing) = (room.dice.between(0.12, 0.28), room.dice.chance(0.5));
    let talk = seed.is_multiple_of(2);
    room.waits(3 * S);
    if talk {
        room.says(Some(who), "l-1", 1_500 * MS, "call");
    }
    room.person(0.75, height, facing);
    room.waits(8 * S);
    let from = room.now;
    if room.dice.chance(0.5) {
        room.says(None, "n-1", 600 * MS, "noise");
    } else {
        room.say(
            Input::Sudden,
            "ears",
            json!({"peak_db": -20.0, "floor_db": -48.0, "loud_ms": 120, "short": true, "ago_ms": 150}),
        );
    }
    room.waits(3 * S);
    let stays = room.with(Some(who), from);
    right(stays >= 0.9, &room, || {
        format!(
            "in a talk {talk}, the other turned {facing}, with them {:.0} in 100",
            stays * 100.0
        )
    })
}

/// Somebody the eyes know comes back beside another one: they are taken up within two seconds, and it doesn't lose them as their name is known.
fn somebody_it_knows(seed: u64) -> Verdict {
    let mut room = Room::new(seed);
    let height = room.dice.between(0.14, 0.24);
    let who = room.person(0.3, height, true);
    room.people[who].known = Some("p-0123456789abcdef");
    room.waits(6 * S);
    room.people[who].here = false;
    if seed % 2 == 1 {
        room.waits(5 * S);
        let height = room.dice.between(0.12, 0.2);
        room.person(0.75, height, false);
    }
    let away = room.dice.ms(5_000, 120_000);
    room.waits(away);
    room.people[who].here = true;
    let back = room.now;
    room.waits(8 * S);
    let again = room.after(Some(who), back);
    let stays = room.with(Some(who), back + 2 * S);
    right(
        again.is_some_and(|ms| ms <= 2_000) && stays >= 0.9,
        &room,
        || {
            format!(
                "away {} s, taken up after {again:?} ms, then {:.0} in 100",
                away / S,
                stays * 100.0
            )
        },
    )
}

#[test]
fn it_looks_where_a_person_would_look() {
    let kinds: [(&str, Play); 8] = [
        ("a call", a_call),
        ("a face that moves", a_face_that_moves),
        ("a call among others", a_call_among_others),
        ("two people", two_people),
        ("after a stop", after_a_stop),
        ("somebody leaves", somebody_leaves),
        ("a sound", a_sound),
        ("somebody it knows", somebody_it_knows),
    ];
    let mut all = 0;
    let count = std::env::var_os("KINDS_EYES").is_some();
    let each = if count { EACH } else { 10 };
    println!("| kind | right |\n|---|---:|");
    let mut wrong = String::new();
    for (kind, play) in kinds {
        let mut held = 0;
        for seed in 0..each {
            match play(seed) {
                Ok(()) => held += 1,
                Err(why) => wrong += &format!("{kind} {seed}: {why}\n"),
            }
        }
        all += held;
        println!("| {kind} | {held} of {each} |");
    }
    println!("| all | {all} of {} |\n\n{wrong}", each * 8);
    if !count {
        assert!(wrong.is_empty(), "{wrong}");
    }
}
