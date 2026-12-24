//! Where a face in a picture is now: from where the head pointed when the
//! picture was taken to where it is asked to point.
//!
//! The camera is in the head, so a face's place in a picture means a place
//! in the room only with the pose the picture was taken from. The eyes say
//! how old their picture is (`body/gaze_command`'s `age_ms`), and the body
//! keeps its own joints for a while, so it can look that pose up. A face seen
//! while the lamp breathes, rises or is still on its way then counts as one
//! seen by a still head does.
//!
//! The camera's own movement through the room, a centimetre or two in a
//! breath, is left out: a face is far beside that.

use crate::{
    aim::camera,
    body::Sample,
    gaze::{Looking, Seen, Sight},
};
use std::{collections::VecDeque, time::Duration};

/// The joints by servo ID: base yaw, shoulder, elbow, head roll, head pitch.
pub type Pose = [f32; 5];
const YAW: usize = 0;
const PITCH: usize = 4;

/// How far back the joints are kept. A picture older than this has no pose. The
/// stream says where a thing is a thought after it was shown the picture: the
/// picture may be 3 s old then, and a thought takes a second or two.
const KEPT: Duration = Duration::from_secs(8);

/// The joints as they were read, the oldest first.
#[derive(Debug, Default)]
pub struct Poses(VecDeque<(Duration, Pose)>);

impl Poses {
    pub fn read(&mut self, at: Duration, samples: &[Sample; 5]) {
        self.push(at, samples.map(|sample| f32::from(sample.position)));
    }

    fn push(&mut self, at: Duration, pose: Pose) {
        while self
            .0
            .front()
            .is_some_and(|(first, _)| at.saturating_sub(*first) > KEPT)
        {
            self.0.pop_front();
        }
        self.0.push_back((at, pose));
    }

    /// The joints at `at`, between the two readings around it: the newest
    /// for a time since it, and none for one before the oldest.
    fn at(&self, at: Duration) -> Option<Pose> {
        let after = self.0.partition_point(|(read, _)| *read <= at);
        let (before_at, before) = self.0.get(after.checked_sub(1)?)?;
        let Some((after_at, after)) = self.0.get(after) else {
            return Some(*before);
        };
        let share = (at - *before_at).as_secs_f32() / (*after_at - *before_at).as_secs_f32();
        Some(std::array::from_fn(|joint| {
            before[joint] + (after[joint] - before[joint]) * share
        }))
    }

    /// `seen`, from a picture `age` old at `now`, as a head already at `goal`
    /// would see it. `None` when the pose it was taken from isn't known.
    pub fn place(
        &self,
        seen: Seen,
        age: Duration,
        now: Duration,
        goal: Pose,
        looking: Looking,
    ) -> Option<Seen> {
        let taken = self.at(now.checked_sub(age)?)?;
        let Some(face) = seen.face else {
            return Some(seen);
        };
        let [across, down] = turned(taken, goal)?;
        let moved = |counts: f32, turn: f32| if turn == 0.0 { 0.0 } else { counts / turn };
        Some(Seen {
            face: Some(Sight {
                x: face.x + moved(across, looking.turn[0]),
                y: face.y + moved(down, looking.turn[1]),
                ..face
            }),
        })
    }
}

