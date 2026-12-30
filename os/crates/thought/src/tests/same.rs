//! A thought is shown a picture only when it is another one than the one its last words on what it sees are of (the product owner, 30 December, #13196): any
//! picture has the model's service read the whole text anew. What that may never cost: a thing that moves or is held up to it, what a thought that was cut
//! never got to say, who has come since, and what somebody asks.
use super::*;

const SAME: &str = "Your camera shows the same now as";

fn pictures(ask: &pai_mind::model::Asked) -> usize {
    json!(ask.messages)
        .to_string()
        .matches("image_url\":{")
        .count()
}

/// Something is felt: that begins a thought, whatever the camera shows.
fn touched() -> Fresh {
    Fresh {
        events: vec!["touch (head)".into()],
        cause_id: Some("t-1".into()),
        begins: true,
        ..Fresh::default()
    }
}

/// A stream that has thought once, at 10 s, and was shown an empty desk.
async fn has_looked(turns: Vec<Turn>) -> (std::sync::Arc<Scripted>, Stream) {
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    let first = thoughts_in(
        &mut stream,
        &model,
        (10, 5),
        &awake(),
        false,
        Fresh::default(),
    )
    .await;
    assert_eq!(first, 1);
    assert_eq!(pictures(&model.asked()[0]), 1);
    (model, stream)
}

#[tokio::test]
async fn a_picture_goes_out_only_when_it_is_another_one() {
    let (model, mut stream) = has_looked(vec![Turn::says(&[RECORD]); 100]).await;
    let view = awake();
    let known = View {
        world: json!({"people": [{"track": "t-1", "person": "p-ana", "face": {"n": 4}}]}),
        ..awake()
    };
    let in_need = View {
        in_need_us: Some(1),
        ..awake()
    };
    for (at_s, what, view, cup, shown) in [
        (30, "touched", &view, false, false),
        (50, "touched once more", &view, false, false),
        (70, "a cup is there", &view, true, true),
        (90, "touched beside it", &view, true, false),
        (
            150,
            "somebody is there whom it hasn't looked at",
            &known,
            true,
            true,
        ),
        (170, "they are there still", &known, true, false),
        (190, "the cup is gone", &known, false, true),
        (210, "somebody in need", &in_need, false, true),
    ] {
        let before = model.asked().len();
        let one = thoughts_in(&mut stream, &model, (at_s, 1), view, cup, touched()).await;
        assert!(one >= 1, "{what}");
        let asked = model.asked();
        let ask = &asked[before];
        assert_eq!(pictures(ask) > 0, shown, "{what}: {}", ask.words);
        assert_eq!(ask.words.contains(SAME), !shown, "{what}: {}", ask.words);
        assert!(ask.words.contains("What you saw"), "{what}: {}", ask.words);
        // What the cup itself begins is over by then.
        thoughts_in(
            &mut stream,
            &model,
            (at_s + 1, 15),
            view,
            cup,
            Fresh::default(),
        )
        .await;
    }
}

/// A thing in a hand never lies still, and is too little for another picture at once: whichever thought comes sees it all the same.
#[tokio::test]
async fn what_moves_is_shown() {
    let (model, mut stream) = has_looked(vec![Turn::says(&[RECORD]); 20]).await;
    for at_s in 30..40 {
        let fresh = Fresh {
            frames: vec![a_desk(at_s * 1_000_000, 0, at_s % 2 == 0)],
            ..if at_s == 38 {
                touched()
            } else {
                Fresh::default()
            }
        };
        stream.poll(at_s * 1_000_000, &awake(), fresh);
        let_pass(8).await;
    }
    let asked = model.asked();
    assert_eq!(
        (asked.len(), pictures(&asked[1]) > 0),
        (2, true),
        "{}",
        asked[1].words
    );
}

/// The second look has found a thing the cells don't tell: the thought that begins by it sees for itself.
#[tokio::test]
async fn what_the_second_look_found_is_shown() {
    let (model, mut stream) = has_looked(vec![Turn::says(&[RECORD]); 20]).await;
    let found = Fresh {
        finds: true,
        ..Fresh::default()
    };
    thoughts_in(&mut stream, &model, (30, 3), &awake(), false, found).await;
    let asked = model.asked();
    assert!(asked.len() >= 2, "it begins none");
    assert!(pictures(&asked[1]) > 0, "{}", asked[1].words);
}

