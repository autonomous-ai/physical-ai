//! What a forget about a thing goes by: every word of a subject, each found as a whole word, whatever its
//! case and accents, a plural as its singular. No sense is read out of the words: what stands in other
//! words is the model's to see (contract 0.105).
use crate::{
    days::{Error, Result},
    store::Person,
};
use unicode_normalization::UnicodeNormalization;

/// Only somebody the eyes know has things of their own to forget by subject.
pub(crate) fn known_only(person: &Person) -> Result<()> {
    match pai_msgs::known::is_person_id(person.as_str()) {
        true => Ok(()),
        false => Err(Error::new("bad_person", "only a known person's own")),
    }
}

/// `text` lower case, without accents, for a forget's match.
pub(crate) fn folded(text: &str) -> String {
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
pub(crate) fn has_word(words: &[&str], word: &str) -> bool {
    let word = singular(word);
    words.iter().any(|said| singular(said) == word)
}

/// `about` (each subject's words) folded, the empty words and subjects
/// left out.
pub(crate) fn subjects_of(about: &[Vec<String>]) -> Vec<Vec<String>> {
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

/// Whether `text` has every word of one of `subjects`.
pub(crate) fn about_any(subjects: &[Vec<String>], text: &str) -> bool {
    let text = folded(text);
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    subjects
        .iter()
        .any(|subject| subject.iter().all(|word| has_word(&words, word)))
}

impl crate::days::Days {
    /// What else is written on the matching kept lines. The talk judges whether
    /// the extra words are another fact. The numbers are recall's global ones.
    pub(crate) fn together(
        &self,
        subjects: &[Vec<String>],
    ) -> rusqlite::Result<Vec<(u64, String)>> {
        let mut statement = self.db.prepare(
            "SELECT rid,text FROM entries WHERE person=?1 AND active=1 AND kind='kept' ORDER BY rid",
        )?;
        let mut rows = statement.query([Person::EVERYONE])?;
        let mut found = Vec::new();
        while let Some(row) = rows.next()? {
            let text: String = row.get(1)?;
            let line = folded(&text);
            let words: Vec<_> = line
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .collect();
            let mut matched = false;
            let whole = subjects.iter().any(|subject| {
                if !subject.iter().all(|w| has_word(&words, w)) {
                    return false;
                }
                matched = true;
                let asked: Vec<_> = subject.iter().map(String::as_str).collect();
                words.iter().all(|w| has_word(&asked, w))
            });
            if matched && !whole {
                found.push((row.get(0)?, text));
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subject_is_found_by_its_whole_words_alone() {
        let subject = |words: &[&str]| subjects_of(&[words.iter().map(|&w| w.into()).collect()]);
        for (words, text, found) in [
            (&["party"][..], "The parties are on Friday.", true),
            (&["recheck", "party"], "The party is for the recheck.", true),
            (&["recheck", "party"], "The party is on Friday.", false),
            (&["art"], "The party is on Friday.", false),
            (&["Đà", "Nẵng"], "they said: da nang in May", true),
            (&["allergy"], "They are allergic to nuts.", false),
        ] {
            assert_eq!(about_any(&subject(words), text), found, "{words:?}: {text}");
        }
        assert!(subject(&[" ", ""]).is_empty());
    }
}
