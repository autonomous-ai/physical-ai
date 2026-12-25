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
//! may show it and is free ([`Head`]): asked beside another's move it would be passed over as
//! `busy`, and the feeling, which goes on, would have no move at all. One that had begun before this
//! program did has had its move.
use pai_bus::{Bus, Subscriber};
use pai_msgs::{ActFrom, ActNow, ActRequest, ActionKind, Felt, FeltStrength, StepAction};
use std::{io, time::Duration};

/// Whether the head is free, as `pai-act` says it (`act/now`).
pub struct Head {
    acts: Subscriber,
    /// When it was last told, and whether nothing had the head then or waited for it.
    told: Option<(u64, bool)>,
}

impl Head {
    pub fn on(bus: &Bus) -> io::Result<Self> {
        Ok(Self {
            acts: bus.subscribe_typed(ActNow::TOPIC, "expression", ActNow::TYPE)?,
            told: None,
        })
    }

    /// Not while it isn't known: with `pai-act` gone nobody would make the move.
    pub fn free(&mut self, now_us: u64) -> bool {
        while let Ok(Some(message)) = self.acts.recv(Duration::ZERO) {
            if let Ok(acts) = message.parse::<ActNow>() {
                let free = acts.head.now.is_none() && acts.head.waiting.is_empty();
                self.told = Some((now_us, free));
            }
        }
        self.told.is_some_and(|(at_us, free)| {
            free && Duration::from_micros(now_us.saturating_sub(at_us)) <= ActNow::LASTS
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Moves {
    /// When this program first looked, and since when the feeling last answered holds.
    from_us: Option<u64>,
    since_us: Option<u64>,
    played: Option<&'static str>,
}

/// How lively the body plays a move of a feeling with that energy: all of the one scale on all of
/// the other.
fn liveliness(energy: f32) -> u8 {
    1 + (energy.clamp(0.0, 1.0) * 4.0).round() as u8
}

impl Moves {
    /// The move to ask at `now_us`, if one is due. `may`: the head may begin to show the
    /// feeling (`glow::May::begin`) and is free ([`Head::free`]).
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
        self.played = Some(gesture);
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
            forgot_us: None,
            drawn: None,
            said_us: None,
            caller: None,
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

    /// `pai-act` refuses an act it has no file for, and the feeling would then show no move.
    #[test]
    fn each_move_a_feeling_can_make_has_its_file_or_is_a_look() {
        let acts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../acts/acts");
        for name in crate::gesture::names() {
            let file = std::fs::read_to_string(acts.join(format!("{name}.py")));
            let look = pai_body::clips::look(name, None).is_some();
            assert_ne!(look, file.is_ok(), "{name}");
            assert!(look || file.unwrap().contains(&format!("async def {name}(")));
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
