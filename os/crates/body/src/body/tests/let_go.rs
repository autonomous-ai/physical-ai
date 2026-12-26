//! A raised arm is never let go (#12964): what the arm does as a run ends, for every kind of `Stop`.
use super::*;

/// How a raised arm came down.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Down {
    /// Folded by its motors, and all five let go there.
    Folded,
    /// The elbow gave up: let go, and once it was down the shoulder lowered by
    /// its motor, and the other four let go there.
    ElbowLimp,
    /// The shoulder gave up: the elbow brought down by its motor, then all let go.
    ElbowDriven,
    /// The elbow was not seen to come down: the shoulder still holds.
    Holding,
}

/// How the arm of `lamp` came down, as [`Down`] names it, by where the shoulder
/// and the elbow were as the torque of each first went off.
fn came_down(lamp: &Lamp) -> String {
    let let_go = |id: u8| {
        (lamp.registers.iter().zip(&lamp.register_positions))
            .find(|((to, address, data), _)| (*to, *address, data.as_slice()) == (id, 40, &[0]))
            .map(|(_, at)| [at[1], at[2]])
    };
    let down_at = |at: [u16; 2]| {
        [
            at[0] <= 2_050 + ARM_LET_GO_NEAR,
            at[1] <= 2_047 + ARM_LET_GO_NEAR,
        ]
    };
    let (elbow, shoulder) = (let_go(3).map(down_at), let_go(2).map(down_at));
    match (elbow, shoulder, lamp.servos[1].torque) {
        (Some([true, true]), Some([true, true]), 0) => "Folded".to_owned(),
        (Some([_, false]), Some([true, true]), 0) => "ElbowLimp".to_owned(),
        (Some([false, true]), Some([false, true]), 0) => "ElbowDriven".to_owned(),
        (_, None, 1) => "Holding".to_owned(),
        _ => format!("DROPPED at {:?}, {:?}", let_go(3), let_go(2)),
    }
}

type Trouble = fn(&mut Lamp, Duration);

/// Every kind of [`Stop`] that ends the run of a standing lamp, by what
/// brings it about at a given time, what it is called, and how the arm
/// comes down. `Drift` ends only the run of a lamp that doesn't stand;
/// `Window`, `Refused` and `Overload` have tests of their own below.
const TROUBLES: [(&str, &str, Down, Trouble); 14] = [
    (
        "a head joint loaded for good",
        "Load",
        Down::Folded,
        |lamp, at| {
            lamp.strains = vec![(at, Duration::from_secs(90), PITCH, 990)];
        },
    ),
    (
        "the elbow loaded for good",
        "Load",
        Down::ElbowLimp,
        |lamp, at| {
            lamp.strains = vec![(at, Duration::from_secs(90), 2, 990)];
        },
    ),
    (
        "the base held away",
        "Tracking",
        Down::Folded,
        |lamp, at| {
            lamp.hand = Some((at, Duration::from_secs(90), YAW, 2_215.0));
        },
    ),
    (
        "the elbow held up",
        "Tracking",
        Down::Holding,
        |lamp, at| {
            lamp.hand = Some((at, Duration::from_secs(90), 2, 2_900.0));
        },
    ),
    ("the head flagged", "Status", Down::Folded, |lamp, at| {
        lamp.event = Some((at, PITCH, Event::Flag(0x20)));
    }),
    (
        "the elbow flagged",
        "Status",
        Down::ElbowLimp,
        |lamp, at| {
            lamp.event = Some((at, 2, Event::Flag(0x20)));
        },
    ),
    (
        "the shoulder flagged",
        "Status",
        Down::ElbowDriven,
        |lamp, at| {
            lamp.event = Some((at, 1, Event::Flag(0x20)));
        },
    ),
    ("the head hot", "Temperature", Down::Folded, |lamp, at| {
        lamp.heats = vec![(at, PITCH, 75)];
    }),
    (
        "the wire silent for good",
        "Bus",
        Down::Holding,
        |lamp, at| {
            lamp.silent_from = Some(at);
        },
    ),
    (
        "the wire silent for a while",
        "Bus",
        Down::Folded,
        |lamp, at| {
            lamp.silent_from = Some(at);
            lamp.silent_until = Some(at + Duration::from_millis(700));
        },
    ),
    (
        "the head's place unreadable",
        "BadRead",
        Down::Folded,
        |lamp, at| {
            lamp.misreads = vec![(at, PITCH, 37_639, u8::MAX); 12];
        },
    ),
    (
        "the elbow's place unreadable",
        "BadRead",
        Down::Folded,
        |lamp, at| {
            lamp.misreads = vec![(at, 2, 37_639, u8::MAX); 12];
        },
    ),
    (
        "the shoulder's place unreadable",
        "BadRead",
        Down::Folded,
        |lamp, at| {
            lamp.misreads = vec![(at, 1, 37_639, u8::MAX); 12];
        },
    ),
    (
        "the head's heat unreadable",
        "BadTemperature",
        Down::Folded,
        |lamp, at| {
            lamp.flicker = Some((at, PITCH, by_turns(9_000), 0));
        },
    ),
];

