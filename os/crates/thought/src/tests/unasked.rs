//! What it said today without being asked is told with each thought once the page of the day has taken it out of the list of what has happened: as it was heard, and nowhere twice.
use super::*;
use crate::stream::Said;

const S: u64 = 1_000_000;
const HEAD: &str = "What you have said by yourself today, each with its time:\n";
const DISK: &str = "My disk is nearly full.";

fn at_ten(day: usize) -> View {
    View {
        clock: Some((10 * 60 + 5, day)),
        ..awake()
    }
}

fn own(at_s: u64, text: &str) -> Said {
    Said {
        answers: None,
        at_us: at_s * S,
        text: text.into(),
        cut: false,
        heard: None,
        ask: Some(format!("run-{at_s}")),
        own: true,
        due: false,
    }
}

fn says(said: Said) -> Fresh {
    Fresh {
        said: vec![said],
        ..Fresh::default()
    }
}

fn stream() -> (std::sync::Arc<Scripted>, Stream) {
    let model = Scripted::new(vec![Turn::says(&[RECORD]); 60]);
    (model.clone(), Stream::new(model, "opening".into()))
}

/// The moment of a thought at `at_s`.
async fn told(model: &Scripted, stream: &mut Stream, at_s: u64, view: &View) -> String {
    // The one under way began before.
    for later in [0, 1] {
        until_said(stream, at_s * S + later, view).await;
    }
    model.asked().pop().unwrap().words
}

/// Its own remark stands among what has happened, and in the list from the page on: never in both. The list tells when by the clock, so that it stays the same for as long as it says nothing.
#[tokio::test]
async fn what_it_said_unasked_is_told_on_behind_the_page() {
    let (model, mut stream) = stream();
    stream.poll(10 * S, &at_ten(2), says(own(9, DISK)));
    let before = told(&model, &mut stream, 11, &at_ten(2)).await;
    assert!(!before.contains(HEAD), "{before}");
    assert!(
        format!("{:?}{before}", stream.history()).contains(DISK),
        "{before}"
    );
    stream.paged(12 * S);
    let behind = told(&model, &mut stream, 13, &at_ten(2)).await;
    let list = format!("\n{HEAD}- 10:05: \"{DISK}\"\n");
    assert!(behind.contains(&list), "{behind}");
    assert_eq!(behind.matches(DISK).count(), 1, "{behind}");
    let later = told(&model, &mut stream, 900, &at_ten(2)).await;
    assert!(later.contains(&list), "{later}");
    // What a computer had it read out is no remark of its own.
    let read_out = Fresh {
        read_out: vec![901 * S],
        ..says(own(901, "The build is done."))
    };
    stream.poll(901 * S, &at_ten(2), read_out);
    stream.paged(902 * S);
    let beside = told(&model, &mut stream, 903, &at_ten(2)).await;
    assert!(
        beside.contains(&list) && !beside.contains("The build is done."),
        "{beside}"
    );
    // It is no part of what is kept of a thought.
    assert!(!format!("{:?}", stream.history()).contains(HEAD));
}

