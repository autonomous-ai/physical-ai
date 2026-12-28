//! When somebody last spoke, line by line: a line's words are somebody's until whoever judges it says that nobody spoke, or that it was
//! the lamp itself (`call/verdict`'s `said_to`). Then it is as if that line had never come, and whoever spoke before it did so last.
use crate::PENDING_MOST;
use pai_msgs::{CallVerdict, SaidTo};
use std::collections::VecDeque;

#[derive(Debug, Default)]
pub(crate) struct Said {
    /// The newest, as many as may wait for their judgment.
    lines: VecDeque<Line>,
    /// The latest of those let go of.
    before: Option<u64>,
}

#[derive(Debug)]
struct Line {
    id: String,
    at_us: u64,
    /// Nobody said it.
    nobody: bool,
}

impl Said {
    /// Words of `line` came at `at_us`.
    pub fn heard(&mut self, line: &str, at_us: u64) {
        let known = self.line(line);
        known.at_us = known.at_us.max(at_us);
    }

    /// Whom a line was for is settled, or settled anew by its better words. That may be read before the line itself.
    pub fn judged(&mut self, verdict: &CallVerdict) {
        let nobody = matches!(verdict.said_to, Some(SaidTo::Nobody | SaidTo::Own));
        let known = self.lines.iter().any(|known| known.id == verdict.line);
        if verdict.settled && (nobody || known) {
            self.line(&verdict.line).nobody = nobody;
        }
    }

    fn line(&mut self, id: &str) -> &mut Line {
        let at = (self.lines.iter().position(|line| line.id == id)).unwrap_or_else(|| {
            if self.lines.len() == PENDING_MOST
                && let Some(oldest) = self.lines.pop_front().filter(|line| !line.nobody)
            {
                self.before = self.before.max(Some(oldest.at_us));
            }
            self.lines.push_back(Line {
                id: id.to_owned(),
                at_us: 0,
                nobody: false,
            });
            self.lines.len() - 1
        });
        &mut self.lines[at]
    }

    pub fn last_us(&self) -> Option<u64> {
        let said = self.lines.iter().filter(|line| !line.nobody);
        said.map(|line| line.at_us).max().max(self.before)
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
        said.heard("a", 10);
        said.heard("b", 20);
        said.heard("b", 25);
        assert_eq!(said.last_us(), Some(25));
        said.judged(&verdict("b", false, Some("nobody")));
        assert_eq!(said.last_us(), Some(10));
        // More of its sound is told: still nobody's.
        said.heard("b", 30);
        assert_eq!(said.last_us(), Some(10));
        said.judged(&verdict("b", true, None));
        assert_eq!(said.last_us(), Some(30));
        // The verdict is read first.
        said.judged(&verdict("c", false, Some("own")));
        said.heard("c", 40);
        assert_eq!(said.last_us(), Some(30));
    }

    #[test]
    fn who_spoke_long_ago_is_kept_and_a_noise_let_go_of_is_not() {
        let mut said = Said::default();
        said.heard("somebody", 10);
        for n in 0..3 * PENDING_MOST as u64 {
            let id = format!("n-{n}");
            said.heard(&id, 100 + n);
            said.judged(&verdict(&id, false, Some("nobody")));
            assert_eq!(said.last_us(), Some(10), "{n}");
        }
    }
}
