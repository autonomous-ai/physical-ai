//! The moves a feeling makes that no other move of the body's could tell (the living lamp, #12872,
//! contract 0.164): surprise, a fright and shyness all looked aside the same way, and nobody who
//! watched the films could tell one from another. They are told apart by how they go, not by where:
//!
//! - `recoil` (surprised): a jolt up and back, and then quite still.
//! - `shrink` (scared): down and aside at once, a quick look back, and away again.
//! - `hide` (shy): the same way slowly, with half a look back.
//! - `droop` (sad, and big): a breath in, all of the lamp sinks slowly, the low head goes from side to
//!   side, a sigh, and it stays down. v1's `sad` and `sleepy` both only sink, and are read as sleepy.
//! - `startle` (surprised, and big): `recoil` twice as far, still for two seconds, and then the head
//!   comes down to look at what it was.
//! - `delight` (happy, and big): all of it goes up and stays up, dipping and rising to one side, then the other,
//!   then the middle. No two of the three are alike in size or time: v1's `playful` sways twice the same way, and was
//!   read as happy and as a machine.
//! - `cower` (scared, and big): `shrink` with the whole lamp: small at once, shivering, a quick look half back, and
//!   smaller again for longer. v1's `fear` goes up first and looks about, and was read as worried.
//!
//! Each is held long enough to be seen, over a second at its farthest. `recoil` goes up by the arm,
//! as [`crate::clips`]' look up does: a standing head has no room above it. `shrink` and `hide` are
//! the head's and the base's with the arm sinking a little, to each side in turn; `droop`, `delight` and `cower` are the whole lamp's. They have one size and take no level.
use crate::clips::Clip;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

const STEP_MS: u16 = 50;

/// Where a move goes: over how many steps, and to what (pitch, roll, yaw, shoulder, elbow, from the
/// pose; a lift of the head is a negative pitch). The same place again is a hold.
type Way = [(usize, [i16; 5])];

const RECOIL: &Way = &[
    (6, [-40, 0, 0, 60, 130]),
    (36, [-40, 0, 0, 60, 130]),
    (20, [0; 5]),
];
const SHRINK: &Way = &[
    (7, [130, 0, 135, 50, -100]),
    (16, [130, 0, 135, 50, -100]),
    (6, [60, 0, 45, 40, -80]),
    (6, [60, 0, 45, 40, -80]),
    (5, [130, 0, 135, 50, -100]),
    (16, [130, 0, 135, 50, -100]),
    (18, [0; 5]),
];
const HIDE: &Way = &[
    (24, [165, 25, 120, 60, -110]),
    (24, [165, 25, 120, 60, -110]),
    (12, [85, 10, 40, 45, -80]),
    (10, [85, 10, 40, 45, -80]),
    (12, [175, 30, 135, 75, -135]),
    (14, [175, 30, 135, 75, -135]),
    (28, [0; 5]),
];
const DROOP: &Way = &[
    (12, [-30, 0, 0, 0, 40]),
    (40, [170, 0, 0, 170, -260]),
    (16, [170, 0, 80, 170, -260]),
    (28, [170, 0, -80, 170, -260]),
    (18, [170, 0, 0, 170, -260]),
    (10, [140, 0, 0, 150, -200]),
    (18, [180, 0, 0, 180, -280]),
    (24, [180, 0, 0, 180, -280]),
    (36, [0; 5]),
];
const STARTLE: &Way = &[
    (11, [-60, 0, 0, 100, 260]),
    (44, [-60, 0, 0, 100, 260]),
    (16, [40, 0, 0, 30, 100]),
    (18, [40, 0, 0, 30, 100]),
    (22, [0; 5]),
];

