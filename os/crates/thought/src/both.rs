//! Two pictures of one place, cut to what both show, before a model is asked what is different in them ([`crate::describe`]). The lamp breathes with its arm and the camera with it, and a shift
//! was taken for a thing that had moved: of twenty pairs of an office with nobody in it the model found something in 1 as they were, in 9 with the second shifted by 2 % of its width, and in 17
//! by 5 % (the PM on #13270, 31 December). What is lost is the rim that one of them alone shows.
use crate::another::{CELL, HIGH, WIDE};
use jpeg_encoder::{ColorType, Encoder};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};

/// How well what is cut is kept: written anew once, and seen by the model alone.
const QUALITY: u8 = 90;

struct Light {
    points: Vec<u8>,
    wide: usize,
    high: usize,
}

struct Picture {
    points: Vec<u8>,
    wide: usize,
    high: usize,
}

impl Picture {
    fn of(jpeg: &[u8]) -> Option<Self> {
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut decoder = JpegDecoder::new_with_options(jpeg, options);
        let points = decoder.decode().ok()?;
        let (wide, high) = decoder.dimensions()?;
        (points.len() == wide * high * 3).then_some(Self { points, wide, high })
    }

    /// Its light, green alone, in [`steps`]: each the mean of `across` by `down` points, so that the camera's noise and what is finer than that is out of it.
    fn light(&self, (across, down): (usize, usize)) -> Light {
        let steps = steps();
        let (wide, high) = (self.wide / across, self.high / down);
        let mean = |x: usize, y: usize| {
            let all: usize = (y * down..(y + 1) * down)
                .flat_map(|y| {
                    (x * across..(x + 1) * across).map(move |x| (y * self.wide + x) * 3 + 1)
                })
                .map(|at| usize::from(self.points[at]))
                .sum();
            steps[all / (across * down)]
        };
        let points = (0..high).flat_map(|y| (0..wide).map(move |x| (x, y)));
        Light {
            points: points.map(|(x, y)| mean(x, y)).collect(),
            wide,
            high,
        }
    }

    fn jpeg(&self, (left, top): (usize, usize), (wide, high): (usize, usize)) -> Option<Vec<u8>> {
        let lines = (top..top + high).map(|y| (y * self.wide + left) * 3);
        let points: Vec<u8> = lines
            .flat_map(|from| &self.points[from..from + wide * 3])
            .copied()
            .collect();
        let size = (u16::try_from(wide).ok()?, u16::try_from(high).ok()?);
        let mut jpeg = Vec::new();
        Encoder::new(&mut jpeg, QUALITY)
            .encode(&points, size.0, size.1, ColorType::Rgb)
            .ok()?;
        Some(jpeg)
    }
}

/// The two, each cut to what the other shows too. None where they lie on each other as they are, or can't be read or held against each other: then they go as they are.
pub(crate) fn cut(older: &[u8], newer: &[u8]) -> Option<[Vec<u8>; 2]> {
    let (older, newer) = (Picture::of(older)?, Picture::of(newer)?);
    let (wide, high) = (newer.wide, newer.high);
    if (older.wide, older.high) != (wide, high) {
        return None;
    }
    let (right, down) = lies(&older, &newer);
    if (right, down) == (0, 0) {
        return None;
    }
    // What stands at x in the newer one stands `right` of that in the older.
    let from = |by: isize| (by.max(0).unsigned_abs(), (-by).max(0).unsigned_abs());
    let ((older_left, newer_left), (older_top, newer_top)) = (from(right), from(down));
    let size = (wide - right.unsigned_abs(), high - down.unsigned_abs());
    Some([
        older.jpeg((older_left, older_top), size)?,
        newer.jpeg((newer_left, newer_top), size)?,
    ])
}

/// How far off the step in light that most points share one of them may be and still fit, in the 255 steps of [`steps`].
const FITS: usize = 3;

/// The light of a point in 255 steps, each the same part more: with a tenth more light in the room, or by the camera, every point is the same step further.
fn steps() -> [u8; 256] {
    let step = |light: f32| (light / 16.0).ln_1p();
    std::array::from_fn(|light| (255.0 * step(light as f32) / step(255.0)).round() as u8)
}

