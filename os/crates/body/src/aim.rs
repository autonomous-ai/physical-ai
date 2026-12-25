//! The whole-arm aim (the PM's 12:55 on #12464): the five joint counts that
//! point the camera a given way, from every joint and not only the base's
//! turn and the head's pitch. A pure function of the way to look, inside V1's
//! stops and past V1's anti-tip rule, shaped like V1's aim presets.
//!
//! - **The kinematics** are V1's body model, the one the anti-tip rule reads
//!   (`deploy/lamp-4ace/lean-first-software.json`, [`crate::cog`]): each
//!   count is an angle about the servo's midpoint, and each joint turns about
//!   its link's axis from the maker's drawings (`robots/lamp/urdf/lamp.urdf`).
//! - **The camera looks along the head's +x** ([`CAMERA`], Brain Loop's
//!   kinematics, #12464 c7981887047). At this body's stand pose it then looks
//!   15° up, so a sitting person's face is in its 62.5°-tall picture, as the
//!   gaze finds faces there every day. The roll alone pans the view with its
//!   height held to 3°, as a device test saw
//!   (`robots/lamp/docs/vision-tracking.md`, "Vertical centring").
//! - **The stops** are V1's ([`STOPS`]): its calibrated span for the base's
//!   turn and its `SAFETY.md` limits for the rest, as encoder counts (Mood's
//!   table, #12464 c7981443745, and #12611). A V1 number is a share of the
//!   joint's calibrated span, not degrees.
//! - **The tipping**: a look is the lamp's own, so it leans back no farther
//!   than [`crate::cog::LOOK_MM`] and sits off the base's axis no farther
//!   than 85% of [`crate::cog::CLIP_MM`] ([`crate::cog::WARN_SHARE`]), as
//!   the body's own clips keep, so the stood-up pose and the counts' rounding
//!   never take a whole-arm look to the 22 mm at which the body refuses it.
//! - **The lamp meeting itself or the desk**: every posture the search takes
//!   is one the CAD sweep calls clear ([`crate::collide::judge`]), at the
//!   base's own turn and in whole counts (Reviewer 4 and Brain Loop on #12717:
//!   32 of the old aim's 396 looks had the head in the base or the desk,
//!   every close look among them). A look whose clear postures all point
//!   farther off is reached as near as they come.
//! - **The shape**: of the postures that point the camera within 2° of the
//!   best, the one nearest V1's aim presets or the stand pose, with the base
//!   turned toward where it looks and the head square to it. A close look
//!   (to read a page) takes the lowest camera instead, the base kept near
//!   square.
//!
//! The search: a coarse grid of the four arm joints with the base at its
//! middle, filtered once by the stops and the tipping (neither depends on
//! the base's turn), then the base turned toward the look, then a damped
//! least-squares step that reaches the look with every joint while the
//! joints it does not need move toward the shape: about 6,000 turns of a
//! vector and at most 3 × 60 steps of about 15 passes over the body model
//! each, and the grid made once at first use. Not yet timed on a lamp: the
//! change that joins it to a look runs it off the motor loop's step.

use crate::{JOINT_COUNT, cog};
use pai_lean::Geometry;
use pai_msgs::DrawnMove;
use std::f64::consts::TAU;
use std::sync::LazyLock;

/// A way to look, from the lamp's base: `across_deg` round from its front
/// (its left positive, as `look_left` turns), `up_deg` above level (below,
/// negative). `close`: as near as it can come, to read a page on the desk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub across_deg: f64,
    pub up_deg: f64,
    pub close: bool,
}

/// The joints that point the camera nearest the look asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    /// Encoder counts by servo ID 1..5: base yaw, shoulder, elbow, head
    /// roll, head pitch.
    pub counts: [u16; JOINT_COUNT],
    /// How far the camera points from the look asked, in degrees: 0 within
    /// rounding when the look is in reach.
    pub off_deg: f64,
    /// Where the camera's axis points, as a [`Look`] would say it.
    pub across_deg: f64,
    pub up_deg: f64,
    /// The camera's place, millimetres from the base's axis at the desk:
    /// forward, left, up.
    pub camera_mm: [f64; 3],
    /// The sweep calls the pose clear ([`crate::collide::judge`]). False only
    /// if no posture the search tried was: the aim then gives the nearest
    /// one unchecked, and whoever plays it says so in the journal or refuses
    /// it. Every look the tests try is clear on today's grid.
    pub clear: bool,
}

