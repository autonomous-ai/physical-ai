//! A line no name and no hand called, asked about on a real bus: the judge calls it when the model
//! says it was said to the lamp, and goes on judging the others while the model thinks.
use super::{Asking, SUBSCRIBER, serve};
use crate::acts::BusActors;
use crate::bus_door::{BusDecisions, BusSenses};
use crate::model::{End, Model, Scripted, Turn};
use crate::{Decision, Mind, aloud};
use pai_bus::{Bus, Subscriber, monotonic_us};
use pai_msgs::{
    ActProgress, ActRequest, CallKind, CallOpen, CallPause, CallVerdict, CalledWhy, Finished,
    GateHold, GateMaySay, GateSenses, GateStop, HearingHeard, HearingLine, HearingTurn,
    HearingWord, MaySay, NameHeard, OverWhat, SaidLine, SpeakerPlayed, StopBy, StopHeard,
    StopSettled, TouchEvent, VoiceSaying, VoiceState, WorldState,
};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

struct Lamp {
    bus: Bus,
    root: PathBuf,
    verdicts: Subscriber,
    lines: pai_bus::Publisher,
    world: pai_bus::Publisher,
    stop: Arc<AtomicBool>,
    judge: Option<std::thread::JoinHandle<std::io::Result<()>>>,
    mind: Option<Arc<Mind>>,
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
        Self::judged_by(name, model, None, talker)
    }

    /// The same, with the talk's model asked before the judge's own.
    fn judged_by(
        name: &str,
        model: Option<Arc<dyn Model>>,
        talks: Option<Arc<dyn Model>>,
        talker: Option<Arc<dyn Model>>,
    ) -> Self {
        let root = PathBuf::from(format!("/tmp/pasked-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
        let lines = bus
            .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
            .unwrap();
        // On the lamp the room is told anew all the time and holds for three seconds. Here it is told once: on a busy machine a test
        // took longer than that, and was red for a room that nobody knew any more.
        let mut told_once = WorldState::declaration();
        told_once.lifespan_ms = Some(60_000);
        let world = bus
            .publisher_declared(WorldState::TOPIC, &told_once, "world")
            .unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let mind = talker.map(|talker| {
            Mind::new(
                talker,
                Arc::new(BusSenses::reading(bus.clone(), bus.clone())),
                Arc::new(BusDecisions::new(&bus).unwrap()),
                Arc::new(BusActors::with_outcomes(bus.clone(), Arc::default())),
            )
        });
        let asking = model.map(|model| Asking {
            model,
            talks,
            runtime: tokio::runtime::Handle::current(),
            talk: mind.clone(),
        });
        let judge = {
            let (bus, stop) = (bus.clone(), Arc::clone(&stop));
            let answering = (mind.clone()).map(|mind| (mind, tokio::runtime::Handle::current()));
            std::thread::spawn(move || serve(&bus, asking.as_ref(), answering.as_ref(), &stop))
        };
        let up_by = Instant::now() + Duration::from_secs(10);
        // The mind reads the lines too: the judge is there once its own name is.
        let judges = || {
            let lines = bus.subscribers(HearingLine::TOPIC).unwrap();
            lines
                .iter()
                .any(|one| one.socket.starts_with(&format!("{SUBSCRIBER}.")))
        };
        while !judges() {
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
            mind,
        }
    }

    /// The talk's own loop, which starts on a settled yes.
    fn answering(&self) -> std::thread::JoinHandle<std::io::Result<()>> {
        let (bus, stop) = (self.bus.clone(), Arc::clone(&self.stop));
        let (mind, runtime) = (
            self.mind.clone().unwrap(),
            tokio::runtime::Handle::current(),
        );
        std::thread::spawn(move || aloud::serve(&bus, mind, runtime, &stop))
    }

    fn room(&mut self) {
        self.room_after(None);
    }

    fn room_after(&mut self, history: Option<serde_json::Value>) {
        self.room_in_a_talk(history, false);
    }

    /// The same, and whether a talk with the lamp is open.
    fn room_in_a_talk(&mut self, history: Option<serde_json::Value>, open: bool) {
        self.room_with_a_line(history, open, open);
    }

    /// A talk that is `open`, or would be `without` the line being said.
    fn room_with_a_line(&mut self, history: Option<serde_json::Value>, open: bool, without: bool) {
        let mut world = json!({
            "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
            "talking_to": "unknown", "voices_recent": 0, "conversation_open": open,
            "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
            "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1, "people": [],
            "turn": {"state": "pausing", "since_us": 1, "of_a_talk": open, "talk_without_it": without},
        });
        if let Some(history) = history {
            world["happened"] = history;
        }
        self.world.publish_json(monotonic_us(), &world).unwrap();
    }

    fn says(&mut self, line: &str, words: &str) {
        let over = json!({"line": line, "final": true, "called": {"open": false, "why": null},
            "who": null, "start_us": monotonic_us(), "words": words});
        self.lines.publish_json(monotonic_us(), &over).unwrap();
    }

    /// A line of the first reader's as `pai-hear` says it (contract 0.265): `again` is how its second
    /// reading goes.
    fn reads(&mut self, line: &str, words: Option<&str>, again: Option<&str>) {
        let by = match again {
            Some("better" | "none") => "nova",
            _ => "parakeet",
        };
        let over = json!({"line": line, "final": true, "called": {"open": false, "why": null},
            "who": null, "start_us": monotonic_us(), "words": words, "again": again,
            "sound": {"for_ms": 900, "heard_by": by}});
        self.lines.publish_json(monotonic_us(), &over).unwrap();
    }

    /// How a line's second reading went, said every 20 ms until the judge has it, as `pai-hear` does.
    /// Its verdict then.
    async fn read_until_had(
        &mut self,
        line: &str,
        words: Option<&str>,
        again: &str,
    ) -> CallVerdict {
        let by = Instant::now() + Duration::from_secs(10);
        loop {
            assert!(Instant::now() < by, "never had: {line}");
            self.reads(line, words, Some(again));
            tokio::time::sleep(Duration::from_millis(20)).await;
            while let Some(message) = self.verdicts.recv(Duration::ZERO).unwrap() {
                let verdict: CallVerdict = message.parse().unwrap();
                if verdict.line == line && verdict.again.is_some() {
                    verdict.check().unwrap();
                    assert!(verdict.settled, "{verdict:?}");
                    return verdict;
                }
            }
        }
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

/// Of a message told once. On the lamp the speaker tells every 20 ms what it played, and each counts for 200 ms: one that stood
/// for a whole answer was too old on a busy machine before the judge had read it, and the lamp hadn't been speaking then.
fn told_whole(declared: pai_bus::Declaration) -> pai_bus::Declaration {
    declared.lasting(Duration::from_secs(10))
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

/// Words of need are answered whoever they were said to, and first: the settled verdict says so of such a line, called or not, and of
/// no other. One whose better words say it for the first time has it with the word that they were had.
#[tokio::test]
async fn a_settled_verdict_says_that_somebody_is_in_need() {
    const NEED: &str = "I don't want to live any more.";
    let model = Scripted::new(vec![
        Turn::says(&["person"]),
        Turn::says(&["person"]),
        Turn::says(&["lamp"]),
    ]);
    let mut lamp = Lamp::with_talker(
        "in-need",
        Some(model),
        Some(Scripted::new(Vec::new()) as Arc<dyn Model>),
    );
    lamp.room();
    for (line, words, care) in [
        ("l-1", "Can you pass me that?", false),
        ("l-2", NEED, true),
        ("l-3", "And tomorrow?", false),
    ] {
        lamp.says(line, words);
        let verdict = lamp.settled(line).await;
        verdict.check().unwrap();
        assert_eq!(verdict.care, care, "{words}: {verdict:?}");
        assert_eq!(verdict.called.open, line == "l-3", "{verdict:?}");
    }
}

/// With `--judge talk` the talk's model is asked, once, and the stream's not at all. What it says settles the line.
#[tokio::test]
async fn the_talks_model_is_asked_once() {
    let model = Scripted::new(Vec::new());
    let talks = Scripted::new(vec![Turn::says(&["person"]), Turn::says(&["lamp"])]);
    let (streams, first) = (
        Some(model.clone() as Arc<dyn Model>),
        Some(talks.clone() as Arc<dyn Model>),
    );
    let mut lamp = Lamp::judged_by("talks-judge", streams, first, None);
    lamp.room();
    lamp.says("l-1", "Can it fly?");
    assert!(!lamp.settled("l-1").await.called.open);
    lamp.says("l-2", "Why?");
    assert_eq!(lamp.settled("l-2").await.called.why, Some(CalledWhy::ForMe));
    let asked = talks.asked();
    assert_eq!((model.asked().len(), asked.len()), (0, 2));
    for one in asked {
        assert_eq!(one.system, crate::for_me::YOURS_FIRST.trim_end());
    }
}

/// The lamp asked something by itself, and a real person's short answers went to somebody else, twice (#13038, 28 Dec). Whether it
/// was answered is asked beside whom the line was said to, of the judge's own model. A no leaves the line where it was, and once
/// somebody has answered nobody asks any more. The same where it had answered somebody, while that talk is open: a friend's second
/// sentence has no name in it, and went to nobody (#13080, 29 Dec). What it said unasked and asks nothing is waited on by nobody.
#[tokio::test]
async fn an_answer_to_what_the_lamp_asked_by_itself_is_for_it() {
    let at = monotonic_us() - 9_000_000;
    let asked = json!({"kind":"said", "n":1, "at_us":at, "since_us":at, "ref":"d-1-s0",
        "said":{"by":"lamp", "text":"Which tale would you like, a funny one or a sad one?"}});
    let answered = json!({"kind":"heard", "n":2, "at_us":at + 1_000_000, "since_us":at, "ref":"l-0",
        "heard":{"faced":false, "words":"A sad one.", "called":{"open":true, "why":"for_me"}}});
    let told_it = json!({"kind":"heard", "n":1, "at_us":at - 4_000_000, "since_us":at - 5_000_000, "ref":"h-1",
        "heard":{"faced":false, "words":"Hey Lamp, my cat died.", "called":{"open":true, "why":"name"}}});
    let answer = json!({"kind":"said", "n":2, "at_us":at, "since_us":at, "ref":"d-1-s0",
        "said":{"by":"lamp", "text":"Oh no. I'm so sorry.", "answers":"h-1"}});
    let mut remark = answer.clone();
    if let Some(said) = remark["said"].as_object_mut() {
        said.remove("answers");
    }
    for (name, entries, says, called, asks) in [
        (
            "over-yes",
            vec![told_it.clone(), answer.clone()],
            "yes",
            false,
            0,
        ),
        ("waits-yes", vec![asked.clone()], "yes", true, 1),
        ("waits-no", vec![asked.clone()], "no", false, 1),
        ("waits-over", vec![asked, answered], "yes", false, 0),
        (
            "talk-yes",
            vec![told_it.clone(), answer.clone()],
            "yes",
            true,
            1,
        ),
        ("talk-no", vec![told_it.clone(), answer], "no", false, 1),
        ("talk-none", vec![told_it, remark], "yes", false, 0),
    ] {
        let own = Scripted::new(vec![Turn::says(&[says])]);
        let talks = Scripted::new(vec![Turn::says(&["person"])]);
        let (model, first) = (
            Some(own.clone() as Arc<dyn Model>),
            Some(talks.clone() as Arc<dyn Model>),
        );
        let mut lamp = Lamp::judged_by(name, model, first, None);
        let history = json!({"n":entries.len(), "entries":entries});
        lamp.room_in_a_talk(Some(history), name.starts_with("talk"));
        lamp.says("l-1", "No tale now.");
        let verdict = lamp.settled("l-1").await;
        assert_eq!(verdict.called.open, called, "{name}: {verdict:?}");
        let own = own.asked();
        assert_eq!((talks.asked().len(), own.len()), (1, asks), "{name}");
        for one in own {
            let (question, theirs) = if name.starts_with("talk") {
                (
                    crate::for_me::TALKS_ON,
                    "had said to you: \"Hey Lamp, my cat died.\"",
                )
            } else {
                (crate::for_me::ANSWERS, "a funny one or a sad one?")
            };
            assert_eq!(one.system, question.trim_end());
            assert!(one.words.contains(theirs), "{}", one.words);
        }
    }
}

/// What was said of their words at the last pause stands as the line ends with the same ones: nobody is asked again, while the lamp waits
/// for an answer as otherwise.
#[tokio::test]
async fn an_answer_known_at_the_pause_is_known_at_the_end() {
    let at = monotonic_us() - 9_000_000;
    // For somebody else, nobody is asked whether they have finished.
    for (name, text, own_asks, talks_asks) in [
        ("carries-asked", "Which tale would you like?", 1, 2),
        ("carries-said", "Here is one. Listen.", 0, 1),
    ] {
        let own = Scripted::new(vec![Turn::says(&["yes"]); 3]);
        let talks = Scripted::new(vec![
            Turn::says(&["person"]),
            Turn::says(&["yes"]),
            Turn::says(&["person"]),
        ]);
        let (model, first) = (
            Some(own.clone() as Arc<dyn Model>),
            Some(talks.clone() as Arc<dyn Model>),
        );
        let mut lamp = Lamp::judged_by(name, model, first, None);
        lamp.room_after(Some(
            json!({"n":1, "entries":[{"kind":"said", "n":1, "at_us":at, "since_us":at,
            "ref":"d-1-s0", "said":{"by":"lamp", "text":text}}]}),
        ));
        pause_with(&mut lamp, "l-1", None, "No tale now.");
        let asks = || (own.asked().len(), talks.asked().len());
        let by = Instant::now() + Duration::from_secs(10);
        while asks() != (own_asks, talks_asks) {
            assert!(Instant::now() < by, "{name}: {:?}", asks());
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        // And what they said has come.
        tokio::time::sleep(Duration::from_millis(300)).await;
        lamp.says("l-1", "No tale now.");
        assert_eq!(
            lamp.settled("l-1").await.called.open,
            own_asks == 1,
            "{name}"
        );
        assert_eq!(asks(), (own_asks, talks_asks), "{name}");
    }
}

/// The talk's model gives no answer: the judge's own is asked the same at once, in the words counted for that one, whom the line
/// was said to and whether they have finished.
#[tokio::test]
async fn where_the_talks_model_gives_no_answer_the_judges_own_is_asked_in_its_words() {
    let script =
        |words: &[&str]| Scripted::new(words.iter().map(|word| Turn::says(&[*word])).collect());
    let (gone, own) = (script(&[]), script(&["lamp"]));
    let (streams, first) = (
        Some(own.clone() as Arc<dyn Model>),
        Some(gone.clone() as Arc<dyn Model>),
    );
    let mut lamp = Lamp::judged_by("talks-gone", streams, first, None);
    lamp.room();
    lamp.says("l-1", "Can you fly?");
    assert_eq!(lamp.settled("l-1").await.called.why, Some(CalledWhy::ForMe));
    let (gone, own) = (gone.asked(), own.asked());
    assert_eq!((gone.len(), own.len()), (1, 1));
    assert_eq!(gone[0].system, crate::for_me::YOURS_FIRST.trim_end());
    assert_eq!(own[0].system, crate::for_me::QUESTION.trim_end());
    let gone = Arc::new(AtAPause {
        to_whom: script(&["lamp"]),
        finished: script(&[]),
    });
    let own = Arc::new(AtAPause {
        to_whom: script(&[]),
        finished: script(&["done"]),
    });
    let mut lamp = Lamp::judged_by("pause-gone", Some(own.clone()), Some(gone.clone()), None);
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let (_, said) = paused(&mut lamp, &mut pauses).await;
    assert_eq!(said.finished, Finished::Yes);
    let (gone, own) = (gone.finished.asked(), own.finished.asked());
    assert_eq!((gone.len(), own.len()), (1, 1));
    assert_eq!(gone[0].system, crate::for_me::AT_A_PAUSE_YOURS.trim_end());
    assert_eq!(own[0].system, crate::for_me::AT_A_PAUSE.trim_end());
}

/// Only the judge sees the ambiguous transcript. The same spelling can address
/// someone across the table. A greeting can also start an ordinary request.
/// Whether the word is the name is asked beside to whom it was said, and a yes to it calls nothing.
#[tokio::test]
async fn the_judge_tells_a_name_call_from_a_request_and_from_a_real_person() {
    let model = Scripted::new(vec![
        Turn::says(&["person"]),
        Turn::says(&["yes"]),
        Turn::says(&["lamp"]),
        Turn::says(&["yes"]),
        Turn::says(&["lamp"]),
        Turn::says(&["no"]),
    ]);
    let talker = Scripted::new(vec![Turn::says(&["Yes?"]), Turn::says(&["Sure."])]);
    let mut lamp = Lamp::with_talker("address", Some(model.clone()), Some(talker.clone()));
    lamp.room();
    let other = "Hey Lynn, can you pass me that?";
    lamp.says("l-1", other);
    let settled = lamp.settled("l-1").await;
    assert!(!settled.called.open && !settled.name_confirmed);
    assert_eq!(model.asked().len(), 2);
    assert!(model.asked()[0].words.contains(other));
    assert!(model.asked()[1].words.ends_with("greeting: \"Lynn\""));
    assert!(talker.asked().is_empty());
    for (id, words, why, confirmed, wanted) in [
        ("l-2", "Hey Lynn", CalledWhy::ForMe, true, "Hey Lamp"),
        ("l-3", "Hey, play.", CalledWhy::ForMe, false, "Hey, play."),
    ] {
        lamp.says(id, words);
        let verdict = lamp.settled(id).await;
        assert_eq!(verdict.called.why, Some(why));
        assert_eq!(verdict.name_confirmed, confirmed);
        assert_eq!(verdict.kind, None);
        let mind = lamp.mind.as_ref().unwrap();
        let line = aloud::line_of(mind.senses.heard_line(id).unwrap(), &verdict).unwrap();
        crate::tests::hear(mind, line).await;
        assert_eq!(talker.asked().last().unwrap().words, wanted);
    }
    assert_eq!(talker.asked().len(), 2);
}

#[tokio::test]
async fn twenty_calls_by_sound_and_twenty_by_words_reach_the_talk_and_the_next_turn() {
    twenty_calls("sound", true).await;
    twenty_calls("words", false).await;
}

async fn heard_the_name(names: &mut pai_bus::Publisher) {
    names
        .publish_json(monotonic_us(), &json!({"score": 0.99, "ago_ms": 0}))
        .unwrap();
    // Read before the line it opens, never during the previous line.
    tokio::time::sleep(Duration::from_millis(30)).await;
}

/// The ear says that it may have been the name, and is gone before it has looked closer: the line it was heard in is judged as without it, and
/// not a minute later. While the ear is there the line waits for its last word (contract 0.570).
#[tokio::test]
async fn a_line_waits_for_no_ear_that_is_gone() {
    let model = Scripted::new(vec![Turn::says(&["person"])]);
    let mut lamp = Lamp::new("ear-gone", Some(model.clone()));
    lamp.room();
    let topic = pai_msgs::NameHeard::TOPIC;
    let told = pai_msgs::NameHeard::declaration();
    let mut names = lamp.bus.publisher_declared(topic, &told, "name").unwrap();
    let now_us = monotonic_us();
    let rising = json!({"hearing": now_us, "score": 0.5, "ago_ms": 0, "rising": true});
    names.publish_json(now_us, &rising).unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    lamp.says("h-1", "Play some music.");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(model.asked().is_empty(), "it waits for the ear's last word");
    drop(names);
    let settled = lamp.settled("h-1").await;
    assert!(!settled.called.open, "{settled:?}");
    assert_eq!(model.asked().len(), 1);
}

/// Its name is written as somebody else's: whether they meant the lamp is asked, however sure its sound was.
async fn twenty_calls(room: &str, sounded: bool) {
    let mut answers = Vec::new();
    for _ in 0..20 {
        answers.push(Turn::says(&["lamp"]));
        answers.push(Turn::says(&["yes"]));
    }
    let model = Scripted::new(answers);
    let talker = Scripted::new((0..20).map(|_| Turn::says(&["Yes?"])).collect());
    let mut lamp = Lamp::with_talker(room, Some(model.clone()), Some(talker.clone()));
    let mut names = lamp
        .bus
        .publisher_declared(
            pai_msgs::NameHeard::TOPIC,
            &pai_msgs::NameHeard::declaration(),
            "name",
        )
        .unwrap();
    let mut n = 0;
    let mut last = None;
    for written in ["Lynn", "ma'am", "Matt", "mom", "Helen"] {
        for (words, expected) in [
            (format!("Hi {written}."), "Hi Lamp."),
            (
                format!("Hey {written}, what time is it?"),
                "Hey Lamp, what time is it?",
            ),
            (format!("Hey, {written}!"), "Hey, Lamp!"),
            (format!("Hey {written}"), "Hey Lamp"),
        ] {
            n += 1;
            let id = format!("l-{n}");
            if sounded {
                heard_the_name(&mut names).await;
            }
            lamp.room();
            lamp.says(&id, &words);
            let verdict = lamp.settled(&id).await;
            assert_eq!(verdict.called.why, Some(CalledWhy::ForMe));
            assert!(verdict.name_confirmed, "{verdict:?}");
            let questions = model.asked();
            assert_eq!(questions.len(), n * 2);
            assert!(questions.last().unwrap().words.contains(written));
            let mind = lamp.mind.as_ref().unwrap();
            let heard = mind.senses.heard_line(&id).unwrap();
            let line = aloud::line_of(heard, &verdict).unwrap();
            // Nothing is begun on a name that may be a real person's.
            assert!(!mind.has_a_talk_begun(&id));
            crate::tests::hear(mind, line).await;
            let asks = talker.asked();
            assert_eq!(asks.len(), n);
            let ask = &asks[n - 1];
            assert_eq!(ask.words, expected);
            assert!(!ask.system.contains(&words));
            for message in &ask.messages {
                assert!(
                    !message
                        .to_string()
                        .split(|c: char| !c.is_alphanumeric() && c != '\'')
                        .any(|word| word == written),
                    "{words}"
                );
            }
            if let Some(before) = last {
                assert!(ask.system.contains(&format!("said: \"{before}\"")));
            }
            last = Some(expected);
            assert!(!mind.name_in(&id, "A different reading.", verdict.called.why));
        }
    }
}

#[tokio::test]
async fn a_name_heard_but_left_out_takes_no_other_word_with_it() {
    // Whom it was said to, and behind a greeting whether that word is the name.
    let model = Scripted::new(
        ["lamp", "lamp", "lamp", "no", "lamp", "unclear"]
            .map(|word| Turn::says(&[word]))
            .to_vec(),
    );
    let talker = Scripted::new((0..4).map(|_| Turn::says(&["Okay."])).collect());
    let mut lamp = Lamp::with_talker("omitted", Some(model.clone()), Some(talker.clone()));
    let mut names = lamp
        .bus
        .publisher_declared(
            pai_msgs::NameHeard::TOPIC,
            &pai_msgs::NameHeard::declaration(),
            "name",
        )
        .unwrap();
    for (id, words, questions) in [
        ("l-1", "Louder.", 1),
        ("l-2", "Yes.", 2),
        ("l-3", "Hey, no, the other one.", 4),
        ("l-4", "Hey, play.", 6),
    ] {
        heard_the_name(&mut names).await;
        lamp.room();
        lamp.says(id, words);
        let verdict = lamp.settled(id).await;
        assert_eq!(verdict.called.why, Some(CalledWhy::ForMe));
        assert_eq!(model.asked().len(), questions);
        let mind = lamp.mind.as_ref().unwrap();
        let line = aloud::line_of(mind.senses.heard_line(id).unwrap(), &verdict).unwrap();
        crate::tests::hear(mind, line).await;
        assert_eq!(talker.asked().last().unwrap().words, words);
    }
    // Each is asked once, as it was said.
    let asked = Vec::from_iter(talker.asked().into_iter().map(|ask| ask.words));
    assert_eq!(
        asked,
        ["Louder.", "Yes.", "Hey, no, the other one.", "Hey, play.",]
    );
    assert!(
        model.asked()[3]
            .words
            .contains("Proposed word after the greeting: \"no\"")
    );
}

/// The same strong sound can belong to a mention in somebody else's
/// conversation or a request. Both reach the judge as spoken.
#[tokio::test]
async fn a_mention_under_a_sure_sound_goes_to_the_judge() {
    let model = Scripted::new(vec![Turn::says(&["person"]), Turn::says(&["lamp"])]);
    let mut lamp = Lamp::new("mention", Some(model.clone()));
    let mut names = lamp
        .bus
        .publisher_declared(
            pai_msgs::NameHeard::TOPIC,
            &pai_msgs::NameHeard::declaration(),
            "name",
        )
        .unwrap();
    for (id, text, why) in [
        ("l-1", "I bought a new lamp for the living room.", None),
        ("l-2", "Can you dim the lamp?", Some(CalledWhy::ForMe)),
    ] {
        heard_the_name(&mut names).await;
        lamp.room();
        lamp.says(id, text);
        let settled = lamp.settled(id).await;
        assert_eq!(settled.called.why, why, "{settled:?}");
        assert!(!settled.name_confirmed);
        let asks = model.asked();
        let seen = &asks.last().unwrap().words;
        assert!(seen.contains("much like your name: 99 of 100"));
        assert!(seen.contains(text));
    }
    assert_eq!(model.asked().len(), 2);
}

/// A name heard before the previous report waited on the bus belongs to that
/// earlier sound. It must not call the lamp for the words that follow.
#[tokio::test]
async fn a_queued_name_does_not_open_the_next_line() {
    let model = Scripted::new(vec![Turn::says(&["person"])]);
    let mut lamp = Lamp::new("queued-name", Some(model));
    lamp.room();
    let mut names = lamp
        .bus
        .publisher_declared(
            pai_msgs::NameHeard::TOPIC,
            &pai_msgs::NameHeard::declaration(),
            "name",
        )
        .unwrap();
    names
        .publish_json(
            monotonic_us() - 1_000_000,
            &json!({"score":1.0,"ago_ms":900}),
        )
        .unwrap();
    lamp.says("l-1", "Can you pass me that?");
    let verdict = lamp.settled("l-1").await;
    assert!(!verdict.called.open, "{verdict:?}");
}

/// A sound near the name, not near enough to call, is told to the model with the line it opened, and
/// with no other.
#[tokio::test]
async fn how_near_its_name_was_heard_is_told_with_the_question() {
    let model = Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["person"])]);
    let mut lamp = Lamp::new("near", Some(model.clone()));
    lamp.room();
    let mut nears = (lamp.bus)
        .publisher_declared(
            pai_msgs::NameHeard::TOPIC,
            &pai_msgs::NameHeard::declaration(),
            "name",
        )
        .unwrap();
    nears
        .publish_json(monotonic_us(), &json!({"score": 0.59, "ago_ms": 0}))
        .unwrap();
    // Read first in each look: 100 ms is ten of them.
    tokio::time::sleep(Duration::from_millis(100)).await;
    lamp.says("l-1", "Calen, how many people live in India?");
    let called = lamp.settled("l-1").await.called;
    assert_eq!(called.why, Some(CalledWhy::ForMe));
    lamp.says("l-2", "Can you pass me that?");
    lamp.settled("l-2").await;
    let near = "much like your name: 59 of 100";
    let told: Vec<bool> = (model.asked().iter())
        .map(|ask| ask.words.contains(near))
        .collect();
    assert_eq!(told, [true, false]);
}

/// "Stop!" heard in the sound and written "So.": the model is told what it sounded like, and by its
/// word it is a stop. The next line, which sounded like none, is asked about as ever.
#[tokio::test]
async fn a_stop_written_as_another_word_is_asked_about_and_told_as_it_sounded() {
    let model = Scripted::new(vec![Turn::says(&["stop"]), Turn::says(&["person"])]);
    let mut lamp = Lamp::new("so", Some(model.clone()));
    lamp.room();
    let mut voice = (lamp.bus)
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let mut stops = (lamp.bus)
        .publisher_declared(StopHeard::TOPIC, &StopHeard::declaration(), "stop")
        .unwrap();
    let speaks = json!({"state": "speaking"});
    voice.publish_json(monotonic_us(), &speaks).unwrap();
    // Read in this order: 100 ms is ten looks.
    tokio::time::sleep(Duration::from_millis(100)).await;
    // `pai-hear` listens, and hasn't come to the word yet: the line it is in begins first.
    let mut hearing = (lamp.bus)
        .publisher_declared(HearingHeard::TOPIC, &HearingHeard::declaration(), "hear")
        .unwrap();
    let listened = json!({"until_us": 1});
    hearing.publish_json(monotonic_us(), &listened).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let word_us = monotonic_us() + 5_000_000;
    let heard = json!({"score": 0.96, "ago_ms": 0, "word_us": word_us, "over": {"words": true}});
    stops.publish_json(monotonic_us(), &heard).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    lamp.says("l-1", "So.");
    let stop = lamp.settled("l-1").await;
    assert_eq!((stop.kind, stop.called.open), (Some(CallKind::Stop), false));
    let quiet = json!({"state": "listening"});
    voice.publish_json(monotonic_us(), &quiet).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    // Said again, as the first may have run out by now.
    lamp.room();
    lamp.says("l-2", "Can you pass me that?");
    assert_eq!(lamp.settled("l-2").await.kind, None);
    let told: Vec<bool> = (model.asked().iter())
        .map(|ask| ask.words.contains("much like \"stop\" or \"wait\""))
        .collect();
    assert_eq!(told, [true, false]);
}

/// Put to sleep it wakes at its name. It listens, and who the next line is for is asked: a television's is
/// nobody's call, and theirs needs no second "Hey Lamp" (Hear 2, 28 Dec: the news was answered, and nobody had been asked).
/// Its name once more is a call. A name from before its sleep, with a hand that wakes it, opens nothing here:
/// that hand asks by itself.
#[tokio::test]
async fn woken_by_its_name_it_listens_and_asks_who_the_next_line_is_for() {
    let model = Scripted::new(vec![
        Turn::says(&["radio"]),
        Turn::says(&["lamp"]),
        Turn::says(&["person"]),
    ]);
    let mut lamp = Lamp::new("woken", Some(model.clone()));
    lamp.room();
    let mut gate = (lamp.bus)
        .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")
        .unwrap();
    let mut names = (lamp.bus)
        .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
        .unwrap();
    let mut opens = (lamp.bus)
        .subscribe_typed(CallOpen::TOPIC, "test", CallOpen::TYPE)
        .unwrap();
    let mut told = move || {
        let said = std::iter::from_fn(|| opens.recv(Duration::ZERO).unwrap());
        said.filter_map(|said| said.parse::<CallOpen>().unwrap().open)
            .last()
            .map(|ear| ear.why)
    };
    let wait = || tokio::time::sleep(Duration::from_millis(100));
    let asleep = json!({"open": false, "why": "put_to_sleep", "name": true});
    let awake = json!({"open": true});
    let name = json!({"score": 0.96, "ago_ms": 0});
    // Both read in one go, as by a mind that is behind.
    names.publish_json(monotonic_us(), &name).unwrap();
    gate.publish_json(monotonic_us() + 1, &asleep).unwrap();
    wait().await;
    gate.publish_json(monotonic_us(), &awake).unwrap();
    wait().await;
    assert_eq!(told(), None, "a hand woke it");
    gate.publish_json(monotonic_us(), &asleep).unwrap();
    wait().await;
    names.publish_json(monotonic_us(), &name).unwrap();
    gate.publish_json(monotonic_us(), &awake).unwrap();
    let by = Instant::now() + Duration::from_secs(10);
    let why = loop {
        let why = told();
        if why.is_some() || Instant::now() > by {
            break why;
        }
        wait().await;
    };
    assert_eq!(why, Some(CalledWhy::Name), "its name woke it");
    let said = [
        ("l-1", "And now the weather for tomorrow.", None),
        ("l-2", "What time is it?", Some(CalledWhy::ForMe)),
        ("l-3", "Shall we eat something?", None),
    ];
    for (line, words, why) in said {
        lamp.room();
        lamp.says(line, words);
        let called = lamp.settled(line).await.called;
        assert_eq!(called.why.filter(|_| called.open), why, "{words}");
    }
    assert_eq!(model.asked().len(), 3);
    // Called once more it is their call, as ever, and nobody is asked.
    names.publish_json(monotonic_us(), &name).unwrap();
    wait().await;
    lamp.room();
    lamp.says("l-4", "Lamp, what time is it?");
    let called = lamp.settled("l-4").await.called;
    assert_eq!(
        (called.why, model.asked().len()),
        (Some(CalledWhy::Name), 3)
    );
}

/// Two hands while the voice says that it speaks. The gate asks a stop for the first, and it calls nothing. It asks none
/// for the second, for its words were over as it read that hand: it stopped nothing, and calls the next line.
#[tokio::test]
async fn a_tap_calls_when_the_gate_asked_no_stop_for_that_hand() {
    let model = Scripted::new(vec![Turn::says(&["person"]), Turn::says(&["person"])]);
    let mut lamp = Lamp::new("whose-stop", Some(model));
    lamp.room();
    let mut voice = (lamp.bus)
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let mut touches = (lamp.bus)
        .publisher_declared(TouchEvent::TOPIC, &TouchEvent::declaration(), "controls")
        .unwrap();
    let mut gate = (lamp.bus)
        .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "gate")
        .unwrap();
    let mut opens = (lamp.bus)
        .subscribe_typed(CallOpen::TOPIC, "test", CallOpen::TYPE)
        .unwrap();
    // Whether any said since the last look has the ear open, and why.
    let mut told = move || {
        let said = std::iter::from_fn(|| opens.recv(Duration::ZERO).unwrap());
        said.filter_map(|said| said.parse::<CallOpen>().unwrap().open)
            .last()
            .map(|ear| ear.why)
    };
    let mut taps = |contact: u64, stopped: bool| {
        let now = monotonic_us();
        let began_us = now - 100_000;
        let tap = json!({"stamp": {"clock_id": "t", "at_us": now, "sequence": contact}, "session_id": "s",
            "reader_session_id": "r", "enabled": true, "source": "head", "name": "head", "contact_id": contact,
            "gesture": "tap", "when_speaking": "stop", "when_quiet": "attend", "when_asleep": null,
            "began_us": began_us, "observed_us": now, "released_us": now, "active_mask": 1, "active_names": ["top"],
            "position": null, "toward_pad": null, "distance": 0.0, "speed": 0.0});
        if stopped {
            let stop = GateStop {
                id: format!("touch-{now}"),
                by: StopBy::Touch,
                at_us: now,
                said_us: Some(began_us),
            };
            gate.publish_json(now, &stop.asks()).unwrap();
        }
        touches.publish_json(now, &tap).unwrap();
    };
    voice
        .publish_json(monotonic_us(), &json!({"state": "speaking"}))
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    taps(1, true);
    tokio::time::sleep(Duration::from_millis(100)).await;
    lamp.says("l-1", "What time is it?");
    let stopped = lamp.settled("l-1").await;
    assert_ne!(stopped.called.why, Some(CalledWhy::Touch));
    assert_eq!(told(), None, "a tap that stopped it opens nothing");
    lamp.room();
    taps(2, false);
    let by = Instant::now() + Duration::from_secs(10);
    let why = loop {
        let why = told();
        if why.is_some() || Instant::now() > by {
            break why;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    };
    assert_eq!(why, Some(CalledWhy::Touch), "before a word is said");
    lamp.says("l-2", "What time is it?");
    let stopped_nothing = lamp.settled("l-2").await;
    assert_eq!(stopped_nothing.called.why, Some(CalledWhy::Touch));
}

/// "Stop" over its story, which no line has: the model is asked by what stood in that sound, with the lamp's own words of
/// that moment beside it, and the stop is said before the word is known. Its next word is one of the story: nothing is said.
#[tokio::test]
async fn a_stop_word_over_its_story_is_asked_about_with_what_it_was_saying() {
    let model = Scripted::new(
        ["stop", "no", "wait", "no"]
            .map(|word| Turn::says(&[word]))
            .to_vec(),
    );
    let mut lamp = Lamp::new("over", Some(model.clone()));
    lamp.room();
    let bus = lamp.bus.clone();
    let says = |topic: &str, of: &pai_bus::Declaration, who: &str| {
        bus.publisher_declared(topic, of, who).unwrap()
    };
    let mut known = bus.subscribe(StopSettled::TOPIC, "test").unwrap();
    let mut stops = says(StopHeard::TOPIC, &StopHeard::declaration(), "stop");
    let mut hearing = says(HearingHeard::TOPIC, &HearingHeard::declaration(), "hear");
    let mut read = says(HearingWord::TOPIC, &HearingWord::declaration(), "hear");
    let mut saying = says(VoiceSaying::TOPIC, &VoiceSaying::declaration(), "speak");
    let mut played = says(
        SpeakerPlayed::TOPIC,
        &told_whole(SpeakerPlayed::declaration()),
        "sound",
    );
    let story_us = monotonic_us();
    let piece = json!({"of": "say-1", "at": 0, "words": "and then the little fox", "from": 0, "to": 48_000});
    saying.publish_json(story_us, &piece).unwrap();
    let sound = SpeakerPlayed {
        of: Some("say-1".into()),
        from: 0,
        to: 48_000,
        start_us: story_us,
        end_us: story_us + 2_000_000,
        level: 0.5,
        coming: Vec::new(),
        ended: None,
    };
    played.publish_json(story_us, &sound).unwrap();
    // What it says is read by the time a line said after it is judged.
    lamp.says("l-0", "Hey Lamp.");
    lamp.settled("l-0").await;
    while lamp.verdicts.recv(Duration::ZERO).unwrap().is_some() {}
    // The word's sound begins behind that line: nobody speaks in it.
    let from_us = monotonic_us();
    for (word_us, words, kind, asked_before) in [
        (
            story_us + 1_900_000,
            Some("then the little stop fox"),
            Some(CallKind::Stop),
            0,
        ),
        (story_us + 1_950_000, Some("the little fox"), None, 2),
        // The better reader couldn't read this one: the quick reading is asked about after all.
        (story_us + 1_970_000, None, Some(CallKind::Pause), 2),
    ] {
        lamp.room();
        let listened = json!({"until_us": word_us - 1});
        hearing.publish_json(monotonic_us(), &listened).unwrap();
        let heard = json!({"score": 0.9, "ago_ms": 0, "word_us": word_us, "over": {"words": true}});
        stops.publish_json(monotonic_us(), &heard).unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        // By the quick reading nobody is asked: the ears noticed nobody there.
        let mut around = json!({"word_us": word_us, "from_us": from_us, "until_us": story_us + 2_000_000,
            "words": "the little wait", "first": true});
        read.publish_json(monotonic_us(), &around).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(model.asked().len(), asked_before);
        around["first"] = false.into();
        around["words"] = words.into();
        around["words_unknown"] = words.is_none().into();
        read.publish_json(monotonic_us(), &around).unwrap();
        until(&mut known, word_us).await;
        // Said on another topic than that the word is known, so it may come a moment later.
        let within = kind.map_or(Duration::ZERO, |_| Duration::from_secs(5));
        let said = lamp.verdicts.recv(within).unwrap();
        let said = said.map(|said| said.parse::<CallVerdict>().unwrap());
        let of = said.map(|said| (said.line, said.kind, said.ended_us));
        assert_eq!(
            of,
            kind.map(|kind| (String::new(), Some(kind), Some(word_us)))
        );
    }
    let asked = model.asked();
    assert_eq!(asked.len(), 4, "its own words alone ask nothing");
    assert!(
        asked[3]
            .words
            .contains("Your microphone heard: \"the little wait\""),
        "{}",
        asked[3].words
    );
    assert_eq!(
        asked[1].words,
        "You were saying: \"and then the little fox\"\nYour microphone heard: \"then the little stop fox\"\n\
         What differs: \"stop\", where you said nothing else.\nYour ears noticed nobody speaking just then.\n\
         Is all of it your own voice?"
    );
    // The name, and the better reader couldn't read that one either: by the quick reader's "wait" nobody is asked.
    lamp.room();
    let word_us = monotonic_us();
    let name = json!({"score": 0.99, "ago_ms": 0});
    says(NameHeard::TOPIC, &NameHeard::declaration(), "name")
        .publish_json(word_us + 100_000, &name)
        .unwrap();
    let heard = json!({"score": 0.9, "ago_ms": 0, "word_us": word_us, "over": {"words": true}});
    stops.publish_json(monotonic_us(), &heard).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    for first in [true, false] {
        let mut around = json!({"word_us": word_us, "from_us": from_us, "until_us": word_us + 1, "words_unknown": !first});
        if first {
            around["words"] = "the little wait".into();
            around["first"] = true.into();
        }
        read.publish_json(monotonic_us(), &around).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    assert_eq!(model.asked().len(), 4, "the name was a \"wait\"");
}

/// A noise opened the line, and the lamp's answer began behind that and before the line's end: "One oh four" was read as "104.",
/// taken for somebody's, and it broke off its own answer (the test lamp, 29 Dec). So it is asked whether they are its own words. Of
/// what it says after the line's end nothing is asked.
#[tokio::test]
async fn its_voice_that_began_behind_the_last_sound_of_a_line_is_asked_about() {
    for (ended_ms, own) in [(2_070, true), (900, false)] {
        let model = Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["yes"])]);
        let mut lamp = Lamp::new(&format!("behind-{own}"), Some(model.clone()));
        lamp.room();
        let bus = lamp.bus.clone();
        let says = |topic: &str, of: &pai_bus::Declaration, who: &str| {
            bus.publisher_declared(topic, of, who).unwrap()
        };
        let mut turns = says(
            HearingTurn::TOPIC,
            &told_whole(HearingTurn::declaration()),
            "hear",
        );
        let mut saying = says(VoiceSaying::TOPIC, &VoiceSaying::declaration(), "speak");
        let mut played = says(
            SpeakerPlayed::TOPIC,
            &told_whole(SpeakerPlayed::declaration()),
            "sound",
        );
        let start_us = monotonic_us() - 2_500_000;
        let turn = |state: &str, since_us: u64| json!({"line": "l-1", "state": state, "since_us": since_us});
        turns
            .publish_json(monotonic_us(), &turn("speaking", start_us))
            .unwrap();
        let piece =
            json!({"of": "say-1", "at": 0, "words": "One oh four at", "from": 0, "to": 19_200});
        saying.publish_json(monotonic_us(), &piece).unwrap();
        let sound = SpeakerPlayed {
            of: Some("say-1".into()),
            from: 0,
            to: 19_200,
            start_us: start_us + 1_200_000,
            end_us: start_us + 2_000_000,
            level: 0.5,
            coming: Vec::new(),
            ended: None,
        };
        played.publish_json(monotonic_us(), &sound).unwrap();
        let ended = turn("ended", start_us + ended_ms * 1_000);
        turns.publish_json(monotonic_us(), &ended).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let over = json!({"line": "l-1", "final": true, "called": {"open": false, "why": null}, "who": null,
            "start_us": start_us, "words": "104.", "sound": {"for_ms": 560, "heard_by": "nova"}});
        lamp.lines.publish_json(monotonic_us(), &over).unwrap();
        let verdict = lamp.settled("l-1").await;
        assert_eq!(verdict.called.open, !own, "{verdict:?}");
        let asked = model.asked();
        assert_eq!(asked.len(), if own { 2 } else { 1 });
        // Whom it was for is asked as ever: it wasn't speaking over them.
        assert!(
            !asked[0].words.contains("One oh four"),
            "{}",
            asked[0].words
        );
        if own {
            assert!(
                asked[1]
                    .words
                    .contains("You were saying: \"One oh four at\""),
                "{}",
                asked[1].words
            );
        }
    }
}

