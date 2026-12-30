//! Whether the camera's newest picture is another one than the one the last thought had. The thinking looks three times a second and
//! asks its model only when something is new (the product owner, 30 December, #13196): measured here, on the lamp, and nothing is sent for
//! it. It is held against *that* picture and not the one a third of a second ago, so what changes slowly adds up.
//!
//! The two are laid on each other first, as the lamp breathes with its arm and its camera with it: shifted by up to a cell, the way they
//! fit best. Then the mean brightness of each coarse cell is held against the other's, as `pai-eyes` says how much changed
//! (`eyes/src/glimpse.rs`).
//!
//! Somebody at the desk moves a hundred cells, and a thing that is put down a few. So there are two ways in: much of it is another picture at once, and a
//! little of it once nothing moves any more, which finds the thing after the hand has gone and doesn't wait for somebody who waves.
//!
//! What is kept is small and grey, never leaves the lamp, and goes with the camera's yes like every other picture.
use std::ops::Range;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};

/// The size it is kept in, and how many of its points make a cell.
const WIDE: usize = 160;
const HIGH: usize = 120;
const CELL: usize = 10;
/// How far a cell's mean brightness (0 to 255) moves to count as changed: `pai-eyes`' own measure, above the camera's noise.
const STEP: i64 = 8;

/// A picture, small and grey: enough to tell it from another.
#[derive(Clone, PartialEq)]
pub struct Grey(Vec<u8>);

/// Its size only: a picture is never printed.
impl std::fmt::Debug for Grey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Grey({} points)", self.0.len())
    }
}

impl Grey {
    /// None of what is no JPEG.
    pub fn of(jpeg: &[u8]) -> Option<Self> {
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::Luma);
        let mut decoder = JpegDecoder::new_with_options(jpeg, options);
        let grey = decoder.decode().ok()?;
        let (width, height) = decoder.dimensions()?;
        (width >= WIDE && height >= HIGH && grey.len() == width * height)
            .then(|| Self::shrunk(&grey, width, height))
    }

    fn shrunk(grey: &[u8], width: usize, height: usize) -> Self {
        let mut sums = vec![(0u32, 0u32); WIDE * HIGH];
        for (y, row) in grey.chunks_exact(width).enumerate() {
            let line = y * HIGH / height * WIDE;
            for (x, light) in row.iter().enumerate() {
                let point = &mut sums[line + x * WIDE / width];
                *point = (point.0 + u32::from(*light), point.1 + 1);
            }
        }
        Self(
            sums.iter()
                .map(|(sum, n)| (sum / n.max(&1)) as u8)
                .collect(),
        )
    }

    /// How many of 100 cells show something else in the two; any at all is 1 at least.
    pub fn differs(&self, other: &Self) -> usize {
        let (right, down) = self.lies_on(other);
        let cells = |most: usize| (0..most).step_by(CELL);
        let all = cells(HIGH).count() * cells(WIDE).count();
        // By half a point it lies beside even so, and an edge between light and dark makes much of that: what one point to one side is too
        // bright and one to the other too dark is the same.
        // Of a cell at the rim only what the other shows too, a table's near edge among it.
        let within = |from: usize, most: usize, by: isize| {
            let rim = by.unsigned_abs() + 1;
            from.max(rim)..(from + CELL).min(most - rim)
        };
        let other_there = |top: usize, left: usize| {
            let around = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (right + x, down + y)));
            let (across, along) = (within(left, WIDE, right), within(top, HIGH, down));
            let step = STEP * (across.len() * along.len()) as i64;
            let (least, most) = around
                .map(|shift| self.brighter(other, &across, &along, shift))
                .fold((i64::MAX, i64::MIN), |(least, most), by| {
                    (least.min(by), most.max(by))
                });
            // Of a rim cell nothing may be left to hold against anything: that is no difference (Reviewer 5, 30 December).
            step > 0 && (least >= step || most <= -step)
        };
        let others = cells(HIGH)
            .flat_map(|top| cells(WIDE).map(move |left| (top, left)))
            .filter(|(top, left)| other_there(*top, *left))
            .count();
        (others * 100).div_ceil(all)
    }

    /// By how much what lies `across` and `along` is brighter than the other's there, all its points together.
    fn brighter(
        &self,
        other: &Self,
        across: &Range<usize>,
        along: &Range<usize>,
        (right, down): (isize, isize),
    ) -> i64 {
        along
            .clone()
            .map(|y| {
                let mine = &self.0[y * WIDE + across.start..][..across.len()];
                let theirs = &other.0[other.at(across.start, y, right, down)..][..across.len()];
                let pairs = mine.iter().zip(theirs);
                pairs
                    .map(|(a, b)| i64::from(*a) - i64::from(*b))
                    .sum::<i64>()
            })
            .sum()
    }

    fn at(&self, x: usize, y: usize, right: isize, down: isize) -> usize {
        y.wrapping_add_signed(down) * WIDE + x.wrapping_add_signed(right)
    }

    /// How far `other` is shifted against this one where the two fit best, from no shift on a point at a time and by less than a cell: turned further, nearly
    /// all of it is another picture anyway.
    fn lies_on(&self, other: &Self) -> (isize, isize) {
        let apart = |(right, down): (isize, isize)| -> u64 {
            (CELL..HIGH - CELL)
                .map(|y| {
                    let mine = &self.0[y * WIDE + CELL..][..WIDE - 2 * CELL];
                    let theirs = &other.0[other.at(CELL, y, right, down)..][..WIDE - 2 * CELL];
                    let pairs = mine.iter().zip(theirs);
                    pairs.map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>()
                })
                .sum()
        };
        let mut best = ((0, 0), apart((0, 0)));
        loop {
            let (right, down) = best.0;
            let next = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .map(|(x, y)| (right + x, down + y))
                .map(|shift| (shift, apart(shift)))
                .into_iter()
                .filter(|((x, y), _)| x.unsigned_abs().max(y.unsigned_abs()) < CELL)
                .min_by_key(|(_, apart)| *apart);
            match next {
                Some(next) if next.1 < best.1 => best = next,
                _ => return best.0,
            }
        }
    }
}

