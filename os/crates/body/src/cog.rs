//! V1's anti-tip rule (#641, #642 in the first lamp software): how far the
//! lamp's centre of gravity sits off its base's axis, by V1's own body model
//! (`hal/drivers/motors/recording_stability.py` on `robots/lamp/urdf/lamp.urdf`,
//! converted for `lamp-lean` as `deploy/lamp-4ace/lean-first-software.json`,
//! which agrees with V1's `cog_offset_mm` to 0.03 mm), and V1's two limits:
//!
//! - [`CLIP_MM`], 22 mm (V1's `SAFETY.md` `motion.max_cog_offset_mm`): a
//!   recording any frame of which takes the centre of gravity farther than
//!   this off the axis, in any direction, is refused whole before it plays
//!   (V1 `check_stable`), with a warning from 85% of it. A commanded move is
//!   cut short before it leans the lamp back past it (V1 `/servo/move`,
//!   `nudge`).
//! - [`LOOK_MM`], 16 mm (V1 `MAX_LEAN_BACK_MM`): a pose the lamp takes by
//!   itself, following a face or a mood, is cut short before it leans the
//!   lamp back past it (V1 `distribute_pitch`).
//!
//! Cut short as V1 cut it ([`limit_lean_back`]): the step from where the
//! goals were to where they are wanted is shortened, by halving ten times,
//! to the largest share of it that stays inside; a pose already past the
//! limit may only come forward.
//!
//! The masses are V1's estimates (1.49 kg against 7 kg on the spec), so the
//! millimetres are V1's, not a measurement of any lamp (docs/lean.md).
//!
//! Beside it, and refusing nothing: [`worst_moving`], how close a clip's
//! own speed brings the lamp to tipping and how hard it works each joint,
//! on the body study's masses (`lean-cad.json`, docs/body-study.md: from the
//! CAD, not yet weighed) and the lamp's real feet; and [`past_stops`], a
//! joint asked past V1's limits for it.

use crate::JOINT_COUNT;
use pai_lean::{Angles, Geometry, Joint, Model};
use std::sync::LazyLock;

/// V1's tip-over ceiling for recordings and commanded moves, mm.
pub const CLIP_MM: f64 = 22.0;
/// V1's lean-back ceiling for what the lamp does by itself, mm.
pub const LOOK_MM: f64 = 16.0;
/// V1 warns of a recording from this share of [`CLIP_MM`] up.
pub const WARN_SHARE: f64 = 0.85;

/// How far inside the feet the lamp's weight must keep pressing while it
/// moves, mm (docs/body-study.md, "What this allows").
pub const FEET_MM: f64 = 10.0;
/// What a joint's servo is rated to hold for long, newton metres.
pub const RATED_NM: f64 = 0.98;

struct Body {
    model: Model,
    /// Base yaw's angle at V1's zero: the arm's own heading is x there.
    yaw_zero: f64,
}

static BODY: LazyLock<Body> = LazyLock::new(|| {
    let geometry = Geometry::from_json(include_str!(
        "../../../deploy/lamp-4ace/lean-first-software.json"
    ))
    .expect("V1's body model parses");
    let yaw_zero = geometry
        .links
        .iter()
        .find(|link| link.joint == Joint::BaseYaw)
        .map_or(0.0, |link| link.angle_zero_rad);
    Body {
        model: Model::new(geometry).expect("V1's body model is valid"),
        yaw_zero,
    }
});

/// The body study's lamp: 4.0 kg, the stricter of its two cases (without the
/// base plate).
static STUDY: LazyLock<Model> = LazyLock::new(|| {
    Geometry::from_json(include_str!("../../../deploy/robots/lamp/lean-cad.json"))
        .and_then(Model::new)
        .expect("the body study's model is valid")
});

/// Whether every count is one a servo can be at, 0 to 4,095. A count
/// outside is refused, not clamped: clamped, lamp-4ace's elbow goal of
/// 37,639 read as 4,095 and was cut toward and written (2026-10-17).
fn in_range(counts: [f32; JOINT_COUNT]) -> bool {
    counts.iter().all(|count| (0.0..=4_095.0).contains(count))
}

/// Radians of encoder counts, servo IDs 1..5 (`Joint::index` order), each
/// 0 to 4,095.
fn radians(counts: [f32; JOINT_COUNT]) -> [f64; JOINT_COUNT] {
    counts.map(|count| (f64::from(count) - 2048.0) * std::f64::consts::TAU / 4096.0)
}

