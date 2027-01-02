//! The second reading of a line that was called (contract 0.265). A room's lines are heard by the faster reader; one
//! that turns out to be for the lamp is read again, whole, by the better one.
//!
//! What this keeps is told on the bus and nowhere else: that a reading is coming, how it went, and that again until
//! the mind says it has it.
use crate::{line::Read, whole::OfTwo};
use pai_msgs::{AgainHad, CallVerdict, HeardBy, HearingLine, ReadAgain};

/// The most sound kept of lines that nobody has judged yet, in samples: two minutes. The oldest goes first.
const KEPT: usize = 2 * 60 * 16_000;

/// A line that is over.
struct Over {
    /// As it was said last.
    line: HearingLine,
    /// For the second reading; none once that has begun.
    sound: Vec<i16>,
}

/// A line to say, and the sound to read again; none of it when it isn't to be read.
#[derive(Debug, PartialEq)]
pub struct Coming {
    pub line: HearingLine,
    pub sound: Vec<i16>,
}

#[derive(Default)]
pub struct Again {
    over: Vec<Over>,
    /// Lines called before their first words were in.
    called: Vec<String>,
}

impl Again {
    /// `line` is over, with its first words, and `sound` is all of it. As it goes out, with its
    /// sound when it is to be read again now: it was called, or its second reading has `begun` already.
    pub fn over(&mut self, line: HearingLine, sound: Vec<i16>, begun: bool) -> Coming {
        let called = self.called.iter().position(|called| *called == line.line);
        if let Some(at) = called {
            self.called.swap_remove(at);
        }
        let by = line.sound.as_ref().and_then(|sound| sound.heard_by);
        // The better reader had its words already, or couldn't read it either. One in which it found none is kept: called by its
        // name's sound, the mind is to know that no words come any more. So is one that the quick reader alone couldn't read, as a
        // sleeping lamp gives it to no other.
        let had = by != Some(HeardBy::Parakeet) && (line.words.is_some() || line.words_unknown);
        if by.is_none() || had || sound.is_empty() {
            let sound = Vec::new();
            return Coming { line, sound };
        }
        self.over.push(Over {
            line: line.clone(),
            sound,
        });
        if called.is_some() || begun {
            let coming = self.begins(self.over.len() - 1);
            // With nothing to read, that is told after the line itself ([`Self::told`]).
            return coming.unwrap_or(Coming {
                line,
                sound: Vec::new(),
            });
        }
        let mut kept: usize = self.over.iter().map(|over| over.sound.len()).sum();
        while kept > KEPT {
            let Some(oldest) = self.over.iter().position(|over| !over.sound.is_empty()) else {
                break;
            };
            kept -= self.over.remove(oldest).sound.len();
        }
        let sound = Vec::new();
        Coming { line, sound }
    }

    /// Whether `line`, not over yet, is to be read again once it is: it was called already.
    pub fn comes(&self, line: &str) -> bool {
        self.called.iter().any(|called| called == line)
    }

    /// Whether `line`, which is over, may still be read again or is being told.
    pub fn keeps(&self, line: &str) -> bool {
        self.over.iter().any(|over| over.line.line == line)
    }

    /// The line at `at` was called: to be read again now. None for one that the better reader had, and found no word in.
    fn begins(&mut self, at: usize) -> Option<Coming> {
        let over = &mut self.over[at];
        let sound = std::mem::take(&mut over.sound);
        let by = over.line.sound.as_ref().and_then(|sound| sound.heard_by);
        if by == Some(HeardBy::Nova) {
            over.line.again = Some(ReadAgain::None);
            return None;
        }
        over.line.again = Some(ReadAgain::Coming);
        Some(Coming {
            line: over.line.clone(),
            sound,
        })
    }

