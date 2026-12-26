use super::*;
use pai_msgs::ClockStamp;

const MS: u64 = 1_000;
const S: u64 = 1_000_000;

fn activity(request: u64, speaking: bool, at_us: u64) -> PersonActivity {
    PersonActivity {
        stamp: ClockStamp {
            clock_id: "boot".into(),
            at_us,
            sequence: at_us,
        },
        session_id: "voice-1".into(),
        turn: 1,
        request,
        speaking,
    }
}

/// Steps the bridge each 50 ms, as pai-world's loop does at most, from
/// `from` to `to`, giving `each` its moment first.
fn run(hearing: &mut Hearing, from: u64, to: u64, mut each: impl FnMut(&mut Hearing, u64)) {
    let mut now = from;
    while now <= to {
        each(hearing, now);
        hearing.tick(now);
        now += 50 * MS;
    }
}

fn states(turns: &[HearingTurn]) -> Vec<(TurnState, u64)> {
    let mut said: Vec<(TurnState, u64)> = Vec::new();
    for turn in turns {
        if said.last() != Some(&(turn.state, turn.since_us)) {
            said.push((turn.state, turn.since_us));
        }
    }
    said
}

#[test]
fn a_line_is_speaking_pausing_resumed_and_ended_said_each_100_ms_and_once_as_it_ends() {
    let mut hearing = Hearing::new("0123456789abcdefXYZ");
    // Speech from 1 s, a pause at 1.5 s, speech again at 2 s, quiet at
    // 2.4 s, and the voice goes to thinking at 2.6 s.
    run(&mut hearing, S, 2_600 * MS, |h, now| {
        let speaking = now < 1_500 * MS || (2 * S..2_400 * MS).contains(&now);
        h.activity(&activity(7, speaking, now), now);
        if now == 2_600 * MS {
            h.voice_state(
                &VoiceState {
                    state: Voice::Thinking,
                },
                now,
            );
        }
    });
    let (turns, lines) = hearing.take();
    assert_eq!(
        states(&turns),
        [
            (TurnState::Speaking, S),
            (TurnState::Pausing, 1_500 * MS),
            (TurnState::Resumed, 2 * S),
            (TurnState::Pausing, 2_400 * MS),
            (TurnState::Ended, 2_600 * MS),
        ]
    );
    assert_eq!(
        turns.iter().filter(|t| t.state == TurnState::Ended).count(),
        1,
        "ended once"
    );
    // Said every 100 ms at most while open: 1.6 s of line, about 17 turns.
    assert!((15..=19).contains(&turns.len()), "{}", turns.len());
    assert!(
        turns
            .iter()
            .all(|t| t.line == "0123456789abcdef-line-1" && t.check().is_ok())
    );
    assert!(
        turns.iter().all(|t| t.request == Some(7)),
        "the voice's number"
    );
    // The line as it opened: not final, nothing called it yet.
    assert_eq!(lines.len(), 1);
    assert!(!lines[0].r#final && !lines[0].called.open && lines[0].start_us == S);
    // Its words, whole: said final at once, with them, and no judgment.
    hearing.words(7, "what time is it?", 2_700 * MS);
    let (_, lines) = hearing.take();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].r#final);
    assert_eq!(lines[0].called, not_called());
    assert_eq!(lines[0].words.as_deref(), Some("what time is it?"));
    assert!(lines[0].check().is_ok());
}

/// Contract 0.78: the ended turn says whether the line had words, never which. The voice leaves
/// listening before the words are back, so it is said again, the same but for that.
#[test]
fn the_ended_turn_says_whether_the_line_had_words_once_they_are_heard_whole() {
    let ended = |h: &mut Hearing| -> Vec<(String, u64, Option<bool>)> {
        let turns = h.take().0;
        assert!(turns.iter().all(|t| t.check().is_ok()));
        let ended = turns.into_iter().filter(|t| t.state == TurnState::Ended);
        ended.map(|t| (t.line, t.since_us, t.words)).collect()
    };
    let thinking = VoiceState {
        state: Voice::Thinking,
    };
    let line = |n| format!("t-line-{n}");
    let mut h = Hearing::new("t");
    // Ended at 2 s, its words not back yet; at 2.3 s they are, and there are none.
    h.activity(&activity(1, true, S), S);
    h.voice_state(&thinking, 2 * S);
    assert_eq!(ended(&mut h), [(line(1), 2 * S, None)]);
    h.words(1, " . ", 2_300 * MS);
    assert_eq!(ended(&mut h), [(line(1), 2 * S, Some(false))]);
    // No answer is owed to it: the lamp listens again as the next one begins.
    let listening = VoiceState {
        state: Voice::Listening,
    };
    h.voice_state(&listening, 2_350 * MS);
    h.activity(&activity(7, true, 2_400 * MS), 2_400 * MS);
    h.voice_state(&thinking, 2_500 * MS);
    assert_eq!(ended(&mut h), [(line(2), 2_500 * MS, None)]);
    h.words(7, "yes.", 2_700 * MS);
    assert_eq!(ended(&mut h), [(line(2), 2_500 * MS, Some(true))]);
    // Heard whole while still open: said once, with it.
    h.activity(&activity(2, true, 3 * S), 3 * S);
    h.words(2, "set a timer", 4 * S);
    assert_eq!(ended(&mut h), [(line(3), 4 * S, Some(true))]);
    // A newer line has begun: its turn is the one kept, never said over.
    h.voice_state(&listening, 4_500 * MS);
    h.activity(&activity(3, true, 5 * S), 5 * S);
    h.voice_state(&thinking, 6 * S);
    h.activity(&activity(4, true, 6_100 * MS), 6_100 * MS);
    assert_eq!(ended(&mut h), [(line(4), 6 * S, None)]);
    h.words(3, "", 6_200 * MS);
    assert!(ended(&mut h).is_empty());
}