/// A cup is put down, a thought begins by it, and is let go for what somebody says to the lamp. That one goes by the words of before, and the cup is new still.
#[tokio::test]
async fn what_a_thought_that_was_cut_was_shown_is_shown_again() {
    let mut turns = vec![Turn::says(&[RECORD]); 20];
    turns[1] = Turn::says(&["seeing: a", " cup"]).every(Duration::from_secs(5));
    let (model, mut stream) = has_looked(turns).await;
    let mut at_s = 20;
    while model.asked().len() < 2 {
        thoughts_in(
            &mut stream,
            &model,
            (at_s, 1),
            &awake(),
            true,
            Fresh::default(),
        )
        .await;
        at_s += 1;
        assert!(at_s < 40, "the cup begins none");
    }
    assert!(pictures(&model.asked()[1]) > 0);
    let said = Fresh {
        called: by_name("l-1").called,
        named: by_name("l-1").named,
        ..heard_words("l-1", "how are you?")
    };
    let cut = stream.poll(at_s * 1_000_000, &awake(), said);
    assert!(cut.iter().any(|out| matches!(out, Out::Cut(_))), "{cut:?}");
    thoughts_in(
        &mut stream,
        &model,
        (at_s + 1, 15),
        &awake(),
        true,
        Fresh::default(),
    )
    .await;
    let asked = model.asked();
    let cups = asked[2..].iter().filter(|ask| pictures(ask) > 0).count();
    assert!(
        cups >= 1,
        "{:?}",
        asked.iter().map(pictures).collect::<Vec<_>>()
    );
    assert!(
        !asked[2..].iter().any(|ask| ask.words.contains(SAME)),
        "it told of the desk without the cup"
    );
}

/// Minutes after the last look they hold something up to it and ask what it is: it goes by no words of before.
#[tokio::test]
async fn what_they_hold_up_as_they_ask_is_shown() {
    let (model, mut stream) = has_looked(vec![Turn::says(&[RECORD]); 20]).await;
    thoughts_in(&mut stream, &model, (60, 5), &awake(), false, touched()).await;
    let said = Fresh {
        frames: vec![a_desk(90_000_000, 0, true)],
        called: by_name("l-1").called,
        named: by_name("l-1").named,
        ..heard_words("l-1", "what's this?")
    };
    let before = model.asked().len();
    stream.poll(90_000_000, &awake(), said);
    let_pass(8).await;
    let asked = model.asked();
    assert!(pictures(&asked[before]) > 0, "{}", asked[before].words);
}

/// It turns to another thing in a thought that was shown no picture: where that is is asked of the newest one, and of none once the camera is shut.
#[tokio::test]
async fn a_thing_named_without_a_picture_is_looked_for() {
    let on = |thing: &str| {
        RECORD.replace(
            "actions:",
            &format!("attending: thing, the {thing}\nactions:"),
        )
    };
    for shut in [false, true] {
        let model = std::sync::Arc::new(Finds {
            records: Mutex::new(VecDeque::from([on("mug"), on("clock"), on("clock")])),
            places: Mutex::new(VecDeque::from([r#"{"x": 400, "y": 500}"#; 4])),
            where_is: Mutex::default(),
        });
        let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
        for at_s in 10..34 {
            let mut fresh = Fresh::default();
            if at_s == 30 {
                fresh = Fresh {
                    new: true,
                    ..touched()
                };
            }
            if !(shut && at_s > 30) {
                fresh.frames = vec![a_desk(at_s * 1_000_000, 0, false)];
            }
            stream.poll(at_s * 1_000_000, &awake(), fresh);
            if shut && at_s == 30 {
                assert!(stream.stepping() && stream.eyes_closed().is_none());
            }
            let_pass(8).await;
        }
        let asked = model.where_is.lock().unwrap();
        let clock = asked.iter().any(|one| one.contains("the clock"));
        assert_eq!(clock, !shut, "{} asked", asked.len());
    }
}
