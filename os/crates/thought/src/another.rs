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
pub(crate) const WIDE: usize = 160;
pub(crate) const HIGH: usize = 120;
pub(crate) const CELL: usize = 10;
/// How many of them lie beside each other.
const ACROSS: usize = WIDE.div_ceil(CELL);
/// How many there are.
const CELLS: usize = ACROSS * HIGH.div_ceil(CELL);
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

    /// A picture as so many lines of so many points, a byte each: none of what is no JPEG, or is smaller.
    pub(crate) fn points(jpeg: &[u8], high: usize, wide: usize) -> Option<Vec<u8>> {
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::Luma);
        let mut decoder = JpegDecoder::new_with_options(jpeg, options);
        let grey = decoder.decode().ok()?;
        let (width, height) = decoder.dimensions()?;
        if width < wide || height < high || grey.len() != width * height {
            return None;
        }
        let mut sums = vec![(0_u32, 0_u32); high * wide];
        for (at, light) in grey.iter().enumerate() {
            let (y, x) = (at / width * high / height, at % width * wide / width);
            let point = &mut sums[y * wide + x];
            *point = (point.0 + u32::from(*light), point.1 + 1);
        }
        Some(
            sums.iter()
                .map(|(sum, n)| (sum / n.max(&1)) as u8)
                .collect(),
        )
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
        let cells = |most: usize| (0..most).step_by(CELL).count();
        (self.others(other).len() * 100).div_ceil(cells(HIGH) * cells(WIDE))
    }

    /// Which cells those are, each by its row and its column, from the top left.
    pub(crate) fn others(&self, other: &Self) -> Vec<(usize, usize)> {
        let shift = self.lies_on(other);
        let cells = |most: usize| (0..most).step_by(CELL);
        cells(HIGH)
            .flat_map(|top| cells(WIDE).map(move |left| (top, left)))
            .filter(|(top, left)| self.is_other_in(other, shift, *top, *left))
            .map(|(top, left)| (top / CELL, left / CELL))
            .collect()
    }

    /// How the two lie to each other, for the day's record alone: how many points of [`WIDE`] and [`HIGH`] beside, and by how much this one is brighter as a whole.
    pub(crate) fn beside(&self, other: &Self) -> (isize, isize, i64) {
        let light = |one: &Self| one.0.iter().map(|point| i64::from(*point)).sum::<i64>();
        let (right, down) = self.lies_on(other);
        (
            right,
            down,
            (light(self) - light(other)) / self.0.len() as i64,
        )
    }

    /// How far to the right and down the other shows what this one does, in parts of the picture.
    pub(crate) fn aside(&self, other: &Self) -> [f32; 2] {
        let (right, down) = self.lies_on(other);
        [right as f32 / WIDE as f32, down as f32 / HIGH as f32]
    }

    /// Where what lies `at` in the picture `was` is in this one, each a part of the picture. None where the two show something else there or right
    /// beside it, whatever else is the same: a hand that takes the cup changes nothing but that. Only what lies around it is laid on each other, as it
    /// breathes with the lamp or is pushed a little: laid on each other whole, they followed whoever moved beside it.
    pub fn still_at(&self, was: &Self, (x, y): (f32, f32)) -> Option<(f32, f32)> {
        let (across, along) = (around(x, WIDE), around(y, HIGH));
        let is_same = |shift: (isize, isize)| {
            along.clone().step_by(CELL).all(|top| {
                let mut beside = across.clone().step_by(CELL);
                beside.all(|left| !self.is_other_in(was, shift, top, left))
            })
        };
        // Nothing differs as they lie: it is where it was. For a thing as bright as what it lies on every way to lay them on each other is as good, the
        // camera's noise chose one, up to nine points off, and the head would have gone after it each second.
        if is_same((0, 0)) {
            return Some((x, y));
        }
        // Only what both show, however they lie on each other.
        let (inner_across, inner_along) = (inside(&across, WIDE), inside(&along, HIGH));
        let less = CELL as isize - 1;
        let shift = (-less..=less)
            .flat_map(|right| (-less..=less).map(move |down| (right, down)))
            .min_by_key(|(right, down)| {
                let apart = self.apart(was, &inner_across, &inner_along, (*right, *down));
                (apart, right.abs() + down.abs())
            })?;
        let now = (
            x - shift.0 as f32 / WIDE as f32,
            y - shift.1 as f32 / HIGH as f32,
        );
        let within = |at: f32| (0.0..=1.0).contains(&at);
        (is_same(shift) && within(now.0) && within(now.1)).then_some(now)
    }

    /// The same once the head has turned: by the joints, a thing that stands still has moved by `turned` in the picture since, to the right and down, in parts of it. Looked for
    /// less than a cell about there, and nothing about the thing may differ, in light as in [`Self::still_at`] and in outline ([`OUTLINE`]). On forty-five films with a mug, a box and a
    /// screen drawn in it was found in six of ten, never in a wrong place, and none of 810 that were gone was taken for still there; without the outlines 47 were, and laid by the whole
    /// picture and no joints whoever sat there drew it after them (`os/tools/brain-counts/looks/room/thing_kept.py`, 1 January).
    pub fn still_at_turned(
        &self,
        was: &Self,
        (x, y): (f32, f32),
        turned: [f32; 2],
    ) -> Option<(f32, f32)> {
        let within = |at: f32| (0.0..=1.0).contains(&at);
        let (to_x, to_y) = (x + turned[0], y + turned[1]);
        if !within(to_x) || !within(to_y) {
            return None;
        }
        // What stands here stood so far to the right and down in the other.
        let points = |by: f32, most: usize| (-by * most as f32).round() as isize;
        let guess = (points(turned[0], WIDE), points(turned[1], HIGH));
        let (across, along) = (around(to_x, WIDE), around(to_y, HIGH));
        // Only what both show, however they lie on each other.
        let both = |part: &Range<usize>, most: usize, by: isize| {
            let (before, behind) = ((-by).max(0).unsigned_abs(), by.max(0).unsigned_abs());
            part.start.max(before + CELL)..part.end.min(most.saturating_sub(behind + CELL))
        };
        let (inner_across, inner_along) =
            (both(&across, WIDE, guess.0), both(&along, HIGH, guess.1));
        if inner_across.len() < CELL || inner_along.len() < CELL {
            return None;
        }
        let less = CELL as isize - 1;
        let shift = (-less..=less)
            .flat_map(|right| (-less..=less).map(move |down| (right, down)))
            .min_by_key(|(right, down)| {
                let shift = (guess.0 + right, guess.1 + down);
                let apart = self.apart(was, &inner_across, &inner_along, shift);
                (apart, right.abs() + down.abs())
            })
            .map(|(right, down)| (guess.0 + right, guess.1 + down))?;
        let is_same = along.clone().step_by(CELL).all(|top| {
            let mut beside = across.clone().step_by(CELL);
            beside.all(|left| !self.is_other_in(was, shift, top, left))
        });
        let now = (
            x - shift.0 as f32 / WIDE as f32,
            y - shift.1 as f32 / HIGH as f32,
        );
        let is_there = is_same && within(now.0) && within(now.1);
        (is_there && self.outline(was, shift, now) >= OUTLINE).then_some(now)
    }

    /// How alike the outlines about `at` are to the other picture's, which lies `right` and `down` of this one: 1 the same, 0 nothing. Never the light: a light mug before a light wall
    /// changes no cell by enough, and its edge is there or isn't.
    fn outline(&self, other: &Self, (right, down): (isize, isize), at: (f32, f32)) -> f32 {
        let window = |at: f32, most: usize, by: isize| {
            let (at, most) = ((at * most as f32).round() as isize, most as isize);
            let from = (at - AROUND).max(1).max(1 - by);
            from..(at + AROUND + 1).min(most - 1).min(most - 1 - by)
        };
        let (across, along) = (window(at.0, WIDE, right), window(at.1, HIGH, down));
        let size = |part: &Range<isize>| part.end - part.start;
        if size(&across) <= AROUND || size(&along) <= AROUND {
            return 0.0;
        }
        let points = |of: &Self, (right, down): (isize, isize)| -> Vec<f32> {
            let lines = along.clone().flat_map(|y| {
                let y = (y + down) as usize * WIDE;
                across.clone().map(move |x| y + (x + right) as usize)
            });
            lines.map(|at| f32::from(of.0[at])).collect()
        };
        let here = points(self, (0, 0));
        let mean = |all: &[f32]| all.iter().sum::<f32>() / all.len() as f32;
        // How much two go together, or one with itself.
        let goes = |one: &[f32], other: &[f32]| {
            let (one_mean, other_mean) = (mean(one), mean(other));
            let both = one.iter().zip(other);
            let sum: f32 = both.map(|(a, b)| (a - one_mean) * (b - other_mean)).sum();
            sum / one.len() as f32
        };
        let spread = goes(&here, &here);
        let ways = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (right + x, down + y)));
        ways.map(|way| {
            let there = points(other, way);
            (2.0 * goes(&here, &there) + FLAT) / (spread + goes(&there, &there) + FLAT)
        })
        .fold(0.0, f32::max)
    }

    /// How far the two are from each other there, all points together, with the other one that much to the right and down.
    fn apart(
        &self,
        other: &Self,
        across: &Range<usize>,
        along: &Range<usize>,
        (right, down): (isize, isize),
    ) -> u64 {
        let line = |y: usize| {
            let mine = &self.0[y * WIDE + across.start..][..across.len()];
            let theirs = &other.0[other.at(across.start, y, right, down)..][..across.len()];
            let pairs = mine.iter().zip(theirs);
            pairs.map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>()
        };
        along.clone().map(line).sum()
    }

    /// Whether the cell at `top` and `left` shows something else than the other picture, which lies `right` and `down` of this one.
    fn is_other_in(
        &self,
        other: &Self,
        (right, down): (isize, isize),
        top: usize,
        left: usize,
    ) -> bool {
        // By half a point it lies beside even so, and an edge between light and dark makes much of that: what one point to one side is too
        // bright and one to the other too dark is the same.
        // Of a cell at the rim only what the other shows too, a table's near edge among it.
        let within = |from: usize, most: usize, by: isize| {
            let rim = by.unsigned_abs() + 1;
            from.max(rim)..(from + CELL).min(most - rim)
        };
        let around = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (right + x, down + y)));
        let (across, along) = (within(left, WIDE, right), within(top, HIGH, down));
        if across.is_empty() || along.is_empty() {
            return false;
        }
        let step = STEP * (across.len() * along.len()) as i64;
        let (least, most) = around
            .map(|shift| self.brighter(other, &across, &along, shift))
            .fold((i64::MAX, i64::MIN), |(least, most), by| {
                (least.min(by), most.max(by))
            });
        // Of a rim cell nothing may be left to hold against anything: that is no difference (Reviewer 5, 30 December).
        step > 0 && (least >= step || most <= -step)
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
        let (across, along) = (inside(&(0..WIDE), WIDE), inside(&(0..HIGH), HIGH));
        let apart = |shift: (isize, isize)| self.apart(other, &across, &along, shift);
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

