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
            "the light they set",
            desk(
                json!({"self": {"light": {"on": true, "whose": "person", "colour": "warm", "level": 2}}}),
            ),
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

/// What a look at their face noticed, as [`crate::face::Faces`] gives it.
fn a_face(at_s: u64, words: &str, glance: bool) -> Fresh {
    a_face_of(at_s, words, glance, &[])
}

/// The same of whoever had turned to it then, by their visits.
fn a_face_of(at_s: u64, words: &str, glance: bool, who: &[&str]) -> Fresh {
    let mut fresh = Fresh::default();
    fresh.noticed(&crate::face::New {
        words: words.into(),
        begins: true,
        glance,
        only_looks: glance && !words.contains("laughs"),
        who: (who.iter())
            .map(|visit| ((*visit).to_owned(), None))
            .collect(),
        waits: false,
        amid_talk: false,
        at_us: at_s * 1_000_000,
    });
    fresh
}

/// Four who talk look up at it again and again. The first of it begins a thought; the next ones are counted, and told with the next thought, whatever that begins by. Only once something has happened in
/// between does a look at it begin one again, and by no clock. A smile does each time.
#[tokio::test]
async fn who_looks_at_it_again_begins_no_second_thought() {
    let (model, mut stream) = waits("the air; again in 600").await;
    let glance = |at_s: u64| a_face(at_s, "looks at you", true);
    let bang = || a_bang();
    for (at_s, what, fresh, thoughts, told) in [
        (20, "the first", glance(20), 1, "\"looks at you\""),
        (30, "the second", glance(30), 0, ""),
        (40, "the third", glance(40), 0, ""),
        (50, "the fourth", glance(50), 0, ""),
        (
            60,
            "a smile",
            a_face(60, "smiles at you", false),
            1,
            "somebody looked at you 3 times more in 20 s, by a picture each",
        ),
        (70, "a look behind it", glance(70), 1, "\"looks at you\""),
        (80, "one more", glance(80), 0, ""),
        (
            90,
            "a bang",
            bang(),
            1,
            "somebody looked at you once more, by a picture each",
        ),
        (100, "a look behind that", glance(100), 1, ""),
        (
            110,
            "they laugh as they look",
            a_face(110, "laughs, looks at you", true),
            0,
            "",
        ),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 8), &plain(), false, fresh).await;
        assert_eq!(began, thoughts, "{at_s}, {what}: {:?}", stream.take_news());
        if !told.is_empty() {
            let words = model.asked().pop().unwrap().words;
            assert!(words.contains(told), "{at_s}, {what}: {words}");
        }
    }
}

/// Somebody works in silence, and nothing else happens. They look at it, and half an hour later once more: that is answered too, as it has looked up by itself in between. A look right behind
/// another isn't.
#[tokio::test]
async fn who_looks_at_it_after_a_long_quiet_is_answered_again() {
    let (model, mut stream) = waits("the air; again in 5").await;
    let mut answered = Vec::new();
    for at_s in (20..2_000).step_by(20) {
        let fresh = match at_s {
            20 | 40 | 1_820 | 1_840 => a_face(at_s, "looks at you", true),
            _ => Fresh::default(),
        };
        let _ = thoughts_in(&mut stream, &model, (at_s, 18), &plain(), false, fresh).await;
        if stream.take_news().contains_key("a glance") {
            answered.push(at_s);
        }
    }
    assert_eq!(answered, [20, 1_820]);
}

/// Each one's first look is their own: who sat there all along is answered, though a newcomer had looked half a minute before. A second look of either isn't, nor is a face that was lost and found
/// another one's; and once something else has begun a thought, each is answered anew.
#[tokio::test]
async fn each_ones_first_look_is_their_own() {
    let (model, mut stream) = waits("the air; again in 600").await;
    let there = |visits: &[&str]| {
        let people: Vec<_> = (visits.iter())
            .map(|visit| json!({"track": visit, "visit": {"id": visit}}))
            .collect();
        desk(json!({"people": people}))
    };
    let two = there(&["v-1", "v-2"]);
    for (at_s, who, view, thoughts) in [
        (20, "v-2", &two, 1),
        (50, "v-1", &two, 1),
        (60, "v-2", &two, 0),
        (70, "v-1", &two, 0),
        // The eyes lose one and find them again.
        (80, "v-3", &there(&["v-3", "v-2"]), 0),
        (90, "v-4", &there(&["v-4"]), 0),
        // A third sits down with them, and looks at it.
        (100, "v-5", &there(&["v-4", "v-2", "v-5"]), 1),
    ] {
        let fresh = a_face_of(at_s, "looks at you", true, &[who]);
        let began = thoughts_in(&mut stream, &model, (at_s, 8), view, false, fresh).await;
        assert_eq!(began, thoughts, "{at_s}, {who}: {:?}", stream.take_news());
    }
    assert_eq!(
        thoughts_in(&mut stream, &model, (110, 8), &two, false, a_bang()).await,
        1
    );
    for (at_s, who, thoughts) in [(120, "v-1", 1), (130, "v-1", 0), (140, "v-2", 1)] {
        let fresh = a_face_of(at_s, "looks at you", true, &[who]);
        let began = thoughts_in(&mut stream, &model, (at_s, 8), &two, false, fresh).await;
        assert_eq!(began, thoughts, "behind the bang, {at_s}, {who}");
    }
}

/// Who looks at it still as it looks at them once more waits for something: that begins a thought, each time they turn to it and wait, and it is told so. Not by a look that was answered already.
#[tokio::test]
async fn who_looks_on_is_answered() {
    let (model, mut stream) = waits("the air; again in 600").await;
    let look = |at_s: u64, waits: bool| {
        let mut fresh = Fresh::default();
        fresh.noticed(&crate::face::New {
            words: "looks at you".into(),
            begins: true,
            glance: true,
            only_looks: true,
            who: vec![("v-1".into(), None)],
            waits,
            amid_talk: false,
            at_us: at_s * 1_000_000,
        });
        fresh
    };
    let one = desk(json!({"people": [{"track": "v-1", "visit": {"id": "v-1"}}]}));
    stream.take_news();
    let mut told = String::new();
    for (at_s, waits, by) in [
        (20, false, "a glance"),
        (31, true, ""),
        (40, false, ""),
        (51, true, "looks on"),
        (70, false, ""),
        // Away and back, and it goes on again: that is another question, with nothing else between the two.
        (81, true, "looks on"),
    ] {
        let _ = thoughts_in(
            &mut stream,
            &model,
            (at_s, 8),
            &one,
            false,
            look(at_s, waits),
        )
        .await;
        let news: Vec<_> = stream.take_news().into_keys().collect();
        let want = Vec::from_iter(Some(by).filter(|by| !by.is_empty()));
        assert_eq!(news, want, "{at_s}");
        if by == "looks on" {
            told = model.asked().pop().unwrap().words;
        }
    }
    assert!(told.contains("somebody still looks at you"), "{told}");
    assert!(told.contains("looked at you once more"), "{told}");
    assert!(
        told.contains("They looked at you and waited like that 30 s ago as well"),
        "{told}"
    );
    assert_eq!(
        thoughts_in(&mut stream, &model, (100, 8), &one, false, a_bang()).await,
        1
    );
    stream.take_news();
    for (at_s, waits, began) in [
        (110, false, 1),
        (121, true, 0),
        (130, false, 0),
        (141, true, 1),
    ] {
        let fresh = look(at_s, waits);
        let thoughts = thoughts_in(&mut stream, &model, (at_s, 8), &one, false, fresh).await;
        assert_eq!(thoughts, began, "behind the bang, {at_s}");
    }
}

/// The first look of a newcomer, amid somebody's who was counted and goes on, answers the newcomer and not them. And one who looks on by a look that was answered begins none, but the next thought is told of it.
#[tokio::test]
async fn who_looks_on_behind_a_newcomers_look_is_answered() {
    let (model, mut stream) = waits("the air; again in 600").await;
    let look = |at_s: u64, who: &str, waits: bool| {
        let mut fresh = a_face_of(at_s, "looks at you", true, &[who]);
        fresh.glances[0].waits = waits;
        if waits {
            fresh.glances[0].told = "somebody still looks at you".into();
        }
        fresh
    };
    let two = desk(
        json!({"people": [{"track": "v-1", "visit": {"id": "v-1"}}, {"track": "v-2", "visit": {"id": "v-2"}}]}),
    );
    for (at_s, who, waits, by) in [
        (20, "v-1", false, "a glance"),
        (40, "v-1", false, ""),
        (46, "v-2", false, "a glance"),
        (56, "v-1", true, "looks on"),
        (66, "v-2", true, ""),
    ] {
        stream.take_news();
        let _ = thoughts_in(
            &mut stream,
            &model,
            (at_s, 5),
            &two,
            false,
            look(at_s, who, waits),
        )
        .await;
        let news: Vec<_> = stream
            .take_news()
            .into_keys()
            .filter(|by| *by != "first")
            .collect();
        assert_eq!(
            news,
            Vec::from_iter(Some(by).filter(|by| !by.is_empty())),
            "{at_s}"
        );
    }
    assert_eq!(
        thoughts_in(&mut stream, &model, (80, 5), &two, false, a_bang()).await,
        1
    );
    let words = model.asked().pop().unwrap().words;
    assert!(
        words.contains("somebody still looked at you as you looked at them once more"),
        "{words}"
    );
}

