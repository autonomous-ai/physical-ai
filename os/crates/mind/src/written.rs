//! The marks the talk wrote in its own words, given back with them. The voice tells a said line
//! as clean words (`voice/line`), so "What was said in the last 10 minutes" had none, and the model
//! couldn't know that it had laughed or nodded a moment ago (the PM's 16:59 on #12831, 25 Dec).
//!
//! - A mark is kept as it is asked, by the ask that says its words, and by the line they answer for
//!   a voice that names no ask. Two answers to one line keep their own.
//! - One whose act was dropped or failed is not told: the lamp didn't do it. That is so too for one
//!   whose words were never played, which `pai-act` drops.
//! - No word is kept here: a line that is forgotten takes its marks out of what is told.
use crate::{OWN_KEEPS, Own};
use std::collections::VecDeque;
use std::sync::Mutex;

struct Mark {
    /// The ask that says its words ([`Own::ask`]).
    say: String,
    /// The heard line they answer, if they are the talk's own answer ([`Own::answers`]).
    answers: Option<String>,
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
    pub fn keep(&self, say: String, answers: Option<&str>, ask: &str, name: &str, at: usize) {
        let asked_us = crate::clock::now_us();
        if let Ok(mut marks) = self.0.lock() {
            let keeps = OWN_KEEPS.as_micros() as u64;
            marks.retain(|mark| asked_us.saturating_sub(mark.asked_us) < keeps);
            marks.push_back(Mark {
                say,
                answers: answers.map(str::to_owned),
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
            let its = |mark: &&Mark| match &line.ask {
                Some(say) => mark.say == *say,
                None => line.answers.is_some() && mark.answers == line.answers,
            };
            line.marks = (marks.iter())
                .filter(its)
                .filter(|mark| !undone(&mark.ask))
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

    /// The voice tells an answer by its ask and by the line: the talk's own, and one the thinking
    /// has it say to the same line. Each has its own marks.
    #[test]
    fn a_line_told_by_both_its_ids_has_its_own_marks() {
        let written = Written::default();
        written.keep("d-1-s1".into(), Some("h-1"), "d-1-m1", "laugh", 0);
        written.keep("d-2-s1".into(), None, "d-2-s1-m1", "nod", 0);
        let own = |ask: Option<&str>, answers: Option<&str>| Own {
            text: "Ha!".to_owned(),
            ask: ask.map(str::to_owned),
            answers: answers.map(str::to_owned),
            ..Own::default()
        };
        let mut lines = [
            own(Some("d-1-s1"), Some("h-1")),
            own(Some("d-2-s1"), Some("h-1")),
            own(Some("d-3-s1"), Some("h-1")),
            own(None, Some("h-1")),
            own(None, None),
        ];
        written.put_back(&mut lines, |_| false);
        let told = lines.map(|line| line.marks.into_iter().map(|(_, name)| name).collect());
        let told: [Vec<String>; 5] = told;
        assert_eq!(
            told,
            [vec!["laugh"], vec!["nod"], vec![], vec!["laugh"], vec![]]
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
