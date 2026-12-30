//! An older picture laid on the newest one, so that two that the lamp took from a little beside each other can be compared. Beside one that its own move had
//! shifted by a fifth the model called what was there all along new, 18 of 18 (#13006): nobody had laid them on each other.
//!
//! The arm says how it stood for each. So for each point of the newest picture it is known which way the camera looked there, and where that lies in the older one:
//! as far as the desk it stands on, and past that as far as a room is wide. What the joints and the distances leave over is put right by what fits
//! best. Then both are cut to what both show.
//!
//! The camera doesn't turn on the spot, so what stands near moves more than what is far, and no turn mends all of that: where the two don't fit, there is
//! none, and the newest is looked at alone, as before.
//!
//! It keeps nothing. Whose picture may lie beside whose is told where they are kept ([`crate::describe`]), and one that was let go there isn't here either.
use jpeg_encoder::{ColorType, Encoder};
use pai_msgs::head_settle::{CAMERA_TURN, Pose};
use serde_json::Value;
use std::f64::consts::TAU;
use std::sync::LazyLock;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};

/// The quality the cut pictures are written in, as the eyes write a glimpse.
const QUALITY: u8 = 75;
/// How far off what isn't the desk is taken to be, in metres: about where somebody sits, across a room, and a far wall. The one that fits best counts.
const FAR: [f64; 3] = [0.8, 1.6, 4.0];
/// How far the fit may turn the older one beyond what the joints say, in degrees, and by what steps it looks first.
const REACH_DEG: i32 = 8;
const STEP_DEG: usize = 2;
/// A point that differs by more than so many times the picture's own contrast differs, however much: somebody who moved decides nothing.
const MOST_APART: f32 = 1.0;
/// Of what the newest shows, how much the older one has to show too.
const LEAST_SHARED: f64 = 0.4;
/// Laid on each other they are at most this much as far apart as they are when laid wrong. Else nothing says that they lie right.
const FITS: f32 = 0.75;

type Vec3 = [f64; 3];
type Mat3 = [Vec3; 3];

/// Two pictures of the same view, cut to what both show.
#[derive(Clone, PartialEq)]
pub struct Laid {
    pub older: Vec<u8>,
    pub newer: Vec<u8>,
    /// What of the newest picture that is: left, top, right and bottom, as shares of it.
    pub shown: [f32; 4],
}

/// Their sizes only: a picture is never printed.
impl std::fmt::Debug for Laid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (older, newer) = (self.older.len(), self.newer.len());
        write!(f, "Laid({older} and {newer} bytes, {:?})", self.shown)
    }
}

/// `older`, taken as the lamp stood at `was`, laid on `newer`, taken at `now`. None where one can't be read, they don't show enough of the same, or they don't fit.
pub fn laid(older: &[u8], was: &Pose, newer: &[u8], now: &Pose) -> Option<Laid> {
    laid_while(older, was, newer, now, &|| true)
}

/// The same for as long as it `goes_on`, asked at each step of the search: none once it doesn't.
pub fn laid_while(
    older: &[u8],
    was: &Pose,
    newer: &[u8],
    now: &Pose,
    goes_on: &dyn Fn() -> bool,
) -> Option<Laid> {
    let (older, newer) = (Picture::of(older)?, Picture::of(newer)?);
    let way = Way::between(&older, was, &newer, now, goes_on)?;
    let on = way.whole(&newer);
    let part = both_show(&on, newer.wide, newer.high);
    let [left, top, right, bottom] = part;
    let shared = (right - left) * (bottom - top);
    if (shared as f64) < LEAST_SHARED * (newer.wide * newer.high) as f64 {
        return None;
    }
    let share = |at: usize, of: usize| at as f32 / of as f32;
    Some(Laid {
        older: older.jpeg(part, |x, y| on[y * newer.wide + x])?,
        newer: newer.jpeg(part, |x, y| Some((x as f64, y as f64)))?,
        shown: [
            share(left, newer.wide),
            share(top, newer.high),
            share(right, newer.wide),
            share(bottom, newer.high),
        ],
    })
}

struct Picture {
    wide: usize,
    high: usize,
    rgb: Vec<u8>,
}

impl Picture {
    fn of(jpeg: &[u8]) -> Option<Self> {
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut decoder = JpegDecoder::new_with_options(jpeg, options);
        let rgb = decoder.decode().ok()?;
        let (wide, high) = decoder.dimensions()?;
        // [`CAMERA_TURN`] and the coarse search are of the camera's whole picture, 4 by 3: nothing says what one of another shape shows of it.
        let whole = wide * 3 == high * 4;
        (whole && wide >= 160 && high >= 120 && rgb.len() == wide * high * 3).then_some(Self {
            wide,
            high,
            rgb,
        })
    }

