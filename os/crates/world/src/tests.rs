//! Recorded sequences of the inputs, replayed into [`World`], each with the
//! snapshot the moment should give; and the bus's own messages and notices,
//! taken as pai-world takes them ([`read::feed`], [`read::look`]).
use super::*;
use crate::read::{Clock, Counts, Input, feed, look};
use pai_bus::{Bus, Header, Kind, Message, Subscriber, monotonic_us};
use pai_msgs::{Face, FamiliarLevel, GateSenses, HearingTurn, LookFound, Room, TalkState};
use std::thread;
use std::time::{Duration, Instant};

const S: u64 = 1_000_000;
/// The lamp's monotonic clock at the start of every sequence.
const T0: u64 = 1_000 * S;
/// The wall clock then, in ms.
const UNIX: u64 = 1_900_000_000_000;

fn face(id: &str, facing: bool) -> Face {
    Face {
        id: id.into(),
        xmin: 0.2,
        ymin: 0.2,
        xmax: 0.4,
        ymax: 0.5,
        confidence: 0.9,
        yaw: None,
        facing: Some(facing),
        pitch: None,
        looking: None,
        speaking: None,
        follows: None,
    }
}

fn faces(list: Vec<Face>) -> Faces {
    Faces { faces: list }
}

/// A line somebody said aloud, over or still being said.
fn heard(words: &str, is_final: bool, id: u64) -> pai_msgs::HearingLine {
    let line = serde_json::json!({"line": format!("l-{id}"), "final": is_final, "called": {"open": false},
        "start_us": T0, "words": words, "opened": "person"});
    serde_json::from_value(line).unwrap()
}

/// What the mind says of it.
fn judged(id: u64, open: bool) -> pai_msgs::CallVerdict {
    let called = if open {
        serde_json::json!({"open": true, "why": "for_me"})
    } else {
        serde_json::json!({"open": false})
    };
    let verdict = serde_json::json!({"line": format!("l-{id}"), "called": called, "waited_ms": 0,
        "at_us": T0, "settled": true});
    serde_json::from_value(verdict).unwrap()
}

fn state(voice: Voice) -> VoiceState {
    VoiceState::of(voice)
}

fn reply(text: &str, request: u64) -> SaidLine {
    SaidLine {
        withheld: None,
        private_read: false,
        text: text.into(),
        by: LineBy::Lamp,
        source: LineSource::Reply,
        app: None,
        request: Some(request),
        cut: false,
        scope: None,
        ask: None,
        own: None,
        answers: None,
    }
}

fn fixed(text: &str) -> SaidLine {
    SaidLine {
        withheld: None,
        private_read: false,
        text: text.into(),
        by: LineBy::Lamp,
        source: LineSource::Exact,
        app: None,
        request: None,
        cut: false,
        scope: None,
        ask: None,
        own: None,
        answers: None,
    }
}

/// The gate's word with the slide open or closed, or read with a fault.
fn senses(closed: Option<bool>) -> GateSenses {
    let why = match closed {
        Some(false) => None,
        Some(true) => Some("slide"),
        None => Some("slide_fault"),
    };
    GateSenses {
        open: why.is_none(),
        why: why.map(Into::into),
        name: false,
    }
}

/// A message on `topic` as the bus gives it, stamped `at`.
fn message(topic: &str, type_name: &str, at: u64, value: serde_json::Value) -> Message {
    Message {
        header: Header {
            topic: topic.into(),
            kind: Kind::Latest,
            enc: pai_bus::JSON.into(),
            type_name: Some(type_name.into()),
            source: "voice".into(),
            boot: "0123456789abcdef".into(),
            seq: 1,
            at_us: at,
            at_unix_ms: UNIX,
            expires_ms: None,
            clock: None,
        },
        payload: serde_json::to_vec(&value).unwrap(),
        gap: 0,
        publisher_restarted: false,
        expired: false,
    }
}

/// `senses` as the gate publishes it, sent at `unix_ms`.
fn sent(senses: &GateSenses, at: u64, unix_ms: u64) -> Message {
    let value = serde_json::to_value(senses).unwrap();
    let mut sent = message(GateSenses::TOPIC, GateSenses::TYPE, at, value);
    sent.header.at_unix_ms = unix_ms;
    sent.header.expires_ms = Some(GateSenses::LASTS.as_millis() as u64);
    sent
}

fn state_message(voice: Voice, at: u64) -> Message {
    message(
        VoiceState::TOPIC,
        VoiceState::TYPE,
        at,
        serde_json::to_value(state(voice)).unwrap(),
    )
}

/// The clocks at `at`.
fn clock_at(at: u64) -> Clock {
    Clock {
        now_us: at,
        now_unix_ms: UNIX + (at - T0) / 1_000,
    }
}

/// A bus of its own, under a short path in `/tmp` (a socket's path is
/// short), with a lease of 300 ms and every publisher finding every
/// subscriber at once. Removed when the test ends.
fn bus() -> (tempfile::TempDir, Bus) {
    bus_that_waits(Duration::from_millis(300))
}

/// The same with a lease of `lease`: for as long nobody is taken for gone, however long a loaded machine stands still.
fn bus_that_waits(lease: Duration) -> (tempfile::TempDir, Bus) {
    let root = tempfile::Builder::new()
        .prefix("wld")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path())
        .unwrap()
        .lease(lease)
        .rescan_every(Duration::ZERO);
    (root, bus)
}

