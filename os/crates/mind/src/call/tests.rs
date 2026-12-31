use super::*;
use pai_msgs::{CallOpen, HeardBy, HeardSound, HearingTurn};

const S: u64 = 1_000_000;
const MS: u64 = 1_000;
/// From a line's start until a line nothing calls is judged not called.
/// These lines' ends are never said.
const NOTHING_CALLS_US: u64 = LINE_LONGEST_US;

/// A line begun at `start_us`, seen speaking.
/// A stop word heard, over what the lamp is at, as `pai-stop` says it.
fn stop_heard(call: &mut Call, word: Option<CallKind>, now_us: u64) -> bool {
    let over = StopOver {
        words: call.speaks(),
        r#move: call.acts(now_us),
    };
    call.stop_heard(word, over, now_us, now_us)
}

fn begun(call: &mut Call, line: &str, start_us: u64) {
    call.turn(line, TurnState::Speaking, start_us);
}

/// The verdicts due at `now_us`, each checked as the contract checks it, but
/// for the settled ones, which only repeat ([`settled_of`]).
fn take(call: &mut Call, now_us: u64) -> Vec<CallVerdict> {
    let mut verdicts = call.take(now_us);
    for verdict in &verdicts {
        assert_eq!(verdict.check(), Ok(()), "{verdict:?}");
    }
    verdicts.retain(|verdict| !verdict.settled);
    verdicts
}

/// The settled verdict due at `now_us`, said after every other.
fn settled_of(call: &mut Call, now_us: u64) -> CallVerdict {
    let verdicts = call.take(now_us);
    let settled = verdicts.iter().filter(|verdict| verdict.settled).count();
    assert_eq!(settled, 1, "{verdicts:?}");
    let last = verdicts.last().unwrap().clone();
    assert!(last.settled && last.check() == Ok(()), "{last:?}");
    last
}

/// The one line to ask the model about, and its answer.
fn answer(call: &mut Call, line: &str, answer: Answer) {
    assert_eq!(call.to_ask(), [line]);
    call.answered(line, answer);
}

/// The voice asks no model about a line before this: every line gets one, as
/// soon as its words and its call are known, whatever it asked.
#[test]
fn each_line_gets_one_settled_verdict() {
    for (said, kind) in [
        ("Stop.", Some(CallKind::Stop)),
        ("Wait.", Some(CallKind::Pause)),
        ("Stop the timer.", None),
        ("Never mind, make it blue.", None),
        ("What time is it?", None),
    ] {
        let mut call = Call::new();
        call.voice(Voice::Speaking, 99 * S);
        begun(&mut call, "l-1", 100 * S);
        assert!(call.take(100 * S + MS).iter().all(|said| !said.settled));
        words(&mut call, "l-1", said, 102 * S);
        if kind.is_none() {
            assert!(call.take(102 * S).iter().all(|said| !said.settled));
            answer(&mut call, "l-1", Answer::ForTheLamp);
        }
        let told = settled_of(&mut call, 102 * S);
        assert_eq!((told.line.as_str(), told.kind), ("l-1", kind), "{said}");
        assert_eq!(told.called.open, kind.is_none(), "{said}");
        words(&mut call, "l-1", said, 103 * S);
        assert!(call.take(103 * S).is_empty(), "{said}: once");
    }
}

/// A sound with no word in it is nobody's call, over the lamp's words too, and nobody is asked
/// about it (the test lamp, 24 Dec 16:55: at least 26 such sounds settled as called, each an
/// invitation to answer). The name heard in it or a tap still calls.
#[test]
fn a_sound_with_no_words_in_it_is_never_asked_about() {
    let over = || {
        let mut call = Call::new();
        call.voice(Voice::Speaking, 99 * S);
        begun(&mut call, "l-1", 100 * S);
        call
    };
    let mut call = over();
    assert!(take(&mut call, 100 * S).is_empty());
    call.words(&no_words("l-1", 100 * S), 102 * S);
    let told = settled_of(&mut call, 102 * S);
    assert_eq!((told.called.open, told.kind), (false, None));
    assert!(call.to_ask().is_empty());
    let mut named = over();
    named.heard(0.95, 100 * S, 0);
    named.words(&no_words("l-1", 100 * S), 102 * S);
    // Something sounded like its name, and nobody said a word: it looked up, and that was all.
    let told = settled_of(&mut named, 102 * S);
    assert_eq!((told.called.open, told.kind), (false, None));
    let mut tapped = Call::new();
    tapped.tapped(98 * S, 98 * S + 100 * MS, 98 * S + 200 * MS);
    begun(&mut tapped, "l-1", 100 * S);
    tapped.words(&no_words("l-1", 100 * S), 102 * S);
    let told = settled_of(&mut tapped, 102 * S);
    assert_eq!(told.called.why, Some(CalledWhy::Touch));
}

/// A line neither its name nor a hand calls is asked about once, when its words are in, and is
/// settled by the answer. It waits as long as the answer takes.
#[test]
fn a_line_nothing_calls_is_asked_about_and_settled_by_the_answer() {
    for (said, open) in [
        (Answer::ForTheLamp, true),
        (Answer::NotForIt, false),
        (Answer::NobodyKnows, false),
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.turn("l-1", TurnState::Ended, 101 * S);
        assert!(take(&mut call, 101 * S).is_empty());
        assert!(call.to_ask().is_empty(), "its words aren't in");
        words(&mut call, "l-1", "Is it raining?", 102 * S);
        // Said at once, so the voice doesn't hold its turn for the answer.
        let early = take(&mut call, 102 * S);
        assert_eq!(early.len(), 1);
        assert!(!early[0].called.open && early[0].kind.is_none());
        assert_eq!(call.to_ask(), ["l-1"]);
        assert!(
            call.take(200 * S).is_empty() && call.to_ask().is_empty(),
            "once"
        );
        // Another line's answer is not its own.
        call.answered("l-9", Answer::ForTheLamp);
        assert!(call.take(200 * S).is_empty());
        call.answered("l-1", said);
        let told = settled_of(&mut call, 201 * S);
        assert_eq!(told.called.open, open, "{said:?}");
        assert_eq!(told.called.why, open.then_some(CalledWhy::ForMe));
        // The first answer stands.
        call.answered("l-1", Answer::ForTheLamp);
        assert!(call.take(202 * S).is_empty(), "{said:?}");
    }
}

/// A sound starts the turn at once. The spelling question holds only
/// the settled verdict, even when the judge cannot answer it.
#[test]
fn a_name_by_sound_starts_at_once_and_keeps_its_verdict() {
    for said in [Answer::ByName, Answer::ForTheLamp, Answer::NobodyKnows] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.99, 100 * S, 0);
        let early = take(&mut call, 101 * S);
        assert_eq!(early[0].kind, Some(CallKind::Start));
        assert!(!early[0].name_confirmed);
        words(&mut call, "l-1", "Hey Lap.", 102 * S);
        assert!(call.take_for_talk(102 * S, |_| true).is_empty());
        assert!(call.take(103 * S).is_empty());
        answer(&mut call, "l-1", said);
        let settled = settled_of(&mut call, 104 * S);
        assert_eq!(settled.called.why, Some(CalledWhy::Name));
        assert_eq!(settled.name_confirmed, said == Answer::ByName);
        assert_eq!(settled.check(), Ok(()));
        assert!(call.take(105 * S).is_empty());
    }
}

/// The judge sees the actual addressee before the talk gets a line.
#[test]
fn another_persons_name_is_not_a_call_to_the_lamp() {
    let words = "Hey Lynn, can you pass me that?";
    let heard = final_line("l-1", words, 100 * S);
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.words(&heard, 102 * S);
    take(&mut call, 102 * S);
    answer(&mut call, "l-1", Answer::NotForIt);
    let verdict = settled_of(&mut call, 103 * S);
    assert_eq!(crate::aloud::ours(&verdict), None);
    assert_eq!(heard.words.as_deref(), Some(words));
}

/// The lamp's words a moment ago, a line over them, a call just before: each is for the model to
/// weigh, and none calls a line or keeps one from being asked about.
#[test]
fn what_went_before_a_line_calls_nothing_by_itself() {
    let after_its_words = || {
        let mut call = Call::new();
        spoke_until(&mut call, 99 * S);
        call
    };
    let over_its_words = || {
        let mut call = Call::new();
        call.voice(Voice::Speaking, 99 * S);
        call
    };
    let after_a_call = || {
        let mut call = Call::new();
        begun(&mut call, "l-0", 97 * S);
        call.heard(0.95, 97 * S, 0);
        words(&mut call, "l-0", "Hey Lamp.", 98 * S);
        assert!(settled_of(&mut call, 98 * S).called.open);
        call
    };
    let before: [fn() -> Call; 3] = [after_its_words, over_its_words, after_a_call];
    for (case, before) in before.into_iter().enumerate() {
        let mut call = before();
        begun(&mut call, "l-1", 100 * S);
        assert!(take(&mut call, 100 * S).is_empty(), "{case}");
        words(&mut call, "l-1", "And tomorrow?", 102 * S);
        assert_eq!(said(&mut call, 102 * S), waits("l-1"), "{case}");
        answer(&mut call, "l-1", Answer::ForTheLamp);
        assert_eq!(why(&mut call, 102 * S), Some(CalledWhy::ForMe), "{case}");
    }
}

/// Its words' line says who opened it: a fact, that calls it.
#[test]
fn a_line_a_computer_or_a_hand_opened_is_called_for_that() {
    for (opened, why) in [
        (OpenedBy::Computer, CalledWhy::Computer),
        (OpenedBy::Typed, CalledWhy::Typed),
        (OpenedBy::Touch, CalledWhy::Touch),
    ] {
        let mut call = Call::new();
        let line = HearingLine {
            opened: Some(opened),
            ..final_line("l-1", "What time is it?", 100 * S)
        };
        call.words(&line, 102 * S);
        assert_eq!(settled_of(&mut call, 102 * S).called.why, Some(why));
    }
}

/// The lamp turns to who calls it by name, in a conversation too, and at
/// once: not after the words.
#[test]
fn the_name_over_the_lamps_words_is_a_start_as_soon_as_it_is_heard() {
    let mut call = Call::new();
    call.voice(Voice::Speaking, 99 * S);
    begun(&mut call, "l-1", 100 * S);
    assert!(take(&mut call, 100 * S + MS).is_empty());
    call.heard(0.95, 100 * S + 100 * MS, 0);
    let named = take(&mut call, 101 * S);
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].kind, Some(CallKind::Start));
    assert_eq!(named[0].called.why, Some(CalledWhy::Name));
    assert!(take(&mut call, 101 * S + MS).is_empty(), "once");
    words(&mut call, "l-1", "Hey Lamp, what time is it?", 102 * S);
    assert_eq!(settled_of(&mut call, 102 * S).kind, Some(CallKind::Start));
}

/// A hearing that couldn't say which is settled by the words, and a line that
/// asked more than the stop heard in it is settled as a request.
#[test]
fn the_words_settle_what_the_model_heard() {
    for (said, kind, open) in [
        ("Stop.", Some(CallKind::Stop), false),
        ("Wait.", Some(CallKind::Pause), false),
        ("Stop, what time is it?", None, true),
    ] {
        let mut call = Call::new();
        call.voice(Voice::Speaking, 99 * S);
        begun(&mut call, "l-1", 100 * S);
        stop_heard(&mut call, None, 100 * S + 500 * MS);
        assert!(call.take(100 * S + 500 * MS).is_empty(), "not known yet");
        words(&mut call, "l-1", said, 102 * S);
        if open {
            take(&mut call, 102 * S);
            answer(&mut call, "l-1", Answer::ForTheLamp);
        }
        let told = settled_of(&mut call, 102 * S);
        assert_eq!((told.kind, told.called.open), (kind, open), "{said}");
    }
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
    call.heard(0.9375, 100 * S + 200 * MS, 0);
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
    call.heard(0.8125, 100 * S + 100 * MS, 0);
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
    assert_eq!(verdicts[0].waited_ms, 60_000);
}

#[test]
fn the_name_counts_from_just_before_the_line_until_it_ends() {
    // Begun more than NAME_BEFORE_US before the line: someone else's call,
    // or the last line's.
    let mut call = Call::new();
    call.heard(0.97, 100 * S - NAME_BEFORE_US - 1, 0);
    begun(&mut call, "early", 100 * S);
    let verdicts = take(&mut call, 100 * S + NOTHING_CALLS_US);
    assert!(!verdicts[0].called.open);
    assert_eq!(verdicts[0].score, None);
    // Begun within it: the name is the line's opening.
    let mut call = Call::new();
    call.heard(0.97, 100 * S - NAME_BEFORE_US, 0);
    begun(&mut call, "opening", 100 * S);
    assert_eq!(why(&mut call, 100 * S), Some(CalledWhy::Name));
    // "Hey, … Lamp." heard 1.93 s in (26 Nov), said 0.8 s after it began,
    // past the 2.5 s: still the line's call.
    let mut call = Call::new();
    begun(&mut call, "hey-pause-lamp", 100 * S);
    assert!(take(&mut call, 102 * S + 700 * MS).is_empty());
    call.heard(0.95, 101 * S + 930 * MS, 0);
    assert_eq!(why(&mut call, 102 * S + 730 * MS), Some(CalledWhy::Name));
    // Still in the same line, however long a radio has been speaking.
    let mut call = Call::new();
    begun(&mut call, "late", 100 * S);
    call.heard(0.97, 110 * S, 0);
    assert_eq!(why(&mut call, 111 * S), Some(CalledWhy::Name));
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

/// Told so to the ring, from when the hand left for as long as a line may begin that the tap calls (`call/open`).
#[test]
fn after_a_tap_the_ear_is_open_for_as_long_as_the_tap_calls_a_line() {
    let mut call = Call::new();
    assert_eq!(call.open(94 * S), None);
    assert!(call.tapped(94 * S, 95 * S, 95 * S + 10 * MS));
    let open = call.open(95 * S + 10 * MS).unwrap();
    let until_us = 95 * S + TAPPED_BEFORE_US;
    assert_eq!(
        (open.why, open.since_us, open.until_us),
        (CalledWhy::Touch, 95 * S, until_us)
    );
    assert_eq!(call.open(until_us - 1), Some(open));
    assert_eq!(call.open(until_us), None);
    begun(&mut call, "at-the-last", until_us - 1);
    assert_eq!(why(&mut call, until_us + 100 * MS), Some(CalledWhy::Touch));
}

/// Both programs, on a lamp that somebody sent to sleep: touched at three in the night, what then wakes it? The first verdict
/// is said as the line begins, "called by touch, open", also of a cough and of a "stop" (Reviewer 4, #13006).
#[test]
fn after_a_touch_in_its_sleep_only_words_to_the_lamp_wake_it() {
    // `rings`: an alarm has begun since the touch. A "stop" with nothing to stop is said to the lamp like any other word.
    for (said, rings, wakes) in [
        (None, false, false),
        (None, true, false),
        (Some("Stop."), true, false),
        (Some("Wait."), true, false),
        (Some("Stop."), false, true),
        (Some("What time is it?"), false, true),
        (Some("What time is it?"), true, true),
    ] {
        let mut gate = pai_gate::Gate::new();
        let (began, left) = (99 * S, 99 * S + 100 * MS);
        gate.controls(&slide_open(), left);
        gate.muted(pai_gate::Mute::PutToSleep);
        let mut call = Call::new();
        assert!(call.tapped(began, left, left + 10 * MS));
        gate.touched(&head_tap(began, left), left + 10 * MS);
        let ear = |call: &Call, now_us: u64| CallOpen {
            open: call.open(now_us),
        };
        gate.ear(&ear(&call, left + 20 * MS), left + 20 * MS);
        assert!(gate.senses(left + 20 * MS).open, "{said:?} {rings}");
        let turn = |state, words| HearingTurn {
            line: "l-1".into(),
            state,
            since_us: 100 * S,
            request: None,
            words,
            began_after: false,
        };
        if rings {
            call.voice(Voice::Speaking, 99 * S + 500 * MS);
            gate.voice(pai_msgs::VoiceState::of(Voice::Speaking), 99 * S + 500 * MS);
        }
        begun(&mut call, "l-1", 100 * S);
        gate.turn(&turn(TurnState::Speaking, None), 100 * S);
        let mut first = 0;
        for at in [100 * S + 100 * MS, 101 * S] {
            for verdict in call.take(at) {
                first += usize::from(verdict.called.open && !verdict.settled);
                gate.verdict(&verdict, at);
            }
            assert!(
                !gate.spoken_awake(),
                "{said:?} {rings}: before anybody knows"
            );
        }
        assert_eq!(first, 1, "{said:?} {rings}: the mind's first word");
        let at = 102 * S;
        gate.turn(&turn(TurnState::Ended, Some(said.is_some())), at);
        match said {
            Some(said) => words(&mut call, "l-1", said, at),
            None => call.words(&no_words("l-1", 100 * S), at),
        }
        for verdict in call.take(at) {
            gate.verdict(&verdict, at);
        }
        assert_eq!(gate.spoken_awake(), wakes, "{said:?} {rings}");
        // Whatever it was, its ears aren't left open by it once the touch is over.
        gate.controls(&slide_open(), 120 * S);
        gate.ear(&ear(&call, 120 * S), 120 * S);
        assert!(!gate.senses(120 * S).open, "{said:?} {rings}");
    }
}

fn slide_open() -> pai_msgs::ControlsState {
    let stamp =
        |sequence| serde_json::json!({"clock_id": "boot", "at_us": 10, "sequence": sequence});
    serde_json::from_value(serde_json::json!({
        "stamp": stamp(1), "session_id": "controls", "enabled": true, "ready": true, "fault": null, "buttons": [],
        "head_active": false, "base_ready": true, "base_held_us": null, "base_tier": "none", "latest_stop": null,
        "latest_mute": null, "event_sequence": 0, "rejected_inputs": 0, "no_privacy_slide": false,
        "privacy": {"stamp": stamp(1), "reader_session_id": "reader", "muted": false, "fault": null},
    }))
    .unwrap()
}

fn head_tap(began_us: u64, left_us: u64) -> pai_msgs::TouchEvent {
    serde_json::from_value(serde_json::json!({
        "stamp": {"clock_id": "boot", "at_us": left_us, "sequence": 7}, "session_id": "controls",
        "reader_session_id": "reader", "enabled": true, "source": "head", "name": "head", "contact_id": 3,
        "gesture": "tap", "when_speaking": "stop", "when_quiet": "attend", "when_asleep": null,
        "began_us": began_us, "observed_us": left_us, "released_us": left_us, "active_mask": 0, "active_names": [],
        "position": null, "toward_pad": null, "distance": 0.0, "speed": 0.0,
    }))
    .unwrap()
}

#[test]
fn a_tap_that_stopped_the_lamps_speech_or_read_late_is_no_call() {
    let mut call = Call::new();
    call.voice(Voice::Speaking, 99 * S);
    // The hand arrives while the lamp speaks, and the gate asks a stop for it.
    call.gate_stopped(99 * S + 10 * MS);
    assert!(!call.tapped(99 * S + 10 * MS, 99 * S + 200 * MS, 99 * S + 210 * MS));
    assert_eq!(call.open(99 * S + 210 * MS), None, "it opened nothing");
    call.voice(Voice::Listening, 99 * S + 300 * MS);
    // One said as the hand lay there: the gate asks none for the hand then, and it calls nothing either.
    call.gate_stopped(99 * S + 500 * MS);
    assert!(!call.tapped(99 * S + 400 * MS, 99 * S + 600 * MS, 99 * S + 610 * MS));
    // Later, a tap asks it to listen.
    assert!(call.tapped(99 * S + 501 * MS, 99 * S + 700 * MS, 99 * S + 710 * MS));
    // Read TAP_FRESH_US after it was let go: not taken.
    assert!(!call.tapped(90 * S, 90 * S + 100 * MS, 90 * S + 100 * MS + TAP_FRESH_US));
}

#[test]
fn a_line_first_seen_ended_is_not_judged() {
    let mut call = Call::new();
    call.turn("gone", TurnState::Ended, 90 * S);
    call.heard(0.99, 90 * S, 0);
    assert!(take(&mut call, 100 * S).is_empty());
    assert_eq!(call.waiting(), 0);
}

#[test]
fn lines_are_judged_in_the_order_they_began() {
    let mut call = Call::new();
    begun(&mut call, "first", 100 * S);
    begun(&mut call, "second", 101 * S);
    let verdicts = take(&mut call, 101 * S + NOTHING_CALLS_US);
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
        call.heard(0.5, n, 0);
        assert!(call.tapped(n, n, n));
    }
    assert_eq!(call.lines.len(), LINES_KEPT);
    assert_eq!(call.hearings.len(), HEARINGS_KEPT);
    assert_eq!(call.taps.len(), TAPS_KEPT);
    // A score that is no number is not kept.
    call.heard(f32::NAN, 200, 0);
    assert_eq!(call.hearings.back(), Some(&(99, 0.5)));
}

/// The name, heard as late as the answer, still calls a line that nearly has it.
#[test]
fn the_name_calls_a_line_the_model_said_no_to() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    words(&mut call, "l-1", "Hey, Lap, what time is it?", 102 * S);
    take(&mut call, 102 * S);
    answer(&mut call, "l-1", Answer::NotForIt);
    call.heard(0.95, 100 * S, 0);
    assert_eq!(why(&mut call, 103 * S), Some(CalledWhy::Name));
}

#[test]
fn a_line_whose_words_never_come_is_given_up() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    // Still being said: it waits, however long.
    assert!(take(&mut call, 120 * S).is_empty());
    assert!(call.to_ask().is_empty());
    assert_eq!(why(&mut call, 100 * S + LINE_LONGEST_US), None);
}

#[test]
fn what_comes_after_a_line_while_it_waits_never_calls_it() {
    let asked_about = || {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.turn("l-1", TurnState::Ended, 102 * S);
        words(&mut call, "l-1", "Pass me the salt.", 103 * S);
        assert_eq!(said(&mut call, 103 * S), waits("l-1"));
        call
    };
    // The lamp says something of its own, 2 s after the line ended.
    let mut call = asked_about();
    spoke_until(&mut call, 104 * S);
    assert!(take(&mut call, 104 * S).is_empty());
    // A hand on it, for the next line: that one is called, not this.
    let mut call = asked_about();
    assert!(call.tapped(104 * S, 104 * S + 200 * MS, 104 * S + 210 * MS));
    assert!(take(&mut call, 104 * S + 300 * MS).is_empty());
    begun(&mut call, "l-2", 105 * S);
    let verdicts = take(&mut call, 105 * S);
    assert_eq!(verdicts.len(), 1, "{verdicts:?}");
    assert_eq!(verdicts[0].line, "l-2");
    assert_eq!(verdicts[0].called.why, Some(CalledWhy::Touch));
    // Another line, called by its name.
    let mut call = asked_about();
    begun(&mut call, "l-2", 105 * S);
    call.heard(0.95, 105 * S, 0);
    assert_eq!(why(&mut call, 106 * S), Some(CalledWhy::Name));
    answer(&mut call, "l-1", Answer::NotForIt);
    assert_eq!(why(&mut call, 107 * S), None);
}

/// A line's words, once it is over.
fn words(call: &mut Call, line: &str, words: &str, now_us: u64) {
    call.words(&final_line(line, words, now_us - S), now_us);
}

/// The lamp speaks for a second, until `end_us`.
fn spoke_until(call: &mut Call, end_us: u64) {
    call.voice(Voice::Speaking, end_us - S);
    call.voice(Voice::Listening, end_us);
}

/// As [`said`]: its words are read, and only the model can still call it.
fn waits(line: &str) -> Vec<(String, bool, Option<CallKind>)> {
    vec![(line.to_owned(), false, None)]
}

/// A line over, begun at `start_us`, with its words.
fn final_line(line: &str, words: &str, start_us: u64) -> HearingLine {
    HearingLine {
        name_in_line: None,
        words_before_name: false,
        since_name: false,
        another_voice: false,
        line: line.into(),
        r#final: true,
        called: Called {
            open: false,
            why: None,
        },
        who: None,
        face: None,
        seen_by: None,
        not_by: Vec::new(),
        faced: false,
        start_us,
        words: Some(words.into()),
        until_us: None,
        voices: Vec::new(),
        person_sure: None,
        sound: None,
        opened: None,
        care: false,
        harm: false,
        cut_answer: false,
        words_unknown: false,
        again: None,
        language: None,
        other_reading: None,
        first_words: None,
    }
}

/// `l-1` over since 102 s, as one of its two readings has it.
fn read_as(call: &mut Call, words: &str, before_name: bool, again: ReadAgain) {
    let heard = HearingLine {
        words_before_name: before_name,
        again: Some(again),
        ..final_line("l-1", words, 100 * S)
    };
    assert_eq!(heard.check(), Ok(()));
    call.words(&heard, 102 * S);
}

/// The lamp, 28 Dec 10:47, in a talking office: called by its name, clearly heard, and the first reader made "Amen" of it.
/// The better words came 19 ms behind those, and reached only the talk: it was taken for a person's and never answered.
#[test]
fn a_call_is_judged_by_the_better_words_that_come_behind_the_first() {
    let (first, better) = (
        "Amen. Look to your left. Please.",
        "Hey, Lamp. Look to your left, please.",
    );
    for asked in [true, false] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.95, 100 * S, 0);
        read_as(&mut call, first, true, ReadAgain::Coming);
        if asked {
            assert!(call.take(102 * S).iter().all(|said| !said.settled));
            assert_eq!(call.to_ask(), ["l-1"]);
            // What is said of them settles nothing: the better ones are still to come.
            call.answered("l-1", Answer::NotForIt);
            assert!(call.take(102 * S).iter().all(|said| !said.settled));
        }
        read_as(&mut call, better, false, ReadAgain::Better);
        assert!(!call.still_asks("l-1", Question::Whom { better: false }));
        let told = settled_of(&mut call, 102 * S);
        assert_eq!(told.called.why, Some(CalledWhy::Name));
        assert!(call.to_ask().is_empty(), "its name needs no model");
    }
}

/// A verdict belongs to its words: with others in the better reading they are asked about, with the same ones what was
/// said stands, and where none come the first ones are all there is.
#[test]
fn the_model_settles_a_line_by_its_better_words() {
    let first = "Can it fly?";
    let start = || {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        read_as(&mut call, first, false, ReadAgain::Coming);
        call.take(102 * S);
        answer(&mut call, "l-1", Answer::ForTheLamp);
        assert!(call.take(102 * S).iter().all(|said| !said.settled));
        call
    };
    let mut other = start();
    read_as(&mut other, "Can I try?", false, ReadAgain::Better);
    // The first reading once more takes nothing back.
    read_as(&mut other, first, false, ReadAgain::Coming);
    assert!(other.take(102 * S).iter().all(|said| !said.settled));
    assert!(other.goes_by_better("l-1"));
    assert!(other.still_asks("l-1", Question::Whom { better: true }));
    answer(&mut other, "l-1", Answer::NotForIt);
    assert!(!settled_of(&mut other, 102 * S).called.open);
    let mut same = start();
    read_as(&mut same, "can it, fly?", false, ReadAgain::Better);
    let mut none = start();
    none.no_better_words("l-1");
    for call in [&mut same, &mut none] {
        let told = settled_of(call, 102 * S);
        assert_eq!(told.called.why, Some(CalledWhy::ForMe));
        assert!(call.to_ask().is_empty());
    }
}

/// The better reader is worse at the lamp's own name: of 62 calls it had no name in, 61 were calls. So it takes none back.
#[test]
fn the_better_words_take_no_name_back() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    read_as(
        &mut call,
        "Hey Lamp, what day is it?",
        false,
        ReadAgain::Coming,
    );
    read_as(
        &mut call,
        "Hey, ma'am. What day is it?",
        false,
        ReadAgain::Better,
    );
    let told = settled_of(&mut call, 102 * S);
    assert_eq!(told.called.why, Some(CalledWhy::Name));
    assert!(call.to_ask().is_empty());
}

/// The name that a reading of the open line began with stands, whichever reader writes the end, and however much was said since: of 34 lines
/// that lost it so in the lists every one was for the lamp, and nine got no answer (29 Dec, #13165). Where the end has the name too, or others
/// spoke before it, its own words say what it was, and a lamp only spoken of is no name.
#[test]
fn a_name_read_while_the_line_was_open_stands_at_its_end() {
    let better = Some(ReadAgain::Better);
    let day = "Hey Lamp, what day is it?";
    let job = "Hey, Lamp. I didn't get the job.";
    for (readings, end, others_before, named) in [
        (
            vec![(day, None), ("Hey, ma'am. What day is it?", better)],
            "Hey, ma'am. What day is it?",
            false,
            true,
        ),
        (
            vec![(day, None), ("Hey, ma'am. What day is it?", better)],
            "Ma'am, what day is it now?",
            false,
            true,
        ),
        (
            vec![("Hey, Lamp.", None), (job, None)],
            "Hey, ma'am. I didn't get the job.",
            false,
            true,
        ),
        (
            vec![(job, None)],
            "Hey, ma'am. I didn't get the job.",
            true,
            false,
        ),
        (
            vec![("Hey, Lamp.", None)],
            "Hey, that lamp is ugly.",
            false,
            false,
        ),
        (
            vec![("The lamp is broken.", None)],
            "The ramp is broken.",
            false,
            false,
        ),
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        for (words, again) in readings {
            let heard = HearingLine {
                r#final: false,
                until_us: Some(101 * S),
                again,
                ..final_line("l-1", words, 100 * S)
            };
            call.words(&heard, 101 * S + 200 * MS);
        }
        let over = HearingLine {
            words_before_name: others_before,
            ..final_line("l-1", end, 100 * S)
        };
        call.words(&over, 102 * S);
        let verdicts = call.take(102 * S);
        let settled = verdicts.iter().find(|verdict| verdict.settled);
        let why = settled.and_then(|verdict| verdict.called.why);
        assert_eq!(why, named.then_some(CalledWhy::Name), "{end}");
        assert_eq!(call.to_ask().is_empty(), named, "{end}");
    }
}

/// The two readers have the same words, and only the better one knows that nothing was said before the name, which was
/// clearly heard.
#[test]
fn the_same_words_with_nothing_before_the_name_are_called_by_it() {
    let words = "Hey, Lap. Look to your left, please.";
    // The question about the first ones is still to be sent, on its way, or answered.
    for asked in ["queued", "sent", "answered"] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.95, 100 * S, 0);
        read_as(&mut call, words, true, ReadAgain::Coming);
        assert!(call.take(102 * S).iter().all(|said| !said.settled));
        if asked != "queued" {
            assert_eq!(call.to_ask(), ["l-1"]);
        }
        if asked == "answered" {
            call.answered("l-1", Answer::NotForIt);
            assert!(call.take(102 * S).iter().all(|said| !said.settled));
        }
        read_as(&mut call, words, false, ReadAgain::Better);
        // An answer that comes now is of no use to anybody.
        assert!(!call.still_asks("l-1", Question::Whom { better: false }));
        let told = settled_of(&mut call, 102 * S);
        assert_eq!(told.called.why, Some(CalledWhy::Name), "{asked}");
        assert!(call.to_ask().is_empty(), "{asked}");
    }
}

