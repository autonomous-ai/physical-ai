//! Whether an answer that was cut goes on now. "A bit louder" over a story set the sound, and the story was gone.
//!
//! - **Questions of their own,** and only while a rest is kept ([`crate::held`]). As a mark that the talk was to write
//!   behind its words, it came in 16 of 30 that wanted the rest (Bench M2 (b), 27 Dec): "Okay, louder!" beside the
//!   setting is a whole answer, and ended before the mark.
//! - **Two, side by side:** which rest do they want, if any, and what do they want before it: something to change, do or
//!   answer first, what they have heard once more, or nothing? The first alone was right in 69 of 70 lines (the same
//!   count), but "What did you say?" is a yes to it in 12 of 12, and as a yes or no the second lost 3 of those 12.
//! - **Asked of the model that thinks first:** without thinking it kept 6 of 20 requests ("Louder, the tap's running":
//!   nothing to do), and thinking all 20 (Bench M2 (b), 27 Dec).
//! - **The rest has one teller.** Given its words and told that it follows, the talk told it too, in 14 of 39. So where it
//!   is said, the talk hasn't its words.
//! - **The rest and nothing else:** it is said as it was written, and nothing of the talk's. **The rest and something
//!   else,** also where the second question has no answer: the talk is asked anew, without the words and told that they
//!   follow, and they are said behind its answer. **What they heard once more, none, and no answer:** the talk's answer, with the words before it, and
//!   the rest stays for the next line. It goes when it was heard, at a stop, a forget, or after a while.
//! - **Nothing of the talk is said or done before they are answered.** They go out at a pause in the line, as the talk does.
//!   In 19 of 40 the talk was whole first; taken for a none, that left them without what they wanted. They end as every
//!   question does: answered, or failed as its service goes silent, and then the talk's answer is said.
//! - **One question for all that are kept,** newest first, each with how long ago its answer began, and with what was said
//!   since. Asked of each by itself, without that, "can you hear me?" brought back a story from before a timer, and a line
//!   waited for the slowest of up to twelve (the lamp, 27 Dec). It ends with its answer: a newer line, or a stop, leaves
//!   nothing running that nobody reads.
//! - **Not of words that no line after them is told,** a sign-in's code: the talk gives it again by its own tool.
//! - **Not before somebody who came in since:** nobody can tell which words are private. It is looked at as they are
//!   asked, and once more right before the rest is said.
//! - **Not behind a question of the lamp's own** that waits for their yes, or a story would stand between the two.
use crate::asked_first::whole_of;
use crate::for_me::first_word_of;
use crate::held::squeezed;
use crate::let_off::quoted;
use crate::model::{A_WORD, Ask, Model, Piece};
use crate::{Answer, Line, Mind, Own, Sayer, marks, quiet};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Which rest they want, if any.
const WHICH: &str = include_str!("rest.md");
/// What they want before it: something changed, done or answered, what they heard once more, or nothing.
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
    /// The line it answered.
    pub line: String,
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

/// What a line wants of an answer that was cut: its rest alone, something else before that, or what they heard of it once
/// more, which the talk tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wants {
    Rest,
    Both,
    Again,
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

impl Asking {
    /// Its answer. What `came` meanwhile of the talk's own, in `pieces`, is kept.
    async fn answered(
        &mut self,
        pieces: &mut mpsc::Receiver<Piece>,
        came: &mut Vec<Piece>,
    ) -> Option<(Rest, Wants)> {
        let mut writes = true;
        loop {
            tokio::select! {
                biased;
                wanted = &mut self.task => return wanted.ok().flatten(),
                piece = pieces.recv(), if writes => {
                    writes = matches!(piece, Some(Piece::Text(_) | Piece::Calls(_)));
                    came.extend(piece);
                }
            }
        }
    }
}

/// One word is asked for, with `told` in the places the question has. Each is filled once: words that look like a place
/// stay words.
fn ask(question: &str, told: &[(&str, String)]) -> Ask {
    let (mut text, mut left) = (String::new(), question.trim_end());
    for (place, told) in told {
        let (before, after) = left.split_once(place).unwrap_or((left, ""));
        text = text + before + told;
        left = after;
    }
    Ask {
        messages: vec![json!({"role": "user", "content": text + left})],
        ..Ask::default()
    }
    .of("whether they want the rest", A_WORD)
}

