//! What the skills know of the room, out of `world/state` alone (#12964, 26 Dec). `pai-skills` listens
//! to no sense: `pai-world` puts them together, and this gives each skill what it names in its
//! `skill.toml` by the name it has there. So `humans/faces/tracked` in a skill still means who is in view
//! and where, and nobody but `pai-world` reads that topic for it.
//!
//! - **Told from the world** ([`Room::told`]): the faces, somebody standing up, what the person at the
//!   desk does, whether anyone is here, words heard, a touch, and how the air feels.
//! - **Not in the world, so told to no skill** ([`untold`]): any other sense. A start that waits for
//!   one never comes; the journal says so as the skill is loaded.
use pai_bus::Message;
use pai_msgs::{
    AirState, Faces, HappenedLine, OpenedBy, RoomActivity, RoomPresence, SeenBy, Speech, StoodUp,
    TouchEvent, WorldEventKind, WorldState, WorldView,
};
use serde::Serialize;
use std::time::Duration;

/// What a sense publishes begins with one of these. The world view is none.
const SENSES: [&str; 11] = [
    "air/",
    "camera/",
    "controls/",
    "ears/",
    "eyes/",
    "hearing/",
    "humans/",
    "name/",
    "room/",
    "stop/",
    "voice/heard",
];

/// Whether `topic` is a sense's own, which this program never subscribes to.
pub fn is_a_sense(topic: &str) -> bool {
    SENSES.iter().any(|sense| topic.starts_with(sense))
}

/// The senses' topics whose content the world has.
const TOLD: [&str; 7] = [
    Faces::TOPIC,
    StoodUp::TOPIC,
    RoomActivity::TOPIC,
    RoomPresence::TOPIC,
    Speech::TOPICS[0],
    TouchEvent::TOPIC,
    AirState::TOPIC,
];

/// Whether a skill that reads `topic` is never told anything by it.
pub fn untold(topic: &str) -> bool {
    is_a_sense(topic) && !TOLD.contains(&topic)
}

/// What was told of the world before, so that each thing is told once.
#[derive(Debug)]
pub struct Room {
    /// Nothing said before this is told.
    began_us: u64,
    faces_us: u64,
    stood_us: u64,
    /// The number of the last thing that happened (`happened.n`), as last seen.
    happened: u64,
    /// The words of the line being said, as last told.
    so_far: Option<(String, String)>,
    /// The newest touch's own time.
    touched: Option<(u64, u64)>,
    /// What holds for a while is told again each second, as its own topic was.
    kept: std::collections::HashMap<&'static str, (u64, Vec<u8>)>,
}

impl Default for Room {
    fn default() -> Self {
        Self::from(crate::clock::now_us())
    }
}

impl Room {
    fn from(began_us: u64) -> Self {
        Self {
            began_us,
            faces_us: 0,
            stood_us: 0,
            happened: 0,
            so_far: None,
            touched: None,
            kept: Default::default(),
        }
    }

