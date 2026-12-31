//! What somebody left there (contract 0.527). The lamp asked them something, and they went on to something else or said
//! that they'd rather not. Told of it as they came back, it asked again in 12 of 16; without it in 2 (#13038).
//!
//! - **Between talks,** behind the lists: nobody waits for it, and a talk that opens goes first.
//! - **The newest lines alone,** those that memory tells of a person ([`pai_msgs::MemoryOfPerson::last`]). They are read anew
//!   each time, for somebody who talks on after a round leaves there what stood in the round before.
//! - **What they said next in the same talk** decides. A line of the evening is no answer to one of the morning.
//! - **Asked once for each exchange.** One with no answer from the model is asked again in the next round, and told as it was
//!   until then.
use crate::learner::{TALK_GAP_MS, World};
use crate::list::MOST_SIDE_CHARS;
use pai_msgs::memory_told::{LAST_LINES, LeftThere};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The question, as it is sent.
pub const QUESTION: &str = include_str!("left-there.md");

/// What a round asks beside what the lists ask.
pub trait Asks: World {
    /// The model's whole answer to `messages`.
    fn answer(&mut self, messages: Vec<Value>) -> Result<String, String>;
    /// Whether no talk is open now.
    fn between_talks(&self) -> bool;
}

/// By person, the exchanges that have their answer, by memory's numbers, of the newest ones.
#[derive(Debug, Default)]
pub struct Left {
    judged: BTreeMap<String, BTreeSet<u64>>,
}

impl Left {
    /// One round for everybody memory knows by their own id: how many exchanges were marked, and why others have no
    /// answer yet, when some haven't.
    pub fn round(&mut self, world: &mut impl Asks) -> (usize, Option<String>) {
        let (mut marked, mut why) = (0, None);
        // Where each one's newest lines begin.
        let said = world.recall(json!({"op": "said_by", "back": LAST_LINES}));
        let begin: Vec<(String, u64)> = match &said {
            Ok(said) => (said["said"].as_object().into_iter().flatten())
                .filter(|(who, _)| pai_msgs::known::is_person_id(who))
                .filter_map(|(who, after)| Some((who.clone(), after.as_u64()?)))
                .collect(),
            Err(no) => return (0, Some(no.clone())),
        };
        self.judged
            .retain(|who, _| begin.iter().any(|(known, _)| known == who));
        for (who, after) in begin {
            let ask =
                json!({"op": "said_after", "after": after, "limit": LAST_LINES, "person": who});
            let lines = match world.recall(ask) {
                Ok(answer) => answer["exchanges"].as_array().cloned().unwrap_or_default(),
                Err(no) => {
                    why = why.or(Some(no));
                    continue;
                }
            };
            let judged = self.judged.entry(who.clone()).or_default();
            judged.retain(|id| lines.iter().any(|line| line["id"] == *id));
            for (exchange, next) in lines.iter().zip(lines.iter().skip(1)) {
                let Some((id, at_unix_ms, asked)) = question(exchange, next) else {
                    continue;
                };
                if judged.contains(&id) {
                    continue;
                }
                if !world.between_talks() {
                    return (marked, why);
                }
                let messages = vec![
                    json!({"role": "system", "content": QUESTION.trim_end()}),
                    json!({"role": "user", "content": asked}),
                ];
                let kept = world.answer(messages).and_then(|answer| {
                    if !is_left(&answer) {
                        return Ok(false);
                    }
                    let left = LeftThere::new(who.clone(), id, at_unix_ms);
                    let left = serde_json::to_value(left).map_err(|error| error.to_string())?;
                    // Forgotten meanwhile, it is no line of theirs any more, and nothing is marked.
                    Ok(world.remember(left)?["left"] == true)
                });
                match kept {
                    Ok(left) => {
                        judged.insert(id);
                        marked += usize::from(left);
                    }
                    Err(no) => why = why.or(Some(no)),
                }
            }
        }
        (marked, why)
    }
}

/// `exchange` by its number and time, and what is asked of it with what they said `next`. None when the lamp said nothing
/// in it, or `next` is of another talk.
fn question(exchange: &Value, next: &Value) -> Option<(u64, u64, String)> {
    let at = |line: &Value| line["at_unix_ms"].as_u64();
    let (id, at_unix_ms) = (exchange["id"].as_u64()?, at(exchange)?);
    if at(next)? > at_unix_ms.saturating_add(TALK_GAP_MS) {
        return None;
    }
    let words = |line: &Value, side: &str| {
        let words: String = line[side].as_str()?.chars().take(MOST_SIDE_CHARS).collect();
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        (!words.is_empty()).then(|| words.replace('"', "'"))
    };
    let asked = format!(
        "They said: \"{}\"\nThe lamp said: \"{}\"\nThey said next: \"{}\"",
        words(exchange, "heard")?,
        words(exchange, "said")?,
        words(next, "heard")?
    );
    Some((id, at_unix_ms, asked))
}

/// Whether the model's `answer` is that they left it there. Any other, and one that is none of the question's, isn't.
fn is_left(answer: &str) -> bool {
    let answer = (answer.rsplit_once("</think>")).map_or(answer, |(_, behind)| behind);
    let mut words = answer.split(|c: char| !c.is_alphabetic());
    words
        .find(|word| !word.is_empty())
        .is_some_and(|word| word.eq_ignore_ascii_case("left"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_left_is_one() {
        for (answer, left) in [
            ("left", true),
            ("Left.", true),
            ("**left**", true),
            ("<think>They answered? No.</think>\n\nleft", true),
            ("answered", false),
            ("later", false),
            ("none", false),
            ("They left it.", false),
            ("", false),
        ] {
            assert_eq!(is_left(answer), left, "{answer}");
        }
    }

    #[test]
    fn only_a_line_of_the_same_talk_is_what_they_said_next() {
        let line = |id: u64, at: u64, heard: &str, said: &str| json!({"id": id, "at_unix_ms": at, "heard": heard, "said": said});
        let first = line(
            3,
            1_000,
            "I had the \"interview\"\ntoday.",
            "How did it go?",
        );
        let next = |at: u64| line(4, at, "What's the weather?", "Rain.");
        assert_eq!(
            question(&first, &next(1_000 + TALK_GAP_MS)),
            Some((
                3,
                1_000,
                "They said: \"I had the 'interview' today.\"\nThe lamp said: \"How did it go?\"\nThey said next: \"What's the weather?\""
                    .into()
            ))
        );
        assert_eq!(question(&first, &next(1_001 + TALK_GAP_MS)), None);
        assert_eq!(question(&line(3, 1_000, "Hm.", " "), &next(2_000)), None);
    }
}
