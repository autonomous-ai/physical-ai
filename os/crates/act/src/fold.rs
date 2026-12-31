//! A lamp nobody can think for folds once nobody is there (contract 0.119).
//!
//! The mind chooses how the lamp stands. While it can't think (`world/state`'s `signals.mind` says so, also
//! of one that is gone), nobody would ever ask a standing lamp down. So `pai-act`
//! asks `fold` in its place: a rule, kept because nobody is left to choose. A stream whose last ask
//! wasn't answered (`unanswered`) goes on asking, and chooses with the next answer: it is left to.
//! Only with nobody there. Never against a person
//! who had it stand. Once for each time the lamp stood up, and again once something else has had
//! or held the head since. No time is counted here.

use pai_msgs::{
    ActFrom, ActNow, ActRequest, ActionKind, MindState, Opening, SelfPosture, Stand, StepAction,
};
use serde::Deserialize;
use serde_json::Value;

/// The move, one of the body's own (`pai_msgs::BodyMoveRequest::FOLD`).
const FOLD: &str = pai_msgs::BodyMoveRequest::FOLD;

/// What the fold was asked for.
#[derive(Debug, Default)]
pub struct Folds {
    /// The fold asked last, by its id, until the lamp has been down since.
    asked: Option<String>,
}

/// Why nobody can choose, by a fresh `world/state`; none while the mind can, while it is still asking
/// its model, and while the world hasn't heard from it yet and so doesn't say.
pub fn why(world: &Value) -> Option<String> {
    serde_json::from_value::<MindState>(world.get("signals")?.get("mind")?.clone())
        .ok()?
        .why
        .filter(|why| why != MindState::UNANSWERED)
}

/// How the lamp stands and since when, by `world/state`'s `self.posture`; none when it doesn't say.
pub fn stands(world: &Value) -> Option<(Stand, u64)> {
    let posture = SelfPosture::deserialize(world.get("self")?.get("posture")?).ok()?;
    Some((posture.stand, posture.since_us))
}

/// The fold, as the lamp's own, at the lowest rank there is. Its cause is the rule's name and why
/// the mind couldn't think, so its turn and its end both say what it was for.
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
        withheld: None,
        forgot_us: None,
        drawn: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
    }
}

/// Whether nobody is there by `world/state`'s own word: `here` says so, and nobody is heard talking
/// either, as no mind may be there to settle whom that was for. With the camera shut the world has no
/// `here`: then nobody knows, and nothing is asked.
pub fn nobody(world: &Value) -> bool {
    world["here"]["someone"] == false && crate::opening::from_world(world) == Some(Opening::Away)
}

impl Folds {
    /// Whether `id` is the fold asked last.
    pub fn is(&self, id: &str) -> bool {
        self.asked.as_deref() == Some(id)
    }

    /// Something else has the head, or holds it: a fold that it ended, or kept from beginning, is
    /// asked again after it.
    pub fn over(&mut self) {
        self.asked = None;
    }

