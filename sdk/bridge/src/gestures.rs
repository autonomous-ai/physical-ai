//! A program's gestures and own moves: what it sends on `body/mood` is asked of `pai-act`
//! (`act/ask`, kind `body`, as `computer`), so the lamp's one order holds them beside a talk, a
//! person's ask and a stop. They play and are told as before:
//!
//! - one at a time: one asked while another still plays is told `dropped`, as the body dropped it;
//! - one `pai-act` refuses is told `dropped`, on `body/gesture`, where the program waits for it;
//! - nine clips are `pai-act`'s under other names (the body's v1 moves): asked under those, and told
//!   under the program's own;
//! - a gesture is asked at level 1, the clip as the body's own gesture plays it, and at the
//!   program's priority, else `conversation`, as the body takes a gesture that names none.
//!
//! A mood, a gesture `pai-act` has no name for, and everything on a lamp with no `pai-act` go to the
//! body as sent.
use pai_bus::Bus;
use pai_ipc::act_ask::{self, NotDone};
use pai_msgs::{
    ActFrom, ActNow, ActRequest, ActionKind, BodyMoveRequest, Claim, Drawn, DrawnMove, StepAction,
};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// The bridge's name as it asks.
const SOURCE: &str = "bridge";
/// The name it reads `act/now` under.
const WATCHER: &str = "bridge_gesture";
/// Whose `body/gesture` calls a move asked through `pai-act`, unless a paired computer's.
const ACTS: &str = "pai-act";
/// The longest an ask is waited for, as a part waits for another's act.
const WITHIN: Duration = Duration::from_secs(2);
/// The body's gestures `pai-act` knows by the same name.
const SAME: [&str; 14] = [
    "nod",
    "headshake",
    "greeting",
    "laugh",
    "shy",
    "stretching",
    "idle",
    "acknowledge",
    "curious",
    "confused",
    "sleepy",
    "excited",
    "scanning",
    "listening",
];
/// The body's gestures `pai-act` knows by another: the program's name, and `pai-act`'s.
const RENAMED: [(&str, &str); 9] = [
    ("happy", "happy_wiggle"),
    ("caring", "sad"),
    ("surprised", "shock"),
    ("scared", "fear"),
    ("dance_chill", "music_chill"),
    ("dance_groove", "music_groove"),
    ("dance_hype", "music_hype"),
    ("dance_waltz", "music_waltz"),
    ("dance_jazz", "music_jazz"),
];

/// The one gesture or move of a program that plays now.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Playing {
    program: String,
    bodys: String,
    /// The `source` the program named, told back on the word of its own move.
    asker: Option<String>,
    /// A move of the same name had the head as this one was asked: its end comes first.
    others: bool,
    /// Its own end has been told: a later word of the name is another's.
    done: bool,
}

#[derive(Default)]
pub(crate) struct Book(Mutex<Option<Playing>>);

impl Book {
    fn playing(&self) -> MutexGuard<'_, Option<Playing>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A `body/gesture` message as a program knows it: what plays is told under its name and, where
    /// the body says it is `pai-act`'s, under the source the program asked it as: the released
    /// libraries leave out a word that names somebody else.
    pub(crate) fn told(&self, payload: &mut Vec<u8>) {
        let mut playing = self.playing();
        let Some(playing) = playing.as_mut() else {
            return;
        };
        let Ok(Value::Object(mut event)) = serde_json::from_slice(payload) else {
            return;
        };
        if event.get("name").and_then(Value::as_str) != Some(playing.bodys.as_str()) {
            return;
        }
        event.insert("name".into(), json!(playing.program));
        let through_act = event.get("source").and_then(Value::as_str) == Some(ACTS);
        // A word that names another, a paired computer say, is left as it is.
        if through_act || !event.contains_key("source") {
            let ends = matches!(event["state"].as_str(), Some("over" | "dropped"));
            if ends && playing.others {
                playing.others = false;
            } else if !playing.done {
                if let (true, Some(asker)) = (through_act, &playing.asker) {
                    event.insert("source".into(), json!(asker));
                }
                playing.done = ends;
            }
        }
        *payload = Value::Object(event).to_string().into_bytes();
    }
}

