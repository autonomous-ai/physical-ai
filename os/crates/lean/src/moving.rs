//! The lamp in motion: where its weight presses on the desk while its joints
//! speed up and slow down, and how hard each joint works, from the same
//! masses as the standing check.
//!
//! Each part's speed and acceleration are carried up the chain and the forces
//! summed back down it (recursive Newton-Euler). The base is taken as still,
//! which holds for as long as the lamp does not tip or slide.

use crate::{Angles, Error, JOINT_COUNT, Measurement, Model, NUMERICAL_RESERVE_M, invalid};
use glam::DVec3;
use serde::Serialize;

/// Standard gravity, m/s².
pub const GRAVITY_M_S2: f64 = 9.806_65;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct MovingCheck {
    /// Where the desk's push on the base has to act for the base to stay
    /// still (the zero-moment point), on the support plane, metres. At rest
    /// it is right under the centre of mass. Not finite if the motion would
    /// lift the lamp off the desk.
    pub pressing_at_m: [f64; 2],
    /// Its signed distance to the inset footprint: positive inside; past the
    /// edge the lamp begins to tip. Minus infinity if it would be lifted.
    pub clearance_m: f64,
    /// What each joint's motor must give, by [`crate::Joint::index`], newton
    /// metres, signed as the encoder angle is. Friction, the servo's own
    /// gears and cables are left out.
    pub torque_nm: [f64; JOINT_COUNT],
    pub measurement: Measurement,
}

impl MovingCheck {
    /// Arithmetic only, as `PoseCheck::within_margin` is.
    pub fn within_margin(self) -> bool {
        self.clearance_m > NUMERICAL_RESERVE_M
    }
}

impl Model {
    /// `pose` while each joint turns at `speed` (rad/s) and speeds up by
    /// `acceleration` (rad/s²), both by `Joint::index`.
    pub fn check_moving(
        &self,
        pose: Angles,
        speed: [f64; JOINT_COUNT],
        acceleration: [f64; JOINT_COUNT],
    ) -> Result<MovingCheck, Error> {
        if speed.iter().chain(&acceleration).any(|v| !v.is_finite()) {
            return Err(invalid("joint speeds and accelerations must be finite"));
        }
        let up = DVec3::Z * GRAVITY_M_S2;
        let angles = pose.radians();
        let mut rotation = glam::DQuat::IDENTITY;
        let (mut origin, mut origin_acceleration) = (DVec3::ZERO, DVec3::ZERO);
        let (mut turning, mut turning_faster) = (DVec3::ZERO, DVec3::ZERO);
        // Of each part, in the order of the chain: its joint's place and
        // axis, its centre, the force that moves it and the couple that
        // turns it.
        let mut moved = [(
            DVec3::ZERO,
            DVec3::ZERO,
            DVec3::ZERO,
            DVec3::ZERO,
            DVec3::ZERO,
        ); JOINT_COUNT];
        for (part, moved) in self.parts.iter().zip(&mut moved) {
            let swung = |arm: DVec3, turning: DVec3, faster: DVec3| {
                faster.cross(arm) + turning.cross(turning.cross(arm))
            };
            let arm = rotation * part.origin;
            origin += arm;
            origin_acceleration += swung(arm, turning, turning_faster);
            let frame = rotation * part.fixed;
            let axis = frame * part.axis;
            rotation =
                frame * glam::DQuat::from_axis_angle(part.axis, angles[part.index] - part.zero);
            let own = axis * speed[part.index];
            turning_faster += axis * acceleration[part.index] + turning.cross(own);
            turning += own;
            let centre = rotation * part.com;
            let force =
                (origin_acceleration + swung(centre, turning, turning_faster) + up) * part.mass;
            let inertia = |about: DVec3| rotation * (part.inertia * (rotation.inverse() * about));
            let couple = inertia(turning_faster) + turning.cross(inertia(turning));
            *moved = (origin, axis, origin + centre, force, couple);
        }
        let mut torque_nm = [0.0; JOINT_COUNT];
        for (from, part) in self.parts.iter().enumerate() {
            let (joint, axis, ..) = moved[from];
            torque_nm[part.index] = moved[from..]
                .iter()
                .map(|(_, _, centre, force, couple)| (*centre - joint).cross(*force) + *couple)
                .sum::<DVec3>()
                .dot(axis);
        }
        let mut force = up * self.base_mass;
        let mut moment = self.base_moment.cross(up);
        for (_, _, centre, push, couple) in moved {
            force += push;
            moment += centre.cross(push) + couple;
        }
        let pressing_at_m = if force.z > 0.0 {
            [-moment.y / force.z, moment.x / force.z]
        } else {
            [f64::NAN; 2]
        };
        Ok(MovingCheck {
            pressing_at_m,
            clearance_m: if force.z > 0.0 {
                self.footprint.clearance(pressing_at_m)
            } else {
                f64::NEG_INFINITY
            },
            torque_nm,
            measurement: self.measurement,
        })
    }

    /// The joint standing farthest past one of its stops, and by how much in
    /// radians. A joint whose stops the model does not have is not judged.
    pub fn past_stops(&self, pose: Angles) -> Option<(crate::Joint, f64)> {
        let angles = pose.radians();
        crate::Joint::ALL
            .into_iter()
            .filter_map(|joint| {
                let [low, high] = self.stops[joint.index()]?;
                let angle = angles[joint.index()];
                Some((joint, (low - angle).max(angle - high)))
            })
            .filter(|(_, past)| *past > 0.0)
            .max_by(|one, other| one.1.total_cmp(&other.1))
    }
}
