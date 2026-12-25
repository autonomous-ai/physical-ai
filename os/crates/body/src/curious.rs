//! The curious moves (piece Q, the PM's 10:10 on #12464, 23 Dec 2026): a
//! curious kid's body language as moves the stream asks for by name on
//! `body/move`, each at the liveliness the stream chooses for it (a level,
//! 1 to 5). No timer starts one; only an ask does.
//!
//! - `peek`: a quick small turn toward something new, the head a little up,
//!   and straight back, about 0.85 s at level 1. One side, then the other.
//! - `tilt`: the head tipped to one side as a listener's is, held about a
//!   second. One side, then the other. A unit whose roll reach is 1 count
//!   (the product's `--reach 150,15,1,250`) shows only its small lift.
//! - `perk_up`: the head lifts quickly, as when someone comes, holds, and
//!   eases back.
//! - `bob`: two small quick dips of the head, playful.
//!
//! The head alone: the arm and the base's tip are not asked to move, so a
//! curious move never leans the lamp. A level sizes and paces a move as it
//! sizes and paces a built-in clip (`crate::energy`, `clip_size` and
//! `clip_pace`, #8153): level 1 is the move as drawn here, level 5 1.6 times
//! its size, 1.5 times as quick. Every level stays inside the generator's
//! bounds ([`crate::clips`]' tests: the fastest each joint may be asked and
//! the farthest from the pose), and the body holds it to its reach, speeds
//! and anti-tip rule as it plays, as it does every clip.

use crate::clips::Clip;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// The curious moves' names on `body/move` (`pai_msgs::BodyMoveRequest::NAMED`).
pub const NAMES: [&str; 4] = ["peek", "tilt", "perk_up", "bob"];

/// A level 1 frame's time, ms.
const STEP_MS: u16 = 50;

/// The shapes, at level 1: which joints move how far (pitch, roll, yaw,
/// shoulder, elbow; a lift of the head is a negative pitch), and how many
/// frames it takes going out, held, and coming back.
#[derive(Clone, Copy)]
struct Shape {
    to: [i16; 5],
    out: usize,
    hold: usize,
    back: usize,
    /// How many times out and back (`bob` twice).
    times: usize,
}

/// 8 degrees, as far as level 5 leaves room for: at 6 a film from across the desk showed nothing.
const PEEK: Shape = Shape {
    to: [-35, 0, 93, 0, 0],
    out: 7,
    hold: 4,
    back: 7,
    times: 1,
};
/// 10 degrees, and turned 8 to the same side: a head that doesn't tilt standing (the product's) leaves the roll out,
/// and on the film of one nothing showed at all.
const TILT: Shape = Shape {
    to: [-15, 115, 90, 0, 0],
    out: 8,
    hold: 20,
    back: 10,
    times: 1,
};
const PERK_UP: Shape = Shape {
    to: [-90, 0, 0, 0, 0],
    out: 8,
    hold: 12,
    back: 10,
    times: 1,
};
/// 4.6 degrees: the head's servos follow 4.5 every time and stop short of less (#8635, Builder 4 on
/// #12464), and at the 3 it was drawn with nobody saw it (Pipeline's readers on #12872).
const BOB: Shape = Shape {
    to: [52, 0, 0, 0, 0],
    out: 4,
    hold: 0,
    back: 4,
    times: 2,
};

/// Peek's and tilt's last side, each: the left when true.
type Sides = [AtomicBool; 2];

/// The curious move `name` at `level` (1 to 5; anything else is 1), its side
/// taken in turn for `peek` and `tilt`. None for any other name.
pub fn played(name: &str, level: u8) -> Option<&'static Clip> {
    static SIDES: Sides = [AtomicBool::new(false), AtomicBool::new(false)];
    played_on(name, level, &SIDES)
}

fn played_on(name: &str, level: u8, sides: &Sides) -> Option<&'static Clip> {
    let (index, side) = match name {
        "peek" => (0, side(&sides[0])),
        "tilt" => (1, side(&sides[1])),
        "perk_up" => (2, 1),
        "bob" => (3, 1),
        _ => return None,
    };
    Some(made(index, side, level))
}

/// -1 for the left, 1 for the right, the other side each time.
fn side(left_last: &AtomicBool) -> i16 {
    if left_last.fetch_xor(true, Ordering::Relaxed) {
        1
    } else {
        -1
    }
}

/// Each move, side and level, made once and kept: at most 4 x 2 x 5 clips.
fn made(index: usize, side: i16, level: u8) -> &'static Clip {
    static MADE: [[[OnceLock<Clip>; 5]; 2]; 4] =
        [const { [const { [const { OnceLock::new() }; 5] }; 2] }; 4];
    let level = crate::energy::taken(level);
    MADE[index][usize::from(side > 0)][usize::from(level) - 1].get_or_init(|| {
        let shape = [PEEK, TILT, PERK_UP, BOB][index];
        let row = crate::energy::of(level);
        let mut to = shape.to;
        // The side turns the yaw (peek) or the roll (tilt).
        to[1] *= side;
        to[2] *= side;
        let to = to.map(|counts| (f32::from(counts) * row.clip_size).round());
        Clip {
            name: NAMES[index],
            step_ms: (f32::from(STEP_MS) / row.clip_pace).ceil() as u16,
            frames: Box::leak(frames(shape, to).into_boxed_slice()),
        }
    })
}

