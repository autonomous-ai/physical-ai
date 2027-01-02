//! They ask about before: "What did we decide about the logo on Wednesday?" The mind looks it up by itself then, and the
//! talk answers from what came.
//!
//! Left to the talk, it looked up 3 of 40 such questions, 2 with other words for [`RECALL`] and 2 where it was told that
//! what it knows is only a part; of the other 37 it answered 20 all the same, some out of nothing (our Qwen, print 4778,
//! 2 Jan). So the person's words are asked about, beside the talk. That question ([`QUESTION`]) found 190 of 192 and took 9 of
//! 192 other lines for one; the time they named was right in 85 of 92, and made up in 3 of 98 that named none (print 4782).
//!
//! On a yes the mind makes the call the talk would have made, [`RECALL`] by their words and by the days they name, and
//! the talk is told it back as its own: so it stays for the line after, too. Memory brings what their words find and then what else was said on
//! those days, each with its time.
//!
//! Nobody waits for it. A yes before the talk's first word goes first, and the answer begun meanwhile is let go
//! ([`Mind::before_first`]). One that comes later does nothing, as no answer does: then all is as it was.

use crate::model::{A_WORD, Ask, Call, Model, Piece};
use crate::remembered::{RECALL, SPAN_DAYS};
use crate::{Line, Mind, PROMISED_WITHIN};
use pai_local_time::{LocalTime, day_of};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::{mpsc, watch};

/// Whether they ask about something from before, and from when, filled with the time now and with their words.
const QUESTION: &str = include_str!("about_before.md");

const WHAT: &str = "whether they ask about before";

/// What goes with what memory brought for it.
const NO_MORE: &str = "Your memory was asked this for their line. What stands neither here nor in what you were told above, you \
don't know.";

/// The first and the last day, `YYYY-MM-DD`.
type Days = (String, String);

/// What the question came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Asks {
    /// They do, of these days where they name any.
    Yes(Option<Days>),
    No,
    /// No answer, none that can be read, or not in time.
    Unknown,
}