/// The better words were there at the pause the line ended at: nobody is asked about the first ones again, unless whoever
/// reads the line better is gone.
#[test]
fn nobody_is_asked_about_words_already_known_to_be_misread() {
    for comes in [true, false] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        for (words, again) in [
            ("Can it fry?", None),
            ("Can it fly?", Some(ReadAgain::Better)),
        ] {
            let heard = HearingLine {
                r#final: false,
                until_us: Some(101 * S),
                again,
                ..final_line("l-1", words, 100 * S)
            };
            call.words(&heard, 101 * S + 200 * MS);
        }
        read_as(&mut call, "Can it fry?", false, ReadAgain::Coming);
        assert!(call.take(102 * S).iter().all(|said| !said.settled));
        assert!(call.to_ask().is_empty() && call.knew_better("l-1"));
        if comes {
            read_as(&mut call, "Can it fly?", false, ReadAgain::Better);
        } else {
            call.no_better_words("l-1");
        }
        call.take(102 * S);
        let words = call.as_it_was_over("l-1").unwrap().words.clone();
        assert_eq!(
            words.as_deref(),
            Some(if comes { "Can it fly?" } else { "Can it fry?" })
        );
        answer(&mut call, "l-1", Answer::ForTheLamp);
        assert!(settled_of(&mut call, 102 * S).called.open);
    }
}

/// A line over, begun at `start_us`, in which speech to text found no word.
fn no_words(line: &str, start_us: u64) -> HearingLine {
    HearingLine {
        words: None,
        ..final_line(line, "", start_us)
    }
}

/// The verdicts due, as line, open and kind.
fn said(call: &mut Call, now_us: u64) -> Vec<(String, bool, Option<CallKind>)> {
    take(call, now_us)
        .into_iter()
        .map(|verdict| (verdict.line, verdict.called.open, verdict.kind))
        .collect()
}

/// The lamp speaks from 90 s, and line `l-1` begins over it at 100 s.
fn over_its_words() -> Call {
    let mut call = Call::new();
    call.voice(Voice::Speaking, 90 * S);
    begun(&mut call, "l-1", 100 * S);
    assert_eq!(said(&mut call, 100 * S), [], "its words call no line");
    call
}

/// The voice opens no turn for a line that cuts into the lamp's words: the
/// first said of it is its words, about 2 s after the stop. Two of five bare
/// "stop"s over a story on the test lamp were answered so (24 Dec, 05:57).
#[test]
fn a_stop_belongs_to_the_line_first_said_with_its_words() {
    let come = |after_ms: u64, said_as: &str| {
        let mut call = Call::new();
        call.voice(Voice::Speaking, 90 * S);
        stop_heard(&mut call, None, 100 * S);
        assert_eq!(said(&mut call, 100 * S), [], "nothing is known of it yet");
        call.voice(Voice::Listening, 100 * S + 500 * MS);
        let line = HearingLine {
            name_in_line: None,
            words_before_name: false,
            since_name: false,
            another_voice: false,
            line: "l-1".into(),
            r#final: true,
            called: Called {
                open: false,
                why: None,
            },
            who: None,
            face: None,
            seen_by: None,
            not_by: Vec::new(),
            faced: false,
            start_us: 100 * S + after_ms * MS,
            words: Some(said_as.into()),
            until_us: None,
            voices: Vec::new(),
            person_sure: None,
            sound: None,
            opened: None,
            care: false,
            harm: false,
            cut_answer: false,
            words_unknown: false,
            again: None,
            language: None,
            other_reading: None,
            first_words: None,
        };
        call.words(&line, 100 * S + after_ms * MS);
        (said(&mut call, 100 * S + after_ms * MS), call.to_ask())
    };
    // Written wrong, the model is asked, told what it sounded like; with no word nobody is.
    assert_eq!(come(1_950, "Top.").1, ["l-1"]);
    assert!(come(1_950, "").1.is_empty());
    // Written right, it's a stop.
    let (stopped, asked) = come(1_950, "Stop.");
    assert!(
        stopped.iter().any(|v| v.2 == Some(CallKind::Stop)),
        "{stopped:?}"
    );
    assert!(asked.is_empty());
    // It asked something, or came too late to be the same: the model is asked.
    assert_eq!(come(1_950, "What time is it?").1, ["l-1"]);
    assert_eq!(come(3_500, "Okay.").1, ["l-1"]);
}

#[test]
fn a_call_by_the_name_is_a_start_by_the_model_or_by_the_words() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.95, 100 * S, 0);
    let start = Some(CallKind::Start);
    assert_eq!(said(&mut call, 101 * S), [("l-1".into(), true, start)]);
    // The model missed it, and the words have it.
    let mut call = Call::new();
    begun(&mut call, "l-2", 200 * S);
    call.heard(0.7, 200 * S, 0);
    words(&mut call, "l-2", "Hey Lamp, what time is it?", 202 * S);
    assert_eq!(said(&mut call, 202 * S), [("l-2".into(), true, start)]);
    // No name in them: the brain's to say.
    begun(&mut call, "l-3", 300 * S);
    words(&mut call, "l-3", "The lamp is on.", 302 * S);
    assert_eq!(said(&mut call, 302 * S), waits("l-3"));
}

#[test]
fn the_judge_gets_the_score_and_its_place_also_above_the_bar() {
    for (score, nearly) in [(0.899, Some(0.899)), (0.9, None)] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        assert_eq!(call.nearly_named("l-1"), None);
        call.heard(score, 100 * S, 0);
        assert_eq!(call.nearly_named("l-1"), nearly);
        assert_eq!(call.sounds("l-1").name, Some((0, score)));
        call.heard(0.97, 109 * S + 37 * MS, 1);
        assert_eq!(call.sounds("l-1").name, Some((9037, 0.97)));
    }
}

/// A name nearly heard, and nearly written after a greeting, is a call, and so is one written as a call behind other words; neither
/// is one alone, nor a greeting to someone else.
#[test]
fn a_near_hearing_calls_a_line_that_nearly_opens_with_the_call() {
    let start = Some(CallKind::Start);
    for (score, text, called) in [
        (0.85, "Hey, Lap, what time is it?", true),
        // A greeting alone is said to anybody, and into a telephone: whom it is for is asked, however sure the sound.
        (0.8, "Hey.", false),
        (0.79, "Hey, Lap, what time is it?", false),
        (0.85, "Hey man, what time is it?", false),
        (0.85, "Hello Max, what time is it?", false),
        (0.89, "What time is it?", false),
        (0.89, "I said hey to Lynn.", false),
        // Something beeped, and the reader made a word of it. Or somebody spoke before.
        (0.84, "Yes. Hey Lamp, who am I?", true),
        (0.8, "Hi. Hey Lamp, what time is it?", true),
        (0.79, "Yes. Hey Lamp, who am I?", false),
        (0.84, "Yes. Hey Lan, who am I?", false),
        (0.84, "Yes. We bought a lamp.", false),
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(score, 100 * S + 300 * MS, 0);
        assert_eq!(said(&mut call, 101 * S), [], "{text}");
        words(&mut call, "l-1", text, 102 * S);
        let due = if called {
            vec![("l-1".to_owned(), true, start)]
        } else {
            waits("l-1")
        };
        assert_eq!(said(&mut call, 102 * S), due, "{score} {text}");
    }
    // The greeting and near hearing still belong to the same open line.
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.85, 103 * S, 0);
    words(&mut call, "l-1", "Hey, Lap, what time is it?", 104 * S);
    assert_eq!(why(&mut call, 104 * S), Some(CalledWhy::Name));
}

/// At a sure sound the lamp looks up before a word is read. A greeting with nothing behind it takes that back, and whom it was for is asked.
#[test]
fn a_greeting_alone_takes_back_the_look_at_a_sure_sound() {
    for (text, called) in [("Hello?", false), ("Hey.", false), ("Hey, Lap.", true)] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.97, 100 * S + 300 * MS, 0);
        let start = vec![("l-1".to_owned(), true, Some(CallKind::Start))];
        assert_eq!(said(&mut call, 101 * S), start, "{text}");
        words(&mut call, "l-1", text, 102 * S);
        let news = if called { vec![] } else { waits("l-1") };
        assert_eq!(said(&mut call, 102 * S), news, "{text}");
        assert_eq!(call.to_ask().is_empty(), called, "{text}");
    }
}

/// In a home with two languages the surer reading can be the one that never writes the lamp's name. In the other it may be the lamp's, or
/// made of what the surer one read rightly, somebody else's: with its sound it calls, and without only the judge can.
#[test]
fn a_name_in_the_other_languages_reading_calls_with_its_sound() {
    for (score, words, other, called) in [
        (
            Some(0.85),
            "Mấy giờ rồi?",
            Some("Hey Lamp, may you roy"),
            true,
        ),
        (
            Some(0.85),
            "Này Lâm, mấy giờ rồi?",
            Some("Hey Lam, may you roy"),
            true,
        ),
        (
            None,
            "Này Lâm, mấy giờ rồi?",
            Some("Hey Lam, may you roy"),
            false,
        ),
        (None, "Mấy giờ rồi?", Some("Hey Lamp, may you roy"), false),
        (
            Some(0.85),
            "Mấy giờ rồi?",
            Some("Hey man, may you roy"),
            false,
        ),
        (
            Some(0.85),
            "Mấy giờ rồi?",
            Some("The lamp may you roy"),
            false,
        ),
        (Some(0.85), "Mấy giờ rồi?", None, false),
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        if let Some(score) = score {
            call.heard(score, 100 * S + 300 * MS, 0);
        }
        let line = HearingLine {
            language: Some("vi".into()),
            other_reading: other.map(|words| pai_msgs::OtherReading {
                language: "en".into(),
                words: words.into(),
            }),
            ..final_line("l-1", words, 101 * S)
        };
        line.check().unwrap();
        call.words(&line, 102 * S);
        let name = called.then_some(CalledWhy::Name);
        assert_eq!(why(&mut call, 102 * S), name, "{score:?} {words} {other:?}");
    }
}

#[test]
fn a_stop_or_a_pause_over_its_words_is_said_at_once_and_never_answered() {
    for kind in [CallKind::Stop, CallKind::Pause] {
        let mut call = over_its_words();
        stop_heard(&mut call, Some(kind), 100 * S + 400 * MS);
        let at_us = 100 * S + 400 * MS;
        assert_eq!(said(&mut call, at_us), [("l-1".into(), false, Some(kind))]);
        // The same word again, then in the line's words: once.
        stop_heard(&mut call, Some(kind), 101 * S);
        let text = if kind == CallKind::Stop {
            "Stop."
        } else {
            "Hold on."
        };
        words(&mut call, "l-1", text, 102 * S);
        assert_eq!(said(&mut call, 102 * S), []);
    }
}

/// A stop heard in a line still open has no end to tell; one known only by its words tells at once
/// when the line ended, as `pai-gate` dates it by that.
#[test]
fn a_stop_known_by_its_words_says_when_its_line_ended() {
    let mut heard = over_its_words();
    stop_heard(&mut heard, Some(CallKind::Stop), 100 * S + 400 * MS);
    let mut read = over_its_words();
    read.turn("l-1", TurnState::Ended, 101 * S);
    words(&mut read, "l-1", "Stop.", 102 * S);
    let ends = |call: &mut Call, now_us| {
        let verdicts = take(call, now_us);
        let stop = verdicts
            .iter()
            .find(|verdict| verdict.kind == Some(CallKind::Stop));
        stop.expect("a stop").ended_us
    };
    assert_eq!(ends(&mut heard, 100 * S + 400 * MS), None);
    assert_eq!(ends(&mut read, 102 * S), Some(101 * S));
}

/// The voice cuts its words at the person's first sound, so the model hears
/// the stop's whole word only after `voice/state` has left speaking (the
/// owner's first stop, 23 Dec 11:24): the line begun over the words is
/// still a stop, or a pause, by the model.
#[test]
fn a_stop_or_a_pause_heard_after_the_voice_cut_itself_still_stops() {
    for kind in [CallKind::Stop, CallKind::Pause] {
        let mut call = over_its_words();
        call.voice(Voice::Listening, 100 * S + 100 * MS);
        stop_heard(&mut call, Some(kind), 100 * S + 600 * MS);
        let at_us = 100 * S + 600 * MS;
        assert_eq!(said(&mut call, at_us), [("l-1".into(), false, Some(kind))]);
        // Its words, written right, say it no second time.
        let text = if kind == CallKind::Stop {
            "Stop."
        } else {
            "Hold on."
        };
        words(&mut call, "l-1", text, 102 * S);
        assert_eq!(said(&mut call, 102 * S), []);
    }
    // A line begun with the lamp silent is still ordinary words.
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.voice(Voice::Listening, 100 * S + 100 * MS);
    stop_heard(&mut call, Some(CallKind::Stop), 100 * S + 600 * MS);
    assert_eq!(said(&mut call, 101 * S), []);
}

/// The owner's first stop, 23 Dec: one word over the lamp's, answered as a
/// line. Speech to text's one other word, or none, doesn't undo the stop the
/// model heard; a line with more in it does.
#[test]
fn a_stop_written_as_one_other_word_is_still_a_stop() {
    for text in ["Top.", ""] {
        let mut call = over_its_words();
        stop_heard(&mut call, Some(CallKind::Stop), 100 * S + 600 * MS);
        assert_eq!(
            said(&mut call, 100 * S + 600 * MS),
            [("l-1".into(), false, Some(CallKind::Stop))]
        );
        words(&mut call, "l-1", text, 102 * S);
        assert_eq!(said(&mut call, 102 * S), [], "{text:?}");
    }
}

/// A "stop" the voice cut its words for, by its words alone: the voice says it stopped 5.5 ms before
/// the line begins, or just after, and `act/progress` tells the cut only seconds later (a lamp,
/// 25 Dec). A line that asks something is asked about as any other.
#[test]
fn a_stop_the_lamp_cut_its_words_for_is_one() {
    let come = |start_us: u64, text: &str| {
        let mut call = Call::new();
        call.voice(Voice::Speaking, 100 * S);
        call.voice(Voice::Listening, 160 * S);
        begun(&mut call, "l-10", start_us);
        let _ = said(&mut call, start_us);
        words(&mut call, "l-10", text, start_us + 3 * S);
        said(&mut call, start_us + 3 * S)
    };
    let stop = [("l-10".into(), false, Some(CallKind::Stop))];
    assert_eq!(come(160 * S + 5_500, "Stop."), stop);
    assert_eq!(come(160 * S - 2 * MS, "Stop."), stop);
    assert_eq!(come(160 * S + 5_500, "Please go on."), waits("l-10"));
}

/// The owner's third stop, 23 Dec: 11 s after the lamp went quiet, answered
/// as a follow-up. Only a stop, and only just after them.
#[test]
fn a_stop_alone_just_after_the_lamps_words_is_never_answered() {
    for (gone_s, text, stop) in [
        (11, "Stop.", true),
        (11, "Stop, what time is it?", false),
        (11, "Hold on.", false),
        (30, "Stop.", false),
    ] {
        let mut call = Call::new();
        spoke_until(&mut call, 100 * S);
        let start_us = (100 + gone_s) * S;
        begun(&mut call, "l-1", start_us);
        let _ = said(&mut call, start_us);
        words(&mut call, "l-1", text, start_us + S);
        let after = said(&mut call, start_us + S);
        let expected: Vec<(String, bool, Option<CallKind>)> = if stop {
            vec![("l-1".into(), false, Some(CallKind::Stop))]
        } else {
            waits("l-1")
        };
        assert_eq!(after, expected, "{gone_s} s: {text}");
    }
}

#[test]
fn a_stop_the_model_missed_is_taken_from_the_words() {
    let mut call = over_its_words();
    words(&mut call, "l-1", "Lamp, stop.", 102 * S);
    let stop = Some(CallKind::Stop);
    assert_eq!(said(&mut call, 102 * S), [("l-1".into(), false, stop)]);
    // A request that has the word is none.
    let mut call = over_its_words();
    words(&mut call, "l-1", "Stop the timer.", 102 * S);
    assert_eq!(said(&mut call, 102 * S), waits("l-1"));
}

#[test]
fn a_stop_in_words_that_come_late_does_not_cut_what_the_lamp_says_next() {
    let mut call = over_its_words();
    call.voice(Voice::Listening, 101 * S);
    call.voice(Voice::Speaking, 102 * S);
    words(&mut call, "l-1", "Stop.", 103 * S);
    assert_eq!(said(&mut call, 103 * S), waits("l-1"));
}

#[test]
fn a_line_that_says_more_than_the_stop_heard_in_it_is_asked_about() {
    let mut call = over_its_words();
    stop_heard(&mut call, Some(CallKind::Stop), 100 * S + 400 * MS);
    assert_eq!(said(&mut call, 101 * S).len(), 1);
    words(&mut call, "l-1", "Stop, what time is it?", 103 * S);
    assert_eq!(said(&mut call, 103 * S), waits("l-1"));
    assert_eq!(call.to_ask(), ["l-1"]);
}

#[test]
fn a_stop_heard_before_its_line_has_begun_waits_for_no_line() {
    let mut call = Call::new();
    call.voice(Voice::Speaking, 90 * S);
    stop_heard(&mut call, Some(CallKind::Stop), 100 * S);
    let first = said(&mut call, 100 * S);
    assert_eq!(first, [(String::new(), false, Some(CallKind::Stop))]);
    // The line it opened is not answered, and stops nothing again.
    begun(&mut call, "l-1", 99 * S + 700 * MS);
    assert_eq!(said(&mut call, 100 * S + 100 * MS), []);
    words(&mut call, "l-1", "Stop.", 101 * S);
    assert_eq!(said(&mut call, 101 * S), []);
    // A line begun after it is its own.
    begun(&mut call, "l-2", 102 * S);
    words(&mut call, "l-2", "What time is it?", 103 * S);
    assert_eq!(said(&mut call, 103 * S), waits("l-2"));
}

#[test]
fn a_stop_or_a_pause_while_the_lamp_is_silent_is_an_ordinary_word() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    stop_heard(&mut call, Some(CallKind::Stop), 100 * S + 400 * MS);
    stop_heard(&mut call, Some(CallKind::Pause), 100 * S + 500 * MS);
    words(&mut call, "l-1", "Stop.", 101 * S);
    assert_eq!(said(&mut call, 101 * S), waits("l-1"));
}

/// After a "wait" the lamp is quiet: a sound like either is over nothing, and by its words a stop is one.
#[test]
fn after_a_wait_a_stop_is_never_answered() {
    let mut call = over_its_words();
    stop_heard(&mut call, Some(CallKind::Pause), 101 * S);
    assert_eq!(said(&mut call, 101 * S).len(), 1);
    call.turn("l-1", TurnState::Ended, 102 * S);
    call.voice(Voice::Listening, 102 * S);
    begun(&mut call, "l-2", 115 * S);
    for word in [Some(CallKind::Pause), Some(CallKind::Stop), None] {
        assert!(!stop_heard(&mut call, word, 116 * S));
    }
    assert_eq!(said(&mut call, 116 * S), []);
    words(&mut call, "l-2", "Stop.", 117 * S);
    let stop = Some(CallKind::Stop);
    assert_eq!(said(&mut call, 117 * S), [("l-2".into(), false, stop)]);
}

/// tests-9674's `first-hold-wait`, 23 Dec: the lamp was still for a stop with
/// no word named, and a "wait" said a second later was answered "Okay." Whom that
/// one was for is the model's to say, as of any words with the lamp quiet.
#[test]
fn a_wait_after_a_wait_is_the_models_to_read() {
    for word in [None, Some(CallKind::Pause)] {
        let pause = Some(CallKind::Pause);
        let mut call = Call::new();
        call.voice(Voice::Speaking, 90 * S);
        stop_heard(&mut call, word, 100 * S);
        let at_once = [(String::new(), false, pause)];
        let at_once = &at_once[..usize::from(word.is_some())];
        assert_eq!(said(&mut call, 100 * S), at_once);
        call.voice(Voice::Listening, 100 * S + 100 * MS);
        begun(&mut call, "l-1", 101 * S);
        assert_eq!(said(&mut call, 101 * S), []);
        call.turn("l-1", TurnState::Ended, 101 * S + 500 * MS);
        words(&mut call, "l-1", "Wait.", 102 * S);
        assert_eq!(said(&mut call, 102 * S), waits("l-1"));
        answer(&mut call, "l-1", Answer::Asks(CallKind::Pause));
        assert_eq!(said(&mut call, 103 * S), [("l-1".into(), false, pause)]);
        // What they say next is asked about as ever.
        begun(&mut call, "l-2", 110 * S);
        words(&mut call, "l-2", "Go on.", 111 * S);
        assert_eq!(said(&mut call, 111 * S), waits("l-2"));
    }
}

/// hear-m2 on a lamp, 26 Dec: `pai-speak` says `speaking` all through a silence, and after the first
/// pause in a talk no later "stop" counted.
#[test]
fn a_stop_counts_however_often_the_lamp_was_told_to_wait() {
    let mut call = Call::new();
    call.voice(Voice::Speaking, 90 * S);
    for (at, text, kind) in [
        (100, "Wait.", CallKind::Pause),
        (110, "Wait.", CallKind::Pause),
        (120, "Stop.", CallKind::Stop),
    ] {
        let line = format!("l-{at}");
        begun(&mut call, &line, at * S);
        assert!(stop_heard(&mut call, None, at * S + 400 * MS));
        words(&mut call, &line, text, (at + 1) * S);
        let verdicts = take(&mut call, (at + 1) * S);
        assert_eq!(verdicts.len(), 1, "{at}");
        assert!(verdicts[0].kind == Some(kind) && verdicts[0].stop_sound);
    }
}

/// Only the model heard a stop, in a sound that had no word in it: it was a click, whether its line
/// had begun or not, and whether it cut an answer (the old voice says so) or not. The settled verdict
/// then says neither stop nor pause, which has the mind go on with the answer. Where the sound could
/// not be read, or the model named its word, the stop stands.
#[test]
fn a_stop_heard_in_a_sound_with_no_words_was_none() {
    let kind = |line_first: bool, word: Option<CallKind>, cut_answer, words_unknown| {
        let mut call = Call::new();
        call.voice(Voice::Speaking, 90 * S);
        if line_first {
            begun(&mut call, "l-1", 100 * S);
        }
        stop_heard(&mut call, word, 100 * S + 100 * MS);
        if !line_first {
            begun(&mut call, "l-1", 100 * S);
        }
        call.take(100 * S + 100 * MS);
        call.voice(Voice::Listening, 100 * S + 200 * MS);
        let line = HearingLine {
            cut_answer,
            words_unknown,
            again: None,
            ..no_words("l-1", 100 * S)
        };
        call.words(&line, 102 * S);
        settled_of(&mut call, 102 * S).kind
    };
    let (pause, stop) = (Some(CallKind::Pause), Some(CallKind::Stop));
    for line_first in [true, false] {
        for cut_answer in [true, false] {
            assert_eq!(kind(line_first, None, cut_answer, false), None);
            assert_eq!(kind(line_first, None, cut_answer, true), stop);
            assert_eq!(kind(line_first, pause, cut_answer, false), pause);
        }
    }
}

/// The name alone set the stop model off, and `pai-name` missed it.
#[test]
fn a_call_by_the_name_alone_taken_for_a_stop_is_no_stop() {
    for (text, stop) in [("Lamp.", false), ("", true), ("Clamp.", false)] {
        let mut call = over_its_words();
        stop_heard(&mut call, None, 101 * S);
        take(&mut call, 101 * S);
        words(&mut call, "l-1", text, 102 * S);
        assert_eq!(call.stop_stands("l-1"), Some(stop), "{text:?}");
    }
    // A stop after the name, its words lost, is still a stop.
    let mut call = over_its_words();
    call.heard(0.97, 100 * S, 0);
    stop_heard(&mut call, None, 101 * S);
    take(&mut call, 101 * S);
    words(&mut call, "l-1", "", 102 * S);
    let stopped = [("l-1".into(), false, Some(CallKind::Stop))];
    assert_eq!(said(&mut call, 102 * S), stopped);
}

/// "Stop!" over a light show, heard at 0.96 and written "So.", and the show went on (the test lamp,
/// 26 Dec): one other word left the pause standing, and nobody was asked. Now the model is, told
/// what the sound was like, and what it says is done.
#[test]
fn a_stop_written_as_another_word_is_what_the_model_says_it_was() {
    let (pause, stop) = (Some(CallKind::Pause), Some(CallKind::Stop));
    for (over, lamp) in [
        (over_its_words as fn() -> Call, "speaks"),
        (over_a_move, "moves"),
    ] {
        for (said_of_it, at_once, settled) in [
            (Answer::Asks(CallKind::Stop), vec![stop], (stop, false)),
            (Answer::Asks(CallKind::Pause), vec![pause], (pause, false)),
            (Answer::ForTheLamp, vec![None], (None, true)),
            (Answer::NotForIt, vec![None], (None, false)),
            // Nobody could say: what was heard stands, as where no word came.
            (Answer::NobodyKnows, vec![stop], (stop, false)),
        ] {
            let mut call = over();
            assert!(!call.sounds("l-1").stop);
            stop_heard(&mut call, None, 101 * S);
            assert_eq!(said(&mut call, 101 * S), []);
            words(&mut call, "l-1", "So.", 102 * S);
            assert_eq!(said(&mut call, 102 * S), waits("l-1"), "{lamp}");
            assert!(call.sounds("l-1").stop);
            answer(&mut call, "l-1", said_of_it);
            let verdicts = call.take(103 * S);
            let (last, first) = verdicts.split_last().unwrap();
            let first: Vec<_> = first.iter().map(|verdict| verdict.kind).collect();
            assert_eq!(first, at_once, "{lamp}, {said_of_it:?}");
            assert!(last.settled && last.stop_sound, "{last:?}");
            assert_eq!((last.kind, last.called.open), settled, "{said_of_it:?}");
            assert!(
                call.take(104 * S).is_empty(),
                "{lamp}, {said_of_it:?}: once"
            );
        }
    }
}

/// The lamp is told that somebody said "wait" (contract 0.346), so that is only ever said of one that was: over its words
/// or a move, a sound nobody could read is a stop (Reviewer 1 on #12964, 26 Dec).
#[test]
fn a_sound_nobody_could_read_is_never_told_as_a_wait() {
    for over in [over_its_words as fn() -> Call, over_a_move] {
        let mut call = over();
        stop_heard(&mut call, None, 101 * S);
        assert_eq!(said(&mut call, 101 * S), []);
        let line = HearingLine {
            words_unknown: true,
            ..no_words("l-1", 100 * S)
        };
        call.words(&line, 102 * S);
        let verdicts = call.take(102 * S);
        let kinds: Vec<_> = verdicts.iter().map(|verdict| verdict.kind).collect();
        assert_eq!(kinds, [Some(CallKind::Stop); 2], "said, and settled");
        assert_eq!(call.settled_us(), 101 * S);
        assert!(call.take(103 * S).is_empty());
    }
}

/// Asked at a pause before the stop was heard in the line, the model was told nothing of it: its
/// answer settles nothing.
#[test]
fn an_answer_from_before_the_stop_was_heard_is_not_taken() {
    let mut call = over_a_move();
    at_a_pause(&mut call, "l-1", "So.", 100 * S + 400 * MS);
    assert_eq!(call.pauses_to_ask().len(), 1);
    assert!(call.answered_at_a_pause("l-1", 100 * S + 400 * MS, Answer::NotForIt));
    stop_heard(&mut call, None, 101 * S);
    take(&mut call, 101 * S);
    words(&mut call, "l-1", "So.", 102 * S);
    assert_eq!(said(&mut call, 102 * S), waits("l-1"));
    answer(&mut call, "l-1", Answer::Asks(CallKind::Stop));
    assert_eq!(settled_of(&mut call, 103 * S).kind, Some(CallKind::Stop));
}

/// "Lamp, stop." just after an answer, and a remark chosen before it began a tenth of a second
/// after its sound was heard: the words came later than the remark, and the verdict stayed a pause
/// (the test lamp, 26 Dec). A stop heard in the sound was asked before the remark, and ends it.
#[test]
fn a_stop_heard_before_a_remark_began_ends_it_when_the_words_tell() {
    let stop = Some(CallKind::Stop);
    for (heard, then) in [
        (true, vec![("l-1".into(), false, stop)]),
        (false, waits("l-1")),
    ] {
        let mut call = Call::new();
        spoke_until(&mut call, 100 * S);
        // Its move goes on past its words.
        call.acting(100 * S);
        begun(&mut call, "l-1", 100 * S + 200 * MS);
        if heard {
            assert!(stop_heard(&mut call, None, 100 * S + 900 * MS));
        }
        take(&mut call, 100 * S + 900 * MS);
        call.unshown(Some("remark"), 101 * S);
        call.turn("l-1", TurnState::Ended, 101 * S + 200 * MS);
        words(&mut call, "l-1", "Land. Stop.", 102 * S);
        assert_eq!(said(&mut call, 102 * S), then, "heard: {heard}");
    }
}

/// What the journal tells of a paused line, as its words come.
#[test]
fn a_pause_stands_until_the_lines_words_or_its_name_take_it_back() {
    for (text, stands) in [("", true), ("Hey Lamp, what time is it?", false)] {
        let mut call = over_a_move();
        assert_eq!(call.stop_stands("l-1"), None);
        stop_heard(&mut call, None, 101 * S);
        assert_eq!(call.stop_stands("l-1"), Some(true));
        words(&mut call, "l-1", text, 103 * S);
        assert_eq!(call.stop_stands("l-1"), Some(stands), "{text:?}");
    }
    let mut call = over_a_move();
    stop_heard(&mut call, None, 100 * S + 250 * MS);
    call.heard(0.97, 100 * S + 450 * MS, 0);
    assert_eq!(call.stop_stands("l-1"), Some(false));
    assert_eq!(call.stop_stands("l-9"), None);
}