/// Looks, with `meanwhile` done before each look, until the moment now is
/// `done`: at most 2 s, less than [`VOICE_STATE_US`], so it is the bus's
/// word that does it and not a state's age.
#[track_caller]
fn until(
    world: &mut World,
    ears: &mut [(Input, Subscriber)],
    mut meanwhile: impl FnMut(),
    done: impl Fn(&WorldState) -> bool,
) -> WorldState {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut counts = Counts::default();
    loop {
        meanwhile();
        look(world, ears, &mut counts);
        let now = world.snapshot(monotonic_us(), false);
        if done(&now) {
            assert_eq!(counts.unreadable + counts.failing, 0, "{counts:?}");
            return now;
        }
        assert!(Instant::now() < deadline, "never came: {now:?}");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_call_and_an_answer_then_a_follow_up_in_the_window() {
    let mut world = World::new();
    world.faces(&faces(vec![face("f1", true)]), T0);
    world.name_heard("l-1", T0);
    world.voice_state(&state(Voice::Listening), T0);
    world.heard(&heard("what time is it", true, 7), T0 + 2 * S);
    world.voice_state(&state(Voice::Thinking), T0 + 2 * S);
    world.voice_state(&state(Voice::Speaking), T0 + 4 * S);
    let speaking = world.snapshot(T0 + 5 * S, false);
    assert_eq!(speaking.window_left_ms, 20_000, "{speaking:?}");
    assert_eq!(speaking.lamp_last_spoke_ms_ago, Some(0));
    world.judged(&judged(7, true), T0 + 5 * S);
    world.line(&reply("It's ten past three.", 7), T0 + 6 * S);
    world.voice_state(&state(Voice::Listening), T0 + 6 * S);
    // The eyes look again and again: the face is still in view.
    world.faces(&faces(vec![face("f1", true)]), T0 + 9 * S);

    let after = world.snapshot(T0 + 10 * S, false);
    assert!(after.check().is_ok(), "{after:?}");
    assert_eq!(after.people_in_view, 1);
    assert_eq!(after.facing_lamp, 1);
    assert_eq!(after.talking_to, TalkingTo::Lamp);
    assert_eq!(after.lamp_last_spoke_kind, Some(SpokeKind::Answer));
    assert_eq!(after.lamp_last_spoke_ms_ago, Some(4_000));
    assert_eq!(after.window_left_ms, 16_000);
    assert!(after.conversation_open);

    // A follow-up 12 s after the answer ended is inside the window.
    world.heard(&heard("and tomorrow", true, 8), T0 + 18 * S);
    let follow = world.snapshot(T0 + 18 * S, false);
    assert!(follow.someone_talking);
    assert_eq!(follow.window_left_ms, 8_000);

    // 20 s after the lamp's words, with nothing since, the window is shut.
    world.voice_state(&state(Voice::Resting), T0 + 19 * S);
    let shut = world.snapshot(T0 + 27 * S, false);
    assert_eq!(shut.window_left_ms, 0);
    assert!(!shut.conversation_open, "{shut:?}");
}

fn samples(ask: &str, at_us: u64) -> SpeakerPlayed {
    let value: SpeakerPlayed = serde_json::from_value(serde_json::json!({
        "of": ask, "from": 480, "to": 960, "start_us": at_us - 20_000,
        "end_us": at_us, "level": 0.4,
    }))
    .unwrap();
    value.check().unwrap();
    value
}

#[test]
fn sound_without_a_line_neither_opens_nor_extends_the_window() {
    let mut world = World::new();
    world.voice_state(&state(Voice::Resting), T0);
    world.played(&samples("a-1", T0), T0);
    let quiet = world.snapshot(T0 + S, false);
    assert_eq!(
        (quiet.lamp_last_spoke_ms_ago, quiet.window_left_ms),
        (None, 0)
    );
    world.line(&reply("Of course.", 1), T0 + S);
    world.played(&samples("a-2", T0 + 18 * S), T0 + 18 * S);
    let later = world.snapshot(T0 + 22 * S, false);
    assert_eq!(later.lamp_last_spoke_ms_ago, Some(21_000));
    assert_eq!(later.window_left_ms, 0);
    assert!(!later.conversation_open);
}

#[test]
fn a_spoken_ask_counts_in_either_order_and_only_its_own_samples() {
    for words_first in [false, true] {
        let mut world = World::new();
        world.voice_state(&state(Voice::Resting), T0);
        let line = SaidLine {
            withheld: None,
            ask: Some("a-1".into()),
            ..fixed("Dinner is ready.")
        };
        if words_first {
            world.line(&line, T0);
        }
        world.played(&samples("a-1", T0 + S), T0 + S);
        world.played(&samples("a-2", T0 + 2 * S), T0 + 2 * S);
        if !words_first {
            world.line(&line, T0);
        }
        let mut end = samples("a-1", T0 + 3 * S);
        end.from = end.to;
        end.start_us = end.end_us;
        end.ended = Some(pai_msgs::PlayedEnd::Dropped);
        end.check().unwrap();
        world.played(&end, T0 + 3 * S);
        let after = world.snapshot(T0 + 4 * S, false);
        assert_eq!(after.lamp_last_spoke_ms_ago, Some(3_000));
        assert_eq!(after.window_left_ms, 17_000);
        world.voice_gone(T0 + 5 * S);
        world.played(&samples("a-1", T0 + 6 * S), T0 + 6 * S);
        assert_eq!(world.snapshot(T0 + 7 * S, false).window_left_ms, 0);
    }
}

/// "Hey Lam" becomes "Hey Lan" once the line is whole, said to somebody else: the mind called the lamp by
/// its first words and says no in the end, and no talk with the lamp is open by it. The no to another line
/// takes nothing from a call.
#[test]
fn a_call_ends_with_its_own_lines_no_and_with_no_other() {
    let turn = |id: u64, state: &str, at: u64| -> HearingTurn {
        let turn = serde_json::json!({"line": format!("l-{id}"), "state": state, "since_us": at});
        serde_json::from_value(turn).unwrap()
    };
    let early: CallVerdict = serde_json::from_value(serde_json::json!({
        "line": "l-7", "called": {"open": true, "why": "name"}, "waited_ms": 0, "at_us": T0 + S,
        "settled": false, "kind": "start"
    }))
    .unwrap();
    for (no_to, open) in [(7, false), (6, true)] {
        let mut world = World::new();
        world.hearing_turn(&turn(6, "speaking", T0 - 2 * S), T0 - 2 * S);
        world.hearing_turn(&turn(6, "ended", T0 - S), T0 - S);
        world.heard(&heard("and now the news", true, 6), T0 - S);
        world.hearing_turn(&turn(7, "speaking", T0), T0);
        world.verdict(&early, T0 + S);
        assert!(world.snapshot(T0 + S, false).conversation_open);
        world.hearing_turn(&turn(7, "ended", T0 + 2 * S), T0 + 2 * S);
        world.heard(&heard("can you pass me that", true, 7), T0 + 2 * S);
        world.verdict(&judged(no_to, false), T0 + 3 * S);
        let told = world.snapshot(T0 + 4 * S, false).conversation_open;
        assert_eq!(told, open, "a no to line {no_to}");
        // The mind tells its first word of that line again: no new call.
        world.verdict(&early, T0 + 5 * S);
        let told = world.snapshot(T0 + 5 * S, false).conversation_open;
        assert_eq!(told, open, "a no to line {no_to}, told again");
    }
}

/// Something sounded like its name in the middle of what they say to somebody else, and at their next pause the mind has it so: the call ends
/// there, while they talk on. A line of a talk it had already stays one, and so does a call whose line has ended, until it is judged for good.
#[test]
fn a_call_taken_back_while_they_still_speak_ends_there() {
    let turn = |state: &str, at: u64| -> HearingTurn {
        let turn = serde_json::json!({"line": "l-7", "state": state, "since_us": at});
        serde_json::from_value(turn).unwrap()
    };
    let early = |fields: serde_json::Value| -> CallVerdict {
        let mut verdict = serde_json::json!({
            "line": "l-7", "called": {"open": false}, "waited_ms": 0, "at_us": T0 + S, "settled": false
        });
        for (name, value) in fields.as_object().unwrap() {
            verdict[name] = value.clone();
        }
        let verdict: CallVerdict = serde_json::from_value(verdict).unwrap();
        assert!(verdict.check().is_ok(), "{verdict:?}");
        verdict
    };
    let call =
        || early(serde_json::json!({"called": {"open": true, "why": "name"}, "kind": "start"}));
    let no = || early(serde_json::json!({}));
    let seems = || early(serde_json::json!({"seems_for_it": true}));
    let other = || early(serde_json::json!({"line": "l-6"}));
    for (what, talked, back, ended, open) in [
        ("taken back", false, no(), false, false),
        ("it may still be for it", false, seems(), false, true),
        ("another line's", false, other(), false, true),
        ("in a talk it had already", true, no(), false, true),
        ("behind its end", false, no(), true, true),
    ] {
        let mut world = World::new();
        if talked {
            world.voice_state(&state(Voice::Speaking), T0 - 2 * S);
            world.voice_state(&state(Voice::Resting), T0 - S);
        }
        world.hearing_turn(&turn("speaking", T0), T0);
        world.verdict(&call(), T0 + S);
        assert!(world.snapshot(T0 + S, false).conversation_open, "{what}");
        if ended {
            world.hearing_turn(&turn("ended", T0 + 2 * S), T0 + 2 * S);
        }
        world.verdict(&back, T0 + 2 * S);
        // They talk on, for longer than its own words keep a talk open.
        for n in 2..40 {
            let at = T0 + n * S;
            if !ended {
                world.hearing_turn(&turn("speaking", T0), at);
            }
            let told = world.snapshot(at, false).conversation_open;
            assert_eq!(told, open, "{what}, {n} s");
        }
        if !open {
            world.verdict(&call(), T0 + 40 * S);
            let again = world.snapshot(T0 + 40 * S, false).conversation_open;
            assert!(again, "its name in a later piece");
        }
    }
}

/// A head turned roughly this way isn't yet a look at the lamp: their eyes say it where they were
/// read, in both places the moment tells it.
#[test]
fn who_looks_at_the_lamp_goes_by_their_eyes_else_by_their_head() {
    for (facing, looking, looks) in [
        (true, None, true),
        (false, None, false),
        (true, Some(false), false),
        (false, Some(true), true),
    ] {
        let mut world = World::new();
        let one = Face {
            looking,
            ..face("f1", facing)
        };
        world.faces(&faces(vec![one]), T0);
        let view = world.view(T0 + S, false);
        assert_eq!(
            view.state.facing_lamp,
            u8::from(looks),
            "{facing} {looking:?}"
        );
        assert_eq!(view.people[0].facing, looks, "{facing} {looking:?}");
    }
}

#[test]
fn the_words_after_a_reminder_are_not_a_reminder() {
    let mut world = World::new();
    let mut line = SaidLine {
        withheld: None,
        source: LineSource::Reply,
        own: Some(pai_msgs::OwnLine::Reminder),
        ..fixed("Time to drink some water.")
    };
    world.line(&line, T0);
    assert_eq!(
        world.snapshot(T0, false).lamp_last_spoke_kind,
        Some(SpokeKind::Reminder)
    );
    line.own = None;
    world.line(&line, T0 + 1);
    assert_eq!(
        world.snapshot(T0 + 1, false).lamp_last_spoke_kind,
        Some(SpokeKind::Other)
    );
    line.answers = Some("l-1".into());
    world.line(&line, T0 + 2);
    assert_eq!(
        world.snapshot(T0 + 2, false).lamp_last_spoke_kind,
        Some(SpokeKind::Answer)
    );
}

#[test]
fn a_reminder_said_opens_the_window_for_a_reply() {
    let mut world = World::new();
    world.faces(&faces(vec![face("f1", true)]), T0);
    world.voice_state(&state(Voice::Speaking), T0 + S);
    let reminder = SaidLine {
        withheld: None,
        own: Some(pai_msgs::OwnLine::Reminder),
        ..fixed("Time to drink some water.")
    };
    world.line(&reminder, T0 + S);
    world.voice_state(&state(Voice::Resting), T0 + 3 * S);

    let after = world.snapshot(T0 + 5 * S, false);
    assert!(after.check().is_ok(), "{after:?}");
    assert_eq!(after.lamp_last_spoke_kind, Some(SpokeKind::Reminder));
    assert_eq!(after.lamp_last_spoke_ms_ago, Some(2_000));
    // The owner's window after the lamp's own reminders (#9133): a reply
    // needs no "Hey Lamp".
    assert_eq!(after.window_left_ms, 18_000);
    assert!(after.conversation_open);
}

/// "Stop" and "wait" open no answer, and are said to the lamp all the same: with two in view nobody is
/// talking to the other, and two in a minute make no busy room.
#[test]
fn a_stop_or_a_wait_is_said_to_the_lamp() {
    for kind in [pai_msgs::CallKind::Stop, pai_msgs::CallKind::Pause] {
        let mut world = World::new();
        let two = faces(vec![face("f1", false), face("f2", false)]);
        world.faces(&two, T0);
        world.snapshot(T0, false);
        let quiet = T0 + 301 * S;
        assert_eq!(world.snapshot(quiet, false).room, Room::Quiet);
        for (id, at) in [(1, 0), (2, 20)] {
            let at = quiet + at * S;
            world.faces(&two, at);
            world.heard(&heard("stop", true, id), at);
            let stop = pai_msgs::CallVerdict {
                kind: Some(kind),
                ..judged(id, false)
            };
            world.judged(&stop, at + S);
            let now = world.snapshot(at + S, false);
            assert_eq!((now.talking_to, now.room), (TalkingTo::Lamp, Room::Quiet));
        }
    }
}

/// The first reader found no words in a call, the second did (`pai-hear`): its judgment counts.
#[test]
fn a_line_whose_words_only_the_second_reading_found_is_judged() {
    let mut world = World::new();
    let two = faces(vec![face("f1", false), face("f2", false)]);
    world.faces(&two, T0);
    let line = |id: u64, words: Option<&str>, again: ReadAgain| HearingLine {
        words: words.map(str::to_owned),
        again: Some(again),
        ..heard("", true, id)
    };
    world.heard(&line(1, None, ReadAgain::Coming), T0 + S);
    world.heard(
        &line(1, Some("what time is it"), ReadAgain::Better),
        T0 + 2 * S,
    );
    world.judged(&judged(1, true), T0 + 3 * S);
    let now = world.snapshot(T0 + 3 * S, false);
    assert_eq!(now.talking_to, TalkingTo::Lamp);
    // Nobody said a word: what comes of it tells nothing of the room.
    world.heard(&line(2, None, ReadAgain::Coming), T0 + 4 * S);
    world.heard(&line(2, None, ReadAgain::None), T0 + 5 * S);
    world.judged(&judged(2, false), T0 + 6 * S);
    let now = world.snapshot(T0 + 6 * S, false);
    assert_eq!(now.talking_to, TalkingTo::Lamp);
}

#[test]
fn two_people_talking_with_each_other() {
    let mut world = World::new();
    world.faces(&faces(vec![face("f1", false), face("f2", false)]), T0);
    world.heard(&heard("did you eat yet", true, 3), T0 + S);
    world.judged(&judged(3, false), T0 + 2 * S);
    for (id, at) in [(4, 3), (5, 6)] {
        world.heard(&heard("I did", true, id), T0 + at * S);
        world.judged(&judged(id, false), T0 + (at + 1) * S);
    }
    // The eyes keep looking: both still in view.
    world.faces(
        &faces(vec![face("f1", false), face("f2", false)]),
        T0 + 11 * S,
    );
    let held = world.snapshot(T0 + 12 * S, false);
    assert!(held.check().is_ok(), "{held:?}");
    assert_eq!(held.people_in_view, 2);
    assert_eq!(held.facing_lamp, 0);
    assert_eq!(held.voices_recent, 1);
    assert_eq!(held.room, Room::Busy);
    assert_eq!(held.talking_to, TalkingTo::EachOther);

    // A verdict on a line nobody said aloud, a computer's or a typed one, tells nothing of the room.
    world.judged(&judged(9, true), T0 + 12 * S);
    assert_eq!(
        world.snapshot(T0 + 12 * S, false).talking_to,
        TalkingTo::EachOther
    );

    world.heard(&heard("Hey Lamp, hello", true, 6), T0 + 12 * S);
    world.judged(&judged(6, true), T0 + 13 * S);
    assert_eq!(
        world.snapshot(T0 + 14 * S, false).talking_to,
        TalkingTo::Lamp
    );
}

#[test]
fn the_slide_closed_and_then_not_read_is_never_open() {
    let mut world = World::new();
    world.senses(&senses(Some(false)), T0);
    assert_eq!(world.snapshot(T0, false).privacy, SlideState::Open);
    world.senses(&senses(Some(true)), T0 + S);
    assert_eq!(world.snapshot(T0 + S, false).privacy, SlideState::Closed);
    // An older reading, come late, does not undo a newer one.
    world.senses(&senses(Some(false)), T0);
    assert_eq!(world.snapshot(T0 + S, false).privacy, SlideState::Closed);
    world.senses(&senses(None), T0 + 2 * S);
    assert_eq!(
        world.snapshot(T0 + 2 * S, false).privacy,
        SlideState::Unknown
    );
    // An open reading that is no longer fresh is unknown, never open.
    world.senses(&senses(Some(false)), T0 + 3 * S);
    assert_eq!(
        world.snapshot(T0 + 3 * S + SLIDE_US + 1, false).privacy,
        SlideState::Unknown
    );
}

/// The slide is told only from a word of the gate's that still lasts. A mute alone leaves it open, and
/// shut senses that say no reason are refused.
#[test]
fn only_a_fresh_word_of_the_gates_tells_the_slide() {
    let take = |senses: &GateSenses, unix_ms: u64| {
        let mut world = World::new();
        let mut counts = Counts::default();
        let message = sent(senses, T0, unix_ms);
        feed(
            &mut world,
            Input::Senses,
            &message,
            clock_at(T0),
            &mut counts,
        );
        let slide = world.snapshot(T0, false).privacy;
        (slide, (counts.received, counts.refused, counts.late))
    };
    let shut = |why: &str| GateSenses {
        open: false,
        why: Some(why.into()),
        name: false,
    };
    let no_reason = GateSenses {
        open: false,
        why: None,
        name: false,
    };
    let old = UNIX - 10_000;
    for (said, unix_ms, slide, counted) in [
        (senses(Some(false)), UNIX, SlideState::Open, (1, 0, 0)),
        (senses(Some(true)), UNIX, SlideState::Closed, (1, 0, 0)),
        (senses(None), UNIX, SlideState::Unknown, (1, 0, 0)),
        (shut("muted"), UNIX, SlideState::Open, (1, 0, 0)),
        (shut("controls_gone"), UNIX, SlideState::Unknown, (1, 0, 0)),
        (no_reason, UNIX, SlideState::Unknown, (0, 1, 0)),
        (senses(Some(false)), old, SlideState::Unknown, (0, 0, 1)),
    ] {
        assert_eq!(take(&said, unix_ms), (slide, counted), "{said:?}");
    }
}

/// A recognition counts only among the faces in view now (#9161,
/// Reviewer-four), whichever of the two topics comes first.
#[test]
fn a_recognition_counts_only_among_the_faces_in_view() {
    let familiar = HumanFamiliar {
        level: Some(FamiliarLevel::Regular),
    };
    let mut world = World::new();
    // Recognised before any face is in view: nobody known yet.
    world.familiar(&familiar, T0);
    let before = world.snapshot(T0, false);
    assert_eq!((before.people_in_view, before.known_in_view), (0, 0));
    world.faces(&faces(vec![face("f1", true)]), T0 + S / 10);
    assert_eq!(world.snapshot(T0 + S / 10, false).known_in_view, 1);
    // A newer face list with nobody in it: nobody known.
    world.faces(&faces(vec![]), T0 + S);
    let empty = world.snapshot(T0 + S, false);
    assert_eq!((empty.people_in_view, empty.known_in_view), (0, 0));
    // Someone comes into view while that recognition is still fresh: not
    // known until the eyes recognise them.
    world.faces(&faces(vec![face("f2", true)]), T0 + 2 * S);
    assert_eq!(world.snapshot(T0 + 2 * S, false).known_in_view, 0);
    world.familiar(&familiar, T0 + 3 * S);
    let again = world.snapshot(T0 + 3 * S, false);
    assert_eq!((again.people_in_view, again.known_in_view), (1, 1));
    for moment in [before, empty, again] {
        assert!(moment.check().is_ok(), "{moment:?}");
    }
}

/// A voice that says Speaking once and then nothing (#9161, Reviewer-four):
/// three seconds on its state is not known, its words ended when it last
/// said it, and a minute on there is no conversation, no window, and the
/// lamp last spoke a minute ago.
#[test]
fn a_voice_that_stops_while_speaking_does_not_keep_the_window() {
    let mut world = World::new();
    world.voice_state(&state(Voice::Speaking), T0);
    let speaking = world.snapshot(T0 + VOICE_STATE_US, false);
    assert_eq!(
        (speaking.window_left_ms, speaking.lamp_last_spoke_ms_ago),
        (20_000, Some(0))
    );
    let not_said = world.snapshot(T0 + VOICE_STATE_US + 1, false);
    assert_eq!(not_said.lamp_last_spoke_ms_ago, Some(3_000));
    assert_eq!(not_said.window_left_ms, 16_999);
    let minute = world.snapshot(T0 + 60 * S, false);
    assert!(minute.check().is_ok(), "{minute:?}");
    assert!(!minute.conversation_open, "{minute:?}");
    assert_eq!(minute.window_left_ms, 0);
    assert_eq!(minute.lamp_last_spoke_ms_ago, Some(60_000));
}

/// A remark that stands still, as people beside the lamp begin to speak, is no talk with it. An answer that does is one.
/// The 20 s run from the last of its sound either way.
#[test]
fn what_it_holds_back_is_a_talk_only_with_somebody() {
    for remark in [true, false] {
        let mut world = World::new();
        world.voice_state(&state(Voice::Speaking), T0);
        let holds = VoiceState {
            state: Voice::Listening,
            remark,
            holds: true,
        };
        world.voice_state(&holds, T0 + S);
        let soon = world.snapshot(T0 + 3 * S, false);
        assert_eq!(soon.lamp_last_spoke_ms_ago, Some(2_000));
        assert_eq!(soon.window_left_ms, 18_000);
        world.voice_state(&holds, T0 + 30 * S);
        let late = world.snapshot(T0 + 30 * S, false);
        assert_eq!(late.conversation_open, !remark, "{late:?}");
    }
}

#[test]
fn a_voice_gone_or_begun_again_takes_its_line_with_it() {
    for state in [pai_msgs::TurnState::Speaking, pai_msgs::TurnState::Ended] {
        let mut world = World::new();
        let turn = pai_msgs::HearingTurn {
            line: "l-1".into(),
            state,
            since_us: T0,
            request: None,
            words: None,
            began_after: false,
            faint: false,
        };
        world.signals.turn(&turn, T0);
        assert_eq!(world.signals.at(T0, T0).turn, Some(turn));
        world.voice_gone(T0);
        assert_eq!(world.signals.at(T0, T0).turn, None);
    }
}

/// The voice gone (the bus's notice) or begun again (a new publisher's
/// first state, through `feed`): the window it kept goes with it, and the
/// voice begun again opens its own.
#[test]
fn a_voice_gone_or_begun_again_takes_its_window_with_it() {
    let mut world = World::new();
    world.voice_state(&state(Voice::Speaking), T0);
    world.voice_state(&state(Voice::Resting), T0 + S);
    assert_eq!(world.snapshot(T0 + 2 * S, false).window_left_ms, 19_000);
    world.voice_gone(T0 + 2 * S);
    let gone = world.snapshot(T0 + 2 * S, false);
    assert!(!gone.conversation_open, "{gone:?}");
    assert_eq!(
        (gone.window_left_ms, gone.lamp_last_spoke_ms_ago),
        (0, Some(1_000))
    );

    // Begun again: speaking, its window full; then its own words' window.
    let mut counts = Counts::default();
    let mut first = state_message(Voice::Speaking, T0 + 10 * S);
    first.publisher_restarted = true;
    feed(
        &mut world,
        Input::VoiceState,
        &first,
        clock_at(T0 + 10 * S),
        &mut counts,
    );
    let again = world.snapshot(T0 + 10 * S, false);
    assert_eq!(
        (again.window_left_ms, again.lamp_last_spoke_ms_ago),
        (20_000, Some(0))
    );
    let resting = state_message(Voice::Resting, T0 + 12 * S);
    feed(
        &mut world,
        Input::VoiceState,
        &resting,
        clock_at(T0 + 12 * S),
        &mut counts,
    );
    assert_eq!(world.snapshot(T0 + 14 * S, false).window_left_ms, 18_000);

    // Begun again with no notice between: its first state ends the window
    // of the voice before it all the same.
    let mut quick = state_message(Voice::Resting, T0 + 15 * S);
    quick.publisher_restarted = true;
    feed(
        &mut world,
        Input::VoiceState,
        &quick,
        clock_at(T0 + 15 * S),
        &mut counts,
    );
    let quick = world.snapshot(T0 + 15 * S, false);
    assert!(!quick.conversation_open, "{quick:?}");
    assert_eq!(counts.received, 3);
}

/// Through a real bus and `look` (#9161): a voice/state publisher says
/// Speaking and stops. The bus's notice ends the speaking and the window,
/// well before the state's own age would; the same voice begun again
/// speaks anew.
#[test]
fn a_voice_publisher_that_stops_and_restarts_on_the_bus() {
    let (_root, bus) = bus();
    let mut ears = vec![(
        Input::VoiceState,
        bus.subscribe_typed(VoiceState::TOPIC, "world", VoiceState::TYPE)
            .unwrap(),
    )];
    let mut world = World::new();
    let declaration = VoiceState::declaration();
    let mut voice = bus
        .publisher_declared(VoiceState::TOPIC, &declaration, "voice")
        .unwrap();
    voice
        .publish_json(monotonic_us(), &state(Voice::Speaking))
        .unwrap();
    until(
        &mut world,
        &mut ears,
        || voice.alive().unwrap(),
        |now| now.window_left_ms == 20_000 && now.lamp_last_spoke_ms_ago == Some(0),
    );

    drop(voice);
    let stopped = until(&mut world, &mut ears, || {}, |now| !now.conversation_open);
    assert_eq!(stopped.window_left_ms, 0);
    assert!(
        stopped
            .lamp_last_spoke_ms_ago
            .is_some_and(|ago| ago > 0 && ago < 3_000),
        "{stopped:?}"
    );

    let mut again = bus
        .publisher_declared(VoiceState::TOPIC, &declaration, "voice")
        .unwrap();
    again
        .publish_json(monotonic_us(), &state(Voice::Speaking))
        .unwrap();
    until(
        &mut world,
        &mut ears,
        || again.alive().unwrap(),
        |now| now.window_left_ms == 20_000 && now.lamp_last_spoke_ms_ago == Some(0),
    );
}

/// The voice's mute and presence run out as their topics say theirs do.
#[test]
fn the_mute_and_presence_run_out_by_their_age() {
    let mut world = World::new();
    world.mute(
        &VoiceMute {
            muted: true,
            reason: None,
            muted_by: None,
            control: false,
            hears_name: false,
        },
        T0,
    );
    assert!(world.snapshot(T0 + MUTE_US, false).muted);
    assert!(!world.snapshot(T0 + MUTE_US + 1, false).muted);
    assert_eq!(Some(MUTE_US / 1_000), VoiceMute::declaration().lifespan_ms);
    assert_eq!(
        Some(PRESENCE_US / 1_000),
        u64::try_from(RoomPresence::LASTS.as_millis()).ok()
    );
    assert_eq!(
        VoiceState::declaration().period_ms.map(|period| 3 * period),
        Some(VOICE_STATE_US / 1_000)
    );
}

#[test]
fn a_snapshot_goes_on_change_and_once_a_second() {
    let mut world = World::new();
    let mut cadence = Cadence::default();
    let first = cadence.take(world.snapshot(T0, false), T0);
    assert_eq!(first.map(|state| state.seq), Some(1));
    // Nothing changed, 0.5 s on: nothing said.
    assert!(
        cadence
            .take(world.snapshot(T0 + S / 2, false), T0 + S / 2)
            .is_none()
    );
    // A face comes into view: said at once.
    world.faces(&faces(vec![face("f1", true)]), T0 + S / 2 + 1);
    let changed = cadence.take(world.snapshot(T0 + S / 2 + 1, false), T0 + S / 2 + 1);
    assert_eq!(
        changed.map(|state| (state.seq, state.people_in_view)),
        Some((2, 1))
    );
    // Nothing changed for a second: the heartbeat.
    let beat = cadence.take(world.snapshot(T0 + 2 * S, false), T0 + 2 * S);
    assert_eq!(beat.map(|state| state.seq), Some(3));
}

/// A line of a talk that has ended keeps it open until it is judged. The hearing or the mind that owes
/// it that may begin again first, faster than the bus says anybody is gone: the new one never says it,
/// and the talk is over all the same, though nobody speaks again.
#[test]
fn a_talk_is_over_when_the_program_that_owes_its_last_line_begins_again() {
    // Nobody is gone by the bus in it. With 300 ms the mind was, once 300 ms lay between its word and the look: seen twice on a loaded Mac (31 December).
    let (_root, bus) = bus_that_waits(Duration::from_secs(60));
    let talk = serde_json::json!({"at_us": 1, "answers": null, "at_it": false});
    for hears_again in [true, false] {
        let mut ears = [Input::HearingTurn, Input::HearingLine, Input::Talk].map(|input| {
            (
                input,
                bus.subscribe(input.topic_and_type().0, "test").unwrap(),
            )
        });
        let hearing = || {
            bus.publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "hear")
                .unwrap()
        };
        let mind = || {
            let mut mind = bus
                .publisher_declared(TalkState::TOPIC, &TalkState::declaration(), "mind")
                .unwrap();
            mind.publish_json(monotonic_us(), &talk).unwrap();
            mind
        };
        let (mut hears, mut thinks) = (hearing(), mind());
        let mut lines = bus
            .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "hear")
            .unwrap();
        // Called 16 s ago, and the line begun then ends only now: past the call's own 15 s.
        let mut world = World::new();
        // The mind that is there first: the test before left another's word on the topic.
        let mut counts = Counts::default();
        let started = Instant::now();
        while counts.received == 0 || started.elapsed() < Duration::from_millis(50) {
            assert!(started.elapsed() < Duration::from_secs(2), "no mind heard");
            thinks.alive().unwrap();
            look(&mut world, &mut ears, &mut counts);
        }
        let (now, line) = (monotonic_us(), format!("l-{hears_again}"));
        world.name_heard("l-1", now - 16 * S);
        let turn = |state: &str, at: u64| -> HearingTurn {
            serde_json::from_value(
                serde_json::json!({"line": line, "state": state, "since_us": at}),
            )
            .unwrap()
        };
        world.hearing_turn(&turn("speaking", now - 10 * S), now - 10 * S);
        // Said until it is heard: a publisher finds a new subscriber only after a moment.
        let mut ends = || {
            hears.publish_json(now, &turn("ended", now)).unwrap();
            thinks.alive().unwrap();
        };
        until(&mut world, &mut ears, &mut ends, |now| {
            now.conversation_open
        });
        let mut both = || {
            hears.alive().unwrap();
            thinks.alive().unwrap();
        };
        if hears_again {
            drop(hears);
            let mut again = hearing();
            let alive = || again.alive().unwrap();
            until(&mut world, &mut ears, alive, |now| !now.conversation_open);
            continue;
        }
        // Its words are there, and wait for the mind: another hearing is nothing to them.
        let words = serde_json::json!({"line": line, "final": true, "called": {"open": false},
            "start_us": 1, "words": "and then"});
        let mut says = || {
            lines.publish_json(now, &words).unwrap();
            both();
        };
        until(&mut world, &mut ears, &mut says, |now| {
            now.voices_recent == 1
        });
        drop(hears);
        let mut again = hearing();
        for _ in 0..100 {
            let alive = || {
                again.alive().unwrap();
                thinks.alive().unwrap();
            };
            until(&mut world, &mut ears, alive, |now| now.conversation_open);
            thread::sleep(Duration::from_millis(5));
        }
        drop(thinks);
        let mut thinks_again = mind();
        let alive = || thinks_again.alive().unwrap();
        until(&mut world, &mut ears, alive, |now| !now.conversation_open);
    }
}

