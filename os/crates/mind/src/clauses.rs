//! Streamed model text cut into clauses, so the voice can say the first while the rest is still
//! being written. A clause ends at a sentence's stop (`.`, `!`, `?`, `…`) with whitespace after it,
//! at a line's end, or at a comma, semicolon or colon with whitespace after it once it has
//! [`CLAUSE_WORDS`] words. A stop is decided only once the whitespace after it has come, so `3.5`
//! split across two pieces is never cut. A list marker (`- `, `* `, `• `) at a clause's start is
//! taken out: the voice never says markup.

/// The fewest words a clause cut at a comma has.
pub const CLAUSE_WORDS: usize = 4;

/// Words whose `.` does not end a sentence.
const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "st", "jr", "sr", "vs", "etc", "prof", "e.g", "i.e",
];

#[derive(Debug, Default)]
pub struct Clauses {
    text: String,
}

impl Clauses {
    /// Adds text as it arrives; gives each clause it completed, trimmed, in order.
    pub fn push(&mut self, piece: &str) -> Vec<String> {
        self.text.push_str(piece);
        let mut done = Vec::new();
        while let Some(end) = self.cut() {
            let clause = unmarked(self.text[..end].trim());
            self.text.drain(..end);
            if !clause.is_empty() {
                done.push(clause);
            }
        }
        done
    }

    /// Whatever is left when the text ends.
    pub fn finish(&mut self) -> Option<String> {
        let rest = unmarked(std::mem::take(&mut self.text).trim());
        (!rest.is_empty()).then_some(rest)
    }

    /// Where the first whole clause ends, if one has.
    fn cut(&self) -> Option<usize> {
        let mut words = 0;
        let mut in_word = false;
        let mut chars = self.text.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            let end = at + c.len_utf8();
            if c.is_whitespace() {
                if in_word {
                    words += 1;
                }
                in_word = false;
                if c == '\n' && !self.text[..at].trim().is_empty() {
                    return Some(end);
                }
                continue;
            }
            in_word = true;
            let &(_, next) = chars.peek()?;
            if !next.is_whitespace() {
                continue;
            }
            match c {
                '.' if abbreviation(&self.text[..at]) => {}
                '.' | '!' | '?' | '…' => return Some(end),
                ',' | ';' | ':' if words + 1 >= CLAUSE_WORDS => return Some(end),
                _ => {}
            }
        }
        None
    }
}

fn abbreviation(before: &str) -> bool {
    let word = before
        .rsplit(char::is_whitespace)
        .next()
        .unwrap_or_default()
        .to_lowercase();
    ABBREVIATIONS.contains(&word.as_str())
}

fn unmarked(clause: &str) -> String {
    let mut clause = clause;
    for marker in ["- ", "* ", "• "] {
        if let Some(rest) = clause.strip_prefix(marker) {
            clause = rest.trim_start();
        }
    }
    clause.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(pieces: &[&str]) -> Vec<String> {
        let mut clauses = Clauses::default();
        let mut out: Vec<String> = pieces
            .iter()
            .flat_map(|piece| clauses.push(piece))
            .collect();
        out.extend(clauses.finish());
        out
    }

    #[test]
    fn sentences_and_long_clauses_are_cut_however_the_text_comes() {
        let whole =
            "Yes, I am standing up tall right now, and ready. It is 3.5 degrees! Mr. Lee said so";
        let want = [
            "Yes, I am standing up tall right now,",
            "and ready.",
            "It is 3.5 degrees!",
            "Mr. Lee said so",
        ];
        assert_eq!(cut(&[whole]), want);
        let by_char: Vec<String> = whole.chars().map(String::from).collect();
        let by_char: Vec<&str> = by_char.iter().map(String::as_str).collect();
        assert_eq!(cut(&by_char), want);
        assert_eq!(cut(&["It is 3.", "5 now. "]), ["It is 3.5 now."]);
    }

    #[test]
    fn a_short_clause_waits_and_markup_is_not_said() {
        assert_eq!(
            cut(&["Hi, there, how are you?"]),
            ["Hi, there, how are you?"]
        );
        assert_eq!(
            cut(&["This week:\n- One thing\n- Two things"]),
            ["This week:", "One thing", "Two things"]
        );
        assert_eq!(cut(&["   "]), Vec::<String>::new());
    }
}
