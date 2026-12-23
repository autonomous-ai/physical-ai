use super::*;

const S: u64 = 1_000_000;
const MS: u64 = 1_000;
/// From a line's start until a line nothing calls is judged not called.
const NOTHING_CALLS_US: u64 = NAME_AT_THE_START_US + NAME_SAID_WITHIN_US;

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

/// The one verdict due at `now_us`, and why: None, not called.
fn why(call: &mut Call, now_us: u64) -> Option<CalledWhy> {
    let verdicts = take(call, now_us);
    assert_eq!(verdicts.len(), 1, "{verdicts:?}");
    verdicts[0].called.why
}

#[test]
fn the_name_heard_at_the_bar_calls_the_line_as_soon_as_it_is_read() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    // Nothing yet: the name may still come.
    assert!(take(&mut call, 100 * S + 300 * MS).is_empty());
    assert_eq!(call.waiting(), 1);
    // "Hey Lamp" began 0.2 s into the line, heard as it ended.
    call.heard(0.9375, 100 * S + 200 * MS);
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
    assert_eq!(verdict.score, Some(0.9375));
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
    // The base microphone on 21 Dec: real calls at 0.56 to 0.93.
    call.heard(0.8125, 100 * S + 100 * MS);
    assert!(take(&mut call, 101 * S).is_empty());
    let verdicts = take(&mut call, 100 * S + NOTHING_CALLS_US);
    assert_eq!(verdicts.len(), 1);
    assert_eq!(
        verdicts[0].called,
        Called {
            open: false,
            why: None
        }
    );
    assert_eq!(verdicts[0].score, Some(0.8125));
    assert_eq!(verdicts[0].waited_ms, 3_300);
}

#[test]
fn the_name_counts_from_just_before_the_line_to_its_opening() {
    // Begun more than NAME_BEFORE_US before the line: someone else's call,
    // or the last line's.
    let mut call = Call::new();
    call.heard(0.97, 100 * S - NAME_BEFORE_US - 1);
    begun(&mut call, "early", 100 * S);
    let verdicts = take(&mut call, 100 * S + NOTHING_CALLS_US);
    assert!(!verdicts[0].called.open);
    assert_eq!(verdicts[0].score, None);
    // Begun within it: the name is the line's opening.
    let mut call = Call::new();
    call.heard(0.97, 100 * S - NAME_BEFORE_US);
    begun(&mut call, "opening", 100 * S);
    assert_eq!(why(&mut call, 100 * S), Some(CalledWhy::Name));
    // "Hey, … Lamp." heard 1.93 s in (26 Nov), said 0.8 s after it began,
    // past the 2.5 s: still the line's call.
    let mut call = Call::new();
    begun(&mut call, "hey-pause-lamp", 100 * S);
    assert!(take(&mut call, 102 * S + 700 * MS).is_empty());
    call.heard(0.95, 101 * S + 930 * MS);
    assert_eq!(why(&mut call, 102 * S + 730 * MS), Some(CalledWhy::Name));
    // Begun past NAME_AT_THE_START_US into the line: not its opening.
    let mut call = Call::new();
    begun(&mut call, "late", 100 * S);
    call.heard(0.97, 100 * S + NAME_AT_THE_START_US + 1);
    assert_eq!(why(&mut call, 100 * S + NOTHING_CALLS_US), None);
}

#[test]
fn a_tap_or_a_button_press_before_the_line_or_while_it_is_judged_calls_it() {
    let mut call = Call::new();
    assert!(call.tapped(94 * S, 95 * S, 95 * S + 10 * MS));
    begun(&mut call, "after-a-breath", 100 * S);
    let verdicts = take(&mut call, 100 * S + 100 * MS);
    assert_eq!(verdicts[0].called.why, Some(CalledWhy::Touch));
    assert_eq!(verdicts[0].waited_ms, 100);
    // Let go more than TAPPED_BEFORE_US before: not this line's.
    let mut call = Call::new();
    let long_ago = 100 * S - TAPPED_BEFORE_US - 1;
    assert!(call.tapped(long_ago - 100 * MS, long_ago, long_ago + 10 * MS));
    begun(&mut call, "long-after", 100 * S);
    assert!(take(&mut call, 100 * S + 100 * MS).is_empty());
    // One while the line waits on its name calls it.
    assert!(call.tapped(100 * S + 400 * MS, 100 * S + 500 * MS, 100 * S + 510 * MS));
    assert_eq!(why(&mut call, 100 * S + 600 * MS), Some(CalledWhy::Touch));
}