/// V1's stops as encoder counts by servo ID 1..5, low then high, rounded
/// inward: the base's turn its calibrated span (847 to 3,275, ±100%; V1's
/// `SAFETY.md` ±105% lies past what the servo itself stops at), the rest V1's
/// `SAFETY.md` `joint_limits` on its calibration
/// (`hal/calibration/robots/hal_follower/hal.json` on `v1-final`): shoulder
/// −2 to 67%, elbow −11 to 77%, roll ±60%, head pitch −89 to 57%. In degrees
/// from each span's middle: ±107, −4 to 121, −20 to 139, ±69, −63 to 40.
pub const STOPS: [[u16; 2]; JOINT_COUNT] = [
    [847, 3275],
    [2007, 3419],
    [1823, 3624],
    [1148, 2727],
    [1553, 2725],
];

/// The postures a look is shaped like, by servo ID 1..5: V1's aim presets
/// (`hal/presets.py` on `v1-final`, its shares on its calibration; `left`
/// and `right` left out, which V1 calls "known to be wrong") and this body's
/// stand pose ([`crate::poses`]).
pub const SHAPES: [(&str, [u16; JOINT_COUNT]); 7] = [
    ("stand", [2048, 2657, 2602, 2048, 1772]),
    ("center", [2061, 2559, 2928, 2069, 2509]),
    ("desk", [2068, 2887, 2926, 2059, 2507]),
    ("wall", [2068, 2437, 2926, 1938, 2219]),
    ("up", [2056, 2846, 3378, 2055, 2492]),
    ("down", [2061, 2211, 2355, 2003, 2203]),
    ("user", [2061, 2580, 2723, 2069, 1962]),
];

/// The middle count, an angle of 0 in the body model.
const MIDDLE: f64 = 2048.0;
/// Postures within this many degrees of the best are judged by their shape.
const NEAR_DEG: f64 = 2.0;
/// When no posture reaches the look, the most natural within this many
/// degrees of the nearest is taken, not one folded or turned for the last
/// few degrees.
const OUT_OF_REACH_DEG: f64 = 3.0;
/// Kept this far inside the tipping limits, so the counts once rounded
/// stay inside them.
const TIP_SPARE_MM: f64 = 0.25;
/// A close look's cameras this near in height count as as low.
const CLOSE_EVEN_MM: f64 = 5.0;
/// Straighter up or down than this, the look has no heading of its own:
/// the base stays square.
const STRAIGHT: f64 = 0.985;

type Vec3 = [f64; 3];
type Quat = [f64; 4];

fn mul(a: Quat, b: Quat) -> Quat {
    let [w1, x1, y1, z1] = a;
    let [w2, x2, y2, z2] = b;
    [
        w1 * w2 - x1 * x2 - y1 * y2 - z1 * z2,
        w1 * x2 + x1 * w2 + y1 * z2 - z1 * y2,
        w1 * y2 - x1 * z2 + y1 * w2 + z1 * x2,
        w1 * z2 + x1 * y2 - y1 * x2 + z1 * w2,
    ]
}

fn about(axis: Vec3, angle: f64) -> Quat {
    let length = dot(axis, axis).sqrt();
    let (sin, cos) = (angle / 2.0).sin_cos();
    [
        cos,
        axis[0] / length * sin,
        axis[1] / length * sin,
        axis[2] / length * sin,
    ]
}

