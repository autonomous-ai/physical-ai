//! What the lamp asks a person before it does it, as it can't be undone or a word may have been
//! misheard: forgetting everything about them ([`crate::forget_me`], contract 0.297), and a skill that
//! asks first, as folding up to turn itself off does (contract 0.320).
//!
//! - **The question** is open until the next line said to the lamp, as "which work?" is
//!   ([`crate::tasks::AskedWhich`]): that line is the yes, or nothing is done. It stands only once it was
//!   said and any of it was heard.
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

/// Whether they said yes, as the model is asked it. Beside its answer and its choice of a function it
/// took a question or a doubt for a yes 5 times of 20, and by itself 0 of 60, with every one of 30
/// yeses seen (core-loop-m2 on #12964, 26 Dec, on forgetting everything).
fn did_they(whether: &str) -> String {
    format!(
        "You asked somebody {whether}. You are given your question and what they said next. Did they say \
         yes to it? Answer with one word: yes or no. A question about it, a doubt or another subject isn't \
         a yes."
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
