//! The feeling in the head (Brain v3, `docs/brain-v3.md`, the amygdala's
//! row: "The feeling shows at once in the light and the head"). Mood names
//! what the lamp felt in `mood/state`'s `felt` (#3691): glad at a smile, a
//! glad line or a kindly touch, low beside someone low, each for as long as
//! Mood holds it. Here that shows in how the head is held: glad lifts it a
//! little and tilts it a touch, as a pet perks up; low lowers it a little.
//! Lively already shows in how lively the idle moves are (`alive.rs`), so it
//! adds no pose of its own.
//!
//! It is small, slow and quiet. It comes in over [`IN_US`] and goes over
//! [`OUT_US`] when the feeling ends. It shows only while the lamp rests or
//! listens, with its joints fresh, awake, not held, not cut in and not still
//! for work. It gives way within [`YIELD_US`] to any behaviour of the
//! catalogue (a nod, a glance) and never adds to one, so a nod is the nod
//! as authored. A sudden sound and every behaviour the catalogue already
//! has keep the head. No room is searched and nothing is random.
//!
//! **While the lamp speaks it holds still** (the PM's finding on #11876,
//! 20 Dec: the lamp's own movement cut its own answers). It neither comes
//! in nor goes: the head keeps the share it had when the words began, and
//! the feeling goes on as before once they end. Going over [`OUT_US`] as
//! the words began moved the head for the first two seconds of every
//! answer, which no design names. A behaviour of the catalogue still takes
//! the head from it, as authored.
//!
//! The sizes are authored, to be looked at on a lamp. They sit just over the
//! body's 20-count deadband (652 counts to a radian): #8635 found a 0.035
//! radian look up was not noticed.
use pai_msgs::{BodyOffsets, Felt, FeltKind};

/// Glad: the head a little higher (a negative pitch lifts it, as
/// `alive::LOOK_UP` does) and tilted a touch, the shape of the lean into a
/// hand (`alive::LEAN`), at about 26 and 20 counts.
pub const GLAD: BodyOffsets = BodyOffsets {
    base_yaw: 0.0,
    shoulder: 0.0,
    elbow: 0.0,
    head_roll: 0.03,
    head_pitch: -0.04,
};
/// Low: the head a little lower, at about 29 counts, less than the nod's
/// 0.08 and the sleeping bow.
pub const LOW: BodyOffsets = BodyOffsets {
    base_yaw: 0.0,
    shoulder: 0.0,
    elbow: 0.0,
    head_roll: 0.0,
    head_pitch: 0.045,
};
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
pub const LOW_NAME: &str = "low in the head";

/// What Mood says the lamp feels, and how far it shows now.
#[derive(Clone, Debug, Default)]
pub struct Feeling {
    felt: Option<Felt>,
    shown: Option<FeltKind>,
    share: f64,
    at_us: Option<u64>,
}

impl Feeling {
    /// What Mood's last fresh state says the lamp feels; `None` for none,
    /// or no fresh state.
    pub fn set(&mut self, felt: Option<Felt>) {
        self.felt = felt;
    }

    /// The head's offsets for the feeling at `now_us`, and its name while it
    /// shows. `may_show`: the lamp rests or listens and nothing holds it;
    /// `behaviour`: a behaviour of the catalogue shows this tick;
    /// `speaking`: the lamp speaks and nothing else holds it, so the
    /// feeling keeps its share, neither coming in nor going.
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
        if speaking && !behaviour {
            return self.shape();
        }
        let wanted = self
            .felt
            .filter(|felt| now_us < felt.until_us)
            .map(|felt| felt.kind)
            .filter(|kind| *kind != FeltKind::Lively)
            .filter(|_| may_show && !behaviour);
        let since = since as f64;
        if wanted.is_some() && (wanted == self.shown || self.share == 0.0) {
            // Coming in, or held: a new feeling starts only from nothing.
            self.shown = wanted;
            let since = since.min(MOST_STEP_US as f64);
            self.share = (self.share + since / IN_US as f64).min(1.0);
        } else {
            let over = if behaviour { YIELD_US } else { OUT_US };
            self.share = (self.share - since / over as f64).max(0.0);
            if self.share == 0.0 {
                self.shown = None;
            }
        }
        self.shape()
    }

    /// Whether the head shows what is felt at `now_us`, so the ring may show
    /// it too (`glow.rs`). Lively has no pose: its idle moves show it.
    pub fn shows(&self, now_us: u64) -> bool {
        self.felt
            .filter(|felt| now_us < felt.until_us)
            .is_some_and(|felt| {
                felt.kind == FeltKind::Lively || (self.shown == Some(felt.kind) && self.share > 0.0)
            })
    }

    /// The offsets and name for what shows now, at its share.
    fn shape(&self) -> (BodyOffsets, Option<&'static str>) {
        let shape = match self.shown {
            Some(FeltKind::Glad) => (GLAD, GLAD_NAME),
            Some(FeltKind::Low) => (LOW, LOW_NAME),
            Some(FeltKind::Lively) | None => return (BodyOffsets::ZERO, None),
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
        // Mood's hold ends at 20 s: it goes over two seconds, not at once.
        let (going, _) = run(&mut feeling, 5 * S + 20_000, 21 * S, true, false);
        assert!(going.head_pitch < 0.0, "{going:?}");
        let (gone, name) = run(&mut feeling, 21 * S + 20_000, 23 * S, true, false);
        assert_eq!((gone, name), (BodyOffsets::ZERO, None));
    }

    #[test]
    fn low_lowers_the_head_and_lively_adds_no_pose() {
        let mut feeling = Feeling::default();
        feeling.set(Some(Felt {
            kind: FeltKind::Low,
            until_us: 60 * S,
        }));
        assert_eq!(
            run(&mut feeling, 0, 3 * S, true, false),
            (LOW, Some(LOW_NAME))
        );
        let mut lively = Feeling::default();
        lively.set(Some(Felt {
            kind: FeltKind::Lively,
            until_us: 60 * S,
        }));
        assert_eq!(
            run(&mut lively, 0, 3 * S, true, false),
            (BodyOffsets::ZERO, None)
        );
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

    /// While the lamp speaks the feeling holds still: it neither goes nor
    /// comes in, even when Mood's hold ends meanwhile, and goes on as before
    /// once the words end. A behaviour still takes the head from it.
    #[test]
    fn while_the_lamp_speaks_the_head_holds_the_feeling_still() {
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
        // Four seconds of speech across the end of Mood's hold at 10 s.
        let spoken = speak(&mut feeling, 7 * S, 11 * S);
        assert!(
            spoken.iter().all(|step| *step == (GLAD, Some(GLAD_NAME))),
            "{:?}",
            spoken.iter().find(|step| step.0 != GLAD)
        );
        // After the words, the feeling Mood ended goes over two seconds.
        let (going, _) = run(&mut feeling, 11 * S + 20_000, 12 * S, true, false);
        assert!(
            going.head_pitch < 0.0 && going.head_pitch > GLAD.head_pitch,
            "{going:?}"
        );
        let (gone, _) = run(&mut feeling, 12 * S + 20_000, 13 * S + 100_000, true, false);
        assert_eq!(gone, BodyOffsets::ZERO);
        // A feeling that comes while the lamp speaks waits for the words.
        let mut later = Feeling::default();
        later.set(glad_until(60 * S));
        let quiet = speak(&mut later, 0, 2 * S);
        assert!(quiet.iter().all(|step| *step == (BodyOffsets::ZERO, None)));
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
