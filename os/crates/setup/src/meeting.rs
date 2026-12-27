//! What a new lamp has met (`setup/meeting`, contract 0.212, `docs/brain-v3-first-talk.md`): four
//! facts and its first talk with a person, copied from `pai-world`, which has each from the program
//! that owns it. Setup writes the file just before its marker. A lamp that was set up without one goes
//! once by the voice's old walk ([`from_walk`]): one whose walk was over has met its person, and
//! nothing is said of it.
//!
//! `pai-setup meeting` waits on the bus while there is something left to come true, keeps each in the
//! file as it does, and ends itself after the last.
use pai_bus::{Bus, Publisher};
use pai_msgs::{FirstUpdate, SetupMeeting, WorldEvent, WorldEventKind, WorldState, WorldView};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, io};

/// The file's name, beside setup's marker.
pub const FILE: &str = "meeting.json";

/// The file of a lamp whose setup marker is `marker`.
pub fn beside(marker: &Path) -> PathBuf {
    marker.with_file_name(FILE)
}

/// The voice's old setup walk, on a lamp set up before there was a file.
pub const WALK: &str = "/var/lib/pai/voice/onboarding/progress.json";

/// Whether the walk kept as `kept` is over: its end is dated, or every step has an outcome. None when
/// it isn't a walk.
fn is_over(kept: &serde_json::Value) -> Option<bool> {
    let steps = kept["steps"].as_object()?;
    Some(
        !kept["done_at_unix_ms"].is_null()
            || pai_msgs::ONBOARDING_STEPS
                .iter()
                .all(|step| steps.contains_key(*step)),
    )
}

/// Whether the walk at `walk` is over, on a lamp that has a file: it went back to the old system and
/// was finished there. A walk nobody can read says nothing, as the lamp has its file.
fn finished(walk: &Path) -> bool {
    fs::read(walk)
        .ok()
        .and_then(|bytes| is_over(&serde_json::from_slice(&bytes).ok()?))
        .unwrap_or(false)
}

/// What a lamp with no file has met, by the walk kept at `walk`: what its done steps say while it was
/// not over, and nothing yet when it never began. None once it was over, or when it isn't a walk.
fn from_walk(walk: &Path) -> io::Result<Option<SetupMeeting>> {
    let bytes = match fs::read(walk) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(Some(SetupMeeting::default()));
        }
        Err(error) => return Err(error),
    };
    let kept: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    if is_over(&kept) != Some(false) {
        return Ok(None);
    }
    let done = |step: &str| {
        let kept = (kept["steps"].get(step)).filter(|kept| kept["outcome"] == "done")?;
        kept["at_unix_s"].as_u64()?.checked_mul(1_000)
    };
    let mut met = SetupMeeting {
        seen_ms: done("where_you_sit"),
        face_ms: done("who_you_are"),
        petted_ms: done("touch"),
        called_ms: done("how_you_sound"),
        ..SetupMeeting::default()
    };
    met.began_ms = [met.seen_ms, met.face_ms, met.petted_ms, met.called_ms]
        .into_iter()
        .flatten()
        .min();
    Ok(Some(met))
}

/// The file at `path`: none on a lamp that was set up before there was one.
pub fn read(path: &Path) -> io::Result<Option<SetupMeeting>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let met: SetupMeeting = serde_json::from_slice(&bytes)?;
    met.check()
        .map_err(|why| io::Error::new(io::ErrorKind::InvalidData, format!("{why:?}")))?;
    Ok(Some(met))
}

/// Writes it, 0644 (`lamp-update` reads it), whole or not at all.
pub fn write(path: &Path, met: &SetupMeeting) -> io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let temporary = path.with_extension("tmp");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o644)
        .open(&temporary)?;
    serde_json::to_writer(&mut file, met)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path)
}

/// What the lamp has met so far, and since when its first talk is going on.
struct Meeting {
    met: SetupMeeting,
    /// The world's time of the first talk's beginning: a state from before it says nothing of its end.
    /// 0 when it began before this program did.
    talk_us: u64,
    /// Since when it has been speaking, while it does, and whether it was ready to hear them as it began.
    speaks: Option<(u64, bool)>,
}

impl Meeting {
    fn new(met: SetupMeeting) -> Self {
        Self {
            met,
            talk_us: 0,
            speaks: None,
        }
    }