/// No input's words reach the snapshot: every heard, said and spoken line
/// carries a canary, and none of it is in what pai-world would publish.
#[test]
fn no_words_of_any_line_reach_the_snapshot() {
    const CANARY: &str = "zebra-canary-words";
    let mut world = World::new();
    world.heard(&heard(CANARY, false, 1), T0);
    world.heard(&heard(CANARY, true, 1), T0 + S);
    world.line(&reply(CANARY, 1), T0 + 3 * S);
    world.line(&fixed(CANARY), T0 + 4 * S);
    world.faces(&faces(vec![face(CANARY, true)]), T0 + 4 * S);
    let snapshot = world.snapshot(T0 + 5 * S, false);
    let json = serde_json::to_string(&snapshot).unwrap();
    assert!(!json.contains(CANARY), "{json}");
    assert!(!json.contains("zebra"), "{json}");
}

/// A person who turns away for a moment has not left: a call they answered
/// stays theirs while `room/presence` is held (`pai_msgs::HeldPresence`),
/// though the eyes now say nobody 3.5 or 5 s after the last evidence once
/// they see the room empty. Only 20 s of nobody is a leaving (#11135's review).
#[test]
fn a_turn_away_is_no_leaving_for_the_call_it_answered() {
    let presence = |someone: bool, nobody_s: u32| RoomPresence {
        someone,
        someone_now: Some(someone),
        nobody_s,
        seen_empty: false,
        by: someone.then_some(pai_msgs::SeenBy::Face),
    };
    let mut world = World::new();
    // Seen saying it: whoever isn't stays by their voice.
    let seen = HearingLine {
        face: Some("f1".into()),
        ..heard("hello", true, 1)
    };
    world.heard(&seen, T0);
    world.judged(&judged(1, true), T0);
    world.presence(&presence(true, 0), T0);
    world.presence(&presence(true, 0), T0 + S);
    // The room seen empty: the eyes say nobody 3.5 or 5 s after the last
    // evidence (5 s here), each second after it.
    for k in 0..=11 {
        world.presence(&presence(false, 5 + k), T0 + (2 + u64::from(k)) * S);
    }
    // Nobody 16 s by the eyes' count, past the call's 15 s carry, but less
    // than 20: held, not a leaving.
    assert_eq!(world.presence, Some((T0 + 13 * S, None)));
    assert_eq!(
        world.snapshot(T0 + 13 * S, false).talking_to,
        TalkingTo::Lamp
    );
    // 20 s of nobody: a leaving, counted from the last evidence.
    for k in 12..=15 {
        world.presence(&presence(false, 5 + k), T0 + (2 + u64::from(k)) * S);
    }
    assert_eq!(world.presence, Some((T0 + 17 * S, Some(T0 - 3 * S))));
    assert_eq!(
        world.snapshot(T0 + 17 * S, false).talking_to,
        TalkingTo::Unknown
    );
}

