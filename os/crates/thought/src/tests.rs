//! The stream's tests: the record, the route, and the stream on a scripted model.
use crate::record::{self, Kind, Refused};
use crate::route;
use crate::stream::{
    Cause, Conversation, Fresh, KEEP_EXCHANGES, MOST_KEPT, Out, PACE_ALONE, PACE_EMPTY,
    PACE_TALKING, Stream, View, awake as awake_for, pace, picture,
};
use pai_mind::model::{End, Scripted, Settings, Turn};
use serde_json::json;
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

/// The record's own example in the robot's opening (`record.md`): from its line
/// "Example of a whole record" to the end.
fn openings_example() -> &'static str {
    let opening = crate::stream::DEFAULT_OPENING;
    let at = opening.find("Example of a whole record").unwrap();
    let from = at + opening[at..].find('\n').unwrap() + 1;
    &opening[from..]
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
    let example = record::parse(openings_example()).unwrap();
    assert_eq!(
        example.answers.selection,
        "greet them with a nod and one word"
    );
    let kinds: Vec<Kind> = example.actions.iter().map(|action| action.kind).collect();
    assert_eq!(kinds, [Kind::Body, Kind::Talk, Kind::Note]);
    assert_eq!(example.actions[1].what, "greet them, one word");
}

#[test]
fn nothing_is_no_action_as_none_is() {
    for rest in [
        "actions: nothing",
        "actions: Nothing.",
        "actions:\nnothing",
        "actions: none",
    ] {
        let record = record::parse(&format!("thought: rest\n{rest}")).unwrap();
        assert!(record.actions.is_empty(), "{rest}");
    }
}

#[test]
fn a_note_about_them_goes_out_typed_for_the_owners_page() {
    let record = record::parse(
        "thought: x\nactions:\n- note: about them: likes tea at ten\n- note: About Them: a cat named Pho\n- note: they came in at 9:12",
    )
    .unwrap();
    let [first, second, plain] = &record.actions[..] else {
        panic!("three notes: {:?}", record.actions);
    };
    assert_eq!(first.kind, Kind::Note);
    assert_eq!(first.what, "likes tea at ten");
    assert_eq!(first.args.get("about"), Some(&json!("owner")));
    assert_eq!(second.what, "a cat named Pho");
    assert_eq!(second.args.get("about"), Some(&json!("owner")));
    assert_eq!(plain.what, "they came in at 9:12");
    assert!(plain.args.is_empty());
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
    assert_eq!(record.dropped, 0);
    // Only light is held to nothing here.
    let light = record::parse("thought: x\nactions:\n- light: warm and low").unwrap();
    assert_eq!(light.actions[0].what, "warm and low");
}

#[test]
fn a_body_action_naming_no_move_is_left_out_and_the_step_stands() {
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
        assert_eq!(record.dropped, 1, "{loose}");
        let [talk] = &record.actions[..] else {
            panic!("{loose}: only the talk: {:?}", record.actions);
        };
        assert_eq!(talk.kind, Kind::Talk);
    }
    let inline = record::parse("thought: x\nactions: body: shrug").unwrap();
    assert_eq!((inline.actions.len(), inline.dropped), (0, 1));
    // A kind not on the list still refuses the record.
    assert!(record::parse("thought: x\nactions:\n- dance: a little").is_err());
}

#[test]
fn about_them_is_only_a_notes_and_needs_a_fact() {
    let record = record::parse("thought: x\nactions:\n- talk: about them: ask later").unwrap();
    assert_eq!(record.actions[0].what, "about them: ask later");
    assert!(record.actions[0].args.is_empty());
    let refused = record::parse("thought: x\nactions:\n- note: about them:").unwrap_err();
    assert_eq!(refused, Refused("an action with nothing to do"));
    let given =
        record::parse("thought: x\nactions:\n- note: about them: a fact {\"about\": \"guest\"}")
            .unwrap();
    assert_eq!(given.actions[0].args.get("about"), Some(&json!("guest")));
}

