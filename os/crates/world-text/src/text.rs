//! A question's text that remembers where each piece of it came from, as it is put together: so the day's record can say it
//! beside the question, and what is said there can't differ from what was sent.
use serde::Serialize;

/// The world of now, which all facts are to come from.
pub const WORLD: &str = "world/state";
/// The lamp's own words: its pages and the ask itself.
pub const OURS: &str = "ours";
/// What `pai-thought` keeps itself of the day: what it was told, by whichever way, and what it did.
pub const OWN_LIST: &str = "pai-thought, its own list";

/// How many letters stand there from one source, in the text's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Source {
    pub from: &'static str,
    pub letters: usize,
}

/// Reads as the text it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    words: String,
    pieces: Vec<Source>,
    from: &'static str,
}

impl Text {
    /// Empty; what is put to it comes from `from` until another is named.
    pub fn new(from: &'static str) -> Self {
        Self {
            words: String::new(),
            pieces: Vec::new(),
            from,
        }
    }

    /// What is put to it from here on comes from `from`: a topic, or the program whose own words they are.
    pub fn now_from(&mut self, from: &'static str) -> &mut Self {
        self.from = from;
        self
    }

    pub fn push_str(&mut self, words: &str) {
        let letters = words.chars().count();
        if letters == 0 {
            return;
        }
        self.words.push_str(words);
        match self.pieces.last_mut().filter(|last| last.from == self.from) {
            Some(last) => last.letters += letters,
            None => self.pieces.push(Source {
                from: self.from,
                letters,
            }),
        }
    }

    /// Another text behind this one, each piece with its own source.
    pub fn append(&mut self, other: &Text) {
        let mut rest = other.words.as_str();
        for piece in &other.pieces {
            let end = (rest.char_indices().nth(piece.letters)).map_or(rest.len(), |(at, _)| at);
            let (words, behind) = rest.split_at(end);
            let before = std::mem::replace(&mut self.from, piece.from);
            self.push_str(words);
            (self.from, rest) = (before, behind);
        }
    }

    pub fn into_parts(self) -> (String, Vec<Source>) {
        (self.words, self.pieces)
    }
}

impl std::ops::Deref for Text {
    type Target = str;
    fn deref(&self) -> &str {
        &self.words
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_piece_is_counted_under_its_own_source_and_none_is_left_out() {
        let mut world = Text::new(WORLD);
        world.push_str("zwölf\n");
        world.push_str("");
        world.push_str("two\n");
        world.now_from("tasks/progress").push_str("three\n");
        let mut text = Text::new(OURS);
        text.push_str("Now:\n");
        text.append(&world);
        text.push_str("four");
        assert_eq!(&*text, "Now:\nzwölf\ntwo\nthree\nfour");
        let letters = text.chars().count();
        let (_, pieces) = text.into_parts();
        let told: Vec<_> = pieces.iter().map(|one| (one.from, one.letters)).collect();
        assert_eq!(
            told,
            [(OURS, 5), (WORLD, 10), ("tasks/progress", 6), (OURS, 4)]
        );
        assert_eq!(told.iter().map(|(_, n)| n).sum::<usize>(), letters);
    }
}
