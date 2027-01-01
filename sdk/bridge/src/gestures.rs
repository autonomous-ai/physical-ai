//! A program's gestures and own moves: what it sends on `body/mood` is asked of `pai-act`
//! (`act/ask`, as `computer`), so the lamp's one order holds them beside a talk, a person's ask and
//! a stop: a gesture as the library's act of that name, a move of the program's own as it drew it.
//! They are told as before:
//!
//! - one at a time: one asked while another still plays is told `dropped`, as the body dropped it;
//! - one `pai-act` refuses is told `dropped`, on `body/gesture`, where the program waits for it;
//! - nine gestures are the library's under other names (v1's): asked under those, and told under the
//!   program's own;
//! - an act is asked for its moves alone, as the ring is the program's own to light;
//! - a move of the program's own ends as the body tells it on `body/gesture`; where the body can't,
//!   as when it went away in the middle, it is told `dropped` with the why of its ask ([`untold`]);
//! - an act may have several moves: the gesture is told `began` with the first and `over` when the act is
//!   done, once each, or `dropped`, with why, when something ended it before ([`follow`]);
//! - each is asked at the program's priority, else `conversation`, as the body takes a gesture that
//!   names none.
//!
//! A mood, a gesture the library has no act for, and everything on a lamp with no `pai-act` go to
//! the body as sent.
use crate::dance::{Held, LOOK};
use pai_bus::{Bus, Subscriber};
use pai_ipc::{
    act_ask::{self, NotDone},
    act_ends,
};
use pai_msgs::{
    ActFrom, ActNow, ActProgress, ActRequest, ActSort, ActStatus, ActionKind, BodyMoveRequest,
    Claim, Drawn, DrawnMove, StepAction,
};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// The bridge's name as it asks.
const SOURCE: &str = "bridge";
/// The name it reads `act/now` under.
const WATCHER: &str = "bridge_gesture";
/// Why a gesture was dropped whose end `pai-act` never said.
const GONE: &str = "pai-act has it no longer";
/// Whose `body/gesture` calls a move asked through `pai-act`, unless a paired computer's.
const ACTS: &str = "pai-act";
/// The longest an ask is waited for, as a part waits for another's act.
const WITHIN: Duration = Duration::from_secs(2);
/// The gestures that are the library's acts by the same name.
const SAME: [&str; 13] = [
    "nod",
    "headshake",
    "greeting",
    "laugh",
    "shy",
    "stretching",
    "acknowledge",
    "curious",
    "confused",
    "sleepy",
    "excited",
    "scanning",
    "listening",
];
/// The gestures that are the library's by another: the program's name, and the act's.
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
    /// The name the body tells it by, for a move of the program's own. None for an act, which is
    /// followed by its ask ([`follow`]).
    bodys: Option<String>,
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
        if playing.bodys.is_none() || event["name"].as_str() != playing.bodys.as_deref() {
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
    /// The act of the library, or the program's own move by its name.
    what: String,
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
    let (program, what, drawn) = match (request.get("gesture"), request.get("move")) {
        (Some(Value::String(name)), None) => {
            let act = RENAMED
                .iter()
                .find(|(program, _)| program == name)
                .map(|(_, act)| *act)
                .or_else(|| SAME.contains(&name.as_str()).then_some(name.as_str()))?;
            args.insert(ActRequest::MOVES_ALONE.to_owned(), json!(true));
            (name.clone(), act.to_owned(), None)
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
            bodys: drawn.is_some().then(|| what.clone()),
            asker: request
                .get("source")
                .and_then(Value::as_str)
                .map(str::to_owned),
            others: false,
            done: false,
        },
        what,
        args,
        drawn,
    })
}