fn centre_mm(radians: [f64; JOINT_COUNT]) -> [f64; 2] {
    let angles = Angles::new(radians).expect("counts 0..4095 are within -pi..pi");
    let [x, y, _] = BODY.model.check_pose(angles).centre_of_mass_m;
    [x * 1000.0, y * 1000.0]
}

/// How far (mm) the centre of gravity sits off the base's axis, in any
/// direction (V1 `cog_offset_mm`). Counts by servo ID 1..5; a pose with a
/// count outside 0..=4,095 is infinitely far.
pub fn off_axis_mm(counts: [f32; JOINT_COUNT]) -> f64 {
    if !in_range(counts) {
        return f64::INFINITY;
    }
    let [x, y] = centre_mm(radians(counts));
    x.hypot(y)
}

/// How far (mm) the centre of gravity sits behind the base's axis, along
/// the arm's own heading (V1 `lean_back_mm`): base yaw left out. A pose
/// with a count outside 0..=4,095 is infinitely far.
pub fn lean_back_mm(counts: [f32; JOINT_COUNT]) -> f64 {
    if !in_range(counts) {
        return f64::INFINITY;
    }
    let mut radians = radians(counts);
    radians[0] = BODY.yaw_zero;
    -centre_mm(radians)[0]
}

/// Which way its own weight turns each joint where the lamp is, as the encoder counts, by the body
/// study's masses (`lean-cad.json`): positive toward more counts, newton metres, at rest. Counts by
/// servo ID 1..5; None with a count outside 0..=4,095. Of the arm it tells whether a joint off its
/// goal went the way its weight takes it, or against it: a shoulder past its stand leans forward,
/// away from its fold (Reviewer 4 on #12831, 8061321436).
pub fn weight_turns_nm(counts: [f32; JOINT_COUNT]) -> Option<[f64; JOINT_COUNT]> {
    if !in_range(counts) {
        return None;
    }
    let angles = Angles::new(radians(counts)).ok()?;
    let check = STUDY
        .check_moving(angles, [0.0; JOINT_COUNT], [0.0; JOINT_COUNT])
        .ok()?;
    // What the motor must give holds the weight: the weight turns it the other way.
    Some(check.torque_nm.map(|motor| -motor))
}

/// `target` cut short so the lamp leans back no farther than `ceiling_mm`,
/// and the share of the step from `start` that was kept (V1
/// `limit_lean_back`). A pose already past the ceiling may only come
/// forward. The whole step and 1.0 when it fits. A target with a count
/// outside 0..=4,095 is not stepped toward at all: `start` and 0.0.
pub fn limit_lean_back(
    start: [f32; JOINT_COUNT],
    target: [f32; JOINT_COUNT],
    ceiling_mm: f64,
) -> ([f32; JOINT_COUNT], f32) {
    let along = |share: f32| -> [f32; JOINT_COUNT] {
        std::array::from_fn(|index| start[index] + (target[index] - start[index]) * share)
    };
    if !in_range(target) {
        return (start, 0.0);
    }
    let limit = ceiling_mm.max(lean_back_mm(start));
    if lean_back_mm(target) <= limit {
        return (target, 1.0);
    }
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..10 {
        let middle = (low + high) / 2.0;
        if lean_back_mm(along(middle)) <= limit {
            low = middle;
        } else {
            high = middle;
        }
    }
    (along(low), low)
}

/// The frame of `frames`, laid over `pose` (head pitch, head roll, base
/// yaw, shoulder, elbow: a clip's order), that takes the centre of gravity
/// farthest off the axis, and how far (V1 `worst_frame`).
pub fn worst_frame(pose: [u16; 5], frames: &[[i16; 5]]) -> (usize, f64) {
    worst_frame_from(frames, |_| pose.map(f32::from))
}

/// The same from a pose that changes under the clip: `pose` says it at each
/// frame.
pub fn worst_frame_from(frames: &[[i16; 5]], pose: impl Fn(usize) -> [f32; 5]) -> (usize, f64) {
    let mut worst = (0, 0.0);
    for (index, frame) in frames.iter().enumerate() {
        let pose = pose(index);
        let at = |slot: usize| pose[slot] + f32::from(frame[slot]);
        let mm = off_axis_mm([at(2), at(3), at(4), at(1), at(0)]);
        if mm > worst.1 {
            worst = (index, mm);
        }
    }
    worst
}

