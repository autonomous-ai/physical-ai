//! A line said to the lamp while no mind is there gets one of the lamp's own lines ([`trouble`]), and words
//! that a person might harm themselves the line with a place to turn (`docs/act.md`, "With no mind").
//!
//! `pai-mind` tells whoever called the lamp why it has no answer. Gone itself, or starting, it can't, and
//! nobody judges to whom a line was said either. So it is for the lamp only by what others heard: the
//! mind's verdict from before it went, the lamp's name in it, a hand or a paired computer that opened it.

use pai_msgs::{
    CallKind, CallVerdict, Claim, HearingLine, NameHeard, OpenedBy, TURN_LOST, Went, trouble,
};

/// What is said to a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Words {
    /// One of the lamp's lines, by its English words.
    Line(&'static str),
    /// The line with a place to turn.
    Place,
}

/// What there is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    /// The talk asked as this has nobody to write its end: it is ended.
    End(String),
    /// These words, for this line.
    Say(String, Words),
}

#[derive(Debug, PartialEq, Eq)]
enum How {
    /// Nobody has answered it. `broke`: a part of an answer was heard.
    Waits {
        broke: bool,
    },
    /// The talk asked as this answers it; whether that is this module's own, and whether it is being ended.
    Answered {
        ask: String,
        own: bool,
        ends: bool,
    },
    Over,
}

/// The newest line.
#[derive(Debug)]
struct Line {
    id: String,
    start_us: u64,
    came_us: u64,
    /// The mind said whom it was for.
    judged: bool,
    by_hand: bool,
    named: bool,
    needs_judge: bool,
    ours: bool,
    harm: bool,
    how: How,
    /// How often the line with a place to turn was begun here.
    told: u8,
    /// The minds that were there as it came, or as one of them began its answer: each by its `boot`. None where
    /// the bus couldn't say.
    minds: Option<Vec<String>>,
}

#[derive(Debug, Default)]
pub struct Alone {
    line: Option<Line>,
    /// When the lamp's name began to be heard last, if that opened no line yet.
    name: Option<u64>,
    /// Words of harm whose line with a place to turn wasn't heard whole, though another line came since.
    owed: Option<Line>,
    /// The minds that are there now, by their `boot`. One that has just gone may still be among them.
    minds: Option<Vec<String>>,
    /// The newest lines answered here, and by which ask: a mind that comes back to one of them would answer it
    /// twice. One whose answer wasn't heard whole is none of them.
    mine: Vec<(String, String)>,
}

/// How many lines answered here are remembered.
const MINE: usize = 8;

impl Alone {
    /// The minds that are there, by their `boot`: told before a line or an answer that comes.
    pub fn there(&mut self, minds: Option<Vec<String>>) {
        self.minds = minds;
    }

    /// Whether `line` has its answer from here.
    pub fn answered(&self, line: &str) -> bool {
        self.mine.iter().any(|(mine, _)| mine == line)
    }

    /// The lamp's name was heard, begun at `began_us`: in the newest line, or before the next.
    pub fn named(&mut self, began_us: u64) {
        match self.line.as_mut() {
            Some(line)
                if !line.judged
                    && !line.ours
                    && line.how != How::Over
                    && line.opened_by(began_us) =>
            {
                line.named = true;
                line.reconsider();
            }
            _ => self.name = Some(began_us),
        }
    }