fn rotate(q: Quat, v: Vec3) -> Vec3 {
    let p = mul(mul(q, [0.0, v[0], v[1], v[2]]), [q[0], -q[1], -q[2], -q[3]]);
    [p[1], p[2], p[3]]
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Degrees between two unit vectors.
fn apart(a: Vec3, b: Vec3) -> f64 {
    dot(a, b).clamp(-1.0, 1.0).acos().to_degrees()
}

struct Part {
    index: usize,
    origin: Vec3,
    fixed: Quat,
    axis: Vec3,
    zero: f64,
}

/// The camera's axis in the head's frame: its +x.
pub const CAMERA: [f64; 3] = [1.0, 0.0, 0.0];

static CHAIN: LazyLock<Vec<Part>> = LazyLock::new(|| {
    let geometry = Geometry::from_json(include_str!(
        "../../../deploy/lamp-4ace/lean-first-software.json"
    ))
    .expect("V1's body model parses");
    geometry
        .links
        .iter()
        .map(|link| {
            let [roll, pitch, yaw] = link.rpy_rad;
            Part {
                index: link.joint.index(),
                origin: link.origin_m,
                fixed: mul(
                    mul(about([0.0, 0.0, 1.0], yaw), about([0.0, 1.0, 0.0], pitch)),
                    about([1.0, 0.0, 0.0], roll),
                ),
                axis: link.axis,
                zero: link.angle_zero_rad,
            }
        })
        .collect()
});

/// Where the camera points (a unit vector: forward, left, up) and where it
/// is (metres from the base's axis at the desk), at `counts` by servo ID.
pub fn camera(counts: [f32; JOINT_COUNT]) -> (Vec3, Vec3) {
    let angles = counts.map(|count| (f64::from(count) - MIDDLE) * TAU / 4096.0);
    let mut rotation: Quat = [1.0, 0.0, 0.0, 0.0];
    let mut origin: Vec3 = [0.0; 3];
    for part in CHAIN.iter() {
        let moved = rotate(rotation, part.origin);
        origin = [
            origin[0] + moved[0],
            origin[1] + moved[1],
            origin[2] + moved[2],
        ];
        rotation = mul(
            mul(rotation, part.fixed),
            about(part.axis, angles[part.index] - part.zero),
        );
    }
    (rotate(rotation, CAMERA), origin)
}

/// How far to its left (right, negative) and how far above level (below, negative) the camera points,
/// in degrees, with the joints at these angles from the middle of each servo's turn, as
/// `body/joint_states` has them. To its left is told off straight ahead, so a look down at the desk is
/// to neither side.
pub fn points(angles: [f64; JOINT_COUNT]) -> (f64, f64) {
    let [_, left, up] = camera(f32s(angles.map(|angle| MIDDLE + angle * 4096.0 / TAU))).0;
    let degrees = |part: f64| part.clamp(-1.0, 1.0).asin().to_degrees();
    (degrees(left), degrees(up))
}

/// A unit vector's way as a [`Look`] says it: across, then up, in degrees.
fn way(direction: Vec3) -> (f64, f64) {
    (
        direction[1].atan2(direction[0]).to_degrees(),
        direction[2].clamp(-1.0, 1.0).asin().to_degrees(),
    )
}

fn unit(look: Look) -> Vec3 {
    let (across, up) = (look.across_deg.to_radians(), look.up_deg.to_radians());
    [up.cos() * across.cos(), up.cos() * across.sin(), up.sin()]
}

/// Each joint's span a look may take it in, by servo ID: low and high
/// counts.
type Spans = [[f64; 2]; JOINT_COUNT];

/// The whole of every joint's stops.
fn full_span() -> Spans {
    STOPS.map(|stop| stop.map(f64::from))
}

fn within_stops(counts: [f32; JOINT_COUNT], spans: Spans) -> bool {
    counts
        .iter()
        .zip(spans)
        .all(|(count, [low, high])| (low..=high).contains(&f64::from(*count)))
}

fn to_stops(counts: [f64; JOINT_COUNT], spans: Spans) -> [f64; JOINT_COUNT] {
    std::array::from_fn(|i| counts[i].clamp(spans[i][0], spans[i][1]))
}

fn f32s(counts: [f64; JOINT_COUNT]) -> [f32; JOINT_COUNT] {
    counts.map(|count| count as f32)
}

/// Inside the stops and the tipping limits, with [`TIP_SPARE_MM`] to spare,
/// and clear of the lamp and the desk as the sweep judges it ([`clear`]).
fn allowed(counts: [f64; JOINT_COUNT], spans: Spans) -> bool {
    let at = f32s(counts);
    within_stops(at, spans)
        && cog::lean_back_mm(at) <= cog::LOOK_MM - TIP_SPARE_MM
        && cog::off_axis_mm(at) <= cog::CLIP_MM * cog::WARN_SHARE - TIP_SPARE_MM
        && clear(counts)
}

/// The sweep calls the pose clear ([`crate::collide::judge`]): no corner of
/// its cell has the head in the lamp or the desk, and it lies inside what was
/// swept. Judged at the base's own turn, since a few of the sweep's
/// collisions happen at some turns and not others.
fn clear(counts: [f64; JOINT_COUNT]) -> bool {
    crate::collide::judge(f32s(counts)) == crate::collide::Sweep::Clear
}

/// `counts` rounded to whole counts: the nearest, or, if that one isn't
/// [`clear`], the first of the poses a count either side on each joint that
/// is. A clear pose near a cell's edge, or a stop a fraction of a degree past
/// the sweep (the head's roll at ±69.04°), may round across it.
fn whole(counts: [f64; JOINT_COUNT]) -> [f64; JOINT_COUNT] {
    let nearest = counts.map(f64::round);
    if clear(nearest) || !clear(counts) {
        return nearest;
    }
    (0..1_usize << JOINT_COUNT)
        .map(|sides| {
            std::array::from_fn(|joint| {
                if sides >> joint & 1 == 1 {
                    counts[joint].ceil()
                } else {
                    counts[joint].floor()
                }
            })
        })
        .find(|pose| clear(*pose))
        .unwrap_or(nearest)
}

fn pointing(counts: [f64; JOINT_COUNT]) -> Vec3 {
    camera(f32s(counts)).0
}

/// The grid's postures inside the stops and the tipping limits, the base at
/// its middle, with where each points the camera.
static GRID: LazyLock<Vec<([f64; JOINT_COUNT], Vec3)>> = LazyLock::new(|| {
    let steps = |joint: usize, count: usize, middle: bool| -> Vec<f64> {
        let [low, high] = STOPS[joint].map(f64::from);
        let mut steps: Vec<f64> = (0..count)
            .map(|k| low + (high - low) * k as f64 / (count - 1) as f64)
            .collect();
        if middle {
            steps.push(MIDDLE);
        }
        steps
    };
    let mut grid = Vec::new();
    for shoulder in steps(1, 12, false) {
        for elbow in steps(2, 12, false) {
            for roll in steps(3, 7, true) {
                for pitch in steps(4, 12, false) {
                    let counts = [MIDDLE, shoulder, elbow, roll, pitch];
                    if allowed(counts, full_span()) {
                        grid.push((counts, pointing(counts)));
                    }
                }
            }
        }
    }
    grid
});

/// The base's count that turns `direction` (pointed with the base at its
/// middle) toward `target`'s heading, held to its stops, and where the camera
/// then points. The base's turn is the chain's first joint, about the
/// vertical through its own origin: it turns the whole pointing about the
/// vertical, fewer counts to the left.
fn turned(direction: Vec3, target: Vec3, base: [f64; 2]) -> (f64, Vec3) {
    let mut turn = target[1].atan2(target[0]) - direction[1].atan2(direction[0]);
    turn = (turn + std::f64::consts::PI).rem_euclid(TAU) - std::f64::consts::PI;
    let [low, high] = base;
    let yaw = (MIDDLE - turn * 4096.0 / TAU).clamp(low, high);
    let angle = (MIDDLE - yaw) * TAU / 4096.0;
    let (sin, cos) = angle.sin_cos();
    let pointed = [
        direction[0] * cos - direction[1] * sin,
        direction[0] * sin + direction[1] * cos,
        direction[2],
    ];
    (yaw, pointed)
}

/// The base's count square to the look: turned to its heading, or at its
/// middle for one straight up or down.
fn square_yaw(target: Vec3, base: [f64; 2]) -> f64 {
    let [low, high] = base;
    if target[2].abs() > STRAIGHT {
        return MIDDLE.clamp(low, high);
    }
    (MIDDLE - target[1].atan2(target[0]) * 4096.0 / TAU).clamp(low, high)
}

fn nearest_shape(counts: [f64; JOINT_COUNT]) -> [f64; JOINT_COUNT] {
    let arm = |shape: &[u16; JOINT_COUNT]| -> f64 {
        (1..JOINT_COUNT)
            .map(|i| (counts[i] - f64::from(shape[i])).abs())
            .sum()
    };
    let (_, shape) = SHAPES
        .iter()
        .min_by(|(_, a), (_, b)| arm(a).total_cmp(&arm(b)))
        .expect("there are shapes");
    shape.map(f64::from)
}

/// How far a posture is from its shape, in counts: the arm from the nearest
/// preset, and the base from square to the look. A close look ranks by the
/// camera's height instead, in tenths of a millimetre, with the base's turn
/// from square: a millimetre lower is worth 10 counts of turn.
fn unlikeness(counts: [f64; JOINT_COUNT], target: Vec3, close: bool, base: [f64; 2]) -> f64 {
    if close {
        // The lowest camera, by 5 mm steps: of cameras about as low, the base
        // nearest square, so a few millimetres don't turn the base a quarter
        // round (as near as the sweep lets a page be read, the lowest clear
        // postures lie within 4 mm of each other at any turn).
        let height_mm = camera(f32s(counts)).1[2] * 1000.0;
        return (height_mm / CLOSE_EVEN_MM).round() * 10_000.0
            + (counts[0] - square_yaw(target, base)).abs();
    }
    let shape = nearest_shape(counts);
    (1..JOINT_COUNT)
        .map(|i| (counts[i] - shape[i]).abs())
        .sum::<f64>()
        + (counts[0] - square_yaw(target, base)).abs()
}

fn inverse(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let [[a, b, c], [d, e, f], [g, h, i]] = m;
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if det.abs() < 1e-30 {
        return None;
    }
    Some([
        [
            (e * i - f * h) / det,
            (c * h - b * i) / det,
            (b * f - c * e) / det,
        ],
        [
            (f * g - d * i) / det,
            (a * i - c * g) / det,
            (c * d - a * f) / det,
        ],
        [
            (d * h - e * g) / det,
            (b * g - a * h) / det,
            (a * e - b * d) / det,
        ],
    ])
}

/// How hard each step of [`refine`] moves the joints a look doesn't need:
/// the base toward square, and the arm and the head toward V1's shapes.
#[derive(Clone, Copy)]
struct Pull {
    base: f64,
    shape: f64,
}

impl Pull {
    const NONE: Pull = Pull {
        base: 0.0,
        shape: 0.0,
    };
}

/// Steps from `start` toward pointing at `target` with every joint, damped
/// least squares, inside the stops and the tipping limits. With `pull`, the
/// joints the look leaves free move toward the shape meanwhile (each step
/// may lose 0.05° of aim for it); without, each step must point nearer.
fn refine(
    start: [f64; JOINT_COUNT],
    target: Vec3,
    steps: usize,
    pull: Pull,
    spans: Spans,
) -> [f64; JOINT_COUNT] {
    const DAMPING: f64 = 1e-7;
    const NUDGE: f64 = 2.0;
    let mut counts = start;
    for _ in 0..steps {
        let pointed = pointing(counts);
        let error: Vec3 = std::array::from_fn(|i| target[i] - pointed[i]);
        let mut jacobian = [[0.0; JOINT_COUNT]; 3];
        for joint in 0..JOINT_COUNT {
            let mut nudged = counts;
            nudged[joint] += NUDGE;
            let moved = pointing(nudged);
            for (row, (after, before)) in jacobian.iter_mut().zip(moved.iter().zip(pointed)) {
                row[joint] = (after - before) / NUDGE;
            }
        }
        let square: [[f64; 3]; 3] = std::array::from_fn(|a| {
            std::array::from_fn(|b| {
                (0..JOINT_COUNT)
                    .map(|m| jacobian[a][m] * jacobian[b][m])
                    .sum::<f64>()
                    + if a == b { DAMPING } else { 0.0 }
            })
        });
        let Some(weights) = inverse(square) else {
            break;
        };
        // The pseudo-inverse, joint by error component.
        let pseudo: [[f64; 3]; JOINT_COUNT] = std::array::from_fn(|joint| {
            std::array::from_fn(|b| (0..3).map(|a| jacobian[a][joint] * weights[a][b]).sum())
        });
        let shape = nearest_shape(counts);
        // The step that reaches the look while the joints it doesn't need
        // move toward the shape (`arm` true) or only the base toward square.
        let step = |arm: bool| -> [f64; JOINT_COUNT] {
            let toward: [f64; JOINT_COUNT] = std::array::from_fn(|joint| {
                if joint == 0 {
                    pull.base * (square_yaw(target, spans[0]) - counts[joint])
                } else if arm {
                    pull.shape * (shape[joint] - counts[joint])
                } else {
                    0.0
                }
            });
            let toward_moves: Vec3 =
                std::array::from_fn(|i| (0..JOINT_COUNT).map(|j| jacobian[i][j] * toward[j]).sum());
            std::array::from_fn(|joint| {
                (0..3)
                    .map(|i| pseudo[joint][i] * (error[i] - toward_moves[i]))
                    .sum::<f64>()
                    + toward[joint]
            })
        };
        let before = apart(pointed, target);
        let slack = if pull.base > 0.0 || pull.shape > 0.0 {
            0.05
        } else {
            -1e-9
        };
        // A shape that lies where the lamp meets itself refuses every share
        // of the step; the base's turn toward square is still tried.
        let tries = if pull.shape > 0.0 {
            vec![step(true), step(false)]
        } else {
            vec![step(false)]
        };
        let next = tries.iter().find_map(|step| {
            let mut share = 1.0;
            for _ in 0..8 {
                let next = to_stops(std::array::from_fn(|j| counts[j] + share * step[j]), spans);
                if allowed(next, spans) && apart(pointing(next), target) <= before + slack {
                    return Some(next);
                }
                share /= 2.0;
            }
            None
        });
        let Some(next) = next else {
            break;
        };
        counts = next;
    }
    counts
}

/// The joints that point the camera the way `look` asks, or as near as V1's
/// stops and anti-tip rule let them, shaped like V1's aim presets. Pure: the
/// same look gives the same counts.
pub fn aim(look: Look) -> Aim {
    aim_within(look, STOPS[0])
}

/// As [`aim`], with the base's turn held to `base` (low and high counts,
/// inside its stops): the reach the body gives a look now, such as its own
/// yaw reach either side of home while the lamp's reach map doesn't cover
/// the turn (#12607). The arm and the head do the rest of the turn. A span
/// outside the stops is cut to them; one wholly outside keeps the base at
/// the nearer stop.
pub fn aim_within(look: Look, base: [u16; 2]) -> Aim {
    let mut spans = STOPS;
    spans[0] = base;
    aim_inside(look, spans)
}

/// As [`aim`], with every joint held to a span (low and high counts, by
/// servo ID, each cut to its stops): the reach the body gives a move from
/// its pose now. The grid's postures outside the arm's spans are left out;
/// with none inside, V1's shapes held to the spans start the search.
pub fn aim_inside(look: Look, spans: [[u16; 2]; JOINT_COUNT]) -> Aim {
    let spans: Spans = std::array::from_fn(|i| {
        let [stop_low, stop_high] = STOPS[i];
        let low = spans[i][0].clamp(stop_low, stop_high);
        [f64::from(low), f64::from(spans[i][1].clamp(low, stop_high))]
    });
    let base = spans[0];
    let target = unit(look);
    let inside = |counts: &[f64; JOINT_COUNT]| {
        (1..JOINT_COUNT).all(|i| (spans[i][0]..=spans[i][1]).contains(&counts[i]))
    };
    let mut starts: Vec<([f64; JOINT_COUNT], Vec3)> = GRID
        .iter()
        .filter(|(counts, _)| inside(counts))
        .copied()
        .collect();
    if starts.is_empty() {
        let mut middle = to_stops(SHAPES[0].1.map(f64::from), spans);
        middle[0] = MIDDLE;
        starts.push((middle, pointing(middle)));
    }
    let mut candidates: Vec<(f64, [f64; JOINT_COUNT])> = starts
        .iter()
        .map(|(counts, direction)| {
            let (yaw, pointed) = turned(*direction, target, base);
            let mut counts = *counts;
            counts[0] = yaw;
            (apart(pointed, target), counts)
        })
        .collect();
    // The grid was judged with the base at its middle: turned, a start may
    // meet the lamp, so it's left out while any start is clear.
    if candidates.iter().any(|(_, counts)| clear(*counts)) {
        candidates.retain(|(_, counts)| clear(*counts));
    }
    let best = candidates
        .iter()
        .map(|(off, _)| *off)
        .fold(f64::INFINITY, f64::min);
    candidates.retain(|(off, _)| *off <= best + NEAR_DEG);
    candidates.sort_by(|(off_a, a), (off_b, b)| {
        unlikeness(*a, target, look.close, base)
            .total_cmp(&unlikeness(*b, target, look.close, base))
            .then(off_a.total_cmp(off_b))
    });
    let mut picks: Vec<(f64, f64, [f64; JOINT_COUNT])> = candidates
        .iter()
        .take(3)
        .map(|(_, start)| {
            // A close look takes the lowest camera, not V1's shapes; its base
            // still turns toward square.
            let pull = Pull {
                base: 0.2,
                shape: if look.close { 0.0 } else { 0.2 },
            };
            let shaped = refine(*start, target, 30, pull, spans);
            let counts = whole(refine(shaped, target, 30, Pull::NONE, spans));
            (
                apart(pointing(counts), target),
                unlikeness(counts, target, look.close, base),
                counts,
            )
        })
        .collect();
    if picks.iter().any(|(_, _, counts)| clear(*counts)) {
        picks.retain(|(_, _, counts)| clear(*counts));
    }
    let nearest = picks
        .iter()
        .map(|(off, _, _)| *off)
        .fold(f64::INFINITY, f64::min);
    let reach = if nearest <= NEAR_DEG {
        NEAR_DEG
    } else {
        OUT_OF_REACH_DEG
    };
    picks.retain(|(off, _, _)| *off <= nearest + reach);
    picks.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    let (off_deg, _, counts) = picks[0];
    let (pointed, at) = camera(f32s(counts));
    let (across_deg, up_deg) = way(pointed);
    Aim {
        counts: counts.map(|count| count as u16),
        off_deg,
        across_deg,
        up_deg,
        camera_mm: at.map(|metres| metres * 1000.0),
        clear: clear(counts),
    }
}

/// The whole-arm looks every body plays by name on `body/move` (contract
/// 0.71), shaped like V1's aim presets: down at a page on the desk from
/// close, at the person's face, up at the wall ahead, and to either side; and
/// high up and down ahead (0.197), the ways between those.
pub const MOVES: [(&str, Look); 7] = [
    (
        "aim_desk",
        Look {
            across_deg: 0.0,
            up_deg: -88.0,
            close: true,
        },
    ),
    (
        "aim_user",
        Look {
            across_deg: 0.0,
            up_deg: 15.0,
            close: false,
        },
    ),
    (
        "aim_wall",
        Look {
            across_deg: 0.0,
            up_deg: 25.0,
            close: false,
        },
    ),
    (
        "aim_left",
        Look {
            across_deg: 45.0,
            up_deg: 0.0,
            close: false,
        },
    ),
    (
        "aim_right",
        Look {
            across_deg: -45.0,
            up_deg: 0.0,
            close: false,
        },
    ),
    (
        "aim_up",
        Look {
            across_deg: 0.0,
            up_deg: 50.0,
            close: false,
        },
    ),
    (
        "aim_down",
        Look {
            across_deg: 0.0,
            up_deg: -35.0,
            close: false,
        },
    ),
];

/// The look a whole-arm move's name asks, if it is one of [`MOVES`].
pub fn named(name: &str) -> Option<Look> {
    MOVES
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, look)| *look)
}

