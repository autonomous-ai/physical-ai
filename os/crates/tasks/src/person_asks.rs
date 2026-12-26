//! What an agent at its work asks the person who gave it that work (`ask_person`, contract 0.312):
//! the question stands here until they answered or the work is over, and the agent's call waits for
//! it. `tasks/progress` tells it as work that waits for the person, with the question as its note, so
//! whoever tells people of their work asks them.
//!
//! In memory alone: a question lives as long as the call that asked it.
use crate::direct::{STUCK_AFTER, TOOL_QUIET_TIMES};
use crate::engine::shown;
use pai_msgs::{TaskWork, TasksProgress, WaitsFor, WorkStatus};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// How long a question stands: its agent's run is quiet meanwhile, and one quiet for longer than
/// this and [`STUCK_AFTER`] again is taken for stuck ([`crate::direct::quiet_limit`]).
pub const STANDS_FOR: Duration = STUCK_AFTER.saturating_mul(TOOL_QUIET_TIMES - 1);

struct Asked {
    /// When it was asked, on the bus's clock: its number, as [`TaskWork::untold`] tells it.
    word: u64,
    question: String,
    /// What of it they have to hear as it stands.
    say: Vec<String>,
    /// What it leaves out, for them to hear if they ask.
    more: Option<String>,
    told: bool,
    answer: Option<Value>,
}

impl Asked {
    fn stands(&self, now_us: u64) -> bool {
        Duration::from_micros(now_us.saturating_sub(self.word)) < STANDS_FOR
    }
}

/// The newest question of each work, by the work's number.
#[derive(Default)]
pub struct Asks(BTreeMap<u64, Asked>);

type Said = Result<Value, &'static str>;

impl Asks {
    /// The agent of work `id` asks `question` at `now_us`, with what of it they have to hear as it
    /// stands and what it leaves out. Only of work somebody asked for aloud: of any other there is nobody to ask. One question
    /// at a time; the same asked again is the one that waits, as its asker may have started again
    /// meanwhile.
    pub fn ask(
        &mut self,
        now: &TasksProgress,
        id: u64,
        (question, say, more): (&str, &[String], Option<&str>),
        now_us: u64,
    ) -> Said {
        let question = question.trim();
        if question.is_empty() {
            return Err("bad_request");
        }
        let work = now.tasks.iter().find(|work| work.id == id);
        let work = work.filter(|work| work.status == WorkStatus::Started);
        if work.ok_or("not_running")?.cause.is_none() {
            return Err("nobody_to_ask");
        }
        let waits = |asked: &Asked| asked.answer.is_none() && asked.stands(now_us);
        if let Some(asked) = self.0.get(&id).filter(|asked| waits(asked)) {
            let same = (
                asked.question.as_str(),
                asked.say.as_slice(),
                asked.more.as_deref(),
            );
            return match same == (question, say, more) {
                true => Ok(json!({"id": id, "word": asked.word})),
                false => Err("asked_already"),
            };
        }
        let word = now_us.max(1);
        let asked = Asked {
            word,
            question: question.to_owned(),
            say: say.to_vec(),
            more: more.map(str::to_owned),
            told: false,
            answer: None,
        };
        self.0.insert(id, asked);
        Ok(json!({"id": id, "word": word}))
    }

    /// What became of question `word` at `now_us`: `answer`, or that it `waits`. One that stood for
    /// [`STANDS_FOR`] without an answer is let go, and told as that.
    pub fn state(&mut self, id: u64, word: u64, now_us: u64) -> Said {
        let asked = self.one(id, word).ok_or("not_asked")?;
        if asked.answer.is_none() && !asked.stands(now_us) {
            self.0.remove(&id);
            return Err("no_answer");
        }
        Ok(match &asked.answer {
            Some(answer) => json!({"id": id, "word": word, "answer": answer}),
            None => json!({"id": id, "word": word, "waits": true}),
        })
    }

    /// What the person said to question `word`, in a line that ended at `line_us`: their words, and
    /// whether those were a yes. A line from before the question answers none.
    pub fn answer(&mut self, (id, word): (u64, u64), said: (&str, bool), line_us: u64) -> Said {
        let asked = self.0.get_mut(&id).filter(|asked| asked.word == word);
        let asked = asked.ok_or("not_asked")?;
        if asked.answer.is_some() {
            return Err("answered_already");
        }
        if line_us <= asked.word {
            return Err("asked_since");
        }
        asked.answer = Some(json!({"words": said.0, "yes": said.1}));
        Ok(json!({"id": id, "word": word, "answered": true}))
    }

    /// They heard question `word`: whether there is such a one.
    pub fn told(&mut self, id: u64, word: u64) -> bool {
        let asked = self.0.get_mut(&id).filter(|asked| asked.word == word);
        asked.map(|asked| asked.told = true).is_some()
    }

    /// The whole of question `word`, as a work's other words are read.
    pub fn whole(&self, id: u64, word: u64) -> Option<Value> {
        let asked = self.one(id, word)?;
        let mut data = json!({"ask": asked.question, "say": asked.say});
        if let Some(more) = &asked.more {
            data["more"] = json!(more);
        }
        Some(json!({"id": id, "data": data}))
    }

    fn one(&self, id: u64, word: u64) -> Option<&Asked> {
        self.0.get(&id).filter(|asked| asked.word == word)
    }