/// hear-m2's line 4 on the test lamp, 24 Dec: "Hey Lamp" heard as a stop word
/// beside a moving lamp, the name at 0.970 2.3 s later, and no answer.
#[test]
fn a_name_heard_as_a_stop_word_takes_the_pause_back() {
    let name = Some(CalledWhy::Name);
    let (pause, stop) = (Some(CallKind::Pause), Some(CallKind::Stop));
    let said = |call: &mut Call, now_us: u64| -> Vec<_> {
        take(call, now_us)
            .into_iter()
            .map(|verdict| (verdict.called.why, verdict.kind, verdict.stop_sound))
            .collect()
    };
    // Its words, and what they add.
    for (text, then) in [
        ("Hey Lamp, what time is it?", vec![]),
        ("Hey Lamp, stop.", vec![(None, stop, true)]),
        ("Hey Lamp, wait.", vec![(None, pause, true)]),
    ] {
        let mut call = over_a_move();
        stop_heard(&mut call, None, 100 * S + 250 * MS);
        assert_eq!(said(&mut call, 100 * S + 250 * MS), []);
        // Under the bar it is no name.
        call.heard(0.89, 100 * S + 450 * MS, 0);
        assert_eq!(said(&mut call, 102 * S), []);
        call.heard(0.97, 100 * S + 450 * MS, 0);
        let start = Some(CallKind::Start);
        assert_eq!(said(&mut call, 102 * S + 600 * MS), [(name, start, true)]);
        words(&mut call, "l-1", text, 103 * S);
        assert_eq!(said(&mut call, 103 * S), then, "{text:?}");
    }
    // Heard before its line had begun.
    let mut call = Call::new();
    call.acting(100 * S);
    stop_heard(&mut call, None, 100 * S);
    take(&mut call, 100 * S);
    begun(&mut call, "l-1", 99 * S + 800 * MS);
    take(&mut call, 100 * S + 100 * MS);
    call.heard(0.97, 100 * S + 200 * MS, 0);
    let start = Some(CallKind::Start);
    assert_eq!(said(&mut call, 102 * S), [(name, start, true)]);
    // Over the lamp's own words, and the "wait" after it still pauses.
    let mut call = over_its_words();
    stop_heard(&mut call, None, 100 * S + 200 * MS);
    take(&mut call, 100 * S + 200 * MS);
    call.heard(0.97, 100 * S + 500 * MS, 0);
    assert_eq!(said(&mut call, 101 * S), [(name, start, true)]);
    words(&mut call, "l-1", "Hey Lamp, wait.", 102 * S);
    assert_eq!(said(&mut call, 102 * S), [(None, pause, true)]);
}

#[test]
fn a_stop_word_after_the_name_is_not_taken_back_by_it() {
    // Heard after the name, whichever is read first: the pause stands.
    for name_first in [false, true] {
        let mut call = over_its_words();
        if name_first {
            call.heard(0.97, 100 * S, 0);
        }
        stop_heard(&mut call, None, 100 * S + 40 * MS);
        if !name_first {
            call.heard(0.97, 100 * S, 0);
        }
        assert_eq!(said(&mut call, 102 * S), []);
        assert_eq!(call.stop_stands("l-1"), Some(true));
    }
}

/// A hearing is told from its first weak sign (contract 0.342). It is the name from where that is
/// sure, however early it began and however much surer it gets: "Hey Lamp" sets the stop model off
/// before that and is no stop, and a quick "Hey Lamp, stop" is one after it.
#[test]
fn the_name_begins_where_it_is_sure_for_a_stop_word_beside_it() {
    for (stop_ms, stands) in [
        (150, false),
        (250, false),
        (400, false),
        (440, true),
        (600, true),
    ] {
        let mut call = over_its_words();
        stop_heard(&mut call, None, 100 * S + stop_ms * MS);
        said(&mut call, 100 * S + stop_ms * MS);
        for (at_ms, score) in [(100, 0.55), (240, 0.7), (400, 0.93), (500, 0.97)] {
            call.heard(score, 100 * S + at_ms * MS, 7);
        }
        call.heard(0.97, 100 * S + 500 * MS, 7);
        said(&mut call, 101 * S);
        assert_eq!(
            call.stop_stands("l-1") == Some(true),
            stands,
            "{stop_ms} ms"
        );
    }
}

/// `pai-name` began again in the middle of a hearing: its last word never comes, and the next call is
/// one of its own (hear-m2, #12964, 26 Dec).
#[test]
fn a_hearing_that_never_ends_takes_no_later_call_with_it() {
    let mut call = over_its_words();
    call.heard(0.95, 90 * S, 7);
    stop_heard(&mut call, None, 100 * S + 200 * MS);
    said(&mut call, 100 * S + 200 * MS);
    call.heard(0.92, 100 * S + 400 * MS, 8);
    said(&mut call, 101 * S);
    assert_ne!(call.stop_stands("l-1"), Some(true), "that was its name");
}

#[test]
fn words_that_end_in_the_stop_the_model_heard_never_take_it_back() {
    let stop = Some(CallKind::Stop);
    for moves in [false, true] {
        let over = || {
            if moves {
                over_a_move()
            } else {
                over_its_words()
            }
        };
        // The name written wrong: the sound and the words both have the stop.
        let mut call = over();
        stop_heard(&mut call, None, 101 * S);
        assert_eq!(said(&mut call, 101 * S), []);
        words(&mut call, "l-1", "Hey land, stop.", 102 * S);
        assert_eq!(said(&mut call, 102 * S), [("l-1".into(), false, stop)]);

        // The model heard it in the name, and the pause was taken back.
        let mut call = over();
        stop_heard(&mut call, None, 100 * S + 200 * MS);
        said(&mut call, 100 * S + 200 * MS);
        call.heard(0.97, 100 * S + 400 * MS, 0);
        said(&mut call, 101 * S);
        words(&mut call, "l-1", "Hey land, stop.", 102 * S);
        assert_eq!(said(&mut call, 102 * S), [("l-1".into(), false, stop)]);

        // Its own name set the model off: a request that ends so is answered.
        let mut call = over();
        stop_heard(&mut call, None, 100 * S + 200 * MS);
        let mut verdicts = said(&mut call, 100 * S + 200 * MS);
        call.heard(0.97, 100 * S + 400 * MS, 0);
        verdicts.extend(said(&mut call, 101 * S));
        words(&mut call, "l-1", "Hey Lamp, something quiet.", 102 * S);
        verdicts.extend(said(&mut call, 102 * S));
        assert!(
            verdicts.last().is_some_and(|(_, open, _)| *open),
            "{verdicts:?}"
        );
        assert!(
            verdicts.iter().all(|(.., kind)| *kind != stop),
            "{verdicts:?}"
        );

        // A request is still answered, and with no sound of a stop nothing stops.
        let mut call = over();
        stop_heard(&mut call, None, 101 * S);
        said(&mut call, 101 * S);
        words(&mut call, "l-1", "Hey Lamp, stop the music.", 102 * S);
        let verdicts = said(&mut call, 102 * S);
        assert!(
            verdicts
                .iter()
                .all(|(_, open, kind)| *open && *kind != stop)
        );
        assert_eq!(verdicts.len(), 1);
        let mut call = over();
        words(&mut call, "l-1", "Hey Tom, stop.", 102 * S);
        assert!(
            said(&mut call, 102 * S)
                .iter()
                .all(|(.., kind)| *kind != stop)
        );
    }
}

/// A line begun beside a lamp that is silent and moving.
fn over_a_move() -> Call {
    let mut call = Call::new();
    call.acting(100 * S);
    begun(&mut call, "l-1", 100 * S);
    assert_eq!(said(&mut call, 100 * S), [], "a move calls no line");
    call
}

#[test]
fn a_stop_reaches_a_lamp_that_moves_without_a_word() {
    let stop = Some(CallKind::Stop);
    // By the model, then the words.
    let mut call = over_a_move();
    stop_heard(&mut call, None, 100 * S + 400 * MS);
    assert_eq!(said(&mut call, 100 * S + 400 * MS), []);
    words(&mut call, "l-1", "Stop.", 102 * S);
    assert_eq!(said(&mut call, 102 * S), [("l-1".into(), false, stop)]);
    // By the words alone, though it had stopped moving by then.
    let mut call = over_a_move();
    words(&mut call, "l-1", "Stop.", 102 * S);
    assert_eq!(said(&mut call, 102 * S), [("l-1".into(), false, stop)]);
    // Before its line has begun.
    let mut call = Call::new();
    call.acting(100 * S);
    stop_heard(&mut call, None, 100 * S);
    begun(&mut call, "l-1", 99 * S + 700 * MS);
    assert_eq!(said(&mut call, 100 * S), []);
    words(&mut call, "l-1", "Stop.", 101 * S);
    assert_eq!(said(&mut call, 101 * S), [("l-1".into(), false, stop)]);
}

/// "Hold on" beside a lamp that looks about by itself: it is still at once, and then whom that was for is asked, as of any line. Two in an
/// hour among people stood as told to the lamp, and the next murmur was its "go on" (31 December).
#[test]
fn a_wait_beside_a_lamp_that_only_moves_is_somebodys_till_it_is_known_whose() {
    let pause = Some(CallKind::Pause);
    for (of, stands) in [
        (Answer::NotForIt, false),
        (Answer::Asks(CallKind::Pause), true),
        (Answer::ForTheLamp, true),
        (Answer::NobodyKnows, true),
    ] {
        let mut call = over_a_move();
        call.no_talk_is_open(true);
        call.turn("l-1", TurnState::Ended, 101 * S);
        words(&mut call, "l-1", "Hold on.", 102 * S);
        // Still at once, before anybody was asked.
        let first = said(&mut call, 102 * S);
        assert_eq!(first[0], ("l-1".into(), false, pause), "{of:?}");
        let sounds = call.sounds("l-1");
        assert!(
            sounds.stop && sounds.still_by_words,
            "it may be told as a wait"
        );
        answer(&mut call, "l-1", of);
        let settled = settled_of(&mut call, 103 * S);
        assert_eq!(settled.kind == pause, stands, "{of:?}");
        assert!(!settled.called.open, "{of:?}");
        assert!(call.take(104 * S).is_empty(), "{of:?}: once");
    }
}

/// Whoever calls the lamp with it, by its name or a tap, means the lamp: nobody is asked, and it is no call to answer (hear-m2 on #13331, 31 December).
#[test]
fn a_wait_with_the_lamps_name_or_behind_a_tap_is_the_lamps() {
    for (text, taps) in [
        ("Hey Lamp, wait.", false),
        ("Hello Lamp, hold on.", false),
        ("Wait.", true),
    ] {
        let mut call = Call::new();
        call.acting(100 * S);
        if taps {
            call.tapped(99 * S + 600 * MS, 99 * S + 700 * MS, 99 * S + 700 * MS);
        }
        begun(&mut call, "l-1", 100 * S);
        call.no_talk_is_open(true);
        call.turn("l-1", TurnState::Ended, 101 * S);
        words(&mut call, "l-1", text, 102 * S);
        let settled = settled_of(&mut call, 102 * S);
        assert_eq!(settled.kind, Some(CallKind::Pause), "{text}");
        assert!(!settled.called.open, "{text}");
        assert!(call.to_ask().is_empty(), "{text}");
    }
}

/// In a talk, over its words, and of a "stop" nobody is asked.
#[test]
fn a_wait_in_a_talk_and_every_stop_stand_as_they_were_said() {
    for (over, no_talk, text, kind) in [
        (over_a_move as fn() -> Call, false, "Wait.", CallKind::Pause),
        (over_its_words, true, "Wait.", CallKind::Pause),
        (over_a_move, true, "Stop.", CallKind::Stop),
    ] {
        let mut call = over();
        call.no_talk_is_open(no_talk);
        call.turn("l-1", TurnState::Ended, 101 * S);
        words(&mut call, "l-1", text, 102 * S);
        let settled = settled_of(&mut call, 102 * S);
        assert_eq!(settled.kind, Some(kind), "{text}");
        assert!(call.to_ask().is_empty(), "{text}");
    }
}

/// People talking beside a lamp that moves: the model took a word of theirs
/// for a stop. The body goes still a moment, and nobody is answered.
#[test]
fn talk_beside_a_moving_lamp_is_not_answered_for_sounding_like_a_stop() {
    let mut call = over_a_move();
    stop_heard(&mut call, None, 100 * S + 400 * MS);
    assert_eq!(said(&mut call, 100 * S + 400 * MS), []);
    call.turn("l-1", TurnState::Ended, 102 * S);
    words(&mut call, "l-1", "We stopped at the shop.", 102 * S);
    assert_eq!(said(&mut call, 102 * S), waits("l-1"), "for the model");
    answer(&mut call, "l-1", Answer::NotForIt);
    let verdicts = take(&mut call, 102 * S + 300 * MS);
    assert_eq!(verdicts.len(), 1);
    assert!(!verdicts[0].called.open && verdicts[0].stop_sound);
}

#[test]
fn a_request_beside_a_moving_lamp_is_still_called_after_a_wrong_hearing() {
    let mut call = over_a_move();
    stop_heard(&mut call, None, 100 * S + 400 * MS);
    assert_eq!(said(&mut call, 100 * S + 400 * MS), []);
    words(&mut call, "l-1", "Hey Lamp, what time is it?", 102 * S);
    let start = Some(CallKind::Start);
    assert_eq!(said(&mut call, 102 * S), [("l-1".into(), true, start)]);
}

/// The words can be read before their turn's end (`hearing/line` and `hearing/turn` are two topics).
/// The line is over by then: a move the lamp makes while the model is asked wasn't made as it was
/// said, and what the talk beside the question was told is what the settled verdict says.
#[test]
fn a_line_is_over_with_its_words_though_its_turns_end_is_read_later() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    take(&mut call, 100 * S);
    words(&mut call, "l-1", "Where are my keys?", 101 * S);
    take(&mut call, 101 * S);
    let told = call.if_for_me("l-1", 101 * S).unwrap();
    call.turn("l-1", TurnState::Ended, 101 * S + 20 * MS);
    call.acting(101 * S + 200 * MS);
    answer(&mut call, "l-1", Answer::ForTheLamp);
    let settled = settled_of(&mut call, 101 * S + 400 * MS);
    assert_eq!(settled.over, []);
    assert_eq!(
        (settled.over, settled.ended_us, settled.stop_sound),
        (told.over, told.ended_us, told.stop_sound)
    );
}

/// A pause of its words long ago doesn't keep a stop from its body.
#[test]
fn a_moving_lamp_whose_words_were_paused_still_takes_a_stop() {
    let mut call = over_its_words();
    stop_heard(&mut call, None, 100 * S + 400 * MS);
    call.voice(Voice::Listening, 100 * S + 500 * MS);
    call.turn("l-1", TurnState::Ended, 101 * S);
    words(&mut call, "l-1", "Wait.", 101 * S);
    said(&mut call, 101 * S);
    call.acting(300 * S);
    begun(&mut call, "l-2", 299 * S + 700 * MS);
    assert!(stop_heard(&mut call, None, 300 * S));
    words(&mut call, "l-2", "Stop.", 301 * S);
    let stop = Some(CallKind::Stop);
    assert_eq!(said(&mut call, 301 * S), [("l-2".into(), false, stop)]);
}

/// Someone speaks, the lamp turns to them, and they say stop: the move began
/// inside the line. One that begins after it is not what they stopped.
#[test]
fn a_stop_is_for_a_move_begun_while_the_line_was_said() {
    for (moved_ms, taken) in [(200, 1), (1_500, 0)] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        if moved_ms > 1_000 {
            call.turn("l-1", TurnState::Ended, 101 * S);
        }
        call.acting(100 * S + moved_ms * MS);
        call.turn("l-1", TurnState::Ended, 101 * S);
        words(&mut call, "l-1", "Stop.", 102 * S);
        let stops = said(&mut call, 102 * S);
        let stops = stops.iter().filter(|(_, _, kind)| kind.is_some()).count();
        assert_eq!(stops, taken, "{moved_ms} ms");
    }
}

/// A line typed on the lamp itself (`hearing/line` alone, no `hearing/turn`)
/// is called at once, for `typed`, whatever its words are with the lamp
/// quiet.
#[test]
fn a_typed_line_is_called_at_once() {
    for words in ["do a happy wiggle", "stop", "wait"] {
        let mut call = Call::new();
        let line = HearingLine {
            name_in_line: None,
            words_before_name: false,
            since_name: false,
            another_voice: false,
            line: "l-typed-1".into(),
            r#final: true,
            called: Called {
                open: true,
                why: Some(CalledWhy::Typed),
            },
            who: None,
            face: None,
            seen_by: None,
            not_by: Vec::new(),
            faced: false,
            start_us: 100 * S,
            words: Some(words.into()),
            until_us: None,
            voices: Vec::new(),
            person_sure: None,
            sound: None,
            opened: None,
            care: false,
            harm: false,
            cut_answer: false,
            words_unknown: false,
            again: None,
            language: None,
            other_reading: None,
            first_words: None,
        };
        assert_eq!(line.check(), Ok(()));
        call.words(&line, 100 * S);
        assert_eq!(why(&mut call, 100 * S), Some(CalledWhy::Typed), "{words}");
        assert!(call.to_ask().is_empty(), "{words}");
    }
}

/// The voice ends its turn on a "not called" with no kind, so none is said of
/// a line that asked for a stop or a pause and nothing more.
#[test]
fn no_early_no_is_said_of_a_stop_or_a_pause() {
    let sure_no = |verdicts: &[CallVerdict]| {
        verdicts
            .iter()
            .any(|verdict| !verdict.settled && !verdict.called.open && verdict.kind.is_none())
    };
    let stop = Some(CallKind::Stop);
    for (word, text, called, kind) in [
        (None, "Wait.", false, Some(CallKind::Pause)),
        (None, "Stop.", false, stop),
        (stop, "Stop.", false, stop),
        (stop, "Stop, what time is it?", true, None),
        (None, "Stop, what time is it?", true, None),
    ] {
        for before in [true, false] {
            let mut call = Call::new();
            call.voice(Voice::Speaking, 90 * S);
            if before {
                stop_heard(&mut call, word, 100 * S - 100 * MS);
            }
            begun(&mut call, "l-1", 100 * S);
            let mut all = call.take(100 * S);
            if !before {
                stop_heard(&mut call, word, 100 * S + 300 * MS);
            }
            all.extend(call.take(100 * S + 300 * MS));
            assert!(all.iter().all(|verdict| !verdict.settled), "{text}");
            words(&mut call, "l-1", text, 102 * S);
            all.extend(call.take(102 * S));
            assert_eq!(sure_no(&all), called, "{text} {before}: {all:?}");
            if called {
                answer(&mut call, "l-1", Answer::ForTheLamp);
                all.extend(call.take(102 * S));
            }
            let last = all.last().unwrap();
            assert!(last.settled, "{text}");
            assert_eq!((last.called.open, last.kind), (called, kind), "{text}");
        }
    }
}

/// Bench M2's two lines, 24 Dec: the second begins a second after the name,
/// which was the first's. It is no call of its own.
#[test]
fn one_name_opens_one_line() {
    let second = |name_us: u64, first_us: u64, ended_us: u64, start_us: u64| {
        let mut call = Call::new();
        begun(&mut call, "l-1", first_us);
        if name_us <= ended_us {
            call.heard(0.95, name_us, 0);
        }
        take(&mut call, ended_us);
        call.turn("l-1", TurnState::Ended, ended_us);
        if name_us > ended_us {
            call.heard(0.95, name_us, 0);
        }
        let first = take(&mut call, start_us - 1);
        assert!(
            first.iter().all(|verdict| !verdict.called.open),
            "{first:?}"
        );
        begun(&mut call, "l-2", start_us);
        let verdict = take(&mut call, start_us)
            .into_iter()
            .find(|v| v.line == "l-2");
        verdict.map(|v| (v.called.why, v.kind, v.score))
    };
    let name = Some(CalledWhy::Name);
    let start = Some(CallKind::Start);
    // In the first line: its own.
    let theirs = second(100 * S + 200 * MS, 100 * S, 101 * S, 101 * S + 200 * MS);
    assert_eq!(theirs, None);
    // After the first was over: the second's.
    let its = second(101 * S + 100 * MS, 100 * S, 101 * S, 101 * S + 200 * MS);
    assert_eq!(its, Some((name, start, Some(0.95))));
    // Still in the first line, even after four seconds.
    assert_eq!(second(104 * S, 100 * S, 104 * S + 500 * MS, 105 * S), None);
}

/// A line is given up by its end, not its start: a long one is still asked about.
#[test]
fn a_long_line_is_asked_about_too() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    take(&mut call, 100 * S);
    let end = 100 * S + LINE_LONGEST_US - 1;
    call.turn("l-1", TurnState::Ended, end);
    take(&mut call, end + S);
    words(&mut call, "l-1", "What do you make of all that?", end + S);
    take(&mut call, end + S);
    answer(&mut call, "l-1", Answer::ForTheLamp);
    let early = take(&mut call, end + 2 * S);
    let yes = early.last().expect("said early");
    assert_eq!(yes.called.why, Some(CalledWhy::ForMe));
}

/// Said to be open all along, a line of a minute and a half beside others who talk isn't given up before its words come: with the
/// name in them it is called, and without it asked about.
#[test]
fn a_line_still_open_after_a_minute_waits_for_its_words() {
    let end = 100 * S + LINE_LONGEST_US + 37 * S;
    let open_until_the_end = || {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        for now_us in (100 * S..end).step_by(100 * MS as usize) {
            call.still_open("l-1", now_us);
            assert!(take(&mut call, now_us).is_empty(), "{now_us}");
        }
        call.turn("l-1", TurnState::Ended, end);
        call
    };
    let mut call = open_until_the_end();
    words(&mut call, "l-1", "Hello, Lamp. What time is it?", end);
    assert_eq!(why(&mut call, end), Some(CalledWhy::Name));
    let mut call = open_until_the_end();
    words(&mut call, "l-1", "Pass me the salt.", end);
    assert_eq!(said(&mut call, end), waits("l-1"));
    // Its end said, and never a word: given up a minute after that.
    let mut call = open_until_the_end();
    assert!(take(&mut call, end + LINE_LONGEST_US - 1).is_empty());
    assert_eq!(why(&mut call, end + LINE_LONGEST_US), None);
    // The ears have stopped in the middle of it: given up a minute after they last said it was open.
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.still_open("l-1", 130 * S);
    assert!(take(&mut call, 130 * S + LINE_LONGEST_US - 1).is_empty());
    assert_eq!(why(&mut call, 130 * S + LINE_LONGEST_US), None);
}

/// Contract 0.122: the model that answers a line is told what the lamp was at
/// and that the sound may have been a stop. An early verdict says neither.
#[test]
fn a_settled_verdict_says_what_the_line_was_over() {
    use OverWhat::{Move, Words};
    for (speaks, moves, heard, over) in [
        (false, false, false, vec![]),
        (true, false, false, vec![Words]),
        (true, false, true, vec![Words]),
        (false, true, true, vec![Move]),
        (true, true, true, vec![Words, Move]),
    ] {
        let mut call = Call::new();
        if speaks {
            call.voice(Voice::Speaking, 99 * S);
        }
        if moves {
            call.acting(100 * S);
        }
        begun(&mut call, "l-1", 100 * S);
        if heard {
            assert!(stop_heard(&mut call, None, 100 * S + 400 * MS));
        }
        let mut verdicts = call.take(100 * S + 400 * MS);
        call.turn("l-1", TurnState::Ended, 101 * S);
        // On none of the lists, nor ending in a stop: a model has to read it.
        words(&mut call, "l-1", "You can leave it there now.", 102 * S);
        // The model says so, where nothing else does.
        verdicts.extend(call.take(102 * S));
        answer(&mut call, "l-1", Answer::ForTheLamp);
        verdicts.extend(call.take(102 * S));
        let settled = verdicts.pop().expect("settled last");
        assert!(settled.settled && settled.check() == Ok(()), "{settled:?}");
        assert_eq!((settled.over, settled.stop_sound), (over, heard));
        assert_eq!(settled.ended_us, Some(101 * S));
        for early in verdicts {
            // What a word heard in the sound was is said as soon as it is known, and not before.
            assert_eq!(early.stop_sound, heard && early.called.open, "{early:?}");
            assert!(early.over.is_empty(), "{early:?}");
            let stop = early.kind == Some(CallKind::Stop);
            assert!(
                !early.settled && (stop || early.ended_us.is_none()),
                "{early:?}"
            );
        }
    }
}

/// The lamp says a hello for the ask `hello` from 90 s: never "speaking" on `voice/state`.
fn over_its_hello() -> Call {
    let mut call = Call::new();
    call.voice(Voice::Listening, 89 * S);
    call.unshown(Some("hello"), 90 * S);
    call.voice(Voice::Listening, 91 * S);
    call
}

/// "Hey Lamp, stop." over a remark of its own did nothing, and the remark went on for 6.8 s
/// (`seam-stop-waits` on the virtual lamp, 25 Dec): by the model's hearing and by the words.
#[test]
fn a_stop_over_a_hello_or_a_remark_stops_it() {
    let mut call = over_its_hello();
    begun(&mut call, "l-1", 100 * S);
    assert!(stop_heard(
        &mut call,
        Some(CallKind::Stop),
        100 * S + 400 * MS
    ));
    let stop = vec![("l-1".to_owned(), false, Some(CallKind::Stop))];
    assert_eq!(said(&mut call, 100 * S + 400 * MS), stop);

    let mut call = over_its_hello();
    begun(&mut call, "l-1", 100 * S);
    words(&mut call, "l-1", "Hey Lamp, stop.", 101 * S);
    let told = settled_of(&mut call, 101 * S);
    assert_eq!(told.kind, Some(CallKind::Stop));
    assert_eq!(told.over, [OverWhat::Words]);
}

/// Once the hello is over, however that is told, a stop has nothing to stop.
#[test]
fn a_hello_is_over_by_its_outcome_the_next_line_or_a_new_voice() {
    let ends: [fn(&mut Call); 4] = [
        |call| call.said("hello", 95 * S),
        |call| call.unshown(None, 95 * S),
        |call| call.new_voice(95 * S),
        |call| {
            call.voice(Voice::Speaking, 94 * S);
            call.voice(Voice::Listening, 95 * S);
        },
    ];
    for (n, end) in ends.iter().enumerate() {
        let mut call = over_its_hello();
        call.said("another", 92 * S);
        assert!(call.speaks(), "{n}");
        end(&mut call);
        assert!(!call.speaks(), "{n}");
        assert_eq!(call.words_ended_us, Some(95 * S), "{n}");
        assert!(call.spoke_at(94 * S) && !call.spoke_at(95 * S), "{n}");
        begun(&mut call, "l-1", 100 * S);
        assert!(!stop_heard(
            &mut call,
            Some(CallKind::Stop),
            100 * S + 400 * MS
        ));
    }
}

/// A hand on its last syllable, which the gate reads once the words are over, or one let go as its next words begin, stops
/// nothing, whatever the voice was doing: it asks the lamp to listen.
#[test]
fn a_tap_the_gate_asked_no_stop_for_is_a_call_whatever_the_voice_did() {
    let mut call = Call::new();
    call.voice(Voice::Speaking, 98 * S);
    call.voice(Voice::Resting, 99 * S);
    assert!(call.tapped(99 * S - 30 * MS, 99 * S + 200 * MS, 99 * S + 210 * MS));
    begun(&mut call, "after-its-last-word", 101 * S);
    assert_eq!(why(&mut call, 101 * S + 100 * MS), Some(CalledWhy::Touch));
    let mut call = Call::new();
    call.voice(Voice::Speaking, 99 * S + 100 * MS);
    assert!(call.tapped(99 * S, 99 * S + 200 * MS, 99 * S + 210 * MS));
}

/// The gate asks a stop for every press of the main button: one while the lamp speaks, a hello too, is no call, and one
/// while it is quiet is, though a stop is asked for it.
#[test]
fn a_press_while_the_lamp_speaks_is_no_call_and_one_in_quiet_is() {
    let mut call = over_its_hello();
    call.gate_stopped(99 * S + 20 * MS);
    assert!(!call.pressed(99 * S, 99 * S + 100 * MS, 99 * S + 110 * MS));
    call.said("hello", 100 * S);
    // Read after its words were cut for it: it was speaking as it was pressed.
    let mut cut = Call::new();
    cut.voice(Voice::Speaking, 98 * S);
    cut.voice(Voice::Resting, 99 * S + 50 * MS);
    assert!(!cut.pressed(99 * S, 99 * S + 100 * MS, 99 * S + 110 * MS));
    call.gate_stopped(102 * S + 20 * MS);
    assert!(call.pressed(102 * S, 102 * S + 100 * MS, 102 * S + 110 * MS));
}

/// A voice that is gone in the middle of its words, or hangs, tells no end: once what it said last holds no more, a tap
/// is a call, and its words were over when it was heard of last.
#[test]
fn a_voice_that_is_gone_speaks_no_more() {
    for shown in [true, false] {
        let mut call = Call::new();
        if shown {
            call.voice(Voice::Speaking, 90 * S);
            call.voice(Voice::Speaking, 91 * S);
        } else {
            call.voice(Voice::Resting, 90 * S);
            call.unshown(Some("hello"), 91 * S);
        }
        assert!(!call.pressed(93 * S, 93 * S + 100 * MS, 93 * S + 110 * MS));
        call.voice_gone();
        assert!(!call.speaks());
        assert!(call.spoke_at(91 * S - MS) == shown && !call.spoke_at(92 * S));
        assert!(call.pressed(95 * S, 95 * S + 100 * MS, 95 * S + 110 * MS));
    }
    // One that had said all is over as it was told.
    let mut call = Call::new();
    call.voice(Voice::Speaking, 90 * S);
    call.voice(Voice::Listening, 91 * S);
    call.voice_gone();
    assert!(call.spoke_at(90 * S + 500 * MS) && !call.spoke_at(91 * S));
}

/// An answer's own outcome comes seconds after its cut: the end `voice/state` told stands.
#[test]
fn an_answers_outcome_moves_no_end() {
    let mut call = Call::new();
    spoke_until(&mut call, 100 * S);
    call.said("answer", 105 * S);
    assert_eq!(call.words_ended_us, Some(100 * S));
}

/// "Stop" said just after a hello or a remark is for it, and asks nothing: no question goes to the
/// model, as just after an answer.
#[test]
fn a_stop_alone_just_after_a_hello_is_never_answered() {
    let mut call = over_its_hello();
    call.said("hello", 99 * S);
    begun(&mut call, "l-1", 100 * S);
    words(&mut call, "l-1", "Stop.", 101 * S);
    let told = settled_of(&mut call, 101 * S);
    assert_eq!((told.kind, told.called.open), (Some(CallKind::Stop), false));
    assert!(call.to_ask().is_empty());
}

