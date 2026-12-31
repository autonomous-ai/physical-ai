//! Where a thing is, is asked once of each picture (#13196, 30 Dec): its answer counts for every later one that shows the same there, and is told
//! with that one's time, as the body knows for eight seconds only where the head pointed.
use super::*;

/// What the camera shows: a mug on the desk, somebody beside it who moves, a hand over the mug; how many lines lower than at first, as the
/// lamp breathes; and how far the head has turned.
#[derive(Clone, Copy)]
struct Shows {
    mug: bool,
    somebody: usize,
    hand: bool,
    down: usize,
    yaw: f64,
    /// How far the arm has gone up or down.
    elbow: f64,
}

const DESK: Shows = Shows {
    mug: true,
    somebody: 100,
    hand: false,
    down: 0,
    yaw: 0.0,
    elbow: 0.0,
};

fn picture(at_us: u64, shows: Shows) -> Frame {
    let grey: Vec<u8> = (0..160 * 120)
        .map(|at| match (at % 160, at / 160 + shows.down) {
            (10..=44, 80..=117) if shows.hand => 70,
            (20..=34, 90..=107) if shows.mug => 235,
            (x, 20..=100) if (shows.somebody..shows.somebody + 30).contains(&x) => 30,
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
        pose: Some(pai_msgs::head_settle::Pose {
            base_yaw: shows.yaw,
            shoulder: 0.0,
            elbow: shows.elbow,
            head_roll: 0.0,
            head_pitch: 0.0,
        }),
    }
}

/// A stream that names the mug at each thought, or `other` at the last of `thoughts`, and what it is told of where that is.
fn finds(places: &[&'static str], names: &[&str]) -> (std::sync::Arc<Finds>, Stream) {
    let record =
        |name: &&str| RECORD.replace("actions:", &format!("attending: thing, {name}\nactions:"));
    let model = std::sync::Arc::new(Finds {
        records: Mutex::new(names.iter().map(record).collect()),
        places: Mutex::new(places.iter().copied().collect()),
        where_is: Mutex::default(),
    });
    let stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    (model, stream)
}

/// A thought at `at_s` with that picture: how often it was asked where the thing is until then, and what is told of it, in thousandths and by
/// the second of its picture.
async fn thinks(
    model: &Finds,
    stream: &mut Stream,
    at_s: u64,
    shows: Shows,
    view: &View,
) -> (usize, Option<(u32, u32, u64)>) {
    let at_us = at_s * 1_000_000;
    let mut fresh = Fresh {
        events: vec!["arrived (track-1)".into()],
        frames: vec![picture(at_us, shows)],
        ..Fresh::default()
    };
    for later in 0..5 {
        stream.poll(at_us + later * 100_000, view, std::mem::take(&mut fresh));
        let_pass(10).await;
    }
    let told = stream.attends().and_then(|on| {
        on.check().unwrap();
        let part = |at: f32| (at * 1_000.0).round() as u32;
        Some((part(on.at?.x), part(on.at?.y), on.seen_at_us? / 1_000_000))
    });
    (model.where_is.lock().unwrap().len(), told)
}

const THERE: &str = r#"{"x": 169, "y": 820}"#;
const ELSEWHERE: &str = r#"{"x": 600, "y": 820}"#;
const NOT_THERE: &str = r#"{"x": null, "y": null}"#;

/// The lamp breathes and somebody moves beside the mug: it isn't asked again, and the place goes on to the newer picture, a little higher where
/// the camera is a little lower. A hand over it, or that it is gone, is asked about, and so is any place once the head has turned.
#[tokio::test]
async fn a_thing_is_asked_for_again_only_once_something_is_different_where_it_lies() {
    for (what, then, asks, told) in [
        ("the same", DESK, false, (169, 820, 20)),
        ("a breath", Shows { down: 6, ..DESK }, false, (169, 770, 20)),
        (
            "somebody moves",
            Shows {
                somebody: 120,
                ..DESK
            },
            false,
            (169, 820, 20),
        ),
        ("a hand", Shows { hand: true, ..DESK }, true, (600, 820, 20)),
        (
            "it is gone",
            Shows { mug: false, ..DESK },
            true,
            (600, 820, 20),
        ),
        (
            "the head has turned",
            Shows { yaw: 0.2, ..DESK },
            true,
            (600, 820, 20),
        ),
    ] {
        let (model, mut stream) = finds(&[THERE, ELSEWHERE], &["the mug", "the mug"]);
        let first = thinks(&model, &mut stream, 10, DESK, &awake()).await;
        assert_eq!(first, (1, Some((169, 820, 10))), "{what}");
        let then = thinks(&model, &mut stream, 20, then, &awake()).await;
        assert_eq!(then, (1 + usize::from(asks), Some(told)), "{what}");
    }
}

/// Its looks say what has moved, and are asked of the same pictures: then a hand, a light or the head's own turn asks nothing more, and the place is told anew by what the look and the joints say. It is asked once
/// for each time a look has something moved, and where the arm has carried the camera elsewhere.
#[tokio::test]
async fn it_is_asked_for_again_only_once_a_look_has_something_moved() {
    let hand = Shows { hand: true, ..DESK };
    let gone = Shows { mug: false, ..DESK };
    let turned = Shows { yaw: 0.2, ..DESK };
    let lower = Shows { elbow: 0.2, ..DESK };
    // Between two thoughts a look at that picture says whether something moved, or none is there.
    for (what, shows, look, asks, told) in [
        ("a hand, and no look yet", hand, None, false, (169, 820, 10)),
        (
            "a hand, and nothing moved",
            hand,
            Some(false),
            false,
            (169, 820, 30),
        ),
        ("it is gone", gone, Some(true), true, (600, 820, 30)),
        // Something else did: at its own place nothing is different.
        (
            "the same, and something moved",
            DESK,
            Some(true),
            false,
            (169, 820, 30),
        ),
        ("the head has turned", turned, None, true, (600, 820, 20)),
        ("the arm has gone up", lower, None, true, (600, 820, 20)),
    ] {
        let (model, stream) = finds(&[THERE, ELSEWHERE], &["the mug"; 3]);
        let mut stream = stream.told_by_looks_what_moved();
        let first = thinks(&model, &mut stream, 10, DESK, &awake()).await;
        assert_eq!(first, (1, Some((169, 820, 10))), "{what}");
        thinks(&model, &mut stream, 20, shows, &awake()).await;
        if let Some(moved) = look {
            let its = picture(20_000_000, shows);
            let look = crate::find::LookedOver {
                at_us: its.at_us,
                pose: its.pose,
                grey: crate::another::Grey::of(&its.jpeg),
                who: crate::stream::Who::default(),
                somebody: false,
                moved,
            };
            let fresh = Fresh {
                looked_over: vec![look],
                ..Fresh::default()
            };
            stream.poll(21_000_000, &awake(), fresh);
        }
        let then = thinks(&model, &mut stream, 30, shows, &awake()).await;
        let seen_s = if told.2 == 20 { 30 } else { told.2 };
        assert_eq!(
            then,
            (1 + usize::from(asks), Some((told.0, told.1, seen_s))),
            "{what}"
        );
        // Asked once for that, and not again for the same.
        let again = thinks(&model, &mut stream, 40, shows, &awake()).await;
        assert_eq!(again.0, then.0, "{what}");
    }
}

/// A hand lay there as it was asked for, and is gone before any look: of the room as it was no look is asked, so the thing is asked for once more, and then its place goes on with the pictures. And where it is still seen as it was, that
/// asks nothing.
#[tokio::test]
async fn a_hand_that_lay_there_only_as_it_was_asked_for_leaves_no_old_place() {
    let hand = Shows { hand: true, ..DESK };
    for (first, asks) in [(hand, 2), (DESK, 1)] {
        let (model, stream) = finds(&[THERE, THERE], &["the mug"; 3]);
        let mut stream = stream.told_by_looks_what_moved();
        thinks(&model, &mut stream, 10, first, &awake()).await;
        let look = crate::find::LookedOver {
            at_us: 20_000_000,
            pose: picture(20_000_000, DESK).pose,
            grey: None,
            who: crate::stream::Who::default(),
            somebody: false,
            moved: true,
        };
        let fresh = Fresh {
            looked_over: vec![look],
            ..Fresh::default()
        };
        stream.poll(20_000_000, &awake(), fresh);
        for at_s in [30, 40] {
            let got = thinks(&model, &mut stream, at_s, DESK, &awake()).await;
            assert_eq!(got, (asks, Some((169, 820, at_s))));
        }
    }
}

/// While somebody talks with it, or it lies folded, its head goes to no thing, and nobody asks where one is. As soon as it is free that is asked, though no thought begins.
#[tokio::test]
async fn where_a_thing_is_waits_till_the_head_could_go_there() {
    let folded = View {
        now: pai_mind::now::Now::of(&json!({"self": {"posture": {"stand": "folded"}}})),
        ..awake()
    };
    let talks = View {
        conversation_open: true,
        ..awake()
    };
    for (what, view) in [("a talk", talks), ("folded", folded)] {
        let (model, stream) = finds(&[THERE], &["the mug"]);
        let mut stream = stream.told_by_looks_what_moved();
        assert_eq!(
            thinks(&model, &mut stream, 10, DESK, &view).await,
            (0, None),
            "{what}"
        );
        for at_s in [12, 14] {
            let fresh = Fresh {
                frames: vec![picture(at_s * 1_000_000, DESK)],
                ..Fresh::default()
            };
            stream.poll(at_s * 1_000_000, &awake(), fresh);
            let_pass(30).await;
            stream.poll(at_s * 1_000_000 + 100_000, &awake(), Fresh::default());
        }
        assert_eq!(model.where_is.lock().unwrap().len(), 1, "{what}");
        assert!(stream.attends().unwrap().at.is_some(), "{what}");
    }
}

/// Whoever comes nearer is no reason to ask until they are where it lies.
#[tokio::test]
async fn somebody_who_comes_nearer_is_asked_about_once_they_are_where_it_lies() {
    let (model, mut stream) = finds(&[THERE; 9], &["the mug"; 9]);
    let mut asked = Vec::new();
    for n in 0..5 {
        // They come nearer with each thought, and lean over it with the last.
        let shows = Shows {
            somebody: 100 - 17 * n as usize,
            ..DESK
        };
        asked.push(
            thinks(&model, &mut stream, 10 * (n + 1), shows, &awake())
                .await
                .0,
        );
    }
    assert_eq!((asked[0], asked[1]), (1, 1), "{asked:?}");
    assert!(
        asked[4] > 1,
        "somebody has come to where it lies: {asked:?}"
    );
}

/// That it isn't in the picture is an answer about that picture; that nothing came, or nothing that can be read, is none. What was known
/// before stays, with its own picture's time.
#[tokio::test]
async fn no_answer_is_asked_for_again_and_not_there_is_an_answer() {
    for (what, answer, asks) in [
        ("not there", NOT_THERE, 2),
        ("not to be read", "on the left", 3),
    ] {
        let (model, mut stream) = finds(&[THERE, answer, ELSEWHERE], &["the mug"; 3]);
        thinks(&model, &mut stream, 10, DESK, &awake()).await;
        let gone = Shows { mug: false, ..DESK };
        let (_, told) = thinks(&model, &mut stream, 20, gone, &awake()).await;
        assert_eq!(told, Some((169, 820, 10)), "{what}");
        let (asked, _) = thinks(&model, &mut stream, 30, gone, &awake()).await;
        assert_eq!(asked, asks, "{what}");
    }
}

/// Another name may be another thing: it is looked for in the same picture. And whoever was in the picture has gone: that goes with them.
#[tokio::test]
async fn another_name_or_somebody_gone_is_asked_about_anew() {
    // Only a thought that is asked what it wants names anything else.
    let (model, mut stream) = finds(&[THERE, ELSEWHERE], &["the mug", "the parcel"]);
    thinks(&model, &mut stream, 10, DESK, &a_hand_on_it()).await;
    let got = thinks(&model, &mut stream, 20, DESK, &a_hand_on_it()).await;
    assert_eq!(got, (2, Some((600, 820, 20))));
    let there = |who: serde_json::Value| View {
        world: json!({ "people": who }),
        ..awake()
    };
    let anna = there(json!([{"face": {"n": 4}}]));
    let ben = there(json!([{"face": {"n": 5}}]));
    for (then, asks) in [(&anna, 1), (&ben, 2)] {
        let (model, mut stream) = finds(&[THERE, THERE], &["the mug"; 2]);
        thinks(&model, &mut stream, 10, DESK, &anna).await;
        assert_eq!(thinks(&model, &mut stream, 20, DESK, then).await.0, asks);
    }
}

/// It is held against the picture it was asked in, not the last thought's: what grows dark so slowly that no two thoughts differ adds up. Without
/// the new way it is asked behind each thought, as ever.
#[tokio::test]
async fn what_changes_slowly_where_it_lies_is_asked_about_at_last() {
    let dusk = |at_us: u64, by: u8| {
        let grey: Vec<u8> = (0..160 * 120)
            .map(|at| match (at % 160, at / 160) {
                (20..=34, 90..=107) => 235 - by,
                (_, 0..=75) => 200 - by,
                _ => 120 - by,
            })
            .collect();
        let mut frame = picture(at_us, DESK);
        frame.jpeg.clear();
        jpeg_encoder::Encoder::new(&mut frame.jpeg, 95)
            .encode(&grey, 160, 120, jpeg_encoder::ColorType::Luma)
            .unwrap();
        frame
    };
    for only_new in [true, false] {
        let (model, stream) = finds(&[THERE; 9], &["the mug"; 9]);
        let mut stream = match only_new {
            true => stream,
            false => Stream::new(model.clone(), "opening".into()),
        };
        for n in 0..6 {
            let at_us = (n + 1) * 10_000_000;
            let mut fresh = Fresh {
                events: vec!["arrived (track-1)".into()],
                frames: vec![dusk(at_us, 3 * n as u8)],
                ..Fresh::default()
            };
            for later in 0..5 {
                stream.poll(
                    at_us + later * 100_000,
                    &awake(),
                    std::mem::take(&mut fresh),
                );
                let_pass(10).await;
            }
        }
        let asked = model.where_is.lock().unwrap().len();
        assert_eq!((2..=3).contains(&asked), only_new, "{only_new}: {asked}");
    }
}

/// Nothing but pictures, one a second: no thought begins.
async fn looks(stream: &mut Stream, seconds: std::ops::Range<u64>, shows: Shows) {
    for at_s in seconds {
        let fresh = Fresh {
            frames: vec![picture(at_s * 1_000_000, shows)],
            ..Fresh::default()
        };
        stream.poll(at_s * 1_000_000, &awake(), fresh);
        let_pass(3).await;
    }
}

/// A question that brought nothing is asked again also where nothing else happens (Look-up), and one that never brings anything not without end.
#[tokio::test]
async fn no_answer_is_asked_for_again_in_a_still_room() {
    for (places, least, most) in [
        (vec!["on the left", THERE], 2, 2),
        (vec!["on the left"; 40], 4, 8),
    ] {
        let found = places.len() == 2;
        let (model, mut stream) = finds(&places, &["the mug"; 9]);
        let first = thinks(&model, &mut stream, 10, DESK, &awake()).await;
        assert_eq!(first, (1, None));
        looks(&mut stream, 11..130, DESK).await;
        let asked = model.where_is.lock().unwrap().len();
        assert!((least..=most).contains(&asked), "{asked}");
        assert_eq!(stream.attends().is_some_and(|on| on.at.is_some()), found);
        assert_eq!(model.records.lock().unwrap().len(), 8, "one thought");
    }
}

/// The room is still and no thought begins: the place is told anew with each second's picture, and nobody is asked (Brain Loop). Of a head
/// that has turned away from it the last time it was seen there stands, and it goes on once it is back.
#[tokio::test]
async fn a_thing_is_kept_in_sight_without_a_thought() {
    let (model, mut stream) = finds(&[THERE, ELSEWHERE], &["the mug"; 1]);
    thinks(&model, &mut stream, 10, DESK, &awake()).await;
    looks(&mut stream, 11..31, DESK).await;
    assert_eq!(told(&stream), (Some(169), 30));
    looks(&mut stream, 31..41, Shows { yaw: 0.8, ..DESK }).await;
    assert_eq!(told(&stream), (Some(169), 30));
    looks(&mut stream, 41..44, DESK).await;
    assert_eq!(told(&stream), (Some(169), 43));
    assert_eq!(model.where_is.lock().unwrap().len(), 1);
}

/// Where it is told to be, in thousandths from the left, and by the second of which picture.
fn told(stream: &Stream) -> (Option<u32>, u64) {
    let on = stream.attends().unwrap();
    let x = on.at.map(|at| (at.x * 1_000.0).round() as u32);
    (x, on.seen_at_us.unwrap_or_default() / 1_000_000)
}

/// A hand goes over the mug and stays: it is looked for once nothing moves any more, by itself, and not again and again.
#[tokio::test]
async fn what_is_different_where_it_lies_is_asked_about_without_a_thought() {
    let (model, mut stream) = finds(&[THERE, ELSEWHERE], &["the mug"; 1]);
    thinks(&model, &mut stream, 10, DESK, &awake()).await;
    // Somebody moves there all the time: it isn't asked, and the last time it was seen stands.
    for at_s in 11..21 {
        let moves = Shows {
            somebody: 10 + 12 * (at_s as usize % 3),
            ..DESK
        };
        looks(&mut stream, at_s..at_s + 1, moves).await;
    }
    assert_eq!(
        (model.where_is.lock().unwrap().len(), told(&stream)),
        (1, (Some(169), 10))
    );
    let hand = Shows { hand: true, ..DESK };
    looks(&mut stream, 21..60, hand).await;
    assert_eq!(
        (model.where_is.lock().unwrap().len(), told(&stream)),
        (2, (Some(600), 59))
    );
}

/// A thought that was shown no picture names the mug: it is looked for in the next one, though no thought follows.
#[tokio::test]
async fn a_thing_named_without_a_picture_is_looked_for() {
    let (model, mut stream) = finds(&[THERE], &["the mug"; 1]);
    let mut fresh = Fresh {
        events: vec!["arrived (track-1)".into()],
        ..Fresh::default()
    };
    for later in 0..5 {
        stream.poll(
            10_000_000 + later * 100_000,
            &awake(),
            std::mem::take(&mut fresh),
        );
        let_pass(10).await;
    }
    assert_eq!(
        (model.where_is.lock().unwrap().len(), told(&stream)),
        (0, (None, 0))
    );
    looks(&mut stream, 11..20, DESK).await;
    assert_eq!(
        (model.where_is.lock().unwrap().len(), told(&stream)),
        (1, (Some(169), 19))
    );
}

/// A picture that can't be told from another one, as it can't be read, is no reason to ask each second: it waits longer each time (Look-up).
#[tokio::test]
async fn with_nothing_to_hold_it_against_it_is_asked_seldom() {
    let (model, mut stream) = finds(&[THERE; 200], &["the mug"; 1]);
    let mut fresh = Fresh {
        events: vec!["arrived (track-1)".into()],
        ..Fresh::default()
    };
    for at_s in 10..130 {
        let mut frame = picture(at_s * 1_000_000, DESK);
        frame.jpeg = format!("no jpeg {at_s}").into_bytes();
        fresh.frames = vec![frame];
        stream.poll(at_s * 1_000_000, &awake(), std::mem::take(&mut fresh));
        let_pass(3).await;
    }
    let asked = model.where_is.lock().unwrap().len();
    assert!((3..=9).contains(&asked), "{asked}");
}
