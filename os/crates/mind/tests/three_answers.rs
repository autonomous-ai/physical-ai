//! Three answers stay three (`docs/three-answers.md`, #13006): a sense says yes, no, or that it couldn't tell, and each reaches
//! the decision with its own meaning, as does a correction that comes after. From the senses' messages, through `pai-world`, to the
//! very text that the judge of "was it for me?" or the talk reads. In JSON and by public functions alone, so that it can be laid
//! over an older build: over `71719bd5bc` it is red in every "couldn't tell".
use pai_bus::{Header, Kind, Message};
use pai_mind::{for_me, now::Now};
use pai_msgs::HearingLine;
use pai_world::{
    World,
    read::{Clock, Counts, Input, feed},
};
use serde_json::{Value, json};

const S: u64 = 1_000_000;
const T0: u64 = 100_000 * S;
const MS: u64 = 1_000;

#[derive(Default)]
struct Room {
    world: World,
    counts: Counts,
    seq: u64,
}

impl Room {
    fn feed(&mut self, input: Input, at_us: u64, body: &Value) {
        let (topic, type_name) = input.topic_and_type();
        self.seq += 1;
        let message = Message {
            header: Header {
                topic: topic.into(),
                kind: Kind::Event,
                enc: pai_bus::JSON.into(),
                type_name: type_name.map(Into::into),
                source: "test".into(),
                boot: "0123456789abcdef".into(),
                seq: self.seq,
                at_us,
                at_unix_ms: 1_900_000_000_000,
                expires_ms: None,
                clock: None,
            },
            payload: serde_json::to_vec(body).unwrap(),
            gap: 0,
            publisher_restarted: false,
            expired: false,
        };
        let clock = Clock {
            now_us: at_us,
            now_unix_ms: 1_900_000_000_000,
        };
        feed(&mut self.world, input, &message, clock, &mut self.counts);
        assert_eq!(self.counts.unreadable, 0, "{input:?} {body}");
    }

    /// Four looks a second from `from` to `to`, in seconds, at the one face there is: which way it is turned, and how its lips
    /// fitted the sound in the last whole second.
    fn looks(&mut self, from: u64, to: u64, facing: Option<bool>, lips: Option<f32>) {
        for tick in from * 4..to * 4 {
            let at = T0 + tick * 250 * MS;
            self.feed(Input::Camera, at, &json!({"open": true}));
            self.feed(
                Input::Presence,
                at,
                &json!({"someone": true, "someone_now": true, "nobody_s": 0}),
            );
            let mut face = json!({"id": "f1", "xmin": 0.3, "ymin": 0.1, "xmax": 0.5, "ymax": 0.5, "confidence": 0.9,
                "speaking": {"state": "unknown", "score": 0.0}});
            if let Some(facing) = facing {
                face["facing"] = json!(facing);
            }
            if let Some(fit) = lips {
                face["speaking"]["lips"] = json!({"fit": fit, "end_us": T0 + tick / 4 * S});
            }
            self.feed(Input::Faces, at, &json!({"faces": [face]}));
            self.world.view(at, false);
        }
    }

    /// The same looks at nobody.
    fn nobody(&mut self, from: u64, to: u64) {
        for tick in from * 4..to * 4 {
            let at = T0 + tick * 250 * MS;
            self.feed(Input::Camera, at, &json!({"open": true}));
            self.feed(
                Input::Presence,
                at,
                &json!({"someone": true, "someone_now": false, "nobody_s": 0}),
            );
            self.feed(Input::Faces, at, &json!({"faces": []}));
            self.world.view(at, false);
        }
    }

    /// Somebody with this voice says `line` from second `from` to second `to`.
    fn says(&mut self, line: &str, from: u64, to: u64, voice: u64) -> Value {
        let said = json!({"line": line, "final": true, "called": {"open": false}, "start_us": T0 + from * S,
            "words": format!("The words of {line}."), "sound": {"for_ms": (to - from) * 1_000, "voice": voice}});
        self.feed(Input::HearingLine, T0 + to * S + 100 * MS, &said);
        said
    }

    /// What the judge reads of that line at second `at`.
    fn judged(&mut self, line: &Value, at: u64) -> String {
        let view = self.world.view(T0 + at * S, false);
        let line: HearingLine = serde_json::from_value(line.clone()).unwrap();
        let line = line.as_seen_in(&serde_json::to_value(&view).unwrap());
        for_me::told(&for_me::Heard::of(&line, T0 + at * S, &view).unwrap())
    }
}

/// Whoever spoke is seen saying it, and turned one way, the other, or so that nobody can tell.
#[test]
fn which_way_they_are_turned() {
    let told = |facing: Option<bool>| {
        let mut room = Room::default();
        room.looks(0, 14, facing, Some(1.0));
        let line = room.says("l-1", 10, 12, 1);
        (room.judged(&line, 14), room, line)
    };
    let (yes, no) = (
        "The one who spoke was facing you before they spoke too.",
        "The one who spoke is turned away from you.",
    );
    let (to, ..) = told(Some(true));
    assert!(to.contains(yes) && !to.contains(no), "{to}");
    let (away, ..) = told(Some(false));
    assert!(away.contains(no) && !away.contains(yes), "{away}");
    let (cannot, mut room, line) = told(None);
    assert!(!cannot.contains(yes) && !cannot.contains(no), "{cannot}");
    // The eyes can tell a moment later: the same line is told so.
    room.looks(14, 17, Some(false), Some(1.0));
    let corrected = room.judged(&line, 17);
    assert!(corrected.contains(no), "{corrected}");
}