/// How far the older one lies beside the newer, to a point of theirs: of all ways by less than a cell the one in which the most of the room fits, and then finer around that.
/// A point only says whether it fits, never by how much it doesn't. A dark sleeve before a white wall differs by 150, and summed up whoever had moved their head outweighed the room
/// behind them: of 65 pairs with somebody close by 33 were laid on the person, 7 of 13 also where the lamp hadn't moved at all.
fn lies(older: &Picture, newer: &Picture) -> (isize, isize) {
    // As many real points as one of the smaller picture has, and at least one.
    let point = ((newer.wide / WIDE).max(1), (newer.high / HIGH).max(1));
    let less = CELL as isize - 1;
    let all = (-less..=less).flat_map(|right| (-less..=less).map(move |down| (right, down)));
    let near = fits_best(&older.light(point), &newer.light(point), all);
    let (across, along) = (point.0 as isize, point.1 as isize);
    let finer = (-across..=across).flat_map(|right| {
        (-along..=along).map(move |down| (near.0 * across + right, near.1 * along + down))
    });
    fits_best(&older.light((1, 1)), &newer.light((1, 1)), finer)
}

/// Of the ways `shifts` to lay the older one on the newer the one that fits best, by each second point; of two as good the smaller.
fn fits_best(
    older: &Light,
    newer: &Light,
    shifts: impl Iterator<Item = (isize, isize)>,
) -> (isize, isize) {
    let shifts: Vec<_> = shifts.collect();
    let most = |by: fn(&(isize, isize)) -> usize| shifts.iter().map(by).max().unwrap_or(0);
    // The same points for each way, and never off the picture.
    let (side, top) = (
        most(|(right, _)| right.unsigned_abs()),
        most(|(_, down)| down.unsigned_abs()),
    );
    let fit = |right: isize, down: isize| {
        // How many points are how much lighter in the newer one, no difference in the middle.
        let mut lighter = [0_u32; 512];
        for y in (top..newer.high.saturating_sub(top)).step_by(2) {
            for x in (side..newer.wide.saturating_sub(side)).step_by(2) {
                let there = (x.wrapping_add_signed(right), y.wrapping_add_signed(down));
                let theirs = older.points[there.1 * older.wide + there.0];
                let ours = newer.points[y * newer.wide + x];
                lighter[256 + usize::from(ours) - usize::from(theirs)] += 1;
            }
        }
        // The nearer to the step they share the more it says.
        let shared = lighter.windows(2 * FITS + 1).map(|near| {
            let weighs = |at: usize| (FITS + 1 - at.abs_diff(FITS)) as u32;
            near.iter().enumerate().map(|(at, n)| weighs(at) * n).sum()
        });
        shared.max().unwrap_or(0_u32)
    };
    (shifts.iter().copied())
        .min_by_key(|(right, down)| {
            (
                std::cmp::Reverse(fit(*right, *down)),
                right.abs() + down.abs(),
            )
        })
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An office: many things at the same places, seen `right` and `down` of where it was seen first, with a cup or not, and with somebody who fills a third of it at `who`.
    pub(crate) fn office((right, down): (isize, isize), cup: bool, who: Option<isize>) -> Vec<u8> {
        let mut points = Vec::new();
        for y in 0..240_isize {
            for x in 0..320_isize {
                let (x, y) = (x + right + 40, y + down + 40);
                let thing = (x / 23 * 7 + y / 17 * 13) % 11;
                let mut light = 40 + 18 * thing + (x * 5 + y * 3) % 9;
                if cup && (180..210).contains(&x) && (150..190).contains(&y) {
                    light = 250;
                }
                if who.is_some_and(|at| (at..at + 100).contains(&x)) && y > 90 {
                    light = 20 + (x * 3 + y) % 13;
                }
                points.extend([light as u8, light as u8, (light / 2) as u8]);
            }
        }
        let mut jpeg = Vec::new();
        Encoder::new(&mut jpeg, QUALITY)
            .encode(&points, 320, 240, ColorType::Rgb)
            .unwrap();
        jpeg
    }

    /// How far two lie from each other, a point on the average, and how many of 1,000 are far off.
    fn apart(one: &[u8], other: &[u8]) -> (u64, u64) {
        let (one, other) = (Picture::of(one).unwrap(), Picture::of(other).unwrap());
        assert_eq!((one.wide, one.high), (other.wide, other.high));
        let all = one.points.iter().zip(&other.points);
        let far: Vec<u64> = all.map(|(a, b)| u64::from(a.abs_diff(*b))).collect();
        let n = far.len() as u64;
        (
            far.iter().sum::<u64>() / n,
            1_000 * far.iter().filter(|by| **by > 60).count() as u64 / n,
        )
    }

    /// Shifted by 0.3 to 5 % they lie on each other once they are cut, to the point. As they are they don't.
    #[test]
    fn two_that_lie_beside_each_other_are_laid_on_each_other() {
        let older = office((0, 0), false, None);
        for (right, down) in [(1, 0), (3, -2), (-6, 1), (9, 5), (-16, -12), (0, 12)] {
            let newer = office((right, down), false, None);
            let [was, now] = cut(&older, &newer).unwrap();
            let size = Picture::of(&now).unwrap();
            assert_eq!(
                (size.wide, size.high),
                (320 - right.unsigned_abs(), 240 - down.unsigned_abs()),
                "to the point"
            );
            let (before, after) = (apart(&older, &newer).0, apart(&was, &now).0);
            assert!(
                after <= 3 && after < before,
                "{right} {down}: {before} {after}"
            );
        }
        assert!(cut(&older, &older).is_none(), "as they are");
    }

    /// A cup is there still once they are cut, and somebody who moves beside it doesn't drag the picture along.
    #[test]
    fn what_is_different_stays_so() {
        let older = office((0, 0), false, Some(60));
        for at in [60, 75, 200] {
            let [far, with_it] = [false, true].map(|cup| {
                let [was, now] = cut(&older, &office((8, -4), cup, Some(at))).unwrap();
                let size = Picture::of(&now).unwrap();
                assert_eq!((size.wide, size.high), (312, 236), "{at}");
                apart(&was, &now).1
            });
            assert!(at != 60 || far == 0, "nothing else is different: {far}");
            assert!(
                at == 200 || with_it >= far + 5,
                "{at}: the cup, {far} {with_it}"
            );
        }
    }

    /// Somebody close by in a jumper of broad stripes before a shelf, `at` from the left, seen `right` of where it was seen first, in `light` of 100.
    fn close_by(at: isize, right: isize, light: usize) -> Vec<u8> {
        let mut points = Vec::new();
        for y in 0..240_isize {
            for x in 0..320_isize {
                let x = x + right + 40;
                let shelf = 100 + 20 * ((x / 23 * 7 + y / 17 * 13) % 5);
                let who = (at..at + 100).contains(&x) && y > 40;
                let stripes = if (x - at) / 30 % 2 == 0 { 20 } else { 210 };
                let all = if who { stripes } else { shelf } as usize * light / 100;
                points.extend([all.min(255) as u8; 3]);
            }
        }
        let mut jpeg = Vec::new();
        Encoder::new(&mut jpeg, QUALITY)
            .encode(&points, 320, 240, ColorType::Rgb)
            .unwrap();
        jpeg
    }

    /// They lean over and the lamp stands still: nothing is shifted. It was laid on them, and the room behind lay crooked. Nor does a tenth more light change that.
    #[test]
    fn the_room_is_laid_on_the_room_and_not_on_who_sits_there() {
        let older = close_by(120, 0, 100);
        for light in [100, 110, 90] {
            assert!(cut(&older, &close_by(128, 0, light)).is_none(), "{light}");
            let [_, now] = cut(&older, &close_by(128, 6, light)).unwrap();
            let size = Picture::of(&now).unwrap();
            assert_eq!((size.wide, size.high), (314, 240), "{light}");
        }
    }

    #[test]
    fn what_cannot_be_held_against_each_other_goes_as_it_is() {
        let office = office((5, 5), false, None);
        assert!(cut(b"no picture", &office).is_none() && cut(&office, b"no picture").is_none());
        let small = Picture::of(&office)
            .unwrap()
            .jpeg((0, 0), (200, 200))
            .unwrap();
        assert!(cut(&small, &office).is_none());
    }
}
