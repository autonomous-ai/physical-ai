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
    // The verdict: answered with no name or touch is the window's.
    hearing.verdict(
        &VoiceTurn {
            request: 7,
            verdict: TurnVerdict::Answered,
        },
        2_700 * MS,
    );
    let (_, lines) = hearing.take();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].r#final);
    assert_eq!(
        lines[0].called,
        Called {
            open: true,
            why: Some(CalledWhy::Window)
        }
    );
    assert!(lines[0].check().is_ok());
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
        hearing.heard(
            &Speech {
                text: String::new(),
                finished: true,
                locale: None,
                request: Some(3),
            },
            7 * S,
        );
        hearing.verdict(
            &VoiceTurn {
                request: 3,
                verdict: TurnVerdict::Answered,
            },
            7 * S,
        );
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

#[test]
fn held_back_or_no_verdict_is_a_line_not_said_to_the_lamp() {
    let mut hearing = Hearing::new("t");
    hearing.name_heard(S);
    hearing.activity(&activity(1, true, S), S);
    hearing.voice_state(
        &VoiceState {
            state: Voice::Resting,
        },
        2 * S,
    );
    hearing.verdict(
        &VoiceTurn {
            request: 1,
            verdict: TurnVerdict::HeldBack,
        },
        2 * S,
    );
    let (_, lines) = hearing.take();
    assert_eq!(
        lines.last().map(|l| (l.r#final, l.called.open)),
        Some((true, false))
    );
    // No verdict: said as not called once it has waited 3 s, and only then.
    hearing.activity(&activity(2, true, 10 * S), 10 * S);
    hearing.voice_state(
        &VoiceState {
            state: Voice::Resting,
        },
        11 * S,
    );
    hearing.take();
    hearing.tick(11 * S + VERDICT_WAIT_US - 1);
    assert!(hearing.take().1.is_empty());
    hearing.tick(11 * S + VERDICT_WAIT_US);
    let (_, lines) = hearing.take();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].r#final && !lines[0].called.open);
}

#[test]
fn words_heard_whole_or_a_voice_gone_quiet_end_the_line() {
    let mut hearing = Hearing::new("t");
    hearing.activity(&activity(5, true, S), S);
    hearing.heard(
        &Speech {
            text: String::new(),
            finished: false,
            locale: None,
            request: Some(5),
        },
        S + 200 * MS,
    );
    assert!(
        hearing.take().0.iter().all(|t| t.state != TurnState::Ended),
        "not yet whole"
    );
    hearing.heard(
        &Speech {
            text: String::new(),
            finished: true,
            locale: None,
            request: Some(5),
        },
        S + 400 * MS,
    );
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

/// A name heard after a line ended, while it waits for its verdict, is the
/// next line's: the answered line is the window's, not called by the name.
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
    hearing.verdict(
        &VoiceTurn {
            request: 1,
            verdict: TurnVerdict::Answered,
        },
        4 * S,
    );
    let (_, lines) = hearing.take();
    assert_eq!(
        lines.last().map(|l| (l.r#final, l.called)),
        Some((
            true,
            Called {
                open: true,
                why: Some(CalledWhy::Window)
            }
        ))
    );
}

/// The voice's own thread on a bus (`run`): its activity speaking, pausing
/// and gone quiet, and its verdict, are said as the contract's `hearing/turn`
/// (speaking, pausing, ended, one line id) and `hearing/line` (as it opens,
/// and final, called), all under the voice's name.
#[test]
fn the_voices_thread_says_the_turn_and_the_line_under_its_own_name() {
    use pai_msgs::{HearingLine, HearingTurn, TurnState, TurnVerdict, VoiceTurn};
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
    let mut verdicts = bus
        .publisher_declared(VoiceTurn::TOPIC, &VoiceTurn::declaration(), "voice")
        .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let thread = {
        let (bus, stop) = (bus.clone(), stop.clone());
        std::thread::spawn(move || super::run(&bus, &stop))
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
    verdicts
        .publish_json(
            pai_bus::monotonic_us(),
            &VoiceTurn {
                request: 4,
                verdict: TurnVerdict::Answered,
            },
        )
        .unwrap();
    listen(500, None, &mut turns, &mut lines);
    stop.store(true, Ordering::Relaxed);
    thread.join().unwrap().unwrap();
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
    assert!(lines[1].called.open, "answered: said to the lamp");
    let _ = std::fs::remove_dir_all(&root);
}
