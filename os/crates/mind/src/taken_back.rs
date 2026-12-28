//! They asked the lamp for something, and a stop came before it was done: nothing of it is done, and nobody has told them. "Stop
//! watching my desk", and 0.4 s later a word of somebody else's that sounded like "stop": it went on looking, and they thought it
//! didn't (the virtual lamp and the real one, 28 Dec, #13038).
//!
//! - **A stop stays a stop:** it ends the answer and what the answer hasn't done yet, at once and whoever said it.
//! - **A question of its own,** once it has ended: with what they asked and what was heard for the stop, do they still want it?
//!   "No, wait, leave it on" takes it back, "Stop it, Max!" doesn't, and "Stop." behind "don't look at me" is the same wish once
//!   more. Still wanted it said so 29 times of 30, taken back 27 of 30 (28 Dec).
//! - **Where they do, or no word comes, they are owed a question** ([`crate::owed`]): whether the lamp still should. Their yes makes
//!   just that call.
//! - **Said again,** and done with that: nothing is owed any more, asked or not ([`crate::held::Held::done_since`]).
//! - **Two things in one sentence** are asked about one by one, each with the call it is about: one may have been done before the stop.
//! - **Not asked about:** a stop by hand, as whoever presses it knows that they did; what tells or moves for a moment ([`crate::undone::lasts`]), and what is between the two of them, which
//!   isn't said aloud.
use crate::asked_first::{Asked, For, Whose};
use crate::model::{A_WORD, Ask, Call};
use crate::{
    Line, Mind, NEWER_LINE_LOOK_EVERY, NEWER_LINE_WAIT_MOST, acts, clock, for_me, let_off,
    newer_line_pending, rules, undone,
};
use pai_msgs::CallKind;
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The question.
const QUESTION: &str = include_str!("taken_back.md");

/// What was heard for the stop, where it has no words.
const A_SOUND: &str = "only a sound that was like the word \"stop\", and no words";

/// Whether `call` was let go of before it was done, as `result` says, and is one they would miss.
pub(crate) fn is_missed(call: &Call, result: &Value) -> bool {
    result["ok"] == false
        && result["why"] == rules::why::CUT
        && undone::lasts(&call.name)
        && call.args[acts::BETWEEN_US] != true
}

/// Whether the two are for the same thing: one setting, whatever it is set to now, or the same in all but the words of a label.
pub(crate) fn is_the_same(one: &Call, two: &Call) -> bool {
    let what = |call: &Call| {
        let mut args = call.args.clone();
        if let Some(args) = args.as_object_mut() {
            args.retain(|key, _| match call.name.as_str() {
                acts::SET_SETTING => key == "name",
                acts::TURN_SKILLS => key == "skills",
                _ => ![crate::whose::ASKED_IN, "label", "text"].contains(&key.as_str()),
            });
        }
        args
    };
    // A wish or a reminder is its words, and nothing else tells two of them apart.
    let words = |call: &Call| call.args["text"].as_str().map(str::to_lowercase);
    let by_words = [acts::FROM_NOW_ON, acts::REMIND_WHEN, "remember"].contains(&one.name.as_str());
    one.name == two.name && what(one) == what(two) && (!by_words || words(one) == words(two))
}

/// The call as the talk is told it: which of what they asked wasn't done.
pub(crate) fn as_told(call: &Call) -> String {
    format!("{} {}", call.name, call.args)
}

fn question(they: &str, stop: Option<&str>) -> Ask {
    let stop = stop.map_or_else(|| A_SOUND.to_owned(), for_me::quoted);
    // Each place is filled once: words that look like one stay words.
    let (before, after) = QUESTION.split_once("{stop}").unwrap_or((QUESTION, ""));
    let text = before.replacen("{they}", &for_me::quoted(they), 1) + &stop + after.trim_end();
    Ask {
        messages: vec![serde_json::json!({"role": "user", "content": text})],
        ..Ask::default()
    }
    .of("whether they still want what a stop came before", A_WORD)
}

impl Mind {
    /// The sound of a stop is there at once, and its words come once its line is over: waits for those, else "No, wait, leave it
    /// on" was only a sound. No longer than an act waits for a newer line's.
    async fn stop_has_its_words(&self, line: &str, start_us: u64) {
        let began = Instant::now();
        let pending = || {
            self.senses.voice_line().is_some_and(|newer| {
                let known =
                    newer.0.words == Some(false) || self.senses.heard_line(&newer.0.line).is_some();
                !known && newer_line_pending(Some(&newer), None, line, start_us, clock::now_us())
            })
        };
        while began.elapsed() < NEWER_LINE_WAIT_MOST && pending() {
            tokio::time::sleep(NEWER_LINE_LOOK_EVERY).await;
        }
    }