/// Amid a talk each look at the lamp begins a thought while something was said that none has been told, whichever of the two comes first; where nothing was said since, and behind a beep taken for
/// words, the same look is counted.
#[tokio::test]
async fn a_look_begins_one_while_something_said_is_untold() {
    let (model, mut stream) = waits("the air; again in 600").await;
    let said = |at_s: u64, to| Fresh {
        said_to: vec![(format!("line-{}", at_s * 1_000_000), to)],
        ..judged(at_s * 1_000_000, "see you at the meeting")
    };
    let busy = desk(json!({"room": "busy", "people": [{"track": "v-1", "visit": {"id": "v-1"}}]}));
    let look = |at_s: u64| a_face_of(at_s, "looks at you", true, &["v-1"]);
    let nobodys = |at_s: u64| Fresh {
        said_to: vec![(
            format!("line-{}", at_s * 1_000_000),
            pai_msgs::SaidTo::Nobody,
        )],
        ..Default::default()
    };
    let person = pai_msgs::SaidTo::Person;
    for (at_s, what, fresh, began, talk) in [
        (20, "the first look", look(20), 1, false),
        (30, "a line", said(30, person), 0, true),
        (40, "a look behind it", look(40), 1, false),
        (50, "nothing said since", look(50), 0, false),
        (60, "a line behind that look", said(60, person), 1, false),
        (70, "nothing said since", look(70), 0, false),
        // It comes before the word on it, as from the gate.
        (76, "a beep", judged(80_000_000, "Okay."), 0, true),
        (82, "the word on it", nobodys(80), 0, false),
        (90, "a look behind a beep", look(90), 0, false),
    ] {
        let thoughts = thoughts_in(&mut stream, &model, (at_s, 5), &busy, false, fresh).await;
        assert_eq!(thoughts, began, "{at_s}, {what}: {:?}", stream.take_news());
        assert_eq!(stream.a_talk_goes_on(&busy.world), talk, "{at_s}, {what}");
    }
    assert!(
        model
            .asked()
            .iter()
            .any(|ask| ask.words.contains("see you at the meeting")
                && ask.words.contains("looked at you once more"))
    );
}

/// While a talk goes on in the room each look at the lamp begins a thought, also in the seconds in which every line has been told; not once nobody has said a word for a minute. Where the ears can't tell
/// there may be one.
#[tokio::test]
async fn each_look_begins_one_while_a_talk_goes_on() {
    let (model, mut stream) = waits("the air; again in 600").await;
    assert!(
        stream.a_talk_goes_on(&json!(null)),
        "with no world nobody can tell"
    );
    let room = |voices: u8, unknown: &[&str]| {
        desk(
            json!({"room": "busy", "voices_recent": voices, "unknown": unknown, "people": [{"track": "v-1", "visit": {"id": "v-1"}}]}),
        )
    };
    for (at_s, voices, unknown, began) in [
        (20, 1, vec![], 1),
        (30, 1, vec![], 1),
        (40, 1, vec![], 1),
        (50, 0, vec![], 0),
        (60, 0, vec!["voices_recent"], 1),
        (70, 0, vec!["heard"], 0),
        // The first sentence behind a quiet minute, while it is being said.
        (80, 0, vec!["their first words"], 1),
        (90, 0, vec![], 0),
    ] {
        let mut view = room(voices, &unknown);
        view.world["someone_talking"] = json!(at_s == 80);
        assert_eq!(stream.a_talk_goes_on(&view.world), began == 1, "{at_s}");
        let look = a_face_of(at_s, "looks at you", true, &["v-1"]);
        let thoughts = thoughts_in(&mut stream, &model, (at_s, 5), &view, false, look).await;
        assert_eq!(thoughts, began, "{at_s}: {:?}", stream.take_news());
    }
}

/// Who waits once more is told of with what it chose then; of somebody else who waits it is no word.
#[tokio::test]
async fn who_waits_again_is_told_with_what_it_chose_then() {
    let nods = "thought: they wait\nactions:\n- act: nod\n- note: today: they looked over\nwaits for: the air; again in 600";
    let rests = "thought: nothing\nactions: none\nwaits for: the air; again in 600";
    let model = Scripted::new(
        [rests, rests, rests, nods, rests, rests, rests]
            .map(|say| Turn::says(&[say]))
            .to_vec(),
    );
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    let two = desk(
        json!({"people": [{"track": "v-1", "visit": {"id": "v-1"}}, {"track": "v-2", "visit": {"id": "v-2"}}]}),
    );
    let _ = thoughts_in(&mut stream, &model, (10, 5), &two, false, Fresh::default()).await;
    // Each one's first look, which is answered as that.
    for (at_s, who) in [(15, "v-1"), (22, "v-2")] {
        let fresh = a_face_of(at_s, "looks at you", true, &[who]);
        assert_eq!(
            thoughts_in(&mut stream, &model, (at_s, 5), &two, false, fresh).await,
            1
        );
    }
    let mut told = Vec::new();
    for (at_s, who) in [(30, "v-1"), (60, "v-2"), (150, "v-1")] {
        let mut fresh = a_face_of(at_s, "looks at you", true, &[who]);
        // Their turn to it comes first, as the eyes say it.
        let turned = fresh.glances[0].clone();
        fresh.glances[0].waits = true;
        fresh.glances.insert(0, turned);
        assert_eq!(
            thoughts_in(&mut stream, &model, (at_s, 5), &two, false, fresh).await,
            1,
            "{at_s}"
        );
        let words = model.asked().pop().unwrap().words;
        told.push(words);
    }
    assert!(
        !told[0].contains("waited like that") && !told[1].contains("waited like that"),
        "{told:?}"
    );
    let again =
        "They looked at you and waited like that 2 min ago as well, and then you chose: act nod";
    assert!(told[2].contains(again), "{}", told[2]);
}

/// Each one's first look begins a thought, also amid a talk. Who looks on is answered only where nobody has talked meanwhile: else they listen, and it is told with the next.
#[tokio::test]
async fn who_looks_on_while_somebody_talks_only_listens() {
    let (model, mut stream) = waits("the air; again in 600").await;
    let two = desk(
        json!({"people": [{"track": "v-1", "visit": {"id": "v-1"}}, {"track": "v-2", "visit": {"id": "v-2"}}]}),
    );
    for (at_s, who, waits, amid_talk, began) in [
        (30, "v-1", false, false, 1),
        (40, "v-2", false, false, 1),
        (50, "v-1", false, false, 0),
        (60, "v-1", true, true, 0),
        (70, "v-1", true, false, 1),
    ] {
        let mut fresh = a_face_of(at_s, "looks at you", true, &[who]);
        (fresh.glances[0].waits, fresh.glances[0].amid_talk) = (waits, amid_talk);
        let thoughts = thoughts_in(&mut stream, &model, (at_s, 5), &two, false, fresh).await;
        assert_eq!(thoughts, began, "{at_s}: {:?}", stream.take_news());
    }
    let words = model.asked().last().unwrap().words.clone();
    assert!(
        words.contains("somebody still looked at you as you looked at them once more"),
        "{words}"
    );
}

/// From the world's list to the thought's reason: one has been counted and looks on, and amid that somebody else looks over for the first time. Each is answered for their own look.
#[tokio::test]
async fn a_newcomers_look_is_put_down_to_nobody_else() {
    use crate::face::Faces;
    const S: u64 = 1_000_000;
    // When somebody talks: never, before their look, and in the middle of it.
    for (talks_at, answered) in [(0, true), (20, true), (35, false)] {
        let turns: Vec<_> = (0..12).map(|_| waiting("the air; again in 600")).collect();
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into())
            .marked("run")
            .only_for_what_it_waits_for();
        let eyes = Scripted::new(
            (0..20)
                .map(|_| Turn::says(&["them: looks at you"]))
                .collect(),
        );
        let mut faces = Faces::new(eyes);
        let mut by = Vec::new();
        for at_s in 1..120_u64 {
            let a = (10..12).contains(&at_s)
                || (24..50).contains(&at_s)
                || (60..75).contains(&at_s)
                || (90..105).contains(&at_s);
            let b = (30..33).contains(&at_s);
            let one = |id: &str, to: bool| json!({"track": id, "visit": {"id": id}, "near": true, "facing": to, "turned": if to { "to" } else { "away" }});
            let view = desk(
                json!({"someone_talking": at_s == talks_at, "people": [one("v-1", a), one("v-2", b)]}),
            );
            faces.in_view(&view, [10, 24, 30, 60, 90].contains(&at_s), at_s * S);
            let mut fresh = Fresh::default();
            let picture = Frame {
                at_us: at_s * S,
                jpeg: vec![0xff, 0xd8, at_s as u8],
                changed_pct: None,
                large: None,
                pose: None,
            };
            let asked = faces.show(&picture, at_s * S);
            for _ in 0..if asked { 200 } else { 1 } {
                if let Some(new) = faces.taken() {
                    fresh.noticed(&new);
                    break;
                }
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            let _ = thoughts_in(&mut stream, &model, (at_s, 1), &view, false, fresh).await;
            by.extend(
                stream
                    .take_news()
                    .into_keys()
                    .filter(|by| *by != "first")
                    .map(|by| (at_s, by)),
            );
        }
        // And twice more they look away, come back and wait: each is answered.
        let mut all = vec![
            (10, "a glance"),
            (30, "a glance"),
            (40, "looks on"),
            (70, "looks on"),
            (100, "looks on"),
        ];
        all.retain(|one| answered || one.0 != 40);
        assert_eq!(by, all, "talk at {talks_at}");
    }
}

/// A look at it that comes with something else is lost in neither: both are told.
#[tokio::test]
async fn a_look_at_it_beside_something_else_is_told() {
    let (model, mut stream) = waits("the air; again in 600").await;
    let mut both = a_face(20, "looks at you", true);
    both.new = true;
    both.events = vec!["sudden_sound".into()];
    both.begins = true;
    assert_eq!(
        thoughts_in(&mut stream, &model, (20, 8), &plain(), false, both).await,
        1
    );
    let words = model.asked().pop().unwrap().words;
    assert!(
        words.contains("looks at you") && words.contains("sudden_sound"),
        "{words}"
    );
}

