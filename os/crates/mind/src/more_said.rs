//! What a newer line does to the answer under way. "Set a tea timer." "Okay." – every line said to the lamp ended
//! the answer before it, before anybody had read what it said: the timer was lost in 7 of 36, and whoever got it
//! waited for a second answer, 4.8 s in the middle (hear-m2 and Bench M2's twobefore.py, #12992, 27 Dec).
//!
//! - **The answer goes on** while one small question is asked: does this change what they asked, does it want an answer
//!   of its own, or neither? Two lines in one question to the talk got one half right at the cost of the other: with
//!   the request asked first, a change of mind was followed in 14 of 24, in place of all.
//! - **Only a change ends it.** With no answer to the question, or one that isn't clear, the newer line ends it too, and
//!   one answer is to both.
//! - **What wants an answer of its own** has it right after the one before. That is also what the question says where it
//!   isn't sure, so that nobody waits in vain.
//! - **What wants none** is settled only once the answer before it was said to its end. Was that one cut, both are
//!   answered, as any line said over the lamp is.
//! - **What it does meanwhile:** its acts wait, as they do while anybody speaks ([`crate::newer_line_pending`]). What it
//!   did before that, the next answer is told, and can take back.
//! - **The voice lets go** of an answer it hasn't begun as a newer line is known to be for the lamp. One that goes on is
//!   given to it again, the same words.
//! - **Not asked** beside words in need, or while the lamp waits for somebody's yes or their part: "yes" is no small
//!   word then.
use crate::for_me::{one_word, quoted};
use crate::model::{Ask, Model};
use crate::{LINES_KEPT, Line, Mind};
use std::sync::Arc;
use std::sync::atomic::Ordering;

const QUESTION: &str = include_str!("more_said.md");

/// What a newer line does to the answer before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Does {
    /// It ends it: one answer is to both.
    Changes,
    /// The answer goes on, and the line has its own after it.
    More,
    /// The answer goes on, and is all there is to say.
    Nothing,
}

impl Does {
    fn of(word: &str) -> Self {
        match word.to_lowercase().as_str() {
            "more" => Self::More,
            "nothing" => Self::Nothing,
            _ => Self::Changes,
        }
    }
}

/// The answer being made or said.
pub(crate) struct UnderWay {
    turn: u64,
    /// The words it answers.
    asked: String,
}

fn ask(asked: &str, more: &str) -> Ask {
    let said = format!(
        "They asked: {}\nJust now you heard: {}",
        quoted(asked),
        quoted(more)
    );
    Ask::line(QUESTION.trim_end(), &said, Vec::new())
}

impl Mind {
    /// The model that is asked what a newer line does to the answer under way. With none, every newer line ends it.
    pub fn asks_what_more_does(&self, model: Arc<dyn Model>) {
        let _ = self.more_said.set(model);
    }

    /// The answer `turn` to `line` is under way.
    pub(crate) fn is_under_way(&self, turn: u64, line: &Line) {
        if let Ok(mut under_way) = self.under_way.lock() {
            *under_way = (!line.is_note() && !line.care).then(|| UnderWay {
                turn,
                asked: line.all_words(),
            });
        }
    }

    pub(crate) fn no_longer_under_way(&self, turn: u64) {
        if let Ok(mut under_way) = self.under_way.lock() {
            under_way.take_if(|one| one.turn == turn);
        }
    }

    /// The question what `line` does to the answer under way; none where nothing is, or it isn't asked.
    pub(crate) fn beside_the_answer(&self, line: &Line) -> Option<Ask> {
        self.more_said.get()?;
        let waits =
            self.waits_for.waits() || self.asked_first.lock().is_ok_and(|asked| !asked.is_empty());
        if line.care || waits || !line.worded() {
            return None;
        }
        let under_way = self.under_way.lock().ok()?;
        let on = |one: &&UnderWay| one.turn == self.newest.load(Ordering::SeqCst);
        Some(ask(&under_way.as_ref().filter(on)?.asked, &line.words))
    }

    /// The answer to that question, asked for the line `id`.
    pub(crate) async fn what_it_does(&self, id: &str, ask: Ask) -> Does {
        let Some(model) = self.more_said.get() else {
            return Does::Changes;
        };
        let does = match one_word(model.as_ref(), ask).await {
            Ok(word) => Does::of(&word),
            Err(why) => {
                eprintln!(
                    "pai-mind: line {id}: what it does to the answer before it isn't known: {}",
                    why.0
                );
                Does::Changes
            }
        };
        eprintln!("pai-mind: line {id}: beside the answer under way: {does:?}");
        does
    }

    /// `line` leaves the answer before it as it was: nothing of that one waits for it.
    pub(crate) fn lets_it_go_on(&self, line: &str) {
        if let Ok(mut lines) = self.let_go_on.lock() {
            lines.push_back(line.to_owned());
            while lines.len() > LINES_KEPT {
                lines.pop_front();
            }
        }
    }

    pub(crate) fn has_let_it_go_on(&self, line: &str) -> bool {
        (self.let_go_on.lock()).is_ok_and(|lines| lines.iter().any(|one| one == line))
    }

    /// Whether the answer before was cut, or not heard at all, and nobody was told so yet.
    pub(crate) fn was_cut(&self) -> bool {
        self.last_cut.lock().is_ok_and(|cut| cut.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_word_lets_the_answer_go_on() {
        for (word, does) in [
            ("nothing", Does::Nothing),
            ("Nothing", Does::Nothing),
            ("more", Does::More),
            ("changes", Does::Changes),
            ("yes", Does::Changes),
        ] {
            assert_eq!(Does::of(word), does, "{word}");
        }
    }
}
