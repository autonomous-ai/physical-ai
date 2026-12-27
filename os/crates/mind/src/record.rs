//! The talker's side of the day's record (contract 0.124): what the model was asked for a line or for
//! the lamp's own words, everything it answered, and what came of it, a row at a time, to
//! `pai-memory` ([`pai_ipc::day_record`]). It is written as it goes, and it decides nothing.
use crate::model::{Ask, By, Call, Model, Piece};
use crate::{Decision, OWN_KEEPS, Own, PERSONA, clock};
use pai_ipc::day_record::{About, DayRecord, part};
use pai_msgs::memory_record::{Part, Withheld};
use serde_json::{Map, Value, json};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// One answer's rows. With no record kept, each of its calls does nothing.
#[derive(Clone, Default)]
pub(crate) struct Telling {
    about: Option<About>,
    withheld: Option<Withheld>,
    forgot_us: Option<u64>,
    cause: Value,
    /// The model's asks so far, and how many of their messages are written.
    rounds: u32,
    messages: usize,
    /// What it is told that no record may have ([`Self::leave_out`]).
    unwritten: String,
    /// Which models took its asks.
    by: By,
}

impl Telling {
    /// The rows of the decision `id`, which begins now, made of `cause` (`cause`, `cause_id`,
    /// `also`).
    pub fn new(record: Option<&DayRecord>, id: &str, cause: Value) -> Self {
        Self {
            about: record.map(|record| record.about(id)),
            cause,
            ..Self::default()
        }
    }

    /// Which models take its asks.
    pub fn by(&self) -> &By {
        &self.by
    }

    /// Its first ask was with a model already, taken as `by` says.
    pub fn begun_by(&mut self, by: By) {
        self.by = by;
    }

    /// No words of it are kept from here on.
    pub fn withhold(&mut self, why: Withheld) {
        // A sign-in's stays: its decision and memory go by it too.
        let why = (self.withheld.filter(|had| *had == Withheld::SignIn)).unwrap_or(why);
        self.withheld = Some(why);
        if let Some(about) = &mut self.about {
            about.withhold(why);
        }
    }

    /// `words` it is told, which no record may have: that somebody spoke of harming themselves. The
    /// rest of it is kept as always.
    pub fn leave_out(&mut self, words: String) {
        self.unwritten = words;
    }

    /// It is told from what knows of no forget after `forgot_us` ([`About::knows`]).
    pub fn knows(&mut self, forgot_us: u64) {
        self.forgot_us = Some(self.forgot_us.map_or(forgot_us, |had| had.min(forgot_us)));
        if let Some(about) = &mut self.about {
            about.knows(forgot_us);
        }
    }

    /// The newest forget that all it is told from knows of.
    pub fn known(&self) -> Option<u64> {
        self.forgot_us
    }

    /// Why its words are kept out, when they are.
    pub fn withheld(&self) -> Option<Withheld> {
        self.withheld
    }

    /// Set when it was given a sign-in's code or account: its decision and memory go by it too.
    pub fn sign_in(&self) -> Option<Withheld> {
        self.withheld.filter(|why| *why == Withheld::SignIn)
    }

    fn row(&self, what: &str, facts: Value, words: Value, parts: Vec<Part>) {
        let Some(about) = &self.about else { return };
        let mut all = fields(self.cause.clone());
        all.extend(fields(facts));
        about.row(what, clock::now_us(), Value::Object(all), words, parts);
    }

    /// The world view it is told from, whole but for the words of a line of care and of an answer no
    /// record may have, and which of its first reads ([`crate::READS`]) gave nothing.
    pub fn facts(&self, world: Option<&Value>, none: &[bool]) {
        if self.about.is_some() {
            let mut world = world.cloned();
            let entries = world.as_mut().and_then(|world| {
                let entries = world.pointer_mut("/happened/entries")?;
                entries.as_array_mut()
            });
            for entry in entries.into_iter().flatten() {
                for (part, words) in [("heard", "words"), ("said", "text")] {
                    if let Some(told) = entry.get_mut(part).and_then(Value::as_object_mut)
                        && (told.contains_key("withheld") || told.contains_key("care"))
                    {
                        told.remove(words);
                    }
                }
            }
            let missing: Vec<&str> = none
                .iter()
                .zip(crate::READS)
                .filter_map(|(none, name)| none.then_some(name))
                .collect();
            self.row(
                "facts",
                json!({"missing": missing}),
                json!({"world": world}),
                Vec::new(),
            );
        }
    }

    /// Asks `model`, and writes down what it was given and all it answers, also what is never said.
    pub fn ask(&mut self, model: &dyn Model, ask: Ask) -> mpsc::Receiver<Piece> {
        let pieces = model.ask_telling(ask.clone(), self.by.taken());
        self.asked(model, &ask, pieces)
    }

    /// The same for an `ask` that is with `model` already, which answers it by `pieces`.
    pub fn asked(
        &mut self,
        model: &dyn Model,
        ask: &Ask,
        pieces: mpsc::Receiver<Piece>,
    ) -> mpsc::Receiver<Piece> {
        if self.about.is_none() {
            return pieces;
        }
        self.rounds += 1;
        let mut parts = Vec::new();
        let messages: Vec<Value> = ask
            .messages
            .iter()
            .skip(self.messages)
            .map(|message| {
                let mut message = message.clone();
                crate::see::unpictured(&mut message);
                if let Some(content) = message["content"].as_str()
                    && !self.unwritten.is_empty()
                {
                    message["content"] = content.replace(&self.unwritten, "").into();
                }
                // Who the lamp is, the same in each: once.
                if let Some(rest) = message["content"]
                    .as_str()
                    .and_then(|content| content.strip_prefix(PERSONA))
                {
                    let (persona, named) = part(PERSONA);
                    let rest = rest.to_owned();
                    parts.push(persona);
                    message["content"] = json!([named, rest]);
                }
                message
            })
            .collect();
        self.messages = ask.messages.len();
        let names: Vec<&Value> = ask
            .tools
            .iter()
            .map(|tool| &tool["function"]["name"])
            .collect();
        let mut words = json!({"messages": messages, "tools": names});
        if !ask.tools.is_empty() {
            let (offered, named) = part(&json!(ask.tools).to_string());
            parts.push(offered);
            words["offered"] = named;
        }
        self.row(
            "asked",
            json!({"round": self.rounds, "model": model.name()}),
            words,
            parts,
        );
        self.answered(pieces)
    }

