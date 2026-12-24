//! A lamp nobody can think for folds once nobody is there (contract 0.119).
//!
//! The stream chooses how the lamp stands. While it can't think (`thought/now` says so, or has
//! gone stale: `pai-thought` is gone), nobody would ever ask a standing lamp down. So `pai-act`
//! asks `fold` in its place, once for each time the lamp stood up, and only with nobody there: a
//! lamp whose model failed once doesn't fold in front of someone. No time is counted here.

use pai_msgs::{ActFrom, ActRequest, ActionKind, Opening, StepAction, ThoughtNow};
use serde_json::Value;

/// The move, one of the body's own (`pai_msgs::BodyMoveRequest::FOLD`).
const FOLD: &str = pai_msgs::BodyMoveRequest::FOLD;

/// What the fold is asked for, once each.
#[derive(Debug, Default)]
pub struct Folds {
    /// The stand the lamp was last asked down from, by when it began.
    asked: Option<u64>,
    /// The newest `thought/now`, and when it was read.
    thinks: Option<(u64, bool)>,
}

impl Folds {
    /// `thought/now`, read at `now_us`.
    pub fn thinks(&mut self, said: &ThoughtNow, now_us: u64) {
        self.thinks = Some((now_us, said.thinking));
    }

    /// The fold to ask at `now_us`, from the newest fresh `world/state` (`world`), or none. `free`:
    /// nothing plays or waits on the head. [`Folds::went`] once it is asked.
    pub fn due(&self, world: Option<&Value>, free: bool, now_us: u64) -> Option<ActRequest> {
        let lasts = ThoughtNow::LASTS.as_micros() as u64;
        let thinks = self
            .thinks
            .is_some_and(|(at, thinks)| thinks && now_us.saturating_sub(at) <= lasts);
        // With no fresh world nobody knows how it stands, and the body folds by its own.
        let world = world?;
        let posture = &world["self"]["posture"];
        let up = posture["stand"] == "standing" || posture["stand"] == "rising";
        // Not known counts as nobody.
        let nobody = crate::opening::from_world(world).is_none_or(|open| open == Opening::Away);
        if thinks || !up || !nobody || !free || self.asked == Some(since(world)) {
            return None;
        }
        Some(ActRequest {
            id: format!("act-fold-{now_us}"),
            at_us: now_us,
            cause: None,
            asked_by: None,
            // The lamp's own quiet life, the lowest rank there is.
            from: ActFrom::Expression,
            action: StepAction {
                kind: ActionKind::Body,
                what: FOLD.to_owned(),
                args: Default::default(),
                answers: None,
            },
            when: None,
            drawn: None,
        })
    }

    /// The fold [`Folds::due`] gave was asked: not again for this stand.
    pub fn went(&mut self, world: Option<&Value>) {
        self.asked = world.map(since);
    }
}

/// When the lamp's stand became what it is.
fn since(world: &Value) -> u64 {
    world["self"]["posture"]["since_us"]
        .as_u64()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;

    fn world(someone: Value, stand: &str, since_us: u64) -> Value {
        json!({"here": {"someone": someone}, "people_in_view": 0,
            "self": {"posture": {"stand": stand, "share": 100, "since_us": since_us}}})
    }

    fn said(thinking: bool) -> ThoughtNow {
        ThoughtNow {
            thinking,
            why: (!thinking).then(|| ThoughtNow::UNANSWERED.to_owned()),
            since_us: 1,
        }
    }

    /// The internet is cut with someone there: the lamp stays up, and is asked down once they
    /// leave; once for that stand, and again for the next.
    #[test]
    fn a_lamp_nobody_can_think_for_is_asked_down_once_nobody_is_there() {
        let mut folds = Folds::default();
        folds.thinks(&said(false), S);
        let there = world(json!(true), "standing", 5);
        assert_eq!(folds.due(Some(&there), true, S), None);
        let gone = world(json!(false), "standing", 5);
        // A move under way ends first.
        assert_eq!(folds.due(Some(&gone), false, S), None);
        let ask = folds.due(Some(&gone), true, S).unwrap();
        assert_eq!(ask.check(), Ok(()));
        assert_eq!(ask.action.what, FOLD);
        folds.went(Some(&gone));
        assert_eq!(folds.due(Some(&gone), true, S), None);
        assert_eq!(
            folds.due(Some(&world(json!(false), "folded", 9)), true, S),
            None
        );
        let again = world(json!(false), "standing", 12);
        assert!(folds.due(Some(&again), true, S).is_some());
    }

    /// A stream that thinks chooses for itself. One gone says nothing, and is as one that can't.
    #[test]
    fn a_stream_that_thinks_is_left_to_choose_and_one_gone_is_not_waited_for() {
        let mut folds = Folds::default();
        let gone = world(json!(false), "standing", 5);
        folds.thinks(&said(true), S);
        assert_eq!(folds.due(Some(&gone), true, S), None);
        assert_eq!(folds.due(Some(&gone), true, 4 * S), None);
        assert!(folds.due(Some(&gone), true, 4 * S + 1).is_some());
        // No fresh world: nothing is asked.
        assert_eq!(Folds::default().due(None, true, S), None);
    }
}
