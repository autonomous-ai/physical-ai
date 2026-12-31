//! The whole-arm looks played on `body/move` (contract 0.71, piece Q; Builder 4's [`crate::aim`]):
//! `aim_desk`, `aim_user`, `aim_wall`, `aim_left`, `aim_right`, `aim_up` and `aim_down`. The door takes a
//! still marker for each ([`marker`]); the motor loop swaps it, as it swaps `look_at_face`'s, for the move made from
//! the pose the lamp is in and the reach it has now ([`played`]): the base inside the body's own
//! span (`own_yaw_reach`, up to 42 degrees), the head inside its bounds and the arm inside its
//! window, each no farther than a gesture may take it. The body then holds it to its reach, speeds
//! and V1's anti-tip rule as it plays, as every clip.
//!
//! A look any pose of which the CAD sweep doesn't call clear of the lamp and the desk
//! ([`crate::collide`]) isn't made at all ([`played`] gives none): from another pose than the
//! stand, or with little reach, the aim may find no clear pose, and the way there may cross one
//! that isn't (Reviewer 4's HOLD on #12656; the PM's ruling 2, hardware safety).
//!
//! The aim's grid is made once, off the motor loop ([`warm`]): the first aim took 15 ms on M2,
//! each one after under a millisecond.

use crate::aim::{self, Look};
use crate::clips::Clip;
use crate::collide::{self, Sweep};
use crate::lease::{REST_SLACK, REST_STOPPED_STEPS, THERE_STEPS, THERE_WITHIN};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

/// The markers the door takes, one for each move, still (every frame nothing).
static MARKERS: [Clip; aim::MOVES.len()] = {
    const STILL: &[[i16; 5]] = &[[0; 5], [0; 5]];
    let mut all = [Clip {
        name: "",
        step_ms: aim::STEP_MS,
        frames: STILL,
    }; aim::MOVES.len()];
    let mut index = 0;
    while index < aim::MOVES.len() {
        all[index].name = aim::MOVES[index].0;
        index += 1;
    }
    all
};

/// The door's marker for the whole-arm move `name`, if it is one.
pub fn marker(name: &str) -> Option<&'static Clip> {
    MARKERS.iter().find(|marker| marker.name == name)
}

/// The move's name and look, if `clip` is one of the markers.
pub fn marked(clip: &Clip) -> Option<(&'static str, Look)> {
    let marker = MARKERS.iter().find(|marker| std::ptr::eq(*marker, clip))?;
    aim::named(marker.name).map(|look| (marker.name, look))
}

/// Builds the aim's grid once, on a thread of its own, so no motor step makes it.
pub fn warm() {
    static WARMED: OnceLock<()> = OnceLock::new();
    WARMED.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("aim-warm".into())
            .spawn(|| {
                let _ = aim::aim(aim::MOVES[0].1);
            });
    });
}

/// What the motor loop knows of the lamp's reach as a whole-arm look begins, for [`spans`].
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    /// Where the head and base are, as the motor loop commands them: pitch, roll, yaw.
    pub head: [f32; 3],
    /// The shoulder's and the elbow's own goals: the pose a move is laid over, with nothing of the
    /// last move, its lead or a lean in it.
    pub arm: [f32; 2],
    /// The pose's home now (pitch, roll, yaw), around which the base's own span lies.
    pub home: [f32; 3],
    /// The body's own base span either way (`own_yaw_reach`).
    pub own_yaw: (f32, f32),
    /// How far a gesture may take each joint either way, a drawn move's order (pitch, roll, yaw,
    /// shoulder, elbow).
    pub gesture: ([f32; 5], [f32; 5]),
    /// The pose's own bounds for the head and base (pitch, roll, yaw), least and most.
    pub bounds: ([f32; 3], [f32; 3]),
    /// The shoulder's and the elbow's windows.
    pub arm_windows: [(u16, u16); 2],
}

