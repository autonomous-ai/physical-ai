//! The feeling in the head (Brain v3, `docs/brain-v3.md`, the amygdala's
//! row: "The feeling shows at once in the light and the head"). The
//! stream names what the lamp feels, and `mood/state` holds it. Here that shows
//! in how the head is held: glad lifts it and tilts it, as a pet perks up; low
//! lowers it; lively lifts it straight. And in how deep the lamp's breath goes in it
//! ([`Feeling::breath`]): deep and quick when lively, small when low (the
//! PM's 13:35 on #12464: excited looked as calm does).
//!
//! It is slow and quiet. It comes in over [`IN_US`] and goes over
//! [`OUT_US`] when the feeling ends. It shows only while the lamp rests or
//! listens, with its joints fresh, awake, not held, not cut in and not still
//! for work. It gives way within [`YIELD_US`] to any behaviour of the
//! catalogue (a nod, a glance) and never adds to one, so a nod is the nod
//! as authored. A sudden sound and every behaviour the catalogue already
//! has keep the head. No room is searched and nothing is random.
//!
//! **While the lamp speaks it comes in, and never goes.** Joy named as a
//! happy answer begins shows with the words, in one slow move (the PM's
//! 20:15 on #12464, 23 Dec: the body stays still while it talks). Once in,
//! the head keeps it until the words end, even when the feeling ends or
//! another is named meanwhile: going over [`OUT_US`] as the words began
//! moved the head for the first two seconds of every answer, and the lamp's
//! own movement cut its own answers (the PM on #11876, 20 Dec). A behaviour
//! of the catalogue still takes the head from it, as authored.
//!
//! The sizes are authored, to be looked at on a lamp. Each lifts or lowers the
//! head by [`SEEN`] or more, which the head's servos follow every time: they stop
//! short of smaller goals (Builder 4's 19:35 on #12464, 23 Dec: steps under 3
//! degrees were followed half way 9 to 33 times in a hundred), and #8635 found
//! a 0.035 radian look up was not noticed.
use pai_msgs::{BodyOffsets, Felt, FeltKind};

/// The least pitch the head's servos follow every time: 4.5 degrees.
pub const SEEN: f64 = 0.0785;
/// Glad: the head higher (a negative pitch lifts it, as
/// `alive::LOOK_UP` does) and tilted a touch, the shape of the lean into a
/// hand (`alive::LEAN`): 4.9 and 3.4 degrees.
pub const GLAD: BodyOffsets = BodyOffsets {
    base_yaw: 0.0,
    shoulder: 0.0,
    elbow: 0.0,
    head_roll: 0.06,
    head_pitch: -0.085,
};
/// Lively: the head higher, 4.6 degrees, and straight, with the deep breath
/// over it ([`breath_of`]).
pub const LIVELY: BodyOffsets = BodyOffsets {
    base_yaw: 0.0,
    shoulder: 0.0,
    elbow: 0.0,
    head_roll: 0.0,
    head_pitch: -0.08,
};
/// Low: the head lower, 5.4 degrees: a head that hangs.
pub const LOW: BodyOffsets = BodyOffsets {
    base_yaw: 0.0,
    shoulder: 0.0,
    elbow: 0.0,
    head_roll: 0.0,
    head_pitch: 0.095,
};
/// The deepest breath any feeling asks: with the idle layer's own size at
/// its most, still inside that layer's bounds (`alive::Breath::check`).
pub const BREATH_DEEPEST: f64 = 1.5;
/// How deep the lamp's breath goes in the head with each feeling, as a share
/// of its own. Low's is small and keeps the plain pace: the pace leaves the
/// lamp (`mood/state`'s `breath`), and nothing that does may say someone is
/// low; this doesn't leave it.
pub fn breath_of(kind: FeltKind) -> f64 {
    match kind {
        FeltKind::Lively => BREATH_DEEPEST,
        FeltKind::Glad => 1.0,
        FeltKind::Low => 0.5,
    }
}
/// A feeling comes into the head over this, eased.
pub const IN_US: u64 = 1_500_000;
/// And goes over this when it ends, or when the lamp no longer rests or
/// listens.
pub const OUT_US: u64 = 2_000_000;
/// It gives way this fast to a behaviour of the catalogue.
pub const YIELD_US: u64 = 250_000;
/// The most time one step may count as coming in: after a stalled loop the
/// head goes on easing in, never jumps (giving way may take the whole gap).
pub const MOST_STEP_US: u64 = 100_000;

