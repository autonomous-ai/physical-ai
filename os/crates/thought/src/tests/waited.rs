//! When it asks its model: to understand something new, or to decide about something it was waiting for (the product owner, 30 December, #13196). The page is in
//! `os/docs/when-it-thinks.md`; the cases are Radio's and those of whoever found one.
use super::*;
use crate::stream::Did;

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
    let facing =
        desk(json!({"people": [{"track": "t-1", "visit": {"id": "v-1"}, "facing": true}]}));
    let another =
        desk(json!({"people": [{"track": "t-2", "visit": {"id": "v-2"}, "facing": true}]}));
    let looked = Fresh {
        finds: true,
        looked: vec![(1, "new: a red cup".into())],
        ..Fresh::default()
    };
    let over = Fresh {
        own: vec!["conversation_over".into()],
        begins: true,
        ..Fresh::default()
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
        ("somebody else turns to it", &another, Fresh::default(), 1),
        ("a look has found a thing", &plain(), looked, 1),
        ("a talk is over", &plain(), over, 1),
        ("a timer rings", &due, Fresh::default(), 1),
        ("they have stopped it", &plain(), Fresh::default(), 0),
        ("something is asked of it", &asked, Fresh::default(), 1),
        (
            "what it had asked for failed",
            &asked,
            an_end("run-3-0", "failed, stuck, your ask"),
            1,
        ),
    ] {
        let began = thoughts_in(&mut stream, &model, (at_s, 20), view, false, fresh).await;
        assert_eq!(began, thoughts, "{what}: {:?}", stream.take_news());
        stream.take_news();
        at_s += 20;
    }
}

/// Stroked for half a minute is one touch, thought about once the hand is off it (Touch, 30 December).
#[tokio::test]
async fn a_touch_is_thought_about_once_it_is_over() {
    let (model, mut stream) = waits("nothing").await;
    let on = desk(json!({"signals": {"head": {"hand": true}}}));
    let touched = || Fresh {
        own: vec!["touch (head)".into()],
        touched: true,
        ..Fresh::default()
    };
    for at_s in 20..50 {
        assert_eq!(
            thoughts_in(&mut stream, &model, (at_s, 1), &on, false, touched()).await,
            0,
            "{at_s}"
        );
    }
    assert_eq!(
        thoughts_in(
            &mut stream,
            &model,
            (50, 20),
            &plain(),
            false,
            Fresh::default()
        )
        .await,
        1
    );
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

/// Others have talked, and it waits for them to stop: once nobody has said a word for a while.
#[tokio::test]
async fn it_waits_for_their_talk_or_their_call_to_stop() {
    use pai_msgs::SaidTo::{Person, Phone};
    for (line, to, begins) in [
        ("their talk", Person, 1),
        ("their call", Phone, 1),
        ("their call", Person, 0),
    ] {
        let (model, mut stream) = waits(line).await;
        let mut began = 0;
        for at_s in (20..41).step_by(3) {
            let at_us = at_s * 1_000_000;
            let fresh = Fresh {
                said_to: vec![(format!("line-{at_us}"), to)],
                ..judged(at_us, "and then she said")
            };
            began += thoughts_in(&mut stream, &model, (at_s, 3), &plain(), false, fresh).await;
        }
        assert_eq!(began, 0, "{line}: they talk still");
        assert_eq!(
            thoughts_in(
                &mut stream,
                &model,
                (41, 30),
                &plain(),
                false,
                Fresh::default()
            )
            .await,
            begins,
            "{line} {to:?}"
        );
    }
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

/// A remark found no room and is kept: it goes out by itself once nobody has spoken for longer, with no thought between, and is not tried again and again in one long silence.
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
    assert!((3..=9).contains(&at.len()), "{at:?}");
    assert!(
        at.windows(3).all(|at| at[2] - at[1] >= at[1] - at[0]),
        "each longer than the last: {at:?}"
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