/// The cell a place lies in and those beside it.
fn around(at: f32, most: usize) -> Range<usize> {
    let from = ((at * most as f32) as usize).min(most - 1) / CELL * CELL;
    from.saturating_sub(CELL)..(from + 2 * CELL).min(most)
}

/// What of `part` is a cell and more from the edge of the picture: what two show that lie less than a cell beside each other.
fn inside(part: &Range<usize>, most: usize) -> Range<usize> {
    part.start.max(CELL)..part.end.min(most - CELL)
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

/// How long a spot has to have shown the same before it is taken for the desk and not for somebody, who seldom holds still so long: what is another there then may be a thing that was put down before them. With a minute
/// 32 of 36 cups put down right before somebody are seen within 10 s, by the last two to six pictures asked of 24 to 34, for more looks (Look-up on #13392, 1 January).
const DESK_US: u64 = 60_000_000;

/// For how long each cell of one place has shown the same while it looked there. What it showed while the head was turned away nobody knows: where it comes back to the same, that goes on.
#[derive(Debug, Default)]
pub(crate) struct Lain {
    last: Option<(u64, Grey)>,
    /// For how long it has now, and for how long it had before it was last another: a hand that puts something down is another for some seconds, and before it was the desk.
    now_us: Vec<u64>,
    had_us: Vec<u64>,
}

impl Lain {
    /// Takes the next one of that place, taken at `at_us`.
    pub fn sees(&mut self, at_us: u64, newest: &Grey) {
        self.now_us.resize(CELLS, 0);
        self.had_us.resize(CELLS, 0);
        if let Some((was_us, was)) = &self.last {
            // Longer apart it looked elsewhere.
            let apart_us = at_us.saturating_sub(*was_us).min(STILL_FOR_US);
            let others = newest.others(was);
            for (at, (now, had)) in self.now_us.iter_mut().zip(&mut self.had_us).enumerate() {
                if !others.contains(&(at / ACROSS, at % ACROSS)) {
                    *now += apart_us;
                } else {
                    *had = match *now >= STILL_FOR_US {
                        true => *now,
                        false => (*had).max(*now),
                    };
                    *now = 0;
                }
            }
        }
        self.last = Some((at_us, newest.clone()));
    }

    /// Whether something lies still there now where the desk was.
    pub fn was_desk(&self, (row, column): (usize, usize)) -> bool {
        let at = row * ACROSS + column;
        let is = |all: &[u64], least: u64| all.get(at).is_some_and(|us| *us >= least);
        is(&self.now_us, STILL_FOR_US) && is(&self.had_us, DESK_US)
    }
}

/// What the camera shows, held against what it showed the last thought.
#[derive(Clone, Debug, Default)]
pub struct Pictures {
    /// The one the last thought was shown.
    had: Option<Grey>,
    /// The newest, and when it was taken: nothing in it where it can't be read.
    newest: Option<(u64, Option<Grey>)>,
    /// The one of a second before, to tell whether anything moves.
    before: Option<(u64, Grey)>,
    /// And the one before that: which cells of the newest lie still ([`Self::lie_still`]).
    earlier: Option<Grey>,
    /// When something last moved, and the same of each cell, a row after the other.
    moved_us: u64,
    cells_us: Vec<u64>,
}

impl Pictures {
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
            let moves = (self.before.as_ref()).map(|(_, was)| now.others(was));
            if moves.as_ref().is_none_or(|moves| moves.len() > STILL) {
                self.moved_us = at_us;
            }
            match moves {
                Some(moves) => {
                    for (row, column) in moves {
                        self.cells_us[row * ACROSS + column] = at_us;
                    }
                }
                None => self.cells_us = vec![at_us; CELLS],
            }
            self.earlier = (self.before.replace((at_us, now.clone()))).map(|(_, was)| was);
        }
        self.newest = Some((at_us, grey));
    }

    /// A thought was shown `grey`, and is whole. Not once it is asked: one that is let go or fails has seen nothing, and what was new to it is new still.
    pub fn is_shown(&mut self, grey: Option<Grey>) {
        self.had = grey;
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

    /// Whether nothing has moved in that cell for as long, whatever moves elsewhere.
    pub(crate) fn has_lain(&self, (row, column): (usize, usize)) -> bool {
        (self.newest.as_ref())
            .zip(self.cells_us.get(row * ACROSS + column))
            .is_some_and(|((at_us, _), moved_us)| at_us.saturating_sub(*moved_us) >= STILL_FOR_US)
    }

    /// Which of `cells` show in the newest picture what they showed in the one a second before: a thing that lies there, and no hand on its way.
    pub(crate) fn lie_still(&self, cells: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let (Some(newest), Some(earlier)) = (self.newest(), &self.earlier) else {
            return Vec::new();
        };
        let moves = newest.others(earlier);
        let still = cells.iter().filter(|cell| !moves.contains(cell));
        still.copied().collect()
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
        *self = Self::default();
    }
}

