//! Private handoff (contract 0.493) for one change of memory's forget mark. The words never go on a topic.
use pai_bus::Writer;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

/// The private service. Only its numeric receipt may be observed.
pub const SERVICE: &str = "thought/forget";
pub const TYPE: &str = "pai_msgs/ThoughtForget";
pub const CALLERS: &[Writer] = &[Writer::new("pai-memory.service", "pai-memory")];
pub const SERVER: &[Writer] = &[Writer::new("pai-thought.service", "root")];

/// Only the two opaque revisions and the folded subjects of the successful ask.
/// No Debug: this contains a person's words.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForgetChange {
    pub before: String,
    pub after: String,
    pub about: Vec<Vec<String>>,
}

impl ForgetChange {
    pub fn valid(&self) -> bool {
        let mark =
            |s: &str| !s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_hexdigit());
        mark(&self.before)
            && mark(&self.after)
            && self.before != self.after
            && !self.about.is_empty()
            && subjects_of(&self.about) == self.about
    }

    pub fn matches(&self, text: &str) -> bool {
        about_any(&self.about, text)
    }
}

/// `text` lower case, without accents, for a forget's match.
pub fn folded(text: &str) -> String {
    text.nfd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect::<String>()
        .replace(['đ', 'Đ'], "d")
        .to_lowercase()
}

/// `word` as its singular: "parties" is "party", "events" "event".
fn singular(word: &str) -> String {
    match word.strip_suffix("ies") {
        Some(stem) if !stem.is_empty() => format!("{stem}y"),
        _ => word
            .strip_suffix('s')
            .filter(|stem| !stem.is_empty())
            .unwrap_or(word)
            .to_owned(),
    }
}

/// Whether `word` is one of `words`, or its plural or singular.
pub fn has_word(words: &[&str], word: &str) -> bool {
    let word = singular(word);
    words.iter().any(|said| singular(said) == word)
}

/// `about` (each subject's words) folded, the empty words and subjects
/// left out.
pub fn subjects_of(about: &[Vec<String>]) -> Vec<Vec<String>> {
    about
        .iter()
        .map(|words| {
            words
                .iter()
                .map(|word| folded(word.trim()))
                .filter(|word| !word.is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|words| !words.is_empty())
        .collect()
}

/// `text`'s words, folded ([`folded`]), handed to `found`.
fn with_words<T>(text: &str, found: impl FnOnce(&[&str]) -> T) -> T {
    let text = folded(text);
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    found(&words)
}

/// Whether `text` has every word of one of `subjects`.
pub fn about_any(subjects: &[Vec<String>], text: &str) -> bool {
    with_words(text, |words| {
        subjects
            .iter()
            .any(|subject| subject.iter().all(|word| has_word(words, word)))
    })
}

/// Whether an exchange that a forget by `subjects` finds only with its `line` and the lamp's `reply`
/// read together is one the words can't tell: the line has some word of a subject, and neither it nor
/// the reply has all of one. "My pottery class is on Monday evenings." answered "... and yoga on
/// Thursday" and "I'm off to yoga tonight." answered "Enjoy the class!" are both so for [yoga, class]:
/// only the person can say whether they meant it, so it is asked of them and their line stays until
/// then; the lamp's reply goes, as it always has a word of the subject, the one the line lacks.
/// Each subject is read by itself.
pub fn unsure(subjects: &[Vec<String>], line: &str, reply: &str) -> bool {
    let both = format!("{line} {reply}");
    let found = |subject: &[Vec<String>]| has_any_word(subject, line) && about_any(subject, &both);
    !line_goes(subjects, line, reply) && subjects.chunks(1).any(found)
}

/// Whether a forget by `subjects` takes the person's `line` of an exchange with the lamp's `reply`: the
/// line has every word of a subject, or a word of one whose every word is in the reply ("I drive a
/// Volvo." answered "A blue Volvo, nice!", for [blue, volvo]). Each subject is read by itself.
pub fn line_goes(subjects: &[Vec<String>], line: &str, reply: &str) -> bool {
    let goes = |subject: &[Vec<String>]| {
        about_any(subject, line) || (has_any_word(subject, line) && about_any(subject, reply))
    };
    subjects.chunks(1).any(goes)
}

/// Whether `text` has any one word of any of `subjects`, found as [`about_any`] finds them.
pub fn has_any_word(subjects: &[Vec<String>], text: &str) -> bool {
    with_words(text, |words| {
        subjects.iter().flatten().any(|word| has_word(words, word))
    })
}
