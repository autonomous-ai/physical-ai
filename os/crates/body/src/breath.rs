//! The one gentle motion of a lamp at rest: it breathes with its arm.
//!
//! Decided with the product owner on 23 Dec 2026 (the PM's 23:07 on #12464,
//! c7999568700): one motion for every feeling, always there at rest. A
//! feeling changes only its speed (quicker when excited, slower when sad or
//! sleepy) and the lamp's height (taller when happy, lower when sad or shy).
//!
//! It is in the arm because the head cannot show it: Expression's breath
//! asks a standing head to lift 1.7 degrees, where it has almost no room,
//! and in 69 of 109 quiet stretches of the 18:38 session its goal did not
//! change at all. The arm sinks a little along its own way to the fold and
//! rises again, never above the height it was asked to stand at.
//!
//! The arm's servos lose the first 20 or so counts of a slow move, and
//! mostly ignore one under 30 (the recorded sessions of 23 Dec); of a slow
//! one of 45 to 70 the shoulder makes over half, with no jump. [`SWING`] is
//! that size.
//!
//! Pure arithmetic: whether the lamp may breathe now belongs to the body.

use pai_msgs::FeltKind;

/// From the top of a breath to the bottom, as a share of the arm's way from
/// its stand to its fold: about 60 counts of the shoulder's 465.
pub const SWING: f32 = 0.13;
/// A breath quicker than this, in seconds, is as much shallower as it is
/// quicker, as a person's is, so the arm goes no faster than in this one.
/// Then no breath is a move to `pai-stop` and `pai-call`: they listen for a
/// stop while a joint turns at 0.1 rad a second (65 counts), and an excited
/// lamp breathing its whole swing did for 45% of the time, so it could take
/// a "stop" said to someone else (Reviewer 4 on #12464, c8005363050).
const WHOLE_SECONDS: f32 = 4.4;
/// It comes in, and goes, over this many seconds, eased.
pub const EASE_SECONDS: f32 = 2.0;
/// A change of feeling reaches the speed and the height over about this.
const TURN_SECONDS: f32 = 1.5;

/// How the lamp breathes with a feeling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// How far under the height it was asked to stand at the top of a
    /// breath is, as [`SWING`] is counted.
    pub under: f32,
    /// One breath, down and up, in seconds.
    pub seconds: f32,
}

/// With no feeling to show: room above it to stand taller, and the ring's
/// own 5.2 s.
pub const CALM: Look = Look {
    under: 0.08,
    seconds: 5.2,
};

/// How `felt` breathes.
pub fn look(felt: Option<FeltKind>) -> Look {
    let (under, seconds) = match felt {
        None | Some(FeltKind::Curious | FeltKind::Confused) => return CALM,
        Some(FeltKind::Excited) => (0.0, 3.4),
        Some(FeltKind::Surprised) => (0.0, 3.8),
        Some(FeltKind::Happy | FeltKind::Amused | FeltKind::Playful) => (0.0, 4.4),
        Some(FeltKind::Scared) => (0.16, 3.8),
        Some(FeltKind::Shy) => (0.16, 6.0),
        Some(FeltKind::Sad) => (0.18, 7.5),
        Some(FeltKind::Sleepy) => (0.2, 9.0),
    };
    Look { under, seconds }
}

/// What the body is asked of the breath this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked {
    pub look: Look,
    /// Kept still where it is: after a person's stop, or for someone.
    pub still: bool,
}

/// The breath as it goes.
#[derive(Clone, Copy, Debug)]
pub struct Breath {
    /// How far it has come in, 0 to 1, before easing.
    come: f32,
    /// Where in a breath it is, 0 to 1: 0 is the top.
    phase: f32,
    look: Look,
}

impl Default for Breath {
    fn default() -> Self {
        Self {
            come: 0.0,
            phase: 0.0,
            look: CALM,
        }
    }
}

impl Breath {
    /// `step` seconds on, breathing as `look` says, or going with `None`.
    /// Not `sways`, it stops where in a breath it is, and only the height
    /// follows what is felt.
    pub fn step(&mut self, look: Option<Look>, sways: bool, step: f32) {
        let by = step / EASE_SECONDS;
        let Some(look) = look else {
            self.come = (self.come - by).max(0.0);
            return;
        };
        if self.come == 0.0 && !sways && look == CALM {
            // A talk that began without it goes on so, until something is
            // felt: a calm lamp does not move because someone talks.
            return;
        }
        if self.come == 0.0 {
            *self = Self {
                look,
                ..Self::default()
            };
        }
        self.come = (self.come + by).min(1.0);
        let turn = (step / TURN_SECONDS).min(1.0);
        self.look.under += (look.under - self.look.under) * turn;
        self.look.seconds += (look.seconds - self.look.seconds) * turn;
        if sways {
            self.phase = (self.phase + step / self.look.seconds).fract();
        }
    }

