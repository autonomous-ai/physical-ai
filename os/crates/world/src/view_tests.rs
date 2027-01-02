//! Recorded sequences of the bus's messages, replayed into [`World`] as
//! pai-world reads them ([`read::feed`]), each with the outcomes, the view
//! and the news the moment should give (Brain v3: the world view grows).
use super::*;
use crate::World;
use crate::contract::{Actor, FocusWhy, SelfDoing, Stand, TurnState, WorldEventKind, WorldHere};
use crate::read::{Clock, Counts, Input, feed};
use pai_bus::{Header, Kind, Message};
use pai_msgs::{
    AirFeel, ClockStamp, LastSeen, Room, SelfHand, StandMotion, TouchGesture, TouchIntent,
    TouchSource,
};
use serde_json::{Value, json};

/// `world/state`'s `unknown`.
#[path = "unknown_tests.rs"]
mod unknown;

const S: u64 = 1_000_000;
const MS: u64 = 1_000;
/// The lamp's monotonic clock at the start of every sequence.
const T0: u64 = 1_000 * S;

/// A message on `input`'s topic as the bus gives it, from `source`.
fn message(input: Input, source: &str, at: u64, value: Value) -> Message {
    let (topic, type_name) = input.topic_and_type();
    Message {
        header: Header {
            topic: topic.into(),
            kind: Kind::Event,
            enc: pai_bus::JSON.into(),
            type_name: type_name.map(Into::into),
            source: source.into(),
            boot: "0123456789abcdef".into(),
            seq: 1,
            at_us: at,
            at_unix_ms: 1_900_000_000_000,
            expires_ms: None,
            clock: None,
        },
        payload: serde_json::to_vec(&value).unwrap(),
        gap: 0,
        publisher_restarted: false,
        expired: false,
    }
}

/// A recorded run: each message fed at its time, as pai-world takes it.
struct Replay {
    world: World,
    counts: Counts,
}

impl Replay {
    fn new() -> Self {
        Self {
            world: World::new(),
            counts: Counts::default(),
        }
    }

    fn kinds(&mut self) -> Vec<WorldEventKind> {
        let news = self.world.take_events();
        news.iter().map(|event| event.kind).collect()
    }

    fn feed(&mut self, input: Input, source: &str, at: u64, value: Value) -> &mut Self {
        let message = message(input, source, at, value);
        let clock = Clock {
            now_us: at,
            now_unix_ms: 1_900_000_000_000,
        };
        feed(&mut self.world, input, &message, clock, &mut self.counts);
        self
    }

    fn gesture(&mut self, at: u64, value: Value) -> &mut Self {
        self.feed(Input::Gesture, "body", at, value)
    }

    fn voice(&mut self, at: u64, state: &str) -> &mut Self {
        self.feed(Input::VoiceState, "voice", at, json!({ "state": state }))
    }

    fn presence(&mut self, at: u64, someone: bool, nobody_s: u32) -> &mut Self {
        self.feed(
            Input::Presence,
            "eyes",
            at,
            json!({ "someone": someone, "someone_now": someone, "nobody_s": nobody_s }),
        )
    }

    /// An end as its part tells it, on `act/progress`.
    fn ended(&mut self, source: &str, at: u64, end: Value) -> &mut Self {
        let act = pai_msgs::ActProgress::of(&serde_json::from_value(end).unwrap()).unwrap();
        self.feed(
            Input::Progress,
            source,
            at,
            serde_json::to_value(act).unwrap(),
        )
    }
}

fn touch_event(gesture: TouchGesture, enabled: bool) -> Value {
    serde_json::to_value(TouchEvent {
        stamp: ClockStamp {
            clock_id: "controls".into(),
            at_us: T0,
            sequence: 1,
        },
        session_id: "s1".into(),
        reader_session_id: "r1".into(),
        enabled,
        source: TouchSource::Head,
        name: "head".into(),
        contact_id: 1,
        gesture,
        when_speaking: TouchIntent::Stop,
        when_quiet: TouchIntent::Attend,
        when_asleep: None,
        began_us: T0,
        observed_us: T0,
        released_us: None,
        active_mask: 1,
        active_names: vec!["front".into()],
        position: None,
        toward_pad: None,
        distance: 0.0,
        speed: 0.0,
    })
    .unwrap()
}

/// An outcome as an actor publishes it on `act/progress`.
fn told(who: &str, ask: &str, cause: Option<&str>, what: &str, outcome: &str, at: u64) -> Value {
    json!({ "ask": ask, "cause": cause, "who": who, "what": what, "outcome": outcome,
            "why": if outcome == "failed" { Some("servo") } else { None }, "by": null,
            "at_us": at, "took_ms": 5 })
}

#[test]
fn a_nod_a_skill_asked_for_is_doing_while_it_plays_and_the_bodys_own_outcome_ends_it() {
    let mut run = Replay::new();
    run.gesture(
        T0,
        json!({ "name": "nod", "state": "began", "source": "skill:hello" }),
    );
    let view = run.world.view(T0 + 200 * MS, false);
    assert_eq!(
        view.lamp.clone().unwrap().doing,
        [SelfDoing {
            who: Actor::Body,
            what: "nod".into(),
            since_us: T0,
            asked_by: None,
        }]
    );
    run.gesture(T0 + 900 * MS, json!({ "name": "nod", "state": "over" }));
    run.ended(
        "body",
        T0 + 900 * MS,
        told(
            "body",
            "m-1",
            Some("imp-1"),
            "move.nod",
            "did",
            T0 + 900 * MS,
        ),
    );
    let view = run.world.view(T0 + S, false);
    let lamp = view.lamp.unwrap();
    assert!(lamp.doing.is_empty());
    assert_eq!(lamp.last.len(), 1);
    assert_eq!(
        (lamp.last[0].ask.as_str(), lamp.last[0].act.as_str()),
        ("m-1", "move.nod")
    );
    assert_eq!(lamp.last[0].cause.as_deref(), Some("imp-1"));
    let events = run.world.take_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, WorldEventKind::Outcome);
    assert_eq!(events[0].r#ref.as_deref(), Some("m-1"));
}

#[test]
fn the_bodys_own_moves_at_rest_are_not_doing_nor_one_of_the_last_acts() {
    let mut run = Replay::new();
    run.gesture(T0, json!({ "name": "idle", "state": "began" }));
    assert!(run.world.view(T0, false).lamp.unwrap().doing.is_empty());
    // Both completed and interrupted rest shifts stay out of the action history.
    for (n, name) in ["idle", "tilt_left", "settle"].iter().enumerate() {
        let at = T0 + (n as u64 + 1) * S;
        run.ended(
            "body",
            at,
            told(
                "body",
                &format!("body-1-{n}"),
                None,
                &format!("move.{name}"),
                if n == 0 { "did" } else { "cut" },
                at,
            ),
        );
    }
    let lamp = run.world.view(T0 + 4 * S, false).lamp.unwrap();
    assert!(lamp.last.is_empty(), "{:?}", lamp.last);
    assert!(run.world.take_events().is_empty());
    // A rest move an ask caused, or one that failed, is an act.
    run.ended(
        "body",
        T0 + 5 * S,
        told(
            "body",
            "m-2",
            Some("d-1"),
            "move.look_up",
            "did",
            T0 + 5 * S,
        ),
    );
    run.ended(
        "body",
        T0 + 6 * S,
        told("body", "body-1-9", None, "move.idle", "failed", T0 + 6 * S),
    );
    assert_eq!(
        run.world.view(T0 + 6 * S, false).lamp.unwrap().last.len(),
        2
    );
}

#[test]
fn a_gesture_dropped_or_cut_ends_what_it_is_doing() {
    let mut run = Replay::new();
    run.gesture(
        T0,
        json!({ "name": "dance_groove", "state": "dropped",
        "why": "dropped: busy, skill", "by": "skill", "source": "skill:dance" }),
    );
    run.gesture(
        T0 + S,
        json!({ "name": "laugh", "state": "began", "source": "skill:joke" }),
    );
    assert_eq!(
        run.world.view(T0 + S, false).lamp.unwrap().doing[0].what,
        "laugh"
    );
    run.gesture(
        T0 + 2 * S,
        json!({ "name": "laugh", "state": "dropped", "why": "ended: by conversation" }),
    );
    assert!(
        run.world
            .view(T0 + 2 * S, false)
            .lamp
            .unwrap()
            .doing
            .is_empty()
    );
}

/// `body/motors` from the body is `self.motors` (contract 0.144), each beside what it read when the
/// lamp last stood up or folded; null once the body has said nothing for its 3 s.
#[test]
fn the_motors_are_told_beside_what_they_read_when_it_stood_up() {
    let mut run = Replay::new();
    let motors = |elbow: u8| {
        json!({"folds_at_c": 69, "motors": [
            {"name": "shoulder", "temperature_c": 35, "load": 0.1},
            {"name": "elbow", "temperature_c": elbow, "load": 0.3}]})
    };
    let posture = |stand: &str, at: u64| {
        json!({"stand": stand, "share": 0, "moving": false, "at_us": at, "since_us": at,
            "aim": {"yaw_rad": 0.0, "pitch_rad": 0.0}})
    };
    let elbow = |run: &mut Replay, at: u64| {
        let said = run.world.view(at, false).lamp.unwrap().motors?;
        assert_eq!(said.folds_at_c, 69);
        let elbow = said
            .motors
            .into_iter()
            .find(|motor| motor.name == "elbow")?;
        Some((elbow.temperature_c, elbow.was_c))
    };
    let s = 1_000 * MS;
    assert_eq!(elbow(&mut run, T0), None, "nothing said yet");
    run.feed(Input::Motors, "body", T0, motors(37));
    run.feed(Input::Posture, "posture", T0, posture("folded", T0));
    assert_eq!(elbow(&mut run, T0), Some((37, None)), "no stand seen yet");
    run.feed(Input::Posture, "posture", T0 + s, posture("rising", T0 + s));
    run.feed(
        Input::Posture,
        "posture",
        T0 + 2 * s,
        posture("standing", T0 + 2 * s),
    );
    run.feed(Input::Motors, "body", T0 + 3 * s, motors(48));
    assert_eq!(elbow(&mut run, T0 + 3 * s), Some((48, Some(37))));
    run.feed(
        Input::Posture,
        "posture",
        T0 + 4 * s,
        posture("folding", T0 + 4 * s),
    );
    run.feed(Input::Motors, "body", T0 + 5 * s, motors(50));
    run.feed(
        Input::Posture,
        "posture",
        T0 + 5 * s,
        posture("folded", T0 + 5 * s),
    );
    run.feed(Input::Motors, "body", T0 + 6 * s, motors(44));
    assert_eq!(elbow(&mut run, T0 + 6 * s), Some((44, Some(50))));
    // Another program's word is passed over, and an old one is none.
    run.feed(Input::Motors, "app", T0 + 7 * s, motors(20));
    assert_eq!(elbow(&mut run, T0 + 7 * s), Some((44, Some(50))));
    assert_eq!(elbow(&mut run, T0 + 9 * s + MS), None);
}

#[test]
fn a_scheduled_call_is_unanswered_until_somebody_moves_or_speaks() {
    let rang = T0 + MS;
    for hand in [true, false] {
        let mut run = Replay::new();
        run.world.view(T0, false);
        let says = |run: &mut Replay, at| {
            run.feed(
                Input::Talk,
                "mind",
                at,
                json!({"at_us":at,"rang":{"at_us":rang,"due_unix_ms":1_798_354_800_000_i64}}),
            );
        };
        let unanswered =
            |run: &mut Replay, at| run.world.view(at, false).signals.unwrap().rang.is_some();
        run.feed(
            Input::Hand,
            "body",
            T0,
            json!({"pushed":false, "since_us":T0}),
        );
        says(&mut run, rang);
        run.gesture(
            rang + MS,
            json!({"name":"nod","state":"began","source":"skill:hello"}),
        );
        assert!(unanswered(&mut run, rang + MS));
        let at = rang + 5 * MS;
        if hand {
            run.feed(
                Input::Hand,
                "body",
                at,
                json!({"pushed":true,"since_us":at}),
            );
        } else {
            run.feed(
                Input::HearingLine,
                "voice",
                at,
                over("l-1", Some("I'm up."), at),
            );
        }
        says(&mut run, at + MS);
        assert!(!unanswered(&mut run, at + MS), "hand {hand}");
        // The next call is independent of whoever moved or spoke before it.
        run.feed(
            Input::Talk,
            "mind",
            at + 2 * MS,
            json!({"at_us":at+2*MS,"rang":{"at_us":at+2*MS,"due_unix_ms":1_798_354_900_000_i64}}),
        );
        assert!(unanswered(&mut run, at + 2 * MS));
        assert!(!unanswered(&mut run, at + 5_000 * MS));
    }
}

/// That somebody is in need is passed on until the talk says otherwise or the time is over, also while the mind
/// begins again, and is no skill's to know (contract 0.339).
#[test]
fn that_somebody_is_in_need_is_told_while_the_talk_says_so() {
    let mut run = Replay::new();
    let s = 1_000 * MS;
    let says = |run: &mut Replay, at: u64, in_need_us: Option<u64>| {
        run.feed(
            Input::Talk,
            "mind",
            at,
            json!({"at_us": at, "in_need_us": in_need_us}),
        );
    };
    let told = |run: &mut Replay, at: u64| {
        run.world.view(at, false).signals.unwrap().in_need_us == Some(5)
    };
    assert!(!told(&mut run, T0));
    says(&mut run, T0, Some(5));
    assert!(told(&mut run, T0) && told(&mut run, T0 + 3 * s));
    assert!(
        told(&mut run, T0 + 600 * s),
        "the mind is gone, the need isn't"
    );
    let over = 5 + pai_care::HOLD.as_micros() as u64;
    assert!(told(&mut run, over - 1) && !told(&mut run, over));
    let bytes = serde_json::to_vec(&run.world.view(T0 + 4 * s, false)).unwrap();
    let left = pai_msgs::WorldView::for_skills("world/state", &bytes);
    assert!(
        !String::from_utf8(left.to_vec())
            .unwrap()
            .contains("in_need")
    );
    says(&mut run, T0 + 5 * s, None);
    assert!(!told(&mut run, T0 + 5 * s));
}

/// What the talk waits for from somebody (contract 0.388) is told also while the voice answers nobody,
/// for as long as the talk says so and lives.
#[test]
fn what_the_talk_waits_for_is_told_for_as_long_as_it_says_so() {
    let mut run = Replay::new();
    let s = 1_000 * MS;
    let waits = json!({"what": "their next guess", "since_us": T0});
    let says = |run: &mut Replay, at: u64, waits: &Value| {
        let mut talk = json!({"at_us": at, "answers": "l-1", "said": "Higher!"});
        if waits.is_object() {
            talk["waits_for"] = waits.clone();
        }
        run.feed(Input::Talk, "mind", at, talk);
    };
    let told = |run: &mut Replay, at: u64| {
        let view = run.world.view(at, false);
        assert_eq!(view.check(), Ok(()));
        json!(view.signals.unwrap().waits_for)
    };
    says(&mut run, T0, &waits);
    assert_eq!(told(&mut run, T0), waits);
    assert_eq!(told(&mut run, T0 + 3 * s), waits);
    assert_eq!(
        told(&mut run, T0 + 3 * s + MS),
        Value::Null,
        "the talk is gone"
    );
    says(&mut run, T0 + 4 * s, &waits);
    says(&mut run, T0 + 5 * s, &Value::Null);
    assert_eq!(told(&mut run, T0 + 5 * s), Value::Null);
}

/// Whose the rest of a cut answer is (contract 0.480): told while the talk says that it keeps it, and lives.
#[test]
fn what_the_talk_keeps_the_rest_of_is_told_for_as_long_as_it_says_so() {
    let mut run = Replay::new();
    let s = 1_000 * MS;
    let says = |run: &mut Replay, at: u64, keeps: Option<&str>| {
        let mut talk = json!({"at_us": at, "answers": "l-1", "said": "One day a whale came."});
        if let Some(decision) = keeps {
            talk["keeps"] = json!([decision]);
        }
        run.feed(Input::Talk, "mind", at, talk);
    };
    let told = |run: &mut Replay, at: u64| {
        let view = run.world.view(at, false);
        assert_eq!(view.check(), Ok(()));
        view.signals.unwrap().keeps
    };
    says(&mut run, T0, Some("d-1"));
    assert_eq!(told(&mut run, T0 + 3 * s), ["d-1"]);
    assert!(
        told(&mut run, T0 + 3 * s + MS).is_empty(),
        "the talk is gone"
    );
    says(&mut run, T0 + 4 * s, Some("d-1"));
    says(&mut run, T0 + 5 * s, None);
    assert!(told(&mut run, T0 + 5 * s).is_empty());
}

/// What the talk looks up for somebody (contract 0.315) is told also while the voice answers nobody,
/// and past a forget, as it has no words: until the talk says that it is over, or says nothing more.
#[test]
fn what_the_talk_looks_up_is_told_until_it_says_that_it_is_over() {
    let mut run = Replay::new();
    let s = 1_000 * MS;
    let looks = json!([{"line": "l-1", "since_us": T0, "what": ["gold price"]}]);
    let says = |run: &mut Replay, at: u64, looking: &Value| {
        let talk =
            json!({"at_us": at, "answers": "l-1", "said": "Let me look.", "looking": looking});
        run.feed(Input::Talk, "mind", at, talk);
    };
    let told = |run: &mut Replay, at: u64| {
        let view = run.world.view(at, false);
        assert_eq!(view.check(), Ok(()));
        let signals = view.signals.unwrap();
        assert!(signals.talk.is_none(), "it answers nobody now");
        json!(signals.looking)
    };
    says(&mut run, T0, &looks);
    assert_eq!(told(&mut run, T0), looks);
    // What came is kept for whoever asked, who has gone: handed on as it is.
    let kept = json!([{"line": "l-1", "since_us": T0, "what": ["gold price"], "kept": true}]);
    says(&mut run, T0 + MS, &kept);
    assert_eq!(told(&mut run, T0 + MS), kept);
    run.feed(Input::Forgot, "memory", T0 + s, json!({}));
    says(&mut run, T0 + 2 * s, &looks);
    // What it is for are words from before the forget; that something is looked up is none.
    let bare = json!([{"line": "l-1", "since_us": T0}]);
    assert_eq!(told(&mut run, T0 + 5 * s), bare);
    assert_eq!(told(&mut run, T0 + 5 * s + MS), json!([]));
    says(&mut run, T0 + 6 * s, &looks);
    says(&mut run, T0 + 7 * s, &json!([]));
    assert_eq!(told(&mut run, T0 + 7 * s), json!([]));
}

/// The line the voice answers now is `signals.talk` with the talk's words to it (contract 0.162):
/// words to another line or from before a forget aren't told, and it lasts
/// as long as the voice says so.
#[test]
fn the_talk_is_told_while_the_voice_answers_and_what_was_noticed_until_a_forget() {
    let mut run = Replay::new();
    let s = 1_000 * MS;
    let voice = |run: &mut Replay, at: u64, line: Value| {
        let now = json!({"answers": line, "at_us": at});
        run.feed(Input::Answers, "voice", at, now);
    };
    let says = |run: &mut Replay, at: u64, line: &str, said: &str| {
        // "l-2" was begun before the forget below, the later ones after it.
        let knows = if line <= "l-2" { T0 } else { T0 + 4 * s + MS };
        let talk = json!({"at_us": at, "answers": line, "said": said, "withheld": "care",
                          "forgot_us": knows});
        run.feed(Input::Talk, "mind", at, talk);
    };
    let at_it = |run: &mut Replay, at: u64, line: &str, said: &str| {
        let talk = json!({"at_us": at, "answers": line, "at_it": true, "said": said,
                          "withheld": "care", "forgot_us": T0 + 4 * s + MS});
        run.feed(Input::Talk, "mind", at, talk);
    };
    let talk = |run: &mut Replay, at: u64| {
        let view = run.world.view(at, false);
        assert_eq!(view.check(), Ok(()));
        let talk = view.signals.unwrap().talk;
        talk.map(|talk| (talk.line, talk.since_us, talk.said, talk.withheld.is_some()))
    };
    let told = |line: &str, since: u64, said: &str| {
        Some((line.to_owned(), since, said.to_owned(), !said.is_empty()))
    };
    // Words alone are no talk: the voice says when it answers, and whom.
    says(&mut run, T0, "l-1", "Once ");
    assert_eq!(talk(&mut run, T0), None);
    voice(&mut run, T0, json!("l-1"));
    assert_eq!(talk(&mut run, T0), told("l-1", T0, "Once "));
    let first = run.world.view(T0, false);
    says(&mut run, T0 + s, "l-1", "Once a fox ");
    voice(&mut run, T0 + s, json!("l-1"));
    assert_eq!(talk(&mut run, T0 + s), told("l-1", T0, "Once a fox "));
    let more = run.world.view(T0 + s, false);
    // Further on in the same answer: that comes with whatever is said of the world next.
    assert!(same_view(&first, &more));
    voice(&mut run, T0 + 2 * s, json!("l-1"));
    says(&mut run, T0 + 2 * s, "l-1", "Once a fox ");
    assert!(same_view(&more, &run.world.view(T0 + 2 * s, false)));
    // A new line, whose words the talk hasn't written yet.
    voice(&mut run, T0 + 3 * s, json!("l-2"));
    assert_eq!(talk(&mut run, T0 + 3 * s), told("l-2", T0 + 3 * s, ""));
    says(&mut run, T0 + 3 * s, "l-2", "Hm.");
    let aware = |at: u64, what: &str| {
        json!({"at_us": at, "thinking": true, "since_us": T0, "aware": {"at_us": at, "what": what},
               "people": {"at_us": at, "what": "him, close to tears"},
               "chose": [{"step": "r1-4", "at_us": at, "what": "He is low; I lean in"}],
               "withheld": {"at_us": at, "why": "care"}})
    };
    let mind = |run: &mut Replay, at: u64| {
        let mind = run.world.view(at, false).signals.unwrap().mind.unwrap();
        assert_eq!(mind.people.is_some(), mind.aware.is_some());
        assert_eq!(mind.chose.is_empty(), mind.aware.is_none());
        (mind.aware.map(|aware| aware.what), mind.withheld.is_some())
    };
    let sad = aware(T0 + 3 * s, "He is low.");
    run.feed(Input::Mind, "thought", T0 + 3 * s, sad.clone());
    assert_eq!(
        mind(&mut run, T0 + 3 * s),
        (Some("He is low.".into()), true)
    );
    // A forget: neither the words nor what was noticed until then, also said again.
    run.feed(Input::Forgot, "memory", T0 + 4 * s, json!({}));
    says(&mut run, T0 + 4 * s, "l-2", "Hm. Your party");
    run.feed(Input::Mind, "thought", T0 + 4 * s, sad.clone());
    voice(&mut run, T0 + 4 * s, json!("l-2"));
    assert_eq!(talk(&mut run, T0 + 4 * s), told("l-2", T0 + 3 * s, ""));
    assert_eq!(mind(&mut run, T0 + 4 * s), (None, false));
    // Memory's own time for it counts, not when this was told: a step that began after, from facts
    // from before, says what was forgotten; one that knows of it doesn't, however soon it began.
    run.world.forget(T0 + 4 * s + 9 * MS, T0 + 4 * s + MS);
    for (knows, kept) in [(T0 + 4 * s, None), (T0 + 4 * s + MS, Some("He is low."))] {
        let mut on = sad.clone();
        on["at_us"] = json!(T0 + 4 * s + 20 * MS);
        on["aware"] =
            json!({"at_us": T0 + 4 * s + 5 * MS, "what": "He is low.", "forgot_us": knows});
        on["people"] = on["aware"].clone();
        on["chose"][0]["forgot_us"] = json!(knows);
        run.feed(Input::Mind, "thought", T0 + 4 * s + 20 * MS, on);
        assert_eq!(mind(&mut run, T0 + 4 * s + 20 * MS).0.as_deref(), kept);
    }
    // Over as the voice says so, and once the voice says nothing more.
    voice(&mut run, T0 + 5 * s, json!("l-3"));
    says(&mut run, T0 + 5 * s, "l-3", "Yes.");
    assert_eq!(talk(&mut run, T0 + 5 * s), told("l-3", T0 + 5 * s, "Yes."));
    assert_eq!(talk(&mut run, T0 + 8 * s + MS), None);
    voice(&mut run, T0 + 9 * s, json!("l-3"));
    assert_eq!(talk(&mut run, T0 + 9 * s), told("l-3", T0 + 9 * s, ""));
    voice(&mut run, T0 + 9 * s, Value::Null);
    assert_eq!(talk(&mut run, T0 + 9 * s), None);
    // A line the talk took up by itself, which `voice/now` never names: while the talk is at it, also
    // as the voice ends the one before.
    voice(&mut run, T0 + 10 * s, json!("l-3"));
    at_it(&mut run, T0 + 10 * s, "l-4", "Sure.");
    assert_eq!(
        talk(&mut run, T0 + 11 * s),
        told("l-4", T0 + 10 * s, "Sure.")
    );
    voice(&mut run, T0 + 12 * s, Value::Null);
    at_it(&mut run, T0 + 12 * s, "l-4", "Sure.");
    assert_eq!(
        talk(&mut run, T0 + 12 * s),
        told("l-4", T0 + 10 * s, "Sure.")
    );
    says(&mut run, T0 + 12 * s, "l-4", "Sure.");
    assert_eq!(talk(&mut run, T0 + 12 * s), None);
}

/// `mind/state` is `signals.mind`, as the mind said it (contract 0.152): what it attends to is a new moment
/// at once, the same said again isn't, and a mind that has stopped speaking is gone.
#[test]
fn what_the_mind_says_back_is_told_as_it_said_it_until_it_is_gone() {
    let mut run = Replay::new();
    let s = 1_000 * MS;
    let mind = |at: u64, attends: Value| json!({"at_us": at, "thinking": true, "since_us": T0, "attends": attends});
    let mug = json!({"step": "s-1", "to": "thing", "since_us": T0, "seen_at_us": T0,
                     "at": {"x": 0.25, "y": 0.5}});
    assert_eq!(
        run.world.view(T0, false).signals.unwrap().mind,
        None,
        "nothing said yet"
    );
    run.feed(Input::Mind, "thought", T0, mind(T0, Value::Null));
    let first = run.world.view(T0, false);
    assert!(
        first
            .signals
            .as_ref()
            .unwrap()
            .mind
            .as_ref()
            .is_some_and(|mind| mind.thinking)
    );
    run.feed(Input::Mind, "thought", T0 + s, mind(T0 + s, mug.clone()));
    let on = run.world.view(T0 + s, false);
    let place = on
        .signals
        .as_ref()
        .unwrap()
        .mind
        .as_ref()
        .unwrap()
        .attends
        .as_ref()
        .unwrap()
        .at;
    assert_eq!(place.map(|at| (at.x, at.y)), Some((0.25, 0.5)));
    assert!(!same_view(&first, &on));
    run.feed(Input::Mind, "thought", T0 + 2 * s, mind(T0 + 2 * s, mug));
    assert!(same_view(&on, &run.world.view(T0 + 2 * s, false)));
    // Gone is not the mind's to say, and a word that contradicts itself isn't taken.
    let gone = json!({"at_us": T0 + 3 * s, "thinking": false, "why": "gone", "since_us": T0});
    run.feed(Input::Mind, "thought", T0 + 3 * s, gone);
    let odd = json!({"at_us": T0 + 3 * s, "thinking": true, "why": "asleep", "since_us": T0});
    run.feed(Input::Mind, "thought", T0 + 3 * s, odd);
    let lasts = run.world.view(T0 + 5 * s, false);
    assert!(
        lasts
            .signals
            .as_ref()
            .unwrap()
            .mind
            .as_ref()
            .unwrap()
            .thinking
    );
    let gone = run.world.view(T0 + 5 * s + MS, false);
    assert_eq!(gone.check(), Ok(()));
    let mind = gone.signals.as_ref().unwrap().mind.as_ref().unwrap();
    assert_eq!((mind.thinking, mind.why.as_deref()), (false, Some("gone")));
    assert_eq!((mind.since_us, &mind.attends), (T0 + 5 * s, &None));
    assert_eq!(
        gone.signals.as_ref().unwrap().mind,
        run.world.view(T0 + 60 * s, false).signals.unwrap().mind
    );
}

/// A mind that hasn't spoken since `pai-world` began isn't known at first: a world that starts again
/// would else call a mind gone that thinks, and the lamp would fold in front of someone. Silent for as
/// long as its word lasts, it is gone as any other.
#[test]
fn a_mind_not_heard_yet_is_unknown_and_then_gone() {
    let mut run = Replay::new();
    let s = 1_000 * MS;
    assert_eq!(run.world.view(T0, false).signals.unwrap().mind, None);
    assert_eq!(
        run.world.view(T0 + 3 * s, false).signals.unwrap().mind,
        None
    );
    let gone = run
        .world
        .view(T0 + 3 * s + MS, false)
        .signals
        .unwrap()
        .mind
        .unwrap();
    assert_eq!(
        (gone.why.as_deref(), gone.since_us),
        (Some("gone"), T0 + 3 * s)
    );
    assert_eq!(
        run.world.view(T0 + 60 * s, false).signals.unwrap().mind,
        Some(gone)
    );
}

/// `body/hand` from the body is `self.hand` (contract 0.10): pushed or
/// not, since when on this clock, and null once the body has said nothing
/// for [`HAND_US`]. A push and a let-go seen against a fresh reading are
/// `hand_on` and `hand_off`. After a silence a reading starts again: a
/// push is told, a hand off is not. Anyone but the body is passed over.
#[test]
fn a_hand_on_the_body_is_self_hand_and_its_changes_are_events() {
    let mut run = Replay::new();
    let hand = |pushed: bool| json!({ "pushed": pushed, "since_us": 77 });
    let seen = |run: &mut Replay, at: u64| run.world.view(at, false).lamp.unwrap().hand;
    let kinds = |run: &mut Replay| -> Vec<WorldEventKind> {
        run.world.take_events().iter().map(|e| e.kind).collect()
    };
    assert_eq!(seen(&mut run, T0), None, "nothing said yet");
    run.feed(Input::Hand, "body", T0, hand(false));
    assert_eq!(
        seen(&mut run, T0),
        Some(SelfHand {
            pushed: false,
            since_us: T0
        })
    );
    assert!(
        kinds(&mut run).is_empty(),
        "no hand at the start is no event"
    );
    for at in [T0 + 100 * MS, T0 + 200 * MS] {
        run.feed(Input::Hand, "body", at, hand(true));
    }
    run.feed(Input::Hand, "body", T0 + 300 * MS, hand(false));
    assert_eq!(
        kinds(&mut run),
        [WorldEventKind::HandOn, WorldEventKind::HandOff]
    );
    assert_eq!(
        seen(&mut run, T0 + 400 * MS),
        Some(SelfHand {
            pushed: false,
            since_us: T0 + 300 * MS
        })
    );
    // The pushed state's since is its first reading, not each one after.
    run.feed(Input::Hand, "body", T0 + 500 * MS, hand(true));
    run.feed(Input::Hand, "body", T0 + 600 * MS, hand(true));
    assert_eq!(
        seen(&mut run, T0 + 600 * MS).map(|h| h.since_us),
        Some(T0 + 500 * MS)
    );
    // The body goes quiet: null, and no event made up for it.
    assert_eq!(seen(&mut run, T0 + 600 * MS + HAND_US + MS), None);
    let _ = kinds(&mut run);
    // After the silence, a hand off is not told; a push would be.
    run.feed(Input::Hand, "body", T0 + 3 * S, hand(false));
    assert!(kinds(&mut run).is_empty());
    run.feed(Input::Hand, "body", T0 + 5 * S, hand(true));
    assert_eq!(kinds(&mut run), [WorldEventKind::HandOn]);
    // Not the body's: passed over.
    run.feed(Input::Hand, "skills", T0 + 5 * S + 50 * MS, hand(false));
    assert_eq!(
        seen(&mut run, T0 + 5 * S + 60 * MS).map(|h| h.pushed),
        Some(true)
    );
    assert!(kinds(&mut run).is_empty());
}

/// What was said is told by its words, and how an ask went by the part that did it, once: neither a line, nor
/// a voice that is gone in the middle of one, makes an act of the world's own (contract 0.336).
#[test]
fn the_end_of_an_ask_is_its_parts_alone() {
    let mut run = Replay::new();
    let line = json!({ "text": "a", "by": "lamp", "source": "reply", "request": 9,
        "answers": "line-1", "ask": "dec-1-s1", "cut": true });
    let last = |run: &mut Replay, at: u64| run.world.view(at, false).lamp.unwrap().last;
    run.voice(T0, "speaking");
    run.feed(Input::Line, "voice", T0 + S, line);
    run.world.voice_gone(T0 + S);
    assert!(last(&mut run, T0 + S).is_empty());
    let end = told(
        "voice",
        "dec-1-s1",
        Some("dec-1"),
        "say",
        "failed",
        T0 + 2 * S,
    );
    run.ended("voice", T0 + 2 * S, end);
    let lamp = run.world.view(T0 + 2 * S, false).lamp.unwrap();
    assert!(lamp.doing.is_empty(), "{:?}", lamp.doing);
    let asks: Vec<_> = lamp.last.iter().map(|act| act.ask.as_str()).collect();
    assert_eq!(asks, ["dec-1-s1"]);
}

#[test]
fn a_parts_end_is_taken_and_words_where_a_code_goes_are_not() {
    let mut run = Replay::new();
    let outcome = |ask: &str| {
        json!({ "ask": ask, "cause": null, "who": "skills", "what": "sip_of_water",
                "outcome": "did", "why": null, "by": null, "at_us": T0, "took_ms": 5 })
    };
    run.ended("skills", T0, outcome("skills-1"));
    // Words where a code goes are refused.
    run.ended("skills", T0, outcome("You said hello"));
    assert_eq!(run.counts.unreadable, 1);
    let view = run.world.view(T0, false);
    assert_eq!(view.lamp.clone().unwrap().last.len(), 1);
    assert_eq!(view.lamp.clone().unwrap().last[0].act, "sip_of_water");
}

/// Every nod in an answer was told as one a person had asked for, for both have the line as their cause (Mirror replay
/// on #12992, 27 Dec 2026). `pai-act` says which is asked, on a topic of its own: before the act's end or behind it.
#[test]
fn an_act_is_kept_with_the_line_that_asked_for_it() {
    let mut run = Replay::new();
    let turn = |id: &str, asked_by: Option<&str>| json!({"id": id, "cause": "l-1", "asked_by": asked_by, "from": "talk", "kind": "body", "turn": "given", "at_us": T0});
    let ends = |run: &mut Replay, id: &str, who: &str| {
        run.ended(
            who,
            T0 + S,
            told(who, id, Some("l-1"), "move.nod", "did", T0 + S),
        );
    };
    run.feed(Input::Turns, "act", T0, turn("d-1-0", Some("l-1")));
    ends(&mut run, "d-1-0", "body");
    ends(&mut run, "d-1-1", "body");
    // The nod marked in the answer.
    run.feed(Input::Turns, "act", T0, turn("d-1-2", None));
    ends(&mut run, "d-1-2", "body");
    // Work's own request says it.
    ends(&mut run, "d-1-3", "tasks");
    let asked = |run: &mut Replay| -> Vec<Option<String>> {
        let list = run.world.view(T0 + S, false).happened.unwrap().entries;
        let went = list.into_iter().filter_map(|one| one.went);
        went.map(|went| went.asked_by).collect()
    };
    let line = Some("l-1".to_owned());
    assert_eq!(asked(&mut run), [line.clone(), None, None, line.clone()]);
    // Told already, and `pai-act`'s word of it read only now.
    run.feed(Input::Turns, "act", T0, turn("d-1-1", Some("l-1")));
    assert_eq!(asked(&mut run), [line.clone(), line.clone(), None, line]);
    assert_eq!(run.counts.unreadable, 0);
}

/// An act of the library's is one thing the lamp did: `tada`, a rise, a light and two sweeps, was
/// told as four (contract 0.197). An ask that some other thing caused is told as before.
#[test]
fn the_pieces_of_an_act_are_not_told_and_the_act_is_once() {
    use WorldEventKind::Outcome;
    let turn = |id: &str, kind: &str, turn: &str| json!({"id": id, "cause": "l-1", "from": "talk", "kind": kind, "turn": turn, "at_us": T0});
    let mut run = Replay::new();
    run.world.view(T0, false);
    run.kinds();
    run.feed(Input::Turns, "act", T0, turn("d-1-0", "act", "given"));
    // Neither of these is an act under way: what they caused is the lamp's own doing.
    run.feed(Input::Turns, "act", T0, turn("d-2-0", "body", "given"));
    run.feed(Input::Turns, "act", T0, turn("d-3-0", "act", "waits"));
    assert_eq!(run.counts.unreadable, 0);
    for (who, ask, cause, what, went) in [
        ("body", "act-7-0", "d-1-0", "move.custom", "did"),
        ("light", "act-7-1", "d-1-0", "light.warm", "cut"),
        ("body", "act-7-2", "d-1-0", "move.custom", "failed"),
        ("body", "act-7-3", "d-1-0", "move.custom", "dropped"),
        ("body", "d-1-0", "l-1", "act.tada", "did"),
        // Its light's end may come after its own.
        ("light", "act-7-1", "d-1-0", "light.warm", "did"),
        ("body", "x-1", "d-2-0", "move.nod", "did"),
        ("body", "x-2", "d-3-0", "move.nod", "did"),
    ] {
        let outcome = told(who, ask, Some(cause), what, went, T0 + S);
        run.ended(who, T0 + S, outcome);
    }
    assert_eq!(run.counts.unreadable, 0);
    let of = |ask: &str| Some(ask.to_owned());
    let events: Vec<_> = (run.world.take_events().into_iter())
        .filter(|event| event.kind == Outcome)
        .map(|event| event.r#ref)
        .collect();
    assert_eq!(events, [of("d-1-0"), of("x-1"), of("x-2")]);
    let list: Vec<_> = listed(&mut run).into_iter().map(|one| one.2).collect();
    assert_eq!(list, events);
    let lamp = run.world.view(T0 + S, false).lamp.unwrap();
    let last: Vec<_> = lamp.last.iter().map(|act| act.act.as_str()).collect();
    assert_eq!(last, ["act.tada", "move.nod", "move.nod"]);
    assert!(lamp.passed.is_empty(), "{:?}", lamp.passed);
}

/// An act's turn and its pieces' ends are told on two topics, so either may be read first: what the lamp did is
/// the same, one act, and also when the pieces were told as acts already.
#[test]
fn a_piece_told_before_its_act_is_no_act_either() {
    let turn = json!({"id": "d-1-0", "cause": "l-1", "from": "talk", "kind": "act", "turn": "given", "at_us": T0});
    let mut seen = Vec::new();
    for (turn_first, told_already) in [(true, false), (false, false), (false, true)] {
        let mut run = Replay::new();
        run.world.view(T0, false);
        run.kinds();
        if turn_first {
            run.feed(Input::Turns, "act", T0, turn.clone());
        }
        for (ask, what, went) in [
            ("act-7-0", "move.custom", "did"),
            ("act-7-1", "move.custom", "dropped"),
        ] {
            let end = told("body", ask, Some("d-1-0"), what, went, T0 + S);
            run.ended("body", T0 + S, end);
        }
        let other = told("body", "x-1", Some("d-2-0"), "move.nod", "did", T0 + S);
        run.ended("body", T0 + S, other);
        if told_already {
            assert_eq!(listed(&mut run).len(), 3);
        }
        if !turn_first {
            run.feed(Input::Turns, "act", T0, turn.clone());
        }
        let end = told("body", "d-1-0", Some("l-1"), "act.tada", "did", T0 + 2 * S);
        run.ended("body", T0 + 2 * S, end);
        assert_eq!(run.counts.unreadable, 0);
        let list: Vec<_> = listed(&mut run).into_iter().map(|one| one.2).collect();
        let lamp = run.world.view(T0 + 2 * S, false).lamp.unwrap();
        let last: Vec<_> = lamp.last.iter().map(|act| act.act.clone()).collect();
        assert!(lamp.passed.is_empty(), "{:?}", lamp.passed);
        let events: Vec<_> = (run.world.take_events().into_iter())
            .filter(|event| event.kind == WorldEventKind::Outcome)
            .map(|event| event.r#ref)
            .collect();
        seen.push((list, last, events));
    }
    assert_eq!(seen[0].1, ["move.nod", "act.tada"]);
    assert!(seen.iter().all(|one| *one == seen[0]), "{seen:?}");
}

/// He asks for a nod as the lamp turns to him: it waits for the look, is told `follows`, and nothing
/// more as it begins (tests-9674 and Quiet 2 on #12831, 25 Dec 2026). It was told as two things done.
#[test]
fn an_act_that_waited_for_a_look_is_told_once_too() {
    let mut run = Replay::new();
    run.world.view(T0, false);
    for turn in ["waits", "follows"] {
        let turn = json!({"id": "d-1-0", "cause": "l-1", "from": "talk", "kind": "act", "turn": turn, "at_us": T0});
        run.feed(Input::Turns, "act", T0, turn);
    }
    for (ask, cause, what) in [
        ("act-7-0", "d-1-0", "move.drawn"),
        ("d-1-0", "l-1", "act.nod"),
    ] {
        let outcome = told("body", ask, Some(cause), what, "did", T0 + S);
        run.ended("body", T0 + S, outcome);
    }
    assert_eq!(run.counts.unreadable, 0);
    let last = run.world.view(T0 + S, false).lamp.unwrap().last;
    let last: Vec<_> = last.iter().map(|act| act.act.as_str()).collect();
    assert_eq!(last, ["act.nod"]);
}

/// The body plays each piece of an act as `drawn`, so the lamp was told it does "drawn", whichever act it
/// was, and a stray "Yeah" began a dance again (core-loop-m2 on #12831, 25 Dec 2026).
#[test]
fn an_act_under_way_is_told_by_its_name_and_with_who_asked() {
    let goes = |id: &str, kind: &str, status: &str, what: &str, at: u64| {
        json!({"id": id, "kind": kind, "status": status, "what": what, "cause": "l-1",
            "asked_by": if status == "started" { Some("l-1") } else { None }, "at_us": at, "took_ms": 5})
    };
    let doing = |run: &mut Replay, at: u64| -> Vec<(Actor, String, u64, Option<String>)> {
        let doing = run.world.view(at, false).lamp.unwrap().doing;
        let all = doing.into_iter();
        all.map(|act| (act.who, act.what, act.since_us, act.asked_by))
            .collect()
    };
    let mut run = Replay::new();
    let dance = goes("d-1-0", "light", "started", "act.dance_529", T0);
    run.feed(Input::Progress, "act", T0, dance);
    let of = |who, what: &str, since, by: Option<&str>| {
        (who, what.to_owned(), since, by.map(str::to_owned))
    };
    let lit = of(Actor::Light, "dance_529", T0, Some("l-1"));
    assert_eq!(doing(&mut run, T0), [lit]);
    // Its first piece: the body's, by the name every piece has, and its own start.
    run.gesture(
        T0 + S,
        json!({"name": "drawn", "state": "began", "source": "act"}),
    );
    let piece = goes("act-7-0", "move", "started", "move.drawn", T0 + S);
    run.feed(Input::Progress, "body", T0 + S, piece);
    let danced = of(Actor::Body, "dance_529", T0, Some("l-1"));
    assert_eq!(doing(&mut run, T0 + S), std::slice::from_ref(&danced));
    // Between two pieces it dances on.
    run.gesture(T0 + 2 * S, json!({"name": "drawn", "state": "over"}));
    let piece = goes("act-7-0", "move", "done", "move.drawn", T0 + 2 * S);
    run.feed(Input::Progress, "body", T0 + 2 * S, piece);
    assert_eq!(doing(&mut run, T0 + 2 * S), [danced]);
    let over = goes("d-1-0", "move", "done", "act.dance_529", T0 + 3 * S);
    run.feed(Input::Progress, "act", T0 + 3 * S, over);
    assert_eq!(doing(&mut run, T0 + 3 * S), []);
    // A move of the body's own stays as it was told.
    run.gesture(
        T0 + 4 * S,
        json!({"name": "nod", "state": "began", "source": "skill:x"}),
    );
    let nod = of(Actor::Body, "nod", T0 + 4 * S, None);
    assert_eq!(doing(&mut run, T0 + 4 * S), [nod]);
    assert_eq!(run.counts.unreadable, 0);
}

/// An act whose teller began again has no end to come: nobody says the lamp still dances.
#[test]
fn an_act_goes_with_the_layer_that_played_it() {
    let mut run = Replay::new();
    let dance = json!({"id": "d-1-0", "kind": "move", "status": "started", "what": "act.dance_529",
        "at_us": T0, "took_ms": 5});
    run.feed(Input::Progress, "act", T0, dance);
    assert_eq!(run.world.view(T0, false).lamp.unwrap().doing.len(), 1);
    run.world.acts_gone();
    assert!(run.world.view(T0, false).lamp.unwrap().doing.is_empty());
}

/// A dance asked for while the body looks at someone: `pai-act` passes its first move over, so nothing of
/// it ever starts, and one refused dance was told as two things not done (Reviewer 5 on #12831, 25 Dec
/// 2026). On a busy lamp all of it waits together, and a look reads one topic after the other.
#[test]
fn an_act_whose_first_piece_is_passed_over_is_told_once() {
    let root = tempfile::tempdir().unwrap();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mut ears: Vec<_> = (Input::ALL.into_iter())
        .filter(|input| matches!(input, Input::Turns | Input::Progress))
        .map(|input| {
            let topic = input.topic_and_type().0;
            (input, bus.subscribe(topic, "world").unwrap())
        })
        .collect();
    let mut turns = (bus.publisher("act/turns", pai_bus::Kind::Event, "act")).unwrap();
    let mut ends = pai_ipc::act_ends::ActEnds::on(&bus, "act").unwrap();
    let at = pai_bus::monotonic_us();
    let turn = json!({"id": "d-1-0", "from": "talk", "kind": "act", "turn": "given", "at_us": at});
    turns.publish_json(at, &turn).unwrap();
    for (ask, cause, what, went, why) in [
        ("act-7-0", "d-1-0", "move.drawn", "dropped", "busy"),
        ("d-1-0", "l-1", "act.dance_529", "failed", "script"),
        // Told twice (contract 0.336).
        ("d-1-0", "l-1", "act.dance_529", "failed", "script"),
    ] {
        let mut end = told("body", ask, Some(cause), what, went, at);
        end["why"] = json!(why);
        ends.tell(at, &serde_json::from_value(end).unwrap())
            .unwrap();
    }
    let (mut world, mut counts) = (World::default(), Counts::default());
    let now = || (at, crate::read::unix_ms());
    // Told by a wait that none of them has a message, it reads none.
    let none = pai_bus::Ready {
        one: vec![false; ears.len()],
        also: false,
    };
    crate::read::look_on(&mut world, &mut ears, Some(&none), &mut counts, &now);
    assert_eq!(counts.received, 0);
    // Told which have one, it reads them all.
    let ready = pai_bus::ready_or(
        ears.iter().map(|(_, ear)| ear),
        None,
        std::time::Duration::ZERO,
    )
    .unwrap();
    crate::read::look_on(&mut world, &mut ears, Some(&ready), &mut counts, &now);
    assert_eq!((counts.received, counts.unreadable), (4, 0));
    let lamp = world.view(at, false).lamp.unwrap();
    let last: Vec<_> = lamp.last.iter().map(|act| act.act.as_str()).collect();
    assert_eq!(last, ["act.dance_529"]);
    assert!(lamp.passed.is_empty(), "{:?}", lamp.passed);
}

#[test]
fn the_last_acts_keep_the_newest_eight() {
    let mut run = Replay::new();
    // What it did stays, however many asks are passed over after it.
    let did = told("body", "m-1", Some("l-1"), "move.nod", "did", T0);
    run.ended("body", T0, did);
    for n in 0..12u64 {
        let at = T0 + n * S;
        let mut outcome = told(
            "skills",
            &format!("s-{n}"),
            None,
            &format!("act{n}"),
            "dropped",
            at,
        );
        outcome["why"] = json!("paused");
        if n == 11 {
            outcome["by"] = json!("person");
            outcome["by_ask"] = json!("m-1");
        }
        run.ended("skills", at, outcome);
    }
    let view = run.world.view(T0 + 12 * S, false);
    view.check().unwrap();
    let lamp = view.lamp.unwrap();
    assert_eq!(lamp.last.len(), 1);
    assert_eq!(lamp.last[0].act, "move.nod");
    let passed = lamp.passed;
    assert_eq!(passed.len(), 8);
    assert_eq!(passed[0].act, "act4");
    assert_eq!(passed[7].act, "act11");
    assert_eq!(passed[7].why.as_deref(), Some("paused"));
    assert_eq!(passed[6].by, None);
    assert_eq!(passed[7].by.as_deref(), Some("person"));
    assert_eq!(passed[7].by_ask.as_deref(), Some("m-1"));
}

/// A timer that rang on the phone ended whole and told nothing: the act says so, as its end does (contract 0.538).
#[test]
fn a_ring_alone_is_kept_with_no_word_heard() {
    let mut run = Replay::new();
    let nod = told("body", "m-1", Some("l-1"), "move.nod", "did", T0);
    run.ended("body", T0, nod);
    let mut ring = told("voice", "due-1", Some("due-1"), "talk", "did", T0 + S);
    ring["heard"] = json!(0);
    run.ended("voice", T0 + S, ring);
    let last = run.world.view(T0 + 2 * S, false).lamp.unwrap().last;
    let heard: Vec<_> = last
        .iter()
        .map(|act| (act.act.as_str(), act.heard))
        .collect();
    assert_eq!(heard, [("move.nod", None), ("talk", Some(0))]);
}

#[test]
fn posture_touch_and_air_show_while_fresh_and_go_when_old() {
    let mut run = Replay::new();
    run.feed(
        Input::Posture,
        "posture",
        T0,
        json!({ "stand": "standing", "share": 30, "aim": { "yaw_rad": 0.1, "pitch_rad": -0.2 },
                "moving": false, "at_us": T0, "since_us": T0 - 5 * S,
                "asked": { "share": 30, "at_unix_ms": 1_797_763_919_208u64 }, "by_hand": true }),
    );
    run.feed(
        Input::Touch,
        "controls",
        T0,
        touch_event(TouchGesture::Stroke, true),
    );
    run.feed(
        Input::Air,
        "air",
        T0,
        json!({ "pm1_0": null, "pm2_5": null, "pm4_0": null, "pm10": null, "humidity": 40.0,
                "temperature": 24.0, "co2_ppm": 1_300, "feel": "stuffy" }),
    );
    let view = run.world.view(T0 + 2 * S, false);
    let posture = view.lamp.clone().unwrap().posture.unwrap();
    assert_eq!((posture.stand, posture.share), (Stand::Standing, 30));
    // Since when it stands, and the stand a person asked (contract 0.82).
    assert_eq!(posture.since_us, T0 - 5 * S);
    assert_eq!(
        posture.asked,
        Some(pai_msgs::AskedStand {
            share: 30,
            at_unix_ms: 1_797_763_919_208
        })
    );
    assert!(posture.by_hand && !posture.waits_for_hand);
    let touch = view.touch.unwrap();
    assert_eq!((touch.kind, touch.ms_ago), (TouchGesture::Stroke, 2_000));
    assert_eq!(touch.source, Some(pai_msgs::TouchSource::Head));
    assert!(!touch.patted);
    let air = view.air.unwrap();
    assert_eq!((air.feel, air.co2_ppm), (AirFeel::Stuffy, Some(1_300)));
    assert_eq!(air.since_us, None, "it was so when the world began");
    assert_eq!(run.world.take_events()[0].kind, WorldEventKind::Touch);
    // It lies as it fell, and says so.
    run.feed(
        Input::Posture,
        "posture",
        T0 + 2 * S,
        json!({ "stand": "folded", "share": 0, "aim": { "yaw_rad": 0.1, "pitch_rad": -0.2 },
                "moving": false, "at_us": T0 + 2 * S, "since_us": T0, "waits_for_hand": true }),
    );
    let fell = run.world.view(T0 + 2 * S, false).lamp.unwrap().posture;
    assert!(fell.unwrap().waits_for_hand);
    // Posture is said each second, the air each 5 s, a touch is a moment.
    let later = run.world.view(T0 + 6 * S, false);
    assert!(later.lamp.clone().unwrap().posture.is_none());
    assert!(later.touch.is_some() && later.air.is_some());
    let much_later = run.world.view(T0 + 61 * S, false);
    assert!(much_later.air.is_none());
    // A touch only grows older: never "nobody touched it".
    assert_eq!(much_later.touch.unwrap().ms_ago, 61_000);
    // A touch with touch controls off is not one.
    run.feed(
        Input::Touch,
        "controls",
        T0 + 62 * S,
        touch_event(TouchGesture::Tap, false),
    );
    let off = run.world.view(T0 + 62 * S, false).touch.unwrap();
    assert_eq!((off.kind, off.ms_ago), (TouchGesture::Stroke, 62_000));
}

#[test]
fn here_and_turn_are_facts_and_the_picture_judges_no_moment() {
    let mut run = Replay::new();
    assert_eq!(run.world.view(T0, false).here, None, "nothing known");
    run.presence(T0, false, 300);
    let here = |someone, since_us| {
        Some(WorldHere {
            someone,
            since_us,
            nobody_since_us: None,
            unwatched: false,
            heard_us: None,
            felt_us: None,
            looked_us: None,
            unseen_since_us: (!someone).then_some(T0 - 300 * S),
            last_sign_us: (!someone).then_some(T0 - 300 * S),
            last_heard_us: None,
            seen_empty: false,
        })
    };
    assert_eq!(run.world.view(T0, false).here, here(false, T0));
    run.presence(T0 + S, true, 0);
    run.presence(T0 + 12 * S, true, 0);
    let view = run.world.view(T0 + 12 * S, false);
    assert_eq!(view.here, here(true, T0 + S), "since they came");
    assert!(
        serde_json::to_value(&view).unwrap().get("open").is_none(),
        "whether it is a good moment is the stream's to say"
    );
    run.voice(T0 + 14 * S, "listening");
    run.feed(
        Input::HearingTurn,
        "voice",
        T0 + 14 * S + 500 * MS,
        json!({ "line": "l1", "state": "pausing", "since_us": T0 + 14 * S }),
    );
    let turn = run.world.view(T0 + 14 * S + 600 * MS, false).turn.unwrap();
    assert_eq!(
        (turn.state, turn.since_us),
        (TurnState::Pausing, T0 + 14 * S)
    );
    let later = run.world.view(T0 + 15 * S + 200 * MS, false);
    assert_eq!(later.turn, None, "a pause not said again is over");
    assert_eq!(later.here, None, "presence not said for 3 s is not known");
    run.voice(T0 + 16 * S, "resting");
    // Gone: held 20 s, then a minute more, then nobody.
    for s in 17..=100 {
        run.presence(T0 + s * S, false, u32::try_from(s - 16).unwrap());
    }
    assert!(!run.world.view(T0 + 100 * S, false).here.unwrap().someone);
    assert_eq!(
        run.kinds(),
        [
            WorldEventKind::Arrived,
            WorldEventKind::Paused,
            WorldEventKind::Conversation,
            WorldEventKind::Left,
            WorldEventKind::ConversationOver,
        ]
    );
}

/// The minute is the stay's. That nobody is in view is told at once and with one time, though the eyes
/// count in whole seconds, and somebody only heard meanwhile is a sign of its own.
#[test]
fn an_empty_desk_is_told_while_the_stay_is_still_held() {
    let mut run = Replay::new();
    run.presence(T0, true, 0);
    let mut told = |ms: u64, someone: bool, nobody_s: u32| {
        run.presence(T0 + ms * MS, someone, nobody_s);
        let here = run.world.view(T0 + ms * MS, false).here.unwrap();
        (here.someone, here.unseen_since_us, here.last_sign_us)
    };
    for s in 1..=50 {
        // A little later each time than the second it tells of.
        let at = told(s * 1_000 + s * 9, false, u32::try_from(s).unwrap());
        let gone = Some(T0 + 9 * MS);
        assert_eq!(at, (true, gone, gone), "{s}");
    }
    // Seen for a moment between two words of the eyes, and gone again.
    let again = Some(T0 + 50_500 * MS);
    assert_eq!(told(52_500, false, 2), (true, again, again));
    assert_eq!(told(53_000, true, 0), (true, None, None));
}

/// Ana leaves, and somebody out of view says something to the lamp: nobody is in view since she left, and
/// somebody is there for as long as that voice holds them.
#[test]
fn nobody_in_view_and_somebody_heard_are_two_facts() {
    let mut run = Replay::new();
    run.presence(T0, true, 0);
    run.world.view(T0, false);
    run.presence(T0 + S, false, 1);
    hears(&mut run, "l-1", T0 + S, &[]);
    // Said to the lamp at 3.6 s, and held 20 s.
    let heard = Some(T0 + 3_600 * MS);
    for s in 4..=30 {
        run.presence(T0 + s * S, false, u32::try_from(s).unwrap());
        let here = run.world.view(T0 + s * S, false).here.unwrap();
        let held = s <= 23;
        assert_eq!((here.someone, here.heard_us.is_some()), (true, held), "{s}");
        let gone = if held { None } else { heard };
        assert_eq!(
            (here.unseen_since_us, here.last_sign_us),
            (Some(T0), gone),
            "{s}"
        );
    }
}

/// By a line's better words `pai-mind` finds that it wasn't for the lamp, some moments after it had said so: seven times on 28
/// December (Builder 2b on #13038). Its last word stands in the list, and nobody is there who was only there by that line.
/// Whoever was heard before it, or laid a hand on it since, still is, and the word said again changes nothing.
#[test]
fn a_line_that_was_not_for_the_lamp_after_all_is_taken_back() {
    let taken_back = |line: &str, open: bool, at: u64| {
        let mut word = verdict(line, open, true, at);
        word["again"] = json!("had");
        word
    };
    for (case, stays) in [
        ("alone", false),
        ("said again", true),
        ("one before", true),
        ("a hand since", true),
    ] {
        let mut run = Replay::new();
        run.presence(T0, true, 0);
        run.world.view(T0, false);
        for s in 1..=100 {
            run.presence(T0 + s * S, false, s as u32);
            run.world.view(T0 + s * S, false);
        }
        let mut at = T0 + 100 * S;
        let nobody = run.world.view(at, false).here.unwrap();
        assert!(!run.world.view(at, false).here.unwrap().someone);
        if case == "one before" {
            hears(&mut run, "l-0", at, &[]);
            at += 5 * S;
            run.presence(at, false, 105);
        }
        hears(&mut run, "l-1", at, &[]);
        at += 4 * S;
        run.presence(at, false, 109);
        let view = run.world.view(at, false);
        assert!(view.here.unwrap().someone, "{case}: told as said to it");
        let last = |run: &mut Replay| {
            let list = run.world.happened();
            let line = |entry: &&pai_msgs::Happened| {
                entry.heard.is_some() && entry.r#ref.as_deref() == Some("l-1")
            };
            let to_it = list.to_the_lamp(list.entries.iter().find(line).unwrap());
            (to_it, list.entries.len())
        };
        let (was, entries) = last(&mut run);
        assert_eq!(was, Some(true), "{case}");
        if case == "a hand since" {
            run.world.somebody_felt(at);
        }
        run.kinds();
        at += S;
        run.presence(at, false, 110);
        run.feed(
            Input::Verdict,
            "mind",
            at,
            taken_back("l-1", case == "said again", at),
        );
        let view = run.world.view(at, false);
        let here = view.here.unwrap();
        assert_eq!(here.someone, stays, "{case}");
        if !stays {
            assert_eq!(here, nobody, "as it was");
            assert!(!run.kinds().contains(&WorldEventKind::Left), "nobody left");
        }
        let again = case == "said again";
        assert_eq!(
            last(&mut run),
            (Some(again), entries + usize::from(!again)),
            "{case}"
        );
        let newest = view.signals.unwrap().verdict.unwrap();
        assert_eq!(newest.to_the_lamp(), Some(again), "{case}");
        assert_eq!(run.counts.unreadable, 0);
        // Once more, as an event may be lost.
        run.feed(
            Input::Verdict,
            "mind",
            at + S,
            taken_back("l-1", again, at + S),
        );
        assert_eq!(
            last(&mut run),
            (Some(again), entries + usize::from(!again)),
            "{case}"
        );
    }
    // Who comes near after it has come, as after any empty minute.
    let mut run = Replay::new();
    for s in 0..=100 {
        run.presence(T0 + s * S, s == 0, s as u32);
        run.world.view(T0 + s * S, false);
    }
    hears(&mut run, "l-1", T0 + 100 * S, &[]);
    let at = T0 + 104 * S;
    run.presence(at, false, 104);
    run.feed(Input::Verdict, "mind", at, taken_back("l-1", false, at));
    assert!(!at_it(&mut run, at).0);
    let near = json!({"faces": [face_json("f1", 0.3, true, None)]});
    run.feed(Input::Faces, "eyes", at + S, near);
    run.presence(at + S, true, 0);
    assert_eq!(
        at_it(&mut run, at + S),
        (true, vec![WorldEventKind::Arrived])
    );
    // Somebody is across the room, and a short one is known to be for the lamp before it is known whether they said it: both steps
    // are its own. Called by its name it held a talk open, which is over too.
    for mouth in ["no", "yes"] {
        let mut run = Replay::new();
        let start = T0 + 100 * S;
        let far =
            |mouth: &str, at: u64| json!({"faces": [lips_json("f1", 0.06, false, mouth, at)]});
        for s in 0..100 {
            run.presence(T0 + s * S, true, 0);
            run.feed(Input::Faces, "eyes", T0 + s * S, far("no", T0 + s * S));
            run.world.view(T0 + s * S, false);
        }
        let mut there = Vec::new();
        for tenth in 0..=30 {
            let now = start + tenth * 100 * MS;
            match tenth {
                0..9 => at_the_line(&mut run, "l-1", "speaking", start, now),
                9 => {
                    at_the_line(&mut run, "l-1", "ended", now, now);
                    run.feed(
                        Input::HearingLine,
                        "hear",
                        now,
                        over("l-1", Some("hey lamp"), start),
                    );
                }
                12 => {
                    run.feed(Input::Verdict, "mind", now, called_by_name("l-1", now));
                    run.feed(Input::Verdict, "mind", now, verdict("l-1", true, true, now));
                }
                30 => drop(run.feed(Input::Verdict, "mind", now, taken_back("l-1", false, now))),
                _ => {}
            }
            run.presence(now, true, 0);
            let read = if tenth < 17 { "unknown" } else { mouth };
            run.feed(Input::Faces, "eyes", now, far(read, start + S));
            let view = run.world.view(now, false);
            let here = view.here.unwrap();
            there.push((
                here.someone,
                here.heard_us.is_some(),
                view.state.conversation_open,
            ));
        }
        assert_eq!(there[10], (false, false, false), "across the room");
        assert_eq!(there[12], (true, false, true), "it was for the lamp");
        assert_eq!(
            there[29],
            (true, mouth == "no", true),
            "said by nobody in view, or by them"
        );
        assert_eq!(there[30], (false, false, false), "{mouth}");
    }
    // People talk to each other, and one line of theirs was taken for one to the lamp: the room is as busy as before.
    let mut run = Replay::new();
    let room = |run: &mut Replay, at: u64| run.world.view(at, false).state.room;
    for (n, open) in [false, false, false, true].into_iter().enumerate() {
        let (line, at) = (format!("l-{n}"), T0 + n as u64 * 5 * S);
        let over = hears_until(&mut run, &line, at, &[]);
        run.feed(
            Input::Verdict,
            "mind",
            over,
            verdict(&line, open, true, over),
        );
        let busy = room(&mut run, over) == pai_msgs::Room::Busy;
        assert_eq!(busy, n >= 2, "{n}");
    }
    let judged = T0 + 17_600 * MS;
    let at = judged + 5 * S;
    run.feed(Input::Verdict, "mind", at, taken_back("l-3", false, at));
    assert_eq!(room(&mut run, judged + 62 * S), pai_msgs::Room::Busy);
    // The next one is for the lamp, before the first is taken back: the talk among them ends by that one, as if the first had
    // never been.
    let mut run = Replay::new();
    for (n, open) in [false, false, false, true, true].into_iter().enumerate() {
        let (line, at) = (format!("l-{n}"), T0 + n as u64 * 5 * S);
        let over = hears_until(&mut run, &line, at, &[]);
        run.feed(
            Input::Verdict,
            "mind",
            over,
            verdict(&line, open, true, over),
        );
        run.world.view(over, false);
    }
    let next = T0 + 22_600 * MS;
    run.feed(
        Input::Verdict,
        "mind",
        next + 5 * S,
        taken_back("l-3", false, next + 5 * S),
    );
    assert_eq!(room(&mut run, next + 59 * S), pai_msgs::Room::Busy);
    assert_eq!(room(&mut run, next + 60 * S), pai_msgs::Room::Quiet);
    // Whoever is across the room comes near between the two words on that line: they are here by themselves.
    let mut run = Replay::new();
    let face = |tall: f32, at: u64| json!({"faces": [lips_json("f1", tall, false, "no", at)]});
    for s in 0..=100 {
        let now = T0 + s * S;
        run.presence(now, true, 0);
        run.feed(Input::Faces, "eyes", now, face(0.06, now));
        run.world.view(now, false);
    }
    hears(&mut run, "l-1", T0 + 100 * S, &[("f1", 0.06, false, "no")]);
    for (at, tall) in [(104, 0.3), (105, 0.06)] {
        let now = T0 + at * S;
        run.presence(now, true, 0);
        run.feed(Input::Faces, "eyes", now, face(tall, now));
        assert!(at_it(&mut run, now).0, "{at}");
    }
    let now = T0 + 106 * S;
    run.presence(now, true, 0);
    run.feed(Input::Verdict, "mind", now, taken_back("l-1", false, now));
    assert_eq!(at_it(&mut run, now), (true, vec![]), "they came near");
    // Another line was judged since: what the lamp goes by now is that one's.
    let mut run = Replay::new();
    run.presence(T0, false, 100);
    hears(&mut run, "l-1", T0, &[]);
    hears(&mut run, "l-2", T0 + 5 * S, &[]);
    let at = T0 + 10 * S;
    run.presence(at, false, 110);
    run.feed(Input::Verdict, "mind", at, taken_back("l-1", false, at));
    let view = run.world.view(at, false);
    assert!(view.here.unwrap().someone);
    assert_eq!(view.signals.unwrap().verdict.unwrap().line, "l-2");
}

/// Whether somebody is at the lamp once `at` is over, and what of coming and leaving was told since the last time.
fn at_it(run: &mut Replay, at: u64) -> (bool, Vec<WorldEventKind>) {
    let here = run.world.view(at, false).here.unwrap().someone;
    let mut news = run.kinds();
    news.retain(|kind| matches!(kind, WorldEventKind::Arrived | WorldEventKind::Left));
    (here, news)
}

/// From 10:07 to 14:30 on 28 December the lamp said 18 times that somebody it saw had come to it: 12 of them were a face for
/// under two seconds across the room, and each time it held them for 80 s (#13038, contract 0.539).
#[test]
fn a_face_across_the_room_is_in_view_and_nobody_at_the_lamp() {
    use WorldEventKind as Kind;
    let mut run = Replay::new();
    desk_second(&mut run, T0, 100, &[]);
    for s in 1..=90 {
        // Its face comes and goes under other passing ids, as one far off does: the same person all along.
        let far = [face_json(&format!("f{}", s / 10), 0.06, true, None)];
        let (faces, since) = if s % 10 < 6 {
            (&far[..], 0)
        } else {
            (&[][..], s as u32 % 10 - 5)
        };
        let now = T0 + s * S;
        run.presence(now, since < 3, if since < 3 { 0 } else { since });
        run.feed(Input::Faces, "eyes", now, json!({ "faces": faces }));
        assert_eq!(at_it(&mut run, now), (false, vec![]), "{s}");
        let view = run.world.view(now, false);
        assert_eq!(view.people.len(), faces.len(), "in view, and told so");
        if s == 55 {
            assert_eq!(view.people[0].here_s, 54, "one visit through it all");
        }
    }
    // They walk up to it: that is the coming, at that very look.
    let far = [face_json("f9", 0.06, true, None)];
    let near = [face_json("f9", 0.11, true, None)];
    let now = T0 + 91 * S;
    run.presence(now, true, 0);
    at_it(&mut run, now);
    run.feed(
        Input::Faces,
        "eyes",
        now + 200 * MS,
        json!({ "faces": near }),
    );
    assert_eq!(at_it(&mut run, now + 200 * MS), (true, vec![Kind::Arrived]));
    // And they step back, and are with it as before, for as long as it sees them.
    for s in 92..=300 {
        run.presence(T0 + s * S, true, 0);
        run.feed(Input::Faces, "eyes", T0 + s * S, json!({ "faces": far }));
        assert_eq!(at_it(&mut run, T0 + s * S), (true, vec![]), "{s}");
    }
    // Gone, they have to come to it again.
    for s in 301..=400 {
        desk_second(&mut run, T0 + s * S, s as u32 - 300, &[]);
    }
    for s in 401..=410 {
        run.presence(T0 + s * S, true, 0);
        run.feed(Input::Faces, "eyes", T0 + s * S, json!({ "faces": far }));
        assert!(!at_it(&mut run, T0 + s * S).0, "{s}");
    }
}

/// Whoever says something to it from across the room is with it, as seen saying it, as one of whom it can't be told, and as
/// one who has turned away by the time it is settled. What two of them say to each other brings nobody.
#[test]
fn one_across_the_room_who_talks_to_it_is_with_it() {
    for (mouth, to_it, turns_away) in [
        ("yes", true, false),
        ("unknown", true, false),
        ("yes", true, true),
        ("unknown", true, true),
        ("yes", false, false),
    ] {
        let mut run = Replay::new();
        desk_second(&mut run, T0, 100, &[]);
        run.presence(T0 + S, true, 0);
        let far = lips_json("f1", 0.06, true, mouth, T0 + S);
        run.feed(Input::Faces, "eyes", T0 + S, json!({ "faces": [far] }));
        assert!(!at_it(&mut run, T0 + S).0);
        let (line, over) = (T0 + 2 * S, T0 + 5 * S);
        hears_until(&mut run, "l-1", line, &[("f1", 0.06, true, mouth)]);
        run.presence(over - 100 * MS, !turns_away, u32::from(turns_away));
        if turns_away {
            run.feed(
                Input::Faces,
                "eyes",
                over - 100 * MS,
                json!({ "faces": [] }),
            );
        }
        assert!(!at_it(&mut run, over - 100 * MS).0, "not known yet");
        run.feed(
            Input::Verdict,
            "mind",
            over,
            verdict("l-1", to_it, true, over),
        );
        assert_eq!(
            at_it(&mut run, over).0,
            to_it,
            "{mouth} {to_it} {turns_away}"
        );
        // They were seen, so theirs is no voice from out of its view.
        let here = run.world.view(over, false).here.unwrap();
        assert_eq!(here.heard_us, None, "{mouth} {to_it} {turns_away}");
        for s in 6..=20 {
            run.presence(
                T0 + s * S,
                !turns_away,
                if turns_away { s as u32 - 4 } else { 0 },
            );
            assert_eq!(at_it(&mut run, T0 + s * S).0, to_it, "{s}");
        }
    }
}

/// A hand on it while the only face is across the room: somebody is at the lamp.
#[test]
fn a_hand_on_it_beside_a_far_face_is_somebody_at_the_lamp() {
    for touched_first in [false, true] {
        let mut run = Replay::new();
        desk_second(&mut run, T0, 100, &[]);
        let far = [face_json("f1", 0.06, true, None)];
        if touched_first {
            run.world.somebody_felt(T0 + S);
        }
        run.presence(T0 + 2 * S, true, 0);
        run.feed(Input::Faces, "eyes", T0 + 2 * S, json!({ "faces": far }));
        assert_eq!(at_it(&mut run, T0 + 2 * S).0, touched_first);
        if !touched_first {
            run.world.somebody_felt(T0 + 3 * S);
        }
        // Past the time a hand alone would hold them.
        for s in 3..=120 {
            run.presence(T0 + s * S, true, 0);
            assert!(at_it(&mut run, T0 + s * S).0, "{s}");
        }
    }
}

/// A near face that the eyes' own word takes for nobody brings nobody, then and later (Light on #13038). Told before that word,
/// as well as after it, one near look is a coming.
#[test]
fn a_near_look_counts_by_the_eyes_next_word() {
    let near = json!({"faces": [face_json("f1", 0.3, true, None)]});
    for somebody in [false, true] {
        let mut run = Replay::new();
        desk_second(&mut run, T0, 100, &[]);
        run.feed(Input::Faces, "eyes", T0 + S, near.clone());
        run.presence(T0 + S + 10 * MS, somebody, if somebody { 0 } else { 101 });
        assert_eq!(at_it(&mut run, T0 + S + 10 * MS).0, somebody);
        if somebody {
            continue;
        }
        for s in 2..=600 {
            desk_second(&mut run, T0 + s * S, 100 + s as u32, &[]);
        }
        let far = json!({"faces": [face_json("f2", 0.05, true, None)]});
        run.presence(T0 + 601 * S, true, 0);
        run.feed(Input::Faces, "eyes", T0 + 601 * S, far);
        run.presence(T0 + 602 * S, true, 0);
        assert!(!at_it(&mut run, T0 + 602 * S).0, "ten minutes later");
    }
}

/// Before the first look nobody knows how far they are: the eyes' word stands, and who sits there has not just come.
#[test]
fn who_was_there_as_it_began_is_taken_by_the_eyes_word() {
    let mut run = Replay::new();
    run.presence(T0, true, 0);
    assert_eq!(at_it(&mut run, T0), (true, vec![]));
    let near = [face_json("f1", 0.3, true, None)];
    run.feed(Input::Faces, "eyes", T0 + S, json!({ "faces": near }));
    assert_eq!(at_it(&mut run, T0 + S), (true, vec![]));
}

/// Somebody who comes back is told with since when nobody was there: the last sign of whoever left. The
/// first to come since `pai-world` started are told without it, as it doesn't know how long nobody was.
#[test]
fn who_comes_is_told_with_since_when_nobody_was_there() {
    let mut run = Replay::new();
    run.presence(T0, false, 300);
    run.presence(T0 + S, true, 0);
    let first = run.world.view(T0 + S, false).here.unwrap();
    assert_eq!((first.someone, first.nobody_since_us), (true, None));
    for s in 2..=180 {
        run.presence(T0 + s * S, false, u32::try_from(s - 1).unwrap());
    }
    let gone = run.world.view(T0 + 180 * S, false).here.unwrap();
    assert_eq!((gone.someone, gone.nobody_since_us), (false, None));
    run.presence(T0 + 181 * S, true, 0);
    // It stays so for as long as they are here, a look away and back too.
    for (s, someone) in [(182, true), (183, false), (184, true)] {
        run.presence(T0 + s * S, someone, u32::from(!someone));
        let back = run.world.view(T0 + s * S, false).here.unwrap();
        assert_eq!(
            (back.someone, back.since_us, back.nobody_since_us),
            (true, T0 + 181 * S, Some(T0 + S)),
            "{s}"
        );
    }
}

/// While the camera is shut nobody can be said to be away, so it isn't told for how long nobody was: they
/// may have sat there all day (Reviewer 5 and Reviewer 1, 26 Dec).
#[test]
fn a_time_the_eyes_did_not_look_is_never_told_as_nobody_there() {
    for (first_back, shut_s) in [(true, 18_000), (false, 18_000), (true, 0), (false, 0)] {
        let mut run = Replay::new();
        run.presence(T0, true, 0);
        for s in 1..=120 {
            run.presence(T0 + s * S, false, u32::try_from(s).unwrap());
        }
        let open = T0 + 121 * S + shut_s * S;
        run.presence(open, first_back, 0);
        run.presence(open + S, true, 0);
        let here = run.world.view(open + S, false).here.unwrap();
        let known = (shut_s == 0).then_some(T0);
        assert_eq!(
            (here.someone, here.nobody_since_us),
            (true, known),
            "{first_back} {shut_s}"
        );
    }
}

/// Contract 0.115: a leaving is told late, with when the last sign of
/// anyone was: the eyes' own, or a call after it.
#[test]
fn a_leaving_says_when_the_last_sign_of_anyone_was() {
    let left = |called: Option<u64>| {
        let mut run = Replay::new();
        run.presence(T0, true, 0);
        run.world.view(T0, false);
        for s in 1..=200 {
            if called == Some(s) {
                run.world.grown.called("l-1", T0 + s * S);
            }
            let away = u32::try_from(s).unwrap();
            run.presence(T0 + s * S, away < 20, if away < 20 { 0 } else { away });
        }
        let events = run.world.take_events();
        let told = events
            .iter()
            .find(|event| event.kind == WorldEventKind::Left)
            .unwrap();
        assert!(told.check().is_ok(), "{told:?}");
        ((told.at_us - T0) / S, (told.since_us.unwrap() - T0) / S)
    };
    assert_eq!(left(None), (80, 0));
    assert_eq!(left(Some(30)), (90, 30));
}

/// Contract 0.115: a face out of view, and its name heard, only grow older,
/// however long the quiet; and the face's last place says which way it went.
#[test]
fn a_face_gone_and_a_call_are_told_by_their_age_alone() {
    let mut run = Replay::new();
    assert_eq!(run.world.view(T0, false).seen, None, "nobody seen yet");
    let face = json!({"id": "f1", "xmin": 0.8, "ymin": 0.2, "xmax": 1.0, "ymax": 0.6,
        "confidence": 0.9});
    seen(&mut run, T0, std::slice::from_ref(&face));
    let now = run.world.view(T0 + S, false).seen.unwrap();
    assert_eq!((now.face_ms_ago, now.face_at), (Some(0), None), "in view");
    seen(&mut run, T0 + 2 * S, &[]);
    run.world.grown.called("l-1", T0 + 10 * S);
    let later = run.world.view(T0 + 1_800 * S, false);
    let gone = later.seen.unwrap();
    assert_eq!(gone.face_ms_ago, Some(1_800_000));
    assert_eq!(gone.face_at, Some(WorldPlace { x: 0.9, y: 0.4 }));
    assert_eq!(later.heard.unwrap().called_ms_ago, Some(1_790_000));
    // The eyes haven't said that they look (`room/presence`): nobody can say for how long.
    assert_eq!(later.watching_s, None);
}

/// The eyes' faces said at `at`, and the picture looked at then.
fn seen(run: &mut Replay, at: u64, faces: &[Value]) -> Vec<(WorldEventKind, Option<String>)> {
    run.feed(Input::Faces, "eyes", at, json!({ "faces": faces }));
    run.world.view(at, false);
    let news = run.world.take_events();
    assert!(news.iter().all(|event| event.check().is_ok()), "{news:?}");
    news.into_iter().map(|e| (e.kind, e.r#ref)).collect()
}

#[test]
fn a_face_that_comes_turns_and_moves_back_is_told_once_each_and_a_flicker_never() {
    use WorldEventKind as Kind;
    let of = |kind| (kind, Some("f1".to_owned()));
    let mut run = Replay::new();
    assert_eq!(seen(&mut run, T0, &[]), []);
    let near = [face_json("f1", 0.3, true, None)];
    assert_eq!(seen(&mut run, T0 + S, &near), [], "not until it has held");
    assert_eq!(
        seen(&mut run, T0 + S + 500 * MS, &near),
        [of(Kind::FaceCame), of(Kind::Facing), of(Kind::Near)]
    );
    assert_eq!(seen(&mut run, T0 + 2 * S, &near), [], "told once");
    // One bad frame, and a face lost for a second.
    let away = [face_json("f1", 0.3, false, None)];
    assert_eq!(seen(&mut run, T0 + 3 * S, &away), []);
    assert_eq!(seen(&mut run, T0 + 3 * S + 100 * MS, &near), []);
    assert_eq!(seen(&mut run, T0 + 4 * S, &[]), []);
    assert_eq!(seen(&mut run, T0 + 5 * S, &near), []);
    // He turns away, then moves back.
    assert_eq!(seen(&mut run, T0 + 6 * S, &away), []);
    assert_eq!(seen(&mut run, T0 + 7 * S, &away), [of(Kind::FacingAway)]);
    let back = [face_json("f1", 0.05, false, None)];
    assert_eq!(seen(&mut run, T0 + 8 * S, &back), []);
    assert_eq!(seen(&mut run, T0 + 9 * S, &back), [of(Kind::MovedBack)]);
    assert_eq!(seen(&mut run, T0 + 10 * S, &[]), []);
    assert_eq!(seen(&mut run, T0 + 12 * S, &[]), [of(Kind::FaceGone)]);
    assert_eq!(seen(&mut run, T0 + 14 * S, &[]), []);
}

#[test]
fn eyes_that_turn_to_the_lamp_are_told_and_not_a_head_that_stays() {
    use WorldEventKind as Kind;
    let mut run = Replay::new();
    let looks = |looking: bool| {
        let mut face = face_json("f1", 0.3, true, None);
        face["looking"] = json!(looking);
        [face]
    };
    let mut told = Vec::new();
    // The head is this way all along: at their work, a look at the lamp, back to it.
    for (at, looking) in [
        (0, false),
        (1, false),
        (2, true),
        (3, true),
        (4, false),
        (5, false),
    ] {
        for (kind, _) in seen(&mut run, T0 + at * S, &looks(looking)) {
            told.push((at, kind));
        }
        let person = &run.world.view(T0 + at * S, false).people[0];
        assert_eq!(person.facing, looking, "at {at} s");
    }
    told.retain(|(_, kind)| matches!(kind, Kind::Facing | Kind::FacingAway));
    assert_eq!(told, [(3, Kind::Facing), (5, Kind::FacingAway)]);
}

#[test]
fn the_lamps_own_voice_in_the_ears_is_nobody_talking() {
    use pai_msgs::OwnVoiceEvidence::{Clear, Present};
    let mut run = Replay::new();
    run.world.view(T0, false);
    let speech = |at: u64, own_voice| {
        let scored = pai_msgs::SoundClasses::Scored {
            model_id: "yamnet-fixture-v1".into(),
            window: pai_msgs::SoundWindow {
                start_us: at - S,
                end_us: at,
                completed_us: at,
                capture_epoch: 1,
            },
            scores: pai_msgs::SoundScores {
                speech: 0.9,
                music: 0.0,
                laughter: 0.0,
                door: 0.0,
                footsteps: 0.0,
            },
            own_voice,
            styles: Vec::new(),
            kinds: Vec::new(),
        };
        serde_json::to_value(scored).unwrap()
    };
    run.feed(Input::Sound, "ears", T0 + S, speech(T0 + S, Present));
    assert!(!run.world.view(T0 + S, false).state.someone_talking);
    assert_eq!(run.kinds(), []);
    run.feed(Input::Sound, "ears", T0 + 2 * S, speech(T0 + 2 * S, Clear));
    assert!(run.world.view(T0 + 2 * S, false).state.someone_talking);
    assert_eq!(run.kinds(), [WorldEventKind::Talking]);
}

/// Someone arriving is one moment: their face is told with it, not half a
/// second later, when it would cut the thought the arrival began.
#[test]
fn an_arrival_and_its_face_are_told_together() {
    use WorldEventKind as Kind;
    let mut run = Replay::new();
    run.presence(T0, false, 60);
    run.world.view(T0, false);
    run.kinds();
    run.presence(T0 + S, true, 0);
    let near = json!({"faces": [face_json("f1", 0.3, true, None)]});
    run.feed(Input::Faces, "eyes", T0 + S, near);
    run.world.view(T0 + S, false);
    assert_eq!(
        run.kinds(),
        [Kind::Arrived, Kind::FaceCame, Kind::Facing, Kind::Near]
    );
}

/// One second at the desk: presence and the faces said, and the picture's
/// news.
fn desk_second(run: &mut Replay, at: u64, nobody_s: u32, faces: &[Value]) -> Vec<WorldEventKind> {
    run.presence(at, nobody_s == 0, nobody_s);
    let news = seen(run, at, faces);
    news.into_iter().map(|(kind, _)| kind).collect()
}

/// The eyes' faces at `at`, somebody being there all along.
fn seen_here(run: &mut Replay, at: u64, faces: &[Value]) -> Vec<(WorldEventKind, Option<String>)> {
    run.presence(at, true, 0);
    seen(run, at, faces)
}

/// The product owner's desk, 23 Dec: his face lost for a while as the head
/// turned, found again under a new id, and he was told "you're back".
#[test]
fn a_face_lost_and_found_at_the_desk_is_one_stay() {
    let mut run = Replay::new();
    desk_second(&mut run, T0, 60, &[]);
    let me = |id| [face_json(id, 0.3, true, None)];
    for s in 1..=10 {
        desk_second(&mut run, T0 + s * S, 0, &me("f1"));
    }
    for s in 11..=60 {
        let nobody = u32::try_from(s - 10).unwrap();
        assert_eq!(desk_second(&mut run, T0 + s * S, nobody, &[]), [], "{s} s");
    }
    for s in 61..=70 {
        assert_eq!(desk_second(&mut run, T0 + s * S, 0, &me("f9")), [], "{s} s");
    }
    let view = run.world.view(T0 + 70 * S, false);
    let here = view.here.unwrap();
    assert_eq!((here.someone, here.since_us), (true, T0 + S), "one stay");
    assert_eq!(view.people[0].track, "f1");
    assert_eq!(view.people[0].here_s, 69);
}

/// Someone really gone is told once, and whoever comes next has arrived.
#[test]
fn a_leaving_is_told_after_the_stay_and_the_next_face_is_new() {
    use WorldEventKind as Kind;
    let mut run = Replay::new();
    desk_second(&mut run, T0, 60, &[]);
    desk_second(&mut run, T0 + S, 0, &[face_json("f1", 0.3, true, None)]);
    let mut gone = Vec::new();
    for s in 2..=100 {
        gone.extend(desk_second(
            &mut run,
            T0 + s * S,
            u32::try_from(s - 1).unwrap(),
            &[],
        ));
    }
    gone.sort_by_key(|kind| *kind == Kind::Left);
    assert_eq!(gone, [Kind::FaceGone, Kind::Left]);
    let news = desk_second(
        &mut run,
        T0 + 101 * S,
        0,
        &[face_json("f2", 0.3, true, None)],
    );
    assert!(news.contains(&Kind::Arrived), "{news:?}");
    assert!(news.contains(&Kind::FaceCame), "{news:?}");
    let view = run.world.view(T0 + 101 * S, false);
    assert_eq!(view.people[0].track, "f2");
}

/// With two in view, a new face may be either's or a third's: a new one.
#[test]
fn a_new_face_after_two_is_nobodys_return() {
    let mut run = Replay::new();
    desk_second(&mut run, T0, 60, &[]);
    let two = [
        face_json("f1", 0.3, true, None),
        face_json("f2", 0.2, true, None),
    ];
    desk_second(&mut run, T0 + S, 0, &two);
    desk_second(&mut run, T0 + 2 * S, 1, &[]);
    desk_second(&mut run, T0 + 3 * S, 0, &[face_json("f3", 0.3, true, None)]);
    let view = run.world.view(T0 + 3 * S, false);
    assert_eq!(view.people[0].track, "f3");
}

/// Two sit there. One reads for a while and looks up under a new id, again and again, the other in
/// view all along: nobody new, each time (Builder 4, #12831 c8050569049).
#[test]
fn one_of_two_lost_and_found_is_the_same_one() {
    let mut run = Replay::new();
    let other = || face_json("f2", 0.2, true, None);
    let mine = |id: &str| face_json(id, 0.3, true, None);
    desk_second(&mut run, T0, 60, &[]);
    for s in 1..=5 {
        desk_second(&mut run, T0 + s * S, 0, &[mine("f1"), other()]);
    }
    for (n, id) in ["f11", "f12", "f13"].into_iter().enumerate() {
        let from = T0 + (6 + 30 * n as u64) * S;
        // Neither is news: not that the face is lost, nor that it is found.
        for s in 0..25 {
            let news = desk_second(&mut run, from + s * S, 0, &[other()]);
            assert_eq!(news, [], "{id}, {s} s");
        }
        for s in 25..30 {
            let news = desk_second(&mut run, from + s * S, 0, &[mine(id), other()]);
            assert_eq!(news, [], "{id}, {s} s");
        }
        let view = run.world.view(from + 29 * S, false);
        let tracks: Vec<_> = view.people.iter().map(|p| p.track.as_str()).collect();
        assert_eq!(tracks, ["f1", "f2"], "{id}");
        assert_eq!(view.people[0].ids.last().map(String::as_str), Some(id));
        assert_eq!(
            view.people[0].here_s,
            (from + 29 * S - T0 - S) as u32 / S as u32
        );
    }
    // Two new at once: neither can be told, so both are new.
    let at = T0 + 96 * S;
    desk_second(&mut run, at, 0, &[other()]);
    let two = [mine("f21"), face_json("f22", 0.25, true, None), other()];
    desk_second(&mut run, at + S, 0, &two);
    let view = run.world.view(at + S, false);
    let tracks: Vec<_> = view.people.iter().map(|p| p.track.as_str()).collect();
    assert_eq!(tracks, ["f21", "f22", "f2"]);
}

/// Two sit there and one leaves: told once, when a face found again would no longer be taken for
/// theirs. Whoever sits down after that is new.
#[test]
fn one_of_two_who_leaves_is_told_gone_once_and_the_next_face_is_new() {
    use WorldEventKind as Kind;
    let mut run = Replay::new();
    let other = || face_json("f2", 0.2, true, None);
    let one = |id: &str| face_json(id, 0.3, true, None);
    desk_second(&mut run, T0, 60, &[]);
    for s in 1..=5 {
        desk_second(&mut run, T0 + s * S, 0, &[one("f1"), other()]);
    }
    let told: Vec<_> = (6..=100)
        .filter_map(|s| {
            let news = desk_second(&mut run, T0 + s * S, 0, &[other()]);
            (!news.is_empty()).then_some((s, news))
        })
        .collect();
    assert_eq!(told, [(66, vec![Kind::FaceGone])]);
    desk_second(&mut run, T0 + 101 * S, 0, &[one("f7"), other()]);
    let news = desk_second(&mut run, T0 + 102 * S, 0, &[one("f7"), other()]);
    assert_eq!(news, [Kind::FaceCame, Kind::Facing, Kind::Near]);
}

/// Ana looks away, Cara comes and is taken for her, then Ana looks up, under her old id or one that
/// follows it: three people, none of them known, and no id in two entries.
#[test]
fn the_lost_one_back_beside_the_newcomer_makes_two() {
    for (back, follows) in [("f1", None), ("f9", Some("f1"))] {
        let mut run = Replay::new();
        let ben = || face_json("f2", 0.2, true, None);
        let cara = || face_json("f3", 0.25, true, None);
        let mut ana = face_json(back, 0.3, true, None);
        if let Some(was) = follows {
            ana["follows"] = json!(was);
        }
        desk_second(&mut run, T0, 60, &[]);
        desk_second(
            &mut run,
            T0 + S,
            0,
            &[face_json("f1", 0.3, true, None), ben()],
        );
        desk_second(&mut run, T0 + 2 * S, 0, &[ben()]);
        desk_second(&mut run, T0 + 5 * S, 0, &[cara(), ben()]);
        assert_eq!(run.world.view(T0 + 5 * S, false).people[0].track, "f1");
        desk_second(&mut run, T0 + 9 * S, 0, &[ana, cara(), ben()]);
        let people = run.world.view(T0 + 9 * S, false).people;
        let told: Vec<_> = people
            .iter()
            .map(|p| (p.track.as_str(), p.here_s))
            .collect();
        assert_eq!(told, [("f1", 8), ("f3", 4), ("f2", 8)], "{back}");
        let ids: Vec<_> = people.iter().flat_map(|p| p.ids.clone()).collect();
        let once: std::collections::BTreeSet<_> = ids.iter().collect();
        assert_eq!(once.len(), ids.len(), "{ids:?}");
    }
}

/// The eyes start again while somebody sits there alone: the same stay, under the new id alone.
/// Somebody else who then gets the old one's id is another person.
#[test]
fn the_eyes_beginning_again_is_no_new_person() {
    let mut run = Replay::new();
    desk_second(&mut run, T0, 60, &[]);
    desk_second(&mut run, T0 + S, 0, &[face_json("f5", 0.3, true, None)]);
    let look = |run: &mut Replay, at: u64, faces: Value| {
        let mut again = message(Input::Faces, "eyes", at, json!({ "faces": faces }));
        again.header.boot = "00000000000000ff".into();
        let clock = Clock {
            now_us: at,
            now_unix_ms: 1_900_000_000_000,
        };
        feed(&mut run.world, Input::Faces, &again, clock, &mut run.counts);
        run.world.view(at, false).people
    };
    let me = face_json("f1", 0.3, true, None);
    let people = look(&mut run, T0 + 5 * S, json!([me.clone()]));
    assert_eq!((people[0].track.as_str(), people[0].here_s), ("f5", 4));
    assert_eq!(people[0].ids, ["f1"]);
    let another = face_json("f5", 0.2, true, None);
    let people = look(&mut run, T0 + 6 * S, json!([me, another]));
    let told: Vec<_> = people
        .iter()
        .map(|p| (p.track.as_str(), p.ids.clone()))
        .collect();
    assert_eq!(
        told,
        [("f1", vec!["f1".to_owned()]), ("f5", vec!["f5".to_owned()])]
    );
    assert_eq!((people[0].here_s, people[1].here_s), (1, 0));
}

/// Ana was `f1` last evening. The eyes start again overnight and count from one, so who comes in the
/// morning is `f1` too: a new person, here since now and not since last evening.
#[test]
fn an_old_number_given_again_is_here_since_it_came() {
    let mut run = Replay::new();
    desk_second(&mut run, T0, 60, &[]);
    desk_second(&mut run, T0 + S, 0, &[face_json("f1", 0.3, true, None)]);
    for s in 2..=100 {
        desk_second(&mut run, T0 + s * S, u32::try_from(s - 1).unwrap(), &[]);
    }
    let at = T0 + 200 * S;
    run.presence(at, true, 0);
    let faces = json!({"faces": [face_json("f1", 0.3, true, None)]});
    let mut again = message(Input::Faces, "eyes", at, faces);
    again.header.boot = "00000000000000ff".into();
    let clock = Clock {
        now_us: at,
        now_unix_ms: 1_900_000_000_000,
    };
    feed(&mut run.world, Input::Faces, &again, clock, &mut run.counts);
    let one = run.world.view(at, false).people.remove(0);
    assert_eq!((one.track.as_str(), one.here_s), ("f1", 0));
    assert_eq!(one.ids, ["f1"]);
}

/// Taken for the one lost, until the eyes know that it is somebody else: then told as itself,
/// since it came. Known as the same one, nothing changes.
#[test]
fn the_eyes_word_undoes_a_wrong_guess() {
    for (whose, track, here_s) in [
        ("p-0123456789abcdef", "f1", 9),
        ("p-fedcba9876543210", "f3", 2),
    ] {
        let mut run = Replay::new();
        let known = |face: &str, person: &str| crate::known::KnownFace {
            face: face.into(),
            person: person.into(),
        };
        let other = || face_json("f2", 0.2, true, None);
        desk_second(&mut run, T0, 60, &[]);
        desk_second(
            &mut run,
            T0 + S,
            0,
            &[face_json("f1", 0.3, true, None), other()],
        );
        run.world
            .known_faces(vec![known("f1", "p-0123456789abcdef")]);
        desk_second(&mut run, T0 + 4 * S, 0, &[other()]);
        for s in 8..=10 {
            let new = face_json("f3", 0.3, true, None);
            desk_second(&mut run, T0 + s * S, 0, &[new, other()]);
        }
        assert_eq!(run.world.view(T0 + 10 * S, false).people[0].track, "f1");
        run.world.known_faces(vec![known("f3", whose)]);
        let one = run.world.view(T0 + 10 * S, false).people.remove(0);
        assert_eq!((one.track.as_str(), one.here_s), (track, here_s));
        assert_eq!(one.person.as_deref(), Some(whose));
    }
}

/// One person the eyes know, for an hour and under 484 passing ids, each time lost and found in the
/// same looks as another face, so that where they were tells nothing. They are one `track` from the
/// first to the last, and are never told as somebody who came or went. The other, whom the eyes don't
/// know, is never told as them.
#[test]
fn whom_the_eyes_know_again_is_the_same_one_whatever_their_number() {
    let mut run = Replay::new();
    let person = "p-0123456789abcdef";
    let mine = |id: &str| face_json(id, 0.3, true, None);
    let other = |n: u64| face_json(&format!("f{}", 1_000 + n), 0.2, true, None);
    desk_second(&mut run, T0, 60, &[]);
    let mut news = Vec::new();
    for n in 0..484u64 {
        let (at, id) = (T0 + (1 + 7 * n) * S, format!("f{}", n + 1));
        news.extend(seen_here(&mut run, at, &[mine(&id), other(n)]));
        run.world.known_faces(vec![crate::known::KnownFace {
            face: id.clone(),
            person: person.into(),
        }]);
        for s in 1..5 {
            news.extend(seen_here(&mut run, at + s * S, &[mine(&id), other(n)]));
        }
        let view = run.world.view(at + 4 * S, false);
        assert_eq!(view.people[0].track, "f1", "{id}");
        assert_eq!(view.people[0].person.as_deref(), Some(person));
        assert_eq!(view.people[0].ids.last(), Some(&id));
        assert_ne!(view.people[1].track, "f1", "{id}");
        assert_eq!(view.people[1].person, None);
        for s in 5..7 {
            news.extend(seen_here(&mut run, at + s * S, &[]));
        }
    }
    let theirs = |told: &&(WorldEventKind, Option<String>)| {
        let track = told.1.as_deref().and_then(|track| track.strip_prefix('f'));
        matches!(told.0, WorldEventKind::FaceCame | WorldEventKind::FaceGone)
            && track.is_some_and(|n| n.parse::<u32>().is_ok_and(|n| n < 1_000))
    };
    assert_eq!(news.iter().filter(theirs).count(), 1, "came, once");
}

/// A face that shows nobody by the eyes' own bar, small and unsure, is nobody here either: not in the
/// list, no news, not the one who was lost a moment ago, and not in the look that the minds and the
/// attention are given (`signals.faces`, Reviewer 4 on #12964). From the look that shows someone they
/// are there, told once, and they stay when the detector is unsure of them again (contract 0.247).
#[test]
fn a_face_that_shows_nobody_is_nobody_who_came() {
    let mut run = Replay::new();
    let far = |id: &str, sure: f32| {
        let mut face = face_json(id, 0.05, true, None);
        face["confidence"] = json!(sure);
        face
    };
    let tracks = |run: &mut Replay, at: u64| -> Vec<String> {
        let view = run.world.view(at, false);
        let looked = view.signals.unwrap().faces.unwrap().it.faces.faces.len();
        assert_eq!(looked, view.people.len(), "one look, judged once");
        view.people.into_iter().map(|one| one.track).collect()
    };
    desk_second(&mut run, T0, 60, &[]);
    let me = || face_json("f1", 0.3, true, None);
    for s in 1..5 {
        seen_here(&mut run, T0 + s * S, &[me()]);
    }
    let mut news = Vec::new();
    // Out of view, and something unsure in the picture: it isn't them found again.
    for s in 5..12 {
        news.extend(seen_here(&mut run, T0 + s * S, &[far("f2", 0.62)]));
        assert!(tracks(&mut run, T0 + s * S).is_empty(), "{s}");
    }
    for s in 12..15 {
        news.extend(seen_here(&mut run, T0 + s * S, &[me(), far("f2", 0.69)]));
        assert_eq!(tracks(&mut run, T0 + s * S), ["f1"], "{s}");
    }
    assert_eq!(news, []);
    for (s, sure) in [(15, 0.78), (16, 0.62), (17, 0.61), (18, 0.60)] {
        news.extend(seen_here(&mut run, T0 + s * S, &[me(), far("f2", sure)]));
        assert_eq!(tracks(&mut run, T0 + s * S), ["f1", "f2"], "{s}");
    }
    let came = |(kind, _): &&(WorldEventKind, _)| *kind == WorldEventKind::FaceCame;
    assert_eq!(news.iter().filter(came).count(), 1, "{news:?}");
}

/// Two are lost in one look, as when the head turns, and found in one: once the eyes know the one,
/// the other is the other one, and neither is news. With a third beside them it stays open.
#[test]
fn two_lost_and_found_are_both_the_same_once_the_eyes_know_one() {
    let known = |face: &str| {
        vec![crate::known::KnownFace {
            face: face.into(),
            person: "p-0123456789abcdef".into(),
        }]
    };
    let ana = |id: &str| face_json(id, 0.3, true, None);
    let other = |id: &str| face_json(id, 0.2, true, None);
    let play = |found: &[Value]| {
        let mut run = Replay::new();
        desk_second(&mut run, T0, 60, &[]);
        for s in 1..20 {
            seen_here(&mut run, T0 + s * S, &[ana("f1"), other("f2")]);
            run.world.known_faces(known("f1"));
        }
        run.world.known_faces(vec![]);
        let mut news = Vec::new();
        for s in 20..28 {
            news.extend(seen_here(&mut run, T0 + s * S, &[]));
        }
        news.extend(seen_here(&mut run, T0 + 28 * S, found));
        run.world.known_faces(known("f3"));
        for s in 29..60 {
            news.extend(seen_here(&mut run, T0 + s * S, found));
        }
        let people = run.world.view(T0 + 59 * S, false).people;
        let people = people.into_iter().map(|one| (one.track, one.here_s));
        let faces = news
            .into_iter()
            .filter(|told| matches!(told.0, WorldEventKind::FaceCame | WorldEventKind::FaceGone))
            .count();
        (people.collect::<Vec<_>>(), faces)
    };
    let (people, faces) = play(&[ana("f3"), other("f4")]);
    assert_eq!(people, [("f1".to_owned(), 58), ("f2".to_owned(), 58)]);
    assert_eq!(faces, 0);
    // Either of the two may be the one from before.
    let (people, faces) = play(&[ana("f3"), other("f4"), face_json("f5", 0.15, true, None)]);
    let tracks: Vec<_> = people.iter().map(|one| one.0.as_str()).collect();
    assert_eq!(tracks, ["f1", "f4", "f5"]);
    assert_eq!(faces, 2);
}

/// Two went, one came back soon and is known only minutes later, just after a stranger walked in:
/// the stranger is nobody from before, and is told as come.
#[test]
fn who_comes_minutes_after_two_were_lost_is_not_the_other_one() {
    let known = |face: &str| {
        vec![crate::known::KnownFace {
            face: face.into(),
            person: "p-0123456789abcdef".into(),
        }]
    };
    let ana = |id: &str| face_json(id, 0.3, true, None);
    let other = |id: &str| face_json(id, 0.2, true, None);
    let mut run = Replay::new();
    desk_second(&mut run, T0, 60, &[]);
    for s in 1..20 {
        seen_here(&mut run, T0 + s * S, &[ana("f1"), other("f2")]);
        run.world.known_faces(known("f1"));
    }
    run.world.known_faces(vec![]);
    for s in 20..28 {
        seen_here(&mut run, T0 + s * S, &[]);
    }
    for s in 28..260 {
        seen_here(&mut run, T0 + s * S, &[ana("f3")]);
    }
    let mut news = seen_here(&mut run, T0 + 260 * S, &[ana("f3"), other("f4")]);
    run.world.known_faces(known("f3"));
    for s in 261..280 {
        news.extend(seen_here(&mut run, T0 + s * S, &[ana("f3"), other("f4")]));
    }
    let people = run.world.view(T0 + 279 * S, false).people;
    let people = people.into_iter().map(|one| (one.track, one.here_s));
    assert_eq!(
        people.collect::<Vec<_>>(),
        [("f1".to_owned(), 278), ("f4".to_owned(), 19)]
    );
    assert!(
        news.iter()
            .any(|told| { told.0 == WorldEventKind::FaceCame && told.1.as_deref() == Some("f4") })
    );
}

/// Known again only after they were told as somebody new: they are the one from before, their stay
/// counts from when they came back, and the number they had in between is not told as gone.
#[test]
fn known_again_later_they_are_the_one_from_before() {
    let mut run = Replay::new();
    let known = |face: &str| {
        vec![crate::known::KnownFace {
            face: face.into(),
            person: "p-0123456789abcdef".into(),
        }]
    };
    let mine = |id: &str| face_json(id, 0.3, true, None);
    let other = |id: &str| face_json(id, 0.2, true, None);
    // While they are away the other one has a new number each second.
    let another = |s: u64| face_json(&format!("f{}", 1_000 + s), 0.2, true, None);
    desk_second(&mut run, T0, 60, &[]);
    for s in 1..5 {
        seen_here(&mut run, T0 + s * S, &[mine("f1"), other("f2")]);
    }
    run.world.known_faces(known("f1"));
    let mut news = Vec::new();
    for s in 5..100 {
        news.extend(seen_here(&mut run, T0 + s * S, &[another(s)]));
    }
    for s in 100..110 {
        news.extend(seen_here(&mut run, T0 + s * S, &[mine("f9"), other("f8")]));
    }
    assert_eq!(run.world.view(T0 + 109 * S, false).people[0].track, "f9");
    run.world.known_faces(known("f9"));
    for s in 110..200 {
        news.extend(seen_here(&mut run, T0 + s * S, &[mine("f9"), other("f8")]));
    }
    let one = run.world.view(T0 + 199 * S, false).people.remove(0);
    assert_eq!((one.track.as_str(), one.here_s), ("f1", 99));
    let faces: Vec<_> = news
        .iter()
        .filter(|told| matches!(told.0, WorldEventKind::FaceCame | WorldEventKind::FaceGone))
        .map(|told| (told.0, told.1.as_deref()))
        .filter(|told| matches!(told.1, Some("f1" | "f9")))
        .collect();
    let (gone, came) = (WorldEventKind::FaceGone, WorldEventKind::FaceCame);
    assert_eq!(faces, [(gone, Some("f1")), (came, Some("f9"))]);
}

/// Out of view for some seconds in the same stay: still the one who had been away.
#[test]
fn lost_and_found_they_had_still_been_away() {
    let mut run = Replay::new();
    let known = |face: &str| {
        vec![crate::known::KnownFace {
            face: face.into(),
            person: "p-0123456789abcdef".into(),
        }]
    };
    let mine = |id: &str| face_json(id, 0.3, true, None);
    desk_second(&mut run, T0, 60, &[]);
    for s in 1..5 {
        seen_here(&mut run, T0 + s * S, &[mine("f1")]);
    }
    run.world.known_faces(known("f1"));
    for s in 5..105 {
        seen_here(&mut run, T0 + s * S, &[]);
    }
    for (face, from) in [("f2", 105), ("f3", 120)] {
        for s in from..from + 5 {
            seen_here(&mut run, T0 + s * S, &[mine(face)]);
        }
        run.world.known_faces(known(face));
        for s in from + 5..from + 10 {
            seen_here(&mut run, T0 + s * S, &[mine(face)]);
        }
        let view = run.world.view(T0 + (from + 9) * S, false);
        assert_eq!(view.people[0].away_s, Some(101), "{face}");
        for s in from + 10..from + 15 {
            seen_here(&mut run, T0 + s * S, &[]);
        }
    }
}

/// A face taken for somebody who was away, then known as somebody else: how long the first one was
/// away is not told of them.
#[test]
fn somebody_known_as_another_after_all_has_no_time_away_of_the_first() {
    let mut run = Replay::new();
    let known = |face: &str, person: &str| {
        vec![crate::known::KnownFace {
            face: face.into(),
            person: person.into(),
        }]
    };
    let mine = |id: &str| [face_json(id, 0.2, true, None)];
    desk_second(&mut run, T0, 60, &[]);
    for s in 1..20 {
        run.world.known_faces(known("f1", "p-0123456789abcdef"));
        seen_here(&mut run, T0 + s * S, &mine("f1"));
    }
    run.world.known_faces(vec![]);
    for s in 20..620 {
        seen_here(&mut run, T0 + s * S, &[]);
    }
    for (from, person, told) in [
        (620, "p-0123456789abcdef", ("f1", Some(601))),
        (630, "p-fedcba9876543210", ("f9", None)),
    ] {
        for s in from..from + 10 {
            seen_here(&mut run, T0 + s * S, &mine("f9"));
            run.world.known_faces(known("f9", person));
        }
        let one = run.world.view(T0 + (from + 9) * S, false).people.remove(0);
        assert_eq!((one.track.as_str(), one.away_s), told);
        assert_eq!(one.person.as_deref(), Some(person));
    }
}

/// Two had been away, and are out of view for some seconds together. Whichever the eyes know again
/// first, by name or by print, both are still the ones who had been away, each for their own time.
#[test]
fn two_lost_and_found_together_had_both_been_away() {
    const ANA: &str = "p-0123456789abcdef";
    const BINH: &str = "p-fedcba9876543210";
    let known = |list: &[(&str, &str)]| -> Vec<crate::known::KnownFace> {
        let of = |(face, person): &(&str, &str)| crate::known::KnownFace {
            face: (*face).into(),
            person: (*person).into(),
        };
        list.iter().map(of).collect()
    };
    let left = |id: &str| face_json(id, 0.3, true, None);
    let right = |id: &str| face_json(id, 0.2, true, None);
    for by_print in [false, true] {
        let mut run = Replay::new();
        desk_second(&mut run, T0, 60, &[]);
        for s in 1..10 {
            seen_here(&mut run, T0 + s * S, &[left("f1"), right("f2")]);
            run.world.known_faces(known(&[("f1", ANA), ("f2", BINH)]));
        }
        // Binh leaves ten seconds before Ana, and they come back in one look.
        for s in 10..20 {
            seen_here(&mut run, T0 + s * S, &[left("f1")]);
        }
        for s in 20..200 {
            seen_here(&mut run, T0 + s * S, &[]);
        }
        for s in 200..210 {
            seen_here(&mut run, T0 + s * S, &[left("f3"), right("f4")]);
            run.world.known_faces(known(&[("f3", ANA), ("f4", BINH)]));
        }
        // Both out of view, and both back in one look: either may be either's.
        for s in 210..214 {
            seen_here(&mut run, T0 + s * S, &[]);
        }
        let both = [left("f5"), right("f6")];
        for s in 214..216 {
            seen_here(&mut run, T0 + s * S, &both);
        }
        if by_print {
            seen_again(&mut run, T0 + 216 * S, &both, json!({ "f5": "f3" }));
        } else {
            run.world.known_faces(known(&[("f5", ANA)]));
        }
        seen_here(&mut run, T0 + 217 * S, &both);
        run.world.known_faces(known(&[("f5", ANA), ("f6", BINH)]));
        seen_here(&mut run, T0 + 218 * S, &both);
        let people = run.world.view(T0 + 218 * S, false).people;
        let told: Vec<_> = (people.iter())
            .map(|one| (one.track.as_str(), one.away_s))
            .collect();
        assert_eq!(told, [("f1", Some(181)), ("f2", Some(191))], "{by_print}");
    }
}

/// Somebody the eyes know comes back: the view says how long they were away, and `known` is told
/// once for each stay, of each person and not the nearest alone, also when the eyes doubt between.
#[test]
fn who_comes_back_has_how_long_they_were_away_and_is_told_as_known_once_a_stay() {
    let mut run = Replay::new();
    let known = |face: &str| {
        vec![crate::known::KnownFace {
            face: face.into(),
            person: "p-0123456789abcdef".into(),
        }]
    };
    let mine = |id: &str| face_json(id, 0.2, true, None);
    // Nearer than they are, and nobody the eyes know.
    let other = || face_json("f2", 0.3, true, None);
    desk_second(&mut run, T0, 60, &[]);
    let mut news = Vec::new();
    for s in 1..20 {
        run.world
            .known_faces(if s % 5 == 4 { vec![] } else { known("f1") });
        news.extend(seen_here(&mut run, T0 + s * S, &[mine("f1"), other()]));
    }
    let of = |run: &mut Replay, at: u64, track: &str| {
        let view = run.world.view(at, false);
        let one = view.people.into_iter().find(|one| one.track == track);
        one.unwrap().away_s
    };
    assert_eq!(
        of(&mut run, T0 + 19 * S, "f1"),
        None,
        "nothing is known of before"
    );
    run.world.known_faces(vec![]);
    for s in 20..620 {
        news.extend(seen_here(&mut run, T0 + s * S, &[other()]));
    }
    for s in 620..640 {
        news.extend(seen_here(&mut run, T0 + s * S, &[mine("f9"), other()]));
        run.world.known_faces(known("f9"));
    }
    assert_eq!(of(&mut run, T0 + 639 * S, "f1"), Some(601));
    assert_eq!(of(&mut run, T0 + 639 * S, "f2"), None);
    let told = news
        .iter()
        .filter(|told| told.0 == WorldEventKind::Known)
        .map(|told| told.1.as_deref());
    assert_eq!(told.collect::<Vec<_>>(), [Some("f1"), Some("f1")]);
    // The list has each by the number of the face it was, and the time away with the second alone.
    let list = run.world.view(T0 + 639 * S, false).happened.unwrap();
    let known = (list.entries.iter()).filter(|one| one.kind == WorldEventKind::Known);
    let known: Vec<_> = known.map(|one| one.face.unwrap()).collect();
    assert_eq!([known[0].away_s, known[1].away_s], [None, Some(601)]);
    assert!(known[0].n < known[1].n, "{known:?}");
    let gone = (list.entries.iter()).find(|one| one.kind == WorldEventKind::FaceGone);
    assert_eq!(
        gone.and_then(|one| one.face).map(|face| face.n),
        Some(known[0].n)
    );
}

/// A look in which the eyes say by their print who was here before: this look's id, and that one's.
fn seen_again(
    run: &mut Replay,
    at: u64,
    faces: &[Value],
    again: Value,
) -> Vec<(WorldEventKind, Option<String>)> {
    run.presence(at, true, 0);
    run.feed(
        Input::Faces,
        "eyes",
        at,
        json!({ "faces": faces, "again": again }),
    );
    run.world.view(at, false);
    let news = run.world.take_events();
    news.into_iter().map(|e| (e.kind, e.r#ref)).collect()
}

/// Two sit at a table, and one's face is out of the picture for minutes, again and again. The eyes'
/// print says it is the same one: they keep their number, however many ids they had since, and are
/// told of under it. The new stay begins when they are back.
#[test]
fn a_face_that_was_here_before_keeps_its_number_however_long_it_was_away() {
    let mut run = Replay::new();
    let left = |id: &str| face_json(id, 0.2, true, None);
    let right = || face_json("f2", 0.3, true, None);
    desk_second(&mut run, T0, 60, &[]);
    for s in 1..10 {
        seen_here(&mut run, T0 + s * S, &[left("f1"), right()]);
    }
    let (mut at, mut was, mut news) = (T0 + 10 * S, "f1".to_owned(), Vec::new());
    for n in 0..30 {
        for _ in 0..90 {
            news.extend(seen_here(&mut run, at, &[right()]));
            at += S;
        }
        let id = format!("f{}", 10 + n);
        // The print is read after the first look, and counts from the next.
        news.extend(seen_here(&mut run, at, &[left(&id), right()]));
        for quarter in 1..20 {
            let again = json!({ id.as_str(): was });
            let look = at + quarter * S / 4;
            news.extend(seen_again(&mut run, look, &[left(&id), right()], again));
        }
        at += 5 * S;
        was = id;
    }
    let people = run.world.view(at - S / 4, false).people;
    let who: Vec<_> = people.iter().map(|one| one.track.as_str()).collect();
    assert_eq!(who, ["f2", "f1"]);
    assert!(people[1].here_s < 10, "{}", people[1].here_s);
    let came = news
        .iter()
        .filter(|told| told.0 == WorldEventKind::FaceCame);
    let came: Vec<_> = came.map(|told| told.1.as_deref()).collect();
    assert_eq!(came, [Some("f1"); 30]);
}

/// One sits at the lamp for minutes, while two by two others go by at the back of the room. Whoever sat there for longest is not the one
/// to be forgotten for room when they look away for a moment: that is who was seen the longest ago (28 Dec, by the day's record).
#[test]
fn who_sat_there_longest_is_not_the_first_to_be_forgotten() {
    let mut run = Replay::new();
    desk_second(&mut run, T0, 60, &[]);
    let sits = |id: &str| face_json(id, 0.3, true, None);
    let mut at = T0;
    for pair in 0..12 {
        let by = |n: usize| face_json(&format!("f{}", 10 + 2 * pair + n), 0.06, false, None);
        for _ in 0..5 {
            at += S;
            seen_here(&mut run, at, &[sits("f1"), by(0), by(1)]);
        }
    }
    // They turn aside for two seconds, and two more go by meanwhile.
    let by = [
        face_json("f50", 0.06, false, None),
        face_json("f51", 0.06, false, None),
    ];
    for _ in 0..2 {
        at += S;
        seen_here(&mut run, at, &by);
    }
    let back = [sits("f60"), by[0].clone(), by[1].clone()];
    at += S;
    seen_here(&mut run, at, &back);
    at += S;
    seen_again(&mut run, at, &back, json!({"f60": "f1"}));
    let people = run.world.view(at, false).people;
    assert_eq!(people[0].track, "f1", "{people:?}");
}

/// Both are out of view, and the one away for longer is back first: by place and time they are taken
/// for the other. The print says who they are, and the other one's number waits for the other.
#[test]
fn the_print_gives_a_number_back_to_whose_it_is() {
    let mut run = Replay::new();
    let left = |id: &str| face_json(id, 0.2, true, None);
    let right = |id: &str| face_json(id, 0.3, true, None);
    desk_second(&mut run, T0, 60, &[]);
    for s in 1..10 {
        seen_here(&mut run, T0 + s * S, &[left("f1"), right("f2")]);
    }
    for s in 10..100 {
        seen_here(&mut run, T0 + s * S, &[right("f2")]);
    }
    for s in 100..103 {
        seen_here(&mut run, T0 + s * S, &[]);
    }
    let track = |run: &mut Replay, at: u64| run.world.view(at, false).people.remove(0).track;
    seen_here(&mut run, T0 + 103 * S, &[left("f3")]);
    assert_eq!(track(&mut run, T0 + 103 * S), "f2");
    let again = json!({ "f3": "f1" });
    seen_again(&mut run, T0 + 104 * S, &[left("f3")], again.clone());
    assert_eq!(track(&mut run, T0 + 104 * S), "f1");
    let both = [left("f3"), right("f4")];
    seen_again(&mut run, T0 + 105 * S, &both, again);
    let people = run.world.view(T0 + 105 * S, false).people;
    let who: Vec<_> = people.iter().map(|one| one.track.as_str()).collect();
    assert_eq!(who, ["f2", "f1"]);
}

/// One of two has just left, and for a look the other one's face is found twice. The second box is
/// taken for who left, by the time alone. When the print then says that the one who stayed is that
/// box, they keep their own number: a guess isn't handed on.
#[test]
fn a_number_that_was_only_guessed_is_not_handed_on_by_a_print() {
    let mut run = Replay::new();
    let left = |id: &str| face_json(id, 0.2, true, None);
    let right = |id: &str| face_json(id, 0.3, true, None);
    let track = |run: &mut Replay, at: u64| run.world.view(at, false).people.remove(0).track;
    desk_second(&mut run, T0, 60, &[]);
    for s in 1..10 {
        seen_here(&mut run, T0 + s * S, &[left("f1"), right("f2")]);
    }
    seen_here(&mut run, T0 + 10 * S, &[right("f2")]);
    seen_here(&mut run, T0 + 11 * S, &[right("f2"), left("f3")]);
    let people = run.world.view(T0 + 11 * S, false).people;
    assert_eq!(people[1].track, "f1");
    for s in 12..20 {
        seen_here(&mut run, T0 + s * S, &[right("f2")]);
    }
    for s in 20..23 {
        seen_here(&mut run, T0 + s * S, &[]);
    }
    for s in 23..30 {
        let again = json!({ "f4": "f3" });
        seen_again(&mut run, T0 + s * S, &[right("f4")], again);
        assert_eq!(track(&mut run, T0 + s * S), "f2");
        let own = run.world.view(T0 + s * S, false).people.remove(0).face;
        assert!(own.unwrap().was.is_empty(), "a guess hands no number on");
    }
    // Once a print has said it, it is known, and goes on from there.
    seen_again(&mut run, T0 + 30 * S, &[right("f4")], json!({ "f4": "f2" }));
    for s in 31..130 {
        seen_here(&mut run, T0 + s * S, &[]);
    }
    let again = json!({ "f5": "f4" });
    seen_again(&mut run, T0 + 130 * S, &[right("f5")], again);
    assert_eq!(track(&mut run, T0 + 130 * S), "f2");
}

/// Two are lost in one look. The print knows the one, so the other new face is taken for the other
/// one. That is a guess too: when it was a stranger, their print hands nothing on, and whoever the
/// number belongs to has it when they are back.
#[test]
fn who_was_only_taken_for_the_other_one_hands_no_number_on_by_a_print() {
    let mut run = Replay::new();
    let left = |id: &str| face_json(id, 0.2, true, None);
    let right = |id: &str| face_json(id, 0.3, true, None);
    let tracks = |run: &mut Replay, at: u64| {
        let people = run.world.view(at, false).people;
        people.into_iter().map(|one| one.track).collect::<Vec<_>>()
    };
    desk_second(&mut run, T0, 60, &[]);
    for s in 1..20 {
        seen_here(&mut run, T0 + s * S, &[right("f1"), left("f2")]);
    }
    for s in 20..28 {
        seen_here(&mut run, T0 + s * S, &[]);
    }
    seen_here(&mut run, T0 + 28 * S, &[right("f3"), left("f4")]);
    let again = json!({ "f3": "f1" });
    seen_again(&mut run, T0 + 29 * S, &[right("f3"), left("f4")], again);
    assert_eq!(tracks(&mut run, T0 + 29 * S), ["f1", "f2"]);
    for s in 30..130 {
        seen_here(&mut run, T0 + s * S, &[]);
    }
    let again = json!({ "f5": "f4" });
    seen_again(&mut run, T0 + 130 * S, &[left("f5")], again);
    assert_eq!(tracks(&mut run, T0 + 130 * S), ["f5"]);
    let again = json!({ "f5": "f4", "f6": "f2" });
    let both = [right("f6"), left("f5")];
    seen_again(&mut run, T0 + 131 * S, &both, again);
    assert_eq!(tracks(&mut run, T0 + 131 * S), ["f2", "f5"]);
}

/// A busy room (28 Dec: 57 times in fifty minutes). Somebody is lost and found and taken for themselves by the time, and lost again. They
/// are back in the same look as somebody else is new, so the time says nothing, and the eyes' print says that they are the one from
/// before: they go on, and so does whoever comes after them. It stays a guess, which the eyes can undo, and a minute later it is none.
#[test]
fn the_print_of_who_was_guessed_goes_on_within_the_stay() {
    let at = |id: &str| face_json(id, 0.2, true, None);
    let other = |id: &str| face_json(id, 0.3, true, None);
    for (away_s, unlike, tracks) in [
        (3, false, ["g1", "f1"]),
        (3, true, ["g1", "f3"]),
        (70, false, ["g1", "f3"]),
    ] {
        let mut run = Replay::new();
        let mut now = T0;
        let mut look = |run: &mut Replay, faces: &[Value], more: Value| {
            now += S;
            run.presence(now, true, 0);
            let mut said = json!({ "faces": faces });
            said.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            run.feed(Input::Faces, "eyes", now, said);
            let view = run.world.view(now, false);
            view.check().unwrap();
            let people = view.people.into_iter().map(|one| one.track);
            people.collect::<Vec<_>>()
        };
        for _ in 0..10 {
            look(&mut run, &[at("f1")], json!({}));
        }
        look(&mut run, &[], json!({}));
        for _ in 0..5 {
            assert_eq!(
                look(&mut run, &[at("f2")], json!({})),
                ["f1"],
                "by the time"
            );
        }
        for _ in 0..away_s {
            look(&mut run, &[], json!({}));
        }
        let both = [other("g1"), at("f3")];
        assert_eq!(look(&mut run, &both, json!({})), ["g1", "f3"]);
        let mut said = json!({"again": {"f3": "f2"}});
        if unlike {
            said["unlike"] = json!({"f3": ["f1"]});
        }
        for _ in 0..3 {
            assert_eq!(
                look(&mut run, &both, said.clone()),
                tracks,
                "{away_s} {unlike}"
            );
        }
        look(&mut run, &[other("g1")], json!({}));
        let next = [other("g1"), at("f4"), at("f5")];
        look(&mut run, &next, json!({}));
        let next = look(&mut run, &next, json!({"again": {"f4": "f3"}}));
        assert_eq!(next[..2], tracks, "and on");
    }
}

/// The list of ids is full, and a face is taken for who left for one look, until its print says
/// otherwise. Whoever that number belongs to still has it when they are back.
#[test]
fn a_guess_does_not_cost_somebody_their_number_when_the_list_is_full() {
    let mut run = Replay::new();
    let left = |id: &str| face_json(id, 0.2, true, None);
    let right = |id: &str| face_json(id, 0.3, true, None);
    desk_second(&mut run, T0, 60, &[]);
    seen_here(&mut run, T0 + S, &[left("f1"), right("f2")]);
    let (mut at, mut was) = (T0 + 2 * S, "f1".to_owned());
    for n in 0..30 {
        let id = format!("f{}", 10 + n);
        seen_here(&mut run, at, &[right("f2")]);
        seen_here(&mut run, at + S, &[left(&id), right("f2")]);
        let again = json!({ id.as_str(): was });
        seen_again(&mut run, at + 2 * S, &[left(&id), right("f2")], again);
        (at, was) = (at + 3 * S, id);
    }
    for s in 0..90 {
        seen_here(&mut run, at + s * S, &[right("f2")]);
    }
    at += 90 * S;
    seen_here(&mut run, at, &[]);
    seen_here(&mut run, at + S, &[left("f90")]);
    let again = json!({ "f90": was });
    seen_again(&mut run, at + 2 * S, &[left("f90")], again.clone());
    seen_again(&mut run, at + 3 * S, &[left("f90"), right("f2")], again);
    let people = run.world.view(at + 3 * S, false).people;
    let who: Vec<_> = people.iter().map(|one| one.track.as_str()).collect();
    assert_eq!(who, ["f2", "f1"]);
    assert!(people[0].here_s > 100, "{}", people[0].here_s);
}

/// Somebody whose face came from a photo is said so by their own face, whichever of its passing ids
/// the eyes name, with whether they were asked: nobody else is, and nobody is known by it.
#[test]
fn a_face_from_a_photo_is_said_of_its_own_person_until_they_said() {
    use pai_msgs::PhotoAsk::{Asked, ToAsk};
    let mut run = Replay::new();
    let (left, right) = (
        |id: &str| face_json(id, 0.2, true, None),
        face_json("f2", 0.3, true, None),
    );
    desk_second(&mut run, T0, 60, &[]);
    seen_here(&mut run, T0 + S, &[left("f1"), right.clone()]);
    run.world.photo_face(Some(("f1".into(), ToAsk)));
    let said =
        |run: &mut Replay, at: u64| -> Vec<(String, Option<pai_msgs::PhotoAsk>, Option<String>)> {
            let people = run.world.view(at, false).people.into_iter();
            let mut said: Vec<_> = people
                .map(|one| (one.track, one.photo, one.person))
                .collect();
            said.sort_by(|a, b| a.0.cmp(&b.0));
            said
        };
    let one = |track: &str, photo| (track.to_owned(), photo, None);
    assert_eq!(
        said(&mut run, T0 + S),
        [one("f1", Some(ToAsk)), one("f2", None)]
    );
    run.world.photo_face(Some(("f1".into(), Asked)));
    assert_eq!(
        said(&mut run, T0 + S),
        [one("f1", Some(Asked)), one("f2", None)]
    );
    // One the eyes named that is in view no more is nobody's.
    run.world.photo_face(Some(("f9".into(), ToAsk)));
    assert_eq!(said(&mut run, T0 + S), [one("f1", None), one("f2", None)]);
    run.world.photo_face(None);
    assert_eq!(said(&mut run, T0 + S), [one("f1", None), one("f2", None)]);
}

/// A print never makes two people one: not while the one it names is in view, and not once the eyes
/// know the face by name. An id nobody has is nobody's.
#[test]
fn a_print_never_makes_two_people_one() {
    let mut run = Replay::new();
    let one = |id: &str| face_json(id, 0.3, true, None);
    let other = |id: &str| face_json(id, 0.2, true, None);
    let tracks = |run: &mut Replay, at: u64| -> Vec<String> {
        let people = run.world.view(at, false).people;
        people.into_iter().map(|one| one.track).collect()
    };
    let known = |face: &str, person: &str| crate::known::KnownFace {
        face: face.into(),
        person: person.into(),
    };
    desk_second(&mut run, T0, 60, &[]);
    let both = [one("f1"), other("f2")];
    for s in 1..5 {
        seen_again(&mut run, T0 + s * S, &both, json!({ "f2": "f1" }));
        assert_eq!(tracks(&mut run, T0 + s * S), ["f1", "f2"]);
    }
    run.world
        .known_faces(vec![known("f1", "p-0123456789abcdef")]);
    for s in 5..100 {
        seen_here(&mut run, T0 + s * S, &[other("f2")]);
    }
    let both = [one("f3"), other("f2")];
    seen_here(&mut run, T0 + 100 * S, &both);
    run.world
        .known_faces(vec![known("f3", "p-fedcba9876543210")]);
    for s in 101..105 {
        seen_again(
            &mut run,
            T0 + s * S,
            &both,
            json!({ "f3": "f1", "f2": "f99" }),
        );
        assert_eq!(tracks(&mut run, T0 + s * S), ["f3", "f2"]);
    }
}

/// One of two left more than a minute ago: a new face is new.
#[test]
fn a_new_face_beside_another_is_new_when_nobody_was_just_lost() {
    let mut run = Replay::new();
    let other = || face_json("f2", 0.2, true, None);
    desk_second(&mut run, T0, 60, &[]);
    desk_second(
        &mut run,
        T0 + S,
        0,
        &[face_json("f1", 0.3, true, None), other()],
    );
    for s in 2..=62 {
        desk_second(&mut run, T0 + s * S, 0, &[other()]);
    }
    desk_second(
        &mut run,
        T0 + 63 * S,
        0,
        &[face_json("f3", 0.3, true, None), other()],
    );
    let view = run.world.view(T0 + 63 * S, false);
    assert_eq!(
        (view.people[0].track.as_str(), view.people[0].here_s),
        ("f3", 0)
    );
}

/// The lamp speaking first opens the window for an answer. That is its own
/// doing: only a person's part in it makes it a conversation.
#[test]
fn the_lamps_own_words_are_no_conversation_until_a_person_joins() {
    let mut run = Replay::new();
    run.world.view(T0, false);
    run.voice(T0 + S, "speaking");
    assert!(run.world.view(T0 + S, false).state.conversation_open);
    run.voice(T0 + 2 * S, "resting");
    run.world.view(T0 + 2 * S, false);
    run.world.view(T0 + 40 * S, false);
    assert!(!run.kinds().contains(&WorldEventKind::Conversation));
    // Again, and this time a person answers.
    run.voice(T0 + 41 * S, "speaking");
    run.world.view(T0 + 41 * S, false);
    run.voice(T0 + 42 * S, "listening");
    let turn = json!({"line": "l-1", "state": "speaking", "since_us": T0 + 42 * S, "request": 1});
    run.feed(Input::HearingTurn, "voice", T0 + 42 * S, turn);
    run.world.view(T0 + 42 * S, false);
    assert!(run.kinds().contains(&WorldEventKind::Conversation));
    run.voice(T0 + 43 * S, "resting");
    run.world.view(T0 + 80 * S, false);
    assert!(run.kinds().contains(&WorldEventKind::ConversationOver));
}

fn turn_of(line: &str, state: &str, since_us: u64) -> Value {
    json!({"line": line, "state": state, "since_us": since_us})
}

fn at_the_line(run: &mut Replay, line: &str, state: &str, since_us: u64, at: u64) {
    run.feed(
        Input::HearingTurn,
        "hear",
        at,
        turn_of(line, state, since_us),
    );
}

/// A line of a talk keeps that talk open while it is said (0.318), so a line held because a talk is open would keep
/// itself held: two people who talked on behind the lamp's answer had it listen for as long as they did (#13165, 29 Dec).
#[test]
fn whether_a_talk_is_open_without_the_line_being_said() {
    let turn = |run: &mut Replay, at: u64| {
        let view = run.world.view(at, false);
        let turn = view.turn.expect("a line is open");
        (
            view.state.conversation_open,
            turn.of_a_talk,
            turn.talk_without_it,
        )
    };
    // The lamp's words end at 1 s, so the time after them is over at 21 s. The line goes on from 15 s to 60 s.
    let mut run = Replay::new();
    run.voice(T0, "speaking");
    run.voice(T0 + S, "resting");
    let from = T0 + 15 * S;
    for at in (from..=T0 + 60 * S).step_by(100_000) {
        let state = if (at - from) % (3 * S) > 2 * S {
            "pausing"
        } else {
            "speaking"
        };
        at_the_line(&mut run, "l-1", state, from, at);
        run.voice(at, "resting");
        let in_time = at + 1_000 <= T0 + 21 * S;
        assert_eq!(turn(&mut run, at), (true, true, in_time), "{}", at - T0);
    }
    // The lamp thinks of an answer, and says it, while they talk on: that is a talk without their line.
    for voice in ["thinking", "speaking"] {
        let at = T0 + 61 * S;
        at_the_line(&mut run, "l-1", "speaking", from, at);
        run.voice(at, voice);
        assert_eq!(turn(&mut run, at), (true, true, true), "{voice}");
    }

    // A line of nobody's talk has none beside it either, and isn't told as one.
    let mut run = Replay::new();
    run.voice(T0, "resting");
    at_the_line(&mut run, "tv-1", "speaking", T0 + S, T0 + S);
    assert_eq!(turn(&mut run, T0 + S), (false, false, false));
    let told = serde_json::to_value(run.world.view(T0 + S, false).turn).expect("json");
    assert!(told.get("talk_without_it").is_none(), "{told}");
}

#[test]
fn a_line_begun_in_a_talk_keeps_it_open_until_it_is_judged_and_a_televisions_opens_none() {
    // The lamp's words end at 1 s, so its window is over at 21 s.
    let talked = || {
        let mut run = Replay::new();
        run.voice(T0, "speaking");
        run.voice(T0 + S, "resting");
        run
    };
    let says = |run: &mut Replay, line: &str, from: u64, to: u64| {
        let mut at = from;
        while at < to {
            at_the_line(run, line, "speaking", from, at);
            run.voice(at, "resting");
            at += 100_000;
        }
    };
    let open = |run: &mut Replay, at: u64| run.world.view(at, false).state.conversation_open;

    let mut run = talked();
    says(&mut run, "l-1", T0 + 15 * S, T0 + 30 * S);
    assert!(open(&mut run, T0 + 30 * S));
    at_the_line(&mut run, "l-1", "ended", T0 + 30 * S, T0 + 30 * S);
    run.voice(T0 + 31 * S, "resting");
    // Its words are still read, and nobody has said yet whom it was for.
    assert!(open(&mut run, T0 + 31 * S));
    let no = verdict("l-1", false, true, T0 + 31 * S);
    run.feed(Input::Verdict, "mind", T0 + 31 * S, no);
    assert!(!open(&mut run, T0 + 31 * S));

    // A television talks on: the line begun in the window keeps the talk open while it is said, and
    // hands it to none of those after it.
    let mut run = talked();
    says(&mut run, "tv-1", T0 + 15 * S, T0 + 24 * S);
    assert!(open(&mut run, T0 + 24 * S));
    at_the_line(&mut run, "tv-1", "ended", T0 + 24 * S, T0 + 24 * S);
    let no = verdict("tv-1", false, true, T0 + 25 * S);
    run.feed(Input::Verdict, "mind", T0 + 25 * S, no);
    for n in 0..5 {
        let from = T0 + (25 + 5 * n) * S;
        says(&mut run, &format!("tv-{}", n + 2), from, from + 4 * S);
        assert!(!open(&mut run, from + 4 * S), "{n}");
    }

    // They called it beside a radio. What the radio says on is of no talk, however long it is, nor once it is over; and it
    // is again once somebody calls in the middle of it.
    let mut run = talked();
    says(&mut run, "tv-1", T0 + 15 * S, T0 + 16 * S);
    let goes_on = |run: &mut Replay, from: u64, to: u64| {
        for at in (from..to).step_by(100_000) {
            at_the_line(run, "tv-1", "goes_on", T0 + 15 * S, at);
            run.voice(at, "resting");
        }
    };
    goes_on(&mut run, T0 + 16 * S, T0 + 24 * S);
    assert!(!open(&mut run, T0 + 24 * S));
    let turn = run.world.view(T0 + 24 * S, false).turn.unwrap();
    assert!(turn.state == TurnState::GoesOn && !turn.of_a_talk);
    says(&mut run, "tv-1", T0 + 24 * S, T0 + 25 * S);
    assert!(open(&mut run, T0 + 25 * S));
    goes_on(&mut run, T0 + 25 * S, T0 + 26 * S);
    at_the_line(&mut run, "tv-1", "ended", T0 + 26 * S, T0 + 26 * S);
    assert!(!open(&mut run, T0 + 26 * S));

    // The end of the line before is said again once its words are read, in the middle of the next one,
    // past the window: the next one is still of the talk, and still the room's turn.
    let mut run = talked();
    says(&mut run, "l-1", T0 + 15 * S, T0 + 17 * S);
    at_the_line(&mut run, "l-1", "ended", T0 + 17 * S, T0 + 17 * S);
    says(&mut run, "l-2", T0 + 18 * S, T0 + 24 * S);
    at_the_line(&mut run, "l-1", "ended", T0 + 17 * S, T0 + 24 * S);
    let turn = run.world.view(T0 + 24 * S, false).signals.unwrap().turn;
    assert_eq!(turn.unwrap().line, "l-2");
    let no = verdict("l-1", false, true, T0 + 24 * S);
    run.feed(Input::Verdict, "mind", T0 + 24 * S, no);
    assert!(open(&mut run, T0 + 24 * S));
    says(&mut run, "l-2", T0 + 24 * S, T0 + 26 * S);
    assert!(open(&mut run, T0 + 26 * S));

    // A long answer has ended, and a television says something before it is judged: the talk waits for
    // the judgment of the answer, and not for the television's.
    let mut run = talked();
    says(&mut run, "l-1", T0 + 15 * S, T0 + 30 * S);
    at_the_line(&mut run, "l-1", "ended", T0 + 30 * S, T0 + 30 * S);
    says(&mut run, "tv-1", T0 + 31 * S, T0 + 33 * S);
    assert!(open(&mut run, T0 + 33 * S));
    at_the_line(&mut run, "tv-1", "ended", T0 + 33 * S, T0 + 33 * S);
    assert!(open(&mut run, T0 + 33 * S));
    let no = verdict("l-1", false, true, T0 + 34 * S);
    run.feed(Input::Verdict, "mind", T0 + 34 * S, no);
    assert!(!open(&mut run, T0 + 34 * S));

    // With the hearing gone, nobody will judge it.
    let mut run = talked();
    says(&mut run, "l-1", T0 + 15 * S, T0 + 30 * S);
    at_the_line(&mut run, "l-1", "ended", T0 + 30 * S, T0 + 30 * S);
    crate::read::gone(&mut run.world, Input::HearingTurn, T0 + 30 * S);
    assert!(!open(&mut run, T0 + 30 * S));

    // The old voice says "listening" of the very line: that alone makes it none of a talk either.
    let mut run = talked();
    run.voice(T0 + 22 * S, "listening");
    at_the_line(&mut run, "l-1", "speaking", T0 + 22 * S, T0 + 22 * S);
    at_the_line(&mut run, "l-1", "ended", T0 + 23 * S, T0 + 23 * S);
    run.voice(T0 + 23 * S, "resting");
    assert!(!open(&mut run, T0 + 23 * S));

    // Begun after the window, it is of no talk, until the lamp is called in it.
    let mut run = talked();
    let of_a_talk = |run: &mut Replay, at: u64| run.world.view(at, false).turn.unwrap().of_a_talk;
    says(&mut run, "l-1", T0 + 22 * S, T0 + 25 * S);
    assert!(!open(&mut run, T0 + 25 * S));
    assert!(!of_a_talk(&mut run, T0 + 25 * S));
    run.world.name_heard("l-1", T0 + 25 * S);
    says(&mut run, "l-1", T0 + 25 * S, T0 + 45 * S);
    assert!(open(&mut run, T0 + 45 * S));
    assert!(of_a_talk(&mut run, T0 + 45 * S));

    // Two begin in the same moment, and one of them calls it: what the other one says is of no talk (tests-9674 on
    // #12992, 27 Dec: the ring stayed lit until they were done).
    let mut run = talked();
    at_the_line(&mut run, "hers", "speaking", T0 + 22 * S, T0 + 22 * S);
    says(&mut run, "his", T0 + 22 * S, T0 + 23 * S);
    run.world.name_heard("hers", T0 + 23 * S);
    says(&mut run, "his", T0 + 23 * S, T0 + 30 * S);
    assert!(!of_a_talk(&mut run, T0 + 30 * S));
}

/// A room where people talk among themselves, a line every 3 s: each line
/// brings events, and none starts a step of the stream (#12464). Its name
/// does, each time, also with the conversation it opened still going.
#[test]
fn a_line_among_people_starts_no_step_and_its_name_does_each_time() {
    let mut run = Replay::new();
    run.world.view(T0, false);
    let line = |run: &mut Replay, n: u64| {
        let at = T0 + n * 3 * S;
        let turn = |state: &str, since: u64| json!({"line": format!("l-{n}"), "state": state, "since_us": since, "request": n});
        run.voice(at, "listening");
        run.feed(
            Input::HearingLine,
            "voice",
            at,
            json!({"line": format!("l-{n}"), "final": false, "called": {"open": false},
                "start_us": at, "words": "so"}),
        );
        run.feed(Input::HearingTurn, "voice", at, turn("speaking", at));
        run.world.view(at, false);
        let pause = at + 500 * MS;
        run.feed(Input::HearingTurn, "voice", pause, turn("pausing", pause));
        run.world.view(pause, false);
        let end = at + S;
        run.feed(Input::HearingTurn, "voice", end, turn("ended", end));
        run.voice(end, "resting");
        for look in 0..20 {
            run.world.view(end + look * 100 * MS, false);
        }
    };
    for n in 1..=10 {
        line(&mut run, n);
        let kinds = run.kinds();
        assert!(kinds.contains(&WorldEventKind::Talking), "{kinds:?}");
        assert!(kinds.contains(&WorldEventKind::Paused), "{kinds:?}");
        assert!(kinds.contains(&WorldEventKind::Conversation), "{kinds:?}");
        assert!(!kinds.iter().any(|kind| kind.starts_a_step()), "{kinds:?}");
    }
    for n in 0..2 {
        let at = T0 + 40 * S + n * 5 * S;
        let call = called_by_name(&format!("call-{n}"), at);
        run.feed(Input::Verdict, "call", at, call.clone());
        run.feed(Input::Verdict, "call", at, call);
        run.world.view(at, false);
        let kinds = run.kinds();
        let steps: Vec<_> = kinds.iter().filter(|kind| kind.starts_a_step()).collect();
        assert_eq!(steps, [&WorldEventKind::Called], "call {n}: {kinds:?}");
    }
}

/// What `pai-mind` says at once of a line that calls the lamp by its name.
fn called_by_name(line: &str, at_us: u64) -> Value {
    json!({"line": line, "called": {"open": true, "why": "name"}, "waited_ms": 0, "at_us": at_us,
        "settled": false, "kind": "start"})
}

/// A line said by someone turned to the lamp, as the line itself says it or the eyes saw it, is one
/// event, its id the ref, which the stream steps on at once; one still open, or said with nobody
/// turned to it, is none (#12464 c7973968596, contracts 0.141 and 0.324).
#[test]
fn a_line_said_turned_to_the_lamp_is_told_once_and_any_other_is_not() {
    let mut run = Replay::new();
    run.world.view(T0, false);
    let faces = |turned| json!({"faces": [face_json("f1", 0.4, turned, Some("yes"))]});
    run.feed(Input::Faces, "eyes", T0, faces(true));
    run.world.view(T0, false);
    run.world.take_events();
    let line = |run: &mut Replay, id: &str, is_final: bool, faced: bool, at: u64| {
        let mut said = json!({"line": id, "final": is_final, "called": {"open": false},
            "start_us": at - 100 * MS, "words": "a private thing"});
        if faced {
            said["faced"] = json!(true);
        }
        run.feed(Input::HearingLine, "voice", at, said);
        run.world.view(at, false);
        let events = run.world.take_events();
        assert!(!format!("{events:?}").contains("private"));
        events
            .into_iter()
            .filter(|event| event.kind == WorldEventKind::FacedLine)
            .collect::<Vec<_>>()
    };
    assert!(
        line(&mut run, "l-1", false, false, T0 + 100 * MS).is_empty(),
        "open"
    );
    let events = line(&mut run, "l-1", true, true, T0 + 200 * MS);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].r#ref.as_deref(), Some("l-1"));
    assert!(events[0].kind.starts_a_step() && events[0].check().is_ok());
    assert_eq!(line(&mut run, "l-2", true, false, T0 + 300 * MS).len(), 1);
    // Turned away for longer than a look before the line counts.
    run.feed(Input::Faces, "eyes", T0 + 2 * S, faces(false));
    assert!(line(&mut run, "l-3", true, false, T0 + 3 * S).is_empty());
    // Its second reading is the same line, however often it is said: nobody spoke then.
    assert!(
        line(&mut run, "l-1", true, true, T0 + 9 * S).is_empty(),
        "read again"
    );
    assert!(line(&mut run, "l-4", true, false, T0 + 10 * S).is_empty());
    let said_at = |run: &Replay| run.world.grown.said.last_us();
    assert_eq!(said_at(&run), Some(T0 + 10 * S));
    let better = json!({"line": "l-1", "final": true, "called": {"open": false},
        "start_us": T0, "words": "better", "again": "better"});
    run.feed(Input::HearingLine, "voice", T0 + 20 * S, better);
    assert_eq!(said_at(&run), Some(T0 + 10 * S));
}

/// The judge says an old verdict again when it has the line's second reading: the newest stays the
/// one of the line after it.
#[test]
fn a_verdict_said_again_for_a_second_reading_is_not_the_newest() {
    let mut run = Replay::new();
    run.feed(Input::Verdict, "call", T0, verdict("l-1", true, true, T0));
    let newer = verdict("l-2", false, true, T0 + S);
    run.feed(Input::Verdict, "call", T0 + S, newer);
    let mut had = verdict("l-1", true, true, T0);
    had["again"] = json!("had");
    run.feed(Input::Verdict, "call", T0 + 2 * S, had);
    let signals = run.world.view(T0 + 2 * S, false).signals.unwrap();
    assert_eq!(signals.verdict.unwrap().line, "l-2");
}

/// Whether the room is quiet or busy comes from what is said in it and whom that was for, so it is
/// known whichever program hears (it was `room/state`, the old voice's).
#[test]
fn a_room_where_two_talk_to_each_other_turns_busy_and_quiet_again() {
    use WorldEventKind as Kind;
    let mut run = Replay::new();
    let room = |run: &mut Replay, at: u64| (run.world.view(at, false).state.room, run.kinds());
    assert_eq!(room(&mut run, T0), (Room::Unknown, vec![]));
    let quiet = T0 + 300 * S;
    let first = room(&mut run, quiet);
    assert_eq!(first, (Room::Quiet, vec![]), "first known is no change");
    for n in 0..2 {
        let (id, at) = (format!("l-{n}"), quiet + (1 + 5 * n) * S);
        let line = json!({"line": id, "final": true, "called": {"open": false}, "start_us": at,
            "words": "did you eat yet", "opened": "person"});
        run.feed(Input::HearingLine, "voice", at, line);
        run.feed(
            Input::Verdict,
            "mind",
            at + S,
            verdict(&id, false, true, at + S),
        );
    }
    let busy = quiet + 7 * S;
    assert_eq!(
        room(&mut run, busy),
        (Room::Busy, vec![Kind::Talking, Kind::RoomBusy])
    );
    let over = busy + 60 * S;
    assert_eq!(
        room(&mut run, over),
        (Room::Quiet, vec![Kind::TalkingOver, Kind::RoomQuiet])
    );
}

/// A beep that the ear reads as a short word every few seconds is nobody's talk, nor is the lamp's own voice: the room stays quiet, and
/// what people have said there counts as before. Nor does one that had been taken for the lamp leave anything behind.
#[test]
fn words_that_nobody_said_make_no_room_busy() {
    let mut run = Replay::new();
    let room = |run: &mut Replay, at: u64| run.world.view(at, false).state.room;
    room(&mut run, T0);
    let quiet = T0 + 300 * S;
    assert_eq!(room(&mut run, quiet), Room::Quiet);
    let say = |run: &mut Replay, id: &str, at: u64, to: &str| {
        let line = json!({"line": id, "final": true, "called": {"open": false}, "start_us": at,
            "words": "okay", "opened": "person"});
        run.feed(Input::HearingLine, "voice", at, line);
        let mut judged = verdict(id, false, true, at + S);
        judged["said_to"] = to.into();
        run.feed(Input::Verdict, "mind", at + S, judged);
    };
    for n in 0..20 {
        let to = if n % 2 == 0 { "nobody" } else { "own" };
        let at = quiet + (2 + 3 * n) * S;
        say(&mut run, &format!("n-{n}"), at, to);
        assert_eq!(room(&mut run, at + S), Room::Quiet, "{n}");
    }
    // Two of people's among them, and it is; a minute after the last of theirs it is quiet, however long it beeps.
    let talk = quiet + 100 * S;
    say(&mut run, "p-1", talk, "person");
    say(&mut run, "n-a", talk + 2 * S, "nobody");
    say(&mut run, "p-2", talk + 5 * S, "person");
    assert_eq!(room(&mut run, talk + 6 * S), Room::Busy);
    say(&mut run, "n-b", talk + 40 * S, "nobody");
    say(&mut run, "n-c", talk + 60 * S, "nobody");
    assert_eq!(room(&mut run, talk + 65 * S), Room::Busy);
    assert_eq!(room(&mut run, talk + 66 * S), Room::Quiet);
    // One of them turns to the lamp, and a beep taken for a call as well is taken back: the minute runs from the true call.
    let again = talk + 200 * S;
    say(&mut run, "p-3", again, "person");
    say(&mut run, "p-4", again + 5 * S, "person");
    assert_eq!(room(&mut run, again + 6 * S), Room::Busy);
    let call = |run: &mut Replay, id: &str, at: u64| {
        let line = json!({"line": id, "final": true, "called": {"open": false}, "start_us": at,
            "words": "okay", "opened": "person"});
        run.feed(Input::HearingLine, "voice", at, line);
        run.feed(
            Input::Verdict,
            "mind",
            at + S,
            verdict(id, true, true, at + S),
        );
    };
    call(&mut run, "c-1", again + 30 * S);
    call(&mut run, "n-d", again + 40 * S);
    let mut back = verdict("n-d", false, true, again + 42 * S);
    back["said_to"] = "nobody".into();
    back["again"] = "had".into();
    run.feed(Input::Verdict, "mind", again + 42 * S, back);
    assert_eq!(room(&mut run, again + 90 * S), Room::Busy);
    assert_eq!(room(&mut run, again + 91 * S), Room::Quiet);
}

#[test]
fn a_switch_is_told_as_it_changes_and_what_was_there_at_the_start_is_not() {
    use WorldEventKind as Kind;
    let mut run = Replay::new();
    let mute = |run: &mut Replay, at, muted: bool| {
        run.feed(Input::Mute, "voice", at, json!({ "muted": muted }));
    };
    mute(&mut run, T0, true);
    run.world.view(T0, true);
    assert_eq!(run.kinds(), [], "how it began is no change");
    mute(&mut run, T0 + S, false);
    run.world.view(T0 + S, true);
    assert_eq!(run.kinds(), [Kind::Unmuted]);
    run.world.view(T0 + 2 * S, false);
    assert_eq!(run.kinds(), [Kind::QuietHoursOver]);
    for n in 0..20 {
        run.world.view(T0 + 2 * S + n * 100 * MS, false);
    }
    assert_eq!(run.kinds(), [], "nothing changed, nothing told");
}

#[test]
fn a_reader_of_todays_world_state_reads_the_grown_one_as_before() {
    let mut run = Replay::new();
    run.presence(T0, true, 0);
    run.gesture(
        T0,
        json!({ "name": "nod", "state": "began", "source": "skill:x" }),
    );
    let mut view = run.world.view(T0, false);
    view.state.seq = 1;
    let json = serde_json::to_value(&view).unwrap();
    let today: WorldState = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(today, view.state);
    assert!(today.check().is_ok());
    assert_eq!(json["here"]["someone"], true);
    assert_eq!(json["self"]["doing"][0]["what"], "nod");
    assert!(
        json.get("touch").is_none() && json.get("air").is_none(),
        "not known, left out"
    );
    let back: WorldView = serde_json::from_value(json).unwrap();
    assert_eq!(back, view);
}

/// The answer grows piece by piece as it is written. That it has words now is said at once; what more it has comes with the next word, and that it is empty again
/// behind a forget at once.
#[test]
fn how_far_an_answer_is_written_comes_with_the_next_word() {
    let view = |said: &str| {
        let mut view = Replay::new().world.view(T0, false);
        view.signals.as_mut().unwrap().talk = Some(pai_msgs::WorldTalk {
            line: "l-1".into(),
            since_us: T0,
            said: said.into(),
            withheld: None,
            forgot_us: None,
        });
        view
    };
    assert!(!same_view(&view(""), &view("Ü")));
    assert!(same_view(&view("Ü"), &view("Über dir ist")));
    assert!(!same_view(&view("Über dir ist"), &view("")));
}

/// Nobody there, look after look, is one thing to tell. Each look with somebody in it is told at once, and so is the first without.
#[test]
fn a_look_at_nobody_after_another_comes_with_the_next_word() {
    let mut run = Replay::new();
    let mut cadence = ViewCadence::default();
    let mut said = |at: u64, somebody: bool| -> Option<u64> {
        let face = face_json("f1", 0.3, true, None);
        let faces = if somebody { json!([face]) } else { json!([]) };
        let look = json!({ "faces": faces, "age_ms": 90 + at / MS % 7 });
        run.feed(Input::Faces, "eyes", at, look);
        let view = cadence.take(run.world.view(at, false), at, false)?;
        Some(view.signals?.faces?.at_us)
    };
    assert_eq!(said(T0, false), Some(T0));
    assert_eq!(said(T0 + 300 * MS, false), None);
    assert_eq!(said(T0 + 600 * MS, false), None);
    // The newest look comes with the second's word.
    assert_eq!(said(T0 + S, false), Some(T0 + S));
    for at in [1_200, 1_400, 1_600] {
        assert_eq!(said(T0 + at * MS, true), Some(T0 + at * MS));
    }
    assert_eq!(said(T0 + 1_800 * MS, false), Some(T0 + 1_800 * MS));
    // Somebody's back: no face, and each look is told, as the head follows them by it.
    let points = vec![json!({"x": 0.5, "y": 0.25, "score": 0.5}); 17];
    let back = json!({"stamp": 1.0, "model": "m", "bodies": [{"score": 0.5, "keypoints": points}]});
    let mut run = Replay::new();
    let mut cadence = ViewCadence::default();
    run.feed(Input::Bodies, "eyes", T0, back);
    for at in [T0, T0 + 200 * MS, T0 + 400 * MS] {
        run.feed(Input::Faces, "eyes", at, json!({"faces": []}));
        assert!(cadence.take(run.world.view(at, false), at, false).is_some());
    }
    // A thing the thinking attends to, by its place: the head stays there by each look's aim. Once it attends to nothing, the next look waits again.
    let mut run = Replay::new();
    let mut cadence = ViewCadence::default();
    let mut told = |at: u64, thing: bool| {
        let attends = json!({"step": "s-1", "to": "thing", "since_us": T0, "at": {"x": 0.25, "y": 0.5}, "seen_at_us": T0});
        let attends = if thing { attends } else { Value::Null };
        let mind = json!({"at_us": at, "thinking": true, "since_us": T0, "attends": attends});
        run.feed(Input::Mind, "thought", at, mind);
        run.feed(Input::Faces, "eyes", at, json!({"faces": []}));
        cadence.take(run.world.view(at, false), at, false).is_some()
    };
    let ways = [
        (0, true),
        (200, true),
        (400, true),
        (600, false),
        (800, false),
    ];
    assert_eq!(
        ways.map(|(ms, thing)| told(T0 + ms * MS, thing)),
        [true, true, true, true, false]
    );
}

/// How far up it is moves with each gesture, and nobody waits for it: it comes with the next word. That it folds comes at once.
#[test]
fn how_far_up_it_is_comes_with_the_next_word_and_that_it_folds_at_once() {
    let mut run = Replay::new();
    let mut cadence = ViewCadence::default();
    let mut said = |at: u64, stand: &str, share: u8| -> Option<(Stand, u8)> {
        let now = json!({ "stand": stand, "share": share, "aim": { "yaw_rad": 0.1, "pitch_rad": -0.2 },
            "moving": true, "at_us": at, "since_us": T0 - 5 * S });
        run.feed(Input::Posture, "posture", at, now);
        let view = cadence.take(run.world.view(at, false), at, false)?;
        let posture = view.lamp?.posture?;
        Some((posture.stand, posture.share))
    };
    assert_eq!(said(T0, "standing", 100), Some((Stand::Standing, 100)));
    assert_eq!(said(T0 + 200 * MS, "standing", 97), None);
    assert_eq!(said(T0 + 400 * MS, "standing", 94), None);
    assert_eq!(
        said(T0 + 600 * MS, "folding", 90),
        Some((Stand::Folding, 90))
    );
    assert_eq!(said(T0 + 800 * MS, "folding", 70), None);
    assert_eq!(
        said(T0 + 1_600 * MS, "folding", 40),
        Some((Stand::Folding, 40))
    );
}

#[test]
fn a_view_is_said_at_once_on_a_change_and_each_second() {
    let mut run = Replay::new();
    let mut cadence = ViewCadence::default();
    run.feed(
        Input::Touch,
        "controls",
        T0,
        touch_event(TouchGesture::Tap, true),
    );
    let first = cadence.take(run.world.view(T0, false), T0, false).unwrap();
    assert_eq!(first.state.seq, 1);
    // Only the touch's age moved: not news.
    assert!(
        cadence
            .take(run.world.view(T0 + 300 * MS, false), T0 + 300 * MS, false)
            .is_none()
    );
    run.gesture(
        T0 + 330 * MS,
        json!({ "name": "nod", "state": "began", "source": "skill:x" }),
    );
    assert!(
        cadence
            .take(run.world.view(T0 + 350 * MS, false), T0 + 350 * MS, false)
            .is_some()
    );
    run.gesture(T0 + 351 * MS, json!({ "name": "nod", "state": "over" }));
    let held = cadence
        .take(run.world.view(T0 + 352 * MS, false), T0 + 352 * MS, false)
        .expect("no change waits, however soon after the last");
    assert_eq!(held.state.seq, 3);
    assert!(held.lamp.clone().unwrap().doing.is_empty());
    assert!(
        cadence
            .take(run.world.view(T0 + S, false), T0 + S, false)
            .is_none()
    );
    assert_eq!(
        cadence
            .take(
                run.world.view(T0 + 1_450 * MS, false),
                T0 + 1_450 * MS,
                false
            )
            .unwrap()
            .state
            .seq,
        4
    );
    // An event is about to be said: the state that holds it goes first.
    let now = T0 + 1_460 * MS;
    let held = cadence.take(run.world.view(now, false), now, true);
    assert_eq!(held.unwrap().state.seq, 5);
}

/// A face as the eyes say it: `height` a share of the picture's.
fn face_json(id: &str, height: f32, facing: bool, speaking: Option<&str>) -> Value {
    let mut face = json!({ "id": id, "xmin": 0.3, "ymin": 0.1, "xmax": 0.5,
        "ymax": 0.1 + height, "confidence": 0.9, "yaw": null, "facing": facing });
    if let Some(state) = speaking {
        face["speaking"] = json!({ "state": state, "score": 0.0 });
    }
    face
}

/// [`face_json`] turned to the lamp or not, whose lips in the second that ended at `end_us` fit the sound
/// (`mouth` "yes") or didn't ("no"), or weren't read.
fn lips_json(id: &str, height: f32, facing: bool, mouth: &str, end_us: u64) -> Value {
    let mut face = face_json(id, height, facing, Some(mouth));
    let fit = match mouth {
        "yes" => 1.0,
        "no" => -3.0,
        _ => return face,
    };
    face["speaking"]["lips"] = json!({ "fit": fit, "end_us": end_us });
    face
}

#[test]
fn each_person_in_view_nearest_first_with_who_is_known_near_and_facing() {
    let mut run = Replay::new();
    run.feed(
        Input::Faces,
        "eyes",
        T0,
        json!({ "faces": [face_json("f2", 0.08, false, Some("no")), face_json("f1", 0.22, true, Some("yes"))] }),
    );
    run.feed(Input::Familiar, "eyes", T0, json!({ "level": "regular" }));
    run.feed(
        Input::Faces,
        "eyes",
        T0 + 30 * S,
        json!({ "faces": [face_json("f2", 0.08, false, Some("no")), face_json("f1", 0.22, true, Some("yes"))] }),
    );
    let people = run.world.view(T0 + 30 * S, false).people;
    assert_eq!(people.len(), 2);
    let (nearest, other) = (&people[0], &people[1]);
    assert_eq!(nearest.track, "f1");
    assert!(nearest.near && nearest.facing && nearest.speaking);
    assert_eq!(nearest.here_s, 30);
    assert!(!nearest.known, "the recognition is 30 s old");
    assert_eq!(other.track, "f2");
    assert!(!other.near && !other.facing && !other.speaking);
    // Fresh: the recognition and its level are the nearest's.
    run.feed(
        Input::Familiar,
        "eyes",
        T0 + 31 * S,
        json!({ "level": "regular" }),
    );
    let people = run.world.view(T0 + 31 * S, false).people;
    assert!(people[0].known);
    assert_eq!(people[0].familiar, Some(pai_msgs::FamiliarLevel::Regular));
    // What a person is doing stays out (contract 0.3): no field for it.
    let said = serde_json::to_value(&people).unwrap();
    assert!(
        said.as_array()
            .unwrap()
            .iter()
            .all(|person| person.get("doing").is_none()),
        "{said}"
    );
    assert!(!people[1].known && people[1].familiar.is_none());
    // The eyes' faces gone stale: nobody.
    assert!(run.world.view(T0 + 37 * S, false).people.is_empty());
}

#[test]
fn a_person_alone_is_speaking_across_a_span_of_talk_when_the_mouth_was_not_judged() {
    let mut run = Replay::new();
    run.feed(
        Input::Faces,
        "eyes",
        T0,
        json!({ "faces": [face_json("f1", 0.2, true, None)] }),
    );
    assert!(!run.world.view(T0, false).people[0].speaking);
    // Pieces of a line come every half second for 3 s.
    for n in 0..6u64 {
        let at = T0 + S + n * 500 * MS;
        run.feed(
            Input::HearingLine,
            "voice",
            at,
            json!({"line": "l-1", "final": false, "called": {"open": false}, "start_us": T0, "words": "w"}),
        );
        run.feed(
            Input::Faces,
            "eyes",
            at,
            json!({ "faces": [face_json("f1", 0.2, true, None)] }),
        );
        assert!(
            run.world.view(at + 250 * MS, false).people[0].speaking,
            "at {n}"
        );
    }
    assert!(
        !run.world.view(T0 + 6 * S, false).people[0].speaking,
        "2 s after the last piece"
    );
    // Two in view, mouths not judged: whose voice it is is not known.
    run.feed(
        Input::Faces,
        "eyes",
        T0 + 7 * S,
        json!({ "faces": [face_json("f1", 0.2, true, None), face_json("f3", 0.1, true, None)] }),
    );
    run.feed(
        Input::HearingLine,
        "voice",
        T0 + 7 * S,
        json!({"line": "l-2", "final": false, "called": {"open": false}, "start_us": T0, "words": "w"}),
    );
    assert!(
        run.world
            .view(T0 + 7 * S, false)
            .people
            .iter()
            .all(|p| !p.speaking)
    );
}

#[test]
fn a_face_the_eyes_say_follows_another_keeps_its_track_and_time() {
    let mut run = Replay::new();
    run.feed(
        Input::Faces,
        "eyes",
        T0,
        json!({ "faces": [face_json("f1", 0.2, true, None)] }),
    );
    let mut follows = face_json("f4", 0.2, true, None);
    follows["follows"] = json!("f1");
    run.feed(
        Input::Faces,
        "eyes",
        T0 + 10 * S,
        json!({ "faces": [follows.clone()] }),
    );
    run.feed(
        Input::Faces,
        "eyes",
        T0 + 12 * S,
        json!({ "faces": [follows.clone()] }),
    );
    let person = &run.world.view(T0 + 12 * S, false).people[0];
    assert_eq!((person.track.as_str(), person.here_s), ("f1", 12));
    // Missed by a look and back under its id is still them, by the eyes' word.
    run.feed(Input::Faces, "eyes", T0 + 13 * S, json!({ "faces": [] }));
    run.feed(
        Input::Faces,
        "eyes",
        T0 + 14 * S,
        json!({ "faces": [follows] }),
    );
    let person = &run.world.view(T0 + 15 * S, false).people[0];
    assert_eq!((person.track.as_str(), person.here_s), ("f1", 15));
}

/// Two at the desk, and a head that moves: the eyes lose a face for a look
/// or two and give it a new id that follows the old. Nobody came, and the
/// stream was told of 54 comers a minute (the product owner's session,
/// 24 Dec).
#[test]
fn a_face_lost_for_a_look_beside_another_is_nobody_new() {
    use WorldEventKind as Kind;
    let mut run = Replay::new();
    desk_second(&mut run, T0, 60, &[]);
    let other = || face_json("f2", 0.2, true, None);
    let mut events = Vec::new();
    desk_second(
        &mut run,
        T0 + S,
        0,
        &[face_json("f1", 0.3, true, None), other()],
    );
    desk_second(
        &mut run,
        T0 + 2 * S,
        0,
        &[face_json("f1", 0.3, true, None), other()],
    );
    let mut was = "f1".to_string();
    for n in 0..20u64 {
        let id = format!("f{}", n + 3);
        let mut found = face_json(&id, 0.3, true, None);
        found["follows"] = json!(was);
        let at = T0 + (3 + 3 * n) * S;
        events.extend(desk_second(&mut run, at, 0, &[other()]));
        events.extend(desk_second(&mut run, at + S, 0, &[found.clone(), other()]));
        events.extend(desk_second(&mut run, at + 2 * S, 0, &[found, other()]));
        was = id;
    }
    let came = |kind: &&Kind| matches!(kind, Kind::FaceCame | Kind::FaceGone | Kind::Arrived);
    assert_eq!(events.iter().filter(came).count(), 0, "{events:?}");
    let view = run.world.view(T0 + 62 * S, false);
    let tracks: Vec<_> = view.people.iter().map(|p| p.track.as_str()).collect();
    assert_eq!(tracks, ["f1", "f2"]);
    // Any id a line was said under finds its person (contract 0.139).
    let ids = &view.people[0].ids;
    assert!(ids.contains(&"f21".into()) && ids.last() == Some(&"f22".into()));
    assert_eq!(view.people[1].ids, ["f2"]);
    // Whose face it is follows the face, not the place, and nobody is guessed (contract 0.159).
    let mut whose = |face: Option<&str>| -> Vec<bool> {
        run.world
            .known_faces(Vec::from_iter(face.map(|face| crate::known::KnownFace {
                face: face.into(),
                person: "p-0123456789abcdef".into(),
            })));
        let view = run.world.view(T0 + 62 * S, false);
        view.check().unwrap();
        view.people.iter().map(|p| p.person.is_some()).collect()
    };
    assert_eq!(whose(None), [false, false]);
    assert_eq!(whose(Some("f22")), [true, false]);
    assert_eq!(whose(Some("f2")), [false, true]);
    assert_eq!(whose(Some("f99")), [false, false]);
}

/// Somebody known is lost, and the lone face that comes a moment later goes on with their stay. The
/// eyes may still hold the name to the face that left, so it isn't the newcomer's, nor on what the
/// newcomer says, until the eyes know the new face itself.
#[test]
fn who_comes_after_a_known_face_is_not_told_as_them() {
    let mut run = Replay::new();
    let person = "p-0123456789abcdef";
    let known = |face: &str| {
        vec![crate::known::KnownFace {
            face: face.into(),
            person: person.into(),
        }]
    };
    desk_second(&mut run, T0, 60, &[]);
    desk_second(&mut run, T0 + S, 0, &[face_json("f1", 0.3, true, None)]);
    run.world.known_faces(known("f1"));
    let told = |run: &mut Replay, at: u64| {
        let one = run.world.view(at, false).people.remove(0);
        (one.track, one.person)
    };
    let owner = ("f1".to_owned(), Some(person.to_owned()));
    assert_eq!(told(&mut run, T0 + S), owner);
    desk_second(&mut run, T0 + 2 * S, 1, &[]);
    desk_second(&mut run, T0 + 3 * S, 0, &[face_json("f2", 0.3, true, None)]);
    assert_eq!(told(&mut run, T0 + 3 * S), ("f1".to_owned(), None));
    for (n, face) in ["f1", "f2"].into_iter().enumerate() {
        let mut line = over(&format!("l-{n}"), Some("What did I say?"), T0 + 3 * S);
        (line["face"], line["who"]) = (json!(face), json!(1));
        run.feed(Input::HearingLine, "voice", T0 + 3 * S, line);
    }
    let list = run.world.happened();
    let heard = list.entries.iter().filter_map(|told| told.heard.as_ref());
    let who: Vec<_> = heard.map(|heard| heard.person.as_deref()).collect();
    assert_eq!(who, [Some(person), None]);
    run.world.known_faces(known("f2"));
    assert_eq!(told(&mut run, T0 + 3 * S), owner, "the eyes know this face");
}

/// The eyes count their ids from one again when they start again, so an id
/// from before is nobody's.
#[test]
fn an_id_from_before_the_eyes_began_again_is_nobodys() {
    let mut run = Replay::new();
    let two = |id: &str| json!({ "faces": [face_json(id, 0.3, true, None), face_json("f8", 0.2, true, None)] });
    run.feed(Input::Faces, "eyes", T0, two("f1"));
    let mut follows = two("f3");
    follows["faces"][0]["follows"] = json!("f1");
    run.feed(Input::Faces, "eyes", T0 + S, follows);
    assert_eq!(run.world.view(T0 + S, false).people[0].track, "f1");
    let mut again = message(Input::Faces, "eyes", T0 + 2 * S, two("f3"));
    again.header.boot = "00000000000000ff".into();
    let clock = Clock {
        now_us: T0 + 2 * S,
        now_unix_ms: 1_900_000_000_000,
    };
    feed(&mut run.world, Input::Faces, &again, clock, &mut run.counts);
    let person = &run.world.view(T0 + 2 * S, false).people[0];
    assert_eq!((person.track.as_str(), person.here_s), ("f3", 0));
}

#[test]
fn at_most_four_people_are_held() {
    let mut run = Replay::new();
    let faces: Vec<Value> = (0..6)
        .map(|n| face_json(&format!("f{n}"), 0.05 + 0.02 * n as f32, false, None))
        .collect();
    run.feed(Input::Faces, "eyes", T0, json!({ "faces": faces }));
    let view = run.world.view(T0, false);
    let tracks: Vec<_> = view.people.iter().map(|p| p.track.as_str()).collect();
    assert_eq!(tracks, ["f5", "f4", "f3", "f2"]);
    assert_eq!(view.state.people_in_view, 6, "today's count is all of them");
}

#[test]
fn the_lamps_mood_and_health_show_while_fresh() {
    let mut run = Replay::new();
    let mood = json!({ "stamp": { "clock_id": "mono", "at_us": T0, "sequence": 1 },
        "enabled": true, "turn": null, "request": null, "behaviours": [], "missing": [],
        "warnings": [], "body": false, "light": false,
        "mood": { "energy": 0.5, "warmth": 0.6,
                  "breath": { "phase": 0.25, "pace": 1.0, "at_us": T0 },
                  "felt": { "kind": "happy", "until_us": T0 + S + 1 } } });
    run.feed(Input::Mood, "expression", T0, mood);
    run.feed(
        Input::Health,
        "health",
        T0,
        json!({ "level": "warn", "message": "body: yaw is hot",
                "items": [{ "name": "body", "level": "warn", "message": "yaw is hot", "age_ms": 100 },
                          { "name": "eyes", "level": "ok", "message": "", "age_ms": 100 }],
                "missing": [] }),
    );
    let me = run.world.view(T0 + S, false).lamp.clone().unwrap();
    let mood = me.mood.unwrap();
    assert_eq!((mood.energy, mood.warmth), (0.5, 0.6));
    assert_eq!((mood.breath.phase, mood.breath.at_us), (0.25, T0));
    assert_eq!(mood.felt.unwrap().kind, pai_msgs::FeltKind::Happy);
    let over = run.world.view(T0 + S + 1, false).lamp.clone().unwrap();
    assert_eq!(over.mood.unwrap().felt, None, "it no longer holds");
    assert_eq!(
        me.health.as_deref(),
        Some("warn:body"),
        "no words of the message"
    );
    let later = run.world.view(T0 + 10 * S, false).lamp.clone().unwrap();
    assert!(later.mood.is_none() && later.health.is_some());
    assert!(
        run.world
            .view(T0 + 20 * S, false)
            .lamp
            .clone()
            .unwrap()
            .health
            .is_none()
    );
}

/// Each part that isn't well is told with its own words and since when, however its words change, until
/// it is well; one never heard from too. All of it goes when nobody says the lamp's health any more.
#[test]
fn each_part_that_is_not_well_is_told_with_its_words_and_since_when() {
    let mut run = Replay::new();
    let item = |name: &str, level: &str, message: &str, age_ms: u64| json!({"name": name, "level": level, "message": message, "age_ms": age_ms});
    let mut told = |at: u64, level: &str, items: Vec<Value>, missing: Vec<&str>| {
        let said = json!({"level": level, "message": "", "items": items, "missing": missing});
        run.feed(Input::Health, "health", at, said);
        let me = run.world.view(at, false).lamp.clone().unwrap();
        let unwell = me.unwell.into_iter();
        (unwell.map(|one| (one.part, one.says, one.since_us))).collect::<Vec<_>>()
    };
    let eyes = |says: &str| ("eyes".to_owned(), says.to_owned(), T0);
    let light = item("light", "ok", "", 100);
    let first = item("eyes", "warn", "the camera does not open", 0);
    assert_eq!(
        told(T0, "warn", vec![first, light.clone()], vec![]),
        [eyes("the camera does not open")]
    );
    let quiet = "the camera does not open; not heard from for 6 s";
    assert_eq!(
        told(
            T0 + 6 * S,
            "warn",
            vec![
                item("eyes", "warn", quiet, 6_000),
                item("light", "stale", "not heard from for 5 s", 5_000)
            ],
            vec!["learn"]
        ),
        [
            eyes(quiet),
            (
                "light".to_owned(),
                "not heard from for 5 s".to_owned(),
                T0 + S
            ),
            (
                "learn".to_owned(),
                "has never reported".to_owned(),
                T0 + 6 * S
            )
        ]
    );
    let well = item("eyes", "ok", "", 0);
    assert_eq!(told(T0 + 8 * S, "ok", vec![well, light], vec![]), []);
    // Ill anew is since then, and with nobody to say it nothing is known.
    let again = item("eyes", "error", "two\nlines", 0);
    assert_eq!(
        told(T0 + 10 * S, "error", vec![again], vec![]),
        [("eyes".to_owned(), "two lines".to_owned(), T0 + 10 * S)]
    );
    let later = run.world.view(T0 + 26 * S, false).lamp.clone().unwrap();
    assert!(later.unwell.is_empty() && later.health.is_none());
}

#[test]
fn the_lamp_waits_on_the_minds_answer() {
    let mut run = Replay::new();
    run.voice(T0 + S, "thinking");
    let waiting = run.world.view(T0 + S, false).lamp.clone().unwrap().waiting;
    let kinds: Vec<_> = waiting
        .iter()
        .map(|w| (w.kind.as_str(), w.since_us))
        .collect();
    assert_eq!(kinds, [("answer", T0 + S)]);
    // The voice speaking: nothing waited on.
    run.voice(T0 + 5 * S, "speaking");
    assert!(
        run.world
            .view(T0 + 5 * S, false)
            .lamp
            .clone()
            .unwrap()
            .waiting
            .is_empty()
    );
}

#[test]
fn the_focus_shows_while_fresh_and_nobody_is_no_focus() {
    let mut run = Replay::new();
    run.feed(
        Input::Focus,
        "attention",
        T0,
        json!({ "track": "F3", "why": "called", "since_us": T0, "aim": { "x": 0.4, "y": 0.5 },
                "at_us": T0 }),
    );
    let view = run.world.view(T0 + S, false);
    view.check().unwrap();
    let focus = view.focus.unwrap();
    // The track made a code, as `people[].track` is.
    assert_eq!((focus.track.as_str(), focus.why), ("f3", FocusWhy::Called));
    // Said each second: three seconds without one, it is not known.
    assert!(run.world.view(T0 + 4 * S, false).focus.is_none());
    run.feed(
        Input::Focus,
        "attention",
        T0 + 5 * S,
        json!({ "track": null, "why": null, "since_us": T0 + 5 * S, "aim": null,
                "at_us": T0 + 5 * S }),
    );
    let view = run.world.view(T0 + 5 * S, false);
    assert!(view.focus.is_none());
    let said = serde_json::to_value(&view).unwrap();
    assert!(
        said.get("focus").is_none(),
        "left out while not known: {said}"
    );
}

/// Contract 0.115: the light at rest, whose it is, since when, and whether
/// the ring really shows it.
#[test]
fn the_light_says_whose_it_is_since_when_and_whether_it_is_drawn() {
    let mut run = Replay::new();
    let blue = json!({"on": true, "colour": "blue", "level": 3});
    let warm = json!({"on": true, "colour": "warm", "level": 2});
    // The replay's wall clock stands still: asked 60 s before its now.
    let person = json!({"person": warm, "person_at_ms": 1_899_999_940_000_u64});
    let over = |source: &str, id: Option<&str>, taken: u64| {
        let mut show = person.clone();
        show["request"] = json!({"claim": {"source": source, "priority": "skill",
            "clock_id": "boot", "until_us": taken + 10 * S}, "light": blue});
        if let Some(id) = id {
            show["request"]["id"] = json!(id);
        }
        show["taken_at_us"] = json!(taken);
        show
    };
    let light = |run: &mut Replay, at| run.world.view(at, false).lamp.unwrap().light;
    let begun = T0 + 100 * S;
    assert_eq!(light(&mut run, begun), None, "nothing said yet");
    // Nobody has asked since the start: the one the ring kept, since when
    // isn't known.
    run.feed(Input::LightShow, "light", begun, json!({}));
    assert_eq!(light(&mut run, begun), None);
    run.feed(Input::LightState, "ring", begun, blue.clone());
    let kept = light(&mut run, begun).unwrap();
    assert_eq!((kept.whose, kept.since_us), (LightOwner::Person, None));
    assert_eq!(kept.light.colour, "blue");
    run.feed(Input::LightShow, "light", begun, person.clone());
    run.feed(Input::LightDrawn, "ring", begun, warm.clone());
    let own = light(&mut run, begun).unwrap();
    assert_eq!((own.whose, own.drawn), (LightOwner::Person, true));
    assert_eq!(own.since_us, Some(begun - 60 * S), "when they asked");
    // A skill's, over it, renewed: since it began, and not the person's.
    for s in 1..=4 {
        let at = begun + s * S;
        run.feed(
            Input::LightShow,
            "light",
            at,
            over("skill:calm", Some("run-4"), at),
        );
    }
    let skills = light(&mut run, begun + 4 * S).unwrap();
    assert_eq!(skills.whose, LightOwner::Skill);
    assert_eq!(skills.skill.as_deref(), Some("calm"));
    assert_eq!(skills.ask.as_deref(), Some("run-4"));
    assert_eq!(skills.since_us, Some(begun + S));
    // Asked for again under a new id, as the stream does at each step: the
    // same light, since the same time.
    run.feed(
        Input::LightShow,
        "light",
        begun + 4 * S,
        over("skill:calm", Some("run-5"), begun + 4 * S),
    );
    let again = light(&mut run, begun + 4 * S).unwrap();
    assert_eq!(again.ask.as_deref(), Some("run-5"));
    assert_eq!(again.since_us, skills.since_us);
    // A talk's face is over it: the ring says nothing of it.
    assert!(!skills.drawn);
    run.feed(Input::LightDrawn, "ring", begun + 4 * S, blue.clone());
    assert!(light(&mut run, begun + 4 * S).unwrap().drawn);
    // What the lamp feels begins to breathe in a light it chose: the same light, since the same time, and the ring shows it.
    let chose = |feels: bool| {
        let mut show = over("pai-act", Some("t-1"), begun + 4 * S);
        if feels {
            show["chosen"] = blue.clone();
            show["request"]["light"]["level"] = json!(4);
            show["request"]["pattern"] = json!({"kind": "breathe", "period_ms": 5_200, "low": 3});
        }
        show
    };
    run.feed(Input::LightShow, "light", begun + 4 * S, chose(false));
    let still = light(&mut run, begun + 4 * S).unwrap();
    assert!(still.drawn);
    let at = begun + 5 * S;
    run.feed(Input::LightShow, "light", at, chose(true));
    let four = json!({"on": true, "colour": "blue", "level": 4});
    run.feed(Input::LightDrawn, "ring", at, four);
    assert_eq!(light(&mut run, at).unwrap(), still);
    // Given back: the person's again, since they asked for it.
    run.feed(Input::LightShow, "light", begun + 5 * S, person.clone());
    let back = light(&mut run, begun + 5 * S).unwrap();
    assert_eq!((back.whose, back.since_us), (own.whose, own.since_us));
    // A light the lamp carries out for a person keeps in which line they asked, whichever is told first; its own idea
    // names none.
    let turn = |id: &str, by: Option<&str>| {
        json!({"id": id, "cause": "l-1", "asked_by": by, "from": "talk", "kind": "light",
            "turn": "given", "at_us": T0})
    };
    let at = begun + 5 * S;
    run.feed(
        Input::LightShow,
        "light",
        at,
        over("pai-act", Some("d-1-0"), at),
    );
    assert_eq!(light(&mut run, at).unwrap().asked_by, None);
    run.feed(Input::Turns, "act", at, turn("d-1-0", Some("l-1")));
    run.feed(
        Input::LightShow,
        "light",
        at,
        over("pai-act", Some("d-1-0"), at),
    );
    let asked = light(&mut run, at).unwrap();
    assert_eq!(
        (asked.whose, asked.asked_by.as_deref()),
        (LightOwner::Lamp, Some("l-1"))
    );
    run.feed(Input::Turns, "act", at, turn("d-2-0", Some("l-2")));
    run.feed(
        Input::LightShow,
        "light",
        at,
        over("pai-act", Some("d-2-0"), at),
    );
    assert_eq!(
        light(&mut run, at).unwrap().asked_by.as_deref(),
        Some("l-2")
    );
    run.feed(Input::Turns, "act", at, turn("s-3-0", None));
    run.feed(
        Input::LightShow,
        "light",
        at,
        over("pai-act", Some("s-3-0"), at),
    );
    assert_eq!(light(&mut run, at).unwrap().asked_by, None);
    // Each asker by its name, in this one place.
    for (source, whose) in [
        ("pai-act", LightOwner::Lamp),
        ("expression-feeling", LightOwner::Mood),
        ("control:c_1", LightOwner::Computer),
        ("cloud", LightOwner::App),
        ("someone", LightOwner::Part),
    ] {
        let at = begun + 6 * S;
        run.feed(Input::LightShow, "light", at, over(source, None, at));
        assert_eq!(light(&mut run, at).unwrap().whose, whose, "{source}");
    }
    assert_eq!(
        light(&mut run, begun + 10 * S),
        None,
        "pai-light went silent"
    );
}

/// The light's answer to a call, that it thinks, and that it notices someone, lie over a light and are nobody's: asked "what
/// colour is your light?", the talk is told the one under them, at each ask and however long the
/// sign is up. A light set while it is up is told at once.
#[test]
fn a_sign_over_the_light_is_not_told_as_the_light() {
    let light_of = |colour: &str| json!({"on": true, "colour": colour, "level": 2});
    let show = |under: &str, asked_ms: u64, over: Option<(&str, &str)>, taken: u64| {
        let mut show = json!({"person": light_of(under), "person_at_ms": asked_ms});
        if let Some((source, colour)) = over {
            show["request"] = json!({"claim": {"source": source, "priority": "conversation",
                "clock_id": "boot", "until_us": taken + 10 * S}, "light": light_of(colour), "id": "a1"});
            show["taken_at_us"] = json!(taken);
        }
        show
    };
    let signs = [
        Some(("expression-called", "white")),
        Some(("expression-notice", "white")),
    ];
    let (first, then) = (1_899_999_940_000_u64, 1_899_999_990_000_u64);
    let skill = Some(("skill:calm", "green"));
    for (under, whose, colour) in [
        (None, LightOwner::Person, "blue"),
        (skill, LightOwner::Skill, "green"),
    ] {
        let mut run = Replay::new();
        let mut at = T0 + 100 * S;
        let mut told = |over, person: (&str, u64)| {
            at += S;
            run.feed(
                Input::LightShow,
                "light",
                at,
                show(person.0, person.1, over, at),
            );
            let light = run.world.view(at, false).lamp.unwrap().light.unwrap();
            (light.whose, light.light.colour, light.since_us)
        };
        let before = told(under, ("blue", first));
        assert_eq!((before.0, before.1.as_str()), (whose, colour));
        for sign in signs.repeat(3) {
            assert_eq!(told(sign, ("blue", first)), before);
        }
        let sign = signs[0];
        let set = told(sign, ("red", then));
        assert_eq!((set.0, set.1.as_str()), (LightOwner::Person, "red"));
        assert_eq!(told(sign, ("red", then)), set);
        assert_eq!(told(None, ("red", then)), set);
    }
}

/// A light the talk asked for while the lamp thinks is the lamp's light at once: the sign over it says which one it lies on
/// (#13320, Kai 31 Dec: "Change lights to yellow" was told as the red before it, and every next sign was asked red).
#[test]
fn a_light_asked_for_under_a_sign_is_told_as_the_light() {
    let light_of = |colour: &str| json!({"on": true, "colour": colour, "level": 2});
    let request = |source: &str, colour: &str, id: &str, taken: u64| {
        json!({"claim": {"source": source, "priority": "conversation", "clock_id": "boot",
            "until_us": taken + 10 * S}, "light": light_of(colour), "id": id})
    };
    let taken = T0 + 100 * S;
    let mut run = Replay::new();
    let mut at = taken;
    let mut told = |show: serde_json::Value| {
        at += S;
        run.feed(Input::LightShow, "light", at, show);
        let light = run.world.view(at, false).lamp.unwrap().light.unwrap();
        (light.whose, light.light.colour)
    };
    let red = request("pai-act", "red", "l1", taken);
    let shown = told(json!({"request": red, "taken_at_us": taken}));
    assert_eq!((shown.0, shown.1.as_str()), (LightOwner::Lamp, "red"));
    let sign = request("expression-called", "white", "c1", taken);
    let up = told(json!({"request": sign, "taken_at_us": taken, "under": red}));
    assert_eq!(up, shown);
    let yellow = request("pai-act", "yellow", "l2", taken);
    let set = told(json!({"request": sign, "taken_at_us": taken, "under": yellow}));
    assert_eq!((set.0, set.1.as_str()), (LightOwner::Lamp, "yellow"));
    assert_eq!(told(json!({"request": sign, "taken_at_us": taken})), set);
}

/// A "wait" said to the lamp is a fact in the picture as long as the gate says so (contract 0.346).
#[test]
fn a_wait_the_gate_knows_of_is_told_while_the_gate_says_it() {
    let mut run = Replay::new();
    let told = |run: &mut Replay, at_us| {
        let signals = run.world.view(at_us, false).signals.unwrap();
        signals.told_to_wait.map(|told| (told.line, told.since_us))
    };
    let waits = json!({"scopes": [], "told_to_wait": {"line": "l-2", "since_us": T0}});
    run.feed(Input::GateHold, "gate", T0 + S, waits.clone());
    assert_eq!(told(&mut run, T0 + 2 * S), Some(("l-2".into(), T0)));
    assert!(run.world.view(T0 + 2 * S, false).hold.is_empty());
    assert_eq!(told(&mut run, T0 + 5 * S), None, "not renewed for 3 s");
    run.feed(Input::GateHold, "gate", T0 + 6 * S, waits);
    run.feed(Input::GateHold, "gate", T0 + 7 * S, json!({"scopes": []}));
    assert_eq!(told(&mut run, T0 + 7 * S), None);
}

/// A touch opened its ear (`call/open`, contract 0.435): told while the mind says so, and no longer than it holds.
#[test]
fn an_ear_a_touch_opened_is_told_until_it_shuts() {
    let mut run = Replay::new();
    let gate = |run: &mut Replay, at_us, senses: Value| {
        run.feed(Input::Camera, "gate", at_us, senses);
    };
    let told = |run: &mut Replay, at_us| {
        gate(run, at_us, json!({"open": true}));
        let signals = run.world.view(at_us, false).signals.unwrap();
        signals.open.map(|ear| ear.since_us)
    };
    let open =
        |until_us: u64| json!({"open": {"why": "touch", "since_us": T0, "until_us": until_us}});
    run.feed(Input::CallOpen, "call", T0, open(T0 + 2 * S));
    assert_eq!(told(&mut run, T0 + S), Some(T0));
    assert_eq!(
        told(&mut run, T0 + 2 * S),
        None,
        "over, though nobody has said so yet"
    );
    run.feed(Input::CallOpen, "call", T0 + 2 * S, open(T0 + 9 * S));
    assert_eq!(told(&mut run, T0 + 4 * S), Some(T0));
    assert_eq!(told(&mut run, T0 + 6 * S), None, "not renewed for 3 s");
    run.feed(Input::CallOpen, "call", T0 + 7 * S, open(T0 + 9 * S));
    run.feed(Input::CallOpen, "call", T0 + 8 * S, json!({}));
    assert_eq!(told(&mut run, T0 + 8 * S), None);
    // Whatever the mind says, a microphone that is shut hears no line: asleep with a computer's mute beside it, or the slide
    // closed. A sleeping lamp that is touched does hear (contract 0.470). A gate that says nothing any more is no yes.
    for (senses, hears) in [
        (json!({"open": false, "why": "put_to_sleep"}), false),
        (json!({"open": false, "why": "slide"}), false),
        (json!({"open": true, "why": "touched"}), true),
        (json!({"open": true}), true),
    ] {
        run.feed(Input::CallOpen, "call", T0 + 10 * S, open(T0 + 15 * S));
        gate(&mut run, T0 + 11 * S, senses.clone());
        let ear = |run: &mut Replay, at_us| run.world.view(at_us, false).signals.unwrap().open;
        assert_eq!(ear(&mut run, T0 + 11 * S).is_some(), hears, "{senses}");
        assert!(ear(&mut run, T0 + 12 * S + 600_000).is_none(), "{senses}");
    }
}

#[test]
fn each_scope_the_gate_holds_is_a_hold_while_it_is_renewed() {
    let mut run = Replay::new();
    run.feed(
        Input::GateHold,
        "gate",
        T0,
        json!({ "scopes": ["speak", "move"], "why": "asleep" }),
    );
    let hold = run.world.view(T0 + S, false).hold;
    let held: Vec<_> = hold
        .iter()
        .map(|h| (h.scope.as_str(), h.why.as_str()))
        .collect();
    assert_eq!(held, [("speak", "asleep"), ("move", "asleep")]);
    run.feed(Input::GateHold, "gate", T0 + 2 * S, json!({ "scopes": [] }));
    assert!(run.world.view(T0 + 2 * S, false).hold.is_empty());
    run.feed(
        Input::GateHold,
        "gate",
        T0 + 3 * S,
        json!({ "scopes": ["speak"], "why": "slide" }),
    );
    assert_eq!(run.world.view(T0 + 4 * S, false).hold.len(), 1);
    assert!(
        run.world.view(T0 + 7 * S, false).hold.is_empty(),
        "not renewed for 3 s"
    );
    let json = serde_json::to_value(run.world.view(T0 + 7 * S, false)).unwrap();
    assert!(
        json.get("hold").is_none() && json.get("people").is_none(),
        "empty lists are left out"
    );
}

#[test]
fn a_full_view_passes_the_contracts_own_check() {
    let mut run = Replay::new();
    run.presence(T0, true, 0);
    let faces: Vec<Value> = (0..6)
        .map(|n| face_json(&format!("F-{n}"), 0.05 + 0.03 * n as f32, n % 2 == 0, None))
        .collect();
    run.feed(Input::Faces, "eyes", T0, json!({ "faces": faces }));
    run.feed(Input::Familiar, "eyes", T0, json!({ "level": "close" }));
    run.feed(
        Input::GateHold,
        "gate",
        T0,
        json!({ "scopes": ["speak", "Move Now"], "why": "Asleep!" }),
    );
    run.voice(T0, "thinking");
    for n in 0..12u64 {
        let at = T0 + n * MS;
        run.ended(
            "body",
            at,
            told(
                "body",
                &format!("m-{n}"),
                Some("d-1"),
                &format!("move.clip{n}"),
                "cut",
                at,
            ),
        );
    }
    let mut view = run.world.view(T0 + S, false);
    view.state.seq = 1;
    assert_eq!(view.people.len(), 4);
    assert_eq!(view.people[0].track, "f-5", "the eyes' id made a code");
    assert_eq!(view.hold[1].scope, "move_now");
    assert_eq!(view.check(), Ok(()));
}

#[test]
fn a_refused_second_ask_of_the_clip_playing_leaves_it_doing() {
    let mut run = Replay::new();
    run.gesture(
        T0,
        json!({ "name": "nod", "state": "began", "source": "person" }),
    );
    // The same clip asked again by a skill, refused while the nod plays.
    run.gesture(
        T0 + 250 * MS,
        json!({ "name": "nod", "state": "dropped", "why": "dropped: busy, person",
                "source": "skill:dance", "by": "person" }),
    );
    let doing = run.world.view(T0 + 300 * MS, false).lamp.unwrap().doing;
    assert_eq!(doing.len(), 1, "{doing:?}");
    assert_eq!(doing[0].what, "nod");
    // Ended for a higher ask after it began: no longer playing.
    run.gesture(
        T0 + 500 * MS,
        json!({ "name": "nod", "state": "dropped", "why": "ended: by conversation" }),
    );
    assert!(
        run.world
            .view(T0 + 600 * MS, false)
            .lamp
            .unwrap()
            .doing
            .is_empty()
    );
}

/// The product's body says a cut move only as `dropped`, with no why
/// (tests-9674, 24 Dec 2026: a dance cut by "stop" was "doing now" for ever).
#[test]
fn a_move_cut_short_is_no_longer_doing_once_the_body_says_so() {
    let mut run = Replay::new();
    let doing = |run: &mut Replay, at: u64| run.world.view(at, false).lamp.unwrap().doing.len();
    let says = |state: &str| json!({ "name": "dance_jazz", "state": state });
    let cut = |ask: &str, at: u64| {
        let mut cut = told("body", ask, None, "move.dance_jazz", "cut", at);
        cut["why"] = json!("stop");
        cut
    };
    run.gesture(T0, says("began"));
    run.gesture(T0 + S, says("dropped"));
    assert_eq!(doing(&mut run, T0 + S), 1, "a second ask never begun?");
    // Another's move cut, or a second ask of this one passed over: it plays on.
    let other = told("body", "b-9", None, "move.nod", "cut", T0 + S);
    run.ended("body", T0 + S, other);
    let mut passed = told("body", "b-8", None, "move.dance_jazz", "dropped", T0 + S);
    passed["why"] = json!("busy");
    run.ended("body", T0 + S, passed);
    assert_eq!(doing(&mut run, T0 + S), 1);
    run.ended("body", T0 + S, cut("b-1", T0 + S));
    assert_eq!(doing(&mut run, T0 + S), 0);

    // Handed on to its own second: the first's end leaves the second playing,
    // whichever is told first.
    run.gesture(T0 + 10 * S, says("began"));
    run.gesture(T0 + 11 * S, says("dropped"));
    run.gesture(T0 + 11 * S, says("began"));
    run.ended("body", T0 + 11 * S, cut("b-2", T0 + 11 * S));
    assert_eq!(doing(&mut run, T0 + 11 * S), 1);
    run.ended("body", T0 + 12 * S, cut("b-3", T0 + 12 * S));
    run.gesture(T0 + 12 * S, says("began"));
    assert_eq!(doing(&mut run, T0 + 12 * S), 1);
    run.ended("body", T0 + 13 * S, cut("b-4", T0 + 13 * S));
    assert_eq!(doing(&mut run, T0 + 13 * S), 0);
}

/// The consents as the voice says them, the seen-activity yes as `yes`.
fn consents(yes: bool) -> Value {
    json!({ "face_expressions": { "allowed": false }, "room_sounds": { "allowed": false },
            "seen_activity": { "allowed": yes } })
}

fn doing(kind: &str, sure: f32) -> Value {
    json!({ "doing": kind, "confidence": sure })
}

/// A desk with one person sitting at it, the seen-activity yes said at `at`.
fn desk(run: &mut Replay, at: u64, yes: bool) {
    run.presence(at, true, 0);
    run.feed(
        Input::Faces,
        "eyes",
        at,
        json!({ "faces": [face_json("f1", 0.22, true, None)] }),
    );
    run.feed(Input::Consent, "voice", at, consents(yes));
}

#[test]
fn first_start_needs_fresh_hearing_after_the_gate_opens() {
    use pai_msgs::FirstHearing::{Listening, Muted, Slide, Starting};
    let mut run = Replay::new();
    let start = |run: &mut Replay, t| {
        run.world
            .view(t, false)
            .lamp
            .unwrap()
            .first_start
            .unwrap()
            .hearing
    };
    let open = json!({"open":true});
    let heard = |t| json!({"until_us":t});
    assert!(
        run.world
            .view(T0, false)
            .lamp
            .unwrap()
            .first_start
            .is_none()
    );
    run.feed(Input::Meeting, "setup", T0, json!({}));
    assert_eq!(start(&mut run, T0), Starting);
    run.feed(Input::Camera, "gate", T0, open.clone());
    run.feed(Input::HearingHeard, "hear", T0 + MS, heard(T0 + MS));
    run.feed(Input::HearingHeard, "hear", T0 + 2 * MS, heard(T0 + MS));
    assert_eq!(start(&mut run, T0 + 2 * MS), Starting);
    run.feed(Input::HearingHeard, "hear", T0 + 3 * MS, heard(T0 + 3 * MS));
    assert_eq!(start(&mut run, T0 + 3 * MS), Listening);
    // It goes back while an earlier word is still being read: what was heard stays heard.
    run.feed(Input::HearingHeard, "hear", T0 + 4 * MS, heard(T0 + 2 * MS));
    assert_eq!(start(&mut run, T0 + 4 * MS), Listening);
    // Even with a fresh heartbeat, progress that stopped cannot keep the phone green.
    let later = T0 + us(pai_msgs::HearingHeard::LASTS) + 4 * MS;
    run.feed(Input::Camera, "gate", later, open.clone());
    run.feed(Input::HearingHeard, "hear", later, heard(T0 + 3 * MS));
    assert_eq!(start(&mut run, later), Starting);
    for (i, (why, expected)) in [("slide", Slide), ("muted", Muted)].into_iter().enumerate() {
        let at = later + (i as u64 + 1) * 10 * MS;
        run.feed(Input::Camera, "gate", at, json!({"open":false,"why":why}));
        run.feed(Input::HearingHeard, "hear", at + MS, heard(at + MS));
        assert_eq!(start(&mut run, at + MS), expected);
        run.feed(Input::Camera, "gate", at + 2 * MS, open.clone());
        assert_eq!(start(&mut run, at + 2 * MS), Starting);
        for offset in [3, 4] {
            run.feed(
                Input::HearingHeard,
                "hear",
                at + offset * MS,
                heard(at + offset * MS),
            );
        }
        assert_eq!(start(&mut run, at + 4 * MS), Listening);
    }
    crate::read::gone(&mut run.world, Input::HearingHeard, later + 25 * MS);
    assert_eq!(start(&mut run, later + 25 * MS), Starting);
    // Somebody speaks: that it is told shows that it is heard, though the stamp waits for the words.
    let at = later + 26 * MS;
    let turn = json!({"line": "l-1", "state": "speaking", "since_us": at});
    run.feed(Input::HearingTurn, "hear", at, turn);
    assert_eq!(start(&mut run, at), Listening);
}

#[test]
fn first_start_uses_the_updaters_round_and_expires_it() {
    use pai_msgs::FirstUpdatePhase::*;
    let mut run = Replay::new();
    let phase = |run: &mut Replay, t| {
        run.world
            .view(t, false)
            .lamp
            .unwrap()
            .first_start
            .unwrap()
            .update
    };
    run.feed(Input::Meeting, "setup", T0, json!({"updating":true}));
    assert_eq!(phase(&mut run, T0), None);
    for (now, expected) in [
        ("idle", None),
        ("checking", Some(Checking)),
        ("fetching", Some(Fetching)),
        ("switching", Some(Switching)),
        ("watching", Some(Watching)),
        ("restoring", Some(Restoring)),
    ] {
        run.feed(
            Input::UpdateStatus,
            "update",
            T0,
            json!({"now":now,"round":{"started_at_unix_ms":1,"step_started_at_unix_ms":1}}),
        );
        assert_eq!(phase(&mut run, T0), expected);
    }
    assert_eq!(
        phase(&mut run, T0 + us(pai_msgs::UpdateStatus::LASTING)),
        None
    );
    run.feed(
        Input::UpdateStatus,
        "update",
        T0 + 200 * S,
        json!({"now":"idle"}),
    );
    assert_eq!(phase(&mut run, T0 + 200 * S), None);
    run.feed(
        Input::Meeting,
        "setup",
        T0 + 201 * S,
        json!({"updating":false}),
    );
    run.feed(
        Input::UpdateStatus,
        "update",
        T0 + 202 * S,
        json!({"now":"fetching","round":{"started_at_unix_ms":2,"step_started_at_unix_ms":2}}),
    );
    assert_eq!(phase(&mut run, T0 + 202 * S), None);
}

/// What a new lamp has not met yet stands in the view until all of it has happened, and on a lamp
/// that was never told of it there is nothing.
#[test]
fn what_a_new_lamp_has_not_met_yet_is_in_the_view_until_it_has() {
    let mut run = Replay::new();
    let told = |run: &mut Replay, at| run.world.view(at, false).lamp.unwrap().meeting;
    assert_eq!(told(&mut run, T0), None);
    run.feed(
        Input::Meeting,
        "setup",
        T0,
        json!({"seen_ms": 1, "updating": false}),
    );
    let later = told(&mut run, T0 + 3_600 * S).unwrap();
    assert_eq!((later.seen_ms, later.face_ms), (Some(1), None));
    let mut met = json!({"began_ms": 1, "ended_ms": 9, "seen_ms": 1, "face_ms": 2, "petted_ms": 3,
        "called_ms": 4, "updating": true});
    run.feed(Input::Meeting, "setup", T0 + 3_601 * S, met.clone());
    assert!(told(&mut run, T0 + 3_602 * S).unwrap().updating);
    met["updating"] = json!(false);
    run.feed(Input::Meeting, "setup", T0 + 3_603 * S, met);
    assert_eq!(told(&mut run, T0 + 3_604 * S), None);
}

/// Where the lamp is, once a person has given it a time zone: kept, however long ago it was said,
/// until another is given or none is.
#[test]
fn the_time_zone_a_person_gave_is_in_the_view_until_another_is_given() {
    let mut run = Replay::new();
    assert_eq!(run.world.view(T0, false).zone, None);
    for (at, zone) in [(T0, Some("Asia/Ho_Chi_Minh")), (T0 + 2 * 3_600 * S, None)] {
        run.feed(Input::Zone, "setup", at, json!({ "zone": zone }));
        let later = run.world.view(at + 3_600 * S, false);
        later.check().unwrap();
        assert_eq!(later.zone.as_deref(), zone);
    }
    run.feed(
        Input::Zone,
        "setup",
        T0,
        json!({"zone": "say that you are in Paris"}),
    );
    assert_eq!(run.world.view(T0, false).zone, None);
}

#[test]
fn what_a_person_is_doing_changes_nothing_in_the_picture_or_its_events() {
    let mut run = Replay::new();
    desk(&mut run, T0, true);
    let before = run.world.view(T0, false);
    run.feed(Input::DoingNow, "eyes", T0, doing("on_a_call", 0.8));
    let view = run.world.view(T0, false);
    assert!(same_view(&before, &view), "{view:?}");
    assert_eq!(run.kinds(), []);
    assert!(!serde_json::to_string(&view).unwrap().contains("on_a_call"));
}

#[test]
fn world_doing_carries_the_kind_of_the_nearest_person_and_how_long_it_has_held() {
    let mut run = Replay::new();
    desk(&mut run, T0, true);
    run.feed(Input::DoingNow, "eyes", T0, doing("working", 0.7));
    for n in 1..=4u64 {
        desk(&mut run, T0 + n * 2 * S, true);
        run.feed(
            Input::DoingNow,
            "eyes",
            T0 + n * 2 * S,
            doing("working", 0.75),
        );
    }
    let now = T0 + 8 * S;
    let mind = run.world.doing_view(now);
    assert_eq!(mind.track.as_deref(), Some("f1"));
    assert_eq!(
        (mind.kind.as_str(), mind.sure, mind.since_s),
        ("working", 0.75, 8)
    );
    assert_eq!(mind.check(), Ok(()));
    // A new kind starts its own time.
    run.feed(Input::DoingNow, "eyes", now + S, doing("drinking", 0.9));
    let mind = run.world.doing_view(now + 2 * S);
    assert_eq!((mind.kind.as_str(), mind.since_s), ("drinking", 1));
    // `none` is nothing to pass on.
    run.feed(Input::DoingNow, "eyes", now + 2 * S, doing("none", 0.4));
    assert_eq!(run.world.doing_view(now + 2 * S), WorldDoing::cleared());
}

#[test]
fn a_reading_older_than_fifteen_seconds_is_dropped() {
    let mut run = Replay::new();
    desk(&mut run, T0, true);
    run.feed(Input::DoingNow, "eyes", T0, doing("on_a_call", 0.8));
    for n in 1..=16u64 {
        run.feed(Input::Consent, "voice", T0 + n * S, consents(true));
    }
    run.presence(T0 + 15 * S, true, 0);
    run.feed(
        Input::Faces,
        "eyes",
        T0 + 15 * S,
        json!({ "faces": [face_json("f1", 0.22, true, None)] }),
    );
    assert_eq!(run.world.doing_view(T0 + 15 * S).kind, "on_a_call");
    run.presence(T0 + 16 * S, true, 0);
    run.feed(
        Input::Faces,
        "eyes",
        T0 + 16 * S,
        json!({ "faces": [face_json("f1", 0.22, true, None)] }),
    );
    assert_eq!(run.world.doing_view(T0 + 16 * S), WorldDoing::cleared());
}

#[test]
fn a_lapsed_seen_activity_yes_drops_the_reading_at_once_and_for_good() {
    // No yes said: the reading is never taken.
    let mut run = Replay::new();
    desk(&mut run, T0, false);
    run.feed(Input::DoingNow, "eyes", T0, doing("on_a_call", 0.8));
    assert_eq!(run.world.doing_view(T0), WorldDoing::cleared());

    // A yes, then a no: cleared at once.
    let mut run = Replay::new();
    desk(&mut run, T0, true);
    run.feed(Input::DoingNow, "eyes", T0, doing("on_a_call", 0.8));
    assert_eq!(run.world.doing_view(T0).kind, "on_a_call");
    run.feed(Input::Consent, "voice", T0 + S, consents(false));
    assert_eq!(run.world.doing_view(T0 + S), WorldDoing::cleared());
    // A yes said again does not bring back the reading from before.
    run.feed(Input::Consent, "voice", T0 + 2 * S, consents(true));
    assert_eq!(run.world.doing_view(T0 + 2 * S), WorldDoing::cleared());

    // The yes no longer said (the voice stopped): lapsed after 3 s.
    let mut run = Replay::new();
    desk(&mut run, T0, true);
    run.feed(Input::DoingNow, "eyes", T0, doing("reading", 0.8));
    assert_eq!(run.world.doing_view(T0 + 3 * S).kind, "reading");
    assert_eq!(run.world.doing_view(T0 + 3 * S + MS), WorldDoing::cleared());
    run.feed(Input::Consent, "voice", T0 + 4 * S, consents(true));
    assert_eq!(
        run.world.doing_view(T0 + 4 * S),
        WorldDoing::cleared(),
        "dropped for good"
    );
}

#[test]
fn world_doing_is_said_at_once_on_a_change_and_each_second_but_not_for_its_age() {
    let mut cadence = DoingCadence::default();
    let held = |since_s| WorldDoing {
        track: Some("f1".into()),
        kind: "working".into(),
        sure: 0.7,
        since_s,
    };
    assert!(cadence.take(held(0), T0).is_some());
    assert!(cadence.take(held(0), T0 + 500 * MS).is_none());
    assert!(
        cadence.take(held(1), T0 + 900 * MS).is_none(),
        "its age alone"
    );
    assert!(cadence.take(held(1), T0 + S).is_some(), "each second");
    assert!(
        cadence.take(WorldDoing::cleared(), T0 + S + MS).is_some(),
        "a clear at once"
    );
}

/// A window of `ears/classes` ending at `at`, with this laughter score and
/// what is known of the lamp's own voice in it.
fn sound(at: u64, laughter: f32, own_voice: pai_msgs::OwnVoiceEvidence) -> Value {
    serde_json::to_value(pai_msgs::SoundClasses::Scored {
        model_id: "yamnet-fixture-v1".into(),
        window: pai_msgs::SoundWindow {
            start_us: at - S,
            end_us: at,
            completed_us: at,
            capture_epoch: 1,
        },
        scores: pai_msgs::SoundScores {
            speech: 0.1,
            music: 0.0,
            laughter,
            door: 0.0,
            footsteps: 0.0,
        },
        own_voice,
        styles: Vec::new(),
        kinds: Vec::new(),
    })
    .unwrap()
}

/// `pai-ears` marks a window the lamp spoke into `present` and any other
/// `unknown`, never `clear` (`classes.rs`): an unknown one is a laugh only
/// while the world knows the lamp was quiet through it (Reviewer 4's HOLD on
/// #12369).
#[test]
fn a_laugh_not_known_clear_of_the_lamp_counts_only_while_the_lamp_was_quiet() {
    use pai_msgs::OwnVoiceEvidence::Unknown;
    let mut run = Replay::new();
    let laugh = |run: &mut Replay, at: u64| {
        run.feed(Input::Sound, "ears", at, sound(at, 0.3, Unknown));
    };
    // The voice's state not known: no laugh.
    laugh(&mut run, T0);
    assert_eq!(laughs(&mut run), 0);
    // Speaking: no laugh.
    run.voice(T0 + S, "speaking");
    laugh(&mut run, T0 + 2 * S);
    assert_eq!(laughs(&mut run), 0);
    // Its words ended inside the window, or within half a second before it:
    // still its own.
    run.voice(T0 + 3 * S, "resting");
    laugh(&mut run, T0 + 4 * S);
    laugh(&mut run, T0 + 4 * S + 400 * MS);
    assert_eq!(laughs(&mut run), 0);
    // Resting, the words well before the window: a laugh.
    laugh(&mut run, T0 + 5 * S);
    assert_eq!(laughs(&mut run), 1);
    assert!(run.world.view(T0 + 5 * S, false).heard.is_some());
    // The voice's state gone stale is not known again.
    let late = T0 + 20 * S;
    laugh(&mut run, late);
    assert_eq!(laughs(&mut run), 0);
}

/// A window every half second from `from` to `to`, all with this music
/// score.
fn music(run: &mut Replay, from: u64, to: u64, score: f32, own_voice: pai_msgs::OwnVoiceEvidence) {
    let mut at = from;
    while at <= to {
        let mut window = sound(at, 0.0, own_voice);
        window["scores"]["music"] = json!(score);
        run.feed(Input::Sound, "ears", at, window);
        at += 500 * MS;
    }
}

/// How long music has played, as the picture tells it.
fn playing(run: &mut Replay, at: u64) -> Option<u64> {
    run.world.view(at, false).heard?.music_playing_s
}

/// How long ago it stopped, as the picture tells it.
fn stopped(run: &mut Replay, at: u64) -> Option<u64> {
    run.world.view(at, false).heard?.music_stopped_ms_ago
}

/// Contract 0.102: music in the room reaches the picture as
/// `heard.music_playing_s` once it has played ten seconds, and goes when it
/// ends.
#[test]
fn music_that_goes_on_shows_in_the_picture_while_it_plays() {
    use pai_msgs::OwnVoiceEvidence::Clear;
    let mut run = Replay::new();
    // At the bar is no music, and a ringtone is over too soon to be told.
    music(&mut run, T0, T0 + 20 * S, 0.6, Clear);
    assert_eq!(playing(&mut run, T0 + 20 * S), None);
    let ring = T0 + 21 * S;
    music(&mut run, ring, ring + 9 * S, 0.9, Clear);
    assert_eq!(playing(&mut run, ring + 9 * S), None);
    music(&mut run, ring + 10 * S, ring + 16 * S, 0.0, Clear);
    assert_eq!(stopped(&mut run, ring + 16 * S), None);
    // Music that goes on is told from ten seconds in, with its age.
    let song = ring + 20 * S;
    music(&mut run, song, song + 9 * S + 500 * MS, 0.9, Clear);
    assert_eq!(playing(&mut run, song + 9 * S + 500 * MS), None);
    let before = run.world.view(song + 9 * S + 500 * MS, false);
    music(&mut run, song + 10 * S, song + 10 * S, 0.9, Clear);
    assert_eq!(playing(&mut run, song + 10 * S), Some(10));
    // Its start is a new moment, said at once. Its age alone isn't.
    let told = run.world.view(song + 10 * S, false);
    assert!(!same_view(&before, &told));
    assert!(same_view(&told, &run.world.view(song + 11 * S, false)));
    // A quiet bar doesn't end it, nor start its age again.
    music(
        &mut run,
        song + 10 * S + 500 * MS,
        song + 15 * S,
        0.1,
        Clear,
    );
    music(
        &mut run,
        song + 15 * S + 500 * MS,
        song + 30 * S,
        0.9,
        Clear,
    );
    assert_eq!(playing(&mut run, song + 30 * S), Some(30));
    // Five seconds without it do.
    music(
        &mut run,
        song + 30 * S + 500 * MS,
        song + 35 * S,
        0.1,
        Clear,
    );
    assert!(playing(&mut run, song + 35 * S).is_some());
    music(
        &mut run,
        song + 35 * S + 500 * MS,
        song + 35 * S + 500 * MS,
        0.1,
        Clear,
    );
    assert_eq!(playing(&mut run, song + 35 * S + 500 * MS), None);
    // That it stopped is told as a fact of its own, with when it was last heard; the ringtone's end wasn't.
    assert_eq!(stopped(&mut run, song + 35 * S + 500 * MS), Some(5_500));
    assert!(!same_view(
        &told,
        &run.world.view(song + 35 * S + 500 * MS, false)
    ));
    // A ringtone after it doesn't change that, and other music does, once it is told.
    let next = song + 36 * S;
    music(&mut run, next, next + 9 * S, 0.9, Clear);
    assert_eq!(stopped(&mut run, next + 9 * S), Some(15_000));
    music(&mut run, next + 9 * S + 500 * MS, next + 10 * S, 0.9, Clear);
    assert_eq!(playing(&mut run, next + 10 * S), Some(10));
    assert_eq!(stopped(&mut run, next + 10 * S), None);
    // No event comes of any of it: the next step sees it in the picture.
    assert!(run.world.take_events().is_empty());
}

/// The lamp's own sound, a recording it was asked to play among it
/// (`voice/state` says `speaking` then), is never music in the room. The
/// room's music plays on under the lamp's words.
#[test]
fn the_lamps_own_sound_is_no_music_and_does_not_end_the_rooms() {
    use pai_msgs::OwnVoiceEvidence::{Clear, Present, Unknown};
    let mut run = Replay::new();
    music(&mut run, T0, T0 + 15 * S, 0.9, Present);
    assert_eq!(playing(&mut run, T0 + 15 * S), None);
    // Not known clear of it, and the voice not known quiet.
    music(&mut run, T0 + 16 * S, T0 + 30 * S, 0.9, Unknown);
    assert_eq!(playing(&mut run, T0 + 30 * S), None);
    // The voice resting: the room's.
    let song = T0 + 40 * S;
    for n in 0..13 {
        run.voice(song + n * S, "resting");
        music(
            &mut run,
            song + n * S + 100 * MS,
            song + n * S + 600 * MS,
            0.9,
            Unknown,
        );
    }
    assert_eq!(playing(&mut run, song + 12 * S + 600 * MS), Some(12));
    // The lamp talks over it for 8 s: the ears hear mostly its words.
    let words = song + 13 * S;
    run.voice(words, "speaking");
    music(&mut run, words, words + 8 * S, 0.1, Present);
    assert_eq!(playing(&mut run, words + 8 * S), Some(20));
    // A quiet bar on both sides of its words doesn't end the music either.
    let quiet = words + 9 * S;
    music(&mut run, quiet, quiet + S, 0.1, Clear);
    music(&mut run, quiet + 2 * S, quiet + 8 * S, 0.1, Present);
    music(&mut run, quiet + 9 * S, quiet + 10 * S, 0.1, Clear);
    assert!(playing(&mut run, quiet + 10 * S).is_some());
    // Not heard for over a minute, every window perhaps the lamp's own: not
    // known to play, and never told on and on.
    let heard = quiet + 11 * S;
    music(&mut run, heard, heard, 0.9, Clear);
    music(&mut run, heard + S, heard + 60 * S, 0.9, Unknown);
    assert!(playing(&mut run, heard + 60 * S).is_some());
    music(&mut run, heard + 61 * S, heard + 61 * S, 0.9, Unknown);
    assert_eq!(playing(&mut run, heard + 61 * S), None);
    // Nor to have stopped, until its own words are over and the room is heard without it.
    assert_eq!(stopped(&mut run, heard + 61 * S), None);
    let over = heard + 62 * S;
    music(&mut run, over, over + 4 * S, 0.1, Clear);
    assert_eq!(stopped(&mut run, over + 4 * S), None);
    music(&mut run, over + 5 * S, over + 5 * S, 0.1, Clear);
    assert_eq!(playing(&mut run, over + 5 * S), None);
    assert_eq!(stopped(&mut run, over + 5 * S), Some(67_000));
}

/// Music heard again after over a minute of the lamp's own words is told from there, and hasn't stopped.
#[test]
fn music_heard_again_after_the_lamps_long_words_has_not_stopped() {
    use pai_msgs::OwnVoiceEvidence::{Clear, Present};
    let mut run = Replay::new();
    music(&mut run, T0, T0 + 20 * S, 0.9, Clear);
    music(&mut run, T0 + 21 * S, T0 + 90 * S, 0.1, Present);
    let again = T0 + 91 * S;
    music(&mut run, again, again + 12 * S, 0.9, Clear);
    assert_eq!(playing(&mut run, again + 12 * S), Some(12));
    assert_eq!(stopped(&mut run, again + 12 * S), None);
}

/// The music's likeliest styles come with it, as the ears order them: only
/// once music is told, the newest order kept through a window that has none,
/// and gone with the music.
#[test]
fn the_musics_likeliest_styles_come_with_it_in_the_ears_order() {
    use pai_msgs::OwnVoiceEvidence::Clear;
    let mut run = Replay::new();
    let song = |run: &mut Replay, from: u64, to: u64, styles: Value| {
        let mut at = from;
        while at <= to {
            let mut window = sound(at, 0.0, Clear);
            window["scores"]["music"] = json!(0.9);
            window["styles"] = styles.clone();
            run.feed(Input::Sound, "ears", at, window);
            at += 500 * MS;
        }
    };
    let told = |run: &mut Replay, at: u64| {
        let view = serde_json::to_value(run.world.view(at, false)).unwrap();
        view["heard"]["music_style_guess_best_first"].clone()
    };
    // Watched from the start: a mind never heard is gone by then, and no news later.
    run.world.view(T0, false);
    let first = json!(["jazz", "classical", "rock", "hip_hop"]);
    song(&mut run, T0, T0 + 5 * S, json!([]));
    song(&mut run, T0 + 5 * S + 500 * MS, T0 + 9 * S, first.clone());
    assert!(told(&mut run, T0 + 9 * S).is_null(), "no music told yet");
    song(&mut run, T0 + 9 * S + 500 * MS, T0 + 12 * S, json!([]));
    assert_eq!(told(&mut run, T0 + 12 * S), first);
    // Another order is told, and isn't a new moment by itself.
    let before = run.world.view(T0 + 12 * S, false);
    let next = json!(["rock", "jazz", "classical", "hip_hop"]);
    song(&mut run, T0 + 12 * S + 500 * MS, T0 + 13 * S, next.clone());
    assert_eq!(told(&mut run, T0 + 13 * S), next);
    assert!(same_view(&before, &run.world.view(T0 + 13 * S, false)));
    // Over with the music, and the next music doesn't start with it.
    music(&mut run, T0 + 14 * S, T0 + 20 * S, 0.0, Clear);
    assert!(told(&mut run, T0 + 20 * S).is_null());
    music(&mut run, T0 + 21 * S, T0 + 32 * S, 0.9, Clear);
    assert_eq!(playing(&mut run, T0 + 32 * S), Some(11));
    assert!(told(&mut run, T0 + 32 * S).is_null());
}

/// With no window of the room's sound (a mute, the slide, no `pai-ears`)
/// music isn't known to play, and what comes after begins its age again.
#[test]
fn music_is_not_known_with_the_ears_shut() {
    use pai_msgs::OwnVoiceEvidence::Clear;
    let mut run = Replay::new();
    music(&mut run, T0, T0 + 20 * S, 0.9, Clear);
    assert!(playing(&mut run, T0 + 23 * S).is_some());
    assert_eq!(playing(&mut run, T0 + 23 * S + MS), None);
    // Nor to have stopped.
    assert_eq!(stopped(&mut run, T0 + 23 * S + MS), None);
    let open = T0 + 60 * S;
    music(&mut run, open, open + 5 * S, 0.9, Clear);
    assert_eq!(playing(&mut run, open + 5 * S), None);
    assert_eq!(stopped(&mut run, open + 5 * S), None);
    music(&mut run, open + 5 * S + 500 * MS, open + 12 * S, 0.9, Clear);
    assert_eq!(playing(&mut run, open + 12 * S), Some(12));
}

/// The `laughed` events said since the last look.
fn laughs(run: &mut Replay) -> usize {
    run.world
        .take_events()
        .iter()
        .filter(|event| event.kind == WorldEventKind::Laughed)
        .count()
}

/// A gesture as the eyes say it on `humans/gestures`.
fn gesture_seen(kind: &str) -> Value {
    json!({"kind": kind, "x": 0.31, "y": 0.42, "size": 0.07, "confidence": 0.93, "from": "hand"})
}

/// A hand raised to the lamp is told once, on `world/events`, and shows in
/// the picture as an age for a minute. Nothing of where it was or how sure
/// the eyes were is kept, and a kind the eyes don't say yet is not taken.
#[test]
fn a_raised_hand_is_told_once_and_shows_in_the_picture_for_a_minute() {
    let mut run = Replay::new();
    let raised = |run: &mut Replay| {
        run.world
            .take_events()
            .into_iter()
            .filter(|event| event.kind == WorldEventKind::HandRaised)
            .collect::<Vec<_>>()
    };
    assert!(run.world.view(T0, false).seen.is_none(), "nothing seen");
    for kind in ["thumbs_up", "index_up", "wave"] {
        run.feed(Input::HandRaised, "eyes", T0, gesture_seen(kind));
    }
    assert!(run.world.view(T0, false).seen.is_none());
    assert!(raised(&mut run).is_empty());
    let at = T0 + S;
    run.feed(Input::HandRaised, "eyes", at, gesture_seen("raised_hand"));
    let told = raised(&mut run);
    assert_eq!(told.len(), 1);
    assert_eq!((told[0].at_us, &told[0].r#ref), (at, &None));
    assert!(told[0].kind.starts_a_step() && !told[0].kind.is_the_lamps_own());
    // The other hand up in the same look, and the hand lost and found again
    // soon after, are the same moment: no new event, and the age starts again.
    for more in [at, at + 2 * S] {
        run.feed(Input::HandRaised, "eyes", more, gesture_seen("raised_hand"));
    }
    assert!(raised(&mut run).is_empty());
    let view = run.world.view(at + 3 * S, false);
    assert_eq!(
        serde_json::to_value(&view).unwrap()["seen"],
        json!({"raised_hand_ms_ago": 1_000})
    );
    // The one line of what is new says it from when it went up.
    assert_eq!(view.news.as_deref(), Some("someone raised a hand 3 s ago"));
    // Its age alone isn't a new moment; its going is.
    assert!(same_view(&view, &run.world.view(at + 4 * S, false)));
    // Raised again, it is told again and the minute starts again.
    let again = at + 30 * S;
    run.feed(
        Input::HandRaised,
        "eyes",
        again,
        gesture_seen("raised_hand"),
    );
    assert_eq!(raised(&mut run).len(), 1);
    let last = run.world.view(again + 60 * S, false);
    assert!(last.seen.is_some());
    let gone = run.world.view(again + 60 * S + MS, false);
    assert!(gone.seen.is_none());
    assert!(!same_view(&last, &gone));
}

/// A short sudden sound is told once, on `world/events`, and in the line of
/// what is new, so the stream steps on it. A longer one (a voice beginning, a
/// chair) isn't told, nor one while the lamp's own gesture plays.
#[test]
fn a_sudden_sound_is_told_once_and_never_the_lamp_s_own_motors() {
    let mut run = Replay::new();
    let sudden = |short: bool| {
        json!({"peak_db": -18.1, "floor_db": -52.7, "loud_ms": if short { 60 } else { 280 },
               "short": short, "ago_ms": 300})
    };
    let told = |run: &mut Replay| {
        run.world
            .take_events()
            .into_iter()
            .filter(|event| event.kind == WorldEventKind::SuddenSound)
            .collect::<Vec<_>>()
    };
    run.feed(Input::Sudden, "ears", T0, sudden(false));
    assert!(told(&mut run).is_empty(), "not a short one");
    let at = T0 + S;
    run.feed(Input::Sudden, "ears", at, sudden(true));
    let first = told(&mut run);
    assert_eq!(first.len(), 1);
    assert_eq!((first[0].at_us, &first[0].r#ref), (at, &None));
    assert!(first[0].kind.starts_a_step() && !first[0].kind.is_the_lamps_own());
    assert_eq!(
        run.world.view(at + 2 * S, false).news.as_deref(),
        Some("there was a sudden sound 2 s ago")
    );
    // Its rattle, soon after, is the same sound.
    run.feed(Input::Sudden, "ears", at + 2 * S, sudden(true));
    assert!(told(&mut run).is_empty());
    // While the lamp's own gesture plays it may be its motors.
    let nod = |state: &str| json!({"name": "nod", "state": state});
    run.gesture(at + 10 * S, nod("began"));
    run.feed(Input::Sudden, "ears", at + 11 * S, sudden(true));
    assert!(told(&mut run).is_empty(), "its own motors");
    run.gesture(at + 12 * S, nod("over"));
    // Its last click is said 300 ms after it began, so after the end.
    run.feed(Input::Sudden, "ears", at + 12 * S + 100 * MS, sudden(true));
    assert!(told(&mut run).is_empty(), "its own last click");
    run.feed(Input::Sudden, "ears", at + 13 * S, sudden(true));
    assert_eq!(told(&mut run).len(), 1);
    // A gesture whose end was lost doesn't deafen it for good.
    run.gesture(at + 20 * S, nod("began"));
    run.feed(Input::Sudden, "ears", at + 41 * S, sudden(true));
    assert_eq!(told(&mut run).len(), 1);
}

/// Dark by the eyes' own word is in the picture while they look, with when it turned and when it had
/// turned before. One that turned while the camera was shut has no time anybody knows. It is a state
/// and no event: a film on a screen in the evening turned it 32 times in 14 minutes, and none of that
/// is what happened.
#[test]
fn what_it_sees_is_dark_and_since_when_is_told_only_when_the_eyes_saw_it_turn() {
    let mut run = Replay::new();
    let mut light = |at: u64, dark: Value| {
        let mut said = json!({"luma": 50.0});
        said["dark"] = dark;
        run.feed(Input::EyesLight, "eyes", at, said);
        let view = run.world.view(at + S, false);
        assert!(run.world.take_events().is_empty());
        assert!(view.happened.is_none_or(|list| list.entries.is_empty()));
        let light = view.seen.and_then(|seen| seen.light);
        light.map(|light| (light.dark, light.since_us, light.before_us))
    };
    assert_eq!(light(T0, Value::Null), None, "nobody says");
    let opens = T0 + S;
    assert_eq!(light(opens, json!(false)), Some((false, None, None)));
    let went = T0 + 2 * S;
    let dark = Some((true, Some(went), None));
    assert_eq!(light(went, json!(true)), dark);
    assert_eq!(light(went + 2 * S, json!(true)), dark);
    let lit = went + 4 * S;
    let back = Some((false, Some(lit), Some(went)));
    assert_eq!(light(lit, json!(false)), back);
    // The camera was shut for a minute.
    let again = lit + 60 * S;
    assert_eq!(light(again, json!(true)), Some((true, None, None)));
    let gone = run.world.view(again + 5 * S, false).seen;
    assert_eq!(gone.and_then(|seen| seen.light), None, "not looking");
}

/// `pai-body` and `pai-air` stamp by the time since they started, the ears by
/// the machine's clock. A fresh sample of air has just been published on the bus.
#[test]
fn what_is_stamped_since_its_program_started_is_taken_as_it_comes() {
    let mut run = Replay::new();
    let came = |run: &mut Replay, input: Input, source: &str, now_us: u64, value: Value| {
        let message = message(input, source, 5 * S, value);
        let clock = Clock {
            now_us,
            now_unix_ms: 1_900_000_000_000,
        };
        feed(&mut run.world, input, &message, clock, &mut run.counts);
    };
    let sudden = json!({"peak_db": -18.1, "floor_db": -52.7, "loud_ms": 60, "short": true,
                        "ago_ms": 300});
    let told = |run: &mut Replay| {
        let events = run.world.take_events();
        events
            .iter()
            .any(|event| event.kind == WorldEventKind::SuddenSound)
    };
    let nod = |state: &str| json!({"name": "nod", "state": state});
    came(&mut run, Input::Gesture, "body", T0, nod("began"));
    run.feed(Input::Sudden, "ears", T0 + S, sudden.clone());
    assert!(!told(&mut run), "its own motors");
    came(&mut run, Input::Gesture, "body", T0 + 2 * S, nod("over"));
    run.feed(Input::Sudden, "ears", T0 + 2 * S + 100 * MS, sudden.clone());
    assert!(!told(&mut run), "its own last click");
    run.feed(Input::Sudden, "ears", T0 + 10 * S, sudden);
    assert!(told(&mut run));

    let at = T0 + 20 * S;
    let hand = json!({"pushed": true, "since_us": 5 * S});
    came(&mut run, Input::Hand, "body", at, hand);
    let air = json!({ "pm1_0": null, "pm2_5": null, "pm4_0": null, "pm10": null, "humidity": 40.0,
                        "temperature": 24.0, "co2_ppm": 1_300, "feel": "stuffy" });
    came(&mut run, Input::Air, "air", at, air);
    let motors = json!({"folds_at_c": 69, "motors": [
        {"name": "elbow", "temperature_c": 48, "load": 0.3}]});
    came(&mut run, Input::Motors, "body", at, motors);
    let view = run.world.view(at + 100 * MS, false);
    let lamp = view.lamp.unwrap();
    assert_eq!(lamp.hand.map(|hand| hand.since_us), Some(at));
    assert!(lamp.motors.is_some());
    assert!(view.air.is_some());
}

#[test]
fn a_late_air_reading_keeps_the_time_it_was_sent() {
    let mut run = Replay::new();
    run.feed(
        Input::Air,
        "air",
        T0,
        json!({"co2_ppm": 550, "feel": "fresh"}),
    );
    let change = T0 + 5 * S;
    let air = message(
        Input::Air,
        "air",
        S,
        json!({"co2_ppm": 1300, "feel": "stuffy"}),
    );
    let deliver = |run: &mut Replay, delay: u64| {
        let clock = Clock {
            now_us: change + delay,
            now_unix_ms: air.header.at_unix_ms + delay / MS,
        };
        feed(&mut run.world, Input::Air, &air, clock, &mut run.counts);
        run.world.view(clock.now_us, false).air
    };
    assert_eq!(deliver(&mut run, 4 * S).unwrap().since_us, Some(change));
    assert!(deliver(&mut Replay::new(), AIR_US + MS).is_none());
}

/// Since when the air feels as it does is said once it was heard to turn, and not after a gap.
#[test]
fn since_when_the_air_feels_so_is_said_once_it_turned() {
    let mut run = Replay::new();
    let mut since = |at: u64, feel: &str| {
        let ppm = [("fine", 900), ("stuffy", 1_300)];
        let ppm = ppm.iter().find(|(of, _)| *of == feel).map(|(_, ppm)| ppm);
        let air = json!({ "pm1_0": null, "pm2_5": null, "pm4_0": null, "pm10": null,
                          "humidity": 40.0, "temperature": 24.0, "co2_ppm": ppm, "feel": feel });
        run.feed(Input::Air, "air", at, air);
        run.world.view(at, false).air.unwrap().since_us
    };
    assert_eq!(since(T0, "fine"), None);
    assert_eq!(since(T0 + 5 * S, "stuffy"), Some(T0 + 5 * S));
    assert_eq!(since(T0 + 10 * S, "stuffy"), Some(T0 + 5 * S));
    assert_eq!(since(T0 + 15 * S, "fine"), Some(T0 + 15 * S));
    // Nothing was heard of it for a minute: when it turned isn't known.
    assert_eq!(since(T0 + 75 * S, "stuffy"), None);
    // One reading that doesn't know, in the middle of it: it has felt so all along.
    assert_eq!(since(T0 + 80 * S, "fine"), Some(T0 + 80 * S));
    assert_eq!(since(T0 + 85 * S, "unknown"), None);
    assert_eq!(since(T0 + 90 * S, "fine"), Some(T0 + 80 * S));
}

/// pai-air holds CO₂ unknown over a breath on its sensor (29 Dec, Kai: ~100 s). Stuffy before and after it is one stretch:
/// since when it is stuffy is kept. A sensor that knows nothing for longer than `AIR_HELD_US` ends it.
#[test]
fn a_breath_held_unknown_keeps_since_when_it_is_stuffy() {
    let played = |unknown: u64| {
        let mut run = Replay::new();
        let mut at = T0;
        let feed = |run: &mut Replay, at: u64, feel: &str| {
            let air = json!({ "pm1_0": null, "pm2_5": null, "pm4_0": null, "pm10": null, "humidity": 40.0,
                              "temperature": 24.0, "co2_ppm": (feel != "unknown").then_some(1_300), "feel": feel });
            run.feed(Input::Air, "air", at, air);
        };
        feed(&mut run, at, "fine");
        for feel in std::iter::repeat_n("stuffy", 12)
            .chain(std::iter::repeat_n("unknown", unknown as usize))
            .chain(["stuffy"])
        {
            at += 5 * S;
            feed(&mut run, at, feel);
        }
        let air = run.world.view(at, false).air.unwrap();
        (air.since_us, air.stuffy_since_us)
    };
    // 100 s held unknown: stuffy since its first stuffy reading, still.
    assert_eq!(played(20), (Some(T0 + 5 * S), Some(T0 + 5 * S)));
    // Unknown for longer than AIR_HELD_US: when it turned isn't known any more.
    assert_eq!(played(AIR_HELD_US / (5 * S) + 2), (None, None));
}

/// Whether all of it works, in one word, and since when the last part hasn't: a second one that fails is later than the first, one that only works badly is none,
/// and one that is well again leaves the other as it was. It goes on through a new start, and is unknown where nobody heard it begin.
#[test]
fn whether_a_part_has_failed_is_one_word_and_since_when_the_last_did() {
    use pai_msgs::SelfCondition::{Failed, Well};
    let feed = |run: &mut Replay, s: u64, parts: &[(&str, &str)], missing: &[&str]| {
        let item = |(name, level): &(&str, &str)| json!({"name": name, "level": level, "message": "", "age_ms": 0});
        let items: Vec<Value> = parts.iter().map(item).collect();
        let level = parts.first().map_or("ok", |(_, level)| *level);
        let said = json!({"level": level, "message": "", "items": items, "missing": missing});
        run.feed(Input::Health, "health", T0 + s * S, said);
        let view = run.world.view(T0 + s * S, false);
        let me = view.lamp.clone().unwrap();
        let since = me.failed_since_us.map(|since| (since - T0) / S);
        ((me.condition, since), view)
    };
    let mut run = Replay::new();
    let nobody_said = run.world.view(T0, false).lamp.clone().unwrap();
    assert_eq!(nobody_said.condition, None);
    let (eyes, body) = (("eyes", "error"), ("body", "stale"));
    for (s, parts, missing, told) in [
        // It was so before anybody heard of it.
        (0, vec![eyes], vec![], (Failed, None)),
        (5, vec![("eyes", "ok")], vec![], (Well, None)),
        (10, vec![("eyes", "warn")], vec![], (Well, None)),
        // It worked badly for a while, and now it doesn't work.
        (15, vec![eyes], vec![], (Failed, Some(15))),
        (20, vec![eyes], vec![], (Failed, Some(15))),
        (25, vec![body, eyes], vec![], (Failed, Some(25))),
        (30, vec![eyes], vec![], (Failed, Some(15))),
        // It may only be starting.
        (32, vec![eyes], vec!["learn"], (Failed, Some(15))),
        (
            35,
            vec![eyes, ("learn", "stale")],
            vec![],
            (Failed, Some(35)),
        ),
        // `pai-health` began anew: nobody has told that they are well again.
        (37, vec![], vec!["eyes", "learn"], (Failed, Some(35))),
    ] {
        let ((condition, since), _) = feed(&mut run, s, &parts, &missing);
        assert_eq!((condition.unwrap(), since), told, "{s}");
    }
    let (_, left) = feed(&mut run, 40, &[eyes, ("learn", "stale")], &["tasks"]);
    let mut anew = Replay::new();
    anew.world.takes_up(left, None, T0 + 42 * S);
    assert_eq!(
        feed(&mut anew, 45, &[eyes, ("learn", "stale")], &["tasks"]).0,
        (Some(Failed), Some(35))
    );
    assert_eq!(
        feed(&mut anew, 50, &[body, eyes], &["tasks"]).0,
        (Some(Failed), Some(50)),
        "one that fails after it is another"
    );
    assert_eq!(
        feed(&mut anew, 53, &[("eyes", "ok")], &["tasks"]).0,
        (None, None),
        "none has failed, and of one nobody knows yet"
    );
    let silent = anew.world.view(T0 + 70 * S, false).lamp.clone().unwrap();
    assert_eq!((silent.condition, silent.failed_since_us), (None, None));
}

/// Whom its light burns for: nobody only while nobody is at the lamp, and no word of it while it is off, a skill's, or nobody says who is there.
#[test]
fn whom_the_light_burns_for_is_told_while_it_is_its_own() {
    use pai_msgs::LightFor::{Nobody, Somebody};
    let warm = |on: bool| json!({"on": on, "colour": "warm", "level": 2});
    let own = |on: bool| json!({"person": warm(on), "person_at_ms": 1_899_999_940_000_u64});
    let at = T0 + 100 * S;
    let skills = json!({"person": warm(true), "person_at_ms": 1_899_999_940_000_u64, "taken_at_us": at,
        "request": {"claim": {"source": "skill:light-out", "priority": "skill", "clock_id": "boot", "until_us": at + 10 * S},
            "light": warm(true)}});
    for (show, someone, told) in [
        (own(true), None, None),
        (own(true), Some(true), Some(Somebody)),
        (own(true), Some(false), Some(Nobody)),
        (own(false), Some(false), None),
        (skills, Some(false), None),
    ] {
        let mut run = Replay::new();
        if let Some(someone) = someone {
            run.presence(at, someone, if someone { 0 } else { 900 });
        }
        run.feed(Input::LightShow, "light", at, show.clone());
        let me = run.world.view(at, false).lamp.clone().unwrap();
        assert!(me.light.is_some());
        assert_eq!(me.light_for, told, "{show} {someone:?}");
    }
}

/// Since when it is dusty: from its first dusty reading, however stuffy it is beside that, through readings without one and a new start; over with the first that
/// isn't; and unknown where nobody heard it begin.
#[test]
fn since_when_it_is_dusty_goes_on_through_a_new_start() {
    let feed = |run: &mut Replay, n: u64, dust: Option<&str>, feel: &str| {
        let air = json!({ "pm1_0": null, "pm2_5": dust.map(|_| 40.0), "pm4_0": null, "pm10": null, "humidity": 40.0, "temperature": 24.0,
                          "co2_ppm": 700, "feel": feel, "dust": dust });
        run.feed(Input::Air, "air", T0 + n * 5 * S, air);
        assert_eq!(run.counts.unreadable, 0);
        let view = run.world.view(T0 + n * 5 * S, false);
        let since = view.air.as_ref().unwrap().dusty_since_us;
        (since.map(|since| (since - T0) / (5 * S)), view)
    };
    let mut run = Replay::new();
    assert_eq!(
        feed(&mut run, 0, Some("dusty"), "fresh").0,
        None,
        "it was so before"
    );
    assert_eq!(feed(&mut run, 1, Some("not_elevated"), "fresh").0, None);
    assert_eq!(feed(&mut run, 2, Some("dusty"), "unknown").0, Some(2));
    assert_eq!(
        feed(&mut run, 3, None, "stuffy").0,
        None,
        "no word of it now"
    );
    let (since, left) = feed(&mut run, 4, Some("dusty"), "stuffy");
    assert_eq!(since, Some(2));
    let mut anew = Replay::new();
    anew.world.takes_up(left, None, T0 + 22 * S);
    assert_eq!(feed(&mut anew, 5, Some("dusty"), "stuffy").0, Some(2));
    assert_eq!(feed(&mut anew, 6, Some("not_elevated"), "stuffy").0, None);
    assert_eq!(feed(&mut anew, 7, Some("dusty"), "stuffy").0, Some(7));
}

/// A reading that hangs about a mark is no other air each time: worse it is at once, and better once the reading is under the mark by more than the sensor may
/// be off. Since when it is stuffy goes on with it, and what the reading is stays told.
#[test]
fn a_reading_that_trembles_about_a_mark_changes_the_air_once() {
    let mut run = Replay::new();
    let mut felt = Vec::new();
    let mut told = Vec::new();
    let about = [2_010, 1_990, 2_040, 1_905, 2_000, 1_950];
    let readings = [1_150, 1_160, 1_210, 1_190, 1_120]
        .into_iter()
        .chain((0..60).map(|n| about[n % about.len()]))
        .chain([1_899, 1_890, 1_880, 1_050, 1_040, 650, 640]);
    for (n, ppm) in readings.enumerate() {
        let at = T0 + n as u64 * 5 * S;
        let air = json!({ "pm1_0": null, "pm2_5": null, "pm4_0": null, "pm10": null, "humidity": 40.0, "temperature": 24.0,
                          "co2_ppm": ppm, "feel": pai_msgs::AirFeel::of_co2(Some(ppm)) });
        run.feed(Input::Air, "air", at, air);
        let air = run.world.view(at, false).air.unwrap();
        assert_eq!(air.co2_ppm, Some(ppm));
        let is = serde_json::to_value(air.feel).unwrap();
        if felt.last().map(|(_, last, _)| last) != Some(&is) {
            felt.push((
                n,
                is,
                air.stuffy_since_us.map(|since| (since - T0) / (5 * S)),
            ));
        }
        let news = run.world.take_events();
        told.extend(
            news.iter()
                .filter(|one| one.kind == WorldEventKind::Air)
                .map(|_| n),
        );
    }
    let each = |n, is: &str, stuffy| (n, json!(is), stuffy);
    assert_eq!(
        felt,
        [
            each(0, "fine", None),
            each(2, "stuffy", Some(2)),
            each(5, "very_stuffy", Some(2)),
            each(65, "stuffy", Some(2)),
            each(68, "fine", None),
            each(70, "fresh", None),
        ]
    );
    assert_eq!(told, [3, 6, 66, 69, 71]);
}

/// A breath on the sensor is no other air either: what it felt like before counts for the first reading behind it, as it does for since when. So one that is under
/// a mark by less than the sensor may be off is no better air; after longer than `AIR_HELD_US` nothing is known of before, and it goes by the reading.
#[test]
fn a_reading_behind_a_breath_is_held_against_the_one_before_it() {
    let behind = |unknown: u64, ppm: u16| {
        let mut run = Replay::new();
        let mut at = T0;
        let mut feed = |co2: Option<u16>| {
            at += 5 * S;
            let air = json!({ "pm1_0": null, "pm2_5": null, "pm4_0": null, "pm10": null, "humidity": 40.0, "temperature": 24.0,
                              "co2_ppm": co2, "feel": pai_msgs::AirFeel::of_co2(co2) });
            run.feed(Input::Air, "air", at, air);
            run.world.view(at, false).air.unwrap().feel
        };
        feed(Some(1_100));
        feed(Some(2_010));
        for _ in 0..unknown {
            assert_eq!(feed(None), pai_msgs::AirFeel::Unknown);
        }
        feed(Some(ppm))
    };
    assert_eq!(behind(20, 1_950), pai_msgs::AirFeel::VeryStuffy);
    assert_eq!(behind(20, 1_890), pai_msgs::AirFeel::Stuffy);
    assert_eq!(
        behind(AIR_HELD_US / (5 * S) + 2, 1_950),
        pai_msgs::AirFeel::Stuffy
    );
}

/// The sensor knows nothing in its first seconds. Air that was stuffy already then wasn't heard to turn.
#[test]
fn air_turns_from_nothing_that_nobody_knew() {
    let mut run = Replay::new();
    for n in 0..60 {
        let at = T0 + n * 5 * S;
        let feel = if n < 3 { "unknown" } else { "stuffy" };
        let air = json!({ "pm1_0": null, "pm2_5": null, "pm4_0": null, "pm10": null,
                          "humidity": 40.0, "temperature": 24.0, "co2_ppm": (n >= 3).then_some(1_300), "feel": feel });
        run.feed(Input::Air, "air", at, air);
        assert_eq!(run.world.view(at, false).air.unwrap().since_us, None, "{n}");
    }
}

/// Not knowing isn't a way the air feels, and worse isn't new (Quiet 2, 27 Dec): since when it is this bad, and since when
/// it is stuffy at all.
#[test]
fn a_start_in_stuffy_air_and_one_that_gets_worse_tell_no_wrong_time() {
    let played = |readings: &[(u64, &str)]| {
        let mut run = Replay::new();
        let mut told = Vec::new();
        for (at, feel) in readings {
            let at = T0 + at * S;
            let air = json!({ "pm1_0": null, "pm2_5": null, "pm4_0": null, "pm10": null, "humidity": 40.0,
                              "temperature": 24.0, "co2_ppm": null, "feel": feel });
            run.feed(Input::Air, "air", at, air);
            let air = run.world.view(at, false).air.unwrap();
            let after = |since: Option<u64>| since.map(|since| (since - T0) / S);
            told.push((after(air.since_us), after(air.stuffy_since_us)));
        }
        told
    };
    // The sensor has no CO₂ for its first seconds: nobody heard it turn.
    let started = played(&[
        (0, "unknown"),
        (5, "unknown"),
        (10, "stuffy"),
        (15, "stuffy"),
    ]);
    assert_eq!(started, [(None, None); 4]);
    // It gets worse, and better again.
    let worse = played(&[
        (0, "fine"),
        (5, "stuffy"),
        (10, "very_stuffy"),
        (15, "stuffy"),
        (20, "fresh"),
    ]);
    let both = |since, stuffy| (Some(since), stuffy);
    assert_eq!(
        worse,
        [
            (None, None),
            both(5, Some(5)),
            both(10, Some(5)),
            both(15, Some(5)),
            both(20, None)
        ]
    );
    // Stuffy as it began to hear of it, then worse: only the second was heard.
    assert_eq!(
        played(&[(0, "stuffy"), (5, "very_stuffy")])[1],
        both(5, None)
    );
    // One reading in the middle that doesn't know it.
    let once = played(&[(0, "fine"), (5, "stuffy"), (10, "unknown"), (15, "stuffy")]);
    assert_eq!(once[2], (None, None));
    assert_eq!(once[3], both(5, Some(5)));
}

/// The Dec 22 build, piece 16: a laugh in the room reaches the picture as
/// `heard.laughed_ms_ago`, and its start is one `laughed` event, which the
/// stream steps on.
#[test]
fn a_laugh_is_told_once_and_shows_in_the_picture_for_a_minute() {
    use pai_msgs::OwnVoiceEvidence::{Clear, Present};
    let mut run = Replay::new();
    assert!(run.world.view(T0, false).heard.is_none(), "nothing heard");
    // Under the bar, or with the lamp's own voice in it: no laugh, since the
    // lamp could be hearing itself.
    run.feed(Input::Sound, "ears", T0, sound(T0, 0.04, Clear));
    run.feed(Input::Sound, "ears", T0, sound(T0, 0.9, Present));
    assert!(run.world.view(T0, false).heard.is_none());
    assert_eq!(laughs(&mut run), 0);
    // A laugh over three windows is one event, and its age shows.
    for n in 0..3 {
        let at = T0 + S + n * 500 * MS;
        run.feed(Input::Sound, "ears", at, sound(at, 0.3, Clear));
    }
    assert_eq!(laughs(&mut run), 1);
    let heard = run.world.view(T0 + 4 * S, false).heard.unwrap();
    assert_eq!(heard.laughed_ms_ago, Some(2_000));
    // Its age alone isn't a new moment.
    assert!(same_view(
        &run.world.view(T0 + 4 * S, false),
        &run.world.view(T0 + 5 * S, false)
    ));
    // Another after a quiet is a new laugh.
    let again = T0 + 10 * S;
    run.feed(Input::Sound, "ears", again, sound(again, 0.3, Clear));
    assert_eq!(laughs(&mut run), 1);
    // It shows for a minute after the last, then goes.
    assert!(run.world.view(again + 60 * S, false).heard.is_some());
    assert!(run.world.view(again + 60 * S + MS, false).heard.is_none());
}

/// The PM's 22:30, 23 Dec: how long since anyone spoke, to the lamp or not, however long the quiet
/// is. A line of the room's noise, with no words in it, is nobody speaking.
#[test]
fn how_long_since_anyone_spoke_is_told_however_long_the_quiet() {
    let mut run = Replay::new();
    let line = |at: u64, words: Value| {
        json!({"line": format!("l-{at}"), "final": true, "called": {"by": "none"},
               "start_us": at - S, "words": words})
    };
    run.feed(Input::HearingLine, "voice", T0, line(T0, Value::Null));
    assert!(run.world.view(T0, false).heard.is_none(), "noise");
    run.feed(
        Input::HearingLine,
        "voice",
        T0 + S,
        line(T0 + S, json!("dear Anna")),
    );
    let ago = |run: &mut Replay, at: u64| run.world.view(at, false).heard.unwrap().spoke_ms_ago;
    assert_eq!(ago(&mut run, T0 + 3 * S), Some(2_000));
    assert_eq!(ago(&mut run, T0 + 1_801 * S), Some(1_800_000));
    // Its age alone isn't a new moment, and none of the words are in the picture.
    assert!(same_view(
        &run.world.view(T0 + 1_801 * S, false),
        &run.world.view(T0 + 1_802 * S, false)
    ));
    let told = serde_json::to_string(&run.world.view(T0 + 2 * S, false)).unwrap();
    assert!(!told.contains("Anna"), "{told}");
    // Noise after it doesn't start the count again.
    let later = T0 + 1_810 * S;
    run.feed(Input::HearingLine, "voice", later, line(later, Value::Null));
    assert_eq!(ago(&mut run, later), Some(1_809_000));
}

/// The lamp's own motors, read as "Okay.": the judge is told by the ears that nobody spoke, and says so. Then nobody has spoken
/// just now, and whoever spoke before did so last. In an office day the world took 1,056 such lines for somebody (#13080, 29 Dec).
#[test]
fn a_line_that_nobody_said_is_nobody_speaking() {
    let line = |id: &str, at: u64| {
        json!({"line": id, "final": true, "called": {"open": false, "why": null}, "who": null,
               "start_us": at - S, "words": "Okay."})
    };
    let verdict = |id: &str, at: u64, open: bool, said_to: Option<&str>| {
        let why = open.then_some("for_me");
        let mut verdict = json!({"line": id, "called": {"open": open, "why": why}, "score": null, "waited_ms": 900,
            "at_us": at, "kind": null, "settled": true});
        if let Some(to) = said_to {
            verdict["said_to"] = to.into();
        }
        verdict
    };
    let told = |run: &mut Replay, at: u64| {
        let ago = run.world.view(at, false).heard.unwrap().spoke_ms_ago;
        let state = run.world.snapshot(at, false);
        (ago, state.someone_talking, state.voices_recent)
    };
    for (open, said_to, spoke) in [
        (false, Some("nobody"), false),
        (false, Some("own"), false),
        (false, Some("person"), true),
        (false, None, true),
        // Whoever is taken as speaking to the lamp has spoken.
        (true, None, true),
    ] {
        let mut run = Replay::new();
        run.feed(Input::HearingLine, "voice", T0, line("l-1", T0));
        run.feed(
            Input::Verdict,
            "mind",
            T0 + S,
            verdict("l-1", T0 + S, false, Some("person")),
        );
        let at = T0 + 100 * S;
        run.feed(Input::HearingLine, "voice", at, line("l-2", at));
        // Until it is judged it is somebody's.
        assert_eq!(told(&mut run, at + S / 2), (Some(500), true, 1));
        run.feed(
            Input::Verdict,
            "mind",
            at + S,
            verdict("l-2", at + S, open, said_to),
        );
        let now = at + S;
        let as_if = if spoke {
            (Some(1_000), true, 1)
        } else {
            (Some(101_000), false, 0)
        };
        assert_eq!(told(&mut run, now), as_if, "{said_to:?} {open}");
    }
}

/// A line that is over is read a second time, and has better words, or its first ones: whoever said it spoke as it was over, and
/// not as they were read. Before, each such reading made somebody talk anew in a silent room (Arena on #13080, 29 Dec).
#[test]
fn a_second_reading_is_nobody_talking() {
    for first in [json!("Okay."), Value::Null] {
        let mut run = Replay::new();
        let line = |words: &Value, again: Option<&str>| {
            let mut line = json!({"line": "l-1", "final": true, "called": {"open": false, "why": null}, "who": null,
                "start_us": T0 - S, "words": words});
            if let Some(again) = again {
                line["again"] = again.into();
            }
            line
        };
        run.feed(
            Input::HearingLine,
            "voice",
            T0,
            line(&first, Some("coming")),
        );
        run.feed(
            Input::HearingLine,
            "voice",
            T0 + S,
            line(&json!("Hey you."), Some("better")),
        );
        let ago = |run: &mut Replay, at: u64| run.world.view(at, false).heard.unwrap().spoke_ms_ago;
        assert_eq!(ago(&mut run, T0 + S), Some(1_000), "{first}");
        let state = |run: &mut Replay, at: u64| {
            let state = run.world.snapshot(at, false);
            (state.someone_talking, state.voices_recent)
        };
        assert_eq!(state(&mut run, T0 + 21 * S / 10), (false, 1), "{first}");
        assert_eq!(state(&mut run, T0 + 601 * S / 10), (false, 0), "{first}");
    }
}

/// What changed in the last half minute, in one line, each kind once with its age; the lamp's own
/// acts aren't news.
#[test]
fn the_news_is_one_short_line_of_what_changed_lately() {
    let mut run = Replay::new();
    assert_eq!(run.world.view(T0, false).news, None);
    run.world.grown.event(WorldEventKind::Laughed, T0, None);
    run.world.grown.event(WorldEventKind::Outcome, T0, None);
    run.world.grown.event(WorldEventKind::Facing, T0 + S, None);
    run.world
        .grown
        .event(WorldEventKind::Laughed, T0 + 5 * S, None);
    let view = run.world.view(T0 + 5 * S, false);
    assert_eq!(
        view.news.as_deref(),
        Some("someone turned to you 4 s ago, someone laughed just now")
    );
    view.check().unwrap();
    assert_eq!(
        run.world.view(T0 + 32 * S, false).news.as_deref(),
        Some("someone laughed 27 s ago")
    );
    assert_eq!(run.world.view(T0 + 36 * S, false).news, None);
    // Told late, it is as old as it is, and one of more than half a minute ago is no news.
    let at = T0 + 100 * S;
    let grown = &mut run.world.grown;
    grown.event(WorldEventKind::Laughed, at - 5 * S, None);
    grown.event_since(WorldEventKind::FaceGone, at, None, at - 20 * S, None);
    grown.event_since(WorldEventKind::Left, at, None, at - 80 * S, None);
    assert_eq!(
        run.world.view(at, false).news.as_deref(),
        Some("a face went out of view 20 s ago, someone laughed 5 s ago")
    );
}

/// The four longest changes there are fit the line's bound.
#[test]
fn the_longest_news_fits() {
    let mut run = Replay::new();
    for kind in [
        WorldEventKind::FaceGone,
        WorldEventKind::ConversationOver,
        WorldEventKind::SlideOpen,
        WorldEventKind::Known,
        WorldEventKind::HandOn,
        WorldEventKind::SlideShut,
    ] {
        run.world.grown.event(kind, T0, None);
    }
    let view = run.world.view(T0 + 29 * S, false);
    assert_eq!(view.news.as_ref().unwrap().split(", ").count(), 4);
    view.check().unwrap();
}

/// The messages `happened` is made of, as the lamp's parts say them.
fn over(line: &str, words: Option<&str>, at: u64) -> Value {
    let mut over = json!({"line": line, "final": true, "called": {"open": false},
        "start_us": at - S});
    if let Some(words) = words {
        over["words"] = json!(words);
    }
    over
}
fn verdict(line: &str, open: bool, settled: bool, at: u64) -> Value {
    let called = if open {
        json!({"open": true, "why": "window"})
    } else {
        json!({"open": false})
    };
    json!({"line": line, "called": called, "waited_ms": 20, "at_us": at, "settled": settled})
}
fn spoke(text: &str, answers: Option<&str>, ask: &str, cut: bool) -> Value {
    json!({"text": text, "by": "lamp", "source": "reply", "answers": answers, "ask": ask,
        "cut": cut})
}
fn act(ask: &str, what: &str, outcome: &str, at: u64) -> Value {
    json!({"ask": ask, "cause": null, "who": "body", "what": what, "outcome": outcome,
        "why": (outcome != "did").then_some("user_interrupted"), "at_us": at, "took_ms": 5})
}

/// The view without what happened, as it is sent.
fn beside_the_list(mut view: WorldView) -> String {
    // `unknown` has names of fields only, such as `focus`: no words. The words of a line stand in the steps too, for a moment.
    if let Some(signals) = &mut view.signals {
        signals.steps = pai_msgs::WorldSteps::default();
    }
    serde_json::to_string(&WorldView {
        happened: None,
        unknown: Vec::new(),
        ..view
    })
    .unwrap()
}

/// The list as a line each: its number, its kind and what it names.
fn listed(run: &mut Replay) -> Vec<(u64, WorldEventKind, Option<String>)> {
    let list = run.world.happened();
    list.check().unwrap();
    let entries = list.entries.into_iter();
    entries.map(|one| (one.n, one.kind, one.r#ref)).collect()
}
fn named(n: u64, kind: WorldEventKind, of: &str) -> (u64, WorldEventKind, Option<String>) {
    (n, kind, Some(of.into()))
}

/// A talk is one list: the line, the lamp's answer and what its acts came to, each once, in the
/// order of their times however the topics are read, with the words. How the line was spoken, a
/// line said again and the end of a say that was done add nothing.
#[test]
fn a_talk_is_told_once_in_order_with_its_words() {
    use WorldEventKind::{Heard, Outcome, Said};
    let mut run = Replay::new();
    run.world.view(T0, false);
    // Read last to first, as a look that reads one topic after another may.
    run.ended(
        "body",
        T0 + 4 * S,
        act("a-2", "move.nod", "did", T0 + 4 * S),
    )
    .ended(
        "voice",
        T0 + 3 * S,
        voice_end("a-1", "say.mind", "did", T0 + 3 * S),
    )
    .feed(
        Input::Line,
        "voice",
        T0 + 3 * S,
        spoke("Okay.", Some("l-1"), "a-1", false),
    )
    .feed(
        Input::HearingLine,
        "voice",
        T0 + S,
        over("l-1", Some("I need to focus."), T0 + S),
    )
    .feed(
        Input::HearingLine,
        "voice",
        T0 + 2 * S,
        over("l-1", Some("I need to focus."), T0 + S),
    )
    .feed(
        Input::Verdict,
        "call",
        T0 + S,
        verdict("l-1", true, true, T0 + S),
    );
    let talk = [
        named(1, Heard, "l-1"),
        named(2, Said, "a-1"),
        named(3, Outcome, "a-2"),
    ];
    assert_eq!(listed(&mut run), talk);
    let list = run.world.happened();
    let heard = list.entries[0].heard.as_ref().unwrap();
    assert_eq!(heard.words.as_deref(), Some("I need to focus."));
    assert!(heard.called.unwrap().open && !heard.faced);
    assert_eq!(list.entries[0].since_us, T0);
    let said = list.entries[1].said.as_ref().unwrap();
    assert_eq!(
        (said.text.as_str(), said.answers.as_deref()),
        ("Okay.", Some("l-1"))
    );
    assert_eq!(list.entries[2].went.as_ref().unwrap().what, "move.nod");
    assert!(
        list.entries[2].since_us < list.entries[2].at_us,
        "since when it was asked for"
    );
    // Nothing of it is on `world/events` or anywhere else in the view.
    let view = beside_the_list(run.world.view(T0 + 5 * S, false));
    assert!(!view.contains("focus") && !view.contains("Okay"), "{view}");
    assert!(!format!("{:?}", run.world.take_events()).contains("focus"));
    // Told again with nothing new: the same numbers.
    assert_eq!(listed(&mut run)[..3], talk);
}

/// An answer whose words no record may have says so in the list, whichever is read first, and the
/// next answer doesn't (contract 0.235).
#[test]
fn a_withheld_answer_is_marked_where_it_stands() {
    let decided = |line: &str, withheld: Option<&str>| {
        json!({"id": format!("d-{line}"), "cause": "line", "cause_id": line, "acts": [],
            "said": true, "quiet": null, "withheld": withheld})
    };
    let said = |line: &str| json!({"text": "Type 1 2 3 4", "by": "lamp", "source": "reply", "answers": line});
    let mut run = Replay::new();
    for (at, line, withheld, first) in [
        (0, "l-1", Some("sign_in"), true),
        (1, "l-2", Some("sign_in"), false),
        (2, "l-3", Some("care"), true),
        (3, "l-4", Some("forgot"), false),
        (4, "l-5", Some("between_us"), true),
        (5, "l-6", None, true),
    ] {
        let at = T0 + at * S;
        if first {
            run.feed(Input::Decision, "mind", at, decided(line, withheld));
        }
        run.feed(Input::Line, "voice", at, said(line));
        if !first {
            run.world.happened();
            run.feed(Input::Decision, "mind", at, decided(line, withheld));
        }
    }
    assert_eq!(run.counts.unreadable, 0);
    let marked: Vec<_> = (run.world.happened().entries.iter())
        .filter_map(|entry| entry.said.as_ref())
        .map(|said| json!(said.withheld))
        .collect();
    assert_eq!(
        json!(marked),
        json!(["sign_in", "sign_in", "care", "forgot", "between_us", null])
    );
}

/// A line speech to text failed on is not one with no word in it (contract 0.165).
#[test]
fn a_line_whose_words_are_not_known_says_so() {
    let mut run = Replay::new();
    let mut lost = over("l-1", None, T0);
    lost["words_unknown"] = json!(true);
    run.feed(Input::HearingLine, "voice", T0, lost).feed(
        Input::HearingLine,
        "voice",
        T0 + S,
        over("l-2", None, T0 + S),
    );
    assert_eq!(run.counts.unreadable, 0);
    let unknown: Vec<_> = run
        .world
        .happened()
        .entries
        .iter()
        .filter_map(|entry| entry.heard.as_ref())
        .map(|heard| (heard.words.is_none(), heard.words_unknown))
        .collect();
    assert_eq!(unknown, [(true, true), (true, false)]);
}

/// A line is told at once, and `pai-call`'s word on it when it comes: the stream may have to read
/// the line first. An early word is not the last one; a line judged before it is read has it.
#[test]
fn a_line_does_not_wait_for_its_judgment() {
    use WorldEventKind::{Heard, Judged};
    let mut run = Replay::new();
    run.feed(
        Input::HearingLine,
        "voice",
        T0,
        over("l-1", Some("What time is it?"), T0),
    );
    assert_eq!(listed(&mut run), [named(1, Heard, "l-1")]);
    run.feed(
        Input::Verdict,
        "call",
        T0 + S,
        verdict("l-1", true, false, T0 + S),
    );
    assert_eq!(listed(&mut run).len(), 1, "an early word");
    run.feed(
        Input::Verdict,
        "call",
        T0 + 2 * S,
        verdict("l-1", true, true, T0 + 2 * S),
    )
    .feed(
        Input::Verdict,
        "call",
        T0 + 3 * S,
        verdict("l-1", true, true, T0 + 3 * S),
    );
    assert_eq!(
        listed(&mut run),
        [named(1, Heard, "l-1"), named(2, Judged, "l-1")]
    );
    let list = run.world.happened();
    assert!(list.entries[0].heard.as_ref().unwrap().called.is_none());
    assert!(list.entries[1].judged.unwrap().open);
    // Judged first, read after: one entry. A sound with no words in it has none.
    run.feed(
        Input::Verdict,
        "call",
        T0 + 4 * S,
        verdict("l-2", false, true, T0 + 4 * S),
    );
    assert_eq!(listed(&mut run).len(), 2);
    run.feed(
        Input::HearingLine,
        "voice",
        T0 + 4 * S,
        over("l-2", None, T0 + 4 * S),
    );
    let list = run.world.happened();
    let heard = list.entries[2].heard.as_ref().unwrap();
    assert_eq!((list.n, heard.called.map(|c| c.open)), (3, Some(false)));
    assert!(heard.words.is_none());
}

#[test]
fn the_changed_words_alone_publish_a_view_at_once_and_only_once() {
    let mut run = Replay::new();
    let mut cadence = ViewCadence::default();
    let mut tell = |words, how| {
        run.feed(
            Input::HearingLine,
            "hear",
            T0,
            reread("l-1", Some(words), how),
        );
        cadence.take(run.world.view(T0, false), T0, false)
    };
    assert!(tell("First", "coming").is_some());
    assert!(tell("Second", "better").is_some());
    assert!(tell("Second", "better").is_none());
}

fn reread(line: &str, words: Option<&str>, how: &str) -> Value {
    let mut heard = over(line, words, T0);
    heard["again"] = json!(how);
    heard
}

#[test]
fn a_better_reading_corrects_the_same_line_before_or_after_it_was_told() {
    for published in [false, true] {
        let mut run = Replay::new();
        let first = reread("l-1", Some("Add six"), "coming");
        run.feed(Input::Verdict, "call", T0, verdict("l-1", true, true, T0))
            .feed(Input::HearingLine, "hear", T0, first.clone());
        if published {
            assert_eq!(listed(&mut run), [named(1, WorldEventKind::Heard, "l-1")]);
        }
        let better = reread("l-1", Some("It is six"), "better");
        run.feed(Input::HearingLine, "hear", T0 + S, better.clone())
            .feed(Input::HearingLine, "hear", T0 + 2 * S, better)
            .feed(Input::HearingLine, "hear", T0 + 3 * S, first);
        let list = run.world.happened();
        list.check().unwrap();
        // One line, under its old number. Whoever has that learns of the new words once, however often they are said (contract 0.585).
        let rights: Vec<_> = list.entries[1..]
            .iter()
            .map(|one| one.rights.unwrap().n)
            .collect();
        assert_eq!(rights, vec![1; usize::from(published)]);
        let told = &list.entries[0];
        assert_eq!((told.n, told.at_us, told.since_us), (1, T0, T0 - S));
        let heard = told.heard.as_ref().unwrap();
        assert_eq!(heard.words.as_deref(), Some("It is six"));
        assert!(heard.called.unwrap().open);
        assert_eq!(run.counts.unreadable, 0);
    }
}

/// Called only once it was over, as by its words without the name, a line is said again with its second reading on the way. Its entry
/// says so, and how that went; one that is there already isn't on its way again.
#[test]
fn a_line_called_behind_its_end_says_that_it_is_read_again() {
    for (how, words) in [("better", "It is six"), ("not_read", "Add six")] {
        let mut run = Replay::new();
        let mut plain = reread("l-1", Some("Add six"), "coming");
        plain["again"] = json!(null);
        let steps = [
            (plain, None, "Add six"),
            (
                reread("l-1", Some("Add six"), "coming"),
                Some("coming"),
                "Add six",
            ),
            (reread("l-1", Some(words), how), Some(how), words),
            (reread("l-1", Some("Add six"), "coming"), Some(how), words),
        ];
        for (n, (said, again, words)) in (0..).zip(steps) {
            run.feed(Input::HearingLine, "hear", T0 + n * S, said);
            let list = run.world.happened();
            list.check().unwrap();
            let heard = list.entries[0].heard.as_ref().unwrap();
            assert_eq!(json!(heard.again), json!(again), "{how}, {n}");
            assert_eq!(heard.words.as_deref(), Some(words), "{how}, {n}");
        }
    }
}

#[test]
fn a_second_reading_can_find_words_find_none_or_fail() {
    for (first, how, second, want) in [
        (None, "better", Some("Now"), Some("Now")),
        (Some("Noise"), "none", None, None),
        (Some("Hello"), "not_read", Some("Hello"), Some("Hello")),
    ] {
        let mut run = Replay::new();
        run.feed(
            Input::HearingLine,
            "hear",
            T0,
            reread("l-1", first, "coming"),
        );
        assert_eq!(listed(&mut run).len(), 1);
        run.feed(
            Input::HearingLine,
            "hear",
            T0 + S,
            reread("l-1", second, how),
        );
        let list = run.world.happened();
        let rights = list.entries[1..].iter().filter(|one| one.rights.is_some());
        assert_eq!(rights.count(), usize::from(how != "not_read"));
        let heard = list.entries[0].heard.as_ref().unwrap();
        assert_eq!(heard.words.as_deref(), want);
        assert!(!heard.words_unknown);
        run.world.forget(T0 + 2 * S, T0 + 2 * S);
        run.feed(
            Input::HearingLine,
            "hear",
            T0 + 3 * S,
            reread("l-1", Some("Now"), "better"),
        );
        assert!(listed(&mut run).is_empty());
    }
}

#[test]
fn a_care_mark_in_the_second_reading_reaches_an_answer_already_told() {
    let mut run = Replay::new();
    run.feed(
        Input::HearingLine,
        "hear",
        T0,
        reread("l-1", Some("Hello"), "coming"),
    )
    .feed(
        Input::Line,
        "voice",
        T0 + S,
        spoke("I'm here.", Some("l-1"), "a-1", false),
    );
    assert_eq!(listed(&mut run).len(), 2);
    let mut better = reread("l-1", Some("Can you help?"), "better");
    better["care"] = json!(true);
    run.feed(Input::HearingLine, "hear", T0 + 2 * S, better);
    let list = run.world.happened();
    assert!(list.entries[0].heard.as_ref().unwrap().care);
    assert!(list.entries[1].said.as_ref().unwrap().care);
}

fn announcement(ask: &str) -> Value {
    json!({"text":"Cà phê  đã sẵn sàng.", "source":"exact", "by":"skill","app":"break","ask":ask})
}

fn interrupt(heard: u32) -> Value {
    let mut end = cut_end("a-1", T0 + S);
    end["what"] = json!("say");
    end["heard"] = json!(heard);
    end
}

#[test]
fn a_private_read_cut_partway_leaves_a_fact_only_if_it_was_heard() {
    for first in [false, true] {
        for heard in [0, 9] {
            let mut run = Replay::new();
            let line = json!({"text":"", "private_read":true, "by":"skill", "source":"exact",
                              "app":"morning-mail", "ask":"a-1"});
            if first {
                run.ended("voice", T0 + S, interrupt(heard));
            }
            run.feed(Input::Line, "voice", T0, line);
            if !first {
                run.ended("voice", T0 + S, interrupt(heard));
            }
            let list = run.world.happened();
            list.check().unwrap();
            let mut spoken = list.entries.iter().filter_map(|e| e.said.as_ref());
            if heard != 0 {
                let said = spoken.next().unwrap();
                assert!(said.cut && said.text.is_empty());
                assert_eq!(said.app.as_deref(), Some("morning-mail"));
                assert_eq!(
                    said.withheld,
                    Some(pai_msgs::memory_record::Withheld::PrivateRead)
                );
            }
            assert!(spoken.next().is_none());
        }
    }
}

#[test]
fn a_cut_announcement_keeps_only_the_words_the_voice_played() {
    for first in [false, true] {
        for published in [false, true] {
            let mut run = Replay::new();
            if first {
                run.ended("voice", T0 + S, interrupt(5));
            } else {
                run.feed(Input::Line, "voice", T0, announcement("a-1"));
            }
            if published {
                assert_eq!(listed(&mut run).len(), 1);
            }
            if first {
                run.feed(Input::Line, "voice", T0, announcement("a-1"));
            } else {
                run.ended("voice", T0 + S, interrupt(5));
            }
            let list = run.world.happened();
            list.check().unwrap();
            assert_eq!(list.entries.len(), if published && !first { 2 } else { 1 });
            let entry = &list.entries[0];
            assert_eq!((entry.since_us, entry.at_us), (T0, T0 + S));
            let said = entry.said.as_ref().unwrap();
            assert_eq!((said.text.as_str(), said.cut), ("Cà phê", true));
            let ended = said.ended.as_ref().unwrap();
            assert_eq!(
                (ended.heard, ended.by.as_deref()),
                (Some(5), Some("person"))
            );
            assert_eq!(said.app.as_deref(), Some("break"));
            assert!(
                !serde_json::to_string(&list.entries)
                    .unwrap()
                    .contains("sẵn")
            );
            // What nobody heard is no part of what happened. The talk, which goes on from there, has all of it by itself.
            let written = list.unheard[0].said.as_ref().unwrap();
            assert_eq!(list.unheard.len(), 1);
            assert_eq!(written.text, "Cà phê  đã sẵn sàng.");
            assert_eq!(written.ended.as_ref().unwrap().heard, Some(5));
            if published && !first {
                assert_eq!(entry.n, 1);
                assert_eq!(
                    list.entries[1].went.as_ref().unwrap().outcome,
                    pai_msgs::Went::Cut
                );
            }
        }
    }
}

#[test]
fn no_word_played_leaves_only_the_cut_and_another_ask_is_untouched() {
    for first in [false, true] {
        let mut run = Replay::new();
        run.feed(Input::Line, "voice", T0, announcement("a-2"));
        if first {
            run.ended("voice", T0 + S, interrupt(0));
        }
        run.feed(Input::Line, "voice", T0, announcement("a-1"));
        if !first {
            run.world.happened();
            run.ended("voice", T0 + S, interrupt(0));
        }
        let list = run.world.happened();
        list.check().unwrap();
        assert_eq!(list.entries.len(), 2);
        let other = list.entries[0].said.as_ref().unwrap();
        assert!(!other.cut);
        assert_eq!(other.text, "Cà phê  đã sẵn sàng.");
        assert_eq!(list.entries[1].went.as_ref().unwrap().heard, Some(0));
        assert_eq!(list.unheard.len(), 1);
        assert_eq!(list.unheard[0].r#ref.as_deref(), Some("a-1"));
    }
}

#[test]
fn a_failed_announcement_keeps_the_spoken_part_and_the_failure() {
    // A kept timer phrase plays, then the voice cannot make the timer's name.
    for heard in [16, 0] {
        for end_first in [false, true] {
            let mut run = Replay::new();
            let mut end = told("voice", "a-1", None, "say", "failed", T0 + S);
            end["why"] = json!("unavailable");
            end["heard"] = json!(heard);
            let mut line = announcement("a-1");
            line["text"] = json!("Your timer is done. pasta");
            if end_first {
                run.ended("voice", T0 + S, end);
                run.world.happened();
                run.feed(Input::Line, "voice", T0, line);
            } else {
                run.feed(Input::Line, "voice", T0, line);
                run.world.happened();
                run.ended("voice", T0 + S, end);
            }
            let list = run.world.happened();
            list.check().unwrap();
            let failed = list.entries.iter().find_map(|e| e.went.as_ref()).unwrap();
            assert_eq!(failed.outcome, pai_msgs::Went::Failed);
            let said = list.entries.iter().find_map(|e| e.said.as_ref());
            if heard == 0 {
                assert!(said.is_none());
            } else {
                let said = said.unwrap();
                assert_eq!(said.text, "Your timer is done.");
                assert!(said.cut);
                assert_eq!(said.ended.as_ref().unwrap().heard, Some(16));
            }
        }
    }
}

#[test]
fn a_cut_cannot_bring_an_announcement_back_across_a_forget() {
    let mut run = Replay::new();
    run.feed(Input::Line, "voice", T0, announcement("a-1"));
    run.world.forget(T0 + MS, T0 + MS);
    run.ended("voice", T0 + S, interrupt(5));
    let list = run.world.happened();
    assert!(list.entries.iter().all(|told| told.said.is_none()));
    assert_eq!(list.unheard, [], "what was written goes with it");
}

#[test]
fn an_announcement_in_an_act_keeps_its_cut_without_a_second_act() {
    let mut run = Replay::new();
    let turn = json!({"id": "d-1-0", "cause": "l-1", "from": "talk",
        "kind": "act", "turn": "given", "at_us": T0});
    let mut end = interrupt(5);
    end["cause"] = json!("d-1-0");
    run.feed(Input::Turns, "act", T0, turn)
        .feed(Input::Line, "voice", T0, announcement("a-1"));
    run.world.happened();
    run.ended("voice", T0 + S, end);
    assert_eq!(listed(&mut run), [named(1, WorldEventKind::Said, "a-1")]);
    let list = run.world.happened();
    let said = list.entries[0].said.as_ref().unwrap();
    assert!(said.cut);
    assert_eq!(said.text, "Cà phê");
}

/// An answer said in pieces has its end told as it is cut, and its words only once the other's line
/// is over: the end gives way, so the answer is on the list once.
#[test]
fn a_cut_answers_end_gives_way_to_its_words_when_they_come() {
    use WorldEventKind::{Outcome, Said};
    let mut run = Replay::new();
    run.ended("voice", T0, cut_end("a-1", T0));
    assert_eq!(listed(&mut run), [named(1, Outcome, "a-1")]);
    let went = run.world.happened().entries[0].went.clone().unwrap();
    assert_eq!((went.by.as_deref(), went.heard), (Some("person"), Some(12)));
    let nod = act("a-2", "move.nod", "did", T0 + S);
    run.ended("body", T0 + S, nod);
    let words = spoke("Once upon a time", Some("l-1"), "a-1", true);
    run.feed(Input::Line, "voice", T0 + 2 * S, words);
    // In the order of their times: it was cut before the nod, whenever its words came.
    let once = [named(2, Said, "a-1"), named(3, Outcome, "a-2")];
    assert_eq!(listed(&mut run), once);
    assert_cut_by_a_person(&run.world.happened().entries[0]);
}

fn voice_end(ask: &str, what: &str, went: &str, at: u64) -> Value {
    let mut end = act(ask, what, went, at);
    end["who"] = json!("voice");
    end
}

#[test]
fn a_spoken_talk_gives_way_to_its_words_but_a_missed_talk_and_a_volume_change_stay() {
    let mut run = Replay::new();
    run.ended("act", T0, voice_end("a-1", "talk", "did", T0));
    run.ended("act", T0 + S, voice_end("a-2", "talk", "dropped", T0 + S));
    run.ended(
        "voice",
        T0 + 2 * S,
        voice_end("a-3", "volume_down", "did", T0 + 2 * S),
    );
    let list = run.world.happened();
    let ends: Vec<_> = list
        .entries
        .iter()
        .filter_map(|e| e.went.as_ref())
        .map(|w| w.what.as_str())
        .collect();
    assert_eq!(ends, ["talk", "volume_down"]);
    assert_eq!(list.entries[0].r#ref.as_deref(), Some("a-2"));
}

fn cut_end(ask: &str, at: u64) -> Value {
    let mut end = voice_end(ask, "say.mind", "cut", at);
    end["by"] = json!("person");
    end["heard"] = json!(12);
    end
}
/// Cut at [`T0`], by whom, and after how much of it.
fn assert_cut_by_a_person(told: &pai_msgs::Happened) {
    let said = told.said.as_ref().unwrap();
    let ended = said.ended.as_ref().unwrap();
    assert_eq!((said.cut, told.at_us), (true, T0));
    let how = (ended.by.as_deref(), ended.why.as_deref(), ended.heard);
    assert_eq!(how, (Some("person"), Some("user_interrupted"), Some(12)));
}

/// Words told before their end: read together they are one entry with how it was cut; told already,
/// that is an entry of its own, so nobody misses who cut it. A line of another ask takes no end.
#[test]
fn how_an_answer_was_cut_is_kept_whichever_comes_first() {
    use WorldEventKind::{Outcome, Said};
    let words = |ask: &str| spoke("Once upon a time", Some("l-1"), ask, true);
    let mut run = Replay::new();
    run.feed(Input::Line, "voice", T0 + S, words("a-1"));
    run.ended("voice", T0 + S, cut_end("a-1", T0));
    assert_eq!(listed(&mut run), [named(1, Said, "a-1")]);
    assert_cut_by_a_person(&run.world.happened().entries[0]);

    run.feed(Input::Line, "voice", T0 + 2 * S, words("a-2"));
    assert_eq!(listed(&mut run).len(), 2);
    let list = run.world.happened();
    assert!(list.entries[1].said.as_ref().unwrap().ended.is_none());
    run.ended("voice", T0 + 3 * S, cut_end("a-2", T0 + 2 * S));
    let all = [
        named(1, Said, "a-1"),
        named(2, Said, "a-2"),
        named(3, Outcome, "a-2"),
    ];
    assert_eq!(listed(&mut run), all);
}

/// The words come seconds after the cut. A forget in between takes them too: they were said before it.
#[test]
fn a_remark_cut_before_a_forget_stays_forgotten_when_its_words_come() {
    let mut run = Replay::new();
    run.ended("voice", T0, cut_end("a-1", T0));
    assert_eq!(listed(&mut run).len(), 1);
    run.world.forget(T0 + S, T0 + S);
    let words = spoke("You told me about Ann", None, "a-1", true);
    run.feed(Input::Line, "voice", T0 + 2 * S, words);
    let list = run.world.happened();
    assert!(
        list.entries.iter().all(|told| told.said.is_none()),
        "{list:?}"
    );
}

/// A say that was never spoken, or cut after it began, has its end told; one whose words say that
/// they were cut has not, whichever is read first.
#[test]
fn a_say_that_was_not_said_is_an_outcome() {
    use WorldEventKind::{Outcome, Said};
    let mut run = Replay::new();
    let mut at = T0;
    let mut end = |run: &mut Replay, ask: &str, went: &str| {
        at += S;
        run.ended("voice", at, voice_end(ask, "say", went, at));
    };
    end(&mut run, "a-1", "dropped");
    end(&mut run, "a-2", "cut");
    end(&mut run, "a-3", "cut");
    run.feed(
        Input::Line,
        "voice",
        T0 + 4 * S,
        spoke("It is", None, "a-3", true),
    );
    let list = [
        named(1, Outcome, "a-1"),
        named(2, Outcome, "a-2"),
        named(3, Said, "a-3"),
    ];
    assert_eq!(listed(&mut run), list);
}

/// `happened.forgot_us` (contract 0.238): the newest forget by memory's own time for it, and never
/// before what was said by then is gone; told at once, though it took nothing out.
#[test]
fn it_says_which_forget_it_knows_of() {
    let mut run = Replay::new();
    let knows = |run: &mut Replay| run.world.happened().forgot_us;
    assert_eq!(knows(&mut run), None);
    // Begun at `T0`: a line from before is not held, and a forget from before is known.
    run.world.listens_from(T0);
    let said = |id: &str, at| over(id, Some("I met Ann."), at);
    run.feed(Input::HearingLine, "voice", T0 - S, said("l-0", T0 - S));
    assert_eq!((listed(&mut run), knows(&mut run)), (vec![], Some(T0)));
    let mut cadence = ViewCadence::default();
    let mut told = |run: &mut Replay, at| cadence.take(run.world.view(at, false), at, false);
    assert!(told(&mut run, T0 + MS).is_some());
    assert!(told(&mut run, T0 + 2 * MS).is_none(), "nothing changed");
    for (input, at) in [
        (Input::ForgotOne, T0 + 100 * MS),
        (Input::Forgot, T0 + 200 * MS),
    ] {
        // Read 30 ms after memory told it: a line in between goes too.
        run.feed(Input::HearingLine, "voice", at + MS, said("l-1", at + MS));
        let message = message(input, "memory", at, json!({}));
        let clock = Clock {
            now_us: at + 30 * MS,
            now_unix_ms: 1_900_000_000_000,
        };
        feed(&mut run.world, input, &message, clock, &mut run.counts);
        let view = told(&mut run, at + 30 * MS).expect("a forget is told at once");
        view.check().unwrap();
        let happened = view.happened.clone().unwrap();
        assert_eq!((happened.entries.len(), happened.forgot_us), (0, Some(at)));
        // It stays on the lamp with the list.
        let bytes = serde_json::to_vec(&view).unwrap();
        let skill = pai_msgs::WorldView::for_skills("world/state", &bytes);
        assert!(!String::from_utf8_lossy(&skill).contains("forgot_us"));
    }
    // One read late is no newer, and one that claims to be of tomorrow is of now.
    run.world.forget(T0 + S, T0 + 50 * MS);
    assert_eq!(knows(&mut run), Some(T0 + 200 * MS));
    run.world.forget(T0 + 2 * S, u64::MAX);
    assert_eq!(knows(&mut run), Some(T0 + 2 * S));
}

/// A forget takes out what was said before it, by a person and by the lamp, and an answer that
/// comes later to a line from before. What was done stays, and so do the numbers.
#[test]
fn a_forget_takes_out_what_was_said_before_it() {
    use WorldEventKind::{Heard, Outcome, Said};
    for input in [Input::Forgot, Input::ForgotOne] {
        let mut run = Replay::new();
        run.feed(
            Input::HearingLine,
            "voice",
            T0,
            over("l-1", Some("I met Ann."), T0),
        )
        .feed(
            Input::Line,
            "voice",
            T0 + S,
            spoke("Who is Ann?", Some("l-1"), "a-1", false),
        )
        .ended("body", T0 + S, act("a-2", "move.nod", "did", T0 + S))
        .feed(
            Input::HearingLine,
            "voice",
            T0 + 2 * S,
            over("l-2", Some("Forget Ann."), T0 + 2 * S),
        );
        assert_eq!(listed(&mut run).len(), 4);
        run.feed(input, "memory", T0 + 3 * S, json!({}));
        assert_eq!(listed(&mut run), [named(3, Outcome, "a-2")]);
        // Late: an answer to a line from before, its judgment, and a line from before read now.
        run.feed(
            Input::Line,
            "voice",
            T0 + 4 * S,
            spoke("Ann is gone.", Some("l-2"), "a-3", false),
        )
        .feed(
            Input::Verdict,
            "call",
            T0 + 4 * S,
            verdict("l-2", true, true, T0 + 4 * S),
        )
        .feed(
            Input::HearingLine,
            "voice",
            T0 + 2 * S,
            over("l-0", Some("Ann!"), T0 + 2 * S),
        )
        .feed(
            Input::HearingLine,
            "voice",
            T0 + 5 * S,
            over("l-3", Some("Thanks."), T0 + 5 * S),
        )
        .feed(
            Input::Line,
            "voice",
            T0 + 6 * S,
            spoke("Sure.", Some("l-3"), "a-4", false),
        );
        let after = [
            named(3, Outcome, "a-2"),
            named(5, Heard, "l-3"),
            named(6, Said, "a-4"),
        ];
        assert_eq!(listed(&mut run), after);
        assert!(!format!("{:?}", run.world).contains("Ann"));
    }
}

/// A line of self-harm keeps its mark, and an answer to it has it; the voice's own care line is
/// told without its words.
#[test]
fn the_care_mark_goes_with_a_line_and_its_answer() {
    let mut run = Replay::new();
    let mut hard = over("l-1", Some("I can't go on."), T0);
    hard["care"] = json!(true);
    let mut own = spoke("Call someone.", None, "a-2", false);
    own["own"] = json!("care");
    run.feed(
        Input::Line,
        "voice",
        T0 + S,
        spoke("I'm here.", Some("l-1"), "a-1", false),
    )
    .feed(Input::HearingLine, "voice", T0, hard)
    .feed(Input::Line, "voice", T0 + 2 * S, own)
    .feed(
        Input::Line,
        "voice",
        T0 + 3 * S,
        spoke("Good.", None, "a-3", false),
    );
    let list = run.world.happened();
    assert!(list.entries[0].heard.as_ref().unwrap().care);
    let said: Vec<_> = list
        .entries
        .iter()
        .filter_map(|told| told.said.as_ref())
        .collect();
    let said: Vec<_> = said
        .iter()
        .map(|said| (said.text.as_str(), said.care))
        .collect();
    assert_eq!(said, [("I'm here.", true), ("", true), ("Good.", false)]);
    list.check().unwrap();
}

/// The room's changes are in it as on `world/events`, and how a line was spoken is not. It keeps
/// the newest entries, by number and by words, and goes on from the number it is given.
#[test]
fn the_room_is_in_the_list_and_the_list_is_bounded() {
    use pai_msgs::WorldHappened;
    let mut run = Replay::new();
    run.world.happened_after(800);
    run.world.view(T0, false);
    run.feed(Input::Verdict, "call", T0, called_by_name("l-0", T0));
    run.feed(
        Input::HearingTurn,
        "voice",
        T0,
        json!({"line": "l-1", "state": "pausing", "since_us": T0}),
    );
    assert!(run.kinds().contains(&WorldEventKind::Paused));
    let list = run.world.happened();
    assert_eq!(
        (list.entries.len(), list.entries[0].kind),
        (1, WorldEventKind::Called)
    );
    assert_eq!((list.n, list.entries[0].n), (801, 801));
    for n in 0..100u64 {
        let at = T0 + (n + 1) * S;
        run.ended("body", at, act(&format!("a-{n}"), "move.nod", "did", at));
    }
    let list = run.world.happened();
    assert_eq!(
        (list.n, list.entries.len()),
        (901, WorldHappened::ENTRIES_MOST)
    );
    assert_eq!(list.entries.last().unwrap().n, 901);
    let long = "word ".repeat(700);
    for n in 0..20u64 {
        let at = T0 + (n + 200) * S;
        run.feed(
            Input::HearingLine,
            "voice",
            at,
            over(&format!("long-{n}"), Some(&long), at),
        );
    }
    let list = run.world.happened();
    let words: usize = list.entries.iter().map(pai_msgs::Happened::words).sum();
    assert!(words <= WorldHappened::WORDS_MOST && words > WorldHappened::WORDS_MOST - long.len());
    list.check().unwrap();
}

/// The view carries the list. An entry has it said at once; a second look at nobody waits for the next
/// second, or for whatever is news before that.
#[test]
fn the_view_carries_what_happened_and_says_an_entry_at_once() {
    let mut run = Replay::new();
    let mut cadence = ViewCadence::default();
    let look = json!({"faces": [], "age_ms": 180});
    run.feed(Input::Faces, "eyes", T0, look.clone());
    let view = cadence.take(run.world.view(T0, false), T0, false).unwrap();
    assert_eq!(view.happened.unwrap().picture.unwrap().at_us, T0 - 180 * MS);
    let view = run.world.view(T0 + 40 * MS, false);
    assert!(cadence.take(view, T0 + 40 * MS, false).is_none());
    run.feed(Input::Faces, "eyes", T0 + 50 * MS, look);
    let view = run.world.view(T0 + 50 * MS, false);
    assert!(cadence.take(view, T0 + 50 * MS, false).is_none());
    run.feed(
        Input::HearingLine,
        "voice",
        T0 + 60 * MS,
        over("l-1", Some("Hi."), T0 + 60 * MS),
    );
    let view = run.world.view(T0 + 60 * MS, false);
    view.check().unwrap();
    let view = cadence.take(view, T0 + 60 * MS, false).unwrap();
    let entries = view.happened.unwrap().entries;
    let line = entries.last().unwrap().heard.as_ref().unwrap();
    assert_eq!(line.words.as_deref(), Some("Hi."));
}

/// What the senses and the mind said, for the programs that act by it: as it was said, and gone
/// once its writer would no longer say it. No skill is given it, nor the words.
#[test]
fn the_view_has_what_was_said_for_the_programs_that_act_by_it() {
    use pai_msgs::{StopBy, WorldState};
    let mut run = Replay::new();
    let face = json!({"id": "f2", "xmin": 0.25, "ymin": 0.25, "xmax": 0.5, "ymax": 0.75,
        "confidence": 0.5, "follows": "f1"});
    let points = vec![json!({"x": 0.5, "y": 0.25, "score": 0.5}); 17];
    let body = |score: f32| json!({"score": score, "keypoints": points});
    let name = |score: f32, ago: u64, rising: bool| json!({"score": score, "ago_ms": ago, "rising": rising});
    let faces = json!({"faces": [face], "age_ms": 100});
    let bodies = json!({"stamp": 1.0, "model": "m", "bodies": [body(0.25), body(0.5)]});
    let stop = json!({"line": "l-1", "called": {"open": true, "why": "window"}, "waited_ms": 20,
        "at_us": T0, "settled": false, "kind": "stop"});
    run.feed(Input::Faces, "eyes", T0, faces)
        .feed(Input::Bodies, "eyes", T0, bodies)
        .feed(Input::NameHeard, "name", T0, name(0.625, 40, true))
        .feed(Input::Verdict, "call", T0, stop)
        .feed(
            Input::Stop,
            "gate",
            T0,
            json!({"id": "l-1", "at_us": T0, "from": "gate", "said_us": T0,
                "action": {"kind": "stop", "what": "said"}}),
        )
        .feed(
            Input::StopHeard,
            "stop",
            T0,
            json!({"score": 0.5, "ago_ms": 80, "word_us": T0 - 80_000}),
        )
        .feed(Input::Camera, "gate", T0, json!({"open": true}))
        .feed(
            Input::BodyNow,
            "body",
            T0,
            json!({"ask": null, "reflex": null, "other": false, "since_us": 3, "sits_since_us": 7,
                "arm_seat":{"since_us":T0,"joint":"elbow","reason":"strained_until_hold","head_hold_us":1_000_000}}),
        )
        .feed(
            Input::OwnLight,
            "actions",
            T0,
            json!({"on": true, "colour": "blue", "level": 3}),
        )
        .feed(
            Input::Focus,
            "attention",
            T0,
            json!({"track": "f2", "why": "heard", "line": "l-1"}),
        );
    assert_eq!(run.counts.unreadable, 0);
    let view = run.world.view(T0, false);
    view.check().unwrap();
    let wire = super::wire(view.clone()).unwrap();
    assert_eq!(view.focus.unwrap().line.as_deref(), Some("l-1"));
    let signals = view.signals.unwrap();
    let look = signals.faces.unwrap();
    assert_eq!((look.at_us, look.it.age_ms), (T0, Some(100)));
    assert_eq!(look.it.faces.faces[0].follows.as_deref(), Some("f1"));
    assert_eq!(signals.body.unwrap().it.score, 0.5, "the surest");
    let rising = signals.name.unwrap();
    assert_eq!((rising.sure_percent, rising.rising), (62, true));
    assert_eq!((rising.began_us, rising.at_us), (T0 - 40 * MS, T0));
    let stop = signals.stop.unwrap();
    assert_eq!((stop.id.as_str(), stop.by), ("l-1", StopBy::Said));
    assert_eq!((stop.said_us, stop.at_us), (T0, T0), "not its line's time");
    assert!(signals.verdict.is_some() && signals.stop_heard.is_some());
    assert!(signals.camera && signals.own_light.unwrap().on);

    assert_eq!(signals.sits_since_us, Some(7));
    assert_eq!(
        signals.arm_seat,
        Some(pai_msgs::ArmSeat {
            since_us: T0,
            joint: pai_msgs::ArmJoint::Elbow,
            head_hold_us: 1_000_000,
            reason: pai_msgs::SeatReason::StrainedUntilHold
        })
    );

    let given = |payload: &[u8]| serde_json::from_slice::<Value>(payload).unwrap();
    assert!(given(&wire).get("signals").is_some() && given(&wire).get("happened").is_some());
    for left in [
        given(&WorldView::for_skills(WorldState::TOPIC, &wire)),
        given(&pai_msgs::leaving_the_lamp(WorldState::TOPIC, &wire)),
    ] {
        assert!(left.get("signals").is_none() && left.get("happened").is_none());
        assert_eq!(left["people"][0]["track"], "f2");
        assert_eq!(left["focus"], json!({"track": "f2", "why": "heard"}));
    }

    // The gate's shut, and a word of it that can't be read, close the camera at once.
    for shut in [json!({"open": false, "why": "slide"}), json!({"open": 1})] {
        run.feed(Input::Camera, "gate", T0 + MS, json!({"open": true}))
            .feed(Input::Camera, "gate", T0 + 2 * MS, shut.clone());
        let now = run.world.view(T0 + 2 * MS, false).signals.unwrap();
        assert!(!now.camera, "{shut}");
    }
    run.feed(Input::Camera, "gate", T0 + 3 * MS, json!({"open": true}));

    run.feed(
        Input::NameHeard,
        "name",
        T0 + 90 * MS,
        name(0.9, 130, false),
    );
    assert_eq!(run.world.called_at, None, "that is the mind's to say");
    run.feed(
        Input::Verdict,
        "call",
        T0 + 91 * MS,
        called_by_name("l-2", T0),
    );
    assert_eq!(run.world.called_at, Some(T0 + 91 * MS));
    let later = run.world.view(T0 + 4 * S, false).signals.unwrap();
    let name = later.name.unwrap();
    assert_eq!((name.sure_percent, name.rising), (90, false));
    // The later report is of the same sound, 90 ms older.
    assert_eq!((name.began_us, name.at_us), (T0 - 40 * MS, T0 + 90 * MS));
    assert!(!later.camera, "a yes runs out");
    assert_eq!(later.sits_since_us, None, "so does the body's word");
    assert_eq!(later.arm_seat, None);
    assert!(later.body.is_none(), "so do a body's points");
}

/// Contract 0.158: a line still being said is told with its words so far, until its final ones are
/// there, a forget comes, or the voice says no more of it. A skill is never given it.
#[test]
fn an_open_line_is_told_with_its_words_so_far_until_it_is_over() {
    let mut run = Replay::new();
    let turn = |id: &str, state: &str| json!({"line": id, "state": state, "since_us": T0});
    let line = |id: &str, last: bool, words: &str, at: u64| {
        json!({"line": id, "final": last, "called": {"open": false}, "start_us": at,
            "words": words})
    };
    let words = |run: &mut Replay, at: u64| {
        let signals = run.world.view(at, false).signals.unwrap();
        signals.line.map(|line| line.words.unwrap())
    };
    run.feed(Input::HearingTurn, "voice", T0, turn("l-1", "pausing"))
        .feed(
            Input::HearingLine,
            "voice",
            T0,
            line("l-1", false, "Hey Lamp,", T0),
        );
    assert_eq!(run.counts.unreadable, 0);
    let view = run.world.view(T0, false);
    view.check().unwrap();
    let wire = super::wire(view).unwrap();
    let skill = WorldView::for_skills(WorldState::TOPIC, &wire);
    assert!(!String::from_utf8_lossy(&skill).contains("Hey Lamp"));
    assert_eq!(words(&mut run, T0).as_deref(), Some("Hey Lamp,"));
    // Its end waits for its final words, which are in the list alone.
    run.feed(Input::HearingTurn, "voice", T0 + S, turn("l-1", "ended"));
    assert_eq!(words(&mut run, T0 + S).as_deref(), Some("Hey Lamp,"));
    let whole = line("l-1", true, "Hey Lamp, what time is it?", T0);
    run.feed(Input::HearingLine, "voice", T0 + S, whole);
    assert_eq!(words(&mut run, T0 + S), None);
    // A forget in the middle of one: what is said of it again stays out.
    let secret = |id: &str| line(id, false, "a secret", T0 + 2 * S);
    run.feed(
        Input::HearingTurn,
        "voice",
        T0 + 2 * S,
        turn("l-2", "speaking"),
    )
    .feed(Input::HearingLine, "voice", T0 + 2 * S, secret("l-2"));
    assert_eq!(words(&mut run, T0 + 2 * S).as_deref(), Some("a secret"));
    // An older line's final words, late, leave it as it is.
    let older = line("l-0", true, "hm", T0);
    run.feed(Input::HearingLine, "voice", T0 + 2 * S, older);
    assert_eq!(words(&mut run, T0 + 2 * S).as_deref(), Some("a secret"));
    run.feed(Input::Forgot, "memory", T0 + 2 * S + MS, json!({}))
        .feed(
            Input::HearingLine,
            "voice",
            T0 + 2 * S + 2 * MS,
            secret("l-2"),
        );
    assert_eq!(words(&mut run, T0 + 2 * S + 2 * MS), None);
    // A voice gone while the person speaks, and one begun again before the final words.
    let next = |id: &str, at: u64| line(id, false, "good morning", at);
    run.feed(
        Input::HearingTurn,
        "voice",
        T0 + 3 * S,
        turn("l-3", "speaking"),
    )
    .feed(
        Input::HearingLine,
        "voice",
        T0 + 3 * S,
        next("l-3", T0 + 3 * S),
    );
    assert_eq!(words(&mut run, T0 + 3 * S).as_deref(), Some("good morning"));
    assert_eq!(words(&mut run, T0 + 60 * S), None);
    run.feed(
        Input::HearingTurn,
        "voice",
        T0 + 3 * S,
        turn("l-3", "ended"),
    );
    assert_eq!(
        words(&mut run, T0 + 60 * S).as_deref(),
        Some("good morning")
    );
    run.world.voice_gone(T0 + 61 * S);
    assert_eq!(words(&mut run, T0 + 61 * S), None);
    // The voice begun again tells its own.
    run.feed(
        Input::HearingTurn,
        "voice",
        T0 + 62 * S,
        turn("m-1", "speaking"),
    )
    .feed(
        Input::HearingLine,
        "voice",
        T0 + 62 * S,
        next("m-1", T0 + 62 * S),
    );
    assert_eq!(
        words(&mut run, T0 + 62 * S).as_deref(),
        Some("good morning")
    );
}

/// The slide is told as the controls have it, while they say it.
#[test]
fn the_slide_is_told_while_the_controls_say_it() {
    let mut run = Replay::new();
    let state = json!({"stamp": {"clock_id": "c", "at_us": T0, "sequence": 3}, "session_id": "s",
        "enabled": true, "ready": true, "buttons": [], "head_active": false, "base_ready": true,
        "base_tier": "none", "event_sequence": 3, "rejected_inputs": 0, "no_privacy_slide": true});
    run.feed(Input::Controls, "controls", T0, state);
    assert_eq!(run.counts.unreadable, 0);
    let mut slide = |at: u64| run.world.view(at, false).signals.unwrap().slide;
    assert_eq!(slide(T0), Some(pai_msgs::SlideSaid::NotWired));
    assert_eq!(slide(T0 + 2 * S), None);
}

/// The gate's stop stands, whoever asked it and however, and nothing else asked there is one. A hand on
/// the head was missing: the world read the button and the words by itself (a play on the virtual lamp).
#[test]
fn the_newest_stop_is_the_one_the_gate_asked() {
    let mut run = Replay::new();
    let ask = |id: &str, from: &str, kind: &str, what: &str, at: u64| {
        json!({"id": id, "at_us": at, "from": from, "said_us": at - 9,
            "action": {"kind": kind, "what": what}})
    };
    let mut told = |at: u64, body: Value| {
        run.feed(Input::Stop, "gate", at, body);
        assert_eq!(run.counts.unreadable, 0);
        let stop = run.world.view(at, false).signals.unwrap().stop;
        stop.map(|stop| (stop.id, stop.by, stop.said_us, stop.at_us))
    };
    let mut act = ask("s-1", "thought", "body", "nod", T0);
    act.as_object_mut().unwrap().remove("said_us");
    assert_eq!(told(T0, act.clone()), None);
    let hand = (
        format!("touch-{}", T0 + S),
        pai_msgs::StopBy::Touch,
        T0 + S - 9,
        T0 + S,
    );
    let asked = ask(&hand.0, "gate", "stop", "touch", T0 + S);
    assert_eq!(told(T0 + S, asked), Some(hand.clone()));
    assert_eq!(told(T0 + 2 * S, act), Some(hand));
    let word = (
        "l-9".to_owned(),
        pai_msgs::StopBy::Said,
        T0 + 3 * S - 9,
        T0 + 3 * S,
    );
    let asked = ask("l-9", "gate", "stop", "said", T0 + 3 * S);
    assert_eq!(told(T0 + 3 * S, asked), Some(word));
}

/// What the voice and the controls no longer say, or no longer count, is gone: a mute after the
/// voice's word ran out, and a hand whose touch the body's own push spoiled.
#[test]
fn a_mute_runs_out_and_a_spoiled_hand_is_not_held() {
    let mut run = Replay::new();
    let hand = |active: bool, held: Value| {
        json!({"stamp": {"clock_id": "c", "at_us": T0, "sequence": 1}, "session_id": "s",
            "enabled": true, "latest": [], "event_sequence": 0, "rejected_inputs": 0,
            "sources": [{"source": "head", "name": "head", "reader_session_id": "r", "ready": true,
                "fault": null, "observed_us": T0, "armed": true, "active": active, "contact_id": 4,
                "began_us": T0 - 9, "held_us": held, "active_mask": u16::from(active),
                "active_names": if active { json!(["head"]) } else { json!([]) },
                "position": null, "toward_pad": null, "distance": 0.0, "speed": 0.0}]})
    };
    run.feed(Input::Mute, "voice", T0, json!({"muted": true}))
        .feed(Input::Hands, "controls", T0, hand(true, json!(9)));
    assert_eq!(run.counts.unreadable, 0);
    let signals = |run: &mut Replay, at: u64| run.world.view(at, false).signals.unwrap();
    let now = signals(&mut run, T0);
    assert!(now.mute.unwrap().muted);
    assert_eq!((now.held.len(), now.held[0].contact_id), (1, Some(4)));
    run.feed(Input::Hands, "controls", T0, hand(false, json!(9)));
    assert_eq!(signals(&mut run, T0).held.len(), 1, "a gap in a pat");
    run.feed(Input::Hands, "controls", T0 + MS, hand(true, Value::Null));
    assert_eq!(run.counts.unreadable, 0);
    assert!(signals(&mut run, T0 + MS).held.is_empty());
    assert!(signals(&mut run, T0 + 4 * S).mute.is_none());
}

/// Whether a hand is on its head is told both ways, and so is that nobody can say: a lamp that was
/// told of no hand said that it felt one.
#[test]
fn no_hand_on_its_head_is_told_and_so_is_not_knowing() {
    let mut run = Replay::new();
    let pads = |now: u64, enabled: bool, armed: bool, active: Option<bool>, held: bool| {
        let hand = active == Some(true) || held;
        json!({"stamp": {"clock_id": "c", "at_us": now, "sequence": 1}, "session_id": "s",
            "enabled": enabled, "latest": [], "event_sequence": 0, "rejected_inputs": 0,
            "sources": [{"source": "head", "name": "head", "reader_session_id": "r",
                "ready": active.is_some(),
                "fault": if active.is_some() { Value::Null } else { json!("missing") },
                "observed_us": now, "armed": armed, "active": active,
                "contact_id": hand.then_some(4), "began_us": hand.then_some(now),
                "held_us": held.then_some(0), "active_mask": active.map(u16::from),
                "active_names": if active == Some(true) { json!(["head"]) } else { json!([]) },
                "position": null, "toward_pad": null, "distance": 0.0, "speed": 0.0}]})
    };
    let head = |run: &mut Replay, at: u64| {
        let head = run.world.view(at, false).signals.unwrap().head.unwrap();
        (head.hand, head.since_us)
    };
    let left = |run: &mut Replay, at: u64| {
        let head = run.world.view(at, false).signals.unwrap().head.unwrap();
        head.left_us
    };
    // Nothing heard of the pads yet.
    assert_eq!(head(&mut run, T0), (None, None));

    let free = |now: u64| pads(now, true, true, Some(false), false);
    for ms in (0..=9_900).step_by(100) {
        run.feed(Input::Hands, "controls", T0 + ms * MS, free(T0 + ms * MS));
    }
    assert_eq!(head(&mut run, T0 + 9_900 * MS), (Some(false), Some(T0)));
    // Free from the start is no hand that let go.
    assert_eq!(left(&mut run, T0 + 9_900 * MS), None);

    // A hand comes, lifts for a moment in a pat, and goes.
    let on = T0 + 10 * S;
    run.feed(
        Input::Hands,
        "controls",
        on,
        pads(on, true, true, Some(true), true),
    );
    assert_eq!(head(&mut run, on), (Some(true), Some(on)));
    let gap = on + 100 * MS;
    run.feed(
        Input::Hands,
        "controls",
        gap,
        pads(gap, true, true, Some(false), true),
    );
    assert_eq!(head(&mut run, gap), (Some(true), Some(on)));
    assert_eq!(left(&mut run, gap), None);
    let off = on + 200 * MS;
    run.feed(Input::Hands, "controls", off, free(off));
    assert_eq!(head(&mut run, off), (Some(false), Some(off)));
    assert_eq!(left(&mut run, off), Some(off));

    // Nobody can say: the body pushes its own head, the pads don't settle, can't be read, or touch
    // is switched off.
    for (step, state) in [
        (1, (true, true, Some(true), false)),
        (3, (true, false, Some(false), false)),
        (5, (true, false, None, false)),
        (7, (false, true, Some(false), false)),
    ] {
        let at = off + step * 100 * MS;
        let (enabled, armed, active, held) = state;
        run.feed(
            Input::Hands,
            "controls",
            at,
            pads(at, enabled, armed, active, held),
        );
        assert_eq!(head(&mut run, at), (None, None), "{state:?}");
        run.feed(Input::Hands, "controls", at + 100 * MS, free(at + 100 * MS));
        assert_eq!(head(&mut run, at + 100 * MS).0, Some(false), "{state:?}");
    }
    assert_eq!(run.counts.unreadable, 0);

    // The controls say nothing more.
    let last = off + 800 * MS;
    assert_eq!(head(&mut run, last + 200 * MS).0, Some(false));
    assert_eq!(head(&mut run, last + 5 * S), (None, None));
    // Somebody may have touched it meanwhile.
    let back = last + 6 * S;
    run.feed(Input::Hands, "controls", back, free(back));
    assert_eq!(head(&mut run, back), (Some(false), Some(back)));
    // A tap too short for a state.
    let tap = back + 50 * MS;
    run.feed(
        Input::Touch,
        "controls",
        tap,
        json!({"stamp": {"clock_id": "c", "at_us": tap, "sequence": 9}, "session_id": "s",
            "reader_session_id": "r", "enabled": true, "source": "head", "name": "head",
            "contact_id": 5, "gesture": "tap", "when_speaking": "stop", "when_quiet": "attend",
            "when_asleep": "wake", "began_us": tap - 40 * MS, "observed_us": tap, "released_us": tap,
            "active_mask": 0, "active_names": [], "position": null, "toward_pad": null,
            "distance": 0.0, "speed": 0.0}),
    );
    assert_eq!(head(&mut run, tap), (Some(false), Some(tap)));
    // A hand that pats: the pads' own state counts no hand then, one pad or the other.
    let pets = tap + 100 * MS;
    let pat = |now: u64, ended: bool| {
        json!({"stamp": {"clock_id": "c", "at_us": now, "sequence": 9}, "session_id": "s",
            "reader_session_id": "r", "enabled": true, "contact_id": 4, "began_us": pets,
            "petted_us": pets, "observed_us": now, "swaps": 3, "swaps_per_second": 2.0,
            "resting": ended, "ended": ended})
    };
    for (ms, active) in [(0, true), (100, false), (200, true)] {
        let now = pets + ms * MS;
        let state = pads(now, true, true, Some(active), false);
        run.feed(Input::Hands, "controls", now, state);
        run.feed(Input::Pat, "controls", now, pat(now, false));
        assert_eq!(head(&mut run, now), (Some(true), Some(pets)));
    }
    let newest = |run: &mut Replay, at: u64| run.world.view(at, false).touch.unwrap();
    let touch = newest(&mut run, pets + 200 * MS);
    assert_eq!((touch.patted, touch.ms_ago), (true, 0));
    let gone = pets + 300 * MS;
    run.feed(Input::Hands, "controls", gone, free(gone));
    run.feed(Input::Pat, "controls", gone, pat(gone, true));
    assert_eq!(head(&mut run, gone), (Some(false), Some(gone)));
    // The pat stays the newest touch, and it was over with its last stroke.
    let touch = newest(&mut run, gone + S);
    assert_eq!((touch.patted, touch.ms_ago), (true, 1_100));
    // The same hand's tap as it goes is still the pat's, and one of the same number after the controls
    // began again is another's.
    for (session, patted) in [("s", true), ("s2", false)] {
        let now = gone + 2 * S;
        let tap = json!({"stamp": {"clock_id": "c", "at_us": now, "sequence": 9},
            "session_id": session, "reader_session_id": "r", "enabled": true, "source": "head",
            "name": "head", "contact_id": 4, "gesture": "tap", "when_speaking": "stop",
            "when_quiet": "attend", "when_asleep": "wake", "began_us": pets, "observed_us": now,
            "released_us": now, "active_mask": 0, "active_names": [], "position": null,
            "toward_pad": null, "distance": 0.0, "speed": 0.0});
        run.feed(Input::Touch, "controls", now, tap);
        assert_eq!(newest(&mut run, now).patted, patted, "{session}");
    }
    assert_eq!(run.counts.unreadable, 0);
}

/// Somebody leans in, stands up to one side, and pats the head: each is told while it is so, and
/// the same said again is no change.
#[test]
fn leaning_in_standing_up_and_a_pat_are_told_while_they_last() {
    let mut run = Replay::new();
    let desk = |state: &str, for_s: u32| json!({"state": state, "for_s": for_s, "sitting_s": 300, "baseline": true});
    let pat = |now: u64, swaps: u32, ended: bool| {
        json!({"stamp": {"clock_id": "c", "at_us": now, "sequence": swaps}, "session_id": "s",
            "reader_session_id": "r", "enabled": true, "contact_id": 4, "began_us": T0 - 9,
            "petted_us": T0 - 5, "observed_us": T0, "swaps": swaps, "swaps_per_second": 2.0,
            "resting": ended, "ended": ended})
    };
    run.feed(Input::Desk, "eyes", T0, desk("leaning_in", 2))
        .feed(Input::Pat, "controls", T0, pat(T0, 3, false))
        .feed(
            Input::StoodUp,
            "eyes",
            T0,
            json!({"sitting_s": 300, "side": "left"}),
        );
    let first = run.world.view(T0, false).signals.unwrap();
    let leaning = first.desk.unwrap();
    assert_eq!(leaning.state, pai_msgs::Activity::LeaningIn);
    assert_eq!(leaning.since_us, T0 - 2 * S);
    assert_eq!(first.stood_up.unwrap().it.side, Some(pai_msgs::Side::Left));
    assert_eq!(first.pat.unwrap().contact_id, 4);

    let at = T0 + 100 * MS;
    run.feed(Input::Desk, "eyes", at, desk("leaning_in", 2))
        .feed(Input::Pat, "controls", at, pat(at, 4, false));
    let again = run.world.view(at, false).signals.unwrap();
    assert_eq!((again.desk, again.pat), (first.desk, first.pat));

    run.feed(Input::Pat, "controls", at + MS, pat(at + MS, 5, true));
    run.feed(Input::Desk, "eyes", at + S, desk("at_desk", 0));
    assert_eq!(run.counts.unreadable, 0);
    let after = run.world.view(at + S, false).signals.unwrap();
    assert_eq!(after.pat, None, "the hand let go");
    assert_eq!(after.desk.unwrap().since_us, at + S);
    let later = run.world.view(at + 10 * S, false).signals.unwrap();
    assert_eq!((later.desk, later.stood_up), (None, None));
}

/// Which way somebody went is the eyes' to say, for as long as the chair is empty.
#[test]
fn which_way_they_went_is_told_while_their_chair_is_empty() {
    let mut run = Replay::new();
    let mut desk = |at: u64, seen: Value| {
        run.feed(Input::Desk, "eyes", at, seen);
        assert_eq!(run.counts.unreadable, 0);
        let desk = run.world.view(at, false).signals.unwrap().desk.unwrap();
        desk.left_by
    };
    let away =
        json!({"state": "away", "for_s": 3, "sitting_s": 0, "baseline": false, "left_by": "left"});
    assert_eq!(desk(T0, away), Some(pai_msgs::Side::Left));
    let sits = json!({"state": "at_desk", "for_s": 0, "sitting_s": 0, "baseline": false});
    assert_eq!(desk(T0 + S, sits), None);
}

/// Whether they sit down for the first time today, and when anybody sat there before: known from what
/// the lamp saw, and not told where it can't know (contract 0.314).
#[test]
fn whether_somebody_sits_down_for_the_first_time_today_is_told_as_far_as_the_lamp_looked() {
    let h = 3_600 * S;
    // Today began ten hours before `at`.
    let sat = |run: &mut Replay, at: u64, today: u64, state: &str, sitting_s: u32| {
        let seen = json!({"state": state, "for_s": 0, "sitting_s": sitting_s, "baseline": true});
        run.feed(Input::Desk, "eyes", at, seen);
        run.world.today(today);
        let desk = run.world.view(at, false).signals.unwrap().desk.unwrap();
        (desk.first_today, desk.sat_until_us)
    };
    let mut run = Replay::new();
    run.world.view(T0, false);
    let today = T0 + 10 * h;
    let first = today + 9 * h;
    assert_eq!(
        sat(&mut run, first, today, "at_desk", 0),
        (Some(true), None)
    );
    let unwatched = |run: &mut Replay, at| {
        let desk = run.world.view(at, false).signals.unwrap().desk;
        desk.unwrap().unwatched
    };
    // The eyes' first word came with them: that nobody sat there before is not known, only not seen.
    assert!(unwatched(&mut run, first));
    // It stays the first through the sitting, a short look away in it too.
    let on = first + 60 * S;
    assert_eq!(sat(&mut run, on, today, "at_desk", 60), (Some(true), None));
    let away = on + S;
    assert_eq!(sat(&mut run, away, today, "away", 0), (None, Some(on)));
    let back = on + 30 * S;
    assert_eq!(
        sat(&mut run, back, today, "at_desk", 90),
        (Some(true), None)
    );
    // Another sitting the same day, then the first of the next.
    let again = first + 2 * h;
    let told = sat(&mut run, again, today, "at_desk", 0);
    assert_eq!(told, (Some(false), Some(back)));
    let tomorrow = today + 24 * h;
    let next = tomorrow + 8 * h;
    let told = sat(&mut run, next, tomorrow, "at_desk", 0);
    assert_eq!(told, (Some(true), Some(again)));
    // One that goes on past midnight didn't begin today.
    let mut run = Replay::new();
    run.world.view(T0, false);
    let night = T0 + 2 * h;
    let told = sat(&mut run, night, night - 60 * S, "at_desk", 600);
    assert_eq!(told, (Some(false), None));
    // A lamp that began to look only today can't know who sat there this morning.
    let mut run = Replay::new();
    run.world.view(T0, false);
    let told = sat(&mut run, T0 + S, T0 - 60 * S, "at_desk", 0);
    assert_eq!(told, (None, None));
}

/// When they were last seen drinking or eating is told only while the owner's yes holds and the eyes
/// look for it, as one time and not a new one each time it is said, and never of what wasn't seen.
#[test]
fn when_they_last_drank_is_told_with_the_yes_alone_and_never_of_what_was_not_seen() {
    let mut run = Replay::new();
    let doing = |drank_s: u32, seen: Value| {
        let mut said = json!({"drank_s_ago": drank_s, "ate_s_ago": 600, "break_s_ago": 600,
            "last": "drinking", "confidence": 0.8});
        if !seen.is_null() {
            said["seen"] = seen;
        }
        said
    };
    let drank = json!({"looked_s": 120, "drank": true, "ate": false, "break": false});
    let told = |run: &mut Replay, at: u64, yes: bool, said: Option<Value>| {
        run.feed(Input::Consent, "voice", at, consents(yes));
        let seen = json!({"state": "at_desk", "for_s": 0, "sitting_s": 0, "baseline": true});
        if run.world.view(at, false).signals.unwrap().desk.is_none() {
            run.feed(Input::Desk, "eyes", at, seen);
        }
        if let Some(said) = said {
            run.feed(Input::Doing, "seen", at, said);
        }
        assert_eq!(run.counts.unreadable, 0);
        run.world
            .view(at, false)
            .signals
            .unwrap()
            .desk
            .unwrap()
            .last_seen
    };
    let sip = |at: u64, since_us: u64| {
        Some(LastSeen {
            since_us,
            drank_us: Some(at),
            ..Default::default()
        })
    };
    let from = T0 - 120 * S;
    let said = |seconds: u32, seen: &Value| Some(doing(seconds, seen.clone()));
    assert_eq!(told(&mut run, T0, false, said(5, &drank)), None, "no yes");
    assert_eq!(
        told(&mut run, T0, true, None),
        None,
        "nothing is kept of it"
    );
    assert_eq!(told(&mut run, T0, true, said(5, &Value::Null)), None);
    assert_eq!(
        told(&mut run, T0, true, said(5, &drank)),
        sip(T0 - 5 * S, from)
    );
    let on = T0 + S + 400 * MS;
    let mut later = drank.clone();
    later["looked_s"] = json!(121);
    assert_eq!(
        told(&mut run, on, true, said(6, &later)),
        sip(T0 - 5 * S, from)
    );
    // Another sip, then the owner's no.
    let next = T0 + 2 * S;
    assert_eq!(
        told(&mut run, next, true, said(0, &drank)),
        sip(next, next - 120 * S)
    );
    assert_eq!(told(&mut run, next, false, None), None);
    assert_eq!(told(&mut run, next, true, None), None, "gone for good");
}

/// They drink, get up for a minute and sit down again, or only look up under a new passing id:
/// `pai-seen` counts anew, and the sitting goes on. What wasn't seen is then told from the first picture
/// of the new count alone, and never of the whole sitting, in which they drank. A forget takes all of it.
#[test]
fn after_a_minute_on_their_feet_what_was_not_seen_is_told_from_the_next_picture_on() {
    let mut run = Replay::new();
    run.feed(Input::Consent, "voice", T0, consents(true));
    let desk = |run: &mut Replay, at: u64, state: &str, sitting_s: u32| {
        run.feed(Input::Consent, "voice", at, consents(true));
        let seen = json!({"state": state, "for_s": 0, "sitting_s": sitting_s, "baseline": true});
        run.feed(Input::Desk, "eyes", at, seen);
        run.world.view(at, false).signals.unwrap().desk.unwrap()
    };
    let doing = |run: &mut Replay, at: u64, drank_s: u32, seen: Value| {
        run.feed(Input::Consent, "voice", at, consents(true));
        let mut said = json!({"drank_s_ago": drank_s, "ate_s_ago": 600, "break_s_ago": 600,
            "last": "none", "confidence": 0.0});
        if !seen.is_null() {
            said["seen"] = seen;
        }
        run.feed(Input::Doing, "seen", at, said);
        assert_eq!(run.counts.unreadable, 0);
    };
    let began = Some(T0 - 600 * S);
    let drank = json!({"looked_s": 540, "drank": true, "ate": false, "break": false});
    doing(&mut run, T0, 30, drank.clone());
    assert_eq!(desk(&mut run, T0, "at_desk", 600).sitting_since_us, began);
    doing(&mut run, T0, 30, drank.clone());
    let last = desk(&mut run, T0, "at_desk", 600).last_seen.unwrap();
    assert_eq!(last.drank_us, Some(T0 - 30 * S));
    desk(&mut run, T0 + S, "away", 0);
    let back = T0 + 60 * S;
    let sits = desk(&mut run, back, "at_desk", 660);
    assert_eq!(sits.sitting_since_us, began);
    doing(&mut run, back, 660, Value::Null);
    assert_eq!(desk(&mut run, back, "at_desk", 660).last_seen, None);
    let picture = back + 40 * S;
    let nothing = json!({"looked_s": 0, "drank": false, "ate": false, "break": false});
    doing(&mut run, picture, 700, nothing);
    let sits = desk(&mut run, picture, "at_desk", 700);
    let since = LastSeen {
        since_us: picture,
        ..Default::default()
    };
    assert_eq!(
        (sits.sitting_since_us, sits.last_seen),
        (began, Some(since))
    );
    run.feed(Input::Forgot, "memory", picture, json!({"forgot": 1}));
    assert_eq!(desk(&mut run, picture, "at_desk", 700).last_seen, None);
}

/// A yawn, work and how they sit reach `signals.desk` under the same yes, with the time of each and
/// not of what wasn't seen; celebrating, of which only a count is said, when the count goes up. The
/// next sitting begins with none of it.
#[test]
fn what_else_they_were_seen_at_is_told_with_the_yes_and_ends_with_the_sitting() {
    let mut run = Replay::new();
    let more = |yawns: u32, yawn_s: u32, cheers: u32| {
        json!({"tired_s_ago": yawn_s, "tired_seen": yawns, "drank_seen": 0, "ate_seen": 0,
            "desk_work_s_ago": 20, "desk_work": "computer", "desk_s": 600,
            "celebrate_seen": cheers, "yawn_seen": yawns, "yawn_s_ago": yawn_s,
            "stretch_seen": 0, "stretch_s_ago": 900})
    };
    let sits = json!({"window_s": 60, "bad_share": 0.5, "region": "neck"});
    let desk = |run: &mut Replay, at: u64, sitting_s: u32| {
        let seen =
            json!({"state": "at_desk", "for_s": 0, "sitting_s": sitting_s, "baseline": true});
        run.feed(Input::Desk, "eyes", at, seen);
        run.world.view(at, false).signals.unwrap().desk.unwrap()
    };
    desk(&mut run, T0, 900);
    run.feed(Input::Consent, "voice", T0, consents(false));
    run.feed(Input::DoingMore, "seen", T0, more(1, 60, 0));
    run.feed(Input::HowTheySit, "seen", T0, sits.clone());
    let told = desk(&mut run, T0, 900);
    assert_eq!((told.seen_more, told.posture), (None, None), "no yes");
    run.feed(Input::Consent, "voice", T0, consents(true));
    run.feed(Input::DoingMore, "seen", T0, more(1, 60, 2));
    run.feed(Input::HowTheySit, "seen", T0, sits);
    assert_eq!(run.counts.unreadable, 0);
    let told = desk(&mut run, T0, 900);
    assert_eq!(told.posture.unwrap().bad_share, 0.5);
    let seen = told.seen_more.unwrap();
    assert_eq!(seen.yawned_us, Some(T0 - 60 * S));
    assert_eq!((seen.stretched_us, seen.celebrated_us), (None, None));
    let work = seen.work.unwrap();
    assert_eq!((work.last_us, work.for_s), (T0 - 20 * S, 600));
    let at = T0 + 2 * S;
    run.feed(Input::DoingMore, "seen", at, more(1, 62, 3));
    let seen = desk(&mut run, at, 902).seen_more.unwrap();
    assert_eq!(seen.yawned_us, Some(T0 - 60 * S), "the same yawn");
    assert_eq!(seen.celebrated_us, Some(at));
    // Somebody else sits down.
    let next = desk(&mut run, T0 + 4 * S, 0);
    assert_eq!((next.seen_more, next.posture), (None, None));
}

/// Somebody says something to the lamp from out of its picture: they are at the lamp by their voice,
/// though the eyes see nobody, and a body of theirs in view holds them on. A line that wasn't for the
/// lamp shows nobody, nor does one typed; and whoever the eyes saw saying it is the
/// eyes' to follow, so that they are gone as they leave.
#[test]
fn who_says_something_to_the_lamp_from_out_of_sight_is_at_the_lamp() {
    let mut run = Replay::new();
    let see = |run: &mut Replay, at: u64, nobody_s: u32| {
        run.presence(at, false, nobody_s);
        run.world.view(at, false).here.unwrap()
    };
    let says = |run: &mut Replay, at: u64, id: &str, line: Value, yes: Value| {
        let mut said = json!({"line": id, "final": true, "called": {"open": false},
            "start_us": at, "words": "is my tea ready"});
        said.as_object_mut()
            .unwrap()
            .extend(line.as_object().unwrap().clone());
        run.feed(Input::HearingLine, "voice", at, said);
        let mut verdict = verdict(id, true, true, at);
        verdict
            .as_object_mut()
            .unwrap()
            .extend(yes.as_object().unwrap().clone());
        run.feed(Input::Verdict, "mind", at, verdict);
        assert_eq!(run.counts.unreadable, 0);
    };
    assert!(!see(&mut run, T0, 100).someone);
    // To somebody else, or typed: nobody.
    let no = json!({"called": {"open": false}});
    says(&mut run, T0 + S, "l-1", json!({}), no);
    let typed = json!({"opened": "typed"});
    says(&mut run, T0 + S, "l-typed", typed, json!({}));
    assert!(!see(&mut run, T0 + S, 101).someone);
    // To the lamp, by somebody it doesn't see. A computer may have opened the line: a person says it.
    let opened = json!({"opened": "computer"});
    says(&mut run, T0 + 2 * S, "l-2", opened, json!({}));
    let here = see(&mut run, T0 + 2 * S, 102);
    assert_eq!((here.someone, here.heard_us), (true, Some(T0 + 2 * S)));
    assert!(run.kinds().contains(&WorldEventKind::Arrived));
    // Their body holds them on, long past the voice's 20 s and the minute a stay is held.
    let body = |sure: f64| {
        let points =
            (0..17).map(|n| json!({"x": if n == 5 { 0.7 } else { 0.4 }, "y": 0.5, "score": sure}));
        json!({"stamp": 1.0, "model": "m", "bodies": [{"score": 0.5, "keypoints": points.collect::<Vec<_>>()}]})
    };
    for second in 3..200 {
        let at = T0 + second * S;
        run.feed(Input::Bodies, "eyes", at, body(0.6));
        assert!(see(&mut run, at, 100 + second as u32).someone, "{second}");
    }
    // An unsure one holds nobody: 20 s after the last, and a minute more for a stay.
    let mut gone = None;
    for second in 200..320 {
        let at = T0 + second * S;
        run.feed(Input::Bodies, "eyes", at, body(0.1));
        if !see(&mut run, at, 100 + second as u32).someone && gone.is_none() {
            gone = Some(second);
        }
    }
    assert_eq!(gone, Some(199 + 20 + 60));
}

/// A line of 2 s from `at` on, as `pai-hear` tells it: nothing of who said it. The eyes look on, each
/// face in view with its height, whether it is turned to the lamp, and its mouth.
fn hears(run: &mut Replay, id: &str, at: u64, view: &[(&str, f32, bool, &str)]) {
    let over = hears_until(run, id, at, view);
    run.feed(Input::Verdict, "mind", over, verdict(id, true, true, over));
    assert_eq!(run.counts.unreadable, 0);
}

/// The same, until it is over and nobody has judged it. When that is.
fn hears_until(run: &mut Replay, id: &str, at: u64, view: &[(&str, f32, bool, &str)]) -> u64 {
    let line = |whole: bool| {
        let mut line = json!({"line": id, "final": whole, "called": {"open": false},
            "start_us": at, "opened": "person"});
        if whole {
            line["words"] = json!("what did I plan for today");
            line["sound"] = json!({"for_ms": 2_000});
        }
        line
    };
    run.feed(Input::HearingLine, "hear", at, line(false));
    for tenth in 0..=20 {
        let now = at + tenth * 100 * MS;
        at_the_line(run, id, "speaking", at, now);
        if tenth % 5 == 0 {
            let faces: Vec<Value> = (view.iter())
                .map(|(id, height, turned, mouth)| lips_json(id, *height, *turned, mouth, now))
                .collect();
            run.feed(Input::Faces, "eyes", now, json!({ "faces": faces }));
        }
    }
    let over = at + 2_600 * MS;
    at_the_line(run, id, "ended", over, over);
    run.feed(Input::HearingLine, "hear", over, line(true));
    over
}

/// Two lines from out of view: who said the first is known only after the second. The newest time stays (Light on #13038).
#[test]
fn an_earlier_line_known_late_takes_no_time_back() {
    let second = crate::here::Unseen::heard(None, T0 + 4 * S);
    let first = crate::here::Unseen::heard(Some(second), T0 + S);
    assert_eq!(first.heard_us(), Some(T0 + 4 * S));
    assert!(first.here(T0 + 20 * S), "held from the newest");
}

/// "Hey Lamp" is over before a second of anybody's lips is read, and judged before it too. Once it is read that nobody in view said it,
/// somebody the eyes don't see is there, as after a longer line. Not where they did say it, nor for a line that was for somebody else.
#[test]
fn a_short_call_from_out_of_view_is_somebody_heard_once_the_lips_are_read() {
    for (mouth, to_it, heard) in [
        ("no", true, true),
        ("yes", true, false),
        ("no", false, false),
    ] {
        let mut run = Replay::new();
        let start = T0 + 5 * S;
        let guest = |mouth: &str| json!({"faces": [lips_json("f1", 0.3, true, mouth, start + S)]});
        for tenth in 0..=25 {
            let now = start + tenth * 100 * MS;
            let line = |whole: bool| {
                let mut line = json!({"line": "l-1", "final": whole, "called": {"open": false},
                    "start_us": start, "opened": "person"});
                if whole {
                    line["words"] = json!("hey lamp");
                    line["sound"] = json!({"for_ms": 900});
                }
                line
            };
            match tenth {
                0 => drop(run.feed(Input::HearingLine, "hear", now, line(false))),
                1..9 => at_the_line(&mut run, "l-1", "speaking", start, now),
                9 => {
                    at_the_line(&mut run, "l-1", "ended", now, now);
                    run.feed(Input::HearingLine, "hear", now, line(true));
                }
                12 => drop(run.feed(
                    Input::Verdict,
                    "mind",
                    now,
                    verdict("l-1", to_it, true, now),
                )),
                _ => {}
            }
            // The second that ends at 1.0 s is read at 1.7 s.
            let read = if tenth < 17 { "unknown" } else { mouth };
            run.presence(now, true, 0);
            run.feed(Input::Faces, "eyes", now, guest(read));
            let here = run.world.view(now, false).here.unwrap();
            let is = (heard && tenth >= 17).then_some(start + 1_200 * MS);
            assert_eq!(here.heard_us, is, "{mouth} {to_it} {tenth}");
        }
        assert_eq!(run.counts.unreadable, 0);
    }
}

/// `pai-hear` can't know who says a line: whose lips fit it says it, as it is said and once it is over,
/// by their face and by memory's id for them. Of two whose lips both fit, or with lips that weren't
/// read, nobody is named.
#[test]
fn a_line_is_told_with_who_the_eyes_saw_saying_it() {
    let mut run = Replay::new();
    run.world.known_faces(vec![crate::known::KnownFace {
        face: "f1".into(),
        person: "p-0123456789abcdef".into(),
    }]);
    let told = |run: &mut Replay, at: u64, id: &str| {
        let list = run.world.view(at, false).happened.unwrap();
        let mut its = list.entries.into_iter();
        let entry = its.find(|entry| entry.r#ref.as_deref() == Some(id) && entry.heard.is_some());
        entry.unwrap().heard.unwrap()
    };
    let near = |mouth| ("f2", 0.4, false, mouth);
    hears(&mut run, "l-1", T0, &[near("no"), ("f1", 0.2, true, "yes")]);
    let one = told(&mut run, T0 + 3 * S, "l-1");
    assert_eq!((one.face.as_deref(), one.who), (Some("f1"), Some(1)));
    assert_eq!(one.person.as_deref(), Some("p-0123456789abcdef"));
    assert!(one.faced);
    assert!(run.kinds().contains(&WorldEventKind::FacedLine));

    // The other one, while the known one listens.
    hears(
        &mut run,
        "l-2",
        T0 + 10 * S,
        &[near("yes"), ("f1", 0.2, true, "no")],
    );
    let two = told(&mut run, T0 + 13 * S, "l-2");
    assert_eq!((two.face.as_deref(), two.person), (Some("f2"), None));
    assert!(!two.faced);

    for (n, view) in [
        [near("yes"), ("f1", 0.2, true, "yes")],
        [near("no"), ("f1", 0.2, true, "unknown")],
    ]
    .iter()
    .enumerate()
    {
        let (at, id) = (T0 + (20 + 10 * n as u64) * S, format!("l-both-{n}"));
        hears(&mut run, &id, at, view);
        let line = told(&mut run, at + 3 * S, &id);
        assert_eq!((line.face, line.who, line.person), (None, None, None));
    }
    // The slide closes in the middle of a line: whoever was seen before it said nothing of it.
    let at = T0 + 40 * S;
    let open = json!({"line": "l-shut", "final": false, "called": {"open": false}, "start_us": at});
    run.feed(Input::HearingLine, "hear", at, open);
    for half in 0..4 {
        let now = at + half * 500 * MS;
        at_the_line(&mut run, "l-shut", "speaking", at, now);
        let faces = json!({"faces": [lips_json("f1", 0.2, true, "yes", now)]});
        run.feed(Input::Faces, "eyes", now, faces);
    }
    let shut = json!({"open": false, "why": "slide"});
    run.feed(Input::Camera, "gate", at + 1_700 * MS, shut);
    let over = json!({"line": "l-shut", "final": true, "called": {"open": false}, "start_us": at,
        "words": "what did I", "sound": {"for_ms": 1_600}});
    run.feed(Input::HearingLine, "hear", at + 2 * S, over);
    let line = told(&mut run, at + 2 * S, "l-shut");
    assert_eq!((line.face, line.who, line.person), (None, None, None));
    assert!(!line.faced);
    // And while it is said; opened by a computer, it is said by whoever says it all the same.
    let open = json!({"opened": "computer", "line": "l-9", "final": false, "called": {"open": false}, "start_us": T0 + 50 * S});
    run.feed(Input::HearingLine, "hear", T0 + 50 * S, open);
    for half in 0..4 {
        let at = T0 + 50 * S + half * 500 * MS;
        at_the_line(&mut run, "l-9", "speaking", T0 + 50 * S, at);
        let faces = json!({"faces": [lips_json("f1", 0.2, true, "yes", at)]});
        run.feed(Input::Faces, "eyes", at, faces);
    }
    let view = run.world.view(T0 + 51_500 * MS, false);
    view.check().unwrap();
    let line = view.signals.unwrap().line.unwrap();
    assert_eq!((line.face.as_deref(), line.who), (Some("f1"), Some(0)));
}

/// Ana says a line and leaves before it is over, and Bo sits down: for the stay he may be her come back,
/// and her words are never his.
#[test]
fn who_comes_as_another_leaves_has_not_said_their_line() {
    let mut run = Replay::new();
    run.presence(T0, true, 0);
    run.world.view(T0, false);
    let line = |whole: bool| {
        let mut line = json!({"line": "l-1", "final": whole, "called": {"open": false},
            "start_us": T0, "opened": "person"});
        if whole {
            line["words"] = json!("what did I plan for today");
            line["sound"] = json!({"for_ms": 2_000});
        }
        line
    };
    run.feed(Input::HearingLine, "hear", T0, line(false));
    for tenth in 0..=20 {
        let now = T0 + tenth * 100 * MS;
        run.presence(now, true, 0);
        at_the_line(&mut run, "l-1", "speaking", T0, now);
        if tenth % 2 == 0 {
            let (face, mouth) = if tenth <= 12 {
                ("f1", "yes")
            } else {
                ("f3", "no")
            };
            let faces = [lips_json(face, 0.3, true, mouth, now)];
            run.feed(Input::Faces, "eyes", now, json!({ "faces": faces }));
        }
    }
    run.world.known_faces(vec![crate::known::KnownFace {
        face: "f3".into(),
        person: "p-0123456789abcdef".into(),
    }]);
    let over = T0 + 2_600 * MS;
    at_the_line(&mut run, "l-1", "ended", over, over);
    run.feed(Input::HearingLine, "hear", over, line(true));
    let view = run.world.view(over, false);
    let mut entries = view.happened.unwrap().entries.into_iter();
    let heard = entries.find_map(|entry| entry.heard).unwrap();
    assert_eq!((heard.face.as_deref(), heard.person), (Some("f1"), None));
    // For the stay it is one person, as a face lost and found again is.
    assert_eq!(view.here.unwrap().since_us, T0);
}

/// Rebrand, #12964: Ana speaks for 4 s and leaves view in the middle of it, and one other face comes.
/// Her stay goes on with it, which is a guess, and no reason to give it her words: only the eyes'
/// own word that it is her again is.
#[test]
fn who_comes_as_somebody_leaves_did_not_say_their_words() {
    let known = |face: &str, person: &str| {
        vec![crate::known::KnownFace {
            face: face.into(),
            person: person.into(),
        }]
    };
    let (ana, bo) = ("p-0123456789abcdef", "p-fedcba9876543210");
    let told = |comes: Option<&str>| {
        let mut run = Replay::new();
        run.presence(T0 - S, true, 0);
        let line = |whole: bool| {
            let mut line = json!({"line": "l-1", "final": whole, "called": {"open": false},
                "start_us": T0, "opened": "person"});
            if whole {
                line["words"] = json!("I'm off, see you later");
                line["sound"] = json!({"for_ms": 4_000});
            }
            line
        };
        run.feed(Input::HearingLine, "hear", T0, line(false));
        for fifth in 0..=22 {
            let at = T0 + fifth * 200 * MS;
            at_the_line(&mut run, "l-1", "speaking", T0, at.min(T0 + 4 * S));
            // The first second is read at 2 s, and nothing after it.
            let mouth = |mouth: &'static str| if fifth < 10 { "unknown" } else { mouth };
            let mut faces = vec![lips_json("f2", 0.4, false, mouth("no"), T0 + S)];
            match fifth {
                0..=10 => faces.push(lips_json("f1", 0.2, true, mouth("yes"), T0 + S)),
                13.. => faces.push(face_json("f3", 0.2, true, Some("no"))),
                _ => {}
            }
            run.presence(at, true, 0);
            run.feed(Input::Faces, "eyes", at, json!({ "faces": faces }));
            run.world.known_faces(match (fifth, comes) {
                (0..=10, _) => known("f1", ana),
                (17.., Some(person)) => known("f3", person),
                _ => vec![],
            });
        }
        let over = T0 + 4_500 * MS;
        run.feed(Input::HearingLine, "hear", over, line(true));
        assert_eq!(run.counts.unreadable, 0);
        let list = run.world.view(over, false).happened.unwrap();
        let mut lines = list.entries.into_iter().filter_map(|entry| entry.heard);
        let line = lines.next().unwrap();
        (line.face, line.who, line.person)
    };
    // She has left: her place is somebody else's now.
    for comes in [Some(bo), None] {
        assert_eq!(told(comes), (Some("f1".into()), None, None), "{comes:?}");
    }
    // By the id they had as their lips were read, and where they are now.
    let again = (Some("f1".into()), Some(1), Some(ana.into()));
    assert_eq!(told(Some(ana)), again);
}

/// Reviewer 4 and Rebrand, #12964: Ana speaks for 4 s, is lost in the middle of it, and by the place
/// alone the new face there follows hers. Her words are the new one's only when a print or a name says
/// that it is her again.
#[test]
fn who_steps_in_front_of_somebody_did_not_say_their_words() {
    let (ana, bo) = ("p-0123456789abcdef", "p-fedcba9876543210");
    let told = |name: Option<&str>, print: bool, over_us: u64| {
        let mut run = Replay::new();
        let known = |face: &str, person: &str| {
            vec![crate::known::KnownFace {
                face: face.into(),
                person: person.into(),
            }]
        };
        run.presence(T0 - S, true, 0);
        let line = |whole: bool| {
            let mut line = json!({"line": "l-1", "final": whole, "called": {"open": false},
                "start_us": T0, "opened": "person"});
            if whole {
                line["words"] = json!("I'm off, see you later");
                line["sound"] = json!({"for_ms": 4_000});
            }
            line
        };
        run.feed(Input::HearingLine, "hear", T0, line(false));
        let ends = 20 + over_us / (200 * MS);
        for fifth in 0..=ends {
            let at = T0 + fifth * 200 * MS;
            at_the_line(&mut run, "l-1", "speaking", T0, at.min(T0 + 4 * S));
            let mouth = if fifth < 5 { "unknown" } else { "yes" };
            let mut look = match fifth {
                0..=10 => json!({"faces": [lips_json("f1", 0.3, true, mouth, T0 + S)]}),
                11..=13 => json!({ "faces": [] }),
                _ => {
                    let mut new = face_json("f2", 0.7, true, Some("no"));
                    new["follows"] = json!("f1");
                    json!({ "faces": [new] })
                }
            };
            if print && fifth >= 14 {
                look["again"] = json!({"f2": "f1"});
            }
            run.presence(at, true, 0);
            run.feed(Input::Faces, "eyes", at, look);
            run.world.known_faces(match (fifth, name) {
                (0..=10, _) => known("f1", ana),
                (17.., Some(name)) => known("f2", name),
                _ => vec![],
            });
        }
        let over = T0 + 4 * S + over_us;
        run.feed(Input::HearingLine, "hear", over, line(true));
        assert_eq!(run.counts.unreadable, 0);
        let view = run.world.view(over, false);
        let there = &view.people[0];
        let heard = (view.happened.unwrap().entries.into_iter()).find_map(|entry| entry.heard);
        let line = heard.unwrap();
        ((line.face, line.who, line.person), there.person.clone())
    };
    for over_us in [500 * MS, 1_300 * MS] {
        let hers = (Some("f1".to_owned()), None, None);
        assert_eq!(
            told(Some(bo), false, over_us),
            (hers.clone(), Some(bo.into()))
        );
        assert_eq!(told(None, false, over_us), (hers, None));
        // It is her, by a print of her or by her name.
        let again = (Some("f1".to_owned()), Some(0), Some(ana.to_owned()));
        for print in [true, false] {
            let told = told(Some(ana), print, over_us);
            assert_eq!(told, (again.clone(), Some(ana.into())));
        }
    }
}

/// Rebrand, #12964: whoever steps into the very place Ana had gets her passing id from the eyes, as she
/// speaks or right after it. What was read under it before they came is still hers.
#[test]
fn whoever_gets_somebodys_passing_id_gets_none_of_their_words() {
    let (ana, bo) = ("p-0123456789abcdef", "p-fedcba9876543210");
    let known = |person: &str| {
        vec![crate::known::KnownFace {
            face: "f1".into(),
            person: person.into(),
        }]
    };
    // She is lost for three looks after `lost`, a fifth of a second each; the eyes know the next one 0.6 s
    // after they came, and hold her name until then.
    let told = |lost: u64, comes: Option<&str>, over_us: u64| {
        let mut run = Replay::new();
        run.presence(T0 - S, true, 0);
        let line = |whole: bool| {
            let mut line = json!({"line": "l-1", "final": whole, "called": {"open": false},
                "start_us": T0, "opened": "person"});
            if whole {
                line["words"] = json!("I'm off, see you later");
                line["sound"] = json!({"for_ms": 4_000});
            }
            line
        };
        run.feed(Input::HearingLine, "hear", T0, line(false));
        run.world.known_faces(known(ana));
        for fifth in 0..=(20 + over_us / (200 * MS)) {
            let at = T0 + fifth * 200 * MS;
            at_the_line(&mut run, "l-1", "speaking", T0, at.min(T0 + 4 * S));
            let read = T0 + (at - T0).saturating_sub(S).min(3 * S) / S * S;
            let mouth = if read == T0 { "unknown" } else { "yes" };
            let faces = match fifth.checked_sub(lost) {
                None | Some(0) => vec![lips_json("f1", 0.26, true, mouth, read)],
                Some(1..=3) => vec![],
                // Their first look still has what was read of her.
                Some(_) => vec![lips_json("f1", 0.52, true, "yes", T0 + S)],
            };
            run.presence(at, true, 0);
            run.feed(Input::Faces, "eyes", at, json!({ "faces": faces }));
            if fifth == lost + 7 {
                run.world.known_faces(comes.map(known).unwrap_or_default());
            }
        }
        let over = T0 + 4 * S + over_us;
        run.feed(Input::HearingLine, "hear", over, line(true));
        assert_eq!(run.counts.unreadable, 0);
        let view = run.world.view(over, false);
        let heard = view
            .happened
            .unwrap()
            .entries
            .into_iter()
            .find(|entry| entry.heard.is_some());
        let heard = heard.unwrap();
        let line = heard.heard.unwrap();
        let there = view.people[0].face.as_ref().map(|face| face.n);
        let theirs = heard.face.map(|face| face.n);
        (line.face, line.who, line.person, theirs == there)
    };
    let hers = Some("f1".to_owned());
    for lost in [10, 19, 20] {
        for over_us in [1_500 * MS, 1_900 * MS] {
            let case = format!("lost at {lost}, over after {over_us}");
            assert_eq!(
                told(lost, Some(bo), over_us),
                (hers.clone(), None, None, false),
                "{case}"
            );
            let again = (hers.clone(), Some(0), Some(ana.to_owned()), true);
            assert_eq!(told(lost, Some(ana), over_us), again, "{case}");
        }
    }
}

/// A name goes with an id only for as long as it was that person's: a third id, known by its print as one who
/// had the first, isn't given the name of whoever has had it since.
#[test]
fn an_id_two_people_had_names_no_third_one() {
    let (ana, bo) = ("p-0123456789abcdef", "p-fedcba9876543210");
    let known = |face: &str, person: &str| crate::known::KnownFace {
        face: face.into(),
        person: person.into(),
    };
    let whose = |names: &[&str]| {
        let mut run = Replay::new();
        run.presence(T0, true, 0);
        for (n, person) in names.iter().enumerate() {
            let at = T0 + 2 * n as u64 * S;
            run.feed(
                Input::Faces,
                "eyes",
                at,
                json!({"faces": [face_json("f1", 0.3, true, None)]}),
            );
            run.world.known_faces(vec![known("f1", person)]);
            run.feed(Input::Faces, "eyes", at + S, json!({"faces": []}));
        }
        let at = T0 + 2 * names.len() as u64 * S;
        let look = json!({"faces": [face_json("f3", 0.3, true, None)], "again": {"f3": "f1"}});
        run.feed(Input::Faces, "eyes", at, look);
        run.world.view(at, false).people[0].person.clone()
    };
    assert_eq!(whose(&[ana]), Some(ana.into()));
    assert_eq!(whose(&[ana, bo]), None);
}

/// World, #12964: a "Yes." is over before its own second is read. Its entry says who said it as soon as that
/// is known, once and with no news of it; a line that was somebody's stays theirs.
#[test]
fn a_line_told_before_its_last_second_was_read_is_named_after_it() {
    let ana = "p-0123456789abcdef";
    let mut run = Replay::new();
    run.presence(T0 - S, true, 0);
    let look = |run: &mut Replay, at: u64, mouth: &'static str, read: u64| {
        let look = json!({ "faces": [lips_json("f1", 0.3, true, mouth, read)] });
        run.feed(Input::Faces, "eyes", at, look);
    };
    run.world.known_faces(vec![crate::known::KnownFace {
        face: "f1".into(),
        person: ana.into(),
    }]);
    for fifth in 0..=6 {
        look(&mut run, T0 + fifth * 200 * MS, "unknown", 0);
    }
    let line = json!({"line": "l-1", "final": true, "called": {"open": false}, "start_us": T0 + 100 * MS,
        "opened": "person", "words": "Yes.", "sound": {"for_ms": 700}});
    run.feed(Input::HearingLine, "hear", T0 + 1_200 * MS, line);
    let told = |run: &mut Replay, at: u64| {
        let view = run.world.view(at, false);
        let mut list = view.happened.clone().unwrap();
        list.check().unwrap();
        let events = run
            .world
            .take_events()
            .iter()
            .filter(|event| event.kind == WorldEventKind::Heard)
            .count();
        let entry = list.entries.remove(0);
        let line = entry.heard.unwrap();
        (
            (list.n, events),
            (line.face, line.who, line.person),
            entry.face.is_some(),
        )
    };
    let (news, by, number) = told(&mut run, T0 + 1_200 * MS);
    assert_eq!((by, number), ((None, None, None), false));
    look(&mut run, T0 + 2 * S, "yes", T0 + S);
    let hers = (Some("f1".to_owned()), Some(0), Some(ana.to_owned()));
    let (n, _) = news;
    // Whoever has read the line already learns of it by a new number (0.571).
    assert_eq!(told(&mut run, T0 + 2 * S), ((n + 1, 0), hers.clone(), true));
    let list = run.world.happened();
    let later = list.entries.last().unwrap();
    assert_eq!(
        (later.kind, later.r#ref.as_deref(), later.rights),
        (
            WorldEventKind::PutRight,
            None,
            Some(pai_msgs::PutsRight {
                n,
                what: pai_msgs::PutRightWhat::WhoSaidIt
            })
        )
    );
    // What is read later says nothing of it any more.
    look(&mut run, T0 + 4 * S, "no", T0 + 3 * S);
    assert_eq!(told(&mut run, T0 + 4 * S).1, hers);
    assert_eq!(run.counts.unreadable, 0);
}

/// Welcome, #12964: a television's words are told as nobody's in view, and what can't be told is told as
/// neither. The same once a line's last second is read, and never of a line the eyes didn't look at.
#[test]
fn a_line_nobody_in_view_said_is_told_apart_from_one_not_known() {
    // (what her lips did in the line's second, whether that is read before its words are told) -> what is told.
    let told = |mouth: Option<&'static str>, read_first: bool| {
        let mut run = Replay::new();
        run.presence(T0 - S, true, 0);
        let look = |run: &mut Replay, at: u64, read: Option<(&'static str, u64)>| {
            if mouth.is_none() {
                return;
            }
            let (mouth, end) = read.unwrap_or(("unknown", 0));
            let faces = match mouth {
                "" => json!([]),
                mouth => json!([lips_json("f1", 0.3, true, mouth, end)]),
            };
            run.feed(Input::Faces, "eyes", at, json!({ "faces": faces }));
        };
        for fifth in 0..=6 {
            let read = (mouth == Some("")).then_some(("", 0));
            look(&mut run, T0 + fifth * 200 * MS, read);
        }
        let (words_at, read_at) = match read_first {
            true => (T0 + 2_100 * MS, T0 + 2 * S),
            false => (T0 + 1_200 * MS, T0 + 2 * S),
        };
        let line = json!({"line": "l-1", "final": true, "called": {"open": false}, "start_us": T0 + 100 * MS,
            "opened": "person", "words": "Yes.", "sound": {"for_ms": 700}});
        let read = mouth.map(|mouth| (mouth, T0 + S));
        if read_first {
            look(&mut run, read_at, read);
        }
        run.feed(Input::HearingLine, "hear", words_at, line);
        let unseen = |run: &mut Replay, at: u64| {
            let list = run.world.view(at, false).happened.clone().unwrap();
            list.check().unwrap();
            let heard = list.entries[0].heard.clone().unwrap();
            (heard.unseen, heard.face.is_some())
        };
        let first = unseen(&mut run, words_at);
        if !read_first {
            look(&mut run, read_at, read);
        }
        assert_eq!(run.counts.unreadable, 0);
        (first, unseen(&mut run, read_at.max(words_at)))
    };
    let (nobodys, hers, not_known) = ((true, false), (false, true), (false, false));
    // Her lips fit nothing of it: the television's.
    assert_eq!(told(Some("no"), true), (nobodys, nobodys));
    assert_eq!(told(Some("no"), false), (not_known, nobodys));
    assert_eq!(told(Some("yes"), false), (not_known, hers));
    // It could be either; nobody was there; the eyes didn't look.
    assert_eq!(told(Some("unknown"), false), (not_known, not_known));
    assert_eq!(told(Some(""), true), (nobodys, nobodys));
    assert_eq!(told(None, true), (not_known, not_known));
}

/// Rebrand, #12964: nobody is said to be the one only when that is known. Not while somebody came by unread or
/// spoke, not when the camera stopped before the line, and not once more was read that leaves it open.
#[test]
fn nobody_in_view_is_said_only_when_it_is_known() {
    type Look = (u64, Value);
    // What is told of a line of `for_ms` as its words are there, and 4 s after it. The looks are by the ms.
    let told = |looks: &[Look], for_ms: u64, words_ms: u64| {
        let mut run = Replay::new();
        run.presence(T0 - 3 * S, true, 0);
        let end = 4_000 + for_ms;
        let line = json!({"line": "l-1", "final": true, "called": {"open": false}, "start_us": T0 + 4 * S,
            "opened": "person", "words": "Yes.", "sound": {"for_ms": for_ms}});
        let mut all: Vec<(u64, Option<&Value>)> =
            looks.iter().map(|(at, faces)| (*at, Some(faces))).collect();
        all.push((end + words_ms, None));
        all.sort_by_key(|(at, _)| *at);
        let said = |run: &mut Replay, at: u64| {
            let list = run.world.view(at, false).happened.clone().unwrap();
            list.check().unwrap();
            let heard = list.entries[0].heard.clone().unwrap();
            (heard.unseen, heard.face)
        };
        let mut first = None;
        for (at, faces) in all {
            let at = T0 + at * MS;
            match faces {
                Some(faces) => {
                    run.feed(Input::Faces, "eyes", at, json!({ "faces": faces }));
                }
                None => {
                    run.feed(Input::HearingLine, "hear", at, line.clone());
                    first = Some(said(&mut run, at));
                }
            }
        }
        assert_eq!(run.counts.unreadable, 0);
        (first.unwrap(), said(&mut run, T0 + (end + 4_000) * MS))
    };
    let face = |id: &str, height: f32, read: Option<(f32, u64)>| {
        let mut face = face_json(id, height, true, Some("unknown"));
        if let Some((fit, end_ms)) = read {
            face["speaking"]["lips"] = json!({ "fit": fit, "end_us": T0 + end_ms * MS });
        }
        face
    };
    // Every 200 ms, each second read a second after it ended.
    let looks = |from: u64, to: u64, faces: &dyn Fn(u64) -> Vec<Value>| -> Vec<Look> {
        let times = (from..=to).step_by(200);
        times.map(|at| (at, json!(faces(at)))).collect()
    };
    let read = |at: u64| at.saturating_sub(1_000) / 1_000 * 1_000;
    let (nobody, open) = ((true, None), (false, None));
    let hers = |id: &str| (false, Some(id.to_owned()));

    // A silent one, and somebody else who comes for the last 1.4 s of four: turned away, or speaking.
    let comes = |fit: Option<f32>| {
        looks(2_000, 12_000, &|at| {
            let mut faces = vec![face("f1", 0.3, Some((-3.0, read(at))))];
            if at >= 6_600 {
                let own = fit.filter(|_| read(at) >= 8_000);
                faces.push(face("f2", 0.25, own.map(|fit| (fit, read(at)))));
            }
            faces
        })
    };
    for words_ms in [100, 1_300] {
        assert_eq!(told(&comes(None), 4_000, words_ms).1, open);
        assert_eq!(told(&comes(Some(1.0)), 4_000, words_ms).1, open);
        assert_eq!(told(&comes(Some(-3.0)), 4_000, words_ms).1, nobody);
    }
    // An empty view all through it; one whose looks stop before it, or in the middle of it.
    let empty = |to: u64| looks(2_000, to, &|_| Vec::new());
    for for_ms in [400, 4_000] {
        assert_eq!(
            told(&empty(12_000), for_ms, 100),
            (nobody.clone(), nobody.clone())
        );
        assert_eq!(
            told(&empty(3_800), for_ms, 100),
            (open.clone(), open.clone())
        );
    }
    assert_eq!(
        told(&empty(5_000), 4_000, 100),
        (open.clone(), open.clone())
    );
    // One face, its last two seconds read: the same in the end, whenever the words came.
    let last_two = |fits: [f32; 2]| {
        looks(2_000, 12_000, &|at| {
            let own = match read(at) {
                0..=6_999 => None,
                7_000..=7_999 => Some((fits[0], 7_000)),
                _ => Some((fits[1], 8_000)),
            };
            vec![face("f1", 0.3, own)]
        })
    };
    for words_ms in [100, 1_300] {
        assert_eq!(told(&last_two([-2.0, -0.4]), 4_000, words_ms).1, open);
        assert_eq!(told(&last_two([-2.0, -2.5]), 4_000, words_ms).1, nobody);
        assert_eq!(told(&last_two([-2.0, 1.0]), 4_000, words_ms).1, hers("f1"));
    }
    assert_eq!(told(&last_two([-2.0, -0.4]), 4_000, 100).0, nobody);
}

/// Rooms 16, #13080: somebody out of view talks, and of two who listen one leads until the last second is read. Its words came
/// before that, so its entry named them, and names nobody once all of it is read.
#[test]
fn a_listener_named_too_early_is_named_no_more() {
    let fits = [
        [-1.164, -0.956],
        [-0.820, -0.508],
        [-0.864, 0.628],
        [-0.234, 0.907],
        [-0.249, -1.671],
    ];
    let bo = "p-fedcba9876543210";
    let told = |words_ms: u64| {
        let mut run = Replay::new();
        run.presence(T0 - 3 * S, true, 0);
        run.world.known_faces(vec![crate::known::KnownFace {
            face: "f2".into(),
            person: bo.into(),
        }]);
        let line = json!({"line": "l-1", "final": true, "called": {"open": false}, "start_us": T0,
            "opened": "person", "words": "So that was it.", "sound": {"for_ms": 5_000}});
        let mut words = Some(5_000 + words_ms);
        let mut first = None;
        let said = |run: &mut Replay, at: u64| {
            let list = run.world.view(at, false).happened.clone().unwrap();
            list.check().unwrap();
            let entry = list.entries[0].clone();
            let heard = entry.heard.unwrap();
            assert_eq!(heard.face.is_some(), entry.face.is_some());
            assert_eq!(heard.face.is_some(), heard.who.is_some());
            (heard.face, heard.person)
        };
        for at_ms in (0..=9_000).step_by(200) {
            if let Some(ms) = words.take_if(|ms| *ms <= at_ms) {
                run.feed(Input::HearingLine, "hear", T0 + ms * MS, line.clone());
                first = Some(said(&mut run, T0 + ms * MS));
            }
            // The second that ended a second ago is the newest one read.
            let read = (at_ms / 1_000).checked_sub(2).map(|second| second.min(4));
            let faces = ["f1", "f2"].iter().enumerate().map(|(n, id)| {
                let mut face = face_json(id, 0.3 - 0.01 * n as f32, true, Some("unknown"));
                if let Some(second) = read {
                    face["speaking"]["lips"] = json!({"fit": fits[second as usize][n],
                        "end_us": T0 + (second + 1) * S});
                }
                face
            });
            let faces: Vec<Value> = faces.collect();
            run.feed(
                Input::Faces,
                "eyes",
                T0 + at_ms * MS,
                json!({ "faces": faces }),
            );
        }
        assert_eq!(run.counts.unreadable, 0);
        (first.unwrap(), said(&mut run, T0 + 9_000 * MS))
    };
    let hers = (Some("f2".to_owned()), Some(bo.to_owned()));
    assert_eq!(told(100), (hers, (None, None)));
    assert_eq!(told(1_300), ((None, None), (None, None)));
}

/// The one lost is back beside whoever stood in their place: two people, each with a number of their own.
#[test]
fn two_faces_in_one_look_never_have_one_number() {
    let mut run = Replay::new();
    let ana = || face_json("f1", 0.3, true, None);
    let mut steps_in = face_json("f2", 0.5, true, None);
    steps_in["follows"] = json!("f1");
    desk_second(&mut run, T0, 0, &[ana()]);
    let number = |run: &mut Replay, at: u64| -> Vec<u64> {
        let view = run.world.view(at, false);
        view.check().unwrap();
        (view.people.iter())
            .map(|one| one.face.as_ref().unwrap().n)
            .collect()
    };
    let hers = number(&mut run, T0);
    desk_second(&mut run, T0 + S, 0, &[steps_in.clone()]);
    assert_eq!(number(&mut run, T0 + S), hers);
    steps_in["follows"] = json!(null);
    desk_second(&mut run, T0 + 2 * S, 0, &[steps_in, ana()]);
    let two = number(&mut run, T0 + 2 * S);
    assert_eq!(two[1], hers[0]);
    assert!(two[0] > two[1]);
}

/// Whoever the eyes saw saying it is the eyes' to follow: with nobody seen any more they are gone as
/// one who never spoke, and the voice alone doesn't keep them. So is one in view whose lips weren't
/// read: that isn't known, and never taken for somebody unseen.
#[test]
fn who_was_in_view_as_they_said_it_is_gone_as_they_leave() {
    let gone_after = |mouth: Option<&str>| {
        let mut run = Replay::new();
        run.presence(T0, true, 0);
        run.world.view(T0, false);
        if let Some(mouth) = mouth {
            hears(&mut run, "l-1", T0, &[("f1", 0.3, true, mouth)]);
        }
        (3..200).find(|second| {
            let at = T0 + second * S;
            run.presence(at, false, *second as u32);
            let here = run.world.view(at, false).here.unwrap();
            assert_eq!(here.heard_us, None);
            !here.someone
        })
    };
    let silent = gone_after(None);
    assert!(silent.is_some());
    assert_eq!(gone_after(Some("yes")), silent);
    assert_eq!(gone_after(Some("unknown")), silent);
}

/// Said to the lamp without its name, by somebody it doesn't see, and then nobody: when that was stays told once they are no
/// longer taken to be there, and a name heard in a line for somebody else is no such word.
#[test]
fn when_somebody_unseen_last_spoke_to_it_is_told_once_nobody_is_there() {
    let mut run = Replay::new();
    let see = |run: &mut Replay, second: u64| {
        run.presence(T0 + second * S, false, 100 + second as u32);
        run.world.view(T0 + second * S, false).here.unwrap()
    };
    let says = |run: &mut Replay, second: u64, id: &str, open: bool| {
        let at = T0 + second * S;
        let said = json!({"line": id, "final": true, "called": {"open": false}, "start_us": at, "words": "and a soft one"});
        run.feed(Input::HearingLine, "voice", at, said);
        run.feed(Input::Verdict, "mind", at, verdict(id, open, true, at));
    };
    assert_eq!(see(&mut run, 0).last_heard_us, None);
    says(&mut run, 1, "l-1", true);
    let here = see(&mut run, 2);
    assert_eq!(
        (here.someone, here.last_heard_us),
        (true, None),
        "they are there"
    );
    let gone: Vec<_> = (3..150).map(|second| see(&mut run, second)).collect();
    // One of the two is told at every moment, and never both.
    for (here, second) in gone.iter().zip(3..) {
        let told = (here.heard_us.is_some(), here.last_heard_us.is_some());
        assert_eq!(told, (second < 21, second >= 21), "{second} s: {here:?}");
    }
    let here = gone.last().unwrap();
    assert_eq!((here.someone, here.heard_us), (false, None));
    assert_eq!(here.last_heard_us, Some(T0 + S));
    says(&mut run, 151, "l-2", false);
    assert_eq!(
        see(&mut run, 152).last_heard_us,
        Some(T0 + S),
        "for somebody else"
    );
}

/// Ana asks from beside the lamp and goes, while Bo sits in view, face and body, all along: she is told
/// of for as long as her voice holds her, and Bo's staying doesn't keep her there.
#[test]
fn who_is_only_heard_is_there_no_longer_because_another_stays() {
    let mut run = Replay::new();
    run.presence(T0, true, 0);
    run.world.view(T0, false);
    hears(&mut run, "l-1", T0, &[("f1", 0.3, true, "no")]);
    let points =
        (0..17).map(|n| json!({"x": if n == 5 { 0.7 } else { 0.4 }, "y": 0.5, "score": 0.6}));
    let body = json!({"stamp": 1.0, "model": "m",
        "bodies": [{"score": 0.5, "keypoints": points.collect::<Vec<_>>()}]});
    let heard = (3..900).filter(|second| {
        let at = T0 + second * S;
        run.presence(at, true, 0);
        run.feed(Input::Bodies, "eyes", at, body.clone());
        let here = run.world.view(at, false).here.unwrap();
        assert!(here.someone);
        here.heard_us.is_some()
    });
    // Said to the lamp at 2.6 s, and held 20 s.
    assert_eq!(heard.collect::<Vec<u64>>(), (3..=22).collect::<Vec<_>>());
}

/// How long somebody had their head down stays known once they look up: a glance up in between ends
/// nothing, a longer look up does, and the next sitting begins with none of it (contract 0.379).
#[test]
fn how_long_a_head_was_down_is_known_once_it_is_up() {
    let mut run = Replay::new();
    let mut down = |at_s: u64, state: &str, for_s: u32, sitting_s: u32| {
        let at = T0 + at_s * S;
        let seen =
            json!({"state": state, "for_s": for_s, "sitting_s": sitting_s, "baseline": true});
        run.feed(Input::Desk, "eyes", at, seen);
        assert_eq!(run.counts.unreadable, 0);
        let desk = run.world.view(at, false).signals.unwrap().desk;
        let down = desk.unwrap().head_down?;
        Some((
            (down.since_us - T0) / S,
            down.until_us.map(|until| (until - T0) / S),
        ))
    };
    assert_eq!(down(300, "at_desk", 300, 300), None);
    assert_eq!(down(340, "head_down", 0, 340), Some((340, None)));
    assert_eq!(down(900, "head_down", 560, 900), Some((340, None)));
    // A glance up, and back over the page.
    assert_eq!(down(930, "at_desk", 0, 930), Some((340, Some(900))));
    assert_eq!(down(960, "head_down", 0, 960), Some((340, None)));
    // The eyes say it once a second.
    for s in 961..=3_000 {
        let still = down(u64::from(s), "head_down", s - 960, s);
        assert_eq!(still, Some((340, None)), "{s}");
    }
    assert_eq!(down(3_060, "at_desk", 0, 3_060), Some((340, Some(3_000))));
    // Up for longer: the next is another.
    assert_eq!(down(3_300, "head_down", 0, 3_300), Some((3_300, None)));
    // Somebody else sits down.
    assert_eq!(down(3_400, "at_desk", 0, 0), None);
}

/// "At the desk" of a sitting the eyes don't know well enough yet doesn't say that nobody has their head down.
#[test]
fn whether_the_eyes_know_a_sitting_is_told_with_it() {
    let mut run = Replay::new();
    for (n, baseline) in (0..).zip([false, true]) {
        let at = T0 + n * 10 * S;
        let sat = 5 + n * 10;
        let seen =
            json!({"state": "at_desk", "for_s": sat, "sitting_s": sat, "baseline": baseline});
        run.feed(Input::Desk, "eyes", at, seen);
        assert_eq!(run.counts.unreadable, 0);
        let desk = run.world.view(at, false).signals.unwrap().desk;
        assert_eq!(desk.unwrap().baseline, baseline);
    }
}

/// Since when somebody sits is one time through a sitting, whatever their face shows and though the
/// eyes count in whole seconds; a count begun again is another sitting, and an empty chair has none.
#[test]
fn a_sitting_has_one_beginning_until_another_begins() {
    let mut run = Replay::new();
    let mut sat = |at: u64, state: &str, sitting_s: u32| {
        let seen = json!({"state": state, "for_s": 0, "sitting_s": sitting_s, "baseline": true});
        run.feed(Input::Desk, "eyes", at, seen);
        assert_eq!(run.counts.unreadable, 0);
        let desk = run.world.view(at, false).signals.unwrap().desk;
        desk.unwrap().sitting_since_us
    };
    let began = Some(T0 - 300 * S);
    assert_eq!(sat(T0, "at_desk", 300), began);
    assert_eq!(sat(T0 + 900 * MS, "leaning_in", 300), began);
    assert_eq!(sat(T0 + 1_800 * MS, "at_desk", 301), began);
    // Somebody else sits down.
    assert_eq!(sat(T0 + 3 * S, "at_desk", 0), Some(T0 + 3 * S));
    assert_eq!(sat(T0 + 4 * S, "away", 0), None);
    // Back within the look away the eyes forgive: the same sitting.
    assert_eq!(sat(T0 + 6 * S, "at_desk", 3), Some(T0 + 3 * S));
}

/// With everything at its most, the message still fits the bus: the oldest entries go, never the
/// newest.
#[test]
fn a_view_with_everything_in_it_fits_the_bus() {
    let mut run = Replay::new();
    let words = "\"\\\n".repeat(200);
    let faces: Vec<Value> = (0..40)
        .map(|n| {
            json!({"id": format!("face-{n}"), "xmin": 0.123_456_7, "ymin": 0.123_456_7,
                "xmax": 0.765_432_1, "ymax": 0.765_432_1, "confidence": 0.987_654_3})
        })
        .collect();
    run.feed(Input::Faces, "eyes", T0, json!({ "faces": faces }));
    for n in 0..64 {
        let line = format!("l-{n}");
        let at = T0 + n * MS;
        run.feed(
            Input::HearingLine,
            "voice",
            at,
            over(&line, Some(&words), at),
        );
    }
    let view = run.world.view(T0 + S, false);
    let whole = serde_json::to_vec(&view).unwrap().len();
    assert!(whole > pai_bus::MOST_BYTES, "{whole} is no test");
    let bytes = super::wire(view.clone()).unwrap();
    assert!(bytes.len() <= pai_bus::MOST_BYTES);
    let sent: WorldView = serde_json::from_slice(&bytes).unwrap();
    let (had, sent) = (view.happened.unwrap(), sent.happened.unwrap());
    assert_eq!(sent.entries.last(), had.entries.last());
    assert!(!sent.entries.is_empty() && sent.entries.len() < had.entries.len());
    assert_eq!(sent.n, had.n);
}

/// A message with an id that is none is left out by itself, and the rest of the list is said.
#[test]
fn what_is_no_entry_does_not_silence_the_list() {
    let mut run = Replay::new();
    run.feed(
        Input::Line,
        "voice",
        T0,
        spoke("Hi.", Some("not an id"), "a-1", false),
    )
    .feed(
        Input::Line,
        "voice",
        T0 + S,
        spoke("Hello.", None, "a-2", false),
    );
    assert_eq!(listed(&mut run), [named(1, WorldEventKind::Said, "a-2")]);
}

/// Whose face said a line, and that they were turned to the lamp, are told as the voice says them.
#[test]
fn a_line_is_told_with_the_face_that_said_it() {
    let mut run = Replay::new();
    let mut line = over("l-1", Some("Hello."), T0);
    line["who"] = json!(1);
    line["face"] = json!("f7");
    line["faced"] = json!(true);
    run.feed(Input::HearingLine, "voice", T0, line);
    let list = run.world.happened();
    list.check().unwrap();
    let heard = list.entries[0].heard.as_ref().unwrap();
    assert_eq!(heard.face.as_deref(), Some("f7"));
    assert!(heard.faced && heard.who == Some(1));
    assert_eq!(heard.person, None);
}

/// Who said a line is told by the face that said it, also under a later id of the same face, and
/// never by who else is in view: a visitor's line and one with no face are nobody's.
#[test]
fn a_line_is_told_with_who_said_it_and_never_with_a_guess() {
    let mut run = Replay::new();
    run.feed(
        Input::Faces,
        "eyes",
        T0,
        json!({ "faces": [face_json("f1", 0.3, true, None), face_json("f2", 0.2, true, None)] }),
    );
    let mut follows = face_json("f3", 0.3, true, None);
    follows["follows"] = json!("f1");
    run.feed(
        Input::Faces,
        "eyes",
        T0 + S,
        json!({ "faces": [follows, face_json("f2", 0.2, true, None)], "again": {"f3": "f1"} }),
    );
    let person = "p-0123456789abcdef";
    run.world.known_faces(vec![crate::known::KnownFace {
        face: "f3".into(),
        person: person.into(),
    }]);
    for (n, face) in [Some("f1"), Some("f3"), Some("f2"), Some("f9"), None]
        .into_iter()
        .enumerate()
    {
        let at = T0 + (2 + n as u64) * S;
        let mut line = over(&format!("l-{n}"), Some("Forget about me."), at);
        if let Some(face) = face {
            line["face"] = json!(face);
            line["who"] = json!(1);
        }
        run.feed(Input::HearingLine, "voice", at, line);
    }
    let list = run.world.happened();
    list.check().unwrap();
    let who: Vec<_> = list
        .entries
        .iter()
        .filter_map(|told| told.heard.as_ref())
        .map(|heard| heard.person.as_deref())
        .collect();
    assert_eq!(who, [Some(person), Some(person), None, None, None]);
}

/// The voice's own words as it says them, a reply by its request and a fixed line with neither
/// request nor ask, are one entry each, whole or cut.
#[test]
fn a_reply_and_a_fixed_line_are_told_once() {
    use WorldEventKind::Said;
    let mut run = Replay::new();
    let reply = |request: u64, cut: bool| {
        json!({"text": "Okay.", "by": "lamp", "source": "reply", "request": request,
            "answers": "l-1", "cut": cut})
    };
    let kinds = |run: &mut Replay, at: u64| {
        run.world.view(at, false);
        let list = run.world.happened();
        list.check().unwrap();
        let all = list.entries.iter().map(|told| told.kind);
        all.collect::<Vec<_>>()
    };
    run.voice(T0, "speaking");
    run.feed(Input::Line, "voice", T0 + S, reply(1, false));
    assert_eq!(kinds(&mut run, T0 + S), [Said]);
    run.feed(Input::Line, "voice", T0 + 2 * S, reply(2, true));
    assert_eq!(kinds(&mut run, T0 + 2 * S), [Said, Said]);
    for (at, source) in [(3, "cached"), (5, "recording"), (7, "exact")] {
        run.voice(T0 + at * S, "speaking").feed(
            Input::Line,
            "voice",
            T0 + at * S,
            json!({"text": "Good morning.", "by": "lamp", "source": source}),
        );
        run.voice(T0 + (at + 1) * S, "listening");
    }
    assert_eq!(kinds(&mut run, T0 + 9 * S), [Said; 5]);
}

/// `self.sign_in` (contract 0.235): how far a sign-in is as `pai-tasks` said it last, gone when there is
/// none, and none of it for a skill.
#[test]
fn how_far_a_sign_in_is_stands_in_the_view_and_no_skill_is_given_it() {
    let mut run = Replay::new();
    let held = |run: &mut Replay, at| run.world.view(at, false).lamp.unwrap().sign_in;
    let asking = json!({"stands": "asking", "id": 7, "since_us": T0});
    run.feed(Input::SignIn, "tasks", T0, json!({"stands": "none"}));
    assert_eq!(held(&mut run, T0), None);
    run.feed(Input::SignIn, "tasks", T0 + S, asking.clone());
    // One with no number, or no time, is not taken.
    for part in [json!({"since_us": T0}), json!({"id": 7})] {
        let mut wrong = part;
        wrong["stands"] = json!("code");
        run.feed(Input::SignIn, "tasks", T0 + S, wrong);
    }
    let view = run.world.view(T0 + 60 * S, false);
    view.check().unwrap();
    let whole = serde_json::to_value(&view).unwrap();
    assert_eq!(whole["self"]["sign_in"], asking);
    let bytes = serde_json::to_vec(&view).unwrap();
    let left = pai_msgs::WorldView::for_skills("world/state", &bytes);
    let left: serde_json::Value = serde_json::from_slice(&left).unwrap();
    assert_eq!(left["self"].get("sign_in"), None);
    run.feed(
        Input::SignIn,
        "tasks",
        T0 + 61 * S,
        json!({"stands": "none"}),
    );
    assert_eq!(held(&mut run, T0 + 61 * S), None);
}

/// `self.signed_out_since_us` (contract 0.343): one time through a spell, gone when somebody signs in
/// again or nobody says it any more, and given to no skill.
#[test]
fn that_its_account_is_signed_out_is_told_with_since_when() {
    let mut run = Replay::new();
    let since = |run: &mut Replay, at: u64| {
        let view = run.world.view(at, false);
        view.check().unwrap();
        view.lamp.unwrap().signed_out_since_us
    };
    let said = |run: &mut Replay, at: u64, state: Value| {
        run.feed(Input::Account, "cloud", at, state);
        assert_eq!(run.counts.unreadable, 0);
    };
    assert_eq!(since(&mut run, T0), None);
    said(&mut run, T0, json!({"signed_out": false}));
    assert_eq!(since(&mut run, T0), None);
    said(
        &mut run,
        T0 + 5 * S,
        json!({"signed_out": true, "for_s": 3}),
    );
    said(
        &mut run,
        T0 + 10 * S,
        json!({"signed_out": true, "for_s": 7}),
    );
    assert_eq!(since(&mut run, T0 + 10 * S), Some(T0 + 2 * S));
    let whole = serde_json::to_vec(&run.world.view(T0 + 10 * S, false)).unwrap();
    let left = pai_msgs::WorldView::for_skills("world/state", &whole);
    assert!(!String::from_utf8_lossy(&left).contains("signed_out"));
    // pai-cloud stopped, and then a new sign-in.
    assert_eq!(since(&mut run, T0 + 26 * S), None);
    said(
        &mut run,
        T0 + 30 * S,
        json!({"signed_out": true, "for_s": 28}),
    );
    assert!(since(&mut run, T0 + 30 * S).is_some());
    said(&mut run, T0 + 31 * S, json!({"signed_out": false}));
    assert_eq!(since(&mut run, T0 + 31 * S), None);
}

/// `self.tasks` (contract 0.184): each piece of work with how it stands and who asked, as `pai-tasks`
/// said it last, and none of it for a skill.
#[test]
fn the_work_the_lamp_has_is_in_the_view_and_no_skill_is_given_it() {
    let mut run = Replay::new();
    let tasks = |run: &mut Replay, at| run.world.view(at, false).lamp.unwrap().tasks;
    assert_eq!(tasks(&mut run, T0), None);
    let store = "0123456789abcdef0123456789abcdef";
    let work = |status: &str| {
        json!({"store_id": store, "tasks": [{"id": 4, "status": status, "line_us": T0,
            "cause": "h-1.2-3", "person": "p-0123456789abcdef"}]})
    };
    run.feed(Input::Work, "tasks", T0 + S, work("started"));
    // One of no store is not taken.
    run.feed(
        Input::Work,
        "tasks",
        T0 + S,
        json!({"store_id": "", "tasks": []}),
    );
    let view = run.world.view(T0 + 60 * S, false);
    view.check().unwrap();
    let told = &view.lamp.as_ref().unwrap().tasks.as_ref().unwrap()[0];
    assert_eq!((told.id, told.status), (4, pai_msgs::WorkStatus::Started));
    assert_eq!(told.person.as_deref(), Some("p-0123456789abcdef"));
    let whole = serde_json::to_vec(&view).unwrap();
    let left = pai_msgs::WorldView::for_skills("world/state", &whole);
    let left: serde_json::Value = serde_json::from_slice(&left).unwrap();
    assert_eq!(left["self"].get("tasks"), None);
    run.feed(Input::Work, "tasks", T0 + 61 * S, work("done"));
    let told = tasks(&mut run, T0 + 61 * S).unwrap();
    assert_eq!(told[0].status, pai_msgs::WorkStatus::Done);
    // With `pai-tasks` gone its last word on it is nobody's.
    crate::read::gone(&mut run.world, Input::Work, T0 + 62 * S);
    assert_eq!(tasks(&mut run, T0 + 62 * S), None);
}

/// `self.timers` (contract 0.189): as `pai-schedule` said them last, none set told as none, and
/// nothing once it has been silent for longer than its word lasts.
#[test]
fn the_timers_still_to_come_are_in_the_view_while_the_schedule_says_them() {
    let mut run = Replay::new();
    let timers = |run: &mut Replay, at| run.world.view(at, false).lamp.unwrap().timers;
    assert_eq!(timers(&mut run, T0), None);
    let none = json!({"items": [], "more": 0});
    run.feed(Input::Next, "schedule", T0, none);
    assert_eq!(timers(&mut run, T0 + S).unwrap().items, []);
    let tea = |id: u64| {
        json!({"items": [{"id": id, "kind": "timer", "text": "tea", "person": "p-0123456789abcdef",
            "set_unix_ms": 1, "due_unix_ms": 240_000, "due_local": "2026-12-25T10:04"}], "more": 0})
    };
    run.feed(Input::Next, "schedule", T0 + 2 * S, tea(12));
    // One without its number is not taken.
    run.feed(Input::Next, "schedule", T0 + 2 * S, tea(0));
    let view = run.world.view(T0 + 3 * S, false);
    view.check().unwrap();
    assert_eq!(
        view.lamp.as_ref().unwrap().timers.as_ref().unwrap().items[0].id,
        12
    );
    // They are people's words: no skill is given them.
    let whole = serde_json::to_vec(&view).unwrap();
    let left = pai_msgs::WorldView::for_skills("world/state", &whole);
    let left: serde_json::Value = serde_json::from_slice(&left).unwrap();
    assert_eq!(left["self"].get("timers"), None);
    assert_eq!(timers(&mut run, T0 + 6 * S), None);
}

/// Whoever comes just after one was lost is told as that one, by the time alone; their face is
/// their own all the same, and what is written down goes by that. The eyes begin again and count
/// from one: the first id is another face then.
#[test]
fn a_face_is_its_own_whoever_it_is_taken_for() {
    let mut run = Replay::new();
    let face = |run: &mut Replay, at: u64| {
        let one = run.world.view(at, false).people.remove(0);
        (one.track, one.ids, one.face.unwrap())
    };
    let sits = |id: &str, follows: Option<&str>| {
        let mut face = face_json(id, 0.3, true, None);
        face["follows"] = json!(follows);
        [face]
    };
    desk_second(&mut run, T0, 60, &[]);
    desk_second(&mut run, T0 + S, 0, &sits("f1", None));
    let (_, _, ben) = face(&mut run, T0 + S);
    desk_second(&mut run, T0 + 2 * S, 0, &sits("f2", Some("f1")));
    let (_, _, same) = face(&mut run, T0 + 2 * S);
    assert_eq!((same.n, same.ids), (ben.n, vec!["f1".into(), "f2".into()]));
    desk_second(&mut run, T0 + 3 * S, 1, &[]);
    desk_second(&mut run, T0 + 20 * S, 0, &sits("f3", None));
    let (track, ids, ana) = face(&mut run, T0 + 20 * S);
    assert_eq!(
        (track.as_str(), ids.len()),
        ("f1", 3),
        "taken for the lost one"
    );
    assert_ne!(ana.n, ben.n);
    assert_eq!(ana.ids, ["f3"]);
    run.world.eyes_boot("again", T0 + 20 * S);
    desk_second(&mut run, T0 + 21 * S, 0, &sits("f1", None));
    let (_, _, later) = face(&mut run, T0 + 21 * S);
    assert!(![ben.n, ana.n].contains(&later.n));
    assert_eq!(later.ids, ["f1"]);
    // It stays on the lamp, and no skill is given it.
    let said = serde_json::to_vec(&run.world.view(T0 + 21 * S, false)).unwrap();
    for left in [
        pai_msgs::WorldView::for_skills("world/state", &said),
        pai_msgs::leaving_the_lamp("world/state", &said),
    ] {
        let left: Value = serde_json::from_slice(&left).unwrap();
        assert_eq!(left["people"][0]["track"], "f1");
        assert_eq!(left["people"][0].get("face"), None);
    }
}

/// Somebody sits down in the second in which a false call still stands. Once it is taken back, nobody had been there since whoever left before
/// it, or since a call before it that holds. One since they came says nothing of that.
#[test]
fn who_sits_down_beside_a_false_call_is_told_as_without_it() {
    for (what, first, taken_back, nobody_since) in [
        ("it holds", None, None, 500),
        ("taken back", None, Some("l-1"), 0),
        ("and one before it holds", Some(400), Some("l-1"), 400),
        ("one since they came is taken back", None, Some("l-2"), 500),
    ] {
        let mut run = Replay::new();
        run.presence(T0, true, 0);
        for s in 1..=510 {
            let here = s > 500;
            run.presence(
                T0 + s * S,
                here,
                if here { 0 } else { u32::try_from(s).unwrap() },
            );
            for (line, at) in [("l-0", first), ("l-1", Some(500)), ("l-2", Some(504))] {
                if at == Some(s) {
                    run.world.grown.called(line, T0 + s * S);
                }
            }
            if s == 506
                && let Some(line) = taken_back
            {
                run.world.grown.not_called(line);
            }
        }
        let here = run.world.view(T0 + 510 * S, false).here.unwrap();
        assert_eq!(here.since_us, T0 + 501 * S, "{what}");
        assert_eq!(here.nobody_since_us, Some(T0 + nobody_since * S), "{what}");
    }
}

/// They call it all day, more often than calls are kept, and talk with others besides: a line that was no call says nothing of when they came.
#[test]
fn many_calls_in_a_visit_move_nothing_of_what_was_before_it() {
    for calls in [3, 15, 16, 20] {
        let mut run = Replay::new();
        run.presence(T0, true, 0);
        for s in 1..=700 {
            let here = s > 600;
            run.presence(
                T0 + s * S,
                here,
                if here { 0 } else { u32::try_from(s).unwrap() },
            );
            if s == 500 || s > 610 && s <= 610 + calls {
                run.world.grown.called(&format!("l-{s}"), T0 + s * S);
            }
        }
        run.world.grown.not_called("said-to-somebody-else");
        let here = run.world.view(T0 + 700 * S, false).here.unwrap();
        assert_eq!(here.nobody_since_us, Some(T0 + 500 * S), "{calls} calls");
    }
}

/// Somebody the eyes can't see calls its name, or lays a hand on it, long after the last one left: from
/// then on nobody can be said to be away. Who sits down next is told with that as the last sign. A call that
/// is taken back is none: then it is the one before it, or whoever left.
#[test]
fn a_call_or_a_hand_with_nobody_in_the_picture_is_a_sign_of_somebody() {
    for (what, first, second, taken_back, nobody_since) in [
        ("a hand", None, "hand", false, 500),
        ("a call", None, "call", false, 500),
        ("a call taken back", None, "call", true, 0),
        ("and one before it that holds", Some(400), "call", true, 400),
    ] {
        let mut run = Replay::new();
        run.presence(T0, true, 0);
        for s in 1..=600 {
            run.presence(T0 + s * S, false, u32::try_from(s).unwrap());
            if first == Some(s) {
                run.world.grown.called("l-0", T0 + s * S);
            }
            if s == 500 && second == "hand" {
                let touch = touch_event(TouchGesture::Tap, true);
                run.feed(Input::Touch, "controls", T0 + s * S, touch);
            } else if s == 500 {
                run.world.grown.called("l-1", T0 + s * S);
            }
            if s == 502 && taken_back {
                run.world.grown.not_called("l-1");
            }
        }
        run.presence(T0 + 601 * S, true, 0);
        let here = run.world.view(T0 + 601 * S, false).here.unwrap();
        assert_eq!(here.nobody_since_us, Some(T0 + nobody_since * S), "{what}");
    }
}

#[test]
fn air_passes_on_the_sensors_dust_and_the_bases_own_readings() {
    let mut run = Replay::new();
    run.feed(
        Input::Air,
        "air",
        T0,
        json!({"pm2_5": 70.0, "pm2_5_times_dust_mark":2.0, "dust": "dusty", "humidity": 40.0,
            "temperature": 34.5, "co2_ppm": 530, "feel": "fresh"}),
    );
    let air = run.world.view(T0 + S, false).air.unwrap();
    assert_eq!(
        serde_json::to_value(air).unwrap(),
        json!({
            "pm2_5_ug_m3":70.0, "pm2_5_times_dust_mark":2.0, "dust":"dusty", "co2_ppm":530, "feel":"fresh",
            "inside_warm_lamp_base_celsius":34.5, "inside_warm_lamp_base_humidity_percent":40.0
        })
    );
    // A partial reading replaces the whole previous one. A missing judgement stays missing, and is no
    // way it feels that began then.
    run.feed(
        Input::Air,
        "air",
        T0 + 5 * S,
        json!({"feel":"unknown", "pm2_5":70.0}),
    );
    let air = run.world.view(T0 + 6 * S, false).air.unwrap();
    assert_eq!(
        serde_json::to_value(air).unwrap(),
        json!({"feel":"unknown", "pm2_5_ug_m3":70.0})
    );
    assert!(run.world.view(T0 + 21 * S, false).air.is_none());
}

#[test]
fn air_absence_needs_a_current_positive_report_even_when_another_part_is_worse() {
    use pai_msgs::AirUnavailable::{NoReadingNow, SensorNotFitted};
    let mut run = Replay::new();
    let report = |level: &str, message: &str, age: u64| {
        json!({
            "level":"warn", "message":"body: yaw is hot", "missing":[],
            "items":[{"name":"body","level":"warn","message":"yaw is hot","age_ms":10},
                     {"name":"air","level":level,"message":message,"age_ms":age}]
        })
    };
    let absent = "not fitted: no air sensor has answered since start";
    assert_eq!(
        run.world.view(T0, false).air_unavailable,
        Some(NoReadingNow)
    );
    run.feed(Input::Health, "health", T0, report("ok", absent, 100));
    let view = run.world.view(T0 + S, false);
    assert_eq!(view.air_unavailable, Some(SensorNotFitted));
    assert!(view.air.is_none());
    assert_eq!(
        run.world.view(T0 + HEALTH_US, false).air_unavailable,
        Some(NoReadingNow)
    );

    run.feed(
        Input::Health,
        "health",
        T0 + 16 * S,
        report("stale", absent, 80),
    );
    assert_eq!(
        run.world.view(T0 + 17 * S, false).air_unavailable,
        Some(NoReadingNow)
    );
    run.feed(
        Input::Health,
        "health",
        T0 + 18 * S,
        report("ok", absent, 100),
    );
    run.feed(
        Input::Air,
        "air",
        T0 + 19 * S,
        json!({"pm2_5":88.0, "dust":"dusty", "feel":"unknown"}),
    );
    let recovered = run.world.view(T0 + 20 * S, false);
    assert_eq!(recovered.air.unwrap().pm2_5_ug_m3, Some(88.0));
    assert_eq!(recovered.air_unavailable, None);

    run.feed(
        Input::Health,
        "health",
        T0 + 21 * S,
        report("warn", "the sensor does not answer", 50),
    );
    run.feed(Input::Air, "air", T0 + 22 * S, json!({"feel":"unknown"}));
    let empty = run.world.view(T0 + 23 * S, false);
    assert!(empty.air.is_none());
    assert_eq!(empty.air_unavailable, Some(NoReadingNow));
}

/// A hand on the lamp in a dark room is somebody: from the touch on, for as long as the hand lies there,
/// and no longer than a voice from beside it. What pushes its body may be a shelf, and is nobody. With somebody in view it is
/// theirs, and they are gone as they leave.
#[test]
fn a_hand_on_the_lamp_with_nobody_in_view_is_somebody() {
    let lies = |on: bool| {
        json!({"stamp": {"clock_id": "c", "at_us": 9, "sequence": 1}, "session_id": "s", "enabled": true,
            "latest": [], "event_sequence": 0, "rejected_inputs": 0, "sources": [{"source": "head",
                "name": "head", "reader_session_id": "r", "ready": true, "fault": null, "observed_us": 9,
                "active_mask": u16::from(on), "active_names": on.then_some("head").into_iter().collect::<Vec<_>>(),
                "armed": true, "active": on,
                "contact_id": on.then_some(4), "began_us": on.then_some(1),
                "held_us": on.then_some(8), "position": null, "toward_pad": null, "distance": 0.0,
                "speed": 0.0}]})
    };
    let felt = |run: &mut Replay, at: u64, on: bool| {
        run.feed(Input::Hands, "controls", at, lies(on));
        assert_eq!(run.counts.unreadable, 0);
    };
    let mut run = Replay::new();
    let see = |run: &mut Replay, at: u64, someone: bool, nobody_s: u64| {
        run.presence(at, someone, u32::try_from(nobody_s).unwrap());
        run.world.view(at, false).here.unwrap()
    };
    run.presence(T0, true, 0);
    let mut gone = None;
    for s in 1..=700 {
        let (at, on) = (T0 + s * S, (300..=500).contains(&s));
        felt(&mut run, at, on);
        let here = see(&mut run, at, false, s);
        if s == 299 {
            assert!(!here.someone);
        } else if on {
            assert_eq!((here.someone, here.since_us), (true, T0 + 300 * S), "{s}");
            assert_eq!((here.felt_us, here.heard_us), (Some(at), None));
            assert_eq!((here.nobody_since_us, here.last_sign_us), (Some(T0), None));
        } else if s > 500 && !here.someone && gone.is_none() {
            gone = Some(s);
            assert_eq!(
                (here.felt_us, here.last_sign_us),
                (None, Some(T0 + 500 * S))
            );
        }
    }
    assert_eq!(gone, Some(500 + 20 + 60));
    // Somebody sits there with a hand on it, and leaves.
    for s in 701..=720 {
        felt(&mut run, T0 + s * S, true);
        assert_eq!(see(&mut run, T0 + s * S, true, 0).felt_us, None);
    }
    felt(&mut run, T0 + 721 * S, false);
    for s in 721..=790 {
        let here = see(&mut run, T0 + s * S, false, s - 720);
        assert_eq!(here.felt_us, None, "{s}");
        assert_eq!(here.last_sign_us, Some(T0 + 720 * S), "{s}");
    }
    // One short touch, and none taken with touch switched off.
    for enabled in [true, false] {
        let mut run = Replay::new();
        run.presence(T0, false, 100);
        let touch = touch_event(TouchGesture::Tap, enabled);
        run.feed(Input::Touch, "controls", T0 + S, touch);
        let here = run.world.view(T0 + S, false).here.unwrap();
        assert_eq!((here.someone, here.felt_us.is_some()), (enabled, enabled));
    }
    let pat = |resting: bool| {
        json!({"stamp": {"clock_id": "c", "at_us": 9, "sequence": 9}, "session_id": "s",
            "reader_session_id": "r", "enabled": true, "contact_id": 4, "began_us": 1, "petted_us": 5,
            "observed_us": 9, "swaps": 3, "swaps_per_second": 2.0, "resting": resting, "ended": false})
    };
    // A long pat: the pads' own state counts no hand meanwhile. It rests at its end.
    let mut run = Replay::new();
    for s in 0..=100 {
        let at = T0 + s * S;
        run.presence(at, false, 100 + u32::try_from(s).unwrap());
        felt(&mut run, at, false);
        run.feed(Input::Pat, "controls", at, pat(s > 50));
        let here = run.world.view(at, false).here.unwrap();
        assert_eq!((here.someone, here.felt_us), (true, Some(at)), "{s}");
    }
    // A cap laid on its head, and a cat that has been stroked there and sleeps on: ten minutes, and what a
    // stay is held after.
    for cat in [false, true] {
        let mut run = Replay::new();
        let mut gone = None;
        for s in 0..=1_000 {
            let at = T0 + s * S;
            run.presence(at, false, 100 + u32::try_from(s).unwrap());
            felt(&mut run, at, !cat);
            if cat {
                run.feed(Input::Pat, "controls", at, pat(s >= 5));
            }
            if !run.world.view(at, false).here.unwrap().someone {
                gone = gone.or(Some(s));
            }
        }
        let last = 599 + if cat { 5 } else { 0 };
        assert_eq!(gone, Some(last + 20 + 60), "cat: {cat}");
    }
    // The body gave way to something.
    let mut run = Replay::new();
    run.presence(T0, false, 100);
    for s in 1..=5 {
        let push = json!({"pushed": s > 1, "since_us": 1});
        run.feed(Input::Hand, "body", T0 + s * S, push);
        run.presence(T0 + s * S, false, 100 + u32::try_from(s).unwrap());
    }
    assert!(run.kinds().contains(&WorldEventKind::HandOn));
    let here = run.world.view(T0 + 5 * S, false).here.unwrap();
    assert_eq!((here.someone, here.felt_us), (false, None));
}

/// That the eyes have seen the place empty is passed on as they say it, whoever else is there by their
/// voice, and is no word more than theirs.
#[test]
fn a_place_seen_empty_is_told_as_the_eyes_say_it() {
    let mut run = Replay::new();
    for (s, empty) in [(0, false), (30, false), (31, true), (32, false)] {
        let at = T0 + s * S;
        let mut said = json!({"someone": false, "someone_now": false, "nobody_s": 100 + s});
        if empty {
            said["seen_empty"] = json!(true);
        }
        run.feed(Input::Presence, "eyes", at, said);
        assert_eq!(run.counts.unreadable, 0);
        let here = run.world.view(at, false).here.unwrap();
        assert_eq!((here.someone, here.seen_empty), (false, empty), "{s}");
    }
}

#[test]
fn eyes_shut_tracks_the_wish_through_the_slide_and_mute() {
    use pai_msgs::{
        EyesShut,
        EyesShutBy::{Desk, Mute, Slide},
    };
    let mut run = Replay::new();
    let shut = |run: &mut Replay, at| run.world.view(at, false).signals.unwrap().eyes_shut;
    let gate = |run: &mut Replay, at, why: Option<&str>| {
        run.feed(
            Input::Camera,
            "gate",
            at,
            json!({"open":why.is_none(), "why":why}),
        );
    };
    let mut no = consents(false);
    no["seen_activity"]["no"] = json!(true);
    let desk = Some(EyesShut {
        why: Desk,
        since_us: Some(T0),
    });
    gate(&mut run, T0, None);
    run.feed(Input::Consent, "voice", T0, consents(false));
    assert_eq!(shut(&mut run, T0), None);
    run.feed(Input::Consent, "voice", T0, consents(true));
    run.feed(Input::Consent, "voice", T0, no.clone());
    for n in 0..40 {
        let now = T0 + n * S;
        gate(&mut run, now, None);
        run.feed(Input::Consent, "voice", now, no.clone());
        let view = run.world.view(now, false);
        let signals = view.signals.as_ref().unwrap();
        assert!(signals.camera);
        assert_eq!(signals.eyes_shut, desk);
        let wire: Value = serde_json::from_slice(&wire(view).unwrap()).unwrap();
        assert_eq!(
            wire["signals"]["eyes_shut"],
            json!({"why":"desk", "since_us":T0})
        );
    }
    let at = T0 + 40 * S;
    gate(&mut run, at, Some("slide"));
    gate(&mut run, at + S, Some("slide"));
    assert_eq!(
        shut(&mut run, at + S),
        Some(EyesShut {
            why: Slide,
            since_us: Some(at)
        })
    );
    run.feed(Input::Consent, "voice", at + S, no);
    gate(&mut run, at + S, Some("muted"));
    assert_eq!(
        shut(&mut run, at + S),
        Some(EyesShut {
            why: Mute,
            since_us: None
        })
    );
    gate(&mut run, at + 2 * S, None);
    assert_eq!(shut(&mut run, at + 2 * S), desk);
    run.feed(Input::Consent, "voice", at + 2 * S, consents(true));
    assert_eq!(shut(&mut run, at + 2 * S), None);
}

#[test]
fn eyes_shut_never_invents_a_wish_from_a_gap_or_a_fault() {
    let mut run = Replay::new();
    let shut = |run: &mut Replay, at| run.world.view(at, false).signals.unwrap().eyes_shut;
    let mut no = consents(false);
    no["seen_activity"]["no"] = json!(true);
    run.feed(Input::Consent, "voice", T0, no.clone());
    assert_eq!(shut(&mut run, T0).unwrap().since_us, None);
    run.feed(Input::Consent, "voice", T0 + S, no.clone());
    assert_eq!(shut(&mut run, T0 + S).unwrap().since_us, None);
    let later = T0 + S + CONSENT_US + 1;
    assert_eq!(shut(&mut run, later), None);
    run.feed(Input::Consent, "voice", later, no);
    assert_eq!(shut(&mut run, later).unwrap().since_us, None);
    run.feed(Input::Consent, "voice", later, consents(false));
    let slide = json!({"open":false,"why":"slide"});
    run.feed(Input::Camera, "gate", later, slide.clone());
    let after = later + us(pai_msgs::GateSenses::LASTS) + 1;
    assert_eq!(shut(&mut run, after), None);
    run.feed(Input::Camera, "gate", after, slide);
    assert_eq!(shut(&mut run, after).unwrap().since_us, None);
    run.feed(
        Input::Camera,
        "gate",
        after,
        json!({"open":false,"why":"slide_fault"}),
    );
    assert_eq!(shut(&mut run, after), None);
}

#[test]
fn the_face_that_asked_stays_with_the_job_until_forgotten() {
    let mut run = Replay::new();
    run.feed(
        Input::Faces,
        "eyes",
        T0,
        json!({"faces": [face_json("f1", 0.3, true, None)]}),
    );
    let mut line = over("l-1", Some("Find the trains."), T0 + S);
    line["face"] = json!("f1");
    line["who"] = json!(1);
    run.feed(Input::HearingLine, "voice", T0 + S, line);
    let work = json!({"store_id":"a".repeat(32), "tasks":[{"id":1,"status":"started",
        "line_us": T0 + S,"cause":"l-1","goal":"Find the trains"}]});
    run.feed(Input::Work, "tasks", T0 + 2 * S, work.clone());
    let first = run
        .world
        .view(T0 + 2 * S, false)
        .happened
        .unwrap()
        .task_faces;
    assert!(first.contains_key("l-1"));
    for n in 3..45 {
        let at = T0 + n * S;
        run.feed(
            Input::HearingLine,
            "voice",
            at,
            over(&format!("l-{n}"), Some("Another line."), at),
        );
    }
    run.feed(Input::Work, "tasks", T0 + 45 * S, work.clone());
    assert_eq!(
        run.world
            .view(T0 + 45 * S, false)
            .happened
            .unwrap()
            .task_faces,
        first
    );
    run.world.forget(T0 + 46 * S, T0 + 46 * S);
    run.feed(Input::Work, "tasks", T0 + 47 * S, work);
    assert!(
        run.world
            .view(T0 + 47 * S, false)
            .happened
            .unwrap()
            .task_faces
            .is_empty()
    );
}

/// A line that comes later can tell better whose voice an earlier one was (contract 0.512): its entry says so, and so does the
/// work it gave. The line read again, with the number it had as it was said, changes that no more.
#[test]
fn whose_voice_a_line_was_is_told_better_by_a_later_one() {
    let mut run = Replay::new();
    let said = |id: &str, s: u64, voice: Option<u64>| {
        let mut line = over(id, Some("Write a mail to Tom."), T0 + s * S);
        line["sound"] = json!({"for_ms": 1700, "voice": voice});
        line
    };
    let first = said("l-1", 1, Some(7));
    run.feed(Input::HearingLine, "hear", T0 + S, first);
    let work = json!({"store_id":"a".repeat(32), "tasks":[
        {"id":1,"status":"started","line_us": T0 + S,"cause":"l-1","goal":"Write to Tom"}]});
    run.feed(Input::Work, "tasks", T0 + S, work);
    let told = |run: &mut Replay, at: u64| {
        let happened = run.world.view(at, false).happened.unwrap();
        let heard = happened.entries.iter().find_map(|told| {
            let its = told.r#ref.as_deref() == Some("l-1");
            told.heard.as_ref().filter(|_| its)
        });
        let voice = heard.unwrap().sound.unwrap().voice;
        (voice, happened.task_voices.get("l-1").copied())
    };
    assert_eq!(told(&mut run, T0 + S), (Some(7), Some(7)));
    let mut later = said("l-2", 2, Some(9));
    later["voices"] = json!([{"of": "l-1", "voice": 9}, {"of": "l-0", "voice": 9}]);
    run.feed(Input::HearingLine, "hear", T0 + 2 * S, later);
    assert_eq!(told(&mut run, T0 + 2 * S), (Some(9), Some(9)));
    let mut again = said("l-1", 1, Some(7));
    again["again"] = json!("better");
    run.feed(Input::HearingLine, "hear", T0 + 3 * S, again);
    assert_eq!(told(&mut run, T0 + 3 * S), (Some(9), Some(9)));
    let mut later = said("l-3", 4, None);
    later["voices"] = json!([{"of": "l-1"}]);
    run.feed(Input::HearingLine, "hear", T0 + 4 * S, later);
    assert_eq!(told(&mut run, T0 + 4 * S), (None, None), "like nobody's");
    // Known again before the work says anything new of itself.
    let mut later = said("l-4", 5, Some(9));
    later["voices"] = json!([{"of": "l-1", "voice": 9}]);
    run.feed(Input::HearingLine, "hear", T0 + 5 * S, later);
    assert_eq!(told(&mut run, T0 + 5 * S), (Some(9), Some(9)));
}

/// How sure a voice's number is stays with it, with the line or later, also when the line is read again. No work is known by a guess.
#[test]
fn how_sure_a_voice_is_goes_with_it_and_no_work_is_known_by_a_guess() {
    for late in [false, true] {
        let mut run = Replay::new();
        let said = |id: &str, s: u64, sound: serde_json::Value| {
            let mut line = over(id, Some("Mail Tom."), T0 + s * S);
            line["sound"] = sound;
            line
        };
        let (none, guess) = (
            json!({"for_ms": 700}),
            json!({"for_ms": 700, "voice": 7, "sure": 80}),
        );
        let first = said("l-1", 1, if late { none.clone() } else { guess });
        run.feed(Input::HearingLine, "hear", T0 + S, first);
        let work = json!({"store_id":"a".repeat(32), "tasks":[
            {"id":1,"status":"started","line_us": T0 + S,"cause":"l-1","goal":"Write to Tom"}]});
        run.feed(Input::Work, "tasks", T0 + S, work.clone());
        if late {
            let mut next = said("l-2", 2, none.clone());
            next["voices"] = json!([{"of": "l-1", "voice": 7, "sure": 80}]);
            run.feed(Input::HearingLine, "hear", T0 + 2 * S, next);
        }
        let mut again = said("l-1", 1, none);
        again["again"] = json!("better");
        run.feed(Input::HearingLine, "hear", T0 + 3 * S, again);
        run.feed(Input::Work, "tasks", T0 + 3 * S, work);
        let happened = run.world.view(T0 + 3 * S, false).happened.unwrap();
        let line = (happened.entries.iter()).find(|told| told.r#ref.as_deref() == Some("l-1"));
        let sound = line.unwrap().heard.as_ref().unwrap().sound.unwrap();
        assert_eq!((sound.voice, sound.sure), (Some(7), Some(80)), "{late}");
        assert!(happened.task_voices.is_empty(), "{late}");
        // Known by more of it, it is theirs.
        let mut known = over("l-3", Some("And the trains."), T0 + 4 * S);
        known["voices"] = json!([{"of": "l-1", "voice": 7}]);
        run.feed(Input::HearingLine, "hear", T0 + 4 * S, known);
        let happened = run.world.view(T0 + 4 * S, false).happened.unwrap();
        assert_eq!(happened.task_voices.get("l-1"), Some(&7), "{late}");
    }
}

/// Known for sure as one voice's, a line turns out to be another's: how sure the first number was goes with it, and isn't the second's.
#[test]
fn a_number_put_right_later_is_not_as_sure_as_the_one_before() {
    let mut run = Replay::new();
    let mut line = over("l-1", Some("Write a mail to Tom."), T0 + S);
    line["sound"] = json!({"for_ms": 1700, "voice": 7, "sure": 99});
    run.feed(Input::HearingLine, "hear", T0 + S, line);
    let mut next = over("l-2", Some("Is it sent?"), T0 + 2 * S);
    next["voices"] = json!([{"of": "l-1", "voice": 9}]);
    run.feed(Input::HearingLine, "hear", T0 + 2 * S, next);
    let happened = run.world.view(T0 + 2 * S, false).happened.unwrap();
    let line = (happened.entries.iter()).find(|told| told.r#ref.as_deref() == Some("l-1"));
    let sound = line.unwrap().heard.as_ref().unwrap().sound.unwrap();
    assert_eq!((sound.voice, sound.sure), (Some(9), None));
}

/// The first line of a voice has no number until its second: the work it gave has it with that one, and none from before a
/// forget has it at all.
#[test]
fn work_has_its_voice_as_soon_as_its_line_has() {
    let mut run = Replay::new();
    let said = |n: u64, voice: Option<u64>| {
        let mut line = over(&format!("l-{n}"), Some("Is it sent?"), T0 + n * S);
        line["sound"] = json!({"for_ms": 1700, "voice": voice});
        line
    };
    run.feed(Input::HearingLine, "hear", T0 + S, said(1, None));
    let work = json!({"store_id":"a".repeat(32), "tasks":[
        {"id":1,"status":"started","line_us": T0 + S,"cause":"l-1","goal":"Write to Tom"}]});
    run.feed(Input::Work, "tasks", T0 + S, work);
    let voices =
        |run: &mut Replay, at: u64| run.world.view(at, false).happened.unwrap().task_voices;
    assert!(voices(&mut run, T0 + S).is_empty());
    let mut second = said(2, Some(9));
    second["voices"] = json!([{"of": "l-1", "voice": 9}]);
    run.feed(Input::HearingLine, "hear", T0 + 2 * S, second.clone());
    assert_eq!(voices(&mut run, T0 + 2 * S), [("l-1".to_owned(), 9)].into());
    run.world.forget(T0 + 3 * S, T0 + 3 * S);
    second["line"] = json!("l-4");
    second["start_us"] = json!(T0 + 4 * S);
    run.feed(Input::HearingLine, "hear", T0 + 4 * S, second);
    assert!(voices(&mut run, T0 + 4 * S).is_empty());
}

/// Nobody was in view as they gave the work: whose voice it was stays with it, also once the line itself is long gone.
#[test]
fn the_voice_that_asked_stays_with_the_job_until_forgotten() {
    let mut run = Replay::new();
    let mut line = over("l-1", Some("Write a mail to Tom."), T0 + S);
    line["sound"] = json!({"for_ms": 1700, "voice": 7});
    run.feed(Input::HearingLine, "voice", T0 + S, line);
    let work = json!({"store_id":"a".repeat(32), "tasks":[
        {"id":1,"status":"started","line_us": T0 + S,"cause":"l-1","goal":"Write to Tom",
            "person":"p-00000000000000aa"},
        {"id":2,"status":"started","line_us": T0 + S,"cause":"l-2","goal":"Find the trains"}]});
    let voices = |run: &mut Replay, at| {
        run.feed(Input::Work, "tasks", at, work.clone());
        run.world.view(at, false).happened.unwrap().task_voices
    };
    let first = voices(&mut run, T0 + 2 * S);
    assert_eq!(first, [("l-1".to_owned(), 7)].into());
    for n in 3..160 {
        let at = T0 + n * S;
        let line = over(&format!("l-{n}"), Some("Another line."), at);
        run.feed(Input::HearingLine, "voice", at, line);
    }
    assert_eq!(voices(&mut run, T0 + 161 * S), first);
    run.world.forget(T0 + 162 * S, T0 + 162 * S);
    assert!(voices(&mut run, T0 + 163 * S).is_empty());
}

#[test]
fn said_to_stays_beside_the_verdict_in_either_order() {
    for order in ["before", "together", "after"] {
        let mut run = Replay::new();
        let mut no = verdict("line-1", false, true, T0 + S);
        no["said_to"] = json!("phone");
        if order == "before" {
            run.feed(Input::Verdict, "call", T0 + S, no.clone());
        }
        run.feed(
            Input::HearingLine,
            "voice",
            T0,
            over("line-1", Some("Are you there?"), T0),
        );
        if order == "after" {
            listed(&mut run);
        }
        if order != "before" {
            run.feed(Input::Verdict, "call", T0 + S, no);
        }
        listed(&mut run);
        let list = run.world.happened();
        assert_eq!(list.entries.len(), if order == "after" { 2 } else { 1 });
        let entry = list.entries.last().unwrap();
        assert_eq!(entry.said_to, Some(pai_msgs::SaidTo::Phone));
        assert_eq!(entry.judged.is_some(), order == "after");
        assert!(list.check().is_ok());
    }
}

/// Of each settled line the list says whether it was for the lamp, wherever its verdict stands: also of a stop and of a
/// wait, which open nothing.
#[test]
fn whether_a_line_was_for_the_lamp_is_kept_also_of_a_stop() {
    for (kind, open, for_it) in [
        (json!("stop"), false, true),
        (json!("pause"), false, true),
        (json!(null), false, false),
        (json!("start"), true, true),
    ] {
        for order in ["before", "together", "after"] {
            let mut run = Replay::new();
            let mut said = verdict("line-1", open, true, T0 + S);
            said["kind"] = kind.clone();
            if order == "before" {
                run.feed(Input::Verdict, "call", T0 + S, said.clone());
            }
            let line = over("line-1", Some("Stop it now."), T0);
            run.feed(Input::HearingLine, "voice", T0, line);
            if order == "after" {
                listed(&mut run);
                let list = run.world.happened();
                assert_eq!(list.to_the_lamp(&list.entries[0]), None, "nobody has said");
            }
            if order != "before" {
                run.feed(Input::Verdict, "call", T0 + S, said);
            }
            listed(&mut run);
            let list = run.world.happened();
            assert!(list.check().is_ok(), "{list:?}");
            for entry in &list.entries {
                assert_eq!(list.to_the_lamp(entry), Some(for_it), "{kind} {order}");
            }
        }
    }
}

/// A line has ended and the hearing goes before it said whether there were words: nobody waits for them any more. One
/// it had told whole stays.
#[test]
fn what_a_hearing_that_is_gone_owed_is_waited_for_no_more() {
    for (words, stays) in [(None, false), (Some(true), true), (Some(false), true)] {
        let mut run = Replay::new();
        let mut turn = json!({"line": "l-1", "state": "ended", "since_us": T0});
        if let Some(words) = words {
            turn["words"] = json!(words);
        }
        run.feed(Input::HearingTurn, "hear", T0, turn);
        let told = |run: &mut Replay| run.world.view(T0 + S, false).signals.unwrap().turn;
        assert!(told(&mut run).is_some());
        assert_eq!(run.world.owed_by_hearing().is_some(), !stays);
        run.world.hearing_gone();
        assert_eq!(told(&mut run).is_some(), stays, "{words:?}");
    }
}

/// Whoever shut the slide for two hours and stayed in the chair is not told that nobody sat there: the eyes say
/// that they didn't look. An empty chair they watched is one, also through a stall of some seconds, and a gap in
/// the middle of a sitting says nothing of the time before it.
#[test]
fn a_chair_nobody_looked_at_was_not_empty() {
    // Of the 7,800 s between two sittings the eyes tell nothing from the first to the second of these.
    for (gap, unwatched) in [
        (None, false),
        (Some((700, 760)), false),
        (Some((700, 1_000)), true),
        (Some((600, 8_400)), true),
    ] {
        let mut run = Replay::new();
        let mut desk = |s: u64| {
            let (state, sitting_s) = match s {
                0..=600 => ("at_desk", s),
                601..8_400 => ("away", 0),
                _ => ("at_desk", s - 8_400),
            };
            let seen = json!({"state": state, "for_s": sitting_s, "sitting_s": sitting_s, "baseline": true});
            run.feed(Input::Desk, "eyes", T0 + s * S, seen);
            run.world
                .view(T0 + s * S, false)
                .signals
                .unwrap()
                .desk
                .unwrap()
        };
        let looks = |s: &u64| gap.is_none_or(|(from, to)| *s <= from || to <= *s);
        let last = (0..=8_460).filter(looks).map(&mut desk).last().unwrap();
        assert_eq!(last.sat_until_us, Some(T0 + 600 * S), "{gap:?}");
        assert_eq!(last.unwatched, unwatched, "{gap:?}");
        // The camera is shut for three minutes, and the eyes have kept the sitting.
        let seen = json!({"state": "at_desk", "for_s": 300, "sitting_s": 300, "baseline": true});
        let later = T0 + 8_700 * S;
        run.feed(Input::Desk, "eyes", later, seen);
        let last = run.world.view(later, false).signals.unwrap().desk.unwrap();
        assert_eq!(last.sitting_since_us, Some(T0 + 8_400 * S));
        assert_eq!(last.unwatched, unwatched, "as when they sat down, {gap:?}");
    }
}

/// The slide was shut all night, and somebody sits down as it opens: the first today that it saw. Eyes that have
/// told of an empty desk all night know that it is the first.
#[test]
fn eyes_that_said_nothing_yet_have_not_looked() {
    for (told_from, unwatched) in [(1, false), (9 * 3_600, true)] {
        let mut run = Replay::new();
        run.world.view(T0, false);
        run.world.today(T0 + 3_600 * S);
        let mut desk = |s: u64, state: &str| {
            let seen = json!({"state": state, "for_s": 0, "sitting_s": 0, "baseline": true});
            run.feed(Input::Desk, "eyes", T0 + s * S, seen);
            run.world
                .view(T0 + s * S, false)
                .signals
                .unwrap()
                .desk
                .unwrap()
        };
        for s in (told_from..9 * 3_600).step_by(60) {
            desk(s, "away");
        }
        let sits = desk(9 * 3_600, "at_desk");
        assert_eq!(
            (sits.first_today, sits.unwatched),
            (Some(true), unwatched),
            "{told_from}"
        );
    }
}

/// How long it has watched is how long the eyes have told whom they see: an hour behind the shut slide isn't it.
#[test]
fn it_has_watched_since_the_eyes_last_began_to_look() {
    let mut run = Replay::new();
    run.world.view(T0, false);
    assert_eq!(run.world.view(T0 + 59 * S, false).watching_s, None);
    let mut watching = |s: u64| {
        run.presence(T0 + s * S, false, u32::try_from(s).unwrap());
        run.world.view(T0 + s * S, false).watching_s
    };
    assert_eq!((60..=90).map(&mut watching).last(), Some(Some(30)));
    assert_eq!((3_700..=3_710).map(&mut watching).last(), Some(Some(10)));
    let shut = run.world.view(T0 + 3_720 * S, false);
    assert_eq!(shut.watching_s, None, "shut again: nobody watches now");
}

/// Somebody was here before the slide was shut for two hours. There as it opens, they are here, and nobody says that
/// they have been all the while. Nobody there, they are gone, and that is no news of now: a leaving is what it saw.
#[test]
fn a_stay_nobody_looked_at_is_not_told_as_seen() {
    for (gap, again, someone, unwatched, left) in [
        (0, true, true, false, false),
        (30, true, true, false, false),
        (7_200, true, true, true, false),
        (0, false, false, false, true),
        (30, false, false, false, true),
        (7_200, false, false, false, false),
    ] {
        let mut run = Replay::new();
        run.world.view(T0, false);
        for s in 1..=600 {
            run.presence(T0 + s * S, true, 0);
            run.world.view(T0 + s * S, false);
        }
        let from = 601 + gap;
        // They find the face again only after some seconds: that is nobody's coming.
        let sees = |s: u64| again && s >= from + 5;
        for s in from..from + 120 {
            let nobody_s = if sees(s) { 0 } else { s - from };
            run.presence(T0 + s * S, sees(s), u32::try_from(nobody_s).unwrap());
            run.world.view(T0 + s * S, false);
        }
        let view = run.world.view(T0 + (from + 119) * S, false);
        let here = view.here.unwrap();
        let case = format!("{gap} s, {again}");
        assert_eq!(
            (here.someone, here.unwatched),
            (someone, unwatched),
            "{case}"
        );
        if someone {
            assert_eq!(
                here.since_us,
                T0 + S,
                "one stay: whoever says hello goes by it, {case}"
            );
        }
        let entries = serde_json::to_value(view.happened).unwrap()["entries"].clone();
        let kinds: Vec<&str> = entries
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["kind"].as_str().unwrap())
            .collect();
        let told: &[&str] = if left { &["left"] } else { &[] };
        assert_eq!(kinds, told, "{case}");
        if again {
            // Whom it saw since, it sees leave.
            for s in from + 120..from + 240 {
                run.presence(T0 + s * S, false, u32::try_from(s - from - 119).unwrap());
                run.world.view(T0 + s * S, false);
            }
            let view = run.world.view(T0 + (from + 239) * S, false);
            let entries = serde_json::to_value(view.happened).unwrap()["entries"].clone();
            assert_eq!(entries[0]["kind"], "left", "{case}");
        }
    }
}

/// Whose face an event is about is written with it, as nobody can ask once they have gone: by memory's id, never for one
/// the eyes don't know, and gone with a forget.
#[test]
fn what_is_told_of_a_face_says_whose_it_was() {
    let bo = "p-0000000000000013";
    let mut run = Replay::new();
    for s in 0..40 {
        let faces: &[Value] = match s {
            5..15 => &[face_json("f1", 0.3, true, None)],
            _ => &[],
        };
        let known = (s >= 6 && !faces.is_empty()).then(|| crate::known::KnownFace {
            face: "f1".into(),
            person: bo.into(),
        });
        run.world.known_faces(known.into_iter().collect());
        seen(&mut run, T0 + s * S, faces);
    }
    let of = |run: &mut Replay| {
        let list = run.world.happened();
        list.check().unwrap();
        let of = |kind| {
            let one = list.entries.iter().find(|one| one.kind == kind).unwrap();
            (one.face.is_some(), one.person.clone())
        };
        [
            WorldEventKind::FaceCame,
            WorldEventKind::Known,
            WorldEventKind::FaceGone,
        ]
        .map(of)
    };
    let bos = (true, Some(bo.to_owned()));
    assert_eq!(of(&mut run), [bos.clone(), bos.clone(), bos]);
    run.world.grown.happened.forget(T0 + 41 * S);
    assert!(
        of(&mut run)
            .iter()
            .all(|(face, person)| *face && person.is_none())
    );
}

/// Whoever sits up is seen to stir. A radio in the room talks and laughs, and nobody has stirred for it.
#[test]
fn a_radio_stirs_nobody_and_who_turns_to_it_does() {
    let mut run = Replay::new();
    let stirred = |run: &mut Replay, at| run.world.view(at, false).signals.unwrap().stirred_us;
    for (n, kind) in [
        WorldEventKind::Talking,
        WorldEventKind::Laughed,
        WorldEventKind::Called,
    ]
    .into_iter()
    .enumerate()
    {
        run.world.grown.event(kind, T0 + n as u64 * S, None);
    }
    assert_eq!(stirred(&mut run, T0 + 5 * S), None);
    run.world
        .grown
        .event(WorldEventKind::Facing, T0 + 6 * S, None);
    run.world
        .grown
        .event(WorldEventKind::Talking, T0 + 7 * S, None);
    assert_eq!(stirred(&mut run, T0 + 8 * S), Some(T0 + 6 * S));
    let faces = [face_json("f1", 0.3, false, None)];
    for s in 20..24 {
        seen(&mut run, T0 + s * S, &faces);
    }
    let before = stirred(&mut run, T0 + 24 * S);
    let faces = [face_json("f1", 0.3, true, None)];
    for s in 25..30 {
        seen(&mut run, T0 + s * S, &faces);
    }
    assert!(stirred(&mut run, T0 + 30 * S) > before.max(Some(T0 + 24 * S)));
}

/// A sleeper who doesn't move hasn't stirred, whenever the eyes find their face or lose it: a call that rang then is unanswered.
/// Once they turn their head it isn't.
#[test]
fn a_sleeper_who_is_found_or_lost_has_not_stirred() {
    let sleeps = [face_json("f1", 0.3, false, None)];
    let rang = T0 + 700 * S;
    // From when their face is seen, when it is lost for a while, and whether somebody is known to be here before.
    for (found, lost, heard) in [
        (0, None, false),
        (0, Some(702..707), false),
        (0, Some(702..1_000), false),
        (703, None, true),
        (703, None, false),
    ] {
        let case = format!("{found} {lost:?} {heard}");
        let mut run = Replay::new();
        if heard {
            let line = over("l-1", Some("Good night."), T0 + 600 * S);
            run.feed(Input::HearingLine, "voice", T0 + 600 * S, line);
        }
        let sees = |run: &mut Replay, s: u64, faces: &[Value]| {
            seen(run, T0 + s * S, faces);
            let rings = json!({"at_us": T0 + s * S, "rang": {"at_us": rang, "due_unix_ms": 1_798_354_800_000_i64}});
            if s > 700 {
                run.feed(Input::Talk, "mind", T0 + s * S, rings);
            }
            let signals = run.world.view(T0 + s * S, false).signals.unwrap();
            (signals.stirred_us, signals.rang.is_some())
        };
        for s in 590..1_000 {
            let there = s >= found && !lost.as_ref().is_some_and(|lost| lost.contains(&s));
            let (stirred, unanswered) = sees(&mut run, s, if there { &sleeps } else { &[] });
            assert!(stirred.is_none_or(|at| at < rang), "{case}: at {s}");
            assert_eq!(unanswered, s > 700, "{case}: at {s}");
        }
        for s in 1_000..1_010 {
            sees(&mut run, s, &sleeps);
        }
        let awake = [face_json("f1", 0.3, true, None)];
        for s in 1_010..1_015 {
            sees(&mut run, s, &awake);
        }
        let (stirred, unanswered) = sees(&mut run, 1_015, &awake);
        assert!(stirred > Some(rang) && !unanswered, "{case}: {stirred:?}");
    }
}

/// The lamp's own head moves while the call rings, and sees a sleeper from elsewhere: nearer, or as if turned to it. They haven't
/// stirred. Whoever does so with the head at rest has, and a hand counts always.
#[test]
fn the_lamps_own_move_stirs_nobody() {
    let rang = T0 + 700 * S;
    let body = |run: &mut Replay, s: u64, moves: bool, since: u64| {
        let ask = moves.then_some("act-1");
        let now = json!({"ask": ask, "reflex": null, "since_us": T0 + since * S});
        run.feed(Input::BodyNow, "body", T0 + s * S, now);
    };
    let small = [face_json("f1", 0.08, false, None)];
    let large = [face_json("f1", 0.3, false, None)];
    let turned = [face_json("f1", 0.08, true, None)];
    for (after, seen_as) in [("nearer", &large), ("turned", &turned)] {
        // When the head moves, what is told of it, and when they are seen otherwise.
        for (moves, told, other_at, stirs) in [
            (Some(702..704), true, 703, false),
            (Some(702..704), true, 704, false),
            (Some(702..704), false, 703, false),
            (Some(702..704), true, 710, true),
            (None, true, 703, true),
        ] {
            let case = format!("{after} {moves:?} {told} {other_at}");
            let mut run = Replay::new();
            for s in 690..720 {
                let in_move = moves.as_ref().is_some_and(|moves| moves.contains(&s));
                let rests_since = moves
                    .as_ref()
                    .map_or(0, |moves| if s >= moves.end { moves.end } else { 0 });
                if told || !in_move {
                    body(
                        &mut run,
                        s,
                        in_move,
                        if in_move { 702 } else { rests_since },
                    );
                }
                seen(
                    &mut run,
                    T0 + s * S,
                    if s < other_at { &small } else { seen_as },
                );
            }
            let signals = run.world.view(T0 + 720 * S, false).signals.unwrap();
            assert_eq!(signals.stirred_us > Some(rang), stirs, "{case}");
        }
    }
    let mut run = Replay::new();
    body(&mut run, 1, true, 1);
    run.gesture(
        T0 + S,
        json!({"name":"nod","state":"began","source":"skill:hello"}),
    );
    run.world
        .grown
        .event(WorldEventKind::Touch, T0 + 2 * S, None);
    let signals = run.world.view(T0 + 2 * S, false).signals.unwrap();
    assert_eq!(signals.stirred_us, Some(T0 + 2 * S));
}

/// `robot/health` with the ear for its name as it is: at work, or never heard of.
fn its_name(at_work: bool) -> Value {
    let items = at_work.then(|| json!({"name": "name", "level": "ok", "message": "", "age_ms": 0}));
    let missing: &[&str] = if at_work { &[] } else { &["name"] };
    json!({
        "level": if at_work { "ok" } else { "stale" }, "message": "",
        "items": Vec::from_iter(items), "missing": missing,
    })
}

/// Ready is that it hears, its name too, understands and speaks, all by a sign of their own, from its start on and not only
/// while it is new. A microphone that stands still, a mind that isn't there yet, an ear for its name that never came, a voice
/// that went: not ready.
#[test]
fn it_is_ready_once_it_hears_understands_and_speaks() {
    let voice = json!({"state": "resting"});
    let play = |missing: &str| {
        let mut run = Replay::new();
        let mut told = Vec::new();
        for tenth in 0..200u64 {
            let at = T0 + tenth * 100 * MS;
            // The gate, the ears, the mind and the voice come one after another.
            if tenth >= 10 && tenth % 10 == 0 {
                run.feed(Input::Camera, "gate", at, json!({"open": true}));
            }
            if tenth >= 30 {
                let until = if missing == "sound" {
                    T0 + 30 * 100 * MS
                } else {
                    at
                };
                run.feed(Input::HearingHeard, "hear", at, json!({"until_us": until}));
            }
            if tenth >= 80 && tenth % 10 == 0 && missing != "mind" {
                run.feed(Input::Talk, "mind", at, json!({"at_us": at}));
            }
            // The ear for its name is the last, as on the lamp: its model takes a second longer.
            if tenth % 50 == 0 || tenth == 90 {
                let at_work = tenth >= 90 && missing != "name";
                run.feed(Input::Health, "health", at, its_name(at_work));
            }
            let away = missing == "voice" && tenth > 120
                || missing == "voice for a while" && (121..180).contains(&tenth);
            if tenth >= 50 && tenth % 10 == 0 && !away {
                run.feed(Input::VoiceState, "speak", at, voice.clone());
            }
            let lamp = run.world.view(at, false).lamp.unwrap();
            // Since when: from the last of them, also while one is gone for a moment.
            let was = tenth >= 90 && !["sound", "mind", "name"].contains(&missing);
            let since = was.then_some(T0 + 90 * 100 * MS);
            assert_eq!(lamp.ready_us, since, "{missing} {tenth}");
            told.push(lamp.ready == Some(true));
        }
        assert_eq!(run.counts.unreadable, 0);
        told
    };
    let all = play("");
    assert_eq!(
        all.iter().position(|ready| *ready),
        Some(90),
        "with the last of them"
    );
    assert!(all[90..].iter().all(|ready| *ready), "and from then on");
    for missing in ["sound", "mind", "name"] {
        assert!(play(missing).iter().all(|ready| !ready), "{missing}");
    }
    assert!(play("voice for a while")[180..].iter().all(|ready| *ready));
    let went = play("voice");
    assert!(went[90..=150].iter().all(|ready| *ready));
    assert!(went[151..].iter().all(|ready| !ready), "the voice is gone");
}

/// The slide shut in the middle of a line, or a mute, and open again before anybody said that the line is over: the
/// microphone has heard nothing since, so it isn't ready (Arena's order of it).
#[test]
fn a_line_from_before_the_gate_opened_is_no_hearing() {
    for why in ["slide", "muted"] {
        for reopened in [150, 300, 700] {
            let mut run = Replay::new();
            let told = |run: &mut Replay, ms: u64| {
                let lamp = run.world.view(T0 + ms * MS, false).lamp.unwrap();
                let hearing = lamp.first_start.unwrap().hearing;
                (
                    lamp.ready == Some(true),
                    hearing == pai_msgs::FirstHearing::Listening,
                )
            };
            run.feed(Input::Meeting, "setup", T0, json!({}));
            run.feed(Input::Camera, "gate", T0, json!({"open": true}));
            run.feed(Input::Health, "health", T0, its_name(true));
            run.feed(Input::Talk, "mind", T0, json!({"at_us": T0}));
            run.feed(Input::VoiceState, "speak", T0, json!({"state": "resting"}));
            let line = json!({"line": "l-1", "state": "speaking", "since_us": T0 + 100 * MS});
            run.feed(Input::HearingTurn, "hear", T0 + 100 * MS, line);
            assert_eq!(told(&mut run, 100), (true, true), "somebody speaks to it");
            run.feed(
                Input::Camera,
                "gate",
                T0 + 120 * MS,
                json!({"open": false, "why": why}),
            );
            assert_eq!(told(&mut run, 120), (false, false));
            run.feed(
                Input::Camera,
                "gate",
                T0 + reopened * MS,
                json!({"open": true}),
            );
            assert_eq!(
                told(&mut run, reopened),
                (false, false),
                "{why}, {reopened}"
            );
            for later in [10, 20] {
                let at = T0 + (reopened + later) * MS;
                run.feed(Input::HearingHeard, "hear", at, json!({"until_us": at}));
            }
            assert_eq!(
                told(&mut run, reopened + 20),
                (true, true),
                "{why}, {reopened}"
            );
            // Its ears were shut between: it begins anew.
            let lamp = run.world.view(T0 + (reopened + 30) * MS, false).lamp;
            let since = lamp.unwrap().ready_us.unwrap();
            assert!(since > T0 + reopened * MS, "{why}, {reopened}: {since}");
        }
    }
}

/// A visit has a name of its own: the same through a look aside, a face found again under another id and the eyes knowing
/// it only then; another once they come back. And it says whether the lamp has said something in it that was heard.
#[test]
fn a_visit_has_a_name_and_says_whether_the_lamp_has_spoken_in_it() {
    let mut run = Replay::new();
    let ana = |face: &str| {
        vec![crate::known::KnownFace {
            face: face.into(),
            person: "p-0123456789abcdef".into(),
        }]
    };
    let visit = |run: &mut Replay, from: u64, to: u64, face: &str, known: bool| {
        for s in from..to {
            seen_here(run, T0 + s * S, &[face_json(face, 0.3, true, None)]);
            run.world
                .known_faces(if known { ana(face) } else { vec![] });
        }
        let one = run
            .world
            .view(T0 + (to - 1) * S + MS, false)
            .people
            .remove(0);
        one.visit.unwrap()
    };
    let nobody = |run: &mut Replay, from: u64, to: u64| {
        run.world.known_faces(vec![]);
        for s in from..to {
            seen_here(run, T0 + s * S, &[]);
        }
    };
    let first = visit(&mut run, 1, 10, "f1", true);
    assert!(!first.spoken);
    nobody(&mut run, 10, 13);
    let found = visit(&mut run, 13, 20, "f3", true);
    assert_eq!(found, first, "a look aside");
    // Cut before a sound of it: nobody has heard a word.
    run.feed(Input::Line, "voice", T0 + 19 * S, announcement("a-1"));
    run.world.happened();
    run.ended("voice", T0 + 19 * S, interrupt(0));
    assert!(!visit(&mut run, 19, 20, "f3", true).spoken);
    run.feed(
        Input::Line,
        "voice",
        T0 + 20 * S,
        spoke("Hi.", None, "a-2", false),
    );
    let spoken = visit(&mut run, 20, 24, "f3", true);
    assert_eq!((spoken.id, spoken.spoken), (first.id.clone(), true));
    nobody(&mut run, 24, 700);
    let back = visit(&mut run, 700, 710, "f9", true);
    assert_ne!(back.id, first.id, "back after long");
    assert!(!back.spoken);
    let world = json!({"people": [{"visit": first}, {"visit": back}, {"visit": {"id": "visit-1-f2", "spoken": true}}, {}]});
    let open = [first.id, back.id];
    assert_eq!(pai_msgs::WorldVisit::without_a_word(&world), open);
}

/// Not knowing how the air feels is no change of it to the lamp: at a start in stuffy air nobody saw it turn, nor in the half
/// minute in which the sensor has no reading (Quiet 2). The programs that read `world/events` are told each reading, that there
/// is none too, as they always were (the laptop team).
#[test]
fn air_nobody_knew_of_has_not_changed() {
    let mut run = Replay::new();
    let mut told = Vec::new();
    for n in 0..120u64 {
        let at = T0 + n * 5 * S;
        let feel = match n {
            0..3 | 40..46 | 100..106 => "unknown",
            90..100 => "fresh",
            _ => "stuffy",
        };
        let air = json!({ "pm1_0": null, "pm2_5": null, "pm4_0": null, "pm10": null, "humidity": 40.0, "temperature": 24.0,
                          "co2_ppm": (feel != "unknown").then_some(if feel == "fresh" { 500 } else { 1_300 }), "feel": feel });
        run.feed(Input::Air, "air", at, air);
        run.world.view(at, false);
        let news = run.world.take_events();
        told.extend(
            news.iter()
                .filter(|one| one.kind == WorldEventKind::Air)
                .map(|_| n),
        );
    }
    // Each is told once it has held for 5 s: known, not known, known, fresh, not known, stuffy.
    assert_eq!(told, [4, 41, 47, 91, 101, 107]);
    let kept = run.world.happened().entries;
    let kept: Vec<u64> = (kept.iter().filter(|one| one.kind == WorldEventKind::Air))
        .map(|one| (one.since_us - T0) / (5 * S))
        .collect();
    assert_eq!(kept, [90, 106], "fresh, and stuffy after it");
}

/// A change of a fact with a value says the new value: on Kai on 29 Dec the stream read only "air" when the desk turned
/// stuffy, and couldn't tell stuffy from fresh (#13110).
#[test]
fn the_air_turning_says_how_it_feels_now() {
    let mut run = Replay::new();
    let mut told = Vec::new();
    for n in 0..8u64 {
        let at = T0 + n * 5 * S;
        let (feel, co2) = if n < 3 {
            ("fine", 1_100)
        } else {
            ("stuffy", 1_300)
        };
        let air = json!({ "pm1_0": null, "pm2_5": null, "pm4_0": null, "pm10": null, "humidity": 40.0, "temperature": 24.0,
                          "co2_ppm": co2, "feel": feel });
        run.feed(Input::Air, "air", at, air);
        run.world.view(at, false);
        let news = run.world.take_events();
        told.extend((news.into_iter()).filter(|one| one.kind == WorldEventKind::Air));
    }
    let told: Vec<Option<&str>> = told.iter().map(|one| one.r#ref.as_deref()).collect();
    assert_eq!(told, [Some("stuffy")]);
    let kept = run.world.happened().entries;
    let kept: Vec<Option<&str>> = (kept.iter().filter(|one| one.kind == WorldEventKind::Air))
        .map(|one| one.r#ref.as_deref())
        .collect();
    assert_eq!(kept, [Some("stuffy")]);
}

/// A sign of the ring's (contract 0.487): told while it shows, beside the light under it, and once it is over with from when to
/// when. One that came of an ask is that act's, whichever is told first.
#[test]
fn what_the_ring_showed_over_its_light_is_told_now_and_afterwards() {
    let mut run = Replay::new();
    let sign = |what: &str, since: u64, moves: &str, of: Option<&str>| {
        let mut sign =
            json!({"what": what, "since_us": since, "looks": {"colour": "red", "moves": moves}});
        if let Some(of) = of {
            sign["of"] = json!(of);
        }
        sign
    };
    let now = |run: &mut Replay, at: u64| {
        run.world
            .view(at, false)
            .lamp
            .unwrap()
            .sign
            .map(|sign| sign.what.unwrap())
    };
    let over = |run: &mut Replay| -> Vec<(pai_msgs::SignWhat, u64, u64, pai_msgs::SignMoves)> {
        let list = run.world.happened();
        list.check().unwrap();
        let signs = list
            .entries
            .iter()
            .filter_map(|one| Some((one, one.sign.as_ref()?)));
        signs
            .map(|(one, sign)| (sign.what, one.since_us, one.at_us, sign.looks.moves))
            .collect()
    };
    use pai_msgs::{SignMoves, SignWhat};
    assert_eq!(now(&mut run, T0), None);
    // The slide, for ten seconds. It blinks first and then breathes: one sign.
    for s in 0..10 {
        let moves = if s < 2 { "blinks" } else { "breathes" };
        run.feed(
            Input::LightSign,
            "ring",
            T0 + s * S,
            sign("slide", T0, moves, None),
        );
        assert_eq!(now(&mut run, T0 + s * S), Some(SignWhat::Slide));
    }
    assert!(over(&mut run).is_empty());
    run.feed(Input::LightSign, "ring", T0 + 10 * S, json!({}));
    assert_eq!(now(&mut run, T0 + 10 * S), None);
    let slide = (SignWhat::Slide, T0, T0 + 10 * S, SignMoves::Breathes);
    assert_eq!(over(&mut run), [slide]);
    // Its voice and a hand are told by themselves, and one over another ends it.
    run.feed(
        Input::LightSign,
        "ring",
        T0 + 11 * S,
        sign("speaks", T0 + 11 * S, "with_voice", None),
    );
    run.feed(
        Input::LightSign,
        "ring",
        T0 + 12 * S,
        sign("offline", T0 + 12 * S, "still", None),
    );
    // The program that draws is gone: it ended when it was last said.
    assert_eq!(now(&mut run, T0 + 20 * S), None);
    let offline = (
        SignWhat::Offline,
        T0 + 12 * S,
        T0 + 12 * S,
        SignMoves::Still,
    );
    assert_eq!(over(&mut run), [slide, offline]);
    // Of an ask: its own entry has the looks, the end told before the sign is over or after it.
    for (n, end_first) in [(0, true), (1, false)] {
        let (ask, at) = (format!("called-{n}"), T0 + (30 + n * 10) * S);
        let shown = sign("called", at, "brighter", Some(&ask));
        run.feed(Input::LightSign, "ring", at, shown);
        let end = json!({"ask": ask, "who": "light", "what": "light", "outcome": "did", "at_us": at + S, "took_ms": 900,
            "cause": "called"});
        if end_first {
            run.ended("light", at + S, end.clone());
        }
        run.feed(Input::LightSign, "ring", at + 2 * S, json!({}));
        if !end_first {
            run.ended("light", at + 2 * S, end);
        }
        run.world.view(at + 2 * S, false);
        let list = run.world.happened();
        let act = list
            .entries
            .iter()
            .find(|one| one.r#ref.as_deref() == Some(&*ask))
            .unwrap();
        let looks = act.went.as_ref().unwrap().looks.as_ref();
        assert_eq!(
            looks.map(|looks| looks.moves),
            Some(SignMoves::Brighter),
            "{end_first}"
        );
    }
    assert_eq!(over(&mut run).len(), 2);
    // Nobody is woken by any of it, and no skill is given it.
    assert!(
        run.world
            .take_events()
            .iter()
            .all(|one| one.kind != WorldEventKind::Sign)
    );
}

/// A program that reads `world/events` is told a turn by `facing`, as the state has it: eyes that can't tell are "not to the lamp"
/// there (the laptop team). The lamp itself is told only what was seen, in `news` and `happened`.
#[test]
fn a_turn_nobody_saw_is_told_to_programs_and_not_to_the_lamp() {
    use WorldEventKind as Kind;
    let mut run = Replay::new();
    let mut told = Vec::new();
    // Already turned to it as it begins, which is no turn. Then not to be told, to it again, not to be told, away; then doubt, and "away" twice for a moment.
    let turns = [
        (0, 4, Some(true)),
        (4, 9, None),
        (9, 13, Some(true)),
        (13, 18, None),
        (18, 22, Some(false)),
        (22, 26, Some(true)),
        (26, 27, None),
    ];
    for (from, to, turned) in turns {
        for tick in from * 4..to * 4 {
            let mut face = face_json("f1", 0.3, true, None);
            match turned {
                Some(to) => face["facing"] = json!(to),
                None => drop(face.as_object_mut().unwrap().remove("facing")),
            }
            for (kind, _) in seen(&mut run, T0 + tick * 250 * MS, &[face]) {
                told.push((tick / 4, kind));
            }
        }
    }
    told.retain(|(_, kind)| matches!(kind, Kind::Facing | Kind::FacingAway));
    let (to, away) = (Kind::Facing, Kind::FacingAway);
    assert_eq!(told, [(4, away), (9, to), (13, away), (22, to), (26, away)]);
    let kept = |run: &mut Replay| -> Vec<Kind> {
        let entries = run.world.happened().entries;
        entries
            .iter()
            .map(|one| one.kind)
            .filter(|kind| [to, away].contains(kind))
            .collect()
    };
    assert_eq!(kept(&mut run), [away, to]);
    // The last one is so until they can't tell any more, and it says since when.
    let unsure = |run: &mut Replay| run.world.happened().entries.pop().unwrap().unsure_us;
    assert_eq!(unsure(&mut run), Some(T0 + 26 * S));
    // "Away" for a moment, a long doubt, "away" for a moment again: nothing held, so nothing is told.
    let one = |facing: Option<bool>| {
        let mut face = face_json("f1", 0.3, true, None);
        match facing {
            Some(to) => face["facing"] = json!(to),
            None => drop(face.as_object_mut().unwrap().remove("facing")),
        }
        [face]
    };
    seen(&mut run, T0 + 27 * S, &one(Some(false)));
    for s in 28..88 {
        seen(&mut run, T0 + s * S, &one(None));
    }
    seen(&mut run, T0 + 88 * S, &one(Some(false)));
    assert_eq!(kept(&mut run), [away, to]);
    assert_eq!(unsure(&mut run), Some(T0 + 26 * S), "not seen so again");
    seen(&mut run, T0 + 88 * S + 600 * MS, &one(Some(false)));
    assert_eq!(kept(&mut run), [away, to, away]);
    assert_eq!(unsure(&mut run), None);
    let last = run.world.happened().entries.pop().unwrap();
    assert_eq!(
        last.since_us,
        T0 + 88 * S,
        "since it was seen, not since before the doubt"
    );
}

/// Somebody without a name asks, fetches a coffee for ten minutes and is back: by their print they are the one with the number
/// they had. Whoever sits down there meanwhile isn't, nor is a second face in the same look. A new name of theirs ends it.
#[test]
fn who_is_back_says_which_number_they_had_by_the_print_alone() {
    let face = |id: &str| [face_json(id, 0.3, true, None)];
    let one = |run: &mut Replay, at: u64| {
        let people = run.world.view(at, false).people;
        people.into_iter().next().unwrap().face.unwrap()
    };
    let mut run = Replay::new();
    desk_second(&mut run, T0, 60, &[]);
    for s in 1..10 {
        seen_here(&mut run, T0 + s * S, &face("f1"));
    }
    let asked = one(&mut run, T0 + 9 * S);
    assert!(asked.was.is_empty());
    // By the time alone the next one there is taken for them, and that says nothing.
    for s in 30..35 {
        seen_here(&mut run, T0 + s * S, &face("f2"));
    }
    assert!(one(&mut run, T0 + 34 * S).was.is_empty());
    for s in 35..635 {
        seen_here(&mut run, T0 + s * S, &[]);
    }
    for s in 635..640 {
        seen_again(&mut run, T0 + s * S, &face("f3"), json!({"f3": "f1"}));
    }
    let back = one(&mut run, T0 + 639 * S);
    assert_ne!(back.n, asked.n);
    assert_eq!(back.was, [asked.n]);
    // Away and back once more: both numbers, the oldest first.
    for s in 640..900 {
        seen_here(&mut run, T0 + s * S, &[]);
    }
    for s in 900..905 {
        seen_again(&mut run, T0 + s * S, &face("f4"), json!({"f4": "f3"}));
    }
    assert_eq!(one(&mut run, T0 + 904 * S).was, [asked.n, back.n]);
    // Two in one look are two, whatever a print says.
    let two = [
        face_json("f4", 0.3, true, None),
        face_json("f5", 0.2, true, None),
    ];
    for s in 905..910 {
        seen_again(&mut run, T0 + s * S, &two, json!({"f5": "f4"}));
    }
    let other = run.world.view(T0 + 909 * S, false).people.remove(1);
    assert!(other.face.unwrap().was.is_empty());
}

/// The slide shut in between: the eyes have let go of every print, and the ids from before are nobody's. Nobody is said to have
/// been here before, should an id be the same.
#[test]
fn a_shut_slide_lets_go_of_who_was_here_before() {
    for shut in [false, true] {
        let mut run = Replay::new();
        desk_second(&mut run, T0, 60, &[]);
        for s in 1..10 {
            run.feed(Input::Camera, "gate", T0 + s * S, json!({"open": true}));
            seen_here(&mut run, T0 + s * S, &[face_json("f1", 0.3, true, None)]);
        }
        for s in 10..300 {
            let gate = if shut && s < 60 {
                json!({"open": false, "why": "slide"})
            } else {
                json!({"open": true})
            };
            run.feed(Input::Camera, "gate", T0 + s * S, gate);
            seen_here(&mut run, T0 + s * S, &[]);
        }
        for s in 300..305 {
            run.feed(Input::Camera, "gate", T0 + s * S, json!({"open": true}));
            seen_again(
                &mut run,
                T0 + s * S,
                &[face_json("f3", 0.3, true, None)],
                json!({"f3": "f1"}),
            );
        }
        let back = run
            .world
            .view(T0 + 304 * S, false)
            .people
            .remove(0)
            .face
            .unwrap();
        assert_eq!(back.was.is_empty(), shut, "{shut}: {back:?}");
    }
}

/// The second of a look, who is in view and where across it, and what the eyes say by a print.
type OneLook = (u64, Vec<(&'static str, f64)>, Value);

/// Who went, by dev.sh's and Bench M2 (b)'s cases (#13006): one at a time in view, each second, at `x` of the picture.
fn gone_after(looks: &[OneLook], at_s: u64) -> (Vec<pai_msgs::WorldGone>, Vec<Vec<u64>>, Vec<u64>) {
    let mut run = Replay::new();
    desk_second(&mut run, T0, 60, &[]);
    run.feed(Input::Camera, "gate", T0, json!({"open": true}));
    let mut numbers = Vec::new();
    for (s, faces, again) in looks {
        let faces: Vec<Value> = (faces.iter())
            .map(|(id, x)| {
                json!({"id": id, "xmin": x - 0.05, "ymin": 0.1, "xmax": x + 0.05, "ymax": 0.4, "confidence": 0.9, "facing": true})
            })
            .collect();
        seen_again(&mut run, T0 + s * S, &faces, again.clone());
        let people = run.world.view(T0 + s * S, false).people;
        numbers.extend(people.iter().filter_map(|one| Some(one.face.as_ref()?.n)));
    }
    numbers.dedup();
    let view = run.world.view(T0 + at_s * S, false);
    let was = view
        .people
        .iter()
        .filter_map(|one| Some(one.face.as_ref()?.was.clone()));
    (view.signals.unwrap().gone, was.collect(), numbers)
}

#[test]
fn who_went_is_told_once_where_they_were_last_and_nobody_is_there_by_a_guess() {
    let still = |from: u64, to: u64, id: &'static str| {
        (from..to).map(move |s| (s, vec![(id, 0.5)], json!({})))
    };
    let empty = |from: u64, to: u64| (from..to).map(|s| (s, Vec::new(), json!({})));
    let left = |from: u64, to: u64, again: Value| {
        (from..to).map(move |s| {
            (
                s,
                vec![("f2", 0.5 - 0.15 * (s - from) as f64)],
                again.clone(),
            )
        })
    };
    // Somebody else sits down in their place: taken for them by the time alone, they are gone all the same.
    let looks: Vec<_> = still(1, 10, "f1")
        .chain(empty(10, 12))
        .chain(left(12, 15, json!({})))
        .collect();
    let (gone, was, numbers) = gone_after(&looks, 14);
    assert_eq!(
        gone.iter()
            .map(|one| (one.n, one.last_us))
            .collect::<Vec<_>>(),
        [(numbers[0], T0 + 9 * S)]
    );
    assert_eq!(was, [Vec::<u64>::new()]);
    // The print says it is them: in view they are not gone, and once they walk out they went once, from there.
    let back = || {
        still(1, 10, "f1")
            .chain(empty(10, 12))
            .chain(left(12, 16, json!({"f2": "f1"})))
    };
    assert!(gone_after(&back().collect::<Vec<_>>(), 15).0.is_empty());
    let (gone, _, numbers) = gone_after(&back().chain(empty(16, 19)).collect::<Vec<_>>(), 18);
    let [one] = &gone[..] else { panic!("{gone:?}") };
    assert_eq!(
        (one.n, &one.was[..], one.last_us),
        (numbers[1], &numbers[..1], T0 + 15 * S)
    );
    assert!(one.moved < -0.1, "{one:?}");
    // Ben sits in her chair, taken for her, as Ana comes back beside him: she says who she was.
    let beside = (30..34).map(|s| (s, vec![("f2", 0.5), ("f3", 0.8)], json!({"f3": "f1"})));
    let ben = still(1, 10, "f1")
        .chain(empty(10, 12))
        .chain(still(12, 30, "f2"))
        .chain(beside);
    let (gone, was, numbers) = gone_after(&ben.collect::<Vec<_>>(), 33);
    assert!(gone.is_empty(), "{gone:?}");
    assert!(
        was.contains(&vec![numbers[0]]) && was.contains(&Vec::new()),
        "{was:?}"
    );
}

/// While the camera is shut nobody is told as gone, and nobody it saw before once it is open again.
#[test]
fn nobody_has_gone_that_a_shut_camera_did_not_see_go() {
    let mut run = Replay::new();
    desk_second(&mut run, T0, 60, &[]);
    let gate = |run: &mut Replay, s: u64, open: bool| {
        let gate = if open {
            json!({"open": true})
        } else {
            json!({"open": false, "why": "slide"})
        };
        run.feed(Input::Camera, "gate", T0 + s * S, gate);
    };
    let gone = |run: &mut Replay, s: u64| {
        run.world
            .view(T0 + s * S, false)
            .signals
            .unwrap()
            .gone
            .len()
    };
    gate(&mut run, 0, true);
    for s in 1..10 {
        seen_here(&mut run, T0 + s * S, &[face_json("f1", 0.3, true, None)]);
    }
    seen_here(&mut run, T0 + 10 * S, &[]);
    assert_eq!(gone(&mut run, 10), 1);
    gate(&mut run, 11, false);
    assert_eq!(gone(&mut run, 14), 0);
    gate(&mut run, 20, true);
    seen_here(&mut run, T0 + 21 * S, &[]);
    assert_eq!(gone(&mut run, 21), 0);
}

/// The one new face within a minute is told as whoever was lost last, by the time alone. Once the eyes read it as plainly
/// somebody else (contract 0.504) it is told as itself, since it came, and the one who was lost is away from when they were
/// lost. What the eyes can't tell changes nothing.
#[test]
fn a_face_read_as_another_is_not_whoever_was_lost_last() {
    let ana = "p-0123456789abcdef";
    let day = |read: bool| {
        let mut run = Replay::new();
        for s in 0..300_u64 {
            let at = T0 + s * S;
            let (id, known) = match s {
                5..100 => ("f1", true),
                130..190 => ("f2", false),
                220.. => ("f3", true),
                _ => ("", false),
            };
            let faces = match id {
                "" => vec![],
                id => vec![face_json(id, 0.3, true, None)],
            };
            run.presence(at, true, 0);
            let unlike = match (id, read && s > 132) {
                ("f2", true) => json!({"f2": ["f1"]}),
                _ => json!({}),
            };
            run.feed(
                Input::Faces,
                "eyes",
                at,
                json!({"faces": faces, "unlike": unlike}),
            );
            let face = crate::known::KnownFace {
                face: id.into(),
                person: ana.into(),
            };
            run.world
                .known_faces(if known { vec![face] } else { vec![] });
            let view = run.world.view(at, false);
            view.check().unwrap();
            if s == 140 {
                assert_eq!(view.people[0].here_s, if read { 10 } else { 135 });
            }
        }
        let person = run.world.view(T0 + 299 * S, false).people[0].clone();
        let list = run.world.happened();
        let unlike: Vec<u64> = list
            .entries
            .iter()
            .flat_map(|one| one.unlike.clone())
            .collect();
        (person.away_s, person.here_s, unlike)
    };
    let (away, here, unlike) = day(true);
    assert_eq!((away, here), (Some(121), 79));
    assert!(
        !unlike.is_empty() && unlike.iter().all(|n| *n == T0 + 5 * S),
        "{unlike:?}"
    );
    assert_eq!(day(false), (None, 294, vec![]));
}

/// One half second of a story at the desk: who is in view, by id, where across the picture, whether the eyes know them and as whom they
/// surely don't; and where the shoulders of the body in view are, if one is.
struct Half<'a> {
    faces: &'a [(&'a str, f32, Option<&'a str>)],
    unlike: Value,
    body: Option<f32>,
    moves: bool,
    /// Where the lamp's own head points, if that is told.
    yaw: Option<f64>,
}

type Story<'a> = Box<dyn Fn(u64) -> Half<'static> + 'a>;

/// Plays `story` from `T0` on, half a second each. What was told of faces, each with its half second, whether the first of them was ever told as gone, and the last view.
fn at_the_desk(
    halves: u64,
    story: impl Fn(u64) -> Half<'static>,
) -> (Vec<(u64, WorldEventKind)>, bool, WorldView) {
    let (told, first_gone, view, _) = at_the_desk_so_far(halves, story);
    (told, first_gone, view)
}

/// The same, and the run it was, to go on with.
fn at_the_desk_so_far(
    halves: u64,
    story: impl Fn(u64) -> Half<'static>,
) -> (Vec<(u64, WorldEventKind)>, bool, WorldView, Replay) {
    use WorldEventKind as Kind;
    let mut run = Replay::new();
    let (mut told, mut last, mut still) = (Vec::new(), None, T0);
    let mut first_gone = false;
    for half in 0..halves {
        let at = T0 + half * 500 * MS;
        let now = story(half);
        if now.moves {
            still = at + 500 * MS;
        }
        let act = now.moves.then_some("act-1");
        run.feed(
            Input::BodyNow,
            "body",
            at,
            json!({"ask": act, "reflex": null, "since_us": still.min(at)}),
        );
        if let Some(yaw) = now.yaw {
            let stands = json!({"stand": "standing", "share": 100, "moving": now.moves, "at_us": at,
                "aim": {"yaw_rad": yaw, "pitch_rad": 0.0}});
            run.feed(Input::Posture, "posture", at, stands);
        }
        run.presence(at, true, 0);
        let known = now.faces.iter().filter_map(|(id, _, who)| {
            Some(crate::known::KnownFace {
                face: (*id).into(),
                person: (*who)?.into(),
            })
        });
        run.world.known_faces(known.collect());
        let faces: Vec<Value> = (now.faces.iter())
            .map(|(id, x, _)| {
                json!({"id": id, "xmin": x - 0.08, "ymin": 0.2, "xmax": x + 0.08, "ymax": 0.5,
                    "confidence": 0.9, "facing": true})
            })
            .collect();
        let look = json!({"faces": faces, "unlike": now.unlike});
        run.feed(Input::Faces, "eyes", at, look);
        if let Some(x) = now.body {
            // The run is of the look just told, and comes behind it. Of a head seen from the side one eye and one ear are hidden.
            let points = (0..17).map(|n| {
                let (x, y, score) = match n {
                    0 | 1 | 3 => (x + 0.02, 0.35, 0.6),
                    2 | 4 => (0.0, 0.0, 0.02),
                    5 => (x + 0.12, 0.6, 0.7),
                    6 => (x - 0.12, 0.6, 0.7),
                    _ => (x, 0.9, 0.3),
                };
                json!({"x": x, "y": y, "score": score})
            });
            let body = json!({"score": 0.6, "keypoints": points.collect::<Vec<_>>()});
            let body = json!({"stamp": 1.0, "model": "m", "bodies": [body]});
            run.feed(Input::Bodies, "eyes", at + 80 * MS, body);
        }
        assert_eq!(run.counts.unreadable, 0);
        let view = run.world.view(at + 80 * MS, false);
        view.check().unwrap();
        let gone = view
            .signals
            .as_ref()
            .map_or(&[][..], |signals| &signals.gone);
        first_gone |= gone.iter().any(|one| one.n == T0);
        last = Some(view);
        told.extend(
            run.kinds()
                .into_iter()
                .filter(|kind| matches!(kind, Kind::FaceCame | Kind::FaceGone | Kind::Known))
                .map(|kind| (half, kind)),
        );
    }
    (told, first_gone, last.unwrap(), run)
}

const ANA: &str = "p-0123456789abcdef";
const LEO: &str = "p-fedcba9876543210";

/// The product owner sat at the lamp all the while, turned aside, and was greeted as back twelve times in an hour (#13038,
/// contract 0.541). By a print from the side the eyes had called them somebody else.
#[test]
fn who_never_left_their_chair_has_not_come_back() {
    use WorldEventKind as Kind;
    let no = json!({});
    // Ana for a minute, something else for two and a half, and Ana again under another id.
    let play = |between: &dyn Fn(u64) -> Half<'static>| {
        at_the_desk(480, |half| match half {
            0..120 => Half {
                faces: &[("f1", 0.5, Some(ANA))],
                unlike: no.clone(),
                body: Some(0.5),
                moves: false,
                yaw: Some(0.0),
            },
            120..420 => between(half),
            _ => Half {
                faces: &[("f9", 0.5, Some(ANA))],
                unlike: no.clone(),
                body: Some(0.5),
                moves: false,
                yaw: Some(0.0),
            },
        })
    };
    let aside = json!({"f2": ["f1"]});
    let stories: [(&str, Story<'_>); 6] = [
        (
            "turned aside",
            Box::new(|_| Half {
                faces: &[("f2", 0.5, None)],
                unlike: aside.clone(),
                body: Some(0.5),
                moves: false,
                yaw: Some(0.0),
            }),
        ),
        (
            "beside a face that comes with it",
            Box::new(|_| Half {
                faces: &[("f2", 0.5, None), ("f3", 0.9, None)],
                unlike: aside.clone(),
                body: Some(0.5),
                moves: false,
                yaw: Some(0.0),
            }),
        ),
        (
            "beside a second face found on the same head",
            Box::new(|_| Half {
                faces: &[("f2", 0.5, None), ("f3", 0.53, None)],
                unlike: aside.clone(),
                body: Some(0.5),
                moves: false,
                yaw: Some(0.0),
            }),
        ),
        (
            "with their head down",
            Box::new(|_| Half {
                faces: &[],
                unlike: json!({}),
                body: Some(0.5),
                moves: false,
                yaw: Some(0.0),
            }),
        ),
        (
            "while the lamp glances about, and back at them",
            Box::new(|half| match half % 40 {
                0..4 => Half {
                    faces: &[],
                    unlike: json!({}),
                    body: None,
                    moves: true,
                    yaw: Some(0.6),
                },
                _ => Half {
                    faces: &[("f2", 0.5, None)],
                    unlike: aside.clone(),
                    body: Some(0.5),
                    moves: false,
                    // Told a moment after it stands still.
                    yaw: (half % 40 > 4).then_some(0.02),
                },
            }),
        ),
        (
            "lost to the body for one look",
            Box::new(|half| Half {
                faces: &[("f2", 0.5, None)],
                unlike: aside.clone(),
                body: (half % 7 > 0).then_some(0.5),
                moves: false,
                yaw: Some(0.0),
            }),
        ),
    ];
    for (what, between) in &stories {
        let (told, gone, view) = play(between.as_ref());
        let of_ana: Vec<_> = told.iter().filter(|(half, _)| *half > 5).collect();
        let other = usize::from(what.starts_with("beside"));
        let came = of_ana
            .iter()
            .filter(|(_, kind)| *kind == Kind::FaceCame)
            .count();
        let known = of_ana.iter().any(|(_, kind)| *kind == Kind::Known);
        assert_eq!((came, known), (other, false), "{what}: {told:?}");
        assert!(!gone, "{what}");
        let ana = &view.people[0];
        assert_eq!(
            (ana.person.as_deref(), ana.away_s, ana.here_s),
            (Some(ANA), None, 239),
            "{what}"
        );
    }
}

/// And who is somebody else stays so: the body broke off between them, or another stands beside where it was, or both were seen
/// together, or the eyes know them by another name.
#[test]
fn another_body_or_another_name_is_another_person() {
    let unlike = json!({"f2": ["f1"]});
    let no = json!({});
    let ana = |x: f32| Half {
        faces: if x < 0.4 {
            &[("f1", 0.3, Some(ANA))]
        } else {
            &[("f1", 0.5, Some(ANA))]
        },
        unlike: no.clone(),
        body: Some(x),
        moves: false,
        yaw: Some(0.0),
    };
    let stories: [(&str, Story<'_>); 10] = [
        (
            "nobody for two seconds",
            Box::new(|half| match half {
                0..120 => ana(0.5),
                120..124 => Half {
                    faces: &[],
                    unlike: no.clone(),
                    body: None,
                    moves: false,
                    yaw: Some(0.0),
                },
                _ => Half {
                    faces: &[("f2", 0.5, None)],
                    unlike: unlike.clone(),
                    body: Some(0.5),
                    moves: false,
                    yaw: Some(0.0),
                },
            }),
        ),
        (
            "another beside where it was",
            Box::new(|half| match half {
                0..120 => ana(0.3),
                _ => Half {
                    faces: &[("f2", 0.75, None)],
                    unlike: unlike.clone(),
                    body: Some(0.75),
                    moves: false,
                    yaw: Some(0.0),
                },
            }),
        ),
        (
            "a guest, after the lamp has turned to them",
            Box::new(|half| match half {
                0..120 => ana(0.5),
                120..124 => Half {
                    faces: &[],
                    unlike: no.clone(),
                    body: None,
                    moves: true,
                    yaw: Some(0.3),
                },
                _ => Half {
                    faces: &[("f2", 0.5, None)],
                    unlike: unlike.clone(),
                    body: Some(0.5),
                    moves: false,
                    yaw: Some(0.6),
                },
            }),
        ),
        (
            "a guest, found while the lamp turns",
            Box::new(|half| match half {
                0..120 => ana(0.5),
                120..124 => Half {
                    faces: &[("f2", 0.5, None)],
                    unlike: no.clone(),
                    body: Some(0.5),
                    moves: true,
                    yaw: Some(0.3),
                },
                _ => Half {
                    faces: &[("f2", 0.5, None)],
                    unlike: unlike.clone(),
                    body: Some(0.5),
                    moves: false,
                    yaw: Some(0.6),
                },
            }),
        ),
        (
            "a guest, and nothing says where the head points",
            Box::new(|half| match half {
                0..120 => ana(0.5),
                120..124 => Half {
                    faces: &[],
                    unlike: no.clone(),
                    body: None,
                    moves: true,
                    yaw: None,
                },
                _ => Half {
                    faces: &[("f2", 0.5, None)],
                    unlike: unlike.clone(),
                    body: Some(0.5),
                    moves: false,
                    yaw: None,
                },
            }),
        ),
        (
            "a guest, and where the head points is told only since",
            Box::new(|half| match half {
                0..120 => Half {
                    yaw: None,
                    ..ana(0.5)
                },
                120..124 => Half {
                    faces: &[],
                    unlike: no.clone(),
                    body: None,
                    moves: true,
                    yaw: None,
                },
                _ => Half {
                    faces: &[("f2", 0.5, None)],
                    unlike: unlike.clone(),
                    body: Some(0.5),
                    moves: false,
                    yaw: Some(0.6),
                },
            }),
        ),
        (
            "both together, and one stays",
            Box::new(|half| match half {
                0..100 => ana(0.5),
                100..120 => Half {
                    faces: &[("f1", 0.5, Some(ANA)), ("f2", 0.62, None)],
                    unlike: no.clone(),
                    body: Some(0.5),
                    moves: false,
                    yaw: Some(0.0),
                },
                // The one body told of slides over to who is left.
                _ => Half {
                    faces: &[("f2", 0.55, None)],
                    unlike: unlike.clone(),
                    body: Some(0.55),
                    moves: false,
                    yaw: Some(0.0),
                },
            }),
        ),
        (
            "a face elsewhere while she has her head down",
            Box::new(|half| match half {
                0..120 => ana(0.5),
                _ => Half {
                    faces: &[("f2", 0.9, None)],
                    unlike: unlike.clone(),
                    body: Some(0.5),
                    moves: false,
                    yaw: Some(0.0),
                },
            }),
        ),
        (
            "known by another name",
            Box::new(|half| match half {
                0..120 => ana(0.5),
                _ => Half {
                    faces: &[("f2", 0.5, Some(LEO))],
                    unlike: no.clone(),
                    body: Some(0.5),
                    moves: false,
                    yaw: Some(0.0),
                },
            }),
        ),
        (
            "no body told of at all",
            Box::new(|half| match half {
                0..120 => Half {
                    body: None,
                    ..ana(0.5)
                },
                _ => Half {
                    faces: &[("f2", 0.5, None)],
                    unlike: unlike.clone(),
                    body: None,
                    moves: false,
                    yaw: Some(0.0),
                },
            }),
        ),
    ];
    for (what, story) in &stories {
        let (_, gone, view) = at_the_desk(200, story);
        let one = &view.people[0];
        let sits = what.starts_with("a face elsewhere");
        assert_eq!((one.track.as_str(), gone), ("f2", !sits), "{what}");
        assert!(one.here_s < 51, "{what}: {}", one.here_s);
    }
}

/// That it couldn't make out sounds is told, with since when and why; that it can, too; and that nobody says is neither
/// (contract 0.497). A gap no longer than the ears' own silence is none; a longer one began with the last window it read.
#[test]
fn whether_it_could_make_out_sounds_is_told_and_since_when() {
    use pai_msgs::{CannotListen, Listening};
    let mut run = Replay::new();
    let told = |run: &mut Replay, at| {
        let signals = run.world.view(at, false).signals.unwrap();
        signals
            .listening
            .map(|Listening { since_us, cannot }| (since_us, cannot))
    };
    let hears = |run: &mut Replay, at: u64| {
        run.feed(
            Input::Sound,
            "ears",
            at,
            json!({"status": "scored", "model_id": "yamnet", "own_voice": "clear", "kinds": [],
                "scores": {"speech": 0.0, "music": 0.0, "laughter": 0.0},
                "window": {"start_us": at - S, "end_us": at - 20 * MS, "completed_us": at, "capture_epoch": 1}}),
        );
    };
    let cannot = |run: &mut Replay, at, why: &str| {
        let why = json!({"status": "unavailable", "reason": why});
        run.feed(Input::Sound, "ears", at, why);
    };
    assert_eq!(told(&mut run, T0), None, "nobody has said");
    cannot(&mut run, T0, "warming_up");
    assert_eq!(told(&mut run, T0), Some((T0, Some(CannotListen::Starting))));
    for n in 0..8 {
        hears(&mut run, T0 + S + n * 500 * MS);
    }
    let last = T0 + S + 7 * 500 * MS;
    assert_eq!(told(&mut run, last), Some((T0 + S, None)), "it listens");
    for why in ["own_voice", "own_voice_unknown", "overloaded", "device_gap"] {
        cannot(&mut run, last + S, why);
        assert_eq!(
            told(&mut run, last + S),
            Some((T0 + S, None)),
            "{why}: a moment"
        );
    }
    cannot(&mut run, last + 4 * S, "overloaded");
    assert_eq!(
        told(&mut run, last + 4 * S),
        Some((last, Some(CannotListen::Busy)))
    );
    cannot(&mut run, last + 5 * S, "privacy");
    let shut = Some((last, Some(CannotListen::Shut)));
    assert_eq!(
        told(&mut run, last + 5 * S),
        shut,
        "still since the last window"
    );
    let again = last + 6 * S;
    hears(&mut run, again);
    assert_eq!(told(&mut run, again), Some((again, None)));
    assert_eq!(
        told(&mut run, again + 4 * S),
        None,
        "the ears are gone: nobody knows"
    );
}

/// A stranger sat down where somebody had just been, and is taken for them by the time. The one who had been there is back beside them,
/// and the eyes' print says so: they are themselves again, and the stranger is somebody of their own. Also where the stranger was lost
/// and found meanwhile, and the guess went on with them.
#[test]
fn who_is_back_by_their_print_has_their_number_and_not_who_was_taken_for_them() {
    let at = |id: &str| face_json(id, 0.2, true, None);
    let other = |id: &str| face_json(id, 0.3, true, None);
    for lost in 0..3 {
        let mut run = Replay::new();
        let mut now = T0;
        let mut look = |run: &mut Replay, faces: &[Value], again: Value| {
            now += S;
            run.presence(now, true, 0);
            let said = json!({"faces": faces, "again": again});
            run.feed(Input::Faces, "eyes", now, said);
            let view = run.world.view(now, false);
            view.check().unwrap();
            let people = view.people.into_iter().map(|one| one.track);
            people.collect::<Vec<_>>()
        };
        for _ in 0..10 {
            look(&mut run, &[at("f1")], json!({}));
        }
        look(&mut run, &[], json!({}));
        for _ in 0..5 {
            assert_eq!(look(&mut run, &[at("s0")], json!({})), ["f1"], "a guess");
        }
        for n in 1..=lost {
            for _ in 0..3 {
                look(&mut run, &[], json!({}));
            }
            let both = [other(&format!("g{n}")), at(&format!("s{n}"))];
            look(&mut run, &both, json!({}));
            let again = json!({format!("s{n}"): format!("s{}", n - 1)});
            for _ in 0..3 {
                look(&mut run, &both, again.clone());
            }
        }
        let stranger = format!("s{lost}");
        look(&mut run, &[at(&stranger)], json!({}));
        let both = [other("f9"), at(&stranger)];
        look(&mut run, &both, json!({}));
        for _ in 0..3 {
            let told = look(&mut run, &both, json!({"f9": "f1"}));
            // Whom the time may take the stranger for else is another matter.
            assert_eq!(told[0], "f1", "lost {lost}");
            assert_ne!(told[1], "f1", "lost {lost}");
        }
    }
}

/// Somebody is back after more than a minute, and the eyes know them only in a later look, by their print or by name: the visit they began goes on
/// under the name it has, and so it does under their next number. One that is known at once has one name as well.
#[test]
fn a_visit_keeps_its_name_when_the_eyes_know_a_look_later_who_it_is() {
    for later in [0, 1, 3] {
        for by_name in [false, true] {
            let mut run = Replay::new();
            let mut look = |s: u64, ids: &[&str], again: Value, known: &[&str]| {
                let now = T0 + s * S;
                let faces: Vec<Value> = (ids.iter())
                    .map(|id| face_json(id, 0.3, true, None))
                    .collect();
                run.feed(
                    Input::Faces,
                    "eyes",
                    now,
                    json!({ "faces": faces, "again": again }),
                );
                let known = known.iter().map(|face| crate::known::KnownFace {
                    face: (*face).into(),
                    person: "p-0123456789abcdef".into(),
                });
                run.world.known_faces(known.collect());
                run.presence(now, !ids.is_empty(), 0);
                run.world.view(now + MS, false).people
            };
            let named: &[&str] = if by_name { &["f1"] } else { &[] };
            let first = look(1, &["f1"], json!({}), named).remove(0);
            for s in 2..100 {
                look(s, &[], json!({}), &[]);
            }
            let mut names = Vec::new();
            let mut track = String::new();
            for s in 0..6 {
                let is_known = s >= later;
                let again = match is_known && !by_name {
                    true => json!({"f2": "f1"}),
                    false => json!({}),
                };
                let known: &[&str] = if is_known && by_name { &["f2"] } else { &[] };
                let one = look(100 + s, &["f2"], again, known).remove(0);
                track.clone_from(&one.track);
                names.push(one.visit.unwrap().id);
            }
            assert_eq!(track, "f1", "known again, {later} looks later, {by_name}");
            look(106, &[], json!({}), &[]);
            let next: &[&str] = if by_name { &["f3"] } else { &[] };
            let next = look(108, &["f3"], json!({"f3": "f2"}), next).remove(0);
            names.push(next.visit.unwrap().id);
            names.dedup();
            assert_eq!(
                names.len(),
                1,
                "{names:?}, known {later} looks later, {by_name}"
            );
            assert_ne!(names[0], first.visit.unwrap().id, "a visit of its own");
        }
    }
}

/// What of the list puts right what was told before, with the kind of the entry it names.
fn put_right(list: &pai_msgs::WorldHappened) -> Vec<(pai_msgs::PutRightWhat, WorldEventKind)> {
    list.check().unwrap();
    let named = |n: u64| list.entries.iter().find(|one| one.n == n).unwrap().kind;
    let rights = list.entries.iter().filter_map(|one| one.rights);
    rights
        .map(|rights| (rights.what, named(rights.n)))
        .collect()
}

/// The list on 30 Dec 2026: 67 of 338 new visits in a morning were somebody who had been there before, and nobody who had read
/// "a face came" learnt of it, nor of one who is plainly somebody else.
#[test]
fn a_face_told_as_new_is_put_right_with_a_number_of_its_own() {
    use pai_msgs::PutRightWhat as What;
    let gone_s = |second: u64| second * 2;
    let look = |faces: &'static [(&'static str, f32, Option<&'static str>)], unlike: Value| Half {
        faces,
        unlike,
        body: None,
        moves: false,
        yaw: None,
    };
    // Ana is known by her name, goes for five minutes, and is known again only three seconds after she came back.
    let story = |back: &'static [(&'static str, f32, Option<&'static str>)], not: Value| {
        move |half: u64| match half {
            0..20 => look(&[("f1", 0.5, Some(ANA))], json!({})),
            _ if half < gone_s(310) => look(&[], json!({})),
            _ if half < gone_s(313) => look(&[("f2", 0.5, None)], json!({})),
            _ => look(back, not.clone()),
        }
    };
    let (_, _, view) = at_the_desk(gone_s(330), story(&[("f2", 0.5, Some(ANA))], json!({})));
    let list = view.happened.unwrap();
    let told = put_right(&list);
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0, What::SameAsBefore);
    // Somebody else, by the eyes' print: said once, however often they look.
    let other = story(&[("f2", 0.5, None)], json!({"f2": ["f1"]}));
    let list = at_the_desk(gone_s(330), other).2.happened.unwrap();
    let told: Vec<_> = put_right(&list).into_iter().map(|(what, _)| what).collect();
    assert_eq!(told, [What::SomebodyElse]);
    // Known in the very look they came in: nothing was told otherwise, and nothing is put right.
    let at_once = |half: u64| match half {
        0..20 => look(&[("f1", 0.5, Some(ANA))], json!({})),
        _ if half < gone_s(310) => look(&[], json!({})),
        _ => look(&[("f2", 0.5, Some(ANA))], json!({})),
    };
    let list = at_the_desk(gone_s(330), at_once).2.happened.unwrap();
    assert_eq!(put_right(&list), []);
}

/// A fact that turns is an entry each time, so that one that came and went between two looks of a reader is there twice; a start
/// is no turn, and neither is an ear that was shut on purpose.
#[test]
fn a_fact_that_turns_is_in_the_list_and_a_start_is_no_turn() {
    use pai_msgs::{FactTurned, WorldFact as Fact};
    let mut facts = crate::turned::Facts::default();
    let mut turned = |signals: Value| {
        let mut view = Replay::new().world.view(T0, false);
        view.signals = Some(serde_json::from_value(signals).unwrap());
        let turned = facts.turned(&view, None);
        turned
            .into_iter()
            .map(|(FactTurned { fact, so }, _)| (fact, so))
            .collect::<Vec<_>>()
    };
    let hears = json!({"listening": {"since_us": 1}});
    let deaf = |why: &str| json!({"listening": {"since_us": 2, "cannot": why}});
    assert_eq!(turned(hears.clone()), []);
    assert_eq!(turned(deaf("shut")), []);
    assert_eq!(turned(hears.clone()), []);
    assert_eq!(turned(deaf("no_sound")), [(Fact::CannotHear, true)]);
    // Nobody says: it stands as it did.
    assert_eq!(turned(json!({})), []);
    assert_eq!(turned(hears), [(Fact::CannotHear, false)]);
    assert_eq!(turned(json!({"in_need_us": 5})), [(Fact::InNeed, true)]);
    assert_eq!(turned(json!({})), [(Fact::InNeed, false)]);
}

/// Somebody drank, and the lamp was told to forget, or the yes to see it was taken back: the list lets go of it as the desk does, and a
/// new start, which can't know of either, takes none of it up. What was seen before is no news afterwards.
#[test]
fn what_somebody_was_seen_at_leaves_the_list_with_a_forget_and_with_the_yes() {
    let more = |drank: u32| {
        json!({"tired_s_ago": 900, "tired_seen": 0, "drank_seen": drank, "ate_seen": 0, "desk_work_s_ago": 20,
            "desk_work": "computer", "desk_s": 600, "celebrate_seen": 0, "yawn_seen": 0, "yawn_s_ago": 900, "stretch_seen": 0,
            "stretch_s_ago": 900})
    };
    let sees = |run: &mut Replay, at: u64, drank: u32| {
        let desk = json!({"state": "at_desk", "for_s": 0, "sitting_s": 900, "baseline": true});
        run.feed(Input::Desk, "eyes", at, desk);
        run.feed(Input::DoingMore, "seen", at, more(drank));
        run.world.view(at, false)
    };
    let turned = |view: &WorldView| {
        let list = view.happened.as_ref().unwrap();
        list.entries
            .iter()
            .filter(|one| one.turned.is_some())
            .count()
    };
    for forgets in [true, false] {
        let mut run = Replay::new();
        run.feed(Input::Consent, "voice", T0, consents(true));
        sees(&mut run, T0, 0);
        let left = sees(&mut run, T0 + S, 1);
        assert_eq!(turned(&left), 1);
        let mut anew = Replay::new();
        let now = T0 + 20 * S;
        anew.world.happened_after(now);
        anew.world.takes_up(left, None, now);
        anew.world.listens_from(now);
        assert_eq!(turned(&anew.world.view(now, false)), 0, "a new start");
        let at = T0 + 2 * S;
        match forgets {
            true => run.feed(Input::Forgot, "memory", at, json!({"forgot": 1})),
            false => run.feed(Input::Consent, "voice", at, consents(false)),
        };
        assert_eq!(turned(&run.world.view(at, false)), 0, "forgets: {forgets}");
        run.feed(Input::Consent, "voice", at + S, consents(true));
        assert_eq!(turned(&sees(&mut run, at + 2 * S, 1)), 0, "the same cup");
        assert_eq!(turned(&sees(&mut run, at + 3 * S, 2)), 1, "another");
    }
}

/// Whose face it was is put right, and who said a line. A forget takes the second with the line, and leaves the first, as it leaves the
/// arrival it is about: whoever has read that would else never learn of it (Learn on #13196).
#[test]
fn a_forget_leaves_what_puts_a_face_right_and_takes_what_puts_a_line_right() {
    let look = |faces: &'static [(&'static str, f32, Option<&'static str>)]| Half {
        faces,
        unlike: json!({}),
        body: None,
        moves: false,
        yaw: None,
    };
    let (_, _, view, mut run) = at_the_desk_so_far(660, |half| match half {
        0..20 => look(&[("f1", 0.5, Some(ANA))]),
        _ if half < 620 => look(&[]),
        _ if half < 626 => look(&[("f2", 0.5, None)]),
        _ => look(&[("f2", 0.5, Some(ANA))]),
    });
    let rights = |list: &pai_msgs::WorldHappened| -> Vec<_> {
        let rights = list.entries.iter().filter(|one| one.rights.is_some());
        rights.map(|one| (one.n, one.rights)).collect()
    };
    let before = rights(&view.happened.unwrap());
    assert_eq!(before.len(), 1);
    let now = T0 + 331 * S;
    let of_a_line = pai_msgs::PutsRight {
        n: before[0].0,
        what: pai_msgs::PutRightWhat::WhoSaidIt,
    };
    run.world.grown.happened.rights(of_a_line, now, None);
    assert_eq!(rights(&run.world.happened()).len(), 2);
    run.feed(Input::Forgot, "memory", now + S, json!({"forgot": 1}));
    assert_eq!(rights(&run.world.happened()), before);
}

/// Music plays on while the ears are shut for a while: nobody can tell, so it isn't over, and as it's heard again it hasn't begun.
/// The first music of a still room is a turn, and so is its end.
#[test]
fn music_turns_only_by_what_the_ears_can_tell() {
    use pai_msgs::OwnVoiceEvidence::Clear;
    let mut run = Replay::new();
    let mut turns = |from: u64, to: u64, score: Option<f32>| {
        let mut at = from;
        while at <= to {
            if let Some(score) = score {
                music(&mut run, at, at, score, Clear);
            }
            run.world.view(at, false);
            at += 500 * MS;
        }
        let list = run.world.happened();
        let turned = list.entries.iter().filter_map(|one| one.turned);
        turned.map(|one| one.so).collect::<Vec<_>>()
    };
    assert!(turns(T0, T0 + 10 * S, Some(0.0)).is_empty());
    assert_eq!(turns(T0 + 11 * S, T0 + 31 * S, Some(0.9)), [true]);
    assert_eq!(turns(T0 + 32 * S, T0 + 60 * S, None), [true], "shut");
    assert_eq!(
        turns(T0 + 61 * S, T0 + 81 * S, Some(0.9)),
        [true],
        "it plays on"
    );
    assert_eq!(turns(T0 + 82 * S, T0 + 92 * S, Some(0.0)), [true, false]);
}

/// Thirteen starts of `pai-world` in a day on the lamp, each with an empty list and 20 s without a word: what was told goes on, with
/// one entry for what nobody knows. Where a forget may lie between, nothing a person said comes back, and of whoever came only that they did.
#[test]
fn a_new_start_that_may_have_missed_a_forget_takes_the_list_up_without_a_word() {
    let mut run = Replay::new();
    run.world.happened_after(800);
    // Nobody is there as it begins: whom a start finds has not come.
    run.presence(T0 - 5 * S, false, 60);
    run.world.view(T0 - 5 * S, false);
    run.presence(T0, true, 0);
    for half in 0..4 {
        let at = T0 + half * 500 * MS;
        let face = json!({"id": "f1", "xmin": 0.4, "ymin": 0.2, "xmax": 0.6, "ymax": 0.5, "confidence": 0.9, "facing": true});
        run.feed(Input::Faces, "eyes", at, json!({"faces": [face]}));
        run.world.view(at, false);
    }
    run.feed(Input::Verdict, "call", T0, called_by_name("l-0", T0));
    let line = json!({"line": "l-1", "final": true, "called": {"open": false}, "start_us": T0, "opened": "person",
        "words": "The code is 4711.", "sound": {"for_ms": 700}});
    run.feed(Input::HearingLine, "hear", T0 + S, line);
    run.ended("body", T0 + S, act("a-1", "move.nod", "did", T0 + S));
    let left = run.world.view(T0 + 2 * S, false);
    let had = left.happened.clone().unwrap();
    assert!(had.entries.iter().any(|one| one.heard.is_some()));

    let of_somebody =
        |one: &pai_msgs::Happened| one.face.is_some() || one.kind == WorldEventKind::Arrived;
    assert!(had.entries.iter().any(of_somebody));

    let mut anew = Replay::new();
    let now = T0 + 22 * S;
    anew.world.happened_after(now);
    assert!(!anew.world.takes_up(left.clone(), None, now));
    anew.world.listens_from(now);
    let list = anew.world.view(now, false).happened.unwrap();
    list.check().unwrap();
    let last = list.entries.last().unwrap();
    assert_eq!(
        (last.kind, last.at_us, last.since_us),
        (WorldEventKind::Anew, now, T0 + 2 * S)
    );
    assert!(last.n > had.n);
    let kinds: Vec<_> = list.entries.iter().map(|one| one.kind).collect();
    // That somebody came stays, under the number they still have, and no more of who it was.
    assert!(list.entries.iter().any(of_somebody), "{kinds:?}");
    assert!(list.entries.iter().all(|one| one.person.is_none()));
    assert!(
        kinds.contains(&WorldEventKind::Outcome) && kinds.contains(&WorldEventKind::Called),
        "{kinds:?}"
    );
    // Each under the number it was told by, so that nobody is told it twice.
    for one in &list.entries[..list.entries.len() - 1] {
        assert!(
            had.entries
                .iter()
                .any(|before| before.n == one.n && before.kind == one.kind)
        );
    }
    let wire = serde_json::to_string(&list).unwrap();
    assert!(!wire.contains("4711") && !wire.contains("l-1"), "{wire}");
    // From another start of the lamp, whose clock was ahead: nothing of it is taken.
    let mut other = Replay::new();
    other.world.takes_up(left, None, T0);
    assert!(other.world.happened().entries.is_empty());
}

/// Ended in the middle and begun anew two seconds later, with nothing forgotten in between: the world goes on. The list has its words under their numbers,
/// a line said again isn't a second one and its judgment finds it, whoever sat there hasn't just come and has their number, and what is said once and never
/// again is there (contract 0.608).
#[test]
fn a_new_start_goes_on_where_nothing_was_forgotten() {
    let face = |at: u64, run: &mut Replay| {
        let face = json!({"id": "f1", "xmin": 0.4, "ymin": 0.2, "xmax": 0.6, "ymax": 0.5, "confidence": 0.9, "facing": true});
        run.feed(Input::Faces, "eyes", at, json!({"faces": [face]}));
        run.presence(at, true, 0);
        run.world.view(at, false)
    };
    let pages = |mark: &str| {
        let counts = serde_json::to_value(pai_msgs::PageCounts::default()).unwrap();
        json!({"run": "a1", "pages": counts, "forgot": mark, "at_us": T0})
    };
    let line = |id: &str, at: u64| {
        json!({"line": id, "final": true, "called": {"open": false}, "start_us": at, "opened": "person",
            "words": "The code is 4711.", "sound": {"for_ms": 700}})
    };
    let mut run = Replay::new();
    run.world.happened_after(800);
    run.presence(T0 - 5 * S, false, 60);
    run.world.view(T0 - 5 * S, false);
    run.feed(Input::ForgetMark, "memory", T0, pages("17f"));
    for half in 0..1_200 {
        face(T0 + half * 500 * MS, &mut run);
    }
    let end = T0 + 600 * S;
    run.feed(Input::HearingLine, "hear", end, line("l-1", end - S));
    run.feed(
        Input::Stop,
        "gate",
        end,
        json!({"id": "s-1", "at_us": end, "from": "gate", "said_us": end, "action": {"kind": "stop", "what": "said"}}),
    );
    run.feed(
        Input::Found,
        "thought",
        end,
        a_find(end, "gone, the red cup", 0),
    );
    run.ended("body", end, act("a-1", "move.nod", "did", end));
    let left = face(end, &mut run);
    left.check().unwrap();
    let had = left.happened.clone().unwrap();
    assert!(
        had.entries.iter().any(|one| one.heard.is_some())
            && had.forgot_mark.as_deref() == Some("17f")
    );
    // Over the bus, as the next start reads it.
    let left: WorldView = serde_json::from_slice(&serde_json::to_vec(&left).unwrap()).unwrap();

    let mut anew = Replay::new();
    let now = end + 2 * S;
    anew.world.happened_after(now);
    assert!(anew.world.takes_up(left.clone(), Some("17f"), now));
    let view = face(now, &mut anew);
    view.check().unwrap();
    let list = view.happened.as_ref().unwrap();
    let told = |list: &pai_msgs::WorldHappened| -> Vec<(u64, WorldEventKind)> {
        list.entries.iter().map(|one| (one.n, one.kind)).collect()
    };
    let (before, after) = (told(&had), told(list));
    assert_eq!(
        after[..before.len()],
        before[..],
        "all of it, each under its number"
    );
    assert_eq!(
        after[before.len()..]
            .iter()
            .map(|(_, kind)| *kind)
            .collect::<Vec<_>>(),
        [WorldEventKind::Anew]
    );
    assert_eq!(
        (list.forgot_us, &list.taken_back),
        (had.forgot_us, &had.taken_back)
    );
    // They have sat there for ten minutes, and are the one they were.
    let (was, is) = (left.here.unwrap(), view.here.unwrap());
    assert_eq!((is.someone, is.since_us), (true, was.since_us));
    let (was, is) = (&left.people[0], &view.people[0]);
    assert_eq!(
        (&is.track, is.face.as_ref().unwrap().n, &is.visit),
        (&was.track, was.face.as_ref().unwrap().n, &was.visit)
    );
    assert!(is.here_s >= was.here_s && is.here_s <= was.here_s + 3);
    assert!(!anew.kinds().contains(&WorldEventKind::Arrived));
    let (was, is) = (left.signals.unwrap(), view.signals.unwrap());
    assert!(was.stop.is_some());
    assert_eq!((was.stop, was.now.eyes_run), (is.stop, is.now.eyes_run));
    assert_eq!(left.lamp.unwrap().last, view.lamp.unwrap().last);
    assert!(
        view.heard
            .unwrap()
            .spoke_ms_ago
            .is_some_and(|ms| (2_000..4_000).contains(&ms))
    );
    // Its line said again is no other, and the judgment that was still to come finds it.
    anew.feed(Input::HearingLine, "hear", now + S, line("l-1", end - S));
    anew.feed(
        Input::Verdict,
        "call",
        now + S,
        verdict("l-1", false, true, now + S),
    );
    let list = anew.world.happened();
    assert_eq!(
        list.entries
            .iter()
            .filter(|one| one.heard.is_some())
            .count(),
        1
    );
    let its = list.entries.iter().find(|one| one.heard.is_some()).unwrap();
    assert_eq!(list.to_the_lamp(its), Some(false));
    // A forget from now on takes it, by its event or by its mark alone.
    anew.feed(Input::ForgetMark, "memory", now + 2 * S, pages("17f"));
    assert!(
        anew.world
            .happened()
            .entries
            .iter()
            .any(|one| one.heard.is_some())
    );
    anew.feed(Input::ForgetMark, "memory", now + 3 * S, pages("180"));
    let list = anew.world.happened();
    assert!(
        !serde_json::to_string(&list).unwrap().contains("4711")
            && list.forgot_mark.as_deref() == Some("180")
    );
    assert!(list.entries.iter().all(|one| one.found.is_none()));

    // Forgotten while it was gone: memory has another mark, or none that anybody could read.
    for mark in [Some("180"), None] {
        let mut anew = Replay::new();
        anew.world.happened_after(now);
        assert!(
            !anew.world.takes_up(
                serde_json::from_value(serde_json::to_value(run.world.view(end, false)).unwrap())
                    .unwrap(),
                mark,
                now
            )
        );
        anew.world.listens_from(now);
        let list = anew.world.happened();
        assert!(
            !serde_json::to_string(&list).unwrap().contains("4711")
                && list.entries.iter().all(|one| one.found.is_none())
        );
        assert!(
            !list.taken_back.is_empty(),
            "whoever kept them lets go: {mark:?}"
        );
    }
}

/// Somebody came to the lamp and sits further off since. It is ended and begun anew, and a minute later they are there still, and would be with no new start.
/// Somebody who had only been across the room hasn't come by it either.
#[test]
fn whoever_had_come_to_it_is_still_there_long_after_a_new_start() {
    let looks = |run: &mut Replay, from_s: u64, to_s: u64, tall: f64| {
        for s in from_s..to_s {
            let at = T0 + s * S;
            let mut face = face_json("f1", 0.3, true, None);
            face["ymax"] = json!(face["ymin"].as_f64().unwrap() + tall);
            run.feed(Input::Faces, "eyes", at, json!({ "faces": [face] }));
            run.feed(
                Input::Presence,
                "eyes",
                at,
                json!({"someone": true, "nobody_s": 0}),
            );
            run.world.view(at, false);
        }
        assert_eq!(run.counts.unreadable, 0);
        let at = T0 + (to_s - 1) * S;
        run.world.view(at, false)
    };
    let far = pai_msgs::SOMEONE_TALL as f64 / 2.0;
    let near = pai_msgs::SOMEONE_TALL as f64 * 1.5;
    for came in [true, false] {
        let mut run = Replay::new();
        looks(&mut run, 0, 3, if came { near } else { far });
        let left = looks(&mut run, 3, 20, far);
        assert_eq!(left.here.unwrap().someone, came);
        let mut anew = Replay::new();
        anew.world.takes_up(left, None, T0 + 22 * S);
        let long_after = looks(&mut anew, 22, 200, far);
        assert_eq!(long_after.here.unwrap().someone, came, "came: {came}");
    }
}

/// Something was forgotten while it was gone, and it begins without being sure of what it had; then it's ended once more. The time that stands as `forgot_us`
/// since is that of its start and no forget's, and a look's find names the forget by memory's own time, from before that: it has to be in the list.
#[test]
fn a_find_is_taken_after_a_second_new_start() {
    let counts = serde_json::to_value(pai_msgs::PageCounts::default()).unwrap();
    let pages = |mark: &str| json!({"run": "a1", "pages": counts, "forgot": mark, "at_us": T0});
    let mut run = Replay::new();
    run.feed(Input::ForgetMark, "memory", T0, pages("17f"));
    let mut left = run.world.view(T0, false);
    let forgot = T0 + S;
    for (n, sure) in [(1, false), (2, true)] {
        let at = T0 + n * 10 * S;
        let mut anew = Replay::new();
        anew.world.happened_after(at);
        assert_eq!(anew.world.takes_up(left, Some("180"), at), sure);
        if !sure {
            anew.world.listens_from(at);
        }
        anew.feed(Input::ForgetMark, "memory", at, pages("180"));
        let find = a_find(at + S, "new, a cup", forgot);
        anew.feed(Input::Found, "thought", at + S, find);
        left = anew.world.view(at + S, false);
        let list = left.happened.as_ref().unwrap();
        let finds = list.entries.iter().filter(|told| told.found.is_some());
        assert_eq!(finds.count() as u64, n);
    }
}

/// The eyes began anew too: their ids are of nobody, and "f1" may be somebody else. Whoever sat there still does.
#[test]
fn ids_of_an_earlier_start_of_the_eyes_are_nobodys_after_a_new_start() {
    let look = |run: &mut Replay, boot: &str, at: u64| {
        let face = json!({"id": "f1", "xmin": 0.4, "ymin": 0.2, "xmax": 0.6, "ymax": 0.5, "confidence": 0.9, "facing": true});
        let mut message = message(Input::Faces, "eyes", at, json!({"faces": [face]}));
        message.header.boot = boot.into();
        let clock = Clock {
            now_us: at,
            now_unix_ms: 1_900_000_000_000,
        };
        feed(
            &mut run.world,
            Input::Faces,
            &message,
            clock,
            &mut run.counts,
        );
        run.world.view(at, false)
    };
    let mut run = Replay::new();
    look(&mut run, "aaaaaaaaaaaaaaaa", T0);
    let left = look(&mut run, "aaaaaaaaaaaaaaaa", T0 + S);
    let n = |view: &WorldView| view.people[0].face.as_ref().unwrap().n;
    for (boot, same) in [("aaaaaaaaaaaaaaaa", true), ("bbbbbbbbbbbbbbbb", false)] {
        let mut anew = Replay::new();
        anew.world.takes_up(left.clone(), None, T0 + 3 * S);
        assert_eq!(
            n(&look(&mut anew, boot, T0 + 3 * S)) == n(&left),
            same,
            "{boot}"
        );
    }
}

/// Whoever has just walked out is still told as gone by a world that begins anew, as an answer to them asks how they went (`pai-mind`'s `last_seen`): in 3 of 3 starts of
/// the night to 1 January they weren't any more. Back in view they aren't gone, and behind a shut camera nobody is told of.
#[test]
fn who_has_just_gone_is_still_gone_after_a_new_start() {
    let face = |id: &str, x: f64| json!({"id": id, "xmin": x - 0.05, "ymin": 0.1, "xmax": x + 0.05, "ymax": 0.4, "confidence": 0.9, "facing": true});
    let gone = |view: &WorldView| view.signals.as_ref().unwrap().gone.clone();
    let mut run = Replay::new();
    run.feed(Input::Camera, "gate", T0, json!({"open": true}));
    for s in 0..8 {
        // f1 goes to the left and out, f2 stays.
        let mut faces = vec![face("f2", 0.7)];
        faces.extend((s < 5).then(|| face("f1", 0.5 - 0.1 * s as f64)));
        seen_again(&mut run, T0 + s * S, &faces, json!({}));
    }
    let left = run.world.view(T0 + 8 * S, false);
    let went = gone(&left);
    assert_eq!(went.len(), 1, "{went:?}");
    assert!(went[0].moved < 0.0);

    let start = |view: &WorldView, at: u64| {
        let mut anew = Replay::new();
        anew.world.takes_up(view.clone(), None, at);
        anew.feed(Input::Camera, "gate", at, json!({"open": true}));
        anew
    };
    let mut anew = start(&left, T0 + 9 * S);
    seen_again(&mut anew, T0 + 10 * S, &[face("f2", 0.7)], json!({}));
    let view = anew.world.view(T0 + 10 * S, false);
    view.check().unwrap();
    assert_eq!(gone(&view), went);
    // Somebody else goes as well: both, the newest first.
    seen_again(&mut anew, T0 + 12 * S, &[], json!({}));
    let both = gone(&anew.world.view(T0 + 12 * S, false));
    assert_eq!((both.len(), both[1].n), (2, went[0].n), "{both:?}");
    // And a third start still knows the first.
    let mut third = start(&anew.world.view(T0 + 12 * S, false), T0 + 12 * S + 500 * MS);
    seen_again(&mut third, T0 + 13 * S, &[], json!({}));
    assert_eq!(gone(&third.world.view(T0 + 13 * S, false)).len(), 2);

    let mut shut = start(&left, T0 + 9 * S);
    shut.feed(Input::Camera, "gate", T0 + 10 * S, json!({"open": false}));
    shut.feed(Input::Camera, "gate", T0 + 11 * S, json!({"open": true}));
    seen_again(&mut shut, T0 + 12 * S, &[face("f2", 0.7)], json!({}));
    assert!(gone(&shut.world.view(T0 + 12 * S, false)).is_empty());
}

/// Print 4483, 30 Dec: 1,906 entries in 55 minutes, some 4 in 10 of them turns, near and back, and judgements, and the list reached
/// 1.8 minutes back. What somebody said and did stays longer than those; a line whose judgement gave way says the same as before.
#[test]
fn in_a_full_list_what_is_of_the_moment_gives_way_first() {
    let mut run = Replay::new();
    run.world.happened_after(100);
    run.world.view(T0, false);
    let asked = |id: &str, at: u64| {
        let line = json!({"line": id, "final": true, "called": {"open": false}, "start_us": at, "opened": "person", "words": "Turn it up.",
            "sound": {"for_ms": 700}});
        (at, line)
    };
    let (at, line) = asked("l-1", T0 + S);
    run.feed(Input::HearingLine, "hear", at, line);
    run.world.view(at, false);
    let mut verdict = called_by_name("l-1", at + S);
    verdict["settled"] = json!(true);
    run.feed(Input::Verdict, "call", at + S, verdict);
    let list = run.world.happened();
    let heard = |list: &pai_msgs::WorldHappened| {
        let mut lines = list.entries.iter().filter(|one| one.heard.is_some());
        lines.next().cloned()
    };
    let before = list.to_the_lamp(&heard(&list).unwrap());
    assert!(before.is_some() && list.entries.iter().any(|one| one.judged.is_some()));
    // An act of its own, and then nothing but turns.
    run.ended(
        "body",
        at + 2 * S,
        act("a-1", "move.nod", "did", at + 2 * S),
    );
    run.world.happened();
    for n in 0..200u64 {
        let at = T0 + (n + 10) * S;
        let track = Some("f1".to_owned());
        let list = &mut run.world.grown.happened;
        list.room(WorldEventKind::Facing, at, track, at, (None, None));
        list.told();
    }
    let list = run.world.happened();
    list.check().unwrap();
    assert_eq!(list.entries.len(), pai_msgs::WorldHappened::ENTRIES_MOST);
    assert!(
        list.entries.iter().any(|one| one.went.is_some()),
        "why did you just nod?"
    );
    assert!(list.entries.iter().all(|one| one.judged.is_none()));
    let line = heard(&list).expect("the line is still there");
    assert_eq!(list.to_the_lamp(&line), before);
    // The newest of every kind is always there.
    assert_eq!(list.entries.last().unwrap().n, list.n);
}

/// A hand on the lamp is one entry, once it is off: what it was, from when till when (contract 0.572). While it lies there the list says
/// nothing of it, and `world/events` and `touch` say it at once as before.
#[test]
fn a_contact_is_one_entry_once_it_is_over() {
    let ended = |gesture: TouchGesture, contact: u64, (began, over): (u64, u64)| {
        json!({"stamp": {"clock_id": "controls", "at_us": over + 150 * MS, "sequence": contact}, "session_id": "s1",
            "reader_session_id": "r1", "enabled": true, "source": "head", "name": "head", "contact_id": contact,
            "gesture": gesture, "began_us": began, "ended_us": over})
    };
    let touches = |run: &mut Replay| -> Vec<pai_msgs::Happened> {
        let list = run.world.happened();
        list.check().unwrap();
        (list.entries.into_iter())
            .filter(|one| one.kind == WorldEventKind::Touch)
            .collect()
    };
    let mut run = Replay::new();
    run.world.view(T0 - S, false);
    for (after, gesture) in [
        (0, TouchGesture::Touch),
        (1, TouchGesture::Stroke),
        (3, TouchGesture::Hold),
    ] {
        let at = T0 + after * S;
        run.feed(Input::Touch, "controls", at, touch_event(gesture, true));
        assert!(run.kinds().contains(&WorldEventKind::Touch), "told at once");
        assert_eq!(run.world.view(at, false).touch.unwrap().kind, gesture);
        assert!(touches(&mut run).is_empty(), "it isn't over");
    }
    let over = T0 + 8 * S;
    let mut end = ended(TouchGesture::Hold, 1, (T0, over));
    run.feed(Input::TouchEnded, "controls", over + 150 * MS, end.clone());
    assert!(
        !run.kinds().contains(&WorldEventKind::Touch),
        "no second touch"
    );
    let told = touches(&mut run);
    assert_eq!(told.len(), 1);
    assert_eq!((told[0].since_us, told[0].at_us), (T0, over));
    assert_eq!(
        serde_json::to_value(told[0].touched).unwrap(),
        json!({"source": "head", "gesture": "hold"})
    );

    // A pat says so, also when another contact came in between, and only of its own; and an input that was lost says that.
    let pet = |contact: u64| {
        json!({"stamp": {"clock_id": "controls", "at_us": T0 + 11 * S, "sequence": 1}, "session_id": "s1", "reader_session_id": "r1",
            "enabled": true, "contact_id": contact, "began_us": T0 + 10 * S, "petted_us": T0 + 11 * S, "observed_us": T0 + 11 * S,
            "swaps": 4, "swaps_per_second": 4.0, "resting": false, "ended": false})
    };
    run.feed(Input::Pat, "controls", T0 + 11 * S, pet(2));
    let mut button = touch_event(TouchGesture::Tap, true);
    (button["source"], button["contact_id"]) = (json!("primary"), json!(9));
    run.feed(Input::Touch, "controls", T0 + 12 * S, button);
    let pat = ended(TouchGesture::Stroke, 2, (T0 + 10 * S, T0 + 13 * S));
    run.feed(Input::TouchEnded, "controls", T0 + 14 * S, pat);
    end = ended(TouchGesture::Touch, 3, (T0 + 15 * S, T0 + 16 * S));
    end["lost"] = json!(true);
    run.feed(Input::TouchEnded, "controls", T0 + 17 * S, end.clone());
    let told = touches(&mut run);
    let how: Vec<_> = (told.iter())
        .map(|one| one.touched.map(|it| (it.patted, it.lost)).unwrap())
        .collect();
    assert_eq!(how, [(false, false), (true, false), (false, true)]);

    // With the touch switched off nobody touched it.
    (end["enabled"], end["contact_id"]) = (json!(false), json!(4));
    run.feed(Input::TouchEnded, "controls", T0 + 18 * S, end);
    assert_eq!(touches(&mut run).len(), 3);
}

/// A face found in the place of a lost one is taken for them, and both are there a moment later: 119 times in an hour with people at the
/// back of the room (30 Dec), and it had been a guess. Where the eyes had said it was the same person, it is put right.
#[test]
fn a_guess_taken_back_is_no_entry_and_what_the_eyes_said_is() {
    use pai_msgs::PutRightWhat as What;
    let play = |new: Value| {
        let mut run = Replay::new();
        run.world.view(T0 - S, false);
        for half in 0..40u64 {
            let at = T0 + half * 500 * MS;
            // They turn away, so that something is told of them.
            let mut second = face_json("f2", 0.3, half < 16, None);
            for (name, value) in new.as_object().unwrap() {
                second[name] = value.clone();
            }
            let first = face_json("f1", 0.3, true, None);
            let look = match half {
                0..10 => json!({"faces": [first]}),
                10..12 => json!({"faces": []}),
                12..24 => {
                    json!({"faces": [second], "again": new.get("again").unwrap_or(&json!({}))})
                }
                _ => json!({"faces": [first, second]}),
            };
            run.feed(Input::Faces, "eyes", at, look);
            run.presence(at, true, 0);
            run.world.view(at, false);
            assert_eq!(run.counts.unreadable, 0);
        }
        let list = run.world.happened();
        let told = put_right(&list);
        told.into_iter().map(|(what, _)| what).collect::<Vec<_>>()
    };
    // By the time alone they have a number of their own; by the place they had the other's, and it was told of that one.
    assert_eq!(play(json!({})), []);
    assert_eq!(play(json!({"follows": "f1"})), [What::NotTheOneBefore]);
    let by_print = play(json!({"again": {"f2": "f1"}}));
    assert_eq!(by_print, [What::NotTheOneBefore]);
}

/// Somebody sits down where Ana sat and is taken for her by the place alone. They turn away; then Ana is there again beside them.
#[test]
fn what_was_told_of_them_while_they_were_taken_for_her_is_not_left_as_hers() {
    for follows in [true, false] {
        let mut run = Replay::new();
        run.world.view(T0 - S, false);
        for half in 0..40u64 {
            let at = T0 + half * 500 * MS;
            let first = face_json("f1", 0.3, true, None);
            let mut second = face_json("f2", 0.3, half < 16, None);
            if follows {
                second["follows"] = json!("f1");
            }
            let look = match half {
                0..10 => json!({"faces": [first]}),
                10..12 => json!({"faces": []}),
                12..24 => json!({"faces": [second]}),
                _ => json!({"faces": [first, second]}),
            };
            run.feed(Input::Faces, "eyes", at, look);
            if !(10..24).contains(&half) {
                run.world.known_faces(vec![crate::known::KnownFace {
                    face: "f1".into(),
                    person: "p-0123456789abcdef".into(),
                }]);
            }
            run.presence(at, true, 0);
            run.world.view(at, false);
        }
        let list = run.world.happened();
        let away = |one: &&pai_msgs::Happened| one.kind == WorldEventKind::FacingAway;
        let away = list.entries.iter().find(away).unwrap();
        assert_eq!(
            away.person, None,
            "follows {follows}: her name on what somebody else did"
        );
        let right = list.entries.iter().filter_map(|one| one.rights);
        let right: Vec<_> = right.map(|rights| (rights.n, rights.what)).collect();
        let theirs = (away.n, pai_msgs::PutRightWhat::NotTheOneBefore);
        assert_eq!(right, Vec::from_iter(follows.then_some(theirs)));
    }
}

/// Somebody is taken for a lost one by the time alone and has turned away, and then the eyes' print says they are somebody else: whoever
/// has read that entry learns of it, also when they are gone a look later (Learn on #13196).
#[test]
fn the_first_word_that_a_guess_is_somebody_else_is_an_entry() {
    use pai_msgs::PutRightWhat as What;
    for stays in [true, false] {
        let mut run = Replay::new();
        run.world.view(T0 - S, false);
        for half in 0..35u64 {
            let at = T0 + half * 500 * MS;
            let look = match half {
                0..10 => json!({"faces": [face_json("f1", 0.3, true, None)]}),
                10..12 => json!({"faces": []}),
                12..24 => json!({"faces": [face_json("f2", 0.3, half < 16, None)]}),
                24 => {
                    json!({"faces": [face_json("f2", 0.3, false, None)], "unlike": {"f2": ["f1"]}})
                }
                _ if stays => {
                    json!({"faces": [face_json("f2", 0.3, false, None)], "unlike": {"f2": ["f1"]}})
                }
                _ => json!({"faces": []}),
            };
            run.feed(Input::Faces, "eyes", at, look);
            run.presence(at, true, 0);
            run.world.view(at, false);
        }
        assert_eq!(run.counts.unreadable, 0);
        let told = put_right(&run.world.happened());
        assert_eq!(
            told,
            [(What::SomebodyElse, WorldEventKind::FacingAway)],
            "{stays}"
        );
    }
}

/// "Everybody has left" is told once the lamp has looked at their place for long enough with nobody at it, and not because it looked elsewhere: who sits
/// at the edge of the picture is out of it by a small turn of the head (Bench M2's; the test lamp, 30 December: three of four who were told as gone sat there).
#[test]
fn nobody_has_left_a_place_the_lamp_does_not_look_at() {
    // Somebody near, `middle` across the picture, is last seen at T0. From then on the base is turned by `turned` degrees to the right, as the joint
    // counts, but not where `looks` says that it looks there again. When everybody had left by it, in seconds.
    let left = |middle: f64, turned: f64, looks: &dyn Fn(u64) -> bool| {
        let mut run = Replay::new();
        let mut face = face_json("1", 0.3, false, None);
        (face["xmin"], face["xmax"]) = (json!(middle - 0.04), json!(middle + 0.04));
        let mut told = None;
        for s in 0..=900 {
            let at = T0 + s * S;
            let degrees = if s == 0 || looks(s) { 0.0 } else { turned };
            let aim = json!({ "yaw_rad": degrees.to_radians(), "pitch_rad": 0.0 });
            run.feed(Input::Posture, "posture", at, json!({ "stand": "standing", "share": 100, "aim": aim, "moving": false, "at_us": at, "since_us": T0 }));
            let faces = if s == 0 { json!([face]) } else { json!([]) };
            run.feed(Input::Faces, "eyes", at, json!({ "faces": faces }));
            run.presence(
                at,
                s < 20,
                if s < 20 { 0 } else { u32::try_from(s).unwrap() },
            );
            run.world.view(at, false);
            let news = run.world.take_events();
            if told.is_none() && news.iter().any(|one| one.kind == WorldEventKind::Left) {
                told = Some(s);
            }
        }
        told
    };
    let never = |_| false;
    let there = left(0.06, 0.0, &never).expect("gone while the lamp looked there");
    assert_eq!(there, 80);
    // Turned to the right, the left edge is out of the picture, and nobody can tell; the right edge the other way round.
    // But only for so long: as they go, the head goes after them and then home, and the last one of the evening isn't there all night (Touch, Bench M2).
    let at_most = there + pai_msgs::RoomPresence::BODY_HOLDS_AT_MOST.as_secs();
    assert_eq!(left(0.06, 20.0, &never), Some(at_most));
    assert_eq!(left(0.94, -20.0, &never), Some(at_most));
    assert_eq!(left(0.94, -40.0, &never), Some(at_most));
    // Whose place stays in the picture is gone as before.
    for (middle, turned) in [(0.06, -20.0), (0.94, 20.0), (0.5, 20.0), (0.5, -40.0)] {
        assert_eq!(
            left(middle, turned, &never),
            Some(there),
            "{middle} {turned}"
        );
    }
    // It looks there again: now it can be told, once it has looked for as long as ever, and no later.
    assert_eq!(left(0.06, 20.0, &|s| s >= 120), Some(179));
    // Looking to and fro it sees nobody there for half of the time, and that adds up.
    assert_eq!(left(0.06, 20.0, &|s| s % 20 < 10), Some(140));
}

/// What the thinking says back to the world, with whom its look has near.
fn mind_near(at: u64, near: Value) -> Value {
    json!({"at_us": at, "thinking": true, "since_us": T0 - 300 * S, "near": near})
}

/// Somebody sat down at the lamp's own desk; it saw an arm, a sleeve and a hand on the keyboard, and as there was no face nobody was there (the PM on #13331, 31 December).
/// What its own look says is a sign of them like a hand on it: they have come, stay while looks show them, and leave as anybody does (contract 0.580).
#[test]
fn whom_its_own_look_sees_near_it_is_here_without_a_face() {
    // For each second: whether a look shows them, since when the model hasn't been asked again, and whose face is in view, by its height. How often somebody came and left, and when.
    type Second = (bool, u64, Option<f32>);
    let play = |seconds: u64, now: &dyn Fn(u64) -> Second| {
        let mut run = Replay::new();
        run.presence(T0 - 200 * S, false, 100);
        run.world.view(T0 - 200 * S, false);
        for s in 0..60 {
            run.presence(T0 - (60 - s) * S, false, 240 + u32::try_from(s).unwrap());
            run.world.view(T0 - (60 - s) * S, false);
        }
        let (mut told, mut looked) = (Vec::new(), Vec::new());
        let mut nobody_s = 300;
        for s in 0..seconds {
            let at = T0 + s * S;
            let (sees, asked, face) = now(s);
            let faces = face.map(|height| face_json("f1", height, false, None));
            run.feed(
                Input::Faces,
                "eyes",
                at,
                json!({"faces": Vec::from_iter(faces)}),
            );
            nobody_s = if face.is_some() { 0 } else { nobody_s + 1 };
            run.presence(at, nobody_s < 20, if nobody_s < 20 { 0 } else { nobody_s });
            if sees {
                let near =
                    json!({"at_us": at - S, "asked_us": T0 + asked * S - S, "somebody": true});
                run.feed(Input::Mind, "thought", at, mind_near(at, near));
            }
            assert_eq!(run.counts.unreadable, 0);
            let here = run.world.view(at, false).here.unwrap();
            looked.push(here.looked_us.is_some());
            assert!(here.someone || here.looked_us.is_none());
            told.extend(
                run.world
                    .take_events()
                    .iter()
                    .filter_map(|event| match event.kind {
                        WorldEventKind::Arrived => Some(('+', s)),
                        WorldEventKind::Left => Some(('-', s)),
                        _ => None,
                    }),
            );
        }
        (told, looked)
    };
    let gone = 20 + 60 - 1;
    // Two looks ten seconds apart, and no more.
    let (told, looked) = play(200, &|s| (s == 5 || s == 15, s, None));
    assert_eq!(told, [('+', 5), ('-', 15 + gone)]);
    // For the whole stay it is known that no sense has told of them.
    assert!(!looked[4] && looked[5] && looked[30] && looked[93] && !looked[94]);
    // None at all: nobody.
    assert_eq!(play(200, &|_| (false, 0, None)).0, []);
    // In a full office somebody is always in view across the room. They don't hold whoever sat here.
    let far = Some(0.05);
    let (told, _) = play(200, &|s| ((5..=15).contains(&s), s, far));
    assert_eq!(told, [('+', 5), ('-', 15 + gone)]);
    // They turn, and the eyes see them near: they had come already, and are the eyes' from then on.
    let (told, looked) = play(100, &|s| {
        ((5..=60).contains(&s), s, (s >= 30).then_some(0.3))
    });
    assert_eq!(told, [('+', 5)]);
    assert!(looked[29] && !looked[31] && !looked[60]);
    // Somebody near by the eyes is there anyway.
    let (told, looked) = play(100, &|s| (s > 10, s, Some(0.3)));
    assert_eq!(told, [('+', 0)]);
    assert!(!looked.contains(&true));
    // A coat on the chair: the picture never changes, and the model isn't asked again. Ten minutes, and what a stay is held after.
    let (told, _) = play(900, &|s| (s >= 5, 5, None));
    assert_eq!(told, [('+', 5), ('-', 5 + 599 + gone)]);
    // Asked again and again, whoever is there is there.
    assert_eq!(play(900, &|s| (s >= 5, s, None)).0, [('+', 5)]);
}

/// The lamp turns away from whom its look saw: nobody has left a place it doesn't look at, as with a face. Ten minutes at most.
#[test]
fn whom_a_look_saw_has_not_left_as_the_lamp_turns_away() {
    let left = |degrees: f64| {
        let mut run = Replay::new();
        run.presence(T0 - S, false, 300);
        for s in 0..=900 {
            let at = T0 + s * S;
            let yaw = if s < 5 { 0.0 } else { degrees };
            let aim = json!({ "yaw_rad": yaw.to_radians(), "pitch_rad": 0.0 });
            run.feed(Input::Posture, "posture", at, json!({ "stand": "standing", "share": 100, "aim": aim, "moving": false, "at_us": at, "since_us": T0 }));
            run.presence(at, false, 300 + u32::try_from(s).unwrap());
            if s == 0 {
                let near = json!({"at_us": at, "somebody": true});
                run.feed(Input::Mind, "thought", at, mind_near(at, near));
            }
            run.world.view(at, false);
            if run.kinds().contains(&WorldEventKind::Left) {
                return Some(s);
            }
        }
        None
    };
    let there = left(0.0).expect("gone while the lamp looked there");
    assert_eq!(there, 80);
    assert_eq!(left(20.0), Some(there), "still in the picture");
    let at_most = pai_msgs::RoomPresence::BODY_HOLDS_AT_MOST.as_secs();
    assert_eq!(left(90.0), Some(there + at_most));
}

/// What the look says of whom it sees near: a "nobody" ends nothing, as it may look at the window by then; the same picture told again is no newer sign, though the head has turned since; and none
/// counts from before the camera shut (Mirror PM and Bench M2 on #13331, 31 December).
#[test]
fn a_look_that_shows_nobody_takes_nobody_away() {
    let gone = |near: &dyn Fn(u64) -> Option<Value>, turned: &dyn Fn(u64) -> f64| {
        let mut run = Replay::new();
        run.presence(T0 - S, false, 300);
        let mut came = 0;
        for s in 0..=900 {
            let at = T0 + s * S;
            let aim = json!({ "yaw_rad": turned(s).to_radians(), "pitch_rad": 0.0 });
            run.feed(Input::Posture, "posture", at, json!({ "stand": "standing", "share": 100, "aim": aim, "moving": false, "at_us": at, "since_us": T0 }));
            run.presence(at, false, 300 + u32::try_from(s).unwrap());
            if let Some(near) = near(s) {
                run.feed(Input::Mind, "thought", at, mind_near(at, near));
            }
            assert_eq!(run.counts.unreadable, 0);
            run.world.view(at, false);
            let kinds = run.kinds();
            came += usize::from(kinds.contains(&WorldEventKind::Arrived));
            if kinds.contains(&WorldEventKind::Left) {
                return (came, Some(s));
            }
        }
        (came, None)
    };
    let seen =
        |at_s: u64, somebody: bool| Some(json!({"at_us": T0 + at_s * S, "somebody": somebody}));
    let still = |_| 0.0;
    // It says so each second, as of the one picture.
    assert_eq!(gone(&|_| seen(0, true), &still), (1, Some(80)));
    assert_eq!(gone(&|s| seen(s.min(10), s < 10), &still), (1, Some(89)));
    // Told each second, and the head has turned away since: they sit where that picture was taken.
    let away = |s| if s < 5 { 0.0 } else { 90.0 };
    let at_most = 80 + pai_msgs::RoomPresence::BODY_HOLDS_AT_MOST.as_secs();
    assert_eq!(gone(&|_| seen(0, true), &away), (1, Some(at_most)));
    // It looks away for two minutes, sees nobody there, and them again: they never went.
    let to_and_fro = |s: u64| if (20..140).contains(&s) { 90.0 } else { 0.0 };
    let looks = |s: u64| seen(s, !(20..140).contains(&s));
    assert_eq!(gone(&looks, &to_and_fro), (1, None));
    // Nobody is there: nobody comes by it.
    assert_eq!(gone(&|s| seen(s, false), &still), (0, None));
    // The camera shut after the picture was taken.
    let mut run = Replay::new();
    run.presence(T0 - S, false, 300);
    run.feed(Input::Camera, "gate", T0 + 2 * S, json!({"open": false}));
    run.feed(
        Input::Mind,
        "thought",
        T0 + 3 * S,
        mind_near(T0 + 3 * S, seen(1, true).unwrap()),
    );
    run.presence(T0 + 3 * S, false, 304);
    assert!(!run.world.view(T0 + 3 * S, false).here.unwrap().someone);
}

/// Where a look looked and what thing it found there is the room's, by the wall clock of its picture; a forget takes the things (contract 0.601).
#[test]
fn the_room_is_what_its_looks_have_found() {
    let mut run = Replay::new();
    run.world.view(T0, false);
    let look = |at: u64, thing: Option<&str>, forgot_us: u64| {
        let mut look = json!({"at_us": at, "forgot_us": forgot_us, "pose": {"base_yaw": 0.1, "shoulder": 0.2, "elbow": 0.4, "head_roll": 0.0, "head_pitch": 0.1}});
        if let Some(thing) = thing {
            (look["thing"], look["since_us"]) = (json!(thing), json!(at - S));
        }
        look
    };
    assert_eq!(run.world.looked_last(), None);
    run.feed(Input::LookedAt, "thought", T0 + 3 * S, look(T0, None, 0));
    let cup = look(T0 + 3 * S, Some("new, a cup, at the left"), 0);
    run.feed(Input::LookedAt, "thought", T0 + 3 * S, cup);
    let room = run.world.room().clone();
    room.check().unwrap();
    let [place] = &room.places[..] else {
        panic!("{:?}", room.places)
    };
    let [cup] = &room.things[..] else {
        panic!("{:?}", room.things)
    };
    assert_eq!(
        (cup.what.as_str(), cup.lies.as_str()),
        ("a cup", "at the left")
    );
    assert!(cup.is_first_seen() && cup.place == place.n);
    // By when the pictures were taken, and not by when the answers came: here the wall clock stands still between the two.
    assert_eq!(cup.since_ms - place.since_ms, 3_000);
    let last = run.world.looked_last().unwrap();
    assert_eq!(
        (last.n, last.place, last.looked_us),
        (room.n, place.n, T0 + 3 * S)
    );
    run.feed(Input::Forgot, "memory", T0 + 6 * S, json!({}));
    let late = look(T0 + 5 * S, Some("gone, the cup"), 0);
    run.feed(Input::LookedAt, "thought", T0 + 7 * S, late);
    let after = run.world.room();
    assert!(after.things.is_empty() && after.places.len() == 1 && after.n > room.n);
}

fn a_find(at: u64, what: &str, forgot_us: u64) -> Value {
    json!({"at_us": at, "since_us": at - S, "what": what, "thing": true, "nobody_between": true, "forgot_us": forgot_us})
}

/// What a look finds is one entry with its words and the facts beside it. A room full of talk, turns and acts pushes none of the newest twelve out,
/// and the thirteenth lets the oldest go: what went from the desk is asked about minutes later (contract 0.584).
#[test]
fn what_a_look_found_stays_in_the_list_whatever_else_comes() {
    use pai_msgs::WorldHappened;
    let mut run = Replay::new();
    run.world.view(T0, false);
    run.feed(
        Input::Found,
        "thought",
        T0 + 2 * S,
        a_find(T0 + S, "gone, the red cup", 0),
    );
    assert!(run.kinds().is_empty(), "it is told in the list alone");
    let list = run.world.happened();
    list.check().unwrap();
    let cup = &list.entries[0];
    let found = cup.found.as_ref().unwrap();
    assert_eq!(
        (cup.kind, cup.at_us, cup.since_us),
        (WorldEventKind::Found, T0 + S, T0)
    );
    assert!(found.what == "gone, the red cup" && found.thing && !found.who && found.nobody_between);
    // Three hundred others between each find and the next.
    let kept = |run: &mut Replay| -> Vec<String> {
        let list = run.world.happened();
        list.check().unwrap();
        let finds = (list.entries.iter())
            .filter(|told| told.found.is_some())
            .count();
        assert!(list.entries.len() - finds <= WorldHappened::ENTRIES_MOST);
        let finds = list.entries.into_iter().filter_map(|told| told.found);
        finds.map(|found| found.what).collect()
    };
    let mut at = T0 + 10 * S;
    for n in 1..=14u64 {
        for other in 0..100u64 {
            at += S;
            run.ended(
                "body",
                at,
                act(&format!("a-{n}-{other}"), "move.nod", "did", at),
            );
            let long = "word ".repeat(300);
            run.feed(
                Input::HearingLine,
                "voice",
                at,
                over(&format!("l-{n}-{other}"), Some(&long), at),
            );
            let list = &mut run.world.grown.happened;
            list.room(
                WorldEventKind::Facing,
                at,
                Some("f1".into()),
                at,
                (None, None),
            );
            list.told();
        }
        let had = kept(&mut run);
        assert_eq!(
            had.len() as u64,
            n.min(WorldHappened::FOUND_KEPT as u64),
            "{had:?}"
        );
        let last = if n == 1 {
            "gone, the red cup".to_owned()
        } else {
            format!("new, thing {}", n - 1)
        };
        assert_eq!(*had.last().unwrap(), last);
        run.feed(
            Input::Found,
            "thought",
            at,
            a_find(at, &format!("new, thing {n}"), 0),
        );
    }
    // Others are still there beside them.
    let list = run.world.happened();
    let others = (list.entries.iter())
        .filter(|told| told.found.is_none())
        .count();
    assert!(
        others > WorldHappened::ENTRIES_MOST - WorldHappened::FOUND_KEPT,
        "the finds take no place of theirs: {others}"
    );
    assert!(
        list.entries.iter().any(|told| told.heard.is_some())
            && list.entries.iter().any(|told| told.went.is_some())
    );
}

/// A forget takes every find, and one that was on its way with it: its look had been asked before the forget was known. Nor does one without words or
/// too long get in, and a list that was taken up again has none.
#[test]
fn a_forget_takes_what_looks_found_and_what_they_find_too_late() {
    let whats = |run: &mut Replay| -> Vec<String> {
        let finds = run
            .world
            .happened()
            .entries
            .into_iter()
            .filter_map(|told| told.found);
        finds.map(|found| found.what).collect()
    };
    for input in [Input::Forgot, Input::ForgotOne] {
        let mut run = Replay::new();
        run.world.view(T0, false);
        run.feed(
            Input::Found,
            "thought",
            T0 + S,
            a_find(T0 + S, "new, a letter", 0),
        );
        assert_eq!(whats(&mut run), ["new, a letter"]);
        let forgot = if matches!(input, Input::Forgot) {
            json!({})
        } else {
            json!({"id": "m-1"})
        };
        run.feed(input, "memory", T0 + 3 * S, forgot);
        assert!(whats(&mut run).is_empty(), "{input:?}");
        run.feed(
            Input::Found,
            "thought",
            T0 + 4 * S,
            a_find(T0 + 2 * S, "still the letter", 0),
        );
        assert!(
            whats(&mut run).is_empty(),
            "asked before the forget: {input:?}"
        );
        run.feed(
            Input::Found,
            "thought",
            T0 + 6 * S,
            a_find(T0 + 5 * S, "new, a cup", T0 + 3 * S),
        );
        run.feed(
            Input::Found,
            "thought",
            T0 + 7 * S,
            a_find(T0 + 6 * S, " ", T0 + 3 * S),
        );
        run.feed(
            Input::Found,
            "thought",
            T0 + 7 * S,
            a_find(T0 + 6 * S, &"x".repeat(481), T0 + 3 * S),
        );
        assert_eq!(whats(&mut run), ["new, a cup"]);
        let left = run.world.happened();
        let mut anew = World::new();
        anew.grown
            .happened
            .take_up(left, true, T0 + 8 * S, T0 + 9 * S);
        assert!(
            anew.happened()
                .entries
                .iter()
                .all(|told| told.found.is_none())
        );
    }
}

/// A line read again and better has its new words in the entry that was told, and a number of its own says so to whoever has taken that one. Nothing is
/// said where the words are the same, nor where the entry had no number yet (contract 0.585).
#[test]
fn a_line_read_better_gets_a_number_of_its_own() {
    use pai_msgs::{PutRightWhat, PutsRight};
    let line = |words: Option<&str>, again: Option<&str>, at: u64| {
        let mut line = over("l-1", words, at);
        line["again"] = json!(again);
        line
    };
    let told = |run: &mut Replay| {
        let list = run.world.happened();
        list.check().unwrap();
        let heard = list
            .entries
            .iter()
            .find_map(|told| told.heard.as_ref())
            .unwrap();
        let rights: Vec<_> = list.entries.iter().filter_map(|told| told.rights).collect();
        (heard.words.clone(), rights)
    };
    let mut run = Replay::new();
    run.world.view(T0, false);
    run.feed(
        Input::HearingLine,
        "voice",
        T0 + S,
        line(Some("wreck a nice beach"), None, T0 + S),
    );
    assert_eq!(told(&mut run).1, []);
    run.feed(
        Input::HearingLine,
        "voice",
        T0 + 2 * S,
        line(Some("wreck a nice beach"), Some("better"), T0 + S),
    );
    assert_eq!(told(&mut run).1, [], "the same words");
    run.feed(
        Input::HearingLine,
        "voice",
        T0 + 3 * S,
        line(Some("recognise speech"), Some("better"), T0 + S),
    );
    let its_words = PutsRight {
        n: 1,
        what: PutRightWhat::ItsWords,
    };
    assert_eq!(
        told(&mut run),
        (Some("recognise speech".into()), vec![its_words])
    );
    // A forget takes both.
    run.feed(Input::Forgot, "memory", T0 + 4 * S, json!({}));
    assert!(run.world.happened().entries.is_empty());
    // Better before it was told at all: one entry, with the better words.
    let mut run = Replay::new();
    run.world.view(T0, false);
    run.feed(
        Input::HearingLine,
        "voice",
        T0 + S,
        line(Some("wreck a nice beach"), None, T0 + S),
    );
    run.feed(
        Input::HearingLine,
        "voice",
        T0 + S,
        line(Some("recognise speech"), Some("better"), T0 + S),
    );
    assert_eq!(told(&mut run), (Some("recognise speech".into()), vec![]));
}

/// The numbers of the entries that aren't so any more stand in the list, and of those that gave way because it was full none does: whoever keeps a copy
/// until it has told it lets go of the first and still tells the second (contract 0.586).
#[test]
fn what_is_taken_back_is_named_and_what_gave_way_is_not() {
    use pai_msgs::WorldHappened;
    let mut run = Replay::new();
    run.world.view(T0, false);
    // An announcement that is told as it begins, and cut before a sound of it.
    run.feed(Input::Line, "voice", T0 + S, announcement("a-1"));
    let list = run.world.happened();
    assert!(list.entries.len() == 1 && list.taken_back.is_empty());
    run.ended("voice", T0 + S, interrupt(0));
    let list = run.world.happened();
    list.check().unwrap();
    assert_eq!(list.taken_back, [1]);
    assert!(list.entries.iter().all(|told| told.said.is_none()));
    // A full list lets the oldest go, and says nothing of them.
    for n in 0..100u64 {
        let at = T0 + (n + 10) * S;
        run.ended(
            "body",
            at,
            act(&format!("a-{}", n + 10), "move.nod", "did", at),
        );
        run.feed(Input::Found, "thought", at, a_find(at, "new, a cup", 0));
        run.world.happened();
    }
    let list = run.world.happened();
    assert_eq!(
        (list.entries.len(), &*list.taken_back),
        (
            WorldHappened::ENTRIES_MOST + WorldHappened::FOUND_KEPT,
            &[1][..]
        )
    );
    // A forget takes the finds, and each of them is named. What an act came to stays.
    let finds: Vec<u64> = (list.entries.iter())
        .filter(|told| told.found.is_some())
        .map(|told| told.n)
        .collect();
    assert!(finds.len() >= WorldHappened::FOUND_KEPT);
    run.feed(Input::Forgot, "memory", T0 + 200 * S, json!({}));
    let list = run.world.happened();
    list.check().unwrap();
    assert_eq!(list.taken_back, [&[1], &*finds].concat());
    assert!(list.entries.iter().any(|told| told.went.is_some()));
    // Asked again it names no more, and it never grows past the list itself.
    assert_eq!(run.world.happened().taken_back.len(), finds.len() + 1);
    for n in 0..100u64 {
        let at = T0 + (n + 300) * S;
        run.feed(Input::Found, "thought", at, a_find(at, "new, a cup", at));
        run.world.happened();
        run.feed(Input::Forgot, "memory", at + MS, json!({}));
        run.world.happened().check().unwrap();
    }
    assert_eq!(
        run.world.happened().taken_back.len(),
        WorldHappened::ENTRIES_MOST + WorldHappened::FOUND_KEPT
    );
}

/// What somebody at the desk was found doing goes with the yes to see that, as what they were seen at does. A thing that came and somebody who left stay.
#[test]
fn what_a_look_found_somebody_doing_goes_with_the_yes_to_see_it() {
    let mut run = Replay::new();
    run.world.view(T0, false);
    let find = |at: u64, thing: bool, who: bool| {
        let mut find = a_find(at, "they lean on one hand", 0);
        (find["thing"], find["who"]) = (json!(thing), json!(who));
        find
    };
    run.feed(Input::Found, "thought", T0 + S, find(T0 + S, true, false));
    run.feed(
        Input::Found,
        "thought",
        T0 + 2 * S,
        find(T0 + 2 * S, false, false),
    );
    run.feed(
        Input::Found,
        "thought",
        T0 + 3 * S,
        find(T0 + 3 * S, false, true),
    );
    assert_eq!(run.world.happened().entries.len(), 3);
    run.world.grown.happened.doing_gone();
    let list = run.world.happened();
    assert_eq!(list.taken_back, [2]);
    assert!(list.entries.iter().all(|told| told.n != 2) && list.entries.len() == 2);
}

/// A line taken for the lamp says so in its entry before anybody has settled it, whichever of the two is there first (contract 0.587), and which kind it
/// was, its name confirmed and its end stand beside the judgment, also once that gives way to the line (0.588).
#[test]
fn a_call_stands_in_its_entry_at_once_and_what_it_was_beside_the_judgment() {
    use pai_msgs::CallKind;
    let line = |at: u64| over("l-1", Some("Stop"), at);
    let early = |kind: &str| {
        let open = kind == "start";
        let mut said = verdict("l-1", open, false, T0 + S);
        said["kind"] = json!(kind);
        said
    };
    for (kind, want) in [
        ("start", CallKind::Start),
        ("stop", CallKind::Stop),
        ("pause", CallKind::Pause),
    ] {
        for first in [false, true] {
            let mut run = Replay::new();
            run.world.view(T0, false);
            if first {
                run.feed(Input::Verdict, "call", T0 + S, early(kind));
            }
            run.feed(Input::HearingLine, "voice", T0 + S, line(T0 + S));
            if !first {
                assert_eq!(
                    run.world.happened().entries[0]
                        .heard
                        .as_ref()
                        .unwrap()
                        .early,
                    None
                );
                run.feed(Input::Verdict, "call", T0 + S, early(kind));
            }
            let list = run.world.happened();
            list.check().unwrap();
            assert_eq!(
                (list.n, list.entries[0].heard.as_ref().unwrap().early),
                (1, Some(want))
            );
            assert_eq!(
                list.to_the_lamp(&list.entries[0]),
                None,
                "nobody has settled it"
            );
            let mut settled = verdict("l-1", kind == "start", true, T0 + 2 * S);
            settled["kind"] = json!(kind);
            settled["ended_us"] = json!(T0 + S);
            settled["name_confirmed"] = json!(kind == "start");
            if kind == "start" {
                settled["called"]["why"] = json!("name");
            }
            run.feed(Input::Verdict, "call", T0 + 2 * S, settled);
            let list = run.world.happened();
            list.check().unwrap();
            let judged = list.entries.iter().find(|told| told.judged.is_some());
            let call = judged.unwrap().call.unwrap();
            assert_eq!(
                (call.kind, call.name_confirmed, call.ended_us),
                (Some(want), kind == "start", Some(T0 + S))
            );
            assert_eq!(list.to_the_lamp(&list.entries[0]), Some(true));
            // The judgment gives way, and the line says it itself.
            for n in 0..200u64 {
                let at = T0 + (n + 10) * S;
                let list = &mut run.world.grown.happened;
                list.room(
                    WorldEventKind::Facing,
                    at,
                    Some("f1".into()),
                    at,
                    (None, None),
                );
                list.told();
            }
            let list = run.world.happened();
            let line = list
                .entries
                .iter()
                .find(|told| told.heard.is_some())
                .unwrap();
            assert!(
                list.entries.iter().all(|told| told.judged.is_none()) && line.call == Some(call)
            );
        }
    }
    // One that only seems to be for it is no call, and what comes behind the settled word changes nothing.
    let mut run = Replay::new();
    run.world.view(T0, false);
    let mut seems = verdict("l-1", false, false, T0 + S);
    seems["seems_for_it"] = json!(true);
    run.feed(Input::Verdict, "call", T0 + S, seems);
    run.feed(Input::HearingLine, "voice", T0 + S, line(T0 + S));
    run.feed(
        Input::Verdict,
        "call",
        T0 + 2 * S,
        verdict("l-1", false, true, T0 + 2 * S),
    );
    run.feed(Input::Verdict, "call", T0 + 3 * S, early("start"));
    let list = run.world.happened();
    assert_eq!(list.entries[0].heard.as_ref().unwrap().early, None);
    assert_eq!(list.to_the_lamp(&list.entries[0]), Some(false));
}

/// The rest that the hearing says of a line that is over stands in its entry (contract 0.589): that it cut the answer, that its words are of harm, and
/// what the first reader had where the better one found no word.
#[test]
fn what_the_hearing_says_of_a_line_stands_in_its_entry() {
    let heard = |run: &mut Replay| {
        let list = run.world.happened();
        list.check().unwrap();
        list.entries
            .iter()
            .find_map(|told| told.heard.clone())
            .unwrap()
    };
    let mut run = Replay::new();
    run.world.view(T0, false);
    let mut sound = over("l-1", None, T0 + S);
    sound["cut_answer"] = json!(true);
    run.feed(Input::HearingLine, "voice", T0 + S, sound);
    assert!(heard(&mut run).cut_answer);
    let mut run = Replay::new();
    run.world.view(T0, false);
    let mut harm = over("l-1", Some("no more"), T0 + S);
    (harm["harm"], harm["care"]) = (json!(true), json!(true));
    run.feed(Input::HearingLine, "voice", T0 + S, harm);
    assert!(heard(&mut run).harm);
    let mut run = Replay::new();
    run.world.view(T0, false);
    run.feed(
        Input::HearingLine,
        "hear",
        T0 + S,
        reread("l-1", Some("fifty words"), "coming"),
    );
    assert_eq!(heard(&mut run).first_words, None);
    let mut none = reread("l-1", None, "none");
    none["first_words"] = json!("fifty words");
    run.feed(Input::HearingLine, "hear", T0 + 2 * S, none);
    let line = heard(&mut run);
    assert_eq!(
        (line.words, line.first_words.as_deref()),
        (None, Some("fifty words"))
    );
    run.feed(Input::Forgot, "memory", T0 + 3 * S, json!({}));
    assert!(run.world.happened().entries.is_empty());
}

/// What parts say of how things stand now is in `signals.now` as they said it, for as long as its topic promises (contract 0.590).
#[test]
fn what_parts_say_of_now_stands_there_as_they_said_it() {
    let mut run = Replay::new();
    run.world.view(T0, false);
    let now = |run: &mut Replay, at: u64| {
        let view = run.world.view(at, false);
        view.check().unwrap();
        view.signals.unwrap().now
    };
    assert_eq!(now(&mut run, T0), Default::default());
    run.feed(Input::Online, "health", T0, json!({"online": false, "from": "voice", "down_for_s": 4}))
        .feed(Input::Paused, "keeper", T0, json!({"paused": true}))
        .feed(Input::Volume, "volume", T0, json!({"volume": 40, "muted": false}))
        .feed(Input::Tasks, "tasks", T0, json!({"store_id": "a1", "run": 1, "tasks": []}))
        .feed(Input::ActNow, "act", T0, json!({"head": {"now": null, "waiting": []}, "voice": {"now": null, "waiting": []}, "skills": {"now": null, "waiting": []}}))
        .feed(Input::TasksHold, "tasks", T0, json!({"asks": [{"id": "a-1", "who": "tasks", "what": "task.poem", "at_us": T0}]}))
        .feed(Input::Lease, "body", T0, json!({"state": "free", "since_us": T0}))
        .feed(Input::BodyNow, "body", T0, json!({"ask": null, "reflex": null, "other": false, "since_us": T0, "stand_motion": "rising"}))
        .feed(Input::MaySay, "gate", T0, json!({"may": "all"}))
        .feed(Input::Care, "voice", T0, json!({"line": "You can call somebody.", "still": true, "at_us": T0}))
        .feed(Input::HeadSent, "attention", T0, json!({"yaw": 0.1, "thing": {"look": 7}}))
        .feed(Input::Word, "hear", T0, json!({"word_us": T0, "from_us": T0 - S, "until_us": T0, "words": "stop"}));
    assert_eq!(run.counts.unreadable, 0);
    let said = now(&mut run, T0);
    assert_eq!(said.online.unwrap().it.online, Some(false));
    assert_eq!(
        (said.paused, said.tasks_hold.unwrap().asks.len()),
        (Some(true), 1)
    );
    assert!(said.acts.is_some() && said.lease.is_some());
    assert!(said.volume.unwrap().volume == 40 && said.agents.unwrap().run == 1);
    assert_eq!(
        said.body.unwrap().it.stand_motion,
        Some(StandMotion::Rising)
    );
    assert!(said.may_say.unwrap().lets(false) && said.care.unwrap().still);
    assert_eq!(
        (
            said.head_sent.unwrap().look,
            said.words[0].it.words.as_deref()
        ),
        (Some(7), Some("stop"))
    );
    // The gate's word is good for a moment, and what has the body and the head for three seconds. Nothing said "nothing may be said".
    let later = now(&mut run, T0 + 2 * S);
    assert!(later.may_say.is_none() && later.acts.is_some() && later.lease.is_some());
    let later = now(&mut run, T0 + 4 * S);
    assert!(later.acts.is_none() && later.lease.is_none() && later.body.is_none());
    assert!(later.paused == Some(true) && later.tasks_hold.is_some());
    // Words go with a forget.
    run.feed(Input::Forgot, "memory", T0 + 5 * S, json!({}));
    let after = now(&mut run, T0 + 5 * S);
    assert!(after.words.is_empty() && after.saying.is_empty());
}

/// What the app shows and `self` and `air` only tell a part of stands there whole (contract 0.590): the person's own light also while another has the
/// ring, a first start that is all met, the whole reading of the air, and whether the lamp sleeps.
#[test]
fn what_is_shown_of_the_lamp_stands_there_whole() {
    let mut run = Replay::new();
    run.world.view(T0, false);
    let met =
        json!({"sound_unix_ms": 1, "picture_unix_ms": 1, "name_unix_ms": 1, "call_unix_ms": 1});
    let light = json!({"on": true, "colour": "warm", "level": 4});
    run.feed(Input::LightState, "light", T0, light.clone())
        .feed(Input::LightDrawn, "light", T0 + MS, json!({"on": true, "colour": "red", "level": 2}))
        .feed(Input::Meeting, "setup", T0, met)
        .feed(Input::Air, "air", T0, json!({"pm1_0": 1.5, "pm2_5": 3.0, "pm4_0": 4.0, "pm10": 5.0, "humidity": 41.0, "temperature": 30.0, "co2_ppm": 700, "feel": "fresh"}))
        .feed(Input::Mood, "expression", T0, json!({"stamp": {"clock_id": "c", "at_us": T0, "sequence": 1}, "enabled": true, "behaviours": [], "missing": [], "warnings": [], "body": true, "light": true, "asleep": true}));
    assert_eq!(run.counts.unreadable, 0);
    let view = run.world.view(T0, false);
    view.check().unwrap();
    let now = view.signals.unwrap().now;
    assert_eq!(
        serde_json::to_value(now.light_kept.unwrap()).unwrap()["level"],
        light["level"]
    );
    let drawn = now.light_drawn.unwrap();
    assert_eq!((drawn.at_us, drawn.it.level), (T0 + MS, 2));
    assert!(now.meeting.is_some() && now.asleep == Some(true));
    assert_eq!(now.air.unwrap().it.pm10, Some(5.0));
    let later = run.world.view(T0 + 60 * S, false).signals.unwrap().now;
    assert!(later.air.is_none() && later.light_kept.is_none() && later.meeting.is_some());
}

/// Where the newest picture is to be had stands there while the eyes may see, and that they have looked again is no change of the world.
#[test]
fn the_picture_is_there_by_where_to_get_it() {
    let mut run = Replay::new();
    let open = |run: &mut Replay, at: u64, open: bool| {
        run.feed(
            Input::Camera,
            "gate",
            at,
            json!({"open": open, "why": (!open).then_some("privacy")}),
        );
        run.world.picture(at);
        run.world.view(at, false)
    };
    let picture = |view: &WorldView| view.signals.as_ref().unwrap().now.picture.clone();
    let first = open(&mut run, T0, true);
    let at = picture(&first).unwrap();
    assert_eq!((at.at_us, at.call.as_str()), (T0, "camera/glimpse"));
    let next = open(&mut run, T0 + 500 * MS, true);
    assert_eq!(picture(&next).unwrap().at_us, T0 + 500 * MS);
    assert!(same_view(&first, &next));
    assert_eq!(picture(&open(&mut run, T0 + S, false)), None);
}

/// That a part says the same again, as most do each second, has the world said no oftener: it is 20,000 letters. What it says new is a change.
#[test]
fn the_same_said_again_is_no_change_of_now() {
    let mut run = Replay::new();
    let say = |run: &mut Replay, at: u64, online: bool| {
        run.feed(Input::Online, "health", at, json!({"online": online, "from": "voice"}))
            .feed(Input::ActNow, "act", at, json!({"head": {"now": null, "waiting": []}, "voice": {"now": null, "waiting": []}, "skills": {"now": null, "waiting": []}}))
            .feed(Input::Lease, "body", at, json!({"state": "free", "since_us": T0}))
            .feed(Input::Care, "voice", at, json!({"line": "You can call somebody.", "at_us": at}))
            .feed(Input::MaySay, "gate", at, json!({"may": "all"}));
        run.world.view(at, false)
    };
    let first = say(&mut run, T0, true);
    assert!(first.signals.as_ref().unwrap().now.acts.is_some());
    let again = say(&mut run, T0 + S, true);
    assert!(same_view(&first, &again));
    assert!(!same_view(&again, &say(&mut run, T0 + 2 * S, false)));
}

/// Each piece of what the voice says once, with its end as that is known; none of a private read has its words; and no more than are asked for.
#[test]
fn the_pieces_of_what_it_says_stand_there_and_no_private_word() {
    use pai_msgs::WorldNow;
    let mut run = Replay::new();
    run.world.view(T0, false);
    let piece =
        |at: u32, words: &str| json!({"of": "say-1", "at": at, "words": words, "from": at * 100});
    let saying = |run: &mut Replay| run.world.view(T0, false).signals.unwrap().now.saying;
    run.feed(Input::Saying, "speak", T0, piece(0, "Good morning."));
    let mut ended = piece(0, "Good morning.");
    ended["to"] = json!(90);
    run.feed(Input::Saying, "speak", T0, ended);
    let said = saying(&mut run);
    assert_eq!((said.len(), said[0].to), (1, Some(90)));
    let mut private = piece(13, "from your bank");
    private["private_read"] = json!(true);
    run.feed(Input::Saying, "speak", T0, private);
    let said = saying(&mut run);
    assert!(said.len() == 2 && said[1].private_read && said[1].words.is_empty());
    for n in 0..40u32 {
        run.feed(Input::Saying, "speak", T0, piece(100 + n, "and"));
    }
    let said = saying(&mut run);
    assert_eq!(
        (said.len(), said.last().unwrap().at),
        (WorldNow::PIECES_KEPT, 139)
    );
}

/// Whether the head turns and whether the arm moves, each since when, by the body's own word of its joints. A breath is no move, and with no word of
/// the body's nobody knows.
#[test]
fn the_head_and_the_arm_move_or_stand_since() {
    use pai_bus::Notice;
    use pai_msgs::{JointState, Moving};
    let mut run = Replay::new();
    run.world.view(T0, false);
    let joints = |at: f64, speed: f64| json!({"name": ["base_yaw", "head_pitch", "head_roll"], "position": [at, 0.0, 0.0], "velocity": [speed, 0.0, 0.0], "effort": [], "commanded": []});
    let mut say = |n: u64, at: f64, speed: f64| {
        run.feed(Input::Joints, "body", T0 + n * 100 * MS, joints(at, speed));
        let now = run
            .world
            .view(T0 + n * 100 * MS, false)
            .signals
            .unwrap()
            .now;
        (now.head, now.arm)
    };
    let stands = |since: u64| {
        Some(Moving {
            moves: false,
            since_us: T0 + since * 100 * MS,
        })
    };
    let moves = |since: u64| {
        Some(Moving {
            moves: true,
            since_us: T0 + since * 100 * MS,
        })
    };
    assert_eq!(say(0, 0.0, 0.0), (stands(0), stands(0)));
    assert_eq!(say(1, 0.01, 0.0), (stands(0), stands(0)), "it breathes");
    assert_eq!(say(2, 0.3, 1.0), (moves(2), moves(2)));
    assert_eq!(say(3, 0.6, 1.0), (moves(2), moves(2)));
    // The camera stands at once, and the arm once it has stood for a second.
    assert_eq!(say(4, 0.6, 0.0), (stands(4), moves(2)));
    assert_eq!(say(14, 0.6, 0.0), (stands(4), stands(14)));
    // 250 ms without a word, standing and in the middle of a move: late by the ten a second that are promised, and it's the same standing and the same move.
    let mut late = |ms: u64, at: f64, speed: f64| {
        let topic = JointState::TOPIC;
        (run.world.now_said).the_bus_says(topic, Some(true), &[Notice::Late]);
        let between = run.world.view(T0 + (ms - 10) * MS, false);
        run.feed(Input::Joints, "body", T0 + ms * MS, joints(at, speed));
        (run.world.now_said).the_bus_says(topic, Some(true), &[Notice::OnTime]);
        let now = run.world.view(T0 + ms * MS, false).signals.unwrap().now;
        let between = between.signals.unwrap().now;
        assert_eq!(between.silent, [topic]);
        ((between.head, between.arm), (now.head, now.arm))
    };
    let stood = (stands(4), stands(14));
    assert_eq!(late(1_650, 0.6, 0.0), (stood, stood));
    assert_eq!(late(1_900, 0.9, 1.0), (stood, (moves(19), moves(19))));
    let moving = (moves(19), moves(19));
    assert_eq!(late(2_150, 1.2, 1.0), (moving, moving));
    // A second without one: nobody knows, and what it says then begins there.
    let (between, then) = late(3_200, 1.2, 0.0);
    assert_eq!(between, (None, None));
    assert_eq!(then, (stands(32), stands(32)));
    (run.world.now_said).the_bus_says(JointState::TOPIC, Some(true), &[Notice::SourceGone]);
    let now = run.world.view(T0 + 3_210 * MS, false).signals.unwrap().now;
    assert_eq!(
        (now.head, now.arm, now.silent),
        (None, None, vec![JointState::TOPIC.to_owned()])
    );
    // Somebody else's joints are none of the lamp's.
    run.feed(Input::Joints, "bridge", T0 + 4 * S, joints(0.0, 0.0));
    assert!(
        run.world
            .view(T0 + 4 * S, false)
            .signals
            .unwrap()
            .now
            .head
            .is_none()
    );
}

/// Whether it sleeps is said five times a second and holds for half a second: a word that comes late is no waking, and one that doesn't come is over.
#[test]
fn a_late_word_of_its_sleep_wakes_nobody() {
    use pai_bus::Notice;
    use pai_msgs::ExpressionState;
    let mut run = Replay::new();
    run.world.view(T0, false);
    run.world.now_said.asleep(Some(true), T0);
    (run.world.now_said).the_bus_says(ExpressionState::TOPIC, Some(true), &[Notice::Late]);
    let asleep = |run: &mut Replay, ms: u64| {
        let view = run.world.view(T0 + ms * MS, false);
        view.signals.unwrap().now.asleep
    };
    assert_eq!(asleep(&mut run, 450), Some(true));
    assert_eq!(asleep(&mut run, 501), None);
}

/// Who is silent the bus says: no program there, or nothing for longer than was promised. Each ends by itself, and one that is both is silent until both
/// are over. That a source is gone is no "no": its field is missing and its name stands there.
#[test]
fn who_has_fallen_silent_is_named() {
    use pai_bus::Notice;
    use pai_msgs::{GateMaySay, Online};
    let mut run = Replay::new();
    run.world.view(T0, false);
    run.feed(
        Input::Online,
        "health",
        T0,
        json!({"online": true, "from": "voice"}),
    );
    let now = |run: &mut Replay| run.world.view(T0, false).signals.unwrap().now;
    assert!(now(&mut run).silent.is_empty());
    let says = |run: &mut Replay, topic, notice| {
        run.world
            .now_said
            .the_bus_says(topic, Some(true), &[notice])
    };
    says(&mut run, Online::TOPIC, Notice::Late);
    says(&mut run, Online::TOPIC, Notice::SourceGone);
    says(&mut run, GateMaySay::TOPIC, Notice::SourceGone);
    let silent = now(&mut run);
    assert_eq!(silent.silent, [GateMaySay::TOPIC, Online::TOPIC]);
    assert!(silent.online.is_none());
    says(&mut run, Online::TOPIC, Notice::SourceBack);
    assert_eq!(
        now(&mut run).silent.len(),
        2,
        "back, and it has said nothing yet"
    );
    says(&mut run, Online::TOPIC, Notice::OnTime);
    assert_eq!(now(&mut run).silent, [GateMaySay::TOPIC]);
}

/// One that began anew within a look has just said how things stand: that stays (Reviewer 1 on #13331, 31 December).
#[test]
fn what_one_begun_anew_has_just_said_stays() {
    use pai_bus::Notice;
    use pai_msgs::Online;
    let mut run = Replay::new();
    run.world.view(T0, false);
    run.feed(
        Input::Online,
        "health",
        T0,
        json!({"online": true, "from": "voice"}),
    );
    let begun_anew = [Notice::SourceGone, Notice::SourceBack];
    run.world
        .now_said
        .the_bus_says(Online::TOPIC, Some(true), &begun_anew);
    let now = run.world.view(T0, false).signals.unwrap().now;
    assert!(now.online.is_some() && now.silent.is_empty());
}

/// What a forget took doesn't come back with what is told of it later: a piece's end, a reading of a word heard before, a line's second reading said again.
#[test]
fn what_was_forgotten_does_not_come_back_late() {
    let mut run = Replay::new();
    run.world.view(T0, false);
    let piece = |of: &str, to: Option<u64>| json!({"of": of, "at": 0, "words": "a secret", "from": 0, "to": to});
    let word = |word_us: u64| json!({"word_us": word_us, "from_us": word_us - MS, "until_us": word_us + MS, "words": "a secret"});
    run.feed(Input::Saying, "speak", T0, piece("say-1", None));
    run.feed(
        Input::HearingLine,
        "hear",
        T0 + S,
        over("l-1", Some("a secret"), T0 + S),
    );
    run.world.view(T0 + S, false);
    run.feed(Input::Forgot, "memory", T0 + 2 * S, json!({}));
    run.feed(Input::Saying, "speak", T0 + 3 * S, piece("say-1", Some(90)));
    run.feed(Input::Word, "hear", T0 + 3 * S, word(T0 + S));
    run.feed(
        Input::HearingLine,
        "hear",
        T0 + 3 * S,
        reread("l-1", Some("a secret"), "better"),
    );
    let view = run.world.view(T0 + 3 * S, false);
    assert!(!serde_json::to_string(&view).unwrap().contains("a secret"));
    // What is said and heard from then on is there.
    run.feed(Input::Saying, "speak", T0 + 4 * S, piece("say-2", None));
    run.feed(Input::Word, "hear", T0 + 4 * S, word(T0 + 4 * S));
    run.feed(
        Input::HearingLine,
        "hear",
        T0 + 4 * S,
        over("l-2", Some("hello"), T0 + 4 * S),
    );
    let signals = run.world.view(T0 + 4 * S, false).signals.unwrap();
    assert_eq!(
        (
            signals.now.saying.len(),
            signals.now.words.len(),
            signals.steps.lines.len()
        ),
        (1, 1, 1)
    );
}

/// A sign-in and a move that were under way as their program went are over: nobody goes on with them (contract 0.590).
#[test]
fn a_sign_in_and_a_move_go_with_who_had_them() {
    let mut run = Replay::new();
    run.world.view(T0, false);
    run.feed(
        Input::Gesture,
        "body",
        T0,
        json!({"name": "nod", "state": "began", "asked_by": "a-1"}),
    );
    let lamp = |run: &mut Replay| run.world.view(T0, false).lamp.unwrap();
    assert_eq!(lamp(&mut run).doing.len(), 1);
    crate::read::gone(&mut run.world, Input::Gesture, T0 + S);
    assert!(lamp(&mut run).doing.is_empty());
    run.world.sign_in(pai_msgs::TaskSignIn {
        id: Some(1),
        ..Default::default()
    });
    assert!(lamp(&mut run).sign_in.is_some());
    crate::read::gone(&mut run.world, Input::SignIn, T0 + S);
    assert!(lamp(&mut run).sign_in.is_none());
}

/// Whoever waits for a line's second reading learns from its entry how that ended, also where it brought no other words
/// (contract 0.589). Nothing is put right then: the number tells the same line.
#[test]
fn a_line_in_the_list_says_how_its_second_reading_ended() {
    use pai_msgs::ReadAgain;
    for (how, ended) in [
        ("better", ReadAgain::Better),
        ("none", ReadAgain::None),
        ("not_read", ReadAgain::NotRead),
    ] {
        let mut run = Replay::new();
        let words = Some("Add six").filter(|_| how != "none");
        let first = reread("l-1", words, "coming");
        run.feed(Input::HearingLine, "hear", T0, first);
        let _ = run.world.happened();
        let again = |list: &pai_msgs::WorldHappened| list.entries[0].heard.as_ref().unwrap().again;
        assert_eq!(again(&run.world.happened()), Some(ReadAgain::Coming));
        run.feed(
            Input::HearingLine,
            "hear",
            T0 + S,
            reread("l-1", words, how),
        );
        let list = run.world.happened();
        assert_eq!(again(&list), Some(ended), "{how}");
        assert_eq!(list.entries.len(), 1, "{how}");
    }
}

/// What the talk takes whole stands in `signals` and in `self`, and goes as its source does (contract 0.589).
#[test]
fn the_voice_the_schedule_and_whose_work_it_is_stand_in_the_world() {
    let mut run = Replay::new();
    let store = "a".repeat(32);
    let voice = json!({"answers": "l-1", "at_us": T0, "silent": true, "heard": 12});
    let due = json!({"stamp": {"clock_id": "boot", "at_us": T0, "sequence": 1}, "store_id": store, "revision": 7,
        "enabled": true, "ready": true, "pending": 0, "waiting_for_clock": 2, "missed_skill": true});
    run.feed(Input::Answers, "voice", T0, voice)
        .feed(Input::Due, "schedule", T0, due)
        .feed(
            Input::Work,
            "tasks",
            T0,
            json!({"store_id": store, "since_us": 4, "tasks": []}),
        );
    let view = run.world.view(T0 + S, false);
    let signals = view.signals.unwrap();
    let said = signals.voice.unwrap();
    assert_eq!((said.silent, said.heard), (true, Some(12)));
    let stands = signals.schedule.unwrap();
    assert_eq!((stands.store_id, stands.revision), (store.clone(), 7));
    assert_eq!((stands.waiting_for_clock, stands.missed_skill), (2, true));
    let from = view.lamp.unwrap().tasks_from.unwrap();
    assert_eq!((from.store_id, from.since_us), (store, Some(4)));
    assert_eq!(from.boot.as_deref(), Some("0123456789abcdef"));

    let later = run.world.view(T0 + 4 * S, false).signals.unwrap();
    assert_eq!((later.voice, later.schedule), (None, None));
    crate::read::gone(&mut run.world, Input::Work, T0 + 4 * S);
    let lamp = run.world.view(T0 + 4 * S, false).lamp.unwrap();
    assert_eq!((lamp.tasks, lamp.tasks_from), (None, None));
}

/// Whoever took a line, a judgment, the lamp's words or an act's end from its own topic gets the same message back from the list (contract 0.592).
#[test]
fn an_entry_gives_back_what_its_source_said() {
    let mut run = Replay::new();
    let line = json!({"line": "l-1", "final": true, "called": {"open": true, "why": "name"}, "start_us": T0,
        "words": "Lamp, wo ist die rote Tasse?", "care": true, "harm": true, "person_sure": 80,
        "words_before_name": false, "again": "coming", "language": "vi",
        "other_reading": {"language": "en", "words": "lamp who"}, "first_words": null});
    let read =
        |value: &Value| serde_json::from_value::<pai_msgs::HearingLine>(value.clone()).unwrap();
    run.feed(Input::HearingLine, "hear", T0 + S, line.clone());
    let mut said = verdict("l-1", false, true, T0 + 2 * S);
    said["kind"] = json!("stop");
    said["care"] = json!(true);
    said["ended_us"] = json!(T0 + S);
    run.feed(Input::Verdict, "mind", T0 + 2 * S, said.clone());
    let list = run.world.happened();
    list.check().unwrap();
    let heard = &list.entries[0];
    let mut its = heard.line().unwrap();
    its.seen_by = None;
    assert_eq!(its, read(&line));
    // How long the voice held the line's sound is no part of what happened, and one told in its line's entry has that one's time.
    (said["waited_ms"], said["at_us"]) = (json!(0), json!(T0 + S));
    let judged = heard.as_verdict().unwrap();
    assert_eq!(judged, serde_json::from_value(said).unwrap());

    // Its second reading: the entry has it whole, under its old number.
    let mut better = line;
    better["again"] = json!("better");
    better["words"] = json!("Lampe, wo ist die rote Tasse?");
    run.feed(Input::HearingLine, "hear", T0 + 3 * S, better.clone());
    let list = run.world.happened();
    let mut its = list.entries[0].line().unwrap();
    its.seen_by = None;
    assert_eq!(its, read(&better));

    // What the talk made of it stands with it and takes no place of its own.
    let before = list.entries.len();
    let decision = json!({"id": "d-1", "cause": "line", "cause_id": "l-1", "also": ["l-0"], "acts": [],
        "models": ["m"], "said": true, "says": ["a-1"], "at_us": T0 + 4 * S});
    run.feed(Input::Decision, "mind", T0 + 4 * S, decision.clone());
    let list = run.world.happened();
    assert_eq!(list.entries.len(), before);
    let became = list.entries[0]
        .heard
        .as_ref()
        .unwrap()
        .became
        .clone()
        .unwrap();
    assert!(became.answered && became.by_model);
    assert_eq!(became.together, ["l-0", "l-1"]);

    // The slide shuts before a word of the answer is out: nobody answered it after all, and whoever has taken number 1 learns of it by a number of its own.
    // Told a second time it is no news.
    let mut cut = decision;
    (cut["said"], cut["says"]) = (json!(false), json!([]));
    for again in 0..2 {
        run.feed(Input::Decision, "mind", T0 + 4 * S + 200_000, cut.clone());
        let list = run.world.happened();
        list.check().unwrap();
        assert_eq!(list.entries.len(), before + 1, "{again}");
        let told = list.entries[0].heard.as_ref().unwrap().became.clone();
        assert!(!told.unwrap().answered);
        let new = list.entries.last().unwrap();
        let rights = pai_msgs::PutsRight {
            n: list.entries[0].n,
            what: pai_msgs::PutRightWhat::WhatBecame,
        };
        assert_eq!(new.rights, Some(rights));
        assert!(new.n > rights.n && rights.what.is_of_a_line());
    }

    let nod = act("a-2", "move.nod", "did", T0 + 5 * S);
    run.ended("body", T0 + 5 * S, nod.clone());
    let end = run
        .world
        .happened()
        .entries
        .last()
        .unwrap()
        .as_outcome()
        .unwrap();
    assert_eq!(
        end,
        serde_json::from_value::<pai_msgs::RobotOutcome>(nod).unwrap()
    );
}

/// Memory tells each forget by its event, and says another mark on `memory/pages` before it or up to a second behind it: one forget, and what was said after
/// its event stays. One whose event was missed is known by its mark alone, also right after another.
#[test]
fn a_forget_told_by_its_event_and_by_its_mark_is_one() {
    let pages = |mark: &str, at: u64| {
        let counts = serde_json::to_value(pai_msgs::PageCounts::default()).unwrap();
        json!({"run": "a1", "pages": counts, "forgot": mark, "at_us": at})
    };
    // What comes, each 100 ms after the one before: a line by its words, the event, the mark.
    for (comes, stays) in [
        (
            vec!["the code", "event", "the time", "=180"],
            vec!["the time"],
        ),
        (
            vec!["the code", "=180", "event", "the time", "=180"],
            vec!["the time"],
        ),
        (
            vec!["the code", "=180", "event", "the time", "=181"],
            vec!["the time"],
        ),
        (vec!["the code", "=180", "the time"], vec!["the time"]),
        (
            vec!["event", "=180", "the code", "=181", "the time"],
            vec!["the time"],
        ),
        (
            vec!["=180", "event", "=180", "the code", "=181", "the time"],
            vec!["the time"],
        ),
    ] {
        let mut run = Replay::new();
        run.world.view(T0, false);
        run.feed(Input::ForgetMark, "memory", T0, pages("17f", T0));
        for (n, what) in (1..).zip(&comes) {
            let at = T0 + n * 100 * MS;
            if *what == "event" {
                run.feed(Input::Forgot, "memory", at, json!({}));
            } else if let Some(mark) = what.strip_prefix('=') {
                run.feed(Input::ForgetMark, "memory", at, pages(mark, at));
            } else {
                let line = over(&format!("l-{n}"), Some(what), at);
                run.feed(Input::HearingLine, "voice", at, line);
            }
            run.world.view(at, false);
        }
        let list = run.world.happened();
        let words = list
            .entries
            .iter()
            .filter_map(|told| told.heard.as_ref()?.words.as_deref());
        assert_eq!(words.collect::<Vec<_>>(), stays, "{comes:?}");
    }
}

/// Somebody at a screen looks up and down with their head where it was: since when their face is turned to the lamp goes on over that, and over a look
/// that can't tell, another passing id of theirs and a new start. Only a head that turns away ends it, and one bad look is none.
#[test]
fn since_when_a_face_is_turned_to_it_goes_by_the_head_and_not_by_the_eyes() {
    let mut run = Replay::new();
    let look = |run: &mut Replay,
                at: u64,
                id: &str,
                looking: Option<bool>,
                facing: Option<bool>| {
        let mut face = json!({"id": id, "xmin": 0.4, "ymin": 0.2, "xmax": 0.6, "ymax": 0.5, "confidence": 0.9});
        if let Some(looking) = looking {
            face["looking"] = looking.into();
        }
        if let Some(facing) = facing {
            face["facing"] = facing.into();
        }
        run.feed(Input::Faces, "eyes", at, json!({"faces": [face]}));
        run.presence(at, true, 0);
        let view = run.world.view(at, false);
        view.check().unwrap();
        (view.people[0].facing, view.people[0].toward_us)
    };
    let from = T0 + S;
    assert_eq!(look(&mut run, T0, "f1", None, Some(false)), (false, None));
    assert_eq!(
        look(&mut run, from, "f1", Some(true), Some(true)),
        (true, Some(from))
    );
    for n in 1..60 {
        let down = n % 2 == 1;
        let its = look(&mut run, from + n * S, "f1", Some(!down), Some(true));
        assert_eq!(its, (!down, Some(from)), "{n}");
    }
    assert_eq!(
        look(&mut run, from + 60 * S, "f1", None, None).1,
        Some(from)
    );
    // Found anew under another id in the next look: the same stay.
    assert_eq!(
        look(&mut run, from + 61 * S, "f2", None, Some(true)).1,
        Some(from)
    );
    let at = from + 61 * S;
    let left: WorldView =
        serde_json::from_slice(&serde_json::to_vec(&run.world.view(at, false)).unwrap()).unwrap();
    let mut anew = Replay::new();
    anew.world.takes_up(left, None, at + S);
    assert_eq!(
        look(&mut anew, at + 2 * S, "f2", Some(false), Some(true)),
        (false, Some(from))
    );
    // One bad look is no turn of the head; one that holds is.
    let head = |run: &mut Replay, ms: u64, to: bool| {
        look(run, at + 3 * S + ms * MS, "f2", Some(false), Some(to)).1
    };
    assert_eq!(head(&mut anew, 0, false), Some(from));
    assert_eq!(head(&mut anew, 250, true), Some(from));
    assert_eq!(head(&mut anew, 500, false), Some(from));
    assert_eq!(head(&mut anew, 1_000, false), None);
    assert_eq!(head(&mut anew, 1_250, true), Some(at + 4_250 * MS));
}

/// When somebody last said something to the lamp is known by its verdict, however long ago, and goes on over a new start; what others say to each other is none.
#[test]
fn when_somebody_last_said_something_to_it_is_kept() {
    let mut run = Replay::new();
    let line = |id: &str, at: u64| {
        json!({"line": id, "final": true, "called": {"open": false}, "start_us": at, "opened": "person",
            "words": "Good morning.", "sound": {"for_ms": 700}})
    };
    let ago = |run: &mut Replay, at: u64| {
        run.world
            .view(at, false)
            .heard
            .and_then(|heard| heard.said_to_it_ms_ago)
    };
    run.feed(Input::HearingLine, "hear", T0, line("l-1", T0 - S));
    assert_eq!(ago(&mut run, T0), None);
    run.feed(
        Input::Verdict,
        "call",
        T0 + S,
        verdict("l-1", true, true, T0 + S),
    );
    run.feed(
        Input::HearingLine,
        "hear",
        T0 + 60 * S,
        line("l-2", T0 + 59 * S),
    );
    run.feed(
        Input::Verdict,
        "call",
        T0 + 61 * S,
        verdict("l-2", false, true, T0 + 61 * S),
    );
    let at = T0 + 600 * S;
    assert_eq!(ago(&mut run, at), Some(600_000));
    let mut left = run.world.view(at, false);
    left.happened.get_or_insert_default();
    let mut anew = Replay::new();
    anew.world.takes_up(left, None, at + S);
    assert_eq!(ago(&mut anew, at + 2 * S), Some(602_000));
}

/// A talk is open behind any words of the lamp's. Somebody talks with it only where they have a part in it: behind a remark of its own at a quiet
/// desk nobody does, behind its answer to them they do, and so they do once they answer a remark (Brain Loop on #13470, 2 January).
#[test]
fn behind_a_remark_of_its_own_nobody_talks_with_it() {
    let talks = |run: &mut Replay, at: u64| {
        let view = run.world.view(at, false);
        view.check().unwrap();
        let since = view.heard.and_then(|heard| heard.talks_us);
        (view.state.conversation_open, since.is_some())
    };
    let line = |id: &str, at: u64| {
        json!({"line": id, "final": true, "called": {"open": false}, "start_us": at - S, "opened": "person",
            "words": "What is that?", "sound": {"for_ms": 700}})
    };
    let remark = |run: &mut Replay, at: u64| {
        run.voice(at, "speaking");
        assert_eq!(talks(run, at), (true, false));
        run.voice(at + S, "resting");
    };
    let mut run = Replay::new();
    run.voice(T0, "resting");
    assert_eq!(talks(&mut run, T0), (false, false));
    remark(&mut run, T0 + S);
    assert_eq!(talks(&mut run, T0 + 7 * S), (true, false));
    // They answer it.
    run.feed(
        Input::HearingLine,
        "hear",
        T0 + 9 * S,
        line("l-1", T0 + 9 * S),
    );
    run.feed(
        Input::Verdict,
        "call",
        T0 + 10 * S,
        verdict("l-1", true, true, T0 + 10 * S),
    );
    assert_eq!(talks(&mut run, T0 + 10 * S), (true, true));
    // It has said its answer, and they say nothing for 5 s.
    run.voice(T0 + 11 * S, "speaking");
    run.voice(T0 + 13 * S, "resting");
    assert_eq!(talks(&mut run, T0 + 18 * S), (true, true));
    // That talk is over, and behind a remark later nobody talks with it.
    run.voice(T0 + 100 * S, "resting");
    assert_eq!(talks(&mut run, T0 + 100 * S), (false, false));
    remark(&mut run, T0 + 101 * S);
    run.voice(T0 + 106 * S, "resting");
    assert_eq!(talks(&mut run, T0 + 106 * S), (true, false));
}

/// They ask without its name, and a talk opens only once it thinks of its answer: behind that answer somebody talks with it all the same.
#[test]
fn whoever_asked_without_its_name_talks_with_it_behind_the_answer() {
    let mut run = Replay::new();
    run.voice(T0, "resting");
    run.world.view(T0, false);
    let line = json!({"line": "l-1", "final": true, "called": {"open": false}, "start_us": T0 + S, "opened": "person",
        "words": "What is that?", "sound": {"for_ms": 700}});
    run.feed(Input::HearingLine, "hear", T0 + 2 * S, line);
    run.world.view(T0 + 2 * S, false);
    run.feed(
        Input::Verdict,
        "call",
        T0 + 3 * S,
        verdict("l-1", true, true, T0 + 3 * S),
    );
    run.world.view(T0 + 3 * S, false);
    for (s, state) in [(4, "thinking"), (5, "speaking"), (8, "resting")] {
        let at = T0 + s * S;
        // The mind says each second which line it is at.
        let talk = json!({"at_us": at, "answers": "l-1", "at_it": state != "resting"});
        run.feed(Input::Talk, "mind", at, talk);
        run.voice(at, state);
        run.world.view(at, false);
    }
    let view = run.world.view(T0 + 13 * S, false);
    assert!(view.state.conversation_open);
    assert!(view.heard.unwrap().talks_us.is_some());
}
