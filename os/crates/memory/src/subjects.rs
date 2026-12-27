//! What a forget about a thing goes by: every word of a subject, each found as a whole word, whatever its
//! case and accents, a plural as its singular. No sense is read out of the words: what stands in other
//! words is the model's to see (contract 0.105).
use crate::{
    days::{Error, Result},
    store::Person,
};
pub(crate) use pai_msgs::thought_forget::{about_any, folded, has_word, subjects_of};

/// Only somebody the eyes know has things of their own to forget by subject.
pub(crate) fn known_only(person: &Person) -> Result<()> {
    match pai_msgs::known::is_person_id(person.as_str()) {
        true => Ok(()),
        false => Err(Error::new("bad_person", "only a known person's own")),
    }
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
