//! `room/state` as released programs read it: the old voice's own word while
//! it says one, as it came, and, once it is gone, the room out of
//! `world/state`, on a change and once a second as the voice said it. Of the
//! lamp's picture nothing else is told.

use pai_bus::{Bus, Header, Kind, Message, Subscriber};
use pai_msgs::{Room, RoomState, WorldState};
use serde::Deserialize;
use std::{io, time::Duration};

/// The wait for the voice's own word; the pictures are read without one.
const WAIT: Duration = Duration::from_millis(50);

/// Of the lamp's picture, the room alone.
#[derive(Deserialize)]
struct Picture {
    room: Room,
}

fn us(lasting: Duration) -> u64 {
    lasting.as_micros() as u64
}

/// The subscribers `room/state` is told from, and what was told of it.
pub struct Rooms {
    bus: Bus,
    /// The topic itself: the old voice's word.
    own: Subscriber,
    pictures: Subscriber,
    /// The newest picture's room, and when it was taken.
    room: Option<(Room, u64)>,
    /// What was last told out of a picture, and when.
    told: Option<(Room, u64)>,
    sequence: u64,
}

impl Rooms {
    pub fn on(bus: &Bus) -> io::Result<Self> {
        Ok(Self {
            own: bus.subscribe(RoomState::TOPIC, crate::feeds::NAME)?,
            pictures: bus.subscribe(WorldState::TOPIC, crate::feeds::NAME)?,
            bus: bus.clone(),
            room: None,
            told: None,
            sequence: 0,
        })
    }

    /// The word for a client that joins before anything is said again.
    pub fn kept(&mut self) -> Option<Message> {
        if let Ok(Some(message)) = self.pictures.latest() {
            self.saw(&message);
        }
        if let Some(message) = self.tells() {
            return Some(message);
        }
        // Its last word stays on the bus once the voice is gone.
        let own = self.own.latest().ok().flatten();
        own.filter(|message| !message.expired && !self.nobody_says_it())
    }

    /// Whether no part says `room/state` itself.
    fn nobody_says_it(&self) -> bool {
        (self.bus.publishers(RoomState::TOPIC)).is_ok_and(|saying| saying.is_empty())
    }

    /// The next messages of the topic, waited for a moment.
    pub fn next(&mut self) -> Vec<Message> {
        let mut told = Vec::new();
        match self.own.recv(WAIT) {
            Ok(own) => told.extend(own),
            Err(_) => std::thread::sleep(WAIT),
        }
        while let Ok(Some(message)) = self.pictures.recv(Duration::ZERO) {
            self.saw(&message);
        }
        told.extend(self.tells());
        told
    }

    fn saw(&mut self, message: &Message) {
        let picture = message.parse::<Picture>().ok();
        self.room = picture.map(|picture| (picture.room, message.header.at_us));
    }

