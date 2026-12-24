//! The feeling in the head (Brain v3, `docs/brain-v3.md`, the amygdala's
//! row: "The feeling shows at once in the light and the head"). The
//! stream names what the lamp feels, and `mood/state` holds it. Here that shows
//! in how tall the lamp holds itself, one [`Look`] for each feeling
//! ([`look`]): taller when glad, lower when sad, shy, scared or sleepy (the
//! PM's 23:07 on #12464, decided with the product owner: a feeling changes
//! the one gentle motion's speed and the lamp's height, and has no sway,
//! tilt or bounce of its own). Curious and confused keep their height: where
//! the lamp looks says the one and its named move the other. The breath goes
//! on under it (`alive.rs`), and the named moves are `pai-body`'s.
//!
//! Standing at its full height the head has no room to lift (Builder 4's
//! 21:1x on #12464, 23 Dec): there a glad lamp looks as a calm one here, and
//! lowering always shows.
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
/// How a feeling looks in the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The name it adds to `expression/state`'s behaviours while it shows.
    pub name: &'static str,
    /// How the head is held while it lasts.
    pub pose: BodyOffsets,
    /// How long it takes to come in.
    pub in_us: u64,
}

/// The head's pitch, in radians: up is negative.
const fn height(head_pitch: f64) -> BodyOffsets {
    BodyOffsets {
        head_pitch,
        ..BodyOffsets::ZERO
    }
}

/// Happy: 4.9 degrees up.
pub const HAPPY: BodyOffsets = height(-0.085);
/// Excited: 5.7 degrees up, which leaves the whole breath (0.03) inside the
/// head's limit of 0.13.
pub const EXCITED: BodyOffsets = height(-0.1);
/// Sad: 5.4 degrees down, a head that hangs.
pub const SAD: BodyOffsets = height(0.095);

