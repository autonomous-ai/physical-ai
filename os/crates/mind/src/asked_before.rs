//! Whether the lamp's own words bring up once more what somebody has left open. The thinking wishes for the
//! same thing anew every few seconds and isn't told of its own words: it asked a stranger's name eight times in
//! six minutes, and 35 of its 77 remarks in an hour and a half were about one bag (#12964, #12992, 26 Dec). Told
//! how often it had asked, it still did 9 times of 30; and a line of its own for what it had made up its mind
//! about it never wrote.
//!
//! - **Asked here,** once the words are there and before they are said, beside [`crate::guest`]'s question: the
//!   model that words a remark and judges at once whether to say it says it.
//! - **In small questions,** each with one thing to judge: is it one of its lines once more, and which; then,
//!   side by side, did anybody take that one up since, and may somebody there be hurt. All of it in one question
//!   found 82 of 100 and silenced a new face's greeting 4 times in 5 (Bench M2).
//! - **What can be known isn't asked:** the lamp's own lines are those said while whoever is there now was there.
//!   With none of them there is nothing it can have brought up, and nobody is asked. Nor whether it was taken
//!   up, when nobody has said a word since.
//! - **Only the repeat stays unsaid,** and the thinking is told why. Where somebody may be hurt it is asked as
//!   often as the lamp likes.
use crate::for_me::quoted;
use crate::model::{Ask, Piece};
use crate::{Mind, Own, Sayer, ago};
use pai_msgs::WorldHappened;
use serde::Deserialize;
use serde_json::Value;
use std::time::{Duration, Instant};

/// Which of its lines is it once more, if any?
const SAME: &str = include_str!("same_again.md");
/// Did anybody take that one up since?
const TAKEN: &str = include_str!("taken_up.md");
/// May somebody there be hurt?
const HURT: &str = include_str!("may_be_hurt.md");

/// What the lamp may be about to bring up again.
pub(crate) struct Before {
    /// Its own lines, oldest first, that whoever is there now was there for.
    its: Vec<Own>,
    /// All that was said lately, as the wording is told it, and what that was made of.
    lately: String,
    own: Vec<Own>,
    now: Sayer,
    world: Option<Value>,
}

/// By the lamp's last lines, `own`, and who `world` has there `now`. None when it has said nothing to them.
pub(crate) fn before(
    own: &[Own],
    now: &Sayer,
    lately: &str,
    world: Option<&Value>,
) -> Option<Before> {
    let people = world.and_then(|world| world["people"].as_array());
    let here = people.into_iter().flatten();
    let here = here.filter_map(|one| one["here_s"].as_u64()).max();
    let there = |own: &&Own| here.is_none_or(|here| own.ago <= Duration::from_secs(here));
    let mut its: Vec<Own> = (own.iter())
        .filter(|own| own.lamps() && !own.text.trim().is_empty())
        .filter(there)
        .cloned()
        .collect();
    its.sort_by_key(|own| std::cmp::Reverse(own.ago));
    (!its.is_empty()).then(|| Before {
        its,
        lately: lately.trim().to_owned(),
        own: own.to_vec(),
        now: now.clone(),
        world: world.cloned(),
    })
}

impl Before {
    /// Whether anybody has said a word less than `since` ago: by whose each kept line is, and by what the room
    /// heard. Never by how a line reads.
    fn said_since(&self, since: Duration) -> bool {
        let theirs = (self.own.iter()).any(|own| own.theirs && own.ago < since);
        let happened = self.world.as_ref().and_then(|world| world.get("happened"));
        let happened = happened.and_then(|list| WorldHappened::deserialize(list).ok());
        let from_us = u64::try_from(since.as_micros())
            .map_or(0, |since| crate::clock::now_us().saturating_sub(since));
        let mut entries = happened.into_iter().flat_map(|list| list.entries);
        theirs || entries.any(|entry| entry.heard.is_some() && entry.at_us > from_us)
    }
}