const DELIGHT: &Way = &[
    (10, [-40, 50, 70, 70, 200]),
    (6, [20, 20, 85, 30, 110]),
    (7, [-50, 90, 100, 90, 240]),
    (5, [-50, 90, 100, 90, 240]),
    (17, [-10, -60, -120, 60, 160]),
    (5, [30, -40, -110, 30, 100]),
    (6, [-40, -80, -90, 80, 220]),
    (8, [0, 20, -10, 40, 130]),
    (9, [-60, 0, 0, 110, 270]),
    (18, [-60, 0, 0, 110, 270]),
    (24, [0; 5]),
];
const COWER: &Way = &[
    (11, [160, 0, 130, 150, -240]),
    (6, [160, 0, 130, 150, -240]),
    (2, [160, 14, 122, 150, -240]),
    (2, [160, -14, 134, 150, -240]),
    (2, [160, 14, 124, 150, -240]),
    (2, [160, 0, 130, 150, -240]),
    (10, [160, 0, 130, 150, -240]),
    (6, [100, 0, 50, 140, -220]),
    (5, [100, 0, 50, 140, -220]),
    (6, [180, 0, 145, 165, -270]),
    (8, [180, 0, 145, 165, -270]),
    (2, [180, 14, 137, 165, -270]),
    (2, [180, -14, 147, 165, -270]),
    (2, [180, 0, 145, 165, -270]),
    (22, [180, 0, 145, 165, -270]),
    (40, [0; 5]),
];

/// Each move's last side: the left when true.
type Sides = [AtomicBool; 7];

/// The move `name`, to the other side than its own last time. None for any other name.
pub fn played(name: &str) -> Option<&'static Clip> {
    static SIDES: Sides = [const { AtomicBool::new(false) }; 7];
    played_on(name, &SIDES)
}

fn played_on(name: &str, sides: &Sides) -> Option<&'static Clip> {
    static MADE: LazyLock<[[Clip; 2]; 7]> = LazyLock::new(|| {
        [
            ("recoil", RECOIL),
            ("shrink", SHRINK),
            ("hide", HIDE),
            ("droop", DROOP),
            ("startle", STARTLE),
            ("delight", DELIGHT),
            ("cower", COWER),
        ]
        .map(|(name, way)| [1, -1].map(|side| drawn(name, way, side)))
    });
    let index = MADE.iter().position(|made| made[0].name == name)?;
    let left = sides[index].fetch_xor(true, Ordering::Relaxed);
    Some(&MADE[index][usize::from(left)])
}

