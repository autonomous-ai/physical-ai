//! Whether the lamp's own words bring up once more what somebody has left open. The thinking wishes for the
//! same thing anew every few seconds and isn't told of its own words: it asked a stranger's name eight times in
//! six minutes, and 35 of its 77 remarks in an hour and a half were about one bag (#12964, #12992, 26 Dec). Told
//! how often it had asked, it still did 9 times of 30; and a line of its own for what it had made up its mind
//! about it never wrote.
//!
//! - **Asked here,** once the words are there and before they are said, beside [`crate::guest`]'s question: the
//!   model that words a remark and judges at once whether to say it says it.
//! - **In small questions, side by side,** each with one thing to judge: has it spoken of that thing, and in
//!   which line; did anybody take it up; may somebody there be hurt. All of it in one question found 82 of 100
//!   and silenced a new face's greeting 4 times in 5 (Bench M2). One after the other they came too late for the
//!   talk's time, and nothing was held back (the laptop team).
//! - **The thing, not the sentence:** asked for the same question or remark once more, the model was right that
//!   "Is the bag new?" is another than "What's in the bag?", and there are twenty of those in one bag.
//! - **What it is held against:** its last lines, and every remark of its own while whoever is there now was there.
//!   In the last lines alone, answers among them, the bag was gone after five minutes: of 77 remarks 52 would have
//!   been said, even by a judge that is never wrong, 14 of them on the bag. With the remarks of the visit 26, and 4.
//! - **What can be known isn't asked:** the lamp's own lines are those said while whoever is there now was there.
//!   With none of them there is nothing it can have brought up, and nobody is asked. Nor whether it was taken
//!   up, when nobody has said a word since.
//! - **Only the repeat stays unsaid,** and the thinking is told why. Where somebody may be hurt it is asked as
//!   often as the lamp likes.
use crate::for_me::quoted;
use crate::model::{Ask, Piece};
use crate::{Mind, Own, ago};
use pai_msgs::WorldHappened;
use serde::Deserialize;
use serde_json::Value;
use std::time::{Duration, Instant};

/// Has it spoken of that thing, and in which line?
const SAME: &str = include_str!("same_again.md");
/// Did anybody take that thing up?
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
    world: Option<Value>,
}

/// By the lamp's last lines, `own`, what it brought up by itself, `remarks`, and who `world` has there now.
/// None when it has said nothing to them.
pub(crate) fn before(
    own: &[Own],
    remarks: &[Own],
    lately: &str,
    world: Option<&Value>,
) -> Option<Before> {
    let people = world.and_then(|world| world["people"].as_array());
    let here = people.into_iter().flatten();
    let here = here.filter_map(|one| one["here_s"].as_u64()).max();
    let there = |own: &&Own| here.is_none_or(|here| own.ago <= Duration::from_secs(here));
    // A remark is among the last lines too: once, by the ask it was said for.
    let older = |remark: &&Own| {
        !own.iter()
            .any(|own| !own.of.is_empty() && own.of == remark.of)
    };
    let mut its: Vec<Own> = (remarks.iter().filter(older).chain(own))
        .filter(|own| own.lamps() && !own.text.trim().is_empty())
        .filter(there)
        .cloned()
        .collect();
    its.sort_by_key(|own| std::cmp::Reverse(own.ago));
    (!its.is_empty()).then(|| Before {
        its,
        lately: lately.trim().to_owned(),
        own: own.to_vec(),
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
    /// What the lamp brought up by itself since somebody came, by `world`, oldest first; what may not be told of
    /// it is told as that.
    pub(crate) async fn remarks(&self, world: Option<&Value>) -> Vec<Own> {
        let here = world.map(|world| &world["here"]);
        let visit_us = here.filter(|here| here["someone"] == true);
        let visit_us = visit_us
            .and_then(|here| here["since_us"].as_u64())
            .unwrap_or(0);
        let senses = self.senses.clone();
        let remarks = tokio::task::spawn_blocking(move || senses.own_remarks(visit_us)).await;
        let mut remarks = remarks.unwrap_or_default();
        for remark in &mut remarks {
            if let Some(secret) = self.untold(&remark.of) {
                remark.text = secret.told().to_owned();
            }
        }
        remarks
    }

    /// Whether the lamp's own `words` bring up once more what they have left open, known by `until`, and nobody
    /// there may be hurt. With a question nobody answers they are said: nothing is lost to it.
    pub(crate) async fn again(&self, before: &Before, words: &str, until: Instant) -> bool {
        let words = quoted(words);
        let now = format!("The lamp is about to say: {words}");
        let its = numbered(&before.its);
        let same = async {
            let same = format!("It has said:\n{its}\nIt is about to say: {words}");
            let number = self.small_word(SAME, same, until).await;
            let number = number.and_then(|number| number.parse::<usize>().ok());
            let line = number.and_then(|n| before.its.get(n.checked_sub(1)?));
            line.ok_or("it is about something it hasn't spoken of")
        };
        let lately = format!("Said:\n{}\n{now}", before.lately);
        let taken = async {
            // With no word from anybody since its first line, nobody took up any of them.
            let first = before.its.first().map_or(Duration::ZERO, |own| own.ago);
            Ok(match before.said_since(first) {
                true => self.small_word(TAKEN, lately.clone(), until).await,
                false => None,
            })
        };
        let hurt = async {
            let hurt = self.small_word(HURT, lately.clone(), until).await;
            match hurt.as_deref() {
                Some("no") => Ok(()),
                _ => Err("somebody may be hurt, or that isn't known"),
            }
        };
        // Side by side: a talk has time for one round of them. The first that lets it be said ends the wait.
        let (line, taken, ()) = match tokio::try_join!(same, taken, hurt) {
            Ok(known) => known,
            Err(why) => {
                eprintln!("pai-mind: whether it brings this up again: {why}: it is said");
                return false;
            }
        };
        // Its own words are no answer to it.
        let again = !before.said_since(line.ago) || taken.as_deref() == Some("no");
        eprintln!(
            "pai-mind: it has brought this up before, {}: taken up since: {taken:?}: it is {}",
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

    /// What it brought up by itself is held against it for the whole visit, once, though its last lines are others.
    #[test]
    fn a_remark_of_an_hour_ago_is_among_its_lines_for_whoever_heard_it() {
        let line = |s: u64, text: &str, of: &str| Own {
            ago: Duration::from_secs(s),
            theirs: false,
            by: Sayer::default(),
            text: text.into(),
            cut: false,
            as_is: false,
            of: vec![of.to_owned()],
            misnamed: false,
            unheard: String::new(),
        };
        let own = [
            line(120, "Ten past three.", "d-9"),
            line(60, "Is it raining?", "d-10"),
        ];
        let remarks = [
            line(3_000, "A red bag!", "d-1"),
            line(60, "Is it raining?", "d-10"),
        ];
        let its = |here_s: u64| {
            let world = json!({"people": [{"here_s": here_s}]});
            let before = before(&own, &remarks, "", Some(&world)).unwrap();
            before
                .its
                .iter()
                .map(|own| own.text.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            its(3_600),
            ["A red bag!", "Ten past three.", "Is it raining?"]
        );
        assert_eq!(
            its(600),
            ["Ten past three.", "Is it raining?"],
            "they came since"
        );
    }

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
        let its = |world: Value| {
            let before = before(&own, &[], "", Some(&world))?;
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
        assert!(before(&own[1..2], &[], "", None).is_none());
    }
}
