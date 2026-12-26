//! Words cut into the pieces that go to the voice's service one by one, so that the first is heard
//! while the rest is still being written: sentences, and of the first the first few words.
//!
//! Nothing is changed: the pieces together are the words as given.

/// The first piece goes once this many words have come, where no sentence ended before: as the old
/// voice does it, since a longer one is heard later.
pub const FIRST_WORDS: usize = 4;

/// What goes to the voice's service by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub words: String,
    /// Its sentence goes on in the next one: these are only the first words of it.
    pub goes_on: bool,
}

/// The words of one ask, as they come.
#[derive(Debug, Default)]
pub struct Cut {
    pending: String,
    words: usize,
    begun: bool,
}

impl Cut {
    /// More words came: the pieces that are whole with them.
    pub fn words(&mut self, more: &str) -> Vec<Piece> {
        more.chars().filter_map(|c| self.next(c)).collect()
    }

    /// No more words come: what is left, if there is anything to say in it.
    pub fn rest(&mut self) -> Option<Piece> {
        let words = std::mem::take(&mut self.pending);
        (!words.trim().is_empty()).then_some(Piece {
            words,
            goes_on: false,
        })
    }

    /// A piece ends at the space after it, so that "3.5" stays whole.
    fn next(&mut self, c: char) -> Option<Piece> {
        let before = self.pending.chars().next_back();
        self.pending.push(c);
        let before = before.filter(|before| c.is_whitespace() && !before.is_whitespace())?;
        self.words += 1;
        let sentence = matches!(before, '.' | '!' | '?' | '。' | '！' | '？');
        if !sentence && (self.begun || self.words < FIRST_WORDS) {
            return None;
        }
        self.begun = true;
        Some(Piece {
            words: std::mem::take(&mut self.pending),
            goes_on: !sentence,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(text: &str, at_once: usize) -> Vec<Piece> {
        let mut cut = Cut::default();
        let chars: Vec<char> = text.chars().collect();
        let mut pieces: Vec<Piece> = chars
            .chunks(at_once)
            .flat_map(|some| cut.words(&some.iter().collect::<String>()))
            .collect();
        pieces.extend(cut.rest());
        pieces
    }

    fn pieces(text: &str, at_once: usize) -> Vec<String> {
        let pieces = cut(text, at_once).into_iter();
        pieces.map(|piece| piece.words).collect()
    }

    /// The first words of a sentence are no sentence, and the piece says so.
    #[test]
    fn only_the_first_words_of_a_longer_sentence_go_on() {
        for (text, on) in [
            (
                "I am watching your desk again. Good.",
                vec![true, false, false],
            ),
            ("I am watching it. Good.", vec![false, false]),
            ("Yes. I am watching your desk again.", vec![false, false]),
        ] {
            let goes_on: Vec<_> = cut(text, 1).iter().map(|piece| piece.goes_on).collect();
            assert_eq!(goes_on, on, "{text}");
        }
    }

    #[test]
    fn sentences_and_the_first_words_however_the_words_come() {
        for at_once in [1, 3, 1_000] {
            let of = |text| pieces(text, at_once);
            assert_eq!(
                of("It is warm and sunny in Hanoi today. Take a hat! It is 3.5 km."),
                [
                    "It is warm and ",
                    "sunny in Hanoi today. ",
                    "Take a hat! ",
                    "It is 3.5 km."
                ]
            );
            // A short first sentence is the first piece.
            assert_eq!(of("Noon.  And then?"), ["Noon. ", " And then?"]);
            assert_eq!(of("你好。 今天很暖和。"), ["你好。 ", "今天很暖和。"]);
            assert!(of("").is_empty() && of(" \n ").is_empty());
        }
    }
}
