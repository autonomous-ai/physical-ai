//! Two pictures of one place, cut to what both show, before a model is asked what is different in them ([`crate::describe`]). The lamp breathes with its arm and the camera with it, and a shift
//! was taken for a thing that had moved: of twenty pairs of an office with nobody in it the model found something in 1 as they were, in 9 with the second shifted by 2 % of its width, and in 17
//! by 5 % (the PM on #13270, 31 December). What is lost is the rim that one of them alone shows.
use crate::another::{Grey, HIGH, WIDE};
use jpeg_encoder::{ColorType, Encoder};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};

/// How well what is cut is kept: written anew once, and seen by the model alone.
const QUALITY: u8 = 90;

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

    fn green(&self, x: usize, y: usize) -> u8 {
        self.points[(y * self.wide + x) * 3 + 1]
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
    let near = Grey::of(newer)?.lies_on(&Grey::of(older)?);
    let (older, newer) = (Picture::of(older)?, Picture::of(newer)?);
    let (wide, high) = (newer.wide, newer.high);
    if (older.wide, older.high) != (wide, high) {
        return None;
    }
    let (right, down) = lies(&older, &newer, near);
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

/// How far the older one lies beside the newer, to a point of theirs, looked for around where the small ones lie: one point of these is two and more of the real ones.
fn lies(older: &Picture, newer: &Picture, near: (isize, isize)) -> (isize, isize) {
    let (wide, high) = (newer.wide as isize, newer.high as isize);
    let point = (wide / WIDE as isize, high / HIGH as isize);
    let at = (near.0 * wide / WIDE as isize, near.1 * high / HIGH as isize);
    // As far as a small one can be off, and never off the picture.
    let reach = |at: isize, by: isize| at - by - 1..=at + by + 1;
    let rim = |at: isize, by: isize| (at.abs() + by + 1).unsigned_abs();
    let (side, top) = (rim(at.0, point.0), rim(at.1, point.1));
    let apart = |(right, down): (isize, isize)| {
        let lines = (top..newer.high - top).step_by(2);
        lines
            .flat_map(|y| (side..newer.wide - side).step_by(2).map(move |x| (x, y)))
            .map(|(x, y)| {
                let theirs = older.green(x.wrapping_add_signed(right), y.wrapping_add_signed(down));
                u64::from(newer.green(x, y).abs_diff(theirs))
            })
            .sum::<u64>()
    };
    reach(at.0, point.0)
        .flat_map(|right| reach(at.1, point.1).map(move |down| (right, down)))
        .min_by_key(|(right, down)| (apart((*right, *down)), right.abs() + down.abs()))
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