    /// `part` of the newest, each of its points from where `from` has it in this one.
    fn jpeg(
        &self,
        [left, top, right, bottom]: [usize; 4],
        from: impl Fn(usize, usize) -> Option<(f64, f64)>,
    ) -> Option<Vec<u8>> {
        let mut rgb = Vec::with_capacity((right - left) * (bottom - top) * 3);
        for y in top..bottom {
            for x in left..right {
                let (x, y) = from(x, y)?;
                rgb.extend(self.at(x, y));
            }
        }
        let (wide, high) = (right - left, bottom - top);
        let mut jpeg = Vec::new();
        Encoder::new(&mut jpeg, QUALITY)
            .encode(
                &rgb,
                u16::try_from(wide).ok()?,
                u16::try_from(high).ok()?,
                ColorType::Rgb,
            )
            .ok()?;
        Some(jpeg)
    }

    /// The colour at a place between four points.
    fn at(&self, x: f64, y: f64) -> [u8; 3] {
        let (x, y) = (
            x.clamp(0.0, (self.wide - 1) as f64),
            y.clamp(0.0, (self.high - 1) as f64),
        );
        let (left, top) = (x as usize, y as usize);
        let (right, below) = ((left + 1).min(self.wide - 1), (top + 1).min(self.high - 1));
        let (across, along) = (x - left as f64, y - top as f64);
        std::array::from_fn(|c| {
            let of = |x: usize, y: usize| f64::from(self.rgb[(y * self.wide + x) * 3 + c]);
            let upper = of(left, top) * (1.0 - across) + of(right, top) * across;
            let lower = of(left, below) * (1.0 - across) + of(right, below) * across;
            (upper * (1.0 - along) + lower * along).round() as u8
        })
    }
}

/// The camera's lens: each point as far from the middle as it lies to the side, so many points for a turn of one. By [`CAMERA_TURN`], which was measured with a face.
#[derive(Clone, Copy)]
struct Lens {
    middle: [f64; 2],
    a_turn: [f64; 2],
}

impl Lens {
    fn of(wide: usize, high: usize) -> Self {
        let sides = [wide as f64, high as f64];
        let edge = |axis: usize| f64::from(CAMERA_TURN[axis]) * TAU / 4_096.0;
        Self {
            middle: sides.map(|side| (side - 1.0) / 2.0),
            a_turn: [sides[0] / 2.0 / edge(0), sides[1] / 2.0 / edge(1)],
        }
    }

    /// Which way a point looks: forward, left and up of the camera.
    fn looks(&self, x: f64, y: f64) -> Vec3 {
        let right = (x - self.middle[0]) / self.a_turn[0];
        let down = (y - self.middle[1]) / self.a_turn[1];
        let aside = right.hypot(down);
        let per = if aside < 1e-9 {
            1.0
        } else {
            aside.sin() / aside
        };
        [aside.cos(), -right * per, -down * per]
    }

    /// Where what lies that way is in the picture, inside it or not.
    fn shows(&self, [forward, left, up]: Vec3) -> (f64, f64) {
        let beside = left.hypot(up);
        let per = if beside < 1e-9 {
            1.0
        } else {
            beside.atan2(forward) / beside
        };
        (
            self.middle[0] - left * per * self.a_turn[0],
            self.middle[1] - up * per * self.a_turn[1],
        )
    }
}

/// One joint of the arm: where it sits on the one before, how it is turned there, about what it turns, and its angle at rest.
struct Joint {
    of: fn(&Pose) -> f64,
    sits: Vec3,
    turned: Mat3,
    about: Vec3,
    zero: f64,
}

/// The arm from the base up, by the body's own model of it.
static ARM: LazyLock<Vec<Joint>> = LazyLock::new(|| {
    let model = include_str!("../../../deploy/lamp-4ace/lean-first-software.json");
    arm(model).expect("the body's model of the arm")
});

