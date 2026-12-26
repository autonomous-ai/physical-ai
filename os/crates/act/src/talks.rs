//! How a talk ends (contract 0.115). The talker words it and the voice says it, under asks of the
//! talker's own, so no part tells the end of the talk its asker knows. `pai-act` does: at once when
//! it wasn't said, else once every ask that carried its words has ended.
//!
//! - `mind/moment`'s answer names the first of those asks, and `mind/decision` all of them. A talk
//!   whose answer didn't come is found by the decision, which names it as its cause.
//! - The bus and the talker's answer come by different ways, in either order: what is heard while a
//!   talk is being worded is kept until its answer is here.
//! - A talk ends by its own asks alone. How another one went says nothing of it: a sentence dropped
//!   behind a long answer ends while that answer is still being said.
//! - A voice or a talker that began again tells no more of what the one before it had. Which one a
//!   message is from is in its header (`boot`), so what the last one left open ends as not known.
use crate::Ended;
use pai_msgs::{Actor, MindDecision, RobotOutcome, Went};

/// Why a talk ended, when the part that could tell is gone.
const NOT_KNOWN: &str = "not_known";

/// What the talker's answer said of a talk's words.
pub(crate) enum Words {
    /// The voice has them, or may have: the ask of the first.
    Asked(String),
    /// Whether there are any isn't known: no answer came.
    Unknown,
    /// None are to come.
    None,
}

/// A talk whose words the voice has, or may have.
struct Open {
    talk: Ended,
    /// The first ask of its words, when the talker named it.
    say: Option<String>,
    /// When the talker answered.
    answered_us: u64,
}

/// One decision: what it was about, the asks of the voice it names, or why it has none.
struct Says {
    of: String,
    asks: Vec<String>,
    quiet: Option<String>,
    heard_us: u64,
}

impl Says {
    fn is_of(&self, open: &Open) -> bool {
        match &open.say {
            Some(say) => self.asks.contains(say),
            None => self.of == open.talk.ask,
        }
    }
}

/// A part that is asked, as its messages last named it.
#[derive(Default)]
struct Part {
    boot: Option<String>,
    /// When another one was first heard in its place.
    began_us: Option<u64>,
}

impl Part {
    fn heard(&mut self, boot: &str, now_us: u64) {
        let before = self.boot.replace(boot.to_owned());
        if before.is_some_and(|before| before != boot) {
            self.began_us = Some(now_us);
        }
    }

    /// Whether what was asked by `asked_us` was asked of the one before.
    fn lost(&self, asked_us: u64) -> bool {
        self.began_us.is_some_and(|began_us| asked_us < began_us)
    }
}

/// The talks not over yet, in the order the talker answered.
#[derive(Default)]
pub(crate) struct Talks {
    /// How many the talker is wording now.
    wording: usize,
    open: Vec<Open>,
    /// Each decision's asks of the voice, heard while a talk isn't over.
    says: Vec<Says>,
    /// The voice's ends, heard while a talk isn't over.
    ends: Vec<RobotOutcome>,
    voice: Part,
    talker: Part,
}

impl Talks {
    /// A talk goes to the talker.
    pub fn asked(&mut self) {
        self.wording += 1;
    }

    /// The talker answered one, or didn't.
    pub fn answered(&mut self, talk: Ended, words: Words, now_us: u64) {
        self.wording = self.wording.saturating_sub(1);
        let say = match words {
            Words::Asked(say) => Some(Some(say)),
            Words::Unknown => Some(None),
            Words::None => None,
        };
        self.open.extend(say.map(|say| Open {
            talk,
            say,
            answered_us: now_us,
        }));
        self.let_go();
    }

    /// `mind/decision`, said under `boot`.
    pub fn decided(&mut self, boot: &str, decision: MindDecision, now_us: u64) {
        self.talker.heard(boot, now_us);
        if !self.idle() {
            self.says.push(Says {
                of: decision.cause_id,
                asks: decision.says,
                quiet: decision.quiet,
                heard_us: now_us,
            });
        }
    }

    /// `voice/now`, said under `boot`. A voice says it before it takes its first ask.
    pub fn voice(&mut self, boot: &str, now_us: u64) {
        self.voice.heard(boot, now_us);
    }