    /// A line is over. One said again, for its second reading, is the same line.
    pub fn heard(&mut self, heard: &HearingLine, now_us: u64) {
        if !heard.r#final {
            return;
        }
        let needs_judge = pai_msgs::address::needs_judge_at(
            heard.words.as_deref().unwrap_or_default(),
            heard.words_before_name,
        );
        if let Some(line) = self.line.as_mut().filter(|line| line.id == heard.line) {
            line.harm |= heard.harm;
            if heard.words.is_some() {
                line.needs_judge = needs_judge;
            }
            line.reconsider();
            return;
        }
        let by_hand = matches!(
            heard.opened,
            Some(OpenedBy::Touch | OpenedBy::Computer | OpenedBy::Typed)
        );
        let mut line = Line {
            id: heard.line.clone(),
            start_us: heard.start_us,
            came_us: now_us,
            judged: false,
            by_hand,
            named: false,
            needs_judge,
            ours: by_hand || heard.harm,
            harm: heard.harm,
            how: How::Waits { broke: false },
            told: 0,
            minds: self.minds.clone(),
        };
        if self.name.is_some_and(|began_us| line.opened_by(began_us)) {
            self.name = None;
            line.named = true;
            line.reconsider();
        }
        let before = self.line.replace(line);
        self.owed = before.filter(|line| line.harm && line.how != How::Over);
    }

    /// The mind says whom a line was for: a stop or a pause asks for no answer.
    pub fn judged(&mut self, verdict: &CallVerdict) {
        if verdict.settled
            && let Some(line) = self.of(&verdict.line)
        {
            let quiet = matches!(verdict.kind, Some(CallKind::Stop | CallKind::Pause));
            line.judged = true;
            line.ours = line.harm || verdict.called.open && !quiet;
        }
    }

    /// `line` needs no answer from here on: the mind decided, or told that there is none.
    pub fn over(&mut self, line: &str) {
        if let Some(line) = self.of(line)
            && matches!(line.how, How::Waits { .. })
        {
            line.how = How::Over;
        }
    }

    /// The talk asked as `ask` answers `line`.
    pub fn answers(&mut self, line: &str, ask: &str, own: bool) {
        let minds = self.minds.clone();
        if own {
            self.mine.retain(|(mine, _)| mine != line);
            self.mine.push((line.to_owned(), ask.to_owned()));
            let over = self.mine.len().saturating_sub(MINE);
            self.mine.drain(..over);
        }
        if let Some(line) = self.of(line) {
            line.told += u8::from(own && line.harm);
            if !own {
                line.minds = minds;
            }
            line.how = How::Answered {
                ask: ask.to_owned(),
                own,
                ends: false,
            };
        }
    }

    /// The talk asked as `ask` ended so.
    pub fn ended(&mut self, ask: &str, went: Went, heard: Option<u32>) {
        if went != Went::Did {
            self.mine.retain(|(_, by)| by != ask);
        }
        let lines = self.line.iter_mut().chain(&mut self.owed);
        for line in lines {
            let How::Answered {
                ask: its,
                own,
                ends,
            } = &line.how
            else {
                continue;
            };
            if its != ask {
                continue;
            }
            // Cut by the person, or never said, it is over too: only a place to turn is owed until it was
            // heard, and is said once more.
            let again = *ends
                || !own && went == Went::Failed
                || *own && line.harm && line.told < 2 && went != Went::Did;
            line.how = match again {
                true => How::Waits {
                    broke: heard.is_some_and(|heard| heard > 0),
                },
                false => How::Over,
            };
        }
    }

    /// A person's stop: what was said before it needs no answer. Words of harm do.
    pub fn stopped(&mut self) {
        if let Some(line) = self.line.as_mut().filter(|line| !line.harm) {
            line.how = How::Over;
        }
    }

    /// Whether somebody has no answer yet, so that it matters whether a mind is there.
    pub fn waits(&self, now_us: u64) -> bool {
        let all = self.line.iter().chain(&self.owed);
        all.into_iter().any(|line| line.waits(now_us))
    }

    /// What there is to do for a line whose mind isn't there: none is, or another has come in its place.
    /// `written`: all the words of a talk have come. `online`: the internet can be reached.
    pub fn due(
        &mut self,
        written: impl Fn(&str) -> bool,
        online: Option<bool>,
        now_us: u64,
    ) -> Option<Do> {
        let minds = self.minds.as_deref().unwrap_or_default();
        let lines = self.owed.iter_mut().chain(&mut self.line);
        for line in lines.filter(|line| line.waits(now_us) && line.left_by(minds)) {
            match &mut line.how {
                How::Waits { broke } => {
                    let words = match (line.harm, *broke, online) {
                        (true, ..) => Words::Place,
                        (_, true, _) => Words::Line(TURN_LOST),
                        (.., Some(false)) => Words::Line(trouble::OFFLINE),
                        _ => Words::Line(trouble::SLOW),
                    };
                    return Some(Do::Say(line.id.clone(), words));
                }
                How::Answered { ask, own, ends } if !*own && !*ends && !written(ask) => {
                    *ends = true;
                    return Some(Do::End(ask.clone()));
                }
                _ => {}
            }
        }
        None
    }

    fn of(&mut self, id: &str) -> Option<&mut Line> {
        let mut lines = self.line.iter_mut().chain(&mut self.owed);
        lines.find(|line| line.id == id)
    }
}

impl Line {
    /// A second reading can reveal a mention or correct one. Never replace
    /// the mind's own verdict with a guess based on sound.
    fn reconsider(&mut self) {
        if !self.judged {
            self.ours = self.by_hand || self.harm || self.named && !self.needs_judge;
        }
    }

