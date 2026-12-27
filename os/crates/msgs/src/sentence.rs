//! Where a sentence of the lamp's own words begins and ends: one meaning for all who cut them, say them or take them up
//! again.

/// Whether a sentence ends with `c`, where a space or nothing comes after it.
pub fn ends_with(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '。' | '！' | '？')
}

/// Where the sentence begins that `words` are in at `at`, in bytes: one broken off there is taken up from here. At its
/// first letter, the next sentence's own beginning.
pub fn begins(words: &str, at: usize) -> usize {
    let ends = |(at, c): (usize, char)| {
        let after = at + c.len_utf8();
        // "3.5" is one word.
        (ends_with(c) && words[after..].starts_with(char::is_whitespace)).then_some(after)
    };
    let from = (words[..at].char_indices().rev())
        .find_map(ends)
        .unwrap_or(0);
    words.len() - words[from..].trim_start().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_begins_after_the_mark_that_ended_the_one_before() {
        let words = "It rained, all day. At 3.5 degrees, or 4! Then snow";
        let begins = |of: &str| begins(words, words.find(of).unwrap());
        assert_eq!(begins("all"), 0);
        assert_eq!(begins("At"), 20);
        assert_eq!(begins("degrees"), 20);
        assert_eq!(begins("or"), 20);
        assert_eq!(begins("snow"), words.find("Then").unwrap());
        assert_eq!(super::begins("", 0), 0);
    }
}
