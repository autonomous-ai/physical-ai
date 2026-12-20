//! A desk played fast (Brain v3, the rig's part 1, `docs/brain-v3.md` "The test
//! rig"): a clock the test moves, and a scripted person who arrives, sits,
//! says a line, stands and leaves, played as the topics the detectors publish
//! today. No new message: the eyes' `humans/faces/tracked`, `eyes/near`,
//! `room/presence`, `room/activity` and `room/stood_up`, the voice's
//! `voice/heard`, and the name's `name/heard`, in the shapes those programs
//! use, so a reader that runs on a lamp reads the same here.
//!
//! **The clock.** [`Clock`] keeps the scene's time in a small file
//! (`monotonic_us`, `wall_ms`, the scene's boot id): the player moves it, and
//! every process of the virtual lamp that attaches to it ([`Clock::attach`])
//! reads the same time, so its bus ([`Clock::bus`]) stamps and judges messages
//! by it. The boot id is the scene's own, never the kernel's: on Linux (the
//! virtual lamp's container), a reader that has not attached judges a scene's
//! stamps as another boot's, expired, so a fast desk never passes for fresh in
//! a process on real time. Off Linux a reader knows no boot and judges by the
//! wall time instead, so there a scene is kept apart only while its wall time
//! is not the reader's.
//!
//! **The scene file.** One event per line, `TIME WORD [TEXT]`, in order;
//! `#` starts a comment. `TIME` is seconds (`90`, `2.5`) or `M:SS`. The words:
//! - `arrive`: a face comes into view, at the desk (`room/activity` `at_desk`).
//! - `sit`: they sit down; the sitting is counted from here (`sitting_s`).
//! - `say TEXT`: they say `TEXT`, heard whole on `voice/heard`. One beginning
//!   with "Hey Lamp" or "Lamp" also sets off `name/heard`, as the name does.
//! - `stand`: they get up; `room/stood_up` with the sitting's length.
//! - `leave`: the face is gone; `room/presence` turns to nobody once
//!   `RoomPresence::SOMEONE_WITHIN_S` has passed, as the eyes say it.
//! - `end`: the scene ends here (else at its last event).
//!
//! **The cadence**, as the programs publish on a lamp: a look every
//! [`LOOK_EVERY`] (faces and, while someone is in view, `eyes/near`),
//! `room/presence` and `room/activity` once a second and at once when they
//! change. Played as fast as it can go, ten minutes take a few seconds.
use pai_bus::{Bus, Publisher};
use pai_msgs::{
    Activity, EyesNear, Face, Faces, NameHeard, RoomActivity, RoomPresence, SeenBy, Speech, StoodUp,
};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// How often the eyes look, as the stand-in in `people.rs` says it.
pub const LOOK_EVERY: Duration = Duration::from_millis(200);
/// The face's height as a share of the picture's, at the desk (`people.rs`'s
/// fixed face).
const FACE_SIZE: f32 = 0.6;
/// The scene's boot id: never a kernel's, so only an attached reader takes
/// its stamps.
pub const BOOT_ID: &str = "pai-sim-scene";

/// The scene's clock, kept in `path` so that other processes can read it.
#[derive(Clone, Debug)]
pub struct Clock {
    path: PathBuf,
}

/// What the clock file says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub monotonic_us: u64,
    pub wall_ms: u64,
}

impl Clock {
    /// A new clock at `path`, at monotonic `start_us` and wall `wall_ms`.
    pub fn create(path: &Path, start_us: u64, wall_ms: u64) -> io::Result<Self> {
        let clock = Self {
            path: path.to_owned(),
        };
        clock.write(Reading {
            monotonic_us: start_us,
            wall_ms,
        })?;
        Ok(clock)
    }

    /// The clock another process made at `path`.
    pub fn attach(path: &Path) -> io::Result<Self> {
        let clock = Self {
            path: path.to_owned(),
        };
        clock.read()?;
        Ok(clock)
    }

    /// The time now, as the file says it.
    pub fn read(&self) -> io::Result<Reading> {
        let text = fs::read_to_string(&self.path)?;
        let mut words = text.split_whitespace();
        let mut number = || -> io::Result<u64> {
            words
                .next()
                .and_then(|word| word.parse().ok())
                .ok_or_else(|| io::Error::other("the scene clock's file is not two numbers"))
        };
        Ok(Reading {
            monotonic_us: number()?,
            wall_ms: number()?,
        })
    }

