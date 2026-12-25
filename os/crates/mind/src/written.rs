//! The marks the talk wrote in its own words, given back with them. The voice tells a said line
//! as clean words (`voice/line`), so "What was said in the last 10 minutes" had none, and the model
//! couldn't know that it had laughed or nodded a moment ago (the PM's 16:59 on #12831, 25 Dec).
//!
//! - A mark is kept as it is asked, by the line its words answer, or by the ask that says them.
//! - One whose act was dropped or failed is not told: the lamp didn't do it. That is so too for one
//!   whose words were never played, which `pai-act` drops.
//! - No word is kept here: a line that is forgotten takes its marks out of what is told.
use crate::{OWN_KEEPS, Own};
use std::collections::VecDeque;
use std::sync::Mutex;

struct Mark {
    /// What [`Own::of`] names: the heard line answered, or the voice's ask.
    of: String,
    /// The act's own ask, which its outcome names.
    ask: String,
    name: String,
    /// How many characters of the words come before it.
    at: usize,
    asked_us: u64,
}

/// The marks of the lines still told, oldest first.
#[derive(Default)]
pub struct Written(Mutex<VecDeque<Mark>>);

impl Written {
    pub fn keep(&self, of: &str, ask: &str, name: &str, at: usize) {
        let asked_us = crate::clock::now_us();
        if let Ok(mut marks) = self.0.lock() {
            let keeps = OWN_KEEPS.as_micros() as u64;
            marks.retain(|mark| asked_us.saturating_sub(mark.asked_us) < keeps);
            marks.push_back(Mark {
                of: of.to_owned(),
                ask: ask.to_owned(),
                name: name.to_owned(),
                at,
                asked_us,
            });
        }
    }

    /// Each of the lamp's own `lines` with its marks, but for those `undone`.
    pub fn put_back(&self, lines: &mut [Own], undone: impl Fn(&str) -> bool) {
        let Ok(marks) = self.0.lock() else { return };
        for line in lines.iter_mut().filter(|line| !line.theirs) {
            let Some(of) = &line.of else { continue };
            line.marks = (marks.iter())
                .filter(|mark| mark.of == *of && !undone(&mark.ask))
                .map(|mark| (mark.at, mark.name.clone()))
                .collect();
        }
    }
}

/// Whether `ask` is a mark's act: `<the words' id>-m<n>`, as the mind names it.
pub fn is_mark(ask: &str) -> bool {
    ask.rsplit_once("-m")
        .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}

/// `words` as they were written, each of `marks` in its place, before the word it stands at. One
/// past the end of a line that is told in part isn't told.
pub fn with_marks(words: &str, marks: &[(usize, String)], whole: bool) -> String {
    let chars: Vec<char> = words.chars().collect();
    let mut text = String::new();
    let mut from = 0;
    for (at, name) in marks {
        if *at >= chars.len() && !whole {
            break;
        }
        let mut at = (*at).min(chars.len()).max(from);
        while at > from && at < chars.len() && !chars[at - 1].is_whitespace() {
            at -= 1;
        }
        text.extend(&chars[from..at]);
        if at == chars.len() && !text.is_empty() && !text.ends_with(char::is_whitespace) {
            text.push(' ');
        }
        text.push_str(&format!("[{name}]"));
        if at < chars.len() {
            text.push(' ');
        }
        from = at;
    }
    text.extend(&chars[from..]);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(of: &[(usize, &str)]) -> Vec<(usize, String)> {
        of.iter()
            .map(|(at, name)| (*at, (*name).to_owned()))
            .collect()
    }

    #[test]
    fn a_mark_stands_before_the_word_it_was_written_at() {
        let words = "Yeah, I saw that. So good!";
        let written = [(0, "nod"), (18, "happy_wiggle"), (26, "warm")];
        assert_eq!(
            with_marks(words, &marks(&written), true),
            "[nod] Yeah, I saw that. [happy_wiggle] So good! [warm]"
        );
        // Two at one place, one within a word, and none.
        assert_eq!(
            with_marks("Oh no.", &marks(&[(0, "dim"), (0, "sad")]), true),
            "[dim] [sad] Oh no."
        );
        assert_eq!(
            with_marks("Oh no.", &marks(&[(4, "sad")]), true),
            "Oh [sad] no."
        );
        assert_eq!(with_marks("Oh no.", &[], true), "Oh no.");
        // Told in part: one past its end was at other words.
        assert_eq!(
            with_marks("Yeah, I", &marks(&written), false),
            "[nod] Yeah, I"
        );
    }

    #[test]
    fn only_a_marks_act_is_named_as_one() {
        assert!(is_mark("d-1a2.3-1-m1") && is_mark("d-1-s2-m12"));
        for other in ["d-1a2.3-1-a1", "s-7-1", "d-m", "d-1-m", "d-1-mx"] {
            assert!(!is_mark(other), "{other}");
        }
    }
}
