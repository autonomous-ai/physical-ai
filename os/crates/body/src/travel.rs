//! Whether a move that ran out of frames was made: how far each joint was
//! asked to go for it, and how far it was read to go. A head that lifts no
//! farther than its stop plays all of a `look_up` without moving, and that is
//! not a move the lamp did (the main test lamp's, 21 Dec, #11876).
//!
//! It also keeps the goal the body wrote, so a move the body's own bounds
//! held short (the head's upward floor or window, the reach) is told apart
//! from one a servo didn't follow (Peter-actor on #12464, c7994411350: a
//! `look_up` held at a bound was told as a servo that failed).
//!
//! The pose under a move goes on moving: the breath, the face it follows. So
//! a joint is counted as gone, or sent, only as far as it both moved and
//! moved apart from that pose. Without that, a look cut to nothing was told
//! as done on the breath alone (tests-9674 on #12831, c8024682340); and a
//! head pushed against its stop parts from its pose without moving.
use crate::{JOINT_COUNT as JOINTS, Joint, body::STALL_SLACK};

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
    sent: [[Span; 2]; JOINTS],
    went: [[Span; 2]; JOINTS],
    /// Previous request before lead or hold corrections.
    last: [f32; JOINTS],
    last_goal: Option<[u16; JOINTS]>,
    /// Fastest turn toward this goal since the joint started this way.
    peak_speed: [f32; JOINTS],
    /// Where the joint was when its move turned to this side of it.
    pursuit: [Option<(std::cmp::Ordering, u16)>; JOINTS],
}