/// How much farther `from` points than `to`, in counts of the base's yaw and
/// of the head's pitch: what those two joints alone would have to turn. The
/// arm tilts the camera as the head does, so every joint is in it. `None`
/// for a pose in which one of the two turns the camera no way at all.
fn turned(from: Pose, to: Pose) -> Option<[f32; 2]> {
    let way = |pose: Pose| {
        let [forward, left, up] = camera(pose).0;
        [left.atan2(forward), up.clamp(-1.0, 1.0).asin()]
    };
    let short = |angle: f64| {
        (angle + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
    };
    let (began, ends) = (way(from), way(to));
    let mut counts = [0.0; 2];
    for (axis, joint) in [YAW, PITCH].into_iter().enumerate() {
        // What a few counts of the joint turn the camera, at `to`.
        const STEP: f32 = 8.0;
        let mut stepped = to;
        stepped[joint] += STEP;
        let each = short(way(stepped)[axis] - ends[axis]) / f64::from(STEP);
        // A tenth of what a joint square to the camera turns it by.
        if each.abs() < std::f64::consts::TAU / 4096.0 / 10.0 {
            return None;
        }
        counts[axis] = (short(began[axis] - ends[axis]) / each) as f32;
    }
    Some(counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STANDS: Pose = [2_015.0, 2_650.0, 2_600.0, 2_044.0, 1_900.0];

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn face(x: f32, y: f32) -> Seen {
        Seen {
            face: Some(Sight {
                x,
                y,
                size: 0.2,
                turned: 0.0,
            }),
        }
    }

    fn near(got: Option<Seen>, x: f32, y: f32) {
        let sight = got.and_then(|seen| seen.face).expect("a face");
        assert!(
            (sight.x - x).abs() < 0.02 && (sight.y - y).abs() < 0.02,
            "{sight:?}, not {x}, {y}"
        );
    }

    fn looking() -> Looking {
        Looking::new([760, 555], [250, 120]).unwrap()
    }

    /// The base turned 76 counts after the picture: the face stands a tenth
    /// of the picture nearer. With no turn since, it stands where it was.
    #[test]
    fn a_face_is_placed_from_the_pose_its_picture_was_taken_in() {
        let mut poses = Poses::default();
        poses.push(ms(1_000), STANDS);
        poses.push(ms(1_100), STANDS);
        let mut turned = STANDS;
        turned[YAW] += 76.0;
        poses.push(ms(1_200), turned);
        let place = |age, goal| poses.place(face(0.4, 0.1), ms(age), ms(1_200), goal, looking());
        near(place(100, STANDS), 0.4, 0.1);
        near(place(100, turned), 0.3, 0.1);
        // Taken halfway through the turn, and taken after it.
        near(place(50, turned), 0.35, 0.1);
        near(place(0, turned), 0.4, 0.1);
    }

    /// A breath tilts the camera with the arm alone: the picture moves up or
    /// down, and never across.
    #[test]
    fn a_breath_of_the_arm_is_taken_out() {
        let mut sunk = STANDS;
        sunk[1] -= 60.0;
        let mut poses = Poses::default();
        poses.push(ms(0), sunk);
        let placed = poses.place(face(0.4, 0.1), ms(0), ms(0), STANDS, looking());
        let sight = placed.and_then(|seen| seen.face).unwrap();
        assert!((sight.x - 0.4).abs() < 0.02, "{sight:?}");
        let moved = (sight.y - 0.1).abs();
        assert!((0.03..=0.2).contains(&moved), "{sight:?}");
        // The head's own pitch by as much, the other way, undoes it.
        let [_, down] = turned(sunk, STANDS).unwrap();
        let mut levelled = sunk;
        levelled[PITCH] -= down;
        let [across, left] = turned(levelled, STANDS).unwrap();
        assert!(across.abs() < 3.0 && left.abs() < 3.0, "{across} {left}");
    }

    #[test]
    fn a_picture_with_no_pose_is_not_placed_and_no_face_stays_none() {
        let mut poses = Poses::default();
        let place =
            |poses: &Poses, seen, age, now| poses.place(seen, ms(age), ms(now), STANDS, looking());
        assert_eq!(place(&poses, face(0.4, 0.1), 0, 0), None);
        for at in (0..=11_000).step_by(20) {
            poses.push(ms(at), STANDS);
        }
        assert_eq!(place(&poses, face(0.4, 0.1), 8_500, 11_000), None);
        assert_eq!(place(&poses, face(0.4, 0.1), 12_000, 11_000), None);
        near(place(&poses, face(0.4, 0.1), 1_500, 11_000), 0.4, 0.1);
        let nobody = Seen { face: None };
        assert_eq!(place(&poses, nobody, 100, 11_000), Some(nobody));
        assert!(poses.0.len() <= 402, "{}", poses.0.len());
    }
}