    /// The room out of the newest picture, while that holds and nobody says
    /// `room/state` itself: on a change, and once a second.
    fn tells(&mut self) -> Option<Message> {
        let now = self.bus.now();
        let (now_us, unix_ms) = (now.monotonic_us, now.unix_ms);
        let lasts = us(WorldState::LASTS);
        let (state, _) = (self.room).filter(|(_, at_us)| now_us.saturating_sub(*at_us) < lasts)?;
        let again = us(WorldState::EVERY);
        if (self.told)
            .is_some_and(|(told, at_us)| told == state && now_us.saturating_sub(at_us) < again)
            || !self.nobody_says_it()
        {
            return None;
        }
        let word = RoomState {
            state,
            another_voice: None,
        };
        let payload = serde_json::to_vec(&word).ok()?;
        self.told = Some((state, now_us));
        self.sequence += 1;
        Some(Message {
            header: Header {
                topic: RoomState::TOPIC.to_owned(),
                kind: Kind::Latest,
                enc: pai_bus::JSON.to_owned(),
                type_name: Some(RoomState::TYPE.to_owned()),
                source: crate::feeds::NAME.to_owned(),
                boot: format!("{:016x}", std::process::id()),
                seq: self.sequence,
                at_us: now_us,
                at_unix_ms: unix_ms,
                // No longer than the picture itself holds.
                expires_ms: Some(lasts / 1_000),
                clock: None,
            },
            payload,
            gap: 0,
            publisher_restarted: false,
            expired: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Publisher;
    use serde_json::{Value, json};
    use std::time::Instant;

    fn on(tag: &str) -> (Bus, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("rs{tag}{}", std::process::id()));
        (Bus::new(&root).unwrap(), root)
    }

    fn world(bus: &Bus) -> Publisher {
        let declared = WorldState::declaration();
        bus.publisher_declared(WorldState::TOPIC, &declared, WorldState::SOURCE)
            .unwrap()
    }

    fn shows(world: &mut Publisher, room: &str) {
        let picture = json!({"room": room, "someone_talking": true, "seq": 7,
            "happened": [{"heard": {"words": "private", "care": true}}]});
        world
            .publish_json(pai_bus::monotonic_us(), &picture)
            .unwrap();
    }

    fn words(told: Vec<Message>) -> Vec<Value> {
        told.iter().map(|one| one.json().unwrap()).collect()
    }

    /// What is told next, waited for: a publisher finds a new reader within a second.
    fn soon(rooms: &mut Rooms) -> Vec<Value> {
        let began = Instant::now();
        loop {
            let told = words(rooms.next());
            if !told.is_empty() || began.elapsed() > Duration::from_secs(3) {
                return told;
            }
        }
    }

    #[test]
    fn the_room_alone_is_told_out_of_the_picture_on_a_change() {
        let (bus, root) = on("ra");
        let mut world = world(&bus);
        shows(&mut world, "unknown");
        let mut rooms = Rooms::on(&bus).unwrap();
        let first = rooms.kept().unwrap();
        assert_eq!(first.payload, br#"{"state":"unknown"}"#);
        assert_eq!(first.header.topic, "room/state");
        assert_eq!(first.header.expires_ms, Some(3_000), "as the picture is");
        shows(&mut world, "unknown");
        assert!(rooms.next().is_empty(), "the same room, a moment later");
        shows(&mut world, "busy");
        assert_eq!(soon(&mut rooms), [json!({"state": "busy"})]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn it_is_told_once_a_second_until_the_picture_is_old() {
        let (bus, root) = on("rs");
        let mut world = world(&bus);
        let mut rooms = Rooms::on(&bus).unwrap();
        shows(&mut world, "quiet");
        let began = Instant::now();
        let mut at = Vec::new();
        while began.elapsed() < Duration::from_millis(4_200) {
            at.extend(rooms.next().iter().map(|one| one.header.at_us));
        }
        assert_eq!(at.len(), 3, "at 0, 1 and 2 s of one picture good for 3");
        for pair in at.windows(2) {
            let apart = pair[1] - pair[0];
            assert!((1_000_000..1_300_000).contains(&apart), "{apart}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_old_voice_s_word_is_the_one_told_until_it_is_gone() {
        let (bus, root) = on("rv");
        let mut world = world(&bus);
        let declared = RoomState::declaration();
        let mut voice = bus
            .publisher_declared(RoomState::TOPIC, &declared, "voice")
            .unwrap();
        let own = json!({"state": "quiet"});
        voice.publish_json(pai_bus::monotonic_us(), &own).unwrap();
        shows(&mut world, "busy");
        let mut rooms = Rooms::on(&bus).unwrap();
        assert_eq!(rooms.kept().unwrap().json().unwrap(), own);
        let (began, mut told) = (Instant::now(), Vec::new());
        while began.elapsed() < Duration::from_millis(2_500) {
            voice.publish_json(pai_bus::monotonic_us(), &own).unwrap();
            shows(&mut world, "busy");
            told.extend(words(rooms.next()));
        }
        assert!(told.len() > 2);
        assert!(told.iter().all(|word| *word == own), "never both");
        drop(voice);
        // What it said last may still wait to be read.
        while rooms.own.recv(WAIT).unwrap().is_some() {}
        shows(&mut world, "busy");
        assert_eq!(soon(&mut rooms), [json!({"state": "busy"})]);
        // A program that joins now isn't given the gone voice's last word.
        let kept = Rooms::on(&bus).unwrap().kept().unwrap();
        assert_eq!(kept.payload, br#"{"state":"busy"}"#);
        // Nor once the picture is old too.
        std::thread::sleep(WorldState::LASTS);
        assert!(bus.latest(RoomState::TOPIC).unwrap().is_some());
        assert!(Rooms::on(&bus).unwrap().kept().is_none());
        let _ = std::fs::remove_dir_all(root);
    }
}
