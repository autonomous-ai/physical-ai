//! Which other lamps were speaking as something was heard (`lamps/speaking`, from `pai-lamps` alone): a lamp's voice reaches
//! the microphone like anybody's, and whoever judges the line is told of it. Nothing is dropped for it.
//!
//! **Their words**, which come only in the comparison's build of `pai-lamps` and so on no lamp, are **kept nowhere**: held
//! here until the line they sounded in has been judged, or for as long as the longest line where none came, told only in the
//! question whom that line was said to, and never written down.
use super::{LINE_LONGEST_US, run::MOST_AT_ONCE};
use pai_msgs::LampsSpeaking;
use std::collections::VecDeque;
use std::fmt::Write as _;

/// An "on" holds this long unless said again (`pai-lamps` passes on each one, every 5 s): the wire's own bound. It ends a
/// speaking whose teller was killed, begun again or hung.
const HOLDS_US: u64 = 15_000_000;

struct Span {
    from: String,
    start_us: u64,
    /// The last "on" of it.
    said_us: u64,
    end_us: Option<u64>,
}

#[derive(Default)]
pub(super) struct Others {
    spans: VecDeque<Span>,
    /// When each said its own name, which is this lamp's too.
    names: VecDeque<Span>,
    /// Words, each with when it came.
    words: VecDeque<(u64, String)>,
}

impl Others {
    pub(super) fn takes(&mut self, told: LampsSpeaking) {
        let (from, name) = (told.from.clone(), told.on && told.name);
        let under_way = self
            .spans
            .iter_mut()
            .rfind(|span| span.from == told.from && span.end_us.is_none());
        match (told.on, under_way) {
            (true, None) => {
                self.spans.push_back(Span {
                    from: told.from,
                    start_us: told.at_us,
                    said_us: told.at_us,
                    end_us: None,
                });
                while self.spans.len() > MOST_AT_ONCE {
                    self.spans.pop_front();
                }
            }
            (true, Some(span)) => span.said_us = told.at_us,
            (false, Some(span)) => span.end_us = Some(told.at_us),
            _ => {}
        }
        let naming = self
            .names
            .iter_mut()
            .rfind(|span| span.from == from && span.end_us.is_none());
        match (name, naming) {
            (true, None) => {
                self.names.push_back(Span {
                    from,
                    start_us: told.at_us,
                    said_us: told.at_us,
                    end_us: None,
                });
                while self.names.len() > MOST_AT_ONCE {
                    self.names.pop_front();
                }
            }
            (true, Some(span)) => span.said_us = told.at_us,
            // The comparison's words come with no word of the name.
            (false, Some(span)) if told.words.is_none() => span.end_us = Some(told.at_us),
            _ => {}
        }
        if let Some(words) = told.words {
            self.words.push_back((told.at_us, words));
            while self.words.len() > MOST_AT_ONCE {
                self.words.pop_front();
            }
        }
    }

    /// Something was lost, or `pai-lamps` started again: an end may never come.
    pub(super) fn lost(&mut self, now_us: u64) {
        for span in self.spans.iter_mut().chain(&mut self.names) {
            span.end_us.get_or_insert(now_us);
        }
    }

    /// Ends what was not said again, and lets go of what is older than the longest line.
    pub(super) fn forget(&mut self, now_us: u64) {
        for span in self.spans.iter_mut().chain(&mut self.names) {
            let until = span.said_us.saturating_add(HOLDS_US);
            if until <= now_us {
                span.end_us.get_or_insert(until);
            }
        }
        let oldest = now_us.saturating_sub(LINE_LONGEST_US);
        for spans in [&mut self.spans, &mut self.names] {
            spans.retain(|span| span.end_us.is_none_or(|end| end >= oldest));
        }
        self.words.retain(|(at, _)| *at >= oldest);
    }

    /// The line that ended at `until_us` has been asked about: the words of then go.
    pub(super) fn judged(&mut self, until_us: u64) {
        self.words.retain(|(at, _)| *at > until_us);
    }

    /// The times in which another lamp said the name: in them its sound and its word call nobody by themselves.
    pub(super) fn names(&self) -> Vec<(u64, Option<u64>)> {
        (self.names.iter())
            .map(|span| (span.start_us, span.end_us))
            .collect()
    }

