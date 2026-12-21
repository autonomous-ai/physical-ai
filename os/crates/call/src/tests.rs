use super::*;

const S: u64 = 1_000_000;
const MS: u64 = 1_000;

/// A line begun at `start_us`, seen speaking.
fn begun(call: &mut Call, line: &str, start_us: u64) {
    call.turn(line, TurnState::Speaking, start_us);
}

/// The verdicts due at `now_us`, each checked as the contract checks it.
fn take(call: &mut Call, now_us: u64) -> Vec<CallVerdict> {
    let verdicts = call.take(now_us);
    for verdict in &verdicts {
        assert_eq!(verdict.check(), Ok(()), "{verdict:?}");
    }
    verdicts
}

#[test]
fn the_name_heard_at_the_bar_calls_the_line_as_soon_as_it_is_read() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    // Nothing yet: the name may still come.
    assert!(take(&mut call, 100 * S + 300 * MS).is_empty());
    assert_eq!(call.waiting(), 1);
    // "Hey Lamp" began 0.2 s into the line, heard as it ended.
    call.heard(0.93, 100 * S + 200 * MS);
    let verdicts = take(&mut call, 100 * S + 900 * MS);
    assert_eq!(verdicts.len(), 1);
    let verdict = &verdicts[0];
    assert_eq!(verdict.line, "l-1");
    assert_eq!(
        verdict.called,
        Called {
            open: true,
            why: Some(CalledWhy::Name)
        }
    );
    assert_eq!(verdict.score, Some(0.93));
    assert_eq!(verdict.waited_ms, 900);
    // Judged once, however often the line is said again.
    begun(&mut call, "l-1", 100 * S);
    assert!(take(&mut call, 103 * S).is_empty());
    assert_eq!(call.waiting(), 0);
}

#[test]
fn a_near_miss_does_not_call_and_its_score_still_shows() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    // This morning's base microphone: real calls at 0.56 to 0.93.
    call.heard(0.81, 100 * S + 100 * MS);
    assert!(take(&mut call, 101 * S).is_empty());
    let verdicts = take(&mut call, 100 * S + NAME_WAIT_US);
    assert_eq!(verdicts.len(), 1);
    assert_eq!(
        verdicts[0].called,
        Called {
            open: false,
            why: None
        }
    );
    assert_eq!(verdicts[0].score, Some(0.81));
    assert_eq!(verdicts[0].waited_ms, 2_000);
}

#[test]
fn the_name_counts_only_near_the_lines_start() {
    // Begun more than NAME_BEFORE_US before the line: someone else's call,
    // or the last line's.
    let mut call = Call::new();
    call.heard(0.97, 100 * S - NAME_BEFORE_US - 1);
    begun(&mut call, "early", 100 * S);
    let verdicts = take(&mut call, 100 * S + NAME_WAIT_US);
    assert!(!verdicts[0].called.open);
    assert_eq!(verdicts[0].score, None);
    // Begun within it: the name is the line's opening.
    let mut call = Call::new();
    call.heard(0.97, 100 * S - NAME_BEFORE_US);
    begun(&mut call, "opening", 100 * S);
    assert_eq!(
        take(&mut call, 100 * S)[0].called.why,
        Some(CalledWhy::Name)
    );
    // Begun past NAME_WAIT_US into the line: not its opening.
    let mut call = Call::new();
    begun(&mut call, "late", 100 * S);
    call.heard(0.97, 100 * S + NAME_WAIT_US + 1);
    assert!(!take(&mut call, 100 * S + NAME_WAIT_US)[0].called.open);
}

#[test]
fn a_tap_before_the_line_or_while_it_is_judged_calls_it_at_once() {
    let mut call = Call::new();
    call.tapped(95 * S);
    begun(&mut call, "after-a-breath", 100 * S);
    let verdicts = take(&mut call, 100 * S + 100 * MS);
    assert_eq!(verdicts[0].called.why, Some(CalledWhy::Touch));
    assert_eq!(verdicts[0].waited_ms, 100);
    // A tap more than TAPPED_BEFORE_US before is not this line's.
    let mut call = Call::new();
    call.tapped(100 * S - TAPPED_BEFORE_US - 1);
    begun(&mut call, "long-after", 100 * S);
    assert!(take(&mut call, 100 * S + 100 * MS).is_empty());
    // One while the line waits on its name calls it.
    call.tapped(100 * S + 500 * MS);
    assert_eq!(
        take(&mut call, 100 * S + 600 * MS)[0].called.why,
        Some(CalledWhy::Touch)
    );
}