#[test]
fn the_name_or_a_touch_just_before_calls_the_line_from_its_start() {
    for (name, touch, why) in [
        (true, false, CalledWhy::Name),
        (false, true, CalledWhy::Touch),
    ] {
        let mut hearing = Hearing::new("t");
        if name {
            hearing.name_heard(4 * S);
        }
        if touch {
            hearing.touch(S);
        }
        hearing.activity(&activity(3, true, 6 * S), 6 * S);
        hearing.words(3, "", 7 * S);
        let (turns, lines) = hearing.take();
        assert_eq!(turns.last().map(|t| t.state), Some(TurnState::Ended));
        let called = Called {
            open: true,
            why: Some(why),
        };
        assert_eq!(
            lines
                .iter()
                .map(|l| (l.r#final, l.called))
                .collect::<Vec<_>>(),
            [(false, called), (true, called)],
            "{why:?}"
        );
    }
    // A name long before (more than 5 s) calls nothing.
    let mut hearing = Hearing::new("t");
    hearing.name_heard(S);
    hearing.activity(&activity(3, true, 7 * S), 7 * S);
    assert!(!hearing.take().1[0].called.open);
}

/// Every line gets its final one, with no time to wait out: one whose words
/// will not come is told so ([`words`] with none), and is said without them.
#[test]
fn a_line_whose_words_never_come_is_said_as_it_is_told_so() {
    let mut hearing = Hearing::new("t");
    hearing.activity(&activity(2, true, 10 * S), 10 * S);
    hearing.voice_state(
        &VoiceState {
            state: Voice::Thinking,
        },
        11 * S,
    );
    hearing.take();
    hearing.tick(60 * S);
    assert!(hearing.take().1.is_empty(), "its words may still come");
    hearing.words(2, "", 61 * S);
    let lines = finals(&mut hearing);
    assert_eq!(lines.len(), 1);
    assert!(!lines[0].called.open && lines[0].words.is_none() && lines[0].sound.is_some());
}

#[test]
fn words_heard_whole_or_a_voice_gone_quiet_end_the_line() {
    let mut hearing = Hearing::new("t");
    hearing.activity(&activity(5, true, S), S);
    hearing.words(5, "", S + 400 * MS);
    assert_eq!(
        hearing.take().0.last().map(|t| (t.state, t.since_us)),
        Some((TurnState::Ended, S + 400 * MS))
    );
    // The voice stops saying its activity: the line ends a second later.
    hearing.activity(&activity(6, true, 5 * S), 5 * S);
    hearing.tick(5 * S + ACTIVITY_GONE_US - 1);
    assert!(hearing.take().0.iter().all(|t| t.state != TurnState::Ended));
    hearing.tick(5 * S + ACTIVITY_GONE_US);
    assert_eq!(
        hearing.take().0.last().map(|t| t.state),
        Some(TurnState::Ended)
    );
}

#[test]
fn a_new_request_ends_the_old_line_and_opens_a_new_one() {
    let mut hearing = Hearing::new("t");
    hearing.activity(&activity(1, true, S), S);
    hearing.activity(&activity(2, true, 2 * S), 2 * S);
    hearing.tick(2 * S);
    let (turns, lines) = hearing.take();
    assert_eq!(
        turns
            .iter()
            .map(|t| (t.line.as_str(), t.state))
            .collect::<Vec<_>>(),
        [
            ("t-line-1", TurnState::Ended),
            ("t-line-2", TurnState::Speaking)
        ]
    );
    assert_eq!(
        lines.iter().map(|l| l.line.as_str()).collect::<Vec<_>>(),
        ["t-line-1", "t-line-2"]
    );
}

#[test]
fn ids_carry_the_start_tag_so_a_restart_makes_new_ones() {
    let mut first = Hearing::new("Boot-AAAA");
    let mut second = Hearing::new("boot-bbbb");
    for hearing in [&mut first, &mut second] {
        hearing.activity(&activity(1, true, S), S);
    }
    assert_ne!(first.take().1[0].line, second.take().1[0].line);
    // No tag given: still a valid id.
    let mut plain = Hearing::default();
    plain.activity(&activity(1, true, S), S);
    let line = plain.take().1.remove(0);
    assert_eq!(line.line, "world-line-1");
    assert!(line.check().is_ok());
}

/// The name usually comes a moment after the first speech opened the line:
/// the line is said again then, not final, now called, so a reader turns to
/// the caller at once; and only once.
#[test]
fn a_name_heard_in_an_open_line_says_it_called_at_once() {
    let mut hearing = Hearing::new("t");
    hearing.activity(&activity(1, true, S), S);
    hearing.name_heard(S + 300 * MS);
    hearing.name_heard(S + 600 * MS);
    let (_, lines) = hearing.take();
    assert_eq!(
        lines
            .iter()
            .map(|l| (l.r#final, l.called))
            .collect::<Vec<_>>(),
        [
            (false, not_called()),
            (
                false,
                Called {
                    open: true,
                    why: Some(CalledWhy::Name)
                }
            ),
        ]
    );
    assert_eq!(lines[1].start_us, S);
    // With no line open, a name says nothing by itself.
    let mut idle = Hearing::new("t");
    idle.name_heard(S);
    assert!(idle.take().1.is_empty());
}

/// A name heard after a line ended, while it waits for its words, is the
/// next line's: the line is not called by it.
#[test]
fn a_name_after_a_line_ended_does_not_call_it() {
    let mut hearing = Hearing::new("t");
    hearing.activity(&activity(1, true, S), S);
    hearing.voice_state(
        &VoiceState {
            state: Voice::Thinking,
        },
        2 * S,
    );
    hearing.name_heard(3 * S);
    hearing.words(1, "what time is it?", 4 * S);
    assert_eq!(finals(&mut hearing)[0].called, not_called());
}

/// The voice's own thread on a bus (`run`): its activity speaking, pausing
/// and gone quiet, and its words, are said as the contract's `hearing/turn`
/// (speaking, pausing, ended, one line id) and `hearing/line` (as it opens,
/// and final), all under the voice's name.
#[test]
fn the_voices_thread_says_the_turn_and_the_line_under_its_own_name() {
    use pai_msgs::{HearingLine, HearingTurn, TurnState};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::{Duration, Instant};
    let root = std::path::PathBuf::from(format!("/tmp/vht-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut heard_turns = bus.subscribe(HearingTurn::TOPIC, "test_turn").unwrap();
    let mut heard_lines = bus.subscribe(HearingLine::TOPIC, "test_line").unwrap();
    let mut activities = bus
        .publisher_declared(
            PersonActivity::TOPIC,
            &PersonActivity::declaration(),
            "voice",
        )
        .unwrap();
    let mut heard_stt = bus.subscribe(pai_msgs::SttUse::TOPIC, "test_stt").unwrap();
    let uses = SttUses::default();
    let reread = pai_msgs::SttUse {
        model: HeardBy::Nova,
        open: false,
        why: pai_msgs::SttWhy::Reread,
        request: 4,
        from_us: Some(9),
        took_ms: Some(480),
        used: Some(true),
    };
    uses.tell(reread);
    let stop = Arc::new(AtomicBool::new(false));
    let told = Arc::new(Told::default());
    let thread = {
        let (bus, stop, told) = (bus.clone(), stop.clone(), told.clone());
        std::thread::spawn(move || super::run(&bus, false, &told, &uses, &stop))
    };
    // The thread subscribes as it starts.
    let up_by = Instant::now() + Duration::from_secs(5);
    while bus.subscribers(PersonActivity::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "the thread never listened");
        std::thread::sleep(Duration::from_millis(10));
    }
    let (mut turns, mut lines) = (Vec::new(), Vec::new());
    let mut listen = |for_ms: u64,
                      speaking: Option<bool>,
                      turns: &mut Vec<HearingTurn>,
                      lines: &mut Vec<HearingLine>| {
        let until = Instant::now() + Duration::from_millis(for_ms);
        while Instant::now() < until {
            if let Some(speaking) = speaking {
                let now = pai_bus::monotonic_us();
                let mut said = activity(4, speaking, now);
                said.stamp.at_us = now;
                activities.publish_json(now, &said).unwrap();
            }
            std::thread::sleep(Duration::from_millis(100));
            while let Some(message) = heard_turns.recv(Duration::ZERO).unwrap() {
                assert_eq!(message.header.source, crate::bus_out::SOURCE);
                turns.push(message.parse::<HearingTurn>().unwrap());
            }
            while let Some(message) = heard_lines.recv(Duration::ZERO).unwrap() {
                assert_eq!(message.header.source, crate::bus_out::SOURCE);
                lines.push(message.parse::<HearingLine>().unwrap());
            }
        }
    };
    // Speaking for 0.5 s, paused for 0.7 s, then the voice says nothing more.
    listen(500, Some(true), &mut turns, &mut lines);
    listen(700, Some(false), &mut turns, &mut lines);
    listen(1_500, None, &mut turns, &mut lines);
    told.tell(4, "what time is it?");
    listen(1_000, None, &mut turns, &mut lines);
    stop.store(true, Ordering::Relaxed);
    thread.join().unwrap().unwrap();
    let stt = heard_stt
        .recv(Duration::ZERO)
        .unwrap()
        .expect("voice/stt is said");
    assert_eq!(stt.header.source, crate::bus_out::SOURCE);
    assert_eq!(stt.parse::<pai_msgs::SttUse>().unwrap(), reread);
    let mut said: Vec<TurnState> = turns.iter().map(|turn| turn.state).collect();
    said.dedup();
    assert_eq!(
        said,
        [TurnState::Speaking, TurnState::Pausing, TurnState::Ended],
        "{turns:?}"
    );
    assert!(
        turns
            .iter()
            .all(|turn| turn.line == turns[0].line && turn.check().is_ok())
    );
    assert_eq!(
        lines.iter().map(|line| line.r#final).collect::<Vec<_>>(),
        [false, true],
        "{lines:?}"
    );
    assert!(lines.iter().all(|line| line.line == turns[0].line));
    assert_eq!(lines[1].words.as_deref(), Some("what time is it?"));
    let _ = std::fs::remove_dir_all(&root);
}

/// A face `id`, `height` of the frame tall, its mouth read as `state`.
fn face(id: &str, height: f32, state: Option<pai_msgs::SpeakingState>) -> pai_msgs::Face {
    pai_msgs::Face {
        pitch: None,
        looking: None,
        id: id.to_owned(),
        xmin: 0.2,
        ymin: 0.2,
        xmax: 0.4,
        ymax: 0.2 + height,
        confidence: 1.0,
        yaw: None,
        facing: None,
        speaking: state.map(|state| pai_msgs::Speaking {
            state,
            score: 0.9,
            from: None,
        }),
        follows: None,
    }
}

fn faces(faces: Vec<pai_msgs::Face>) -> Faces {
    Faces { faces }
}

/// The contract's `who`: as the world view numbers its people, nearest
/// (tallest) first, at most its four; a face not in view, or one whose id is
/// no code, is no slot.
#[test]
fn a_face_is_numbered_as_the_world_view_numbers_its_people() {
    let seen = faces(vec![
        face("f1", 0.10, None),
        face("f2", 0.30, None),
        face("??", 0.40, None),
        face("f3", 0.20, None),
        face("f4", 0.05, None),
        face("f5", 0.01, None),
    ]);
    assert_eq!(slot_of(&seen, "f2"), Some(0));
    assert_eq!(slot_of(&seen, "f3"), Some(1));
    assert_eq!(slot_of(&seen, "f1"), Some(2));
    assert_eq!(slot_of(&seen, "f4"), Some(3));
    assert_eq!(slot_of(&seen, "f5"), None, "past the world view's four");
    assert_eq!(slot_of(&seen, "f9"), None, "not in view");
    // An id the world view makes a code is numbered there, so here too
    // (`--`); one it makes nothing of (`__`, `é`) is skipped by both
    // (Reviewer 1's P3 on #12298).
    let odd = faces(vec![
        face("--", 0.50, None),
        face("__", 0.45, None),
        face("é", 0.42, None),
        face("f2", 0.30, None),
    ]);
    assert_eq!(slot_of(&odd, "--"), Some(0));
    assert_eq!(slot_of(&odd, "f2"), Some(1));
    assert_eq!(slot_of(&odd, "__"), None);
    assert_eq!(slot_of(&odd, "é"), None);
    // One face read speaking is placed; none, two, or no frame is nobody.
    let one = [String::from("f3")];
    assert_eq!(who_said(&one, Some(&seen)), by(1, "f3"));
    // Its id is the code pai-world keeps the face by.
    assert_eq!(code_of(" Face 7_").as_deref(), Some("face_7"));
    assert_eq!(code_of("__"), None);
    assert_eq!(who_said(&[], Some(&seen)), None);
    let two = [String::from("f2"), String::from("f3")];
    assert_eq!(who_said(&two, Some(&seen)), None);
    assert_eq!(who_said(&one, None), None);
}

/// Who the eyes saw saying a line: the face `face`, at place `at`.
fn by(at: PersonSlot, face: &str) -> Option<Speaker> {
    Some(Speaker {
        at,
        face: face.to_owned(),
    })
}

/// The final line says that someone was turned to the lamp as it was said, up to its end: one who
/// turns to it only while the words are awaited didn't say it to the lamp, and is the next line's.
#[test]
fn a_line_says_someone_was_turned_to_the_lamp_as_it_was_said() {
    let mut turned = face("f1", 0.4, None);
    turned.facing = Some(true);
    let turned = faces(vec![turned]);
    for (seen_at, faced) in [(S + S / 2, true), (3 * S, false)] {
        let mut hearing = Hearing::new("w");
        hearing.activity(&activity(3, true, S), S);
        if seen_at < 2 * S {
            hearing.faces(&turned, seen_at);
        }
        hearing.end(2 * S);
        if seen_at > 2 * S {
            hearing.faces(&turned, seen_at);
        }
        hearing.words(3, "what time is it", 4 * S);
        let (_, lines) = hearing.take();
        let (over, open): (Vec<_>, Vec<_>) = lines.iter().partition(|line| line.r#final);
        assert_eq!(over.len(), 1, "{lines:?}");
        assert_eq!(over[0].faced, faced, "{lines:?}");
        assert!(open.iter().all(|line| !line.faced), "{lines:?}");
        assert!(lines.iter().all(|line| line.check().is_ok()), "{lines:?}");
    }
}

/// Two people change places while a line is open: the place is the same and the person isn't, so
/// it is said again, and the final line has the face it was last placed on.
#[test]
fn another_face_in_the_same_place_is_said() {
    let mut hearing = Hearing::new("w");
    hearing.activity(&activity(3, true, S), S);
    hearing.seen(by(0, "guest"));
    hearing.seen(by(0, "owner"));
    hearing.words(3, "", 2 * S);
    let (_, lines) = hearing.take();
    let said: Vec<_> = lines
        .iter()
        .map(|line| (line.r#final, line.who, line.face.as_deref()))
        .collect();
    assert_eq!(
        said,
        [
            (false, None, None),
            (false, Some(0), Some("guest")),
            (false, Some(0), Some("owner")),
            (true, Some(0), Some("owner")),
        ]
    );
    assert!(lines.iter().all(|line| line.check().is_ok()), "{lines:?}");
}

/// The open line is said again, not final, as soon as it is placed, when its
/// placement moves and when it is taken back, and once only for the same
/// one; the final line keeps the last placement.
#[test]
fn a_line_placed_while_open_is_said_again_and_its_final_keeps_who() {
    let mut hearing = Hearing::new("w");
    hearing.activity(&activity(3, true, S), S);
    hearing.seen(None);
    hearing.seen(by(0, "f0"));
    hearing.seen(by(0, "f0"));
    hearing.seen(by(1, "f1"));
    hearing.seen(None);
    hearing.seen(by(0, "f0"));
    let (_, lines) = hearing.take();
    assert_eq!(
        lines.iter().map(|line| line.who).collect::<Vec<_>>(),
        [None, Some(0), Some(1), None, Some(0)],
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .all(|line| !line.r#final && line.check().is_ok())
    );
    hearing.words(3, "", 2 * S);
    let (_, lines) = hearing.take();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].r#final && lines[0].who == Some(0), "{lines:?}");
    // A line over is not placed again.
    hearing.seen(by(2, "f2"));
    assert!(hearing.take().1.is_empty());
}

/// The voice's thread places a line on the person the eyes see saying it
/// (`humans/faces/tracked`, their mouth read speaking through the line): the
/// open line is said again with `who`, the final keeps it, and the mind's
/// ask reads the same. The one face in view, not seen speaking, places it
/// on nobody (the contract: never just the one face in view).
#[test]
fn the_voices_thread_places_a_line_on_the_face_seen_saying_it() {
    use pai_msgs::{HearingLine, SpeakingState};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::{Duration, Instant};
    for (state, who) in [(SpeakingState::Yes, Some(0)), (SpeakingState::No, None)] {
        let root =
            std::path::PathBuf::from(format!("/tmp/vhw-{}-{}", std::process::id(), who.is_some()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut heard_lines = bus.subscribe(HearingLine::TOPIC, "test_line").unwrap();
        let mut activities = bus
            .publisher_declared(
                PersonActivity::TOPIC,
                &PersonActivity::declaration(),
                "voice",
            )
            .unwrap();
        let mut looks = bus
            .publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")
            .unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let told = Arc::new(Told::default());
        let thread = {
            let (bus, stop, told) = (bus.clone(), stop.clone(), told.clone());
            std::thread::spawn(move || super::run(&bus, false, &told, &SttUses::default(), &stop))
        };
        let up_by = Instant::now() + Duration::from_secs(5);
        while bus.subscribers(Faces::TOPIC).unwrap().is_empty() {
            assert!(Instant::now() < up_by, "the thread never listened");
            std::thread::sleep(Duration::from_millis(10));
        }
        // A person nearest the lamp and one farther, only the nearest read
        // speaking (or neither), every 100 ms through 1.5 s of speech.
        let mut lines = Vec::new();
        let until = Instant::now() + Duration::from_millis(1_500);
        let mut frames = 0;
        while Instant::now() < until {
            // Read not speaking in one look of four, between two words.
            frames += 1;
            let state = if frames % 4 == 0 {
                SpeakingState::No
            } else {
                state
            };
            let now = pai_bus::monotonic_us();
            let mut said = activity(9, true, now);
            said.stamp.at_us = now;
            activities.publish_json(now, &said).unwrap();
            let seen = faces(vec![
                face("f7", 0.10, Some(SpeakingState::No)),
                face("f3", 0.40, Some(state)),
            ]);
            looks.publish_json(now, &seen).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            while let Some(message) = heard_lines.recv(Duration::ZERO).unwrap() {
                lines.push(message.parse::<HearingLine>().unwrap());
            }
        }
        told.tell(9, "good morning");
        let until = Instant::now() + Duration::from_millis(1_000);
        while Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
            while let Some(message) = heard_lines.recv(Duration::ZERO).unwrap() {
                lines.push(message.parse::<HearingLine>().unwrap());
            }
        }
        stop.store(true, Ordering::Relaxed);
        thread.join().unwrap().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert!(
            lines.iter().all(|line| line.line == lines[0].line),
            "{lines:?}"
        );
        let last = lines.last().expect("a line");
        assert!(last.r#final && last.words.is_some(), "{lines:?}");
        assert_eq!(last.who, who, "{lines:?}");
        assert_eq!(last.face.is_some(), who.is_some(), "{lines:?}");
        match who {
            // Placed while open: said again, not final, before the end.
            // And kept: the thread looks more often than the eyes do, and a
            // look with nothing new from them is not a face gone.
            Some(_) => {
                let placed = lines.iter().skip_while(|line| line.who.is_none());
                assert!(placed.clone().any(|line| !line.r#final), "{lines:?}");
                assert!(placed.clone().all(|line| line.who == who), "{lines:?}");
            }
            None => assert!(lines.iter().all(|line| line.who.is_none()), "{lines:?}"),
        }
    }
}

fn finals(hearing: &mut Hearing) -> Vec<HearingLine> {
    let (_, lines) = hearing.take();
    assert!(lines.iter().all(|line| line.check().is_ok()), "{lines:?}");
    lines.into_iter().filter(|line| line.r#final).collect()
}

/// A line nobody called the lamp in is said whole, once, with its words and
/// how it sounded, though `voice/state` says resting through it every
/// second; and it is still not the lamp's.
#[test]
fn a_line_not_for_the_lamp_is_one_line_with_its_words_and_sound() {
    let mut hearing = Hearing::new("t");
    let resting = VoiceState {
        state: Voice::Resting,
    };
    run(&mut hearing, S, 5 * S, |h, now| {
        h.activity(&activity(41, now <= 4 * S, now), now);
        h.level(&RoomSound {
            level_db: if now == 2 * S { -30.0 } else { -41.6 },
            floor_db: Some(-55.0),
            own_voice: now == 3 * S,
        });
        if now % S == 0 {
            h.voice_state(&resting, now);
        }
    });
    hearing.words(41, "shall we eat at eight?", 5 * S);
    let (turns, lines) = hearing.take();
    assert!(turns.iter().all(|turn| turn.line == "t-line-1"));
    assert_eq!(lines.len(), 2, "opened, then final: {lines:?}");
    assert!(lines[0].words.is_none() && lines[0].sound.is_none());
    let last = &lines[1];
    assert!(last.r#final && !last.called.open && last.check().is_ok());
    assert_eq!(last.words.as_deref(), Some("shall we eat at eight?"));
    assert_eq!(
        last.sound,
        Some(HeardSound {
            for_ms: 3_000,
            over_room_db: Some(25),
            heard_by: None,
            early: false,
            voice: None,
        })
    );
}

/// A line whose words are those speech to text had on the way says so in
/// `sound.early`, once, and the voice's ask of the mind can tell it by the
/// line's id until it is read again, whole (contract 0.133).
#[test]
fn a_line_of_early_words_says_so() {
    let mut hearing = Hearing::new("t-early");
    begun(9_151);
    early(9_151);
    run(&mut hearing, S, 3 * S, |h, now| {
        h.activity(&activity(9_151, now <= 2 * S, now), now);
    });
    hearing.words(9_151, "what time is", 3 * S);
    run(&mut hearing, 4 * S, 6 * S, |h, now| {
        h.activity(&activity(9_152, now <= 5 * S, now), now);
    });
    hearing.words(9_152, "what time is it?", 6 * S);
    let (_, lines) = hearing.take();
    let finals: Vec<_> = lines.iter().filter(|line| line.r#final).collect();
    let early = |at: usize| finals[at].sound.is_some_and(|sound| sound.early);
    assert!(early(0) && !early(1), "{finals:?}");
}

/// A line says whose voice it was when that was told, and the next one, of nobody known, doesn't
/// (contract 0.215).
#[test]
fn a_line_says_the_number_of_its_voice() {
    let mut hearing = Hearing::new("t-voice");
    begun(9_171);
    voice(9_171, 3);
    run(&mut hearing, S, 3 * S, |h, now| {
        h.activity(&activity(9_171, now <= 2 * S, now), now);
    });
    hearing.words(9_171, "what time is it?", 3 * S);
    // Requests count from 1 again after a mute: a number told for the one before is not this one's.
    voice(9_172, 4);
    begun(9_172);
    run(&mut hearing, 4 * S, 6 * S, |h, now| {
        h.activity(&activity(9_172, now <= 5 * S, now), now);
    });
    hearing.words(9_172, "and tomorrow?", 6 * S);
    let (_, lines) = hearing.take();
    let voices: Vec<_> = lines
        .iter()
        .filter(|line| line.r#final)
        .map(|line| line.sound.and_then(|sound| sound.voice))
        .collect();
    assert_eq!(voices, [Some(3), None]);
}

/// Speech to text failed on a line: its final one says that its words are not
/// known, and the next line with none in it is just that (contract 0.165).
#[test]
fn a_line_speech_to_text_failed_on_says_its_words_are_not_known() {
    let mut hearing = Hearing::new("t-unknown");
    for (request, at) in [(9_161, S), (9_162, 4 * S)] {
        begun(request);
        run(&mut hearing, at, at + 2 * S, |h, now| {
            h.activity(&activity(request, now <= at + S, now), now);
        });
        if request == 9_161 {
            words_unknown(request);
        }
        hearing.words(request, "", at + 2 * S);
    }
    let (_, lines) = hearing.take();
    let finals: Vec<_> = lines.iter().filter(|line| line.r#final).collect();
    let unknown: Vec<_> = finals.iter().map(|line| line.words_unknown).collect();
    assert_eq!(unknown, [true, false], "{finals:?}");
    assert!(finals.iter().all(|line| line.check().is_ok()));
}

/// Under the speech split the voice says which model heard a line from its
/// start, and its final line carries it in `sound.heard_by`, once: a later
/// line of another request carries none.
#[test]
fn under_the_split_the_final_line_says_which_model_heard_it() {
    let mut hearing = Hearing::new("t");
    heard_by(9_141, HeardBy::Parakeet);
    run(&mut hearing, S, 3 * S, |h, now| {
        h.activity(&activity(9_141, now <= 2 * S, now), now);
    });
    hearing.words(9_141, "is that coffee?", 3 * S);
    run(&mut hearing, 4 * S, 6 * S, |h, now| {
        h.activity(&activity(9_142, now <= 5 * S, now), now);
    });
    hearing.words(9_142, "it is", 6 * S);
    let (_, lines) = hearing.take();
    let finals: Vec<_> = lines.iter().filter(|line| line.r#final).collect();
    assert_eq!(finals.len(), 2, "{lines:?}");
    assert!(finals.iter().all(|line| line.check().is_ok()));
    assert_eq!(
        finals[0].sound.and_then(|sound| sound.heard_by),
        Some(HeardBy::Parakeet)
    );
    assert_eq!(finals[1].sound.and_then(|sound| sound.heard_by), None);
}

/// Words whose line was already said, or never opened, are not lost.
#[test]
fn words_with_no_open_line_are_a_line_of_their_own() {
    let mut hearing = Hearing::new("t");
    hearing.words(44, "is it raining", S);
    let lines = finals(&mut hearing);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].words.as_deref(), Some("is it raining"));
    // A sound with no words is none.
    hearing.words(45, " ", 2 * S);
    hearing.tick(9 * S);
    assert!(finals(&mut hearing).is_empty());
    // And its turn is told there is none, so it waits for no verdict.
    assert_eq!(hearing.take_finals().last(), Some(&(45, None)));
}

/// A turn cut before the engine began it owes its words to nobody: its line is
/// said with none once the engine begins a newer one, whichever is told first,
/// and one whose words are only late keeps waiting.
#[test]
fn a_line_the_engine_never_began_is_said_with_no_words() {
    for begun_first in [true, false] {
        let mut hearing = Hearing::new("t");
        hearing.begun(46);
        hearing.activity(&activity(46, true, S), S);
        hearing.activity(&activity(47, true, 2 * S), 2 * S);
        if begun_first {
            hearing.begun(48);
            hearing.activity(&activity(48, true, 3 * S), 3 * S);
        } else {
            hearing.activity(&activity(48, true, 3 * S), 3 * S);
            hearing.begun(48);
        }
        let lines = finals(&mut hearing);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!((lines[0].start_us, &lines[0].words), (2 * S, &None));
        hearing.words(46, "pass the salt", 4 * S);
        let lines = finals(&mut hearing);
        assert_eq!(lines[0].words.as_deref(), Some("pass the salt"));
    }
}

/// Contract 0.158: an open line's words so far are said as they are settled,
/// the line not final, and stay with it as it is called and placed. Not twice
/// the same, not another line's, and not once it is over.
#[test]
fn an_open_line_says_its_words_so_far() {
    let mut hearing = Hearing::new("t");
    hearing.activity(&activity(7, true, S), S);
    let _ = hearing.take();
    hearing.so_far(7, " Hey Lamp, ", None);
    hearing.so_far(7, "Hey Lamp,", None);
    hearing.so_far(6, "pass the salt", None);
    hearing.name_heard(1_500 * MS);
    hearing.so_far(7, "Hey Lamp, what time", None);
    hearing.seen(Some(Speaker {
        at: 0,
        face: "f3".into(),
    }));
    let (_, lines) = hearing.take();
    let said: Vec<_> = lines
        .iter()
        .map(|line| (line.words.as_deref(), line.called.open, line.who))
        .collect();
    assert_eq!(
        said,
        [
            (Some("Hey Lamp,"), false, None),
            (Some("Hey Lamp,"), true, None),
            (Some("Hey Lamp, what time"), true, None),
            (Some("Hey Lamp, what time"), true, Some(0)),
        ]
    );
    assert!(
        lines
            .iter()
            .all(|line| !line.r#final && line.check().is_ok())
    );
    hearing.words(7, "Hey Lamp, what time is it?", 2 * S);
    hearing.so_far(7, "Hey Lamp, what time", None);
    let (_, lines) = hearing.take();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].r#final);
    assert_eq!(
        lines[0].words.as_deref(),
        Some("Hey Lamp, what time is it?")
    );
    // The next line begins with none of them.
    hearing.activity(&activity(8, true, 3 * S), 3 * S);
    assert_eq!(hearing.take().1[0].words, None);
}

/// The microphones shut on a line still being said: what was heard of it so
/// far and not told yet is not told, and nothing more of it is.
#[test]
fn a_mute_stops_the_words_so_far() {
    let mut hearing = Hearing::new("t");
    hearing.activity(&activity(7, true, S), S);
    hearing.so_far(7, "a secret", None);
    hearing.shut(true, 2 * S);
    hearing.so_far(7, "a secret and more", None);
    hearing.shut(false, 3 * S);
    hearing.activity(&activity(7, true, 3 * S), 3 * S);
    hearing.so_far(7, "a secret and more", None);
    let (_, lines) = hearing.take();
    assert!(lines.iter().all(|line| line.words.is_none()), "{lines:?}");
}

/// Shut in the middle of a line, or before its words are in:
/// nothing that was heard is told, then or after.
#[test]
fn a_mute_stops_every_line_and_its_words() {
    let mut hearing = Hearing::new("t");
    hearing.words(50, "said before", S);
    hearing.activity(&activity(51, true, S), S);
    hearing.shut(true, 2 * S);
    let (turns, lines) = hearing.take();
    assert_eq!(turns.last().map(|turn| turn.state), Some(TurnState::Ended));
    let over: Vec<_> = lines.iter().filter(|line| line.r#final).collect();
    assert_eq!(over.len(), 2);
    assert!(
        over.iter()
            .all(|line| line.words.is_none() && line.sound.is_none())
    );
    // While shut, and after, for what was begun before it.
    hearing.activity(&activity(52, true, 3 * S), 3 * S);
    hearing.words(52, "while muted", 3 * S);
    hearing.shut(false, 4 * S);
    hearing.words(51, "half a line", 4 * S);
    hearing.activity(&activity(51, true, 4 * S), 4 * S);
    hearing.tick(9 * S);
    let (turns, lines) = hearing.take();
    assert!(turns.is_empty() && lines.is_empty(), "{lines:?}");
    // The next line is heard again.
    hearing.words(53, "good morning", 10 * S);
    assert_eq!(finals(&mut hearing).len(), 1);
}

/// What shuts the microphones: the mute, the slide or the gate by the
/// lease, and a lease gone silent; a lamp that says neither has none.
#[test]
fn the_mute_the_slide_and_a_lease_gone_silent_shut_the_microphones() {
    let lease = |permitted: bool, physical_muted: Option<bool>| MicrophonePrivacy {
        stamp: ClockStamp {
            clock_id: "boot".into(),
            at_us: S,
            sequence: 1,
        },
        session_id: "0".repeat(16),
        controller_boot: "1".repeat(32),
        microphone_generation: 1,
        observed_us: S,
        expires_at_us: S + 50 * MS,
        permitted,
        physical_muted,
        no_slide: false,
    };
    // With no lease yet: shut on a lamp whose route says one, open on a lamp
    // that has none to say.
    let mut microphones = Microphones {
        leased: true,
        ..Microphones::default()
    };
    assert!(microphones.shut(S));
    microphones.leased = false;
    assert!(!microphones.shut(S));
    microphones.muted = true;
    assert!(microphones.shut(S));
    microphones.muted = false;
    microphones.lease(&lease(true, Some(false)), S);
    assert!(!microphones.shut(S + 100 * MS));
    assert!(microphones.shut(S + LEASE_GONE_US));
    microphones.lease(&lease(false, Some(true)), 5 * S);
    assert!(microphones.shut(5 * S));
}

/// A thread held up past a mute's own 3 s reads it expired, then the unmute:
/// a line said during it is told with no words, one after with them.
#[test]
fn a_mute_read_only_once_expired_still_stops_the_words() {
    use pai_msgs::VoiceMute;
    let root = std::path::PathBuf::from(format!("/tmp/vhx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut mute = bus.subscribe(VoiceMute::TOPIC, "test_mute").unwrap();
    let mut leases = bus
        .subscribe(MicrophonePrivacy::TOPIC, "test_lease")
        .unwrap();
    // As the voice's own, but gone in 20 ms, not 3 s.
    let brief =
        pai_bus::Declaration::new(VoiceMute::TYPE, VoiceMute::VERSION, pai_bus::Kind::Latest)
            .lasting(std::time::Duration::from_millis(20));
    let mut mutes = bus
        .publisher_declared(VoiceMute::TOPIC, &brief, "voice")
        .unwrap();
    let mut say = |muted: bool| {
        let said = VoiceMute {
            muted,
            reason: None,
            muted_by: None,
            control: false,
            hears_name: false,
        };
        mutes.publish_json(pai_bus::monotonic_us(), &said).unwrap();
    };
    let mut hearing = Hearing::new("boot1");
    let mut microphones = Microphones::default();
    // The thread is listening before the mute.
    say(false);
    microphones.settle(&mut mute, &mut leases, &mut hearing);
    say(true);
    let secret_at = pai_bus::monotonic_us();
    hearing.words(72, "a secret", secret_at);
    // Past its 20 ms and the bus's 50 ms of grace.
    std::thread::sleep(std::time::Duration::from_millis(150));
    say(false);
    let now = microphones.settle(&mut mute, &mut leases, &mut hearing);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(mute.expired(), 1, "the mute came expired");
    let lines = finals(&mut hearing);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].words, None);
    assert!(microphones.shut_for(secret_at, now));
    assert!(!microphones.shut_for(now + 1, now + 1));
}

/// The slide closed and open again before the thread's next look: a line of
/// before is told with no words, one after with them. So too when the closed
/// lease never came (the queue of a thread held up is short) and only the
/// number of the open one tells.
#[test]
fn a_slide_shut_and_open_between_two_looks_still_stops_the_words() {
    for closed_came in [true, false] {
        let lease = |permitted: bool, microphone_generation: u64| MicrophonePrivacy {
            stamp: ClockStamp {
                clock_id: "boot".into(),
                at_us: S,
                sequence: 1,
            },
            session_id: "0".repeat(16),
            controller_boot: "1".repeat(32),
            microphone_generation,
            observed_us: S,
            expires_at_us: S + 50 * MS,
            permitted,
            physical_muted: Some(!permitted),
            no_slide: false,
        };
        let root = std::path::PathBuf::from(format!("/tmp/vhs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut mute = bus
            .subscribe(pai_msgs::VoiceMute::TOPIC, "test_mute")
            .unwrap();
        let mut leases = bus
            .subscribe(MicrophonePrivacy::TOPIC, "test_lease")
            .unwrap();
        let mut slide = bus
            .publisher_declared(
                MicrophonePrivacy::TOPIC,
                &MicrophonePrivacy::declaration(),
                "voice",
            )
            .unwrap();
        let mut hearing = Hearing::new("boot1");
        let mut microphones = Microphones {
            leased: true,
            ..Microphones::default()
        };
        let start = pai_bus::monotonic_us() - 100 * MS;
        slide.publish_json(start, &lease(true, 2)).unwrap();
        microphones.settle(&mut mute, &mut leases, &mut hearing);
        assert!(!microphones.shut_for(start + MS, start + MS));
        // Renewed, nothing changed: what was said since it opened is told.
        slide
            .publish_json(start + 10 * MS, &lease(true, 2))
            .unwrap();
        microphones.settle(&mut mute, &mut leases, &mut hearing);
        assert!(!microphones.shut_for(start + 5 * MS, start + 10 * MS));

        hearing.words(71, "a secret", start + 15 * MS);
        if closed_came {
            slide
                .publish_json(start + 20 * MS, &lease(false, 3))
                .unwrap();
        }
        slide
            .publish_json(start + 40 * MS, &lease(true, 4))
            .unwrap();
        microphones.settle(&mut mute, &mut leases, &mut hearing);
        let _ = std::fs::remove_dir_all(&root);
        let lines = finals(&mut hearing);
        assert_eq!(lines.len(), 1, "closed came: {closed_came}");
        assert_eq!(lines[0].words, None, "closed came: {closed_came}");
        assert!(microphones.shut_for(start + 30 * MS, start + 50 * MS));
        // A busy machine reads the leases too late: then nobody knows.
        assert_eq!(
            microphones.shut_for(start + 45 * MS, start + 50 * MS),
            microphones.lease_unread
        );
    }
}

/// The slide shut while the thread was held up, its lease too old for the bus
/// to hand over, and none since: the older "open" no longer stands, so the
/// words are not told. The next lease tells where the slide is.
#[test]
fn a_slide_whose_newest_word_came_too_late_is_shut() {
    let lease = |permitted: bool, microphone_generation: u64| MicrophonePrivacy {
        stamp: ClockStamp {
            clock_id: "boot".into(),
            at_us: S,
            sequence: 1,
        },
        session_id: "0".repeat(16),
        controller_boot: "1".repeat(32),
        microphone_generation,
        observed_us: S,
        expires_at_us: S + 50 * MS,
        permitted,
        physical_muted: Some(!permitted),
        no_slide: false,
    };
    let root = std::path::PathBuf::from(format!("/tmp/vhl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut mute = bus
        .subscribe(pai_msgs::VoiceMute::TOPIC, "test_mute")
        .unwrap();
    let mut leases = bus
        .subscribe(MicrophonePrivacy::TOPIC, "test_lease")
        .unwrap();
    let mut slide = bus
        .publisher_declared(
            MicrophonePrivacy::TOPIC,
            &MicrophonePrivacy::declaration(),
            "voice",
        )
        .unwrap();
    let mut hearing = Hearing::new("boot1");
    let start = pai_bus::monotonic_us();
    // The older "open", as read before the thread was held up.
    let mut microphones = Microphones {
        leased: true,
        lease: Some((true, start)),
        generation: Some(2),
        ..Microphones::default()
    };
    hearing.words(72, "a secret", start);
    slide
        .publish_json(start - 500 * MS, &lease(false, 3))
        .unwrap();
    let now = microphones.settle(&mut mute, &mut leases, &mut hearing);
    assert!(microphones.shut(now));
    let lines = finals(&mut hearing);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].words, None);
    // Still so at the next look, with nothing newer.
    let now = microphones.settle(&mut mute, &mut leases, &mut hearing);
    assert!(microphones.shut(now));
    let opened = pai_bus::monotonic_us();
    slide.publish_json(opened, &lease(true, 4)).unwrap();
    microphones.settle(&mut mute, &mut leases, &mut hearing);
    let _ = std::fs::remove_dir_all(&root);
    if !microphones.lease_unread {
        assert!(!microphones.shut_for(opened + MS, opened + MS));
        assert!(microphones.shut_for(start, opened + MS));
    }
}

/// A line made and not yet told when the microphones shut is told with no
/// words.
#[test]
fn a_line_not_yet_told_as_the_microphones_shut_loses_its_words() {
    let mut hearing = Hearing::new("boot1");
    hearing.words(70, "a secret", S);
    hearing.shut(true, S);
    let told = finals(&mut hearing);
    assert_eq!(told.len(), 1);
    assert_eq!((&told[0].words, told[0].sound), (&None, None));
}

/// The mute and a line back to back, with nothing between: whichever the
/// thread's look meets, no words come after the mute. Fifty of each, every
/// other one unmuted at once too, as a thread held up by a busy lamp finds a
/// short mute: over by its next look, and the line with it.
#[test]
fn a_mute_and_a_line_back_to_back_never_let_its_words_out() {
    use pai_msgs::VoiceMute;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::{Duration, Instant};
    let root = std::path::PathBuf::from(format!("/tmp/vhb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut lines = bus.subscribe(HearingLine::TOPIC, "test_line").unwrap();
    let mut mutes = bus
        .publisher_declared(VoiceMute::TOPIC, &VoiceMute::declaration(), "voice")
        .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let told = Arc::new(Told::default());
    let thread = {
        let (bus, stop, told) = (bus.clone(), stop.clone(), told.clone());
        std::thread::spawn(move || super::run(&bus, false, &told, &SttUses::default(), &stop))
    };
    let up_by = Instant::now() + Duration::from_secs(5);
    while bus.subscribers(RoomSound::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "the thread never listened");
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut mute = |muted: bool| {
        let said = VoiceMute {
            muted,
            reason: None,
            muted_by: None,
            control: false,
            hears_name: false,
        };
        mutes.publish_json(pai_bus::monotonic_us(), &said).unwrap();
    };
    for request in 100..150 {
        // At a different point of the thread's 20 ms look each time.
        std::thread::sleep(Duration::from_micros(400 * (request - 100)));
        mute(true);
        told.tell(request, "a secret");
        if request % 2 == 0 {
            std::thread::sleep(Duration::from_millis(60));
        }
        mute(false);
        std::thread::sleep(Duration::from_millis(40));
    }
    // Unmuted, a line is told: the thread was listening all along.
    told.tell(200, "good night");
    std::thread::sleep(Duration::from_millis(1_000));
    stop.store(true, Ordering::Relaxed);
    thread.join().unwrap().unwrap();
    let mut words = Vec::new();
    while let Some(message) = lines.recv(Duration::ZERO).unwrap() {
        words.extend(message.parse::<HearingLine>().unwrap().words);
    }
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(words, ["good night"]);
}

/// The voice's thread on a bus: a line not for the lamp comes with its
/// words, and with `voice/mute` said none does.
#[test]
fn the_voices_thread_says_every_line_and_none_while_muted() {
    use pai_msgs::VoiceMute;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::{Duration, Instant};
    let root = std::path::PathBuf::from(format!("/tmp/vhm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut lines = bus.subscribe(HearingLine::TOPIC, "test_line").unwrap();
    let mut mutes = bus
        .publisher_declared(VoiceMute::TOPIC, &VoiceMute::declaration(), "voice")
        .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let told = Arc::new(Told::default());
    let thread = {
        let (bus, stop, told) = (bus.clone(), stop.clone(), told.clone());
        std::thread::spawn(move || super::run(&bus, false, &told, &SttUses::default(), &stop))
    };
    let up_by = Instant::now() + Duration::from_secs(5);
    while bus.subscribers(RoomSound::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "the thread never listened");
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut mute = |muted: bool| {
        let said = VoiceMute {
            muted,
            reason: None,
            muted_by: None,
            control: false,
            hears_name: false,
        };
        mutes.publish_json(pai_bus::monotonic_us(), &said).unwrap();
        std::thread::sleep(Duration::from_millis(200));
    };
    told.tell(60, "pass the salt");
    std::thread::sleep(Duration::from_millis(300));
    mute(true);
    told.tell(61, "a secret");
    std::thread::sleep(Duration::from_millis(200));
    mute(false);
    told.tell(62, "good night");
    std::thread::sleep(Duration::from_millis(300));
    stop.store(true, Ordering::Relaxed);
    thread.join().unwrap().unwrap();
    let mut words = Vec::new();
    while let Some(message) = lines.recv(Duration::ZERO).unwrap() {
        let line = message.parse::<HearingLine>().unwrap();
        assert!(!line.called.open);
        words.extend(line.words);
    }
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(words, ["pass the salt", "good night"]);
}

/// A line `pai-call` has not settled is said again to a new `pai-call`, the
/// same line with its words; one it settled is not, and none from before the
/// microphones shut.
#[test]
fn a_line_nobody_settled_is_said_again_to_a_new_pai_call() {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::{Duration, Instant};
    let root = std::path::PathBuf::from(format!("/tmp/vha-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut lines = bus.subscribe(HearingLine::TOPIC, "test_line").unwrap();
    let mut mutes = bus
        .publisher_declared(
            pai_msgs::VoiceMute::TOPIC,
            &pai_msgs::VoiceMute::declaration(),
            "voice",
        )
        .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let told = Arc::new(Told::default());
    let thread = {
        let (bus, stop, told) = (bus.clone(), stop.clone(), told.clone());
        std::thread::spawn(move || super::run(&bus, false, &told, &SttUses::default(), &stop))
    };
    let up_by = Instant::now() + Duration::from_secs(5);
    while bus.subscribers(RoomSound::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "the thread never listened");
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut finals = || {
        std::thread::sleep(Duration::from_millis(200));
        let mut finals = Vec::new();
        while let Some(message) = lines.recv(Duration::ZERO).unwrap() {
            let line = message.parse::<HearingLine>().unwrap();
            if line.r#final {
                finals.push((line.line, line.words));
            }
        }
        finals
    };
    told.tell(9_401, "what time is it?");
    told.tell(9_402, "and tomorrow?");
    let said = finals();
    assert_eq!(said.len(), 2, "{said:?}");
    told.settled(&said[0].0);
    told.say_again();
    assert_eq!(finals(), said[1..]);
    for muted in [true, false] {
        let mute = pai_msgs::VoiceMute {
            muted,
            reason: None,
            muted_by: None,
            control: false,
            hears_name: false,
        };
        mutes.publish_json(pai_bus::monotonic_us(), &mute).unwrap();
        std::thread::sleep(Duration::from_millis(100));
    }
    told.say_again();
    assert_eq!(finals(), []);
    stop.store(true, Ordering::Relaxed);
    thread.join().unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

/// The lamp's name in a line, on a lamp with a privacy slide: `name/heard`
/// stamped from its program's own start, long before the microphones opened,
/// costs the line none of its words (hear-m2, #12464, 24 Dec).
#[test]
fn the_name_in_a_line_leaves_it_its_words_whatever_clock_it_is_stamped_by() {
    use pai_msgs::NameHeard;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::{Duration, Instant};
    let root = std::path::PathBuf::from(format!("/tmp/vhn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut lines = bus.subscribe(HearingLine::TOPIC, "test_line").unwrap();
    let mut slide = bus
        .publisher_declared(
            MicrophonePrivacy::TOPIC,
            &MicrophonePrivacy::declaration(),
            "voice",
        )
        .unwrap();
    let mut speaking = bus
        .publisher_declared(
            PersonActivity::TOPIC,
            &PersonActivity::declaration(),
            "voice",
        )
        .unwrap();
    let mut names = bus
        .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
        .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let told = Arc::new(Told::default());
    let thread = {
        let (bus, stop, told) = (bus.clone(), stop.clone(), told.clone());
        std::thread::spawn(move || super::run(&bus, true, &told, &SttUses::default(), &stop))
    };
    let up_by = Instant::now() + Duration::from_secs(5);
    while bus.subscribers(RoomSound::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "the thread never listened");
        std::thread::sleep(Duration::from_millis(10));
    }
    let now = pai_bus::monotonic_us;
    let lease = move || MicrophonePrivacy {
        stamp: ClockStamp {
            clock_id: "boot".into(),
            at_us: now(),
            sequence: 1,
        },
        session_id: "0".repeat(16),
        controller_boot: "1".repeat(32),
        microphone_generation: 2,
        observed_us: now(),
        expires_at_us: now() + 50 * MS,
        permitted: true,
        physical_muted: Some(false),
        no_slide: false,
    };
    // Said again every 10 ms, as the lamp does: one lasts 50 ms, and the
    // thread may rest longer than that when nothing else is said.
    let sliding = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                slide.publish_json(now(), &lease()).unwrap();
                std::thread::sleep(Duration::from_millis(10));
            }
        })
    };
    std::thread::sleep(Duration::from_millis(300));
    speaking
        .publish_json(now(), &activity(1, true, now()))
        .unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let name = NameHeard {
        score: 0.97,
        ago_ms: 300,
    };
    names.publish_json(1, &name).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    told.tell(1, "Hey Lamp, what time is it?");
    std::thread::sleep(Duration::from_millis(500));
    stop.store(true, Ordering::Relaxed);
    thread.join().unwrap().unwrap();
    sliding.join().unwrap();
    let mut finals = Vec::new();
    while let Some(message) = lines.recv(Duration::ZERO).unwrap() {
        let line = message.parse::<HearingLine>().unwrap();
        if line.r#final {
            finals.push((line.called.why, line.words));
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    let words = Some("Hey Lamp, what time is it?".to_owned());
    assert_eq!(finals, [(Some(CalledWhy::Name), words)]);
}

/// The final line says who opened it: a person speaking, a hand on the lamp
/// just before it, or a paired computer, once for that line alone.
#[test]
fn the_final_line_says_who_opened_it() {
    let mut hearing = Hearing::new("t");
    opened_by_a_computer(9_161);
    for (request, at) in [(9_160, 20 * S), (9_161, 40 * S), (9_162, 60 * S)] {
        if request == 9_162 {
            hearing.touch(at - S);
        }
        hearing.activity(&activity(request, true, at), at);
        hearing.words(request, "what time is it?", at + S);
    }
    let opened: Vec<_> = finals(&mut hearing)
        .iter()
        .map(|line| line.opened)
        .collect();
    assert_eq!(
        opened,
        [OpenedBy::Person, OpenedBy::Computer, OpenedBy::Touch].map(Some)
    );
}

/// The next line began before this one's words were back: they are still
/// this line's, with its own sound, and the next line keeps its own. A line
/// told to have none stays one line: nothing more is said of it.
#[test]
fn words_back_after_the_next_line_began_are_their_own_lines() {
    let mut hearing = Hearing::new("t");
    hearing.activity(&activity(80, true, S), S);
    hearing.activity(&activity(81, true, 2 * S), 2 * S);
    hearing.words(80, "shall we eat?", 2 * S);
    hearing.words(81, "at eight.", 3 * S);
    let lines = finals(&mut hearing);
    let said: Vec<_> = lines
        .iter()
        .map(|line| (line.start_us, line.words.as_deref()))
        .collect();
    assert_eq!(
        said,
        [(S, Some("shall we eat?")), (2 * S, Some("at eight."))]
    );
    assert!(lines.iter().all(|line| line.sound.is_some()), "{lines:?}");
    hearing.words(81, "", 4 * S);
    assert!(finals(&mut hearing).is_empty());
}

/// A line whose turn was over before its words were in is said as they come,
/// and not while the microphones are shut.
#[test]
fn a_line_heard_out_is_said_as_its_words_come() {
    let mut hearing = Hearing::new("t");
    hearing.activity(&activity(83, true, S), S);
    hearing.activity(&activity(84, true, 2 * S), 2 * S);
    hearing.words(83, "pass the salt", 2 * S);
    let lines = finals(&mut hearing);
    assert_eq!(lines.len(), 1);
    assert!(!lines[0].called.open);
    assert_eq!(lines[0].words.as_deref(), Some("pass the salt"));
    // The lamp's name in it still calls it: the next line is said by it.
    hearing.activity(&activity(85, true, 2 * S), 2 * S);
    hearing.name_heard(2 * S);
    hearing.activity(&activity(84, true, 3 * S), 3 * S);
    hearing.words(85, "Hey Lamp,", 3 * S);
    let lines = finals(&mut hearing);
    let of_85 = lines.iter().find(|line| line.words.is_some()).unwrap();
    assert_eq!(of_85.called.why, Some(CalledWhy::Name));
    hearing.shut(true, 3 * S);
    let _ = hearing.take();
    hearing.words(84, "a secret", 3 * S);
    hearing.shut(false, 4 * S);
    hearing.words(84, "a secret", 4 * S);
    assert!(finals(&mut hearing).is_empty());
}

/// A line typed on the lamp itself is said once, final, called for `typed`, with no `who`, from
/// the same count as a heard line, and it passes the contract's check; a typed line that isn't
/// final, or that names someone, doesn't.
#[test]
fn a_typed_line_is_said_once_final_and_called_for_typed() {
    let mut hearing = Hearing::new("voice1");
    let id = hearing.typed(5_000, "do a happy wiggle").unwrap();
    assert_eq!(id, "voice1-typed-1");
    let (turns, lines) = hearing.take();
    assert!(turns.is_empty(), "nobody spoke: no turn");
    assert_eq!(lines.len(), 1);
    let line = &lines[0];
    assert_eq!(line.line, id);
    assert!(line.r#final);
    assert_eq!(
        line.called,
        Called {
            open: true,
            why: Some(CalledWhy::Typed)
        }
    );
    assert_eq!(line.who, None);
    assert_eq!(line.words.as_deref(), Some("do a happy wiggle"));
    assert_eq!(line.opened, Some(OpenedBy::Typed));
    assert!(line.check().is_ok());
    assert_eq!(
        hearing.typed(6_000, "and again").as_deref(),
        Some("voice1-typed-2")
    );
    let _ = hearing.take();
    hearing.shut(true, 7_000);
    assert_eq!(hearing.typed(8_000, "muted"), None);
    assert!(hearing.take().1.is_empty());
    let mut open = line.clone();
    open.r#final = false;
    assert!(open.check().is_err());
    let mut named = line.clone();
    named.who = Some(1);
    assert!(named.check().is_err());
}

/// Words of self-harm say so on the line itself, heard or typed, so no reader
/// of the words keeps them; any other line says nothing of it.
#[test]
fn a_line_of_self_harm_says_it_is_one() {
    let mut hearing = Hearing::new("w");
    hearing.activity(&activity(3, true, S), S);
    hearing.words(3, "Whatever, I wish I was dead", 2 * S);
    hearing.typed(3 * S, "I wish I was dead");
    hearing.typed(4 * S, "what's the weather");
    let (_, lines) = hearing.take();
    let care: Vec<_> = lines
        .iter()
        .filter(|line| line.r#final)
        .map(|line| (line.care, line.harm))
        .collect();
    let (harm, none) = ((true, true), (false, false));
    assert_eq!(care, [harm, harm, none], "{lines:?}");
}

/// What the voice itself takes a line for is what the line says: "who can I
/// call?" soon after words of harm belongs to that care turn, though it says no
/// harm, and the lamp's own care line heard back is neither.
#[test]
fn a_line_says_of_care_what_the_voice_takes_it_for() {
    use crate::care_line::{Care, CareLines};
    let care = Care::new(CareLines::shipped(), None, "en");
    let now = std::time::Instant::now();
    let asks = "who can I call?";
    let own = care.line();
    let before = care.of_words(asks, now);
    care.mark(now, false);
    care.said(&own, now);
    let told = [
        (
            78_201,
            "I wish I was dead",
            care.of_words("I wish I was dead", now),
        ),
        (78_202, asks, care.of_words(asks, now)),
        (78_203, own.as_str(), care.of_words(&own, now)),
        (78_204, asks, before),
    ];
    let mut hearing = Hearing::new("w");
    for (at, (request, words, heard)) in (1..).zip(told) {
        super::care(request, heard);
        hearing.activity(&activity(request, true, at * S), at * S);
        hearing.words(request, words, at * S + 1);
    }
    let (_, lines) = hearing.take();
    let said: Vec<_> = lines
        .iter()
        .filter(|line| line.r#final)
        .map(|line| (line.care, line.harm))
        .collect();
    let (harm, turn, none) = ((true, true), (true, false), (false, false));
    assert_eq!(said, [harm, turn, none, none]);
}

/// The rest ends with what comes and never with a look at the clock: words
/// told, a line to say again and a message on the bus each end one that
/// would last a minute. With nothing, it lasts as long as it is given.
#[test]
fn the_rest_ends_as_something_comes() {
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    let root = std::path::PathBuf::from(format!("/tmp/vhr-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut heard = bus
        .subscribe_typed(PersonActivity::TOPIC, "test_wakes", PersonActivity::TYPE)
        .unwrap();
    let told = Arc::new(Told::default());
    let minute = Duration::from_secs(60);
    type Comes = Box<dyn FnOnce() + Send>;
    let (words, again, on_the_bus) = (told.clone(), told.clone(), bus.clone());
    let comes: [Comes; 3] = [
        Box::new(move || words.tell(1, "good morning")),
        Box::new(move || again.say_again()),
        Box::new(move || {
            let mut activities = on_the_bus
                .publisher_declared(
                    PersonActivity::TOPIC,
                    &PersonActivity::declaration(),
                    "voice",
                )
                .unwrap();
            let now = pai_bus::monotonic_us();
            activities
                .publish_json(now, &activity(1, true, now))
                .unwrap();
        }),
    ];
    for (at, come) in comes.into_iter().enumerate() {
        let begun = Instant::now();
        let comer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            come();
        });
        told.rest(&[&heard], minute);
        assert!(begun.elapsed() < minute / 2, "case {at}");
        comer.join().unwrap();
        while heard.recv(Duration::ZERO).unwrap().is_some() {}
    }
    let begun = Instant::now();
    told.rest(&[&heard], Duration::from_millis(30));
    assert!(begun.elapsed() >= Duration::from_millis(30));
    let _ = std::fs::remove_dir_all(&root);
}

/// A stop is told apart from a line said after it by when that line began.
#[test]
fn when_a_line_began_is_known_by_its_id() {
    let line = |line: &str, start_us: u64| HearingLine {
        line: line.to_owned(),
        r#final: true,
        called: not_called(),
        who: None,
        face: None,
        faced: false,
        start_us,
        words: None,
        until_us: None,
        person_sure: None,
        sound: None,
        opened: None,
        care: false,
        harm: false,
        cut_answer: false,
        words_unknown: false,
        again: None,
    };
    let id = format!("began{}-line-1", std::process::id());
    assert_eq!(began(&id), None);
    keep_began(&line(&id, 7));
    keep_began(&line(&format!("{id}0"), 9));
    assert_eq!(began(&id), Some(7));
}

/// A typed line the thread doesn't come to is refused, and no longer there to be said later: typed
/// again, it is answered once.
#[test]
fn a_typed_line_nobody_came_to_is_taken_back() {
    let told = Told::default();
    assert!(typed_line_by(&told, 5_000, "do a happy wiggle").is_err());
    assert!(told.typed.lock().unwrap().is_empty());
}

/// All that was said up to a pause is told with since when they are quiet, by
/// the very time it was asked with, and again when the line is placed on a face
/// or called; no longer once they speak again.
#[test]
fn an_open_line_says_since_when_its_person_is_quiet() {
    let mut hearing = Hearing::new("t");
    let said = |hearing: &mut Hearing| -> Vec<(Option<String>, Option<u64>)> {
        let lines = hearing.take().1;
        assert!(
            lines
                .iter()
                .all(|line| line.check().is_ok() && !line.r#final)
        );
        lines
            .into_iter()
            .map(|line| (line.words, line.until_us))
            .collect()
    };
    hearing.activity(&activity(7, true, S), S);
    said(&mut hearing);
    hearing.so_far(7, "Set a timer for", None);
    assert_eq!(said(&mut hearing), [(Some("Set a timer for".into()), None)]);
    hearing.activity(&activity(7, false, 1_200 * MS), 1_200 * MS);
    // The same words, now known to be all of them. Before the line was
    // noticed, for a very short one.
    hearing.so_far(7, "Set a timer for", Some(990_000));
    hearing.so_far(7, "Set a timer for", Some(990_000));
    assert_eq!(
        said(&mut hearing),
        [(Some("Set a timer for".into()), Some(990_000))]
    );
    hearing.activity(&activity(7, true, 1_500 * MS), 1_500 * MS);
    said(&mut hearing);
    hearing.so_far(7, "Set a timer for ten minutes", None);
    assert_eq!(
        said(&mut hearing),
        [(Some("Set a timer for ten minutes".into()), None)]
    );
}
