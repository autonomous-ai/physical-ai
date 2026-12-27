//! A sure opening call belongs to the sound, whichever reader writes the line.
//! Keep its position with this recording across the live and whole readings.
use crate::words::Word;
use pai_msgs::address::{GREETINGS, address};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

#[derive(Default, Clone)]
pub(crate) struct Address(Arc<Position>);

#[derive(Default)]
struct Position {
    name: OnceLock<u64>,
    timed: OnceLock<f64>,
    first_words: OnceLock<f64>,
    /// The words of the reading written last, each with its time.
    each: Mutex<Vec<Word>>,
}

impl Address {
    /// Even an interim reading can place speech before the call. For an
    /// untimed reader the end of that result is an upper bound.
    pub fn words(&self, heard: &crate::words::Heard) {
        if before_a_call(heard.words.split_whitespace()).is_some() && heard.to > 0.0 {
            let _ = self.0.first_words.set(heard.to);
        }
        self.timed(&heard.each);
    }

    /// A later reading can still date a word in the earlier sound.
    pub fn timed(&self, words: &[Word]) {
        let first = before_a_call(words.iter().map(|word| word.word.as_str())).map(|at| &words[at]);
        if let Some(first) = first.filter(|word| word.to > 0.0) {
            let _ = self.0.timed.set(first.to);
        }
    }

    /// At which word of `text` the name was heard, from zero. None unless the times are of these very words.
    pub fn word(&self, text: &str) -> Option<u16> {
        let at = *self.0.name.get()? as f64 / 1_000_000.0;
        let each = self.0.each.lock().unwrap_or_else(PoisonError::into_inner);
        let each = words_of(text, &each)?;
        let word = each.iter().position(|word| word.to >= at);
        u16::try_from(word.or(each.len().checked_sub(1))?).ok()
    }

    /// Whether anything stands before the name in `text`. Its own word times say so where it has them: what an earlier
    /// reading had there can be gone from this one. Without them, what any reading of the sound had.
    pub fn words_before_name_in(&self, text: &str) -> bool {
        let Some(at) = self.0.name.get() else {
            return false;
        };
        let each = self.0.each.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(each) = words_of(text, &each) else {
            return self.words_before_name();
        };
        let first = before_a_call(each.iter().map(|word| word.word.as_str())).map(|at| &each[at]);
        first.is_some_and(|first| first.to <= said_from(*at))
    }

    pub fn words_before_name(&self) -> bool {
        let Some(at) = self.0.name.get() else {
            return false;
        };
        [self.0.first_words.get(), self.0.timed.get()]
            .into_iter()
            .flatten()
            .any(|&to| to <= said_from(*at))
    }

    /// Only the first call opens the line. Rising and final reports name the same sound.
    pub fn heard(&self, offset_us: u64) -> bool {
        self.0.name.set(offset_us).is_ok()
    }

    pub fn write(&self, text: &str, each: &[Word]) -> String {
        self.live(text, each, &[])
    }

    pub fn live(&self, text: &str, each: &[Word], after: &[Word]) -> String {
        *self.0.each.lock().unwrap_or_else(PoisonError::into_inner) = each.to_vec();
        let Some(&at) = self.0.name.get() else {
            return text.to_owned();
        };
        if self.words_before_name() {
            return text.to_owned();
        }
        let at = at as f64 / 1_000_000.0;
        // The detector dates the sound, not a word boundary. Never use its time or a word
        // found later in the request to decide how much of the request to remove.
        if text
            .split_whitespace()
            .any(|w| plain(w).eq_ignore_ascii_case("Lamp"))
        {
            return text.to_owned();
        }
        if let Some(range) = address(text) {
            let mut written = text.to_owned();
            written.replace_range(range, "Lamp");
            return written;
        }
        // Sometimes the whole greeting became a single word. Only consider that one
        // isolated opening, and require the reader to put the boundary there too.
        let mut words = text.split_whitespace();
        let Some(first) = words.next() else {
            return text.to_owned();
        };
        if let Some(word) = each.first().filter(|w| w.word == first)
            && word.from >= at
        {
            return format!("Hey Lamp, {text}");
        }
        if GREETINGS.contains(&plain(first).to_ascii_lowercase().as_str())
            || !first.ends_with([',', '.', '!', '?', '，', '。', '！', '？'])
        {
            return text.to_owned();
        }
        let Some(next) = words.next() else {
            return text.to_owned();
        };
        let aligned = if let [one, two, ..] = each {
            one.word == first && two.word == next && one.from < at && at <= two.from
        } else {
            after.first().is_some_and(|w| {
                !plain(next).is_empty() && plain(next).eq_ignore_ascii_case(plain(&w.word))
            })
        };
        if !aligned {
            return text.to_owned();
        }
        let rest = text.trim_start()[first.len()..].trim_start();
        format!("Hey Lamp, {rest}")
    }
}