fn act(asked: &Asked) -> ActRequest {
    ActRequest {
        id: pai_ipc::call_id::call_id(SOURCE),
        at_us: pai_ipc::monotonic_us().max(1),
        cause: None,
        asked_by: None,
        from: ActFrom::Computer,
        withheld: None,
        forgot_us: None,
        action: StepAction {
            kind: match asked.drawn {
                Some(_) => ActionKind::Body,
                None => ActionKind::Act,
            },
            what: asked.what.clone(),
            answers: None,
            args: asked.args.clone(),
        },
        when: None,
        drawn: asked.drawn.clone().map(Drawn::Move),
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

/// What [`follow`] listens to, from before the act is asked.
fn listening(bus: &Bus) -> std::io::Result<(Subscriber, Held)> {
    let progress = bus.subscribe(ActProgress::TOPIC, WATCHER)?;
    Ok((progress, Held::new(bus.subscribe(ActNow::TOPIC, WATCHER)?)))
}

/// Tells how the act `id` goes, as a gesture is told: it begins with its first move that does, and is
/// over once the act is done; one stopped before, or of which nothing moved, was dropped, for that
/// reason. So was one that `pai-act` has no longer and never said the end of, as when it went away.
/// Nothing more is told once it is `over`.
fn follow(
    mut progress: Subscriber,
    mut held: Held,
    id: &str,
    over: &AtomicBool,
    mut tell: impl FnMut(&str, Option<String>),
) {
    let (mut began, mut there) = (false, true);
    while !over.load(Ordering::Acquire) {
        // Its end may be said just after `act/now` has let it go: one more look then.
        there = there && held.still(id, Duration::ZERO);
        let mut wait = LOOK;
        while let Ok(Some(message)) = progress.recv(wait) {
            wait = Duration::ZERO;
            let Ok(act) = serde_json::from_slice::<ActProgress>(&message.payload) else {
                continue;
            };
            let moves = act.kind == ActSort::Move && act.status == ActStatus::Started;
            if !began && moves && act.cause.as_deref() == Some(id) {
                began = true;
                tell("began", None);
            }
            if act.id != id {
                continue;
            }
            match act.status {
                ActStatus::Waits | ActStatus::Started => {}
                ActStatus::Done if began => return tell("over", None),
                ActStatus::Done | ActStatus::Failed | ActStatus::Stopped => {
                    let missed = act.undone.first().map(|step| step.why.clone());
                    return tell("dropped", act.why.or(missed));
                }
            }
        }
        if !there {
            return tell("dropped", Some(GONE.to_owned()));
        }
    }
}

/// Ends [`follow`] and [`untold`] as it is let go: with the gesture's or move's end, and with a bridge
/// that stops in the middle, whose threads are waited for.
struct Over(Arc<AtomicBool>);

impl Drop for Over {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Why the move `id` ended without a word of it on `body/gesture`: `pai-act` told its end, as the
/// body never had it, or nobody knows it, as the body went away with it. `None` where the body told
/// its end, and once it is `over`.
fn untold(mut progress: Subscriber, id: &str, over: &AtomicBool) -> Option<String> {
    while !over.load(Ordering::Acquire) {
        let Some(message) = progress.recv(LOOK).ok()? else {
            continue;
        };
        let Ok(act) = serde_json::from_slice::<ActProgress>(&message.payload) else {
            continue;
        };
        if act.id != id || matches!(act.status, ActStatus::Waits | ActStatus::Started) {
            continue;
        }
        let why = act.why?;
        let bodys = message.header.source != ActRequest::READER;
        return (!bodys || why == act_ends::NOT_KNOWN).then_some(why);
    }
    None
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
        let bodys = asked.playing.bodys.as_deref();
        *playing = Some(Playing {
            others: bodys.is_some_and(|name| has_the_head(&shared.config.bus, name)),
            ..asked.playing.clone()
        });
    }
    let own = asked.playing.bodys.is_some();
    let (progress, held) = match listening(&shared.config.bus) {
        Ok(listening) => listening,
        Err(why) => {
            *shared.gestures.playing() = None;
            return Err(format!("act/progress, act/now: {why}"));
        }
    };
    let request = act(&asked);
    let id = request.id.clone();
    let root = shared.config.bus.root().to_path_buf();
    let done =
        tokio::task::spawn_blocking(move || act_ask::request(&root, SOURCE, &request, WITHIN))
            .await;
    match done {
        // Given, or it may have been: its end frees the place.
        Ok(Ok(()) | Err(NotDone::Unknown)) => {
            let (shared, program) = (shared.clone(), asked.playing.program);
            let over = Over(Arc::default());
            let done = Arc::clone(&over.0);
            if !own {
                let follows = tokio::task::spawn_blocking(move || {
                    follow(progress, held, &id, &done, |state, why| {
                        feed.say(match state {
                            // Busy is dropped with no word of why, as below.
                            "dropped" => dropped(&program, why.filter(|why| why != "busy")),
                            _ => json!({"name": program, "state": state})
                                .to_string()
                                .into_bytes(),
                        });
                    });
                    *shared.gestures.playing() = None;
                });
                tokio::spawn(async move {
                    let _over = over;
                    let _ = follows.await;
                });
                return sent;
            }
            tokio::spawn(async move {
                // The feed is held until its end, so that it is renamed and heard.
                let untold = tokio::task::spawn_blocking(move || untold(progress, &id, &done));
                let body = ended(heard, &program);
                tokio::pin!(body);
                tokio::select! {
                    biased;
                    () = &mut body => {}
                    end = untold => match end {
                        // Free before it is told: the program may ask its next at once.
                        Ok(Some(why)) => {
                            *shared.gestures.playing() = None;
                            return feed.say(dropped(&program, Some(why).filter(|why| why != "busy")));
                        }
                        // The body's own word is on its way.
                        _ => body.await,
                    },
                }
                drop(over);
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
    use std::time::Instant;

    fn asks(request: Value) -> Option<Asked> {
        asked(request.as_object().unwrap())
    }

    #[test]
    fn a_gesture_is_asked_as_the_librarys_act_and_a_computers() {
        let nod = asks(json!({"gesture": "nod", "source": "skill:a"})).unwrap();
        assert_eq!(
            json!(nod.args),
            json!({"source": "skill:a", "priority": "conversation", "moves_alone": true})
        );
        let request = act(&nod);
        assert_eq!(request.check(), Ok(()));
        assert_eq!(request.action.kind, ActionKind::Act);
        assert_eq!((request.from, request.asked_by), (ActFrom::Computer, None));
        let dance = asks(json!({"gesture": "dance_jazz", "priority": "skill"})).unwrap();
        assert_eq!(dance.what, "music_jazz");
        assert_eq!(dance.args["priority"], "skill");
        let lamps = asks(json!({"gesture": "nod", "source": "agent:7"})).unwrap();
        assert_eq!(lamps.args["source"], "kit:agent:7");
        // A move of the body's own of that name is somebody else's.
        let book = Book::default();
        *book.playing() = Some(dance.playing);
        let word = br#"{"name":"music_jazz","state":"over"}"#;
        let mut other = word.to_vec();
        book.told(&mut other);
        assert_eq!(other, word);
    }

    /// The contract: `body/gesture` says began and over once each under the program's name, however
    /// many moves the act has; one that never moved is dropped, with why.
    #[test]
    fn an_act_is_told_as_one_gesture() {
        let root = std::path::PathBuf::from(format!("/tmp/follow-{}", std::process::id()));
        let bus = Bus::new(root.clone()).unwrap();
        let of = |id: &str, cause: &str, kind: &str, status: &str| {
            json!({"id": id, "cause": cause, "kind": kind, "status": status, "what": "act.nod",
                "at_us": 1, "took_ms": 1})
        };
        let ends = |status: &str, more: Value| {
            // A program's ask has no cause.
            let mut end = json!({"id": "g1", "kind": "move", "status": status, "what": "act.nod",
                "at_us": 1, "took_ms": 1});
            let more = more.as_object().unwrap().clone();
            end.as_object_mut().unwrap().extend(more);
            end
        };
        let piece = |id: &str, status: &str| of(id, "g1", "move", status);
        let told = |words: Vec<Value>| {
            let (progress, held) = listening(&bus).unwrap();
            let mut says = bus
                .publisher_declared(ActProgress::TOPIC, &ActProgress::declaration(), "act")
                .unwrap();
            for word in words {
                serde_json::from_value::<ActProgress>(word.clone()).unwrap();
                says.publish_json(pai_ipc::monotonic_us(), &word).unwrap();
            }
            let mut told = Vec::new();
            follow(
                progress,
                held,
                "g1",
                &AtomicBool::default(),
                |state, why| told.push((state.to_owned(), why)),
            );
            told
        };
        let word = |state: &str| (state.to_owned(), None);
        let two = vec![
            of("o1", "o1", "move", "started"),
            of("act-1-0", "g1", "light", "started"),
            piece("act-1-1", "started"),
            piece("act-1-1", "done"),
            of("o1", "o1", "move", "done"),
            piece("act-1-2", "started"),
            piece("act-1-2", "done"),
            ends("done", json!({})),
        ];
        assert_eq!(told(two), [word("began"), word("over")]);
        // Stopped in the middle it is dropped, and refused before it moved.
        let cut = json!({"why": "stopped"});
        let stopped = vec![piece("act-1-0", "started"), ends("stopped", cut)];
        let dropped = ("dropped".to_owned(), Some("stopped".to_owned()));
        assert_eq!(told(stopped), [word("began"), dropped]);
        let held = json!({"why": "held", "began": false});
        let refused = vec![ends("started", json!({})), ends("stopped", held)];
        assert_eq!(told(refused), [("dropped".into(), Some("held".into()))]);

        // `pai-act` gone in the middle, or begun anew without it: no end comes, and it was dropped.
        let gone = || ("dropped".to_owned(), Some(GONE.to_owned()));
        assert_eq!(
            told(vec![piece("act-1-0", "started")]),
            [word("began"), gone()]
        );
        let mut now = bus
            .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
            .unwrap();
        let (progress, held) = listening(&bus).unwrap();
        for has in [
            json!({"id": "g1", "from": "computer", "what": "nod", "since_us": 1}),
            Value::Null,
        ] {
            let queue = |now: Value| json!({"now": now, "waiting": []});
            let word = json!({"head": queue(has.clone()), "voice": queue(Value::Null),
                "skills": queue(Value::Null), "posture": null});
            serde_json::from_value::<ActNow>(word.clone()).unwrap();
            now.publish_json(pai_ipc::monotonic_us(), &word).unwrap();
        }
        let (mut words, since) = (Vec::new(), Instant::now());
        follow(
            progress,
            held,
            "g1",
            &AtomicBool::default(),
            |state, why| words.push((state.to_owned(), why)),
        );
        assert_eq!(words, [gone()]);
        assert!(
            since.elapsed() < ActNow::LASTS,
            "by the word, not by the silence"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_program_that_names_itself_hears_its_own_drop_and_nobody_elses() {
        let book = Book::default();
        let told = |book: &Book, word: Value| {
            let mut payload = word.to_string().into_bytes();
            book.told(&mut payload);
            serde_json::from_slice::<Value>(&payload).unwrap()
        };
        let drop = json!({"name": "mine", "state": "dropped", "source": "pai-act",
            "why": "dropped: held by a hand"});
        let plays = |request: Value, others| {
            let asked = asks(request).unwrap();
            *book.playing() = Some(Playing {
                others,
                ..asked.playing
            });
        };
        let own =
            json!({"name": "mine", "step_ms": 600, "frames": [[0, 0, 0, 0, 0], [10, 0, 0, 0, 0]]});
        let named = json!({"move": own, "source": "skill:hello"});

        plays(named.clone(), false);
        // A paired computer's move of the name keeps its own.
        let paired = json!({"name": "mine", "state": "dropped", "source": "control:c"});
        assert_eq!(told(&book, paired)["source"], "control:c");
        let heard = told(&book, drop.clone());
        assert_eq!(heard["name"], "mine");
        assert_eq!(heard["source"], "skill:hello");
        // Its end is told: the next word of the name is another's.
        assert_eq!(told(&book, drop.clone())["source"], "pai-act");

        // The lamp's own of the name had the head: it goes first, and then the program's.
        plays(named, true);
        assert_eq!(told(&book, drop.clone())["source"], "pai-act");
        let began = json!({"name": "mine", "state": "began"});
        assert_eq!(
            told(&book, began),
            json!({"name": "mine", "state": "began"})
        );
        assert_eq!(told(&book, drop.clone())["source"], "skill:hello");

        // One that named nobody gets the body's word as it is.
        plays(json!({"move": own}), false);
        assert_eq!(told(&book, drop)["source"], "pai-act");
    }

    #[test]
    fn every_gesture_it_asks_has_its_act() {
        let acts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../os/acts/acts");
        for name in SAME.iter().chain(RENAMED.iter().map(|(_, act)| act)) {
            assert!(acts.join(format!("{name}.py")).is_file(), "{name}");
        }
    }

    #[test]
    fn a_move_of_its_own_is_asked_drawn_and_everything_else_goes_to_the_body() {
        let frames = json!([[0, 0, 0, 0, 0], [10, 0, 0, 0, 0]]);
        let own = json!({"name": "mine", "step_ms": 600, "frames": frames});
        let asked = asks(json!({"move": own})).unwrap();
        assert_eq!(act(&asked).check(), Ok(()));
        assert!(asked.drawn.is_some() && !asked.args.contains_key(ActRequest::MOVES_ALONE));
        for straight in [
            json!({"mood": "listening", "level": 100}),
            json!({"gesture": "thinking"}),
            json!({"gesture": "bob"}),
            json!({"gesture": "idle"}),
            json!({"gesture": "nod", "replace": true}),
            json!({"move": {"name": "look_up", "step_ms": 600, "frames": frames}}),
            json!({"move": {"name": "mine", "step_ms": 600, "frames": []}}),
        ] {
            assert!(asks(straight.clone()).is_none(), "{straight}");
        }
    }
}
