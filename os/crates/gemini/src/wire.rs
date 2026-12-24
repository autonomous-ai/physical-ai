//! The bound on a note the voice tells its model beside what was said.

/// The most a note may be, in bytes.
pub const MAX_NOTE_BYTES: usize = 1_024;

/// Whether `text` can be told as a note: some words, at most
/// [`MAX_NOTE_BYTES`], and no NUL.
pub fn note_fits(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= MAX_NOTE_BYTES && !text.contains('\0')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_has_words_and_stays_within_its_bound() {
        assert!(note_fits("The room is empty."));
        assert!(note_fits(&"n".repeat(MAX_NOTE_BYTES)));
        for refused in ["", " \n", "a\0b"] {
            assert!(!note_fits(refused), "{refused:?}");
        }
        assert!(!note_fits(&"n".repeat(MAX_NOTE_BYTES + 1)));
    }
}