    /// `robot/outcome`.
    pub fn ended(&mut self, outcome: &RobotOutcome) {
        if !self.idle() && outcome.who == Actor::Voice {
            self.ends.push(outcome.clone());
        }
    }

    /// The ends of the talks over by now.
    pub fn over(&mut self, now_us: u64) -> Vec<RobotOutcome> {
        let ends: Vec<_> = (self.open.iter())
            .map(|open| self.end_of(open, now_us))
            .collect();
        let mut on = ends.iter().map(Option::is_none);
        self.open.retain(|_| on.next().unwrap_or(true));
        self.let_go();
        ends.into_iter().flatten().collect()
    }

    /// Its end, once each ask that carried its words has one: done when each was. Else as the first
    /// that wasn't, and cut when words before it were said.
    fn end_of(&self, open: &Open, now_us: u64) -> Option<RobotOutcome> {
        let asks = match self.asks_of(open)? {
            Ok(asks) => asks,
            Err((went, why)) => return Some(open.talk.clone().outcome(went, why, now_us)),
        };
        let ends = (asks.into_iter())
            .map(|(ask, asked_us)| {
                let told = self.ends.iter().find(|end| end.ask == ask).cloned();
                // Only the voice that had it could tell its end.
                let lost = || open.talk.clone().outcome(Went::Failed, NOT_KNOWN, now_us);
                told.or_else(|| self.voice.lost(asked_us).then(lost))
            })
            .collect::<Option<Vec<_>>>()?;
        let undone = ends.iter().position(|end| end.outcome != Went::Did);
        let last = undone.unwrap_or(ends.len() - 1);
        let mut end = open.talk.clone().said_of(&ends[last]);
        let unheard = end.outcome == Went::Dropped || end.why.as_deref() == Some(NOT_KNOWN);
        if last > 0 && unheard {
            end.outcome = Went::Cut;
        }
        let said = &ends[..=last];
        end.took_ms = said.iter().map(|end| end.took_ms).sum();
        end.heard = said.iter().filter_map(|end| end.heard).reduce(|a, b| a + b);
        Some(end)
    }

