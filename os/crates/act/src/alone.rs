//! A line said to the lamp while no mind is there gets one of the lamp's own lines ([`trouble`]), and words
//! that a person might harm themselves the line with a place to turn (`docs/act.md`, "With no mind").
//!
//! `pai-mind` tells whoever called the lamp why it has no answer. Gone itself, or starting, it can't, and
//! nobody judges to whom a line was said either. So it is for the lamp only by what others heard: the
//! mind's verdict from before it went, the lamp's name in it, a hand or a paired computer that opened it.

use pai_msgs::{CallKind, CallVerdict, Claim, HearingLine, OpenedBy, TURN_LOST, Went, trouble};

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
    came_us: u64,
    ours: bool,
    harm: bool,
    how: How,
    /// How often the line with a place to turn was begun here.
    told: u8,
}

#[derive(Debug, Default)]
pub struct Alone {
    line: Option<Line>,
    /// The lamp's name was heard since the line before was over.
    named: bool,
    /// Words of harm whose line with a place to turn wasn't heard whole, though another line came since.
    owed: Option<Line>,
}

impl Alone {
    /// The lamp's name was heard.
    pub fn named(&mut self) {
        self.named = true;
    }

    /// A line is over. One said again, for its second reading, is the same line.
    pub fn heard(&mut self, heard: &HearingLine, now_us: u64) {
        if !heard.r#final {
            return;
        }
        if let Some(line) = self.line.as_mut().filter(|line| line.id == heard.line) {
            line.harm |= heard.harm;
            return;
        }
        let by_hand = matches!(
            heard.opened,
            Some(OpenedBy::Touch | OpenedBy::Computer | OpenedBy::Typed)
        );
        let line = Line {
            id: heard.line.clone(),
            came_us: now_us,
            ours: std::mem::take(&mut self.named) || by_hand || heard.harm,
            harm: heard.harm,
            how: How::Waits { broke: false },
            told: 0,
        };
        let before = self.line.replace(line);
        self.owed = before.filter(|line| line.harm && line.how != How::Over);
    }

    /// The mind says whom a line was for: a stop or a pause asks for no answer.
    pub fn judged(&mut self, verdict: &CallVerdict) {
        if verdict.settled
            && let Some(line) = self.of(&verdict.line)
        {
            let quiet = matches!(verdict.kind, Some(CallKind::Stop | CallKind::Pause));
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
        if let Some(line) = self.of(line) {
            line.told += u8::from(own && line.harm);
            line.how = How::Answered {
                ask: ask.to_owned(),
                own,
                ends: false,
            };
        }
    }

    /// The talk asked as `ask` ended so.
    pub fn ended(&mut self, ask: &str, went: Went, heard: Option<u32>) {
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

    /// What there is to do with no mind there. `written`: all the words of a talk have come. `online`: the
    /// internet can be reached.
    pub fn due(
        &mut self,
        written: impl Fn(&str) -> bool,
        online: Option<bool>,
        now_us: u64,
    ) -> Option<Do> {
        let lines = self.owed.iter_mut().chain(&mut self.line);
        for line in lines.filter(|line| line.waits(now_us)) {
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
            "start_us": 1, "words": "what time is it"});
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
        alone.heard(&line("a", json!({})), NOW);
        assert_eq!(alone.due(|_| true, None, NOW), None, "nobody called it");
        alone.named();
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

    #[test]
    fn an_answer_whose_writer_went_is_ended_and_the_person_told() {
        let mut alone = Alone::default();
        alone.named();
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
        alone.named();
        alone.heard(&line("b", json!({})), NOW);
        alone.over("b");
        assert_eq!(alone.due(|_| false, None, NOW), None);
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
