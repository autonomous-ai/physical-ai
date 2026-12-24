use super::*;
use pai_msgs::{Called, CalledWhy, Happened, HappenedLine};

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
        heard: None,
    }
}

fn called(open: bool) -> Called {
    Called {
        open,
        why: open.then_some(CalledWhy::Name),
    }
}

fn entry(kind: WorldEventKind, at_us: u64, about: Option<&str>) -> Happened {
    Happened {
        n: 0,
        kind,
        at_us,
        since_us: at_us,
        r#ref: about.map(str::to_owned),
        heard: None,
        judged: None,
        said: None,
        went: None,
        lamp: None,
        invited: None,
        plan: None,
        sent: None,
    }
}

/// A line begun at `start_us` and told a second later.
fn heard(id: &str, start_us: u64, called: Option<Called>) -> Happened {
    Happened {
        since_us: start_us,
        heard: Some(HappenedLine {
            called,
            ..HappenedLine::default()
        }),
        ..entry(WorldEventKind::Heard, start_us + S, Some(id))
    }
}

fn line(id: &str, start_us: u64, open: bool) -> Happened {
    heard(id, start_us, Some(called(open)))
}

fn judged(id: &str, at_us: u64, open: bool) -> Happened {
    Happened {
        judged: Some(called(open)),
        ..entry(WorldEventKind::Judged, at_us, Some(id))
    }
}

fn left(at_us: u64) -> Happened {
    entry(WorldEventKind::Left, at_us, None)
}

/// The world's list as `pai-world` keeps it, and `learn` told of it at each new entry.
#[derive(Default)]
struct Desk(WorldHappened, Option<HearingTurn>);

impl Desk {
    /// `learn` has read the list up to here.
    fn with(learn: &mut Learn) -> Self {
        let desk = Self::default();
        learn.happened(&desk.0);
        desk
    }

    fn tell(&mut self, learn: &mut Learn, entry: Happened) -> bool {
        self.0.n += 1;
        self.0.entries.push(Happened {
            n: self.0.n,
            ..entry
        });
        let at_us = self.0.entries.last().unwrap().at_us;
        self.say(learn, at_us)
    }

    /// The world says what it has once more, at `at_us`.
    fn say(&self, learn: &mut Learn, at_us: u64) -> bool {
        let world = World {
            happened: Some(self.0.clone()),
            signals: Some(Signals {
                turn: self.1.clone(),
            }),
        };
        assert!(world.fits());
        learn.world(&world, at_us)
    }

    /// Where the line being said is, at `at_us`.
    fn turn(&mut self, learn: &mut Learn, id: &str, state: TurnState, at_us: u64) {
        self.1 = Some(turn(id, state, at_us));
        self.say(learn, at_us);
    }
}

fn turn(id: &str, state: TurnState, since_us: u64) -> HearingTurn {
    HearingTurn {
        line: id.into(),
        state,
        since_us,
        request: None,
        words: None,
    }
}

/// An act that failed at 100 s, and an answer begun at 108 s that is still being said at 110.
fn answering() -> (Learn, Desk) {
    let mut learn = Learn::new();
    let mut desk = Desk::with(&mut learn);
    learn.outcome(&outcome("a1", Went::Failed, 100 * S, 2_000), 100 * S);
    desk.turn(&mut learn, "l2", TurnState::Speaking, 108 * S);
    desk.say(&mut learn, 110 * S);
    learn.tick(110 * S);
    assert!(notes(&mut learn).is_empty(), "it may still answer");
    (learn, desk)
}

fn went_on() -> [(String, NoteWhat, u32); 1] {
    [("a1".into(), NoteWhat::WentOn, 10_000)]
}

#[test]
fn an_answer_still_being_said_as_the_watch_runs_out_is_waited_for() {
    let (mut learn, mut desk) = answering();
    desk.turn(&mut learn, "l2", TurnState::Ended, 111 * S);
    learn.tick(111 * S);
    // Another line begins before this one's words are read.
    desk.turn(&mut learn, "l3", TurnState::Speaking, 111 * S + S / 2);
    learn.tick(111 * S + S / 2);
    desk.tell(
        &mut learn,
        Happened {
            at_us: 112 * S,
            ..heard("l2", 108 * S, None)
        },
    );
    learn.tick(112 * S);
    assert!(notes(&mut learn).is_empty(), "heard, and not judged yet");
    desk.tell(&mut learn, judged("l2", 113 * S, true));
    learn.tick(113 * S);
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::Repeated, 8_000)]
    );
}

