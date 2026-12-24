//! A line no name and no hand called, asked about on a real bus: the judge calls it when the model
//! says it was said to the lamp, and goes on judging the others while the model thinks.
use pai_bus::{Bus, Subscriber, monotonic_us};
use pai_mind::Mind;
use pai_mind::acts::BusActors;
use pai_mind::bus_door::{BusDecisions, BusSenses};
use pai_mind::call::SUBSCRIBER;
use pai_mind::call::run::{Asking, serve};
use pai_mind::model::{Model, Scripted, Turn};
use pai_msgs::{CallVerdict, CalledWhy, HearingLine, WorldState};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

struct Lamp {
    bus: Bus,
    root: PathBuf,
    verdicts: Subscriber,
    lines: pai_bus::Publisher,
    world: pai_bus::Publisher,
    stop: Arc<AtomicBool>,
    judge: Option<std::thread::JoinHandle<std::io::Result<()>>>,
}

impl Lamp {
    /// The judge on a bus of its own, asking `model`.
    fn new(name: &str, model: Option<Arc<dyn Model>>) -> Self {
        Self::with_talker(name, model, None)
    }

    /// The same, with a talker that answers by `talker`.
    fn with_talker(
        name: &str,
        model: Option<Arc<dyn Model>>,
        talker: Option<Arc<dyn Model>>,
    ) -> Self {
        let root = PathBuf::from(format!("/tmp/pasked-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
        let lines = bus
            .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
            .unwrap();
        let world = bus
            .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
            .unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let mind = talker.map(|talker| {
            Mind::new(
                talker,
                Arc::new(BusSenses::reading(bus.clone(), bus.clone())),
                Arc::new(BusDecisions::new(&bus).unwrap()),
                Arc::new(BusActors::new(bus.clone())),
            )
        });
        let asking = model.map(|model| Asking {
            model,
            runtime: tokio::runtime::Handle::current(),
            talk: mind,
        });
        let judge = {
            let (bus, stop) = (bus.clone(), Arc::clone(&stop));
            std::thread::spawn(move || serve(&bus, asking.as_ref(), &stop))
        };
        let up_by = Instant::now() + Duration::from_secs(10);
        // The judge itself: a talker listens to the same lines.
        let judging = || {
            let heard = bus.subscribers(HearingLine::TOPIC).unwrap();
            heard.iter().any(|one| one.socket.starts_with(SUBSCRIBER))
        };
        while !judging() {
            assert!(Instant::now() < up_by, "the judge never listened");
            std::thread::sleep(Duration::from_millis(5));
        }
        Self {
            bus,
            root,
            verdicts,
            lines,
            world,
            stop,
            judge: Some(judge),
        }
    }

    fn room(&mut self) {
        let world = json!({
            "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
            "talking_to": "unknown", "voices_recent": 0, "conversation_open": false,
            "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
            "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1, "people": [],
        });
        self.world.publish_json(monotonic_us(), &world).unwrap();
    }

    fn says(&mut self, line: &str, words: &str) {
        let over = json!({"line": line, "final": true, "called": {"open": false, "why": null},
            "who": null, "start_us": monotonic_us(), "words": words});
        self.lines.publish_json(monotonic_us(), &over).unwrap();
    }

    /// The settled verdict on `line`, whatever is said of others before it.
    async fn settled(&mut self, line: &str) -> CallVerdict {
        let by = Instant::now() + Duration::from_secs(10);
        loop {
            assert!(Instant::now() < by, "no settled verdict on {line}");
            if let Some(message) = self.verdicts.recv(Duration::from_millis(1)).unwrap() {
                let verdict: CallVerdict = message.parse().unwrap();
                if verdict.settled && verdict.line == line {
                    return verdict;
                }
            }
            // The scripted model runs on this runtime.
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }
}

impl Drop for Lamp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(judge) = self.judge.take() {
            let _ = judge.join();
        }
        let _ = &self.bus;
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[tokio::test]
async fn a_line_with_no_name_is_called_when_the_model_says_it_was_for_the_lamp() {
    let model = Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["person"])]);
    let mut lamp = Lamp::new("two", Some(model.clone()));
    lamp.room();
    lamp.says("l-1", "And tomorrow?");
    let called = lamp.settled("l-1").await.called;
    assert_eq!(called.why, Some(CalledWhy::ForMe));
    lamp.says("l-2", "Can you pass me that?");
    let called = lamp.settled("l-2").await.called;
    assert!(!called.open, "{called:?}");
    let asked = model.asked();
    assert_eq!(asked.len(), 2);
    assert!(asked[0].words.ends_with("said: \"And tomorrow?\""));
}

/// The name decides at once, with nobody asked, while the model still thinks about the line before.
#[tokio::test]
async fn a_line_with_the_name_waits_for_no_answer_and_asks_nobody() {
    let slow = Turn::says(&["lamp"]).every(Duration::from_secs(2));
    let model = Scripted::new(vec![slow]);
    let mut lamp = Lamp::new("name", Some(model.clone()));
    lamp.room();
    lamp.says("l-1", "And tomorrow?");
    lamp.says("l-2", "Hey Lamp, what time is it?");
    let asked = Instant::now();
    let called = lamp.settled("l-2").await.called;
    assert_eq!(called.why, Some(CalledWhy::Name));
    assert!(
        asked.elapsed() < Duration::from_secs(1),
        "{:?}",
        asked.elapsed()
    );
    assert_eq!(model.asked().len(), 1);
}

/// With no model, no answer or no view of the room, nobody can tell: not called, and settled at once.
#[tokio::test]
async fn a_line_nobody_can_judge_is_not_called_and_holds_nothing_up() {
    let mut alone = Lamp::new("alone", None);
    alone.room();
    alone.says("l-1", "And tomorrow?");
    assert!(!alone.settled("l-1").await.called.open);
    // A script with no turn left fails its ask.
    let mut failing = Lamp::new("failing", Some(Scripted::new(Vec::new())));
    failing.says("l-1", "And tomorrow?");
    assert!(
        !failing.settled("l-1").await.called.open,
        "no view of the room"
    );
    failing.room();
    failing.says("l-2", "And tomorrow?");
    assert!(!failing.settled("l-2").await.called.open, "no answer");
}

/// The talker's model has the line while the other one still thinks whom it was said to.
#[tokio::test]
async fn the_talk_begins_beside_the_question() {
    let question = Scripted::new(vec![
        Turn::says(&["person"]).every(Duration::from_millis(500)),
    ]);
    let talker = Scripted::new(vec![Turn::says(&["Here you go."])]);
    let mut lamp = Lamp::with_talker("beside", Some(question.clone()), Some(talker.clone()));
    lamp.room();
    lamp.says("l-1", "Can you pass me that?");
    let by = Instant::now() + Duration::from_secs(10);
    while talker.asked().is_empty() {
        assert!(Instant::now() < by, "the talk never began");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    let called = lamp.settled("l-1").await.called;
    assert!(!called.open, "{called:?}");
    let asked = talker.asked();
    assert_eq!(
        (asked.len(), asked[0].words.as_str()),
        (1, "Can you pass me that?")
    );
}
