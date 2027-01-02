//! When somebody last spoke, line by line: a line's words are somebody's until whoever judges it says that nobody spoke, or that it was
//! the lamp itself (`call/verdict`'s `said_to`). Then it is as if that line had never come, and whoever spoke before it did so last.
use crate::PENDING_MOST;
use pai_msgs::{CallVerdict, SaidTo};
use std::collections::VecDeque;

/// Whether `verdict` says that nobody spoke, or that it was the lamp itself.
pub(crate) fn nobodys(verdict: &CallVerdict) -> bool {
    matches!(verdict.said_to, Some(SaidTo::Nobody | SaidTo::Own))
}

#[derive(Debug, Default)]
pub(crate) struct Said {
    /// The newest, as many as may wait for their judgment.
    lines: VecDeque<Line>,
    /// The latest of those let go of.
    before: Option<u64>,
    /// The latest of those let go of that was for the lamp.
    before_to_it: Option<u64>,
}

#[derive(Debug)]
struct Line {
    id: String,
    /// When its words were heard last. None while it has none.
    at_us: Option<u64>,
    /// When it was over: a second reading of it is nobody speaking then.
    over_us: Option<u64>,
    /// Nobody said it.
    nobody: bool,
    /// It was for the lamp, by the last word on it.
    to_it: bool,
}

impl Said {
    /// `line` was told at `at_us`, with words in it or without, and as over or while they say it.
    pub fn told(&mut self, line: &str, words: bool, over: bool, at_us: u64) {
        if !words && !over {
            return;
        }
        let known = self.line(line);
        if over {
            known.over_us.get_or_insert(at_us);
        }
        if words {
            known.at_us = known.at_us.max(Some(known.over_us.unwrap_or(at_us)));
        }
    }

    /// Whom a line was for is settled, or settled anew by its better words. That may be read before the line itself.
    pub fn judged(&mut self, verdict: &CallVerdict) {
        let nobody = nobodys(verdict);
        let known = self.lines.iter().any(|known| known.id == verdict.line);
        // For the lamp too, though read before the line: else nobody would have said it anything.
        let to_it = verdict.to_the_lamp() == Some(true) && !verdict.line.is_empty();
        if verdict.settled && (nobody || to_it || known) {
            let line = self.line(&verdict.line);
            line.nobody = nobody;
            line.to_it = verdict.to_the_lamp() == Some(true);
        }
    }

    /// Somebody spoke last then, and last to the lamp then, by an earlier start's word.
    pub fn since_before(&mut self, at_us: Option<u64>, to_it_us: Option<u64>) {
        self.before = self.before.max(at_us);
        self.before_to_it = self.before_to_it.max(to_it_us);
    }

    fn line(&mut self, id: &str) -> &mut Line {
        let at = (self.lines.iter().position(|line| line.id == id)).unwrap_or_else(|| {
            if self.lines.len() == PENDING_MOST
                && let Some(oldest) = self.lines.pop_front().filter(|line| !line.nobody)
            {
                self.before = self.before.max(oldest.at_us);
                let to_it_us = oldest.at_us.filter(|_| oldest.to_it);
                self.before_to_it = self.before_to_it.max(to_it_us);
            }
            self.lines.push_back(Line {
                id: id.to_owned(),
                at_us: None,
                over_us: None,
                nobody: false,
                to_it: false,
            });
            self.lines.len() - 1
        });
        &mut self.lines[at]
    }

    pub fn last_us(&self) -> Option<u64> {
        let said = self.lines.iter().filter(|line| !line.nobody);
        said.filter_map(|line| line.at_us).max().max(self.before)
    }

    /// When somebody last said something to the lamp.
    pub fn last_to_it_us(&self) -> Option<u64> {
        let said = self.lines.iter().filter(|line| line.to_it && !line.nobody);
        (said.filter_map(|line| line.at_us).max()).max(self.before_to_it)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(line: &str, open: bool, said_to: Option<&str>) -> CallVerdict {
        serde_json::from_value(serde_json::json!({"line": line,
            "called": {"open": open, "why": open.then_some("for_me")}, "score": null, "waited_ms": 1, "at_us": 1, "kind": null,
            "settled": true, "said_to": said_to}))
        .unwrap()
    }

    #[test]
    fn a_line_nobody_said_was_never_there_unless_its_better_words_say_otherwise() {
        let mut said = Said::default();
        assert_eq!(said.last_us(), None);
        said.told("a", true, false, 10);
        said.told("b", true, false, 20);
        said.told("b", true, false, 25);
        assert_eq!(said.last_us(), Some(25));
        said.judged(&verdict("b", false, Some("nobody")));
        assert_eq!(said.last_us(), Some(10));
        // More of its sound is told: still nobody's.
        said.told("b", true, false, 30);
        assert_eq!(said.last_us(), Some(10));
        said.judged(&verdict("b", true, None));
        assert_eq!(said.last_us(), Some(30));
        // The verdict is read first.
        said.judged(&verdict("c", false, Some("own")));
        said.told("c", true, false, 40);
        assert_eq!(said.last_us(), Some(30));
    }

    /// What others say to each other is nothing said to the lamp; a line taken for its own and then not, by its better words, never was.
    #[test]
    fn what_was_said_to_the_lamp_is_known_by_the_last_word_on_each_line() {
        let mut said = Said::default();
        said.told("a", true, true, 10);
        assert_eq!(
            said.last_to_it_us(),
            None,
            "nobody has said yet whom it was for"
        );
        said.judged(&verdict("a", true, None));
        said.told("b", true, true, 20);
        said.judged(&verdict("b", false, Some("person")));
        assert_eq!((said.last_us(), said.last_to_it_us()), (Some(20), Some(10)));
        said.told("c", true, true, 30);
        said.judged(&verdict("c", true, None));
        assert_eq!(said.last_to_it_us(), Some(30));
        said.judged(&verdict("c", false, Some("person")));
        assert_eq!(said.last_to_it_us(), Some(10));
        // The verdict is read first.
        said.judged(&verdict("d", true, None));
        assert_eq!(said.last_to_it_us(), Some(10));
        said.told("d", true, true, 40);
        assert_eq!(said.last_to_it_us(), Some(40));
        // Long ago by now, and let go of.
        for n in 0..2 * PENDING_MOST {
            said.told(&format!("other-{n}"), true, true, 50);
        }
        assert_eq!(said.last_to_it_us(), Some(40));
        said.since_before(Some(70), Some(60));
        assert_eq!((said.last_us(), said.last_to_it_us()), (Some(70), Some(60)));
    }

    /// Read a second time once it is over, by better words or by the same: they spoke when they did (Arena on #13080, 29 Dec).
    #[test]
    fn a_second_reading_is_nobody_speaking_again() {
        for (first, better) in [(true, true), (false, true), (true, false)] {
            let mut said = Said::default();
            said.told("a", first, false, 10);
            said.told("a", first, true, 20);
            said.told("a", better, true, 90);
            assert_eq!(said.last_us(), Some(20), "{first} {better}");
        }
        let mut said = Said::default();
        said.told("noise", false, true, 20);
        assert_eq!(said.last_us(), None);
    }

    #[test]
    fn who_spoke_long_ago_is_kept_and_a_noise_let_go_of_is_not() {
        let mut said = Said::default();
        said.told("somebody", true, false, 10);
        for n in 0..3 * PENDING_MOST as u64 {
            let id = format!("n-{n}");
            said.told(&id, true, false, 100 + n);
            said.judged(&verdict(&id, false, Some("nobody")));
            assert_eq!(said.last_us(), Some(10), "{n}");
        }
    }
}
