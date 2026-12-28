use super::*;
use pai_bus::{caller::Caller, service::Client};
use serde_json::{Value, json};
use std::{
    os::unix::fs::MetadataExt,
    sync::mpsc,
    time::{Duration, Instant},
};

fn light(colour: &str, level: u8) -> Light {
    Light::new(true, colour, level).unwrap()
}

/// `light/call` with its asker named as `pai-act`, and the ring's own word.
struct Rig {
    calls: Calls,
    ring: Publisher,
    ends: pai_ipc::act_ends::Ends,
    bus: Bus,
    /// The light over theirs, as the looks are told it.
    over: Option<Light>,
    /// Whether somebody is there, as the looks are told it.
    someone: Option<bool>,
    seen_empty: bool,
    _root: tempfile::TempDir,
}

impl Rig {
    fn new() -> Self {
        Self::after(None)
    }

    /// The part started after the ring had said `shown`, if it had.
    fn after(shown: Option<Light>) -> Self {
        let root = tempfile::Builder::new()
            .prefix("lc-")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let act = Caller {
            pid: std::process::id(),
            uid: std::fs::metadata(root.path()).unwrap().uid(),
            unit: Some("pai-act.service".into()),
        };
        let allowed = [Writer::same_user()];
        let server =
            Server::bind_private_for_test(&bus, SERVICE, TYPE, SOURCE, &allowed, act).unwrap();
        let mut ring = bus
            .publisher_declared(STATE, &Light::declaration(), "voice")
            .unwrap();
        if let Some(shown) = shown {
            ring.publish_json(1, &shown).unwrap();
        }
        let calls = Calls::with(&bus, None, server).unwrap();
        let ends = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        Self {
            calls,
            ring,
            ends,
            bus,
            over: None,
            someone: Some(true),
            seen_empty: false,
            _root: root,
        }
    }

    /// Ask for the light `to` on a thread of its own; its answer comes on the channel.
    fn ask(&self, id: &str, to: &str) -> mpsc::Receiver<Value> {
        self.call(id, jobs::LIGHT, json!({ "to": to }))
    }

    fn call(&self, id: &str, name: &str, args: Value) -> mpsc::Receiver<Value> {
        self.call_as("pai-act", id, name, args)
    }

    /// [`Self::call`], for the asker `source` that `pai-act` names.
    fn call_as(&self, source: &str, id: &str, name: &str, args: Value) -> mpsc::Receiver<Value> {
        let body = json!({"op": "call", "name": name, "args": args, "id": id, "cause": "line-1",
            "claim": {"source": source, "priority": "conversation"}, "said_us": 7});
        self.send(id, body)
    }

    fn send(&self, id: &str, body: Value) -> mpsc::Receiver<Value> {
        let (told, answer) = mpsc::channel();
        let mut client = Client::new_private(&self.bus, SERVICE, TYPE, "act").unwrap();
        let id = id.to_owned();
        std::thread::spawn(move || {
            let _ = told.send(client.call(&id, &body, Duration::from_secs(5)).unwrap());
        });
        answer
    }

