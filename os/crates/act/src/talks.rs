//! How a talk ends (contract 0.115). The talker words it and the voice says it, under asks of the
//! talker's own, so no part tells the end of the talk its asker knows. `pai-act` does: at once when
//! it wasn't said, else once every ask that carried its words has ended.
//!
//! - `mind/moment`'s answer names the first of those asks, and `mind/decision` all of them.
//! - The bus and the talker's answer come by different ways, in either order: what is heard while a
//!   talk is being worded is kept until its answer is here.
use crate::Ended;
use pai_msgs::{Actor, MindDecision, RobotOutcome, Went};

/// A talk whose words the voice has.
struct Open {
    talk: Ended,
    /// The first ask of its words.
    say: String,
}

/// The talks not over yet, in the order the talker answered.
#[derive(Default)]
pub(crate) struct Talks {
    /// How many the talker is wording now.
    wording: usize,
    open: Vec<Open>,
    /// Each decision's asks of the voice, heard while a talk isn't over.
    says: Vec<Vec<String>>,
    /// The voice's ends, heard while a talk isn't over.
    ends: Vec<RobotOutcome>,
}

impl Talks {
    /// A talk goes to the talker.
    pub fn asked(&mut self) {
        self.wording += 1;
    }

    /// The talker answered one, or didn't: `say` is the ask of its first words, when the voice has
    /// them or may have.
    pub fn answered(&mut self, talk: Ended, say: Option<String>) {
        self.wording = self.wording.saturating_sub(1);
        if let Some(say) = say {
            self.open.push(Open { talk, say });
        }
        self.let_go();
    }

    /// `mind/decision`.
    pub fn decided(&mut self, decision: MindDecision) {
        if !self.idle() && !decision.says.is_empty() {
            self.says.push(decision.says);
        }
    }

    /// `robot/outcome`.
    pub fn ended(&mut self, outcome: &RobotOutcome) {
        if !self.idle() && outcome.who == Actor::Voice {
            self.ends.push(outcome.clone());
        }
    }

    /// The ends of the talks over by now. The voice says one after the other, so one before a talk
    /// that is over has ended too, though not all of it was heard ([`Self::end_so_far`]).
    pub fn over(&mut self, now_us: u64) -> Vec<RobotOutcome> {
        let ends: Vec<Option<RobotOutcome>> =
            self.open.iter().map(|open| self.end_of(open)).collect();
        let Some(last) = ends.iter().rposition(Option::is_some) else {
            return Vec::new();
        };
        let over = (self.open.iter().zip(ends).take(last + 1))
            .map(|(open, end)| end.unwrap_or_else(|| self.end_so_far(open, now_us)))
            .collect();
        self.open.drain(..=last);
        self.let_go();
        over
    }

    /// Its end, once each ask that carried its words has one: done when each was. Else as the first
    /// that wasn't, and cut when words before it were said.
    fn end_of(&self, open: &Open) -> Option<RobotOutcome> {
        let says = self.says.iter().find(|says| says.contains(&open.say))?;
        let ends: Vec<&RobotOutcome> = says
            .iter()
            .map(|say| self.ends.iter().find(|end| end.ask == *say))
            .collect::<Option<_>>()?;
        let undone = ends.iter().position(|end| end.outcome != Went::Did);
        let mut end = open.talk.clone().said_of(match undone {
            Some(at) => ends[at],
            None => ends.last()?,
        });
        if undone.is_some_and(|at| at > 0) && end.outcome == Went::Dropped {
            end.outcome = Went::Cut;
        }
        let said = &ends[..=undone.unwrap_or(ends.len() - 1)];
        end.took_ms = said.iter().map(|end| end.took_ms).sum();
        end.heard = said.iter().filter_map(|end| end.heard).reduce(|a, b| a + b);
        Some(end)
    }

    /// The end of a talk that is over with an end or its decision not heard: as its first words
    /// ended. When those were said and more is known to follow, how that went isn't known; with
    /// nothing heard of the first either, none of it is.
    fn end_so_far(&self, open: &Open, now_us: u64) -> RobotOutcome {
        let Some(first) = self.ends.iter().find(|end| end.ask == open.say) else {
            return open.talk.clone().outcome(Went::Failed, "not_known", now_us);
        };
        let more = (self.says.iter())
            .any(|says| says.contains(&open.say) && says.iter().any(|say| *say != open.say));
        let mut end = open.talk.clone().said_of(first);
        if more && end.outcome == Went::Did {
            end.outcome = Went::Cut;
            end.why = Some("not_known".to_owned());
        }
        end
    }

    fn idle(&self) -> bool {
        self.wording == 0 && self.open.is_empty()
    }

