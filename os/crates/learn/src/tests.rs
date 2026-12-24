use super::*;
use pai_msgs::{Called, CalledWhy};

const S: u64 = 1_000_000;

fn outcome(ask: &str, went: Went, at_us: u64, took_ms: u64) -> RobotOutcome {
    RobotOutcome {
        ask: ask.into(),
        cause: Some("line-1".into()),
        who: Actor::Voice,
        what: "say".into(),
        outcome: went,
        why: (went == Went::Failed).then(|| "refused".into()),
        by: (went != Went::Did).then(|| "voice".into()),
        by_ask: None,
        from: None,
        at_us,
        took_ms,
        undone: Vec::new(),
    }
}

fn line(id: &str, start_us: u64, open: bool) -> HearingLine {
    HearingLine {
        line: id.into(),
        r#final: true,
        called: Called {
            open,
            why: open.then_some(CalledWhy::Name),
        },
        who: None,
        face: None,
        faced: false,
        start_us,
        words: None,
        sound: None,
        opened: None,
        care: false,
    }
}

fn left(at_us: u64) -> WorldEvent {
    WorldEvent {
        kind: WorldEventKind::Left,
        at_us,
        r#ref: None,
        since_us: None,
    }
}

fn notes(learn: &mut Learn) -> Vec<(String, NoteWhat, u32)> {
    learn
        .take()
        .into_iter()
        .map(|note| (note.after, note.what, note.within_ms))
        .collect()
}

#[test]
fn an_act_nobody_answers_is_noted_went_on_when_its_watch_runs_out() {
    let mut learn = Learn::new();
    learn.outcome(&outcome("a1", Went::Did, 100 * S, 2_000), 100 * S);
    learn.tick(109 * S);
    assert!(notes(&mut learn).is_empty());
    learn.tick(110 * S);
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::WentOn, 10_000)]
    );
    assert_eq!(learn.watching(), 0);
    // Noted once.
    learn.tick(200 * S);
    assert!(notes(&mut learn).is_empty());
}

fn verdict(id: &str, open: bool) -> CallVerdict {
    CallVerdict {
        line: id.into(),
        called: Called {
            open,
            why: open.then_some(CalledWhy::Window),
        },
        score: None,
        waited_ms: 0,
        at_us: 1,
        kind: None,
        unsure: false,
        settled: true,
        over: Vec::new(),
        stop_sound: false,
        ended_us: None,
    }
}

#[test]
fn a_line_counts_once_pai_call_says_it_was_for_the_lamp_whichever_comes_first() {
    for line_first in [true, false] {
        let mut learn = Learn::new();
        learn.outcome(&outcome("a1", Went::Cut, 100 * S, 2_000), 100 * S);
        let said = |learn: &mut Learn, id: &str, open: bool| {
            if line_first {
                learn.line(&line(id, 99 * S, false));
                learn.verdict(&verdict(id, open));
            } else {
                learn.verdict(&verdict(id, open));
                learn.line(&line(id, 99 * S, false));
            }
        };
        said(&mut learn, "l2", false);
        assert!(notes(&mut learn).is_empty(), "not for the lamp");
        said(&mut learn, "l3", true);
        assert_eq!(
            notes(&mut learn),
            [("a1".to_string(), NoteWhat::CutIn, 1_000)]
        );
    }
}

#[test]
fn a_line_begun_while_the_act_ran_cut_in_on_it() {
    let mut learn = Learn::new();
    // The answer ran from 98 s to 100 s and was cut; the line came at 99 s.
    learn.outcome(&outcome("a1", Went::Cut, 100 * S, 2_000), 100 * S);
    learn.line(&line("l2", 99 * S, true));
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::CutIn, 1_000)]
    );
    // The line came first, and the cut was told after it.
    learn.outcome(&outcome("a2", Went::Cut, 120 * S, 3_000), 120 * S);
    assert!(notes(&mut learn).is_empty(), "l2 began before a2");
    learn.line(&line("l3", 120 * S + 500_000, true));
    assert_eq!(
        notes(&mut learn),
        [("a2".to_string(), NoteWhat::CutIn, 3_500)]
    );
}

#[test]
fn a_cut_line_kept_before_its_outcome_still_counts() {
    let mut learn = Learn::new();
    learn.line(&line("l1", 99 * S, true));
    learn.outcome(&outcome("a1", Went::Cut, 100 * S, 2_000), 100 * S);
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::CutIn, 1_000)]
    );
}

#[test]
fn a_cut_with_no_line_to_the_lamp_is_watched_as_any_act() {
    let mut learn = Learn::new();
    learn.outcome(&outcome("a1", Went::Cut, 100 * S, 2_000), 100 * S);
    // Talk not to the lamp does not cut in.
    learn.line(&line("l1", 99 * S, false));
    learn.tick(110 * S);
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::WentOn, 10_000)]
    );
}