/// That question on its way. Dropped, it is closed at the model too.
pub(crate) struct Asking {
    /// The words it is asked of.
    words: String,
    task: tokio::task::AbortHandle,
    /// Nothing until it is over.
    asks: watch::Receiver<Option<Asks>>,
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Asking {
    /// The days they ask about, once it is known that they do.
    async fn wanted(&mut self) -> Option<Option<Days>> {
        match self.asks.wait_for(Option::is_some).await.ok()?.clone()? {
            Asks::Yes(days) => Some(days),
            Asks::No | Asks::Unknown => None,
        }
    }
}

/// The time now and the seven days before, each by its date.
fn now_told(now: Option<&(LocalTime, u64)>) -> String {
    let Some((zone, now_ms)) = now else {
        return "It doesn't know what day it is now.".into();
    };
    let (today, minute) = (zone.day(*now_ms), zone.minute_of_day(*now_ms));
    let named = |day: i64| {
        let (year, month, date) = pai_local_time::civil(day);
        let weekday = crate::time::weekday(day.rem_euclid(7) as usize + 3);
        (weekday, format!("{year:04}-{month:02}-{date:02}"))
    };
    let (weekday, date) = named(today);
    let days = (1..=pai_msgs::memory_told::WEEK_DAYS as i64).map(|ago| {
        let (weekday, date) = named(today - ago);
        format!("{weekday} {date}")
    });
    format!(
        "Now it is {:02}:{:02} on {weekday}, {date}. The days before: {}. What was is before now: what is later hasn't been yet.",
        minute / 60,
        minute % 60,
        days.collect::<Vec<_>>().join(", ")
    )
}

/// The question of `they`, a person's words.
fn ask(they: &str, now: Option<&(LocalTime, u64)>) -> Ask {
    let words = they.trim().replace('"', "'").replace(['\n', '\r'], " ");
    let text = (QUESTION.trim_end())
        .replacen("{now}", &now_told(now), 1)
        .replacen("{they}", &format!("\"{words}\""), 1);
    Ask {
        messages: vec![json!({"role": "user", "content": text})],
        ..Ask::default()
    }
    .of(WHAT, A_WORD)
}

/// Whether an ask is that question.
pub fn is_asked(ask: &Ask) -> bool {
    ask.what == WHAT
}

/// What the model's line of JSON says. Days that memory would refuse are none: their words alone find it then.
fn read(text: &str) -> Asks {
    let line = text.find('{').zip(text.rfind('}'));
    let line = line.and_then(|(from, to)| text.get(from..=to));
    let Some(said) = line.and_then(|line| serde_json::from_str::<Value>(line).ok()) else {
        return Asks::Unknown;
    };
    match said["before"].as_str() {
        Some("yes") => {}
        Some("no") => return Asks::No,
        _ => return Asks::Unknown,
    }
    let day = |field: &str| said[field].as_str().filter(|day| day_of(day).is_some());
    let (from, to) = (day("from").or_else(|| day("to")), day("to"));
    let days = from.map(|from| (from, to.unwrap_or(from)));
    let days = days.filter(|(from, to)| {
        let long = day_of(to).zip(day_of(from)).map(|(to, from)| to - from);
        long.is_some_and(|long| (0..SPAN_DAYS).contains(&long))
    });
    Asks::Yes(days.map(|(from, to)| (from.to_owned(), to.to_owned())))
}

/// What `model` says, if it answers in time. No other is asked: nobody has counted what another would say.
async fn asks(model: Arc<dyn Model>, they: String) -> Asks {
    let said = async {
        let now = tokio::task::spawn_blocking(crate::time::zone_now).await;
        let mut pieces = model.ask(ask(&they, now.ok().flatten().as_ref()));
        let mut text = String::new();
        while let Some(piece) = pieces.recv().await {
            match piece {
                Piece::Text(more) => text.push_str(&more),
                Piece::Done => return read(&text),
                Piece::Calls(_) | Piece::Failed(_) | Piece::UsageLimit(_) => break,
            }
        }
        Asks::Unknown
    };
    let said = tokio::time::timeout(PROMISED_WITHIN, said).await;
    said.unwrap_or(Asks::Unknown)
}

/// The id of the mind's own call for `line`.
fn call_of(line: &str) -> String {
    format!("{line}-before")
}

/// What memory `found` for `call`, with what it is where the mind made that call for `line` itself.
pub(crate) fn told(line: &str, call: &Call, mut found: Value) -> Value {
    if call.id == call_of(line) {
        found["no_more"] = NO_MORE.into();
    }
    found
}

impl Mind {
    /// Asks whether `line` is about before: `asked` already of the same words, or asked now. None for a program's note, words
    /// in need, and a mind with nobody to ask.
    pub(crate) fn before_asked(&self, asked: Option<Asking>, line: &Line) -> Option<Asking> {
        if line.is_note() || line.care || !line.worded() {
            return None;
        }
        let words = line.said().theirs().words();
        if let Some(asked) = asked.filter(|asked| crate::aloud::same_words(&asked.words, &words)) {
            return Some(asked);
        }
        let model = Arc::clone(self.thinks_first.get()?);
        let (says, told) = watch::channel(None);
        let (id, they) = (line.line.clone(), words.clone());
        let task = tokio::spawn(async move {
            let began = std::time::Instant::now();
            let asks = asks(model, they).await;
            // Never a day itself: only whether they named any.
            eprintln!(
                "pai-mind: line {id}: they ask about before: {}, known after {} ms",
                match &asks {
                    Asks::Yes(Some(_)) => "yes, of days they name",
                    Asks::Yes(None) => "yes",
                    Asks::No => "no",
                    Asks::Unknown => "nobody can tell",
                },
                began.elapsed().as_millis()
            );
            let _ = says.send(Some(asks));
        });
        Some(Asking {
            words,
            task: task.abort_handle(),
            asks: told,
        })
    }