    fn who(&self, from_us: u64, until_us: u64) -> Vec<&str> {
        let mut who: Vec<&str> = self
            .spans
            .iter()
            .filter(|span| {
                span.start_us <= until_us && span.end_us.is_none_or(|end| end >= from_us)
            })
            .map(|span| span.from.as_str())
            .collect();
        who.sort_unstable();
        who.dedup();
        who
    }

    /// The fact of a line from `from_us` to `until_us`; none when no other lamp spoke in it. Never any words: this one may
    /// be written down.
    pub(super) fn meanwhile(&self, from_us: u64, until_us: u64) -> Option<String> {
        let who = self.who(from_us, until_us);
        if who.is_empty() {
            return None;
        }
        let named = self
            .names
            .iter()
            .any(|span| span.start_us <= until_us && span.end_us.is_none_or(|end| end >= from_us));
        let named = if named {
            " That lamp said the name Lamp, yours too, while this was heard; a person may have called you in the same moment."
        } else {
            ""
        };
        Some(format!(
            "Another lamp in the room ({}) was speaking out loud as this was heard, and your microphone hears it as it hears a \
             person. Words out of that lamp's mouth are said to nobody here: answer radio for them. A person may have spoken \
             over it: their words are theirs as ever.{named}",
            who.join(", ")
        ))
    }

    /// The same for the question whom the line was said to, with the other lamp's words where the comparison sends them.
    pub(super) fn for_the_judge(&self, from_us: u64, until_us: u64) -> Option<String> {
        let mut fact = self.meanwhile(from_us, until_us)?;
        let words: Vec<&str> = self
            .words
            .iter()
            .filter(|(at, _)| *at <= until_us)
            .map(|(_, words)| words.as_str())
            .collect();
        if !words.is_empty() {
            let _ = write!(
                fact,
                " What that lamp was saying: {}",
                crate::for_me::quoted(&words.join(" "))
            );
        }
        Some(fact)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(on: bool, at_us: u64, words: Option<&str>) -> LampsSpeaking {
        LampsSpeaking {
            from: "lamp-b".into(),
            on,
            ms: None,
            words: words.map(str::to_owned),
            name: false,
            at_us,
        }
    }

    #[test]
    fn a_line_heard_while_another_lamp_spoke_is_told_so_and_no_other() {
        let mut others = Others::default();
        assert_eq!(others.meanwhile(0, 100), None);
        others.takes(told(true, 1_000, None));
        assert!(others.meanwhile(2_000, 3_000).is_some(), "still speaking");
        others.takes(told(false, 4_000, None));
        assert!(others.meanwhile(3_000, 9_000).is_some(), "it ended in it");
        assert_eq!(others.meanwhile(5_000, 9_000), None, "over before it");
        assert_eq!(others.meanwhile(0, 900), None, "begun after it");
        let fact = others.for_the_judge(2_000, 3_000).unwrap();
        assert!(fact.contains("lamp-b") && !fact.contains("was saying"));
        others.takes(told(true, 20_000, None));
        others.lost(30_000);
        assert_eq!(others.meanwhile(40_000, 50_000), None);
    }

    /// An "on" holds 15 s. Said again it goes on; not said again it is over, whatever became of who was telling.
    #[test]
    fn a_speaking_nobody_says_again_is_over() {
        let mut others = Others::default();
        others.takes(told(true, 1_000_000, None));
        others.takes(told(true, 6_000_000, None));
        others.forget(20_000_000);
        assert!(others.meanwhile(19_000_000, 20_000_000).is_some(), "said again");
        others.forget(22_000_000);
        assert_eq!(others.meanwhile(21_500_000, 22_000_000), None);
        assert!(others.meanwhile(20_000_000, 22_000_000).is_some(), "it held until then");
    }

    #[test]
    fn anothers_words_are_told_to_the_judge_alone_and_then_gone() {
        let mut others = Others::default();
        others.takes(told(true, 1_000, None));
        others.takes(told(true, 1_100, Some("zanzibar")));
        assert!(!others.meanwhile(0, 2_000).unwrap().contains("zanzibar"));
        assert!(others.for_the_judge(0, 2_000).unwrap().contains("zanzibar"));
        others.judged(2_000);
        assert!(!others.for_the_judge(0, 2_000).unwrap().contains("zanzibar"));
        others.takes(told(true, 3_000, Some("quokka")));
        // No line came.
        others.forget(3_001 + LINE_LONGEST_US);
        assert!(others.words.is_empty());
    }
}
