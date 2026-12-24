//! Whether a move that ran out of frames was made: how far each joint was
//! asked to go for it, and how far it was read to go. A head that lifts no
//! farther than its stop plays all of a `look_up` without moving, and that is
//! not a move the lamp did (the main test lamp's, 21 Dec, #11876).
//!
//! It also keeps the goal the body wrote, so a move the body's own bounds
//! held short (the head's upward floor or window, the reach) is told apart
//! from one a servo didn't follow (Peter-actor on #12464, c7994411350: a
//! `look_up` held at a bound was told as a servo that failed).
use crate::{JOINT_COUNT as JOINTS, Joint};

/// The least a joint is asked to travel, in counts, to say anything of the
/// move: under two degrees is within what a joint rests off its goal.
const LEAST: f32 = 20.0;

/// The lowest and the highest seen of one joint, or none yet.
type Span = Option<(f32, f32)>;

fn widened(span: Span, at: f32) -> Span {
    let (low, high) = span.unwrap_or((at, at));
    Some((low.min(at), high.max(at)))
}

fn wide(span: Span) -> f32 {
    span.map_or(0.0, |(low, high)| high - low)
}

/// One move's travel, joint by joint, in a clip's order: head pitch, head
/// roll, base yaw, shoulder, elbow.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Travel {
    asked: [Span; JOINTS],
    sent: [Span; JOINTS],
    went: [Span; JOINTS],
}

/// A move that was not made: the joint it asked the most of, how far that
/// joint was read to go, how far it was asked and how far its written goal
/// went, in counts; and whether the body's own bounds held it, every joint
/// it asked something of written less than half as far as asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Short {
    pub joint: Joint,
    pub went: f32,
    pub asked: f32,
    pub sent: f32,
    pub bound: bool,
}

impl Travel {
    /// One step of it: what the move lays over the pose, the goal the body
    /// writes for each joint once its bounds are kept, and where each joint
    /// is read.
    pub(crate) fn step(&mut self, laid: [f32; JOINTS], sent: [u16; JOINTS], read: [u16; JOINTS]) {
        for index in 0..JOINTS {
            self.asked[index] = widened(self.asked[index], laid[index]);
            self.sent[index] = widened(self.sent[index], f32::from(sent[index]));
            self.went[index] = widened(self.went[index], f32::from(read[index]));
        }
    }

    /// The move as not made, when every joint it asked something of went
    /// less than half of that. One that went is enough: a nod whose head
    /// cannot lift still goes down.
    pub(crate) fn short(&self) -> Option<Short> {
        let mut most: Option<Short> = None;
        let mut bound = true;
        for (index, joint) in ORDER.into_iter().enumerate() {
            let (went, asked) = (wide(self.went[index]), wide(self.asked[index]));
            if asked < LEAST {
                continue;
            }
            if went * 2.0 >= asked {
                return None;
            }
            let sent = wide(self.sent[index]);
            bound &= sent * 2.0 < asked;
            if most.is_none_or(|other| asked > other.asked) {
                most = Some(Short {
                    joint,
                    went,
                    asked,
                    sent,
                    bound: false,
                });
            }
        }
        most.map(|short| Short { bound, ..short })
    }
}

/// A clip's order of joints.
pub(crate) const ORDER: [Joint; JOINTS] = [
    Joint::WristPitch,
    Joint::WristRoll,
    Joint::BaseYaw,
    Joint::BasePitch,
    Joint::ElbowPitch,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Each joint's goal written as asked, as when no bound holds it.
    fn travel(asked: &[[f32; 5]], read: &[[u16; 5]]) -> Travel {
        let mut travel = Travel::default();
        for (laid, read) in asked.iter().zip(read) {
            let sent = std::array::from_fn(|index| (1_000.0 + laid[index]) as u16);
            travel.step(*laid, sent, *read);
        }
        travel
    }

    fn short(joint: Joint, went: f32, asked: f32, sent: f32, bound: bool) -> Option<Short> {
        Some(Short {
            joint,
            went,
            asked,
            sent,
            bound,
        })
    }

    #[test]
    fn a_move_is_short_only_when_no_joint_went_half_of_what_it_was_asked() {
        let still = [1_904, 2_044, 2_015, 2_650, 2_600];
        let up = [[0.0; 5], [-40.0, 0.0, 0.0, 0.0, 0.0]];
        let to = |pitch, yaw| {
            let mut at = still;
            (at[0], at[2]) = (pitch, yaw);
            [still, at]
        };
        assert_eq!(
            travel(&up, &to(1_904, 2_015)).short(),
            short(Joint::WristPitch, 0.0, 40.0, 40.0, false)
        );
        assert!(travel(&up, &to(1_885, 2_015)).short().is_some());
        assert_eq!(travel(&up, &to(1_884, 2_015)).short(), None);
        // The base went: the move was made, though the head could not lift.
        let both = [[0.0; 5], [-40.0, 0.0, 60.0, 0.0, 0.0]];
        assert_eq!(travel(&both, &to(1_904, 2_070)).short(), None);
        assert_eq!(
            travel(&both, &to(1_904, 2_015)).short(),
            short(Joint::BaseYaw, 0.0, 60.0, 60.0, false)
        );
        // Too little to tell from a joint at rest, and a move never seen.
        let little = [[0.0; 5], [-19.0, 0.0, 0.0, 0.0, 0.0]];
        assert_eq!(travel(&little, &to(1_904, 2_015)).short(), None);
        assert_eq!(Travel::default().short(), None);
    }

    /// The body's bound held the goal: the head at its upward floor writes
    /// the same goal while the move asks 40 up. That is the body's reach, not
    /// a servo that failed. A goal written and not followed is the servo's.
    #[test]
    fn a_move_held_by_the_bodys_own_bound_is_told_apart_from_a_servo() {
        let still = [1_904, 2_044, 2_015, 2_650, 2_600];
        let mut held = Travel::default();
        let mut fought = Travel::default();
        for laid in [
            [0.0; 5],
            [-20.0, 0.0, 0.0, 0.0, 0.0],
            [-40.0, 0.0, 0.0, 0.0, 0.0],
        ] {
            held.step(laid, still, still);
            let pitch = (1_904.0 + laid[0]) as u16;
            fought.step(laid, [pitch, 2_044, 2_015, 2_650, 2_600], still);
        }
        assert_eq!(held.short(), short(Joint::WristPitch, 0.0, 40.0, 0.0, true));
        assert_eq!(
            fought.short(),
            short(Joint::WristPitch, 0.0, 40.0, 40.0, false)
        );
        // Written 15 of the 40 asked: still held by the bound.
        let mut some = Travel::default();
        for (laid, pitch) in [(0.0, 1_904), (-40.0, 1_889)] {
            some.step(
                [laid, 0.0, 0.0, 0.0, 0.0],
                [pitch, 2_044, 2_015, 2_650, 2_600],
                still,
            );
        }
        assert!(some.short().is_some_and(|short| short.bound));
        // Two joints asked: one held by a bound, one written and not
        // followed. Something didn't follow, so it's the servo's.
        let mut mixed = Travel::default();
        for (laid, sent) in [
            ([0.0, 0.0, 0.0, 0.0, 0.0], still),
            (
                [-40.0, 0.0, 60.0, 0.0, 0.0],
                [1_904, 2_044, 2_075, 2_650, 2_600],
            ),
        ] {
            mixed.step(laid, sent, still);
        }
        assert!(mixed.short().is_some_and(|short| !short.bound));
    }
}
