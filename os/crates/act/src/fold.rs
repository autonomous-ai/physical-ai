//! A lamp nobody can think for folds once nobody is there (contract 0.119).
//!
//! The stream chooses how the lamp stands. While it can't think (`thought/now` says so, or has
//! gone stale: `pai-thought` is gone), nobody would ever ask a standing lamp down. So `pai-act`
//! asks `fold` in its place: a rule, kept because nobody is left to choose. Only with nobody
//! there: a lamp whose model failed once doesn't fold in front of someone. Never against a person
//! who had it stand. Once for each time the lamp stood up, and again once something else has had
//! or held the head since. No time is counted here.

use pai_msgs::{ActFrom, ActNow, ActRequest, ActionKind, Opening, StepAction, ThoughtNow};
use serde_json::Value;

/// The move, one of the body's own (`pai_msgs::BodyMoveRequest::FOLD`).
const FOLD: &str = pai_msgs::BodyMoveRequest::FOLD;

/// What the fold was asked for, and whether the stream can think.
#[derive(Debug, Default)]
pub struct Folds {
    /// The stand the lamp was last asked down from, by when it began, and the ask's id.
    asked: Option<(u64, String)>,
    /// The newest `thought/now`, and when it was read.
    thinks: Option<(u64, bool)>,
}

/// The fold, as the lamp's own, at the lowest rank there is.
pub fn ask(now_us: u64) -> ActRequest {
    ActRequest {
        id: format!("act-fold-{now_us}"),
        at_us: now_us,
        cause: None,
        asked_by: None,
        from: ActFrom::Expression,
        action: StepAction {
            kind: ActionKind::Body,
            what: FOLD.to_owned(),
            args: Default::default(),
            answers: None,
        },
        when: None,
        drawn: None,
    }
}

impl Folds {
    /// `thought/now`, read at `now_us`.
    pub fn thinks(&mut self, said: &ThoughtNow, now_us: u64) {
        self.thinks = Some((now_us, said.thinking));
    }

    /// Whether `id` is the fold asked last.
    pub fn is(&self, id: &str) -> bool {
        self.asked.as_ref().is_some_and(|(_, asked)| asked == id)
    }

    /// Something else has the head, or holds it: a fold that it ended, or kept from beginning, is
    /// asked again after it.
    pub fn over(&mut self) {
        self.asked = None;
    }

    /// Whether to ask the fold at `now_us`, with the head free, from the newest fresh
    /// `world/state` (`world`) and `act/now` (`act`).
    pub fn due(&self, world: Option<&Value>, act: &ActNow, now_us: u64) -> bool {
        let lasts = ThoughtNow::LASTS.as_micros() as u64;
        let thinks = self
            .thinks
            .is_some_and(|(at, thinks)| thinks && now_us.saturating_sub(at) <= lasts);
        // With no fresh world nobody knows how it stands, and the body folds by its own.
        let Some(world) = world.filter(|_| !thinks) else {
            return false;
        };
        let stand = world["self"]["posture"]["stand"].as_str().unwrap_or("");
        let up = stand == "standing" || stand == "rising";
        // Not known counts as nobody.
        let nobody = crate::opening::from_world(world).is_none_or(|open| open == Opening::Away);
        let theirs = act
            .why_so(stand, since(world))
            .is_some_and(|last| last.asked_by.is_some());
        let asked = self.asked.as_ref().map(|(since, _)| *since);
        up && nobody && !theirs && asked != Some(since(world))
    }

    /// The fold went out as `id`: not again for this stand, unless [`Folds::over`].
    pub fn went(&mut self, id: &str, world: Option<&Value>) {
        self.asked = world.map(|world| (since(world), id.to_owned()));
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
        let act = ActNow::default();
        let mut folds = Folds::default();
        folds.thinks(&said(false), S);
        let there = world(json!(true), "standing", 5);
        assert!(!folds.due(Some(&there), &act, S));
        let gone = world(json!(false), "standing", 5);
        assert!(folds.due(Some(&gone), &act, S));
        let fold = ask(S);
        assert_eq!(fold.check(), Ok(()));
        folds.went(&fold.id, Some(&gone));
        assert!(folds.is(&fold.id) && !folds.due(Some(&gone), &act, S));
        assert!(!folds.due(Some(&world(json!(false), "folded", 9)), &act, S));
        assert!(folds.due(Some(&world(json!(false), "standing", 12)), &act, S));
        // A stop, or another's move, came between: asked again after it.
        folds.over();
        assert!(folds.due(Some(&gone), &act, S));
    }

    /// A stream that thinks chooses for itself. One gone says nothing, and is as one that can't.
    #[test]
    fn a_stream_that_thinks_is_left_to_choose_and_one_gone_is_not_waited_for() {
        let act = ActNow::default();
        let mut folds = Folds::default();
        let gone = world(json!(false), "standing", 5);
        folds.thinks(&said(true), S);
        assert!(!folds.due(Some(&gone), &act, S));
        assert!(!folds.due(Some(&gone), &act, 4 * S));
        assert!(folds.due(Some(&gone), &act, 4 * S + 1));
        // No fresh world: nothing is asked.
        assert!(!Folds::default().due(None, &act, S));
    }

    /// Someone the eyes can't see had it stand: it stays up for them, until it has folded since.
    #[test]
    fn a_stand_a_person_asked_for_is_not_undone() {
        let stood = |asked_by: Value| -> ActNow {
            let none = json!({"now": null, "waiting": []});
            serde_json::from_value(json!({"head": none, "voice": none, "skills": none,
                "posture": {"id": "a-1", "from": "talk", "asked_by": asked_by, "cause": null,
                    "what": "stand", "since_us": 20}}))
            .unwrap()
        };
        let folds = Folds::default();
        let up = |since_us| world(json!(false), "standing", since_us);
        assert!(!folds.due(Some(&up(15)), &stood(json!("line-3")), S));
        assert!(
            folds.due(Some(&up(15)), &stood(json!(null)), S),
            "its own idea"
        );
        assert!(
            folds.due(Some(&up(30)), &stood(json!("line-3")), S),
            "up again since"
        );
    }
}
