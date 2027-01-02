//! What somebody left there (contract 0.527), from the mind's own line to what is told of them: memory's store is the real
//! one, and only the bus and the model are stood in for.
use pai_learn::learner::World;
use pai_learn::left::{Asks, Left};
use pai_memory::days::Days;
use pai_memory::days_protocol::answer;
use pai_memory::store::{LocalTime, Options};
use serde_json::{Value, json};

const NOW: u64 = 1_791_892_800_000;
const ANA: &str = "p-00000000000000aa";
const BEN: &str = "p-00000000000000bb";

/// A model that says "left" where they said "weather" next, and nothing at all where they said "static".
struct Lamp {
    _dir: tempfile::TempDir,
    store: Days,
    asked: Vec<String>,
    out: bool,
    /// A talk opens once so many have been asked.
    opens_after: Option<usize>,
    /// Ana has everything forgotten while the model answers.
    forgets: bool,
}

impl Lamp {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let options = Options {
            dir: dir.path().join("store"),
            keep_days: 30,
            local: LocalTime::Offset(0),
        };
        Self {
            store: Days::open(options, NOW).unwrap(),
            _dir: dir,
            asked: Vec::new(),
            out: false,
            opens_after: None,
            forgets: false,
        }
    }

    fn ask(&mut self, body: &Value) -> Value {
        let answer = answer(&mut self.store, body.to_string().as_bytes(), NOW);
        let answer: Value = serde_json::from_str(answer.line.trim()).unwrap();
        assert_eq!(answer["ok"], true, "{body}: {answer}");
        answer
    }

    fn says(&mut self, who: &str, minute: u64, heard: &str, said: &str) {
        let at = NOW - 7_200_000 + minute * 60_000;
        let line = pai_mind::journal_line(at, heard, said, Some(who.to_owned()));
        self.ask(&line);
    }

    /// What is marked of theirs, as it is told.
    fn left(&mut self, who: &str) -> Vec<String> {
        let last = self.store.written_of(who).unwrap().last;
        let left = last.into_iter().filter(|line| line.left);
        left.map(|line| line.heard).collect()
    }
}

impl World for Lamp {
    fn recall(&mut self, body: Value) -> Result<Value, String> {
        Ok(self.ask(&body))
    }
    fn remember(&mut self, body: Value) -> Result<Value, String> {
        Ok(self.ask(&body))
    }
    fn page(&mut self, _: Value) -> Result<Value, String> {
        unreachable!("no page is asked")
    }
    fn engine(&mut self, _: &Value) -> Result<Vec<String>, String> {
        unreachable!("no list is asked")
    }
    fn told(&self, _: Option<u64>) -> Option<String> {
        None
    }
}

impl Asks for Lamp {
    fn answer(&mut self, messages: Vec<Value>) -> Result<String, String> {
        assert_eq!(messages[0]["content"], pai_learn::left::QUESTION.trim_end());
        let asked = messages[1]["content"].as_str().unwrap().to_owned();
        assert!(!asked.contains(ANA) && !asked.contains(BEN));
        self.asked.push(asked.clone());
        if self.forgets {
            self.ask(&json!({"op": "forget_said", "speaker": ANA}));
        }
        let next = asked.rsplit_once("They said next: ").unwrap().1;
        match self.out || next.contains("static") {
            true => Err("no answer".into()),
            false if next.contains("weather") => Ok("left".into()),
            false => Ok("answered".into()),
        }
    }
    fn between_talks(&self) -> bool {
        self.opens_after.is_none_or(|most| self.asked.len() < most)
    }
}

#[test]
fn only_what_they_left_there_is_marked_and_each_is_asked_once() {
    let (mut lamp, mut left) = (Lamp::new(), Left::default());
    lamp.says(ANA, 0, "I had the interview", "How did it go?");
    lamp.says(BEN, 0, "my knee hurts", "Much?");
    lamp.says(ANA, 1, "What's the weather?", "Rain. Taking the bike?");
    lamp.says(BEN, 1, "only on the stairs", "Poor knee.");
    lamp.says(ANA, 2, "yes, the bike", "Have fun!");
    assert_eq!(left.round(&mut lamp), (1, None));
    assert_eq!(lamp.left(ANA), ["I had the interview"]);
    assert!(lamp.left(BEN).is_empty());
    assert_eq!(lamp.asked.len(), 3);
    assert_eq!(left.round(&mut lamp), (0, None));
    assert_eq!(lamp.asked.len(), 3, "nothing new");
    // Started again it asks once more, and nothing changes.
    assert_eq!(Left::default().round(&mut lamp), (1, None));
    assert_eq!(lamp.left(ANA), ["I had the interview"]);
}

/// The round came while they had said nothing more; what they say after it still counts, and a line of another talk doesn't.
#[test]
fn what_they_say_after_a_round_is_what_they_said_next_and_a_later_talk_is_not() {
    let (mut lamp, mut left) = (Lamp::new(), Left::default());
    lamp.says(ANA, 0, "I had the interview", "How did it go?");
    assert_eq!(left.round(&mut lamp), (0, None));
    lamp.says(ANA, 3, "What's the weather?", "Rain. Taking the bike?");
    assert_eq!(left.round(&mut lamp), (1, None));
    lamp.says(ANA, 60, "and the weather now?", "Sun.");
    assert_eq!(left.round(&mut lamp), (0, None));
    assert_eq!(lamp.asked.len(), 1, "an hour later is another talk");
    assert_eq!(lamp.left(ANA), ["I had the interview"]);
}

/// One that the model never answers holds up no other; out of reach, all are asked again.
#[test]
fn one_with_no_answer_is_asked_again_and_holds_up_no_other() {
    let (mut lamp, mut left) = (Lamp::new(), Left::default());
    lamp.says(ANA, 0, "the exam came", "And?");
    lamp.says(ANA, 1, "static", "Pardon?");
    lamp.says(ANA, 2, "What's the weather?", "Rain.");
    lamp.out = true;
    assert_eq!(left.round(&mut lamp), (0, Some("no answer".into())));
    lamp.out = false;
    assert_eq!(left.round(&mut lamp), (1, Some("no answer".into())));
    assert_eq!(lamp.left(ANA), ["static"]);
    lamp.asked.clear();
    assert_eq!(left.round(&mut lamp), (0, Some("no answer".into())));
    assert_eq!(lamp.asked.len(), 1);
}

#[test]
fn a_talk_that_opens_goes_first_and_the_rest_is_asked_after_it() {
    let (mut lamp, mut left) = (Lamp::new(), Left::default());
    lamp.says(ANA, 0, "the exam came", "And?");
    lamp.says(ANA, 1, "How is the weather?", "Rain. Why?");
    lamp.says(ANA, 2, "the weather tomorrow, then", "Sun.");
    lamp.opens_after = Some(1);
    assert_eq!(left.round(&mut lamp), (1, None));
    lamp.opens_after = None;
    assert_eq!(left.round(&mut lamp), (1, None));
    assert_eq!(lamp.asked.len(), 2);
}

#[test]
fn forgotten_while_the_model_answers_nothing_is_marked() {
    let (mut lamp, mut left) = (Lamp::new(), Left::default());
    lamp.says(ANA, 0, "I had the interview", "How did it go?");
    lamp.says(ANA, 1, "What's the weather?", "Rain.");
    lamp.forgets = true;
    assert_eq!(left.round(&mut lamp), (0, None));
    assert!(lamp.store.written_of(ANA).unwrap().last.is_empty());
}