    /// The mind judged a line; `open` says that its first words aren't in yet. A line to say again and read, when it
    /// was called and is over.
    pub fn judged(&mut self, verdict: &CallVerdict, open: bool) -> Option<Coming> {
        let at = (self.over.iter()).position(|over| over.line.line == verdict.line);
        let Some(at) = at else {
            if open && verdict.called.open && !self.called.contains(&verdict.line) {
                self.called.push(verdict.line.clone());
            } else if verdict.settled && !verdict.called.open {
                self.called.retain(|called| *called != verdict.line);
            }
            return None;
        };
        match self.over[at].line.again {
            None if verdict.called.open => return self.begins(at),
            // It was nobody's call: its sound is kept no longer.
            None if verdict.settled => drop(self.over.remove(at)),
            Some(ReadAgain::Coming) | None => {}
            Some(ReadAgain::Better | ReadAgain::None | ReadAgain::NotRead) => {
                if verdict.again == Some(AgainHad::Had) {
                    self.over.remove(at);
                }
            }
        }
        None
    }

    /// How the second reading of `line` went: the line once more. None for one that isn't waited for.
    pub fn read(&mut self, line: &str, read: Read, of_two: Option<OfTwo>) -> Option<HearingLine> {
        let over = (self.over.iter_mut())
            .find(|over| over.line.line == line && over.line.again == Some(ReadAgain::Coming))?;
        let words = match read {
            Read::Words(words) => crate::line::kept(&words),
            Read::Nothing => None,
            Read::Failed | Read::Early(_) => {
                over.line.again = Some(ReadAgain::NotRead);
                return Some(over.line.clone());
            }
        };
        over.line.again = Some(if words.is_some() {
            ReadAgain::Better
        } else {
            ReadAgain::None
        });
        if let Some(sound) = &mut over.line.sound {
            sound.heard_by = Some(HeardBy::Nova);
            // Read whole now: no word of it is an early one any more.
            sound.early = false;
        }
        // The better one found none, and the first had some: which of them is right nobody knows, so both are told.
        let first = std::mem::replace(&mut over.line.words, words);
        over.line.first_words = first.filter(|_| over.line.words.is_none());
        over.line.words_unknown = false;
        crate::line::read_in(&mut over.line, of_two);
        Some(over.line.clone())
    }

    /// Those whose second reading is over, and the mind hasn't said that it has it.
    pub fn told(&self) -> impl Iterator<Item = &HearingLine> {
        (self.over.iter().map(|over| &over.line))
            .filter(|line| !matches!(line.again, None | Some(ReadAgain::Coming)))
    }