/// [`worst_frame_from`] over the way `clip` is played, not only its frames:
/// the pose at each of the body's steps (`tick`) along its path, stretched
/// to `ceiling` as it plays, with `pose` the pose under it that many seconds
/// after it began. The frame named is the one the worst step began at.
///
/// A drawn move goes along a smooth path ([`crate::clips::Path::Smooth`]):
/// each joint stays between its two frames, but at its own pace, so between
/// them the lamp takes poses no frame has and no straight line between the
/// frames has either (Reviewer 4 on #12831, 8055352943: of 14,204 made-up
/// moves with every frame inside 22 mm, 208 went past it between frames).
pub fn worst_on_path(
    clip: &crate::clips::Clip,
    ceiling: Option<f32>,
    tick: std::time::Duration,
    pose: impl Fn(f32) -> [f32; 5],
) -> (usize, f64) {
    let path = clip.path();
    let tick_us = u64::try_from(tick.as_micros()).unwrap_or(u64::MAX).max(1);
    let (mut worst, mut began, mut next) = ((0, 0.0), 0u64, 0u64);
    for frame in 0..clip.frames.len().saturating_sub(1) {
        let step_us = match ceiling {
            Some(ceiling) => clip.step_within_us(frame, ceiling, path),
            None => u64::from(clip.step_ms) * 1_000,
        };
        while next < began + step_us {
            let offsets = clip.between(frame, (next - began) as f32 / step_us as f32, path);
            let under = pose(next as f32 / 1e6);
            let at = |slot: usize| under[slot] + offsets[slot];
            let mm = off_axis_mm([at(2), at(3), at(4), at(1), at(0)]);
            if mm > worst.1 {
                worst = (frame, mm);
            }
            next += tick_us;
        }
        began += step_us;
    }
    worst
}

/// The joint of a pose standing farthest past its stop, and by how many
/// degrees. Counts by servo ID 1..5. None if every joint is inside, or a
/// count is outside 0..=4,095 (`in_range` refuses that pose already).
pub fn past_stops(counts: [f32; JOINT_COUNT]) -> Option<(Joint, f64)> {
    if !in_range(counts) {
        return None;
    }
    let angles = Angles::new(radians(counts)).expect("counts 0..4095 are within -pi..pi");
    let (joint, past) = BODY.model.past_stops(angles)?;
    Some((joint, past.to_degrees()))
}

/// What a clip's own movement asks of the lamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moving {
    /// The frame that comes closest to tipping it.
    pub frame: usize,
    /// How far inside its feet its weight still presses there, mm: under 0
    /// it begins to tip, and [`FEET_MM`] is the least the study allows.
    pub margin_mm: f64,
    /// The most each joint's motor must give over the clip, by servo ID
    /// 1..5, newton metres.
    pub load_nm: [f64; JOINT_COUNT],
}

