//! The rhythm of a feeling (the PM's 22:30 on #12464, 23 Dec): the base sways
//! slowly from side to side for as long as the lamp feels something, quick
//! when lively, slow and small when low, at rest and while it listens. Before,
//! a feeling was one move and then a still pose.
//!
//! **In the base alone.** A standing head is already near the top of its
//! reach, its servos stop short of moves under 3 degrees (`feeling.rs`), and
//! the listening pose and a feeling's tilt already fill its roll. `pai-body`
//! turns the base of a lamp that stands, and drops all of this while an app
//! holds the body or any move plays.
//!
//! **It comes and goes with the feeling** ([`crate::feeling::Feeling::showing`]):
//! it takes up from the middle once the feeling's wiggle is over, and gives way
//! to a nod as the feeling does.
//!
//! **While the lamp speaks it stops where it is.** Speech has its own sway
//! (`speaking.rs`), and the lamp's own movement under its words has cut its
//! answers (the PM on #11876, 20 Dec). It slows to a stop and takes up again
//! from there, so words never begin with a turn back to the middle.
//!
//! No two sways are quite the same size ([`SWELL`]), so that it doesn't read
//! as a metronome. Nothing is random. The sizes are authored, to be looked at
//! on a lamp.
use pai_msgs::FeltKind;
use std::f64::consts::TAU;

/// How a feeling sways: the most the base turns to each side (radians), and
/// how long a sway to both sides and back takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sway {
    pub most: f64,
    pub period_us: u64,
}

/// The sway of `kind`: 4 degrees to each side every 2.2 s when lively, 3.4
/// every 3.5 s when glad, 3.2 every 5 s when curious, 2.9 every 7 s when low.
///
/// None is smaller, since the base's servo loses the first 12 to 15 counts of
/// a turn: over three sessions on the main test lamp (23 Dec) it made none of
/// a turn of up to 12 counts, 0.4 of one of 20 to 28, 0.6 of one of 36 to 50
/// and 0.8 of one of 50 to 80 (at the median). The smallest sway here, low's
/// at its least ([`SWELL`]), is 49 counts from side to side.
pub fn sway_of(kind: FeltKind) -> Sway {
    let (most, period_us) = match kind {
        FeltKind::Lively => (0.07, 2_200_000),
        FeltKind::Glad => (0.06, 3_500_000),
        FeltKind::Curious => (0.055, 5_000_000),
        FeltKind::Low => (0.05, 7_000_000),
    };
    Sway { most, period_us }
}

/// The smallest sway, as a share of the largest, and how many sways one swell
/// from large to small and back takes: not a whole number, so that the turns
/// don't repeat.
pub const SWELL: (f64, f64) = (0.75, 3.3);
/// It takes up its pace, or slows to a stop, over this.
pub const PACE_US: u64 = 600_000;
/// The most time one step may count: after a stalled loop it goes on from
/// where it was, never jumps.
const MOST_STEP_US: u64 = 100_000;

/// Where the sway is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rhythm {
    kind: Option<FeltKind>,
    /// Sways made so far, and how fast it goes now, as a share of its pace.
    sways: f64,
    pace: f64,
    at_us: Option<u64>,
}

