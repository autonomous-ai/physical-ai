//! What the lamp asks a person before it does it, as it can't be undone or a word may have been
//! misheard: forgetting everything about them ([`crate::forget_me`], contract 0.297), and a skill that
//! asks first, as folding up to turn itself off does (contract 0.320).
//!
//! - **The question** is open until the next line said to the lamp, as "which work?" is
//!   ([`crate::tasks::AskedWhich`]): that line is the yes, or nothing is done. It stands only once it was
//!   said and any of it was heard, and while it is the last thing the lamp said: after "Shall I dim the
//!   light?" a yes is to that.
//! - **Whether it was a yes** the model is asked once more by itself, with nothing else to do ([`is_yes`]):
//!   with an answer to give and a function to choose besides, it took "Will you still know my name?"
//!   for one.
use crate::model::{Ask, Model};
use serde_json::{Value, json};
use std::time::Duration;

/// Somebody was asked for their yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The function that waits for it.
    pub function: String,
    /// What they were asked, as it goes on from "You asked somebody".
    pub whether: String,
    /// Memory's id of who was asked, when only their own yes counts.
    pub person: Option<String>,
    /// The line the question answered.
    pub line: String,
    pub at_us: u64,
    /// The lamp said something after it was told to ask: until then nobody was.
    pub said: bool,
    /// The words it asked with.
    pub question: String,
}

impl Asked {
    /// Whether the lamp said something else since, by `own`, its last lines: a yes may be to that.
    pub fn spoken_past(&self, own: &[crate::Own], now_us: u64) -> bool {
        let since = Duration::from_micros(now_us.saturating_sub(self.at_us));
        own.iter().any(|line| {
            line.lamps()
                && line.ago < since
                && !line.text.trim().is_empty()
                && !line.of.contains(&self.line)
        })
    }
}

/// Whether they said yes, as the model is asked it. Beside its answer and its choice of a function it
/// took a question or a doubt for a yes 5 times of 20, and by itself 0 of 60, with every one of 30
/// yeses seen. "Yes, but what happens to my timers?" passed until the last words stood here: then 0 of
/// 130, and 60 of 60 yeses (core-loop-m2 on #12964, 26 Dec, on forgetting everything).
fn did_they(whether: &str) -> String {
    format!(
        "You asked somebody {whether}. You are given your question and what they said next. Did they say \
         yes to it? Answer with one word: yes or no. If they ask something back, doubt it, want something \
         changed first or speak of something else, it isn't a yes, even when it begins with one."
    )
}

/// Whether `words` are a yes to what they were `asked`. With no clear yes it is none.
pub async fn is_yes(model: &dyn Model, asked: &Asked, words: &str) -> bool {
    let quoted = |words: &str| words.trim().replace('"', "'");
    let told = format!(
        "You asked: \"{}\"\nThey said: \"{}\"",
        quoted(&asked.question),
        quoted(words)
    );
    let system = did_they(&asked.whether);
    match crate::for_me::one_word(model, Ask::line(&system, &told, Vec::new())).await {
        Ok(word) => word.eq_ignore_ascii_case("yes"),
        Err(why) => {
            let function = &asked.function;
            eprintln!(
                "pai-mind: whether they said yes to {function} isn't known: {}",
                why.0
            );
            false
        }
    }
}

/// Beside the next line, once they were asked.
pub fn note(asked: &Asked, now_us: u64) -> String {
    if asked.function == crate::forget_me::FORGET_ME {
        return crate::forget_me::note(asked, now_us);
    }
    let (ago, whether, function) = (ago(asked, now_us), &asked.whether, &asked.function);
    format!(
        "(For you to know, not to answer: {ago} you asked them {whether}. If this is their yes, call \
         {function} with yes, before you say anything. If they ask something about it, answer that and \
         ask again. Nothing is done before a clear yes.)"
    )
}

pub(crate) fn ago(asked: &Asked, now_us: u64) -> String {
    crate::ago(Duration::from_micros(now_us.saturating_sub(asked.at_us)))
}

/// What the model is told of a skill's function that waits for a yes: to ask for it.
pub fn ask_first(whether: &str) -> Value {
    json!({"ok": false, "why": crate::tasks::ASK_FIRST,
        "next": format!("Nothing is done yet. If they asked something about it, answer that first. Ask \
                         them shortly {whether}. Then wait.")})
}

/// The same function, as the model is given it: with `yes`, and told that it asks first.
pub fn declared(mut function: Value) -> Value {
    let about = function["function"]["description"]
        .as_str()
        .unwrap_or_default();
    let about = format!(
        "{about} Nothing is done at the first call: you are told what to ask them. Once they have said yes \
         to that, call it with `yes`."
    );
    function["function"]["description"] = about.into();
    function["function"]["parameters"]["properties"]["yes"] = json!({"type": "boolean",
        "description": "true only when what they say now is a yes to your question. Leave it out otherwise."});
    function
}
