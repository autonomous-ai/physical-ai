//! Whether the lamp's own words bring up once more what somebody has left open. The thinking wishes for the
//! same thing anew every few seconds and isn't told of its own words: it asked a stranger's name eight times in
//! six minutes, and 35 of its 77 remarks in an hour and a half were about one bag (#12964, #12992, 26 Dec). Told
//! how often it had asked, it still did 9 times of 30; and a line of its own for what it had made up its mind
//! about it never wrote.
//!
//! - **Asked here,** once the words are there and before they are said, beside [`crate::guest`]'s question: the
//!   model that words a remark and judges at once whether to say it says it.
//! - **In small questions,** each with one thing to judge: is it the same once more; then, side by side, did
//!   anybody take it up since, and can it wait. All of it in one question found 82 of 100 and silenced a new
//!   face's greeting 4 times in 5 (Bench M2).
//! - **What can be known isn't asked:** the lamp's own lines are those said while whoever is there now was there.
//!   With none of them there is nothing it can have brought up, and nobody is asked.
//! - **Only the repeat stays unsaid,** and the thinking is told why.
use crate::for_me::quoted;
use crate::guest::CANT_WAIT;
use crate::{Mind, Own, ago};
use serde_json::Value;
use std::time::{Duration, Instant};

/// Is it the same once more?
const SAME: &str = include_str!("same_again.md");
/// Did anybody take it up since?
const TAKEN: &str = include_str!("taken_up.md");

/// What the lamp may be about to bring up again.
pub(crate) struct Before {
    /// Its own lines, oldest first, that whoever is there now was there for.
    its: String,
    /// All that was said lately, as the wording is told it.
    lately: String,
}

/// By the lamp's last lines, `own`, and who `world` has there now. None when it has said nothing to them.
pub(crate) fn before(own: &[Own], lately: &str, world: Option<&Value>) -> Option<Before> {
    let people = world.and_then(|world| world["people"].as_array());
    let here = people
        .into_iter()
        .flatten()
        .filter_map(|one| one["here_s"].as_u64())
        .max();
    let there = |own: &&Own| here.is_none_or(|here| own.ago <= Duration::from_secs(here));
    let mut its: Vec<&Own> = (own.iter())
        .filter(|own| own.lamps() && !own.text.trim().is_empty())
        .filter(there)
        .collect();
    its.sort_by_key(|own| std::cmp::Reverse(own.ago));
    let its: Vec<String> = (its.iter())
        .map(|own| format!("- {}: {}", ago(own.ago), quoted(&own.text)))
        .collect();
    (!its.is_empty()).then(|| Before {
        its: its.join("\n"),
        lately: lately.trim().to_owned(),
    })
}

impl Mind {
    /// Whether the lamp's own `words` bring up once more what they have left open, known by `until`, and can
    /// wait. With a question nobody answers they are said: nothing is lost to it.
    pub(crate) async fn again(&self, before: &Before, words: &str, until: Instant) -> bool {
        let words = quoted(words);
        let Before { its, lately } = before;
        let same = format!("It has said:\n{its}\nIt is about to say: {words}");
        if self.guest_word(SAME, same, until).await.as_deref() != Some("yes") {
            return false;
        }
        let taken = format!("{lately}\nWhat it is about to bring up again: {words}");
        let wait = format!("Said:\n{lately}\nThe lamp means to say: {words}");
        let (taken, cant_wait) = tokio::join!(
            self.guest_word(TAKEN, taken, until),
            self.guest_word(CANT_WAIT, wait, until)
        );
        let again = taken.as_deref() == Some("no") && cant_wait.as_deref() == Some("no");
        eprintln!(
            "pai-mind: it has brought this up before: taken up since: {taken:?}, can't wait: {cant_wait:?}: it is {}",
            if again { "left unsaid" } else { "said" }
        );
        again
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sayer;
    use serde_json::json;

    /// Its own lines count for whoever heard them: not those from before they came, nor another's.
    #[test]
    fn it_has_said_nothing_to_somebody_who_has_just_come() {
        let line = |s: u64, text: &str, theirs: bool| Own {
            ago: Duration::from_secs(s),
            theirs,
            by: Sayer::default(),
            text: text.into(),
            cut: false,
            as_is: false,
            of: Vec::new(),
            misnamed: false,
            unheard: String::new(),
        };
        let own = [
            line(240, "Ooh, a red bag!", false),
            line(180, "What time is it?", true),
            line(170, "Ten.", false),
            line(20, "", false),
        ];
        let its = |world: Value| before(&own, "", Some(&world)).map(|before| before.its);
        let here = |s: &[u64]| {
            let people: Vec<Value> = s.iter().map(|s| json!({"here_s": s})).collect();
            its(json!({"people": people}))
        };
        let all = Some("- 4 min ago: \"Ooh, a red bag!\"\n- 2 min ago: \"Ten.\"".to_owned());
        assert_eq!(here(&[600]), all);
        assert_eq!(here(&[30, 600]), all, "one of them was there");
        assert_eq!(here(&[200]), Some("- 2 min ago: \"Ten.\"".to_owned()));
        assert_eq!(here(&[30]), None);
        assert_eq!(its(json!({})), all, "nobody it sees");
        assert!(before(&own[1..2], "", None).is_none());
    }
}
