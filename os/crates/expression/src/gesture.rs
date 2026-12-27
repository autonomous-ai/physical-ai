//! Where v1's recorded gestures sit on a feeling's three dials (the living lamp, #12872, piece 3), so
//! that a feeling finds its gesture by what it is made of and not by its name: one nobody designed
//! ("wistful": low, warm, away) finds one as sad does.
//!
//! **Energy is read off the recording:** how fast its joints go, and so where it stands among the
//! others. How warm a gesture looks and which way it goes can't be read off five joints: those are
//! authored here from the design's table, and corrected by the films: where nearly everyone who
//! watched one took it for another feeling, it sits at that feeling, its energy too (Pipeline's
//! readers on #12872, 24 Dec).
//!
//! Not here: `nod`, `acknowledge` and `headshake`, which answer; `idle`, which is no feeling; and v1's eight dances.
use pai_msgs::Dials;
use std::sync::OnceLock;

/// How far apart two feelings are, each dial as it is: energy goes from 0 to 1 and the others from -1
/// to 1, so a gesture that is slower than the feeling is nearer than one that is colder or goes the
/// other way.
fn apart(one: &Dials, other: &Dials) -> f32 {
    let energy = one.energy - other.energy;
    let (warmth, direction) = (one.warmth - other.warmth, one.direction - other.direction);
    energy * energy + warmth * warmth + direction * direction
}

/// Each gesture by its name on `body/move`, with its warmth and its direction, and its energy where
/// the films gave it one.
const DRAWN: [(&str, Option<f32>, f32, f32); 16] = [
    ("confused", None, 0.0, 0.0),
    ("curious", None, 1.0, 1.0),
    // Read as amused, 6 of 7, and as playful by both readers once it stood beside `laugh`.
    ("excited", Some(0.7), 1.0, 0.4),
    ("fear", None, -1.0, -1.0),
    ("goodbye", None, 1.0, -1.0),
    ("greeting", None, 1.0, 1.0),
    // Read as excited, 7 of 7.
    ("happy_wiggle", Some(1.0), 1.0, 1.0),
    // Read as amused, by both of the readers it was shown to as playful's.
    ("laugh", Some(0.7), 1.0, 0.0),
    // Read as surprised, 5 of 7.
    ("listening", None, 0.0, -1.0),
    // Read as happy, 6 of 7, and as a machine by all three who watched it later: what a joy makes when it has just made a `delight`.
    ("playful", Some(0.9), 1.0, 1.0),
    // Read as sleepy, 6 of 7: the head tips back, sinks and jerks up, as in nodding off.
    ("sad", Some(0.0), 1.0, 0.0),
    ("scanning", None, 0.0, 0.0),
    ("shock", None, 0.0, -1.0),
    ("shy", None, 1.0, -1.0),
    // A slow bow to the table, read as sad by 2 of 7: what a sadness makes when it has just made a `droop`.
    ("sleepy", None, -1.0, 0.0),
    ("stretching", None, 0.5, 0.0),
];

/// The gestures drawn for a feeling that none of v1's was mostly read as, or only as a machine's, by name on
/// `body/move`: energy, warmth and direction, at that feeling. One comes before v1's that sits as near.
const OURS: [(&str, [f32; 3]); 4] = [
    ("droop", [0.15, -1.0, 0.0]),
    ("startle", [0.9, 0.0, -1.0]),
    ("delight", [0.9, 1.0, 1.0]),
    ("cower", [0.9, -1.0, -1.0]),
];

/// The body's own moves of the head, with what each looks like: energy, warmth, direction. All
/// authored from the design's table, as no recording gives them. One that suits two feelings is here
/// twice: a droop is as good for a cold sag as for a warm one. Going up is `look_up`, which has the arm
/// for it: `perk_up` is the head's alone, and under a face it looks up at, the head has no room left.
const OF_THE_HEAD: [(&str, [f32; 3]); 10] = [
    ("look_up", [1.0, 1.0, 1.0]),
    ("peek", [0.75, 1.0, 1.0]),
    ("lean", [0.5, 1.0, 1.0]),
    ("bob", [0.75, 1.0, 0.0]),
    ("tilt", [0.5, 0.0, 0.0]),
    ("look_down", [0.0, -1.0, 0.0]),
    ("look_down", [0.0, 1.0, 0.0]),
    ("recoil", [1.0, 0.0, -1.0]),
    ("shrink", [1.0, -1.0, -1.0]),
    ("hide", [0.0, 1.0, -1.0]),
];

/// How fast a clip's joints go together, on the whole: counts a second.
fn speed(clip: &pai_body::clips::Clip) -> f32 {
    let steps = clip.frames.windows(2);
    let count = steps.len().max(1) as f32;
    let gone: f32 = steps
        .map(|step| {
            let joints = step[0].iter().zip(&step[1]);
            let squares = joints.map(|(from, to)| (f32::from(*to) - f32::from(*from)).powi(2));
            squares.sum::<f32>().sqrt()
        })
        .sum();
    gone * 1_000.0 / (count * f32::from(clip.step_ms))
}