#[test]
fn a_line_that_turns_out_no_answer_is_waited_for_no_longer() {
    // Said to somebody else.
    let (mut learn, mut desk) = answering();
    desk.tell(&mut learn, line("l2", 108 * S, false));
    learn.tick(110 * S);
    assert_eq!(notes(&mut learn), went_on());

    // Room sound.
    let (mut learn, mut desk) = answering();
    desk.1 = Some(HearingTurn {
        words: Some(false),
        ..turn("l2", TurnState::Ended, 111 * S)
    });
    desk.say(&mut learn, 111 * S);
    learn.tick(111 * S);
    assert_eq!(notes(&mut learn), went_on());

    // The voice went in the middle of it.
    let (mut learn, mut desk) = answering();
    desk.1 = None;
    desk.say(&mut learn, 111 * S);
    learn.tick(111 * S);
    assert_eq!(notes(&mut learn), went_on());

    // The world went.
    let (mut learn, _) = answering();
    learn.tick(112 * S);
    assert!(notes(&mut learn).is_empty());
    learn.tick(120 * S);
    assert_eq!(notes(&mut learn), went_on());
}

#[test]
fn a_line_that_could_not_answer_the_act_holds_nothing() {
    // Begun after the watch.
    let mut learn = Learn::new();
    let mut desk = Desk::with(&mut learn);
    learn.outcome(&outcome("a1", Went::Failed, 100 * S, 2_000), 100 * S);
    desk.turn(&mut learn, "l2", TurnState::Speaking, 111 * S);
    learn.tick(111 * S);
    assert_eq!(notes(&mut learn), went_on());

    // An act that went well is answered by no line.
    let mut learn = Learn::new();
    let mut desk = Desk::with(&mut learn);
    learn.outcome(&outcome("a1", Went::Did, 100 * S, 2_000), 100 * S);
    desk.turn(&mut learn, "l2", TurnState::Speaking, 108 * S);
    desk.say(&mut learn, 110 * S);
    learn.tick(110 * S);
    assert_eq!(notes(&mut learn), went_on());
}

/// A forget takes the line out of the list, and its ended turn is still the newest.
#[test]
fn a_line_forgotten_is_waited_for_no_longer() {
    let (mut learn, mut desk) = answering();
    desk.turn(&mut learn, "l2", TurnState::Ended, 111 * S);
    desk.tell(&mut learn, heard("l2", 108 * S, None));
    desk.0.entries.clear();
    desk.say(&mut learn, 112 * S);
    learn.tick(112 * S);
    assert_eq!(notes(&mut learn), went_on());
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
fn a_line_counts_once_the_world_says_it_was_for_the_lamp() {
    let mut learn = Learn::new();
    let mut desk = Desk::with(&mut learn);
    learn.outcome(&outcome("a1", Went::Cut, 100 * S, 2_000), 100 * S);
    desk.tell(&mut learn, heard("l2", 99 * S, None));
    desk.tell(&mut learn, judged("l2", 101 * S, false));
    desk.tell(&mut learn, heard("l3", 99 * S, None));
    assert!(notes(&mut learn).is_empty(), "not for the lamp, or not yet");
    desk.tell(&mut learn, judged("l3", 102 * S, true));
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::CutIn, 1_000)]
    );
}

/// The list is kept and said again each second: each entry counts once, and those from before
/// pai-learn started not at all.
#[test]
fn an_entry_counts_once_and_not_from_before_it_started() {
    let mut learn = Learn::new();
    let mut desk = Desk::default();
    desk.0.n = 1;
    desk.0.entries.push(Happened {
        n: 1,
        ..left(101 * S)
    });
    learn.outcome(&outcome("a1", Went::Did, 100 * S, 2_000), 100 * S);
    assert!(!learn.happened(&desk.0));
    assert!(notes(&mut learn).is_empty(), "an entry from before");
    assert!(desk.tell(&mut learn, line("l1", 101 * S, false)), "heard");
    assert!(!learn.happened(&desk.0), "the same list again");
    // The lamp started again, and its count too.
    let mut again = Desk::default();
    again.tell(&mut learn, left(102 * S));
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::Left, 2_000)]
    );
}

