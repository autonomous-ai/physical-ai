//! Two pictures of one place, cut to what both show, before a model is asked what is different in them ([`crate::describe`]). The lamp breathes with its arm and the camera with it, and a shift
//! was taken for a thing that had moved: of twenty pairs of an office with nobody in it the model found something in 1 as they were, in 9 with the second shifted by 2 % of its width, and in 17
//! by 5 % (the PM on #13270, 31 December). What is lost is the rim that one of them alone shows.
use crate::another::{CELL, HIGH, WIDE};
use jpeg_encoder::{ColorType, Encoder};
use pai_msgs::head_settle::{Pose, picture_moved};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};

/// How well what is cut is kept: written anew once, and seen by the model alone.
const QUALITY: u8 = 90;

/// How many points of the small picture the two may lie from where the joints say. Somebody who fills the picture and moves draws the fit after them, in five of six pairs as far as it goes, and all that stands behind
/// them lay crookedly then (the PM on #13270, 31 December).
const OFF: isize = 2;

/// Whether its head has rolled between the two by more than that ([`OFF`]), by the joints: no shift lays them on each other then. Where the body hasn't said how it stood it may have.
pub(crate) fn has_rolled(was: Option<Pose>, now: Option<Pose>) -> bool {
    let (Some(was), Some(now)) = (was, now) else {
        return true;
    };
    let off = picture_moved([0.0, was.head_roll], [0.0, now.head_roll])[1].abs();
    off * HIGH as f32 > OFF as f32
}

struct Light {
    points: Vec<u8>,
    wide: usize,
    high: usize,
}

pub(crate) struct Picture {
    pub points: Vec<u8>,
    pub wide: usize,
    pub high: usize,
}

impl Picture {
    pub fn of(jpeg: &[u8]) -> Option<Self> {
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
        written(&points, (wide, high))
    }

    /// The part of it that begins `at`, from the left and from the top, and is `share` of its width and of its height, shown `shown` points wide: each the mean of those it covers.
    pub fn enlarged(&self, at: [f32; 2], share: f32, shown: usize) -> Option<Vec<u8>> {
        let covers = |at: f32, size: usize, shown: usize| -> Vec<std::ops::Range<usize>> {
            let (from, step) = (at * size as f32, share * size as f32 / shown as f32);
            let cover = |n: usize| {
                let first = ((from + n as f32 * step) as usize).min(size - 1);
                let last = (from + (n + 1) as f32 * step) as usize;
                first..last.clamp(first + 1, size)
            };
            (0..shown).map(cover).collect()
        };
        let high = shown * self.high / self.wide;
        let across = covers(at[0], self.wide, shown);
        let mut points = Vec::with_capacity(shown * high * 3);
        for lines in covers(at[1], self.high, high) {
            for columns in &across {
                for colour in 0..3 {
                    let all = lines.clone().flat_map(|y| {
                        let line = &self.points[y * self.wide * 3..];
                        columns
                            .clone()
                            .map(move |x| usize::from(line[x * 3 + colour]))
                    });
                    let sum: usize = all.sum();
                    let many = lines.len() * columns.len();
                    points.push(((sum + many / 2) / many) as u8);
                }
            }
        }
        written(&points, (shown, high))
    }
}

fn written(points: &[u8], (wide, high): (usize, usize)) -> Option<Vec<u8>> {
    let size = (u16::try_from(wide).ok()?, u16::try_from(high).ok()?);
    let mut jpeg = Vec::new();
    Encoder::new(&mut jpeg, QUALITY)
        .encode(points, size.0, size.1, ColorType::Rgb)
        .ok()?;
    Some(jpeg)
}

/// The two, each cut to what the other shows too. None where they lie on each other as they are, or can't be read or held against each other: then they go as they are.
/// `poses`: how the lamp stood at each, where the body has said so.
pub(crate) fn cut(older: &[u8], newer: &[u8], poses: Option<[Pose; 2]>) -> Option<[Vec<u8>; 2]> {
    let poses = poses.map_or([None; 2], |poses| poses.map(Some));
    cut_all(&[older, newer], &poses)?.try_into().ok()
}

