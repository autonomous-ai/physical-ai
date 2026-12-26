//! Every move against every limit, from outside: each move as the acts program sends it, through the
//! door the body takes moves by, over the test lamp's own stand, with a stop at every step.
//! `LIMITS_IN` names the moves, `LIMITS_OUT` the lines it writes; without them it does nothing.
use super::*;
use crate::moves::{Move, Reach, Sent};
use std::io::Write as _;
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

/// The test lamp's stand (pitch, roll, yaw, shoulder, elbow) and folded arm.
const UP: [u16; 5] = [1_772, 2_047, 2_044, 2_641, 2_579];
const DOWN: [u16; 2] = [2_050, 2_047];
const BEGINS: Duration = Duration::from_secs(12);
const HOLD: Duration = Duration::from_secs(3);

#[derive(serde::Deserialize)]
struct Asks {
    name: String,
    size: f32,
    step_ms: u16,
    path: String,
    #[serde(default)]
    frames: Vec<[i16; 5]>,
    /// How long to stop it in, for what is not a drawn move.
    #[serde(default)]
    ms: u64,
}

/// Where the elbow would fall to the back from, by the shoulder (8083115806).
fn falls_back_from(shoulder: f32) -> f32 {
    const TABLE: [(f32, f32); 5] = [
        (2_057., 2_556.),
        (2_200., 2_700.),
        (2_350., 2_848.),
        (2_500., 3_000.),
        (2_641., 3_140.),
    ];
    let at = TABLE
        .windows(2)
        .position(|pair| shoulder <= pair[1].0)
        .unwrap_or(TABLE.len() - 2);
    let ((s0, e0), (s1, e1)) = (TABLE[at], TABLE[at + 1]);
    e0 + (shoulder - s0) * (e1 - e0) / (s1 - s0)
}

