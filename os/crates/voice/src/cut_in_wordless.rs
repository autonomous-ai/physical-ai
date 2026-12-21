//! The lamp's old question after a cut-in that ended its answer with no
//! words (the first builder on #4710, 2 Nov). The question itself, asked
//! with `PAI_CUT_IN_WORDLESS_ASKS=on`, is removed: the simple call
//! (`PAI_SIMPLE_CALL=on`, the product's) had it off, so no lamp asked it.
//!
//! [`LINE`] stays because a thread or an intro may still hold it as the
//! lamp's words, and the onboarding intro and the translations read it.

/// What the lamp said when a cut-in ended its answer with no words: a
/// polite opener first, so the person hears that the lamp was cut off by a
/// sound, not that it simply stopped (the memory owner, 4 Nov: "'Did
/// someone say something?' is not enough"). "Um" is spelled as a word so
/// speech says it, and commas, never a dash, as the other rendered-ahead
/// lines have.
pub const LINE: &str = "Um, excuse me, did anyone say something?";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_short_and_asks() {
        assert!(LINE.starts_with("Um, excuse me,"));
        assert!(LINE.ends_with('?'));
        assert!(!LINE.contains(['—', '–']));
        assert!(LINE.split_whitespace().count() <= 7);
    }
}