/// Turned to the lamp, and then so that nobody can tell: that is no turning away, and what was seen before isn't told as so while
/// they spoke.
#[test]
fn what_the_eyes_lost_is_no_turning_away() {
    let mut room = Room::default();
    room.looks(0, 8, Some(true), Some(1.0));
    room.looks(8, 14, None, Some(1.0));
    let line = room.says("l-1", 10, 12, 1);
    let told = room.judged(&line, 14);
    assert!(!told.contains("The one who spoke"), "{told}");
    let view = serde_json::to_value(room.world.view(T0 + 14 * S, false)).unwrap();
    let list = view["happened"]["entries"].as_array().unwrap();
    assert!(
        list.iter().all(|one| one["kind"] != "facing_away"),
        "{list:?}"
    );
}

/// The one in view has spoken before with this voice. Now somebody much alike speaks: seen to be them, seen not to be, or not to be
/// told. A mouth that was read late puts it right.
#[test]
fn who_said_it() {
    let told = |lips: Option<f32>| {
        let mut room = Room::default();
        room.looks(0, 16, Some(true), Some(1.0));
        room.says("l-1", 10, 12, 1);
        room.looks(16, 24, Some(true), lips);
        let line = room.says("l-2", 20, 22, 1);
        room.looks(24, 25, Some(true), lips);
        room.judged(&line, 25)
    };
    let nobody = "You saw that nobody in view said it.";
    let who = |told: &str| told.split("Now ").nth(1).unwrap_or(told).to_owned();
    let theirs = told(Some(1.0));
    assert!(
        theirs.contains("voice A") && !theirs.contains(nobody),
        "{theirs}"
    );
    let anothers = told(Some(-3.0));
    assert!(anothers.contains(nobody), "{anothers}");
    assert!(anothers.contains("voice B"), "one and the same: {anothers}");
    let cannot = told(None);
    assert!(
        !cannot.contains(nobody) && !cannot.contains("voice B"),
        "{cannot}"
    );
    assert_ne!(who(&anothers), who(&cannot));

    // Told again at the next line, it is said by whom it was (Rooms A), and still once the guest has left.
    for lips in [Some(1.0), None, Some(-3.0)] {
        let mut room = Room::default();
        room.looks(0, 16, Some(true), Some(1.0));
        room.says("l-1", 10, 12, 1);
        room.looks(16, 24, Some(true), lips);
        room.says("l-2", 20, 22, 1);
        room.looks(24, 31, Some(true), Some(1.0));
        let line = room.says("l-3", 27, 29, 1);
        let theirs = if lips == Some(-3.0) {
            "voice B"
        } else {
            "voice A"
        };
        let judged = room.judged(&line, 31);
        room.nobody(31, 45);
        let gone = room.judged(&line, 45);
        for told in [judged, gone] {
            for said in [
                "voice A said: \"The words of l-1.\"".to_owned(),
                format!("{theirs} said: \"The words of l-2.\""),
                "Just now, voice A said: \"The words of l-3.\"".to_owned(),
            ] {
                assert!(told.contains(&said), "{lips:?}: {said}\n{told}");
            }
        }
    }

    // The lips of its last second are read after its words are told.
    let mut room = Room::default();
    room.looks(0, 22, Some(true), None);
    let line = room.says("l-1", 20, 22, 1);
    let before = room.judged(&line, 22);
    assert!(!before.contains(nobody), "{before}");
    room.looks(22, 25, Some(true), Some(-3.0));
    let after = room.judged(&line, 25);
    assert!(after.contains(nobody), "{after}");
}

/// They were seen drinking, or not though its eyes were on them, or not while they hardly were (`watched_s`, contract 0.465).
#[test]
fn whether_it_could_look() {
    let told = |seen: Value| {
        let mut room = Room::default();
        let yes = json!({"allowed": true});
        for second in 0..5 {
            let at = T0 + second * S;
            room.feed(
                Input::Consent,
                at,
                &json!({"face_expressions": yes, "room_sounds": yes, "seen_activity": yes}),
            );
            room.feed(
                Input::Presence,
                at,
                &json!({"someone": true, "someone_now": true, "nobody_s": 0}),
            );
            room.feed(
                Input::Desk,
                at,
                &json!({"state": "at_desk", "for_s": 0, "sitting_s": 10_800, "baseline": true}),
            );
            room.feed(
                Input::Doing,
                at,
                &json!({"drank_s_ago": 300, "ate_s_ago": 300, "break_s_ago": 300, "last": "eating", "confidence": 0.8, "seen": seen}),
            );
        }
        let at = T0 + 4 * S;
        let world = serde_json::to_value(room.world.view(at, false)).unwrap();
        Now::of(&world).words(at)
    };
    let of = |drank: bool, watched: u64| json!({"looked_s": 10_800, "drank": drank, "ate": true, "break": false, "watched_s": watched});
    let yes = told(of(true, 1_500));
    assert!(
        yes.contains("You last saw them drink 5 min ago") && !yes.contains("You have not seen"),
        "{yes}"
    );
    let no = told(of(false, 1_500));
    assert!(no.contains("You have not seen them drink in the last 3 h, in which your eyes were on them for 25 min in all.\n"), "{no}");
    let cannot = told(of(false, 60));
    assert!(
        cannot.contains("in which your eyes were on them for 1 min in all.\n"),
        "{cannot}"
    );
}