/// How far a joint moved, and how far apart from the pose under the move:
/// the less of the two is the move's.
fn moved(spans: [Span; 2]) -> f32 {
    wide(spans[0]).min(wide(spans[1]))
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
    /// writes for each joint once its bounds are kept, where each joint is
    /// read, and the pose it is laid over.
    pub(crate) fn step(
        &mut self,
        laid: [f32; JOINTS],
        sent: [u16; JOINTS],
        read: [u16; JOINTS],
        pose: [f32; JOINTS],
    ) {
        for index in 0..JOINTS {
            let side = sent[index].cmp(&read[index]);
            // On contact the body drops the lead. That alone can put the
            // goal on the other side of the joint while the gesture is
            // still rising. Only the move itself can turn back.
            let toward = laid[index].partial_cmp(&self.last[index]) == Some(side);
            // A rest within a move is another start, even when it resumes
            // in the same direction. Tracking a moving goal is not a rest.
            let stood = self
                .last_goal
                .is_some_and(|last| last[index] == sent[index])
                && sent[index].abs_diff(read[index]) <= STALL_SLACK;
            if stood {
                self.pursuit[index] = None;
                self.peak_speed[index] = 0.0;
            } else if !side.is_eq()
                && self.pursuit[index].is_none_or(|(was, _)| was != side && toward)
            {
                self.pursuit[index] = Some((side, read[index]));
                self.peak_speed[index] = 0.0;
            }
            self.last[index] = laid[index];
            self.asked[index] = widened(self.asked[index], laid[index]);
            for (spans, at) in [
                (&mut self.sent[index], f32::from(sent[index])),
                (&mut self.went[index], f32::from(read[index])),
            ] {
                *spans = [widened(spans[0], at), widened(spans[1], at - pose[index])];
            }
        }
        self.last_goal = Some(sent);
    }

    /// Compare with this stretch of travel only. A rest or reversal
    /// starts a new turn, whose first steps can carry the highest load.
    pub(crate) fn slowed(&mut self, index: usize, speed: f32) -> bool {
        let peak = &mut self.peak_speed[index];
        *peak = peak.max(speed);
        speed < *peak
    }

    /// Has this joint broken loose on this move? Neither a moving goal
    /// alone nor the motion of the pose underneath is enough.
    pub(crate) fn followed(&self, index: usize, at: u16) -> bool {
        // The way out cannot count for the way back. At a reversal a
        // servo can be building up load again before its first step.
        let Some((side, from)) = self.pursuit[index] else {
            return false;
        };
        if at.cmp(&from) != side || at.abs_diff(from) <= STALL_SLACK {
            return false;
        }
        let slack = f32::from(STALL_SLACK);
        wide(self.asked[index]) > slack
            && moved(self.sent[index]) > slack
            && moved(self.went[index]) > slack
    }

    /// The move as not made, when every joint it asked something of went
    /// less than half of that. One that went is enough: a nod whose head
    /// cannot lift still goes down.
    pub(crate) fn short(&self) -> Option<Short> {
        let mut most: Option<Short> = None;
        let mut bound = true;
        for (index, joint) in ORDER.into_iter().enumerate() {
            let (went, asked) = (moved(self.went[index]), wide(self.asked[index]));
            if asked < LEAST {
                continue;
            }
            if went * 2.0 >= asked {
                return None;
            }
            let sent = moved(self.sent[index]);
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

    const POSE: [f32; 5] = [1_904.0, 2_044.0, 2_015.0, 2_650.0, 2_600.0];

    /// Each joint's goal written as asked, as when no bound holds it.
    fn travel(asked: &[[f32; 5]], read: &[[u16; 5]]) -> Travel {
        let mut travel = Travel::default();
        for (laid, read) in asked.iter().zip(read) {
            let sent = std::array::from_fn(|index| (1_000.0 + laid[index]) as u16);
            travel.step(*laid, sent, *read, POSE);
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
    fn a_lift_that_rests_then_continues_needs_to_break_loose_again() {
        let mut travel = Travel::default();
        let mut lift = |goal: u16, at| {
            travel.step([f32::from(goal) - POSE[0]; 5], [goal; 5], [at; 5], POSE);
            travel.followed(0, at)
        };
        assert!(!lift(1_890, 1_904));
        assert!(lift(1_804, 1_820));
        assert!(!lift(1_804, 1_806));
        assert!(!lift(1_745, 1_806), "still at the rest");
        assert!(lift(1_735, 1_790));
    }

    #[test]
    fn reversing_the_goal_needs_a_first_step_of_its_own() {
        let mut travel = Travel::default();
        let mut follows = |goal: u16, at| {
            travel.step([f32::from(goal) - POSE[0]; 5], [goal; 5], [at; 5], POSE);
            travel.followed(0, at)
        };
        assert!(!follows(1_900, 1_904));
        assert!(follows(1_850, 1_870));
        assert!(!follows(1_920, 1_870));
        assert!(!follows(1_930, 1_860), "still moving away");
        assert!(!follows(1_930, 1_876), "no farther than the slack");
        assert!(follows(1_930, 1_877));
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
            held.step(laid, still, still, POSE);
            let pitch = (1_904.0 + laid[0]) as u16;
            fought.step(laid, [pitch, 2_044, 2_015, 2_650, 2_600], still, POSE);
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
                POSE,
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
            mixed.step(laid, sent, still, POSE);
        }
        assert!(mixed.short().is_some_and(|short| !short.bound));
    }

    /// The pose goes 30 up while a look up is held to 5 of its 40: what the
    /// breath moved is no part of the look. A look that goes all its way over
    /// the same pose is made, and a head pushed 40 past its stop, the pose
    /// still, went nowhere.
    #[test]
    fn what_the_pose_does_under_a_move_is_not_the_moves() {
        let play = |sent: f32, read: f32, breath: f32| {
            let mut travel = Travel::default();
            for step in 0..=10u8 {
                let part = f32::from(step) / 10.0;
                let mut pose = POSE;
                pose[0] -= breath * part;
                let at = |went: f32| {
                    let mut at = POSE.map(|at| at as u16);
                    at[0] = (pose[0] - went * part).round() as u16;
                    at
                };
                let laid = [-40.0 * part, 0.0, 0.0, 0.0, 0.0];
                travel.step(laid, at(sent), at(read), pose);
            }
            travel.short()
        };
        let cut = play(5.0, 5.0, 30.0).expect("the look was cut");
        assert!(cut.bound, "{cut:?}");
        assert!(cut.went <= 6.0 && cut.sent <= 6.0, "{cut:?}");
        assert_eq!(play(40.0, 40.0, 30.0), None);
        // The pose goes down as far as the look goes up: read where it was.
        assert!(play(40.0, 30.0, -30.0).is_some());
        assert!(play(40.0, 0.0, 0.0).is_some_and(|short| !short.bound));
    }
}
