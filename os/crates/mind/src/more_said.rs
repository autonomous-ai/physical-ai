//! What a newer line does to the answer under way. "Set a tea timer." "Okay." – every line said to the lamp ended
//! the answer before it, before anybody had read what it said: the timer was lost in 7 of 36, and whoever got it
//! waited for a second answer, 4.8 s in the middle (hear-m2 and Bench M2's twobefore.py, #12992, 27 Dec).
//!
//! - **The answer goes on** while one small question is asked: does this change what they asked, does it want an answer
//!   of its own, or neither? Two lines in one question to the talk got one half right at the cost of the other: with
//!   the request asked first, a change of mind was followed in 14 of 24, in place of all.
//! - **Only a change ends it.** With no answer to the question, or one that isn't clear, the newer line ends it too, and
//!   one answer is to both.
//! - **The question lasts as long as waiting for its word costs nobody anything.** It is over, and the newer line ends the
//!   answer as one that changes it, once that answer was heard to its end, once an act of it can wait no longer (it is
//!   not done over somebody's "make it five"), and once the answer to both is there before a word of the first: a model
//!   that gives nothing to one question may give nothing to this one either. So the answer to both is asked for beside the
//!   question where nothing of the first is there yet (Reviewers 1, 4 and 5 on #12992, 27 Dec).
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
use crate::model::{A_WORD, Ask, Model};
use crate::{LINES_KEPT, Line, Mind};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tokio::sync::watch;

const QUESTION: &str = include_str!("more_said.md");
/// The same, once words of the answer are there: whoever says "yes, please" then may say it to them.
const SAYING: &str = include_str!("more_said_saying.md");

/// What the answers after it are told of an act that the lamp's words promised, and that wasn't asked for want of an answer.
pub(crate) const NOBODY_COULD_TELL: &str = "you had said you would, and then they said something more. Whether they \
still want it isn't known, so nothing was done.";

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

/// What the line `newer` was said to do to the one before it.
pub(crate) struct Judged {
    before: String,
    newer: String,
    does: Does,
}

/// The answer being made or said.
pub(crate) struct UnderWay {
    turn: u64,
    /// The line it answers.
    line: String,
    /// The words it answers.
    asked: String,
    /// The model has given something of it.
    came: bool,
    /// How many newer lines are asked about beside it.
    beside: usize,
    /// An act of it can't wait any longer for what they do to it.
    waits_no_more: bool,
}

/// A newer line is asked about beside the answer `turn`, until this is dropped.
pub(crate) struct Beside<'a> {
    under_way: &'a watch::Sender<Option<UnderWay>>,
    turn: u64,
    /// The line it answers.
    answers: String,
    ask: Ask,
    /// The model had given nothing of that answer yet.
    pub(crate) silent: bool,
}

impl Drop for Beside<'_> {
    fn drop(&mut self) {
        let turn = self.turn;
        self.under_way.send_if_modified(|now| {
            let one = now.as_mut().filter(|one| one.turn == turn);
            one.map(|one| one.beside = one.beside.saturating_sub(1))
                .is_some()
        });
    }
}

fn ask(asked: &str, saying: Option<&str>, more: &str) -> Ask {
    let saying_now = saying.map_or_else(String::new, |saying| {
        format!("You are answering: {}\n", quoted(saying))
    });
    let said = format!(
        "They asked: {}\n{saying_now}Just now you heard: {}",
        quoted(asked),
        quoted(more)
    );
    let question = saying.map_or(QUESTION, |_| SAYING);
    Ask::line(question.trim_end(), &said, Vec::new()).of("what a newer line does", A_WORD)
}

impl Mind {
    /// The model that is asked what a newer line does to the answer under way. With none, every newer line ends it.
    pub fn asks_what_more_does(&self, model: Arc<dyn Model>) {
        let _ = self.more_said.set(model);
    }