/// The times of the words of `text`, if `each` begins with these very words: a live reading can have more that may still change.
fn words_of<'a>(text: &str, each: &'a [Word]) -> Option<&'a [Word]> {
    let each = each.get(..text.split_whitespace().count())?;
    let read = each.iter().map(|word| word.word.as_str());
    (!each.is_empty() && text.split_whitespace().eq(read)).then_some(each)
}

/// From when on, in seconds, a name heard at `at` can have been said.
fn said_from(at: u64) -> f64 {
    at.saturating_sub(pai_msgs::NameHeard::SAID_BEFORE_US) as f64 / 1_000_000.0
}

/// Which of `words` is the first that is no call's own greeting: a slow "Hey" is part of the call, not speech before it.
/// One that another greeting follows was said to somebody before ("Hello? Hi, Mom!").
fn before_a_call<'a>(words: impl Iterator<Item = &'a str>) -> Option<usize> {
    let greets = |word: &str| GREETINGS.contains(&plain(word).to_lowercase().as_str());
    let mut said = words
        .enumerate()
        .filter(|(_, word)| !plain(word).is_empty());
    let (at, first) = said.next()?;
    if !greets(first) {
        return Some(at);
    }
    let (next, word) = said.next()?;
    Some(if greets(word) { at } else { next })
}

