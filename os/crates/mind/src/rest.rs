//! Whether an answer that was cut goes on now. "A bit louder" over a story set the sound, and the story was gone.
//!
//! - **Questions of their own,** and only while a rest is kept ([`crate::held`]). As a mark that the talk was to write
//!   behind its words, it came in 16 of 30 that wanted the rest (Bench M2 (b), 27 Dec): "Okay, louder!" beside the
//!   setting is a whole answer, and ended before the mark.
//! - **Two, side by side, each a yes or no:** do they want the rest, and is there anything to do or answer before it? The
//!   first alone was right in 69 of 70 lines (the same count).
//! - **Asked of the talk's own model, which answers without thinking first:** thinking, it was behind the talk's whole
//!   answer in 19 of 40.
//! - **The rest has one teller.** Given its words and told that it follows, the talk told it too, in 14 of 39. So where it
//!   is said, the talk hasn't its words.
//! - **The rest and nothing else:** it is said as it was written, and nothing of the talk's. **The rest and something
//!   else,** also where the second question has no answer: the talk is asked anew, without the words and told that they
//!   follow, and they are said behind its answer. **"No", and no answer:** the talk's answer, with the words before it, and
//!   the rest stays for the next line. It goes when it was heard, at a stop, a forget, or after a while.
//! - **Nobody waits for them.** They go out at a pause in the line, as the talk does, and nothing of that is said or done
//!   before. Where the talk's own answer is whole and the questions have none, that is a "no".
//! - **One rest at a time.** Of two the newer one is asked of first, and the older only after its "no". It ends with its
//!   answer: a newer line, or a stop, leaves nothing running that nobody reads.
//! - **Not before somebody who came in since:** nobody can tell which words are private. It is looked at as they are
//!   asked, and once more right before the rest is said.
//! - **Not behind a question of the lamp's own** that waits for their yes, or a story would stand between the two.
use crate::for_me::first_word_of;
use crate::held::squeezed;
use crate::let_off::quoted;
use crate::model::{Ask, Model, Piece};
use crate::{Answer, Line, Mind, Own, Sayer, marks, quiet};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Whether they want the rest.
const WANTED: &str = include_str!("rest.md");
/// Whether there is anything to change, do or answer before it.
const FIRST: &str = include_str!("rest_first.md");
/// Told the talk where the rest is said behind its answer.
const FOLLOWS: &str = "You had more to say, and they want it: it comes by itself right after your answer, word for \
word as you had it. Your answer is only for what else they say now, and ends as a statement.";
/// Told the talk where the rest is wanted, and somebody came in meanwhile.
const WAITS: &str = "You had more to say, and it waits until whoever came in since is gone. If they ask for it, say so.";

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
    /// The ask that told them what their agent brought, where it is the rest of that.
    pub job: Option<String>,
}

impl Rest {
    /// What the talk is told of it in place of its words: how far they heard it, and what comes of the rest, `then`.
    fn without_its_words(&self, then: &str) -> String {
        // A program's note was said to nobody's words.
        let of = match self.about.as_str() {
            "" => "an answer of yours".to_owned(),
            about => format!("your answer to {}", quoted(about)),
        };
        format!(
            "(For you to know: {of}, begun {}, was cut off as you were speaking. They heard: {} {then})",
            crate::ago(self.began.elapsed()),
            quoted(&self.heard)
        )
    }