    /// `world/state`: each of the four the first time it is true, and the end of the first talk.
    fn state(&mut self, world: &WorldView, at_us: u64, now_ms: u64) {
        let ago = |ms: u64| now_ms.saturating_sub(ms);
        let met = &mut self.met;
        let any = |of: fn(&pai_msgs::WorldPerson) -> bool| world.people.iter().any(of);
        first(
            &mut met.seen_ms,
            any(|person| person.near).then_some(now_ms),
        );
        // World binds memory's person id to the face the eyes matched. Its
        // separate known flag reports recognition when visits are counted.
        // Remembering a face does not require opting into visit counting.
        let recognized = any(|person| {
            person.known
                || (person.face.is_some()
                    && person
                        .person
                        .as_deref()
                        .is_some_and(pai_msgs::known::is_person_id))
        });
        first(&mut met.face_ms, recognized.then_some(now_ms));
        first(
            &mut met.petted_ms,
            (world.touch.as_ref())
                .filter(|touch| touch.a_pat())
                .map(|touch| ago(touch.ms_ago)),
        );
        let called = world.heard.as_ref().and_then(|heard| heard.called_ms_ago);
        first(&mut met.called_ms, called.map(ago));
        let ready = world.lamp.as_ref().and_then(|lamp| lamp.ready) == Some(true);
        let doing = world.lamp.iter().flat_map(|lamp| &lamp.doing);
        let voice = doing.filter(|one| one.who == pai_msgs::Actor::Voice);
        // How it was as the words began: a sound that stands still for a moment in the middle takes nothing back.
        let speaks = voice.map(|one| one.since_us).next().map(|since| {
            let before = self.speaks.filter(|(began, _)| *began == since);
            before.unwrap_or((since, ready))
        });
        // Its words are over by now, and whoever is there was there as they began.
        let over = std::mem::replace(&mut self.speaks, speaks).filter(|_| speaks.is_none());
        let began = over.and_then(|(began, heard)| heard.then_some(began));
        let there = world.here.as_ref().filter(|here| here.someone);
        let since = there
            .zip(began)
            .filter(|(here, began)| *began >= here.since_us);
        if let (Some((here, _)), Some(happened)) = (since, &world.happened) {
            // Nor words from before it could hear an answer: a hello that was cut short behind them told nobody.
            let ready = world.lamp.as_ref().and_then(|lamp| lamp.ready_since_us);
            let since = here.since_us.max(ready.unwrap_or(0));
            let said = happened.entries.iter().filter(|one| one.at_us >= since);
            let mut said = said.filter_map(|one| Some((one.at_us, one.said.as_ref()?)));
            let whole = said.find(|(_, said)| !said.cut && !said.text.is_empty());
            let at = whole.map(|(said_us, _)| ago(at_us.saturating_sub(said_us) / 1_000));
            first(&mut met.greeted_ms, at);
        }
        if met.began_ms.is_some() && at_us > self.talk_us && !world.state.conversation_open {
            first(&mut met.ended_ms, Some(now_ms));
        }
    }

    /// `world/events`: a talk with a person in it began. One that is over with none before it was a
    /// talk all the same.
    fn event(&mut self, event: &WorldEvent, now_ms: u64) {
        if self.met.began_ms.is_some() {
            return;
        }
        match event.kind {
            WorldEventKind::Conversation => {
                self.met.began_ms = Some(now_ms);
                self.talk_us = event.at_us;
            }
            WorldEventKind::ConversationOver => {
                self.met.began_ms = Some(now_ms);
                self.met.ended_ms = Some(now_ms);
            }
            _ => {}
        }
    }

    /// Nothing is left to come true.
    fn over(&self) -> bool {
        !self.met.open() && self.met.ended_ms.is_some()
    }
}

/// Each fact comes true once.
fn first(fact: &mut Option<u64>, at: Option<u64>) {
    *fact = fact.or(at);
}

/// How a run ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    /// The lamp's old walk is over, before there was a file or back on the old system since: nothing
    /// was said, and it has no file.
    MetItsPerson,
    /// All of it has come true.
    AllMet,
    /// `until` came.
    Stopped,
}

