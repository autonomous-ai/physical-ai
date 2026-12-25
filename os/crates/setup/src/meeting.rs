//! What a new lamp has met (`setup/meeting`, contract 0.212, `docs/brain-v3-first-talk.md`): four
//! facts and its first talk with a person, copied from `pai-world`, which has each from the program
//! that owns it. Setup writes the file just before its marker, so a lamp that was set up without one
//! has met its person, and nothing is said of it.
//!
//! `pai-setup meeting` waits on the bus while there is something left to come true, keeps each in the
//! file as it does, and ends itself after the last.
use pai_bus::{Bus, Publisher};
use pai_msgs::{FirstUpdate, SetupMeeting, WorldEvent, WorldEventKind, WorldView};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{fs, io};

/// The file's name, beside setup's marker.
pub const FILE: &str = "meeting.json";
/// The most bytes read of it.
const MOST_BYTES: usize = 1_024;

/// The file of a lamp whose setup marker is `marker`.
pub fn beside(marker: &Path) -> PathBuf {
    marker.with_file_name(FILE)
}

/// The file at `path`: none on a lamp that was set up before there was one.
pub fn read(path: &Path) -> io::Result<Option<SetupMeeting>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if bytes.len() > MOST_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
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
}

impl Meeting {
    fn new(met: SetupMeeting) -> Self {
        Self { met, talk_us: 0 }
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
        first(
            &mut met.face_ms,
            any(|person| person.known).then_some(now_ms),
        );
        first(
            &mut met.petted_ms,
            world.touch.map(|touch| ago(touch.ms_ago)),
        );
        let called = world.heard.as_ref().and_then(|heard| heard.called_ms_ago);
        first(&mut met.called_ms, called.map(ago));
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

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// How a run ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    /// The lamp was set up before there was a file: nothing was said.
    MetItsPerson,
    /// All of it has come true.
    AllMet,
    /// `until` came.
    Stopped,
}

/// Says `setup/meeting` on `bus` for the lamp whose setup marker is `marker`, at the start and as each
/// fact comes true, until nothing is left or `until`.
pub fn run(bus: &Bus, marker: &Path, until: Option<Instant>) -> io::Result<Ended> {
    let path = beside(marker);
    let first_update = crate::first_update::beside(marker);
    let updating = || FirstUpdate::read(&first_update).is_some_and(|file| file.owed(now_ms()));
    let Some(kept) = read(&path)? else {
        return Ok(Ended::MetItsPerson);
    };
    let mut events = bus.subscribe_typed(WorldEvent::TOPIC, crate::SUBSCRIBER, WorldEvent::TYPE)?;
    let mut world = bus.subscribe_typed(WorldView::TOPIC, crate::SUBSCRIBER, WorldView::TYPE)?;
    let mut out =
        bus.publisher_declared(SetupMeeting::TOPIC, &SetupMeeting::declaration(), "setup")?;
    let mut meeting = Meeting::new(kept);
    meeting.met.updating = updating();
    let mut said = kept;
    say(&mut out, &path, &meeting.met, &mut said, true)?;
    while !meeting.over() {
        if until.is_some_and(|until| Instant::now() >= until) {
            return Ok(Ended::Stopped);
        }
        pai_bus::wait([&events, &world], Duration::from_secs(1))?;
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
        say(&mut out, &path, &meeting.met, &mut said, false)?;
    }
    Ok(Ended::AllMet)
}

/// Keeps `met` and then says it, when it is another than was `said` or at the start.
fn say(
    out: &mut Publisher,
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
    out.publish_json(pai_ipc::monotonic_us(), met)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::WorldState;
    use serde_json::{Value, json};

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

    #[test]
    fn each_fact_is_kept_from_the_first_time_it_is_true() {
        let mut meeting = Meeting::new(SetupMeeting::default());
        meeting.state(&world(false, json!({})), 1, 1_000);
        meeting.state(&world(false, person(false, false)), 2, 2_000);
        assert_eq!(meeting.met, SetupMeeting::default(), "a face far away");
        meeting.state(&world(false, person(true, false)), 3, 3_000);
        meeting.state(&world(false, person(true, true)), 4, 9_000);
        let touched = json!({"touch": {"kind": "stroke", "ms_ago": 500}});
        meeting.state(&world(false, touched), 5, 10_000);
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
    fn it_is_said_kept_and_ended_on_the_bus() {
        let root = PathBuf::from(format!("/tmp/pmeet-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(root.join("bus")).unwrap();
        let marker = root.join("done");
        let now = || Some(Instant::now());
        // Set up before there was a file: nothing is said.
        assert_eq!(run(&bus, &marker, now()).unwrap(), Ended::MetItsPerson);
        assert!(bus.latest(SetupMeeting::TOPIC).unwrap().is_none());
        let kept = || -> SetupMeeting {
            let message = bus.latest(SetupMeeting::TOPIC).unwrap().unwrap();
            message.parse().unwrap()
        };
        write(&beside(&marker), &SetupMeeting::default()).unwrap();
        crate::first_update::write(&crate::first_update::beside(&marker), SystemTime::now())
            .unwrap();
        assert_eq!(run(&bus, &marker, now()).unwrap(), Ended::Stopped);
        assert!(kept().updating, "the first update is owed");
        fs::remove_file(crate::first_update::beside(&marker)).unwrap();
        let all = SetupMeeting {
            began_ms: Some(1),
            ended_ms: Some(2),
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
        assert_eq!(run(&bus, &marker, until).unwrap(), Ended::AllMet);
        assert!(kept().called_ms.is_some());
        assert_eq!(read(&beside(&marker)).unwrap(), Some(kept()));
        fs::write(beside(&marker), "{").unwrap();
        assert!(run(&bus, &marker, now()).is_err(), "a file nobody can read");
        let _ = fs::remove_dir_all(&root);
    }
}
