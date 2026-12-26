//! A sure opening call belongs to the sound, whichever reader writes the line.
//! Keep its position with this recording across the live and whole readings.
use crate::words::Word;
use pai_msgs::address::{GREETINGS, address};
use std::sync::{Arc, OnceLock};

#[derive(Default, Clone)]
pub(crate) struct Address(Arc<Position>);

#[derive(Default)]
struct Position {
    name: OnceLock<f64>,
    first_words: OnceLock<f64>,
}

impl Address {
    /// Even an interim reading can place speech before the call. For an
    /// untimed reader the end of that result is an upper bound.
    pub fn words(&self, heard: &crate::words::Heard) {
        if !heard.words.is_empty() {
            let to = heard.each.first().map_or(heard.to, |word| word.to);
            if to > 0.0 {
                let _ = self.0.first_words.set(to);
            }
        }
    }

    pub fn words_before(&self, offset_us: u64) -> bool {
        self.0
            .first_words
            .get()
            .is_some_and(|&to| to <= offset_us as f64 / 1_000_000.0)
    }

    /// Only the first call opens the line. Rising and final reports name the same sound.
    pub fn heard(&self, offset_us: u64) -> bool {
        self.0.name.set(offset_us as f64 / 1_000_000.0).is_ok()
    }

    pub fn write(&self, text: &str, each: &[Word]) -> String {
        self.live(text, each, &[])
    }

    pub fn live(&self, text: &str, each: &[Word], after: &[Word]) -> String {
        let Some(&at) = self.0.name.get() else {
            return text.to_owned();
        };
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