/// Says `setup/meeting` on `bus` for the lamp whose setup marker is `marker`, at the start and as each
/// fact comes true, until nothing is left or `until`. `walk` is the voice's old one ([`WALK`]):
/// what it did is taken while the lamp has no file, and one that is over ends this. Its time is the
/// bus's, which on the virtual lamp is a scene's.
pub fn run(bus: &Bus, marker: &Path, walk: &Path, until: Option<Instant>) -> io::Result<Ended> {
    let path = beside(marker);
    let first_update = crate::first_update::beside(marker);
    let now_ms = || bus.now().unix_ms;
    let updating = || FirstUpdate::read(&first_update).is_some_and(|file| file.owed(now_ms()));
    let kept = match read(&path)? {
        Some(_) if finished(walk) => {
            fs::remove_file(&path)?;
            return Ok(Ended::MetItsPerson);
        }
        Some(kept) => kept,
        None => match from_walk(walk)? {
            Some(met) => {
                write(&path, &met)?;
                met
            }
            None => return Ok(Ended::MetItsPerson),
        },
    };
    let mut events = bus.subscribe_typed(WorldEvent::TOPIC, crate::SUBSCRIBER, WorldEvent::TYPE)?;
    let mut world = bus.subscribe_typed(WorldView::TOPIC, crate::SUBSCRIBER, WorldView::TYPE)?;
    let mut out =
        bus.publisher_declared(SetupMeeting::TOPIC, &SetupMeeting::declaration(), "setup")?;
    out.stamp_monotonic_clock();
    let mut meeting = Meeting::new(kept);
    meeting.met.updating = updating();
    let mut said = kept;
    say(&mut out, bus, &path, &meeting.met, &mut said, true)?;
    while !meeting.over() {
        if until.is_some_and(|until| Instant::now() >= until) {
            return Ok(Ended::Stopped);
        }
        pai_bus::wait([&events, &world], WorldState::EVERY)?;
        while let Some(message) = events.recv(Duration::ZERO)? {
            if let Ok(event) = message.parse::<WorldEvent>() {
                meeting.event(&event, now_ms());
            }
        }
        while let Some(message) = world.recv(Duration::ZERO)? {
            if let Ok(view) = message.parse::<WorldView>()
                && !message.expired
            {
                meeting.state(&view, message.header.at_us, now_ms());
            }
        }
        meeting.met.updating = updating();
        say(&mut out, bus, &path, &meeting.met, &mut said, false)?;
    }
    Ok(Ended::AllMet)
}