/// The same where it was speaking already as the noise came: "Sure." was over it, and "One oh four" behind it. Both are asked about.
#[tokio::test]
async fn its_voice_that_went_on_behind_the_last_sound_is_asked_about_whole() {
    for (ended_ms, own) in [(2_070, true)] {
        let model = Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["yes"])]);
        let mut lamp = Lamp::new(&format!("went-on-{own}"), Some(model.clone()));
        lamp.room();
        let bus = lamp.bus.clone();
        let says = |topic: &str, of: &pai_bus::Declaration, who: &str| {
            bus.publisher_declared(topic, of, who).unwrap()
        };
        let mut turns = says(
            HearingTurn::TOPIC,
            &told_whole(HearingTurn::declaration()),
            "hear",
        );
        let mut saying = says(VoiceSaying::TOPIC, &VoiceSaying::declaration(), "speak");
        let mut played = says(
            SpeakerPlayed::TOPIC,
            &told_whole(SpeakerPlayed::declaration()),
            "sound",
        );
        let start_us = monotonic_us() - 2_500_000;
        let turn = |state: &str, since_us: u64| json!({"line": "l-1", "state": state, "since_us": since_us});
        turns
            .publish_json(monotonic_us(), &turn("speaking", start_us))
            .unwrap();
        for (at, words, from, to) in [
            (0, "Sure.", 0, 9_600),
            (6, "One oh four at", 24_000, 43_200),
        ] {
            let piece = json!({"of": "say-1", "at": at, "words": words, "from": from, "to": to});
            saying.publish_json(monotonic_us(), &piece).unwrap();
        }
        let sound = SpeakerPlayed {
            of: Some("say-1".into()),
            from: 0,
            to: 43_200,
            start_us: start_us + 100_000,
            end_us: start_us + 1_900_000,
            level: 0.5,
            coming: Vec::new(),
            ended: None,
        };
        played.publish_json(monotonic_us(), &sound).unwrap();
        let ended = turn("ended", start_us + ended_ms * 1_000);
        turns.publish_json(monotonic_us(), &ended).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let over = json!({"line": "l-1", "final": true, "called": {"open": false, "why": null}, "who": null,
            "start_us": start_us, "words": "104.", "sound": {"for_ms": 560, "heard_by": "nova"}});
        lamp.lines.publish_json(monotonic_us(), &over).unwrap();
        let verdict = lamp.settled("l-1").await;
        assert_eq!(verdict.called.open, !own, "{verdict:?}");
        let asked = model.asked();
        assert_eq!(asked.len(), if own { 2 } else { 1 });
        let all = asked
            .iter()
            .map(|asked| asked.words.as_str())
            .collect::<Vec<_>>()
            .join("\n--\n");
        assert!(
            asked
                .iter()
                .any(|asked| asked.words.contains("Are these your own words")
                    && asked.words.contains("One oh four")),
            "{all}"
        );
    }
}