#[test]
fn a_private_read_is_a_spoken_turn_with_the_skill_but_no_account_words() {
    for words_first in [true, false] {
        let mut world = World::new();
        world.voice_state(&state(Voice::Resting), T0);
        let line = SaidLine {
            withheld: None,
            ask: Some("a-1".into()),
            private_read: true,
            app: Some("morning-mail".into()),
            by: LineBy::Skill,
            ..fixed("")
        };
        if words_first {
            world.line(&line, T0);
        }
        world.played(&samples("a-1", T0 + S), T0 + S);
        if !words_first {
            world.line(&line, T0);
        }
        let after = world.snapshot(T0 + 4 * S, false);
        assert_eq!(after.window_left_ms, 17_000);
        let events = world.grown.happened.told();
        let mut said = events
            .entries
            .iter()
            .filter_map(|entry| entry.said.as_ref());
        let read = said.next().unwrap();
        assert_eq!(read.app.as_deref(), Some("morning-mail"));
        assert!(read.text.is_empty());
        assert_eq!(
            read.withheld,
            Some(pai_msgs::memory_record::Withheld::PrivateRead)
        );
        events.check().unwrap();
        assert!(said.next().is_none());
    }
}

#[test]
fn an_empty_sound_is_not_a_private_read() {
    let mut world = World::new();
    world.line(
        &SaidLine {
            withheld: None,
            ask: Some("a-2".into()),
            app: Some("chime".into()),
            by: LineBy::Skill,
            ..fixed("")
        },
        T0,
    );
    assert!(
        world
            .grown
            .happened
            .told()
            .entries
            .iter()
            .all(|entry| entry.said.is_none())
    );
}

