use super::*;
use pai_msgs::{Called, TurnState};

const S: u64 = 1_000_000;

fn turn(request: u64, line: &str) -> HearingTurn {
    HearingTurn {
        line: line.into(),
        state: TurnState::Speaking,
        since_us: 10 * S,
        request: Some(request),
        words: None,
    }
}

pub(super) fn verdict(line: &str, why: Option<CalledWhy>, kind: Option<CallKind>) -> CallVerdict {
    CallVerdict {
        line: line.into(),
        called: Called {
            open: why.is_some(),
            why,
        },
        score: None,
        waited_ms: 0,
        at_us: 10 * S,
        kind,
        unsure: false,
        settled: false,
    }
}

pub(super) fn running_at(request: u64, at_us: u64) -> Calls {
    let mut calls = Calls::default();
    calls.health(&Diagnostic::ok(HEALTH_NAME), at_us);
    calls.turn(turn(request, "l-7"), at_us);
    calls
}

/// `pai-call` running, with the line of request 7 begun at 10 s and
/// `verdicts` said.
fn running(verdicts: Vec<CallVerdict>) -> Calls {
    let mut calls = running_at(7, 10 * S);
    for verdict in verdicts {
        calls.verdict(verdict);
    }
    calls
}

#[test]
fn what_pai_call_says_of_a_line() {
    let said = |verdicts, now_us| running(verdicts).said(7, 10 * S, now_us);
    let window = Some(CalledWhy::Window);
    for (verdicts, expected) in [
        (
            vec![verdict("l-7", window, None)],
            Said::Called(CalledWhy::Window),
        ),
        (vec![verdict("l-7", None, None)], Said::NotCalled),
        // The stream called it: its own talk answers.
        (
            vec![verdict("l-7", Some(CalledWhy::ForMe), None)],
            Said::NotCalled,
        ),
        // Another line's.
        (vec![verdict("l-6", window, None)], Said::NotCalled),
        (vec![], Said::NotCalled),
        // A stop or a pause: the words say whether it asked more.
        (
            vec![verdict("l-7", None, Some(CallKind::Pause))],
            Said::Unknown,
        ),
        (
            vec![
                verdict("", None, Some(CallKind::Stop)),
                verdict("l-7", None, None),
            ],
            Said::Unknown,
        ),
    ] {
        assert_eq!(said(verdicts.clone(), 11 * S), expected, "{verdicts:?}");
    }
    // Too soon after the line began for a verdict.
    assert_eq!(said(vec![], 10 * S + 100_000), Said::Unknown);
}

/// A `pai-call` that isn't there takes no line from the voice's own rule.
#[test]
fn a_pai_call_not_running_says_nothing() {
    let closed = || vec![verdict("l-7", None, None)];
    let mut calls = running(closed());
    assert_eq!(calls.said(7, 10 * S, 13 * S), Said::NotCalled);
    assert_eq!(calls.said(7, 10 * S, 13 * S + 1), Said::Unknown);
    // Nor a line it was never told of.
    assert_eq!(calls.said(8, 10 * S, 11 * S), Said::Unknown);
    // Another part's health is not its own; stopped on purpose is stopped.
    calls.health(&Diagnostic::ok("mind"), 14 * S);
    assert_eq!(calls.said(7, 10 * S, 14 * S), Said::Unknown);
    calls.health(&Diagnostic::ok(HEALTH_NAME), 14 * S);
    assert_eq!(calls.said(7, 10 * S, 14 * S), Said::NotCalled);
    calls.health(&Diagnostic::stopping(HEALTH_NAME), 14 * S);
    assert_eq!(calls.said(7, 10 * S, 14 * S), Said::Unknown);
}

#[test]
fn the_verdict_follows_pai_call_and_the_words_still_call() {
    use crate::second_provider::SIMPLE_NO_WORDS;
    let (held, window) = (Verdict::Hold(SIMPLE_HELD), Verdict::Play(SIMPLE_GOING_ON));
    let (carried, called) = (
        Verdict::Play(SIMPLE_AFTER_THE_CALL),
        Verdict::Play(SIMPLE_CALLED),
    );
    let by = Said::Called;
    for (own, said, expected) in [
        (held, by(CalledWhy::Window), window),
        (held, by(CalledWhy::Name), called),
        (held, by(CalledWhy::Touch), called),
        (held, Said::NotCalled, held),
        (window, Said::NotCalled, held),
        (carried, Said::NotCalled, held),
        (carried, by(CalledWhy::Window), carried),
        // "Hey Lamp" in the words, which pai-call hasn't been told yet.
        (called, Said::NotCalled, called),
        // A cough in the window.
        (
            Verdict::Hold(SIMPLE_NO_WORDS),
            by(CalledWhy::Window),
            Verdict::Hold(SIMPLE_NO_WORDS),
        ),
        (window, Said::Unknown, window),
        (held, Said::Unknown, held),
    ] {
        assert_eq!(settled(own, said), expected, "{own:?} {said:?}");
    }
}

/// Over a real bus, as `pai-call` and the voice's hearing say them.
#[test]
fn the_verdicts_come_from_the_bus() {
    let root = Path::new("/tmp").join(format!("vc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let calls = start(&root).unwrap();
    let bus = Bus::new(&root).unwrap();
    let now_us = pai_bus::monotonic_us();
    bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), "call")
        .unwrap()
        .publish_json(now_us, &Diagnostic::ok(HEALTH_NAME))
        .unwrap();
    let mut line = turn(7, "l-7");
    line.since_us = now_us;
    bus.publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")
        .unwrap()
        .publish_json(now_us, &line)
        .unwrap();
    bus.publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
        .unwrap()
        .publish_json(now_us, &verdict("l-7", Some(CalledWhy::Window), None))
        .unwrap();
    let said = || {
        let calls = calls.lock().unwrap();
        calls.said(7, now_us, pai_bus::monotonic_us())
    };
    let until = std::time::Instant::now() + Duration::from_secs(2);
    while said() != Said::Called(CalledWhy::Window) && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(said(), Said::Called(CalledWhy::Window));
    let _ = std::fs::remove_dir_all(&root);
}