/// Between two frames of a whole-arm move.
pub const STEP_MS: u16 = 100;
/// How long a whole-arm look holds once it is there: long enough for the
/// eyes to take a settled frame, as a person looks and takes it in.
pub const HOLD_MS: u32 = 3_000;
/// The quickest a whole-arm look eases in: about a second, as a person
/// turns to look, never a snap.
const EASE_LEAST_MS: u32 = 1_000;
/// The share of each joint's fastest ([`crate::moves::FASTEST`]) an ease
/// averages, so its middle, half as fast again, stays under it.
const EASE_SHARE: f32 = 0.5;

/// A whole-arm look as a move the body plays from `pose` (counts by servo
/// ID): its frames as offsets from the pose (pitch, roll, yaw, shoulder,
/// elbow, as a drawn move has them), from nothing, eased in, held
/// [`HOLD_MS`], eased back to nothing, every joint held to `spans` (by
/// servo ID, the reach the body gives the move now, [`aim_inside`]). A
/// newer move may take over from the moment it is there (`hand_over_at_ms`,
/// the end of the ease in): the hold is for a look nothing follows. Within
/// the bounds a drawn move keeps ([`crate::moves::check_reach`]): at most
/// 10 s, and no joint faster than its fastest.
pub fn frames(look: Look, pose: [u16; JOINT_COUNT], spans: [[u16; 2]; JOINT_COUNT]) -> DrawnMove {
    frames_from(look, pose, spans, [0; JOINT_COUNT])
}

