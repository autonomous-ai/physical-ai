//! Where v1's recorded gestures sit on a feeling's three dials (the living lamp, #12872, piece 3), so
//! that a feeling finds its gesture by what it is made of and not by its name: one nobody designed
//! ("wistful": low, warm, away) finds one as sad does.
//!
//! **Energy is read off the recording:** how fast its joints go, and so where it stands among the
//! others. How warm a gesture looks and which way it goes can't be read off five joints: those are
//! authored here from the design's table, to be corrected by the films.
//!
//! Not here: `nod` and `headshake`, which answer; `idle`, which is no feeling; and v1's eight dances.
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

/// Each gesture by its name on `body/move`, with its warmth and its direction.
const DRAWN: [(&str, f32, f32); 17] = [
    ("acknowledge", 1.0, 1.0),
    ("confused", 0.0, 0.0),
    ("curious", 1.0, 1.0),
    ("excited", 1.0, 1.0),
    ("fear", -1.0, -1.0),
    ("goodbye", 1.0, -1.0),
    ("greeting", 1.0, 1.0),
    ("happy_wiggle", 1.0, 1.0),
    ("laugh", 1.0, 0.0),
    ("listening", 1.0, 1.0),
    ("playful", 1.0, 0.0),
    ("sad", -1.0, 0.0),
    ("scanning", 0.0, 0.0),
    ("shock", -0.5, -1.0),
    ("shy", 1.0, -1.0),
    ("sleepy", 1.0, 0.0),
    ("stretching", 0.5, 0.0),
];

/// The body's own moves of the head, with what each looks like: energy, warmth, direction. All
/// authored from the design's table, as no recording gives them. One that suits two feelings is here
/// twice: a droop is as good for a cold sag as for a warm one, and a look away for a fright as for
/// shyness.
const OF_THE_HEAD: [(&str, [f32; 3]); 11] = [
    ("perk_up", [1.0, 1.0, 1.0]),
    ("peek", [0.75, 1.0, 1.0]),
    ("lean", [0.5, 1.0, 1.0]),
    ("bob", [0.75, 1.0, 0.0]),
    ("tilt", [0.5, 0.0, 0.0]),
    ("look_down", [0.0, -1.0, 0.0]),
    ("look_down", [0.0, 1.0, 0.0]),
    ("look_left", [1.0, -1.0, -1.0]),
    ("look_right", [1.0, -1.0, -1.0]),
    ("look_left", [0.0, 1.0, -1.0]),
    ("look_right", [0.0, 1.0, -1.0]),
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
            .map(|(place, (_, (name, warmth, direction)))| {
                let dials = Dials {
                    energy: place as f32 / last,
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
    by_nearness(felt, all().iter().copied())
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

    /// The order the recordings themselves give: a sleepy lamp is the slowest, a laugh the quickest.
    #[test]
    fn energy_is_how_fast_the_recording_goes() {
        let place = |name: &str| all().iter().position(|one| one.0 == name).unwrap();
        assert_eq!(all()[0].0, "sleepy");
        assert!(place("curious") < place("greeting"));
        assert!(place("greeting") < place("happy_wiggle"));
        assert!(place("happy_wiggle") < place("excited"));
        assert_eq!(all().last().unwrap().0, "laugh");
    }

    /// The design's table, feeling by feeling: v1's own gesture for each is among the nearest three.
    #[test]
    fn the_designs_feelings_find_v1s_gestures() {
        use pai_msgs::FeltKind as Kind;
        for (kind, gesture) in [
            (Kind::Curious, "curious"),
            (Kind::Happy, "happy_wiggle"),
            (Kind::Excited, "excited"),
            (Kind::Amused, "laugh"),
            (Kind::Playful, "playful"),
            (Kind::Surprised, "shock"),
            (Kind::Scared, "fear"),
            (Kind::Shy, "shy"),
            (Kind::Sad, "sad"),
            (Kind::Sleepy, "sleepy"),
            (Kind::Confused, "confused"),
        ] {
            let near = nearest(kind.dials());
            assert!(near[..3].contains(&gesture), "{kind:?}: {near:?}");
        }
    }

    /// A frightened lamp's next gesture after the recoil is the recording of fear, slow as that is,
    /// and not a sad one (Bench M2 (b)'s film of 19:27 on 24 Dec).
    #[test]
    fn fear_is_nearer_to_scared_than_sadness_is() {
        assert_eq!(
            nearest(pai_msgs::FeltKind::Scared.dials())[..2],
            ["shock", "fear"]
        );
        assert_eq!(nearest(pai_msgs::FeltKind::Confused.dials())[0], "confused");
    }

    /// The design's table at medium, and that every one is the body's own name.
    #[test]
    fn the_designs_feelings_find_a_move_of_the_head() {
        use pai_msgs::FeltKind as Kind;
        for (kind, moves) in [
            (Kind::Curious, &["lean"][..]),
            (Kind::Happy, &["perk_up"]),
            (Kind::Excited, &["perk_up"]),
            (Kind::Amused, &["bob"]),
            (Kind::Playful, &["bob"]),
            (Kind::Surprised, &["look_left", "look_right"]),
            (Kind::Scared, &["look_left", "look_right"]),
            (Kind::Shy, &["look_left", "look_right"]),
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