/// How much of it makes another picture at once, in 100 cells, and how much once nothing moves any more. Over half an hour with people at the desk that is 136
/// an hour, and it finds 19 of 20 real changes of the scene in five seconds, by a picture model that knows nothing of the cells; with 70 and any cell 178
/// and 7 (the PM on #13196, 30 December). What is smaller, a cup of one cell, the second look finds ([`crate::describe`]).
const MUCH: usize = 50;
const SOME: usize = 3;
/// Nothing moves: from one second to the next no cell differs, for so long. With a few allowed, a hand on a mouse was still and another picture each
/// time (Radio, 30 December).
const STILL: usize = 0;
const STILL_FOR_US: u64 = 3_000_000;
const SECOND_US: u64 = 1_000_000;

/// What the camera shows, held against what it showed the last thought.
#[derive(Clone, Debug)]
pub struct Pictures {
    /// How little differs from one second to the next where nothing moves.
    still: usize,
    /// The one the last thought was shown.
    had: Option<Grey>,
    /// The one its newest words on what it sees were said of.
    said: Option<Grey>,
    /// The newest, and when it was taken: nothing in it where it can't be read.
    newest: Option<(u64, Option<Grey>)>,
    /// The one of a second before, to tell whether anything moves.
    before: Option<(u64, Grey)>,
    /// When something last moved.
    moved_us: u64,
    /// When nothing had moved for a while the last time, or the first was seen.
    rested_us: Option<u64>,
}

impl Default for Pictures {
    fn default() -> Self {
        Self::still_at_most(STILL)
    }
}

impl Pictures {
    /// For whom nothing moves while at most so many cells differ in a second.
    pub fn still_at_most(still: usize) -> Self {
        Self {
            still,
            had: None,
            said: None,
            newest: None,
            before: None,
            moved_us: 0,
            rested_us: None,
        }
    }

    /// Takes the one taken at `at_us`.
    pub fn sees(&mut self, at_us: u64, jpeg: &[u8]) {
        self.takes(at_us, Grey::of(jpeg));
    }

    /// The same of one that is grey already, a byte a point, of any size: for a replay.
    pub fn sees_grey(&mut self, at_us: u64, grey: &[u8], wide: usize, high: usize) {
        let point = |at: usize| grey[at / WIDE * high / HIGH * wide + at % WIDE * wide / WIDE];
        self.takes(at_us, Some(Grey((0..WIDE * HIGH).map(point).collect())));
    }

    fn takes(&mut self, at_us: u64, grey: Option<Grey>) {
        if let Some(now) = &grey
            && (self.before.as_ref())
                .is_none_or(|(was_us, _)| at_us.saturating_sub(*was_us) >= SECOND_US)
        {
            let still =
                (self.before.as_ref()).is_some_and(|(_, was)| now.differs(was) <= self.still);
            if !still {
                self.moved_us = at_us;
            }
            self.before = Some((at_us, now.clone()));
        }
        self.newest = Some((at_us, grey));
        if self.rested_us.is_none() || self.is_still() {
            self.rested_us = Some(at_us);
        }
    }

    /// A thought is shown the newest.
    pub fn is_shown(&mut self) {
        self.had = self.newest.as_ref().and_then(|(_, grey)| grey.clone());
    }

    /// The thought that was shown the last one has said what it sees.
    pub fn is_said(&mut self) {
        self.said.clone_from(&self.had);
    }

