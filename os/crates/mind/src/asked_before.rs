//! Whether the lamp's own words bring up once more what somebody has left open. The thinking wishes for the
//! same thing anew every few seconds and isn't told of its own words: it asked a stranger's name eight times in
//! six minutes, and 35 of its 77 remarks in an hour and a half were about one bag (#12964, #12992, 26 Dec). Told
//! how often it had asked, it still did 9 times of 30; and a line of its own for what it had made up its mind
//! about it never wrote.
//!
//! - **Asked here,** once the words are there and before they are said, beside [`crate::guest`]'s question: the
//!   model that words a remark and judges at once whether to say it says it.
//! - **In small questions,** each with one thing to judge: what is it about, and which of its lines was about that
//!   too; then, side by side, was that line about the thing it named, did anybody take it up since, does the new
//!   one tell that something has changed, and may somebody there be hurt. All of it in one question found 82 of
//!   100 and silenced a new face's greeting 4 times in 5 (Bench M2). Asked for the same sentence, a bag with
//!   twenty questions in it was new each time; asked for the same thing unless it has changed, "Your bag is
//!   gone!" stayed unsaid. It names the thing first: picking the number alone it missed every second one. And the
//!   line is held to that name: that two lines are about the same thing it denied of two about one bag (#12992).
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
use crate::{Mind, Own, Sayer, ago};
use pai_msgs::{Happened, WorldHappened};
use serde::Deserialize;
use serde_json::Value;
use std::time::{Duration, Instant};

/// What is it about, and which of its lines was about that too, if any?
const SAME: &str = include_str!("same_again.md");
/// Was that line about the thing it named?
const THING: &str = include_str!("same_thing.md");
/// Does it tell that something about it has changed since?
const CHANGED: &str = include_str!("has_changed.md");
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

/// By the lamp's last lines, `own`, what it brought up by itself, `remarks`, and who `world` has there `now`.
/// None when it has said nothing to them.
pub(crate) fn before(
    own: &[Own],
    remarks: &[Own],
    now: &Sayer,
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
        now: now.clone(),
        world: world.cloned(),
    })
}

impl Before {
    /// Whether anybody has said a word less than `since` ago that may have been for the lamp: by whose each kept
    /// line is, and by what the room heard and this program's own last word on it. What was for somebody else
    /// takes up nothing. Never by how a line reads.
    fn said_since(&self, since: Duration) -> bool {
        let theirs = (self.own.iter()).any(|own| own.theirs && own.ago < since);
        let happened = self.world.as_ref().and_then(|world| world.get("happened"));
        let happened = happened.and_then(|list| WorldHappened::deserialize(list).ok());
        let from_us = u64::try_from(since.as_micros())
            .map_or(0, |since| crate::clock::now_us().saturating_sub(since));
        let entries = happened.map(|list| list.entries).unwrap_or_default();
        let elsewhere = |line: &Happened| {
            let first = line.heard.as_ref().and_then(|heard| heard.called);
            let later = (entries.iter().rev())
                .find(|entry| entry.judged.is_some() && entry.r#ref == line.r#ref)
                .and_then(|entry| entry.judged);
            later.or(first).is_some_and(|called| !called.open)
        };
        let mut heard = (entries.iter()).filter(|entry| entry.heard.is_some());
        theirs || heard.any(|line| line.at_us > from_us && !elsewhere(line))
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

/// The thing and the line's number in "the bag: 12": none in "the bag: no".
fn which(answer: &str) -> Option<(&str, usize)> {
    let (thing, line) = answer.rsplit_once(':')?;
    Some((thing.trim(), first(line)?.parse().ok()?))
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
        let its = numbered(&before.its);
        let same = format!("It has said:\n{its}\nIt is about to say: {words}");
        let same = self.small_answer(SAME, same, until).await;
        let found = same.as_deref().and_then(which);
        let line = |(thing, n): (_, usize)| Some((thing, before.its.get(n.checked_sub(1)?)?));
        let Some((thing, line)) = found.and_then(line) else {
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
        let about = format!("The thing: {thing}\nThe lamp said: {}", quoted(&line.text));
        let changed = format!(
            "The lamp said, {}: {}\nIt is about to say: {words}",
            ago(line.ago),
            quoted(&line.text)
        );
        let (taken, about, changed, hurt) = tokio::join!(
            taken,
            self.small_word(THING, about, until),
            self.small_word(CHANGED, changed, until),
            self.small_word(HURT, hurt, until)
        );
        let no = |word: &Option<String>| word.as_deref() == Some("no");
        let again = about.as_deref() == Some("yes") && no(&taken) && no(&changed) && no(&hurt);
        eprintln!(
            "pai-mind: it has brought this up before, {}: about the same thing: {about:?}, taken up since: {taken:?}, it tells of a change: {changed:?}, somebody may be hurt: {hurt:?}: it is {}",
            ago(line.ago),
            if again { "left unsaid" } else { "said" }
        );
        again
    }

    /// The model's one word to a small question, or none by `until`.
    async fn small_word(&self, question: &str, asked: String, until: Instant) -> Option<String> {
        first(&self.small_answer(question, asked, until).await?)
    }

    /// The model's answer to a small question, or none by `until`.
    async fn small_answer(&self, question: &str, asked: String, until: Instant) -> Option<String> {
        let ask = Ask::line(question.trim_end(), &asked, Vec::new());
        let mut pieces = self.model.ask(ask);
        let whole = async {
            let mut text = String::new();
            while let Some(piece) = pieces.recv().await {
                match piece {
                    Piece::Text(more) => text.push_str(&more),
                    Piece::Done => return Some(text).filter(|text| !text.trim().is_empty()),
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
            let before = before(&own, &remarks, &Sayer::default(), "", Some(&world)).unwrap();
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

    /// A call beside it takes up nothing: what is known to be for somebody else is no answer, by the last word on
    /// it. What isn't settled yet may be one.
    #[test]
    fn words_for_somebody_else_take_nothing_up() {
        let now_us = crate::clock::now_us();
        let since = |called: Value, judged: Option<Value>| {
            let mut entries = vec![
                json!({"n": 1, "kind": "heard", "at_us": now_us, "since_us": now_us,
                "ref": "l-1", "heard": {"words": "The blue folder.", "faced": false}}),
            ];
            if !called.is_null() {
                entries[0]["heard"]["called"] = called;
            }
            entries.extend(judged.map(|judged| {
                json!({"n": 2, "kind": "judged", "at_us": now_us, "since_us": now_us,
                    "ref": "l-1", "judged": judged})
            }));
            let before = Before {
                its: Vec::new(),
                lately: String::new(),
                own: Vec::new(),
                now: Sayer::default(),
                world: Some(json!({"happened": {"n": 2, "entries": entries}})),
            };
            assert!(
                WorldHappened::deserialize(&before.world.as_ref().unwrap()["happened"]).is_ok()
            );
            before.said_since(Duration::from_secs(60))
        };
        let (closed, open) = (json!({"open": false}), json!({"open": true, "why": "name"}));
        assert!(since(Value::Null, None), "not known yet");
        assert!(!since(closed.clone(), None));
        assert!(!since(Value::Null, Some(closed.clone())));
        assert!(since(closed.clone(), Some(open.clone())));
        assert!(!since(open, Some(closed)));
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
        let now = Sayer::default();
        let its = |world: Value| {
            let before = before(&own, &[], &now, "", Some(&world))?;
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
        assert!(before(&own[1..2], &[], &now, "", None).is_none());
    }
}
