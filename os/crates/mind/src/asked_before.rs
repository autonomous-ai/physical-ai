//! Whether the lamp's own words ask once more for what somebody has left open. The thinking wishes a question
//! anew every few seconds and isn't told of its own words: it asked a stranger's name eight times in six
//! minutes, and somebody about one bag five times in five (#12964, 26 Dec). Told how often it had asked, it
//! still did 9 times of 30; and a line of its own for what it had made up its mind about it never wrote.
//!
//! - **Asked here,** once the words are there and before they are said, beside [`crate::guest`]'s question:
//!   the talk has what was said lately, its own lines among it.
//! - **By itself:** the model that words a question and judges at once whether to ask it asks it.
//! - **Only the repeat stays unsaid,** and the thinking is told why. Where somebody may be hurt it is asked
//!   as often as the lamp likes.
use crate::for_me::{one_word, quoted};
use crate::model::Ask;
use crate::{Mind, Own};
use serde_json::Value;
use std::time::Instant;

/// The question.
const QUESTION: &str = include_str!("asked_before.md");

/// What was said lately, as the question is told it, when any of it is the lamp's own; `lately` is the list as
/// the wording has it. With nothing of its own said there is nothing it can have asked.
pub(crate) fn told(own: &[Own], lately: &str) -> Option<String> {
    let its_own = own
        .iter()
        .any(|line| line.lamps() && !line.text.trim().is_empty());
    its_own.then(|| lately.trim().to_owned())
}

/// Who is there now, and for how long: somebody who came after a question never heard it.
fn there_now(world: Option<&Value>) -> String {
    let people = world.and_then(|world| world["people"].as_array());
    let since = |one: &Value| {
        let here_us = one["here_s"].as_u64()?.saturating_mul(1_000_000);
        Some(crate::now::for_how_long(here_us))
    };
    let long: Vec<String> = (people.into_iter().flatten()).filter_map(since).collect();
    match long.as_slice() {
        [] => "nobody it sees".to_owned(),
        [one] => format!("somebody, for {one}"),
        all => format!("{} people, for {}", all.len(), all.join(" and for ")),
    }
}

impl Mind {
    /// Whether the lamp's own `words` ask them once more for what they have left open, by what was said
    /// `lately`, known by `until`. With no answer they are said: nothing is lost to a question.
    pub(crate) async fn asks_again(&self, lately: &str, words: &str, until: Instant) -> bool {
        let there = there_now(self.world().await.as_ref());
        let asked = format!(
            "{lately}\nThere now: {there}.\nThe lamp is about to say: {}",
            quoted(words)
        );
        let ask = Ask::line(QUESTION.trim_end(), &asked, Vec::new());
        let word = tokio::time::timeout_at(until.into(), one_word(&*self.model, ask)).await;
        let why = match word {
            Ok(Ok(word)) => return word.eq_ignore_ascii_case("yes"),
            Ok(Err(why)) => why.0,
            Err(_) => "no answer in time".to_owned(),
        };
        eprintln!("pai-mind: whether it asked them this before isn't known: {why}");
        false
    }
}