/// Whether a move named `name` has the head now, by `act/now`'s newest word.
fn has_the_head(bus: &Bus, name: &str) -> bool {
    let listening = bus.subscribe(ActNow::TOPIC, WATCHER);
    let newest = listening.and_then(|mut listening| listening.latest());
    match newest {
        Ok(Some(message)) if !message.expired => serde_json::from_slice::<ActNow>(&message.payload)
            .is_ok_and(|now| {
                now.head
                    .now
                    .is_some_and(|held| held.what.as_deref() == Some(name))
            }),
        Ok(_) => false,
        Err(why) => {
            eprintln!("pai-bridge: act/now not read: {why}");
            false
        }
    }
}

/// What a `body/mood` request asks `pai-act` to play.
struct Asked {
    playing: Playing,
    args: BTreeMap<String, Value>,
    drawn: Option<DrawnMove>,
}

/// The gesture or move `request` asks for, if it is one `pai-act` can play with nothing lost.
fn asked(request: &Map<String, Value>) -> Option<Asked> {
    let known = ["gesture", "move", "source", "priority"];
    if request.keys().any(|key| !known.contains(&key.as_str())) {
        return None;
    }
    let mut args = BTreeMap::new();
    // A computer's ask names who asks: a program that names none is one.
    let source = request.get("source").cloned();
    let source = match &source {
        Some(Value::String(named)) => json!(crate::names::under(named)),
        Some(other) => other.clone(),
        None => json!("program"),
    };
    args.insert(ActRequest::SOURCE.to_owned(), source);
    let priority = request.get("priority").cloned();
    args.insert(
        ActRequest::PRIORITY.to_owned(),
        priority.unwrap_or_else(|| json!("conversation")),
    );
    let (program, bodys, drawn) = match (request.get("gesture"), request.get("move")) {
        (Some(Value::String(name)), None) => {
            let bodys = RENAMED
                .iter()
                .find(|(program, _)| program == name)
                .map(|(_, bodys)| *bodys)
                .or_else(|| SAME.contains(&name.as_str()).then_some(name.as_str()))?;
            args.insert("level".into(), json!(1));
            (name.clone(), bodys.to_owned(), None)
        }
        (None, Some(Value::Object(own))) => {
            let name = own.get("name")?.as_str()?;
            if own.len() != 3 || BodyMoveRequest::NAMED.contains(&name) {
                return None;
            }
            let drawn: DrawnMove = serde_json::from_value(json!({
                "step_ms": own.get("step_ms")?,
                "frames": own.get("frames")?,
            }))
            .ok()?;
            drawn.check().ok()?;
            (name.to_owned(), name.to_owned(), Some(drawn))
        }
        _ => return None,
    };
    Some(Asked {
        playing: Playing {
            program,
            bodys,
            asker: request
                .get("source")
                .and_then(Value::as_str)
                .map(str::to_owned),
            others: false,
            done: false,
        },
        args,
        drawn,
    })
}

fn act(asked: &Asked) -> ActRequest {
    ActRequest {
        id: pai_ipc::actions_call::call_id(SOURCE),
        at_us: pai_ipc::monotonic_us().max(1),
        cause: None,
        asked_by: None,
        from: ActFrom::Computer,
        withheld: None,
        forgot_us: None,
        action: StepAction {
            kind: ActionKind::Body,
            what: asked.playing.bodys.clone(),
            answers: None,
            args: asked.args.clone(),
        },
        when: None,
        drawn: asked.drawn.clone().map(Drawn::Move),
        work: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
    }
}