/// "Stop" by the quicker reader's words ends the story, and the better reading that follows asks nothing more.
#[tokio::test]
async fn a_stop_word_is_known_by_its_first_reading() {
    let model = Scripted::new(vec![Turn::says(&["stop"])]);
    let mut lamp = Lamp::new("first", Some(model.clone()));
    lamp.room();
    let bus = lamp.bus.clone();
    let says = |topic: &str, of: &pai_bus::Declaration, who: &str| {
        bus.publisher_declared(topic, of, who).unwrap()
    };
    let mut known = bus.subscribe(StopSettled::TOPIC, "test").unwrap();
    let mut stops = says(StopHeard::TOPIC, &StopHeard::declaration(), "stop");
    let mut hearing = says(HearingHeard::TOPIC, &HearingHeard::declaration(), "hear");
    let mut read = says(HearingWord::TOPIC, &HearingWord::declaration(), "hear");
    let word_us = monotonic_us();
    hearing
        .publish_json(monotonic_us(), &json!({"until_us": word_us - 1}))
        .unwrap();
    let heard = json!({"score": 0.9, "ago_ms": 0, "word_us": word_us, "over": {"words": true}});
    stops.publish_json(monotonic_us(), &heard).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut around = json!({"word_us": word_us, "from_us": word_us - 2_000_000, "until_us": word_us,
        "words": "little stop fox", "first": true});
    read.publish_json(monotonic_us(), &around).unwrap();
    until(&mut known, word_us).await;
    let said = lamp.verdicts.recv(Duration::ZERO).unwrap().unwrap();
    let said = said.parse::<CallVerdict>().unwrap();
    assert_eq!(
        (said.kind, said.ended_us),
        (Some(CallKind::Stop), Some(word_us))
    );
    around["first"] = false.into();
    around["words"] = "little top fox".into();
    lamp.room();
    read.publish_json(monotonic_us(), &around).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(model.asked().len(), 1);
    assert!(lamp.verdicts.recv(Duration::ZERO).unwrap().is_none());
}

/// The better words at a pause aren't how the line's second reading went: more may be said, and it is over later.
#[test]
fn better_words_at_a_pause_end_no_line() {
    let mut line = json!({"line": "l-1", "final": false, "called": {"open": false, "why": null}, "who": null,
        "start_us": 1_000, "words": "Hey Lamp, what's this?", "until_us": 2_000, "again": "better"});
    let read = |line: &serde_json::Value| {
        let line: HearingLine = serde_json::from_value(line.clone()).unwrap();
        assert_eq!(line.check(), Ok(()));
        aloud::how_it_went(&line).map(|went| went.words)
    };
    assert_eq!(read(&line), None);
    line["final"] = true.into();
    line["until_us"] = serde_json::Value::Null;
    assert_eq!(read(&line).as_deref(), Some("Hey Lamp, what's this?"));
}