/// How long they had been quiet as the model was asked.
const QUIET: Duration = Duration::from_millis(400);

/// `line`, still open, with what they had said when they paused at `until_us`.
fn at_a_pause(call: &mut Call, line: &str, words: &str, until_us: u64) {
    let heard = HearingLine {
        r#final: false,
        until_us: Some(until_us),
        person_sure: None,
        sound: None,
        opened: None,
        ..final_line(line, words, 100 * S)
    };
    assert_eq!(heard.check(), Ok(()));
    call.words(&heard, until_us + 200 * MS);
}

/// Of an open line it is kept when its first words came, and not of one that had none before it was over.
#[test]
fn when_the_first_words_of_a_line_came_is_kept() {
    let mut call = Call::new();
    for line in ["l-1", "l-2"] {
        begun(&mut call, line, 100 * S);
    }
    at_a_pause(&mut call, "l-1", "Good night.", 101 * S);
    at_a_pause(&mut call, "l-1", "Good night, Lamp.", 102 * S);
    let first = Some(101 * S + 200 * MS);
    assert_eq!(call.read_and_ended_us("l-1"), (first, None));
    for line in ["l-1", "l-2"] {
        call.turn(line, TurnState::Ended, 103 * S);
        words(&mut call, line, "Good night, Lamp.", 104 * S);
    }
    assert_eq!(call.read_and_ended_us("l-1"), (first, Some(103 * S)));
    assert_eq!(call.read_and_ended_us("l-2"), (None, Some(103 * S)));
}

/// `line`, still open and growing, with its words so far.
fn so_far(call: &mut Call, line: &str, words: &str, now_us: u64) {
    let heard = HearingLine {
        r#final: false,
        sound: None,
        opened: Some(OpenedBy::Person),
        ..final_line(line, words, 100 * S)
    };
    assert_eq!(heard.check(), Ok(()));
    call.words(&heard, now_us);
}

/// What was heard since the lamp's name, while somebody was speaking already, opens with the name. The line is still whoever's
/// was speaking before: its words call nothing, and it is asked only whose they are.
#[test]
fn words_since_the_name_call_no_line_that_was_open_before_it() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    let heard = HearingLine {
        r#final: false,
        until_us: Some(107 * S),
        name_in_line: None,
        words_before_name: false,
        since_name: true,
        another_voice: false,
        person_sure: None,
        sound: None,
        opened: Some(OpenedBy::Person),
        ..final_line(
            "l-1",
            "Hey Lamp, who wrote Hamlet? for a third day",
            100 * S,
        )
    };
    assert_eq!(heard.check(), Ok(()));
    call.words(&heard, 107 * S);
    assert!(take(&mut call, 107 * S).is_empty());
    assert!(call.pauses_to_ask().is_empty());
    assert_eq!(call.whose_words_to_ask(), [heard]);
    // Over, with a radio's words, it is a radio's.
    words(&mut call, "l-1", "the oil price fell", 108 * S);
    assert!(
        !take(&mut call, 108 * S)
            .iter()
            .any(|verdict| verdict.called.open)
    );
}

/// The name in the first settled words calls the lamp while they still speak, once, though its sound was
/// missed; the line that is over adds only that it is for good.
#[test]
fn the_name_in_the_words_so_far_calls_it_before_the_line_is_over() {
    // By its growing words alone, and at a pause.
    for pause in [false, true] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        assert!(take(&mut call, 100 * S).is_empty());
        match pause {
            false => so_far(&mut call, "l-1", "Hey Lamp,", 101 * S),
            true => at_a_pause(&mut call, "l-1", "Hey Lamp", 101 * S),
        }
        let early = take(&mut call, 101 * S + 200 * MS);
        assert_eq!(early.len(), 1, "{early:?}");
        assert_eq!(early[0].called.why, Some(CalledWhy::Name));
        assert_eq!(early[0].kind, Some(CallKind::Start), "the lamp looks up");
        assert!(!early[0].settled);
        so_far(&mut call, "l-1", "Hey Lamp, what time", 102 * S);
        words(&mut call, "l-1", "Hey Lamp, what time is it?", 103 * S);
        let settled = settled_of(&mut call, 103 * S);
        assert_eq!(settled.called.why, Some(CalledWhy::Name));
        assert!(call.to_ask().is_empty(), "nobody has to be asked");
    }
}

/// An early greeting can be withdrawn in the final reading. Sound still
/// opens the line, but cannot raise an arm somebody asked to stay down.
#[test]
fn an_unconfirmed_opening_does_not_lift_a_folded_lamp() {
    for last in [
        no_words("l-1", 100 * S),
        final_line("l-1", "The lamp is on.", 100 * S),
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.99, 100 * S, 0);
        so_far(&mut call, "l-1", "Hey Lamp,", 101 * S);
        let early = take(&mut call, 101 * S);
        assert!(!early[0].name_confirmed);
        call.words(&last, 103 * S);
        if last.words.is_some() {
            assert_eq!(said(&mut call, 103 * S), waits("l-1"));
            answer(&mut call, "l-1", Answer::NotForIt);
        }
        let settled = settled_of(&mut call, 103 * S);
        assert_eq!(
            settled.called.why,
            last.words.is_none().then_some(CalledWhy::Name)
        );
        assert!(!settled.name_confirmed);
    }
}

/// Talk about a lamp, or to somebody with another name, calls nothing by its first words.
#[test]
fn words_about_a_lamp_call_nothing_while_they_are_said() {
    for said in [
        "the lamp in the hall is broken",
        "Lamp shades are expensive",
        "I said hey Lamp to it yesterday",
        "Hey Lampert, come here",
        "Hey Lynn, can you pass me that lamp",
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        let said: Vec<&str> = said.split(' ').collect();
        for n in 1..=said.len() {
            let at_us = 100 * S + n as u64 * 300 * MS;
            so_far(&mut call, "l-1", &said[..n].join(" "), at_us);
            assert_eq!(take(&mut call, at_us), [], "{:?}", &said[..n]);
        }
    }
}

/// The first words had its name and the whole ones have another: it is asked about like any line, and the
/// model's answer stands. With the name's sound heard too, that stands.
#[test]
fn a_name_the_whole_words_take_back_is_judged_like_any_line() {
    for sound in [false, true] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        if sound {
            call.heard(0.99, 100 * S, 0);
        }
        so_far(&mut call, "l-1", "Hey Lam, can you", 101 * S);
        assert!(take(&mut call, 101 * S)[0].called.open);
        words(&mut call, "l-1", "Hey Lan, can you pass me that?", 103 * S);
        if sound {
            assert!(settled_of(&mut call, 103 * S).called.open);
            continue;
        }
        let waits = take(&mut call, 103 * S);
        assert_eq!(
            (waits.len(), waits[0].called.open, waits[0].settled),
            (1, false, false)
        );
        // Checks that the model is asked about it.
        answer(&mut call, "l-1", Answer::NotForIt);
        assert!(!settled_of(&mut call, 104 * S).called.open);
    }
}

/// What is asked at a pause: until when, and whether whom it was said to is asked too.
fn asked_at_pauses(call: &mut Call, now_us: u64) -> Vec<(u64, bool)> {
    take(call, now_us);
    let asked = call.pauses_to_ask();
    asked
        .iter()
        .map(|pause| (pause.until_us, pause.to_whom))
        .collect()
}

/// With no talk open, whether they have finished is asked behind whom the words are for, and only of the lamp's. A line called by its name is
/// asked both at once, as is one while a talk is open, and one that is called at a later pause (hear-m2 on #13122, 29 Dec).
#[test]
fn with_no_talk_open_the_second_question_waits_for_the_first() {
    let at_first = |line: &str, words: &str, none: bool| {
        let mut call = Call::new();
        call.no_talk_is_open(none);
        begun(&mut call, line, 100 * S);
        at_a_pause(&mut call, line, words, 102 * S);
        take(&mut call, 102 * S);
        assert!(call.is_at_a_pause());
        let ask = call.pauses_to_ask().remove(0);
        assert!(ask.first && call.pauses_to_ask().is_empty());
        (call, ask.to_whom, ask.waits)
    };
    let (words, held) = ("what time is it", Finished::Asked);
    let (_, to_whom, waits) = at_first("l-1", "Hey Lamp, what time is it", true);
    assert!(!to_whom && !waits, "by its name");
    let (mut call, to_whom, waits) = at_first("l-1", words, false);
    assert!(to_whom && !waits, "in a talk");
    // Its service has the one question and never takes the other: nobody waits for that.
    assert_eq!(call.being_asked(102 * S).len(), 1);
    call.taken("l-1", Question::WhomAtAPause(102 * S));
    assert!(call.being_asked(110 * S).is_empty());
    for (answer, asks, unanswered) in [
        (Answer::ForTheLamp, true, false),
        (Answer::NobodyKnows, true, true),
        (Answer::NotForIt, false, false),
    ] {
        let (mut call, to_whom, waits) = at_first("l-1", words, true);
        assert!(to_whom && waits);
        assert_eq!(
            call.being_asked(102 * S)[0].finished,
            held,
            "the line is held"
        );
        let later = 102 * S + CallPause::EVERY.as_micros() as u64;
        call.taken("l-1", Question::WhomAtAPause(102 * S));
        assert_eq!(call.being_asked(later).len(), 1, "as its service has it");
        assert!(call.answered_at_a_pause("l-1", 102 * S, answer));
        let nobodys = call.is_nobodys("l-1", 102 * S, 103 * S);
        assert_eq!(nobodys.is_some(), !asks);
        let ask = call.pauses_to_ask();
        assert_eq!(ask.len(), usize::from(asks), "{answer:?}");
        if let Some(ask) = ask.first() {
            let (first, again) = (ask.first, ask.to_whom || ask.waits);
            assert_eq!((first, again, ask.unanswered), (false, false, unanswered));
            assert!(call.pauses_to_ask().is_empty(), "once");
            continue;
        }
        // Somebody else spoke since, and it is quiet again: still nobody's.
        call.turn("l-1", TurnState::Speaking, 103 * S);
        at_a_pause(&mut call, "l-1", words, 102 * S);
        assert!(call.pauses_to_ask().is_empty(), "nobody is asked again");
        call.heard(0.97, 105 * S, 0);
        take(&mut call, 105 * S);
        assert!(call.pauses_to_ask().is_empty(), "not of the words before");
        at_a_pause(&mut call, "l-1", "what time is it. Hey Lamp, what", 106 * S);
        take(&mut call, 106 * S);
        let ask = call.pauses_to_ask().remove(0);
        assert_eq!(
            (ask.until_us, ask.to_whom, ask.waits),
            (106 * S, false, false)
        );
    }
}

/// The pause answer is deliberately the opposite of the final one. It can
/// arrive before the line ends, while the new judge thinks, or after it answers.
fn try_pause(first: &HearingLine, last: &HearingLine, changed: bool, open: bool) {
    let (yes, no) = (Answer::ForTheLamp, Answer::NotForIt);
    let (right, wrong) = if open { (yes, no) } else { (no, yes) };
    let early = if changed { wrong } else { right };
    let (id, until) = (&first.line, 102 * S);
    for order in 0..3 {
        let mut call = Call::new();
        let partial = HearingLine {
            r#final: false,
            until_us: Some(until),
            ..first.clone()
        };
        assert_eq!(partial.check(), Ok(()));
        assert_eq!(last.check(), Ok(()));
        call.words(&partial, until);
        assert_eq!(asked_at_pauses(&mut call, until), [(until, true)]);
        if order == 0 {
            assert!(call.answered_at_a_pause(id, until, early));
        }
        call.words(last, 103 * S);
        let mut verdicts = call.take(103 * S);
        let asked = call.to_ask();
        assert_eq!(asked.len(), usize::from(changed));
        if order == 1 {
            assert_eq!(call.answered_at_a_pause(id, until, early), !changed);
        }
        if changed {
            assert_eq!(asked.as_slice(), std::slice::from_ref(id));
            call.answered(id, right);
        }
        if order == 2 {
            assert_eq!(call.answered_at_a_pause(id, until, early), !changed);
        }
        verdicts.extend(call.take(104 * S));
        assert!(call.take(105 * S).is_empty());
        assert!(call.to_ask().is_empty());
        let settled: Vec<_> = verdicts.iter().filter(|v| v.settled).collect();
        assert_eq!(settled.len(), 1);
        assert_eq!(settled[0].called.open, open);
        assert!(!call.answered_at_a_pause(id, until, wrong));
    }
}

#[test]
fn speaker_evidence_is_part_of_a_pause_verdict() {
    let plain = final_line("l-1", "Ten past eight, I think.", 100 * S);
    let with = |voice, sure, face: Option<&str>| HearingLine {
        sound: Some(pai_msgs::HeardSound {
            for_ms: 900,
            over_room_db: None,
            heard_by: None,
            early: false,
            voice,
            finished: None,
            named: false,
            sure: None,
        }),
        person_sure: sure,
        face: face.map(str::to_owned),
        who: face.map(|_| 1),
        ..plain.clone()
    };
    let voice = with(Some(1), None, None);
    let noise = with(None, Some(5), None);
    let face = with(None, None, Some("f1"));
    for open in [true, false] {
        for extra in [&voice, &noise, &face] {
            try_pause(&plain, extra, true, open);
            try_pause(extra, &plain, true, open);
            try_pause(extra, extra, false, open);
        }
        try_pause(&voice, &with(Some(2), None, None), true, open);
        try_pause(&noise, &with(None, Some(6), None), true, open);
        for sure in [50, 91, 99, 100] {
            let speech = with(None, Some(sure), None);
            try_pause(&plain, &speech, false, open);
            try_pause(&speech, &plain, false, open);
            try_pause(&speech, &noise, true, open);
            try_pause(&noise, &speech, true, open);
        }
        try_pause(&face, &with(None, None, Some("f2")), true, open);
        // An empty sound report, duration and loudness say nothing about who spoke.
        try_pause(&plain, &with(None, None, None), false, open);
        let mut longer = voice.clone();
        longer.sound.as_mut().unwrap().for_ms += 300;
        longer.sound.as_mut().unwrap().over_room_db = Some(18);
        try_pause(&voice, &longer, false, open);
    }
}

/// At a pause both are asked at once; the voice is told that they have finished, and the line over
/// with the same words is settled by the answer there is. Nobody is asked twice.
#[test]
fn a_line_that_ends_at_its_pause_is_settled_with_nobody_asked_again() {
    for (said, open) in [(Answer::ForTheLamp, true), (Answer::NotForIt, false)] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        at_a_pause(&mut call, "l-1", "what time is it?", 102 * S);
        assert_eq!(asked_at_pauses(&mut call, 102 * S), [(102 * S, true)]);
        assert!(asked_at_pauses(&mut call, 102 * S).is_empty(), "once");
        call.answered_at_a_pause("l-1", 102 * S, said);
        let told = call
            .finished("l-1", 102 * S, QUIET, Finished::Yes, 103 * S)
            .unwrap();
        assert_eq!(told.check(), Ok(()));
        assert_eq!(
            (told.line.as_str(), told.until_us, told.finished),
            ("l-1", 102 * S, Finished::Yes)
        );
        assert!(take(&mut call, 103 * S).is_empty(), "no verdict yet");
        // The same words, in another case: its marks were there at the pause already.
        words(&mut call, "l-1", "What time is it?", 103 * S);
        let settled = settled_of(&mut call, 103 * S);
        assert_eq!(settled.called.open, open);
        assert!(call.to_ask().is_empty());
        assert_eq!(
            call.finished("l-1", 102 * S, QUIET, Finished::No, 104 * S),
            None
        );
    }
}

/// Not finished, and all quiet since, it is asked again, and whom it was for is not. Once somebody
/// speaks it isn't, and the next pause is asked about anew.
#[test]
fn one_who_stops_to_think_is_asked_about_until_they_go_on() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    at_a_pause(&mut call, "l-1", "Can you set a timer for", 102 * S);
    assert_eq!(asked_at_pauses(&mut call, 102 * S), [(102 * S, true)]);
    call.answered_at_a_pause("l-1", 102 * S, Answer::ForTheLamp);
    call.turn("l-1", TurnState::Pausing, 102 * S + 200 * MS);
    let no = call.finished("l-1", 102 * S, QUIET, Finished::No, 103 * S);
    assert_eq!(no.unwrap().finished, Finished::No);
    let again = call.pauses_to_ask();
    assert_eq!((again.len(), again[0].to_whom), (1, false));
    assert_eq!(again[0].waited, [QUIET], "it is told that it waited");
    call.turn("l-1", TurnState::Resumed, 104 * S);
    assert!(
        call.finished("l-1", 102 * S, QUIET, Finished::No, 104 * S)
            .is_some()
    );
    assert!(asked_at_pauses(&mut call, 104 * S).is_empty());
    at_a_pause(
        &mut call,
        "l-1",
        "Can you set a timer for ten minutes?",
        106 * S,
    );
    assert_eq!(asked_at_pauses(&mut call, 106 * S), [(106 * S, true)]);
    // An answer about the pause before says nothing of this one.
    assert_eq!(
        call.finished("l-1", 102 * S, QUIET, Finished::Yes, 106 * S),
        None
    );
    assert!(!call.answered_at_a_pause("l-1", 102 * S, Answer::NotForIt));
    assert!(call.answered_at_a_pause("l-1", 106 * S, Answer::ForTheLamp));
    words(
        &mut call,
        "l-1",
        "Can you set a timer for ten minutes?",
        107 * S,
    );
    assert!(settled_of(&mut call, 107 * S).called.open);
}

/// Others follow, as is said before anybody knows that the line is the lamp's; at their next pause both are known. What is asked about then
/// is the words before the first of the two, as the others spoke in it already.
#[test]
fn words_that_others_spoke_in_are_not_taken_for_the_callers_own() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    let theirs = "What time is it?";
    let mut paused = |words: &str, at: u64, answer: Option<Answer>, others: bool| {
        at_a_pause(&mut call, "l-1", words, at);
        call.pauses_to_ask();
        if let Some(answer) = answer {
            assert!(call.answered_at_a_pause("l-1", at, answer));
        }
        call.finished("l-1", at, QUIET, Finished::No, at + S);
        others && call.others_follow("l-1", at)
    };
    assert!(!paused(theirs, 102 * S, None, false));
    let on = format!("{theirs} No, I fell");
    assert!(!paused(&on, 104 * S, None, true), "whose line it is");
    let on = format!("{on} asleep after the");
    assert!(paused(&on, 106 * S, Some(Answer::ForTheLamp), true));
    let asked = call.pauses_to_ask();
    let words: Vec<&str> = (asked.iter())
        .filter_map(|pause| pause.line.words.as_deref())
        .collect();
    assert_eq!(words, [theirs]);
}

/// They had finished, and somebody else's words came behind it: at the next pause it is known up to where it had said so, also
/// where nobody could say anything at one in between. Once it says that they are in the middle of it, the new words are theirs.
#[test]
fn a_pause_behind_the_one_they_were_done_at_is_known_as_that() {
    let theirs = "Hey Lamp, how far is the moon?";
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    let mut paused = |words: &str, at: u64, finished: Finished| {
        at_a_pause(&mut call, "l-1", words, at);
        let asked = call.pauses_to_ask();
        let asked = asked.iter().find(|pause| pause.until_us == at).unwrap();
        let (said_done, line) = (asked.said_done.clone(), asked.line.clone());
        if finished == Finished::Yes {
            call.done_with(&line, at);
        }
        call.finished("l-1", at, QUIET, finished, at + S);
        said_done
    };
    assert_eq!(paused(theirs, 102 * S, Finished::Yes), None);
    let on = format!("{theirs} So I told");
    let done = Some(theirs.to_owned());
    assert_eq!(paused(&on, 104 * S, Finished::NotKnown), done);
    // Its first words are read otherwise there: nobody can say which came behind them.
    let otherwise = "Hey Lamp, how far is the room? So I told him";
    assert_eq!(paused(otherwise, 105 * S, Finished::NotKnown), None);
    let on = format!("{on} him that");
    assert_eq!(paused(&on, 106 * S, Finished::No), done);
    let on = format!("{on} it was");
    assert_eq!(paused(&on, 108 * S, Finished::No), None);
}

/// Each question belongs to what it is about: the one of a pause to that pause, whether they have finished to the open line,
/// what its words so far seem to a line that isn't judged. Whom a line that is over was said to is asked to its end.
#[test]
fn a_question_ends_with_what_it_is_about() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    so_far(&mut call, "l-1", "Can you", 101 * S);
    assert_eq!(call.so_far_to_ask().len(), 1);
    assert!(call.still_asks("l-1", Question::SoFar(call.so_far_number("l-1"))));
    at_a_pause(&mut call, "l-1", "Can you set a timer for", 102 * S);
    assert_eq!(asked_at_pauses(&mut call, 102 * S), [(102 * S, true)]);
    let first = [Question::WhomAtAPause(102 * S), Question::Finished(102 * S)];
    let second = [Question::WhomAtAPause(106 * S), Question::Finished(106 * S)];
    assert!(first.iter().all(|&one| call.still_asks("l-1", one)));
    at_a_pause(
        &mut call,
        "l-1",
        "Can you set a timer for ten minutes?",
        106 * S,
    );
    assert_eq!(asked_at_pauses(&mut call, 106 * S), [(106 * S, true)]);
    assert!(!first.iter().any(|&one| call.still_asks("l-1", one)));
    assert!(second.iter().all(|&one| call.still_asks("l-1", one)));
    // A sound without a word: whether they have finished was asked of these words, and whom they were said to is asked anew.
    at_a_pause(
        &mut call,
        "l-1",
        "Can you set a timer for ten minutes?",
        107 * S,
    );
    assert!(!call.still_asks("l-1", second[0]) && call.still_asks("l-1", second[1]));
    // It is over with other words than at its pause: it is asked about as a whole.
    words(
        &mut call,
        "l-1",
        "Can you set a timer for ten minutes, please?",
        108 * S,
    );
    assert!(!second.iter().any(|&one| call.still_asks("l-1", one)));
    assert!(call.still_asks("l-1", Question::Whom { better: false }));
}

/// They had finished, and a radio goes on in their line: at its next pause that holds and isn't asked again. It was said of
/// those words: with any other there, though the ears only read the same sound better, by another voice, or where the lamp
/// was only to say something to somebody in the middle of it, they are asked about anew.
#[test]
fn that_they_have_finished_holds_for_the_words_it_was_said_of() {
    let paused = |words: &str, until_us: u64, voice: Option<u64>, again: Option<ReadAgain>| {
        let sound = voice.map(|voice| HeardSound {
            for_ms: 1_000,
            over_room_db: None,
            heard_by: Some(HeardBy::Nova),
            early: false,
            voice: Some(voice),
            finished: None,
            named: false,
            sure: None,
        });
        HearingLine {
            r#final: false,
            until_us: Some(until_us),
            person_sure: None,
            opened: None,
            sound,
            again,
            ..final_line("l-1", words, 100 * S)
        }
    };
    let short = "Set a timer for ten";
    let first = paused(short, 102 * S, Some(3), None);
    let better = |words: &str| Some(paused(words, 102 * S, Some(3), Some(ReadAgain::Better)));
    let next = |words: &str, voice: Option<u64>| paused(words, 104 * S, voice, None);
    let longer = "Set a timer for ten or";
    for (what, done, before, after, then, holds) in [
        (
            "the same",
            true,
            None,
            None,
            next("set a timer for ten.", Some(3)),
            true,
        ),
        (
            "nobody knows whose voice",
            true,
            None,
            None,
            next(short, None),
            true,
        ),
        ("a new word", true, None, None, next(longer, Some(3)), false),
        (
            "another voice",
            true,
            None,
            None,
            next(short, Some(4)),
            false,
        ),
        (
            "only to say something",
            false,
            None,
            None,
            next(short, Some(3)),
            false,
        ),
        (
            "read the same again",
            true,
            None,
            better(short),
            next(short, Some(3)),
            true,
        ),
        (
            "read longer since",
            true,
            None,
            better(longer),
            next(longer, Some(3)),
            false,
        ),
        (
            "read longer meanwhile",
            true,
            better(longer),
            None,
            next(longer, Some(3)),
            false,
        ),
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.words(&first, 102 * S + 200 * MS);
        let asked = call.pauses_to_ask();
        assert_eq!((asked.len(), asked[0].finished), (1, false), "{what}");
        if let Some(heard) = &before {
            call.words(heard, 102 * S + 400 * MS);
        }
        if done {
            call.done_with(&asked[0].line, 102 * S);
        }
        let told = call.finished("l-1", 102 * S, QUIET, Finished::Yes, 103 * S);
        assert_eq!(told.unwrap().finished, Finished::Yes, "{what}");
        if let Some(heard) = &after {
            call.words(heard, 103 * S);
        }
        call.words(&then, 104 * S + 200 * MS);
        let asked = call.pauses_to_ask();
        assert_eq!((asked.len(), asked[0].until_us), (1, 104 * S), "{what}");
        // The better reader has told the line before: what was said holds once it has the same words here, and is told then.
        let Some(heard) = &after else {
            assert_eq!(asked[0].finished, holds, "{what}");
            continue;
        };
        assert!(!asked[0].finished, "{what}");
        let heard = HearingLine {
            until_us: Some(104 * S),
            ..heard.clone()
        };
        call.words(&heard, 104 * S + 600 * MS);
        let asked = call.pauses_to_ask();
        assert_eq!(asked.iter().any(|ask| ask.finished), holds, "{what}");
        assert!(!asked.iter().any(|ask| ask.first), "its answer is begun");
        assert_eq!(asked.len(), usize::from(holds), "{what}");
    }
}

/// A sound without a word, their chair or the lamp's own voice, is no answer to what they were waited for: at its pause the
/// silence is still the one since their last word, and what was said of it is told. The line waits for the answer as at any
/// pause. With another word it is all new.
#[test]
fn a_sound_without_a_word_begins_no_new_silence() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    let short = "How long does the dough have to";
    at_a_pause(&mut call, "l-1", short, 102 * S);
    let ask = call.pauses_to_ask();
    assert_eq!((ask[0].since_us, ask[0].first), (102 * S, true));
    call.finished("l-1", 102 * S, QUIET, Finished::No, 103 * S);
    let mut waited = vec![QUIET];
    for (n, at) in [110 * S, 120 * S].into_iter().enumerate() {
        call.turn("l-1", TurnState::Resumed, at - S);
        at_a_pause(&mut call, "l-1", short, at);
        let ask = call.pauses_to_ask();
        assert_eq!((ask.len(), ask[0].until_us), (1, at));
        assert_eq!((ask[0].since_us, ask[0].first), (102 * S, true));
        assert_eq!(ask[0].waited, waited, "{n}");
        assert!(!ask[0].finished);
        // Nothing was said of this pause yet, so the hearing is told that it is asked about.
        let said = call.being_asked(at + 1);
        assert_eq!((said.len(), said[0].until_us), (1, at));
        let no = call.finished("l-1", at, QUIET, Finished::No, at + S);
        assert_eq!(no.unwrap().finished, Finished::No);
        waited.push(Duration::from_micros(at - 102 * S) + QUIET);
        assert_eq!(call.pauses_to_ask()[0].waited, waited, "quiet still");
    }
    call.turn("l-1", TurnState::Resumed, 129 * S);
    at_a_pause(
        &mut call,
        "l-1",
        "How long does the dough have to rest?",
        130 * S,
    );
    let ask = call.pauses_to_ask();
    assert_eq!((ask[0].since_us, ask[0].first), (130 * S, true));
    assert!(ask[0].waited.is_empty());
}

/// The model answers of the pause before, and only a sound without a word came since: it was said of these very words. "Done"
/// ends the line at the pause it is in now, and "middle" is told with the next question.
#[test]
fn what_is_said_after_a_sound_without_a_word_still_holds() {
    let begun_with = |then: &str| {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        at_a_pause(&mut call, "l-1", "Can you fly?", 102 * S);
        let asked = call.pauses_to_ask().remove(0).line;
        call.turn("l-1", TurnState::Resumed, 103 * S);
        at_a_pause(&mut call, "l-1", then, 104 * S);
        assert_eq!(call.pauses_to_ask().len(), 1);
        (call, asked)
    };
    let said = |call: &mut Call, finished| call.finished("l-1", 102 * S, QUIET, finished, 105 * S);
    let (mut call, asked) = begun_with("Can you fly?");
    call.done_with(&asked, 102 * S);
    let yes = said(&mut call, Finished::Yes).unwrap();
    assert_eq!((yes.finished, yes.until_us), (Finished::Yes, 104 * S));
    let (mut call, _) = begun_with("Can you fly?");
    assert_eq!(said(&mut call, Finished::No), None);
    assert!(call.pauses_to_ask().is_empty(), "it is being asked");
    let no = call.finished("l-1", 104 * S, QUIET, Finished::No, 106 * S);
    assert_eq!(no.unwrap().finished, Finished::No);
    let then = Duration::from_micros(2 * S) + QUIET;
    assert_eq!(call.pauses_to_ask()[0].waited, [QUIET, then]);
    // Of other words it says nothing.
    let (mut call, _) = begun_with("Can you fly to");
    assert_eq!(said(&mut call, Finished::Yes), None);
}

