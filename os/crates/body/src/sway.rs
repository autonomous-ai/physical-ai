//! A lamp at rest that sways, slowly and without an end (`--idle sway`).
//!
//! The hardware lead's experiment on lamp-4b27 (29 Dec 2026: "make it stand
//! up all the time and shaking slowly but ensure smooth motion"), as a move
//! the body makes itself, so that one program writes to the servos. The base
//! goes from side to side, the head's roll follows it a little later and the
//! head dips twice a round. The arm holds still: in moves this small its
//! shoulder and elbow stick for seconds and then jump (measured there).
//!
//! It is one of the shifts at rest (`crate::idle`) and gives way as they do.
//! Pure arithmetic: whether the lamp may sway now belongs to the body.

use crate::clips::Clip;
use std::f32::consts::TAU;

const COUNTS_PER_DEGREE: f32 = 4_096.0 / 360.0;
/// Every joint is back where it was after this long.
const ROUND_US: u64 = 9_000_000;
/// Head pitch, head roll, base yaw: degrees to each side, rounds in
/// [`ROUND_US`], and where in its round each begins, in radians.
///
/// The roll goes only 2.5 degrees (28 counts), so that it stays under 20
/// counts a second. Little used for ten minutes it is stiff: at 15 to 120
/// counts a second it stuck until its load read as a hand in 102 of 6,784
/// ways, against 4 of 4,753 when much used. At 10 to 20 counts a second none
/// of 249 sticks went over its bound of 150 (lamp-0c89, 66 hours, #13131).
/// At 10 degrees it went up to 80 counts a second, and the lamp let go of
/// its sway for a hand that wasn't there.
const JOINTS: [(f32, f32, f32); 3] = [(4.0, 2.0, 0.6), (2.5, 1.0, -0.9), (12.0, 1.0, 0.0)];
/// How quickly it comes in: a critically damped follower's own frequency, a
/// second. About 5 s from still to whole, with no jerk.
const COMES_IN: f32 = 0.9;

/// The sway among the body's clips. Its frames are only how far it goes to
/// each side, for what looks at a clip's reach: where it is comes from [`at`].
pub static CLIP: Clip = Clip {
    name: "slow_sway",
    step_ms: 2_250,
    frames: &FRAMES,
};
static FRAMES: [[i16; 5]; 4] = [[0; 5], [46, 29, 137, 0, 0], [-46, -29, -137, 0, 0], [0; 5]];

/// Whether `clip` is the sway.
pub(crate) fn is(clip: &Clip) -> bool {
    std::ptr::eq(clip.frames, &FRAMES[..])
}

/// The offsets this long after it began, in counts from the pose it is laid on.
pub(crate) fn at(elapsed_us: u64) -> [f32; 5] {
    let since = elapsed_us as f32 / 1_000_000.0 * COMES_IN;
    let come = 1.0 - (1.0 + since) * (-since).exp();
    let round = (elapsed_us % ROUND_US) as f32 / ROUND_US as f32;
    let mut offsets = [0.0; 5];
    for (offset, (degrees, rounds, from)) in offsets.iter_mut().zip(JOINTS) {
        *offset = come * degrees * COUNTS_PER_DEGREE * (TAU * round * rounds + from).sin();
    }
    offsets
}

/// Stands still to cool while a motor it sways with is warm. Well under the
/// heat the body sits down at (`Standing::TEMPERATURE`): on lamp-4b27 the
/// base settled at 51 C and the wrist at 50, swaying for hours.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Cooling {
    resting: bool,
    steps: u16,
}

impl Cooling {
    /// Celsius: stops swaying at, sways again at.
    pub(crate) const WARM: u8 = 56;
    pub(crate) const FRESH: u8 = 51;
    /// A warm reading is believed after this many in a row, a second of them:
    /// a servo in motion gives a wrong one now and then.
    pub(crate) const STEPS: u16 = 50;

    /// Whether it rests, the head's and the base's motors reading `warmest`.
    pub(crate) fn step(&mut self, warmest: u8) -> bool {
        let turns = if self.resting {
            warmest <= Self::FRESH
        } else {
            warmest >= Self::WARM
        };
        self.steps = if turns { self.steps + 1 } else { 0 };
        if self.steps >= Self::STEPS {
            *self = Self {
                resting: !self.resting,
                steps: 0,
            };
        }
        self.resting
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK_US: u64 = 20_000;

    #[test]
    fn it_comes_in_from_still_without_a_jerk_and_never_ends() {
        let mut last = at(0);
        let mut speed = [0.0f32; 5];
        assert_eq!(last, [0.0; 5]);
        let mut most = [0.0f32; 5];
        for step in 1..=180_000u64 {
            let now = at(step * TICK_US);
            for joint in 0..5 {
                let goes = now[joint] - last[joint];
                assert!(goes.abs() <= 2.1, "{joint} at {step}: {goes} counts a step");
                assert!(
                    (goes - speed[joint]).abs() <= 0.12,
                    "{joint} at {step}: a jerk"
                );
                speed[joint] = goes;
                most[joint] = most[joint].max(now[joint].abs());
            }
            last = now;
        }
        // An hour on it still goes as far, and never farther than its frames say.
        assert!(
            most[..3]
                .iter()
                .zip([45.0, 28.0, 136.0])
                .all(|(a, b)| *a >= b)
        );
        assert!(
            most.iter()
                .zip(CLIP.frames[1])
                .all(|(a, b)| *a <= f32::from(b))
        );
        assert!(CLIP.at(3_600_000_000).is_some());
        assert!(CLIP.at_within(3_600_000_000, Some(1_000.0)).is_some());
    }

    #[test]
    fn warm_it_stands_still_until_it_has_cooled() {
        let mut cooling = Cooling::default();
        let mut run = |warmest, steps| (0..steps).map(|_| cooling.step(warmest)).last().unwrap();
        assert!(!run(55, 500));
        assert!(!run(80, 3), "one wrong reading is not heat");
        assert!(!run(50, 1));
        assert!(run(56, 50));
        assert!(run(52, 500), "not cool yet");
        assert!(!run(51, 50));
    }
}
