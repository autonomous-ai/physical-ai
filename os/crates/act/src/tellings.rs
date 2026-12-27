//! One thing told by two (`docs/one-telling.md`, its first step). An ask to speak may name what it is asked for to tell
//! ([`ActRequest::TELLS`]): a timer's delivery, a job's word, a look-up. An answer may name what its model was told of as due
//! ([`ActRequest::MAY_TELL`]): whether it told that, only its words say. Here stands, by name, who was heard last. It holds
//! nothing back: it only writes down when a second one was heard for the same name, with a `?` where one of the two only may
//! have told it. An ask of which nobody heard a sound told nothing: whoever owes a thing asks for its turn first and may find
//! then that they had it. A remark of the thinking's names nothing. It is written down with a `?` when its step began before a
//! telling was over, so that it couldn't know of it.

use std::collections::VecDeque;

use pai_msgs::{ActFrom, ActHolds, ActRequest, ActionKind, MindTalk, RobotOutcome, Went};

/// A talk that has the voice.
struct Asked {
    ask: String,
    /// What it belongs to: one answer can be several asks.
    of: String,
    /// Each name, and whether it is asked for to tell that.
    names: Vec<(String, bool)>,
    /// When the step that chose a remark began.
    chosen_us: Option<u64>,
}

/// A talk that was heard, all of it or a part.
struct Told {
    name: String,
    sure: bool,
    ask: String,
    of: String,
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
        let args = [(ActRequest::TELLS, true), (ActRequest::MAY_TELL, false)];
        let names: Vec<_> = (args.into_iter())
            .flat_map(|(arg, sure)| {
                let names = request.names(arg).into_iter();
                names.map(move |name| (name.to_owned(), sure))
            })
            .collect();
        let chosen_us = (request.action.args.get(MindTalk::CHOSEN_US))
            .and_then(|at| at.as_u64())
            .filter(|_| request.from == ActFrom::Thought);
        if names.is_empty() && chosen_us.is_none() {
            return;
        }
        self.asked.push_back(Asked {
            ask: request.id.clone(),
            of: request.cause.clone().unwrap_or_else(|| request.id.clone()),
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
        let at = self.asked.iter().position(|one| one.ask == end.ask);
        let Some(asked) = at.and_then(|at| self.asked.remove(at)) else {
            return Vec::new();
        };
        let whole = end.outcome == Went::Did;
        if !whole && end.heard.is_none_or(|heard| heard == 0) {
            return Vec::new();
        }
        let named = |name: &str| asked.names.iter().find(|(its, _)| its == name);
        let mut notes = Vec::new();
        for before in self.told.iter().filter(|before| before.of != asked.of) {
            let how = if before.whole { "whole" } else { "in part" };
            let (name, ask, now) = (&before.name, &before.ask, &asked.ask);
            if let Some((_, sure)) = named(name) {
                notes.push(match *sure && before.sure {
                    true => format!("told again: {name}: {now}, after {ask} told it {how}"),
                    false => format!("told again? {name}: {now}, after {ask} was heard {how}"),
                });
            } else if before.sure && asked.chosen_us.is_some_and(|at| at < before.until_us) {
                notes.push(format!(
                    "told again? {name}: {now} is a remark chosen before {ask} was over"
                ));
            }
        }
        // What was told for sure isn't forgotten for one that only may have told it.
        let stays =
            |before: &Told| named(&before.name).is_none_or(|(_, sure)| before.sure && !sure);
        self.told.retain(stays);
        for (name, sure) in asked.names {
            if self.told.iter().any(|before| before.name == name) {
                continue;
            }
            self.told.push_back(Told {
                name,
                sure,
                ask: asked.ask.clone(),
                of: asked.of.clone(),
                whole,
                until_us: end.at_us,
            });
        }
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
        notes(told, (id, id), args, end).len()
    }

    /// The same, for an ask `id` that belongs to `of`, with what it writes down.
    fn notes(
        told: &mut Tellings,
        (id, of): (&str, &str),
        args: Value,
        end: (&str, Option<u32>, u64),
    ) -> Vec<String> {
        let from = if args.get("chosen_us").is_some() {
            "thought"
        } else {
            "talk"
        };
        let ask = json!({"id": id, "at_us": 1, "from": from, "cause": of,
            "action": {"kind": "talk", "what": "answer", "args": args}});
        told.given(&serde_json::from_value(ask).unwrap());
        let (went, heard, at_us) = end;
        let end = json!({"ask": id, "who": "voice", "what": "talk", "outcome": went, "heard": heard,
            "at_us": at_us, "took_ms": 1});
        told.ended(&serde_json::from_value(end).unwrap())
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

    /// "What's seven times eight?", asked as the tea is due: "Fifty-six." names the tea and doesn't tell it.
    #[test]
    fn an_answer_that_only_knew_of_it_is_no_sure_telling() {
        let (tells, may) = (json!({"tells": [TEA]}), json!({"may_tell": [TEA]}));
        let whole = |at| ("did", None, at);
        for (first, second) in [(&may, &tells), (&tells, &may), (&may, &may)] {
            let mut told = Tellings::default();
            says(&mut told, "d-1-s1", first.clone(), whole(20));
            let said = notes(&mut told, ("due-1", "due-1"), second.clone(), whole(30));
            assert!(
                said.len() == 1 && said[0].starts_with("told again? "),
                "{said:?}"
            );
        }
        // One that may have told it doesn't take the place of one that did.
        let mut told = Tellings::default();
        says(&mut told, "due-1", tells.clone(), whole(20));
        says(&mut told, "d-1-s1", may, whole(30));
        let said = notes(&mut told, ("due-2", "due-2"), tells, whole(40));
        assert_eq!(
            said,
            [format!(
                "told again: {TEA}: due-2, after due-1 told it whole"
            )]
        );
    }

    #[test]
    fn one_answer_in_two_asks_is_one_telling() {
        let may = || json!({"may_tell": [TEA]});
        let mut told = Tellings::default();
        notes(
            &mut told,
            ("d-427-s1", "d-427"),
            may(),
            ("dropped", Some(9), 20),
        );
        let rest = notes(
            &mut told,
            ("d-427-p2-s1", "d-427"),
            may(),
            ("did", None, 30),
        );
        assert!(rest.is_empty(), "{rest:?}");
    }

    /// Two that may each have been the hello of one visit, neither knowing of the other.
    #[test]
    fn two_first_words_in_one_visit_are_written_down() {
        let visit = |id: &str| json!({"may_tell": [id], "chosen_us": 5});
        let mut told = Tellings::default();
        let job = json!({"tells": [TEA], "may_tell": ["visit-1-f1"]});
        assert!(notes(&mut told, ("due-1", "due-1"), job, ("did", None, 20)).is_empty());
        let other = notes(
            &mut told,
            ("step-1-0", "step-1"),
            visit("visit-9-f2"),
            ("dropped", Some(0), 25),
        );
        assert!(other.is_empty(), "{other:?}");
        let hello = notes(
            &mut told,
            ("step-2-0", "step-2"),
            visit("visit-1-f1"),
            ("did", None, 30),
        );
        assert!(
            hello
                .iter()
                .any(|note| note.starts_with("told again? visit-1-f1: step-2-0, after due-1")),
            "{hello:?}"
        );
    }
}