/// A line that opens with the lamp's name is read by the quick reader and, at each pause, by the better one behind it. Whether
/// a word came is seen in one reader's words alone: the quick one's lack what the better one has, and the two spell the same
/// sound differently (Reviewer 1 on #12992, 27 Dec).
#[test]
fn two_readers_of_a_line_agree_on_its_silence_each_with_itself() {
    let quick = "Hey Lamb, how long does the do have to";
    let better = "Hey Lamp, how long does the dough have to";
    let longer = "Hey Lamp, how long does the dough have to rest in the";
    let read = |call: &mut Call, words: &str, until_us: u64, again: Option<ReadAgain>| {
        let heard = HearingLine {
            r#final: false,
            until_us: Some(until_us),
            person_sure: None,
            sound: None,
            opened: None,
            again,
            ..final_line("l-1", words, 100 * S)
        };
        call.words(&heard, until_us + 200 * MS);
    };
    let second_pause = || {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        read(&mut call, quick, 102 * S, None);
        read(&mut call, better, 102 * S, Some(ReadAgain::Better));
        assert_eq!(call.pauses_to_ask().len(), 1);
        call.finished("l-1", 102 * S, QUIET, Finished::No, 103 * S);
        assert_eq!(call.pauses_to_ask()[0].waited, [QUIET]);
        call.turn("l-1", TurnState::Resumed, 109 * S);
        read(&mut call, quick, 110 * S, None);
        call
    };
    let asked = |call: &mut Call| {
        let ask = call.pauses_to_ask().remove(0);
        (ask.since_us, ask.waited)
    };
    // The better words aren't there yet, and may have one more: nothing is told of a longer silence, and nothing said of the
    // words before ends the line.
    let mut call = second_pause();
    assert_eq!(asked(&mut call), (110 * S, Vec::new()));
    assert_eq!(
        call.finished("l-1", 102 * S, QUIET, Finished::Yes, 111 * S),
        None
    );
    // They are the same as before: it is one silence.
    read(&mut call, better, 110 * S, Some(ReadAgain::Better));
    call.finished("l-1", 110 * S, QUIET, Finished::No, 111 * S);
    assert_eq!(
        asked(&mut call),
        (102 * S, vec![QUIET]),
        "that was said of the quick words"
    );
    let second = Duration::from_micros(8 * S) + QUIET;
    call.finished("l-1", 110 * S, QUIET, Finished::No, 112 * S);
    assert_eq!(asked(&mut call), (102 * S, vec![QUIET, second]));
    // Nor does a "done" said of the better words, until they are there again.
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    read(&mut call, better, 102 * S, None);
    read(&mut call, better, 102 * S, Some(ReadAgain::Better));
    let of = call.pauses_to_ask().remove(0).line;
    call.done_with(&of, 102 * S);
    call.finished("l-1", 102 * S, QUIET, Finished::Yes, 103 * S);
    read(&mut call, better, 110 * S, None);
    assert!(!call.pauses_to_ask()[0].finished);
    // It comes while only the quick reader has spoken again, who spells it differently: it is told as the better words are
    // there (Sounds on #13006, 27 Dec).
    let late = |first: &str, then: &str| {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        read(&mut call, quick, 102 * S, None);
        if first == better {
            read(&mut call, better, 102 * S, Some(ReadAgain::Better));
        }
        let of = call.pauses_to_ask().remove(0).line;
        if first != better {
            read(&mut call, then, 102 * S, Some(ReadAgain::Better));
        }
        call.turn("l-1", TurnState::Resumed, 109 * S);
        read(&mut call, quick, 110 * S, None);
        call.pauses_to_ask();
        call.done_with(&of, 102 * S);
        call.finished("l-1", 102 * S, QUIET, Finished::Yes, 111 * S);
        read(&mut call, then, 110 * S, Some(ReadAgain::Better));
        call.pauses_to_ask().iter().any(|ask| ask.finished)
    };
    assert!(late(better, better));
    assert!(!late(better, longer), "they have a word more");
    assert!(!late(quick, longer), "it was asked of less than they said");
    // They have a word more: it is this one's alone.
    let mut call = second_pause();
    read(&mut call, longer, 110 * S, Some(ReadAgain::Better));
    assert_eq!(asked(&mut call), (110 * S, Vec::new()));
    assert_eq!(
        call.finished("l-1", 102 * S, QUIET, Finished::Yes, 111 * S),
        None
    );
    call.finished("l-1", 110 * S, QUIET, Finished::No, 111 * S);
    assert_eq!(asked(&mut call), (110 * S, vec![QUIET]));
}

/// "Middle" is said of the words that were asked about. Read better, with others for the same sound, they are asked about as
/// new, whether the answer was there before them or comes after; read the same, it holds.
#[test]
fn what_was_said_of_a_garbled_line_is_not_told_of_the_better_words() {
    let quick = "Hey Lamp. Sing me yourself. A lout.";
    let better = "Hey, Lamp. Sing me something yourself, out loud.";
    let read = |call: &mut Call, words: &str, again: Option<ReadAgain>| {
        let heard = HearingLine {
            r#final: false,
            until_us: Some(102 * S),
            person_sure: None,
            sound: None,
            opened: None,
            again,
            ..final_line("l-1", words, 100 * S)
        };
        call.words(&heard, 103 * S);
    };
    let no = |call: &mut Call| {
        let no = call.finished("l-1", 102 * S, QUIET, Finished::No, 104 * S);
        assert_eq!(no.unwrap().finished, Finished::No);
    };
    for (then, answered_before, waited) in [
        (better, true, vec![]),
        (better, false, vec![]),
        (quick, true, vec![QUIET]),
        (quick, false, vec![QUIET]),
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        read(&mut call, quick, None);
        assert_eq!(call.pauses_to_ask().len(), 1);
        if answered_before {
            no(&mut call);
        }
        read(&mut call, then, Some(ReadAgain::Better));
        if !answered_before {
            no(&mut call);
        }
        let ask = call.pauses_to_ask();
        assert_eq!(ask[0].line.words.as_deref(), Some(then));
        assert_eq!(ask[0].waited, waited, "{then} {answered_before}");
        // What is said of these is told with the next.
        no(&mut call);
        assert_eq!(call.pauses_to_ask()[0].waited.len(), waited.len() + 1);
    }
}

/// A radio goes on in their line. While nobody knows whose voice it is, nobody asks again; the voice
/// says the same pause again once it knows that it isn't theirs, and then they are asked about.
#[test]
fn a_radio_that_goes_on_is_not_the_one_who_paused() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    let pause = |call: &mut Call| at_a_pause(call, "l-1", "Can you set a timer for", 102 * S);
    pause(&mut call);
    assert_eq!(asked_at_pauses(&mut call, 102 * S), [(102 * S, true)]);
    call.turn("l-1", TurnState::Resumed, 103 * S);
    // Said again while the model is being asked: not asked twice.
    pause(&mut call);
    assert!(asked_at_pauses(&mut call, 103 * S).is_empty());
    call.turn("l-1", TurnState::Resumed, 103 * S + 1);
    let no = call.finished("l-1", 102 * S, QUIET, Finished::No, 104 * S);
    assert_eq!(no.unwrap().finished, Finished::No);
    assert!(call.pauses_to_ask().is_empty());
    pause(&mut call);
    let again = call.pauses_to_ask();
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].waited, [QUIET], "it is told that it waited");
    assert!(!again[0].to_whom);
    // Nor is the second question put twice.
    call.turn("l-1", TurnState::Resumed, 105 * S);
    pause(&mut call);
    assert!(call.pauses_to_ask().is_empty());
}

/// Beside a radio the line's own pause is asked about first, and then what the asker said alone: they
/// had stopped before that pause. The pause told last is the one asked about, whichever was earlier.
#[test]
fn the_askers_own_words_are_asked_about_though_they_stopped_before_the_last_pause() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    let both = "before noon Hey Lamp, why is the sky blue? In the";
    at_a_pause(&mut call, "l-1", both, 104 * S);
    assert_eq!(asked_at_pauses(&mut call, 104 * S), [(104 * S, true)]);
    let theirs = "Hey Lamp, why is the sky blue?";
    at_a_pause(&mut call, "l-1", theirs, 103 * S);
    let ask = call.pauses_to_ask();
    assert_eq!(ask.len(), 1);
    assert_eq!(ask[0].until_us, 103 * S);
    assert_eq!(ask[0].line.words.as_deref(), Some(theirs));
    // The answer to the pause before it says nothing any more.
    let of = |call: &mut Call, until_us| {
        call.finished("l-1", until_us, QUIET, Finished::Yes, 105 * S)
            .map(|told| told.until_us)
    };
    assert_eq!(of(&mut call, 104 * S), None);
    assert_eq!(of(&mut call, 103 * S), Some(103 * S));
}

/// The model gave nothing the last time, so the voice is told at once that nobody knows, while it is
/// being asked. That ends no asking: the same pause said again asks no second time beside it.
#[test]
fn what_is_told_before_the_answer_ends_no_asking() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    let pause = |call: &mut Call| at_a_pause(call, "l-1", "Can you set a timer for", 102 * S);
    pause(&mut call);
    assert_eq!(asked_at_pauses(&mut call, 102 * S), [(102 * S, true)]);
    let told = call.no_answer_yet("l-1", 102 * S, 102 * S + 1).unwrap();
    assert_eq!(told.check(), Ok(()));
    assert_eq!(told.finished, Finished::NotKnown);
    assert_eq!(call.no_answer_yet("l-1", 101 * S, 102 * S + 1), None);
    call.turn("l-1", TurnState::Resumed, 103 * S);
    pause(&mut call);
    assert!(call.pauses_to_ask().is_empty(), "it is being asked");
    let no = call.finished("l-1", 102 * S, QUIET, Finished::No, 104 * S);
    assert_eq!(no.unwrap().finished, Finished::No);
    assert_eq!(call.pauses_to_ask().len(), 1);
}

/// While the model is asked it is said so, at once and again, until it has answered: the line waits for it. Not of a line
/// that goes on or is over, nor once it said "no", as the line stays open for that.
#[test]
fn that_a_pause_is_being_asked_about_is_said_again_until_there_is_an_answer() {
    let every = CallPause::EVERY.as_micros() as u64;
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    let at = 102 * S;
    at_a_pause(&mut call, "l-1", "Can you set a timer for", at);
    assert!(call.being_asked(at).is_empty(), "nobody was asked yet");
    assert_eq!(asked_at_pauses(&mut call, at), [(at, true)]);
    let said = call.being_asked(at + 1);
    assert_eq!(said.len(), 1);
    assert_eq!((said[0].finished, said[0].until_us), (Finished::Asked, at));
    assert_eq!(said[0].check(), Ok(()));
    // Its service hasn't taken the question: it may not be there at all.
    assert!(call.being_asked(at + 1 + every).is_empty());
    call.taken("l-1", Question::Finished(at - 1));
    assert!(call.being_asked(at + 1 + every).is_empty(), "another pause");
    call.taken("l-1", Question::Finished(at));
    assert!(call.being_asked(at + every).is_empty(), "too soon");
    assert_eq!(call.being_asked(at + 1 + every).len(), 1);
    // They go on: another pause is asked about for itself.
    call.turn("l-1", TurnState::Resumed, 103 * S);
    assert!(call.being_asked(at + 9 * every).is_empty());
    let next = 104 * S;
    at_a_pause(&mut call, "l-1", "Can you set a timer for ten", next);
    assert_eq!(call.pauses_to_ask().len(), 1);
    assert_eq!(call.being_asked(next + 1)[0].until_us, next);
    assert!(call.being_asked(next + 9 * every).is_empty(), "taken anew");
    call.taken("l-1", Question::Finished(next));
    call.finished("l-1", next, QUIET, Finished::No, next + 2);
    assert_eq!(
        call.pauses_to_ask().len(),
        1,
        "quiet still, it is asked again"
    );
    assert!(call.being_asked(next + 9 * every).is_empty());
}

/// Whether a pause is waited for is settled as it is asked about: a model that had failed by then holds nobody, and a
/// failure that comes later, of another pause, cuts nobody off.
#[test]
fn whether_a_pause_is_waited_for_is_its_own() {
    let mut call = Call::new();
    for (line, at) in [("l-1", 102 * S), ("l-2", 104 * S)] {
        begun(&mut call, line, at - 2 * S);
        at_a_pause(&mut call, line, "Can you set a timer for", at);
    }
    assert_eq!(call.pauses_to_ask().len(), 2);
    let told = call.no_answer_yet("l-1", 102 * S, 104 * S).unwrap();
    assert_eq!(told.finished, Finished::NotKnown);
    let asked = call.being_asked(104 * S + 1);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].line, "l-2");
}

/// The words so far of a line that goes on are asked about as they come, one question at a time and always with the newest.
/// A yes is told once and calls nothing; it stands until the line is settled, whatever that says. A no is never told.
#[test]
fn a_line_that_seems_for_the_lamp_says_so_once_until_it_is_settled() {
    let goes_on = |call: &mut Call, words: &str| {
        let open = serde_json::json!({"line": "l-1", "final": false, "called": {"open": false},
            "start_us": 100 * S, "words": words, "opened": "person"});
        call.words(&serde_json::from_value(open).unwrap(), 101 * S);
    };
    let asks = |call: &mut Call| -> Vec<String> {
        let lines = call.so_far_to_ask().into_iter();
        lines.map(|line| line.words.unwrap()).collect()
    };
    for (said, open) in [(Answer::NotForIt, false), (Answer::ForTheLamp, true)] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        goes_on(&mut call, "Can");
        assert_eq!(asks(&mut call), ["Can"]);
        goes_on(&mut call, "Can you");
        goes_on(&mut call, "Can you make");
        assert!(asks(&mut call).is_empty(), "one is asked already");
        call.answered_so_far("l-1", Some(false), 101 * S);
        assert!(take(&mut call, 101 * S).is_empty(), "a no is not told");
        assert_eq!(asks(&mut call), ["Can you make"]);
        call.answered_so_far("l-1", Some(true), 102 * S);
        let told = take(&mut call, 102 * S);
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].seems_for_it && !told[0].called.open && !told[0].settled);
        goes_on(&mut call, "Can you make it warmer");
        assert!(asks(&mut call).is_empty(), "it is said already");
        assert!(call.to_ask().is_empty(), "the judge has not been asked");
        // Over, and the judge is being asked: it still seems so.
        words(&mut call, "l-1", "Can you make it warmer?", 104 * S);
        for early in take(&mut call, 104 * S) {
            assert!(early.seems_for_it && !early.called.open, "{early:?}");
        }
        answer(&mut call, "l-1", said);
        let settled = settled_of(&mut call, 105 * S);
        assert_eq!((settled.called.open, settled.seems_for_it), (open, false));
        // An answer that comes after that says nothing.
        call.answered_so_far("l-1", Some(true), 106 * S);
        assert!(take(&mut call, 106 * S).is_empty());
    }
    // Opened by a hand or a paired computer, it is called already: nobody is asked.
    for opened in ["touch", "computer"] {
        let mut call = Call::new();
        let open = serde_json::json!({"line": "l-1", "final": false, "called": {"open": false},
            "start_us": 100 * S, "words": "Can you make", "opened": opened});
        call.words(&serde_json::from_value(open).unwrap(), 101 * S);
        assert!(asks(&mut call).is_empty(), "{opened}");
    }
    // Called by its name already, nobody is asked.
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    goes_on(&mut call, "Hey Lamp, make");
    take(&mut call, 101 * S);
    assert!(asks(&mut call).is_empty());
}

/// Called by the sound alone, and they talk on without a pause: it is asked whom their words are for all the same, those that came since the
/// sound. For somebody else, the call is taken back there; it stood for a minute (29 Dec, #13122). For the lamp, or where nobody can tell, it
/// stands. A line with its name written, before or meanwhile, is a call whatever is said of it.
#[test]
fn a_call_by_the_sound_alone_is_asked_about_while_they_talk_on() {
    let goes_on = |call: &mut Call, words: &str| so_far(call, "l-1", words, 101 * S);
    let asks =
        |call: &mut Call| Vec::from_iter(call.so_far_to_ask().into_iter().map(|line| line.line));
    let name = Some(CalledWhy::Name);
    for (what, said, back) in [
        ("others", Some(false), true),
        ("the lamp", Some(true), false),
        ("nobody can tell", None, false),
        ("written meanwhile", Some(false), false),
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        goes_on(&mut call, "I said the left");
        assert_eq!(asks(&mut call), ["l-1"], "as any line");
        call.answered_so_far("l-1", Some(false), 101 * S);
        assert_eq!(take(&mut call, 101 * S), [], "it had called nobody");
        // Asked once more, and the sound comes before the answer: that one is about the words before it.
        goes_on(&mut call, "I said the left one");
        assert_eq!(asks(&mut call), ["l-1"]);
        assert!(call.still_asks("l-1", Question::SoFar(call.so_far_number("l-1"))));
        call.heard(0.97, 101 * S, 0);
        assert_eq!(why(&mut call, 102 * S), name);
        assert!(!call.still_asks("l-1", Question::SoFar(call.so_far_number("l-1"))));
        assert!(asks(&mut call).is_empty(), "no word since");
        // What comes first is the name's own, read as something else.
        goes_on(&mut call, "I said the left Thailand");
        goes_on(&mut call, "I said the left thailand.");
        assert!(asks(&mut call).is_empty(), "the sound itself");
        goes_on(&mut call, "I said the left one, not");
        assert_eq!(asks(&mut call), ["l-1"], "{what}");
        assert!(call.still_asks("l-1", Question::SoFar(call.so_far_number("l-1"))));
        assert!(asks(&mut call).is_empty(), "once at a time");
        if what == "written meanwhile" {
            goes_on(&mut call, "Hey Lamp, not the left one");
        }
        call.answered_so_far("l-1", said, 103 * S);
        let told = take(&mut call, 103 * S);
        assert_eq!(told.len(), usize::from(back), "{what}: {told:?}");
        assert!(
            told.iter()
                .all(|one| !one.called.open && one.check().is_ok())
        );
        goes_on(&mut call, "I said the left one, not the other");
        let again = if back || said.is_none() { 1 } else { 0 };
        assert_eq!(asks(&mut call).len(), again, "{what}");
        // A surer sound later in it calls anew.
        call.heard(0.99, 104 * S, 0);
        let anew = take(&mut call, 105 * S);
        assert_eq!(
            anew.iter().filter(|one| one.called.open).count(),
            usize::from(back),
            "{what}"
        );
    }
}

/// Talk to somebody else, and behind it "Hey Lamp" once more, not quite as sure as the first: that one calls, and what was said of the words before it
/// says nothing of it (Look-up on #13122, 29 Dec).
#[test]
fn a_softer_second_sound_behind_the_words_calls() {
    let name = Some(CalledWhy::Name);
    for paused in [true, false] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.97, 100 * S, 0);
        assert_eq!(why(&mut call, 101 * S), name);
        so_far(&mut call, "l-1", "Thailand", 101 * S);
        let words = "Thailand, the left one, Ann";
        if paused {
            at_a_pause(&mut call, "l-1", words, 103 * S);
            // Its words don't bear the first sound out: whom they are for is asked.
            take(&mut call, 103 * S);
            assert_eq!(call.pauses_to_ask().len(), 1);
            call.heard(0.93, 104 * S, 0);
            assert_eq!(why(&mut call, 105 * S), name, "called again");
        } else {
            so_far(&mut call, "l-1", words, 102 * S);
            assert_eq!(call.so_far_to_ask().len(), 1);
            call.heard(0.93, 104 * S, 0);
            // The answer about the words before it is there first.
            call.answered_so_far("l-1", Some(false), 104 * S);
            assert_eq!(take(&mut call, 104 * S), [], "it is called still");
        }
        so_far(
            &mut call,
            "l-1",
            "Thailand, the left one, Ann. Island",
            105 * S,
        );
        assert!(call.so_far_to_ask().is_empty(), "the sound itself");
        so_far(
            &mut call,
            "l-1",
            "Thailand, the left one, Ann. Island, no, Bob",
            106 * S,
        );
        assert_eq!(call.so_far_to_ask().len(), 1);
        call.answered_so_far("l-1", Some(false), 107 * S);
        assert_eq!(said(&mut call, 107 * S), [("l-1".to_owned(), false, None)]);
    }
}

/// Words that came while the first ones were asked about are asked about too, though those were for the lamp. A pause with words overtakes all that
/// was asked of the ones before it: its answer is the newer (Rooms A on #13122, 29 Dec).
#[test]
fn the_newest_words_of_a_call_by_the_sound_alone_decide() {
    let called = || {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.97, 100 * S, 0);
        assert_eq!(why(&mut call, 101 * S), Some(CalledWhy::Name));
        so_far(&mut call, "l-1", "Thailand", 101 * S);
        so_far(&mut call, "l-1", "Thailand, the left one", 101 * S);
        assert_eq!(call.so_far_to_ask().len(), 1);
        call
    };
    let mut call = called();
    so_far(&mut call, "l-1", "Thailand, the left one, Ann,", 102 * S);
    call.answered_so_far("l-1", Some(true), 102 * S);
    assert_eq!(call.so_far_to_ask().len(), 1, "they came meanwhile");
    call.answered_so_far("l-1", Some(false), 103 * S);
    assert_eq!(said(&mut call, 103 * S), [("l-1".to_owned(), false, None)]);
    for late in [Some(true), Some(false)] {
        let mut call = called();
        so_far(&mut call, "l-1", "Thailand, the left one, Ann,", 102 * S);
        at_a_pause(
            &mut call,
            "l-1",
            "Thailand, the left one, Ann, please",
            103 * S,
        );
        assert!(!call.still_asks("l-1", Question::SoFar(call.so_far_number("l-1"))));
        assert_eq!(asked_at_pauses(&mut call, 103 * S), [(103 * S, true)]);
        call.answered_so_far("l-1", late, 103 * S);
        assert_eq!(take(&mut call, 103 * S), [], "{late:?} is of older words");
        assert!(call.so_far_to_ask().is_empty());
        assert!(call.answered_at_a_pause("l-1", 103 * S, Answer::NotForIt));
        assert_eq!(said(&mut call, 104 * S), [("l-1".to_owned(), false, None)]);
    }
}

/// A pause with words and the words behind it are read in one go, and the answer to the older question is there already: it is none to the next one
/// (Rooms A on #13122, 29 Dec).
#[test]
fn an_answer_is_to_its_own_question_about_the_words_so_far() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    so_far(&mut call, "l-1", "Can you", 101 * S);
    assert_eq!(call.so_far_to_ask().len(), 1);
    let older = Question::SoFar(call.so_far_number("l-1"));
    assert!(call.still_asks("l-1", older));
    call.answered_so_far("l-1", None, 101 * S);
    so_far(&mut call, "l-1", "Can you, Ann", 102 * S);
    assert_eq!(call.so_far_to_ask().len(), 1);
    assert!(!call.still_asks("l-1", older));
    assert!(call.still_asks("l-1", Question::SoFar(call.so_far_number("l-1"))));
}

/// A line that seemed for the lamp and turns to somebody else: as the judge knows that, at a pause or once the line is over,
/// its light goes, and nobody is asked by its first words any more. It comes back where the judge finds that it is the lamp's.
#[test]
fn a_line_that_only_seemed_for_the_lamp_loses_its_light_when_the_judge_knows() {
    let seemed = |call: &mut Call| {
        begun(call, "l-1", 100 * S);
        so_far(call, "l-1", "Can you", 101 * S);
        assert_eq!(call.so_far_to_ask().len(), 1);
        call.answered_so_far("l-1", Some(true), 101 * S);
        assert!(take(call, 101 * S)[0].seems_for_it);
    };
    let mut call = Call::new();
    seemed(&mut call);
    let turns = [
        (102 * S, "Can you, Ann,", Answer::NotForIt, false),
        (104 * S, "Can you, Ann, no, lamp,", Answer::ForTheLamp, true),
    ];
    for (at, words, answer, lit) in turns {
        at_a_pause(&mut call, "l-1", words, at);
        assert_eq!(asked_at_pauses(&mut call, at), [(at, true)]);
        assert!(call.answered_at_a_pause("l-1", at, answer));
        assert!(call.to_others("l-1", at, !lit, at + 1).is_some());
        let told = take(&mut call, at + 1);
        let seems = |one: &CallVerdict| one.seems_for_it && one.check().is_ok();
        assert_eq!(told.iter().map(seems).collect::<Vec<_>>(), [lit], "{words}");
        so_far(&mut call, "l-1", "Can you, Ann, no, lamp, make", at + S);
        assert!(call.so_far_to_ask().is_empty());
    }
    let mut call = Call::new();
    seemed(&mut call);
    words(&mut call, "l-1", "Can you help me, Ann?", 102 * S);
    take(&mut call, 102 * S);
    call.answered("l-1", Answer::NotForIt);
    // It is settled as soon as the judge says so, and its light goes with that.
    let told = settled_of(&mut call, 102 * S + MS);
    assert!(!told.seems_for_it && !told.called.open);
}

/// Told as a call by the name's sound, and at a pause its words haven't the name and the judge has them for somebody else: that is said there,
/// or the lamp would take itself for spoken to until the line is over, 5 and 11 seconds among people (Stage on #13080, 29 Dec). Before the judge
/// has said it nothing is taken back, and a line for the lamp is let go at no time. With its name in a later pause it is a call again.
#[test]
fn a_call_by_the_sound_alone_is_taken_back_as_soon_as_it_is_for_somebody_else() {
    for (answer, others) in [(Answer::NotForIt, true), (Answer::ForTheLamp, false)] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.97, 100 * S, 0);
        assert_eq!(why(&mut call, 101 * S), Some(CalledWhy::Name));
        at_a_pause(&mut call, "l-1", "The left one, Ann,", 102 * S);
        assert_eq!(asked_at_pauses(&mut call, 102 * S), [(102 * S, true)]);
        assert_eq!(
            take(&mut call, 102 * S + 1),
            [],
            "the judge hasn't said it yet"
        );
        assert!(call.answered_at_a_pause("l-1", 102 * S, answer));
        let told = Vec::from_iter(
            take(&mut call, 102 * S + 3)
                .iter()
                .map(|one| one.called.open),
        );
        assert_eq!(told, if others { vec![false] } else { vec![] });
        at_a_pause(&mut call, "l-1", "The left one, Ann, hey Lamp,", 104 * S);
        assert_eq!(why(&mut call, 104 * S), Some(CalledWhy::Name), "{answer:?}");
    }
}

/// Somebody has talked for a while to somebody else, as the judge has said, and then something sounds like the lamp's name: that call is taken
/// back as well, and once for each time it called (Quiet on #13080, 29 Dec). To nobody, or the lamp's own voice, is as much a no.
#[test]
fn a_call_in_the_middle_of_others_talk_is_taken_back_too() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    at_a_pause(&mut call, "l-1", "The left one,", 101 * S);
    assert_eq!(asked_at_pauses(&mut call, 101 * S), [(101 * S, true)]);
    assert!(call.answered_at_a_pause("l-1", 101 * S, Answer::NotForIt));
    assert!(call.to_others("l-1", 101 * S, true, 101 * S + 1).is_some());
    assert_eq!(take(&mut call, 101 * S + 2), [], "it had called nobody");
    let turns = [
        (103, 0.95, "The left one, no, the other,"),
        (106, 0.97, "The left one, no, the other, there,"),
    ];
    for (at, score, words) in turns {
        call.heard(score, at * S - 500 * MS, 0);
        assert_eq!(why(&mut call, at * S - 400 * MS), Some(CalledWhy::Name));
        at_a_pause(&mut call, "l-1", words, at * S);
        assert_eq!(asked_at_pauses(&mut call, at * S), [(at * S, true)]);
        assert!(call.answered_at_a_pause("l-1", at * S, Answer::NotForIt));
        let told = take(&mut call, at * S + 1);
        assert_eq!(told.len(), 1, "{words}");
        assert!(!told[0].called.open && told[0].kind.is_none());
        assert_eq!(take(&mut call, at * S + 2), [], "told once");
    }
}

/// Whether they have finished matters only of a line that may be for the lamp. One that is nobody's is held open by no
/// "no", whichever of the two answers comes first, and nobody is asked about it again.
#[test]
fn a_line_for_nobody_is_not_held_open() {
    let at = 102 * S;
    let paused = || {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        at_a_pause(&mut call, "l-1", "And then she told me", at);
        assert_eq!(asked_at_pauses(&mut call, at), [(at, true)]);
        call
    };
    let no = |call: &mut Call| {
        let said = call.finished("l-1", at, QUIET, Finished::No, at + 2);
        said.unwrap().finished
    };
    // Said to nobody first: nobody waits for the other answer, which would hold it for as long as the model takes.
    let mut call = paused();
    assert_eq!(call.being_asked(at + 1).len(), 1);
    call.taken("l-1", Question::Finished(at));
    assert!(call.answered_at_a_pause("l-1", at, Answer::NotForIt));
    let said = call.is_nobodys("l-1", at, at + 1).unwrap();
    assert_eq!(said.finished, Finished::NotKnown);
    assert!(call.being_asked(at + 9 * S).is_empty());
    assert_eq!(no(&mut call), Finished::NotKnown);
    assert!(call.pauses_to_ask().is_empty());
    // The other way round it is let go as that is known, also while it is being asked again.
    for asked_again in [false, true] {
        let mut call = paused();
        assert_eq!(no(&mut call), Finished::No);
        if asked_again {
            assert_eq!(call.pauses_to_ask().len(), 1);
        }
        assert!(call.answered_at_a_pause("l-1", at, Answer::NotForIt));
        let said = call.is_nobodys("l-1", at, at + 3).unwrap();
        assert_eq!((said.finished, said.check()), (Finished::NotKnown, Ok(())));
        assert!(call.pauses_to_ask().is_empty(), "nobody is asked again");
        assert_eq!(no(&mut call), Finished::NotKnown);
        assert!(call.pauses_to_ask().is_empty());
    }
    // One for the lamp waits for whoever thinks, and so does one of which nobody knows.
    for answer in [Answer::ForTheLamp, Answer::NobodyKnows] {
        let mut call = paused();
        call.answered_at_a_pause("l-1", at, answer);
        assert_eq!(no(&mut call), Finished::No);
        assert_eq!(call.is_nobodys("l-1", at, at + 3), None);
        assert_eq!(call.pauses_to_ask().len(), 1);
    }
}

/// That a line's words so far are said to others is told as it becomes known, once, and again when later words of the same
/// line are for the lamp. Of a sound nobody may have said it is never told, nor of a line that is over.
#[test]
fn that_the_words_so_far_are_for_others_is_told_while_they_are_still_being_said() {
    let (at, later) = (102 * S, 106 * S);
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    let paused = |call: &mut Call, until_us, answer, others| {
        at_a_pause(call, "l-1", &format!("And then, at {until_us},"), until_us);
        assert_eq!(asked_at_pauses(call, until_us), [(until_us, true)]);
        assert_eq!(call.to_others("l-1", until_us, others, until_us + 1), None);
        assert!(call.answered_at_a_pause("l-1", until_us, answer));
        let said = call.to_others("l-1", until_us, others, until_us + 1);
        assert!(said.as_ref().is_none_or(|said| said.check().is_ok()));
        said.map(|said| (said.finished, said.to_others))
    };
    assert_eq!(
        paused(&mut call, at, Answer::NotForIt, false),
        None,
        "a noise"
    );
    let others = Some((Finished::NotKnown, Some(true)));
    assert_eq!(paused(&mut call, at + S, Answer::NotForIt, true), others);
    assert_eq!(paused(&mut call, at + 2 * S, Answer::NotForIt, true), None);
    let lamp = paused(&mut call, later, Answer::ForTheLamp, false);
    assert_eq!(lamp, Some((Finished::Asked, Some(false))));
    // An answer about a pause they have gone on from says nothing any more.
    assert_eq!(call.to_others("l-1", at, true, later + 1), None);
    call.turn("l-1", TurnState::Ended, later + S);
    assert_eq!(call.to_others("l-1", later, true, later + S), None);
}

