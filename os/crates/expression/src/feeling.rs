//! The feeling in the head (Brain v3, `docs/brain-v3.md`, the amygdala's
//! row: "The feeling shows at once in the light and the head"). The
//! stream names what the lamp feels, and `mood/state` holds it. Here that shows
//! in how the head and the base are held, one [`Look`] for each feeling
//! ([`look`]), and in how deep the lamp's breath goes ([`Feeling::breath`]). The
//! rhythm that plays on under it, and the named moves, are `pai-body`'s.
//!
//! **A feeling that lifts the lamp begins with a wiggle** ([`wiggle`]): the
//! base turns a little from side to side, once for each time the feeling is
//! named anew, larger, quicker and longer when excited. The head can't always
//! lift: standing at its full height it is already at the top of its reach
//! (Builder 4's 21:1x on #12464, 23 Dec), and the base always has room.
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
/// How the lamp turns from side to side as a feeling comes in: how far the
/// base goes to each side (radians), how long one side to side and back
/// takes, and how many.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sway {
    pub most: f64,
    pub period_us: u64,
    pub times: u32,
}

/// How a feeling looks in the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The name it adds to `expression/state`'s behaviours while it shows.
    pub name: &'static str,
    /// How the head and the base are held while it lasts.
    pub pose: BodyOffsets,
    /// How deep the lamp's breath goes, as a share of its own.
    pub breath: f64,
    /// How long it takes to come in.
    pub in_us: u64,
    /// The sway it begins with, if it has one. The body follows a turn this
    /// quick at about two thirds of its size and under its slowest
    /// `--speed` (300 counts a second), so happy shows about 2.8 degrees to
    /// each side and excited 3.4.
    pub sway: Option<Sway>,
}

/// The base's turn, the head's tilt and its pitch (up is negative), in
/// radians.
const fn held(base_yaw: f64, head_roll: f64, head_pitch: f64) -> BodyOffsets {
    BodyOffsets {
        base_yaw,
        shoulder: 0.0,
        elbow: 0.0,
        head_roll,
        head_pitch,
    }
}

/// Happy: the head higher (a negative pitch lifts it, as
/// `alive::LOOK_UP` does) and tilted a touch, the shape of the lean into a
/// hand (`alive::LEAN`): 4.9 and 3.4 degrees.
pub const HAPPY: BodyOffsets = held(0.0, 0.06, -0.085);
/// Excited: the head higher and straight, with the deep breath over it.
pub const EXCITED: BodyOffsets = held(0.0, 0.0, -0.08);
/// Curious: the head cocked to the other side from happy's and no lift, as
/// a dog tilts its head at something new.
pub const CURIOUS: BodyOffsets = held(0.0, -0.06, 0.0);
/// Sad: the head lower, 5.4 degrees: a head that hangs.
pub const SAD: BodyOffsets = held(0.0, 0.0, 0.095);

/// The deepest breath any feeling asks: with the idle layer's own size at
/// its most, still inside that layer's bounds (`alive::Breath::check`).
pub const BREATH_DEEPEST: f64 = 1.5;