    /// When the newest was taken, if it shows just what was last said of what it sees: no cell of it is different, as a cup of one cell is in no words yet.
    pub fn still_as_said(&self) -> Option<u64> {
        let (at_us, newest) = self.newest.as_ref()?;
        (newest.as_ref()?.differs(self.said.as_ref()?) == 0).then_some(*at_us)
    }

    /// Whether the newest is another one than the last thought was shown.
    pub fn is_another(&self) -> bool {
        let Some((_, newest)) = &self.newest else {
            return false;
        };
        let (Some(newest), Some(had)) = (newest, &self.had) else {
            return true;
        };
        let differs = newest.differs(had);
        differs >= MUCH || differs >= SOME && self.is_still()
    }

    /// Whether nothing has moved for a while.
    pub fn is_still(&self) -> bool {
        (self.newest.as_ref())
            .is_some_and(|(at_us, _)| at_us.saturating_sub(self.moved_us) >= STILL_FOR_US)
    }

    /// For how long something has moved without a rest.
    pub fn restless_for_us(&self) -> u64 {
        let newest = self.newest.as_ref().map(|(at_us, _)| *at_us);
        (newest.zip(self.rested_us)).map_or(0, |(now, rested)| now.saturating_sub(rested))
    }

    /// Whether it is time to see one taken at `at_us`: a second after the last one, which is all that telling whether anything moves needs.
    pub fn is_due(&self, at_us: u64) -> bool {
        (self.newest.as_ref()).is_none_or(|(was_us, _)| at_us.saturating_sub(*was_us) >= SECOND_US)
    }

    /// The newest one, if it could be read.
    pub fn newest(&self) -> Option<&Grey> {
        self.newest.as_ref()?.1.as_ref()
    }

    pub fn forget(&mut self) {
        *self = Self::still_at_most(self.still);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (usize, usize) = (320, 240);

    /// A desk: a bright wall, a dark screen, a grey table, all moved by `down` lines, with what `more` puts there.
    fn desk(down: usize, more: impl Fn(usize, usize) -> Option<u8>) -> Grey {
        shaken(down, 0, more)
    }

    /// The same, every seventh point `noise` brighter.
    fn shaken(down: usize, noise: u8, more: impl Fn(usize, usize) -> Option<u8>) -> Grey {
        let grey: Vec<u8> = (0..SIZE.0 * SIZE.1)
            .map(|at| {
                let (x, y) = (at % SIZE.0, at / SIZE.0 + down);
                let light = more(x, y).unwrap_or(match (x, y) {
                    (100..=220, 60..=140) => 40,
                    (_, 0..=150) => 200,
                    _ => 120,
                });
                light + if (x + y) % 7 == 0 { noise } else { 0 }
            })
            .collect();
        Grey::shrunk(&grey, SIZE.0, SIZE.1)
    }

    /// Its own breath and the camera's noise are the same picture. A cup put down is another, and one that is taken away, a light that goes
    /// out, and a dusk that comes so slowly that no two pictures in a row differ.
    #[test]
    fn a_cup_is_another_picture_and_a_breath_is_none() {
        let plain = desk(0, |_, _| None);
        let noisy = shaken(0, 40, |_, _| None);
        for same in [
            &plain,
            &noisy,
            &desk(6, |_, _| None),
            &desk(18, |_, _| None),
            &desk(15, |_, _| None),
        ] {
            assert_eq!((same.differs(&plain), plain.differs(same)), (0, 0));
        }
        let cup = desk(0, |x, y| {
            ((40..70).contains(&x) && (180..215).contains(&y)).then_some(230)
        });
        let dark = desk(0, |_, _| Some(5));
        assert!((1..=5).contains(&cup.differs(&plain)) && plain.differs(&cup) > 0);
        assert!(dark.differs(&plain) >= MUCH);
        // At the rim as well (Mirror PM, 30 December), also where the picture lies a little lower.
        for (x, y) in [
            (0..18, 100..140),
            (150..210, 222..240),
            (300..320, 160..200),
        ] {
            for down in [0, 5] {
                let thing = desk(down, |at, below| {
                    (x.contains(&at) && y.contains(&(below - down))).then_some(255)
                });
                assert!(thing.differs(&plain) > 0, "{x:?} {y:?} {down}");
            }
        }
        let dusk = |by: usize| {
            let level = |light: usize| Some((light - by) as u8);
            desk(0, move |_, y| level(if y <= 150 { 200 } else { 120 }))
        };
        assert!((0..30).all(|by| dusk(by + 1).differs(&dusk(by)) == 0));
        assert!(dusk(30).differs(&dusk(0)) >= MUCH);
    }

    #[test]
    fn what_is_no_jpeg_is_no_picture() {
        assert_eq!(Grey::of(&[1, 2, 3]), None);
    }
}