/// The word that `name` was not played, as the body says it.
fn dropped(name: &str, why: Option<String>) -> Vec<u8> {
    let mut event = json!({"name": name, "state": "dropped"});
    if let Some(why) = why {
        event["why"] = json!(format!("dropped: {why}"));
    }
    event.to_string().into_bytes()
}

/// `body/mood` for `request`; `None` when it is for the body as sent.
pub(crate) async fn call(
    shared: &Arc<crate::Shared>,
    request: &Map<String, Value>,
) -> Result<Option<Value>, String> {
    let Some(asked) = asked(request) else {
        return Ok(None);
    };
    let sent = Ok(Some(json!({"sent": true})));
    // Listening before it is asked, so that its end is never missed.
    let feed = shared
        .feeds
        .gestures(&shared.config.bus, shared.gestures.clone())
        .map_err(|fault| format!("body/gesture: {fault}"))?;
    let (heard, _) = feed.join(&shared.config.bus.now());
    {
        let mut playing = shared.gestures.playing();
        if playing.is_some() {
            drop(playing);
            feed.say(dropped(&asked.playing.program, None));
            return sent;
        }
        *playing = Some(Playing {
            others: has_the_head(&shared.config.bus, &asked.playing.bodys),
            ..asked.playing.clone()
        });
    }
    let request = act(&asked);
    let root = shared.config.bus.root().to_path_buf();
    let done =
        tokio::task::spawn_blocking(move || act_ask::request(&root, SOURCE, &request, WITHIN))
            .await;
    match done {
        // Given, or it may have been: the body's word on it frees the place.
        Ok(Ok(()) | Err(NotDone::Unknown)) => {
            let (shared, program) = (shared.clone(), asked.playing.program);
            tokio::spawn(async move {
                // The feed is held until its end, so that it is renamed and heard.
                let _feed = feed;
                ended(heard, &program).await;
                *shared.gestures.playing() = None;
            });
            sent
        }
        Ok(Err(NotDone::NotAsked(why))) if why == "not_there" => {
            *shared.gestures.playing() = None;
            Ok(None)
        }
        Ok(Err(NotDone::NotAsked(why) | NotDone::Said(why))) => {
            *shared.gestures.playing() = None;
            // Busy is dropped with no word of why, as the body drops a second one.
            let why = (why != "busy").then_some(why);
            feed.say(dropped(&asked.playing.program, why));
            sent
        }
        Err(_) => {
            *shared.gestures.playing() = None;
            Err("the ask for the gesture was lost".to_owned())
        }
    }
}

