//! The move a feeling makes as it begins (the living lamp, #12872, section 3: "Strength sets the
//! size"). A small one makes none: it is the posture's and the light's. At medium the head joins, with
//! a small move or a gesture made smaller. A big one plays a whole-body gesture.
//!
//! Which one is found by what the feeling is made of ([`crate::gesture::nearest`],
//! [`crate::gesture::nearest_at_medium`]), never by its name. Of the gestures it is the nearest that
//! wasn't the last one played, so it is not the same twice running; of the few at medium, the
//! nearest, taking turns with one that is as near.
//!
//! None goes further than its file draws it, which is as far as every lamp goes: asked for more, a
//! `lean` or a `peek` would pass the reach of some (`sdk/python/tests/test_acts.py`).
//!
//! It is asked of `pai-act` as every act is, by the name of its file (contract 0.197), and a look as
//! every look is, of the body. At the lowest rank there is: whatever a person, the
//! talker or the stream asks of the body goes before it. Once for each feeling, as the head first
//! may show it and is free ([`Head`]): asked beside another's move it would be passed over as
//! `busy`, and the feeling, which goes on, would have no move at all. One that had begun before this
//! program did has had its move.
use crate::gesture::Move;
use pai_bus::{Bus, Subscriber};
use pai_msgs::{
    ActFrom, ActLibrary, ActNow, ActRequest, ActionKind, Felt, FeltStrength, StepAction,
};
use std::{collections::BTreeSet, io, time::Duration};

/// What `pai-act` says of the head: whether it is free (`act/now`), and which acts there are
/// (`act/library`).
pub struct Head {
    acts: Subscriber,
    library: Subscriber,
    names: BTreeSet<String>,
    /// When it was last told, and whether nothing had the head then or waited for it.
    told: Option<(u64, bool)>,
}

/// `act/library`, on a lamp from its one writer.
#[cfg(all(target_os = "linux", not(test)))]
fn library(bus: &Bus) -> io::Result<Subscriber> {
    let writers = ActLibrary::WRITERS;
    bus.subscribe_from(ActLibrary::TOPIC, "expression", ActLibrary::TYPE, writers)
}

/// Off Linux no kernel names a writer, and a test on Linux is no `pai-act.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn library(bus: &Bus) -> io::Result<Subscriber> {
    bus.subscribe_typed(ActLibrary::TOPIC, "expression", ActLibrary::TYPE)
}

