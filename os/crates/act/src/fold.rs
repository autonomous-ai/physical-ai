//! A lamp nobody can think for folds once nobody is there (contract 0.119).
//!
//! The stream chooses how the lamp stands. While it can't think (`thought/now` says so, or has
//! gone stale: `pai-thought` is gone), nobody would ever ask a standing lamp down. So `pai-act`
//! asks `fold` in its place: a rule, kept because nobody is left to choose. Only with nobody
//! there: a lamp whose model failed once doesn't fold in front of someone. Never against a person
//! who had it stand. Once for each time the lamp stood up, and again once something else has had
//! or held the head since. No time is counted here.

use pai_msgs::{ActFrom, ActNow, ActRequest, ActionKind, Opening, Stand, StepAction, ThoughtNow};
use serde_json::Value;

/// The move, one of the body's own (`pai_msgs::BodyMoveRequest::FOLD`).
const FOLD: &str = pai_msgs::BodyMoveRequest::FOLD;

/// What the fold was asked for, and whether the stream can think.
#[derive(Debug, Default)]
pub struct Folds {
    /// The fold asked last, by its id, until the lamp has been down since.
    asked: Option<String>,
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
        work: None,
        piece: None,
    }
}

/// Whether nobody is there by `world/state`'s own word. Not known counts as nobody.
pub fn nobody(world: &Value) -> bool {
    crate::opening::from_world(world).is_none_or(|open| open == Opening::Away)
}

impl Folds {
    /// `thought/now`, read at `now_us`.
    pub fn thinks(&mut self, said: &ThoughtNow, now_us: u64) {
        self.thinks = Some((now_us, said.why.clone()));
    }

    /// Whether `id` is the fold asked last.
    pub fn is(&self, id: &str) -> bool {
        self.asked.as_deref() == Some(id)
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

    /// Whether to ask the fold of a lamp nobody can think for, with the head free: `stand` is the
    /// body's own word, `nobody` whether nobody is there, each none when nothing fresh says it, and
    /// `act` is `act/now`. With either unknown nothing is asked: `pai-world` starting again with the
    /// camera closed would fold the lamp in front of someone.
    pub fn due(&mut self, stand: Option<Stand>, nobody: Option<bool>, act: &ActNow) -> bool {
        if stand == Some(Stand::Folded) {
            self.asked = None;
        }
        let up = matches!(stand, Some(Stand::Standing | Stand::Rising));
        let theirs = stand == Some(Stand::Standing)
            && act
                .why_so("standing")
                .is_some_and(|last| last.asked_by.is_some());
        up && nobody == Some(true) && !theirs && self.asked.is_none()
    }

    /// The fold went out as `id`: not again for this stand, unless [`Folds::over`].
    pub fn went(&mut self, id: &str) {
        self.asked = Some(id.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;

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
        let up = Some(Stand::Standing);
        assert!(!folds.due(up, Some(false), &act), "someone is there");
        assert!(folds.due(up, Some(true), &act));
        let fold = ask(folds.why(S).unwrap(), S);
        assert_eq!(fold.check(), Ok(()));
        assert_eq!(fold.cause.as_deref(), Some("nobody-can-choose-unanswered"));
        folds.went(&fold.id);
        assert!(folds.is(&fold.id) && !folds.due(up, Some(true), &act));
        assert!(!folds.due(Some(Stand::Folding), Some(true), &act));
        assert!(!folds.due(up, Some(true), &act), "the same stand, lower");
        assert!(!folds.due(Some(Stand::Folded), Some(true), &act));
        assert!(folds.due(up, Some(true), &act));
        // A stop, or another's move, came between: asked again after it.
        folds.over();
        assert!(folds.due(up, Some(true), &act));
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
        // How it stands, or who is there, isn't known: nothing is asked.
        assert!(!folds.due(None, Some(true), &act));
        assert!(!folds.due(Some(Stand::Standing), None, &act));
        let world = |here: Value| json!({"here": here, "people_in_view": 0});
        assert!(nobody(&world(json!({"someone": false}))));
        assert!(!nobody(&world(json!({"someone": true}))));
        assert!(nobody(&json!({})), "a world that doesn't know");
    }

    /// Someone the eyes can't see had it stand: it stays up for them, however the arm settles.
    #[test]
    fn a_stand_a_person_asked_for_is_not_undone() {
        let stood = |asked_by: Value| -> ActNow {
            let none = json!({"now": null, "waiting": []});
            serde_json::from_value(json!({"head": none, "voice": none, "skills": none,
                "posture": {"id": "a-1", "from": "talk", "asked_by": asked_by, "cause": null,
                    "what": "stand", "since_us": 20}}))
            .unwrap()
        };
        let mut folds = Folds::default();
        let up = Some(Stand::Standing);
        assert!(!folds.due(up, Some(true), &stood(json!("line-3"))));
        assert!(
            folds.due(up, Some(true), &stood(json!(null))),
            "its own idea"
        );
    }
}