/// How each feeling looks: each height is one the head's servos follow.
pub fn look(kind: FeltKind) -> Look {
    let (name, pose, in_us) = match kind {
        FeltKind::Curious => ("curious in the head", BodyOffsets::ZERO, IN_US),
        FeltKind::Excited => ("excited in the head", EXCITED, IN_US),
        FeltKind::Happy => ("happy in the head", HAPPY, IN_US),
        FeltKind::Amused => ("amused in the head", HAPPY, IN_US),
        FeltKind::Playful => ("playful in the head", HAPPY, IN_US),
        // Up at once.
        FeltKind::Surprised => ("surprised in the head", EXCITED, FAST_US),
        // Down at once.
        FeltKind::Scared => ("scared in the head", height(0.11), FAST_US),
        FeltKind::Shy => ("shy in the head", height(0.085), IN_US),
        FeltKind::Sad => ("sad in the head", SAD, 2 * IN_US),
        // Sinking as far as it goes, slower than anything else.
        FeltKind::Sleepy => ("sleepy in the head", height(0.125), 3 * IN_US),
        FeltKind::Confused => ("confused in the head", BodyOffsets::ZERO, IN_US),
    };
    Look { name, pose, in_us }
}
/// A feeling comes into the head over this, eased.
pub const IN_US: u64 = 1_500_000;
/// A start, up or down.
pub const FAST_US: u64 = 600_000;
/// And goes over this when it ends, or when the lamp no longer rests or
/// listens.
pub const OUT_US: u64 = 2_000_000;
/// It gives way this fast to a behaviour of the catalogue.
pub const YIELD_US: u64 = 250_000;
/// The most time one step may count as coming in: after a stalled loop the
/// head goes on easing in, never jumps (giving way may take the whole gap).
pub const MOST_STEP_US: u64 = 100_000;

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
        if wanted.is_some()
            && wanted != self.shown
            && self
                .shown
                .is_some_and(|shown| look(shown).pose == BodyOffsets::ZERO)
        {
            // What shows holds no height, so there is nothing to put back:
            // the next feeling starts at once, speaking or not.
            self.share = 0.0;
        }
        if wanted.is_some() && (wanted == self.shown || self.share == 0.0) {
            // Coming in, or held: a new feeling starts only from nothing.
            self.shown = wanted;
            let since = since.min(MOST_STEP_US as f64);
            self.share = (self.share
                + since / wanted.map_or(IN_US, |kind| look(kind).in_us) as f64)
                .min(1.0);
        } else if !speaking || behaviour {
            // Under the lamp's own words none goes.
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

    /// The offsets and name for what shows now, at its share.
    fn shape(&self) -> (BodyOffsets, Option<&'static str>) {
        let Some(look) = self.shown.map(look) else {
            return (BodyOffsets::ZERO, None);
        };
        let weight = crate::catalogue::ease(self.share);
        (
            crate::catalogue::add(BodyOffsets::ZERO, look.pose, weight),
            (weight > 0.0).then_some(look.name),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    fn glad_until(until_us: u64) -> Option<Felt> {
        Some(Felt {
            kind: FeltKind::Happy,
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
            early.head_pitch < 0.0 && early.head_pitch > HAPPY.head_pitch / 2.0,
            "{early:?}"
        );
        assert_eq!(name, Some("happy in the head"));
        let (held, _) = run(&mut feeling, S / 2 + 20_000, 5 * S, true, false);
        assert_eq!(held, HAPPY);
        // The hold ends at 20 s: it goes over two seconds, not at once.
        let (going, _) = run(&mut feeling, 5 * S + 20_000, 21 * S, true, false);
        assert!(going.head_pitch < 0.0, "{going:?}");
        let (gone, name) = run(&mut feeling, 21 * S + 20_000, 23 * S, true, false);
        assert_eq!((gone, name), (BodyOffsets::ZERO, None));
    }

    /// A feeling changes the lamp's height and nothing else: glad ones taller,
    /// heavy ones lower, each by what the servos follow and inside the head's
    /// own limit (0.13 up or down, the product's settings).
    #[test]
    fn a_feeling_changes_the_lamps_height_and_nothing_else() {
        for (kind, name) in FeltKind::NAMED {
            let look = look(kind);
            assert_eq!(look.name, format!("{name} in the head"));
            assert_eq!(look.pose, height(look.pose.head_pitch), "{name}");
            let up = -look.pose.head_pitch;
            match kind {
                FeltKind::Curious | FeltKind::Confused => assert_eq!(up, 0.0),
                FeltKind::Happy
                | FeltKind::Amused
                | FeltKind::Playful
                | FeltKind::Excited
                | FeltKind::Surprised => assert!((SEEN..0.13).contains(&up), "{name}"),
                FeltKind::Scared | FeltKind::Shy | FeltKind::Sad | FeltKind::Sleepy => {
                    assert!((SEEN..0.13).contains(&-up), "{name}")
                }
            }
        }
    }

    /// Curious and confused hold no height, so the next feeling doesn't wait
    /// for them: joy is in 1.5 s after it is named, in the middle of the
    /// lamp's words as at rest, and a fright within 0.6 s.
    #[test]
    fn a_feeling_that_moves_nothing_makes_way_at_once() {
        for before in [FeltKind::Curious, FeltKind::Confused] {
            for speaking in [false, true] {
                for (kind, in_us) in [(FeltKind::Happy, IN_US), (FeltKind::Scared, FAST_US)] {
                    let felt = |kind| {
                        Some(Felt {
                            kind,
                            until_us: 90 * S,
                        })
                    };
                    let mut feeling = Feeling::default();
                    feeling.set(felt(before));
                    run(&mut feeling, 0, 3 * S, true, false);
                    feeling.set(felt(kind));
                    let mut held = (BodyOffsets::ZERO, None);
                    for now in (3 * S + 20_000..=3 * S + in_us).step_by(20_000) {
                        held = feeling.step(now, !speaking, false, speaking);
                        assert!(feeling.shows(now), "{before:?} then {kind:?}");
                    }
                    assert_eq!(held, (look(kind).pose, Some(look(kind).name)));
                }
            }
        }
    }

    /// Sadness sinks twice as slowly as joy comes in, and a fright is down
    /// within a second.
    #[test]
    fn sadness_sinks_slowly_and_a_fright_at_once() {
        let begin = |kind| {
            let mut feeling = Feeling::default();
            feeling.set(Some(Felt {
                kind,
                until_us: 90 * S,
            }));
            feeling
        };
        let mut sad = begin(FeltKind::Sad);
        let (half, _) = run(&mut sad, 0, 3 * S / 2, true, false);
        assert!((half.head_pitch - SAD.head_pitch / 2.0).abs() < 0.003);
        assert_eq!(run(&mut sad, 3 * S / 2, 4 * S, true, false).0, SAD);
        let mut scared = begin(FeltKind::Scared);
        let (down, _) = run(&mut scared, 0, S, true, false);
        assert_eq!(down, look(FeltKind::Scared).pose);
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
            back.head_pitch < 0.0 && back.head_pitch > HAPPY.head_pitch / 4.0,
            "{back:?}"
        );
        run(&mut feeling, 4 * S + 220_000, 7 * S, true, false);
        // Thinking (may not show, not speaking): half a second later it is
        // still mostly there, two seconds later gone.
        let (half, _) = run(&mut feeling, 7 * S + 20_000, 7 * S + S / 2, false, false);
        assert!(half.head_pitch < HAPPY.head_pitch / 2.0, "{half:?}");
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
            kind: FeltKind::Sad,
            until_us: 60 * S,
        }));
        // Never glad and low at once: glad goes, then low comes.
        let mut saw_low_while_glad = false;
        let mut now = 3 * S + 20_000;
        while now < 8 * S {
            let (offsets, name) = feeling.step(now, true, false, false);
            saw_low_while_glad |= name == Some("happy in the head") && offsets.head_pitch > 0.0;
            now += 20_000;
        }
        assert!(!saw_low_while_glad);
        assert_eq!(
            feeling.step(8 * S, true, false, false),
            (SAD, Some("sad in the head"))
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
            spoken
                .iter()
                .all(|step| *step == (HAPPY, Some("happy in the head"))),
            "{:?}",
            spoken.iter().find(|step| step.0 != HAPPY)
        );
        // After the words, the feeling that ended goes over two seconds.
        let (going, _) = run(&mut feeling, 11 * S + 20_000, 12 * S, true, false);
        assert!(
            going.head_pitch < 0.0 && going.head_pitch > HAPPY.head_pitch,
            "{going:?}"
        );
        let (gone, _) = run(&mut feeling, 12 * S + 20_000, 13 * S + 100_000, true, false);
        assert_eq!(gone, BodyOffsets::ZERO);
        // A feeling named while the lamp speaks comes in under the words, in
        // one eased move, no step of it larger than at rest.
        let mut later = Feeling::default();
        later.set(glad_until(60 * S));
        let seen = speak(&mut later, 0, 3 * S);
        assert_eq!(seen.last(), Some(&(HAPPY, Some("happy in the head"))));
        assert!(seen.windows(2).all(|two| {
            let step = two[0].0.head_pitch - two[1].0.head_pitch;
            (0.0..0.002).contains(&step)
        }));
        // Another named meanwhile waits for the words to end.
        later.set(Some(Felt {
            kind: FeltKind::Sad,
            until_us: 60 * S,
        }));
        let kept = speak(&mut later, 3 * S + 20_000, 4 * S);
        assert!(
            kept.iter()
                .all(|step| *step == (HAPPY, Some("happy in the head")))
        );
        // A nod while it speaks still takes the head within a quarter second.
        let mut nodded = Feeling::default();
        nodded.set(glad_until(60 * S));
        run(&mut nodded, 0, 3 * S, true, false);
        let mut now = 3 * S + 20_000;
        let mut last = (HAPPY, Some("happy in the head"));
        while now <= 3 * S + YIELD_US + 20_000 {
            last = nodded.step(now, false, true, true);
            now += 20_000;
        }
        assert_eq!(last, (BodyOffsets::ZERO, None));
    }
}