    /// The asks that carried its words and by when each was asked: the first before the talker
    /// answered, the others before it decided; or how it ended without any. None while the talker has
    /// yet to name them; one that is gone names no more than the first.
    #[allow(clippy::type_complexity)]
    fn asks_of<'a>(
        &'a self,
        open: &'a Open,
    ) -> Option<Result<Vec<(&'a str, u64)>, (Went, &'a str)>> {
        let first = (open.say.as_deref()).map(|say| (say, open.answered_us));
        let Some(says) = self.says.iter().find(|says| says.is_of(open)) else {
            let gone = self.talker.lost(open.answered_us);
            return gone.then(|| match first {
                Some(first) => Ok(vec![first]),
                None => Err((Went::Failed, NOT_KNOWN)),
            });
        };
        if says.asks.is_empty() {
            let why = says.quiet.as_deref().unwrap_or(crate::NOT_SAID);
            return Some(Err((Went::Dropped, why)));
        }
        let asks = says.asks.iter().map(|ask| match first {
            Some(first) if first.0 == ask => first,
            _ => (ask.as_str(), says.heard_us),
        });
        Some(Ok(asks.collect()))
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
        talks.answered(talk(id), Words::Asked(say.into()), 1);
    }

    #[test]
    fn a_talk_is_over_when_every_ask_of_its_words_is() {
        let mut talks = Talks::default();
        worded(&mut talks, "68-0", "d-4-s1");
        talks.ended(&end("d-4-s1", "did", None, None));
        assert!(talks.over(9).is_empty(), "more may follow the first words");
        talks.decided("m1", decision(&["d-4-s1", "d-4-s2"]), 1);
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
        talks.decided("m1", decision(&["d-4-s1"]), 1);
        talks.ended(&end("d-4-s1", "cut", Some("stop"), Some("person")));
        assert!(talks.over(9).is_empty());
        talks.answered(talk("68-0"), Words::Asked("d-4-s1".into()), 1);
        let over = talks.over(9);
        assert_eq!(over[0].outcome, Went::Cut);
        assert_eq!(over[0].why.as_deref(), Some("stop"));
        assert_eq!(over[0].by.as_deref(), Some("person"));
    }

    #[test]
    fn a_talk_whose_rest_never_began_was_cut_and_not_dropped() {
        let mut talks = Talks::default();
        worded(&mut talks, "68-0", "d-4-s1");
        talks.decided("m1", decision(&["d-4-s1", "d-4-s2"]), 1);
        talks.ended(&end("d-4-s1", "did", None, None));
        talks.ended(&end("d-4-s2", "dropped", Some("superseded"), None));
        let over = talks.over(9);
        assert_eq!(over[0].outcome, Went::Cut);
        assert_eq!(over[0].why.as_deref(), Some("superseded"));
        // None of it said: as the voice says.
        worded(&mut talks, "68-1", "d-4-s1");
        talks.decided("m1", decision(&["d-4-s1"]), 1);
        talks.ended(&end("d-4-s1", "dropped", Some("superseded"), None));
        assert_eq!(talks.over(9)[0].outcome, Went::Dropped);
    }

    #[test]
    fn a_talk_with_no_answer_or_left_unsaid_keeps_nothing() {
        let mut talks = Talks::default();
        talks.asked();
        talks.ended(&end("d-3-s1", "did", None, None));
        talks.answered(talk("68-0"), Words::None, 1);
        assert!(talks.over(9).is_empty() && talks.ends.is_empty());
        talks.ended(&end("d-3-s1", "did", None, None));
        assert!(talks.ends.is_empty(), "nobody waits for it");
    }

    fn went(end: &RobotOutcome) -> (&str, Went, Option<&str>) {
        (end.ask.as_str(), end.outcome, end.why.as_deref())
    }

    /// A long answer, and behind it a sentence of the thinking's that is dropped unsaid (the lamp,
    /// 26 December: the answer was told lost while it was said, and so said twice).
    #[test]
    fn a_sentence_dropped_behind_a_long_answer_ends_nothing_but_itself() {
        let mut talks = Talks::default();
        talks.voice("v1", 0);
        worded(&mut talks, "answer", "d-4-s1");
        talks.decided("m1", decision(&["d-4-s1", "d-4-s2"]), 2);
        worded(&mut talks, "thought", "d-5-s1");
        talks.decided("m1", decision(&["d-5-s1"]), 3);
        talks.ended(&end("d-5-s1", "dropped", Some("expired"), None));
        let over = talks.over(9);
        let dropped = ("thought", Went::Dropped, Some("expired"));
        assert_eq!(over.iter().map(went).collect::<Vec<_>>(), [dropped]);
        talks.ended(&end("d-4-s1", "did", None, None));
        assert!(talks.over(9).is_empty(), "the rest is still being said");
        talks.ended(&end("d-4-s2", "did", None, None));
        let over = talks.over(9);
        assert_eq!(
            over.iter().map(went).collect::<Vec<_>>(),
            [("answer", Went::Did, None)]
        );
        assert!(talks.idle());
    }

    /// Nor does one that was said: the voice's order proves nothing.
    #[test]
    fn a_talk_ends_by_its_own_asks_however_the_next_one_went() {
        for how in ["did", "cut", "failed", "dropped"] {
            let mut talks = Talks::default();
            worded(&mut talks, "68-0", "d-4-s1");
            worded(&mut talks, "69-0", "d-5-s1");
            talks.decided("m1", decision(&["d-5-s1"]), 2);
            talks.ended(&end("d-5-s1", how, (how != "did").then_some("stop"), None));
            let over = talks.over(9);
            assert_eq!((over.len(), over[0].ask.as_str()), (1, "69-0"), "{how}");
            // The talker names a talk's asks once all of it is written.
            talks.ended(&end("d-4-s1", "did", None, None));
            assert!(talks.over(9).is_empty(), "{how}: more of it may follow");
            talks.decided("m1", decision(&["d-4-s1"]), 3);
            assert_eq!(talks.over(9)[0].outcome, Went::Did, "{how}");
        }
    }

    /// A voice that began again tells no end of what the last one had; what it was asked itself it
    /// does tell.
    #[test]
    fn what_a_voice_that_is_gone_had_is_not_known() {
        let mut talks = Talks::default();
        talks.voice("v1", 0);
        for (id, say) in [("none", "d-4-s1"), ("half", "d-5-s1"), ("whole", "d-6-s1")] {
            worded(&mut talks, id, say);
        }
        talks.decided("m1", decision(&["d-4-s1"]), 2);
        talks.decided("m1", decision(&["d-5-s1", "d-5-s2"]), 2);
        talks.decided("m1", decision(&["d-6-s1"]), 2);
        talks.ended(&end("d-5-s1", "did", None, None));
        talks.ended(&end("d-6-s1", "did", None, None));
        assert_eq!(talks.over(3).len(), 1, "the whole one");
        talks.voice("v1", 4);
        assert!(talks.over(4).is_empty(), "the same voice");
        talks.voice("v2", 5);
        talks.asked();
        talks.answered(talk("new"), Words::Asked("d-7-s1".into()), 6);
        talks.decided("m1", decision(&["d-7-s1"]), 6);
        let over = talks.over(7);
        let lost = [
            ("none", Went::Failed, Some("not_known")),
            ("half", Went::Cut, Some("not_known")),
        ];
        assert_eq!(over.iter().map(went).collect::<Vec<_>>(), lost);
        assert!(talks.over(8).is_empty(), "the new voice has the new one");
        talks.ended(&end("d-7-s1", "did", None, None));
        assert_eq!(went(&talks.over(9)[0]), ("new", Went::Did, None));
    }

    /// Its first words went with the old voice, the rest to the new one: what is known of it is told
    /// once all of it is.
    #[test]
    fn a_talk_said_by_two_voices_is_over_when_both_parts_are() {
        let mut talks = Talks::default();
        talks.voice("v1", 0);
        worded(&mut talks, "68-0", "d-4-s1");
        talks.ended(&end("d-4-s1", "did", None, None));
        talks.voice("v2", 5);
        assert!(
            talks.over(5).is_empty(),
            "the talker has yet to name the rest"
        );
        talks.decided("m1", decision(&["d-4-s1", "d-4-s2"]), 6);
        assert!(talks.over(6).is_empty(), "the new voice says it");
        talks.ended(&end("d-4-s2", "did", None, None));
        assert_eq!(went(&talks.over(9)[0]), ("68-0", Went::Did, None));
    }

    /// A talker that began again names no more asks of the last one's: its talks end as their first
    /// words do, once those have.
    #[test]
    fn a_talk_whose_talker_is_gone_ends_as_its_first_words_do() {
        let mut talks = Talks::default();
        talks.decided("m1", decision(&["d-1-s1"]), 0);
        worded(&mut talks, "68-0", "d-4-s1");
        talks.decided("m1", decision(&["d-5-s1"]), 2);
        assert!(talks.over(2).is_empty(), "the same talker");
        talks.decided("m2", decision(&[]), 3);
        assert!(talks.over(3).is_empty(), "they are being said");
        talks.ended(&end("d-4-s1", "did", None, None));
        assert_eq!(went(&talks.over(9)[0]), ("68-0", Went::Did, None));
        assert!(talks.idle());
    }

    /// No answer came in time, so whether it was said wasn't known, and nobody told its end. The
    /// decision names the talk it is about.
    #[test]
    fn a_talk_with_no_answer_ends_as_its_decision_says() {
        let unsaid: MindDecision = serde_json::from_value(serde_json::json!({"id": "d-4",
            "cause": "moment", "cause_id": "68-0", "said": false, "quiet": "late"}))
        .unwrap();
        for (decided, why) in [(decision(&["d-4-s1"]), None), (unsaid, Some("late"))] {
            let mut talks = Talks::default();
            talks.asked();
            talks.answered(talk("68-0"), Words::Unknown, 1);
            talks.decided("m1", decided, 2);
            if why.is_none() {
                assert!(talks.over(2).is_empty(), "it is being said");
                talks.ended(&end("d-4-s1", "did", None, None));
            }
            let how = [Went::Did, Went::Dropped][usize::from(why.is_some())];
            assert_eq!(went(&talks.over(3)[0]), ("68-0", how, why));
        }
        // Its talker is gone: nobody will ever say.
        let mut talks = Talks::default();
        talks.decided("m1", decision(&[]), 0);
        talks.asked();
        talks.answered(talk("69-0"), Words::Unknown, 1);
        assert!(talks.over(1).is_empty());
        talks.decided("m2", decision(&[]), 2);
        let lost = ("69-0", Went::Failed, Some("not_known"));
        assert_eq!(went(&talks.over(3)[0]), lost);
    }
}
