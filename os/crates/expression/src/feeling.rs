//! The feeling in the head (Brain v3, `docs/brain-v3.md`, the amygdala's
//! row: "The feeling shows at once in the light and the head"). The
//! stream says what the lamp feels, and `mood/state` holds it with what it is
//! made of ([`Dials`]). Here the dials show in how tall the lamp holds itself
//! and how fast it gets there ([`look`]): up with energy, down without it or
//! when it pulls away (the living lamp, #12872). The body's breath and the
//! ring read the same dials, so they rise and brighten, or sink and dim,
//! together. No feeling has a look of its own by name. One of middling
//! energy keeps its height: where the lamp looks says it. The breath goes
//! on under it (`alive.rs`), and the named moves are `pai-body`'s.
//!
//! Standing at its full height the head has no room to lift (Builder 4's
//! 21:1x on #12464, 23 Dec): there a glad lamp looks as a calm one here, and
//! lowering always shows.
//!
//! It is quiet, and goes over [`OUT_US`] when the feeling ends. Another
//! feeling takes the head from where it is, with no way back to rest between
//! them. It shows only while the lamp rests or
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
use pai_msgs::{BodyOffsets, Dials, Felt, FeltKind};

/// The least pitch the head's servos follow every time: 4.5 degrees.
pub const SEEN: f64 = 0.0785;
/// How far down the head hangs when a feeling is wholly sunk, and how far up it goes at the most,
/// in radians: up is negative. The most leaves the whole breath (0.03) inside the head's limit of
/// 0.13.
const PITCH: [f32; 3] = [0.125, 0.0, -0.1];
/// How long a feeling takes to come into the head, eased: with no energy, as at rest, and with all
/// of it, a start.
const IN_S: [f32; 3] = [4.5, 1.5, 0.6];

/// How a feeling looks in the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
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

/// How a feeling made of `felt` looks: as tall as its dials say, and as quick as it has energy. A
/// height is one the head's servos follow, or none.
pub fn look(felt: Dials) -> Look {
    // To a ten-thousandth, so that the most is the most and not a hair over the head's limit.
    let pitch = (f64::from(Dials::along(felt.height(), PITCH)) * 10_000.0).round() / 10_000.0;
    Look {
        pose: height(if pitch == 0.0 {
            0.0
        } else {
            pitch.signum() * pitch.abs().max(SEEN)
        }),
        in_us: in_us(felt.energy),
    }
}

/// How long one with that energy takes to come in.
fn in_us(energy: f32) -> u64 {
    (Dials::along(energy, IN_S) * 1_000_000.0) as u64
}

/// The name a feeling adds to `expression/state`'s behaviours while it shows.
pub fn name(kind: FeltKind) -> &'static str {
    match kind {
        FeltKind::Curious => "curious in the head",
        FeltKind::Excited => "excited in the head",
        FeltKind::Happy => "happy in the head",
        FeltKind::Amused => "amused in the head",
        FeltKind::Playful => "playful in the head",
        FeltKind::Surprised => "surprised in the head",
        FeltKind::Scared => "scared in the head",
        FeltKind::Shy => "shy in the head",
        FeltKind::Sad => "sad in the head",
        FeltKind::Sleepy => "sleepy in the head",
        FeltKind::Confused => "confused in the head",
    }
}

/// It goes over this when it ends, or when the lamp no longer rests or
/// listens.
pub const OUT_US: u64 = 2_000_000;
/// It gives way this fast to a behaviour of the catalogue.
pub const YIELD_US: u64 = 250_000;
/// The most time one step may count as coming in: after a stalled loop the
/// head goes on easing in, never jumps (giving way may take the whole gap).
pub const MOST_STEP_US: u64 = 100_000;

/// A feeling as the head tells it from another: its name and what it is made of.
type Which = (FeltKind, Dials);

/// What the lamp feels, and how far it shows now.
#[derive(Clone, Debug, Default)]
pub struct Feeling {
    felt: Option<Felt>,
    /// What the head shows, coming in, held or on its way out.
    shown: Option<Which>,
    /// Where the head goes, over how long, from which pitch, and how far on it is, 0 to 1.
    goal: Option<Which>,
    over_us: u64,
    from: f64,
    share: f64,
    at_us: Option<u64>,
}

