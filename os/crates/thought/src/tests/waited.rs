//! When it asks its model: to understand something new, or to decide about something it was waiting for (the product owner, 30 December, #13196). The page is in
//! `os/docs/when-it-thinks.md`; the cases are Radio's and those of whoever found one.
use super::*;
use crate::stream::{Did, Heard, Said};

fn waiting(line: &str) -> Turn {
    let record = RECORD.replace("actions:", &format!("waits for: {line}\nactions:"));
    Turn::says(&[&record])
}

/// Somebody who works at the desk, with `more` of the world.
fn desk(more: serde_json::Value) -> View {
    let mut world = json!({"room": "quiet", "here": {"someone": true}, "air": {"feel": "fresh"}, "seen": {"light": {"dark": false}},
        "people": [{"track": "t-1", "visit": {"id": "v-1"}, "facing": false}]});
    let (world_fields, more) = (world.as_object_mut().unwrap(), more.as_object().unwrap());
    world_fields.extend(more.clone());
    View {
        now: pai_mind::now::Now::of(&world),
        world,
        clock: Some((15 * 60, 2)),
        ..awake()
    }
}

fn plain() -> View {
    desk(json!({}))
}

/// A stream that has thought once at 10 s, and said `line` of what it waits for.
async fn waits(line: &str) -> (std::sync::Arc<Scripted>, Stream) {
    let mut turns = vec![waiting(line)];
    turns.extend(vec![Turn::says(&[RECORD]); 40]);
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    let first = thoughts_in(
        &mut stream,
        &model,
        (10, 5),
        &plain(),
        false,
        Fresh::default(),
    )
    .await;
    assert_eq!(first, 1);
    (model, stream)
}

fn an_answer() -> Said {
    Said {
        answers: Some("line-0".into()),
        at_us: 1,
        text: "It's half past three.".into(),
        cut: false,
        heard: None,
        ask: None,
        own: true,
        due: false,
    }
}

fn an_end(ask: &str, went: &str) -> Fresh {
    Fresh {
        did: vec![Did {
            at_us: 1_000_000,
            ask: ask.into(),
            what: "move.nod".into(),
            went: went.into(),
        }],
        ..Fresh::default()
    }
}

/// Nor does it ask whether a skill fits: that question comes behind a thought, and has what happened meanwhile.
#[tokio::test]
async fn what_begins_no_thought_asks_for_no_skill_either() {
    const S: u64 = 1_000_000;
    let water = skill("sip-of-water", "A hint to drink.", &[], false);
    let (model, stream) = Picks::stream(&[], &[water]);
    let mut stream = stream.only_for_what_it_waits_for();
    let steps = |model: &Picks| model.steps.lock().unwrap().len();
    picked(&mut stream, 10 * S, &plain(), Fresh::default()).await;
    assert_eq!((steps(&model), model.asked().len()), (1, 1));
    let stuffy = desk(json!({"air": {"feel": "stuffy", "co2_ppm": 1_400}}));
    for n in 2..12 {
        let line = Fresh {
            said_to: vec![(format!("line-{}", n * 10 * S), pai_msgs::SaidTo::Person)],
            ..judged(n * 10 * S, "see you at the meeting")
        };
        picked(&mut stream, n * 10 * S, &stuffy, line).await;
    }
    assert_eq!((steps(&model), model.asked().len()), (1, 1));
    let comes = Fresh {
        events: vec!["arrived (t-3)".into()],
        begins: true,
        ..Fresh::default()
    };
    picked(&mut stream, 130 * S, &stuffy, comes).await;
    picked(&mut stream, 140 * S, &stuffy, Fresh::default()).await;
    let asked = model.asked();
    assert_eq!((steps(&model), asked.len()), (2, 2), "{asked:#?}");
    let last = asked.last().unwrap();
    assert!(
        last.contains("see you at the meeting") && last.contains("arrived (t-3)"),
        "{last}"
    );
}

/// What happens all day at a desk begins no thought by itself, and all of it is told with the next.
#[tokio::test]
async fn a_day_at_a_desk_is_noticed_and_asks_nobody() {
    let (model, mut stream) = waits("nothing").await;
    let glance = Fresh {
        own: vec!["face_came (t-2)".into(), "near (t-1)".into()],
        came: vec![crate::waits::On::Another],
        ..Fresh::default()
    };
    let others = Fresh {
        said_to: vec![("line-60000000".into(), pai_msgs::SaidTo::Person)],
        ..judged(60_000_000, "see you at the meeting")
    };
    let mut at_s = 20;
    for (what, view, fresh, cup) in [
        ("a face", plain(), glance, false),
        (
            "its own act ended as meant",
            plain(),
            an_end("run-1-0", "did, your ask"),
            false,
        ),
        (
            "another part's was cut",
            plain(),
            an_end("attention-3", "cut"),
            false,
        ),
        (
            "the air",
            desk(json!({"air": {"feel": "stuffy"}})),
            Fresh::default(),
            false,
        ),
        (
            "the light",
            desk(json!({"seen": {"light": {"dark": true}}})),
            Fresh::default(),
            false,
        ),
        ("others talk", plain(), others, false),
        (
            "the picture, and no look has said what it is",
            plain(),
            Fresh::default(),
            true,
        ),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 20), &view, cup, fresh).await;
        assert_eq!(began, 0, "{what}: {:?}", stream.take_news());
        at_s += 20;
    }
    let comes = Fresh {
        events: vec!["arrived (t-3)".into()],
        begins: true,
        ..Fresh::default()
    };
    assert_eq!(
        thoughts_in(&mut stream, &model, (at_s, 10), &plain(), false, comes).await,
        1
    );
    let told = model.asked().pop().unwrap().words;
    for one in [
        "face_came (t-2)",
        "see you at the meeting",
        "act glance (did",
        "arrived (t-3)",
    ] {
        assert!(told.contains(one), "{one}: {told}");
    }
}

/// What it always waits for, each once.
#[tokio::test]
async fn what_is_always_waited_for_begins_one_thought_each() {
    let (model, mut stream) = waits("nothing").await;
    let faces = |visit: &str, person: Option<&str>| {
        desk(
            json!({"people": [{"track": "t-1", "visit": {"id": visit}, "facing": true, "person": person}]}),
        )
    };
    let facing = faces("v-1", None);
    let (ana, ben) = (faces("v-2", Some("p-ana")), faces("v-4", Some("p-ben")));
    let two = |first: &str, second: &str| {
        let face = |track: &str, visit: &str| json!({"track": track, "visit": {"id": visit}, "facing": true});
        desk(json!({"people": [face("t-1", first), face("t-2", second)]}))
    };
    let found = || Fresh {
        finds: true,
        looked: vec![(1, "new: a blue pen".into())],
        ..Fresh::default()
    };
    let came = Fresh {
        events: vec!["arrived (t-2)".into()],
        begins: true,
        arrived: true,
        ..Fresh::default()
    };
    let looked = Fresh {
        finds: true,
        looked: vec![(1, "new: a red cup".into())],
        ..Fresh::default()
    };
    let over = Fresh {
        own: vec!["conversation_over".into()],
        talk_over: true,
        said: vec![an_answer()],
        ..Fresh::default()
    };
    let misheard = Fresh {
        own: vec!["conversation_over".into()],
        talk_over: true,
        ..Fresh::default()
    };
    let called = Fresh {
        talk_over: true,
        heard: vec![Heard {
            at_us: 1,
            line: "line-1".into(),
            text: "Hey Lamp, are you there?".into(),
            read: "Hey Lamp, are you there?".into(),
            to_lamp: Some(true),
        }],
        ..Fresh::default()
    };
    let outdone = Fresh {
        outdone: vec!["run-3-1".into()],
        ..an_end("run-3-1", "cut, outranked, by dance, your ask")
    };
    let due = desk(json!({"signals": {"due": {"id": 7}}}));
    let mut asked = plain();
    asked.asked.push("Tell me when the desk is clear.".into());
    let mut at_s = 20;
    for (what, view, fresh, thoughts) in [
        ("they turn to it", &facing, Fresh::default(), 1),
        ("they look away", &plain(), Fresh::default(), 0),
        (
            "and up again, in the same visit",
            &facing,
            Fresh::default(),
            0,
        ),
        (
            "their face was lost and found: another visit",
            &faces("v-3", None),
            Fresh::default(),
            0,
        ),
        // Each of these thoughts sees them turned to it in another visit, and they are one all the same.
        (
            "a look, with their face found anew",
            &faces("v-5", None),
            found(),
            1,
        ),
        ("and once more", &faces("v-6", None), found(), 1),
        (
            "a second one beside them turns to it",
            &two("v-6", "v-7"),
            Fresh::default(),
            1,
        ),
        (
            "both faces were lost and found",
            &two("v-8", "v-9"),
            Fresh::default(),
            0,
        ),
        ("and is known by now", &ana, Fresh::default(), 0),
        ("somebody comes", &plain(), came, 1),
        ("and turns to it", &ana, Fresh::default(), 1),
        (
            "somebody it knows as another turns to it",
            &ben,
            Fresh::default(),
            1,
        ),
        ("and the first again", &ana, Fresh::default(), 0),
        ("a look has found a thing", &plain(), looked, 1),
        ("a talk is over", &plain(), over, 1),
        ("its name was misheard", &plain(), misheard, 0),
        ("it was called and said nothing", &plain(), called, 1),
        ("a timer rings", &due, Fresh::default(), 1),
        ("they have stopped it", &plain(), Fresh::default(), 0),
        ("something is asked of it", &asked, Fresh::default(), 1),
        (
            "what it had asked for failed",
            &asked,
            an_end("run-3-0", "failed, stuck, your ask"),
            1,
        ),
        ("its own next act took its place", &asked, outdone, 0),
        (
            "a hand stopped it",
            &asked,
            an_end("run-3-2", "cut, stopped, your ask"),
            1,
        ),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 20), view, false, fresh).await;
        assert_eq!(began, thoughts, "{what}: {:?}", stream.take_news());
        stream.take_news();
        at_s += 20;
    }
}

/// The desk with the pads as `pai-world` tells them: the hand told of last, its number and whether that word said it let go, and since when a
/// hand is there or none.
fn pads(contact: u64, released: bool, hand: bool, since_s: f64) -> View {
    let us = |s: f64| (s * 1e6) as u64;
    let mut touch = json!({"stamp": {"clock_id": "c", "at_us": 1, "sequence": 1}, "session_id": "s", "reader_session_id": "r", "enabled": true,
        "source": "head", "name": "head", "contact_id": contact, "gesture": if released { "tap" } else { "touch" }, "when_speaking": "stop",
        "when_quiet": "notice", "when_asleep": null, "began_us": 1, "observed_us": 1, "released_us": null, "active_mask": 1,
        "active_names": ["head"], "position": null, "toward_pad": null, "distance": 0.0, "speed": 0.0});
    if released {
        touch["released_us"] = json!(1);
    }
    let head = json!({"hand": hand, "since_us": us(since_s)});
    desk(json!({"signals": {"touch": touch, "head": head}}))
}

/// `controls/touch` said a word of it at `at_s`.
fn touched(at_s: f64) -> Fresh {
    Fresh {
        own: vec!["touch".into()],
        touched: Some((at_s * 1e6) as u64),
        ..Fresh::default()
    }
}

/// One hand is one thought, once it is off, however many words it is told in (Touch, 30 December): there, stroking, holding. As it comes, the
/// pads' newest state is still the one before it, and says that nobody is there (Radio's `door-hand`: it began one at 0.0 s).
#[tokio::test]
async fn a_hand_is_one_thought_once_it_is_off() {
    let (model, mut stream) = waits("nothing").await;
    let nobody = || Fresh::default();
    let mut at = async |at_s: u64, for_s: u64, view: &View, fresh: Fresh| {
        thoughts_in(&mut stream, &model, (at_s, for_s), view, false, fresh).await
    };
    // The word is there, and the state of the pads is still from before it, or only as old: the world makes it so at each touch.
    assert_eq!(
        at(20, 1, &pads(1, false, false, 2.0), touched(20.0)).await,
        0
    );
    assert_eq!(at(21, 1, &pads(1, false, false, 20.0), nobody()).await, 0);
    let on = pads(1, false, true, 20.0);
    assert_eq!(at(22, 1, &on, touched(22.0)).await, 0, "it strokes");
    assert_eq!(at(23, 40, &on, touched(23.0)).await, 0, "it holds");
    assert_eq!(at(63, 20, &pads(1, false, false, 63.0), nobody()).await, 1);
    // The next one is another.
    let on = pads(2, false, true, 90.0);
    assert_eq!(at(90, 5, &on, touched(90.0)).await, 0);
    assert_eq!(at(95, 20, &pads(2, false, false, 95.0), nobody()).await, 1);
}

/// A tap is told as it lets go: that word comes with the state that it is off, before it or behind it, and is no second thought (`door-pat`).
#[tokio::test]
async fn a_tap_is_one_thought_whichever_comes_first() {
    for word_first in [true, false] {
        let (model, mut stream) = waits("nothing").await;
        let mut at = async |at_s: u64, for_s: u64, view: &View, fresh: Fresh| {
            thoughts_in(&mut stream, &model, (at_s, for_s), view, false, fresh).await
        };
        let on = pads(1, false, true, 20.0);
        assert_eq!(at(20, 1, &on, touched(20.0)).await, 0);
        let (tapped, off) = (pads(1, true, false, 21.0), pads(1, false, false, 21.0));
        let thoughts = if word_first {
            at(21, 20, &tapped, touched(21.0)).await
        } else {
            at(21, 10, &off, Fresh::default()).await + at(31, 20, &tapped, touched(21.0)).await
        };
        assert_eq!(thoughts, 1, "{word_first}");
    }
}