/// The names it adds to `expression/state`'s behaviours while it shows.
pub const GLAD_NAME: &str = "glad in the head";
pub const LIVELY_NAME: &str = "lively in the head";
pub const LOW_NAME: &str = "low in the head";

/// What the lamp feels, and how far it shows now.
#[derive(Clone, Debug, Default)]
pub struct Feeling {
    felt: Option<Felt>,
    shown: Option<FeltKind>,
    share: f64,
    at_us: Option<u64>,
}

impl Feeling {
    /// What `mood/state` says the lamp feels; `None` for none,
    /// or no fresh state.
    pub fn set(&mut self, felt: Option<Felt>) {
        self.felt = felt;
    }

    /// The head's offsets for the feeling at `now_us`, and its name while it
    /// shows. `may_show`: the lamp rests or listens and nothing holds it;
    /// `behaviour`: a behaviour of the catalogue shows this tick;
    /// `speaking`: the lamp speaks and nothing else holds it, so a feeling
    /// comes in as it does at rest, and none goes.
    pub fn step(
        &mut self,
        now_us: u64,
        may_show: bool,
        behaviour: bool,
        speaking: bool,
    ) -> (BodyOffsets, Option<&'static str>) {
        let since = self
            .at_us
            .map_or(0, |at| now_us.saturating_sub(at))
            .min(OUT_US);
        self.at_us = Some(now_us);
        let wanted = self
            .felt
            .filter(|felt| now_us < felt.until_us)
            .map(|felt| felt.kind)
            .filter(|_| (may_show || speaking) && !behaviour);
        let since = since as f64;
        if wanted.is_some() && (wanted == self.shown || self.share == 0.0) {
            // Coming in, or held: a new feeling starts only from nothing.
            self.shown = wanted;
            let since = since.min(MOST_STEP_US as f64);
            self.share = (self.share + since / IN_US as f64).min(1.0);
        } else if !speaking || behaviour {
            let over = if behaviour { YIELD_US } else { OUT_US };
            self.share = (self.share - since / over as f64).max(0.0);
            if self.share == 0.0 {
                self.shown = None;
            }
        }
        self.shape()
    }

    /// Whether the head shows what is felt at `now_us`, so the ring may show
    /// it too (`glow.rs`).
    pub fn shows(&self, now_us: u64) -> bool {
        self.felt
            .filter(|felt| now_us < felt.until_us)
            .is_some_and(|felt| self.shown == Some(felt.kind) && self.share > 0.0)
    }

    /// How deep the lamp's breath goes in the head now, as a share of its
    /// own: it comes and goes with the pose, so it never jumps.
    pub fn breath(&self) -> f64 {
        let deep = self.shown.map_or(1.0, breath_of);
        1.0 + (deep - 1.0) * crate::catalogue::ease(self.share)
    }

