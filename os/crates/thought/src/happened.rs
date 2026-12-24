//! What the stream takes from `world/happened` (contract 0.145), the one list of what happened
//! around the lamp and what it did itself: each entry once, by its number.

use crate::stream::{Did, Fresh, Heard, Learned, Said};
use pai_bus::{Bus, Subscriber};
use pai_msgs::{Actor, Happened, HappenedAct, HappenedLine, Went, WorldEventKind, WorldHappened};
use serde_json::Value;

/// `world/happened`'s reader, from `pai-world` alone: it holds what people said.
#[cfg(target_os = "linux")]
pub fn subscribe(bus: &Bus, name: &str) -> std::io::Result<Subscriber> {
    bus.subscribe_from(
        WorldHappened::TOPIC,
        name,
        WorldHappened::TYPE,
        WorldHappened::WRITERS,
    )
}

/// Off Linux no sender is named, so a writer list would take nothing.
#[cfg(not(target_os = "linux"))]
pub fn subscribe(bus: &Bus, name: &str) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(WorldHappened::TOPIC, name, WorldHappened::TYPE)
}

/// How far the list has been read.
#[derive(Debug, Default)]
pub struct Reader {
    /// The number of the last entry taken; none before the first list.
    n: Option<u64>,
    /// When memory last forgot: no word from before it is taken, whenever it is told.
    forgot_us: u64,
}

impl Reader {
    /// The number of the last entry taken.
    pub fn n(&self) -> Option<u64> {
        self.n
    }

    /// Memory forgot at `at_us`: words of before that aren't taken any more.
    pub fn forgot(&mut self, at_us: u64) {
        self.forgot_us = self.forgot_us.max(at_us);
    }

    /// Takes what `list` has that wasn't taken yet into `fresh`. `run` marks this start's own steps.
    /// Of the first list, which began before this program did, all is known with its time and none
    /// of it is news: it starts no step.
    pub fn take(&mut self, list: &WorldHappened, run: &str, fresh: &mut Fresh) {
        // The lamp itself started again, and its numbers with it.
        let taken = self.n.filter(|taken| *taken <= list.n);
        for entry in &list.entries {
            let words = entry.heard.is_some() || entry.said.is_some();
            if taken.is_some_and(|taken| entry.n <= taken)
                || (words && entry.at_us <= self.forgot_us)
            {
                continue;
            }
            if self.n.is_none() {
                known(entry, run, fresh);
            } else {
                new(entry, run, fresh);
            }
        }
        self.n = Some(list.n);
        fresh.happened_n = self.n;
    }
}

