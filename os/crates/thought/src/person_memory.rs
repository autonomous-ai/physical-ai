//! Whether somebody sits as they have sat before since they came: typing, leaning back, drinking, on the phone (the PM on #13392, 1 January; `Person` in
//! `os/tools/brain-counts/looks/room/room_memory.py`, and held against it by `beside_the_script.py`). The same idea as the room's memory ([`crate::room_memory`]): their own picture, where
//! the eyes have them, against every way they have been seen, by structure and never by brightness. It knows no name and no word, and goes with them.
//!
//! All of them has to be as in ONE of the ways. Each point as in any of them it was blind from the third way on: somebody else altogether was "known" 47 times of 48 (`blind.py` beside the
//! script, 1 January); no film is long enough to show that.
//!
//! What they do a second time is told as well, on the phone at 9:12 and again at 11:40, in the words of then and with no model asked (Mirror PM on #13392). How long they have sat so counts
//! only while they are seen, and what goes first of the ways is the one they haven't sat in for longest: the first one is the usual one (Reviewer 5 there).
/// The size their picture is kept in.
pub const HIGH: usize = 64;
pub const WIDE: usize = 48;
/// How far aside their picture may lie, in points: a box is never quite the same.
const OFF: usize = 4;
/// The side of a window in which two points are held against each other.
const SIDE: usize = 9;
/// What lies around their picture, so that a shift and a window never reach past the edge.
const AROUND: usize = OFF + SIDE / 2;
pub const HIGH_AROUND: usize = HIGH + 2 * AROUND;
pub const WIDE_AROUND: usize = WIDE + 2 * AROUND;
/// So that two empty spots are alike, whatever their grain.
const FLAT: f32 = 60.0;
/// How alike a point is to one that is known.
const LIKE: f32 = 0.55;
/// How much of them has to be unlike each way by itself.
const MUCH: f32 = 0.3;
/// For how long, in seconds: what they pass through is no way to sit.
const REST_S: f32 = 2.5;
/// From how long a gap between two pictures of them on nobody has seen how they sat meanwhile, in seconds.
const GAP_S: f32 = 3.0;
/// The most ways it remembers.
const KEEP: usize = 40;
/// How much their box may have changed its shape, as a logarithm: who has stood up is another shape.
const SHAPE: f32 = 0.35;

struct Way {
    /// Its number, and when they were last seen so.
    number: u64,
    seen_us: u64,
    grey: Vec<f32>,
    mean: Vec<f32>,
    spread: Vec<f32>,
    shape: f32,
}

/// Whether they are seen for the first time, in a way that is new, or in another than last that they have sat in before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sits {
    First,
    New,
    Back,
}

/// One person, since they came.
#[derive(Default)]
pub struct Person {
    ways: Vec<Way>,
    unlike_s: f32,
    at_us: Option<u64>,
    /// The way they sit, and for how long they haven't been as that, moving or not: who does a thing again moves as much as the first time, and that counts for a new way too. Only the time in
    /// that one other way found 9 of 32 deeds a second time, this 27 (core-loop-m2 on #13392).
    now: u64,
    away_s: f32,
    /// Which way the picture before was as: one that they only pass through isn't named, as "back" is told in its words (Reviewer 5 there).
    last: Option<u64>,
    numbers: u64,
}

/// Their picture out of one that is so high and so wide, a byte a point: `edges` from the left, from the top, how wide, how high, in shares of it. With what lies around them.
pub fn cut(grey: &[u8], high: usize, wide: usize, [left, top, across, down]: [f32; 4]) -> Vec<u8> {
    let step = |long: f32, size: usize, points: usize| long.max(0.05) * size as f32 / points as f32;
    let (right, below) = (step(across, wide, WIDE), step(down, high, HIGH));
    let (x0, y0) = (
        left * wide as f32 - right * AROUND as f32,
        top * high as f32 - below * AROUND as f32,
    );
    let at = |row: isize, column: isize| {
        let row = row.clamp(0, high as isize - 1) as usize;
        let column = column.clamp(0, wide as isize - 1) as usize;
        f32::from(grey[row * wide + column])
    };
    let point = |n: usize| {
        let y = y0 + below * (n / WIDE_AROUND) as f32;
        let x = x0 + right * (n % WIDE_AROUND) as f32;
        let (row, column) = (y.floor(), x.floor());
        let (lower, further) = (y - row, x - column);
        let (row, column) = (row as isize, column as isize);
        let line = |row| at(row, column) * (1.0 - further) + at(row, column + 1) * further;
        (line(row) * (1.0 - lower) + line(row + 1) * lower).round() as u8
    };
    (0..HIGH_AROUND * WIDE_AROUND).map(point).collect()
}

