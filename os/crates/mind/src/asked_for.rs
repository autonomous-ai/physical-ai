//! Whether anybody asked for what the lamp is about to keep from now on. A wish makes a sentence last: it is told before every
//! line and every step until somebody takes it back. Of eleven that the lamp kept in two days three were nobody's (28 Dec,
//! #13006): another device told what it does by itself, one said that it needn't be called by its name, and two people talked
//! about a lamp in a shop. Each was a line without its name that was taken for it, as will happen now and then.
//!
//! - **A question of its own,** before such a wish is kept: in the whole talk it is one of a hundred things to see to.
//! - **It is told what the judge is told** of the line ([`crate::for_me::told`]): whose voice it was among those heard, what
//!   the lamp itself was saying just then, and what was said before. With "somebody said" for all of it, it let through two of
//!   those three.
//! - **On a no nothing is kept, and they are asked** ([`crate::asked_first`]), as before anything else that lasts. With their
//!   yes it is kept, and this isn't asked again.
//! - **With no answer it is kept,** as whoever asked for it would be left without. So it is where there was no sound to
//!   mishear: a line typed, or a program's note.
use crate::asked_first::{self, Whose};
use crate::model::{A_WORD, Ask, Call};
use crate::{Answer, LINES_KEPT, Line, Mind, Yes, acts, for_me};
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// The question.
const QUESTION: &str = include_str!("asked_for.md");

/// A line, over, as the judge is told it.
struct AsTold {
    line: String,
    told: String,
    /// The newest forget as it was told: nothing from before a later one is asked about.
    forgot_us: u64,
}

/// The newest lines, the last one last.
#[derive(Default)]
pub(crate) struct Heard(Mutex<VecDeque<AsTold>>);

impl Mind {
    /// `line` is over, and this is what the judge is `told` of it.
    pub(crate) fn heard_so(&self, line: &str, told: String) {
        let forgot_us = self.senses.forgot_us();
        if let Ok(mut heard) = self.heard.0.lock() {
            heard.retain(|one| one.line != line && one.forgot_us == forgot_us);
            heard.push_back(AsTold {
                line: line.to_owned(),
                told,
                forgot_us,
            });
            while heard.len() > LINES_KEPT {
                heard.pop_front();
            }
        }
    }

    pub(crate) fn how_heard(&self, line: &str) -> Option<String> {
        let forgot_us = self.senses.forgot_us();
        let heard = self.heard.0.lock().ok()?;
        let one = heard.iter().find(|one| one.line == line)?;
        (one.forgot_us == forgot_us).then(|| one.told.clone())
    }

    /// Whether somebody asked for `wish` in `line`.
    async fn was_asked_for(&self, line: &str, wish: &str) -> bool {
        let Some((told, model)) = self
            .how_heard(line)
            .zip(self.thinks_first.get().map(Arc::clone))
        else {
            return true;
        };
        let words = format!("{told}\nYou are about to keep: {}", for_me::quoted(wish));
        let ask = Ask::line(QUESTION.trim_end(), &words, Vec::new());
        let ask = ask.of("whether they asked for what it keeps", A_WORD);
        let began = std::time::Instant::now();
        let word = for_me::one_word(model.as_ref(), ask).await;
        let nobody = word
            .as_ref()
            .is_ok_and(|word| word.eq_ignore_ascii_case("no"));
        let came = match (&word, nobody) {
            (Ok(_), true) => "nobody asked for it",
            (Ok(_), false) => "they asked for it",
            (Err(why), _) => why.0.as_str(),
        };
        eprintln!(
            "pai-mind: line {line}: a wish to keep: {came} ({} ms)",
            began.elapsed().as_millis()
        );
        !nobody
    }

    /// What the talk is told in place of keeping the wish of `call`; none where it is to be kept.
    pub(crate) async fn wish_may(
        &self,
        line: &Line,
        call: &Call,
        turn: u64,
        answer: &mut Answer,
    ) -> Option<Value> {
        let wish = call.args["text"].as_str().unwrap_or_default().trim();
        if call.name != acts::FROM_NOW_ON || wish.is_empty() {
            return None;
        }
        // Their yes brought it: whose that was to be is known.
        let whose = match answer.whose_yes(call).cloned() {
            Some(whose) => whose,
            None => {
                let asked = answer.several.asked(call).ok().flatten();
                let of = asked.map_or(line.line.as_str(), |(one, _)| one.line.as_str());
                if self.was_asked_for(of, wish).await {
                    return None;
                }
                match self.who_said(answer, call).await {
                    Some(person) => Whose::Person(person),
                    None => Whose::Anybody,
                }
            }
        };
        let whether = format!(
            "whether they meant you with that, and want it from now on, until they take it back: {}",
            for_me::quoted(wish)
        );
        match self.their_yes(
            call,
            (acts::FROM_NOW_ON, whether.as_str(), whose),
            turn,
            answer,
        ) {
            Yes::Said => None,
            Yes::Already(told) => Some(told),
            Yes::Cut => Some(acts::not_taken(crate::rules::why::CUT)),
            Yes::AskFirst | Yes::SaidNo | Yes::TooSoon => Some(asked_first::ask_first(&whether)),
        }
    }
}
