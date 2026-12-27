//! Whether an answer that was cut goes on now. "A bit louder" over a story set the sound, and the story was gone.
//!
//! - **A question of its own,** beside the answer, and only while a rest is kept ([`crate::held`]). As a mark that the
//!   talk was to write behind its words, it came in 16 of 30 that wanted the rest (Bench M2 (b), 27 Dec): "Okay, louder!" beside the
//!   setting is a whole answer, and ended before the mark. Asked by itself: 26 of the 27 lines that wanted it, twice, and
//!   0 and 1 of the 13 that didn't. Told what each answer leads to: without that it went on over 9 and 6 of the 13.
//! - **The talk answers what was said, and nothing more.** The rest is said behind that, in the same answer: once what
//!   was asked is done, and as it was written.
//! - **It thinks before it answers** ([`crate::let_off`] has the model). The first words are being said meanwhile. Whoever
//!   speaks again waits for nothing: their line ends this answer as it does any.
//! - **"No", and no answer,** leave the rest where it is, for the next line. It goes when it was heard, at a stop, a
//!   forget, or after a while.
//! - **Of two rests each is asked of by itself,** and of two that are wanted the newer one is said.
//! - **Kept quiet for the rest, the talk is asked once more** when that doesn't come: "go on" is never met with silence.
//! - **Who came in since** is told with it: a story may go on beside a guest, and what is private waits.
//! - **Not behind a question of the lamp's own** that waits for their yes, or a story would stand between the two.
use crate::let_off::{answered, quoted};
use crate::model::Ask;
use crate::{Answer, Line, Mind, Sayer, marks, quiet};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

const QUESTION: &str = include_str!("rest.md");
/// Told with a rest, where it is so.
const SOMEBODY_CAME: &str =
    " Somebody else has come in since then: what is private waits until they are gone.";
/// Told the talk where it left the word to a rest that doesn't come.
const NO_REST: &str = "(For you to know, not said by anybody: the rest is not said now, and you have said nothing to \
them yet. Answer them in your own words. If their words want no answer, write only [quiet].)";

/// What is asked of one rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rest {
    /// The decision whose words they are.
    pub decision: String,
    /// What the person had said to it.
    pub about: String,
    pub heard: String,
    pub unheard: String,
    /// Whose answer it is, and when it began.
    pub by: Sayer,
    pub began: Instant,
}

impl Rest {
    /// Whether somebody else is there in `world` who wasn't when it began.
    fn somebody_came(&self, world: Option<&Value>) -> bool {
        let Some(people) = world.and_then(|world| world["people"].as_array()) else {
            return false;
        };
        people.iter().any(|one| {
            let here = one["here_s"].as_u64().map(Duration::from_secs);
            // Of one alone nobody can tell whether it is who asked, seen only now.
            let theirs = (Sayer::in_view(one).is(&self.by, world)).unwrap_or(people.len() == 1);
            here.is_some_and(|here| here < self.began.elapsed()) && !theirs
        })
    }
}

/// The rest to go on with, as its decision, once that is known.
pub(crate) type Asking = JoinHandle<Option<String>>;

fn ask(rest: &Rest, words: &str, world: Option<&Value>) -> Ask {
    let came = if rest.somebody_came(world) {
        SOMEBODY_CAME
    } else {
        ""
    };
    let (mut text, mut left) = (String::new(), QUESTION.trim_end());
    // Each place is filled once: words that look like one stay words.
    for (place, told) in [
        ("{about}", quoted(&rest.about)),
        ("{heard}", quoted(&rest.heard)),
        ("{unheard}", quoted(&rest.unheard) + came),
        ("{words}", quoted(words)),
    ] {
        let (before, after) = left.split_once(place).unwrap_or((left, ""));
        text = text + before + &told;
        left = after;
    }
    Ask {
        messages: vec![json!({"role": "user", "content": text + left})],
        tools: Vec::new(),
    }
}

/// Whether the answer is a yes: by its first word, and a reason may stand behind it.
fn is_yes(answer: &str) -> bool {
    let mut words = answer.split(|c: char| !c.is_alphanumeric());
    (words.find(|word| !word.is_empty())).is_some_and(|word| word.eq_ignore_ascii_case("yes"))
}