    /// With no talk left, nothing heard is anyone's.
    fn let_go(&mut self) {
        if self.idle() {
            self.says.clear();
            self.ends.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talk(id: &str) -> Ended {
        Ended {
            ask: id.into(),
            cause: Some("68".into()),
            who: Actor::Voice,
            what: "talk".into(),
        }
    }

    fn decision(says: &[&str]) -> MindDecision {
        serde_json::from_value(serde_json::json!({"id": "d-4", "cause": "moment",
            "cause_id": "68-0", "said": true, "says": says}))
        .unwrap()
    }

    fn end(ask: &str, went: &str, why: Option<&str>, by: Option<&str>) -> RobotOutcome {
        serde_json::from_value(
            serde_json::json!({"ask": ask, "cause": "d-4", "who": "voice",
            "what": "say.mind", "outcome": went, "why": why, "by": by, "at_us": 5,
            "took_ms": 1_200}),
        )
        .unwrap()
    }

    fn worded(talks: &mut Talks, id: &str, say: &str) {
        talks.asked();
        talks.answered(talk(id), Some(say.into()));
    }

    #[test]
    fn a_talk_is_over_when_every_ask_of_its_words_is() {
        let mut talks = Talks::default();
        worded(&mut talks, "68-0", "d-4-s1");
        talks.ended(&end("d-4-s1", "did", None, None));
        assert!(talks.over(9).is_empty(), "more may follow the first words");
        talks.decided(decision(&["d-4-s1", "d-4-s2"]));
        assert!(talks.over(9).is_empty(), "the rest is still being said");
        talks.ended(&end("d-4-s2", "did", None, None));
        let over = talks.over(9);
        assert_eq!((over.len(), over[0].outcome), (1, Went::Did));
        assert_eq!(
            (over[0].ask.as_str(), over[0].what.as_str()),
            ("68-0", "talk")
        );
        assert_eq!(over[0].cause.as_deref(), Some("68"));
        assert_eq!((over[0].took_ms, over[0].at_us), (2_400, 5));
        assert!(talks.over(9).is_empty(), "once");
        assert!(talks.says.is_empty() && talks.ends.is_empty());
    }

    /// The decision and the voice's end come over the bus, the talker's answer by its own way.
    #[test]
    fn what_came_before_the_talkers_answer_counts() {
        let mut talks = Talks::default();
        talks.asked();
        talks.decided(decision(&["d-4-s1"]));
        talks.ended(&end("d-4-s1", "cut", Some("stop"), Some("person")));
        assert!(talks.over(9).is_empty());
        talks.answered(talk("68-0"), Some("d-4-s1".into()));
        let over = talks.over(9);
        assert_eq!(over[0].outcome, Went::Cut);
        assert_eq!(over[0].why.as_deref(), Some("stop"));
        assert_eq!(over[0].by.as_deref(), Some("person"));
    }

    #[test]
    fn a_talk_whose_rest_never_began_was_cut_and_not_dropped() {
        let mut talks = Talks::default();
        worded(&mut talks, "68-0", "d-4-s1");
        talks.decided(decision(&["d-4-s1", "d-4-s2"]));
        talks.ended(&end("d-4-s1", "did", None, None));
        talks.ended(&end("d-4-s2", "dropped", Some("superseded"), None));
        let over = talks.over(9);
        assert_eq!(over[0].outcome, Went::Cut);
        assert_eq!(over[0].why.as_deref(), Some("superseded"));
        // None of it said: as the voice says.
        worded(&mut talks, "68-1", "d-4-s1");
        talks.decided(decision(&["d-4-s1"]));
        talks.ended(&end("d-4-s1", "dropped", Some("superseded"), None));
        assert_eq!(talks.over(9)[0].outcome, Went::Dropped);
    }

    #[test]
    fn a_talk_with_no_answer_or_left_unsaid_keeps_nothing() {
        let mut talks = Talks::default();
        talks.asked();
        talks.ended(&end("d-3-s1", "did", None, None));
        talks.answered(talk("68-0"), None);
        assert!(talks.over(9).is_empty() && talks.ends.is_empty());
        talks.ended(&end("d-3-s1", "did", None, None));
        assert!(talks.ends.is_empty(), "nobody waits for it");
    }

    /// A voice that started again tells no end of what it was saying.
    #[test]
    fn a_talk_the_voice_never_ended_is_not_known_once_the_next_is_over() {
        let mut talks = Talks::default();
        worded(&mut talks, "68-0", "d-4-s1");
        worded(&mut talks, "69-0", "d-5-s1");
        talks.decided(decision(&["d-5-s1"]));
        talks.ended(&end("d-5-s1", "did", None, None));
        let over = talks.over(9);
        let told = |at: usize| (over[at].ask.as_str(), over[at].outcome);
        assert_eq!(over.len(), 2);
        assert_eq!(told(0), ("68-0", Went::Failed));
        assert_eq!(over[0].why.as_deref(), Some("not_known"));
        assert_eq!(told(1), ("69-0", Went::Did));
        assert!(talks.idle());
    }

    /// The next talk is over first: the talker names a talk's asks once all of it is written.
    #[test]
    fn a_talk_heard_before_its_decision_ends_as_its_first_words_did() {
        let mut talks = Talks::default();
        worded(&mut talks, "68-0", "d-4-s1");
        worded(&mut talks, "69-0", "d-5-s1");
        worded(&mut talks, "70-0", "d-6-s1");
        talks.ended(&end("d-4-s1", "did", None, None));
        talks.decided(decision(&["d-5-s1", "d-5-s2"]));
        talks.ended(&end("d-5-s1", "did", None, None));
        talks.decided(decision(&["d-6-s1"]));
        talks.ended(&end("d-6-s1", "did", None, None));
        let over = talks.over(9);
        let went: Vec<_> = over
            .iter()
            .map(|end| (end.outcome, end.why.as_deref()))
            .collect();
        assert_eq!(
            went,
            [
                (Went::Did, None),
                (Went::Cut, Some("not_known")),
                (Went::Did, None)
            ]
        );
    }
}
