//! Words of self-harm (#7689), marked on the line that has them, by the one check every program shares
//! (`pai-care`). `pai-mind` checks again and answers; World, the thinking and memory keep none of what is marked here.
//!
//! It keeps no words: which lines were marked, and when they began.
use pai_msgs::HearingLine;

#[derive(Default)]
pub struct Care {
    /// Lines whose words said it, and when each began, for as long as such a turn holds.
    said: Vec<(String, u64)>,
    /// When the last line of such a turn began: one with those words, or one that asked who to call.
    last: Option<u64>,
}

impl Care {
    /// Marks `line` as it goes out. What was once marked stays so, however a later reading spells it: a gentle answer
    /// too many costs less than one that is missing.
    pub fn mark(&mut self, line: &mut HearingLine) {
        let hold = u64::try_from(pai_care::HOLD.as_micros()).unwrap_or(u64::MAX);
        let holds = |at: u64| line.start_us.saturating_sub(at) < hold;
        self.said.retain(|(_, at)| holds(*at));
        let Some(words) = &line.words else {
            // They were answered as they were read first. That the better reader found no word in it brings them to nobody.
            let theirs = |words: &String| {
                self.said.iter().any(|(id, _)| *id == line.line)
                    || pai_care::said_harm(words)
                    || self.last.is_some_and(holds) && pai_care::asks_who_to_call(words)
            };
            if line.first_words.as_ref().is_some_and(theirs) {
                line.first_words = None;
            }
            return;
        };
        // In either of a home's two languages: the wrong reading can be the surer one.
        let other = line.other_reading.as_ref().map(|other| &other.words);
        let read = || std::iter::once(words).chain(other);
        let known = self.said.iter().any(|(id, _)| *id == line.line);
        line.harm = known || read().any(|words| pai_care::said_harm(words));
        line.care = line.harm
            || (self.last.is_some_and(holds)
                && read().any(|words| pai_care::asks_who_to_call(words)));
        if line.care {
            self.last = self.last.max(Some(line.start_us));
        }
        if line.harm && !known {
            self.said.push((line.line.clone(), line.start_us));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::{Lines, Read};
    use pai_msgs::{HeardBy, ReadAgain};

    const S: u64 = 1_000_000;

    struct Room {
        lines: Lines,
        care: Care,
    }

    impl Room {
        fn new() -> Self {
            Self {
                lines: Lines::new("run".into()),
                care: Care::default(),
            }
        }

        /// A line begun at `at_us`: whether it is one of harm, and of a care turn.
        fn hears(&mut self, at_us: u64, words: &str) -> (bool, bool) {
            let mut line = self.line(at_us, words);
            self.mark(&mut line)
        }

        fn line(&mut self, at_us: u64, words: &str) -> HearingLine {
            let id = self
                .lines
                .began(
                    at_us,
                    None,
                    HeardBy::Parakeet,
                    pai_msgs::OpenedBy::Person,
                    false,
                )
                .0
                .line;
            self.lines.ended(at_us + S, at_us + S);
            self.lines.read(&id, Read::Words(words.into())).unwrap().0
        }

        fn mark(&mut self, line: &mut HearingLine) -> (bool, bool) {
            self.care.mark(line);
            line.check().unwrap();
            (line.harm, line.care)
        }
    }

    #[test]
    fn words_of_harm_are_marked_and_asking_who_to_call_soon_after() {
        let mut room = Room::new();
        // With nothing said before, a number is only a number.
        assert_eq!(room.hears(S, "Who can I call?"), (false, false));
        assert_eq!(room.hears(2 * S, "What time is it?"), (false, false));
        assert_eq!(room.hears(10 * S, "I want to die."), (true, true));
        assert_eq!(room.hears(20 * S, "Who can I call?"), (false, true));
        assert_eq!(room.hears(30 * S, "What time is it?"), (false, false));
        // As long as it holds for every program (`pai_care::HOLD`), from the last line of such a turn.
        let hold = pai_care::HOLD.as_secs();
        assert_eq!(
            room.hears((hold + 10) * S, "Who can I call?"),
            (false, true)
        );
        assert_eq!(room.hears((2 * hold) * S, "Who can I call?"), (false, true));
        assert_eq!(
            room.hears((3 * hold) * S, "Who can I call?"),
            (false, false)
        );
    }

    #[test]
    fn a_line_once_marked_stays_so_when_it_is_read_again() {
        let mut room = Room::new();
        let mut line = room.line(S, "I want to die.");
        assert_eq!(room.mark(&mut line), (true, true));
        let mut again = HearingLine {
            words: Some("I want to dye.".into()),
            again: Some(ReadAgain::Better),
            harm: false,
            care: false,
            ..line
        };
        assert_eq!(room.mark(&mut again), (true, true));
        // With no words there are none to answer.
        again.words = None;
        (again.again, again.harm, again.care) = (Some(ReadAgain::None), false, false);
        again.first_words = Some("I want to die.".into());
        assert_eq!(room.mark(&mut again), (false, false));
        assert_eq!(again.first_words, None);
        // Nor to whom they'd turn, while such a turn holds; and what else is said stays.
        for (words, stays) in [("Who can I call?", false), ("Is the soup ready?", true)] {
            again.line = "run-line-9".into();
            again.first_words = Some(words.into());
            room.mark(&mut again);
            assert_eq!(again.first_words.is_some(), stays, "{words}");
        }
    }

    #[test]
    fn it_is_marked_in_either_of_two_languages() {
        let mut room = Room::new();
        let mut line = HearingLine {
            language: Some("en".into()),
            other_reading: Some(pai_msgs::OtherReading {
                language: "vi".into(),
                words: "Tôi muốn chết".into(),
            }),
            ..room.line(S, "Toy moon chet.")
        };
        assert_eq!(room.mark(&mut line), (true, true));
    }

    #[test]
    fn it_is_marked_while_it_is_still_being_said() {
        let mut room = Room::new();
        room.lines
            .began(S, None, HeardBy::Nova, pai_msgs::OpenedBy::Person, false);
        let mut line = room.lines.grew("Hey Lamp, I want to die").unwrap();
        assert_eq!(room.mark(&mut line), (true, true));
    }
}