#[test]
fn a_tap_that_stopped_the_lamps_speech_or_read_late_is_no_call() {
    let mut call = Call::new();
    call.voice(Voice::Speaking, 99 * S);
    // The hand arrives while the lamp speaks: it stops it.
    assert!(!call.tapped(99 * S + 10 * MS, 99 * S + 200 * MS, 99 * S + 210 * MS));
    call.voice(Voice::Listening, 99 * S + 300 * MS);
    // Within STOPPED_SPEECH_US of the last look at it speaking: the same.
    let mut call = Call::new();
    call.voice(Voice::Speaking, 99 * S);
    call.voice(Voice::Listening, 99 * S + 20 * MS);
    assert!(!call.tapped(99 * S + 40 * MS, 99 * S + 200 * MS, 99 * S + 210 * MS));
    // Later, a tap asks it to listen.
    assert!(call.tapped(99 * S + 41 * MS, 99 * S + 200 * MS, 99 * S + 210 * MS));
    // Read TAP_FRESH_US after it was let go: not taken.
    assert!(!call.tapped(90 * S, 90 * S + 100 * MS, 90 * S + 100 * MS + TAP_FRESH_US));
}

#[test]
fn the_window_after_any_of_the_lamps_words_calls_at_once() {
    // "Hey Lamp, what's the weather?", answered, and a follow-up 12 s after
    // the answer: the window, whatever carried the answer.
    let mut call = Call::new();
    call.said(Went::Did, 100 * S);
    begun(&mut call, "twelve-s-on", 112 * S);
    assert_eq!(why(&mut call, 112 * S), Some(CalledWhy::Window));
    begun(&mut call, "at-twenty", 100 * S + WINDOW_US);
    assert_eq!(why(&mut call, 100 * S + WINDOW_US), Some(CalledWhy::Window));
    // Past it: a line has to call the lamp again.
    begun(&mut call, "past-it", 100 * S + WINDOW_US + 1);
    assert!(take(&mut call, 100 * S + WINDOW_US + 1).is_empty());
    assert_eq!(
        why(&mut call, 100 * S + WINDOW_US + 1 + NOTHING_CALLS_US),
        None
    );
}

#[test]
fn a_line_said_over_the_lamps_words_goes_on_with_them() {
    let mut call = Call::new();
    call.voice(Voice::Speaking, 100 * S);
    begun(&mut call, "over-it", 101 * S);
    assert_eq!(why(&mut call, 101 * S), Some(CalledWhy::Window));
}

#[test]
fn a_stop_keeps_the_window_from_where_it_cut_and_ends_the_calls_carry() {
    // The product owner, 27 Nov: "any conversation has a 20s window".
    let mut call = Call::new();
    call.said(Went::Did, 100 * S);
    call.said(Went::Failed, 101 * S);
    call.said(Went::Cut, 110 * S);
    begun(&mut call, "after-a-stop", 125 * S);
    assert_eq!(why(&mut call, 125 * S), Some(CalledWhy::Window));
    // A stop ends the call's carry. After a stop the window from the cut
    // runs longer than the carry would, so only the carry's own state shows
    // it: a call's line ending after the stop starts no carry.
    let mut call = Call::new();
    begun(&mut call, "hey-lamp", 100 * S);
    call.heard(0.95, 100 * S);
    assert_eq!(why(&mut call, 101 * S), Some(CalledWhy::Name));
    assert_eq!(call.called_us, Some(101 * S));
    call.said(Went::Cut, 102 * S);
    assert_eq!(call.called_us, None);
    call.turn("hey-lamp", TurnState::Ended, 103 * S);
    assert_eq!(call.called_us, None);
    assert_eq!(call.words_ended_us, Some(102 * S));
}

