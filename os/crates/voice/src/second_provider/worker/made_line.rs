//! A live turn speaks a voice make's result; a turn cut by a line with
//! words keeps it silent, and one cut only by lines with no words says it
//! through the say service (23 Dec, #10680, Lead).
use super::made_running;
use crate::make_skill_local::tests::{chat_at, good, keeping, manage_helper, service};
use crate::tools::ToolAnswer;
use std::{sync::mpsc, time::Duration};

const REQUEST: &str = "make me a skill that dims the light at 10 pm";
const NOW: u64 = 1_800_000_000_000;
const LINE: &str = "I made evening dim, and it's on: when the lamp goes quiet, between 22:00 and 22:30, it dims the light a step, at most once every 12 hours, using its light and whether it is talking.";

/// A make, with the lamp's model and manage helper of the test's own,
/// begun once `go` is told: what it tells the model.
fn make(name: &str, go: mpsc::Receiver<()>) -> impl FnOnce() -> ToolAnswer + Send + 'static {
    let (root, keeping) = keeping(name);
    let (url, served) = service(vec![(200, good())]);
    let asked = manage_helper(&keeping.manage);
    move || {
        let _ = go.recv();
        let told = crate::make_skill_local::make_with(
            0,
            None,
            REQUEST,
            &keeping,
            chat_at(url),
            NOW,
            || None,
        );
        assert_eq!(served.join().unwrap(), 1);
        assert!(asked.join().unwrap()["install_made"].is_string());
        let _ = std::fs::remove_dir_all(&root);
        ToolAnswer::plain(told)
    }
}

/// Hold the worker until the receiver is gone. The completion callback
/// observes thread-local state before the blocking pool reuses the thread.
#[tokio::test]
async fn a_cut_make_finishes_silently_and_releases_its_slot() {
    let (go, wait) = mpsc::channel();
    let (done, ended) = tokio::sync::oneshot::channel();
    let made = make("cut-made-line", wait);
    let running = made_running(
        7418001,
        move || {
            assert!(crate::make_skill_local::making(7418001));
            let answer = made();
            assert_eq!(answer.told["made"], "evening-dim");
            answer
        },
        |line| panic!("a make cut by words said {line:?}"),
        |_| false,
        move || {
            assert!(!crate::make_skill_local::making(7418001));
            assert!(crate::make_skill_local::take_said_line().is_none());
            done.send(()).unwrap();
        },
    );
    drop(running);
    go.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(20), ended)
        .await
        .unwrap()
        .unwrap();
}

/// Cut only by a line with 0 words, room noise and not a person (23 Dec,
/// #10680, Lead: Finn's request 1, cut by request 2's 0 words, made its
/// skill in 108 s and said nothing): the made line is said whole, once,
/// through the say service, and the slot is let go after it.
#[tokio::test]
async fn a_make_cut_only_by_a_wordless_line_says_its_line_whole() {
    let (go, wait) = mpsc::channel();
    let (said, heard) = mpsc::channel();
    let (done, ended) = tokio::sync::oneshot::channel();
    let running = made_running(
        7418002,
        make("wordless-cut-made-line", wait),
        move |line| said.send(line).unwrap(),
        |request| {
            assert_eq!(request, 7418002);
            true
        },
        move || done.send(()).unwrap(),
    );
    drop(running);
    go.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(20), ended)
        .await
        .unwrap()
        .unwrap();
    let line = heard.try_recv().expect("the made line is said");
    assert!(line.contains(LINE), "said whole: {line:?}");
    assert!(heard.try_recv().is_err(), "said once");
}

#[tokio::test]
async fn a_cut_make_never_leaves_an_unheard_yes_or_drops_a_newer_wait() {
    for request in [3, 4] {
        let (go, wait) = mpsc::channel();
        let (done, ended) = tokio::sync::oneshot::channel();
        let running = made_running(
            3,
            move || {
                wait.recv().unwrap();
                let asks = crate::skill_write_yes::Asks {
                    skill: "evening-dim".into(),
                    sha256: "0".repeat(64),
                    writes: Vec::new(),
                    say_back: crate::made_skill::code_said_as(&["camera".to_owned()], false)
                        .trim()
                        .to_owned(),
                    grants: Some(vec!["camera".to_owned()]),
                    code: true,
                    remove: false,
                };

                crate::skill_write_yes::wait_for_yes(asks, request, std::time::Instant::now());
                crate::make_skill_local::set_said_line("I made evening dim.".into());
                ToolAnswer::plain(crate::tools::unavailable())
            },
            |_| (),
            |_| false,
            move || {
                assert_eq!(
                    crate::skill_write_yes::awaited(std::time::Instant::now()),
                    request == 4
                );
                crate::skill_write_yes::clear_for_test();
                done.send(()).unwrap();
            },
        );
        drop(running);
        go.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(5), ended)
            .await
            .unwrap()
            .unwrap();
    }
}