    /// Whether a name begun at `began_us` opened it: not one begun once it was over.
    fn opened_by(&self, began_us: u64) -> bool {
        NameHeard::opens(began_us, self.start_us) && began_us <= self.came_us
    }

    /// Whether the mind that had it is gone: none is there, or one that came after it. One runs at a time, and
    /// a new one is never given what was said before it.
    fn left_by(&self, minds: &[String]) -> bool {
        let another = |had: &Vec<String>| minds.iter().any(|mind| !had.contains(mind));
        minds.is_empty() || self.minds.as_ref().is_some_and(another)
    }

    /// Somebody waits for an answer to it. Not to one older than any ask may stand.
    fn waits(&self, now_us: u64) -> bool {
        self.ours
            && self.how != How::Over
            && (matches!(self.how, How::Answered { .. })
                || now_us.saturating_sub(self.came_us) <= Claim::MOST_US)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn line(id: &str, more: serde_json::Value) -> HearingLine {
        let mut said = json!({"line": id, "final": true, "called": {"open": false},
            "start_us": NOW - 500_000, "words": "what time is it"});
        said.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        serde_json::from_value(said).unwrap()
    }

    fn says(id: &str, words: Words) -> Option<Do> {
        Some(Do::Say(id.to_owned(), words))
    }

    const NOW: u64 = 1_000_000;

    #[test]
    fn only_a_line_for_the_lamp_is_answered_and_once() {
        let mut alone = Alone::default();
        let before = json!({"start_us": NOW - 900_000});
        alone.heard(&line("a", before), NOW - 700_000);
        assert_eq!(alone.due(|_| true, None, NOW), None, "nobody called it");
        alone.named(NOW - 600_000);
        alone.heard(&line("b", json!({})), NOW);
        alone.heard(&line("b", json!({"again": "better"})), NOW);
        let due = |alone: &mut Alone, online| alone.due(|_| true, online, NOW);
        assert_eq!(due(&mut alone, None), says("b", Words::Line(trouble::SLOW)));
        let offline = Words::Line(trouble::OFFLINE);
        assert_eq!(due(&mut alone, Some(false)), says("b", offline));
        alone.answers("b", "x", true);
        assert_eq!(due(&mut alone, None), None);
        alone.ended("x", Went::Cut, Some(4));
        assert_eq!(due(&mut alone, None), None);
        // The name was that line's, not the next one's. A hand opens one by itself.
        alone.heard(&line("c", json!({})), NOW);
        assert_eq!(due(&mut alone, None), None);
        alone.heard(&line("d", json!({"opened": "touch"})), NOW);
        assert!(due(&mut alone, None).is_some());
        assert_eq!(alone.due(|_| true, None, NOW + Claim::MOST_US + 1), None);
        alone.stopped();
        assert_eq!(due(&mut alone, None), None);
    }

    /// A name belongs to the line it was said in, by when each was said and not by which came first here:
    /// one that nobody followed with a line isn't the next line's, however much later that comes.
    #[test]
    fn a_name_counts_for_its_own_line_only() {
        let due = |alone: &mut Alone, now_us| alone.due(|_| true, None, now_us).is_some();
        let mut alone = Alone::default();
        alone.heard(&line("a", json!({})), NOW);
        assert!(!due(&mut alone, NOW));
        alone.named(NOW - 400_000);
        assert!(due(&mut alone, NOW), "told after the line it is in");
        // The next one began after that line was over, and nothing was said with it.
        alone.over("a");
        alone.named(NOW + 100_000);
        assert!(!due(&mut alone, NOW));
        let later = NOW + 3_600_000_000;
        alone.heard(&line("b", json!({"start_us": later})), later);
        assert!(!due(&mut alone, later), "an hour later");
        // The mind had judged that one before it went.
        let not_ours = json!({"line": "b", "called": {"open": false}, "waited_ms": 0, "at_us": 1,
            "settled": true});
        alone.judged(&serde_json::from_value(not_ours).unwrap());
        alone.named(later);
        assert!(!due(&mut alone, later));
    }

    #[test]
    fn a_finished_line_cannot_claim_the_next_call_in_its_lead_in() {
        let mut alone = Alone::default();
        alone.heard(&line("a", json!({})), NOW);
        alone.over("a");
        alone.named(NOW - 100_000);
        alone.heard(
            &line("b", json!({"start_us":NOW,"words":"Hey, mom!"})),
            NOW + 100_000,
        );
        assert!(alone.waits(NOW + 100_000));
    }

    #[test]
    fn a_late_sound_counts_but_a_mention_needs_the_mind() {
        let end = NOW + 9_000_000;
        for sound_first in [true, false] {
            let mut alone = Alone::default();
            if sound_first {
                alone.named(end - 100_000);
            }
            alone.heard(&line("a", json!({"words":"I bought a new lamp."})), end);
            if !sound_first {
                alone.named(end - 100_000);
            }
            assert!(!alone.waits(end));
            alone.heard(&line("a", json!({"words":"Caleb, can you hear me?"})), end);
            assert!(alone.waits(end));
            alone.heard(
                &line(
                    "a",
                    json!({"words":"Both lamps are broken.", "words_before_name":true}),
                ),
                end,
            );
            assert!(!alone.waits(end));
            alone.heard(&line("a", json!({"words":"The lamp was on."})), end);
            assert!(!alone.waits(end));
            alone.heard(&line("b", json!({"start_us":end})), end);
            assert!(!alone.waits(end), "sound was already accounted for");
            alone.heard(
                &line("c", json!({"words":"The lamp","opened":"touch"})),
                end,
            );
            assert!(alone.waits(end));
        }
    }

    #[test]
    fn an_answer_whose_writer_went_is_ended_and_the_person_told() {
        let mut alone = Alone::default();
        alone.named(NOW - 600_000);
        alone.heard(&line("a", json!({})), NOW);
        alone.answers("a", "talk", false);
        assert_eq!(alone.due(|_| true, None, NOW), None, "all of it is written");
        let end = Some(Do::End("talk".to_owned()));
        assert_eq!(alone.due(|_| false, None, NOW), end);
        assert_eq!(alone.due(|_| false, None, NOW), None, "asked once");
        alone.ended("talk", Went::Cut, Some(9));
        assert_eq!(
            alone.due(|_| false, None, NOW),
            says("a", Words::Line(TURN_LOST))
        );
        // One the mind decided on before it went needs nothing.
        alone.named(NOW - 600_000);
        alone.heard(&line("b", json!({})), NOW);
        alone.over("b");
        assert_eq!(alone.due(|_| false, None, NOW), None);
    }

    /// A line from here that ended unheard is no answer: a mind that comes back late may still give one. One
    /// heard whole is, and so is one still being said.
    #[test]
    fn a_late_answer_is_taken_once_the_line_from_here_went_unheard() {
        for went in [Went::Cut, Went::Dropped, Went::Failed] {
            let mut alone = Alone::default();
            alone.heard(&line("a", json!({"harm": true, "care": true})), NOW);
            for ask in ["x", "y"] {
                assert!(alone.due(|_| true, None, NOW).is_some());
                alone.answers("a", ask, true);
                assert!(alone.answered("a"), "it is being said");
                alone.ended(ask, went, Some(3));
                assert!(!alone.answered("a"), "{went:?}");
            }
            assert_eq!(alone.due(|_| true, None, NOW), None, "said twice");
        }
        // Though other lines came since.
        let mut alone = Alone::default();
        for id in ["a", "b", "c"] {
            alone.heard(&line(id, json!({"opened": "touch"})), NOW);
            alone.answers(id, &format!("{id}-ask"), true);
        }
        alone.ended("a-ask", Went::Cut, Some(3));
        alone.ended("b-ask", Went::Did, Some(9));
        let answered = ["a", "b", "c"].map(|id| alone.answered(id));
        assert_eq!(answered, [false, true, true]);
    }

    /// Whoever it was said to, and though they speak over it: said once more, and then no more.
    #[test]
    fn words_of_harm_get_the_line_with_a_place_to_turn() {
        let mut alone = Alone::default();
        alone.heard(&line("a", json!({"harm": true, "care": true})), NOW);
        let place = || says("a", Words::Place);
        assert_eq!(alone.due(|_| true, Some(false), NOW), place());
        alone.answers("a", "x", true);
        alone.heard(&line("b", json!({})), NOW);
        alone.ended("x", Went::Cut, Some(3));
        alone.stopped();
        assert_eq!(alone.due(|_| true, None, NOW), place());
        alone.answers("a", "y", true);
        alone.ended("y", Went::Cut, Some(3));
        assert_eq!(alone.due(|_| true, None, NOW), None);
    }
}