#[test]
fn a_line_soon_after_a_calls_end_is_the_calls() {
    let mut call = Call::new();
    begun(&mut call, "hey-lamp-the-weather", 100 * S);
    call.heard(0.95, 100 * S);
    assert_eq!(why(&mut call, 101 * S), Some(CalledWhy::Name));
    // The call's line ends at 103 s: its carry runs from there.
    call.turn("hey-lamp-the-weather", TurnState::Ended, 103 * S);
    // "… in Hanoi", before the lamp has answered.
    begun(&mut call, "in-hanoi", 103 * S + CALL_CARRIES_US);
    assert_eq!(
        why(&mut call, 103 * S + CALL_CARRIES_US),
        Some(CalledWhy::Window)
    );
    // A window line carries no call of its own.
    begun(&mut call, "much-later", 103 * S + CALL_CARRIES_US + 1);
    assert!(take(&mut call, 103 * S + CALL_CARRIES_US + 1).is_empty());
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
    let verdicts = take(&mut call, 105 * S);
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
        assert!(call.tapped(n, n, n));
    }
    assert_eq!(call.lines.len(), LINES_KEPT);
    assert_eq!(call.hearings.len(), HEARINGS_KEPT);
    assert_eq!(call.taps.len(), TAPS_KEPT);
    // A score that is no number is not kept.
    call.heard(f32::NAN, 200);
    assert_eq!(call.hearings.back(), Some(&(99, 0.5)));
}

/// A step that answers `line`, its listening answer as given.
fn step(listening: &str, line: &str) -> ThoughtStep {
    serde_json::from_value(serde_json::json!({
        "id": "s-1", "at_us": 1, "cause": "clock",
        "answers": {"seeing": "", "listening": listening, "people": "", "mood": "",
                    "awareness": "", "thought": "", "habits": "", "selection": "",
                    "learning": ""},
        "actions": [{"kind": "talk", "what": "tell them", "answers": line}],
    }))
    .unwrap()
}

/// The eyes' look at `at_us`: each face's id, whether it is turned to the
/// lamp, its mouth, and what that was judged from.
fn look(call: &mut Call, at_us: u64, faces: &[(&str, bool, &str, &str)]) {
    let faces: Vec<_> = faces
        .iter()
        .map(|(id, facing, state, from)| {
            serde_json::json!({
                "id": id, "xmin": 0.4, "ymin": 0.3, "xmax": 0.5, "ymax": 0.45, "confidence": 1.0,
                "facing": facing, "speaking": {"state": state, "score": 0.1, "from": from},
            })
        })
        .collect();
    let faces: Faces = serde_json::from_value(serde_json::json!({ "faces": faces })).unwrap();
    call.looked(&faces, at_us);
}

/// A 2 s line from 100 s with `faces` seen four times in it, then the
/// stream's `listening` answer 1.5 s after its end: why it was called.
fn no_name(listening: &str, faces: &[(&str, bool, &str, &str)]) -> Option<CalledWhy> {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    for nth in 0..4 {
        look(&mut call, 100 * S + 500 * MS * (nth + 1), faces);
    }
    call.turn("l-1", TurnState::Ended, 102 * S);
    assert!(take(&mut call, 103 * S).is_empty());
    call.thought(&step(listening, "l-1"));
    let mut verdicts = take(&mut call, 103 * S + 500 * MS);
    if verdicts.is_empty() {
        verdicts = take(&mut call, 102 * S + STREAM_WITHIN_US);
    }
    assert_eq!(verdicts.len(), 1, "{verdicts:?}");
    verdicts[0].called.why
}

