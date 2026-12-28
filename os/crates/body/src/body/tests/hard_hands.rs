//! Twenty hard cases for "you put a hand on it, and it stops" (#12964): what a hand on a moving joint does to its motor,
//! and what a move does to it with nobody there. The fake motor pays for turning and for getting faster as the films say; it
//! can't show a hand that carries the joint along, as it knows no load for that.
use super::*;

/// What a joint reads at rest, by where it is.
type Weighs = fn(f32) -> f32;

/// What one joint's motor pays, and what is done to it.
#[derive(Clone)]
struct Case {
    name: &'static str,
    joint: usize,
    clip: &'static Clip,
    /// Load at rest, for a count a second, for a count a second gained in a second.
    costs: (f32, f32, f32),
    cap: f32,
    uneven: f32,
    /// From when after the move begins, for how long, the load it adds, the share of its speed it leaves.
    hand: Option<(u64, u64, f32, f32)>,
    /// A second clip asked this long after the first, which plays on.
    then: Option<(u64, &'static Clip)>,
    /// The servo's fastest, counts a second; 0 as it is.
    slow: u16,
    lost: bool,
    sticks: Option<(f32, f32)>,
    /// How far the arm comes behind its goals, s.
    lags: f32,
    /// What it reads at rest by where it is.
    weighs: Option<Weighs>,
}

/// How one case went.
#[derive(Debug, Default)]
struct Went {
    /// First said as a hand, after the hand came (or the move began, with nobody there).
    felt: Option<i64>,
    fate: Option<&'static str>,
    /// How often the joint was given way after the first time.
    again: u16,
    /// How often the head and base were let go for a hand that stayed (`limp`).
    let_go: u16,
    stop: String,
    peak: u16,
    /// The most an arm goal was sent back, or changed its speed, in one step of 20 ms once the move had begun.
    arm_back: f32,
    arm_jerk: f32,
    /// How far an arm goal went on the way it had after the hand was felt, counts.
    ran_on: f32,
    /// How long after the hand went a hand was still said, ms.
    still_said: i64,
    /// How far the joint is from where it stood before the move, at the end.
    off: f32,
}

/// `below`: what the head's motor reads as it goes down onto a hand.
fn play(case: &Case, below: Option<f32>) -> Went {
    play_with(case, below, false)
}

/// `limp`: as a lamp runs, which lets go of a head still pushed a second on.
fn play_with(case: &Case, below: Option<f32>, limp: bool) -> Went {
    let ms = Duration::from_millis;
    let (mut lamp, mut clock) = folded(Duration::from_secs(24));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    lamp.may_take_hold = limp;
    lamp.costs = Some((case.joint, case.costs.0, case.costs.1));
    (lamp.starting, lamp.load_cap, lamp.uneven) = (case.costs.2, Some(case.cap), case.uneven);
    if case.slow > 0 {
        lamp.climb = Some((case.joint, f32::from(case.slow)));
    }
    // Only one that holds it still is under it.
    lamp.held_below = below.filter(|_| case.hand.is_some_and(|(_, _, _, share)| share == 0.0));
    lamp.sticks = case.sticks;
    lamp.arm_lags = case.lags;
    lamp.weighs = case.weighs;
    let begins = ms(11_500);
    let from = case.hand.map(|(at, ..)| begins + ms(at));
    let gone = case.hand.map(|(at, long, ..)| begins + ms(at + long));
    lamp.against = case
        .hand
        .map(|(at, long, more, share)| (begins + ms(at), begins + ms(at + long), more, share));
    if case.lost {
        lamp.lost_reads = vec![(56, 0)];
        lamp.misreads = (0..24u64)
            .map(|n| (begins + ms(n * 130), case.joint, 37_639, 1))
            .collect();
    }
    let (time, seen_at) = (clock.time.clone(), clock.time.clone());
    let before = Rc::new(Cell::new(0.0f32));
    // Long after the move, before the run folds the lamp.
    let after = Rc::new(Cell::new(0.0f32));
    let ends = after.clone();
    let (keeps, joint) = (
        before.clone(),
        COMMANDED
            .iter()
            .position(|it| it.index() == case.joint)
            .unwrap(),
    );
    let mut asked = [false; 2];
    let mut went = Went::default();
    let (clip, then) = (case.clip, case.then);
    let report = run_arbitrated(
        &mut lamp,
        &mut clock,
        Limits {
            give_way: Some(GiveWay::Return),
            force: Some(600),
            limp,
            ..gesture_limits()
        },
        Some(HOME),
        Some(standing(100, 60)),
        None,
        || Some((Mood::Listening, 0)),
        move || {
            let first = !asked[0] && time.get() >= begins;
            asked[0] |= first;
            let second = then.filter(|(at, _)| !asked[1] && time.get() >= begins + ms(*at));
            asked[1] |= second.is_some();
            let asked = Asked {
                gesture: first.then_some(clip).or(second.map(|(_, clip)| clip)),
                ..Asked::default()
            };
            (asked, Priority::Person)
        },
        |glimpse| {
            for (_, fate) in glimpse.gesture_fates {
                went.fate = Some(fate);
            }
            if seen_at.get() < begins {
                keeps.set(f32::from(glimpse.positions[joint]));
            }
            if seen_at.get() < ms(23_500) {
                ends.set(f32::from(glimpse.positions[joint]));
            }
            if glimpse.hand
                && let Some(gone) = gone
                && seen_at.get() > gone
            {
                went.still_said = (seen_at.get() - gone).as_millis() as i64;
            }
            if glimpse.hand && seen_at.get() >= begins {
                let since = from.unwrap_or(begins).as_millis() as i64;
                went.felt
                    .get_or_insert(seen_at.get().as_millis() as i64 - since);
            }
        },
    );
    let arm: Vec<(Duration, [f32; 2])> = lamp
        .goal_times
        .iter()
        .zip(&lamp.goals)
        .filter(|(at, write)| **at >= begins && write.iter().any(|(id, _)| *id == 2))
        .map(|(at, write)| {
            (
                *at,
                [Joint::BasePitch, Joint::ElbowPitch].map(|joint| f32::from(goal_of(write, joint))),
            )
        })
        .collect();
    if let (Some(felt), Some(from)) = (went.felt, from) {
        let felt = from + Duration::from_millis(felt.max(0) as u64);
        let next = arm.partition_point(|(at, _)| *at <= felt).max(2);
        for joint in 0..2 {
            let (was, is) = (arm[next - 2].1[joint], arm[next - 1].1[joint]);
            let way = (is - was).signum();
            // Past where it is, or past its pose if it was on its way there: home is no running on.
            let pose = f32::from(standing(100, 60).pose[3 + joint]);
            let from = (way * is).max(way * pose);
            let farther = arm[next..].iter().map(|(_, goal)| way * goal[joint] - from);
            let farthest = farther.take(40).fold(0.0, f32::max);
            went.ran_on = went.ran_on.max(farthest);
        }
    }
    for three in arm.windows(3) {
        if three[2].0 - three[0].0 > ms(50) {
            continue;
        }
        for (joint, _) in ARM.iter().enumerate() {
            let [first, then] = [0, 1].map(|at| three[at + 1].1[joint] - three[at].1[joint]);
            went.arm_jerk = went.arm_jerk.max((then - first).abs());
            if first * then < 0.0 {
                went.arm_back = went.arm_back.max(then.abs());
            }
        }
    }
    went.off = after.get() - before.get();
    went.again = report.eased.iter().sum::<u16>().saturating_sub(1);
    went.let_go = report.released_by_hand.iter().sum();
    went.stop = format!("{:?}", report.stop);
    went.peak = report.peak_load.iter().copied().max().unwrap_or(0);
    went
}

const PITCH_AS_IT_IS: (f32, f32, f32) = (130.0, 0.29, 0.0175);
const ROLL_AS_IT_IS: (f32, f32, f32) = (40.0, 0.29, 0.006);
const BASE_AS_IT_IS: (f32, f32, f32) = (40.0, 0.27, 0.0072);

fn cases() -> Vec<Case> {
    let pitch = Case {
        name: "",
        joint: PITCH,
        clip: &clips::STRETCHING,
        costs: PITCH_AS_IT_IS,
        cap: 600.0,
        uneven: 0.0,
        hand: None,
        then: None,
        slow: 0,
        lost: false,
        sticks: None,
        lags: 0.0,
        weighs: None,
    };
    let quick = Case {
        clip: &clips::EXCITED,
        ..pitch.clone()
    };
    let roll = Case {
        joint: ROLL,
        clip: &clips::DANCE_GROOVE,
        costs: ROLL_AS_IT_IS,
        ..pitch.clone()
    };
    let base = Case {
        joint: YAW,
        clip: &clips::HEADSHAKE,
        costs: BASE_AS_IT_IS,
        ..pitch.clone()
    };
    vec![
        // Nobody there.
        Case {
            name: "nobody, as it is",
            ..pitch.clone()
        },
        Case {
            name: "nobody, a quick move",
            ..quick.clone()
        },
        Case {
            name: "nobody, stiff: turning costs 0.40",
            costs: (130.0, 0.40, 0.0175),
            ..quick.clone()
        },
        Case {
            name: "nobody, stiff from the cold: 165 at rest",
            costs: (165.0, 0.35, 0.0175),
            ..quick.clone()
        },
        Case {
            name: "nobody, starting costs twice",
            costs: (130.0, 0.29, 0.035),
            ..quick.clone()
        },
        Case {
            name: "nobody, readings go up and down by 60",
            uneven: 60.0,
            ..quick.clone()
        },
        Case {
            name: "nobody, a weak motor, 200 counts a second",
            slow: 200,
            ..quick.clone()
        },
        Case {
            name: "nobody, a bad read every 0.13 s",
            lost: true,
            ..quick.clone()
        },
        Case {
            name: "nobody, a second move asked meanwhile",
            then: Some((700, &clips::NOD)),
            ..quick.clone()
        },
        Case {
            name: "nobody, the base in a headshake",
            ..base.clone()
        },
        // A hand.
        Case {
            name: "a firm hand that holds it",
            hand: Some((1_000, 3_000, 150.0, 0.0)),
            ..pitch.clone()
        },
        Case {
            name: "a soft hand: slower by a fifth, +60",
            hand: Some((1_000, 3_000, 60.0, 0.8)),
            ..pitch.clone()
        },
        Case {
            name: "two fingers on the rim, the roll at 0.6, +70",
            hand: Some((1_000, 3_000, 70.0, 0.6)),
            ..roll.clone()
        },
        Case {
            name: "a hand on it as the move begins",
            hand: Some((0, 3_000, 150.0, 0.0)),
            ..quick.clone()
        },
        Case {
            name: "a tap: lets go after 0.1 s",
            hand: Some((1_000, 100, 200.0, 0.2)),
            ..pitch.clone()
        },
        Case {
            name: "a cloth: drags all the time, +40",
            hand: Some((0, 6_000, 40.0, 0.95)),
            ..pitch.clone()
        },
        Case {
            name: "a hand, readings going up and down by 60",
            uneven: 60.0,
            hand: Some((1_000, 3_000, 150.0, 0.0)),
            ..pitch.clone()
        },
        Case {
            name: "a hand on a weak motor that gives 300",
            cap: 300.0,
            hand: Some((1_000, 3_000, 150.0, 0.0)),
            ..pitch.clone()
        },
        Case {
            name: "a hand on a quick move",
            hand: Some((600, 2_500, 150.0, 0.0)),
            ..quick.clone()
        },
        Case {
            name: "a hand on the turning base",
            hand: Some((500, 3_000, 200.0, 0.0)),
            ..base.clone()
        },
        Case {
            name: "a hand, a second move asked meanwhile",
            hand: Some((900, 2_500, 150.0, 0.0)),
            then: Some((700, &clips::NOD)),
            ..quick
        },
    ]
}

#[test]
#[ignore = "says how each went"]
fn how_each_hard_hand_went() {
    for case in cases() {
        println!("CASE {:46} {:?}", case.name, play(&case, Some(300.0)));
    }
}

/// How much load a hand has to add to be felt within a second, by how much of its speed it leaves the joint.
#[test]
#[ignore = "says how each went"]
fn how_soft_a_hand_is_felt() {
    let all = cases();
    let find = |name: &str| all.iter().find(|case| case.name == name).unwrap().clone();
    for (what, case) in [
        ("pitch, up", find("a firm hand that holds it")),
        ("roll", find("two fingers on the rim, the roll at 0.6, +70")),
        ("base", find("a hand on the turning base")),
    ] {
        for share in [0.0, 0.5, 0.8] {
            let least = (0..=300).step_by(10).find(|added| {
                let mut case = case.clone();
                case.hand = Some((1_000, 2_500, *added as f32, share));
                play(&case, None)
                    .felt
                    .is_some_and(|ms| (0..=1_000).contains(&ms))
            });
            println!("SOFT {what:10} leaves {share} of its speed: felt from {least:?}");
        }
    }
}

/// The laptop team's two (#12964): a joint that sticks with nobody there, at the loads real lamps showed; and a hand that
/// holds a joint for a second in the middle of a move and goes away.
#[test]
#[ignore = "says how each went"]
fn how_a_sticking_joint_and_a_hand_that_goes_away_went() {
    let all = cases();
    let find = |name: &str| all.iter().find(|case| case.name == name).unwrap().clone();
    let moves: [&'static Clip; 10] = [
        &clips::EXCITED,
        &clips::LAUGH,
        &clips::HAPPY,
        &clips::SURPRISED,
        &clips::DANCE_HYPE,
        &clips::DANCE_GROOVE,
        &clips::HEADSHAKE,
        &clips::STRETCHING,
        &clips::NOD,
        &clips::CONFUSED,
    ];
    let joints = [
        ("pitch", "nobody, a quick move", 150.0),
        (
            "roll",
            "two fingers on the rim, the roll at 0.6, +70",
            250.0,
        ),
        ("base", "nobody, the base in a headshake", 250.0),
    ];
    for (by, per) in [(8.0, 11.0), (8.0, 16.0), (12.0, 16.0), (20.0, 13.0)] {
        let hands = joints.map(|(_, name, _)| {
            moves
                .iter()
                .filter(|clip| {
                    let case = Case {
                        clip,
                        hand: None,
                        sticks: Some((by, per)),
                        ..find(name)
                    };
                    let went = play(&case, None);
                    if went.stop != "Cancelled" {
                        println!("STICKS {} {name}: the run ended, {}", clip.name, went.stop);
                    }
                    went.felt.is_some()
                })
                .count()
        });
        println!(
            "STICKS by {by}, {per} a count: a hand said in {hands:?} of {} moves (pitch, roll, base)",
            moves.len()
        );
    }
    let most = |went: &[Went], of: fn(&Went) -> f32| went.iter().map(of).fold(0.0, f32::max);
    for lags in [0.0, 0.06, 0.1] {
        for (joint, name, added) in joints {
            let [held, alone] = [Some((700, 1_000, added, 0.0)), None].map(|hand| {
                moves
                    .iter()
                    .map(|clip| {
                        play(
                            &Case {
                                clip,
                                hand,
                                lags,
                                ..find(name)
                            },
                            Some(300.0),
                        )
                    })
                    .collect::<Vec<_>>()
            });
            println!(
                "GOES {joint:6} the arm {lags} s behind: felt in {} of {}, at most {:.0} counts off after it (alone {:.0}); the arm's goal back by at most {:.0} (alone {:.0}), its speed changed by at most {:.0} a step (alone {:.0})",
                held.iter().filter(|went| went.felt.is_some()).count(),
                held.len(),
                most(&held, |went| went.off.abs()),
                most(&alone, |went| went.off.abs()),
                most(&held, |went| went.arm_back),
                most(&alone, |went| went.arm_back),
                most(&held, |went| went.arm_jerk),
                most(&alone, |went| went.arm_jerk),
            );
        }
    }
}

/// With nobody there no move is taken for a hand, whatever its motor pays; and a firm hand is felt within 0.3 s, put on at
/// every fifth of a second of a move. On its way down the head pushes onto a hand, and feels it only where its motor reads
/// over its 240 for it: at 200 it takes up to two seconds, until the head turns up again.
#[test]
fn nobody_is_no_hand_and_a_firm_one_is_felt_at_any_moment() {
    let all = cases();
    for case in all.iter().filter(|case| case.name.starts_with("nobody")) {
        let went = play(case, None);
        assert!(
            went.felt.is_none() && went.stop == "Cancelled",
            "{}: {went:?}",
            case.name
        );
    }
    let find = |name: &str| all.iter().find(|case| case.name == name).unwrap().clone();
    let late = |name: &str, added: f32, below: f32| {
        (0..2_500u64)
            .step_by(200)
            .filter(|at| {
                let mut case = find(name);
                case.hand = Some((*at, 2_500, added, 0.0));
                let felt = play(&case, Some(below)).felt;
                !felt.is_some_and(|ms| (0..=300).contains(&ms))
            })
            .count()
    };
    assert_eq!(late("a firm hand that holds it", 150.0, 300.0), 0);
    assert_eq!(late("a hand on a quick move", 150.0, 300.0), 0);
    assert_eq!(late("a hand on the turning base", 200.0, 300.0), 0);
    assert_eq!(
        late("two fingers on the rim, the roll at 0.6, +70", 200.0, 300.0),
        0
    );
    assert!(
        late("a hand on a quick move", 150.0, 200.0) > 0,
        "mended: say so above"
    );
}

/// With `--limp on`, as every lamp runs, V1's contact floor feels a firm hand first. The move ends there too: it played
/// on until the head was let go a second later, and its end named no hand (eight dances of eight on the virtual lamp).
#[test]
fn a_hand_ends_the_move_on_a_lamp_that_goes_limp_too() {
    let all = cases();
    let firm = [
        "a firm hand that holds it",
        "a hand on a quick move",
        "a hand on the turning base",
    ];
    for name in firm {
        let mut case = all.iter().find(|case| case.name == name).unwrap().clone();
        case.hand = Some((600, 400, 300.0, 0.0));
        let went = play_with(&case, Some(300.0), true);
        assert_eq!(
            went.fate,
            Some(crate::moves::ENDED_BY_HAND),
            "{name}: {went:?}"
        );
        assert!(went.felt.is_some_and(|ms| ms <= 300), "{name}: {went:?}");
    }
    // The joint is pinned on the very step that ends the move, and given way once: a step later, a hand that stays just
    // over a second wasn't let go for (dev.sh's grips).
    let mut base = (all.iter())
        .find(|case| case.name == "a hand on the turning base")
        .unwrap()
        .clone();
    let stays = [1_040, 1_060, 1_080].map(|long| {
        base.hand = Some((600, long, 300.0, 0.0));
        let went = play_with(&base, Some(300.0), true);
        (went.let_go, went.again)
    });
    assert_eq!(stays, [(0, 0), (1, 0), (1, 0)]);
    for case in all.iter().filter(|case| case.name.starts_with("nobody")) {
        let went = play_with(case, None, true);
        assert!(went.felt.is_none(), "{}: {went:?}", case.name);
    }
}

/// As the head goes in the lamp's own `scanning`: slowly up, and then 385 counts down at 1,100 a second.
static QUICK_DOWN: Clip = Clip {
    name: "quick_down",
    step_ms: 50,
    frames: &[
        [0, 0, 0, 0, 0],
        [-10, 0, 0, 0, 0],
        [-20, 0, 0, 0, 0],
        [-30, 0, 0, 0, 0],
        [-40, 0, 0, 0, 0],
        [-50, 0, 0, 0, 0],
        [-60, 0, 0, 0, 0],
        [-70, 0, 0, 0, 0],
        [-80, 0, 0, 0, 0],
        [-90, 0, 0, 0, 0],
        [-100, 0, 0, 0, 0],
        [-110, 0, 0, 0, 0],
        [-120, 0, 0, 0, 0],
        [-130, 0, 0, 0, 0],
        [-140, 0, 0, 0, 0],
        [-150, 0, 0, 0, 0],
        [-160, 0, 0, 0, 0],
        [-170, 0, 0, 0, 0],
        [-180, 0, 0, 0, 0],
        [-190, 0, 0, 0, 0],
        [-200, 0, 0, 0, 0],
        [-200, 0, 0, 0, 0],
        [-200, 0, 0, 0, 0],
        [-200, 0, 0, 0, 0],
        [-200, 0, 0, 0, 0],
        [-200, 0, 0, 0, 0],
        [-200, 0, 0, 0, 0],
        [-200, 0, 0, 0, 0],
        [-200, 0, 0, 0, 0],
        [-145, 0, 0, 0, 0],
        [-90, 0, 0, 0, 0],
        [-35, 0, 0, 0, 0],
        [20, 0, 0, 0, 0],
        [75, 0, 0, 0, 0],
        [130, 0, 0, 0, 0],
        [185, 0, 0, 0, 0],
        [185, 0, 0, 0, 0],
        [185, 0, 0, 0, 0],
        [185, 0, 0, 0, 0],
        [185, 0, 0, 0, 0],
        [185, 0, 0, 0, 0],
        [185, 0, 0, 0, 0],
        [185, 0, 0, 0, 0],
        [185, 0, 0, 0, 0],
        [185, 0, 0, 0, 0],
        [175, 0, 0, 0, 0],
        [165, 0, 0, 0, 0],
        [155, 0, 0, 0, 0],
        [145, 0, 0, 0, 0],
        [135, 0, 0, 0, 0],
        [125, 0, 0, 0, 0],
        [115, 0, 0, 0, 0],
        [105, 0, 0, 0, 0],
        [95, 0, 0, 0, 0],
        [85, 0, 0, 0, 0],
        [75, 0, 0, 0, 0],
        [65, 0, 0, 0, 0],
        [55, 0, 0, 0, 0],
        [45, 0, 0, 0, 0],
        [35, 0, 0, 0, 0],
        [25, 0, 0, 0, 0],
        [15, 0, 0, 0, 0],
        [5, 0, 0, 0, 0],
        [0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0],
    ],
};

/// The head's quick way down, on a head that carries 80, as the trial lamp's does (28 Dec): nobody is no hand, and one that
/// holds it there is felt as before.
#[test]
fn nobody_is_no_hand_on_a_quick_way_down() {
    for carries in [30.0, 80.0, 130.0] {
        let mut case = Case {
            name: "nobody",
            clip: &QUICK_DOWN,
            costs: (carries, 0.29, 0.0175),
            hand: None,
            ..cases()[0].clone()
        };
        let went = play(&case, None);
        assert!(went.felt.is_none(), "{carries}: {went:?}");
        // The way down begins 1.4 s after the move.
        case.hand = Some((1_550, 2_000, 150.0, 0.0));
        let went = play(&case, Some(300.0));
        assert!(
            went.felt.is_some_and(|ms| (0..=300).contains(&ms)),
            "{carries}: {went:?}"
        );
    }
}

/// A hand holds a joint for a second at each fifth of a second of ten moves and goes away: how long is it still said?
#[test]
#[ignore = "says how each went"]
fn how_long_a_hand_that_went_is_still_said() {
    let all = cases();
    let find = |name: &str| all.iter().find(|case| case.name == name).unwrap().clone();
    let moves: [&'static Clip; 10] = [
        &clips::EXCITED,
        &clips::LAUGH,
        &clips::HAPPY,
        &clips::SURPRISED,
        &clips::DANCE_HYPE,
        &clips::DANCE_GROOVE,
        &clips::HEADSHAKE,
        &clips::STRETCHING,
        &clips::NOD,
        &clips::CONFUSED,
    ];
    for (joint, name, added) in [
        ("pitch", "nobody, a quick move", 150.0),
        (
            "roll",
            "two fingers on the rim, the roll at 0.6, +70",
            250.0,
        ),
        ("base", "nobody, the base in a headshake", 250.0),
    ] {
        let mut long = Vec::new();
        let mut plays = 0;
        for clip in moves {
            for at in (0..2_000u64).step_by(200) {
                let went = play(
                    &Case {
                        clip,
                        hand: Some((at, 1_000, added, 0.0)),
                        ..find(name)
                    },
                    Some(300.0),
                );
                plays += 1;
                if went.still_said > 4_000 || went.off.abs() > 2.0 {
                    long.push((clip.name, at, went.still_said, went.off.round() as i32));
                }
            }
        }
        println!(
            "STILL {joint}: {} of {plays} over 4 s after it went, or not back in its place (move, moment, ms, counts off): {long:?}",
            long.len()
        );
    }
}

/// A hand that is gone is no hand (#12964): the body gives way for two seconds, and is then itself again. These five
/// froze the head for 11 to 20 s: two where the hand had it outside its window, three where it took its own weight, learned
/// in the middle of a move, for a press.
#[test]
fn a_hand_that_is_gone_is_soon_said_no_more() {
    let quick = cases()
        .into_iter()
        .find(|case| case.name == "nobody, a quick move");
    let quick = quick.unwrap();
    let moments: [(&'static Clip, u64); 5] = [
        (&clips::LAUGH, 400),
        (&clips::HAPPY, 1_000),
        (&clips::LAUGH, 200),
        (&clips::EXCITED, 1_600),
        (&clips::DANCE_HYPE, 800),
    ];
    for (clip, at) in moments {
        let case = Case {
            clip,
            hand: Some((at, 1_000, 150.0, 0.0)),
            ..quick.clone()
        };
        let went = play(&case, Some(300.0));
        assert!(went.felt.is_some(), "{} at {at}: {went:?}", clip.name);
        assert!(went.still_said <= 4_000, "{} at {at}: {went:?}", clip.name);
        assert!(went.off.abs() <= 1.0, "{} at {at}: {went:?}", clip.name);
    }
}

/// How far the arm goes on after a hand on the head is felt, for every move, and what it does to its speed.
#[test]
#[ignore = "says how each went"]
fn how_far_the_arm_goes_on() {
    let quick = cases()
        .into_iter()
        .find(|case| case.name == "nobody, a quick move");
    let quick = quick.unwrap();
    for clip in clips::ALL {
        let all: Vec<Went> = (200..2_000u64)
            .step_by(200)
            .map(|at| {
                let case = Case {
                    clip,
                    hand: Some((at, 1_000, 150.0, 0.0)),
                    lags: 0.1,
                    ..quick.clone()
                };
                play(&case, Some(300.0))
            })
            .filter(|went| went.felt.is_some())
            .collect();
        let alone = play(
            &Case {
                clip,
                lags: 0.1,
                ..quick.clone()
            },
            None,
        );
        let most = |of: fn(&Went) -> f32| all.iter().map(of).fold(0.0, f32::max);
        println!(
            "ON {:16} felt {:2}: on by {:4.0}, back by {:3.0}, its speed changed by {:3.0} a step (alone {:3.0})",
            clip.name,
            all.len(),
            most(|went| went.ran_on),
            most(|went| went.arm_back),
            most(|went| went.arm_jerk),
            alone.arm_jerk
        );
    }
}

/// The arm, which nobody holds, stands soon after a hand on the head is felt: it slows as fast as the move has changed its
/// speed anyway, so it is no jerk, and as the way home begins at the least. Slowed by the way home alone, it went on by 55
/// counts in a nod, 59 in `excited` and 53 in `dance_hype`.
#[test]
fn the_arm_stands_soon_after_a_hand_on_the_head() {
    let quick = cases()
        .into_iter()
        .find(|case| case.name == "nobody, a quick move");
    let quick = Case {
        lags: 0.1,
        ..quick.unwrap()
    };
    for clip in [&clips::NOD, &clips::EXCITED, &clips::DANCE_HYPE] {
        let alone = play(
            &Case {
                clip,
                ..quick.clone()
            },
            None,
        );
        for at in (200..2_000).step_by(300) {
            let hand = Some((at, 1_000, 150.0, 0.0));
            let went = play(
                &Case {
                    clip,
                    hand,
                    ..quick.clone()
                },
                Some(300.0),
            );
            assert!(went.ran_on <= 30.0, "{} at {at}: {went:?}", clip.name);
            assert!(
                went.arm_jerk <= alone.arm_jerk + 1.0,
                "{} at {at}: {went:?}",
                clip.name
            );
        }
    }
}

/// A head that reads 25 where it hangs and up to 200 the farther it is held out, either way round (Reviewer 4 on #12964).
#[test]
#[ignore = "says how each went"]
fn how_a_head_that_weighs_by_its_pose_went() {
    let quick = cases()
        .into_iter()
        .find(|case| case.name == "nobody, a quick move");
    let quick = quick.unwrap();
    // It stands at 1,840 here; a move takes it from there to 1,710 and 1,990.
    let weights: [(&str, Weighs); 4] = [
        ("25 as it stands, 130 lifted", |at| {
            25.0 + (1_840.0 - at).clamp(0.0, 60.0) * 1.75
        }),
        ("25 as it stands, 130 lowered", |at| {
            25.0 + (at - 1_840.0).clamp(0.0, 60.0) * 1.75
        }),
        ("25 as it stands, 200 lifted", |at| {
            25.0 + (1_840.0 - at).clamp(0.0, 100.0) * 1.75
        }),
        ("130 as it stands, 25 lifted", |at| {
            130.0 - (1_840.0 - at).clamp(0.0, 60.0) * 1.75
        }),
    ];
    for (what, weighs) in weights {
        let (mut plays, mut long, mut alone) = (0, Vec::new(), 0);
        for clip in clips::ALL {
            let case = Case {
                clip,
                weighs: Some(weighs),
                ..quick.clone()
            };
            alone += u32::from(play(&case, None).felt.is_some());
            for at in (0..2_000u64).step_by(200) {
                let hand = Some((at, 1_000, 200.0, 0.0));
                let went = play(
                    &Case {
                        hand,
                        ..case.clone()
                    },
                    Some(300.0),
                );
                plays += 1;
                assert_eq!(went.stop, "Cancelled");
                if went.still_said > 4_000 || went.off.abs() > 2.0 {
                    long.push((clip.name, at, went.still_said, went.off.round() as i32));
                }
            }
        }
        println!(
            "WEIGHS {what}: {} of {plays} still said or not back: {long:?}; nobody there: {alone}",
            long.len()
        );
    }
}

/// A head weighs more the farther it is held out, so what it weighed where it stood says nothing of where a hand has it
/// (Reviewer 4 on #12964). Learned at 25 and let go where it weighs 130, it was held as in a hand for good.
#[test]
fn a_head_let_go_where_it_weighs_more_is_not_in_a_hand() {
    let quick = cases()
        .into_iter()
        .find(|case| case.name == "nobody, a quick move");
    let lifted: Weighs = |at| 25.0 + (1_840.0 - at).clamp(0.0, 60.0) * 1.75;
    let lowered: Weighs = |at| 25.0 + (at - 1_840.0).clamp(0.0, 60.0) * 1.75;
    let quick = quick.unwrap();
    for (clip, at, weighs) in [
        (&clips::STRETCHING, 1_600, lifted),
        (&clips::HAPPY, 600, lifted),
        (&clips::CURIOUS, 1_600, lowered),
        (&clips::CONFUSED, 1_000, lowered),
    ] {
        let case = Case {
            clip,
            weighs: Some(weighs),
            hand: Some((at, 1_000, 200.0, 0.0)),
            ..quick.clone()
        };
        let went = play(&case, Some(300.0));
        assert!(went.felt.is_some(), "{} at {at}: {went:?}", clip.name);
        assert!(went.still_said <= 4_000, "{} at {at}: {went:?}", clip.name);
        assert!(went.off.abs() <= 2.0, "{} at {at}: {went:?}", clip.name);
    }
}

/// Hands nobody chose: any of ten moves, any joint, moment, length and firmness.
#[test]
#[ignore = "says how each went"]
fn how_random_hands_went() {
    let all = cases();
    let find = |name: &str| all.iter().find(|case| case.name == name).unwrap().clone();
    let moves: [&'static Clip; 10] = [
        &clips::EXCITED,
        &clips::LAUGH,
        &clips::HAPPY,
        &clips::SURPRISED,
        &clips::DANCE_HYPE,
        &clips::DANCE_GROOVE,
        &clips::HEADSHAKE,
        &clips::STRETCHING,
        &clips::NOD,
        &clips::CONFUSED,
    ];
    let joints = [
        ("pitch", "nobody, a quick move", 150),
        ("roll", "two fingers on the rim, the roll at 0.6, +70", 200),
        ("base", "nobody, the base in a headshake", 200),
    ];
    let from: u64 = std::env::var("PAI_FROM").unwrap().parse().unwrap();
    let (mut late, mut frozen, mut back, mut n) = (Vec::new(), Vec::new(), 0.0f32, [0; 3]);
    for mix in from..from + 250 {
        let mut state = mix.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut pick = |below: u64| {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            (z ^ (z >> 31)) % below
        };
        let (clip, j) = (moves[pick(10) as usize], pick(3) as usize);
        let (joint, name, least) = joints[j];
        let (at, long, more) = (pick(2_500), 300 + pick(3_000), least + pick(250));
        let went = play_with(
            &Case {
                clip,
                hand: Some((at, long, more as f32, 0.0)),
                lags: 0.08,
                ..find(name)
            },
            Some(300.0),
            std::env::var("PAI_LIMP").is_ok(),
        );
        n[j] += 1;
        let what = format!("{joint} {} at {at} for {long} +{more}", clip.name);
        if !went.felt.is_some_and(|ms| (0..=400).contains(&ms)) {
            late.push(format!("{what}: felt {:?}", went.felt));
        }
        if went.still_said > 4_000 || went.off.abs() > 2.0 {
            frozen.push(format!(
                "{what}: said {} ms, off {:.0}",
                went.still_said, went.off
            ));
        }
        back = back.max(went.arm_back);
    }
    println!(
        "RANDOM {n:?} pitch, roll, base: late {} {:?} | frozen {} {:?} | the arm back by at most {back}",
        late.len(),
        &late[..late.len().min(4)],
        frozen.len(),
        &frozen[..frozen.len().min(6)]
    );
}

/// The arm on its way down in a move meets something it can't pass (`floor`: loaded while its goal lies beyond it, light once
/// it stops pushing), for `long`. Of the run: its fate, how often it sat down, how far its goal went on beyond the thing after
/// the hand was said, how far it is from its pose at the end, and when a hand was first said after it met it.
fn arm_meets(
    clip: &'static Clip,
    arm: usize,
    above: f32,
    long: u64,
    strains: bool,
    over: Option<(u64, u64)>,
    both: Option<u64>,
) -> (Option<&'static str>, usize, f32, f32, Option<u64>) {
    let ms = Duration::from_millis;
    let (mut lamp, mut clock) = folded(Duration::from_secs(24));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    lamp.may_take_hold = true;
    let up = Standing::new(
        [2_050, 2_047],
        [1_900, 2_044, 2_015, 2_650, 2_600],
        100,
        4,
        60,
        [560; 2],
    )
    .unwrap();
    let pose = f32::from(up.pose[3 + arm]);
    let begins = ms(11_500);
    if strains {
        lamp.strains = vec![(begins + ms(600), ms(24_000), 1 + arm, 600)];
    } else {
        // A palm loads both joints of the arm, the other one for a moment and a little later.
        lamp.strains = both
            .map(|at| (begins + ms(at), begins + ms(at + 180), 2 - arm, 580))
            .into_iter()
            .collect();
        lamp.floor = Some((1 + arm, pose - above, 600));
        (lamp.floor_from, lamp.floor_until) = (begins, Some(begins + ms(long)));
    }
    lamp.over =
        over.map(|(from, to)| (1 + arm, pose - 8.0, 590, begins + ms(from), begins + ms(to)));
    let time = clock.time.clone();
    let clock_now = clock.time.clone();
    let (mut asked, mut fate, mut felt, mut beyond, mut ends) = (false, None, None, 0.0f32, 0.0);
    let report = run_arbitrated(
        &mut lamp,
        &mut clock,
        Limits {
            give_way: Some(GiveWay::Return),
            force: Some(600),
            limp: true,
            ..gesture_limits()
        },
        Some(HOME),
        Some(up),
        None,
        || Some((Mood::Listening, 0)),
        move || {
            let first = !asked && time.get() >= begins;
            asked |= first;
            let asked = Asked {
                gesture: first.then_some(clip),
                ..Asked::default()
            };
            (asked, Priority::Person)
        },
        |glimpse| {
            for (_, told) in glimpse.gesture_fates {
                fate = Some(told);
            }
            let now = clock_now.get();
            if now < begins {
                return;
            }
            if glimpse.hand {
                felt.get_or_insert((now - begins).as_millis() as u64);
            }
            if felt.is_some_and(|at| now > begins + ms(at + 60)) && now < begins + ms(long) {
                beyond = beyond.max(pose - above - f32::from(glimpse.arm_goals[arm]));
            }
            if now < ms(23_500) {
                ends = f32::from(glimpse.arm_positions[arm]) - pose;
            }
        },
    );
    (fate, report.retreats.len(), beyond, ends, felt)
}

/// A hand in the arm's way: it stops pushing, says so, waits, and goes home. It sat down on the hand, and nobody was told
/// of one (Arena's grips, twelve folds in twenty palms).
#[test]
fn an_arm_that_meets_a_hand_stops_and_does_not_sit_down() {
    for (clip, arm, above, long) in [
        (&clips::LAUGH, 0, 15.0, 3_000),
        (&clips::DANCE_HYPE, 1, 15.0, 3_000),
        (&clips::DANCE_GROOVE, 0, 40.0, 3_000),
    ] {
        let went = arm_meets(clip, arm, above, long, false, None, None);
        let (fate, sat, beyond, off, felt) = went;
        assert_eq!(fate, Some(crate::moves::ENDED_BY_HAND), "{went:?}");
        assert_eq!(sat, 0, "{went:?}");
        assert!(felt.is_some() && beyond <= 6.0, "pushes on: {went:?}");
        assert!(off.abs() <= 8.0, "not home: {went:?}");
    }
}

/// A palm loads the shoulder and the elbow at once, or one a moment after the other: each stops pushing, neither sits down.
#[test]
fn a_hand_that_loads_both_joints_of_the_arm_does_not_sit_it_down() {
    for (clip, arm, met) in [(&clips::LAUGH, 0, 100), (&clips::DANCE_HYPE, 1, 180)] {
        for later in [0, 20, 60, 200] {
            let went = arm_meets(clip, arm, 15.0, 3_000, false, None, Some(met + later));
            assert_eq!(
                (went.0, went.1),
                (Some(crate::moves::ENDED_BY_HAND), 0),
                "{later}: {went:?}"
            );
        }
    }
}

/// The head feels the palm first and ends the move, and the arm meets it a moment later, on its way home: no overload of
/// its own weight either (Arena's five short palms, #13006).
#[test]
fn an_arm_that_meets_the_palm_after_the_head_felt_it_does_not_sit_down() {
    for (clip, arm, from) in [
        (&clips::NOD, 0, 1_600),
        (&clips::NOD, 1, 1_600),
        (&clips::GREETING, 0, 900),
    ] {
        for later in [20, 40, 120, 300] {
            let went = palm_on_the_head(clip, arm, from, later);
            assert_eq!(
                went,
                (Some(crate::moves::ENDED_BY_HAND), 0),
                "{} {arm} {later}",
                clip.name
            );
        }
    }
}

/// A cup put down where its arm was, and left there: it gave way, nobody moved it, and it meets the same thing in the
/// same place. That is no hand, and it sits down, away from it. It tried again for ever (Mood 2, #13006).
#[test]
fn an_arm_that_meets_the_same_thing_in_the_same_place_sits_down() {
    for (clip, arm) in [(&clips::LAUGH, 0), (&clips::DANCE_HYPE, 1)] {
        let went = arm_meets(clip, arm, 15.0, 1_000, false, Some((1_000, 60_000)), None);
        assert_eq!(
            (went.0, went.1),
            (Some(crate::moves::ENDED_BY_HAND), 1),
            "{went:?}"
        );
    }
}

/// A hand that goes over it as it stands and waits, in its way home for a while: it waits there again, and gets home.
#[test]
fn an_arm_on_its_way_home_waits_for_a_hand_again() {
    for (clip, arm) in [(&clips::LAUGH, 0), (&clips::DANCE_HYPE, 1)] {
        let went = arm_meets(clip, arm, 15.0, 1_000, false, Some((1_000, 4_000)), None);
        assert_eq!(
            (went.0, went.1),
            (Some(crate::moves::ENDED_BY_HAND), 0),
            "{went:?}"
        );
        assert!(went.3.abs() <= 8.0, "not home: {went:?}");
    }
}

/// What loads it still when it pushes at nothing is its own weight: it sits down, as before.
#[test]
fn an_arm_that_strains_in_a_move_still_sits_down() {
    for arm in 0..2 {
        let went = arm_meets(&clips::STRETCHING, arm, 0.0, 0, true, None, None);
        assert_eq!(went.1, 1, "{went:?}");
    }
}

/// How deep each move goes under its pose, for `arm_meets`.
#[test]
#[ignore = "says how each went"]
fn how_an_arm_that_meets_a_hand_went() {
    let clips: [&'static Clip; 10] = [
        &clips::EXCITED,
        &clips::LAUGH,
        &clips::HAPPY,
        &clips::SURPRISED,
        &clips::DANCE_HYPE,
        &clips::DANCE_GROOVE,
        &clips::HEADSHAKE,
        &clips::STRETCHING,
        &clips::NOD,
        &clips::CONFUSED,
    ];
    for clip in clips {
        for arm in 0..2 {
            for above in [15.0, 40.0] {
                for long in [600, 3_000] {
                    let went = arm_meets(clip, arm, above, long, false, None, None);
                    println!("ARM {} {arm} {above} {long}: {went:?}", clip.name);
                }
            }
        }
    }
}

/// A palm on the head's pitch from `from` ms on for 0.4 s, which loads a joint of the arm `later` for 0.3 s. Of the run: its
/// fate and how often it sat down.
fn palm_on_the_head(
    clip: &'static Clip,
    arm: usize,
    from: u64,
    later: u64,
) -> (Option<&'static str>, usize) {
    let ms = Duration::from_millis;
    let (mut lamp, mut clock) = folded(Duration::from_secs(20));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    lamp.may_take_hold = true;
    lamp.costs = Some((
        Joint::WristPitch.index(),
        PITCH_AS_IT_IS.0,
        PITCH_AS_IT_IS.1,
    ));
    let begins = ms(11_500);
    lamp.against = Some((begins + ms(from), begins + ms(from + 400), 400.0, 0.0));
    let up = Standing::new(
        [2_050, 2_047],
        [1_900, 2_044, 2_015, 2_650, 2_600],
        100,
        4,
        60,
        [560; 2],
    )
    .unwrap();
    let time = clock.time.clone();
    let (mut asked, mut fate) = (false, None);
    // The arm is loaded a moment after the head's hand came.
    let at = begins + ms(from + later);
    lamp.strains = vec![(at, at + ms(200), 1 + arm, 600)];
    let report = run_arbitrated(
        &mut lamp,
        &mut clock,
        Limits {
            give_way: Some(GiveWay::Return),
            force: Some(600),
            limp: true,
            ..gesture_limits()
        },
        Some(HOME),
        Some(up),
        None,
        || Some((Mood::Listening, 0)),
        move || {
            let first = !asked && time.get() >= begins;
            asked |= first;
            let asked = Asked {
                gesture: first.then_some(clip),
                ..Asked::default()
            };
            (asked, Priority::Person)
        },
        |glimpse| {
            for (_, told) in glimpse.gesture_fates {
                fate = Some(told);
            }
        },
    );
    (fate, report.retreats.len())
}

/// An arm held from both sides for a while as it folds: how far its goal got ahead of it meanwhile, how far it went in the
/// half second after it was let go, at most, how the run ended, and how far from its fold. `long`: how long it is held, ms;
/// `load`: what it reads as it pushes there; `below`: by a hand under it alone; `slow`: how long its whole way takes, s.
fn held_as_it_folds(
    arm: usize,
    long: u64,
    (load, below, slow): (u16, bool, u8),
) -> (f32, f32, Stop, f32) {
    let ms = Duration::from_millis;
    let (mut lamp, mut clock) = folded(Duration::from_secs(30));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let up = Standing::new(
        [2_050, 2_047],
        [1_900, 2_044, 2_015, 2_650, 2_600],
        100,
        slow,
        60,
        [560; 2],
    )
    .unwrap();
    let pose = f32::from(up.pose[3 + arm]);
    let (folds, held) = (ms(11_500), ms(12_500));
    // A little under where it stood: it is on its way as the hands close.
    let at = pose - 60.0;
    lamp.floor = Some((1 + arm, at, load));
    (lamp.floor_from, lamp.floor_until) = (held, Some(held + ms(long)));
    lamp.over = (!below).then_some((1 + arm, at + 8.0, load, held, held + ms(long)));
    let (time, now) = (clock.time.clone(), clock.time.clone());
    let (mut ahead, mut ran, mut ends) = (0.0f32, 0.0f32, 0.0f32);
    let mut let_go: Vec<f32> = Vec::new();
    let report = run_arbitrated(
        &mut lamp,
        &mut clock,
        Limits {
            give_way: Some(GiveWay::Return),
            force: Some(600),
            ..gesture_limits()
        },
        Some(HOME),
        Some(up),
        None,
        || Some((Mood::Listening, 0)),
        move || {
            let asked = Asked {
                asleep: time.get() >= folds,
                ..Asked::default()
            };
            (asked, Priority::Person)
        },
        |glimpse| {
            let (goal, is) = (
                f32::from(glimpse.arm_goals[arm]),
                f32::from(glimpse.arm_positions[arm]),
            );
            let now = now.get();
            if now >= held && now < held + ms(long) {
                ahead = ahead.max((goal - is).abs());
            }
            if now >= held + ms(long) && now < ms(29_500) {
                let_go.push(is);
                let before = let_go[let_go.len().saturating_sub(25)];
                ran = ran.max((before - is).abs());
                ends = is - f32::from(up.folded[arm]);
            }
        },
    );
    assert!(
        report.retreats.is_empty(),
        "{arm} {long}: {:?}",
        report.retreats
    );
    (ahead, ran, report.stop, ends)
}

/// What holds the arm on its way down, for the rule alone: a hand that is there or not, and moves it or not.
#[test]
fn a_held_arm_goes_along_with_the_hand_and_never_ahead_of_it() {
    let wanted = [2_000, 2_000];
    let mut held = HeldOnItsWay::new([2_600, 2_500], [2_560, 2_500]);
    let mut is = [2_600u16, 2_500u16];
    let mut goals = [2_600u16, 2_500u16];
    for step in 0..6_000u32 {
        // Up and down with the hand for a minute; then it is gone, and the arm goes where its goal is, a little behind.
        match step {
            0..3_000 => is[0] = (2_600.0 + 120.0 * (step as f32 / 90.0).sin()) as u16,
            _ => is = std::array::from_fn(|index| goals[index].saturating_add(4)),
        }
        let way;
        let was = goals;
        (goals, way) = held.step(wanted, is, [true, true]);
        for index in 0..2 {
            let ahead = is[index].abs_diff(goals[index]);
            assert!(ahead <= Standing::TRACKING + HAND_MOVED, "{step}: {ahead}");
            // By itself it goes a count at a time, down alone.
            let own = was[index].saturating_sub(goals[index]);
            assert!(step < 3_000 || own <= 1 + 4, "{step}: {own}");
        }
        if way == TheWay::GoesOn {
            assert!(step > 3_000, "there with a hand on it");
            return;
        }
    }
    panic!("never there: {goals:?}");
}

/// A joint so stiff that it turns only once its goal is far off is no hand: it comes down all the same. And a hand that stays
/// is never pushed by more than before.
#[test]
fn a_stiff_arm_still_comes_down() {
    for stiff in [20u16, 60, 120] {
        let (mut goals, mut is) = ([2_600u16; 2], [2_600u16; 2]);
        let mut held = HeldOnItsWay::new(is, [2_540; 2]);
        let took = (0..6_000).find(|_| {
            // It turns once its goal is that far off.
            let turns = [is[0].abs_diff(held.at[0]) >= stiff - 10, true];
            let told;
            (goals, told) = held.step([2_400; 2], is, turns);
            if is[0] - goals[0].min(is[0]) >= stiff {
                is[0] = goals[0] + stiff - 10;
            }
            is[1] = goals[1];
            told == TheWay::GoesOn
        });
        assert!(took.is_some(), "{stiff}: stays up at {is:?}");
    }
    let mut held = HeldOnItsWay::new([2_600; 2], [2_540; 2]);
    for _ in 0..30_000 {
        let (goals, _) = held.step([2_000; 2], [2_600; 2], [false; 2]);
        assert!(2_600 - goals[0] <= Standing::TRACKING + HeldOnItsWay::PACE);
    }
}

/// Somebody holds it for the whole two minutes in which it is told to stop: for how long its goal is more than a degree past the
/// hand, at its full force and at the little it has once it knows of the hand, the farthest, and what its motors may push with
/// at the end.
fn pushes_at_a_hand(
    hand: (u16, bool, u8),
    arm: usize,
    from: u64,
) -> ([f32; 2], f32, [u16; 2], f32) {
    let ms = Duration::from_millis;
    let (load, below, slow) = hand;
    let (mut lamp, mut clock) = folded(ms(13_000));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let up = Standing::new(
        [2_050, 2_047],
        [1_900, 2_044, 2_015, 2_650, 2_600],
        100,
        slow,
        60,
        [560; 2],
    )
    .unwrap();
    lamp.grips = true;
    lamp.floor = Some((1 + arm, 0.0, load));
    lamp.floor_from = ms(from);
    lamp.over = (!below).then_some((1 + arm, 0.0, load, ms(from), ms(900_000)));
    let time = clock.time.clone();
    let mut pushes = [0.0f32; 2];
    let mut most = 0.0f32;
    // How far past the arm its goal is, and what its motors may push with.
    let mut goals: Vec<(f32, f32)> = Vec::new();
    let report = run_arbitrated(
        &mut lamp,
        &mut clock,
        Limits {
            give_way: Some(GiveWay::Return),
            force: Some(600),
            let_go_at_stop: true,
            ..gesture_limits()
        },
        Some(HOME),
        Some(up),
        None,
        || Some((Mood::Listening, 0)),
        move || {
            let asked = Asked {
                asleep: time.get() >= ms(11_500),
                ..Asked::default()
            };
            (asked, Priority::Person)
        },
        |glimpse| {
            let past = f32::from(glimpse.arm_positions[arm]) - f32::from(glimpse.arm_goals[arm]);
            goals.push((past, f32::from(glimpse.arm_force[arm])));
        },
    );
    assert_eq!(report.stop, Stop::Cancelled, "{hand:?} {arm} {from}");
    for (past, force) in &goals[goals.len().saturating_sub(6_000)..] {
        most = most.max(*past);
        if *past > 12.0 {
            pushes[usize::from(*force < 600.0)] += 0.02;
        }
    }
    let torques = ARM.map(|joint| lamp.servos[joint.index()].torque);
    assert_eq!(torques, [1; 2], "{hand:?} {arm} {from}");
    let last = goals.last().unwrap().0;
    assert!(
        last.abs() <= f32::from(HAND_MOVED),
        "{hand:?} {arm} {from}: {last}"
    );
    let high = lamp.servos[1 + arm].position - f32::from(up.folded[arm]);
    let forces = ARM.map(|joint| lamp.servos[joint.index()].force);
    (pushes, most, forces, high)
}

/// A hand that stays is not pushed at for two minutes (the laptop team's 74 s, #13038): a few seconds until it is known, and
/// softly now and then.
#[test]
fn a_hand_that_stays_is_hardly_pushed_at() {
    for hand in HANDS_ON_ITS_WAY {
        for arm in 0..2 {
            for from in [12_300, 13_500, 14_600] {
                let went = pushes_at_a_hand(hand, arm, from);
                println!("PUSH {hand:?} {arm} {from}: {went:?}");
                let ([full, soft], ..) = went;
                assert!(
                    full <= 12.0 && soft <= 20.0,
                    "{hand:?} {arm} {from}: {went:?}"
                );
                assert!(
                    went.3 < 170.0 || went.2 == [GIVE_WAY_FORCE; 2],
                    "{hand:?} {arm} {from}: {went:?}"
                );
            }
        }
    }
}

/// The body is told to stop while a hand holds the arm, or takes hold just after: no motor goes off with the arm up. Once the
/// hand is gone in time it folds and ends as ever.
#[test]
fn an_arm_held_as_the_body_is_stopped_is_not_let_go() {
    let ms = Duration::from_millis;
    for hand in HANDS_ON_ITS_WAY {
        for arm in 0..2 {
            for (from, until, down) in [
                (12_500, 400_000, false),
                (14_500, 400_000, false),
                (12_500, 16_000, true),
                (12_500, 45_000, true),
            ] {
                let (load, below, slow) = hand;
                let (mut lamp, mut clock) = folded(ms(14_000));
                lamp.arm_moves = true;
                lamp.overload_clears = 1;
                let up = Standing::new(
                    [2_050, 2_047],
                    [1_900, 2_044, 2_015, 2_650, 2_600],
                    100,
                    slow,
                    60,
                    [560; 2],
                )
                .unwrap();
                let at = f32::from(up.pose[3 + arm]) - if from > 14_000 { 20.0 } else { 60.0 };
                lamp.floor = Some((1 + arm, at, load));
                (lamp.floor_from, lamp.floor_until) = (ms(from), Some(ms(until)));
                lamp.over = (!below).then_some((1 + arm, at + 8.0, load, ms(from), ms(until)));
                let time = clock.time.clone();
                // Held before the stop, it was folding already.
                let folds = ms(if from > 14_000 { 400_000 } else { 11_500 });
                let report = run_arbitrated(
                    &mut lamp,
                    &mut clock,
                    Limits {
                        give_way: Some(GiveWay::Return),
                        force: Some(600),
                        ..gesture_limits()
                    },
                    Some(HOME),
                    Some(up),
                    None,
                    || Some((Mood::Listening, 0)),
                    move || {
                        let asked = Asked {
                            asleep: time.get() >= folds,
                            ..Asked::default()
                        };
                        (asked, Priority::Person)
                    },
                    |_| {},
                );
                let went = format!("{hand:?} {arm} {from} {until}: {:?}", report.stop);
                assert_eq!(report.stop, Stop::Cancelled, "{went}");
                let is = ARM.map(|joint| lamp.servos[joint.index()].position);
                let folded = (0..2).all(|index| is[index] - f32::from(up.folded[index]) <= 20.0);
                assert_eq!(folded, down, "{went} {is:?}");
                if !down {
                    let motors = ARM.map(|joint| lamp.servos[joint.index()].torque);
                    assert_eq!(motors, [1; 2], "{went} {is:?}");
                    let pushes = f32::from(lamp.servos[1 + arm].goal) - is[arm];
                    assert!(pushes.abs() <= 80.0, "{went}: goes on pushing by {pushes}");
                }
            }
        }
    }
}

/// Nobody touches it, and a joint is stiff: it stops that many counts short of any goal, as the elbow of the trial lamp did by up
/// to 13 degrees (28 Dec, 114 readings). Folded for sleep or as the body is stopped, it comes down all the same, and a lamp that
/// was stopped is let go folded.
fn stiff_fold(
    arm: usize,
    short: f32,
    load: Option<u16>,
    stopped: bool,
) -> (Stop, f32, [u8; 2], usize) {
    let ms = Duration::from_millis;
    let (mut lamp, mut clock) = folded(ms(if stopped { 14_000 } else { 40_000 }));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    (lamp.short, lamp.short_load) = (Some((1 + arm, short)), load);
    let up = Standing::new(
        [2_050, 2_047],
        [1_900, 2_044, 2_015, 2_650, 2_600],
        100,
        6,
        60,
        [560; 2],
    )
    .unwrap();
    let time = clock.time.clone();
    let mut left = f32::MAX;
    let report = run_arbitrated(
        &mut lamp,
        &mut clock,
        Limits {
            give_way: Some(GiveWay::Return),
            force: Some(600),
            let_go_at_stop: true,
            ..gesture_limits()
        },
        Some(HOME),
        Some(up),
        None,
        || Some((Mood::Listening, 0)),
        move || {
            let asked = Asked {
                asleep: !stopped && time.get() >= ms(14_000),
                ..Asked::default()
            };
            (asked, Priority::Person)
        },
        |glimpse| left = f32::from(glimpse.arm_positions[arm]) - f32::from(up.folded[arm]),
    );
    let motors = ARM.map(|joint| lamp.servos[joint.index()].torque);
    (report.stop, left, motors, report.retreats.len())
}

#[test]
fn a_stiff_joint_is_no_hand() {
    let mut wrong = Vec::new();
    for arm in 0..2 {
        for short in [0.0, 34.0, 80.0, 120.0, 149.0] {
            for load in [None, Some(450), Some(600)] {
                for stopped in [false, true] {
                    let went = stiff_fold(arm, short, load, stopped);
                    println!("STIFF {arm} {short} {load:?} stopped {stopped}: {went:?}");
                    if went.1 > short + 12.0 {
                        wrong.push((arm, short, load, stopped, went.1));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "still up: {wrong:?}");
}

/// One mix by its number: a joint that may be stiff, a hand that may come, stay and go on the way down, somebody who may call it
/// meanwhile, and a body that is told to stop or not. What was wrong with how it ended, and how long the arm took to come down
/// once nothing held it any more.
fn mix(seed: u64) -> (Option<String>, Option<f32>) {
    let ms = Duration::from_millis;
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut draw = |below: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) % below
    };
    let arm = draw(2) as usize;
    let stiff = (draw(2) == 0).then(|| (1 + arm, draw(150) as f32));
    let stiff_load = (draw(2) == 0).then(|| 100 + draw(520) as u16);
    let hand = draw(3) > 0;
    let from = 11_600 + draw(5_000);
    let until = from + 100 + draw(20_000);
    let (load, below) = (150 + draw(450) as u16, draw(2) == 0);
    let stop_at = if draw(2) == 0 {
        11_500 + draw(8_000)
    } else {
        90_000
    };
    let called = (draw(4) == 0).then(|| 12_000 + draw(6_000));
    let (mut lamp, mut clock) = folded(ms(stop_at));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    (lamp.short, lamp.short_load) = (stiff, stiff_load);
    let up = Standing::new(
        [2_050, 2_047],
        [1_900, 2_044, 2_015, 2_650, 2_600],
        100,
        4 + draw(3) as u8,
        60,
        [560; 2],
    )
    .unwrap();
    if hand {
        let at = 0.0;
        lamp.grips = true;
        lamp.floor = Some((1 + arm, at, load));
        (lamp.floor_from, lamp.floor_until) = (ms(from), Some(ms(until)));
        lamp.over = (!below).then_some((1 + arm, at + 8.0, load, ms(from), ms(until)));
    }
    let (time, now) = (clock.time.clone(), clock.time.clone());
    let down_at = Rc::new(Cell::new(None::<Duration>));
    let tells = down_at.clone();
    let report = run_arbitrated(
        &mut lamp,
        &mut clock,
        Limits {
            give_way: Some(GiveWay::Return),
            force: Some(600),
            let_go_at_stop: true,
            ..gesture_limits()
        },
        Some(HOME),
        Some(up),
        None,
        || Some((Mood::Listening, 0)),
        move || {
            let at = time.get();
            let up_again = called.is_some_and(|call| at >= ms(call));
            let asked = Asked {
                asleep: at >= ms(11_500) && !up_again,
                ..Asked::default()
            };
            (asked, Priority::Person)
        },
        |glimpse| {
            let is = |index: usize| {
                f32::from(glimpse.arm_positions[index]) - f32::from(up.folded[index])
            };
            let down = is(0).max(is(1)) <= stiff.map_or(0.0, |(_, by)| by) + 20.0;
            if now.get() > ms(11_500) {
                match (down, tells.get()) {
                    (true, None) => tells.set(Some(now.get())),
                    (false, Some(_)) => tells.set(None),
                    _ => {}
                }
            }
        },
    );
    let motors = ARM.map(|joint| lamp.servos[joint.index()].torque);
    let is = ARM.map(|joint| lamp.servos[joint.index()].position);
    let left = (0..2)
        .map(|index| is[index] - f32::from(up.folded[index]))
        .fold(0.0, f32::max);
    // Under 14 degrees a hand and a stiff joint are one and the same to the body, and it ends as it always has.
    let high = left > f32::from(Standing::TRACKING);
    let ended = clock.time.get();
    let tells = format!(
        "{seed}: arm {arm} stiff {stiff:?} {stiff_load:?} hand {hand} {from}-{until} load {load} below {below} stop {stop_at} \
         called {called:?}: {:?} left {left} {motors:?} at {ended:?} sat {:?}",
        report.stop, report.retreats
    );
    let wrong = if high && motors != [1, 1] {
        Some("let go with the arm up")
    } else if high && (called.is_none() || stop_at < 90_000) {
        Some("still up")
    } else if ended > ms(stop_at.max(until) + 90_000) {
        Some("took too long to end")
    } else {
        None
    };
    let free = ms(if hand { until.max(11_500) } else { 11_500 });
    let took = down_at
        .get()
        .map(|at| at.saturating_sub(free).as_secs_f32());
    (wrong.map(|wrong| format!("{wrong}: {tells}")), took)
}

#[test]
fn random_hands_and_stiff_joints_never_leave_it_limp_or_standing() {
    let many = std::env::var("PAI_MIXES").map_or(150, |many| many.parse().unwrap());
    let mut wrong = Vec::new();
    let mut took = Vec::new();
    for seed in 1..=many {
        let went = mix(seed);
        wrong.extend(went.0);
        took.extend(went.1);
    }
    took.sort_by(f32::total_cmp);
    println!(
        "MIX {} down after {:?} s in the middle, {:?} at most",
        took.len(),
        took[took.len() / 2],
        took.last()
    );
    assert!(
        wrong.is_empty(),
        "{} of {many}:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Somebody calls it while a hand holds it: it doesn't push up at the hand's place either, and stands once that is gone.
#[test]
fn a_lamp_called_while_it_is_held_stands_up_once_the_hand_is_gone() {
    for arm in 0..2 {
        for long in [1_500, 3_500] {
            let went = held_then_called(arm, long);
            assert!(went.0 <= 8.0, "stands {went:?}");
            assert_eq!(went.1, Stop::Cancelled, "{arm} {long}");
        }
    }
}

/// Held at 12.5 s on its way down for `long`, called half a second later: how far from its pose at the end, and how it ended.
fn held_then_called(arm: usize, long: u64) -> (f32, Stop) {
    let ms = Duration::from_millis;
    let (mut lamp, mut clock) = folded(Duration::from_secs(30));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let up = Standing::new(
        [2_050, 2_047],
        [1_900, 2_044, 2_015, 2_650, 2_600],
        100,
        4,
        60,
        [560; 2],
    )
    .unwrap();
    let pose = f32::from(up.pose[3 + arm]);
    let held = ms(12_500);
    lamp.floor = Some((1 + arm, pose - 60.0, 600));
    (lamp.floor_from, lamp.floor_until) = (held, Some(held + ms(long)));
    lamp.over = Some((1 + arm, pose - 52.0, 600, held, held + ms(long)));
    let (time, now) = (clock.time.clone(), clock.time.clone());
    let mut off = f32::MAX;
    let report = run_arbitrated(
        &mut lamp,
        &mut clock,
        Limits {
            give_way: Some(GiveWay::Return),
            force: Some(600),
            ..gesture_limits()
        },
        Some(HOME),
        Some(up),
        None,
        || Some((Mood::Listening, 0)),
        move || {
            let at = time.get();
            let asked = Asked {
                asleep: at >= ms(11_500) && at < held + ms(500),
                ..Asked::default()
            };
            (asked, Priority::Person)
        },
        |glimpse| {
            if now.get() < ms(29_500) {
                off = (f32::from(glimpse.arm_positions[arm]) - pose).abs();
            }
        },
    );
    (off, report.stop)
}

/// A firm one from both sides, one from below alone, one too soft to be over the arm's load bound, and each on a slower way.
const HANDS_ON_ITS_WAY: [(u16, bool, u8); 6] = [
    (600, false, 4),
    (600, true, 4),
    (200, false, 4),
    (600, false, 6),
    (600, true, 6),
    (200, true, 6),
];

#[test]
#[ignore = "says how each went"]
fn how_an_arm_held_as_it_folds_went() {
    for hand in HANDS_ON_ITS_WAY {
        for arm in 0..2 {
            for long in [300, 1_000, 1_800, 3_000] {
                let went = held_as_it_folds(arm, long, hand);
                println!("HELD {hand:?} {arm} {long} ms: {went:?}");
            }
        }
    }
}

/// Held on its way down, it stops pushing where it is and carries itself, for as long as the hand is there, and then goes on
/// down hardly faster than anywhere on its way. Its goal ran up to 47 degrees ahead, and let go, the arm jumped 35 of them in half
/// a second; and held for good, the run ended and let the arm go in that hand (the laptop team's holds, #13006).
#[test]
fn an_arm_held_as_it_folds_gives_way_and_is_never_let_go() {
    for hand in HANDS_ON_ITS_WAY {
        for arm in 0..2 {
            // Hardly held at all, it goes as fast as anywhere on its way.
            let (_, own_pace, ..) = held_as_it_folds(arm, 40, hand);
            for long in [1_000, 1_800, 3_000, 5_000] {
                let went = held_as_it_folds(arm, long, hand);
                let (ahead, ran, stop, ends) = &went;
                let went = format!("{hand:?} {arm} {long}, by itself {own_pace}: {went:?}");
                assert!(*ahead <= f32::from(Standing::TRACKING) + 6.0, "{went}");
                // What it is behind by then it makes up, but hardly quicker than it goes anyway.
                assert!(*ran <= own_pace + ahead.min(80.0), "{went}");
                assert_eq!((stop, *ends), (&Stop::Cancelled, 0.0), "{went}");
            }
        }
    }
}
