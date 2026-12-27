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
    // The eyes can tell a moment later: that says nothing of the line before, and all of the next one.
    room.looks(14, 21, Some(false), Some(1.0));
    let still = room.judged(&line, 21);
    assert!(!still.contains(yes) && !still.contains(no), "{still}");
    let line = room.says("l-2", 18, 20, 1);
    let next = room.judged(&line, 21);
    assert!(next.contains(no) && !next.contains(yes), "{next}");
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

/// They leave the picture right behind their words. Which way they stood is told if the eyes could tell it until they began, and not
/// if they had lost it before: once they are gone, nobody can ask the eyes any more.
#[test]
fn who_leaves_takes_along_whether_the_eyes_could_tell() {
    for (seen, words) in [
        (Some(true), Some("was facing you before they spoke too")),
        (None, None),
    ] {
        let mut room = Room::default();
        room.looks(0, 2, Some(false), Some(1.0));
        room.looks(2, 6, Some(true), Some(1.0));
        room.looks(6, 14, seen, Some(1.0));
        let line = room.says("l-1", 10, 12, 1);
        room.nobody(14, 16);
        let told = room.judged(&line, 15);
        match words {
            Some(words) => assert!(told.contains(words), "{told}"),
            None => assert!(!told.contains("The one who spoke"), "{told}"),
        }
    }
}

/// Which way they stood as they began is told only if the eyes saw it then. A look before or behind a time in which they couldn't
/// tell says nothing of that time, whichever way it was, and whether they stay or leave. The line is said from second 10 to 12.
#[test]
fn a_look_after_a_gap_says_nothing_of_the_time_before_it() {
    /// How they were seen, each from its second to the next one's.
    type Looks<'a> = &'a [(u64, Option<bool>)];
    let (to, away, lost) = (Some(true), Some(false), None);
    let (before, as_they_began, off) = (
        Some("was facing you before they spoke too"),
        Some("turned to you as they began"),
        Some("is turned away from you"),
    );
    let rows: [(Looks, Option<&str>); 13] = [
        // Lost as they begin, and seen again in the middle: the same way, the other way, and for the first time.
        (&[(0, away), (2, to), (6, lost), (11, to)], None),
        (&[(0, away), (2, to), (6, lost), (11, away)], None),
        (&[(0, to), (2, away), (6, lost), (11, away)], None),
        (&[(0, to), (2, away), (6, lost), (11, to)], None),
        (&[(0, away), (6, lost), (11, away)], None),
        (&[(0, away), (6, lost), (11, to)], None),
        (&[(0, lost), (11, to)], None),
        // Lost, found and lost again.
        (&[(0, away), (2, to), (6, lost), (11, to), (12, lost)], None),
        // Found well before they begin: it is as if it had never been lost.
        (&[(0, away), (2, to), (4, lost), (6, to)], before),
        (&[(0, to), (2, away), (4, lost), (6, away)], off),
        // Seen all through, and lost behind their first words.
        (&[(0, away), (2, to)], before),
        (&[(0, away), (2, to), (11, lost)], before),
        (&[(0, away), (4, lost), (6, away), (10, to)], as_they_began),
    ];
    for (looks, words) in rows {
        for leaves in [false, true] {
            let mut room = Room::default();
            let ends = looks.iter().skip(1).map(|(from, _)| *from).chain([13]);
            for ((from, seen), to) in looks.iter().zip(ends) {
                room.looks(*from, to, *seen, Some(1.0));
            }
            let line = room.says("l-1", 10, 12, 1);
            if leaves {
                room.nobody(13, 15);
            }
            let told = room.judged(&line, if leaves { 15 } else { 13 });
            match words {
                Some(words) => assert!(told.contains(words), "{looks:?}, {leaves}: {told}"),
                None => assert!(
                    !told.contains("The one who spoke"),
                    "{looks:?}, {leaves}: {told}"
                ),
            }
        }
    }
}

/// The one in view has spoken before with this voice. Now somebody much alike speaks: seen to be them, seen not to be, or not to be
/// told. Each stands on the line, stays there once they have left, and a mouth that was read late puts it right.
#[test]
fn who_said_it() {
    /// What stands on the line itself: who said it by the eyes, and how many in view didn't.
    fn stands(room: &mut Room, line: &str, at: u64) -> (Value, usize) {
        let view = serde_json::to_value(room.world.view(T0 + at * S, false)).unwrap();
        let entries = view["happened"]["entries"].as_array().unwrap();
        let of_it = |one: &&Value| one["ref"] == line && one["kind"] == "heard";
        let heard = &entries.iter().find(of_it).unwrap()["heard"];
        let how_many = heard["not_by"].as_array().map_or(0, Vec::len);
        (heard["seen_by"].clone(), how_many)
    }
    let expected = |lips: Option<f32>| match lips {
        None => (Value::Null, 0),
        Some(fit) if fit > 0.0 => (json!("face"), 0),
        Some(_) => (json!("nobody_in_view"), 1),
    };
    for lips in [Some(1.0), None, Some(-3.0)] {
        let mut room = Room::default();
        room.looks(0, 16, Some(true), Some(1.0));
        room.says("l-1", 10, 12, 1);
        room.looks(16, 24, Some(true), lips);
        room.says("l-2", 20, 22, 1);
        room.looks(24, 31, Some(true), Some(1.0));
        let line = room.says("l-3", 27, 29, 1);
        assert_eq!(stands(&mut room, "l-2", 31), expected(lips));
        let judged = room.judged(&line, 31);
        room.nobody(31, 45);
        assert_eq!(stands(&mut room, "l-2", 45), expected(lips), "they left");
        // The judge goes by whose voice it is, whatever the eyes denied, until that is counted.
        for told in [judged, room.judged(&line, 45)] {
            for said in [
                "voice A said: \"The words of l-1.\"",
                "voice A said: \"The words of l-2.\"",
                "Just now, voice A said: \"The words of l-3.\"",
            ] {
                assert!(told.contains(said), "{lips:?}: {said}\n{told}");
            }
        }
    }

    // The lips of its last second are read after its words are told.
    let mut room = Room::default();
    room.looks(0, 22, Some(true), None);
    room.says("l-1", 20, 22, 1);
    assert_eq!(stands(&mut room, "l-1", 22), expected(None));
    room.looks(22, 25, Some(true), Some(-3.0));
    assert_eq!(stands(&mut room, "l-1", 25), expected(Some(-3.0)));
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
