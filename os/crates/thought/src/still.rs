//! Whether a remark that waited until there was room is still so by then: a question of one word to the stream's model, beside the
//! thoughts ([`crate::stream::Stream`]). Only its words say what it was about, so nothing else here can tell that it has passed.
use pai_mind::model::Ask;
use serde_json::json;
use std::time::Duration;

/// What it is asked.
const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/still.md");
/// The most its first word may take: there is room only for as long as nobody speaks. Without an answer by then it is said as it is.
pub const WITHIN: Duration = Duration::from_secs(3);

/// The question of `what`, which came to it `came` ago, with how things are `now` and what has happened `since`.
pub(crate) fn ask(what: &str, came: &str, now: &str, since: &str) -> Ask {
    let since = match since.is_empty() {
        true => "Nothing has happened since that you know of.\n".to_owned(),
        false => format!("What has happened since, oldest first:\n{since}"),
    };
    let told = format!("What came to your mind to say, {came}: \"{what}\"\n\n{now}{since}");
    let messages = vec![
        json!({"role": "system", "content": PROMPT.trim()}),
        json!({"role": "user", "content": told.trim_end()}),
    ];
    Ask {
        messages,
        ..Ask::default()
    }
    .of("whether it is still so", pai_mind::model::A_WORD)
}

/// Whether `answer` says so in its first word. Anything else has it said, as before.
pub(crate) fn has_passed(answer: &str) -> bool {
    let word = answer.split_whitespace().next().unwrap_or_default();
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    word.eq_ignore_ascii_case("passed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_passed_lets_it_go() {
        assert!(["passed", "Passed.", " **passed** by now"].map(has_passed) == [true; 3]);
        assert!(["still", "", "It has passed", "not passed"].map(has_passed) == [false; 4]);
    }
}