    /// The answer `turn` to `line` is under way, until its words were heard.
    pub(crate) fn is_under_way(&self, turn: u64, line: &Line) {
        let now = (!line.is_note() && !line.care).then(|| UnderWay {
            turn,
            line: line.line.clone(),
            asked: line.all_words(),
            came: false,
            beside: 0,
            waits_no_more: false,
        });
        self.under_way.send_replace(now);
    }

    pub(crate) fn no_longer_under_way(&self, turn: u64) {
        self.under_way
            .send_if_modified(|now| now.take_if(|one| one.turn == turn).is_some());
    }

    /// The model gives something of the answer `turn`.
    pub(crate) fn it_comes(&self, turn: u64) {
        self.under_way.send_if_modified(|now| {
            let one = now.as_mut().filter(|one| one.turn == turn && !one.came);
            one.map(|one| one.came = true).is_some()
        });
    }

    /// An act of the answer `turn` can't wait any longer. Whether a newer line that may change it is still asked about:
    /// that line ends the answer now.
    pub(crate) fn its_acts_wait_no_more(&self, turn: u64) -> bool {
        let mut asked = false;
        self.under_way.send_if_modified(|now| {
            let one = now
                .as_mut()
                .filter(|one| one.turn == turn && one.beside > 0);
            asked = one.is_some();
            one.is_some_and(|one| !std::mem::replace(&mut one.waits_no_more, true))
        });
        asked
    }

