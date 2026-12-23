//! The whole-arm looks played on `body/move` (contract 0.71, piece Q; Builder 4's [`crate::aim`]):
//! `aim_desk`, `aim_user`, `aim_wall`, `aim_left` and `aim_right`. The door takes a still marker for
//! each ([`marker`]); the motor loop swaps it, as it swaps `look_at_face`'s, for the move made from
//! the pose the lamp is in and the reach it has now ([`played`]): the base inside the body's own
//! span (`own_yaw_reach`, up to 42 degrees), the head inside its bounds and the arm inside its
//! window, each no farther than a gesture may take it. The body then holds it to its reach, speeds
//! and V1's anti-tip rule as it plays, as every clip.
//!
//! The aim's grid is made once, off the motor loop ([`warm`]): the first aim took 15 ms on M2,
//! each one after under a millisecond.

use crate::aim::{self, Look};
use crate::clips::Clip;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

/// The markers the door takes, one for each move, still (every frame nothing).
static MARKERS: [Clip; 5] = {
    const STILL: &[[i16; 5]] = &[[0; 5], [0; 5]];
    let mut all = [Clip {
        name: "",
        step_ms: aim::STEP_MS,
        frames: STILL,
    }; 5];
    let mut index = 0;
    while index < 5 {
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

/// How many moves are kept made: a lamp aims from a few poses, so few are ever made.
const MOST_KEPT: usize = 256;

/// The whole-arm move `look` from `pose` (counts by servo ID: base yaw, shoulder, elbow, head roll,
/// head pitch) held to `spans` (the same order), named `name`, its way back open to a newer move
/// (`blend::register`). Each pose and span made once and kept, at most [`MOST_KEPT`].
pub fn played(
    name: &'static str,
    look: Look,
    pose: [u16; crate::JOINT_COUNT],
    spans: [[u16; 2]; crate::JOINT_COUNT],
) -> &'static Clip {
    type Key = (
        &'static str,
        [u16; crate::JOINT_COUNT],
        [[u16; 2]; crate::JOINT_COUNT],
    );
    static KEPT: OnceLock<Mutex<HashMap<Key, &'static Clip>>> = OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    let key = (name, pose, spans);
    if let Some(clip) = kept
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)
    {
        return clip;
    }
    let drawn = aim::frames(look, pose, spans);
    let clip: &'static Clip = Box::leak(Box::new(Clip {
        name,
        step_ms: drawn.step_ms,
        frames: Box::leak(drawn.frames.into_boxed_slice()),
    }));
    if let Some(at) = drawn.hand_over_at_ms {
        crate::blend::register(clip, at);
    }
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

    #[test]
    fn a_move_is_made_once_for_a_pose_and_its_way_back_may_be_taken() {
        let pose = [2015, 2650, 2600, 2044, 1900];
        let (name, look) = aim::MOVES[3];
        let first = played(name, look, pose, aim::STOPS);
        assert!(std::ptr::eq(first, played(name, look, pose, aim::STOPS)));
        assert_eq!(first.name, name);
        assert_eq!(first.frames.first(), Some(&[0; 5]));
        assert_eq!(first.frames.last(), Some(&[0; 5]));
        assert!(crate::blend::hand_over_at(first).is_some());
        // The base stays inside the span it is given.
        let narrow = [
            [1965, 2065],
            aim::STOPS[1],
            aim::STOPS[2],
            aim::STOPS[3],
            aim::STOPS[4],
        ];
        let held = played(name, look, pose, narrow);
        assert!(
            held.frames
                .iter()
                .all(|frame| (-50..=50).contains(&frame[2])),
            "{:?}",
            held.frames
        );
    }
}
