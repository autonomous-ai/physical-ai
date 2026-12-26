//! Twenty hard cases for "you put a hand on it, and it stops" (#12964): what a hand on a moving joint does to its motor,
//! and what a move does to it with nobody there. The fake motor pays for turning and for getting faster as the films say; it
//! can't show a hand that carries the joint along, as it knows no load for that.
use super::*;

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
}

/// How one case went.
#[derive(Debug, Default)]
struct Went {
    /// First said as a hand, after the hand came (or the move began, with nobody there).
    felt: Option<i64>,
    fate: Option<&'static str>,
    /// How often the joint was given way after the first time.
    again: u16,
    stop: String,
    peak: u16,
}

/// `below`: what the head's motor reads as it goes down onto a hand.
fn play(case: &Case, below: Option<f32>) -> Went {
    let ms = Duration::from_millis;
    let (mut lamp, mut clock) = folded(Duration::from_secs(24));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    lamp.costs = Some((case.joint, case.costs.0, case.costs.1));
    (lamp.starting, lamp.load_cap, lamp.uneven) = (case.costs.2, Some(case.cap), case.uneven);
    if case.slow > 0 {
        lamp.climb = Some((case.joint, f32::from(case.slow)));
    }
    // Only one that holds it still is under it.
    lamp.held_below = below.filter(|_| case.hand.is_some_and(|(_, _, _, share)| share == 0.0));
    let begins = ms(11_500);
    let from = case.hand.map(|(at, ..)| begins + ms(at));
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
    let mut asked = [false; 2];
    let mut went = Went::default();
    let (clip, then) = (case.clip, case.then);
    let report = run_arbitrated(
        &mut lamp,
        &mut clock,
        Limits {
            give_way: Some(GiveWay::Return),
            force: Some(600),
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
            if glimpse.hand && seen_at.get() >= begins {
                let since = from.unwrap_or(begins).as_millis() as i64;
                went.felt
                    .get_or_insert(seen_at.get().as_millis() as i64 - since);
            }
        },
    );
    went.again = report.eased.iter().sum::<u16>().saturating_sub(1);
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