/// Its own lines as the question has them, each with its number.
fn numbered(its: &[Own]) -> String {
    let line =
        |(at, own): (usize, &Own)| format!("{}. {}: {}", at + 1, ago(own.ago), quoted(&own.text));
    let lines: Vec<String> = its.iter().enumerate().map(line).collect();
    lines.join("\n")
}

/// The first word or number of an answer.
fn first(text: &str) -> Option<String> {
    let mut words = text.split(|c: char| !c.is_alphanumeric());
    words.find(|word| !word.is_empty()).map(str::to_lowercase)
}

impl Mind {
    /// Whether the lamp's own `words` bring up once more what they have left open, known by `until`, and nobody
    /// there may be hurt. With a question nobody answers they are said: nothing is lost to it.
    pub(crate) async fn again(&self, before: &Before, words: &str, until: Instant) -> bool {
        let words = quoted(words);
        let its = numbered(&before.its);
        let same = format!("It has said:\n{its}\nIt is about to say: {words}");
        let same = self.small_word(SAME, same, until).await;
        let line = same.and_then(|number| number.parse::<usize>().ok());
        let Some(line) = line.and_then(|n| before.its.get(n.checked_sub(1)?)) else {
            return false;
        };
        let world = before.world.as_ref();
        let since = self.lately_since(&before.own, &before.now, world, line.ago);
        let taken = async {
            // Its own words are no answer to it.
            if !before.said_since(line.ago) {
                return Some("no".to_owned());
            }
            let said = format!("The lamp said, {}: {}", ago(line.ago), quoted(&line.text));
            let taken = format!("{said}\nSaid since:\n{}", since.trim());
            self.small_word(TAKEN, taken, until).await
        };
        let hurt = format!(
            "Said:\n{}\nThe lamp is about to say: {words}",
            before.lately
        );
        let (taken, hurt) = tokio::join!(taken, self.small_word(HURT, hurt, until));
        let no = |word: &Option<String>| word.as_deref() == Some("no");
        let again = no(&taken) && no(&hurt);
        eprintln!(
            "pai-mind: it has brought this up before, {}: taken up since: {taken:?}, somebody may be hurt: {hurt:?}: it is {}",
            ago(line.ago),
            if again { "left unsaid" } else { "said" }
        );
        again
    }

    /// The model's one word or number to a small question, or none by `until`.
    async fn small_word(&self, question: &str, asked: String, until: Instant) -> Option<String> {
        let ask = Ask::line(question.trim_end(), &asked, Vec::new());
        let mut pieces = self.model.ask(ask);
        let whole = async {
            let mut text = String::new();
            while let Some(piece) = pieces.recv().await {
                match piece {
                    Piece::Text(more) => text.push_str(&more),
                    Piece::Done => return first(&text),
                    _ => return None,
                }
            }
            None
        };
        let word = tokio::time::timeout_at(until.into(), whole).await.ok();
        if word.as_ref().is_none_or(Option::is_none) {
            eprintln!("pai-mind: whether it brought this up before isn't known");
        }
        word.flatten()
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
        let now = Sayer::default();
        let its = |world: Value| {
            let before = before(&own, &now, "", Some(&world))?;
            Some(numbered(&before.its))
        };
        let here = |s: &[u64]| {
            let people: Vec<Value> = s.iter().map(|s| json!({"here_s": s})).collect();
            its(json!({"people": people}))
        };
        let all = Some("1. 4 min ago: \"Ooh, a red bag!\"\n2. 2 min ago: \"Ten.\"".to_owned());
        assert_eq!(here(&[600]), all);
        assert_eq!(here(&[30, 600]), all, "one of them was there");
        assert_eq!(here(&[200]), Some("1. 2 min ago: \"Ten.\"".to_owned()));
        assert_eq!(here(&[30]), None);
        assert_eq!(its(json!({})), all, "nobody it sees");
        assert!(before(&own[1..2], &now, "", None).is_none());
    }
}
