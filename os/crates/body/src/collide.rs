//! The lamp meeting itself or the desk (piece Q, the backlog's line 3; Peter-actor's terms on #12464,
//! c7986736413): Brain Loop's sweep of the CAD (#12648, `tools/body-study`), which found 4,142 of a
//! 22,400-pose grid over v1's clamp where the head meets the desk, arm-1, the swivel or the base
//! shell. The grid is `data/grid_overlaps.json`, copied from the study's `results/` at `11285cea43`.
//!
//! A pose is judged whole, never joint by joint (the study: "the stops are not per-joint limits").
//! It is turned into the sweep's units, URDF degrees from the middle of each calibrated range (the
//! study's `units.py`: `(count − 2048) × 360 / 4096 − zero`, the zeros from
//! `lean-first-software.json`, the body model `crate::cog` reads), and looked up in the grid's cell
//! it falls in. **Any corner of that cell that collides counts the pose as colliding:** the grid
//! steps about 15° to 18°, so a pose between two clear points next to a colliding one may still
//! collide, and a cell next to one counts. A pose past the swept range on a joint other than the
//! base's turn (which spins freely, the study's "none within ±180") is outside what the sweep
//! knows, and said so, never called clear.
//!
//! In what plays, counted only, refusing nothing, as Mood's sums are (#12663). The whole-arm aim
//! ([`crate::aim`]) keeps to the clear set: of the 396 aims Brain Loop checked on the CAD (#12717),
//! this rule flags all 32 that collide.

use crate::JOINT_COUNT;
use pai_lean::{Geometry, Joint};
use serde::Deserialize;
use std::sync::LazyLock;

/// The sweep's joints, in the grid's order, and each one's servo slot (ID − 1).
const GRID_SLOTS: [usize; JOINT_COUNT] = [0, 1, 2, 4, 3];
/// The base's turn, in the grid's order: it spins freely, so past its axis is clamped, not unknown.
const YAW: usize = 0;

#[derive(Deserialize)]
struct File {
    axes_deg: Axes,
    joints: Vec<String>,
    overlapping_q_deg: Vec<[f64; JOINT_COUNT]>,
}

#[derive(Deserialize)]
struct Axes {
    base_yaw: Vec<f64>,
    base_pitch: Vec<f64>,
    elbow_pitch: Vec<f64>,
    wrist_pitch: Vec<f64>,
    wrist_roll: Vec<f64>,
}

struct Grid {
    axes: [Vec<f64>; JOINT_COUNT],
    /// Whether each grid point collides, by `index`.
    hit: Vec<bool>,
    /// Each joint's zero, degrees, in the grid's order.
    zero_deg: [f64; JOINT_COUNT],
}

impl Grid {
    fn index(&self, at: [usize; JOINT_COUNT]) -> usize {
        at.iter()
            .zip(&self.axes)
            .fold(0, |index, (at, axis)| index * axis.len() + at)
    }
}

static GRID: LazyLock<Grid> = LazyLock::new(|| {
    let file: File = serde_json::from_str(include_str!("../data/grid_overlaps.json"))
        .expect("the sweep's grid parses");
    assert_eq!(
        file.joints,
        [
            "base_yaw",
            "base_pitch",
            "elbow_pitch",
            "wrist_pitch",
            "wrist_roll"
        ],
        "the sweep's joints, in its order"
    );
    let axes = [
        file.axes_deg.base_yaw,
        file.axes_deg.base_pitch,
        file.axes_deg.elbow_pitch,
        file.axes_deg.wrist_pitch,
        file.axes_deg.wrist_roll,
    ];
    let geometry = Geometry::from_json(include_str!(
        "../../../deploy/lamp-4ace/lean-first-software.json"
    ))
    .expect("V1's body model parses");
    let zero = |joint: Joint| {
        geometry
            .links
            .iter()
            .find(|link| link.joint == joint)
            .map_or(0.0, |link| link.angle_zero_rad.to_degrees())
    };
    let zero_deg = [
        zero(Joint::BaseYaw),
        zero(Joint::Shoulder),
        zero(Joint::Elbow),
        zero(Joint::HeadPitch),
        zero(Joint::HeadRoll),
    ];
    let mut grid = Grid {
        hit: vec![false; axes.iter().map(Vec::len).product()],
        axes,
        zero_deg,
    };
    // The file rounds each overlapping pose to a tenth of a degree: each is its nearest grid point.
    for pose in &file.overlapping_q_deg {
        let at: [usize; JOINT_COUNT] =
            std::array::from_fn(|joint| nearest(&grid.axes[joint], pose[joint]));
        let index = grid.index(at);
        grid.hit[index] = true;
    }
    grid
});

fn nearest(axis: &[f64], value: f64) -> usize {
    (0..axis.len())
        .min_by(|a, b| {
            (axis[*a] - value)
                .abs()
                .total_cmp(&(axis[*b] - value).abs())
        })
        .unwrap_or(0)
}

/// What the sweep says of a pose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sweep {
    /// Clear: no corner of its cell collides.
    Clear,
    /// A corner of its cell collides: the head may meet the lamp or the desk.
    Collides,
    /// Past the swept range on a joint (not the base's turn): the sweep doesn't know.
    Outside,
}