    /// The question what `line` does to the answer under way; none where nothing is, or it isn't asked.
    pub(crate) fn beside_the_answer(&self, line: &Line) -> Option<Beside<'_>> {
        self.more_said.get()?;
        let waits =
            self.waits_for.waits() || self.asked_first.lock().is_ok_and(|asked| !asked.is_empty());
        if line.care || waits || !line.worded() {
            return None;
        }
        let newest = self.newest.load(Ordering::SeqCst);
        let mut asked = None;
        self.under_way.send_if_modified(|now| {
            let one = now.as_mut().filter(|one| one.turn == newest);
            asked = one.map(|one| {
                one.beside += 1;
                let saying = self.says_so_far(one);
                let ask = ask(&one.asked, saying.as_deref(), &line.words);
                (one.line.clone(), ask, !one.came)
            });
            asked.is_some()
        });
        asked.map(|(answers, ask, silent)| Beside {
            under_way: &self.under_way,
            turn: newest,
            answers,
            ask,
            silent,
        })
    }

    /// Whether a line after the one `asked`, by its id and when it was said, takes back what that one asked, so that nothing
    /// more is done for it: `turn` is its answer's, and `said` the words of it that were heard. The same question as beside
    /// the answer, of each line that came since and has no word on it yet, also one that comes while it is asked. A list of
    /// words decided it before: "I can't hear the film." took back "Be quiet." (Reviewer 5 on #12992, 27 Dec). None when
    /// nobody can tell in time.
    pub(crate) async fn is_taken_back(
        &self,
        turn: u64,
        asked: &(String, u64),
        said: Option<&str>,
    ) -> Option<bool> {
        if self.newest.load(Ordering::SeqCst) == turn {
            return Some(false);
        }
        let Some(model) = self.more_said.get() else {
            return Some(false);
        };
        let said = said.map(str::trim).filter(|said| !said.is_empty());
        let judged = async {
            let mut leave_it = Vec::new();
            loop {
                let (theirs, since) = self.said_after(asked)?;
                // Over by a line that isn't here yet.
                if since.is_empty() {
                    return None;
                }
                let next = since.into_iter().find(|(id, _)| !leave_it.contains(id));
                let Some((id, words)) = next else {
                    return Some(false);
                };
                let does = match self.known_to_do(&asked.0, &id) {
                    Some(does) => does,
                    None => match one_word(model.as_ref(), ask(&theirs, said, &words)).await {
                        Ok(word) => self.keep_what_it_does(&asked.0, &id, Does::of(&word)),
                        Err(why) => {
                            eprintln!(
                                "pai-mind: line {id}: whether it takes the one before back isn't known: {}",
                                why.0
                            );
                            return None;
                        }
                    },
                };
                if does == Does::Changes {
                    return Some(true);
                }
                leave_it.push(id);
            }
        };
        let judged = tokio::time::timeout(crate::PROMISED_WITHIN, judged).await;
        judged.ok().flatten()
    }

    /// The words of the line `asked`, and those of each line that came after it, answered already or still waiting.
    fn said_after(&self, (id, said_us): &(String, u64)) -> Option<(String, Vec<(String, String)>)> {
        let lines = self.lines.lock().ok()?;
        let at = lines.iter().rposition(|line| line.id == *id)?;
        let kept = lines.iter().skip(at + 1);
        let mut since: Vec<_> = kept
            .map(|line| (line.id.clone(), line.words.clone()))
            .collect();
        let theirs = lines[at].words.clone();
        drop(lines);
        for line in self.all_waiting() {
            if line.start_us > *said_us && !since.iter().any(|(known, _)| *known == line.line) {
                since.push((line.line, line.words));
            }
        }
        since.retain(|(_, words)| !words.trim().is_empty());
        Some((theirs, since))
    }

    /// The words there are of that answer, for a question about them.
    fn says_so_far(&self, one: &UnderWay) -> Option<String> {
        let (_, words) = self
            .held
            .words_of(&one.line)
            .filter(|(_, words)| !words.is_empty())?;
        Some(match self.untold([&one.line]) {
            Some(secret) => secret.told().to_owned(),
            None => words,
        })
    }

    /// The answer to that question, asked for the line `id`.
    pub(crate) async fn what_it_does(&self, id: &str, beside: &Beside<'_>) -> Does {
        let Some(model) = self.more_said.get() else {
            return Does::Changes;
        };
        let said = tokio::select! {
            biased;
            word = one_word(model.as_ref(), beside.ask.clone()) => word.map_err(|why| why.0),
            why = self.waiting_costs(id, beside.turn) => Err(why.to_owned()),
        };
        let does = match said {
            Ok(word) => self.keep_what_it_does(&beside.answers, id, Does::of(&word)),
            Err(why) => {
                eprintln!(
                    "pai-mind: line {id}: what it does to the answer before it isn't known: {why}"
                );
                Does::Changes
            }
        };
        eprintln!("pai-mind: line {id}: beside the answer under way: {does:?}");
        does
    }

    /// Returns once waiting for the word on `id` would cost somebody something, and what.
    async fn waiting_costs(&self, id: &str, turn: u64) -> &'static str {
        let mut under_way = self.under_way.subscribe();
        loop {
            let came = {
                let now = under_way.borrow_and_update();
                match now.as_ref().filter(|one| one.turn == turn) {
                    None => return "that one is over",
                    Some(one) if one.waits_no_more => return "an act of that one waits no longer",
                    Some(one) => one.came,
                }
            };
            tokio::select! {
                changed = under_way.changed() => if changed.is_err() {
                    return "that one is over";
                },
                () = self.begun_comes(id), if !came => {
                    return "the answer to both is there first";
                }
            }
        }
    }

    /// Keeps what `newer` does to the line `before`, so that nobody is asked it twice.
    fn keep_what_it_does(&self, before: &str, newer: &str, does: Does) -> Does {
        if let Ok(mut judged) = self.judged.lock() {
            judged.push_back(Judged {
                before: before.to_owned(),
                newer: newer.to_owned(),
                does,
            });
            while judged.len() > LINES_KEPT {
                judged.pop_front();
            }
        }
        does
    }

    fn known_to_do(&self, before: &str, newer: &str) -> Option<Does> {
        let judged = self.judged.lock().ok()?;
        let of = |one: &&Judged| one.before == before && one.newer == newer;
        judged.iter().rev().find(of).map(|one| one.does)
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

    /// Whether the answer before was cut, or not heard at all, and nobody was told so yet: also where the voice can't say
    /// how far it was heard.
    pub(crate) fn was_cut(&self) -> bool {
        self.cut_short.load(Ordering::SeqCst)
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