/// Until `stop/settled` says that every word up to `until_us` is known.
async fn until(known: &mut Subscriber, until_us: u64) {
    let by = Instant::now() + Duration::from_secs(5);
    loop {
        assert!(Instant::now() < by, "{until_us} is never said");
        while let Some(said) = known.recv(Duration::ZERO).unwrap() {
            if said.parse::<StopSettled>().unwrap().until_us == until_us {
                return;
            }
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// `stop/settled` says up to which word it is known what each was (contract 0.338): not of one the ears
/// aren't past yet, and of it once they are and nobody spoke. One the gate holds for and nobody read is
/// a stop, said before it is known.
#[tokio::test]
async fn a_stop_word_is_settled_once_the_ears_say_nobody_spoke() {
    let mut lamp = Lamp::new("known", None);
    let bus = lamp.bus.clone();
    let mut known = bus.subscribe(StopSettled::TOPIC, "test").unwrap();
    let mut stops = bus
        .publisher_declared(StopHeard::TOPIC, &StopHeard::declaration(), "stop")
        .unwrap();
    let mut hearing = bus
        .publisher_declared(HearingHeard::TOPIC, &HearingHeard::declaration(), "hear")
        .unwrap();
    let mut gate = bus
        .publisher_declared(GateHold::TOPIC, &GateHold::declaration(), "gate")
        .unwrap();
    until(&mut known, 0).await;
    let mut listened = |until_us: u64| {
        let heard = json!({"until_us": until_us});
        hearing.publish_json(monotonic_us(), &heard).unwrap();
    };
    listened(4_000);
    let heard = json!({"score": 0.96, "ago_ms": 0, "word_us": 5_000, "over": {"words": true}});
    stops.publish_json(monotonic_us(), &heard).unwrap();
    until(&mut known, 4_999).await;
    listened(5_100);
    until(&mut known, 5_000).await;
    assert!(lamp.verdicts.recv(Duration::ZERO).unwrap().is_none());
    let held = GateHold {
        scopes: vec!["move".into()],
        why: Some(GateHold::MAYBE_STOP.into()),
        word_us: Some(9_000),
        told_to_wait: None,
    };
    gate.publish_json(monotonic_us(), &held).unwrap();
    until(&mut known, 9_000).await;
    let said = lamp.verdicts.recv(Duration::ZERO).unwrap();
    let stop: CallVerdict = said.expect("said before it is known").parse().unwrap();
    assert_eq!(
        (stop.kind, stop.ended_us, stop.line.as_str()),
        (Some(CallKind::Stop), Some(9_000), "")
    );
}

/// `pai-hear` began again after its very first message, so its count is the same (Arena, 26 Dec: the lamp
/// stayed still for good). The line it had open is never over: the word in it was a stop.
#[tokio::test]
async fn a_stop_word_in_a_line_lost_with_the_ears_is_a_stop() {
    let mut lamp = Lamp::new("ears", None);
    let bus = lamp.bus.clone();
    let mut known = bus.subscribe(StopSettled::TOPIC, "test").unwrap();
    let mut stops = bus
        .publisher_declared(StopHeard::TOPIC, &StopHeard::declaration(), "stop")
        .unwrap();
    let ears = || {
        bus.publisher_declared(HearingHeard::TOPIC, &HearingHeard::declaration(), "hear")
            .unwrap()
    };
    until(&mut known, 0).await;
    // On the clock of now: a line that began long ago is given up.
    let now_us = monotonic_us();
    let ms = |ago: u64| now_us - ago * 1_000;
    let mut first = ears();
    let open = json!({"until_us": ms(1), "line": {"id": "l-1", "start_us": ms(5)}});
    first.publish_json(monotonic_us(), &open).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let heard = json!({"score": 0.96, "ago_ms": 0, "word_us": ms(2), "over": {"words": true}});
    stops.publish_json(monotonic_us(), &heard).unwrap();
    until(&mut known, ms(2) - 1).await;
    drop(first);
    let mut second = ears();
    let past_it = json!({"until_us": now_us});
    second.publish_json(monotonic_us(), &past_it).unwrap();
    until(&mut known, ms(2)).await;
    let said = lamp.verdicts.recv(Duration::ZERO).unwrap();
    let stop: CallVerdict = said.expect("said before it is known").parse().unwrap();
    assert_eq!(
        (stop.kind, stop.ended_us),
        (Some(CallKind::Stop), Some(ms(2)))
    );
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

/// A hello never shows as speech on `voice/state`: `voice/line` tells the judge that it plays, and
/// `act/progress` that it is over.
#[tokio::test]
async fn a_stop_over_a_line_of_its_own_is_one_until_that_line_is_over() {
    let mut lamp = Lamp::new("hello", None);
    lamp.room();
    let mut hellos = (lamp.bus)
        .publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice")
        .unwrap();
    let mut ends = (lamp.bus)
        .publisher_declared(ActProgress::TOPIC, &ActProgress::declaration(), "voice")
        .unwrap();
    let began = json!({"text": "Good morning.", "by": "skill", "source": "exact", "app": "mind", "ask": "hello-1"});
    hellos.publish_json(monotonic_us(), &began).unwrap();
    // Its first sound is no end of it.
    let heard = json!({"id": "hello-1", "kind": "speech", "what": "say", "status": "started", "at_us": monotonic_us(), "took_ms": 1});
    ends.publish_json(monotonic_us(), &heard).unwrap();
    // Read first in each look: half a second is fifty of them, and one on a busy machine.
    tokio::time::sleep(Duration::from_millis(500)).await;
    lamp.says("l-1", "Hey Lamp, stop.");
    let over_it = lamp.settled("l-1").await;
    assert_eq!(over_it.kind, Some(CallKind::Stop));
    assert_eq!(over_it.over, [OverWhat::Words]);
    let end = json!({"id": "hello-1", "kind": "speech", "what": "say", "status": "stopped", "at_us": monotonic_us(), "took_ms": 100});
    ends.publish_json(monotonic_us(), &end).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    lamp.says("l-2", "Hey Lamp, what time is it?");
    let after = lamp.settled("l-2").await;
    assert_eq!(after.called.why, Some(CalledWhy::Name));
    assert!(after.over.is_empty());
}

/// Out of nothing, with no talk open and no name in it, a line is for somebody else nine times in ten: no answer is begun to it, at its pause
/// or at its end. Is it for the lamp all the same, the answer begins with the yes, at the pause as ever, and once. Called by its name it is begun
/// at once, before anybody has said whom it is for.
#[tokio::test]
async fn an_answer_is_begun_ahead_only_where_the_lamp_may_be_meant() {
    for (name, words, word, after_ms, asks) in [
        ("ahead-person", "what time is it?", "person", 0, 0),
        ("ahead-lamp", "what time is it?", "lamp", 400, 1),
        ("ahead-named", "Hey Lamp, what time is it?", "lamp", 0, 1),
    ] {
        let model = Arc::new(AtAPause {
            to_whom: Scripted::new(vec![
                Turn::says(&[&word[..2], &word[2..]])
                    .every(Duration::from_millis(200));
                2
            ]),
            finished: Scripted::new(vec![Turn::says(&["done"])]),
        });
        let talker = Scripted::new(vec![Turn::says(&["Half past nine."]); 2]);
        let mut lamp = Lamp::with_talker(name, Some(model.clone()), Some(talker.clone()));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        lamp.room();
        let began = Instant::now();
        let until_us = pause_with(&mut lamp, "l-1", None, words);
        if asks > 0 {
            talk_begun(&talker).await;
            let took = began.elapsed();
            assert!(took >= Duration::from_millis(after_ms), "{name}: {took:?}");
        }
        wait_for_pause(&mut pauses, until_us).await;
        let over = json!({"line": "l-1", "final": true, "called": {"open": false, "why": null},
            "who": null, "start_us": until_us - 900_000, "words": words});
        lamp.lines.publish_json(monotonic_us(), &over).unwrap();
        let open = lamp.settled("l-1").await.called.open;
        assert_eq!(open, asks > 0, "{name}");
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(talker.asked().len(), asks, "{name}");
    }
}

/// Said to the lamp out of nothing, and over before the judge's yes: the answer is begun with that yes, while the better words are still
/// out, and not only once they are there. The same words take it up, others begin it anew, and a "no" begins none.
#[tokio::test]
async fn the_yes_begins_the_answer_while_the_better_words_are_still_out() {
    let words = "what time is it?";
    for (name, word, better, asks) in [
        ("yes-same", "lamp", words, vec![words]),
        (
            "yes-other",
            "lamp",
            "what time is it in Rome?",
            vec![words, "what time is it in Rome?"],
        ),
        ("yes-no", "person", words, vec![]),
    ] {
        for paused in [true, false] {
            let model = Arc::new(AtAPause {
                to_whom: Scripted::new(vec![
                    Turn::says(&[&word[..2], &word[2..]])
                        .every(Duration::from_millis(100));
                    3
                ]),
                finished: Scripted::new(vec![Turn::says(&["done"]); 2]),
            });
            let talker = Scripted::new(vec![Turn::says(&["Half past nine."]); 3]);
            let case = format!("{name}-{paused}");
            let mut lamp = Lamp::with_talker(&case, Some(model.clone()), Some(talker.clone()));
            let mut decisions = lamp.bus.subscribe(crate::DECISION_TOPIC, "test").unwrap();
            let answering = lamp.answering();
            lamp.room();
            let start_us = monotonic_us() - 900_000;
            if paused {
                let until_us = monotonic_us();
                let at_a_pause = json!({"line": "l-1", "final": false, "who": null, "start_us": start_us,
                    "called": {"open": false, "why": null}, "words": words, "until_us": until_us});
                lamp.lines.publish_json(until_us, &at_a_pause).unwrap();
            }
            // As the ear says it, with the line's one beginning.
            let reads = |lamp: &mut Lamp, words: &str, again: &str| {
                let by = if again == "better" {
                    "nova"
                } else {
                    "parakeet"
                };
                let over = json!({"line": "l-1", "final": true, "who": null, "start_us": start_us,
                    "called": {"open": false, "why": null}, "words": words, "again": again,
                    "sound": {"for_ms": 900, "heard_by": by}});
                lamp.lines.publish_json(monotonic_us(), &over).unwrap();
            };
            reads(&mut lamp, words, "coming");
            // The ear says ten times a second that it is still there.
            let by = Instant::now() + Duration::from_secs(if asks.is_empty() { 1 } else { 10 });
            while talker.asked().is_empty() && Instant::now() < by {
                reads(&mut lamp, words, "coming");
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            assert_eq!(
                talker.asked().len(),
                asks.len().min(1),
                "{case}: before the better words"
            );
            let by = Instant::now() + Duration::from_secs(10);
            let mut had = false;
            let mut decided = asks.is_empty();
            while !had || !decided {
                if !had {
                    reads(&mut lamp, better, "better");
                }
                while let Some(message) = lamp.verdicts.recv(Duration::ZERO).unwrap() {
                    had |= message.parse::<CallVerdict>().unwrap().again.is_some();
                }
                decided |= decisions.recv(Duration::ZERO).unwrap().is_some();
                assert!(Instant::now() < by, "{case}: never answered");
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
            let asked: Vec<String> = talker.asked().iter().map(|ask| ask.words.clone()).collect();
            assert_eq!(asked, asks, "{case}");
            lamp.stop.store(true, Ordering::Relaxed);
            answering.join().unwrap().unwrap();
        }
    }
}

/// The talker's model has the line while the other one still thinks whom it was said to, where a talk with the lamp is open.
#[tokio::test]
async fn the_talk_begins_beside_the_question() {
    let question = Scripted::new(vec![
        Turn::says(&["person"]).every(Duration::from_millis(500)),
    ]);
    let talker = Scripted::new(vec![Turn::says(&["Here you go."])]);
    let mut lamp = Lamp::with_talker("beside", Some(question.clone()), Some(talker.clone()));
    lamp.room_in_a_talk(None, true);
    lamp.says("l-1", "Can you pass me that?");
    talk_begun(&talker).await;
    let called = lamp.settled("l-1").await.called;
    assert!(!called.open, "{called:?}");
    let asked = talker.asked();
    assert_eq!(
        (asked.len(), asked[0].words.as_str()),
        (1, "Can you pass me that?")
    );
}

/// While they still speak the talk's model is asked, not the judge: its yes is told on the bus as a sign that calls nothing,
/// and the judge has the last word.
#[tokio::test]
async fn what_a_line_seems_is_told_while_they_speak_and_the_judge_settles_it() {
    for (word, open) in [("person", false), ("lamp", true)] {
        let judge = Scripted::new(vec![Turn::says(&[word])]);
        let talker = Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["Here you go."])]);
        let name = format!("seems-{word}");
        let mut lamp = Lamp::with_talker(&name, Some(judge.clone()), Some(talker.clone()));
        lamp.room();
        let so_far = json!({"line": "l-1", "final": false, "called": {"open": false},
            "start_us": monotonic_us(), "words": "Can you make", "opened": "person"});
        lamp.lines.publish_json(monotonic_us(), &so_far).unwrap();
        let by = Instant::now() + Duration::from_secs(10);
        let early = loop {
            assert!(Instant::now() < by, "nothing was told while they spoke");
            if let Some(message) = lamp.verdicts.recv(Duration::from_millis(1)).unwrap() {
                break message.parse::<CallVerdict>().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        };
        assert_eq!(early.check(), Ok(()));
        assert!(early.seems_for_it && !early.called.open && !early.settled);
        assert!(judge.asked().is_empty(), "the judge waits for the line");
        assert!(talker.asked()[0].words.ends_with("said: \"Can you make\""));
        lamp.says("l-1", "Can you make it warmer?");
        let settled = lamp.settled("l-1").await;
        assert_eq!((settled.called.open, settled.seems_for_it), (open, false));
        assert_eq!(judge.asked().len(), 1);
    }
}

/// The sound of its name called, and they talk on without a pause: by their words since then the talk's model has them for somebody else, and the
/// call is taken back while they still speak. Taken for nobody's it stands, as half a sentence to the lamp often is.
#[tokio::test]
async fn a_call_by_the_sound_is_taken_back_while_they_talk_on() {
    for (word, back) in [("person", true), ("nobody", false)] {
        let talker = Scripted::new(vec![Turn::says(&[word])]);
        let name = format!("talks-on-{word}");
        let judge = Scripted::new(vec![Turn::says(&["person"])]);
        let mut lamp = Lamp::with_talker(&name, Some(judge), Some(talker.clone()));
        lamp.room();
        let mut names = (lamp.bus)
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        let mut turns = (lamp.bus)
            .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "hear")
            .unwrap();
        let start_us = monotonic_us();
        let turn = json!({"line": "l-1", "state": "speaking", "since_us": start_us});
        turns.publish_json(start_us, &turn).unwrap();
        tokio::time::sleep(Duration::from_millis(60)).await;
        heard_the_name(&mut names).await;
        let by = Instant::now() + Duration::from_secs(10);
        let mut told = Vec::new();
        while told.is_empty() {
            assert!(Instant::now() < by, "its sound never called");
            told.extend(lamp.verdicts.recv(Duration::from_millis(5)).unwrap());
        }
        let first = told[0].parse::<CallVerdict>().unwrap();
        assert!(first.called.open && talker.asked().is_empty());
        // The first is the sound itself, written as something else.
        for words in ["Thailand.", "Thailand. The left one, Ann, not"] {
            let so_far = json!({"line": "l-1", "final": false, "called": {"open": false},
                "start_us": start_us, "words": words, "opened": "person"});
            lamp.lines.publish_json(monotonic_us(), &so_far).unwrap();
        }
        let by = Instant::now() + Duration::from_secs(10);
        while talker.asked().is_empty() {
            assert!(Instant::now() < by, "nobody was asked");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        let next = std::iter::from_fn(|| lamp.verdicts.recv(Duration::ZERO).unwrap())
            .map(|message| message.parse::<CallVerdict>().unwrap());
        let taken = Vec::from_iter(next.map(|one| (one.called.open, one.settled)));
        assert_eq!(
            taken,
            if back { vec![(false, false)] } else { vec![] },
            "{word}"
        );
    }
}

/// Waits until `talker` was asked.
async fn talk_begun(talker: &Scripted) {
    let by = Instant::now() + Duration::from_secs(10);
    while talker.asked().is_empty() {
        assert!(Instant::now() < by, "the talk never began");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// The judge's yes finds the talk it began, and the answer goes on with it: the talker's model is
/// asked once. The two sides build the line apart, one from the line as it is over and one from the
/// settled verdict (Reviewer 1 on #12831).
#[tokio::test]
async fn a_yes_goes_on_with_the_talk_begun_beside_the_question() {
    let question = Scripted::new(vec![
        Turn::says(&["lamp"]).every(Duration::from_millis(300)),
    ]);
    let talker = Scripted::new(vec![Turn::says(&["On the shelf."])]);
    let mut lamp = Lamp::with_talker("yes", Some(question), Some(talker.clone()));
    let mut decisions = lamp.bus.subscribe(crate::DECISION_TOPIC, "test").unwrap();
    let answering = lamp.answering();
    lamp.room();
    lamp.says("l-1", "Where are my keys?");
    let by = Instant::now() + Duration::from_secs(10);
    let decision = loop {
        assert!(Instant::now() < by, "never answered");
        if let Some(message) = decisions.recv(Duration::from_millis(1)).unwrap() {
            break message.parse::<Decision>().unwrap();
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    };
    assert_eq!(decision.cause_id, "l-1");
    assert_eq!(talker.asked().len(), 1);
    lamp.stop.store(true, Ordering::Relaxed);
    answering.join().unwrap().unwrap();
}

/// A mute while the model is asked ends the question and the talk begun beside it at once, and the
/// line isn't called.
#[tokio::test]
async fn a_mute_ends_the_question_and_the_talk_beside_it() {
    let slow = |words| Turn::says(&[words]).every(Duration::from_secs(8));
    let question = Scripted::new(vec![slow("lamp")]);
    let talker = Scripted::new(vec![slow("On the shelf.")]);
    let mut lamp = Lamp::with_talker("mute", Some(question), Some(talker.clone()));
    let declared = GateSenses::declaration();
    let mut gate = lamp
        .bus
        .publisher_declared(GateSenses::TOPIC, &declared, "gate")
        .unwrap();
    // The gate reports both the state of the microphones and when a person
    // asked for quiet. A closed microphone alone no longer ends a talk.
    let mut speech = lamp
        .bus
        .publisher_declared(GateMaySay::TOPIC, &GateMaySay::declaration(), "gate")
        .unwrap();
    let mut say = |open: bool| {
        let at = monotonic_us();
        let why = (!open).then(|| "muted".into());
        gate.publish_json(
            at,
            &GateSenses {
                open,
                why,
                name: false,
            },
        )
        .unwrap();
        let may = GateMaySay {
            may: if open { MaySay::All } else { MaySay::Nothing },
            ends_before_us: (!open).then_some(at),
        };
        speech.publish_json(at, &may).unwrap();
    };
    say(true);
    lamp.room_in_a_talk(None, true);
    lamp.says("l-1", "Where are my keys?");
    talk_begun(&talker).await;
    let muted = Instant::now();
    say(false);
    let called = lamp.settled("l-1").await.called;
    assert!(!called.open, "{called:?}");
    assert!(muted.elapsed() < Duration::from_secs(2), "{muted:?}");
    let mind = lamp.mind.clone().unwrap();
    assert!(!mind.has_a_talk_begun("l-1"));
}

/// What the talker was asked, once it was asked `count` times and a moment more has passed.
async fn asked_of(talker: &Scripted, count: usize) -> Vec<String> {
    let by = Instant::now() + Duration::from_secs(10);
    while talker.asked().len() < count {
        assert!(Instant::now() < by, "asked {} times", talker.asked().len());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    (talker.asked().into_iter()).map(|ask| ask.words).collect()
}

/// A line of the first reader's is answered once, by what its second reading brought, however often
/// that is said and also when it is said before the line is settled (contract 0.265).
#[tokio::test]
async fn a_line_is_answered_once_by_its_second_reading_on_the_line_itself() {
    for (n, (again, words, answered)) in [
        (
            "better",
            Some("Hey Lamp, what time is it?"),
            "Hey Lamp, what time is it?",
        ),
        (
            "not_read",
            Some("Hey Lamp, what dime is it?"),
            "Hey Lamp, what dime is it?",
        ),
        // It was called by its name: what the first reader made of it is all there is.
        ("none", None, "Hey Lamp, what dime is it?"),
    ]
    .into_iter()
    .enumerate()
    {
        let talker = Scripted::new(vec![Turn::says(&["Ten."]), Turn::says(&["Twice."])]);
        // With no model to ask whom a line was said to, one with its name is still answered.
        let mut lamp = Lamp::with_talker(&format!("again{n}"), None, Some(talker.clone()));
        let answering = lamp.answering();
        lamp.room();
        let first = Some("Hey Lamp, what dime is it?");
        lamp.reads("l-1", first, None);
        lamp.settled("l-1").await;
        lamp.reads("l-1", first, Some("coming"));
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(talker.asked().is_empty(), "it waits for the better words");
        let had = lamp.read_until_had("l-1", words, again).await;
        assert!(had.called.open, "{had:?}");
        // The word that it is had was lost: it is said again, and nothing else happens.
        let had = lamp.read_until_had("l-1", words, again).await;
        assert!(had.called.open, "{had:?}");
        assert_eq!(asked_of(&talker, 1).await, [answered], "{again}");
        assert_eq!(lamp.mind.as_ref().unwrap().readings_waiting(), (0, 0));
        lamp.stop.store(true, Ordering::Relaxed);
        answering.join().unwrap().unwrap();
    }
}

/// The first reader misread the call, and the model took those words for a person's. The better ones open with the lamp's
/// name: the line is the lamp's by them, and they are what is answered, once (the lamp, 28 Dec 10:47).
#[tokio::test]
async fn a_misread_call_is_answered_by_its_better_words() {
    let talker = Scripted::new(vec![Turn::says(&["Ten."]); 3]);
    let model = Scripted::new(vec![Turn::says(&["person"])]);
    let mut lamp = Lamp::with_talker("misread", Some(model), Some(talker.clone()));
    let answering = lamp.answering();
    lamp.room();
    lamp.reads("l-1", Some("Amen. What time is it?"), Some("coming"));
    tokio::time::sleep(Duration::from_millis(300)).await;
    let better = "Hey, Lamp. What time is it?";
    let had = lamp.read_until_had("l-1", Some(better), "better").await;
    assert!(had.called.open, "{had:?}");
    let by = Instant::now() + Duration::from_secs(10);
    while talker.asked().last().is_none_or(|ask| ask.words != better) {
        assert!(Instant::now() < by, "the better words are never answered");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(lamp.mind.as_ref().unwrap().readings_waiting(), (0, 0));
    lamp.stop.store(true, Ordering::Relaxed);
    answering.join().unwrap().unwrap();
}

/// A sleeping lamp heard a sound surely like its name, and the quick reader couldn't read the line in time: the sound alone called it. The
/// better one has the words then. Where the name is among them they are answered; where it isn't, the judge is asked whose they are, and a
/// television's or two people's get no answer. No word at all is no failed hearing any more.
#[tokio::test]
async fn what_called_by_its_sound_alone_unread_is_asked_about_once_it_has_words() {
    for (n, (again, better, judge, answered)) in [
        (
            "better",
            Some("And that's the weather for Tuesday."),
            Some("radio"),
            false,
        ),
        (
            "better",
            Some("Did you lock the car?"),
            Some("person"),
            false,
        ),
        ("better", Some("What time is it?"), Some("lamp"), true),
        // No word of the judge's that says whose it is: the sound that is in doubt is no yes.
        (
            "better",
            Some("And that's the weather for Tuesday."),
            Some("hm"),
            false,
        ),
        ("better", Some("Hey Lamp, what time is it?"), None, true),
        ("none", None, None, true),
        ("not_read", None, None, true),
    ]
    .into_iter()
    .enumerate()
    {
        let model = Scripted::new(judge.into_iter().map(|one| Turn::says(&[one])).collect());
        let talker = Scripted::new(vec![Turn::says(&["Ten."]); 4]);
        let mut lamp = Lamp::with_talker(
            &format!("unread{n}"),
            Some(model.clone()),
            Some(talker.clone()),
        );
        let mut decisions = lamp.bus.subscribe(crate::DECISION_TOPIC, "test").unwrap();
        let answering = lamp.answering();
        lamp.room();
        let mut gate = (lamp.bus)
            .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")
            .unwrap();
        let mut names = (lamp.bus)
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        let start_us = monotonic_us();
        let name = json!({"score": 0.95, "ago_ms": 0});
        names.publish_json(start_us + 1_000, &name).unwrap();
        let opened = json!({"open": true, "why": "like_its_name"});
        gate.publish_json(monotonic_us(), &opened).unwrap();
        tokio::time::sleep(Duration::from_millis(60)).await;
        let over = json!({"line": "l-1", "final": true, "called": {"open": false, "why": null}, "who": null,
            "start_us": start_us, "words": null, "words_unknown": true, "sound": {"for_ms": 900, "heard_by": "parakeet"}});
        lamp.lines.publish_json(monotonic_us(), &over).unwrap();
        assert!(lamp.settled("l-1").await.called.open, "its sound called");
        gate.publish_json(monotonic_us(), &json!({"open": true}))
            .unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(talker.asked().is_empty(), "it waits for the better words");
        // The room lasts 3 s, and where it is older nobody can be asked: on a slow disk the test took longer than that to get here.
        lamp.room();
        let last = lamp.read_until_had("l-1", better, again).await;
        assert_eq!(last.called.open, answered, "{better:?}: {last:?}");
        assert_eq!(
            model.asked().len(),
            usize::from(judge.is_some()),
            "{better:?}"
        );
        let by = Instant::now() + Duration::from_secs(10);
        let decision = loop {
            assert!(Instant::now() < by, "{better:?}: nothing was decided");
            if let Some(message) = decisions.recv(Duration::from_millis(1)).unwrap() {
                break message.parse::<Decision>().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        };
        let quiet = (!answered).then_some(crate::quiet::TO_OTHERS);
        assert_eq!(decision.quiet.as_deref(), quiet, "{better:?}");
        // By the better words where there are any, and by nothing before. An answer begun beside the question may be thrown away.
        let asked = asked_of(&talker, usize::from(answered)).await;
        match better {
            Some(better) => assert!(asked.iter().all(|asked| asked == better), "{asked:?}"),
            None => {
                let failed = asked[0].contains("your hearing failed on it");
                assert_eq!(failed, again == "not_read", "{again}: {asked:?}");
            }
        }
        assert_eq!(lamp.mind.as_ref().unwrap().readings_waiting(), (0, 0));
        lamp.stop.store(true, Ordering::Relaxed);
        answering.join().unwrap().unwrap();
    }
}

/// The sound from before its ears opened never came, so the line begins behind the name. Its turn is over without a word, by which the gate
/// wakes the lamp, and that is known here before the line itself. The name that woke it is this line's all the same: it was let go as called
/// by nobody, and the lamp was awake and said nothing.
#[tokio::test]
async fn the_name_that_woke_it_is_the_lines_it_was_heard_with() {
    // Also where it is all read in one go, as on a lamp that was held up: that the line has begun, and that it is awake again.
    for in_one_go in [false, true] {
        named_behind(in_one_go).await;
    }
}

async fn named_behind(in_one_go: bool) {
    let mut lamp = Lamp::new(&format!("woke-behind-{in_one_go}"), None);
    lamp.room();
    let mut gate = (lamp.bus)
        .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")
        .unwrap();
    let mut names = (lamp.bus)
        .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
        .unwrap();
    let mut turns = (lamp.bus)
        .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "hear")
        .unwrap();
    let wait = || tokio::time::sleep(Duration::from_millis(60));
    gate.publish_json(
        monotonic_us(),
        &json!({"open": false, "why": "put_to_sleep", "name": true}),
    )
    .unwrap();
    // It sleeps well before anybody says its name.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let named_us = monotonic_us();
    names
        .publish_json(named_us, &json!({"score": 0.95, "ago_ms": 200}))
        .unwrap();
    wait().await;
    let opened = json!({"open": true, "why": "like_its_name"});
    gate.publish_json(monotonic_us(), &opened).unwrap();
    let start_us = named_us + 30_000;
    turns
        .publish_json(
            start_us,
            &json!({"line": "l-1", "state": "speaking", "since_us": start_us}),
        )
        .unwrap();
    // Its sound calls while they still speak: by then the line and the name are known here.
    let by = Instant::now() + Duration::from_secs(10);
    let early = |message: pai_bus::Message| message.parse::<CallVerdict>().unwrap().called.open;
    while !in_one_go
        && !lamp
            .verdicts
            .recv(Duration::from_millis(1))
            .unwrap()
            .is_some_and(early)
    {
        assert!(Instant::now() < by, "its sound never called");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    gate.publish_json(monotonic_us(), &json!({"open": true}))
        .unwrap();
    wait().await;
    let over = json!({"line": "l-1", "final": true, "called": {"open": false, "why": null}, "who": null,
        "start_us": start_us, "words": null, "words_unknown": true, "sound": {"for_ms": 900, "heard_by": "parakeet"}});
    lamp.lines.publish_json(monotonic_us(), &over).unwrap();
    assert_eq!(lamp.settled("l-1").await.called.why, Some(CalledWhy::Name));
    // It calls no line that comes after, as before: whom that one is for is asked.
    let next = json!({"line": "l-2", "final": true, "called": {"open": false, "why": null}, "who": null,
        "start_us": named_us + 400_000, "words": "Did you lock the car?"});
    lamp.lines.publish_json(monotonic_us(), &next).unwrap();
    assert!(!lamp.settled("l-2").await.called.open);
}

/// Only the model took the line for the lamp's, and by that it was read again: with other words, those are asked about before
/// anything is said to them. For somebody else, nothing is; for the lamp, or the same words, they are answered, once (the
/// lamp, 28 Dec 10:15 and 10:17: two words became another, nine became four, and both were answered). Let go, its last
/// verdict and its decision say that it was for somebody else, and to whoever reads them it isn't the lamp's any more. So it is where the
/// better reader finds no word in it: the world had somebody at the lamp, in a talk with it, by a line that nobody answered.
#[tokio::test]
async fn other_words_of_a_line_that_is_settled_are_asked_about_before_they_are_answered() {
    let first = "What time is it?";
    for (n, (better, second, asked)) in [
        (Some("I will be on time."), Some("person"), 2),
        (Some("What dime is it?"), Some("lamp"), 2),
        (Some("what time is it?"), None, 1),
        (None, None, 1),
        // The better words have the lamp's name: nobody is asked whose they are.
        (Some("Hey, Lamp. What time is it?"), None, 1),
    ]
    .into_iter()
    .enumerate()
    {
        let says = |one: &str| Turn::says(&[one]);
        let model = Scripted::new(
            [Some("lamp"), second]
                .into_iter()
                .flatten()
                .map(says)
                .collect(),
        );
        let talker = Scripted::new(vec![Turn::says(&["Ten."]); 4]);
        let mut lamp = Lamp::with_talker(
            &format!("others{n}"),
            Some(model.clone()),
            Some(talker.clone()),
        );
        let mut decisions = lamp.bus.subscribe(crate::DECISION_TOPIC, "test").unwrap();
        let answering = lamp.answering();
        lamp.room();
        lamp.reads("l-1", Some(first), None);
        assert!(lamp.settled("l-1").await.called.open);
        lamp.reads("l-1", Some(first), Some("coming"));
        let by = Instant::now() + Duration::from_secs(10);
        while lamp.mind.as_ref().unwrap().readings_waiting() != (1, 0) {
            assert!(Instant::now() < by, "{better:?}: it waits for no reading");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        let last = lamp
            .read_until_had("l-1", better, better.map_or("none", |_| "better"))
            .await;
        let let_go = match (better, second) {
            (None, _) => Some((pai_msgs::SaidTo::NotKnown, crate::quiet::NO_WORDS)),
            (_, Some("person")) => Some((pai_msgs::SaidTo::Person, crate::quiet::TO_OTHERS)),
            _ => None,
        };
        assert_eq!(last.called.open, let_go.is_none(), "{better:?}");
        assert_eq!(last.said_to, let_go.map(|(to, _)| to), "{better:?}");
        let by = Instant::now() + Duration::from_secs(10);
        let decision = loop {
            assert!(Instant::now() < by, "{better:?}: nothing was decided");
            if let Some(message) = decisions.recv(Duration::from_millis(1)).unwrap() {
                break message.parse::<Decision>().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        };
        assert_eq!(decision.cause_id, "l-1");
        assert_eq!(
            decision.quiet.as_deref(),
            let_go.map(|(_, why)| why),
            "{better:?}"
        );
        assert_eq!(model.asked().len(), asked, "{better:?}");
        assert_eq!(lamp.mind.as_ref().unwrap().readings_waiting(), (0, 0));
        lamp.stop.store(true, Ordering::Relaxed);
        answering.join().unwrap().unwrap();
    }
}

/// The better reading is there before the talk has the line, as it has it from the very verdict the reading is handed on with: 34 of
/// 60 plays had it so, and their last verdict said that the line was the lamp's (29 Dec, #13122). It says what the talk will make of
/// it: no line where the model alone had called and no word was read, and a call still where the reading failed or they are in need.
#[tokio::test]
async fn a_reading_that_is_there_before_the_talk_has_the_line_lets_it_go_too() {
    for (n, (first, again, open)) in [
        ("What time is it?", "none", false),
        ("What time is it?", "not_read", true),
        ("I want to die.", "none", true),
    ]
    .into_iter()
    .enumerate()
    {
        let model = Scripted::new(vec![Turn::says(&["lamp"]); 2]);
        let talker = Scripted::new(vec![Turn::says(&["Ten."]); 4]);
        let mut lamp = Lamp::with_talker(&format!("before{n}"), Some(model), Some(talker));
        lamp.room();
        // Settled by its first words. With the better ones said to come, the judge would wait for them, and take an ear that says
        // nothing for three seconds for gone: then that is how the reading went, and "none" came too late in 5 runs of 12.
        lamp.reads("l-1", Some(first), None);
        assert!(lamp.settled("l-1").await.called.open, "{first}");
        lamp.reads("l-1", Some(first), Some("coming"));
        // Nobody reads the verdicts for the talk here, so it never has the line.
        let last = lamp.read_until_had("l-1", None, again).await;
        assert_eq!(lamp.mind.as_ref().unwrap().readings_waiting(), (0, 1));
        assert_eq!(last.called.open, open, "{first} {again}");
        let to = (!open).then_some(pai_msgs::SaidTo::NotKnown);
        assert_eq!(last.said_to, to, "{first} {again}");
        lamp.stop.store(true, Ordering::Relaxed);
    }
}

/// Answers each of the two questions at a pause by its own script, whichever is asked first.
struct AtAPause {
    to_whom: Arc<Scripted>,
    finished: Arc<Scripted>,
}

impl Model for AtAPause {
    fn ask(&self, ask: crate::model::Ask) -> tokio::sync::mpsc::Receiver<crate::model::Piece> {
        use crate::for_me::{ANSWERS, AT_A_LONGER_PAUSE, AT_A_PAUSE, AT_A_PAUSE_YOURS, TALKS_ON};
        let asks = |question: &str| ask.messages[0]["content"] == question.trim_end();
        // Where the lamp waits for an answer: none of these lines is one.
        if asks(ANSWERS) || asks(TALKS_ON) {
            return Scripted::new(vec![Turn::says(&["no"])]).ask(ask);
        }
        let of_the_pause = [AT_A_PAUSE, AT_A_PAUSE_YOURS, AT_A_LONGER_PAUSE]
            .into_iter()
            .any(asks);
        let model = if of_the_pause {
            &self.finished
        } else {
            &self.to_whom
        };
        model.ask(ask)
    }
}

/// A model whose service has every question and answers none: how many it was asked, and how many somebody still waits for.
#[derive(Default)]
struct NeverAnswers {
    asked: Arc<AtomicUsize>,
    open: Arc<AtomicUsize>,
}

impl NeverAnswers {
    /// So many were asked in all, and so many are open now.
    async fn has(&self, asked: usize, open: usize) {
        let by = Instant::now() + Duration::from_secs(10);
        loop {
            let now = (
                self.asked.load(Ordering::SeqCst),
                self.open.load(Ordering::SeqCst),
            );
            if now == (asked, open) {
                return;
            }
            assert!(Instant::now() < by, "{now:?}, not {:?}", (asked, open));
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }
}

impl Model for NeverAnswers {
    fn ask(&self, _ask: crate::model::Ask) -> tokio::sync::mpsc::Receiver<crate::model::Piece> {
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        self.open.fetch_add(1, Ordering::SeqCst);
        self.asked.fetch_add(1, Ordering::SeqCst);
        let open = Arc::clone(&self.open);
        tokio::spawn(async move {
            tx.closed().await;
            open.fetch_sub(1, Ordering::SeqCst);
        });
        rx
    }
}

/// They speak on after a pause, and the line is over at last: what was asked of the pause before is closed at the model too,
/// so no more questions stand there than somebody waits for. With no talk open that is one at a pause, whom the words are for;
/// in a talk whether they have finished is asked beside it.
#[tokio::test]
async fn a_question_nobody_waits_for_is_closed() {
    for (name, talk, each) in [("closed", false, 1), ("closed-in-a-talk", true, 2)] {
        let model = Arc::new(NeverAnswers::default());
        let mut lamp = Lamp::new(name, Some(model.clone()));
        lamp.room_in_a_talk(None, talk);
        pause_from(&mut lamp, "l-1", None);
        model.has(each, each).await;
        for (pauses, words) in [
            (2, "what time is it in"),
            (3, "what time is it in London"),
            (4, "what time is it in London or"),
        ] {
            pause_with(&mut lamp, "l-1", None, words);
            model.has(each * pauses, each).await;
        }
        lamp.says("l-1", "what time is it in London or Paris?");
        // Whom the whole line was said to.
        model.has(4 * each + 1, 1).await;
    }
}

/// Faint sounds that come faster than the model answers: what it says of the words at the first pause ends the line at the
/// one it is in, though that one was asked about for itself (Reviewer 1 on #13006, 27 Dec).
#[tokio::test]
async fn a_sound_without_a_word_closes_no_question_about_the_words() {
    let model = Arc::new(AtAPause {
        to_whom: Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["lamp"])]),
        finished: Scripted::new(vec![
            Turn::says(&["done"]).every(Duration::from_millis(600)),
            Turn::says(&["done"]).every(Duration::from_secs(60)),
        ]),
    });
    let mut lamp = Lamp::new("sound-between", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    pauses_there(&mut lamp, "l-1");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let until_us = pause_from(&mut lamp, "l-1", None);
    let (_, said) = wait_for_pause(&mut pauses, until_us).await;
    assert_eq!((said.until_us, said.finished), (until_us, Finished::Yes));
}

/// The name in an open line's words, as `pai-hear` tells them, is said on the bus as a call while the line
/// is open, with no model there; its sound was never heard.
#[tokio::test]
async fn a_line_that_opens_with_its_name_is_a_call_before_it_is_over() {
    let mut lamp = Lamp::new("so-far", None);
    let mut slowest = Duration::ZERO;
    for n in 0..20 {
        let line = format!("l-{n}");
        let open = json!({"line": line, "final": false, "called": {"open": false},
            "start_us": monotonic_us(), "words": "Hey Lamp,", "opened": "person"});
        lamp.lines.publish_json(monotonic_us(), &open).unwrap();
        let from = Instant::now();
        let early = loop {
            assert!(from.elapsed() < Duration::from_secs(5), "never called");
            if let Some(message) = lamp.verdicts.recv(Duration::from_millis(1)).unwrap() {
                let verdict: CallVerdict = message.parse().unwrap();
                if verdict.line == line {
                    break verdict;
                }
            }
        };
        slowest = slowest.max(from.elapsed());
        assert_eq!(early.called.why, Some(CalledWhy::Name));
        assert!(!early.settled);
        assert!(!early.name_confirmed);
        lamp.says(&line, "Hey Lamp, what time is it?");
        let final_call = lamp.settled(&line).await;
        assert!(
            final_call.called.open && final_call.name_confirmed,
            "{final_call:?}"
        );
    }
    eprintln!("called at most {slowest:?} after the words");
}

/// What is said of a pause next, but that it is being asked about.
fn answer(pauses: &mut Subscriber) -> Option<CallPause> {
    let said = pauses.recv(Duration::from_millis(1)).unwrap()?;
    let said: CallPause = said.parse().unwrap();
    (said.finished != Finished::Asked).then_some(said)
}

/// Said on an open line: until when its words are.
async fn paused(lamp: &mut Lamp, pauses: &mut Subscriber) -> (u64, CallPause) {
    paused_in(lamp, pauses, "l-1").await
}

/// `line`, still open, pauses with its words so far: since when.
fn pauses_there(lamp: &mut Lamp, line: &str) -> u64 {
    lamp.room();
    pause_from(lamp, line, None)
}

fn pause_from(lamp: &mut Lamp, line: &str, voice: Option<u64>) -> u64 {
    pause_with(lamp, line, voice, "what time is it?")
}

fn pause_with(lamp: &mut Lamp, line: &str, voice: Option<u64>, words: &str) -> u64 {
    let until_us = monotonic_us();
    let sound = voice.map(|voice| json!({"for_ms":900, "voice":voice}));
    let line = json!({"line": line, "final": false, "called": {"open": false, "why": null},
        "who": null, "start_us": until_us - 900_000, "words": words,
        "until_us": until_us, "sound": sound});
    lamp.lines.publish_json(monotonic_us(), &line).unwrap();
    until_us
}

async fn paused_in(lamp: &mut Lamp, pauses: &mut Subscriber, line: &str) -> (u64, CallPause) {
    let until_us = pauses_there(lamp, line);
    wait_for_pause(pauses, until_us).await
}

async fn wait_for_pause(pauses: &mut Subscriber, until_us: u64) -> (u64, CallPause) {
    let by = Instant::now() + Duration::from_secs(10);
    loop {
        assert!(Instant::now() < by, "the pause was never answered");
        if let Some(said) = answer(pauses) {
            return (until_us, said);
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// A first voice where nobody was known changes the question. A new
/// number for the only voice in the room leaves it as "voice A".
/// The two calls disagree so the outcome identifies which answer counted.
#[tokio::test]
async fn the_judge_gets_the_voice_that_arrives_with_the_final_line() {
    for (name, voice, first, last, open) in [
        ("new-voice", None, "lamp", "person", false),
        ("late-voice", None, "person", "lamp", true),
        ("same-label", Some(60), "person", "lamp", false),
    ] {
        let to_whom = Scripted::new(vec![Turn::says(&[first]), Turn::says(&[last])]);
        let model = Arc::new(AtAPause {
            to_whom: to_whom.clone(),
            finished: Scripted::new(vec![Turn::says(&["done"])]),
        });
        let mut lamp = Lamp::new(name, Some(model));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        lamp.room();
        let until = pause_from(&mut lamp, "l-1", voice);
        wait_for_pause(&mut pauses, until).await;
        let over = json!({"line":"l-1", "final":true, "called":{"open":false},
            "start_us":until - 900_000, "words":"what time is it?",
            "sound":{"for_ms":900, "voice":61}});
        lamp.lines.publish_json(monotonic_us(), &over).unwrap();
        assert_eq!(lamp.settled("l-1").await.called.open, open);
        let asked = to_whom.asked();
        if voice.is_some() {
            assert_eq!(asked.len(), 1);
            assert!(asked[0].words.contains("Just now, voice A said:"));
        } else {
            assert_eq!(asked.len(), 2);
            assert!(asked[0].words.contains("Just now, somebody said:"));
            assert!(asked[1].words.contains("Just now, voice A said:"));
        }
    }
}

/// A lamp reply reached the world after the pause. Without any new word
/// or speaker on the current line, the first verdict has still gone stale.
#[tokio::test]
async fn a_reply_that_reaches_the_world_after_the_pause_changes_the_question() {
    let to_whom = Scripted::new(vec![Turn::says(&["person"]), Turn::says(&["lamp"])]);
    let model = Arc::new(AtAPause {
        to_whom: to_whom.clone(),
        finished: Scripted::new(vec![Turn::says(&["done"])]),
    });
    let mut lamp = Lamp::new("pause-reply", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let (until, _) = paused(&mut lamp, &mut pauses).await;
    lamp.room_after(Some(json!({"n":2, "entries":[
        {"kind":"heard", "n":1, "at_us":until-2_000_000, "since_us":until-3_000_000,
         "ref":"l-0", "heard":{"faced":true,"words":"Set a reminder."}},
        {"kind":"said", "n":2, "at_us":until-1_000_000, "since_us":until-1_500_000,
         "ref":"q-1", "said":{"by":"lamp","text":"When?", "answers":"l-0"}}
    ]})));
    lamp.says("l-1", "what time is it?");
    assert!(lamp.settled("l-1").await.called.open);
    let asked = to_whom.asked();
    assert_eq!(asked.len(), 2);
    assert!(!asked[0].words.contains("Set a reminder."));
    assert!(asked[1].words.contains("Set a reminder."));
    assert!(asked[1].words.contains("When?"));
}

/// The same question from the other speaker inherits neither the first
/// speaker's verdict nor the right of a late answer to decide it.
#[tokio::test]
async fn a_reply_from_the_other_voice_is_judged_again() {
    let to_whom = Scripted::new(vec![Turn::says(&["person"]), Turn::says(&["lamp"])]);
    let model = Arc::new(AtAPause {
        to_whom: to_whom.clone(),
        finished: Scripted::new(vec![Turn::says(&["done"])]),
    });
    let mut lamp = Lamp::new("pause-switched", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let at = monotonic_us() - 5_000_000;
    lamp.room_after(Some(json!({"n":3,"entries":[
      {"kind":"heard","n":1,"at_us":at,"since_us":at,"ref":"h-1",
       "heard":{"faced":false,"words":"Later.","sound":{"for_ms":900,"voice":60}}},
      {"kind":"heard","n":2,"at_us":at+1_000_000,"since_us":at,"ref":"h-2",
       "heard":{"faced":false,"words":"Remind me.","sound":{"for_ms":900,"voice":61}}},
      {"kind":"said","n":3,"at_us":at+2_000_000,"since_us":at+1_000_000,"ref":"q-1",
       "said":{"by":"lamp","text":"When?","answers":"h-2"}}
    ]})));
    let until = pause_from(&mut lamp, "l-1", Some(60));
    wait_for_pause(&mut pauses, until).await;
    let over = json!({"line":"l-1","final":true,"called":{"open":false},
        "start_us":until-900_000,"words":"what time is it?","sound":{"for_ms":900,"voice":61}});
    lamp.lines.publish_json(monotonic_us(), &over).unwrap();
    assert!(lamp.settled("l-1").await.called.open);
    let asked = to_whom.asked();
    assert_eq!(asked.len(), 2);
    assert!(asked[0].words.contains("Just now, voice A said:"));
    assert!(asked[1].words.contains("Just now, voice B said:"));
}

/// The oldest thing in a full list is a line. A turn of the head by
/// someone else takes its place without changing the current conversation.
#[tokio::test]
async fn an_old_line_falling_out_of_view_needs_no_second_question() {
    let to_whom = Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["person"])]);
    let model = Arc::new(AtAPause {
        to_whom: to_whom.clone(),
        finished: Scripted::new(vec![Turn::says(&["done"])]),
    });
    let mut lamp = Lamp::new("pause-full", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let start = monotonic_us() - 2_000_000;
    let history = |from: u64| {
        let end = from + pai_msgs::WorldHappened::ENTRIES_MOST as u64;
        let entries: Vec<_> = (from..end)
            .map(|n| {
                let at = start + n;
                if n == 1 {
                    json!({"n":n,"at_us":at,"since_us":at,"kind":"heard","ref":"l-0",
                    "heard":{"faced":false,"words":"Old news."}})
                } else {
                    json!({"n":n,"at_us":at,"since_us":at,"kind":"facing","ref":"f2"})
                }
            })
            .collect();
        Some(json!({"n":end-1,"entries":entries}))
    };
    lamp.room_after(history(1));
    let until = pause_from(&mut lamp, "l-1", None);
    wait_for_pause(&mut pauses, until).await;
    lamp.room_after(history(2));
    lamp.says("l-1", "What time is it?");
    assert!(lamp.settled("l-1").await.called.open);
    let asked = to_whom.asked();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].words.contains("Old news."));
}

/// The model fails late on one pause, while the next one is being asked about: that one is waited for all the same
/// (Rooms A on #12992, 26 Dec).
#[tokio::test]
async fn a_failure_at_the_pause_before_cuts_nobody_off_at_the_next() {
    let ms = Duration::from_millis;
    let model = Arc::new(AtAPause {
        to_whom: Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["lamp"])]),
        finished: Scripted::new(vec![
            Turn::says(&["la"]).every(ms(600)).ending(End::Failed),
            Turn::says(&["mid", "dle"]).every(ms(1_000)),
        ]),
    });
    let mut lamp = Lamp::new("pause-crossed", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    pauses_there(&mut lamp, "l-1");
    tokio::time::sleep(ms(200)).await;
    let mut last_us = pauses_there(&mut lamp, "l-2");
    let (mut failed, mut asked) = (false, 0);
    let by = Instant::now() + Duration::from_secs(10);
    loop {
        assert!(Instant::now() < by, "no answer to the second pause");
        let Some(message) = pauses.recv(ms(1)).unwrap() else {
            tokio::time::sleep(ms(2)).await;
            continue;
        };
        let said: CallPause = message.parse().unwrap();
        if said.line == "l-1" {
            failed |= said.finished == Finished::NotKnown;
            continue;
        }
        let since = Duration::from_micros(said.at_us - last_us);
        assert!(since < CallPause::LASTS, "nothing for {since:?}");
        last_us = said.at_us;
        match said.finished {
            Finished::Asked => asked += 1,
            said => break assert_eq!(said, Finished::No),
        }
    }
    assert!(failed && asked >= 3, "failed: {failed}, {asked} times");
}

/// At a pause the judge asks both questions of the words so far and tells the voice whether they had
/// finished. The line over with the same words needs no third one.
#[tokio::test]
async fn at_a_pause_the_voice_is_told_whether_they_have_finished() {
    let to_whom = Scripted::new(vec![Turn::says(&["lamp"])]);
    let finished = Scripted::new(vec![Turn::says(&["done"])]);
    let model = Arc::new(AtAPause {
        to_whom: to_whom.clone(),
        finished: finished.clone(),
    });
    let mut lamp = Lamp::new("pause", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let (until_us, said) = paused(&mut lamp, &mut pauses).await;
    assert_eq!(
        (said.line.as_str(), said.until_us, said.finished),
        ("l-1", until_us, Finished::Yes)
    );
    lamp.says("l-1", "What time is it?");
    assert!(lamp.settled("l-1").await.called.open);
    assert_eq!((to_whom.asked().len(), finished.asked().len()), (1, 1));
}

/// A television goes on after a pause: the voice is told that its words are for others while it still speaks. Not of what
/// nobody may have said.
#[tokio::test]
async fn at_a_pause_the_voice_is_told_that_the_words_are_for_others() {
    for (word, others) in [("radio", Some(true)), ("nobody", None)] {
        let model = Arc::new(AtAPause {
            to_whom: Scripted::new(vec![Turn::says(&[word])]),
            finished: Scripted::new(vec![
                Turn::says(&["mid", "dle"]).every(Duration::from_millis(500)),
            ]),
        });
        let mut lamp = Lamp::new(&format!("pause-{word}"), Some(model));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        let (_, said) = paused(&mut lamp, &mut pauses).await;
        assert_eq!(
            (said.finished, said.to_others),
            (Finished::NotKnown, others)
        );
    }
}

/// Somebody asks a second thing in an open talk, with a breath in the middle. The judge gives the first half to "a person", and the mind knows
/// that they haven't finished: the line stays open, and the whole sentence is judged. Whatever is no half a sentence to a person holds nothing.
#[tokio::test]
async fn half_a_sentence_given_to_a_person_in_a_talk_is_still_waited_for() {
    // Whichever of the two answers comes first.
    for (name, word, talk, late, held) in [
        ("half-person", "person", true, false, true),
        ("half-person-late", "person", true, true, true),
        ("half-none", "person", false, false, false),
        // Only this line still holds the talk.
        ("half-itself", "person", true, false, false),
        ("half-nobody", "nobody", true, false, false),
        ("half-radio", "radio", true, false, false),
        ("half-phone", "phone", true, false, false),
    ] {
        let ms = |ms| Duration::from_millis(ms);
        let to_whom = Turn::says(&[&word[..2], &word[2..]]).every(ms(if late { 200 } else { 5 }));
        let model = Arc::new(AtAPause {
            to_whom: Scripted::new(vec![to_whom, Turn::says(&["lamp"])]),
            finished: Scripted::new(vec![
                Turn::says(&["mid", "dle"]).every(ms(80)),
                Turn::says(&["wait"]).every(Duration::from_secs(60)),
                Turn::says(&["done"]),
            ]),
        });
        let mut lamp = Lamp::new(name, Some(model.clone()));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        lamp.room_with_a_line(None, talk, talk && name != "half-itself");
        let half_us = pause_with(&mut lamp, "l-1", None, "And how long does it");
        let finished = if held {
            Finished::No
        } else {
            Finished::NotKnown
        };
        let others = (word != "nobody").then_some(true);
        let mut said: Vec<CallPause> = Vec::new();
        let is_so = |said: &[CallPause]| {
            said.last().is_some_and(|last| last.finished == finished)
                && said.iter().filter_map(|said| said.to_others).next_back() == others
        };
        // As it is said, and still so a while later.
        let mut by = Instant::now() + Duration::from_secs(10);
        let mut so = false;
        while !so || Instant::now() < by {
            let more = std::iter::from_fn(|| pauses.recv(Duration::ZERO).unwrap());
            said.extend(more.map(|said| said.parse::<CallPause>().unwrap()));
            if !so && is_so(&said) {
                (so, by) = (true, Instant::now() + ms(400));
            }
            assert!(so || Instant::now() < by, "{name}: {said:?}");
            tokio::time::sleep(ms(2)).await;
        }
        assert!(is_so(&said), "{name}: {said:?}");
        for said in &said {
            assert_eq!((said.check(), said.until_us), (Ok(()), half_us), "{name}");
            // Said once, it would let the line end with the next quiet, and nothing behind it takes that back (`pai-hear`).
            assert!(
                !held || said.finished != Finished::NotKnown,
                "{name}: {said:?}"
            );
        }
        if held {
            let whole_us = pause_with(&mut lamp, "l-1", None, "And how long does it take to boil?");
            let by = Instant::now() + Duration::from_secs(10);
            loop {
                assert!(Instant::now() < by, "{name}: never over");
                let said = answer(&mut pauses);
                if said
                    .is_some_and(|said| (said.finished, said.until_us) == (Finished::Yes, whole_us))
                {
                    break;
                }
                tokio::time::sleep(ms(2)).await;
            }
            assert_eq!(
                model.to_whom.asked().len(),
                2,
                "{name}: the whole is judged"
            );
        }
    }
}

/// They stop in the middle, and nothing more comes: once the model says that it is time to say something, the line ends
/// there and the talk answers the words there are.
#[tokio::test]
async fn one_who_stays_silent_in_the_middle_is_answered_at_last() {
    let finished = ["middle", "wait", "ask"].map(|word| Turn::says(&[word]));
    let finished = Scripted::new(finished.to_vec());
    let model = Arc::new(AtAPause {
        to_whom: Scripted::new(vec![Turn::says(&["lamp"])]),
        finished: finished.clone(),
    });
    let mut lamp = Lamp::new("pause-at-last", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let (until_us, first) = paused(&mut lamp, &mut pauses).await;
    let mut said = vec![first];
    let by = Instant::now() + Duration::from_secs(10);
    while said.last().unwrap().finished != Finished::Yes {
        assert!(Instant::now() < by, "{said:?}");
        said.extend(answer(&mut pauses));
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert!(said.iter().all(|said| said.until_us == until_us));
    let said: Vec<Finished> = said.iter().map(|said| said.finished).collect();
    assert_eq!(said, [Finished::No, Finished::No, Finished::Yes]);
    assert_eq!(finished.asked().len(), 3);
}

/// With `--judge talk` the talk's model is asked whether they have finished, in its own words for it, and how long to wait.
#[tokio::test]
async fn at_a_pause_the_talks_model_says_whether_they_have_finished() {
    let asks = |to_whom: &[&str], finished: &[&str]| {
        let script =
            |words: &[&str]| Scripted::new(words.iter().map(|word| Turn::says(&[*word])).collect());
        Arc::new(AtAPause {
            to_whom: script(to_whom),
            finished: script(finished),
        })
    };
    // From the second look on two questions at once: is it time to say something, and the first one afresh.
    let (streams, talks) = (
        asks(&[], &[]),
        asks(&["lamp"], &["middle", "wait", "middle", "wait", "done"]),
    );
    let mut lamp = Lamp::judged_by(
        "pause-talks",
        Some(streams.clone()),
        Some(talks.clone()),
        None,
    );
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let (_, first) = paused(&mut lamp, &mut pauses).await;
    let mut said = vec![first.finished];
    let by = Instant::now() + Duration::from_secs(10);
    while said.last() != Some(&Finished::Yes) {
        assert!(Instant::now() < by, "{said:?}");
        said.extend(answer(&mut pauses).map(|said| said.finished));
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert_eq!(said, [Finished::No, Finished::No, Finished::Yes]);
    assert!(streams.finished.asked().is_empty());
    let asked = talks.finished.asked();
    let (yours, longer) = (
        crate::for_me::AT_A_PAUSE_YOURS,
        crate::for_me::AT_A_LONGER_PAUSE,
    );
    let questions: Vec<&str> = asked.iter().map(|ask| ask.system.as_str()).collect();
    assert_eq!(
        questions,
        [yours, longer, yours, longer, yours].map(str::trim_end)
    );
}

/// The radio has spoken on after them. The hearing is told so with the `no`, and has their words cut out.
#[tokio::test]
async fn at_a_pause_the_voice_is_told_that_others_spoke_on() {
    let model = Arc::new(AtAPause {
        to_whom: Scripted::new(vec![Turn::says(&["lamp"])]),
        finished: Scripted::new(vec![Turn::says(&["another"]), Turn::says(&["done"])]),
    });
    let mut lamp = Lamp::new("pause-others-follow", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let (_, said) = paused(&mut lamp, &mut pauses).await;
    assert_eq!((said.finished, said.others_follow), (Finished::No, true));
    let over = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Some(said) = answer(&mut pauses) {
                break said;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    });
    // Everybody is quiet now: it is over all the same.
    let over = over.await.unwrap();
    assert_eq!((over.finished, over.others_follow), (Finished::Yes, false));
}

/// Says of words with "asleep" in them that they are another's. Of the first one's own: "middle" and "wait", until `whole`.
#[derive(Default)]
struct TalksOn {
    whole: Arc<AtomicBool>,
    /// What it was told each time, and whether by the question that says that it said "middle".
    told: std::sync::Mutex<Vec<(String, bool)>>,
    slow: bool,
    /// How long each half of its word takes of others' words, if longer.
    others_ms: u64,
    /// It has no word for its own longer question.
    fails: bool,
}

impl Model for TalksOn {
    fn ask(&self, ask: crate::model::Ask) -> tokio::sync::mpsc::Receiver<crate::model::Piece> {
        use crate::for_me::{AT_A_LONGER_PAUSE, AT_A_PAUSE};
        let asks = |question: &str| ask.messages[0]["content"] == question.trim_end();
        let longer = asks(AT_A_LONGER_PAUSE);
        if !longer && !asks(AT_A_PAUSE) {
            return Scripted::new(vec![Turn::says(&["lamp"])]).ask(ask);
        }
        let words = ask.messages[1]["content"].to_string();
        self.told.lock().unwrap().push((words.clone(), longer));
        let word = match (words.contains("asleep"), longer) {
            (true, false) => "another",
            (true, true) => "wait",
            (false, true) if self.fails => "hm",
            _ if self.whole.load(Ordering::SeqCst) => "done",
            (false, true) => "wait",
            (false, false) => "middle",
        };
        // Its first answer comes only once somebody else has spoken on.
        let every = Duration::from_millis(match words.contains("asleep") {
            true => self.others_ms.max(60),
            false if self.slow => 400,
            false => 10,
        });
        Scripted::new(vec![Turn::says(&[&word[..2], &word[2..]]).every(every)]).ask(ask)
    }
}

/// They ask, and pause; others speak on in the same line, and it is said that they do. From then on their own words are what is judged,
/// by their own silence, and never the others' half a sentence: of that nobody had said that it was in the middle. Asked about all of
/// it, a model said "no" 23 times while they waited 19.7 s for an answer (the lamp, 29 Dec, 18:00:53). Whose pause it was is known by
/// the words, however soon the others pause again, before the judge has said anything or behind it.
#[tokio::test]
async fn once_others_speak_on_the_first_ones_own_words_are_judged() {
    let ms = Duration::from_millis;
    for (name, slow, before_ms) in [
        // Asked while the others spoke already; or known to be whole only once it is asked again.
        ("own-late", true, 0),
        ("own-again", false, 0),
        // The others pause a second time before anybody has said of the first that it was theirs.
        ("own-twice", false, 40),
    ] {
        let model = Arc::new(TalksOn {
            slow,
            ..Default::default()
        });
        model.whole.store(slow, Ordering::SeqCst);
        let mut lamp = Lamp::new(name, Some(model.clone()));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        lamp.room();
        let theirs_us = pause_with(&mut lamp, "l-1", None, "Hey Lamp, what time is it?");
        if !slow {
            wait_for_pause(&mut pauses, theirs_us).await;
        }
        tokio::time::sleep(ms(100)).await;
        let on = "Hey Lamp, what time is it? No, I fell asleep";
        let mut others_us = vec![pause_with(&mut lamp, "l-1", None, on)];
        if before_ms > 0 {
            tokio::time::sleep(ms(before_ms)).await;
            let more = format!("{on} after the first half");
            others_us.push(pause_with(&mut lamp, "l-1", None, &more));
        }
        let (by, mut said) = (Instant::now() + Duration::from_secs(10), Vec::new());
        let done = |said: &CallPause| said.finished == Finished::Yes;
        let mut follows = false;
        while !said.iter().any(done) {
            assert!(Instant::now() < by, "{name}: {said:?}");
            said.extend(answer(&mut pauses));
            if !follows && said.iter().any(|said: &CallPause| said.others_follow) {
                follows = true;
                // They pause again behind it, twice in a row: it stays whose the words before the others were.
                for more in ["and the score", "and the score was"] {
                    let more = format!("{on} after the first half {more}");
                    others_us.push(pause_with(&mut lamp, "l-1", None, &more));
                    tokio::time::sleep(ms(5)).await;
                }
                model.whole.store(true, Ordering::SeqCst);
            }
            tokio::time::sleep(ms(2)).await;
        }
        let follow = said.iter().find(|said| said.others_follow).unwrap();
        assert!(others_us.contains(&follow.until_us), "{name}");
        let done = said.iter().find(|said| done(said)).unwrap();
        assert_eq!(done.until_us, theirs_us, "{name}: they were done there");
        let told = model.told.lock().unwrap();
        let wrong = |told: &&(String, bool)| told.0.contains("asleep") && told.1;
        // Behind it the line is judged as ever, until the ear has ended it there.
        let last = told.iter().rposition(|told| !told.0.contains("asleep"));
        let wrong = told[..last.unwrap()].iter().filter(wrong).count();
        assert_eq!(
            wrong, 0,
            "{name}: told to be in the middle of others' words"
        );
    }
}

/// Whoever talks on makes pauses too, and one can come before the model has said a word of the one before it. The last pause of whoever
/// called is still their own, and not that of the others.
#[tokio::test]
async fn others_who_pause_twice_before_an_answer_leave_the_first_ones_words_alone() {
    // How many of the others' pauses the model has answered before two come at once.
    for (name, answered) in [("own-one-by-one", 3), ("own-known", 1), ("own-at-once", 0)] {
        let model = Arc::new(TalksOn::default());
        let mut lamp = Lamp::new(name, Some(model.clone()));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        lamp.room();
        let mut on = "Hey Lamp, what time is it?".to_owned();
        let theirs_us = pause_with(&mut lamp, "l-1", None, &on);
        wait_for_pause(&mut pauses, theirs_us).await;
        for (n, more) in [
            " No, I fell asleep after",
            " the film last",
            " night and then",
        ]
        .iter()
        .enumerate()
        {
            on += more;
            pause_with(&mut lamp, "l-1", None, &on);
            if n < answered {
                wait_for_pause(&mut pauses, theirs_us).await;
            }
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        model.whole.store(true, Ordering::SeqCst);
        let (by, mut done_us) = (Instant::now() + Duration::from_secs(5), None);
        while done_us.is_none() && Instant::now() < by {
            let done = |said: &CallPause| said.finished == Finished::Yes;
            done_us = answer(&mut pauses).filter(done).map(|said| said.until_us);
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        assert_eq!(done_us, Some(theirs_us), "{name}: they had finished there");
    }
}

/// The ear can end the line at the asker's own pause only where the line opens with its name. Where it couldn't, the line is still open once
/// all are silent: the newest words are asked about again, or a "no" holds it for two minutes. Also one that is the lamp's by its words
/// alone has its own pause asked about to the end.
#[tokio::test]
async fn once_their_own_pause_is_done_a_line_still_open_is_asked_about_again() {
    for (name, theirs) in [
        ("still-named", "Hey Lamp, what's the weather like tomorrow?"),
        ("still-unnamed", "And what's the weather like tomorrow?"),
    ] {
        let model = Arc::new(TalksOn::default());
        let mut lamp = Lamp::new(name, Some(model.clone()));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        lamp.room();
        let theirs_us = pause_with(&mut lamp, "l-1", None, theirs);
        wait_for_pause(&mut pauses, theirs_us).await;
        let on = format!("{theirs} No, I fell asleep after the");
        pause_with(&mut lamp, "l-1", None, &on);
        model.whole.store(true, Ordering::SeqCst);
        let by = Instant::now() + Duration::from_secs(3);
        let is_done =
            |said: CallPause| (said.finished, said.until_us) == (Finished::Yes, theirs_us);
        let (mut done, mut after) = (false, 0);
        let asked = || {
            let told = model.told.lock().unwrap();
            told.iter().filter(|told| told.0.contains("asleep")).count()
        };
        while Instant::now() < by {
            if !done && answer(&mut pauses).is_some_and(is_done) {
                (done, after) = (true, asked());
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        assert!(
            done,
            "{name}: they had finished there, and nobody was asked"
        );
        assert!(
            asked() > after,
            "{name}: nobody asks about the open line any more"
        );
    }
}

/// Others who pause sooner than the model answers: each "another" comes a pause too late for the newest words, and is true all the same of
/// those it was said of. Dropped, nobody ever knew that others had spoken on (Touch's play on #13122, 29 Dec).
#[tokio::test]
async fn others_quicker_than_the_model_are_known_all_the_same() {
    let model = Arc::new(TalksOn {
        others_ms: 250,
        ..Default::default()
    });
    let mut lamp = Lamp::new("own-quick", Some(model.clone()));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    lamp.room();
    let theirs_us = pause_with(&mut lamp, "l-1", None, "Hey Lamp, what time is it?");
    wait_for_pause(&mut pauses, theirs_us).await;
    let mut said: Vec<CallPause> = Vec::new();
    let mut words = "Hey Lamp, what time is it? No, I fell asleep".to_owned();
    pause_with(&mut lamp, "l-1", None, &words);
    tokio::time::sleep(Duration::from_millis(50)).await;
    model.whole.store(true, Ordering::SeqCst);
    // They never pause for long enough for an answer.
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        said.extend(std::iter::from_fn(|| answer(&mut pauses)));
        if said.iter().any(|said| said.finished == Finished::Yes) {
            break;
        }
        words.push_str(" again");
        pause_with(&mut lamp, "l-1", None, &words);
    }
    let done = said.iter().find(|said| said.finished == Finished::Yes);
    let done = done.unwrap_or_else(|| panic!("{said:?}"));
    assert_eq!(done.until_us, theirs_us);
    assert!(said.iter().any(|said| said.others_follow), "{said:?}");
}

/// Nobody can say whether they had finished with their own words: that is said of the pause the line is in, so how it sounded decides and
/// it doesn't stay open.
#[tokio::test]
async fn where_nobody_can_say_it_of_their_own_words_the_line_does_not_stay_open() {
    let model = Arc::new(TalksOn {
        fails: true,
        ..Default::default()
    });
    let mut lamp = Lamp::new("own-fails", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    lamp.room();
    let theirs_us = pause_with(&mut lamp, "l-1", None, "Hey Lamp, what time is it?");
    wait_for_pause(&mut pauses, theirs_us).await;
    let on = "Hey Lamp, what time is it? No, I fell asleep";
    let others_us = pause_with(&mut lamp, "l-1", None, on);
    let by = Instant::now() + Duration::from_secs(10);
    let mut said: Vec<CallPause> = Vec::new();
    let known =
        |said: &CallPause| said.finished == Finished::NotKnown && said.until_us == others_us;
    while !said.iter().any(known) {
        assert!(Instant::now() < by, "{said:?}");
        said.extend(answer(&mut pauses));
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert!(said.iter().any(|said| said.others_follow));
}

/// The model takes longer than a pause may last by its sound: until its answer is there the mind says that it is asking,
/// so often that one lost message cuts nobody off.
#[tokio::test]
async fn until_a_slow_model_answers_it_is_said_that_it_is_asked() {
    let ms = Duration::from_millis;
    // Whom it is for comes first, and the line is held for that as well.
    for (name, whom_ms, finished_ms) in [("pause-slow", 0, 1_000), ("pause-slow-whom", 1_000, 0)] {
        let model = Arc::new(AtAPause {
            to_whom: Scripted::new(vec![Turn::says(&["la", "mp"]).every(ms(whom_ms))]),
            finished: Scripted::new(vec![Turn::says(&["mid", "dle"]).every(ms(finished_ms))]),
        });
        let mut lamp = Lamp::new(name, Some(model));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        let mut asks = lamp.bus.subscribe(CallPause::TOPIC, "ear").unwrap();
        let (until_us, said) = paused(&mut lamp, &mut pauses).await;
        assert_eq!(said.finished, Finished::No);
        let (mut asked, mut last_us) = (0, until_us);
        while let Some(message) = asks.recv(Duration::ZERO).unwrap() {
            let said: CallPause = message.parse().unwrap();
            assert_eq!(said.until_us, until_us);
            let since = Duration::from_micros(said.at_us - last_us);
            assert!(since < CallPause::LASTS, "nothing for {since:?}");
            last_us = said.at_us;
            if said.finished != Finished::Asked {
                break;
            }
            asked += 1;
        }
        assert!(asked >= 3, "{name}: {asked} times");
    }
}

/// Nothing has called the lamp, and no talk is open. Said to somebody else, nobody is asked whether they have finished, and the
/// voice is told at once that how it sounded decides. Then they call it in the same line: from the pause on where its name
/// is written both are asked at once, whatever was said of the words before (hear-m2 on #13122, 29 Dec). Where nobody can say
/// whom it was for, it is asked all the same, and nobody waits for it.
#[tokio::test]
async fn with_no_talk_open_whether_they_have_finished_is_asked_of_the_lamps_words() {
    let to_whom = Scripted::new(vec![Turn::says(&["person"])]);
    let finished = Scripted::new(vec![Turn::says(&["done"])]);
    let model = Arc::new(AtAPause {
        to_whom: to_whom.clone(),
        finished: finished.clone(),
    });
    let mut lamp = Lamp::new("pause-behind", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    lamp.room();
    let until_us = pause_with(&mut lamp, "l-1", None, "That one is yours, Ann.");
    let (_, said) = wait_for_pause(&mut pauses, until_us).await;
    let told = (said.until_us, said.finished, said.to_others);
    assert_eq!(told, (until_us, Finished::NotKnown, Some(true)));
    let mut names = (lamp.bus)
        .publisher_declared(
            pai_msgs::NameHeard::TOPIC,
            &pai_msgs::NameHeard::declaration(),
            "name",
        )
        .unwrap();
    names
        .publish_json(monotonic_us(), &json!({"score": 0.97, "ago_ms": 0}))
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(finished.asked().is_empty(), "nor as it sounds");
    let words = "That one is yours, Ann. Hey Lamp, what time is it?";
    let until_us = pause_with(&mut lamp, "l-1", None, words);
    let by = Instant::now() + Duration::from_secs(10);
    while finished.asked().is_empty() {
        assert!(Instant::now() < by, "never asked");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    while !answer(&mut pauses)
        .is_some_and(|said| (said.until_us, said.finished) == (until_us, Finished::Yes))
    {
        assert!(Instant::now() < by, "never told");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert_eq!((to_whom.asked().len(), finished.asked().len()), (1, 1));

    let model = Arc::new(AtAPause {
        to_whom: Scripted::new(vec![Turn::says(&[]).ending(End::Failed)]),
        finished: Scripted::new(vec![Turn::says(&["done"])]),
    });
    let mut lamp = Lamp::new("pause-behind-failed", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let (until_us, said) = paused(&mut lamp, &mut pauses).await;
    assert_eq!(said.finished, Finished::NotKnown, "nobody waits");
    let (_, said) = wait_for_pause(&mut pauses, until_us).await;
    assert_eq!(said.finished, Finished::Yes);
}

/// Somebody calls the lamp beside a radio, and nobody pauses. The voice is told which of the line's words are theirs once others
/// follow, by their place in the line, also where that is all of them so far; or that nobody knows. It is no pause, so nothing else
/// is asked and no talk begins.
#[tokio::test]
async fn beside_a_radio_the_voice_is_told_which_words_are_the_callers() {
    let words = "line. Hey Lamp, who wrote Hamlet? for a third day";
    let copies = [
        "Hey Lamp, who wrote Hamlet?",
        "line. Hey Lamp, who wrote Hamlet? for a third day",
        "Macbeth",
    ];
    let model = Scripted::new(
        copies
            .map(|theirs| {
                let answer = json!({"theirs": theirs, "finished": true});
                Turn::says(&[&answer.to_string()])
            })
            .to_vec(),
    );
    let mut lamp = Lamp::new("beside-radio", Some(model.clone()));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let mut said = Vec::new();
    // Without a timed position, do not guess what part of the line was sent.
    for positioned in [true, true, true, false] {
        lamp.room();
        let until_us = monotonic_us();
        let mut line = json!({"line": "l-1", "final": false, "called": {"open": false}, "start_us": until_us - 9_000_000,
            "words": words, "until_us": until_us, "since_name": true, "another_voice": said.is_empty(),
            "name_in_line":{"word":2,"after_other":said.is_empty().then_some(true)}});
        if !positioned {
            line["name_in_line"] = json!(null);
        }
        lamp.lines.publish_json(monotonic_us(), &line).unwrap();
        let by = Instant::now() + Duration::from_secs(10);
        let answer: CallPause = loop {
            assert!(Instant::now() < by, "never answered");
            if let Some(message) = pauses.recv(Duration::from_millis(1)).unwrap() {
                break message.parse().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        };
        answer.check().unwrap();
        assert_eq!((answer.line.as_str(), answer.until_us), ("l-1", until_us));
        said.push((answer.finished, answer.theirs));
    }
    assert_eq!(
        said,
        [
            (Finished::Yes, Some((1, 6))),
            (Finished::Yes, Some((0, 10))),
            (Finished::NotKnown, None),
            (Finished::NotKnown, None)
        ]
    );
    let asked = model.asked();
    assert_eq!(asked.len(), 3, "nothing but whose words they are");
    assert!(asked[0].words.contains("the latest voice is different"));
    assert!(asked[1].words.contains("the latest voice is unknown"));
    assert!(asked.iter().all(|ask| ask.words.contains(words)));
}

/// People who talk with each other, and a word of theirs sounded like its name: told again and again in the same words, that nobody called is
/// asked once. A word more is asked about, and so is each time whoever called and may go on.
#[tokio::test]
async fn that_nobody_called_among_others_is_asked_once_of_the_same_words() {
    let turn = |theirs: &str, finished: bool| {
        let answer = json!({"theirs": theirs, "finished": finished});
        Turn::says(&[&answer.to_string()])
    };
    let model = Scripted::new(vec![
        turn("", false),
        turn("the lamp shop", false),
        turn("the lamp shop is shut", true),
    ]);
    let mut lamp = Lamp::new("nobody-called", Some(model.clone()));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let (short, long) = ("the lamp shop", "the lamp shop is shut");
    for (words, finished, theirs, asked) in [
        (short, Finished::No, None, 1),
        (short, Finished::No, None, 1),
        (short, Finished::No, None, 1),
        (long, Finished::No, None, 2),
        (long, Finished::Yes, Some((0, 5)), 3),
    ] {
        let answer = beside_others(&mut lamp, &mut pauses, words).await;
        assert_eq!((answer.finished, answer.theirs), (finished, theirs));
        assert_eq!(model.asked().len(), asked, "{words}");
    }
}

/// `words` of a line that others speak on in, and what the voice is told of them.
async fn beside_others(lamp: &mut Lamp, pauses: &mut Subscriber, words: &str) -> CallPause {
    lamp.room();
    let until_us = monotonic_us();
    let line = json!({"line": "l-1", "final": false, "called": {"open": false}, "start_us": until_us - 9_000_000,
        "words": words, "until_us": until_us, "since_name": true, "another_voice": true, "name_in_line": {"word": 1}});
    lamp.lines.publish_json(monotonic_us(), &line).unwrap();
    let by = Instant::now() + Duration::from_secs(10);
    let answer: CallPause = loop {
        assert!(Instant::now() < by, "never answered");
        if let Some(message) = pauses.recv(Duration::from_millis(1)).unwrap() {
            break message.parse().unwrap();
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    };
    answer.check().unwrap();
    assert_eq!((answer.line.as_str(), answer.until_us), ("l-1", until_us));
    answer
}

/// "Hey Lamp", and others talk on. With nothing new from whoever called it is asked whether that was all, and then it is a whole call,
/// others' words behind it or none. A lost answer is asked for again. Half a request stays open, and is asked that once.
#[tokio::test]
async fn a_call_and_no_more_is_whole_while_others_talk_on() {
    let on = |theirs: &str| {
        let answer = json!({"theirs": theirs, "finished": false});
        Turn::says(&[&answer.to_string()])
    };
    let (call, half) = ("Hey Lamp.", "Hey Lamp, who painted the");
    let more = "Hey Lamp. The blue one, Tom.";
    let lost = || Turn::says(&["perhaps"]);
    let whole = (Finished::Yes, Some((0, 2)));
    let open = (Finished::No, None);
    let not_known = (Finished::NotKnown, None);
    for (name, turns, told) in [
        (
            "only-called",
            vec![on(call), on(call), lost(), on(call), Turn::says(&["yes"])],
            vec![(call, open, 1), (call, not_known, 3), (more, whole, 5)],
        ),
        (
            "half-a-request",
            vec![on(call), on(half), on(half), Turn::says(&["no"]), on(half)],
            vec![
                (call, open, 1),
                (half, open, 2),
                (half, open, 4),
                (half, open, 5),
            ],
        ),
    ] {
        let model = Scripted::new(turns);
        let mut lamp = Lamp::new(name, Some(model.clone()));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        for (words, said, asked) in told {
            let answer = beside_others(&mut lamp, &mut pauses, words).await;
            assert_eq!((answer.finished, answer.theirs), said, "{name}: {words}");
            assert_eq!(model.asked().len(), asked, "{name}: {words}");
        }
    }
}

/// The radio stays on after the first answer. No voice can be identified
/// on the next call. Both requests have exactly the same words.
#[tokio::test]
async fn the_second_call_over_the_same_radio_is_located_without_voice_ids() {
    let answer = json!({"theirs":"Hey Lamp, the time?", "finished":true});
    let model = Scripted::new(vec![Turn::says(&[&answer.to_string()]); 2]);
    let mut lamp = Lamp::new("radio-again", Some(model.clone()));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    for (id, words, word, span) in [
        ("l-1", "News Hey Lamp, the time? traffic", 2, (1, 5)),
        (
            "l-2",
            "News Hey Lamp, the time? traffic Hey Lamp, the time? sports",
            7,
            (6, 10),
        ),
    ] {
        lamp.room();
        let until_us = monotonic_us();
        let line = json!({"line":id,"final":false,"called":{"open":false},"start_us":until_us-9_000_000,
            "words":words, "until_us":until_us,"since_name":true,"name_in_line":{"word":word}});
        lamp.lines.publish_json(monotonic_us(), &line).unwrap();
        let (_, answer) = wait_for_pause(&mut pauses, until_us).await;
        answer.check().unwrap();
        assert_eq!((answer.line.as_str(), answer.until_us), (id, until_us));
        assert_eq!(
            (answer.finished, answer.theirs),
            (Finished::Yes, Some(span))
        );
    }
    let asked = model.asked();
    assert_eq!(asked.len(), 2);
    assert!(asked[1].words.contains("near word 8 (counting from one)"));
    assert!(
        asked[1]
            .words
            .contains("first voice is unknown and the latest voice is unknown")
    );
}

/// With no model to ask, the voice is told at once that nobody knows.
#[tokio::test]
async fn at_a_pause_with_no_model_the_voice_is_told_that_nobody_knows() {
    let mut lamp = Lamp::new("pause-none", None);
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let (until_us, said) = paused(&mut lamp, &mut pauses).await;
    assert_eq!(
        (said.until_us, said.finished),
        (until_us, Finished::NotKnown)
    );
    lamp.says("l-1", "What time is it?");
    assert!(!lamp.settled("l-1").await.called.open);
}

/// A model that failed the last time: the next pause is told so at once, before it answers, and its
/// answer still counts. Then it is in reach again.
#[tokio::test]
async fn a_pause_never_waits_for_a_model_that_failed_the_last_time() {
    let finished = Scripted::new(vec![
        Turn::says(&[]).ending(End::Failed),
        Turn::says(&["done"]).every(Duration::from_millis(300)),
    ]);
    let model = Arc::new(AtAPause {
        to_whom: Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["lamp"])]),
        finished: finished.clone(),
    });
    let mut lamp = Lamp::new("pause-failed", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let (_, failed) = paused(&mut lamp, &mut pauses).await;
    assert_eq!(failed.finished, Finished::NotKnown);
    let (until_us, at_once) = paused_in(&mut lamp, &mut pauses, "l-2").await;
    assert_eq!(
        (at_once.line.as_str(), at_once.finished),
        ("l-2", Finished::NotKnown)
    );
    let by = Instant::now() + Duration::from_secs(10);
    let late: CallPause = loop {
        assert!(Instant::now() < by, "its own answer never came");
        if let Some(said) = answer(&mut pauses) {
            break said;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    };
    assert_eq!((late.until_us, late.finished), (until_us, Finished::Yes));
}

/// The mind's own client against a service (Reviewer 5 on #12992, 26 Dec): one that has taken the question and is slow is
/// waited for; of one that says nothing at all it is said once that it is asked, so it holds nobody.
#[tokio::test]
async fn a_service_that_has_the_question_is_waited_for_and_a_silent_one_is_not() {
    use pai_model_standin::{Script, Standin};
    for (name, turn, answers) in [
        ("pause-late", r#""first_ms": 2300, "say": "middle""#, true),
        ("pause-silent", r#""silent": true"#, false),
    ] {
        let script = format!(r#"{{"turns": [{{"again": true, {turn}}}]}}"#);
        let service = Standin::start(Script::parse(&script).unwrap()).unwrap();
        let route = crate::model::Route {
            url: format!("{}/chat/completions", service.base_url()),
            model: "m".into(),
            extra: serde_json::Map::new(),
            deepseek: false,
        };
        let model = crate::model::ChatModel::new(route, service.token()).unwrap();
        let mut lamp = Lamp::new(name, Some(Arc::new(model)));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        lamp.room_in_a_talk(None, true);
        let mut last_us = pause_from(&mut lamp, "l-1", None);
        let (mut asked, mut said_no) = (0, false);
        let by = Instant::now() + Duration::from_millis(3_500);
        while !said_no && Instant::now() < by {
            let Some(message) = pauses.recv(Duration::from_millis(1)).unwrap() else {
                tokio::time::sleep(Duration::from_millis(2)).await;
                continue;
            };
            let said: CallPause = message.parse().unwrap();
            let since = Duration::from_micros(said.at_us - last_us);
            assert!(since < CallPause::LASTS, "{name}: nothing for {since:?}");
            last_us = said.at_us;
            match said.finished {
                Finished::Asked => asked += 1,
                said => said_no = said == Finished::No,
            }
        }
        assert_eq!(said_no, answers, "{name}");
        assert_eq!(asked == 1, !answers, "{name}: {asked} times");
    }
}

/// It answered the last time, with a word nobody can use (Reviewer 6 on #12992, 26 Dec): it is in reach, and the next
/// pause is waited for.
#[tokio::test]
async fn a_word_it_cannot_use_is_no_model_out_of_reach() {
    let model = Arc::new(AtAPause {
        to_whom: Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["lamp"])]),
        finished: Scripted::new(vec![
            Turn::says(&["perhaps"]),
            Turn::says(&["mid", "dle"]).every(Duration::from_millis(300)),
        ]),
    });
    let mut lamp = Lamp::new("pause-other-word", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let (_, other) = paused(&mut lamp, &mut pauses).await;
    assert_eq!(other.finished, Finished::NotKnown);
    let (_, next) = paused_in(&mut lamp, &mut pauses, "l-2").await;
    assert_eq!((next.line.as_str(), next.finished), ("l-2", Finished::No));
}

/// Answers each question by what it is, whichever comes first, and keeps them.
struct ByQuestion(&'static str, std::sync::Mutex<Vec<String>>);

impl Model for ByQuestion {
    fn ask(&self, ask: crate::model::Ask) -> tokio::sync::mpsc::Receiver<crate::model::Piece> {
        let goes_on = ask.what == "whether it goes on with the line before";
        let says = if goes_on { self.0 } else { "lamp" };
        if goes_on {
            self.1
                .lock()
                .unwrap()
                .push(ask.messages[1]["content"].to_string());
        }
        Scripted::new(vec![Turn::says(&[says])]).ask(ask)
    }
}

/// While the first half of a question is answered its rest comes as a line of its own, with no number for its voice. At its pause
/// the words are asked, once, and at its end the voice is told that the answer stays only where they are no rest (29 Dec, #13080).
#[tokio::test]
async fn whether_a_line_is_the_rest_of_one_that_is_answered_is_known_by_its_end() {
    for (says, words, stays) in [
        ("yes", "to walk on the moon", None),
        ("no", "the printer is out of paper", Some("l-1")),
    ] {
        let judge = Arc::new(ByQuestion(says, std::sync::Mutex::default()));
        let talker = Scripted::new(vec![Turn::says(&["Neil Armstrong."])]);
        // Counted on the judge's own model, it is asked of that one and not of the talk's.
        let talks = Arc::new(ByQuestion("perhaps", std::sync::Mutex::default()));
        let mut lamp = Lamp::judged_by(
            &format!("rest-{says}"),
            Some(judge.clone()),
            Some(talks.clone()),
            Some(talker),
        );
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        lamp.room();
        let mind = lamp.mind.clone().unwrap();
        let first = crate::Line {
            start_us: 1,
            ..crate::tests::line("l-1", "who was the first person?")
        };
        let _answers = mind.answers_to(&first);
        paused_in(&mut lamp, &mut pauses, "l-2").await;
        let asked = judge.1.lock().unwrap().len();
        assert_eq!(asked, 1, "at the pause");
        pause_with(&mut lamp, "l-2", None, words);
        while judge.1.lock().unwrap().len() < 2 || mind.may_be_a_rest("l-2") {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        lamp.says("l-2", words);
        assert!(lamp.settled("l-2").await.called.open);
        let mut told = None;
        while let Some(said) = pauses.recv(Duration::ZERO).unwrap() {
            told = told.or(said.parse::<CallPause>().unwrap().leaves);
        }
        assert_eq!(told.as_deref(), stays, "{words}");
        let asked = judge.1.lock().unwrap().clone();
        assert_eq!(asked.len(), 2, "at its end it was known: {asked:?}");
        assert!(asked[1].contains("who was the first person?") && asked[1].contains(words));
        assert!(talks.1.lock().unwrap().is_empty());
    }
}

/// The line was over with the same words before the model failed on them: it is asked once more, with
/// the line's own words.
#[tokio::test]
async fn a_line_over_before_no_answer_came_is_asked_once_more() {
    let slow = Turn::says(&["la"]).every(Duration::from_millis(400));
    let to_whom = Scripted::new(vec![slow.ending(End::Failed), Turn::says(&["lamp"])]);
    let model = Arc::new(AtAPause {
        to_whom: to_whom.clone(),
        finished: Scripted::new(vec![Turn::says(&["done"])]),
    });
    let mut lamp = Lamp::new("pause-again", Some(model));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    lamp.room_in_a_talk(None, true);
    let until_us = pause_from(&mut lamp, "l-1", None);
    let (_, said) = wait_for_pause(&mut pauses, until_us).await;
    assert_eq!(said.finished, Finished::Yes);
    lamp.says("l-1", "What time is it?");
    assert!(lamp.settled("l-1").await.called.open);
    assert_eq!(to_whom.asked().len(), 2);
}

/// A called line's better words come at the pause it ends at (contract 0.361): the answer is begun on them, and that one
/// is said. The line's own second reading brings the same words, so nobody is asked a third time, and whether they had
/// finished was asked once.
#[tokio::test]
async fn an_answer_is_begun_on_the_better_words_of_its_pause() {
    better_at_pause(
        "better",
        "Hey Lamp, what dime is it?",
        "Hey Lamp, what time is it?",
        true,
        0,
    )
    .await;
}

/// An ordinary line needs another judgment on the new words, but its
/// corrected reply should survive whether the first reading comes back or not.
#[tokio::test]
async fn the_better_reply_waits_for_the_new_judgment() {
    for (name, coming) in [("better-end", false), ("better-coming", true)] {
        better_at_pause(name, "What dime is it?", "What time is it?", coming, 2).await;
    }
}

async fn better_at_pause(name: &str, first: &str, better: &str, coming: bool, judgments: usize) {
    let model = Arc::new(AtAPause {
        to_whom: Scripted::new(vec![Turn::says(&["lamp"]); judgments]),
        finished: Scripted::new(vec![Turn::says(&["answer"])]),
    });
    let talker = Scripted::new(vec![
        Turn::says(&["Ten."]),
        Turn::says(&["Half past nine."]),
    ]);
    let mut lamp = Lamp::with_talker(name, Some(model.clone()), Some(talker.clone()));
    let mut decisions = lamp.bus.subscribe(crate::DECISION_TOPIC, "test").unwrap();
    let answering = lamp.answering();
    lamp.room();
    let until_us = monotonic_us();
    let mut line = json!({"line": "l-1", "final": false, "called": {"open": false, "why": null},
        "who": null, "start_us": until_us - 900_000, "words": first, "until_us": until_us});
    lamp.lines.publish_json(monotonic_us(), &line).unwrap();
    assert_eq!(asked_of(&talker, 1).await, [first]);
    asked_of(&model.finished, 1).await;
    line["words"] = better.into();
    line["again"] = "better".into();
    line["sound"] = json!({"for_ms": 900, "heard_by": "nova"});
    lamp.lines.publish_json(monotonic_us(), &line).unwrap();
    assert_eq!(asked_of(&talker, 2).await, [first, better]);
    // Over in that pause, it is told as any line that is read a second time, until the mind has that.
    line["final"] = true.into();
    line["until_us"] = serde_json::Value::Null;
    let by = Instant::now() + Duration::from_secs(10);
    let decision = loop {
        assert!(Instant::now() < by, "never answered");
        let two = [
            (first, Some("coming"), "parakeet"),
            (better, Some("better"), "nova"),
        ];
        let one = [(better, None, "nova")];
        let readings = if coming { &two[..] } else { &one[..] };
        for &(words, again, reader) in readings {
            line["words"] = words.into();
            line["again"] = json!(again);
            line["sound"]["heard_by"] = reader.into();
            lamp.lines.publish_json(monotonic_us(), &line).unwrap();
        }
        if let Some(message) = decisions.recv(Duration::from_millis(1)).unwrap() {
            break message.parse::<Decision>().unwrap();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(decision.cause_id, "l-1");
    assert_eq!(asked_of(&talker, 2).await, [first, better]);
    assert_eq!(model.finished.asked().len(), 1);
    assert_eq!(model.to_whom.asked().len(), judgments, "{name}");
    lamp.stop.store(true, Ordering::Relaxed);
    answering.join().unwrap().unwrap();
}

/// The answer is begun at the pause, beside both questions. The line that ends there with the same
/// words goes on with it, and the talker's model is asked once; one that went on is asked anew, of the
/// whole line.
#[tokio::test]
async fn the_talk_is_begun_at_the_pause_the_line_ends_at() {
    for (name, whole, sure, judgments, asks) in [
        ("pause-talk", "What time is it?", None, 1, 1),
        ("pause-sure", "What time is it?", Some(99), 1, 1),
        ("pause-noise", "What time is it?", Some(5), 2, 1),
        ("pause-more", "What time is it in London?", None, 2, 2),
    ] {
        let model = Arc::new(AtAPause {
            to_whom: Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["lamp"])]),
            finished: Scripted::new(vec![Turn::says(&["done"])]),
        });
        let turns = vec![Turn::says(&["Half past nine."]); 2];
        let talker = Scripted::new(turns);
        let mut lamp = Lamp::with_talker(name, Some(model.clone()), Some(talker.clone()));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        let mut decisions = lamp.bus.subscribe(crate::DECISION_TOPIC, "test").unwrap();
        let answering = lamp.answering();
        let (until_us, _) = paused(&mut lamp, &mut pauses).await;
        talk_begun(&talker).await;
        let over = json!({"line": "l-1", "final": true, "called": {"open": false, "why": null},
            "who": null, "start_us": until_us - 900_000, "words": whole, "person_sure": sure});
        lamp.lines.publish_json(monotonic_us(), &over).unwrap();
        let by = Instant::now() + Duration::from_secs(10);
        let decision = loop {
            assert!(Instant::now() < by, "never answered");
            if let Some(message) = decisions.recv(Duration::from_millis(1)).unwrap() {
                break message.parse::<Decision>().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        };
        assert_eq!(decision.cause_id, "l-1");
        assert_eq!(model.to_whom.asked().len(), judgments, "{name}");
        let asked = talker.asked();
        assert_eq!(asked.len(), asks, "{whole}");
        assert!(crate::aloud::same_words(&asked[asks - 1].words, whole));
        lamp.stop.store(true, Ordering::Relaxed);
        answering.join().unwrap().unwrap();
    }
}

/// The provisional yes cannot release the waiting reply when a late
/// voice changes the judge's mind.
#[tokio::test]
async fn a_final_no_lets_the_waiting_reply_go_unsaid() {
    let model = Arc::new(AtAPause {
        to_whom: Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["person"])]),
        finished: Scripted::new(vec![Turn::says(&["done"])]),
    });
    let talker = Scripted::new(vec![Turn::says(&["Half past nine."])]);
    let mut lamp = Lamp::with_talker("pause-unsaid", Some(model.clone()), Some(talker.clone()));
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    let mut decisions = lamp.bus.subscribe(crate::DECISION_TOPIC, "test").unwrap();
    let answering = lamp.answering();
    let (until_us, _) = paused(&mut lamp, &mut pauses).await;
    talk_begun(&talker).await;
    let over = json!({"line":"l-1", "final":true, "called":{"open":false},
        "start_us":until_us - 900_000, "words":"what time is it?",
        "sound":{"for_ms":900, "voice":61}});
    lamp.lines.publish_json(monotonic_us(), &over).unwrap();
    assert!(!lamp.settled("l-1").await.called.open);
    let by = Instant::now() + Duration::from_secs(10);
    while lamp.mind.as_ref().unwrap().has_a_talk_begun("l-1") {
        assert!(
            Instant::now() < by,
            "reply still waiting after a settled no"
        );
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    lamp.stop.store(true, Ordering::Relaxed);
    answering.join().unwrap().unwrap();
    assert_eq!(model.to_whom.asked().len(), 2);
    assert_eq!(talker.asked().len(), 1);
    assert!(decisions.recv(Duration::from_millis(1)).unwrap().is_none());
}

/// A judge that began after the line was judged: nobody had how its reading went, so it is judged by the
/// better words, answered, and had. The answerer began later still, and finds the verdict that says so.
#[tokio::test]
async fn a_judge_that_began_since_judges_the_line_by_its_second_reading() {
    let talker = Scripted::new(vec![Turn::says(&["Ten."]), Turn::says(&["Twice."])]);
    let mut lamp = Lamp::with_talker("since", None, Some(talker.clone()));
    lamp.room();
    let words = "Hey Lamp, what time is it?";
    let had = lamp.read_until_had("l-1", Some(words), "better").await;
    assert!(had.called.open, "{had:?}");
    let answering = lamp.answering();
    assert_eq!(asked_of(&talker, 1).await, [words]);
    lamp.stop.store(true, Ordering::Relaxed);
    answering.join().unwrap().unwrap();
}

/// Whoever heard the line stopped before its second reading was over: the line is answered by its first words, once.
/// While it runs, however long the reading takes, the line waits.
#[tokio::test]
async fn a_line_whose_writer_is_gone_waits_for_no_second_reading() {
    let talker = Scripted::new(vec![Turn::says(&["Ten."]), Turn::says(&["Twice."])]);
    let mut lamp = Lamp::with_talker("reader-gone", None, Some(talker.clone()));
    let answering = lamp.answering();
    lamp.room();
    let words = "Hey Lamp, what time is it?";
    lamp.reads("l-1", Some(words), None);
    lamp.settled("l-1").await;
    lamp.reads("l-1", Some(words), Some("coming"));
    let until = Instant::now() + pai_bus::DEFAULT_LEASE + Duration::from_secs(1);
    while Instant::now() < until {
        lamp.lines.alive().unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(talker.asked().is_empty(), "its writer still runs");
    // Another run of it is another writer.
    lamp.lines = (lamp.bus)
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    lamp.lines.alive().unwrap();
    assert_eq!(asked_of(&talker, 1).await, [words]);
    assert_eq!(lamp.mind.as_ref().unwrap().readings_waiting(), (0, 0));
    lamp.stop.store(true, Ordering::Relaxed);
    answering.join().unwrap().unwrap();
}

/// Words let go of by a forget don't come back with the line's second reading, and what it finds no words
/// in is said by nobody.
#[tokio::test]
async fn a_second_reading_brings_no_words_back_that_were_forgotten() {
    let talker = Scripted::new(Vec::new());
    let mut lamp = Lamp::with_talker("forgot", None, Some(talker));
    let mut forgets = (lamp.bus)
        .publisher_declared(
            pai_msgs::MemoryForgot::TOPIC,
            &pai_msgs::MemoryForgot::declaration(),
            "memory",
        )
        .unwrap();
    let senses = lamp.mind.clone().unwrap().senses.clone();
    let words = |line: &str| senses.heard_words(line);
    lamp.reads("l-1", Some("I am Halen."), None);
    assert_eq!(words("l-1").as_deref(), Some("I am Halen."));
    lamp.reads("l-1", Some("I am Helen."), Some("better"));
    assert_eq!(words("l-1").as_deref(), Some("I am Helen."));
    lamp.reads("l-1", None, Some("none"));
    assert_eq!(words("l-1").as_deref(), Some("I am Helen."));
    // Of a sound the first reader made words: said by nobody, and still there for who judges the line.
    lamp.reads("l-3", Some("Thank you."), Some("coming"));
    assert_eq!(words("l-3").as_deref(), Some("Thank you."));
    lamp.reads("l-3", None, Some("none"));
    assert_eq!(words("l-3"), None);
    let kept = senses.heard_line("l-3").unwrap();
    assert_eq!(kept.words.as_deref(), Some("Thank you."));
    // A second reading that failed says nothing of them: they are all there is.
    lamp.reads("l-4", Some("Good night."), Some("coming"));
    lamp.reads("l-4", Some("Good night."), Some("not_read"));
    assert_eq!(words("l-4").as_deref(), Some("Good night."));
    let line = json!({"line": "l-2", "final": true, "called": {"open": false}, "start_us": monotonic_us(),
        "words": "I am Peter.", "again": "coming", "sound": {"for_ms": 900, "heard_by": "parakeet"}});
    lamp.lines.publish_json(monotonic_us(), &line).unwrap();
    assert!(words("l-2").is_some());
    forgets
        .publish_json(monotonic_us(), &pai_msgs::MemoryForgot { person: None })
        .unwrap();
    assert_eq!(words("l-2"), None);
    let mut better = line;
    better["again"] = json!("better");
    better["sound"]["heard_by"] = json!("nova");
    lamp.lines.publish_json(monotonic_us(), &better).unwrap();
    assert_eq!((words("l-1"), words("l-2")), (None, None));
}

/// At a pause as well the sound near its name is told with whom the line was said to. Whether they
/// have finished has nothing to do with it (hear-m2, #12964, 26 Dec: told there too, it made two of
/// 80 whole questions look cut).
#[tokio::test]
async fn how_near_its_name_was_heard_is_told_at_a_pause_too() {
    let to_whom = Scripted::new(vec![Turn::says(&["lamp"])]);
    let finished = Scripted::new(vec![Turn::says(&["done"])]);
    let model = Arc::new(AtAPause {
        to_whom: to_whom.clone(),
        finished: finished.clone(),
    });
    let mut lamp = Lamp::new("pause-near", Some(model));
    let mut nears = (lamp.bus)
        .publisher_declared(
            pai_msgs::NameHeard::TOPIC,
            &pai_msgs::NameHeard::declaration(),
            "name",
        )
        .unwrap();
    nears
        .publish_json(monotonic_us(), &json!({"score": 0.59, "ago_ms": 0}))
        .unwrap();
    // Read first in each look: 100 ms is ten of them.
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
    paused(&mut lamp, &mut pauses).await;
    lamp.says("l-1", "What time is it?");
    assert!(lamp.settled("l-1").await.called.open);
    let told = |model: &Scripted| -> Vec<bool> {
        (model.asked().iter())
            .map(|ask| ask.words.contains("much like your name: 59 of 100"))
            .collect()
    };
    assert_eq!((told(&to_whom), told(&finished)), (vec![true], vec![false]));
}

/// Somebody calls it by name while an alarm is due, and the message with their words is lost on the way. The judge and the
/// voice's own desk together: nothing is said as long as those words may still come, and then the call is settled as one
/// nobody could read. So the alarm is heard, with no other line in between (the laptop team and Reviewer 6 on #13006, 27 Dec).
#[tokio::test]
async fn a_call_whose_words_are_lost_silences_nobody() {
    use pai_msgs::{ActFor, HearingTurn, NameHeard, SpeakerPlayed};
    use pai_speak::desk::{Ask, Desk};
    let mut lamp = Lamp::new("lost", None);
    lamp.room();
    let on = |topic: &str, declared: pai_bus::Declaration| {
        (lamp.bus.publisher_declared(topic, &declared, "hear")).unwrap()
    };
    let mut turns = on(HearingTurn::TOPIC, HearingTurn::declaration());
    let mut names = on(NameHeard::TOPIC, NameHeard::declaration());
    let mut heard = on(HearingHeard::TOPIC, HearingHeard::declaration());
    let mut desk = Desk::default();
    let begun = monotonic_us();
    let mut turn = |desk: &mut Desk, state: &str| {
        let now = monotonic_us();
        let turn = json!({"line": "l-1", "state": state, "since_us": if state == "ended" { now } else { begun }});
        turns.publish_json(now, &turn).unwrap();
        desk.talks(Some(serde_json::from_value(turn).unwrap()));
    };
    let mut told = |open: bool| {
        let now = monotonic_us();
        let line = open.then(|| json!({"id": "l-1", "start_us": begun}));
        let mut said = json!({"until_us": now});
        if let Some(line) = line {
            said["line"] = line;
        }
        heard.publish_json(now, &said).unwrap();
    };
    turn(&mut desk, "speaking");
    let name = json!({"hearing": begun, "score": 0.95, "ago_ms": 0, "rising": true});
    names.publish_json(monotonic_us(), &name).unwrap();
    turn(&mut desk, "ended");
    // The alarm, as its owner asks for it in plain words, and all its sound.
    let ask = Ask {
        id: "alarm".into(),
        private_read: false,
        cause: None,
        source: None,
        whose: ActFor::Person,
        asked_us: begun,
        by_us: begun + 600_000_000,
        waits: true,
        own: false,
        answers_nobody: true,
        line: None,
        voice: None,
        gives_way: false,
        rings: true,
        ring: None,
        warns: false,
        beside_talk: false,
        between: false,
        speech: true,
    };
    let words = json!({"talk": "t-1", "n": 1, "text": "Time for your train.", "ended": "whole"});
    (desk.ask(ask, serde_json::from_value(words).unwrap())).unwrap();
    let talk = desk.words("alarm").unwrap();
    while let Some((nth, _)) = talk.to_ask() {
        talk.sound(nth, &[9; 4_800]);
        talk.sounded(nth);
    }
    // How much of it was heard, once the desk had these verdicts.
    let mut listen = |lamp: &mut Lamp, for_ms: u64| {
        let (mut settled, until) = (None, Instant::now() + Duration::from_millis(for_ms));
        let mut heard = 0;
        while Instant::now() < until {
            while let Some(message) = lamp.verdicts.recv(Duration::ZERO).unwrap() {
                let verdict: CallVerdict = message.parse().unwrap();
                desk.judged(&verdict);
                settled = settled.or(verdict.settled.then_some(verdict.called.open));
            }
            while let Some(block) = desk.sounding().and_then(|talk| talk.way.due()) {
                let from = block.header.from;
                heard = from + block.samples.len() as u64 / 2;
                let ended = block.header.last.then_some("whole");
                desk.sounding().unwrap().way.taken(block);
                let played: SpeakerPlayed =
                    serde_json::from_value(json!({"of": "alarm", "from": from,
                    "to": heard, "start_us": 1, "end_us": 2, "level": 0.1, "ended": ended}))
                    .unwrap();
                desk.played(&played);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        (settled, heard)
    };
    // `pai-hear` still has that line to tell: whoever called is waited for.
    told(true);
    assert_eq!(listen(&mut lamp, 400), (None, 0));
    // It has told it, and it never came here.
    told(false);
    let (settled, heard) = listen(&mut lamp, 1_500);
    assert_eq!(settled, Some(true), "they did call");
    assert_eq!(heard, 4_800, "the alarm");
}

/// "Hey Lamp, what day is it today?" was read as "Taylor. …", its name nearly heard, and let go before the better words were there (the
/// lamp, 28 Dec, 15:11). Where the ear says that they come, a call is one by them. A line that stays somebody else's is answered by nobody,
/// and the ear is told that its second reading is had, or it would say it for ever. So it is where the first reader had no word at all at a sure
/// sound.
#[tokio::test]
async fn a_name_nearly_heard_is_judged_once_the_better_words_are_there() {
    let first = Some("Taylor. What day is it today?");
    for (name, first, score, better, called) in [
        (
            "near-call",
            first,
            0.84,
            "Hey Lamp, what day is it today?",
            true,
        ),
        (
            "near-other",
            first,
            0.84,
            "Taylor, what day is it today?",
            false,
        ),
        (
            "near-same",
            first,
            0.84,
            "Taylor. What day is it today?",
            false,
        ),
        (
            "none-call",
            None,
            0.97,
            "Hey Lamp, what day is it today?",
            true,
        ),
        ("none-other", None, 0.97, "What day is it today?", false),
    ] {
        let model = Scripted::new(vec![Turn::says(&["person"]), Turn::says(&["person"])]);
        let talker = Scripted::new(vec![Turn::says(&["Monday."])]);
        let mut lamp = Lamp::with_talker(name, Some(model), Some(talker.clone()));
        let _talk = lamp.answering();
        lamp.room();
        let mut names = (lamp.bus)
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        let near = json!({"hearing": monotonic_us(), "score": score, "ago_ms": 0});
        names.publish_json(monotonic_us(), &near).unwrap();
        lamp.reads("l-1", first, Some("coming"));
        // The judge has long said "a person" of the first words.
        tokio::time::sleep(Duration::from_millis(400)).await;
        let by = Instant::now() + Duration::from_secs(10);
        let had = loop {
            assert!(Instant::now() < by, "{name}: never had");
            lamp.reads("l-1", Some(better), Some("better"));
            tokio::time::sleep(Duration::from_millis(20)).await;
            let mut all = std::iter::from_fn(|| lamp.verdicts.recv(Duration::ZERO).unwrap())
                .map(|message| message.parse::<CallVerdict>().unwrap());
            if let Some(had) = all.find(|verdict| verdict.again.is_some()) {
                break had;
            }
        };
        assert!(had.settled && had.called.open == called, "{name}: {had:?}");
        // It is asked with the better words when their turn comes, however busy the machine is.
        let by = Instant::now() + Duration::from_secs(10);
        while called
            && talker.asked().last().is_none_or(|ask| ask.words != better)
            && Instant::now() < by
        {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        // As for any line, an answer is begun beside the question whose it is. For somebody else it is let go, with all that was read.
        let mind = lamp.mind.as_ref().unwrap();
        assert!(!mind.has_a_talk_begun("l-1"), "{name}");
        if called {
            assert_eq!(
                talker.asked().last().map(|ask| ask.words.as_str()),
                Some(better)
            );
        }
        assert_eq!(mind.readings_waiting(), (0, 0), "{name}");
    }
}

/// Its ears open by its name, a sleeping lamp hears who called it by what the ears tell: a line that had words, and is told without them,
/// hadn't its name, and nobody is asked. Words that are told had it, in the line or up to the name, however they read. No word at all is
/// "Lamp?", and what couldn't be read is a call as well. Awake the lamp has looked up at that sound: with no word it was that, and
/// words without its name are asked about.
#[tokio::test]
async fn asleep_a_line_told_without_the_words_it_had_is_no_call() {
    let name = Some(CalledWhy::Name);
    for (asleep, words, unread, had_words, why) in [
        (true, None, false, true, None),
        (true, None, false, false, name),
        (true, None, true, false, name),
        (
            true,
            Some("Heyland, is anybody sitting here?"),
            false,
            true,
            name,
        ),
        (true, Some("Hey Lamp, what time is it?"), false, true, name),
        (false, None, false, false, None),
        (
            false,
            Some("Hey man, what time is it?"),
            false,
            true,
            Some(CalledWhy::ForMe),
        ),
    ] {
        let model = Scripted::new(vec![Turn::says(&["lamp"]), Turn::says(&["lamp"])]);
        let mut lamp = Lamp::new("name-asleep", Some(model.clone()));
        lamp.room();
        let mut gate = (lamp.bus)
            .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")
            .unwrap();
        let mut names = (lamp.bus)
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        let mut turns = (lamp.bus)
            .publisher_declared(
                pai_msgs::HearingTurn::TOPIC,
                &pai_msgs::HearingTurn::declaration(),
                "hear",
            )
            .unwrap();
        let mut opens = (lamp.bus)
            .subscribe_typed(CallOpen::TOPIC, "test", CallOpen::TYPE)
            .unwrap();
        let wait = || tokio::time::sleep(Duration::from_millis(60));
        let start_us = monotonic_us();
        if asleep {
            let sleeps = json!({"open": false, "why": "put_to_sleep", "name": true});
            gate.publish_json(start_us, &sleeps).unwrap();
            wait().await;
        }
        let name = json!({"score": 0.95, "ago_ms": 0});
        names.publish_json(start_us + 1_000, &name).unwrap();
        let senses = if asleep {
            json!({"open": true, "why": "like_its_name"})
        } else {
            json!({"open": true})
        };
        gate.publish_json(monotonic_us(), &senses).unwrap();
        let turn = |state: &str| json!({"line": "l-1", "state": state, "since_us": start_us});
        turns.publish_json(start_us, &turn("speaking")).unwrap();
        wait().await;
        let mut ended = turn("ended");
        ended["since_us"] = json!(start_us + 50_000);
        if !unread {
            ended["words"] = json!(had_words);
        }
        turns.publish_json(monotonic_us(), &ended).unwrap();
        wait().await;
        let mut over = json!({"line": "l-1", "final": true, "called": {"open": false, "why": null},
            "who": null, "start_us": start_us, "words": words});
        if unread {
            over["words_unknown"] = json!(true);
        }
        // Asleep the ear tells words without the name only where the piece up to it had it, and says so (contract 0.547).
        if asleep && words.is_some_and(|words| !words.contains("Lamp")) {
            over["sound"] = json!({"for_ms": 900, "heard_by": "parakeet", "named": true});
        }
        lamp.lines.publish_json(monotonic_us(), &over).unwrap();
        let called = lamp.settled("l-1").await.called;
        assert_eq!(
            called.why.filter(|_| called.open),
            why,
            "{asleep} {words:?}"
        );
        let asked = usize::from(why == Some(CalledWhy::ForMe));
        assert_eq!(model.asked().len(), asked, "{asleep} {words:?}");
        let shown = std::iter::from_fn(|| opens.recv(Duration::ZERO).unwrap())
            .any(|said| said.parse::<CallOpen>().unwrap().open.is_some());
        assert!(!shown, "nothing shows that it listens: {asleep} {words:?}");
        // Awake, however it came to that, a line without its name is asked about.
        gate.publish_json(monotonic_us(), &json!({"open": true}))
            .unwrap();
        wait().await;
        lamp.room();
        let start_us = monotonic_us();
        names.publish_json(start_us + 1_000, &name).unwrap();
        wait().await;
        let over = json!({"line": "l-2", "final": true, "called": {"open": false, "why": null},
            "who": null, "start_us": start_us, "words": "Hey man, what time is it?"});
        lamp.lines.publish_json(monotonic_us(), &over).unwrap();
        let next = lamp.settled("l-2").await.called;
        assert_eq!(
            (next.why, model.asked().len()),
            (Some(CalledWhy::ForMe), asked + 1)
        );
    }
}

/// The same at a name only nearly heard: the ears tell a line whose name is written in the piece up to it as such (contract 0.547), and that is
/// a call without anybody asked. One without any word is none.
#[tokio::test]
async fn asleep_a_name_nearly_heard_calls_by_what_is_written() {
    for (words, named, why) in [
        (Some("Heyland, is anybody sitting here?"), true, true),
        (Some("Hey Lamp, what time is it?"), false, true),
        (None, false, false),
    ] {
        let model = Scripted::new(vec![Turn::says(&["person"])]);
        let mut lamp = Lamp::new("nearly-asleep", Some(model.clone()));
        lamp.room();
        let mut gate = (lamp.bus)
            .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")
            .unwrap();
        let mut names = (lamp.bus)
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        let start_us = monotonic_us();
        let name = json!({"score": 0.85, "ago_ms": 0});
        names.publish_json(start_us + 1_000, &name).unwrap();
        let opened = json!({"open": true, "why": "like_its_name"});
        gate.publish_json(monotonic_us(), &opened).unwrap();
        tokio::time::sleep(Duration::from_millis(60)).await;
        let over = json!({"line": "l-1", "final": true, "called": {"open": false, "why": null}, "who": null,
            "start_us": start_us, "words": words, "sound": {"for_ms": 1_500, "named": named}});
        lamp.lines.publish_json(monotonic_us(), &over).unwrap();
        let called = lamp.settled("l-1").await.called;
        assert_eq!((called.open, model.asked().len()), (why, 0), "{words:?}");
    }
}

/// The name was read in the piece up to it alone (contract 0.547): the line is a call, and nobody is asked, though its sound was weak and its
/// words have another name. Where the line has the lamp in passing, or others spoke before the name, the model is asked as ever.
#[tokio::test]
async fn a_name_that_only_the_piece_up_to_it_has_calls_the_line() {
    for (words, named, before, asked) in [
        ("Heyland, is anybody sitting here?", true, false, 0),
        ("Heyland, is anybody sitting here?", false, false, 1),
        ("We bought a lamp for the desk.", true, false, 1),
        (
            "And that was the news. Heyland, what's next?",
            true,
            true,
            1,
        ),
    ] {
        let model = Scripted::new(vec![Turn::says(&["person"])]);
        let mut lamp = Lamp::new("piece", Some(model.clone()));
        lamp.room();
        let over = json!({"line": "l-1", "final": true, "called": {"open": false, "why": null}, "who": null,
            "start_us": monotonic_us(), "words": words, "words_before_name": before,
            "sound": {"for_ms": 1_500, "named": named}});
        lamp.lines.publish_json(monotonic_us(), &over).unwrap();
        let called = lamp.settled("l-1").await.called;
        assert_eq!(model.asked().len(), asked, "{words} {named}");
        let why = (asked == 0).then_some(CalledWhy::Name);
        assert_eq!(called.why.filter(|_| called.open), why, "{words} {named}");
    }
}

/// "Hi. Hey Lamp, what time is it?" is a call, whatever its sound, and nobody is asked. The same with another's name is for the judge.
#[tokio::test]
async fn a_greeting_before_the_call_takes_nothing_back() {
    for (words, asked) in [
        ("Hi. Hey Lamp, what time is it?", 0),
        ("Hi. Hey Max, what time is it?", 1),
    ] {
        let model = Scripted::new(vec![Turn::says(&["person"])]);
        let mut lamp = Lamp::new("greets-twice", Some(model.clone()));
        lamp.room();
        let over = json!({"line": "l-1", "final": true, "called": {"open": false, "why": null}, "who": null,
            "start_us": monotonic_us(), "words": words, "sound": {"for_ms": 1_500, "heard_by": "nova"}});
        lamp.lines.publish_json(monotonic_us(), &over).unwrap();
        let called = lamp.settled("l-1").await.called;
        assert_eq!(model.asked().len(), asked, "{words}");
        assert_eq!(called.open, asked == 0, "{words}");
    }
}

/// Through the running judge, as no scene of the virtual lamp has a pause in a line: over its own words somebody says a bare stop and pauses, and the model says it was
/// said to a person, as it did for four of eleven on the lamp (28 Dec). The stop is told at that pause, and nobody is told that the
/// words were for others. What isn't one is told so, as before.
#[tokio::test]
async fn a_bare_stop_at_a_pause_over_its_words_is_told_there_whatever_the_model_says() {
    for (n, (words, stops)) in [("Stop.", true), ("Wait.", true), ("Stop the timer.", false)]
        .into_iter()
        .enumerate()
    {
        let model = Arc::new(AtAPause {
            to_whom: Scripted::new(vec![Turn::says(&["person"]), Turn::says(&["person"])]),
            finished: Scripted::new(vec![
                Turn::says(&["mid", "dle"]).every(Duration::from_millis(500)),
            ]),
        });
        let mut lamp = Lamp::new(&format!("stop-pause-{n}"), Some(model));
        let mut pauses = lamp.bus.subscribe(CallPause::TOPIC, "test").unwrap();
        let mut voice = lamp
            .bus
            .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "speak")
            .unwrap();
        lamp.room();
        let speaks = |voice: &mut pai_bus::Publisher| {
            voice
                .publish_json(monotonic_us(), &json!({"state": "speaking"}))
                .unwrap();
        };
        for _ in 0..12 {
            speaks(&mut voice);
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        pause_with(&mut lamp, "l-1", None, words);
        let (mut told, mut others) = (false, None);
        for _ in 0..60 {
            speaks(&mut voice);
            while let Some(message) = lamp.verdicts.recv(Duration::ZERO).unwrap() {
                let verdict: CallVerdict = message.parse().unwrap();
                told |= matches!(verdict.kind, Some(CallKind::Stop | CallKind::Pause));
            }
            while let Some(message) = pauses.recv(Duration::ZERO).unwrap() {
                let said: CallPause = message.parse().unwrap();
                others = said.to_others.or(others);
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        assert_eq!((told, others), (stops, (!stops).then_some(true)), "{words}");
    }
}