#[test]
fn a_line_begun_while_the_act_ran_cut_in_on_it() {
    let mut learn = Learn::new();
    let mut desk = Desk::with(&mut learn);
    // The answer ran from 98 s to 100 s and was cut; the line came at 99 s.
    learn.outcome(&outcome("a1", Went::Cut, 100 * S, 2_000), 100 * S);
    desk.tell(&mut learn, line("l2", 99 * S, true));
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::CutIn, 1_000)]
    );
    // The line came first, and the cut was told after it.
    learn.outcome(&outcome("a2", Went::Cut, 120 * S, 3_000), 120 * S);
    assert!(notes(&mut learn).is_empty(), "l2 began before a2");
    desk.tell(&mut learn, line("l3", 120 * S + 500_000, true));
    assert_eq!(
        notes(&mut learn),
        [("a2".to_string(), NoteWhat::CutIn, 3_500)]
    );
}

#[test]
fn a_cut_line_kept_before_its_outcome_still_counts() {
    let mut learn = Learn::new();
    let mut desk = Desk::with(&mut learn);
    desk.tell(&mut learn, line("l1", 99 * S, true));
    learn.outcome(&outcome("a1", Went::Cut, 100 * S, 2_000), 100 * S);
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::CutIn, 1_000)]
    );
}

#[test]
fn a_cut_with_no_line_to_the_lamp_is_watched_as_any_act() {
    let mut learn = Learn::new();
    let mut desk = Desk::with(&mut learn);
    learn.outcome(&outcome("a1", Went::Cut, 100 * S, 2_000), 100 * S);
    // Talk not to the lamp does not cut in.
    desk.tell(&mut learn, line("l1", 99 * S, false));
    learn.tick(110 * S);
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::WentOn, 10_000)]
    );
}

#[test]
fn a_line_after_a_dropped_or_failed_act_is_the_ask_again() {
    let mut learn = Learn::new();
    let mut desk = Desk::with(&mut learn);
    // The line that asked for both.
    desk.tell(&mut learn, line("line-1", 90 * S, true));
    learn.outcome(&outcome("a1", Went::Failed, 100 * S, 2_000), 100 * S);
    learn.outcome(&outcome("a2", Went::Dropped, 100 * S, 0), 100 * S);
    learn.outcome(&outcome("a3", Went::Did, 100 * S, 2_000), 100 * S);
    desk.tell(&mut learn, line("l2", 104 * S, true));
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
    let mut desk = Desk::with(&mut learn);
    desk.tell(&mut learn, line("line-1", 90 * S, true));
    let mut own = outcome("s1-0", Went::Dropped, 100 * S, 0);
    own.cause = Some("s1".into());
    learn.outcome(&own, 100 * S);
    assert_eq!(learn.watching(), 0);
    desk.tell(&mut learn, line("line-2", 102 * S, true));
    assert!(notes(&mut learn).is_empty());
}

#[test]
fn a_line_past_the_watch_repeats_nothing() {
    let mut learn = Learn::new();
    let mut desk = Desk::with(&mut learn);
    learn.outcome(&outcome("a1", Went::Failed, 100 * S, 2_000), 100 * S);
    desk.tell(&mut learn, line("l2", 111 * S, true));
    assert!(notes(&mut learn).is_empty());
}

#[test]
fn the_same_line_said_again_is_taken_once() {
    let mut learn = Learn::new();
    let mut desk = Desk::with(&mut learn);
    learn.outcome(&outcome("a1", Went::Failed, 100 * S, 2_000), 100 * S);
    desk.tell(&mut learn, line("l2", 104 * S, true));
    learn.outcome(&outcome("a2", Went::Failed, 105 * S, 500), 105 * S);
    // The same line's final message: a2 ended after it began.
    desk.tell(&mut learn, line("l2", 104 * S, true));
    assert_eq!(
        notes(&mut learn),
        [("a1".to_string(), NoteWhat::Repeated, 4_000)]
    );
}

#[test]
fn a_person_leaving_answers_every_act_they_left() {
    let mut learn = Learn::new();
    let mut desk = Desk::with(&mut learn);
    learn.outcome(&outcome("a1", Went::Did, 100 * S, 2_000), 100 * S);
    learn.outcome(&outcome("a2", Went::Failed, 103 * S, 2_000), 103 * S);
    desk.tell(&mut learn, entry(WorldEventKind::Arrived, 104 * S, None));
    assert!(notes(&mut learn).is_empty());
    desk.tell(&mut learn, left(106 * S));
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
    let mut desk = Desk::with(&mut learn);
    learn.outcome(&outcome("a1", Went::Cut, 100 * S, 2_000), 100 * S);
    desk.tell(&mut learn, line("l1", 99 * S, true));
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