#[test]
fn the_opening_asks_for_the_note_the_parser_types() {
    assert!(crate::stream::DEFAULT_OPENING.contains(record::ABOUT_THEM));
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
fn the_route_is_the_relays_qwen_route_with_thinking_off_and_none_of_the_voices_extras() {
    let settings: Settings = serde_json::from_value(json!({
        "llm_base_url": "https://campaign-api.autonomous.ai/ai",
        "llm_model": "the-voices-own",
        "llm_credential_file": "/etc/pai/voice/key",
        "llm_extra": {"thinking": {"type": "disabled"}, "top_p": 0.9, "stream": false},
    }))
    .unwrap();
    let route = route::route(&settings, route::DEFAULT_MODEL, None).unwrap();
    // The relay's Qwen route, not the voice's DeepSeek one at `.../ai/v1` (#11876 c7968944048).
    assert_eq!(
        route.url,
        "https://campaign-api.autonomous.ai/ai/v1/qwen/v1/chat/completions"
    );
    assert_eq!(route.model, "qwen/qwen4-35b-a3b");
    assert_eq!(route.extra["reasoning_effort"], "none");
    assert_eq!(route.extra["temperature"], 0.3);
    // The voice's own model's fields never reach the stream's.
    assert_eq!(route.extra.len(), 2, "{:?}", route.extra);
    // The relay given as `.../ai/v1` is its `.../ai`: the Qwen route still.
    let mut given_v1 = settings.clone();
    given_v1.llm_base_url = "https://campaign-api.autonomous.ai/ai/v1/".into();
    assert_eq!(
        route::route(&given_v1, route::DEFAULT_MODEL, None)
            .unwrap()
            .url,
        "https://campaign-api.autonomous.ai/ai/v1/qwen/v1/chat/completions"
    );
    // Another model on the relay keeps its `.../ai/v1`.
    assert_eq!(
        route::route(&settings, "deepseek/flash", None).unwrap().url,
        "https://campaign-api.autonomous.ai/ai/v1/chat/completions"
    );
    // `--model-base` is taken as it is, and must still be https.
    assert_eq!(
        route::route(
            &settings,
            "m",
            Some("https://campaign-api.autonomous.ai/ai/v1/other/v1/")
        )
        .unwrap()
        .url,
        "https://campaign-api.autonomous.ai/ai/v1/other/v1/chat/completions"
    );
    assert!(route::route(&settings, "m", Some("http://example.com/v1")).is_err());
    // A stand-in on loopback is taken; plain http elsewhere is not.
    let mut local = settings.clone();
    local.llm_base_url = "http://127.0.0.1:9/v1".into();
    assert_eq!(
        route::route(&local, "qwen/qwen4-35b-a3b", None)
            .unwrap()
            .url,
        "http://127.0.0.1:9/v1/chat/completions"
    );
    local.llm_base_url = "http://example.com/v1".into();
    assert!(route::route(&local, "m", None).is_err());
}

#[test]
fn the_clock_is_busiest_with_the_person_alone() {
    let mut view = View::default();
    assert_eq!(pace(&view), PACE_EMPTY);
    view.people = 1;
    assert_eq!(pace(&view), PACE_ALONE);
    view.conversation_open = true;
    assert_eq!(pace(&view), PACE_TALKING);
}

#[test]
fn the_picture_keeps_who_is_here_and_leaves_the_rest() {
    let world = json!({
        "people_in_view": 1, "facing_lamp": 1, "seq": 9, "at_ms": 5,
        "self": {"mood": {"awake": 0.8}, "health": "ok"},
        "room": null,
    });
    let told: serde_json::Value = serde_json::from_str(&picture(&world)).unwrap();
    assert_eq!(told["people_in_view"], 1);
    assert_eq!(told["mood"]["awake"], 0.8);
    assert!(told.get("seq").is_none() && told.get("room").is_none());
}

fn awake() -> View {
    View {
        awake: true,
        people: 1,
        conversation_open: false,
        picture: "{\"people_in_view\":1}".into(),
    }
}

/// A line heard, `line-3`: told in the next step, starting none.
fn heard(words: &str) -> Fresh {
    Fresh {
        lines: vec![format!("\"{words}\"")],
        line_ids: vec!["line-3".into()],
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

/// Polls every 5 ms at `now_us` until the stream says something, or a second passes.
async fn until_said(stream: &mut Stream, now_us: u64, view: &View) -> Vec<Out> {
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(1) {
        let out = stream.poll(now_us, view, Fresh::default());
        if !out.is_empty() {
            return out;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    Vec::new()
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
            .contains("The picture: {\"people_in_view\":1}")
    );
    // The history holds the moment as a line, without the picture.
    let next = stream.conversation().ask("now");
    assert_eq!(next.messages.len(), 4);
    assert_eq!(next.messages[1]["content"], "A moment (clock)");
    assert_eq!(next.messages[2]["content"], RECORD);
}

/// A step in flight is never cut by a new moment (#12464 c7972389981): a line heard meanwhile
/// waits for the clock's next step, and an event meanwhile starts the next step as soon as this
/// one ends.
#[tokio::test]
async fn a_new_moment_never_cuts_a_step_and_waits_for_the_next() {
    let slow = Turn::says(&["seeing: a desk\n", "thought: x\n", "actions:\n"])
        .every(Duration::from_millis(100));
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
            stream.poll(2_000 + n, &awake(), heard("mm")),
            [],
            "line {n}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let out = until_said(&mut stream, 3_000, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!((step.id.as_str(), step.cause), ("1", Cause::Clock));
    // The lines start no step: the next comes on the clock's turn, and carries them all.
    assert!(!stream.stepping());
    assert!(stream.poll(4_000, &awake(), Fresh::default()).is_empty());
    assert!(!stream.stepping());
    stream.poll(
        3_000 + PACE_ALONE.as_micros() as u64,
        &awake(),
        Fresh::default(),
    );
    assert!(stream.stepping());
    tokio::time::sleep(Duration::from_millis(120)).await;
    // An event mid-step doesn't cut it either: it starts the next step once this one ends.
    assert!(stream.poll(6_000_000, &awake(), called("lamp?")).is_empty());
    let out = until_said(&mut stream, 6_000_001, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!((step.id.as_str(), step.cause), ("2", Cause::Clock));
    assert!(stream.stepping(), "the event's step starts at once");
    let out = until_said(&mut stream, 6_000_002, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!((step.id.as_str(), step.cause), ("3", Cause::Change));
    assert_eq!(step.cause_id.as_deref(), Some("line-3"));
    let asked = model.asked();
    assert_eq!(asked.len(), 3);
    assert_eq!(
        asked[1].words.matches("\"mm\"").count(),
        5,
        "{}",
        asked[1].words
    );
    assert!(asked[2].words.contains("\"lamp?\"") && !asked[2].words.contains("\"mm\""));
    // Every step whole, and each kept.
    assert_eq!(stream.conversation().exchanges(), 3);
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
    let next = stream.conversation().ask("now");
    assert_eq!(next.messages[0]["content"], "opening with yesterday's page");
    assert_eq!(stream.conversation().exchanges(), 1);
    assert_eq!(next.messages.len(), 4);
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
    tokio::time::sleep(Duration::from_millis(20)).await;
    let _ = stream.poll(3_500, &awake(), heard("and this"));
    let cut = stream.afresh("opening".into());
    assert!(matches!(cut, Some(Out::Cut(_))), "{cut:?}");
    assert_eq!(stream.conversation().exchanges(), 0);
    assert!(stream.conversation().summary().is_none());
    let next = stream.conversation().ask("now");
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
async fn it_never_steps_asleep_and_never_tells_what_came_while_asleep() {
    let model = Scripted::new(vec![
        Turn::says(&["x"]).ending(End::Hang),
        Turn::says(&[RECORD]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1_000, &awake(), Fresh::default());
    tokio::time::sleep(Duration::from_millis(20)).await;
    let mut asleep = awake();
    asleep.awake = false;
    // Falling asleep cuts the step; nothing is asked while asleep.
    assert_eq!(
        stream.poll(2_000, &asleep, heard("good night")),
        [Out::Cut(1)]
    );
    assert!(
        stream
            .poll(60_000_000, &asleep, Fresh::default())
            .is_empty()
    );
    assert_eq!(model.asked().len(), 1);
    // Awake again: a step at once, and what came while asleep is not in it.
    stream.poll(61_000_000, &awake(), Fresh::default());
    let out = until_said(&mut stream, 61_000_001, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Step(step, _)] if step.id == "2"));
    assert!(!model.asked()[1].words.contains("good night"));
}

#[tokio::test]
async fn the_clock_steps_only_when_its_turn_comes() {
    let model = Scripted::new(vec![Turn::says(&[RECORD]), Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), Fresh::default());
    until_said(&mut stream, 1_000, &awake()).await;
    let pace_us = PACE_ALONE.as_micros() as u64;
    assert!(
        stream
            .poll(1_000 + pace_us - 1, &awake(), Fresh::default())
            .is_empty()
    );
    assert!(!stream.stepping());
    stream.poll(1_000 + pace_us, &awake(), Fresh::default());
    assert!(stream.stepping());
}

#[tokio::test]
async fn a_failed_or_refused_answer_is_said_and_the_stream_goes_on() {
    let model = Scripted::new(vec![
        Turn::says(&["Sure, here you go."]),
        Turn::says(&["seeing: x"]).ending(End::Failed),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(0, &awake(), Fresh::default());
    let out = until_said(&mut stream, 1, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Refused(1, _)]), "{out:?}");
    stream.poll(10_000_000, &awake(), Fresh::default());
    let out = until_said(&mut stream, 10_000_001, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Failed(2, _)]), "{out:?}");
}

#[test]
fn the_day_so_far_takes_the_place_of_the_older_exchanges() {
    let mut conversation = Conversation::new("opening".into());
    for n in 0..6 {
        conversation.keep(format!("moment {n}"), format!("answer {n}"));
    }
    let ask = conversation.summary_ask(2);
    let told = ask.messages[1]["content"].as_str().unwrap();
    assert!(told.contains("moment 1") && !told.contains("moment 2"));
    conversation.swap("He came in at nine.".into(), 2);
    assert_eq!(conversation.exchanges(), 4);
    let ask = conversation.ask("now");
    assert_eq!(
        ask.messages[0]["content"],
        "opening\n\nThe day so far:\nHe came in at nine."
    );
    assert_eq!(ask.messages[1]["content"], "moment 2");
    // The next summary starts from this one.
    assert!(
        conversation.summary_ask(1).messages[1]["content"]
            .as_str()
            .unwrap()
            .starts_with("Earlier today:\nHe came in at nine.")
    );
}

#[tokio::test]
async fn a_long_history_is_summarised_and_swapped_in_at_a_quiet_moment() {
    // Words before the record are passed over, and kept in the history whole.
    let long = format!("{}\n{RECORD}", "x".repeat(6_000));
    let steps = 5;
    let mut turns: Vec<Turn> = (0..steps).map(|_| Turn::says(&[long.as_str()])).collect();
    turns.push(Turn::says(&["He worked all morning."]));
    turns.push(Turn::says(&[RECORD]));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let pace_us = PACE_ALONE.as_micros() as u64;
    let mut now = 1;
    for _ in 0..steps {
        stream.poll(now, &awake(), Fresh::default());
        let out = until_said(&mut stream, now + 1, &awake()).await;
        assert!(matches!(out.as_slice(), [Out::Step(..)]), "{out:?}");
        now += pace_us + 1;
    }
    // The fifth exchange took the history past its size: the summary is asked.
    let out = until_said(&mut stream, now - pace_us, &awake()).await;
    assert_eq!(out, [Out::Summarised(steps - KEEP_EXCHANGES)]);
    assert_eq!(
        stream.conversation().summary(),
        Some("He worked all morning.")
    );
    assert_eq!(stream.conversation().exchanges(), KEEP_EXCHANGES);
    assert_eq!(model.asked().len(), steps + 1);
    // The next step is asked with the day so far and the kept exchanges.
    stream.poll(now, &awake(), Fresh::default());
    until_said(&mut stream, now + 1, &awake()).await;
    let asked = model.asked();
    let last = asked.last().unwrap();
    assert!(
        last.system
            .ends_with("The day so far:\nHe worked all morning.")
    );
    assert_eq!(last.messages.len(), 1 + 2 * KEEP_EXCHANGES + 1);
}

#[tokio::test]
async fn the_lamps_own_outcome_is_told_but_starts_and_cuts_no_step() {
    let slow = Turn::says(&["seeing: ", "a ", "desk"]).every(Duration::from_millis(100));
    let model = Scripted::new(vec![Turn::says(&[RECORD]), slow, Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), Fresh::default());
    until_said(&mut stream, 2, &awake()).await;
    let own = || Fresh {
        own: vec!["outcome (ask-1)".into()],
        ..Fresh::default()
    };
    // Before the clock's turn, an outcome starts no step.
    assert!(stream.poll(3, &awake(), own()).is_empty());
    assert!(!stream.stepping());
    // On the clock's turn a step starts; an outcome then doesn't cut it.
    let turn = 2 + PACE_ALONE.as_micros() as u64;
    stream.poll(turn, &awake(), Fresh::default());
    assert!(stream.stepping());
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(stream.poll(turn + 1, &awake(), own()).is_empty());
    let out = until_said(&mut stream, turn + 2, &awake()).await;
    assert!(
        matches!(out.as_slice(), [Out::Refused(..)] | [Out::Step(..)]),
        "{out:?}"
    );
    // Both outcomes are told in the next moment.
    stream.poll(
        turn + 3 + PACE_ALONE.as_micros() as u64,
        &awake(),
        Fresh::default(),
    );
    tokio::time::sleep(Duration::from_millis(20)).await;
    let asked = model.asked();
    assert!(asked.last().unwrap().words.contains("outcome (ask-1)"));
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
        "thought: x\nactions:\n- body: nod {}",
        serde_json::Value::Object(args)
    );
    assert!(record::parse(&many).is_err());
}

#[test]
fn awake_needs_the_slide_open_the_mood_awake_and_no_sleep_hold() {
    let world = json!({"muted": false, "quiet_hours": false, "privacy": "open", "hold": []});
    assert!(awake_for(Some(&world), None, Some(false)));
    assert!(awake_for(Some(&world), Some(true), Some(false)));
    // No fresh world or mood: asleep.
    assert!(!awake_for(None, None, Some(false)));
    assert!(!awake_for(Some(&world), None, None));
    assert!(!awake_for(Some(&world), None, Some(true)));
    assert!(!awake_for(Some(&world), Some(false), Some(false)));
    for (field, value) in [
        ("muted", json!(true)),
        ("quiet_hours", json!(true)),
        ("privacy", json!("closed")),
        ("privacy", json!("unknown")),
        ("hold", json!([{"scope": "own", "why": "asleep"}])),
    ] {
        let mut not = world.clone();
        not[field] = value;
        assert!(!awake_for(Some(&not), None, Some(false)), "{field}");
    }
    let mut no_slide = world.clone();
    no_slide.as_object_mut().unwrap().remove("privacy");
    assert!(!awake_for(Some(&no_slide), None, Some(false)));
    // Another hold isn't sleep.
    let mut held = world.clone();
    held["hold"] = json!([{"scope": "voice", "why": "talking"}]);
    assert!(awake_for(Some(&held), None, Some(false)));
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

#[tokio::test]
async fn a_talk_in_a_step_a_line_started_answers_that_line() {
    let out = talk_step(TALK, heard("what time is it?")).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!(step.actions[0].answers.as_deref(), Some("line-3"));
    // On the clock, with no line, a talk is the lamp's own.
    let out = talk_step(TALK, Fresh::default()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!(step.actions[0].answers, None);
}

#[tokio::test]
async fn a_talk_may_name_a_line_the_moment_told_and_no_other() {
    let named = "thought: x\nactions:\n- talk: answer {\"answers\": \"line-3\", \"soft\": true}\n";
    let out = talk_step(named, heard("hello")).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!(step.actions[0].answers.as_deref(), Some("line-3"));
    assert_eq!(json!(step.actions[0].args), json!({"soft": true}));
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
    assert!(stream.poll(2, &awake(), called("hello")).is_empty());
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
        (Cause::Change, Some("line-3"))
    );
    assert!(model.asked()[1].words.contains("hello"));
}

#[tokio::test]
async fn a_failed_summary_is_not_asked_again_until_the_history_grows() {
    let long = format!("{}\n{RECORD}", "x".repeat(6_000));
    let steps = 5;
    let mut turns: Vec<Turn> = (0..steps).map(|_| Turn::says(&[long.as_str()])).collect();
    turns.push(Turn::says(&["half"]).ending(End::Failed));
    turns.push(Turn::says(&[long.as_str()]));
    turns.push(Turn::says(&["He worked all morning."]));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into());
    let pace_us = PACE_ALONE.as_micros() as u64;
    let mut now = 1;
    for _ in 0..steps {
        stream.poll(now, &awake(), Fresh::default());
        until_said(&mut stream, now + 1, &awake()).await;
        now += pace_us + 1;
    }
    // The summary is asked once and fails; polling on doesn't ask it again.
    for _ in 0..40 {
        stream.poll(now - pace_us, &awake(), Fresh::default());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(model.asked().len(), steps + 1);
    // One more exchange, and it's asked again, and swapped in.
    stream.poll(now, &awake(), Fresh::default());
    until_said(&mut stream, now + 1, &awake()).await;
    let out = until_said(&mut stream, now + 2, &awake()).await;
    assert_eq!(out, [Out::Summarised(steps + 1 - KEEP_EXCHANGES)]);
    assert_eq!(model.asked().len(), steps + 3);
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
        lines: (0..MOST_KEPT + 10)
            .map(|n| format!("\"line {n}\""))
            .collect(),
        line_ids: (0..MOST_KEPT + 10).map(|n| format!("line-{n}")).collect(),
        cause_id: Some(format!("line-{}", MOST_KEPT + 9)),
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
    assert!(words.contains(&format!("\"line {}\"", MOST_KEPT + 9)));
}

#[tokio::test]
async fn falling_asleep_forgets_what_was_waiting() {
    let pieces: Vec<&str> = std::iter::repeat_n("x ", 20).chain([RECORD]).collect();
    let slow = Turn::says(&pieces).every(Duration::from_millis(100));
    let model = Scripted::new(vec![slow, Turn::says(&[RECORD])]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), Fresh::default());
    tokio::time::sleep(Duration::from_millis(1_600)).await;
    // Heard while a step too old to cut runs: it waits for the next moment.
    stream.poll(2, &awake(), heard("my pin is 4471"));
    let mut asleep = awake();
    asleep.awake = false;
    // Muted now: the waiting line is let go with the step.
    assert_eq!(stream.poll(3, &asleep, Fresh::default()), [Out::Cut(1)]);
    stream.poll(60_000_000, &awake(), Fresh::default());
    until_said(&mut stream, 60_000_001, &awake()).await;
    let asked = model.asked();
    assert!(!asked.last().unwrap().words.contains("4471"));
    assert!(asked.last().unwrap().words.contains("A new moment (clock)"));
}

#[test]
fn the_picture_carries_the_needs() {
    let world = json!({"self": {"needs": {"company": 0.7, "rest": 0.1, "curiosity": 0.3}}});
    let told: serde_json::Value = serde_json::from_str(&picture(&world)).unwrap();
    assert_eq!(told["needs"]["company"], 0.7);
}

#[tokio::test]
async fn a_talk_in_a_clock_step_that_told_a_line_answers_it() {
    // The line's own step fails; the next, on the clock, tells the line again and talks.
    let model = Scripted::new(vec![
        Turn::says(&["x"]).ending(End::Failed),
        Turn::says(&[TALK]),
    ]);
    let mut stream = Stream::new(model.clone(), "opening".into());
    stream.poll(1, &awake(), heard("what time is it?"));
    let out = until_said(&mut stream, 2, &awake()).await;
    assert!(matches!(out.as_slice(), [Out::Failed(1, _)]), "{out:?}");
    stream.poll(10_000_000, &awake(), Fresh::default());
    let out = until_said(&mut stream, 10_000_001, &awake()).await;
    let [Out::Step(step, _)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!(step.cause, Cause::Clock);
    assert!(model.asked()[1].words.contains("what time is it?"));
    assert_eq!(step.actions[0].answers.as_deref(), Some("line-3"));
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
            model: route::DEFAULT_MODEL.into(),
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
    // Mid-step: a frame, a line, then a call. None cuts the step.
    let frame = Fresh {
        frames: vec!["a frame: a man at the desk".into()],
        ..heard("hello")
    };
    assert_eq!(stream.poll(2_000, &awake(), frame), []);
    assert_eq!(stream.poll(2_001, &awake(), called("what time is it?")), []);
    let out = until_said(&mut stream, 3_000, &awake()).await;
    assert!(
        matches!(out.as_slice(), [Out::Step(step, _)] if step.id == "1"),
        "{out:?}"
    );
    // The call's step starts at once, and is refused.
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
    // The refused step left the history as it was: the opening, step 1's exchange, the moment;
    // every content a word or more, the roles in turn.
    for (at, request) in asked.iter().enumerate() {
        let messages = request.body["messages"].as_array().unwrap();
        let roles: Vec<&str> = messages
            .iter()
            .map(|m| m["role"].as_str().unwrap())
            .collect();
        let want: &[&str] = if at == 0 {
            &["system", "user"]
        } else {
            &["system", "user", "assistant", "user"]
        };
        assert_eq!(roles, want, "request {at}");
        assert!(
            messages
                .iter()
                .all(|m| !m["content"].as_str().unwrap().is_empty())
        );
        assert_eq!(request.body["reasoning_effort"], "none");
        assert_eq!(request.body["model"], "qwen/qwen4-35b-a3b");
    }
    let messages = |at: usize| asked[at].body["messages"].as_array().unwrap().clone();
    let refused = messages(1)[3]["content"].as_str().unwrap().to_owned();
    assert!(refused.contains("Frames:") && refused.contains("what time is it?"));
    let next = messages(2)[3]["content"].as_str().unwrap().to_owned();
    assert!(
        !next.contains("Frames:") && !next.contains("what time is it?"),
        "{next}"
    );
    // Only the whole steps are kept.
    assert_eq!(stream.conversation().exchanges(), 2);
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
    assert!(!refused("no whole answer in time"));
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

/// Only the eight kinds the contract names start a step at once (0.47): not the lamp's
/// own doing, not what each line in a busy room brings.
#[test]
fn only_the_eight_kinds_start_a_step() {
    use pai_msgs::WorldEventKind as K;
    for kind in [
        K::Arrived,
        K::Left,
        K::FaceCame,
        K::Facing,
        K::Touch,
        K::Called,
        K::Laughed,
        K::FacedLine,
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
    }
}

/// `thought/listening`: one answer for each line a talk of the step answers, a yes only when its
/// `listening` starts `for me:`.
#[test]
fn a_step_says_of_each_line_it_answers_whether_it_was_for_the_lamp() {
    let step = |listening: &str, actions: serde_json::Value| -> pai_msgs::ThoughtStep {
        serde_json::from_value(json!({
            "id": "s-1", "at_us": 1, "cause": "clock",
            "answers": {"seeing": "", "listening": listening, "people": "", "mood": "",
                        "awareness": "", "thought": "", "habits": "", "selection": "",
                        "learning": ""},
            "actions": actions,
        }))
        .unwrap()
    };
    let talk = json!([{"kind": "talk", "what": "tell him", "answers": "l-1"}]);
    for (heard, for_me) in [
        ("for me: he asks the time", true),
        (" For me: he asks the time", true),
        ("he asks the time", false),
        ("not for me: he is on a call", false),
        ("", false),
    ] {
        let said = crate::stream::listening(&step(heard, talk.clone()), 7);
        assert_eq!(said.len(), 1, "{heard}");
        assert_eq!(said[0].check(), Ok(()));
        assert_eq!(
            (said[0].line.as_str(), said[0].step.as_str()),
            ("l-1", "s-1")
        );
        assert_eq!((said[0].for_me, said[0].at_us), (for_me, 7), "{heard}");
    }
    // Two talks on one line say it once; the lamp's own talk and a move answer nobody.
    let twice = json!([talk[0], talk[0], {"kind": "talk", "what": "greet him"},
        {"kind": "body", "what": "nod"}]);
    assert_eq!(
        crate::stream::listening(&step("for me: x", twice), 7).len(),
        1
    );
    let own = json!([{"kind": "talk", "what": "greet him"}]);
    assert!(crate::stream::listening(&step("for me: x", own), 7).is_empty());
}

#[test]
fn a_timer_takes_a_label_and_its_seconds_and_one_without_them_is_left_out() {
    let record = record::parse(
        "thought: x\nactions:\n- timer: tea {\"seconds\": 600}\n- talk: say it's set",
    )
    .unwrap();
    let [timer, talk] = &record.actions[..] else {
        panic!("{:?}", record.actions);
    };
    assert_eq!((timer.kind, timer.what.as_str()), (Kind::Timer, "tea"));
    assert_eq!(timer.args.get("seconds"), Some(&json!(600)));
    assert_eq!(talk.kind, Kind::Talk);
    // No seconds, or seconds the contract refuses: only the timer goes, and the talk stands.
    for loose in [
        "tea for ten minutes",
        "tea {\"seconds\": 0}",
        "tea {\"minutes\": 10}",
    ] {
        let record = record::parse(&format!(
            "thought: x\nactions:\n- timer: {loose}\n- talk: say it's set"
        ))
        .unwrap();
        assert_eq!((record.actions.len(), record.dropped), (1, 1), "{loose}");
    }
}