/// A false call stands for a moment, and somebody goes on talking: the next line begins while it stands. As the call is found to be none, that
/// line is of no talk either. It stays one where the call was one, where a talk was open before, where the lamp has spoken since, and where its
/// own name is in it.
#[test]
fn what_began_in_a_false_call_falls_with_it() {
    let turn = |line: &str, state: &str, at: u64| -> HearingTurn {
        let turn = serde_json::json!({"line": line, "state": state, "since_us": at});
        serde_json::from_value(turn).unwrap()
    };
    let verdict = |line: &str, open: bool, settled: bool| -> CallVerdict {
        let mut verdict = serde_json::json!({
            "line": line, "called": {"open": open}, "waited_ms": 0, "at_us": T0 + S, "settled": settled
        });
        if open {
            verdict["called"]["why"] = "name".into();
            verdict["kind"] = "start".into();
        }
        let verdict: CallVerdict = serde_json::from_value(verdict).unwrap();
        assert!(verdict.check().is_ok(), "{verdict:?}");
        verdict
    };
    for (what, before, spoke, own_name, called, open) in [
        ("a false call", false, false, false, false, false),
        ("a call", false, false, false, true, true),
        ("a talk was open", true, false, false, false, true),
        ("the lamp has spoken", false, true, false, false, true),
        ("its own name", false, false, true, false, true),
    ] {
        let mut world = World::new();
        if before {
            world.voice_state(&state(Voice::Thinking), T0 - S);
        }
        world.hearing_turn(&turn("l-1", "speaking", T0), T0);
        world.verdict(&verdict("l-1", true, false), T0 + S);
        if spoke {
            world.voice_state(&state(Voice::Speaking), T0 + S);
        }
        world.hearing_turn(&turn("l-1", "ended", T0 + 2 * S), T0 + 2 * S);
        world.hearing_turn(&turn("l-2", "speaking", T0 + 2 * S), T0 + 2 * S);
        if before || spoke {
            world.voice_state(&state(Voice::Resting), T0 + 2 * S);
        }
        if own_name {
            world.verdict(&verdict("l-2", true, false), T0 + 2 * S);
        }
        world.verdict(&verdict("l-1", called, true), T0 + 3 * S);
        for n in 3..40 {
            let at = T0 + n * S;
            world.hearing_turn(&turn("l-2", "speaking", T0 + 2 * S), at);
            let told = world.snapshot(at, false).conversation_open;
            assert_eq!(told, open, "{what}, {n} s");
        }
    }
}