/// It gets dark before its eyes, and light again, with a bang between them: each begins a thought while somebody is there. Not where the eyes only say so for the first time, nor while they say nothing, nor with nobody there.
#[tokio::test]
async fn it_gets_dark_and_light_again() {
    let light = |dark: serde_json::Value| desk(json!({"seen": {"light": {"dark": dark}}}));
    let (model, mut stream) = waits("the air; again in 600").await;
    for (at_s, view, bang, thoughts) in [
        (20, light(json!(false)), false, 0),
        (40, light(json!(true)), false, 1),
        (60, light(json!(true)), false, 0),
        (80, light(json!(null)), false, 0),
        (100, light(json!(true)), true, 1),
        (120, light(json!(false)), false, 1),
    ] {
        let fresh = if bang { a_bang() } else { Fresh::default() };
        let began = thoughts_in(&mut stream, &model, (at_s, 15), &view, false, fresh).await;
        assert_eq!(began, thoughts, "{at_s}: {:?}", stream.take_news());
    }
    let mut nobody = empty();
    nobody.world["seen"] = json!({"light": {"dark": true}});
    assert_eq!(
        thoughts_in(
            &mut stream,
            &model,
            (140, 15),
            &nobody,
            false,
            Fresh::default()
        )
        .await,
        0
    );
}

/// A film in a dark room turns it every few seconds. Its first turn begins a thought, and the next one only once something else has begun one between them; a yawn amid all that does at once.
#[tokio::test]
async fn a_film_in_the_dark_begins_one_thought() {
    let seen = |dark: bool, more: serde_json::Value| {
        desk(
            json!({"seen": {"light": {"dark": dark}}, "signals": {"desk": {"state": "at_desk", "since_us": 1, "sitting_since_us": 1, "seen_more": more}}}),
        )
    };
    let (model, mut stream) = waits("the air; again in 600").await;
    let mut dark = false;
    let mut yawn = json!({});
    for (at_s, what, thoughts) in [
        (20, "it goes on", 1),
        (40, "the film", 0),
        (60, "the film", 0),
        (80, "the film, and a yawn", 1),
        (100, "the film", 1),
        (120, "the film", 0),
    ] {
        let begins = stream.take_news();
        let _ = thoughts_in(
            &mut stream,
            &model,
            (at_s - 10, 5),
            &seen(dark, yawn.clone()),
            false,
            Fresh::default(),
        )
        .await;
        if what.contains("yawn") {
            yawn = json!({"yawned_us": 1_000_000 * at_s});
        }
        dark = !dark;
        let began = thoughts_in(
            &mut stream,
            &model,
            (at_s, 8),
            &seen(dark, yawn.clone()),
            false,
            Fresh::default(),
        )
        .await;
        assert_eq!(began, thoughts, "{at_s}, {what}: {begins:?}");
    }
}

/// That it looks up by itself amid the film is nothing that happened: the light's next turn begins no second thought right behind it.
#[tokio::test]
async fn a_film_begins_no_thought_behind_each_of_its_own_looks() {
    let (model, mut stream) = waits("the air; again in 2").await;
    for turn in 0..30_u64 {
        let view = desk(json!({"seen": {"light": {"dark": turn % 2 == 1}}}));
        let _ = thoughts_in(
            &mut stream,
            &model,
            (20 + turn * 10, 9),
            &view,
            false,
            Fresh::default(),
        )
        .await;
    }
    let news = stream.take_news();
    assert_eq!(news.get("the light"), Some(&1), "{news:?}");
    assert!(
        news.get("looks up").is_some_and(|looks| *looks >= 2),
        "{news:?}"
    );
}

/// Nor behind each look of those who watch it: the light and a glance don't set each other free.
#[tokio::test]
async fn who_looks_over_from_a_film_begins_no_thought_by_its_light() {
    let (model, mut stream) = waits("the air; again in 600").await;
    for turn in 0..30_u64 {
        let at_s = 20 + turn * 10;
        let view = desk(json!({"seen": {"light": {"dark": turn % 2 == 1}}}));
        let fresh = match turn % 3 {
            1 => a_face(at_s, "looks at you", true),
            _ => Fresh::default(),
        };
        let _ = thoughts_in(&mut stream, &model, (at_s, 9), &view, false, fresh).await;
    }
    let news = stream.take_news();
    assert_eq!(news.get("the light"), Some(&1), "{news:?}");
    assert!(
        news.get("a glance").is_some_and(|glances| *glances <= 2),
        "{news:?}"
    );
}