    /// Moves the clock on by `by`; a clock only goes forward.
    pub fn advance(&self, by: Duration) -> io::Result<Reading> {
        let now = self.read()?;
        let next = Reading {
            monotonic_us: now.monotonic_us + by.as_micros() as u64,
            wall_ms: now.wall_ms + by.as_millis() as u64,
        };
        self.write(next)?;
        Ok(next)
    }

    fn write(&self, reading: Reading) -> io::Result<()> {
        // Whole or not at all: a reader never sees half a time.
        let temporary = self.path.with_extension("new");
        fs::write(
            &temporary,
            format!("{} {}\n", reading.monotonic_us, reading.wall_ms),
        )?;
        fs::rename(&temporary, &self.path)
    }

    /// The bus at `root`, on this clock: its stamps and its judging of
    /// others' stamps are the scene's time, with the scene's boot id.
    pub fn bus(&self, root: &Path) -> io::Result<Bus> {
        let (wall, monotonic) = (Arc::new(self.clone()), Arc::new(self.clone()));
        Ok(Bus::new(root)?
            .clocks(
                move || wall.read().map_or(0, |now| now.wall_ms),
                move || monotonic.read().map_or(0, |now| now.monotonic_us),
            )
            .boot_id(Some(BOOT_ID)))
    }
}

/// What the person does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Arrive,
    Sit,
    Say(String),
    Stand,
    Leave,
    End,
}

/// One line of a scene: when, from the scene's start, and what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub at: Duration,
    pub act: Act,
}

/// A scene's events from its text, in order; `Err` names the line.
pub fn parse(text: &str) -> Result<Vec<Event>, String> {
    let mut events: Vec<Event> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let bad = |why: &str| format!("line {}: {why}", number + 1);
        let (time, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let at = time_of(time).ok_or_else(|| bad("a time is seconds or M:SS"))?;
        let rest = rest.trim();
        let (word, text) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let act = match (word, text.trim()) {
            ("arrive", "") => Act::Arrive,
            ("sit", "") => Act::Sit,
            ("say", text) if !text.is_empty() => Act::Say(text.to_owned()),
            ("stand", "") => Act::Stand,
            ("leave", "") => Act::Leave,
            ("end", "") => Act::End,
            _ => {
                return Err(bad(
                    "the words are arrive, sit, say TEXT, stand, leave and end",
                ));
            }
        };
        if events.last().is_some_and(|last| last.at > at) {
            return Err(bad("the events go in order of time"));
        }
        events.push(Event { at, act });
    }
    if events.is_empty() {
        return Err("a scene has at least one event".to_owned());
    }
    Ok(events)
}

/// `90`, `2.5` or `1:30`, as a time from the scene's start.
fn time_of(word: &str) -> Option<Duration> {
    let seconds = match word.split_once(':') {
        Some((minutes, seconds)) => {
            minutes.parse::<u64>().ok()? as f64 * 60.0 + seconds.parse::<f64>().ok()?
        }
        None => word.parse::<f64>().ok()?,
    };
    (seconds.is_finite() && seconds >= 0.0).then(|| Duration::from_secs_f64(seconds))
}

/// Whether a line calls the lamp by its name at its start, as `pai-name`
/// would hear it.
fn calls_the_lamp(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    matches!(words.as_slice(), [first, ..] if first == "lamp")
        || matches!(words.as_slice(), [first, second, ..] if first == "hey" && second == "lamp")
}

/// The person as the detectors see them now.
#[derive(Clone, Copy, Debug, Default)]
struct Person {
    in_view: bool,
    /// When they came into view, and when they sat, by the scene's monotonic clock (us).
    arrived_us: Option<u64>,
    sat_us: Option<u64>,
    /// When a face was last seen or a line last heard: what `room/presence` counts from.
    last_us: Option<u64>,
}

/// The detectors' publishers, on the scene's bus.
struct Out {
    faces: Publisher,
    near: Publisher,
    presence: Publisher,
    activity: Publisher,
    stood: Publisher,
    heard: Publisher,
    name: Publisher,
}