impl Person {
    /// Their picture taken at `at_us`, as [`cut`] gives it, in a box so many times as high as it is wide.
    pub fn sees(&mut self, at_us: u64, picture: &[u8], tall: f32) -> Option<Sits> {
        let way = Way::of(picture, tall.max(f32::MIN_POSITIVE).ln());
        let mut since_s = (self.at_us).map_or(0.0, |was| at_us.saturating_sub(was) as f32 / 1e6);
        self.at_us = Some(at_us);
        if since_s > GAP_S {
            since_s = 0.0;
            self.unlike_s = 0.0;
            self.away_s = 0.0;
        }
        if self.ways.is_empty() {
            self.remembers(at_us, way);
            return Some(Sits::First);
        }
        let Some(as_was) = self.is_as(&way) else {
            self.last = None;
            self.away_s += since_s;
            self.unlike_s += since_s;
            if self.unlike_s < REST_S {
                return None;
            }
            self.unlike_s = 0.0;
            self.remembers(at_us, way);
            return Some(Sits::New);
        };
        self.unlike_s = 0.0;
        self.ways[as_was].seen_us = at_us;
        let number = self.ways[as_was].number;
        let is_twice = self.last.replace(number) == Some(number);
        if number == self.now {
            self.away_s = 0.0;
            return None;
        }
        self.away_s += since_s;
        if self.away_s < REST_S || !is_twice {
            return None;
        }
        (self.now, self.away_s) = (number, 0.0);
        Some(Sits::Back)
    }

    /// Which of the known ways it is as, if as one of them: the way they sit, or else the one it is most like, as "back" is told in its words.
    fn is_as(&self, way: &Way) -> Option<usize> {
        // By how they sit, and not by the way seen last: one poor picture that fits another as well would make that the last, and a "back" of nothing (Reviewer 5 on #13392).
        let mut order: Vec<usize> = (0..self.ways.len()).collect();
        order.sort_by_key(|at| self.ways[*at].number != self.now);
        let (mut is, mut least) = (None, MUCH);
        for at in order {
            if (self.ways[at].shape - way.shape).abs() > SHAPE {
                continue;
            }
            let mut alike = vec![f32::MIN; HIGH * WIDE];
            way.holds_against(&self.ways[at], &mut alike);
            let unlike =
                alike.iter().filter(|like| **like < LIKE).count() as f32 / alike.len() as f32;
            if unlike < least {
                (is, least) = (Some(at), unlike);
                if self.ways[at].number == self.now {
                    break;
                }
            }
        }
        is
    }

    fn remembers(&mut self, at_us: u64, mut way: Way) {
        self.numbers += 1;
        (way.number, way.seen_us) = (self.numbers, at_us);
        (self.now, self.away_s) = (way.number, 0.0);
        self.ways.push(way);
        if self.ways.len() > KEEP {
            let longest = (0..self.ways.len()).min_by_key(|at| self.ways[*at].seen_us);
            longest.map(|at| self.ways.remove(at));
        }
    }
}

impl Way {
    fn of(picture: &[u8], shape: f32) -> Self {
        let points: Vec<f32> = picture.iter().map(|point| f32::from(*point)).collect();
        let grey = softened(&points);
        let mean = boxed(&grey);
        let squares: Vec<f32> = grey.iter().map(|at| at * at).collect();
        let spread = (boxed(&squares).iter().zip(&mean))
            .map(|(square, mean)| (square - mean * mean).max(0.0))
            .collect();
        Self {
            number: 0,
            seen_us: 0,
            grey,
            mean,
            spread,
            shape,
        }
    }

    /// Raises `known` to how alike each point is to that one, up to [`OFF`] aside.
    fn holds_against(&self, other: &Self, known: &mut [f32]) {
        let mut both = vec![0.0_f32; HIGH_AROUND * WIDE_AROUND];
        for down in (0..=2 * OFF).step_by(2) {
            for right in (0..=2 * OFF).step_by(2) {
                // What stands at `at` here stands so far aside there, none of it past the edge.
                let there = |at: usize| {
                    (at + down * WIDE_AROUND + right).wrapping_sub(OFF * WIDE_AROUND + OFF)
                };
                for (at, both) in both.iter_mut().enumerate() {
                    *both = other
                        .grey
                        .get(there(at))
                        .map_or(0.0, |there| self.grey[at] * there);
                }
                let boxed = boxed(&both);
                for (point, known) in known.iter_mut().enumerate() {
                    let at = (point / WIDE + AROUND) * WIDE_AROUND + point % WIDE + AROUND;
                    let there = there(at);
                    let together = boxed[at] - self.mean[at] * other.mean[there];
                    let alike =
                        (2.0 * together + FLAT) / (self.spread[at] + other.spread[there] + FLAT);
                    *known = known.max(alike);
                }
            }
        }
    }
}