/// `frames` laid over `pose` (both in a clip's order) and played, `step_us`
/// giving the time from a frame to the next: the frame where its speed and
/// the lamp's lean together come closest to tipping it, and the most each
/// joint works. It starts and ends still.
///
/// A joint's speed at a frame is taken from the frames beside it, so a
/// change of speed is spread over a frame's time, as a servo following its
/// goals spreads it. None for a frame with a count outside 0..=4,095, or no
/// time to reach it in.
pub fn worst_moving(
    pose: [u16; 5],
    frames: &[[i16; 5]],
    step_us: impl Fn(usize) -> u64,
) -> Option<Moving> {
    let angles = frames
        .iter()
        .map(|frame| {
            let at = |slot: usize| f32::from(pose[slot]) + f32::from(frame[slot]);
            let counts = [at(2), at(3), at(4), at(1), at(0)];
            in_range(counts).then(|| radians(counts))
        })
        .collect::<Option<Vec<_>>>()?;
    let last = angles.len().checked_sub(1)?;
    let seconds = |frame: usize| step_us(frame) as f64 / 1e6;
    let mut worst = Moving {
        frame: 0,
        margin_mm: f64::INFINITY,
        load_nm: [0.0; JOINT_COUNT],
    };
    for (index, now) in angles.iter().enumerate() {
        // Still before the first frame and after the last, for as long as
        // the step beside it.
        let before = (index > 0).then(|| seconds(index - 1));
        let after = (index < last).then(|| seconds(index));
        let (before, after) = match (before, after) {
            (None, None) => (1.0, 1.0),
            (before, after) => (before.or(after)?, after.or(before)?),
        };
        if before <= 0.0 || after <= 0.0 {
            return None;
        }
        let from = angles[index.saturating_sub(1)];
        let to = angles[(index + 1).min(last)];
        let coming: [f64; JOINT_COUNT] = std::array::from_fn(|j| (now[j] - from[j]) / before);
        let going: [f64; JOINT_COUNT] = std::array::from_fn(|j| (to[j] - now[j]) / after);
        let speed =
            std::array::from_fn(|j| (coming[j] * after + going[j] * before) / (before + after));
        let faster = std::array::from_fn(|j| 2.0 * (going[j] - coming[j]) / (before + after));
        let check = STUDY
            .check_moving(
                Angles::new(*now).expect("counts 0..4095 are within -pi..pi"),
                speed,
                faster,
            )
            .ok()?;
        let margin_mm = check.clearance_m * 1000.0;
        if margin_mm < worst.margin_mm {
            worst.frame = index;
            worst.margin_mm = margin_mm;
        }
        for (most, load) in worst.load_nm.iter_mut().zip(check.torque_nm) {
            *most = most.max(load.abs());
        }
    }
    Some(worst)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clips;

    /// Played slowly enough, nothing is added by speed: twice as slow is the
    /// same margin. Played faster it comes closer, and works the joints
    /// harder.
    #[test]
    fn a_faster_clip_comes_closer_to_tipping_and_works_the_joints_harder() {
        let stand = LAMPS[0].1;
        let clip = clips::ALL
            .iter()
            .max_by_key(|clip| {
                let shoulder = |frame: &[i16; 5]| frame[3].unsigned_abs();
                clip.frames.iter().map(shoulder).max()
            })
            .unwrap();
        let slow = worst_moving(stand, clip.frames, |_| 10_000_000).unwrap();
        let slower = worst_moving(stand, clip.frames, |_| 20_000_000).unwrap();
        assert!(
            (slow.margin_mm - slower.margin_mm).abs() < 0.1,
            "{slow:?} {slower:?}"
        );
        let own = u64::from(clip.step_ms) * 1_000;
        let played = worst_moving(stand, clip.frames, |_| own).unwrap();
        let hurried = worst_moving(stand, clip.frames, |_| own / 4).unwrap();
        assert!(
            hurried.margin_mm < played.margin_mm,
            "{hurried:?} {played:?}"
        );
        assert!(
            played.margin_mm <= slow.margin_mm + 1e-6,
            "{played:?} {slow:?}"
        );
        assert!(hurried.load_nm[1] > slow.load_nm[1], "{hurried:?} {slow:?}");
    }

    #[test]
    fn a_clip_that_cannot_be_judged_is_not_passed() {
        let stand = LAMPS[0].1;
        assert_eq!(worst_moving(stand, &[], |_| 50_000), None);
        assert_eq!(worst_moving(stand, &[[0; 5], [1; 5]], |_| 0), None);
        assert_eq!(worst_moving(stand, &[[-4_000; 5]], |_| 50_000), None);
    }

    /// V1's limits hold every pose a deployed lamp is given and every clip
    /// at every level, so stops from this file would cut nothing today.
    #[test]
    fn nothing_the_lamp_plays_today_is_past_v1s_stops() {
        for (lamp, stand, folded) in LAMPS {
            assert_eq!(past_stops(by_id(stand)), None, "{lamp} standing");
            assert_eq!(past_stops(by_id(folded)), None, "{lamp} folded");
            for clip in clips::ALL {
                for level in 1..=5 {
                    for frame in crate::energy::livelier(clip, level).frames {
                        let pose: [u16; 5] = std::array::from_fn(|joint| {
                            (i32::from(stand[joint]) + i32::from(frame[joint])) as u16
                        });
                        // A count is 0.088°: a frame at the stop, rounded
                        // to its count, may be a part of one past it.
                        let past = past_stops(by_id(pose)).map_or(0.0, |(_, past)| past);
                        assert!(past < 0.088, "{lamp} {} {level}: {past}", clip.name);
                    }
                }
            }
        }
        let mut turned = by_id(LAMPS[0].1);
        turned[0] = 3_275.0 + 1_024.0 / 9.0;
        let (joint, past) = past_stops(turned).unwrap();
        assert_eq!(joint, Joint::BaseYaw);
        assert!((past - 10.0).abs() < 0.01, "{past}");
    }

    /// The product unit's `--servo-speed`, counts a second, which every step
    /// of a clip is stretched under (`Limits::clip_ceiling`).
    const SERVO_SPEED: f32 = 1_000.0;

    /// Every built-in clip as each level plays it, each step stretched under
    /// the servo's speed as the body stretches it, keeps the lamp's weight
    /// [`FEET_MM`] inside its feet, and no frame, held, works a joint past
    /// its rating. Prints each one's margin and loads at level 5, for the
    /// record.
    #[test]
    fn every_built_in_clip_as_played_keeps_the_lamp_on_its_base() {
        for (lamp, stand, _) in LAMPS {
            for clip in clips::ALL {
                for level in 1..=5 {
                    let played = crate::energy::livelier(clip, level);
                    let moving = worst_moving(stand, played.frames, |frame| {
                        played.step_within_us(frame, SERVO_SPEED, played.path())
                    })
                    .unwrap();
                    let still = worst_moving(stand, played.frames, |_| 10_000_000).unwrap();
                    if level == 5 {
                        eprintln!(
                            "moving L5 {lamp} {:<13} margin {:5.1} mm at frame {:3}, Nm {:.2?}",
                            clip.name, moving.margin_mm, moving.frame, moving.load_nm
                        );
                    }
                    assert!(
                        moving.margin_mm > FEET_MM
                            && still.load_nm.iter().all(|load| *load < RATED_NM),
                        "{lamp} {} {level}: {moving:?}",
                        clip.name
                    );
                }
            }
        }
    }

    /// Servo IDs 1..5 of a pose in a clip's order: head pitch, head roll,
    /// base yaw, shoulder, elbow.
    fn by_id(pose: [u16; 5]) -> [f32; JOINT_COUNT] {
        [pose[2], pose[3], pose[4], pose[1], pose[0]].map(f32::from)
    }

    /// The standing and folded poses the deployed lamps are given
    /// (`deploy/lamp-*/pai-body.service`: `--stand`, and `--home` with
    /// `--folded-arm`), in a clip's order.
    const LAMPS: [(&str, [u16; 5], [u16; 5]); 2] = [
        (
            "lamp-4ace",
            [1772, 2043, 2015, 2657, 2602],
            [1950, 2043, 2015, 2048, 2047],
        ),
        (
            "lamp-52e6",
            [1772, 2035, 2035, 2657, 2602],
            [1771, 2035, 2035, 2053, 2069],
        ),
    ];

    #[test]
    fn the_centre_of_gravity_is_v1s_on_the_motor_readings_v1_was_checked_on() {
        // lamp-4ace at rest and standing, 14 October (crates/lean/tests/it/first_software.rs).
        assert!((off_axis_mm([2023.0, 2052.0, 2047.0, 2053.0, 1950.0]) - 17.851).abs() < 0.03);
        assert!((off_axis_mm([2023.0, 2558.0, 2503.0, 2053.0, 1820.0]) - 1.553).abs() < 0.03);
        // Folded, it sits behind its axis; base yaw turns the lean, not how far back.
        let rest = [2023.0, 2052.0, 2047.0, 2053.0, 1950.0];
        assert!((lean_back_mm(rest) - off_axis_mm(rest)).abs() < 0.1);
        assert!(
            (lean_back_mm([2600.0, 2052.0, 2047.0, 2053.0, 1950.0]) - lean_back_mm(rest)).abs()
                < 1e-9
        );
    }

    #[test]
    fn a_step_that_would_lean_back_past_the_ceiling_is_cut_short_as_v1_cut_it() {
        let stand = by_id(LAMPS[0].1);
        // The shoulder taken 400 counts back and the elbow 400 the other way lean it back past 16 mm.
        let back = [
            stand[0],
            stand[1] - 400.0,
            stand[2] + 400.0,
            stand[3],
            stand[4],
        ];
        assert!(lean_back_mm(back) > LOOK_MM, "{}", lean_back_mm(back));
        let (cut, share) = limit_lean_back(stand, back, LOOK_MM);
        assert!(share > 0.0 && share < 1.0, "{share}");
        assert!(lean_back_mm(cut) <= LOOK_MM && lean_back_mm(cut) > LOOK_MM - 0.1);
        // Under its ceiling, the whole step.
        assert_eq!(limit_lean_back(stand, back, 40.0), (back, 1.0));
        // Already past: it may come forward, never farther back.
        let further = [back[0], back[1] - 50.0, back[2], back[3], back[4]];
        assert!(lean_back_mm(further) > lean_back_mm(back));
        assert_eq!(limit_lean_back(back, further, LOOK_MM).1, 0.0);
        assert_eq!(limit_lean_back(back, stand, LOOK_MM), (stand, 1.0));
    }

    /// A count no servo can be at is refused, not clamped to the seam: a
    /// step toward it is not taken, and a pose with it is infinitely far.
    #[test]
    fn a_count_outside_the_servos_range_is_refused_not_clamped() {
        let folded = by_id(LAMPS[0].2);
        let mut wrapped = folded;
        wrapped[2] = 37_639.0;
        assert_eq!(lean_back_mm(wrapped), f64::INFINITY);
        assert_eq!(off_axis_mm(wrapped), f64::INFINITY);
        assert_eq!(limit_lean_back(folded, wrapped, CLIP_MM), (folded, 0.0));
        wrapped[2] = -1.0;
        assert_eq!(limit_lean_back(folded, wrapped, CLIP_MM), (folded, 0.0));
    }

    /// Every built-in clip, on each deployed lamp's standing pose, passes
    /// V1's rule, so no regenerated clip is refused at runtime: no frame
    /// within 85% of 22 mm off the axis (so not even said), and none leans
    /// the lamp back past 16 mm, with no clip let off. The folded poses
    /// are inside 22 mm.
    #[test]
    fn every_built_in_clip_passes_v1s_rule() {
        for (lamp, stand, folded) in LAMPS {
            assert!(off_axis_mm(by_id(folded)) < CLIP_MM, "{lamp}");
            for clip in clips::ALL
                .iter()
                .chain(clips::V1_ONLY.iter())
                .chain([&&clips::CALLED])
                .chain(crate::idle::MOVES.iter())
            {
                let (frame, mm) = worst_frame(stand, clip.frames);
                assert!(
                    mm < CLIP_MM * WARN_SHARE,
                    "{lamp} {} frame {frame}: {mm}",
                    clip.name
                );
                for offsets in clip.frames {
                    let pose: [u16; 5] = std::array::from_fn(|joint| {
                        (i32::from(stand[joint]) + i32::from(offsets[joint])) as u16
                    });
                    let back = lean_back_mm(by_id(pose));
                    assert!(back <= LOOK_MM, "{lamp} {}: {back}", clip.name);
                }
            }
        }
    }

    /// The most a clip at level 5 may take the centre of gravity off the
    /// axis on a stand pose (#8153): half a millimetre under [`CLIP_MM`],
    /// for a mood's lean at play time (listening, speaking) that the stand
    /// pose here does not have.
    const L5_MM: f64 = 21.5;

    /// The farthest back `frames` lean the lamp on `stand`, mm, and at
    /// which frame.
    fn back_frame(stand: [u16; 5], frames: &[[i16; 5]]) -> (usize, f64) {
        frames
            .iter()
            .map(|offsets| {
                let pose: [u16; 5] = std::array::from_fn(|joint| {
                    (i32::from(stand[joint]) + i32::from(offsets[joint])) as u16
                });
                lean_back_mm(by_id(pose))
            })
            .enumerate()
            .fold(
                (0, f64::MIN),
                |most, (frame, mm)| if mm > most.1 { (frame, mm) } else { most },
            )
    }

    /// The first bound `frames` cross on any deployed lamp's stand, and
    /// at which frame: [`L5_MM`] off the axis, or [`LOOK_MM`] back.
    fn crossed(frames: &[[i16; 5]]) -> Option<(usize, &'static str)> {
        LAMPS.iter().find_map(|(_, stand, _)| {
            let (frame, mm) = worst_frame(*stand, frames);
            let (back_at, back) = back_frame(*stand, frames);
            if mm > L5_MM {
                Some((frame, "the tip rule, 21.5 mm off the axis"))
            } else if back > LOOK_MM {
                Some((back_at, "the lean back, 16 mm"))
            } else {
                None
            }
        })
    }

    /// A dance asked twice (contract 0.194): the first fades out under the second for as long as
    /// [`crate::blend::TWICE_FADE_MS`] says, the longest in fifths of a second that keeps every frame
    /// inside the gesture's reach and V1's tip rule, as every built-in clip is held to it, and no
    /// joint over a quarter quicker than in the dance itself. Prints each
    /// (`cargo test -- --nocapture`).
    #[test]
    fn a_dance_asked_twice_fades_as_long_as_v1s_rule_allows() {
        let quickest = |frames: &[[i16; 5]]| {
            let mut most = [0u16; 5];
            for two in frames.windows(2) {
                for joint in 0..5 {
                    most[joint] = most[joint].max(two[1][joint].abs_diff(two[0][joint]));
                }
            }
            most
        };
        let mut found = Vec::new();
        for (own, _) in crate::blend::TWICE_FADE_MS {
            let clip = clips::named(own).unwrap();
            let fades: [u16; 5] = std::array::from_fn(|at| {
                let once = crate::energy::livelier(clip, at as u8 + 1);
                let alone = quickest(once.frames);
                let mut why = "";
                let fade = (2..=12_u16).rev().map(|fifths| fifths * 200).find(|fade| {
                    let both = crate::blend::laid_twice(once, own, *fade).unwrap();
                    let reach = both.iter().all(|frame| {
                        (0..5).all(|joint| {
                            f32::from(frame[joint]).abs() <= crate::body::GESTURE_REACH[joint]
                        })
                    });
                    let quick = quickest(&both);
                    let crossed = crossed(&both);
                    why = match crossed {
                        _ if !reach => "the reach",
                        Some((_, bound)) => bound,
                        None if (0..5).any(|joint| quick[joint] > alone[joint] * 5 / 4 + 2) => {
                            "too quick"
                        }
                        None => return true,
                    };
                    false
                });
                eprintln!("twice {own} {}: {fade:?} ms, longer: {why}", at + 1);
                fade.unwrap_or(0)
            });
            found.push((own, fades));
        }
        assert_eq!(crate::blend::TWICE_FADE_MS.to_vec(), found);
    }

    /// #8153: every built-in clip as each level plays it (`energy::livelier`:
    /// up to 1.6 times its size at level 5, `energy::CLIP_SIZE_CAP` where
    /// held, and at 5 all of its V1 recording,
    /// `energy::WHOLE_TRIM` where held), on each deployed lamp's standing
    /// pose, keeps [`L5_MM`] under V1's rule on every frame: no frame past
    /// 21.5 mm off the axis, half a millimetre inside the 22 mm at which
    /// one is refused at play time, and none leaning the lamp back past
    /// 16 mm. A frame within 85% of 22 mm is said, as V1 said it, and still
    /// plays. Prints the worst of each at level 5, for the record
    /// (`cargo test -- --nocapture`).
    #[test]
    fn every_built_in_clip_at_every_level_passes_v1s_rule() {
        let mut failed = Vec::new();
        for (lamp, stand, _) in LAMPS {
            for clip in clips::ALL.into_iter().chain(clips::V1_ONLY) {
                for level in 2..=5 {
                    let played = crate::energy::livelier(clip, level);
                    let (frame, mm) = worst_frame(stand, played.frames);
                    let (_, back) = back_frame(stand, played.frames);
                    if level == 5 {
                        let (_, before) = worst_frame(stand, clip.frames);
                        eprintln!(
                            "cog L5 {lamp} {:<13} off axis {mm:5.2} mm (level 1 {before:5.2}), back {back:5.2} mm",
                            clip.name
                        );
                    }
                    if mm > L5_MM || back > LOOK_MM {
                        failed.push(format!(
                            "{lamp} {} level {level} frame {frame}: {mm} back {back}",
                            clip.name
                        ));
                    }
                }
            }
        }
        // The named lean (`body/move`'s `lean`) at every level, as a clip is
        // played; it is the speaking lean's posture, eased in and out.
        for (lamp, stand, _) in LAMPS {
            for level in 1..=5 {
                let played = crate::energy::livelier(&clips::LEAN, level);
                let (frame, mm) = worst_frame(stand, played.frames);
                let (_, back) = back_frame(stand, played.frames);
                if mm > L5_MM || back > LOOK_MM {
                    failed.push(format!(
                        "{lamp} lean level {level} frame {frame}: {mm} back {back}"
                    ));
                }
            }
        }
        assert!(failed.is_empty(), "{failed:?}");
        // Every variant a repeat may play (`crate::vary`), the largest too,
        // and the named lean's, as `body/move` varies it as it does these.
        for (lamp, stand, _) in LAMPS {
            // `clips::V1_ONLY`'s never vary (`vary::asked` varies `clips::ALL`'s alone:
            // `v1_only_moves_are_never_varied`), so they have no variants to hold.
            for clip in clips::ALL.into_iter().chain([&clips::LEAN]) {
                for level in 1..=5 {
                    for variant in 0..4 {
                        let base = crate::energy::livelier(clip, level);
                        let played = crate::vary::made(base, &crate::vary::ASKED, variant);
                        let (_, mm) = worst_frame(stand, played.frames);
                        let (_, back) = back_frame(stand, played.frames);
                        if mm > L5_MM || back > LOOK_MM {
                            failed.push(format!(
                                "{lamp} {} level {level} variant {variant}: {mm} back {back}",
                                clip.name
                            ));
                        }
                    }
                }
            }
        }
        // The call's glance in each of its own variants (`vary::CALLS`), the
        // largest too: played as it is at every level (`energy.rs`), and
        // never let off the rule (Reviewer 1 on #12366).
        for (lamp, stand, _) in LAMPS {
            for variant in 0..4 {
                let played = crate::vary::made(&clips::CALLED, &crate::vary::CALLS, variant);
                let (_, mm) = worst_frame(stand, played.frames);
                let (_, back) = back_frame(stand, played.frames);
                if mm > L5_MM || back > LOOK_MM {
                    failed.push(format!("{lamp} called variant {variant}: {mm} back {back}"));
                }
            }
        }
        assert!(failed.is_empty(), "{failed:?}");
        // Each cap is the largest such gain, to 0.01: a hundredth more fails.
        for (name, cap) in crate::energy::CLIP_SIZE_CAP {
            let clip = clips::named(name).or_else(|| clips::v1_only(name)).unwrap();
            let more = crate::energy::sized(clip, cap + 0.01, 1.5);
            let fails = LAMPS.iter().any(|(_, stand, _)| {
                let back = more
                    .frames
                    .iter()
                    .map(|offsets| {
                        let pose: [u16; 5] = std::array::from_fn(|joint| {
                            (i32::from(stand[joint]) + i32::from(offsets[joint])) as u16
                        });
                        lean_back_mm(by_id(pose))
                    })
                    .fold(f64::MIN, f64::max);
                worst_frame(*stand, more.frames).1 > L5_MM || back > LOOK_MM
            });
            assert!(fails, "{name} passes at {}", cap + 0.01);
        }
    }

    /// #8153: `energy::WHOLE_TRIM` is what V1's rule leaves of each cut
    /// clip's recording at level 5, and only that. From all of it, a frame
    /// that crosses [`L5_MM`] or [`LOOK_MM`] on a deployed lamp's stand
    /// (at the clip's level-5 size and pace) is cut off with every frame
    /// beyond it on its side of the cut, one at a time once it lies inside
    /// the cut's own frames (where the kept start moves the pose they are
    /// taken from), until none does. A clip that needs none is not listed;
    /// a listed one keeps exactly that, the bound named. Prints each
    /// (`cargo test -- --nocapture`).
    #[test]
    fn level_five_keeps_as_much_of_each_recording_as_v1s_rule_allows() {
        let mut found = Vec::new();
        for whole in clips::WHOLE {
            let size = crate::energy::clip_size(whole.cut.name, 5);
            let pace = crate::energy::of(5).clip_pace;
            let (mut first, mut last) = (0, whole.whole.frames.len() - 1);
            let mut why = None;
            while let Some((frame, bound)) = crossed(
                crate::energy::sized(&crate::energy::span(&whole, first, last), size, pace).frames,
            ) {
                why = Some(bound);
                let at = first + frame;
                if at < whole.from {
                    first = at + 1;
                } else if at > whole.to {
                    last = at - 1;
                } else if first < whole.from {
                    first += 1;
                } else {
                    assert!(
                        last > whole.to,
                        "{}: the cut itself crosses {bound}",
                        whole.cut.name
                    );
                    last -= 1;
                }
            }
            eprintln!(
                "whole {:<13} rows {first} to {last} of {} (the cut {} to {}){}",
                whole.cut.name,
                whole.whole.frames.len(),
                whole.from,
                whole.to,
                why.map_or(String::new(), |why| format!(": {why}"))
            );
            if let Some(why) = why {
                found.push((whole.cut.name, first, last, why));
            }
        }
        let listed: Vec<_> = crate::energy::WHOLE_TRIM.to_vec();
        assert_eq!(listed, found);
    }

    /// Which way the lamp's weight turns its arm (Reviewer 4 on #12831, 8061321436): the elbow
    /// toward fewer counts, its fold's way, wherever it stands; the shoulder so too under its balance,
    /// about 2,610, and forward, toward more counts, past it, as at its stand (2,657).
    #[test]
    fn the_weight_turns_a_shoulder_past_its_stand_forward_and_the_elbow_toward_its_fold() {
        let at = |shoulder: f32, elbow: f32| {
            weight_turns_nm([2_035.0, shoulder, elbow, 2_035.0, 1_772.0]).unwrap()
        };
        for shoulder in [2_200.0, 2_400.0, 2_550.0] {
            assert!(at(shoulder, 2_602.0)[1] < 0.0, "{shoulder}");
        }
        for shoulder in [2_657.0, 2_900.0, 3_077.0] {
            assert!(at(shoulder, 2_602.0)[1] > 0.0, "{shoulder}");
        }
        for elbow in [1_500.0, 1_627.0, 2_047.0, 2_602.0, 3_000.0] {
            assert!(at(2_657.0, elbow)[2] < 0.0, "{elbow}");
        }
        assert_eq!(
            weight_turns_nm([2_035.0, 2_657.0, 4_096.0, 2_035.0, 1_772.0]),
            None
        );
    }
}