    /// How far under its asked height the arm is now, as a share of its way
    /// from its stand to its fold.
    pub fn under(&self) -> f32 {
        let eased = self.come * self.come * (3.0 - 2.0 * self.come);
        let down = 0.5 - 0.5 * (std::f32::consts::TAU * self.phase).cos();
        let swing = SWING * (self.look.seconds / WHOLE_SECONDS).min(1.0);
        eased * (self.look.under + swing * down)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 0.02;

    fn felt() -> impl Iterator<Item = Option<FeltKind>> {
        std::iter::once(None).chain(FeltKind::NAMED.iter().map(|(kind, _)| Some(*kind)))
    }

    /// The shoulder's way from stand to fold on the main test lamp.
    const WAY: f32 = 465.0;
    /// More than the elbow's there, the longer of the two.
    const LONGEST_WAY: f32 = 700.0;
    /// The speed `pai-stop` calls moving, in counts a second.
    const MOVING: f32 = 0.1 * 4096.0 / std::f32::consts::TAU;

    #[test]
    fn every_feeling_breathes_by_a_size_the_arm_follows_and_never_fast() {
        for felt in felt() {
            let mut breath = Breath::default();
            let (mut top, mut bottom, mut fastest) = (f32::MAX, 0.0f32, 0.0f32);
            let mut last = 0.0;
            for step in 0..3_000 {
                breath.step(Some(look(felt)), true, STEP);
                let now = breath.under() * WAY;
                assert!(now >= 0.0, "{felt:?} stands taller than asked");
                fastest = fastest.max((now - last).abs() / STEP);
                last = now;
                if step > 500 {
                    top = top.min(now);
                    bottom = bottom.max(now);
                }
            }
            assert!(bottom - top >= 45.0, "{felt:?}: {}", bottom - top);
            assert!(bottom <= 0.35 * WAY, "{felt:?} sinks to {bottom}");
            assert!(fastest <= 140.0, "{felt:?}: {fastest} counts a second");
        }
    }

    /// A lamp that only breathes is not one that moves, whatever it feels.
    #[test]
    fn no_breath_goes_as_fast_as_a_move_does() {
        for felt in felt() {
            let mut breath = Breath::default();
            for _ in 0..500 {
                breath.step(Some(look(felt)), true, STEP);
            }
            let mut last = breath.under();
            for step in 0..1_000 {
                breath.step(Some(look(felt)), true, STEP);
                let speed = (breath.under() - last).abs() * LONGEST_WAY / STEP;
                assert!(speed < MOVING, "{felt:?} at step {step}: {speed}");
                last = breath.under();
            }
        }
    }

    #[test]
    fn a_feeling_changes_the_height_and_the_speed_only() {
        let calm = look(None);
        for glad in [FeltKind::Happy, FeltKind::Excited] {
            assert!(look(Some(glad)).under < calm.under, "{glad:?} is taller");
            assert!(look(Some(glad)).seconds < calm.seconds, "{glad:?}");
        }
        for low in [FeltKind::Sad, FeltKind::Sleepy, FeltKind::Shy] {
            assert!(look(Some(low)).under > calm.under, "{low:?} is lower");
            assert!(look(Some(low)).seconds > calm.seconds, "{low:?}");
        }
        assert!(look(Some(FeltKind::Excited)).seconds < look(Some(FeltKind::Happy)).seconds);
    }

    /// Good news in a talk shows: it stands taller, once, and does not sway.
    #[test]
    fn in_a_talk_only_the_height_follows_what_is_felt() {
        let mut breath = Breath::default();
        for _ in 0..600 {
            breath.step(Some(CALM), true, STEP);
        }
        let calm = breath.under();
        for _ in 0..500 {
            breath.step(Some(CALM), false, STEP);
        }
        assert!((breath.under() - calm).abs() < 1e-4, "it swayed");
        let mut last = calm;
        for _ in 0..500 {
            breath.step(Some(look(Some(FeltKind::Happy))), false, STEP);
            assert!(breath.under() <= last, "taller, and only taller");
            last = breath.under();
        }
        assert!((calm - last - CALM.under).abs() < 1e-3, "{calm} to {last}");
        let mut none = Breath::default();
        none.step(Some(CALM), false, STEP);
        assert_eq!(none.under(), 0.0, "a talk does not begin it");
        let sad = look(Some(FeltKind::Sad));
        for _ in 0..500 {
            none.step(Some(sad), false, STEP);
        }
        assert!((none.under() - sad.under).abs() < 1e-3, "sad news does");
    }

    #[test]
    fn a_change_of_feeling_and_a_let_go_never_jump() {
        let mut breath = Breath::default();
        let mut last = 0.0;
        for step in 0..4_000 {
            let asked = match step {
                0..1_000 => Some(look(Some(FeltKind::Sleepy))),
                1_000..2_000 => Some(look(Some(FeltKind::Excited))),
                2_000..3_000 => None,
                _ => Some(CALM),
            };
            breath.step(asked, true, STEP);
            let now = breath.under() * WAY;
            assert!((now - last).abs() <= 4.0, "step {step}: {last} to {now}");
            last = now;
            if step == 2_999 {
                assert_eq!(now, 0.0, "it stands as asked once let go");
            }
        }
    }
}