/// How alike the outlines about a thing have to be once the head has turned, in a window of so many points to each side; and what is added so that two bare spots are alike, whatever their grain.
const OUTLINE: f32 = 0.8;
const AROUND: isize = 10;
const FLAT: f32 = 60.0;

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (usize, usize) = (320, 240);

    /// What lies where the desk had been for a minute is told from what does where nobody knows that; and a look elsewhere between ends nothing and counts for nothing.
    #[test]
    fn what_lies_where_the_desk_was_is_told() {
        let bare = desk(0, |_, _| None);
        let cup = desk(0, |x, y| {
            ((40..80).contains(&x) && (180..220).contains(&y)).then_some(235)
        });
        let cell = (9, 2);
        assert!(cup.others(&bare).contains(&cell));
        for (away_s, looked_s, is) in [
            (0, 70, true),
            (0, 40, false),
            (300, 70, true),
            (300, 40, false),
        ] {
            let (mut lain, mut at_s) = (Lain::default(), 0);
            for n in 0..looked_s {
                at_s += if n == looked_s / 2 { 1 + away_s } else { 1 };
                lain.sees(at_s * SECOND_US, &bare);
            }
            assert!(!lain.was_desk(cell), "nothing else has been there");
            for after_s in 1..=5 {
                lain.sees((at_s + after_s) * SECOND_US, &cup);
                let lies = after_s >= 4;
                assert_eq!(
                    lain.was_desk(cell),
                    is && lies,
                    "{away_s} {looked_s} {after_s}"
                );
            }
        }
    }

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

    /// Of the cells that are another, those that stay as they are: the cup, and not the hand that goes on beside it. And how the two lie on each other.
    #[test]
    fn a_cup_lies_still_and_a_hand_goes_on() {
        let had = desk(0, |_, _| None);
        let at = |hand: usize, down: usize| {
            desk(down, move |x, y| match (x, y) {
                (40..=59, 180..=199) => Some(230),
                (_, 200..=219) if (hand..hand + 20).contains(&x) => Some(30),
                _ => None,
            })
        };
        let mut pictures = Pictures::default();
        let mut takes = |second: u64, grey: Grey| {
            pictures.takes(second * SECOND_US, Some(grey));
            let others = pictures.newest().unwrap().others(&had);
            (pictures.lie_still(&others), others)
        };
        let (cup, hand) = ((9, 2), (10, 10));
        // Nothing before it to hold it against.
        assert_eq!(takes(1, at(120, 0)).0, vec![]);
        let (still, others) = takes(2, at(200, 0));
        assert_eq!((still, others), (vec![cup], vec![cup, hand]));
        // A breath later as well, though it now reaches into the row above.
        let (still, _) = takes(3, at(240, 4));
        assert!(
            still.contains(&cup) && still.iter().all(|(row, _)| *row < hand.0),
            "{still:?}"
        );
        // The hand rests.
        let (still, others) = takes(4, at(240, 4));
        assert_eq!(still, others);

        let (right, down, brighter) = desk(6, |_, _| None).beside(&had);
        assert_eq!((right, down.abs()), (0, 3));
        assert!(brighter.abs() <= 3, "{brighter}");
        assert!(desk(0, |_, _| Some(5)).beside(&had).2 < -100);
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

    /// A thing that is pushed by less than a cell is where it was pushed to; one that is gone, or covered, isn't known. At the rim as well.
    #[test]
    fn a_thing_is_still_there_or_pushed_a_little() {
        let mug = |left: usize, top: usize| {
            desk(0, move |x, y| {
                ((left..left + 30).contains(&x) && (top..top + 34).contains(&y)).then_some(235)
            })
        };
        let (was, at) = (mug(60, 180), (75.0 / 320.0, 197.0 / 240.0));
        for (across, down) in [(0, 0), (6, 0), (0, 10), (14, 8)] {
            let (x, y) = mug(60 + across, 180 + down).still_at(&was, at).unwrap();
            let (right, below) = ((x - at.0) * 320.0, (y - at.1) * 240.0);
            assert!((right - across as f32).abs() <= 2.0, "{across} {right}");
            assert!((below - down as f32).abs() <= 2.0, "{down} {below}");
        }
        assert_eq!(desk(0, |_, _| None).still_at(&was, at), None);
        assert_eq!(mug(180, 180).still_at(&was, at), None);
        for (left, top) in [(0, 0), (290, 0), (0, 206), (290, 206)] {
            let at = ((left + 15) as f32 / 320.0, (top + 17) as f32 / 240.0);
            assert_eq!(mug(left, top).still_at(&mug(left, top), at), Some(at));
            assert_eq!(desk(0, |_, _| None).still_at(&mug(left, top), at), None);
        }
    }

    /// The head has turned, and the joints say by how much, a little wrong: the mug is where it stands now. Not once it is gone, also a light one before a light wall, nor where nobody says that
    /// the head has turned.
    #[test]
    fn a_thing_is_still_there_once_the_head_has_turned() {
        // A wall with pictures on it, and a mug, seen from so far to the right and further down.
        let sees = |right: usize, down: usize, mug: Option<u8>| {
            let grey: Vec<u8> = (0..SIZE.0 * SIZE.1)
                .map(|at| {
                    let (x, y) = (at % SIZE.0 + right, at / SIZE.0 + down);
                    let wall = 190 + (x / 37 * 7 + y / 29 * 5) % 4 * 8;
                    match mug {
                        // Its handle and its rim are dark.
                        Some(_) if (176..180).contains(&x) && (130..164).contains(&y) => 110,
                        Some(light) if (150..176).contains(&x) && (130..164).contains(&y) => light,
                        _ => wall as u8,
                    }
                })
                .collect();
            Grey::shrunk(&grey, SIZE.0, SIZE.1)
        };
        let (was, at) = (sees(0, 0, Some(215)), (163.0 / 320.0, 147.0 / 240.0));
        for (right, down) in [(0, 0), (40, 0), (72, 24), (20, 48)] {
            let moved = [-(right as f32) / 320.0, -(down as f32) / 240.0];
            let now = sees(right, down, Some(215));
            for wrong in [0.0, 0.015, -0.015] {
                let turned = moved.map(|by| by + wrong);
                let (x, y) = now.still_at_turned(&was, at, turned).unwrap();
                assert!((x - at.0 - moved[0]).abs() <= 0.015, "{right} {down}: {x}");
                assert!((y - at.1 - moved[1]).abs() <= 0.015, "{right} {down}: {y}");
            }
            let gone = sees(right, down, None);
            assert_eq!(gone.still_at_turned(&was, at, moved), None);
        }
        let now = sees(72, 24, Some(215));
        assert_eq!(now.still_at_turned(&was, at, [0.0; 2]), None);
        // Out of the picture, and at its very edge.
        assert_eq!(now.still_at_turned(&was, at, [-0.9, 0.0]), None);
        for turned in [[-0.5, 0.0], [0.48, 0.38], [0.0, -0.6]] {
            assert_eq!(now.still_at_turned(&was, at, turned), None, "{turned:?}");
        }
    }

    /// The camera's noise moves nothing, however little the thing stands out from the table: each second its place goes to the body.
    #[test]
    fn noise_moves_no_thing() {
        let mut seed = 7_u64;
        for brighter in [0, 3, 6, 10, 20, 110] {
            let mut noisy = || {
                let light = |at: usize| match (at % WIDE, at / WIDE) {
                    (20..=34, 90..=107) => 120 + brighter,
                    (_, 0..=75) => 200,
                    _ => 120,
                };
                let points = (0..WIDE * HIGH).map(|at| {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    light(at) + (seed % 7) as u8
                });
                Grey(points.collect())
            };
            let (was, at) = (noisy(), (27.0 / 160.0, 98.0 / 120.0));
            for _ in 0..40 {
                assert_eq!(noisy().still_at(&was, at), Some(at), "{brighter}");
            }
        }
    }

    #[test]
    fn what_is_no_jpeg_is_no_picture() {
        assert_eq!(Grey::of(&[1, 2, 3]), None);
    }
}