/// On the phone, they turn to the lamp in the middle of the line and call it: its words are for the lamp from then on, and
/// what the model says late of those before changes nothing (Rooms A on #12992, 26 Dec).
#[test]
fn words_for_others_are_the_lamps_once_it_is_called_among_them() {
    let (at, later) = (102 * S, 106 * S);
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    at_a_pause(&mut call, "l-1", "And then she told me", at);
    assert_eq!(asked_at_pauses(&mut call, at), [(at, true)]);
    call.answered_at_a_pause("l-1", at, Answer::NotForIt);
    let said = call.to_others("l-1", at, true, at + 1);
    assert_eq!(said.unwrap().to_others, Some(true));
    assert_eq!(call.called_after_all("l-1", at + 1), None);
    so_far(&mut call, "l-1", "Hey Lamp, what time is it?", later);
    let verdicts = take(&mut call, later);
    assert!(verdicts.iter().any(|verdict| verdict.called.open));
    let said = call.called_after_all("l-1", later).unwrap();
    assert_eq!((said.to_others, said.check()), (Some(false), Ok(())));
    assert_eq!(call.called_after_all("l-1", later), None);
    assert_eq!(call.to_others("l-1", at, true, later), None, "late");
}

/// More was said after the pause: the answer for its words is not the line's.
#[test]
fn a_line_with_more_words_than_at_its_pause_is_asked_about_anew() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    at_a_pause(&mut call, "l-1", "Could you pass me the", 102 * S);
    asked_at_pauses(&mut call, 102 * S);
    call.answered_at_a_pause("l-1", 102 * S, Answer::ForTheLamp);
    words(
        &mut call,
        "l-1",
        "Could you pass me the salt, Ben?",
        104 * S,
    );
    take(&mut call, 104 * S);
    answer(&mut call, "l-1", Answer::NotForIt);
    assert!(!settled_of(&mut call, 104 * S).called.open);
}

/// The line is over while its pause is still being asked about: it waits for that answer. When none
/// comes, it is asked about as any other.
#[test]
fn a_line_over_before_the_answer_comes_waits_for_it() {
    for said in [Answer::ForTheLamp, Answer::NobodyKnows] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        at_a_pause(&mut call, "l-1", "What time is it?", 102 * S);
        asked_at_pauses(&mut call, 102 * S);
        words(&mut call, "l-1", "What time is it?", 103 * S);
        take(&mut call, 103 * S);
        assert!(call.to_ask().is_empty());
        call.answered_at_a_pause("l-1", 102 * S, said);
        if said == Answer::NobodyKnows {
            take(&mut call, 103 * S);
            answer(&mut call, "l-1", Answer::ForTheLamp);
        }
        assert!(settled_of(&mut call, 104 * S).called.open, "{said:?}");
        assert!(call.to_ask().is_empty());
    }
}

/// Its name calls a line whoever it seems said to, so only whether they have finished is asked.
#[test]
fn a_line_with_the_name_is_asked_only_whether_it_is_finished() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.95, 100 * S, 0);
    take(&mut call, 101 * S);
    at_a_pause(&mut call, "l-1", "Hey Lamp, what's the", 102 * S);
    assert_eq!(asked_at_pauses(&mut call, 102 * S), [(102 * S, false)]);
}

/// What a stop word was is known when it is known, by no clock (contract 0.338): once its line's words
/// are in, or once `pai-hear` has decided that nobody spoke there.
#[test]
fn a_stop_word_is_known_by_its_lines_words_or_by_nobody_having_spoken() {
    // In a line already open, over the lamp's words.
    for (text, kind) in [
        ("Stop.", Some(CallKind::Stop)),
        ("Wait.", Some(CallKind::Pause)),
    ] {
        let mut call = over_its_words();
        assert_eq!(call.settled_us(), 0);
        stop_heard(&mut call, None, 100 * S + 300 * MS);
        // The ears are past it, and its line is still open, with no pause in it yet.
        call.listened(110 * S);
        assert_eq!(said(&mut call, 110 * S), []);
        assert_eq!(call.settled_us(), 100 * S + 300 * MS - 1);
        words(&mut call, "l-1", text, 111 * S);
        assert_eq!(said(&mut call, 111 * S), [("l-1".into(), false, kind)]);
        assert_eq!(call.settled_us(), 100 * S + 300 * MS, "{text}");
    }
    // Heard before its line had begun: the line that begins before the word has it.
    let mut call = Call::new();
    call.voice(Voice::Speaking, 90 * S);
    stop_heard(&mut call, None, 100 * S);
    call.listened(100 * S - 100 * MS);
    assert_eq!(call.settled_us(), 100 * S - 1);
    begun(&mut call, "l-1", 99 * S + 700 * MS);
    call.listened(100 * S + 100 * MS);
    said(&mut call, 100 * S + 400 * MS);
    assert_eq!(call.settled_us(), 100 * S - 1);
    words(&mut call, "l-1", "Stop.", 103 * S);
    let stop = Some(CallKind::Stop);
    assert_eq!(said(&mut call, 103 * S), [("l-1".into(), false, stop)]);
    assert_eq!(call.settled_us(), 100 * S);
    // Nobody spoke: known as soon as the ears are past it, and nothing is said of it.
    let mut call = Call::new();
    call.voice(Voice::Speaking, 90 * S);
    stop_heard(&mut call, None, 100 * S);
    call.listened(100 * S);
    assert_eq!(said(&mut call, 100 * S + 300 * MS), []);
    assert_eq!(call.settled_us(), 100 * S);
    // The line that begins after it is no part of it.
    begun(&mut call, "l-1", 100 * S + 100 * MS);
    words(&mut call, "l-1", "Top.", 102 * S);
    assert!(!call.sounds("l-1").stop);
}

/// What stands in the sound around the word heard at `word_us`.
fn around(word_us: u64, words: Option<&str>) -> HearingWord {
    HearingWord {
        word_us,
        from_us: word_us - 2 * S,
        until_us: word_us,
        words: words.map(str::to_owned),
        words_unknown: false,
        first: false,
    }
}

/// The better words of a called line come at its pause too (contract 0.361): the answer is begun on them, once, and nobody
/// is asked again whether they have finished. The same words again, and those of a pause that is over, begin nothing.
#[test]
fn better_words_at_a_pause_are_begun_on_once() {
    let better = |words: &str, voice: Option<u64>, until_us: u64| HearingLine {
        r#final: false,
        until_us: Some(until_us),
        person_sure: None,
        again: Some(ReadAgain::Better),
        sound: Some(HeardSound {
            for_ms: 1_000,
            over_room_db: None,
            heard_by: Some(HeardBy::Nova),
            early: false,
            voice,
            finished: None,
            named: false,
            sure: None,
        }),
        ..final_line("l-1", words, 100 * S)
    };
    let begun_on = |call: &mut Call| -> Vec<String> {
        let lines = call.read_better().into_iter();
        lines.filter_map(|line| line.words).collect()
    };
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.99, 100 * S, 1);
    take(&mut call, 100 * S);
    at_a_pause(&mut call, "l-1", "Hey Lamp, what is this", 101 * S);
    // Before anybody asked, it is asked with the better words.
    let first = better("Hey Lamp, what's this?", None, 101 * S);
    assert_eq!(first.check(), Ok(()));
    call.words(&first, 101 * S);
    let asked = call.pauses_to_ask();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].line.words, first.words);
    assert_eq!(begun_on(&mut call), [""; 0]);
    // After it, the answer is begun anew, on other words or with the voice known.
    call.words(&better("Hey Lamp, what's that?", None, 101 * S), 101 * S);
    assert_eq!(begun_on(&mut call), ["Hey Lamp, what's that?"]);
    call.words(&better("Hey Lamp, what's that?", Some(2), 101 * S), 101 * S);
    assert_eq!(begun_on(&mut call), ["Hey Lamp, what's that?"]);
    call.words(&better("Hey Lamp, what's that?", Some(2), 101 * S), 101 * S);
    assert_eq!(begun_on(&mut call), [""; 0]);
    assert!(call.pauses_to_ask().is_empty(), "nobody is asked again");
    // Most often they come once that is answered: they had finished, or not, and then it is asked again by the way.
    for (finished, heard) in [
        (Finished::Yes, "Hey Lamp, what's here?"),
        (Finished::No, "Hey Lamp, what's where?"),
    ] {
        call.finished("l-1", 101 * S, Duration::ZERO, finished, 101 * S);
        call.words(&better(heard, Some(2), 101 * S), 101 * S);
        assert_eq!(begun_on(&mut call), [heard], "{finished:?}");
    }
    // The line is over before they are looked at: its own words count.
    call.words(
        &better("Hey Lamp, what's there?", Some(2), 101 * S),
        101 * S,
    );
    words(&mut call, "l-1", "Hey Lamp, what's there?", 103 * S);
    assert_eq!(begun_on(&mut call), [""; 0]);
}

/// Its story, and a stop word heard over it at `heard_us`; with `line`, in one that is open, as a radio's is.
fn over_a_story(line: bool, heard_us: u64) -> Call {
    let mut call = Call::new();
    call.voice(Voice::Speaking, 90 * S);
    if line {
        begun(&mut call, "l-1", 95 * S);
    }
    assert!(stop_heard(&mut call, None, heard_us));
    call
}

/// "Hey Lamp" beside a lamp that moves: the stop model hears one in "Hey", and the quicker reader's words are taken for a "wait".
/// It was the name, so that says nothing: the call stands, and the better reading decides. A stop word after the name is one.
#[test]
fn a_first_reading_of_the_name_is_no_stop() {
    let (heard_us, name_us) = (100 * S + 250 * MS, 100 * S + 450 * MS);
    for (word_us, counts) in [(heard_us, false), (name_us + 40 * MS, true)] {
        for kind in [CallKind::Stop, CallKind::Pause] {
            let mut call = over_a_move();
            stop_heard(&mut call, None, word_us);
            call.heard(0.97, name_us, 0);
            take(&mut call, name_us + 100 * MS);
            let first = HearingWord {
                first: true,
                ..around(word_us, Some("Hey"))
            };
            assert!(call.first_read(&first));
            call.first_judged(word_us, Answer::Asks(kind), word_us + 700 * MS);
            let told = take(&mut call, word_us + 700 * MS);
            let told = told.iter().any(|verdict| verdict.kind == Some(kind));
            assert_eq!(told, counts, "{kind:?} at {word_us}");
            // The better one is asked about as ever, where nothing is known yet.
            let better = around(word_us, Some("Hey Lamp"));
            assert_eq!(call.word_read(&better, word_us + 2 * S), !counts);
        }
    }
}

/// "Hey Lamp" beside a lamp that moves, and what the sound of "Hey" was is still asked as the line is settled: nothing is held for
/// it any more. Where the sound wasn't the name, the answer is waited for. A stop by that answer counts in both.
#[test]
fn a_name_in_a_settled_line_is_waited_for_no_more() {
    let (heard_us, name_us) = (100 * S + 250 * MS, 100 * S + 450 * MS);
    for (word_us, known) in [(heard_us, true), (name_us + 40 * MS, false)] {
        for late in [Answer::NobodyKnows, Answer::Asks(CallKind::Stop)] {
            let mut call = over_a_move();
            stop_heard(&mut call, None, word_us);
            call.heard(0.97, name_us, 0);
            take(&mut call, name_us + 100 * MS);
            assert!(call.word_read(&around(word_us, Some("Hey Lamp")), 102 * S));
            call.listened(103 * S);
            assert_eq!(call.settled_us(), word_us - 1, "its line is still open");
            words(&mut call, "l-1", "Hey Lamp, what time is it?", 104 * S);
            let settled = call.take(104 * S).iter().any(|verdict| verdict.settled);
            assert!(settled);
            let up_to_us = if known { word_us } else { word_us - 1 };
            assert_eq!(call.settled_us(), up_to_us, "{late:?}");
            // The answer that comes late, or never.
            call.word_judged(word_us, late, 108 * S);
            let stops =
                (take(&mut call, 108 * S).iter()).any(|one| one.kind == Some(CallKind::Stop));
            assert_eq!(stops, late != Answer::NobodyKnows);
            assert_eq!(call.settled_us(), word_us);
        }
    }
}

/// The quicker reader has it seconds before the better one. A stop or a "wait" by its words counts at once, and what the better one
/// makes of it says nothing more. Anything else by its words says nothing, and the better one decides as ever. Judged by that
/// already, a first reading that is answered late begins nothing.
#[test]
fn a_stop_by_the_first_reading_counts_at_once_and_nothing_else_by_it_does() {
    let heard_us = 100 * S + 300 * MS;
    let (first_us, better_us) = (heard_us + 600 * MS, heard_us + 2 * S);
    let kinds = |call: &mut Call, now_us: u64| -> Vec<_> {
        take(call, now_us).iter().map(|one| one.kind).collect()
    };
    let first = HearingWord {
        first: true,
        ..around(heard_us, Some("the fox stop"))
    };
    let better = around(heard_us, Some("the fox's top"));
    for line in [true, false] {
        for kind in [CallKind::Stop, CallKind::Pause] {
            let mut call = over_a_story(line, heard_us);
            assert!(call.first_read(&first));
            assert_eq!(call.settled_us(), heard_us - 1, "not known yet");
            call.first_judged(heard_us, Answer::Asks(kind), first_us);
            assert_eq!(kinds(&mut call, first_us), [Some(kind)]);
            assert_eq!(call.settled_us(), heard_us);
            assert!(!call.word_read(&better, better_us), "nobody is asked again");
            assert_eq!(kinds(&mut call, better_us), []);
        }
        for by_first in [Answer::NotForIt, Answer::ForTheLamp, Answer::NobodyKnows] {
            let mut call = over_a_story(line, heard_us);
            assert!(call.first_read(&first));
            call.first_judged(heard_us, by_first, first_us);
            assert_eq!(kinds(&mut call, first_us), []);
            assert_eq!(call.settled_us(), heard_us - 1, "the better one follows");
            assert!(call.word_read(&better, better_us));
            call.word_judged(heard_us, Answer::Asks(CallKind::Stop), better_us);
            assert_eq!(kinds(&mut call, better_us), [Some(CallKind::Stop)]);
        }
        let mut call = over_a_story(line, heard_us);
        assert!(call.first_read(&first) && call.word_read(&better, better_us));
        call.word_judged(heard_us, Answer::NotForIt, better_us);
        call.first_judged(heard_us, Answer::Asks(CallKind::Stop), better_us + 1);
        assert_eq!(kinds(&mut call, better_us + 1), []);
    }
}

/// "Stop. Stop!": both are known by their first readings before the better one of either is there. Each is said once, and nobody is asked
/// about them again.
#[test]
fn two_stops_known_by_their_first_readings_are_each_said_once() {
    let (one, two) = (100 * S, 100 * S + 700 * MS);
    let mut call = over_a_story(false, one);
    let first = |word_us: u64| HearingWord {
        first: true,
        ..around(word_us, Some("stop"))
    };
    let mut said = 0;
    for word_us in [one, two] {
        if word_us == two {
            stop_heard(&mut call, None, two);
        }
        assert!(call.first_read(&first(word_us)));
        call.first_judged(word_us, Answer::Asks(CallKind::Stop), word_us + 600 * MS);
        said += take(&mut call, word_us + 600 * MS).len();
    }
    for word_us in [one, two] {
        assert!(!call.word_read(&around(word_us, Some("stop")), word_us + 2 * S));
    }
    said += take(&mut call, 103 * S).len();
    assert_eq!((said, call.settled_us()), (2, two));
    assert!(call.known_first_us.is_empty(), "nothing is kept");
}

/// A word is settled by what stands in its own sound: a stop, a "wait" or neither, also while a radio's line goes on for
/// however long, and when it was let go already. Said in no line, it names none.
#[test]
fn a_stop_word_is_judged_by_the_sound_it_was_heard_in_and_waits_for_no_line() {
    let heard_us = 100 * S + 300 * MS;
    for (answer, kind) in [
        (Answer::Asks(CallKind::Stop), Some(CallKind::Stop)),
        (Answer::Asks(CallKind::Pause), Some(CallKind::Pause)),
        (Answer::NotForIt, None),
        (Answer::ForTheLamp, None),
    ] {
        for (line, let_go) in [("l-1", false), ("", false), ("", true)] {
            let mut call = over_a_story(!line.is_empty(), heard_us);
            if let_go {
                call.listened(heard_us);
                assert_eq!(call.settled_us(), heard_us);
            }
            assert!(call.word_read(&around(heard_us, Some("the fox Stop")), heard_us + 500 * MS));
            // The ears go on, and even begin again: it is asked about.
            call.listened(heard_us + S);
            call.nobody_listens(None, heard_us + S);
            assert_eq!(said(&mut call, heard_us + S), []);
            assert_eq!(call.settled_us(), heard_us - 1, "{answer:?}");
            call.word_judged(heard_us, answer, heard_us + S);
            let told = take(&mut call, heard_us + S);
            let of = |one: &CallVerdict| (one.line.clone(), one.kind, one.called.open);
            let is = kind.map(|kind| (line.to_owned(), Some(kind), false));
            let is: Vec<_> = is.into_iter().collect();
            assert_eq!(
                told.iter().map(of).collect::<Vec<_>>(),
                is,
                "{answer:?} {line:?}"
            );
            if line.is_empty() && kind.is_some() {
                assert_eq!(
                    told[0].ended_us,
                    Some(heard_us),
                    "nothing asked since is ended"
                );
            }
            assert_eq!(call.settled_us(), heard_us, "{answer:?} {line:?}");
            // Told once: its line's next pause asks nothing of that sound.
            if !line.is_empty() {
                assert!(!call.sounds("l-1").stop);
            }
        }
    }
}

/// In no line it stops nothing: with no words in its sound nobody spoke, and where it couldn't be read with nobody heard speaking in it, or the model gave no
/// answer, nobody is known to have (contract 0.403: its own answer was cut off so, with nobody speaking). In a line, that
/// line's own words tell then. Over a move, while the lamp says nothing, it is a stop all the same ([`what_nobody_can_judge_over_a_move_is_a_stop`]).
#[test]
fn a_stop_words_sound_that_tells_nothing_is_no_stop_or_its_lines_to_tell() {
    let heard_us = 100 * S + 300 * MS;
    let stop = Some(CallKind::Stop);
    let nothing = around(heard_us, None);
    let unknown = HearingWord {
        words_unknown: true,
        ..nothing.clone()
    };
    for read in [&nothing, &unknown] {
        let mut call = over_a_story(false, heard_us);
        assert!(!call.word_read(read, heard_us + S));
        assert_eq!(said(&mut call, heard_us + S), []);
        assert_eq!(call.settled_us(), heard_us);

        let mut call = over_a_story(true, heard_us);
        assert!(!call.word_read(read, heard_us + S));
        assert_eq!(said(&mut call, heard_us + S), []);
        assert_eq!(call.settled_us(), heard_us - 1);
        words(&mut call, "l-1", "Stop.", 103 * S);
        assert_eq!(said(&mut call, 103 * S), [("l-1".into(), false, stop)]);
        assert_eq!(call.settled_us(), heard_us);
    }
    for line in [false, true] {
        let mut call = over_a_story(line, heard_us);
        assert!(call.word_read(&around(heard_us, Some("the fox")), heard_us + S));
        call.word_judged(heard_us, Answer::NobodyKnows, heard_us + 2 * S);
        assert_eq!(said(&mut call, heard_us + 2 * S), []);
        assert_eq!(
            call.settled_us(),
            if line { heard_us - 1 } else { heard_us }
        );
    }
}

/// Offline, a person says "stop" over the lamp's trouble line: their line ends unread before the stop word is heard, and the
/// word's own sound can't be read either (Kai, E25 night, 29 Dec: score 0.786, the answer played to its end). Somebody was heard
/// speaking in that sound, and the lamp's own voice opens hardly any line: it was a stop. With no line in its sound it is none.
#[test]
fn an_unread_stop_word_where_somebody_was_heard_speaking_is_a_stop() {
    let heard_us = 100 * S;
    let unknown = HearingWord {
        words_unknown: true,
        ..around(heard_us, None)
    };
    for (spoke, is) in [
        (true, vec![(String::new(), false, Some(CallKind::Stop))]),
        (false, vec![]),
    ] {
        let mut call = Call::new();
        call.voice(Voice::Speaking, 90 * S);
        if spoke {
            begun(&mut call, "l-1", heard_us - 1500 * MS);
            call.turn("l-1", TurnState::Ended, heard_us - 500 * MS);
            take(&mut call, heard_us - 400 * MS);
        }
        assert!(stop_heard(&mut call, None, heard_us));
        assert!(!call.word_read(&unknown, heard_us + S));
        assert_eq!(said(&mut call, heard_us + S), is, "spoke {spoke}");
    }
}

/// A word over a move while the lamp says nothing, in no line: where its sound can't be read, or the model gives no answer, the arm stops and stays
/// (the PM, 26 Dec), also when the word was let go before its sound was read. With no words in the sound nobody spoke.
/// Over its words it is none, also with a gesture under them, as most of its sentences have one.
#[test]
fn what_nobody_can_judge_over_a_move_is_a_stop() {
    let heard_us = 100 * S;
    let stop = (String::new(), false, Some(CallKind::Stop));
    let unknown = HearingWord {
        words_unknown: true,
        ..around(heard_us, None)
    };
    for (words, moves) in [(false, true), (true, true), (true, false)] {
        for let_go in [false, true] {
            for (read, asks) in [
                (unknown.clone(), false),
                (around(heard_us, Some("the fox")), true),
                (around(heard_us, None), false),
            ] {
                let mut call = Call::new();
                let over = StopOver {
                    words,
                    r#move: moves,
                };
                assert!(call.stop_heard(None, over, heard_us, heard_us));
                if let_go {
                    call.listened(heard_us);
                }
                assert_eq!(call.word_read(&read, heard_us + S), asks);
                if asks {
                    call.word_judged(heard_us, Answer::NobodyKnows, heard_us + S);
                }
                let spoken = asks || read.words_unknown;
                let is: Vec<_> = (moves && !words && spoken)
                    .then(|| stop.clone())
                    .into_iter()
                    .collect();
                assert_eq!(
                    said(&mut call, heard_us + S),
                    is,
                    "{words} {moves} {let_go} {read:?}"
                );
                assert_eq!(call.settled_us(), heard_us);
            }
        }
    }
}

/// Beside a radio (Reviewer 1, 26 Dec): "Stop" over the story, the radio pauses just after it, and its words are not for the
/// lamp. Whoever spoke over the lamp isn't in that line, so the word waits for the sound that has it, and that is a stop,
/// though the line is known or even over by then. With no word from that sound the line's own stands.
#[test]
fn a_radios_line_says_nothing_of_a_word_whose_own_sound_is_still_read() {
    let heard_us = 100 * S + 300 * MS;
    let stop = Some(CallKind::Stop);
    for (over, line) in [(false, "l-1"), (true, "")] {
        for asked_first in [true, false] {
            for own in [
                Answer::Asks(CallKind::Stop),
                Answer::NotForIt,
                Answer::NobodyKnows,
            ] {
                let mut call = over_a_story(true, heard_us);
                call.listened(heard_us - 1);
                let read = around(heard_us, Some("the fox Stop"));
                if asked_first {
                    assert!(call.word_read(&read, heard_us + S));
                }
                at_a_pause(&mut call, "l-1", "And now the weather", heard_us + S);
                asked_at_pauses(&mut call, heard_us + S);
                call.answered_at_a_pause("l-1", heard_us + S, Answer::NotForIt);
                if over {
                    words(
                        &mut call,
                        "l-1",
                        "And now the weather for noon.",
                        heard_us + 2 * S,
                    );
                    said(&mut call, heard_us + 2 * S);
                    answer(&mut call, "l-1", Answer::NotForIt);
                }
                let kinds = |call: &mut Call| -> Vec<_> {
                    let told = said(call, heard_us + 2 * S).into_iter();
                    told.filter(|(_, _, kind)| kind.is_some()).collect()
                };
                assert_eq!(kinds(&mut call), []);
                assert_eq!(
                    call.settled_us(),
                    heard_us - 1,
                    "its own sound isn't told yet"
                );
                if !asked_first {
                    assert!(call.word_read(&read, heard_us + 2 * S));
                }
                call.listened(heard_us + 2 * S);
                assert_eq!(call.settled_us(), heard_us - 1, "the model is asked");
                call.word_judged(heard_us, own, heard_us + 2 * S);
                let is =
                    (own == Answer::Asks(CallKind::Stop)).then(|| (line.to_owned(), false, stop));
                assert_eq!(
                    kinds(&mut call),
                    is.into_iter().collect::<Vec<_>>(),
                    "{own:?} {over}"
                );
                assert_eq!(call.settled_us(), heard_us, "{own:?} {over}");
            }
        }
    }
}

/// Its line told first what it was, at its end: nobody is asked, and an answer that comes after says nothing. Of two words in
/// a line, a "neither" for the first leaves the second open, and a stop is a stop whatever the second was.
#[test]
fn a_stop_word_is_told_once_by_its_line_or_by_its_own_sound() {
    let heard_us = 100 * S + 300 * MS;
    let read = around(heard_us, Some("Wait"));
    for asked in [false, true] {
        let mut call = over_a_story(true, heard_us);
        if asked {
            assert!(call.word_read(&read, 101 * S));
        }
        words(&mut call, "l-1", "Wait.", 102 * S);
        let pause = Some(CallKind::Pause);
        assert_eq!(said(&mut call, 102 * S), [("l-1".into(), false, pause)]);
        assert_eq!(call.settled_us(), heard_us);
        if asked {
            call.word_judged(heard_us, Answer::Asks(CallKind::Stop), 102 * S);
        } else {
            assert!(!call.word_read(&read, 102 * S));
        }
        assert_eq!(said(&mut call, 103 * S), []);
    }
    let second_us = heard_us + S;
    for (answer, known_us) in [
        (Answer::NotForIt, second_us - 1),
        (Answer::Asks(CallKind::Stop), second_us),
    ] {
        let mut call = over_a_story(true, heard_us);
        stop_heard(&mut call, None, second_us);
        assert!(call.word_read(&read, second_us));
        call.word_judged(heard_us, answer, second_us + S);
        assert_eq!(
            said(&mut call, second_us + S).len(),
            usize::from(known_us == second_us)
        );
        assert_eq!(call.settled_us(), known_us, "{answer:?}");
    }
    // A radio talks on in that line, the lamp has begun something else, and they say it again: told again.
    for kind in [CallKind::Stop, CallKind::Pause] {
        let mut call = over_a_story(true, heard_us);
        for at_us in [heard_us, heard_us + 20 * S] {
            if at_us != heard_us {
                stop_heard(&mut call, None, at_us);
            }
            assert!(call.word_read(&around(at_us, Some("Stop")), at_us + S));
            assert_eq!(said(&mut call, at_us + S), []);
            assert_eq!(call.settled_us(), at_us - 1);
            call.word_judged(at_us, Answer::Asks(kind), at_us + S);
            let told = said(&mut call, at_us + S);
            assert_eq!(told, [("l-1".into(), false, Some(kind))], "at {at_us}");
            assert_eq!(call.settled_us(), at_us);
        }
    }
}

/// A radio talks beside a story, so a line stays open for minutes (Reviewer 1, 26 Dec). What a stop word in
/// it was is known at its next pause, by what the model says of the words so far: neither, or a stop or a
/// "wait", which counts there and then.
#[test]
fn a_stop_word_in_a_line_that_goes_on_is_known_at_its_next_pause() {
    let kinds = |call: &mut Call, now_us: u64| -> Vec<CallKind> {
        (take(call, now_us).iter())
            .filter_map(|verdict| verdict.kind)
            .collect()
    };
    let (stop, pause) = (CallKind::Stop, CallKind::Pause);
    for (said_of_it, now) in [
        (Answer::NotForIt, vec![]),
        (Answer::ForTheLamp, vec![]),
        (Answer::Asks(stop), vec![stop]),
        (Answer::Asks(pause), vec![pause]),
    ] {
        let mut call = over_its_words();
        at_a_pause(&mut call, "l-1", "And now the weather.", 101 * S);
        assert_eq!(asked_at_pauses(&mut call, 101 * S), [(101 * S, true)]);
        call.answered_at_a_pause("l-1", 101 * S, Answer::NotForIt);
        stop_heard(&mut call, None, 102 * S);
        assert_eq!(kinds(&mut call, 102 * S), []);
        assert_eq!(call.settled_us(), 102 * S - 1);
        let words = "And now the weather. Showers will stop by noon";
        call.listened(104 * S);
        at_a_pause(&mut call, "l-1", words, 104 * S);
        assert_eq!(asked_at_pauses(&mut call, 104 * S), [(104 * S, true)]);
        assert!(call.sounds("l-1").stop, "the model is told of the sound");
        assert_eq!(call.settled_us(), 102 * S - 1, "the model is asked");
        assert!(call.answered_at_a_pause("l-1", 104 * S, said_of_it));
        assert_eq!(kinds(&mut call, 105 * S), now, "{said_of_it:?}");
        assert_eq!(call.settled_us(), 102 * S, "{said_of_it:?}");
        assert_eq!(kinds(&mut call, 160 * S), [], "once");
        // A second one, a minute on in the same line, is known on its own.
        stop_heard(&mut call, None, 160 * S);
        assert_eq!(call.settled_us(), 160 * S - 1);
        call.listened(161 * S);
        at_a_pause(&mut call, "l-1", words, 161 * S);
        assert_eq!(asked_at_pauses(&mut call, 161 * S), [(161 * S, true)]);
        call.answered_at_a_pause("l-1", 161 * S, Answer::NotForIt);
        assert_eq!(kinds(&mut call, 162 * S), []);
        assert_eq!(call.settled_us(), 160 * S);
    }
}