/// The same look begun from `held`, the offsets (a drawn move's order) an
/// earlier look holds the lamp at over `pose`, not from the pose itself: one
/// ease from there to where it looks, and the way back to nothing as ever.
pub fn frames_from(
    look: Look,
    pose: [u16; JOINT_COUNT],
    spans: [[u16; 2]; JOINT_COUNT],
    held: [i16; JOINT_COUNT],
) -> DrawnMove {
    let aim = aim_inside(look, spans);
    // A drawn move's order: pitch, roll, yaw, shoulder, elbow.
    const ORDER: [usize; JOINT_COUNT] = [4, 3, 0, 1, 2];
    let offset: [f32; JOINT_COUNT] =
        ORDER.map(|joint| f32::from(aim.counts[joint]) - f32::from(pose[joint]));
    let step = u32::from(STEP_MS);
    // How long the ease from `from` to where it looks takes.
    let ease_ms = |from: [f32; JOINT_COUNT]| {
        let slowest_ms = std::iter::zip(offset, from)
            .zip(crate::moves::FASTEST)
            .map(|((to, from), fastest)| (to - from).abs() / (fastest * EASE_SHARE) * 1_000.0)
            .fold(0.0, f32::max);
        (slowest_ms.ceil() as u32).max(EASE_LEAST_MS).div_ceil(step) * step
    };
    let (held, home) = (held.map(f32::from), [0.0; JOINT_COUNT]);
    let (in_ms, back_ms) = (ease_ms(held), ease_ms(home));
    let hold_ms = HOLD_MS.min(10_000_u32.saturating_sub(in_ms + back_ms) / step * step);
    // Smooth in and out (3t² − 2t³): no jolt at either end.
    let eased = |from: [f32; JOINT_COUNT], k: u32, steps: u32| -> [i16; JOINT_COUNT] {
        let t = k as f32 / steps as f32;
        let share = t * t * (3.0 - 2.0 * t);
        std::array::from_fn(|joint| {
            (from[joint] + (offset[joint] - from[joint]) * share).round() as i16
        })
    };
    let (in_steps, back_steps) = (in_ms / step, back_ms / step);
    let mut all: Vec<[i16; JOINT_COUNT]> =
        (0..=in_steps).map(|k| eased(held, k, in_steps)).collect();
    all.extend(std::iter::repeat_n(
        eased(held, in_steps, in_steps),
        (hold_ms / step) as usize,
    ));
    all.extend((0..back_steps).rev().map(|k| eased(home, k, back_steps)));
    DrawnMove {
        step_ms: STEP_MS,
        frames: all,
        hand_over_at_ms: Some(in_ms),
        path: Default::default(),
        as_it_is: false,
    }
}

#[cfg(test)]
mod tests;
