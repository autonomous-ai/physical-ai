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
//! one of 45 to 70 the shoulder makes over half. [`SWING`] is that size, and
//! `crate::breath_lead` gives a rise back what the servos lose of it.
//!
//! Pure arithmetic: whether the lamp may breathe now belongs to the body.

use pai_msgs::Dials;

/// From the top of a breath to the bottom, as a share of the arm's way from
/// its stand to its fold: about 60 counts of the shoulder's 465.
pub const SWING: f32 = 0.13;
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
/// How far under a feeling that is wholly sunk stands.
const LOWEST: f32 = 0.2;
/// A breath with no energy, and one with all of it, in seconds.
const SLOWEST: f32 = 9.0;
const QUICKEST: f32 = 3.4;

/// How a feeling made of `felt` breathes: as low as it is sunk, as fast as it has energy.
pub fn look(felt: Option<Dials>) -> Look {
    let Some(felt) = felt else {
        return CALM;
    };
    Look {
        under: Dials::along(felt.height(), [LOWEST, CALM.under, 0.0]),
        seconds: Dials::along(felt.energy, [SLOWEST, CALM.seconds, QUICKEST]),
    }
}

/// How far the breath, or a posture (`crate::rest`), has come in: 0 to 1, before easing.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Come {
    by: f32,
    /// As another height is gone to ([`Self::along`]): how much of it is left by the way there, eased.
    way: Option<f32>,
    /// And how much of it there was as it set off, eased.
    whole: f32,
}

impl Come {
    #[cfg(test)]
    pub(crate) const WHOLE: Self = Self {
        by: 1.0,
        way: None,
        whole: 1.0,
    };

    fn eased(by: f32) -> f32 {
        by * by * (3.0 - 2.0 * by)
    }

    /// The other way round: how far in it is at `share`.
    fn uneased(share: f32) -> f32 {
        0.5 - ((1.0 - 2.0 * share).clamp(-1.0, 1.0).asin() / 3.0).sin()
    }

    /// How far in it is now, by its own time or by the way, whichever leaves more.
    fn at(&self) -> f32 {
        self.way
            .map_or(self.by, |left| self.by.max(Self::uneased(left)))
    }

    /// How much of it is there `seconds` after something takes it out.
    pub(crate) fn share_after(&self, seconds: f32) -> f32 {
        Self::eased((self.at() - seconds / EASE_SECONDS).max(0.0))
    }

    /// In (`by` over 0) or out, from where it is.
    pub(crate) fn step(&mut self, by: f32) {
        *self = Self {
            by: (self.at() + by).clamp(0.0, 1.0),
            way: None,
            whole: 0.0,
        };
    }

    /// It goes to another height, or folds: `left` of the way that was there a step before is there
    /// now, and so much of it is left too, so that the arm goes straight to where it is asked to be.
    /// By its own time alone it was gone before the height had begun to come down, and a lamp asked
    /// lower first rose. Never quicker than that time, for a way that is short.
    pub(crate) fn along(&mut self, left: f32, step: f32) {
        if self.way.is_none() {
            self.whole = Self::eased(self.by);
        }
        self.way = Some(self.way.unwrap_or(Self::eased(self.by)) * left);
        self.by = (self.by - step / EASE_SECONDS).max(0.0);
    }

    /// Turned back to the height it came from before it was at the other: `left` of the way that was
    /// there a step before is there now, and as much of what it had lost is still missing. So the arm
    /// comes back as it went, and is in its seat as it is back at its height. Never quicker than
    /// it settles by itself, for a way that is short: the rest of it comes after.
    pub(crate) fn back(&mut self, left: f32, step: f32) {
        let there = Self::eased(self.at());
        let by_the_way = self.whole - (self.whole - there) * left;
        let by_time = Self::eased((self.at() + step / (2.0 * EASE_SECONDS)).min(1.0));
        self.way = Some(by_the_way.min(by_time));
        self.by = 0.0;
    }

    pub(crate) fn is_out(&self) -> bool {
        self.by == 0.0 && self.way.is_none_or(|left| left <= 0.0)
    }

    pub(crate) fn is_in(&self) -> bool {
        self.by == 1.0 && self.way.is_none()
    }
}