/// Keeps `met` and then says it, when it is another than was `said` or at the start.
fn say(
    out: &mut Publisher,
    bus: &Bus,
    path: &Path,
    met: &SetupMeeting,
    said: &mut SetupMeeting,
    start: bool,
) -> io::Result<()> {
    if met != said {
        write(path, met)?;
    } else if !start {
        return Ok(());
    }
    *said = *met;
    out.publish_json(bus.now().monotonic_us, met).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::time::SystemTime;

    /// `world/state` with nobody there, and `more`.
    fn world(talk_open: bool, more: Value) -> WorldView {
        let mut state = json!({"people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
            "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
            "conversation_open": talk_open, "window_left_ms": 0, "tasks_running": 0,
            "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
            "at_ms": 1, "seq": 1});
        for (name, value) in more.as_object().unwrap() {
            state[name] = value.clone();
        }
        serde_json::from_value(state).unwrap()
    }

    fn event(kind: WorldEventKind, at_us: u64) -> WorldEvent {
        WorldEvent {
            kind,
            at_us,
            r#ref: None,
            since_us: None,
        }
    }

    fn person(near: bool, known: bool) -> Value {
        json!({"people": [{"track": "t-1", "known": known, "near": near, "facing": true,
            "speaking": false, "here_s": 3}]})
    }

    /// Its first words are the hello once somebody who was there as they began heard them to their end, and it
    /// could hear them by then. Once.
    #[test]
    fn the_first_words_somebody_heard_whole_are_its_hello() {
        // Since when it hears, since when somebody is there, when it began to speak and whether that was cut.
        let look = |hears: bool, came_us: Option<u64>, began_us: u64, speaks: bool, cut: bool| {
            let doing = match speaks {
                true => json!([{"who": "voice", "what": "speaking", "since_us": began_us}]),
                false => json!([]),
            };
            world(
                false,
                json!({"self": {"meeting": {"updating": false}, "doing": doing, "ready": hears},
                    "here": {"someone": came_us.is_some(), "since_us": came_us.unwrap_or(1)},
                    "happened": {"n": 1, "entries": [{"n": 1, "kind": "said", "at_us": began_us, "since_us": began_us,
                        "said": {"text": "Hi! I can hear you.", "cut": cut, "by": "skill", "app": "mind"}}]}}),
            )
        };
        let second = 1_000_000;
        for (what, hears_before, came_s, cut, greeted) in [
            ("heard whole", true, Some(1), false, Some(9_000)),
            ("cut short", true, Some(1), true, None),
            ("nobody there", true, None, false, None),
            ("they came in the middle of it", true, Some(4), false, None),
            ("begun before it heard", false, Some(1), false, None),
        ] {
            let came = came_s.map(|s| s * second);
            let mut meeting = Meeting::new(SetupMeeting::default());
            let before = look(hears_before, came, 9 * second, false, false);
            meeting.state(&before, 2 * second, 8_000);
            // The words stand there as it begins to say them: they aren't heard yet.
            meeting.state(
                &look(hears_before, came, 3 * second, false, false),
                3 * second,
                9_000,
            );
            // How it was as they began counts: later it hears, and for a moment no sound goes on.
            for (at, hears) in [(1, hears_before), (2, true), (3, false)] {
                let now = look(hears, came, 3 * second, true, false);
                meeting.state(&now, 3 * second + at, 9_000);
            }
            assert_eq!(meeting.met.greeted_ms, None, "{what}: while it speaks");
            meeting.state(
                &look(true, came, 3 * second, false, cut),
                5 * second,
                11_000,
            );
            assert_eq!(meeting.met.greeted_ms, greeted, "{what}");
        }
    }

    /// "I'm still starting", whole, and then a hello that was cut short: nobody knows yet that it hears.
    #[test]
    fn words_from_before_it_could_hear_are_no_hello() {
        let second = 1_000_000;
        for (cut, greeted) in [(true, None), (false, Some(7_000))] {
            let look = |speaks: bool, cut: bool| {
                let doing = match speaks {
                    true => {
                        json!([{"who": "voice", "what": "speaking", "since_us": 5 * second}])
                    }
                    false => json!([]),
                };
                let said = |at_us: u64, cut: bool| {
                    json!({"n": at_us, "kind": "said", "at_us": at_us, "since_us": at_us,
                        "said": {"text": "Words.", "cut": cut, "by": "skill", "app": "mind"}})
                };
                world(
                    false,
                    json!({"self": {"meeting": {"updating": false}, "doing": doing, "ready": true,
                            "ready_since_us": 4 * second},
                        "here": {"someone": true, "since_us": second},
                        "happened": {"n": 9, "entries": [said(2 * second, false), said(5 * second, cut)]}}),
                )
            };
            let mut meeting = Meeting::new(SetupMeeting::default());
            meeting.state(&look(true, false), 5 * second, 7_000);
            meeting.state(&look(false, cut), 7 * second, 9_000);
            assert_eq!(meeting.met.greeted_ms, greeted, "{cut}");
        }
    }

    #[test]
    fn a_named_face_counts_without_visits_and_keeps_only_the_first_time() {
        let mut meeting = Meeting::new(SetupMeeting::default());
        let mut look = person(true, false);
        look["people_in_view"] = json!(1);
        let id = "p-0123456789abcdef";
        look["people"][0]["face"] = json!({"n": 1, "ids": ["f-1"]});
        look["people"][0]["ids"] = json!(["f-1"]);
        meeting.state(&world(false, look.clone()), 1, 1000);
        assert_eq!(meeting.met.face_ms, None);
        look["people"][0]["person"] = json!("not-an-id");
        meeting.state(&world(false, look.clone()), 2, 2000);
        assert_eq!(meeting.met.face_ms, None);
        look["people"][0]["person"] = json!(id);
        let mut no_face = look.clone();
        no_face["people"][0]["face"] = Value::Null;
        meeting.state(&world(false, no_face), 3, 3000);
        assert_eq!(meeting.met.face_ms, None);
        let matched = world(false, look);
        matched.check().unwrap();
        meeting.state(&matched, 4, 4000);
        assert_eq!(meeting.met.face_ms, Some(4000));
        let saved = serde_json::to_string(&meeting.met).unwrap();
        assert!(!saved.contains(id) && !saved.contains("f-1"));
        let mut again = Meeting::new(serde_json::from_str(&saved).unwrap());
        again.state(&world(false, json!({})), 5, 5000);
        again.state(&matched, 6, 6000);
        assert_eq!(again.met.face_ms, Some(4000));
    }

    /// Whatever touched the lamp anywhere was its first pat: a press of the button, a hand that turned it round, and
    /// one that held it fast (twenty first hands on the virtual lamp, #13006).
    #[test]
    fn only_a_pat_on_the_head_is_a_pat() {
        let petted = |touch: serde_json::Value| {
            let mut meeting = Meeting::new(SetupMeeting::default());
            let mut touch = json!({"touch": touch});
            touch["touch"]["ms_ago"] = json!(500);
            meeting.state(&world(false, touch), 5, 10_000);
            meeting.met.petted_ms
        };
        for touch in [
            json!({"kind": "tap", "source": "head"}),
            json!({"kind": "stroke", "source": "head", "patted": true}),
        ] {
            assert_eq!(petted(touch.clone()), Some(9_500), "{touch}");
        }
        for touch in [
            // It only began. One that pushes the head never comes to more.
            json!({"kind": "touch", "source": "head"}),
            json!({"kind": "stroke", "source": "head"}),
            json!({"kind": "hold", "source": "head"}),
            json!({"kind": "tap", "source": "primary"}),
            json!({"kind": "slide", "source": "strip"}),
            json!({"kind": "tap"}),
        ] {
            assert_eq!(petted(touch.clone()), None, "{touch}");
        }
    }

    #[test]
    fn each_fact_is_kept_from_the_first_time_it_is_true() {
        let mut meeting = Meeting::new(SetupMeeting::default());
        meeting.state(&world(false, json!({})), 1, 1_000);
        meeting.state(&world(false, person(false, false)), 2, 2_000);
        assert_eq!(meeting.met, SetupMeeting::default(), "a face far away");
        meeting.state(&world(false, person(true, false)), 3, 3_000);
        meeting.state(&world(false, person(true, true)), 4, 9_000);
        let patted =
            json!({"touch": {"kind": "stroke", "source": "head", "patted": true, "ms_ago": 500}});
        meeting.state(&world(false, patted), 5, 10_000);
        let called = json!({"heard": {"called_ms_ago": 2_000}});
        meeting.state(&world(false, called.clone()), 6, 12_000);
        meeting.state(&world(false, called), 7, 90_000);
        let met = meeting.met;
        assert_eq!(
            (met.seen_ms, met.face_ms, met.petted_ms, met.called_ms),
            (Some(3_000), Some(9_000), Some(9_500), Some(10_000))
        );
        assert!(!met.open());
        assert!(!meeting.over(), "nobody has talked with it yet");
    }

    /// The lamp's own words open a conversation too, and begin no first talk.
    #[test]
    fn the_first_talk_is_one_with_a_person_in_it_once() {
        let mut meeting = Meeting::new(SetupMeeting::default());
        meeting.state(&world(true, json!({})), 1_000, 1);
        meeting.state(&world(false, json!({})), 2_000, 2);
        assert_eq!((meeting.met.began_ms, meeting.met.ended_ms), (None, None));
        meeting.event(&event(WorldEventKind::Conversation, 5_000), 5);
        // A state from before it says nothing of its end.
        meeting.state(&world(false, json!({})), 4_900, 6);
        meeting.state(&world(true, json!({})), 6_000, 7);
        assert_eq!(meeting.met.ended_ms, None);
        meeting.state(&world(false, json!({})), 7_000, 8);
        meeting.event(&event(WorldEventKind::Conversation, 8_000), 9);
        meeting.state(&world(false, json!({})), 9_000, 10);
        assert_eq!(
            (meeting.met.began_ms, meeting.met.ended_ms),
            (Some(5), Some(8))
        );
    }

    #[test]
    fn a_talk_is_not_lost_with_this_program_or_its_beginning() {
        // It started again in the middle of the talk, and the talk is over.
        let mut again = Meeting::new(SetupMeeting {
            began_ms: Some(5),
            ..SetupMeeting::default()
        });
        again.state(&world(false, json!({})), 1, 9);
        assert_eq!(again.met.ended_ms, Some(9));
        // Only the end was heard.
        let mut late = Meeting::new(SetupMeeting::default());
        late.event(&event(WorldEventKind::ConversationOver, 1), 7);
        assert_eq!((late.met.began_ms, late.met.ended_ms), (Some(7), Some(7)));
    }

    #[test]
    fn a_walk_left_half_done_gives_what_it_did() {
        let walk = PathBuf::from(format!("/tmp/pmeet-walk-{}.json", std::process::id()));
        let met = |text: &str| {
            fs::write(&walk, text).unwrap();
            from_walk(&walk).unwrap()
        };
        let half = r#"{"steps":{"where_you_sit":{"outcome":"done","at_unix_s":7},
            "who_you_are":{"outcome":"later","at_unix_s":8},
            "touch":{"outcome":"done","at_unix_s":9}}}"#;
        assert_eq!(
            met(half),
            Some(SetupMeeting {
                began_ms: Some(7_000),
                seen_ms: Some(7_000),
                petted_ms: Some(9_000),
                ..SetupMeeting::default()
            })
        );
        assert_eq!(met(r#"{"steps":{}}"#), Some(SetupMeeting::default()));
        // Over: every step with an outcome, or its end dated and a redo left half done.
        let every: serde_json::Map<String, Value> = pai_msgs::ONBOARDING_STEPS
            .iter()
            .map(|step| {
                (
                    (*step).to_owned(),
                    json!({"outcome": "later", "at_unix_s": 1}),
                )
            })
            .collect();
        assert_eq!(met(&json!({"steps": every}).to_string()), None);
        assert_eq!(met(r#"{"steps":{},"done_at_unix_ms":5}"#), None);
        for text in ["{", "[]", r#"{"steps":3}"#] {
            assert_eq!(met(text), None, "not a walk: {text}");
        }
        let _ = fs::remove_file(&walk);
    }

    #[test]
    fn it_is_said_kept_and_ended_on_the_bus() {
        let root = PathBuf::from(format!("/tmp/pmeet-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(root.join("bus")).unwrap();
        let marker = root.join("done");
        let now = || Some(Instant::now());
        let walk = root.join("progress.json");
        let run = |until| run(&bus, &marker, &walk, until);
        // Set up before there was a file, and its walk over: nothing is said.
        fs::write(&walk, r#"{"steps":{},"done_at_unix_ms":5}"#).unwrap();
        assert_eq!(run(now()).unwrap(), Ended::MetItsPerson);
        assert_eq!(read(&beside(&marker)).unwrap(), None);
        assert!(bus.latest(SetupMeeting::TOPIC).unwrap().is_none());
        let kept = || -> SetupMeeting {
            let message = bus.latest(SetupMeeting::TOPIC).unwrap().unwrap();
            message.parse().unwrap()
        };
        // Set up by an older build and updated before anybody talked with it: as new.
        fs::remove_file(&walk).unwrap();
        assert_eq!(run(now()).unwrap(), Ended::Stopped);
        assert_eq!(
            read(&beside(&marker)).unwrap(),
            Some(SetupMeeting::default())
        );
        // Back on the old system its walk was begun, then finished: it has met its person since.
        fs::write(&walk, r#"{"steps":{}}"#).unwrap();
        assert_eq!(run(now()).unwrap(), Ended::Stopped);
        assert!(read(&beside(&marker)).unwrap().is_some(), "only begun");
        fs::write(&walk, r#"{"steps":{},"done_at_unix_ms":5}"#).unwrap();
        assert_eq!(run(now()).unwrap(), Ended::MetItsPerson);
        assert_eq!(read(&beside(&marker)).unwrap(), None);
        fs::remove_file(&walk).unwrap();
        crate::first_update::write(&crate::first_update::beside(&marker), SystemTime::now())
            .unwrap();
        assert_eq!(run(now()).unwrap(), Ended::Stopped);
        assert!(kept().updating, "the first update is owed");
        fs::remove_file(crate::first_update::beside(&marker)).unwrap();
        let all = SetupMeeting {
            began_ms: Some(1),
            ended_ms: Some(2),
            greeted_ms: None,
            seen_ms: Some(1),
            face_ms: Some(1),
            petted_ms: Some(1),
            called_ms: None,
            updating: false,
        };
        write(&beside(&marker), &all).unwrap();
        let mut world_out = bus
            .publisher_declared(
                WorldView::TOPIC,
                &WorldState::declaration(),
                WorldState::SOURCE,
            )
            .unwrap();
        let view = world(false, json!({"heard": {"called_ms_ago": 0}}));
        world_out
            .publish_json(pai_ipc::monotonic_us(), &view)
            .unwrap();
        let until = Some(Instant::now() + Duration::from_secs(10));
        assert_eq!(run(until).unwrap(), Ended::AllMet);
        assert!(kept().called_ms.is_some());
        assert_eq!(read(&beside(&marker)).unwrap(), Some(kept()));
        fs::write(beside(&marker), "{").unwrap();
        assert!(run(now()).is_err(), "a file nobody can read");
        let _ = fs::remove_dir_all(&root);
    }
}
