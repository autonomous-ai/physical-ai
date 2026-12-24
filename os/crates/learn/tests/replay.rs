//! A recording of a desk, in `pai-bus record-all`'s own lines, taken through
//! pai-learn's replay: each kind of note it says today comes out once, in
//! order, and what is not its business is passed over.
use pai_learn::replay::replay;
use pai_msgs::{
    Actor, Called, CalledWhy, HearingLine, LearnNote, NoteWhat, RobotOutcome, Went, WorldEvent,
    WorldEventKind,
};
use serde::Serialize;
use serde_json::json;

const S: u64 = 1_000_000;

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let group = chunk.iter().enumerate().fold(0u32, |group, (at, &byte)| {
            group | u32::from(byte) << (16 - 8 * at)
        });
        for at in 0..4 {
            if at <= chunk.len() {
                text.push(char::from(ALPHABET[(group >> (18 - 6 * at) & 63) as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// A recording, line by line.
#[derive(Default)]
struct Recording {
    lines: Vec<String>,
    n: u64,
}

impl Recording {
    fn new() -> Self {
        let mut recording = Self::default();
        recording.lines.push(
            json!({"recording": {"boot": "b0", "recv_us": 90 * S, "recv_unix_ms": 1_766_000_000_000u64}})
                .to_string(),
        );
        recording
    }

    fn say(&mut self, topic: &str, source: &str, at_us: u64, value: &impl Serialize) {
        self.n += 1;
        let payload = serde_json::to_vec(value).unwrap();
        self.lines.push(
            json!({
                "n": self.n,
                "recv_us": at_us,
                "header": {"topic": topic, "kind": "event", "enc": "json", "source": source,
                           "boot": "0123456789abcdef", "seq": self.n, "at_us": at_us,
                           "at_unix_ms": 1_766_000_000_000u64 + at_us / 1_000},
                "payload_b64": base64(&payload),
            })
            .to_string(),
        );
    }

    fn text(&self) -> String {
        self.lines.join("\n") + "\n"
    }
}

fn act(ask: &str, went: Went, at_us: u64, took_ms: u64) -> RobotOutcome {
    RobotOutcome {
        ask: ask.into(),
        cause: Some("line-0".into()),
        who: Actor::Voice,
        what: "say".into(),
        outcome: went,
        // The contract: a failed act says why.
        why: (went == Went::Failed).then(|| "refused".into()),
        by: (went != Went::Did).then(|| "voice".into()),
        by_ask: None,
        from: None,
        at_us,
        took_ms,
        undone: Vec::new(),
        heard: None,
    }
}

fn heard(id: &str, start_us: u64, open: bool) -> HearingLine {
    HearingLine {
        line: id.into(),
        r#final: true,
        called: Called {
            open,
            why: open.then_some(CalledWhy::Name),
        },
        who: None,
        face: None,
        faced: false,
        start_us,
        words: None,
        sound: None,
        opened: None,
        care: false,
    }
}

fn world(kind: WorldEventKind, at_us: u64) -> WorldEvent {
    WorldEvent {
        kind,
        at_us,
        r#ref: None,
        since_us: None,
    }
}

fn note(after: &str, what: NoteWhat, within_ms: u32) -> LearnNote {
    LearnNote {
        after: after.into(),
        what,
        within_ms,
    }
}

/// The desk: an answer the person walks away from, a failed act asked for
/// again, an answer cut by the next line (told after the cut), an answer
/// let be, a reflex nobody asked for, a message that is not its type, and
/// an act still watched when the recording ends.
fn desk() -> Recording {
    let mut desk = Recording::new();
    desk.lines
        .push(json!({"topic": "learn/notes", "declaration": LearnNote::declaration()}).to_string());
    desk.say(
        "hearing/line",
        "voice",
        100 * S,
        &heard("line-1", 100 * S, true),
    );
    desk.say(
        "robot/outcome",
        "voice",
        103 * S,
        &act("ask-1", Went::Did, 103 * S, 2_500),
    );
    desk.say(
        "world/events",
        "lamp_world",
        106 * S,
        &world(WorldEventKind::Left, 106 * S),
    );
    desk.say(
        "world/events",
        "lamp_world",
        118 * S,
        &world(WorldEventKind::Arrived, 118 * S),
    );
    desk.say(
        "robot/outcome",
        "voice",
        120 * S,
        &act("ask-2", Went::Failed, 120 * S, 1_000),
    );
    desk.say(
        "hearing/line",
        "voice",
        123 * S,
        &heard("line-2", 123 * S, true),
    );
    desk.say(
        "robot/outcome",
        "voice",
        140 * S,
        &act("ask-3", Went::Cut, 140 * S, 3_000),
    );
    desk.say(
        "hearing/line",
        "voice",
        140 * S + 200_000,
        &heard("line-3", 139 * S, true),
    );
    desk.say(
        "robot/outcome",
        "voice",
        150 * S,
        &act("ask-4", Went::Did, 150 * S, 1_800),
    );
    // Talk not to the lamp, and a reflex: neither answers nor is watched.
    desk.say(
        "hearing/line",
        "voice",
        152 * S,
        &heard("line-4", 152 * S, false),
    );
    desk.say(
        "robot/outcome",
        "body",
        155 * S,
        &RobotOutcome {
            cause: None,
            who: Actor::Body,
            what: "settle".into(),
            ..act("reflex-1", Went::Did, 155 * S, 400)
        },
    );
    desk.say(
        "robot/outcome",
        "voice",
        158 * S,
        &json!({"ask": "no id", "who": "voice"}),
    );
    desk.say(
        "world/events",
        "lamp_world",
        161 * S,
        &world(WorldEventKind::Paused, 161 * S),
    );
    desk.say(
        "robot/outcome",
        "voice",
        170 * S,
        &act("ask-5", Went::Did, 170 * S, 900),
    );
    desk
}

fn expected() -> Vec<(u64, LearnNote)> {
    vec![
        (3, note("ask-1", NoteWhat::Left, 3_000)),
        (6, note("ask-2", NoteWhat::Repeated, 3_000)),
        (8, note("ask-3", NoteWhat::CutIn, 2_000)),
        (13, note("ask-4", NoteWhat::WentOn, 10_000)),
    ]
}

#[test]
fn a_recorded_desk_gives_each_note_once_in_order() {
    let done = replay(desk().text().as_bytes()).unwrap();
    assert_eq!(done.notes, expected());
    assert!(done.said.is_empty());
    assert_eq!((done.taken, done.unreadable, done.watching), (13, 1, 1));
}

#[test]
fn the_notes_said_live_in_a_recording_are_kept_beside_the_replays() {
    let mut desk = desk();
    for (_, said) in expected() {
        desk.say("learn/notes", "learn", 171 * S, &said);
    }
    let done = replay(desk.text().as_bytes()).unwrap();
    let gave: Vec<LearnNote> = done.notes.into_iter().map(|(_, note)| note).collect();
    assert_eq!(done.said, gave);
}

#[test]
fn a_line_that_is_not_json_is_refused_with_its_number() {
    let text = Recording::new().text() + "not json\n";
    let error = replay(text.as_bytes()).unwrap_err();
    assert!(error.to_string().starts_with("line 2:"), "{error}");
}