/// The same of any number of one place, the newest last: each laid on that one, and cut to what all of them show.
pub(crate) fn cut_all(pictures: &[&[u8]], poses: &[Option<Pose>]) -> Option<Vec<Vec<u8>>> {
    let pictures: Option<Vec<Picture>> = pictures.iter().map(|jpeg| Picture::of(jpeg)).collect();
    let pictures = pictures?;
    let (newest, older) = pictures.split_last()?;
    let pose = poses.last().copied().flatten();
    let lie = older.iter().zip(poses).map(|(one, was)| {
        let poses = was.zip(pose).map(|(was, now)| [was, now]);
        lies_beside(one, newest, poses)
    });
    let mut lie: Vec<_> = lie.collect::<Option<_>>()?;
    if lie.iter().all(|by| *by == (0, 0)) {
        return None;
    }
    lie.push((0, 0));
    // What stands at x in the newest stands `right` of that in another: the part of the newest that all of them have.
    let part = |by: &dyn Fn(&(isize, isize)) -> isize, size: usize| {
        let from = lie.iter().map(|one| (-by(one)).max(0)).max()?;
        let until = size as isize - lie.iter().map(|one| by(one).max(0)).max()?;
        (from < until).then_some((from, (until - from) as usize))
    };
    let (left, wide) = part(&|by| by.0, newest.wide)?;
    let (top, high) = part(&|by| by.1, newest.high)?;
    let cut = pictures.iter().zip(&lie).map(|(one, (right, down))| {
        let at = (left + right, top + down);
        one.jpeg((at.0.unsigned_abs(), at.1.unsigned_abs()), (wide, high))
    });
    cut.collect()
}

/// How far the older one lies beside the newer, no way where they lie on each other. None where they can't be held against each other.
fn lies_beside(
    older: &Picture,
    newer: &Picture,
    poses: Option<[Pose; 2]>,
) -> Option<(isize, isize)> {
    let (wide, high) = (newer.wide, newer.high);
    if (older.wide, older.high) != (wide, high) {
        return None;
    }
    // Where the joints say that nothing has moved the camera nothing is looked for: whoever sits there may have moved, and only they.
    let (from, off) = poses.map_or(((0, 0), CELL - 1), by_the_joints);
    if (from, off) == ((0, 0), OFF.unsigned_abs()) && poses.is_some() {
        return Some((0, 0));
    }
    Some(lies(older, newer, from, off))
}

/// Where the older one lies beside the newer by the turn of the aim, in points of the small pictures, and how far off that may be. The shoulder and the elbow carry the camera elsewhere, though the aim stays: what is
/// near moves by that and the aim doesn't tell it.
fn by_the_joints([was, now]: [Pose; 2]) -> ((isize, isize), usize) {
    let aim = |pose: &Pose| [pose.base_yaw, pose.head_pitch + pose.shoulder - pose.elbow];
    let [across, along] = picture_moved(aim(&was), aim(&now));
    let points = |share: f32, most: usize| (share * most as f32).round() as isize;
    let most = |at: isize| at.clamp(1 - CELL as isize, CELL as isize - 1);
    let carried = [(was.shoulder, now.shoulder), (was.elbow, now.elbow)]
        .map(|(was, now)| points(picture_moved([0.0, was], [0.0, now])[1], HIGH).unsigned_abs());
    let off = OFF.unsigned_abs() + carried.into_iter().max().unwrap_or_default();
    (
        (most(-points(across, WIDE)), most(-points(along, HIGH))),
        off,
    )
}

/// How far off the step in light that most points share one of them may be and still fit, in the 255 steps of [`steps`].
const FITS: usize = 5;

/// The light of a point in 255 steps, each the same part more: with a tenth more light in the room, or by the camera, every point is the same step further.
fn steps() -> [u8; 256] {
    let step = |light: f32| (light / 30.0).ln_1p();
    std::array::from_fn(|light| (255.0 * step(light as f32) / step(255.0)).round() as u8)
}

