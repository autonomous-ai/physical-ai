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
    /// What sounded most like the name, sure or not: how much, and its first sign, in seconds.
    like: Mutex<Option<(f32, f64)>>,
    /// The newest live reading and the whole one, as they were written, with the times of their words.
    live: Mutex<Timed>,
    whole: Mutex<Timed>,
}

type Timed = Option<(String, Vec<Word>)>;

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

    pub fn words_before_name(&self) -> bool {
        let Some(at) = self.0.name.get() else {
            return false;
        };
        let from = at.saturating_sub(pai_msgs::NameHeard::SAID_BEFORE_US);
        [self.0.first_words.get(), self.0.timed.get()]
            .into_iter()
            .flatten()
            .any(|&to| to <= from as f64 / 1_000_000.0)
    }

    /// Something was heard that is like the name by `score`, its first sign at `offset_us`.
    pub fn sounded(&self, score: f32, offset_us: u64) {
        let mut like = self.0.like.lock().unwrap_or_else(PoisonError::into_inner);
        if like.is_none_or(|(was, _)| score > was) {
            *like = Some((score, offset_us as f64 / 1_000_000.0));
        }
    }

    /// Which of `words` that began in; none where nothing was like the name, or the reading of these words has no times.
    pub fn word_of_the_sound(&self, words: &str) -> Option<u16> {
        let (_, at) = (*self.0.like.lock().unwrap_or_else(PoisonError::into_inner))?;
        let word = |read: &Mutex<Timed>| {
            let read = read.lock().unwrap_or_else(PoisonError::into_inner);
            let (_, each) = read.as_ref().filter(|(written, _)| written == words)?;
            // The first sign comes a moment after its word began, never before: "Hey, ma'am." is over by then for a reader
            // that is asked right behind it (5 of 44 calls in a talk; hear-m2 on #13006, 27 Dec).
            let said_before = pai_msgs::NameHeard::SAID_BEFORE_US as f64 / 1_000_000.0;
            (each.iter().rposition(|word| word.from <= at))
                .filter(|&n| at <= each[n].to + said_before)
        };
        u16::try_from(word(&self.0.live).or_else(|| word(&self.0.whole))?).ok()
    }

    /// Only the first call opens the line. Rising and final reports name the same sound.
    pub fn heard(&self, offset_us: u64) -> bool {
        self.0.name.set(offset_us).is_ok()
    }

    pub fn write(&self, text: &str, each: &[Word]) -> String {
        let written = self.with_its_name(text, each, &[]);
        keep(&self.0.whole, &written, each);
        written
    }

    pub fn live(&self, text: &str, each: &[Word], after: &[Word]) -> String {
        let written = self.with_its_name(text, each, after);
        keep(&self.0.live, &written, each);
        written
    }

    fn with_its_name(&self, text: &str, each: &[Word], after: &[Word]) -> String {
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

/// Keeps a reading, unless a name was written there for several words or a word has no time: nobody can say then which is which.
fn keep(read: &Mutex<Timed>, written: &str, each: &[Word]) {
    if !each.is_empty() && written.split_whitespace().count() == each.len() {
        let mut read = read.lock().unwrap_or_else(PoisonError::into_inner);
        *read = Some((written.to_owned(), each.to_vec()));
    }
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

    /// Which word a sound like the name began in goes by the times of the very reading that is told.
    #[test]
    fn a_sound_like_the_name_has_its_word_where_the_reader_has_times() {
        let words = "Yes. Hey, Lance. What time is it?";
        let each = timed(words);
        for (at_us, word) in [(100_000, 0), (900_000, 2), (810_000, 2), (3_000_000, 6)] {
            let address = Address::default();
            address.sounded(0.7, at_us);
            address.write(words, &each);
            assert_eq!(address.word_of_the_sound(words), Some(word), "{at_us}");
        }
        let address = Address::default();
        address.write(words, &each);
        assert_eq!(address.word_of_the_sound(words), None, "no such sound");
        // The one most like it counts, whichever came first.
        address.sounded(0.8, 900_000);
        address.sounded(0.6, 100_000);
        assert_eq!(address.word_of_the_sound(words), Some(2));
        assert_eq!(address.word_of_the_sound("Yes. Hey."), None, "not read so");
        // The live reading has other words, and the whole one is still known.
        let better = "Yes. Hey Lamp, what time is it?";
        address.live(better, &timed(better), &[]);
        assert_eq!(address.word_of_the_sound(better), Some(2));
        assert_eq!(address.word_of_the_sound(words), Some(2));
        let untimed = Address::default();
        untimed.sounded(0.8, 900_000);
        untimed.write(words, &[]);
        untimed.write(words, &each[..3]);
        assert_eq!(untimed.word_of_the_sound(words), None);
        untimed.sounded(0.9, 60_000_000);
        untimed.write(words, &each);
        assert_eq!(untimed.word_of_the_sound(words), None, "after them all");
    }
}