/// Somebody comes in while a hand lies there: that is a thought of its own, and the hand has its own once it is off.
#[tokio::test]
async fn a_thought_in_the_middle_of_a_hand_does_not_use_it_up() {
    let (model, mut stream) = waits("nothing").await;
    let on = pads(1, false, true, 20.0);
    let mut at = async |at_s: u64, for_s: u64, view: &View, fresh: Fresh| {
        thoughts_in(&mut stream, &model, (at_s, for_s), view, false, fresh).await
    };
    assert_eq!(at(20, 5, &on, touched(20.0)).await, 0);
    let comes = Fresh {
        own: vec!["arrived".into()],
        begins: true,
        ..Fresh::default()
    };
    assert_eq!(at(25, 20, &on, comes).await, 1);
    let off = pads(1, false, false, 45.0);
    assert_eq!(at(45, 20, &off, Fresh::default()).await, 1);
    assert_eq!(at(65, 20, &off, Fresh::default()).await, 0, "once");
}

/// Held until it sleeps, the hand was a switch, and there is nothing in it to understand (Welcome, 30 December). The thought it has as it wakes is told of
/// it, and is the only one.
#[tokio::test]
async fn the_hand_that_sends_it_to_sleep_begins_none() {
    let (model, mut stream) = waits("nothing").await;
    let asleep = |view: View| View {
        sent_to_sleep: true,
        ..view
    };
    let mut at = async |at_s: u64, for_s: u64, view: &View, fresh: Fresh| {
        thoughts_in(&mut stream, &model, (at_s, for_s), view, false, fresh).await
    };
    let on = pads(1, false, true, 20.0);
    assert_eq!(at(20, 3, &on, touched(20.0)).await, 0);
    assert_eq!(at(23, 2, &asleep(on), touched(23.0)).await, 0);
    let off = pads(1, false, false, 25.0);
    assert_eq!(at(25, 40, &asleep(off), Fresh::default()).await, 0);
    let wakes = Fresh {
        own: vec!["unmuted".into()],
        begins: true,
        ..Fresh::default()
    };
    assert_eq!(at(65, 40, &pads(1, false, false, 25.0), wakes).await, 1);
    let told = model.asked().pop().unwrap();
    assert!(format!("{told:?}").contains("touch"), "{told:?}");
}

/// While nobody can say what the pads feel, no hand is over.
#[tokio::test]
async fn a_hand_is_not_over_while_nobody_can_say() {
    let (model, mut stream) = waits("nothing").await;
    let mut lost = pads(1, false, true, 20.0);
    lost.world["signals"]["head"] = json!({});
    let mut at = async |at_s: u64, for_s: u64, view: &View, fresh: Fresh| {
        thoughts_in(&mut stream, &model, (at_s, for_s), view, false, fresh).await
    };
    assert_eq!(at(20, 20, &lost, touched(20.0)).await, 0);
    let again = pads(1, false, false, 40.0);
    assert_eq!(at(40, 20, &again, Fresh::default()).await, 1);
}

/// Of the rest only what the last thought had named, and once; what it left out waits for the next.
#[tokio::test]
async fn what_a_thought_waits_for_begins_the_next() {
    let (model, mut stream) = waits("the air, laughter; again in 30").await;
    let laughs = || Fresh {
        own: vec!["laughed".into()],
        came: vec![crate::waits::On::Laughter],
        ..Fresh::default()
    };
    let (dark, stale) = (
        desk(json!({"seen": {"light": {"dark": true}}})),
        desk(json!({"air": {"feel": "stuffy"}})),
    );
    let mut at_s = 20;
    for (what, view, fresh, thoughts) in [
        ("it gets dark", &dark, Fresh::default(), 0),
        ("the air is stuffy", &stale, Fresh::default(), 1),
        (
            "and fresh again, and nobody waits any more",
            &plain(),
            Fresh::default(),
            0,
        ),
        ("somebody laughs", &plain(), laughs(), 1),
        ("and once more", &plain(), laughs(), 0),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 20), view, false, fresh).await;
        assert_eq!(began, thoughts, "{what}: {:?}", stream.take_news());
        stream.take_news();
        at_s += 20;
    }
    let asked = model.asked();
    assert!(
        asked[1]
            .words
            .contains("What you were waiting for has come: the air, for "),
        "{}",
        asked[1].words
    );
    assert!(
        asked[1]
            .words
            .contains("You are still waiting for: laughter, for "),
        "{}",
        asked[1].words
    );
}

/// On the phone they listen too, and two who go on behind a sip of tea have one talk: it has stopped once the world says so. Also where a hand was on it in the middle, and that thought was
/// told all they had said by then.
#[tokio::test]
async fn it_waits_for_their_talk_or_their_call_to_stop() {
    use pai_msgs::SaidTo::{Person, Phone};
    for (line, to, begins) in [
        ("their talk; their call", Person, 1),
        ("their call", Phone, 1),
        ("their call", Person, 0),
        ("their talk", Phone, 0),
    ] {
        let (model, mut stream) = waits(line).await;
        let talks = desk(json!({"room": "busy", "voices_recent": 1}));
        let quiet = desk(json!({"room": "quiet", "voices_recent": 0}));
        for at_s in (20..41).step_by(3) {
            let at_us = at_s * 1_000_000;
            let fresh = Fresh {
                said_to: vec![(format!("line-{at_us}"), to)],
                ..judged(at_us, "and then she said")
            };
            let began = thoughts_in(&mut stream, &model, (at_s, 3), &talks, false, fresh).await;
            assert_eq!(began, 0, "{line}: they talk still");
        }
        let bang = Fresh {
            events: vec!["sudden_sound".into()],
            begins: true,
            ..Fresh::default()
        };
        let mut none = 0;
        for (at_s, long_s, view, fresh, thoughts) in [
            (41, 5, &talks, bang, 1),
            (46, 40, &talks, Fresh::default(), 0),
            (86, 20, &quiet, Fresh::default(), begins),
            (106, 20, &quiet, Fresh::default(), 0),
        ] {
            none += 1;
            let began = thoughts_in(&mut stream, &model, (at_s, long_s), view, false, fresh).await;
            assert_eq!(began, thoughts, "{line} {to:?}: {none}");
        }
    }
}

/// A television is on: the room stays busy, and a voice is always heard. Their talk or their call is over all the same once only the television has been heard for a minute, and once.
#[tokio::test]
async fn a_television_keeps_nobody_talking() {
    use pai_msgs::SaidTo::{Person, Phone, Radio};
    for (line, to) in [("their talk", Person), ("their call", Phone)] {
        let (model, mut stream) = waits(line).await;
        let on = desk(json!({"room": "busy", "voices_recent": 1}));
        let mut began = Vec::new();
        for at_s in (20..200).step_by(10) {
            let at_us = at_s * 1_000_000;
            // They talk until 0:50, the television beside them all along.
            let who = if at_s <= 50 && at_s % 20 != 0 {
                to
            } else {
                Radio
            };
            let fresh = Fresh {
                said_to: vec![(format!("line-{at_us}"), who)],
                ..judged(at_us, "and then she said")
            };
            if thoughts_in(&mut stream, &model, (at_s, 10), &on, false, fresh).await > 0 {
                began.push(at_s);
            }
        }
        assert_eq!(began, [110], "{line}");
    }
}

/// Somebody says one sentence to another in a quiet room, and that was it.
#[tokio::test]
async fn one_sentence_is_no_talk() {
    let (model, mut stream) = waits("their talk").await;
    let quiet = desk(json!({"room": "quiet", "voices_recent": 1}));
    let said = Fresh {
        said_to: vec![("line-20000000".into(), pai_msgs::SaidTo::Person)],
        ..judged(20_000_000, "Is the window open?")
    };
    let began = thoughts_in(&mut stream, &model, (20, 40), &quiet, false, said).await;
    assert_eq!(began, 0);
}

/// "Back in ten minutes", and nobody comes: the hour is the news. Two minutes in, a hand is on its head and that thought says nothing of it. Also asleep, and where the
/// very thought that was told of the hour fails.
#[tokio::test]
async fn an_hour_it_named_stands_until_it_was_told() {
    for asleep in [false, true] {
        let mut turns = vec![waiting("at 15:10 whether they are back; again in 60"); 1];
        turns.extend([Turn::says(&[RECORD]), Turn::says(&["what hour"])]);
        turns.extend(vec![Turn::says(&[RECORD]); 5]);
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into()).only_for_what_it_waits_for();
        let mut view = plain();
        let comes = Fresh {
            events: vec!["arrived (t-3)".into()],
            begins: true,
            ..Fresh::default()
        };
        assert_eq!(
            thoughts_in(&mut stream, &model, (10, 5), &view, false, Fresh::default()).await,
            1
        );
        assert_eq!(
            thoughts_in(&mut stream, &model, (130, 5), &view, false, comes).await,
            1
        );
        view.sent_to_sleep = asleep;
        assert_eq!(
            thoughts_in(
                &mut stream,
                &model,
                (560, 20),
                &view,
                false,
                Fresh::default()
            )
            .await,
            0
        );
        // It is asked once, that fails, and it is asked again.
        assert_eq!(
            thoughts_in(
                &mut stream,
                &model,
                (612, 30),
                &view,
                false,
                Fresh::default()
            )
            .await,
            2,
            "{asleep}"
        );
        let told = model.asked().pop().unwrap().words;
        assert!(
            told.contains("It is 15:10, and you had wanted to look then whether they are back."),
            "{told}"
        );
        assert_eq!(
            thoughts_in(
                &mut stream,
                &model,
                (650, 20),
                &view,
                false,
                Fresh::default()
            )
            .await,
            0
        );
    }
}

/// Nothing comes: it looks up by itself when it had said so, and not asleep.
#[tokio::test]
async fn it_looks_up_by_itself_when_it_said_so() {
    for (asleep, begins) in [(false, 1), (true, 0)] {
        let (model, mut stream) = waits("their call; again in 5").await;
        let mut view = plain();
        assert_eq!(
            thoughts_in(
                &mut stream,
                &model,
                (290, 10),
                &view,
                false,
                Fresh::default()
            )
            .await,
            0
        );
        view.sent_to_sleep = asleep;
        assert_eq!(
            thoughts_in(
                &mut stream,
                &model,
                (311, 20),
                &view,
                false,
                Fresh::default()
            )
            .await,
            begins
        );
    }
}

/// A thought begins by what it waited for and is let go for words to the lamp: nothing of that was told, so it is told again.
#[tokio::test]
async fn what_a_cut_thought_was_told_is_told_again() {
    let mut turns = vec![
        waiting("the air; again in 30"),
        Turn::says(&["seeing: a", " man"]).every(Duration::from_secs(5)),
    ];
    turns.extend(vec![Turn::says(&[RECORD]); 5]);
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_for_what_it_waits_for();
    thoughts_in(
        &mut stream,
        &model,
        (10, 5),
        &plain(),
        false,
        Fresh::default(),
    )
    .await;
    let stale = desk(json!({"air": {"feel": "stuffy"}}));
    assert_eq!(
        thoughts_in(
            &mut stream,
            &model,
            (20, 2),
            &stale,
            false,
            Fresh::default()
        )
        .await,
        1
    );
    let line = by_name("l-1");
    let said = Fresh {
        called: line.called,
        named: line.named,
        ..heard_words("l-1", "how are you?")
    };
    assert_eq!(
        thoughts_in(&mut stream, &model, (22, 20), &stale, false, said).await,
        1
    );
    let told = model.asked().pop().unwrap().words;
    assert!(
        told.contains("What you were waiting for has come: the air")
            && told.contains("how are you?"),
        "{told}"
    );
    assert_eq!(
        thoughts_in(
            &mut stream,
            &model,
            (50, 20),
            &stale,
            false,
            Fresh::default()
        )
        .await,
        0
    );
}

/// Somebody came by while nothing it waits for happened, and is out of sight again as the next thought begins: it is told both. Who is there still is told as before.
#[tokio::test]
async fn who_came_and_is_out_of_sight_is_told_so() {
    let (model, mut stream) = waits("nothing").await;
    let came = Fresh {
        own: vec!["face_came (t-9)".into(), "face_came (t-1)".into()],
        ..Fresh::default()
    };
    assert_eq!(
        thoughts_in(&mut stream, &model, (20, 5), &plain(), false, came).await,
        0
    );
    let bang = Fresh {
        events: vec!["sudden_sound".into()],
        begins: true,
        ..Fresh::default()
    };
    assert_eq!(
        thoughts_in(&mut stream, &model, (60, 5), &plain(), false, bang).await,
        1
    );
    let told = model.asked().pop().unwrap().words;
    assert!(
        told.contains("face_came (t-9), out of your sight now\n")
            && told.contains("face_came (t-1)\n"),
        "{told}"
    );
}