/// How far the older one lies beside the newer, to a point of theirs: of all ways that lie at most `off` points of the small picture from `from`, and by less than a cell, the one in which the most of the room fits, and then finer around that.
/// A point only says whether it fits, never by how much it doesn't. A dark sleeve before a white wall differs by 150, and summed up whoever had moved their head outweighed the room
/// behind them: of 65 pairs with somebody close by 33 were laid on the person, 7 of 13 also where the lamp hadn't moved at all.
fn lies(older: &Picture, newer: &Picture, from: (isize, isize), off: usize) -> (isize, isize) {
    // As many real points as one of the smaller picture has, and at least one.
    let point = ((newer.wide / WIDE).max(1), (newer.high / HIGH).max(1));
    let ways = |at: isize| {
        let (less, off) = (CELL as isize - 1, off as isize);
        (at - off).max(-less)..=(at + off).min(less)
    };
    let all = ways(from.0).flat_map(|right| ways(from.1).map(move |down| (right, down)));
    let near = fits_best(&older.light(point), &newer.light(point), all);
    // As near to `from` as before.
    let finer = |near: isize, from: isize, point: usize| {
        let (point, off) = (point as isize, (off * point) as isize);
        let (near, from) = (near * point, from * point);
        (near - point).max(from - off)..=(near + point).min(from + off)
    };
    let down = finer(near.1, from.1, point.1);
    let finer = finer(near.0, from.0, point.0)
        .flat_map(|right| down.clone().map(move |down| (right, down)));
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
            let [was, now] = cut(&older, &newer, None).unwrap();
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
        assert!(cut(&older, &older, None).is_none(), "as they are");
    }

    /// Four of one place, each from a little further aside, show the same part of it, and each lies on the newest.
    #[test]
    fn several_are_cut_to_what_all_of_them_show() {
        let all = [(0, 0), (6, -4), (-5, 3), (2, 0)].map(|by| office(by, false, None));
        let pictures: Vec<&[u8]> = all.iter().map(Vec::as_slice).collect();
        let cut = cut_all(&pictures, &[None; 4]).unwrap();
        let newest = Picture::of(&cut[3]).unwrap();
        // The second lies 4 to the right of the newest and the third 7 to the left; one is 4 too high and one 3 too low.
        assert_eq!((newest.wide, newest.high), (320 - 11, 240 - 7));
        for one in &cut[..3] {
            assert!(apart(one, &cut[3]).0 <= 3);
        }
        assert!(
            cut_all(&[pictures[0]; 3], &[None; 3]).is_none(),
            "as they are"
        );
        assert!(cut_all(&[pictures[0], b"none", pictures[1]], &[None; 3]).is_none());
    }

    /// A cup is there still once they are cut, and somebody who moves beside it doesn't drag the picture along.
    #[test]
    fn what_is_different_stays_so() {
        let older = office((0, 0), false, Some(60));
        for at in [60, 75, 200] {
            let [far, with_it] = [false, true].map(|cup| {
                let [was, now] = cut(&older, &office((8, -4), cup, Some(at)), None).unwrap();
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

    /// Somebody fills three quarters of the picture and moves by some points, while the lamp has breathed by eight. Laid by what fits best, everything goes after them; the joints know better.
    #[test]
    fn somebody_who_fills_the_picture_draws_nothing_after_them() {
        use pai_msgs::head_settle::CAMERA_TURN;
        // How far a joint turns to shift a still thing by so much of the picture.
        let turn =
            |share: f64, edge: i16| share * f64::from(edge) * std::f64::consts::TAU / 2_048.0;
        let stands = |yaw: f64, pitch: f64| Pose {
            base_yaw: 0.2 + yaw,
            shoulder: 0.9,
            elbow: 0.8,
            head_roll: 0.0,
            head_pitch: -0.4 + pitch,
        };
        let older = office((0, 0), false, None);
        // To the side, and down as well. Two points of the small picture are four of these.
        for (right, down, by) in [(8, 0, -26), (8, 0, 10), (4, 10, 12), (-6, -8, -10)] {
            let room = office((right, down), false, None);
            let them = office((right + by, down), false, None);
            let (mut newer, them) = (Picture::of(&room).unwrap(), Picture::of(&them).unwrap());
            for line in 0..240 {
                let part = (line * 320 + 80) * 3..(line + 1) * 320 * 3;
                newer.points[part.clone()].copy_from_slice(&them.points[part]);
            }
            let newer = newer.jpeg((0, 0), (320, 240)).unwrap();
            let size = |poses| {
                let [_, now] = cut(&older, &newer, poses).unwrap();
                let now = Picture::of(&now).unwrap();
                (now.wide, now.high)
            };
            let wide = 320 - right.unsigned_abs();
            assert!(
                size(None).0.abs_diff(wide) > 4,
                "{right} {by}: {:?}",
                size(None)
            );
            let now = stands(
                turn(right as f64 / 320.0, CAMERA_TURN[0]),
                turn(down as f64 / 240.0, CAMERA_TURN[1]),
            );
            let by_joints = size(Some([stands(0.0, 0.0), now]));
            assert!(
                by_joints.0.abs_diff(wide) <= 4,
                "{right} {by}: {by_joints:?}"
            );
            assert!(
                by_joints.1.abs_diff(240 - down.unsigned_abs()) <= 2,
                "{down}: {by_joints:?}"
            );
            // The head hasn't gone: whoever moves there, nothing is cut.
            assert!(cut(&older, &newer, Some([now; 2])).is_none());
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
            assert!(
                cut(&older, &close_by(128, 0, light), None).is_none(),
                "{light}"
            );
            let [_, now] = cut(&older, &close_by(128, 6, light), None).unwrap();
            let size = Picture::of(&now).unwrap();
            assert_eq!((size.wide, size.high), (314, 240), "{light}");
        }
    }

    #[test]
    fn what_cannot_be_held_against_each_other_goes_as_it_is() {
        let office = office((5, 5), false, None);
        assert!(
            cut(b"no picture", &office, None).is_none()
                && cut(&office, b"no picture", None).is_none()
        );
        let small = Picture::of(&office)
            .unwrap()
            .jpeg((0, 0), (200, 200))
            .unwrap();
        assert!(cut(&small, &office, None).is_none());
    }
}
