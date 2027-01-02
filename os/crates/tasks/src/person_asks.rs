//! What an agent at its work asks the person who gave it that work (`ask_person`, contract 0.312):
//! the question stands here until they answered or the work is over, and the agent's call waits for
//! it. `tasks/progress` tells it as work that waits for the person, with the question as its note, so
//! whoever tells people of their work asks them.
//!
//! In memory alone: a question lives as long as the call that asked it.
use pai_msgs::{TaskWork, TasksProgress, WaitsFor};
use serde_json::{Value, json};
use std::collections::BTreeMap;

mod scripts;
pub(crate) use scripts::{bind, revoke};

struct Asked {
    script: Option<scripts::Pending>,
    /// When it was asked, on the bus's clock: its number, as [`TaskWork::untold`] tells it.
    word: u64,
    question: String,
    /// What of it they have to hear as it stands.
    say: Vec<String>,
    told: bool,
    answer: Option<Value>,
    /// The agent has that answer.
    has_it: bool,
}

/// The newest question of each work, by the work's number.
#[derive(Default)]
pub struct Asks(BTreeMap<u64, Asked>);

type Said = Result<Value, &'static str>;

impl Asks {
    /// The agent of work `id` asks `question` at `now_us`, with what of it they have to hear as it
    /// stands. Only of work somebody asked for aloud: of any other there is nobody to ask. One question
    /// at a time. The same asked again is that one until the agent has its answer, as the agent's tools
    /// may have started again meanwhile: what the person said to it by then is brought, and they aren't
    /// asked twice.
    pub fn ask(
        &mut self,
        now: &TasksProgress,
        id: u64,
        (question, say): (&str, &[String]),
        now_us: u64,
    ) -> Said {
        let question = question.trim();
        if question.is_empty() {
            return Err("bad_request");
        }
        let work = now.tasks.iter().find(|work| work.id == id);
        let work = work.filter(|work| work.may_act() && work.goal.is_some());
        if work.ok_or("not_running")?.cause.is_none() {
            return Err("nobody_to_ask");
        }
        if let Some(asked) = self.0.get(&id).filter(|asked| !asked.has_it) {
            if (asked.question.as_str(), asked.say.as_slice()) == (question, say) {
                return Ok(json!({"id": id, "word": asked.word}));
            }
            if asked.answer.is_none() {
                return Err("asked_already");
            }
        }
        let word = now_us.max(1);
        let asked = Asked {
            script: None,
            word,
            question: question.to_owned(),
            say: say.to_vec(),
            told: false,
            answer: None,
            has_it: false,
        };
        self.0.insert(id, asked);
        crate::direct::waiting_for_person(id, true);
        Ok(json!({"id": id, "word": word}))
    }

    /// A question waits for its answer as long as the job that asked it stands.
    pub fn state(&self, id: u64, word: u64) -> Said {
        let asked = self.one(id, word).ok_or("not_asked")?;
        Ok(match &asked.answer {
            Some(answer) => json!({"id": id, "word": word, "answer": answer}),
            None => json!({"id": id, "word": word, "waits": true}),
        })
    }

    /// The agent has the answer to its question `word`, or acts on it now: the same asked again is a
    /// new one. Once alone: of two calls that waited for one yes the first may act on it.
    pub(crate) fn has_it(&mut self, id: u64, word: u64) -> Said {
        let asked = (self.0.get_mut(&id)).filter(|asked| asked.word == word && asked.live());
        let asked = asked.ok_or("not_asked")?;
        if asked.answer.is_none() {
            return Err("not_answered");
        }
        if asked.has_it {
            return Err("answered_already");
        }
        asked.has_it = true;
        Ok(json!({"id": id, "word": word, "finished": true}))
    }

    /// What the person said to question `word`, in a line that ended at `line_us`: their words, and
    /// whether those were a yes. A line from before the question answers none.
    pub fn answer(&mut self, (id, word): (u64, u64), said: (&str, bool), line_us: u64) -> Said {
        let asked = self
            .0
            .get_mut(&id)
            .filter(|asked| asked.word == word && asked.live());
        let asked = asked.ok_or("not_asked")?;
        if asked.answer.is_some() {
            return Err("answered_already");
        }
        if line_us <= asked.word {
            return Err("asked_since");
        }
        asked.answer = Some(json!({"words": said.0, "yes": said.1}));
        crate::direct::waiting_for_person(id, false);
        Ok(json!({"id": id, "word": word, "answered": true}))
    }

