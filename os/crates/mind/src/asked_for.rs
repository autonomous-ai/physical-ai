//! Whether anybody asked for what the lamp is about to keep from now on. A wish makes a sentence last: it is told before every
//! line and every step until somebody takes it back. Of eleven that the lamp kept in two days three were nobody's (28 Dec,
//! #13006): another device told what it does by itself, one said that it needn't be called by its name, and two people talked
//! about a lamp in a shop. Each was a line without its name that was taken for it, as will happen now and then.
//!
//! - **A question of its own,** beside the answer, which waits for nothing: in the whole talk it is one of a hundred things to
//!   see to. The wish is kept at once, as it was.
//! - **It is told what the judge is told** of the line ([`crate::for_me::told`]): whose voice it was among those heard, what
//!   the lamp itself was saying just then, and what was said before. With "somebody said" for all of it, it let through two of
//!   those three.
//! - **On a no the wish is taken back, and they are owed a question** ([`crate::owed`]): whether they meant the lamp. It is
//!   said when it is its turn, as any news is, and their yes keeps the wish again, this time unasked. Where the
//!   question brings neither word it is asked once more, and only then it is the same: a question too many costs less than what
//!   holds for good and nobody asked for. An answer thought about until its room was up is no answer: "until I'm off the phone",
//!   said to its face, was taken back for one (28 Dec), where the same question says yes in 30 of 30.
//! - **Said again meanwhile,** a wish is in doubt no more: only the newest line's own question counts, and nothing is owed of the
//!   one before it. Else the no to a line badly heard would take what they plainly asked for a moment later.
//! - **Ended by themselves meanwhile,** it is in doubt no more either: what a line ends is asked of these too ([`crate::let_off`]).
//! - **Not asked about:** one that takes another's place, as with it the older one would be gone; one between the two of them,
//!   which isn't said aloud again; and where there was no sound to mishear, a line typed or a program's note.
use crate::acts::{self, NOT_ANY_MORE};
use crate::asked_first::{self, Asked, For, Whose};
use crate::model::{A_WORD, Ask, Call};
use crate::{Answer, LINES_KEPT, Mind, Yes, clock, for_me, let_off};
use pai_msgs::memory_asked::TakeBack;
use serde_json::{Value, json};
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

/// A wish as memory has it, and whose it is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Of {
    pub person: Option<String>,
    pub kept: String,
}

#[derive(Default)]
pub(crate) struct Heard {
    /// The newest lines, the last one last.
    lines: Mutex<VecDeque<AsTold>>,
    /// The wishes whose question is still open, each with the id of the ask that kept it. The newest of a wish takes the place of
    /// one before it.
    asking: Mutex<Vec<(Of, String)>>,
}