    /// `message`, a `world/state`, as the skills read it: what is new in it, each under the topic the
    /// skill names. Empty for any other message, and for one that can't be read.
    pub fn told(&mut self, message: &Message) -> Vec<Message> {
        if message.header.topic != WorldState::TOPIC {
            return Vec::new();
        }
        let Ok(world) = message.parse::<WorldView>() else {
            return Vec::new();
        };
        let now_us = message.header.at_us;
        let mut out = Out {
            of: message,
            told: Vec::new(),
        };
        let signals = world.signals.unwrap_or_default();
        if let Some(faces) = signals.faces.filter(|it| it.at_us != self.faces_us) {
            self.faces_us = faces.at_us;
            out.say(Faces::TOPIC, Faces::TYPE, faces.at_us, &faces.it);
        }
        if let Some(stood) = signals.stood_up.filter(|it| it.at_us != self.stood_us) {
            self.stood_us = stood.at_us;
            out.say(StoodUp::TOPIC, StoodUp::TYPE, stood.at_us, &stood.it);
        }
        if let Some(touch) = signals.touch {
            let id = (touch.stamp.at_us, touch.stamp.sequence);
            if self.touched.replace(id) != Some(id) {
                out.say(TouchEvent::TOPIC, TouchEvent::TYPE, now_us, &touch);
            }
        }
        let since = |at_us: u64| {
            let s = now_us.saturating_sub(at_us) / 1_000_000;
            u32::try_from(s).unwrap_or(u32::MAX)
        };
        if let Some(desk) = signals.desk {
            let activity = RoomActivity {
                state: desk.state,
                for_s: since(desk.since_us),
                sitting_s: desk.sitting_since_us.map_or(0, since),
                baseline: desk.sitting_since_us.is_some(),
                yawns: 0,
            };
            self.keep(&mut out, RoomActivity::TOPIC, RoomActivity::TYPE, &activity);
        }
        if let Some(here) = world.here {
            let presence = RoomPresence {
                someone: here.someone,
                someone_now: None,
                nobody_s: if here.someone {
                    0
                } else {
                    since(here.since_us)
                },
                // Only heard, by the world's word; with somebody else in view, that one is seen.
                by: here.someone.then_some(
                    match here.heard_us.is_some() && world.state.people_in_view == 0 {
                        true => SeenBy::Voice,
                        false => SeenBy::Face,
                    },
                ),
            };
            self.keep(&mut out, RoomPresence::TOPIC, RoomPresence::TYPE, &presence);
        }
        if let Some(air) = world.air {
            let air = AirState {
                pm1_0: None,
                pm2_5: None,
                pm4_0: None,
                pm10: None,
                humidity: None,
                temperature: None,
                co2_ppm: air.co2_ppm,
                feel: air.feel,
            };
            self.keep(&mut out, AirState::TOPIC, AirState::TYPE, &air);
        }
        // Words at a pause of the line: the model may call a tool there.
        if let Some(line) = signals.line.filter(|line| line.until_us.is_some())
            && let Some(words) = line.said_aloud().filter(|_| !line.care)
        {
            let so_far = (line.line.clone(), words.to_owned());
            if self.so_far.as_ref() != Some(&so_far) {
                self.so_far = Some(so_far);
                out.heard(words, false, line.start_us);
            }
        }
        if let Some(happened) = world.happened {
            // A lower count is a `pai-world` begun anew.
            let last = match happened.n < self.happened {
                true => 0,
                false => self.happened,
            };
            self.happened = happened.n;
            let new = |entry: &&pai_msgs::Happened| entry.n > last && entry.at_us >= self.began_us;
            for entry in happened.entries.iter().filter(new) {
                if let Some(words) = entry.heard.as_ref().and_then(said_aloud) {
                    out.heard(words, true, entry.since_us);
                }
            }
        }
        out.told
    }

    /// Something that holds for a while: told as it changes, and each second.
    fn keep<T: Serialize>(
        &mut self,
        out: &mut Out<'_>,
        topic: &'static str,
        kind: &str,
        value: &T,
    ) {
        let now_us = out.of.header.at_us;
        let payload = serde_json::to_vec(value).unwrap_or_default();
        let again_us = WorldState::EVERY.as_micros() as u64;
        let known = self.kept.get(topic).is_some_and(|(at_us, kept)| {
            *kept == payload && now_us.saturating_sub(*at_us) < again_us
        });
        if !known {
            out.push(topic, kind, now_us, payload.clone());
            self.kept.insert(topic, (now_us, payload));
        }
    }
}

/// The words of a line heard that a skill may have: said aloud in the room, with words in them, and none
/// of a care turn's, which are nobody's to keep.
fn said_aloud(line: &HappenedLine) -> Option<&str> {
    let aloud = !matches!(line.opened, Some(OpenedBy::Computer | OpenedBy::Typed));
    let words = line.words.as_deref().filter(|_| aloud && !line.care)?;
    words.chars().any(char::is_alphanumeric).then_some(words)
}

/// How long ago somebody last spoke in the room, by a view said `old` ago: a line being said now, or
/// one whose words nobody could tell, is a voice too. With none known, as long as `pai-world` has been
/// listening: one just before that may have been. None when the view says neither.
pub fn voice_ago(view: &WorldView, old: Duration) -> Option<Duration> {
    let ago_us = |at_us: u64, now_us: u64| Duration::from_micros(now_us.saturating_sub(at_us));
    if (view.signals.as_ref()).is_some_and(|signals| signals.line.is_some()) {
        return Some(old);
    }
    let now_us = view.state.at_ms.saturating_mul(1_000);
    let unknown = (view.happened.iter().flat_map(|happened| &happened.entries))
        .filter(|entry| entry.heard.as_ref().is_some_and(|line| line.words_unknown))
        .map(|entry| ago_us(entry.at_us, now_us))
        .min();
    let spoke = view.heard.as_ref().and_then(|heard| heard.spoke_ms_ago);
    let spoke = spoke.map(Duration::from_millis);
    let ago = spoke.into_iter().chain(unknown).min();
    ago.or(view.watching_s.map(Duration::from_secs))
        .map(|ago| ago + old)
}