/// A remark found no room and is kept: it goes out by itself once they have stopped, with no thought between, and is not tried again and again in one long silence.
#[tokio::test]
async fn what_found_no_room_goes_out_by_itself() {
    let (model, mut stream) = air_waits_for_room().await;
    let before = model.steps.lock().unwrap().len();
    let mut tried: Vec<(u64, String)> = Vec::new();
    for at_s in 63..400 {
        // Somebody on the phone, who says nothing from 70 s on.
        let view = stale(at_s < 70, "stuffy");
        let mut fresh = Fresh::default();
        if let Some((at, ask)) = tried.last()
            && at_s == at + 1
        {
            fresh = no_room(ask);
            fresh.did[0].what = "stuffy-air".into();
        }
        let out = picked(&mut stream, at_s * 1_000_000, &view, fresh).await;
        tried.extend(out.iter().map(|fit| (at_s, fit.act_request().unwrap().id)));
    }
    let at: Vec<u64> = tried.iter().map(|(at, _)| *at).collect();
    assert_eq!(
        at,
        [79, 92, 118, 170, 274],
        "once they have rested, and in this silence only as it has lasted twice as long"
    );
    assert_eq!(
        model.steps.lock().unwrap().len(),
        before,
        "no thought for it"
    );
}

async fn air_waits_for_room() -> (std::sync::Arc<Picks>, Stream) {
    let mut air = skill(
        "stuffy-air",
        "Says that the air is stale.",
        &["stuffy"],
        false,
    );
    air.seen = vec![("stuffy".into(), "air.feel".into())];
    let (model, stream) = Picks::stream(&["stuffy-air: they yawn"], &[air]);
    let mut stream = stream.only_for_what_it_waits_for();
    let picks = picked(
        &mut stream,
        60_000_000,
        &stale(false, "stuffy"),
        Fresh::default(),
    )
    .await;
    assert_eq!(picks.len(), 1);
    let mut fresh = no_room(&picks[0].act_request().unwrap().id);
    fresh.did[0].what = "stuffy-air".into();
    assert!(
        picked(&mut stream, 62_000_000, &stale(true, "stuffy"), fresh)
            .await
            .is_empty()
    );
    (model, stream)
}

/// A lamp that hears people and sees no face takes the room for empty. Nobody has gone there, so what they talked over is kept and begins once they
/// pause: let go as "they went", it was thought of anew 19 times in an hour (#13331, 31 December). Did somebody come meanwhile and go, they have gone.
#[tokio::test]
async fn where_nobody_was_seen_nobody_went() {
    let view = |speaking, nobody| View {
        nobody_here: nobody,
        ..stale(speaking, "stuffy")
    };
    for (came, kept) in [(false, true), (true, false)] {
        let air = skill(
            "stuffy-air",
            "Says that the air is stale.",
            &["stuffy"],
            false,
        );
        let (_, mut stream) = Picks::stream(&["stuffy-air: they yawn"], &[air]);
        let quiet = view(false, true);
        let picks = picked(&mut stream, 60_000_000, &quiet, Fresh::default()).await;
        assert_eq!(picks.len(), 1);
        let mut fresh = no_room(&picks[0].act_request().unwrap().id);
        fresh.did[0].what = "stuffy-air".into();
        let none = picked(&mut stream, 62_000_000, &view(true, true), fresh).await;
        assert!(none.is_empty());
        for (at_s, nobody) in [(70, true), (130, !came), (190, true)] {
            let none = picked(
                &mut stream,
                at_s * 1_000_000,
                &view(true, nobody),
                Fresh::default(),
            )
            .await;
            assert!(none.is_empty(), "{at_s}");
        }
        let again = picked(&mut stream, 240_000_000, &quiet, Fresh::default()).await;
        let same = |fit: &crate::stream::Fit| fit.act_request().unwrap().id.ends_with("-again-1");
        assert_eq!(again.iter().any(same), kept, "{again:?}");
        assert!(again.iter().all(same), "thought of anew: {again:?}");
    }
}

/// Nobody was there for a moment, and somebody is again, with no word of anybody who came: no thought. Whoever does come has one.
#[tokio::test]
async fn that_somebody_is_there_again_begins_none() {
    let (model, mut stream) = waits("nothing").await;
    let empty = View {
        nobody_here: true,
        ..desk(json!({"here": {"someone": false}, "people": []}))
    };
    let gone = Fresh {
        events: vec!["left (t-1)".into()],
        begins: true,
        ..Fresh::default()
    };
    let came = Fresh {
        events: vec!["arrived (t-2)".into()],
        begins: true,
        arrived: true,
        ..Fresh::default()
    };
    for (at_s, view, fresh, thoughts) in [
        (20, &empty, gone, 1),
        (40, &plain(), Fresh::default(), 0),
        (60, &empty, Fresh::default(), 0),
        (80, &plain(), came, 1),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 20), view, false, fresh).await;
        assert_eq!(began, thoughts, "{at_s}");
    }
}

/// When the eyes give the same face a new track, even a new visit, that alone says nothing about another person.
#[tokio::test]
async fn another_person_means_somebody_more() {
    let model = Scripted::new(vec![waiting("another person"); 10]);
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    let came = || Fresh {
        own: vec!["face_came (t-2)".into()],
        came: vec![crate::waits::On::Another],
        ..Fresh::default()
    };
    let back = desk(json!({"people": [{"track":"t-2","visit":{"id":"v-2"}}]}));
    let pair = desk(json!({"people": [{"track":"t-1"},{"track":"t-2"}]}));
    let three = desk(json!({"people": [{"track":"t-1"},{"track":"t-2"},{"track":"t-3"}]}));
    let empty = desk(json!({"here":{"someone":false},"people":[]}));
    let mut at = 10;
    for (why, view, fresh, expected) in [
        ("first", plain(), Fresh::default(), 1),
        (
            "out of sight",
            desk(json!({"people":[]})),
            Fresh::default(),
            0,
        ),
        ("one again", back, came(), 0),
        ("two before the event", pair.clone(), Fresh::default(), 0),
        ("both", pair.clone(), came(), 1),
        ("one turns away", plain(), Fresh::default(), 0),
        ("the same two", pair.clone(), came(), 0),
        ("a third", three, came(), 1),
        ("the stay ends", empty, Fresh::default(), 0),
        ("next stay", plain(), came(), 0),
        ("another joins them", pair, came(), 1),
    ] {
        let count = thoughts_in(&mut stream, &model, (at, 5), &view, false, fresh).await;
        assert_eq!(count, expected, "{why}: {:?}", stream.take_news());
        at += 10;
    }
    let asked = model.asked();
    assert!(asked[1].words.contains("face_came (t-2)"));
    assert!(
        asked[1]
            .words
            .contains("What you were waiting for has come: another person")
    );
}

/// Two walked by with somebody at the desk. Whoever sits down beside them an hour later is another person all the same, and a head that turned for a while is none.
#[tokio::test]
async fn those_who_walked_by_hide_nobody_who_comes_later() {
    let model = Scripted::new(vec![waiting("another person"); 6]);
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    let came = || Fresh {
        came: vec![crate::waits::On::Another],
        ..Fresh::default()
    };
    let pair = desk(json!({"people": [{"track":"t-1"},{"track":"t-2"}]}));
    let three = desk(json!({"people": [{"track":"t-1"},{"track":"t-2"},{"track":"t-3"}]}));
    for (at, view, fresh, expected) in [
        (10, plain(), Fresh::default(), 1),
        (20, three, came(), 1),
        (30, plain(), Fresh::default(), 0),
        (330, pair.clone(), came(), 0),
        (340, plain(), Fresh::default(), 0),
        (700, plain(), Fresh::default(), 0),
        (3_600, pair, came(), 1),
    ] {
        let count = thoughts_in(&mut stream, &model, (at, 5), &view, false, fresh).await;
        assert_eq!(count, expected, "{at}: {:?}", stream.take_news());
    }
}

/// Somebody it knows is told of once, however often their face is lost and found, also while another sits beside them who never turned to it. That one's own turn is news still.
#[tokio::test]
async fn one_it_knows_is_no_news_beside_another() {
    let (model, mut stream) = waits("nothing").await;
    let ana = |visit: usize| json!({"track": format!("t-{visit}"), "visit": {"id": format!("v-{visit}")}, "facing": true, "person": "p-ana"});
    let beside = |visit: usize, facing: bool| {
        let other = json!({"track": "t-b", "visit": {"id": "v-b"}, "facing": facing});
        desk(json!({"people": [ana(visit), other]}))
    };
    let mut began = Vec::new();
    for n in 0..12 {
        let view = match n {
            0 => desk(json!({"people": [ana(0)]})),
            n => beside(n, n == 11),
        };
        let at = (20 + 20 * n as u64, 20);
        began.push(thoughts_in(&mut stream, &model, at, &view, false, Fresh::default()).await);
    }
    assert_eq!(began, [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
}

/// One it knows sat there in the morning and another it knows does now, never both in view. A stranger who sits down beside the second and turns to it is news.
#[tokio::test]
async fn two_it_knows_one_behind_the_other_take_no_strangers_place() {
    let (model, mut stream) = waits("nothing").await;
    let known = |visit: &str, person: &str, facing: bool| json!({"track": visit, "visit": {"id": visit}, "facing": facing, "person": person});
    let stranger = json!({"track": "v-3", "visit": {"id": "v-3"}, "facing": true});
    let mut began = Vec::new();
    for (at_s, people) in [
        (20, vec![known("v-1", "p-ana", true)]),
        (60, vec![known("v-2", "p-bo", true)]),
        (100, vec![known("v-2", "p-bo", false)]),
        (800, vec![known("v-2", "p-bo", false)]),
        (820, vec![known("v-2", "p-bo", false), stranger]),
    ] {
        let view = desk(json!({"people": people}));
        let at = (at_s, 5);
        began.push(thoughts_in(&mut stream, &model, at, &view, false, Fresh::default()).await);
    }
    assert_eq!(began, [1, 1, 0, 0, 1]);
}

/// They mostly listen: a minute without a word is no end of a call while the eyes see that it goes on. That there was one a line of theirs says, and never the eyes
/// alone, as what they see stays on the lamp (Radio, 30 December).
#[tokio::test]
async fn a_call_goes_on_while_the_eyes_see_it() {
    let silent = desk(json!({"room": "quiet", "voices_recent": 0}));
    let on = View {
        on_a_call: true,
        ..silent.clone()
    };
    for (a_line, ends) in [(true, 1), (false, 0)] {
        let (model, mut stream) = waits("their call; again in 60").await;
        let line = match a_line {
            true => Fresh {
                said_to: vec![("line-60000000".into(), pai_msgs::SaidTo::Phone)],
                ..judged(60_000_000, "yes, I have it in front of me")
            },
            false => Fresh::default(),
        };
        let listens = thoughts_in(&mut stream, &model, (60, 200), &on, false, line).await;
        assert_eq!(listens, 0, "they listen for three minutes");
        let blinks = thoughts_in(
            &mut stream,
            &model,
            (260, 5),
            &silent,
            false,
            Fresh::default(),
        );
        assert_eq!(blinks.await, 0, "one look that doesn't see it is no end");
        let over = thoughts_in(
            &mut stream,
            &model,
            (265, 30),
            &silent,
            false,
            Fresh::default(),
        );
        assert_eq!(over.await, ends, "{a_line}");
    }
}

/// Somebody comes in while its voice answers a question: the thought that begins is the first that is told of the line too. What it would say of who came is its own, and
/// goes out, as nothing begins another for it. What answers the line stays the talk's.
#[tokio::test]
async fn a_word_about_what_came_while_its_voice_answers_is_its_own() {
    use pai_msgs::{Called, CalledWhy};
    for (listening, said) in [("nothing", 1), ("for me: he asks about lamps", 0)] {
        let record = RECORD.replace("actions:", "waits for: laughter; again in 20\nactions:");
        let says = format!("listening: {listening}\nactions:\n- talk: say hello to who came in\n");
        let model = Scripted::new(vec![Turn::says(&[&record]), Turn::says(&[says.as_str()])]);
        let mut stream = Stream::new(model.clone(), "opening".into())
            .marked("run")
            .only_for_what_it_waits_for();
        stream.poll(1_000_000, &plain(), Fresh::default());
        until_said(&mut stream, 2_000_000, &plain()).await;
        let mut fresh = heard("tell me about the history of lamps");
        let line = fresh.line_ids[0].clone();
        let called = Called {
            open: true,
            why: Some(CalledWhy::Name),
        };
        fresh.called.push((line, called));
        stream.poll(3_000_000, &plain(), fresh);
        let came = Fresh {
            begins: true,
            events: vec!["arrived".into()],
            ..Fresh::default()
        };
        stream.poll(4_000_000, &plain(), came);
        let out = until_said(&mut stream, 5_000_000, &plain()).await;
        let step = out.iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step),
            _ => None,
        });
        let talks = (step.expect("a thought of who came").actions.iter())
            .filter(|action| action.kind == Kind::Talk);
        assert_eq!(talks.count(), said, "{listening}");
    }
}