#[test]
fn a_line_after_a_dropped_or_failed_act_is_the_ask_again() {
    let mut learn = Learn::new();
    // The line that asked for both.
    learn.line(&line("line-1", 90 * S, true));
    learn.outcome(&outcome("a1", Went::Failed, 100 * S, 2_000), 100 * S);
    learn.outcome(&outcome("a2", Went::Dropped, 100 * S, 0), 100 * S);
    learn.outcome(&outcome("a3", Went::Did, 100 * S, 2_000), 100 * S);
    learn.line(&line("l2", 104 * S, true));
    assert_eq!(
        notes(&mut learn),
        [
            ("a1".to_string(), NoteWhat::Repeated, 4_000),
            ("a2".to_string(), NoteWhat::Repeated, 4_000),
        ]
    );
    // An act that was done is not "repeated" by the next line.
    learn.tick(110 * S);
    assert_eq!(
        notes(&mut learn),
        [("a3".to_string(), NoteWhat::WentOn, 10_000)]
    );
}

/// The lamp's own idea that never began (`pai-act` let it go) was seen by nobody: no line and no
/// leaving after it answers it.
#[test]
fn an_act_of_its_own_that_never_began_is_answered_by_nobody() {
    let mut learn = Learn::new();
    learn.line(&line("line-1", 90 * S, true));
    let mut own = outcome("s1-0", Went::Dropped, 100 * S, 0);
    own.cause = Some("s1".into());
    learn.outcome(&own, 100 * S);
    assert_eq!(learn.watching(), 0);
    learn.line(&line("line-2", 102 * S, true));
    assert!(notes(&mut learn).is_empty());
}

#[test]
fn a_line_past_the_watch_repeats_nothing() {
    let mut learn = Learn::new();
    learn.outcome(&outcome("a1", Went::Failed, 100 * S, 2_000), 100 * S);
    learn.line(&line("l2", 111 * S, true));
    assert!(notes(&mut learn).is_empty());
}

#[test]
fn the_same_line_said_again_is_taken_once() {
    let mut learn = Learn::new();
    learn.outcome(&outcome("a1", Went::Failed, 100 * S, 2_000), 100 * S);
    learn.line(&line("l2", 104 * S, true));
    learn.outcome(&outcome("a2", Went::Failed, 105 * S, 500), 105 * S);
    // The same line's final message: a2 ended after it began.
    learn.line(&line("l2", 104 * S, true));
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::Repeated, 4_000)]
    );
}

#[test]
fn a_person_leaving_answers_every_act_they_left() {
    let mut learn = Learn::new();
    learn.outcome(&outcome("a1", Went::Did, 100 * S, 2_000), 100 * S);
    learn.outcome(&outcome("a2", Went::Failed, 103 * S, 2_000), 103 * S);
    learn.event(&WorldEvent {
        kind: WorldEventKind::Arrived,
        ..left(104 * S)
    });
    assert!(notes(&mut learn).is_empty());
    learn.event(&left(106 * S));
    assert_eq!(
        notes(&mut learn),
        [
            ("a1".to_string(), NoteWhat::Left, 6_000),
            ("a2".to_string(), NoteWhat::Left, 3_000),
        ]
    );
}

#[test]
fn a_reflex_nobody_asked_for_is_not_watched() {
    let mut learn = Learn::new();
    for who in [Actor::Body, Actor::Light] {
        learn.outcome(
            &RobotOutcome {
                cause: None,
                who,
                ..outcome("r1", Went::Did, 100 * S, 300)
            },
            100 * S,
        );
    }
    assert_eq!(learn.watching(), 0);
    // A body's act with a cause is.
    learn.outcome(
        &RobotOutcome {
            who: Actor::Body,
            ..outcome("b1", Went::Did, 100 * S, 300)
        },
        100 * S,
    );
    assert_eq!(learn.watching(), 1);
}

#[test]
fn past_the_most_watched_the_oldest_is_let_go() {
    let mut learn = Learn::new();
    for n in 0..=WATCHED_MOST {
        learn.outcome(&outcome(&format!("a{n}"), Went::Did, 100 * S, 10), 100 * S);
    }
    assert_eq!(learn.watching(), WATCHED_MOST);
    assert_eq!(learn.let_go, 1);
    learn.tick(110 * S);
    let noted = notes(&mut learn);
    assert_eq!(noted.len(), WATCHED_MOST);
    assert_eq!(noted[0].0, "a1");
}

#[test]
fn every_note_checks() {
    let mut learn = Learn::new();
    learn.outcome(&outcome("a1", Went::Cut, 100 * S, 2_000), 100 * S);
    learn.line(&line("l1", 99 * S, true));
    learn.outcome(&outcome("a2", Went::Did, 101 * S, 2_000), 101 * S);
    learn.tick(u64::MAX);
    let all = learn.take();
    assert_eq!(all.len(), 2);
    for note in all {
        assert_eq!(note.check(), Ok(()), "{note:?}");
    }
}

#[test]
fn an_outcome_told_twice_is_noted_once() {
    let mut learn = Learn::new();
    learn.outcome(&outcome("a1", Went::Did, 100 * S, 2_000), 100 * S);
    learn.outcome(&outcome("a1", Went::Did, 100 * S, 2_000), 101 * S);
    assert_eq!(learn.watching(), 1);
    learn.tick(110 * S);
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::WentOn, 10_000)]
    );
}

#[test]
fn every_outcome_the_tests_make_checks() {
    for went in [Went::Did, Went::Dropped, Went::Failed, Went::Cut] {
        let made = outcome("a1", went, 100 * S, 2_000);
        assert_eq!(made.check(), Ok(()), "{made:?}");
    }
}
