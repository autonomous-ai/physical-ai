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
        at_us,
        took_ms,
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
        start_us,
    }
}

fn left(at_us: u64) -> WorldEvent {
    WorldEvent {
        kind: WorldEventKind::Left,
        at_us,
        r#ref: None,
    }
}

fn step(id: &str, learning: &str) -> ThoughtStep {
    ThoughtStep {
        id: id.into(),
        at_us: 1,
        cause: pai_msgs::StepCause::Clock,
        cause_id: None,
        answers: pai_msgs::StepAnswers {
            learning: learning.into(),
            ..Default::default()
        },
        actions: Vec::new(),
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

#[test]
fn a_steps_learning_is_kept_beside_the_act_before_it_and_gains_its_note() {
    let mut learn = Learn::new();
    // Nothing yet: seq 0, no lessons, no change.
    assert!(!learn.lessons_changed());
    assert_eq!(learn.lessons(1).seq, 0);
    learn.outcome(&outcome("a1", Went::Did, 100 * S, 2_000), 100 * S);
    learn.step(&step("step-1", "  He smiled at\nthe nod.  "), 101 * S);
    assert!(learn.lessons_changed());
    let said = learn.lessons(101 * S);
    assert_eq!(said.seq, 1);
    assert_eq!(said.check(), Ok(()));
    let lesson = &said.lessons[0];
    assert_eq!(lesson.step, "step-1");
    assert_eq!(lesson.after.as_deref(), Some("a1"));
    assert_eq!(lesson.act.as_deref(), Some("say"));
    assert_eq!(lesson.went, Some(Went::Did));
    assert_eq!(lesson.note, None);
    assert_eq!(lesson.learned, "He smiled at the nod.");
    // The act's watch ends after the step: the lesson gains the note.
    learn.tick(110 * S);
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::WentOn, 10_000)]
    );
    assert!(learn.lessons_changed());
    let said = learn.lessons(110 * S);
    assert_eq!(said.seq, 2);
    assert_eq!(said.lessons[0].note, Some(NoteWhat::WentOn));
    assert!(!learn.lessons_changed());
}

#[test]
fn a_note_made_before_the_step_is_in_its_lesson() {
    let mut learn = Learn::new();
    learn.outcome(&outcome("a1", Went::Cut, 100 * S, 2_000), 100 * S);
    learn.line(&line("l1", 99 * S, true));
    assert_eq!(notes(&mut learn).len(), 1);
    learn.step(&step("step-1", "Talked over: keep it shorter."), 101 * S);
    let lesson = &learn.lessons(101 * S).lessons[0];
    assert_eq!(lesson.went, Some(Went::Cut));
    assert_eq!(lesson.note, Some(NoteWhat::CutIn));
}

#[test]
fn an_empty_learning_the_records_nothing_or_one_said_again_is_not_kept() {
    let mut learn = Learn::new();
    for empty in ["", "  ", "\n\t", "nothing", "Nothing.", " NOTHING "] {
        learn.step(&step("step-0", empty), S);
    }
    assert!(!learn.lessons_changed());
    assert_eq!(learn.steps, 6);
    // Only the record's own word: anything else is the model's, and kept.
    learn.step(&step("step-n", "Nothing landed; try a smaller nod."), S);
    assert!(learn.lessons_changed());
    learn.forget();
    learn.step(&step("step-1", "Mornings are quiet here."), 2 * S);
    learn.step(&step("step-2", "mornings are quiet here."), 3 * S);
    learn.step(&step("step-1", "Another for the same step."), 4 * S);
    let said = learn.lessons(4 * S);
    assert_eq!(said.lessons.len(), 1);
    // With no act before it, the act's fields are empty, and it checks.
    assert_eq!(said.lessons[0].after, None);
    assert_eq!(said.check(), Ok(()));
}

#[test]
fn only_the_newest_lessons_are_kept_and_a_long_one_is_cut() {
    let mut learn = Learn::new();
    for n in 0..20 {
        learn.step(&step(&format!("step-{n}"), &format!("lesson {n}")), n * S);
    }
    learn.step(&step("step-long", &"word ".repeat(100)), 30 * S);
    let said = learn.lessons(30 * S);
    assert_eq!(said.lessons.len(), LearnLessons::MOST);
    assert_eq!(said.lessons[0].learned, "lesson 13");
    assert_eq!(
        said.lessons.last().unwrap().learned.chars().count(),
        LearnLessons::LEARNED_MOST
    );
    assert_eq!(said.check(), Ok(()));
}

#[test]
fn a_forget_lets_every_lesson_go_at_once() {
    let mut learn = Learn::new();
    learn.forget();
    assert!(!learn.lessons_changed(), "nothing kept, nothing changes");
    learn.step(&step("step-1", "She likes the light low."), S);
    learn.step(&step("step-2", "Short answers land better."), 2 * S);
    assert!(learn.lessons_changed());
    learn.forget();
    assert!(learn.lessons_changed(), "said at once, with none");
    let said = learn.lessons(3 * S);
    assert!(said.lessons.is_empty());
    assert_eq!(said.seq, 2);
    assert_eq!(said.check(), Ok(()));
    // A step after the forget is kept again, the same words too.
    learn.step(&step("step-3", "She likes the light low."), 4 * S);
    assert_eq!(learn.lessons(4 * S).lessons.len(), 1);
}
