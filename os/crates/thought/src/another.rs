//! Whether the camera's newest picture is another one than the one the last thought had. The thinking looks three times a second and
//! asks its model only when something is new (the product owner, 30 December, #13196): measured here, on the lamp, and nothing is sent for
//! it. It is held against *that* picture and not the one a third of a second ago, so what changes slowly adds up.
//!
//! The two are laid on each other first, as the lamp breathes with its arm and its camera with it: shifted by up to a cell, the way they
//! fit best. Then the mean brightness of each coarse cell is held against the other's, as `pai-eyes` says how much changed
//! (`eyes/src/glimpse.rs`). No share of the picture is asked for: a cup is one cell. Shifted by more, it looks elsewhere.
//!
//! What is kept is small and grey, never leaves the lamp, and goes with the camera's yes like every other picture.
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

    /// Whether the two show something different.
    pub fn is_another(&self, other: &Self) -> bool {
        let Some((right, down)) = self.lies_on(other) else {
            return true;
        };
        let cells = |at: usize, most: usize| (at..most - CELL).step_by(CELL);
        // By half a point it lies beside even so, and an edge between light and dark makes much of that: what one point to one side is too
        // bright and one to the other too dark is the same.
        cells(CELL, HIGH).any(|top| {
            cells(CELL, WIDE).any(|left| {
                let around = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (right + x, down + y)));
                let (least, most) = around
                    .map(|shift| self.brighter(other, (left, top), shift))
                    .fold((i64::MAX, i64::MIN), |(least, most), by| {
                        (least.min(by), most.max(by))
                    });
                let step = STEP * (CELL * CELL) as i64;
                least >= step || most <= -step
            })
        })
    }

    /// By how much the cell at `(left, top)` is brighter than the other's there, all its points together.
    fn brighter(
        &self,
        other: &Self,
        (left, top): (usize, usize),
        (right, down): (isize, isize),
    ) -> i64 {
        (top..top + CELL)
            .map(|y| {
                let mine = &self.0[y * WIDE + left..][..CELL];
                let theirs = &other.0[other.at(left, y, right, down)..][..CELL];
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

    /// How far `other` is shifted against this one where the two fit best, from no shift on a point at a time. None at a whole cell and more.
    fn lies_on(&self, other: &Self) -> Option<(isize, isize)> {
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
                .min_by_key(|(_, apart)| *apart)?;
            if next.1 >= best.1 {
                return Some(best.0);
            }
            if next.0.0.unsigned_abs().max(next.0.1.unsigned_abs()) >= CELL {
                return None;
            }
            best = next;
        }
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
            &desk(15, |_, _| None),
        ] {
            assert!(!same.is_another(&plain) && !plain.is_another(same));
        }
        let cup = desk(0, |x, y| {
            ((40..70).contains(&x) && (180..215).contains(&y)).then_some(230)
        });
        let dark = desk(0, |_, _| Some(5));
        assert!(cup.is_another(&plain) && plain.is_another(&cup) && dark.is_another(&plain));
        let dusk = |by: usize| {
            let level = |light: usize| Some((light - by) as u8);
            desk(0, move |_, y| level(if y <= 150 { 200 } else { 120 }))
        };
        assert!((0..30).all(|by| !dusk(by + 1).is_another(&dusk(by))));
        assert!(dusk(30).is_another(&dusk(0)));
    }

    #[test]
    fn what_is_no_jpeg_is_no_picture() {
        assert_eq!(Grey::of(&[1, 2, 3]), None);
    }
}