impl Feeling {
    /// What `mood/state` says the lamp feels; `None` for none,
    /// or no fresh state.
    pub fn set(&mut self, felt: Option<Felt>) {
        self.felt = felt;
    }

    fn felt_at(&self, now_us: u64) -> Option<Which> {
        self.felt
            .as_ref()
            .filter(|felt| now_us < felt.until_us)
            .map(|felt| (felt.kind, felt.dials()))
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
        let goal = if behaviour || !(may_show || speaking) {
            None
        } else if speaking
            && self
                .shown
                .is_some_and(|which| look(which.1).pose != BodyOffsets::ZERO)
        {
            // Under the lamp's own words none goes: held, or left where it was on its way out.
            if self.goal.is_none() && self.shown != self.felt_at(now_us) {
                return self.shape();
            }
            self.shown
        } else {
            self.felt_at(now_us)
        };
        let over_us = match goal {
            // Slow under its own words: a quick one is loud enough to cut them.
            Some((_, dials)) if speaking => look(dials).in_us.max(in_us(0.5)),
            Some((_, dials)) => look(dials).in_us,
            None if behaviour => YIELD_US,
            None => OUT_US,
        };
        let hurried = goal.is_none() && self.shown.is_some() && over_us < self.over_us;
        if goal != self.goal || hurried {
            // From where the head is now, straight to the next.
            self.from = self.pitch();
            (self.goal, self.over_us, self.share) = (goal, over_us, 0.0);
        }
        if goal.is_some() {
            self.shown = goal;
        }
        if self.over_us > 0 {
            let since = if goal.is_some() {
                since.min(MOST_STEP_US)
            } else {
                since
            };
            self.share = (self.share + since as f64 / self.over_us as f64).min(1.0);
        }
        if goal.is_none() && self.share == 1.0 {
            self.shown = None;
        }
        self.shape()
    }

    /// The offsets and name for what shows now.
    fn shape(&self) -> (BodyOffsets, Option<&'static str>) {
        let named = self.shown.filter(|_| self.share > 0.0);
        (height(self.pitch()), named.map(|(kind, _)| name(kind)))
    }

    /// Whether the head shows what is felt at `now_us`, so the ring may show
    /// it too (`glow.rs`).
    pub fn shows(&self, now_us: u64) -> bool {
        self.goal.is_some() && self.goal == self.felt_at(now_us) && self.share > 0.0
    }

