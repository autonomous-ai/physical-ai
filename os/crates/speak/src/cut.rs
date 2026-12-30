//! Words cut into the pieces that go to the voice's service one by one, so that the first is heard
//! while the rest is still being written: sentences, and of the first the first few words.
//!
//! Nothing is changed: the pieces together are the words as given.

use pai_msgs::VoiceSaying;

/// The first piece goes once this many words have come, where no sentence ended before: as the old
/// voice does it, since a longer one is heard later.
pub const FIRST_WORDS: usize = 4;

/// The words of one ask, as they come.
#[derive(Debug, Default)]
pub struct Cut {
    pending: String,
    words: usize,
    begun: bool,
}

impl Cut {
    /// More words came: the pieces that are whole with them.
    pub fn words(&mut self, more: &str) -> Vec<String> {
        more.chars().filter_map(|c| self.next(c)).collect()
    }

    /// No more words come for now: what is left, if there is anything to say in it. It is a piece as any other, so what follows it
    /// is no first one: behind "Done" the next sentence was cut after its third word. Spaces alone stay held, as words may
    /// still follow them and are counted after them.
    pub fn rest(&mut self) -> Option<String> {
        let some = !self.pending.trim().is_empty();
        self.begun |= some;
        some.then(|| std::mem::take(&mut self.pending))
    }

    /// Nobody brings the rest any more: what is left if it is a sentence, whole but for the space after it.
    pub fn last_sentence(&mut self) -> Option<String> {
        let whole = self.pending.trim_end().ends_with(Self::sentence_end);
        self.rest().filter(|_| whole)
    }

    pub(crate) fn sentence_end(c: char) -> bool {
        VoiceSaying::ends_a_sentence(c)
    }

    /// A piece ends at the space after it, so that "3.5" stays whole.
    fn next(&mut self, c: char) -> Option<String> {
        let before = self.pending.chars().next_back();
        self.pending.push(c);
        let before = before.filter(|before| c.is_whitespace() && !before.is_whitespace())?;
        self.words += 1;
        let sentence = Self::sentence_end(before);
        if !sentence && (self.begun || self.words < FIRST_WORDS) {
            return None;
        }
        self.begun = true;
        Some(std::mem::take(&mut self.pending))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(text: &str, at_once: usize) -> Vec<String> {
        let mut cut = Cut::default();
        let chars: Vec<char> = text.chars().collect();
        let mut pieces: Vec<String> = chars
            .chunks(at_once)
            .flat_map(|some| cut.words(&some.iter().collect::<String>()))
            .collect();
        pieces.extend(cut.rest());
        pieces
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

    /// What was held is said, as its writer says that it is whole for now: that was the first piece, and the next sentence is one.
    #[test]
    fn what_follows_the_held_words_is_cut_by_sentences_alone() {
        let next = "The lamp on your desk is warm now. ";
        let mut cut = Cut::default();
        assert!(cut.words("Done ").is_empty());
        assert_eq!(cut.rest().as_deref(), Some("Done "));
        assert_eq!(cut.words(next), [next]);
        // Nothing was held: the first words are still to come.
        let mut cut = Cut::default();
        assert_eq!(cut.rest(), None);
        assert_eq!(cut.words(next), ["The lamp on your ", "desk is warm now. "]);
    }

    /// The mind says the rest of a cut answer from where the voice would have begun its sentence once more: the pieces since the
    /// last one that ends a sentence.
    #[test]
    fn the_mind_finds_a_broken_sentence_where_the_voice_does() {
        for text in [
            "It is warm and sunny in Hanoi today. Take a hat! It is 3.5 km, by the lake.",
            "Noon.  And then? Oil, then clay; then glass",
            "Dầu… rồi đất sét, rồi kính. Hết rồi.",
            "你好。 今天很暖和，是吗？ 是。",
        ] {
            let (mut at, mut begins) = (0, 0);
            for piece in pieces(text, 1_000) {
                for (word, _) in (piece.char_indices()).filter(|(place, c)| {
                    !c.is_whitespace()
                        && (*place == 0 || piece[..*place].ends_with(char::is_whitespace))
                }) {
                    let sentence = text.len() - text[begins..].trim_start().len();
                    let found = VoiceSaying::sentence_begins(text, at + word);
                    assert_eq!(found, sentence, "{text:?} at {}", at + word);
                }
                at += piece.len();
                if piece.trim_end().ends_with(Cut::sentence_end) {
                    begins = at;
                }
            }
            assert_eq!(at, text.len());
        }
    }
}