/// What the body is asked of the breath this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked {
    pub look: Look,
    /// Kept still where it is: after a person's stop, or for someone.
    pub still: bool,
    /// The lamp's energy, 0 to 1, while it feels nothing: it settles into a
    /// posture of its own (`crate::rest`). None: a feeling has its height,
    /// or nobody says how the lamp is.
    pub rest: Option<f32>,
}

/// The breath as it goes.
#[derive(Clone, Copy, Debug)]
pub struct Breath {
    come: Come,
    /// Where in a breath it is, 0 to 1: 0 is the top.
    phase: f32,
    look: Look,
}

impl Default for Breath {
    fn default() -> Self {
        Self {
            come: Come::default(),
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
            self.come.step(-by);
            return;
        };
        if self.come.is_out() && !sways && look == CALM {
            // A talk that began without it goes on so, until something is
            // felt: a calm lamp does not move because someone talks.
            return;
        }
        if self.come.is_out() {
            *self = Self {
                look,
                ..Self::default()
            };
        }
        self.come.step(by);
        let turn = (step / TURN_SECONDS).min(1.0);
        self.look.under += (look.under - self.look.under) * turn;
        self.look.seconds += (look.seconds - self.look.seconds) * turn;
        if sways {
            self.phase = (self.phase + step / self.look.seconds).fract();
        }
    }

    /// It goes to another height, or folds, `left` as [`Come::along`] has it.
    pub fn along(&mut self, left: f32, step: f32) {
        self.come.along(left, step);
    }

    /// It turned back on that way, `left` as [`Come::back`] has it.
    pub fn back(&mut self, left: f32, step: f32) {
        self.come.back(left, step);
    }

    /// How far under its asked height the arm is now, as a share of its way
    /// from its stand to its fold.
    pub fn under(&self) -> f32 {
        self.under_after(0.0)
    }

    /// The same `seconds` after something other than the breath has the arm.
    pub fn under_after(&self, seconds: f32) -> f32 {
        let down = 0.5 - 0.5 * (std::f32::consts::TAU * self.phase).cos();
        self.come.share_after(seconds) * (self.look.under + SWING * down)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::FeltKind;

    fn of(kind: FeltKind) -> Look {
        look(Some(kind.dials()))
    }

    const STEP: f32 = 0.02;

    fn felt() -> impl Iterator<Item = Option<Dials>> {
        std::iter::once(None).chain(FeltKind::NAMED.iter().map(|(kind, _)| Some(kind.dials())))
    }

    /// The shoulder's way from stand to fold on the main test lamp.
    const WAY: f32 = 465.0;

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
            assert!(bottom - top >= 55.0, "{felt:?}: {}", bottom - top);
            assert!(bottom <= 0.35 * WAY, "{felt:?} sinks to {bottom}");
            assert!(fastest <= 140.0, "{felt:?}: {fastest} counts a second");
        }
    }

    #[test]
    fn a_feeling_changes_the_height_and_the_speed_only() {
        let calm = look(None);
        for glad in [FeltKind::Happy, FeltKind::Excited] {
            assert!(of(glad).under < calm.under, "{glad:?} is taller");
            assert!(of(glad).seconds < calm.seconds, "{glad:?}");
        }
        for low in [FeltKind::Sad, FeltKind::Sleepy, FeltKind::Shy] {
            assert!(of(low).under > calm.under, "{low:?} is lower");
            assert!(of(low).seconds > calm.seconds, "{low:?}");
        }
        assert!(of(FeltKind::Excited).seconds < of(FeltKind::Happy).seconds);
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
            breath.step(Some(of(FeltKind::Happy)), false, STEP);
            assert!(breath.under() <= last, "taller, and only taller");
            last = breath.under();
        }
        let taller = CALM.under - of(FeltKind::Happy).under;
        assert!((calm - last - taller).abs() < 1e-3, "{calm} to {last}");
        let mut none = Breath::default();
        none.step(Some(CALM), false, STEP);
        assert_eq!(none.under(), 0.0, "a talk does not begin it");
        let sad = of(FeltKind::Sad);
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
                0..1_000 => Some(of(FeltKind::Sleepy)),
                1_000..2_000 => Some(of(FeltKind::Excited)),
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
