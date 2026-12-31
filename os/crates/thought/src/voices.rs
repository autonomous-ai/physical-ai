//! When somebody was last heard, line by line. What the ears made words of may have been the lamp's own motor or a fan: the
//! line comes first, and a second later `call/verdict` says that nobody spoke. Then it is as if it had never come, and whoever spoke
//! before did so last. `pai-world` has it the same way for its own clocks.
use crate::stream::MOST_KEPT;
use pai_msgs::SaidTo;
use std::collections::VecDeque;

#[derive(Debug, Default)]
pub(crate) struct Voices {
    /// The newest [`MOST_KEPT`].
    lines: VecDeque<Line>,
    /// The latest of those let go of, and of what came under no line's name.
    before: Option<u64>,
}

#[derive(Debug)]
struct Line {
    id: String,
    /// When it was last heard.
    at_us: u64,
    /// Nobody said it, by the newest word on it.
    nobodys: bool,
}

impl Voices {
    /// `line` was heard at `at_us`.
    pub fn heard(&mut self, line: Option<&str>, at_us: u64) {
        let Some(line) = line else {
            self.before = self.before.max(Some(at_us));
            return;
        };
        if let Some(known) = self.lines.iter_mut().find(|known| known.id == line) {
            known.at_us = known.at_us.max(at_us);
            return;
        }
        self.lines.push_back(Line {
            id: line.to_owned(),
            at_us,
            nobodys: false,
        });
        if self.lines.len() > MOST_KEPT
            && let Some(oldest) = self.lines.pop_front().filter(|line| !line.nobodys)
        {
            self.before = self.before.max(Some(oldest.at_us));
        }
    }

    /// Whom each line was said to, as far as it is known. A line that is no longer named there stays what it was.
    pub fn judged(&mut self, said_to: &[(String, SaidTo)]) {
        for line in &mut self.lines {
            if let Some((_, to)) = said_to.iter().find(|(id, _)| *id == line.id) {
                line.nobodys = matches!(to, SaidTo::Nobody | SaidTo::Own);
            }
        }
    }

    /// `line` was for the lamp after all, by its better words: then somebody said it, and it is named among no others' any more.
    pub fn is_somebodys(&mut self, line: &str) {
        if let Some(known) = self.lines.iter_mut().find(|known| known.id == line) {
            known.nobodys = false;
        }
    }

    pub fn last_us(&self) -> Option<u64> {
        let said = self.lines.iter().filter(|line| !line.nobodys);
        said.map(|line| line.at_us).max().max(self.before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_nobody_said_was_never_there_and_who_spoke_before_is_kept() {
        let mut voices = Voices::default();
        assert_eq!(voices.last_us(), None);
        voices.heard(Some("somebody"), 10);
        for n in 0..3 * MOST_KEPT as u64 {
            let id = format!("n-{n}");
            voices.heard(Some(&id), 100 + n);
            assert_eq!(voices.last_us(), Some(100 + n), "until it is judged");
            voices.judged(&[(id, SaidTo::Nobody)]);
            assert_eq!(voices.last_us(), Some(10), "{n}");
        }
        // Another word on it, by better words: somebody it was.
        let last = format!("n-{}", 3 * MOST_KEPT as u64 - 1);
        voices.judged(&[(last, SaidTo::Person)]);
        assert_eq!(voices.last_us(), Some(99 + 3 * MOST_KEPT as u64));
        // And one that was for the lamp.
        voices.is_somebodys(&format!("n-{}", 3 * MOST_KEPT as u64 - 2));
        voices.heard(Some("a"), 900);
        voices.judged(&[("a".into(), SaidTo::Nobody)]);
        voices.is_somebodys("a");
        assert_eq!(voices.last_us(), Some(900));
    }
}