/// "Just nod", and its voice nods. The thought behind that talk is told whose nod it was; one that nobody had asked for is told as before.
#[tokio::test]
async fn what_its_voice_did_for_them_is_told_as_that() {
    let (model, mut stream) = waits("nothing").await;
    let line = Fresh {
        heard: vec![Heard {
            at_us: 20_000_000,
            line: "line-1".into(),
            text: "Hey Lamp, just nod.".into(),
            read: "Hey Lamp, just nod.".into(),
            to_lamp: Some(true),
        }],
        ..Fresh::default()
    };
    assert_eq!(
        thoughts_in(&mut stream, &model, (20, 2), &plain(), false, line).await,
        0
    );
    let mut done = an_end("d-1-a1", "did");
    done.of_line = vec![
        ("d-1-a1".into(), "line-1".into()),
        ("attention-2".into(), "track-1".into()),
    ];
    done.did
        .extend(an_end("attention-2", "did").did.into_iter().map(|did| Did {
            what: "move.look_at_face".into(),
            ..did
        }));
    done.talk_over = true;
    assert_eq!(
        thoughts_in(&mut stream, &model, (22, 5), &plain(), false, done).await,
        1
    );
    let told = model.asked().pop().unwrap().words;
    assert!(
        told.contains("your act: move.nod (did, by your voice, for what they had said)"),
        "{told}"
    );
    assert!(told.contains("your act: move.look_at_face (did)"), "{told}");
}

/// Somebody laughs, or sits down beside whoever is there: thought about at once, though no thought had waited for it. The same face found again is nobody who joins.
#[tokio::test]
async fn a_laugh_and_whoever_joins_begin_a_thought_by_themselves() {
    let (model, mut stream) = waits("nothing").await;
    let came = || Fresh {
        own: vec!["face_came (t-2)".into()],
        came: vec![crate::waits::On::Another],
        ..Fresh::default()
    };
    let laughs = Fresh {
        events: vec!["laughed (t-1)".into()],
        begins: true,
        ..Fresh::default()
    };
    let people = json!([{"track": "t-1"}, {"track": "t-2"}]);
    let two = desk(json!({"people": people}));
    let doing = |more: serde_json::Value, heard: serde_json::Value| {
        let mut seen = json!({"drank_times": 0, "ate_times": 0});
        seen.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        desk(json!({"people": people, "heard": heard,
            "signals": {"desk": {"state": "at_desk", "since_us": 1, "sitting_since_us": 1, "seen_more": seen}}}))
    };
    let yawn = 95_000_000;
    let yawned = doing(json!({"yawned_us": yawn}), json!({}));
    let drinks = doing(json!({"yawned_us": yawn, "drank_times": 1}), json!({}));
    let plays = json!({"music_playing_s": 1});
    let music = doing(json!({"yawned_us": yawn, "drank_times": 1}), plays.clone());
    let silent = json!({"music_stopped_ms_ago": 5});
    let sips = doing(json!({"yawned_us": yawn, "drank_times": 2}), silent);
    let again = doing(json!({"yawned_us": yawn, "drank_times": 2}), plays);
    for (what, at_s, view, fresh, thoughts) in [
        ("a laugh", 20, &plain(), laughs, 1),
        ("their own face again", 40, &plain(), came(), 0),
        ("somebody joins", 60, &two, came(), 1),
        ("one of them again", 80, &two, came(), 0),
        (
            "a yawn, that no thought had waited for",
            100,
            &yawned,
            Fresh::default(),
            1,
        ),
        ("the same yawn", 120, &yawned, Fresh::default(), 0),
        ("a sip", 140, &drinks, Fresh::default(), 1),
        ("music begins", 160, &music, Fresh::default(), 1),
        ("and plays on", 180, &music, Fresh::default(), 0),
        (
            "another sip, and it is silent",
            200,
            &sips,
            Fresh::default(),
            0,
        ),
        ("and music once more", 220, &again, Fresh::default(), 0),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 20), view, false, fresh).await;
        assert_eq!(began, thoughts, "{what}: {:?}", stream.take_news());
    }
}

/// A new lamp starts while whoever set it up sits before it. As it can hear and speak it thinks once: that was no event, and its first hello never came.
#[tokio::test]
async fn that_it_is_ready_by_now_begins_one() {
    let starting = desk(json!({"self": {"ready": false}}));
    let ready = desk(json!({"self": {"ready": true}}));
    let turns = vec![waiting("laughter; again in 60"); 9];
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    let quiet = Fresh::default;
    let mut thought = Vec::new();
    for (from, view) in [
        (10, &starting),
        (20, &starting),
        (30, &ready),
        (40, &ready),
        (50, &starting),
        (60, &ready),
    ] {
        // They mute it, and it thinks of something else meanwhile.
        let fresh = match from {
            50 => Fresh {
                begins: true,
                ..quiet()
            },
            _ => quiet(),
        };
        thought.push(thoughts_in(&mut stream, &model, (from, 5), view, false, fresh).await);
    }
    // The last: that it hears again has an event of its own, and this is no other news.
    assert_eq!(thought, [1, 0, 1, 0, 1, 0]);
}

/// A bang, and it looks over there: as that look has ended it thinks of what it sees. What that one looks at begins no other, nor does a look at a person or a nod.
#[tokio::test]
async fn a_look_it_asked_for_is_answered_by_its_end() {
    let looks = |what: &str| {
        RECORD.split("actions:").next().unwrap().to_owned()
            + "waits for: laughter; again in 60\nactions:\n- "
            + what
    };
    for (what, begins) in [
        ("look: left", 1),
        ("act: peek", 1),
        ("act: scanning", 1),
        ("look: person", 0),
        ("act: nod", 0),
    ] {
        let text = looks(what);
        let model = Scripted::new(vec![Turn::says(&[text.as_str()]); 5]);
        let mut stream = Stream::new(model.clone(), "opening".into())
            .marked("run")
            .only_for_what_it_waits_for();
        let quiet = Fresh::default;
        assert_eq!(
            thoughts_in(&mut stream, &model, (10, 5), &plain(), false, quiet()).await,
            1
        );
        let ended = an_end("run-1-0", "did, your ask");
        assert_eq!(
            thoughts_in(&mut stream, &model, (20, 5), &plain(), false, ended).await,
            begins,
            "{what}"
        );
        let ended = an_end("run-2-0", "did, your ask");
        assert_eq!(
            thoughts_in(&mut stream, &model, (30, 5), &plain(), false, ended).await,
            0,
            "{what}, once more"
        );
    }
}

/// Its head goes to one side, to the other, and back ahead, a picture each second. Which of the nine pictures are attached to the thought behind it, by their number, and what it is told
/// of them. `during` is what it sees meanwhile, `then` once its head is back.
async fn shown_behind(
    act: &str,
    ended: (u64, &str),
    during: [&View; 2],
    then: &View,
) -> (Vec<usize>, String, Stream, std::sync::Arc<Scripted>) {
    behind_a_look(act, ended, during, then, None).await
}

/// The same, where the thought behind it answers with `second`.
async fn behind_a_look(
    act: &str,
    (at_s, went): (u64, &str),
    during: [&View; 2],
    then: &View,
    second: Option<Turn>,
) -> (Vec<usize>, String, Stream, std::sync::Arc<Scripted>) {
    const S: u64 = 1_000_000;
    let text = RECORD.split("actions:").next().unwrap().to_owned()
        + "waits for: laughter; again in 60\nactions:\n- act: "
        + act;
    let mut turns = vec![Turn::says(&[text.as_str()])];
    turns.extend(second);
    turns.extend(vec![Turn::says(&[RECORD]); 9]);
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    thoughts_in(
        &mut stream,
        &model,
        (6, 5),
        during[0],
        false,
        Fresh::default(),
    )
    .await;
    let yaws = [0.0, 0.3, 0.6, 0.3, 0.0, -0.3, -0.6, -0.3, 0.0];
    let pictures: Vec<_> = (yaws.iter().enumerate())
        .map(|(n, yaw)| Frame {
            pose: pose(*yaw),
            ..a_desk((11 + n as u64) * S, n, false)
        })
        .collect();
    for (n, frame) in pictures.iter().enumerate() {
        let fresh = Fresh {
            frames: vec![frame.clone()],
            ..Fresh::default()
        };
        stream.poll(frame.at_us, during[usize::from(n > 4)], fresh);
    }
    // Its camera goes on: the last of the nine once more, just before the end is told.
    let ahead = Fresh {
        frames: vec![Frame {
            at_us: at_s * S - 1,
            ..pictures[8].clone()
        }],
        ..Fresh::default()
    };
    stream.poll(at_s * S - 1, during[1], ahead);
    assert_eq!(model.asked().len(), 1);
    // Somebody comes in as it ends, so that a thought begins behind any end of it.
    let ended = Fresh {
        begins: true,
        ..an_end("run-1-0", went)
    };
    stream.poll(at_s * S, then, ended);
    tokio::time::sleep(Duration::from_millis(5)).await;
    stream.poll(at_s * S + 1, then, Fresh::default());
    let asked = model.asked();
    assert_eq!(asked.len(), 2);
    let last = json!(asked.last().unwrap().messages).to_string();
    let mut at: Vec<_> = (pictures.iter().enumerate())
        .filter_map(|(n, frame)| Some((last.find(&frame.data_url())?, n)))
        .collect();
    at.sort_unstable();
    let shown = at.into_iter().map(|(_, n)| n).collect();
    (shown, last, stream, model)
}

/// A look round ends where it began: the thought behind it is shown what it saw furthest to each side, and what is ahead of it now. It saw a wall (#13270, 30 December).
#[tokio::test]
async fn a_look_round_is_shown_what_it_saw_to_the_sides() {
    let empty = View {
        people: 0,
        nobody_here: true,
        world: json!({"room": "quiet", "here": {"someone": false}, "people": []}),
        ..awake()
    };
    for (act, view) in [
        ("scanning", &empty),
        ("scanning", &plain()),
        ("peek", &empty),
    ] {
        let (shown, told, ..) = shown_behind(act, (20, "did, your ask"), [view; 2], view).await;
        assert_eq!(shown, [2, 6, 8], "{act}");
        assert!(
            told.contains("as far as your head went to each side"),
            "{told}"
        );
    }
    // Cut on its way, it answers nothing. Nor does a nod, nor one whose end wasn't told for so long that it was given up.
    for (act, went) in [
        ("scanning", (20, "cut, your ask")),
        ("nod", (20, "did, your ask")),
        ("scanning", (40, "did, your ask")),
    ] {
        let (_, told, ..) = shown_behind(act, went, [&empty; 2], &empty).await;
        assert!(!told.contains("your head went to"), "{act}: {told}");
    }
}

/// What its small look says of a place that a thought was just shown to the side isn't told once more with the next. Of any other place it is.
#[tokio::test]
async fn what_it_saw_to_a_side_is_no_place_unseen() {
    let empty = View {
        people: 0,
        nobody_here: true,
        world: json!({"room": "quiet", "here": {"someone": false}, "people": []}),
        ..awake()
    };
    for (yaw, again) in [(0.6, false), (1.5, true)] {
        let (_, _, mut stream, model) =
            shown_behind("scanning", (20, "did, your ask"), [&empty; 2], &empty).await;
        let mut fresh = Fresh {
            begins: true,
            ..Fresh::default()
        };
        fresh.met(13_000_000, pose(yaw), "A shelf with a red box.");
        thoughts_in(&mut stream, &model, (22, 2), &empty, false, fresh).await;
        let told = model.asked().pop().unwrap().words;
        assert_eq!(model.asked().len(), 3);
        assert_eq!(
            told.contains("A shelf with a red box."),
            again,
            "{yaw}: {told}"
        );
    }
}

/// The thought behind a look round is cut, as they speak to the lamp: what its small look saw to the side was told to nobody, so the one behind their words is told it (Reviewer 5 on #13270,
/// 30 December). One that came whole was shown that side, and nothing more is told.
#[tokio::test]
async fn what_only_a_cut_thought_was_shown_to_a_side_is_told() {
    for cut in [true, false] {
        let slow = Turn::says(&["seeing: a", " man"]).every(Duration::from_secs(5));
        let second = cut.then_some(slow);
        let there = plain();
        let ended = (20, "did, your ask");
        let (shown, _, mut stream, model) =
            behind_a_look("scanning", ended, [&there; 2], &there, second).await;
        assert_eq!(shown, [2, 6, 8]);
        // Its answer comes by the machine's own clock: the one that isn't cut is whole before they speak, however busy the machine is.
        let began = Instant::now();
        while !cut && stream.stepping() && began.elapsed() < Duration::from_secs(10) {
            let_pass(4).await;
            stream.poll(20_000_002, &there, Fresh::default());
        }
        assert_eq!(stream.stepping(), cut);
        let mut met = Fresh::default();
        met.met(13_000_000, pose(0.6), "A shelf with a red box.");
        stream.poll(21_000_000, &there, met);
        let line = by_name("l-1");
        let said = Fresh {
            called: line.called,
            named: line.named,
            ..heard_words("l-1", "how are you?")
        };
        thoughts_in(&mut stream, &model, (22, 8), &there, false, said).await;
        let told: Vec<_> = model.asked().into_iter().map(|one| one.words).collect();
        let with: Vec<_> = (told.iter())
            .filter(|words| words.contains("A shelf with a red box."))
            .collect();
        assert_eq!(with.len(), usize::from(cut), "cut: {cut}, {told:#?}");
        assert!(
            with.iter().all(|words| words.contains("how are you?")),
            "{told:#?}"
        );
    }
}