    /// The answer to `line`, by `person`, was ended before `missed` were done ([`is_missed`]), each with its ask's id: where a stop
    /// ended it, asks beside it whether they still want them, and owes them the question then.
    pub(crate) fn was_it_taken_back(
        &self,
        line: &Line,
        person: Option<String>,
        missed: Vec<(String, Call)>,
    ) {
        let said_us = line.said_us();
        // The voice lets an answer go for a newer line too, and that one is told what wasn't done.
        let since = Duration::from_micros(clock::now_us().saturating_sub(said_us));
        let last = self.senses.judged();
        let stopped =
            last.is_some_and(|last| last.kind == CallKind::Stop && last.at.elapsed() <= since);
        if line.is_note() || !stopped {
            return;
        }
        let Some(mind) = self.me.upgrade().filter(|_| !missed.is_empty()) else {
            return;
        };
        let (they, cause, start_us) = (line.all_words(), line.line.clone(), line.start_us);
        let forgot_us = self.senses.forgot_us();
        tokio::spawn(async move {
            // The mind sees to that sleep itself, stop or no stop ([`crate::unheard`]): asked too, they were asked for what is done.
            let is_sleep = |(_, call): &(String, Call)| call.name == acts::GO_TO_SLEEP;
            let slept = || {
                let did = mind.held.did_for(std::slice::from_ref(&cause)).into_iter();
                let mut did = did.filter(|(_, result)| result["ok"] == true);
                did.any(|(call, _)| call.name == acts::GO_TO_SLEEP)
            };
            let mut missed = missed;
            if missed.iter().any(is_sleep) && (mind.will_sleep_by_itself(&cause).await || slept()) {
                missed.retain(|one| !is_sleep(one));
            }
            if missed.is_empty() {
                return;
            }
            mind.stop_has_its_words(&cause, start_us).await;
            let senses = Arc::clone(&mind.senses);
            let heard = tokio::task::spawn_blocking(move || senses.heard_since(said_us)).await;
            let heard = heard.unwrap_or_default().into_iter();
            let heard: Vec<String> = heard.filter_map(|line| line.words).collect();
            let stop = (!heard.is_empty()).then(|| heard.join(" "));
            let came = match mind.thinks_first.get() {
                None => "nobody to ask".to_owned(),
                Some(model) => {
                    let ask = question(&they, stop.as_deref());
                    let word = for_me::one_word(model.as_ref(), ask);
                    match tokio::time::timeout(let_off::WITHIN, word).await {
                        Ok(Ok(word)) if word.eq_ignore_ascii_case("no") => {
                            eprintln!(
                                "pai-mind: line {cause}: a stop came first, and they took it back"
                            );
                            return;
                        }
                        Ok(Ok(word)) if word.eq_ignore_ascii_case("yes") => {
                            "still wanted".to_owned()
                        }
                        Ok(Ok(_)) => "another word".to_owned(),
                        Ok(Err(why)) => why.0,
                        Err(_) => "no answer in time".to_owned(),
                    }
                }
            };
            if mind.senses.forgot_us() != forgot_us {
                return;
            }
            eprintln!(
                "pai-mind: line {cause}: a stop came first, and they are owed the question: {came}"
            );
            for (id, call) in missed {
                mind.owe_whether_still(&id, (person.clone(), said_us), &they, call);
            }
        });
    }
}

/// What they are asked, as it goes on from "You asked somebody" ([`Asked::whether`]).
fn whether(they: &str, call: &Call) -> String {
    format!(
        "whether you still should do what they had asked, before you were stopped: {}, and of that {}",
        for_me::quoted(they),
        as_told(call)
    )
}

/// The question the decision `id` puts to `person`, or to whoever is there: with their yes `call` is made.
pub(crate) fn asked(they: &str, call: &Call, person: Option<&str>, id: &str) -> Asked {
    let now_us = clock::now_us();
    Asked {
        of: For::Call {
            call: call.clone(),
            on_no: None,
        },
        whether: whether(they, call),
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
