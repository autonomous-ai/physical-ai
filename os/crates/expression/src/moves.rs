//! The move a feeling makes as it begins (the living lamp, #12872, section 3: "Strength sets the
//! size"). A small one makes none: it is the posture's and the light's. At medium the head joins, with
//! one of the body's own head moves. A big one plays one of v1's whole-body gestures.
//!
//! Which one is found by what the feeling is made of ([`crate::gesture::nearest`],
//! [`crate::gesture::nearest_of_the_head`]), never by its name. Of the gestures it is the nearest that
//! wasn't the last one played, so it is not the same twice running; of the head's few moves, the
//! nearest, taking turns with one that is as near.
//!
//! A head's move is as lively as the feeling has energy, on the body's own scale of 1 to 5: an amused
//! `bob` goes farther and quicker than a mild one. As drawn, at 1, it was too small to be seen
//! (Pipeline's readers on #12872). The others have one size, and a gesture of v1's plays whole, as
//! recorded.
//!
//! It is asked of `pai-act` as every act is, by the name of its file (contract 0.197), and a look as
//! every look is, of the body. At the lowest rank there is: whatever a person, the
//! talker or the stream asks of the body goes before it. Once for each feeling, as the head first
//! may show it. One that had begun before this program did has had its move.
use pai_msgs::{ActFrom, ActLibrary, ActRequest, ActionKind, Felt, FeltStrength, StepAction};

#[derive(Clone, Debug, Default)]
pub struct Moves {
    /// When this program first looked, and since when the feeling last answered holds.
    from_us: Option<u64>,
    since_us: Option<u64>,
    played: Option<&'static str>,
    /// The acts `pai-act` has a file for, as it last said them. Nothing is left out before it has.
    pub library: Option<ActLibrary>,
}

/// How lively the body plays a move of a feeling with that energy: all of the one scale on all of
/// the other.
fn liveliness(energy: f32) -> u8 {
    1 + (energy.clamp(0.0, 1.0) * 4.0).round() as u8
}