/// What began it is told, and never that nothing happened.
#[tokio::test]
async fn what_came_with_no_event_is_not_told_as_nothing() {
    let more = |more: serde_json::Value| {
        desk(
            json!({"seen": {"light": {"dark": false}}, "signals": {"desk": {"state": "at_desk", "since_us": 1, "sitting_since_us": 1, "seen_more": more}}}),
        )
    };
    let mut music = more(json!({}));
    music.world["heard"] = json!({"music_playing_s": 1});
    for (view, told) in [
        (
            desk(json!({"seen": {"light": {"dark": true}}})),
            "how light it is before your eyes",
        ),
        (
            more(json!({"yawned_us": 40_000_000})),
            "what somebody at the desk was just seen to do",
        ),
        (music, "the music"),
    ] {
        let (model, mut stream) = waits("the air; again in 600").await;
        let quiet = Fresh::default;
        assert_eq!(
            thoughts_in(
                &mut stream,
                &model,
                (20, 15),
                &more(json!({})),
                false,
                quiet()
            )
            .await,
            0
        );
        assert_eq!(
            thoughts_in(&mut stream, &model, (40, 10), &view, false, quiet()).await,
            1,
            "{told}"
        );
        let words = model.asked().pop().unwrap().words;
        assert!(
            words.contains(&format!("): {told}, as told above.")),
            "{words}"
        );
        assert!(!words.contains("Nothing heard or happened"), "{words}");
        assert!(!words.contains("Nothing new since"), "{words}");
    }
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
    let (busy, stale) = (
        desk(json!({"room": "busy"})),
        desk(json!({"air": {"feel": "stuffy"}})),
    );
    let mut at_s = 20;
    for (what, view, fresh, thoughts) in [
        ("it gets busy", &busy, Fresh::default(), 0),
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

/// Somebody was heard on the phone and listens: what found no room waits for the end of that call, and isn't tried in the middle of it. Behind words to somebody in the room it goes once they have rested, also
/// where there was a call before and the room is never silent for a minute.
#[tokio::test]
async fn what_found_no_room_waits_for_the_end_of_a_call_it_heard() {
    use pai_msgs::SaidTo::{Person, Phone};
    for (lines, spoke_until, silent_from, first) in [
        (vec![(64, Phone)], 70, 120, 120),
        (vec![(64, Person)], 70, 120, 79),
        // They hang up and talk with somebody here.
        (
            vec![(64, Phone), (80, Person), (110, Person)],
            112,
            900,
            121,
        ),
    ] {
        let (_model, mut stream) = air_waits_for_room().await;
        let mut tried = None;
        for at_s in 63..200 {
            let mut view = stale(at_s < spoke_until, "stuffy");
            view.world["voices_recent"] = json!(u8::from(at_s < silent_from));
            let said = lines.iter().filter(|(line_s, _)| *line_s == at_s);
            let fresh = Fresh {
                said_to: said
                    .map(|(line_s, to)| (format!("line-{line_s}"), *to))
                    .collect(),
                ..Default::default()
            };
            if !picked(&mut stream, at_s * 1_000_000, &view, fresh)
                .await
                .is_empty()
            {
                tried = Some(at_s);
                break;
            }
        }
        assert!(
            tried.is_some_and(|at: u64| at.abs_diff(first) <= 2),
            "{lines:?}: {tried:?}"
        );
    }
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

/// A wait for the end of a call or a talk is told with what was heard of it: of one that nobody made, that nobody was heard; of one that goes on, nothing more; and over a new start too.
#[tokio::test]
async fn a_wait_for_their_call_says_whether_one_was_heard() {
    let busy = desk(json!({"room": "busy", "voices_recent": 1}));
    for (waited, to, none) in [
        (
            "their call",
            pai_msgs::SaidTo::Phone,
            "by what you have heard nobody is on the phone just now",
        ),
        (
            "their talk",
            pai_msgs::SaidTo::Person,
            "by what you have heard nobody is talking with somebody else just now",
        ),
    ] {
        let turns = (0..9).map(|_| waiting("the air; again in 60")).collect();
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into())
            .marked("run")
            .only_for_what_it_waits_for();
        stream.takes_up_waits(&json!({"each": [[waited, 1_000, []]]}), 10_000_000, 10_000);
        let _ = thoughts_in(&mut stream, &model, (20, 5), &busy, false, Fresh::default()).await;
        let words = model.asked().pop().unwrap().words;
        assert!(
            words.contains(&format!("You are still waiting for: {waited}, for "))
                && words.contains(none),
            "{words}"
        );
        let line = Fresh {
            said_to: vec![("line-30000000".into(), to)],
            ..judged(30_000_000, "yes, I have it in front of me")
        };
        let _ = thoughts_in(&mut stream, &model, (30, 2), &busy, false, line).await;
        assert_eq!(
            thoughts_in(&mut stream, &model, (35, 2), &busy, false, a_bang()).await,
            1
        );
        let words = model.asked().pop().unwrap().words;
        assert!(
            words.contains(&format!("You are still waiting for: {waited}, for "))
                && !words.contains(none),
            "{words}"
        );
        // They go on with somebody here, and the room is never silent.
        let line = Fresh {
            said_to: vec![("line-50000000".into(), pai_msgs::SaidTo::Person)],
            ..judged(50_000_000, "can you pass me the blue one")
        };
        let _ = thoughts_in(&mut stream, &model, (50, 2), &busy, false, line).await;
        assert_eq!(
            thoughts_in(&mut stream, &model, (55, 2), &busy, false, a_bang()).await,
            1
        );
        let words = model.asked().pop().unwrap().words;
        let turned = "though their newest words weren't said on the phone";
        assert_eq!(words.contains(turned), waited == "their call", "{words}");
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
        ("a sip", 140, &drinks, Fresh::default(), 0),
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
    let first = "Something has just happened. This once write your actions first, as they stand in the record, then the line \"waits for\"";
    let at = |minute: u16| View {
        clock: Some((15 * 60 + minute, 2)),
        ..plain()
    };
    for (what, at_s, long_s, view, fresh, says) in [
        ("a bang", 20, 10, at(0), bang, true),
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

/// Its small look has nothing to hold its picture against: all of that place is new to it. Its head came by there, and nobody waits for what it makes of it: it begins no thought by
/// itself, also with somebody there. What the look saw is told with the next one, whole and once, where no thought was shown the place.
#[tokio::test]
async fn a_place_it_has_no_picture_of_is_told_with_the_next() {
    // As long as a look may be: all of it is told.
    let shelf = format!(
        "A shelf with {}and a man with a red box.",
        "a book, ".repeat(40)
    );
    let (model, mut stream) = waits("laughter; again in 600").await;
    // The pictures of these have no pose, so no thought was shown a place at one.
    let mut fresh = Fresh::default();
    fresh.meets(60_000_000, pose(0.8));
    let began = thoughts_in(&mut stream, &model, (60, 10), &plain(), false, fresh).await;
    assert_eq!(began, 0, "a place");
    let mut fresh = Fresh::default();
    fresh.met(60_000_000, pose(0.8), &shelf);
    let began = thoughts_in(&mut stream, &model, (80, 10), &plain(), false, fresh).await;
    assert_eq!(began, 0, "what was there");
    for (at_s, times) in [(100, 1), (120, 0)] {
        let began = thoughts_in(&mut stream, &model, (at_s, 5), &plain(), false, a_bang()).await;
        assert_eq!(began, 1);
        let told = model.asked().pop().unwrap().words;
        let now = told.split("At 09:32").last().unwrap();
        let saw = now.matches(&format!("and saw: \"{shelf}\"")).count();
        assert_eq!(saw, times, "{at_s}: {told}");
    }
}

/// It looks to its left: one thought for that, with the picture from there. Whatever that thought looks at in its turn is told with the next, and what its head comes by later begins
/// none, or it would turn from one new place to the other without an end.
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
    let meets = |at_s: u64| {
        let mut fresh = Fresh::default();
        fresh.meets(at_s * 1_000_000, pose(at_s as f64 / 40.0));
        fresh
    };
    for (what, at_s, fresh, begins) in [
        ("on its way there", 16, meets(16), 0),
        (
            "at the end of it",
            19,
            an_end("run-1-0", "did, your ask"),
            1,
        ),
        (
            "on the way of the look that one asked for",
            25,
            meets(25),
            0,
        ),
        ("at its end", 28, an_end("run-2-0", "did, your ask"), 0),
        ("seconds behind it", 36, meets(35), 0),
        ("somebody turns its head", 60, meets(60), 0),
        ("and again", 90, meets(90), 0),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 2), &plain(), false, fresh).await;
        assert_eq!(began, begins, "{what}");
    }
}

/// Somebody comes to a new place, a thought begins by that, and before it is whole they speak to the lamp and its head turns to them: that thought was told to nobody. What its small look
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
        // They come: by that a thought begins, not by the place.
        meets.begins = true;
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

/// They speak in a talk with it as a new place comes into its sight: the thought about their words goes by what it saw before and is shown no picture, and the place begins none of its
/// own. What a look has seen there is told with the next, as no thought was shown it.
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
    // They knock beside it: by that it begins, in the middle of their talk.
    said.begins = true;
    let began = thoughts_in(&mut stream, &model, (30, 6), &talks, false, said).await;
    let asked = model.asked();
    assert!(asked[1].words.contains("how are you?"));
    let shown = format!("{:?}", asked[1].messages).contains("image_url");
    assert!(!shown, "it goes by what it saw");
    assert_eq!(began, 1, "{:?}", stream.take_news());
    let mut met = Fresh::default();
    met.met(30_000_000, pose(0.8), "A shelf with a red box.");
    thoughts_in(&mut stream, &model, (37, 2), &talks, false, met).await;
    // That one has had its turn, picture or none.
    let quiet = Fresh::default();
    assert_eq!(
        thoughts_in(&mut stream, &model, (40, 15), &talks, false, quiet).await,
        0
    );
    thoughts_in(&mut stream, &model, (60, 5), &plain(), false, a_bang()).await;
    let told = model.asked().pop().unwrap().words;
    assert!(told.contains("A shelf with a red box."), "{told}");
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

/// A part of the lamp fails with somebody there: a thought begins at once, and once. That it works again, or that the same one still doesn't, begins none; the next that fails does.
#[tokio::test]
async fn a_part_that_fails_begins_one_and_one_that_is_back_none() {
    let (model, mut stream) = waits("the air; again in 6000").await;
    let failed =
        |since_us: u64| desk(json!({"self": {"condition": "failed", "failed_since_us": since_us}}));
    let well = desk(json!({"self": {"condition": "well"}}));
    for (at_s, view, thoughts) in [
        (20, &well, 0),
        (30, &failed(29_000_000), 1),
        (40, &failed(29_000_000), 0),
        (50, &well, 0),
        (60, &failed(59_000_000), 1),
        (70, &failed(69_000_000), 1),
    ] {
        let began = thoughts_in(
            &mut stream,
            &model,
            (at_s, 8),
            view,
            false,
            Fresh::default(),
        )
        .await;
        assert_eq!(began, thoughts, "{at_s}");
    }
}

/// They look at the lamp for a second while a thought about something else is under way, and away again: the next begins as that one ends, and is about it. Looked at by the one who was
/// turned to it as that thought began, none does.
#[tokio::test]
async fn a_glance_while_a_thought_runs_begins_the_next() {
    for (before, thoughts) in [(false, 1), (true, 0)] {
        let slow = Turn::says(&["seeing: a", " man\n", RECORD]).every(Duration::from_millis(60));
        let model = Scripted::new(vec![
            waiting("the air; again in 600"),
            slow,
            waiting("the air; again in 600"),
            waiting("the air; again in 600"),
        ]);
        let mut stream = Stream::new(model.clone(), "opening".into())
            .marked("run")
            .only_for_what_it_waits_for();
        let sits = |facing: bool| {
            desk(json!({"people": [{"track": "t-1", "visit": {"id": "v-1"}, "facing": facing}]}))
        };
        thoughts_in(
            &mut stream,
            &model,
            (10, 5),
            &sits(false),
            false,
            Fresh::default(),
        )
        .await;
        let asked = model.asked().len();
        stream.poll(20_000_000, &sits(before), a_bang());
        for (ms, facing) in [(200, true), (400, true), (600, false)] {
            stream.poll(20_000_000 + ms * 1_000, &sits(facing), Fresh::default());
        }
        for step in 0..60_u64 {
            tokio::time::sleep(Duration::from_millis(10)).await;
            stream.poll(21_000_000 + step * 100_000, &sits(false), Fresh::default());
        }
        assert_eq!(
            model.asked().len() - asked,
            1 + thoughts,
            "{:?}",
            stream.take_news()
        );
    }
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

fn a_bang() -> Fresh {
    Fresh {
        events: vec!["sudden_sound".into()],
        begins: true,
        ..Fresh::default()
    }
}

/// Nobody is at the lamp: what no sense bears out as well as all else that its looks find is gathered, and told whole. As soon as as much waits as one thought is told, one takes it in, so that nothing is ever let go;
/// and what was said in the evening is there still.
#[tokio::test]
async fn a_night_of_finds_is_gathered_and_every_one_is_told() {
    let (model, mut stream) = waits("another person; again in 600").await;
    let evening = heard_words("l-1", "my exam is at nine tomorrow");
    thoughts_in(&mut stream, &model, (16, 2), &plain(), false, evening).await;
    let before = model.asked().len();
    for n in 0..30_u64 {
        let fresh = finds(&format!("moved, the grey mouse ({n})"), 100 + 200 * n);
        let at = (100 + 200 * n, 2);
        thoughts_in(&mut stream, &model, at, &empty(), false, fresh).await;
    }
    assert_eq!(model.asked().len() - before, 2, "one for each twelve");
    let comes = Fresh {
        events: vec!["arrived (t-1)".into()],
        begins: true,
        ..Fresh::default()
    };
    let at = (6_200, 5);
    let began = thoughts_in(&mut stream, &model, at, &plain(), false, comes).await;
    assert_eq!(began, 1);
    let asked = &model.asked()[before..];
    let words: Vec<_> = asked.iter().map(|ask| ask.words.as_str()).collect();
    for n in 0..30 {
        let told = words
            .iter()
            .filter(|told| told.contains(&format!("mouse ({n})")));
        assert_eq!(told.count(), 1, "{n}");
    }
    assert!(words.iter().all(|told| !told.contains("not kept")));
    assert!(
        json!(asked[0].messages)
            .to_string()
            .contains("my exam is at nine")
    );
}

fn empty() -> View {
    View {
        nobody_here: true,
        people: 0,
        ..desk(json!({"here": {"someone": false}, "people": []}))
    }
}

/// A look at `at_s` finds a thing, as a sense bears out.
fn finds(what: &str, at_s: u64) -> Fresh {
    a_look(what, at_s, false)
}

/// It finds that somebody has come, and another picture shows them too.
fn comes(what: &str, at_s: u64) -> Fresh {
    a_look(what, at_s, true)
}

fn a_look(what: &str, at_s: u64, who: bool) -> Fresh {
    let mut fresh = Fresh::default();
    fresh.saw(&crate::describe::New {
        what: what.into(),
        thing: !who,
        first: what.starts_with("new"),
        stood: false,
        who,
        anybody: true,
        others: false,
        known: false,
        twice: who,
        near: false,
        at_us: at_s * 1_000_000,
        within_us: 20_000_000,
        forgot_us: 0,
    });
    fresh
}

/// Somebody moves the cup that stood there. The room's memory saw it too, a moment later: a thought begins by then, whatever it waited for. Not where one was told of the cup meanwhile, nor with nobody there.
#[tokio::test]
async fn a_moved_thing_that_the_rooms_memory_saw_too_begins_a_thought() {
    let too = || Fresh {
        saw_it_too: true,
        ..Fresh::default()
    };
    for (view, told_by_another, begins) in
        [(plain(), false, 1), (plain(), true, 0), (empty(), false, 0)]
    {
        let (model, mut stream) = waits("the air; again in 600").await;
        let moved = finds("moved, the cup", 60);
        assert_eq!(
            thoughts_in(&mut stream, &model, (60, 2), &view, false, moved).await,
            0
        );
        if told_by_another {
            assert_eq!(
                thoughts_in(&mut stream, &model, (62, 1), &view, false, a_bang()).await,
                1
            );
        }
        assert_eq!(
            thoughts_in(&mut stream, &model, (63, 5), &view, false, too()).await,
            begins
        );
        if begins == 1 {
            assert!(
                model
                    .asked()
                    .pop()
                    .unwrap()
                    .words
                    .contains("moved, the cup")
            );
        }
    }
}

/// Its last thought may want to know what becomes of a thing: then one that moves, goes or lights up begins the next, and else it is told with it. One that wasn't there before is
/// new here, and begins one by any name while somebody is there.
#[tokio::test]
async fn a_thing_that_moves_begins_one_for_whom_it_was_waited_for() {
    for (waits_for, what, begins) in [
        ("a thing that moves; again in 600", "gone, the cup", 1),
        (
            "a thing that moves; again in 600",
            "changed, the lamp is lit",
            1,
        ),
        ("a thing that moves; again in 600", "new, a cup", 1),
        ("the air; again in 600", "new, a cup", 1),
        ("the air; again in 600", "gone, the cup", 0),
    ] {
        let (model, mut stream) = waits(waits_for).await;
        let at = (60, 5);
        let began = thoughts_in(&mut stream, &model, at, &plain(), false, finds(what, 60)).await;
        assert_eq!(began, begins, "{waits_for}: {what}");
    }
}

/// The cup goes, comes back and goes again before a thought begins: it is told all three, in their order, though two are the same words.
#[tokio::test]
async fn the_same_find_twice_is_told_twice() {
    let (model, mut stream) = waits("another person; again in 600").await;
    for (n, what) in ["gone, the cup", "new, the cup", "gone, the cup"]
        .iter()
        .enumerate()
    {
        let at_s = 60 + 20 * n as u64;
        let fresh = finds(what, at_s);
        thoughts_in(&mut stream, &model, (at_s, 5), &empty(), false, fresh).await;
    }
    thoughts_in(&mut stream, &model, (130, 5), &plain(), false, a_bang()).await;
    let told = model.asked().pop().unwrap().words;
    let at = |what: &str| -> Vec<_> { told.match_indices(what).map(|(at, _)| at).collect() };
    let (gone, new) = (at("gone, the cup"), at("new, the cup"));
    assert!(gone.len() == 2 && new.len() == 1, "{told}");
    assert!(gone[0] < new[0] && new[0] < gone[1], "{told}");
}

/// A thing that was moved and a place its head came by are gathered for the next thought, with somebody there or not. One that wasn't here before begins one with somebody there, and
/// with nobody there it is gathered too, as are a bang and its own act that was cut, and whoever comes has a lamp that knows all of
/// it. What somebody waits for, or did, begins one as ever; so does somebody whom only a look has seen.
#[tokio::test]
async fn alone_it_gathers_what_happens_for_the_next_thought() {
    let bang = || Fresh {
        events: vec!["sudden_sound".into()],
        begins: true,
        begun_by: vec!["sudden_sound".into()],
        // As `main` says of whatever happens in an empty room.
        stirred: true,
        ..Fresh::default()
    };
    let place = || {
        let mut fresh = Fresh::default();
        fresh.meets(60_000_000, pose(0.8));
        fresh
    };
    let looked_up = || Fresh {
        found: vec![crate::lookup::Found {
            at_us: 60_000_000,
            ask: crate::lookup::Ask {
                id: "run-1-0".into(),
                words: "small blue bird".into(),
                line: None,
                withheld: false,
            },
            came: Ok(vec![
                "A web page (birds.example) says: \"Kingfisher\"".into(),
            ]),
        }],
        ..Fresh::default()
    };
    let perhaps = |anybody: bool| {
        let mut fresh = Fresh::default();
        fresh.saw(&crate::describe::New {
            what: "somebody has come: an arm".into(),
            thing: false,
            first: false,
            stood: false,
            who: true,
            anybody,
            others: false,
            known: false,
            twice: false,
            near: false,
            at_us: 60_000_000,
            within_us: 20_000_000,
            forgot_us: 0,
        });
        fresh
    };
    // Beside somebody of whom only an arm is to be seen.
    let near = || {
        let mut fresh = Fresh::default();
        fresh.saw(&crate::describe::New {
            what: "new, a hand on the keys".into(),
            thing: true,
            first: true,
            stood: false,
            who: false,
            anybody: false,
            others: false,
            known: false,
            twice: false,
            near: true,
            at_us: 60_000_000,
            within_us: 20_000_000,
            forgot_us: 0,
        });
        fresh
    };
    // The same, and the eyes have one more than before.
    let known = || {
        let mut fresh = Fresh::default();
        fresh.saw(&crate::describe::New {
            what: "somebody has come: a man".into(),
            thing: false,
            first: false,
            stood: false,
            who: true,
            anybody: true,
            others: true,
            known: true,
            twice: true,
            near: false,
            at_us: 60_000_000,
            within_us: 20_000_000,
            forgot_us: 0,
        });
        fresh
    };
    let left = || Fresh {
        events: vec!["left".into()],
        begins: true,
        begun_by: vec!["left".into()],
        ..Fresh::default()
    };
    let across = View {
        people: 1,
        ..empty()
    };
    for (what, view, fresh, begins) in [
        ("a find", empty(), finds("new, a red cup", 60), 0),
        ("a place", empty(), place(), 0),
        ("a bang", empty(), bang(), 0),
        ("its act cut", empty(), an_end("run-1-0", "cut, a hand"), 0),
        ("everybody left", empty(), left(), 1),
        ("what it had looked up", empty(), looked_up(), 1),
        (
            "somebody, by a look alone",
            empty(),
            comes("somebody has come: an arm", 60),
            1,
        ),
        (
            "a find, somebody across",
            across.clone(),
            finds("new, a red cup", 60),
            1,
        ),
        (
            "an arm at the desk, and no second look says so",
            empty(),
            perhaps(true),
            1,
        ),
        (
            "the same where no sense knows of anybody",
            empty(),
            perhaps(false),
            0,
        ),
        ("a thing, and an arm beside it", empty(), near(), 1),
        ("a bang, somebody across", across, bang(), 1),
        (
            "a find, somebody there",
            plain(),
            finds("new, a red cup", 60),
            1,
        ),
        ("a place, somebody there", plain(), place(), 0),
        (
            "a thing moved, somebody there",
            plain(),
            finds("moved, a red cup", 60),
            0,
        ),
        (
            "somebody of whom no sense knows, others there",
            plain(),
            comes("somebody has come: a man", 60),
            1,
        ),
        (
            "one of whom the eyes know too, others there",
            plain(),
            known(),
            0,
        ),
        ("the same with nobody there", empty(), known(), 1),
    ] {
        let (model, mut stream) = waits("another person; again in 600").await;
        let began = thoughts_in(&mut stream, &model, (60, 5), &view, false, fresh).await;
        assert_eq!(began, begins, "{what}");
    }
    let (model, mut stream) = waits("another person; again in 600").await;
    for (at_s, fresh) in [
        (60, finds("new, a red cup", 60)),
        (70, bang()),
        (80, place()),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 5), &empty(), false, fresh).await;
        assert_eq!(began, 0);
    }
    let comes = Fresh {
        events: vec!["arrived (t-1)".into()],
        begins: true,
        ..Fresh::default()
    };
    let began = thoughts_in(&mut stream, &model, (90, 5), &plain(), false, comes).await;
    let told = model.asked().pop().unwrap().words;
    assert!(
        began == 1 && told.contains("a red cup") && told.contains("sudden_sound"),
        "{told}"
    );
    assert_eq!(stream.take_news().get("event"), Some(&1));
}

/// A laugh in an empty room is gathered, and begins one where the last thought said it waits for laughter: that is its own open question.
#[tokio::test]
async fn alone_what_it_said_it_waits_for_begins_one() {
    for (waits_for, begins) in [("laughter; again in 600", 1), ("the air; again in 600", 0)] {
        let (model, mut stream) = waits(waits_for).await;
        let laugh = Fresh {
            events: vec!["laughed".into()],
            begins: true,
            begun_by: vec!["laughed".into()],
            stirred: true,
            came: vec![crate::waits::On::Laughter],
            ..Fresh::default()
        };
        let began = thoughts_in(&mut stream, &model, (60, 5), &empty(), false, laugh).await;
        assert_eq!(began, begins, "{waits_for}");
    }
}

/// What was gathered over a night is told in the morning, and from then on stands in the time so far at its own minute, not at the one of the thought that was told it. What happened
/// in that minute needs none.
#[tokio::test]
async fn what_was_gathered_keeps_its_own_minute() {
    let (model, mut stream) = waits("another person; again in 600").await;
    // The thought of the morning begins at 6:00:30.
    let morning = 30_000;
    for (before_s, what) in [
        (25_200, "the grey mouse"),
        (3_600, "the red cup"),
        (31, "a pen"),
    ] {
        let (at_s, view) = (morning - before_s, empty());
        let began = thoughts_in(
            &mut stream,
            &model,
            (at_s, 2),
            &view,
            false,
            // A look answers some seconds behind its picture: of the first one that was taken before they had gone.
            finds(what, at_s - 4),
        )
        .await;
        assert_eq!(began, 0, "{what}");
    }
    let at_six = View {
        clock: Some((6 * 60, 3)),
        wall_ms: Some(1_798_671_630_000),
        time: "06:00 on Thursday 31 December 2026".into(),
        ..plain()
    };
    let arrives = |id: &str| Fresh {
        events: vec![format!("arrived ({id})")],
        begins: true,
        ..Fresh::default()
    };
    for (at_s, id) in [(morning, "t-1"), (morning + 20, "t-2")] {
        let began = thoughts_in(&mut stream, &model, (at_s, 3), &at_six, false, arrives(id)).await;
        assert_eq!(began, 1);
    }
    let day: String = stream.history().into_iter().map(|(told, _)| told).collect();
    let told = |what: &str| day.lines().find(|line| line.contains(what)).unwrap();
    assert!(
        told("the grey mouse").starts_with("  - the day before, 23:00: you looked"),
        "{day}"
    );
    assert!(told("the red cup").starts_with("  - 05:00: "), "{day}");
    assert!(told("a pen").starts_with("  - 05:59: "), "{day}");
    assert!(told("t-1").starts_with("  - arrived"), "{day}");
    // With somebody there as well: what the light did two minutes before its thought says its own minute.
    let changed = Fresh {
        own: vec!["the light changed".into()],
        ..Fresh::default()
    };
    for (at_s, fresh) in [
        (morning + 40, changed),
        (morning + 160, arrives("t-3")),
        (morning + 180, arrives("t-4")),
    ] {
        thoughts_in(&mut stream, &model, (at_s, 3), &at_six, false, fresh).await;
    }
    let day: String = stream.history().into_iter().map(|(told, _)| told).collect();
    let light = day.lines().find(|line| line.contains("the light changed"));
    assert!(light.unwrap().contains(": the light"), "{day}");
}

/// A sip and a bite begin none, and none of it is missing: two sips and a bite before they get up are told with the thought that this
/// begins, each once. One that a thought was told of as a fact already isn't told again as the next one comes, nor one that is gone for a look and there again.
#[tokio::test]
async fn each_sip_between_two_thoughts_is_told_once() {
    let (model, mut stream) = waits("another person; again in 600").await;
    let at = |more: serde_json::Value| {
        desk(
            json!({"signals": {"desk": {"state": "at_desk", "since_us": 1, "sitting_since_us": 1, "last_seen": more}}}),
        )
    };
    const S: u64 = 1_000_000;
    let arrives = |id: &str| Fresh {
        events: vec![format!("arrived ({id})")],
        begins: true,
        ..Fresh::default()
    };
    let day = |stream: &Stream| -> Vec<String> {
        let told = stream.history().into_iter().map(|(told, _)| told);
        let told: String = told.collect();
        told.lines().map(str::to_owned).collect()
    };
    let of = |day: &[String], what: &str| day.iter().filter(|line| line.contains(what)).count();
    for (at_s, view, fresh, thoughts, sips, bites) in [
        (
            100,
            at(json!({"since_us": 1, "drank_us": 95 * S})),
            Fresh::default(),
            0,
            0,
            0,
        ),
        (
            160,
            at(json!({"since_us": 1, "drank_us": 155 * S})),
            Fresh::default(),
            0,
            0,
            0,
        ),
        (
            200,
            at(json!({"since_us": 1, "drank_us": 155 * S, "ate_us": 195 * S})),
            Fresh::default(),
            0,
            0,
            0,
        ),
        // The world says nothing of the desk for a look.
        (210, desk(json!({})), Fresh::default(), 0, 0, 0),
        (
            220,
            at(json!({"since_us": 1, "drank_us": 155 * S, "ate_us": 195 * S})),
            Fresh::default(),
            0,
            0,
            0,
        ),
        // They get up, and somebody comes.
        (240, desk(json!({})), arrives("t-3"), 1, 2, 1),
        (
            260,
            at(json!({"since_us": 1, "drank_us": 255 * S})),
            Fresh::default(),
            0,
            2,
            1,
        ),
        // This thought has the third as a fact.
        (
            280,
            at(json!({"since_us": 1, "drank_us": 255 * S})),
            arrives("t-4"),
            1,
            2,
            1,
        ),
        (
            300,
            at(json!({"since_us": 1, "drank_us": 295 * S})),
            Fresh::default(),
            0,
            2,
            1,
        ),
        (320, desk(json!({})), arrives("t-5"), 1, 3, 1),
        (340, desk(json!({})), arrives("t-6"), 1, 3, 1),
    ] {
        let view = View {
            wall_ms: Some(1_798_671_600_000 + at_s * 1_000),
            ..view
        };
        let began = thoughts_in(&mut stream, &model, (at_s, 8), &view, false, fresh).await;
        assert_eq!(began, thoughts, "{at_s}");
        let day = day(&stream);
        let told = (of(&day, "at the desk drank"), of(&day, "at the desk ate"));
        assert_eq!(told, (sips, bites), "{at_s}: {day:#?}");
    }
    // Each says its own minute, as all that was gathered.
    let day = day(&stream);
    let own = |line: &&String| line.contains(": somebody at the desk drank");
    assert_eq!(day.iter().filter(own).count(), 3, "{day:#?}");
}

/// They are told in the order in which they were, though the first of two sips is let go of by the world before the yawn that came before it.
#[tokio::test]
async fn what_somebody_did_is_told_in_its_order() {
    let (model, mut stream) = waits("another person; again in 600").await;
    const S: u64 = 1_000_000;
    let at = |drank_us: u64| {
        desk(
            json!({"signals": {"desk": {"state": "at_desk", "since_us": 1, "sitting_since_us": 1,
            "last_seen": {"since_us": 1, "drank_us": drank_us, "ate_us": 95 * S}}}}),
        )
    };
    let arrives = Fresh {
        events: vec!["arrived (t-3)".into()],
        begins: true,
        ..Fresh::default()
    };
    for (at_s, view, fresh, thoughts) in [
        (140, at(135 * S), Fresh::default(), 0),
        (180, at(175 * S), Fresh::default(), 0),
        (240, desk(json!({})), arrives, 1),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 8), &view, false, fresh).await;
        assert_eq!(began, thoughts, "{at_s}");
    }
    // In the moment itself: the history behind it is laid in order anyway.
    let day = model.asked().pop().unwrap().words;
    let did = |line: &str| line.split("at the desk ").nth(1).map(str::to_owned);
    let did: Vec<String> = day.lines().filter_map(did).collect();
    assert_eq!(did, ["ate", "drank", "drank"], "{day}");
}

