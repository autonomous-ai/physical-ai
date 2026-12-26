//! A sure opening call belongs to the sound, whichever reader writes the line.
//! Keep its position with this recording across the live and whole readings.
use crate::words::Word;
use pai_msgs::NameHeard;
use std::sync::{Arc, OnceLock};

#[derive(Default, Clone)]
pub(crate) struct Address(Arc<OnceLock<f64>>);

impl Address {
    /// Only the first call opens the line. Rising and final reports name the same sound.
    pub fn heard(&self, offset_us: u64) -> bool {
        self.0.set(offset_us as f64 / 1_000_000.0).is_ok()
    }

    pub fn write(&self, text: &str, each: &[Word]) -> String {
        self.live(text, each, &[])
    }

    pub fn live(&self, text: &str, each: &[Word], after: &[Word]) -> String {
        let Some(&at) = self.0.get() else {
            return text.to_owned();
        };
        let words: Vec<_> = text.split_whitespace().collect();
        // Times must belong to this transcript. An interim result can already follow the settled words.
        let timed = each
            .get(..words.len())
            .filter(|each| each.iter().zip(&words).all(|(w, t)| w.word == *t));
        let span = if let Some(each) = timed.filter(|s| !s.is_empty()) {
            interval(each, at)
        } else {
            following(&words, after).map(|end| 0..end)
        };
        let Some(span) = span else {
            return text.to_owned();
        };
        let offset = |i: usize| {
            words.get(i).map_or(text.len(), |s: &&str| {
                s.as_ptr() as usize - text.as_ptr() as usize
            })
        };
        let (before, rest) = (&text[..offset(span.start)], &text[offset(span.end)..]);
        // A pause may have put the greeting before the name's interval.
        let name = if before.is_empty() {
            "Hey Lamp"
        } else {
            "Lamp"
        };
        let join = if rest.is_empty() { "" } else { ", " };
        format!("{before}{name}{join}{rest}")
    }
}

/// The detector dates a hearing to the sound, even when its report is late.
/// Cut on a word boundary, never inside the next word.
fn interval(each: &[Word], at: f64) -> Option<std::ops::Range<usize>> {
    let from = at - NameHeard::SAID_BEFORE_US as f64 / 1_000_000.0;
    let start = each.iter().position(|word| word.to > from)?;
    let end = each
        .iter()
        .enumerate()
        .skip(start)
        .take_while(|(_, word)| word.from < at)
        .min_by(|(_, a), (_, b)| (a.to - at).abs().total_cmp(&(b.to - at).abs()))
        .map_or(start, |(i, _)| i + 1);
    Some(start..end)
}

/// One reader has no word times. The other began at the call. Keep the first
/// word they agree followed it, and the original spelling of everything from there.
fn following(words: &[&str], after: &[Word]) -> Option<usize> {
    let plain = |word: &str| {
        word.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let first = plain(&after.first()?.word);
    if first.is_empty() {
        return None;
    }
    words.iter().position(|w| plain(w) == first)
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
        assert_eq!(call().write(text, &[]), text);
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
        assert_eq!(call().write("Hey Lynn,", &each), "Hey Lamp");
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
