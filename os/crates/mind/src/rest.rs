//! Whether an answer that was cut goes on now. "A bit louder" over a story set the sound, and the story was gone.
//!
//! - **A question of its own,** and only while a rest is kept ([`crate::held`]). As a mark that the talk was to write
//!   behind its words, it came in 16 of 30 that wanted the rest (Bench M2 (b), 27 Dec): "Okay, louder!" beside the
//!   setting is a whole answer, and ended before the mark. Asked by itself: 53 of 54 lines that wanted it, and 1 of 26
//!   that didn't. Told what each answer leads to: without that it went on over 9 and 6 of 13.
//! - **It is answered first, and the talk is told what came of it.** Asked beside each other, the talk told the rest
//!   itself as well, in 8 and 9 of 27. The talk begins with it all the same, and nothing of that is said or done before.
//! - **The rest and nothing else:** it is said as it was written, and the talk's own answer is thrown away. **The rest
//!   and something else:** the talk is told that the rest follows, and it is said behind that answer. **"No", and no
//!   answer:** the talk's answer, and the rest stays for the next line. It goes when it was heard, at a stop, a forget, or
//!   after a while.
//! - **One question at a time.** Of two rests the newer one is asked of first, and the older only after its "no". It ends
//!   with its answer: a newer line, or a stop, leaves nothing running that nobody reads.
//! - **Not before somebody who came in since:** nobody can tell which words are private. It is looked at as they are
//!   asked, and once more right before the rest is said.
//! - **Not behind a question of the lamp's own** that waits for their yes, or a story would stand between the two.
use crate::let_off::{answered, quoted};
use crate::model::{Ask, Piece};
use crate::{Answer, Line, Mind, Sayer, marks, quiet};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

const QUESTION: &str = include_str!("rest.md");
/// Told the talk, asked anew, where the rest is said behind its answer.
const FOLLOWS: &str = "(For you to know, not said by anybody: they want the rest, and it is said right after your \
answer, just as you had it. Your answer is only for what else they said now, and ends as a statement.)";
/// Told the talk where the rest was wanted, and somebody came in meanwhile.
const WAITS: &str = "(For you to know, not said by anybody: somebody else has just come in, so the rest waits until \
they are gone. If they ask for it, say so.)";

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

/// Whether somebody else than `by` is there in `world` who came in less than `ago` ago.
pub(crate) fn somebody_came(by: &Sayer, ago: Duration, world: Option<&Value>) -> bool {
    let Some(people) = world.and_then(|world| world["people"].as_array()) else {
        return false;
    };
    people.iter().any(|one| {
        let here = one["here_s"].as_u64().map(Duration::from_secs);
        // Of one alone nobody can tell whether it is who asked, seen only now.
        let theirs = (Sayer::in_view(one).is(by, world)).unwrap_or(people.len() == 1);
        here.is_some_and(|here| here < ago) && !theirs
    })
}

/// What a line wants of a rest: that alone, or something else before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wants {
    Rest,
    Both,
}

/// The rest to go on with, once that is known. Dropped, it is asked no more.
struct Asking(JoinHandle<Option<(Rest, Wants)>>);

