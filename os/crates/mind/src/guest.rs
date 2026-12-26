//! Whether the lamp's own words fit the moment they are about to be said in: people who talk to each other,
//! or somebody on the phone, aren't broken into for what can wait. The question whom a line was said to
//! ([`crate::for_me`]) has its answer a second after the thinking chose to say something, and the thinking
//! wasn't told of it: of forty lines between two people it put a remark into ten (the test lamp, 26 Dec;
//! #12964). So it is asked here, once the words are there, of the room as it is by then, and by itself: a
//! model that words a remark and judges at once whether to say it says it.
use crate::for_me::{To, one_word, quoted};
use crate::model::Ask;
use crate::{Mind, ago, clock, lately};
use pai_msgs::WorldHappened;
use serde::Deserialize;
use serde_json::Value;
use std::time::{Duration, Instant};

/// The question.
const QUESTION: &str = include_str!("guest.md");

/// Whom a line was said to, as the question is told it. None of what no person said.
fn whom(to: Option<To>) -> Option<&'static str> {
    Some(match to {
        Some(To::Person) => "to another person",
        Some(To::Phone) => "on the phone",
        Some(To::Themselves) => "to themselves",
        Some(To::Pet) => "to a pet",
        Some(To::Radio) => "from a radio or a television",
        Some(To::Nobody | To::Own | To::Lamp | To::Stop | To::Wait) => return None,
        None => "nobody knows to whom",
    })
}

/// What was said near the lamp and not to it, by `world`, oldest first, since anybody last spoke to it;
/// `to` knows whom each was said to. None when there is nothing.
fn told(
    world: &Value,
    to: impl Fn(&str) -> Option<To>,
    forgot_us: u64,
    now_us: u64,
) -> Option<String> {
    let list = WorldHappened::deserialize(world.get("happened")?).ok()?;
    let mut lines = Vec::new();
    for entry in list.entries.iter().rev() {
        let Some(heard) = &entry.heard else { continue };
        let said_to = entry.r#ref.as_deref().and_then(&to);
        // A "stop" or a "wait" is said to it too, though it opens no talk.
        let to_it = matches!(said_to, Some(To::Lamp | To::Stop | To::Wait));
        if entry.at_us <= forgot_us
            || to_it
            || lately::said_to_it(entry, heard, &list) == Some(true)
        {
            break;
        }
        let words = heard.words.as_deref().filter(|_| !heard.care);
        let whom = whom(said_to);
        // Until the judge has spoken, nobody says it wasn't to the lamp.
        let judged = lately::said_to_it(entry, heard, &list).is_some();
        if let (Some(words), Some(whom), true) = (words, whom, judged) {
            let since = Duration::from_micros(now_us.saturating_sub(entry.at_us));
            lines.push(format!("- {}, {whom}: {}", ago(since), quoted(words)));
        }
    }
    lines.reverse();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

impl Mind {
    /// `line` was said `to` them, as the judge has it.
    pub(crate) fn was_said_to(&self, line: &str, to: To) {
        if let Ok(mut said) = self.said_to.lock() {
            said.retain(|(id, _)| id != line);
            said.push_back((line.to_owned(), to));
            while said.len() > crate::LINES_KEPT {
                said.pop_front();
            }
        }
    }

    /// Whether the lamp's own `words` may be said now, known by `until`. With no talk of others lately
    /// nobody is asked. With no answer they are said: nothing it did before is lost to a question.
    pub(crate) async fn may_say(&self, words: &str, until: Instant) -> bool {
        let Some(world) = self.world().await else {
            return true;
        };
        let to = |line: &str| {
            let said = self.said_to.lock().ok()?;
            said.iter().find(|(id, _)| id == line).map(|(_, to)| *to)
        };
        let Some(told) = told(&world, to, self.senses.forgot_us(), clock::now_us()) else {
            return true;
        };
        let asked = format!(
            "Said, and not to the lamp:\n{told}\nThe lamp is about to say: {}",
            quoted(words)
        );
        let ask = Ask::line(QUESTION.trim_end(), &asked, Vec::new());
        let began = Instant::now();
        let word = tokio::time::timeout_at(until.into(), one_word(&*self.model, ask)).await;
        let may = match word {
            Ok(Ok(word)) => !word.eq_ignore_ascii_case("no"),
            Ok(Err(why)) => {
                eprintln!(
                    "pai-mind: whether its own words fit now isn't known: {}",
                    why.0
                );
                true
            }
            Err(_) => {
                eprintln!("pai-mind: whether its own words fit now wasn't known in time");
                true
            }
        };
        eprintln!(
            "pai-mind: others talked near it: its own words {} (asked, {} ms)",
            if may { "are said" } else { "are left unsaid" },
            began.elapsed().as_millis()
        );
        may
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;

    fn heard(at_s: u64, line: &str, words: &str, open: Option<bool>) -> Value {
        let mut heard = json!({"words": words, "faced": false});
        if let Some(open) = open {
            heard["called"] = json!({"open": open});
        }
        json!({"kind": "heard", "at_us": at_s * S, "since_us": at_s * S, "n": at_s, "ref": line,
            "heard": heard})
    }

    fn of(entries: Vec<Value>, forgot_s: u64) -> Option<String> {
        let world = json!({"happened": {"n": 99, "entries": entries}});
        let to = |line: &str| {
            let said = [
                ("l-1", To::Phone),
                ("l-2", To::Person),
                ("l-3", To::Nobody),
                ("l-6", To::Stop),
            ];
            said.iter().find(|(id, _)| *id == line).map(|(_, to)| *to)
        };
        told(&world, to, forgot_s * S, 100 * S)
    }

    #[test]
    fn it_is_told_what_was_not_said_to_it_since_anybody_last_spoke_to_it() {
        let talk = || {
            vec![
                heard(60, "l-0", "good morning", Some(false)),
                heard(70, "l-9", "Hey Lamp, what time is it?", Some(true)),
                heard(80, "l-1", "Say \"when\".", Some(false)),
                heard(90, "l-2", "Is the window open?", Some(false)),
                heard(94, "l-3", "Hm hm.", Some(false)),
                heard(96, "l-4", "I think so.", Some(false)),
                heard(98, "l-5", "Can you close it?", None),
            ]
        };
        let told = of(talk(), 0).expect("others talked");
        assert_eq!(
            told,
            "- 20 s ago, on the phone: \"Say 'when'.\"\n\
             - 10 s ago, to another person: \"Is the window open?\"\n\
             - 4 s ago, nobody knows to whom: \"I think so.\""
        );
        // What was before a forget is told to nobody.
        let left = of(talk(), 90).expect("one is newer");
        assert!(
            !left.contains("window") && left.contains("I think so."),
            "{left}"
        );
        assert_eq!(of(talk(), 97), None);
        assert_eq!(of(talk()[..2].to_vec(), 0), None);
        assert_eq!(of(Vec::new(), 0), None);
        // "Stop" was to the lamp: what was said before it is no talk it comes into.
        let mut stopped = talk();
        stopped.push(heard(99, "l-6", "Stop.", Some(false)));
        assert_eq!(of(stopped, 0), None);
    }
}