    /// Look until `done` says so, each look at the time it is made.
    fn until<T>(&mut self, mut done: impl FnMut(&mut Self, bool) -> Option<T>) -> T {
        let started = Instant::now();
        loop {
            let above = Above {
                light: self.over.clone(),
                someone: self.someone,
                seen_empty: self.seen_empty,
                ..Above::default()
            };
            let asked = self.calls.look(pai_bus::monotonic_us(), above);
            if let Some(done) = done(self, asked) {
                return done;
            }
            assert!(started.elapsed() < Duration::from_secs(5), "never came");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn wanted(&self) -> Light {
        self.bus
            .latest(Light::TOPICS[0])
            .unwrap()
            .unwrap()
            .parse()
            .unwrap()
    }

    fn end(&mut self) -> RobotOutcome {
        let message = self.ends.recv(Duration::from_secs(2)).unwrap().unwrap();
        message.parse().unwrap()
    }
}

/// "Done." is said only once the ring shows the light, and no look waits for it.
#[test]
fn done_is_answered_once_the_ring_shows_it_and_the_loop_never_waits() {
    let mut rig = Rig::new();
    rig.ring.publish_json(1, &light("warm", 2)).unwrap();
    let answer = rig.ask("ask-1", "blue");
    rig.until(|_, asked| asked.then_some(()));
    assert_eq!(rig.wanted(), light("blue", 2));
    let started = Instant::now();
    assert!(!rig.calls.look(pai_bus::monotonic_us(), Above::default()));
    assert!(started.elapsed() < Duration::from_millis(100));
    assert!(answer.try_recv().is_err(), "nothing shows it yet");
    // Another light the ring says first is not the one asked for.
    rig.ring.publish_json(2, &light("warm", 2)).unwrap();
    assert!(!rig.calls.look(pai_bus::monotonic_us(), Above::default()));
    assert!(answer.try_recv().is_err());

    rig.ring.publish_json(3, &light("blue", 2)).unwrap();
    let told = rig.until(|_, _| answer.try_recv().ok());
    assert_eq!(told["ok"], true);
    assert_eq!(told["result"]["result"], "My light is blue now.");
    assert_eq!(told["result"]["say"], "Done.");
    assert_eq!(told["result"]["light"], json!(light("blue", 2)));
    let end = rig.end();
    // What it was and is stands on the end, and in the reply alike.
    let [change] = &end.changes[..] else {
        panic!("{:?}", end.changes)
    };
    assert_eq!(
        json!(change),
        json!({"thing": "your light", "was": "warm at level 2 of 5", "now": "blue at level 2 of 5"})
    );
    assert_eq!(Change::of_reply(&told["result"]), end.changes);
    assert_eq!(
        (
            end.ask.as_str(),
            end.cause.as_deref(),
            end.who,
            end.what.as_str(),
            end.outcome
        ),
        (
            "ask-1",
            Some("line-1"),
            Actor::Light,
            "light.blue",
            Went::Did
        )
    );
    assert_eq!(end.effect, Some(pai_msgs::Effect::Changed));
}

/// "Brighter" at its brightest with another light over it: that one goes, so they see a change, and the end says
/// which. Asked once more, nothing changes, and it says that, also while the ring draws the lamp's own sign that it was
/// called, which is over with the line.
#[test]
fn a_light_shown_over_theirs_is_what_it_was() {
    let mut rig = Rig::new();
    let mine = light("pink", 5);
    rig.ring.publish_json(1, &mine).unwrap();
    let mut drawn = rig
        .bus
        .publisher_declared(DRAWN, &Light::declaration(), "voice")
        .unwrap();
    let blue = light("blue", 2);
    for (id, draws, over, was, effect) in [
        (
            "ask-1",
            blue.clone(),
            Some(blue.clone()),
            "pink at level 5 of 5, with another light shown over it",
            Effect::Changed,
        ),
        (
            "ask-2",
            mine.clone(),
            None,
            "pink at level 5 of 5",
            Effect::Already,
        ),
        (
            "ask-3",
            light("white", 5),
            None,
            "pink at level 5 of 5",
            Effect::Already,
        ),
    ] {
        drawn.publish_json(1, &draws).unwrap();
        rig.over = over;
        let answer = rig.ask(id, "brighter");
        if draws != mine {
            rig.until(|_, asked| asked.then_some(()));
            assert_eq!(rig.wanted(), mine);
        }
        rig.ring.publish_json(2, &mine).unwrap();
        let told = rig.until(|_, _| answer.try_recv().ok());
        let end = rig.end();
        assert_eq!(end.effect, Some(effect), "{id}");
        assert_eq!(
            end.changes,
            [Change::of(YOURS, was, "pink at level 5 of 5")]
        );
        assert_eq!(told["result"]["already"] == true, effect == Effect::Already);
    }
}

/// The ring's word is enough by itself. The bus stores a value a moment after it
/// has sent it, so the look the word wakes finds the light before it stored:
/// the answer doesn't wait for the next look, and the next step goes on from
/// the new light.
#[test]
fn the_rings_word_is_taken_before_the_bus_has_stored_it() {
    let mut rig = Rig::new();
    rig.ring.publish_json(1, &light("pink", 2)).unwrap();
    let first = rig.ask("ask-1", "brighter");
    rig.until(|_, asked| asked.then_some(()));
    let stored = rig.bus.root().join(STATE).join("latest");
    let before = std::fs::read(&stored).unwrap();
    rig.ring.publish_json(2, &light("pink", 3)).unwrap();
    std::fs::write(&stored, before).unwrap();
    let kept: Light = rig.bus.latest(STATE).unwrap().unwrap().parse().unwrap();
    assert_eq!(kept, light("pink", 2), "stored as before the word");

    rig.calls.look(pai_bus::monotonic_us(), Above::default());
    let told = first.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(
        told["result"]["result"],
        "My light is a step brighter, at level 3 of 5."
    );
    let _second = rig.ask("ask-2", "brighter");
    rig.until(|_, asked| asked.then_some(()));
    assert_eq!(rig.wanted(), light("pink", 4));
}

/// A part that starts after the ring spoke knows its light at the first look: a
/// step asked at once goes on from it.
#[test]
fn the_light_said_before_the_start_is_known_at_the_first_look() {
    let mut rig = Rig::after(Some(light("pink", 2)));
    let _answer = rig.ask("ask-1", "brighter");
    rig.until(|_, asked| asked.then_some(()));
    assert_eq!(rig.wanted(), light("pink", 3));
}

/// Two steps asked at once are two steps: the second is worked out from the
/// light the first left.
#[test]
fn a_second_ask_waits_for_the_first_and_goes_on_from_it() {
    let mut rig = Rig::new();
    rig.ring.publish_json(1, &light("pink", 2)).unwrap();
    let first = rig.ask("ask-1", "brighter");
    rig.until(|_, asked| asked.then_some(()));
    let second = rig.ask("ask-2", "brighter");
    std::thread::sleep(Duration::from_millis(20));
    assert!(!rig.calls.look(pai_bus::monotonic_us(), Above::default()));
    assert_eq!(rig.wanted(), light("pink", 3));
    rig.ring.publish_json(2, &light("pink", 3)).unwrap();
    rig.until(|rig, asked| {
        if asked {
            let wanted = rig.wanted();
            rig.ring.publish_json(3, &wanted).unwrap();
        }
        (rig.wanted() == light("pink", 4)).then_some(())
    });
    assert_eq!(
        first.recv_timeout(Duration::from_secs(2)).unwrap()["ok"],
        true
    );
    let told = rig.until(|_, _| second.try_recv().ok());
    assert_eq!(
        told["result"]["result"],
        "My light is a step brighter, at level 4 of 5."
    );
}

/// A ring that takes an ask and never shows it is said so, once its time is up.
#[test]
fn a_light_never_shown_is_told_as_not_confirmed() {
    let mut rig = Rig::new();
    rig.ring.publish_json(1, &light("warm", 2)).unwrap();
    let answer = rig.ask("ask-1", "off");
    rig.until(|_, asked| asked.then_some(()));
    let now_us = pai_bus::monotonic_us();
    assert!(rig.calls.rest(now_us) <= CONFIRM_WAIT);
    rig.calls
        .look(now_us + CONFIRM_WAIT.as_micros() as u64, Above::default());
    let told = answer.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(told, json!({"ok": false, "error": jobs::UNCONFIRMED}));
    assert_eq!(rig.end().outcome, Went::Failed);
}

/// Nothing to change is answered at once; a name that is not the light's is no
/// act of its own.
#[test]
fn what_changes_nothing_is_answered_at_once_and_another_name_is_dropped() {
    let mut rig = Rig::new();
    rig.ring.publish_json(1, &light("warm", 2)).unwrap();
    let answer = rig.ask("ask-1", "on");
    let told = rig.until(|_, _| answer.try_recv().ok());
    assert_eq!(told["result"]["say"], "It already is.");
    assert_eq!(rig.end().effect, Some(pai_msgs::Effect::Already));
    let answer = rig.call("ask-2", "volume_up", json!({}));
    let told = rig.until(|_, _| answer.try_recv().ok());
    assert_eq!(told["ok"], false);
    let end = rig.end();
    assert_eq!((end.what.as_str(), end.outcome), ("light", Went::Dropped));
    assert!(
        rig.bus.latest(Light::TOPICS[0]).unwrap().is_none(),
        "nothing was asked"
    );
}

/// The app sets its light whole, and nobody else does.
#[test]
fn a_whole_light_is_the_apps_alone() {
    let mut rig = Rig::new();
    rig.ring.publish_json(1, &light("warm", 2)).unwrap();
    let whole = json!({"light": light("pink", 4)});
    let answer = rig.call("ask-1", jobs::LIGHT, whole.clone());
    let told = rig.until(|_, _| answer.try_recv().ok());
    assert_eq!(told, json!({"ok": false, "error": jobs::NO_SUCH}));
    let answer = rig.call_as(PREVIEW, "ask-2", jobs::LIGHT, whole);
    rig.until(|_, asked| asked.then_some(()));
    assert_eq!(rig.wanted(), light("pink", 4));
    rig.ring.publish_json(2, &light("pink", 4)).unwrap();
    let told = rig.until(|_, _| answer.try_recv().ok());
    assert_eq!(told["ok"], true);
}

/// A light for a while is answered as it begins, is no change of the person's own light, and its
/// end is not told here.
#[test]
fn a_light_for_a_while_is_answered_at_once_and_handed_on() {
    let mut rig = Rig::new();
    rig.ring.publish_json(1, &light("warm", 2)).unwrap();
    let args = json!({"to": "blue", "seconds": 10, "pattern": "breathe"});
    let answer = rig.call("ask-1", jobs::LIGHT, args);
    let told = rig.until(|_, _| answer.try_recv().ok());
    assert_eq!(told["ok"], true);
    assert_eq!(told["result"]["light"], json!(light("warm", 2)));
    let lit = rig.calls.for_a_while().unwrap();
    assert_eq!((lit.id.as_str(), lit.seconds), ("ask-1", Some(10)));
    assert_eq!(
        lit.source,
        LightRequest::THEIRS,
        "a person's, whom no idea of the lamp's own outdoes"
    );
    assert_eq!(lit.light, light("blue", 2));
    assert!(lit.pattern.is_some());
    assert_eq!(
        (lit.priority, lit.said_us),
        (Priority::Conversation, Some(7))
    );
    assert_eq!(lit.until, None);
    (rig.someone, rig.seen_empty) = (Some(false), true);
    let args = json!({"to": "off", "seconds": 10, "until": "someone"});
    let answer = rig.call("ask-2", jobs::LIGHT, args);
    rig.until(|_, _| answer.try_recv().ok());
    let until = rig.calls.for_a_while().unwrap().until;
    assert_eq!(until, Some(jobs::Until::Someone));
    // By who is there alone, with no time beside it.
    let answer = rig.call(
        "ask-3",
        jobs::LIGHT,
        json!({"to": "off", "until": "someone"}),
    );
    let told = rig.until(|_, _| answer.try_recv().ok());
    assert_eq!(told["ok"], true);
    let lit = rig.calls.for_a_while().unwrap();
    assert_eq!((lit.seconds, lit.until), (None, Some(jobs::Until::Someone)));
    // The lamp's own thought asks for the same, and a minute of light, each by its own name: the one doesn't take the other's place.
    for (id, args, source) in [
        (
            "own-1",
            json!({"to": "off", "until": "someone"}),
            LightRequest::AWAY,
        ),
        (
            "own-2",
            json!({"to": "blue", "seconds": 60}),
            LightRequest::OWN,
        ),
    ] {
        let answer = rig.send(
            id,
            json!({"op": "call", "name": jobs::LIGHT, "args": args, "id": id,
                "claim": {"source": ACT, "priority": "conversation"}}),
        );
        assert_eq!(rig.until(|_, _| answer.try_recv().ok())["ok"], true);
        assert_eq!(rig.calls.for_a_while().unwrap().source, source);
    }

    rig.someone = Some(true);
    // A steady light with neither a deadline nor a person's spoken request.
    let answer = rig.send(
        "ask-4",
        json!({"op": "call", "name": jobs::LIGHT, "args": {"to": "1", "until": "nobody"},
            "id": "ask-4", "claim": {"source": "skill:evening", "priority": "conversation"}}),
    );
    let told = rig.until(|_, _| answer.try_recv().ok());
    assert_eq!(told["ok"], true, "{told}");
    let lit = rig.calls.for_a_while().unwrap();
    assert_eq!(lit.source, "skill:evening");
    assert_eq!(lit.said_us, None);
    assert_eq!((lit.seconds, lit.until), (None, Some(jobs::Until::Nobody)));
    assert_eq!(rig.calls.for_a_while(), None);
    assert!(rig.bus.latest(Light::TOPICS[0]).unwrap().is_none());
    assert!(rig.ends.recv(Duration::from_millis(50)).unwrap().is_none());

    rig.seen_empty = false;
    // For no one, it is refused, and nothing is held: out while somebody may be there, one who sleeps with their face down too, or
    // for whoever is there with nobody.
    for (until, someone) in [
        ("someone", Some(true)),
        ("someone", None),
        ("someone", Some(false)),
        ("nobody", Some(false)),
    ] {
        rig.someone = someone;
        let id = format!("ask-{until}-{someone:?}")
            .to_lowercase()
            .replace(['(', ')'], "-");
        let answer = rig.call(&id, jobs::LIGHT, json!({"to": "off", "until": until}));
        let told = rig.until(|_, _| answer.try_recv().ok());
        assert_eq!(told["ok"], false, "{until} with {someone:?}: {told}");
        assert_eq!(rig.calls.for_a_while(), None);
        let end = rig.until(|rig, _| rig.ends.recv(Duration::ZERO).unwrap());
        let end: pai_msgs::RobotOutcome = end.parse().unwrap();
        assert_eq!(
            end.outcome,
            pai_msgs::Went::Failed,
            "its asker is told that it wasn't done"
        );
    }
    // The eyes have seen the place empty.
    rig.seen_empty = true;
    let answer = rig.call(
        "ask-empty",
        jobs::LIGHT,
        json!({"to": "off", "until": "someone"}),
    );
    assert_eq!(rig.until(|_, _| answer.try_recv().ok())["ok"], true);
    let lit = rig.calls.for_a_while().unwrap();
    assert_eq!(
        (lit.light.on, lit.until),
        (false, Some(jobs::Until::Someone))
    );
    // Dark without it, it is on again for whoever comes: that the eyes see the place empty isn't asked for then, and with it out they
    // may see nothing.
    rig.seen_empty = false;
    let answer = rig.call(
        "ask-lit",
        jobs::LIGHT,
        json!({"to": "on", "until": "someone"}),
    );
    assert_eq!(rig.until(|_, _| answer.try_recv().ok())["ok"], true);
    assert!(rig.calls.for_a_while().unwrap().light.on);
}

/// "Brighter" at the brightest: by day there is no more. While the night holds the light down there is, and they are told so.
/// Only a person's word counts, and only one for the most there is.
#[test]
fn brighter_than_the_brightest_ends_the_nights_limit() {
    let night = |rig: &Rig| {
        let caps = OutputCaps::declaration();
        let mut caps = (rig.bus)
            .publisher_declared(OutputCaps::TOPIC, &caps, OutputCaps::SOURCE)
            .unwrap();
        let now_ms = wall_ms();
        let snapshot = json!({"stamp": {"clock_id": "b", "at_us": 1, "sequence": 1}, "session_id": "s", "revision": 1,
            "entries": [{"source": "skill-bedtime-morning", "token": "window-1", "issued_unix_ms": now_ms - 1_000,
                "valid_until_unix_ms": now_ms + 3_600_000, "light_channel_max": 12, "volume_raw_max": 35}]});
        caps.publish_json(1, &snapshot).unwrap();
    };
    for (level, to, held, more, told) in [
        (5, "brighter", true, true, jobs::NO_LIMIT_NOW),
        (5, "5", true, true, jobs::NO_LIMIT_NOW),
        (
            5,
            "brighter",
            false,
            true,
            "My light is already at its brightest.",
        ),
        // "As bright as you can": one word is enough.
        (3, "5", true, true, jobs::NO_LIMIT_NOW),
        (3, "5", false, true, "at level 5 of 5"),
        (5, "dimmer", true, false, "at level 4 of 5"),
        (4, "brighter", true, false, "at level 5 of 5"),
    ] {
        let mut rig = Rig::new();
        rig.ring.publish_json(1, &light("warm", level)).unwrap();
        if held {
            night(&rig);
        }
        let answer = rig.ask("ask-1", to);
        let said = rig.until(|rig, asked| {
            if asked {
                let wanted = rig.wanted();
                rig.ring.publish_json(2, &wanted).unwrap();
            }
            answer.try_recv().ok()
        });
        assert_eq!(said["ok"], true, "{said}");
        assert!(said.to_string().contains(told), "{level} {to}: {said}");
        assert_eq!(rig.calls.more_at_ms.is_some(), more, "{level} {to}");
    }
    // The lamp's own idea is no word of theirs.
    let mut rig = Rig::new();
    rig.ring.publish_json(1, &light("warm", 5)).unwrap();
    let body = json!({"op": "call", "name": jobs::LIGHT, "args": {"to": "brighter"}, "id": "own-1",
        "claim": {"source": "pai-act", "priority": "idle"}});
    let answer = rig.send("own-1", body);
    rig.until(|_, _| answer.try_recv().ok());
    assert_eq!(rig.calls.more_at_ms, None);
}

/// Dimmed for the evening over their own, brighter light: a step, a level or a colour goes from the light they see,
/// so "a bit dimmer" never makes it brighter. On is their own light again.
#[test]
fn a_step_goes_from_the_light_they_live_by() {
    for (to, wanted) in [
        ("dimmer", light("warm", 1)),
        ("brighter", light("warm", 3)),
        ("orange", light("orange", 2)),
        ("5", light("warm", 5)),
        ("on", light("white", 4)),
    ] {
        let mut rig = Rig::new();
        rig.ring.publish_json(1, &light("white", 4)).unwrap();
        let _answer = rig.ask("ask-1", to);
        let evening = Above {
            lives_by: Some(light("warm", 2)),
            light: Some(light("warm", 2)),
            someone: None,
            seen_empty: false,
        };
        let started = Instant::now();
        while !rig.calls.look(pai_bus::monotonic_us(), evening.clone()) {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "never asked: {to}"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(rig.wanted(), wanted, "{to}");
    }
}

/// A pattern asked for while the light is off or at its lowest is shown as asked, in a light it is
/// seen in, and told so: an agent was refused it twelve times over.
#[test]
fn a_pattern_is_shown_whatever_the_light_was() {
    let mut rig = Rig::new();
    let dark = Light {
        on: false,
        ..light("warm", 1)
    };
    for (n, was) in [light("warm", 1), dark].iter().enumerate() {
        rig.ring.publish_json(n as u64 + 1, was).unwrap();
        let args = json!({"to": "red", "seconds": 5, "pattern": "pulse"});
        let answer = rig.call(&format!("ask-{n}"), jobs::LIGHT, args);
        let told = rig.until(|_, _| answer.try_recv().ok());
        assert_eq!(told["ok"], true, "{was:?}: {told}");
        let lit = rig.calls.for_a_while().unwrap();
        assert_eq!(lit.light, light("red", 2));
        assert!(lit.pattern.is_some());
    }
}

/// Taking a light for a while back is answered by whether there was one, and asks for no light.
#[test]
fn a_light_taken_back_is_answered_by_whether_there_was_one() {
    let mut rig = Rig::new();
    for (id, of, was) in [
        ("back-1", Some("ask-1"), true),
        ("back-2", Some("ask-1"), false),
        ("back-3", None, false),
    ] {
        let claim = json!({"source": "agent:7", "priority": "idle"});
        let body = json!({"op": "withdraw", "id": id, "of": of, "claim": claim});
        let answer = rig.send(id, body);
        let mut asked = Vec::new();
        let told = rig.until(|rig, _| {
            rig.calls.taken_back(|source, of| {
                asked.push((source.to_owned(), of.map(str::to_owned)));
                was
            });
            answer.try_recv().ok()
        });
        assert_eq!(asked, [("agent:7".to_owned(), of.map(str::to_owned))]);
        let over = !was && of.is_some();
        assert_eq!(told["ok"], !over);
        assert_eq!(told["code"].as_str(), over.then_some("over"));
    }
    assert!(rig.bus.latest(Light::TOPICS[0]).unwrap().is_none());
    assert!(rig.ends.recv(Duration::from_millis(50)).unwrap().is_none());
}