fn plain(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call() -> Address {
        let name = Address::default();
        assert!(name.heard(800_000));
        assert!(!name.heard(1_900_000));
        name
    }

    fn timed(text: &str) -> Vec<Word> {
        text.split_whitespace()
            .enumerate()
            .map(|(i, w)| Word {
                word: w.into(),
                from: i as f64 * 0.4,
                to: (i + 1) as f64 * 0.4,
            })
            .collect()
    }

    #[test]
    fn an_earlier_word_can_arrive_after_the_call() {
        let address = Address::default();
        address.heard(3_000_000);
        assert!(!address.words_before_name());
        let words = "Hey Lee, what time is it, hey mom?";
        let each = timed(words);
        address.timed(&each);
        assert!(address.words_before_name());
        assert_eq!(address.write(words, &each), words);
    }

    /// "10. Hey, ma'am. It's late." was read again as "Hey, ma'am. It's late.": the last reading has nothing there (28 Dec).
    #[test]
    fn a_word_that_the_last_reading_has_no_more_stands_before_nothing() {
        let each = |text: &str, from: f64| -> Vec<Word> {
            let mut each = timed(text);
            for word in &mut each {
                (word.from, word.to) = (word.from + from, word.to + from);
            }
            each
        };
        let address = Address::default();
        address.heard(1_183_000);
        let (first, last) = ("10. Hey, ma'am. It's late.", "Hey, ma'am. It's late.");
        address.timed(&each(first, 0.2));
        address.write(first, &each(first, 0.2));
        assert!(address.words_before_name_in(first));
        address.write(last, &each(last, 0.6));
        assert!(!address.words_before_name_in(last));
        address.write(last, &[]);
        assert!(address.words_before_name_in(last), "without times: as it was heard");
    }

    /// The word is that of the very words asked of: those of a live reading that are settled, or of the whole one.
    #[test]
    fn the_name_is_placed_in_the_words_that_were_read_last() {
        let address = Address::default();
        let words = "Seven minutes for rice. Hey ma'am, make it green.";
        address.write(words, &timed(words));
        assert_eq!(address.word(words), None, "nobody called");
        address.heard(2_100_000);
        assert_eq!(address.word(words), Some(5));
        assert_eq!(
            address.word("Seven minutes for rice. Hey ma'am,"),
            Some(5)
        );
        assert_eq!(address.word("Seven minutes for rice."), Some(3));
        assert_eq!(address.word("Eleven minutes for rice. Hey ma'am,"), None);
        assert_eq!(address.word(&format!("{words} Please.")), None);
        address.write(words, &[]);
        assert_eq!(address.word(words), None, "no times");
    }

    /// What somebody said to a person or into a telephone before that is no call's own greeting.
    #[test]
    fn a_word_before_the_greeting_is_speech_before_the_name() {
        for text in [
            "Hello? Hi, Mom! How are you?",
            "Okay. Hey, Liam, come here.",
            "Um. Hey, man, good to see you.",
        ] {
            let each: Vec<Word> = (text
                .split_whitespace()
                .zip([0.0, 1.3, 1.5, 1.8, 2.0, 2.2, 2.4]))
            .map(|(word, from)| Word {
                word: word.into(),
                from,
                to: from + 0.2,
            })
            .collect();
            let address = Address::default();
            address.heard(1_500_000);
            address.timed(&each);
            assert!(address.words_before_name(), "{text}");
            assert_eq!(address.write(text, &each), text);
        }
    }

    #[test]
    fn a_slow_greeting_is_no_speech_before_the_name() {
        let word = |word: &str, from, to| Word {
            word: word.into(),
            from,
            to,
        };
        let result = |words: &str, to, each| crate::words::Heard {
            words: words.into(),
            each,
            r#final: false,
            asked_for: false,
            from: 0.0,
            to,
        };
        // Two calls of 27 Dec: the name began 0.64 and 0.6 s into the line, and "Hey" was over by then.
        let text = "Hey, ma'am. Make your light green.";
        let each = [
            word("Hey,", 0.0, 0.1),
            word("ma'am.", 0.5, 0.9),
            word("Make", 1.1, 1.3),
        ];
        let slow = Address::default();
        slow.heard(642_000);
        slow.words(&result("Hey", 0.1, vec![]));
        slow.words(&result(text, 1.9, each.to_vec()));
        assert!(!slow.words_before_name());
        assert_eq!(slow.write(text, &each), "Hey, Lamp. Make your light green.");
        // With a word more it is somebody's speech, with times or without.
        let before = [word("Hey,", 0.0, 0.1), word("Lee.", 0.1, 0.4)];
        for each in [before.to_vec(), vec![]] {
            let earlier = Address::default();
            earlier.heard(1_800_000);
            earlier.words(&result("Hey, Lee.", 0.4, each));
            assert!(earlier.words_before_name());
        }
    }

    #[test]
    fn only_the_call_changes() {
        let text = "Hey Lynn, tell Lynn  it's 10 AM.";
        assert_eq!(Address::default().write(text, &timed(text)), text);
        assert_eq!(
            call().write(text, &timed(text)),
            "Hey Lamp, tell Lynn  it's 10 AM."
        );
        assert_eq!(call().write(text, &[]), "Hey Lamp, tell Lynn  it's 10 AM.");
        assert_eq!(
            call().live(text, &[], &timed("Tell Lynn")),
            "Hey Lamp, tell Lynn  it's 10 AM."
        );
    }

    #[test]
    fn a_pause_before_the_name_keeps_the_greeting_once() {
        let text = "Hey Lynn, call Lynn.";
        let mut each = timed(text);
        each[0].to = 0.2;
        assert_eq!(call().write(text, &each), "Hey Lamp, call Lynn.");
        assert_eq!(call().write("Hey Lynn,", &each), "Hey Lamp,");
    }

    #[test]
    fn a_late_report_or_a_clipped_second_stream_cannot_remove_their_words() {
        let late = Address::default();
        late.heard(1_800_000);
        for (text, suffix, expected) in [
            (
                "Hey Lynn, don't turn the light off.",
                "turn the light off",
                "Hey Lamp, don't turn the light off.",
            ),
            (
                "Hey Lynn, what is the time?",
                "the time",
                "Hey Lamp, what is the time?",
            ),
            (
                "Hey Lynn, tell Lynn it's ten.",
                "Lynn, tell Lynn",
                "Hey Lamp, tell Lynn it's ten.",
            ),
            (
                "Hey, ma'am. How many kilometers?",
                "kilometers",
                "Hey, Lamp. How many kilometers?",
            ),
            (
                "Hey, Lamp. How many legs?",
                "legs",
                "Hey, Lamp. How many legs?",
            ),
            (
                "a new lamp for the living room",
                "living room",
                "a new lamp for the living room",
            ),
            (
                "Hey Lynn don't turn it off",
                "turn it off",
                "Hey Lynn don't turn it off",
            ),
            ("Can we go home?", "home", "Can we go home?"),
        ] {
            assert_eq!(late.write(text, &timed(text)), expected);
            assert_eq!(late.live(text, &[], &timed(suffix)), expected);
        }
    }

    #[test]
    fn a_reader_can_join_the_name_or_leave_it_out() {
        let text = "Halen! Đèn ơi!";
        let timed_words = timed("Hey Lamp! Đèn ơi!");
        for end in [0, 1] {
            let mut each = timed_words[2..].to_vec();
            if end == 1 {
                each.insert(
                    0,
                    Word {
                        word: "Halen!".into(),
                        from: 0.0,
                        to: 0.8,
                    },
                );
            }
            let text = if end == 1 { text } else { "Đèn ơi!" };
            assert_eq!(call().write(text, &each), "Hey Lamp, Đèn ơi!");
        }
    }
}