#[test]
fn the_window_after_the_lamps_words_played_to_their_end_calls_at_once() {
    let mut call = Call::new();
    call.said(Went::Did, 100 * S);
    begun(&mut call, "twelve-s-on", 112 * S);
    assert_eq!(
        take(&mut call, 112 * S)[0].called.why,
        Some(CalledWhy::Window)
    );
    begun(&mut call, "at-twenty", 100 * S + WINDOW_US);
    assert_eq!(
        take(&mut call, 100 * S + WINDOW_US)[0].called.why,
        Some(CalledWhy::Window)
    );
    // Past it: a line has to call the lamp again.
    begun(&mut call, "past-it", 100 * S + WINDOW_US + 1);
    assert!(take(&mut call, 100 * S + WINDOW_US + 1).is_empty());
    assert!(
        !take(&mut call, 100 * S + WINDOW_US + 1 + NAME_WAIT_US)[0]
            .called
            .open
    );
}

#[test]
fn words_cut_short_close_the_window_and_a_failed_say_leaves_it() {
    let mut call = Call::new();
    call.said(Went::Did, 100 * S);
    call.said(Went::Failed, 101 * S);
    begun(&mut call, "still-open", 105 * S);
    assert_eq!(
        take(&mut call, 105 * S)[0].called.why,
        Some(CalledWhy::Window)
    );
    // Stopped: the first line after a stop is no follow-on.
    call.said(Went::Cut, 106 * S);
    begun(&mut call, "after-a-stop", 107 * S);
    assert!(take(&mut call, 107 * S).is_empty());
    assert!(!take(&mut call, 107 * S + NAME_WAIT_US)[0].called.open);
}

#[test]
fn a_line_soon_after_a_call_is_the_calls() {
    let mut call = Call::new();
    begun(&mut call, "hey-lamp-the-weather", 100 * S);
    call.heard(0.95, 100 * S);
    assert_eq!(
        take(&mut call, 101 * S)[0].called.why,
        Some(CalledWhy::Name)
    );
    // "… in Hanoi", before the lamp has answered.
    begun(&mut call, "in-hanoi", 104 * S);
    assert_eq!(
        take(&mut call, 104 * S)[0].called.why,
        Some(CalledWhy::Window)
    );
    // A window line carries no call of its own: 15 s from the call itself.
    begun(&mut call, "much-later", 101 * S + CALL_CARRIES_US + 1);
    assert!(take(&mut call, 101 * S + CALL_CARRIES_US + 1).is_empty());
}

#[test]
fn a_line_first_seen_ended_is_not_judged() {
    let mut call = Call::new();
    call.turn("gone", TurnState::Ended, 90 * S);
    call.heard(0.99, 90 * S);
    assert!(take(&mut call, 100 * S).is_empty());
    assert_eq!(call.waiting(), 0);
}

#[test]
fn lines_are_judged_in_the_order_they_began() {
    let mut call = Call::new();
    begun(&mut call, "first", 100 * S);
    begun(&mut call, "second", 101 * S);
    let verdicts = take(&mut call, 104 * S);
    let lines: Vec<&str> = verdicts
        .iter()
        .map(|verdict| verdict.line.as_str())
        .collect();
    assert_eq!(lines, ["first", "second"]);
}

#[test]
fn what_it_remembers_is_bounded() {
    let mut call = Call::new();
    for n in 0..100 {
        call.turn(&format!("l-{n}"), TurnState::Ended, n);
        call.heard(0.5, n);
        call.tapped(n);
    }
    assert_eq!(call.lines.len(), LINES_KEPT);
    assert_eq!(call.hearings.len(), HEARINGS_KEPT);
    assert_eq!(call.taps.len(), TAPS_KEPT);
    // A score that is no number is not kept.
    call.heard(f32::NAN, 200);
    assert_eq!(call.hearings.back(), Some(&(99, 0.5)));
}