/// The newest line somebody said aloud, by its number in `happened`: a run that waits remembers it and
/// asks again whether words came since. None when the view is not known.
pub fn newest_words(view: &WorldView) -> Option<u64> {
    let happened = view.happened.as_ref()?;
    let spoken = |entry: &&pai_msgs::Happened| {
        entry.kind == WorldEventKind::Heard
            && entry.heard.as_ref().is_some_and(|line| {
                let aloud = !matches!(line.opened, Some(OpenedBy::Computer | OpenedBy::Typed));
                let words = line.words.as_deref().filter(|_| aloud);
                words.is_some_and(|words| words.chars().any(char::is_alphanumeric))
            })
    };
    let newest = happened.entries.iter().rfind(spoken);
    Some(newest.map_or(0, |entry| entry.n))
}

struct Out<'a> {
    of: &'a Message,
    told: Vec<Message>,
}

impl Out<'_> {
    fn say<T: Serialize>(&mut self, topic: &str, kind: &str, at_us: u64, value: &T) {
        if let Ok(payload) = serde_json::to_vec(value) {
            self.push(topic, kind, at_us, payload);
        }
    }

    fn push(&mut self, topic: &str, kind: &str, at_us: u64, payload: Vec<u8>) {
        let mut message = self.of.clone();
        topic.clone_into(&mut message.header.topic);
        message.header.type_name = Some(kind.to_owned());
        message.header.at_us = at_us;
        message.payload = payload;
        self.told.push(message);
    }

    fn heard(&mut self, words: &str, finished: bool, began_us: u64) {
        let speech = Speech {
            text: words.to_owned(),
            finished,
            locale: None,
            request: Some(began_us),
        };
        let at_us = self.of.header.at_us;
        self.say(Speech::TOPICS[0], Speech::TYPE, at_us, &speech);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const S: u64 = 1_000_000;

    fn view(at_us: u64, more: Value) -> Message {
        let mut world = json!({"people_in_view": 1, "known_in_view": 0, "facing_lamp": 0,
            "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
            "conversation_open": false, "window_left_ms": 0, "tasks_running": 0, "privacy": "open",
            "muted": false, "quiet_hours": false, "room": "unknown", "at_ms": at_us / 1_000, "seq": 1});
        for (name, value) in more.as_object().unwrap() {
            world[name] = value.clone();
        }
        let header = json!({"topic": "world/state", "kind": "latest", "enc": "json", "source": "world",
            "boot": "b", "seq": 1, "at_us": at_us, "at_unix_ms": 1});
        Message {
            header: serde_json::from_value(header).unwrap(),
            payload: serde_json::to_vec(&world).unwrap(),
            gap: 0,
            publisher_restarted: false,
            expired: false,
        }
    }

    fn told(room: &mut Room, at_us: u64, more: Value) -> Vec<(String, Value)> {
        let told = room.told(&view(at_us, more)).into_iter();
        told.map(|message| (message.header.topic.clone(), message.parse().unwrap()))
            .collect()
    }

    fn line(n: u64, more: Value) -> Value {
        let mut heard = json!({"faced": false, "opened": "person"});
        for (name, value) in more.as_object().unwrap() {
            heard[name] = value.clone();
        }
        json!({"n": n, "kind": "heard", "at_us": n * S, "since_us": n * S - 5, "ref": format!("l-{n}"),
            "heard": heard})
    }

    /// Each thing in the world under the name a skill knows it by: a look once, what holds for a while as
    /// it changes and each second.
    #[test]
    fn a_skill_is_told_the_room_under_the_names_it_knows() {
        let mut room = Room::from(0);
        let faces = json!([{"id": "a1", "xmin": 0.25, "ymin": 0.25, "xmax": 0.75, "ymax": 0.5,
            "confidence": 0.9}]);
        let world = |at_us: u64| {
            json!({"here": {"someone": true, "since_us": 2 * S}, "signals": {
                "faces": {"at_us": at_us, "faces": faces},
                "desk": {"state": "head_down", "since_us": 4 * S, "sitting_since_us": 3 * S}}})
        };
        let mut first = told(&mut room, 10 * S, world(10 * S));
        assert_eq!(first[0].0, "humans/faces/tracked");
        assert_eq!(first.remove(0).1["faces"], faces);
        let activity = json!({"state": "head_down", "for_s": 6, "sitting_s": 7, "baseline": true});
        let here = json!({"someone": true, "nobody_s": 0, "by": "face"});
        assert_eq!(
            first,
            [
                ("room/activity".to_owned(), activity),
                ("room/presence".to_owned(), here)
            ]
        );
        // The same look, and nothing a second older.
        assert_eq!(told(&mut room, 10 * S + 1, world(10 * S)), []);
        let next = told(&mut room, 11 * S, world(11 * S));
        assert_eq!(next.len(), 3);
        assert_eq!(next[1].1["for_s"], 7);
        let gone = json!({"people_in_view": 0, "here": {"someone": false, "since_us": 9 * S},
            "signals": {"stood_up": {"at_us": 12 * S, "sitting_s": 60, "side": "left"}}});
        let gone = told(&mut room, 12 * S, gone);
        assert_eq!(
            gone,
            [
                (
                    "room/stood_up".to_owned(),
                    json!({"sitting_s": 60, "side": "left"})
                ),
                (
                    "room/presence".to_owned(),
                    json!({"someone": false, "nobody_s": 3})
                )
            ]
        );
    }

    /// Who was here tells somebody who was only heard as a voice, and never as one seen. Somebody whose
    /// face is out of view, held by their body alone, was seen all the same.
    #[test]
    fn somebody_only_heard_was_here_too() {
        for (heard, line) in [
            (
                true,
                "someone was heard near the lamp, not seen, for 1 min, at ten",
            ),
            (false, "someone was at the lamp for 1 min, at ten"),
        ] {
            let mut room = Room::from(0);
            let mut visits = crate::visits::Visits::default();
            let mut here = |at_us: u64, someone: bool, since_us: u64| {
                let heard_us = (heard && someone).then_some(since_us);
                let world = json!({"people_in_view": 0,
                    "here": {"someone": someone, "since_us": since_us, "heard_us": heard_us}});
                for (topic, said) in told(&mut room, at_us, world) {
                    assert_eq!(topic, "room/presence");
                    let said: RoomPresence = serde_json::from_value(said).unwrap();
                    visits.seen(said.someone, said.nobody_s, said.by, at_us);
                }
            };
            (100..160).for_each(|s| here(s * S, true, 100 * S));
            (160..200).for_each(|s| here(s * S, false, 160 * S));
            let words = crate::visits::Words::built_in();
            let record = visits.told(200 * S, 3_600 * S, |_| "at ten".to_owned(), &words);
            assert!(record.contains(line), "{record}");
        }
    }

    /// Words said aloud, at a pause and once whole: none from before the program began, none typed or of
    /// a care turn, none twice, and a `pai-world` begun anew counts from its own start.
    #[test]
    fn words_are_told_once_and_only_those_a_skill_may_have() {
        let mut room = Room::from(8 * S);
        let mut words = |entries: Vec<Value>, now: Option<Value>| -> Vec<(String, bool)> {
            let n = entries
                .last()
                .map_or(0, |entry| entry["n"].as_u64().unwrap());
            let mut world = json!({"happened": {"n": n, "entries": entries}, "signals": {}});
            if let Some(now) = now {
                world["signals"]["line"] = now;
            }
            told(&mut room, 100 * S, world)
                .into_iter()
                .map(|(topic, said)| {
                    assert_eq!(topic, "voice/heard");
                    (
                        said["text"].as_str().unwrap().to_owned(),
                        said["finished"] == true,
                    )
                })
                .collect()
        };
        let old = line(7, json!({"words": "from before"}));
        assert_eq!(words(vec![old.clone()], None), []);
        let paused = json!({"line": "l-8", "final": false, "called": {"open": false}, "start_us": 8 * S,
            "until_us": 8 * S, "words": "movie", "opened": "person"});
        let half = [("movie".to_owned(), false)];
        assert_eq!(words(vec![old.clone()], Some(paused.clone())), half);
        assert_eq!(words(vec![old.clone()], Some(paused)), []);
        let entries = vec![
            old,
            line(8, json!({"words": "movie time"})),
            line(9, json!({"words": "typed", "opened": "typed"})),
            line(10, json!({"words": "I can't go on", "care": true})),
            line(11, json!({"words": "..."})),
        ];
        assert_eq!(
            words(entries.clone(), None),
            [("movie time".to_owned(), true)]
        );
        assert_eq!(words(entries, None), []);
        let mut anew = line(1, json!({"words": "hello again"}));
        anew["at_us"] = json!(101 * S);
        assert_eq!(words(vec![anew], None), [("hello again".to_owned(), true)]);
    }

    #[test]
    fn a_sense_is_never_subscribed_to_and_one_the_world_lacks_is_named() {
        for (topic, sense, missing) in [
            ("hearing/line", true, true),
            ("voice/heard", true, false),
            ("humans/faces/tracked", true, false),
            ("humans/posture", true, true),
            ("ears/classes", true, true),
            ("air/state", true, false),
            ("world/state", false, false),
            ("voice/state", false, false),
            ("body/hand", false, false),
            ("expression/state", false, false),
        ] {
            assert_eq!(
                (is_a_sense(topic), untold(topic)),
                (sense, missing),
                "{topic}"
            );
        }
    }
}