/// The same in the orders a room full of people and four programs give it: the voice says that it listens to that call before the verdict is
/// read, or thinks of an answer meanwhile; it is taken back at a pause and called again; a second false call comes while the first one stands;
/// and it is settled as a call and taken back by the line's second reading.
#[test]
fn a_false_call_leaves_no_talk_behind_in_any_order() {
    let turn = |line: &str, state: &str| -> HearingTurn {
        let turn = serde_json::json!({"line": line, "state": state, "since_us": T0});
        serde_json::from_value(turn).unwrap()
    };
    let verdict = |line: &str, open: bool, settled: bool, again: bool| -> CallVerdict {
        let mut verdict = serde_json::json!({
            "line": line, "called": {"open": open}, "waited_ms": 0, "at_us": T0 + S, "settled": settled
        });
        if open {
            verdict["called"]["why"] = "name".into();
            verdict["kind"] = "start".into();
        }
        if again {
            verdict["again"] = "had".into();
        }
        let verdict: CallVerdict = serde_json::from_value(verdict).unwrap();
        assert!(verdict.check().is_ok(), "{verdict:?}");
        verdict
    };
    let call = |line: &str| verdict(line, true, false, false);
    let no = |line: &str| verdict(line, false, true, false);
    for what in ["listens first", "thinks", "again", "two", "second reading"] {
        let mut world = World::new();
        world.hearing_turn(&turn("l-1", "speaking"), T0);
        if what == "listens first" {
            world.voice_state(&state(Voice::Listening), T0 + S);
        }
        world.verdict(&call("l-1"), T0 + S);
        if what == "again" {
            world.voice_state(&state(Voice::Listening), T0 + S);
            world.verdict(&verdict("l-1", false, false, false), T0 + S + S / 4);
            world.verdict(&call("l-1"), T0 + S + S / 2);
        }
        world.hearing_turn(&turn("l-1", "ended"), T0 + 2 * S);
        if what == "thinks" {
            world.voice_state(&state(Voice::Thinking), T0 + 2 * S);
        }
        world.hearing_turn(&turn("l-2", "speaking"), T0 + 2 * S);
        if matches!(what, "two" | "thinks") {
            world.verdict(&call("l-2"), T0 + 2 * S);
            world.verdict(&no("l-1"), T0 + 2 * S + S / 4);
            world.hearing_turn(&turn("l-2", "ended"), T0 + 2 * S + S / 2);
            world.hearing_turn(&turn("l-3", "speaking"), T0 + 2 * S + S / 2);
            world.verdict(&no("l-2"), T0 + 3 * S);
        } else if what == "second reading" {
            world.verdict(&verdict("l-1", true, true, false), T0 + 2 * S + S / 4);
            world.verdict(&verdict("l-1", false, true, true), T0 + 3 * S);
        } else {
            world.verdict(&no("l-1"), T0 + 3 * S);
        }
        world.voice_state(&state(Voice::Resting), T0 + 3 * S);
        let last = if matches!(what, "two" | "thinks") {
            "l-3"
        } else {
            "l-2"
        };
        for n in 3..40 {
            let at = T0 + n * S;
            world.hearing_turn(&turn(last, "speaking"), at);
            assert!(
                !world.snapshot(at, false).conversation_open,
                "{what}, {n} s"
            );
        }
    }
}