impl Rhythm {
    /// The base's turn at `now_us`, in radians. `showing`: the feeling the
    /// head shows and how much of it; `moves`: the lamp rests or listens and
    /// the feeling's wiggle is over.
    pub fn step(&mut self, now_us: u64, showing: Option<(FeltKind, f64)>, moves: bool) -> f64 {
        let since = self
            .at_us
            .map_or(0, |at| now_us.saturating_sub(at))
            .min(MOST_STEP_US) as f64;
        self.at_us = Some(now_us);
        let Some((kind, share)) = showing else {
            (self.kind, self.sways, self.pace) = (None, 0.0, 0.0);
            return 0.0;
        };
        if self.kind != Some(kind) {
            (self.kind, self.sways, self.pace) = (Some(kind), 0.0, 0.0);
        }
        let change = since / PACE_US as f64;
        self.pace = if moves {
            (self.pace + change).min(1.0)
        } else {
            (self.pace - change).max(0.0)
        };
        let sway = sway_of(kind);
        self.sways += self.pace * since / sway.period_us as f64;
        let (least, every) = SWELL;
        let swell = least + (1.0 - least) * (0.5 + 0.5 * (TAU * self.sways / every).cos());
        sway.most * share * swell * (TAU * self.sways).sin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;
    const TICK: u64 = 20_000;
    const KINDS: [FeltKind; 4] = [
        FeltKind::Lively,
        FeltKind::Glad,
        FeltKind::Curious,
        FeltKind::Low,
    ];

    /// The base at each tick from `from` until `to`.
    fn run(
        rhythm: &mut Rhythm,
        (from, to): (u64, u64),
        showing: Option<(FeltKind, f64)>,
        moves: bool,
    ) -> Vec<f64> {
        (from..to)
            .step_by(TICK as usize)
            .map(|now| rhythm.step(now, showing, moves))
            .collect()
    }

    /// The largest turn of each side in turn: one for each half sway.
    fn peaks(turns: &[f64]) -> Vec<f64> {
        let mut peaks = vec![0.0_f64];
        for turn in turns {
            let last = peaks.last_mut().unwrap();
            if *turn * *last < 0.0 {
                peaks.push(*turn);
            } else if turn.abs() > last.abs() {
                *last = *turn;
            }
        }
        peaks
    }

    #[test]
    fn every_feeling_sways_to_both_sides_for_as_long_as_it_lasts() {
        for kind in KINDS {
            let sway = sway_of(kind);
            let turns = run(
                &mut Rhythm::default(),
                (0, 120 * S),
                Some((kind, 1.0)),
                true,
            );
            // It begins in the middle, and still sways two minutes on.
            assert_eq!(turns[0], 0.0);
            let peaks = peaks(&turns);
            let sides = 2 * 120 * S / sway.period_us;
            assert!(
                (peaks.len() as u64).abs_diff(sides) <= 2,
                "{kind:?}: {} sides in two minutes, not {sides}",
                peaks.len()
            );
            let whole = &peaks[1..peaks.len() - 1];
            assert!(
                whole
                    .iter()
                    .all(|at| at.abs() <= sway.most && at.abs() >= 0.5 * sway.most),
                "{kind:?}: {whole:?}"
            );
            // Not a metronome: one swell holds sways of different sizes.
            let sizes = whole.iter().take(7).map(|at| at.abs());
            let (low, high) = sizes.fold((f64::MAX, 0.0_f64), |(low, high), at| {
                (low.min(at), high.max(at))
            });
            assert!(high - low > 0.15 * sway.most, "{kind:?}: {low} to {high}");
        }
    }

    /// Even the smallest sway is one the base's servo makes more than half of:
    /// 45 counts or more from side to side.
    #[test]
    fn the_smallest_sway_is_large_enough_to_be_seen() {
        for kind in KINDS {
            let least = 2.0 * SWELL.0 * sway_of(kind).most * 4_096.0 / TAU;
            assert!(least >= 45.0, "{kind:?}: {least}");
        }
    }

    /// Livelier is larger and quicker, and none is quicker than the servos'
    /// slowest pace, 300 counts a second, or past the product's own limit.
    #[test]
    fn a_livelier_feeling_sways_more_and_quicker_and_the_base_can_follow() {
        for two in KINDS.windows(2) {
            let (more, less) = (sway_of(two[0]), sway_of(two[1]));
            assert!(more.most > less.most && more.period_us < less.period_us);
        }
        for kind in KINDS {
            assert!(sway_of(kind).most <= 0.1);
            let turns = run(&mut Rhythm::default(), (0, 60 * S), Some((kind, 1.0)), true);
            let quickest = turns
                .windows(2)
                .map(|two| (two[1] - two[0]).abs() * 4_096.0 / TAU * 50.0)
                .fold(0.0, f64::max);
            assert!(quickest < 300.0, "{kind:?}: {quickest} counts a second");
        }
    }

    /// As the lamp begins to speak it slows to a stop where it is, stays
    /// there for the words, and takes up again from there.
    #[test]
    fn it_stops_where_it_is_for_the_lamps_words_and_goes_on_after_them() {
        let mut rhythm = Rhythm::default();
        let glad = Some((FeltKind::Glad, 1.0));
        let before = run(&mut rhythm, (0, 5 * S), glad, true);
        let spoken = run(&mut rhythm, (5 * S, 9 * S), glad, false);
        let still = &spoken[(PACE_US / TICK) as usize + 1..];
        assert!(still.iter().all(|at| *at == still[0]), "{still:?}");
        assert!(still[0].abs() > 0.005, "not a turn back to the middle");
        let after = run(&mut rhythm, (9 * S, 14 * S), glad, true);
        assert!(peaks(&after).len() >= 2, "{after:?}");
        let all: Vec<f64> = [before, spoken, after].concat();
        assert!(all.windows(2).all(|two| (two[1] - two[0]).abs() < 0.003));
    }

    /// It is as large as the feeling shows, and a feeling that has gone or
    /// changed begins again from the middle.
    #[test]
    fn it_goes_with_the_feeling_and_begins_again_from_the_middle() {
        let mut half = Rhythm::default();
        let mut whole = Rhythm::default();
        for now in (0..4 * S).step_by(TICK as usize) {
            let (half, whole) = (
                half.step(now, Some((FeltKind::Glad, 0.5)), true),
                whole.step(now, Some((FeltKind::Glad, 1.0)), true),
            );
            assert!((2.0 * half - whole).abs() < 1e-12);
        }
        assert_eq!(whole.step(4 * S, None, true), 0.0);
        let again = run(
            &mut whole,
            (4 * S + TICK, 5 * S),
            Some((FeltKind::Low, 1.0)),
            true,
        );
        assert!(again[0].abs() < 0.001, "{}", again[0]);
    }
}