/// Eased from each place to the next, from the pose.
fn drawn(name: &'static str, way: &Way, side: i16) -> Clip {
    let mut frames = vec![[0; 5]];
    let mut from = [0; 5];
    for (steps, mut to) in way.iter().copied() {
        // A turn and the lean that goes with it.
        to[1] *= side;
        to[2] *= side;
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            let share = t * t * (3.0 - 2.0 * t);
            frames.push(std::array::from_fn(|joint| {
                let (from, to) = (f32::from(from[joint]), f32::from(to[joint]));
                (from + (to - from) * share).round() as i16
            }));
        }
        from = to;
    }
    Clip {
        name,
        step_ms: STEP_MS,
        frames: Box::leak(frames.into_boxed_slice()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::BodyMoveRequest;

    /// Its whole speed, joint by joint, and the farthest it goes: what the generator's clips keep to
    /// ([`crate::clips`]' tests).
    #[test]
    fn each_is_eased_from_the_pose_and_back_inside_the_generators_bounds() {
        const FASTEST: [f32; 5] = [900.0, 1_300.0, 1_000.0, 800.0, 800.0];
        const FARTHEST: [i16; 5] = [200, 200, 150, 350, 350];
        for name in BodyMoveRequest::FELT {
            for clip in [played(name).unwrap(), played(name).unwrap()] {
                assert_eq!(clip.name, name);
                assert_eq!(clip.frames.first(), Some(&[0; 5]), "{name}");
                assert_eq!(clip.frames.last(), Some(&[0; 5]), "{name}");
                for pair in clip.frames.windows(2) {
                    for joint in 0..5 {
                        let step = f32::from((pair[1][joint] - pair[0][joint]).abs());
                        let speed = step * 1_000.0 / f32::from(clip.step_ms);
                        assert!(speed <= FASTEST[joint], "{name} {joint}: {speed}");
                        assert!(pair[1][joint].abs() <= FARTHEST[joint], "{name}");
                    }
                }
            }
        }
        assert!(played("nod").is_none());
    }

    /// From the stand, no frame is a pose where the CAD sweep has the head meet the lamp or the desk.
    #[test]
    fn each_stays_clear_of_the_lamp_and_the_desk() {
        const SLOT: [usize; 5] = [2, 3, 4, 1, 0];
        // The base, shoulder, elbow, head roll and head pitch a lamp stands at.
        const STAND: [f32; 5] = [2_048.0, 2_650.0, 2_600.0, 2_044.0, 1_772.0];
        for name in BodyMoveRequest::FELT {
            for clip in [played(name).unwrap(), played(name).unwrap()] {
                for frame in clip.frames {
                    let at =
                        std::array::from_fn(|joint| STAND[joint] + f32::from(frame[SLOT[joint]]));
                    let judged = crate::collide::judge(at);
                    assert_eq!(judged, crate::collide::Sweep::Clear, "{name} {frame:?}");
                }
            }
        }
    }

    /// The times the base turns back, and where: a sway that goes the same way twice is read as a machine.
    #[test]
    fn a_great_joy_is_up_all_the_while_and_never_the_same_twice() {
        let clip = played("delight").unwrap();
        let there = &clip.frames[8..clip.frames.len() - 16];
        assert!(there.iter().all(|frame| frame[4] >= 90), "it stays up");
        let mut turns: Vec<(usize, i16)> = Vec::new();
        for (at, step) in clip.frames.windows(3).enumerate() {
            let (before, after) = (step[1][4] - step[0][4], step[2][4] - step[1][4]);
            if before > 0 && after <= 0 {
                turns.push((at, step[1][4]));
            }
        }
        assert!(turns.len() >= 3, "it goes up three times: {turns:?}");
        for pair in turns.windows(3) {
            assert_ne!(pair[1].0 - pair[0].0, pair[2].0 - pair[1].0, "in time");
        }
        let mut heights: Vec<i16> = turns.iter().map(|turn| turn.1).collect();
        heights.sort_unstable();
        heights.dedup();
        assert_eq!(heights.len(), turns.len(), "in size: {turns:?}");
    }

    /// Down at once and small until it goes back: never above where it stood.
    #[test]
    fn a_terror_is_small_from_its_first_moment() {
        let clip = played("cower").unwrap();
        assert!(
            clip.frames
                .iter()
                .all(|frame| frame[0] >= 0 && frame[4] <= 0)
        );
        let small = |frame: &[i16; 5]| frame[0] >= 100 && frame[4] <= -200;
        let first = clip.frames.iter().position(small).unwrap();
        assert!(first * usize::from(clip.step_ms) <= 600);
        let last = clip.frames.iter().rposition(small).unwrap();
        assert!(clip.frames[first..=last].iter().all(small));
        assert!((last - first) * usize::from(clip.step_ms) >= 4_000);
    }

    #[test]
    fn a_fright_goes_at_once_and_shyness_slowly_to_each_side_in_turn() {
        let away_ms = |name| {
            let clip = played(name).unwrap();
            let most = clip.frames.iter().map(|frame| frame[0].abs()).max();
            let there = clip.frames.iter().position(|f| Some(f[0].abs()) == most);
            there.unwrap() * usize::from(clip.step_ms)
        };
        assert!(away_ms("hide") > 2 * away_ms("shrink"));
        let sides = Sides::default();
        let side = |name| {
            let frames = played_on(name, &sides).unwrap().frames;
            frames.iter().map(|frame| frame[2]).sum::<i16>().signum()
        };
        // A move between them changes no other's side.
        let first = side("shrink");
        played_on("recoil", &sides).unwrap();
        assert_eq!(side("hide"), -side("hide"));
        assert_eq!(side("shrink"), -first);
    }
}
