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

/// A move and how it is made: how far it goes and how quickly, 1 as its file draws it. One act small
/// and slow, or small and quick, is read as two feelings: `delight` as happy and as excited.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub name: &'static str,
    pub size: f64,
    pub speed: f64,
}

impl Move {
    const fn new(name: &'static str, size: f64, speed: f64) -> Self {
        Self { name, size, speed }
    }

    /// As its file draws it.
    pub(crate) const fn whole(name: &'static str) -> Self {
        Self::new(name, 1.0, 1.0)
    }

    /// How `pai-act` is asked for it: only what isn't as its file draws it.
    pub fn args(&self) -> std::collections::BTreeMap<String, serde_json::Value> {
        let made = [("size", self.size), ("speed", self.speed)];
        let made = made.into_iter().filter(|(_, by)| *by != 1.0);
        made.map(|(arg, by)| (arg.to_owned(), by.into())).collect()
    }
}

/// What a feeling of medium strength does, with what each looks like: energy, warmth, direction. Those
/// of a joy, an excitement, an amusement, a sadness and a sleepiness are the ones that readers who
/// weren't told took for it (pictures of the 3D lamp, 26 Dec); the others are authored from the
/// design's table. The animation designer's own (`confused`, `playful`, and all of [`DRAWN`]) are made
/// whole, as drawn, at every strength (the PM, 26 Dec, #12964): only moves drawn for a feeling here
/// are made smaller. None goes further than its file draws it.
const AT_MEDIUM: [(Move, [f32; 3]); 12] = [
    (Move::new("delight", 0.6, 1.6), [1.0, 1.0, 1.0]),
    (Move::new("delight", 0.5, 0.8), [0.9, 1.0, 1.0]),
    (Move::whole("peek"), [0.75, 1.0, 1.0]),
    (Move::whole("lean"), [0.5, 1.0, 1.0]),
    (Move::whole("playful"), [0.7, 1.0, 0.4]),
    (Move::whole("bob"), [0.7, 1.0, 0.0]),
    (Move::whole("confused"), [0.5, 0.0, 0.0]),
    (Move::new("droop", 0.5, 1.0), [0.15, -1.0, 0.0]),
    (Move::whole("doze"), [0.0, 1.0, 0.0]),
    (Move::whole("recoil"), [1.0, 0.0, -1.0]),
    (Move::whole("shrink"), [1.0, -1.0, -1.0]),
    (Move::whole("hide"), [0.0, 1.0, -1.0]),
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

/// Read the speeds once at startup, off the path of the first spoken word.
pub fn prepare() {
    all();
}

/// Every gesture and where it sits: ours, then v1's.
fn placed() -> impl Iterator<Item = (&'static str, Dials)> {
    let ours = OURS.iter().map(|(name, [energy, warmth, direction])| {
        let dials = Dials {
            energy: *energy,
            warmth: *warmth,
            direction: *direction,
        };
        (*name, dials)
    });
    ours.chain(all().iter().copied())
}

/// The gestures for a feeling made of `felt`, the nearest first.
pub fn nearest(felt: Dials) -> Vec<&'static str> {
    by_nearness(felt, placed())
}

/// The move for a feeling of medium strength made of `felt`: the nearest, with any other that is as
/// near. There are few, so the next nearest is another feeling's: a droop after a laugh.
pub fn nearest_at_medium(felt: Dials) -> Vec<Move> {
    let moves = AT_MEDIUM.map(|(made, [energy, warmth, direction])| {
        let dials = Dials {
            energy,
            warmth,
            direction,
        };
        (made, dials)
    });
    let least = moves.iter().map(|(_, dials)| apart(&felt, dials));
    let least = least.fold(f32::INFINITY, f32::min);
    let near = moves
        .into_iter()
        .filter(|(_, dials)| apart(&felt, dials) <= least);
    near.map(|(made, _)| made).collect()
}

/// Whether a move made of `read` shows a feeling made of `felt`: of the feelings that have a name, the
/// nearest to both is the same.
fn shows(read: &Dials, felt: &Dials) -> bool {
    let named = pai_msgs::FeltKind::NAMED.map(|(kind, _)| kind.dials());
    let least = |of: &Dials| {
        let far = named.iter().map(|kind| apart(of, kind));
        far.fold(f32::INFINITY, f32::min)
    };
    let (to_read, to_felt) = (least(read), least(felt));
    (named.iter()).any(|kind| apart(read, kind) <= to_read && apart(felt, kind) <= to_felt)
}

/// [`nearest`], of the acts there are (`has`, by `act/library`). When the nearest left shows another
/// feeling, only those that show this one: a laugh for a fright is worse than none.
pub fn nearest_there(felt: Dials, has: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let there: Vec<_> = placed().filter(|(name, _)| has(name)).collect();
    let near = by_nearness(felt, there.clone());
    let shows =
        |name: &str| (there.iter()).any(|(there, dials)| *there == name && shows(dials, &felt));
    match near.first() {
        Some(first) if !shows(first) => near.into_iter().filter(|name| shows(name)).collect(),
        _ => near,
    }
}