impl Mind {
    /// Asks beside its answer whether `line` leaves them wanting the rest of what was cut; none where nothing is kept
    /// for them, for a program's note and for a care turn.
    pub(crate) fn ask_rest(&self, line: &Line) -> Option<Asking> {
        if line.is_note() || line.care || !line.worded() {
            return None;
        }
        let rests = self.held.rests();
        if rests.is_empty() {
            return None;
        }
        let model = Arc::clone(self.thinks_first.get()?);
        let said = line.earlier.iter().map(|before| before.words.as_str());
        let said: Vec<_> = said.chain([line.words.as_str()]).collect();
        let (words, world) = (said.join("\n"), self.senses.world());
        let asked = rests.into_iter().rev().map(|rest| {
            let (model, ask) = (Arc::clone(&model), ask(&rest, &words, world.as_ref()));
            let of = async move { answered(model.as_ref(), ask).await };
            (rest.decision, tokio::spawn(of))
        });
        let asked: Vec<_> = asked.collect();
        Some(tokio::spawn(async move {
            // The newer one first.
            for (decision, answer) in asked {
                if (answer.await.ok().flatten()).is_some_and(|answer| is_yes(&answer)) {
                    return Some(decision);
                }
            }
            None
        }))
    }

    /// Says behind the answer to `turn` the rest that `asking` finds. With none, and nothing said, the talk is asked
    /// once more as in `ask`, told so. An error is how the answer ended.
    pub(crate) async fn go_on(
        &self,
        turn: u64,
        (mut asking, mut ask): (Asking, Ask),
        answer: &mut Answer,
    ) -> Result<(), &'static str> {
        // What it has said is a whole sentence, and is heard meanwhile.
        self.whole_so_far(answer, answer.told).await;
        let turned = self.turned.notified();
        if self.newest.load(Ordering::SeqCst) != turn {
            return Ok(());
        }
        let which = tokio::select! {
            biased;
            () = answer.out.closed() => None,
            () = turned => None,
            which = &mut asking => which.ok().flatten(),
        };
        if answer.out.is_closed() || self.newest.load(Ordering::SeqCst) != turn {
            return Ok(());
        }
        // Kept quiet for a rest that doesn't come.
        if which.is_none() && !answer.said && answer.called == 0 {
            (ask.messages).push(json!({"role": "user", "content": NO_REST}));
            ask.tools.clear();
            return self.round(turn, ask, None, answer, None).await.map(drop);
        }
        let judged = self.senses.judged();
        let rest = which
            .and_then(|which| (self.held).rest(&which, judged.as_ref(), self.senses.stopped_us()));
        // "Okay!" and the rest are two words.
        answer.after_acts |= answer.said;
        for bit in rest.unwrap_or_default() {
            match bit {
                marks::Bit::Text(text) => {
                    if !self.send(answer, text).await {
                        return Err(quiet::CUT);
                    }
                }
                marks::Bit::Mark(mark) => answer.waiting.push(mark),
                marks::Bit::Call(_) => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rest_is_asked_with_what_was_heard_of_it() {
        let rest = Rest {
            decision: "d-1".to_owned(),
            about: "a story".to_owned(),
            heard: "One \"two\".".to_owned(),
            unheard: "Three {words}.".to_owned(),
            by: Sayer::default(),
            began: Instant::now(),
        };
        let ask = ask(&rest, "Louder.\nPlease.", None);
        let text = ask.messages[0]["content"].as_str().unwrap();
        let told = "\nThey had said: \"a story\"\nThey heard: \"One 'two'.\"\nThey have not heard yet: \"Three {words}.\"\n\
                    Somebody says now: \"Louder. Please.\"\n";
        assert!(text.contains(told), "{text}");
        assert!(text.ends_with("yes or no."), "{text}");
    }

    #[test]
    fn its_first_word_is_the_answer() {
        for (answer, yes) in [
            ("yes", true),
            ("**Yes**, they laughed.", true),
            ("No. Yes would be too soon.", false),
            ("They may still want it: yes", false),
            ("", false),
        ] {
            assert_eq!(is_yes(answer), yes, "{answer}");
        }
    }

    /// Whoever came in since the answer began is told of: not who asked, nor who was there before.
    #[test]
    fn who_came_in_since_is_told_with_it() {
        let face = |n: u64, here_s: u64| json!({"face": {"n": n, "ids": [format!("f{n}")]}, "here_s": here_s});
        for (by, people, came) in [
            (Some(1), vec![face(1, 900)], false),
            (Some(1), vec![face(1, 900), face(2, 5)], true),
            (Some(1), vec![face(1, 5), face(2, 900)], false),
            (None, vec![face(1, 5)], false),
            (None, vec![face(1, 900), face(2, 5)], true),
            (Some(1), vec![], false),
        ] {
            let world = json!({"people": people});
            let rest = Rest {
                decision: String::new(),
                about: String::new(),
                heard: String::new(),
                unheard: String::new(),
                by: Sayer {
                    face_n: by,
                    ..Sayer::default()
                },
                began: Instant::now().checked_sub(Duration::from_secs(60)).unwrap(),
            };
            assert_eq!(rest.somebody_came(Some(&world)), came, "{by:?} {world}");
            let text = ask(&rest, "Louder.", Some(&world)).messages[0].to_string();
            assert_eq!(text.contains("has come in"), came);
        }
    }
}
