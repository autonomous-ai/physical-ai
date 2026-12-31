//! How the lamp stands by `world/state`'s `self.posture`, held against `body/posture`'s own word.
//!
//! For one build both are read. The old way, `body/posture`, decides alone; where the world says something else, one
//! line in the journal names the field as that begins, and one says when it is over. Then the old way goes, and this
//! file with it. The lamp's name (`name/heard`) stays straight: it is a reflex.

use pai_msgs::{SelfPosture, Stand, WorldState};
use serde::Deserialize;
use serde_json::Value;

/// How the lamp stands, and since when.
pub type Stands = (Stand, u64);

/// `self.posture` of a fresh `world/state`; none when it doesn't say.
pub fn stands(world: &Value) -> Option<Stands> {
    let posture = SelfPosture::deserialize(world.get("self")?.get("posture")?).ok()?;
    Some((posture.stand, posture.since_us))
}

/// What differs, by its name; none when both say the same, also when neither says anything.
fn differs(old: Option<Stands>, world: Option<Stands>) -> Option<&'static str> {
    match (old, world) {
        (Some(_), None) => Some("the world doesn't say it"),
        (None, Some(_)) => Some("the world alone says it"),
        (Some(old), Some(world)) if old.0 != world.0 => Some("stand"),
        (Some(old), Some(world)) if old.1 != world.1 => Some("since_us"),
        _ => None,
    }
}

/// The difference there is now.
#[derive(Debug, Default)]
pub struct Beside {
    /// What differs, and since when.
    apart: Option<(&'static str, u64)>,
    /// What the journal was last told of, until both agree again.
    told: Option<&'static str>,
}

impl Beside {
    /// Holds the two against each other at `now_us`, and gives the journal's line if there is one. To be asked when
    /// the world has said something, and while it is silent. The world is always a moment behind, so a difference
    /// counts once it has stood for as long as the world takes to say itself anew.
    pub fn look(
        &mut self,
        old: Option<Stands>,
        world: Option<Stands>,
        now_us: u64,
    ) -> Option<String> {
        let Some(what) = differs(old, world) else {
            self.apart = None;
            return (self.told.take())
                .map(|_| "body/posture and world/state say the same again".into());
        };
        let since_us = match self.apart {
            Some((was, since_us)) if was == what => since_us,
            _ => now_us,
        };
        self.apart = Some((what, since_us));
        let stood = u128::from(now_us.saturating_sub(since_us)) >= WorldState::EVERY.as_micros();
        if !stood || self.told == Some(what) {
            return None;
        }
        self.told = Some(what);
        Some(format!("body/posture and world/state differ: {what}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;
    const UP: Option<Stands> = Some((Stand::Standing, 7));

    /// Read from what `pai-world` itself makes of the body's word, by its own type.
    #[test]
    fn the_worlds_word_is_the_bodys() {
        let posture = SelfPosture {
            stand: Stand::Standing,
            share: 100,
            since_us: 7,
            asked: None,
            by_hand: false,
            waits_for_hand: false,
        };
        let world = json!({"self": {"posture": posture}});
        assert_eq!(stands(&world), UP);
        for silent in [
            json!({}),
            json!({"self": {}}),
            json!({"self": {"posture": null}}),
        ] {
            assert_eq!(stands(&silent), None);
        }
    }

    #[test]
    fn the_same_is_told_to_nobody() {
        let mut beside = Beside::default();
        for at in 0..9 {
            assert_eq!(beside.look(UP, UP, at * S), None);
            assert_eq!(beside.look(None, None, at * S), None);
        }
        // The world is a moment behind each change.
        let down = Some((Stand::Folding, 20));
        assert_eq!(beside.look(down, UP, 20 * S), None);
        assert_eq!(beside.look(down, down, 20 * S + 9), None);
    }

    #[test]
    fn a_difference_is_told_as_it_begins_and_as_it_ends() {
        let mut beside = Beside::default();
        let down = Some((Stand::Folded, 7));
        assert_eq!(beside.look(UP, down, S), None);
        let line = beside.look(UP, down, 2 * S).unwrap();
        assert_eq!(line, "body/posture and world/state differ: stand");
        for at in 3..99 {
            assert_eq!(beside.look(UP, down, at * S), None);
        }
        assert!(beside.look(UP, UP, 99 * S).unwrap().ends_with("same again"));
        assert_eq!(beside.look(UP, UP, 100 * S), None);
        // Another field, after it.
        let later = Some((Stand::Standing, 8));
        assert_eq!(beside.look(UP, later, 101 * S), None);
        let line = beside.look(UP, later, 102 * S).unwrap();
        assert!(line.ends_with("differ: since_us"), "{line}");
    }
}