/// One play: the face it looks at (x, y in the picture, or none), and the step it is told to stop at.
/// What is asked: a clip, or nothing (`rest`, or `fold`: it is left alone and folds down).
/// `over`: another move asked in its place at that moment, instead of the stop.
fn play(
    clip: Option<&'static Clip>,
    (fold, over): (bool, Option<&'static Clip>),
    long: Duration,
    (up, face): (bool, Option<[f32; 2]>),
    stop: Option<Duration>,
) -> serde_json::Value {
    let end = BEGINS
        + stop.map_or(long, |at| {
            at + over.map_or(HOLD, |clip| Duration::from_micros(clip.duration_us()))
        })
        + Duration::from_millis(if up { 3_000 } else { 11_000 });
    let (mut lamp, mut clock) = folded(end);
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    for (servo, range) in lamp.servos.iter_mut().zip(PAI_75C9_RANGES) {
        servo.range = range;
    }
    let energy = std::env::var("LIMITS_ENERGY")
        .ok()
        .and_then(|level| level.parse().ok())
        .unwrap_or(0);
    let limits = Limits {
        arbitration: true,
        energy: true,
        presence: true,
        rest_glance: true,
        look_at_name: true,
        ..Limits::folded_with(Tuning {
            reach: [220, 80, 1, 250],
            speed: 800,
            servo_speed: 1_000,
            servo_acceleration: 150,
        })
        .unwrap()
    };
    let (time, seen_at, heard_at) = (clock.time.clone(), clock.time.clone(), clock.time.clone());
    let began = Cell::new(None::<Duration>);
    let due = || Some(began.get()? + stop?);
    let (mut asked, mut told, mut looked) = (false, false, Duration::ZERO);
    let mut fates = Vec::new();
    let mut steps: Vec<[u16; 5]> = Vec::new();
    let mut at_ms: Vec<u64> = Vec::new();
    let mut gone = None;
    let report = run_arbitrated(
        &mut lamp,
        &mut clock,
        limits,
        Some(HOME),
        Some(Standing::new(DOWN, UP, 100, 6, if fold { 10 } else { 90 }, [950, 950]).unwrap()),
        Some(crate::gaze::Looking::new([755, 555], [480, 120]).unwrap()),
        // Somebody speaks to it, so it stands; the move comes when it is quiet again.
        || {
            // With a face to look at the talk goes on, as the head turns to a face then.
            let until = if face.is_some() { u128::MAX } else { 4_000 };
            let spoken = up && (1_000..until).contains(&heard_at.get().as_millis());
            Some(if spoken {
                (Mood::Listening, 120)
            } else {
                (Mood::Resting, 0)
            })
        },
        || {
            let now = time.get();
            let first = !asked && now >= BEGINS;
            asked |= first;
            let stopped = !told && due().is_some_and(|at| now >= at);
            told |= stopped;
            let sees = face.filter(|_| {
                now >= Duration::from_secs(1) && now - looked >= Duration::from_millis(150)
            });
            if sees.is_some() {
                looked = now;
            }
            (
                Asked {
                    gesture: if stopped {
                        over
                    } else {
                        clip.filter(|_| first)
                    },
                    replace: stopped && over.is_some(),
                    seen: sees.map(|[x, y]| crate::gaze::Seen {
                        face: Some(crate::gaze::Sight {
                            x,
                            y,
                            size: 0.2,
                            turned: 0.0,
                        }),
                    }),
                    energy,
                    asleep: fold && now >= BEGINS,
                    someone: (energy > 0).then_some(!fold && (face.is_some() || clip.is_some())),
                    held_still: told && over.is_none(),
                    stopped: (stopped && over.is_none()).then_some(u64::MAX),
                    just_stopped: over.is_none()
                        && due().is_some_and(|at| (at..at + HOLD).contains(&now)),
                    ..Asked::default()
                },
                Priority::Conversation,
            )
        },
        |g| {
            fates.extend(g.gesture_fates.iter().map(|fate| fate.1.to_string()));
            let now = seen_at.get();
            if g.gesture.is_some() {
                gone = Some(now);
            }
            if now >= BEGINS && (g.gesture.is_some() || clip.is_none()) && began.get().is_none() {
                began.set(Some(now));
            }
            if began.get().is_some() && now < end {
                at_ms.push(now.as_millis() as u64);
                steps.push([
                    g.goals[0],
                    g.goals[1],
                    g.goals[2],
                    g.arm_goals[0],
                    g.arm_goals[1],
                ]);
            }
        },
    );
    let begun = began.get().map_or(0, |at| at.as_millis() as u64);
    let when = |index: Option<usize>| index.map(|index| at_ms[index] - begun);
    let column = |joint: usize| steps.iter().map(move |step| step[joint]);
    let low: Vec<u16> = (0..5)
        .map(|joint| column(joint).min().unwrap_or(0))
        .collect();
    let high: Vec<u16> = (0..5)
        .map(|joint| column(joint).max().unwrap_or(0))
        .collect();
    let quick: Vec<u16> = (0..5)
        .map(|joint| {
            steps
                .windows(2)
                .map(|pair| pair[0][joint].abs_diff(pair[1][joint]))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let by_servo = |step: &[u16; 5]| [step[2], step[3], step[4], step[1], step[0]].map(f32::from);
    let most = |of: &dyn Fn([f32; 5]) -> f64| {
        steps
            .iter()
            .map(|step| of(by_servo(step)))
            .fold(f64::MIN, f64::max)
    };
    let rooms: Vec<f32> = steps
        .iter()
        .map(|step| falls_back_from(f32::from(step[3])) - f32::from(step[4]))
        .collect();
    let least = (0..rooms.len()).min_by(|a, b| rooms[*a].total_cmp(&rooms[*b]));
    let first_at =
        |joint: usize, count: u16| when(steps.iter().position(|step| step[joint] == count));
    // How sudden: the change from one step's way to the next one's.
    let sudden: Vec<i32> = (0..5)
        .map(|joint| {
            let way = |a: &[u16; 5], b: &[u16; 5]| i32::from(b[joint]) - i32::from(a[joint]);
            steps
                .windows(3)
                .map(|s| (way(&s[1], &s[2]) - way(&s[0], &s[1])).abs())
                .max()
                .unwrap_or(0)
        })
        .collect();
    // The study's weight over the feet with the speed of what was written, every fifth step.
    let every: Vec<[i16; 5]> = steps
        .iter()
        .step_by(5)
        .map(|step| step.map(|count| count as i16))
        .collect();
    let feet = crate::cog::worst_moving([0; 5], &every, |_| 100_000);
    serde_json::json!({
        "stop_ms": stop.map(|stop| stop.as_millis() as u64),
        "began_ms": began.get().map(|at| (at - BEGINS).as_millis() as u64),
        "ended": format!("{:?}", report.stop),
        "fates": fates,
        "low": low, "high": high, "quick": quick,
        "back_mm": most(&|counts| crate::cog::lean_back_mm(counts)),
        "off_mm": most(&|counts| crate::cog::off_axis_mm(counts)),
        "falls_back_room": least.map(|index| rooms[index]), "falls_back_ms": when(least),
        "low_ms": (0..5).map(|joint| first_at(joint, low[joint])).collect::<Vec<_>>(),
        "high_ms": (0..5).map(|joint| first_at(joint, high[joint])).collect::<Vec<_>>(),
        "sudden": sudden,
        "gone_ms": gone.map(|at| at.saturating_sub(began.get().unwrap_or_default()).as_millis() as u64),
        "arm_windows": arm_windows(Some(Standing::new(DOWN, UP, 100, 6, 90, [950, 950]).unwrap())),
        "feet_mm": feet.map(|feet| feet.margin_mm),
        "load_nm": feet.map(|feet| feet.load_nm),
        "refused": report.tipping.refused,
        "steps": steps.len(),
    })
}

#[test]
fn every_move_against_every_limit() {
    let (Ok(from), Ok(to)) = (std::env::var("LIMITS_IN"), std::env::var("LIMITS_OUT")) else {
        return;
    };
    let number = |name: &str, or: usize| {
        std::env::var(name)
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(or)
    };
    let every = number("LIMITS_EVERY", 1).max(1);
    let faces: Vec<(bool, Option<[f32; 2]>)> = match number("LIMITS_FACES", 1) {
        1 => vec![(true, None)],
        _ => vec![
            (true, None),
            (true, Some([-1., 0.])),
            (true, Some([1., 0.])),
            (true, Some([0., -1.])),
            (true, Some([0., 1.])),
            (false, None),
        ],
    };
    let asks: Vec<Asks> = serde_json::from_slice(&std::fs::read(from).unwrap()).unwrap();
    let out = Mutex::new(std::io::LineWriter::new(std::fs::File::create(to).unwrap()));
    let mut over = None;
    let mut sent = Sent::reach(Reach::today(250));
    let mut plays: Vec<(
        &Asks,
        usize,
        Option<&'static Clip>,
        usize,
        Duration,
        Option<Duration>,
    )> = Vec::new();
    for (index, ask) in asks.iter().enumerate() {
        let path = if ask.path == "straight" {
            crate::clips::Path::Straight
        } else {
            crate::clips::Path::Smooth
        };
        let named = match ask.path.as_str() {
            "aim" => crate::aim_run::marker(&ask.name).map(Some),
            "look" => crate::clips::look(&ask.name, None).map(Some),
            "glance" => crate::clips::look(&ask.name, Some(1)).map(Some),
            "own" => crate::clips::named(&ask.name)
                .or_else(|| crate::clips::v1_only(&ask.name))
                .map(Some),
            "rest" | "fold" => Some(None),
            _ => None,
        };
        let kept = named.map(Ok).unwrap_or_else(|| {
            sent.keep_positions(
                Move {
                    name: format!("m{index}"),
                    step_ms: ask.step_ms,
                    frames: ask.frames.clone(),
                    hand_over_at_ms: None,
                },
                path,
                false,
            )
            .map(Some)
        });
        match kept {
            Err(why) => {
                let line = serde_json::json!({"name": ask.name, "size": ask.size, "index": index, "door": why});
                writeln!(out.lock().unwrap(), "{line}").unwrap();
            }
            Ok(clip) => {
                if number("LIMITS_OVER", usize::MAX) == index {
                    over = clip;
                }
                let long = match clip {
                    Some(clip) if ask.ms == 0 => Duration::from_micros(clip.duration_us()),
                    _ => Duration::from_millis(ask.ms),
                };
                for face in 0..faces.len() {
                    plays.push((ask, index, clip, face, long, None));
                    if number("LIMITS_STOPS", 1) == 1 {
                        let steps = long.as_millis() as u64 / 20;
                        plays.extend((0..steps).step_by(every).map(|step| {
                            (
                                ask,
                                index,
                                clip,
                                face,
                                long,
                                Some(Duration::from_millis(20 * step)),
                            )
                        }));
                    }
                }
            }
        }
    }
    let over = over;
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..number("LIMITS_THREADS", 4) {
            scope.spawn(|| {
                while let Some((ask, index, clip, face, long, stop)) = plays.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let mut line = play(*clip, (ask.path == "fold", over), *long, faces[*face], *stop);
                    let keys = serde_json::json!({"name": ask.name, "size": ask.size, "index": index, "face": face});
                    line.as_object_mut().unwrap().extend(keys.as_object().unwrap().clone());
                    writeln!(out.lock().unwrap(), "{line}").unwrap();
                }
            });
        }
    });
}