impl Mind {
    /// `line` is over, and this is what the judge is `told` of it.
    pub(crate) fn heard_so(&self, line: &str, told: String) {
        let forgot_us = self.senses.forgot_us();
        if let Ok(mut heard) = self.heard.lines.lock() {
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
        let heard = self.heard.lines.lock().ok()?;
        let one = heard.iter().find(|one| one.line == line)?;
        (one.forgot_us == forgot_us).then(|| one.told.clone())
    }

    /// Asks beside the answer whether somebody asked for the wish that `call` of `line` has just kept, under memory's `id` on
    /// the list of `person`, as `result` tells it. `asked_as` is that ask's own id: one line, or one answer, can have two wishes. Where nobody did, or no word comes, it is taken back and they are asked.
    pub(crate) fn was_it_asked(
        &self,
        (line, asked_as): (&str, String),
        (call, id, person): (&Call, u64, Option<String>),
        result: &Value,
        answer: &Answer,
    ) {
        let (Some(kept), Some(mind)) = (result["now"].as_str(), self.me.upgrade()) else {
            return;
        };
        let args = &call.args;
        let wish = Of {
            person,
            kept: kept.to_owned(),
        };
        // Said again, or their yes: what was still in doubt of it isn't any more, and this line's own question counts.
        let in_doubt = self.settled(&wish);
        let stood = result["effect"] == json!(pai_msgs::Effect::Already) && !in_doubt;
        let changes = call.name != acts::FROM_NOW_ON || !args["number"].is_null();
        if stood || changes || answer.whose_yes(call).is_some() {
            return;
        }
        let of = answer.several.asked(call).ok().flatten();
        let of = of.map_or(line, |(one, _)| one.line.as_str()).to_owned();
        let (Some(told), Some(model)) = (self.how_heard(&of), self.thinks_first.get()) else {
            return;
        };
        let model = Arc::clone(model);
        let words = format!("{told}\nYou are about to keep: {}", for_me::quoted(kept));
        let ask = Ask::line(QUESTION.trim_end(), &words, Vec::new());
        let ask = ask.of("whether they asked for what it keeps", A_WORD);
        if let Ok(mut asking) = self.heard.asking.lock() {
            asking.push((wish.clone(), asked_as.clone()));
        }
        let (line, forgot_us) = (line.to_owned(), self.senses.forgot_us());
        let mut args = args.clone();
        if let Some(args) = args.as_object_mut() {
            args.remove(crate::whose::ASKED_IN);
        }
        tokio::spawn(async move {
            let forgotten = || mind.senses.forgot_us() != forgot_us;
            let mut asked_for = false;
            for more in ["", ", asked once more"] {
                let began = std::time::Instant::now();
                let word = for_me::one_word(model.as_ref(), ask.clone());
                let word = tokio::time::timeout(let_off::WITHIN, word).await;
                let (came, said) = match &word {
                    Ok(Ok(word)) if word.eq_ignore_ascii_case("yes") => ("they asked for it", true),
                    Ok(Ok(word)) if word.eq_ignore_ascii_case("no") => {
                        ("nobody asked for it", true)
                    }
                    Ok(Ok(_)) => ("another word", false),
                    Ok(Err(why)) => (why.0.as_str(), false),
                    Err(_) => ("no answer in time", false),
                };
                let ms = began.elapsed().as_millis();
                eprintln!("pai-mind: line {line}: a wish it kept: {came} ({ms} ms){more}");
                asked_for = came == "they asked for it";
                // Settled by themselves meanwhile, or forgotten: nobody asks any more.
                let open = (mind.heard.asking.lock()).is_ok_and(|asking| {
                    asking.iter().any(|(of, by)| (of, by) == (&wish, &asked_as))
                });
                if said || !open || forgotten() {
                    break;
                }
            }
            // Not once they have said it again.
            let counts = mind.heard.asking.lock().is_ok_and(|mut asking| {
                let before = asking.len();
                asking.retain(|(of, by)| (of, by) != (&wish, &asked_as));
                asking.len() < before
            });
            if counts && !asked_for && !forgotten() {
                mind.let_go_of_wish((&line, &asked_as), (wish, id), args)
                    .await;
            }
        });
    }

    /// They have said it again, or ended it themselves: lets go of what is still in doubt of a wish, its question and what they are
    /// owed of it. Whether there was any.
    pub(crate) fn settled(&self, wish: &Of) -> bool {
        let asking = self.heard.asking.lock().is_ok_and(|mut asking| {
            let before = asking.len();
            asking.retain(|(of, _)| of != wish);
            asking.len() < before
        });
        self.owes_no_more(wish) || asking
    }

    /// Takes back the wish `of`, which nobody seems to have asked for, and owes them the question.
    pub(crate) async fn let_go_of_wish(
        &self,
        (line, asked_as): (&str, &str),
        (of, id): (Of, u64),
        args: Value,
    ) {
        // It may have been written just now, and the world has it a moment later.
        let page = match self.remembered_by_memory(of.person.clone()).await {
            Some(page) => page,
            None => self.remembered(of.person.clone()).await,
        };
        let wishes = page.takes_back(of.person.as_deref());
        // That very one: another list may have the same words under the same number.
        let back = TakeBack::of(of.person.as_deref(), id);
        let Some(wish) =
            (wishes.into_iter()).find(|wish| wish.back == back && wish.text == of.kept)
        else {
            eprintln!("pai-mind: line {line}: that wish is on no list, so it is left");
            return;
        };
        let id = format!("{asked_as}-unasked");
        let shown = Call {
            id: id.clone(),
            name: NOT_ANY_MORE.to_owned(),
            args: json!({}),
        };
        let mut call = shown.clone();
        call.args[acts::TAKES] = json!(wish.back);
        call.args[acts::WAS] = json!(wish.text);
        // Owed before it is off the list: what they say of it meanwhile finds it on one of the two.
        self.owe_whether_meant(asked_as, of.clone(), args);
        let (actors, cause, ask) = (Arc::clone(&self.actors), line.to_owned(), id.clone());
        let result = tokio::task::spawn_blocking(move || {
            acts::act(actors.as_ref(), &[], &call, &ask, &cause).1
        })
        .await
        .unwrap_or(Value::Null);
        if result["ok"] == true {
            let now_us = clock::now_us();
            (self.held).did(line, now_us, vec![(id, shown, result)]);
        } else {
            self.owes_no_more(&of);
        }
    }

    /// What the talk is told in place of keeping the wish of `call`, where their yes to the question brought it and it
    /// doesn't count; none where it is to be kept.
    pub(crate) fn wish_may(&self, call: &Call, turn: u64, answer: &mut Answer) -> Option<Value> {
        if call.name != acts::FROM_NOW_ON {
            return None;
        }
        let whose = answer.whose_yes(call).cloned()?;
        let whether = whether(call.args["text"].as_str().unwrap_or_default());
        let asked = (acts::FROM_NOW_ON, whether.as_str(), whose);
        match self.their_yes(call, asked, turn, answer) {
            Yes::Said => None,
            Yes::Already(told) => Some(told),
            Yes::Cut => Some(acts::not_taken(crate::rules::why::CUT)),
            not_yet @ (Yes::AskFirst | Yes::SaidNo | Yes::TooSoon | Yes::HeldBack) => {
                Some(not_yet.asks(asked_first::ask_first(&whether)))
            }
        }
    }
}

/// What they are asked, as it goes on from "You asked somebody" ([`Asked::whether`]).
fn whether(wish: &str) -> String {
    format!(
        "whether they meant you with that, and want it from now on, until they take it back: {}",
        for_me::quoted(wish)
    )
}

/// The question the decision `id` puts to `person`, or to whoever is there, of the wish with `args`.
pub(crate) fn asked(args: &Value, person: Option<&str>, id: &str) -> Asked {
    let now_us = clock::now_us();
    Asked {
        of: For::Call {
            call: Call {
                id: "wish".to_owned(),
                name: acts::FROM_NOW_ON.to_owned(),
                args: args.clone(),
            },
            on_no: None,
        },
        whether: whether(args["text"].as_str().unwrap_or_default()),
        will: None,
        whose: person.map_or(Whose::Anybody, |id| Whose::Person(id.to_owned())),
        while_last: false,
        line: id.to_owned(),
        at_us: now_us,
        skill_files: None,
        first_us: now_us,
        said: true,
        // The voice says what was heard of it.
        partial: false,
        question: String::new(),
    }
}