/// What a pause told is told once. As the line ends, much later, the model isn't asked again what the sound
/// was, so it stops nothing that the lamp has begun since; over with the same words, its answer stands.
#[test]
fn a_stop_told_at_a_pause_is_not_told_again_at_the_lines_end() {
    let stop = Some(CallKind::Stop);
    let (none, once_more) = (Answer::NotForIt, Answer::Asks(CallKind::Stop));
    for (at_the_pause, at_the_end, stands, again) in [
        ("Hey so", "Hey so.", true, none),
        (
            "Hey so",
            "Hey so. And now the weather for the week.",
            false,
            none,
        ),
        (
            "Stop.",
            "Stop. And now the weather for the week.",
            false,
            none,
        ),
        // The whole line still begins with "Stop.", and the model says so once more (Reviewer 1).
        (
            "Stop.",
            "Stop. And now the weather for the week.",
            false,
            once_more,
        ),
    ] {
        let mut call = over_its_words();
        stop_heard(&mut call, None, 101 * S);
        call.listened(102 * S);
        at_a_pause(&mut call, "l-1", at_the_pause, 102 * S);
        // "Stop." is told by its words alone, and nobody is asked for whom it was.
        let by_words = at_the_pause == "Stop.";
        if !by_words {
            assert_eq!(asked_at_pauses(&mut call, 102 * S), [(102 * S, true)]);
            call.answered_at_a_pause("l-1", 102 * S, Answer::Asks(CallKind::Stop));
        }
        assert_eq!(said(&mut call, 103 * S), [("l-1".into(), false, stop)]);
        if by_words {
            assert_eq!(asked_at_pauses(&mut call, 103 * S), [(102 * S, false)]);
        }
        assert!(!call.sounds("l-1").stop, "what it was is known");
        words(&mut call, "l-1", at_the_end, 140 * S);
        let mut verdicts = call.take(140 * S);
        assert!(
            verdicts
                .iter()
                .all(|verdict| verdict.kind.is_none() || verdict.settled)
        );
        assert_eq!(call.to_ask.is_empty(), stands, "{at_the_end}");
        if !stands {
            answer(&mut call, "l-1", again);
            verdicts = call.take(141 * S);
        }
        let last = verdicts.last().unwrap();
        assert!(last.settled && last.stop_sound && !last.called.open);
        assert_eq!(last.kind, if stands { stop } else { None }, "{at_the_end}");
        assert!(
            verdicts
                .iter()
                .all(|verdict| verdict.settled || verdict.kind.is_none())
        );
        assert_eq!(call.settled_us(), 101 * S);
    }
}

/// Said over what the lamp says or does, a line that is a stop or a "wait" and nothing else is told as one at its pause, as at
/// its end, and never as words for others, on which the voice would speak on (Reviewer 1 on #13080, 29 Dec).
#[test]
fn a_stop_is_told_at_its_pause_and_never_as_said_to_others() {
    let (at, others) = (102 * S, Some(Some(true)));
    let told_others = |call: &mut Call| {
        assert!(call.answered_at_a_pause("l-1", at, Answer::NotForIt));
        let said = call.to_others("l-1", at, true, at + S);
        said.map(|said| said.to_others)
    };
    for over in [over_its_words as fn() -> Call, over_a_move] {
        for (text, kind) in [
            ("Stop it.", CallKind::Stop),
            ("Okay. Stop.", CallKind::Stop),
            ("Wait.", CallKind::Pause),
        ] {
            let mut call = over();
            at_a_pause(&mut call, "l-1", text, at);
            let stop = [("l-1".into(), false, Some(kind))];
            assert_eq!(said(&mut call, at), stop, "{text}");
            assert_eq!(asked_at_pauses(&mut call, at), [(at, false)], "{text}");
            assert_eq!(
                told_others(&mut call),
                None,
                "{text}: an answer from before"
            );
            // Once: not at a pause with the same words, nor at the end.
            at_a_pause(&mut call, "l-1", text, at + 2 * S);
            assert_eq!(said(&mut call, at + 2 * S), [], "{text}");
            words(&mut call, "l-1", text, at + 4 * S);
            assert_eq!(settled_of(&mut call, at + 4 * S).kind, Some(kind), "{text}");
        }
        // Whom these are for is asked, and they may be for others.
        for text in [
            "Don't stop.",
            "Bus stop.",
            "Stop it, Tom.",
            "Stop the timer.",
            "Stop?",
        ] {
            let mut call = over();
            at_a_pause(&mut call, "l-1", text, at);
            assert_eq!(said(&mut call, at), [], "{text}");
            assert_eq!(asked_at_pauses(&mut call, at), [(at, true)], "{text}");
            assert_eq!(told_others(&mut call), others, "{text}");
        }
    }
    // Nor is there anything to stop where the lamp is still, or began to say something else since.
    let mut still = Call::new();
    begun(&mut still, "l-1", 100 * S);
    let mut anew = over_its_words();
    anew.voice(Voice::Listening, 100 * S + 400 * MS);
    anew.voice(Voice::Speaking, 101 * S);
    for mut call in [still, anew] {
        at_a_pause(&mut call, "l-1", "Stop.", at);
        assert_eq!(asked_at_pauses(&mut call, at), [(at, true)]);
        assert_eq!(told_others(&mut call), others);
    }
    // Read better at that very pause, it is a stop then, and the answer about the first words says nothing any more.
    let mut call = over_its_words();
    at_a_pause(&mut call, "l-1", "Stop bit.", at);
    assert_eq!(asked_at_pauses(&mut call, at), [(at, true)]);
    let better = HearingLine {
        r#final: false,
        until_us: Some(at),
        again: Some(ReadAgain::Better),
        ..final_line("l-1", "Stop it.", 100 * S)
    };
    call.words(&better, at + 500 * MS);
    let stop = [("l-1".into(), false, Some(CallKind::Stop))];
    assert_eq!(said(&mut call, at + 500 * MS), stop);
    assert_eq!(told_others(&mut call), None);
}

/// The stop has already been acted on. That does not settle whose line it was.
/// Even a one-word misreading must go back to the judge with the new evidence.
#[test]
fn a_stop_at_a_pause_cannot_answer_for_another_speaker() {
    use crate::for_me::Heard;
    let world = serde_json::from_value(serde_json::json!({
        "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
        "talking_to": "unknown", "voices_recent": 0, "conversation_open": false,
        "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
        "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1, "people": [],
    }))
    .unwrap();
    let room = |line: &HearingLine, sounds, saying| {
        let mut heard = Heard::of(line, 103 * S, &world).unwrap();
        heard.sounds = sounds;
        heard.saying = saying;
        heard.room(&world)
    };
    for (kind, words) in [(CallKind::Stop, "So."), (CallKind::Pause, "How long?")] {
        for change in [
            "same", "speech", "voice", "noise", "both", "saying", "missing", "person", "failed",
            "split",
        ] {
            let mut call = over_its_words();
            stop_heard(&mut call, None, 101 * S);
            call.listened(102 * S);
            at_a_pause(&mut call, "l-1", words, 102 * S);
            assert_eq!(asked_at_pauses(&mut call, 102 * S), [(102 * S, true)]);
            let mut end = final_line("l-1", words, 100 * S);
            if change == "split" {
                // The first report still includes somebody else's sound.
                call.heard(0.59, 101 * S + 500 * MS, 0);
                assert_eq!(call.sounds("l-1").name, Some((1500, 0.59)));
            }
            let then = room(&end, call.sounds("l-1"), None);
            call.lines[0].pause.as_mut().unwrap().room = Some(then);
            call.answered_at_a_pause("l-1", 102 * S, Answer::Asks(kind));
            assert_eq!(
                said(&mut call, 103 * S),
                [("l-1".into(), false, Some(kind))]
            );
            if matches!(change, "voice" | "both" | "person") {
                end.sound = Some(HeardSound {
                    for_ms: 900,
                    over_room_db: None,
                    heard_by: None,
                    early: false,
                    voice: Some(61),
                    finished: None,
                    named: false,
                    sure: None,
                });
            }
            if matches!(change, "noise" | "both" | "failed") {
                end.person_sure = Some(5);
            } else if change == "speech" {
                end.person_sure = Some(100);
            }
            if change == "split" {
                end.sound = serde_json::from_value(serde_json::json!({"for_ms": 1_200})).unwrap();
            }
            let saying = (change == "saying").then(|| "Once upon a time".to_owned());
            call.words_in(&end, 104 * S, |sounds| {
                if change == "split" {
                    assert!(sounds.name.is_none());
                }
                (change != "missing").then(|| room(&end, sounds, saying))
            });
            if matches!(change, "same" | "speech") {
                assert_eq!(settled_of(&mut call, 104 * S).kind, Some(kind));
                assert!(call.to_ask().is_empty());
                continue;
            }
            let pending = call.take(104 * S);
            assert!(pending.iter().all(|v| v.kind.is_none() && !v.settled));
            let sounds = call.sounds("l-1");
            assert!(sounds.stop);
            let mut heard = Heard::of(&end, 104 * S, &world).unwrap();
            heard.sounds = sounds;
            assert!(crate::for_me::told(&heard).contains("you went still"));
            let again = match change {
                "voice" => Answer::ForTheLamp,
                "person" => Answer::NotForIt,
                "missing" | "failed" => Answer::NobodyKnows,
                _ => Answer::Asks(kind),
            };
            answer(&mut call, "l-1", again);
            let verdicts = call.take(105 * S);
            assert!(verdicts.iter().all(|v| v.kind.is_none() || v.settled));
            let last = verdicts.last().unwrap();
            assert!(last.settled && last.stop_sound && last.check().is_ok());
            assert_eq!(last.called.open, again == Answer::ForTheLamp);
            let stands = !matches!(change, "voice" | "person");
            assert_eq!(last.kind, stands.then_some(kind));
            assert!(call.take(106 * S).is_empty());
        }
    }
}

/// Which words a pause can tell of: those heard before it was told, also one whose score came a moment after
/// the last sound, and also where the line has paused again before the model answered. One heard since, or
/// one the model wasn't told of, waits for the next.
#[test]
fn a_pause_tells_of_the_stop_words_before_it_alone() {
    let not_for_it = |call: &mut Call, until_us: u64| {
        call.answered_at_a_pause("l-1", until_us, Answer::NotForIt);
        take(call, until_us + S);
        call.settled_us()
    };
    // The score came 0.3 s after the last sound, and the ears had listened further.
    let mut call = over_its_words();
    stop_heard(&mut call, None, 104 * S + 300 * MS);
    call.listened(104 * S + 500 * MS);
    at_a_pause(&mut call, "l-1", "by noon", 104 * S);
    assert_eq!(asked_at_pauses(&mut call, 105 * S), [(104 * S, true)]);
    assert_eq!(not_for_it(&mut call, 104 * S), 104 * S + 300 * MS);
    // It paused again before the answer came.
    let mut call = over_its_words();
    stop_heard(&mut call, None, 102 * S);
    call.listened(103 * S);
    at_a_pause(&mut call, "l-1", "by noon", 103 * S);
    assert_eq!(asked_at_pauses(&mut call, 103 * S), [(103 * S, true)]);
    at_a_pause(&mut call, "l-1", "by noon, and then", 104 * S);
    assert_eq!(not_for_it(&mut call, 103 * S), 102 * S);
    // A word heard since that pause.
    let mut call = over_its_words();
    stop_heard(&mut call, None, 102 * S);
    at_a_pause(&mut call, "l-1", "by noon", 103 * S);
    asked_at_pauses(&mut call, 103 * S);
    stop_heard(&mut call, None, 104 * S);
    assert!(not_for_it(&mut call, 103 * S) < 104 * S);
    call.listened(105 * S);
    at_a_pause(&mut call, "l-1", "by noon, and then", 105 * S);
    assert_eq!(asked_at_pauses(&mut call, 105 * S), [(105 * S, true)]);
    assert_eq!(not_for_it(&mut call, 105 * S), 104 * S);
    // The model was asked before the word was read, and gave no answer at the pause after it.
    let mut call = over_its_words();
    at_a_pause(&mut call, "l-1", "by noon", 103 * S);
    asked_at_pauses(&mut call, 103 * S);
    stop_heard(&mut call, None, 102 * S + 900 * MS);
    let open = 102 * S + 900 * MS - 1;
    assert_eq!(not_for_it(&mut call, 103 * S), open);
    at_a_pause(&mut call, "l-1", "by noon, and then", 105 * S);
    assert_eq!(asked_at_pauses(&mut call, 105 * S), [(105 * S, true)]);
    call.answered_at_a_pause("l-1", 105 * S, Answer::NobodyKnows);
    take(&mut call, 106 * S);
    assert_eq!(call.settled_us(), open);
}

/// Two words in a row: the first is known, the second not yet.
#[test]
fn a_second_stop_word_is_known_on_its_own() {
    let mut call = over_its_words();
    stop_heard(&mut call, None, 100 * S + 300 * MS);
    words(&mut call, "l-1", "Wait.", 102 * S);
    said(&mut call, 102 * S);
    call.voice(Voice::Speaking, 102 * S);
    begun(&mut call, "l-2", 103 * S);
    stop_heard(&mut call, None, 103 * S + 200 * MS);
    said(&mut call, 103 * S + 200 * MS);
    assert_eq!(call.settled_us(), 103 * S + 200 * MS - 1);
    words(&mut call, "l-2", "Stop.", 104 * S);
    said(&mut call, 104 * S);
    assert_eq!(call.settled_us(), 103 * S + 200 * MS);
}

/// A model that never answers holds nobody for ever: its own time limit says that nobody knows, and the
/// word is known for what the sound said.
#[test]
fn a_stop_word_in_a_line_nobody_can_judge_is_known_when_the_asking_ends() {
    let mut call = over_its_words();
    stop_heard(&mut call, None, 100 * S + 300 * MS);
    call.listened(102 * S);
    words(&mut call, "l-1", "So.", 102 * S);
    said(&mut call, 102 * S);
    if call.to_ask() == ["l-1"] {
        assert_eq!(call.settled_us(), 100 * S + 300 * MS - 1);
        call.answered("l-1", Answer::NobodyKnows);
    }
    call.take(130 * S);
    assert_eq!(call.settled_us(), 100 * S + 300 * MS);
}

/// With no ears no words will come, and nobody can say that it wasn't one: a stop, once.
#[test]
fn a_stop_word_with_nobody_listening_is_a_stop() {
    let stop = Some(CallKind::Stop);
    for begins in [true, false] {
        let mut call = if begins {
            over_its_words()
        } else {
            let mut call = Call::new();
            call.voice(Voice::Speaking, 90 * S);
            call
        };
        call.nobody_listens(None, 100 * S);
        assert_eq!(said(&mut call, 100 * S), [], "none was heard");
        stop_heard(&mut call, None, 100 * S + 300 * MS);
        call.nobody_listens(None, 100 * S + 310 * MS);
        let told = take(&mut call, 100 * S + 310 * MS);
        let of = |one: &CallVerdict| (one.line.clone(), one.kind, one.ended_us);
        let is = (String::new(), stop, Some(100 * S + 300 * MS));
        assert_eq!(told.iter().map(of).collect::<Vec<_>>(), [is]);
        assert_eq!(call.settled_us(), 100 * S + 300 * MS);
        call.nobody_listens(None, 100 * S + 320 * MS);
        assert_eq!(said(&mut call, 100 * S + 320 * MS), [], "once");
    }
}

/// `hearing/heard` says that a line was told whole, and its last message isn't here. Perhaps it was told between two looks, so
/// it is lost only if it isn't here at the next one either. A line that is still being read is never lost.
#[test]
fn a_line_is_lost_only_once_its_end_is_missing_twice() {
    let mut call = Call::new();
    let id = |line: &str, at: u64| (line.to_owned(), at);
    call.turn("l-1", TurnState::Speaking, 100 * S);
    call.turn("l-2", TurnState::Speaking, 104 * S);
    // It is still being read, however long that takes, and nothing is said of the one after it.
    for _ in 0..3 {
        assert_eq!(call.never_told(Some(100 * S), 110 * S), []);
    }
    assert_eq!(call.never_told(None, 110 * S), []);
    // The first one's was on its way, the second one's never comes.
    words(&mut call, "l-1", "Hello.", 110 * S);
    assert_eq!(call.never_told(None, 110 * S), [id("l-2", 104 * S)]);
    // One that began after that was listened to is none of them.
    call.turn("l-3", TurnState::Speaking, 111 * S);
    for _ in 0..3 {
        assert!(!call.never_told(None, 110 * S).contains(&id("l-3", 111 * S)));
    }
}

/// The ears began again with a line open. A stop word heard later is in the line they have now, or in none,
/// and never in the one that was lost: nothing would ever be said of it.
#[test]
fn a_line_lost_with_the_ears_takes_no_later_stop_word() {
    let mut call = over_its_words();
    call.lines_lost(None, 101 * S);
    stop_heard(&mut call, None, 102 * S);
    assert_eq!(call.settled_us(), 102 * S - 1);
    call.listened(102 * S);
    assert_eq!(said(&mut call, 102 * S), []);
    assert_eq!(call.settled_us(), 102 * S);
    // The line the new ears have open is theirs, also where it was read before they were known to be new.
    let mut call = over_its_words();
    stop_heard(&mut call, None, 100 * S + 500 * MS);
    call.nobody_listens(Some("l-1"), 101 * S);
    call.lines_lost(Some("l-1"), 101 * S);
    call.listened(101 * S);
    assert_eq!(said(&mut call, 101 * S), []);
    assert_eq!(call.settled_us(), 100 * S + 500 * MS - 1);
    words(&mut call, "l-1", "Stop.", 102 * S);
    let stop = Some(CallKind::Stop);
    assert_eq!(said(&mut call, 102 * S), [("l-1".into(), false, stop)]);
}

/// The gate holds for a word this judge never read (it began after it, or the word was lost): a stop,
/// once, and not at the first look, where the word may still lie unread.
#[test]
fn a_word_the_gate_holds_for_and_nobody_read_is_a_stop() {
    let stop = Some(CallKind::Stop);
    let mut call = Call::new();
    call.held_for(None, 100 * S);
    call.held_for(Some(100 * S), 100 * S + 10 * MS);
    assert_eq!(said(&mut call, 100 * S + 10 * MS), []);
    assert_eq!(call.settled_us(), 0);
    call.held_for(Some(100 * S), 100 * S + 20 * MS);
    let told = said(&mut call, 100 * S + 20 * MS);
    assert_eq!(told, [(String::new(), false, stop)]);
    assert_eq!(call.settled_us(), 100 * S);
    call.held_for(Some(100 * S), 100 * S + 30 * MS);
    assert_eq!(said(&mut call, 100 * S + 30 * MS), []);
    // One read between the two looks is judged as any other.
    let mut call = over_its_words();
    call.held_for(Some(100 * S + 300 * MS), 100 * S + 310 * MS);
    stop_heard(&mut call, None, 100 * S + 300 * MS);
    call.held_for(Some(100 * S + 300 * MS), 100 * S + 320 * MS);
    assert_eq!(said(&mut call, 100 * S + 320 * MS), []);
}

/// A radio opened the line. The detector's clock is when the caller spoke.
#[test]
fn the_name_after_the_radio_still_calls_the_lamp() {
    for words in [
        "In tonight’s news, Hey Lamp, when is sunset?",
        "Hey Lamp, is the lamp in the hall on?",
        "Lamp, can you tell me the time?",
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.95, 109 * S, 0);
        call.words(&final_line("l-1", words, 100 * S), 111 * S);
        let verdict = settled_of(&mut call, 111 * S);
        assert_eq!(verdict.called.why, Some(CalledWhy::Name), "{words}");
        assert!(call.to_ask().is_empty());
    }
}

/// Among people the sound of its name was sure fifteen times in two hours, and the name was in one of those lines: it answered into their
/// talk (the lamp, 29 Dec). The sound is the first sign, and the lamp looks up at it. Then the words are in, at a pause or at the end, and
/// the line is asked about like any other.
#[test]
fn a_sure_sound_whose_line_has_no_name_is_for_the_judge() {
    for (words, reply) in [
        ("Yeah, the left one.", Answer::NotForIt),
        ("Hey, mom, what time is it?", Answer::NotForIt),
        ("Remind me at four.", Answer::ForTheLamp),
        ("Caleb, what is the capital of Canada?", Answer::ByName),
    ] {
        for paused in [false, true] {
            let mut call = Call::new();
            begun(&mut call, "l-1", 100 * S);
            call.heard(0.97, 100 * S, 0);
            assert_eq!(why(&mut call, 100 * S + 500 * MS), Some(CalledWhy::Name));
            if paused {
                at_a_pause(&mut call, "l-1", words, 101 * S);
                assert_eq!(asked_at_pauses(&mut call, 101 * S), [(101 * S, true)]);
                let yes = call.if_for_me("l-1", 101 * S).unwrap();
                assert_eq!(yes.called.why, Some(CalledWhy::ForMe));
            }
            call.words(&final_line("l-1", words, 100 * S), 102 * S);
            assert_eq!(call.sounds("l-1").name, Some((0, 0.97)), "it is told");
            if !paused {
                assert_eq!(said(&mut call, 102 * S), waits("l-1"), "{words}");
            }
            call.answered("l-1", reply);
            let verdict = settled_of(&mut call, 103 * S);
            let open = reply != Answer::NotForIt;
            assert_eq!(verdict.called.open, open, "{words}");
            assert_eq!(verdict.called.why, open.then_some(CalledWhy::ForMe));
        }
    }
}

/// With its name in a reading, that sound calls: at the end, further on, in an earlier reading alone. So it does where nobody could read
/// the line, and once more where it comes behind the words of a pause.
#[test]
fn a_sure_sound_calls_with_the_name_written_or_with_nothing_to_read() {
    let name = Some(CalledWhy::Name);
    for words in [
        "Lamp?",
        "Lamp, wake up",
        "What's the weather, hey Lamp?",
        "Hey Lamp, stop.",
        "Lamp, stop.",
        "Hey Lamp, wait.",
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.97, 100 * S, 0);
        call.words(&final_line("l-1", words, 100 * S), 102 * S);
        assert_eq!(settled_of(&mut call, 102 * S).called.why, name, "{words}");
        assert!(call.to_ask().is_empty());
    }
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.97, 100 * S, 0);
    so_far(&mut call, "l-1", "Lamp, what", 101 * S);
    call.words(
        &final_line("l-1", "Now, what time is it?", 100 * S),
        102 * S,
    );
    assert_eq!(settled_of(&mut call, 102 * S).called.why, name);
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.97, 100 * S, 0);
    let unread = HearingLine {
        words_unknown: true,
        ..no_words("l-1", 100 * S)
    };
    call.words(&unread, 102 * S);
    assert_eq!(settled_of(&mut call, 102 * S).called.why, name);
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    at_a_pause(&mut call, "l-1", "The left one.", 101 * S);
    assert!(take(&mut call, 101 * S).is_empty());
    call.heard(0.97, 103 * S, 0);
    assert_eq!(why(&mut call, 104 * S), name, "it looks up");
}

/// With the internet gone nobody can read the line, and its sound is all there is. The name is dated from when it was surely that, which in a bare
/// "Hey Lamp." is just behind the last sound of it: as the line ended it was in none, and whoever called heard nothing (a lamp without a network,
/// 29 Dec, #13122). A line that begins right behind it has a better claim to it, and so has the caller's own beside a radio's that ends late.
#[test]
fn a_call_nobody_could_read_keeps_a_name_heard_just_behind_its_last_sound() {
    let name = Some(CalledWhy::Name);
    let over = |line: &str, start_us: u64, for_ms: u32, words: Option<&str>| HearingLine {
        words: words.map(str::to_owned),
        words_unknown: words.is_none(),
        sound: Some(HeardSound {
            for_ms,
            over_room_db: None,
            heard_by: None,
            early: false,
            voice: None,
            finished: None,
            named: false,
            sure: None,
        }),
        ..no_words(line, start_us)
    };
    // Said for 0.8 s, surely the name at 0.9 s, over at 1.4 s, and given up by the readers after a moment or after ten seconds.
    for read_us in [102 * S, 112 * S] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.779, 100 * S + 500 * MS, 0);
        call.heard(0.93, 100 * S + 900 * MS, 0);
        assert_eq!(why(&mut call, 101 * S), name, "it looks up");
        call.turn("l-1", TurnState::Ended, 101 * S + 400 * MS);
        call.words(&over("l-1", 100 * S, 800, None), read_us);
        assert_eq!(settled_of(&mut call, read_us).called.why, name, "{read_us}");
    }
    // Read, its words say what it was, wherever the sound lies.
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.93, 100 * S + 900 * MS, 0);
    call.turn("l-1", TurnState::Ended, 101 * S + 400 * MS);
    call.words(&over("l-1", 100 * S, 800, Some("The left one.")), 102 * S);
    let called = (call.take(102 * S).iter()).any(|verdict| verdict.called.open);
    assert!(
        !called && call.to_ask().len() == 1,
        "asked about as any other"
    );
    // The next line begins right behind it: the name is that one's.
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.93, 100 * S + 900 * MS, 0);
    // As the program does, which looks at each step: until the next line begins the call is the first one's.
    assert_eq!(why(&mut call, 100 * S + 950 * MS), name);
    call.turn("l-1", TurnState::Ended, 101 * S);
    begun(&mut call, "l-2", 101 * S);
    call.words(&over("l-1", 100 * S, 500, None), 102 * S);
    let of_the_first: Vec<_> = (call.take(102 * S).into_iter())
        .filter(|verdict| verdict.line == "l-1" && verdict.settled)
        .map(|verdict| verdict.called.open)
        .collect();
    assert_eq!(of_the_first, [false]);
}

/// The quick reader had no word, and the better one is still reading: whether anything was said isn't known yet. With the name in its words it
/// is a call; with others it is asked about; with none, or if it never comes, the look was all. Nobody is asked about a line without a word.
#[test]
fn a_sure_sound_without_a_word_waits_for_the_better_reader() {
    let name = Some(CalledWhy::Name);
    for (better, why, asked) in [
        (Some("Hey Lamp, what time is it?"), name, 0),
        (Some("The left one."), None, 1),
        (None, None, 0),
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.97, 100 * S, 0);
        assert_eq!(take(&mut call, 101 * S)[0].called.why, name, "it looks up");
        let coming = HearingLine {
            again: Some(ReadAgain::Coming),
            ..no_words("l-1", 100 * S)
        };
        call.words(&coming, 102 * S);
        assert_eq!(call.take(102 * S), [], "nothing is settled yet");
        assert!(call.to_ask().is_empty());
        match better {
            Some(words) => {
                let sound = HeardSound {
                    for_ms: 1_000,
                    over_room_db: None,
                    heard_by: Some(HeardBy::Nova),
                    early: false,
                    voice: None,
                    finished: None,
                    named: false,
                    sure: None,
                };
                let better = HearingLine {
                    again: Some(ReadAgain::Better),
                    sound: Some(sound),
                    ..final_line("l-1", words, 100 * S)
                };
                call.words(&better, 103 * S);
            }
            None => call.no_better_words("l-1"),
        }
        let mut told = call.take(103 * S);
        assert_eq!(call.to_ask().len(), asked, "{better:?}");
        call.answered("l-1", Answer::NotForIt);
        told.extend(call.take(104 * S));
        let settled = Vec::from_iter(told.iter().filter(|verdict| verdict.settled));
        assert_eq!(settled.len(), 1, "{better:?}");
        assert_eq!(settled[0].called.why, why, "{better:?}");
    }
}

/// No reader had a word of the whole line, and the piece up to the name, read by itself, has a call: that is a name written.
#[test]
fn a_line_without_a_word_is_a_call_by_the_piece_that_has_its_name() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.97, 100 * S, 0);
    let mut line = no_words("l-1", 100 * S);
    line.sound = Some(HeardSound {
        for_ms: 1_000,
        over_room_db: None,
        heard_by: Some(HeardBy::Parakeet),
        early: false,
        voice: None,
        finished: None,
        named: true,
        sure: None,
    });
    call.words(&line, 102 * S);
    let called = settled_of(&mut call, 102 * S).called;
    assert_eq!(called.why, Some(CalledWhy::Name));
}

/// A television's line begins while a sleeping lamp's ears are open and is over once somebody has woken it, so all of its words are told. A sure
/// sound in it without the name in its words is no call, as in any other line; without a word it is "Lamp?" to a sleeping lamp.
#[test]
fn of_a_line_begun_asleep_and_told_whole_the_words_decide_too() {
    let name = Some(CalledWhy::Name);
    for (words, why) in [
        (Some("And now the weather for Tuesday."), None),
        (Some("Hey Lamp, what time is it?"), name),
        (Some("Lamp, what time is it?"), name),
        (None, name),
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard_asleep();
        call.heard(0.97, 101 * S, 0);
        let line = words.map_or_else(
            || no_words("l-1", 100 * S),
            |words| final_line("l-1", words, 100 * S),
        );
        if words.is_none() {
            call.no_word("l-1");
        }
        call.words(&line, 103 * S);
        let mut told = call.take(103 * S);
        call.answered("l-1", Answer::NotForIt);
        told.extend(call.take(104 * S));
        let settled = told.iter().find(|verdict| verdict.settled).unwrap();
        assert_eq!(settled.called.why, why, "{words:?}");
    }
}

/// A detector can hear its name inside a sentence even when no word
/// was written "lamp". The judge gets the sound and the whole sentence.
#[test]
fn a_sound_after_earlier_words_needs_an_address_or_a_verdict() {
    for (words, reply) in [
        ("We're having lamb tonight.", Answer::NotForIt),
        ("Both lamps are broken.", Answer::NotForIt),
        ("Look at the lamplight.", Answer::NotForIt),
        ("Hey mom, turn the lamp on.", Answer::NotForIt),
        ("Hey Lamb, pass the bread.", Answer::NotForIt),
        (
            "In the news today. Caleb, what time is it?",
            Answer::ForTheLamp,
        ),
    ] {
        for early in [false, true] {
            let mut call = Call::new();
            begun(&mut call, "l-1", 100 * S);
            call.heard(0.95, 109 * S, 0);
            if early {
                assert_eq!(why(&mut call, 109 * S), Some(CalledWhy::Name));
            }
            let end = HearingLine {
                words_before_name: true,
                ..final_line("l-1", words, 100 * S)
            };
            call.words(&end, 111 * S);
            assert_eq!(said(&mut call, 111 * S), waits("l-1"), "{words}");
            assert_eq!(call.sounds("l-1").name, Some((9000, 0.95)));
            assert_eq!(
                call.if_for_me("l-1", 111 * S).unwrap().called.why,
                Some(CalledWhy::ForMe)
            );
            answer(&mut call, "l-1", reply);
            let verdict = settled_of(&mut call, 112 * S);
            assert_eq!(verdict.called.open, reply == Answer::ForTheLamp, "{words}");
            assert!(!verdict.name_confirmed);
        }
    }
    for words in [
        "What's the weather, hey Lamp?",
        "In tonight’s news, Hey Lamp, when is sunset?",
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(0.95, 109 * S, 0);
        let end = HearingLine {
            words_before_name: true,
            ..final_line("l-1", words, 100 * S)
        };
        call.words(&end, 111 * S);
        assert_eq!(
            settled_of(&mut call, 111 * S).called.why,
            Some(CalledWhy::Name),
            "{words}"
        );
        assert!(call.to_ask().is_empty());
    }
}

