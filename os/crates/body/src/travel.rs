//! Whether a move that ran out of frames was made: how far each joint was
//! asked to go for it, and how far it was read to go. A head that lifts no
//! farther than its stop plays all of a `look_up` without moving, and that is
//! not a move the lamp did (the main test lamp's, 21 Dec, #11876).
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
    went: [Span; JOINTS],
}

impl Travel {
    /// One step of it: what the move lays over the pose, and where each joint
    /// is read.
    pub(crate) fn step(&mut self, laid: [f32; JOINTS], read: [u16; JOINTS]) {
        for index in 0..JOINTS {
            self.asked[index] = widened(self.asked[index], laid[index]);
            self.went[index] = widened(self.went[index], f32::from(read[index]));
        }
    }

    /// The joint it asked the most of and that joint's (went, asked), when
    /// every joint it asked something of went less than half of that. One
    /// that went is enough: a nod whose head cannot lift still goes down.
    pub(crate) fn short(&self) -> Option<(Joint, f32, f32)> {
        let mut most: Option<(Joint, f32, f32)> = None;
        for (index, joint) in ORDER.into_iter().enumerate() {
            let (went, asked) = (wide(self.went[index]), wide(self.asked[index]));
            if asked < LEAST {
                continue;
            }
            if went * 2.0 >= asked {
                return None;
            }
            if most.is_none_or(|(_, _, other)| asked > other) {
                most = Some((joint, went, asked));
            }
        }
        most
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

    fn travel(asked: &[[f32; 5]], read: &[[u16; 5]]) -> Travel {
        let mut travel = Travel::default();
        for (laid, read) in asked.iter().zip(read) {
            travel.step(*laid, *read);
        }
        travel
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
            Some((Joint::WristPitch, 0.0, 40.0))
        );
        assert!(travel(&up, &to(1_885, 2_015)).short().is_some());
        assert_eq!(travel(&up, &to(1_884, 2_015)).short(), None);
        // The base went: the move was made, though the head could not lift.
        let both = [[0.0; 5], [-40.0, 0.0, 60.0, 0.0, 0.0]];
        assert_eq!(travel(&both, &to(1_904, 2_070)).short(), None);
        assert_eq!(
            travel(&both, &to(1_904, 2_015)).short(),
            Some((Joint::BaseYaw, 0.0, 60.0))
        );
        // Too little to tell from a joint at rest, and a move never seen.
        let little = [[0.0; 5], [-19.0, 0.0, 0.0, 0.0, 0.0]];
        assert_eq!(travel(&little, &to(1_904, 2_015)).short(), None);
        assert_eq!(Travel::default().short(), None);
    }
}