impl Moves {
    /// `chosen` if the lamp has it: a look is the body's own, anything else is a file of the
    /// library. For an act that waits, the next nearest the lamp has, and only if no joint of it goes
    /// farther or faster: nothing bigger comes by itself than what was left out. Else none: the light
    /// says it alone.
    fn stand_in(&self, chosen: &'static str, near: &[&'static str]) -> Option<&'static str> {
        let has = |name: &str| {
            pai_body::clips::look(name, None).is_some()
                || (self.library.as_ref())
                    .is_none_or(|library| library.acts.iter().any(|act| act.name == name))
        };
        if has(chosen) {
            return Some(chosen);
        }
        let at = near.iter().position(|name| *name == chosen)?;
        let after = near.iter().cycle().skip(at + 1).take(near.len() - 1);
        let next = after.copied().find(|name| has(name))?;
        crate::gesture::no_bigger(next, chosen).then_some(next)
    }

    /// The move to ask at `now_us`, if one is due. `may`: the head may begin to show the
    /// feeling (`glow::May::begin`).
    pub fn step(&mut self, now_us: u64, felt: Option<&Felt>, may: bool) -> Option<ActRequest> {
        let from_us = *self.from_us.get_or_insert(now_us);
        let felt = felt?;
        let dials = felt.dials();
        let near = match felt.strength {
            FeltStrength::Small => return None,
            FeltStrength::Medium => crate::gesture::nearest_of_the_head(dials),
            FeltStrength::Big => crate::gesture::nearest(dials),
        };
        let since_us = felt.since_us.filter(|since| *since >= from_us)?;
        if !may || self.since_us == Some(since_us) {
            return None;
        }
        self.since_us = Some(since_us);
        let other = near.iter().find(|gesture| Some(**gesture) != self.played);
        let gesture = *other.or(near.first())?;
        // The turn is taken as it would be, though another move, or none, stands in.
        self.played = Some(gesture);
        let gesture = self.stand_in(gesture, &near)?;
        // Only these have more than one size: a look has its own, and a gesture plays as recorded.
        let args = pai_body::curious::NAMES
            .contains(&gesture)
            .then(|| ("level".to_owned(), liveliness(dials.energy).into()));
        let look = pai_body::clips::look(gesture, None).is_some();
        Some(ActRequest {
            id: format!("feeling-{since_us}"),
            at_us: now_us,
            cause: felt.step.clone(),
            asked_by: None,
            from: ActFrom::Expression,
            action: StepAction {
                kind: if look {
                    ActionKind::Body
                } else {
                    ActionKind::Act
                },
                what: gesture.to_owned(),
                args: args.into_iter().collect(),
                answers: None,
            },
            when: None,
            drawn: None,
            said_us: None,
            task: None,
            work: None,
            piece: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::FeltKind;

    const S: u64 = 1_000_000;

    fn felt(kind: FeltKind, strength: FeltStrength, since_us: u64) -> Felt {
        Felt {
            strength,
            since_us: Some(since_us),
            step: Some(format!("t-{since_us}")),
            ..Felt::named(kind, since_us + 90 * S)
        }
    }

    /// Steps of 20 ms, as the planner's: what was asked and when.
    fn run(
        moves: &mut Moves,
        from: u64,
        to: u64,
        felt: &Felt,
        may: bool,
    ) -> Vec<(u64, ActRequest)> {
        (from..to)
            .step_by(20_000)
            .filter_map(|now| Some((now, moves.step(now, Some(felt), may)?)))
            .collect()
    }

    #[test]
    fn a_feeling_makes_one_move_of_its_size_as_it_begins_and_a_small_one_none() {
        for (kind, name) in FeltKind::NAMED {
            for strength in [FeltStrength::Small, FeltStrength::Medium, FeltStrength::Big] {
                let mut moves = Moves::default();
                moves.step(S, None, true);
                let asks = run(
                    &mut moves,
                    2 * S,
                    60 * S,
                    &felt(kind, strength, 2 * S),
                    true,
                );
                let near = match strength {
                    FeltStrength::Small => {
                        assert!(asks.is_empty(), "{name}");
                        continue;
                    }
                    FeltStrength::Medium => crate::gesture::nearest_of_the_head(kind.dials()),
                    FeltStrength::Big => crate::gesture::nearest(kind.dials()),
                };
                let [(at, ask)] = &asks[..] else {
                    panic!("{name}: {asks:?}");
                };
                assert_eq!(*at, 2 * S);
                ask.check().unwrap();
                assert_eq!(ask.cause.as_deref(), Some("t-2000000"));
                assert_eq!(ask.from, ActFrom::Expression);
                assert_eq!(ask.action.what, near[0]);
                assert!(pai_msgs::BodyMoveRequest::NAMED.contains(&near[0]));
            }
        }
    }

    /// `pai-act` refuses an act it has no file for, and the feeling would then show no move. So of
    /// what a feeling can make, only looks and the library's acts are asked, and for an act that
    /// waits nothing bigger than it.
    #[test]
    fn a_feeling_asks_only_for_what_the_library_has_and_nothing_bigger_in_its_place() {
        let files = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../acts/acts");
        let acts: Vec<pai_msgs::NamedAct> = std::fs::read_dir(files)
            .unwrap()
            .filter_map(|file| {
                let name = file.unwrap().file_name().into_string().unwrap();
                Some(pai_msgs::NamedAct {
                    name: name.strip_suffix(".py")?.to_owned(),
                    line: "What it shows.".into(),
                    digest: "0".repeat(64),
                    open: false,
                })
            })
            .collect();
        let has = |name: &str| acts.iter().any(|act| act.name == name);
        let library = pai_msgs::ActLibrary { acts: acts.clone() };
        for (kind, own) in FeltKind::NAMED {
            for strength in [FeltStrength::Medium, FeltStrength::Big] {
                let mut moves = Moves {
                    library: Some(library.clone()),
                    ..Moves::default()
                };
                moves.step(S, None, true);
                let asked: Vec<Option<String>> = (1..5)
                    .map(|time| {
                        let since = time * 100 * S;
                        let asks = run(
                            &mut moves,
                            since,
                            since + S,
                            &felt(kind, strength, since),
                            true,
                        );
                        asks.first().map(|(_, ask)| ask.action.what.clone())
                    })
                    .collect();
                eprintln!("{own} {strength:?}: {asked:?}");
                for name in asked.iter().flatten() {
                    assert!(
                        has(name) || pai_body::clips::look(name, None).is_some(),
                        "{own}: {name}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_same_feeling_again_is_not_the_same_gesture() {
        let mut moves = Moves::default();
        moves.step(S, None, true);
        let played: Vec<_> = (1..7)
            .map(|time| {
                let since = time * 10 * S;
                let glad = felt(FeltKind::Happy, FeltStrength::Big, since);
                let asks = run(&mut moves, since, since + 5 * S, &glad, true);
                assert_eq!(asks.len(), 1);
                asks[0].1.action.what.clone()
            })
            .collect();
        assert!(played.windows(2).all(|two| two[0] != two[1]), "{played:?}");
    }

    /// As the body will play them. Whoever watches has to see it: the readers of the films saw moves
    /// of 11 degrees and more, and not those of 3 to 6 (#12872).
    #[test]
    fn a_heads_move_is_as_lively_as_the_feeling() {
        let farthest = |kind: FeltKind| {
            let mut moves = Moves::default();
            moves.step(S, None, true);
            let felt = felt(kind, FeltStrength::Medium, 2 * S);
            let action = moves.step(2 * S, Some(&felt), true).unwrap().action;
            let level = action
                .args
                .get("level")
                .map(|level| level.as_u64().unwrap() as u8);
            let clip = pai_body::clips::look(&action.what, level)
                .or_else(|| (action.what == "lean").then_some(&pai_body::clips::LEAN))
                .or_else(|| pai_body::felt_moves::played(&action.what))
                .or_else(|| pai_body::curious::played(&action.what, level?))
                .unwrap();
            let counts = clip.frames.iter().flatten().map(|to| to.unsigned_abs());
            let degrees = f32::from(counts.max().unwrap()) * 360.0 / 4_096.0;
            let lasts = clip.duration_us() as f32 / 1e6;
            eprintln!(
                "{kind:?}: {} at {level:?}, {degrees:.1} degrees, {lasts:.1} s",
                action.what
            );
            degrees
        };
        for (kind, name) in FeltKind::NAMED {
            let least = crate::feeling::SEEN.to_degrees() as f32;
            assert!(
                farthest(kind) > least,
                "{name}: the head's servos don't follow it"
            );
        }
        assert!(farthest(FeltKind::Happy) > 1.5 * farthest(FeltKind::Amused));
    }

    /// Begun while the lamp speaks or is held, it waits for the head; begun before this program
    /// started, or said by a writer that doesn't say when, it is left.
    #[test]
    fn it_waits_for_the_head_and_a_restart_plays_nothing_again() {
        let glad = felt(FeltKind::Happy, FeltStrength::Big, 2 * S);
        let mut moves = Moves::default();
        moves.step(S, None, true);
        assert!(run(&mut moves, 2 * S, 8 * S, &glad, false).is_empty());
        assert_eq!(run(&mut moves, 8 * S, 20 * S, &glad, true)[0].0, 8 * S);
        assert!(run(&mut Moves::default(), 3 * S, 20 * S, &glad, true).is_empty());
        let undated = Felt {
            since_us: None,
            ..glad
        };
        let mut moves = Moves::default();
        moves.step(S, None, true);
        assert!(run(&mut moves, 2 * S, 20 * S, &undated, true).is_empty());
    }
}