/// Something sounded like its name and no word was said: the lamp has looked up, and no talk is open by it.
#[test]
fn a_false_call_without_a_word_leaves_no_talk_open() {
    let mut world = World::new();
    let turn = |state: &str| -> HearingTurn {
        let turn = serde_json::json!({"line": "l-1", "state": state, "since_us": T0});
        serde_json::from_value(turn).unwrap()
    };
    let verdict = |fields: serde_json::Value| -> CallVerdict {
        let mut verdict = serde_json::json!({"line": "l-1", "waited_ms": 0, "at_us": T0 + S});
        for (name, value) in fields.as_object().unwrap() {
            verdict[name] = value.clone();
        }
        serde_json::from_value(verdict).unwrap()
    };
    world.hearing_turn(&turn("speaking"), T0);
    let call = serde_json::json!({"called": {"open": true, "why": "name"}, "kind": "start"});
    world.verdict(&verdict(call), T0 + S);
    assert!(world.snapshot(T0 + S, false).conversation_open);
    world.hearing_turn(&turn("ended"), T0 + 2 * S);
    let no = serde_json::json!({"called": {"open": false}, "settled": true});
    world.verdict(&verdict(no), T0 + 3 * S);
    assert!(!world.snapshot(T0 + 3 * S, false).conversation_open);
}

/// Whoever was at the lamp has gone, and people talk near it. A call that is taken back is no sign of somebody there, however often one comes: they
/// have left as if there had been none. One that holds is, and a hand is beside it.
#[test]
fn a_call_taken_back_keeps_nobody_at_the_lamp() {
    let verdict = |line: &str, open: bool, settled: bool, again: bool| -> CallVerdict {
        let mut verdict = serde_json::json!({
            "line": line, "called": {"open": open}, "waited_ms": 0, "at_us": T0, "settled": settled
        });
        if open {
            verdict["called"]["why"] = "name".into();
            verdict["kind"] = "start".into();
        }
        if again {
            verdict["again"] = "had".into();
        }
        let verdict: CallVerdict = serde_json::from_value(verdict).unwrap();
        assert!(verdict.check().is_ok(), "{verdict:?}");
        verdict
    };
    // How each of three calls ends 2 s after it, if it does; whether a hand is on the lamp at 50 s; and when nobody is there any more: 20 s are held,
    // and the stay goes on for a minute.
    for (what, end, hand, gone) in [
        ("no call", None, false, 80..=81),
        (
            "taken back early",
            Some(vec![(false, false, false)]),
            false,
            80..=81,
        ),
        (
            "settled as none",
            Some(vec![(false, true, false)]),
            false,
            80..=81,
        ),
        (
            "taken back by its second reading",
            Some(vec![(true, true, false), (false, true, true)]),
            false,
            80..=81,
        ),
        (
            "it was one",
            Some(vec![(true, true, false)]),
            false,
            130..=131,
        ),
        (
            "taken back, and a hand beside it",
            Some(vec![(false, false, false)]),
            true,
            130..=131,
        ),
    ] {
        let mut world = World::new();
        let mut left = None;
        for s in 0..300u32 {
            let at = T0 + u64::from(s) * S;
            let presence = RoomPresence {
                someone: s < 20,
                someone_now: None,
                nobody_s: s,
                seen_empty: false,
                by: None,
            };
            world.presence(&presence, at);
            for (n, begins) in [30, 70, 130].into_iter().enumerate() {
                let line = format!("l-{n}");
                let told = |state: &str| -> HearingTurn {
                    let turn = serde_json::json!({"line": line, "state": state, "since_us": at});
                    serde_json::from_value(turn).unwrap()
                };
                if end.is_some() && s == begins {
                    world.hearing_turn(&told("speaking"), at);
                    world.verdict(&verdict(&line, true, false, false), at);
                }
                if let Some(end) = end.as_ref().filter(|_| s == begins + 2) {
                    if end[0].1 {
                        world.hearing_turn(&told("ended"), at);
                    }
                    for (open, settled, again) in end {
                        world.verdict(&verdict(&line, *open, *settled, *again), at);
                    }
                }
            }
            if hand && s == 50 {
                world.somebody_felt(at);
                world.grown.shown(at);
            }
            let here = world.view(at, false).here.is_some_and(|here| here.someone);
            if s >= 20 && !here {
                left = left.or(Some(s));
            }
        }
        let left = left.expect(what);
        assert!(gone.contains(&left), "{what}: gone at {left} s");
    }
}

/// A line is said, then "forget that", this program begins anew, and only then the line's better words come: they are of a line that was forgotten, and
/// nobody here can know it by its name. With its first words before them they are that line's.
#[test]
fn a_second_reading_alone_is_no_line() {
    use pai_msgs::ReadAgain;
    let words = |world: &mut World| -> Vec<Option<String>> {
        let list = world.happened();
        let heard = list.entries.iter().filter_map(|told| told.heard.as_ref());
        heard.map(|heard| heard.words.clone()).collect()
    };
    let again = |again| {
        let mut line = heard("what is the time", true, 7);
        line.again = Some(again);
        line
    };
    let mut world = World::new();
    for how in [ReadAgain::Better, ReadAgain::None, ReadAgain::NotRead] {
        world.line_over(&again(how), T0 + S);
        assert_eq!(words(&mut world), [], "{how:?}");
    }
    let first = heard("what is a dime", true, 7);
    world.line_over(&first, T0 + 2 * S);
    world.line_over(&again(ReadAgain::Better), T0 + 3 * S);
    assert_eq!(words(&mut world), [Some("what is the time".to_owned())]);
}