/// Of each joint of `clip`: the two ends of its travel, in counts, and the most it goes in one step,
/// in counts a second.
fn reach(clip: &pai_body::clips::Clip) -> [(f32, f32, f32); 5] {
    std::array::from_fn(|joint| {
        let at = || clip.frames.iter().map(move |frame| f32::from(frame[joint]));
        let low = at().fold(f32::INFINITY, f32::min);
        let high = at().fold(f32::NEG_INFINITY, f32::max);
        let steps = at().zip(at().skip(1)).map(|(from, to)| (to - from).abs());
        let most = steps.fold(0.0, f32::max);
        (low, high, most * 1_000.0 / f32::from(clip.step_ms))
    })
}

/// [`reach`] of each side the body plays `name` to. A felt move goes to the other side every other
/// time, its second and third joints mirrored ([`pai_body::felt_moves`]).
fn sides(name: &str, clip: &pai_body::clips::Clip) -> [[(f32, f32, f32); 5]; 2] {
    let one = reach(clip);
    let mut other = one;
    if pai_msgs::BodyMoveRequest::FELT.contains(&name) {
        for (low, high, _) in &mut other[1..3] {
            (*low, *high) = (-*high, -*low);
        }
    }
    [one, other]
}

/// Whether `one` goes no farther and no faster than `other`, joint by joint, to whichever side
/// either is played. False where a move has no clip here to tell by.
pub(crate) fn no_bigger(one: &str, other: &str) -> bool {
    let clip = |name| {
        pai_body::v1_moves::played(name, None).or_else(|| pai_body::felt_moves::played(name))
    };
    let both = clip(one).zip(clip(other));
    both.is_some_and(|(a, b)| {
        let others = sides(other, b);
        sides(one, a).iter().all(|a| {
            others
                .iter()
                .all(|b| (a.iter().zip(b)).all(|(a, b)| a.0 >= b.0 && a.1 <= b.1 && a.2 <= b.2))
        })
    })
}

/// The gestures and where each sits, the slowest first. A gesture's energy is its place in that order.
fn all() -> &'static [(&'static str, Dials)] {
    static ALL: OnceLock<Vec<(&str, Dials)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut by_speed: Vec<_> = DRAWN
            .iter()
            .filter_map(|drawn| Some((speed(pai_body::v1_moves::played(drawn.0, None)?), drawn)))
            .collect();
        by_speed.sort_by(|one, other| one.0.total_cmp(&other.0));
        let last = by_speed.len().saturating_sub(1).max(1) as f32;
        let placed = by_speed.iter().enumerate();
        placed
            .map(|(place, (_, (name, read, warmth, direction)))| {
                let dials = Dials {
                    energy: read.unwrap_or(place as f32 / last),
                    warmth: *warmth,
                    direction: *direction,
                };
                (*name, dials)
            })
            .collect()
    })
}

/// The gestures for a feeling made of `felt`, the nearest first.
pub fn nearest(felt: Dials) -> Vec<&'static str> {
    let ours = OURS.iter().map(|(name, [energy, warmth, direction])| {
        let dials = Dials {
            energy: *energy,
            warmth: *warmth,
            direction: *direction,
        };
        (*name, dials)
    });
    by_nearness(felt, ours.chain(all().iter().copied()))
}

/// The head's move for a feeling made of `felt`: the nearest, with any other that is as near. There
/// are few, so the next nearest is another feeling's: a droop after a laugh.
pub fn nearest_of_the_head(felt: Dials) -> Vec<&'static str> {
    let moves = OF_THE_HEAD.map(|(name, [energy, warmth, direction])| {
        let dials = Dials {
            energy,
            warmth,
            direction,
        };
        (name, dials)
    });
    let least = moves.iter().map(|(_, dials)| apart(&felt, dials));
    let least = least.fold(f32::INFINITY, f32::min);
    let near = moves
        .into_iter()
        .filter(|(_, dials)| apart(&felt, dials) <= least);
    near.map(|(name, _)| name).collect()
}