    /// Whether question `word` of work `id` is one of these.
    pub fn has(&self, id: u64, word: u64) -> bool {
        self.one(id, word).is_some()
    }

    /// They heard question `word`: whether there is such a one.
    pub fn told(&mut self, id: u64, word: u64) -> bool {
        let asked = self
            .0
            .get_mut(&id)
            .filter(|asked| asked.word == word && asked.live());
        asked.map(|asked| asked.told = true).is_some()
    }

    /// The whole of question `word`, as a work's other words are read.
    pub fn whole(&self, id: u64, word: u64) -> Option<Value> {
        let asked = self.one(id, word)?;
        Some(json!({"id": id, "data": {"ask": asked.question, "say": asked.say}}))
    }

    fn one(&self, id: u64, word: u64) -> Option<&Asked> {
        self.0
            .get(&id)
            .filter(|asked| asked.word == word && asked.live())
    }

    /// A stopped, ended or forgotten job has no question left to answer.
    pub(crate) fn follow(&mut self, now: &TasksProgress) {
        let going = |id: &u64| {
            let mut tasks = now.tasks.iter();
            tasks.any(|work| work.id == *id && work.may_act() && work.goal.is_some())
        };
        self.0.retain(|id, question| {
            let keep = if question.script.is_some() {
                question.live()
            } else {
                going(id)
            };
            if !keep && question.answer.is_none() {
                crate::direct::waiting_for_person(*id, false);
            }
            keep
        });
    }

