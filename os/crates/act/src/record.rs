//! `pai-act`'s side of the day's record (contract 0.124): what became of each ask, how each act
//! ended whoever asked it, which line was for the lamp, each stop, and what the lamp was heard to say and seen to light, a row at a time,
//! to `pai-memory` ([`pai_ipc::day_record`]). It is read off the topics that say so, and it
//! decides nothing. Words another's row has are not in it.
use pai_ipc::day_record::DayRecord;
use pai_msgs::{ActRequest, ActionKind, CallVerdict, GateStop, RobotOutcome};
use serde_json::{Value, json};

/// What the ring shows, as `pai-light` alone says it.
pub(crate) const LIGHT_SHOW_WRITERS: &[pai_bus::Writer] =
    &[pai_bus::Writer::new("pai-light.service", "pai")];

/// The rows of one start. With no record kept, each of its calls does nothing.
#[derive(Default)]
pub(crate) struct Record {
    hand: Option<DayRecord>,
    /// What `light/show` last showed: it is said each second.
    shown: Value,
}

impl Record {
    pub fn keep(&mut self, hand: DayRecord) {
        self.hand = Some(hand);
    }

    fn row(&self, id: &str, what: &str, now_us: u64, facts: Value, words: Value) {
        if let Some(hand) = &self.hand {
            hand.about(id).row(what, now_us, facts, words, Vec::new());
        }
    }

    /// What became of a request, each time that changes: its ids and names. What it says to do in
    /// words is in its asker's own row.
    pub fn turn(&self, request: &ActRequest, turn: &str, why: Option<&str>, now_us: u64) {
        let action = &request.action;
        let named = matches!(
            action.kind,
            ActionKind::Act
                | ActionKind::Body
                | ActionKind::Light
                | ActionKind::Skill
                | ActionKind::Call
                | ActionKind::Withdraw
        ) && pai_msgs::is_id(&action.what);
        let facts = json!({
            "cause": request.cause, "asked_by": request.asked_by, "from": request.from,
            "kind": action.kind, "name": named.then_some(&action.what),
            "answers": action.answers, "with": request.when, "turn": turn, "why": why,
        });
        self.row(&request.id, "turn", now_us, facts, Value::Null);
    }

    /// How an act ended, whoever asked it.
    pub fn did(&self, outcome: &RobotOutcome, now_us: u64) {
        self.row(&outcome.ask, "did", now_us, json!(outcome), Value::Null);
    }

    /// A stop, as `pai-gate` took it: why what was under way was cut.
    pub fn stop(&self, stop: &GateStop, now_us: u64) {
        self.row(&stop.id, "stop", now_us, json!(stop), Value::Null);
    }

    /// Whether a line was for the lamp, as `pai-call` judged it and each time it does: why one was
    /// answered or not.
    pub fn verdict(&self, verdict: &CallVerdict, now_us: u64) {
        let id = Some(verdict.line.as_str()).filter(|line| !line.is_empty());
        let id = id.unwrap_or("stop");
        self.row(id, "verdict", now_us, json!(verdict), Value::Null);
    }

    /// A line the lamp says (`voice/line`). Its words are here only when no answer of a model's
    /// has them: a reply's and the talker's own are in the asker's row, or kept out there.
    pub fn said(&self, line: &Value, now_us: u64) {
        let mut facts = line.clone();
        let Some(text) = facts.as_object_mut().and_then(|line| line.remove("text")) else {
            return;
        };
        let (own, ask) = (line["own"].as_str(), line["ask"].as_str());
        let elsewhere = match own {
            Some("care") => true,
            // A reminder names the purpose of the line. The mind can still have written its words.
            None | Some("reminder") => {
                line["source"] == "reply" || ask.is_some_and(|ask| ask.starts_with("d-"))
            }
            Some(_) => false,
        };
        let id = ask.or(line["answers"].as_str()).unwrap_or("voice");
        let words = if elsewhere {
            facts["elsewhere"] = json!(true);
            Value::Null
        } else {
            json!({"text": text})
        };
        self.row(id, "said", now_us, facts, words);
    }