/// [`nearest_at_medium`], of the acts there are; without one of its own, a whole gesture that shows
/// the feeling.
pub fn nearest_at_medium_there(felt: Dials, has: impl Fn(&str) -> bool) -> Vec<Move> {
    let own: Vec<_> = (nearest_at_medium(felt).into_iter())
        .filter(|made| has(made.name))
        .collect();
    if !own.is_empty() {
        return own;
    }
    let near = nearest_there(felt, has).into_iter();
    near.map(Move::whole).collect()
}

/// What a feeling makes in a reply: its whole gesture, of the acts there are. Of an excitement that is
/// `happy_wiggle`, which goes on for 9 s where a reply's words take four, so there it is the quick
/// [`nearest_at_medium_there`], 3 s. The others are over in 4 to 7 s, no longer than their medium ones,
/// and were better read whole: 48 of 58 readings, against 34 (silent films of 29 replies, 26 Dec).
pub fn in_a_reply(felt: Dials, has: impl Fn(&str) -> bool + Copy) -> Option<Move> {
    let whole = nearest_there(felt, has).first().copied()?;
    match whole {
        "happy_wiggle" => nearest_at_medium_there(felt, has).first().copied(),
        _ => Some(Move::whole(whole)),
    }
}

fn by_nearness(
    felt: Dials,
    moves: impl IntoIterator<Item = (&'static str, Dials)>,
) -> Vec<&'static str> {
    let mut near: Vec<_> = moves.into_iter().collect();
    near.sort_by(|one, other| apart(&felt, &one.1).total_cmp(&apart(&felt, &other.1)));
    near.into_iter().map(|(name, _)| name).collect()
}

/// Every move a feeling can make, by name.
#[cfg(test)]
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    let ours = OURS.iter().map(|(name, _)| *name);
    let medium = AT_MEDIUM.iter().map(|(made, _)| made.name);
    DRAWN.iter().map(|drawn| drawn.0).chain(ours).chain(medium)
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

    /// The design's table at medium: no two of its feelings make the same move.
    #[test]
    fn each_of_the_designs_feelings_has_its_own_move_at_medium() {
        use pai_msgs::FeltKind as Kind;
        let designed = [
            (Kind::Curious, "lean"),
            (Kind::Happy, "delight"),
            (Kind::Excited, "delight"),
            (Kind::Amused, "bob"),
            (Kind::Playful, "playful"),
            (Kind::Surprised, "recoil"),
            (Kind::Scared, "shrink"),
            (Kind::Shy, "hide"),
            (Kind::Sad, "droop"),
            (Kind::Sleepy, "doze"),
            (Kind::Confused, "confused"),
        ];
        assert_eq!(designed.len(), Kind::NAMED.len());
        let mut made = Vec::new();
        for (kind, name) in designed {
            let near = nearest_at_medium(kind.dials());
            assert_eq!(near.len(), 1, "{kind:?}: {near:?}");
            assert_eq!(near[0].name, name, "{kind:?}");
            assert!(!made.contains(&near[0]), "{kind:?}: {near:?}");
            made.push(near[0]);
        }
        for (made, _) in AT_MEDIUM {
            assert!(made.size <= 1.0, "{made:?}");
            let designers = DRAWN.iter().any(|drawn| drawn.0 == made.name);
            assert!(!designers || made == Move::whole(made.name), "{made:?}");
        }
    }

    /// The acts left on a lamp when some were taken out (26 Dec): a feeling asks for one that is there and
    /// shows it, else for none. Before, 12 of these 22 asked for an act there wasn't, and nothing moved.
    #[test]
    fn a_feeling_asks_only_for_an_act_there_is() {
        use pai_msgs::FeltKind as Kind;
        let left = "acknowledge confused curious fear goodbye happy_wiggle headshake laugh listening nod \
            playful sad shock shy sleepy stretching sway";
        let has = |name: &str| left.split_whitespace().any(|there| there == name);
        for (kind, medium, big) in [
            (Kind::Curious, "curious", "curious"),
            (Kind::Happy, "playful", "playful"),
            (Kind::Excited, "happy_wiggle", "happy_wiggle"),
            (Kind::Amused, "laugh", "laugh"),
            (Kind::Playful, "playful", ""),
            (Kind::Surprised, "shock", "shock"),
            (Kind::Scared, "fear", "fear"),
            (Kind::Shy, "shy", "shy"),
            (Kind::Sad, "sleepy", "sleepy"),
            (Kind::Sleepy, "sad", "sad"),
            (Kind::Confused, "confused", "confused"),
        ] {
            let first = nearest_at_medium_there(kind.dials(), has)
                .into_iter()
                .next();
            assert_eq!(first.map_or("", |made| made.name), medium, "{kind:?}");
            let first = nearest_there(kind.dials(), has).into_iter().next();
            assert_eq!(first.unwrap_or(""), big, "{kind:?}");
            // With no act at all it has its posture and its light.
            assert!(nearest_at_medium_there(kind.dials(), |_| false).is_empty());
            assert!(nearest_there(kind.dials(), |_| false).is_empty());
            // With all of them it is as designed.
            assert_eq!(nearest_there(kind.dials(), |_| true), nearest(kind.dials()));
        }
    }

    /// One nobody designed.
    #[test]
    fn a_feeling_with_no_name_here_finds_one_too() {
        assert_eq!(nearest(dials(0.2, 1.0, -1.0))[0], "shy");
    }
}