fn arm(model: &str) -> Option<Vec<Joint>> {
    fn links(value: &Value) -> Option<&Vec<Value>> {
        match value {
            Value::Object(fields) => (fields.get("links").and_then(Value::as_array))
                .or_else(|| fields.values().find_map(links)),
            _ => None,
        }
    }
    let model: Value = serde_json::from_str(model).ok()?;
    let three = |value: &Value| -> Option<Vec3> {
        let of = |at: usize| value[at].as_f64();
        Some([of(0)?, of(1)?, of(2)?])
    };
    let joint = |link: &Value| {
        let [roll, pitch, yaw] = three(&link["rpy_rad"])?;
        let upright = times(
            &turn([0.0, 0.0, 1.0], yaw),
            &times(&turn([0.0, 1.0, 0.0], pitch), &turn([1.0, 0.0, 0.0], roll)),
        );
        let of: fn(&Pose) -> f64 = match link["joint"].as_str()? {
            "base_yaw" => |pose| pose.base_yaw,
            "shoulder" => |pose| pose.shoulder,
            "elbow" => |pose| pose.elbow,
            "head_roll" => |pose| pose.head_roll,
            "head_pitch" => |pose| pose.head_pitch,
            _ => return None,
        };
        Some(Joint {
            of,
            sits: three(&link["origin_m"])?,
            turned: upright,
            about: three(&link["axis"])?,
            zero: link["angle_zero_rad"].as_f64()?,
        })
    };
    let joints: Option<Vec<Joint>> = links(&model)?.iter().map(joint).collect();
    joints.filter(|joints| joints.len() == 5)
}

/// Where the camera is, in metres from the lamp's foot on the desk (forward, left, up), and how it is turned.
struct Stands {
    at: Vec3,
    turned: Mat3,
}

impl Stands {
    fn of(pose: &Pose) -> Self {
        let mut stands = Self {
            at: [0.0; 3],
            turned: turn([0.0, 0.0, 1.0], 0.0),
        };
        for joint in ARM.iter() {
            stands.at = plus(stands.at, onto(&stands.turned, joint.sits));
            let turned = turn(joint.about, (joint.of)(pose) - joint.zero);
            stands.turned = times(&stands.turned, &times(&joint.turned, &turned));
        }
        stands
    }
}