/// The pose `counts`, encoder counts by servo ID 1..5 (base yaw, shoulder, elbow, head roll, head
/// pitch), as the sweep judges it.
pub fn judge(counts: [f32; JOINT_COUNT]) -> Sweep {
    let grid = &*GRID;
    let mut corners: Vec<[usize; JOINT_COUNT]> = vec![[0; JOINT_COUNT]];
    for (joint, slot) in GRID_SLOTS.iter().enumerate() {
        let deg = (f64::from(counts[*slot]) - 2048.0) * 360.0 / 4096.0 - grid.zero_deg[joint];
        let axis = &grid.axes[joint];
        let (first, last) = (axis[0], axis[axis.len() - 1]);
        let near: Vec<usize> = if deg <= first || deg >= last {
            // Within a hundredth of a degree of an end is that end; past it is outside, but for the
            // base's turn, which spins freely.
            if joint != YAW && (deg < first - 0.01 || deg > last + 0.01) {
                return Sweep::Outside;
            }
            vec![if deg <= first { 0 } else { axis.len() - 1 }]
        } else {
            let above = axis
                .iter()
                .position(|at| *at >= deg)
                .unwrap_or(axis.len() - 1);
            if (axis[above] - deg).abs() < 1e-9 {
                vec![above]
            } else {
                vec![above - 1, above]
            }
        };
        corners = corners
            .into_iter()
            .flat_map(|corner| {
                near.iter().map(move |at| {
                    let mut next = corner;
                    next[joint] = *at;
                    next
                })
            })
            .collect();
    }
    if corners.iter().any(|corner| grid.hit[grid.index(*corner)]) {
        Sweep::Collides
    } else {
        Sweep::Clear
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sweep pose (URDF degrees, the grid's order) as counts by servo ID.
    fn counts_of(deg: [f64; JOINT_COUNT]) -> [f32; JOINT_COUNT] {
        let grid = &*GRID;
        let mut counts = [0.0_f32; JOINT_COUNT];
        for (joint, slot) in GRID_SLOTS.iter().enumerate() {
            counts[*slot] = ((deg[joint] + grid.zero_deg[joint]) * 4096.0 / 360.0 + 2048.0) as f32;
        }
        counts
    }

    #[test]
    fn the_grid_is_the_sweeps_and_holds_its_4142_overlaps() {
        let grid = &*GRID;
        assert_eq!(grid.hit.len(), 22_400);
        assert_eq!(grid.hit.iter().filter(|hit| **hit).count(), 4_142);
    }

    /// Every pose the sweep found overlapping is judged colliding, from its own counts.
    #[test]
    fn every_overlapping_pose_of_the_sweep_collides() {
        let file: File = serde_json::from_str(include_str!("../data/grid_overlaps.json")).unwrap();
        for pose in &file.overlapping_q_deg {
            assert_eq!(judge(counts_of(*pose)), Sweep::Collides, "{pose:?}");
        }
    }

    /// A grid point the sweep found clear, and every one of its neighbours clear too, is clear.
    #[test]
    fn a_clear_point_in_a_clear_neighbourhood_is_clear() {
        let grid = &*GRID;
        let mut tried = 0;
        let lens: [usize; JOINT_COUNT] = std::array::from_fn(|joint| grid.axes[joint].len());
        for index in 0..grid.hit.len() {
            let mut rest = index;
            let mut at = [0usize; JOINT_COUNT];
            for joint in (0..JOINT_COUNT).rev() {
                at[joint] = rest % lens[joint];
                rest /= lens[joint];
            }
            let point: [f64; JOINT_COUNT] =
                std::array::from_fn(|joint| grid.axes[joint][at[joint]]);
            let judged = judge(counts_of(point));
            if grid.hit[index] {
                assert_eq!(judged, Sweep::Collides, "{point:?}");
            } else if judged == Sweep::Clear {
                tried += 1;
            }
        }
        // Most of the clear points are clear by this rule too (a point is judged on its own cell).
        assert!(tried > 10_000, "{tried} clear");
    }

    /// Between a colliding point and its clear neighbour, the pose counts as colliding: the margin.
    #[test]
    fn a_pose_between_a_colliding_point_and_a_clear_one_collides() {
        let grid = &*GRID;
        let file: File = serde_json::from_str(include_str!("../data/grid_overlaps.json")).unwrap();
        let pose = file.overlapping_q_deg[0];
        let joint = 2;
        let at = nearest(&grid.axes[joint], pose[joint]);
        let other = if at + 1 < grid.axes[joint].len() {
            at + 1
        } else {
            at - 1
        };
        let mut between = pose;
        between[joint] = (grid.axes[joint][at] + grid.axes[joint][other]) / 2.0;
        assert_eq!(judge(counts_of(between)), Sweep::Collides, "{between:?}");
    }

    /// The study's named clear poses: v2's stand (lamp-06c1's counts) stands clear.
    #[test]
    fn v2s_stand_is_clear() {
        // lamp-06c1's --stand: pitch 1,772, roll 2,057, yaw 2,034, shoulder 2,657, elbow 2,602.
        assert_eq!(
            judge([2_034.0, 2_657.0, 2_602.0, 2_057.0, 1_772.0]),
            Sweep::Clear
        );
    }

    /// Past the swept range on a joint is unknown, never clear; past the base's turn is clamped.
    #[test]
    fn past_the_sweep_is_outside_but_the_base_spins_freely() {
        let stand = [2_034.0, 2_657.0, 2_602.0, 2_057.0, 1_772.0];
        let mut far_pitch = stand;
        far_pitch[4] = 600.0;
        assert_eq!(judge(far_pitch), Sweep::Outside);
        let mut far_yaw = stand;
        far_yaw[0] = 3_400.0;
        assert_ne!(judge(far_yaw), Sweep::Outside);
    }
}