    /// What the ring shows (`light/show`), when it changes: the light, whose it is and its ask.
    /// A drawing's pixels change many times a second and are left out.
    pub fn light(&mut self, show: &Value, now_us: u64) {
        let request = &show["request"];
        let asked = (!request.is_null()).then(|| {
            json!({
                "light": request["light"], "pattern": request["pattern"],
                "drawn": !request["pixels"].is_null(), "source": request["claim"]["source"],
                "priority": request["claim"]["priority"], "cause": request["cause"],
                "ask": request["id"], "chosen": show["chosen"],
            })
        });
        let shown = json!({"person": show["person"], "person_at_ms": show["person_at_ms"],
            "asked": asked});
        if shown != self.shown {
            let id = request["id"].as_str().unwrap_or("light");
            self.row(id, "light", now_us, shown.clone(), Value::Null);
            self.shown = shown;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ids, names and codes of every ask; the words a person or a model said stay in the asker's
    /// row, and only a line no model was asked for has its text here.
    #[test]
    fn an_acts_rows_name_it_and_leave_the_words_to_their_asker() {
        let (hand, rows) = DayRecord::for_test();
        let mut record = Record::default();
        record.keep(hand);
        let request = |kind: &str, what: &str| -> ActRequest {
            serde_json::from_value(json!({"id": "9-0", "at_us": 5, "cause": "9",
                "from": "thought", "action": {"kind": kind, "what": what}}))
            .unwrap()
        };
        record.turn(&request("body", "nod"), "passed", Some("busy"), 7);
        for (kind, what) in [
            ("talk", "greet"),
            ("note", "tea"),
            ("task", "news"),
            ("timer", "tea"),
            ("intention", "wait"),
            ("light", "warm for Anna"),
        ] {
            record.turn(&request(kind, what), "given", None, 7);
        }
        let told: Vec<_> = rows.try_iter().collect();
        assert_eq!(told.len(), 7);
        assert_eq!((told[0].id.as_str(), told[0].at_us), ("9-0", 7));
        assert_eq!(told[0].facts["name"], "nod");
        assert_eq!(
            (&told[0].facts["turn"], &told[0].facts["why"]),
            (&json!("passed"), &json!("busy"))
        );
        for row in &told[1..] {
            assert!(
                row.facts["name"].is_null() && row.words.is_empty(),
                "{row:?}"
            );
        }

        for (line, id, text) in [
            (
                json!({"text": "a", "by": "lamp", "source": "reply", "request": 7}),
                "voice",
                None,
            ),
            (
                json!({"text": "b", "by": "lamp", "source": "exact", "ask": "d-1-2-s1"}),
                "d-1-2-s1",
                None,
            ),
            (
                json!({"text":"tea", "by":"lamp", "source":"exact", "own":"reminder", "ask":"d-1-2-s1"}),
                "d-1-2-s1",
                None,
            ),
            (
                json!({"text":"tea", "by":"lamp", "source":"reply", "own":"reminder", "ask":"due-1"}),
                "due-1",
                None,
            ),
            (
                json!({"text": "c", "by": "lamp", "source": "exact", "ask": "say-b0-1"}),
                "say-b0-1",
                Some("c"),
            ),
            (
                json!({"text": "Yes?", "by": "lamp", "source": "reply", "own": "call_answered", "answers": "line-9"}),
                "line-9",
                Some("Yes?"),
            ),
            (
                json!({"text": "", "by": "lamp", "source": "exact", "own": "care", "answers": "line-8"}),
                "line-8",
                None,
            ),
        ] {
            record.said(&line, 8);
            let row = rows.try_recv().unwrap();
            assert_eq!((row.what.as_str(), row.id.as_str()), ("said", id));
            assert_eq!(row.words.get("text").and_then(Value::as_str), text);
            assert!(row.facts.get("text").is_none());
        }
    }

    /// A stop and a verdict are there whole, under the line's id: neither holds a word.
    #[test]
    fn a_stop_and_a_verdict_are_rows_of_their_line() {
        let (hand, rows) = DayRecord::for_test();
        let mut record = Record::default();
        record.keep(hand);
        let verdict: CallVerdict = serde_json::from_value(json!({
            "line": "line-7", "called": {"open": false, "why": null}, "score": 0.5,
            "waited_ms": 40, "at_us": 6, "settled": true,
        }))
        .unwrap();
        record.verdict(&verdict, 7);
        let stop: GateStop =
            serde_json::from_value(json!({"id": "line-7", "by": "said", "at_us": 7})).unwrap();
        record.stop(&stop, 8);
        let told: Vec<_> = rows.try_iter().collect();
        assert_eq!(told.len(), 2);
        for (row, what) in told.iter().zip(["verdict", "stop"]) {
            assert_eq!((row.id.as_str(), row.what.as_str()), ("line-7", what));
            assert_eq!(row.check(), Ok(()));
        }
        assert_eq!(told[0].facts["score"], 0.5);
        assert_eq!(told[1].facts["by"], "said");
    }

    /// The ring's light is a row when it changes, not at each saying of it.
    #[test]
    fn a_light_is_a_row_when_it_changes() {
        let (hand, rows) = DayRecord::for_test();
        let mut record = Record::default();
        record.keep(hand);
        let show = |taken_at_us: u64, id: &str| {
            json!({"request": {"claim": {"source": "pai-act", "priority": "idle", "until_us": taken_at_us},
                "light": {"on": true}, "id": id, "cause": "9"}, "taken_at_us": taken_at_us})
        };
        for (at, id) in [(1, "9-1"), (2, "9-1"), (3, "9-2")] {
            record.light(&show(at, id), at);
        }
        record.light(&json!({}), 4);
        let told: Vec<_> = rows.try_iter().map(|row| (row.id, row.at_us)).collect();
        assert_eq!(
            told,
            [
                ("9-1".to_owned(), 1),
                ("9-2".to_owned(), 3),
                ("light".to_owned(), 4)
            ]
        );
    }
}