/// Each point with a quarter of those beside it; past the rim lies what lies before it.
fn softened(points: &[f32]) -> Vec<f32> {
    let weighs = |before: f32, at: f32, behind: f32| 0.25 * before + 0.5 * at + 0.25 * behind;
    let beside = |at: usize, size: usize| {
        (
            at.abs_diff(1),
            if at + 1 == size { size - 2 } else { at + 1 },
        )
    };
    let along: Vec<f32> = (0..points.len())
        .map(|at| {
            let row = at / WIDE_AROUND * WIDE_AROUND;
            let (before, behind) = beside(at % WIDE_AROUND, WIDE_AROUND);
            weighs(points[row + before], points[at], points[row + behind])
        })
        .collect();
    (0..points.len())
        .map(|at| {
            let column = at % WIDE_AROUND;
            let (before, behind) = beside(at / WIDE_AROUND, HIGH_AROUND);
            let of = |row: usize| along[row * WIDE_AROUND + column];
            weighs(of(before), along[at], of(behind))
        })
        .collect()
}

/// The mean of the window about each point that has all of it; nothing nearer to the rim, where nobody asks.
fn boxed(points: &[f32]) -> Vec<f32> {
    let half = SIDE / 2;
    let mut along = vec![0.0_f64; points.len()];
    for row in 0..HIGH_AROUND {
        let line = &points[row * WIDE_AROUND..][..WIDE_AROUND];
        let mut sum: f64 = line[..SIDE].iter().map(|at| f64::from(*at)).sum();
        for column in half..WIDE_AROUND - half {
            along[row * WIDE_AROUND + column] = sum;
            if let Some(comes) = line.get(column + half + 1) {
                sum += f64::from(*comes) - f64::from(line[column - half]);
            }
        }
    }
    let mut out = vec![0.0_f32; points.len()];
    for column in half..WIDE_AROUND - half {
        let of = |row: usize| along[row * WIDE_AROUND + column];
        let mut sum: f64 = (0..SIDE).map(of).sum();
        for row in half..HIGH_AROUND - half {
            out[row * WIDE_AROUND + column] = (sum / (SIDE * SIDE) as f64) as f32;
            if row + half + 1 < HIGH_AROUND {
                sum += of(row + half + 1) - of(row - half);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody, as large soft shapes: another `seed`, another way to sit.
    fn sits(seed: usize) -> Vec<u8> {
        // Mixed well: a regular pattern is itself again once it is moved or turned.
        let shape = |row: usize, column: usize| {
            let mixed = (row * 73 + column * 1_009 + seed * 9_176 + 1) as u32;
            let mixed = (mixed ^ (mixed >> 7)).wrapping_mul(2_654_435_761);
            ((mixed ^ (mixed >> 15)).wrapping_mul(2_246_822_519) >> 24) as f32
        };
        (0..HIGH_AROUND * WIDE_AROUND)
            .map(|at| {
                let (y, x) = (
                    (at / WIDE_AROUND) as f32 / 12.0,
                    (at % WIDE_AROUND) as f32 / 12.0,
                );
                let (row, column, down, right) = (y as usize, x as usize, y.fract(), x.fract());
                let line =
                    |row| shape(row, column) * (1.0 - right) + shape(row, column + 1) * right;
                (line(row) * (1.0 - down) + line(row + 1) * down) as u8
            })
            .collect()
    }

    fn says(them: &mut Person, second: &mut u64, picture: &[u8], times: usize) -> Vec<Sits> {
        let mut said = Vec::new();
        for _ in 0..times {
            *second += 1;
            said.extend(them.sees(*second * 1_000_000, picture, 1.6));
        }
        said
    }

    #[test]
    fn a_way_to_sit_is_new_once() {
        let (mut them, mut second) = (Person::default(), 0);
        let (one, two) = (sits(0), sits(1));
        assert_eq!(says(&mut them, &mut second, &one, 6), [Sits::First]);
        assert_eq!(says(&mut them, &mut second, &two, 2), [], "in passing");
        assert_eq!(says(&mut them, &mut second, &one, 4), []);
        assert_eq!(says(&mut them, &mut second, &two, 6), [Sits::New]);
        // Both are known, and each going back is told once.
        assert_eq!(says(&mut them, &mut second, &one, 6), [Sits::Back]);
        assert_eq!(says(&mut them, &mut second, &one, 6), []);
        assert_eq!(says(&mut them, &mut second, &two, 2), [], "in passing");
        assert_eq!(says(&mut them, &mut second, &one, 1), []);
        assert_eq!(says(&mut them, &mut second, &two, 6), [Sits::Back]);
        assert_eq!(says(&mut them, &mut second, &one, 6), [Sits::Back]);
        // Turned down, the lamp shows them darker, and that is all.
        let dark: Vec<u8> = one.iter().map(|point| point / 2 + 20).collect();
        assert_eq!(says(&mut them, &mut second, &dark, 6), []);
    }

    /// The lamp looks away for a minute: nobody saw how they sat, and an arm in passing right behind it is no way to sit.
    #[test]
    fn what_nobody_saw_is_no_rest() {
        let (mut them, mut second) = (Person::default(), 0);
        let (one, two) = (sits(0), sits(1));
        says(&mut them, &mut second, &one, 3);
        assert_eq!(says(&mut them, &mut second, &two, 1), []);
        second += 60;
        assert_eq!(says(&mut them, &mut second, &two, 1), []);
        assert_eq!(says(&mut them, &mut second, &two, 4), [Sits::New]);
    }

    /// They sit in more ways than it keeps, and type in between: typing is never forgotten.
    #[test]
    fn the_usual_way_stays() {
        let (mut them, mut second, typing) = (Person::default(), 0, sits(0));
        says(&mut them, &mut second, &typing, 2);
        for seed in 0..KEEP as u64 + 3 {
            // Each way another: its number stands for it, as drawn ones would grow alike.
            them.remembers(second * 1_000_000, Way::of(&sits(1), 5.0 + seed as f32));
            says(&mut them, &mut second, &typing, 1);
        }
        assert_eq!(them.ways.len(), KEEP);
        assert!(
            them.ways.iter().any(|way| way.number == 1),
            "the first one, and the usual"
        );
    }

    /// Many ways known don't add up to all there are: one that is another can still be new.
    #[test]
    fn it_does_not_grow_blind() {
        let mut them = Person::default();
        for seed in 0..10 {
            them.remembers(1 + seed as u64, Way::of(&sits(seed), 0.5));
        }
        // Drawn ones have little in them and are often alike by chance: this only guards that it isn't blind, 0 of 20 as it was. How well it sees `blind.py` counts, on people: 44 of 48.
        let new = (10..30).filter(|other| them.is_as(&Way::of(&sits(*other), 0.5)).is_none());
        let new = new.count();
        assert!(new >= 7, "{new} of 20");
        assert_eq!(them.is_as(&Way::of(&sits(7), 0.5)), Some(7));
    }

    /// They take the phone again and move while they do: from when they left off counts, not from when they hold it as they did.
    #[test]
    fn who_moves_into_a_known_way_is_back_too() {
        let (mut them, mut second) = (Person::default(), 0);
        let (one, two) = (sits(0), sits(1));
        says(&mut them, &mut second, &one, 3);
        assert_eq!(says(&mut them, &mut second, &two, 4), [Sits::New]);
        says(&mut them, &mut second, &one, 4);
        assert_eq!(says(&mut them, &mut second, &sits(2), 2), [], "on the way");
        assert_eq!(
            says(&mut them, &mut second, &two, 1),
            [],
            "one picture may be on the way too"
        );
        assert_eq!(says(&mut them, &mut second, &two, 1), [Sits::Back]);
    }

    /// Two ways so much alike that both fit, and one picture that fitted only the other: they sit as they sat.
    #[test]
    fn one_poor_picture_is_no_other_way() {
        let mut them = Person::default();
        them.remembers(1, Way::of(&sits(0), 0.5));
        them.remembers(2, Way::of(&sits(0), 0.5));
        them.ways[0].seen_us = 3;
        assert_eq!(
            them.is_as(&Way::of(&sits(0), 0.5)),
            Some(1),
            "the way they sit, and not the one seen last"
        );
    }

    #[test]
    fn who_stands_up_is_another_shape() {
        let (mut them, one) = (Person::default(), sits(0));
        for second in 1..5 {
            them.sees(second * 1_000_000, &one, 1.2);
        }
        let said: Vec<_> = (5..10)
            .filter_map(|second| them.sees(second * 1_000_000, &one, 2.4))
            .collect();
        assert_eq!(said, [Sits::New]);
    }

    /// The right part of the picture, with what lies around it, and past the edge what lies at it.
    #[test]
    fn their_picture_is_cut_where_they_are() {
        let (high, wide) = (240, 320);
        let grey: Vec<u8> = (0..high * wide).map(|at| (at % wide / 2) as u8).collect();
        let cut = cut(&grey, high, wide, [0.25, 0.0, 0.3, 1.0]);
        let at = |row: usize, column: usize| i32::from(cut[row * WIDE_AROUND + column]);
        // From 80 to 176 of 320, half of that by the light.
        assert!((at(20, AROUND) - 40).abs() <= 1 && (at(20, AROUND + WIDE - 1) - 87).abs() <= 1);
        assert_eq!(at(0, 30), at(HIGH_AROUND - 1, 30));
    }
}