    /// Tell the questions still waiting, each under its original number.
    pub fn tell(&mut self, now: &mut TasksProgress) {
        self.follow(now);
        self.add_runs(now);
        for work in &mut now.tasks {
            if let Some(asked) = self.0.get(&work.id).filter(|asked| asked.answer.is_none()) {
                *work = TaskWork {
                    waits_for: Some(WaitsFor::Person),
                    note: pai_msgs::TaskWork::shown(&asked.question),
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

    #[test]
    fn the_stop_request_alone_withdraws_permission_to_ask() {
        let mut asks = Asks::default();
        let mut work = now("started");
        let question = ("Which train?", &[][..]);
        asks.ask(&work, 7, question, 100).unwrap();
        work.tasks[0].stop_requested = true;
        asks.tell(&mut work);
        assert!(work.tasks[0].asks.is_none());
        assert_eq!(asks.ask(&work, 7, question, 101), Err("not_running"));
    }

    #[test]
    fn the_same_question_still_waits_while_the_job_is_running() {
        let mut asks = Asks::default();
        let mut work = now("started");
        let late = 60 * 60 * 1_000_000;
        let question = ("Which train?", &[][..]);
        let first = asks.ask(&work, 7, question, 100).unwrap();
        assert!(asks.told(7, 100));
        asks.tell(&mut work);
        assert_eq!(work.tasks[0].asks, Some(100));
        assert_eq!(work.tasks[0].untold, None);
        assert_eq!(asks.ask(&work, 7, question, late).unwrap(), first);
        assert_eq!(asks.state(7, 100).unwrap()["waits"], true);
        asks.answer((7, 100), ("The express", false), late + 1)
            .unwrap();
        assert_eq!(
            asks.state(7, 100).unwrap()["answer"]["words"],
            "The express"
        );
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
                (&long, &["ben@example.test".into()]),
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
                (&long, &["ben@example.test".into()]),
                101
            )
            .unwrap()["word"],
            100
        );
        assert_eq!(
            asks.ask(&now("started"), 7, ("And?", &[]), 101),
            Err("asked_already")
        );
        let told = |asks: &mut Asks| {
            let mut now = now("started");
            asks.tell(&mut now);
            now.check().unwrap();
            now.tasks.remove(0)
        };
        let work = told(&mut asks);
        assert_eq!(
            (work.waits_for, work.untold),
            (Some(WaitsFor::Person), Some(100))
        );
        assert!(work.goes_on(), "{:?}", work.note);
        let whole = json!({"ask": long, "say": ["ben@example.test"]});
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
        assert_eq!(asks.state(7, 100).unwrap()["waits"], true);
        asks.answer((7, 100), ("Yes, send it.", true), 200).unwrap();
        assert_eq!(
            asks.answer((7, 100), ("No!", false), 210),
            Err("answered_already")
        );
        let said = asks.state(7, 100).unwrap();
        assert_eq!(
            said["answer"],
            json!({"words": "Yes, send it.", "yes": true})
        );
        assert_eq!(
            (told(&mut asks).waits_for, told(&mut asks).note),
            (None, None)
        );
        // The next question is one of its own.
        asks.ask(&now("started"), 7, ("To his work address?", &[]), 300)
            .unwrap();
        assert_eq!(asks.state(7, 100), Err("not_asked"));
        assert_eq!(asks.state(7, 300).unwrap()["waits"], true);
    }

    /// The robot's tools ended while the person was answering, and the agent asks once more, word for word.
    #[test]
    fn an_answer_is_its_questions_until_the_agent_has_it() {
        let mut asks = Asks::default();
        let now = now("started");
        let question = ("Shall I send it?", &["ben@example.test".to_owned()][..]);
        asks.ask(&now, 7, question, 100).unwrap();
        assert_eq!(asks.read_for(7, 100, None, true), Err("not_answered"));
        asks.answer((7, 100), ("Yes, send it.", true), 200).unwrap();
        // Read by a call that is gone by then: nobody has it yet.
        assert_eq!(asks.state(7, 100).unwrap()["answer"]["yes"], true);
        assert_eq!(asks.ask(&now, 7, question, 300).unwrap()["word"], 100);
        assert_eq!(asks.state(7, 100).unwrap()["answer"]["yes"], true);
        let mut told = now.clone();
        asks.tell(&mut told);
        assert_eq!(told.tasks[0].asks, None, "they aren't asked again");
        asks.read_for(7, 100, None, true).unwrap();
        // The call from before the tools ended waited for the same yes, and comes second.
        assert_eq!(asks.read_for(7, 100, None, true), Err("answered_already"));
        // A second mail like the first needs a yes of its own.
        assert_eq!(asks.ask(&now, 7, question, 400).unwrap()["word"], 400);
        assert_eq!(asks.state(7, 400).unwrap()["waits"], true);
        // To another address, or another question, the answer was none.
        asks.answer((7, 400), ("Yes.", true), 500).unwrap();
        let other = ("Shall I send it?", &["tom@example.test".to_owned()][..]);
        assert_eq!(asks.ask(&now, 7, other, 600).unwrap()["word"], 600);
        assert_eq!(asks.state(7, 600).unwrap()["waits"], true);
        assert_eq!(asks.read_for(7, 400, None, true), Err("not_asked"));
    }

    /// Work nobody asked for aloud has nobody to ask, and a question ends with its work.
    #[test]
    fn a_question_has_somebody_to_answer_it_and_ends_with_its_work() {
        let mut asks = Asks::default();
        assert_eq!(
            asks.ask(&now("started"), 8, ("Which one?", &[]), 1),
            Err("nobody_to_ask")
        );
        assert_eq!(
            asks.ask(&now("done"), 7, ("Which one?", &[]), 1),
            Err("not_running")
        );
        assert_eq!(
            asks.ask(&now("started"), 7, ("  ", &[]), 1),
            Err("bad_request")
        );
        asks.ask(&now("started"), 7, ("Which one?", &[]), 1)
            .unwrap();
        asks.follow(&now("stopped"));
        assert_eq!(asks.state(7, 1), Err("not_asked"));
        asks.ask(&now("started"), 7, ("Which one?", &[]), 1)
            .unwrap();
        let mut forgotten = now("started");
        forgotten.tasks[0].goal = None;
        asks.tell(&mut forgotten);
        assert_eq!(forgotten.tasks[0].note, None);
        assert_eq!(
            asks.ask(&forgotten, 7, ("And now?", &[]), 3),
            Err("not_running")
        );
        assert_eq!(asks.state(7, 1), Err("not_asked"));
        assert_eq!(asks.answer((7, 1), ("Yes.", true), 3), Err("not_asked"));
    }
}