/// The radio was only reported over at 112 s. Hearing put the caller's
/// beginning at 108 s. Even a name heard before the split belongs just once.
#[test]
fn the_name_in_the_part_cut_out_is_the_callers() {
    let mut call = Call::new();
    begun(&mut call, "radio", 100 * S);
    call.heard(0.96, 109 * S, 0);
    let _ = take(&mut call, 110 * S);
    call.turn("radio", TurnState::Ended, 112 * S);
    begun(&mut call, "caller", 108 * S);
    call.words(
        &final_line("radio", "The oil price fell.", 100 * S),
        112 * S,
    );
    call.words(
        &final_line("caller", "Lamp, what time is it?", 108 * S),
        112 * S,
    );
    let verdict = settled_of(&mut call, 112 * S);
    assert_eq!(verdict.line, "caller");
    assert_eq!(verdict.called.why, Some(CalledWhy::Name));
    answer(&mut call, "radio", Answer::NotForIt);
    assert!(!settled_of(&mut call, 113 * S).called.open);
}

/// A sure hearing can be a reference to an object. In either order of
/// delivery the judge gets to decide, including when the request is for us.
#[test]
fn talking_about_a_lamp_leaves_the_question_open() {
    for (text, answer_to, open) in [
        (
            "I bought a new lamp for the living room.",
            Answer::NotForIt,
            false,
        ),
        ("The lamp is on.", Answer::NotForIt, false),
        ("Can you dim the lamp?", Answer::ForTheLamp, true),
    ] {
        for early in [false, true] {
            let mut call = Call::new();
            begun(&mut call, "l-1", 100 * S);
            call.heard(0.96, 100 * S + 800 * MS, 0);
            if early {
                assert_eq!(why(&mut call, 101 * S), Some(CalledWhy::Name));
            }
            call.words(&final_line("l-1", text, 100 * S), 103 * S);
            assert_eq!(said(&mut call, 103 * S), waits("l-1"), "{text}");
            answer(&mut call, "l-1", answer_to);
            let verdict = settled_of(&mut call, 104 * S);
            assert_eq!(verdict.called.open, open, "{text}");
            assert_ne!(verdict.called.why, Some(CalledWhy::Name));
            assert!(!verdict.name_confirmed);
        }
    }
}

/// The final words of the radio may be read before the next turn arrives.
/// Its last speech was at 108 s, even though the report came at 112 s.
#[test]
fn a_name_after_the_last_sound_waits_for_the_callers_line() {
    for empty in [false, true] {
        let mut call = Call::new();
        begun(&mut call, "radio", 100 * S);
        call.heard(0.96, 109 * S, 0);
        assert_eq!(why(&mut call, 110 * S), Some(CalledWhy::Name));
        let mut radio = final_line("radio", "The news.", 100 * S);
        radio.sound = Some(HeardSound {
            for_ms: 8_000,
            over_room_db: None,
            heard_by: Some(HeardBy::Nova),
            early: false,
            voice: None,
            finished: None,
            named: false,
            sure: None,
        });
        if empty {
            radio.words = None;
        }
        call.words(&radio, 112 * S);
        if !empty {
            assert_eq!(said(&mut call, 112 * S), waits("radio"));
            answer(&mut call, "radio", Answer::NotForIt);
        }
        assert!(!settled_of(&mut call, 112 * S).called.open);
        begun(&mut call, "caller", 108 * S);
        call.words(&final_line("caller", "Lamp!", 108 * S), 113 * S);
        assert_eq!(
            settled_of(&mut call, 113 * S).called.why,
            Some(CalledWhy::Name)
        );
    }
}

#[test]
fn said_to_follows_the_answer_that_settles_the_line() {
    use crate::for_me::To;
    use pai_msgs::SaidTo;
    for (to, expected) in [
        (To::Person, SaidTo::Person),
        (To::Phone, SaidTo::Phone),
        (To::Themselves, SaidTo::Themselves),
        (To::Pet, SaidTo::Pet),
        (To::Radio, SaidTo::Radio),
        (To::Own, SaidTo::Own),
        (To::Nobody, SaidTo::Nobody),
    ] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        words(&mut call, "l-1", "Which one?", 102 * S);
        let early = take(&mut call, 102 * S);
        assert!(early.iter().all(|v| v.said_to.is_none()));
        call.judged_line("l-1", Answer::NotForIt, to.said_to());
        call.judged_line("l-1", Answer::NotForIt, Some(SaidTo::NotKnown));
        let verdict = settled_of(&mut call, 103 * S);
        assert_eq!(verdict.said_to, Some(expected));
        assert_eq!(verdict.to_the_lamp(), Some(false));
        assert!(verdict.check().is_ok());
    }
}

/// That others follow whoever called is said only of a line the lamp holds for its own, whichever of the two is known first: two people
/// who talk to each other were cut apart otherwise.
#[test]
fn others_follow_only_in_a_line_that_is_the_lamps() {
    let at = 102 * S;
    let paused = || {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        at_a_pause(&mut call, "l-1", "Can it fly?", at);
        assert_eq!(asked_at_pauses(&mut call, at), [(at, true)]);
        call
    };
    for (answer, held) in [
        (Answer::ForTheLamp, true),
        (Answer::ByName, true),
        (Answer::NotForIt, false),
        (Answer::NobodyKnows, false),
    ] {
        // Whom it is for is known first.
        let mut call = paused();
        assert!(call.judged_pause("l-1", at, answer, None));
        assert_eq!(call.others_follow("l-1", at), held, "{answer:?}");
        assert!(call.follow_now(at + S).is_empty(), "{answer:?}: said twice");
        // And known last.
        let mut call = paused();
        assert!(!call.others_follow("l-1", at));
        assert!(call.follow_now(at + S).is_empty());
        assert!(call.judged_pause("l-1", at, answer, None));
        let said = call.follow_now(at + S);
        assert_eq!(said.len(), usize::from(held), "{answer:?}");
        for said in said {
            assert!(said.check().is_ok() && said.others_follow);
            assert_eq!((said.line.as_str(), said.until_us), ("l-1", at));
        }
        assert!(call.follow_now(at + S).is_empty(), "{answer:?}: said twice");
    }
    // They have finished, by a later answer: nothing of others is told behind that.
    let mut call = paused();
    assert!(!call.others_follow("l-1", at));
    let said = call.finished("l-1", at, Duration::from_secs(1), Finished::Yes, at + S);
    assert_eq!(said.unwrap().finished, Finished::Yes);
    assert!(call.judged_pause("l-1", at, Answer::ForTheLamp, None));
    assert!(call.follow_now(at + S).is_empty());
    // They paused again since, with a word more or with none: of the pause before, nothing is said any more.
    for words in ["Can it fly?", "Can it fly over the hill?"] {
        let mut call = paused();
        assert!(!call.others_follow("l-1", at));
        at_a_pause(&mut call, "l-1", words, at + S);
        assert!(call.judged_pause("l-1", at + S, Answer::ForTheLamp, None));
        assert!(call.follow_now(at + 2 * S).is_empty(), "{words}");
    }
    // The same pause is read with other words: nobody has said yet that others follow in those.
    let mut call = paused();
    assert!(!call.others_follow("l-1", at));
    let better = HearingLine {
        r#final: false,
        until_us: Some(at),
        again: Some(ReadAgain::Better),
        person_sure: None,
        sound: None,
        opened: None,
        ..final_line("l-1", "Can I try?", 100 * S)
    };
    assert_eq!(better.check(), Ok(()));
    call.words(&better, at + 300 * MS);
    call.judged_pause("l-1", at, Answer::ForTheLamp, None);
    assert!(call.follow_now(at + S).is_empty());
    // It seemed the lamp's, and was then known to be for others.
    let mut call = paused();
    assert!(call.judged_pause("l-1", at, Answer::ForTheLamp, None));
    call.judged_pause("l-1", at, Answer::NotForIt, None);
    call.to_others("l-1", at, true, at + 1);
    assert!(!call.others_follow("l-1", at));
}

#[test]
fn said_to_at_a_pause_is_reused_only_for_the_same_words() {
    use pai_msgs::SaidTo;
    for same in [true, false] {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        at_a_pause(&mut call, "l-1", "Can it fly?", 102 * S);
        assert_eq!(asked_at_pauses(&mut call, 102 * S), [(102 * S, true)]);
        assert!(call.judged_pause("l-1", 102 * S, Answer::NotForIt, Some(SaidTo::Phone)));
        let text = if same {
            "Can it fly?"
        } else {
            "Can it fly over the hill?"
        };
        words(&mut call, "l-1", text, 103 * S);
        if !same {
            call.answered("l-1", Answer::NobodyKnows);
        }
        let verdict = settled_of(&mut call, 104 * S);
        assert_eq!(
            verdict.said_to,
            Some(if same {
                SaidTo::Phone
            } else {
                SaidTo::NotKnown
            })
        );
    }
}

/// Every order in which a line's two readings, its pause and what the model says of each can come (28 Dec): it is settled once,
/// never while its better words are still to come, and by the words that count.
#[test]
fn a_line_is_settled_once_and_by_its_own_words_in_every_order() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Better {
        Same,
        Other,
        Named,
        Never,
    }
    /// What was known of it at its last pause.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Paused {
        No,
        Read,
        Judged,
        ReadBetter,
    }
    let first = "Can it fly?";
    let of_the_two = [
        (Answer::ForTheLamp, Answer::NotForIt),
        (Answer::NotForIt, Answer::ForTheLamp),
        (Answer::NobodyKnows, Answer::ForTheLamp),
    ];
    let mut cases = Vec::new();
    for better in [Better::Same, Better::Other, Better::Named, Better::Never] {
        for paused in [Paused::No, Paused::Read, Paused::Judged, Paused::ReadBetter] {
            for answers in of_the_two {
                // The model answers before the better words come; they come before the first; each is told twice.
                for flags in 0..8 {
                    let [at_once, ahead, twice] = [1, 2, 4].map(|flag| flags & flag != 0);
                    cases.push((better, paused, answers, at_once, ahead, twice));
                }
            }
        }
    }
    for case in cases {
        let (better, paused, (of_first, of_better), at_once, ahead, twice) = case;
        let ahead = ahead && better != Better::Never;
        let words = match better {
            Better::Same => "can it, fly?",
            Better::Other => "Can I try?",
            Better::Named => "Hey Lamp, can it fly?",
            Better::Never => "",
        };
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        let mut pause = |words: &str, again| {
            let heard = HearingLine {
                r#final: false,
                until_us: Some(101 * S),
                again,
                ..final_line("l-1", words, 100 * S)
            };
            call.words(&heard, 101 * S + 100 * MS);
            call.take(101 * S + 150 * MS);
        };
        if paused != Paused::No {
            pause(first, None);
        }
        if paused == Paused::ReadBetter && better != Better::Never {
            pause(words, Some(ReadAgain::Better));
        }
        if paused == Paused::Judged {
            call.answered_at_a_pause("l-1", 101 * S, of_first);
        }
        let (mut settled, mut asked) = (Vec::new(), Vec::new());
        let mut look = |call: &mut Call, asked: &mut Vec<bool>| {
            settled.extend(call.take(102 * S).into_iter().filter(|said| said.settled));
            for id in call.to_ask() {
                asked.push(call.goes_by_better(&id));
            }
            settled.len()
        };
        let answer = |call: &mut Call, asked: &mut Vec<bool>| {
            for better in asked.drain(..) {
                if call.still_asks("l-1", Question::Whom { better }) {
                    call.answered("l-1", if better { of_better } else { of_first });
                }
            }
        };
        let comes = |call: &mut Call| read_as(call, first, false, ReadAgain::Coming);
        let ends = |call: &mut Call| match better {
            Better::Never => call.no_better_words("l-1"),
            _ => read_as(call, words, false, ReadAgain::Better),
        };
        if ahead {
            ends(&mut call);
            look(&mut call, &mut asked);
            comes(&mut call);
        } else {
            comes(&mut call);
            look(&mut call, &mut asked);
            if at_once {
                answer(&mut call, &mut asked);
            }
            let settled = look(&mut call, &mut asked);
            assert_eq!(settled, 0, "before its better words: {case:?}");
            ends(&mut call);
        }
        look(&mut call, &mut asked);
        if twice {
            ends(&mut call);
            if better != Better::Never {
                comes(&mut call);
            }
        }
        for _ in 0..3 {
            look(&mut call, &mut asked);
            answer(&mut call, &mut asked);
        }
        look(&mut call, &mut asked);
        let [settled] = &settled[..] else {
            panic!("settled {} times: {case:?}", settled.len());
        };
        // By which words it counts; with the same words either answer is about them.
        let by_better = better == Better::Other;
        let either = better == Better::Same && (ahead || paused == Paused::ReadBetter);
        let of = if by_better { of_better } else { of_first };
        if better == Better::Named {
            assert_eq!(settled.called.why, Some(CalledWhy::Name), "{case:?}");
        } else if !either {
            assert_eq!(settled.called.open, of == Answer::ForTheLamp, "{case:?}");
        }
    }
}

/// What `l-1` says over the lamp's words is over, a stop word was heard in it, and the word's own sound is unread, as offline. The name
/// is heard at the word by `name`; `read` are the line's words, if they have come.
fn an_unread_stop_word_over_its_words(name: Option<f32>, read: Option<&str>) -> bool {
    let heard_us = 100 * S;
    let unknown = HearingWord {
        words_unknown: true,
        ..around(heard_us, None)
    };
    let mut call = Call::new();
    call.voice(Voice::Speaking, 90 * S);
    begun(&mut call, "l-1", heard_us - 1500 * MS);
    if let Some(words_read) = read {
        words(&mut call, "l-1", words_read, heard_us - 600 * MS);
    }
    call.turn("l-1", TurnState::Ended, heard_us - 500 * MS);
    take(&mut call, heard_us - 400 * MS);
    if let Some(score) = name {
        call.heard(score, heard_us, 1);
    }
    stop_heard(&mut call, None, heard_us);
    call.word_read(&unknown, heard_us + S);
    let said = said(&mut call, heard_us + S);
    said.iter()
        .any(|(_, _, kind)| *kind == Some(CallKind::Stop))
}

/// "Hey" sounds much like a stop word: whoever calls the lamp by its name over its words says no stop (Reviewer 4 on #13179).
#[test]
fn an_unread_stop_word_in_which_the_name_was_heard_is_no_stop() {
    assert!(!an_unread_stop_word_over_its_words(Some(0.95), None));
}

/// The words of the line are known and have no stop in them, though the word's own short sound couldn't be read (Reviewer 4 on #13179).
#[test]
fn an_unread_stop_word_in_words_that_were_read_is_no_stop() {
    assert!(!an_unread_stop_word_over_its_words(
        None,
        Some("And then we went home.")
    ));
}

/// Beside a television a sleeping lamp's line goes on for long after whoever called is done. Its name read in the line, as a call and with what
/// they want behind it, is said at once, so that the lamp wakes: once, and only of a line begun asleep. By the sound alone it is never said, nor
/// of an ordinary "lamp", nor where all they have said so far is a stop or a "wait".
#[test]
fn a_name_read_in_an_open_line_of_a_sleeping_lamp_is_said_once() {
    let told = |asleep: bool, score: f32, said: &[&str]| {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        if asleep {
            call.heard_asleep();
        }
        call.heard(score, 100 * S + 300 * MS, 0);
        let mut told = take(&mut call, 100 * S + 400 * MS);
        for (n, words) in said.iter().enumerate() {
            let at = 101 * S + n as u64 * 500 * MS;
            so_far(&mut call, "l-1", words, at);
            told.extend(take(&mut call, at));
        }
        told.iter().filter(|verdict| verdict.name_read).count()
    };
    let asks = "Hey Lamp, what time is it?";
    for score in [0.65, 0.97] {
        assert_eq!(told(true, score, &["Hey Lamp,", asks, asks]), 1, "{score}");
        assert_eq!(told(false, score, &["Hey Lamp,", asks]), 0, "awake");
        for words in [
            "Hey Lamp",
            "Hey Lamp, stop.",
            "Hey Lamp, please stop",
            "Hey Lamp, hold on",
            "The lamp is on the table.",
            "And now the weather.",
        ] {
            assert_eq!(told(true, score, &[words]), 0, "{words} {score}");
        }
    }
    // The television spoke first, and the name was surely heard.
    assert_eq!(
        told(
            true,
            0.97,
            &["And now the weather. Hey Lamp, what time is it?"]
        ),
        1
    );
    // More than a stop is a request, as ever.
    assert_eq!(told(true, 0.97, &["Hey Lamp, stop the timer"]), 1);
}

/// Which words are a greeting the ears know, where they can tell (contract 0.570): a sleeping lamp wakes by "Good morning, Lamp" as by "Hey
/// Lamp", and by no sound of "Lamp" alone, however sure. Where nobody can tell, and awake, all is as it was.
#[test]
fn a_sleeping_lamp_goes_by_whether_it_was_greeted() {
    // Whether the lamp wakes while they still speak, and whether the line is a call by the name in the end.
    let told = |asleep: bool, greeted: Option<bool>, late: bool, said: &str| {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        if asleep {
            call.heard_asleep();
        }
        let hearing = 100 * S + 300 * MS;
        call.heard(0.95, hearing, hearing);
        if !late {
            call.greeted(greeted);
        }
        so_far(&mut call, "l-1", said, 101 * S);
        let mut verdicts = take(&mut call, 101 * S);
        if late {
            // The hearing is over only now.
            call.heard(0.95, hearing, hearing);
            call.greeted(greeted);
            verdicts.extend(take(&mut call, 101 * S + 100 * MS));
        }
        let read = verdicts.iter().filter(|one| one.name_read).count();
        call.turn("l-1", TurnState::Ended, 103 * S);
        words(&mut call, "l-1", said, 103 * S);
        // Not by the name, and it waits for the judge: nothing is settled yet.
        let last = call.take(103 * S);
        let named = (last.iter()).any(|one| one.called.why == Some(CalledWhy::Name));
        (read, named)
    };
    let (morning, hey, bare) = (
        "Good morning, Lamp, what time is it?",
        "Hey Lamp, what time is it?",
        "Lamp, what time is it?",
    );
    for late in [false, true] {
        assert_eq!(told(true, Some(true), late, morning), (1, true), "{late}");
        assert_eq!(told(true, Some(true), late, hey), (1, true), "{late}");
        // Written as "Hey Lamp" it is one, and the ears were wrong.
        assert_eq!(told(true, Some(false), late, hey), (1, true), "{late}");
    }
    assert_eq!(told(true, Some(false), false, bare), (0, false));
    assert_eq!(told(true, Some(false), false, morning), (0, false));
    // A stop leaves it asleep until the line is over, as behind "Hey Lamp"; and what a television says has to have the name in it.
    assert_eq!(
        told(true, Some(true), false, "Good morning, Lamp, stop").0,
        0
    );
    assert_eq!(
        told(true, Some(true), false, "And now the weather for Tuesday."),
        (0, false)
    );
    // Nobody can tell, or it is awake: as before.
    assert_eq!(told(true, None, false, bare), (1, true));
    assert_eq!(told(true, None, false, morning), (0, false));
    for greeted in [Some(true), Some(false), None] {
        assert_eq!(told(false, greeted, false, bare), (0, true), "{greeted:?}");
        assert_eq!(told(false, greeted, false, morning), (0, false));
    }
}

/// The ears say first that it may be the name, and after a closer look whether it was (contract 0.570): a line that is over before that is
/// judged once they have said so. What has called it already, and a stop, wait for nothing.
#[test]
fn a_line_waits_for_the_last_word_of_a_hearing_that_still_rises() {
    let hearing = 100 * S + 300 * MS;
    // A line over at 101 s, in which something like the name was heard, `score` sure so far.
    let over = |score: f32, rises: bool, said: &str| {
        let mut call = Call::new();
        begun(&mut call, "l-1", 100 * S);
        call.heard(score, hearing, hearing);
        call.rises(rises, score);
        call.turn("l-1", TurnState::Ended, 101 * S);
        words(&mut call, "l-1", said, 101 * S);
        let verdicts = call.take(101 * S);
        (call, verdicts)
    };
    let short = "Play some music.";
    let (mut call, first) = over(0.5, true, short);
    assert!(first.is_empty() && call.to_ask.is_empty(), "{first:?}");
    // It was the name, and its words don't have it: whom it was for is asked now.
    call.heard(0.96, hearing, hearing);
    call.rises(false, 0.96);
    let last = call.take(101 * S + 600 * MS);
    assert_eq!(
        last[0].called.why, None,
        "its words don't have the name: {last:?}"
    );
    assert_eq!(call.to_ask, ["l-1"]);
    // Written nearly, it's a call with that sound, and nobody has to be asked.
    let (mut call, _) = over(0.5, true, "Hey Lad, stop the music.");
    call.heard(0.96, hearing, hearing);
    call.rises(false, 0.96);
    let last = call.take(101 * S + 600 * MS);
    assert_eq!(last[0].called.why, Some(CalledWhy::Name), "{last:?}");
    // It was not: nothing like the name was heard, and the judge isn't told that it was.
    let (mut call, _) = over(0.5, true, short);
    call.heard(0.0, hearing, hearing);
    call.rises(false, 0.0);
    let last = call.take(101 * S + 600 * MS);
    assert_eq!((last.len(), last[0].score), (1, None), "{last:?}");
    // No last word comes: the listener is gone, or a newer hearing has begun and is over.
    let (mut call, _) = over(0.5, true, short);
    call.rises_no_more();
    assert_eq!(call.take(101 * S + 600 * MS).len(), 1);
    let (mut call, _) = over(0.5, true, short);
    call.heard(0.4, 104 * S, 104 * S);
    call.rises(false, 0.4);
    assert_eq!(call.take(104 * S).len(), 1);
    // A newer one that rises lies behind the line: it waits for none of that either.
    let (mut call, _) = over(0.5, true, short);
    call.heard(0.4, 104 * S, 104 * S);
    call.rises(true, 0.4);
    assert_eq!(call.take(104 * S).len(), 1);
    // Called already, by a sure sound as today's ears tell one, or by its words; a stop; and a hearing that is over.
    for (score, rises, said) in [
        (0.97, true, "Hey Lamp, what time is it?"),
        (0.5, true, "Hey Lamp, what time is it?"),
        (0.5, false, short),
    ] {
        let (_, first) = over(score, rises, said);
        assert!(!first.is_empty(), "{score} {said}");
    }
    let mut call = Call::new();
    call.voice(Voice::Speaking, 99 * S);
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.5, hearing, hearing);
    call.rises(true, 0.5);
    call.turn("l-1", TurnState::Ended, 101 * S);
    words(&mut call, "l-1", "Stop.", 101 * S);
    let first = call.take(101 * S);
    assert_eq!(first[0].kind, Some(CallKind::Stop), "{first:?}");
}

/// A greeting, and right behind it a sound that a closer look turns down: what is said of that one isn't said of the greeting (Builder 4 on
/// #13196, 30 Dec).
#[test]
fn a_hearing_that_is_turned_down_leaves_the_one_before_it_as_it_was() {
    for of_the_second in [Some(false), Some(true), None] {
        for of_the_first in [true, false] {
            let mut call = Call::new();
            begun(&mut call, "l-1", 100 * S);
            call.heard_asleep();
            let (first, second) = (100 * S + 300 * MS, 100 * S + 800 * MS);
            for (hearing, score, rises, greeted) in [
                (first, 0.95, false, Some(of_the_first)),
                (second, 0.5, true, None),
                (second, 0.0, false, of_the_second),
            ] {
                call.heard(score, hearing, hearing);
                call.rises(rises, score);
                call.greeted(greeted);
            }
            so_far(&mut call, "l-1", "Good morning, Lamp, what time", 101 * S);
            let read = take(&mut call, 101 * S).iter().any(|one| one.name_read);
            assert_eq!(read, of_the_first, "{of_the_second:?}");
        }
    }
}

/// The ears say one word more of a hearing that they had turned down: it is noted at none before it (Reviewer 1 on #13196, 30 Dec).
#[test]
fn a_word_behind_the_last_of_a_hearing_changes_none_before_it() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    let (first, second) = (100 * S + 300 * MS, 100 * S + 800 * MS);
    for (hearing, score, rises) in [
        (first, 0.7, false),
        (second, 0.5, true),
        (second, 0.0, false),
    ] {
        call.heard(score, hearing, hearing);
        call.rises(rises, score);
    }
    call.heard(0.8, second, second);
    call.rises(false, 0.8);
    assert_eq!(call.hearings, [(first, 0.7), (second, 0.8)]);
}

/// Offline no words come, and an ear that looks closer says only behind the line what it was: a call by its last word, at the lower bar as at any
/// (E25), and none where it was turned down.
#[test]
fn offline_a_line_waits_for_the_last_word_of_a_hearing_too() {
    for (last, called) in [(0.85, true), (0.0, false)] {
        let mut call = Call::new();
        call.online(Some(false));
        begun(&mut call, "l-1", 100 * S);
        let hearing = 100 * S + 300 * MS;
        call.heard(0.5, hearing, hearing);
        call.rises(true, 0.5);
        call.turn("l-1", TurnState::Ended, 101 * S);
        let unread = HearingLine {
            words_unknown: true,
            ..no_words("l-1", 100 * S)
        };
        call.words(&unread, 101 * S);
        assert!(call.take(101 * S).is_empty(), "{last}");
        call.heard(last, hearing, hearing);
        call.rises(false, last);
        let settled = settled_of(&mut call, 101 * S + 600 * MS);
        assert_eq!(settled.called.open, called, "{settled:?}");
    }
}

/// What the line was in the end is said as of any other, whatever was read in it before.
#[test]
fn a_line_whose_name_was_read_is_settled_as_any_other() {
    let mut call = Call::new();
    begun(&mut call, "l-1", 100 * S);
    call.heard_asleep();
    so_far(&mut call, "l-1", "Hey Lamp, what", 101 * S);
    assert!(
        take(&mut call, 101 * S)
            .iter()
            .any(|verdict| verdict.name_read)
    );
    words(&mut call, "l-1", "Hey Lamp, what time is it?", 103 * S);
    let settled = settled_of(&mut call, 103 * S);
    assert!(settled.called.open && !settled.name_read, "{settled:?}");
}

/// Offline no words come to settle a sound of the name, so one at [`NEAR_SCORE`] calls at once, as one at the bar does
/// online (E25 on Kai, 30 Dec: 0.851 waited 10.1 s for the line's end). Online it waits for the words as before, and under
/// [`NEAR_SCORE`] it calls nothing offline either.
#[test]
fn offline_a_near_hearing_calls_at_once() {
    for (online, score, called_at_once) in [
        (Some(false), 0.85, true),
        (Some(true), 0.85, false),
        (None, 0.85, false),
        (Some(false), 0.7, false),
    ] {
        let mut call = Call::new();
        call.online(online);
        begun(&mut call, "l-1", 100 * S);
        call.heard(score, 100 * S + 300 * MS, 0);
        let verdicts = take(&mut call, 101 * S);
        let named = verdicts.iter().any(|verdict| {
            verdict.called.why == Some(CalledWhy::Name) && verdict.kind == Some(CallKind::Start)
        });
        assert_eq!(named, called_at_once, "{online:?} {score}: {verdicts:?}");
    }
    // Over the lamp's own words the bar stays.
    let mut call = Call::new();
    call.online(Some(false));
    call.voice(Voice::Speaking, 99 * S);
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.85, 100 * S + 300 * MS, 0);
    assert!(take(&mut call, 101 * S).is_empty());
}

/// The bar goes by where the sound lies, not by how the line began: somebody speaks offline, the lamp answers into it, and its own voice
/// sounds like its name. That waits for the line's end, as it does online; in the quiet behind its words the same sound calls.
#[test]
fn offline_the_lamps_own_words_in_an_open_line_call_nothing() {
    for (at, called) in [(102 * S, false), (104 * S, true)] {
        let mut call = Call::new();
        call.online(Some(false));
        begun(&mut call, "l-1", 100 * S);
        call.voice(Voice::Speaking, 101 * S);
        if called {
            call.voice(Voice::Resting, 103 * S);
        }
        call.heard(0.85, at, 0);
        let verdicts = take(&mut call, at + S / 2);
        let named = verdicts
            .iter()
            .any(|verdict| verdict.called.why == Some(CalledWhy::Name));
        assert_eq!(named, called, "{at}: {verdicts:?}");
    }
}

/// A call taken by such a sound stays one, whatever the lamp says next: it looks up, says that the internet is gone while the line is still
/// open, and says something more.
#[test]
fn offline_a_near_call_stays_one_while_the_lamp_answers() {
    let mut call = Call::new();
    call.online(Some(false));
    begun(&mut call, "l-1", 100 * S);
    call.heard(0.85, 100 * S + 300 * MS, 0);
    assert!(!take(&mut call, 101 * S).is_empty());
    call.voice(Voice::Speaking, 102 * S);
    call.voice(Voice::Resting, 103 * S);
    call.voice(Voice::Speaking, 104 * S);
    call.turn("l-1", TurnState::Ended, 105 * S);
    let unread = HearingLine {
        words_unknown: true,
        ..no_words("l-1", 100 * S)
    };
    call.words(&unread, 105 * S + 50 * MS);
    let settled = settled_of(&mut call, 105 * S + 50 * MS);
    assert_eq!(settled.called.why, Some(CalledWhy::Name));
}

/// A pause over the lamp's words that is no stop says why, with counts and flags and never the words; one that is a stop, or
/// over nothing to stop, says nothing (k3#2 and k3#6 on the test lamp, 31 Dec: "Stop, stop." was a stop only at its end).
#[test]
fn a_pause_over_its_words_that_is_no_stop_says_why() {
    let at = 102 * S;
    let mut stop = over_its_words();
    at_a_pause(&mut stop, "l-1", "Stop, stop.", at);
    assert_eq!(stop.no_stop_at_a_pause(), None);
    let mut more = over_its_words();
    at_a_pause(&mut more, "l-1", "Stop the timer.", at);
    let why = more.no_stop_at_a_pause().unwrap();
    assert_eq!(
        why,
        "line l-1 paused with 3 words, no stop: not a stop or a wait alone (over its words true, over a move false, speaks anew false, since the name false)"
    );
    assert!(!why.contains("timer"));
    assert_eq!(more.no_stop_at_a_pause(), None, "once");
    let mut anew = over_its_words();
    anew.voice(Voice::Listening, 100 * S + 400 * MS);
    anew.voice(Voice::Speaking, 101 * S);
    at_a_pause(&mut anew, "l-1", "Stop.", at);
    assert!(
        anew.no_stop_at_a_pause()
            .unwrap()
            .contains(": the lamp speaks anew (")
    );
    let mut still = Call::new();
    begun(&mut still, "l-1", 100 * S);
    at_a_pause(&mut still, "l-1", "Stop.", at);
    assert_eq!(still.no_stop_at_a_pause(), None);
}
