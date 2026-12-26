//! What a line lets the lamp off, of what was asked of it from then on (contract 0.419). "You can talk to me again" is
//! a may: the talk says "okay" to it and mostly calls nothing, and the thinking, told of the wish in each moment, stays
//! quiet for good. Told that it holds, it went by it in 21 to 26 of 30 after such a line (27 Dec, #12992).
//!
//! - **A question of its own,** beside the answer, and only where something stands. In the whole talk it is one of a
//!   hundred things to see to; asked by itself it has what it needs and nothing more: what stands, what the lamp said
//!   last, and the line.
//! - **That a wish binds the lamp and not the person** is told with it. Without it "Turn the light down" was read as
//!   the end of "speak only when asked", as somebody spoke (Bench M2 (b)'s count: 13 of 48 such lines, with it 2).
//! - **All of them at once, by number,** or "you can talk to me again" ends "call them Captain" too.
//! - **Only this once** is an answer of its own, and changes nothing.
//! - **Taken back after the answer,** by the function the talk has for it and as whose it is. One that the answer took
//!   back itself, or put another in the place of, is on the list no more, and memory finds nothing.
use crate::acts::{self, NOT_ANY_MORE};
use crate::model::{Ask, Call, Model, Piece};
use crate::remembered::Wish;
use crate::{Line, Mind};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::task::JoinHandle;

const QUESTION: &str = include_str!("let_off.md");

/// Nobody waits for it, and a service that hangs holds nothing.
const WITHIN: Duration = Duration::from_secs(20);

/// Which of the wishes a line was told with it lets the lamp off, as places in their list.
pub(crate) type Asking = JoinHandle<Vec<usize>>;

fn quoted(words: &str) -> String {
    let words = words.trim().replace('"', "'").replace(['\n', '\r'], " ");
    format!("\"{words}\"")
}

/// The question of `words`, with what stands and what the lamp `said` last.
fn ask(wishes: &[Wish], said: Option<&str>, words: &str) -> Ask {
    let mut text = "It was asked:".to_owned();
    for (at, wish) in wishes.iter().enumerate() {
        text.push_str(&format!("\n{}. {}", at + 1, wish.text));
    }
    if let Some(said) = said {
        text.push_str(&format!("\nThe lamp said last: {}", quoted(said)));
    }
    text.push_str(&format!("\nNow they say to it: {}", quoted(words)));
    Ask {
        messages: vec![
            json!({"role": "system", "content": QUESTION.trim_end()}),
            json!({"role": "user", "content": text}),
        ],
        tools: Vec::new(),
    }
}

/// Whether an ask is this question.
pub(crate) fn is_asked(ask: &Ask) -> bool {
    (ask.messages.first()).is_some_and(|first| first["content"] == QUESTION.trim_end())
}

/// The places the answer calls over: "1 stands", "2 over", a line each. Any other line says nothing.
fn over(answer: &str, wishes: usize) -> Vec<usize> {
    let one = |line: &str| {
        let mut words = line
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty());
        let number: usize = words.next()?.parse().ok()?;
        let over = words.next()?.eq_ignore_ascii_case("over") && words.next().is_none();
        (over && (1..=wishes).contains(&number)).then(|| number - 1)
    };
    let mut over: Vec<usize> = answer.lines().filter_map(one).collect();
    over.sort_unstable();
    over.dedup();
    over
}

async fn answered(model: &dyn Model, ask: Ask) -> Option<String> {
    let (mut pieces, mut text) = (model.ask(ask), String::new());
    loop {
        match pieces.recv().await? {
            Piece::Text(more) => text.push_str(&more),
            Piece::Done => return Some(text),
            _ => return None,
        }
    }
}

impl Mind {
    /// Asks beside its answer what `line` lets the lamp off of `wishes`; none where nothing stands, for a program's note
    /// and for a care turn.
    pub(crate) fn ask_let_off(&self, line: &Line, wishes: &[Wish]) -> Option<Asking> {
        if wishes.is_empty() || line.is_note() || line.care {
            return None;
        }
        let mind = self.me.upgrade()?;
        // The list is of whoever said the newest line: what somebody else said before it lets nothing on it go.
        let theirs = line
            .earlier
            .iter()
            .filter(|before| before.face == line.face);
        let words = theirs
            .map(|before| before.words.as_str())
            .chain([line.words.as_str()]);
        let (now, words, wishes) = (
            line.also(),
            words.collect::<Vec<_>>().join("\n"),
            wishes.to_vec(),
        );
        let now: Vec<String> = now.into_iter().chain([line.line.clone()]).collect();
        Some(tokio::spawn(async move {
            let own = mind.last_lines(&now).await;
            let last = own.iter().rev().find(|own| own.lamps());
            let ask = ask(&wishes, last.map(|own| own.text.as_str()), &words);
            let answer = answered(mind.model.as_ref(), ask);
            match tokio::time::timeout(WITHIN, answer).await {
                Ok(Some(answer)) => over(&answer, wishes.len()),
                _ => Vec::new(),
            }
        }))
    }

    /// The answer to `line` is over: what the line let the lamp off is taken back now.
    pub(crate) fn take_back_let_off(&self, line: &Line, asking: Asking, wishes: Vec<Wish>) {
        let Some(mind) = self.me.upgrade() else {
            return;
        };
        let (line, said_us) = (line.line.clone(), line.said_us());
        tokio::spawn(async move {
            let over = asking.await.unwrap_or_default();
            for at in over {
                let Some(back) = wishes.get(at).map(|wish| json!(wish.back)) else {
                    continue;
                };
                let id = format!("{line}-over{}", at + 1);
                let shown = Call {
                    id: id.clone(),
                    name: NOT_ANY_MORE.to_owned(),
                    args: json!({"number": at + 1}),
                };
                let mut call = shown.clone();
                call.args[acts::TAKES] = back;
                let (actors, cause) = (Arc::clone(&mind.actors), line.clone());
                let result = tokio::task::spawn_blocking(move || {
                    acts::act(actors.as_ref(), &[], &call, &id, &cause).1
                })
                .await
                .unwrap_or(Value::Null);
                let taken = result["ok"] == true;
                eprintln!(
                    "pai-mind: line {line}: it lets the lamp off wish {}: {}",
                    at + 1,
                    if taken {
                        "taken back"
                    } else {
                        "not taken back"
                    }
                );
                if taken {
                    mind.held.did(&line, said_us, vec![(shown, result)]);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_line_that_says_over_ends_one() {
        for (answer, ends) in [
            ("1 stands\n2 over", vec![1]),
            ("**1 over**\n2. Over", vec![0, 1]),
            ("1 once\n2 stands", vec![]),
            ("3 over\n0 over", vec![]),
            ("1 over and done with", vec![]),
            ("over", vec![]),
            ("", vec![]),
        ] {
            assert_eq!(over(answer, 2), ends, "{answer}");
        }
    }
}
