//! A line the lamp says itself, word for word: a program writes it and no model is asked.

/// The opening of the walk's fixed lines, as the skill writes them.
const FIXED_OPENING: &str = "(Say only this, nothing before or after it: \"";

/// The exact words of one of the walk's fixed lines: `(Say only this,
/// nothing before or after it: "<words>")`, or the same with a trailer that
/// only forbids (` Do not ...)`, privacy's). The second route says them as
/// they are when its chat has not begun in time, rather than leaving the
/// walk's line unsaid (lamp-52e6, 28 Oct 16:42). Any other note (one that
/// asks the model to ask, wait or call) is none: it keeps the model path.
pub fn fixed_words(note: &str) -> Option<&str> {
    let rest = note.strip_prefix(FIXED_OPENING)?;
    let (words, trailer) = rest.split_once('"')?;
    let fixed = trailer == ")"
        || (trailer.starts_with(" Do not ") && trailer.ends_with(')') && !trailer.contains('"'));
    (fixed && !words.trim().is_empty()).then_some(words)
}

/// What marks one of the walk's own lines ([`own_line`]).
const OWN_MARK: &str = "(The lamp says this itself.) ";

/// A fixed line the walk says itself, never the model (#3769, lamp-52e6,
/// 30 Oct 08:22: given `how_you_sound`'s sentence prompt as a note, the
/// model said its own small talk, and the prompt still counted as played).
/// The second route says its words as they are and asks no chat
/// ([`own_words`]); the Live route's model still reads the fixed note after
/// the mark. A note not of the fixed form (an older file's) is left as it
/// is, the model's.
pub fn own_line(note: String) -> String {
    if fixed_words(&note).is_some() {
        format!("{OWN_MARK}{note}")
    } else {
        note
    }
}

/// `words` as one of the lamp's own lines ([`own_line`]): said as they are
/// and no chat asked. A skill's `text` while the model service refuses
/// (#4265); none for words a fixed line can't hold (a `"`).
pub fn said_as_is(words: &str) -> Option<String> {
    let line = format!("{FIXED_OPENING}{words}\")");
    fixed_words(&line).is_some().then(|| own_line(line))
}

/// The words of a line [`own_line`] marked, said as they are.
pub fn own_words(note: &str) -> Option<&str> {
    fixed_words(note.strip_prefix(OWN_MARK)?)
}