/// How each feeling looks. Each lifts, lowers, tilts or turns the lamp by
/// what its servos follow, and each differs from the others with the head's
/// lift taken away, which a lamp standing at its full height hasn't. How
/// deep the breath goes doesn't leave the lamp; its pace does (`mood/state`),
/// and says nothing of the sad ones (`pai-thought`'s `rest.rs`).
pub fn look(kind: FeltKind) -> Look {
    let sway = |most, period_us, times| {
        Some(Sway {
            most,
            period_us,
            times,
        })
    };
    let (name, pose, breath, in_us, sway) = match kind {
        FeltKind::Curious => ("curious in the head", CURIOUS, 1.0, IN_US, None),
        FeltKind::Excited => (
            "excited in the head",
            EXCITED,
            BREATH_DEEPEST,
            IN_US,
            sway(0.1, 1_100_000, 4),
        ),
        FeltKind::Happy => (
            "happy in the head",
            HAPPY,
            1.0,
            IN_US,
            sway(0.07, 1_400_000, 2),
        ),
        // Cocked, and wagging: small and quick.
        FeltKind::Playful => (
            "playful in the head",
            held(0.0, 0.06, 0.0),
            1.25,
            IN_US,
            sway(0.08, 1_000_000, 3),
        ),
        // Turned away and sunk, looking at nothing.
        FeltKind::Bored => (
            "bored in the head",
            held(0.09, 0.0, 0.085),
            0.75,
            2 * IN_US,
            None,
        ),
        // Up at once, then still, holding its breath.
        FeltKind::Surprised => (
            "surprised in the head",
            held(0.0, 0.0, -0.11),
            0.4,
            600_000,
            None,
        ),
        // Bent toward them, a little to one side.
        FeltKind::Caring => (
            "caring in the head",
            held(0.0, 0.045, 0.08),
            0.75,
            2 * IN_US,
            None,
        ),
        // Down, and turned to the other side from bored.
        FeltKind::Shy => ("shy in the head", held(-0.09, 0.0, 0.085), 0.5, IN_US, None),
        FeltKind::Sad => ("sad in the head", SAD, 0.5, 2 * IN_US, None),
        // Sinking as far as it goes, slower than anything else.
        FeltKind::Tired => (
            "tired in the head",
            held(0.0, 0.0, 0.125),
            0.75,
            3 * IN_US,
            None,
        ),
        // One look each way, slowly, with the head cocked and drawn down.
        FeltKind::Confused => (
            "confused in the head",
            held(0.0, -0.06, 0.08),
            1.0,
            IN_US,
            sway(0.1, 2_800_000, 1),
        ),
    };
    Look {
        name,
        pose,
        breath,
        in_us,
        sway,
    }
}
/// The base's turn `since_us` into the wiggle of `kind`, in radians: it
/// grows over its first half turn and dies over its last, so it begins and
/// ends at the middle. `None` once it is over.
fn wiggle(kind: FeltKind, since_us: u64) -> Option<f64> {
    let Sway {
        most,
        period_us,
        times,
    } = look(kind).sway?;
    let halves = 2.0 * since_us as f64 / period_us as f64;
    let whole = f64::from(2 * times);
    (halves < whole).then(|| {
        let size = halves.min(whole - halves).min(1.0);
        most * size * (std::f64::consts::PI * halves).sin()
    })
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

/// What the lamp feels, and how far it shows now.
#[derive(Clone, Debug, Default)]
pub struct Feeling {
    felt: Option<Felt>,
    shown: Option<FeltKind>,
    share: f64,
    at_us: Option<u64>,
    /// The feeling that has had its wiggle: it has another only once named
    /// anew, after none or another was.
    wiggled: Option<FeltKind>,
    /// The wiggle under way: when it began, and its share left, which goes
    /// over [`YIELD_US`] once the feeling may not show.
    wiggling: Option<(FeltKind, u64, f64)>,
}

impl Feeling {
    /// What `mood/state` says the lamp feels; `None` for none,
    /// or no fresh state.
    pub fn set(&mut self, felt: Option<Felt>) {
        self.felt = felt;
        if self.wiggled != felt.map(|felt| felt.kind) {
            self.wiggled = None;
        }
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
            if let Some(kind) = wanted.filter(|_| self.wiggled != wanted) {
                self.wiggled = wanted;
                self.wiggling = Some((kind, now_us, 1.0));
            }
            let since = since.min(MOST_STEP_US as f64);
            self.share = (self.share
                + since / wanted.map_or(IN_US, |kind| look(kind).in_us) as f64)
                .min(1.0);
        } else if !speaking
            || behaviour
            || (wanted.is_some() && self.shown == Some(FeltKind::Curious))
        {
            // Under the lamp's own words none goes, but a cocked head makes
            // way for what the words bring.
            let over = if behaviour { YIELD_US } else { OUT_US };
            self.share = (self.share - since / over as f64).max(0.0);
            if self.share == 0.0 {
                self.shown = None;
            }
        }
        if let Some((_, _, left)) = self.wiggling.as_mut().filter(|_| wanted.is_none()) {
            *left -= since / YIELD_US as f64;
        }
        let turn =
            self.wiggling
                .filter(|(_, _, left)| *left > 0.0)
                .and_then(|(kind, from, left)| {
                    wiggle(kind, now_us.saturating_sub(from)).map(|turn| turn * left)
                });
        if turn.is_none() {
            self.wiggling = None;
        }
        let (mut offsets, name) = self.shape();
        offsets.base_yaw += turn.unwrap_or(0.0);
        (offsets, name)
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
        let deep = self.shown.map_or(1.0, |kind| look(kind).breath);
        1.0 + (deep - 1.0) * crate::catalogue::ease(self.share)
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

    /// Every pose is one the servos follow, and none reaches the head's own
    /// limits (0.13 up or down, 0.065 to a side, the product's settings).
    #[test]
    fn every_feeling_is_large_enough_to_be_seen() {
        for pose in [HAPPY, EXCITED, SAD, CURIOUS] {
            assert!(
                pose == CURIOUS || (SEEN..0.13).contains(&pose.head_pitch.abs()),
                "{pose:?}"
            );
            assert!(pose.head_roll.abs() < 0.065, "{pose:?}");
        }
    }

    /// The base's turn at each planner step from `from` to `to`.
    fn turns(feeling: &mut Feeling, from: u64, to: u64, speaking: bool) -> Vec<f64> {
        (from..=to)
            .step_by(20_000)
            .map(|now| feeling.step(now, !speaking, false, speaking).0.base_yaw)
            .collect()
    }

    /// Glad and lively begin with a wiggle, at rest and under the lamp's own
    /// words: to both sides, ending at the middle, lively's larger and
    /// longer. The body can follow it: no faster than the servos' slowest
    /// pace, 300 counts a second, once its own follow has had its share.
    #[test]
    fn joy_begins_with_a_wiggle_to_both_sides_and_ends_in_the_middle() {
        for speaking in [false, true] {
            let mut sizes = Vec::new();
            for kind in [
                FeltKind::Confused,
                FeltKind::Happy,
                FeltKind::Playful,
                FeltKind::Excited,
            ] {
                let Sway {
                    most,
                    period_us,
                    times,
                } = look(kind).sway.unwrap();
                let whole = period_us * u64::from(times);
                let mut feeling = Feeling::default();
                feeling.set(Some(Felt {
                    kind,
                    until_us: 90 * S,
                }));
                let turned = turns(&mut feeling, 0, whole, speaking);
                let (low, high) = turned.iter().fold((0.0_f64, 0.0_f64), |(low, high), at| {
                    (low.min(*at), high.max(*at))
                });
                // A single sway never reaches its whole size.
                let least = if times > 1 { 0.9 } else { 0.55 } * most;
                assert!(low < -least && high > least, "{low} {high}");
                assert!(most <= 0.1, "the product's own limit");
                assert!(turned.last().unwrap().abs() < 1e-9);
                let sides = turned
                    .windows(2)
                    .filter(|two| two[0].abs() > 1e-9 && two[0] * two[1] < 0.0)
                    .count();
                assert!(sides <= 2 * times as usize, "{sides}");
                let turn = std::f64::consts::TAU / (period_us as f64 / 1e6);
                let followed = 652.0 * most * turn / (1.0 + (turn / 7.0).powi(2));
                assert!(followed < 300.0, "{kind:?}: {followed}");
                // Once: it goes on being felt, and the base stays still.
                assert!(
                    turns(&mut feeling, whole + 20_000, 60 * S, speaking)
                        .iter()
                        .all(|at| *at == 0.0)
                );
                sizes.push((most, whole));
            }
            assert_eq!(sizes[3].0, 0.1, "excited is the largest");
        }
        for kind in FeltKind::NAMED
            .map(|(kind, _)| kind)
            .into_iter()
            .filter(|kind| look(*kind).sway.is_none() && look(*kind).pose.base_yaw == 0.0)
        {
            let mut feeling = Feeling::default();
            feeling.set(Some(Felt {
                kind,
                until_us: 90 * S,
            }));
            assert!(
                turns(&mut feeling, 0, 10 * S, false)
                    .iter()
                    .all(|at| *at == 0.0)
            );
        }
    }

    /// Cocked at something new when joy is named in the middle of an answer:
    /// the joy comes in under the words, with its wiggle.
    #[test]
    fn curiosity_makes_way_for_joy_while_the_lamp_speaks() {
        let mut feeling = Feeling::default();
        feeling.set(Some(Felt {
            kind: FeltKind::Curious,
            until_us: 90 * S,
        }));
        run(&mut feeling, 0, 3 * S, true, false);
        feeling.set(glad_until(90 * S));
        let turned = turns(&mut feeling, 3 * S + 20_000, 10 * S, true);
        assert!(turned.iter().any(|at| at.abs() > 0.05));
        let held = feeling.step(10 * S + 20_000, false, false, true);
        assert_eq!(held, (HAPPY, Some("happy in the head")));
    }

    /// A nod ends a wiggle within a quarter second and it doesn't come back
    /// after; felt anew, joy has another.
    #[test]
    fn a_wiggle_gives_way_to_a_nod_and_comes_once_for_each_joy() {
        let mut feeling = Feeling::default();
        feeling.set(glad_until(90 * S));
        turns(&mut feeling, 0, S, false);
        let (nodding, _) = run(&mut feeling, S + 20_000, S + YIELD_US + 20_000, true, true);
        assert_eq!(nodding.base_yaw, 0.0);
        let after = turns(&mut feeling, S + YIELD_US + 40_000, 10 * S, false);
        assert!(after.iter().all(|at| *at == 0.0));
        feeling.set(None);
        run(&mut feeling, 10 * S + 20_000, 13 * S, true, false);
        feeling.set(glad_until(90 * S));
        let again = turns(&mut feeling, 13 * S + 20_000, 15 * S, false);
        assert!(again.iter().any(|at| at.abs() > 0.05));
    }

    /// Curious cocks the head the other way from glad and stays level; low
    /// sinks twice as slowly as joy comes in.
    #[test]
    fn curious_cocks_the_head_and_low_sinks_slowly() {
        let mut curious = Feeling::default();
        curious.set(Some(Felt {
            kind: FeltKind::Curious,
            until_us: 90 * S,
        }));
        let (held, name) = run(&mut curious, 0, 3 * S, true, false);
        assert_eq!((held, name), (CURIOUS, Some("curious in the head")));
        assert!(held.head_roll * HAPPY.head_roll < 0.0);
        let mut low = Feeling::default();
        low.set(Some(Felt {
            kind: FeltKind::Sad,
            until_us: 90 * S,
        }));
        let (half, _) = run(&mut low, 0, 3 * S / 2, true, false);
        assert!((half.head_pitch - SAD.head_pitch / 2.0).abs() < 0.003);
        assert_eq!(run(&mut low, 3 * S / 2, 4 * S, true, false).0, SAD);
    }

    #[test]
    fn low_lowers_the_head_with_a_small_breath_and_lively_lifts_it_with_a_deep_one() {
        let mut feeling = Feeling::default();
        feeling.set(Some(Felt {
            kind: FeltKind::Sad,
            until_us: 60 * S,
        }));
        assert_eq!(
            run(&mut feeling, 0, 3 * S, true, false),
            (SAD, Some("sad in the head"))
        );
        assert_eq!(feeling.breath(), 0.5);
        let mut lively = Feeling::default();
        lively.set(Some(Felt {
            kind: FeltKind::Excited,
            until_us: 60 * S,
        }));
        assert_eq!(
            run(&mut lively, 0, 5 * S, true, false),
            (EXCITED, Some("excited in the head"))
        );
        assert_eq!(lively.breath(), BREATH_DEEPEST);
        // The depth goes with the pose, a little at a time, back to its own.
        let mut last = lively.breath();
        lively.set(None);
        for step in 1..=110 {
            lively.step(5 * S + step * 20_000, true, false, false);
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
            let (offsets, _) = feeling.step(now, true, false, false);
            saw_low_while_glad |= offsets.head_roll > 0.0 && offsets.head_pitch > 0.0;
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