    /// The offsets and name for what shows now, at its share.
    fn shape(&self) -> (BodyOffsets, Option<&'static str>) {
        let shape = match self.shown {
            Some(FeltKind::Glad) => (GLAD, GLAD_NAME),
            Some(FeltKind::Low) => (LOW, LOW_NAME),
            Some(FeltKind::Lively) => (LIVELY, LIVELY_NAME),
            None => return (BodyOffsets::ZERO, None),
        };
        let weight = crate::catalogue::ease(self.share);
        (
            crate::catalogue::add(BodyOffsets::ZERO, shape.0, weight),
            (weight > 0.0).then_some(shape.1),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    fn glad_until(until_us: u64) -> Option<Felt> {
        Some(Felt {
            kind: FeltKind::Glad,
            until_us,
        })
    }

    /// Steps of 20 ms, as the planner's, from `from` to `to`; the last step.
    fn run(
        feeling: &mut Feeling,
        from: u64,
        to: u64,
        may_show: bool,
        behaviour: bool,
    ) -> (BodyOffsets, Option<&'static str>) {
        let mut last = (BodyOffsets::ZERO, None);
        let mut now = from;
        while now <= to {
            last = feeling.step(now, may_show, behaviour, false);
            now += 20_000;
        }
        last
    }

    #[test]
    fn glad_comes_into_the_head_slowly_holds_and_goes_when_mood_ends_it() {
        let mut feeling = Feeling::default();
        feeling.set(glad_until(20 * S));
        let (early, name) = run(&mut feeling, 0, S / 2, true, false);
        assert!(
            early.head_pitch < 0.0 && early.head_pitch > GLAD.head_pitch / 2.0,
            "{early:?}"
        );
        assert_eq!(name, Some(GLAD_NAME));
        let (held, _) = run(&mut feeling, S / 2 + 20_000, 5 * S, true, false);
        assert_eq!(held, GLAD);
        // The hold ends at 20 s: it goes over two seconds, not at once.
        let (going, _) = run(&mut feeling, 5 * S + 20_000, 21 * S, true, false);
        assert!(going.head_pitch < 0.0, "{going:?}");
        let (gone, name) = run(&mut feeling, 21 * S + 20_000, 23 * S, true, false);
        assert_eq!((gone, name), (BodyOffsets::ZERO, None));
    }

    /// Every pose is one the servos follow, and none reaches the head's own
    /// limits (0.13 up or down, 0.065 to a side, the product's settings).
    #[test]
    fn every_feeling_is_large_enough_to_be_seen() {
        for pose in [GLAD, LIVELY, LOW] {
            assert!((SEEN..0.13).contains(&pose.head_pitch.abs()), "{pose:?}");
            assert!(pose.head_roll.abs() < 0.065, "{pose:?}");
        }
    }

    #[test]
    fn low_lowers_the_head_with_a_small_breath_and_lively_lifts_it_with_a_deep_one() {
        let mut feeling = Feeling::default();
        feeling.set(Some(Felt {
            kind: FeltKind::Low,
            until_us: 60 * S,
        }));
        assert_eq!(
            run(&mut feeling, 0, 3 * S, true, false),
            (LOW, Some(LOW_NAME))
        );
        assert_eq!(feeling.breath(), breath_of(FeltKind::Low));
        let mut lively = Feeling::default();
        lively.set(Some(Felt {
            kind: FeltKind::Lively,
            until_us: 60 * S,
        }));
        assert_eq!(
            run(&mut lively, 0, 3 * S, true, false),
            (LIVELY, Some(LIVELY_NAME))
        );
        assert_eq!(lively.breath(), BREATH_DEEPEST);
        // The depth goes with the pose, a little at a time, back to its own.
        let mut last = lively.breath();
        lively.set(None);
        for step in 1..=110 {
            lively.step(3 * S + step * 20_000, true, false, false);
            assert!((0.0..=0.02).contains(&(last - lively.breath())));
            last = lively.breath();
        }
        assert_eq!(last, 1.0);
        assert_eq!(Feeling::default().breath(), 1.0);
    }

    #[test]
    fn it_gives_way_fast_to_a_behaviour_and_slowly_when_the_lamp_stops_resting() {
        let mut feeling = Feeling::default();
        feeling.set(glad_until(60 * S));
        run(&mut feeling, 0, 3 * S, true, false);
        // A nod begins: gone within a quarter second.
        let (yielded, name) = run(
            &mut feeling,
            3 * S + 20_000,
            3 * S + YIELD_US + 20_000,
            true,
            true,
        );
        assert_eq!((yielded, name), (BodyOffsets::ZERO, None));
        // Back after the nod, from nothing, slowly.
        let (back, _) = run(&mut feeling, 4 * S, 4 * S + 200_000, true, false);
        assert!(
            back.head_pitch < 0.0 && back.head_pitch > GLAD.head_pitch / 4.0,
            "{back:?}"
        );
        run(&mut feeling, 4 * S + 220_000, 7 * S, true, false);
        // Thinking (may not show, not speaking): half a second later it is
        // still mostly there, two seconds later gone.
        let (half, _) = run(&mut feeling, 7 * S + 20_000, 7 * S + S / 2, false, false);
        assert!(half.head_pitch < GLAD.head_pitch / 2.0, "{half:?}");
        let (gone, _) = run(
            &mut feeling,
            7 * S + S / 2 + 20_000,
            9 * S + 20_000,
            false,
            false,
        );
        assert_eq!(gone, BodyOffsets::ZERO);
    }

    #[test]
    fn a_new_feeling_waits_for_the_old_one_to_go_first() {
        let mut feeling = Feeling::default();
        feeling.set(glad_until(60 * S));
        run(&mut feeling, 0, 3 * S, true, false);
        feeling.set(Some(Felt {
            kind: FeltKind::Low,
            until_us: 60 * S,
        }));
        // Never glad and low at once: glad goes, then low comes.
        let mut saw_low_while_glad = false;
        let mut now = 3 * S + 20_000;
        while now < 8 * S {
            let (offsets, _) = feeling.step(now, true, false, false);
            saw_low_while_glad |= offsets.head_roll > 0.0 && offsets.head_pitch > 0.0;
            now += 20_000;
        }
        assert!(!saw_low_while_glad);
        assert_eq!(
            feeling.step(8 * S, true, false, false),
            (LOW, Some(LOW_NAME))
        );
    }

    /// While the lamp speaks a feeling comes in, and none goes, even when the
    /// hold ends or another is named meanwhile; it goes on as before once the
    /// words end. A behaviour still takes the head from it.
    #[test]
    fn while_the_lamp_speaks_a_feeling_comes_in_and_none_goes() {
        let mut feeling = Feeling::default();
        feeling.set(glad_until(10 * S));
        run(&mut feeling, 0, 3 * S, true, false);
        let speak = |feeling: &mut Feeling, from: u64, to: u64| {
            let mut seen = Vec::new();
            let mut now = from;
            while now <= to {
                seen.push(feeling.step(now, false, false, true));
                now += 20_000;
            }
            seen
        };
        // Four seconds of speech across the end of the hold at 10 s.
        let spoken = speak(&mut feeling, 7 * S, 11 * S);
        assert!(
            spoken.iter().all(|step| *step == (GLAD, Some(GLAD_NAME))),
            "{:?}",
            spoken.iter().find(|step| step.0 != GLAD)
        );
        // After the words, the feeling that ended goes over two seconds.
        let (going, _) = run(&mut feeling, 11 * S + 20_000, 12 * S, true, false);
        assert!(
            going.head_pitch < 0.0 && going.head_pitch > GLAD.head_pitch,
            "{going:?}"
        );
        let (gone, _) = run(&mut feeling, 12 * S + 20_000, 13 * S + 100_000, true, false);
        assert_eq!(gone, BodyOffsets::ZERO);
        // A feeling named while the lamp speaks comes in under the words, in
        // one eased move, no step of it larger than at rest.
        let mut later = Feeling::default();
        later.set(glad_until(60 * S));
        let seen = speak(&mut later, 0, 2 * S);
        assert_eq!(seen.last(), Some(&(GLAD, Some(GLAD_NAME))));
        assert!(seen.windows(2).all(|two| {
            let step = two[0].0.head_pitch - two[1].0.head_pitch;
            (0.0..0.002).contains(&step)
        }));
        // Another named meanwhile waits for the words to end.
        later.set(Some(Felt {
            kind: FeltKind::Low,
            until_us: 60 * S,
        }));
        let kept = speak(&mut later, 2 * S + 20_000, 4 * S);
        assert!(kept.iter().all(|step| *step == (GLAD, Some(GLAD_NAME))));
        // A nod while it speaks still takes the head within a quarter second.
        let mut nodded = Feeling::default();
        nodded.set(glad_until(60 * S));
        run(&mut nodded, 0, 3 * S, true, false);
        let mut now = 3 * S + 20_000;
        let mut last = (GLAD, Some(GLAD_NAME));
        while now <= 3 * S + YIELD_US + 20_000 {
            last = nodded.step(now, false, true, true);
            now += 20_000;
        }
        assert_eq!(last, (BodyOffsets::ZERO, None));
    }
}