/// Which of `rests`, the newest first, `words` want, if any, by what was said `since` the oldest.
fn ask_which(rests: &[Rest], since: &str, words: &str) -> Ask {
    let these = match rests.len() {
        1 => "an answer".to_owned(),
        n => format!("{n} answers, the newest first"),
    };
    let told = rests.iter().zip(1..).map(|(rest, n)| {
        format!(
            "{n}. {}. They had said: {}\n   They heard: {}\n   They have not heard yet: {}",
            crate::ago(rest.began.elapsed()),
            quoted(&rest.about),
            quoted(&rest.heard),
            quoted(&rest.unheard)
        )
    });
    let numbers: Vec<String> = (1..=rests.len()).map(|n| n.to_string()).collect();
    ask(
        WHICH,
        &[
            ("{these}", these),
            ("{rests}", told.collect::<Vec<_>>().join("\n")),
            ("{since}", since.to_owned()),
            ("{words}", quoted(words)),
            ("{numbers}", format!("{} or ", numbers.join(", "))),
        ],
    )
}

/// What `words` want before `rest`.
fn ask_first(rest: &Rest, words: &str) -> Ask {
    ask(
        FIRST,
        &[
            ("{about}", quoted(&rest.about)),
            ("{heard}", quoted(&rest.heard)),
            ("{unheard}", quoted(&rest.unheard)),
            ("{words}", quoted(words)),
        ],
    )
}

/// What they want of the rest they want. Without an answer the talk is asked: what somebody asks for isn't lost.
fn wants(first: Option<&str>) -> Wants {
    match first {
        Some(word) if word.eq_ignore_ascii_case("nothing") => Wants::Rest,
        Some(word) if word.eq_ignore_ascii_case("again") => Wants::Again,
        _ => Wants::Both,
    }
}

/// The place among `many` that an answer gives, from its number. None for "none", and for whatever else it says.
fn place(answer: &str, many: usize) -> Option<usize> {
    let word = answer.trim_start_matches(|c: char| !c.is_alphanumeric());
    let end = word.find(|c: char| !c.is_alphanumeric());
    let number: usize = word[..end.unwrap_or(word.len())].parse().ok()?;
    number.checked_sub(1).filter(|at| *at < many)
}

/// The one of `rests` that `words` want, and what they want before it. They come newest first, and all are asked of in one
/// question, with what was said `since`. What comes before the newest is asked beside it, and of an older one once that
/// is the one they want. Dropped, nothing is asked any more.
async fn wanted(
    model: Arc<dyn Model>,
    mut rests: Vec<Rest>,
    since: String,
    words: String,
) -> Option<(Rest, Wants)> {
    let which = whole_of(model.ask(ask_which(&rests, &since, &words)));
    let first = first_word_of(model.ask(ask_first(rests.first()?, &words)));
    tokio::pin!(which, first);
    let mut before = None;
    let which = loop {
        tokio::select! {
            biased;
            which = &mut which => break which,
            word = &mut first, if before.is_none() => before = Some(word),
        }
    };
    let at = which.as_deref().map(|which| place(which, rests.len()));
    // Whether one was wanted is told, and nothing of what was said.
    eprintln!(
        "pai-mind: of {} kept rests they want: {}",
        rests.len(),
        match at {
            Some(Some(at)) => (at + 1).to_string(),
            Some(None) => "none".to_owned(),
            None => "not known, it had no answer".to_owned(),
        }
    );
    let at = at.flatten()?;
    let before = match before {
        _ if at > 0 => first_word_of(model.ask(ask_first(&rests[at], &words))).await,
        Some(word) => word,
        None => first.await,
    };
    if let Err(why) = &before {
        eprintln!(
            "pai-mind: what they want before the rest isn't known: {}",
            why.0
        );
    }
    match wants(before.ok().as_deref()) {
        Wants::Again => None,
        wants => Some((rests.swap_remove(at), wants)),
    }
}

impl Mind {
    /// Asks whether `line` leaves them wanting one of `rests`; none where nothing is kept for them, for a program's note
    /// and for a care turn. It goes out at a pause in the line already, beside the talk that is begun there.
    pub(crate) fn ask_rest(&self, line: &Line, rests: Vec<Rest>) -> Option<Asking> {
        if rests.is_empty() || line.is_note() || line.care || !line.worded() {
            return None;
        }
        let model = Arc::clone(self.thinks_first.get()?);
        let words = line.said().theirs().words();
        let of = rests.iter().rev();
        let of: Vec<Rest> = of
            .filter(|rest| self.untold([&rest.decision]).is_none())
            .cloned()
            .collect();
        let since = self.since(of.last()?, &of, line);
        let task = tokio::spawn(wanted(model, of, since, words.clone()));
        Some(Asking { rests, words, task })
    }