/// Eased out over `out` frames, held, eased back over `back`, `times` over;
/// the first and the last frame nothing.
fn frames(shape: Shape, to: [f32; 5]) -> Vec<[i16; 5]> {
    let at = |share: f32| to.map(|counts| (counts * share).round() as i16);
    // Smoothstep: no jerk at either end.
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let mut frames = vec![[0; 5]];
    for _ in 0..shape.times {
        frames.extend((1..=shape.out).map(|i| at(ease(i as f32 / shape.out as f32))));
        frames.extend((0..shape.hold).map(|_| at(1.0)));
        frames.extend((1..=shape.back).map(|i| at(ease(1.0 - i as f32 / shape.back as f32))));
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The generator's bounds (`crate::clips`' tests): the fastest each
    /// joint may be asked, counts a second, and the farthest from the pose.
    const FASTEST: [f32; 5] = [900.0, 1_300.0, 1_000.0, 800.0, 800.0];
    const FARTHEST: [i16; 5] = [200, 200, 150, 350, 350];

    fn all(level: u8) -> Vec<&'static Clip> {
        NAMES
            .iter()
            .flat_map(|name| [played(name, level).unwrap(), played(name, level).unwrap()])
            .collect()
    }

    #[test]
    fn every_level_begins_and_ends_at_nothing_inside_the_generators_bounds() {
        for level in 1..=5 {
            for clip in all(level) {
                assert_eq!(clip.frames.first(), Some(&[0; 5]), "{}", clip.name);
                assert_eq!(clip.frames.last(), Some(&[0; 5]), "{}", clip.name);
                for frame in clip.frames {
                    for joint in 0..5 {
                        assert!(
                            frame[joint].abs() <= FARTHEST[joint],
                            "{} {level}",
                            clip.name
                        );
                    }
                }
                for pair in clip.frames.windows(2) {
                    for joint in 0..5 {
                        let speed = f32::from((pair[1][joint] - pair[0][joint]).abs()) * 1_000.0
                            / f32::from(clip.step_ms);
                        assert!(speed <= FASTEST[joint], "{} {level}: {speed}", clip.name);
                    }
                }
                // The head alone: the arm never moves.
                assert!(
                    clip.frames
                        .iter()
                        .all(|frame| frame[3] == 0 && frame[4] == 0)
                );
            }
        }
    }

    #[test]
    fn a_livelier_level_is_bigger_and_quicker() {
        for name in ["perk_up", "bob"] {
            let (one, five) = (played(name, 1).unwrap(), played(name, 5).unwrap());
            let farthest = |clip: &Clip| clip.frames.iter().map(|f| f[0].abs()).max().unwrap();
            assert!(farthest(five) > farthest(one), "{name}");
            assert!(five.step_ms < one.step_ms, "{name}");
            assert_eq!(one.step_ms, STEP_MS);
        }
        // Outside 1 to 5 is level 1.
        assert_eq!(played("bob", 0), played("bob", 1));
        assert_eq!(played("bob", 9), played("bob", 1));
    }

    #[test]
    fn peek_and_tilt_take_each_side_in_turn() {
        for (name, joint) in [("peek", 2), ("tilt", 1)] {
            let sides: Sides = [AtomicBool::new(false), AtomicBool::new(false)];
            let sign = |clip: &Clip| clip.frames.iter().map(|f| f[joint]).sum::<i16>().signum();
            let first = sign(played_on(name, 1, &sides).unwrap());
            let second = sign(played_on(name, 1, &sides).unwrap());
            assert_eq!(sign(played_on(name, 1, &sides).unwrap()), first, "{name}");
            assert_eq!(first, -second, "{name}");
            assert_ne!(first, 0, "{name}");
        }
    }

    /// An app's own move may take these names (blue on #12464, c7980280642:
    /// the PhysicalAI SDK's `pai.move(frames, name="tilt")`): none is a
    /// gesture of the mood socket's list or a shift at rest, which a sent
    /// move may not be named.
    #[test]
    fn an_apps_own_move_may_still_take_these_names() {
        for name in NAMES {
            assert!(crate::clips::named(name).is_none(), "{name}");
            assert!(!crate::idle::is_move_name(name), "{name}");
            assert_ne!(name, crate::clips::CALLED.name);
        }
    }

    #[test]
    fn only_its_own_names_and_about_the_lengths_said() {
        assert!(played("nod", 1).is_none() && played("Peek", 1).is_none());
        let seconds = |name| {
            let clip = played(name, 1).unwrap();
            (clip.frames.len() - 1) as f32 * f32::from(clip.step_ms) / 1_000.0
        };
        assert!(
            (0.7..=1.0).contains(&seconds("peek")),
            "{}",
            seconds("peek")
        );
        assert!(
            (1.5..=2.2).contains(&seconds("tilt")),
            "{}",
            seconds("tilt")
        );
        assert!(
            (1.2..=1.8).contains(&seconds("perk_up")),
            "{}",
            seconds("perk_up")
        );
        assert!((0.5..=0.8).contains(&seconds("bob")), "{}", seconds("bob"));
    }
}