#[test]
fn a_line_said_to_its_face_is_called_with_no_name_once_the_stream_says_so() {
    let to_it: &[(&str, bool, &str, &str)] = &[("f1", true, "yes", "mesh")];
    let said = "for me: he asks when his meeting is";
    assert_eq!(no_name(said, to_it), Some(CalledWhy::Faced));
    assert_eq!(
        no_name("For me: he asks the time", to_it),
        Some(CalledWhy::Faced)
    );
    // Someone else in view who says nothing changes nothing.
    let with_another = [("f1", true, "yes", "mesh"), ("f2", true, "no", "mesh")];
    assert_eq!(no_name(said, &with_another), Some(CalledWhy::Faced));
}

#[test]
fn no_noise_calls_the_lamp_without_its_name() {
    let said = "for me: he asks when his meeting is";
    for (why, listening, faces) in [
        (
            "the stream doesn't say it is for the lamp",
            "he asks when his meeting is",
            &[("f1", true, "yes", "mesh")][..],
        ),
        (
            "the stream says it is not",
            "not for me: he is on a call",
            &[("f1", true, "yes", "mesh")],
        ),
        ("they look away", said, &[("f1", false, "yes", "mesh")]),
        (
            "they face it, their mouth still: another desk's voice",
            said,
            &[("f1", true, "no", "mesh")],
        ),
        (
            "two people speak",
            said,
            &[("f1", true, "yes", "mesh"), ("f2", true, "yes", "mesh")],
        ),
        (
            "someone else speaks, turned away",
            said,
            &[("f1", true, "yes", "mesh"), ("f2", false, "yes", "mesh")],
        ),
        ("nobody is in view", said, &[]),
    ] {
        assert_eq!(no_name(listening, faces), None, "{why}");
    }
}

#[test]
fn only_a_line_said_to_its_face_waits_for_the_stream() {
    // Nobody seen: judged as before, 3.3 s after its start.
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    assert_eq!(why(&mut call, 100 * S + NOTHING_CALLS_US), None);
    // Said to its face, and the stream never answers: not called, 8 s after
    // its end, and a step later than that changes nothing.
    let mut call = Call::new();
    begun(&mut call, "l-2", 100 * S);
    for nth in 0..4 {
        let at_us = 100 * S + 500 * MS * (nth + 1);
        look(&mut call, at_us, &[("f1", true, "yes", "mesh")]);
    }
    call.turn("l-2", TurnState::Ended, 102 * S);
    assert!(take(&mut call, 100 * S + NOTHING_CALLS_US).is_empty());
    assert!(take(&mut call, 102 * S + STREAM_WITHIN_US - 1).is_empty());
    assert_eq!(why(&mut call, 102 * S + STREAM_WITHIN_US), None);
    call.thought(&step("for me: hello", "l-2"));
    assert!(take(&mut call, 112 * S).is_empty());
}

#[test]
fn a_glance_at_it_mid_talk_or_a_step_for_another_line_calls_nothing() {
    // Two looks of seven turned to the lamp: talking past it.
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    for nth in 0..7 {
        let at_us = 100 * S + 300 * MS * nth;
        look(&mut call, at_us, &[("f1", nth < 2, "yes", "mesh")]);
    }
    call.turn("l-1", TurnState::Ended, 102 * S);
    call.thought(&step("for me: hello", "l-1"));
    assert_eq!(why(&mut call, 104 * S), None);
    // The step answers another line.
    let mut call = Call::new();
    begun(&mut call, "l-2", 100 * S);
    for nth in 0..4 {
        let at_us = 100 * S + 500 * MS * (nth + 1);
        look(&mut call, at_us, &[("f1", true, "yes", "mesh")]);
    }
    call.turn("l-2", TurnState::Ended, 102 * S);
    call.thought(&step("for me: hello", "l-9"));
    assert_eq!(why(&mut call, 102 * S + STREAM_WITHIN_US), None);
}

#[test]
fn the_name_still_calls_a_line_said_to_its_face_at_once() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    look(
        &mut call,
        100 * S + 500 * MS,
        &[("f1", true, "yes", "mesh")],
    );
    call.heard(0.95, 100 * S + 200 * MS);
    assert_eq!(why(&mut call, 100 * S + 900 * MS), Some(CalledWhy::Name));
}