    /// The talk goes on from its first `messages`: what an ask had after them was for that ask alone.
    pub fn goes_on_from(&mut self, messages: usize) {
        self.messages = messages;
    }

    /// `pieces` handed on as they come, and all of them written once they end or nobody reads on.
    fn answered(&self, mut pieces: mpsc::Receiver<Piece>) -> mpsc::Receiver<Piece> {
        let (to, handed) = mpsc::channel(64);
        let (telling, round) = (self.clone(), self.rounds);
        let began = Instant::now();
        tokio::spawn(async move {
            let (mut text, mut calls, mut first_ms) =
                (String::new(), Vec::<Value>::new(), None::<u64>);
            let tell = |ended: &str,
                        why: Option<&str>,
                        text: &str,
                        calls: &[Value],
                        first_ms: Option<u64>| {
                telling.row(
                    "answered",
                    json!({"round": round, "model": telling.by.last(), "ended": ended, "why": why, "first_ms": first_ms,
                        "took_ms": began.elapsed().as_millis() as u64}),
                    json!({"text": text, "calls": calls}),
                    Vec::new(),
                );
            };
            loop {
                let piece = tokio::select! {
                    piece = pieces.recv() => piece,
                    () = to.closed() => {
                        tell("cut", None, &text, &calls, first_ms);
                        return;
                    }
                };
                match &piece {
                    Some(Piece::Text(more)) => text.push_str(more),
                    Some(Piece::Calls(asked)) => calls.extend(asked.iter().map(call)),
                    // Written before it is handed on, so what comes of it is written after.
                    Some(Piece::Done) => tell("whole", None, &text, &calls, first_ms),
                    Some(Piece::Failed(why)) => tell("failed", Some(why), &text, &calls, first_ms),
                    Some(Piece::UsageLimit(_)) => {
                        tell("usage_limit", None, &text, &calls, first_ms);
                    }
                    None => {}
                }
                let ended = !matches!(piece, Some(Piece::Text(_) | Piece::Calls(_)));
                if !ended {
                    first_ms.get_or_insert_with(|| began.elapsed().as_millis() as u64);
                }
                let Some(piece) = piece else {
                    tell("closed", None, &text, &calls, first_ms);
                    return;
                };
                let taken = to.send(piece).await.is_ok();
                if ended {
                    return;
                }
                if !taken {
                    tell("cut", None, &text, &calls, first_ms);
                    return;
                }
            }
        });
        handed
    }

    /// What the call named `name`, asked as `ask`, came to.
    pub fn result(&self, ask: &str, name: &str, result: &Value) {
        if self.about.is_some() {
            self.row(
                "result",
                json!({"ask": ask, "call": name}),
                json!({"result": result}),
                Vec::new(),
            );
        }
    }

    /// The decision it came to, how it ended, and the words that went to the voice.
    pub fn ended(&self, decision: &Decision, ended: &str, sent: &str) {
        if self.about.is_some() {
            self.row(
                "ended",
                json!({"said": decision.said, "quiet": decision.quiet, "ended": ended}),
                json!({"acts": decision.acts, "sent": sent}),
                Vec::new(),
            );
        }
    }
}

fn call(call: &Call) -> Value {
    json!({"id": call.id, "name": call.name, "args": call.args})
}

fn fields(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}

/// When words kept out of the record were last said, given they were at `at_us` and the lamp has
/// said `lines` (oldest first) since: each within [`OWN_KEEPS`] of the last may have said them again.
pub(crate) fn carried_to(at_us: u64, lines: &[Own], now_us: u64) -> u64 {
    lines
        .iter()
        .filter(|line| !line.theirs)
        .map(|line| now_us.saturating_sub(line.ago.as_micros() as u64))
        .fold(at_us, |last, said_us| {
            let near = Duration::from_micros(said_us.saturating_sub(last)) < OWN_KEEPS;
            if near { last.max(said_us) } else { last }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The answer to a care line was heard two minutes after it was written: eleven minutes after,
    /// the talker is still told it, so the words are kept out until ten minutes after it was heard.
    #[test]
    fn a_line_heard_late_keeps_its_words_out_as_long_as_it_is_told() {
        let minute = 60_000_000;
        let at = 100 * minute;
        let line = |ago: u64| Own {
            ago: Duration::from_micros(ago * minute),
            theirs: false,
            by: crate::Sayer::default(),
            text: "I'm here.".to_owned(),
            cut: false,
            as_is: false,
            of: Vec::new(),
            unheard: String::new(),
        };
        assert_eq!(
            carried_to(at, &[line(9)], at + 11 * minute),
            at + 2 * minute
        );
        // One after another; and one long after says nothing of it.
        let two = [line(9), line(1)];
        assert_eq!(carried_to(at, &two, at + 11 * minute), at + 10 * minute);
        assert_eq!(carried_to(at, &[line(1)], at + 20 * minute), at);
        // What the lamp said before stays before.
        assert_eq!(carried_to(at, &[line(12)], at + 11 * minute), at);
    }
}