    /// Lets go of the questions of work that is over in `now`, and tells the others in it.
    pub fn tell(&mut self, now: &mut TasksProgress, now_us: u64) {
        let going = |id: &u64| {
            let mut tasks = now.tasks.iter();
            tasks.any(|work| work.id == *id && work.status == WorkStatus::Started)
        };
        self.0.retain(|id, _| going(id));
        for work in &mut now.tasks {
            // Everything forgotten: nothing of what it is for is told any more.
            let kept = work.goal.is_some();
            let asked = self.0.get(&work.id);
            let asked = asked.filter(|asked| asked.answer.is_none() && asked.stands(now_us));
            if let Some(asked) = asked.filter(|_| kept) {
                *work = TaskWork {
                    waits_for: Some(WaitsFor::Person),
                    note: shown(&asked.question),
                    untold: (!asked.told).then_some(asked.word),
                    asks: Some(asked.word),
                    ..work.clone()
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(status: &str) -> TasksProgress {
        serde_json::from_value(json!({"store_id": "0a1b2c3d".repeat(4), "tasks": [
            {"id": 7, "status": status, "line_us": 5, "cause": "line-1", "goal": "answer Ben's mail"},
            {"id": 8, "status": "started", "line_us": 5, "goal": "nobody's"}]}))
        .unwrap()
    }

    /// Asked, told as work that waits, heard, answered: the agent has their words and whether they
    /// were a yes, and the work goes on.
    #[test]
    fn a_question_is_told_until_it_is_answered() {
        let mut asks = Asks::default();
        let long = format!("{} Shall I send it?", "Dear Ben, thank you. ".repeat(20));
        assert_eq!(
            asks.ask(
                &now("started"),
                7,
                (&long, &["ben@example.test".into()], Some("P.S.")),
                100
            )
            .unwrap()["word"],
            100
        );
        // The same asked again, by one that started again, is the one that waits.
        assert_eq!(
            asks.ask(
                &now("started"),
                7,
                (&long, &["ben@example.test".into()], Some("P.S.")),
                101
            )
            .unwrap()["word"],
            100
        );
        assert_eq!(
            asks.ask(&now("started"), 7, ("And?", &[], None), 101),
            Err("asked_already")
        );
        let told = |asks: &mut Asks| {
            let mut now = now("started");
            asks.tell(&mut now, 350);
            now.check().unwrap();
            now.tasks.remove(0)
        };
        let work = told(&mut asks);
        assert_eq!(
            (work.waits_for, work.untold),
            (Some(WaitsFor::Person), Some(100))
        );
        assert!(work.note_is_cut(), "{:?}", work.note);
        let whole = json!({"ask": long, "say": ["ben@example.test"], "more": "P.S."});
        assert_eq!(asks.whole(7, 100).unwrap()["data"], whole);
        assert!(!asks.told(7, 99) && asks.told(7, 100));
        let work = told(&mut asks);
        assert_eq!(
            (work.waits_for, work.untold),
            (Some(WaitsFor::Person), None)
        );
        assert_eq!(
            asks.answer((7, 100), ("Yes.", true), 90),
            Err("asked_since")
        );
        assert_eq!(asks.state(7, 100, 150).unwrap()["waits"], true);
        asks.answer((7, 100), ("Yes, send it.", true), 200).unwrap();
        assert_eq!(
            asks.answer((7, 100), ("No!", false), 210),
            Err("answered_already")
        );
        let said = asks.state(7, 100, u64::MAX).unwrap();
        assert_eq!(
            said["answer"],
            json!({"words": "Yes, send it.", "yes": true})
        );
        assert_eq!(
            (told(&mut asks).waits_for, told(&mut asks).note),
            (None, None)
        );
        // The next question is one of its own.
        asks.ask(&now("started"), 7, ("To his work address?", &[], None), 300)
            .unwrap();
        assert_eq!(asks.state(7, 100, 301), Err("not_asked"));
        // Nobody came for so long that its run would be taken for stuck: no answer is no yes.
        let late = 300 + STANDS_FOR.as_micros() as u64;
        assert_eq!(asks.state(7, 300, late - 1).unwrap()["waits"], true);
        assert_eq!(asks.state(7, 300, late), Err("no_answer"));
        assert_eq!(
            asks.answer((7, 300), ("Yes.", true), late + 1),
            Err("not_asked")
        );
        assert_eq!(told(&mut asks).waits_for, None);
    }

    /// Work nobody asked for aloud has nobody to ask, and a question ends with its work.
    #[test]
    fn a_question_has_somebody_to_answer_it_and_ends_with_its_work() {
        let mut asks = Asks::default();
        assert_eq!(
            asks.ask(&now("started"), 8, ("Which one?", &[], None), 1),
            Err("nobody_to_ask")
        );
        assert_eq!(
            asks.ask(&now("done"), 7, ("Which one?", &[], None), 1),
            Err("not_running")
        );
        assert_eq!(
            asks.ask(&now("started"), 7, ("  ", &[], None), 1),
            Err("bad_request")
        );
        asks.ask(&now("started"), 7, ("Which one?", &[], None), 1)
            .unwrap();
        asks.tell(&mut now("stopped"), 2);
        assert_eq!(asks.state(7, 1, 2), Err("not_asked"));
        asks.ask(&now("started"), 7, ("Which one?", &[], None), 1)
            .unwrap();
        let mut forgotten = now("started");
        forgotten.tasks[0].goal = None;
        asks.tell(&mut forgotten, 2);
        assert_eq!(forgotten.tasks[0].note, None);
        // One that ran out with nobody left to read that (its caller began again) blocks none.
        let late = 1 + STANDS_FOR.as_micros() as u64;
        assert_eq!(
            asks.ask(&now("started"), 7, ("And now?", &[], None), late - 1),
            Err("asked_already")
        );
        asks.ask(&now("started"), 7, ("And now?", &[], None), late)
            .unwrap();
    }
}
