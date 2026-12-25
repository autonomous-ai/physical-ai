use super::*;
use std::sync::mpsc;

#[test]
fn the_app_that_takes_the_line_ends_the_hold_and_another_request_does_not() {
    let (send, took) = mpsc::channel();
    let told = std::cell::RefCell::new(None);
    // A took left from an earlier line, and one for another request.
    send.send(AppTook {
        turn: 3,
        app: "english-lessons".into(),
    })
    .unwrap();
    let stray = send.clone();
    let taken = {
        let publish = |trigger: AppTrigger| {
            // The app answers once told: another request's took first.
            stray
                .send(AppTook {
                    turn: 8,
                    app: "english-lessons".into(),
                })
                .unwrap();
            stray
                .send(AppTook {
                    turn: 9,
                    app: "english-lessons".into(),
                })
                .unwrap();
            *told.borrow_mut() = Some(trigger);
        };
        told_and_taken(
            publish,
            &took,
            9,
            ("english-lessons".into(), "start my english lesson".into()),
            1234,
            Duration::from_secs(2),
        )
    };
    assert!(taken);
    let told = told.into_inner().unwrap();
    assert_eq!(
        (told.turn, told.app.as_str(), told.at_ms),
        (9, "english-lessons", 1234)
    );
    // Only the manifest's own words, never the line around them.
    assert_eq!(told.phrase, "start my english lesson");
    assert_eq!(told.trigger, told.phrase);
}

#[test]
fn a_line_nothing_takes_goes_back_to_the_model_after_the_hold() {
    let (_send, took) = mpsc::channel::<AppTook>();
    let started = std::time::Instant::now();
    let taken = told_and_taken(
        |_| {},
        &took,
        4,
        ("store-test".into(), "start the store test".into()),
        1,
        Duration::from_millis(150),
    );
    assert!(!taken);
    assert!(started.elapsed() >= Duration::from_millis(150));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn app_triggers_are_always_on() {
    assert!(on());
}

#[test]
fn the_app_is_told_the_trigger_and_never_the_words_around_it() {
    let (send, took) = mpsc::channel();
    let told = std::cell::RefCell::new(None);
    let stray = send.clone();
    assert!(told_and_taken(
        |trigger| {
            stray
                .send(AppTook {
                    turn: 2,
                    app: "store-test".into(),
                })
                .unwrap();
            *told.borrow_mut() = Some(trigger);
        },
        &took,
        2,
        ("store-test".into(), "start the store test".into()),
        1,
        Duration::from_secs(2),
    ));
    drop(send);
    assert_eq!(told.into_inner().unwrap().phrase, "start the store test");
}

fn running(app: &str, triggers: &[&str]) -> AppsTriggers {
    AppsTriggers {
        app: app.into(),
        triggers: triggers
            .iter()
            .map(|trigger| (*trigger).to_owned())
            .collect(),
    }
}

#[test]
fn a_line_that_is_a_trigger_word_for_word_names_its_app_whatever_the_case_or_punctuation() {
    let apps = [
        running(
            "english-lessons",
            &["start my english lesson", "let's practise english"],
        ),
        running("store-test", &["start the store test"]),
    ];
    for (line, app, trigger) in [
        (
            "Start my English lesson.",
            "english-lessons",
            "start my english lesson",
        ),
        (
            "start, my english lesson!",
            "english-lessons",
            "start my english lesson",
        ),
        (
            "Let\u{2019}s practise English",
            "english-lessons",
            "let's practise english",
        ),
        ("START THE STORE TEST", "store-test", "start the store test"),
    ] {
        assert_eq!(
            said(line, &apps),
            Some((app.into(), trigger.into())),
            "{line}"
        );
    }
    for line in [
        "",
        "...",
        "Start my English lesson tomorrow.",
        "Don't start my English lesson.",
        "Start my lesson.",
        "What is start the store test?",
    ] {
        assert_eq!(said(line, &apps), None, "{line}");
    }
    assert_eq!(said("Start the store test.", &[]), None);
}

#[test]
fn the_lamps_own_words_and_a_trigger_two_apps_share_start_nothing() {
    let apps = [
        running(
            "grabby",
            &["yes go ahead", "forget everything", "begin the game"],
        ),
        running("chess", &["begin the game"]),
    ];
    for line in ["Yes, go ahead.", "Forget everything!", "Begin the game."] {
        assert_eq!(said(line, &apps), None, "{line}");
    }
}
