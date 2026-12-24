//! A big feeling plays one whole-body gesture (the living lamp, #12872, section 3: "Strength sets
//! the size"). Small and medium ask for none: they are the head's, the breath's and the ring's.
//!
//! Which one is found by what the feeling is made of ([`crate::gesture::nearest`]), never by its
//! name, and is the nearest that wasn't the last one played, so it is not the same twice running.
//!
//! It is asked of `pai-act` as every move is, at the lowest rank there is: whatever a person, the
//! talker or the stream asks of the body goes before it. Once for each feeling, as the head first
//! may show it. One that had begun before this program did has had its gesture.
use pai_msgs::{ActFrom, ActRequest, ActionKind, Felt, FeltStrength, StepAction};

#[derive(Clone, Debug, Default)]
pub struct Big {
    /// When this program first looked, and since when the feeling last answered holds.
    from_us: Option<u64>,
    since_us: Option<u64>,
    played: Option<&'static str>,
}

impl Big {
    /// The gesture to ask at `now_us`, if one is due. `may`: the head may begin to show the
    /// feeling (`glow::May::begin`).
    pub fn step(&mut self, now_us: u64, felt: Option<&Felt>, may: bool) -> Option<ActRequest> {
        let from_us = *self.from_us.get_or_insert(now_us);
        let felt = felt.filter(|felt| felt.strength == FeltStrength::Big)?;
        let since_us = felt.since_us.filter(|since| *since >= from_us)?;
        if !may || self.since_us == Some(since_us) {
            return None;
        }
        self.since_us = Some(since_us);
        let near = crate::gesture::nearest(felt.dials());
        let gesture = near
            .into_iter()
            .find(|gesture| Some(*gesture) != self.played)?;
        self.played = Some(gesture);
        Some(ActRequest {
            id: format!("feeling-{since_us}"),
            at_us: now_us,
            cause: felt.step.clone(),
            asked_by: None,
            from: ActFrom::Expression,
            action: StepAction {
                kind: ActionKind::Body,
                what: gesture.to_owned(),
                args: Default::default(),
                answers: None,
            },
            when: None,
            drawn: None,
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
    fn run(big: &mut Big, from: u64, to: u64, felt: &Felt, may: bool) -> Vec<(u64, ActRequest)> {
        (from..to)
            .step_by(20_000)
            .filter_map(|now| Some((now, big.step(now, Some(felt), may)?)))
            .collect()
    }

    #[test]
    fn a_big_feeling_plays_one_gesture_as_it_begins_and_a_smaller_one_none() {
        for (kind, name) in FeltKind::NAMED {
            for strength in [FeltStrength::Small, FeltStrength::Medium, FeltStrength::Big] {
                let mut big = Big::default();
                big.step(S, None, true);
                let asks = run(&mut big, 2 * S, 60 * S, &felt(kind, strength, 2 * S), true);
                if strength != FeltStrength::Big {
                    assert!(asks.is_empty(), "{name} {strength:?}");
                    continue;
                }
                let [(at, ask)] = &asks[..] else {
                    panic!("{name}: {asks:?}");
                };
                assert_eq!(*at, 2 * S);
                ask.check().unwrap();
                assert_eq!(ask.cause.as_deref(), Some("t-2000000"));
                assert_eq!(ask.from, ActFrom::Expression);
                assert_eq!(ask.action.what, crate::gesture::nearest(kind.dials())[0]);
            }
        }
    }

    #[test]
    fn the_same_feeling_again_is_not_the_same_gesture() {
        let mut big = Big::default();
        big.step(S, None, true);
        let played: Vec<_> = (1..7)
            .map(|time| {
                let since = time * 10 * S;
                let glad = felt(FeltKind::Happy, FeltStrength::Big, since);
                let asks = run(&mut big, since, since + 5 * S, &glad, true);
                assert_eq!(asks.len(), 1);
                asks[0].1.action.what.clone()
            })
            .collect();
        assert!(played.windows(2).all(|two| two[0] != two[1]), "{played:?}");
    }

    /// Begun while the lamp speaks or is held, it waits for the head; begun before this program
    /// started, or said by a writer that doesn't say when, it is left.
    #[test]
    fn it_waits_for_the_head_and_a_restart_plays_nothing_again() {
        let glad = felt(FeltKind::Happy, FeltStrength::Big, 2 * S);
        let mut big = Big::default();
        big.step(S, None, true);
        assert!(run(&mut big, 2 * S, 8 * S, &glad, false).is_empty());
        assert_eq!(run(&mut big, 8 * S, 20 * S, &glad, true)[0].0, 8 * S);
        assert!(run(&mut Big::default(), 3 * S, 20 * S, &glad, true).is_empty());
        let undated = Felt {
            since_us: None,
            ..glad
        };
        let mut big = Big::default();
        big.step(S, None, true);
        assert!(run(&mut big, 2 * S, 20 * S, &undated, true).is_empty());
    }
}