impl Out {
    fn on(bus: &Bus) -> io::Result<Self> {
        let mut presence =
            bus.publisher_declared(RoomPresence::TOPIC, &RoomPresence::declaration(), "eyes")?;
        presence.expires_after(Some(RoomPresence::LASTS));
        Ok(Self {
            faces: bus.publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")?,
            near: bus.publisher_declared(EyesNear::TOPIC, &EyesNear::declaration(), "eyes")?,
            presence,
            activity: bus.publisher_declared(
                RoomActivity::TOPIC,
                &RoomActivity::declaration(),
                "eyes",
            )?,
            stood: bus.publisher_declared(StoodUp::TOPIC, &StoodUp::declaration(), "eyes")?,
            heard: bus.publisher_declared(Speech::TOPICS[0], &Speech::declaration(), "voice")?,
            name: bus.publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")?,
        })
    }
}

/// What a play did, for its caller and its test.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Played {
    /// The scene's length.
    pub length: Duration,
    /// Messages published, by topic kind: looks (faces), lines heard, names, stood up.
    pub looks: u64,
    pub lines: u64,
    pub names: u64,
    pub stood: u64,
}

/// Plays `events` on `bus`, moving `clock` a look at a time. `after_tick`
/// is called after each look with the scene's time, so a test can read what
/// the bus says then; it returns false to stop early.
pub fn play(
    events: &[Event],
    clock: &Clock,
    bus: &Bus,
    mut after_tick: impl FnMut(Duration) -> bool,
) -> io::Result<Played> {
    let mut out = Out::on(bus)?;
    let start_us = clock.read()?.monotonic_us;
    let length = events
        .iter()
        .find(|event| event.act == Act::End)
        .or(events.last())
        .map_or(Duration::ZERO, |event| event.at);
    let mut person = Person::default();
    let mut played = Played {
        length,
        ..Played::default()
    };
    let mut next = 0;
    let mut said: Option<(u64, bool)> = None;
    let mut activity_said: Option<(u64, Activity)> = None;
    let mut elapsed = Duration::ZERO;
    loop {
        let now_us = start_us + elapsed.as_micros() as u64;
        // This look's events, as they fall due.
        while let Some(event) = events.get(next).filter(|event| event.at <= elapsed) {
            next += 1;
            match &event.act {
                Act::Arrive => {
                    person.in_view = true;
                    person.arrived_us = Some(now_us);
                }
                Act::Sit => person.sat_us = Some(now_us),
                Act::Say(text) => {
                    if calls_the_lamp(text) {
                        let heard = NameHeard {
                            score: 0.95,
                            ago_ms: 400,
                        };
                        out.name.publish_json(now_us, &heard)?;
                        played.names += 1;
                    }
                    let line = Speech {
                        text: text.clone(),
                        finished: true,
                        locale: Some("en_US".to_owned()),
                        request: None,
                    };
                    out.heard.publish_json(now_us, &line)?;
                    played.lines += 1;
                    person.last_us = Some(now_us);
                }
                Act::Stand => {
                    let sitting_s = person
                        .sat_us
                        .map_or(0, |sat| (now_us.saturating_sub(sat) / 1_000_000) as u32);
                    out.stood.publish_json(
                        now_us,
                        &StoodUp {
                            sitting_s,
                            side: None,
                        },
                    )?;
                    played.stood += 1;
                    person.sat_us = None;
                }
                Act::Leave => {
                    person.in_view = false;
                    person.arrived_us = None;
                    person.sat_us = None;
                }
                Act::End => {}
            }
        }
        // The look: the face while in view, an empty list while not.
        if person.in_view {
            person.last_us = Some(now_us);
            out.near
                .publish_json(now_us, &EyesNear { size: FACE_SIZE })?;
        }
        let faces = if person.in_view {
            vec![Face {
                pitch: None,
                looking: None,
                id: "scene0".to_owned(),
                xmin: 0.3,
                ymin: 0.2,
                xmax: 0.7,
                ymax: 0.8,
                confidence: 0.99,
                yaw: Some(0.0),
                facing: Some(true),
                speaking: None,
                follows: None,
            }]
        } else {
            Vec::new()
        };
        out.faces.publish_json(now_us, &Faces { faces })?;
        played.looks += 1;
        // Presence, once a second and at once when it changes, as `people.rs` says it.
        let last = person.last_us.map(|at| (at, SeenBy::Face));
        let presence = crate::people::presence_at(now_us, start_us, last);
        if said.is_none_or(|(at, someone)| {
            someone != presence.someone
                || now_us.saturating_sub(at) >= RoomPresence::EVERY.as_micros() as u64
        }) {
            out.presence.publish_json(now_us, &presence)?;
            said = Some((now_us, presence.someone));
        }
        // What they are doing, once a second and at once when it changes.
        let state = if person.in_view {
            Activity::AtDesk
        } else {
            Activity::Away
        };
        if activity_said.is_none_or(|(at, was)| {
            was != state || now_us.saturating_sub(at) >= RoomActivity::EVERY.as_micros() as u64
        }) {
            let since =
                |at: Option<u64>| at.map_or(0, |at| (now_us.saturating_sub(at) / 1_000_000) as u32);
            let value = RoomActivity {
                state,
                for_s: if person.in_view {
                    since(person.arrived_us)
                } else {
                    0
                },
                sitting_s: if person.in_view {
                    since(person.sat_us)
                } else {
                    0
                },
                baseline: false,
                yawns: 0,
            };
            out.activity.publish_json(now_us, &value)?;
            activity_said = Some((now_us, state));
        }
        if !after_tick(elapsed) || elapsed >= length {
            break;
        }
        clock.advance(LOOK_EVERY)?;
        elapsed += LOOK_EVERY;
    }
    Ok(played)
}