/// Ana sits to the one side and Ben to the other: while its head is turned from the one to the other nobody has gone. Is somebody else there once it is back, or nobody, what it saw of
/// them goes to nobody.
#[tokio::test]
async fn what_a_look_round_saw_goes_with_who_was_in_it() {
    let who = |n: u64, name: &str| {
        desk(
            json!({"people": [{"track": name, "face": {"n": n}, "person": name, "visit": {"id": name}, "facing": false}]}),
        )
    };
    let (ana, ben, eve) = (who(1, "ana"), who(2, "ben"), who(3, "eve"));
    let gone = View {
        people: 0,
        nobody_here: true,
        world: json!({"room": "quiet", "here": {"someone": false}, "people": []}),
        ..awake()
    };
    for (then, sides) in [(&ben, true), (&eve, false), (&gone, false)] {
        let (shown, told, ..) =
            shown_behind("scanning", (20, "did, your ask"), [&ana, &ben], then).await;
        assert_eq!(shown.contains(&2), sides, "{shown:?}: {told}");
        assert_eq!(
            told.contains("your head went to each side"),
            sides,
            "{told}"
        );
    }
}

/// They open its slide: it thinks once it sees the room, and not at the word that it is open, nor while it still gets up.
#[tokio::test]
async fn the_slide_opens_with_the_first_picture() {
    let (model, mut stream) = waits("laughter; again in 60").await;
    let opens = Fresh {
        own: vec!["slide_open".into()],
        slide_opens: true,
        ..Fresh::default()
    };
    stream.poll(30_000_000, &plain(), opens);
    for at_s in 31..36 {
        stream.poll(at_s * 1_000_000, &plain(), Fresh::default());
        tokio::time::sleep(Duration::from_millis(3)).await;
    }
    assert_eq!(model.asked().len(), 1, "nothing to see yet");
    let rises = View {
        now: pai_mind::now::Now::of(&json!({"self": {"posture": {"stand": "rising"}}})),
        ..plain()
    };
    if rises.now.posture.is_some() {
        assert_eq!(
            thoughts_in(
                &mut stream,
                &model,
                (40, 5),
                &rises,
                false,
                Fresh::default()
            )
            .await,
            0
        );
    }
    assert_eq!(
        thoughts_in(
            &mut stream,
            &model,
            (50, 10),
            &plain(),
            false,
            Fresh::default()
        )
        .await,
        1
    );
    assert_eq!(stream.take_news().get("first sight"), Some(&1));
}

/// Its very first record names no time, or none that can be read: in an empty room it looks up after an hour, and not never.
#[tokio::test]
async fn a_first_thought_without_a_time_is_no_end() {
    let (model, mut stream) = waits("laughter").await;
    assert_eq!(
        thoughts_in(
            &mut stream,
            &model,
            (3_500, 60),
            &plain(),
            false,
            Fresh::default()
        )
        .await,
        0
    );
    assert_eq!(
        thoughts_in(
            &mut stream,
            &model,
            (3_600, 60),
            &plain(),
            false,
            Fresh::default()
        )
        .await,
        1
    );
}

/// What it does about something that has just happened stands first in its record; where it only looks up by itself, or for an hour, nothing waits for that.
#[tokio::test]
async fn what_has_just_happened_has_its_actions_first() {
    let (model, mut stream) = waits("at 15:02 whether they are back; again in 5").await;
    let bang = Fresh {
        events: vec!["sudden_sound".into()],
        begins: true,
        ..Fresh::default()
    };
    let mut place = Fresh::default();
    place.meets(60_000_000, pose(0.8));
    let first = "Something has just happened. This once write your actions first, as they stand in the record, then the line \"waits for\"";
    let at = |minute: u16| View {
        clock: Some((15 * 60 + minute, 2)),
        ..plain()
    };
    for (what, at_s, long_s, view, fresh, says) in [
        ("a bang", 20, 10, at(0), bang, true),
        ("a place", 60, 10, at(0), place, false),
        ("the hour", 120, 30, at(2), Fresh::default(), false),
        ("its own time", 400, 60, at(6), Fresh::default(), false),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, long_s), &view, false, fresh).await;
        assert_eq!(began, 1, "{what}");
        let told = model.asked().pop().unwrap().words;
        assert_eq!(told.contains(first), says, "{what}: {told}");
    }
}

/// Its actions, then what it waits for, then the other lines: read as any other record, and its move is there as soon as "waits for" begins.
#[test]
fn a_record_that_acts_first_is_read_whole() {
    let lines = RECORD.split("actions:").next().unwrap();
    let acts = "actions:\n- act: nod\n";
    let text = format!("{acts}waits for: the air; again in 7\n{lines}");
    let record = crate::record::parse(&text).unwrap();
    assert_eq!(record.actions.len(), 1, "{:?}", record.actions);
    assert_eq!(record.answers.thought, "let him work");
    assert_eq!(crate::record::acts_written(&text), Some(acts));
    assert!(record.waits.is_some_and(|said| said.again == Some(7)));
}

fn pose(base_yaw: f64) -> Option<pai_msgs::head_settle::Pose> {
    Some(pai_msgs::head_settle::Pose {
        base_yaw,
        shoulder: 0.0,
        elbow: 0.0,
        head_roll: 0.0,
        head_pitch: 0.0,
    })
}

/// Its small look has nothing to hold its picture against: all of that place is new to it, so it thinks as the look is asked, and is told why. Not where a thought was shown the place just then.
/// What the look then saw is told with the next where no thought was shown it.
#[tokio::test]
async fn a_place_it_has_no_picture_of_begins_a_thought() {
    let (model, mut stream) = waits("laughter; again in 60").await;
    let meets = |at_s: u64, yaw: f64| {
        let mut fresh = Fresh::default();
        fresh.meets(at_s * 1_000_000, pose(yaw));
        fresh
    };
    let met = |at_s: u64, of: Option<pai_msgs::head_settle::Pose>| {
        let mut fresh = Fresh::default();
        fresh.met(at_s * 1_000_000, of, "A shelf, and a man with a red box.");
        fresh
    };
    // The pictures of these have no pose, so no thought was shown a place at one.
    for (what, at_s, fresh, thoughts) in [
        ("a place", 60, meets(60, 0.8), 1),
        ("what was there", 80, met(60, pose(0.8)), 0),
        (
            "the same, as somebody else sits there",
            100,
            meets(100, 0.8),
            1,
        ),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 10), &plain(), false, fresh).await;
        assert_eq!(began, thoughts, "{what}");
    }
    assert_eq!(stream.take_news().get("a place"), Some(&2));
    let told = model.asked().pop().unwrap().words;
    let says = "for the first time since somebody else was here: you can't say what is new in it";
    assert!(!told.contains(says), "the head is elsewhere by now: {told}");
    assert!(
        told.contains("and saw: \"A shelf, and a man with a red box.\""),
        "{told}"
    );
    let mut fresh = Fresh::default();
    fresh.met(105_000_000, None, "A desk with a cup.");
    fresh.meets(105_000_000, None);
    let began = thoughts_in(&mut stream, &model, (110, 10), &plain(), false, fresh).await;
    assert_eq!(began, 0, "a thought was shown that one");
    // The cup may have been put down since that thought: the next is told of it.
    let began = thoughts_in(
        &mut stream,
        &model,
        (140, 10),
        &plain(),
        false,
        meets(140, 1.6),
    )
    .await;
    assert_eq!(began, 1);
    let told = model.asked().pop().unwrap().words;
    assert!(told.contains("and saw: \"A desk with a cup.\""), "{told}");
    let mut fresh = Fresh::default();
    fresh.meets(180_000_000, None);
    let began = thoughts_in(&mut stream, &model, (180, 10), &plain(), false, fresh).await;
    let told = model.asked().pop().unwrap().words;
    assert!(began == 1 && told.contains(says), "{told}");
}

/// Alone it looks to its left: one thought for that, though the place is new to its small look too. Whatever that thought looks at in its turn is told with the next, or it would turn from one
/// new place to the other without an end. As soon as something else has happened a new place is news again.
#[tokio::test]
async fn a_lamp_that_looks_round_by_itself_comes_to_rest() {
    let looks = RECORD.split("actions:").next().unwrap().to_owned()
        + "waits for: laughter; again in 60\nactions:\n- look: left";
    let model = Scripted::new(vec![Turn::says(&[looks.as_str()]); 9]);
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    let quiet = Fresh::default;
    assert_eq!(
        thoughts_in(&mut stream, &model, (10, 5), &plain(), false, quiet()).await,
        1
    );
    let mut yaw = 0.4;
    let mut meets = |at_s: u64| {
        yaw += 0.4;
        let mut fresh = Fresh::default();
        fresh.meets(at_s * 1_000_000, pose(yaw));
        fresh
    };
    // On its way there, then at the end of it.
    assert_eq!(
        thoughts_in(&mut stream, &model, (16, 2), &plain(), false, meets(16)).await,
        0
    );
    let ended = an_end("run-1-0", "did, your ask");
    assert_eq!(
        thoughts_in(&mut stream, &model, (19, 5), &plain(), false, ended).await,
        1
    );
    // The look that one asked for: on its way, at its end, and seconds behind it.
    assert_eq!(
        thoughts_in(&mut stream, &model, (25, 2), &plain(), false, meets(25)).await,
        0
    );
    let ended = an_end("run-2-0", "did, your ask");
    assert_eq!(
        thoughts_in(&mut stream, &model, (28, 2), &plain(), false, ended).await,
        0
    );
    assert_eq!(
        thoughts_in(&mut stream, &model, (36, 2), &plain(), false, meets(35)).await,
        0
    );
    // The head is turned later on, by somebody or to follow them.
    assert_eq!(
        thoughts_in(&mut stream, &model, (60, 5), &plain(), false, meets(60)).await,
        1
    );
    // That one's look never tells its end.
    let began = thoughts_in(&mut stream, &model, (66, 2), &plain(), false, meets(66)).await;
    assert_eq!(began, 0);
    let began = thoughts_in(&mut stream, &model, (90, 2), &plain(), false, meets(90)).await;
    assert_eq!(began, 1);
}

/// Somebody comes to a new place, a thought begins by it, and before that is whole they speak to the lamp and its head turns to them: that thought was told to nobody. What its small look
/// had seen there is told with a later one, once. A thought that came whole has seen it, and nothing more is told. Nor is it where the camera's slide was what ended the thought.
#[tokio::test]
async fn what_only_a_cut_thought_was_shown_of_a_place_is_told() {
    for (cut, slide) in [(true, false), (false, false), (true, true)] {
        let slow = Turn::says(&["seeing: a", " man"]).every(Duration::from_secs(5));
        let mut turns = vec![waiting("nothing; again in 60")];
        turns.push(if cut { slow } else { Turn::says(&[RECORD]) });
        turns.extend(vec![Turn::says(&[RECORD]); 6]);
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into())
            .marked("run")
            .only_for_what_it_waits_for();
        thoughts_in(
            &mut stream,
            &model,
            (10, 5),
            &plain(),
            false,
            Fresh::default(),
        )
        .await;
        let mut meets = Fresh::default();
        meets.meets(30_000_000, None);
        assert_eq!(
            thoughts_in(&mut stream, &model, (30, 2), &plain(), false, meets).await,
            1
        );
        let mut met = Fresh::default();
        met.met(30_000_000, None, "A shelf with a red box.");
        thoughts_in(&mut stream, &model, (32, 1), &plain(), false, met).await;
        if slide {
            assert!(stream.eyes_closed().is_some());
        }
        // From here on the head looks elsewhere.
        let line = by_name("l-1");
        let mut said = Fresh {
            called: line.called,
            named: line.named,
            ..heard_words("l-1", "how are you?")
        };
        for at_s in 33..90_u64 {
            let mut frame = a_desk(at_s * 1_000_000, at_s as usize % 4, false);
            frame.pose = pose(0.8);
            said.frames = vec![frame];
            said.begins |= at_s == 60;
            stream.poll(at_s * 1_000_000, &plain(), std::mem::take(&mut said));
            for later in 1..4 {
                tokio::time::sleep(Duration::from_millis(3)).await;
                stream.poll(at_s * 1_000_000 + later, &plain(), Fresh::default());
            }
        }
        let told: Vec<_> = model.asked().into_iter().map(|one| one.words).collect();
        let times = (told.iter())
            .filter(|words| words.contains("A shelf with a red box."))
            .count();
        assert_eq!(
            times,
            usize::from(cut && !slide),
            "cut: {cut}, by the slide: {slide}, {told:#?}"
        );
        // And that is the very thought behind their words, not the one after it.
        let theirs = told.iter().find(|words| words.contains("how are you?"));
        let theirs = theirs.expect("a thought behind their words");
        assert_eq!(
            theirs.contains("A shelf with a red box."),
            cut && !slide,
            "cut: {cut}, by the slide: {slide}, {told:#?}"
        );
    }
}

