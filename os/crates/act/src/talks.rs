//! How a talk ends (contract 0.115). The talker words it and the voice says it, under asks of the
//! talker's own, so no part tells the end of the talk its asker knows. `pai-act` does: at once when
//! it wasn't said, else once every ask that carried its words has ended.
//!
//! - `mind/moment`'s answer names the first of those asks, and `mind/decision` all of them. A talk
//!   whose answer didn't come is found by the decision, which names it as its cause.
//! - It has started once the voice says so of any of those asks: that is its first sound (0.228). Words the
//!   voice has may wait there and end unheard.
//! - A talk ends by its own asks alone. How another one went says nothing of it: a sentence dropped
//!   behind a long answer ends while that answer is still being said.
//! - Who has a talk, and who has the asks of its words, is on their lists (`act/holds/<part>`). An ask
//!   that is on none, and has no end, nobody has. So the lists are read first and what was told after:
//!   the mind's, then its decisions; the voice's, then its ends. Nothing is judged by a time.
use crate::Ended;
use pai_ipc::act_ends::{NOT_KNOWN, Where};
use pai_msgs::{ActProgress, ActSort, ActStatus, Actor, MindDecision, RobotOutcome, Went};
use std::collections::BTreeSet;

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
    /// The talker still has it, or nobody knows.
    worded: bool,
    /// Its first sound was told.
    heard: bool,
}

/// One decision: what it was about, the asks of the voice it names, or why it has none.
struct Says {
    of: String,
    asks: Vec<String>,
    quiet: Option<String>,
}

impl Says {
    fn is_of(&self, open: &Open) -> bool {
        match &open.say {
            Some(say) => self.asks.contains(say),
            None => self.of == open.talk.ask,
        }
    }
}

