//! The stream's tests: the record, the route, and the stream on a scripted model.
use crate::record::{self, Kind, Refused};
use crate::stream::{
    Cause, Conversation, Entry, FRAME_MOST_BYTES, Frame, Fresh, KEEP_EXCHANGES, KEPT_UNTOLD,
    MOST_KEPT, Out, Stream, View, awake as awake_for, base64, picture, time_told,
};
use pai_mind::model::{End, Model, Piece, Scripted, Settings, Turn};
use pai_mind::{door, route};
use pai_msgs::memory_record::Withheld;
use serde_json::json;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const RECORD: &str = "seeing: a man at the desk, typing\n\
listening: nothing\n\
people: one, the owner\n\
mood: calm\n\
awareness: he is busy\n\
thought: let him work\n\
habits: none\n\
action selection: a small glance, no words\n\
learning: none yet\n\
actions:\n\
- body: glance {\"at\": \"face\"}\n\
- light: warm\n";

#[test]
fn a_record_gives_its_nine_answers_and_actions() {
    let record = record::parse(RECORD).unwrap();
    assert_eq!(record.answers.seeing, "a man at the desk, typing");
    assert_eq!(record.answers.selection, "a small glance, no words");
    assert_eq!(record.answers.learning, "none yet");
    assert_eq!(record.actions.len(), 2);
    assert_eq!(record.actions[0].kind, Kind::Body);
    assert_eq!(record.actions[0].what, "glance");
    assert_eq!(json!(record.actions[0].args), json!({"at": "face"}));
    assert_eq!(record.actions[1].kind, Kind::Light);
    assert!(record.actions[1].args.is_empty());
}

#[test]
fn small_slips_are_taken() {
    let text =
        "```\n1. Seeing: a desk\n**Action_Selection**: rest\n- Learning: -\nACTIONS: none\n```";
    let record = record::parse(text).unwrap();
    assert_eq!(record.answers.seeing, "a desk");
    assert_eq!(record.answers.selection, "rest");
    assert!(record.actions.is_empty());
    // An answer left out is empty.
    assert_eq!(record.answers.mood, "");
    let inline = record::parse("thought: say hi\nactions: talk: hi there").unwrap();
    assert_eq!(inline.actions[0].kind, Kind::Talk);
    assert_eq!(inline.actions[0].what, "hi there");
    // No `voice`: a talk is worded by the mind (contract 0.33).
    assert!(record::parse("thought: x\nactions: voice: hi").is_err());
}

/// Two hours into an evening the model began to write its labels in bold, the colon inside
/// (tests-9674 on #12464): the values read the same.
#[test]
fn a_record_with_bold_labels_reads_the_same() {
    let rest =
        record::parse("**seeing:** him typing\n**listening:** nothing\n**actions:** none").unwrap();
    assert_eq!(rest.answers.seeing, "him typing");
    assert!(rest.actions.is_empty());
    let spoken = "**listening:** for me: he learns to swim\n**the mood:** curious\n**actions:**\n\
                  - **body:** nod\n- **talk:** ask where he swims";
    let record = record::parse(spoken).unwrap();
    assert_eq!(record.answers.listening, "for me: he learns to swim");
    assert_eq!(record.answers.mood, "curious");
    assert_eq!(record.actions[0].what, "nod");
    assert_eq!(record.actions[1].what, "ask where he swims");
    // The whole line in bold: none of it reaches the talker.
    let whole = record::parse("**listening: for me: hello**\nactions:\n- **talk: say hello**");
    let whole = whole.unwrap();
    assert_eq!(whole.answers.listening, "for me: hello");
    assert_eq!(whole.actions[0].what, "say hello");
    assert!(
        record::parse("**actions: none**")
            .unwrap()
            .actions
            .is_empty()
    );
}

/// The record's own examples in the robot's opening (`record.md`), each from its line
/// "Example of a whole record" to the next such line or the end: something new, bad news, a step alone
/// that stays with what it found, then a step where nothing is new.
fn openings_examples() -> Vec<&'static str> {
    let opening = crate::stream::DEFAULT_OPENING;
    let mut examples = Vec::new();
    let mut rest = opening;
    while let Some(at) = rest.find("Example of a whole record") {
        let from = at + rest[at..].find('\n').unwrap() + 1;
        rest = &rest[from..];
        let to = rest.find("Example of a whole record").unwrap_or(rest.len());
        examples.push(&rest[..to]);
    }
    examples
}

#[test]
fn the_built_in_opening_is_the_robots_files_and_its_example_parses() {
    let opening = crate::stream::DEFAULT_OPENING;
    assert!(opening.starts_with("You are Lamp"));
    // Who it is comes first, whole: the same file `pai-mind` speaks from.
    assert!(opening.starts_with(concat!(
        include_str!("../../../deploy/robots/lamp/thought/character.md"),
        "You think all day in short steps."
    )));
    let (manners, record) = (
        opening.find("Manners:").unwrap(),
        opening.find("At every step").unwrap(),
    );
    assert!(manners < record, "the record comes last");
    assert!(
        !opening.contains("- voice:"),
        "the stream never words a line"
    );
    let examples = openings_examples();
    assert_eq!(examples.len(), 3, "{examples:?}");
    let example = record::parse(examples[0]).unwrap();
    assert_eq!(example.answers.mood, "excited, medium");
    assert!(crate::feeling::named(&example.answers.mood).is_some());
    assert_eq!(
        example.answers.notes,
        "(what is new here, what you still want to know, how they seem)"
    );
    // What its eyes go to: a thing, a person, and a hint that is no answer.
    let attending = |n: usize| record::parse(examples[n]).unwrap().attending;
    assert!(matches!(
        attending(0),
        Some(record::Attending::On(pai_msgs::AttendsTo::Thing, Some(what))) if what == "the photo"
    ));
    assert!(matches!(
        attending(1),
        Some(record::Attending::On(pai_msgs::AttendsTo::Person, ..))
    ));
    assert!(matches!(
        attending(2),
        Some(record::Attending::On(pai_msgs::AttendsTo::Thing, Some(what))) if what == "the cable"
    ));
    let kinds: Vec<Kind> = example.actions.iter().map(|action| action.kind).collect();
    // Several at once, and what happened goes on the day's page: a hint, with nothing to copy.
    assert_eq!(kinds, [Kind::Act, Kind::Light, Kind::Talk, Kind::Note]);
    assert_eq!(
        example.actions[3].what,
        "(what they showed you, in your own words)"
    );
    assert_eq!(example.actions[0].what, "happy_wiggle");
    // Bad news is met by coming close and a dimmer light (the PM's 03:16, 24 Dec); the word is the
    // talker's.
    let sad = record::parse(examples[1]).unwrap();
    assert_eq!(sad.answers.mood, "sad, medium");
    assert!(crate::feeling::named(&sad.answers.mood).is_some());
    let acts: Vec<(Kind, &str)> = sad
        .actions
        .iter()
        .map(|action| (action.kind, action.what.as_str()))
        .collect();
    assert_eq!(acts[..2], [(Kind::Act, "lean"), (Kind::Light, "dimmer")]);
    assert_eq!(sad.actions[1].args["seconds"], 60);
    // The example goes to today's page without a personal target.
    let [.., told] = &sad.actions[..] else {
        panic!("no action");
    };
    assert_eq!((acts.len(), told.kind), (3, Kind::Note));
    assert!(told.args.is_empty());
    assert_eq!(told.what, "(what happened, in your own words)");
    // Alone, it stays with what it found and has the next thing in mind. An example that ends in a
    // move is copied: a move every 3 s in an empty room (core-loop-m2, 24 Dec).
    let staying = record::parse(examples[2]).unwrap();
    assert_eq!(staying.answers.mood, crate::feeling::STILL);
    assert!(crate::feeling::known(&staying.answers.mood));
    assert!(staying.actions.is_empty());
}

#[test]
fn nothing_is_no_action_as_none_is() {
    for rest in [
        "actions: nothing",
        "actions: Nothing.",
        "actions:\nnothing",
        "actions: none",
        "actions:\n- none",
        "actions:\n- None.",
        "actions:\n- act: none",
    ] {
        let record = record::parse(&format!("thought: rest\n{rest}")).unwrap();
        assert!(record.actions.is_empty(), "{rest}");
    }
    // Only the word alone: what it says beside it is still no action on the list.
    assert!(record::parse("thought: rest\nactions:\n- none of it").is_err());
}

/// What happened before the last whole thought was asked and came behind it is told again where the answer that had it was no record, and once only.
#[tokio::test]
async fn an_event_of_an_answer_that_is_no_record_is_told_again() {
    const S: u64 = 1_000_000;
    let model = Scripted::new(vec![
        Turn::says(&[RECORD]),
        Turn::says(&["Sure, here you go."]),
        Turn::says(&[RECORD]),
        Turn::says(&[RECORD]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(20 * S, &awake(), Fresh::default());
    // It comes in as the first thought runs: one of the two is from before that.
    stream.events.push((15 * S, "somebody knocked".into()));
    let faced = Fresh {
        events: vec!["faced_line (line-3)".into()],
        once: vec!["faced_line (line-3)".into()],
        ..Default::default()
    };
    stream.poll(20 * S + 1, &awake(), faced);
    let mut ended = Vec::new();
    for at_s in [21, 40, 60, 80] {
        stream.poll(at_s * S, &awake(), Fresh::default());
        ended.extend(until_said(&mut stream, at_s * S + 1, &awake()).await);
    }
    assert!(
        matches!(
            ended[..],
            [Out::Step(..), Out::Refused(..), Out::Step(..), ..]
        ),
        "{ended:?}"
    );
    let asked = model.asked();
    for what in ["somebody knocked", "faced_line (line-3)"] {
        let told = |n: usize| asked[n].words.contains(what);
        assert!(!told(0) && told(1) && told(2), "{what}: {}", asked[2].words);
    }
}

#[test]
fn only_an_event_reaches_the_day_and_no_personal_note_is_sent() {
    let record = record::parse(
        "thought: x\nactions:\n- note: about them: likes tea\n- note: About Them: a cat\n\
         - note: today: came in at 9:12\n- note: other {\"about\": \"guest\"}\n- act: lean",
    )
    .unwrap();
    assert_eq!(record.dropped.len(), 3);
    let [plain, other] = &record.actions[..] else {
        panic!("day and act")
    };
    assert_eq!(plain.kind, Kind::Note);
    assert_eq!(plain.what, "came in at 9:12");
    assert!(plain.args.is_empty());
    assert_eq!(other.what, "lean");
}

#[test]
fn a_body_move_is_one_of_the_moves_and_its_aim_goes_in_at() {
    let record = record::parse(
        "thought: x\nactions:\n- body: Glance at the door\n- body: turn_away\n- body: look, at him {\"at\": \"face\"}\n- body: look down\n- body: Look_At_Face.",
    )
    .unwrap();
    let [glance, away, look, down, face] = &record.actions[..] else {
        panic!("five moves: {:?}", record.actions);
    };
    assert_eq!(glance.what, "glance");
    assert_eq!(glance.args.get("at"), Some(&json!("at the door")));
    assert_eq!(away.what, "turn away");
    assert!(away.args.is_empty());
    // An `at` the model gave itself is kept.
    assert_eq!(look.what, "look");
    assert_eq!(look.args.get("at"), Some(&json!("face")));
    // The body's own names are taken as they are.
    assert_eq!(
        (down.what.as_str(), face.what.as_str()),
        ("look_down", "look_at_face")
    );
    assert_eq!(record.dropped.len(), 0);
    // Only light is held to nothing here.
    let light = record::parse("thought: x\nactions:\n- light: warm and low").unwrap();
    assert_eq!(light.actions[0].what, "warm and low");
}

/// The model names the side and then the thing, though the opening asks for the side alone. The
/// head turns to that side, not to the face and not nowhere (tests-9674 on #12464, c8001980042).
#[test]
fn a_look_that_names_its_side_keeps_it_with_words_after() {
    for (said, name, at) in [
        ("look left at the plant", "look_left", "at the plant"),
        ("Look Right at the Door.", "look_right", "at the Door."),
        ("look_up at the lamp", "look_up", "at the lamp"),
        ("look down at the page", "look_down", "at the page"),
        ("look down, to the desk", "look_down", "to the desk"),
    ] {
        let record = record::parse(&format!("thought: x\nactions:\n- body: {said}")).unwrap();
        let [look] = &record.actions[..] else {
            panic!("{said}: {:?}", record.actions);
        };
        assert_eq!(look.what, name, "{said}");
        assert_eq!(look.args.get("at"), Some(&json!(at)), "{said}");
        assert_eq!(record.dropped.len(), 0, "{said}");
    }
    // A side run into a word names none.
    let loose = record::parse("thought: x\nactions:\n- body: look leftover at it").unwrap();
    assert_eq!(loose.actions[0].kind, Kind::Act);
}

/// Moves are listed once, in the acts' library: one written as the body's is asked for as the act of
/// that name, with what its file takes. How the lamp stands and where it looks stays the body's.
#[test]
fn a_move_of_the_librarys_is_asked_for_as_its_act() {
    let record = record::parse(
        "thought: x\nactions:\n- body: Peek.\n- body: Tilt {\"level\": 2, \"size\": 0.5}\n- body: perk up\n- body: perk-up\n- body: bob {\"level\": 5}\n- body: nod",
    )
    .unwrap();
    let whats: Vec<&str> = record.actions.iter().map(|a| a.what.as_str()).collect();
    assert_eq!(whats, ["peek", "tilt", "perk_up", "perk_up", "bob", "nod"]);
    assert!(record.actions.iter().all(|act| act.kind == Kind::Act));
    let args: Vec<_> = record.actions.iter().map(|act| json!(act.args)).collect();
    assert_eq!(args[1], json!({"size": 0.5}));
    assert!(
        args.iter()
            .enumerate()
            .all(|(n, args)| n == 1 || *args == json!({}))
    );
    for own in [
        "stand",
        "fold",
        "shift",
        "glance",
        "turn away",
        "look",
        "look left",
        "aim_desk",
    ] {
        let record = record::parse(&format!("thought: x\nactions:\n- body: {own}")).unwrap();
        assert_eq!(record.actions[0].kind, Kind::Body, "{own}");
    }
    // Another way of sitting (contract 0.148), with whatever it writes after it.
    let shift = record::parse("thought: x\nactions:\n- body: Shift a little").unwrap();
    assert_eq!(shift.actions[0].what, "shift");
    assert_eq!(record.dropped.len(), 0);
}

/// Whether there is such an act is the library's to know: `pai-act` ends one there isn't as
/// `unknown_act`, and the stream reads that.
#[test]
fn a_body_action_naming_none_of_the_bodys_moves_is_asked_for_as_an_act() {
    // `look` turns to the face in view: an aim but "at …" would turn it the other way (#12524).
    for loose in [
        "nodding",
        "shrug",
        "a small nod",
        "look away",
        "look out of the window",
        "look attentively",
    ] {
        let record = record::parse(&format!(
            "thought: x\nactions:\n- body: {loose}\n- talk: ask how it went"
        ))
        .unwrap();
        assert_eq!(record.dropped.len(), 0, "{loose}");
        let [act, talk] = &record.actions[..] else {
            panic!("{loose}: {:?}", record.actions);
        };
        assert_eq!((act.kind, talk.kind), (Kind::Act, Kind::Talk));
        assert_eq!(act.what, loose.replace(' ', "_"));
    }
    // A kind not on the list still refuses the record.
    assert!(record::parse("thought: x\nactions:\n- dance: a little").is_err());
}

#[test]
fn the_retired_note_leaves_talk_alone() {
    let record = record::parse("thought: x\nactions:\n- talk: about them: ask later").unwrap();
    assert_eq!(record.actions[0].what, "about them: ask later");
    assert!(record.actions[0].args.is_empty());
}

/// A moment to keep is a note, typed, with its words alone; any other kind keeps its text.
#[test]
fn to_keep_is_only_a_notes_and_needs_what_happened() {
    let record = record::parse(
        "thought: x\nactions:\n- note: To keep: her birthday, a cake\n- talk: to keep: it short",
    )
    .unwrap();
    assert_eq!(record.actions[0].what, "her birthday, a cake");
    assert_eq!(record.actions[0].args.get("keep"), Some(&json!(true)));
    assert_eq!(record.actions[1].what, "to keep: it short");
    assert!(record.actions[1].args.is_empty());
    let refused = record::parse("thought: x\nactions:\n- note: to keep:").unwrap_err();
    assert_eq!(refused, Refused("an action with nothing to do"));
}

/// What happened today is a note with nothing typed, and its head stays off the page.
#[test]
fn today_is_only_a_notes_head_and_needs_what_happened() {
    let record = record::parse(
        "thought: x\nactions:\n- note: Today: he got the job\n- talk: today: it went well\n- note: today he was late",
    )
    .unwrap();
    assert_eq!(record.actions[0].what, "he got the job");
    assert!(record.actions[0].args.is_empty());
    assert_eq!(record.actions[1].what, "today: it went well");
    assert_eq!(record.actions[2].what, "today he was late");
    let refused = record::parse("thought: x\nactions:\n- note: today:").unwrap_err();
    assert_eq!(refused, Refused("an action with nothing to do"));
}

#[test]
fn the_opening_asks_for_the_note_the_parser_types() {
    assert!(crate::stream::DEFAULT_OPENING.contains(record::TODAY));
    assert!(!crate::stream::DEFAULT_OPENING.contains(record::ABOUT_THEM));
    assert!(crate::stream::DEFAULT_OPENING.contains(record::TO_KEEP));
}

#[test]
fn a_kind_not_on_the_list_refuses_the_record() {
    let refused = record::parse("thought: x\nactions:\n- door: open").unwrap_err();
    assert_eq!(refused, Refused("an action of a kind not on the list"));
    assert!(record::parse("thought: x\nactions:\n- body: nod {not json").is_err());
    assert!(record::parse("thought: x\nactions:\n- body:").is_err());
    assert!(record::parse("thought: x\nactions:\nnod now").is_err());
    assert!(record::parse("Sure! Here is what I think.").is_err());
    let many: String = (0..=record::MOST_ACTIONS)
        .map(|_| "- body: nod\n")
        .collect();
    assert!(record::parse(&format!("thought: x\nactions:\n{many}")).is_err());
}

#[test]
fn every_relay_line_in_the_robots_door_is_under_the_relays_api() {
    for (program, line) in door::parse(door::ROBOT).unwrap() {
        if let Some(base) = &line.base
            && base.starts_with("https://campaign-api.autonomous.ai/")
        {
            assert!(
                base.starts_with("https://campaign-api.autonomous.ai/api/v1/ai/"),
                "{program}: {base}"
            );
        }
    }
}

#[test]
fn the_route_is_the_doors_line_with_thinking_off_and_none_of_the_voices_extras() {
    let settings: Settings = serde_json::from_value(json!({
        "llm_base_url": "https://campaign-api.autonomous.ai/api/v1/ai",
        "llm_model": "the-voices-own",
        "llm_credential_file": "/etc/pai/voice/key",
        "llm_extra": {"thinking": {"type": "disabled"}, "top_p": 0.9, "stream": false},
    }))
    .unwrap();
    // The robot's door names the relay's Qwen route, not the voice's DeepSeek one at `.../ai/v1`
    // (#11876 c7968944048): the base is the door's line, never a rule about the model's name.
    let robot = door::parse(door::ROBOT).unwrap();
    let line = &robot[door::PROGRAM];
    // On the relay a lamp's own settings name, `/api/v1` and all: without it every step was a 404
    // on the main test lamp (23 Dec 15:55, #12464 c7986379441).
    assert_eq!(
        line.base,
        Some(format!("{}/v1/qwen/v1", settings.llm_base_url))
    );
    let route = route::route(&settings, line).unwrap();
    assert_eq!(
        route.url,
        "https://campaign-api.autonomous.ai/api/v1/ai/v1/qwen/v1/chat/completions"
    );
    assert_eq!(route.model, "qwen/qwen4-35b-a3b");
    assert_eq!(route.extra["reasoning_effort"], "none");
    assert_eq!(route.extra["temperature"], 0.3);
    // The voice's own model's fields never reach the stream's.
    assert_eq!(route.extra.len(), 2, "{:?}", route.extra);
    // A line with no base asks the settings' own base, as it is: a Qwen name changes nothing.
    let plain = door::Line {
        model: "qwen/qwen4-35b-a3b".into(),
        ..Default::default()
    };
    assert_eq!(
        route::route(&settings, &plain).unwrap().url,
        "https://campaign-api.autonomous.ai/api/v1/ai/chat/completions"
    );
    // A stand-in on loopback is taken; plain http elsewhere is not.
    let local = door::Line {
        model: "m".into(),
        base: Some("http://127.0.0.1:9/v1".into()),
        ..Default::default()
    };
    assert_eq!(
        route::route(&settings, &local).unwrap().url,
        "http://127.0.0.1:9/v1/chat/completions"
    );
    let far = door::Line {
        model: "m".into(),
        base: Some("http://example.com/v1".into()),
        ..Default::default()
    };
    assert!(route::route(&settings, &far).is_err());
}

#[test]
fn the_door_is_one_line_a_program_and_the_owners_line_wins() {
    let lines = door::parse(
        "# a comment\n\npai-thought qwen/qwen4-35b-a3b https://x.example/v1/  # the stream\npai-mind deepseek/flash\n",
    )
    .unwrap();
    assert_eq!(
        lines["pai-thought"].base.as_deref(),
        Some("https://x.example/v1")
    );
    assert_eq!(lines["pai-mind"].base, None);
    assert_eq!(lines["pai-mind"].manner, door::Manner::default());
    let line = "pai-thought m https://x.example/v1 look_back=off call:web_search=look_up_web behind=/no_think";
    let line = &door::parse(line).unwrap()["pai-thought"];
    assert_eq!(line.base.as_deref(), Some("https://x.example/v1"));
    assert!(line.manner.no_look_back);
    assert_eq!(line.manner.behind.as_deref(), Some("/no_think"));
    assert_eq!(line.manner.names["web_search"], "look_up_web");
    for bad in [
        "pai-thought",
        "pai-thought a b c",
        "thought m",
        "pai-thought m http://example.com/v1",
        "pai-thought m look_back=on",
        "pai-thought m behind=",
        "pai-thought m call:Search=look",
        "pai-thought m call:a=b call:a=c",
        "pai-thought m look_back=off https://x.example/v1",
        "pai-thought a\npai-thought b",
    ] {
        assert!(door::parse(bad).is_err(), "{bad:?}");
    }
    // The robot's door has the stream's line.
    assert!(
        door::parse(door::ROBOT)
            .unwrap()
            .contains_key(door::PROGRAM)
    );
    // The owner's file goes over the robot's line; one that isn't there leaves it.
    let dir = std::env::temp_dir().join(format!("pai-door-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let owner = dir.join("models");
    let (line, from) = door::line(door::PROGRAM, &owner).unwrap().unwrap();
    assert_eq!(
        (line.model.as_str(), from.as_str()),
        ("qwen/qwen4-35b-a3b", "the robot's door")
    );
    std::fs::write(&owner, "pai-thought qwen/qwen4-9b https://y.example/v1\n").unwrap();
    let (line, from) = door::line(door::PROGRAM, &owner).unwrap().unwrap();
    assert_eq!(line.model, "qwen/qwen4-9b");
    assert_eq!(from, owner.display().to_string());
    // An owner's line for another program leaves the stream's as the robot's.
    std::fs::write(&owner, "pai-mind other\n").unwrap();
    assert_eq!(
        door::line(door::PROGRAM, &owner).unwrap().unwrap().1,
        "the robot's door"
    );
    std::fs::write(&owner, "pai-thought\n").unwrap();
    assert!(door::line(door::PROGRAM, &owner).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_picture_keeps_who_is_here_and_leaves_the_rest() {
    let world = json!({
        "people_in_view": 1, "facing_lamp": 1, "seq": 9, "at_ms": 5,
        "self": {"mood": {"energy": 0.3, "warmth": 0.6,
            "breath": {"phase": 0.5, "pace": 1.0, "at_us": 7},
            "felt": {"kind": "sad", "strength": "small", "until_us": 90, "step": "s-1"}}, "health": "ok"},
        "room": null,
    });
    let told: serde_json::Value = serde_json::from_str(&picture(&world)).unwrap();
    assert_eq!(told["people_in_view"], 1);
    // Two numbers, and never what it feels by name: told it, it would name it again (0.116).
    assert_eq!(told["mood"], json!({"energy": 0.3, "warmth": 0.6}));
    assert!(told.get("seq").is_none() && told.get("room").is_none());
    // Which passing ids a face has had, and whose it is, are for programs, not for the model
    // (contracts 0.139 and 0.159).
    let world = json!({"people": [{"track": "f1", "ids": ["f1", "f9"],
        "person": "p-0123456789abcdef", "near": true, "away_s": 3_600, "photo": "to_ask"}]});
    let told: serde_json::Value = serde_json::from_str(&picture(&world)).unwrap();
    // How long they had been away (0.245), and that their face came from a photo, is told in words.
    assert_eq!(told, json!({"people": [{"track": "f1", "near": true}]}));
}

/// In the dark the eyes can't tell which way somebody is turned: the model is told no direction, and no count of who faces the
/// lamp. Of whom they can tell it is told as before.
#[test]
fn the_picture_names_no_direction_that_no_eye_saw() {
    let told = |people: serde_json::Value| -> serde_json::Value {
        let world = json!({"people_in_view": 2, "facing_lamp": 1, "people": people});
        serde_json::from_str(&picture(&world)).unwrap()
    };
    let dark = json!({"track": "f1", "facing": false});
    let away = json!({"track": "f2", "facing": false, "turned": "away"});
    let to_it = json!({"track": "f3", "facing": true, "turned": "to"});
    assert_eq!(
        told(json!([dark, to_it])),
        json!({"people_in_view": 2, "people": [{"track": "f1"}, {"track": "f3", "facing": true}]})
    );
    assert_eq!(
        told(json!([away, to_it])),
        json!({"people_in_view": 2, "facing_lamp": 1,
            "people": [{"track": "f2", "facing": false}, {"track": "f3", "facing": true}]})
    );
}

/// The time zone a person set tells the thinking its country, and nowhere the zone's name: a step
/// that looks something up took it for the town the lamp is in.
/// Whether somebody is here, and none of the counts of the lamp's own clock that stand beside it in the
/// world: somebody has just left, and spoke from beside the lamp before that.
#[test]
fn the_picture_says_of_here_that_somebody_is_and_no_time() {
    let here = pai_msgs::WorldHere {
        someone: true,
        since_us: 1,
        nobody_since_us: Some(2),
        unwatched: false,
        heard_us: Some(3),
        felt_us: Some(6),
        looked_us: None,
        unseen_since_us: Some(4),
        last_sign_us: Some(5),
        last_heard_us: None,
        seen_empty: false,
    };
    let world = json!({"people_in_view": 0, "here": here});
    let told: serde_json::Value = serde_json::from_str(&picture(&world)).unwrap();
    assert_eq!(told["here"], json!({"someone": true}));
}

#[test]
fn the_picture_names_the_country_and_no_town() {
    let told = picture(&json!({"zone": "Asia/Ho_Chi_Minh"}));
    assert_eq!(told, json!({"country": "Vietnam"}).to_string());
    assert_eq!(picture(&json!({"zone": "Etc/UTC"})), "{}");
}

#[test]
fn the_picture_keeps_a_laugh_heard_in_the_last_minute_and_the_music_playing() {
    let world = json!({"people_in_view": 1, "heard": {"laughed_ms_ago": 2000}});
    let told: serde_json::Value = serde_json::from_str(&picture(&world)).unwrap();
    assert_eq!(told["heard"]["laughed_ms_ago"], 2000);
    // Music playing in the room (contract 0.102) comes the same way.
    let world = json!({"people_in_view": 1, "heard": {
        "music_playing_s": 34,
        "music_style_guess_best_first": ["jazz", "classical", "rock", "hip_hop"],
    }});
    let told: serde_json::Value = serde_json::from_str(&picture(&world)).unwrap();
    assert_eq!(told["heard"], world["heard"]);
    // How long since anyone spoke, and what is new, are in the moment too (contract 0.90).
    let spoke = json!({"heard": {"spoke_ms_ago": 90_000}, "news": "someone laughed just now"});
    let told: serde_json::Value = serde_json::from_str(&picture(&spoke)).unwrap();
    assert_eq!(told, spoke);
    // Music that has stopped is for the question that waits for it alone (contract 0.471).
    let over = json!({"people_in_view": 1, "heard": {"music_stopped_ms_ago": 10_800_000}});
    assert!(!picture(&over).contains("heard"), "{}", picture(&over));
    // Nothing heard: `world/state` leaves `heard` out, and so does the picture.
    let quiet: serde_json::Value =
        serde_json::from_str(&picture(&json!({"people_in_view": 1}))).unwrap();
    assert!(quiet.get("heard").is_none());
}

/// A hand raised to the lamp shows in the picture the same way (`world/state`'s `seen`).
#[test]
fn the_picture_keeps_a_hand_raised_in_the_last_minute() {
    let world = json!({"people_in_view": 1, "seen": {"raised_hand_ms_ago": 1500}});
    let told: serde_json::Value = serde_json::from_str(&picture(&world)).unwrap();
    assert_eq!(told["seen"]["raised_hand_ms_ago"], 1500);
    let none: serde_json::Value =
        serde_json::from_str(&picture(&json!({"people_in_view": 1}))).unwrap();
    assert!(none.get("seen").is_none());
}

fn awake() -> View {
    View {
        awake: true,
        people: 1,
        conversation_open: false,
        picture: "{\"people_in_view\":1}".into(),
        now: Default::default(),
        time: "09:32 on Tuesday".into(),
        due: vec!["- 09:30 mon-fri: coffee".into()],
        ..View::default()
    }
}

/// The same without a talk: then its head may go to a thing ([`View::has_its_head`]).
fn turned_to_it() -> View {
    View {
        faced: true,
        ..awake()
    }
}

/// The same with a hand on it: it is asked what it wants to do, and there is no talk.
fn a_hand_on_it() -> View {
    View {
        world: json!({"signals": {"head": {"hand": true}}}),
        ..turned_to_it()
    }
}

/// The same with somebody turned to it: it is asked at every step what it wants to do ([`crate::weigh`]).
fn beside() -> View {
    View {
        faced: true,
        conversation_open: true,
        ..awake()
    }
}

/// A line heard, `line-3`: told in the next step, starting none.
fn heard(words: &str) -> Fresh {
    Fresh {
        lines: vec![format!("\"{words}\"")],
        line_ids: vec!["line-3".into()],
        worded: true,
        ..Fresh::default()
    }
}

/// A line heard and the world's event for it (a call, `ref` the line): a step at once.
fn called(words: &str) -> Fresh {
    Fresh {
        events: vec!["called (line-3)".into()],
        cause_id: Some("line-3".into()),
        ..heard(words)
    }
}

/// A heard line with its words as the moments after it tell them.
fn worded(at_us: u64, words: &str) -> Fresh {
    Fresh {
        heard: vec![crate::stream::Heard {
            at_us,
            line: format!("line-{at_us}"),
            read: words.into(),
            text: words.into(),
            to_lamp: None,
        }],
        line_ids: vec![format!("line-{at_us}")],
        ..heard(words)
    }
}

/// The same with the word on whom it was for: somebody else there.
fn judged(at_us: u64, words: &str) -> Fresh {
    let not_for_it = pai_msgs::Called {
        open: false,
        why: None,
    };
    Fresh {
        called: vec![(format!("line-{at_us}"), not_for_it)],
        ..worded(at_us, words)
    }
}

/// "Hey Helen" was "Hey Lamp", written down wrong: the mind says so with its verdict, and from then on the
/// line has the lamp's name wherever the stream tells it. Said of no line, the words stay as they are, and so
/// does a line that was written right.
#[tokio::test]
async fn a_line_that_opens_with_its_own_name_is_told_with_it() {
    const HELEN: &str = "Hey Helen, what does Helen want?";
    const LAMP: &str = "Hey Lamp, what does Helen want?";
    for (words, named, is) in [
        (HELEN, true, LAMP),
        (HELEN, false, HELEN),
        (LAMP, true, LAMP),
    ] {
        let model = Scripted::new(vec![Turn::says(&[RECORD]), Turn::says(&[RECORD])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut first = worded(1_000_000, words);
        let id = first.line_ids[0].clone();
        first.lines = vec![json!({"line": id, "words": words}).to_string()];
        first.events = vec![format!("called ({id})")];
        let verdict = json!({"line": id, "called": {"open": true, "why": "for_me"}, "waited_ms": 9,
            "at_us": 9, "settled": true, "name_confirmed": named});
        first.judged(serde_json::from_value(verdict).unwrap());
        stream.poll(1_000_000, &awake(), first);
        until_said(&mut stream, 2_000_000, &awake()).await;
        stream.poll(3_000_000, &awake(), called("and now?"));
        until_said(&mut stream, 4_000_000, &awake()).await;
        let asked = model.asked();
        assert_eq!(asked.len(), 2);
        for ask in &asked {
            let told = json!(ask.messages).to_string();
            let has = [HELEN, LAMP].map(|line| told.contains(line));
            assert_eq!(has, [is == HELEN, is == LAMP], "{told}");
        }
    }
}

/// What the stream is told of what has happened, whole: each entry of its history, then the last
/// moment asked.
fn all_told(stream: &Stream, model: &Scripted) -> String {
    let mut told: Vec<String> = (stream.history().into_iter())
        .map(|(words, _)| words)
        .collect();
    told.push(model.asked().last().unwrap().words.clone());
    told.join("\n")
}

/// Waits `ms`, by at least half as many turns of the runtime's clock. In one sleep of 20 ms a busy machine may stand still for longer than that:
/// then it and the scripted model's own timers are due in the same turn, chance says which goes first, and the answer isn't there yet. A dozen of
/// these tests were red by turns that way, each time others (29 Dec, #13122). Turn by turn everything that is due has gone before.
async fn let_pass(ms: u64) {
    for _ in 0..ms.div_ceil(2) {
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// Polls every 5 ms at `now_us` until the stream says something, or ten seconds pass.
async fn until_said(stream: &mut Stream, now_us: u64, view: &View) -> Vec<Out> {
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(10) {
        let out = stream.poll(now_us, view, Fresh::default());
        if !out.is_empty() {
            return out;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    Vec::new()
}

/// A line that its better words show was for somebody else is told so from then on, whatever its first words were taken for. A verdict
/// that only says that the second reading was had changes nothing.
#[tokio::test]
async fn a_verdict_its_better_words_corrected_is_the_lines_from_then_on() {
    for (second, theirs) in [
        (json!({"open": false}), false),
        (json!({"open": true, "why": "for_me"}), true),
    ] {
        let model = Scripted::new(vec![Turn::says(&[RECORD]); 4]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut first = worded(1_000_000, "put it over there");
        let id = first.line_ids[0].clone();
        let verdict = |called: &serde_json::Value, more: serde_json::Value| {
            let mut verdict =
                json!({"line": id, "called": called, "waited_ms": 9, "at_us": 9, "settled": true});
            verdict
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            serde_json::from_value::<pai_msgs::CallVerdict>(verdict).unwrap()
        };
        first.judged(verdict(&json!({"open": true, "why": "for_me"}), json!({})));
        stream.poll(1_000_000, &awake(), first);
        until_said(&mut stream, 2_000_000, &awake()).await;
        let mut corrected = Fresh::default();
        let to = match theirs {
            true => json!({"again": "had"}),
            false => json!({"again": "had", "said_to": "person"}),
        };
        corrected.judged(verdict(&second, to));
        stream.poll(3_000_000, &awake(), corrected);
        until_said(&mut stream, 4_000_000, &awake()).await;
        until_said(&mut stream, 5_000_000, &awake()).await;
        let told = json!(model.asked().last().unwrap().messages).to_string();
        assert_eq!(told.contains("they said to you: "), theirs, "{told}");
        assert!(told.contains("put it over there"), "{told}");
    }
}

/// What came of a moment it chose to keep is told to the stream itself (contract 0.116).
#[tokio::test]
async fn the_stream_is_told_what_came_of_a_moment_it_kept() {
    let model = Scripted::new(vec![Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let view = View {
        kept: vec!["9 s ago: \"a cake\" (kept with its picture, taken 1 s before)".into()],
        kept_since_us: Some(1),
        ..awake()
    };
    stream.poll(1_000, &view, Fresh::default());
    until_said(&mut stream, 2_000, &view).await;
    assert!(model.asked()[0].words.contains(
        "Moments you chose to keep for good, oldest first:\n  - 9 s ago: \"a cake\" (kept with \
         its picture, taken 1 s before)\n"
    ));
}

/// That its body doesn't work stands in each moment for as long as it is so and in none after it, which is why it has
/// no place on the page of what was (`page.md`): there it stood as true for seven hours (28 Dec).
#[tokio::test]
async fn a_part_that_does_not_work_stands_in_the_moment_for_as_long_as_it_is_so() {
    let broken =
        json!([{"part": "body", "level": "error", "says": "no motors", "since_us": 1_000_000}]);
    for (unwell, told) in [(broken, true), (json!([]), false)] {
        let model = Scripted::new(vec![Turn::says(&[RECORD])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let world = json!({"self": {"unwell": unwell}});
        let view = View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        };
        stream.poll(61_000_000, &view, Fresh::default());
        until_said(&mut stream, 62_000_000, &view).await;
        let moment = json!(model.asked()[0].messages.last().unwrap()).to_string();
        assert_eq!(
            moment.contains("Not working in you now: body, for 1 min"),
            told,
            "{moment}"
        );
    }
}

/// What was asked of the lamp from then on stands last in the moment, while it holds, and is not in
/// what the stream keeps of a moment gone by: taken back, or over by the clock, it is nowhere.
#[tokio::test]
async fn what_was_asked_of_it_stands_in_the_moment_while_it_holds() {
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 3]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let holds = "What somebody here asked of you, and it holds: Speak only when asked.";
    let view = View {
        asked: vec![holds.into()],
        ..awake()
    };
    stream.poll(1_000, &view, Fresh::default());
    until_said(&mut stream, 2_000, &view).await;
    let words = model.asked()[0].words.clone();
    let last = format!("{holds} {}", crate::day::GO_BY_IT);
    assert!(words.trim_end().ends_with(&last), "{words}");
    // The step under way began while it held; the one after it finds it gone.
    until_said(&mut stream, 3_000, &awake()).await;
    until_said(&mut stream, 4_000, &awake()).await;
    let next = format!("{:?}", model.asked()[2].messages);
    assert!(!next.contains("it holds"), "{next}");
}

#[tokio::test]
async fn a_step_is_published_and_kept_as_one_line() {
    let model = Scripted::new(vec![Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    // The first look awake steps on the clock.
    assert!(stream.poll(1_000, &awake(), Fresh::default()).is_empty());
    assert!(stream.stepping());
    let out = until_said(&mut stream, 2_000, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!(
        (
            step.id.as_str(),
            step.cause,
            step.at_us,
            step.cause_id.as_deref()
        ),
        ("1", Cause::Clock, 1_000, None)
    );
    assert_eq!(step.actions.len(), 2);
    let asked = model.asked();
    assert_eq!(asked[0].system, "opening");
    assert!(
        asked[0]
            .words
            .contains("It is 09:32 on Tuesday.\nA routine due now, from their page: - 09:30 mon-fri: coffee\nThe picture: {\"people_in_view\":1}")
    );
    // The history holds when it was and its record, without the picture; the next step is sent when.
    let history = stream.history();
    let when = "At 09:32 on Tuesday: nothing new.";
    assert_eq!(history, [(when.to_owned(), RECORD.to_owned())]);
    let next = stream.conversation().ask(&history, "now");
    assert_eq!(next.messages.len(), 3);
    let last = next.messages[1]["content"].as_str().unwrap();
    assert!(last.starts_with(when), "{last}");
    assert_eq!(next.messages[2]["content"], "now");
}

/// A step in flight is never cut by a new moment (#12464 c7972389981): a line heard meanwhile
/// waits for the clock's next step, and an event meanwhile starts the next step as soon as this
/// one ends.
#[tokio::test]
async fn a_new_moment_never_cuts_a_step_and_waits_for_the_next() {
    // Long beside the waits below, also on a busy machine: with 300 ms it was over before the lines were.
    let slow = Turn::says(&["seeing: a desk\n", "thought: x\n", "actions:\n"])
        .every(Duration::from_millis(400));
    let model = Scripted::new(vec![
        slow.clone(),
        slow,
        Turn::says(&[RECORD]),
        Turn::says(&[RECORD]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000, &awake(), Fresh::default());
    tokio::time::sleep(Duration::from_millis(120)).await;
    // A line every few tens of ms, as an office's: none cuts the step.
    for n in 0..5 {
        assert_eq!(
            stream.poll(2_000 + n, &awake(), worded(2_000 + n, "mm")),
            [],
            "line {n}"
        );
        let_pass(20).await;
    }
    let out = until_said(&mut stream, 3_000, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!((step.id.as_str(), step.cause), ("1", Cause::Clock));
    // The lines start no step of their own: the next starts as this one ends, and carries them.
    assert!(stream.stepping());
    tokio::time::sleep(Duration::from_millis(120)).await;
    // An event mid-step doesn't cut it either: the step after it is the event's. Nor do words with it that nobody said to the lamp.
    let comes = Fresh {
        events: vec!["arrived (track-1)".into()],
        cause_id: Some("track-1".into()),
        ..heard("lamp?")
    };
    assert!(stream.poll(3_001, &awake(), comes).is_empty());
    let out = until_said(&mut stream, 3_002, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!((step.id.as_str(), step.cause), ("2", Cause::Clock));
    assert!(stream.stepping(), "the event's step starts at once");
    let out = until_said(&mut stream, 3_003, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!((step.id.as_str(), step.cause), ("3", Cause::Change));
    assert_eq!(step.cause_id.as_deref(), Some("track-1"));
    let asked = model.asked();
    assert!(asked.len() >= 3);
    assert_eq!(
        asked[1].words.matches("\"mm\"").count(),
        5,
        "{}",
        asked[1].words
    );
    assert!(asked[2].words.contains("\"lamp?\"") && !asked[2].words.contains("\"mm\""));
    // Every step whole, each its own exchange: the second rest heard the five "mm"s, so it is
    // never folded into the first; the third is the event's.
    assert_eq!(stream.conversation().exchanges(), 3);
}

/// An entry of the history is an event, not a tick: a step to which nothing new came and which does
/// what the one before did is that entry going on, an act as a rest. What came of an act is told once,
/// in the entry after it (the product owner, 24 Dec, #12831 c8029674363).
#[tokio::test]
async fn an_entry_is_kept_for_what_happens_and_not_for_a_step() {
    use crate::stream::{Did, Said};
    let asks = |thought: &str| {
        Turn::says(&[&format!(
            "seeing: a desk\nthought: {thought}\nactions:\n- talk: ask about the trip\n"
        )])
    };
    let rests = "seeing: a desk\nthought: he works\nactions: none\n";
    let mut turns: Vec<Turn> = (0..4).map(|n| asks(&format!("I can ask, {n}"))).collect();
    turns.extend((0..4).map(|_| Turn::says(&[rests])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    // Four steps that ask the same, nothing new between: one entry, with the newest record.
    stream.poll(1_000_000, &awake(), Fresh::default());
    for at in 2..=4 {
        until_said(&mut stream, at * 1_000_000, &awake()).await;
    }
    // The question said and an ask of it refused twice, while the fourth runs.
    let asked = |went: &str| Did {
        at_us: 4_100_000,
        ask: "1-0".into(),
        what: "say".into(),
        went: went.into(),
    };
    let came = Fresh {
        said: vec![Said {
            answers: None,
            at_us: 4_050_000,
            text: "How was your trip?".into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: false,
        }],
        did: vec![
            asked("dropped, on_a_call, your ask"),
            asked("dropped, on_a_call, your ask"),
        ],
        ..Fresh::default()
    };
    stream.poll(4_200_000, &awake(), came);
    until_said(&mut stream, 5_000_000, &awake()).await;
    let history = stream.history();
    assert_eq!(history.len(), 1, "{history:?}");
    assert_eq!(
        history[0].0,
        "At 09:32 on Tuesday, 4 moments alike: nothing new."
    );
    assert!(history[0].1.contains("I can ask, 3"), "{history:?}");
    // What came of it is new to the step after, and in its entry from then on.
    let_pass(20).await;
    let words = model.asked()[4].words.clone();
    assert!(
        words.contains(
            "What has happened since, oldest first:\n  \
             - 0 s ago, you said: \"How was your trip?\"\n  \
             - 0 s ago, your act: talk ask about the trip (dropped, on a call, your ask, 2 times \
             in a row)\n"
        ),
        "{words}"
    );
    stream.poll(5_500_000, &awake(), worded(5_500_000, "I need to focus"));
    until_said(&mut stream, 6_000_000, &awake()).await;
    until_said(&mut stream, 7_000_000, &awake()).await;
    until_said(&mut stream, 8_000_000, &awake()).await;
    let history = stream.history();
    let words: Vec<&str> = history.iter().map(|(words, _)| words.as_str()).collect();
    assert_eq!(
        words,
        [
            "At 09:32 on Tuesday, 4 moments alike: nothing new.",
            "At 09:32 on Tuesday:\n  - you said: \"How was your trip?\"\n  - your act: talk ask \
             about the trip (dropped, on a call, your ask, 2 times in a row)",
            "At 09:32 on Tuesday:\n  - they said: \"I need to focus\"\n  - then nothing new for 2 moments",
        ]
    );
    let_pass(20).await;
    // The step is sent them all, and what they hold isn't told again in its moment.
    let last = model.asked().last().unwrap().clone();
    // The opening, what is past, the newest entry and the moment, with no record among them.
    assert_eq!(last.messages.len(), 4);
    assert!(!json!(last.messages).to_string().contains("I can ask"));
    assert!(!last.words.contains("What has happened"), "{}", last.words);
}

/// A lamp that says its question again and again, with nobody saying anything, is one entry, and the
/// question is in it once with all it came to: its own words and the end of its own ask are no news
/// (BUILD THIS on #12831; core-loop-m2's count, c8031143203). Somebody's word is, and so are words a
/// skill had it say.
#[tokio::test]
async fn a_question_asked_again_and_again_is_one_entry_and_told_once() {
    use crate::stream::{Did, Said};
    let asks = "seeing: a desk\nthought: the recipe\nactions:\n- talk: ask about the recipe\n";
    let model = Scripted::new((0..12).map(|_| Turn::says(&[asks])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &awake(), worded(1_000_000, "I need to focus"));
    // As the voice tells it (`say.rs`, `spoken_line`): what a step asks to say is a skill's line, by the
    // name `pai-mind` asks under.
    let came = |at_us: u64, step: u64, app: &str| {
        let line = json!({"text": "What was that recipe?", "by": "skill", "source": "exact",
            "app": app, "cut": false});
        let went = if step.is_multiple_of(2) {
            "dropped, busy, your ask"
        } else {
            "did, your ask"
        };
        Fresh {
            said: vec![Said::told(&serde_json::from_value(line).unwrap(), at_us)],
            did: vec![Did {
                at_us: at_us + 1,
                ask: format!("{step}-0"),
                what: "talk".into(),
                went: went.into(),
            }],
            ..Fresh::default()
        }
    };
    for step in 1..=5 {
        let at = (step + 1) * 1_000_000;
        until_said(&mut stream, at, &awake()).await;
        stream.poll(at + 10, &awake(), came(at + 10, step, "mind"));
    }
    until_said(&mut stream, 7_000_000, &awake()).await;
    let words = |stream: &Stream| -> Vec<String> {
        stream
            .history()
            .into_iter()
            .map(|(words, _)| words)
            .collect()
    };
    let first = "At 09:32 on Tuesday:\n  - they said: \"I need to focus\"\n  \
        - you said: \"What was that recipe?\" (4 times in a row)\n  - your act: talk ask about the \
        recipe (did, your ask, 2 times in a row; dropped, busy, your ask, 2 times in a row)";
    assert_eq!(words(&stream), [first]);
    // Somebody's word is news, and what a skill had it say too: each is an entry of its own.
    stream.poll(7_500_000, &awake(), worded(7_500_000, "not now"));
    until_said(&mut stream, 8_000_000, &awake()).await;
    until_said(&mut stream, 9_000_000, &awake()).await;
    assert_eq!(words(&stream).len(), 2, "{:?}", words(&stream));
    stream.poll(9_000_010, &awake(), came(9_000_010, 99, "kitchen"));
    until_said(&mut stream, 10_000_000, &awake()).await;
    until_said(&mut stream, 11_000_000, &awake()).await;
    assert_eq!(words(&stream).len(), 3, "{:?}", words(&stream));
}

/// The model writes again what it sees it wrote, a quiet step or an act alike (855 steps with one thought
/// in an hour alone; then one act in 73 of 90; 25 Dec, #12964). So a step is sent none of its earlier
/// records: what came, what it did with how it ended, and its last step's notes, once.
#[tokio::test]
async fn a_step_is_sent_what_it_did_and_none_of_its_own_records() {
    let acts = |thought: &str, notes: &str| {
        format!("seeing: a desk\nthought: {thought}\nmy notes: {notes}\nactions:\n- act: shift\n")
    };
    let first = acts("so stiff, I move", "the \"red\" box");
    let second = acts("still stiff", "the plant");
    let rests = "seeing: a desk\nthought: he is gone\nmy notes: the cup\nactions: none\n";
    let turns = [first.as_str(), second.as_str(), rests, RECORD];
    let model = Scripted::new(turns.map(|said| Turn::says(&[said])).to_vec());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let knock = Fresh {
        events: vec!["sudden_sound".into()],
        ..Fresh::default()
    };
    stream.poll(1_000_000, &awake(), knock);
    for at in 2..=4 {
        until_said(&mut stream, at * 1_000_000, &awake()).await;
        let did = crate::stream::Did {
            at_us: at * 1_000_000 + 1,
            ask: format!("{}-0", at - 1),
            what: "shift".into(),
            went: "did, your ask".into(),
        };
        let came = Fresh {
            did: if at < 4 { vec![did] } else { Vec::new() },
            ..Fresh::default()
        };
        stream.poll(at * 1_000_000 + 2, &awake(), came);
    }
    let_pass(20).await;
    let asked = model.asked();
    let sent = |at: usize| json!(asked[at].messages[1..]).to_string();
    assert!(sent(1).contains("Your notes from your last step: \\\"the 'red' box\\\""));
    let last = sent(3);
    for wrote in [
        "assistant",
        "stiff",
        "he is gone",
        "red",
        "the plant",
        "actions:",
    ] {
        assert!(!last.contains(wrote), "{wrote}: {last}");
    }
    assert_eq!(last.matches("Your notes from your last step").count(), 1);
    for told in ["the cup", "sudden_sound", "your act: act shift"] {
        assert!(last.contains(told), "{told}: {last}");
    }
}

/// Memory's pages that come later go into the opening in place: the history stays.
#[tokio::test]
async fn a_later_opening_takes_the_place_of_the_first_and_the_history_stays() {
    let model = Scripted::new(vec![Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000, &awake(), heard("good morning"));
    let out = until_said(&mut stream, 2_000, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Step(..)]), "{out:?}");
    stream.set_opening("opening with yesterday's page".into());
    let next = stream.conversation().ask(&stream.history(), "now");
    assert_eq!(next.messages[0]["content"], "opening with yesterday's page");
    assert_eq!(stream.conversation().exchanges(), 1);
    assert_eq!(next.messages.len(), 3);
}

/// After memory forgot, the conversation starts afresh: the step under way is cut, the history
/// and what waited go, and the next step is asked on the new opening alone.
#[tokio::test]
async fn a_forget_starts_the_conversation_afresh_on_the_new_opening() {
    let model = Scripted::new(vec![
        Turn::says(&[RECORD]),
        Turn::says(&["x"]).ending(End::Hang),
        Turn::says(&[RECORD]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening with her page".into());
    stream.poll(1_000, &awake(), heard("I'm Lan"));
    let out = until_said(&mut stream, 2_000, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Step(..)]), "{out:?}");
    assert_eq!(stream.conversation().exchanges(), 1);
    // A second step runs, with a line waiting, when the forget comes.
    stream.poll(3_000, &awake(), called("remember this"));
    let_pass(20).await;
    let _ = stream.poll(3_500, &awake(), heard("and this"));
    let cut = stream.afresh("opening".into());
    assert!(matches!(cut, Some(Out::Cut(_))), "{cut:?}");
    assert_eq!(stream.conversation().exchanges(), 0);
    assert!(stream.conversation().summary().is_none());
    let next = stream.conversation().ask(&stream.history(), "now");
    assert_eq!(next.messages[0]["content"], "opening");
    assert_eq!(next.messages.len(), 2);
    // Nothing told before the forget reaches the next step.
    stream.poll(60_000_000, &awake(), Fresh::default());
    let out = until_said(&mut stream, 60_000_001, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Step(..)]), "{out:?}");
    let last = model.asked().last().unwrap().words.clone();
    for said in ["Lan", "remember this", "and this", "with her page"] {
        assert!(!last.contains(said), "{said}: {last}");
    }
}

#[tokio::test]
async fn a_failed_or_refused_answer_is_said_and_the_stream_goes_on() {
    let model = Scripted::new(vec![
        Turn::says(&["Sure, here you go."]),
        Turn::says(&["seeing: x"]).ending(End::Failed),
        Turn::says(&[]).ending(End::UsageLimit(1_794_873_600)),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(0, &awake(), Fresh::default());
    let out = until_said(&mut stream, 1, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Refused(1, _)]), "{out:?}");
    stream.poll(10_000_000, &awake(), Fresh::default());
    let out = until_said(&mut stream, 10_000_001, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Failed(2, _)]), "{out:?}");
    // The service's usage limit is told as the status it came with, and refuses no request.
    stream.poll(40_000_000, &awake(), Fresh::default());
    let out = until_said(&mut stream, 40_000_001, &awake()).await;
    let [Out::Failed(3, why)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!(why, "status 429: code=usage_limit");
    assert!(!crate::stream::refused(why));
}

#[test]
fn the_day_so_far_takes_the_place_of_the_older_exchanges() {
    let mut conversation = Conversation::new("opening".into());
    for n in 0..6 {
        let when = format!("23:5{n} on Monday");
        conversation.keep(Entry::new(n, &when, format!("answer {n}")), true);
    }
    let told: Vec<_> = (0..6)
        .map(|n| (format!("moment {n}"), format!("answer {n}")))
        .collect();
    let ask = conversation.summary_ask(&told[..2]);
    let words = ask.messages[1]["content"].as_str().unwrap();
    assert!(words.contains("moment 1") && !words.contains("moment 2"));
    conversation.swap("He came in at nine.".into(), 2, false);
    assert_eq!(conversation.exchanges(), 4);
    let ask = conversation.ask(&told[2..], "now");
    assert_eq!(
        ask.messages[0]["content"],
        "opening\n\nYour page of what was, from 23:50 on Monday to 23:51 on Monday:\nHe came in at nine."
    );
    assert_eq!(
        ask.messages[1]["content"],
        "Your time so far, oldest first:\nmoment 2\nmoment 3\nmoment 4"
    );
    assert_eq!(ask.messages[2]["content"], "moment 5");
    // The next summary starts from this one.
    assert!(
        conversation.summary_ask(&told[2..3]).messages[1]["content"]
            .as_str()
            .unwrap()
            .starts_with("Your page of what was, from 23:50 on Monday to 23:51 on Monday:\nHe came in at nine.\n\nmoment 2")
    );
    // It goes on over midnight from where it began.
    conversation.keep(Entry::new(6, "08:02 on Tuesday", "answer".into()), true);
    conversation.swap("He went to bed on Tuesday.".into(), 5, false);
    assert_eq!(
        conversation.ask(&[], "now").messages[0]["content"],
        "opening\n\nYour page of what was, from 23:50 on Monday to 08:02 on Tuesday:\nHe went to bed on Tuesday."
    );
}

/// What the page of the day took is told by the page alone, and what came since by its entry.
#[tokio::test]
async fn what_the_page_of_the_day_took_isnt_told_again() {
    let long = format!("{}\n{RECORD}", "x".repeat(6_000));
    let mut turns: Vec<Turn> = (0..5).map(|_| Turn::says(&[long.as_str()])).collect();
    turns.push(Turn::says(&["He worked all morning."]));
    turns.extend((0..4).map(|_| Turn::says(&[RECORD])));
    let mut stream = Stream::new(Scripted::new(turns), "opening".into());
    let mut said = Vec::new();
    let began = Instant::now();
    let mut n = 0;
    while !summarised(&said) && began.elapsed() < Duration::from_secs(3) {
        // Something is heard for each step, so each is an entry.
        let steps = said.len() as u64;
        let fresh = if n > steps {
            Fresh::default()
        } else {
            n += 1;
            worded(1_000 + n, &format!("line {n}."))
        };
        said.extend(stream.poll(1_000 + n, &awake(), fresh));
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert!(summarised(&said), "{said:?}");
    let history = stream.history();
    assert_eq!(history.len(), stream.conversation().exchanges());
    let moment = format!("{history:?}");
    assert!(!moment.contains("line 1."), "{moment}");
}

/// Past the page of the day: that the lamp spoke last is still told, though its line is in the page
/// alone, and what was withheld for a line from before a wake stays so, as that page has it now.
#[tokio::test]
async fn the_page_of_the_day_ends_neither_who_spoke_last_nor_what_is_withheld() {
    let long = |n: usize| {
        let thought = "x".repeat(6_000);
        format!("{thought}\nthought: y\nactions:\n- talk: ask {n}\n")
    };
    let mut turns: Vec<Turn> = (0..5).map(|n| Turn::says(&[&long(n)])).collect();
    turns.push(Turn::says(&["He worked all morning."]));
    turns.extend((0..4).map(|_| Turn::says(&[RECORD])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let care = Fresh {
        care: true,
        said: vec![crate::stream::Said {
            answers: None,
            at_us: 1,
            text: "I'm here with you".into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: false,
        }],
        ..Fresh::default()
    };
    stream.poll(1, &View::default(), care);
    let _ = stream.afresh("opening".into());
    let mut out = polled_until(&mut stream, summarised).await;
    let whole = |out: &[Out]| out.iter().any(|out| matches!(out, Out::Step(..)));
    out = [out, polled_until(&mut stream, whole).await].concat();
    assert!(!format!("{:?}", stream.history()).contains("I'm here"));
    assert!(
        (out.iter()).all(|out| match out {
            Out::Step(step, _) => step.withheld == Some(Withheld::Care),
            _ => true,
        }),
        "{out:?}"
    );
    let_pass(20).await;
    let words = model.asked().last().unwrap().words.clone();
    assert!(words.contains("You spoke last, 0 s ago"), "{words}");
    // Written of words that no record may have, the page stays with the thinking.
    assert!(stream.conversation().summary().is_some());
    assert_eq!(stream.noticed().page, None);
}

/// Once withheld, each page written from it is too; and a fresh conversation has none to tell.
#[test]
fn a_page_written_from_a_withheld_one_is_withheld() {
    let mut conversation = Conversation::new("opening".into());
    for n in 0..4 {
        conversation.keep(Entry::new(n, "23:50 on Monday", "answer".into()), true);
    }
    for (withheld, told) in [(false, false), (true, true), (false, true)] {
        conversation.swap("A page.".into(), 1, withheld);
        assert_eq!(conversation.page_withheld(), told);
    }
}

/// Polls at one instant until `done` holds of what was said, or 3 s pass; all that was said.
async fn polled_until(stream: &mut Stream, done: impl Fn(&[Out]) -> bool) -> Vec<Out> {
    let began = Instant::now();
    let mut said = Vec::new();
    while !done(&said) && began.elapsed() < Duration::from_secs(3) {
        said.extend(stream.poll(2, &awake(), Fresh::default()));
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    said
}

fn summarised(said: &[Out]) -> bool {
    said.iter().any(|out| matches!(out, Out::Summarised(_)))
}

/// Memory forgets between two looks of this program: what it knows of is the forget and not its last look, or the talk would hold every page from then on for one from before.
#[tokio::test]
async fn a_page_written_after_a_forget_is_told() {
    const S: u64 = 1_000_000;
    let long = |n: usize| {
        format!(
            "{}\nthought: y\nactions:\n- talk: ask {n}\n",
            "x".repeat(6_000)
        )
    };
    let mut turns: Vec<Turn> = (0..6).map(|n| Turn::says(&[&long(n)])).collect();
    turns.push(Turn::says(&["He worked all morning."]));
    turns.extend((0..9).map(|_| Turn::says(&[RECORD])));
    let mut stream = Stream::new(Scripted::new(turns), "opening".into());
    // The program looked last at 10 s, and memory forgot a moment later.
    stream.poll(10 * S, &awake(), Fresh::default());
    let_pass(30).await;
    let forgot_us = 10 * S + 200_000;
    let _ = stream.afresh("opening".into());
    let view = View {
        knows_us: forgot_us,
        ..awake()
    };
    let mut page = None;
    for n in 0..2_000 {
        stream.poll(11 * S + n * 2_000_000, &view, Fresh::default());
        page = stream.noticed().page;
        if page.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let told = page.unwrap().forgot_us;
    assert!(told >= Some(forgot_us), "{told:?}");
}

/// Past its size the history is summarised, and the summary is swapped in between two steps:
/// nonstop has no other quiet moment.
#[tokio::test]
async fn a_long_history_is_summarised_and_swapped_in_between_two_steps() {
    // Words before the record are passed over, and kept in the history whole.
    let long = |n: usize| {
        let thought = "x".repeat(6_000);
        format!("{thought}\nthought: y\nactions:\n- talk: ask {n}\n")
    };
    let steps = 5;
    let mut turns: Vec<Turn> = (0..steps).map(|n| Turn::says(&[&long(n)])).collect();
    turns.push(Turn::says(&["He worked all morning."]));
    turns.push(Turn::says(&[RECORD]));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), Fresh::default());
    let said = polled_until(&mut stream, summarised).await;
    // The fifth exchange took the history past its size: the summary was asked beside the
    // sixth step, and swapped in once it ended.
    let stepped = said
        .iter()
        .filter(|out| matches!(out, Out::Step(..)))
        .count();
    assert_eq!(stepped, steps + 1, "{said:?}");
    assert_eq!(said.last(), Some(&Out::Summarised(steps - KEEP_EXCHANGES)));
    assert_eq!(
        stream.conversation().summary(),
        Some("He worked all morning.")
    );
    // The talk is told that very page, with from when to when it is (contract 0.621), until a fresh conversation has none.
    let page = stream.noticed().page.unwrap();
    assert_eq!(page.text, "He worked all morning.");
    assert_eq!(page.from, "09:32 on Tuesday");
    assert_eq!(page.until, "09:32 on Tuesday");
    assert!(page.forgot_us.is_some());
    assert_eq!(stream.conversation().exchanges(), KEEP_EXCHANGES + 1);
    // The next step is asked with the day so far and the entries after it. (Five long ones are still
    // past the size, so a second summary is asked beside it.)
    let_pass(20).await;
    let asked = model.asked();
    let last = asked
        .iter()
        .rfind(|ask| ask.system.starts_with("opening"))
        .unwrap();
    assert!(last.system.ends_with(
        "Your page of what was, from 09:32 on Tuesday to 09:32 on Tuesday:\nHe worked all morning."
    ));
    let past = last.messages[1]["content"].as_str().unwrap();
    assert_eq!(past.matches("At 09:32").count(), KEEP_EXCHANGES, "{past}");
}

#[tokio::test]
async fn the_lamps_own_outcome_is_told_but_starts_and_cuts_no_step() {
    let slow = Turn::says(&["seeing: ", "a ", "desk"]).every(Duration::from_millis(100));
    let model = Scripted::new(vec![
        Turn::says(&[RECORD]),
        slow,
        Turn::says(&[RECORD]),
        Turn::says(&[RECORD]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), Fresh::default());
    until_said(&mut stream, 2, &awake()).await;
    let own = || Fresh {
        own: vec!["outcome (ask-1)".into()],
        ..Fresh::default()
    };
    // The second step runs; an outcome doesn't cut it.
    assert!(stream.stepping());
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(stream.poll(3, &awake(), own()).is_empty());
    let out = until_said(&mut stream, 4, &awake()).await;
    assert!(
        matches!(out.as_slice(), [Out::Refused(2, _)] | [Out::Step(..)]),
        "{out:?}"
    );
    // Nor does it make the next step a change: that one is the clock's, and tells it.
    let out = until_said(&mut stream, 5, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!((step.id.as_str(), step.cause), ("3", Cause::Clock));
    assert!(model.asked()[2].words.contains("outcome (ask-1)"));
}

#[test]
fn a_step_the_contract_refuses_never_goes_out() {
    // An answer longer than the contract's 480 bytes is cut on a character's edge.
    let long = format!("seeing: {}", "é".repeat(400));
    let record = record::parse(&long).unwrap();
    assert!(record.answers.seeing.len() <= 480);
    assert!(record.answers.check().is_ok());
    // An action's args past the contract's bounds refuse the record.
    let args: serde_json::Map<String, serde_json::Value> =
        (0..9).map(|n| (format!("a{n}"), json!(n))).collect();
    let many = format!(
        "thought: x\nactions:\n- body: glance {}",
        serde_json::Value::Object(args)
    );
    assert!(record::parse(&many).is_err());
}

/// Awake is a world to think about, and online: mute, the slide, quiet hours and the gate's holds
/// only close the lamp's ears, eyes or speech, and never stop its thinking. A muted lamp with
/// someone at it keeps stepping, and its picture keeps going to the model (the PM's ruling on
/// Reviewer 1's HOLD, c7975499673).
#[test]
fn awake_is_a_world_and_online() {
    let world = json!({"muted": false, "quiet_hours": false, "privacy": "open", "hold": []});
    assert!(awake_for(Some(&world), None));
    assert!(awake_for(Some(&world), Some(true)));
    assert!(!awake_for(None, None));
    assert!(!awake_for(Some(&world), Some(false)));
    for (field, value) in [
        ("muted", json!(true)),
        ("quiet_hours", json!(true)),
        ("privacy", json!("closed")),
        ("privacy", json!("unknown")),
        ("hold", json!([{"scope": "own", "why": "asleep"}])),
    ] {
        let mut held = world.clone();
        held[field] = value;
        assert!(awake_for(Some(&held), None), "{field}");
    }
}

/// After failed steps the way is known to be open again when the talk's model has just answered:
/// the next step starts then, one for each answer, and a failure after it waits as before.
#[tokio::test]
async fn a_talk_answered_after_failed_steps_starts_the_next_at_once() {
    let failed = || Turn::says(&["x"]).ending(End::Failed);
    let mut turns: Vec<Turn> = (0..5).map(|_| failed()).collect();
    turns.push(Turn::says(&[RECORD]));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let answered = || Fresh {
        model_answered: true,
        ..Fresh::default()
    };
    let mut now = 1;
    // Three failures: the next would wait 20 s.
    for wait in [5, 10, 20] {
        stream.poll(now, &awake(), Fresh::default());
        assert!(stream.stepping());
        until_said(&mut stream, now + 1, &awake()).await;
        now += wait * 1_000_000 + 1;
    }
    now -= 19_000_000;
    stream.poll(now, &awake(), Fresh::default());
    assert!(!stream.stepping());
    // Answered: tried at once. It fails, and the same answer starts no other.
    stream.poll(now, &awake(), answered());
    assert!(stream.stepping());
    until_said(&mut stream, now + 1, &awake()).await;
    stream.poll(now + 39_000_000, &awake(), Fresh::default());
    assert!(!stream.stepping());
    // Answered while a step was on its way to fail: the next follows it.
    now += 40_000_002;
    stream.poll(now, &awake(), Fresh::default());
    assert!(stream.stepping());
    stream.poll(now + 1, &awake(), answered());
    let out = until_said(&mut stream, now + 2, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Failed(5, _)]), "{out:?}");
    assert!(stream.stepping());
    let out = until_said(&mut stream, now + 3, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Step(..)]), "{out:?}");
}

/// Nonstop: while awake the next step starts as soon as the last ends, with no event and no
/// clock (the product owner's word, #12464 c7973776660). A failure waits, doubling.
#[tokio::test]
async fn nonstop_steps_back_to_back_and_a_failure_waits() {
    let model = Scripted::new(vec![
        Turn::says(&[RECORD]),
        Turn::says(&[RECORD]),
        Turn::says(&["x"]).ending(End::Failed),
        Turn::says(&["x"]).ending(End::Failed),
        Turn::says(&[RECORD]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), Fresh::default());
    // The same instant on the clock: each step starts as the last ends.
    for id in ["1", "2"] {
        let out = until_said(&mut stream, 2, &awake()).await;
        assert!(
            matches!(out.as_slice(), [Out::Step(step, _)] if step.id == id),
            "{out:?}"
        );
        assert!(stream.stepping(), "the next starts at once after {id}");
    }
    let out = until_said(&mut stream, 2, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Failed(3, _)]), "{out:?}");
    // The first failure waits 5 s, the next 10 s.
    assert!(!stream.stepping());
    assert!(
        stream
            .poll(4_999_999, &awake(), Fresh::default())
            .is_empty()
    );
    assert!(!stream.stepping());
    stream.poll(5_000_002, &awake(), Fresh::default());
    assert!(stream.stepping());
    let out = until_said(&mut stream, 5_000_003, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Failed(4, _)]), "{out:?}");
    assert!(
        stream
            .poll(15_000_000, &awake(), Fresh::default())
            .is_empty()
    );
    assert!(!stream.stepping());
    stream.poll(15_000_004, &awake(), Fresh::default());
    assert!(stream.stepping());
    let out = until_said(&mut stream, 15_000_005, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Step(step, _)] if step.id == "5"));
    assert!(stream.stepping(), "through again: back to back");
    assert_eq!(crate::stream::failed_wait(1), Duration::from_secs(5));
    assert_eq!(crate::stream::failed_wait(3), Duration::from_secs(20));
    assert_eq!(crate::stream::failed_wait(9), Duration::from_secs(60));
}

/// Rests are kept in the history, a run of them folded into one exchange with its count and the
/// newest record (tests-9674, #12464 c7983432178: kept as a count alone, the model saw only
/// actions and copied them). 300 quiet steps back to back stay under 2,000 characters and ask no
/// summary, and an arrival in the middle keeps its own exchange between the two runs.
#[tokio::test]
async fn three_hundred_quiet_steps_fold_into_two_exchanges_around_the_arrival() {
    let rest = "seeing: an empty desk\nthought: nothing new\nactions: none\n";
    let mut turns: Vec<Turn> = (0..150).map(|_| Turn::says(&[rest])).collect();
    turns.push(Turn::says(&[RECORD]));
    turns.extend((0..150).map(|_| Turn::says(&[rest])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let arrival = Fresh {
        events: vec!["arrived (track-1)".into()],
        new: true,
        cause_id: Some("track-1".into()),
        ..Fresh::default()
    };
    let mut steps = 0;
    let began = Instant::now();
    while steps < 301 && began.elapsed() < Duration::from_secs(20) {
        // The arrival comes while the 150th step runs, so the 151st, which acts, tells it.
        let sent = steps == 149 && stream.stepping();
        let fresh = if sent {
            arrival.clone()
        } else {
            Fresh::default()
        };
        for said in stream.poll(1 + steps as u64, &awake(), fresh) {
            match said {
                Out::Step(..) => steps += 1,
                Out::Summarised(_) => panic!("no summary for quiet steps"),
                other => panic!("{other:?}"),
            }
        }
        if sent {
            while steps == 149 {
                for said in stream.poll(1 + steps as u64, &awake(), Fresh::default()) {
                    assert!(matches!(said, Out::Step(..)), "{said:?}");
                    steps += 1;
                }
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    assert_eq!(steps, 301, "every step ended");
    assert_eq!(stream.conversation().exchanges(), 3);
    assert!(stream.chars() < 2_000, "{}", stream.chars());
    let kept = stream.history();
    // The first run of rests: its count, and the rest's own record, "actions: none".
    let quiet = "At 09:32 on Tuesday, 150 moments alike: nothing new, and you did nothing.";
    assert_eq!(kept[0].0, quiet);
    assert!(kept[0].1.contains("actions: none"), "{kept:?}");
    // The arrival, which acted, between the two runs.
    assert_eq!(kept[1].0, "At 09:32 on Tuesday:\n  - arrived (track-1)");
    assert_eq!(kept[2].0, quiet);
}

#[tokio::test]
async fn step_ids_carry_the_runs_mark() {
    let model = Scripted::new(vec![Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model, "opening".into()).marked("1766500000000");
    stream.poll(1, &awake(), Fresh::default());
    let out = until_said(&mut stream, 2, &awake()).await;
    assert!(
        matches!(out.as_slice(), [Out::Step(step, _)] if step.id == "1766500000000-1"),
        "{out:?}"
    );
}

const TALK: &str = "thought: answer\nactions:\n- talk: tell them the time\n";

async fn talk_step(text: &str, fresh: Fresh) -> Vec<Out> {
    let model = Scripted::new(vec![Turn::says(&[text])]);
    let mut stream = Stream::new(model, "opening".into());
    stream.poll(1, &awake(), fresh);
    until_said(&mut stream, 2, &awake()).await
}

/// The one step among `outs`, and how many of its actions were left to the talker.
fn step_of(outs: &[Out]) -> (&pai_msgs::ThoughtStep, usize) {
    match outs {
        [Out::TheTalkers(_, n), Out::Step(step, _)] => (step, *n),
        [Out::Step(step, _)] => (step, 0),
        _ => panic!("{outs:?}"),
    }
}

/// Words said to the lamp are the talker's alone (the product owner, 24 Dec): the step's talk that
/// answers them is not asked, whether the step says the line was for the lamp or `pai-call` does.
/// Its nod stays, a move of its own.
#[tokio::test]
async fn what_answers_a_line_said_to_the_lamp_is_left_to_the_talker() {
    use pai_msgs::{Called, CalledWhy};
    let acts = "actions:\n- body: nod\n- talk: tell them the time\n";
    let by_name = Fresh {
        called: vec![(
            "line-3".into(),
            Called {
                open: true,
                why: Some(CalledWhy::Name),
            },
        )],
        ..heard("what time is it?")
    };
    for (listening, fresh) in [
        ("for me: he asks the time", heard("what time is it?")),
        ("nothing", by_name),
    ] {
        let out = talk_step(&format!("listening: {listening}\n{acts}"), fresh).await;
        let (step, left) = step_of(&out);
        let kinds: Vec<_> = step.actions.iter().map(|act| act.kind).collect();
        assert_eq!(
            (kinds.as_slice(), left),
            (&[Kind::Act][..], 1),
            "{listening}"
        );
        assert_eq!(step.actions[0].answers, None);
    }
    // Beside a line for somebody else, or none, a talk is the lamp's own remark.
    for fresh in [heard("pass me that"), Fresh::default()] {
        let out = talk_step(&format!("listening: not for me: a talk\n{acts}"), fresh).await;
        let (step, left) = step_of(&out);
        assert_eq!(left, 0);
        assert_eq!(step.actions[0].kind, Kind::Talk);
        assert_eq!(step.actions[0].answers, None);
    }
}

/// A line is judged the lamp's only after the step that heard it. What the step would say goes out with that line,
/// so that whoever says it knows the talk has it by then. An idea beside no line names none.
#[tokio::test]
async fn what_it_would_say_names_the_line_it_came_from() {
    let says = "listening: he wants rhymes with lamp\nactions:\n- talk: clam, slam, ham\n";
    for line in [true, false] {
        let model = Scripted::new(vec![Turn::says(&[says])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let fresh = match line {
            true => heard("what rhymes with lamp?"),
            false => Fresh::default(),
        };
        let id = fresh.line_ids.first().cloned();
        stream.poll(1_000_000, &awake(), fresh);
        let out = until_said(&mut stream, 2_000_000, &awake()).await;
        let step = out.iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step),
            _ => None,
        });
        let actions = &step.expect("a step").actions;
        let named: Vec<_> = (actions.iter())
            .map(|action| action.args.get(pai_msgs::MindTalk::HEARD).cloned())
            .collect();
        assert_eq!(named, [id.map(|id| json!(id))], "{actions:?}");
    }
}

/// A step later the same line is still what it answers, in a moment that tells no new one. What it would
/// say names that line, so that whoever says it knows whether the talk has answered it. An idea of its own
/// names none.
#[tokio::test]
async fn a_step_that_still_answers_an_earlier_line_names_it() {
    for (listening, names) in [
        ("for me: he asks whether I like tea", true),
        ("nothing", false),
    ] {
        let says =
            format!("listening: {listening}\nactions:\n- talk: yes, I like tea\n- act: nod\n");
        let model = Scripted::new(vec![Turn::says(&[RECORD]), Turn::says(&[says.as_str()])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let fresh = Fresh {
            line_ids: vec!["line-1000000".into()],
            ..worded(1_000_000, "Do you like tea?")
        };
        stream.poll(1_000_000, &awake(), fresh);
        until_said(&mut stream, 2_000_000, &awake()).await;
        let out = until_said(&mut stream, 3_000_000, &awake()).await;
        let step = out.iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step),
            _ => None,
        });
        let actions = &step.expect("a second step").actions;
        let talk = actions.iter().find(|action| action.kind == Kind::Talk);
        let talk = talk.expect("its talk, left to whoever says it");
        assert_eq!(talk.answers, None);
        let named = talk.args.get(pai_msgs::MindTalk::HEARD);
        let line = json!("line-1000000");
        assert_eq!(named, names.then_some(&line), "{listening}");
        assert!(
            (actions.iter())
                .all(|one| one.kind == Kind::Talk
                    || !one.args.contains_key(pai_msgs::MindTalk::HEARD)),
            "{actions:?}"
        );
    }
}

/// What was left to the talker is told with why, as what is so to the next step and as what was from then on: its
/// record comes back without it, and with nothing said of it the model wishes it again. Why is what is known of
/// the line now, never the step's own "for me": whom it was for, and what the voice made of it.
#[tokio::test]
async fn what_was_left_to_the_talker_is_told_with_why() {
    use crate::stream::Became;
    use pai_msgs::{Called, CalledWhy};
    let judged = |open: bool| Called {
        open,
        why: open.then_some(CalledWhy::ForMe),
    };
    // What came of the line by the next step, and by the one after it.
    for (called, answered, now, was) in [
        (
            Some(true),
            Some(Became::Answered),
            "not said, your voice is answering them now",
            "not said, your voice answered them",
        ),
        (
            Some(true),
            Some(Became::Nothing),
            "not said, your voice is answering them now",
            "not said, and your voice said nothing to it",
        ),
        (
            Some(false),
            Some(Became::Stop),
            "not said: that wasn't said to you",
            "not said: they asked you to stop",
        ),
        (
            Some(true),
            None,
            "not said, your voice is answering them now",
            "not said, as that was your voice's to answer",
        ),
        (
            Some(false),
            None,
            "not said: that wasn't said to you",
            "not said: that wasn't said to you",
        ),
        (
            None,
            Some(Became::Answered),
            "not said: whether that was said to you isn't known yet",
            "not said, your voice answered them",
        ),
    ] {
        let turns = [
            "listening: for me: he asks the time\nactions:\n- body: nod\n- talk: tell him the time\n",
            RECORD,
            RECORD,
        ];
        let model = Scripted::new(turns.map(|said| Turn::says(&[said])).to_vec());
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut first = heard("what time is it?");
        let line = first.line_ids[0].clone();
        first
            .called
            .extend(called.map(|open| (line.clone(), judged(open))));
        stream.poll(1_000_000, &awake(), first);
        until_said(&mut stream, 2_000_000, &awake()).await;
        let later = Fresh {
            answered: answered.map(|became| (line, became)).into_iter().collect(),
            ..Fresh::default()
        };
        stream.poll(2_500_000, &awake(), later);
        until_said(&mut stream, 3_000_000, &awake()).await;
        let_pass(20).await;
        let asked = model.asked();
        let why = format!("your talk: tell him the time ({now})\n");
        assert!(asked[1].words.contains(&why), "{}", asked[1].words);
        // From then on its history has it, once, and the moment doesn't say it again.
        let (moment, history) = asked[2].messages[1..].split_last().unwrap();
        assert!(!json!(moment).to_string().contains("tell him the time"));
        let history = json!(history).to_string();
        let was = format!("your talk: tell him the time ({was})");
        assert_eq!(history.matches("tell him the time").count(), 1, "{history}");
        assert!(history.contains(&was), "{was}: {history}");
    }
    // A stop is said to the lamp, though it opens nothing (`call/verdict`).
    let mut stopped = Fresh::default();
    let stop = json!({"line": "line-3", "called": {"open": false}, "waited_ms": 9, "at_us": 9,
        "settled": true, "kind": "stop"});
    stopped.judged(serde_json::from_value(stop).unwrap());
    assert_eq!(stopped.answered, [("line-3".to_owned(), Became::Stop)]);
    let not_ours = json!({"line": "line-4", "called": {"open": false}, "waited_ms": 9, "at_us": 9,
        "settled": true});
    stopped.judged(serde_json::from_value(not_ours).unwrap());
    assert_eq!(stopped.answered.len(), 1);
}

/// The stream's history shows none of what was left to the talker: the model writes again what it
/// sees it wrote (core-loop-m2's count on #12831, 24 Dec).
#[tokio::test]
async fn what_was_left_to_the_talker_is_not_in_the_streams_history() {
    let model = Scripted::new(vec![
        Turn::says(&[
            "listening: for me: he asks the time\nactions:\n- body: nod\n- talk: tell him the time\n",
        ]),
        Turn::says(&[RECORD]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), heard("what time is it?"));
    until_said(&mut stream, 2, &awake()).await;
    stream.poll(10_000_000, &awake(), Fresh::default());
    until_said(&mut stream, 10_000_001, &awake()).await;
    // All but the opening, whose examples have a talk, and the moment itself, which says why.
    let asked = model.asked();
    let (_moment, history) = asked[1].messages[1..].split_last().unwrap();
    let told = json!(history).to_string();
    assert!(told.contains("At 09:32 on Tuesday"), "{told}");
    assert!(!told.contains("tell him the time"), "{told}");
}

#[test]
fn a_record_without_an_action_is_a_record_still() {
    for (text, left) in [
        (
            "thought: x\nactions:\n- body: nod\n- talk: hi",
            "thought: x\nactions:\n- body: nod",
        ),
        (
            "thought: x\nactions:\n- talk: hi\n",
            "thought: x\nactions: none",
        ),
        ("thought: x\nactions: talk: hi", "thought: x\nactions: none"),
    ] {
        let record = record::parse(text).unwrap();
        let talks: Vec<usize> = (record.actions.iter().zip(&record.lines))
            .filter(|(act, _)| act.kind == Kind::Talk)
            .map(|(_, line)| *line)
            .collect();
        let without = record::without(text, &talks);
        assert_eq!(without, left);
        assert!(record::parse(&without).is_ok());
    }
    // Nothing left out: the model's own words, byte for byte.
    assert_eq!(
        record::without("actions:\n- body: nod\n", &[]),
        "actions:\n- body: nod\n"
    );
}

/// Work a person asked for is the talker's to start. Work of its own idea is offered by a talk.
#[tokio::test]
async fn work_a_person_asked_for_is_left_to_the_talker() {
    let task = "listening: for me: x\nactions:\n- task: find a pancake recipe\n";
    let out = talk_step(task, heard("find me a pancake recipe")).await;
    let (step, left) = step_of(&out);
    assert_eq!((step.actions.len(), left), (0, 1));
    let task = "listening: nothing\nactions:\n- task: find a pancake recipe\n";
    let out = talk_step(task, Fresh::default()).await;
    let (step, left) = step_of(&out);
    assert_eq!((step.actions.len(), left), (1, 0));
    assert_eq!(step.actions[0].args["task"], "find a pancake recipe");
    assert_eq!(step.actions[0].answers, None);
}

/// A skill it asked for is told from the very next moment on: as asked for, as begun, once, and as
/// under way for as long as it is, in its own words. A person's is told by its name alone: what
/// they said stays on the lamp.
#[tokio::test]
async fn a_skill_it_asked_for_is_told_until_it_is_over() {
    let own = "seeing: a desk\nlistening: nothing\nactions:\n- task: be a storm {\"skill\": \"act-it-out\"}";
    let rest = "seeing: a desk\nlistening: nothing\nactions: none";
    let turns = [own, rest, rest, rest, rest].map(|said| Turn::says(&[said]));
    let model = Scripted::new(turns.to_vec());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let work = |status: &str| View {
        works: serde_json::from_value(json!({"store_id": "5".repeat(32), "since_us": 1, "tasks": [
            {"id": 1, "status": status, "ask": "1-0", "line_us": 2_000_000, "skill": "act-it-out",
                "goal": "be a storm"},
            {"id": 2, "status": status, "ask": "line-4-1", "line_us": 3_000_000, "cause": "line-4",
                "skill": "look-for-things", "person": "p-1", "goal": "find my secret letter"},
            {"id": 3, "status": status, "line_us": 1_000_000, "goal": "a poem for Ann"}]}))
        .unwrap(),
        ..awake()
    };
    stream.poll(1_000_000, &awake(), Fresh::default());
    let mut told = Vec::new();
    // Each poll takes the last step's answer and begins the next step at once.
    for (at_us, view) in [
        (2_000_000, awake()),
        (5_000_000, work("started")),
        (9_000_000, work("started")),
        (13_000_000, work("done")),
    ] {
        let_pass(20).await;
        stream.poll(at_us, &view, Fresh::default());
        let_pass(20).await;
        told.push(model.asked().last().unwrap().words.clone());
    }
    let asked = "Work of yours under way: be a storm (act-it-out, your own idea, asked for 0 s ago, not \
                 begun yet).\n";
    let began = "your act: task be a storm (began, act-it-out, your ask)";
    let going = |own: &str, theirs: &str| {
        format!(
            "Work of yours under way: be a storm (act-it-out, your own idea, requested {own} ago); \
             look-for-things (a person asked for it {theirs} ago).\n"
        )
    };
    let [first, second, third, over] = told.as_slice() else {
        panic!("{told:?}");
    };
    assert!(first.contains(asked), "{first}");
    assert!(second.contains(&format!("0 s ago, {began}\n")), "{second}");
    assert!(second.contains(&going("3 s", "2 s")), "{second}");
    // Told as new once: from then on it is in the history alone.
    assert!(!third.contains(began), "{third}");
    assert!(third.contains(&going("7 s", "6 s")), "{third}");
    assert!(!over.contains("under way"), "{over}");
    let history: String = stream.history().into_iter().map(|(told, _)| told).collect();
    assert_eq!(history.matches(began).count(), 1, "{history}");
    let all = told.concat() + &history;
    for theirs in ["letter", "poem", "p-1"] {
        assert!(!all.contains(theirs), "{all}");
    }
}

/// A new publisher that names no work for the ask cannot say how it ended.
#[tokio::test]
async fn a_skill_missing_after_a_restart_has_an_unknown_outcome() {
    let own = "seeing: a desk\nlistening: nothing\nactions:\n- task: be a storm {\"skill\": \"act-it-out\"}";
    for (since_us, waits, missing) in [
        (1_500_000, false, false),
        (2_500_000, false, true),
        // Its work waits its turn there: neither lost nor begun.
        (2_500_000, true, false),
    ] {
        let model = Scripted::new(
            [own, RECORD, RECORD]
                .map(|said| Turn::says(&[said]))
                .to_vec(),
        );
        let mut stream = Stream::new(model.clone(), "opening".into());
        stream.poll(1_000_000, &awake(), Fresh::default());
        let_pass(20).await;
        stream.poll(2_000_000, &awake(), Fresh::default());
        let_pass(20).await;
        let mut said = json!({"store_id": "5".repeat(32), "since_us": since_us, "tasks": []});
        if waits {
            said["tasks"] = json!([{"id": 3, "status": "started", "line_us": 7, "ask": "1-0",
                "skill": "act-it-out", "waits_for": "turn"}]);
        }
        let view = View {
            works: serde_json::from_value(said).unwrap(),
            ..awake()
        };
        stream.poll(3_000_000, &view, Fresh::default());
        let_pass(20).await;
        let asked = model.asked();
        // Still to be answered: the clock's next step waits for it.
        assert_eq!(asked.len(), if missing { 3 } else { 2 });
        if missing {
            let told = &asked[2].words;
            let unknown = "your act: task be a storm (outcome unknown after a restart, your ask)";
            assert!(told.contains(unknown), "{told}");
            assert!(!told.contains("not begun yet"), "{told}");
        }
    }
}

/// The clock's next step waits for the answer to an ask, so that it is told that the skill began, not
/// that it was only asked for. A change waits for nothing, nor does a stream that hears no
/// `pai-tasks`.
#[tokio::test]
async fn the_step_after_an_ask_begins_with_its_answer() {
    let own = "seeing: a desk\nlistening: nothing\nactions:\n- task: be a storm {\"skill\": \"act-it-out\"}";
    let with = |tasks: serde_json::Value| View {
        works: serde_json::from_value(
            json!({"store_id": "5".repeat(32), "since_us": 500_000, "tasks": tasks}),
        )
        .unwrap(),
        ..awake()
    };
    for (heard, change) in [(true, false), (true, true), (false, false)] {
        let turns = [own, RECORD].map(|said| Turn::says(&[said])).to_vec();
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let view = if heard { with(json!([])) } else { awake() };
        stream.poll(1_000_000, &view, Fresh::default());
        for at_us in [2_000_000, 3_000_000, 60_000_000] {
            let_pass(20).await;
            let fresh = if change {
                called("hello")
            } else {
                Fresh::default()
            };
            stream.poll(at_us, &view, fresh);
        }
        let_pass(20).await;
        let waits = heard && !change;
        assert_eq!(model.asked().len() == 1, waits, "{heard} {change}");
        if !waits {
            continue;
        }
        let began = with(json!([{"id": 1, "goal": "be a storm", "status": "started",
            "skill": "act-it-out", "ask": "1-0", "line_us": 2_000_000}]));
        stream.poll(60_050_000, &began, Fresh::default());
        let_pass(20).await;
        let told = &model.asked()[1].words;
        assert!(told.contains("(began, act-it-out, your ask)"), "{told}");
        assert!(!told.contains("not begun yet"), "{told}");
    }
}

/// One that never began is told with why, and no longer as under way. So is one that a forget let go.
#[tokio::test]
async fn a_skill_that_never_began_is_no_longer_told_as_asked_for() {
    let own = "seeing: a desk\nlistening: nothing\nactions:\n- task: be a storm {\"skill\": \"act-it-out\"}";
    for (forgot, refused) in [(false, false), (false, true), (true, false)] {
        let model = Scripted::new(
            [own, RECORD, RECORD]
                .map(|said| Turn::says(&[said]))
                .to_vec(),
        );
        let mut stream = Stream::new(model.clone(), "opening".into());
        stream.poll(1_000_000, &awake(), Fresh::default());
        let_pass(20).await;
        stream.poll(2_000_000, &awake(), Fresh::default());
        let_pass(20).await;
        assert!(model.asked()[1].words.contains("not begun yet"));
        let mut fresh = Fresh::default();
        let mut view = awake();
        let why = if refused {
            view.works = serde_json::from_value(json!({"store_id": "5".repeat(32),
                "since_us": 500_000, "tasks": [{"id": 1, "status": "failed", "why": "no_skill",
                "line_us": 7, "ask": "1-0", "skill": "act-it-out"}]}))
            .unwrap();
            "failed, no_skill, your ask"
        } else {
            "dropped, held, your ask"
        };
        if forgot {
            stream.afresh("opening".into());
        } else {
            fresh.did.push(crate::stream::Did {
                at_us: 3_000_000,
                ask: "1-0".into(),
                what: "act-it-out".into(),
                went: why.into(),
            });
        }
        stream.poll(3_000_000, &view, fresh);
        let_pass(20).await;
        let told = &model.asked()[2].words;
        assert!(!told.contains("under way"), "{told}");
        assert!(!told.contains("(began,"), "{told}");
        let dropped = if refused {
            "your act: task be a storm (failed, no skill, your ask)"
        } else {
            "your act: task be a storm (dropped, held, your ask)"
        };
        assert_eq!(told.contains(dropped), !forgot, "{told}");
    }
}

#[tokio::test]
async fn a_talk_may_name_a_line_the_moment_told_and_no_other() {
    let named = "actions:\n- talk: answer {\"answers\": \"line-3\", \"soft\": true}\n";
    let out = talk_step(&format!("listening: for me: x\n{named}"), heard("hello")).await;
    let (step, left) = step_of(&out);
    assert_eq!((step.actions.len(), left), (0, 1));
    let out = talk_step(&format!("listening: nothing\n{named}"), heard("hello")).await;
    let (step, _) = step_of(&out);
    assert_eq!(step.actions[0].answers, None);
    // It says which line it came from, and no more of it.
    assert_eq!(
        json!(step.actions[0].args),
        json!({"heard": "line-3", "soft": true})
    );
    let stranger = "thought: x\nactions:\n- talk: answer {\"answers\": \"line-99\"}\n";
    let out = talk_step(stranger, heard("hello")).await;
    assert!(matches!(out.as_slice(), [Out::Refused(1, _)]), "{out:?}");
}

#[tokio::test]
async fn a_step_running_long_is_not_cut_and_an_event_steps_next() {
    let pieces: Vec<&str> = std::iter::repeat_n("x ", 20).chain([RECORD]).collect();
    let slow = Turn::says(&pieces).every(Duration::from_millis(100));
    let model = Scripted::new(vec![slow, Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), Fresh::default());
    tokio::time::sleep(Duration::from_millis(1_600)).await;
    let comes = Fresh {
        events: vec!["arrived (track-1)".into()],
        cause_id: Some("track-1".into()),
        ..heard("hello")
    };
    assert!(stream.poll(2, &awake(), comes).is_empty());
    assert!(stream.stepping());
    let began = Instant::now();
    let out = loop {
        let out = stream.poll(3, &awake(), Fresh::default());
        if !out.is_empty() || began.elapsed() > Duration::from_secs(3) {
            break out;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    };
    assert!(
        matches!(out.as_slice(), [Out::Step(step, _)] if step.id == "1"),
        "{out:?}"
    );
    // The change starts the next step at once, before the clock's turn.
    assert!(stream.stepping());
    let out = until_said(&mut stream, 4, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!(
        (step.cause, step.cause_id.as_deref()),
        (Cause::Change, Some("track-1"))
    );
    assert!(model.asked()[1].words.contains("hello"));
}

#[tokio::test]
async fn a_failed_summary_is_not_asked_again_until_the_history_grows() {
    let long = |n: usize| {
        let thought = "x".repeat(6_000);
        format!("{thought}\nthought: y\nactions:\n- talk: ask {n}\n")
    };
    let steps = 5;
    let mut turns: Vec<Turn> = (0..steps).map(|n| Turn::says(&[&long(n)])).collect();
    // The summary, asked beside the sixth step, fails at once, before that step ends.
    turns.push(Turn::says(&[]).ending(End::Failed));
    turns.push(Turn::says(&[&long(steps)]).every(Duration::from_millis(60)));
    // Asked again once the sixth exchange is in, beside the seventh step, which has no turn left
    // and fails, so the stream waits there.
    turns.push(Turn::says(&["He worked all morning."]));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), Fresh::default());
    let said = polled_until(&mut stream, summarised).await;
    assert_eq!(
        said.last(),
        Some(&Out::Summarised(steps + 1 - KEEP_EXCHANGES))
    );
    // Polling on asks nothing more: the summary twice in all, never each poll.
    polled_until(&mut stream, |_| false).await;
    let asked = model.asked();
    let summaries = asked
        .iter()
        .filter(|ask| !ask.system.starts_with("opening"))
        .count();
    assert_eq!(summaries, 2);
    assert_eq!(asked.len(), steps + 4);
}

#[tokio::test]
async fn what_waits_between_steps_is_kept_bounded() {
    let model = Scripted::new(vec![
        Turn::says(&["x"]).ending(End::Failed),
        Turn::says(&[RECORD]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), Fresh::default());
    until_said(&mut stream, 2, &awake()).await;
    // While no step lands, many lines arrive: only the newest are kept, the rest counted.
    let many = Fresh {
        lines: (0..KEPT_UNTOLD + 10)
            .map(|n| format!("\"line {n}\""))
            .collect(),
        line_ids: (0..KEPT_UNTOLD + 10).map(|n| format!("line-{n}")).collect(),
        cause_id: Some(format!("line-{}", KEPT_UNTOLD + 9)),
        ..Fresh::default()
    };
    // Lines start no step: the next comes on the clock's turn and carries them.
    stream.poll(3, &awake(), many);
    until_said(&mut stream, 20_000_000, &awake()).await;
    let words = &model.asked()[1].words;
    assert!(
        words.contains("(10 more since the last moment, not kept)"),
        "{words}"
    );
    assert!(!words.contains("\"line 9\""));
    assert!(words.contains(&format!("\"line {}\"", KEPT_UNTOLD + 9)));
}

#[tokio::test]
async fn a_line_told_again_after_a_failed_step_is_still_the_talkers() {
    // The line's own step fails; the next, on the clock, tells the line again and talks.
    let model = Scripted::new(vec![
        Turn::says(&["x"]).ending(End::Failed),
        Turn::says(&["listening: for me: he asks the time\n", TALK]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), heard("what time is it?"));
    let out = until_said(&mut stream, 2, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Failed(1, _)]), "{out:?}");
    stream.poll(10_000_000, &awake(), Fresh::default());
    let out = until_said(&mut stream, 10_000_001, &awake()).await;
    let (step, left) = step_of(&out);
    assert_eq!(step.cause, Cause::Clock);
    assert!(model.asked()[1].words.contains("what time is it?"));
    assert_eq!((step.actions.len(), left), (0, 1));
}

/// The main test lamp's 400s (23 Dec 04:36, #11876 c7968912889) and its cuts (06:38, #12464
/// c7972389981), on a request shaped like the lamp's, through the real client on the stand-in: a
/// step runs while frames, a line and a call come, and isn't cut; the call's step is refused
/// 400; the step after it goes through. The refusal says the service's reason, no request ever
/// carries a half or refused turn, and the refused moment isn't sent again.
#[tokio::test]
async fn a_refused_step_says_why_and_never_stops_the_stream() {
    let script = pai_model_standin::Script::parse(
        &json!({"turns": [
            {"first_ms": 50, "every_ms": 20, "say": RECORD},
            {"status": 400},
            {"again": true, "first_ms": 10, "every_ms": 1, "say": RECORD},
        ]})
        .to_string(),
    )
    .unwrap();
    let standin = pai_model_standin::Standin::start(script).unwrap();
    let chat = pai_mind::model::ChatModel::new(
        pai_mind::model::Route {
            url: format!("{}/chat/completions", standin.base_url()),
            model: "qwen/qwen4-35b-a3b".into(),
            extra: route::thinking_off(),
            deepseek: false,
        },
        standin.token(),
    )
    .unwrap()
    .telling_refusals();
    let mut stream = Stream::new(std::sync::Arc::new(chat), "opening".into());
    stream.poll(1_000, &awake(), Fresh::default());
    tokio::time::sleep(Duration::from_millis(80)).await;
    // Mid-step: a line, then somebody comes. Neither cuts the step. (A refused step that carried a
    // picture goes on without it: `a_refused_picture_steps_on_without_it`.)
    let frame = heard("hello");
    assert_eq!(stream.poll(2_000, &awake(), frame), []);
    let comes = Fresh {
        events: vec!["arrived (track-1)".into()],
        cause_id: Some("track-1".into()),
        ..heard("what time is it?")
    };
    assert_eq!(stream.poll(2_001, &awake(), comes), []);
    let out = until_said(&mut stream, 3_000, &awake()).await;
    assert!(
        matches!(out.as_slice(), [Out::Step(step, _)] if step.id == "1"),
        "{out:?}"
    );
    // Their coming starts a step at once, and it is refused.
    let out = until_said(&mut stream, 3_001, &awake()).await;
    let [Out::Failed(2, why)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!(why, "status 400: message=a scripted failure");
    // The next step, on the clock: through, with nothing of the refused moment.
    let out = until_said(&mut stream, 3_001 + 6_000_000, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!((step.id.as_str(), step.cause), ("3", Cause::Clock));
    let asked = standin.asked();
    assert_eq!(asked.len(), 3, "{asked:?}");
    // Each request is the opening, what came with the step before it and the moment, every content a word or
    // more: a refused step is no entry.
    for (at, request) in asked.iter().enumerate() {
        let messages = request.body["messages"].as_array().unwrap();
        let roles: Vec<&str> = messages
            .iter()
            .map(|m| m["role"].as_str().unwrap())
            .collect();
        let want: &[&str] = match at {
            0 => &["system", "user"],
            _ => &["system", "user", "user"],
        };
        assert_eq!(roles, want, "request {at}");
        assert!(messages.iter().all(|m| !words_of(m).is_empty()));
        assert_eq!(request.body["reasoning_effort"], "none");
        assert_eq!(request.body["model"], "qwen/qwen4-35b-a3b");
    }
    let messages = |at: usize| asked[at].body["messages"].as_array().unwrap().clone();
    let refused = words_of(&messages(1)[2]);
    assert!(refused.contains("what time is it?"), "{refused}");
    let next = messages(2)[2]["content"].as_str().unwrap().to_owned();
    assert!(
        !next.contains("newest picture") && !next.contains("what time is it?"),
        "{next}"
    );
    // Only the whole steps are kept.
    assert_eq!(stream.conversation().exchanges(), 2);
}

/// A message's words: its content, or its text parts when it also holds pictures.
fn words_of(message: &serde_json::Value) -> String {
    match message["content"].as_array() {
        Some(parts) => parts
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        None => message["content"].as_str().unwrap_or_default().to_owned(),
    }
}

/// A step the service refuses (4xx) is let go with its moment; one that failed on the way keeps
/// it for the next step.
#[test]
fn only_a_refusal_lets_its_moment_go() {
    use crate::stream::refused;
    assert!(refused("status 400"));
    assert!(refused("status 422: message=bad field"));
    assert!(!refused("status 429"));
    assert!(!refused("status 408"));
    assert!(!refused("status 502"));
    assert!(!refused("transport"));
    assert!(!refused("no word in time"));
    assert!(!refused("status 4"));
}

/// A refusal's reason is the service's error fields, printable and short; never more.
#[test]
fn a_refusals_reason_is_its_error_fields_and_short() {
    use pai_mind::model::{REFUSAL_MOST, refusal};
    let body = json!({"error": {"message": "unknown field thinking", "type": "invalid_request_error", "param": "thinking", "code": null}});
    assert_eq!(
        refusal(body.to_string().as_bytes()),
        "type=invalid_request_error param=thinking message=unknown field thinking"
    );
    assert_eq!(refusal(b"{\"detail\":\"Not Found\"}"), "detail=Not Found");
    assert_eq!(
        refusal(b"{\"error\":\"model not found\"}"),
        "message=model not found"
    );
    assert_eq!(refusal(b"Bad\r\n  Request\x01"), "Bad Request");
    assert_eq!(refusal(&[b'x'; 1000]).len(), REFUSAL_MOST);
    assert_eq!(refusal(b""), "");
}

/// Only the eleven kinds the contract names start a step at once (0.47, 0.245): not the lamp's
/// own doing, not what each line in a busy room brings.
#[test]
fn only_the_eleven_kinds_start_a_step() {
    use pai_msgs::WorldEventKind as K;
    for kind in [
        K::Arrived,
        K::Left,
        K::FaceCame,
        K::Known,
        K::Facing,
        K::Touch,
        K::Called,
        K::Laughed,
        K::FacedLine,
        K::HandRaised,
        K::SuddenSound,
    ] {
        assert!(kind.starts_a_step(), "{kind:?}");
    }
    for kind in [
        K::Outcome,
        K::TaskBegan,
        K::Talking,
        K::TalkingOver,
        K::Paused,
        K::Conversation,
        K::ConversationOver,
        K::FaceGone,
        K::TaskEnded,
    ] {
        assert!(!kind.starts_a_step(), "{kind:?}");
        // Alone it does, unless it is the lamp's own doing.
        let own = matches!(kind, K::Outcome | K::TaskBegan);
        assert_eq!(kind.starts_a_step_alone(), !own, "{kind:?}");
    }
    for kind in [
        K::HandOn,
        K::HandOff,
        K::Air,
        K::SlideOpen,
        K::Unmuted,
        K::Health,
    ] {
        assert!(
            !kind.starts_a_step() && kind.starts_a_step_alone(),
            "{kind:?}"
        );
    }
    for kind in [K::Heard, K::Judged, K::Said, K::Sign] {
        assert!(!kind.starts_a_step_alone(), "{kind:?}");
    }
}

/// Alone, whatever happens starts a step. With somebody there all is as it was. Whoever
/// speaks from behind is somebody there from that word on, so it goes by who was there as the last step began (28 Dec).
#[tokio::test]
async fn alone_whatever_happens_starts_a_step() {
    let there = |nobody_here| View {
        nobody_here,
        ..awake()
    };
    let line = || Fresh {
        stirred: true,
        stirred_id: Some("line-3".into()),
        ..heard("is anybody in?")
    };
    let hand = || Fresh {
        stirred: true,
        own: vec!["hand_on".into()],
        ..Fresh::default()
    };
    // Who was there as the last step began, who is now, what came, and what the next step is.
    for (before, now, came, cause, id) in [
        (true, true, line(), Cause::Change, Some("line-3")),
        (true, false, line(), Cause::Change, Some("line-3")),
        (true, true, hand(), Cause::Change, None),
        // They are there, and the event that says so was lost.
        (true, false, Fresh::default(), Cause::Change, None),
        (true, true, Fresh::default(), Cause::Clock, None),
        (false, false, line(), Cause::Clock, None),
        (false, false, hand(), Cause::Clock, None),
        // They went while the step ran, and somebody speaks at the door.
        (false, true, line(), Cause::Change, Some("line-3")),
    ] {
        let case = format!("{before} {now} {cause:?} {id:?} {:?}", came.lines);
        let first = Turn::says(&[RECORD]).every(Duration::from_millis(50));
        let model = Scripted::new(vec![first, Turn::says(&[RECORD]), Turn::says(&[RECORD])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        assert_eq!(stream.poll(1_000, &there(before), Fresh::default()), []);
        // It comes while the first step runs, and cuts nothing.
        assert_eq!(stream.poll(2_000, &there(now), came), [], "{case}");
        let mut causes = Vec::new();
        for at_us in [3_000, 4_000, 5_000] {
            let out = until_said(&mut stream, at_us, &there(now)).await;
            let (step, _) = step_of(&out);
            causes.push((step.cause, step.cause_id.clone()));
        }
        // Told once, it starts no second one.
        let next = (cause, id.map(str::to_owned));
        assert_eq!(
            causes,
            [(Cause::Clock, None), next, (Cause::Clock, None)],
            "{case}"
        );
    }
}

/// A model that is down isn't asked at each word of a talk in the next room: what happened waits out the failed step's time, and
/// is the next step's change then.
#[tokio::test]
async fn alone_and_with_the_model_down_a_line_waits_the_failed_steps_time() {
    let fails = Turn::says(&[]).ending(End::Failed);
    let model = Scripted::new(vec![fails, Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let alone = View {
        nobody_here: true,
        ..awake()
    };
    stream.poll(1_000, &alone, Fresh::default());
    let out = until_said(&mut stream, 2_000, &alone).await;
    assert!(matches!(out.as_slice(), [Out::Failed(1, _)]), "{out:?}");
    let line = Fresh {
        stirred: true,
        ..heard("still talking")
    };
    stream.poll(3_000, &alone, line);
    assert_eq!(model.asked().len(), 1);
    let later = 3_000 + crate::stream::failed_wait(1).as_micros() as u64;
    let out = until_said(&mut stream, later, &alone).await;
    assert_eq!(step_of(&out).0.cause, Cause::Change);
}

/// A step told a line of self-harm keeps no note of it, on no page and in no kept moment, and still
/// answers (contract 0.121). A forget holds no note back: what is noted after it is new.
#[test]
fn a_step_told_of_self_harm_keeps_no_note_and_still_answers() {
    use crate::stream::{act_requests, kept_nowhere};
    use pai_msgs::{ActionKind, ThoughtStep};
    let record = record::parse(
        "thought: stay with them\nactions:\n- note: they feel very low\n- body: nod\n\
         - talk: stay with them, gently\n",
    )
    .unwrap();
    let step = |withheld| ThoughtStep {
        id: "r1-7".into(),
        at_us: 5,
        seen_at_us: None,
        last_saw: None,
        felt: None,
        attends: None,
        withheld,
        forgot_us: None,
        cause: Cause::Clock,
        cause_id: None,
        answers: record.answers.clone(),
        actions: record.actions.clone(),
    };
    let kinds = |step: &ThoughtStep| -> Vec<ActionKind> {
        act_requests(step, 9)
            .iter()
            .map(|act| act.action.kind)
            .collect()
    };
    let care = step(Some(Withheld::Care));
    assert_eq!(kinds(&care), [ActionKind::Act, ActionKind::Talk]);
    // What a kept moment asks too, before it takes a note.
    assert!(kept_nowhere(&care, &care.actions[0]));
    for free in [None, Some(Withheld::Forgot)] {
        assert_eq!(
            kinds(&step(free)),
            [ActionKind::Note, ActionKind::Act, ActionKind::Talk],
            "{free:?}"
        );
    }
}

/// A skill a step starts is asked of `pai-tasks` and is no act: with the line a person asked for it
/// in, or none when it is the lamp's own idea. Work to offer stays an act.
#[test]
fn a_skill_a_step_starts_is_asked_of_pai_tasks() {
    use crate::stream::{act_requests, skill_requests};
    let task = |what: &str, answers: Option<&str>, args: serde_json::Value| json!({"kind": "task", "what": what, "answers": answers, "args": args});
    let step: pai_msgs::ThoughtStep = serde_json::from_value(json!({
        "id": "r1-7", "at_us": 5, "cause": "clock",
        "answers": serde_json::to_value(record::parse("actions: none").unwrap().answers).unwrap(),
        "actions": [{"kind": "body", "what": "nod"},
            task("be a cat waking up", None, json!({"skill": "act-it-out", "then":"silent","because":"a game just began"})),
            task("find the keys", Some("l-4"), json!({"skill": "look-for-things"})),
            task("write a poem", Some("l-4"), json!({}))],
    }))
    .unwrap();
    let ids = act_requests(&step, 9).into_iter().map(|act| act.id);
    assert_eq!(ids.collect::<Vec<_>>(), ["r1-7-0", "r1-7-3"]);
    let asked = skill_requests(&step, 9, &crate::handover::Seen::at(&awake()), &awake());
    asked.iter().for_each(|ask| ask.check().unwrap());
    let own = json!({"id": "r1-7-1", "at_us": 9, "from": "thought", "skill": "act-it-out",
        "words": "be a cat waking up","then":"silent","speaks":"en",
        "because":"The lamp chose this skill (observed at 09:32 on Tuesday, one person in view). Check again before interrupting."});
    let theirs = json!({"id": "r1-7-2", "at_us": 9, "from": "thought", "skill": "look-for-things",
        "words": "find the keys", "cause": "l-4","then":"summary","speaks":"en",
        "because":"A person asked (observed at 09:32 on Tuesday, one person in view). Check again before interrupting."});
    assert_eq!(serde_json::to_value(asked).unwrap(), json!([own, theirs]));
    let mut unnamed = step.clone();
    unnamed.actions[1].args.remove("then");
    let jobs = skill_requests(&unnamed, 9, &crate::handover::Seen::at(&awake()), &awake());
    // Both would default to a summary. Only the second has a caller.
    assert_eq!(jobs[0].handover.then, Some(pai_msgs::TaskAnswer::Silent));
    assert!(jobs[0].handover.for_person.is_none());
    assert_eq!(jobs[1].handover.then, Some(pai_msgs::TaskAnswer::Summary));
    let mut withheld = step;
    withheld.withheld = Some(pai_msgs::memory_record::Withheld::Care);
    let jobs = skill_requests(&withheld, 9, &crate::handover::Seen::at(&awake()), &awake());
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[1].cause.as_deref(), Some("l-4"));
    assert_eq!(jobs[0].handover, crate::handover::silent());
    assert_eq!(jobs[1].handover, Default::default());
    withheld.withheld = None;
    withheld.actions[2]
        .args
        .insert("wishes".into(), json!([77]));
    let jobs = skill_requests(&withheld, 9, &crate::handover::Seen::at(&awake()), &awake());
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[1].cause.as_deref(), Some("l-4"));
    assert_eq!(jobs[1].words, "find the keys");
    assert_eq!(jobs[1].handover, Default::default());
    jobs[1].check().unwrap();
}

/// A published step's acts go to `pai-act` on `act/request` (the design's row 19): one per
/// action, in the record's order, each `<step>-<n>` with the step as its cause and `thought` as
/// who asks. An intention stays in the stream; a rest asks nothing.
#[test]
fn a_steps_acts_go_to_pai_act_in_order() {
    use crate::stream::act_requests;
    use pai_msgs::{ActFrom, ActRequest, ActionKind, ThoughtStep};
    let record = record::parse(
        "thought: greet him\nactions:\n- body: nod\n- intention: ask about the trip later\n\
         - talk: greet him, one word\n- light: warm\n",
    )
    .unwrap();
    let step = ThoughtStep {
        id: "r1-7".into(),
        at_us: 5,
        seen_at_us: None,
        last_saw: None,
        felt: None,
        attends: None,
        withheld: None,
        forgot_us: None,
        cause: Cause::Clock,
        cause_id: None,
        answers: record.answers,
        actions: record.actions,
    };
    let acts = act_requests(&step, 9);
    let kinds: Vec<ActionKind> = acts.iter().map(|act| act.action.kind).collect();
    assert_eq!(
        kinds,
        [ActionKind::Act, ActionKind::Talk, ActionKind::Light]
    );
    // Each id is the action's place in the record, so the intention's place is skipped.
    let ids: Vec<&str> = acts.iter().map(|act| act.id.as_str()).collect();
    assert_eq!(ids, ["r1-7-0", "r1-7-2", "r1-7-3"]);
    for act in &acts {
        assert_eq!(
            (act.cause.as_deref(), act.from, act.at_us),
            (Some("r1-7"), ActFrom::Thought, 9)
        );
        act.check().unwrap();
    }
    assert_eq!(acts[1].action.what, "greet him, one word");
    // The talk says when its step began: what the lamp said since, the step didn't know.
    let chosen = |act: &pai_msgs::ActRequest| act.action.args.get("chosen_us").cloned();
    let when: Vec<_> = acts.iter().map(chosen).collect();
    assert_eq!(when, [None, Some(json!(step.at_us)), None]);
    // The wire shape `pai-act` reads.
    let wire = serde_json::to_value(&acts[0]).unwrap();
    assert_eq!(wire["from"], "thought");
    assert_eq!(wire["action"]["kind"], "act");
    assert_eq!(wire["action"]["what"], "nod");
    // A rest asks nothing.
    let rest = ThoughtStep {
        actions: Vec::new(),
        ..step.clone()
    };
    assert!(act_requests(&rest, 9).is_empty());
    // An intention is refused on the topic itself.
    let mut intention = acts[0].clone();
    intention.action.kind = ActionKind::Intention;
    assert!(intention.check().is_err());
    // A cause may be null, but a named one must be an id.
    let mut no_cause = acts[0].clone();
    no_cause.cause = None;
    assert!(no_cause.check().is_ok());
    no_cause.cause = Some(String::new());
    assert!(no_cause.check().is_err());
    // `app` is a sender to come, on the wire as such.
    let mut app = acts[0].clone();
    app.from = ActFrom::App;
    assert_eq!(serde_json::to_value(&app).unwrap()["from"], "app");
    assert_eq!(ActRequest::TOPIC, "act/request");
    assert!(pai_msgs::stays_on_the_lamp(ActRequest::TOPIC));
}

/// What a step feels is asked as an act of its own, before its others, and is none of its actions.
/// An answer that names no feeling asks nothing.
#[test]
fn what_a_step_feels_is_the_first_act_it_asks() {
    use crate::stream::act_requests;
    let step = |mood: &str| pai_msgs::ThoughtStep {
        id: "r1-7".into(),
        at_us: 5,
        seen_at_us: None,
        last_saw: None,
        felt: None,
        attends: None,
        withheld: None,
        forgot_us: None,
        cause: Cause::Clock,
        cause_id: None,
        answers: pai_msgs::StepAnswers {
            mood: mood.into(),
            ..Default::default()
        },
        actions: record::parse("thought: hi\nactions:\n- body: nod\n")
            .unwrap()
            .actions,
    };
    for (mood, feels) in [
        (
            "happy, big",
            json!({"kind": "feel", "what": "happy", "args": {"strength": "big"}}),
        ),
        (
            "Sad",
            json!({"kind": "feel", "what": "sad", "args": {"strength": "small"}}),
        ),
        ("calm", json!({"kind": "feel", "what": "calm"})),
    ] {
        let acts = act_requests(&step(mood), 9);
        let ids: Vec<&str> = acts.iter().map(|act| act.id.as_str()).collect();
        assert_eq!(ids, ["r1-7-feel", "r1-7-0"], "{mood}");
        acts[0].check().unwrap();
        assert_eq!(acts[0].cause.as_deref(), Some("r1-7"));
        assert_eq!(serde_json::to_value(&acts[0].action).unwrap(), feels);
    }
    assert_eq!(act_requests(&step("glad to see him"), 9).len(), 1);
}

/// What the model's `listening` line says of what it heard, with the slips it makes.
#[test]
fn a_listening_answer_says_whether_it_was_for_the_lamp() {
    use crate::stream::Listened::{ForMe, NotForMe};
    for (heard, said) in [
        ("for me: he asks the time", ForMe(vec![])),
        // In quote marks, as the model wrote it when the opening showed it so.
        ("\"for me: he asks the time\"", ForMe(vec![])),
        ("\u{201c}For me: he asks the time\u{201d}", ForMe(vec![])),
        ("\"not for me: he reads aloud\"", NotForMe),
        (" For me: he asks the time", ForMe(vec![])),
        // Which of several lines, by their numbers in the moment.
        ("for me (1, 3): he asks the time", ForMe(vec![1, 3])),
        ("For me 2: he asks the time", ForMe(vec![2])),
        ("for me too: he asks the time", NotForMe),
        ("he asks the time", NotForMe),
        ("not for me: he is on a call", NotForMe),
        ("", NotForMe),
    ] {
        assert_eq!(
            crate::stream::listened(&format!("listening:{heard}\n")),
            Some(said),
            "{heard}"
        );
    }
}

#[test]
fn a_moment_tells_the_lamps_local_time_and_date_once_the_clock_is_set() {
    use pai_local_time::LocalTime;
    // 2026-12-22 02:32 UTC, a Tuesday: 09:32 at seven hours east.
    let at = 1_797_906_720_000;
    assert_eq!(
        time_told(at, &LocalTime::Offset(7 * 60)),
        "09:32 on Tuesday 22 December 2026"
    );
    // Across midnight the date follows the local day.
    assert_eq!(
        time_told(at, &LocalTime::Offset(-3 * 60)),
        "23:32 on Monday 21 December 2026"
    );
    // A clock never set says nothing rather than a wrong time.
    assert_eq!(time_told(60_000, &LocalTime::Offset(0)), "");
}

#[test]
fn a_routine_on_the_page_is_due_within_five_minutes_on_its_days() {
    use crate::day::{due, routines};
    let page = "He likes tea.\n\n## Routines\n- 09:30 mon-fri: coffee\n- 17:15 sat: a walk\n- 11:00 daily: stretches\n- coffee around 9:30 on weekdays\n\n## Notes\n- 10:00 daily: not a routine here";
    let all = routines(page);
    // Only lines in the form, and only from the section: the prose line is no routine.
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(routines("He likes tea.\n- 09:30 daily: coffee").is_empty());
    let tuesday = 1;
    let at = |h: u16, m: u16, day: usize| due(&all, h * 60 + m, day);
    assert_eq!(at(9, 31, tuesday), ["- 09:30 mon-fri: coffee"]);
    assert_eq!(at(9, 25, tuesday), ["- 09:30 mon-fri: coffee"]);
    assert!(at(9, 36, tuesday).is_empty() && at(14, 0, tuesday).is_empty());
    // Not on a Saturday; the walk is, in the afternoon.
    assert!(at(9, 31, 5).is_empty());
    assert_eq!(at(17, 12, 5), ["- 17:15 sat: a walk"]);
    assert_eq!(at(10, 58, 6), ["- 11:00 daily: stretches"]);
}

/// Of a talk cut short the stream is told what was heard of it and what was not, whether the voice
/// tells its end before its line or after. What a story that made room for the tea said after all is
/// not told as unheard.
#[tokio::test]
async fn of_a_talk_cut_short_what_was_heard_is_told() {
    use crate::stream::Said;
    let model = Scripted::new((0..3).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let said = |at_us: u64, text: &str, ask: &str| Said {
        answers: None,
        at_us,
        text: text.into(),
        cut: true,
        heard: None,
        ask: Some(ask.into()),
        own: true,
        due: false,
    };
    // The end of the second is told before its line, that of the first after it.
    let end = Fresh {
        cut: vec![("d-1-p2-s1".into(), 15)],
        ..Fresh::default()
    };
    stream.poll(150_000_000, &awake(), end);
    let lines = Fresh {
        said: vec![
            said(91_000_000, "One day. Then a whale came.", "d-1-s1"),
            said(99_000_000, "Then a whale came. It sang.", "d-1-p2-s1"),
        ],
        cut: vec![("d-1-s1".into(), 7)],
        ..Fresh::default()
    };
    stream.poll(151_000_000, &awake(), lines);
    until_said(&mut stream, 640_000_000, &awake()).await;
    until_said(&mut stream, 641_000_000, &awake()).await;
    let words = all_told(&stream, &model);
    for told in [
        "you said: \"One day.\" (cut short)\n",
        "you said: \"Then a whale came.\" (cut short, and they did not hear: \"It sang.\")",
    ] {
        assert!(words.contains(told), "{told}: {words}");
    }
}

/// A remark of its own is told as its first sound goes, as if it were said whole. Somebody speaks over it, and how much was heard is told behind it, or before: then it is told as cut, and what
/// nobody heard as that. One heard to its last letter was said, and a reminder that was cut has not been told them.
#[tokio::test]
async fn a_remark_somebody_spoke_over_is_no_longer_told_as_said() {
    use crate::stream::Said;
    let model = Scripted::new((0..4).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let begins = |at_us: u64, text: &str, ask: &str, due: bool| Said {
        answers: None,
        at_us,
        text: text.into(),
        cut: false,
        heard: None,
        ask: Some(ask.into()),
        own: true,
        due,
    };
    let lines = Fresh {
        said: vec![
            begins(91_000_000, "My disk. It is full.", "d-1-s1", false),
            begins(93_000_000, "The air is stuffy.", "d-2-s1", false),
            begins(95_000_000, "Nice hat!", "d-3-s1", false),
            begins(97_000_000, "Your tea. It is ready.", "d-4-s1", true),
        ],
        cut: vec![("d-1-s1".into(), 7)],
        ..Fresh::default()
    };
    stream.poll(150_000_000, &awake(), lines);
    let ends = Fresh {
        cut: vec![
            ("d-2-s1".into(), 0),
            ("d-3-s1".into(), 8),
            ("d-4-s1".into(), 8),
        ],
        ..Fresh::default()
    };
    stream.poll(150_500_000, &awake(), ends);
    until_said(&mut stream, 640_000_000, &awake()).await;
    until_said(&mut stream, 641_000_000, &awake()).await;
    let words = all_told(&stream, &model);
    for told in [
        "you said: \"My disk.\" (cut short, and they did not hear: \"It is full.\")",
        "you had just begun to say: \"The air is stuffy.\" (cut short, and they heard almost none of it)",
        "you said: \"Nice hat!\"\n",
        "you said: \"Your tea.\" (cut short, and they did not hear: \"It is ready.\")\n",
    ] {
        assert!(words.contains(told), "{told}: {words}");
    }
}

/// Whose the rest of a cut answer is, is told in the newest moment for as long as its voice keeps it, and only of an answer
/// it knows was cut. It can end, so no step before says it.
#[tokio::test]
async fn whose_the_rest_of_a_cut_answer_is_is_told_while_its_voice_keeps_it() {
    use crate::stream::Said;
    const KEEPS: &str =
        "Your voice keeps the rest of what it was telling, and goes on with it if they want it.\n";
    let model = Scripted::new((0..12).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    // Each by a time of its own, so a step is known by the view it was begun with.
    let keeps = |decision: Option<&str>, time: &str| View {
        time: time.to_owned(),
        keeps: decision.map(str::to_owned).into_iter().collect(),
        ..awake()
    };
    let cut = Fresh {
        said: vec![Said {
            answers: None,
            at_us: 149_000_000,
            text: "One day. Then a whale came.".into(),
            cut: true,
            heard: Some(7),
            ask: Some("d-1-s1".into()),
            own: true,
            due: false,
        }],
        ..Fresh::default()
    };
    let (mut at, mut fresh) = (150_000_000, cut);
    for (kept, told, time) in [
        (Some("d-1"), true, "09:32 on Tuesday"),
        (Some("d-1"), true, "09:34 on Tuesday"),
        (None, false, "09:36 on Tuesday"),
        (Some("d-10"), false, "09:38 on Tuesday"),
    ] {
        let view = keeps(kept, time);
        stream.poll(at, &view, std::mem::take(&mut fresh));
        // The one under way ends first, and the next begins.
        for _ in 0..2 {
            at += 3_000_000;
            until_said(&mut stream, at, &view).await;
        }
        let asked = model.asked().into_iter().map(|ask| ask.words);
        let newest = (asked.rev())
            .find(|words| words.contains(time))
            .expect("a step begun with this view");
        assert_eq!(newest.contains(KEEPS), told, "{kept:?}: {newest}");
        let before = stream.history();
        assert!(
            before.iter().all(|(words, _)| !words.contains(KEEPS)),
            "{before:?}"
        );
        at += 100_000_000;
    }
}

/// What the lamp itself said is told in every moment, with how long ago, so the stream doesn't say
/// it again (the PM's 11:53 on #12464): only room lets the oldest go, never its age. It starts no
/// step; a forget lets it go.
#[tokio::test]
async fn what_the_lamp_said_is_told_while_there_is_room_and_starts_no_step() {
    use crate::stream::{LONG_CHARS, SAID_CHARS, Said};
    let model = Scripted::new((0..10).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let said = |at_us: u64, text: &str, cut: bool| Said {
        answers: None,
        at_us,
        text: text.into(),
        cut,
        heard: None,
        ask: None,
        own: true,
        due: false,
    };
    // Said two minutes and a minute ago, the newest cut short; the first step tells both.
    let both = Fresh {
        said: vec![
            said(31_000_000, "Oh, you're back!", false),
            said(91_000_000, "What \"is\"\nthat?", true),
        ],
        ..Fresh::default()
    };
    stream.poll(151_000_000, &awake(), both);
    let out = until_said(&mut stream, 640_000_000, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    // They started no step of their own: the first was the clock's.
    assert_eq!(step.cause, Cause::Clock);
    let words = model.asked()[0].words.clone();
    assert!(
        words.contains("What has happened, oldest first:"),
        "{words}"
    );
    assert!(
        words.contains("  - 2 min ago, you said: \"Oh, you're back!\"\n"),
        "{words}"
    );
    assert!(
        words.contains("  - 1 min ago, you said: \"What 'is' that?\" (cut short)\n"),
        "{words}"
    );
    // Past ten minutes both are still told, in the entry of the step that heard them, and not again
    // in the moment.
    until_said(&mut stream, 641_000_000, &awake()).await;
    let words = all_told(&stream, &model);
    assert_eq!(words.matches("Oh, you're back!").count(), 1, "{words}");
    assert_eq!(words.matches("What 'is' that?").count(), 1, "{words}");
    // Past the room for them, the oldest go.
    let fit = LONG_CHARS / SAID_CHARS;
    let many = Fresh {
        said: (0..fit + 5)
            .map(|n| {
                let text = format!("line {n} {}", "x".repeat(SAID_CHARS));
                said(641_000_000, &text, false)
            })
            .collect(),
        ..Fresh::default()
    };
    stream.poll(641_000_000, &awake(), many);
    until_said(&mut stream, 642_000_000, &awake()).await;
    until_said(&mut stream, 642_000_001, &awake()).await;
    let words = all_told(&stream, &model);
    assert!(
        words.contains("\"line 84 ") && !words.contains("\"line 4 "),
        "{words}"
    );
    assert_eq!(words.matches("you said: \"").count(), fit, "{words}");
    // A wake's fresh conversation keeps them: it still knows what it said.
    stream.afresh("opening".into());
    stream.poll(643_000_000, &awake(), Fresh::default());
    until_said(&mut stream, 643_000_001, &awake()).await;
    let words = all_told(&stream, &model);
    assert!(words.contains("\"line 84 "), "{words}");
    // A forget lets every one go.
    stream.afresh("opening".into());
    stream.forget_said();
    stream.poll(644_000_000, &awake(), Fresh::default());
    until_said(&mut stream, 644_000_001, &awake()).await;
    let words = all_told(&stream, &model);
    assert!(!words.contains("you said"), "{words}");
}

/// An answer too long to be told whole is told by its beginning and its end once it is over: by its first characters
/// alone it looked broken off, and the thinking told its end once more. While its voice says it, it is told as before,
/// and so are one that fits and one that was cut.
#[tokio::test]
async fn a_long_answer_is_told_by_its_beginning_and_its_end() {
    use crate::stream::{SAID_CHARS, Said, Talk};
    let model = Scripted::new((0..6).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let begins = format!(
        "The stove is still on. Once there was a boat{}. {}",
        " far out".repeat(16),
        "It sailed on. ".repeat(30)
    );
    let story = format!(
        "{begins}It came home to the \"old\" harbour{} at last. The end.",
        " far off".repeat(12)
    );
    let fits = "y".repeat(SAID_CHARS);
    let unread = format!("{}end", "z".repeat(SAID_CHARS));
    let said = |at_us: u64, text: &str, cut: bool| Said {
        answers: None,
        at_us,
        text: text.into(),
        cut,
        heard: None,
        ask: None,
        own: true,
        due: false,
    };
    let fresh = Fresh {
        said: vec![
            said(31_000_000, &story, false),
            said(32_000_000, &fits, false),
            said(33_000_000, &unread, false),
            said(34_000_000, &story, true),
        ],
        ..Fresh::default()
    };
    let talking = View {
        talk: Some(Talk {
            words: "tell me a story".into(),
            said: story.clone(),
            withheld: None,
            forgot_us: None,
        }),
        ..awake()
    };
    stream.poll(151_000_000, &talking, fresh);
    until_said(&mut stream, 640_000_000, &talking).await;
    let words = model.asked()[0].words.clone();
    let ends = format!(
        "\"The stove is still on. […] It came home to the 'old' harbour{} at last. The end.\"",
        " far off".repeat(12)
    );
    for told in [
        " It has said so far: \"The stove is still on. Once there".to_owned(),
        format!("you said: {ends}\n"),
        format!("you said: \"{fits}\"\n"),
        format!(
            "you said: \"{} […] {}end\"\n",
            "z".repeat(SAID_CHARS / 2),
            "z".repeat(SAID_CHARS / 2 - 3)
        ),
    ] {
        assert!(words.contains(&told), "{told}\n{words}");
    }
    let cut = words
        .matches("you said: \"The stove is still on. Once there")
        .count();
    assert_eq!(cut, 1, "the cut one alone, by its beginning: {words}");
}

/// The feeling its steps name is said with every step, since the first of them (seam 4): named
/// again it goes on, an answer that names none leaves it, another takes its place, and calm ends
/// it. The stream itself is never told it: it then named its own word again, and a small sadness
/// held for 200 s of quiet in 4 of 15 talks, against 0 of 15 (#12831, 24 Dec).
#[tokio::test]
async fn a_feeling_is_said_since_when_it_began_and_never_told_back() {
    let moods = [
        "happy", "Happy", "", "curious", "calm", "calm", "happy", "happy", "", "",
    ];
    let records = moods.map(|mood| RECORD.replace("calm", mood));
    let model = Scripted::new(records.iter().map(|record| Turn::says(&[record])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let mut said = Vec::new();
    for at in 1..=6 {
        let out = stream.poll(at * 1_000_000, &awake(), Fresh::default());
        said.extend(out.iter().filter_map(|out| match out {
            Out::Step(step, _) => Some(step.felt.map(|felt| (felt.kind, felt.since_us))),
            _ => None,
        }));
        let_pass(20).await;
    }
    use pai_msgs::FeltKind::{Curious, Happy};
    let happy = Some((Happy, 1_000_000));
    let curious = Some((Curious, 4_000_000));
    assert_eq!(said, [happy, happy, happy, curious, None]);
    // A wake, or a forget, starts with none.
    let mut after = Vec::new();
    for at in 7..=10 {
        if at == 9 {
            stream.afresh("opening".into());
        }
        let out = stream.poll(at * 1_000_000, &awake(), Fresh::default());
        after.extend(out.iter().filter_map(|out| match out {
            Out::Step(step, _) => Some(step.felt.map(|felt| (felt.kind, felt.since_us))),
            _ => None,
        }));
        let_pass(20).await;
    }
    assert_eq!(after[..2], [None, Some((Happy, 7_000_000))]);
    assert_eq!(after.last(), Some(&None));
    for asked in model.asked() {
        assert!(!asked.words.contains("You feel"), "{}", asked.words);
    }
}

/// A step with nothing new to feel says `still`: it asks for no feeling, and goes out with the one that
/// `pai-expression` holds. So a sadness that faded there is not said for as long as steps have nothing new.
#[tokio::test]
async fn still_asks_for_nothing_and_goes_by_what_is_held() {
    use crate::stream::act_requests;
    use serde_json::Value;
    let moods = ["sad", "still", "still", "still"];
    let records = moods.map(|mood| RECORD.replace("calm", mood));
    let model = Scripted::new(records.iter().map(|record| Turn::says(&[record])).collect());
    let mut stream = Stream::new(model, "opening".into());
    let mood = |felt: Value| {
        let breath = json!({"phase": 0.5, "pace": 1.0, "at_us": 1});
        json!({"self": {"mood": {"energy": 0.3, "warmth": 0.6, "breath": breath, "felt": felt}}})
    };
    let held =
        |until_us: u64| mood(json!({"kind": "sad", "until_us": until_us, "since_us": 1_500_000}));
    let mut said = Vec::new();
    // Until 91 s it holds; looked at after its end it doesn't, though the world still has it.
    for (at_us, world) in [
        (1_000_000, Value::Null),
        (2_000_000, held(91_000_000)),
        (3_000_000, held(91_000_000)),
        (92_000_000, held(91_000_000)),
        (93_000_000, mood(Value::Null)),
    ] {
        let view = View { world, ..awake() };
        let out = stream.poll(at_us, &view, Fresh::default());
        said.extend(out.iter().filter_map(|out| match out {
            Out::Step(step, _) => {
                let asks = act_requests(step, at_us);
                let feels = asks.iter().any(|ask| ask.id.ends_with("-feel"));
                Some((step.felt.map(|felt| felt.since_us), feels))
            }
            _ => None,
        }));
        let_pass(20).await;
    }
    assert_eq!(
        said,
        [
            (Some(1_000_000), true),
            (Some(1_500_000), false),
            (None, false),
            (None, false)
        ]
    );
}

/// Nor does `still` bring back a feeling from before a forget: `pai-expression` knows of none and may hold it yet.
#[tokio::test]
async fn still_after_a_forget_takes_up_no_feeling_from_before() {
    let still = RECORD.replace("calm", "still");
    for (since_us, felt) in [(1_500_000, None), (2_500_000, Some(2_500_000))] {
        let model = Scripted::new(vec![Turn::says(&[&still])]);
        let mut stream = Stream::new(model, "opening".into());
        let asleep = View {
            awake: false,
            ..awake()
        };
        stream.poll(2_000_000, &asleep, Fresh::default());
        assert!(stream.afresh("opening".into()).is_none());
        let breath = json!({"phase": 0.5, "pace": 1.0, "at_us": 1});
        let sad = json!({"kind": "sad", "until_us": 91_000_000, "since_us": since_us});
        let mood = json!({"energy": 0.3, "warmth": 0.6, "breath": breath, "felt": sad});
        let view = View {
            world: json!({"self": {"mood": mood}}),
            ..awake()
        };
        stream.poll(3_000_000, &view, Fresh::default());
        let_pass(20).await;
        let out = stream.poll(4_000_000, &view, Fresh::default());
        let said = out.iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step.felt.map(|felt| felt.since_us)),
            _ => None,
        });
        assert_eq!(said, Some(felt));
    }
}

/// The `attending` line, as the model may write it. Anything else in it changes nothing.
#[test]
fn a_record_says_what_it_attends_to() {
    use pai_msgs::AttendsTo::{Nothing, Person, Thing};
    use record::Attending::{On, Still};
    let read = |line: &str| {
        let text = format!("thought: x\nattending: {line}\nactions: none");
        record::parse(&text).unwrap().attending
    };
    let mug = Some("the mug by his hand".to_owned());
    for line in [
        "thing, the mug by his hand",
        "Thing: the mug by his hand.",
        "thing the mug by his hand",
    ] {
        assert_eq!(read(line), Some(On(Thing, mug.clone())), "{line}");
    }
    assert_eq!(read("person"), Some(On(Person, None)));
    let him = On(Person, Some("him, typing".into()));
    assert_eq!(read("person, him, typing"), Some(him));
    assert_eq!(read("nothing."), Some(On(Nothing, None)));
    assert_eq!(read("still, the mug"), Some(Still));
    for line in [
        "",
        "none",
        "the mug, 463 804",
        "thing",
        "things on the desk",
        "(what you look at)",
    ] {
        assert_eq!(read(line), None, "{line}");
    }
    // It is no answer of the ten, and a record without it reads as before.
    assert_eq!(record::parse(RECORD).unwrap().attending, None);
}

/// What a step attends to goes on, with the time and the picture of the step that named it, until
/// another names something else (contract 0.143). A wake or a forget starts with none.
#[tokio::test]
async fn what_it_attends_to_is_held_until_a_step_names_another() {
    use pai_msgs::AttendsTo::{Nothing, Thing};
    let lines = [
        "still",
        "thing, the mug",
        "still",
        "thing, the mug",
        "",
        "thing, the window",
        "nothing",
        "still",
        "still",
        "still",
    ];
    let records =
        lines.map(|line| RECORD.replace("actions:", &format!("attending: {line}\nactions:")));
    let model = Scripted::new(records.iter().map(|record| Turn::says(&[record])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let (mut said, mut again) = (Vec::new(), Vec::new());
    for at in 1..=8 {
        let out = stream.poll(at * 1_000_000, &beside(), Fresh::default());
        for out in &out {
            let Out::Step(step, _) = out else { continue };
            step.check().unwrap();
            said.push(step.attends.clone().map(|on| (on.to, on.what, on.since_us)));
            // The topic says the same, without the words.
            let held = stream.attends().map(|held| (held.to, held.since_us));
            again.push(stream.attends().and_then(|held| held.said_at_us));
            let step = step.attends.as_ref().map(|on| (on.to, on.since_us));
            assert_eq!(held, step);
        }
        let_pass(20).await;
    }
    let mug = Some((Thing, Some("the mug".to_owned()), 2_000_000));
    let window = Some((Thing, Some("the window".to_owned()), 6_000_000));
    assert_eq!(
        said,
        [
            None,
            mug.clone(),
            mug.clone(),
            mug.clone(),
            mug,
            window,
            Some((Nothing, None, 7_000_000)),
        ]
    );
    // When it was last said moves on with `still` and with the same one named again, and a step
    // without the line leaves it.
    let s = |at: u64| Some(at * 1_000_000);
    assert_eq!(again, [None, None, s(3), s(4), s(4), None, None]);
    stream.afresh("opening".into());
    assert_eq!(stream.attends(), None);
    // Each moment tells where its eyes have been, the newest first, once it has named something.
    let told: Vec<Option<String>> = (model.asked().iter())
        .map(|asked| {
            let line = asked
                .words
                .lines()
                .find(|line| line.starts_with("Your eyes: "));
            line.map(str::to_owned)
        })
        .collect();
    let told: Vec<Option<&str>> = told.iter().map(Option::as_deref).collect();
    assert_eq!(
        told[..3],
        [None, None, Some("Your eyes: on the mug for 1 s now.")]
    );
    assert_eq!(
        told[6],
        Some("Your eyes: on the window for 1 s now. Before that: the mug, 4 s.")
    );
    assert_eq!(
        told[7],
        Some("Your eyes: on nothing for 1 s now. Before that: the window, 1 s; the mug, 4 s.")
    );
    // A forget lets go of all of it.
    assert_eq!(stream.eyes(9_000_000), None);
}

/// A model that keeps what each of its two kinds of question was asked: a step, answered by the
/// next record, and where a thing is, answered by the next place.
struct Finds {
    records: Mutex<VecDeque<String>>,
    places: Mutex<VecDeque<&'static str>>,
    where_is: Mutex<Vec<String>>,
}

impl Model for Finds {
    fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
        let asked = serde_json::to_string(&ask.messages).unwrap();
        let answer = if asked.contains("Where is ") {
            self.where_is.lock().unwrap().push(asked);
            self.places.lock().unwrap().pop_front().map(str::to_owned)
        } else {
            self.records.lock().unwrap().pop_front()
        };
        let (tx, rx) = tokio::sync::mpsc::channel(4);
        tokio::spawn(async move {
            if let Some(answer) = answer {
                let _ = tx.send(Piece::Text(answer)).await;
                let _ = tx.send(Piece::Done).await;
            }
        });
        rx
    }
}

/// Where a thing is, is asked by itself with the step's newest picture alone, at every step that
/// goes on with it, and told with that picture's time: it may have been moved, or somebody may
/// have had the head since (Reviewer 1's HOLD on #12887). With no place in the answer the old one
/// stays with its own picture. Nobody asks where a person is.
#[tokio::test]
async fn where_a_thing_is_comes_from_a_question_of_its_own_at_every_step() {
    let lines = [
        "thing, the mug",
        "still",
        "thing, the mug",
        "still",
        "person, him",
    ];
    let records =
        lines.map(|line| RECORD.replace("actions:", &format!("attending: {line}\nactions:")));
    let model = std::sync::Arc::new(Finds {
        records: Mutex::new(records.into()),
        places: Mutex::new(VecDeque::from([
            r#"{"x": 400, "y": 500}"#,
            r#"{"x": null, "y": null}"#,
            r#"{"x": 700, "y": 500}"#,
        ])),
        where_is: Mutex::default(),
    });
    let mut stream = Stream::new(model.clone(), "opening".into());
    // Each thing it held in turn, and where that was.
    let mut held: Vec<(pai_msgs::AttendsTo, Option<u32>)> = Vec::new();
    for at in 1..=5u64 {
        let now_us = at * 1_000_000;
        let mut fresh = Fresh {
            frames: vec![Frame {
                at_us: now_us - 100_000,
                jpeg: format!("small {at}").into_bytes(),
                changed_pct: None,
                large: Some(format!("large {at}").into_bytes()),
                pose: None,
            }],
            ..Fresh::default()
        };
        for later in [0, 300_000, 600_000] {
            stream.poll(now_us + later, &a_hand_on_it(), std::mem::take(&mut fresh));
            let_pass(20).await;
            let Some(on) = stream.attends() else { continue };
            on.check().unwrap();
            let x = on.at.map(|at| (at.x * 1_000.0).round() as u32);
            if x == Some(400) {
                assert_eq!(on.seen_at_us, Some(900_000), "the picture it was asked of");
            }
            if held.last() != Some(&(on.to, x)) {
                held.push((on.to, x));
            }
        }
    }
    use pai_msgs::AttendsTo::{Person, Thing};
    assert_eq!(
        held,
        [
            (Thing, None),
            (Thing, Some(400)),
            (Thing, Some(700)),
            (Person, None)
        ]
    );
    let asked = model.where_is.lock().unwrap();
    assert_eq!(asked.len(), 4, "{asked:?}");
    assert!(asked[0].contains("Where is the mug?"), "{}", asked[0]);
    assert_eq!(asked[0].matches("image_url\":{").count(), 1);
    assert!(asked[0].contains(&base64(b"large 1")), "{}", asked[0]);
    // Once found it is asked for as that same one: beside the picture of then, small, and the place it had there. It stays the first.
    for (at, asked) in asked.iter().enumerate().skip(1) {
        assert!(asked.contains("the mug was at"), "{at}: {asked}");
        assert!(asked.contains(": 400, "), "{at}: {asked}");
        assert_eq!(asked.matches("image_url\":{").count(), 2, "{at}: {asked}");
        assert!(asked.contains(&base64(b"small 1")), "{at}: {asked}");
    }
    assert!(!asked.iter().any(|asked| asked.contains("opening")));
}

/// A step that only thinks is asked at a thought's own temperature. One that is asked what it wants to do is asked at a reply's:
/// in its own time as something is new, and with somebody turned to it every time.
#[tokio::test]
async fn a_step_that_only_thinks_is_asked_as_a_thought() {
    let turns = || (0..8).map(|_| Turn::says(&[RECORD])).collect();
    let (thinks, other) = (Scripted::new(turns()), Scripted::new(turns()));
    let mut stream = Stream::new(other.clone(), "opening".into()).thinking_with(thinks.clone());
    let quiet = Fresh::default;
    for (at, (fresh, view)) in [
        (quiet(), awake()),
        (quiet(), awake()),
        (quiet(), awake()),
        (new(), awake()),
        (quiet(), awake()),
        (quiet(), beside()),
    ]
    .into_iter()
    .enumerate()
    {
        stream.poll((at as u64 + 1) * 10_000_000, &view, fresh);
        let_pass(20).await;
    }
    let only = |asked: Vec<pai_mind::model::Asked>| -> Vec<bool> {
        let weighed = |one: &pai_mind::model::Asked| one.words.contains(crate::weigh::WEIGHED);
        asked.iter().map(weighed).collect()
    };
    assert_eq!(only(thinks.asked()), [true; 3]);
    assert_eq!(only(other.asked()), [false; 3]);
}

/// Once the head has turned away from the thing, nobody asks where it is: another like it would be found. That goes by where it was
/// found last, as somebody may have moved it. The picture it is known by goes with whoever was in it, also by their body alone, and
/// also when they went while the question was under way (Reviewer 1 on #13080, 29 Dec).
#[tokio::test]
async fn a_thing_is_asked_for_only_where_it_may_be_seen() {
    let anna = json!({"people": [{"face": {"n": 4}}]});
    let ben = json!({"people": [{"face": {"n": 5}}]});
    let back = json!({"signals": {"body": {"score": 0.8}}, "people": []});
    let empty = json!({"people": []});
    let at = |x: u32| format!("{{\"x\": {x}, \"y\": 500}}");
    // Who is in view first and then, how far the head has turned, where it is found first and then, and whether the last look asks
    // for it, and by the picture it was first found in.
    for (what, first, then, base_yaw, places, asks, known) in [
        ("turned a little", &anna, &anna, 0.1, [400, 400], true, true),
        ("turned away", &anna, &anna, 2.0, [400, 400], false, false),
        (
            "moved, and followed",
            &anna,
            &anna,
            1.0,
            [400, 900],
            true,
            true,
        ),
        (
            "somebody else is there",
            &anna,
            &ben,
            0.0,
            [400, 400],
            true,
            false,
        ),
        ("nobody is", &anna, &empty, 0.0, [400, 400], true, false),
        ("a body went", &back, &empty, 0.0, [400, 400], true, false),
        (
            "nobody ever was",
            &empty,
            &empty,
            0.0,
            [400, 400],
            true,
            true,
        ),
    ] {
        let still = RECORD.replace("actions:", "attending: thing, the mug\nactions:");
        let answers = [at(places[0]), at(places[1])];
        let answers = answers.map(|answer| &*String::leak(answer));
        let model = std::sync::Arc::new(Finds {
            records: Mutex::new((0..30).map(|_| still.clone()).collect()),
            places: Mutex::new((0..30).map(|n| answers[usize::from(n > 0)]).collect()),
            where_is: Mutex::default(),
        });
        let mut stream = Stream::new(model.clone(), "opening".into());
        for (n, base_yaw, world) in [(0, 0.0, first), (1, 0.0, first), (2, base_yaw, then)] {
            let now_us = (n + 1) * 10_000_000;
            let view = View {
                world: world.clone(),
                nobody_here: *world == empty,
                people: world["people"].as_array().map_or(0, |all| all.len() as u8),
                ..turned_to_it()
            };
            let mut fresh = Fresh {
                frames: vec![Frame {
                    at_us: now_us - 100_000,
                    jpeg: format!("small {n}").into_bytes(),
                    changed_pct: None,
                    large: Some(format!("large {n}").into_bytes()),
                    pose: Some(pai_msgs::head_settle::Pose {
                        base_yaw,
                        shoulder: 0.0,
                        elbow: 0.0,
                        head_roll: 0.0,
                        head_pitch: 0.0,
                    }),
                }],
                ..Fresh::default()
            };
            for later in [0, 300_000, 600_000] {
                stream.poll(now_us + later, &view, std::mem::take(&mut fresh));
                let_pass(20).await;
            }
        }
        let asked = model.where_is.lock().unwrap();
        let (large, small) = (base64(b"large 2"), base64(b"small 0"));
        let then: Vec<_> = asked.iter().filter(|one| one.contains(&large)).collect();
        assert_eq!(!then.is_empty(), asks, "{what}: {asked:?}");
        assert_eq!(then.iter().any(|one| one.contains(&small)), known, "{what}");
    }
}

/// Whoever leaves while the question runs is in no picture that goes out after.
#[tokio::test]
async fn a_picture_of_who_left_while_it_was_asked_goes_nowhere() {
    let still = RECORD.replace("actions:", "attending: thing, the mug\nactions:");
    let model = std::sync::Arc::new(Finds {
        records: Mutex::new((0..9).map(|_| still.clone()).collect()),
        places: Mutex::new((0..9).map(|_| r#"{"x": 400, "y": 500}"#).collect()),
        where_is: Mutex::default(),
    });
    let mut stream = Stream::new(model.clone(), "opening".into());
    for (n, face) in [(0_u64, 4), (1, 5), (2, 5)] {
        let now_us = (n + 1) * 1_000_000;
        let view = View {
            world: json!({"people": [{"face": {"n": face}}]}),
            people: 1,
            ..turned_to_it()
        };
        let fresh = Fresh {
            frames: vec![Frame {
                at_us: now_us - 100_000,
                jpeg: format!("small {n}").into_bytes(),
                changed_pct: None,
                large: Some(format!("large {n}").into_bytes()),
                pose: None,
            }],
            ..Fresh::default()
        };
        // One look alone, and no more: what one look asks for, the next one gets, with somebody else there.
        stream.poll(now_us, &view, fresh);
        let_pass(20).await;
    }
    let asked = model.where_is.lock().unwrap();
    assert!(asked.len() > 1, "{asked:?}");
    let hers = base64(b"small 0");
    assert!(!asked.iter().any(|one| one.contains(&hers)), "{asked:?}");
}

/// The camera closing lets the question of where a thing is go, as it carries a picture.
#[tokio::test]
async fn where_a_thing_is_is_let_go_as_the_eyes_close() {
    let record = RECORD.replace("actions:", "attending: thing, the mug\nactions:");
    let model = std::sync::Arc::new(Finds {
        records: Mutex::new(VecDeque::from([record])),
        places: Mutex::new(VecDeque::from([r#"{"x": 400, "y": 500}"#])),
        where_is: Mutex::default(),
    });
    let mut stream = Stream::new(model.clone(), "opening".into());
    let fresh = Fresh {
        frames: vec![Frame {
            at_us: 900_000,
            jpeg: b"small".to_vec(),
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..Fresh::default()
    };
    stream.poll(1_000_000, &awake(), fresh);
    let_pass(20).await;
    stream.poll(1_100_000, &awake(), Fresh::default());
    let_pass(20).await;
    assert_eq!(model.where_is.lock().unwrap().len(), 1);
    stream.eyes_closed();
    stream.poll(1_200_000, &awake(), Fresh::default());
    assert_eq!(stream.attends().unwrap().at, None);
}

/// A model that answers whether a skill fits with the next of its answers, and every step with a
/// record that does nothing; what it was asked of the skills is kept.
struct Picks {
    answers: Mutex<VecDeque<&'static str>>,
    asked: Mutex<Vec<String>>,
    /// The moment of each step.
    steps: Mutex<Vec<String>>,
}

impl Picks {
    /// The answer of a question that fails.
    const FAILS: &'static str = "(fails)";

    fn stream(
        answers: &[&'static str],
        skills: &[crate::fits::Skill],
    ) -> (std::sync::Arc<Self>, Stream) {
        let model = std::sync::Arc::new(Self {
            answers: Mutex::new(answers.iter().copied().collect()),
            asked: Mutex::default(),
            steps: Mutex::default(),
        });
        let mut stream = Stream::new(model.clone(), "opening".into());
        stream.may_pick(
            skills,
            Some("What they asked of you:\n1. No word on how I sit."),
        );
        (model, stream)
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

impl Model for Picks {
    fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
        let told = ask.messages[0]["content"].as_str().unwrap_or_default();
        let answer =
            if told.contains("one of your skills") || told.contains("these are your skills") {
                let moment = ask.messages[1]["content"].as_str().unwrap_or_default();
                self.asked.lock().unwrap().push(format!("{told}\n{moment}"));
                (self.answers.lock().unwrap().pop_front())
                    .unwrap_or("none")
                    .to_owned()
            } else {
                let moment = ask.messages.last().unwrap()["content"].to_string();
                self.steps.lock().unwrap().push(moment);
                RECORD.to_owned()
            };
        let (tx, rx) = tokio::sync::mpsc::channel(4);
        tokio::spawn(async move {
            if answer == Self::FAILS {
                let _ = tx.send(Piece::Failed("the server is down".into())).await;
                return;
            }
            let _ = tx.send(Piece::Text(answer)).await;
            let _ = tx.send(Piece::Done).await;
        });
        rx
    }
}

fn skill(name: &str, when: &str, steps: &[&str], page: bool) -> crate::fits::Skill {
    crate::fits::Skill {
        seen: Vec::new(),
        name: name.into(),
        when: when.into(),
        starts: Vec::new(),
        does: when.into(),
        steps: steps.iter().map(|&step| step.into()).collect(),
        page,
        did_ms: None,
        did_parts: Vec::new(),
    }
}

/// Polls for a moment from `now_us` on, and gives the skills it picked meanwhile.
async fn picked(
    stream: &mut Stream,
    now_us: u64,
    view: &View,
    fresh: Fresh,
) -> Vec<crate::stream::Fit> {
    let mut fresh = Some(fresh);
    let mut picked = Vec::new();
    for _ in 0..20 {
        for out in stream.poll(now_us, view, fresh.take().unwrap_or_default()) {
            if let Out::Fits(fit) = out {
                picked.push(*fit);
            }
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    picked
}

/// Thinks for as long as it isn't let go on.
struct Slow(
    std::sync::Arc<Picks>,
    std::sync::Arc<tokio::sync::Semaphore>,
);
impl Model for Slow {
    fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
        let told = ask.messages[0]["content"].as_str().unwrap_or_default();
        if told.contains("these are your skills") {
            return self.0.ask(ask);
        }
        let (tx, rx) = tokio::sync::mpsc::channel(4);
        let (picks, may) = (self.0.clone(), self.1.clone());
        tokio::spawn(async move {
            may.acquire().await.unwrap().forget();
            let mut whole = picks.ask(ask);
            while let Some(piece) = whole.recv().await {
                let _ = tx.send(piece).await;
            }
        });
        rx
    }
}

impl Slow {
    /// The stream that thinks so, the one that answers it, and what lets a thought go on.
    fn stream(
        answers: &[&'static str],
    ) -> (
        std::sync::Arc<Picks>,
        std::sync::Arc<tokio::sync::Semaphore>,
        Stream,
    ) {
        let (picks, _) = Picks::stream(answers, &[]);
        let may = std::sync::Arc::new(tokio::sync::Semaphore::new(0));
        let slow = std::sync::Arc::new(Self(picks.clone(), may.clone()));
        let mut stream = Stream::new(slow, "opening".into());
        stream.may_pick(
            &[skill("sip-of-water", "A hint to drink.", &[], false)],
            None,
        );
        (picks, may, stream)
    }
}

/// Polls from `now_us` on until the question whether a skill fits is out: it comes behind a thought.
async fn asks_a_skill(stream: &mut Stream, now_us: u64, view: &View) {
    for _ in 0..400 {
        let _ = stream.poll(now_us, view, Fresh::default());
        if stream.asks_whether_a_skill_fits() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("no question whether a skill fits");
}

/// However much changes, whether a skill fits is asked behind a thought that has come whole, once for each, and not where nothing has changed since: by each
/// change of a day among people it had been 7,575 questions (#13196, 29 and 30 December).
#[tokio::test]
async fn whether_a_skill_fits_is_asked_behind_a_thought_alone() {
    const S: u64 = 1_000_000;
    let (picks, may, mut stream) = Slow::stream(&[]);
    let sits = |minutes: u64| {
        let world = json!({"signals": {"desk": {"state": "at_desk", "since_us": 60 * S,
            "sitting_since_us": 60 * S}}, "here": {"someone": true, "since_us": minutes * 60 * S}});
        View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        }
    };
    // One thought runs, and meanwhile they sit on, somebody pats it, a line is said.
    for n in 0..8 {
        let fresh = match n {
            3 => Fresh {
                events: vec!["petted (head)".into()],
                ..Fresh::default()
            },
            5 => judged(65 * S, "I'm so thirsty."),
            _ => Fresh::default(),
        };
        let _ = picked(&mut stream, (3_600 + n) * S, &sits(n + 1), fresh).await;
    }
    assert_eq!(picks.asked(), Vec::<String>::new());
    // It comes whole: one question, with all of that. The next thought is under way, and brings none before it is whole.
    may.add_permits(1);
    for n in 8..12 {
        let _ = picked(&mut stream, (3_600 + n) * S, &sits(n + 1), Fresh::default()).await;
    }
    let asked = picks.asked();
    assert_eq!(asked.len(), 1, "{asked:#?}");
    assert!(asked[0].contains("petted (head)") && asked[0].contains("so thirsty"));
    // The same behind the second.
    may.add_permits(1);
    for n in 12..16 {
        let _ = picked(&mut stream, (3_600 + n) * S, &sits(n + 1), Fresh::default()).await;
    }
    assert_eq!(picks.asked().len(), 2);
}

/// A question whether a skill fits that failed got no "none": it is asked again by itself, after a pause that grows, though no other thought comes whole
/// and nothing changes. Behind a door that lets a thought begin only for something new, a hint waited until then (Reviewer 5 on #13196, 30 December).
#[tokio::test]
async fn a_question_that_failed_is_asked_again_without_another_thought() {
    const S: u64 = 1_000_000;
    let (picks, may, mut stream) = Slow::stream(&[Picks::FAILS, Picks::FAILS, "sip-of-water: dry"]);
    may.add_permits(1);
    let mut asks = Vec::new();
    let mut began = None;
    for at_s in 60..100 {
        let fits = picked(&mut stream, at_s * S, &awake(), Fresh::default()).await;
        asks.push(picks.asked().len());
        if !fits.is_empty() {
            began.get_or_insert(at_s);
        }
    }
    // At 60 s, 5 s later, and 10 s after that.
    let first = |n: usize| 60 + asks.iter().position(|asked| *asked == n).unwrap();
    assert_eq!((first(1), first(2), first(3)), (60, 65, 75), "{asks:?}");
    assert_eq!((asks.last(), began), (Some(&3), Some(75)));
}

/// All that's on offer waits for a fact of the world: while none of these is so, nothing is asked, thought or no thought. Somebody leans in: it's asked at once, with a thought still under way, and once.
#[tokio::test]
async fn a_fact_a_skill_waits_for_asks_by_itself_and_without_one_nothing_is_asked() {
    const S: u64 = 1_000_000;
    let (picks, may, mut stream) = Slow::stream(&[]);
    let mut posture = skill("posture", "Says how to sit easier.", &["leaning_in"], false);
    posture.seen = vec![("leaning_in".into(), "signals.desk.state".into())];
    stream.may_pick(&[posture], None);
    let sits = |state: &str, minutes: u64| {
        let world = json!({"signals": {"desk": {"state": state, "since_us": 60 * S,
            "sitting_since_us": 60 * S}}, "here": {"someone": true, "since_us": minutes * 60 * S}});
        View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        }
    };
    may.add_permits(3);
    for n in 0..8 {
        let view = sits(["at_desk", "head_down"][n as usize % 2], n);
        let _ = picked(&mut stream, (3_600 + 60 * n) * S, &view, Fresh::default()).await;
    }
    assert_eq!(may.available_permits(), 0, "thoughts came whole");
    assert_eq!(picks.asked(), Vec::<String>::new());
    for at_s in [4_081, 4_082, 4_083] {
        let _ = picked(
            &mut stream,
            at_s * S,
            &sits("leaning_in", 8),
            Fresh::default(),
        )
        .await;
        assert_eq!(picks.asked().len(), 1, "{at_s}");
    }
}

/// Whether a skill fits is asked when what it is told has changed, and never again while it hasn't: no
/// clock is behind it. It hears each skill's own sentence and the person's page.
#[tokio::test]
async fn whether_a_skill_fits_is_asked_once_for_each_change() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) = Picks::stream(&[], &[water]);
    let view = awake();
    assert!(
        picked(&mut stream, 60_000_000, &view, Fresh::default())
            .await
            .is_empty()
    );
    assert!(
        picked(&mut stream, 70_000_000, &view, Fresh::default())
            .await
            .is_empty()
    );
    assert_eq!(
        model.asked().len(),
        1,
        "nothing changed: {:?}",
        model.asked()
    );
    let asked = &model.asked()[0];
    assert!(
        asked.contains("- sip-of-water: A hint to drink."),
        "{asked}"
    );
    assert!(asked.contains("No word on how I sit."), "{asked}");
    assert!(asked.contains("- 09:30 mon-fri: coffee"), "{asked}");
    // Something was said: it is asked again, and is told it.
    let line = judged(80_000_000, "I'm so thirsty.");
    assert!(
        picked(&mut stream, 80_000_000, &view, line)
            .await
            .is_empty()
    );
    let asked = model.asked();
    assert!(
        asked.len() >= 2 && asked.last().unwrap().contains("so thirsty"),
        "{asked:?}"
    );
}

/// "I sat over those papers since nine", said to themselves or to somebody else, begins no thought. Whether a skill fits is asked all the same, once, and is told the words: at once
/// behind words to themselves, and else as they have stopped. A radio's words and a sound that nobody made ask nothing.
#[tokio::test]
async fn what_they_say_to_somebody_else_asks_whether_a_skill_fits() {
    use pai_msgs::SaidTo::{Nobody, Person, Phone, Radio, Themselves};
    const S: u64 = 1_000_000;
    // By how many it has asked: right behind the words, as they go on, and once they have stopped for 10 s and for 20.
    for (to, asks) in [
        (Themselves, [1, 2, 2, 2]),
        (Person, [0, 0, 1, 1]),
        (Phone, [0, 0, 1, 1]),
        (Radio, [0, 0, 0, 0]),
        (Nobody, [0, 0, 0, 0]),
    ] {
        let skills = [skill("stand-up", "Somebody has sat for long.", &[], false)];
        let (model, stream) = Picks::stream(&[], &skills);
        let mut stream = stream.only_for_what_it_waits_for();
        let view = awake();
        picked(&mut stream, 10 * S, &view, Fresh::default()).await;
        let steps = |model: &Picks| model.steps.lock().unwrap().len();
        assert_eq!(
            (steps(&model), model.asked().len()),
            (1, 1),
            "the first thought, and one behind it"
        );
        let says = |at_us: u64, words: &str| Fresh {
            said_to: vec![(format!("line-{at_us}"), to)],
            ..judged(at_us, words)
        };
        let mut came = Vec::new();
        for (at_us, fresh) in [
            (20 * S, says(20 * S, "I sat over those papers since nine.")),
            (26 * S, says(26 * S, "And they still aren't done.")),
            (37 * S, Fresh::default()),
            (47 * S, Fresh::default()),
        ] {
            picked(&mut stream, at_us, &view, fresh).await;
            came.push(model.asked().len() - 1);
        }
        assert_eq!(came, asks, "{to:?}: {:?}", model.asked());
        let told = model.asked().pop().unwrap();
        assert!(
            asks[3] == 0 || told.contains("since nine") && told.contains("still aren't"),
            "{told}"
        );
        assert_eq!(steps(&model), 1, "{to:?}: no thought");
    }
}

/// Somebody listens on the phone and a television talks on beside them: whether a skill fits what they said is asked once the eyes see no call any more, and not in the middle of it.
#[tokio::test]
async fn beside_a_television_a_call_still_waits_for_its_end() {
    use pai_msgs::SaidTo::{Phone, Radio};
    const S: u64 = 1_000_000;
    let skills = [skill("stand-up", "Somebody has sat for long.", &[], false)];
    let (model, stream) = Picks::stream(&[], &skills);
    let mut stream = stream.only_for_what_it_waits_for();
    picked(&mut stream, 10 * S, &awake(), Fresh::default()).await;
    let before = model.asked().len();
    let mut came = Vec::new();
    for at_s in (20..=56).step_by(6) {
        let to = if at_s == 20 { Phone } else { Radio };
        let view = View {
            on_a_call: at_s <= 38,
            ..awake()
        };
        let fresh = Fresh {
            said_to: vec![(format!("line-{}", at_s * S), to)],
            ..judged(at_s * S, &format!("I sat over it since {at_s}."))
        };
        picked(&mut stream, at_s * S, &view, fresh).await;
        came.push(model.asked().len() - before);
    }
    assert_eq!(came, [0, 0, 0, 0, 0, 1, 1], "{:?}", model.asked());
}

/// Somebody who looks up after a time head down is a change at once, and not with the next whole minute they
/// sit. Going down again is none, nor is a second glance up within the same minute of it.
#[tokio::test]
async fn looking_up_asks_whether_a_skill_fits_at_once() {
    let quiet = skill("quiet-focus", "A warm word once they look up.", &[], false);
    let (model, mut stream) = Picks::stream(&[], &[quiet]);
    const S: u64 = 1_000_000;
    // They sat down and put their head down a minute into the clock. All four steps lie within one whole minute.
    let (since, now) = (60 * S, 780 * S);
    let down = |until: Option<u64>| {
        let mut head = json!({"since_us": since});
        if let Some(until) = until {
            head["until_us"] = json!(until);
        }
        let state = if until.is_some() {
            "at_desk"
        } else {
            "head_down"
        };
        let world = json!({"signals": {"desk": {"state": state, "since_us": until.unwrap_or(since),
            "sitting_since_us": since, "head_down": head}}});
        View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        }
    };
    let steps = [
        ("down", now + S, down(None), 1),
        ("up", now + 5 * S, down(Some(now + 4 * S)), 2),
        ("down again", now + 9 * S, down(None), 2),
        ("a second glance", now + 13 * S, down(Some(now + 12 * S)), 2),
    ];
    for (what, at_us, view, asks) in steps {
        picked(&mut stream, at_us, &view, Fresh::default()).await;
        assert_eq!(model.asked().len(), asks, "{what}: {:?}", model.asked());
    }
    let told = model.asked().pop().unwrap();
    assert!(
        told.contains("before that it was down for 12 min"),
        "{told}"
    );
}

/// A skill whose own number isn't met is left out of the question, and an answer that names it all the same, as the
/// day may, picks nothing. Met, the same answer picks it.
#[tokio::test]
async fn an_answer_counts_only_for_a_skill_that_was_offered() {
    const S: u64 = 1_000_000;
    let mut dance = skill("long-day", "A bow after a long day.", &[], false);
    dance.starts = vec![pai_msgs::SkillStart {
        needs: vec![pai_msgs::SkillNeed::Here {
            for_s: 90,
            away_s: 0,
        }],
        ..Default::default()
    }];
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    for (at_s, offered) in [(660, false), (700, true)] {
        let (model, mut stream) =
            Picks::stream(&["long-day: now."], &[dance.clone(), water.clone()]);
        let world = json!({"here": {"someone": true, "since_us": 600 * S}});
        let view = View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        };
        let fits = picked(&mut stream, at_s * S, &view, Fresh::default()).await;
        assert_eq!(fits.len(), usize::from(offered), "{at_s}");
        let told = model.asked().remove(0);
        assert_eq!(told.contains("\n- long-day: "), offered, "{told}");
        assert!(told.contains("\n- sip-of-water: "), "{told}");
    }
}

/// A skill asked for once a day, or that and with a while between, isn't asked about again in the same evening, also past
/// midnight in its window (Arena, 28 Dec: asked for twice).
#[tokio::test]
async fn a_skill_done_this_evening_is_not_asked_about_again() {
    const S: u64 = 1_000_000;
    let world =
        json!({"here": {"someone": true, "since_us": 9_990 * S, "nobody_since_us": 8_000 * S}});
    let wall_ms = 1_800_000_000_000;
    for (between_s, minute, did_s, asks) in [
        (Some(1_800), 1_320, 3_600, 0),
        (None, 30, 3_600, 0),
        (Some(1_800), 1_320, 25 * 3_600, 1),
    ] {
        let mut lights = skill("evening-lights", "As they come home.", &[], false);
        let night = pai_msgs::SkillNeed::Clock {
            from: 1_200,
            to: 180,
            days: Vec::new(),
        };
        let here = pai_msgs::SkillNeed::Here {
            for_s: 0,
            away_s: 0,
        };
        lights.starts = vec![pai_msgs::SkillStart {
            needs: vec![here, night],
            once: true,
            between_s,
            once_a_day: true,
            ..Default::default()
        }];
        lights.did_ms = Some(wall_ms - did_s * 1_000);
        let (model, mut stream) = Picks::stream(&["evening-lights: now."], &[lights]);
        let view = View {
            now: pai_mind::now::Now::of(&world),
            world: world.clone(),
            clock: Some((minute, 1)),
            wall_ms: Some(wall_ms),
            ..awake()
        };
        let fits = picked(&mut stream, 10_000 * S, &view, Fresh::default()).await;
        let told = model.asked();
        assert_eq!((fits.len(), told.len()), (asks, asks), "{told:?}");
    }
}

/// A skill's own while that is full is asked about then, with nobody there too, where time alone changes
/// nothing. Before that, and once the lamp has done it, nothing is asked: its maker said when.
#[tokio::test]
async fn a_skills_own_while_is_asked_about_once_it_is_full() {
    const S: u64 = 1_000_000;
    let mut blue = skill("empty-room", "A blue light for the empty room.", &[], false);
    blue.starts = vec![pai_msgs::SkillStart {
        needs: vec![pai_msgs::SkillNeed::Gone { for_s: 90 }],
        ..Default::default()
    }];
    let (model, mut stream) = Picks::stream(&[], &[blue.clone()]);
    let world = json!({"here": {"someone": false, "since_us": 600 * S}});
    let view = View {
        now: pai_mind::now::Now::of(&world),
        world,
        wall_ms: Some(1_800_000_000_000),
        ..awake()
    };
    for (at_s, asks) in [(610, 0), (650, 0), (680, 0), (691, 1), (700, 1), (760, 1)] {
        picked(&mut stream, at_s * S, &view, Fresh::default()).await;
        assert_eq!(model.asked().len(), asks, "{at_s}: {:?}", model.asked());
    }
    let told = model.asked().pop().unwrap();
    let line =
        "A blue light for the empty room. Now: nobody there for 91 s, it asks for 90 s (met).";
    assert!(told.contains(line), "{told}");
    blue.did_ms = Some(1_799_999_995_000);
    stream.may_pick(&[blue], None);
    picked(&mut stream, 765 * S, &view, Fresh::default()).await;
    assert_eq!(model.asked().len(), 1, "{:?}", model.asked());
}

/// From the pick until `pai-skills` has kept when it was done, the lamp's own list says it: a skill that goes by numbers isn't
/// asked about again as its run goes on or ends. One that was let go was never done, and by itself that asks nothing.
#[tokio::test]
async fn a_skill_isnt_picked_again_while_its_run_goes_on_or_has_just_ended() {
    const S: u64 = 1_000_000;
    let mut blue = skill("empty-room", "A blue light for the empty room.", &[], false);
    blue.starts = vec![pai_msgs::SkillStart {
        needs: vec![pai_msgs::SkillNeed::Gone { for_s: 90 }],
        ..Default::default()
    }];
    // The last time was for somebody else's going, and the list that is asked stays that old.
    blue.did_ms = Some(1_799_999_000_000);
    let view = |air: &str| {
        let world = json!({"here": {"someone": false, "since_us": 600 * S}, "air": {"feel": air}});
        View {
            now: pai_mind::now::Now::of(&world),
            world,
            wall_ms: Some(1_800_000_000_000),
            ..awake()
        }
    };
    for (went, again) in [
        ("did, your ask", 0),
        ("cut, sleep", 0),
        ("dropped, busy, your ask", 1),
    ] {
        let tea = skill("tea-time", "A word when the tea is ready.", &[], false);
        let (model, mut stream) = Picks::stream(&["empty-room: they left."], &[blue.clone(), tea]);
        let first = picked(&mut stream, 700 * S, &view("fine"), Fresh::default()).await;
        assert_eq!(first.len(), 1, "{went}: {:?}", model.asked());
        let offers = |model: &Picks| {
            let asked = model.asked().pop().unwrap();
            asked.matches("- empty-room: A blue light").count()
        };
        // Under way: a change in the room asks, and it isn't among them.
        picked(&mut stream, 704 * S, &view("stuffy"), Fresh::default()).await;
        assert_eq!(
            (model.asked().len(), offers(&model)),
            (2, 0),
            "{went}: {:?}",
            model.asked()
        );
        let ended = Fresh {
            did: vec![crate::stream::Did {
                at_us: 706 * S,
                ask: first[0].act_request().unwrap().id,
                // As `pai-skills` names the end of a run that spoke; one that didn't is `run`.
                what: "say".into(),
                went: went.into(),
            }],
            ..Fresh::default()
        };
        picked(&mut stream, 706 * S, &view("stuffy"), ended).await;
        assert_eq!(
            model.asked().len(),
            2,
            "{went}: its end is no change: {:?}",
            model.asked()
        );
        picked(&mut stream, 708 * S, &view("fine"), Fresh::default()).await;
        assert_eq!(
            (model.asked().len(), offers(&model)),
            (3, again),
            "{went}: {:?}",
            model.asked()
        );
    }
}

/// The page of the day is written while a skill runs: it is under way still, and isn't offered. Once
/// `pai-skills` has begun anew, nobody will tell how it ended, and it may come again.
#[tokio::test]
async fn a_run_under_way_outlasts_the_page_of_the_day_but_no_new_start_of_the_skills() {
    const S: u64 = 1_000_000;
    let mut blue = skill("empty-room", "A blue light for the empty room.", &[], false);
    blue.starts = vec![pai_msgs::SkillStart {
        needs: vec![pai_msgs::SkillNeed::Gone { for_s: 90 }],
        ..Default::default()
    }];
    let tea = skill("tea-time", "A word when the tea is ready.", &[], false);
    let view = |air: &str| {
        let world = json!({"here": {"someone": false, "since_us": 600 * S}, "air": {"feel": air}});
        View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        }
    };
    let (model, mut stream) = Picks::stream(&["empty-room: they left."], &[blue, tea]);
    stream.skills_run("run-1");
    let offers = |model: &Picks| {
        let asked = model.asked().pop().unwrap();
        asked.matches("- empty-room: A blue light").count()
    };
    let first = picked(&mut stream, 700 * S, &view("fine"), Fresh::default()).await;
    assert_eq!(first.len(), 1, "{:?}", model.asked());
    stream.paged(702 * S);
    // The same start, said each second, ends nothing.
    stream.skills_run("run-1");
    picked(&mut stream, 704 * S, &view("stuffy"), Fresh::default()).await;
    assert_eq!((model.asked().len(), offers(&model)), (2, 0));
    stream.skills_run("run-2");
    picked(&mut stream, 706 * S, &view("fine"), Fresh::default()).await;
    assert_eq!((model.asked().len(), offers(&model)), (3, 1));
}

/// Two skills due in one moment: the one that isn't picked is asked about right after, though nothing in the
/// room changes any more. With none due beside it, or no wish for that one, the question rests.
#[tokio::test]
async fn a_second_skill_due_in_the_same_moment_has_its_turn() {
    const S: u64 = 1_000_000;
    let gone = |name: &str, for_s: u32| {
        let mut skill = skill(name, "For the empty room.", &[], false);
        skill.starts = vec![pai_msgs::SkillStart {
            needs: vec![pai_msgs::SkillNeed::Gone { for_s }],
            ..Default::default()
        }];
        skill
    };
    let words = || skill("tea-time", "A word when the tea is ready.", &[], false);
    let world = json!({"here": {"someone": false, "since_us": 600 * S}, "air": {"feel": "fine"}});
    let view = View {
        now: pai_mind::now::Now::of(&world),
        world,
        ..awake()
    };
    let (both, one) = (
        ["blue-light: they left", "watch: nobody is here"],
        ["blue-light: they left", "none"],
    );
    for (answers, skills, picks, asked) in [
        (both, vec![gone("blue-light", 90), gone("watch", 60)], 2, 2),
        (one, vec![gone("blue-light", 90), gone("watch", 60)], 1, 2),
        // Its time hasn't come yet, and one told in words alone is due by no number.
        (both, vec![gone("blue-light", 90), gone("watch", 900)], 1, 1),
        (both, vec![gone("blue-light", 90), words()], 1, 1),
    ] {
        let (model, mut stream) = Picks::stream(&answers, &skills);
        let mut got = picked(&mut stream, 700 * S, &view, Fresh::default()).await;
        got.extend(picked(&mut stream, 702 * S, &view, Fresh::default()).await);
        let names: Vec<_> = got.iter().map(|fit| fit.skill.name.as_str()).collect();
        let last = skills.last().unwrap();
        assert_eq!(
            (names.len(), model.asked().len()),
            (picks, asked),
            "{names:?}, beside {}: {:?}",
            last.name,
            model.asked()
        );
        if asked == 2 {
            let second = model.asked().pop().unwrap();
            assert!(!second.contains("- blue-light: For"), "{second}");
            assert!(second.contains("- watch: For"), "{second}");
        }
    }
}

/// One whose kinds are each told by a fact, and none is so now, can't be picked: it isn't due beside another, and no second
/// question goes out for it.
#[tokio::test]
async fn one_with_no_kind_that_is_so_is_not_due_beside_another() {
    const S: u64 = 1_000_000;
    let due = |name: &str, steps: &[&str]| {
        let mut skill = skill(name, "For the empty room.", steps, false);
        skill.starts = vec![pai_msgs::SkillStart {
            needs: vec![pai_msgs::SkillNeed::Gone { for_s: 60 }],
            ..Default::default()
        }];
        skill
    };
    for (feel, asks) in [("fine", 1), ("stuffy", 2)] {
        let mut air = due("air", &["stuffy"]);
        air.seen = vec![("stuffy".to_owned(), "air.feel".to_owned())];
        let words = skill("tea-time", "A word when the tea is ready.", &[], false);
        let skills = [due("blue-light", &[]), air, words];
        let (model, mut stream) = Picks::stream(&["blue-light: they left", "none"], &skills);
        let world = json!({"here": {"someone": false, "since_us": 600 * S}, "air": {"feel": feel}});
        let view = View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        };
        for at_s in [700, 702] {
            picked(&mut stream, at_s * S, &view, Fresh::default()).await;
        }
        assert_eq!(model.asked().len(), asks, "{feel}: {:?}", model.asked());
    }
}

/// Two are due and each is refused at once, as while they are on the phone. One that was let go was never done, so it is
/// still due as the other is picked: each has its one turn in this moment, and then the question rests.
#[tokio::test]
async fn two_that_are_let_go_at_once_are_not_picked_in_a_circle() {
    const S: u64 = 1_000_000;
    let due = ["blue-light", "watch"].map(|name| {
        let mut skill = skill(name, "For the empty room.", &[], false);
        skill.starts = vec![pai_msgs::SkillStart {
            needs: vec![pai_msgs::SkillNeed::Gone { for_s: 60 }],
            ..Default::default()
        }];
        skill
    });
    let view = |air: &str| {
        let world = json!({"here": {"someone": false, "since_us": 600 * S}, "air": {"feel": air}});
        View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        }
    };
    let answers = ["blue-light: they left", "watch: nobody is here"].repeat(6);
    let (model, mut stream) = Picks::stream(&answers, &due);
    let (mut picks, mut did) = (Vec::new(), Vec::new());
    let mut plays = async |stream: &mut Stream, air: &str, from_s: u64| {
        for n in 0..80 {
            let now_us = from_s * S + n * 100_000;
            let fresh = Fresh {
                did: std::mem::take(&mut did),
                ..Fresh::default()
            };
            for out in stream.poll(now_us, &view(air), fresh) {
                if let Out::Fits(fit) = out {
                    did.push(crate::stream::Did {
                        at_us: now_us,
                        ask: fit.act_request().unwrap().id,
                        what: "run".into(),
                        went: "dropped, busy, your ask".into(),
                    });
                    picks.push(fit.skill.name.clone());
                }
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        picks.clone()
    };
    let first = plays(&mut stream, "fine", 700).await;
    assert_eq!(first, ["blue-light", "watch"]);
    assert_eq!(model.asked().len(), 2);
    // Something else is so in the room: that is another moment, and each may come again.
    let then = plays(&mut stream, "stuffy", 720).await;
    assert_eq!(then.len(), 4, "{then:?}");
}

/// Three are due, and between two picks the page of the day takes a knock off the list. The moment is the same one, so the first
/// that was picked has had its turn (Reviewer 4 on #13038).
#[tokio::test]
async fn an_entry_that_leaves_the_list_gives_no_skill_a_second_turn() {
    const S: u64 = 1_000_000;
    let due = ["blue-light", "watch", "purr"].map(|name| {
        let mut skill = skill(name, "For the empty room.", &[], false);
        skill.starts = vec![pai_msgs::SkillStart {
            needs: vec![pai_msgs::SkillNeed::Gone { for_s: 60 }],
            ..Default::default()
        }];
        skill
    });
    let world = json!({"here": {"someone": false, "since_us": 600 * S}});
    let view = View {
        now: pai_mind::now::Now::of(&world),
        world,
        ..awake()
    };
    let (model, mut stream) = Picks::stream(&["blue-light: they left", "watch: nobody"], &due);
    let mut fresh = Some(Fresh {
        events: vec!["sudden_sound".into()],
        ..Fresh::default()
    });
    let (mut picks, mut did) = (Vec::new(), Vec::new());
    for n in 0..120 {
        let now_us = 700 * S + n * 100_000;
        let mut fresh = fresh.take().unwrap_or_default();
        fresh.did = std::mem::take(&mut did);
        for out in stream.poll(now_us, &view, fresh) {
            if let Out::Fits(fit) = out {
                // Refused at once, as while they are on the phone: it is still due.
                did.push(crate::stream::Did {
                    at_us: now_us,
                    ask: fit.act_request().unwrap().id,
                    what: "run".into(),
                    went: "dropped, busy, your ask".into(),
                });
                picks.push(fit.skill.name.clone());
                stream.paged(now_us);
            }
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(picks, ["blue-light", "watch"], "{:?}", model.asked());
    let asked = model.asked();
    let offers = |name: &str| asked[2].contains(&format!("- {name}: For the empty room."));
    assert_eq!(
        ["blue-light", "watch", "purr"].map(offers),
        [false, false, true],
        "{}",
        asked[2]
    );
}

/// One told in words alone is due by no number. Picked beside another that is due, it has its one turn too.
#[tokio::test]
async fn one_in_words_alone_has_one_turn_beside_another_that_is_due() {
    const S: u64 = 1_000_000;
    let mut watch = skill("watch", "For the empty room.", &[], false);
    watch.starts = vec![pai_msgs::SkillStart {
        needs: vec![pai_msgs::SkillNeed::Gone { for_s: 60 }],
        ..Default::default()
    }];
    let tea = skill("tea-time", "A word when the tea is ready.", &[], false);
    let world = json!({"here": {"someone": false, "since_us": 600 * S}, "air": {"feel": "fine"}});
    let view = View {
        now: pai_mind::now::Now::of(&world),
        world,
        ..awake()
    };
    let (model, mut stream) = Picks::stream(&["tea-time: it is ready"; 12], &[watch, tea]);
    let mut got = picked(&mut stream, 700 * S, &view, Fresh::default()).await;
    // Let go at once, as they were on the phone, it is on offer again just so.
    let dropped = Fresh {
        did: vec![crate::stream::Did {
            at_us: 701 * S,
            ask: got[0].act_request().unwrap().id,
            what: "tea-time".into(),
            went: "dropped, busy, your ask".into(),
        }],
        ..Fresh::default()
    };
    got.extend(picked(&mut stream, 701 * S, &view, dropped).await);
    // The second question offers the other alone.
    assert_eq!((got.len(), model.asked().len()), (1, 2));
    let second = model.asked().pop().unwrap();
    assert!(!second.contains("- tea-time: A word"), "{second}");
}

/// One without numbers stays among them while it runs, told as that, and not with the parts of the run before.
#[tokio::test]
async fn a_skill_under_way_is_told_as_that() {
    let mut water = skill("sip-of-water", "A hint to drink.", &[], false);
    water.did_ms = Some(1_799_999_000_000);
    water.did_parts = vec![(pai_msgs::DidWhat::Spoke, pai_msgs::Went::Dropped)];
    let (model, mut stream) = Picks::stream(&["sip-of-water: thirsty"], &[water.clone()]);
    let view = |air: &str| View {
        world: json!({"air": {"feel": air}}),
        wall_ms: Some(1_800_000_000_000),
        ..awake()
    };
    let first = picked(&mut stream, 60_000_000, &view("fine"), Fresh::default()).await;
    assert_eq!(first.len(), 1);
    assert!(model.asked()[0].contains("Last run"), "{:?}", model.asked());
    picked(&mut stream, 65_000_000, &view("stuffy"), Fresh::default()).await;
    let told = model.asked().pop().unwrap();
    let line =
        "- sip-of-water: A hint to drink. You last did it 5 s ago, and that is still under way.";
    assert!(told.contains(line), "{told}");
    // Its end was never told, and `pai-skills` has it: that list counts again, with how it went.
    water.did_ms = Some(1_800_000_000_000);
    stream.may_pick(&[water], None);
    let view = View {
        wall_ms: Some(1_800_000_010_000),
        ..view("fine")
    };
    picked(&mut stream, 75_000_000, &view, Fresh::default()).await;
    let told = model.asked().pop().unwrap();
    assert!(
        told.contains("Last run 10 s ago") && !told.contains("that is still under way"),
        "{told}"
    );
}

/// The lamp's own doing is told, but is no change: its body rising, a move under way, its own light.
/// Somebody who comes is one, and so is the air.
#[tokio::test]
async fn the_lamps_own_doing_never_asks_whether_a_skill_fits() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) = Picks::stream(&[], &[water]);
    let world = |share: u64, doing: bool, people: serde_json::Value, air: &str| {
        let doing = if doing {
            json!([{"who": "body", "what": "nod", "since_us": 1_000_000}])
        } else {
            json!([])
        };
        let world = json!({"people": people, "air": {"feel": air}, "self": {"doing": doing,
            "posture": {"stand": "rising", "share": share, "since_us": 1_000_000}}});
        View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        }
    };
    let nobody = json!([]);
    let steps = [
        (world(40, false, nobody.clone(), "fine"), 1),
        (world(46, false, nobody.clone(), "fine"), 1),
        (world(52, true, nobody, "fine"), 1),
        (world(58, false, json!([{"track": "t1"}]), "fine"), 2),
        (world(60, false, json!([{"track": "t1"}]), "stuffy"), 3),
    ];
    for (n, (view, asks)) in steps.into_iter().enumerate() {
        let at_us = 60_000_000 + 1_000_000 * n as u64;
        let picks = picked(&mut stream, at_us, &view, Fresh::default()).await;
        assert!(picks.is_empty(), "{picks:?}");
        assert_eq!(model.asked().len(), asks, "step {n}: {:?}", model.asked());
    }
    let told = model.asked().pop().unwrap();
    assert!(told.contains("Your body: rising, 60% up"), "{told}");
    assert!(told.contains("Stuffiness from CO₂: stuffy."), "{told}");
}

/// Nor what its acts came to, whichever part asked for them, nor work it began by itself: a droop that is
/// under way brought on the next one, and so did a glow that wasn't shown. They are told with the next
/// question. Work that a person asked for is a change.
#[tokio::test]
async fn what_its_own_acts_came_to_never_asks_whether_a_skill_fits() {
    let ill = skill(
        "not-feeling-well",
        "When a part of it has failed.",
        &[],
        false,
    );
    let (model, mut stream) = Picks::stream(&["not-feeling-well: the body has failed"], &[ill]);
    let work = |ask: &str, cause: Option<&str>| View {
        works: serde_json::from_value(json!({"store_id": "5".repeat(32), "since_us": 1, "tasks": [
            {"id": 1, "status": "started", "ask": ask, "line_us": 59_000_000, "cause": cause,
                "skill": "look-for-things", "goal": "look for the keys"}]}))
        .unwrap(),
        ..awake()
    };
    let did = |ask: &str, what: &str, went: &str| Fresh {
        did: vec![crate::stream::Did {
            at_us: 61_000_000,
            ask: ask.into(),
            what: what.into(),
            went: went.into(),
        }],
        ..Fresh::default()
    };
    let picks = picked(&mut stream, 60_000_000, &awake(), Fresh::default()).await;
    assert_eq!(picks.len(), 1, "{picks:?}");
    let ask = picks[0].ask();
    for fresh in [
        did("skill.65-1", "act.sleepy", "dropped, not_there"),
        did("called-7", "light.warm", "dropped, not_shown"),
        did(&ask, "run.not-feeling-well", "did"),
        // What it saw itself, beside an older picture.
        Fresh {
            looked: vec![(61_000_000, "this is different there now: \"a cup\"".into())],
            ..Fresh::default()
        },
    ] {
        let again = picked(&mut stream, 62_000_000, &awake(), fresh).await;
        assert!(again.is_empty(), "{again:?}");
    }
    let own = work(&ask, None);
    picked(&mut stream, 63_000_000, &own, Fresh::default()).await;
    assert_eq!(model.asked().len(), 1, "{:?}", model.asked());
    let theirs = work("line-4-1", Some("line-4"));
    picked(&mut stream, 64_000_000, &theirs, Fresh::default()).await;
    let asked = model.asked();
    assert!(asked.len() >= 2, "{asked:?}");
    for told in [
        "your act: sleepy (dropped, not there)",
        "light.warm",
        "look-for-things (a person asked",
        "this is different there now: ",
    ] {
        assert!(asked[1].contains(told), "{told}: {}", asked[1]);
    }
}

/// What is measured anew with each look is no change: how they sit and for how long they were seen at
/// work. Another work is one, and that it got dark is from the next whole minute on.
#[tokio::test]
async fn a_number_measured_anew_never_asks_whether_a_skill_fits() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) = Picks::stream(&[], &[water]);
    let view = |at_s: u64, work: &str, bad: f64, light: serde_json::Value| {
        let work = json!({"what": work, "last_us": (at_s - 1) * 1_000_000, "for_s": at_s - 60});
        let desk = json!({"state": "at_desk", "since_us": 1, "sitting_since_us": 60_000_000,
            "seen_more": {"work": work},
            // Its eyes go on them for some seconds each minute: that number alone is no change either.
            "last_seen": {"since_us": 60_000_000, "watched_s": at_s / 5},
            "posture": {"window_s": 60, "bad_share": bad, "region": "neck"}});
        let world = json!({"signals": {"desk": desk}, "seen": {"light": light}});
        let now = pai_mind::now::Now::of(&world);
        assert!(now.desk.is_some() && now.eyes.is_some());
        let view = View {
            now,
            world,
            ..awake()
        };
        (at_s * 1_000_000, view)
    };
    let light = json!({"dark": false, "since_us": 1_000_000});
    let dark = json!({"dark": true, "since_us": 124_000_000, "before_us": 1_000_000});
    let steps = [
        (view(120, "computer", 0.5, light), 1),
        (view(125, "computer", 0.6, dark.clone()), 1),
        (view(130, "reading", 0.6, dark.clone()), 2),
        (view(181, "reading", 0.7, dark), 3),
    ];
    for (n, ((at_us, view), asks)) in steps.into_iter().enumerate() {
        let picks = picked(&mut stream, at_us, &view, Fresh::default()).await;
        assert!(picks.is_empty(), "{picks:?}");
        assert_eq!(model.asked().len(), asks, "step {n}: {:?}", model.asked());
    }
    let told = model.asked().pop().unwrap();
    assert!(told.contains("70% was bad for them"), "{told}");
    assert!(
        told.contains("in which your eyes were on them for 36 s in all"),
        "{told}"
    );
    assert!(told.contains("Before your eyes it has been dark"), "{told}");
}

/// While somebody speaks, and while the lamp's own glow lies over their light, nothing has changed for a skill.
/// Their light is a change once they set it.
#[tokio::test]
async fn a_line_under_way_and_the_lamps_glow_never_ask_whether_a_skill_fits() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) = Picks::stream(&[], &[water]);
    let theirs = |level: u8| json!({"on": true, "colour": "warm", "level": level, "whose": "person", "drawn": true});
    let glow = json!({"on": true, "colour": "blue", "level": 2, "whose": "mood", "drawn": true});
    let view = |state: &str, light: serde_json::Value| {
        let world =
            json!({"turn": {"state": state, "since_us": 119_000_000}, "self": {"light": light}});
        let now = pai_mind::now::Now::of(&world);
        assert!(now.light.is_some() && now.turn.is_some());
        View {
            now,
            world,
            ..awake()
        }
    };
    let steps = [
        (view("ended", theirs(3)), 1),
        (view("speaking", theirs(3)), 1),
        (view("pausing", glow.clone()), 1),
        (view("resumed", glow), 1),
        (view("ended", theirs(3)), 1),
        (view("ended", theirs(1)), 2),
    ];
    for (n, (view, asks)) in steps.into_iter().enumerate() {
        let at_us = 120_000_000 + n as u64 * 1_000_000;
        picked(&mut stream, at_us, &view, Fresh::default()).await;
        assert_eq!(model.asked().len(), asks, "step {n}: {:?}", model.asked());
    }
}

/// With nobody there each minute counts while its light burns, so that it can let it go out. Out by a
/// skill, time alone asks nothing more, until somebody is there.
#[tokio::test]
async fn an_empty_room_is_asked_about_while_a_light_burns_in_it() {
    let out = skill("light-out", "Nobody there for ten minutes.", &[], false);
    let (model, mut stream) = Picks::stream(&[], &[out]);
    let view = |at_s: u64, gone: bool, light: serde_json::Value| {
        let desk = json!({"state": if gone { "away" } else { "at_desk" }, "since_us": 1});
        let world = json!({"signals": {"desk": desk}, "people_in_view": u8::from(!gone),
            "seen": {"face_ms_ago": (at_s - 1) * 1_000},
            "air": {"feel": "fine", "since_us": 1},
            "self": {"light": light}});
        let now = pai_mind::now::Now::of(&world);
        assert_eq!(now.unseen.is_some(), gone);
        assert!(now.light.is_some());
        let view = View {
            now,
            world,
            ..awake()
        };
        (at_s * 1_000_000, view)
    };
    let burns = json!({"on": true, "colour": "warm", "level": 3, "whose": "mood", "drawn": true});
    let let_out = json!({"on": true, "colour": "warm", "level": 1, "whose": "skill",
        "skill": "light-out", "drawn": true});
    let steps = [
        (view(600, true, burns.clone()), 1),
        (view(630, true, burns.clone()), 1),
        (view(660, true, burns), 2),
        (view(720, true, let_out.clone()), 3),
        (view(780, true, let_out.clone()), 3),
        (view(7_200, true, let_out.clone()), 3),
        (view(7_260, false, let_out), 4),
    ];
    for (n, ((at_us, view), asks)) in steps.into_iter().enumerate() {
        picked(&mut stream, at_us, &view, Fresh::default()).await;
        assert_eq!(model.asked().len(), asks, "step {n}: {:?}", model.asked());
    }
}

/// Somebody is at the lamp and the desk is empty: that a face passes and is gone makes the room neither empty nor full, whether a
/// light burns or not. Among people that was behind three in ten of these questions (Echo's scene on #13080, 28 Dec).
#[tokio::test]
async fn a_picture_with_no_face_is_no_empty_room() {
    let out = skill("light-out", "Nobody there for ten minutes.", &[], false);
    for on in [true, false] {
        let (model, mut stream) = Picks::stream(&[], std::slice::from_ref(&out));
        for (at_s, someone, faces, asks) in [
            (600, true, 0, 1),
            (605, true, 1, 1),
            (610, true, 0, 1),
            (615, true, 2, 1),
            // They have gone, and faces pass behind.
            (620, false, 0, 2),
            (625, false, 1, 2),
            (630, false, 0, 2),
        ] {
            let world = json!({"signals": {"desk": {"state": "away", "since_us": 1}}, "here": {"someone": someone, "since_us": 1},
                "people_in_view": faces, "seen": {"face_ms_ago": 1_000}, "air": {"feel": "fine", "since_us": 1},
                "self": {"light": {"on": on, "colour": "warm", "level": 3, "whose": "person", "drawn": true}}});
            let now = pai_mind::now::Now::of(&world);
            assert_eq!(now.unseen.is_some(), faces == 0);
            let view = View {
                now,
                world,
                ..awake()
            };
            picked(&mut stream, at_s * 1_000_000, &view, Fresh::default()).await;
            assert_eq!(
                model.asked().len(),
                asks,
                "{at_s}, light {on}: {:?}",
                model.asked()
            );
        }
    }
}

/// A skill may be for somebody who looks up from their work, or for music: whether their head is down
/// and since when, how long music has played and that a part of it isn't well are told as
/// `world/state` has them.
#[tokio::test]
async fn how_they_sit_now_and_music_are_told_to_the_skill_question() {
    let none = serde_json::Value::Null;
    for (state, down, told) in [
        (
            "head_down",
            none.clone(),
            "They have had their head down for 47 min.",
        ),
        // Through a glance up it is one time.
        (
            "head_down",
            json!({"since_us": 0}),
            "They have had their head down for 48 min.",
        ),
        (
            "at_desk",
            none.clone(),
            "They have had their head up for 47 min.",
        ),
        (
            "at_desk",
            json!({"since_us": 0, "until_us": 60_000_000}),
            "They have had their head up for 47 min; before that it was down for 1 min.",
        ),
        (
            "leaning_in",
            none,
            "They have been leaned in close for 47 min.",
        ),
    ] {
        let quiet = skill("quiet-focus", "A warm word once they look up.", &[], false);
        let (model, mut stream) = Picks::stream(&[], &[quiet]);
        let mut desk =
            json!({"state": state, "since_us": 60_000_000, "sitting_since_us": 60_000_000});
        if !down.is_null() {
            desk["head_down"] = down;
        }
        let world = json!({"signals": {"desk": desk}, "heard": {"music_playing_s": 240},
            "self": {"unwell": [{"part": "camera", "level": "error", "says": "does not open",
                "since_us": 60_000_000}]}});
        let now = pai_mind::now::Now::of(&world);
        let view = View {
            now,
            world,
            ..awake()
        };
        picked(&mut stream, 48 * 60_000_000, &view, Fresh::default()).await;
        let asked = model.asked().pop().unwrap();
        assert!(asked.contains(told), "{asked}");
        assert!(
            asked.contains("Music has been playing here for 4 min."),
            "{asked}"
        );
        assert!(
            asked.contains("Not working in you now: camera, for 47 min: does not open"),
            "{asked}"
        );
    }
}

/// That no part is told as not working is told to the skill question while its health is known and each part that isn't well still
/// works: `not-feeling-well` was picked with no part told as not working, nothing saying so (Finn, 31 Dec, #13317).
#[tokio::test]
async fn that_no_part_told_as_not_working_is_told_to_the_skill_question() {
    let slow = json!({"part": "seen", "level": "warn", "since_us": 60_000_000,
        "says": "the perception service is busy or unreachable: its frames are held back"});
    let seated = json!({"part": "body", "level": "warn", "says": "seated: the elbow sat down hot twice in an hour",
        "since_us": 60_000_000});
    let deaf = json!({"part": "name", "level": "warn", "says": "no sound reaches it", "since_us": 60_000_000});
    let down = json!({"part": "camera", "level": "error", "says": "does not open", "since_us": 60_000_000});
    // The words themselves, not the constant: a test that builds them from it passes on any wording.
    let none = "No part of you is told as not working now.".to_owned();
    let long = json!({"part": "body", "level": "warn", "since_us": 60_000_000,
        "says": "its elbow pushed as hard as it may and did not move, in two long rests' tries: the lamp stays folded"});
    let beside = "No part of you is told as not working now (seen: the perception service is busy or unreachable).".to_owned();
    let both =
        "No part of you is told as not working now (body: seated; name: no sound reaches it)."
            .to_owned();
    let named = "No part of you is told as not working now (body).".to_owned();
    for (lamp, told) in [
        (json!({"health": "ok", "unwell": []}), Some(&none)),
        (
            json!({"health": "warn:seen", "unwell": [slow]}),
            Some(&beside),
        ),
        (
            json!({"health": "warn:body", "unwell": [seated, deaf]}),
            Some(&both),
        ),
        (
            json!({"health": "warn:body", "unwell": [long]}),
            Some(&named),
        ),
        // One part down beside a slow one: none is told, whatever the health's code says.
        (json!({"health": "warn:seen", "unwell": [slow, down]}), None),
        (
            json!({"health": "error:camera", "unwell": [down, slow]}),
            None,
        ),
        (json!({"health": "stale:voice", "unwell": []}), None),
        (json!({}), None),
    ] {
        let unwell = skill(
            "not-feeling-well",
            "Droops once, when a part of the lamp itself has failed.",
            &[],
            false,
        );
        let (model, mut stream) = Picks::stream(&[], &[unwell]);
        let world = json!({"self": lamp.clone()});
        let now = pai_mind::now::Now::of(&world);
        let view = View {
            now,
            world,
            ..awake()
        };
        picked(&mut stream, 48 * 60_000_000, &view, Fresh::default()).await;
        let asked = model.asked().pop().unwrap();
        let said = "told as not working now";
        match told {
            Some(line) => {
                assert!(asked.contains(line.as_str()), "{lamp}: {asked}");
                // Among the facts of now.
                assert!(asked.find(said) > asked.find("Now:"), "{asked}");
            }
            None => assert!(!asked.contains(said), "{lamp}: {asked}"),
        }
    }
}

/// A change of the lamp's health is told to the skill question in the words of now, not as the world's code: "health (warn:seen)"
/// stood among what had just happened when `not-feeling-well` was picked with every part still working (Finn, 31 Dec, #13317).
#[tokio::test]
async fn a_change_of_health_is_told_in_words_to_the_skill_question() {
    // The words themselves, not built from the code's constants.
    for (code, words) in [
        (
            "warn:seen",
            "health: working in you, but not as it should: seen",
        ),
        (
            "warn",
            "health: a part of you is working, but not as it should",
        ),
        ("error:camera", "health: not working in you now: camera"),
        ("stale:voice", "health: not working in you now: voice"),
        ("error", "health: a part of you is not working now"),
        ("ok", "health: no part of you is told as not working now"),
        ("odd", "health (odd)"),
    ] {
        assert_eq!(crate::fits::health_told(code), words, "{code}");
    }
    let unwell = skill(
        "not-feeling-well",
        "Droops once, when a part of the lamp itself has failed.",
        &[],
        false,
    );
    let (model, mut stream) = Picks::stream(&[], &[unwell]);
    let slow = json!({"part": "seen", "level": "warn", "since_us": 60_000_000,
        "says": "the perception service is busy or unreachable: its frames are held back"});
    let world = json!({"self": {"health": "warn:seen", "unwell": [slow]}});
    let view = View {
        now: pai_mind::now::Now::of(&world),
        world,
        ..awake()
    };
    let fresh = Fresh {
        events: vec![crate::fits::health_told("warn:seen")],
        ..Fresh::default()
    };
    picked(&mut stream, 48 * 60_000_000, &view, fresh).await;
    let asked = model.asked().pop().unwrap();
    // Among the day so far, as a thought has had it by the time the question is asked.
    assert!(
        asked.contains("  - health: working in you, but not as it should: seen"),
        "{asked}"
    );
    assert!(!asked.contains("warn:seen"), "{asked}");
}

/// Whether they are alone, and which accounts are linked, is told to the skill question: "a few minutes at
/// the desk, alone" left the model guessing at both. An account linked since asks it anew.
#[tokio::test]
async fn who_else_is_there_and_what_is_linked_is_told_to_the_skill_question() {
    let agenda = skill(
        "morning-agenda",
        "Reads them the day's calendar.",
        &[],
        false,
    );
    let (model, mut stream) = Picks::stream(&[], &[agenda]);
    let one = json!([{"track": "t1"}]);
    let two = json!([{"track": "t1"}, {"track": "t2"}]);
    let calendar = || Some(vec!["Google Calendar".to_owned()]);
    let steps = [
        (&one, None, 1),
        (&one, Some(Vec::new()), 2),
        (&one, calendar(), 3),
        (&one, calendar(), 3),
        (&two, calendar(), 4),
    ];
    for (n, (people, linked, asks)) in steps.into_iter().enumerate() {
        let world = json!({"people": people});
        let view = View {
            now: pai_mind::now::Now::of(&world),
            world,
            linked: linked.clone(),
            ..awake()
        };
        let at_us = 60_000_000 + 1_000_000 * n as u64;
        picked(&mut stream, at_us, &view, Fresh::default()).await;
        assert_eq!(model.asked().len(), asks, "step {n}: {:?}", model.asked());
        let told = model.asked().pop().unwrap();
        assert_eq!(
            told.contains("Nobody else is in view."),
            *people == one,
            "{told}"
        );
        assert_eq!(told.contains("No account is linked"), n == 1, "{told}");
        let reads = "Linked accounts, which your skills can read: Google Calendar.";
        assert_eq!(told.contains(reads), n > 1, "{told}");
    }
}

/// Beside a skill's own sentence stands how long ago it was done, as `pai-skills` keeps it, whoever
/// asked for it and whichever program started since. A clock set back tells none.
#[tokio::test]
async fn a_skill_is_told_with_how_long_ago_it_was_done() {
    for (did_ms, told_so) in [
        (Some(880_000), true),
        (Some(2_000_000), false),
        (None, false),
    ] {
        let mut water = skill("sip-of-water", "A hint to drink.", &[], false);
        water.did_ms = did_ms;
        let mut plan = skill("tomorrows-plan", "Their next day.", &[], false);
        plan.did_ms = Some(100_000);
        let (model, mut stream) = Picks::stream(&["none"], &[plan, water]);
        let view = View {
            wall_ms: Some(1_000_000),
            ..awake()
        };
        picked(&mut stream, 60_000_000, &view, Fresh::default()).await;
        let told = model.asked().pop().unwrap();
        let ago = "- sip-of-water: A hint to drink. You last did it 2 min ago.\n";
        assert_eq!(told.contains(ago), told_so, "{told}");
        // Which of them came last is told with the moment.
        let last = match told_so {
            true => "\nThe most recent of these was sip-of-water, 2 min ago.\n",
            false => "\nThe most recent of these was tomorrows-plan, 15 min ago.\n",
        };
        assert!(told.contains(last), "{told}");
        assert_eq!(
            told.matches("The most recent of these").count(),
            1,
            "{told}"
        );
    }
}

#[tokio::test]
async fn the_most_recent_skill_is_named_without_claiming_it_finished() {
    use pai_msgs::{DidWhat, Went};
    for (said, moved, outcome) in [
        (Went::Did, Went::Did, "speech completed, movement completed"),
        (
            Went::Did,
            Went::Cut,
            "speech completed, movement was stopped",
        ),
        (
            Went::Dropped,
            Went::Dropped,
            "speech did not start, movement did not start",
        ),
    ] {
        let mut water = skill("sip-of-water", "A hint to drink.", &[], false);
        water.did_ms = Some(820_000);
        water.did_parts = vec![(DidWhat::Spoke, said), (DidWhat::Moved, moved)];
        let (model, mut stream) = Picks::stream(&["none"], &[water]);
        let view = View {
            wall_ms: Some(1_000_000),
            ..awake()
        };
        picked(&mut stream, 60_000_000, &view, Fresh::default()).await;
        let told = model.asked().pop().unwrap();
        assert!(
            told.contains(&format!("Last run 3 min ago, {outcome}.")),
            "{told}"
        );
        assert!(
            told.contains("The most recent of these was sip-of-water, 3 min ago."),
            "{told}"
        );
        assert!(!told.contains("You last did it"), "{told}");
    }
}

/// How a hint it gave was taken is told with the next question: told only when it was, the model came with
/// another every quarter of an hour to somebody who took no notice. One that never ran isn't told, nor
/// anything from before a forget.
#[tokio::test]
async fn how_a_skill_was_taken_is_told_to_the_skill_question() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let picks_all = ["sip-of-water: they are thirsty", "sip-of-water: again"];
    let (model, mut stream) = Picks::stream(&picks_all, &[water]);
    let at = |drank_us: Option<u64>| {
        let world = json!({"signals": {"desk": {"state": "at_desk", "since_us": 1_000_000,
            "sitting_since_us": 1_000_000,
            "last_seen": {"since_us": 1_000_000, "drank_us": drank_us}}}});
        View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        }
    };
    let ended = |ask: String, at_us: u64, went: &str| Fresh {
        did: vec![crate::stream::Did {
            at_us,
            ask,
            what: "run".into(),
            went: went.into(),
        }],
        ..Fresh::default()
    };
    let first = picked(&mut stream, 60_000_000, &at(None), Fresh::default()).await;
    let did = ended(first[0].ask(), 62_000_000, "did, your ask");
    let second = picked(&mut stream, 180_000_000, &at(None), did).await;
    let what = "What you did of these since they sat down, and what they did then: sip-of-water";
    let told = model.asked().pop().unwrap();
    let so = format!("{what} 1 min ago: nothing seen or heard of it yet.\n");
    assert!(told.contains(&so), "{told}");
    let dropped = ended(second[0].ask(), 182_000_000, "dropped, on_a_call, your ask");
    picked(&mut stream, 360_000_000, &at(Some(122_000_000)), dropped).await;
    let told = model.asked().pop().unwrap();
    let so = format!("{what} 4 min ago: they drank 1 min later.\n");
    assert!(told.contains(&so), "{told}");
    stream.forget_said();
    picked(&mut stream, 420_000_000, &at(None), Fresh::default()).await;
    let told = model.asked().pop().unwrap();
    assert!(!told.contains(what), "{told}");
}

/// While the slide is shut or the lamp is muted it knows nothing of the moment and nobody would hear a
/// hint: none is picked, so none is lost and none is made up for (#9053). Open again, the moment is
/// weighed anew, as it is then.
#[tokio::test]
async fn no_skill_is_picked_while_the_senses_are_shut() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) = Picks::stream(&["none"], &[water]);
    let shut = View {
        closed: true,
        ..awake()
    };
    picked(&mut stream, 60_000_000, &shut, Fresh::default()).await;
    assert!(model.asked().is_empty());
    picked(&mut stream, 120_000_000, &awake(), Fresh::default()).await;
    assert_eq!(model.asked().len(), 1);
}

/// That somebody is in need is told to the skill question as it is to a step, with none of the words
/// they said: a hint about water has no place beside them.
#[tokio::test]
async fn that_somebody_is_in_need_is_told_to_the_skill_question() {
    for said_us in [None, Some(60_000_000)] {
        let water = skill("sip-of-water", "A hint to drink.", &[], false);
        let (model, mut stream) = Picks::stream(&[], &[water]);
        let world = json!({"signals": {"in_need_us": said_us}});
        let view = View {
            in_need_us: said_us,
            world,
            ..awake()
        };
        picked(&mut stream, 5 * 60_000_000, &view, Fresh::default()).await;
        let asked = model.asked().pop().unwrap();
        let told = "Somebody is in need: 4 min ago they said words that may mean";
        assert_eq!(asked.contains(told), said_us.is_some(), "{asked}");
    }
}

/// That somebody has just left the desk, how the air feels and since when are told to the skill question
/// in plain words, and to it alone: the talk has the air among its own facts.
#[tokio::test]
async fn who_has_just_left_the_desk_and_how_the_air_is_are_told_to_the_skill_question() {
    let left = json!({"signals": {"stood_up": {"sitting_s": 7_260, "side": "left"}}});
    let air = |air: serde_json::Value| json!({"air": air});
    let unknown = air(json!({"feel": "unknown"}));
    for (world, told) in [
        (
            left,
            "Someone has just stood up and left the desk, after sitting there for 2 h 1 min.\n",
        ),
        (
            air(
                json!({"feel": "stuffy", "co2_ppm": 1_300, "since_us": 60_000_000, "stuffy_since_us": 60_000_000}),
            ),
            "Stuffiness from CO₂: stuffy for 6 min.\n",
        ),
        (
            air(json!({"feel": "very_stuffy"})),
            "Stuffiness from CO₂: very stuffy.\n",
        ),
        (
            air(json!({"feel": "fresh", "dust":"dusty"})),
            "Stuffiness from CO₂: not stuffy.\nThe air is dusty.\n",
        ),
        (
            air(json!({"feel": "unknown", "dust":"dusty"})),
            "The air is dusty.\n",
        ),
        (
            air(json!({"feel": "stuffy", "dust":"not_elevated"})),
            "Stuffiness from CO₂: stuffy.\nFine dust is not elevated.\n",
        ),
        (
            air(json!({"feel": "fresh", "dust":"not_elevated"})),
            "Stuffiness from CO₂: not stuffy.\nFine dust is not elevated.\n",
        ),
        (
            air(json!({"feel": "unknown", "dust":"not_elevated"})),
            "Fine dust is not elevated.\n",
        ),
        (
            air(json!({"feel": "stuffy", "dust":"dusty"})),
            "Stuffiness from CO₂: stuffy.\nThe air is dusty.\n",
        ),
        (unknown, ""),
    ] {
        let water = skill("sip-of-water", "A hint to drink.", &[], false);
        let (model, mut stream) = Picks::stream(&[], &[water]);
        let now = pai_mind::now::Now::of(&world);
        assert_eq!(now.words(420_000_000), "");
        let view = View {
            now,
            world,
            ..awake()
        };
        picked(&mut stream, 420_000_000, &view, Fresh::default()).await;
        let asked = model.asked().pop().unwrap();
        match told {
            "" => assert!(!asked.contains("The air"), "{asked}"),
            told => assert!(asked.contains(told), "{asked}"),
        }
    }
}

/// The same sample reaches the ordinary step and the skill question. The time
/// since the CO₂ band changed cannot tell how long the dust has been there.
#[tokio::test]
async fn the_air_at_87_is_dusty_to_both_questions_even_with_good_co2() {
    for (ppm, feel, ordinary, spoken) in [
        (560, "fresh", "not_stuffy", "not stuffy"),
        (900, "fine", "fine", "fine"),
    ] {
        let world = json!({"air":{"feel":feel,"co2_ppm":ppm,"since_us":60_000_000,
            "dust":"dusty","pm2_5_ug_m3":87.0,
            "pm2_5_times_dust_mark":pai_msgs::AirDust::times_mark(Some(87.0))}});
        let picture: serde_json::Value = serde_json::from_str(&picture(&world)).unwrap();
        let air = &picture["air"];
        assert_eq!(air["stuffiness_from_co2"], ordinary);
        assert_eq!(air["dust"], "dusty");
        assert_eq!(air["pm2_5_ug_m3"], 87.0);
        assert_eq!(air["co2_ppm"], ppm);
        let dust = skill("dusty-air", "A word about dust.", &[], false);
        let (model, mut stream) = Picks::stream(&[], &[dust]);
        let view = View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        };
        picked(&mut stream, 420_000_000, &view, Fresh::default()).await;
        let asked = model.asked().pop().unwrap();
        assert!(
            asked.contains(&format!("Stuffiness from CO₂: {spoken} for 6 min.")),
            "{asked}"
        );
        assert!(asked.contains(&format!("CO₂: {ppm} ppm.")), "{asked}");
        assert!(asked.contains("The air is dusty."), "{asked}");
        assert!(asked.contains("PM2.5: 87 µg/m³"), "{asked}");
        assert!(
            asked.contains(air["pm2_5_vs_dust_mark"].as_str().unwrap()),
            "{asked}"
        );
        assert!(
            !asked.contains("The air is fresh") && !asked.contains("The air is fine"),
            "{asked}"
        );
    }
}

#[tokio::test]
async fn the_dust_band_changes_the_skill_question_but_each_new_number_does_not() {
    let dust = skill("dusty-air", "A word about dust.", &[], false);
    let (model, mut stream) = Picks::stream(&[], &[dust]);
    for (n, (band, reading, asks)) in [
        ("not_elevated", 20, 1),
        ("dusty", 40, 2),
        ("dusty", 45, 2),
        ("not_elevated", 20, 3),
    ]
    .into_iter()
    .enumerate()
    {
        let world = json!({"air":{"feel":"fresh", "dust":band, "pm2_5_ug_m3":reading}});
        let view = View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        };
        picked(
            &mut stream,
            60_000_000 + n as u64 * 1_000_000,
            &view,
            Fresh::default(),
        )
        .await;
        assert_eq!(model.asked().len(), asks, "step {n}: {:?}", model.asked());
    }
}

/// With no skill that is on there is nothing to ask, nor asleep.
#[tokio::test]
async fn whether_a_skill_fits_is_not_asked_asleep_or_with_no_skill_on() {
    let (model, mut stream) = Picks::stream(&["sip-of-water"], &[]);
    assert!(
        picked(&mut stream, 60_000_000, &awake(), Fresh::default())
            .await
            .is_empty()
    );
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    stream.may_pick(&[water], None);
    let asleep = View {
        awake: false,
        ..awake()
    };
    assert!(
        picked(&mut stream, 60_000_000, &asleep, Fresh::default())
            .await
            .is_empty()
    );
    assert!(model.asked().is_empty(), "{:?}", model.asked());
}

/// A pick runs as a step's own does, by `act/request`; it is told as under way, so it isn't picked
/// again, and what became of it stands where it was picked.
#[tokio::test]
async fn a_skill_that_fits_is_asked_for_once_and_told_with_what_became_of_it() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let picked_so = &["**sip-of-water**: their throat is dry"];
    let (model, mut stream) = Picks::stream(picked_so, &[water]);
    let picks = picked(&mut stream, 60_000_000, &awake(), Fresh::default()).await;
    assert_eq!(picks.len(), 1, "{picks:?}");
    let act = picks[0].act_request().expect("an act");
    act.check().unwrap();
    assert_eq!(act.from, pai_msgs::ActFrom::Thought);
    assert_eq!(
        (act.action.kind, act.action.what.as_str()),
        (Kind::Skill, "sip-of-water")
    );
    assert_eq!(
        json!(act.action.args),
        json!({"why": "their throat is dry"}),
        "its line is told why"
    );
    assert_eq!(act.cause.as_deref(), Some(picks[0].id.as_str()));
    assert!(picks[0].skill_request().is_none(), "no agent does it");
    let told = stream.history();
    let told: Vec<&str> = told.iter().map(|(words, _)| words.as_str()).collect();
    let told = told.join("\n") + model.asked().last().unwrap();
    let line = judged(61_000_000, "Hm.");
    let ended = Fresh {
        did: vec![crate::stream::Did {
            at_us: 62_000_000,
            ask: act.id.clone(),
            what: "sip-of-water".into(),
            went: "did, your ask".into(),
        }],
        ..line
    };
    assert!(
        picked(&mut stream, 62_000_000, &awake(), ended)
            .await
            .is_empty()
    );
    let asked = model.asked();
    let last = asked.last().unwrap();
    assert_eq!(
        last.matches("skill sip-of-water").count(),
        1,
        "{told}\n---\n{last}"
    );
    assert!(
        last.contains("did, your ask") && !last.contains("under way"),
        "{last}"
    );
}

/// "Let me know when the music stops": the question comes as it stops, with nothing else changed, and is told that it
/// did and when. While it plays on, and while it has stopped, time alone asks nothing more.
#[tokio::test]
async fn what_waits_for_the_music_to_stop_is_asked_as_it_stops() {
    struct Hears(Mutex<Vec<String>>);
    impl Model for Hears {
        fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
            let told = ask.messages[0]["content"].as_str().unwrap_or_default();
            let answer = if told.contains("This is what you wait for") {
                self.0.lock().unwrap().push(told.to_owned());
                match told.contains("Music was playing here, and stopped 6 s ago.") {
                    true => "1: the music, it stopped: yes",
                    false => "1: the music, it plays on: not yet",
                }
            } else {
                RECORD
            };
            let (tx, rx) = tokio::sync::mpsc::channel(4);
            tx.try_send(Piece::Text(answer.to_owned())).unwrap();
            tx.try_send(Piece::Done).unwrap();
            rx
        }
    }
    let model = std::sync::Arc::new(Hears(Mutex::default()));
    let mut stream = Stream::new(model.clone(), "opening".into());
    let with = |heard: serde_json::Value| View {
        once: vec![crate::once::Once {
            back: pai_msgs::memory_asked::TakeBack::of(Some("p-ana"), 7),
            what: "what they asked you to do once".into(),
            waits: "\"when the music stops\". Asked by them, 1 min ago.".into(),
        }],
        world: json!({"people": [], "heard": heard}),
        ..awake()
    };
    let mut said = Vec::new();
    for (at_s, heard) in [
        (70, json!({"music_playing_s": 40})),
        (75, json!({"music_playing_s": 45})),
        (81, json!({"music_stopped_ms_ago": 6_000})),
        (85, json!({"music_stopped_ms_ago": 10_000})),
    ] {
        for _ in 0..10 {
            for out in stream.poll(at_s * 1_000_000, &with(heard.clone()), Fresh::default()) {
                if let Out::Once(_) = out {
                    said.push(at_s);
                }
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
    assert_eq!(said, [81]);
    let asked = model.0.lock().unwrap();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[0].contains("Music has been playing here for 40 s."));
    assert!(asked[1].contains("Music was playing here, and stopped 6 s ago."));
}

/// "Remind me when I'm back": whether they are is a question of its own, asked only while something waits and once the
/// facts have changed. What is due is said once, by the talk that names it, and again only if nobody heard it.
#[tokio::test]
async fn what_waits_for_something_is_said_once_it_has_happened() {
    use pai_msgs::memory_asked::TakeBack;
    struct Sees(Mutex<Vec<String>>);
    impl Model for Sees {
        fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
            let told = ask.messages[0]["content"].as_str().unwrap_or_default();
            let waits = told.contains("This is what you wait for");
            let answer = if waits {
                self.0.lock().unwrap().push(told.to_owned());
                match told.contains("and see them again.") {
                    true => "1: them being back, they came in just now: yes",
                    false => "1: them being back, nobody came: not yet",
                }
            } else {
                RECORD
            };
            let (tx, rx) = tokio::sync::mpsc::channel(4);
            tokio::spawn(async move {
                if waits {
                    tokio::time::sleep(Duration::from_millis(40)).await;
                }
                let _ = tx.send(Piece::Text(answer.to_owned())).await;
                let _ = tx.send(Piece::Done).await;
            });
            rx
        }
    }
    let model = std::sync::Arc::new(Sees(Mutex::default()));
    let mut stream = Stream::new(model.clone(), "opening".into());
    let once = |since: &str| crate::once::Once {
        back: TakeBack::of(Some("p-ana"), 7),
        what: "what they asked you to do once, and now is when: \"When I'm back: call\"".into(),
        waits: format!("\"When I'm back\". Asked by them, 45 min ago. {since}"),
    };
    async fn said(
        stream: &mut Stream,
        now_us: u64,
        view: &View,
        ended: Vec<(String, bool)>,
    ) -> Vec<pai_msgs::ActRequest> {
        let mut fresh = Some(Fresh {
            ended,
            ..Fresh::default()
        });
        let mut said = Vec::new();
        for _ in 0..20 {
            for out in stream.poll(now_us, view, fresh.take().unwrap_or_default()) {
                if let Out::Once(act) = out {
                    said.push(*act);
                }
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        said
    }
    // Nothing waits: nothing is asked.
    assert!(
        said(&mut stream, 60_000_000, &awake(), Vec::new())
            .await
            .is_empty()
    );
    assert!(model.0.lock().unwrap().is_empty());
    let away = View {
        once: vec![once("You don't see them now.")],
        world: json!({"people": []}),
        ..awake()
    };
    for now_us in [70_000_000, 71_000_000] {
        assert!(
            said(&mut stream, now_us, &away, Vec::new())
                .await
                .is_empty()
        );
    }
    assert_eq!(model.0.lock().unwrap().len(), 1, "nothing changed");
    let back = |track: &str| View {
        once: vec![once(
            "Since then you had not seen them for 42 min, and see them again.",
        )],
        world: json!({"people": [{"track": track, "person": "p-ana"}]}),
        ..awake()
    };
    let acts = said(&mut stream, 80_000_000, &back("f1"), Vec::new()).await;
    assert_eq!(acts.len(), 1, "{acts:?}");
    acts[0].check().unwrap();
    assert_eq!(acts[0].action.kind, Kind::Talk);
    assert!(acts[0].action.what.contains("When I'm back: call"));
    // It names what it does, so that the voice can look once more before the first word.
    let named = acts[0].action.args[pai_msgs::MindTalk::ASKED].clone();
    assert_eq!(named, json!(TakeBack::of(Some("p-ana"), 7)));
    assert_eq!(
        stream.heard_once(&back("f1")),
        None,
        "nobody has heard it yet"
    );
    // On its way, it isn't said again, whatever changes; nor once somebody heard it.
    let ended = |heard| vec![(acts[0].id.clone(), heard)];
    assert!(
        said(&mut stream, 90_000_000, &back("f2"), Vec::new())
            .await
            .is_empty()
    );
    // Nor while memory reads its pages anew after a forget: a list that isn't known is no empty one.
    let unknown = View {
        once: Vec::new(),
        pages_out: true,
        ..back("f2")
    };
    for (now_us, view) in [(91_000_000, &unknown), (92_000_000, &back("f4"))] {
        let again = said(&mut stream, now_us, view, Vec::new()).await;
        assert!(again.is_empty(), "{again:?}");
    }
    assert!(
        said(&mut stream, 230_000_000, &back("f3"), ended(true))
            .await
            .is_empty()
    );
    // However late its end came, it is to be taken back for as long as memory has it.
    let heard = Some(TakeBack::of(Some("p-ana"), 7));
    assert_eq!(stream.heard_once(&back("f3")), heard);
    assert_eq!(stream.heard_once(&awake()), None, "it is off the list");
    // One that memory won't give up holds up no other: each in its turn.
    let both = || {
        let mut view = back("f3");
        let mut second = once("Since then you had not seen them for 42 min, and see them again.");
        second.back = TakeBack::of(Some("p-ana"), 8);
        view.once.push(second);
        view
    };
    let second = said(&mut stream, 230_300_000, &both(), Vec::new()).await;
    assert_eq!(second.len(), 1, "{second:?}");
    let told = vec![(second[0].id.clone(), true)];
    assert!(
        said(&mut stream, 230_600_000, &both(), told)
            .await
            .is_empty()
    );
    let turns = [(); 3].map(|()| stream.heard_once(&both()).unwrap().id);
    assert_eq!(turns, [7, 8, 7]);
    // Nobody heard a word of it: it is due still.
    let lost = said(&mut stream, 231_000_000, &back("f4"), ended(false)).await;
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert_ne!(lost[0].id, acts[0].id);
    assert_eq!(stream.heard_once(&back("f4")), None);
    // A bell while the question is out begins a step and is over with it: the next question hears of it all the same.
    let mut stream = Stream::new(model.clone(), "opening".into());
    model.0.lock().unwrap().clear();
    let _ = stream.poll(60_000_000, &away, Fresh::default());
    let bell = Fresh {
        events: vec!["the doorbell rang".into()],
        ..Fresh::default()
    };
    let _ = stream.poll(61_000_000, &away, bell);
    for _ in 0..2 {
        said(&mut stream, 62_000_000, &away, Vec::new()).await;
    }
    let asked = model.0.lock().unwrap().clone();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[1].contains("the doorbell rang"), "{asked:?}");
    // The question gets no answer: it is asked again once a step has one, though nothing else has changed.
    struct Fails(std::sync::atomic::AtomicUsize);
    impl Model for Fails {
        fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
            let told = ask.messages[0]["content"].as_str().unwrap_or_default();
            let waits = told.contains("This is what you wait for");
            let first = waits && self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0;
            let answer = if waits {
                "1: them being back, they are here: yes"
            } else {
                RECORD
            };
            let (tx, rx) = tokio::sync::mpsc::channel(4);
            tokio::spawn(async move {
                let piece = match first {
                    true => Piece::Failed("busy".into()),
                    false => Piece::Text(answer.to_owned()),
                };
                let _ = tx.send(piece).await;
                let _ = tx.send(Piece::Done).await;
            });
            rx
        }
    }
    let fails = std::sync::Arc::new(Fails(Default::default()));
    let mut stream = Stream::new(fails.clone(), "opening".into());
    let mut acts = Vec::new();
    for now_us in [60_000_000, 60_500_000, 61_000_000, 90_000_000, 90_500_000] {
        acts.extend(said(&mut stream, now_us, &back("f1"), Vec::new()).await);
    }
    assert_eq!(acts.len(), 1, "{acts:?}");
    assert_eq!(fails.0.load(std::sync::atomic::Ordering::SeqCst), 2);
    // Taken back while the question is out, it isn't said.
    let mut stream = Stream::new(model, "opening".into());
    assert!(
        stream
            .poll(60_000_000, &back("f1"), Fresh::default())
            .iter()
            .all(|out| !matches!(out, Out::Once(_)))
    );
    let gone = View {
        once: Vec::new(),
        ..back("f1")
    };
    assert!(
        said(&mut stream, 60_100_000, &gone, Vec::new())
            .await
            .is_empty()
    );
}

/// Somebody speaks while the question is out ("stop", "no more of that"): its answer, given without
/// their words, starts nothing, and it is asked anew with them. A pick says when it was asked, so that a
/// stop by a hand, which has no words, holds it too.
#[tokio::test]
async fn what_was_said_since_it_was_asked_takes_a_pick_back() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) =
        Picks::stream(&["sip-of-water", "none"], std::slice::from_ref(&water));
    let view = awake();
    // Asked, and before its answer is read the line is there.
    asks_a_skill(&mut stream, 60_000_000, &view).await;
    let_pass(20).await;
    let stop = worded(61_000_000, "Stop. Leave me alone.");
    let picks = picked(&mut stream, 61_000_000, &view, stop).await;
    assert!(picks.is_empty(), "{picks:?}");
    // Whom it was for isn't known yet: the pick waits for that, and nothing is asked before.
    assert_eq!(model.asked().len(), 1, "{:?}", model.asked());
    let whom = Fresh {
        called: judged(61_000_000, "").called,
        ..Fresh::default()
    };
    let picks = picked(&mut stream, 61_500_000, &view, whom).await;
    assert!(picks.is_empty(), "{picks:?}");
    let asked = model.asked();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[1].contains("Leave me alone"), "{asked:?}");

    let (_model, mut stream) = Picks::stream(&["sip-of-water"], &[water]);
    asks_a_skill(&mut stream, 60_000_000, &view).await;
    let_pass(20).await;
    let picks = picked(&mut stream, 63_000_000, &view, Fresh::default()).await;
    assert_eq!(picks[0].act_request().unwrap().at_us, 60_000_000);
}

/// A pat while a question is out that has no word of it. Whatever it answers, it is asked once more at once, with the pat: a "none" didn't know of it, and a skill picked before
/// it doesn't begin. And not a second time behind the thought that the pat begins. Let go for what happened, 28 of 160 questions in an hour
/// were thrown away and 23 of them put again within five seconds (31 December, #13331).
#[tokio::test]
async fn what_happens_ends_no_question_but_a_pick_is_held_against_it() {
    const S: u64 = 1_000_000;
    let water = "sip-of-water: they are dry";
    for (answers, asks, picks) in [(["none", water], 2, 1), ([water, "none"], 2, 0)] {
        let (model, may, mut stream) = Slow::stream(&answers);
        may.add_permits(1);
        asks_a_skill(&mut stream, 60 * S, &awake()).await;
        let pat = Fresh {
            events: vec!["petted (head)".into()],
            ..Fresh::default()
        };
        // Answered before the thought that the pat begins has come.
        let came = picked(&mut stream, 61 * S, &awake(), pat).await;
        let asked = model.asked();
        assert_eq!((asked.len(), came.len()), (asks, picks), "{asked:?}");
        may.add_permits(1);
        let came = picked(&mut stream, 63 * S, &awake(), Fresh::default()).await;
        assert_eq!((model.asked().len(), came.len()), (asks, 0), "{answers:?}");
        assert!(!asked[0].contains("petted") && asked[1].contains("petted (head)"));
    }
}

/// A skill for a pat that comes while an older question is out is picked behind that, and a second pat asks again.
#[tokio::test]
async fn a_pat_while_a_question_is_out_brings_its_skill() {
    let pats = skill("purr", "Purrs, for somebody who pats its head.", &[], false);
    let (model, mut stream) = Picks::stream(&["none", "purr"], &[pats]);
    asks_a_skill(&mut stream, 60_000_000, &awake()).await;
    // The question goes out in a task of its own, so it may not have reached the model yet.
    for _ in 0..200 {
        if !model.asked().is_empty() {
            break;
        }
        let_pass(10).await;
    }
    let pat = Fresh {
        events: vec!["petted (head)".into()],
        ..Fresh::default()
    };
    let picks = picked(&mut stream, 61_000_000, &awake(), pat).await;
    let asked = model.asked();
    assert_eq!((picks.len(), asked.len()), (1, 2), "{asked:?}");
    assert!(
        !asked[0].contains("petted") && asked[1].matches("petted (head)").count() == 1,
        "{asked:?}"
    );
    // A step has taken it since, and a second pat asks again.
    picked(&mut stream, 64_000_000, &awake(), Fresh::default()).await;
    assert_eq!(model.asked().len(), 2, "{:?}", model.asked());
    let pat = Fresh {
        events: vec!["petted (head)".into()],
        ..Fresh::default()
    };
    picked(&mut stream, 70_000_000, &awake(), pat).await;
    assert_eq!(model.asked().len(), 3, "{:?}", model.asked());
}

/// Whether it can make out sounds comes and goes, and no skill begins by it. It is told, and neither asks nor ends a question: in an
/// office it had ended 1,311 of the 3,430 that were let go in a day, more than anything else (28 Dec).
#[tokio::test]
async fn whether_it_can_make_out_sounds_asks_nothing_and_ends_nothing() {
    const S: u64 = 1_000_000;
    let ears = |cannot: Option<&str>| {
        let world = json!({"people": [{"track": "t1"}], "signals": {"listening": {"since_us": 50 * S, "cannot": cannot}}});
        View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        }
    };
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) = Picks::stream(&["sip-of-water: they are dry"], &[water]);
    // The question is out as they close, and its pick stands.
    let _ = stream.poll(60 * S, &ears(None), Fresh::default());
    let picks = picked(&mut stream, 61 * S, &ears(Some("shut")), Fresh::default()).await;
    assert_eq!((picks.len(), model.asked().len()), (1, 1), "{picks:?}");
    for (at_s, cannot) in [
        (62, Some("starting")),
        (63, None),
        (64, Some("busy")),
        (65, None),
    ] {
        picked(&mut stream, at_s * S, &ears(cannot), Fresh::default()).await;
        assert_eq!(model.asked().len(), 1, "{cannot:?}");
    }
    // With the next one it is told.
    let line = judged(66 * S, "I'm thirsty.");
    picked(&mut stream, 66 * S, &ears(Some("shut")), line).await;
    let asked = model.asked();
    let told = pai_mind::now::Now::of(&ears(Some("shut")).world).words(66 * S);
    assert!(asked.len() == 2 && !told.is_empty(), "{asked:?}");
    assert!(
        told.lines().all(|line| asked[1].contains(line)),
        "{told}\n{}",
        asked[1]
    );
}

/// One thing that happens asks once. In an office it was asked every second and a half, 2,882 times in 141 minutes, a third of
/// them with nothing new, and half were let go before their answer (28 Dec): somebody who comes was a change, and once more when a step had
/// taken it; a sentence was one as it was heard and once more as it was known whom it was for; its own words were one, and so was an
/// entry that left the list.
#[tokio::test]
async fn one_thing_that_happens_asks_once_whether_a_skill_fits() {
    const S: u64 = 1_000_000;
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) = Picks::stream(&[], &[water]);
    let asks = |model: &Picks| model.asked().len();
    picked(&mut stream, 60 * S, &awake(), Fresh::default()).await;
    assert_eq!(asks(&model), 1);
    // Somebody comes: the world is another, and says so.
    let view = View {
        world: json!({"people": [{"track": "t1"}]}),
        ..awake()
    };
    let comes = Fresh {
        events: vec!["arrived".into(), "face_came (scene0)".into()],
        ..Fresh::default()
    };
    picked(&mut stream, 61 * S, &view, comes).await;
    for at_s in [63, 65, 67] {
        picked(&mut stream, at_s * S, &view, Fresh::default()).await;
    }
    assert_eq!(asks(&model), 2, "{:?}", model.asked());
    let told = model.asked().pop().unwrap();
    assert!(told.contains("arrived"), "{told}");
    // A sentence, and a second later whom it was for.
    picked(&mut stream, 70 * S, &view, worded(70 * S, "I'm thirsty.")).await;
    assert_eq!(asks(&model), 2, "{:?}", model.asked());
    let whom = Fresh {
        called: judged(70 * S, "").called,
        ..Fresh::default()
    };
    picked(&mut stream, 71 * S, &view, whom).await;
    assert_eq!(asks(&model), 3, "{:?}", model.asked());
    assert!(model.asked()[2].contains("I'm thirsty."));
    // A line of its own, whoever gave it the words.
    let said = Fresh {
        said: vec![crate::stream::Said {
            at_us: 75 * S,
            text: "The air is stuffy.".into(),
            cut: false,
            heard: None,
            ask: None,
            own: false,
            due: false,
            answers: None,
        }],
        ..Fresh::default()
    };
    picked(&mut stream, 75 * S, &view, said).await;
    picked(&mut stream, 77 * S, &view, Fresh::default()).await;
    assert_eq!(asks(&model), 3, "{:?}", model.asked());
    // People talk, and pause: told to a step, 47 times a minute, and never to this question. Nor does it end one.
    for (n, what) in ["talking (track-1)", "paused (1)", "talking (track-2)"]
        .into_iter()
        .enumerate()
    {
        let talk = Fresh {
            own: vec![what.into()],
            once: vec![what.into()],
            ..Fresh::default()
        };
        picked(&mut stream, 78 * S + n as u64 * 500_000, &view, talk).await;
    }
    assert_eq!(asks(&model), 3, "{:?}", model.asked());
    // The page of the day takes all of it.
    stream.paged(76 * S);
    picked(&mut stream, 80 * S, &view, Fresh::default()).await;
    assert_eq!(asks(&model), 3, "{:?}", model.asked());
    // What is new after that asks as ever, and is told what it said.
    let mut line = judged(85 * S, "And hungry.");
    line.own = vec!["talking (track-1)".into()];
    line.once = line.own.clone();
    picked(&mut stream, 85 * S, &view, line).await;
    assert_eq!(asks(&model), 4, "{:?}", model.asked());
    let told = model.asked().pop().unwrap();
    assert!(!told.contains("talking (track"), "{told}");
}

/// Who passes at the edge of the picture is no reason to think of a skill: they are told of, and neither ask nor end a question. Whoever
/// has come to the lamp is one, once, also as their face is lost and found under another number or as they step back.
#[tokio::test]
async fn a_face_across_the_room_never_asks_whether_a_skill_fits() {
    const S: u64 = 1_000_000;
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) = Picks::stream(&[], &[water]);
    let face = |track: &str, ids: &[&str], visit: &str, near: bool| json!({"track": track, "ids": ids, "near": near, "visit": {"id": visit}});
    let at = |someone: bool, people: Vec<serde_json::Value>| View {
        world: json!({"here": {"someone": someone, "since_us": 1}, "people": people}),
        ..awake()
    };
    let did = |kind: &str, track: &str| {
        let told = format!("{kind} ({track})");
        Fresh {
            own: vec![told.clone()],
            of_faces: vec![(told, track.into())],
            ..Fresh::default()
        }
    };
    let mut asks = async |at_s: u64, view: View, fresh: Fresh| {
        picked(&mut stream, at_s * S, &view, fresh).await;
        // A step takes what happened, and it is on the list.
        picked(&mut stream, at_s * S + 700_000, &view, Fresh::default()).await;
        model.asked().len()
    };
    assert_eq!(asks(60, at(false, vec![]), Fresh::default()).await, 1);
    let far = |track: &str| face(track, &[track], &format!("visit-{track}"), false);
    // Four who pass, one behind the other, each with a number of their own.
    for (n, track) in ["a", "b", "c", "d"].into_iter().enumerate() {
        let at_s = 62 + 4 * n as u64;
        assert_eq!(
            asks(at_s, at(false, vec![far(track)]), did("face_came", track)).await,
            1
        );
        assert_eq!(
            asks(at_s + 1, at(false, vec![far(track)]), did("facing", track)).await,
            1
        );
        assert_eq!(
            asks(at_s + 2, at(false, vec![]), did("face_gone", track)).await,
            1
        );
    }
    // One of them comes to it.
    let near = face("e", &["e"], "visit-e", true);
    assert_eq!(
        asks(80, at(false, vec![far("e")]), did("face_came", "e")).await,
        1
    );
    assert_eq!(
        asks(81, at(true, vec![near.clone()]), Fresh::default()).await,
        2
    );
    // Their face has another number, and they step back: the same one, who is here.
    let again = |near: bool| face("f", &["e", "f"], "visit-e", near);
    assert_eq!(
        asks(84, at(true, vec![again(true)]), Fresh::default()).await,
        2
    );
    assert_eq!(
        asks(86, at(true, vec![again(false)]), Fresh::default()).await,
        2
    );
    // For a moment no picture shows them, again and again: it is one stay.
    for at_s in [86, 87] {
        let gone = at(true, vec![]);
        assert_eq!(asks(at_s, gone, Fresh::default()).await, 2);
        let back = at(true, vec![again(true)]);
        assert_eq!(asks(at_s, back, Fresh::default()).await, 2);
    }
    // Somebody passes behind them. What they do themselves is news.
    assert_eq!(
        asks(
            88,
            at(true, vec![again(false), far("g")]),
            did("face_came", "g")
        )
        .await,
        2
    );
    assert_eq!(
        asks(90, at(true, vec![again(false)]), did("facing", "f")).await,
        3
    );
    // Somebody else comes to it while they are out of the picture, and is known a moment later: each is news once.
    let second = |person: Option<&str>| {
        let mut one = face("h", &["h"], "visit-h", true);
        one["person"] = json!(person);
        at(true, vec![one])
    };
    let known = Some("p-0123456789abcdef");
    for (at_s, view, asked) in [
        (92, second(None), 4),
        (93, second(known), 5),
        (94, second(None), 5),
        (95, at(true, vec![again(true)]), 5),
        (96, second(known), 5),
    ] {
        assert_eq!(asks(at_s, view, Fresh::default()).await, asked, "{at_s}");
    }
    // They have gone, and pass by later.
    assert_eq!(asks(200, at(false, vec![]), Fresh::default()).await, 6);
    assert_eq!(
        asks(210, at(false, vec![again(false)]), did("face_came", "f")).await,
        6
    );
    // All of it is told.
    let line = judged(220 * S, "I'm thirsty.");
    asks(220, at(false, vec![]), line).await;
    let told = model.asked().pop().unwrap();
    for what in [
        "face_came (a)",
        "facing (d)",
        "face_gone (d)",
        "face_came (g)",
    ] {
        assert!(told.contains(what), "{what}: {told}");
    }
}

/// What ended a question stands in the day's record: 3,431 of 6,811 had ended as "moment_over", and nobody could tell what
/// they had died of (28 Dec).
#[tokio::test]
async fn the_record_says_what_ended_a_question() {
    const S: u64 = 1_000_000;
    let somebody = View {
        world: json!({"people": [{"track": "t1"}]}),
        ..awake()
    };
    let pat = Fresh {
        events: vec!["petted (head)".into()],
        ..Fresh::default()
    };
    for (why, view, fresh) in [
        (
            "over_somebody_spoke",
            awake(),
            judged(61 * S, "I'm thirsty."),
        ),
        // What happened ends none, nor does a fact that changed.
        ("whole", awake(), pat),
        ("whole", somebody, Fresh::default()),
    ] {
        let water = skill("sip-of-water", "A hint to drink.", &[], false);
        let (hand, kept) = pai_ipc::day_record::DayRecord::for_test();
        let (_model, stream) = Picks::stream(&[], &[water]);
        let mut stream = stream.marked("r1").recorded(hand, "qwen");
        asks_a_skill(&mut stream, 60 * S, &awake()).await;
        // Its answer isn't read before the moment is over.
        let _ = stream.poll(61 * S, &view, fresh);
        // A step takes what happened, and it is on the list.
        for later in 1..40 {
            tokio::time::sleep(Duration::from_millis(5)).await;
            let _ = stream.poll(61 * S + later * 100_000, &view, Fresh::default());
        }
        let ends: Vec<_> = (kept.try_iter())
            .filter(|row| row.what == "answered" && row.id == "r1-1-fits")
            .map(|row| row.facts["ended"].clone())
            .collect();
        assert_eq!(ends, [json!(why)], "{why}");
    }
}

/// A fact that changes while a question is out ends none. Its "none" and a skill it picked were for how
/// things were, so it is asked anew at once, and a third time only for something new. On films 141 of 607 were let go by a fact, and 139 of them put again within five seconds (31 Dec, #13331).
#[tokio::test]
async fn a_fact_that_changed_ends_no_question_but_a_pick_is_held_against_it() {
    const S: u64 = 1_000_000;
    let somebody = View {
        world: json!({"people": [{"track": "t1"}]}),
        ..awake()
    };
    let water = "sip-of-water: they are dry";
    for (answers, view, asks, picks) in [
        (["none", water], &somebody, 2, 1),
        (["none", water], &awake(), 1, 0),
        ([water, water], &awake(), 1, 1),
        ([water, "none"], &somebody, 2, 0),
        ([water, water], &somebody, 2, 1),
    ] {
        let (model, may, mut stream) = Slow::stream(&answers);
        may.add_permits(1);
        asks_a_skill(&mut stream, 60 * S, &awake()).await;
        // Its answer isn't read before that.
        let came = picked(&mut stream, 61 * S, view, Fresh::default()).await;
        assert_eq!(
            (model.asked().len(), came.len()),
            (asks, picks),
            "{answers:?}"
        );
        // Nor does it ask by itself later on, with nothing new.
        picked(&mut stream, 70 * S, view, Fresh::default()).await;
        assert_eq!(model.asked().len(), asks, "{answers:?}");
    }
}

/// The air turns stuffy while a question is out that had no word of it, as it wasn't so: once that one is answered with "none" it is asked at once, and
/// not behind the next thought, which may be minutes away. So it is for air that was stuffy already and is very stuffy now, and not for air that is as it was.
#[tokio::test]
async fn a_skill_that_came_on_offer_meanwhile_is_asked_about_at_once() {
    const S: u64 = 1_000_000;
    let air = |feel: &str| {
        let world = json!({"air": {"feel": feel}});
        View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        }
    };
    let mut stuffy = skill("stuffy-air", "The air turned stuffy.", &["stuffy"], false);
    stuffy.seen = vec![("stuffy".into(), "air.feel".into())];
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    for (before, after, asks, picks) in [
        ("fine", "stuffy", 2, 1),
        ("stuffy", "very_stuffy", 2, 1),
        ("stuffy", "stuffy", 1, 0),
    ] {
        let (model, may, mut stream) = Slow::stream(&["none", "stuffy-air: it just turned"]);
        stream.may_pick(&[water.clone(), stuffy.clone()], None);
        may.add_permits(1);
        asks_a_skill(&mut stream, 60 * S, &air(before)).await;
        let came = picked(&mut stream, 61 * S, &air(after), Fresh::default()).await;
        let asked = model.asked();
        assert_eq!(
            (asked.len(), came.len()),
            (asks, picks),
            "{after}: {asked:?}"
        );
        assert_eq!(asked[0].contains("- stuffy-air"), before == "stuffy");
    }
}

/// Somebody at the desk looks up and down again every few seconds. A question that is out goes on through that and is answered, and the next
/// one has it. By each turn of a head it began anew, and 50 of 73 were cut off before a word (Sixth on #13165, 30 Dec). Nor does a pat end it: it is asked
/// once more behind the answer.
#[tokio::test]
async fn neither_a_head_that_turns_nor_a_pat_ends_a_question() {
    const S: u64 = 1_000_000;
    for (told, slight) in [
        ("facing (f)", true),
        ("facing_away (f)", true),
        ("petted (head)", false),
    ] {
        let water = skill("sip-of-water", "A hint to drink.", &[], false);
        let (hand, kept) = pai_ipc::day_record::DayRecord::for_test();
        let (model, stream) = Picks::stream(&["none", "none"], &[water]);
        let mut stream = stream.marked("r1").recorded(hand, "qwen");
        asks_a_skill(&mut stream, 60 * S, &awake()).await;
        // Before its answer is read.
        let turn = Fresh {
            events: vec![told.into()],
            slight: Vec::from_iter(slight.then(|| told.into())),
            ..Fresh::default()
        };
        let _ = stream.poll(61 * S, &awake(), turn);
        for later in 1..40 {
            tokio::time::sleep(Duration::from_millis(5)).await;
            let _ = stream.poll(61 * S + later * 100_000, &awake(), Fresh::default());
        }
        let ends: Vec<_> = (kept.try_iter())
            .filter(|row| row.what == "answered" && row.id == "r1-1-fits")
            .map(|row| row.facts["ended"].clone())
            .collect();
        assert_eq!(ends, [json!("whole")], "{told}");
        // Once more, with what happened, and not a third time.
        let asked = model.asked();
        assert_eq!(asked.len(), 2, "{told}: {asked:?}");
        assert!(asked.last().unwrap().contains(told), "{asked:?}");
    }
}

/// A skill has one turn in a moment, and a head that turns, or a sentence for somebody else, begins no new one: whoever looks up as it is picked, or after, isn't offered it
/// again at once (Quiet 2 on #13196, 30 Dec). A pat does, also one that comes in the same instant as a turn.
#[tokio::test]
async fn a_head_that_turns_offers_no_skill_a_second_time() {
    const S: u64 = 1_000_000;
    let turn = || Fresh {
        events: vec!["facing (f)".into()],
        slight: vec!["facing (f)".into()],
        ..Fresh::default()
    };
    let pat = || Fresh {
        events: vec!["facing (f)".into(), "petted (head)".into()],
        ..turn()
    };
    let said = |at_s: u64, to: Option<pai_msgs::SaidTo>| {
        let line = format!("line-{}", at_s * S);
        let called = pai_msgs::Called {
            open: to.is_none(),
            why: None,
        };
        Fresh {
            called: vec![(line.clone(), called)],
            said_to: Vec::from_iter(to.map(|to| (line, to))),
            ..worded(at_s * S, "Lunch is at one.")
        }
    };
    let other = || Some(pai_msgs::SaidTo::Person);
    // What comes at 61 s, while the question is out, or at 65 s, when it is answered.
    for (at_s, came, again) in [
        (61, turn(), 0),
        (65, turn(), 0),
        (65, pat(), 1),
        (61, said(61, other()), 0),
        (65, said(65, other()), 0),
        (65, said(65, None), 1),
    ] {
        let skills = ["sip-of-water", "stand-up"].map(|name| skill(name, "A hint.", &[], false));
        let (model, stream) = Picks::stream(&["sip-of-water", "none", "none"], &skills);
        let mut stream = stream;
        let mut came = Some(came);
        asks_a_skill(&mut stream, 60 * S, &awake()).await;
        for tenth in 610..680 {
            let fresh = came.take_if(|_| tenth == at_s * 10).unwrap_or_default();
            let _ = stream.poll(tenth * 100_000, &awake(), fresh);
            // Read from 62 s on: what comes at 61 s finds the question still out.
            if tenth >= 620 {
                tokio::time::sleep(Duration::from_millis(3)).await;
            }
        }
        let asked = model.asked();
        let offers = |ask: &&String| ask.contains("sip-of-water: ");
        let offered = asked.iter().skip(1).filter(offers).count();
        assert_eq!(offered, again, "{at_s}: {asked:#?}");
        assert!(asked.len() > 1, "it is asked of the other: {asked:#?}");
    }
}

/// Sentences between two others end no question whether a skill fits: it is answered, and all of them go along with one more. What was said to
/// the lamp, to themselves, or to nobody knows whom ends it: "my back hurts" is of them, and "not now" is for it.
#[tokio::test]
async fn a_sentence_for_somebody_else_ends_no_question() {
    use pai_msgs::SaidTo;
    const S: u64 = 1_000_000;
    for (to, ends) in [
        (Some(SaidTo::Person), false),
        (Some(SaidTo::Phone), false),
        (Some(SaidTo::Radio), false),
        (Some(SaidTo::Themselves), true),
        (Some(SaidTo::NotKnown), true),
        (None, true),
    ] {
        let water = skill("sip-of-water", "A hint to drink.", &[], false);
        let (hand, kept) = pai_ipc::day_record::DayRecord::for_test();
        let (model, stream) = Picks::stream(&[], &[water]);
        let mut stream = stream.marked("r1").recorded(hand, "qwen");
        let said = |at_s: u64, words: &str| Fresh {
            said_to: Vec::from_iter(to.map(|to| (format!("line-{}", at_s * S), to))),
            ..judged(at_s * S, words)
        };
        // Its answer isn't read before both have been said.
        asks_a_skill(&mut stream, 60 * S, &awake()).await;
        let _ = stream.poll(61 * S, &awake(), said(61, "My back hurts."));
        let _ = stream.poll(62 * S, &awake(), said(62, "Lunch is at one."));
        picked(&mut stream, 63 * S, &awake(), Fresh::default()).await;
        let rows: Vec<_> = kept.try_iter().collect();
        let of = |what: &str| {
            rows.iter()
                .filter(|row| row.what == what && row.id.ends_with("-fits"))
                .collect::<Vec<_>>()
        };
        let first = of("answered")[0].facts["ended"].clone();
        let ended = if ends { "over_somebody_spoke" } else { "whole" };
        assert_eq!(first, json!(ended), "{to:?}");
        assert_eq!(of("asked").len(), if ends { 3 } else { 2 }, "{to:?}");
        let asked = model.asked().pop().unwrap();
        assert!(
            asked.contains("My back hurts.") && asked.contains("Lunch is at one."),
            "{to:?}: {asked}"
        );
    }
}

/// Others talk for five minutes, seventy sentences: more than the newest whose hearers are kept by themselves. The skill picked before they began isn't
/// offered again: from the 49th on each had begun a new moment, as the oldest was one that nobody knew the hearer of. Nor is it where one verdict fell
/// out and the world alone told whom that line was for: the two lists of the newest no longer end at the same line then.
#[tokio::test]
async fn others_who_talk_for_long_begin_no_new_moment_for_a_skill() {
    const S: u64 = 1_000_000;
    for fell_out in [None, Some(100)] {
        let skills = ["sip-of-water", "stand-up"].map(|name| skill(name, "A hint.", &[], false));
        let (model, mut stream) = Picks::stream(&["sip-of-water"], &skills);
        for now_s in (60..360).step_by(4) {
            let mut fresh = match now_s {
                64..=340 => Fresh {
                    said_to: vec![(format!("line-{}", now_s * S), pai_msgs::SaidTo::Person)],
                    ..judged(now_s * S, "x")
                },
                _ => Fresh::default(),
            };
            if fell_out == Some(now_s) {
                fresh.called.clear();
            }
            picked(&mut stream, now_s * S, &awake(), fresh).await;
        }
        let asked = model.asked();
        let again = (asked[1..].iter())
            .filter(|ask| ask.contains("- sip-of-water: "))
            .count();
        assert!(
            asked.len() > 1 && again == 0,
            "{fell_out:?}: {again} of {}",
            asked.len()
        );
    }
}

/// An answer that takes long counts for as long as the moment it was asked for lasts, and no longer:
/// minutes that pass change nothing, somebody who comes does.
#[tokio::test]
async fn a_late_answer_counts_while_its_moment_lasts() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let seated = |people: serde_json::Value| View {
        now: crate::stream::Now {
            sitting: Some(1_000_000),
            ..Default::default()
        },
        world: json!({ "people": people }),
        ..awake()
    };
    let alone = seated(json!([{"track": "t1"}]));
    let (model, mut stream) =
        Picks::stream(&["sip-of-water", "none"], std::slice::from_ref(&water));
    asks_a_skill(&mut stream, 3_600_000_000, &alone).await;
    let_pass(20).await;
    // Two minutes and a half on, and all is as it was.
    let picks = picked(&mut stream, 3_750_000_000, &alone, Fresh::default()).await;
    assert_eq!(picks.len(), 1, "{:?}", model.asked());

    let (model, mut stream) = Picks::stream(&["sip-of-water", "none"], &[water]);
    asks_a_skill(&mut stream, 3_600_000_000, &alone).await;
    let_pass(20).await;
    let two = seated(json!([{"track": "t1"}, {"track": "t2"}]));
    let picks = picked(&mut stream, 3_602_000_000, &two, Fresh::default()).await;
    assert!(picks.is_empty(), "{picks:?}");
    assert_eq!(model.asked().len(), 2, "it is asked anew at once");
}

/// Asked to be quiet while the question is out: its answer, given without that, starts nothing. So does one given
/// with a wish that has been taken back since.
#[tokio::test]
async fn a_wish_that_comes_or_goes_ends_a_choice_being_made() {
    let holds = "What somebody here asked of you, and it holds: Speak only when asked.";
    let quiet = || View {
        asked: vec![holds.into()],
        ..awake()
    };
    for (before, after, told) in [(awake(), quiet(), true), (quiet(), awake(), false)] {
        let water = skill("sip-of-water", "A hint to drink.", &[], false);
        let (model, mut stream) = Picks::stream(&["sip-of-water", "none"], &[water]);
        asks_a_skill(&mut stream, 60_000_000, &before).await;
        let_pass(20).await;
        let picks = picked(&mut stream, 61_000_000, &after, Fresh::default()).await;
        assert!(picks.is_empty(), "{picks:?}");
        let asked = model.asked();
        assert_eq!(asked.len(), 2, "{asked:?}");
        assert_eq!(asked[1].contains(holds), told, "{asked:?}");
    }
}

/// Of a skill with several steps it is asked which one is right now, and the act names it.
#[tokio::test]
async fn a_skill_with_several_steps_is_asked_which_one() {
    let posture = skill(
        "posture",
        "Says which part to ease.",
        &["neck", "trunk"],
        false,
    );
    let (model, mut stream) = Picks::stream(&["posture", "trunk"], &[posture]);
    let picks = picked(&mut stream, 60_000_000, &awake(), Fresh::default()).await;
    let act = picks[0].act_request().expect("an act");
    act.check().unwrap();
    assert_eq!(act.action.args["on"], "trunk");
    let asked = model.asked();
    assert!(
        asked[1].contains("posture: Says which part to ease."),
        "{asked:?}"
    );
    assert!(asked[1].contains("neck, trunk"), "{asked:?}");
}

/// One that an agent does by its page goes to `pai-tasks`, and to nobody else.
#[tokio::test]
async fn a_skill_an_agent_does_goes_to_the_tasks() {
    let page = skill("act-it-out", "Acts out what they told you.", &[], true);
    let (_model, mut stream) = Picks::stream(
        &[
            "act-it-out",
            r#"{"goal":"Act out the scene","then":"summary"}"#,
        ],
        &[page],
    );
    let picks = picked(&mut stream, 60_000_000, &awake(), Fresh::default()).await;
    assert!(picks[0].act_request().is_none());
    let start = picks[0].skill_request().expect("a start");
    start.check().unwrap();
    assert_ne!(start.words, picks[0].skill.does);
    assert_eq!(start.handover.then, Some(pai_msgs::TaskAnswer::Silent));
    assert!(start.handover.for_person.is_none());
    assert_eq!(start.cause, None);
    assert_eq!(
        (start.skill.as_deref(), start.from),
        (Some("act-it-out"), pai_msgs::ActFrom::Thought)
    );
}

/// Even with a second question the occasion belongs to the original choice.
#[tokio::test]
async fn a_picked_page_has_a_job_and_no_invented_caller() {
    let page = skill("read-a-poem", "Reads verse.", &["short", "long"], true);
    let (model, mut stream) = Picks::stream(
        &[
            "read-a-poem: the private reason",
            "short",
            r#"{"goal":"Choose four lines for the break","because":"the call just ended","then":"verbatim","wishes":[2,2]}"#,
        ],
        &[page],
    );
    let mut view = awake();
    let wishes = ["No flashing.", "Only short poems."]
        .map(|text| pai_msgs::memory_asked::Asked::of_kept(45, text));
    crate::handover::Choices::example(
        &mut view,
        Some("vi".into()),
        &wishes,
        Some("p-1234567890abcdef"),
    );
    let picks = picked(&mut stream, 60_000_000, &view, Fresh::default()).await;
    let start = picks[0].skill_request().unwrap();
    start.check().unwrap();
    let wire = serde_json::to_value(&start).unwrap();
    assert_eq!(wire["words"], "Choose four lines for the break");
    assert_eq!(wire["then"], "verbatim");
    assert_eq!(wire["speaks"], "vi");
    assert_eq!(wire["wishes"], json!(["Only short poems."]));
    assert!(
        wire["because"]
            .as_str()
            .unwrap()
            .starts_with("the call just ended (observed at 09:32")
    );
    for key in ["cause", "person", "said", "before", "tell", "line_us"] {
        assert!(wire.get(key).is_none(), "{wire}");
    }
    assert_eq!(wire["for_person"], "p-1234567890abcdef");
    let prompts = model.asked();
    assert!(
        prompts
            .iter()
            .all(|prompt| !prompt.contains("p-1234567890abcdef"))
    );
    assert!(prompts[0].contains("No word on how I sit."));
    assert!(!prompts[0].contains("what to do this time"));
    assert!(prompts[2].contains("Wish 2: Only short poems."));
    for secret in ["No word on how I sit.", "the private reason", "coffee"] {
        assert!(!prompts[2].contains(secret));
        assert!(!wire.to_string().contains(secret));
    }
}

/// No answer isn't a yes: a page whose job nobody could word doesn't begin, and it is said why. A code fence
/// around the job changes nothing.
#[tokio::test]
async fn a_page_without_a_job_does_not_begin() {
    for (job, starts) in [
        ("none", false),
        (r#"{"because":"the call just ended"}"#, false),
        (r#"{"goal":""}"#, false),
        ("```json\n{\"goal\":\"Read the plan\"}\n```", true),
    ] {
        let page = skill("desk-plan", "Their plan.", &[], true);
        let (model, mut stream) = Picks::stream(&["desk-plan", job], &[page]);
        let (mut fits, mut unknown) = (0, Vec::new());
        for _ in 0..20 {
            for out in stream.poll(60_000_000, &awake(), Fresh::default()) {
                match out {
                    Out::Fits(_) => fits += 1,
                    Out::FitUnknown(why) => unknown.push(why),
                    _ => {}
                }
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(model.asked().len(), 2, "{job}: {:?}", model.asked());
        assert_eq!(
            (fits == 1, unknown.is_empty()),
            (starts, starts),
            "{job}: {unknown:?}"
        );
    }
}

#[tokio::test]
async fn a_bad_wish_number_leaves_the_page_job_in_place() {
    let page = skill("read-a-poem", "Reads verse.", &[], true);
    let (_, mut stream) = Picks::stream(
        &[
            "read-a-poem: private reason",
            r#"{"goal":"discard this","then":"summary","wishes":[8]}"#,
        ],
        &[page],
    );
    let picks = picked(&mut stream, 60_000_000, &awake(), Fresh::default()).await;
    assert_eq!(picks.len(), 1);
    let start = picks[0].skill_request().unwrap();
    start.check().unwrap();
    assert_eq!(start.words, "Carry out read-a-poem as its page describes.");
    assert_eq!(start.handover, crate::handover::silent());
}

#[tokio::test]
async fn a_named_task_uses_the_moment_the_step_saw() {
    let turn = Turn::says(&[r#"listening: he hums to himself
actions:
- task: be a cat {"skill":"act-it-out","because":"a game began","then":"silent","wishes":[1]}
"#]);
    let mut stream = Stream::new(Scripted::new(vec![turn]), "opening".into());
    let mut view = awake();
    let wishes = [pai_msgs::memory_asked::Asked::of_kept(1, "No flashing.")];
    crate::handover::Choices::example(&mut view, Some("vi".into()), &wishes, None);
    stream.poll(1_000_000, &view, heard("la la la"));
    view.time = "09:33 on Tuesday".into();
    let outs = until_said(&mut stream, 1_000_001, &view).await;
    let [Out::Step(_, finished)] = outs.as_slice() else {
        panic!("{outs:?}")
    };
    let [job] = finished.jobs.as_slice() else {
        panic!("{outs:?}")
    };
    assert_eq!(job.handover.wishes, ["No flashing."]);
    assert_eq!(job.handover.then, Some(pai_msgs::TaskAnswer::Silent));
    assert_eq!(job.handover.speaks.as_deref(), Some("vi"));
    assert!(
        job.handover
            .because
            .as_deref()
            .unwrap()
            .starts_with("The lamp chose this skill (observed at 09:32")
    );
}

/// A forget lets the question go: it was told what is to be forgotten.
#[tokio::test]
async fn a_forget_lets_the_question_of_the_skills_go() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (_model, mut stream) = Picks::stream(&["sip-of-water"], &[water]);
    stream.poll(60_000_000, &awake(), Fresh::default());
    stream.afresh("opening".into());
    let_pass(20).await;
    let asleep = View {
        awake: false,
        ..awake()
    };
    assert!(
        picked(&mut stream, 61_000_000, &asleep, Fresh::default())
            .await
            .is_empty()
    );
}

/// After a forget the day's pages are read anew, and what they asked of the lamp isn't known till then: a line that comes
/// meanwhile is kept, and neither a step nor the question of the skills begins. Both do once the pages are there.
#[tokio::test]
async fn nothing_begins_while_the_pages_are_out_and_nothing_said_is_lost() {
    use crate::stream::Heard;
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) = Picks::stream(&[], std::slice::from_ref(&water));
    stream.afresh("opening".into());
    stream.may_pick(std::slice::from_ref(&water), None);
    let out = View {
        pages_out: true,
        ..awake()
    };
    let line = Fresh {
        lines: vec!["\"the tide is out\"".into()],
        line_ids: vec!["l-1".into()],
        worded: true,
        stirred: true,
        events: vec!["the doorbell rang".into()],
        heard: vec![Heard {
            at_us: 60_000_000,
            line: "l-1".into(),
            read: "the tide is out".into(),
            text: "the tide is out".into(),
            to_lamp: None,
        }],
        ..Fresh::default()
    };
    let mut line = Some(line);
    for n in 0..20 {
        let fresh = line.take().unwrap_or_default();
        let begun = stream.poll(60_000_000 + n * 50_000, &out, fresh);
        assert!(begun.is_empty() && !stream.stepping(), "{n}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(model.asked(), Vec::<String>::new());
    let page = "What they asked of you:\n1. No word on how I sit.";
    stream.may_pick(&[water], Some(page));
    stream.poll(61_500_000, &awake(), Fresh::default());
    assert!(stream.stepping());
    asks_a_skill(&mut stream, 61_500_000, &awake()).await;
    let_pass(20).await;
    let asked = model.asked();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].contains("No word on how I sit"), "{}", asked[0]);
    assert!(asked[0].contains("the tide is out"), "{}", asked[0]);
}

/// What people said is told in every moment too, beside the lamp's own lines and by the clock, so
/// a talk reads as a talk and never stands only beside the stream's own old answers (seam 4). A
/// line a moment tells for the first time isn't told twice in it. A forget lets it go; not
/// that it couldn't think for a while.
#[tokio::test]
async fn both_sides_of_a_talk_are_told_with_how_long_ago() {
    use crate::stream::{Heard, Said};
    let model = Scripted::new((0..10).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let line = |at_us: u64, id: &str, words: &str, to_lamp: Option<bool>| Fresh {
        lines: vec![format!("\"{words}\"")],
        line_ids: vec![id.into()],
        worded: true,
        heard: vec![Heard {
            at_us,
            line: id.into(),
            read: words.into(),
            text: words.into(),
            to_lamp,
        }],
        ..Fresh::default()
    };
    // Each moment is told as its step starts, the last one's answer in.
    let mut told = async |now_us: u64, view: &View, fresh: Fresh| {
        stream.poll(now_us, view, fresh);
        let_pass(20).await;
        all_told(&stream, &model)
    };
    let words = told(
        1_000_000,
        &beside(),
        line(1_000_000, "l-1", "a long \"day\"", None),
    )
    .await;
    assert!(
        words.contains("Heard since the last moment:\n  - 0 s ago: \"a long"),
        "{words}"
    );
    assert!(!words.contains("What has happened"), "{words}");
    let said = Fresh {
        said: vec![Said {
            answers: None,
            at_us: 4_000_000,
            text: "Is it nearly done?".into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: false,
        }],
        ..Fresh::default()
    };
    told(5_000_000, &beside(), said).await;
    told(
        9_000_000,
        &beside(),
        line(9_000_000, "l-2", "pass the salt", None),
    )
    .await;
    // `pai-call`'s word on the first comes after its step (seam 2), none yet on the second.
    let verdict = |line: &str, why: Option<&str>, settled: bool| {
        let mut called = json!({"open": why.is_some()});
        if let Some(why) = why {
            called["why"] = json!(why);
        }
        let verdict = json!({"line": line, "called": called, "waited_ms": 300, "at_us": 1,
            "settled": settled});
        let mut fresh = Fresh::default();
        fresh.judged(serde_json::from_value(verdict).unwrap());
        fresh
    };
    // An early "not called" is no no yet: the stream may still take the line as for the lamp.
    let words = told(10_000_000, &beside(), verdict("l-1", None, false)).await;
    assert!(words.contains("- they said: \"a long 'day'\"\n"), "{words}");
    let window = verdict("l-1", Some("window"), false);
    let words = told(11_000_000, &beside(), window).await;
    assert!(
        words.contains("- they said to you: \"a long 'day'\"\n")
            && words.contains("- they said: \"pass the salt\"\n"),
        "{words}"
    );
    let words = told(12_000_000, &beside(), verdict("l-2", None, true)).await;
    assert!(
        words.contains(
            "At 09:32 on Tuesday:\n  - they said to you: \"a long 'day'\"\n  \
             - you said: \"Is it nearly done?\"\n\
             At 09:32 on Tuesday:\n  - heard in the room: \"pass the salt\"\n"
        ),
        "{words}"
    );
    // A stop opens nothing, and was said to the lamp.
    told(
        12_500_000,
        &beside(),
        line(12_500_000, "l-3", "stop it now", None),
    )
    .await;
    let stop = json!({"line": "l-3", "called": {"open": false}, "waited_ms": 300, "at_us": 1,
        "settled": true, "kind": "stop"});
    let mut fresh = Fresh::default();
    fresh.judged(serde_json::from_value(stop).unwrap());
    let words = told(12_600_000, &beside(), fresh).await;
    assert!(
        words.contains("- they said to you: \"stop it now\"\n"),
        "{words}"
    );
    // Offline for a second: nobody has taken back what they said.
    let offline = View {
        awake: false,
        ..beside()
    };
    told(13_000_000, &offline, Fresh::default()).await;
    let words = told(14_000_000, &beside(), Fresh::default()).await;
    assert!(
        words.contains("you said: \"Is it") && words.contains("a long 'day'"),
        "{words}"
    );
}

/// A move the body doesn't have reaches no part, so the stream itself tells the model that its ask
/// ended, and why: once, and as nothing that starts a step (Bench M2 (b)'s `somersault` on #12464).
#[tokio::test]
async fn an_act_left_out_is_told_to_the_model_once() {
    let model = Scripted::new(vec![
        Turn::says(&["thought: x\nactions:\n- look: the moon\n- light: on"]),
        Turn::says(&[RECORD]),
        Turn::says(&[RECORD]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &beside(), Fresh::default());
    let out = until_said(&mut stream, 2, &beside()).await;
    assert!(matches!(out[0], Out::Dropped(_, 2)), "{out:?}");
    let out = until_said(&mut stream, 3, &beside()).await;
    let Some(Out::Step(step, _)) = out.first() else {
        panic!("{out:?}");
    };
    assert_eq!(step.cause, Cause::Clock);
    let words = model.asked()[1].words.clone();
    assert!(
        words.contains("your act: look the moon (dropped, unknown move, your ask)")
            && words.contains("your act: light on (dropped, no seconds, your ask)"),
        "{words}"
    );
    until_said(&mut stream, 4, &beside()).await;
    // New once; then it is in the history.
    assert!(stream.history()[1].0.contains("look the moon (dropped"));
    let words = model.asked()[2].words.clone();
    assert!(
        !words.contains("Events since") && !words.contains("the moon"),
        "{words}"
    );
    // A wake's fresh conversation has none of the words its steps wrote.
    let _ = stream.afresh("opening".into());
    stream.poll(5, &beside(), Fresh::default());
    let_pass(20).await;
    let words = model.asked().last().unwrap().words.clone();
    assert!(!words.contains("the moon"), "{words}");
}

/// Each act of the lamp is told once with what came of it, for as long as there is room, so the
/// stream knows it is already looking at him (the PM's 12:25 on #12464) and what it was refused. The
/// same act again with nothing between is counted. It starts no step.
#[tokio::test]
async fn each_act_is_told_once_with_what_came_of_it_and_starts_no_step() {
    use crate::stream::{Did, Said};
    let asks = "thought: x\nactions:\n- talk: ask what the noise was\n";
    let model = Scripted::new(
        std::iter::once(Turn::says(&[asks]))
            .chain((0..6).map(|_| Turn::says(&[RECORD])))
            .collect(),
    );
    let mut stream = Stream::new(model.clone(), "opening".into());
    let did = |at_us: u64, ask: &str, what: &str, went: &str| Did {
        at_us,
        ask: ask.into(),
        what: what.into(),
        went: went.into(),
    };
    let look = |at_us: u64| Fresh {
        did: vec![did(at_us, "a", "move.look_up", "did")],
        ..Fresh::default()
    };
    stream.poll(10_000_000, &awake(), look(10_000_000));
    let out = until_said(&mut stream, 11_000_000, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!(step.cause, Cause::Clock);
    // The talk it asked for was refused; then two looks more, one after a line of its own.
    let refused = Fresh {
        did: vec![did(
            12_000_000,
            &format!("{}-0", step.id),
            "say",
            "dropped, on_a_call, your ask",
        )],
        ..Fresh::default()
    };
    stream.poll(12_000_000, &awake(), refused);
    stream.poll(13_000_000, &awake(), look(13_000_000));
    stream.poll(14_000_000, &awake(), look(14_000_000));
    let said = Fresh {
        said: vec![Said {
            answers: None,
            at_us: 15_000_000,
            text: "Hi!".into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: false,
        }],
        ..Fresh::default()
    };
    stream.poll(15_000_000, &awake(), said);
    stream.poll(16_000_000, &awake(), look(16_000_000));
    until_said(&mut stream, 610_000_000, &awake()).await;
    until_said(&mut stream, 610_000_001, &awake()).await;
    let_pass(20).await;
    let words = all_told(&stream, &model);
    let acts: Vec<&str> = (words.lines())
        .filter_map(|line| line.strip_prefix("  - "))
        .map(|line| line.split_once("ago, ").map_or(line, |(_, what)| what))
        .collect();
    assert_eq!(
        acts,
        [
            "your act: move.look_up (did)",
            "your act: talk ask what the noise was (dropped, on a call, your ask)",
            "your act: move.look_up (did, 2 times in a row)",
            "you said: \"Hi!\"",
            "your act: move.look_up (did)",
        ],
        "{words}"
    );
    // A wake's fresh conversation keeps the acts, not what its steps wrote; a forget keeps none.
    stream.afresh("opening".into());
    stream.poll(611_000_000, &awake(), Fresh::default());
    until_said(&mut stream, 611_000_001, &awake()).await;
    let words = all_told(&stream, &model);
    assert!(
        words.contains("your act: say (dropped") && !words.contains("the noise"),
        "{words}"
    );
    stream.afresh("opening".into());
    stream.forget_said();
    stream.poll(612_000_000, &awake(), Fresh::default());
    until_said(&mut stream, 612_000_001, &awake()).await;
    let words = all_told(&stream, &model);
    assert!(!words.contains("your act"), "{words}");
}

/// What memory says they left there is told no more: their line and the lamp's to it, in the time so far as in the moment
/// (contract 0.527). The same words said again later, what they said next and all else stay. It is held once memory's few newest
/// lines have it no more, and what hasn't the mark is told as ever.
#[tokio::test]
async fn what_they_left_there_goes_out_of_the_time_so_far() {
    const S: u64 = 1_000_000;
    let model = Scripted::new((0..12).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let answer = |at_us: u64, to: u64, text: &str| Fresh {
        said: vec![crate::stream::Said {
            answers: Some(format!("line-{}", to * S)),
            at_us: at_us * S,
            text: text.into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: false,
        }],
        ..Fresh::default()
    };
    let long = "I had the interview today. ".repeat(20);
    let long = long.trim();
    for (at, words, said) in [
        (10, long, "How did it go?"),
        (20, "What's the weather?", "Rain."),
        (30, long, "And how was it?"),
        (40, "It went well.", "Hooray!"),
    ] {
        stream.poll(at * S, &awake(), worded(at * S, words));
        until_said(&mut stream, (at + 1) * S, &awake()).await;
        stream.poll((at + 2) * S, &awake(), answer(at + 2, at, said));
        until_said(&mut stream, (at + 3) * S, &awake()).await;
    }
    // The last of it is in the time so far once a step more is over.
    until_said(&mut stream, 90 * S, &awake()).await;
    until_said(&mut stream, 90 * S + 1, &awake()).await;
    // Memory's clock, and what it has of the first: written down as it was answered.
    let wall_ms = 1_798_189_200_000;
    let of = |at: u64, heard: &str, left: bool| pai_msgs::LastLine {
        at_unix_ms: wall_ms - (100 - at) * 1_000,
        heard: pai_msgs::memory_told::as_told(heard).into(),
        said: String::new(),
        left,
    };
    let told = |stream: &Stream| {
        let all: Vec<String> = stream
            .history()
            .into_iter()
            .map(|(words, _)| words)
            .collect();
        all.join("\n")
    };
    let has = |all: &str| {
        [
            "How did it go?",
            "weather",
            "Rain.",
            "And how was it?",
            "It went well.",
            "Hooray!",
        ]
        .map(|words| all.contains(words))
    };
    stream.they_left([of(12, long, false)], wall_ms, 100 * S);
    assert_eq!(has(&told(&stream)), [true; 6]);
    assert_eq!(told(&stream).matches("they said").count(), 4);
    stream.they_left(
        [of(12, long, true), of(22, "What's the weather?", false)],
        wall_ms,
        100 * S,
    );
    let left = [false, true, true, true, true, true];
    assert_eq!(has(&told(&stream)), left, "{}", told(&stream));
    assert_eq!(told(&stream).matches("they said").count(), 3);
    // Out of memory's few newest it stays out, and one that memory has of before the stream's day hides nothing.
    stream.they_left([of(2, long, true)], wall_ms, 100 * S);
    assert_eq!(has(&told(&stream)), left);
    until_said(&mut stream, 700 * S, &awake()).await;
    until_said(&mut stream, 700 * S + 1, &awake()).await;
    assert_eq!(has(&all_told(&stream, &model)), left);
}

/// What it noted for its next step goes once as they are said to have left something there, also what a step under way then
/// writes, and the notes after that come back as ever. A mark known already takes nothing (Brain Loop, #13038, 28 Dec).
#[tokio::test]
async fn its_notes_of_before_go_once_as_they_left_it_there() {
    const S: u64 = 1_000_000;
    let noting = |what: &str| {
        let said = format!("the mood: calm\nmy notes: {what}\nactions:\n- note: {what}, kept\n");
        Turn::says(&[said.as_str()])
    };
    let later = "ask about the interview, later";
    let slow = noting("the interview once more").every(Duration::from_millis(60));
    let model = Scripted::new(vec![
        noting(later),
        noting(later),
        slow,
        noting("a bird"),
        noting("a bird"),
        noting("a bird"),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let sent = |at: usize| json!(model.asked()[at].messages[1..]).to_string();
    stream.poll(S, &awake(), worded(S, "I had the interview."));
    until_said(&mut stream, 2 * S, &awake()).await;
    until_said(&mut stream, 10 * S, &awake()).await;
    assert!(sent(1).contains(later), "{}", sent(1));
    // The third step has begun, and is told the note still.
    stream.poll(20 * S, &awake(), Fresh::default());
    tokio::time::sleep(Duration::from_millis(5)).await;
    assert!(sent(2).contains(later));
    let wall_ms = 1_798_189_200_000;
    let left = || pai_msgs::LastLine {
        at_unix_ms: wall_ms - 18_000,
        heard: "I had the interview.".into(),
        said: "How did it go?".into(),
        left: true,
    };
    stream.they_left([left()], wall_ms, 20 * S + 1);
    tokio::time::sleep(Duration::from_millis(1_000)).await;
    until_said(&mut stream, 21 * S, &awake()).await;
    until_said(&mut stream, 30 * S, &awake()).await;
    let last = model.asked().len() - 1;
    assert!(last >= 3 && !sent(3).contains("interview"), "{}", sent(3));
    stream.they_left([left()], wall_ms + 11_000, 31 * S);
    until_said(&mut stream, 40 * S, &awake()).await;
    until_said(&mut stream, 50 * S, &awake()).await;
    let last = model.asked().len() - 1;
    assert!(
        last >= 4 && sent(last).contains("Your notes from your last step: \\\"a bird"),
        "{}",
        sent(last)
    );
}

/// What the world said is new once, and stays among what has happened: a knock is still known when
/// its step is over. What only says that somebody talks isn't kept: the line itself is.
#[tokio::test]
async fn what_the_world_said_stays_told_after_its_step() {
    let model = Scripted::new((0..4).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let knock = Fresh {
        events: vec!["sudden_sound".into()],
        own: vec!["talking (track-1)".into()],
        once: vec!["talking (track-1)".into()],
        ..Fresh::default()
    };
    stream.poll(1_000_000, &awake(), knock);
    until_said(&mut stream, 21_000_000, &awake()).await;
    until_said(&mut stream, 21_000_001, &awake()).await;
    let asked = model.asked();
    let first = &asked[0].words;
    assert!(
        first.contains("Events since the last moment:\n  - 0 s ago: sudden_sound\n")
            && first.contains("talking (track-1)")
            && !first.contains("What has happened"),
        "{first}"
    );
    let next = &asked[1];
    assert_eq!(
        next.messages[1]["content"],
        "At 09:32 on Tuesday:\n  - sudden_sound"
    );
    assert!(
        !next.words.contains("sudden_sound") && !next.words.contains("talking ("),
        "{}",
        next.words
    );
}

/// A bang and then twenty turns of a head: each is told, in the order they came, and none is left out.
#[tokio::test]
async fn a_head_that_turns_takes_no_place_from_what_is_new() {
    let model = Scripted::new(vec![Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let turns: Vec<_> = (0..20).map(|n| format!("facing (track-{n})")).collect();
    let mut own = vec!["touch".to_owned()];
    own.extend(turns.clone());
    let busy = Fresh {
        own,
        slight: turns,
        ..Fresh::default()
    };
    stream.poll(1_000_000, &awake(), busy);
    until_said(&mut stream, 2_000_000, &awake()).await;
    let words = model.asked()[0].words.clone();
    let told = "Events since the last moment:\n  - 0 s ago: touch\n  - 0 s ago: facing (track-0)\n";
    assert!(
        words.contains(told) && !words.contains("not told"),
        "{words}"
    );
    assert!((0..20).all(|n| words.contains(&format!("facing (track-{n})"))));
}

/// While no thought is whole what is new is kept longer than the turns of a head; what came as one was running is still told by the next.
#[tokio::test]
async fn what_is_new_outlasts_the_turns_of_a_head() {
    let model = Scripted::new(vec![Turn::says(&[RECORD]), Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let turns = |from: usize| -> Vec<String> {
        (from..from + MOST_KEPT)
            .map(|n| format!("facing (track-{n})"))
            .collect()
    };
    let busy = |from: usize, new: &str| {
        let mut own = vec![new.to_owned()];
        own.extend(turns(from));
        Fresh {
            own,
            slight: turns(from),
            ..Fresh::default()
        }
    };
    stream.poll(1_000_000, &awake(), busy(100, "touch"));
    stream.poll(1_000_001, &awake(), busy(200, "air"));
    until_said(&mut stream, 2_000_000, &awake()).await;
    until_said(&mut stream, 3_000_000, &awake()).await;
    let asked = model.asked();
    assert!(
        asked[0].words.contains("ago: touch\n") && !asked[0].words.contains("ago: air\n"),
        "{}",
        asked[0].words
    );
    let next = &asked[1].words;
    assert!(
        next.contains("ago: air\n")
            && next.contains("facing (track-247)")
            && !next.contains("ago: touch\n"),
        "{next}"
    );
}

/// Its next thought may be half an hour off: that has the note still, and isn't told it is of the last ten minutes. The one behind has it no more.
#[tokio::test]
async fn a_note_stays_until_the_next_thought_has_had_it() {
    const S: u64 = 1_000_000;
    let with_note = "seeing: a desk\nactions:\n- note: he likes green tea\n";
    let mut turns = vec![Turn::says(&[with_note])];
    turns.extend((0..6).map(|_| Turn::says(&[RECORD])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_for_what_it_waits_for();
    let bang = |which: &str| Fresh {
        events: vec![format!("sudden_sound ({which})")],
        begins: true,
        ..Fresh::default()
    };
    stream.poll(S, &awake(), Fresh::default());
    until_said(&mut stream, 5 * S, &awake()).await;
    for at_s in [600, 1_200, 1_800] {
        stream.poll(at_s * S, &awake(), Fresh::default());
    }
    stream.poll(1_805 * S, &awake(), bang("one"));
    until_said(&mut stream, 1_806 * S, &awake()).await;
    stream.poll(2_500 * S, &awake(), bang("two"));
    until_said(&mut stream, 2_501 * S, &awake()).await;
    let of = |which: &str| {
        let asked = model.asked();
        let one = asked.iter().find(|ask| ask.words.contains(which));
        one.expect("a thought told of it").words.clone()
    };
    let (one, two) = (of("ago: sudden_sound (one)"), of("ago: sudden_sound (two)"));
    assert!(
        one.contains("Notes you asked to be kept:\n") && one.contains("\"he likes green tea\""),
        "{one}"
    );
    assert!(!two.contains("he likes green tea"), "{two}");
}

/// What people do after one of the lamp's acts is told after it, in order and in their own words, with
/// how the act ended: a line that cuts one, a thanks over its last words and a leaving. Nothing in
/// code says what it means (the PM's 22:14 on #12831).
#[tokio::test]
async fn what_people_did_after_its_acts_follows_them_in_order() {
    use crate::stream::{Did, Said};
    let model = Scripted::new((0..6).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let first = Fresh {
        did: vec![Did {
            at_us: 10_000_000,
            ask: "s1-0".into(),
            what: "move.lean".into(),
            went: "cut".into(),
        }],
        said: vec![Said {
            answers: None,
            at_us: 13_000_000,
            text: "Rain all day, and wind in the evening".into(),
            cut: true,
            heard: None,
            ask: None,
            own: true,
            due: false,
        }],
        ..worded(14_000_000, "Stop, I know.")
    };
    stream.poll(14_000_000, &awake(), first);
    until_said(&mut stream, 15_000_000, &awake()).await;
    until_said(&mut stream, 16_000_000, &awake()).await;
    let words = all_told(&stream, &model);
    let at = |what: &str| {
        let at = words.find(what);
        at.unwrap_or_else(|| panic!("{what}: {words}"))
    };
    let (act, said) = (
        at("your act: move.lean (cut)"),
        at("you said: \"Rain all day, and wind in the evening\" (cut short)"),
    );
    assert!(act < said && said < at("Stop, I know."), "{words}");
}

/// A moment with nothing new says so plainly, and each moment carries the notes the stream wrote
/// in the last ten minutes, so a quiet room reads as quiet and the same note isn't written
/// again (the PM's 13:46 on #12464). A forget lets the notes go.
#[tokio::test]
async fn a_quiet_moment_says_nothing_new_and_tells_its_own_notes() {
    let with_note =
        "seeing: an empty desk\nthought: he likes tea\nactions:\n- note: he likes green tea\n";
    let mut turns = vec![Turn::says(&[with_note])];
    turns.extend((0..6).map(|_| Turn::says(&[RECORD])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &awake(), Fresh::default());
    // The first step has no step before it: no "nothing new" line.
    until_said(&mut stream, 5_000_000, &awake()).await;
    until_said(&mut stream, 5_000_001, &awake()).await;
    let asked = model.asked();
    assert!(
        !asked[0].words.contains("Nothing new"),
        "{}",
        asked[0].words
    );
    // The second, begun as the first ended with nothing come: said plainly, with its note.
    let words = asked[1].words.clone();
    assert!(
        words.contains("Nothing new since your last step (0 s ago).\n"),
        "{words}"
    );
    assert!(
        words.contains(
            "Notes you asked to be kept in the last 10 minutes:\n  - 0 s ago: \"he likes green tea\"\n"
        ),
        "{words}"
    );
    // A line came while the third step ran: the fourth tells it, and says no "nothing new".
    stream.poll(6_000_000, &awake(), heard("hello"));
    until_said(&mut stream, 9_000_000, &awake()).await;
    until_said(&mut stream, 9_000_001, &awake()).await;
    let words = model.asked()[3].words.clone();
    assert!(
        !words.contains("Nothing new") && words.contains("\"hello\""),
        "{words}"
    );
    assert!(words.contains("he likes green tea"), "{words}");
    // A forget lets the notes go.
    stream.afresh("opening".into());
    stream.forget_said();
    stream.poll(10_000_000, &awake(), Fresh::default());
    until_said(&mut stream, 10_000_001, &awake()).await;
    let words = model.asked().last().unwrap().words.clone();
    assert!(!words.contains("Notes you asked to be kept"), "{words}");
}

/// Steps to which nothing new came and which do the same fold into one entry, with their count, their
/// first and last time and the newest record. Another act, or something new, begins the next.
#[test]
fn steps_alike_with_nothing_new_fold_into_one_entry() {
    let rests = |at: u64, when: &str, thought: &str| {
        Entry::new(at, when, format!("thought: {thought}\nactions: none"))
    };
    let mut conversation = Conversation::new("opening".into());
    conversation.keep(rests(1, "09:32", "quiet"), false);
    conversation.keep(rests(2, "09:33", "still quiet"), false);
    assert_eq!(conversation.exchanges(), 1);
    let last = conversation.newest().unwrap();
    assert_eq!((last.until_us, last.times), (2, 2));
    assert_eq!(last.when, ("09:32".to_owned(), "09:33".to_owned()));
    assert_eq!(last.answer, "thought: still quiet\nactions: none");
    // A rest that something came to is its own (tests-9674, #12641 c7983976973).
    conversation.keep(rests(3, "09:33", "he's reading to himself"), true);
    assert_eq!(conversation.exchanges(), 2);
    // An act begins one, and the same act again goes on with it.
    conversation.keep(Entry::new(4, "09:33", RECORD.into()), false);
    conversation.keep(Entry::new(5, "09:34", RECORD.into()), false);
    assert_eq!(conversation.exchanges(), 3);
    assert_eq!(conversation.newest().unwrap().times, 2);
    conversation.keep(rests(6, "09:34", "quiet"), false);
    assert_eq!(conversation.exchanges(), 4);
}

/// Each moment says what the light shows, whose it is and since when, as `world/state` has them,
/// so the stream doesn't ask for the light it already has (the PM's 16:51 on #12464, item 3).
#[test]
fn the_moment_says_what_the_light_shows_whose_it_is_and_since_when() {
    use crate::stream::{Now, view};
    let now = 3_000_000_000u64;
    let world = json!({"self": {"light": {
        "on": true, "colour": "warm", "level": 3, "whose": "lamp", "ask": "run-4-0",
        "since_us": now - 40_000_000, "drawn": true,
    }}});
    let told = "Your light now: warm at level 3 of 5, the light you asked for, since 40 s ago.\n";
    assert_eq!(Now::of(&world).words(now), told);
    // In words alone: the picture holds no ask's id and no monotonic time.
    let seen = view(Some(&world), Some(true));
    assert_eq!(seen.now.words(now), told);
    assert!(!seen.picture.contains("light"), "{}", seen.picture);
    assert_eq!(Now::of(&json!({"self": {}})).words(now), "");
}

/// Beside the newest picture goes the one it first described as it still does: while it says the same again that one stays,
/// so what has come since is new in front of it. Once it says something else, that picture takes its place. Of pictures in
/// which something moves it sees the change itself, and shut eyes and a forget keep none.
#[tokio::test]
async fn the_picture_it_described_goes_with_the_newest() {
    let sees = |what: &str| -> Turn {
        let step = format!("seeing: {what}\nlistening: nothing\nthought: quiet\nactions: none\n");
        Turn::says(&[step.leak()])
    };
    let mut turns: Vec<Turn> = (0..6).map(|_| sees("they write in a notebook")).collect();
    turns.extend((0..14).map(|_| sees("a red box beside the notebook")));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let picture = |at_us: u64, changed_pct: u8| Fresh {
        frames: vec![Frame {
            at_us,
            jpeg: format!("small {at_us}").into_bytes(),
            changed_pct: Some(changed_pct),
            large: Some(format!("large {at_us}").into_bytes()),
            pose: None,
        }],
        ..Fresh::default()
    };
    // Which pictures each step was sent, by when they were taken.
    let sent = |n: usize| -> Vec<u64> {
        let asked = json!(model.asked()[n].messages).to_string();
        // The newest is sent large, the one before it small.
        let of = |at: &u64| {
            ["large", "small"]
                .iter()
                .any(|size| asked.contains(&base64(format!("{size} {at}").as_bytes())))
        };
        (1..=9)
            .map(|second| second * 10_000_000)
            .filter(of)
            .collect()
    };
    for n in 1..=5u64 {
        let at = n * 10_000_000;
        stream.poll(at, &awake(), picture(at, 0));
        // The step that began as the one before ended had that one's picture, and ends first.
        until_said(&mut stream, at + 1, &awake()).await;
        until_said(&mut stream, at + 2, &awake()).await;
    }
    let asked = model.asked();
    let at = |second: u64| {
        let words = format!("large {}", second * 10_000_000);
        asked.iter().position(|ask| {
            json!(ask.messages)
                .to_string()
                .contains(&base64(words.as_bytes()))
        })
    };
    assert_eq!(sent(at(1).unwrap()), [10_000_000], "nothing described yet");
    let pairs: Vec<Vec<u64>> = (0..asked.len()).map(sent).collect();
    // The first stays beside the newest while it says the same.
    assert!(
        pairs.contains(&vec![10_000_000, 20_000_000])
            && pairs.contains(&vec![10_000_000, 30_000_000]),
        "{pairs:?}"
    );
    assert!(!pairs.contains(&vec![20_000_000, 30_000_000]), "{pairs:?}");
    // It has said something new of a later one: that one now.
    let last = pairs
        .iter()
        .rfind(|pair| pair.contains(&50_000_000))
        .unwrap();
    assert_eq!(*last, [30_000_000, 50_000_000], "{pairs:?}");
    let told = asked
        .iter()
        .find(|ask| ask.words.contains("Two pictures"))
        .unwrap();
    assert!(
        told.words.contains("Two pictures from your camera are attached: the one of 10 s ago, then the newest (0 s ago).\n\
             What you saw in the first: \"they write in a notebook\"\n"),
        "{}",
        told.words
    );
    // Something moves: it goes before those too.
    let mut moves = picture(60_000_000, 9);
    (moves.frames).insert(0, picture(59_700_000, 0).frames.remove(0));
    stream.poll(60_000_000, &awake(), moves);
    until_said(&mut stream, 60_000_001, &awake()).await;
    until_said(&mut stream, 60_000_002, &awake()).await;
    let told = |words: &str| {
        let asked = model.asked();
        let ask = asked.iter().rfind(|ask| ask.words.contains(words));
        ask.map(|ask| ask.words.clone())
    };
    let moving = told("then the last 2, oldest first").expect("before the moving ones");
    assert!(
        moving.contains("3 pictures from your camera are attached: the one of 30 s ago"),
        "{moving}"
    );
    // Shut eyes let it go.
    stream.eyes_closed();
    let before = model.asked().len();
    stream.poll(70_000_000, &awake(), picture(70_000_000, 0));
    until_said(&mut stream, 70_000_001, &awake()).await;
    until_said(&mut stream, 70_000_002, &awake()).await;
    let asked = model.asked();
    let first = (asked[before..].iter()).find(|ask| ask.words.contains("picture"));
    let first = &first.unwrap().words;
    assert!(!first.contains("Two pictures"), "{first}");
}

/// The picture of who has gone doesn't go out beside somebody else's, though the words are true of both. Whoever joins them,
/// or is out of view for a moment, ends nothing; an empty desk's picture stays for whoever comes with something.
#[tokio::test]
async fn no_picture_of_who_has_gone_goes_with_another() {
    // A face by its number; 0 is somebody seen by their body alone.
    let view = |faces: &[u64], nobody_here: bool| {
        let known: Vec<_> = (faces.iter().filter(|n| **n > 0))
            .map(|n| json!({"face": {"n": n}}))
            .collect();
        let mut world = json!({"people": known});
        if faces.contains(&0) {
            world["signals"] = json!({"body": {"score": 0.8}});
        }
        View {
            nobody_here,
            people: known.len() as u8,
            world,
            ..awake()
        }
    };
    for (what, first, then, nobody_here, kept) in [
        ("a body alone, still there", vec![0], vec![0], false, true),
        (
            "a body alone, and nobody is here",
            vec![0],
            vec![],
            true,
            false,
        ),
        (
            "an empty desk, and nobody is here",
            vec![],
            vec![],
            true,
            true,
        ),
        ("a coat on a chair", vec![0], vec![0], true, true),
        (
            "a face has gone, a coat is there",
            vec![4],
            vec![0],
            true,
            false,
        ),
        ("the same one", vec![4], vec![4], false, true),
        ("somebody else", vec![4], vec![5], false, false),
        ("one joins them", vec![4], vec![4, 5], false, true),
        ("out of view for a moment", vec![4], vec![], false, true),
        ("nobody is here", vec![4], vec![], true, false),
        (
            "somebody comes to an empty desk",
            vec![],
            vec![5],
            false,
            true,
        ),
    ] {
        let says = "seeing: somebody at the desk, typing\nlistening: nothing\nactions: none\n";
        let model = Scripted::new((0..8).map(|_| Turn::says(&[says])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        for (at, faces, nobody_here) in [
            (10_000_000, &first, false),
            (20_000_000, &then, nobody_here),
        ] {
            let view = view(faces, nobody_here);
            let picture = Fresh {
                frames: vec![Frame {
                    at_us: at,
                    jpeg: format!("small {at}").into_bytes(),
                    changed_pct: Some(0),
                    large: None,
                    pose: None,
                }],
                ..Fresh::default()
            };
            stream.poll(at, &view, picture);
            until_said(&mut stream, at + 1, &view).await;
            until_said(&mut stream, at + 2, &view).await;
        }
        let asked = model.asked();
        let two = asked.iter().any(|ask| ask.words.contains("Two pictures"));
        assert_eq!(two, kept, "{what}");
    }
}

/// A moment shows only pictures of now: the newest alone when nothing changes, the last ten when
/// something moves in them or someone spoke; an empty or oversized one never, one past
/// `PICTURE_KEEPS` never, and none stays in the history (the PM's 23:49 on #12464, point 5). Before them goes the one it
/// described last (#13006).
#[tokio::test]
async fn ten_pictures_when_something_moves_or_someone_speaks_and_one_when_nothing_does() {
    let model = Scripted::new((0..6).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    // Eleven pictures a third of a second apart, the last at `to_us`, each with what changed.
    let eleven = |to_us: u64, changed: [u8; 11]| -> Vec<Frame> {
        (0u64..11)
            .zip(changed)
            .map(|(n, pct)| Frame {
                at_us: to_us - (10 - n) * 333_000,
                jpeg: format!("{to_us}-{n}").into_bytes(),
                changed_pct: Some(pct),
                large: None,
                pose: None,
            })
            .collect()
    };
    let pictures = |frames: Vec<Frame>| Fresh {
        frames,
        ..Fresh::default()
    };
    let settle = || let_pass(20);
    let still = [0, 1, 0, 0, 1, 0, 0, 1, 0, 1, 0];
    // Step 1, nothing moving: the newest alone, the empty and the oversized one let go.
    let mut first = eleven(4_000_000, still);
    for jpeg in [Vec::new(), vec![0; FRAME_MOST_BYTES + 1]] {
        first.push(Frame {
            at_us: 4_000_000,
            jpeg,
            changed_pct: Some(100),
            large: None,
            pose: None,
        });
    }
    stream.poll(4_000_000, &awake(), pictures(first));
    settle().await;
    // Step 2, 0.3 s after the newest: a hand moved in one of them, and all ten are shown.
    let moved = [0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0];
    stream.poll(8_300_000, &awake(), pictures(eleven(8_000_000, moved)));
    settle().await;
    // Step 3: nothing moves, and someone spoke: the last ten too.
    let spoke = Fresh {
        frames: eleven(12_000_000, still),
        ..heard("look at this")
    };
    stream.poll(12_000_000, &awake(), spoke);
    settle().await;
    // Step 4, 16 s on with no newer one: none.
    stream.poll(28_000_000, &awake(), Fresh::default());
    settle().await;
    stream.poll(28_000_001, &awake(), Fresh::default());
    let asked = model.asked();
    let pictured = |at: usize| -> Vec<String> {
        let last = asked[at].messages.len() - 1;
        asked[at]
            .messages
            .iter()
            .enumerate()
            .filter_map(|(n, message)| Some((n, message["content"].as_array()?)))
            .flat_map(|(n, parts)| {
                assert_eq!(n, last, "a picture outside the moment");
                parts.iter().skip(1)
            })
            .map(|part| part["image_url"]["url"].as_str().unwrap().to_owned())
            .collect()
    };
    let urls = |to_us: u64, from: u64| -> Vec<String> {
        (from..11)
            .map(|n| {
                let jpeg = format!("{to_us}-{n}");
                format!("data:image/jpeg;base64,{}", base64(jpeg.as_bytes()))
            })
            .collect()
    };
    assert_eq!(pictured(0), urls(4_000_000, 10));
    assert!(
        asked[0]
            .words
            .contains("Your camera's newest picture is attached (0 s ago).\n"),
        "{}",
        asked[0].words
    );
    // All three say the same of what they see: the first one's picture stays.
    for (at, to_us, first) in [(1, 8_000_000, "4 s"), (2, 12_000_000, "8 s")] {
        let ten = format!(
            "11 pictures from your camera are attached: the one of {first} ago, then the last 10, oldest first, about a \
             third of a second apart; the last is the newest (0 s ago).\n"
        );
        let mut both = urls(4_000_000, 10);
        both.extend(urls(to_us, 1));
        assert_eq!(pictured(at), both, "step {}", at + 1);
        assert!(asked[at].words.contains(&ten), "{}", asked[at].words);
    }
    assert!(pictured(3).is_empty());
    assert!(
        !asked[3].words.contains("picture is attached")
            && asked[3].words.contains("Nothing new since your last step"),
        "{}",
        asked[3].words
    );
    assert!(!stream.sees());
    // The journal's counts: five steps begun, the first three with a picture.
    assert_eq!(stream.take_seen_counts(), (5, 3));
    assert_eq!(stream.take_seen_counts(), (0, 0));
    // The history holds no picture.
    let history = format!("{:?}", stream.history());
    assert!(!history.contains("base64"), "{history}");
}

/// The number a moment shows is a setting (`--pictures`), kept within 1 to 10.
#[tokio::test]
async fn how_many_pictures_a_moment_shows_is_a_setting() {
    for (set, shown) in [(3, 3), (0, 1), (99, 8)] {
        let model = Scripted::new(vec![Turn::says(&[RECORD])]);
        let mut stream = Stream::new(model.clone(), "opening".into()).showing(set);
        let frames = (0u64..8)
            .map(|n| Frame {
                at_us: 4_000_000 + n,
                jpeg: vec![n as u8],
                changed_pct: Some(50),
                large: None,
                pose: None,
            })
            .collect();
        stream.poll(
            4_000_010,
            &awake(),
            Fresh {
                frames,
                ..Fresh::default()
            },
        );
        let_pass(20).await;
        let sent = serde_json::to_string(&model.asked()[0].messages).unwrap();
        assert_eq!(sent.matches("data:image/jpeg").count(), shown, "{set}");
    }
}

/// The pictures' base64 is RFC 4648's, padding and all.
#[test]
fn base64_is_rfc_4648s() {
    for (bytes, said) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64(bytes.as_bytes()), said);
    }
    assert_eq!(base64(&[0xff, 0xfe, 0x00]), "//4A");
}

/// The route refusing a step that carried a picture: the step goes on at once without it, its
/// moment kept, the journal told how many so far, and pictures rest (the PM's 15:35 on #12464).
#[tokio::test]
async fn a_refused_picture_steps_on_without_it() {
    let script = pai_model_standin::Script::parse(
        &json!({"turns": [
            {"status": 400},
            {"again": true, "first_ms": 1, "every_ms": 1, "say": RECORD},
        ]})
        .to_string(),
    )
    .unwrap();
    let standin = pai_model_standin::Standin::start(script).unwrap();
    let chat = pai_mind::model::ChatModel::new(
        pai_mind::model::Route {
            url: format!("{}/chat/completions", standin.base_url()),
            model: "qwen/qwen4-35b-a3b".into(),
            extra: route::thinking_off(),
            deepseek: false,
        },
        standin.token(),
    )
    .unwrap()
    .telling_refusals();
    let mut stream = Stream::new(std::sync::Arc::new(chat), "opening".into());
    let seen = Fresh {
        frames: vec![Frame {
            at_us: 1_000_000,
            jpeg: b"foo".to_vec(),
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..called("look at this")
    };
    stream.poll(1_000_000, &awake(), seen);
    let out = until_said(&mut stream, 1_000_001, &awake()).await;
    assert_eq!(out, [Out::ImagesRefused(1, 1)]);
    // The same moment goes again at once, with no picture, and is answered.
    let out = until_said(&mut stream, 1_000_002, &awake()).await;
    assert!(
        matches!(out.as_slice(), [Out::Step(step, _)] if step.id == "2"),
        "{out:?}"
    );
    let asked = standin.asked();
    let first = serde_json::to_string(&asked[0].body["messages"]).unwrap();
    let second = serde_json::to_string(&asked[1].body["messages"]).unwrap();
    assert!(first.contains("image_url"), "{first}");
    assert!(
        !second.contains("image_url") && !second.contains("newest picture"),
        "{second}"
    );
    assert!(second.contains("look at this"), "{second}");
    // Pictures rest: none is asked for a while, and none given is shown.
    assert!(!stream.wants_picture(5_000_000));
    assert!(!stream.sees());
}

/// The camera saying it has no picture (shut, muted, stale) lets the conversation's picture go
/// at once, not 10 s later (Reviewer 1 on #12668).
#[tokio::test]
async fn no_picture_from_the_camera_lets_the_last_one_go_at_once() {
    let model = Scripted::new((0..4).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let seen = Fresh {
        frames: vec![Frame {
            at_us: 1_000_000,
            jpeg: b"foo".to_vec(),
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..Fresh::default()
    };
    stream.poll(1_000_000, &awake(), seen);
    until_said(&mut stream, 1_000_001, &awake()).await;
    assert!(stream.sees());
    stream.no_picture();
    assert!(!stream.sees());
    // The step under way was asked before; the one after it carries no picture.
    until_said(&mut stream, 1_000_002, &awake()).await;
    until_said(&mut stream, 1_000_003, &awake()).await;
    let next = serde_json::to_string(&model.asked()[2].messages).unwrap();
    assert!(!next.contains("image_url"), "{next}");
}

/// A mute while a step runs (`no picture` while it is under way): that step's picture is never
/// kept with its exchange, so the next ask carries none (Reviewer 1's HOLD on #12676).
#[tokio::test]
async fn no_picture_while_a_step_runs_never_brings_its_picture_back() {
    let model = Scripted::new((0..3).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let seen = Fresh {
        frames: vec![Frame {
            at_us: 1_000_000,
            jpeg: b"foo".to_vec(),
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..Fresh::default()
    };
    stream.poll(1_000_000, &awake(), seen);
    assert!(stream.stepping());
    stream.no_picture();
    until_said(&mut stream, 1_000_001, &awake()).await;
    assert!(!stream.sees());
    until_said(&mut stream, 1_000_002, &awake()).await;
    let asked = model.asked();
    let first = serde_json::to_string(&asked[0].messages).unwrap();
    let next = serde_json::to_string(&asked[1].messages).unwrap();
    assert!(
        first.contains("image_url"),
        "the step under way had gone with it"
    );
    assert!(!next.contains("image_url"), "{next}");
}

/// Only the newest picture goes large, where the eyes gave it so: the model points in that one. The
/// older ones, and a newest one with no larger, go small.
#[tokio::test]
async fn the_newest_picture_alone_goes_large() {
    let model = Scripted::new((0..2).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let frame = |at_us: u64, large: Option<&[u8]>| Frame {
        at_us,
        jpeg: format!("small-{at_us}").into_bytes(),
        changed_pct: Some(100),
        large: large.map(<[u8]>::to_vec),
        pose: None,
    };
    let has = |words: &str, jpeg: &[u8]| words.contains(&crate::stream::base64(jpeg));
    let mut told = async |now_us: u64, frames: Vec<Frame>| {
        let fresh = Fresh {
            frames,
            ..Fresh::default()
        };
        stream.poll(now_us, &awake(), fresh);
        let_pass(20).await;
        serde_json::to_string(&model.asked().last().unwrap().messages).unwrap()
    };
    let two = vec![
        frame(1_000_000, Some(b"the first, large")),
        frame(1_300_000, Some(b"the second, large")),
    ];
    let words = told(1_400_000, two).await;
    assert!(has(&words, b"small-1000000") && has(&words, b"the second, large"));
    assert!(!has(&words, b"the first, large") && !has(&words, b"small-1300000"));
    let words = told(2_000_000, vec![frame(1_900_000, None)]).await;
    assert!(has(&words, b"small-1900000") && has(&words, b"small-1300000"));
    assert!(!has(&words, b"the second, large"));
}

/// The larger picture fetched as the moment is due (contract 0.535): what the model is sent is the same, to the byte,
/// as when every picture brought its larger one along, and none is asked for but the one that is sent.
#[tokio::test]
async fn a_moment_fetches_the_larger_one_of_its_newest_picture_and_sends_the_same() {
    let frame = |at_us: u64, large: bool| Frame {
        at_us,
        jpeg: format!("small-{at_us}").into_bytes(),
        changed_pct: Some(100),
        large: large.then(|| format!("large-{at_us}").into_bytes()),
        pose: None,
    };
    let with = |frames: Vec<Frame>| Fresh {
        frames,
        ..Fresh::default()
    };
    let sent = async |model: &Scripted| {
        let_pass(20).await;
        (model.asked().iter())
            .map(|asked| serde_json::to_string(&asked.messages).unwrap())
            .collect::<Vec<_>>()
    };
    let models: [_; 2] =
        std::array::from_fn(|_| Scripted::new((0..2).map(|_| Turn::says(&[RECORD])).collect()));
    let mut brought = Stream::new(models[0].clone(), "opening".into());
    let mut fetched = Stream::new(models[1].clone(), "opening".into()).fetching_larger();
    let mut asked = Vec::new();
    for (moment, now_us) in [1_400_000, 3_000_000].into_iter().enumerate() {
        let taken = [now_us - 400_000, now_us - 100_000];
        brought.poll(
            now_us,
            &awake(),
            with(taken.map(|at| frame(at, true)).to_vec()),
        );
        // Due, it waits: nothing is sent before the larger one is here, however often it is looked at.
        fetched.poll(
            now_us - 60_000,
            &awake(),
            with(taken.map(|at| frame(at, false)).to_vec()),
        );
        fetched.poll(now_us - 30_000, &awake(), Fresh::default());
        assert_eq!(sent(&models[1]).await.len(), moment, "sent without it");
        let of_us = fetched.wants_larger().expect("the larger one is asked for");
        asked.push(of_us);
        fetched.larger(of_us, Some(format!("large-{of_us}").into_bytes()));
        assert_eq!(fetched.wants_larger(), None, "asked for twice");
        fetched.poll(now_us, &awake(), Fresh::default());
        let (one, other) = (sent(&models[0]).await, sent(&models[1]).await);
        assert_eq!(one.len(), moment + 1);
        assert!(one[moment].contains(&crate::stream::base64(format!("large-{of_us}").as_bytes())));
        assert_eq!(one, other, "another moment");
        // The step's answer is taken before the next.
        brought.poll(now_us + 100_000, &View::default(), Fresh::default());
        fetched.poll(now_us + 100_000, &View::default(), Fresh::default());
    }
    assert_eq!(asked, [1_300_000, 2_900_000]);
}

/// A moment never hangs on a larger picture: it goes with the small one when there is none to be had, or when it takes
/// longer than one call may, though newer pictures come meanwhile. With no picture left, it goes without.
#[tokio::test]
async fn a_moment_goes_with_the_small_picture_when_the_larger_one_is_not_to_be_had() {
    let small = |at_us: u64| Fresh {
        frames: vec![Frame {
            at_us,
            jpeg: format!("small-{at_us}").into_bytes(),
            changed_pct: Some(0),
            large: None,
            pose: None,
        }],
        ..Fresh::default()
    };
    let stream = || {
        let model = Scripted::new(vec![Turn::says(&[RECORD])]);
        let stream = Stream::new(model.clone(), "opening".into()).fetching_larger();
        (model, stream)
    };
    let sent = async |model: &Scripted| {
        let_pass(20).await;
        (model.asked().first()).map(|asked| serde_json::to_string(&asked.messages).unwrap())
    };
    let shows = |words: &str, at_us: u64| {
        words.contains(&crate::stream::base64(format!("small-{at_us}").as_bytes()))
    };
    let wait = crate::glimpse::WAIT.as_micros() as u64;

    let (model, mut none) = stream();
    none.poll(1_000_000, &awake(), small(900_000));
    none.larger(900_000, None);
    none.poll(1_050_000, &awake(), Fresh::default());
    assert!(shows(&sent(&model).await.unwrap(), 900_000));

    let (model, mut late) = stream();
    late.poll(1_000_000, &awake(), small(900_000));
    late.poll(1_300_000, &awake(), small(1_250_000));
    assert_eq!(late.wants_larger(), Some(1_250_000), "the newest by now");
    late.poll(1_000_000 + wait - 1, &awake(), Fresh::default());
    assert_eq!(sent(&model).await, None);
    late.poll(1_000_000 + wait, &awake(), Fresh::default());
    assert!(shows(&sent(&model).await.unwrap(), 1_250_000));

    // The internet goes while it is waited for: it isn't asked for at every look until that is back.
    let (_, mut offline) = stream();
    offline.poll(1_000_000, &awake(), small(900_000));
    assert_eq!(offline.wants_larger(), Some(900_000));
    let gone = View {
        awake: false,
        ..awake()
    };
    offline.poll(1_050_000, &gone, Fresh::default());
    assert_eq!(offline.wants_larger(), None);
    offline.poll(1_100_000, &awake(), Fresh::default());
    assert_eq!(offline.wants_larger(), Some(900_000));

    let (model, mut shut) = stream();
    shut.poll(1_000_000, &awake(), small(900_000));
    shut.no_picture();
    shut.poll(1_050_000, &awake(), Fresh::default());
    assert!(!shows(&sent(&model).await.unwrap(), 900_000));
    assert_eq!(shut.wants_larger(), None);
}

/// What happens begins its moment at once still, though that waits for its larger picture: also in the pause after a step
/// that failed, when none begins by the clock.
#[tokio::test]
async fn what_happened_begins_its_moment_at_once_after_the_wait_for_its_larger_picture() {
    let failed = Turn {
        end: End::Failed,
        ..Turn::says(&[])
    };
    let model = Scripted::new(vec![failed, Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into()).fetching_larger();
    for now_us in [1_000_000, 1_020_000, 1_040_000] {
        stream.poll(now_us, &awake(), Fresh::default());
        let_pass(20).await;
    }
    assert_eq!(model.asked().len(), 1, "no pause after the failed step");
    let picture = Frame {
        at_us: 1_050_000,
        jpeg: b"small".to_vec(),
        changed_pct: Some(0),
        large: None,
        pose: None,
    };
    let touched = Fresh {
        events: vec!["touched on the head".into()],
        frames: vec![picture],
        ..Fresh::default()
    };
    stream.poll(1_060_000, &awake(), touched);
    let of_us = stream.wants_larger().expect("a moment waits");
    stream.larger(of_us, Some(b"large".to_vec()));
    stream.poll(1_080_000, &awake(), Fresh::default());
    let_pass(20).await;
    let asked = model.asked();
    let words = serde_json::to_string(&asked.get(1).expect("no moment").messages).unwrap();
    assert!(words.contains("touched on the head"), "{words}");
    assert!(words.contains(&crate::stream::base64(b"large")));
}

/// sim-2's hard case: a larger picture that isn't to be had, with the camera fine, leaves the moment its small ones.
/// Only a shut camera, or a yes taken back, takes them too.
#[test]
fn a_refused_larger_picture_is_no_shut_camera() {
    use crate::glimpse::{Given, answered};
    use pai_msgs::camera_glimpse::{GONE, NONE};
    let refused = |why: &str| Err(std::io::Error::other(why.to_owned()));
    let picture = |at_us: u64| {
        let said = json!({"width": 800, "height": 600, "at_us": at_us, "at_unix_ms": 2});
        Ok((said, Some(b"large".to_vec())))
    };
    assert_eq!(answered(refused(GONE), Some(7)), Given::Larger(7, None));
    let late = std::io::ErrorKind::TimedOut.into();
    assert_eq!(answered(Err(late), Some(7)), Given::Larger(7, None));
    assert_eq!(answered(picture(8), Some(7)), Given::Larger(7, None));
    assert_eq!(
        answered(picture(7), Some(7)),
        Given::Larger(7, Some(b"large".to_vec()))
    );
    assert_eq!(answered(refused(NONE), Some(7)), Given::NoPicture);
    assert_eq!(answered(refused(NONE), None), Given::NoPicture);
    assert_eq!(answered(refused("busy"), None), Given::Failed);
}

/// The size asked is one `camera/glimpse` takes: within its bounds, below its default.
#[test]
fn the_picture_is_asked_small() {
    use crate::glimpse::LONGEST;
    use pai_msgs::camera_glimpse::{self, LEAST_SIDE, asked};
    let longest = |body: serde_json::Value| asked(&body).map(|ask| ask.longest);
    assert_eq!(longest(json!({ "longest": LONGEST })), Some(LONGEST));
    assert!((LEAST_SIDE..camera_glimpse::LONGEST).contains(&LONGEST));
    let newest = crate::glimpse::NEWEST;
    assert_eq!(longest(json!({ "longest": newest })), Some(newest));
}

/// The camera's answers as the stream takes them: a picture only with a good `Glimpse` and a
/// JPEG within the most; anything else none.
#[test]
fn a_glimpse_is_taken_only_whole_and_small() {
    use crate::glimpse::{Given, given_of};
    let taken = |changed_pct, large: Option<&[u8]>, pose| {
        Given::Picture(Frame {
            at_us: 1,
            jpeg: b"jpeg".to_vec(),
            changed_pct,
            large: large.map(<[u8]>::to_vec),
            pose,
        })
    };
    use pai_msgs::camera_glimpse::MOST_BYTES;
    let good = json!({"width": 640, "height": 480, "at_us": 1, "at_unix_ms": 2});
    assert_eq!(
        given_of(&good, Some(b"jpeg".to_vec())),
        taken(None, None, None)
    );
    assert_eq!(given_of(&good, None), Given::Failed);
    assert_eq!(given_of(&good, Some(Vec::new())), Given::Failed);
    assert_eq!(
        given_of(&good, Some(vec![0; MOST_BYTES + 1])),
        Given::Failed
    );
    let moved = json!({"width": 320, "height": 240, "at_us": 1, "at_unix_ms": 2, "changed_pct": 7});
    assert_eq!(
        given_of(&moved, Some(b"jpeg".to_vec())),
        taken(Some(7), None, None)
    );
    // Both sizes of one picture, and where it was taken.
    let both = json!({"width": 320, "height": 240, "at_us": 1, "at_unix_ms": 2, "pose": {"base_yaw": 0.5, "shoulder": 0.0, "elbow": 0.0, "head_roll": 0.0, "head_pitch": 0.25},
        "larger": {"width": 800, "height": 600, "from": 4}});
    assert_eq!(
        given_of(&both, Some(b"jpeglarge".to_vec())),
        taken(
            None,
            Some(b"large"),
            Some(pai_msgs::head_settle::Pose {
                base_yaw: 0.5,
                shoulder: 0.0,
                elbow: 0.0,
                head_roll: 0.0,
                head_pitch: 0.25,
            })
        )
    );
    assert_eq!(given_of(&both, Some(b"jpeg".to_vec())), Given::Failed);
    let wide = json!({"width": 5000, "height": 480, "at_us": 1, "at_unix_ms": 2});
    assert_eq!(given_of(&wide, Some(b"jpeg".to_vec())), Given::Failed);
    assert_eq!(
        given_of(&json!({"no": "glimpse"}), Some(b"jpeg".to_vec())),
        Given::Failed
    );
}

/// A picture as the eyes give it, and nothing said of it but its time.
fn picture_of(jpeg: &[u8]) -> crate::glimpse::Given {
    crate::glimpse::Given::Picture(Frame {
        at_us: 1,
        jpeg: jpeg.to_vec(),
        changed_pct: None,
        large: None,
        pose: None,
    })
}

/// The asking thread: one call at a time, none again within a third of a second, and what it gave taken at
/// the loop's next look; never a wait on the loop's side.
#[test]
fn glimpses_are_asked_one_at_a_time_off_the_loop() {
    use crate::glimpse::{AT_MOST_EVERY, Given, Glimpses};
    let answers = std::sync::Arc::new(std::sync::Mutex::new(vec![
        Given::NoPicture,
        picture_of(b"jpeg"),
    ]));
    let served = std::sync::Arc::clone(&answers);
    let mut glimpses = Glimpses::start_with(move |calls| {
        calls.serve(|_| served.lock().unwrap().pop().unwrap_or(Given::Failed));
    });
    let take = |glimpses: &mut Glimpses| {
        let began = Instant::now();
        loop {
            if let Some(given) = glimpses.taken() {
                return given;
            }
            assert!(began.elapsed() < Duration::from_secs(2), "no answer");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    glimpses.ask();
    // A second ask while the first is out, or within the third of a second, asks nothing more.
    glimpses.ask();
    assert_eq!(take(&mut glimpses), picture_of(b"jpeg"));
    glimpses.ask();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(
        glimpses.taken(),
        None,
        "asked again within {AT_MOST_EVERY:?}"
    );
    std::thread::sleep(AT_MOST_EVERY);
    glimpses.ask();
    assert_eq!(take(&mut glimpses), Given::NoPicture);
}

/// A picture asked for before a forget is never taken, though it comes after it; the next is.
#[test]
fn a_picture_on_its_way_at_a_forget_is_let_go() {
    use crate::glimpse::{AT_MOST_EVERY, Given, Glimpses};
    let (give, given) = std::sync::mpsc::channel::<Given>();
    let mut glimpses = Glimpses::start_with(move |calls| {
        calls.serve(|_| given.recv().unwrap_or(Given::Failed));
    });
    let picture = |mark: u8| picture_of(&[mark]);
    let within = |glimpses: &mut Glimpses| {
        let began = Instant::now();
        while began.elapsed() < Duration::from_millis(300) {
            if let Some(given) = glimpses.taken() {
                return Some(given);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    };
    glimpses.ask();
    glimpses.forget();
    give.send(picture(1)).unwrap();
    assert_eq!(within(&mut glimpses), None, "asked for before the forget");
    std::thread::sleep(AT_MOST_EVERY);
    // With none on its way, a forget costs the next picture nothing.
    glimpses.forget();
    glimpses.ask();
    give.send(picture(2)).unwrap();
    assert_eq!(within(&mut glimpses), Some(picture(2)));
}

/// A person's stop, from the bus to what the model is asked: the step that began before it is let go, so
/// the dance it was about to ask for never comes, and the next one is told of the stop, at once. Another
/// program's ask on the same topic is no stop.
#[tokio::test]
async fn a_persons_stop_lets_the_step_go_and_the_next_one_knows_of_it() {
    use pai_msgs::{ActRequest, GateStop, StopBy};
    let root = tempfile::tempdir().unwrap();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    // On Linux a lamp takes a stop from `pai-gate` alone; a test names no sender.
    let mut stops = bus
        .subscribe_typed(ActRequest::TOPIC, "test", ActRequest::TYPE)
        .unwrap();
    let mut gate = bus
        .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "gate")
        .unwrap();
    let slow = Turn::says(&[RECORD]).every(Duration::from_millis(300));
    let model = Scripted::new(vec![slow, Turn::says(&[RECORD]), Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &awake(), called("hello"));
    let_pass(30).await;
    assert!(stream.stepping());
    let own = json!({"id": "run-1-0", "at_us": 5, "cause": "run-1", "from": "thought",
        "action": {"kind": "body", "what": "nod"}});
    gate.publish_json(pai_bus::monotonic_us(), &own).unwrap();
    let mut fresh = Fresh::default();
    assert!(crate::stops::take(&mut stops, &mut stream, &mut fresh).is_none());
    assert!(stream.stepping() && fresh.own.is_empty());
    let stop = GateStop {
        id: "touch-5".into(),
        by: StopBy::Touch,
        at_us: 5,
        said_us: Some(4),
    };
    gate.publish_json(pai_bus::monotonic_us(), &stop.asks())
        .unwrap();
    let let_go = crate::stops::take(&mut stops, &mut stream, &mut fresh);
    assert!(matches!(let_go, Some(Out::Cut(_))), "{let_go:?}");
    assert!(!stream.stepping());
    // What it chose before the person asked is over.
    assert_eq!(fresh.over.map(|over| over.at_us), Some(4));
    stream.poll(1_100_000, &awake(), fresh);
    let_pass(30).await;
    let asked = model.asked();
    let told = "a person stopped you by hand";
    assert!(!asked[0].words.contains(told), "{}", asked[0].words);
    // What the step let go was told is told to the next one too.
    let next = &asked[1].words;
    assert!(next.contains(told) && next.contains("hello"), "{next}");
}

/// The camera's permission taken back with a picture in the history, one in the step under way
/// and one waiting: that step is let go at once, and nothing sent after it carries a picture
/// (blue's privacy read on #12668).
#[tokio::test]
async fn the_camera_closing_lets_every_picture_go_and_the_step_holding_one() {
    let slow = Turn::says(&[RECORD]).every(Duration::from_millis(300));
    let turns = vec![
        Turn::says(&[RECORD]),
        slow,
        Turn::says(&[RECORD]),
        Turn::says(&[RECORD]),
    ];
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let frame = |at_us: u64, jpeg: &[u8]| Fresh {
        frames: vec![Frame {
            at_us,
            jpeg: jpeg.to_vec(),
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..Fresh::default()
    };
    // Step 1 shows "foo", and is kept with it.
    stream.poll(1_000_000, &awake(), frame(1_000_000, b"foo"));
    let_pass(30).await;
    // Step 2, 3 s on, shows "bar" and is slow: in flight. "baz" waits.
    stream.poll(4_000_000, &awake(), frame(4_000_000, b"bar"));
    // Let step 2's call start, so it is truly in flight.
    let_pass(30).await;
    stream.poll(4_000_100, &awake(), heard("hello"));
    stream.poll(4_000_200, &awake(), frame(4_000_200, b"baz"));
    assert!(stream.stepping());
    assert!(stream.sees());
    let let_go = stream.eyes_closed();
    assert!(matches!(let_go, Some(Out::Cut(_))), "{let_go:?}");
    assert!(!stream.sees());
    // The next steps carry no picture, and the line heard waits for them.
    until_said(&mut stream, 4_000_300, &awake()).await;
    until_said(&mut stream, 4_000_301, &awake()).await;
    let asked = model.asked();
    // Step 2, let go, had gone with its picture; nothing after it has one.
    let cut = serde_json::to_string(&asked[1].messages).unwrap();
    assert!(cut.contains("image_url"), "{cut}");
    for (at, ask) in asked.iter().enumerate().skip(2) {
        let sent = serde_json::to_string(&ask.messages).unwrap();
        assert!(!sent.contains("image_url"), "ask {at}: {sent}");
    }
    assert!(asked[2].words.contains("hello"), "{}", asked[2].words);
}

/// A step with a picture that fails on the way keeps its moment for the next; after `no_picture`
/// that retry holds no picture (blue's privacy read on #12668).
#[tokio::test]
async fn a_failed_step_retried_after_no_picture_holds_none() {
    let turns = vec![
        Turn::says(&["x"]).ending(End::Failed),
        Turn::says(&[RECORD]),
    ];
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let seen = Fresh {
        frames: vec![Frame {
            at_us: 1_000_000,
            jpeg: b"foo".to_vec(),
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..called("look")
    };
    stream.poll(1_000_000, &awake(), seen);
    let out = until_said(&mut stream, 1_000_001, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Failed(1, _)]), "{out:?}");
    stream.no_picture();
    // The retry waits out its backoff, then goes with the moment's words and no picture.
    until_said(&mut stream, 60_000_000, &awake()).await;
    let asked = model.asked();
    let retry = serde_json::to_string(&asked[1].messages).unwrap();
    assert!(!retry.contains("image_url"), "{retry}");
    assert!(asked[1].words.contains("look"), "{}", asked[1].words);
}

/// A failure with a picture in its ask is told by its status, type and code alone.
#[test]
fn a_failure_is_told_without_the_services_words() {
    use crate::stream::without_words;
    assert_eq!(
        without_words("status 429: type=rate_limit code=usage_limit message=Usage limit reached"),
        "status 429: type=rate_limit code=usage_limit"
    );
    assert_eq!(
        without_words("status 400: message=the image shows a man"),
        "status 400"
    );
    assert_eq!(
        without_words("status 400: param=messages detail=x"),
        "status 400"
    );
    assert_eq!(without_words("no answer in time"), "no answer in time");
}

/// The camera's permission as the stream holds it: shut until the gate says open, an open good
/// for its life, a shut ending it at once, and a word that can't be read too.
#[test]
fn the_cameras_permission_holds_only_while_the_gate_says_open() {
    use crate::glimpse::Permit;
    use pai_msgs::GateSenses;
    let word = |payload: serde_json::Value| pai_bus::Message {
        header: pai_bus::Header {
            topic: GateSenses::TOPIC.into(),
            kind: pai_bus::Kind::Latest,
            enc: pai_bus::JSON.into(),
            type_name: Some(GateSenses::TYPE.into()),
            source: "gate".into(),
            boot: "0123456789abcdef".into(),
            seq: 1,
            at_us: 1,
            at_unix_ms: 1,
            expires_ms: None,
            clock: None,
        },
        payload: payload.to_string().into_bytes(),
        gap: 0,
        publisher_restarted: false,
        expired: false,
    };
    let clock = pai_bus::Now {
        unix_ms: 1,
        monotonic_us: 1_200_001,
        boot_id: Some("this-boot"),
    };
    let at = Instant::now();
    let mut permit = Permit::default();
    assert!(!permit.open(at));
    let open = word(json!({"open": true}));
    permit.said(&open, &clock, at);
    assert!(permit.open(at + GateSenses::LASTS / 2));
    assert!(!permit.open(at + GateSenses::LASTS));
    for shut in [
        json!({"open": false, "why": "slide"}),
        json!({"allowed": true}),
    ] {
        permit.said(&open, &clock, at);
        permit.said(&word(shut.clone()), &clock, at);
        assert!(!permit.open(at), "{shut}");
    }
    // Shut and open again between two looks of the loop, both words read in one: what was seen before still goes, once.
    use crate::glimpse::Look;
    let (seeing, lets_go) = (
        Look {
            open: true,
            lets_go: false,
        },
        Look {
            open: true,
            lets_go: true,
        },
    );
    permit.said(&open, &clock, at);
    permit.look(at, false);
    permit.said(&open, &clock, at);
    assert_eq!(permit.look(at, false), seeing);
    permit.said(&word(json!({"open": false, "why": "slide"})), &clock, at);
    permit.said(&open, &clock, at);
    assert_eq!(permit.look(at, false), lets_go);
    assert_eq!(permit.look(at, false), seeing);
    // A hand on a sleeping lamp opens its ears alone: open, and yet the eyes were shut (contract 0.470).
    permit.said(
        &word(json!({"open": true, "why": GateSenses::TOUCHED})),
        &clock,
        at,
    );
    permit.said(&open, &clock, at);
    assert_eq!(permit.look(at, false), lets_go);
    // A wish that it doesn't look, or a gate gone quiet, shuts it as well.
    for (now, eyes_shut) in [(at, true), (at + GateSenses::LASTS, false)] {
        let look = permit.look(now, eyes_shut);
        assert!(!look.open && look.lets_go, "{look:?}");
    }
    // One that waited 1.2 s to be read is good for the 0.3 s it has left, not for its life again.
    let mut late = word(json!({"open": true}));
    late.header.clock = Some("this-boot".into());
    permit.said(&late, &clock, at);
    assert!(permit.open(at + Duration::from_millis(200)));
    assert!(!permit.open(at + Duration::from_millis(400)));
}

/// A new picture is told beside what the stream last said it saw, and a moment with one never
/// says "nothing new": a thing held up to the camera is news to look at (the PM's 21:18 on
/// #12464, item 1).
#[tokio::test]
async fn a_new_picture_comes_with_what_it_saw_before_and_is_never_nothing_new() {
    let model = Scripted::new((0..12).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let settle = || let_pass(20);
    let picture = |at_us: u64| Fresh {
        frames: vec![Frame {
            at_us,
            jpeg: b"rose".to_vec(),
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..Fresh::default()
    };
    // The first step's record says what it saw.
    stream.poll(1_000_000, &awake(), picture(1_000_000));
    settle().await;
    // Nothing else came, and a new picture is due: it comes with what was seen before.
    // The step says when its newest picture was taken.
    let seen = |out: Vec<Out>| -> Vec<Option<u64>> {
        out.iter()
            .filter_map(|out| match out {
                Out::Step(step, _) => Some(step.seen_at_us),
                _ => None,
            })
            .collect()
    };
    let out = stream.poll(4_000_000, &awake(), picture(4_000_000));
    assert_eq!(seen(out), [Some(1_000_000)]);
    settle().await;
    let out = stream.poll(4_000_001, &awake(), Fresh::default());
    assert_eq!(seen(out), [Some(4_000_000)]);
    let asked = model.asked();
    let words = &asked[1].words;
    assert!(
        words.contains("Two pictures from your camera are attached: the one of 3 s ago, then the newest (0 s ago).\n"),
        "{words}"
    );
    assert!(
        words.contains("What you saw in the first: \"a man at the desk, typing\"\n"),
        "{words}"
    );
    assert!(words.contains("only the picture is new."), "{words}");
    assert!(!words.contains("Nothing new since"), "{words}");
    // The camera gives no more: a step shown none says so, with what it last saw and when.
    let mut blind = None;
    for at_us in (5..14).map(|s| s * 1_000_000) {
        settle().await;
        for out in stream.poll(at_us, &awake(), Fresh::default()) {
            if let Out::Step(step, _) = out {
                assert_eq!(step.check(), Ok(()));
                assert!(step.seen_at_us.is_none() || step.last_saw.is_none());
                blind = blind.or(Some(step).filter(|step| step.seen_at_us.is_none()));
            }
        }
    }
    assert_eq!(
        blind.expect("a step with no picture").last_saw,
        Some(pai_msgs::StepSaw {
            at_us: 4_000_000,
            what: "a man at the desk, typing".into(),
        })
    );
    // The talk has the same from the world (contract 0.162), until a fresh start or a forget.
    let noticed = stream.noticed();
    let saw = noticed.saw.expect("it saw something");
    assert_eq!(
        (saw.at_us, saw.what.as_str()),
        (4_000_000, "a man at the desk, typing")
    );
    let people = noticed.people.expect("it said how they looked");
    assert_eq!(
        (people.at_us, people.what.as_str()),
        (4_000_000, "one, the owner")
    );
    assert!(noticed.aware.is_some());
    // And why it asked for its acts, by the step they name as their cause.
    let why = noticed.chose.last().expect("it asked for acts");
    assert_eq!(why.notice.what, "let him work; a small glance, no words");
    assert!(noticed.chose.len() <= pai_msgs::WorldSelf::LAST_MOST);
    stream.afresh("opening".into());
    stream.forget_said();
    assert_eq!(stream.noticed(), crate::back::Noticed::default());
}

/// How somebody looked goes with them: the newest picture decides, also when the step says nothing of
/// anybody. A step that was shown none changes nothing.
#[tokio::test]
async fn how_people_looked_goes_as_a_picture_shows_nobody() {
    let empty = RECORD.replace("people: one, the owner\n", "people:\n");
    let model = Scripted::new(vec![
        Turn::says(&[RECORD]),
        Turn::says(&[&empty]),
        Turn::says(&[RECORD]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let settle = || let_pass(20);
    let picture = |at_us: u64| Fresh {
        frames: vec![Frame {
            at_us,
            jpeg: b"rose".to_vec(),
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..Fresh::default()
    };
    let looked = |stream: &Stream| {
        stream
            .noticed()
            .people
            .map(|people| (people.at_us, people.what))
    };
    stream.poll(1_000_000, &awake(), picture(1_000_000));
    settle().await;
    stream.poll(4_000_000, &awake(), picture(4_000_000));
    assert_eq!(looked(&stream), Some((1_000_000, "one, the owner".into())));
    settle().await;
    stream.poll(4_000_001, &awake(), Fresh::default());
    assert_eq!(looked(&stream), None);
    assert!(stream.noticed().saw.is_some());
}

/// Whoever shuts the camera isn't described to the next one who asks: how they looked goes with the
/// pictures, and a step without one brings nothing back.
#[tokio::test]
async fn how_people_looked_goes_as_the_camera_is_shut() {
    let model = Scripted::new((0..3).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model, "opening".into());
    let settle = || let_pass(20);
    let frame = Frame {
        at_us: 1_000_000,
        jpeg: b"rose".to_vec(),
        changed_pct: None,
        large: None,
        pose: None,
    };
    let picture = Fresh {
        frames: vec![frame],
        ..Fresh::default()
    };
    stream.poll(1_000_000, &awake(), picture);
    settle().await;
    stream.poll(1_000_001, &awake(), Fresh::default());
    assert!(stream.noticed().people.is_some());
    stream.eyes_closed();
    assert!(stream.noticed().people.is_none());
    settle().await;
    stream.poll(9_000_000, &awake(), heard("Hi, how are you two?"));
    settle().await;
    stream.poll(9_000_001, &awake(), Fresh::default());
    assert!(stream.noticed().people.is_none());
}

/// A long quiet with someone there is told: a minute or more with no words heard or said.
#[tokio::test]
async fn a_long_quiet_with_someone_there_is_told() {
    let model = Scripted::new((0..3).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let settle = || let_pass(20);
    stream.poll(1_000_000, &awake(), heard("hello"));
    settle().await;
    stream.poll(1_000_001, &awake(), Fresh::default());
    settle().await;
    // Twelve minutes on, nothing said since.
    stream.poll(721_000_000, &awake(), Fresh::default());
    settle().await;
    stream.poll(721_000_001, &awake(), Fresh::default());
    let asked = model.asked();
    assert!(!asked[0].words.contains("Nothing has been said"));
    assert!(
        asked[2]
            .words
            .contains("Nothing has been said for 12 min.\n"),
        "{}",
        asked[2].words
    );
    // Nobody there: no quiet to tell.
    let empty = View {
        people: 0,
        ..awake()
    };
    let model = Scripted::new((0..2).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &empty, Fresh::default());
    settle().await;
    stream.poll(721_000_000, &empty, Fresh::default());
    settle().await;
    assert!(!model.asked()[1].words.contains("Nothing has been said"));
}

/// A quiet is counted from when the last who spoke has stopped, and there is none while somebody speaks: a long line that isn't
/// read yet, one with a pause in it, or the lamp's own voice.
#[tokio::test]
async fn while_somebody_speaks_nothing_is_said_of_a_quiet() {
    const S: u64 = 1_000_000;
    let speaking = |world: serde_json::Value| View {
        now: pai_mind::now::Now::of(&world),
        world,
        ..awake()
    };
    let turn = |state: &str| speaking(json!({"turn": {"state": state, "since_us": 100 * S}}));
    let voice = speaking(
        json!({"self": {"doing": [{"who": "voice", "what": "speaking", "since_us": 100 * S}]}}),
    );
    for (how, during) in [
        ("speaks", turn("speaking")),
        ("has paused", turn("pausing")),
        ("goes on", turn("resumed")),
        ("its own voice", voice),
    ] {
        let model = Scripted::new((0..8).map(|_| Turn::says(&[RECORD])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut step = async |at_s: u64, view: &View| {
            for later in 0..4 {
                stream.poll(at_s * S + later, view, Fresh::default());
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            model.asked().pop().unwrap().words
        };
        step(1, &awake()).await;
        // Nobody has spoken for long, and then somebody does, for forty seconds.
        assert!(
            step(99, &awake())
                .await
                .contains("Nothing has been said for 1 min.\n")
        );
        for at_s in [100, 120, 140] {
            let told = step(at_s, &during).await;
            assert!(!told.contains("Nothing has been said"), "{how}: {told}");
        }
        // Half a minute after they stopped.
        let told = step(171, &turn("ended")).await;
        assert!(
            told.contains("Nothing has been said for 30 s.\n"),
            "{how}: {told}"
        );
    }
}

/// While the lamp's own words are the last said, the moment says so and for how long: told it, the
/// stream lets the others have their turn (core-loop-m2, #12464, 24 Dec). A line heard ends it; a
/// sound with no words doesn't.
#[tokio::test]
async fn the_lamp_is_told_it_spoke_last() {
    use crate::stream::Said;
    let said = |at_us: u64| Fresh {
        said: vec![Said {
            answers: None,
            at_us,
            text: "Is it nearly done?".into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: false,
        }],
        ..Fresh::default()
    };
    let model = Scripted::new((0..8).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    // Each moment is told as its step starts, the last one's answer in.
    let mut told = async |now_us: u64, fresh: Fresh| {
        stream.poll(now_us, &awake(), fresh);
        let_pass(20).await;
        let words = model.asked().last().unwrap().words.clone();
        let line = words.lines().find(|line| line.contains("spoke last"));
        line.map(str::to_owned)
    };
    assert_eq!(told(1_000_000, heard("a long day")).await, None);
    let last = told(10_000_000, said(4_000_000)).await;
    assert_eq!(
        last.as_deref(),
        Some("You spoke last, 6 s ago, and nobody has answered yet.")
    );
    let last = told(24_000_000, Fresh::default()).await;
    assert_eq!(
        last.as_deref(),
        Some("You spoke last, 20 s ago, and nobody has answered yet.")
    );
    // A sound with no words is nobody's answer, though it comes as a line.
    let sound = Fresh {
        worded: false,
        ..heard("")
    };
    let last = told(27_000_000, sound).await;
    assert_eq!(
        last.as_deref(),
        Some("You spoke last, 23 s ago, and nobody has answered yet.")
    );
    assert_eq!(told(30_000_000, heard("nearly")).await, None);
    assert_eq!(told(40_000_000, Fresh::default()).await, None);
}

/// What it says is told once it is over. Until then its last words are the ones it is saying, and nobody owes them an answer: in the
/// middle of a story the page said "You spoke last, 40 s ago, and nobody has answered yet" (#13080, 29 Dec).
#[tokio::test]
async fn while_it_speaks_it_didnt_speak_last_some_time_ago() {
    use crate::stream::Said;
    let model = Scripted::new((0..7).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let mut told = async |now_us: u64, speaks: bool, said: Option<u64>| {
        let doing = json!([{"who": "voice", "what": "speaking", "since_us": 20_000_000}]);
        let world = json!({"self": {"doing": if speaks { doing } else { json!([]) }}});
        let view = View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        };
        let said = said.map(|at_us| Said {
            answers: None,
            at_us,
            text: "Once there was a boat.".into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: false,
        });
        let fresh = Fresh {
            said: said.into_iter().collect(),
            ..Fresh::default()
        };
        stream.poll(now_us, &view, fresh);
        let_pass(20).await;
        let words = model.asked().last().unwrap().words.clone();
        let line = words
            .lines()
            .find(|line| line.contains("nobody has answered"));
        line.map(str::to_owned)
    };
    assert!(told(10_000_000, false, Some(4_000_000)).await.is_some());
    assert_eq!(told(40_000_000, true, None).await, None);
    let last = told(52_000_000, false, Some(50_000_000)).await;
    assert_eq!(
        last.as_deref(),
        Some("You spoke last, 2 s ago, and nobody has answered yet.")
    );
    // A skill's line is told as it begins, and goes on: it spoke last as it was silent again.
    assert_eq!(told(60_000_000, true, Some(60_000_000)).await, None);
    assert_eq!(told(67_000_000, true, None).await, None);
    let last = told(72_000_000, false, None).await;
    assert_eq!(
        last.as_deref(),
        Some("You spoke last, 5 s ago, and nobody has answered yet.")
    );
}

/// The ears made words of the lamp's own motor, and a second later it is said that nobody spoke: the quiet goes on from where it was,
/// and the lamp still spoke last. Until it is said, and where somebody did speak, it is a voice (#13080, 29 Dec).
#[tokio::test]
async fn a_noise_read_as_words_ends_no_quiet() {
    use crate::stream::{Heard, Said};
    use pai_msgs::SaidTo;
    for (to, quiet) in [
        (SaidTo::Nobody, true),
        (SaidTo::Own, true),
        (SaidTo::Person, false),
    ] {
        let model = Scripted::new((0..9).map(|_| Turn::says(&[RECORD])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut told = async |now_us: u64, line: Option<&str>, fresh: Fresh| {
            let turn = line.map(|line| json!({"line": line, "state": "speaking", "since_us": 1}));
            let mut world = json!({"signals": {"turn": turn}});
            if line.is_some() {
                world["turn"] = json!({"state": "speaking", "since_us": 1});
            }
            let view = View {
                now: pai_mind::now::Now::of(&world),
                world,
                people: 1,
                ..awake()
            };
            stream.poll(now_us, &view, fresh);
            let_pass(20).await;
            let words = model.asked().last().unwrap().words.clone();
            let find = |what: &str| {
                words
                    .lines()
                    .find(|line| line.contains(what))
                    .map(str::to_owned)
            };
            (
                find("Nothing has been said for"),
                find("nobody has answered yet"),
            )
        };
        let said = Said {
            answers: None,
            at_us: 1_000_000,
            text: "Is it nearly done?".into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: false,
        };
        let fresh = Fresh {
            said: vec![said],
            ..Fresh::default()
        };
        told(2_000_000, None, fresh).await;
        let before = told(41_000_000, None, Fresh::default()).await;
        assert_eq!(before.0.as_deref(), Some("Nothing has been said for 40 s."));
        assert_eq!(
            told(45_000_000, Some("l-1"), Fresh::default()).await.0,
            None
        );
        let line = Fresh {
            heard: vec![Heard {
                at_us: 46_000_000,
                line: "l-1".into(),
                text: "okay".into(),
                read: "okay".into(),
                to_lamp: None,
            }],
            worded: true,
            lines: vec!["okay".into()],
            line_ids: vec!["l-1".into()],
            ..Fresh::default()
        };
        assert_eq!(told(46_000_000, None, line).await.0, None);
        let judged = Fresh {
            said_to: vec![("l-1".into(), to)],
            called: vec![(
                "l-1".into(),
                serde_json::from_value(json!({"open": false})).unwrap(),
            )],
            ..Fresh::default()
        };
        told(47_000_000, None, judged).await;
        let after = told(61_000_000, None, Fresh::default()).await;
        let (long, last) = match quiet {
            true => (
                "Nothing has been said for 1 min.",
                "You spoke last, 1 min ago, and nobody has answered yet.",
            ),
            false => (
                "Nothing has been said for 15 s.",
                "You spoke 1 min ago, and nobody has answered yet: what you heard since wasn't said to you.",
            ),
        };
        assert_eq!(
            (after.0.as_deref(), after.1.as_deref()),
            (Some(long), Some(last)),
            "{to:?}"
        );
    }
}

/// Judged as nobody's, and by its better words it was for the lamp: whoever said it spoke, and the quiet began with them.
#[tokio::test]
async fn a_noise_that_was_for_the_lamp_after_all_is_a_voice() {
    use crate::stream::{Heard, Said};
    use pai_msgs::SaidTo;
    let model = Scripted::new((0..9).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let mut told = async |now_us: u64, line: Option<&str>, fresh: Fresh, corrected: bool| {
        let turn = line.map(|line| json!({"line": line, "state": "speaking", "since_us": 1}));
        let mut world = json!({"signals": {"turn": turn}});
        if line.is_some() {
            world["turn"] = json!({"state": "speaking", "since_us": 1});
        }
        if corrected {
            world["happened"] = json!({"entries": [{"n": 2, "kind": "judged", "ref": "l-1",
                "judged": {"open": true, "why": "for_me"}, "to_the_lamp": true}]});
        }
        let view = View {
            now: pai_mind::now::Now::of(&world),
            world,
            people: 1,
            ..awake()
        };
        stream.poll(now_us, &view, fresh);
        let_pass(20).await;
        let words = model.asked().last().unwrap().words.clone();
        let find = |what: &str| {
            words
                .lines()
                .find(|line| line.contains(what))
                .map(str::to_owned)
        };
        (
            find("Nothing has been said for"),
            find("nobody has answered yet"),
        )
    };
    let said = Said {
        answers: None,
        at_us: 1_000_000,
        text: "Is it nearly done?".into(),
        cut: false,
        heard: None,
        ask: None,
        own: true,
        due: false,
    };
    let fresh = Fresh {
        said: vec![said],
        ..Fresh::default()
    };
    told(2_000_000, None, fresh, false).await;
    let before = told(41_000_000, None, Fresh::default(), false).await;
    assert_eq!(before.0.as_deref(), Some("Nothing has been said for 40 s."));
    assert_eq!(
        told(45_000_000, Some("l-1"), Fresh::default(), false)
            .await
            .0,
        None
    );
    let line = Fresh {
        heard: vec![Heard {
            at_us: 46_000_000,
            line: "l-1".into(),
            text: "okay".into(),
            read: "okay".into(),
            to_lamp: None,
        }],
        worded: true,
        lines: vec!["okay".into()],
        line_ids: vec!["l-1".into()],
        ..Fresh::default()
    };
    assert_eq!(told(46_000_000, None, line, false).await.0, None);
    let judged = Fresh {
        said_to: vec![("l-1".into(), SaidTo::Nobody)],
        called: vec![(
            "l-1".into(),
            serde_json::from_value(json!({"open": false})).unwrap(),
        )],
        ..Fresh::default()
    };
    told(47_000_000, None, judged, false).await;
    let after = told(61_000_000, None, Fresh::default(), true).await;
    assert_eq!(after.0.as_deref(), Some("Nothing has been said for 15 s."));
}

/// It asked something, and the radio went on: words were heard, and nobody has answered. A line `pai-call` hasn't
/// judged may be the answer, and one said to the lamp is.
#[tokio::test]
async fn what_the_radio_says_is_nobodys_answer() {
    use crate::stream::Said;
    let line = |id: &str, at_us: u64| Fresh {
        heard: vec![crate::stream::Heard {
            at_us,
            line: id.into(),
            text: "and now the weather".into(),
            read: "and now the weather".into(),
            to_lamp: None,
        }],
        worded: true,
        lines: vec!["and now the weather".into()],
        line_ids: vec![id.into()],
        ..Fresh::default()
    };
    let judged = |id: &str, open: bool| Fresh {
        called: vec![(
            id.into(),
            serde_json::from_value(json!({"open": open})).unwrap(),
        )],
        ..Fresh::default()
    };
    let model = Scripted::new((0..6).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let mut told = async |now_us: u64, fresh: Fresh| {
        stream.poll(now_us, &awake(), fresh);
        let_pass(20).await;
        let words = model.asked().last().unwrap().words.clone();
        let line = words
            .lines()
            .find(|line| line.contains("nobody has answered"));
        line.map(str::to_owned)
    };
    let said = Fresh {
        said: vec![Said {
            answers: None,
            at_us: 1_000_000,
            text: "Is it nearly done?".into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: false,
        }],
        ..Fresh::default()
    };
    assert!(told(4_000_000, said).await.is_some());
    assert_eq!(told(10_000_000, line("l-1", 9_000_000)).await, None);
    assert_eq!(
        told(20_000_000, judged("l-1", false)).await.as_deref(),
        Some(
            "You spoke 19 s ago, and nobody has answered yet: what you heard since wasn't said to you."
        )
    );
    assert_eq!(told(30_000_000, line("l-2", 29_000_000)).await, None);
    assert_eq!(told(40_000_000, judged("l-2", true)).await, None);
}

/// "Shall I tell you more?" "Stop." is an answer, though it opens nothing, and so is a "wait": nobody owes it another.
#[tokio::test]
async fn a_stop_or_a_wait_is_an_answer() {
    use crate::stream::Said;
    for kind in ["stop", "pause"] {
        let model = Scripted::new((0..3).map(|_| Turn::says(&[RECORD])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut told = async |now_us: u64, fresh: Fresh| {
            stream.poll(now_us, &awake(), fresh);
            let_pass(20).await;
            let asked = model.asked();
            asked.last().unwrap().words.contains("nobody has answered")
        };
        let said = Fresh {
            said: vec![Said {
                answers: None,
                at_us: 1_000_000,
                text: "Shall I tell you more?".into(),
                cut: false,
                heard: None,
                ask: None,
                own: true,
                due: false,
            }],
            ..Fresh::default()
        };
        assert!(told(4_000_000, said).await);
        let mut quiet = Fresh {
            heard: vec![crate::stream::Heard {
                at_us: 9_000_000,
                line: "l-1".into(),
                text: "Not now.".into(),
                read: "Not now.".into(),
                to_lamp: None,
            }],
            worded: true,
            lines: vec!["Not now.".into()],
            line_ids: vec!["l-1".into()],
            ..Fresh::default()
        };
        let verdict = json!({"line": "l-1", "called": {"open": false}, "waited_ms": 500, "at_us": 9_500_000,
            "settled": true, "kind": kind});
        quiet.judged(serde_json::from_value(verdict).unwrap());
        assert!(!told(20_000_000, quiet).await, "{kind}");
    }
}

/// A forget drops what the stream said it saw: the first picture after it comes with no "What
/// you saw before" (Reviewer 1's HOLD on #12745).
#[tokio::test]
async fn a_forget_drops_what_it_saw_before() {
    let model = Scripted::new((0..3).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let settle = || let_pass(20);
    let picture = |at_us: u64| Fresh {
        frames: vec![Frame {
            at_us,
            jpeg: b"rose".to_vec(),
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..Fresh::default()
    };
    stream.poll(1_000_000, &awake(), picture(1_000_000));
    settle().await;
    stream.poll(1_000_001, &awake(), Fresh::default());
    settle().await;
    // A forget: the step under way, if any, goes with it.
    let _cut = stream.afresh("opening".into());
    stream.poll(5_000_000, &awake(), picture(5_000_000));
    settle().await;
    stream.poll(5_000_001, &awake(), Fresh::default());
    let asked = model.asked();
    let words = &asked.last().unwrap().words;
    assert!(
        words.contains("Your camera's newest picture is attached"),
        "{words}"
    );
    assert!(!words.contains("What you saw before"), "{words}");
}

/// A span in words, as the moment says how long something has been so.
#[test]
fn spans_are_said_in_seconds_minutes_and_hours() {
    use crate::stream::for_how_long;
    let s = |secs: u64| for_how_long(secs * 1_000_000);
    assert_eq!(s(0), "0 s");
    assert_eq!(s(59), "59 s");
    assert_eq!(s(60), "1 min");
    assert_eq!(s(40 * 60 + 30), "40 min");
    assert_eq!(s(2 * 3_600), "2 h");
    assert_eq!(s(2 * 3_600 + 5 * 60), "2 h 5 min");
}

/// How long things have been so, from `world/state`, in words; the picture keeps no raw time
/// (the PM's 17:34 plan on #12464, B1 and C1: no "you're back" to someone there all along, no
/// asking again for what it already does).
#[test]
fn the_moment_says_how_long_someone_has_been_here_and_what_it_is_doing() {
    use crate::stream::{Now, view};
    let now = 3_000_000_000u64;
    let world = json!({
        "people_in_view": 1,
        "here": {"someone": true, "since_us": now - 40 * 60 * 1_000_000},
        "turn": {"state": "speaking", "since_us": now - 2_000_000},
        "self": {"doing": [
            {"who": "body", "what": "move.look_at_face", "since_us": now - 4_000_000},
            {"who": "light", "what": "light.warm", "since_us": now - 120_000_000},
        ]},
    });
    let told = Now::of(&world).words(now);
    assert_eq!(
        told,
        "Someone has been here with you for 40 min.\n\
         Someone is speaking, for 2 s.\n\
         What you are doing now: move.look_at_face (body, for 4 s); light.warm (light, for 2 min).\n"
    );
    // With nobody seen here it is never told that nobody is: someone out of its sight may be
    // calling it (Reviewers 1 and 4, 24 Dec). The talker's words, what it saw and heard last.
    let away = json!({"here": {"someone": false, "since_us": now - 12 * 60 * 1_000_000},
        "seen": {"face_ms_ago": 12 * 60 * 1_000}, "heard": {"spoke_ms_ago": 2_000}});
    assert_eq!(
        Now::of(&away).words(now),
        "You see no face now. The last one you saw was 12 min ago. Someone last spoke here 2 s \
         ago.\n"
    );
    assert_eq!(Now::of(&json!({"people_in_view": 0})).words(now), "");
    // Someone here who looks down, or whom the head turned from, is still here: their face is not
    // told as gone, or its coming back reads as theirs.
    let looks_down = json!({"people_in_view": 0, "seen": {"face_ms_ago": 3_000},
        "here": {"someone": true, "since_us": now - 12 * 60 * 1_000_000}});
    assert_eq!(
        Now::of(&looks_down).words(now),
        "Someone has been here with you for 12 min.\n"
    );
    // With nobody at the desk by the eyes, a voice that has someone here leaves the face gone (a
    // lamp's hour of 24 Dec: "my eyes are on him", to an empty chair).
    let mut voice_alone = looks_down.clone();
    voice_alone["signals"] = json!({"desk": {"state": "away", "since_us": 1}});
    voice_alone["seen"] = json!({"face_ms_ago": 5 * 60 * 1_000});
    assert_eq!(
        Now::of(&voice_alone).words(now),
        "Someone has been here with you for 12 min.\n\
         You see no face now. The last one you saw was 5 min ago.\n"
    );
    // A line's state is never told by its name, in the words or the picture: "resumed" read as
    // something they had said (a lamp, 25 Dec).
    for (state, words) in [
        (
            "pausing",
            "Someone has paused in the middle of speaking, for 2 s.\n",
        ),
        (
            "resumed",
            "Someone is speaking again after a pause, for 2 s.\n",
        ),
        ("ended", ""),
    ] {
        let world = json!({"turn": {"state": state, "since_us": now - 2_000_000}});
        assert_eq!(Now::of(&world).words(now), words);
        let picture = view(Some(&world), Some(true)).picture;
        assert!(!picture.contains(state), "{picture}");
    }
    // The picture keeps whether someone is here, never since when.
    let seen = view(Some(&world), Some(true));
    let picture: serde_json::Value = serde_json::from_str(&seen.picture).unwrap();
    assert_eq!(picture["here"], json!({"someone": true}));
    assert!(picture.get("turn").is_none(), "{picture}");
    assert!(picture.get("doing").is_none(), "{picture}");
    assert!(!seen.picture.contains("since_us"), "{}", seen.picture);
}

/// Each moment carries those words under its picture.
#[tokio::test]
async fn each_moment_carries_how_long_in_words() {
    use crate::stream::Now;
    let model = Scripted::new(vec![Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let here = View {
        now: Now {
            here: Some(1_000_000),
            ..Now::default()
        },
        ..awake()
    };
    stream.poll(61_000_000, &here, Fresh::default());
    until_said(&mut stream, 61_000_001, &here).await;
    let words = &model.asked()[0].words;
    assert!(
        words.contains(
            "The picture: {\"people_in_view\":1}\nSomeone has been here with you for 1 min.\n"
        ),
        "{words}"
    );
}

/// Each moment says whose time it is, and beside its own how often it has moved in it: people who are busy with each other are here and
/// not with it. A face turned to it or a talk ends that time, and the next begins anew (28 Dec).
#[tokio::test]
async fn a_moment_says_whose_time_it_is_and_how_often_it_has_moved() {
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 48]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let busy = View {
        world: json!({"people": [{"track": "f1", "facing": false, "turned": "away"}]}),
        ..awake()
    };
    // Somebody is there and out of the picture.
    let beside = View {
        world: json!({"people": []}),
        ..awake()
    };
    let alone = View {
        nobody_here: true,
        ..awake()
    };
    let faced = View {
        faced: true,
        ..awake()
    };
    let talk = View {
        conversation_open: true,
        ..awake()
    };
    // Who asked for something may have gone out: they are owed it still.
    let owed = View {
        owes: vec![crate::stream::Owed {
            words: "how long the bus takes".into(),
            since_us: 1,
            from: crate::stream::OwedFrom::Web,
            what: Vec::new(),
            care: false,
        }],
        ..alone.clone()
    };
    let moved = |at_us: u64| Fresh {
        moved: vec![at_us],
        ..Fresh::default()
    };
    // Somebody is there, and no eye sees which way they are turned.
    let dark = View {
        world: json!({"people": [{"track": "f1", "facing": false}]}),
        ..awake()
    };
    let shut = View {
        closed: true,
        ..awake()
    };
    let away = View {
        world: json!({"people": [{"track": "f1", "facing": false, "turned": "away"}]}),
        ..awake()
    };
    let unseen = "You have the time to yourself: nobody here is talking with you, and you can't see whether anybody is turned to you";
    const S: u64 = 1_000_000;
    let among = "You have the time to yourself: the people here are busy without you, none of them turned to you or talking with you";
    let with = "Somebody is turned to you or talking with you now.";
    let own = |who: &str, long: &str, moved: &str| {
        Some(format!("{who}, for {long} now. In that time {moved}."))
    };
    let alone_told = "You have the time to yourself: you are on your own";
    for (at_s, view, fresh, told) in [
        // So already as it started: nobody knows for how long.
        (
            10,
            &busy,
            Fresh::default(),
            own(among, "at least 0 s", "you haven't moved"),
        ),
        (
            30,
            &busy,
            moved(25 * S),
            own(among, "at least 20 s", "you have moved once, last 5 s ago"),
        ),
        (
            70,
            &busy,
            moved(68 * S),
            own(
                among,
                "at least 1 min",
                "you have moved 2 times, last 2 s ago",
            ),
        ),
        (80, &faced, moved(79 * S), Some(with.into())),
        (
            85,
            &busy,
            Fresh::default(),
            own(among, "0 s", "you haven't moved"),
        ),
        (90, &talk, Fresh::default(), Some(with.into())),
        (
            100,
            &alone,
            Fresh::default(),
            own(alone_told, "0 s", "you haven't moved"),
        ),
        // They come back in without a word to it: it is one time.
        (
            130,
            &busy,
            moved(120 * S),
            own(among, "30 s", "you have moved once, last 10 s ago"),
        ),
        (
            132,
            &dark,
            Fresh::default(),
            own(unseen, "32 s", "you have moved once, last 12 s ago"),
        ),
        (
            134,
            &shut,
            Fresh::default(),
            own(unseen, "34 s", "you have moved once, last 14 s ago"),
        ),
        (
            136,
            &away,
            Fresh::default(),
            own(among, "36 s", "you have moved once, last 16 s ago"),
        ),
        (
            138,
            &beside,
            Fresh::default(),
            own(unseen, "38 s", "you have moved once, last 18 s ago"),
        ),
        (140, &owed, Fresh::default(), None),
    ] {
        stream.poll(at_s * S, view, fresh);
        // The step under way began before; the next has this moment.
        until_said(&mut stream, at_s * S, view).await;
        until_said(&mut stream, at_s * S, view).await;
        let words = model.asked().last().unwrap().words.clone();
        match told {
            Some(told) => assert!(words.contains(&format!("{told}\n")), "{at_s}: {words}"),
            None => assert!(
                !words.contains(with) && !words.contains("time to yourself"),
                "{at_s}: {words}"
            ),
        }
    }
}

/// The arm's moves as `pai-world` has them from the body's joints (`pai_world`'s `now_said.rs`): it moves while one of them stands elsewhere than within the last second.
#[derive(Default)]
struct Arm {
    second: std::collections::VecDeque<(u64, Vec<f64>)>,
    arm: Option<pai_msgs::Moving>,
    moves: crate::turning::ArmMoves,
}

impl Arm {
    fn told(&mut self, at_us: u64, joints: &[f64], fresh: &mut Fresh) {
        use pai_msgs::head_settle::ASKED_RADIANS;
        (self.second).retain(|(was_us, _)| at_us.saturating_sub(*was_us) <= 1_000_000);
        let moves = self.second.iter().any(|(_, was)| {
            let mut each = was.iter().zip(joints);
            each.any(|(was, is)| (is - was).abs() >= ASKED_RADIANS)
        });
        self.second.push_back((at_us, joints.to_vec()));
        if self.arm.is_none_or(|arm| arm.moves != moves) {
            self.arm = Some(pai_msgs::Moving {
                moves,
                since_us: at_us,
            });
        }
        for (at_us, moved) in self.moves.told("a", at_us, self.arm) {
            fresh.body_says(at_us, moved);
        }
    }
}

/// That it moved is what its joints say, whoever made it: a nod of the head and a lamp that gets up as well as a turn of the base, once each, and to
/// its end. A breath is none, nor where it stands after a silence of the body's. By its acts and its base alone 83 of 743 pages said "you haven't
/// moved" of a lamp that had (the test lamp, 30 Dec, #13196).
#[tokio::test]
async fn what_its_joints_did_is_a_move_whoever_made_it() {
    const S: u64 = 1_000_000;
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 40]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let still = View {
        nobody_here: true,
        ..awake()
    };
    let mut arm = Arm::default();
    let mut at = [0.0; 5];
    // From when to when, which joint, and how far it turns in that time; and what the moment says at the end of it.
    for (from_s, to_s, joint, by, told) in [
        (1, 10, 0, 0.0, "you haven't moved."),
        // It breathes, down in two seconds by less than anybody calls a move.
        (10, 12, 1, 0.05, "you haven't moved."),
        (12, 14, 1, -0.05, "you haven't moved."),
        (20, 21, 4, 0.4, "you have moved once, last 0 s ago."),
        (21, 26, 4, 0.0, "you have moved once, last 4 s ago."),
        // It gets up, slowly and for long: one move, and until its end.
        (30, 38, 1, 1.6, "you have moved 2 times, last 0 s ago."),
        (38, 50, 1, 0.0, "you have moved 2 times, last 11 s ago."),
        (60, 61, 0, 0.7, "you have moved 3 times, last 0 s ago."),
    ] {
        let mut fresh = Fresh::default();
        let steps = (to_s - from_s) * 10;
        for step in 1..=steps {
            at[joint] += by / steps as f64;
            let at_us = from_s * S + step * S / 10;
            arm.told(at_us, &at, &mut fresh);
        }
        stream.poll(to_s * S, &still, fresh);
        until_said(&mut stream, to_s * S, &still).await;
        until_said(&mut stream, to_s * S, &still).await;
        let words = model.asked().last().unwrap().words.clone();
        let line = words.lines().find(|line| line.contains("time to yourself"));
        assert!(
            line.is_some_and(|line| line.ends_with(told)),
            "{to_s}: {line:?}"
        );
    }
    // A move that was under way as its own time began counts in it.
    let faced = View {
        faced: true,
        ..awake()
    };
    stream.poll(62 * S, &faced, Fresh::default());
    let going = Fresh {
        moves_us: Some(63 * S),
        ..Fresh::default()
    };
    stream.poll(64 * S, &still, going);
    until_said(&mut stream, 64 * S, &still).await;
    until_said(&mut stream, 64 * S, &still).await;
    let words = model.asked().last().unwrap().words.clone();
    assert!(
        words.contains("In that time you have moved once, last 1 s ago."),
        "{words}"
    );
}

/// A gesture that holds still in its middle is one move, as it was recorded, and the same one played again is a second. Without an act each is one.
#[tokio::test]
async fn a_gesture_that_holds_still_in_its_middle_is_one_move() {
    const S: u64 = 1_000_000;
    let fear: Vec<(u64, Vec<f64>)> = include_str!("../../body/recordings/fear.csv")
        .lines()
        .skip(1)
        .map(|line| {
            let row: Vec<f64> = line.split(',').map(|cell| cell.parse().unwrap()).collect();
            let joints = row[1..].iter().map(|degrees| degrees.to_radians());
            ((row[0] * 1e6) as u64, joints.collect())
        })
        .collect();
    let long_us = fear.last().unwrap().0;
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 10]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let mut arm = Arm::default();
    let still = View {
        nobody_here: true,
        ..awake()
    };
    stream.poll(S, &still, Fresh::default());
    let mut begun = 0;
    for (from_us, an_act, told) in [
        (10 * S, true, Some(1)),
        (100 * S, true, Some(2)),
        (200 * S, false, None),
    ] {
        let mut view = still.clone();
        if an_act {
            view.now.doing = vec![("body".into(), "act.fear".into(), from_us, true)];
        }
        let before = begun;
        for (at_us, position) in &fear {
            let mut fresh = Fresh::default();
            arm.told(from_us + at_us, position, &mut fresh);
            begun += fresh.moved.len();
            stream.poll(from_us + at_us, &view, fresh);
        }
        assert!(begun - before > 1, "it holds still in its middle");
        let now_us = from_us + long_us + S;
        until_said(&mut stream, now_us, &still).await;
        until_said(&mut stream, now_us, &still).await;
        let words = model.asked().last().unwrap().words.clone();
        let times = match told.unwrap_or(2 + begun - before) {
            1 => "once".to_owned(),
            n => format!("{n} times"),
        };
        assert!(
            words.contains(&format!("you have moved {times}, last")),
            "{times}: {words}"
        );
    }
}

/// What the world says of its arm, look by look: a move begins when the world says, standing since another time is none, and what it had moved before
/// a world begun anew, or as nobody knew, is no move that begins.
#[test]
fn a_move_of_its_arm_is_told_once_by_the_worlds_word() {
    use crate::turning::ArmMoves;
    use crate::turning::Moved::{Begins, GoesOn, Stands};
    let arm = |moves, since_us| Some(pai_msgs::Moving { moves, since_us });
    let mut moves = ArmMoves::default();
    for (boot, made_us, said, told) in [
        ("a", 100, arm(false, 90), vec![(100, Stands)]),
        ("a", 200, arm(true, 150), vec![(150, Begins), (200, GoesOn)]),
        ("a", 300, arm(true, 150), vec![(300, GoesOn)]),
        ("a", 400, arm(false, 350), vec![(350, GoesOn)]),
        ("a", 500, arm(false, 350), vec![(500, Stands)]),
        ("a", 600, arm(false, 580), vec![(600, Stands)]),
        ("a", 700, None, vec![]),
        ("a", 800, arm(false, 790), vec![(800, Stands)]),
        ("b", 900, arm(false, 890), vec![(900, Stands)]),
        ("c", 950, arm(true, 940), vec![(950, GoesOn)]),
        ("c", 990, arm(true, 980), vec![(980, Begins), (990, GoesOn)]),
    ] {
        assert_eq!(moves.told(boot, made_us, said), told, "{made_us}");
    }
}

/// The body's posture in words, so the lamp knows it is sitting low (the PM's 18:08 on #12464,
/// item 2): its stand, how far up, since when once `pai-body` says it (#12703), the share a person
/// asked for, and a hand pushing it.
#[test]
fn the_moment_says_the_bodys_posture_and_a_hand_on_it() {
    use crate::stream::Now;
    let now = 20_000_000_000u64;
    let held = json!({"self": {"posture": {
        "stand": "standing", "share": 30,
        "since_us": now - (3 * 3_600 + 5 * 60) * 1_000_000,
        "asked": {"share": 30, "at_unix_ms": 1},
    }}});
    assert_eq!(
        Now::of(&held).words(now),
        "Your body: standing, 30% up, for 3 h 5 min (a person asked you to stand at 30%).\n"
    );
    // As `world/state` says it before #12703: no since, nothing asked.
    let today = json!({"self": {"posture": {"stand": "folded", "share": 0}}});
    assert_eq!(Now::of(&today).words(now), "Your body: folded, 0% up.\n");
    // At its full height the reading wavers; on its way it is told as it is.
    for (stand, share, up) in [
        ("standing", 97, 100),
        ("standing", 94, 94),
        ("rising", 97, 97),
    ] {
        let world = json!({"self": {"posture": {"stand": stand, "share": share}}});
        let told = format!("Your body: {stand}, {up}% up.\n");
        assert_eq!(Now::of(&world).words(now), told);
    }
    // Where a hand left it, whoever had it stand before.
    let left = json!({"self": {"posture": {"stand": "standing", "share": 40, "by_hand": true}}});
    assert_eq!(
        Now::of(&left).words(now),
        "Your body: standing, 40% up, because a hand left you there.\n"
    );
    let pushed = json!({"self": {
        "posture": {"stand": "folding", "share": 60},
        "hand": {"pushed": true, "since_us": now - 4_000_000},
    }});
    assert_eq!(
        Now::of(&pushed).words(now),
        "Your body: folding, 60% up.\nA hand is pushing your body, for 4 s.\n"
    );
    // How long it has sat the same way (contract 0.148), as `pai-world` passes it on.
    let signals = pai_msgs::WorldSignals {
        sits_since_us: Some(now - 12 * 60 * 1_000_000),
        ..Default::default()
    };
    let mut sits = today.clone();
    sits["signals"] = serde_json::to_value(signals).unwrap();
    assert_eq!(
        Now::of(&sits).words(now),
        "Your body: folded, 0% up.\nYou have sat the same way for 12 min.\n"
    );
    let let_go = json!({"self": {"hand": {"pushed": false, "since_us": 5}}});
    assert_eq!(
        Now::of(&let_go).words(now),
        "Nothing is pushing against your body.\n"
    );
}

/// Only the deed has a place in Thought's history. The bread is a separate countdown.
#[test]
fn the_voice_has_the_unnamed_timer_while_bread_is_still_running() {
    let words = json!({"kind":"timer","text":"Timer"});
    let mut world = json!({
        "signals":{"due":{"id":1,"delivery":1,"due_unix_ms":10_000,"words":words}},
        "self":{"timers":{"items":[{"id":2,"kind":"timer","text":"bread",
            "set_unix_ms":0,"due_unix_ms":27_000,"due_local":"2026-12-27T08:00"}],"more":0}}
    });
    for (at, left) in [(10_000, 17), (14_000, 13)] {
        let moment = crate::stream::timers_told(&world, true, at);
        assert!(
            moment.contains(&format!(
                "Your voice keeps the time for \"bread\" and says it by itself, in {left} s."
            )),
            "{moment}"
        );
        let mut ahead_only = world.clone();
        ahead_only["signals"] = json!({});
        assert_eq!(moment, crate::stream::timers_told(&ahead_only, true, at));
        assert_eq!(moment.matches("bread").count(), 1);
        assert!(!moment.contains("already announced"));
    }
    world["signals"] = json!({"told":[{"id":1,"delivery":1,"said_unix_ms":15_000,"words":words}]});
    let heard = crate::stream::timers_told(&world, true, 16_000);
    assert!(
        heard.contains("1 s ago, you already announced the timer without a name"),
        "{heard}"
    );
    assert!(!heard.contains("queued"));
    assert!(heard.contains("in 11 s."), "{heard}");
}

/// What its voice still owes somebody is told, with their words, until it has told them, also once the
/// answer that said "let me look" is over (contract 0.315); and each timer, with who says it and when.
#[tokio::test]
async fn the_moment_says_what_its_voice_looks_up_and_what_it_says_at_its_time() {
    const S: u64 = 1_000_000;
    let world = |signals: serde_json::Value, care: bool| {
        json!({"people_in_view": 1, "signals": signals, "happened": {"n": 1, "entries": [
            {"n": 1, "kind": "heard", "ref": "l-1",
                "heard": {"words": "will it rain in London tomorrow?", "care": care}}]},
            "self": {"timers": {"items": [{"id": 1, "kind": "reminder", "text": "stretch",
                "person": "p-0123456789abcdef", "set_unix_ms": 0, "due_unix_ms": 60_000,
                "due_local": "2026-12-26T07:29"}], "more": 0}}})
    };
    let told = async |world: serde_json::Value, private: bool| {
        let model = Scripted::new((0..2).map(|_| Turn::says(&[RECORD])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut view = crate::stream::view(Some(&world), Some(true));
        view.timers = crate::stream::timers_told(&world, private, 18_000);
        stream.poll(10 * S, &view, Fresh::default());
        let_pass(20).await;
        let out = stream.poll(10 * S + 1, &view, Fresh::default());
        let step = out.into_iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step),
            _ => None,
        });
        let withheld = step.expect("a step").withheld;
        (model.asked()[0].words.clone(), withheld)
    };
    let looks = |line: &str| json!({"looking": [{"line": line, "since_us": 7 * S}]});
    let (words, withheld) = told(world(looks("l-1"), false), true).await;
    let answering = "Your voice is answering \"will it rain in London tomorrow?\": it has";
    let web = "been looking it up for 3 s, and tells them itself what it finds.\n";
    let stretch = "Your voice keeps the time for \"stretch\" and says it by itself, in 42 s.\n";
    // Only that is the voice's: whatever else happens is still the thinking's to say.
    let rest = "Anything else you see or think of is yours to say, now as ever.\n";
    assert!(
        words.contains(&format!("{answering} {web}{stretch}{rest}")),
        "{words}"
    );
    // Two questions in one line are two look-ups: it is told what each is for (contract 0.417).
    let both = json!({"looking": [{"line": "l-1", "since_us": 7 * S,
        "what": ["rain London 27 December", "gold price"]}]});
    let (both, _) = told(world(both, false), true).await;
    let looks_up = "looking \"rain London 27 December\" and \"gold price\" up for 3 s, and tells";
    assert!(both.contains(looks_up), "{both}");

    assert_eq!(withheld, None);
    let (words, withheld) = told(world(looks("l-1"), true), false).await;
    assert!(words.contains(&format!("{answering} {web}")), "{words}");
    assert_eq!(withheld, Some(pai_msgs::memory_record::Withheld::Care));
    // A game is on, and it is their turn (contract 0.388).
    let game = json!({"waits_for": {"what": "their next guess", "since_us": 7 * S}});
    let (game, _) = told(world(game, false), true).await;
    let their_turn = "You are waiting for their next guess, for 3 s now.\n";
    assert!(game.contains(their_turn), "{game}");
    assert!(!words.contains("You are waiting for"), "{words}");
    // A pending delivery, named or not, adds no instruction to Thought.
    // The voice still knows which one to deliver.
    assert!(!words.contains("stretch"), "{words}");
    let (ahead, _) = told(world(json!({}), false), true).await;
    for pending in [
        json!({"id":1,"delivery":1,"due_unix_ms":60_000,"late":false}),
        json!({"id":1,"delivery":1,"kind":"reminder"}),
        json!({"id":1,"delivery":1,"words":{"kind":"timer","text":"eggs"}}),
    ] {
        let (due, _) = told(world(json!({"due":pending}), false), true).await;
        assert_eq!(due, ahead);
    }
    // Three distinct deliveries. Only the first left the queue and was announced.
    let deliveries = json!({
        "due":{"id":2,"delivery":1,"due_unix_ms":14_000,"words":{"kind":"timer","text":"eggs"}},
        "told":[{"id":3,"delivery":1,"said_unix_ms":3_000,
                 "words":{"kind":"reminder","text":"call Jo","person":"p-0123456789abcdef"}}]
    });
    let (words, _) = told(world(deliveries.clone(), false), true).await;
    assert!(
        words.contains(stretch) && !words.contains("eggs"),
        "{words}"
    );
    assert!(
        words.contains("15 s ago, you already announced the reminder \"call Jo\""),
        "{words}"
    );
    let mut snapshot = world(deliveries.clone(), false);
    for from_world in [false, true] {
        let forget = 6 * S;
        if from_world {
            snapshot["happened"]["forgot_us"] = json!(forget);
        }
        let words = crate::stream::timers_told_since(
            &snapshot,
            true,
            18_000,
            20 * S,
            if from_world { 0 } else { forget },
        );
        assert!(
            !words.contains("eggs") && !words.contains("call Jo"),
            "{words}"
        );
    }
    let (words, _) = told(world(deliveries, false), false).await;
    assert!(!words.contains("eggs") && !words.contains("call Jo") && !words.contains("stretch"));
    // The agent works on it for them, and then has something: the same is told, until they had it.
    let work = |more: serde_json::Value| {
        let mut one = json!({"id": 1, "status": "started", "line_us": 6 * S, "cause": "l-1"});
        let more = more.as_object().unwrap().clone();
        one.as_object_mut().unwrap().extend(more);
        let view = View {
            works: serde_json::from_value(
                json!({"store_id": "5".repeat(32), "since_us": 1, "tasks": [one]}),
            )
            .unwrap(),
            world: world(json!({}), false),
            ..awake()
        };
        let model = Scripted::new(vec![Turn::says(&[RECORD])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        stream.poll(10 * S, &view, Fresh::default());
        async move {
            let_pass(20).await;
            drop(stream);
            model.asked()[0].words.clone()
        }
    };
    let asked = "Your voice is answering \"will it rain in London tomorrow?\":";
    let words = work(json!({})).await;
    let at_it = "your agent is still at it (requested 4 s ago), and your voice tells them itself what comes of it.\n";
    assert!(words.contains(&format!("{asked} {at_it}{rest}")), "{words}");
    for (why, fact) in [
        (None, "a stop was requested and has not been confirmed"),
        (
            Some(pai_msgs::TaskWork::NOT_STOPPED),
            "the stop failed and the work is still running",
        ),
    ] {
        let agent = work(json!({"stop_requested":true,"why":why})).await;
        assert!(agent.contains(fact) && !agent.contains(at_it), "{agent}");
        let skill = work(json!({"skill":"dance","stop_requested":true,"why":why})).await;
        assert!(
            skill.contains(&format!("dance: {fact}")) && !skill.contains("under way: dance"),
            "{skill}"
        );
    }
    // It waits its turn: nobody is at it.
    let words = work(json!({"waits_for": "turn"})).await;
    let waits = "it was asked for 4 s ago and hasn't begun, as it waits its turn, and your voice tells them \
                 itself what comes of it.\n";
    assert!(words.contains(&format!("{asked} {waits}{rest}")), "{words}");
    // Not told yet, it is told how the work stands: what still goes on isn't ready.
    for (stands, told) in [
        (
            json!({"note": "Two of ten.", "untold": 3}),
            "your agent is still at it and has said how it goes, and your voice tells them",
        ),
        (
            json!({"status": "done", "note": "Yes.", "untold": 3}),
            "your agent is done with it, and your voice tells them",
        ),
        (
            json!({"status": "failed", "note": "No page.", "untold": 3}),
            "your agent couldn't do it, and your voice tells them",
        ),
        (
            json!({"note": "Which London?", "waits_for": "person", "untold": 3}),
            "your agent asks them something back, and your voice asks them that",
        ),
    ] {
        let words = work(stands).await;
        let told = format!(
            "{asked} {told} itself as soon as they are there, and says hello to them with it.\n"
        );
        assert!(words.contains(&told), "{told} {words}");
    }
    // It waits for them, not they for it.
    let asks = json!({"note": "Which London?", "waits_for": "person"});
    let words = work(asks).await;
    let waits = format!(
        "{asked} your agent asked them something back, your voice has asked them that, and their answer \
         is still to come.\n"
    );
    assert!(words.contains(&waits), "{words}");
    // The computer itself asks: no answer to the lamp would reach it.
    for (untold, tells) in [(None, "has told them"), (Some(3), "tells them that itself")] {
        let there =
            json!({"note": "I send it.", "waits_for": "person", "on": "Mac", "untold": untold});
        let words = work(there).await;
        let waits = format!(
            "{asked} your agent waits for them at their computer, where alone it can be answered, and your voice {tells}"
        );
        assert!(words.contains(&waits), "{words}");
        assert!(!words.contains("asks them something back"), "{words}");
    }
    // Told, or nobody can say what became of it: nothing of it is owed.
    for over in [
        json!({"status": "done", "note": "Yes."}),
        json!({"status": "unsure"}),
    ] {
        let words = work(over).await;
        assert!(!words.contains("Your voice is answering"), "{words}");
    }
    // Their words are forgotten, or nobody is owed anything.
    let (words, _) = told(world(looks("l-9"), false), true).await;
    assert!(
        words.contains("Your voice is answering somebody who asked: it"),
        "{words}"
    );
    let (words, _) = told(world(json!({}), false), true).await;
    assert!(!words.contains("Your voice is answering"), "{words}");
    assert!(!words.contains(rest), "{words}");
}

/// While its voice answers somebody the moment says so, with their words and the answer so far
/// (`signals.talk`, contract 0.162). Words the record may not have mark the step, also when they come
/// here before the line itself.
#[tokio::test]
async fn the_moment_says_whom_its_voice_is_answering_and_what_it_has_said() {
    let world = |talk: serde_json::Value, care: bool| {
        json!({"people_in_view": 1, "signals": {"talk": talk}, "happened": {"n": 2, "entries": [
            {"n": 1, "kind": "heard", "ref": "l-0", "heard": {"words": "hello"}},
            {"n": 2, "kind": "heard", "ref": "l-1",
                "heard": {"words": "why is the \"sky\" blue?", "care": care}}]}})
    };
    let told = async |world: serde_json::Value| {
        let model = Scripted::new((0..2).map(|_| Turn::says(&[RECORD])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        let view = crate::stream::view(Some(&world), Some(true));
        stream.poll(1_000_000, &view, Fresh::default());
        let_pass(20).await;
        let out = stream.poll(1_000_001, &view, Fresh::default());
        let step = out.into_iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step),
            _ => None,
        });
        let step = step.expect("a step");
        let noticed = stream.noticed().withheld.map(|told| told.why);
        assert_eq!(noticed, step.withheld);
        (model.asked()[0].words.clone(), step.withheld)
    };
    let said = json!({"line": "l-1", "since_us": 5, "said": "Blue light scatters "});
    let (words, withheld) = told(world(said.clone(), false)).await;
    let answering = "They are talking with you, and your voice is answering them: \"why is the \
                     'sky' blue?\".";
    assert!(
        words.contains(&format!(
            "{answering} It has said so far: \"Blue light scatters\"\n"
        )),
        "{words}"
    );
    assert_eq!(withheld, None);
    let (words, withheld) = told(world(json!({"line": "l-1", "since_us": 5}), true)).await;
    assert!(words.contains(&format!("{answering}\n")), "{words}");
    assert_eq!(withheld, Some(pai_msgs::memory_record::Withheld::Care));
    // A line that isn't told, as after a forget; and nobody answered.
    let (words, _) = told(world(json!({"line": "l-9", "since_us": 5}), false)).await;
    let alone = "They are talking with you, and your voice is answering them.\n";
    assert!(words.contains(alone), "{words}");
    let (words, _) = told(world(serde_json::Value::Null, false)).await;
    assert!(!words.contains("your voice is answering"), "{words}");
    assert!(!words.contains("in need"), "{words}");
    // Somebody is in need, also when nobody is answered: told, and none of the step's words are kept.
    let mut in_need = world(serde_json::Value::Null, false);
    in_need["signals"]["in_need_us"] = 1.into();
    let (words, withheld) = told(in_need).await;
    assert!(
        words.contains("Somebody is in need: ") && words.contains(" ago they said words that"),
        "{words}"
    );
    assert_eq!(withheld, Some(pai_msgs::memory_record::Withheld::Care));
}

/// What was asked and has no turn yet is told, with whose idea it was and for how long, so it isn't
/// asked again. A talk's words are not on `act/now`, and what is under way is told beside it.
#[test]
fn the_moment_says_what_still_waits_for_its_turn() {
    use crate::stream::Now;
    let now = 20_000_000_000u64;
    let act: pai_msgs::ActNow = serde_json::from_value(json!({
        "head": {
            "now": {"id": "r1-6-0", "from": "thought", "what": "look", "since_us": now},
            "waiting": [{"id": "r1-7-0", "from": "thought", "asked_by": "line-3",
                "what": "dance", "since_us": now - 4_000_000}],
        },
        "voice": {"now": null, "waiting": [
            {"id": "r1-8-0", "from": "thought", "since_us": now - 2_000_000}]},
        "skills": {"now": null, "waiting": []},
    }))
    .unwrap();
    act.check().unwrap();
    let mut told = Now::of(&json!({"self": {}}));
    told.waits(&act);
    assert_eq!(
        told.words(now),
        "Asked for and still waiting for its turn: dance (a person asked for it, for 4 s); \
         something to say (your own idea, for 2 s).\n"
    );
    told.waits(&pai_msgs::ActNow::default());
    assert_eq!(told.words(now), "");
}

/// Told to wait, it knows since when, and that nobody has told it to go on (contract 0.346): that is theirs
/// to say, and whether to ask them is its own to judge.
#[test]
fn the_moment_says_that_it_was_told_to_wait() {
    use crate::stream::Now;
    let now = 100_000_000u64;
    let words =
        |signals: serde_json::Value| Now::of(&json!({"self": {}, "signals": signals})).words(now);
    assert_eq!(
        words(json!({"told_to_wait": {"line": "l-2", "since_us": now - 40_000_000}})),
        "Someone told you to wait, 40 s ago, and nobody has told you to go on since. When to go on is theirs to say.\n"
    );
    assert_eq!(words(json!({})), "");
}

/// In the quiet night its owner set, each moment says so and until when: told only that it began, an hour later it would
/// know nothing of it.
#[test]
fn the_moment_says_that_it_is_their_quiet_night() {
    use crate::stream::Now;
    let window = pai_local_time::QuietWindow::parse("23:00-08:00").unwrap();
    let _held = pai_local_time::hold_quiet_window(window);
    let words = |quiet: bool| Now::of(&json!({"self": {}, "quiet_hours": quiet})).words(1);
    let told = words(true);
    assert!(
        told.starts_with(
            "It is the quiet night the person you live with set for you, until 08:00."
        ),
        "{told}"
    );
    assert!(told.contains("say nothing by yourself"), "{told}");
    assert_eq!(words(false), "");
}

/// Who had the lamp fold is told beside the posture, so its next thought doesn't undo what a
/// person asked for not knowing it. The arm settling a little lower since is no other reason.
#[test]
fn the_moment_says_who_chose_the_posture_while_it_is_still_that_one() {
    use crate::stream::Now;
    let now = 100_000_000u64;
    let words = |stand: &str, since_us: u64, posture: serde_json::Value| {
        let world = json!({"self": {"posture": {
            "stand": stand, "share": 0, "since_us": since_us}}});
        let act = json!({"head": {"now": null, "waiting": []}, "voice": {"now": null,
            "waiting": []}, "skills": {"now": null, "waiting": []}, "posture": posture});
        let act: pai_msgs::ActNow = serde_json::from_value(act).unwrap();
        assert_eq!(act.check(), Ok(()));
        let mut told = Now::of(&world);
        told.chosen(&act);
        told.words(now)
    };
    let fold = |asked_by: serde_json::Value, from: &str| {
        json!({"id": "a-1", "from": from, "asked_by": asked_by, "cause": null,
            "what": "fold", "since_us": 40_000_100})
    };
    let asked = fold(json!("line-3"), "talk");
    assert_eq!(
        words("folded", 40_000_000, asked.clone()),
        "Your body: folded, 0% up, for 1 min, because a person asked you to.\n"
    );
    assert_eq!(
        words("folded", 40_000_000, fold(json!(null), "thought")),
        "Your body: folded, 0% up, for 1 min, because you chose to.\n"
    );
    // `pai-act`'s own, asked while the stream couldn't think, was no choice of the stream's.
    let plain = "Your body: folded, 0% up, for 1 min.\n";
    assert_eq!(
        words("folded", 40_000_000, fold(json!(null), "expression")),
        plain
    );
    // It moved a little since that ask ended (`body/posture` says it anew), or it stands.
    assert!(words("folded", 90_000_000, asked.clone()).contains("because a person asked you to"));
    assert!(!words("standing", 40_000_000, asked).contains("because"));
}

/// Its running notes come back in its newest record, once and nowhere else, and a forget drops them
/// (contract 0.91; the PM's 22:30 on #12464).
#[tokio::test]
async fn its_running_notes_come_back_in_its_newest_record() {
    let noting = Turn::says(&["the mood: curious\nmy notes: a red box\nactions: none\n"]);
    let model = Scripted::new(vec![noting.clone(), noting.clone(), noting]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    for at in 1..=2 {
        stream.poll(at * 1_000_000, &awake(), Fresh::default());
        let_pass(20).await;
    }
    let _cut = stream.afresh("opening".into());
    stream.poll(6_000_000, &awake(), Fresh::default());
    let_pass(20).await;
    let times = |at: usize| {
        let sent = serde_json::to_string(&model.asked()[at].messages).unwrap();
        sent.matches("a red box").count()
    };
    assert_eq!((times(0), times(1), times(2)), (0, 1, 0));
}

/// An act that was taken out of the library goes out of the examples too, and nothing else does.
#[test]
fn the_examples_do_only_acts_there_are() {
    let opening = crate::stream::DEFAULT_OPENING;
    let with = |names: &[&str]| {
        let acts = names.iter().map(|name| pai_msgs::NamedAct {
            name: (*name).to_owned(),
            line: "What it shows.".into(),
            digest: "0".repeat(64),
            open: false,
            voice: None,
            voice_only: false,
            says: Vec::new(),
            reflex: false,
        });
        let acts = pai_msgs::ActLibrary {
            acts: acts.collect(),
        };
        record::taught(opening, &acts)
    };
    let whole: Vec<&str> = opening.lines().collect();
    assert_eq!(with(&["happy_wiggle", "lean"]), whole.join("\n"));
    let fewer = with(&["happy_wiggle"]);
    assert_eq!(fewer.lines().count(), whole.len() - 1);
    assert!(fewer.contains("- act: happy_wiggle\n") && !fewer.contains("- act: lean"));
    assert!(with(&[]).contains("- act: one of your acts by its name"));
}

/// Every act the opening and the talk's prompt name is a file of the lamp's library, and how it
/// stands and its head's small turns are the body's own (contract 0.197).
#[test]
fn every_act_a_mind_is_taught_by_name_is_one_the_lamp_has() {
    let opening = crate::stream::DEFAULT_OPENING;
    let files = concat!(env!("CARGO_MANIFEST_DIR"), "/../../acts/acts");
    let acts: Vec<String> = (std::fs::read_dir(files).unwrap())
        .filter_map(|file| {
            let name = file.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".py").map(str::to_owned)
        })
        .collect();
    let taught = (opening.lines()).filter_map(|line| line.strip_prefix("- act: "));
    // The form's own line and the list's name no act.
    let names = |name: &&str| !name.starts_with("one of") && !name.starts_with("...");
    let taught: Vec<&str> = taught.filter(names).collect();
    assert_eq!(taught, ["happy_wiggle", "lean"]);
    let library = pai_msgs::ActLibrary {
        acts: (acts.iter())
            .map(|name| pai_msgs::NamedAct {
                name: name.clone(),
                line: "What it shows.".into(),
                digest: "0".repeat(64),
                open: false,
                voice: None,
                voice_only: false,
                says: Vec::new(),
                reflex: false,
            })
            .collect(),
    };
    library.check().unwrap();
    for name in taught {
        assert!(acts.iter().any(|act| act == name), "{name}");
    }
    // Written as a person would, it is the file's name; what no file has goes on to `pai-act`,
    // which says so.
    for (said, kind, what) in [
        ("happy_wiggle", Kind::Act, "happy_wiggle"),
        ("Happy wiggle.", Kind::Act, "happy_wiggle"),
        ("dance_529", Kind::Act, "dance_529"),
        ("kf_07", Kind::Act, "kf_07"),
        ("stand", Kind::Body, "stand"),
        ("fold", Kind::Body, "fold"),
        ("shift", Kind::Body, "shift"),
        ("glance at the door", Kind::Body, "glance"),
        ("turn away", Kind::Body, "turn away"),
        ("look left", Kind::Body, "look_left"),
    ] {
        let record = record::parse(&format!("actions:\n- act: {said}\n")).unwrap();
        let act = &record.actions[0];
        assert_eq!((act.kind, act.what.as_str()), (kind, what), "{said}");
    }
    // With words, it goes to the talker by the same name.
    let step = record::parse("actions:\n- act: dance_529\n- talk: ask him\n").unwrap();
    let packed = record::packaged(step, true);
    assert_eq!(packed.actions.len(), 1);
    assert_eq!(packed.actions[0].args["moves"], json!(["dance_529"]));
    // The examples' notes say what a note is for and never give a sample: the model copied one,
    // a puppy nobody had mentioned, into its own notes (tests-9674 on #12464, c8001226461).
    let notes: Vec<&str> = opening
        .lines()
        .filter_map(|line| line.strip_prefix("my notes: "))
        .collect();
    assert_eq!(notes.len(), 4, "{notes:?}");
    assert!(
        notes[1..].iter().all(|note| note.starts_with('(')),
        "{notes:?}"
    );
    // `look` turns to the face in view whatever it aims at, so the opening never teaches "look
    // at" a thing: it names the side instead (Reviewer 4 on #12773).
    assert!(!opening.contains("look at the") && !opening.contains("looked at the"));
    // A move is its name and nothing after it: with words after, most play nothing, so the opening
    // shows no such line (Reviewer 1 on #12773).
    for with_words in [
        "look left at",
        "looked left at",
        "look up at",
        "looked up at",
    ] {
        assert!(!opening.contains(with_words), "{with_words}");
    }
}

/// Each tool the opening tells is a kind of its own, by the name the one list has (contracts 0.188
/// and 0.195), and the words it tells for a look and a light are that list's, all of them.
#[test]
fn the_opening_tells_each_tool_by_the_lists_name_and_with_its_words() {
    use pai_msgs::{RobotTool, ToolCaller};
    let told = |name: &str| {
        let start = format!("- {name}: ");
        (crate::stream::DEFAULT_OPENING.lines()).find_map(|line| line.strip_prefix(start.as_str()))
    };
    assert!(told("act").is_some() && told("move").is_none());
    for name in ["look", "light", "web_search"] {
        assert!(told(name).is_some(), "{name}");
        let tool = RobotTool::named(name).unwrap();
        assert!(tool.inputs(ToolCaller::Thinking).is_some(), "{name}");
    }
    // Ordinary steps start work by task. Talk handles direct requests,
    // and the moment picker has its own list.
    assert!(told("task").is_some() && told("skill").is_none());
    // A timer is the talk's to set.
    assert!(told("timer").is_none());
    assert!(told("body").is_none() && told("search").is_none() && told("start_task").is_none());
    let words = |tool: &str, input: &str| -> Vec<String> {
        let inputs = RobotTool::named(tool).unwrap().inputs(ToolCaller::Thinking);
        serde_json::from_value(inputs.unwrap()["properties"][input]["enum"].clone()).unwrap()
    };
    let named = |line: &str| -> Vec<String> {
        let mut words: Vec<String> = line
            .trim_end_matches('.')
            .replace(" or ", ", ")
            .split(", ")
            .map(str::to_owned)
            .collect();
        words.sort();
        words
    };
    let sorted = |mut words: Vec<String>| {
        words.sort();
        words
    };
    let look = told("look").unwrap().rsplit(": ").next().unwrap();
    assert_eq!(named(look), sorted(words("look", "at")));
    let light = told("light").unwrap().split("One of ").nth(1).unwrap();
    assert_eq!(named(light), sorted(words("light", "to")));
    for place in words("look", "at") {
        let record = record::parse(&format!("actions:\n- look: {place}\n")).unwrap();
        let plays = record.actions[0].what.as_str();
        assert!(
            pai_msgs::BodyMoveRequest::NAMED.contains(&plays),
            "{place}: {plays}"
        );
    }
    for to in words("light", "to") {
        let text = format!("actions:\n- light: {to} {{\"seconds\": 60}}\n");
        let record = record::parse(&text).unwrap();
        assert_eq!(
            (record.actions[0].what.as_str(), record.dropped.len()),
            (to.as_str(), 0)
        );
    }
}

/// One wish, written under either label: 12 times in a day among people `look: desk` was written as an act and went out as
/// `look_desk`, which there is none of (28 Dec).
#[test]
fn a_look_at_a_place_is_the_same_look_under_either_label() {
    let one = |line: &str| {
        let record = record::parse(&format!("actions:\n- {line}\n")).unwrap();
        assert_eq!(
            (record.actions.len(), record.dropped.len()),
            (1, 0),
            "{line}"
        );
        record.actions[0].clone()
    };
    let inputs = pai_msgs::RobotTool::named("look")
        .unwrap()
        .inputs(pai_msgs::ToolCaller::Thinking);
    let places: Vec<String> =
        serde_json::from_value(inputs.unwrap()["properties"]["at"]["enum"].clone()).unwrap();
    assert!(places.len() > 3);
    for place in places {
        let look = one(&format!("look: {place}"));
        assert_eq!(look.kind, Kind::Body, "{place}");
        // `look left` is the head alone, as it always was, and no whole-arm look.
        let sided = ["left", "right", "up", "down"].contains(&place.as_str());
        for written in [
            "look desk",
            "look_desk",
            "Look-desk.",
            "look: desk",
            "act: look desk",
        ] {
            let act = one(&format!("act: {}", written.replace("desk", &place)));
            assert_eq!(act.kind, Kind::Body, "{written} {place}");
            assert!(
                act.what == look.what || sided,
                "{written} {place}: {}",
                act.what
            );
        }
    }
    // What is no place goes on to `pai-act`, which tells the thinking that there is none.
    for (written, asks) in [
        ("look air", "look_air"),
        ("look away", "look_away"),
        ("lookout", "lookout"),
    ] {
        let act = one(&format!("act: {written}"));
        assert_eq!((act.kind, act.what.as_str()), (Kind::Act, asks));
    }
}

/// `act: act scanning` is `act: scanning`: the label written twice. No act of ours begins with the word.
#[test]
fn an_act_with_its_label_written_twice_is_that_act() {
    let files = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../acts/acts");
    let mut looked = 0;
    for file in std::fs::read_dir(files).unwrap() {
        let file = file.unwrap().path();
        let name = file.file_stem().unwrap().to_str().unwrap().to_owned();
        assert!(!name.starts_with("act_"), "{name}");
        looked += 1;
    }
    assert!(looked > 20);
    for written in [
        "scanning",
        "act scanning",
        "act_scanning",
        "act.scanning",
        "act: scanning",
    ] {
        let record = record::parse(&format!("actions:\n- act: {written}\n")).unwrap();
        assert_eq!(
            (record.actions[0].kind, record.actions[0].what.as_str()),
            (Kind::Act, "scanning"),
            "{written}"
        );
    }
    let one = record::parse("actions:\n- act: act\n- act: acting shy\n").unwrap();
    let what: Vec<&str> = one.actions.iter().map(|act| act.what.as_str()).collect();
    assert_eq!(what, ["act", "acting_shy"]);
}

/// A light with its time is the `light` tool's call: its own act beside a talk, checked by the
/// list. One the tool doesn't take, or that would stay, is left out, and the record stands.
#[test]
fn a_light_with_its_time_is_the_tools_call() {
    use crate::stream::act_requests;
    use pai_msgs::ActionKind;
    let record = record::parse(
        "thought: a sunset\nactions:\n- talk: say it looks like a sunset\n\
         - light: Orange. {\"seconds\": 20, \"pattern\": \"breathe\", \"why\": \"nice\"}\n",
    )
    .unwrap();
    let packed = record::packaged(record, true);
    let step = pai_msgs::ThoughtStep {
        id: "r1-7".into(),
        at_us: 5,
        seen_at_us: None,
        last_saw: None,
        felt: None,
        attends: None,
        withheld: None,
        forgot_us: None,
        cause: Cause::Clock,
        cause_id: None,
        answers: packed.answers,
        actions: packed.actions,
    };
    step.check().unwrap();
    let acts = act_requests(&step, 9);
    assert_eq!(acts.len(), 2);
    acts[1].check().unwrap();
    let light = &acts[1].action;
    assert_eq!(
        (light.kind, light.what.as_str()),
        (ActionKind::Call, "light")
    );
    assert_eq!(
        json!(light.args),
        json!({"to": "orange", "seconds": 20, "pattern": "breathe"})
    );
    for (said, why) in [
        ("golden {\"seconds\": 20}", "unknown_light"),
        ("warm {\"seconds\": \"long\"}", "unknown_light"),
        ("warm {\"seconds\": 0}", "unknown_light"),
        ("warmer", "no_seconds"),
        ("on", "no_seconds"),
    ] {
        let text = format!("actions:\n- light: {said}\n- move: nod\n");
        let record = record::parse(&text).unwrap();
        assert_eq!(record.actions.len(), 1, "{said}");
        assert_eq!(record.dropped[0].1, why, "{said}");
    }
    // The stream's own words for a light, with no time, are what they were.
    for (said, asks) in [
        ("lift", "lift"),
        ("dimmer", "dim"),
        ("blue", "blue"),
        ("settle", "settle"),
    ] {
        let record = record::parse(&format!("actions:\n- light: {said}\n")).unwrap();
        let action = &record.actions[0];
        assert_eq!((action.kind, action.what.as_str()), (Kind::Light, asks));
    }
    // A place the head doesn't look at by name is no look.
    let away = record::parse("actions:\n- look: at the plant\n- talk: hi\n").unwrap();
    assert_eq!((away.actions.len(), away.dropped[0].1), (1, "unknown_move"));
}

/// An act a person asked for is marked `(asked)` by the model, whatever its kind and however it is
/// written; the mark never reaches the act's own words.
#[test]
fn an_act_a_person_asked_for_is_told_from_the_lamps_own() {
    let record = record::parse(
        "listening: for me: dance, and time my tea\nactions:\n- skill: dance (asked)\n\
         - timer: tea {\"seconds\": 600} (Asked).\n- body: nod\n- **light: warm (asked)**\n",
    )
    .unwrap();
    assert_eq!(record.asked, [0, 1, 3]);
    let what: Vec<&str> = record.actions.iter().map(|act| act.what.as_str()).collect();
    assert_eq!(what, ["dance", "tea", "nod", "warm"]);
    assert_eq!(record.actions[1].args["seconds"], 600);
    let one = record::parse("actions: body: nod (asked)").unwrap();
    assert_eq!((one.asked.as_slice(), one.dropped.len()), (&[0][..], 0));
    // An act with no mark keeps its words to the last.
    let own = record::parse("actions:\n- talk: say what he asked.\n").unwrap();
    assert_eq!(
        (own.asked.len(), own.actions[0].what.as_str()),
        (0, "say what he asked.")
    );
}

/// What a person asked for (`(asked)`) is done by the talker, which hears the same line; what the
/// step does beside it is the lamp's own, and names nobody.
#[tokio::test]
async fn an_act_a_person_asked_for_is_left_to_the_talker() {
    use crate::stream::act_requests;
    let turn = Turn::says(&[
        "listening: for me: he wants a nod\nactions:\n- body: nod (asked)\n\
         - light: warm\n- skill: dance\n- talk: say yes, gladly\n",
    ]);
    let mut stream = Stream::new(Scripted::new(vec![turn]), "opening".into());
    stream.poll(1_000_000, &awake(), called("nod for me"));
    let outs = until_said(&mut stream, 1_000_001, &awake()).await;
    let (step, left) = step_of(&outs);
    assert_eq!(left, 2);
    assert_eq!(step.check(), Ok(()));
    let acts: Vec<_> = act_requests(step, 9)
        .into_iter()
        .map(|act| (act.action.kind, act.asked_by, act.action.answers))
        .collect();
    assert_eq!(acts, [(Kind::Light, None, None), (Kind::Skill, None, None)]);
}

/// With no line told, nobody asked: the mark alone makes no person's ask.
#[tokio::test]
async fn an_act_marked_asked_with_no_line_is_the_lamps_own() {
    let turn = Turn::says(&["listening: nothing\nactions:\n- skill: dance (asked)\n"]);
    let mut stream = Stream::new(Scripted::new(vec![turn]), "opening".into());
    stream.poll(1_000_000, &awake(), Fresh::default());
    let outs = until_said(&mut stream, 1_000_001, &awake()).await;
    let Some(Out::Step(step, _)) = outs.first() else {
        panic!("a step: {outs:?}");
    };
    assert_eq!(step.actions[0].answers, None);
}

/// A step that speaks hands its move, its light and its feeling over in the talk's `args`, and
/// asks none of them itself; a step with no talk keeps its acts (contract 0.97).
#[test]
fn a_talk_carries_the_steps_move_light_and_feeling() {
    let spoken = record::parse(
        "the mood: Happy\nactions:\n- body: happy wiggle\n- light: lift\n\
         - talk: ask what the news is\n- note: he has news\n",
    )
    .unwrap();
    let packed = record::packaged(spoken, true);
    let kinds: Vec<Kind> = packed.actions.iter().map(|act| act.kind).collect();
    assert_eq!(kinds, [Kind::Talk, Kind::Note]);
    assert_eq!(
        serde_json::to_value(&packed.actions[0].args).unwrap(),
        json!({"feeling": "happy", "moves": ["happy_wiggle"], "light": "lift"})
    );
    assert!(packed.actions[0].check().is_ok());
    let quiet = record::parse("the mood: calm\nactions:\n- body: lean\n- light: warm\n").unwrap();
    assert_eq!(record::packaged(quiet.clone(), true), quiet);
}

/// A step's task goes with its talk, or as one: the talker asks first, and hears the yes
/// (contract 0.109).
#[test]
fn a_task_is_asked_with_the_steps_talk_or_as_one() {
    let both = "actions:\n- task: find a pancake recipe\n- body: nod\n- talk: tell him you can\n";
    let packed = record::packaged(record::parse(both).unwrap(), true);
    assert_eq!(packed.actions.len(), 1);
    assert_eq!(packed.actions[0].what, "tell him you can");
    let args = serde_json::to_value(&packed.actions[0].args).unwrap();
    assert_eq!(
        args,
        json!({"moves": ["nod"], "task": "find a pancake recipe"})
    );
    let alone = "actions:\n- light: warm\n- task: find a pancake recipe\n- note: he cooks\n";
    let packed = record::packaged(record::parse(alone).unwrap(), true);
    let kinds: Vec<Kind> = packed.actions.iter().map(|act| act.kind).collect();
    assert_eq!(kinds, [Kind::Talk, Kind::Note]);
    assert_eq!(packed.actions[0].args["task"], "find a pancake recipe");
    assert_eq!(packed.actions[0].args["light"], "warm");
    assert!(packed.actions[0].check().is_ok());
}

/// A skill the thinking starts by its name asks nobody first: it is an act of its own beside a talk,
/// and goes to `pai-tasks` as the talk's own start does (contract 0.217), with the words it is for.
#[test]
fn a_skill_started_as_work_is_an_act_of_its_own() {
    let text = "actions:\n- task: be a cat waking up {\"skill\": \"act-it-out\"}\n\
                - task: find a pancake recipe\n- talk: ask him\n";
    let packed = record::packaged(record::parse(text).unwrap(), true);
    let kinds: Vec<Kind> = packed.actions.iter().map(|act| act.kind).collect();
    assert_eq!(kinds, [Kind::Task, Kind::Talk]);
    let start = &packed.actions[0];
    assert_eq!(start.what, "be a cat waking up");
    assert_eq!(json!(start.args), json!({"skill": "act-it-out"}));
    assert_eq!(packed.actions[1].args["task"], "find a pancake recipe");
    let alone = "actions:\n- task: be a cat waking up {\"skill\": \"act-it-out\"}\n";
    let packed = record::packaged(record::parse(alone).unwrap(), true);
    assert_eq!(packed.actions.len(), 1);
    assert_eq!(packed.actions[0].kind, Kind::Task);
}

/// A timer rings for a person, so it is the talk's to set, whatever the step says of it: set here as well, it rang a minute
/// after the first. The rest of the step goes on, and none of it is told as an act that failed.
#[tokio::test]
async fn no_step_sets_a_timer() {
    let theirs = "for me: remind me in one minute to stretch";
    for (what, listening, timer, new_line) in [
        ("marked", theirs, "stretch {\"seconds\": 60} (asked)", true),
        ("not marked", theirs, "stretch {\"seconds\": 60}", true),
        ("a step later", theirs, "stretch {\"seconds\": 60}", false),
        (
            "as its own idea",
            "nothing",
            "stretch {\"seconds\": 60}",
            false,
        ),
        (
            "said to somebody else",
            "not for me: they talk of stretching",
            "stretch {\"seconds\": 60}",
            true,
        ),
        (
            "without its seconds",
            "nothing",
            "stretch in a minute",
            false,
        ),
    ] {
        let text = format!(
            "listening: {listening}\nactions:\n- timer: {timer}\n- note: today: they stretch\n"
        );
        let model = Scripted::new(vec![Turn::says(&[text.leak()]), Turn::says(&[RECORD])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let line = match new_line {
            true => called("remind me in one minute to stretch"),
            false => Fresh::default(),
        };
        stream.poll(1_000_000, &awake(), line);
        let outs = until_said(&mut stream, 1_000_001, &awake()).await;
        assert!(
            !outs.iter().any(|out| matches!(out, Out::Dropped(..))),
            "{what}"
        );
        let (step, left_out) = step_of(&outs);
        assert_eq!(left_out, 1, "{what}");
        let kinds: Vec<Kind> = step.actions.iter().map(|one| one.kind).collect();
        assert_eq!(kinds, [Kind::Note], "{what}");
        until_said(&mut stream, 9_000_000, &awake()).await;
        let next = json!(model.asked()[1].messages[1..]).to_string();
        assert!(
            next.contains("they stretch") && !next.contains("timer"),
            "{what}: {next}"
        );
    }
}

/// The same for a job: with no new line, "for me" is of words the talk has had. One of its own idea goes out.
#[tokio::test]
async fn a_job_somebody_asked_for_is_not_handed_over_again_a_step_later() {
    let theirs = "for me: find a recipe for bread";
    for (listening, new_line, left) in
        [(theirs, true, 1), (theirs, false, 1), ("nothing", false, 0)]
    {
        let text = format!(
            "listening: {listening}\nactions:\n- task: be a dog {{\"skill\": \"act-it-out\"}}\n- note: today: bread\n"
        );
        let turn = Turn::says(&[text.leak()]);
        let mut stream = Stream::new(Scripted::new(vec![turn]), "opening".into());
        let line = match new_line {
            true => called("find a recipe for bread"),
            false => Fresh::default(),
        };
        stream.poll(1_000_000, &awake(), line);
        let outs = until_said(&mut stream, 1_000_001, &awake()).await;
        let (step, left_out) = step_of(&outs);
        assert_eq!(left_out, left, "{listening} {new_line}");
        let jobs = step.actions.iter().filter(|one| one.kind == Kind::Task);
        assert_eq!(jobs.count(), 1 - left, "{listening} {new_line}");
    }
}

/// What the talk looks up for a line isn't looked up here too: it cost a search each, and an answer nobody needed (16 of 20 on
/// the lamp, 27 Dec). Beside something they only told it, it wonders by itself, as with the comet of `manners.md`.
#[tokio::test]
async fn what_the_talk_looks_up_is_not_looked_up_twice() {
    use crate::lookup::Found;
    let asked = "for me: what is the weather in Lisbon";
    let looks = |line: Option<&str>| View {
        world: json!({"signals": {"looking": line.map_or(json!([]), |line| json!([{"line": line, "since_us": 1_000_000}]))}}),
        ..awake()
    };
    // What the step says of the line, which line the talk is looking for as it began, whether the step has a new line, and
    // whether its own look-up goes out.
    for (what, listening, looking, new_line, goes) in [
        (
            "a question the talk looks up",
            asked,
            Some("line-1"),
            true,
            false,
        ),
        ("a step later", asked, Some("line-1"), false, false),
        (
            "something told",
            "for me: a comet is coming tonight",
            None,
            true,
            true,
        ),
        (
            "the talk looks for another line",
            asked,
            Some("line-0"),
            true,
            true,
        ),
        (
            "wondering by itself, later",
            "nothing",
            Some("line-1"),
            false,
            true,
        ),
        (
            "of two others",
            "not for me: they talk of a trip",
            None,
            true,
            true,
        ),
    ] {
        let step = format!(
            "listening: {listening}\nactions:\n- web_search: what is a comet made of\n- note: today: a comet\n"
        );
        let mut turns = vec![Turn::says(&[step.leak()])];
        if !new_line {
            turns.insert(
                0,
                Turn::says(&["listening: for me: a line\nactions: none\n"]),
            );
        }
        turns.extend((0..9).map(|_| Turn::says(&["listening: nothing\nactions: none\n"])));
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut line = called("a line");
        line.heard = vec![crate::stream::Heard {
            at_us: 1_000_000,
            line: "line-1".into(),
            text: "a line".into(),
            read: "a line".into(),
            to_lamp: Some(!listening.starts_with("not")),
        }];
        line.line_ids = vec!["line-1".into()];
        for (of, called) in &mut line.called {
            (*of, called.open) = ("line-1".into(), !listening.starts_with("not"));
        }
        let view = looks(looking);
        stream.poll(2_000_000, &view, line);
        let mut outs = until_said(&mut stream, 2_000_001, &view).await;
        if !new_line {
            // The look is over by then.
            outs = until_said(&mut stream, 9_000_000, &looks(None)).await;
        }
        let (step, _) = step_of(&outs);
        let mut asks = crate::lookup::asked(step);
        assert_eq!(asks.len(), usize::from(goes), "{what}: {step:?}");
        let Some(ask) = asks.pop() else { continue };
        // Its own went out first: what comes of it is let go once the talk looks for that line too, and told else.
        let beside = what == "something told";
        assert_eq!(
            ask.line.as_deref(),
            (beside || looking == Some("line-0")).then_some("line-1"),
            "{what}"
        );
        for late in [false, true] {
            if late && !beside {
                continue;
            }
            let found = Found {
                at_us: 19_000_000,
                ask: ask.clone(),
                came: Ok(vec!["ice and dust".into()]),
            };
            let came = Fresh {
                found: vec![found],
                ..Fresh::default()
            };
            let view = looks(late.then_some("line-1"));
            let before = model.asked().len();
            let at_us = 20_000_000 + u64::from(late) * 9_000_000;
            stream.poll(at_us, &view, came);
            // The step that runs already ends, and the next one is told.
            for n in 1..3 {
                until_said(&mut stream, at_us + n * 1_000_000, &view).await;
            }
            let asked = model.asked();
            let told = (asked[before..].iter()).any(|ask| ask.words.contains("ice and dust"));
            assert_eq!(told, !late, "{what} {late}");
        }
    }
}

/// "What's the weather like", "in Lisbon tomorrow?": the talk answers both as one and looks up for the second. The step had the
/// first alone. The word on the answer may come before the look or after it; and two questions with an answer each stay two.
#[tokio::test]
async fn a_question_in_two_pieces_is_looked_up_once() {
    use crate::lookup::Found;
    let view = |looks: bool| View {
        world: json!({"signals": {"looking": if looks { json!([{"line": "line-2", "since_us": 1}]) } else { json!([]) }}}),
        ..awake()
    };
    let pair = |line: &str| vec![line.to_owned(), "line-2".to_owned()];
    for (what, before, with_the_look, after, told) in [
        (
            "told before the look",
            Some(pair("line-1")),
            None,
            None,
            false,
        ),
        ("with it", None, Some(pair("line-1")), None, false),
        ("after it", None, None, Some(pair("line-1")), false),
        ("another line's", None, Some(pair("line-0")), None, true),
        ("an answer each", None, None, None, true),
    ] {
        let mut turns = vec![Turn::says(&[
            "listening: for me: the weather\nactions:\n- web_search: weather\n",
        ])];
        turns.extend((0..9).map(|_| Turn::says(&["actions: none\n"])));
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let first = Fresh {
            cause_id: Some("line-1".into()),
            line_ids: vec!["line-1".into()],
            ..heard("What's the weather like")
        };
        stream.poll(1_000_000, &view(false), first);
        let outs = until_said(&mut stream, 1_000_001, &view(false)).await;
        let ask = crate::lookup::asked(step_of(&outs).0).pop().unwrap();
        assert_eq!(ask.line.as_deref(), Some("line-1"), "{what}");
        let decided = |of: Option<Vec<String>>| Fresh {
            together: of.into_iter().collect(),
            ..Fresh::default()
        };
        stream.poll(2_000_000, &view(false), decided(before));
        stream.poll(3_000_000, &view(true), decided(with_the_look));
        stream.poll(4_000_000, &view(false), decided(after));
        let found = Found {
            at_us: 5_000_000,
            ask,
            came: Ok(vec!["sunny".into()]),
        };
        let came = Fresh {
            found: vec![found],
            ..Fresh::default()
        };
        stream.poll(5_000_000, &view(false), came);
        for n in 6..9 {
            until_said(&mut stream, n * 1_000_000, &view(false)).await;
        }
        let was = (model.asked().iter()).any(|ask| ask.words.contains("sunny"));
        assert_eq!(was, told, "{what}");
    }
}

/// Work beside a line said to the lamp is the talker's, which hears the same line, whether it names a
/// skill or not: started here too, a person who asked had it twice (core-loop-m2, #12831
/// c8064839297).
#[tokio::test]
async fn work_beside_a_line_said_to_the_lamp_is_the_talkers() {
    let turn = Turn::says(&[
        "listening: for me: a storm, please\nactions:\n- task: be a storm {\"skill\": \"act-it-out\"}\n\
         - task: find a pancake recipe\n- task: be a dog {\"skill\": \"act-it-out\"} (asked)\n",
    ]);
    let mut stream = Stream::new(Scripted::new(vec![turn]), "opening".into());
    stream.poll(1_000_000, &awake(), called("act out a storm"));
    let outs = until_said(&mut stream, 1_000_001, &awake()).await;
    let (step, left) = step_of(&outs);
    assert_eq!(left, 3);
    assert_eq!(
        crate::stream::skill_requests(step, 9, &crate::handover::Seen::at(&awake()), &awake()),
        []
    );
}

/// What the thinking starts beside any other line is its own idea: it names nobody and no line.
#[tokio::test]
async fn a_skill_the_thinking_starts_is_the_lamps_own() {
    let turn = Turn::says(&[
        "listening: he hums to himself\nactions:\n- task: be a cat {\"skill\": \"act-it-out\"}\n",
    ]);
    let mut stream = Stream::new(Scripted::new(vec![turn]), "opening".into());
    stream.poll(1_000_000, &awake(), heard("la la la"));
    let outs = until_said(&mut stream, 1_000_001, &awake()).await;
    let (step, left) = step_of(&outs);
    assert_eq!(left, 0);
    assert_eq!(crate::stream::act_requests(step, 9), []);
    let [Out::Step(_, finished)] = outs.as_slice() else {
        panic!("{outs:?}")
    };
    let [start] = finished.jobs.as_slice() else {
        panic!("one start: {finished:?}");
    };
    assert_eq!(start.check(), Ok(()));
    assert_eq!(
        (&start.cause, start.line_us, &start.person),
        (&None, None, &None)
    );
    assert_eq!(
        (start.skill.as_deref(), start.words.as_str()),
        (Some("act-it-out"), "be a cat")
    );
}

/// Every move the record takes reaches the talker by a name it has a mark for, so a look goes
/// with the words as a nod does (Reviewer 4 on #12781).
#[test]
fn a_packages_moves_are_names_the_talker_takes() {
    for word in record::MOVES
        .into_iter()
        .chain(pai_msgs::BodyMoveRequest::NAMED)
    {
        for left in [true, false] {
            let step =
                record::parse(&format!("actions:\n- body: {word}\n- talk: ask him\n")).unwrap();
            let packed = record::packaged(step, left);
            assert_eq!(packed.actions.len(), 1, "{word}");
            let moves = packed.actions[0].args["moves"].as_array().unwrap();
            let name = moves[0].as_str().unwrap();
            assert!(
                pai_msgs::BodyMoveRequest::NAMED.contains(&name),
                "{word}: {name}"
            );
        }
    }
    let sides = [true, false].map(|left| {
        let step = record::parse("actions:\n- body: glance at the door\n- talk: ask\n").unwrap();
        record::packaged(step, left).actions[0].args["moves"].clone()
    });
    assert_eq!(sides, [json!(["look_left"]), json!(["look_right"])]);
}

/// What the talker can't carry stays the step's own act, a mood outside the twelve is not sent,
/// and a package too big for the contract leaves the step as it was (Reviewer 1 on #12781).
#[test]
fn a_talk_goes_whatever_the_step_had_beside_it() {
    let blue =
        record::parse("the mood: a bit odd today\nactions:\n- light: blue\n- talk: ask him\n")
            .unwrap();
    let packed = record::packaged(blue, true);
    let kinds: Vec<Kind> = packed.actions.iter().map(|act| act.kind).collect();
    assert_eq!(kinds, [Kind::Light, Kind::Talk]);
    assert!(packed.actions[1].args.is_empty());
    // A mark has no level, so a light asked at one is the step's own.
    let low = record::parse("actions:\n- light: warm {\"level\": 1}\n- talk: ask him\n").unwrap();
    let packed = record::packaged(low, true);
    assert_eq!(packed.actions[0].args.get("level"), Some(&json!(1)));
    assert!(packed.actions[1].args.is_empty());
    let mut full = record::parse("actions:\n- body: nod\n- talk: ask him\n").unwrap();
    for n in 0..pai_msgs::ThoughtStep::ARGS_MOST {
        full.actions[1].args.insert(format!("k{n}"), json!(n));
    }
    assert_eq!(record::packaged(full.clone(), true), full);
}

/// Whether a line called the lamp is told as `pai-call` last said it, in the line's own shape: said
/// before the line came, with it, or while it waited for its step (contract 0.114).
#[tokio::test]
async fn a_line_is_told_with_pai_calls_word_on_it() {
    use pai_msgs::{Called, CalledWhy};
    let by = |why: CalledWhy| Called {
        open: true,
        why: Some(why),
    };
    let line = |id: &str, words: &str| {
        json!({"line": id, "called": {"open": false}, "words": words}).to_string()
    };
    let rest = "seeing: a man\nlistening: nothing\nactions: none";
    let model = Scripted::new(vec![Turn::says(&[rest]), Turn::says(&[rest])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    // Of a line not come yet, and of one of nobody's here.
    let early = Fresh {
        // Words of theirs the first step has, so that the next ones wait for its end.
        lines: vec![line("line-0", "lamp")],
        line_ids: vec!["line-0".into()],
        called: vec![
            ("line-0".into(), by(CalledWhy::Name)),
            ("line-3".into(), by(CalledWhy::Name)),
            ("line-9".into(), by(CalledWhy::Touch)),
        ],
        ..Fresh::default()
    };
    stream.poll(1_000_000, &awake(), early);
    // Two lines wait while that first step runs. The second's word comes after it, twice.
    let two = Fresh {
        lines: vec![line("line-3", "hey lamp"), line("line-4", "and the news")],
        line_ids: vec!["line-3".into(), "line-4".into()],
        called: vec![(
            "line-4".into(),
            Called {
                open: false,
                why: None,
            },
        )],
        ..Fresh::default()
    };
    stream.poll(1_000_001, &awake(), two);
    let later = Fresh {
        called: vec![("line-4".into(), by(CalledWhy::Window))],
        ..Fresh::default()
    };
    stream.poll(1_000_002, &awake(), later);
    let began = Instant::now();
    while model.asked().len() < 2 && began.elapsed() < Duration::from_secs(3) {
        stream.poll(1_000_003, &awake(), Fresh::default());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let told = &model.asked()[1].words;
    for (n, want) in [
        (
            1,
            json!({"line": "line-3", "called": {"open": true, "why": "name"}, "words": "hey lamp",
                "your_voice_is_answering_this": true}),
        ),
        (
            2,
            json!({"line": "line-4", "called": {"open": true, "why": "window"}, "words": "and the news",
                "your_voice_is_answering_this": true}),
        ),
    ] {
        assert!(
            told.contains(&format!("  - 0 s ago: {n}: {want}\n")),
            "{want} in {told}"
        );
    }
    assert!(!told.contains("line-9"), "{told}");
}

/// The `listening` line as the answer comes: nothing until it is whole, then whether it says
/// "for me".
#[test]
fn listening_is_read_only_once_its_line_is_whole() {
    use crate::stream::{Listened, listened};
    assert_eq!(listened("seeing: a man\nlistening: for me: he as"), None);
    assert_eq!(
        listened("seeing: a man\nlistening: for me: he asks the time\n"),
        Some(Listened::ForMe(vec![]))
    );
    assert_eq!(
        listened("Listening: For me: hi\n"),
        Some(Listened::ForMe(vec![]))
    );
    // The slips the record's own reading takes: a bold label, a quote mark before the words.
    assert_eq!(
        listened("**listening:** \"for me: hi\"\n"),
        Some(Listened::ForMe(vec![]))
    );
    assert_eq!(
        listened("seeing: x\nlistening: not for me: he reads aloud\n"),
        Some(Listened::NotForMe)
    );
    assert_eq!(listened("seeing: x\n"), None);
}

/// A step the line "what time is it" started, whose answer comes in pieces.
fn piecemeal(listening: &str, actions: &str) -> Turn {
    let first = format!("seeing: a man at the desk\nlistening: {listening}\n");
    let rest = format!(
        "people: one\nmood: calm\nawareness: he asks\nthought: tell him\nhabits: none\n\
         action selection: answer\nlearning: none\nactions:\n{actions}"
    );
    Turn {
        pieces: vec![first, rest],
        calls: Vec::new(),
        every: Duration::from_millis(150),
        end: End::Done,
        undone: false,
        unheard: false,
    }
}

/// Polls every 5 ms until the step ends: what came.
async fn outs_until_the_step(stream: &mut Stream, now_us: u64) -> Vec<Out> {
    let mut seen = Vec::new();
    for n in 0..400 {
        for out in stream.poll(now_us + n, &awake(), Fresh::default()) {
            let ended = matches!(out, Out::Step(..) | Out::Failed(..) | Out::Refused(..));
            seen.push(out);
            if ended {
                return seen;
            }
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("no step ended: {seen:?}");
}

/// Two lines told in one step, the second its cause.
fn two_lines() -> Fresh {
    let mut both = called("hello lamp");
    both.lines.insert(0, "\"pass me that\"".into());
    both.line_ids.insert(0, "line-2".into());
    both
}

/// Several lines are told by their numbers, so that the model can name the ones that were for it. What a step does
/// for one of them is left to the talk, an act a person asked for and words alike.
#[tokio::test]
async fn what_a_named_line_asks_for_is_left_to_the_talk() {
    for (listening, does) in [
        ("for me: he wants a nod", "- body: nod (asked)\n"),
        ("for me (1): he wants it", "- talk: say you have no hands\n"),
    ] {
        let model = Scripted::new(vec![piecemeal(listening, does)]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        stream.poll(1_000_000, &awake(), two_lines());
        let outs = outs_until_the_step(&mut stream, 1_000_001).await;
        let Some(Out::Step(step, _)) = outs.last() else {
            panic!("a step: {outs:?}");
        };
        assert!(step.actions.is_empty(), "{listening}");
        let told = &model.asked()[0].words;
        assert!(
            told.contains("  - 0 s ago: 1: \"pass me that\"\n  - 0 s ago: 2: \"hello lamp\"\n"),
            "{told}"
        );
    }
}

/// The day's record has each step's text as sent and its whole answer, under the step's own id; a line
/// of self-harm leaves ids and times alone for as long as the conversation holds it (contract 0.124).
#[tokio::test]
async fn each_step_is_kept_with_what_it_was_given_and_answered() {
    let (hand, kept) = pai_ipc::day_record::DayRecord::for_test();
    let rows = || kept.try_iter().collect::<Vec<_>>();
    let model = Scripted::new((0..12).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("r1")
        .recorded(hand, "qwen");
    let settle = || let_pass(20);
    let view = View {
        world: json!({"people_in_view": 1}),
        ..awake()
    };
    let sees = Fresh {
        frames: vec![Frame {
            at_us: 900_000,
            jpeg: vec![1; 3 * 1_024],
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..Fresh::default()
    };
    stream.poll(1_000_000, &view, sees);
    // The program is busy right behind the ask.
    std::thread::sleep(Duration::from_millis(60));
    settle().await;
    stream.poll(4_000_000, &view, Fresh::default());
    settle().await;
    let mut first = rows();
    let id = crate::stream::step_id("r1", 1);
    first.retain(|row| row.id == id);
    let what: Vec<_> = first.iter().map(|row| row.what.as_str()).collect();
    assert_eq!(what, ["facts", "asked", "answered"]);
    assert!(first.iter().all(|row| row.check().is_ok()));
    assert_eq!(first[0].words["world"]["people_in_view"], 1);
    assert_eq!(first[1].facts["model"], "qwen");
    let asked = model.asked();
    let messages = first[1].words["messages"].as_array().unwrap();
    let newest = messages.last().unwrap()["content"].as_str().unwrap();
    assert!(newest.starts_with("A new moment") && asked[0].words.contains(newest));
    assert_eq!(messages[0]["content"]["part"], first[1].parts[0].is);
    assert!(first[1].parts[0].text.starts_with("opening"));
    assert_eq!(first[2].facts["ended"], "whole");
    // When its first words were there and when its last, and never later than it was taken up.
    let ms = |name: &str| first[2].facts[name].as_u64().unwrap();
    assert!(ms("first_ms") <= ms("last_ms") && ms("last_ms") <= ms("took_ms"));
    assert!(ms("first_ms") >= 60, "what it did meanwhile came first");
    assert_eq!(first[1].facts["pictures_kb"], 4);
    assert_eq!(first[2].words["text"], RECORD);
    // A line of self-harm: the steps that hold it leave no words, those after it too.
    let care = Fresh {
        lines: vec!["{\"line\":\"line-7\"}".into()],
        line_ids: vec!["line-7".into()],
        care: true,
        ..Fresh::default()
    };
    stream.poll(5_000_000, &view, care);
    for at_us in (6..12).map(|s| s * 1_000_000) {
        settle().await;
        stream.poll(at_us, &view, Fresh::default());
    }
    settle().await;
    let mut held = rows();
    held.retain(|row| row.withheld == Some(Withheld::Care));
    let ids: std::collections::HashSet<_> = held.iter().map(|row| &row.id).collect();
    assert!(ids.len() > 1, "{ids:?}");
    assert!(
        held.iter()
            .all(|row| row.words.is_empty() && row.parts.is_empty())
    );
    // A fresh conversation holds it no more, but for a moment it chose to keep after that line.
    let cut = stream.afresh("opening".into());
    if cut.is_some() {
        assert_eq!(rows().last().unwrap().facts["ended"], "fresh_start");
    }
    let keeping = View {
        kept: vec!["9 s ago: \"what they said\" (kept with its picture)".into()],
        kept_since_us: Some(11_000_000),
        ..view.clone()
    };
    stream.poll(19_000_000, &keeping, Fresh::default());
    let kept_told = rows();
    assert!(!kept_told.is_empty());
    assert!(
        (kept_told.iter()).all(|row| row.withheld == Some(Withheld::Care) && row.words.is_empty())
    );
    // Cut, and the next step is told of nothing from before.
    stream.stopped();
    stream.poll(20_000_000, &view, Fresh::default());
    let last = rows().pop().unwrap();
    assert_eq!((last.what.as_str(), last.withheld), ("asked", None));
    assert!(!last.words.is_empty());
}

/// A step's rows, and each act it asks, say the oldest forget that this program and the world it was
/// told from knew of (contract 0.238).
#[tokio::test]
async fn a_step_knows_no_more_of_a_forget_than_the_world_it_was_told_from() {
    let talking = |said: &str, world: u64, talk: u64| {
        json!({"people_in_view": 1, "happened": {"forgot_us": world},
               "signals": {"talk": {"line": "l-1", "since_us": 1, "said": said, "forgot_us": talk}}})
    };
    for (own, world, knows) in [
        (
            9,
            json!({"people_in_view": 1, "happened": {"forgot_us": 4}}),
            4,
        ),
        (
            4,
            json!({"people_in_view": 1, "happened": {"forgot_us": 9}}),
            4,
        ),
        (9, json!({"people_in_view": 1}), 0),
        // The answer its voice is at says it for itself; one with no words yet says none.
        (9, talking("Hm.", 9, 5), 5),
        (9, talking("", 9, 5), 9),
    ] {
        let (hand, kept) = pai_ipc::day_record::DayRecord::for_test();
        let model = Scripted::new((0..3).map(|_| Turn::says(&[RECORD])).collect());
        let mut stream = Stream::new(model, "opening".into())
            .marked("r1")
            .recorded(hand, "qwen");
        let view = View {
            talk: crate::stream::view(Some(&world), None).talk,
            world,
            knows_us: own,
            ..awake()
        };
        let mut out = Vec::new();
        for at_us in [1_000_000, 4_000_000] {
            out.extend(stream.poll(at_us, &view, Fresh::default()));
            let_pass(20).await;
        }
        let step = out.iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step),
            _ => None,
        });
        let step = step.expect("a whole step");
        let acts = crate::stream::act_requests(step, 9);
        assert!(!acts.is_empty());
        assert!(acts.iter().all(|act| act.forgot_us == Some(knows)));
        let rows: Vec<_> = kept.try_iter().collect();
        assert!(!rows.is_empty() && rows.iter().all(|row| row.forgot_us == Some(knows)));
    }
}

/// After a line of self-harm the record has none of the stream's words, over a wake too, until nothing
/// from before it is told: a forget lets it all go (contract 0.124).
#[tokio::test]
async fn a_care_lines_words_stay_out_over_a_wake_and_a_forget_ends_it() {
    let (hand, kept) = pai_ipc::day_record::DayRecord::for_test();
    let model = Scripted::new((0..12).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model, "opening".into()).recorded(hand, "qwen");
    // Two looks: a step begins, then its answer is taken. Its rows, and what it said.
    async fn step(
        stream: &mut Stream,
        kept: &std::sync::mpsc::Receiver<pai_msgs::memory_record::Row>,
        at_us: u64,
    ) -> (Vec<pai_msgs::memory_record::Row>, Option<Withheld>) {
        let _ = kept.try_iter().count();
        stream.poll(at_us, &awake(), Fresh::default());
        let_pass(20).await;
        let out = stream.poll(at_us + 1_000, &awake(), Fresh::default());
        let said = out.into_iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step.withheld),
            _ => None,
        });
        // Cut what may have begun since, so the next one starts when it is asked.
        stream.stopped();
        (kept.try_iter().collect(), said.expect("a whole step"))
    }
    let (rows, said) = step(&mut stream, &kept, 1_000_000).await;
    assert!(rows.iter().any(|row| !row.words.is_empty()) && said.is_none());
    let care = Fresh {
        care: true,
        ..Fresh::default()
    };
    stream.poll(9_000_000, &View::default(), care);
    let held = |rows: &[pai_msgs::memory_record::Row]| {
        rows.len() > 1
            && (rows.iter()).all(|row| {
                row.withheld == Some(Withheld::Care) && row.words.is_empty() && row.parts.is_empty()
            })
    };
    let (rows, said) = step(&mut stream, &kept, 10_000_000).await;
    assert!(held(&rows) && said == Some(Withheld::Care), "{rows:?}");
    // A wake's fresh conversation is still told what was said before it.
    let told = Fresh {
        said: vec![crate::stream::Said {
            answers: None,
            at_us: 11_000_000,
            text: "I'm here with you".into(),
            cut: false,
            heard: None,
            ask: None,
            own: true,
            due: false,
        }],
        ..Fresh::default()
    };
    stream.poll(11_000_000, &View::default(), told);
    let _ = stream.afresh("opening".into());
    let (rows, said) = step(&mut stream, &kept, 20_000_000).await;
    assert!(held(&rows) && said == Some(Withheld::Care), "{rows:?}");
    // A forget, of one thing too, lets those go: a fresh one has its words again.
    let _ = stream.afresh("opening".into());
    stream.forget_said();
    let (rows, said) = step(&mut stream, &kept, 30_000_000).await;
    assert!(rows.iter().any(|row| !row.words.is_empty()) && said.is_none());
}

/// What came of an act can come after a step began that the act had ended before. No step was told
/// it yet, so the next one is told it as new, with when it was; it isn't put into the entry of the
/// step that never knew it.
#[tokio::test]
async fn what_came_late_is_new_to_the_step_after_with_its_own_time() {
    use crate::stream::Did;
    let model = Scripted::new((0..3).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(5_000_000, &awake(), Fresh::default());
    let late = Fresh {
        did: vec![Did {
            at_us: 4_000_000,
            ask: "s1-0".into(),
            what: "move.nod".into(),
            went: "did".into(),
        }],
        ..Fresh::default()
    };
    stream.poll(5_100_000, &awake(), late);
    until_said(&mut stream, 6_000_000, &awake()).await;
    let_pass(20).await;
    let words = model.asked()[1].words.clone();
    assert!(
        words.contains(
            "What has happened since, oldest first:\n  - 2 s ago, your act: move.nod (did)\n"
        ),
        "{words}"
    );
    until_said(&mut stream, 7_000_000, &awake()).await;
    let history = stream.history();
    assert_eq!(history.len(), 2, "{history:?}");
    assert!(
        history[0].0.ends_with("nothing new.") && history[1].0.contains("move.nod"),
        "{history:?}"
    );
}

/// What a step asks to know goes to no part, and each ask keeps its place in the
/// record. One a person asked for is the talker's, as every act they ask for is.
#[test]
fn what_a_step_asks_to_know_is_no_act() {
    use crate::lookup::asked;
    use crate::stream::act_requests;
    use pai_msgs::{ActionKind, ThoughtStep};
    let record = record::parse(
        "thought: what bird was that\nactions:\n- body: nod\n- search: small blue bird by rivers\n\
         - search: what a comet is made of\n",
    )
    .unwrap();
    let step = |withheld| ThoughtStep {
        id: "r1-7".into(),
        at_us: 5,
        seen_at_us: None,
        last_saw: None,
        felt: None,
        attends: None,
        withheld,
        forgot_us: None,
        cause: Cause::Clock,
        cause_id: None,
        answers: record.answers.clone(),
        actions: record.actions.clone(),
    };
    let free = step(None);
    free.check().unwrap();
    let acts = act_requests(&free, 9);
    assert_eq!(acts.len(), 1);
    let mut act = acts[0].clone();
    act.action.kind = ActionKind::Search;
    assert!(act.check().is_err());
    let asks = asked(&free);
    let told: Vec<_> = (asks.iter())
        .map(|ask| (ask.id.as_str(), ask.words.as_str(), ask.withheld))
        .collect();
    assert_eq!(
        told,
        [
            ("r1-7-1", "small blue bird by rivers", false),
            ("r1-7-2", "what a comet is made of", false),
        ]
    );
    for why in [Withheld::Care, Withheld::Forgot] {
        assert!(asked(&step(Some(why))).iter().all(|ask| ask.withheld));
    }
}

/// What came of a look-up is told in the next step, whole, and stands in the history after it. It
/// starts no step. A fresh conversation, whose steps never asked, isn't told it.
#[tokio::test]
async fn what_was_looked_up_is_told_in_the_next_step_and_stays() {
    use crate::lookup::{Ask, Found};
    let model = Scripted::new((0..8).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let page = format!(
        "A web page (birds.example) says: \"Kingfisher: {}\"",
        "x".repeat(500)
    );
    let found = |at_us| Fresh {
        found: vec![Found {
            at_us,
            ask: Ask {
                id: "1-0".into(),
                words: "small blue bird".into(),
                line: None,
                withheld: false,
            },
            came: Ok(vec![page.clone()]),
        }],
        ..Fresh::default()
    };
    stream.poll(1_000_000, &awake(), found(1_000_000));
    let out = until_said(&mut stream, 2_000_000, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!(step.cause, Cause::Clock);
    until_said(&mut stream, 3_000_000, &awake()).await;
    let told = format!("you looked up \"small blue bird\" on the web. {page}");
    let asked = model.asked();
    assert!(asked[0].words.contains(&told), "{}", asked[0].words);
    assert!(!asked[1].words.contains(&told), "{}", asked[1].words);
    assert!(stream.history()[0].0.contains(&told));
    stream.poll(4_000_000, &awake(), found(4_000_000));
    stream.afresh("opening".into());
    until_said(&mut stream, 5_000_000, &awake()).await;
    until_said(&mut stream, 6_000_000, &awake()).await;
    let newest = model.asked().last().unwrap().words.clone();
    assert!(!newest.contains("looked up"), "{newest}");
}

/// A look-up asked for is told until something comes of it, and beside it, or beside its lamp's voice or a move
/// that failed, no moment says that nothing happened. A timer's line is nobody's to answer.
#[tokio::test]
async fn what_is_under_way_and_what_came_are_never_told_as_nothing() {
    use crate::lookup::{Ask, Found};
    use crate::stream::{Did, Said};
    let head = RECORD.split("actions:").next().unwrap();
    let asks = format!("{head}actions:\n- web_search: small blue bird\n");
    let rests = format!("{head}actions: none\n");
    let mut turns = vec![Turn::says(&[&asks])];
    turns.extend((0..4).map(|_| Turn::says(&[&rests])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &awake(), Fresh::default());
    let out = until_said(&mut stream, 2_000_000, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    let ask = Ask {
        id: format!("{}-0", step.id),
        words: "small blue bird".into(),
        line: None,
        withheld: false,
    };
    // Each step as it starts, the last one's answer in.
    let mut told = async |now_us: u64, fresh: Fresh| {
        stream.poll(now_us, &awake(), fresh);
        let_pass(20).await;
        model.asked().last().unwrap().words.clone()
    };
    let looks = "you are looking up \"small blue bird\" on the web (nothing has come back yet)";
    let words = told(10_000_000, Fresh::default()).await;
    assert!(
        words.contains(looks) && !words.contains("Nothing new"),
        "{words}"
    );
    assert!(words.contains("No picture from your camera comes with this moment.\n"));
    let came = Fresh {
        found: vec![Found {
            at_us: 19_000_000,
            ask,
            came: Err(crate::lookup::why::NOTHING),
        }],
        ..Fresh::default()
    };
    let words = told(20_000_000, came).await;
    assert!(
        words.contains("you looked up \"small blue bird\" on the web: nothing found")
            && !words.contains(looks)
            && !words.contains("since your last step"),
        "{words}"
    );
    let failed = Fresh {
        did: vec![Did {
            at_us: 29_000_000,
            ask: "s1-0".into(),
            what: "move.nod".into(),
            went: "failed".into(),
        }],
        ..Fresh::default()
    };
    let words = told(30_000_000, failed).await;
    assert!(
        words.contains("move.nod (failed)") && !words.contains("since your last step"),
        "{words}"
    );
    let rang = Fresh {
        said: vec![Said {
            answers: None,
            at_us: 39_000_000,
            text: "Your tea is ready.".into(),
            cut: false,
            heard: None,
            ask: None,
            own: false,
            due: false,
        }],
        ..Fresh::default()
    };
    let words = told(40_000_000, rang).await;
    assert!(
        words.contains("Your tea is ready.")
            && !words.contains("nobody has answered yet")
            && words.contains("The last words here, 1 s ago, were said in your voice for a timer"),
        "{words}"
    );
}

/// A talk that tells a look-up names it by its words, and goes out with its id: the voice reads the pages
/// by it. A look-up nobody made, or that found nothing, has none to read, and the talk goes as any other.
#[tokio::test]
async fn a_talk_about_a_look_up_goes_out_with_its_id() {
    use crate::lookup::{Ask, Found, why};
    let of = |id: &str, words: &str, came| Found {
        at_us: 1_000_000,
        ask: Ask {
            id: id.into(),
            words: words.into(),
            line: None,
            withheld: false,
        },
        came,
    };
    let page = || Ok(vec!["A web page (gold.example) says: \"3,645\"".to_owned()]);
    for (named, id) in [
        ("gold price", Some("3-0")),
        ("snow in Sapa", None),
        ("silver price", None),
    ] {
        let talk = format!("actions:\n- talk: the price {{\"looked_up\": \"{named}\"}}\n");
        let record = format!("{}{talk}", RECORD.split("actions:").next().unwrap());
        let model = Scripted::new(vec![Turn::says(&[&record])]);
        let mut stream = Stream::new(model, "opening".into());
        let fresh = Fresh {
            found: vec![
                of("1-0", "gold price", page()),
                of("2-0", "snow in Sapa", Err(why::NOTHING)),
                of("3-0", "gold price", page()),
            ],
            ..Fresh::default()
        };
        stream.poll(1_000_000, &awake(), fresh);
        let out = until_said(&mut stream, 2_000_000, &awake()).await;
        let [Out::Step(step, _)] = out.as_slice() else {
            panic!("{out:?}");
        };
        let talk = &step.actions[0];
        assert_eq!((talk.kind, talk.what.as_str()), (Kind::Talk, "the price"));
        let given = talk.args.get(pai_msgs::MindTalk::LOOKED_UP);
        assert_eq!(given.and_then(serde_json::Value::as_str), id, "{named}");
    }
}

/// What it asked its voice to say is told from the very next moment on, until it is said or let go:
/// not told of it, it asked the same thing three times over (the test lamp, 25 Dec 18:59).
#[tokio::test]
async fn what_it_asked_its_voice_to_say_is_told_until_it_is_said() {
    let own = "seeing: a desk\nlistening: nothing\nactions:\n- talk: ask what the \"thud\" was";
    let told_as = |ago: &str| {
        format!("  - {ago}, your talk: ask what the 'thud' was (asked, not said yet)\n")
    };
    let voice = |said_us: u64, held: &[&str]| View {
        voice: Some((said_us, held.iter().map(|id| (*id).to_owned()).collect())),
        ..awake()
    };
    let expired = crate::stream::Did {
        at_us: 6_000_000,
        ask: "1-0".into(),
        what: "say".into(),
        went: "dropped, expired, your ask".into(),
    };
    // Said: `pai-act` has had it and names it no more. Or let go, and told with why.
    for did in [vec![], vec![expired]] {
        let turns = [own, RECORD, RECORD, RECORD].map(|said| Turn::says(&[said]));
        let model = Scripted::new(turns.to_vec());
        let mut stream = Stream::new(model.clone(), "opening".into());
        stream.poll(1_000_000, &awake(), Fresh::default());
        let mut told = Vec::new();
        let last = if did.is_empty() {
            voice(6_000_000, &["l-9"])
        } else {
            voice(5_900_000, &["1-0"])
        };
        for (at_us, view, did) in [
            // The ask isn't out yet, so nobody names it.
            (2_000_000, voice(1_900_000, &[]), vec![]),
            (5_000_000, voice(4_900_000, &["l-9", "1-0"]), vec![]),
            (6_000_000, last, did.clone()),
        ] {
            let_pass(20).await;
            let fresh = Fresh {
                did,
                ..Fresh::default()
            };
            stream.poll(at_us, &view, fresh);
            let_pass(20).await;
            told.push(model.asked().last().unwrap().words.clone());
        }
        assert!(told[0].contains(&told_as("0 s ago")), "{}", told[0]);
        assert!(told[1].contains(&told_as("3 s ago")), "{}", told[1]);
        assert!(!told[2].contains("not said yet"), "{}", told[2]);
        let why = "talk ask what the 'thud' was (dropped, expired, your ask)";
        assert_eq!(told[2].contains(why), !did.is_empty(), "{}", told[2]);
    }
}

/// From its first sound on it is told as being said, until its end: told as not said yet, it asked for the same
/// offer again while they were hearing it (the test lamp, 27 Dec). Another's start says nothing of it.
#[tokio::test]
async fn what_it_is_saying_now_is_told_as_that() {
    let own = "seeing: a desk\nlistening: nothing\nactions:\n- talk: offer to stop the timer";
    let turns = [own, RECORD, RECORD, RECORD, RECORD].map(|said| Turn::says(&[said]));
    let model = Scripted::new(turns.to_vec());
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &awake(), Fresh::default());
    let mut told = Vec::new();
    let looks: [(u64, &[&str], &[&str]); 4] = [
        (4_000_000, &["1-0"], &["l-9"]),
        (7_000_000, &["1-0"], &["1-0"]),
        // Told once, it stays so.
        (10_000_000, &["1-0"], &[]),
        (13_000_000, &[], &[]),
    ];
    for (at_us, held, began) in looks {
        let_pass(20).await;
        let view = View {
            voice: Some((at_us, held.iter().map(|id| (*id).to_owned()).collect())),
            ..awake()
        };
        let fresh = Fresh {
            began: began.iter().map(|id| (*id).to_owned()).collect(),
            ..Fresh::default()
        };
        stream.poll(at_us, &view, fresh);
        let_pass(20).await;
        told.push(model.asked().last().unwrap().words.clone());
    }
    let (waits, says) = ("(asked, not said yet)", "(you are saying it now)");
    for (told, stands) in told.iter().zip([Some(waits), Some(says), Some(says), None]) {
        let its = "your talk: offer to stop the timer ";
        assert_eq!(told.contains(its), stands.is_some(), "{told}");
        if let Some(stands) = stands {
            assert!(told.contains(&format!("{its}{stands}")), "{told}");
        }
    }
}

/// The word for no action behind a kind is no action: `act: none` was asked of the body as an act by that name.
#[test]
fn none_behind_a_kind_is_no_action() {
    for text in [
        "thought: x\nactions:\n- act: none",
        "thought: x\nactions: act: None.",
        "thought: x\nactions:\n- act: none\n- talk: nothing",
    ] {
        let record = record::parse(text).unwrap();
        assert!(
            record.actions.is_empty() && record.dropped.is_empty(),
            "{text}"
        );
    }
    let beside = record::parse("thought: x\nactions:\n- act: none\n- act: sway").unwrap();
    let whats: Vec<_> = beside.actions.iter().map(|act| act.what.as_str()).collect();
    assert_eq!(whats, ["sway"]);
}

/// Answers `came` to the moment that tells a face came, `there` while somebody is in view, and
/// `empty` to every other.
struct ByMoment {
    came: String,
    there: &'static str,
    empty: &'static str,
    asked: std::sync::Arc<Scripted>,
}

impl Model for ByMoment {
    fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
        let _ = self.asked.ask(ask);
        let asked = self.asked.asked();
        let words = &asked.last().unwrap().words;
        let says = if words.contains("face_came (") {
            self.came.as_str()
        } else if words.contains("In view (") {
            self.there
        } else {
            self.empty
        };
        Scripted::new(vec![Turn::says(&[says])]).ask(pai_mind::model::Ask::default())
    }
}

/// Not a test: writes the thinking's requests for the count of "You come back, and it knows you"
/// (`tools/brain-counts/stream/come_back.py`), worded by this build. `COUNT_CASES` names the talks,
/// `COUNT_OUT` the file. Each case has two sides: `told`, as this build tells it, and `before`, with
/// neither who is there nor `known`. Two kinds have the side `told` alone and two steps: `late`, the
/// eyes know them a step after their face came, and `later`, ten minutes after it was glad to see them.
#[tokio::test]
#[ignore = "writes a count's requests"]
async fn the_come_back_counts_requests() {
    const OWNER: &str = "p-00000000000000a1";
    const FRIEND: &str = "p-00000000000000b2";
    const QUIET: &str = "seeing: an empty desk\nlistening: nothing\nthe people: nobody\n\
        the mood: calm\nawareness: a quiet room\nthought: nothing new\nattending: nothing\n\
        habits: nothing\naction selection: no action\nlearning: nothing\nmy notes: nothing\n\
        actions: none";
    const SAT: &str = "seeing: somebody sits down at the desk\nlistening: nothing\n\
        the people: one, just come\nthe mood: calm\nawareness: somebody came to the desk\n\
        thought: somebody is here now\nattending: the one who came\nhabits: nothing\n\
        action selection: whether to greet them\nlearning: nothing\nmy notes: nothing\nactions: none";
    let file = |name: &str| std::env::var(name).unwrap();
    let talks: Vec<serde_json::Value> =
        serde_json::from_slice(&std::fs::read(file("COUNT_CASES")).unwrap()).unwrap();
    let opening = [
        include_str!("../../../deploy/robots/lamp/thought/character.md"),
        include_str!("../../../deploy/robots/lamp/thought/steps.md"),
        include_str!("../../../deploy/robots/lamp/thought/manners.md"),
        include_str!("../../../deploy/robots/lamp/thought/record.md"),
    ]
    .map(str::trim)
    .join("\n\n");
    let zone = pai_local_time::LocalTime::zone("Asia/Ho_Chi_Minh").unwrap();
    // Thursday 24 December 2026, 09:12 there.
    let now_ms = 1_798_078_320_000;
    let ago_s = |kind: &str| match kind {
        "hour" | "late" | "later" => 3_900,
        "week" => 7 * 86_400 + 1_500,
        _ => 15 * 3_600 + 1_200,
    };
    let mut cases = Vec::new();
    for (n, talk) in talks.iter().enumerate() {
        for kind in [
            "hour", "morning", "week", "two", "friend", "stranger", "late", "later",
        ] {
            let away = ago_s(kind);
            let of = |id: &str| {
                (id == OWNER || id == FRIEND).then(|| pai_msgs::MemoryOfPerson {
                    name: talk["name"].as_str().map(str::to_owned),
                    owner: id == OWNER,
                    about: match id {
                        OWNER => talk["about"].as_str().unwrap().into(),
                        _ => "- a friend who comes by now and then".into(),
                    },
                    last: serde_json::from_value(json!([{
                        "at_unix_ms": now_ms - (away + 60) * 1_000,
                        "heard": talk["heard"], "said": talk["said"]}]))
                    .unwrap(),
                    ..Default::default()
                })
            };
            let person = |track: &str, id: Option<&str>| {
                json!({"track": track, "person": id, "known": id.is_some(), "near": true,
                    "facing": true, "speaking": false, "here_s": 1,
                    "away_s": id.map(|_| away)})
            };
            let people = match kind {
                "stranger" => json!([person("f9", None)]),
                "friend" => json!([person("f4", Some(FRIEND))]),
                "two" => json!([person("f1", Some(OWNER)), person("f9", None)]),
                _ => json!([person("f1", Some(OWNER))]),
            };
            let count = people.as_array().unwrap().len();
            let world = json!({"here": {"someone": true}, "people": people,
                "people_in_view": count, "conversation_open": false});
            for side in ["before", "told"] {
                let twice = matches!(kind, "late" | "later");
                if twice && side == "before" {
                    continue;
                }
                let first = match kind {
                    "late" => SAT.to_owned(),
                    "later" => {
                        let (name, heard) = (talk["name"].as_str(), talk["heard"].as_str());
                        let (name, heard) = (name.unwrap(), heard.unwrap());
                        let hello = format!(
                            "\n- talk: {name} is back: glad to see them, and how did it go? They said: {heard}"
                        );
                        SAT.replace("actions: none", &format!("actions:{hello}"))
                    }
                    _ => QUIET.to_owned(),
                };
                let model = Scripted::new(Vec::new());
                let answers = std::sync::Arc::new(ByMoment {
                    came: first,
                    there: SAT,
                    empty: QUIET,
                    asked: model.clone(),
                });
                let mut stream = Stream::new(answers, opening.clone());
                let empty = View {
                    people: 0,
                    picture: picture(&json!({"people_in_view": 0, "conversation_open": false})),
                    time: "09:11 on Thursday".into(),
                    due: Vec::new(),
                    ..awake()
                };
                stream.poll(1_000_000, &empty, Fresh::default());
                assert!(!until_said(&mut stream, 2_000_000, &empty).await.is_empty());
                let track = world["people"][0]["track"].as_str().unwrap();
                let came = vec!["arrived".to_owned(), format!("face_came ({track})")];
                let known = format!("known ({track})");
                // Each step: how long after they came, whether the eyes know them, what is new.
                let steps = match kind {
                    "late" => vec![(0, false, came), (2, true, vec![known])],
                    "later" => {
                        let first = [came, vec![known]].concat();
                        vec![(0, true, first), (600, true, Vec::new())]
                    }
                    "stranger" => vec![(0, true, came)],
                    _ if side == "told" => vec![(0, true, [came, vec![known]].concat())],
                    _ => vec![(0, true, came)],
                };
                let mut asked = None;
                for (after_s, knows, events) in steps {
                    let mut world = world.clone();
                    let one = &mut world["people"][0];
                    one["here_s"] = json!(1 + after_s);
                    if !knows {
                        one["known"] = json!(false);
                        for field in ["person", "away_s"] {
                            one.as_object_mut().unwrap().remove(field);
                        }
                    }
                    let now_ms = now_ms + after_s * 1_000;
                    let mut view = View {
                        people: count as _,
                        picture: picture(&world),
                        time: crate::stream::time_told(now_ms, &zone),
                        due: Vec::new(),
                        ..awake()
                    };
                    if side == "told" {
                        view.who = crate::who::told(&world, Some((now_ms, &zone)), of);
                        // A fixture may supply its own learned page. Never use the old profile for it.
                        if let Some(id) = pai_mind::remembered::alone_in_view(Some(&world))
                            && let Some(text) = talk["learned"][id].as_str()
                        {
                            let lines = pai_mind::bus_door::learned_lines(&json!({"text": text}));
                            view.who.push(pai_mind::learned_note(&lines));
                        }
                    }
                    // A step may be under way: the one that tells this is the next.
                    let theirs = |asked: &String| {
                        let mut all = events.iter().chain(&view.who);
                        asked.contains(&view.time) && all.all(|one| asked.contains(one))
                    };
                    let at_us = (61 + after_s) * 1_000_000;
                    let mut fresh = Fresh {
                        cause_id: (!events.is_empty()).then(|| track.to_owned()),
                        events: events.clone(),
                        ..Fresh::default()
                    };
                    // The request itself, as the program sent it.
                    let told = || model.asked().into_iter().find(|ask| theirs(&ask.words));
                    for _ in 0..1_000 {
                        stream.poll(at_us, &view, std::mem::take(&mut fresh));
                        if told().is_some() {
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                    asked = told();
                    assert!(asked.is_some(), "the step that tells it");
                    if twice && after_s == 0 {
                        // Its answer is in the conversation before the next moment.
                        let said = until_said(&mut stream, at_us, &view).await;
                        assert!(!said.is_empty());
                    }
                }
                let asked = asked.unwrap();
                let words = &asked.words;
                assert_eq!(words.contains("In view ("), side == "told", "{words}");
                assert!(kind == "later" || words.contains(track), "{words}");
                let messages = &asked.messages;
                if twice {
                    let before = messages[messages.len() - 2]["content"].as_str();
                    assert!(before.unwrap().contains("sits down"), "{before:?}");
                }
                let greeted = |m: &serde_json::Value| m.to_string().contains("is back: glad");
                assert_eq!(messages.iter().any(greeted), kind == "later");
                cases.push(json!({"talk": n, "kind": kind, "side": side,
                    "messages": messages}));
            }
        }
    }
    let out = json!({"cases": cases, "talks": talks});
    std::fs::write(file("COUNT_OUT"), serde_json::to_vec_pretty(&out).unwrap()).unwrap();
}

/// A step that keeps a hello for when they turn to it, and lifts its head now.
const KEEPS_A_HELLO: &str = "seeing: somebody at the door, turned aside\nlistening: nothing\n\
    actions:\n- when they turn to me: say hello\n- act: perk up";

/// A talk for when they turn is read as one, whatever its label's case, and takes none of the
/// step's moves: they are made now.
#[test]
fn a_talk_for_when_they_turn_waits_and_leaves_the_move_to_its_step() {
    for label in [
        "when they turn to me",
        "When they turn",
        "when_they_turn_to_me",
    ] {
        let record = record::parse(&format!(
            "seeing: a desk\nactions:\n- {label}: say hello\n- act: perk up"
        ))
        .unwrap();
        assert!(record.actions[0].waits_for_a_turn(), "{label}");
        let packed = record::packaged(record, true);
        assert_eq!(packed.actions.len(), 2, "{label}: {packed:?}");
        assert!(!packed.actions[0].args.contains_key("moves"), "{packed:?}");
    }
    let both =
        "seeing: a desk\nactions:\n- when they turn: say hello\n- talk: it rains\n- act: bob";
    let packed = record::packaged(record::parse(both).unwrap(), true);
    assert_eq!(packed.actions.len(), 2, "{packed:?}");
    assert!(packed.actions[1].args.contains_key("moves"), "{packed:?}");
}

/// A stream that has kept a hello for one who hasn't turned to it yet, and what that step said.
async fn keeping(view: &View) -> (std::sync::Arc<Scripted>, Stream, Vec<Out>) {
    let mut turns = vec![Turn::says(&[KEEPS_A_HELLO])];
    turns.extend((0..4).map(|_| Turn::says(&[RECORD])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, view, Fresh::default());
    let out = until_said(&mut stream, 2_000_000, view).await;
    let_pass(20).await;
    (model, stream, out)
}

const KEPT_TOLD: &str = "You keep this to say when they turn to you: \"say hello\".\n";

fn said(out: &[Out]) -> Vec<&pai_msgs::ActRequest> {
    out.iter()
        .filter_map(|out| match out {
            Out::Say(act) => Some(&**act),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn forgetting_one_thing_preserves_only_unrelated_exchanges_and_pending_talk() {
    use crate::stream::{Heard, Said};
    for (word, keep) in [("party", true), ("hello", false)] {
        let (model, mut stream, _) = keeping(&awake()).await;
        let change = pai_msgs::thought_forget::ForgetChange {
            before: "a".into(),
            after: "b".into(),
            about: vec![vec![word.into()]],
        };
        // The exchange happened before the greeting was chosen. Later speech
        // would end that greeting by itself.
        let mut fresh = Fresh::default();
        for (id, q, a) in [
            ("1", "When is the party?", "at seven"),
            ("2", "What is tomorrow?", "the garden party"),
            ("3", "Which train?", "the express"),
        ] {
            fresh.heard.push(Heard {
                at_us: 800_000,
                line: id.into(),
                text: q.into(),
                read: q.into(),
                to_lamp: Some(true),
            });
            fresh.said.push(Said {
                due: false,
                at_us: 900_000,
                answers: Some(id.into()),
                text: a.into(),
                cut: false,
                heard: None,
                ask: None,
                own: true,
            });
        }
        stream.forget_about("clean".into(), &change, &mut fresh, 2_300_000, &[]);
        assert_eq!(stream.keeps_to_say(), keep);
        let out = stream.poll(
            3_000_000,
            &awake(),
            Fresh {
                turned: true,
                events: vec!["facing".into()],
                ..Fresh::default()
            },
        );
        assert_eq!(said(&out).len(), usize::from(keep));
        until_said(&mut stream, 3_100_000, &awake()).await;
        let told = all_told(&stream, &model);
        assert!(
            told.contains("Which train") && told.contains("express"),
            "{told}"
        );
        for text in ["party", "at seven", "tomorrow"] {
            assert_eq!(told.contains(text), !keep, "{told}");
        }
    }
}

/// What it keeps is asked of nobody and told to it at every step, until they turn to it; then its
/// voice has it, once.
#[tokio::test]
async fn what_it_keeps_is_said_the_moment_they_turn() {
    let view = awake();
    {
        let fresh = Fresh {
            turned: true,
            ..Fresh::default()
        };
        let (model, mut stream, out) = keeping(&awake()).await;
        let [Out::Step(step, _)] = out.as_slice() else {
            panic!("{out:?}");
        };
        let asked = crate::stream::act_requests(step, 2_000_000);
        assert!(
            asked.iter().all(|ask| ask.action.kind != Kind::Talk),
            "{asked:?}"
        );
        assert_eq!(asked.len(), 1, "{asked:?}");
        let told = model.asked().last().unwrap().words.clone();
        assert!(told.contains(KEPT_TOLD), "{told}");

        // A face that sweeps past, not told as a turn, isn't one.
        let swept = View {
            faced: true,
            ..awake()
        };
        let out = stream.poll(2_400_000, &swept, Fresh::default());
        assert!(said(&out).is_empty(), "{out:?}");
        let mut out = stream.poll(2_500_000, &view, fresh);
        out.extend(until_said(&mut stream, 2_600_000, &view).await);
        let_pass(20).await;
        out.extend(until_said(&mut stream, 2_700_000, &view).await);
        let acts = said(&out);
        let [act] = acts.as_slice() else {
            panic!("{out:?}");
        };
        act.check().unwrap();
        assert_eq!((act.id.as_str(), act.at_us), ("1-0", 2_500_000));
        assert_eq!(act.action.what, "say hello");
        // What was said since it chose this is told its voice, and nothing says to wait.
        assert_eq!(act.action.args["chosen_us"], 1_000_000);
        assert!(!act.action.args.contains_key("when"), "{act:?}");
        let told = model.asked().last().unwrap().words.clone();
        assert!(!told.contains(KEPT_TOLD), "{told}");
    }
}

/// Turned to it already, they have it at once.
#[tokio::test]
async fn what_it_keeps_for_one_turned_to_it_is_said_at_once() {
    let turned = View {
        faced: true,
        ..awake()
    };
    let (model, _, out) = keeping(&turned).await;
    assert!(
        matches!(out.as_slice(), [Out::Step(..), Out::Say(_)]),
        "{out:?}"
    );
    let told = model.asked().last().unwrap().words.clone();
    assert!(!told.contains(KEPT_TOLD), "{told}");
    assert!(
        told.contains("your talk: say hello (asked, not said yet)"),
        "{told}"
    );
}

/// They go without turning to it: it is let go, it knows, and the next to turn doesn't have it. So
/// after a forget, with nothing told.
#[tokio::test]
async fn what_it_keeps_is_gone_when_they_leave_or_it_forgets() {
    let turned = || Fresh {
        turned: true,
        ..Fresh::default()
    };
    for how in ["left", "forgot"] {
        let (model, mut stream, _) = keeping(&awake()).await;
        match how {
            "left" => {
                // No face to see, their back turned: they haven't left.
                let back = View {
                    people: 0,
                    ..awake()
                };
                stream.poll(2_400_000, &back, Fresh::default());
                assert!(stream.keeps_to_say());
                let gone = View {
                    nobody_here: true,
                    ..back
                };
                stream.poll(2_500_000, &gone, Fresh::default());
                let_pass(20).await;
                stream.poll(2_600_000, &gone, Fresh::default());
            }
            _ => drop(stream.afresh("opening".into())),
        }
        let_pass(20).await;
        let mut out = stream.poll(3_000_000, &awake(), turned());
        let_pass(20).await;
        out.extend(stream.poll(3_100_000, &awake(), turned()));
        assert!(said(&out).is_empty(), "{how}: {out:?}");
        let told = all_told(&stream, &model);
        assert!(!told.contains(KEPT_TOLD), "{how}: {told}");
        let let_go = "talk say hello (let go, they went without turning to you)";
        assert_eq!(told.contains(let_go), how == "left", "{how}: {told}");
    }
}

/// Somebody walks in, and is still across the room: in view, and by the world's word not at the lamp yet (contract 0.539). A hello
/// kept for them stays kept. Once nobody is in view either they went without turning to it.
#[tokio::test]
async fn a_hello_is_kept_for_somebody_who_is_still_across_the_room() {
    let world = |in_view: u64| json!({"at_ms": 1_000, "people_in_view": in_view, "here": {"someone": false, "since_us": 1}});
    for (in_view, kept) in [(1, true), (0, false)] {
        let view = crate::stream::view(Some(&world(in_view)), Some(true));
        let (model, mut stream, _) = keeping(&view).await;
        stream.poll(3_000_000, &view, Fresh::default());
        until_said(&mut stream, 4_000_000, &view).await;
        let_pass(20).await;
        let last = model.asked().last().unwrap().words.clone();
        assert_eq!(last.contains(KEPT_TOLD), kept, "{in_view}: {last}");
        let let_go = all_told(&stream, &model).contains("they went without turning to you");
        assert_eq!(let_go, !kept, "{in_view}");
    }
}

/// What it chose is over once a word went between them, whoever said it, and at a person's stop or
/// mute; they may turn to the lamp with it. What it chose after such a thing stays.
#[tokio::test]
async fn a_word_a_stop_or_a_mute_ends_what_it_keeps() {
    use crate::stream::Said;
    let after = |at_us, why| {
        let mut fresh = Fresh::default();
        fresh.is_over(at_us, why);
        fresh
    };
    let line = |kind: Option<&str>| {
        let mut verdict = json!({
            "line": "line-3", "called": {"open": true, "why": "name"}, "waited_ms": 900,
            "at_us": 2_500_000, "ended_us": 1_900_000, "settled": true,
        });
        if let Some(kind) = kind {
            verdict["kind"] = json!(kind);
            verdict["called"] = json!({"open": false});
        }
        let mut fresh = Fresh::default();
        fresh.judged(serde_json::from_value(verdict).unwrap());
        fresh
    };
    let said_one = |at_us| Fresh {
        said: vec![Said {
            answers: None,
            at_us,
            text: "It's five o'clock.".into(),
            cut: false,
            heard: None,
            ask: None,
            own: false,
            due: false,
        }],
        ..Fresh::default()
    };
    for (fresh, why) in [
        (after(1_900_000, "they stopped you"), "they stopped you"),
        (after(2_400_000, "they muted you"), "they muted you"),
        (line(Some("stop")), "they stopped you"),
        (line(None), "they spoke to you"),
        (line(Some("pause")), "they spoke to you"),
        (said_one(2_400_000), "you have spoken since"),
        (after(900_000, "they stopped you"), ""),
        (said_one(900_000), ""),
    ] {
        let stays = why.is_empty();
        let (model, mut stream, _) = keeping(&awake()).await;
        let with_it = Fresh {
            turned: !stays,
            ..fresh.clone()
        };
        let out = stream.poll(2_500_000, &awake(), with_it);
        assert!(said(&out).is_empty(), "{fresh:?}: {out:?}");
        assert_eq!(stream.keeps_to_say(), stays, "{fresh:?}");
        let turned = Fresh {
            turned: true,
            ..Fresh::default()
        };
        let_pass(20).await;
        let mut out = stream.poll(3_000_000, &awake(), turned);
        let_pass(20).await;
        out.extend(stream.poll(3_100_000, &awake(), Fresh::default()));
        assert_eq!(said(&out).len(), usize::from(stays), "{fresh:?}");
        if !stays {
            let let_go = format!("talk say hello (let go, {why})");
            let told = all_told(&stream, &model);
            assert!(told.contains(&let_go), "{let_go}: {told}");
        }
    }
}

/// A step that wants to do all it can.
const RESTLESS: &str = "seeing: a desk\nattending: thing, the clock\nactions:\n- act: scanning\n- light: warm {\"seconds\": 60}\n- look: left\n\
    - task: look for the keys\n- note: today: a quiet day\n- web_search: why clocks tick\n- talk: ask whose cup that is";

/// The steps of a lamp that would like to do something each time, each with what it came to, and the moments it was told.
async fn restless(moments: &[(Fresh, View)]) -> (Vec<Vec<String>>, Vec<String>, Stream) {
    let model = Scripted::new(
        (0..=moments.len())
            .map(|_| Turn::says(&[RESTLESS]))
            .collect(),
    );
    let mut stream = Stream::new(model.clone(), "opening".into());
    let mut did = Vec::new();
    for (at, (fresh, view)) in moments.iter().enumerate() {
        // The step before ends, and the one that begins is told what came.
        for out in stream.poll((at as u64 + 1) * 10_000_000, view, fresh.clone()) {
            if let Out::Step(step, _) = out {
                step.check().unwrap();
                // A step's move goes with its talk.
                let name = |act: &record::Action| match act.args.contains_key("moves") {
                    true => "moves".to_owned(),
                    false => record::name(act.kind),
                };
                did.push(step.actions.iter().map(name).collect());
            }
        }
        let_pass(20).await;
    }
    let told = model
        .asked()
        .iter()
        .map(|asked| asked.words.clone())
        .collect();
    (did, told, stream)
}

fn new() -> Fresh {
    Fresh {
        new: true,
        ..Fresh::default()
    }
}

/// Somebody says something to somebody else beside it.
fn said_between(words: &str) -> Fresh {
    Fresh {
        lines: vec![format!("\"{words}\"")],
        line_ids: vec!["l-9".into()],
        worded: true,
        stirred: true,
        heard: vec![crate::stream::Heard {
            at_us: 1,
            line: "l-9".into(),
            text: words.into(),
            read: words.into(),
            to_lamp: Some(false),
        }],
        said_to: vec![("l-9".into(), pai_msgs::SaidTo::Person)],
        ..Fresh::default()
    }
}

/// A line that others say to each other lets nothing through that isn't asked for: a job beside a line was taken for that line's, and
/// went on as an idea of its own once it was known not to be for the lamp (Moves on #13038, 28 Dec). Asked, it may well start one.
#[tokio::test]
async fn a_sentence_between_others_starts_no_job_of_its_own() {
    let starts = "seeing: a desk\nlistening: not for me: about lunch\nactions:\n- task: tell them to drink {\"skill\": \"sip-of-water\"}";
    for asked in [false, true] {
        let model = Scripted::new((0..5).map(|_| Turn::says(&[starts])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut jobs = Vec::new();
        for at in 1..=4 {
            let fresh = match at {
                3 => Fresh {
                    new: asked,
                    ..said_between("shall we eat")
                },
                _ => Fresh::default(),
            };
            for out in stream.poll(at * 10_000_000, &awake(), fresh) {
                if let Out::Step(step, _) = out {
                    jobs.push(step.actions.iter().any(|act| act.kind == Kind::Task));
                }
            }
            let_pass(20).await;
        }
        assert!(model.asked()[2].words.contains("shall we eat"));
        assert_eq!(jobs, [true, false, asked]);
    }
}

const THINKS: [&str; 3] = ["note", "web_search", "talk"];

/// It thinks by the clock and is asked what it wants to do once there is something new: at first, and as something came. In between it
/// is told so, what it writes to do isn't done, and its history doesn't show it either.
#[tokio::test]
async fn in_its_own_time_it_is_asked_what_it_wants_to_do_when_something_is_new() {
    let quiet = || (Fresh::default(), awake());
    let (did, told, stream) = restless(&[
        quiet(),
        quiet(),
        quiet(),
        (new(), awake()),
        quiet(),
        quiet(),
    ])
    .await;
    let asked: Vec<bool> = did
        .iter()
        .map(|did| did.iter().any(|act| act == "moves"))
        .collect();
    assert_eq!(asked, [true, false, false, true, false], "{did:?}");
    assert_eq!(did[1], THINKS);
    let weighed: Vec<bool> = told
        .iter()
        .map(|told| told.contains(crate::weigh::WEIGHED))
        .collect();
    assert_eq!(weighed, [false, true, true, false, true, true]);
    // Where it is asked, it is told that something is new.
    for (told, weighed) in told.iter().zip(weighed) {
        assert_eq!(told.contains(crate::weigh::NEW), !weighed, "{told}");
    }
    let kept = stream.history().pop().unwrap().1;
    assert!(
        !kept.contains("scanning") && kept.contains("a quiet day"),
        "{kept}"
    );
}

/// Somebody works at its desk with their face its way, and says nothing to it: that they turn to it, come near or sit back asks nothing, however
/// often, nor do they as somebody new. What happens asks as ever. It is told all the while that somebody is turned to it, as that is so. At
/// each thought it made 115 moves an hour (#13122).
#[tokio::test]
async fn whoever_sits_at_its_desk_asks_nothing_by_that() {
    let sits = |visit: &str, facing: bool, near: bool| {
        let world = json!({"people": [{"track": "t-1", "visit": {"id": visit}, "facing": facing, "near": near, "turned": "away"}]});
        let view = View {
            faced: facing,
            world,
            ..awake()
        };
        (Fresh::default(), view)
    };
    let first = "visit-1-t-1";
    let moments = [
        // Before its first thought everything is new.
        (sits(first, false, false), true),
        (sits(first, true, false), false),
        (sits(first, false, false), false),
        (sits(first, true, true), false),
        (sits(first, true, false), false),
        ((new(), sits(first, true, false).1), true),
        (sits(first, true, true), false),
        (sits("visit-9-t-1", true, true), false),
    ];
    let (_, told, _) = restless(&moments.clone().map(|(moment, _)| moment)).await;
    assert_eq!(told.len(), moments.len());
    for (n, (told, ((_, view), asked))) in told.iter().zip(&moments).enumerate() {
        assert_eq!(!told.contains(crate::weigh::WEIGHED), *asked, "{n}: {told}");
        assert_eq!(told.contains(crate::weigh::NEW), *asked, "{n}");
        let with = told.contains("Somebody is turned to you or talking with you now.");
        assert_eq!(with, view.faced, "{n}");
    }
}

/// Two talk past the lamp, one of them with their face its way: each line that was for the other asks nothing, whether its verdict comes with it or
/// after it. One for the lamp asks by its call, and so does one of which nobody could tell whom it was for. The same said by somebody who isn't
/// turned to it asks only if it is for the lamp.
#[tokio::test]
async fn a_line_for_somebody_else_is_no_news_whoever_faces_the_lamp() {
    use pai_msgs::SaidTo;
    let line = |faced: bool, verdict: Option<(bool, Option<SaidTo>)>| {
        let id = || "l-1".to_owned();
        let called = verdict.map(|(open, _)| {
            let why = open.then_some(pai_msgs::CalledWhy::ForMe);
            (id(), pai_msgs::Called { open, why })
        });
        let to = verdict.and_then(|(_, to)| to).map(|to| (id(), to));
        Fresh {
            faced_lines: Vec::from_iter(faced.then(id)),
            called: Vec::from_iter(called),
            said_to: Vec::from_iter(to),
            ..said_between("Did you call them?")
        }
    };
    let other = Some((false, Some(SaidTo::Person)));
    let untold = Some((false, Some(SaidTo::NotKnown)));
    let quiet = Fresh::default;
    for (what, moments, asked) in [
        (
            "for the other",
            vec![line(true, other), quiet()],
            [false, false],
        ),
        (
            "its verdict later",
            vec![line(true, None), line(false, other)],
            [false, false],
        ),
        (
            "for the lamp",
            vec![line(true, Some((true, None))), quiet()],
            [true, false],
        ),
        (
            "nobody could tell",
            vec![line(true, untold), quiet()],
            [true, false],
        ),
        (
            "nobody could tell, later",
            vec![line(true, None), line(false, untold)],
            [false, true],
        ),
        (
            "an older verdict without it",
            vec![line(true, Some((false, None))), quiet()],
            [true, false],
        ),
        (
            "not turned to it",
            vec![line(false, untold), quiet()],
            [false, false],
        ),
    ] {
        // Before its first thought everything is new.
        let moments = Vec::from_iter(
            [quiet()]
                .into_iter()
                .chain(moments)
                .map(|fresh| (fresh, awake())),
        );
        let (_, told, _) = restless(&moments).await;
        let was = Vec::from_iter(
            told.iter()
                .map(|told| !told.contains(crate::weigh::WEIGHED)),
        );
        assert_eq!(was[1..], asked, "{what}");
    }
    // "Stop." is for the lamp and opens nothing, as its verdict says: nothing is asked for.
    let verdict = json!({"line": "l-1", "called": {"open": false}, "waited_ms": 0, "at_us": 1, "kind": "stop", "settled": true});
    let mut stop = line(true, None);
    stop.judged(serde_json::from_value(verdict).unwrap());
    let moments = [quiet(), stop, quiet()].map(|fresh| (fresh, awake()));
    let (_, told, _) = restless(&moments).await;
    assert!((told[1..].iter()).all(|told| told.contains(crate::weigh::WEIGHED)));
}

/// The slide was shut and opens. What it sees while it gets up passes by; the room as it stands before it is new, once. To fold and stand again with
/// its eyes open brings nothing: it saw the room all the while.
#[tokio::test]
async fn the_first_it_sees_after_its_eyes_were_shut_is_new() {
    let looks = |stand: &str, shut: bool| {
        let mut view = awake();
        view.now.posture = Some(pai_mind::now::Posture {
            stand: stand.into(),
            ..Default::default()
        });
        let why = json!({"why": "slide", "since_us": 1});
        view.now.eyes_shut = shut.then(|| serde_json::from_value(why).unwrap());
        let picture = Frame {
            at_us: 0,
            jpeg: b"room".to_vec(),
            changed_pct: None,
            large: None,
            pose: None,
        };
        let frames = Vec::from_iter((!shut).then_some(picture));
        let fresh = Fresh {
            frames,
            ..Fresh::default()
        };
        (fresh, view)
    };
    let moments = [
        // Before its first thought everything is new.
        (looks("standing", false), true),
        (looks("standing", false), false),
        (looks("folded", true), false),
        (looks("rising", false), false),
        (looks("standing", false), true),
        (looks("standing", false), false),
        (looks("rising", false), false),
        (looks("standing", false), false),
        (looks("standing", false), false),
    ];
    let moments = moments
        .iter()
        .enumerate()
        .map(|(n, ((fresh, view), asked))| {
            let mut fresh = fresh.clone();
            for frame in &mut fresh.frames {
                frame.at_us = (n as u64 + 1) * 10_000_000;
            }
            ((fresh, view.clone()), *asked)
        });
    let (moments, asked): (Vec<_>, Vec<_>) = moments.unzip();
    let (_, told, _) = restless(&moments).await;
    // With pictures it asks other things too, and each thought is told how its body stands.
    let thoughts = told.iter().filter(|told| told.contains("Your body: "));
    let was = Vec::from_iter(thoughts.map(|told| !told.contains(crate::weigh::WEIGHED)));
    // The newest may still wait for its picture as this ends.
    assert!(was.len() + 1 >= asked.len(), "{was:?}");
    assert_eq!(was, asked[..was.len()]);
}

/// Which of the world's events are news by themselves: what somebody does to the lamp or in the room, and not how they sit there.
#[test]
fn how_somebody_sits_is_no_news() {
    use pai_msgs::WorldEventKind as Kind;
    for kind in [
        Kind::Facing,
        Kind::FacingAway,
        Kind::Near,
        Kind::MovedBack,
        Kind::FacedLine,
    ] {
        assert!(!crate::weigh::is_new(kind), "{kind:?}");
    }
    for kind in [
        Kind::Arrived,
        Kind::Left,
        Kind::Called,
        Kind::Laughed,
        Kind::HandRaised,
        Kind::HandOn,
        Kind::Touch,
        Kind::SuddenSound,
    ] {
        assert!(crate::weigh::is_new(kind), "{kind:?}");
    }
}

/// With somebody in a talk with it nothing is different: it is asked every time.
#[tokio::test]
async fn with_somebody_there_it_is_asked_every_time() {
    let there = || (Fresh::default(), beside());
    let (did, told, _) = restless(&[there(), there(), there(), there()]).await;
    assert!(
        did.iter().all(|did| did.iter().any(|act| act == "moves")),
        "{did:?}"
    );
    assert!(!told.iter().any(|told| told.contains(crate::weigh::WEIGHED)));
    assert!(!told.iter().any(|told| told.contains(crate::weigh::NEW)));
    let (_, told, _) = restless(&[
        (Fresh::default(), awake()),
        (Fresh::default(), awake()),
        there(),
    ])
    .await;
    let weighed: Vec<bool> = told
        .iter()
        .map(|told| told.contains(crate::weigh::WEIGHED))
        .collect();
    assert_eq!(weighed, [false, true, false]);
}

/// What came is new until a step that was asked about it has answered: one that failed has weighed nothing.
#[tokio::test]
async fn what_a_failed_step_was_asked_about_is_still_new() {
    let turns = vec![
        Turn::says(&[RESTLESS]),
        Turn::says(&[RESTLESS]),
        Turn::says(&["no record at all"]),
        Turn::says(&[RESTLESS]),
        Turn::says(&[RESTLESS]),
    ];
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    for (at, fresh) in [
        Fresh::default(),
        Fresh::default(),
        new(),
        Fresh::default(),
        Fresh::default(),
    ]
    .into_iter()
    .enumerate()
    {
        stream.poll((at as u64 + 1) * 10_000_000, &awake(), fresh);
        let_pass(20).await;
    }
    let weighed: Vec<bool> = model
        .asked()
        .iter()
        .map(|told| told.words.contains(crate::weigh::WEIGHED))
        .collect();
    assert_eq!(weighed, [false, true, false, false, true]);
}

/// What its eyes tell as different, what it looked up, a routine as it falls due and a line for it are new, once each; in an empty room
/// whatever happens is. What it did itself is not.
#[tokio::test]
async fn what_it_saw_or_waited_for_is_new_and_its_own_doing_is_not() {
    let due = View {
        due: vec![
            "- 09:30 mon-fri: coffee".into(),
            "- 10:00 daily: water".into(),
        ],
        ..awake()
    };
    let nobody = || View {
        nobody_here: true,
        ..awake()
    };
    let looked = |what: &str, thing: bool, who: bool| {
        let mut fresh = Fresh::default();
        fresh.saw(&crate::describe::New {
            what: what.into(),
            thing,
            first: false,
            stood: false,
            who,
            anybody: true,
            others: true,
            known: true,
            twice: false,
            near: false,
            at_us: 1,
            within_us: 1,
            forgot_us: 0,
        });
        fresh
    };
    let sits_down = || {
        let mut fresh = looked("came, an arm in a grey sleeve", false, false);
        fresh.sits_down(1);
        assert!(fresh.looked.len() == 1 && fresh.looked[0].1.contains("right here at your desk"));
        fresh
    };
    let moved = Fresh {
        did: vec![crate::stream::Did {
            at_us: 1,
            ask: "1-0".into(),
            what: "act".into(),
            went: "did, your ask".into(),
        }],
        own: vec!["face_gone (track-1)".into()],
        moved: vec![1],
        ..Fresh::default()
    };
    let says = || said_between("where is the red folder");
    let said_as = |to: Option<pai_msgs::SaidTo>| Fresh {
        said_to: to.map(|to| ("l-9".into(), to)).into_iter().collect(),
        ..says()
    };
    let face = Fresh {
        events: vec!["face_came (track-9)".into()],
        stirred: true,
        ..Fresh::default()
    };
    let busy = || View {
        world: json!({"room": "busy"}),
        ..nobody()
    };
    for (what, fresh, view, asked) in [
        ("a cup came", looked("a cup", true, false), awake(), true),
        (
            "a cup came in a busy room",
            looked("a cup", true, false),
            busy(),
            true,
        ),
        (
            "somebody came in at the back",
            looked("somebody at the door", false, true),
            awake(),
            true,
        ),
        (
            "somebody sits down at its desk in a busy room",
            sits_down(),
            busy(),
            true,
        ),
        (
            "somebody walks by in a busy room",
            looked("somebody at the door", false, true),
            busy(),
            false,
        ),
        (
            "somebody sits another way",
            looked("they lean back", false, false),
            awake(),
            false,
        ),
        ("due", Fresh::default(), due, true),
        ("its own doing", moved, awake(), false),
        ("a voice where nobody is", says(), nobody(), true),
        (
            "a line nobody has judged yet",
            said_as(None),
            nobody(),
            false,
        ),
        (
            "words of which it is said that nobody spoke them",
            said_as(Some(pai_msgs::SaidTo::Nobody)),
            nobody(),
            false,
        ),
        (
            "its own voice, heard back",
            said_as(Some(pai_msgs::SaidTo::Own)),
            nobody(),
            false,
        ),
        (
            "the same in a talk that goes on, with nobody at the lamp",
            says(),
            busy(),
            false,
        ),
        (
            "a sentence between those who are there",
            says(),
            awake(),
            false,
        ),
        (
            "a face that passes, with nobody there",
            face,
            nobody(),
            false,
        ),
    ] {
        let quiet = || (Fresh::default(), awake());
        let (_, told, _) = restless(&[quiet(), quiet(), (fresh, view)]).await;
        assert_eq!(!told[2].contains(crate::weigh::WEIGHED), asked, "{what}");
    }
}

/// What somebody is seen to do comes as a fact and with no event, and is new all the same, once each time. The same fact told on is not,
/// nor one that is gone for a moment and there again, and music is over only once that is known.
#[tokio::test]
async fn what_somebody_is_seen_to_do_is_new_once_each_time() {
    let seen = |more: serde_json::Value| {
        let world = json!({"signals": {"desk": {"state": "at_desk", "since_us": 1, "sitting_since_us": 1, "seen_more": more}}});
        let now = pai_mind::now::Now::of(&world);
        assert!(now.desk.is_some());
        View {
            now,
            world,
            ..awake()
        }
    };
    let of = |world: serde_json::Value| View {
        now: pai_mind::now::Now::of(&world),
        world,
        ..awake()
    };
    let let_go = |at: u64| of(json!({"signals": {"head": {"hand": false, "left_us": at}}}));
    let plays = || of(json!({"heard": {"music_playing_s": 12}}));
    let cheers = |at: u64| seen(json!({"celebrated_us": at}));
    let drinks = |times: u32| seen(json!({"drank_times": times}));
    for (what, views, asked) in [
        ("yawns", vec![seen(json!({"yawned_us": 5}))], vec![true]),
        (
            "stretches",
            vec![seen(json!({"stretched_us": 5}))],
            vec![true],
        ),
        ("eats", vec![seen(json!({"ate_times": 1}))], vec![true]),
        (
            "cheers, and again",
            vec![cheers(5), cheers(5), awake(), cheers(5), cheers(9)],
            vec![true, false, false, false, true],
        ),
        (
            "drinks, sits down anew, and drinks",
            vec![drinks(2), drinks(2), drinks(0), drinks(1)],
            vec![true, false, false, true],
        ),
        (
            "a hand lets go of its head",
            vec![let_go(5), let_go(5), let_go(8)],
            vec![true, false, true],
        ),
        (
            "music, for a moment not to be made out, and over",
            vec![
                plays(),
                plays(),
                awake(),
                plays(),
                of(json!({"heard": {"music_stopped_ms_ago": 900}})),
            ],
            vec![true, false, false, false, true],
        ),
    ] {
        let mut moments = vec![(Fresh::default(), awake()), (Fresh::default(), awake())];
        moments.extend(views.into_iter().map(|view| (Fresh::default(), view)));
        let (_, told, _) = restless(&moments).await;
        let new: Vec<bool> = told[2..]
            .iter()
            .map(|told| !told.contains(crate::weigh::WEIGHED))
            .collect();
        assert_eq!(new, asked, "{what}");
    }
}

const WONDERS: &str =
    "seeing: two people\nlistening: nothing\nactions:\n- talk: ask whose umbrella that is";
const FOR_ROOM_TOLD: &str = "You keep this until there is room for it, and your voice says it then by itself: \"ask whose umbrella that is\".\n";

/// People talk with each other, or don't just now: by what `pai-hear` says of the line.
fn among(speaking: bool) -> View {
    let world =
        json!({"turn": {"state": if speaking { "speaking" } else { "ended" }, "since_us": 1}});
    View {
        now: pai_mind::now::Now::of(&world),
        world,
        ..awake()
    }
}

/// `ask` wasn't said, as others were talking.
fn no_room(ask: &str) -> Fresh {
    Fresh {
        did: vec![crate::stream::Did {
            at_us: 0,
            ask: ask.into(),
            what: "talk".into(),
            went: "not said: they are talking with each other".into(),
        }],
        no_room: vec![ask.into()],
        ..Fresh::default()
    }
}

/// A stream whose remark found no room at 3 s, while somebody was speaking, and which `steps` on with these answers.
async fn found_no_room(steps: &[&'static str]) -> (std::sync::Arc<Scripted>, Stream) {
    let mut turns = vec![Turn::says(&[WONDERS])];
    turns.extend(steps.iter().map(|says| Turn::says(&[*says])));
    turns.extend((0..12).map(|_| Turn::says(&[RECORD])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &among(true), Fresh::default());
    until_said(&mut stream, 2_000_000, &among(true)).await;
    stream.poll(3_000_000, &among(true), no_room("1-0"));
    (model, stream)
}

/// Goes on for a while at `at_s`: the steps that begin then end, and what it asked its voice for meanwhile.
async fn goes_on(stream: &mut Stream, at_s: u64, view: &View) -> Vec<pai_msgs::ActRequest> {
    let mut out = Vec::new();
    for later in 0..6 {
        out.extend(stream.poll(at_s * 1_000_000 + later, view, Fresh::default()));
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    said(&out).into_iter().cloned().collect()
}

/// It isn't wished for a second time: while they talk it is kept, and told so. Once nobody speaks its voice is asked again, under
/// an id of its own, for what it chose then and with when that was.
#[tokio::test]
async fn what_found_no_room_is_kept_and_asked_for_once_nobody_speaks() {
    let (model, mut stream) = found_no_room(&[]).await;
    for at_s in [4, 9, 20] {
        assert!(goes_on(&mut stream, at_s, &among(true)).await.is_empty());
    }
    let told = model.asked().last().unwrap().words.clone();
    assert!(told.contains(FOR_ROOM_TOLD), "{told}");
    let told = all_told(&stream, &model);
    assert!(
        told.contains("they are talking with each other, so you keep it until there is room"),
        "{told}"
    );
    let asked = goes_on(&mut stream, 25, &among(false)).await;
    let [say] = asked.as_slice() else {
        panic!("{asked:?}");
    };
    say.check().unwrap();
    assert_eq!(say.id, "1-0-again-1");
    assert_eq!(say.action.what, "ask whose umbrella that is");
    assert_eq!(say.action.args["chosen_us"], 1_000_000);
    assert!(say.at_us >= 25_000_000, "{say:?}");
    assert!(
        goes_on(&mut stream, 40, &among(false)).await.is_empty(),
        "it is under way"
    );
    assert!(!model.asked().last().unwrap().words.contains(FOR_ROOM_TOLD));
}

const BURNS: &str =
    "seeing: one person\nlistening: nothing\nactions:\n- talk: tell them that something is burning";
const THEY_FIRST: &str = "they spoke first, so it wasn't said, and they haven't heard it";

/// `ask` wasn't said, as somebody spoke first.
fn spoke_first(ask: &str) -> Fresh {
    let mut fresh = no_room(ask);
    fresh.did[0].went = THEY_FIRST.into();
    fresh.gave_way = std::mem::take(&mut fresh.no_room);
    fresh
}

/// The lamp said `words` at `at_us`, by itself or in answer to a line: both are its own words.
fn it_said(at_us: u64, words: &str, answers: Option<&str>) -> Fresh {
    let mut fresh = Fresh::default();
    fresh.said.push(crate::stream::Said {
        at_us,
        text: words.into(),
        own: true,
        answers: answers.map(str::to_owned),
        cut: false,
        heard: None,
        ask: None,
        due: false,
    });
    fresh
}

/// A stream that wished at 1 s to say that something is burning, and whose voice let go of it at 3 s for the question they had begun.
/// The step that is told both, the line and that it wasn't said, answers `then`.
async fn gave_way(then: &'static str) -> (std::sync::Arc<Scripted>, Stream) {
    let mut turns = vec![Turn::says(&[BURNS]), Turn::says(&[then])];
    turns.extend((0..12).map(|_| Turn::says(&[RECORD])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &among(false), Fresh::default());
    until_said(&mut stream, 2_000_000, &among(false)).await;
    let mut fresh = spoke_first("1-0");
    fresh.lines.push("they said: \"what time is it?\"".into());
    fresh.line_ids.push("line-1".into());
    stream.poll(3_000_000, &among(false), fresh);
    (model, stream)
}

/// They asked for the time as it was about to say that something is burning. It needn't wish it anew in just the right step: it is
/// kept, their question is answered first, and then its voice is asked again, with when it was chosen (#13080, 29 Dec).
#[tokio::test]
async fn what_gave_way_to_a_question_is_asked_for_behind_the_answer() {
    let (model, mut stream) = gave_way(RECORD).await;
    let mut answering = among(false);
    answering.world["signals"] =
        json!({"line": {"line": "line-1", "since_us": 3_000_000, "text": "what time is it?"}});
    assert!(goes_on(&mut stream, 4, &answering).await.is_empty());
    let told = all_told(&stream, &model);
    assert!(
        told.contains(&format!("{THEY_FIRST}, so you keep it until there is room")),
        "{told}"
    );
    stream.poll(
        5_000_000,
        &answering,
        it_said(5_000_000, "It's ten past ten.", Some("line-1")),
    );
    let asked = goes_on(&mut stream, 8, &among(false)).await;
    let [say] = asked.as_slice() else {
        panic!("{asked:?}");
    };
    say.check().unwrap();
    assert_eq!(say.id, "1-0-again-1");
    assert_eq!(say.action.what, "tell them that something is burning");
    assert_eq!(say.action.args["chosen_us"], 1_000_000);
    // Weighed with their words known, and nobody has spoken since: that was the answer.
    stream.poll(10_000_000, &among(false), spoke_first("1-0-again-1"));
    for at_s in [11, 20, 40] {
        assert!(
            goes_on(&mut stream, at_s, &among(false)).await.is_empty(),
            "{at_s}"
        );
    }
}

/// They have stopped speaking, and nobody has read yet what they said.
fn unread() -> View {
    let mut view = among(false);
    view.world["signals"] = json!({"turn": {"state": "ended", "since_us": 1, "words": null}});
    view
}

/// It gave way as they began to speak. Between their last sound and their words nobody knows yet that there is something to answer.
#[tokio::test]
async fn what_gave_way_is_not_asked_for_before_their_words_are_read() {
    let (_, mut stream) = gave_way(RECORD).await;
    stream.poll(4_000_000, &among(true), Fresh::default());
    goes_on(&mut stream, 5, &among(true)).await;
    let asked = goes_on(&mut stream, 6, &unread()).await;
    assert!(asked.is_empty(), "{asked:?}");
}

/// They spoke once more before it was said: it waits for that too.
#[tokio::test]
async fn it_gives_way_to_a_second_question_as_well() {
    let (_, mut stream) = gave_way(RECORD).await;
    assert_eq!(goes_on(&mut stream, 8, &among(false)).await.len(), 1);
    stream.poll(9_000_000, &among(true), Fresh::default());
    stream.poll(10_000_000, &among(false), spoke_first("1-0-again-1"));
    let asked = goes_on(&mut stream, 14, &among(false)).await;
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].id, "1-0-again-2");
}

/// Stopped, muted, everybody gone, or another remark of its own said since: it is let go, and it is told why.
#[tokio::test]
async fn what_gave_way_is_let_go_as_they_stop_it() {
    let hushed = |why| {
        let mut fresh = Fresh::default();
        fresh.is_hushed(4_000_000, why);
        // A word to the lamp after that doesn't hide it.
        fresh.is_over(5_000_000, "they spoke to you");
        fresh
    };
    let gone = View {
        nobody_here: true,
        ..among(false)
    };
    for (fresh, view, why) in [
        (hushed("they stopped you"), among(false), "they stopped you"),
        (hushed("they muted you"), among(false), "they muted you"),
        (
            Fresh::default(),
            gone,
            "they went before there was room for it",
        ),
        (
            it_said(5_000_000, "What a grey day.", None),
            among(false),
            "you have spoken since",
        ),
    ] {
        let (model, mut stream) = gave_way(RECORD).await;
        stream.poll(6_000_000, &view, fresh);
        for at_s in [8, 20] {
            assert!(goes_on(&mut stream, at_s, &view).await.is_empty(), "{why}");
        }
        let told = all_told(&stream, &model);
        assert!(told.contains(&format!("let go, {why}")), "{why}: {told}");
    }
}

/// Among people who talk (or don't just now), with the air as `feel`.
fn stale(speaking: bool, feel: &str) -> View {
    let mut world = among(speaking).world;
    world["here"] = json!({"someone": true, "since_us": 1});
    world["air"] = json!({"feel": feel, "since_us": 1, "stuffy_since_us": 1});
    View {
        now: pai_mind::now::Now::of(&world),
        world,
        ..awake()
    }
}

/// A stream that picked `stuffy-air` at 60 s, as somebody was speaking, and whose run said nothing for it.
async fn air_found_no_room() -> (std::sync::Arc<Picks>, Stream) {
    found_no_room_by(true).await
}

/// `by_the_world`: a fact says whether the air is so still; else its file has words alone.
async fn found_no_room_by(by_the_world: bool) -> (std::sync::Arc<Picks>, Stream) {
    let mut air = skill(
        "stuffy-air",
        "Says that the air is stale.",
        &["stuffy"],
        false,
    );
    if by_the_world {
        air.seen = vec![("stuffy".into(), "air.feel".into())];
    }
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) = Picks::stream(&["stuffy-air: they yawn"], &[air, water]);
    // Picked between two sentences: while one is under way no pick begins.
    let picks = picked(
        &mut stream,
        60_000_000,
        &stale(false, "stuffy"),
        Fresh::default(),
    )
    .await;
    assert_eq!(picks.len(), 1);
    let ask = picks[0].act_request().unwrap().id;
    assert!(ask.ends_with("-fits-0"), "{ask}");
    let mut fresh = no_room(&ask);
    fresh.did[0].what = "stuffy-air".into();
    assert!(
        picked(&mut stream, 62_000_000, &stale(true, "stuffy"), fresh)
            .await
            .is_empty()
    );
    (model, stream)
}

/// What a skill wishes to say waits for room as a remark of the lamp's own does: its run is asked for once more, whole and under an id
/// of its own, once nobody speaks. Until then it is told as kept, and isn't asked about again. Heard, it is over.
#[tokio::test]
async fn a_skill_that_found_no_room_begins_once_nobody_speaks() {
    let (model, mut stream) = air_found_no_room().await;
    for at_s in [70, 130, 200] {
        let view = stale(true, "stuffy");
        let none = picked(&mut stream, at_s * 1_000_000, &view, Fresh::default()).await;
        assert!(none.is_empty(), "{at_s}");
    }
    let asked = model.asked();
    let told = asked.last().unwrap();
    assert!(
        asked.len() > 1 && told.contains("- sip-of-water: "),
        "{told}"
    );
    assert!(!told.contains("- stuffy-air: "), "it waits already: {told}");
    let kept = "You keep this until there is room for it, and it begins then by itself: skill stuffy-air, stuffy.";
    assert!(
        told.contains("talking with each other, so you keep it until there is room"),
        "{told}"
    );
    let step = || model.steps.lock().unwrap().last().unwrap().clone();
    assert!(step().contains(kept), "{}", step());
    let again = picked(
        &mut stream,
        215_000_000,
        &stale(false, "stuffy"),
        Fresh::default(),
    )
    .await;
    let [fit] = again.as_slice() else {
        panic!("{again:?}");
    };
    let act = fit.act_request().unwrap();
    act.check().unwrap();
    assert!(act.id.ends_with("-fits-0-again-1"), "{}", act.id);
    assert_eq!(
        (act.action.what.as_str(), act.at_us),
        ("stuffy-air", 215_000_000)
    );
    assert_eq!(act.action.args["on"], "stuffy");
    let said = Fresh {
        did: vec![crate::stream::Did {
            at_us: 0,
            ask: act.id,
            what: "stuffy-air".into(),
            went: "did, your ask".into(),
        }],
        ..Fresh::default()
    };
    assert!(
        picked(&mut stream, 220_000_000, &stale(false, "stuffy"), said)
            .await
            .is_empty()
    );
    assert!(
        picked(
            &mut stream,
            300_000_000,
            &stale(false, "stuffy"),
            Fresh::default()
        )
        .await
        .is_empty()
    );
    assert!(!step().contains(kept), "{}", step());
}

/// Refused as somebody begins to speak, it wasn't enough that nobody had spoken for forty seconds: it isn't asked for again after three, nor after thirty.
/// The silence it had asked in counted as none, and in a minute it was refused four times more (30 December).
#[tokio::test]
async fn a_silence_that_was_not_enough_is_not_enough_a_second_time() {
    let (_, mut stream) = air_found_no_room().await;
    let mut ask = String::new();
    for (at_s, speaking, asks) in [
        (70, true, false),
        (110, false, true),
        // Refused, as they go on.
        (111, true, false),
        (114, false, false),
        (141, false, false),
        (155, false, true),
    ] {
        let mut fresh = Fresh::default();
        if at_s == 111 {
            fresh = no_room(&ask);
            fresh.did[0].what = "stuffy-air".into();
        }
        let view = stale(speaking, "stuffy");
        let began = picked(&mut stream, at_s * 1_000_000, &view, fresh).await;
        assert_eq!(!began.is_empty(), asks, "{at_s}");
        if let [fit] = began.as_slice() {
            ask = fit.act_request().unwrap().id;
        }
    }
}

/// It waits only for as long as it is so: with the window open the air is fine, and nothing is said of it. A stop ends it, and so do a
/// skill turned off and a forget.
#[tokio::test]
async fn a_skill_that_waits_for_room_is_let_go_once_its_reason_is_gone() {
    for what in ["fine", "stopped", "off", "forgot"] {
        let (_, mut stream) = air_found_no_room().await;
        let view = stale(true, if what == "fine" { "fine" } else { "stuffy" });
        let mut fresh = Fresh::default();
        match what {
            "stopped" => {
                fresh.is_hushed(64_000_000, "they stopped you");
            }
            "off" => stream.may_pick(&[], None),
            "forgot" => {
                stream.afresh("opening".into());
            }
            _ => {}
        }
        assert!(
            picked(&mut stream, 70_000_000, &view, fresh)
                .await
                .is_empty(),
            "{what}"
        );
        let later = picked(
            &mut stream,
            100_000_000,
            &stale(false, "stuffy"),
            Fresh::default(),
        )
        .await;
        assert!(later.is_empty(), "{what}: {later:?}");
    }
}

/// While it waits, somebody asks the lamp the time and is answered, or it remarks on something: the air is as stale as before, so the skill goes on waiting. It
/// doesn't begin between their question and its answer. A stop and a "wait" end it, and one told in words alone ends by any word: "for a head that has just come up" would praise
/// somebody ten minutes later (Quiet 2 on #13392).
#[tokio::test]
async fn a_skill_that_waits_for_room_outlasts_whatever_is_said_meanwhile() {
    let mut asking = stale(false, "stuffy");
    asking.world["signals"] =
        json!({"line": {"line": "line-1", "since_us": 64_000_000, "text": "what time is it?"}});
    for (what, by_the_world, waits) in [
        ("an answer", true, true),
        ("a remark", true, true),
        ("a stop", true, false),
        ("a wait", true, false),
        ("an answer", false, false),
        ("a remark", false, false),
    ] {
        let (_, mut stream) = found_no_room_by(by_the_world).await;
        let kind = match what {
            "a stop" => Some("stop"),
            "a wait" => Some("pause"),
            _ => None,
        };
        let mut verdict = json!({"line": "line-1", "called": {"open": kind.is_none()}, "waited_ms": 9, "at_us": 64_000_000, "settled": true});
        match kind {
            Some(kind) => verdict["kind"] = kind.into(),
            None => verdict["called"]["why"] = "for_me".into(),
        }
        let mut fresh = Fresh::default();
        if what != "a remark" {
            fresh.judged(serde_json::from_value(verdict).unwrap());
        }
        let mut begins = picked(&mut stream, 65_000_000, &asking, fresh).await;
        begins.extend(picked(&mut stream, 110_000_000, &asking, Fresh::default()).await);
        assert!(begins.is_empty(), "{what}: their line comes first");
        let answers = (what == "an answer").then_some("line-1");
        let said = match kind {
            None => it_said(111_000_000, "It's ten past ten.", answers),
            Some(_) => Fresh::default(),
        };
        let mut begins = picked(&mut stream, 111_000_000, &stale(false, "stuffy"), said).await;
        for at_s in [130, 160, 190] {
            let view = stale(false, "stuffy");
            begins.extend(picked(&mut stream, at_s * 1_000_000, &view, Fresh::default()).await);
        }
        let ids: Vec<_> = begins
            .iter()
            .map(|fit| fit.act_request().unwrap().id)
            .collect();
        assert_eq!(ids.len(), usize::from(waits), "{what}: {ids:?}");
        assert!(
            ids.iter().all(|id| id.ends_with("-fits-0-again-1")),
            "{what}: {ids:?}"
        );
    }
}

/// They go before it could be said. The air is as stale as before: it isn't said into the empty room, nor asked about, and whoever comes next is told of it, once.
/// What a skill told in words alone was picked for nothing says is over, so that is let go with them.
#[tokio::test]
async fn a_skill_that_waits_for_room_outlasts_who_was_there_where_the_world_tells_of_it() {
    let person = |name: &str| json!([{"track": "t-1", "person": name, "face": {"n": name.len()}}]);
    for by_the_world in [true, false] {
        let mut air = skill(
            "stuffy-air",
            "Says that the air is stale.",
            &["stuffy"],
            false,
        );
        if by_the_world {
            air.seen = vec![("stuffy".into(), "air.feel".into())];
        }
        let (model, mut stream) = Picks::stream(&["stuffy-air: they yawn"], &[air]);
        let with = |speaking: bool, who: &str| {
            let mut view = stale(speaking, "stuffy");
            view.world["people"] = person(who);
            view
        };
        let mut picks = picked(
            &mut stream,
            60_000_000,
            &with(false, "Mai"),
            Fresh::default(),
        )
        .await;
        let mut fresh = no_room(&picks.remove(0).act_request().unwrap().id);
        fresh.did[0].what = "stuffy-air".into();
        assert!(
            picked(&mut stream, 62_000_000, &with(true, "Mai"), fresh)
                .await
                .is_empty()
        );
        let empty = View {
            nobody_here: true,
            ..stale(false, "stuffy")
        };
        let asked = model.asked().len();
        for at_s in [80, 120, 200] {
            let none = picked(&mut stream, at_s * 1_000_000, &empty, Fresh::default()).await;
            assert!(none.is_empty(), "{by_the_world} {at_s}");
        }
        if by_the_world {
            assert_eq!(model.asked().len(), asked, "it stands, so nothing is asked");
        }
        let mut begun = 0;
        for at_s in [210, 230, 260, 290] {
            begun += picked(
                &mut stream,
                at_s * 1_000_000,
                &with(false, "Trang"),
                Fresh::default(),
            )
            .await
            .iter()
            .filter(|fit| fit.act_request().unwrap().id.ends_with("-again-1"))
            .count();
        }
        assert_eq!(begun, usize::from(by_the_world));
    }
}

/// What it still wishes to say is told the world, by the skill's name and without a word. A thinking that begins anew finds it there, asks nobody about it and says it once
/// there is room. Told by the talk it is over, and counts as done just now.
#[tokio::test]
async fn its_wish_outlasts_a_new_start_and_ends_as_the_talk_has_told_of_it() {
    let (_, mut stream) = air_found_no_room().await;
    let waits = stream.noticed().waits;
    let [wish] = waits.as_slice() else {
        panic!("{waits:?}");
    };
    assert_eq!(
        (wish.skill.as_str(), wish.kind.as_deref()),
        ("stuffy-air", Some("stuffy"))
    );
    assert_eq!((wish.since_us, wish.people.len()), (60_000_000, 0));

    let mut air = skill(
        "stuffy-air",
        "Says that the air is stale.",
        &["stuffy"],
        false,
    );
    air.seen = vec![("stuffy".into(), "air.feel".into())];
    for feel in ["stuffy", "fine"] {
        let (model, anew) = Picks::stream(&[], &[air.clone()]);
        let mut anew = anew.marked("two").goes_on_wishing(waits.clone());
        assert!(
            picked(&mut anew, 70_000_000, &stale(true, feel), Fresh::default())
                .await
                .is_empty()
        );
        let stands = feel == "stuffy";
        assert_eq!(anew.noticed().waits.len(), usize::from(stands), "{feel}");
        assert!(
            model
                .asked()
                .iter()
                .all(|asked| !asked.contains("- stuffy-air: ")),
            "{feel}"
        );
        let mut begun = Vec::new();
        for at_s in [75, 90, 110] {
            begun.extend(
                picked(
                    &mut anew,
                    at_s * 1_000_000,
                    &stale(false, feel),
                    Fresh::default(),
                )
                .await,
            );
        }
        let ids: Vec<_> = begun
            .iter()
            .map(|fit| fit.act_request().unwrap().id)
            .collect();
        assert_eq!(
            ids,
            Vec::from_iter(stands.then_some("two-0-wished-0-0-again-1")),
            "{feel}"
        );
    }

    stream.has_told_of("sip-of-water", 65_000_000);
    assert_eq!(stream.noticed().waits.len(), 1);
    stream.has_told_of("stuffy-air", 65_000_000);
    assert!(stream.noticed().waits.is_empty());
    for at_s in [70, 90, 120] {
        let none = picked(
            &mut stream,
            at_s * 1_000_000,
            &stale(false, "stuffy"),
            Fresh::default(),
        )
        .await;
        assert!(none.is_empty(), "{at_s}: {none:?}");
    }
}

/// The talk tells them of the air while the skill's own sentence is on its way, and that finds no room, as they are talking: nothing is kept of it, and it isn't said again.
#[tokio::test]
async fn what_the_talk_has_told_of_is_not_kept_as_its_own_sentence_finds_no_room() {
    for told in [true, false] {
        let (_, mut stream) = air_found_no_room().await;
        let begun = picked(
            &mut stream,
            110_000_000,
            &stale(false, "stuffy"),
            Fresh::default(),
        )
        .await;
        let [fit] = begun.as_slice() else {
            panic!("{begun:?}");
        };
        if told {
            stream.has_told_of("stuffy-air", 111_000_000);
        }
        let mut fresh = no_room(&fit.act_request().unwrap().id);
        fresh.did[0].what = "say".into();
        assert!(
            picked(&mut stream, 112_000_000, &stale(true, "stuffy"), fresh)
                .await
                .is_empty()
        );
        assert_eq!(stream.noticed().waits.len(), usize::from(!told));
        let again = picked(
            &mut stream,
            200_000_000,
            &stale(false, "stuffy"),
            Fresh::default(),
        )
        .await;
        assert_eq!(again.len(), usize::from(!told), "{again:?}");
    }
}

/// The air is stale and dusty all hour, and that it is stale was told. Asked about for its dust, the skill has that kind alone: nobody asks which, and "stuffy" isn't picked once more (tests-9674 on #13392: 53 times in an hour).
#[tokio::test]
async fn a_kind_that_was_told_is_none_to_pick_while_the_other_is_so_too() {
    let mut air = skill(
        "stuffy-air",
        "Says how the air is.",
        &["stuffy", "dusty"],
        false,
    );
    air.seen = vec![
        ("stuffy".into(), "air.feel".into()),
        ("dusty".into(), "air.dust".into()),
    ];
    let answers = [
        "stuffy-air: they yawn",
        "stuffy",
        "stuffy-air: dust in the light",
        "stuffy",
        "stuffy-air: again",
        "stuffy",
    ];
    let (model, mut stream) = Picks::stream(&answers, &[air]);
    let mut both = stale(false, "stuffy");
    both.world["air"]["dust"] = "dusty".into();
    let mut told = Vec::new();
    for n in 0..8 {
        let at_us = (60 + 300 * n) * 1_000_000;
        for fit in picked(&mut stream, at_us, &both, Fresh::default()).await {
            told.extend(fit.step.clone());
            let said = Fresh {
                did: vec![crate::stream::Did {
                    at_us: at_us + 2_000_000,
                    ask: fit.act_request().unwrap().id,
                    what: "say".into(),
                    went: "did, your ask".into(),
                }],
                ..Fresh::default()
            };
            picked(&mut stream, at_us + 2_000_000, &both, said).await;
        }
    }
    assert_eq!(told, ["stuffy", "dusty"]);
    // Which of the two the first time, and then nobody is asked which, nor anything once both are told.
    assert_eq!(model.asked().len(), 3);
}

/// Said once, it is said until it clears: while the air is stale still, whoever comes by, it isn't asked about. The dust that comes meanwhile is something else, and so is stale
/// air that has cleared and comes again. A thinking that begins anew knows what was said, and by since when it is so whether that is the same.
#[tokio::test]
async fn what_it_has_told_of_is_asked_about_again_only_once_it_has_cleared() {
    let mut air = skill(
        "stuffy-air",
        "Says how the air is.",
        &["stuffy", "dusty"],
        false,
    );
    air.seen = vec![
        ("stuffy".into(), "air.feel".into()),
        ("dusty".into(), "air.dust".into()),
    ];
    let with = |feel: Option<&str>, dust: &str, stuffy_since_s: u64| {
        let mut view = stale(false, "fine");
        view.world["air"] = json!({"dust": dust, "stuffy_since_us": stuffy_since_s * 1_000_000});
        if let Some(feel) = feel {
            view.world["air"]["feel"] = feel.into();
        }
        view
    };
    let stuffy = with(Some("stuffy"), "not_elevated", 50);
    let ends = async |went: &str| {
        let (model, mut stream) = Picks::stream(&["stuffy-air, stuffy: they yawn"], &[air.clone()]);
        let picks = picked(&mut stream, 60_000_000, &stuffy, Fresh::default()).await;
        let ended = Fresh {
            did: vec![crate::stream::Did {
                at_us: 62_000_000,
                ask: picks[0].act_request().unwrap().id,
                what: "say".into(),
                went: went.into(),
            }],
            ..Fresh::default()
        };
        picked(&mut stream, 62_000_000, &stuffy, ended).await;
        (model, stream)
    };
    // Cut short they have heard what it was about; dropped they have heard nothing.
    for (went, said) in [("cut, they stopped you", 1), ("dropped, your ask", 0)] {
        assert_eq!(ends(went).await.1.noticed().said.len(), said, "{went}");
    }
    let (model, mut stream) = ends("did, your ask").await;
    let said = stream.noticed().said;
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(
        (said[0].kind.as_str(), said[0].at_us),
        ("stuffy", 62_000_000)
    );

    let offers = |world: &View, stream: &Stream| -> Vec<String> {
        stream
            .offers_now(world, 9_000_000_000)
            .into_iter()
            .flat_map(|skill| skill.steps)
            .collect()
    };
    let asked = model.asked().len();
    for (at_s, view, kinds) in [
        (4_000, with(Some("stuffy"), "not_elevated", 50), vec![]),
        (4_010, with(Some("very_stuffy"), "not_elevated", 50), vec![]),
        // No reading says anything of it: nobody knows that it has cleared.
        (4_020, with(None, "not_elevated", 50), vec![]),
        (4_030, with(Some("stuffy"), "dusty", 50), vec!["dusty"]),
        (4_040, with(Some("fresh"), "not_elevated", 50), vec![]),
        (
            4_050,
            with(Some("stuffy"), "not_elevated", 4_045),
            vec!["stuffy"],
        ),
    ] {
        if at_s == 4_030 {
            assert_eq!(
                model.asked().len(),
                asked,
                "nothing is on offer, so nobody is asked"
            );
        }
        stream.clears(&view);
        assert_eq!(offers(&view, &stream), kinds, "{at_s}");
        if at_s < 4_030 {
            picked(&mut stream, at_s * 1_000_000, &view, Fresh::default()).await;
        }
    }

    // Begun anew: the same air is said already, and one that began since is not.
    for (since_s, kinds) in [(50, vec![]), (70, vec!["stuffy"])] {
        let (_, anew) = Picks::stream(&[], &[air.clone()]);
        let mut anew = anew.marked("two").has_said(said.clone());
        let view = with(Some("stuffy"), "not_elevated", since_s);
        anew.clears(&view);
        assert_eq!(offers(&view, &anew), kinds, "{since_s}");
    }
}

/// A `pai-world` that begins anew doesn't know since when the air is as it is: 18 starts on 30 December (tests-9674 on #13392). Absent and still so, it is the same air, for a
/// thinking that ran on and for one that began anew with it; and with its beginning known again it is the same as long as that is older than what was told.
#[test]
fn air_whose_beginning_nobody_knows_is_the_same_air() {
    let mut air = skill(
        "stuffy-air",
        "Says how the air is.",
        &["stuffy", "dusty"],
        false,
    );
    air.seen = vec![
        ("stuffy".into(), "air.feel".into()),
        ("dusty".into(), "air.dust".into()),
    ];
    for kind in ["stuffy", "dusty"] {
        let said = pai_msgs::MindSaid {
            skill: "stuffy-air".into(),
            kind: kind.into(),
            at_us: 60_000_000,
        };
        let (_, stream) = Picks::stream(&[], &[air.clone()]);
        let mut stream = stream.has_said(vec![said]);
        let mut told = |since_s: Option<u64>, is: &str| {
            let mut view = stale(false, "fine");
            let field = if kind == "stuffy" { "feel" } else { "dust" };
            view.world["air"] = json!({ field: is });
            if let Some(since_s) = since_s {
                view.world["air"][format!("{kind}_since_us")] = (since_s * 1_000_000).into();
            }
            stream.clears(&view);
            !stream.noticed().said.is_empty()
        };
        assert!(told(Some(50), kind), "{kind}");
        assert!(told(None, kind), "{kind}: a world begun anew");
        assert!(told(Some(50), kind), "{kind}");
        assert!(!told(Some(61), kind), "{kind}: another one");
    }
}

/// The picture has no clock of a program's: since when the air is as it is, is told in words.
#[test]
fn the_picture_has_no_time_of_the_airs() {
    let world = json!({"air": {"feel": "stuffy", "dust": "dusty", "since_us": 5, "stuffy_since_us": 6, "dusty_since_us": 7}});
    let told = crate::stream::picture(&world);
    assert!(told.contains("dust") && !told.contains("_us"), "{told}");
}

/// Tried again and again in ten minutes of others' talk, the wish is one line of what it did and one of what it keeps: a try that found no room is nothing new. Said at last, that is told.
#[tokio::test]
async fn tries_that_find_no_room_add_no_line() {
    let (_, mut stream) = air_found_no_room().await;
    let lines = |stream: &Stream| -> Vec<String> {
        let told: String = stream.history().into_iter().map(|(told, _)| told).collect();
        let of = told.lines().filter(|line| line.contains("stuffy-air"));
        of.map(str::to_owned).collect()
    };
    let mut at_s = 62;
    let mut tries = 0;
    for _ in 0..12 {
        at_s += 60;
        let fits = picked(
            &mut stream,
            at_s * 1_000_000,
            &stale(false, "stuffy"),
            Fresh::default(),
        )
        .await;
        for fit in fits {
            tries += 1;
            let mut refused = no_room(&fit.act_request().unwrap().id);
            refused.did[0].what = "say".into();
            picked(
                &mut stream,
                (at_s + 1) * 1_000_000,
                &stale(true, "stuffy"),
                refused,
            )
            .await;
        }
        assert_eq!(lines(&stream).len(), 1, "{:#?}", lines(&stream));
    }
    // Each time it waits for a longer silence than the one that wasn't enough.
    assert!(tries >= 3, "{tries}");
    assert_eq!(stream.noticed().waits[0].since_us, 60_000_000);
    let fits = picked(
        &mut stream,
        6_000_000_000,
        &stale(false, "stuffy"),
        Fresh::default(),
    )
    .await;
    let did = Fresh {
        did: vec![crate::stream::Did {
            at_us: 6_003_000_000,
            ask: fits[0].act_request().unwrap().id,
            what: "say".into(),
            went: "did, your ask".into(),
        }],
        ..Fresh::default()
    };
    picked(&mut stream, 6_003_000_000, &stale(false, "stuffy"), did).await;
    let told = lines(&stream);
    assert!(told.len() == 2 && told[1].contains("did"), "{told:#?}");
}

/// So does a remark of its own that is asked for again and again. How often there was no room, and for how long, the moment says of both.
#[tokio::test]
async fn how_often_there_was_no_room_is_told_with_the_wish() {
    let (model, mut stream) = found_no_room(&[RECORD; 40]).await;
    let mut tries = 1;
    let mut at_s = 3;
    // Each time it waits for a longer silence than the one that wasn't enough.
    for silence_s in [30, 90, 270, 810] {
        for _ in 0..4 {
            at_s += silence_s / 3;
            for say in goes_on(&mut stream, at_s, &among(false)).await {
                tries += 1;
                at_s += 1;
                stream.poll(at_s * 1_000_000, &among(true), no_room(&say.id));
                // Something they say to each other stands between two tries: without it they'd be counted on one line.
                let line = heard_words(&format!("l-{at_s}"), "and the train is paid");
                stream.poll(at_s * 1_000_000 + 9, &among(true), line);
                goes_on(&mut stream, at_s + 2, &among(true)).await;
            }
        }
        goes_on(&mut stream, at_s + 3, &among(true)).await;
        at_s += 3;
    }
    assert!(tries >= 3, "{tries}");
    let told = all_told(&stream, &model);
    let refused = "not said: they are talking with each other";
    assert_eq!(told.matches(refused).count(), 1, "{told}");
    let waits = format!(
        "{} There was none {tries} times in ",
        FOR_ROOM_TOLD.trim_end()
    );
    let moment = model.asked().last().unwrap().words.clone();
    assert!(moment.contains(&waits), "{moment}");
}

/// While the kept skill is just being tried once more it isn't asked about, and the world has the wish all the while. Said, it is no wish any more.
#[tokio::test]
async fn a_kept_skill_that_is_tried_once_more_is_not_on_offer() {
    let (_, mut stream) = air_found_no_room().await;
    let quiet = stale(false, "stuffy");
    let begun = picked(&mut stream, 110_000_000, &quiet, Fresh::default()).await;
    let [fit] = begun.as_slice() else {
        panic!("{begun:?}");
    };
    let names = |stream: &Stream| -> Vec<String> {
        let own = stream.own_runs(&quiet, 110_300_000);
        let offered = stream.offered(&quiet, 110_300_000, &own);
        offered.into_iter().map(|skill| skill.name).collect()
    };
    assert_eq!(names(&stream), ["sip-of-water"]);
    let waits = stream.noticed().waits;
    assert_eq!((waits.len(), waits[0].since_us), (1, 60_000_000));
    let did = Fresh {
        did: vec![crate::stream::Did {
            at_us: 113_000_000,
            ask: fit.act_request().unwrap().id,
            what: "say".into(),
            went: "did, your ask".into(),
        }],
        ..Fresh::default()
    };
    picked(&mut stream, 113_000_000, &quiet, did).await;
    assert!(stream.noticed().waits.is_empty());
}

/// Two wait, each in its own place. In one pause one of them begins, the longest waiting first, and the other once somebody has spoken since.
#[tokio::test]
async fn two_skills_that_wait_for_room_come_in_two_pauses() {
    let by = |name: &str, fact: &str| {
        let mut one = skill(name, "Says so.", &["stuffy"], false);
        one.seen = vec![("stuffy".into(), fact.into())];
        one
    };
    let (_, mut stream) = Picks::stream(
        &["stuffy-air: they yawn", "still-air: nothing moves"],
        &[by("stuffy-air", "air.feel"), by("still-air", "air.feel")],
    );
    let mut told = Fresh::default();
    let mut names = Vec::new();
    // Each is refused as others talk, so both wait by then.
    for at_s in (60..200).step_by(4) {
        let picks = picked(&mut stream, at_s * 1_000_000, &stale(false, "stuffy"), told).await;
        told = Fresh::default();
        if let [fit] = picks.as_slice() {
            told = no_room(&fit.act_request().unwrap().id);
            told.did[0].what = fit.skill.name.clone();
            if !names.contains(&fit.skill.name) {
                names.push(fit.skill.name.clone());
            }
        }
        // Somebody has a word, so no silence is long enough for what waits.
        let word = picked(
            &mut stream,
            (at_s + 2) * 1_000_000,
            &stale(true, "stuffy"),
            told,
        )
        .await;
        told = Fresh::default();
        assert!(word.is_empty());
        if names.len() == 2 {
            break;
        }
    }
    assert_eq!(names.len(), 2, "{names:?}");
    let mut order = Vec::new();
    for (from_s, until_s) in [(210, 300), (310, 400)] {
        assert!(
            picked(
                &mut stream,
                from_s * 1_000_000,
                &stale(true, "stuffy"),
                Fresh::default()
            )
            .await
            .is_empty()
        );
        let mut begun = Vec::new();
        for at_s in (from_s + 5..until_s).step_by(15) {
            let fits = picked(
                &mut stream,
                at_s * 1_000_000,
                &stale(false, "stuffy"),
                Fresh::default(),
            )
            .await;
            begun.extend(fits.into_iter().map(|fit| fit.skill.name));
        }
        assert_eq!(begun.len(), 1, "{from_s}: {begun:?}");
        order.append(&mut begun);
    }
    assert_eq!(order, names);
}

/// A remark of its own waits too: the skill comes first, and the two don't come in one breath. Once the skill has spoken the remark is
/// over. A run whose end is never told, as of a program that began anew, holds nothing up for good (Quiet on #13080, 29 Dec).
#[tokio::test]
async fn a_skill_and_a_remark_that_wait_for_room_come_one_at_a_time() {
    use crate::stream::Said;
    for spoke in [true, false] {
        let (_, mut stream) = air_found_no_room().await;
        let remark = pai_msgs::ActRequest {
            id: "9-0".into(),
            at_us: 63_000_000,
            action: crate::record::Action {
                kind: Kind::Talk,
                what: "ask whose umbrella that is".into(),
                answers: None,
                args: Default::default(),
            },
            ..skill_act()
        };
        stream.keeps_for_room(remark);
        let talking = stale(true, "stuffy");
        let _ = picked(&mut stream, 70_000_000, &talking, Fresh::default()).await;
        let quiet = stale(false, "stuffy");
        let mut asked = Vec::new();
        for n in 0..20 {
            let out = stream.poll(90_000_000, &quiet, Fresh::default());
            let what = |out: &Out| match out {
                Out::Fits(_) => Some("skill"),
                Out::Say(_) => Some("remark"),
                _ => None,
            };
            let now: Vec<_> = out.iter().filter_map(what).collect();
            assert!(now.len() < 2, "{n}: {now:?}");
            if spoke && !now.is_empty() {
                // Its line, as the voice tells it.
                let line = Said {
                    answers: None,
                    at_us: 91_000_000,
                    text: "It is stuffy in here.".into(),
                    cut: false,
                    heard: None,
                    ask: None,
                    own: false,
                    due: false,
                };
                let fresh = Fresh {
                    said: vec![line],
                    ..Fresh::default()
                };
                stream.poll(91_000_000, &quiet, fresh);
            }
            asked.extend(now);
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let expected: &[&str] = match spoke {
            true => &["skill"],
            false => &["skill", "remark"],
        };
        assert_eq!(asked, expected);
    }
}

/// Any act, to be filled in.
fn skill_act() -> pai_msgs::ActRequest {
    pai_msgs::ActRequest {
        id: "a".into(),
        at_us: 1,
        cause: None,
        from: pai_msgs::ActFrom::Thought,
        action: crate::record::Action {
            kind: Kind::Skill,
            what: "a".into(),
            answers: None,
            args: Default::default(),
        },
        when: None,
        asked_by: None,
        withheld: None,
        forgot_us: None,
        drawn: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
    }
}

/// They weren't through after eight seconds of quiet, so a shorter quiet isn't the end either; a longer one may be. It is asked at
/// most once a step, and never while somebody speaks.
#[tokio::test]
async fn it_asks_again_only_in_a_longer_quiet_than_the_one_before() {
    let (_, mut stream) = found_no_room(&[]).await;
    goes_on(&mut stream, 10, &among(true)).await;
    assert_eq!(goes_on(&mut stream, 18, &among(false)).await.len(), 1);
    stream.poll(19_000_000, &among(false), no_room("1-0-again-1"));
    // They go on, and pause again: for six seconds, then for nine and more.
    assert!(goes_on(&mut stream, 30, &among(true)).await.is_empty());
    assert!(
        goes_on(&mut stream, 36, &among(false)).await.is_empty(),
        "a shorter quiet"
    );
    let asked = goes_on(&mut stream, 40, &among(false)).await;
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].id, "1-0-again-2");
}

/// What ends it: a stop, a word between them, that they went. And another thing that found no room since takes its place.
#[tokio::test]
async fn what_waits_for_room_is_let_go_as_what_waits_for_a_turn_is() {
    let stops = |why| {
        let mut fresh = Fresh::default();
        fresh.is_hushed(4_000_000, why);
        fresh
    };
    let mut waits = Fresh::default();
    waits.judged(
        serde_json::from_value(json!({"line": "line-1", "called": {"open": false}, "waited_ms": 9, "at_us": 4_000_000, "settled": true, "kind": "pause"})).unwrap(),
    );
    let gone = View {
        nobody_here: true,
        ..among(false)
    };
    for (fresh, view, why) in [
        (stops("they stopped you"), among(true), "they stopped you"),
        (waits, among(true), "they spoke to you"),
        (
            Fresh::default(),
            gone,
            "they went before there was room for it",
        ),
    ] {
        let (model, mut stream) = found_no_room(&[]).await;
        stream.poll(5_000_000, &view, fresh);
        assert!(
            goes_on(&mut stream, 20, &among(false)).await.is_empty(),
            "{why}"
        );
        let told = all_told(&stream, &model);
        assert!(told.contains(&format!("let go, {why}")), "{why}: {told}");
        assert!(
            !model.asked().last().unwrap().words.contains(FOR_ROOM_TOLD),
            "{why}"
        );
    }
    let other = "seeing: two people\nactions:\n- talk: tell them about the pigeon";
    let (_, mut stream) = found_no_room(&[other]).await;
    goes_on(&mut stream, 5, &among(true)).await;
    stream.poll(8_000_000, &among(true), no_room("2-0"));
    goes_on(&mut stream, 12, &among(true)).await;
    let asked = goes_on(&mut stream, 20, &among(false)).await;
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(
        (asked[0].id.as_str(), asked[0].action.what.as_str()),
        ("2-0-again-1", "tell them about the pigeon")
    );
}

/// Who was in view as it was wished for, and who is as there is room. The wish doesn't say for which of them it was, so it is said only
/// where all it knows of them are there. One who is out of view, as whoever looks at somebody else is, is waited for; so is a face it
/// doesn't know yet.
#[tokio::test]
async fn what_waits_for_room_is_said_to_none_but_those_who_were_there() {
    let with = |view: View, who: &[(u64, Option<&str>)]| {
        let mut world = view.world.clone();
        world["people"] = who
            .iter()
            .map(|(n, person)| json!({"face": {"n": n}, "person": person}))
            .collect();
        View { world, ..view }
    };
    let (ana, ben) = ((1, Some("p-ana")), (2, Some("p-ben")));
    for (before, after, comes) in [
        (vec![ana], vec![ana], "said"),
        (vec![ana], vec![ben], "somebody else is there"),
        (vec![ana], vec![(3, None)], "waits"),
        (vec![ana, ben], vec![ben], "waits"),
        (vec![ana, ben], vec![ben, (3, None)], "said"),
        (vec![ana, ben], vec![ben, ana], "said"),
        (vec![ana], vec![ana, ben], "said"),
        // Turned away, with no face to see, nobody has left.
        (vec![ana, ben], vec![], "said"),
        // Another number may be the same stranger's: nobody can tell.
        (vec![(4, None)], vec![(5, None)], "said"),
    ] {
        let mut turns = vec![Turn::says(&[WONDERS])];
        turns.extend((0..12).map(|_| Turn::says(&[RECORD])));
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let there = with(among(true), &before);
        stream.poll(1_000_000, &there, Fresh::default());
        until_said(&mut stream, 2_000_000, &there).await;
        stream.poll(3_000_000, &there, no_room("1-0"));
        let asked = goes_on(&mut stream, 20, &with(among(false), &after)).await;
        let what = format!("{before:?} to {after:?}");
        assert_eq!(asked.len(), usize::from(comes == "said"), "{what}");
        if comes == "waits" {
            // As they are in view again, they have it.
            let back = goes_on(&mut stream, 40, &with(among(false), &before)).await;
            assert_eq!(back.len(), 1, "{what}");
        }
        let told = all_told(&stream, &model);
        assert_eq!(
            told.contains("let go, "),
            !["said", "waits"].contains(&comes),
            "{what}: {told}"
        );
        assert!(
            ["said", "waits"].contains(&comes) || told.contains(&format!("let go, {comes}")),
            "{what}: {told}"
        );
    }
}

/// Said, or not to be said for another reason, nothing of it is kept; nor of what was asked before a forget.
#[tokio::test]
async fn only_what_found_no_room_is_kept() {
    let (model, mut stream) = found_no_room(&[]).await;
    drop(stream.afresh("opening".into()));
    assert!(goes_on(&mut stream, 20, &among(false)).await.is_empty());
    assert!(!all_told(&stream, &model).contains(FOR_ROOM_TOLD));
    let (_, mut stream) = found_no_room(&[]).await;
    goes_on(&mut stream, 10, &among(true)).await;
    assert_eq!(goes_on(&mut stream, 18, &among(false)).await.len(), 1);
    let already = Fresh {
        no_room: Vec::new(),
        ..no_room("1-0-again-1")
    };
    stream.poll(19_000_000, &among(false), already);
    assert!(goes_on(&mut stream, 60, &among(false)).await.is_empty());
    // An ask that isn't its own, or one it has had the end of.
    stream.poll(61_000_000, &among(false), no_room("1-0"));
    assert!(goes_on(&mut stream, 90, &among(false)).await.is_empty());
}

/// Whether somebody is turned to the lamp is the world's own count.
#[test]
fn the_view_says_whether_somebody_is_turned_to_the_lamp() {
    let faced = |facing: u8| {
        let world = json!({"people_in_view": 2, "facing_lamp": facing, "here": {"someone": true}});
        crate::stream::view(Some(&world), Some(true)).faced
    };
    assert!(!faced(0) && faced(1));
    // Nobody at the lamp, and nobody in view either: who is seen across the room hasn't gone.
    let nobody = |someone: bool, in_view: u8| {
        let world = json!({"people_in_view": in_view, "here": {"someone": someone}});
        crate::stream::view(Some(&world), Some(true)).nobody_here
    };
    assert!(nobody(false, 0) && !nobody(false, 1) && !nobody(true, 0));
    assert!(!crate::stream::view(Some(&json!({})), Some(true)).nobody_here);
}

#[test]
fn air_in_the_picture_keeps_carbon_dioxide_and_base_readings_distinct() {
    let world = json!({"air":{"feel":"stuffy", "co2_ppm":1350,
                              "inside_warm_lamp_base_humidity_percent":28.0}});
    let told: serde_json::Value = serde_json::from_str(&picture(&world)).unwrap();
    assert_eq!(
        told["air"],
        json!({
            "stuffiness_from_co2":"stuffy", "co2_ppm":1350,
            "room_temperature":"unknown", "room_humidity":"unknown"
        })
    );
    assert_eq!(
        told["inside_warm_lamp_base"],
        json!({"relative_humidity_percent":28.0,"heat_from_lamp":"raises_temperature_and_lowers_relative_humidity"})
    );
}

#[test]
fn air_unavailable_is_told_to_the_thinking() {
    let world = json!({"air_unavailable":"sensor_not_fitted"});
    let told: serde_json::Value = serde_json::from_str(&picture(&world)).unwrap();
    assert_eq!(told["air_unavailable"], "sensor_not_fitted");
}

/// A line as `hearing/line` gives it, with its words.
fn heard_words(id: &str, words: &str) -> Fresh {
    Fresh {
        lines: vec![json!({"line": id, "called": {"open": false}, "words": words}).to_string()],
        line_ids: vec![id.into()],
        worded: true,
        heard: vec![crate::stream::Heard {
            at_us: 1_000_000,
            line: id.into(),
            read: words.into(),
            text: words.into(),
            to_lamp: None,
        }],
        ..Fresh::default()
    }
}

fn read_again(id: &str, words: Option<&str>) -> Fresh {
    let mut told = json!({"line": id, "called": {"open": false}});
    if let Some(words) = words {
        told["words"] = words.into();
    }
    Fresh {
        again: vec![crate::stream::Again {
            line: id.into(),
            told: told.to_string(),
            words: words.map(Into::into),
            first: None,
        }],
        ..Fresh::default()
    }
}

/// The better reader found no word in it, and the first had `first`.
fn read_in_vain(id: &str, first: &str) -> Fresh {
    let mut fresh = read_again(id, None);
    fresh.again[0].first = Some(first.into());
    fresh
}

/// Told already, such a line stays in the history, with what is known of it, until a reading has words after all.
#[tokio::test]
async fn words_that_one_of_two_readers_had_stay_and_say_so() {
    let model = Scripted::new((0..3).map(|_| Turn::says(&[NOTED])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &awake(), Fresh::default());
    let first = "And then she took the train to Hamburg.";
    let mut fresh = heard_words("l-1", first);
    fresh.judged(
        serde_json::from_value(json!({"line": "l-1", "at_us": 1_000_001, "settled": true,
            "waited_ms": 300, "called": {"open": true, "why": "name"}}))
        .unwrap(),
    );
    stream.poll(1_000_001, &awake(), fresh);
    let now = asks_until(&mut stream, &model, 1).await;
    assert!(now.contains(first) && !now.contains("a better one found no word"));
    stream.poll(1_000_002, &awake(), read_in_vain("l-1", first));
    let later = asks_until(&mut stream, &model, 2).await;
    let told = format!(
        "\"{first}\" (one reader of the sound wrote this, and a better one found no word in it"
    );
    assert!(later.contains(&told), "{later}");
    assert!(!later.contains("nobody said a word"), "{later}");
}

fn by_name(id: &str) -> Fresh {
    let called = pai_msgs::Called {
        open: true,
        why: Some(pai_msgs::CalledWhy::Name),
    };
    Fresh {
        called: vec![(id.into(), called)],
        named: vec![id.into()],
        ..Fresh::default()
    }
}

/// Every word the model is given in its ask `n`, once it has had it.
async fn asks_until(stream: &mut Stream, model: &Scripted, n: usize) -> String {
    let began = Instant::now();
    let mut at = 70_000_000;
    while model.asked().len() <= n && began.elapsed() < Duration::from_secs(3) {
        at += 30_000_000;
        stream.poll(at, &awake(), Fresh::default());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let ask = &model.asked()[n];
    let said = ask
        .messages
        .iter()
        .filter_map(|one| one["content"].as_str());
    said.collect::<Vec<_>>().join("\n")
}

const FIRST: &str = "Hey Helen. What's the weather?";
const HEY: &str = "Hey, Lamp. What's the weather?";
const NOTED: &str = "seeing: a man\nlistening: nothing\nactions: none";

/// A line has one text, the newest: read a second time before any step was told of it, it is told with
/// those words alone. That it called the lamp by its name was judged by the first ones, and isn't said
/// of these; one with other marks and capitals alone is the same line.
#[tokio::test]
async fn a_line_read_again_before_it_is_told_has_its_new_words() {
    for (better, told_as, named) in [
        (HEY, HEY, false),
        (
            "Hey helen, what's the weather?",
            "Lamp, what's the weather?",
            true,
        ),
        (
            "Hey, Sam. What's the weather?",
            "Hey, Sam. What's the weather?",
            false,
        ),
    ] {
        let model = Scripted::new(vec![Turn::says(&[NOTED]), Turn::says(&[NOTED])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        // The first step runs meanwhile, on words of theirs before, so that these wait for its end.
        let before = Fresh {
            called: by_name("l-0").called,
            ..heard_words("l-0", "Hey, Lamp.")
        };
        stream.poll(1_000_000, &awake(), before);
        stream.poll(1_000_001, &awake(), heard_words("l-1", FIRST));
        stream.poll(1_000_002, &awake(), by_name("l-1"));
        stream.poll(1_000_003, &awake(), read_again("l-1", Some(better)));
        let told = asks_until(&mut stream, &model, 1).await;
        assert!(!told.contains("Helen. What"), "{told}");
        assert_eq!(told.matches(told_as).count(), 1, "{told}");
        assert!(!told.contains("read a second time"), "{told}");
        assert_eq!(told.contains(r#""why":"name""#), named, "{told}");
        assert!(told.contains("your_voice_is_answering_this"), "{told}");
    }
}

/// Read a second time after a step was told of it, or while one is: the next is told so once, and the
/// history has the new words. The same words with other marks are no news.
#[tokio::test]
async fn a_line_read_again_after_it_was_told_is_told_as_that() {
    let note = "A line you were told before, now read a second time and better:";
    for (again, during, want) in [
        (
            Some(HEY),
            true,
            Some(format!(
                "they said to you, and that is your voice's to answer: \"{HEY}\""
            )),
        ),
        (
            Some(HEY),
            false,
            Some(format!(
                "they said to you, and that is your voice's to answer: \"{HEY}\""
            )),
        ),
        (
            None,
            false,
            Some("it was a sound, and nobody said a word".to_owned()),
        ),
        (Some("Hey helen, what's the weather?"), false, None),
    ] {
        let model = Scripted::new(vec![Turn::says(&[NOTED]); 4]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut first = heard_words("l-1", FIRST);
        first.called = by_name("l-1").called;
        stream.poll(1_000_000, &awake(), first);
        // The first step has it. It is still at it, or whole and the next one is too.
        let told_by = if during { 1 } else { 2 };
        asks_until(&mut stream, &model, told_by - 1).await;
        stream.poll(80_000_000, &awake(), read_again("l-1", again));
        let told = asks_until(&mut stream, &model, told_by).await;
        assert_eq!(told.contains(note), want.is_some(), "{told}");
        if let Some(want) = &want {
            assert!(told.contains(want), "{want} in {told}");
        }
        assert!(!told.contains("Helen. What"), "{told}");
        let next = asks_until(&mut stream, &model, told_by + 1).await;
        assert!(!next.contains(note), "once: {next}");
        assert!(!next.contains("Helen. What"), "{next}");
        assert_eq!(next.contains(HEY), again == Some(HEY), "{next}");
    }
}

/// What a step says to a line's better words names that line, as what it says to a new one does: the talk may
/// have it by then, and it is no second answer.
#[tokio::test]
async fn what_it_says_to_better_words_names_their_line() {
    let says = "listening: she asks for the weather\nactions:\n- talk: It looks like rain.\n";
    let mut turns = vec![Turn::says(&[NOTED]), Turn::says(&[NOTED])];
    turns.push(Turn::says(&[says]));
    turns.extend(vec![Turn::says(&[NOTED]); 3]);
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &awake(), heard_words("l-1", FIRST));
    asks_until(&mut stream, &model, 1).await;
    stream.poll(80_000_000, &awake(), read_again("l-1", Some(HEY)));
    let (began, mut at) = (Instant::now(), 80_000_000);
    let step = loop {
        assert!(began.elapsed() < Duration::from_secs(3), "no step spoke");
        at += 30_000_000;
        let out = stream.poll(at, &awake(), Fresh::default());
        let step = out.into_iter().find_map(|out| match out {
            Out::Step(step, _) if !step.actions.is_empty() => Some(step),
            _ => None,
        });
        if let Some(step) = step {
            break step;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    };
    let named = step.actions[0].args.get(pai_msgs::MindTalk::HEARD);
    assert_eq!(named, Some(&json!("l-1")), "{:?}", step.actions);
}

/// A step that was told of a line and failed tells it again, with the words it has by then, and not that
/// it was read a second time. After a forget no second reading brings a line back.
#[tokio::test]
async fn a_failed_step_and_a_forget_tell_no_second_reading() {
    let model = Scripted::new(vec![
        Turn::says(&[]).ending(End::Failed),
        Turn::says(&[NOTED]),
        Turn::says(&[NOTED]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &awake(), heard_words("l-1", FIRST));
    stream.poll(1_000_001, &awake(), read_again("l-1", Some(HEY)));
    for n in [1, 2] {
        let told = asks_until(&mut stream, &model, n).await;
        assert!(told.contains(HEY) && !told.contains("Helen"), "{told}");
        assert!(!told.contains("read a second time"), "{told}");
    }
    let model = Scripted::new(vec![Turn::says(&[NOTED]); 3]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &awake(), heard_words("l-1", FIRST));
    asks_until(&mut stream, &model, 1).await;
    stream.afresh("opening".into());
    stream.forget_said();
    stream.poll(90_000_000, &awake(), read_again("l-1", Some(HEY)));
    let next = model.asked().len();
    let told = asks_until(&mut stream, &model, next).await;
    assert!(!told.contains("weather"), "{told}");
}

/// Learn's case (26 Dec): the first words open with the lamp's own name misread, and the judge says so; the
/// second reading opens with another's. The first is told as its name and the second as it stands, in the
/// moment and in the history, whether the judge's word comes before the second reading or after it.
#[tokio::test]
async fn a_name_confirmed_in_the_first_words_is_none_in_others() {
    const SAM: &str = "Hey, Sam. What's the weather?";
    for (first_read, judged) in [(true, 0), (true, 1), (true, 2), (false, 0), (false, 1)] {
        let model = Scripted::new(vec![Turn::says(&[NOTED]); 5]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut at = 1_000_000;
        let mut next = |stream: &mut Stream, fresh: Fresh| {
            at += 1;
            stream.poll(at, &awake(), fresh);
        };
        if !first_read {
            // The first step runs meanwhile.
            next(&mut stream, Fresh::default());
        }
        next(&mut stream, heard_words("l-1", FIRST));
        for when in 0..3 {
            if when == judged {
                next(&mut stream, by_name("l-1"));
            }
            if when == 0 && first_read && judged > 0 {
                asks_until(&mut stream, &model, 1).await;
            }
            if when == 1 {
                next(&mut stream, read_again("l-1", Some(SAM)));
            }
        }
        asks_until(&mut stream, &model, 0).await;
        // One begun before the second reading is asked by now.
        tokio::time::sleep(Duration::from_millis(50)).await;
        let from = model.asked().len();
        for n in from..from + 2 {
            let told = asks_until(&mut stream, &model, n).await;
            assert!(told.contains(SAM), "{first_read}, {judged}: {told}");
            assert!(!told.contains("Helen. What"), "{told}");
            assert!(
                !told.contains("Lamp. What"),
                "{first_read}, {judged}: {told}"
            );
        }
    }
}

#[tokio::test]
async fn eyes_shut_replaces_an_old_focus_and_even_a_recent_picture() {
    let first = RECORD.replace("actions:", "attending: thing, the mug\nactions:");
    let model = Scripted::new(vec![Turn::says(&[&first]), Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000_000, &awake(), Fresh::default());
    let_pass(20).await;
    let world = json!({"signals":{"camera":true, "eyes_shut":{"why":"desk","since_us":1_000_001}}});
    let view = crate::stream::view(Some(&world), Some(true));
    let mut asked = called("What colour is my mouse?");
    asked.frames.push(Frame {
        at_us: 1_000_000,
        jpeg: b"old".to_vec(),
        changed_pct: None,
        large: None,
        pose: None,
    });
    stream.poll(2_000_000, &view, asked);
    let_pass(20).await;
    assert!(stream.eyes(2_000_000).unwrap().contains("the mug"));
    let asks = model.asked();
    let last = &asks.last().unwrap();
    assert!(last.words.contains("You have no picture now"));
    assert!(
        last.words
            .contains("only their word begins it again, not you")
    );
    assert!(
        last.words
            .contains("your voice takes that one picture and answers")
    );
    assert!(!last.words.contains("Your eyes: on"));
    assert!(last.messages.last().unwrap()["content"].is_string());
}

#[tokio::test]
async fn eyes_shut_by_the_gate_never_offers_the_talk_a_picture() {
    for reason in ["slide", "mute", "desk"] {
        let model = Scripted::new(vec![Turn::says(&[RECORD])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let world = json!({"signals":{"camera":reason=="desk", "eyes_shut":{"why":reason}}});
        let mut view = crate::stream::view(Some(&world), Some(true));
        // The direct gate reader can hear the close before the world does.
        view.closed = true;
        stream.poll(2_000_000, &view, Fresh::default());
        tokio::task::yield_now().await;
        let asks = model.asked();
        assert_eq!(asks.len(), 1);
        assert!(!asks[0].words.contains("takes that one picture"));
    }
}
mod found_before;
mod gap;
mod hello;
mod night;
mod promises;
mod room;
mod shut;
mod still;
mod told;
mod waited;
mod wake;
mod which;

#[tokio::test]
async fn the_skill_question_has_the_filtered_room_and_actual_elapsed_time() {
    use crate::stream::{Owed, OwedFrom};
    let water = skill("sip-of-water", "After a long sit.", &[], false);
    let (model, mut stream) = Picks::stream(&[], &[water]);
    let mut world = json!({
        "someone_talking": true, "conversation_open": true, "focus": "notebook",
        "people": [{"track":"t1", "photo":"hidden-picture", "person":"hidden-id"}],
        "signals":{"desk":{"state":"leaning_in","since_us":100_000_000,"sitting_since_us":100_000_000}},
        "air":{"feel":"stuffy","since_us":100_000_000,"stuffy_since_us":100_000_000}
    });
    let view = |world: &serde_json::Value| View {
        now: pai_mind::now::Now::of(world),
        picture: picture(world),
        world: world.clone(),
        timers: "A timer is due in 12 s.\n".into(),
        waits_for: Some(pai_msgs::TalkWait {
            what: "their answer".into(),
            since_us: 100_000_000,
        }),
        owes: vec![Owed {
            words: "which train?".into(),
            since_us: 100_000_000,
            from: OwedFrom::Web,
            what: vec![],
            care: false,
        }],
        ..awake()
    };
    picked(&mut stream, 113_000_000, &view(&world), Fresh::default()).await;
    let text = model.asked().pop().unwrap();
    for fact in [
        "notebook",
        "\"conversation_open\":true",
        "A timer is due in 12 s.",
        "which train?",
        "waiting for their answer, for 13 s",
        "leaned in close for 13 s",
        "stuffy for 13 s",
    ] {
        assert!(text.contains(fact), "{fact} missing from {text}");
    }
    assert!(!text.contains("hidden-picture") && !text.contains("hidden-id"));
    picked(&mut stream, 114_000_000, &view(&world), Fresh::default()).await;
    assert_eq!(model.asked().len(), 1);
    // The lamp's own reply can open the conversation. It is evidence for
    // the next question, never a reason to ask a second time by itself.
    world["conversation_open"] = json!(false);
    picked(&mut stream, 115_000_000, &view(&world), Fresh::default()).await;
    assert_eq!(model.asked().len(), 1);
    world["signals"]["eyes_shut"] = json!({"why":"desk","since_us":115_000_001});
    picked(&mut stream, 116_000_000, &view(&world), Fresh::default()).await;
    assert!(!model.asked().last().unwrap().contains("notebook"));
}

#[tokio::test]
async fn the_skill_question_separates_a_request_from_a_start_and_an_end() {
    let page = skill("desk-plan", "Their plan.", &[], true);
    let (model, mut stream) = Picks::stream(
        &["desk-plan", r#"{"goal":"Read the plan","then":"summary"}"#],
        &[page],
    );
    // Poll up to the job question, then advance the scene clock before
    // collecting its answer. No work has been issued during this interval.
    let view = awake();
    for _ in 0..20 {
        if model.asked().len() == 2 {
            break;
        }
        let out = stream.poll(51_000_000, &view, Fresh::default());
        assert!(!out.iter().any(|one| matches!(one, Out::Fits(_))));
        tokio::task::yield_now().await;
    }
    assert_eq!(model.asked().len(), 2);
    let picks = picked(&mut stream, 60_000_000, &view, Fresh::default()).await;
    assert_eq!(picks.len(), 1);
    let job = picks[0].skill_request().unwrap();
    // The safety cut still sees what the picker knew at 51 s. History
    // below counts the actual request from 60 s, even after the wait.
    assert_eq!(job.at_us, 51_000_000);
    assert_eq!(job.words, "Read the plan");
    let ask = job.id;
    for (n, (status, wait, phrase)) in [
        ("started", Some("turn"), "waiting to start"),
        (
            "started",
            Some("person"),
            "Task status: waiting for an answer.",
        ),
        ("started", None, "First seen running 0 s ago"),
        (
            "started",
            Some("person"),
            "Task status: waiting for an answer.",
        ),
        ("done", None, "Reported completed 0 s ago"),
        ("done", None, "Reported completed 1 s ago"),
    ]
    .into_iter()
    .enumerate()
    {
        let work = json!({"id":1,"skill":"desk-plan","line_us":60_000_000,"ask":ask,"status":status,"waits_for":wait});
        let view = View {
            works: serde_json::from_value(json!({"store_id":"5".repeat(32),"tasks":[work]}))
                .unwrap(),
            due: vec![format!("event {n}")],
            ..awake()
        };
        picked(
            &mut stream,
            61_000_000 + n as u64 * 1_000_000,
            &view,
            Fresh::default(),
        )
        .await;
        let text = model.asked().pop().unwrap();
        assert!(
            text.contains(&format!(
                "desk-plan: you asked to start it {} s ago.",
                n + 1
            )),
            "{text}"
        );
        assert!(text.contains(phrase), "{text}");
        assert!(
            !text.contains("The most recent of these was desk-plan"),
            "{text}"
        );
        if wait.is_some() {
            assert!(!text.contains("Task status: running"), "{text}");
        }
        // The first observation can already be a question. A later wait
        // preserves a real start without dating it from the earlier wait.
        assert_eq!(text.contains("First seen running"), n >= 2, "{text}");
        if n >= 2 {
            assert!(
                text.contains(&format!("First seen running {} s ago.", n - 2)),
                "{text}"
            );
        }
        assert_eq!(
            text.contains("Reported completed"),
            status == "done",
            "{text}"
        );
    }
}

#[tokio::test]
async fn a_refused_page_request_is_still_told_with_the_next_choice() {
    let page = skill("desk-plan", "Their plan.", &[], true);
    let (model, mut stream) = Picks::stream(&["desk-plan", r#"{"goal":"Read the plan"}"#], &[page]);
    let picks = picked(&mut stream, 60_000_000, &awake(), Fresh::default()).await;
    let ask = picks[0].skill_request().unwrap().id;
    let fresh = Fresh {
        did: vec![crate::stream::Did {
            ask,
            at_us: 60_500_000,
            what: "desk-plan".into(),
            went: "failed, busy".into(),
        }],
        ..Fresh::default()
    };
    let view = View {
        due: vec!["the morning".into()],
        ..awake()
    };
    picked(&mut stream, 62_000_000, &view, fresh).await;
    let text = model.asked().pop().unwrap();
    assert!(text.contains("Reported failed, busy 1 s ago."), "{text}");
    assert!(
        !text.contains("First seen running") && !text.contains("Reported completed"),
        "{text}"
    );
}

#[tokio::test]
async fn an_earlier_completed_job_is_not_the_end_of_the_new_request() {
    let page = skill("desk-plan", "Their plan.", &[], true);
    let (model, mut stream) = Picks::stream(&["desk-plan", r#"{"goal":"Read the plan"}"#], &[page]);
    picked(&mut stream, 60_000_000, &awake(), Fresh::default()).await;
    let view = View {
        works: serde_json::from_value(json!({"store_id":"5".repeat(32),"tasks":[
            {"id":1,"skill":"desk-plan","ask":"different","status":"done","line_us":1_000_000}
        ]}))
        .unwrap(),
        due: vec!["the morning".into()],
        ..awake()
    };
    picked(&mut stream, 62_000_000, &view, Fresh::default()).await;
    let text = model.asked().pop().unwrap();
    assert!(
        text.contains("desk-plan: you asked to start it 2 s ago. No end reported."),
        "{text}"
    );
    assert!(
        text.contains("desk-plan: task requested 1 min ago, status completed."),
        "{text}"
    );
    assert!(!text.contains("Reported completed"), "{text}");
}

#[tokio::test]
async fn said_to_reaches_the_step_from_the_bus_or_world_without_importing_words() {
    for source in ["verdict", "heard", "judged"] {
        let model = Scripted::new(vec![
            Turn::says(&[NOTED]),
            Turn::says(&[NOTED]),
            Turn::says(&[NOTED]),
        ]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut view = awake();
        stream.poll(1_000_000, &view, Fresh::default());
        let mut fresh = heard_words("l-1", "Who is this?");
        let called = json!({"open":false});
        match source {
            "verdict" => fresh.judged(
                serde_json::from_value(json!({
                    "line":"l-1","at_us":1_000_001,"settled":true,"waited_ms":300,
                    "called":called,"said_to":"phone"
                }))
                .unwrap(),
            ),
            _ => {
                let mut entry = json!({"n":1,"kind":source,"ref":"l-1","said_to":"phone"});
                entry[source] = if source == "heard" {
                    json!({"called":called,"words":"private words"})
                } else {
                    called
                };
                view.world = json!({"happened":{"entries":[entry,{"kind":"heard","ref":"other","said_to":"pet","heard":{"called":{"open":false},"words":"unrelated"}}]}});
            }
        }
        stream.poll(1_000_001, &view, fresh);
        let now = asks_until(&mut stream, &model, 1).await;
        assert!(
            now.contains("said on the phone") && now.contains("Who is this?"),
            "{source}: {now}"
        );
        let past = asks_until(&mut stream, &model, 2).await;
        assert!(
            past.contains("said on the phone: \"Who is this?\""),
            "{source}: {past}"
        );
        assert!(
            !past.contains("private words")
                && !past.contains("unrelated")
                && !past.contains("said to a pet")
        );
    }
}

/// A stop and a "wait" open nothing. In the very moment in which one comes it isn't told like a line for somebody else, nor
/// where its better words come later (Stage on #13006, 27 Dec).
#[tokio::test]
async fn a_stop_in_the_moment_itself_was_said_to_the_lamp() {
    for (kind, told) in [(Some("stop"), true), (Some("pause"), true), (None, false)] {
        let model = Scripted::new((0..3).map(|_| Turn::says(&[NOTED])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        stream.poll(1_000_000, &awake(), Fresh::default());
        let mut fresh = heard_words("l-1", "Stop it now.");
        let mut verdict = json!({"line": "l-1", "at_us": 1_000_001, "settled": true,
            "waited_ms": 300, "called": {"open": false}});
        if let Some(kind) = kind {
            verdict["kind"] = json!(kind);
        }
        fresh.judged(serde_json::from_value(verdict).unwrap());
        stream.poll(1_000_001, &awake(), fresh);
        let now = asks_until(&mut stream, &model, 1).await;
        assert!(now.contains("Stop it now."), "{now}");
        let to_it = "said to you, to stop or to wait";
        assert_eq!(now.contains(to_it), told, "{kind:?}: {now}");
        let again = crate::stream::Again {
            line: "l-1".into(),
            told: r#"{"words":"Stop it right now."}"#.into(),
            words: Some("Stop it right now.".into()),
            first: None,
        };
        let fresh = Fresh {
            again: vec![again],
            ..Fresh::default()
        };
        stream.poll(1_000_002, &awake(), fresh);
        let later = asks_until(&mut stream, &model, 2).await;
        let better = format!("{to_it}: \"Stop it right now.\"");
        assert_eq!(later.contains(&better), told, "{kind:?}: {later}");
    }
}

/// The bus keeps the newest verdict alone. A stop whose own was missed is known by the world's list, wherever it stands
/// there; a line that opened nothing and says no more is none.
#[tokio::test]
async fn a_stop_whose_verdict_was_missed_is_known_by_the_worlds_list() {
    for (source, to_it) in [
        ("heard", Some(true)),
        ("judged", Some(true)),
        ("heard", Some(false)),
        ("heard", None),
    ] {
        let model = Scripted::new((0..2).map(|_| Turn::says(&[NOTED])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut view = awake();
        stream.poll(1_000_000, &view, Fresh::default());
        let called = json!({"open": false});
        let mut entry = json!({"n": 1, "kind": source, "ref": "l-1", "to_the_lamp": to_it});
        entry[source] = match source {
            "heard" => json!({"called": called, "words": "Stop it now."}),
            _ => called,
        };
        view.world = json!({"happened": {"n": 1, "entries": [entry]}});
        stream.poll(1_000_001, &view, heard_words("l-1", "Stop it now."));
        let now = asks_until(&mut stream, &model, 1).await;
        let told = now.contains("said to you, to stop or to wait");
        assert_eq!(told, to_it == Some(true), "{source} {to_it:?}: {now}");
    }
}

/// The last word on a line counts, in the same look or in a later one: what was taken for a stop and wasn't is none any more
/// (Stage on #13006, 27 Dec).
#[tokio::test]
async fn a_correction_in_the_worlds_list_takes_a_stop_back() {
    let stop = json!({"n": 1, "kind": "heard", "ref": "l-1", "to_the_lamp": true,
        "heard": {"called": {"open": false}, "words": "Stop it now."}});
    let no = json!({"n": 2, "kind": "judged", "ref": "l-1", "to_the_lamp": false, "said_to": "person",
        "judged": {"open": false}});
    let list = |entries: &[&serde_json::Value]| json!({"happened": {"n": entries.len(), "entries": entries}});
    let to_it = "said to you, to stop or to wait";
    for at_once in [true, false] {
        let model = Scripted::new((0..3).map(|_| Turn::says(&[NOTED])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut view = awake();
        stream.poll(1_000_000, &view, Fresh::default());
        if !at_once {
            view.world = list(&[&stop]);
            stream.poll(1_000_001, &view, heard_words("l-1", "Stop it now."));
            assert!(asks_until(&mut stream, &model, 1).await.contains(to_it));
        }
        view.world = list(&[&stop, &no]);
        let fresh = match at_once {
            true => heard_words("l-1", "Stop it now."),
            false => heard_words("l-2", "Nice."),
        };
        stream.poll(1_000_002, &view, fresh);
        let now = asks_until(&mut stream, &model, 2 - usize::from(at_once)).await;
        assert!(!now.contains(to_it), "at once {at_once}: {now}");
        assert!(
            now.contains("said to somebody else"),
            "at once {at_once}: {now}"
        );
    }
}

/// Nor does whom it was for stand against the last word, a look later too.
#[tokio::test]
async fn a_correction_in_the_worlds_list_says_anew_for_whom_a_line_was() {
    let one = json!({"n": 1, "kind": "heard", "ref": "l-1", "to_the_lamp": false, "said_to": "person",
        "heard": {"called": {"open": false}, "words": "Turn it off."}});
    let judged = |rest: serde_json::Value| {
        let mut entry = json!({"n": 2, "kind": "judged", "ref": "l-1"});
        (entry.as_object_mut().unwrap()).extend(rest.as_object().unwrap().clone());
        entry
    };
    for (last, told) in [
        (
            json!({"to_the_lamp": false, "said_to": "radio", "judged": {"open": false}}),
            "heard from a radio",
        ),
        (
            json!({"to_the_lamp": true, "judged": {"open": true, "why": "for_me"}}),
            "they said",
        ),
        (
            json!({"to_the_lamp": true, "judged": {"open": false}}),
            "said to you, to stop or to wait",
        ),
    ] {
        let model = Scripted::new((0..3).map(|_| Turn::says(&[NOTED])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut view = awake();
        stream.poll(1_000_000, &view, Fresh::default());
        view.world = json!({"happened": {"n": 1, "entries": [&one]}});
        stream.poll(1_000_001, &view, heard_words("l-1", "Turn it off."));
        asks_until(&mut stream, &model, 1).await;
        view.world = json!({"happened": {"n": 2, "entries": [&one, judged(last)]}});
        stream.poll(1_000_002, &view, heard_words("l-2", "Nice."));
        let now = asks_until(&mut stream, &model, 2).await;
        let line = format!("- {told}: \"Turn it off.\"");
        assert!(now.contains(&line), "{line}\n{now}");
    }
}

#[tokio::test]
async fn said_to_keeps_the_newest_judgments_across_repeated_looks_at_a_full_world() {
    let full = pai_msgs::WorldHappened::ENTRIES_MOST;
    let entries: Vec<_> = (1..=full).map(|n| json!({
        "n":n,"kind":"judged","ref":format!("l-{n}"),"judged":{"open":false},"said_to":"phone"
    })).collect();
    let mut view = awake();
    view.world = json!({"happened":{"n":full,"entries":entries}});
    // Both ends of thought's own history must stay, even when world has more.
    for (looks, line) in [(2, full - crate::stream::MOST_KEPT + 1), (4, full)] {
        let model = Scripted::new(vec![Turn::says(&[NOTED]), Turn::says(&[NOTED])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        for look in 1..looks {
            stream.poll(1_000_000 + look, &view, Fresh::default());
        }
        stream.poll(
            1_000_000 + looks,
            &view,
            heard_words(&format!("l-{line}"), "Where are you?"),
        );
        let told = asks_until(&mut stream, &model, 1).await;
        assert!(
            told.contains("said on the phone"),
            "after {looks} looks: {told}"
        );
    }
}

/// A skill is asked for as somebody pauses, and picked as they speak on: "no music tonight" isn't whole yet.
#[tokio::test]
async fn no_skill_begins_in_the_middle_of_what_somebody_says() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, mut stream) = Picks::stream(&["sip-of-water"], &[water]);
    let view = |state: &str| {
        let world = json!({"turn": {"state": state, "since_us": 119_000_000}});
        View {
            now: pai_mind::now::Now::of(&world),
            world,
            ..awake()
        }
    };
    asks_a_skill(&mut stream, 120_000_000, &view("pausing")).await;
    // The question is out, and no answer of it was read yet.
    for _ in 0..50 {
        if !model.asked().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert_eq!(model.asked().len(), 1, "asked as they paused");
    let mid = picked(&mut stream, 120_500_000, &view("resumed"), Fresh::default()).await;
    assert!(mid.is_empty(), "begun while they speak");
    let after = picked(&mut stream, 121_000_000, &view("ended"), Fresh::default()).await;
    assert_eq!(after.len(), 1, "it isn't lost");
    assert_eq!(model.asked().len(), 1, "nor asked anew");
}

/// The same, asked and answered while one line goes on.
#[tokio::test]
async fn no_skill_begins_when_asked_for_in_the_middle_of_a_line() {
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (_, mut stream) = Picks::stream(&["sip-of-water"], &[water]);
    let world = json!({"turn": {"state": "speaking", "since_us": 119_000_000}});
    let view = View {
        now: pai_mind::now::Now::of(&world),
        world,
        ..awake()
    };
    let mid = picked(&mut stream, 120_000_000, &view, Fresh::default()).await;
    assert!(mid.is_empty(), "begun while they speak");
}

/// `pai-hear` tells the end of a line first, and what was said only once it is read. A skill that was ready
/// while they spoke waits for that too: their words may say no to it. A line with none leaves it standing.
#[tokio::test]
async fn no_skill_begins_between_the_end_of_a_line_and_its_words() {
    for (asked_in, words) in [("pausing", true), ("speaking", true), ("pausing", false)] {
        let water = skill("sip-of-water", "A hint to drink.", &[], false);
        let (_, mut stream) = Picks::stream(&["sip-of-water", "none"], &[water]);
        // As `pai-world` tells it: `turn` is gone once the line is over, and `signals.turn` stays.
        let view = |state: &str, words: Option<bool>| {
            let mut turn = json!({"line": "line-3", "state": state, "since_us": 119_000_000});
            if let Some(words) = words {
                turn["words"] = json!(words);
            }
            let mut world = json!({"signals": {"turn": turn}});
            if state != "ended" {
                world["turn"] = json!({"state": state, "since_us": 119_000_000});
            }
            View {
                now: pai_mind::now::Now::of(&world),
                world,
                ..awake()
            }
        };
        let quiet = Fresh::default;
        for (at_us, view, what) in [
            (120_000_000, view(asked_in, None), "as it is asked for"),
            (120_500_000, view("resumed", None), "as they go on"),
            (121_000_000, view("ended", None), "over, and not read yet"),
        ] {
            let begun = picked(&mut stream, at_us, &view, quiet()).await;
            assert!(begun.is_empty(), "{what} ({asked_in})");
        }
        let read = view("ended", Some(words));
        if words {
            let line = Fresh {
                heard: vec![crate::stream::Heard {
                    at_us: 120_900_000,
                    line: "line-3".to_owned(),
                    text: "No, not now.".to_owned(),
                    read: "No, not now.".to_owned(),
                    to_lamp: Some(true),
                }],
                ..heard("No, not now.")
            };
            let begun = picked(&mut stream, 121_300_000, &read, line).await;
            assert!(begun.is_empty(), "they said no ({asked_in})");
        } else {
            let begun = picked(&mut stream, 121_300_000, &read, quiet()).await;
            assert_eq!(begun.len(), 1, "nothing was said, so it stands");
        }
    }
}

/// Which skill, then which of its steps: only the pick waits for the end of the line, not the next question.
#[tokio::test]
async fn while_somebody_speaks_the_question_goes_on_and_its_skill_waits() {
    let stretch = skill("stretch", "For a stiff back.", &["neck", "back"], false);
    let (model, mut stream) = Picks::stream(&["stretch", "back"], &[stretch]);
    let view = |turn: serde_json::Value| View {
        world: json!({"signals": {"turn": turn}}),
        ..awake()
    };
    let speaks = view(json!({"line": "line-3", "state": "speaking", "since_us": 119_000_000}));
    let begun = picked(&mut stream, 120_000_000, &speaks, Fresh::default()).await;
    assert!(begun.is_empty());
    assert_eq!(model.asked().len(), 2, "both were asked meanwhile");
    let over = json!({"line": "line-3", "state": "ended", "since_us": 121_000_000, "words": false});
    let begun = picked(&mut stream, 121_000_000, &view(over), Fresh::default()).await;
    assert_eq!(begun[0].step.as_deref(), Some("back"));
    assert_eq!(model.asked().len(), 2);
}

/// One knock and a quiet minute is one knock: the next isn't the sixty-fifth of its kind (27 Dec).
#[tokio::test]
async fn a_sound_with_a_quiet_minute_behind_it_is_told_as_one_sound() {
    let rests = "seeing: a desk\nthought: he works\nactions: none\n";
    let model = Scripted::new((0..6).map(|_| Turn::says(&[rests])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let knock = Fresh {
        events: vec!["sudden_sound".into()],
        ..Fresh::default()
    };
    stream.poll(1_000_000, &awake(), knock.clone());
    for at in 2..=5 {
        until_said(&mut stream, at * 1_000_000, &awake()).await;
    }
    stream.poll(5_500_000, &awake(), knock);
    until_said(&mut stream, 6_000_000, &awake()).await;
    until_said(&mut stream, 7_000_000, &awake()).await;
    let history = stream.history();
    assert_eq!(
        history[0].0,
        "At 09:32 on Tuesday:\n  - sudden_sound\n  - then nothing new for 4 moments"
    );
    assert!(
        history.iter().all(|(words, _)| !words.contains("alike")),
        "{history:?}"
    );
}

/// An act that goes on for half an hour is told with its end, and not as one minute of it.
#[tokio::test]
async fn an_act_done_for_half_an_hour_is_told_until_its_last() {
    let model = Scripted::new(
        (0..8)
            .map(|_| Turn::says(&["seeing: a desk\nactions:\n- act: sway\n"]))
            .collect(),
    );
    let mut stream = Stream::new(model.clone(), "opening".into());
    let at = |minute: u64| View {
        time: format!("10:{minute:02} on Tuesday"),
        ..beside()
    };
    stream.poll(1_000_000, &at(0), Fresh::default());
    for step in 1..=6 {
        let now_us = step * 300_000_000;
        until_said(&mut stream, now_us, &at(step * 5)).await;
        let swayed = Fresh {
            did: vec![crate::stream::Did {
                at_us: now_us + 10,
                ask: format!("{step}-0"),
                what: "act".into(),
                went: "did, your ask".into(),
            }],
            ..Fresh::default()
        };
        stream.poll(now_us + 10, &at(step * 5), swayed);
    }
    until_said(&mut stream, 2_100_000_000, &at(35)).await;
    let history = stream.history();
    let words = &history.last().unwrap().0;
    assert!(words.starts_with("At 10:"), "{words}");
    assert!(
        words.lines().next().unwrap().contains(", until 10:"),
        "{words}"
    );
    assert!(
        words.contains("your act: act sway (did, your ask"),
        "{words}"
    );
}

/// What it chose to say as somebody came names their visit, kept until they turn or not: it may be their hello. Not once the
/// lamp has said something to them.
#[tokio::test]
async fn first_words_name_the_visit_they_may_greet_in() {
    for spoken in [false, true] {
        let visit = json!({"id": "visit-7-f1", "spoken": spoken});
        let view = View {
            world: json!({"people": [{"visit": visit}]}),
            ..awake()
        };
        let (_model, mut stream, _) = keeping(&view).await;
        let turned = Fresh {
            turned: true,
            ..Fresh::default()
        };
        let mut out = stream.poll(2_500_000, &view, turned);
        out.extend(until_said(&mut stream, 2_600_000, &view).await);
        let acts = said(&out);
        let [act] = acts.as_slice() else {
            panic!("{out:?}");
        };
        act.check().unwrap();
        let named = act.names(pai_msgs::ActRequest::MAY_TELL);
        assert_eq!(named, if spoken { vec![] } else { vec!["visit-7-f1"] });
    }
}

fn one(at_us: u64) -> Fresh {
    let frame = Frame {
        at_us,
        jpeg: format!("p {at_us}").into_bytes(),
        changed_pct: Some(0),
        large: None,
        pose: None,
    };
    Fresh {
        frames: vec![frame],
        ..Fresh::default()
    }
}

const TYPES: &str = "seeing: somebody at the desk, typing\nlistening: nothing\nactions: none\n";

/// A face the memory puts a name to between two steps is the same one, and so is one it has no name for just then.
#[tokio::test]
async fn whoever_is_recognised_is_nobody_else() {
    let of = |person: Option<&str>| View {
        world: json!({"people": [{"face": {"n": 4}, "person": person}]}),
        ..awake()
    };
    for (first, then) in [(None, Some("ana")), (Some("ana"), None)] {
        let model = Scripted::new((0..8).map(|_| Turn::says(&[TYPES])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        for (at, view) in [(10_000_000, of(first)), (20_000_000, of(then))] {
            stream.poll(at, &view, one(at));
            until_said(&mut stream, at + 1, &view).await;
            until_said(&mut stream, at + 2, &view).await;
        }
        let asked = model.asked();
        assert!(
            asked.iter().any(|ask| ask.words.contains("Two pictures")),
            "{first:?} {then:?}"
        );
    }
}

/// The camera has no picture any more, and a step that was shown one is still under way: what it says of it doesn't
/// bring that picture back.
#[tokio::test]
async fn a_step_under_way_brings_no_picture_back() {
    let model = Scripted::new((0..40).map(|_| Turn::says(&[TYPES])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(10_000_000, &awake(), one(10_000_000));
    stream.no_picture();
    until_said(&mut stream, 10_000_001, &awake()).await;
    until_said(&mut stream, 10_000_002, &awake()).await;
    let before = model.asked().len();
    stream.poll(20_000_000, &awake(), one(20_000_000));
    until_said(&mut stream, 20_000_001, &awake()).await;
    until_said(&mut stream, 20_000_002, &awake()).await;
    let asked = model.asked();
    assert!(
        asked[before..]
            .iter()
            .any(|ask| ask.words.contains("newest picture"))
    );
    assert!(
        !asked[before..]
            .iter()
            .any(|ask| ask.words.contains("Two pictures"))
    );
}

/// Somebody waits for what was begun by their words: that step goes by what the one before it saw. The one after it looks again, also when
/// they go on talking, and whoever has come since is looked at.
#[tokio::test]
async fn a_line_is_heard_by_what_it_saw_just_before_and_the_next_step_looks_again() {
    let model = Scripted::new((0..8).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let with = |tracks: &[u64]| {
        let people: Vec<serde_json::Value> = (tracks.iter())
            .map(|n| json!({"face": {"n": n}, "person": null}))
            .collect();
        View {
            people: u8::try_from(tracks.len()).unwrap(),
            world: json!({"people_in_view": tracks.len(), "people": people}),
            ..awake()
        }
    };
    let seen = |at_us: u64, lines: Fresh| Fresh {
        frames: vec![Frame {
            at_us,
            jpeg: vec![1],
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..lines
    };
    // As the world and the verdict tell it: the call by itself, and the line known as said to it.
    let to_it = |words: &str| Fresh {
        called: vec![(
            "line-3".into(),
            pai_msgs::Called {
                open: true,
                why: Some(pai_msgs::CalledWhy::Name),
            },
        )],
        ..heard(words)
    };
    let steps = [
        (with(&[1]), Fresh::default()),
        (with(&[1]), to_it("it was a long day")),
        (with(&[1]), called("and the train was late")),
        (with(&[1, 2]), called("hello you two")),
        // Said turned to it: the event has the line.
        (with(&[1, 2]), called("we are off to the lake")),
        (with(&[1, 2]), Fresh::default()),
    ];
    for (n, (view, lines)) in (1_u64..).zip(steps) {
        let now_us = n * 4_000_000;
        stream.poll(now_us, &view, seen(now_us - 100_000, lines));
        let_pass(20).await;
        stream.poll(now_us + 1_000, &view, Fresh::default());
        let_pass(20).await;
    }
    let asked = model.asked();
    let told: Vec<(String, usize)> = (asked.iter())
        .map(|ask| match &ask.messages.last().unwrap()["content"] {
            serde_json::Value::Array(parts) => (
                parts[0]["text"].as_str().unwrap().to_owned(),
                parts.len() - 1,
            ),
            words => (words.as_str().unwrap().to_owned(), 0),
        })
        .collect();
    let of = |line: &str| told.iter().find(|(words, _)| words.contains(line)).unwrap();
    let first = of("it was a long day");
    assert_eq!(first.1, 0, "{}", first.0);
    assert!(
        first
            .0
            .contains("No picture from your camera comes with this moment.\nWhat you saw before, ")
    );
    assert!(of("hello you two").1 > 0, "somebody new has come");
    assert_eq!(of("we are off to the lake").1, 0, "said facing it");
    let blind: Vec<bool> = told.iter().map(|(_, pictures)| *pictures == 0).collect();
    assert!(!blind.windows(2).any(|two| two[0] && two[1]), "{blind:?}");
}

/// Two others talk, and then something falls: that began the step and not their words, so it looks. So it does where somebody asks what it was.
#[tokio::test]
async fn what_happens_beside_a_talk_is_looked_at() {
    let crash = "a loud crash (sound-9)";
    let others = Fresh {
        events: vec![crash.into()],
        cause_id: Some("sound-9".into()),
        to_look_at: true,
        ..heard("did you see the game")
    };
    let asks = Fresh {
        events: vec![crash.into(), "called (line-3)".into()],
        to_look_at: true,
        ..called("what was that")
    };
    for falls in [others, asks] {
        let model = Scripted::new((0..3).map(|_| Turn::says(&[RECORD])).collect());
        let mut stream = Stream::new(model.clone(), "opening".into());
        let view = View {
            people: 1,
            world: json!({"people_in_view": 1, "people": [{"face": {"n": 1}, "person": null}]}),
            ..awake()
        };
        for (n, fresh) in (1_u64..).zip([Fresh::default(), falls]) {
            let now_us = n * 4_000_000;
            let frame = Frame {
                at_us: now_us - 100_000,
                jpeg: vec![1],
                changed_pct: None,
                large: None,
                pose: None,
            };
            stream.poll(
                now_us,
                &view,
                Fresh {
                    frames: vec![frame],
                    ..fresh
                },
            );
            let_pass(20).await;
            stream.poll(now_us + 1_000, &view, Fresh::default());
            let_pass(20).await;
        }
        let asked = model.asked();
        let moments = asked
            .iter()
            .map(|ask| &ask.messages.last().unwrap()["content"]);
        let falls =
            (moments.into_iter()).find(|moment| moment.to_string().contains("a loud crash"));
        assert!(falls.unwrap().is_array(), "it looks: {falls:?}");
    }
}

/// Alone, a line begins a step whoever it is for. Nobody said it to the lamp as far as it knows, so it looks who is there.
#[tokio::test]
async fn a_voice_in_an_empty_room_is_looked_for() {
    let model = Scripted::new((0..3).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    let view = View {
        nobody_here: true,
        world: json!({"people_in_view": 0, "people": []}),
        ..awake()
    };
    let voice = Fresh {
        stirred: true,
        stirred_id: Some("line-3".into()),
        ..heard("where did I put it")
    };
    for (n, fresh) in (1_u64..).zip([Fresh::default(), voice]) {
        let now_us = n * 4_000_000;
        let frame = Frame {
            at_us: now_us - 100_000,
            jpeg: vec![1],
            changed_pct: None,
            large: None,
            pose: None,
        };
        let fresh = Fresh {
            frames: vec![frame],
            ..fresh
        };
        stream.poll(now_us, &view, fresh);
        let_pass(20).await;
        stream.poll(now_us + 1_000, &view, Fresh::default());
        let_pass(20).await;
    }
    let asked = model.asked();
    let contents = asked
        .iter()
        .map(|ask| &ask.messages.last().unwrap()["content"]);
    let voice = (contents.into_iter()).find(|one| one.to_string().contains("where did I put it"));
    assert!(voice.unwrap().is_array(), "it looks: {voice:?}");
}

/// Somebody waits for what comes of their words: the step is asked for its actions first, and its move and its light go out while it still
/// writes the rest. Once, and the record behind them is as whole as ever.
#[tokio::test]
async fn what_it_does_about_their_words_goes_out_before_the_record_is_whole() {
    let eleven = "seeing: somebody at the desk\nlistening: for me: a long day\nthe people: one\nthe mood: still\nawareness: tired\nthought: \
                  a long day\nattending: nothing\nhabits: nothing\naction selection: come close\nlearning: nothing\nmy notes: nothing";
    let to_it = |words: &str| Fresh {
        called: vec![(
            "line-3".into(),
            pai_msgs::Called {
                open: true,
                why: Some(pai_msgs::CalledWhy::Name),
            },
        )],
        ..heard(words)
    };
    let view = View {
        people: 1,
        faced: true,
        world: json!({"people_in_view": 1, "facing_lamp": 1, "conversation_open": true,
            "people": [{"face": {"n": 1}, "person": null}],
            "self": {"light": {"on": true, "colour": "warm", "level": 3, "whose": "person", "drawn": true}}}),
        ..awake()
    };
    // Said facing it, with no name and no verdict yet.
    let faces_it = |words: &str| Fresh {
        new: true, // as `faced_line` is
        ..called(words)
    };
    for (acts, by_name, early, late) in [
        (
            "- act: lean\n- light: warm {\"seconds\": 60}\n- note: today: a long day",
            true,
            2,
            0,
        ),
        // A step of light goes early where the light is still the one it was told of, and else not at all; what stands behind it keeps its number.
        ("- light: dimmer {\"seconds\": 60}\n- act: lean", true, 2, 0),
        ("- light: dimmer {\"seconds\": 61}\n- act: lean", true, 0, 1),
        // What the voice does is taken out in the part as in the whole.
        ("- act: lean\n- talk: ask what kept them", true, 1, 0),
        // A move they asked for is the voice's, and work waits for the whole.
        ("- act: lean\n- act: nod (asked)", true, 1, 0),
        ("- act: lean\n- web_search: why days feel long", true, 0, 1),
        ("none", true, 0, 0),
        ("- act: lean\n- light: warm {\"seconds\": 60}", false, 2, 0),
        // Not known yet whose line it is: a move they asked for is the voice's once it is, and the others keep their places.
        ("- act: lean\n- act: nod (asked)", false, 0, 1),
    ] {
        let first = format!("actions:\n{acts}\n");
        let first = first.replace("actions:\nnone", "actions: none");
        let model = Scripted::new(vec![
            Turn::says(&[RECORD]),
            Turn::says(&[&first, "seeing: some", &eleven["seeing: some".len()..]])
                .every(Duration::from_millis(60)),
            Turn::says(&[RECORD]),
        ]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let mut outs = Vec::new();
        let frame = |at_us: u64| Frame {
            at_us,
            jpeg: vec![1],
            changed_pct: None,
            large: None,
            pose: None,
        };
        let look = Fresh {
            frames: vec![frame(3_900_000)],
            ..Fresh::default()
        };
        stream.poll(4_000_000, &view, look);
        let_pass(20).await;
        let line = Fresh {
            frames: vec![frame(4_050_000)],
            ..match by_name {
                true => to_it("it was a long day"),
                false => faces_it("it was a long day"),
            }
        };
        outs.extend(stream.poll(4_100_000, &view, line));
        let mut by_now = view.clone();
        if acts.contains("61") {
            by_now.world["self"]["light"]["level"] = json!(2);
        }
        for n in 0..30 {
            let_pass(10).await;
            outs.extend(stream.poll(4_200_000 + n, &by_now, Fresh::default()));
        }
        let asked = model.asked();
        let about = |ask: &&pai_mind::model::Asked| ask.words.contains("it was a long day");
        assert!(
            asked
                .iter()
                .find(about)
                .is_some_and(|ask| { ask.words.ends_with("and the twelve lines behind them.\n") }),
            "{acts}"
        );
        let went: Vec<_> = (outs.iter())
            .filter_map(|out| match out {
                Out::Early(acts) => Some(acts.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        assert_eq!(went.len(), early, "{acts}: {outs:?}");
        let (step, gone) = (outs.iter())
            .find_map(|out| match out {
                Out::Step(step, finished) if step.answers.awareness == "tired" => {
                    Some((step, &finished.gone))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{acts}: no whole step in {outs:?}"));
        let early_at = outs.iter().position(|out| matches!(out, Out::Early(_)));
        let whole_at = (outs.iter())
            .position(|out| matches!(out, Out::Step(step, _) if step.answers.awareness == "tired"));
        assert!(
            early_at.is_none_or(|early| Some(early) < whole_at),
            "{acts}"
        );
        let rest = crate::stream::act_requests(step, 9_000_000);
        let shown =
            |act: &&pai_msgs::ActRequest| !gone.contains(&act.id) && !act.id.ends_with("-feel");
        let rest: Vec<_> = rest
            .iter()
            .filter(shown)
            .map(|act| act.action.kind)
            .collect();
        let seen = |kind: &&pai_msgs::ActionKind| {
            **kind == pai_msgs::ActionKind::Act || **kind == pai_msgs::ActionKind::Call
        };
        assert_eq!(rest.iter().filter(seen).count(), late, "{acts}: {rest:?}");
    }
}

/// The line breaks after the move has gone out: the move stays, and the step after it looks, and is told what the lamp did.
#[tokio::test]
async fn a_move_gone_out_before_the_answer_broke_is_known_to_the_next_step() {
    let mut breaks = Turn::says(&["actions:\n- act: lean\nseeing: some", "body"]);
    breaks.every = Duration::from_millis(40);
    breaks.end = End::Failed;
    let model = Scripted::new(vec![Turn::says(&[RECORD]), breaks, Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let view = View {
        people: 1,
        faced: true,
        world: json!({"people_in_view": 1, "conversation_open": true, "people": [{"face": {"n": 1}, "person": null}]}),
        ..awake()
    };
    let frame = |at_us: u64| Frame {
        at_us,
        jpeg: vec![1],
        changed_pct: None,
        large: None,
        pose: None,
    };
    let look = Fresh {
        frames: vec![frame(3_900_000)],
        ..Fresh::default()
    };
    stream.poll(4_000_000, &view, look);
    let_pass(20).await;
    let line = Fresh {
        frames: vec![frame(4_050_000)],
        new: true,
        ..called("it was a long day")
    };
    let mut outs = stream.poll(4_100_000, &view, line);
    let settle = || let_pass(10);
    for n in 0..20 {
        settle().await;
        outs.extend(stream.poll(4_200_000 + n, &view, Fresh::default()));
    }
    let went = (outs.iter()).find_map(|out| match out {
        Out::Early(acts) => Some(acts[0].id.clone()),
        _ => None,
    });
    let went = went.unwrap_or_else(|| panic!("nothing went early: {outs:?}"));
    assert!(
        outs.iter().any(|out| matches!(out, Out::Failed(..))),
        "{outs:?}"
    );
    let did = Fresh {
        did: vec![crate::stream::Did {
            at_us: 11_000_000,
            ask: went,
            what: "act.lean".into(),
            went: "did".into(),
        }],
        frames: vec![frame(11_900_000)],
        ..Fresh::default()
    };
    stream.poll(12_000_000, &view, did);
    settle().await;
    let asked = model.asked();
    let next = asked.last().unwrap();
    assert_eq!(asked.len(), 3);
    assert!(
        next.words.contains("your act: act lean (did)"),
        "{}",
        next.words
    );
    assert!(next.words.contains("it was a long day"), "{}", next.words);
    assert!(
        next.messages.last().unwrap()["content"].is_array(),
        "it looks"
    );
}

/// While it writes, its yes is taken back: the line was for somebody else after all, and what it had to say is its own again. The lean has
/// gone out, and doesn't go once more with the words, wherever it stands beside them.
#[tokio::test]
async fn a_yes_taken_back_while_it_writes_moves_it_no_second_time() {
    let behind = "seeing: a desk\nlistening: not for me: a long day\nthe people: two\nthe mood: still\nawareness: they talk\nthought: \
                  stay\nattending: nothing\nhabits: nothing\naction selection: lean\nlearning: nothing\nmy notes: nothing";
    for (acts, early) in [
        ("- act: lean\n- talk: ask what kept them", true),
        // The words stood before it: it would have gone with their number, so all of it waits.
        ("- talk: ask what kept them\n- act: lean", false),
    ] {
        let first = format!("actions:\n{acts}\nseeing: a");
        let model = Scripted::new(vec![
            Turn::says(&[RECORD]),
            Turn::says(&[&first, &behind["seeing: a".len()..]]).every(Duration::from_millis(400)),
            Turn::says(&[RECORD]),
        ]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let view = View {
            people: 2,
            conversation_open: true,
            world: json!({"people_in_view": 1, "conversation_open": true, "people": [{"face": {"n": 1}, "person": null}]}),
            ..awake()
        };
        let verdict = |open: bool| {
            let why = open.then_some(pai_msgs::CalledWhy::Name);
            vec![("line-3".to_owned(), pai_msgs::Called { open, why })]
        };
        let frame = |at_us: u64| Frame {
            at_us,
            jpeg: vec![1],
            changed_pct: None,
            large: None,
            pose: None,
        };
        let look = Fresh {
            frames: vec![frame(3_900_000)],
            ..Fresh::default()
        };
        stream.poll(4_000_000, &view, look);
        let_pass(20).await;
        let line = Fresh {
            frames: vec![frame(4_050_000)],
            called: verdict(true),
            new: true,
            ..heard("it was a long day")
        };
        let mut outs = stream.poll(4_100_000, &view, line);
        let mut taken_back = false;
        let began = Instant::now();
        let whole = |outs: &[Out]| {
            (outs.iter()).any(
                |out| matches!(out, Out::Step(step, _) if step.answers.awareness == "they talk"),
            )
        };
        for n in 0..500 {
            if whole(&outs) {
                break;
            }
            let_pass(10).await;
            let went = outs.iter().any(|out| matches!(out, Out::Early(_)));
            // The actions are there at 400 ms and the rest at 800.
            let written = began.elapsed() > Duration::from_millis(500);
            let now = (went || !early && written) && !taken_back;
            let fresh = match now {
                true => Fresh {
                    called: verdict(false),
                    ..Fresh::default()
                },
                false => Fresh::default(),
            };
            taken_back |= now;
            outs.extend(stream.poll(4_200_000 + n, &view, fresh));
        }
        let went: Vec<_> = (outs.iter())
            .filter_map(|out| match out {
                Out::Early(acts) => Some(acts.iter().map(|act| act.id.clone())),
                _ => None,
            })
            .flatten()
            .collect();
        assert_eq!(went.len(), usize::from(early), "{acts}");
        let (step, gone) = (outs.iter())
            .find_map(|out| match out {
                Out::Step(step, finished) if step.answers.awareness == "they talk" => {
                    Some((step, &finished.gone))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{acts}: no whole step in {outs:?}"));
        let rest = crate::stream::act_requests(step, 9_000_000);
        let rest: Vec<_> = rest.iter().filter(|act| !gone.contains(&act.id)).collect();
        let leans = |act: &&&pai_msgs::ActRequest| {
            act.action.what == "lean" || act.action.args.contains_key(pai_msgs::MindTalk::MOVES)
        };
        let once = 1 - went.len();
        assert_eq!(rest.iter().filter(leans).count(), once, "{acts}: {rest:?}");
        assert!(
            rest.iter().all(|act| !went.contains(&act.id)),
            "{acts}: a number twice"
        );
        assert!(
            rest.iter()
                .any(|act| act.action.kind == pai_msgs::ActionKind::Talk),
            "{acts}: its words still go"
        );
    }
}

/// Nobody waits for a step that has no words said to the lamp: once there are some it is let go for them. Theirs begins at once, by what the
/// step before it saw, and has all that the one let go was told. A step with their words ends, however much more is said.
#[tokio::test]
async fn a_step_nobody_waits_for_is_let_go_for_words_said_to_the_lamp() {
    let frame = |at_us: u64| Frame {
        at_us,
        jpeg: vec![1],
        changed_pct: None,
        large: None,
        pose: None,
    };
    let to_it = |id: &str, words: &str| Fresh {
        called: by_name(id).called,
        ..heard_words(id, words)
    };
    let view = View {
        people: 1,
        conversation_open: true,
        world: json!({"people_in_view": 1, "conversation_open": true, "people": [{"face": {"n": 1}, "person": null}]}),
        ..awake()
    };
    // What the slow step is told, and what comes meanwhile; whether the next one looks.
    let falls = Fresh {
        events: vec!["sudden_sound".into()],
        to_look_at: true,
        ..Fresh::default()
    };
    let not_known_yet = heard_words("l-1", "it was a long day");
    for (what, slow, comes, looks) in [
        (
            "nothing",
            Fresh::default(),
            to_it("l-1", "it was a long day"),
            false,
        ),
        // Something fell, and the step let go was to look at it: so does theirs.
        (
            "sudden_sound",
            falls,
            to_it("l-1", "it was a long day"),
            true,
        ),
        // Taken in before anybody had said whom they are for.
        ("it was a long day", not_known_yet, by_name("l-1"), false),
    ] {
        let model = Scripted::new(vec![
            Turn::says(&[RECORD]),
            Turn::says(&["seeing: a", " desk"]).every(Duration::from_secs(5)),
            Turn::says(&["actions: none\nseeing: a", " desk"]).every(Duration::from_millis(300)),
            Turn::says(&[RECORD]),
        ]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let look = Fresh {
            frames: vec![frame(3_900_000)],
            ..Fresh::default()
        };
        assert!(stream.poll(4_000_000, &view, look).is_empty(), "{what}");
        let_pass(30).await;
        let slow = Fresh {
            frames: vec![frame(4_050_000)],
            ..slow
        };
        let out = stream.poll(4_100_000, &view, slow);
        assert!(matches!(out.as_slice(), [Out::Step(..)]), "{what}: {out:?}");
        let_pass(30).await;
        let out = stream.poll(4_200_000, &view, comes);
        assert!(matches!(out.as_slice(), [Out::Cut(2)]), "{what}: {out:?}");
        assert!(stream.stepping(), "{what}: theirs begins at once");
        let_pass(30).await;
        // More words of theirs don't let it go.
        let more = stream.poll(4_300_000, &view, to_it("l-2", "and you?"));
        assert!(more.is_empty(), "{what}: {more:?}");
        let out = until_said(&mut stream, 4_400_000, &view).await;
        assert!(
            matches!(out.as_slice(), [Out::Step(step, _)] if step.id == "3"),
            "{what}: {out:?}"
        );
        let asked = model.asked();
        let theirs = &asked[2];
        assert!(
            theirs.words.contains("it was a long day"),
            "{what}: {}",
            theirs.words
        );
        assert!(
            what == "nothing" || theirs.words.contains(what),
            "{}",
            theirs.words
        );
        let pictures = theirs.messages.last().unwrap()["content"].is_array();
        assert_eq!(pictures, looks, "{what}");
        assert_eq!(
            theirs.words.contains("write your actions first"),
            !looks,
            "{what}"
        );
    }
}

/// People who talk to each other beside it, one of them with their face its way, end no step of its own: before the verdict is there nor by one
/// that says no. Nor does such a line get the quick step that only words to it get.
#[tokio::test]
async fn words_to_somebody_else_with_a_face_its_way_let_no_step_go() {
    let no = || {
        let called = pai_msgs::Called {
            open: false,
            why: None,
        };
        vec![("l-1".to_owned(), called)]
    };
    let line = || heard_words("l-1", "shall we eat");
    let faced = |fresh: Fresh| Fresh {
        events: vec!["faced_line (l-1)".into()],
        cause_id: Some("l-1".into()),
        new: true,
        ..fresh
    };
    let judged = |fresh: Fresh| Fresh {
        called: no(),
        ..fresh
    };
    let ways: [(&str, Vec<Fresh>); 4] = [
        ("nobody facing", vec![line()]),
        (
            "facing, no verdict yet, then no",
            vec![faced(line()), judged(Fresh::default())],
        ),
        ("facing, and with it the no", vec![judged(faced(line()))]),
        (
            "the no, then facing",
            vec![judged(line()), faced(Fresh::default())],
        ),
    ];
    let view = View {
        people: 1,
        world: json!({"people_in_view": 1, "people": [{"face": {"n": 1}, "person": null}]}),
        ..awake()
    };
    for (what, comes) in ways {
        let model = Scripted::new(vec![
            Turn::says(&[RECORD]),
            Turn::says(&[RECORD]).every(Duration::from_millis(400)),
            Turn::says(&[RECORD]).every(Duration::from_secs(5)),
        ]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let sees = |at_us: u64| Fresh {
            frames: vec![Frame {
                at_us,
                jpeg: vec![1],
                changed_pct: None,
                large: None,
                pose: None,
            }],
            ..Fresh::default()
        };
        stream.poll(4_000_000, &view, sees(3_900_000));
        let_pass(30).await;
        stream.poll(4_100_000, &view, sees(4_050_000));
        for (n, fresh) in (0u64..).zip(comes) {
            let out = stream.poll(4_200_000 + n, &view, fresh);
            assert!(out.is_empty(), "{what}: {out:?}");
        }
        let out = until_said(&mut stream, 4_300_000, &view).await;
        assert!(
            matches!(out.as_slice(), [Out::Step(step, _)] if step.id == "2"),
            "{what}: {out:?}"
        );
        let_pass(30).await;
        let asked = model.asked();
        assert!(asked[2].words.contains("shall we eat"), "{what}");
        assert!(
            !asked[2].words.contains("write your actions first"),
            "{what}: no quick step for it"
        );
    }
}

/// A step begun by a line said facing it is theirs only until the verdict says that it was for somebody else: then the next words to the lamp
/// don't wait behind it.
#[tokio::test]
async fn a_step_begun_by_words_that_were_for_somebody_else_is_let_go_too() {
    let view = View {
        people: 2,
        faced: true,
        world: json!({"people_in_view": 1, "people": [{"face": {"n": 1}, "person": null}]}),
        ..awake()
    };
    let judged = |id: &str, open: bool| {
        let why = open.then_some(pai_msgs::CalledWhy::Name);
        vec![(id.to_owned(), pai_msgs::Called { open, why })]
    };
    for (verdict, let_go) in [(Some(false), true), (Some(true), false), (None, false)] {
        let model = Scripted::new(vec![
            Turn::says(&["seeing: a", " desk"]).every(Duration::from_secs(5)),
            Turn::says(&[RECORD]).every(Duration::from_secs(5)),
        ]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let faced = Fresh {
            events: vec!["faced_line (l-1)".into()],
            cause_id: Some("l-1".into()),
            new: true,
            ..heard_words("l-1", "shall we eat")
        };
        assert!(stream.poll(4_000_000, &view, faced).is_empty());
        let_pass(20).await;
        if let Some(open) = verdict {
            let known = Fresh {
                called: judged("l-1", open),
                ..Fresh::default()
            };
            assert!(
                stream.poll(4_100_000, &view, known).is_empty(),
                "{verdict:?}"
            );
        }
        let next = Fresh {
            called: judged("l-2", true),
            ..heard_words("l-2", "what time is it")
        };
        let out = stream.poll(4_200_000, &view, next);
        assert_eq!(
            matches!(out.as_slice(), [Out::Cut(1)]),
            let_go,
            "{verdict:?}: {out:?}"
        );
    }
}

/// Its move has gone out, and then it is known that the words it was about were for somebody else: it ends all the same, whoever speaks to the
/// lamp by then, or the next would lean once more and know nothing of the first.
#[tokio::test]
async fn a_step_whose_move_has_gone_out_is_never_let_go() {
    let view = View {
        people: 1,
        faced: true,
        world: json!({"people_in_view": 1, "people": [{"face": {"n": 1}, "person": null}]}),
        ..awake()
    };
    let judged = |id: &str, open: bool| {
        let why = open.then_some(pai_msgs::CalledWhy::Name);
        vec![(id.to_owned(), pai_msgs::Called { open, why })]
    };
    let record = "seeing: a desk\nlistening: not for me: lunch\nthe people: two\nthe mood: still\nawareness: they talk\nthought: stay\n\
                  habits: nothing\naction selection: lean\nlearning: nothing\nmy notes: nothing";
    for (acts, ends) in [
        ("- act: lean", true),
        ("- note: today: they went for lunch", false),
    ] {
        let first = format!("actions:\n{acts}\nseeing: a");
        let model = Scripted::new(vec![
            Turn::says(&[RECORD]),
            Turn::says(&[&first, &record["seeing: a".len()..]]).every(Duration::from_millis(400)),
            Turn::says(&[RECORD]).every(Duration::from_secs(5)),
        ]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let look = Fresh {
            frames: vec![Frame {
                at_us: 3_900_000,
                jpeg: vec![1],
                changed_pct: None,
                large: None,
                pose: None,
            }],
            ..Fresh::default()
        };
        stream.poll(4_000_000, &view, look);
        let_pass(30).await;
        let faced = Fresh {
            events: vec!["faced_line (l-1)".into()],
            cause_id: Some("l-1".into()),
            new: true,
            ..heard_words("l-1", "shall we eat")
        };
        stream.poll(4_100_000, &view, faced);
        let mut outs = Vec::new();
        // The actions are there at 400 ms and the rest at 800.
        let began = Instant::now();
        while began.elapsed() < Duration::from_millis(500) {
            let_pass(10).await;
            outs.extend(stream.poll(4_200_000, &view, Fresh::default()));
        }
        assert_eq!(
            outs.iter().any(|out| matches!(out, Out::Early(_))),
            ends,
            "{acts}: {outs:?}"
        );
        let no = Fresh {
            called: judged("l-1", false),
            ..Fresh::default()
        };
        assert!(stream.poll(4_300_000, &view, no).is_empty(), "{acts}");
        let next = Fresh {
            called: judged("l-2", true),
            ..heard_words("l-2", "what time is it")
        };
        let out = stream.poll(4_400_000, &view, next);
        assert_eq!(out.is_empty(), ends, "{acts}: {out:?}");
        if ends {
            let out = until_said(&mut stream, 4_500_000, &view).await;
            assert!(
                matches!(out.as_slice(), [Out::Step(step, _)] if step.id == "2"),
                "{out:?}"
            );
        }
    }
}

/// The machine stands still for longer than a test waits, just as the model has been asked: its answer is there all the same.
#[tokio::test]
async fn a_machine_that_stands_still_doesnt_make_an_answer_late() {
    let model = Scripted::new((0..3).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    for n in 0..3_u64 {
        let out = stream.poll(1_000_000 * (n + 1), &awake(), Fresh::default());
        assert_eq!(out.len(), usize::from(n > 0), "{n}: {out:?}");
        tokio::spawn(async { std::thread::sleep(Duration::from_millis(40)) });
        let_pass(20).await;
    }
}

/// A room in which nobody waits for it, at one turn of the loop: what came, and what it knows.
struct Turn500 {
    fresh: Fresh,
    view: View,
    /// Whether the camera's aim turns, as the body says it. None: no body is heard.
    turns: Option<bool>,
}

/// Turns every half a second from 0.5 s on, a picture just before each: at which turns a thought began. The first of its thoughts writes `line`,
/// the others wish for nothing. `at` is given the turn, and the id of the act the first one asked for once it has.
async fn turns_in_which_it_thinks(
    line: &str,
    places: &[&'static str],
    until: u64,
    at: impl FnMut(u64, Option<&str>, &mut Turn500),
) -> Vec<u64> {
    turns_and_waits(line, places, until, at).await.0
}

/// The same, with what its journal says of the thoughts that waited.
async fn turns_and_waits(
    line: &str,
    places: &[&'static str],
    until: u64,
    mut at: impl FnMut(u64, Option<&str>, &mut Turn500),
) -> (Vec<u64>, Option<String>) {
    let quiet = "thought: a quiet room\nactions:\n";
    let first = match line.strip_prefix("attending") {
        Some(_) if line.contains("actions:") => format!("thought: x\n{line}"),
        Some(_) => format!("thought: x\n{line}\nactions:\n"),
        None => format!("thought: x\nactions:\n- {line}\n"),
    };
    let records = std::iter::once(first).chain((0..until).map(|_| quiet.to_owned()));
    let model = std::sync::Arc::new(Finds {
        records: Mutex::new(records.collect()),
        places: Mutex::new(places.iter().copied().collect()),
        where_is: Mutex::default(),
    });
    // Each picture here is another one, as none can be read: something is new at every turn, and the waiting is all that holds a thought back.
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    let (mut began, mut act) = (Vec::new(), None);
    let mut head: Option<Option<u64>> = None;
    for turn in 1..=until {
        let now_us = turn * 500_000;
        let mut now = Turn500 {
            fresh: seen_at(now_us, 0.0),
            view: awake(),
            turns: Some(false),
        };
        now.view.head = Some((now_us, Vec::from_iter(act.clone())));
        now.fresh.sent = vec![(now_us - 100_000, None)];
        at(turn, act.as_deref(), &mut now);
        // As the world has it: since when it stands, or that it turns, and nothing with no word of the body's.
        head = (now.turns).map(|turns| (!turns).then(|| head.flatten().unwrap_or(now_us)));
        now.view.stands = head;
        let before = model.records.lock().unwrap().len();
        for out in stream.poll(now_us, &now.view, now.fresh) {
            let Out::Step(step, _) = out else { continue };
            let asks = crate::stream::act_requests(&step, now_us);
            act = act.or(asks.first().map(|ask| ask.id.clone()));
        }
        let_pass(20).await;
        if model.records.lock().unwrap().len() < before {
            began.push(turn);
        }
    }
    (began, stream.take_waits().told())
}

/// A picture of just before `now_us`, its base turned by `yaw`.
fn seen_at(now_us: u64, yaw: f64) -> Fresh {
    Fresh {
        frames: vec![Frame {
            at_us: now_us - 100_000,
            jpeg: vec![0xff, 0xd8],
            changed_pct: None,
            large: None,
            pose: Some(pai_msgs::head_settle::Pose {
                base_yaw: yaw,
                shoulder: 0.0,
                elbow: 0.0,
                head_roll: 0.0,
                head_pitch: 0.0,
            }),
        }],
        ..Fresh::default()
    }
}

fn ended(ask: &str, at_us: u64, went: &str) -> Vec<crate::stream::Did> {
    vec![crate::stream::Did {
        at_us,
        ask: ask.to_owned(),
        what: "move.look_desk".into(),
        went: went.into(),
    }]
}

/// Behind a look or an act of its own the next thought begins with the first picture from after its end, however it ended. Before, it began in
/// the moment of the wish, and had seen the place in 20 of 147 (29 Dec, #13165).
#[tokio::test]
async fn the_thought_behind_a_look_has_seen_where_it_looks() {
    for line in ["look: desk", "act: nod"] {
        for went in ["did", "failed, no body", "cut, by a person"] {
            let began = turns_in_which_it_thinks(line, &[], 9, |turn, act, now| {
                if turn == 7 {
                    // The picture of this turn is from before the end, the one of the next from after it.
                    now.fresh.did = ended(act.unwrap(), 3_450_000, went);
                }
                if turn >= 7 {
                    now.view.head = Some((turn * 500_000, vec![]));
                }
            })
            .await;
            assert_eq!(began, [1, 8, 9], "{line}, {went}");
        }
    }
}

/// What it asks for that turns nothing holds nothing up, though it has only just begun: a light may shine for minutes (Reviewer 5 on #13165).
#[tokio::test]
async fn a_light_or_a_note_of_its_own_holds_no_thought_up() {
    for line in ["light: warm {\"seconds\": 60}", "note: today: a quiet day"] {
        let began = turns_in_which_it_thinks(line, &[], 4, |_, _, _| {}).await;
        assert_eq!(began, [1, 2, 3, 4], "{line}");
    }
}

/// An act that `pai-act` has no more, though nobody told its end, holds nothing up, and with no `pai-act` heard there is none to wait for.
#[tokio::test]
async fn an_act_nobody_names_holds_no_thought_up() {
    let began = turns_in_which_it_thinks("look: desk", &[], 6, |turn, _, now| {
        now.view.head = Some((turn * 500_000, vec![]));
    })
    .await;
    // Asked for at turn 2; what is said at 3 doesn't have it, and the picture of 4 is from after that.
    assert_eq!(began, [1, 4, 5, 6]);
    let began =
        turns_in_which_it_thinks("look: desk", &[], 4, |_, _, now| now.view.head = None).await;
    assert_eq!(began, [1, 2, 3, 4]);
}

/// Whatever happens under the way begins a thought at once, and so does somebody who waits for it. Where no picture can be had it thinks on.
#[tokio::test]
async fn nothing_that_happens_waits_for_its_head() {
    type Case = (&'static str, fn(&mut Turn500));
    let cases: [Case; 6] = [
        ("a line where nobody is", |now| {
            now.view.nobody_here = true;
            now.fresh.lines = vec!["\"hello?\"".into()];
            now.fresh.stirred = true;
        }),
        ("something new", |now| now.fresh.new = true),
        ("something to look at", |now| {
            now.fresh.events = vec!["a loud noise".into()];
        }),
        ("somebody in need", |now| now.view.in_need_us = Some(1)),
        ("eyes shut", |now| {
            now.view.now.eyes_shut = Some(pai_msgs::EyesShut {
                why: pai_msgs::EyesShutBy::Desk,
                since_us: None,
            });
        }),
        ("a hand", |now| {
            now.view.world["signals"] = json!({"head": {"hand": true}});
        }),
    ];
    for (what, happens) in cases {
        let began = turns_in_which_it_thinks("look: desk", &[], 5, |turn, _, now| {
            if turn == 5 {
                happens(now);
            }
        })
        .await;
        assert_eq!(began, [1, 5], "{what}");
    }
}

/// Newly named, a thing is looked for first: the next thought waits for where it is, and then until the head has gone there and stands.
#[tokio::test]
async fn the_thought_behind_a_thing_it_named_has_seen_it() {
    let (aside, middle) = (r#"{"x": 900, "y": 500}"#, r#"{"x": 520, "y": 500}"#);
    let named = "attending: thing, the mug";
    // Asked at turn 2 and known at 3.
    let sent = |now: &mut Turn500, turn: u64, yaw: f64, turns: bool, to: bool| {
        now.fresh = seen_at(turn * 500_000, yaw);
        now.fresh.sent = vec![(turn * 500_000 - 100_000, to.then_some(7))];
        now.turns = Some(turns);
    };
    // Sent at 4, the arm begins at 6 and stands at 8: the first picture from after that is there at 9.
    let began = turns_in_which_it_thinks(named, &[aside], 11, |turn, _, now| {
        let yaw = 0.2 * (turn.clamp(5, 8) - 5) as f64;
        sent(now, turn, yaw, (6..8).contains(&turn), turn >= 4);
    })
    .await;
    assert_eq!(began, [1, 9, 10, 11]);
    // So slow a turn that two pictures within it look alike: it has left at 7, and stands at 10.
    let began = turns_in_which_it_thinks(named, &[aside], 12, |turn, _, now| {
        let yaw = 0.06 * (turn.clamp(5, 10) - 5) as f64;
        sent(now, turn, yaw, (6..10).contains(&turn), turn >= 4);
    })
    .await;
    assert_eq!(began, [1, 11, 12]);
    // It has it in the middle already: no turn comes.
    let began = turns_in_which_it_thinks(named, &[middle], 7, |turn, _, now| {
        sent(now, turn, 0.0, false, turn >= 4);
    })
    .await;
    assert_eq!(began, [1, 5, 6, 7]);
    // The arm is held: it never leaves, and is given what the body is given to settle.
    let began = turns_in_which_it_thinks(named, &[aside], 9, |turn, _, now| {
        sent(now, turn, 0.0, false, turn >= 4);
    })
    .await;
    assert_eq!(began, [1, 8, 9]);
    // As that is over it is just turning, at last (Arena): it waits until it stands.
    let began = turns_in_which_it_thinks(named, &[aside], 12, |turn, _, now| {
        let yaw = 0.05 * (turn.clamp(7, 10) - 7) as f64;
        sent(now, turn, yaw, (8..10).contains(&turn), turn >= 4);
    })
    .await;
    assert_eq!(began, [1, 11, 12]);
    // One picture doesn't say how the lamp stood: that is no sign that it has left (Bus).
    // The same just as it is found, at 2: that is no sign that no turn comes (Light).
    for without in [2, 5] {
        let began = turns_in_which_it_thinks(named, &[aside], 11, |turn, _, now| {
            let yaw = 0.2 * (turn.clamp(6, 8) - 6) as f64;
            sent(now, turn, yaw, turn == 7, turn >= 4);
            if turn == without {
                now.fresh.frames[0].pose = None;
            }
        })
        .await;
        assert_eq!(began, [1, 9, 10, 11], "{without}");
    }
    // It isn't in the picture: there is nowhere to go.
    let nowhere = r#"{"x": null, "y": null}"#;
    let began = turns_in_which_it_thinks(named, &[nowhere], 5, |_, _, _| {}).await;
    assert_eq!(began, [1, 3, 4, 5]);
    // On the way a face takes the head, or it is never sent: it thinks on, though the head turns all the time.
    for (until, begins) in [(6, 6), (0, 5)] {
        let began = turns_in_which_it_thinks(named, &[aside], 6, |turn, _, now| {
            sent(
                now,
                turn,
                0.2 * turn as f64,
                true,
                (4..until).contains(&turn),
            );
        })
        .await;
        assert_eq!(began[..2], [1, begins], "{until}");
    }
    // Found at 3, with an aim from before that; one more to no thing, as `pai-attention` doesn't know yet; then it is sent (Bus).
    let began = turns_in_which_it_thinks(named, &[aside], 10, |turn, _, now| {
        let yaw = 0.2 * (turn.clamp(5, 7) - 5) as f64;
        sent(now, turn, yaw, turn == 6, turn >= 5);
    })
    .await;
    assert_eq!(began, [1, 8, 9, 10]);
    // Nobody sends the head at all, or no body is heard.
    let began =
        turns_in_which_it_thinks(named, &[aside], 3, |_, _, now| now.fresh.sent.clear()).await;
    assert_eq!(began, [1, 2, 3]);
    let began = turns_in_which_it_thinks(named, &[aside], 4, |_, _, now| now.turns = None).await;
    assert_eq!(began, [1, 3, 4]);
}

/// It names a thing and wishes for an act in one breath: the act has the head first, and only once that is over the time runs in which the
/// arm may leave for the thing.
#[tokio::test]
async fn a_thing_it_named_waits_for_the_act_before_it() {
    let both = "attending: thing, the mug\nactions:\n- act: scanning\n";
    let began =
        turns_in_which_it_thinks(both, &[r#"{"x": 900, "y": 500}"#], 16, |turn, act, now| {
            now.fresh.sent = vec![(turn * 500_000 - 100_000, (turn >= 4).then_some(7))];
            if turn == 10 {
                now.fresh.did = ended(act.unwrap(), 4_900_000, "did");
            }
            if turn >= 10 {
                now.view.head = Some((turn * 500_000, vec![]));
            }
            // The arm begins at 12 and stands at 14.
            let yaw = 0.2 * (turn.clamp(11, 14) - 11) as f64;
            now.fresh.frames = seen_at(turn * 500_000, yaw).frames;
            now.turns = Some((12..14).contains(&turn));
        })
        .await;
    assert_eq!(began, [1, 15, 16]);
}

/// In an open talk it waits as well: "look at this" turns the head, and the clock's next thought told what had been there before. What
/// somebody says to it under the turn begins one at once (Reviewer 5 on #13165).
#[tokio::test]
async fn in_a_talk_it_waits_until_it_has_seen_too() {
    for (says, begins) in [(false, 9), (true, 5)] {
        let began = turns_in_which_it_thinks("look: desk", &[], 9, |turn, act, now| {
            now.view.conversation_open = true;
            if turn == 5 && says {
                let called = json!({"open": true, "why": "for_me"});
                now.fresh.called = vec![("l-1".into(), serde_json::from_value(called).unwrap())];
            }
            if turn == 8 {
                now.fresh.did = ended(act.unwrap(), 3_950_000, "did");
            }
            if turn >= 8 {
                now.view.head = Some((turn * 500_000, vec![]));
            }
        })
        .await;
        assert_eq!(began[..2], [1, begins], "{says}");
    }
}

/// A thing it goes on looking at is sent for by a new number with each newer picture: that is no other place, and holds nothing up (Bus on #13165).
#[tokio::test]
async fn a_thing_it_goes_on_looking_at_holds_no_thought_up() {
    let began = turns_in_which_it_thinks(
        "attending: thing, the mug",
        &[r#"{"x": 520, "y": 500}"#],
        12,
        |turn, _, now| now.fresh.sent = vec![(turn * 500_000 - 100_000, Some(turn as u32))],
    )
    .await;
    assert_eq!(began[1..], (began[1]..=12).collect::<Vec<_>>());
}

const LOOKS_LEFT: &str = "seeing: a desk\nactions:\n- look: left";
const ONLY_SEES: &str = "seeing: a desk\nactions: none";

const SCANS: &str = "seeing: a desk\nactions:\n- act: scanning";
const TURNS_NOTHING: [&str; 2] = [
    "seeing: a desk\nactions:\n- light: warm",
    "seeing: a desk\nactions:\n- talk: ask whose umbrella that is",
];

/// It does what `first` says with its first thought, whose answer is there at 2 s. A picture comes each second, taken 0.1 s before it is there. At which
/// seconds its thoughts began.
async fn began_behind(
    first: &'static str,
    at_s: impl FnMut(u64, &mut Stream) -> (Fresh, View),
) -> Vec<u64> {
    let thoughts = thoughts_behind(first, at_s).await;
    thoughts.into_iter().map(|(s, _)| s).collect()
}

/// The same, each with the moment it was told.
async fn thoughts_behind(
    first: &'static str,
    mut at_s: impl FnMut(u64, &mut Stream) -> (Fresh, View),
) -> Vec<(u64, String)> {
    let mut turns = vec![Turn::says(&[first])];
    turns.extend((0..12).map(|_| Turn::says(&[ONLY_SEES])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let (mut began, mut over) = (Vec::new(), false);
    for s in 1..=9 {
        let (fresh, mut view) = at_s(s, &mut stream);
        // `pai-act` names it until its end is told.
        over |= fresh.did.iter().any(|did| did.ask == "1-0");
        view.head = Some((
            s * 1_000_000,
            Vec::from_iter((!over).then(|| "1-0".to_owned())),
        ));
        let before = model.asked().len();
        let out = stream.poll(s * 1_000_000, &view, fresh);
        let looks = out
            .iter()
            .any(|out| matches!(out, Out::Step(step, _) if !step.actions.is_empty()));
        assert_eq!(looks, s == 2, "{out:?}");
        let_pass(20).await;
        if let Some(asked) = model.asked().get(before) {
            began.push((s, asked.words.clone()));
        }
    }
    began
}

/// The picture that is there at `s`.
fn seen_by(s: u64) -> Fresh {
    Fresh {
        frames: vec![Frame {
            at_us: s * 1_000_000 - 100_000,
            jpeg: format!("{s}").into_bytes(),
            changed_pct: None,
            large: None,
            pose: None,
        }],
        ..Fresh::default()
    }
}

/// How its look ended, and when.
fn look_ended(fresh: Fresh, at_us: u64, went: &str) -> Fresh {
    Fresh {
        did: vec![crate::stream::Did {
            at_us,
            ask: "1-0".into(),
            what: "move.look_left".into(),
            went: format!("{went}, your ask"),
        }],
        moved: vec![at_us],
        ended: vec![("1-0".into(), true)],
        ..fresh
    }
}

/// "The next moment shows what is there" (`record.md`): so the next thought of the clock's begins with the first picture from after the look's
/// end, whichever end that is. On 29 December the first thought behind a look had seen where it looked in 20 of 147 (#13165).
#[tokio::test]
async fn behind_its_own_look_it_waits_for_the_first_picture_from_after_its_end() {
    for (does, went) in [
        (LOOKS_LEFT, "did"),
        (LOOKS_LEFT, "failed, blocked"),
        (LOOKS_LEFT, "cut, by attention"),
        (LOOKS_LEFT, "dropped, busy"),
        (SCANS, "did"),
    ] {
        // That picture is there already as the end is told, or it is the next one.
        for (ended_us, begins) in [(5_500_000, 6), (5_950_000, 7)] {
            let began = began_behind(does, |s, _| {
                let fresh = seen_by(s);
                let fresh = match s {
                    6 => look_ended(fresh, ended_us, went),
                    _ => fresh,
                };
                (fresh, awake())
            })
            .await;
            assert_eq!(
                began[..2],
                [1, begins],
                "{does}, {went}, {ended_us}: {began:?}"
            );
        }
    }
}

/// It lies down, and thinks on once it lies, as somebody who knows it: of the eight times it got up by its own wish on the evening of 29 December and
/// in the night behind it six came 4 to 7 s after it had begun to lie down, out of the next thought, which wished a small gesture (Light on #13165).
#[tokio::test]
async fn it_lies_before_it_thinks_on() {
    for does in [
        "seeing: a desk\nactions:\n- act: fold",
        "seeing: a desk\nactions:\n- body: fold",
    ] {
        let thoughts = thoughts_behind(does, |s, _| {
            let fresh = seen_by(s);
            let fresh = match s {
                7 => look_ended(fresh, 6_500_000, "did"),
                _ => fresh,
            };
            let (stand, share) = match s {
                ..=2 => ("standing", 100),
                3..=6 => ("folding", 100 - 15 * s),
                _ => ("folded", 0),
            };
            let world = json!({"self": {"posture": {"stand": stand, "share": share}}});
            let now = pai_mind::now::Now::of(&world);
            (fresh, View { now, ..awake() })
        })
        .await;
        let (begins, told) = &thoughts[1];
        assert_eq!(*begins, 7, "{does}: {thoughts:?}");
        assert!(told.contains("Your body: folded, 0% up"), "{told}");
    }
}

/// Whatever happens under the turn begins the next thought at once, as ever. The one behind that is the clock's and waits.
#[tokio::test]
async fn what_happens_under_its_own_look_begins_a_thought_at_once() {
    let began = began_behind(LOOKS_LEFT, |s, _| {
        let mut fresh = seen_by(s);
        if s == 4 {
            fresh.events.push("somebody came in".into());
            fresh.new = true;
        }
        let fresh = match s {
            7 => look_ended(fresh, 6_500_000, "did"),
            _ => fresh,
        };
        (fresh, awake())
    })
    .await;
    assert_eq!(began[..3], [1, 4, 7], "{began:?}");
}

/// Where no picture is to be had it waits for none: the camera gives none, the look at it failed, its eyes are shut.
#[tokio::test]
async fn behind_its_own_look_it_waits_for_no_picture_that_cant_come() {
    for what in ["none", "failed", "eyes shut"] {
        let began = began_behind(LOOKS_LEFT, |s, stream| {
            let mut view = awake();
            if s < 4 {
                return (seen_by(s), view);
            }
            match what {
                "none" => stream.no_picture(),
                "failed" => stream.look_failed(s * 1_000_000),
                _ => {
                    view.now.eyes_shut = Some(
                        serde_json::from_value(json!({"why": "slide", "since_us": 4_000_000}))
                            .unwrap(),
                    )
                }
            }
            (Fresh::default(), view)
        })
        .await;
        assert_eq!(began[..2], [1, 4], "{what}: {began:?}");
    }
}

/// A light may stand for long and something it says takes its time, and neither turns its head: the next thought begins as ever.
#[tokio::test]
async fn behind_what_turns_nothing_it_waits_for_no_end() {
    for does in TURNS_NOTHING {
        let began = began_behind(does, |s, _| (seen_by(s), awake())).await;
        assert_eq!(began[..3], [1, 2, 3], "{does}: {began:?}");
    }
}

/// While it is kept, somebody asks the lamp the time and is answered, or a line is taken for the lamp's that never was and nobody answers it.
/// Neither ends it: once there is room its voice is asked again, with when it was chosen, and may leave it still. On 29 December 32 of 175 kept
/// remarks were let go for a line to the lamp, whatever that was about (#13165). A stop, a "wait" (also what a stop is told as that was half
/// heard) and a remark of its own since do end it.
#[tokio::test]
async fn a_line_of_theirs_doesnt_end_what_waits_for_room_and_a_stop_or_a_wait_does() {
    let judged = |line: &str, at_us: u64, kind: Option<&str>| {
        let called = match kind {
            None => json!({"open": true, "why": "for_me"}),
            Some(_) => json!({"open": false}),
        };
        let mut verdict = json!({"line": line, "called": called, "waited_ms": 9, "at_us": at_us, "settled": true});
        if let Some(kind) = kind {
            verdict["kind"] = kind.into();
        }
        let mut fresh = Fresh::default();
        fresh.judged(serde_json::from_value(verdict).unwrap());
        fresh
    };
    let mut answering = among(false);
    answering.world["signals"] =
        json!({"line": {"line": "line-1", "since_us": 5_000_000, "text": "what time is it?"}});
    let answer = || it_said(6_000_000, "It's ten past ten.", Some("line-1"));

    for answered in [true, false] {
        let (model, mut stream) = found_no_room(&[]).await;
        stream.poll(5_000_000, &answering, judged("line-1", 5_000_000, None));
        assert!(
            goes_on(&mut stream, 5, &answering).await.is_empty(),
            "their line comes first"
        );
        if answered {
            stream.poll(6_000_000, &answering, answer());
        }
        let asked = goes_on(&mut stream, 30, &among(false)).await;
        let [say] = asked.as_slice() else {
            panic!(
                "answered: {answered}, {asked:?}: {}",
                all_told(&stream, &model)
            );
        };
        assert_eq!(say.id, "1-0-again-1");
        assert_eq!(say.action.args["chosen_us"], 1_000_000);
    }

    let remarks = it_said(7_000_000, "Whose umbrella is that?", None);
    for (since, what) in [
        (judged("line-2", 7_000_000, Some("stop")), "a stop"),
        (judged("line-2", 7_000_000, Some("pause")), "a wait"),
        (remarks, "a remark of its own"),
    ] {
        let (_, mut stream) = found_no_room(&[]).await;
        stream.poll(5_000_000, &answering, judged("line-1", 5_000_000, None));
        stream.poll(6_000_000, &answering, answer());
        stream.poll(7_000_000, &among(false), since);
        assert!(
            goes_on(&mut stream, 30, &among(false)).await.is_empty(),
            "{what}"
        );
    }
}

/// Its journal says how often a thought waited, behind what, what ended it and for how long: with no wait at all, or none that a picture ended, the
/// piece doesn't work, whatever else is right (Quiet, Bus and Reviewer 5 on #13165).
#[tokio::test]
async fn the_journal_says_how_its_waits_ended() {
    let sent = |now: &mut Turn500, turn: u64, to: bool| {
        now.fresh.sent = vec![(turn * 500_000 - 100_000, to.then_some(7))];
    };
    let (named, middle) = ("attending: thing, the mug", r#"{"x": 520, "y": 500}"#);
    let (_, told) = turns_and_waits("look: desk", &[], 8, |turn, act, now| {
        if turn == 7 {
            now.fresh.did = ended(act.unwrap(), 3_350_000, "did");
            now.view.head = Some((turn * 500_000, vec![]));
        }
    })
    .await;
    assert_eq!(
        told.as_deref(),
        Some(
            "behind an act of its own 1 (a picture ended 1, given up as the arm never left 0, the head sent elsewhere 0, no body heard 0, else 0; the longest 2500 ms)"
        )
    );
    type Case = (&'static str, fn(u64, &mut Turn500));
    let cases: [Case; 4] = [
        ("a picture ended 1,", |_, _| {}),
        ("the head sent elsewhere 1,", |turn, now| {
            now.turns = Some(turn >= 4);
            if turn >= 5 {
                now.fresh.sent = vec![(turn * 500_000 - 100_000, None)];
            }
        }),
        ("no body heard 1,", |_, now| now.turns = None),
        ("else 1;", |turn, now| now.fresh.new = turn == 4),
    ];
    for (says, happens) in cases {
        let (_, told) = turns_and_waits(named, &[middle], 7, |turn, _, now| {
            sent(now, turn, turn >= 4);
            happens(turn, now);
        })
        .await;
        let told = told.unwrap_or_default();
        assert!(
            told.starts_with("behind a thing it named 1 (") && told.contains(says),
            "{says}: {told}"
        );
    }
    let (_, told) = turns_and_waits("light: warm {\"seconds\": 60}", &[], 4, |_, _, _| {}).await;
    assert_eq!(told, None);
    // An arm that never left was given up, and that is no picture of the thing (Bus).
    let aside = r#"{"x": 900, "y": 500}"#;
    let (_, told) = turns_and_waits(named, &[aside], 9, |turn, _, now| {
        sent(now, turn, turn >= 4)
    })
    .await;
    let told = told.unwrap();
    let given_up =
        "behind a thing it named 1 (a picture ended 0, given up as the arm never left 1,";
    assert!(told.starts_with(given_up), "{told}");
    // A look and a name in one breath, and the thing isn't found: it waited behind the act (Quiet).
    let both = "attending: thing, the mug\nactions:\n- look: desk";
    let (_, told) = turns_and_waits(both, &["{}"], 10, |turn, act, now| {
        if turn == 7 {
            now.fresh.did = ended(act.unwrap(), 3_350_000, "did");
        }
        if turn >= 7 {
            now.view.head = Some((turn * 500_000, vec![]));
        }
    })
    .await;
    let told = told.unwrap();
    assert!(
        told.starts_with("behind an act of its own 1 (a picture ended 1,"),
        "{told}"
    );
    // One whose end nobody ever tells: it stands still, and the journal says so (Quiet).
    let (began, told) = turns_and_waits("look: desk", &[], 9, |_, _, _| {}).await;
    let still = "one waits still, behind an act of its own, for 3500 ms";
    assert_eq!((began, told.as_deref()), (vec![1], Some(still)));
}

/// Its light on the page and in the world.
fn lit(on: bool, colour: &str, level: u8, view: View) -> View {
    let light =
        json!({"on": on, "colour": colour, "level": level, "whose": "person", "drawn": true});
    let world = json!({"self": {"light": light}});
    let now = pai_mind::now::Now::of(&world);
    View { now, world, ..view }
}

/// "A bit dimmer, please": the talk makes 3 a 2 while a thought is under way that was told 3, and that thought wishes it dimmer too. The wish was
/// for the light it saw, so it goes with that one: else the light went one further than anybody had asked for, behind 11 of 34 such wishes in one
/// evening (core-loop-m2 on #13165). And one that somebody has put out stays out (Reviewer 5). Its history doesn't have it either, and all else it does stands.
#[tokio::test]
async fn a_step_of_light_is_for_the_light_it_was_told_of() {
    let sixty = " {\"seconds\": 60}";
    for (does, told, shows, goes) in [
        ("dimmer", (true, "warm", 3), (true, "warm", 3), true),
        ("dimmer", (true, "warm", 3), (true, "warm", 2), false),
        ("dimmer", (true, "warm", 4), (true, "warm", 1), false),
        ("dimmer", (true, "warm", 3), (false, "warm", 3), false),
        ("brighter", (true, "warm", 3), (true, "warm", 4), false),
        ("warmer", (true, "white", 3), (true, "orange", 3), false),
        // No step: it says where it leads by itself.
        ("blue", (true, "warm", 3), (true, "warm", 2), true),
        ("4", (true, "warm", 3), (true, "warm", 2), true),
    ] {
        let wishes = format!(
            "seeing: a desk\nactions:\n- act: nod\n- light: {does}{sixty}\n- note: today: a quiet desk"
        );
        let model = Scripted::new(vec![Turn::says(&[&wishes]), Turn::says(&[ONLY_SEES])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let view = |(on, colour, level)| lit(on, colour, level, awake());
        stream.poll(1_000_000, &view(told), Fresh::default());
        let_pass(20).await;
        let outs = stream.poll(20_000_000, &view(shows), Fresh::default());
        let step = outs.iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step),
            _ => None,
        });
        let kinds: Vec<_> = (step.unwrap().actions.iter()).map(|act| act.kind).collect();
        let with = [Kind::Act, Kind::Light, Kind::Note];
        let without = [Kind::Act, Kind::Note];
        let should = if goes { &with[..] } else { &without[..] };
        assert_eq!(kinds, should, "{does}, told {told:?}, shows {shows:?}");
        let kept = format!("{:?}{:?}", stream.history(), stream.conversation());
        assert_eq!(kept.contains(&format!("light: {does}")), goes, "{kept}");
    }
    // With no light told, or none known by now, it is as it was.
    for (told, shows) in [
        (awake(), lit(true, "warm", 2, awake())),
        (lit(true, "warm", 3, awake()), awake()),
    ] {
        let model = Scripted::new(vec![Turn::says(&[
            "actions:\n- light: dimmer {\"seconds\": 60}",
        ])]);
        let mut stream = Stream::new(model, "opening".into());
        stream.poll(1_000_000, &told, Fresh::default());
        let_pass(20).await;
        let outs = stream.poll(2_000_000, &shows, Fresh::default());
        assert!(
            outs.iter()
                .any(|out| matches!(out, Out::Step(step, _) if step.actions.len() == 1))
        );
    }
}

/// A picture of a desk by day, taken at `at_us`: its camera `down` lines lower, as the lamp breathes, and with a cup on it or not.
fn a_desk(at_us: u64, down: usize, cup: bool) -> Frame {
    let grey: Vec<u8> = (0..160 * 120)
        .map(|at| match (at % 160, at / 160 + down) {
            (20..=34, 90..=107) if cup => 235,
            (50..=110, 30..=70) => 40,
            (_, 0..=75) => 200,
            _ => 120,
        })
        .collect();
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 75)
        .encode(&grey, 160, 120, jpeg_encoder::ColorType::Luma)
        .unwrap();
    Frame {
        at_us,
        jpeg,
        changed_pct: None,
        large: None,
        pose: None,
    }
}

/// Goes on from `from_s` for `long_s`, a look and a breathing picture each second and `fresh` with the first: how many thoughts it asked for.
async fn thoughts_in(
    stream: &mut Stream,
    model: &Scripted,
    (from_s, long_s): (u64, u64),
    view: &View,
    cup: bool,
    mut fresh: Fresh,
) -> usize {
    let before = model.asked().len();
    for at_s in from_s..from_s + long_s {
        let at_us = at_s * 1_000_000;
        fresh.frames = vec![a_desk(at_us, at_s as usize % 4, cup)];
        stream.poll(at_us, view, std::mem::take(&mut fresh));
        for later in 1..4 {
            tokio::time::sleep(Duration::from_millis(3)).await;
            stream.poll(at_us + later, view, Fresh::default());
        }
    }
    model.asked().len() - before
}

/// Where a thought begins only for something new, that waits too until it has seen where its own act turned to, and is told all the same. A line for
/// the lamp waits for nothing, nor does somebody in need or a wake-up call that nobody has answered. Is it gone again meanwhile, no
/// thought waits any more: else the next one, minutes later, would be counted as one that had waited so long.
#[tokio::test]
async fn what_is_new_waits_until_it_has_seen_and_a_line_for_the_lamp_does_not() {
    use pai_msgs::SaidTo::Themselves;
    fn quiet(now: &mut Turn500) {
        now.view.world["room"] = json!("quiet");
    }
    fn said(now: &mut Turn500, open: bool) {
        now.fresh.lines = vec!["\"has the parcel come\"".into()];
        now.fresh.line_ids = vec!["line-1".into()];
        now.fresh.worded = true;
        now.fresh.called = vec![("line-1".into(), pai_msgs::Called { open, why: None })];
        now.fresh.said_to = Vec::from_iter((!open).then_some(("line-1".into(), Themselves)));
    }
    fn rang(now: &mut Turn500) {
        let words = crate::stream::Said {
            answers: None,
            at_us: 2_000_000,
            text: "Good morning, it's seven.".into(),
            cut: false,
            heard: None,
            ask: Some("wake-1".into()),
            own: true,
            due: false,
        };
        now.fresh.said = vec![words];
    }
    type Case = (&'static str, fn(u64, &mut Turn500), bool, &'static [u64]);
    let cases: [Case; 7] = [
        ("nothing", |_, _| {}, false, &[1]),
        (
            "the room",
            |turn, now| {
                if turn >= 4 {
                    quiet(now)
                }
            },
            true,
            &[1, 8],
        ),
        (
            "a room that is as it was",
            |turn, now| {
                if turn == 4 {
                    quiet(now)
                }
            },
            false,
            &[1],
        ),
        (
            "to themselves",
            |turn, now| {
                if turn == 4 {
                    said(now, false)
                }
            },
            true,
            &[1, 8],
        ),
        (
            "to the lamp",
            |turn, now| {
                if turn == 4 {
                    said(now, true)
                }
            },
            false,
            &[1, 4],
        ),
        (
            "a wake-up call nobody has answered",
            |turn, now| {
                if turn == 4 {
                    rang(now);
                }
                now.view.rang = (turn >= 4).then(|| (2_000_000, "07:00".into()));
            },
            false,
            &[1, 4, 5, 6, 7, 8, 9, 10],
        ),
        (
            "in need",
            |turn, now| now.view.in_need_us = (turn == 4).then_some(1),
            false,
            &[1, 4],
        ),
    ];
    for (what, happens, ends, thought) in cases {
        let (began, told) = turns_and_waits("act: nod", &[], 10, |turn, act, now| {
            // One that can't be read is another one each time.
            now.fresh.frames[0].jpeg = a_desk(0, 0, false).jpeg;
            if ends && turn == 7 {
                // The picture of this turn is from before the end, the one of the next from after it.
                now.fresh.did = ended(act.unwrap(), 3_450_000, "did");
            }
            if ends && turn >= 7 {
                now.view.head = Some((turn * 500_000, vec![]));
            }
            happens(turn, now);
        })
        .await;
        assert_eq!(began, thought, "{what}: {told:?}");
        assert_eq!(told.is_some(), ends, "{what}: {told:?}");
    }
}

/// A cup is put down, and the thought that begins by it is let go for what somebody says to the lamp, or fails. It has seen nothing: the cup is new still, and another
/// thought is shown it, though nothing else happens. It counted as seen once it was asked.
#[tokio::test]
async fn what_a_thought_that_came_to_nothing_was_shown_is_new_still() {
    for speaks in [true, false] {
        let mut turns = vec![Turn::says(&[RECORD]); 20];
        turns[1] = match speaks {
            true => Turn::says(&["seeing: a", " cup"]).every(Duration::from_secs(5)),
            false => Turn::says(&["what cup"]),
        };
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
        let view = awake();
        let mut goes_on = async |at: (u64, u64), cup: bool, fresh: Fresh| {
            thoughts_in(&mut stream, &model, at, &view, cup, fresh).await
        };
        assert_eq!(goes_on((10, 10), false, Fresh::default()).await, 1);
        let mut at_s = 20;
        while goes_on((at_s, 1), true, Fresh::default()).await == 0 {
            at_s += 1;
            assert!(at_s < 40, "the cup begins none");
        }
        let line = by_name("l-1");
        let said = Fresh {
            called: line.called,
            named: line.named,
            ..heard_words("l-1", "how are you?")
        };
        let comes = if speaks { said } else { Fresh::default() };
        goes_on((at_s + 1, 60), true, comes).await;
        let asked = model.asked();
        let shown =
            |ask: &pai_mind::model::Asked| json!(ask.messages).to_string().contains("image_url");
        assert!(shown(&asked[1]), "{speaks}");
        let again = asked[2..].iter().filter(|ask| shown(ask)).count();
        assert_eq!(
            again,
            1,
            "{speaks}: {:?}",
            asked.iter().map(shown).collect::<Vec<_>>()
        );
    }
}

/// Whoever writes isn't stuck: the clock holds for the first word alone, and of one that never comes to its end the letters that had come are known.
#[tokio::test]
async fn an_answer_that_is_being_written_may_finish() {
    let within = Duration::from_millis(600);
    let ended = async |turn: Turn| {
        let model: std::sync::Arc<dyn Model> = Scripted::new(vec![turn]);
        let mut call = crate::stream::Call::start(&model, pai_mind::model::Ask::default(), within);
        let began = Instant::now();
        loop {
            if let Some(said) = call.taken() {
                return (said, call.came().letters);
            }
            assert!(began.elapsed() < Duration::from_secs(20));
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let slow = Turn::says(&["seeing: ", "a ", "désk", ", ", "a ", "cup"])
        .every(Duration::from_millis(250));
    assert_eq!(ended(slow).await, (Ok("seeing: a désk, a cup".into()), 21));
    let stuck = Turn::says(&["seeing"]).every(Duration::from_secs(9));
    assert_eq!(ended(stuck).await, (Err("no word in time".into()), 0));
}

/// Nor is it one without an end: whoever names no length is given one, as no clock ends it once it writes. One that is named stays.
#[tokio::test]
async fn whatever_has_no_clock_has_a_length() {
    struct Most(Mutex<Vec<Option<u32>>>);
    impl Model for Most {
        fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
            self.0.lock().unwrap().push(ask.most);
            tokio::sync::mpsc::channel(1).1
        }
    }
    let kept = std::sync::Arc::new(Most(Mutex::default()));
    let model: std::sync::Arc<dyn Model> = kept.clone();
    for most in [None, Some(200)] {
        let ask = pai_mind::model::Ask {
            most,
            ..Default::default()
        };
        let _call = crate::stream::Call::start(&model, ask, Duration::from_secs(1));
        let_pass(10).await;
    }
    // And a thought itself, by whichever door it is asked (Builder 2b, 30 December).
    let mut stream = Stream::new(model, "opening".into());
    stream.poll(1_000_000, &awake(), Fresh::default());
    let_pass(10).await;
    let most = kept.0.lock().unwrap().clone();
    let given = Some(crate::stream::WRITES_MOST);
    assert_eq!(most, [given, Some(200), given]);
}

/// Its own act that ended begins a thought, and the end of one that another part had asked for is told with the next.
#[tokio::test]
async fn an_act_of_another_part_begins_no_thought() {
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 10]);
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_when_something_is_new();
    let ends = |ask: &str| Fresh {
        did: vec![crate::stream::Did {
            at_us: 1_000_000,
            ask: ask.into(),
            what: format!("move.of_{}", ask.split('-').next().unwrap()),
            went: "did".into(),
        }],
        ..Fresh::default()
    };
    let view = awake();
    for (at_s, fresh, begins, what) in [
        (10, Fresh::default(), 1, "the first"),
        (30, ends("attention-7"), 0, "the head turned to a face"),
        (50, ends("run-1-0"), 1, "its own act"),
        (
            70,
            ends("runner-1-0"),
            0,
            "of a name that begins as its own",
        ),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 15), &view, false, fresh).await;
        assert_eq!(began, begins, "{what}");
    }
    let asked = model.asked();
    assert!(
        asked[1].words.contains("move.of_attention"),
        "{}",
        asked[1].words
    );
}

/// Its model is asked once for each thing that is new, and not again while nothing is (the product owner, 30 December, #13196).
#[tokio::test]
async fn it_asks_its_model_only_when_something_is_new() {
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 60]);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    let still = View {
        nobody_here: true,
        ..awake()
    };
    let mut lit = still.clone();
    lit.due.push("- 14:00: water the plant".into());
    let line = || Fresh {
        lines: vec!["\"has the parcel come\"".into()],
        line_ids: vec!["line-1".into()],
        ..Fresh::default()
    };
    let arrived = || Fresh {
        events: vec!["arrived".into()],
        begins: true,
        ..Fresh::default()
    };
    let found = |thing: bool| {
        let mut fresh = Fresh::default();
        fresh.saw(&crate::describe::New {
            what: "a cup, or they lean on their hand".into(),
            thing,
            first: false,
            stood: false,
            who: false,
            anybody: true,
            others: true,
            known: true,
            twice: false,
            near: false,
            at_us: 1,
            within_us: 1,
            forgot_us: 0,
        });
        fresh
    };
    let talking = || Fresh {
        own: vec!["talking".into()],
        once: vec!["talking".into()],
        ..Fresh::default()
    };
    for (at_s, view, cup, fresh, asked, what) in [
        (10, &still, false, Fresh::default(), 1, "the first"),
        (
            100,
            &still,
            false,
            Fresh::default(),
            0,
            "it breathes and nothing happens",
        ),
        (200, &still, true, Fresh::default(), 1, "a cup"),
        (300, &still, false, Fresh::default(), 1, "the cup is gone"),
        (
            400,
            &still,
            false,
            talking(),
            0,
            "somebody talks, no word yet",
        ),
        (
            440,
            &still,
            false,
            found(false),
            0,
            "somebody sits otherwise",
        ),
        (460, &still, false, found(true), 1, "its look found a thing"),
        (500, &still, false, line(), 1, "a line"),
        (600, &still, false, arrived(), 1, "somebody came"),
        (700, &lit, false, Fresh::default(), 1, "a routine is due"),
        (800, &lit, false, Fresh::default(), 0, "it is due still"),
    ] {
        let got = thoughts_in(&mut stream, &model, (at_s, 20), view, cup, fresh).await;
        assert_eq!(got, asked, "{what}: {:?}", stream.take_news());
        stream.take_news();
    }
    // One in need is thought about without a break.
    let mut need = still.clone();
    need.in_need_us = Some(900_000_000);
    let got = thoughts_in(
        &mut stream,
        &model,
        (900, 20),
        &need,
        false,
        Fresh::default(),
    )
    .await;
    assert!(got > 10, "{got}");
}

/// Nor has one whose answer can't be used, and a model that always answers so isn't asked without end.
#[tokio::test]
async fn an_answer_that_cant_be_used_is_no_thought() {
    let still = View {
        nobody_here: true,
        ..awake()
    };
    let bad = || Turn::says(&["no record at all"]);
    let mut turns = vec![bad()];
    turns.extend((0..20).map(|_| Turn::says(&[RECORD])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    let fresh = Fresh::default();
    assert_eq!(
        thoughts_in(&mut stream, &model, (10, 60), &still, false, fresh).await,
        2
    );
    let model = Scripted::new((0..60).map(|_| bad()).collect());
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    let fresh = Fresh::default();
    let got = thoughts_in(&mut stream, &model, (10, 120), &still, false, fresh).await;
    assert!((3..=20).contains(&got), "{got}");
}

/// A thought that failed has thought of nothing: what it had is new still. One that found an act of its own ended thinks once more.
#[tokio::test]
async fn a_thought_that_failed_is_had_again() {
    let mut turns = vec![Turn::says(&[]).ending(pai_mind::model::End::Failed)];
    turns.extend((0..20).map(|_| Turn::says(&[RECORD])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    let still = View {
        nobody_here: true,
        ..awake()
    };
    let got = thoughts_in(
        &mut stream,
        &model,
        (10, 60),
        &still,
        false,
        Fresh::default(),
    )
    .await;
    assert_eq!(got, 2);
    let nodded = Fresh {
        did: vec![crate::stream::Did {
            at_us: 100_000_000,
            ask: "act-7".into(),
            what: "nod".into(),
            went: "did".into(),
        }],
        ..Fresh::default()
    };
    let got = thoughts_in(&mut stream, &model, (100, 40), &still, false, nodded).await;
    assert_eq!(got, 1);
}

/// With nothing new in the room, what it kept for lack of room is still said once nobody speaks: that hung on a thought ending.
#[tokio::test]
async fn what_waits_for_room_is_said_though_nothing_is_new() {
    let model = Scripted::new({
        let mut turns = vec![Turn::says(&[WONDERS])];
        turns.extend((0..12).map(|_| Turn::says(&[RECORD])));
        turns
    });
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    stream.poll(1_000_000, &among(true), Fresh::default());
    until_said(&mut stream, 2_000_000, &among(true)).await;
    stream.poll(3_000_000, &among(true), no_room("1-0"));
    for at_s in [4, 9, 20] {
        assert!(goes_on(&mut stream, at_s, &among(true)).await.is_empty());
    }
    let before = model.asked().len();
    assert!(before <= 3, "{before}");
    assert_eq!(goes_on(&mut stream, 25, &among(false)).await.len(), 1);
}

/// What a thought always waits for, as an event, and what is only told with the next (the page on #13196, 30 December). A hand and a turn to it are the stream's to tell.
#[test]
fn who_arrives_begins_a_thought_and_a_glance_none() {
    use pai_msgs::WorldEventKind as Kind;
    for kind in [
        Kind::Arrived,
        Kind::Left,
        Kind::Known,
        Kind::HandRaised,
        Kind::Laughed,
        Kind::SuddenSound,
        Kind::TaskEnded,
    ] {
        assert!(crate::weigh::always(kind), "{kind:?}");
    }
    for kind in [
        Kind::ConversationOver,
        Kind::SlideOpen,
        Kind::FaceCame,
        Kind::FaceGone,
        Kind::Facing,
        Kind::FacingAway,
        Kind::FacedLine,
        Kind::Near,
        Kind::MovedBack,
        Kind::Talking,
        Kind::Paused,
        Kind::TalkingOver,
        Kind::Conversation,
        Kind::Called,
        Kind::Outcome,
        Kind::Air,
        Kind::RoomBusy,
        Kind::RoomQuiet,
        Kind::Touch,
        Kind::HandOn,
        Kind::HandOff,
        Kind::Muted,
        Kind::SlideShut,
    ] {
        assert!(!crate::weigh::always(kind), "{kind:?}");
    }
}

/// A sentence begins a thought by whom it was for: at once if it was for the lamp or for themselves, or nobody could tell; what others say to each other once
/// they have stopped, all of it together; what nobody said never, and it is told with the next all the same.
#[tokio::test]
async fn what_others_say_is_thought_about_once_they_have_stopped() {
    use pai_msgs::SaidTo;
    let still = View {
        nobody_here: true,
        ..awake()
    };
    let said = |n: u64, to: Option<SaidTo>, open: bool| {
        let id = format!("line-{n}");
        let called = pai_msgs::Called { open, why: None };
        Fresh {
            lines: vec![format!("\"sentence {n}\"")],
            line_ids: vec![id.clone()],
            worded: true,
            said_to: Vec::from_iter(to.map(|to| (id.clone(), to))),
            called: Vec::from_iter((to.is_some() || open).then_some((id, called))),
            ..Fresh::default()
        }
    };
    for (to, open, in_five, later) in [
        (None, true, 1, 0),
        (Some(SaidTo::Themselves), false, 1, 0),
        (Some(SaidTo::NotKnown), false, 1, 0),
        (Some(SaidTo::Person), false, 0, 1),
        (Some(SaidTo::Phone), false, 0, 1),
        (Some(SaidTo::Radio), false, 0, 1),
        (None, false, 0, 1),
        (Some(SaidTo::Nobody), false, 0, 0),
        (Some(SaidTo::Own), false, 0, 0),
    ] {
        let model = Scripted::new(vec![Turn::says(&[RECORD]); 20]);
        let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
        thoughts_in(
            &mut stream,
            &model,
            (10, 5),
            &still,
            false,
            Fresh::default(),
        )
        .await;
        let mut soon = 0;
        for n in 0..4 {
            soon += thoughts_in(
                &mut stream,
                &model,
                (20 + 5 * n, 5),
                &still,
                false,
                said(n, to, open),
            )
            .await;
        }
        assert_eq!(soon, 4 * in_five, "{to:?} {open}");
        let more = thoughts_in(
            &mut stream,
            &model,
            (40, 20),
            &still,
            false,
            Fresh::default(),
        )
        .await;
        assert_eq!(more, later, "{to:?} {open}");
        let fresh = Fresh {
            events: vec!["arrived".into()],
            begins: true,
            ..Fresh::default()
        };
        thoughts_in(&mut stream, &model, (70, 5), &still, false, fresh).await;
        let asked = model.asked().into_iter();
        let told: String = asked.map(|asked| asked.words).collect();
        assert!(
            (0..4).all(|n| told.contains(&format!("sentence {n}"))),
            "{to:?}: {told}"
        );
    }
}

/// What came and was weighed by no thought is thought about still, though nothing else is new: its thought was answered with no record,
/// or whom a line was for was known only once that thought had begun. The clock had brought the next one; without it somebody came
/// and was never greeted.
#[tokio::test]
async fn what_no_thought_has_weighed_begins_one() {
    let id = || "l-1".to_owned();
    let arrived = || Fresh {
        events: vec!["arrived".into()],
        begins: true,
        new: true,
        ..Fresh::default()
    };
    // It was said turned to the lamp, and that is an event that begins its thought before anybody knows more.
    let line = || Fresh {
        begins: true,
        faced_lines: vec![id()],
        lines: vec!["\"did you call them\"".into()],
        line_ids: vec![id()],
        ..Fresh::default()
    };
    // Nobody could tell whom it was for, as is known two seconds later.
    let verdict = || Fresh {
        called: vec![(
            id(),
            pai_msgs::Called {
                open: false,
                why: None,
            },
        )],
        said_to: vec![(id(), pai_msgs::SaidTo::NotKnown)],
        ..Fresh::default()
    };
    for (what, second, came, later) in [
        ("no record", "no record at all", arrived(), Fresh::default()),
        ("its verdict later", RECORD, line(), verdict()),
    ] {
        let mut turns = vec![Turn::says(&[RECORD]), Turn::says(&[second])];
        turns.extend((0..20).map(|_| Turn::says(&[RECORD])));
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
        let view = awake();
        for (at_s, long_s, fresh) in [(10, 10, Fresh::default()), (30, 2, came), (32, 30, later)] {
            thoughts_in(&mut stream, &model, (at_s, long_s), &view, false, fresh).await;
        }
        let asked: Vec<bool> = (model.asked().iter())
            .map(|told| !told.words.contains(crate::weigh::WEIGHED))
            .collect();
        assert_eq!(asked.len(), 3, "{what}: {:?}", stream.take_news());
        assert!(asked[2], "{what}: {asked:?}");
    }
}

/// Others talk for two minutes without a rest, and stop. The one thought behind it is told all of it, and each sentence once: with the newest twelve alone it
/// thought about half a talk, and had the other half as history with the next.
#[tokio::test]
async fn a_long_talk_of_others_is_told_whole_once_they_have_stopped() {
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 10]);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    let view = awake();
    let quiet = Fresh::default;
    thoughts_in(&mut stream, &model, (10, 5), &view, false, quiet()).await;
    for n in 0..24 {
        let (id, at_s) = (format!("line-{n}"), 20 + 5 * n);
        let mut fresh = heard_words(&id, &format!("sentence number {n} of theirs"));
        fresh.heard[0].at_us = at_s * 1_000_000;
        fresh.heard[0].to_lamp = Some(false);
        fresh.said_to = vec![(id, pai_msgs::SaidTo::Person)];
        thoughts_in(&mut stream, &model, (at_s, 1), &view, false, fresh).await;
    }
    assert_eq!(model.asked().len(), 1, "they talk still");
    thoughts_in(&mut stream, &model, (140, 20), &view, false, quiet()).await;
    let asked = model.asked();
    assert_eq!(asked.len(), 2);
    let told = &asked[1].words;
    for n in 0..24 {
        let sentence = format!("sentence number {n} of theirs");
        assert_eq!(told.matches(&sentence).count(), 1, "{sentence}: {told}");
    }
    assert!(told.contains("(12 earlier, told below)"), "{told}");
}

/// Two people say one thing to each other, and a television talks on without a pause: they are thought about ten seconds after their last word, once.
#[tokio::test]
async fn a_television_keeps_nobody_talking() {
    use pai_msgs::SaidTo;
    let still = View {
        nobody_here: true,
        ..awake()
    };
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 20]);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    thoughts_in(
        &mut stream,
        &model,
        (10, 5),
        &still,
        false,
        Fresh::default(),
    )
    .await;
    let mut came = Vec::new();
    for n in 0..8 {
        let to = if n == 0 {
            SaidTo::Person
        } else {
            SaidTo::Radio
        };
        let id = format!("line-{n}");
        let called = pai_msgs::Called {
            open: false,
            why: None,
        };
        let fresh = Fresh {
            lines: vec![format!("\"sentence {n}\"")],
            line_ids: vec![id.clone()],
            worded: true,
            said_to: vec![(id.clone(), to)],
            called: vec![(id, called)],
            ..Fresh::default()
        };
        came.push(thoughts_in(&mut stream, &model, (20 + 6 * n, 6), &still, false, fresh).await);
    }
    assert_eq!(came, [0, 0, 1, 0, 0, 0, 0, 0]);
}

/// Two sentences between others, then a television that talks on every three seconds, and each of its lines is known to be a radio's four seconds after it came.
/// They have stopped all the same.
#[tokio::test]
async fn a_television_known_late_keeps_nobody_talking() {
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 20]);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    let view = awake();
    thoughts_in(&mut stream, &model, (10, 5), &view, false, Fresh::default()).await;
    let mut thoughts = 0;
    for at_s in 20..110_u64 {
        let mut fresh = Fresh::default();
        if at_s % 3 == 2 {
            let id = format!("line-{at_s}");
            fresh = heard_words(&id, &format!("words of second {at_s}"));
            fresh.heard[0].at_us = at_s * 1_000_000;
        }
        if at_s >= 24 && (at_s - 4) % 3 == 2 {
            let to = if at_s - 4 < 26 {
                pai_msgs::SaidTo::Person
            } else {
                pai_msgs::SaidTo::Radio
            };
            fresh.said_to = vec![(format!("line-{}", at_s - 4), to)];
        }
        thoughts += thoughts_in(&mut stream, &model, (at_s, 1), &view, false, fresh).await;
    }
    assert!(
        (1..=2).contains(&thoughts),
        "{thoughts}: {:?}",
        stream.take_news()
    );
}

/// Whether something they wait for has happened got no answer: it is asked again though nothing in the room is new, behind one thought and with the growing
/// wait of a thought that failed. A service in trouble had a thought behind each question (core-loop-m2 and Reviewer 5, 30 December).
#[tokio::test]
async fn what_they_wait_for_is_asked_again_when_nobody_answered() {
    struct Fails(Mutex<(usize, usize)>, usize);
    impl Model for Fails {
        fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
            let told = ask.messages[0]["content"].as_str().unwrap_or_default();
            let mut asked = self.0.lock().unwrap();
            let waits = told.contains("This is what you wait for");
            let fails = waits && asked.0 < self.1;
            (asked.0, asked.1) = (asked.0 + usize::from(waits), asked.1 + usize::from(!waits));
            let (tx, rx) = tokio::sync::mpsc::channel(4);
            let answer = if waits {
                "1: nobody came: not yet"
            } else {
                RECORD
            };
            tokio::spawn(async move {
                let end = if fails {
                    Piece::Failed("status 503".to_owned())
                } else {
                    let _ = tx.send(Piece::Text(answer.to_owned())).await;
                    Piece::Done
                };
                let _ = tx.send(end).await;
            });
            rx
        }
    }
    let view = View {
        nobody_here: true,
        once: vec![crate::once::Once {
            back: pai_msgs::memory_asked::TakeBack::of(Some("p-ana"), 7),
            what: "what they asked you to do once".into(),
            waits: "\"When I'm back\". Asked by them, 45 min ago.".into(),
        }],
        ..awake()
    };
    for (failing, asked, thoughts) in [(1, 2..=2, 1..=2), (99, 3..=9, 3..=9)] {
        let model = std::sync::Arc::new(Fails(Mutex::default(), failing));
        let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
        for at_s in 60..180 {
            let frames = vec![a_desk(at_s * 1_000_000, 0, false)];
            let fresh = Fresh {
                frames,
                ..Fresh::default()
            };
            stream.poll(at_s * 1_000_000, &view, fresh);
            for later in 1..4 {
                tokio::time::sleep(Duration::from_millis(3)).await;
                stream.poll(at_s * 1_000_000 + later, &view, Fresh::default());
            }
        }
        let (questions, all) = *model.0.lock().unwrap();
        assert!(asked.contains(&questions), "{failing}: {questions}");
        assert!(thoughts.contains(&all), "{failing}: {all}");
    }
}

/// With no event of a face, whoever comes to an empty desk begins a thought by the fact that somebody is here, and the last to go another (Mirror PM, 30 December).
#[tokio::test]
async fn whoever_comes_to_an_empty_desk_begins_a_thought_and_the_last_to_go() {
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 10]);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    let here = |someone: bool| {
        let world = json!({"at_ms": 1_000, "people_in_view": u8::from(someone), "here": {"someone": someone, "since_us": 1}});
        crate::stream::view(Some(&world), Some(true))
    };
    for (at_s, someone, asked, what) in [
        (10, false, 1, "the first"),
        (50, false, 0, "nobody is there"),
        (90, true, 1, "somebody comes"),
        (130, true, 0, "they are there still"),
        (170, false, 1, "they have gone"),
        (210, false, 0, "nobody is there"),
    ] {
        let view = here(someone);
        let got = thoughts_in(
            &mut stream,
            &model,
            (at_s, 30),
            &view,
            false,
            Fresh::default(),
        )
        .await;
        assert_eq!(got, asked, "{what}: {:?}", stream.take_news());
        stream.take_news();
    }
}

/// A line said facing the lamp begins no thought by itself, and is taken for the lamp's until somebody has told: a thought that has it already isn't let go
/// for the verdict, to be asked for the very same words once more.
#[tokio::test]
async fn a_thought_that_has_a_faced_line_is_not_let_go_for_its_verdict() {
    for faced in [true, false] {
        let model = Scripted::new(vec![
            Turn::says(&[RECORD]),
            Turn::says(&["actions: none\nseeing: a", " desk"]).every(Duration::from_secs(5)),
            Turn::says(&[RECORD]),
        ]);
        let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
        let view = awake();
        thoughts_in(&mut stream, &model, (10, 5), &view, false, Fresh::default()).await;
        // Something fell as they said it.
        let falls = Fresh {
            events: vec!["sudden_sound".into()],
            begins: true,
            faced_lines: Vec::from_iter(faced.then(|| "l-1".to_owned())),
            ..heard_words("l-1", "what was that?")
        };
        assert!(stream.poll(20_000_000, &view, falls).is_empty());
        let_pass(20).await;
        assert!(stream.stepping());
        let out = stream.poll(21_000_000, &view, by_name("l-1"));
        let cut = matches!(out.as_slice(), [Out::Cut(_)]);
        assert_eq!(cut, !faced, "{faced}: {out:?}");
    }
}