/// What they asked for, a timer of theirs, words nobody heard, and what was said beside somebody in need are no remark of its own to tell on; of one cut short what was heard is.
#[tokio::test]
async fn only_what_was_heard_and_nobody_asked_for_is_in_the_list() {
    let answer = Said {
        answers: Some("line-1".into()),
        ..own(9, DISK)
    };
    let timer = Said {
        due: true,
        ..own(9, DISK)
    };
    let cut = Said {
        cut: true,
        ..own(9, DISK)
    };
    let skill = Said {
        own: false,
        ..own(9, DISK)
    };
    for (what, said, heard, care, list) in [
        ("an answer", answer, None, false, None),
        ("a timer", timer, None, false, None),
        ("nobody told how much", cut, None, false, None),
        (
            "cut behind its last word",
            own(9, DISK),
            Some(19),
            false,
            Some("\"My disk is nearly full.\"\n"),
        ),
        ("nothing heard", own(9, DISK), Some(0), false, None),
        (
            "half",
            own(9, DISK),
            Some(6),
            false,
            Some("\"My disk\" (cut short, they heard no more of it)"),
        ),
        ("a skill's", skill, None, false, Some(DISK)),
        ("in need", own(9, DISK), None, true, None),
    ] {
        let (model, mut stream) = stream();
        let fresh = Fresh { care, ..says(said) };
        stream.poll(10 * S, &at_ten(2), fresh);
        // As the lamp has it: a remark's line is written as it begins and says of no cut, and how much was heard is told behind it.
        let fresh = Fresh {
            cut: (heard.map(|heard| ("run-9".into(), heard)).into_iter()).collect(),
            ..Fresh::default()
        };
        stream.poll(11 * S, &at_ten(2), fresh);
        stream.paged(12 * S);
        let told = told(&model, &mut stream, 13, &at_ten(2)).await;
        assert_eq!(told.contains(HEAD), list.is_some(), "{what}: {told}");
        assert!(
            list.is_none_or(|list| told.contains(list)),
            "{what}: {told}"
        );
    }
}

/// The newest ten, those of today alone, and none that was forgotten: by its words, or all of them.
#[tokio::test]
async fn the_list_is_of_today_and_ends_with_a_forget() {
    let (model, mut stream) = stream();
    for n in 0..12 {
        let said = own(
            10 + n,
            &format!(
                "Remark number {n}.{}",
                if n == 7 { " That umbrella!" } else { "" }
            ),
        );
        stream.poll((10 + n) * S, &at_ten(2), says(said));
    }
    stream.paged(30 * S);
    stream.poll(31 * S, &at_ten(2), Fresh::default());
    let ten = told(&model, &mut stream, 32, &at_ten(2)).await;
    assert_eq!(ten.matches("Remark number").count(), 10, "{ten}");
    assert!(
        ten.contains("number 11.") && !ten.contains("number 1."),
        "{ten}"
    );

    let change = pai_msgs::thought_forget::ForgetChange {
        before: "a".into(),
        after: "b".into(),
        about: vec![vec!["umbrella".into()]],
    };
    stream.forget_about(
        "opening".into(),
        &change,
        &mut Fresh::default(),
        33 * S,
        &[],
    );
    let nine = told(&model, &mut stream, 34, &at_ten(2)).await;
    assert!(
        !nine.contains("umbrella") && nine.contains("number 8."),
        "{nine}"
    );

    let tomorrow = told(&model, &mut stream, 35, &at_ten(3)).await;
    assert!(!tomorrow.contains("Remark number"), "{tomorrow}");

    stream.poll(36 * S, &at_ten(3), says(own(36, DISK)));
    let _ = stream.afresh("opening".into());
    stream.forget_said();
    let none = told(&model, &mut stream, 37, &at_ten(3)).await;
    assert!(!none.contains(DISK), "{none}");
}

/// "Tell me how the air is", and a skill says it: its line answers nobody by its own word, and `act/now` says that a person had asked for it, before the line comes or behind it.
#[tokio::test]
async fn a_skill_they_asked_for_said_nothing_by_itself() {
    for (asked_at, listed) in [(None, true), (Some(10), false), (Some(11), false)] {
        let (model, mut stream) = stream();
        let skills = Said {
            own: false,
            ..own(9, "The air is stuffy.")
        };
        let mut fresh = Some(says(skills));
        for at_s in [10, 11] {
            let asked = (asked_at == Some(at_s)).then(|| "run-9".to_owned());
            let view = View {
                asked_for: asked.into_iter().collect(),
                ..at_ten(2)
            };
            stream.poll(at_s * S, &view, fresh.take().unwrap_or_default());
        }
        stream.paged(12 * S);
        let told = told(&model, &mut stream, 13, &at_ten(2)).await;
        assert_eq!(
            told.contains("The air is stuffy."),
            listed,
            "{asked_at:?}: {told}"
        );
    }
}