/// The slide is shut while a new place waits for its thought: with nothing to see there it waits no longer.
#[tokio::test]
async fn a_shut_slide_takes_a_waiting_place_along() {
    for shuts in [false, true] {
        let (model, mut stream) = waits("laughter; again in 60").await;
        let mut fresh = Fresh::default();
        fresh.meets(60_000_000, pose(1.6));
        let closed = View {
            closed: true,
            ..plain()
        };
        stream.poll(60_000_000, &closed, fresh);
        if shuts {
            stream.eyes_closed();
        }
        let quiet = Fresh::default();
        let began = thoughts_in(&mut stream, &model, (70, 5), &plain(), false, quiet).await;
        assert_eq!(began, usize::from(!shuts), "{:?}", stream.take_news());
    }
}

/// They speak in a talk with it as a new place comes into its sight: the thought about their words goes by what it saw before and is shown no picture, so the place still has its own.
#[tokio::test]
async fn a_thought_without_a_picture_leaves_a_new_place_to_the_next() {
    let mut turns = vec![waiting("nothing; again in 60")];
    turns.extend(vec![waiting("nothing; again in 60"); 5]);
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    let seen = Fresh {
        frames: vec![a_desk(10_000_000, 0, false)],
        ..Fresh::default()
    };
    thoughts_in(&mut stream, &model, (10, 5), &plain(), false, seen).await;
    let talks = View {
        conversation_open: true,
        ..plain()
    };
    let line = by_name("l-1");
    let mut said = Fresh {
        called: line.called,
        named: line.named,
        frames: vec![a_desk(30_000_000, 1, false)],
        ..heard_words("l-1", "how are you?")
    };
    said.meets(30_000_000, None);
    let began = thoughts_in(&mut stream, &model, (30, 6), &talks, false, said).await;
    let asked = model.asked();
    assert!(asked[1].words.contains("how are you?"));
    let shown = format!("{:?}", asked[1].messages).contains("image_url");
    assert!(!shown, "it goes by what it saw");
    let news = stream.take_news();
    assert_eq!(began, 2, "{news:?}");
    assert!(news.contains_key("a place"), "{news:?}");
    // That one has had its turn, picture or none.
    let quiet = Fresh::default();
    assert_eq!(
        thoughts_in(&mut stream, &model, (40, 15), &talks, false, quiet).await,
        0
    );
}

/// It waits for another person. One comes in and looks at the lamp: that begins a thought before the event says that they have come. It is told that this is who it had waited for, and
/// waits no more: the event behind it begins no second one.
#[tokio::test]
async fn who_joins_has_come_before_the_event_says_so() {
    let (model, mut stream) = waits("another person; again in 60").await;
    let two = desk(
        json!({"people": [{"track": "t-1", "visit": {"id": "v-1"}, "facing": false},
        {"track": "t-2", "visit": {"id": "v-2"}, "facing": true}]}),
    );
    let turns = thoughts_in(&mut stream, &model, (20, 1), &two, false, Fresh::default()).await;
    assert_eq!(turns, 1);
    let told = model.asked().pop().unwrap().words;
    assert!(
        told.contains("What you were waiting for has come: another person")
            && !told.contains("You are still waiting for: another person"),
        "{told}"
    );
    let came = Fresh {
        own: vec!["face_came (t-2)".into()],
        came: vec![crate::waits::On::Another],
        ..Fresh::default()
    };
    let behind = thoughts_in(&mut stream, &model, (21, 9), &two, false, came).await;
    assert_eq!(behind, 0);
    let laughs = Fresh {
        events: vec!["laughed (t-1)".into()],
        begins: true,
        ..Fresh::default()
    };
    thoughts_in(&mut stream, &model, (40, 5), &two, false, laughs).await;
    let told = model.asked().pop().unwrap().words;
    assert!(!told.contains("another person"), "{told}");
}

/// It waited for another person, and the program starts anew with two at the desk: nobody has come. The third who joins them has.
#[tokio::test]
async fn whoever_sits_there_at_a_new_start_is_not_who_it_waited_for() {
    const WALL_MS: u64 = 1_800_000_000_000;
    let (_, before) = waits("another person; again in 60").await;
    let kept = before.waits_kept(16_000_000, WALL_MS).unwrap();
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 5]);
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("anew")
        .only_for_what_it_waits_for();
    stream.takes_up_waits(&kept, 20_000_000, WALL_MS + 4_000);
    let sits = |n: u64, facing: bool| json!({"track": format!("t-{n}"), "visit": {"id": format!("v-{n}")}, "facing": facing});
    let two = desk(json!({"people": [sits(1, false), sits(2, false)]}));
    let first = thoughts_in(&mut stream, &model, (20, 5), &two, false, Fresh::default()).await;
    assert_eq!(first, 1);
    let told = model.asked().pop().unwrap().words;
    assert!(
        told.contains("You are still waiting for: another person")
            && !told.contains("has come: another person"),
        "{told}"
    );
    let three = desk(json!({"people": [sits(1, false), sits(2, false), sits(3, true)]}));
    let joined = thoughts_in(
        &mut stream,
        &model,
        (30, 5),
        &three,
        false,
        Fresh::default(),
    )
    .await;
    assert_eq!(joined, 1);
    let told = model.asked().pop().unwrap().words;
    assert!(told.contains("has come: another person"), "{told}");
}

/// The same behind an update, where the eyes begin anew too: the world has nobody at first, and then both at once. Neither has joined the other.
#[tokio::test]
async fn whom_the_eyes_find_again_after_a_new_start_have_not_joined() {
    const WALL_MS: u64 = 1_800_000_000_000;
    let (_, before) = waits("another person; again in 60").await;
    let kept = before.waits_kept(16_000_000, WALL_MS).unwrap();
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 5]);
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("anew")
        .only_for_what_it_waits_for();
    stream.takes_up_waits(&kept, 17_000_000, WALL_MS + 1_000);
    let blind = desk(json!({"people": [], "here": null}));
    thoughts_in(
        &mut stream,
        &model,
        (17, 3),
        &blind,
        false,
        Fresh::default(),
    )
    .await;
    let sits = |n: u64| json!({"track": format!("t-{n}"), "visit": {"id": format!("v-{n}")}, "facing": false});
    let two = desk(json!({"people": [sits(1), sits(2)]}));
    thoughts_in(&mut stream, &model, (20, 5), &two, false, Fresh::default()).await;
    let laughs = Fresh {
        events: vec!["laughed (t-1)".into()],
        begins: true,
        ..Fresh::default()
    };
    let behind = thoughts_in(&mut stream, &model, (40, 5), &two, false, laughs).await;
    assert_eq!(behind, 1);
    let told = model.asked();
    assert!(
        (told.iter()).all(|one| !one.words.contains("has come: another person")),
        "{told:#?}"
    );
}

/// A night in an empty office: every ten minutes a look finds a mouse that has moved, and nobody was there. None begins a thought. The first of the morning is told the newest of them and
/// how many more there were, and what was said in the evening stands there still.
#[tokio::test]
async fn a_night_of_finds_that_nobody_can_have_made_leaves_room_for_the_evening() {
    let (model, mut stream) = waits("another person; again in 600").await;
    let evening = heard_words("l-1", "my exam is at nine tomorrow");
    thoughts_in(&mut stream, &model, (16, 2), &plain(), false, evening).await;
    let empty = View {
        nobody_here: true,
        ..desk(json!({"here": {"someone": false}, "people": []}))
    };
    let before = model.asked().len();
    for n in 0..150_u64 {
        let mut fresh = Fresh::default();
        fresh.saw(&crate::describe::New {
            what: format!("moved, the grey mouse, now at the far edge of the desk, beside the lamp's own foot ({n})"),
            thing: true,
            who: false,
            anybody: false,
            others: false,
            twice: false,
            at_us: (100 + 200 * n) * 1_000_000,
            within_us: 200_000_000,
        });
        thoughts_in(
            &mut stream,
            &model,
            (100 + 200 * n, 1),
            &empty,
            false,
            fresh,
        )
        .await;
    }
    assert_eq!(model.asked().len(), before);
    let comes = Fresh {
        events: vec!["arrived (t-1)".into()],
        begins: true,
        ..Fresh::default()
    };
    thoughts_in(&mut stream, &model, (31_000, 5), &plain(), false, comes).await;
    let told = json!(model.asked().pop().unwrap().messages).to_string();
    let finds = told.matches("grey mouse").count();
    assert_eq!(finds, crate::stream::MOST_PER_MOMENT, "{told}");
    assert!(
        told.contains("(149)") && told.contains("(138 more since the last moment, not kept)"),
        "{told}"
    );
    assert!(told.contains("my exam is at nine"), "{told}");
}

/// What a look said of a danger goes along with what the thought that was told of it says, and with no other: also where the one before it broke off, and as the program has it, not as the
/// model writes it. Is it longer than a talk may bring along, it is cut, and the talk goes out.
#[tokio::test]
async fn a_warning_brings_along_what_the_look_said() {
    let says = |what: &str| {
        let args = r#"{"hurts": "made up"}"#;
        format!("listening: nobody spoke\nthought: x\nactions:\n- talk: {what} {args}\n")
    };
    let long = "Ổ ấm đổ ở kệ. ".repeat(30);
    for (next, breaks_off) in [
        ("the plaster comes down", false),
        ("the plaster comes down", true),
        (long.as_str(), false),
    ] {
        let mut turns = vec![waiting("nothing; again in 60")];
        turns.extend(breaks_off.then(|| Turn::says(&["x"]).ending(End::Failed)));
        turns.push(Turn::says(&[&says("Get out from under it!")]));
        turns.extend(vec![Turn::says(&[&says("Hello again.")]); 9]);
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into())
            .marked("run")
            .only_for_what_it_waits_for();
        let hurt = crate::describe::Hurt {
            at_us: 20_000_000,
            next: next.into(),
            who: format!("who sits under it, {next}"),
            anew: true,
        };
        let mut said = Vec::new();
        for at_s in 10..60_u64 {
            let at_us = at_s * 1_000_000;
            let mut fresh = Fresh::default();
            if at_s == 20 {
                fresh.hurts(&hurt);
            }
            if at_s == 40 {
                (fresh.events, fresh.begins) = (vec!["arrived (t-1)".into()], true);
            }
            fresh.frames = vec![a_desk(at_us, at_s as usize % 4, false)];
            let mut out = stream.poll(at_us, &plain(), fresh);
            for later in 1..4 {
                tokio::time::sleep(Duration::from_millis(3)).await;
                out.extend(stream.poll(at_us + later, &plain(), Fresh::default()));
            }
            for out in out {
                let Out::Step(step, _) = out else { continue };
                step.check().unwrap();
                said.extend(
                    crate::stream::act_requests(&step, at_us)
                        .into_iter()
                        .filter(|act| act.action.kind == Kind::Talk),
                );
            }
        }
        let brings = |what: &str| {
            let ask = said.iter().find(|ask| ask.action.what.starts_with(what));
            let action = &ask.expect(what).action;
            action.check().unwrap();
            assert!(action.args.contains_key(pai_msgs::MindTalk::CHOSEN_US));
            let hurts = action.args.get(pai_msgs::MindTalk::HURTS);
            hurts.map(|hurts| hurts.as_str().unwrap().to_owned())
        };
        let hurts = brings("Get out").unwrap();
        match next == long {
            true => assert!(
                hurt.told().starts_with(&hurts) && hurts.len() > 900,
                "{hurts}"
            ),
            false => assert_eq!(hurts, hurt.told()),
        }
        assert_eq!(brings("Hello again."), None);
    }
}

/// What a thought saw goes along with each thing it would say, in its own words and not as the model writes it there; is there no room for all of it, it is cut, and a danger goes before it. Shown no
/// picture, it brings nothing: what it writes of one then it hasn't seen.
#[tokio::test]
async fn a_wish_brings_along_what_the_thought_saw() {
    let long = "a man lies on the kitchen floor, ổ ".repeat(40);
    for (saw, picture, danger) in [
        ("a man lies on the kitchen floor", true, false),
        ("a man lies on the kitchen floor", true, true),
        (long.as_str(), true, true),
        ("a man lies on the kitchen floor", false, false),
    ] {
        let says = format!(
            "listening: nobody spoke\nseeing: {saw}\nthought: x\nactions:\n- talk: ask if he is okay {{\"seeing\": \"made up\"}}\n- look: left\n"
        );
        let model = Scripted::new(vec![Turn::says(&[&says]); 9]);
        let mut stream = Stream::new(model, "opening".into()).marked("run");
        let mut fresh = Fresh::default();
        let hurt = crate::describe::Hurt {
            at_us: 900_000,
            next: "he can't get up ".repeat(if saw == long { 40 } else { 1 }),
            who: "the man ".repeat(if saw == long { 80 } else { 1 }),
            anew: true,
        };
        if danger {
            fresh.hurts(&hurt);
        }
        if picture {
            fresh.frames = vec![a_desk(1_000_000, 0, false)];
        }
        let mut out = stream.poll(1_000_000, &awake(), fresh);
        out.extend(until_said(&mut stream, 2_000_000, &awake()).await);
        let step = out.iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step),
            _ => None,
        });
        let step = step.unwrap();
        step.check().unwrap();
        for act in crate::stream::act_requests(step, 2_000_000) {
            act.check().unwrap();
            let has = |name| {
                act.action
                    .args
                    .get(name)
                    .and_then(serde_json::Value::as_str)
            };
            let brought = has(pai_msgs::MindTalk::SEEING);
            if act.action.kind != Kind::Talk || !picture {
                assert_eq!(brought, None, "{:?}", act.action);
                continue;
            }
            let brought = brought.unwrap();
            let whole = step.answers.seeing.trim();
            assert!(whole.len() > 25 && whole.starts_with(brought));
            // Beside a long danger there is room for some of it.
            assert_eq!(brought == whole, saw != long, "{brought}");
            assert!(act.action.args.contains_key(pai_msgs::MindTalk::CHOSEN_US));
            let told = danger.then(|| hurt.told());
            assert_eq!(has(pai_msgs::MindTalk::HURTS), told.as_deref());
        }
    }
}