/// Until the body says `name` is over or dropped, or as long as any claim on it can hold. The
/// bridge's own words have no publisher and end nothing.
async fn ended(mut heard: tokio::sync::broadcast::Receiver<Arc<crate::feeds::Frame>>, name: &str) {
    let over = async {
        loop {
            match heard.recv().await {
                Ok(frame) if frame.key.is_some() => {
                    let event: Value = serde_json::from_slice(&frame.payload).unwrap_or_default();
                    let state = event["state"].as_str();
                    if event["name"] == name && matches!(state, Some("over" | "dropped")) {
                        return;
                    }
                }
                Ok(_) => {}
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_micros(Claim::MOST_US), over).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asks(request: Value) -> Option<Asked> {
        asked(request.as_object().unwrap())
    }

    #[test]
    fn a_gesture_is_asked_at_level_one_under_pai_acts_name_and_told_under_its_own() {
        let nod = asks(json!({"gesture": "nod", "source": "skill:a"})).unwrap();
        assert_eq!(
            json!(nod.args),
            json!({"source": "skill:a", "priority": "conversation", "level": 1})
        );
        let request = act(&nod);
        assert_eq!(request.check(), Ok(()));
        assert_eq!((request.from, request.asked_by), (ActFrom::Computer, None));
        let dance = asks(json!({"gesture": "dance_jazz", "priority": "skill"})).unwrap();
        assert_eq!(dance.playing.bodys, "music_jazz");
        assert_eq!(dance.args["priority"], "skill");
        let lamps = asks(json!({"gesture": "nod", "source": "agent:7"})).unwrap();
        assert_eq!(lamps.args["source"], "kit:agent:7");
        let book = Book::default();
        *book.playing() = Some(dance.playing);
        let mut told = br#"{"name":"music_jazz","state":"began"}"#.to_vec();
        book.told(&mut told);
        let told: Value = serde_json::from_slice(&told).unwrap();
        assert_eq!(told, json!({"name": "dance_jazz", "state": "began"}));
        let mut other = br#"{"name":"nod","state":"over"}"#.to_vec();
        book.told(&mut other);
        assert_eq!(other, br#"{"name":"nod","state":"over"}"#);
    }

    #[test]
    fn a_program_that_names_itself_hears_its_own_drop_and_nobody_elses() {
        let book = Book::default();
        let told = |book: &Book, word: Value| {
            let mut payload = word.to_string().into_bytes();
            book.told(&mut payload);
            serde_json::from_slice::<Value>(&payload).unwrap()
        };
        let drop = json!({"name": "happy_wiggle", "state": "dropped", "source": "pai-act",
            "why": "dropped: held by a hand"});
        let plays = |request: Value, others| {
            let asked = asks(request).unwrap();
            *book.playing() = Some(Playing {
                others,
                ..asked.playing
            });
        };
        let named = json!({"gesture": "happy", "source": "skill:hello"});

        plays(named.clone(), false);
        // A paired computer's move of the name keeps its own.
        let paired = json!({"name": "happy_wiggle", "state": "dropped", "source": "control:c"});
        assert_eq!(told(&book, paired)["source"], "control:c");
        let heard = told(&book, drop.clone());
        assert_eq!(heard["name"], "happy");
        assert_eq!(heard["source"], "skill:hello");
        // Its end is told: the next word of the name is another's.
        assert_eq!(told(&book, drop.clone())["source"], "pai-act");

        // The lamp's own of the name had the head: it goes first, and then the program's.
        plays(named, true);
        assert_eq!(told(&book, drop.clone())["source"], "pai-act");
        let began = json!({"name": "happy_wiggle", "state": "began"});
        assert_eq!(
            told(&book, began),
            json!({"name": "happy", "state": "began"})
        );
        assert_eq!(told(&book, drop.clone())["source"], "skill:hello");

        // One that named nobody gets the body's word as it is.
        plays(json!({"gesture": "happy"}), false);
        assert_eq!(told(&book, drop)["source"], "pai-act");
    }

    #[test]
    fn every_name_it_asks_is_one_pai_act_knows() {
        for name in SAME.iter().chain(RENAMED.iter().map(|(_, bodys)| bodys)) {
            assert!(BodyMoveRequest::NAMED.contains(name), "{name}");
        }
    }

    #[test]
    fn a_move_of_its_own_is_asked_drawn_and_everything_else_goes_to_the_body() {
        let frames = json!([[0, 0, 0, 0, 0], [10, 0, 0, 0, 0]]);
        let own = json!({"name": "mine", "step_ms": 600, "frames": frames});
        let asked = asks(json!({"move": own})).unwrap();
        assert_eq!(act(&asked).check(), Ok(()));
        assert!(asked.drawn.is_some() && !asked.args.contains_key("level"));
        for straight in [
            json!({"mood": "listening", "level": 100}),
            json!({"gesture": "thinking"}),
            json!({"gesture": "bob"}),
            json!({"gesture": "nod", "replace": true}),
            json!({"move": {"name": "nod", "step_ms": 600, "frames": frames}}),
            json!({"move": {"name": "mine", "step_ms": 600, "frames": []}}),
        ] {
            assert!(asks(straight.clone()).is_none(), "{straight}");
        }
    }
}