fn by_nearness(
    felt: Dials,
    moves: impl IntoIterator<Item = (&'static str, Dials)>,
) -> Vec<&'static str> {
    let mut near: Vec<_> = moves.into_iter().collect();
    near.sort_by(|one, other| apart(&felt, &one.1).total_cmp(&apart(&felt, &other.1)));
    near.into_iter().map(|(name, _)| name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A move as wide as another, or narrower, can still end farther out: it does not stand in.
    #[test]
    fn a_stand_in_goes_no_farther_out_than_the_move_it_is_for() {
        for other_way in ["stretching", "goodbye", "startle"] {
            assert!(!no_bigger(other_way, "greeting"), "{other_way}");
        }
        // To one of its two sides `shrink` goes farther than `curious`: asked twice, for both.
        for _ in 0..2 {
            assert!(!no_bigger("shrink", "curious"));
        }
        assert!(no_bigger("greeting", "greeting"));
    }

    /// Over every pair of the lamp's acts: what may stand in stays, joint by joint, between the ends
    /// of the frames of the move it is for, and steps no faster.
    #[test]
    fn whatever_may_stand_in_stays_inside_the_ends_of_every_joint() {
        let clip = |name: &str| {
            pai_body::v1_moves::played(name, None).or_else(|| pai_body::felt_moves::played(name))
        };
        let files = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../acts/acts");
        let mut names: Vec<String> = std::fs::read_dir(files)
            .unwrap()
            .filter_map(|file| {
                let name = file.unwrap().file_name().into_string().unwrap();
                Some(name.strip_suffix(".py")?.to_owned())
            })
            .chain(["excited", "greeting", "scanning"].map(String::from))
            .filter(|name| clip(name).is_some())
            .collect();
        names.sort();
        let mut wrong = Vec::new();
        let mut may = 0;
        for one in &names {
            for other in names.iter().filter(|other| *other != one) {
                if !no_bigger(one, other) {
                    continue;
                }
                may += 1;
                // Each played twice: a felt move goes to its other side the second time.
                let (a, b) = ([clip(one), clip(one)], [clip(other), clip(other)]);
                for (joint, side) in (0..5).flat_map(|joint| (0..4).map(move |side| (joint, side)))
                {
                    let ends = |clip: &pai_body::clips::Clip| {
                        let at = clip.frames.iter().map(|frame| frame[joint]);
                        (at.clone().min().unwrap(), at.max().unwrap())
                    };
                    let (a, b) = (ends(a[side / 2].unwrap()), ends(b[side % 2].unwrap()));
                    if a.0 < b.0 || a.1 > b.1 {
                        wrong.push(format!(
                            "{one} for {other}, joint {joint}: {a:?} past {b:?}"
                        ));
                    }
                }
            }
        }
        eprintln!("{} acts, {may} pairs may stand in", names.len());
        assert!(
            wrong.is_empty(),
            "{} joints go past:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }

    fn dials(energy: f32, warmth: f32, direction: f32) -> Dials {
        Dials {
            energy,
            warmth,
            direction,
        }
    }

    #[test]
    fn every_gesture_is_one_the_body_plays_by_that_name() {
        assert_eq!(all().len(), DRAWN.len());
        for (name, _) in all() {
            assert!(pai_msgs::BodyMoveRequest::NAMED.contains(name), "{name}");
        }
    }

    /// The order the recordings themselves give, for those the films left alone.
    #[test]
    fn energy_is_how_fast_the_recording_goes() {
        let energy = |name: &str| all().iter().find(|one| one.0 == name).unwrap().1.energy;
        assert!(energy("scanning") < energy("curious"));
        assert!(energy("curious") < energy("greeting"));
        assert!(energy("greeting") < energy("goodbye"));
    }

    /// Each feeling's first gesture: the one that was read as it, where the films gave it one. A
    /// frightened lamp shrinks before it starts back.
    #[test]
    fn a_feeling_finds_the_gesture_people_read_as_it() {
        use pai_msgs::FeltKind as Kind;
        for (kind, gesture) in [
            (Kind::Curious, "curious"),
            (Kind::Happy, "delight"),
            (Kind::Excited, "happy_wiggle"),
            (Kind::Amused, "laugh"),
            (Kind::Playful, "excited"),
            (Kind::Surprised, "startle"),
            (Kind::Scared, "cower"),
            (Kind::Shy, "shy"),
            (Kind::Sad, "droop"),
            (Kind::Sleepy, "sad"),
            (Kind::Confused, "confused"),
        ] {
            assert_eq!(nearest(kind.dials())[0], gesture, "{kind:?}");
        }
        // A second sadness sinks too, and is no fright.
        assert_eq!(nearest(Kind::Sad.dials())[1], "sleepy");
        // So do a second joy and a second fright, as v1's.
        assert_eq!(nearest(Kind::Happy.dials())[1], "playful");
        assert_eq!(nearest(Kind::Scared.dials())[1], "fear");
    }

    /// The design's table at medium, and that every one is the body's own name.
    #[test]
    fn the_designs_feelings_find_a_move_of_the_head() {
        use pai_msgs::FeltKind as Kind;
        for (kind, moves) in [
            (Kind::Curious, &["lean"][..]),
            (Kind::Happy, &["look_up"]),
            (Kind::Excited, &["look_up"]),
            (Kind::Amused, &["bob"]),
            (Kind::Playful, &["bob"]),
            (Kind::Surprised, &["recoil"]),
            (Kind::Scared, &["shrink"]),
            (Kind::Shy, &["hide"]),
            (Kind::Sad, &["look_down"]),
            (Kind::Sleepy, &["look_down"]),
            (Kind::Confused, &["tilt"]),
        ] {
            assert_eq!(nearest_of_the_head(kind.dials()), moves, "{kind:?}");
        }
        for (name, _) in OF_THE_HEAD {
            assert!(pai_msgs::BodyMoveRequest::NAMED.contains(&name), "{name}");
        }
    }

    /// One nobody designed.
    #[test]
    fn a_feeling_with_no_name_here_finds_one_too() {
        assert_eq!(nearest(dials(0.2, 1.0, -1.0))[0], "shy");
    }
}