/// The pose by servo ID (base yaw, shoulder, elbow, head roll, head pitch) and the span each joint
/// is held to: the base within its own span around home and a gesture's reach around where it is;
/// the shoulder and the elbow within a gesture's reach around where they are, inside their windows;
/// the roll and the pitch within a gesture's reach, inside the pose's bounds.
pub fn spans(reach: Reach) -> ([u16; crate::JOINT_COUNT], [[u16; 2]; crate::JOINT_COUNT]) {
    // Around the pose in whole counts, as the look is laid over that, and never a part of a count
    // wider than the reach: a look one count past it is dropped whole as it begins.
    let around = |at: f32, less: f32, more: f32, (least, most): (f32, f32)| -> [u16; 2] {
        let at = at.round();
        [
            (at - less).max(least).ceil().clamp(0.0, 4_095.0) as u16,
            (at + more).min(most).floor().clamp(0.0, 4_095.0) as u16,
        ]
    };
    let window = |index: usize| {
        let (least, most) = reach.arm_windows[index];
        (f32::from(least), f32::from(most))
    };
    let (head, arm) = (reach.head, reach.arm);
    let (low, high) = reach.gesture;
    let (least, most) = reach.bounds;
    let (own_low, own_high) = reach.own_yaw;
    let pose =
        [head[2], arm[0], arm[1], head[1], head[0]].map(|at| at.round().clamp(0.0, 4_095.0) as u16);
    let spans = [
        around(
            head[2],
            own_low,
            own_high,
            (reach.home[2] - own_low, reach.home[2] + own_high),
        ),
        around(arm[0], low[3], high[3], window(0)),
        around(arm[1], low[4], high[4], window(1)),
        around(head[1], low[1], high[1], (least[1], most[1])),
        around(head[0], low[0], high[0], (least[0], most[0])),
    ];
    (pose, spans)
}

/// The fate of a look with no clear way there, as the journal and `act/progress` tell it.
pub const NOT_CLEAR: &str = "dropped: it would meet the lamp or the desk";

/// How many moves are kept made: a lamp aims from a few poses, so few are ever made.
const MOST_KEPT: usize = 256;

/// Every frame, laid over `pose` (counts by servo ID), is a pose the sweep calls clear. The frames
/// are in a drawn move's order: pitch, roll, yaw, shoulder, elbow.
fn stays_clear(pose: [u16; crate::JOINT_COUNT], frames: &[[i16; 5]]) -> bool {
    const SLOT: [usize; crate::JOINT_COUNT] = [2, 3, 4, 1, 0];
    frames.iter().all(|frame| {
        let at =
            std::array::from_fn(|joint| f32::from(pose[joint]) + f32::from(frame[SLOT[joint]]));
        collide::judge(at) == Sweep::Clear
    })
}

/// The whole-arm move `look` from `pose` (counts by servo ID: base yaw, shoulder, elbow, head roll,
/// head pitch) held to `spans` (the same order), named `name`, open to a newer move
/// from the moment it is there (`blend::register`). None when any pose of it, the one it starts
/// from too, isn't one the sweep calls clear. Each pose and span is made and judged once and kept,
/// at most [`MOST_KEPT`].
///
/// `held` is what an earlier look holds the lamp at over `pose` (a drawn move's order), or nothing.
/// With one, the look goes straight from there to where it looks, if every pose on that way is clear
/// too; else it is the look from the pose, which begins once the earlier one has eased out.
pub fn played(
    name: &'static str,
    look: Look,
    pose: [u16; crate::JOINT_COUNT],
    spans: [[u16; 2]; crate::JOINT_COUNT],
    held: [i16; crate::JOINT_COUNT],
) -> Option<&'static Clip> {
    let own = made(name, look, pose, spans, [0; crate::JOINT_COUNT])?;
    if held == [0; crate::JOINT_COUNT] {
        return Some(own);
    }
    let Some(straight) = made(name, look, pose, spans, held) else {
        return Some(own);
    };
    looks().insert(straight.frames.as_ptr() as usize, own);
    Some(straight)
}