impl Drop for Asking {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn ask(rest: &Rest, words: &str) -> Ask {
    let (mut text, mut left) = (String::new(), QUESTION.trim_end());
    // Each place is filled once: words that look like one stay words.
    for (place, told) in [
        ("{about}", quoted(&rest.about)),
        ("{heard}", quoted(&rest.heard)),
        ("{unheard}", quoted(&rest.unheard)),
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

/// The answer by its first word, and a reason may stand behind it; none for a "no" and for anything else.
fn wants(answer: &str) -> Option<Wants> {
    let mut words = answer.split(|c: char| !c.is_alphanumeric());
    let word = words.find(|word| !word.is_empty())?.to_ascii_lowercase();
    match word.as_str() {
        "rest" => Some(Wants::Rest),
        "both" => Some(Wants::Both),
        _ => None,
    }
}

impl Mind {
    /// Asks whether `line` leaves them wanting the rest of what was cut; none where nothing is kept for them, for a
    /// program's note and for a care turn.
    fn ask_rest(&self, line: &Line) -> Option<Asking> {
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
        let words = said.join("\n");
        Some(Asking(tokio::spawn(async move {
            for rest in rests.into_iter().rev() {
                let answer = answered(model.as_ref(), ask(&rest, &words)).await;
                if let Some(wants) = answer.and_then(|answer| wants(&answer)) {
                    return Some((rest, wants));
                }
            }
            None
        })))
    }

    /// Before anything is said to `line`, in `turn`: whether they want the rest of what was cut. True where that was all,
    /// and it is said. Else `ask` goes to the talk; told more than what is with the talk already, `begun` is let go. An
    /// error is how the answer ended.
    pub(crate) async fn rest_first(
        &self,
        (turn, line): (u64, &Line),
        ask: &mut Ask,
        begun: &mut Option<mpsc::Receiver<Piece>>,
        // A call their yes was for comes first.
        yes: bool,
        answer: &mut Answer,
    ) -> Result<bool, &'static str> {
        let Some(mut asking) = self.ask_rest(line) else {
            return Ok(false);
        };
        if begun.is_none() && !yes {
            *begun = Some((self.model).ask_telling(ask.clone(), answer.telling.by().taken()));
        }
        let turned = self.turned.notified();
        if self.newest.load(Ordering::SeqCst) != turn {
            return Ok(false);
        }
        let wanted = tokio::select! {
            biased;
            () = answer.out.closed() => None,
            () = turned => None,
            wanted = &mut asking.0 => wanted.ok().flatten(),
        };
        let Some((rest, wants)) = wanted else {
            return Ok(false);
        };
        let told = if self.waits_for_them_to_go(&rest) {
            WAITS
        } else if wants == Wants::Rest && !yes {
            // Let go of meanwhile, the talk's answer is there.
            return self.say_rest(turn, &rest, answer).await;
        } else {
            answer.rest = Some(rest);
            FOLLOWS
        };
        *begun = None;
        ask.messages.push(json!({"role": "user", "content": told}));
        Ok(false)
    }

    fn waits_for_them_to_go(&self, rest: &Rest) -> bool {
        let came = somebody_came(&rest.by, rest.began.elapsed(), self.senses.world().as_ref());
        came && !self.senses.private_room()
    }

    /// Says `rest` in the answer to `turn`, behind what that has said. False where it isn't to be said any more. An error
    /// is how the answer ended.
    pub(crate) async fn say_rest(
        &self,
        turn: u64,
        rest: &Rest,
        answer: &mut Answer,
    ) -> Result<bool, &'static str> {
        // What it has said is a whole sentence.
        self.whole_so_far(answer, answer.told).await;
        if answer.out.is_closed() || self.newest.load(Ordering::SeqCst) != turn {
            return Ok(false);
        }
        let judged = self.senses.judged();
        let bits = (self.held).rest(&rest.decision, judged.as_ref(), self.senses.stopped_us());
        let Some(bits) = bits.filter(|_| !self.waits_for_them_to_go(rest)) else {
            return Ok(false);
        };
        // "Okay!" and the rest are two words.
        answer.after_acts |= answer.said;
        for bit in bits {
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
        Ok(true)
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
        let ask = ask(&rest, "Louder.\nPlease.");
        let text = ask.messages[0]["content"].as_str().unwrap();
        let told = "\nThey had said: \"a story\"\nThey heard: \"One 'two'.\"\nThey have not heard yet: \"Three {words}.\"\n\
                    Somebody says now: \"Louder. Please.\"\n";
        assert!(text.contains(told), "{text}");
        assert!(text.ends_with("\nno: no."), "{text}");
    }

    #[test]
    fn its_first_word_is_the_answer() {
        for (answer, told) in [
            ("rest", Some(Wants::Rest)),
            ("**Both**: louder, then the story.", Some(Wants::Both)),
            ("No. The rest would be too soon.", None),
            ("They may still want it: rest", None),
            ("yes", None),
            ("", None),
        ] {
            assert_eq!(wants(answer), told, "{answer}");
        }
    }

    /// Whoever came in since the answer began: not who asked, nor who was there before.
    #[test]
    fn the_rest_waits_for_who_came_in_since() {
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
            let by = Sayer {
                face_n: by,
                ..Sayer::default()
            };
            let ago = Duration::from_secs(60);
            assert_eq!(
                somebody_came(&by, ago, Some(&world)),
                came,
                "{by:?} {world}"
            );
        }
    }
}
