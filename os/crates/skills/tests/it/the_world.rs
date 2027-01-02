//! A stand-in for `pai-world`: takes what a sense says and says it in `world/state`, as `pai-skills`
//! hears of the room (`src/room.rs`). One for each bus; its [`Sense`]s share one view, so a face stays
//! where it was as a line is heard.
use pai_bus::{Bus, Published, Publisher};
use pai_msgs::{
    Faces, FacesAged, Happened, HappenedLine, HearingLine, RoomPresence, SaidAt, SeenBy,
    WorldEventKind, WorldHappened, WorldHeard, WorldHere, WorldSignals, WorldState, WorldView,
};
use serde::Serialize;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Inner {
    out: Publisher,
    view: WorldView,
    at_us: u64,
}

#[derive(Clone)]
pub struct TheWorld(Arc<Mutex<Inner>>);

/// One sense's own words, on their way into the world.
pub struct Sense {
    topic: &'static str,
    world: TheWorld,
}

impl TheWorld {
    /// It looks for new readers at every word, so none said to one that has just begun is lost.
    pub fn on(bus: &Bus) -> Self {
        let out = bus
            .clone()
            .rescan_every(Duration::ZERO)
            .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
            .unwrap();
        let view = json!({"people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
            "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
            "conversation_open": false, "window_left_ms": 0, "tasks_running": 0, "privacy": "open",
            "muted": false, "quiet_hours": false, "room": "unknown", "at_ms": 1, "seq": 1,
            "watching_s": 0, "happened": {"n": 0, "entries": []}});
        Self(Arc::new(Mutex::new(Inner {
            out,
            view: serde_json::from_value(view).unwrap(),
            at_us: 0,
        })))
    }

    pub fn sense(&self, topic: &'static str) -> Sense {
        Sense {
            topic,
            world: self.clone(),
        }
    }

    /// The view as it is, a second later than the last.
    pub fn say(&self, change: impl FnOnce(&mut WorldView, u64)) -> std::io::Result<Published> {
        let mut inner = self.0.lock().unwrap();
        inner.at_us = pai_ipc::monotonic_us().max(inner.at_us + 1_000_000);
        let at_us = inner.at_us;
        inner.view.state.at_ms = at_us / 1_000;
        change(&mut inner.view, at_us);
        let view = inner.view.clone();
        inner.out.publish_json(at_us, &view)
    }
}

impl Sense {
    /// `value`, as this sense's own topic has it.
    pub fn publish_json<T: Serialize>(&mut self, _: u64, value: &T) -> std::io::Result<Published> {
        let value = serde_json::to_value(value).unwrap();
        if self.topic == HearingLine::TOPIC && value["line"].is_number() {
            // Words that can't be read are a world that can't be.
            let mut inner = self.world.0.lock().unwrap();
            let at_us = inner.at_us + 1_000_000;
            inner.at_us = at_us;
            return inner.out.publish_json(at_us, &value);
        }
        self.world.say(|view, at_us| {
            let signals = view.signals.get_or_insert_with(WorldSignals::default);
            match self.topic {
                Faces::TOPIC => {
                    let it: FacesAged = serde_json::from_value(value).unwrap();
                    signals.faces = Some(SaidAt { at_us, it });
                }
                HearingLine::TOPIC => {
                    let line: HearingLine = serde_json::from_value(value).unwrap();
                    signals.line = None;
                    if !line.r#final {
                        signals.line = Some(line);
                        return;
                    }
                    if line.said_whole().is_some() {
                        view.heard = Some(WorldHeard {
                            spoke_ms_ago: Some(0),
                            ..WorldHeard::default()
                        });
                    }
                    let happened = view.happened.get_or_insert_with(WorldHappened::default);
                    happened.n += 1;
                    happened.entries.push(Happened {
                        n: happened.n,
                        kind: WorldEventKind::Heard,
                        at_us,
                        since_us: line.start_us,
                        unsure_us: None,
                        again_us: None,
                        r#ref: Some(line.line),
                        face: None,
                        person: None,
                        heard: Some(HappenedLine {
                            words: line.words,
                            opened: line.opened,
                            care: line.care,
                            words_unknown: line.words_unknown,
                            early: None,
                            harm: false,
                            cut_answer: false,
                            first_words: None,
                            ..HappenedLine::default()
                        }),
                        said_to: None,
                        to_the_lamp: None,
                        call: None,
                        judged: None,
                        said: None,
                        went: None,
                        sign: None,
                        unlike: Vec::new(),
                        rights: None,
                        turned: None,
                        touched: None,
                        found: None,
                    });
                }
                RoomPresence::TOPIC => {
                    let said: RoomPresence = serde_json::from_value(value).unwrap();
                    view.state.people_in_view = u8::from(said.by == Some(SeenBy::Face));
                    view.here = Some(WorldHere {
                        someone: said.someone,
                        since_us: at_us - u64::from(said.nobody_s) * 1_000_000,
                        nobody_since_us: None,
                        unwatched: false,
                        heard_us: (said.by == Some(SeenBy::Voice)).then_some(at_us),
                        felt_us: None,
                        looked_us: None,
                        unseen_since_us: None,
                        last_sign_us: (!said.someone)
                            .then(|| at_us - u64::from(said.nobody_s) * 1_000_000),
                        last_heard_us: None,
                        seen_empty: said.seen_empty,
                    });
                }
                topic => panic!("the stand-in world doesn't take {topic}"),
            }
        })
    }
}