/// Line A, 2 s, said to the lamp's face, then a short line B from
/// `gap_ms` after it; `looks` are when the same face is still seen speaking,
/// after B's start. The stream's step answers B: why B was called.
fn right_after(gap_ms: u64, looks_ms: &[u64]) -> Option<CalledWhy> {
    let to_it: &[(&str, bool, &str, &str)] = &[("f1", true, "yes", "mesh")];
    let mut call = Call::new();
    begun(&mut call, "a", 100 * S);
    for nth in 1..=8 {
        look(&mut call, 100 * S + 250 * MS * nth, to_it);
    }
    call.turn("a", TurnState::Ended, 102 * S);
    let b_us = 102 * S + gap_ms * MS;
    begun(&mut call, "b", b_us);
    for at_ms in looks_ms {
        look(&mut call, b_us + at_ms * MS, to_it);
    }
    call.turn("b", TurnState::Ended, b_us + 700 * MS);
    call.thought(&step("for me: he asks the time", "b"));
    let verdicts = take(&mut call, b_us + 20 * S);
    let b = verdicts.iter().find(|verdict| verdict.line == "b");
    b.expect("a verdict on b").called.why
}

#[test]
fn a_short_line_is_not_taken_for_the_words_of_whoever_spoke_before_it() {
    // Someone out of view says B: every look is from before it.
    assert_eq!(right_after(300, &[]), None);
    // Or in it, while the mouth still shows A's last second.
    assert_eq!(right_after(300, &[100, 350, 600]), None);
    // The same person goes on: seen speaking past A's last second.
    assert_eq!(
        right_after(300, &[100, 350, 600, 850]),
        Some(CalledWhy::Faced)
    );
}

/// A line of `ms` from one person alone at the lamp, turned to it, looked at
/// every 250 ms: the eyes take them as speaking from the sound until
/// `lips_ms` into it, when their lips are read not to match (none: they do).
/// The line ends 0.75 s after its last sound. Why it was called.
fn alone_at_the_lamp(ms: u64, lips_ms: Option<u64>) -> Option<CalledWhy> {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    let end_ms = ms + 750;
    for at_ms in (0..=end_ms + 500).step_by(250) {
        // The eyes hold a line open 0.5 s past its last sound.
        let speaks = at_ms <= ms + 500 && lips_ms.is_none_or(|lips_ms| at_ms < lips_ms);
        let (state, from) = if speaks {
            ("yes", "heard")
        } else {
            ("no", "mesh")
        };
        look(
            &mut call,
            100 * S + at_ms * MS,
            &[("f1", true, state, from)],
        );
    }
    call.turn("l-1", TurnState::Ended, 100 * S + end_ms * MS);
    call.thought(&step("for me: he asks the time", "l-1"));
    let verdicts = take(&mut call, 120 * S);
    assert_eq!(verdicts.len(), 1, "{verdicts:?}");
    verdicts[0].called.why
}

#[test]
fn someone_alone_at_the_lamp_is_called_with_no_name() {
    // As the product's eyes say it: always from the sound, with their lips
    // matching it.
    for ms in [500, 1000, 1500, 2500, 5000] {
        assert_eq!(
            alone_at_the_lamp(ms, None),
            Some(CalledWhy::Faced),
            "{ms} ms"
        );
    }
}

#[test]
fn another_desks_voice_is_not_taken_for_the_one_alone_at_the_lamp() {
    // Their lips are read not to match, 1.25 s or 1.75 s into the line.
    for (ms, lips_ms) in [(2000, 1250), (2500, 1250), (3000, 1750), (6000, 1750)] {
        assert_eq!(alone_at_the_lamp(ms, Some(lips_ms)), None, "{ms} ms");
    }
    // Lips that never matched, from the start: the line before's verdict,
    // carried.
    assert_eq!(alone_at_the_lamp(1000, Some(0)), None);
    // The rule's limit: a line up to about twice as long as the lips take
    // to read still counts, and only the stream's `for me:` stops it.
    assert_eq!(alone_at_the_lamp(2000, Some(1750)), Some(CalledWhy::Faced));
}