/// `pai-sim scene FILE DIR`: plays the scene in `file` on the bus of the lamp
/// in `dir`, on a clock kept in `DIR/scene-clock` that starts at the real time
/// now and moves a look at a time, as fast as it can go. A process of the
/// virtual lamp that attaches to that clock reads the scene's time.
pub fn run(file: &Path, dir: &Path) -> io::Result<Played> {
    let text = fs::read_to_string(file)?;
    let events = parse(&text).map_err(io::Error::other)?;
    let root = crate::real_voice::bus_root(dir, std::env::var_os("XDG_RUNTIME_DIR").as_deref());
    fs::create_dir_all(&root)?;
    let wall_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |now| now.as_millis() as u64);
    let clock = Clock::create(&dir.join("scene-clock"), pai_ipc::monotonic_us(), wall_ms)?;
    let bus = clock.bus(&root)?;
    play(&events, &clock, &bus, |_| true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn folder(tag: &str) -> PathBuf {
        let dir = PathBuf::from(format!("/tmp/scene-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bus")).unwrap();
        dir
    }

    #[test]
    fn a_scene_reads_its_words_times_and_order() {
        let events = parse(
            "# a desk\n0 arrive\n0:05 sit\n30 say Hey Lamp, what's on today?\n9:30 stand\n9:32 leave\n10:00 end\n",
        )
        .unwrap();
        assert_eq!(events.len(), 6);
        assert_eq!(events[1].at, Duration::from_secs(5));
        assert_eq!(
            events[2].act,
            Act::Say("Hey Lamp, what's on today?".to_owned())
        );
        assert_eq!(events[3].at, Duration::from_secs(570));
        assert!(parse("5 arrive\n3 sit").unwrap_err().contains("line 2"));
        assert!(parse("1 dance").unwrap_err().contains("line 1"));
        assert!(parse("1 say").is_err());
        assert!(parse("# nothing\n").is_err());
    }

    #[test]
    fn a_line_calls_the_lamp_only_by_its_name_at_its_start() {
        assert!(calls_the_lamp("Hey Lamp, what's on today?"));
        assert!(calls_the_lamp("lamp: lights off"));
        assert!(!calls_the_lamp("I need a new lamp"));
        assert!(!calls_the_lamp("hey you"));
    }

    #[test]
    fn the_clock_moves_only_when_told_and_another_process_reads_it() {
        let dir = folder("clock");
        let clock = Clock::create(&dir.join("clock"), 1_000, 5_000).unwrap();
        let other = Clock::attach(&dir.join("clock")).unwrap();
        clock.advance(Duration::from_secs(60)).unwrap();
        assert_eq!(
            other.read().unwrap(),
            Reading {
                monotonic_us: 60_001_000,
                wall_ms: 65_000
            }
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// The rig's part 1 is done when one scenario file plays ten minutes of
    /// a desk in a few seconds: the repo's `desk-10min.scene`, read back by a
    /// second bus on the same clock at each step.
    #[test]
    fn ten_minutes_of_a_desk_play_in_a_few_seconds() {
        let dir = folder("desk");
        let events = parse(include_str!("../scenes/desk-10min.scene")).unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let reader = Clock::attach(&dir.join("clock"))
            .unwrap()
            .bus(&dir.join("bus"))
            .unwrap();
        let mut heard = reader
            .subscribe_typed(Speech::TOPICS[0], "scene_test", Speech::TYPE)
            .unwrap();
        let mut names = reader
            .subscribe_typed(NameHeard::TOPIC, "scene_test", NameHeard::TYPE)
            .unwrap();
        let mut stood = reader
            .subscribe_typed(StoodUp::TOPIC, "scene_test", StoodUp::TYPE)
            .unwrap();
        let someone = |reader: &Bus| -> Option<bool> {
            let message = reader.latest(RoomPresence::TOPIC).ok()??;
            Some(message.parse::<RoomPresence>().ok()?.someone)
        };
        let state = |reader: &Bus| -> Option<Activity> {
            let message = reader.latest(RoomActivity::TOPIC).ok()??;
            Some(message.parse::<RoomActivity>().ok()?.state)
        };
        let mut seen: Vec<(u64, Option<bool>, Option<Activity>)> = Vec::new();
        // The events, read as they come, as a live reader takes them: an
        // event's short life is over long before the scene's end.
        let (mut lines, mut called, mut ups) = (Vec::new(), 0, Vec::new());
        let began = Instant::now();
        let played = play(&events, &clock, &bus, |at| {
            while let Some(message) = heard.recv(Duration::ZERO).unwrap() {
                lines.push(message.parse::<Speech>().unwrap().text);
            }
            while names.recv(Duration::ZERO).unwrap().is_some() {
                called += 1;
            }
            while let Some(message) = stood.recv(Duration::ZERO).unwrap() {
                ups.push((at.as_secs(), message.parse::<StoodUp>().unwrap().sitting_s));
            }
            // The checkpoints, in the scene's own seconds.
            if [0, 20, 300, 535, 600].contains(&(at.as_millis() as u64 / 1000))
                && at.subsec_millis() == 0
            {
                seen.push((at.as_secs(), someone(&reader), state(&reader)));
            }
            true
        })
        .unwrap();
        let took = began.elapsed();
        eprintln!("ten minutes of desk played in {took:?}: {played:?}");
        assert_eq!(played.length, Duration::from_secs(600));
        assert!(
            took < Duration::from_secs(10),
            "ten minutes of desk took {took:?}"
        );
        // Nobody until they arrive at 0:10, then at the desk until they go
        // at 9:02; nobody once the eyes' 20 s have passed after that.
        assert_eq!(
            seen,
            vec![
                (0, Some(false), Some(Activity::Away)),
                (20, Some(true), Some(Activity::AtDesk)),
                (300, Some(true), Some(Activity::AtDesk)),
                (535, Some(true), Some(Activity::AtDesk)),
                (600, Some(false), Some(Activity::Away)),
            ],
            "{played:?}"
        );
        // Every line heard whole, in order; only the call by name sets off the name.
        assert_eq!(
            lines,
            vec![
                "Hey Lamp, what's on today?".to_owned(),
                "Thanks.".to_owned()
            ]
        );
        assert_eq!(called, 1);
        // Stood up once, at 9:00, after a sitting from 0:15.
        assert_eq!(ups, vec![(540, 525)]);
        // A process on real time takes a scene's value as expired: another
        // boot's on Linux, and here a wall time long past.
        let real = Bus::new(dir.join("bus")).unwrap();
        let latest = real.latest(RoomPresence::TOPIC).unwrap().expect("kept");
        assert!(
            latest.expired,
            "a reader on real time took a scene's stamp as fresh"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
