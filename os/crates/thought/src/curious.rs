//! Which of its remarks are about one thing. `pai-mind` judges for each wish to speak which earlier remark it is
//! about, and whether anybody took that one up, and says both on `mind/decision` (contract 0.457). By them the wishes
//! of one curiosity hang together: `os/docs/curiosity.md`. The model isn't told of it yet.
use pai_msgs::{MindCause, MindDecision};
use std::collections::VecDeque;

/// Its last remarks: each voice ask that carried one, and the wish it came from.
#[derive(Default)]
pub struct Remarks(VecDeque<(String, String)>);

/// A wish that is about an earlier one of its own.
#[derive(Debug, PartialEq, Eq)]
pub struct Again {
    pub wish: String,
    /// The earlier wish, by its id; the ask of the voice where it was no wish of this start's.
    pub earlier: String,
    pub taken_up: Option<bool>,
    pub said: bool,
}

impl Remarks {
    /// As many as a day's hour has, at the most talkative it was seen.
    const KEPT: usize = 64;

    /// Takes a decision on a wish; what it is about, where that was judged.
    pub fn decided(&mut self, decision: &MindDecision) -> Option<Again> {
        if decision.cause != MindCause::Moment {
            return None;
        }
        let again = decision.about.as_ref().map(|about| {
            let earlier = self.0.iter().find(|(ask, _)| ask == about);
            Again {
                wish: decision.cause_id.clone(),
                earlier: earlier.map_or(about, |(_, wish)| wish).clone(),
                taken_up: decision.taken_up,
                said: decision.said,
            }
        });
        let says = decision.says.iter();
        self.0
            .extend(says.map(|ask| (ask.clone(), decision.cause_id.clone())));
        while self.0.len() > Self::KEPT {
            self.0.pop_front();
        }
        again
    }
}

impl std::fmt::Display for Again {
    /// Ids alone, for the journal: whose words they were stays with them.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let became = match self.taken_up {
            Some(true) => "which was taken up",
            Some(false) => "which was left open",
            None => "and nobody knows what became of that",
        };
        let said = if self.said { "said" } else { "not said" };
        write!(
            out,
            "{} is about the same thing as {}, {became}: {said}",
            self.wish, self.earlier
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn decided(wish: &str, more: &serde_json::Value) -> MindDecision {
        let mut told =
            json!({"id": format!("d-{wish}"), "cause": "moment", "cause_id": wish, "said": false});
        (told.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
        let decision: MindDecision = serde_json::from_value(told).unwrap();
        decision.check().unwrap();
        decision
    }

    #[test]
    fn a_wish_finds_the_one_it_is_about() {
        let mut remarks = Remarks::default();
        let bag = json!({"said": true, "says": ["d-1-s1"]});
        assert_eq!(remarks.decided(&decided("s-1", &bag)), None);
        assert_eq!(remarks.decided(&decided("s-2", &json!({}))), None);
        let held = json!({"quiet": "asked_before", "about": "d-1-s1", "taken_up": false});
        let again = remarks.decided(&decided("s-3", &held)).unwrap();
        assert_eq!(
            again.to_string(),
            "s-3 is about the same thing as s-1, which was left open: not said"
        );
        // Of a start before this one: by the voice's ask.
        let old = json!({"about": "d-0-s1", "said": true, "says": ["d-4-s1"]});
        let again = remarks.decided(&decided("s-4", &old)).unwrap();
        assert_eq!((again.earlier.as_str(), again.taken_up), ("d-0-s1", None));
        // An answer to a line is no wish.
        let mut answer = decided("s-5", &json!({}));
        answer.cause = MindCause::Line;
        assert_eq!(remarks.decided(&answer), None);
    }
}