/// What carried a talk's words.
enum Carried<'a> {
    Asks(Vec<&'a str>),
    /// Nothing did, and how it ended so.
    Nothing(Went, &'a str),
}

/// The talks not over yet, in the order the talker answered.
#[derive(Default)]
pub(crate) struct Talks {
    /// How many the talker is wording now.
    wording: usize,
    open: Vec<Open>,
    /// Each decision's asks of the voice, heard while a talk isn't over.
    says: Vec<Says>,
    /// The voice's starts, each told as the first sound of an ask goes, while a talk isn't over.
    starts: Vec<ActProgress>,
    /// The voice's ends, heard while a talk isn't over.
    ends: Vec<RobotOutcome>,
    /// The asks no voice has.
    nobodys: BTreeSet<String>,
}

impl Talks {
    /// A talk goes to the talker.
    pub fn asked(&mut self) {
        self.wording += 1;
    }

    /// The talker answered one, or didn't.
    pub fn answered(&mut self, talk: Ended, words: Words) {
        self.wording = self.wording.saturating_sub(1);
        let say = match words {
            Words::Asked(say) => Some(Some(say)),
            Words::Unknown => Some(None),
            Words::None => None,
        };
        self.open.extend(say.map(|say| Open {
            talk,
            say,
            worded: true,
            heard: false,
        }));
        self.let_go();
    }

    /// Which talks the talker still has, by its list. Read before its decisions: one that is off the
    /// list has its decision told already, or has none.
    pub fn look_at_the_talkers(&mut self, has: impl Fn(&str) -> bool) {
        let says = &self.says;
        for open in &mut self.open {
            if says.iter().all(|says| !says.is_of(open)) {
                open.worded = has(&open.talk.ask);
            }
        }
    }

    /// `mind/decision`.
    pub fn decided(&mut self, decision: MindDecision) {
        if !self.idle() {
            self.says.push(Says {
                of: decision.cause_id,
                asks: decision.says,
                quiet: decision.quiet,
            });
        }
    }

    /// Where the asks of the talks' words stand, by the voices' lists. Read before its ends, for the same
    /// reason.
    pub fn look_at_the_voices(&mut self, find: impl Fn(&str) -> Where) {
        let mut asks = Vec::new();
        for open in &self.open {
            if let Some(Carried::Asks(its)) = self.carried(open) {
                asks.extend(its.into_iter().filter(|ask| self.end(ask).is_none()));
            }
        }
        let (mut nobodys, mut missed) = (BTreeSet::new(), Vec::new());
        for ask in asks {
            match find(ask) {
                Where::Nobody => {
                    nobodys.insert(ask.to_owned());
                }
                Where::Ended(end) => missed.extend(end.end()),
                Where::Held | Where::NoList | Where::Unreadable => {}
            }
        }
        self.nobodys = nobodys;
        self.ends.extend(missed);
    }

    /// `act/progress`'s ends.
    pub fn ended(&mut self, outcome: &RobotOutcome) {
        if !self.idle() && outcome.who == Actor::Voice {
            self.ends.push(outcome.clone());
        }
    }

    /// `act/progress`: one of the voice's asks started.
    pub fn started(&mut self, act: &ActProgress) {
        let its = act.status == ActStatus::Started && act.kind == ActSort::Speech;
        if its && !self.idle() {
            self.starts.push(act.clone());
        }
    }

    /// The talks whose first sound went since this was asked last, each as the voice told it of the ask
    /// that carried it.
    pub fn heard(&mut self) -> Vec<ActProgress> {
        let mut told = Vec::new();
        for at in 0..self.open.len() {
            let open = &self.open[at];
            let its = match self.carried(open) {
                _ if open.heard => continue,
                Some(Carried::Asks(asks)) => asks,
                Some(Carried::Nothing(..)) => continue,
                None => open.say.as_deref().into_iter().collect(),
            };
            let start = (self.starts.iter()).find(|act| its.contains(&act.id.as_str()));
            let Some(start) = start else {
                continue;
            };
            told.push(ActProgress::started(
                (&open.talk.ask, open.talk.cause.as_deref()),
                ActSort::Speech,
                open.talk.what.clone(),
                start.at_us,
                start.took_ms,
            ));
            self.open[at].heard = true;
        }
        told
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

    fn end(&self, ask: &str) -> Option<&RobotOutcome> {
        self.ends.iter().find(|end| end.ask == ask)
    }

    /// Its end, once each ask that carried its words has one: done when each was. Else as the first
    /// that wasn't, and cut when words before it were said.
    fn end_of(&self, open: &Open, now_us: u64) -> Option<RobotOutcome> {
        let as_ended = |went, why: &str| open.talk.clone().outcome(went, why, now_us);
        let asks = match self.carried(open)? {
            Carried::Asks(asks) => asks,
            Carried::Nothing(went, why) => return Some(as_ended(went, why)),
        };
        let ends = (asks.into_iter())
            .map(|ask| {
                let lost = || as_ended(Went::Failed, NOT_KNOWN);
                let told = self.end(ask).cloned();
                told.or_else(|| self.nobodys.contains(ask).then(lost))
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

    /// The asks that carried its words, or how it ended without any. None while the talker has yet to
    /// name them; one that is gone names no more than the first.
    fn carried<'a>(&'a self, open: &'a Open) -> Option<Carried<'a>> {
        let Some(says) = self.says.iter().find(|says| says.is_of(open)) else {
            return (!open.worded).then(|| match open.say.as_deref() {
                Some(first) => Carried::Asks(vec![first]),
                None => Carried::Nothing(Went::Failed, NOT_KNOWN),
            });
        };
        if says.asks.is_empty() {
            let why = says.quiet.as_deref().unwrap_or(crate::NOT_SAID);
            return Some(Carried::Nothing(Went::Dropped, why));
        }
        Some(Carried::Asks(
            says.asks.iter().map(String::as_str).collect(),
        ))
    }

    /// With none open nothing need be looked at.
    pub fn is_open(&self) -> bool {
        !self.open.is_empty()
    }

    fn idle(&self) -> bool {
        self.wording == 0 && self.open.is_empty()
    }

    /// With no talk left, nothing heard is anyone's.
    fn let_go(&mut self) {
        if self.idle() {
            self.says.clear();
            self.starts.clear();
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
        talks.answered(talk(id), Words::Asked(say.into()));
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

    fn first_sound(ask: &str) -> ActProgress {
        ActProgress::started((ask, Some("d-4")), ActSort::Speech, "say".into(), 7, 900)
    }

    /// Words the voice has may wait there: a talk starts with its first sound, once, whichever of its asks
    /// that is and whatever was read first, and one that ends unheard never started.
    #[test]
    fn a_talk_starts_as_its_first_sound_goes() {
        let mut talks = Talks::default();
        worded(&mut talks, "68-0", "d-4-s1");
        worded(&mut talks, "69-0", "d-5-s1");
        assert!(talks.heard().is_empty(), "the voice has the words, no more");
        talks.started(&first_sound("d-9-s1"));
        assert!(talks.heard().is_empty(), "another's");
        talks.started(&first_sound("d-4-s1"));
        let told = talks.heard();
        assert_eq!(told.len(), 1);
        assert_eq!(
            (told[0].id.as_str(), told[0].what.as_str()),
            ("68-0", "talk")
        );
        assert_eq!((told[0].at_us, told[0].took_ms), (7, 900));
        assert_eq!(told[0].cause.as_deref(), Some("68"));
        assert!(told[0].check().is_ok() && told[0].end().is_none());
        assert!(talks.heard().is_empty(), "once");
        // The other's words ran out of time in the voice's hands.
        talks.decided(decision(&["d-5-s1"]));
        talks.ended(&end("d-5-s1", "dropped", Some("expired"), None));
        assert!(talks.heard().is_empty());
        assert_eq!(talks.over(9)[0].outcome, Went::Dropped);

        // Its first ask fell unheard and the next one sounded, told before the talker answered.
        let mut talks = Talks::default();
        talks.asked();
        talks.started(&first_sound("d-4-s2"));
        talks.answered(talk("70-0"), Words::Asked("d-4-s1".into()));
        assert!(talks.heard().is_empty(), "nobody has named it yet");
        talks.decided(decision(&["d-4-s1", "d-4-s2"]));
        assert_eq!(talks.heard().len(), 1);
        for ask in ["d-4-s1", "d-4-s2"] {
            talks.ended(&end(ask, "did", None, None));
        }
        assert_eq!(talks.over(9).len(), 1);
        assert!(talks.starts.is_empty());
    }

    /// The decision and the voice's end come over the bus, the talker's answer by its own way.
    #[test]
    fn what_came_before_the_talkers_answer_counts() {
        let mut talks = Talks::default();
        talks.asked();
        talks.decided(decision(&["d-4-s1"]));
        talks.ended(&end("d-4-s1", "cut", Some("stop"), Some("person")));
        assert!(talks.over(9).is_empty());
        talks.answered(talk("68-0"), Words::Asked("d-4-s1".into()));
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
        talks.answered(talk("68-0"), Words::None);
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
        worded(&mut talks, "answer", "d-4-s1");
        talks.decided(decision(&["d-4-s1", "d-4-s2"]));
        worded(&mut talks, "thought", "d-5-s1");
        talks.decided(decision(&["d-5-s1"]));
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
            talks.decided(decision(&["d-5-s1"]));
            talks.ended(&end("d-5-s1", how, (how != "did").then_some("stop"), None));
            let over = talks.over(9);
            assert_eq!((over.len(), over[0].ask.as_str()), (1, "69-0"), "{how}");
            // The talker names a talk's asks once all of it is written.
            talks.ended(&end("d-4-s1", "did", None, None));
            assert!(talks.over(9).is_empty(), "{how}: more of it may follow");
            talks.decided(decision(&["d-4-s1"]));
            assert_eq!(talks.over(9)[0].outcome, Went::Did, "{how}");
        }
    }

    /// What no voice has and none told the end of was lost with the voice that had it, whichever was
    /// read first: the talker's answer, its decision, or the new voice.
    #[test]
    fn what_no_voice_has_is_not_known() {
        let mut talks = Talks::default();
        for (id, say) in [("none", "d-4-s1"), ("half", "d-5-s1"), ("whole", "d-6-s1")] {
            worded(&mut talks, id, say);
        }
        talks.decided(decision(&["d-4-s1"]));
        talks.decided(decision(&["d-5-s1", "d-5-s2"]));
        talks.decided(decision(&["d-6-s1"]));
        talks.look_at_the_voices(|_| Where::Held);
        talks.ended(&end("d-5-s1", "did", None, None));
        assert!(talks.over(3).is_empty(), "the voice has the rest");
        // Struck off between the look and the read of its end: that end counts.
        talks.look_at_the_voices(|_| Where::Nobody);
        talks.ended(&end("d-6-s1", "did", None, None));
        let over = talks.over(4);
        let ends = [
            ("none", Went::Failed, Some("not_known")),
            ("half", Went::Cut, Some("not_known")),
            ("whole", Went::Did, None),
        ];
        assert_eq!(over.iter().map(went).collect::<Vec<_>>(), ends);
        assert!(talks.idle());
    }

    /// Its first words went with the old voice, the rest to the new one, which was seen before the
    /// talker had named them (Rooms A's case, for 0.336).
    #[test]
    fn a_talk_said_by_two_voices_ends_by_what_each_had() {
        for lost in [false, true] {
            let mut talks = Talks::default();
            worded(&mut talks, "68-0", "d-4-s1");
            talks.ended(&end("d-4-s1", "did", None, None));
            talks.look_at_the_talkers(|_| true);
            talks.look_at_the_voices(|_| Where::Nobody);
            assert!(
                talks.over(5).is_empty(),
                "the talker has yet to name the rest"
            );
            talks.look_at_the_talkers(|_| false);
            talks.decided(decision(&["d-4-s1", "d-4-s2"]));
            talks.look_at_the_voices(|ask| match ask == "d-4-s2" && !lost {
                true => Where::Held,
                false => Where::Nobody,
            });
            if lost {
                let half = ("68-0", Went::Cut, Some("not_known"));
                assert_eq!(went(&talks.over(6)[0]), half);
                continue;
            }
            assert!(talks.over(6).is_empty(), "the new voice says it");
            talks.ended(&end("d-4-s2", "did", None, None));
            assert_eq!(went(&talks.over(9)[0]), ("68-0", Went::Did, None));
        }
    }

    /// Its end was told and not heard here: the voice's list still has it. One that can't be read ends
    /// nothing.
    #[test]
    fn an_end_that_was_missed_is_found_on_the_list() {
        let mut talks = Talks::default();
        worded(&mut talks, "68-0", "d-4-s1");
        talks.decided(decision(&["d-4-s1"]));
        for unknown in [Where::Held, Where::NoList, Where::Unreadable] {
            talks.look_at_the_voices(|_| unknown.clone());
            assert!(talks.over(3).is_empty(), "{unknown:?}");
        }
        let its = pai_msgs::ActProgress::of(&end("d-4-s1", "cut", Some("stop"), Some("person")));
        let its = Where::Ended(Box::new(its.unwrap()));
        talks.look_at_the_voices(|_| its.clone());
        let over = talks.over(4);
        assert_eq!(went(&over[0]), ("68-0", Went::Cut, Some("stop")));
        assert_eq!(over[0].by.as_deref(), Some("person"));
        assert!(talks.idle());
    }

    /// A talker that is gone names no more asks: its talks end as their first words do, once those
    /// have.
    #[test]
    fn a_talk_whose_talker_is_gone_ends_as_its_first_words_do() {
        let mut talks = Talks::default();
        worded(&mut talks, "68-0", "d-4-s1");
        talks.look_at_the_talkers(|_| true);
        talks.look_at_the_voices(|_| Where::Held);
        assert!(talks.over(2).is_empty(), "it writes on");
        talks.look_at_the_talkers(|_| false);
        talks.look_at_the_voices(|_| Where::Held);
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
            talks.answered(talk("68-0"), Words::Unknown);
            talks.decided(decided);
            if why.is_none() {
                assert!(talks.over(2).is_empty(), "it is being said");
                talks.ended(&end("d-4-s1", "did", None, None));
            }
            let how = [Went::Did, Went::Dropped][usize::from(why.is_some())];
            assert_eq!(went(&talks.over(3)[0]), ("68-0", how, why));
        }
        // Its talker is gone, or never had it: nobody will ever say.
        let mut talks = Talks::default();
        talks.asked();
        talks.answered(talk("69-0"), Words::Unknown);
        assert!(talks.over(1).is_empty());
        talks.look_at_the_talkers(|_| false);
        let lost = ("69-0", Went::Failed, Some("not_known"));
        assert_eq!(went(&talks.over(3)[0]), lost);
        // Struck off between the look and the read of its decision: the decision counts.
        talks.asked();
        talks.answered(talk("70-0"), Words::Unknown);
        talks.look_at_the_talkers(|_| false);
        let mut its = decision(&["d-4-s1"]);
        its.cause_id = "70-0".into();
        talks.decided(its);
        talks.look_at_the_voices(|_| Where::Held);
        assert!(talks.over(4).is_empty(), "it is being said");
    }
}