/// What was said while this program was gone comes later, and stands in the list as if it had come then: a line of theirs, the lamp's own words and the end of an
/// act. Told again to the next one, or read by the one before and taken over from it, it stands there once.
#[test]
fn what_was_said_while_it_was_gone_is_in_the_list_as_of_then() {
    use pai_msgs::{ActProgress, Missed, RobotOutcome, WorldEventKind as Kind};
    let end: RobotOutcome = serde_json::from_value(
        serde_json::json!({"ask": "s-1", "who": "body", "what": "bob",
        "outcome": "did", "at_us": T0 + 3 * S, "took_ms": 900}),
    )
    .unwrap();
    let mut words = reply("It is noon.", 1);
    (words.request, words.ask) = (None, Some("a-1".to_owned()));
    let better = serde_json::json!({"line": "l-7", "final": true, "called": {"open": false},
        "start_us": T0, "words": "what time is it now", "opened": "person", "again": "better"});
    let said = [
        (
            HearingLine::TOPIC,
            T0 + S,
            serde_json::to_value(heard("what time is it", true, 7)),
        ),
        (HearingLine::TOPIC, T0 + S + 1, Ok(better)),
        (SaidLine::TOPIC, T0 + 2 * S, serde_json::to_value(words)),
        (
            ActProgress::TOPIC,
            T0 + 3 * S,
            serde_json::to_value(ActProgress::of(&end).unwrap()),
        ),
    ];
    let find = serde_json::json!({"at_us": T0 + S / 2, "since_us": T0, "what": "gone, the red cup", "thing": true});
    let said = said
        .into_iter()
        .chain([(LookFound::TOPIC, T0 + 4 * S, Ok(find))])
        .collect::<Vec<_>>();
    let mut world = World::new();
    let clock = Clock {
        now_us: T0 + 9 * S,
        now_unix_ms: UNIX,
    };
    for again in [false, true] {
        for (topic, at_us, body) in &said {
            let missed = Missed {
                boot: Some("ear-1".to_owned()),
                topic: (*topic).to_owned(),
                at_us: *at_us,
                body: body.as_ref().unwrap().clone(),
            };
            let missed = serde_json::to_value(missed).unwrap();
            let missed = message(Missed::TOPIC, Missed::TYPE, T0 + 9 * S, missed);
            let mut counts = Counts::default();
            feed(&mut world, Input::Missed, &missed, clock, &mut counts);
            assert_eq!(counts.received, 1, "{topic}");
        }
        let list = world.happened();
        let told: Vec<_> = (list.entries.iter())
            .map(|told| {
                (
                    told.kind,
                    told.r#ref.as_deref().unwrap_or_default(),
                    told.at_us,
                )
            })
            .collect();
        let wanted = [
            (Kind::Found, "", T0 + S / 2),
            (Kind::Heard, "l-7", T0 + S),
            (Kind::Said, "a-1", T0 + 2 * S),
            (Kind::Outcome, "s-1", T0 + 3 * S),
        ];
        let heard: Vec<_> = (told.iter())
            .filter(|told| told.0 != Kind::PutRight)
            .copied()
            .collect();
        assert_eq!(heard, wanted, "told again: {again}");
        let words = list.entries[1].heard.as_ref().unwrap().words.as_deref();
        assert_eq!(words, Some("what time is it now"), "the better ones");
        // Both readings are steps of the hearing's too, held from when they were told of.
        let steps = world.steps.at(clock.now_us).lines;
        let of_it: Vec<_> = (steps.iter())
            .map(|step| (step.at_us, &*step.boot))
            .collect();
        assert_eq!(of_it, [(T0 + S, "ear-1"), (T0 + S + 1, "ear-1")], "{again}");
    }
}

/// A sign-in's code said while this program was gone stands in the list withheld, in whichever order it is told of it.
#[test]
fn what_is_missed_stays_withheld() {
    use pai_msgs::{MindDecision, Missed, memory_record::Withheld};
    let line = |ask: &str, withheld| {
        let mut line = reply("The code is 4 4 1.", 1);
        (line.request, line.ask, line.withheld) = (None, Some(ask.to_owned()), withheld);
        serde_json::to_value(line).unwrap()
    };
    let decision = serde_json::json!({"id": "d-1", "cause": "line", "cause_id": "l-1", "acts": [], "said": true,
        "says": ["by-the-mind"], "withheld": "sign_in"});
    let mut told = [
        (
            SaidLine::TOPIC,
            T0 + 4 * S,
            line("by-itself", Some(Withheld::SignIn)),
        ),
        (SaidLine::TOPIC, T0 + 4 * S, line("by-the-mind", None)),
        (MindDecision::TOPIC, T0 + 3 * S, decision),
    ];
    let clock = Clock {
        now_us: T0 + 9 * S,
        now_unix_ms: UNIX,
    };
    for turned in [false, true] {
        let mut world = World::new();
        for (topic, at_us, body) in &told {
            let missed = Missed {
                boot: Some("ear-1".to_owned()),
                topic: (*topic).to_owned(),
                at_us: *at_us,
                body: body.clone(),
            };
            let missed = serde_json::to_value(missed).unwrap();
            let missed = message(Missed::TOPIC, Missed::TYPE, T0 + 9 * S, missed);
            feed(
                &mut world,
                Input::Missed,
                &missed,
                clock,
                &mut Counts::default(),
            );
        }
        let mut said: Vec<_> = (world.happened().entries.iter())
            .filter_map(|told| Some((told.r#ref.clone()?, told.said.as_ref()?.withheld)))
            .collect();
        said.sort_by(|a, b| a.0.cmp(&b.0));
        let sign_in = Some(Withheld::SignIn);
        let wanted = [
            ("by-itself".to_owned(), sign_in),
            ("by-the-mind".to_owned(), sign_in),
        ];
        assert_eq!(said, wanted, "the other way round: {turned}");
        told.reverse();
    }
}

/// The list says of a line that a second reading is on its way. That none comes falls into the gap, with the very same words: it is told all the same.
#[test]
fn how_a_second_reading_ended_is_not_missed() {
    use pai_msgs::{Missed, ReadAgain};
    let line = |again: ReadAgain| {
        let mut line = heard("what time is it", true, 7);
        line.again = Some(again);
        line
    };
    let mut world = World::new();
    world.line_over(&line(ReadAgain::Coming), T0 + S);
    let body = serde_json::json!({"topic": HearingLine::TOPIC, "at_us": T0 + 2 * S, "body": line(ReadAgain::NotRead)});
    let missed = message(Missed::TOPIC, Missed::TYPE, T0 + 3 * S, body);
    let clock = Clock {
        now_us: T0 + 9 * S,
        now_unix_ms: UNIX,
    };
    feed(
        &mut world,
        Input::Missed,
        &missed,
        clock,
        &mut Counts::default(),
    );
    let list = world.happened();
    let heard: Vec<_> = (list.entries.iter())
        .filter_map(|told| told.heard.as_ref())
        .collect();
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].again, Some(ReadAgain::NotRead));
}

/// Two calls, and the first one's verdict is told only behind the second's, as it fell into the gap: the second stays the newest, and both lines are judged.
#[test]
fn a_verdict_told_late_does_not_take_the_newest_ones_place() {
    use pai_msgs::Missed;
    let verdict = |line: &str, at_us: u64| {
        serde_json::json!({"line": line, "called": {"open": true, "why": "name"}, "settled": true,
            "waited_ms": 40, "at_us": at_us, "kind": "start"})
    };
    let clock = Clock {
        now_us: T0 + 9 * S,
        now_unix_ms: UNIX,
    };
    let mut world = World::new();
    let mut hears = |input, topic, kind, at_us, body| {
        let message = message(topic, kind, at_us, body);
        feed(&mut world, input, &message, clock, &mut Counts::default());
        let view = world.view(clock.now_us, false);
        let newest = view.signals.unwrap().verdict.unwrap();
        (newest.line, view.heard.unwrap().called_ms_ago)
    };
    let live = verdict("l-2", T0 + 5 * S);
    hears(
        Input::Verdict,
        CallVerdict::TOPIC,
        CallVerdict::TYPE,
        T0 + 5 * S,
        live,
    );
    let late = serde_json::json!({"topic": CallVerdict::TOPIC, "at_us": T0 + 2 * S, "body": verdict("l-1", T0 + 2 * S)});
    let newest = hears(Input::Missed, Missed::TOPIC, Missed::TYPE, T0 + 6 * S, late);
    assert_eq!(newest, ("l-2".to_owned(), Some(4_000)));
}