#[tokio::test]
async fn a_make_whose_turn_waits_gets_the_answer() {
    let (go, wait) = mpsc::channel();
    go.send(()).unwrap();
    let answer = made_running(
        2,
        make("kept-made-line", wait),
        |line| panic!("a make whose turn waits said {line:?} itself"),
        |_| panic!("a make whose turn waits asked how its turn was cut"),
        || (),
    )
    .await;
    assert_eq!(answer.told["made"], "evening-dim", "{}", answer.told);
    assert_eq!(answer.told["on"], true, "{}", answer.told);
    assert!(
        answer.told["next"].as_str().unwrap().contains(LINE),
        "{}",
        answer.told
    );
}

#[tokio::test]
async fn a_failed_change_during_a_cut_make_releases_its_slot_silently() {
    let (go, wait) = mpsc::channel::<()>();
    let (done, ended) = tokio::sync::oneshot::channel();
    let (root, keeping) = keeping("cut-remake-failed");
    let (url, served) = service(vec![
        (200, good()),
        (200, "cannot: a skill can't do that.".to_owned()),
    ]);
    let running = made_running(
        6,
        move || {
            let _ = wait.recv();
            let directory = keeping.directory.clone();
            let chat = chat_at(url);
            let changed = std::sync::Arc::new(std::sync::OnceLock::new());
            let once = changed.clone();
            let told = crate::make_skill_local::make_with(
                6,
                Some(REQUEST),
                REQUEST,
                &keeping,
                move || {
                    // Request 7's change, while the model writes the first.
                    if once.get().is_none() {
                        let _ = once.set(crate::make_skill_local::tests::owner_changes(
                            &directory,
                            7,
                            "make it ten thirty instead",
                        ));
                    }
                    chat()
                },
                NOW,
                || None,
            );
            assert_eq!(served.join().unwrap(), 2, "made again with the change");
            assert!(told["error"].is_string(), "the remake failed: {told}");
            let _ = std::fs::remove_dir_all(&root);
            // A cut turn's lapsed scope, as on the lamp.
            ToolAnswer::plain(crate::tools::unavailable())
        },
        |line| panic!("a make cut by words said {line:?}"),
        |_| false,
        move || {
            assert!(crate::make_skill_local::take_said_line().is_none());
            done.send(()).unwrap();
        },
    );
    drop(running);
    go.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(30), ended)
        .await
        .unwrap()
        .unwrap();
}

/// Which cut lets a made line be said ([`crate::make_skill_local::LinesSince`],
/// 23 Dec, #10680, Lead): lines after the make's with 0 words, every one
/// heard; never one with words, one still unheard, or no line at all.
#[test]
fn only_lines_with_no_words_since_let_a_cut_makes_line_be_said() {
    use crate::make_skill_local::LinesSince;
    let now = Duration::ZERO;
    let lines = LinesSince::new();
    lines.begun(1);
    lines.heard(1, 9);
    assert!(!lines.only_wordless_after(1, now), "no line came after it");
    lines.begun(2);
    assert!(
        !lines.only_wordless_after(1, now),
        "request 2 not heard yet"
    );
    lines.heard(2, 0);
    lines.begun(3);
    lines.heard(3, 0);
    assert!(lines.only_wordless_after(1, now), "cut by noise alone");
    lines.begun(4);
    lines.heard(4, 2);
    assert!(
        !lines.only_wordless_after(1, now),
        "a line with words since"
    );
    assert!(!lines.only_wordless_after(3, now), "cut by words");

    // One line heard never stands in for an older one still unheard.
    let lines = LinesSince::new();
    lines.begun(2);
    lines.begun(3);
    lines.heard(3, 0);
    assert!(
        !lines.only_wordless_after(1, now),
        "request 2 still unheard"
    );
    lines.heard(2, 0);
    assert!(lines.only_wordless_after(1, now));

    // Sound sent again into a newer line is heard as that line's.
    let lines = LinesSince::new();
    lines.begun(2);
    lines.begun(3);
    lines.goes_on_in_a_newer_line(2);
    assert!(
        !lines.only_wordless_after(1, now),
        "request 3 not heard yet"
    );
    lines.heard(3, 0);
    assert!(lines.only_wordless_after(1, now));

    // A written line, or the first after a stop, is a person's.
    let lines = LinesSince::new();
    lines.begun(2);
    lines.heard(2, 0);
    lines.worded(3);
    assert!(!lines.only_wordless_after(1, now));

    // The make ends before the line that cut it is heard: it waits for it.
    let lines = std::sync::Arc::new(LinesSince::new());
    lines.begun(2);
    let later = lines.clone();
    let hearing = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        later.heard(2, 0);
    });
    assert!(lines.only_wordless_after(1, Duration::from_secs(5)));
    hearing.join().unwrap();
}