    /// The head's pitch for what shows now.
    fn pitch(&self) -> f64 {
        let to = self
            .goal
            .map_or(0.0, |(_, dials)| look(dials).pose.head_pitch);
        let weight = crate::catalogue::ease(self.share);
        if weight == 1.0 {
            to
        } else {
            self.from + (to - self.from) * weight
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    fn of(kind: FeltKind) -> Look {
        look(kind.dials())
    }

    /// How the head is held with it.
    fn held(kind: FeltKind) -> BodyOffsets {
        of(kind).pose
    }

    fn glad_until(until_us: u64) -> Option<Felt> {
        Some(Felt::named(FeltKind::Happy, until_us))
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
        let (early, name) = run(&mut feeling, 0, S / 4, true, false);
        assert!(
            early.head_pitch < 0.0 && early.head_pitch > held(FeltKind::Happy).head_pitch / 2.0,
            "{early:?}"
        );
        assert_eq!(name, Some("happy in the head"));
        let (stays, _) = run(&mut feeling, S / 4 + 20_000, 5 * S, true, false);
        assert_eq!(stays, held(FeltKind::Happy));
        // The hold ends at 20 s: it goes over two seconds, not at once.
        let (going, _) = run(&mut feeling, 5 * S + 20_000, 21 * S, true, false);
        assert!(going.head_pitch < 0.0, "{going:?}");
        let (gone, name) = run(&mut feeling, 21 * S + 20_000, 23 * S, true, false);
        assert_eq!((gone, name), (BodyOffsets::ZERO, None));
    }

    /// Whatever a feeling is made of, it changes the lamp's height and nothing else, by what the
    /// servos follow and inside the head's own limit (0.13 up or down, the product's settings), up
    /// with more energy and never up when it pulls away.
    #[test]
    fn any_dials_change_the_lamps_height_and_nothing_else() {
        let steps = |from: i8| (from..=10).map(|step| f32::from(step) / 10.0);
        for direction in steps(-10) {
            let mut last = f64::MIN;
            for energy in steps(0) {
                let dials = Dials {
                    energy,
                    warmth: 0.0,
                    direction,
                };
                let shown = look(dials);
                let up = -shown.pose.head_pitch;
                assert_eq!(shown.pose, height(-up), "{dials:?}");
                assert!(up == 0.0 || (SEEN..0.13).contains(&up.abs()), "{dials:?}");
                assert!(up >= last, "{dials:?} is lower than with less energy");
                assert!(direction > -0.5 || up <= 0.0, "{dials:?} pulls away, up");
                assert!((600_000..=4_500_000).contains(&shown.in_us), "{dials:?}");
                last = up;
            }
        }
        for (kind, named) in FeltKind::NAMED {
            assert_eq!(name(kind), format!("{named} in the head"));
        }
    }

    #[test]
    fn the_named_feelings_stand_as_the_design_says() {
        use FeltKind::*;
        for (kinds, up) in [
            (&[Happy, Excited, Amused, Playful][..], 1.0),
            (&[Curious, Confused][..], 0.0),
            (&[Sad, Sleepy, Shy, Scared, Surprised][..], -1.0),
        ] {
            for kind in kinds {
                let pitch = held(*kind).head_pitch;
                assert_eq!(
                    if pitch == 0.0 { 0.0 } else { -pitch.signum() },
                    up,
                    "{kind:?}"
                );
            }
        }
        assert!(of(Excited).in_us < of(Happy).in_us && of(Happy).in_us < of(Sad).in_us);
        assert!(of(Scared).in_us < S && of(Surprised).in_us < S);
    }

    /// Curious and confused hold no height, so the next feeling doesn't wait
    /// for them: joy is in 1.5 s after it is named, in the middle of the
    /// lamp's words as at rest, and a fright within 0.6 s.
    #[test]
    fn a_feeling_that_moves_nothing_makes_way_at_once() {
        for before in [FeltKind::Curious, FeltKind::Confused] {
            for speaking in [false, true] {
                for kind in [FeltKind::Happy, FeltKind::Scared] {
                    let quick = of(kind).in_us;
                    let over_us = if speaking {
                        quick.max(in_us(0.5))
                    } else {
                        quick
                    } + 20_000;
                    let felt = |kind| Some(Felt::named(kind, 90 * S));
                    let mut feeling = Feeling::default();
                    feeling.set(felt(before));
                    run(&mut feeling, 0, 3 * S, true, false);
                    feeling.set(felt(kind));
                    let mut shown = (BodyOffsets::ZERO, None);
                    for now in (3 * S + 20_000..=3 * S + over_us).step_by(20_000) {
                        shown = feeling.step(now, !speaking, false, speaking);
                        assert!(feeling.shows(now), "{before:?} then {kind:?}");
                    }
                    assert_eq!(shown, (held(kind), Some(name(kind))));
                }
            }
        }
    }

    /// Sadness sinks slowly, and a fright is down within a second.
    #[test]
    fn sadness_sinks_slowly_and_a_fright_at_once() {
        for kind in [FeltKind::Sad, FeltKind::Scared] {
            let in_us = of(kind).in_us;
            let mut feeling = Feeling::default();
            feeling.set(Some(Felt::named(kind, 90 * S)));
            let (half, _) = run(&mut feeling, 0, in_us / 2, true, false);
            assert!((half.head_pitch - held(kind).head_pitch / 2.0).abs() < 0.006);
            let (down, _) = run(
                &mut feeling,
                in_us / 2 + 20_000,
                in_us + 60_000,
                true,
                false,
            );
            assert_eq!(down, held(kind));
        }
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
        let (back, _) = run(&mut feeling, 4 * S, 4 * S + 100_000, true, false);
        assert!(
            back.head_pitch < 0.0 && back.head_pitch > held(FeltKind::Happy).head_pitch / 4.0,
            "{back:?}"
        );
        run(&mut feeling, 4 * S + 120_000, 7 * S, true, false);
        // Thinking (may not show, not speaking): half a second later it is
        // still mostly there, two seconds later gone.
        let (half, _) = run(&mut feeling, 7 * S + 20_000, 7 * S + S / 2, false, false);
        assert!(
            half.head_pitch < held(FeltKind::Happy).head_pitch / 2.0,
            "{half:?}"
        );
        let (gone, _) = run(
            &mut feeling,
            7 * S + S / 2 + 20_000,
            9 * S + 20_000,
            false,
            false,
        );
        assert_eq!(gone, BodyOffsets::ZERO);
    }

    /// Sad news after glad: the head goes down from where it is, never first back to rest and
    /// stopping there, and with no jump.
    #[test]
    fn a_new_feeling_takes_the_head_from_where_it_is() {
        let mut feeling = Feeling::default();
        feeling.set(glad_until(60 * S));
        let mut last = run(&mut feeling, 0, 3 * S, true, false).0.head_pitch;
        feeling.set(Some(Felt::named(FeltKind::Sad, 60 * S)));
        let in_us = of(FeltKind::Sad).in_us;
        for now in (3 * S + 20_000..=3 * S + in_us + 20_000).step_by(20_000) {
            let (offsets, shown) = feeling.step(now, true, false, false);
            assert!((0.0..0.004).contains(&(offsets.head_pitch - last)), "{now}");
            assert_eq!(shown, Some("sad in the head"));
            last = offsets.head_pitch;
        }
        assert_eq!(last, held(FeltKind::Sad).head_pitch);
    }

    /// Its feeling over, the head is on its way out as the words begin: it stays where it is, and
    /// goes on after them.
    #[test]
    fn words_that_begin_as_a_feeling_goes_leave_the_head_where_it_is() {
        let mut feeling = Feeling::default();
        feeling.set(glad_until(3 * S));
        let (half, _) = run(&mut feeling, 0, 4 * S, true, false);
        assert!(half.head_pitch < 0.0 && half != held(FeltKind::Happy));
        for now in (4 * S + 20_000..6 * S).step_by(20_000) {
            assert_eq!(feeling.step(now, false, false, true).0, half);
        }
        let (gone, _) = run(&mut feeling, 6 * S, 8 * S, true, false);
        assert_eq!(gone, BodyOffsets::ZERO);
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
                .all(|step| *step == (held(FeltKind::Happy), Some("happy in the head"))),
            "{:?}",
            spoken.iter().find(|step| step.0 != held(FeltKind::Happy))
        );
        // After the words, the feeling that ended goes over two seconds.
        let (going, _) = run(&mut feeling, 11 * S + 20_000, 12 * S, true, false);
        assert!(
            going.head_pitch < 0.0 && going.head_pitch > held(FeltKind::Happy).head_pitch,
            "{going:?}"
        );
        let (gone, _) = run(&mut feeling, 12 * S + 20_000, 13 * S + 100_000, true, false);
        assert_eq!(gone, BodyOffsets::ZERO);
        // A feeling named while the lamp speaks comes in under the words, in
        // one eased move, no step of it larger than at rest.
        let mut later = Feeling::default();
        later.set(glad_until(60 * S));
        let seen = speak(&mut later, 0, 3 * S);
        assert_eq!(
            seen.last(),
            Some(&(held(FeltKind::Happy), Some("happy in the head")))
        );
        assert!(seen.windows(2).all(|two| {
            let step = two[0].0.head_pitch - two[1].0.head_pitch;
            (0.0..0.002).contains(&step)
        }));
        // Another named meanwhile waits for the words to end.
        later.set(Some(Felt::named(FeltKind::Sad, 60 * S)));
        let kept = speak(&mut later, 3 * S + 20_000, 4 * S);
        assert!(
            kept.iter()
                .all(|step| *step == (held(FeltKind::Happy), Some("happy in the head")))
        );
        // A nod while it speaks still takes the head within a quarter second.
        let mut nodded = Feeling::default();
        nodded.set(glad_until(60 * S));
        run(&mut nodded, 0, 3 * S, true, false);
        let mut now = 3 * S + 20_000;
        let mut last = (held(FeltKind::Happy), Some("happy in the head"));
        while now <= 3 * S + YIELD_US + 20_000 {
            last = nodded.step(now, false, true, true);
            now += 20_000;
        }
        assert_eq!(last, (BodyOffsets::ZERO, None));
    }
}