    /// Takes its words out of `own`, the last lines the talk is told.
    pub(crate) fn leave_out(&self, own: &mut [Own]) {
        let words = squeezed(&self.unheard);
        for line in own.iter_mut() {
            let theirs = squeezed(&line.unheard);
            if words.contains(&theirs) || theirs.contains(&words) {
                line.unheard.clear();
            }
        }
    }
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
pub(crate) enum Wants {
    Rest,
    Both,
}

/// Whether they want a rest, on its way. Dropped, it is asked no more.
pub(crate) struct Asking {
    /// What is asked of, and the words said now.
    rests: Vec<Rest>,
    words: String,
    task: JoinHandle<Option<(Rest, Wants)>>,
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The talk's own answer was whole, and the question had none.
struct TooLate;

impl Asking {
    /// Its answer, unless the talk's own, in `pieces`, is whole before it: nobody waits for it longer than that. What
    /// `came` of the talk meanwhile is kept.
    async fn or_whole(
        &mut self,
        pieces: &mut mpsc::Receiver<Piece>,
        came: &mut Vec<Piece>,
    ) -> Result<Option<(Rest, Wants)>, TooLate> {
        loop {
            tokio::select! {
                biased;
                wanted = &mut self.task => return Ok(wanted.ok().flatten()),
                piece = pieces.recv() => {
                    let on = matches!(piece, Some(Piece::Text(_) | Piece::Calls(_)));
                    came.extend(piece);
                    if !on {
                        return Err(TooLate);
                    }
                }
            }
        }
    }
}

fn ask(question: &str, rest: &Rest, words: &str) -> Ask {
    let (mut text, mut left) = (String::new(), question.trim_end());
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

/// Whether an ask is one of the two questions.
pub(crate) fn is_asked(ask: &Ask) -> bool {
    let content = ask
        .messages
        .last()
        .and_then(|last| last["content"].as_str());
    let opening = |question: &str| {
        question
            .split("{about}")
            .next()
            .unwrap_or_default()
            .to_owned()
    };
    content.is_some_and(|content| content.starts_with(&opening(WANTED)))
}

/// The first word of an answer; none for anything but a yes or a no.
fn is_yes(word: &str) -> Option<bool> {
    match word.to_ascii_lowercase().as_str() {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

/// The answer to `question`, which is asked at once and over at its first word.
fn answer(
    model: &dyn Model,
    question: &str,
    rest: &Rest,
    words: &str,
) -> impl Future<Output = Option<bool>> + use<> {
    let pieces = model.ask(ask(question, rest, words));
    async {
        match first_word_of(pieces).await {
            Ok(word) => is_yes(&word),
            Err(why) => {
                eprintln!(
                    "pai-mind: whether they want the rest isn't known: {}",
                    why.0
                );
                None
            }
        }
    }
}

/// What `words` want of `rest`; none without a yes to it, and then the other question is let go. With no answer to that
/// one, the talk is asked: what somebody asks for isn't lost.
async fn wanted_of(model: &dyn Model, rest: &Rest, words: &str) -> Option<Wants> {
    let wanted = answer(model, WANTED, rest, words);
    let first = answer(model, FIRST, rest, words);
    tokio::pin!(wanted, first);
    let mut before = None;
    let wanted = loop {
        tokio::select! {
            biased;
            yes = &mut wanted => break yes,
            yes = &mut first, if before.is_none() => before = Some(yes),
        }
    };
    if wanted != Some(true) {
        return None;
    }
    let before = match before {
        Some(yes) => yes,
        None => first.await,
    };
    match before {
        Some(false) => Some(Wants::Rest),
        _ => Some(Wants::Both),
    }
}

/// What whoever says `line` has said by now that is answered with it. What somebody else said before it is no word of
/// theirs.
fn said_now(line: &Line) -> String {
    let theirs = line.earlier.iter();
    let theirs = theirs.filter(|before| before.face == line.face);
    let said: Vec<_> = (theirs.map(|before| before.words.as_str()))
        .chain([line.words.as_str()])
        .collect();
    said.join("\n")
}

impl Mind {
    /// Asks whether `line` leaves them wanting one of `rests`; none where nothing is kept for them, for a program's note
    /// and for a care turn. It goes out at a pause in the line already, beside the talk that is begun there.
    pub(crate) fn ask_rest(&self, line: &Line, rests: Vec<Rest>) -> Option<Asking> {
        if rests.is_empty() || line.is_note() || line.care || !line.worded() {
            return None;
        }
        let model = Arc::clone(&self.model);
        let words = said_now(line);
        let (of, said) = (rests.clone(), words.clone());
        let task = tokio::spawn(async move {
            for rest in of.into_iter().rev() {
                if let Some(wants) = wanted_of(model.as_ref(), &rest, &said).await {
                    return Some((rest, wants));
                }
            }
            None
        });
        Some(Asking { rests, words, task })
    }

    /// Before anything is said to `line`, in `turn`: whether they want the rest of what was cut, as asked at a pause or
    /// asked now. Given is the one that is all they want. One that follows the talk's answer is in `answer`: then the talk
    /// is asked anew, without its words, and `begun` is let go.
    pub(crate) async fn rest_first(
        &self,
        (turn, line): (u64, &Line),
        first: &mut crate::begun::Asking,
        begun: &mut Option<mpsc::Receiver<Piece>>,
        answer: &mut Answer,
    ) -> Option<Rest> {
        let asked = first.rest.take();
        let rests = self.held.rests();
        // The same words about the same rests are asked of once.
        let same = asked.filter(|asked| {
            asked.rests == rests && crate::aloud::same_words(&asked.words, &said_now(line))
        });
        let mut asking = same.or_else(|| self.ask_rest(line, rests))?;
        let mut pieces = begun
            .take()
            .unwrap_or_else(|| (self.model).ask_telling(first.first.ask.clone(), first.by.taken()));
        let (mut came, turned) = (Vec::new(), self.turned.notified());
        let wanted = if self.newest.load(Ordering::SeqCst) != turn {
            Ok(None)
        } else {
            tokio::select! {
                biased;
                () = answer.out.closed() => Ok(None),
                () = turned => Ok(None),
                wanted = asking.or_whole(&mut pieces, &mut came) => wanted,
            }
        };
        *begun = Some(crate::begun::after(came, pieces));
        if wanted.is_err() {
            eprintln!(
                "pai-mind: line {}: its answer was whole before anybody knew whether they want the rest",
                line.line
            );
        }
        let (rest, wants) = wanted.ok().flatten()?;
        let waits = self.waits_for_them_to_go(&rest);
        if wants == Wants::Rest && !waits {
            return Some(rest);
        }
        *begun = None;
        let told = rest.without_its_words(if waits { WAITS } else { FOLLOWS });
        self.first_without(line, first, rest.clone(), told).await;
        answer.rest = (!waits).then_some(rest);
        None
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
            job: None,
        };
        for question in [WANTED, FIRST] {
            let ask = ask(question, &rest, "Louder.\nPlease.");
            let text = ask.messages[0]["content"].as_str().unwrap();
            let told = "\nThey had said: \"a story\"\nThey heard: \"One 'two'.\"\nThey have not heard yet: \"Three {words}.\"\n\
                    Somebody says now: \"Louder. Please.\"\n";
            assert!(text.contains(told), "{text}");
            assert!(text.ends_with("one word: yes or no."), "{text}");
        }
    }

    /// The talk that a rest follows hasn't its words from anywhere, and knows what they heard.
    #[test]
    fn the_talk_before_a_rest_has_none_of_its_words() {
        let rest = Rest {
            decision: "d-1".to_owned(),
            about: "a story".to_owned(),
            heard: "One day.".to_owned(),
            unheard: "Then a whale came.".to_owned(),
            by: Sayer::default(),
            began: Instant::now(),
            job: None,
        };
        let own = |text: &str, unheard: &str| Own {
            ago: Duration::from_secs(5),
            theirs: false,
            by: Sayer::default(),
            text: text.to_owned(),
            cut: true,
            as_is: false,
            of: vec!["l-1".to_owned()],
            unheard: unheard.to_owned(),
        };
        let mut lines = [
            own("One day.", "Then a  whale came."),
            own("It's", "ten o'clock."),
        ];
        rest.leave_out(&mut lines);
        assert_eq!(lines, [own("One day.", ""), own("It's", "ten o'clock.")]);
        let told = rest.without_its_words(FOLLOWS);
        assert!(
            told.contains("They heard: \"One day.\" You had more to say"),
            "{told}"
        );
        assert!(!told.contains("whale"), "{told}");
    }

    #[test]
    fn only_a_yes_is_one() {
        for (answer, told) in [
            ("yes", Some(true)),
            ("Yes", Some(true)),
            ("No", Some(false)),
            ("They", None),
            ("", None),
        ] {
            assert_eq!(is_yes(answer), told, "{answer}");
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