    /// What was said since `oldest` began, before `line`, without the answers that are `told` of themselves. Without it each
    /// rest was asked of as if it had been cut just now: "can you hear me?" brought back a story from before a timer (the
    /// lamp, 27 Dec).
    fn since(&self, oldest: &Rest, told: &[Rest], line: &Line) -> String {
        let mut own = self.senses.own_lines();
        own.retain(|own| own.theirs || !told.iter().any(|rest| own.of.contains(&rest.line)));
        let world = self.senses.world();
        let answering: Vec<&str> = (line.earlier.iter())
            .map(|earlier| earlier.line.as_str())
            .chain([line.line.as_str()])
            .collect();
        let now = Sayer::seen(line.face.as_deref(), world.as_ref());
        let ago = oldest.began.elapsed();
        let said = self.lately_since(&own, &now, world.as_ref(), ago, &answering);
        said.trim().to_owned()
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
            asked.rests == rests
                && crate::aloud::same_words(&asked.words, &line.said().theirs().words())
        });
        let mut asking = same.or_else(|| self.ask_rest(line, rests))?;
        let mut pieces = begun
            .take()
            .unwrap_or_else(|| (self.model).ask_telling(first.first.ask.clone(), first.by.taken()));
        let (mut came, turned) = (Vec::new(), self.turned.notified());
        let wanted = if self.newest.load(Ordering::SeqCst) != turn {
            None
        } else {
            tokio::select! {
                biased;
                () = answer.out.closed() => None,
                () = turned => None,
                wanted = asking.answered(&mut pieces, &mut came) => wanted,
            }
        };
        *begun = Some(crate::begun::after(came, pieces));
        let (rest, wants) = wanted?;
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

    fn rest(line: &str, about: &str, heard: &str, unheard: &str) -> Rest {
        Rest {
            decision: format!("d-{line}"),
            line: line.to_owned(),
            about: about.to_owned(),
            heard: heard.to_owned(),
            unheard: unheard.to_owned(),
            by: Sayer::default(),
            began: Instant::now(),
            job: None,
        }
    }

    #[test]
    fn all_rests_are_asked_of_in_one_question() {
        let story = rest("l-1", "a story", "One \"two\".", "Three {words}.");
        let time = rest("l-2", "the time", "It's ten.", "And sunny.");
        let text = |ask: Ask| ask.messages[0]["content"].as_str().unwrap().to_owned();
        let since = "What was said:\n- 2 s ago, they said: \"{numbers}\"";
        let of_two = text(ask_which(&[time, story.clone()], since, "Louder.\nPlease."));
        for told in [
            "in the middle of 2 answers, the newest first:\n\n1. 0 s ago. They had said: \"the time\"\n",
            "\n2. 0 s ago. They had said: \"a story\"\n   They heard: \"One 'two'.\"\n   \
             They have not heard yet: \"Three {words}.\"\nWhat was said:\n- 2 s ago, they said: \"{numbers}\"\n\
             Somebody says now: \"Louder. Please.\"\n",
        ] {
            assert!(of_two.contains(told), "{told}\n--\n{of_two}");
        }
        assert!(of_two.ends_with("one word: 1, 2 or none."), "{of_two}");
        let of_one = text(ask_which(std::slice::from_ref(&story), "", "Louder."));
        assert!(
            of_one.contains("in the middle of an answer:\n\n1. "),
            "{of_one}"
        );
        assert!(of_one.ends_with("one word: 1 or none."), "{of_one}");
        let first = text(ask_first(&story, "Louder.\nPlease."));
        let told = "\nThey had said: \"a story\"\nThey heard: \"One 'two'.\"\nThey have not heard yet: \"Three {words}.\"\n\
                    Somebody says now: \"Louder. Please.\"\n";
        assert!(first.contains(told), "{first}");
        assert!(
            first.ends_with("one word: again, first or nothing."),
            "{first}"
        );
    }

    /// The talk that a rest follows hasn't its words from anywhere, and knows what they heard.
    #[test]
    fn the_talk_before_a_rest_has_none_of_its_words() {
        let rest = rest("l-1", "a story", "One day.", "Then a whale came.");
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
    fn only_a_number_is_a_rest_and_once_more_is_the_talks() {
        for (answer, at) in [
            ("1", Some(0)),
            ("**2**", Some(1)),
            ("2.", Some(1)),
            ("3", None),
            ("0", None),
            ("none", None),
            ("None.", None),
            ("They want it louder, 1", None),
            ("", None),
        ] {
            assert_eq!(place(answer, 2), at, "{answer:?}");
        }
        for (first, told) in [
            (Some("nothing"), Wants::Rest),
            (Some("Nothing"), Wants::Rest),
            (Some("first"), Wants::Both),
            (Some("They"), Wants::Both),
            (None, Wants::Both),
            (Some("again"), Wants::Again),
        ] {
            assert_eq!(wants(first), told, "{first:?}");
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