    /// The senses shut: no sound is kept, and what is being read again stays unread.
    pub fn shut(&mut self) -> Vec<HearingLine> {
        self.called.clear();
        self.over.retain(|over| over.line.again.is_some());
        let mut unread = Vec::new();
        for over in &mut self.over {
            if over.line.again == Some(ReadAgain::Coming) {
                over.line.again = Some(ReadAgain::NotRead);
                unread.push(over.line.clone());
            }
        }
        unread
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::Lines;
    use pai_msgs::Called;

    /// Line `n` of a run, over, with `words`.
    fn line(n: usize, by: HeardBy, words: &str) -> HearingLine {
        let mut lines = Lines::new("run".into());
        for _ in 0..n {
            lines.began(1_000_000, None, by, pai_msgs::OpenedBy::Person, false);
        }
        lines.ended(2_000_000, 2_400_000);
        let id = format!("run-line-{n}");
        lines.read(&id, Read::Words(words.into())).unwrap().0
    }

    fn verdict(n: usize, called: bool, settled: bool) -> CallVerdict {
        serde_json::from_value(serde_json::json!({
            "line": format!("run-line-{n}"),
            "called": if called { serde_json::json!({"open": true, "why": "name"}) } else {
                serde_json::to_value(Called { open: false, why: None }).unwrap()
            },
            "waited_ms": 1, "at_us": 1, "settled": settled,
        }))
        .unwrap()
    }

    fn had(n: usize) -> CallVerdict {
        let had = CallVerdict {
            again: Some(AgainHad::Had),
            ..verdict(n, true, true)
        };
        had.check().unwrap();
        had
    }

    fn told(again: &Again) -> Vec<String> {
        again.told().map(|line| line.line.clone()).collect()
    }

    #[test]
    fn a_line_called_is_read_again_and_told_until_the_mind_has_it() {
        let mut again = Again::default();
        let first = line(1, HeardBy::Parakeet, "Play some jas.");
        let said = again.over(first.clone(), vec![1; 160], false);
        assert_eq!((said.line, said.sound.len()), (first, 0));
        let coming = again.judged(&verdict(1, true, false), false).unwrap();
        coming.line.check().unwrap();
        assert_eq!(coming.line.again, Some(ReadAgain::Coming));
        assert_eq!(coming.line.words.as_deref(), Some("Play some jas."));
        assert_eq!(coming.sound.len(), 160);
        // Once, however often it is judged; and nothing is told until it is read.
        assert_eq!(again.judged(&verdict(1, true, true), false), None);
        assert!(told(&again).is_empty());
        let better = again.read("run-line-1", Read::Words("Play some jazz.".into()), None);
        let better = better.unwrap();
        better.check().unwrap();
        assert_eq!(better.words.as_deref(), Some("Play some jazz."));
        assert_eq!(better.again, Some(ReadAgain::Better));
        assert_eq!(told(&again), ["run-line-1"]);
        again.judged(&verdict(1, true, true), false);
        assert_eq!(told(&again), ["run-line-1"]);
        again.judged(&had(1), false);
        assert!(told(&again).is_empty());
    }

    #[test]
    fn a_line_called_while_it_is_said_comes_with_its_first_words() {
        let mut again = Again::default();
        assert_eq!(again.judged(&verdict(1, true, false), true), None);
        let first = line(1, HeardBy::Parakeet, "Hey Lamp.");
        let coming = again.over(first, vec![1; 160], false);
        assert_eq!(coming.line.again, Some(ReadAgain::Coming));
        // The next one wasn't called.
        let next = again.over(line(2, HeardBy::Parakeet, "Yes."), vec![1], false);
        assert_eq!(next.line.again, None);
    }

    #[test]
    fn each_reading_that_comes_has_an_end() {
        // Where the better reader found no word, what the first had stands beside it.
        for (read, went, words, first_words) in [
            (Read::Nothing, ReadAgain::None, None, Some("Yeah.")),
            (
                Read::Words(" ".into()),
                ReadAgain::None,
                None,
                Some("Yeah."),
            ),
            (Read::Failed, ReadAgain::NotRead, Some("Yeah."), None),
            (
                Read::Words("Yes.".into()),
                ReadAgain::Better,
                Some("Yes."),
                None,
            ),
        ] {
            let mut again = Again::default();
            let first = line(1, HeardBy::Parakeet, "Yeah.");
            again.over(first, vec![1; 160], false);
            again.judged(&verdict(1, true, false), false).unwrap();
            let line = again.read("run-line-1", read, None).unwrap();
            line.check().unwrap();
            assert_eq!((line.again, line.words.as_deref()), (Some(went), words));
            assert_eq!(line.first_words.as_deref(), first_words);
            // Once.
            assert_eq!(again.read("run-line-1", Read::Nothing, None), None);
        }
    }

    #[test]
    fn what_the_better_reader_heard_or_nobody_called_is_kept_by_nobody() {
        let mut again = Again::default();
        again.over(line(1, HeardBy::Nova, "Hi."), vec![1], false);
        assert_eq!(again.judged(&verdict(1, true, false), false), None);
        again.over(line(2, HeardBy::Parakeet, "Hi."), vec![1], false);
        again.judged(&verdict(2, false, true), false);
        assert_eq!(again.judged(&verdict(2, true, true), false), None);
        assert!(again.over.is_empty() && again.called.is_empty());
    }

    /// The better reader heard a line from its start, or read it whole, and found no word in it, though its name's sound called
    /// it: there is nothing to read again, and the mind, which waits for that, is told so until it has it.
    #[test]
    fn a_called_line_in_which_the_better_reader_found_nothing_says_so() {
        for called_first in [true, false] {
            let mut again = Again::default();
            let mut empty = line(1, HeardBy::Nova, "x");
            empty.words = None;
            if called_first {
                assert_eq!(again.judged(&verdict(1, true, false), true), None);
            }
            let out = again.over(empty.clone(), vec![1; 100], false);
            assert_eq!((out.line, out.sound.len()), (empty.clone(), 0));
            if !called_first {
                assert_eq!(again.told().count(), 0, "nobody called it");
                assert_eq!(again.judged(&verdict(1, true, true), false), None);
            }
            let told: Vec<_> = again.told().cloned().collect();
            assert_eq!(told.len(), 1);
            assert_eq!(told[0].again, Some(ReadAgain::None));
            assert_eq!(told[0].check(), Ok(()));
            again.judged(&had(1), false);
            assert_eq!(again.told().count(), 0);
        }
        // Nobody's call: it is kept no longer.
        let mut again = Again::default();
        let mut empty = line(1, HeardBy::Nova, "x");
        empty.words = None;
        again.over(empty, vec![1; 100], false);
        again.judged(&verdict(1, false, true), false);
        assert!(!again.keeps("run-line-1") && again.over.is_empty());
    }

    #[test]
    fn with_no_mind_the_oldest_sound_goes_first() {
        let mut again = Again::default();
        for n in 1..=3 {
            let sound = vec![1; KEPT / 2];
            again.over(line(n, HeardBy::Parakeet, "Hi."), sound, false);
        }
        assert_eq!(again.over.len(), 2);
        assert_eq!(again.judged(&verdict(1, true, true), false), None);
        assert!(again.judged(&verdict(3, true, true), false).is_some());
    }

    #[test]
    fn a_shut_microphone_keeps_no_sound_and_leaves_nobody_waiting() {
        let mut again = Again::default();
        for n in 1..=2 {
            let first = line(n, HeardBy::Parakeet, "Hi.");
            again.over(first, vec![1; 160], false);
        }
        again.judged(&verdict(1, true, false), false).unwrap();
        let unread = again.shut();
        assert_eq!(unread.len(), 1);
        assert_eq!(unread[0].again, Some(ReadAgain::NotRead));
        assert_eq!(told(&again), ["run-line-1"]);
        // A reading that comes later is nobody's.
        assert_eq!(
            again.read("run-line-1", Read::Words("Late.".into()), None),
            None
        );
        assert_eq!(again.judged(&verdict(2, true, true), false), None);
    }

    /// Nobody knows what was said in a line that the quick reader couldn't read and the better one never had, as a sleeping lamp keeps it from
    /// that one: once it is called it is read again. One that the better reader couldn't read either is given up.
    #[test]
    fn a_line_that_the_quick_reader_alone_could_not_read_is_read_again() {
        for (read, words) in [
            (Read::Words("Hey Lamp, what time is it?".into()), true),
            (Read::Nothing, false),
            (Read::Failed, false),
        ] {
            let unread = |by| {
                let mut unread = line(1, by, "x");
                (unread.words, unread.words_unknown) = (None, true);
                unread
            };
            let mut again = Again::default();
            again.over(unread(HeardBy::Nova), vec![1; 160], false);
            assert_eq!(again.judged(&verdict(1, true, true), false), None);
            let out = again.over(unread(HeardBy::Parakeet), vec![1; 160], false);
            assert_eq!((out.line.again, out.sound.len()), (None, 0));
            let coming = again.judged(&verdict(1, true, true), false).unwrap();
            assert_eq!(coming.line.again, Some(ReadAgain::Coming));
            assert_eq!(coming.sound.len(), 160);
            coming.line.check().unwrap();
            let failed = read == Read::Failed;
            let line = again.read("run-line-1", read, None).unwrap();
            line.check().unwrap();
            assert_eq!((line.words.is_some(), line.words_unknown), (words, failed));
        }
    }

    /// Speech to text broke off, so its words were early ones. Read whole, they are not; not read, they are.
    #[test]
    fn early_words_are_early_until_the_line_is_read_whole() {
        for (read, early) in [
            (Read::Words("Play some jazz.".into()), false),
            (Read::Failed, true),
        ] {
            let mut again = Again::default();
            let mut first = line(1, HeardBy::Parakeet, "Play some");
            first.sound.as_mut().unwrap().early = true;
            again.over(first, vec![1; 160], false);
            let coming = again.judged(&verdict(1, true, false), false).unwrap();
            assert!(coming.line.sound.unwrap().early);
            let line = again.read("run-line-1", read, None).unwrap();
            line.check().unwrap();
            assert_eq!(line.sound.unwrap().early, early);
        }
    }
}
