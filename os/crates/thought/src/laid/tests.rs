//! A room made of boxes, seen from where the arm really carries the camera: what is near moves more than what is far, as it does on a desk.
use super::*;

/// Numbers that look like chance, the same each time.
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as f64) / f64::from(1u32 << 31)
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }
}

#[derive(Clone)]
struct Thing {
    low: Vec3,
    high: Vec3,
    colour: [f64; 3],
    /// How large its pattern is, in metres.
    grain: f64,
    seed: u64,
}

impl Thing {
    fn on(at: Vec3, size: Vec3, colour: [f64; 3], grain: f64, seed: u64) -> Self {
        Self {
            low: [at[0] - size[0] / 2.0, at[1] - size[1] / 2.0, at[2]],
            high: [
                at[0] + size[0] / 2.0,
                at[1] + size[1] / 2.0,
                at[2] + size[2],
            ],
            colour,
            grain,
            seed,
        }
    }

    /// How far along `way` it is met, from outside or from within.
    fn met(&self, from: Vec3, way: Vec3) -> Option<f64> {
        let (mut near, mut far) = (f64::MIN, f64::MAX);
        for axis in 0..3 {
            let to = |side: f64| (side - from[axis]) / way[axis];
            let (a, b) = (to(self.low[axis]), to(self.high[axis]));
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        let at = if near > 1e-6 { near } else { far };
        (near <= far && at > 1e-6).then_some(at)
    }

    fn colour_at(&self, at: Vec3) -> [f64; 3] {
        let tile = at.map(|part| ((part + 1e-4) / self.grain).floor() as i64 as u64);
        let mix = tile.iter().fold(self.seed, |mix, part| {
            (mix ^ part)
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .rotate_left(29)
        });
        let light = 0.65 + 0.7 * ((mix >> 40) as f64 / f64::from(1u32 << 24));
        self.colour.map(|part| part * light)
    }
}

/// A desk with things on it, somebody behind it, and walls around. The first is the room itself.
fn room(seed: u64) -> Vec<Thing> {
    let mut by = Chance(seed.wrapping_mul(977) + 5);
    let (deep, wide) = (by.between(1.8, 4.0), by.between(1.4, 3.0));
    let mut room = vec![
        Thing {
            low: [-1.5, -wide, -0.75],
            high: [deep, wide, 1.8],
            colour: [150.0, 145.0, 135.0],
            grain: by.between(0.25, 0.6),
            seed,
        },
        Thing {
            low: [-0.3, -0.8, -0.03],
            high: [0.75, 0.8, 0.0],
            colour: [140.0, 105.0, 75.0],
            grain: by.between(0.06, 0.2),
            seed: seed + 1,
        },
    ];
    for one in 0..9 {
        let size = [
            by.between(0.04, 0.2),
            by.between(0.04, 0.25),
            by.between(0.03, 0.3),
        ];
        let side = if one % 2 == 0 { 1.0 } else { -1.0 };
        let at = [by.between(0.3, 0.65), side * by.between(0.1, 0.7), 0.0];
        let colour = std::array::from_fn(|_| by.between(40.0, 200.0));
        room.push(Thing::on(
            at,
            size,
            colour,
            by.between(0.03, 0.1),
            seed + 10 + one,
        ));
    }
    let side = by.between(-0.3, 0.3);
    room.push(Thing::on(
        [1.05, side, -0.3],
        [0.25, 0.45, 0.75],
        [60.0, 80.0, 130.0],
        0.12,
        seed + 30,
    ));
    room.push(Thing::on(
        [1.05, side, 0.47],
        [0.2, 0.17, 0.24],
        [200.0, 160.0, 140.0],
        0.05,
        seed + 31,
    ));
    room
}

const WIDE: usize = 320;
const HIGH: usize = 240;

/// What the camera sees there, with its noise, by our lens or the datasheet's; and what is met in each point.
fn seen_by(
    room: &[Thing],
    pose: &Pose,
    narrow: bool,
    dim: bool,
    noise: u64,
) -> (Vec<u8>, Vec<Vec3>) {
    let lens = Lens::of(WIDE, HIGH);
    let looks = |x: f64, y: f64| {
        if !narrow {
            return lens.looks(x, y);
        }
        let long = WIDE as f64 / 2.0 / 39f64.to_radians().tan();
        let [right, down] = [(x - lens.middle[0]) / long, (y - lens.middle[1]) / long];
        let length = (1.0 + right * right + down * down).sqrt();
        [1.0 / length, -right / length, -down / length]
    };
    let stands = Stands::of(pose);
    let mut by = Chance(noise);
    let (mut rgb, mut met) = (Vec::new(), Vec::new());
    let seen = |x: f64, y: f64| {
        let way = onto(&stands.turned, looks(x, y));
        let nearest = (room.iter())
            .filter_map(|thing| Some((thing.met(stands.at, way)?, thing)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (away, thing) = nearest.expect("the walls are around");
        let at = plus(stands.at, way.map(|part| part * away));
        (thing.colour_at(at), at)
    };
    for y in 0..HIGH {
        for x in 0..WIDE {
            let (x, y) = (x as f64, y as f64);
            let four = [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)]
                .map(|(right, down)| seen(x + right, y + down).0);
            for c in 0..3 {
                let light = four.iter().map(|one| one[c]).sum::<f64>() / 4.0;
                let light = if dim {
                    light * (0.65 + 0.3 * x / WIDE as f64)
                } else {
                    light
                };
                rgb.push((light + by.between(-4.0, 4.0)).clamp(0.0, 255.0) as u8);
            }
            met.push(seen(x, y).1);
        }
    }
    let mut jpeg = Vec::new();
    Encoder::new(&mut jpeg, QUALITY)
        .encode(&rgb, WIDE as u16, HIGH as u16, ColorType::Rgb)
        .unwrap();
    (jpeg, met)
}

/// As the lamp stands at the desk, and as it looks down onto it (`pai_body::aim::SHAPES`).
const STAND: [f64; 5] = [2_048.0, 2_657.0, 2_602.0, 2_048.0, 1_772.0];
const DESK: [f64; 5] = [2_068.0, 2_887.0, 2_926.0, 2_059.0, 2_507.0];

fn stands(counts: [f64; 5]) -> Pose {
    let of = |counts: f64| (counts - 2_048.0) * TAU / 4_096.0;
    Pose {
        base_yaw: of(counts[0]),
        shoulder: of(counts[1]),
        elbow: of(counts[2]),
        head_roll: of(counts[3]),
        head_pitch: of(counts[4]),
    }
}

/// A way to stand so far from `from`, by its own measure ([`Pose::moved`]).
fn moved(from: Pose, share: f32, by: &mut Chance) -> Pose {
    let to: [f64; 5] = std::array::from_fn(|_| by.between(-1.0, 1.0));
    let at = |far: f64| Pose {
        base_yaw: from.base_yaw + to[0] * far,
        shoulder: from.shoulder + 0.4 * to[1] * far,
        elbow: from.elbow + 0.4 * to[2] * far,
        head_roll: from.head_roll + 0.3 * to[3] * far,
        head_pitch: from.head_pitch + to[4] * far,
    };
    let (mut low, mut high) = (0.0, 3.0);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if from.moved(&at(middle)) < share {
            low = middle;
        } else {
            high = middle;
        }
    }
    at(low)
}

/// A room as the lamp stands at its desk, and once more having moved by `share`.
pub(crate) fn two_looks(share: f32) -> [(Vec<u8>, Pose); 2] {
    let was = stands(STAND);
    let now = moved(was, share, &mut Chance(107));
    [(was, 1), (now, 2)]
        .map(|(pose, noise)| (seen_by(&room(7), &pose, false, false, noise).0, pose))
}

/// Let go of on the way, there is nothing: at the first step of the search as at a later one.
#[test]
fn let_go_of_it_ends() {
    let [(older, was), (newer, now)] = two_looks(0.1);
    for steps in [0usize, 1, 200, 246] {
        let left = std::cell::Cell::new(steps);
        let goes_on = || left.replace(left.get().saturating_sub(1)) > 0;
        assert_eq!(laid_while(&older, &was, &newer, &now, &goes_on), None);
    }
    assert!(laid(&older, &was, &newer, &now).is_some());
}

/// Of a picture of another shape than the camera's whole one nothing says what it shows: none is laid, whichever of the two it is.
#[test]
fn a_picture_of_another_shape_is_not_laid() {
    let [(older, was), (newer, now)] = two_looks(0.1);
    // 320 by 180, as a camera at 640 by 360 gives them.
    let low = |jpeg: &[u8]| {
        let part = [0, (HIGH - 180) / 2, WIDE, (HIGH + 180) / 2];
        let whole = Picture::of(jpeg).unwrap();
        whole.jpeg(part, |x, y| Some((x as f64, y as f64))).unwrap()
    };
    for (older, newer) in [
        (low(&older), low(&newer)),
        (low(&older), newer.clone()),
        (older.clone(), low(&newer)),
    ] {
        assert_eq!(laid(&older, &was, &newer, &now), None);
    }
}

/// How far from where they belong the points of the newest are laid, the lamp having stood `truly` so, as shares of its width, sorted.
fn beside(way: &Way, truly: &Stands, met: &[Vec3]) -> Vec<f64> {
    let newest = Picture {
        wide: WIDE,
        high: HIGH,
        rgb: vec![],
    };
    let on = way.whole(&newest);
    let [left, top, right, bottom] = both_show(&on, WIDE, HIGH);
    let mut off_by = Vec::new();
    for y in (top..bottom).step_by(4) {
        for x in (left..right).step_by(4) {
            let at = plus(met[y * WIDE + x], truly.at.map(|part| -part));
            let is = way.older.shows(off(&truly.turned, at));
            let laid = on[y * WIDE + x].unwrap();
            off_by.push((is.0 - laid.0).hypot(is.1 - laid.1) / WIDE as f64);
        }
    }
    off_by.sort_by(f64::total_cmp);
    off_by
}

/// What is not as the sums take it to be.
#[derive(Clone, Copy, Default)]
struct Hard {
    /// How far each joint reads wrong, in degrees, each picture for itself.
    joints: f64,
    /// Somebody at the desk sits otherwise.
    shifted: bool,
    /// The light has changed, and from one side.
    light: bool,
    /// The lens is the datasheet's: 78 degrees across, straight lines straight.
    narrow: bool,
    /// The older one is of another room.
    elsewhere: bool,
}

fn table(name: &str, hard: Hard, share: f32) {
    let (mut half, mut most) = (vec![], vec![]);
    let (mut nothing, mut came, mut unlaid) = (vec![], vec![], vec![]);
    let mut none = 0;
    for seed in 0..20 {
        let mut by = Chance(seed + 100);
        let (was, room_was) = (
            stands(if seed % 2 == 0 { STAND } else { DESK }),
            room(if hard.elsewhere { seed + 500 } else { seed }),
        );
        let now = moved(was, share, &mut by);
        let mut room_now = room(seed);
        if hard.shifted {
            let count = room_now.len();
            let (aside, over) = (by.between(0.06, 0.2), by.between(-0.1, 0.1));
            for part in &mut room_now[count - 2..] {
                for side in [&mut part.low, &mut part.high] {
                    side[1] += aside;
                    side[0] += over;
                }
            }
        }
        let wrong = |pose: Pose, by: &mut Chance| {
            let mut off = || by.between(-hard.joints, hard.joints).to_radians();
            Pose {
                base_yaw: pose.base_yaw + off(),
                shoulder: pose.shoulder + off(),
                elbow: pose.elbow + off(),
                head_roll: pose.head_roll + off(),
                head_pitch: pose.head_pitch + off(),
            }
        };
        let (says_was, says_now) = (wrong(was, &mut by), wrong(now, &mut by));
        let (older, _) = seen_by(&room_was, &was, hard.narrow, false, seed + 1);
        let (newer, met) = seen_by(&room_now, &now, hard.narrow, hard.light, seed + 2);
        let differ = |a: &[u8], b: &[u8]| {
            let [a, b] = [a, b].map(|jpeg| crate::another::Grey::of(jpeg).unwrap());
            b.differs(&a) as f64
        };
        unlaid.push(differ(&older, &newer));
        let Some(laid_so) = laid(&older, &says_was, &newer, &says_now) else {
            none += 1;
            continue;
        };
        nothing.push(differ(&laid_so.older, &laid_so.newer));
        let pictures = [&older, &newer].map(|jpeg| Picture::of(jpeg).unwrap());
        let way = Way::between(&pictures[0], &says_was, &pictures[1], &says_now, &|| true).unwrap();
        if !hard.narrow && !hard.elsewhere {
            let truly = Stands::of(&was);
            let by = beside(&way, &truly, &met);
            half.push(by[by.len() / 2] * 100.0);
            most.push(by[by.len() * 9 / 10] * 100.0);
        }
        // A cup as large as a hand, where the desk is empty.
        let mut with_cup = room_now.clone();
        with_cup.push(Thing::on(
            if seed % 2 == 0 {
                [0.72, 0.0, 0.0]
            } else {
                [0.36, 0.0, 0.0]
            },
            [0.08, 0.08, 0.1],
            [230.0, 40.0, 40.0],
            0.2,
            9,
        ));
        let (newer, _) = seen_by(&with_cup, &now, hard.narrow, hard.light, seed + 2);
        if let Some(with) = laid(&older, &says_was, &newer, &says_now) {
            came.push(differ(&with.older, &with.newer));
        }
    }
    let mean = |of: &[f64]| of.iter().sum::<f64>() / of.len().max(1) as f64;
    let worst = |of: &[f64]| of.iter().copied().fold(0.0, f64::max);
    println!(
        "{name:<34} {share:.2}: none {none:>2}/20 | half {:.2} (worst {:.2}) ninety {:.2} (worst {:.2}) | cells unlaid {:.0}, laid {:.1} (worst {:.0}), with a cup {:.1}",
        mean(&half),
        worst(&half),
        mean(&most),
        worst(&most),
        mean(&unlaid),
        mean(&nothing),
        worst(&nothing),
        mean(&came)
    );
}

/// By how much of 100 cells the two differ, as the lamp itself tells one picture from another.
fn differ(laid: &Laid) -> usize {
    let [older, newer] = [&laid.older, &laid.newer].map(|jpeg| crate::another::Grey::of(jpeg));
    newer.unwrap().differs(&older.unwrap())
}

/// Moved by a fifth, somebody shifted and each joint a degree beside what it reads: what stands still lies where it belongs, and a cup that came is seen.
#[test]
fn what_stands_still_lies_where_it_belongs() {
    for (seed, counts) in [(0, STAND), (1, DESK), (2, STAND), (3, DESK)] {
        let mut by = Chance(seed + 100);
        let was = stands(counts);
        let now = moved(was, 0.2, &mut by);
        let says = Pose {
            base_yaw: now.base_yaw + 1f64.to_radians(),
            head_pitch: now.head_pitch - 1f64.to_radians(),
            ..now
        };
        let mut room = room(seed);
        let (older, _) = seen_by(&room, &was, false, false, 1);
        let count = room.len();
        for part in &mut room[count - 2..] {
            part.low[1] += 0.1;
            part.high[1] += 0.1;
        }
        let (newer, met) = seen_by(&room, &now, false, false, 2);
        let pictures = [&older, &newer].map(|jpeg| Picture::of(jpeg).unwrap());
        let way = Way::between(&pictures[0], &was, &pictures[1], &says, &|| true).unwrap();
        let off_by = beside(&way, &Stands::of(&was), &met);
        println!(
            "{seed} {counts:?}: half {:.4} far {} more {:?}",
            off_by[off_by.len() / 2],
            way.far,
            way.more.map(f64::to_degrees)
        );
        assert!(
            off_by[off_by.len() / 2] < 0.006,
            "{seed}: {}",
            off_by[off_by.len() / 2]
        );
        // Straight ahead the desk is under the picture's edge.
        if counts == STAND {
            continue;
        }
        let nothing = differ(&laid(&older, &was, &newer, &says).unwrap());
        room.push(Thing::on(
            [0.36, 0.0, 0.0],
            [0.08, 0.08, 0.1],
            [230.0, 40.0, 40.0],
            0.2,
            9,
        ));
        let (newer, _) = seen_by(&room, &now, false, false, 2);
        let with_cup = differ(&laid(&older, &was, &newer, &says).unwrap());
        assert!(with_cup > nothing, "{seed}: {with_cup} and {nothing}");
    }
}

/// Where the two don't fit there is no older one: another room, too little that both show, and what is no picture.
#[test]
fn what_doesnt_fit_isnt_laid() {
    let (was, mut by) = (stands(STAND), Chance(7));
    let near = moved(was, 0.1, &mut by);
    let (older, _) = seen_by(&room(1), &was, false, false, 1);
    let (newer, _) = seen_by(&room(1), &near, false, false, 2);
    assert!(laid(&older, &was, &newer, &near).is_some());
    let (elsewhere, _) = seen_by(&room(2), &near, false, false, 2);
    assert_eq!(laid(&older, &was, &elsewhere, &near), None);
    let away = Pose {
        base_yaw: was.base_yaw + 1.7,
        ..was
    };
    let (newer, _) = seen_by(&room(1), &away, false, false, 2);
    assert_eq!(laid(&older, &was, &newer, &away), None);
    assert_eq!(laid(b"none", &was, &newer, &near), None);
}

/// From where it stood it is the whole picture.
#[test]
fn unmoved_it_is_all_shown() {
    let was = stands(STAND);
    let (older, _) = seen_by(&room(3), &was, false, false, 1);
    let laid = laid(&older, &was, &older, &was).unwrap();
    assert!(laid.shown[0] < 0.01 && laid.shown[1] < 0.01, "{laid:?}");
    assert!(laid.shown[2] > 0.99 && laid.shown[3] > 0.99, "{laid:?}");
    assert_eq!(differ(&laid), 0);
}

/// The arm carries the camera as the body has it: V1's looks were 41 degrees down at the desk, 24 up at the wall and 16 up at who sits there
/// (`docs/body-study.md`), and a turn of the base to the right takes it to the right.
#[test]
fn the_camera_looks_where_the_body_says() {
    let looks = |counts: [f64; 5]| onto(&Stands::of(&stands(counts)).turned, [1.0, 0.0, 0.0]);
    for (counts, up) in [
        (DESK, -41.0),
        ([2_068.0, 2_437.0, 2_926.0, 1_938.0, 2_219.0], 24.0),
        ([2_061.0, 2_580.0, 2_723.0, 2_069.0, 1_962.0], 16.0),
    ] {
        let is = looks(counts)[2].asin().to_degrees();
        assert!((is - up).abs() < 2.0, "{is} for {up}");
    }
    let mut right = STAND;
    right[0] += 300.0;
    assert!(looks(right)[1] < looks(STAND)[1]);
}

#[test]
fn the_largest_part_both_show_is_found() {
    let shown = [
        "....x", //
        ".xxxx", //
        ".xxxx", //
        "xxxx.",
    ];
    let on: Vec<Option<()>> = (shown.iter())
        .flat_map(|row| row.chars().map(|one| (one == 'x').then_some(())))
        .collect();
    assert_eq!(both_show(&on, 5, 4), [1, 1, 4, 4]);
    assert_eq!(both_show(&[None::<()>; 20], 5, 4), [0; 4]);
}

/// The table for the paper: run by hand.
#[test]
#[ignore = "a table, no check"]
fn how_far_beside() {
    let as_is = Hard::default();
    for (name, hard) in [
        ("as the sums have it", as_is),
        (
            "each joint wrong by up to 1",
            Hard {
                joints: 1.0,
                ..as_is
            },
        ),
        (
            "each joint wrong by up to 2",
            Hard {
                joints: 2.0,
                ..as_is
            },
        ),
        (
            "somebody shifted",
            Hard {
                shifted: true,
                ..as_is
            },
        ),
        (
            "other light",
            Hard {
                light: true,
                ..as_is
            },
        ),
        (
            "wrong by 1, shifted, other light",
            Hard {
                joints: 1.0,
                shifted: true,
                light: true,
                ..as_is
            },
        ),
        (
            "the datasheet's lens",
            Hard {
                narrow: true,
                ..as_is
            },
        ),
        (
            "another room",
            Hard {
                elsewhere: true,
                ..as_is
            },
        ),
    ] {
        for share in [0.1, 0.2] {
            table(name, hard, share);
        }
    }
}

/// Writes twenty pairs into `LAID_PAIRS`, as `examples/laid.rs` reads them: run by hand.
#[test]
#[ignore = "writes pictures, no check"]
fn write_pairs() {
    let folder = std::path::PathBuf::from(std::env::var("LAID_PAIRS").expect("LAID_PAIRS"));
    for seed in 0..20 {
        let mut by = Chance(seed + 100);
        let was = stands(if seed % 2 == 0 { STAND } else { DESK });
        let now = moved(was, if seed < 10 { 0.1 } else { 0.2 }, &mut by);
        let to = folder.join(format!("{seed:02}"));
        std::fs::create_dir_all(&to).unwrap();
        let (older, _) = seen_by(&room(seed), &was, false, false, 1);
        let (newer, _) = seen_by(&room(seed), &now, false, false, 2);
        std::fs::write(to.join("older.jpg"), older).unwrap();
        std::fs::write(to.join("newer.jpg"), newer).unwrap();
        let poses = serde_json::json!({"was": was, "now": now});
        std::fs::write(to.join("poses.json"), poses.to_string()).unwrap();
    }
}