    /// Whether to ask the fold of a lamp nobody can think for, with the head free: `stand` is how
    /// it stands, none when nobody says it and then nothing is asked, `nobody` whether
    /// nobody is there, and `act` is `act/now`.
    pub fn due(&mut self, stand: Option<Stand>, nobody: bool, act: &ActNow) -> bool {
        if stand == Some(Stand::Folded) {
            self.asked = None;
        }
        let up = matches!(stand, Some(Stand::Standing | Stand::Rising));
        let theirs = stand == Some(Stand::Standing)
            && act
                .why_so("standing")
                .is_some_and(|last| last.asked_by.is_some());
        up && nobody && !theirs && self.asked.is_none()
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

    /// `world/state` as `pai-world` says it, by its own type: were the mind's place in it to move,
    /// this wouldn't compile, or the fold wouldn't be asked.
    fn said(why: Option<&str>) -> Value {
        let state: pai_msgs::WorldState = serde_json::from_value(json!({
            "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
            "talking_to": "unknown", "voices_recent": 0, "conversation_open": false,
            "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
            "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1,
        }))
        .unwrap();
        let mind = MindState {
            thinking: why.is_none(),
            why: why.map(str::to_owned),
            ..MindState::gone(2)
        };
        let view = pai_msgs::WorldView {
            signals: Some(pai_msgs::WorldSignals {
                mind: Some(mind),
                ..Default::default()
            }),
            ..pai_msgs::WorldView::from_state(state)
        };
        view.check().unwrap();
        serde_json::to_value(view).unwrap()
    }

    /// The internet is cut with someone there: the lamp stays up, and is asked down once they
    /// leave; once for that stand, and again for the next.
    #[test]
    fn a_lamp_nobody_can_think_for_is_asked_down_once_nobody_is_there() {
        let act = ActNow::default();
        let mut folds = Folds::default();
        let up = Some(Stand::Standing);
        assert!(!folds.due(up, false, &act), "someone is there");
        assert!(folds.due(up, true, &act));
        let fold = ask(&why(&said(Some("offline"))).unwrap(), S);
        assert_eq!(fold.check(), Ok(()));
        assert_eq!(fold.cause.as_deref(), Some("nobody-can-choose-offline"));
        folds.went(&fold.id);
        assert!(folds.is(&fold.id) && !folds.due(up, true, &act));
        assert!(!folds.due(Some(Stand::Folding), true, &act));
        assert!(!folds.due(up, true, &act), "the same stand, lower");
        assert!(!folds.due(Some(Stand::Folded), true, &act));
        assert!(folds.due(up, true, &act));
        // A stop, or another's move, came between: asked again after it.
        folds.over();
        assert!(folds.due(up, true, &act));
    }

    /// A mind that thinks chooses for itself. One gone is as one that can't; one the world hasn't heard
    /// from yet isn't known to be either.
    #[test]
    fn a_stream_that_thinks_is_left_to_choose_and_one_gone_is_not_waited_for() {
        let act = ActNow::default();
        let mut folds = Folds::default();
        assert_eq!(why(&said(None)), None);
        assert_eq!(why(&said(Some("unanswered"))), None, "it asks again");
        for gone in ["gone", "asleep", "offline", "no_model", "no_world"] {
            assert_eq!(why(&said(Some(gone))).as_deref(), Some(gone));
        }
        assert_eq!(why(&json!({"people_in_view": 0})), None, "not known yet");
        // How it stands isn't known: nothing is asked.
        assert!(!folds.due(None, true, &act));
        let world = |here: Value| json!({"here": here, "people_in_view": 0});
        assert!(nobody(&world(json!({"someone": false}))));
        assert!(!nobody(&world(json!({"someone": true}))));
        assert!(!nobody(&json!({})), "a world that doesn't know");
        assert!(!nobody(&json!({"people_in_view": 0})), "the camera is shut");
        let mut heard = world(json!({"someone": false}));
        heard["someone_talking"] = json!(true);
        assert!(!nobody(&heard), "somebody unseen is talking");
    }

    /// Read from what `pai-world` itself makes of the body's word, by its own type.
    #[test]
    fn how_it_stands_is_the_worlds_word() {
        let posture = SelfPosture {
            stand: Stand::Standing,
            share: 100,
            since_us: 7,
            asked: None,
            by_hand: false,
            waits_for_hand: false,
        };
        let world = json!({"self": {"posture": posture}});
        assert_eq!(stands(&world), Some((Stand::Standing, 7)));
        for silent in [
            json!({}),
            json!({"self": {}}),
            json!({"self": {"posture": null}}),
        ] {
            assert_eq!(stands(&silent), None);
        }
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
        assert!(!folds.due(up, true, &stood(json!("line-3"))));
        assert!(folds.due(up, true, &stood(json!(null))), "its own idea");
    }
}