/// The arm is never let go up: a lamp that stands, or is in the middle of a
/// quick move, keeps its last goals at any surprise, folds down and is let go
/// there; one that cannot fold lets its elbow down before its shoulder, and
/// holds on if it does not see it come down. The report keeps the reason.
#[test]
fn a_raised_arm_is_never_let_go_whatever_ends_the_run() {
    let ms = Duration::from_millis;
    // Standing still, and in the middle of two quick moves.
    let moments: [(&str, &'static Clip, Duration, Duration); 3] = [
        ("standing", &clips::EXCITED, ms(200_000), ms(8_000)),
        ("excited", &clips::EXCITED, ms(8_000), ms(9_000)),
        ("laughing", &clips::LAUGH, ms(8_000), ms(8_700)),
    ];
    let mut wrong = Vec::new();
    for (name, kind, down, trouble) in TROUBLES {
        for (moment, clip, asked, at) in moments {
            let (report, lamp, _) = gesture_run(clip, asked, 60, |lamp| {
                lamp.limp_falls = true;
                trouble(lamp, at);
            });
            let what = format!("{name}, {moment}");
            assert!(report.stood, "{what}: {report:?}");
            let came = came_down(&lamp);
            let ended = format!("{:?}", report.stop);
            if came != format!("{down:?}") || !ended.starts_with(kind) {
                wrong.push(format!("{what}: {came}, not {down:?}; ended on {ended}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}\n", wrong.join("\n"));
}

/// An arm goal refused at the wire (09:35 on 26 Dec: 3024, two past the
/// elbow's window) ends the run; the arm is folded and then let go.
#[test]
fn an_arm_goal_refused_folds_the_arm_before_it_is_let_go() {
    let (mut lamp, mut clock) = folded(Duration::from_secs(60));
    lamp.arm_moves = true;
    lamp.limp_falls = true;
    for (index, at) in [(1usize, 2_696.0f32), (2, 3_020.0)] {
        let servo = &mut lamp.servos[index];
        (servo.position, servo.goal, servo.status) = (at, at as u16, 0);
    }
    let up = standing(100, 60);
    let limits = Limits::FOLDED;
    let mut report = BodyReport {
        stop: Stop::Window {
            joint: 3,
            goal: 3_024,
            window: (1_627, 3_022),
            from: 3_020,
        },
        ..spare_report()
    };
    {
        let mut bus = Bus::new(&mut lamp, &mut clock, Some(up));
        report.last = Some(bus.samples().unwrap());
        bus.send_goals(HOME, Some([2_696, 3_020])).unwrap();
        let mut seen = 0;
        let ended = report.stop.clone();
        put_down(&mut bus, &mut report, &limits, up, &ended, &mut |_| {
            seen += 1
        });
        assert!(seen > 50, "watched while it folds: {seen}");
        let_go_at_end(&mut bus, &mut report, Some(up), &mut |_| {});
    }
    assert!(matches!(report.stop, Stop::Window { goal: 3_024, .. }));
    assert_folded_then_let_go(&lamp);
}

/// Started again while it stands (a restart after a surprise) with a head
/// joint hot, or loaded: it folds first, and is refused and let go folded.
#[test]
fn found_standing_with_its_head_hot_or_loaded_it_folds_before_it_is_let_go() {
    for (what, load, temperature) in [("hot", 20, 70), ("loaded", 400, 45)] {
        let (mut lamp, mut clock) = folded(Duration::from_secs(40));
        lamp.arm_moves = true;
        lamp.limp_falls = true;
        for (index, at) in [(1usize, 2_650.0f32), (2, 2_600.0), (PITCH, 1_900.0)] {
            let servo = &mut lamp.servos[index];
            (servo.position, servo.goal, servo.status) = (at, at as u16, 0);
        }
        (lamp.servos[PITCH].load, lamp.servos[PITCH].temperature) = (load, temperature);
        let report = run_standing(
            &mut lamp,
            &mut clock,
            Limits::FOLDED,
            Some(HOME),
            Some(standing(100, 60)),
            || Some((Mood::Resting, 0)),
            |_| {},
        );
        assert!(
            matches!(&report.stop, Stop::Refused { why } if why.contains("wrist_pitch")),
            "{what}: {report:?}"
        );
        assert_folded_then_let_go(&lamp);
    }
}

/// A second joint gives up while the arm already comes down for something
/// else (Reviewer 4 on #12964): the way down is chosen anew. In the run's own
/// fold, in the one after it, and in that of a start that was refused. The
/// first reason is kept, and the shoulder is never moved by its motor while a
/// limp elbow is still up.
#[test]
fn a_second_joint_that_gives_up_on_the_way_down_is_asked_not_the_first_reason() {
    let ms = Duration::from_millis;
    let firsts: [(&str, &str, Trouble, Duration); 3] = [
        // Judged hot a second after it is.
        (
            "in the run",
            "Temperature",
            |lamp, at| lamp.heats = vec![(at, PITCH, 75)],
            ms(1_500),
        ),
        (
            "after it",
            "BadRead",
            |lamp, at| lamp.misreads = vec![(at, PITCH, 37_639, u8::MAX); 12],
            ms(560),
        ),
        (
            "after a silent wire",
            "Bus",
            |lamp, at| {
                lamp.silent_from = Some(at);
                lamp.silent_until = Some(at + Duration::from_millis(700));
            },
            ms(1_300),
        ),
    ];
    let mut wrong = Vec::new();
    for (name, kind, first, then) in firsts {
        for (second, down) in [(2usize, Down::ElbowLimp), (1, Down::ElbowDriven)] {
            for at in [ms(8_000), ms(9_000)] {
                let asked = if at == ms(8_000) {
                    ms(200_000)
                } else {
                    ms(8_000)
                };
                let (report, lamp, _) = gesture_run(&clips::EXCITED, asked, 60, |lamp| {
                    lamp.limp_falls = true;
                    first(lamp, at);
                    lamp.event = Some((at + then, second, Event::Flag(0x20)));
                });
                let what = format!("{name}, then {second}, at {at:?}");
                let came = came_down(&lamp);
                let ended = format!("{:?}", report.stop);
                if came != format!("{down:?}") || !ended.starts_with(kind) {
                    wrong.push(format!("{what}: {came}, not {down:?}; ended on {ended}"));
                }
                if second == 2 {
                    let goals: Vec<_> = lamp.goal_times.iter().zip(&lamp.goals).collect();
                    let moved =
                        goals
                            .windows(2)
                            .zip(&lamp.goal_positions[1..])
                            .find(|(pair, at_then)| {
                                let shoulder = |write: &Vec<(u8, u16)>| {
                                    write.iter().find(|(id, _)| *id == 2).map(|(_, goal)| *goal)
                                };
                                *pair[1].0 > at + then + ms(60)
                                    && at_then[2] > 2_047 + ARM_LET_GO_NEAR
                                    && shoulder(pair[0].1) != shoulder(pair[1].1)
                            });
                    if let Some((_, at_then)) = moved {
                        wrong.push(format!(
                            "{what}: the shoulder was moved with the elbow at {}",
                            at_then[2]
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}\n", wrong.join("\n"));
}

/// The same while a start that was refused folds the lamp it found standing.
#[test]
fn a_joint_that_gives_up_while_a_refused_start_folds_is_asked_too() {
    for (second, down) in [(2usize, Down::ElbowLimp), (1, Down::ElbowDriven)] {
        let (mut lamp, mut clock) = folded(Duration::from_secs(60));
        lamp.arm_moves = true;
        lamp.limp_falls = true;
        for (index, at) in [(1usize, 2_650.0f32), (2, 2_600.0), (PITCH, 1_900.0)] {
            let servo = &mut lamp.servos[index];
            (servo.position, servo.goal, servo.status) = (at, at as u16, 0);
        }
        lamp.servos[PITCH].status = 0x20;
        lamp.event = Some((Duration::from_millis(900), second, Event::Flag(0x20)));
        let report = run_standing(
            &mut lamp,
            &mut clock,
            Limits::FOLDED,
            Some(HOME),
            Some(standing(100, 60)),
            || Some((Mood::Resting, 0)),
            |_| {},
        );
        assert!(matches!(report.stop, Stop::Refused { .. }), "{report:?}");
        assert_eq!(
            came_down(&lamp),
            format!("{down:?}"),
            "{second}: {report:?}"
        );
    }
}

/// systemd ends a body it hears nothing of for five seconds, and hears it only
/// through `watch`, at most every 2.5 s: so nothing here may be silent longer
/// than that, whatever is waited for.
#[test]
fn every_wait_after_a_run_is_watched() {
    let at = Duration::from_secs(8);
    for (name, _, _, trouble) in TROUBLES {
        let (_, lamp, seen) = gesture_run(&clips::EXCITED, Duration::from_secs(200), 60, |lamp| {
            lamp.limp_falls = true;
            trouble(lamp, at);
        });
        let mut times: Vec<Duration> = seen.iter().map(|step| step.0).collect();
        times.push(lamp.time.get());
        let longest = times
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .max()
            .unwrap();
        assert!(longest < Duration::from_secs(1), "{name}: {longest:?}");
    }
}

/// For `tools/body-study/let_go.py`, which plays it in MuJoCo: everything the
/// body writes when something ends the run at fifty moments of quick moves,
/// one line of JSON each, into the folder named by `PAI_LET_GO`.
#[test]
#[ignore = "writes files for tools/body-study/let_go.py"]
fn what_is_written_when_a_quick_move_is_ended() {
    let folder = std::path::PathBuf::from(std::env::var("PAI_LET_GO").unwrap());
    let ms = Duration::from_millis;
    let clips = [
        &clips::EXCITED,
        &clips::LAUGH,
        &clips::HAPPY,
        &clips::SURPRISED,
        &clips::DANCE_HYPE,
    ];
    let troubles: [(&str, Option<usize>); 3] =
        [("head", None), ("shoulder", Some(1)), ("elbow", Some(2))];
    let mut lines = String::new();
    for clip in clips {
        for moment in 0..10u64 {
            for (name, gave_up) in troubles {
                let at = ms(8_150 + 290 * moment);
                let (report, lamp, _) = gesture_run(clip, ms(8_000), 60, |lamp| {
                    lamp.limp_falls = true;
                    let joint = gave_up.unwrap_or(PITCH);
                    lamp.event = Some((at, joint, Event::Flag(0x20)));
                });
                let goals: Vec<_> = lamp
                    .goal_times
                    .iter()
                    .zip(&lamp.goals)
                    .map(|(at, write)| (at.as_secs_f64(), write))
                    .collect();
                let torque: Vec<_> = lamp
                    .register_times
                    .iter()
                    .zip(&lamp.registers)
                    .filter(|(_, (_, address, _))| *address == 40)
                    .map(|(at, (id, _, data))| (at.as_secs_f64(), id, data[0]))
                    .collect();
                let line = serde_json::json!({
                    "clip": clip.name, "at": at.as_secs_f64(), "trouble": name,
                    "gave_up": gave_up, "goals": goals, "torque": torque,
                    "stop": report.stop,
                });
                lines.push_str(&format!("{line}\n"));
            }
        }
    }
    std::fs::write(folder.join("let_go.jsonl"), lines).unwrap();
}

/// Found standing, and ended before its first step, when nothing it read is
/// kept yet: the servos do not keep the force limit they are given. Folded
/// first; with a wire that falls silent as it does, the shoulder keeps holding.
#[test]
fn found_standing_and_ended_at_its_start_the_arm_is_not_let_go_up() {
    for silent in [false, true] {
        let (mut lamp, mut clock) = folded(Duration::from_secs(60));
        lamp.arm_moves = true;
        lamp.limp_falls = true;
        for (index, at) in [(1usize, 2_650.0f32), (2, 2_600.0), (PITCH, 1_900.0)] {
            let servo = &mut lamp.servos[index];
            (servo.position, servo.goal, servo.status) = (at, at as u16, 0);
        }
        for servo in &mut lamp.servos {
            servo.keeps_force = false;
        }
        // As the fold after it begins.
        lamp.silent_from = silent.then_some(Duration::from_millis(12));
        let report = run_standing(
            &mut lamp,
            &mut clock,
            Limits {
                force: Some(600),
                ..Limits::FOLDED
            },
            Some(HOME),
            Some(standing(100, 60)),
            || Some((Mood::Resting, 0)),
            |_| {},
        );
        assert!(report.found.is_none(), "it ended before that: {report:?}");
        assert!(matches!(report.stop, Stop::Bus { .. }), "{report:?}");
        if silent {
            assert!(report.kept_holding, "{report:?}");
            assert_eq!(lamp.servos[1].torque, 1, "{:?}", lamp.registers);
        } else {
            assert_folded_then_let_go(&lamp);
        }
    }
}
