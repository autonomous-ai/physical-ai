//! Whether the camera's newest picture is another one than the one the last thought had. The thinking looks three times a second and
//! asks its model only when something is new (the product owner, 30 December, #13196): measured here, on the lamp, and nothing is sent for
//! it. It is held against *that* picture and not the one a third of a second ago, so what changes slowly adds up.
//!
//! In coarse cells, the mean brightness of each, as `pai-eyes` says how much changed (`eyes/src/glimpse.rs`). A cell that is within
//! what lies right around it in the other picture is the same thing seen from a hair beside: the lamp breathes with its arm, and its
//! camera with it. No share of the picture is asked for: a cup is one cell.
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};

const WIDE: usize = 16;
const HIGH: usize = 12;
/// How far a cell's mean brightness (0 to 255) moves to count as changed: `pai-eyes`' own measure, above the camera's noise.
const STEP: u8 = 8;

/// A picture in cells: enough to tell it from another, and no picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Cells([[u8; WIDE]; HIGH]);

impl Cells {
    /// None of what is no JPEG.
    pub fn of(jpeg: &[u8]) -> Option<Self> {
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::Luma);
        let mut decoder = JpegDecoder::new_with_options(jpeg, options);
        let grey = decoder.decode().ok()?;
        let (width, height) = decoder.dimensions()?;
        (width >= WIDE && height >= HIGH && grey.len() == width * height)
            .then(|| Self::from_grey(&grey, width, height))
    }

    fn from_grey(grey: &[u8], width: usize, height: usize) -> Self {
        let mut sums = [[(0u64, 0u64); WIDE]; HIGH];
        for (y, row) in grey.chunks_exact(width).enumerate() {
            for (x, light) in row.iter().enumerate() {
                let cell = &mut sums[y * HIGH / height][x * WIDE / width];
                *cell = (cell.0 + u64::from(*light), cell.1 + 1);
            }
        }
        Self(sums.map(|row| row.map(|(sum, n)| (sum / n.max(1)) as u8)))
    }

    /// Whether `self` shows something that `other` doesn't, or the other way round.
    pub fn is_another(&self, other: &Self) -> bool {
        self.has_new(other) || other.has_new(self)
    }

    fn has_new(&self, before: &Self) -> bool {
        let new = |y: usize, x: usize| {
            let rows = &before.0[y.saturating_sub(1)..(y + 2).min(HIGH)];
            let around = rows
                .iter()
                .flat_map(|row| &row[x.saturating_sub(1)..(x + 2).min(WIDE)]);
            let (least, most) = around.fold((u8::MAX, 0), |(least, most), &at| {
                (least.min(at), most.max(at))
            });
            let now = self.0[y][x];
            now.saturating_add(STEP) <= least || now >= most.saturating_add(STEP) && now > most
        };
        (0..HIGH).any(|y| (0..WIDE).any(|x| new(y, x)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (usize, usize) = (320, 240);

    /// A desk: a bright wall, a dark screen, a grey table, all moved by `down` lines, with what `more` puts there.
    fn desk(down: usize, more: impl Fn(usize, usize) -> Option<u8>) -> Cells {
        shaken(down, 0, more)
    }

    /// The same, every seventh point `noise` brighter.
    fn shaken(down: usize, noise: u8, more: impl Fn(usize, usize) -> Option<u8>) -> Cells {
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
        Cells::from_grey(&grey, SIZE.0, SIZE.1)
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
    fn what_is_no_picture_has_no_cells() {
        assert_eq!(Cells::of(&[1, 2, 3]), None);
    }
}