/// The first music of a stay begins a thought, which is told that it plays. One that comes later begins none; over before the next thought, it is told there as something that was, once, at its own
/// minute and by how long it was. That the room's sound isn't known for a while is no end of it.
#[tokio::test]
async fn music_between_two_thoughts_is_told_once() {
    let (model, mut stream) = waits("another person; again in 600").await;
    let plays = |s: u64| desk(json!({"heard": {"music_playing_s": s}}));
    let stopped = |ms: u64| desk(json!({"heard": {"music_stopped_ms_ago": ms}}));
    let unknown = || desk(json!({}));
    let arrives = |id: &str| Fresh {
        events: vec![format!("arrived ({id})")],
        begins: true,
        ..Fresh::default()
    };
    for (at_s, view, fresh, thoughts, songs) in [
        (100, plays(10), Fresh::default(), 1, 0),
        (150, stopped(5_000), Fresh::default(), 0, 0),
        (160, unknown(), arrives("t-3"), 1, 0),
        // Since 190 s, and heard for the last time at 240 s.
        (200, plays(10), Fresh::default(), 0, 0),
        (220, unknown(), Fresh::default(), 0, 0),
        (230, plays(40), Fresh::default(), 0, 0),
        (245, stopped(5_000), Fresh::default(), 0, 0),
        (260, stopped(20_000), Fresh::default(), 0, 0),
        (400, unknown(), arrives("t-4"), 1, 1),
        (420, unknown(), arrives("t-5"), 1, 1),
    ] {
        let view = View {
            wall_ms: Some(1_798_671_600_000 + at_s * 1_000),
            ..view
        };
        // A view stands still here while the clock goes on: no longer than the world takes to say it anew.
        let for_s = if thoughts == 0 { 1 } else { 4 };
        let began = thoughts_in(&mut stream, &model, (at_s, for_s), &view, false, fresh).await;
        assert_eq!(began, thoughts, "{at_s}");
        let told = stream.history().into_iter().map(|(told, _)| told);
        let day: String = told.collect();
        let of = |line: &&str| {
            let long =
                ["49 s", "50 s"].map(|long| format!(": music played here for {long}, and is over"));
            long.iter().any(|told| line.contains(told))
        };
        assert_eq!(day.lines().filter(of).count(), songs, "{at_s}: {day}");
        assert_eq!(day.matches("music played").count(), songs, "{at_s}: {day}");
    }
}