/// Every look made, by the address of its frames, to the same look begun from the pose.
fn looks() -> MutexGuard<'static, HashMap<usize, &'static Clip>> {
    static LOOKS: OnceLock<Mutex<HashMap<usize, &'static Clip>>> = OnceLock::new();
    LOOKS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Whether the lamp's motors have come to where a look has their goals (Peter-actor on #12831,
/// 8054368243: a head that lifts slowly was 32 to 87 counts off its goal when its look was said
/// done). The head's pitch and the base by the lease's own numbers ([`crate::lease`]): within
/// `THERE_WITHIN` of their goals and still for `THERE_STEPS`, or stopped inside `REST_SLACK` for
/// `REST_STOPPED_STEPS`. An arm that holds its weight often stops further from its goal than that
/// (lamp-dbda on 25 Dec, standing still: over 24 counts in a third of the seconds), so the arm is
/// there however far it stopped, once it has for `REST_STOPPED_STEPS`; within `THERE_WITHIN` of its
/// goals `THERE_STEPS` are enough. An arm still lifting at 30 counts a second passes for stopped over
/// those (Peter-actor on #12831, 8055208205: `aim_desk` said done with its elbow 36 counts short).
#[derive(Clone, Copy, Debug, Default)]
pub struct Arrival {
    goals: [u16; 2],
    positions: [u16; 2],
    /// Steps the head and the base, their goals and their motors, have been still.
    still: u32,
    head: Stopped,
    arm: Stopped,
    there: bool,
}

/// How long two motors have stood: none further than `THERE_WITHIN` from where they were when the
/// count began. One that goes on by less than a count a step is seen to move, too.
#[derive(Clone, Copy, Debug, Default)]
struct Stopped {
    at: [u16; 2],
    steps: u32,
}

fn near(a: [u16; 2], b: [u16; 2], by: u16) -> bool {
    std::iter::zip(a, b).all(|(a, b)| a.abs_diff(b) <= by)
}

impl Stopped {
    fn step(&mut self, positions: [u16; 2]) -> u32 {
        if near(self.at, positions, THERE_WITHIN as u16) {
            self.steps += 1;
        } else {
            (self.at, self.steps) = (positions, 0);
        }
        self.steps
    }
}

impl Arrival {
    /// One step on: whether the goals are the look's own now, the goals and positions of the head's
    /// pitch and the base, and the arm's. Once there, it stays so while the goals are.
    pub fn step(
        &mut self,
        due: bool,
        goals: [u16; 2],
        positions: [u16; 2],
        arm_goals: [u16; 2],
        arm_at: [u16; 2],
    ) -> bool {
        if !due {
            *self = Self::default();
            return false;
        }
        let still = near(self.goals, goals, 1) && near(self.positions, positions, 1);
        self.still = if still { self.still + 1 } else { 0 };
        (self.goals, self.positions) = (goals, positions);
        let (head, arm) = (self.head.step(positions), self.arm.step(arm_at));
        let on_goal = near(goals, positions, THERE_WITHIN as u16) && self.still >= THERE_STEPS;
        let short = near(goals, positions, REST_SLACK) && head >= REST_STOPPED_STEPS;
        let arm_there = (near(arm_goals, arm_at, THERE_WITHIN as u16) && arm >= THERE_STEPS)
            || arm >= REST_STOPPED_STEPS;
        self.there |= (on_goal || short) && arm_there;
        self.there
    }
}

/// Whether `clip` is a whole-arm look made here.
pub fn is_look(clip: &Clip) -> bool {
    looks().contains_key(&(clip.frames.as_ptr() as usize))
}

/// Whether `at`, the offsets a look has now, are the ones it holds: neither its way there nor its way
/// home.
pub fn holds(clip: &Clip, at: [f32; crate::JOINT_COUNT]) -> bool {
    is_look(clip)
        && crate::blend::hand_over_at(clip)
            .and_then(|held| clip.at(held.as_micros().try_into().unwrap_or(u64::MAX)))
            == Some(at)
}

/// `clip` as it is to begin from the pose itself: a look made to begin where an earlier one held the
/// lamp would jump there. Any other clip is itself.
pub fn from_the_pose(clip: &'static Clip) -> &'static Clip {
    looks()
        .get(&(clip.frames.as_ptr() as usize))
        .copied()
        .unwrap_or(clip)
}

fn made(
    name: &'static str,
    look: Look,
    pose: [u16; crate::JOINT_COUNT],
    spans: [[u16; 2]; crate::JOINT_COUNT],
    held: [i16; crate::JOINT_COUNT],
) -> Option<&'static Clip> {
    type Key = (
        &'static str,
        [u16; crate::JOINT_COUNT],
        [[u16; 2]; crate::JOINT_COUNT],
        [i16; crate::JOINT_COUNT],
    );
    static KEPT: OnceLock<Mutex<HashMap<Key, Option<&'static Clip>>>> = OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    let key = (name, pose, spans, held);
    if let Some(clip) = kept
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)
    {
        return *clip;
    }
    let drawn = aim::frames_from(look, pose, spans, held);
    let clip = stays_clear(pose, &drawn.frames).then(|| {
        let clip: &'static Clip = Box::leak(Box::new(Clip {
            name,
            step_ms: drawn.step_ms,
            frames: Box::leak(drawn.frames.into_boxed_slice()),
        }));
        if let Some(at) = drawn.hand_over_at_ms {
            crate::blend::register(clip, at);
        }
        looks().insert(clip.frames.as_ptr() as usize, clip);
        clip
    });
    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
    if kept.len() < MOST_KEPT {
        kept.insert(key, clip);
    }
    clip
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_is_there_once_its_motors_are() {
        // Steps until it is there, the pitch and the elbow where they are at each.
        let steps = |pitch: fn(u16) -> u16, elbow: fn(u16) -> u16| {
            let mut arrival = Arrival::default();
            (0..200).find(|&step| {
                arrival.step(
                    true,
                    [1_800, 2_000],
                    [pitch(step), 2_000],
                    [2_700, 2_500],
                    [2_700, elbow(step)],
                )
            })
        };
        let near = THERE_STEPS as u16;
        assert_eq!(steps(|_| 1_800, |_| 2_500), Some(near));
        // Half a count a step from 40 off: not before it is within the lease's six.
        let slow = steps(|step| 1_840 - (step / 2).min(40), |_| 2_500).unwrap();
        assert!((68..80).contains(&slow), "{slow}");
        // Stopped short inside the slack, after the lease's second; past it, never.
        let stopped = Some(REST_STOPPED_STEPS as u16);
        assert_eq!(steps(|_| 1_820, |_| 2_500), stopped);
        assert_eq!(steps(|_| 1_830, |_| 2_500), None);
        // An arm that moves on two counts a step is waited for, and so is one of 30 counts a
        // second, which is nowhere more than six from where it was 0.2 s ago.
        let arm = steps(|_| 1_800, |step| 2_600 - (2 * step).min(100)).unwrap();
        assert!((47..=50 + near).contains(&arm), "{arm}");
        let slow = steps(|_| 1_800, |step| 2_560 - (step * 3 / 5).min(60)).unwrap();
        assert!((90..=100 + near).contains(&slow), "{slow}");
        // One that stops short of its goals under its weight is there after the lease's second.
        assert_eq!(steps(|_| 1_800, |_| 2_530), stopped);
        // The goals left, it begins again.
        let mut arrival = Arrival::default();
        let (head, arm) = ([1_800, 2_000], [2_700, 2_500]);
        let mut at = |due| arrival.step(due, head, head, arm, arm);
        assert!((0..=near).map(|_| at(true)).last().unwrap());
        assert!(!at(false) && !at(true));
    }

    #[test]
    fn each_move_has_a_still_marker_the_loop_knows() {
        for (name, look) in aim::MOVES {
            let marker = marker(name).unwrap();
            assert_eq!(marker.name, name);
            assert!(marker.frames.iter().all(|frame| *frame == [0; 5]));
            assert_eq!(marked(marker), Some((name, look)));
        }
        assert!(marker("look_left").is_none());
        // Only the marker itself, never a clip of the same name and frames.
        let copy = Clip {
            ..*marker("aim_user").unwrap()
        };
        assert_eq!(marked(&copy), None);
    }

    /// Peter-actor's hold on #12656: each joint's span is the gesture's reach around where it is,
    /// inside its own window or bounds, and the base's is also inside its own span around home,
    /// so a span widened for any one joint fails here, whatever pose the lamp is in.
    #[test]
    fn each_joints_span_is_its_reach_around_it_inside_its_window() {
        let reach = Reach {
            head: [1_900.0, 2_044.0, 2_100.0],
            arm: [2_650.0, 2_600.0],
            home: [1_900.0, 2_044.0, 2_015.0],
            own_yaw: (480.0, 480.0),
            gesture: (
                [398.0, 1.0, 250.0, 918.0, 875.0],
                [1_016.0, 1.0, 250.0, 378.0, 378.0],
            ),
            bounds: ([1_670.0, 2_043.0, 1_535.0], [2_100.0, 2_045.0, 2_495.0]),
            arm_windows: [(2_030, 2_700), (2_027, 2_650)],
        };
        let (pose, held) = super::spans(reach);
        assert_eq!(pose, [2_100, 2_650, 2_600, 2_044, 1_900]);
        // The base: 480 either side of where it is, but never past home ± 480.
        assert_eq!(held[0], [1_620, 2_495]);
        // The shoulder: 918 under and 378 over where it is, inside its window 2,030 to 2,700.
        assert_eq!(held[1], [2_030, 2_700]);
        // The elbow: inside its window 2,027 to 2,650.
        assert_eq!(held[2], [2_027, 2_650]);
        // The roll: one count either way, inside the pose's bounds.
        assert_eq!(held[3], [2_043, 2_045]);
        // The pitch: 398 up, 1,016 down, inside the pose's bounds 1,670 to 2,100.
        assert_eq!(held[4], [1_670, 2_100]);
        // A narrower window narrows only its own joint.
        let tight = super::spans(Reach {
            arm_windows: [(2_600, 2_660), (2_027, 2_650)],
            ..reach
        });
        assert_eq!(tight.1[1], [2_600, 2_660]);
        assert_eq!(tight.1[2], held[2]);
        // A smaller gesture reach for the arm narrows it inside the window.
        let short = super::spans(Reach {
            gesture: (
                [398.0, 1.0, 250.0, 100.0, 100.0],
                [1_016.0, 1.0, 250.0, 50.0, 50.0],
            ),
            ..reach
        });
        assert_eq!((short.1[1], short.1[2]), ([2_550, 2_700], [2_500, 2_650]));
    }

    /// Asked to look left with the base at 2071.6, turned to a face, it got 481 counts where 480 are
    /// its reach, and the look was dropped whole (3 of 30 plays on the virtual lamp, 27 Dec).
    #[test]
    fn a_look_from_between_two_counts_stays_inside_its_reach() {
        for tenth in 0..=20 {
            let part = tenth as f32 / 10.0;
            for (turned, own) in [(-57.0, 480.0), (57.0, 480.0), (57.0, 479.6)] {
                let reach = Reach {
                    head: [1_760.0 + part, 2_085.0, 2_015.0 + turned + part],
                    arm: [2_461.0 + part, 2_295.0 + part],
                    home: [1_817.0, 2_085.0, 2_015.0],
                    own_yaw: (own, own),
                    gesture: (
                        [220.0, 220.0, own, 360.0, 360.0],
                        [220.0, 220.0, own, 360.0, 360.0],
                    ),
                    bounds: ([1_512.0, 2_084.0, 1_535.0], [2_926.0, 2_086.0, 2_495.0]),
                    arm_windows: [(1_728, 2_999), (1_630, 2_936)],
                };
                let (pose, held) = super::spans(reach);
                for (name, look) in aim::MOVES {
                    let drawn = aim::frames_from(look, pose, held, [0; crate::JOINT_COUNT]);
                    for frame in &drawn.frames {
                        for (joint, &offset) in frame.iter().enumerate() {
                            let (low, high) = (reach.gesture.0[joint], reach.gesture.1[joint]);
                            assert!(
                                (-low..=high).contains(&f32::from(offset)),
                                "{name} from {:?}: joint {joint} goes {offset}",
                                reach.head
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_move_is_made_once_for_a_pose_and_its_way_back_may_be_taken() {
        let pose = [2015, 2650, 2600, 2044, 1900];
        let (name, look) = aim::MOVES[3];
        let first = played(name, look, pose, aim::STOPS, [0; 5]).unwrap();
        assert!(std::ptr::eq(
            first,
            played(name, look, pose, aim::STOPS, [0; 5]).unwrap()
        ));
        assert_eq!(first.name, name);
        assert_eq!(first.frames.first(), Some(&[0; 5]));
        assert_eq!(first.frames.last(), Some(&[0; 5]));
        assert!(crate::blend::hand_over_at(first).is_some());
        assert!(is_look(first) && !is_look(marker(name).unwrap()));
        // The base stays inside the span it is given.
        let narrow = [
            [1965, 2065],
            aim::STOPS[1],
            aim::STOPS[2],
            aim::STOPS[3],
            aim::STOPS[4],
        ];
        let held = played(name, look, pose, narrow, [0; 5]).unwrap();
        assert!(
            held.frames
                .iter()
                .all(|frame| (-50..=50).contains(&frame[2])),
            "{:?}",
            held.frames
        );
    }

    /// Over a look that holds, the next goes straight from there when the whole way is clear, every
    /// frame judged; else it is the look from the pose. Either way it knows the look from the pose,
    /// for when it can't begin where the first one held.
    #[test]
    fn a_look_over_another_is_judged_all_the_way_from_where_that_one_holds() {
        let pose = [2015, 2650, 2600, 2044, 1900];
        let mut straight = Vec::new();
        for (first, one) in aim::MOVES {
            let held = played(first, one, pose, aim::STOPS, [0; 5]).unwrap();
            let there = crate::blend::hand_over_at(held).unwrap().as_millis() as usize;
            let held = held.frames[there / usize::from(held.step_ms)];
            for (then, other) in aim::MOVES {
                let own = played(then, other, pose, aim::STOPS, [0; 5]).unwrap();
                let next = played(then, other, pose, aim::STOPS, held).unwrap();
                assert!(stays_clear(pose, next.frames), "{first} then {then}");
                assert!(is_look(next) && std::ptr::eq(from_the_pose(next), own));
                assert!(std::ptr::eq(from_the_pose(own), own));
                if next.frames[0] == held {
                    straight.push((first, then));
                }
            }
        }
        eprintln!("straight there: {} of 25: {straight:?}", straight.len());
        for pair in [("aim_left", "aim_right"), ("aim_right", "aim_left")] {
            assert!(straight.contains(&pair), "{pair:?} not in {straight:?}");
        }
    }

    /// Reviewer 4's HOLD on #12656: from a pose other than the stand (the arm leaning, the head low),
    /// with a reach too short to leave where the head may meet the lamp, the aim finds no clear pose:
    /// no look is made, nor the second time it's asked.
    #[test]
    fn with_no_clear_pose_in_reach_no_look_is_made() {
        let pose = [2_015, 2_900, 2_300, 2_044, 2_300];
        assert_ne!(collide::judge(pose.map(f32::from)), Sweep::Clear);
        let spans = pose.map(|at| [at - 40, at + 40]);
        for (name, look) in aim::MOVES {
            assert!(!aim::aim_inside(look, spans).clear, "{name}");
            for _ in 0..2 {
                assert!(played(name, look, pose, spans, [0; 5]).is_none(), "{name}");
            }
        }
    }

    /// The pose it starts from and the pose it ends in are both clear, and the way between them isn't.
    #[test]
    fn a_look_whose_way_there_is_not_clear_is_not_made() {
        let pose = [2_015, 2_950, 2_750, 2_044, 2_200];
        assert_eq!(collide::judge(pose.map(f32::from)), Sweep::Clear);
        let (name, look) = aim::MOVES[0];
        assert!(aim::aim_inside(look, aim::STOPS).clear);
        assert!(played(name, look, pose, aim::STOPS, [0; 5]).is_none());
    }

    /// At every height the lamp stands or sits at, from the fold to its stand, each look still plays.
    #[test]
    fn from_the_fold_to_the_stand_every_look_is_made() {
        for part in 0..=10_u16 {
            let arm = [2_050 + 60 * part, 2_047 + 553 * part / 10];
            for pitch in [1_760, 1_900, 2_000] {
                let pose = [2_015, arm[0], arm[1], 2_044, pitch];
                let spans = [
                    [2_015 - 480, 2_015 + 480],
                    [arm[0] - 350, arm[0] + 350],
                    [arm[1] - 350, arm[1] + 350],
                    [2_043, 2_045],
                    [pitch - 200, pitch + 80],
                ];
                for (name, look) in aim::MOVES {
                    assert!(
                        played(name, look, pose, spans, [0; 5]).is_some(),
                        "{name} from {pose:?}"
                    );
                }
            }
        }
    }
}