impl Head {
    pub fn on(bus: &Bus) -> io::Result<Self> {
        Ok(Self {
            acts: bus.subscribe_typed(ActNow::TOPIC, "expression", ActNow::TYPE)?,
            library: library(bus)?,
            names: BTreeSet::new(),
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
        while let Ok(Some(message)) = self.library.recv(Duration::ZERO) {
            if let Ok(library) = message.parse::<ActLibrary>()
                && library.check().is_ok()
            {
                self.names = library.acts.into_iter().map(|act| act.name).collect();
            }
        }
        self.told.is_some_and(|(at_us, free)| {
            free && Duration::from_micros(now_us.saturating_sub(at_us)) <= ActNow::LASTS
        })
    }

    /// Whether `pai-act` has an act of that name, by the newest list it said. None before one came.
    pub fn has(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Moves {
    /// When this program first looked, and since when the feeling last answered holds.
    from_us: Option<u64>,
    since_us: Option<u64>,
    played: Option<&'static str>,
}

impl Moves {
    /// The move to ask at `now_us`, if one is due. `may`: the head may begin to show the
    /// feeling (`glow::May::begin`) and is free ([`Head::free`]).
    /// `has`: whether there is an act of that name ([`Head::has`]). With none that shows it, the feeling
    /// has its posture and its light alone.
    pub fn step(
        &mut self,
        now_us: u64,
        felt: Option<&Felt>,
        may: bool,
        has: impl Fn(&str) -> bool,
    ) -> Option<ActRequest> {
        let from_us = *self.from_us.get_or_insert(now_us);
        let felt = felt?;
        let dials = felt.dials();
        let near = match felt.strength {
            FeltStrength::Small => return None,
            FeltStrength::Medium => crate::gesture::nearest_at_medium_there(dials, has),
            FeltStrength::Big => crate::gesture::nearest_there(dials, has)
                .into_iter()
                .map(Move::whole)
                .collect(),
        };
        let since_us = felt.since_us.filter(|since| *since >= from_us)?;
        if !may || self.since_us == Some(since_us) {
            return None;
        }
        self.since_us = Some(since_us);
        let other = near
            .iter()
            .find(|gesture| Some(gesture.name) != self.played);
        let gesture = *other.or(near.first())?;
        self.played = Some(gesture.name);
        let look = pai_body::clips::look(gesture.name, None).is_some();
        let made = [("size", gesture.size), ("speed", gesture.speed)];
        let made = made.into_iter().filter(|(_, by)| *by != 1.0);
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
                what: gesture.name.to_owned(),
                args: made.map(|(arg, by)| (arg.to_owned(), by.into())).collect(),
                answers: None,
            },
            when: None,
            withheld: None,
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
            .filter_map(|now| Some((now, moves.step(now, Some(felt), may, |_| true)?)))
            .collect()
    }

    #[test]
    fn a_feeling_makes_one_move_of_its_size_as_it_begins_and_a_small_one_none() {
        for (kind, name) in FeltKind::NAMED {
            for strength in [FeltStrength::Small, FeltStrength::Medium, FeltStrength::Big] {
                let mut moves = Moves::default();
                moves.step(S, None, true, |_| true);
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
                    FeltStrength::Medium => crate::gesture::nearest_at_medium(kind.dials()),
                    FeltStrength::Big => crate::gesture::nearest(kind.dials())
                        .into_iter()
                        .map(Move::whole)
                        .collect(),
                };
                let [(at, ask)] = &asks[..] else {
                    panic!("{name}: {asks:?}");
                };
                assert_eq!(*at, 2 * S);
                ask.check().unwrap();
                assert_eq!(ask.cause.as_deref(), Some("t-2000000"));
                assert_eq!(ask.from, ActFrom::Expression);
                assert_eq!(ask.action.what, near[0].name);
                let told = |arg: &str| {
                    ask.action
                        .args
                        .get(arg)
                        .map_or(1.0, |by| by.as_f64().unwrap())
                };
                assert_eq!(told("size"), near[0].size, "{name}");
                assert_eq!(told("speed"), near[0].speed, "{name}");
                // An act is called with its args by name, and one it doesn't take ends it before it moves.
                if ask.action.kind == ActionKind::Act {
                    let line = signature(near[0].name);
                    for arg in ask.action.args.keys() {
                        assert!(
                            line.contains(&format!(" {arg}=")),
                            "{name}: {arg} in {line}"
                        );
                    }
                }
            }
        }
    }

    /// An act's own line, `async def NAME(robot, ...)`.
    fn signature(name: &str) -> String {
        let acts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../acts/acts");
        let file = std::fs::read_to_string(acts.join(format!("{name}.py"))).unwrap();
        let mut lines = file.lines();
        let own = lines.find(|line| line.starts_with(&format!("async def {name}(")));
        own.unwrap().to_owned()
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
        moves.step(S, None, true, |_| true);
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

    /// The moves the body has itself are far enough to be seen; the drawn acts' files are measured in
    /// `sdk/python/tests/test_acts.py`.
    #[test]
    fn the_bodys_own_moves_for_a_feeling_can_be_seen() {
        let least = crate::feeling::SEEN.to_degrees() as f32;
        let own = crate::gesture::names().filter_map(|name| {
            pai_body::clips::look(name, None).or_else(|| pai_body::felt_moves::played(name))
        });
        let mut seen = Vec::new();
        for clip in own {
            let counts = clip.frames.iter().flatten().map(|to| to.unsigned_abs());
            let degrees = f32::from(counts.max().unwrap()) * 360.0 / 4_096.0;
            assert!(degrees > least, "{}: {degrees:.1} degrees", clip.name);
            seen.push(clip.name);
        }
        for name in ["recoil", "shrink", "hide"] {
            assert!(seen.contains(&name), "{name} of {seen:?}");
        }
    }

    /// Begun while the lamp speaks or is held, it waits for the head; begun before this program
    /// started, or said by a writer that doesn't say when, it is left.
    #[test]
    fn it_waits_for_the_head_and_a_restart_plays_nothing_again() {
        let glad = felt(FeltKind::Happy, FeltStrength::Big, 2 * S);
        let mut moves = Moves::default();
        moves.step(S, None, true, |_| true);
        assert!(run(&mut moves, 2 * S, 8 * S, &glad, false).is_empty());
        assert_eq!(run(&mut moves, 8 * S, 20 * S, &glad, true)[0].0, 8 * S);
        assert!(run(&mut Moves::default(), 3 * S, 20 * S, &glad, true).is_empty());
        let undated = Felt {
            since_us: None,
            ..glad
        };
        let mut moves = Moves::default();
        moves.step(S, None, true, |_| true);
        assert!(run(&mut moves, 2 * S, 20 * S, &undated, true).is_empty());
    }
}