fn turn(about: Vec3, by: f64) -> Mat3 {
    let length = dot(about, about).sqrt();
    let [x, y, z] = about.map(|part| part / length);
    let (s, c) = by.sin_cos();
    let rest = 1.0 - c;
    [
        [c + x * x * rest, x * y * rest - z * s, x * z * rest + y * s],
        [y * x * rest + z * s, c + y * y * rest, y * z * rest - x * s],
        [z * x * rest - y * s, z * y * rest + x * s, c + z * z * rest],
    ]
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn plus(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn onto(turned: &Mat3, way: Vec3) -> Vec3 {
    turned.map(|row| dot(row, way))
}

/// The same the other way round.
fn off(turned: &Mat3, way: Vec3) -> Vec3 {
    std::array::from_fn(|at| (0..3).map(|row| turned[row][at] * way[row]).sum())
}

fn times(a: &Mat3, b: &Mat3) -> Mat3 {
    a.map(|row| std::array::from_fn(|at| (0..3).map(|k| row[k] * b[k][at]).sum()))
}

/// How the points of the newest picture lie in the older one.
struct Way {
    was: Stands,
    now: Stands,
    older: Lens,
    /// How far off is what isn't the desk.
    far: f64,
    /// What the fit turned it by beyond the joints: to the left, up and over, in radians.
    more: Vec3,
}

impl Way {
    fn between(
        older: &Picture,
        was: &Pose,
        newer: &Picture,
        now: &Pose,
        goes_on: &dyn Fn() -> bool,
    ) -> Option<Self> {
        let mut way = Self {
            was: Stands::of(was),
            now: Stands::of(now),
            older: Lens::of(older.wide, older.high),
            far: FAR[0],
            more: [0.0; 3],
        };
        let coarse = [Plain::of(older, 40, 30), Plain::of(newer, 40, 30)];
        let step = 1f64.to_radians();
        let reach = (-REACH_DEG..=REACH_DEG).step_by(STEP_DEG);
        let mut tried = Vec::new();
        for far in FAR {
            way.far = far;
            let seen = way.seen(newer, &coarse[1], 1);
            for (left, up) in reach
                .clone()
                .flat_map(|x| reach.clone().map(move |y| (x, y)))
            {
                if !goes_on() {
                    return None;
                }
                let more = [f64::from(left) * step, f64::from(up) * step, 0.0];
                if let Some(apart) = way.apart(&seen, &coarse[0], more) {
                    tried.push((apart, far, more));
                }
            }
        }
        tried.sort_by(|a, b| a.0.total_cmp(&b.0));
        let wrong = tried.get(tried.len() / 2)?.0;
        // The best for each distance goes on: small, a wrong one often looks as good as the right one.
        let [half, most] = [80, 160]
            .map(|wide| [older, newer].map(|picture| Plain::of(picture, wide, wide * 3 / 4)));
        let mut nearest: Option<(f32, f64, Vec3)> = None;
        for far in FAR {
            let Some((_, _, more)) = tried.iter().find(|one| one.1 == far) else {
                continue;
            };
            (way.far, way.more) = (far, *more);
            let seen = way.seen(newer, &half[1], 1);
            if let Some(apart) = way.fit(&seen, &half[0], [1.0, 0.3], goes_on)
                && nearest.is_none_or(|(least, ..)| apart < least)
            {
                nearest = Some((apart, far, way.more));
            }
        }
        (_, way.far, way.more) = nearest?;
        let seen = way.seen(newer, &most[1], 2);
        let apart = way.fit(&seen, &most[0], [0.2, 0.08], goes_on)?;
        (apart <= FITS * wrong).then_some(way)
    }

    /// Turns it by smaller and smaller steps, in degrees, for as long as that fits better. How far apart they are then.
    fn fit(
        &mut self,
        seen: &[(Vec3, f32)],
        older: &Plain,
        steps: [f64; 2],
        goes_on: &dyn Fn() -> bool,
    ) -> Option<f32> {
        let mut best = self.apart(seen, older, self.more)?;
        for by in steps.map(f64::to_radians) {
            while let Some((apart, more)) = self.nearer(seen, older, by)
                && apart < best
            {
                if !goes_on() {
                    return None;
                }
                (best, self.more) = (apart, more);
            }
        }
        Some(best)
    }

    /// The best of a step to each side.
    fn nearer(&self, seen: &[(Vec3, f32)], older: &Plain, by: f64) -> Option<(f32, Vec3)> {
        (0..6)
            .filter_map(|which| {
                let mut more = self.more;
                more[which / 2] += if which % 2 == 0 { by } else { -by };
                Some((self.apart(seen, older, more)?, more))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Which way from the older camera what the newest shows in a point is.
    fn older_sees(&self, looks: Vec3) -> Vec3 {
        let looks = onto(&self.now.turned, looks);
        let down = -looks[2];
        // As far as the desk, if that is nearer.
        let away = if down * self.far > self.now.at[2] {
            self.now.at[2] / down
        } else {
            self.far
        };
        let from = plus(self.now.at, looks.map(|part| part * away));
        off(&self.was.turned, plus(from, self.was.at.map(|part| -part)))
    }

    /// Each so many points of the newest: which way it is from the older camera, and how light it is.
    fn seen(&self, newer: &Picture, plain: &Plain, every: usize) -> Vec<(Vec3, f32)> {
        let lens = Lens::of(newer.wide, newer.high);
        let by = newer.wide as f64 / plain.wide as f64;
        let place = |at: usize| (at as f64 + 0.5) * by - 0.5;
        (0..plain.high)
            .step_by(every)
            .flat_map(|y| (0..plain.wide).step_by(every).map(move |x| (x, y)))
            .map(|(x, y)| {
                let looks = lens.looks(place(x), place(y));
                (self.older_sees(looks), plain.light[y * plain.wide + x])
            })
            .collect()
    }

    /// How far apart the two are, turned by `more`: the mean of what both show. None where that is too little.
    fn apart(&self, seen: &[(Vec3, f32)], older: &Plain, more: Vec3) -> Option<f32> {
        let by = older.wide as f64 / (2.0 * self.older.middle[0] + 1.0);
        let (mut sum, mut both) = (0.0, 0usize);
        for (way, light) in seen {
            let (x, y) = self.older.shows(turned_more(*way, more));
            if let Some(was) = older.at((x + 0.5) * by - 0.5, (y + 0.5) * by - 0.5) {
                sum += (light - was).abs().min(MOST_APART);
                both += 1;
            }
        }
        (both as f64 >= LEAST_SHARED * seen.len() as f64).then(|| sum / both as f32)
    }

    /// Where each point of the newest is in the older one; none where that doesn't show it.
    fn whole(&self, newer: &Picture) -> Vec<Option<(f64, f64)>> {
        let lens = Lens::of(newer.wide, newer.high);
        let most = self.older.middle.map(|middle| 2.0 * middle);
        (0..newer.wide * newer.high)
            .map(|at| {
                let looks = lens.looks((at % newer.wide) as f64, (at / newer.wide) as f64);
                let (x, y) = (self.older).shows(turned_more(self.older_sees(looks), self.more));
                ((0.0..=most[0]).contains(&x) && (0.0..=most[1]).contains(&y)).then_some((x, y))
            })
            .collect()
    }
}

/// A little turn more: to the left, up and over.
fn turned_more([forward, left, up]: Vec3, [by_left, by_up, over]: Vec3) -> Vec3 {
    [
        forward - by_left * left - by_up * up,
        left + by_left * forward - over * up,
        up + by_up * forward + over * left,
    ]
}

/// A picture small and grey, without how light it is on the whole and from side to side, and by its own contrast: a cloud before the sun moves nothing.
struct Plain {
    wide: usize,
    high: usize,
    light: Vec<f32>,
}

impl Plain {
    fn of(picture: &Picture, wide: usize, high: usize) -> Self {
        let mut sums = vec![(0u32, 0u32); wide * high];
        for (at, point) in picture.rgb.chunks_exact(3).enumerate() {
            let (x, y) = (at % picture.wide, at / picture.wide);
            let sum = &mut sums[y * high / picture.high * wide + x * wide / picture.wide];
            let [r, g, b] = [point[0], point[1], point[2]].map(u32::from);
            *sum = (sum.0 + 2 * r + 5 * g + b, sum.1 + 8);
        }
        let grey: Vec<f32> = (sums.iter())
            .map(|(sum, n)| *sum as f32 / (*n).max(1) as f32)
            .collect();
        let around = around(&grey, wide, high, wide / 10);
        let mut light: Vec<f32> = grey.iter().zip(&around).map(|(a, b)| a - b).collect();
        let contrast = light.iter().map(|one| one.abs()).sum::<f32>() / light.len() as f32;
        light.iter_mut().for_each(|one| *one /= contrast.max(1.0));
        Self { wide, high, light }
    }

    fn at(&self, x: f64, y: f64) -> Option<f32> {
        let within = |at: f64, of: usize| at >= 0.0 && at < (of - 1) as f64;
        if !within(x, self.wide) || !within(y, self.high) {
            return None;
        }
        let (left, top) = (x as usize, y as usize);
        let (across, along) = ((x - left as f64) as f32, (y - top as f64) as f32);
        let row = &self.light[top * self.wide + left..];
        let below = &row[self.wide..];
        let upper = row[0] * (1.0 - across) + row[1] * across;
        let lower = below[0] * (1.0 - across) + below[1] * across;
        Some(upper * (1.0 - along) + lower * along)
    }
}

/// The mean of what lies up to `reach` points around each.
fn around(grey: &[f32], wide: usize, high: usize, reach: usize) -> Vec<f32> {
    let mut sums = vec![0f64; (wide + 1) * (high + 1)];
    for y in 0..high {
        let mut row = 0f64;
        for x in 0..wide {
            row += f64::from(grey[y * wide + x]);
            sums[(y + 1) * (wide + 1) + x + 1] = sums[y * (wide + 1) + x + 1] + row;
        }
    }
    let part = |at: usize, of: usize| (at.saturating_sub(reach), (at + reach + 1).min(of));
    (0..wide * high)
        .map(|at| {
            let ((left, right), (top, bottom)) = (part(at % wide, wide), part(at / wide, high));
            let to = |x: usize, y: usize| sums[y * (wide + 1) + x];
            let sum = to(right, bottom) - to(left, bottom) - to(right, top) + to(left, top);
            (sum / ((right - left) * (bottom - top)) as f64) as f32
        })
        .collect()
}

/// The largest part of the newest picture, its sides along the picture's, in which the older one shows each point: left, top, right and bottom.
fn both_show<T>(on: &[Option<T>], wide: usize, high: usize) -> [usize; 4] {
    let mut above = vec![0usize; wide + 1];
    let (mut best, mut most) = ([0; 4], 0);
    for y in 0..high {
        for x in 0..wide {
            above[x] = if on[y * wide + x].is_some() {
                above[x] + 1
            } else {
                0
            };
        }
        // From where each height still open began; the last, always none, closes them all.
        let mut open: Vec<(usize, usize)> = Vec::new();
        for (x, tall) in above.iter().copied().enumerate() {
            let mut from = x;
            while let Some((began, height)) = open.last().copied()
                && height >= tall
            {
                open.pop();
                if height * (x - began) > most {
                    most = height * (x - began);
                    best = [began, y + 1 - height, x, y + 1];
                }
                from = began;
            }
            open.push((from, tall));
        }
    }
    best
}

#[cfg(test)]
pub(crate) mod tests;