    /// Before anything is said to `line`, in `turn`: the mind's own [`RECALL`] where a yes comes before the talk's first word.
    /// Its answer, `begun` or asked for now, is let go then. Whoever is first decides: the talk is made to wait for nothing.
    pub(crate) async fn before_first(
        &self,
        (turn, line): (u64, &Line),
        first: &mut crate::begun::Asking,
        begun: &mut Option<mpsc::Receiver<Piece>>,
        answer: &crate::Answer,
    ) -> Option<Call> {
        let offered = |tool: &Value| tool["function"]["name"] == RECALL;
        if !first.first.ask.tools.iter().any(offered) {
            return None;
        }
        let mut asking = self.before_asked(first.before.take(), line)?;
        let mut pieces = begun
            .take()
            .unwrap_or_else(|| (self.model).ask_telling(first.first.ask.clone(), first.by.taken()));
        let turned = self.turned.notified();
        let mut came = None;
        let wanted = match self.newest.load(std::sync::atomic::Ordering::SeqCst) == turn {
            true => tokio::select! {
                biased;
                () = answer.out.closed() => None,
                () = turned => None,
                wanted = asking.wanted() => wanted,
                piece = pieces.recv() => {
                    came = Some(piece);
                    None
                }
            },
            false => None,
        };
        let Some(days) = wanted else {
            *begun = Some(crate::begun::after(came.flatten(), pieces));
            return None;
        };
        eprintln!(
            "pai-mind: line {}: about before, known before the talk's first word",
            line.line
        );
        let mut args = json!({"words": asking.words});
        if let Some((from, to)) = days {
            args["from"] = from.into();
            args["to"] = to.into();
        }
        Some(Call {
            id: call_of(&line.line),
            name: RECALL.to_owned(),
            args,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_read_and_a_day_memory_refuses_is_none() {
        let days = |from: &str, to: &str| Asks::Yes(Some((from.into(), to.into())));
        for (text, is) in [
            (r#"{"before": "no", "from": null}"#, Asks::No),
            (r#"{"before": "yes", "from": null}"#, Asks::Yes(None)),
            (
                "```json\n{\"before\": \"yes\", \"from\": \"2026-12-30\", \"to\": \"2026-12-31\"}\n```",
                days("2026-12-30", "2026-12-31"),
            ),
            (
                r#"{"before": "yes", "from": "2026-12-30"}"#,
                days("2026-12-30", "2026-12-30"),
            ),
            (
                r#"{"before": "yes", "to": "2026-12-30"}"#,
                days("2026-12-30", "2026-12-30"),
            ),
            // The wrong way round, a whole month, no day at all.
            (
                r#"{"before": "yes", "from": "2026-12-30", "to": "2026-12-01"}"#,
                Asks::Yes(None),
            ),
            (
                r#"{"before": "yes", "from": "2026-12-01", "to": "2026-12-31"}"#,
                Asks::Yes(None),
            ),
            (r#"{"before": "yes", "from": "Wednesday"}"#, Asks::Yes(None)),
            ("yes", Asks::Unknown),
            ("} {", Asks::Unknown),
            (r#"{"from": "2026-12-30"}"#, Asks::Unknown),
        ] {
            assert_eq!(read(text), is, "{text}");
        }
    }

    /// As it was counted (`tools/brain-counts/looks-back/about_before.py`).
    #[test]
    fn the_question_tells_the_days_by_their_dates() {
        let zone = LocalTime::zone("UTC").unwrap();
        let day = day_of("2027-01-02").unwrap() as u64;
        let now = (zone, (day * 24 * 60 + 14 * 60 + 10) * 60_000);
        assert_eq!(
            now_told(Some(&now)),
            "Now it is 14:10 on Saturday, 2027-01-02. The days before: Friday 2027-01-01, Thursday 2026-12-31, Wednesday \
             2026-12-30, Tuesday 2026-12-29, Monday 2026-12-28, Sunday 2026-12-27, Saturday 2026-12-26. What was is before now: what is later hasn't been yet."
        );
        let asked = ask("What did \"Ben\" say\non Monday?", None);
        let text = asked.messages[0]["content"].as_str().unwrap();
        assert!(text.contains("They said to it: \"What did 'Ben' say on Monday?\"\n"));
        assert!(text.contains("It doesn't know what day it is now."));
        assert!(is_asked(&asked));
    }
}