/// An entry of the first list.
fn known(entry: &Happened, run: &str, fresh: &mut Fresh) {
    match (&entry.r#ref, &entry.heard) {
        (Some(line), Some(heard)) => {
            fresh.care |= heard.care;
            fresh.heard.extend(words(entry.at_us, line, heard));
            judged(line, heard.called.as_ref(), fresh);
        }
        _ if carries(entry, run, fresh) => {}
        _ if entry.kind.is_of_a_line() => {}
        _ => fresh
            .before
            .push((entry.at_us, told(entry.kind, &entry.r#ref))),
    }
}

/// An entry that came since the last look.
fn new(entry: &Happened, run: &str, fresh: &mut Fresh) {
    if let (Some(line), Some(heard)) = (&entry.r#ref, &entry.heard) {
        fresh.care |= heard.care;
        fresh.worded |= heard.words.is_some();
        fresh.heard.extend(words(entry.at_us, line, heard));
        fresh.lines.push(line_told(line, heard));
        fresh.line_ids.push(line.clone());
        judged(line, heard.called.as_ref(), fresh);
        // One said by someone turned to the lamp starts a step, as their look does.
        if heard.faced {
            let faced = told(WorldEventKind::FacedLine, &entry.r#ref);
            fresh.faced.push(line.clone());
            fresh.once.push(faced.clone());
            fresh.events.push(faced);
            fresh.cause_id = Some(line.clone());
        }
        return;
    }
    if carries(entry, run, fresh) {
        return;
    }
    let what = told(entry.kind, &entry.r#ref);
    if entry.kind.is_of_a_line() {
        fresh.once.push(what.clone());
    }
    // Not the lamp's own doing, which would start the next step at once, nor what every line in a
    // busy room brings: those are told in the next one.
    if entry.kind.starts_a_step() {
        if let Some(reference) = &entry.r#ref {
            fresh.cause_id = Some(reference.clone());
        }
        fresh.events.push(what);
    } else {
        fresh.own.push(what);
    }
}

/// Takes an entry that carries a judgment, what the lamp said or what an act came to: none is ever
/// news that starts a step. Whether it was one.
fn carries(entry: &Happened, run: &str, fresh: &mut Fresh) -> bool {
    if let Some(called) = &entry.judged {
        judged(
            entry.r#ref.as_deref().unwrap_or_default(),
            Some(called),
            fresh,
        );
    } else if let Some(said) = &entry.said {
        fresh.care |= said.care;
        // The voice's own care line has no words to tell.
        if !said.text.trim().is_empty() {
            fresh.said.push(Said {
                at_us: entry.at_us,
                text: said.text.trim().to_owned(),
                cut: said.cut,
                by: said.by,
            });
        }
    } else if let Some(went) = &entry.went {
        // `pai-act` ends a talk of the stream's under the talk's own ask. One that was spoken is told
        // by its words, which are the entry before it.
        let spoken = matches!(went.outcome, Went::Did | Went::Cut);
        if went.who == Actor::Voice && went.what == "talk" && spoken {
            return true;
        }
        let ask = entry.r#ref.clone().unwrap_or_default();
        fresh.did.push(did(entry.at_us, ask, went, run));
    } else {
        return false;
    }
    true
}

/// `pai-call`'s settled word on a line.
fn judged(line: &str, called: Option<&pai_msgs::Called>, fresh: &mut Fresh) {
    if let Some(called) = called {
        fresh.called.push((line.to_owned(), *called));
    }
}

/// A line's words, as the moments after it tell them, if it had any.
fn words(at_us: u64, line: &str, heard: &HappenedLine) -> Option<Heard> {
    Some(Heard {
        at_us,
        line: line.to_owned(),
        text: heard.words.clone()?,
        to_lamp: None,
    })
}

/// A heard line as the moment tells it as new: its id, who, the words and how they sounded. Whose
/// face it was is for programs, and whether it was for the lamp and said turned to it the stream
/// puts in as it tells the line.
fn line_told(line: &str, heard: &HappenedLine) -> String {
    let mut told = serde_json::to_value(heard).unwrap_or_default();
    if let Some(fields) = told.as_object_mut() {
        for of_programs in ["face", "faced", "called"] {
            fields.remove(of_programs);
        }
        fields.insert("line".into(), Value::from(line));
    }
    told.to_string()
}

/// An event as told: its kind, and what it is about.
fn told(kind: WorldEventKind, reference: &Option<String>) -> String {
    let kind = named(&kind);
    match reference {
        Some(reference) => format!("{kind} ({reference})"),
        None => kind,
    }
}

/// How an act ended, whichever part's, and one that never began too: told once, with what came of
/// it. `run` marks this start's own steps, so an ask that was the model's own is told as that.
fn did(at_us: u64, ask: String, act: &HappenedAct, run: &str) -> Did {
    let mut went = named(&act.outcome);
    if let Some(why) = &act.why {
        went.push_str(&format!(", {why}"));
    }
    if let Some(by) = &act.by {
        went.push_str(&format!(", by {by}"));
    }
    // Of a skill's run: what of it wasn't done, so "danced, without its light" isn't told as danced.
    for step in &act.undone {
        went.push_str(&format!(
            "; its {} {}, {}",
            step.what,
            named(&step.outcome),
            step.why
        ));
    }
    if ask.starts_with(&format!("{run}-")) {
        went.push_str(", your ask");
    }
    Did {
        at_us,
        ask,
        what: act.what.clone(),
        went,
    }
}

/// What a person did just after an act (`learn/notes`), until `world/happened` carries it.
pub fn learned(note: &pai_msgs::LearnNote, now_us: u64) -> Learned {
    Learned {
        at_us: now_us,
        after: note.after.clone(),
        what: named(&note.what),
        within_ms: note.within_ms,
    }
}

/// A contract's word as it is on the wire.
fn named(value: &impl serde::Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list(n: u64, entries: Vec<Value>) -> WorldHappened {
        let list = json!({"n": n, "entries": entries});
        let list: WorldHappened = serde_json::from_value(list).unwrap();
        list.check().unwrap();
        list
    }

    fn entry(n: u64, kind: &str, about: &str, carries: (&str, Value)) -> Value {
        let mut entry = json!({"n": n, "kind": kind, "at_us": n * 10, "since_us": n * 10,
            "ref": about});
        if !carries.0.is_empty() {
            entry[carries.0] = carries.1;
        }
        entry
    }

    fn line(n: u64, about: &str, words: &str, faced: bool) -> Value {
        let heard = json!({"words": words, "face": "f1", "faced": faced});
        entry(n, "heard", about, ("heard", heard))
    }

    /// A reader that has had its first list, empty.
    fn begun() -> Reader {
        let mut reader = Reader::default();
        reader.take(&list(1, vec![]), "run", &mut Fresh::default());
        reader
    }

    fn taken(reader: &mut Reader, list: &WorldHappened) -> Fresh {
        let mut fresh = Fresh::default();
        reader.take(list, "run", &mut fresh);
        fresh
    }

    /// The list comes again and again, with what it had before: each entry is taken once.
    #[test]
    fn each_entry_is_taken_once() {
        let mut reader = begun();
        let said = json!({"text": "Hi!", "by": "lamp"});
        let first = vec![
            line(2, "l-1", "hello", false),
            entry(3, "said", "a-1", ("said", said)),
        ];
        let fresh = taken(&mut reader, &list(3, first.clone()));
        assert_eq!((fresh.lines.len(), fresh.said.len()), (1, 1));
        assert_eq!((fresh.heard[0].at_us, fresh.said[0].at_us), (20, 30));
        assert_eq!(fresh.said[0].by, pai_msgs::LineBy::Lamp);
        assert_eq!(fresh.happened_n, Some(3));
        let mut more = first;
        more.push(entry(9, "sudden_sound", "s-1", ("", Value::Null)));
        let fresh = taken(&mut reader, &list(9, more.clone()));
        assert!(fresh.lines.is_empty() && fresh.said.is_empty());
        assert_eq!(fresh.events, ["sudden_sound (s-1)"]);
        assert_eq!(reader.n(), Some(9));
        // `pai-world` started again: it has no entries, and its numbers go on.
        assert!(taken(&mut reader, &list(9, vec![])).events.is_empty());
        // The lamp started again, and so did the count.
        let again = vec![entry(2, "touch", "t-1", ("", Value::Null))];
        assert_eq!(taken(&mut reader, &list(2, again)).events, ["touch (t-1)"]);
    }

    /// What happened before this program was up is known, with its time, and starts no step.
    #[test]
    fn the_first_list_is_known_and_no_news() {
        let went = json!({"who": "body", "what": "move.nod", "outcome": "did"});
        let first = vec![
            entry(2, "arrived", "f1", ("", Value::Null)),
            line(3, "l-1", "hello", true),
            entry(4, "outcome", "run-1-0", ("went", went)),
        ];
        let fresh = taken(&mut Reader::default(), &list(4, first));
        assert!(!fresh.changed() && fresh.lines.is_empty() && fresh.cause_id.is_none());
        assert_eq!(fresh.before, [(20, "arrived (f1)".to_owned())]);
        assert_eq!((fresh.heard.len(), fresh.did.len()), (1, 1));
    }

    /// One said by someone turned to the lamp starts a step, any other line doesn't; a line comes
    /// before `pai-call` has settled it, and its word after.
    #[test]
    fn a_line_is_told_at_once_and_its_judgment_after_it() {
        let mut reader = begun();
        let fresh = taken(
            &mut reader,
            &list(2, vec![line(2, "l-1", "pass the salt", false)]),
        );
        assert!(!fresh.changed() && fresh.worded && fresh.called.is_empty());
        assert_eq!(fresh.lines, [r#"{"line":"l-1","words":"pass the salt"}"#]);
        let fresh = taken(
            &mut reader,
            &list(3, vec![line(3, "l-2", "hello you", true)]),
        );
        assert!(fresh.changed());
        assert_eq!(fresh.cause_id.as_deref(), Some("l-2"));
        assert_eq!(
            (&fresh.faced[..], &fresh.once[..]),
            (&["l-2".to_owned()][..], &fresh.events[..])
        );
        let judged = entry(4, "judged", "l-2", ("judged", json!({"open": false})));
        let fresh = taken(&mut reader, &list(4, vec![judged]));
        assert!(!fresh.changed() && fresh.lines.is_empty());
        assert!(fresh.called[0].0 == "l-2" && !fresh.called[0].1.open);
        // No words came, so nothing was heard that could be told after.
        let none = entry(5, "heard", "l-3", ("heard", json!({"faced": false})));
        let fresh = taken(&mut reader, &list(5, vec![none]));
        assert!(!fresh.worded && fresh.heard.is_empty() && fresh.line_ids == ["l-3"]);
    }

    /// After a forget no word from before it is taken, though `pai-world` still tells it for a
    /// moment; what was done is.
    #[test]
    fn a_forget_takes_the_words_from_before_it() {
        let mut reader = begun();
        reader.forgot(25);
        let went = json!({"who": "body", "what": "move.nod", "outcome": "did"});
        let all = vec![
            line(2, "l-1", "my secret", true),
            entry(3, "outcome", "a-1", ("went", went)),
            line(4, "l-2", "good morning", false),
        ];
        let fresh = taken(&mut reader, &list(4, all));
        assert_eq!(fresh.line_ids, ["l-2"]);
        assert!(fresh.did.len() == 1 && !fresh.changed());
    }

    /// A line of self-harm, and an answer to one, close the record; the voice's own care line has
    /// no words to tell.
    #[test]
    fn a_care_line_and_its_answer_are_marked() {
        let mut reader = begun();
        let heard = json!({"words": "x", "faced": false, "care": true});
        let heard = entry(2, "heard", "l-1", ("heard", heard));
        assert!(taken(&mut reader, &list(2, vec![heard])).care);
        let said = json!({"text": "", "by": "lamp", "own": "care", "care": true});
        let fresh = taken(
            &mut reader,
            &list(3, vec![entry(3, "said", "a-1", ("said", said))]),
        );
        assert!(fresh.care && fresh.said.is_empty());
    }

    /// A talk that was spoken is told by its words; one that wasn't, by its end.
    #[test]
    fn a_spoken_talk_is_told_by_its_words_alone() {
        let mut reader = begun();
        let end = |n: u64, outcome: &str| {
            let mut went = json!({"who": "voice", "what": "talk", "outcome": outcome});
            if outcome != "did" {
                went["why"] = json!("busy");
            }
            entry(n, "outcome", "run-3-0", ("went", went))
        };
        assert!(
            taken(&mut reader, &list(2, vec![end(2, "did")]))
                .did
                .is_empty()
        );
        let fresh = taken(&mut reader, &list(3, vec![end(3, "dropped")]));
        assert_eq!(fresh.did[0].went, "dropped, busy, your ask");
    }

    /// Every ask that ended is told with why, whose ask it was, and what of a skill wasn't done.
    #[test]
    fn an_act_is_told_with_what_came_of_it_and_whose_ask_it_was() {
        let ended = |ask: &str, carries: Value| {
            let act: HappenedAct = serde_json::from_value(carries).unwrap();
            did(9, ask.into(), &act, "run").went
        };
        let nod = json!({"who": "body", "what": "move.nod", "outcome": "did"});
        assert_eq!(ended("run-4-0", nod.clone()), "did, your ask");
        // A light a skill asked for isn't told as the model's own.
        assert_eq!(ended("dance-7", nod), "did");
        let say = json!({"who": "voice", "what": "say", "outcome": "dropped", "why": "not_said"});
        assert_eq!(ended("run-5-1", say), "dropped, not_said, your ask");
        let cut = json!({"who": "skills", "what": "dance", "outcome": "cut", "why": "stop",
            "by": "said"});
        assert_eq!(ended("run-5-0", cut), "cut, stop, by said, your ask");
        let danced = json!({"who": "skills", "what": "run", "outcome": "did",
            "undone": [{"what": "light", "outcome": "failed", "why": "not_reached"}]});
        assert_eq!(
            ended("run-6-0", danced),
            "did; its light failed, not_reached, your ask"
        );
    }
}
