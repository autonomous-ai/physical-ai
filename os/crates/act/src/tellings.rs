//! One thing told by two (`docs/one-telling.md`, its first step). Each ask to speak may name what it tells
//! ([`ActRequest::TELLS`]): a timer's delivery, a job's word, a look-up. Here stands, by name, which ask was heard telling it
//! last. It holds nothing back: it only writes down when a second one was heard for the same name. An ask of which nobody
//! heard a sound told nothing: whoever owes a thing asks for its turn first and may find then that they had it.
//! A remark of the thinking's names nothing. It is written down when its step began before a telling was over, so that it
//! couldn't know of it.

use std::collections::VecDeque;

use pai_msgs::{ActFrom, ActHolds, ActRequest, ActionKind, MindTalk, RobotOutcome, Went};

/// A talk that has the voice.
struct Asked {
    ask: String,
    names: Vec<String>,
    /// When the step that chose a remark began.
    chosen_us: Option<u64>,
}

/// A talk that was heard, all of it or a part.
struct Told {
    name: String,
    ask: String,
    whole: bool,
    until_us: u64,
}

/// Who told what last, by name.
#[derive(Default)]
pub struct Tellings {
    asked: VecDeque<Asked>,
    told: VecDeque<Told>,
}

impl Tellings {
    /// A talk has the voice now.
    pub fn given(&mut self, request: &ActRequest) {
        if request.action.kind != ActionKind::Talk
            || self.asked.iter().any(|one| one.ask == request.id)
        {
            return;
        }
        let names: Vec<_> = request.tells().into_iter().map(str::to_owned).collect();
        let chosen_us = (request.action.args.get(MindTalk::CHOSEN_US))
            .and_then(|at| at.as_u64())
            .filter(|_| request.from == ActFrom::Thought && names.is_empty());
        if names.is_empty() && chosen_us.is_none() {
            return;
        }
        self.asked.push_back(Asked {
            ask: request.id.clone(),
            names,
            chosen_us,
        });
        if self.asked.len() > ActHolds::ENDS_KEPT {
            self.asked.pop_front();
        }
    }

    /// An ask ended so, as its part told it: a line for the journal for each thing that was heard before it from
    /// another, in ids alone.
    pub fn ended(&mut self, end: &RobotOutcome) -> Vec<String> {
        let Some(at) = self.asked.iter().position(|one| one.ask == end.ask) else {
            return Vec::new();
        };
        let Some(asked) = self.asked.remove(at) else {
            return Vec::new();
        };
        let whole = end.outcome == Went::Did;
        if !whole && end.heard.is_none_or(|heard| heard == 0) {
            return Vec::new();
        }
        let mut notes = Vec::new();
        for before in &self.told {
            let how = if before.whole { "whole" } else { "in part" };
            let (name, ask) = (&before.name, &before.ask);
            if asked.names.contains(name) {
                notes.push(format!(
                    "told again: {name}: {}, after {ask} told it {how}",
                    asked.ask
                ));
            } else if asked.chosen_us.is_some_and(|at| at < before.until_us) {
                notes.push(format!(
                    "told again? {name}: {} is a remark chosen before {ask} was over",
                    asked.ask
                ));
            }
        }
        self.told
            .retain(|before| !asked.names.contains(&before.name));
        self.told.extend(asked.names.into_iter().map(|name| Told {
            name,
            ask: asked.ask.clone(),
            whole,
            until_us: end.at_us,
        }));
        while self.told.len() > ActHolds::ENDS_KEPT {
            self.told.pop_front();
        }
        notes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const TEA: &str = "due-0a1b2c3d-4-1";

    /// Asks for the voice and ends so.
    fn says(told: &mut Tellings, id: &str, args: Value, end: (&str, Option<u32>, u64)) -> usize {
        let from = if args.get("chosen_us").is_some() {
            "thought"
        } else {
            "talk"
        };
        let ask = json!({"id": id, "at_us": 1, "from": from,
            "action": {"kind": "talk", "what": "answer", "args": args}});
        told.given(&serde_json::from_value(ask).unwrap());
        let (went, heard, at_us) = end;
        let end = json!({"ask": id, "who": "voice", "what": "talk", "outcome": went, "heard": heard,
            "at_us": at_us, "took_ms": 1});
        told.ended(&serde_json::from_value(end).unwrap()).len()
    }

    #[test]
    fn a_thing_is_told_again_when_both_were_heard() {
        let tea = || json!({"tells": [TEA]});
        let (whole, part) = (("did", None), ("dropped", Some(9)));
        let (none, unknown) = (("dropped", Some(0)), ("dropped", None));
        for (first, second, again) in [
            (whole, whole, 1),
            (part, whole, 1),
            (whole, part, 1),
            // It asked for its turn and found that they had it, or it was the first to be heard.
            (whole, none, 0),
            (none, whole, 0),
            (unknown, whole, 0),
        ] {
            let mut told = Tellings::default();
            assert_eq!(says(&mut told, "due-1", tea(), (first.0, first.1, 20)), 0);
            let notes = says(&mut told, "d-1-s1", tea(), (second.0, second.1, 30));
            assert_eq!(notes, again, "{first:?} {second:?}");
        }
    }

    #[test]
    fn a_turn_without_a_sound_leaves_what_was_heard_before() {
        let mut told = Tellings::default();
        let tea = || json!({"tells": [TEA]});
        says(&mut told, "d-1-s1", tea(), ("did", None, 20));
        says(&mut told, "due-1", tea(), ("dropped", Some(0), 30));
        assert_eq!(says(&mut told, "due-2", tea(), ("did", None, 40)), 1);
    }

    #[test]
    fn another_delivery_is_no_second_telling() {
        let mut told = Tellings::default();
        says(
            &mut told,
            "due-1",
            json!({"tells": [TEA]}),
            ("did", None, 20),
        );
        let next = json!({"tells": ["due-0a1b2c3d-4-2"]});
        assert_eq!(says(&mut told, "due-2", next, ("did", None, 40)), 0);
    }

    #[test]
    fn a_remark_chosen_before_it_was_told_whole_may_be_the_same() {
        for (chosen, again) in [(5, 1), (19, 1), (20, 0), (25, 0)] {
            let mut told = Tellings::default();
            says(
                &mut told,
                "due-1",
                json!({"tells": [TEA]}),
                ("did", None, 20),
            );
            let remark = json!({"chosen_us": chosen});
            let notes = says(&mut told, "step-0", remark, ("did", None, 40));
            assert_eq!(notes, again, "{chosen}");
        }
    }
}