/// One goes and another comes into their place before the world has the place empty: nobody "arrives", and there are no more than before. By the eyes' word that it's plainly another face that begins a thought,
/// once, also where that word comes some looks later. Two who sit there both and are seen by turns are none, though each is plainly not the other. The same face lost and found begins none, nor one of whom the eyes can't say; and whoever turns to it then hasn't turned to it before.
#[tokio::test]
async fn whoever_comes_in_the_place_of_another_begins_a_thought() {
    let there = |faces: &[u64], unlike: &[(u64, u64)]| {
        let mut view = plain();
        let people: Vec<_> = (faces.iter())
            .map(|n| json!({"track": format!("t-{n}"), "visit": {"id": format!("v-{n}")}, "face": {"n": n}, "facing": false}))
            .collect();
        let entries: Vec<_> = (unlike.iter())
            .map(|(n, other)| json!({"face": {"n": n}, "unlike": [other]}))
            .collect();
        view.world["people"] = json!(people);
        view.world["here"] = json!({"someone": true});
        view.world["happened"] = json!({"entries": entries});
        view
    };
    let (model, mut stream) = waits("nothing; again in 60").await;
    let empty = View {
        nobody_here: true,
        ..there(&[], &[])
    };
    for (n, (what, view, begins)) in [
        (
            "the first, whose coming is told by itself",
            there(&[1], &[]),
            0,
        ),
        ("lost for a moment", there(&[], &[]), 0),
        ("and found, by another number", there(&[2], &[]), 0),
        ("they go", there(&[], &[]), 0),
        ("somebody comes, not known yet who", there(&[3], &[]), 0),
        ("it's plainly another", there(&[3], &[(3, 2)]), 1),
        ("it is once", there(&[3], &[(3, 2)]), 0),
        (
            "one more in their place, at once",
            there(&[4], &[(3, 2), (4, 3), (4, 2)]),
            1,
        ),
        (
            "somebody beside them is lost and found",
            there(&[4, 5], &[(4, 3)]),
            1,
        ),
        ("by another number", there(&[4, 6], &[(4, 3)]), 0),
        ("all have left", empty, 0),
        (
            "whoever comes then arrives",
            there(&[7], &[(7, 4), (7, 6)]),
            0,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        // Joining is told by an event of the world's.
        let fresh = Fresh {
            came: Vec::from_iter(
                (what == "somebody beside them is lost and found")
                    .then_some(crate::waits::On::Another),
            ),
            ..Fresh::default()
        };
        let at = (100 + 20 * n as u64, 5);
        let began = thoughts_in(&mut stream, &model, at, &view, false, fresh).await;
        assert_eq!(began, begins, "{what}");
    }
    // Two who sit there both, and the lamp turns from one to the other (Mirror PM on #13270, 31 December); then a third.
    let back = || {
        let mut view = there(&[3], &[(2, 1), (3, 2)]);
        view.world["people"][0]["face"]["was"] = json!([1]);
        view
    };
    let (model, mut stream) = waits("nothing; again in 60").await;
    for (n, (what, view, begins)) in [
        ("the first", there(&[1], &[]), 0),
        ("the other", there(&[2], &[(2, 1)]), 1),
        ("the first again", there(&[1], &[(2, 1)]), 0),
        ("the other again", there(&[2], &[(2, 1)]), 0),
        (
            "the first by a new number, only told from the other yet",
            there(&[3], &[(2, 1), (3, 2)]),
            0,
        ),
        ("and known again", back(), 0),
        ("the other", there(&[2], &[(2, 1), (3, 2)]), 0),
        (
            "a third, told from one of them",
            there(&[4], &[(2, 1), (4, 2)]),
            0,
        ),
        ("and from both", there(&[4], &[(2, 1), (4, 2), (4, 1)]), 1),
        ("the other", there(&[2], &[(2, 1), (4, 2), (4, 1)]), 0),
    ]
    .into_iter()
    .enumerate()
    {
        let at = (100 + 20 * n as u64, 5);
        let began = thoughts_in(&mut stream, &model, at, &view, false, Fresh::default()).await;
        assert_eq!(began, begins, "by turns: {what}");
    }
}

/// The model is slow, and while the thought of a danger is being written somebody says something to the lamp. The warning comes all the same, and their words are the next thought's. One that a sound had begun is let go
/// for them as ever.
#[tokio::test]
async fn a_danger_is_let_go_for_no_line() {
    for danger in [true, false] {
        let warns = "listening: nobody spoke\nthought: x\nactions:\n- talk: Get away from there!\n";
        let slow = Turn::says(&[warns]).every(Duration::from_millis(200));
        let model = Scripted::new(vec![slow, Turn::says(&[RECORD]), Turn::says(&[RECORD])]);
        let mut stream = Stream::new(model.clone(), "opening".into()).marked("run");
        let mut fresh = Fresh::default();
        if danger {
            fresh.hurts(&crate::describe::Hurt {
                at_us: 900_000,
                next: "he lies there".into(),
                who: "the man on the ground".into(),
                anew: true,
            });
        } else {
            (fresh.events, fresh.begins) = (vec!["sudden_sound".into()], true);
        }
        let mut out = stream.poll(1_000_000, &awake(), fresh);
        tokio::time::sleep(Duration::from_millis(30)).await;
        let line = Fresh {
            called: by_name("l-1").called,
            ..heard_words("l-1", "how late is it")
        };
        out.extend(stream.poll(1_100_000, &awake(), line));
        assert_eq!(out.iter().any(|out| matches!(out, Out::Cut(_))), !danger);
        for later in 0..60 {
            tokio::time::sleep(Duration::from_millis(10)).await;
            out.extend(stream.poll(1_200_000 + later, &awake(), Fresh::default()));
        }
        let warned = out.iter().any(|out| {
            matches!(out, Out::Step(step, _) if step.actions.iter().any(|action| action.what.contains("Get away")))
        });
        assert_eq!(warned, danger);
        let asked = model.asked();
        assert!(!asked[0].words.contains("how late is it"));
        assert!(
            asked[1].words.contains("how late is it"),
            "{}",
            asked[1].words
        );
    }
}

/// She has asked something just as the look sees it. The warning is no answer to that and is no line's: it goes out, whether the thought takes her words as for the lamp or not, and where a television
/// has spoken; and it waits for nobody to turn to the lamp. Without a danger her words stay the talk's.
#[tokio::test]
async fn a_warning_is_no_answer_to_what_somebody_has_just_said() {
    let says = |listening: &str| {
        let talk = r#"- talk: Get out from under it! {"when": "they turn to you"}"#;
        format!("listening: {listening}\nthought: x\nactions:\n{talk}\n")
    };
    for (listening, danger) in [
        ("for me: what time is it", true),
        ("not for me, a television", true),
        ("for me: what time is it", false),
    ] {
        let says = says(listening);
        let model = Scripted::new(vec![Turn::says(&[&says]); 9]);
        let mut stream = Stream::new(model, "opening".into()).marked("run");
        let mut fresh = worded(1_000_000, "What time is it?");
        if danger {
            fresh.hurts(&crate::describe::Hurt {
                at_us: 900_000,
                next: "the plaster comes down".into(),
                who: String::new(),
                anew: true,
            });
        }
        stream.poll(1_000_000, &awake(), fresh);
        let out = until_said(&mut stream, 2_000_000, &awake()).await;
        let step = out.iter().find_map(|out| match out {
            Out::Step(step, _) => Some(step),
            _ => None,
        });
        let acts = crate::stream::act_requests(step.expect("a step"), 2_000_000);
        let talk = acts.iter().find(|act| act.action.kind == Kind::Talk);
        assert_eq!(talk.is_some(), danger, "{listening}");
        let Some(talk) = talk else { continue };
        assert_eq!((&talk.asked_by, &talk.action.answers), (&None, &None));
        let brings = |arg: &str| talk.action.args.contains_key(arg);
        assert!(brings(pai_msgs::MindTalk::HURTS), "{listening}");
        assert!(!brings(pai_msgs::MindTalk::HEARD) && !brings(crate::record::Action::WHEN));
    }
}

/// A warning that wasn't said stays open, whatever it was that kept it back, and whoever has gone or stopped something else meanwhile. It's over as a look no longer finds the danger, or as they mute the
/// lamp. A remark that a door has dropped is over.
#[tokio::test]
async fn a_warning_that_was_not_said_stays_open() {
    let hurt = crate::describe::Hurt {
        at_us: 900_000,
        next: "the plaster comes down".into(),
        who: String::new(),
        anew: true,
    };
    let unsaid = || {
        let mut fresh = no_room("1-0");
        fresh.unsaid = std::mem::take(&mut fresh.no_room);
        fresh
    };
    let hushed = |why| {
        let mut fresh = Fresh::default();
        fresh.is_hushed(5_000_000, why);
        fresh
    };
    let safe = Fresh {
        safe: vec![hurt.told()],
        ..Fresh::default()
    };
    let gone = View {
        nobody_here: true,
        ..among(false)
    };
    for (what, warns, then, view, open) in [
        ("a door", true, Fresh::default(), among(false), true),
        (
            "its eyes are shut",
            true,
            Fresh::default(),
            among(false),
            false,
        ),
        (
            "it is over as its voice has it",
            true,
            Fresh::default(),
            among(false),
            false,
        ),
        ("no danger", false, Fresh::default(), among(false), false),
        (
            "they stop it",
            true,
            hushed("they stopped you"),
            among(false),
            true,
        ),
        (
            "they mute it",
            true,
            hushed(crate::stream::MUTED),
            among(false),
            false,
        ),
        ("it is over", true, safe, among(false), false),
        ("they have gone", true, Fresh::default(), gone, true),
        (
            "it said something",
            true,
            it_said(5_000_000, "What a grey day.", None),
            among(false),
            true,
        ),
    ] {
        let mut turns = vec![Turn::says(&[WONDERS])];
        turns.extend((0..12).map(|_| Turn::says(&[RECORD])));
        let mut stream = Stream::new(Scripted::new(turns), "opening".into());
        let mut fresh = Fresh::default();
        if warns {
            fresh.hurts(&hurt);
        }
        stream.poll(1_000_000, &among(true), fresh);
        until_said(&mut stream, 2_000_000, &among(true)).await;
        if what == "it is over as its voice has it" {
            let safe = Fresh {
                safe: vec![hurt.told()],
                ..Fresh::default()
            };
            stream.poll(2_500_000, &among(true), safe);
        }
        stream.poll(3_000_000, &among(true), unsaid());
        if what == "its eyes are shut" {
            stream.eyes_closed();
        }
        stream.poll(6_000_000, &view, then);
        let mut asked = Vec::new();
        for at_s in [8, 20, 30, 50] {
            asked.extend(goes_on(&mut stream, at_s, &view).await);
        }
        let again: Vec<_> = (asked.iter())
            .filter(|ask| ask.id.starts_with("1-0-again"))
            .collect();
        assert_eq!(again.len(), usize::from(open), "{what}: {asked:?}");
        assert!(
            again
                .iter()
                .all(|ask| ask.action.args.contains_key(pai_msgs::MindTalk::HURTS))
        );
    }
}

/// The warning came while the lamp was answering them, and nobody could tell in time whether it is one: it gave way, and has its turn as the answer is over. One
/// that another door kept back waits until nobody has spoken for a while.
#[tokio::test]
async fn a_warning_that_gave_way_to_an_answer_comes_right_behind_it() {
    let mut asked_at = Vec::new();
    for gave_way in [true, false] {
        let hurt = crate::describe::Hurt {
            at_us: 900_000,
            next: "the plaster comes down".into(),
            who: String::new(),
            anew: true,
        };
        let mut turns = vec![Turn::says(&[WONDERS])];
        turns.extend((0..12).map(|_| Turn::says(&[RECORD])));
        let mut stream =
            Stream::new(Scripted::new(turns), "opening".into()).only_for_what_it_waits_for();
        let mut fresh = Fresh::default();
        fresh.hurts(&hurt);
        stream.poll(1_000_000, &among(true), fresh);
        until_said(&mut stream, 2_000_000, &among(true)).await;
        // As the program tells it: unsaid, and by its reason that it gave way.
        let mut fresh = no_room("1-0");
        fresh.unsaid = std::mem::take(&mut fresh.no_room);
        if gave_way {
            fresh.gave_way.clone_from(&fresh.unsaid);
        }
        stream.poll(3_000_000, &among(true), fresh);
        let mut again = None;
        for at_s in 4..40 {
            let asked = goes_on(&mut stream, at_s, &among(false)).await;
            if again.is_none() && asked.iter().any(|ask| ask.id.starts_with("1-0-again")) {
                again = Some(at_s);
            }
        }
        asked_at.push(again.expect("it stays open"));
    }
    assert!(asked_at[0] <= 5, "{asked_at:?}");
    assert!(asked_at[1] >= 13, "{asked_at:?}");
}

/// What `pai-mind` finds to be a small worry it answers so each time, once they have spoken since it was chosen. Asked for again at once each time, it would have been worded
/// each second until a look finds the danger gone.
#[tokio::test]
async fn a_warning_that_gives_way_each_time_is_asked_for_less_and_less_often() {
    let hurt = crate::describe::Hurt {
        at_us: 900_000,
        next: "the plaster comes down".into(),
        who: String::new(),
        anew: true,
    };
    let refused = |ask: &str| {
        let mut fresh = no_room(ask);
        fresh.unsaid = std::mem::take(&mut fresh.no_room);
        fresh.gave_way.clone_from(&fresh.unsaid);
        fresh
    };
    let mut turns = vec![Turn::says(&[WONDERS])];
    turns.extend((0..12).map(|_| Turn::says(&[RECORD])));
    let mut stream =
        Stream::new(Scripted::new(turns), "opening".into()).only_for_what_it_waits_for();
    let mut fresh = Fresh::default();
    fresh.hurts(&hurt);
    stream.poll(1_000_000, &among(true), fresh);
    until_said(&mut stream, 2_000_000, &among(true)).await;
    stream.poll(3_000_000, &among(true), refused("1-0"));
    let mut asked_at = Vec::new();
    for at_s in 4..60 {
        for ask in goes_on(&mut stream, at_s, &among(false)).await {
            if ask.id.starts_with("1-0-again") {
                asked_at.push(at_s);
                stream.poll(at_s * 1_000_000 + 500_000, &among(false), refused(&ask.id));
            }
        }
    }
    assert!(asked_at[0] <= 5, "{asked_at:?}");
    assert!((2..=5).contains(&asked_at.len()), "{asked_at:?}");
    assert!(asked_at[1] >= asked_at[0] + 5, "{asked_at:?}");
}

/// There is one place for what found no room. A remark that comes behind a warning doesn't take it, and a warning takes a newer remark's.
#[tokio::test]
async fn a_warning_that_waits_for_room_gives_way_to_no_remark() {
    let ask = |id: &str, at_us: u64, warns: bool| {
        let hurts = (pai_msgs::MindTalk::HURTS.to_owned(), json!("a fall"));
        pai_msgs::ActRequest {
            id: id.into(),
            at_us,
            action: crate::record::Action {
                kind: Kind::Talk,
                what: format!("say {id}"),
                answers: None,
                args: warns.then_some(hurts).into_iter().collect(),
            },
            ..skill_act()
        }
    };
    for ((first, first_s), (second, second_s), kept) in [
        ((("1-0", true), 63), (("2-0", false), 64), "1-0"),
        ((("1-0", false), 63), (("2-0", true), 64), "2-0"),
        ((("1-0", false), 63), (("2-0", false), 64), "2-0"),
        ((("1-0", true), 63), (("2-0", true), 64), "2-0"),
        // Of one thought, in whichever order they come back.
        ((("1-0", true), 63), (("1-1", true), 63), "1-0"),
        ((("1-1", true), 63), (("1-0", true), 63), "1-0"),
    ] {
        let model = Scripted::new(vec![Turn::says(&[RECORD]); 9]);
        let mut stream = Stream::new(model, "opening".into());
        stream.keeps_for_room(ask(first.0, first_s * 1_000_000, first.1));
        stream.keeps_for_room(ask(second.0, second_s * 1_000_000, second.1));
        let talking = stale(true, "stuffy");
        let _ = picked(&mut stream, 70_000_000, &talking, Fresh::default()).await;
        let mut asked = Vec::new();
        for _ in 0..20 {
            for out in stream.poll(90_000_000, &stale(false, "stuffy"), Fresh::default()) {
                if let Out::Say(say) = out {
                    asked.push(say.id.clone());
                }
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(asked.len() == 1 && asked[0].starts_with(kept), "{asked:?}");
    }
}

/// A pan burns and a child climbs on the sill, both within one story of the lamp's: the newer is asked for first and the other behind it, not beside it. Whichever a look no longer finds isn't said, and of one
/// danger, cut short in one of the two, only one is kept. Muted, none is.
#[tokio::test]
async fn a_warning_of_another_danger_waits_its_turn() {
    let ask = |id: &str, at_s: u64, hurts: &str| pai_msgs::ActRequest {
        id: id.into(),
        at_us: at_s * 1_000_000,
        action: crate::record::Action {
            kind: Kind::Talk,
            what: format!("say {id}"),
            answers: None,
            args: (!hurts.is_empty())
                .then(|| (pai_msgs::MindTalk::HURTS.to_owned(), json!(hurts)))
                .into_iter()
                .collect(),
        },
        ..skill_act()
    };
    let (pan, sill) = ("a pan burns.", "a child falls.");
    let safe = |of: &str| Fresh {
        safe: vec![of.to_owned()],
        ..Fresh::default()
    };
    let muted = || {
        let mut fresh = Fresh::default();
        fresh.is_hushed(75_000_000, crate::stream::MUTED);
        fresh
    };
    for (what, kept, then, said) in [
        (
            "two dangers",
            vec![("1-0", 63, pan), ("2-0", 64, sill)],
            Fresh::default(),
            vec!["2-0", "1-0"],
        ),
        (
            "the older comes back last",
            vec![("2-0", 64, sill), ("1-0", 63, pan)],
            Fresh::default(),
            vec!["2-0", "1-0"],
        ),
        (
            "a remark behind both",
            vec![("1-0", 63, pan), ("2-0", 64, sill), ("3-0", 65, "")],
            Fresh::default(),
            vec!["2-0", "1-0"],
        ),
        (
            "one danger twice",
            vec![("1-0", 63, pan), ("2-0", 64, "a pan bu")],
            Fresh::default(),
            vec!["2-0"],
        ),
        (
            "and once more",
            vec![("1-0", 63, pan), ("2-0", 64, sill), ("3-0", 65, pan)],
            Fresh::default(),
            vec!["3-0", "2-0"],
        ),
        (
            "the older is over",
            vec![("1-0", 63, pan), ("2-0", 64, sill)],
            safe(pan),
            vec!["2-0"],
        ),
        (
            "the newer is over",
            vec![("1-0", 63, pan), ("2-0", 64, sill)],
            safe(sill),
            vec!["1-0"],
        ),
        (
            "the newer comes back each time",
            vec![("1-0", 63, pan), ("2-0", 64, sill)],
            Fresh::default(),
            vec!["2-0", "1-0"],
        ),
        (
            "its voice is gone, and no end ever comes",
            vec![("1-0", 63, pan), ("2-0", 64, sill)],
            Fresh::default(),
            vec!["2-0", "1-0"],
        ),
        (
            "muted",
            vec![("1-0", 63, pan), ("2-0", 64, sill)],
            muted(),
            vec![],
        ),
    ] {
        let model = Scripted::new(vec![Turn::says(&[RECORD]); 20]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        for (id, at_s, hurts) in kept {
            stream.keeps_for_room(ask(id, at_s, hurts));
        }
        let _ = picked(
            &mut stream,
            70_000_000,
            &stale(true, "stuffy"),
            Fresh::default(),
        )
        .await;
        // The next thought is told of each that waits, in their order, or it would wish the second once more.
        if what == "two dangers" {
            let told = json!(model.asked().pop().unwrap().messages).to_string();
            let at = |id: &str| told.find(&format!("say {id}")).expect(id);
            assert!(at("2-0") < at("1-0"), "{told}");
        }
        let (mut asked, mut then) = (Vec::<String>::new(), Some(then));
        for at_s in 0..40_u64 {
            let mut fresh = then.take().unwrap_or_default();
            let now = |at_s: u64| (90 + at_s) * 1_000_000;
            // Its voice has each for some seconds, and until then nothing else is asked for.
            let ends = at_s % 8 == 7;
            if let Some(id) = asked
                .last()
                .filter(|_| ends && what != "its voice is gone, and no end ever comes")
            {
                let comes_back = what == "the newer comes back each time" && id.starts_with("2-0");
                fresh.unsaid.extend(comes_back.then(|| id.clone()));
                fresh.did.push(Did {
                    at_us: now(at_s),
                    ask: id.clone(),
                    what: "talk".into(),
                    went: if comes_back { "dropped, held" } else { "did" }.into(),
                });
            }
            let view = View {
                voice: Some((
                    now(at_s),
                    asked
                        .last()
                        .filter(|_| !ends)
                        .cloned()
                        .into_iter()
                        .collect(),
                )),
                ..stale(false, "stuffy")
            };
            let before = asked.len();
            for out in stream.poll(now(at_s), &view, fresh) {
                if let Out::Say(say) = out {
                    asked.push(say.id.clone());
                }
            }
            assert!(asked.len() - before <= 1, "{what}: {asked:?}");
            tokio::time::sleep(Duration::from_millis(3)).await;
        }
        let of: Vec<_> = (asked.iter())
            .filter_map(|id| Some(id.split_once("-again")?.0))
            .collect();
        assert_eq!(of, said, "{what}: {asked:?}");
    }
}

/// A look sees that somebody is about to be hurt: a thought begins by that before anything else, writes its actions first and is told it word for word. Seen once more at the same place it begins none.
#[tokio::test]
async fn that_somebody_is_about_to_be_hurt_begins_a_thought_before_all_else() {
    let (model, mut stream) = waits("nothing; again in 60").await;
    let hurt = |at_us: u64, anew: bool| crate::describe::Hurt {
        at_us,
        next: "the plaster comes down".into(),
        who: "who sits under it".into(),
        anew,
    };
    let empty = View {
        nobody_here: true,
        ..plain()
    };
    let mut fresh = Fresh::default();
    fresh.hurts(&hurt(20_000_000, true));
    let began = thoughts_in(&mut stream, &model, (20, 5), &empty, false, fresh).await;
    assert_eq!(began, 1);
    assert_eq!(stream.take_news().get("danger"), Some(&1));
    let told = model.asked().pop().unwrap().words;
    assert!(
        told.contains(
            "What may well happen there next: the plaster comes down. Somebody would be hurt by it badly: who sits under it."
        ) && told.contains("Something has just happened. This once write your actions first"),
        "{told}"
    );
    let mut again = Fresh::default();
    again.hurts(&hurt(40_000_000, false));
    let began = thoughts_in(&mut stream, &model, (40, 5), &empty, false, again).await;
    assert_eq!(began, 0);
}

/// Glass lies on the floor, and a shelf comes down before a thought has been told of the glass. What that thought says brings both along, the newer first, as it may be about either. Does a look no longer find
/// one of them, the warning goes on with the other; with none of them left it is over. Are they too long for a talk, the older goes as a whole.
#[tokio::test]
async fn a_warning_brings_along_each_danger_its_thought_was_told_of() {
    let hurt = |at_us: u64, next: &str| crate::describe::Hurt {
        at_us,
        next: next.into(),
        who: "whoever stands there".into(),
        anew: true,
    };
    let (glass, shelf) = (hurt(800_000, "a bare foot"), hurt(900_000, "it falls"));
    // As long as a look may say it, in both of its halves: it fits a talk by itself, and not beside another.
    let words = "Ổ ấm đổ ở kệ. ".repeat(30);
    let long = crate::describe::Hurt {
        who: words.clone(),
        ..hurt(700_000, &words)
    };
    let both = format!("{}\n{}", shelf.told(), glass.told());
    for (what, dangers, gone, left) in [
        ("both", vec![&glass, &shelf], vec![], Some(both.clone())),
        (
            "the shelf holds",
            vec![&glass, &shelf],
            vec![&shelf],
            Some(glass.told()),
        ),
        (
            "the glass is swept up",
            vec![&glass, &shelf],
            vec![&glass],
            Some(shelf.told()),
        ),
        (
            "both are over",
            vec![&glass, &shelf],
            vec![&glass, &shelf],
            None,
        ),
        ("too long", vec![&long, &shelf], vec![], Some(shelf.told())),
    ] {
        let mut turns = vec![Turn::says(&[WONDERS])];
        turns.extend((0..12).map(|_| Turn::says(&[RECORD])));
        let mut stream = Stream::new(Scripted::new(turns), "opening".into());
        let mut fresh = Fresh::default();
        for danger in &dangers {
            fresh.hurts(danger);
        }
        stream.poll(1_000_000, &among(true), fresh);
        until_said(&mut stream, 2_000_000, &among(true)).await;
        let mut unsaid = no_room("1-0");
        unsaid.unsaid = std::mem::take(&mut unsaid.no_room);
        stream.poll(3_000_000, &among(true), unsaid);
        let safe = Fresh {
            safe: gone.iter().map(|danger| danger.told()).collect(),
            ..Fresh::default()
        };
        stream.poll(6_000_000, &among(false), safe);
        let mut asked = Vec::new();
        for at_s in [8, 20, 30, 50] {
            asked.extend(goes_on(&mut stream, at_s, &among(false)).await);
        }
        let again = asked.iter().find(|ask| ask.id.starts_with("1-0-again"));
        let brings = again.map(|ask| ask.action.args[pai_msgs::MindTalk::HURTS].as_str().unwrap());
        assert_eq!(brings, left.as_deref(), "{what}: {asked:?}");
    }
}
