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
    /// When the newest `thought/now` was read, and what keeps the stream from thinking, if
    /// anything does.
    thinks: Option<(u64, Option<String>)>,
}

/// Why, when `thought/now` has gone stale: `pai-thought` is gone.
const GONE: &str = "gone";

/// The fold, as the lamp's own, at the lowest rank there is. Its cause is the rule's name and why
/// the stream couldn't think, so its turn and its end both say what it was for.
pub fn ask(why: &str, now_us: u64) -> ActRequest {
    ActRequest {
        id: format!("act-fold-{now_us}"),
        at_us: now_us,
        cause: Some(format!("nobody-can-choose-{why}")),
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
        self.thinks = Some((now_us, said.why.clone()));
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

    /// What keeps the stream from thinking at `now_us`; none while it can.
    pub fn why(&self, now_us: u64) -> Option<&str> {
        let lasts = ThoughtNow::LASTS.as_micros() as u64;
        match &self.thinks {
            Some((at, why)) if now_us.saturating_sub(*at) <= lasts => why.as_deref(),
            _ => Some(GONE),
        }
    }

    /// Whether to ask the fold of a lamp nobody can think for, with the head free, from the newest
    /// fresh `world/state` (`world`) and `act/now` (`act`).
    pub fn due(&self, world: Option<&Value>, act: &ActNow) -> bool {
        // With no fresh world nobody knows how it stands, and the body folds by its own.
        let Some(world) = world else {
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
        assert!(!folds.due(Some(&there), &act));
        let gone = world(json!(false), "standing", 5);
        assert!(folds.due(Some(&gone), &act));
        let fold = ask(folds.why(S).unwrap(), S);
        assert_eq!(fold.check(), Ok(()));
        assert_eq!(fold.cause.as_deref(), Some("nobody-can-choose-unanswered"));
        folds.went(&fold.id, Some(&gone));
        assert!(folds.is(&fold.id) && !folds.due(Some(&gone), &act));
        assert!(!folds.due(Some(&world(json!(false), "folded", 9)), &act));
        assert!(folds.due(Some(&world(json!(false), "standing", 12)), &act));
        // A stop, or another's move, came between: asked again after it.
        folds.over();
        assert!(folds.due(Some(&gone), &act));
    }

    /// A stream that thinks chooses for itself. One gone says nothing, and is as one that can't.
    #[test]
    fn a_stream_that_thinks_is_left_to_choose_and_one_gone_is_not_waited_for() {
        let act = ActNow::default();
        let mut folds = Folds::default();
        assert_eq!(folds.why(S), Some(GONE), "not heard yet");
        folds.thinks(&said(true), S);
        assert_eq!(folds.why(S), None);
        assert_eq!(folds.why(4 * S), None);
        assert_eq!(folds.why(4 * S + 1), Some(GONE));
        // No fresh world: nothing is asked.
        assert!(!folds.due(None, &act));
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
        assert!(!folds.due(Some(&up(15)), &stood(json!("line-3"))));
        assert!(
            folds.due(Some(&up(15)), &stood(json!(null))),
            "its own idea"
        );
        assert!(
            folds.due(Some(&up(30)), &stood(json!("line-3"))),
            "up again since"
        );
    }
}