/// Its own wish to look up again begins one with nobody there too, and what was gathered since neither puts it off nor is missing in it ("a living thing", the product owner on #13331, 31 December).
#[tokio::test]
async fn alone_it_looks_up_again_when_it_had_wished_to() {
    let (model, mut stream) = waits("another person; again in 5").await;
    let mut begun = 0;
    for n in 0..4_u64 {
        let fresh = finds(&format!("moved, the mouse ({n})"), 60 + 60 * n);
        begun += thoughts_in(
            &mut stream,
            &model,
            (60 + 60 * n, 50),
            &empty(),
            false,
            fresh,
        )
        .await;
    }
    assert_eq!(begun, 0, "before its time");
    let begun = thoughts_in(
        &mut stream,
        &model,
        (300, 20),
        &empty(),
        false,
        Fresh::default(),
    )
    .await;
    assert_eq!(begun, 1, "at its time");
    let told = model.asked().pop().unwrap().words;
    for n in 0..4 {
        assert!(told.contains(&format!("moved, the mouse ({n})")), "{told}");
    }
}

/// Twenty lines gathered are each told whole, with who said it, and numbered, with somebody there or not.
#[tokio::test]
async fn every_line_gathered_is_told_whole_and_keeps_its_number() {
    let line = |n: usize| {
        let mut fresh = heard_words(&format!("l-{n}"), &format!("({n}) the bus was late"));
        fresh.lines = vec![
            json!({"line": format!("l-{n}"), "who": "Ana", "words": format!("({n}) the bus was late")})
                .to_string(),
        ];
        fresh
    };
    let arrives = || Fresh {
        events: vec!["arrived (t-1)".into()],
        begins: true,
        ..Fresh::default()
    };
    for (view, whole) in [(empty(), 20), (plain(), 20)] {
        let mut turns = vec![waiting("another person; again in 600")];
        turns.extend(vec![Turn::says(&[RECORD]); 4]);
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
        for n in 1..=20 {
            let at = (60 + 2 * n as u64, 1);
            thoughts_in(&mut stream, &model, at, &view, false, line(n)).await;
        }
        let before = model.asked().len();
        thoughts_in(&mut stream, &model, (110, 4), &plain(), false, arrives()).await;
        let told = model.asked()[before].words.clone();
        assert_eq!(told.matches(r#""who":"Ana""#).count(), whole, "{told}");
        let second = 20 - whole + 2;
        let row = told.lines().find(|row| row.contains(": 2: {")).unwrap();
        assert!(row.contains(&format!("({second}) the bus")), "{row}");
    }
}

/// What others say to each other while nobody is at the lamp, and what happens in the room: as much as one thought is told whole begins one, and none of it is let go.
#[tokio::test]
async fn alone_it_takes_in_what_has_gathered_before_any_of_it_is_let_go() {
    let long = "they go on about the holidays and who takes the dog ".repeat(5);
    let (model, mut stream) = waits("another person; again in 600").await;
    let before = model.asked().len();
    for n in 0..60_u64 {
        let line = heard_words(&format!("l-{n}"), &format!("({n}) {long}"));
        thoughts_in(&mut stream, &model, (60 + 10 * n, 2), &empty(), false, line).await;
    }
    for n in 0..30_u64 {
        let event = Fresh {
            own: vec![format!("the light changed ({n})")],
            ..Fresh::default()
        };
        thoughts_in(
            &mut stream,
            &model,
            (700 + 10 * n, 2),
            &empty(),
            false,
            event,
        )
        .await;
    }
    thoughts_in(
        &mut stream,
        &model,
        (1_100, 3),
        &plain(),
        false,
        Fresh {
            events: vec!["arrived (t-1)".into()],
            begins: true,
            ..Fresh::default()
        },
    )
    .await;
    let asked = model.asked().split_off(before);
    assert!(asked.len() < 12, "{}", asked.len());
    assert!(stream.take_news().contains_key("gathered"));
    let told = |what: &str| asked.iter().filter(|ask| ask.words.contains(what)).count();
    for n in 0..60 {
        assert_eq!(told(&format!("({n}) they go on")), 1, "line {n}");
    }
    for n in 0..30 {
        assert_eq!(told(&format!("the light changed ({n})")), 1, "event {n}");
    }
    assert_eq!(told("not kept"), 0);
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

/// Somebody takes back their yes to be seen at what they do: a find that says it goes from the world's list, and what the thinking has taken over of it goes with it. Another stays.
#[tokio::test]
async fn a_find_that_the_world_takes_back_is_told_no_more() {
    let (model, mut stream) = waits("another person; again in 600").await;
    let find = |n: u64, what: &str| json!({"n": n, "kind": "found", "at_us": n * 1_000_000, "since_us": 1_000_000, "found": {"what": what, "thing": true}});
    let (drinks, cup) = (find(60, "they drink"), find(70, "gone, the cup"));
    for happened in [
        json!({"n": 70, "entries": [drinks, cup]}),
        json!({"n": 71, "entries": [cup], "taken_back": [60]}),
    ] {
        let mut fresh = Fresh::default();
        for told in stream.takes_from_the_list(&json!({"happened": happened})) {
            fresh.saw(&crate::describe::New::listed(&told).unwrap());
        }
        thoughts_in(&mut stream, &model, (80, 5), &plain(), false, fresh).await;
    }
    let bang = Fresh {
        events: vec!["arrived (t-1)".into()],
        begins: true,
        ..Fresh::default()
    };
    thoughts_in(&mut stream, &model, (120, 5), &plain(), false, bang).await;
    let asked = model.asked();
    let told = &asked.last().unwrap().words;
    let all = json!(asked.last().unwrap().messages).to_string();
    assert!(all.contains("gone, the cup"), "{told}");
    assert!(!all.contains("they drink"), "{told}");
}

/// Thoughts answered by `record`, and the question for one small thing by `small`; it keeps what each was asked.
struct Lives {
    record: std::sync::Mutex<String>,
    small: std::sync::Mutex<&'static str>,
    thoughts: std::sync::Mutex<usize>,
    asked: std::sync::Mutex<Vec<String>>,
}

impl Model for Lives {
    fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
        let page = ask.messages[0]["content"].as_str().unwrap_or_default();
        let answer = if page.contains("Are they still at what they were at before?") {
            self.asked.lock().unwrap().push(page.to_owned());
            (*self.small.lock().unwrap()).to_owned()
        } else if page.contains("Small things you can do by yourself") {
            let moment = ask.messages[1]["content"].as_str().unwrap_or_default();
            self.asked.lock().unwrap().push(moment.to_owned());
            (*self.small.lock().unwrap()).to_owned()
        } else {
            *self.thoughts.lock().unwrap() += 1;
            self.record.lock().unwrap().clone()
        };
        let (tx, rx) = tokio::sync::mpsc::channel(4);
        tokio::spawn(async move {
            if answer == "refused" {
                let _ = tx.send(Piece::Failed("status 503".to_owned())).await;
                return;
            }
            let _ = tx.send(Piece::Text(answer)).await;
            let _ = tx.send(Piece::Done).await;
        });
        rx
    }
}

/// A question that got no answer isn't asked again at each turn of the loop, as that would be some ten a second from each lamp just while the service is in trouble: it waits until the same model has answered a look.
#[tokio::test]
async fn whether_they_are_still_at_it_is_not_asked_again_of_a_model_that_refuses() {
    let model = std::sync::Arc::new(Lives {
        record: std::sync::Mutex::new(
            RECORD.replace("actions:", "waits for: the air; again in 600\nactions:"),
        ),
        small: std::sync::Mutex::new("refused"),
        thoughts: std::sync::Mutex::new(0),
        asked: std::sync::Mutex::new(Vec::new()),
    });
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    let works = desk(json!({"voices_recent": 0}));
    let does = |what: &str, at_s: u64| Fresh {
        doing: vec![(at_s * 1_000_000, what.to_owned())],
        ..Default::default()
    };
    let answered = Fresh {
        look_answered: true,
        ..Default::default()
    };
    for (at_s, what, mut fresh, says, asked) in [
        (10, "the first thought", Fresh::default(), "refused", 0),
        (20, "the first line", does("types", 20), "refused", 0),
        (30, "refused", does("shuts the laptop", 30), "refused", 1),
        (40, "nothing new", Fresh::default(), "refused", 1),
        (50, "a look was answered", answered, "still", 2),
        (60, "and it is known", Fresh::default(), "still", 2),
    ] {
        *model.small.lock().unwrap() = says;
        for s in at_s..at_s + 5 {
            fresh.frames = vec![a_desk(s * 1_000_000, s as usize % 4, false)];
            for later in 0..4 {
                stream.poll(s * 1_000_000 + later, &works, std::mem::take(&mut fresh));
                tokio::time::sleep(Duration::from_millis(3)).await;
            }
        }
        assert_eq!(model.asked.lock().unwrap().len(), asked, "{at_s}, {what}");
    }
    let asked = model.asked.lock().unwrap();
    assert!(
        asked[1].contains("\nNow: shuts the laptop\n"),
        "{}",
        asked[1]
    );
}

/// Where what its eyes found waits for the next thought it does one small thing of its own, and no second one until a thought has ended since: our Qwen, asked, always does something, so it rests by when it is asked. A
/// thought that did something itself has had its one. None while somebody talks, waits for it or has gone, nor where it is shut.
#[tokio::test]
async fn it_does_one_small_thing_of_its_own_between_two_thoughts() {
    let still = RECORD.replace("actions:", "waits for: the air; again in 600\nactions:");
    let still = still
        .split("- body:")
        .next()
        .unwrap()
        .replace("actions:\n", "actions: none\n");
    let moves = still.replace("actions: none\n", "actions:\n- act: lean\n");
    let model = std::sync::Arc::new(Lives {
        record: std::sync::Mutex::new(still.clone()),
        small: std::sync::Mutex::new("look_lazily"),
        thoughts: std::sync::Mutex::new(0),
        asked: std::sync::Mutex::new(Vec::new()),
    });
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    let library = json!({"acts": [{"name": "lean", "digest": "0", "line": "Leans."}, {"name": "look_lazily", "digest": "0", "line": "Looks lazily."}, {"name": "small_stretch", "digest": "0", "line": "Stretches."}]});
    stream.has_small_acts(&serde_json::from_value(library).unwrap());
    let mut works = desk(json!({"voices_recent": 0}));
    works.head = Some((0, vec![]));
    let mut asks_it = desk(json!({"voices_recent": 0}));
    asks_it.asked = vec!["- keep still while I write".into()];
    let talks = desk(json!({"voices_recent": 1}));
    let shut = View {
        closed: true,
        ..desk(json!({"voices_recent": 0}))
    };
    let waits = View {
        conversation_open: true,
        ..desk(json!({"voices_recent": 0}))
    };
    let gone = View {
        nobody_here: true,
        people: 0,
        ..desk(json!({"voices_recent": 0, "people": [], "here": {"someone": false}}))
    };
    let looks = View {
        faced: true,
        ..desk(json!({"voices_recent": 0}))
    };
    let mut folded = desk(json!({"voices_recent": 0}));
    folded.now.posture = Some(pai_mind::now::Posture {
        stand: "folded".into(),
        ..Default::default()
    });
    let none = Fresh::default;
    let finds = |at_s: u64| a_look("holds a pen", at_s, false);
    let smiles = |at_s: u64| a_face_of(at_s, "smiles", false, &["v-1"]);
    for (at_s, what, view, fresh, record, small, thoughts, asked, acts) in [
        (
            10,
            "its first thought does nothing",
            &works,
            none(),
            &still,
            "look_lazily",
            1,
            0,
            0,
        ),
        (
            20,
            "nothing was found",
            &works,
            none(),
            &still,
            "look_lazily",
            0,
            0,
            0,
        ),
        (
            30,
            "a find that waits",
            &works,
            finds(30),
            &still,
            "stay_as_you_are",
            0,
            1,
            0,
        ),
        (
            40,
            "the next, as it had stayed as it was",
            &works,
            finds(40),
            &still,
            "look_lazily",
            0,
            1,
            1,
        ),
        (
            50,
            "it has done its one",
            &works,
            finds(50),
            &still,
            "small_stretch",
            0,
            0,
            0,
        ),
        (
            60,
            "a thought that does something",
            &works,
            smiles(60),
            &moves,
            "small_stretch",
            1,
            0,
            0,
        ),
        (
            70,
            "the thought's was its one",
            &works,
            finds(70),
            &still,
            "small_stretch",
            0,
            0,
            0,
        ),
        (
            80,
            "a thought that does nothing",
            &works,
            smiles(80),
            &still,
            "small_stretch",
            1,
            0,
            0,
        ),
        (
            90,
            "while somebody talks",
            &talks,
            finds(90),
            &still,
            "small_stretch",
            0,
            0,
            0,
        ),
        (
            100,
            "while its eyes are shut",
            &shut,
            finds(100),
            &still,
            "small_stretch",
            0,
            0,
            0,
        ),
        (
            110,
            "while somebody waits for it",
            &waits,
            finds(110),
            &still,
            "small_stretch",
            0,
            0,
            0,
        ),
        (
            120,
            "while somebody looks at it",
            &looks,
            finds(120),
            &still,
            "small_stretch",
            0,
            0,
            0,
        ),
        (
            130,
            "folded, as it would get up for it",
            &folded,
            finds(130),
            &still,
            "small_stretch",
            0,
            0,
            0,
        ),
        (
            140,
            "with nobody there",
            &gone,
            finds(140),
            &still,
            "small_stretch",
            0,
            0,
            0,
        ),
        (
            150,
            "what they ask of it begins a thought",
            &asks_it,
            none(),
            &still,
            "small_stretch",
            1,
            0,
            0,
        ),
        (
            160,
            "what they asked of it holds",
            &asks_it,
            finds(160),
            &still,
            "small_stretch",
            0,
            0,
            0,
        ),
    ] {
        *model.record.lock().unwrap() = record.clone();
        *model.small.lock().unwrap() = small;
        let before = (
            *model.thoughts.lock().unwrap(),
            model.asked.lock().unwrap().len(),
        );
        let (mut fresh, mut early) = (fresh, Vec::new());
        for s in at_s..at_s + 5 {
            let at_us = s * 1_000_000;
            fresh.frames = vec![a_desk(at_us, s as usize % 4, false)];
            for later in 0..4 {
                for out in stream.poll(at_us + later, view, std::mem::take(&mut fresh)) {
                    if let Out::Early(acts) = out {
                        early.extend(acts);
                    }
                }
                tokio::time::sleep(Duration::from_millis(3)).await;
            }
        }
        let now = (
            *model.thoughts.lock().unwrap(),
            model.asked.lock().unwrap().len(),
        );
        assert_eq!(
            (now.0 - before.0, now.1 - before.1, early.len()),
            (thoughts, asked, acts),
            "{at_s}, {what}: {:?}",
            stream.take_news()
        );
        for act in early {
            act.check().unwrap();
            assert!(stream.knows_its_head_is_away(), "{at_s}, {what}");
            assert_eq!(
                (act.action.kind, act.action.what.as_str()),
                (pai_msgs::ActionKind::Act, small)
            );
        }
    }
    let between = stream.take_in_between();
    assert_eq!((between.asked, between.did), (2, 1));
    assert_eq!(stream.take_in_between(), Default::default(), "counted once");
    let asked = model.asked.lock().unwrap();
    assert!(
        asked[0].starts_with("You feel: calm\n")
            && asked[0].contains("You have just seen: ")
            && asked[0].contains("holds a pen")
            && asked[0].contains("What you did in the last ten minutes: nothing"),
        "{}",
        asked[0]
    );
}

/// Whoever has left off what they were at is thought of at once, and whoever only sits otherwise waits for the next thought. Nobody asks amid a talk, nor of the first line of a visit, and a forget ends what was known.
#[tokio::test]
async fn who_has_left_off_begins_a_thought() {
    let record = RECORD.replace("actions:", "waits for: the air; again in 600\nactions:");
    let model = std::sync::Arc::new(Lives {
        record: std::sync::Mutex::new(record),
        small: std::sync::Mutex::new("still"),
        thoughts: std::sync::Mutex::new(0),
        asked: std::sync::Mutex::new(Vec::new()),
    });
    let mut stream = Stream::new(model.clone(), "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    let works = desk(json!({"voices_recent": 0}));
    let talks = desk(json!({"voices_recent": 1}));
    let speaks = View {
        conversation_open: true,
        ..desk(json!({"voices_recent": 0}))
    };
    let gone = View {
        nobody_here: true,
        people: 0,
        ..desk(json!({"voices_recent": 0, "people": [], "here": {"someone": false}}))
    };
    let does = |what: &str, at_s: u64| Fresh {
        doing: vec![(at_s * 1_000_000, what.to_owned())],
        ..Default::default()
    };
    for (at_s, view, what, says, thoughts, asked) in [
        (10, &works, "", "stopped", 1, 0),
        (20, &works, "types", "stopped", 0, 0),
        (30, &works, "types, looks down", "still", 0, 1),
        (40, &works, "types", "stopped", 0, 0),
        (50, &works, "shuts the laptop", "stopped", 1, 1),
        (60, &works, "gets up", "what?", 0, 1),
        // A thought is under way as they leave off: it is asked about behind it.
        (66, &speaks, "shuts the lid", "stopped", 0, 0),
        (72, &works, "", "stopped", 1, 1),
        (78, &talks, "puts on a coat", "stopped", 0, 0),
        (84, &gone, "", "stopped", 0, 0),
        (90, &works, "reads", "stopped", 0, 0),
    ] {
        *model.small.lock().unwrap() = says;
        let before = (
            *model.thoughts.lock().unwrap(),
            model.asked.lock().unwrap().len(),
        );
        let mut fresh = match what {
            "" => Fresh::default(),
            what => does(what, at_s),
        };
        for s in at_s..at_s + 5 {
            fresh.frames = vec![a_desk(s * 1_000_000, s as usize % 4, false)];
            for later in 0..4 {
                stream.poll(s * 1_000_000 + later, view, std::mem::take(&mut fresh));
                tokio::time::sleep(Duration::from_millis(3)).await;
            }
        }
        let now = (
            *model.thoughts.lock().unwrap(),
            model.asked.lock().unwrap().len(),
        );
        assert_eq!(
            (now.0 - before.0, now.1 - before.1),
            (thoughts, asked),
            "{at_s}, {what}: {:?}",
            stream.take_news()
        );
    }
    let asked = model.asked.lock().unwrap();
    assert!(
        asked[1].contains(": types\n") && asked[1].contains("\nNow: shuts the laptop\n"),
        "{}",
        asked[1]
    );
    let between = stream.take_in_between();
    assert_eq!((between.still_asked, between.stopped), (4, 2));
}
