//! The one place for the questions that wait for somebody's answer. Two kinds of them ([`For`]):
//! what the lamp asks before it does it, as it can't be undone or a word may have been misheard
//! (forgetting everything about them, [`crate::forget_me`], contract 0.297, and a skill that asks first, as
//! folding up to turn itself off does, contract 0.320); and what their agent asks at its work ("Shall I
//! send it?", contract 0.312).
//!
//! - **A question of the lamp's own** is open once it was said and any of it was heard, until they answered
//!   it or the talk it was asked in is over ([`crate::Mind::talk_over`]): an hour later a yes is to something
//!   else. **An agent's** is open once they were asked it, for as long as its work waits, and is theirs
//!   alone to answer who gave the work ([`crate::owed::may_answer`]).
//! - **With more than one open** a line can answer the one they were asked last. The one before waits its
//!   turn: it stays open, and the talk is told so ([`waits`]).
//! - **What a line is to it** the model is asked by itself ([`to_judge`]), beside the answer to that line,
//!   which so waits for nothing but this one word.
//! - **With their yes** to its own question the mind makes the call that asked; the agent's question takes
//!   any answer, word for word. The talk goes on from what came of it.
//!   It is never asked for the yes itself: with an answer to give and a function to choose besides, it said
//!   "I'll remember you" and called nothing (10 of 20, Bench M2 on #12964, 26 Dec), and took "Will you
//!   still know my name?" for a yes (5 of 20, core-loop-m2).
use crate::model::{Ask, Call, Piece};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::mpsc;

/// What waits for their answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum For {
    /// The mind's own call, as the model made it: made with their yes.
    Call(Call),
    /// Their agent at work `id`, with its question `word` ([`pai_msgs::TaskWork::asks`]): any answer goes
    /// to it.
    Work { id: u64, word: u64 },
}

/// Somebody was asked something, and it isn't answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub of: For,
    /// What they were asked, as it goes on from "You asked somebody".
    pub whether: String,
    /// Memory's id of who was asked, when only their own yes counts.
    pub person: Option<String>,
    /// The line the question answered. None of an agent's.
    pub line: String,
    pub at_us: u64,
    /// The lamp said something after it was told to ask: until then nobody was.
    pub said: bool,
    /// The words it asked with. An agent's are asked of `pai-tasks` as they are needed.
    pub question: String,
}

impl Asked {
    /// The question `word` of the agent at work `id`, which they were asked. Its number is the time the agent
    /// asked it.
    pub fn of_work(id: u64, word: u64) -> Self {
        Self {
            of: For::Work { id, word },
            whether: String::new(),
            person: None,
            line: String::new(),
            at_us: word,
            said: true,
            question: String::new(),
        }
    }

    /// The call that waits for their yes, if one does.
    pub fn call(&self) -> Option<&Call> {
        match &self.of {
            For::Call(call) => Some(call),
            For::Work { .. } => None,
        }
    }

    /// Whether the lamp's line `own` asks it.
    fn asked_in(&self, own: &crate::Own) -> bool {
        match self.of {
            For::Call(_) => own.of.contains(&self.line),
            For::Work { id, word } => {
                let ask = format!("-{id}-{word}-");
                (own.of.iter()).any(|of| of.starts_with("work-") && of.contains(&ask))
            }
        }
    }

    /// When they were last asked it, by `own`, the lamp's last lines: an agent asks some time before there is
    /// a turn to say it in.
    pub fn last_us(&self, own: &[crate::Own], now_us: u64) -> u64 {
        let said = own.iter().filter(|own| own.lamps() && self.asked_in(own));
        let ago = said.map(|own| own.ago.as_micros()).min();
        let ago = ago.and_then(|ago| u64::try_from(ago).ok());
        ago.map_or(self.at_us, |ago| now_us.saturating_sub(ago))
    }

    /// Whether they heard any of it, by `own`, the lamp's last lines. None since then, and the voice hasn't
    /// told of them yet.
    pub fn stands(&self, own: &[crate::Own], now_us: u64) -> bool {
        let mut since = self.since(own, now_us).peekable();
        since.peek().is_none() || since.any(|own| self.asked_in(own))
    }

    /// What they heard the lamp say last, which their next words answer. None when nobody knows.
    fn heard(&self, own: &[crate::Own], now_us: u64) -> Option<String> {
        match self.since(own, now_us).next() {
            Some(_) => heard_last(own, self.ago(now_us)),
            None => Some(self.question.clone()).filter(|asked| !asked.is_empty()),
        }
    }

    fn since<'a>(
        &self,
        own: &'a [crate::Own],
        now_us: u64,
    ) -> impl Iterator<Item = &'a crate::Own> {
        let ago = self.ago(now_us);
        own.iter()
            .filter(move |own| own.lamps() && own.ago < ago && !own.text.trim().is_empty())
    }

    /// Whether an answer is `person`'s to give.
    pub fn is_for(&self, person: Option<&str>) -> bool {
        self.person.is_none() || self.person.as_deref() == person
    }

    pub fn ago(&self, now_us: u64) -> Duration {
        Duration::from_micros(now_us.saturating_sub(self.at_us))
    }
}

/// What a line was to the question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Yes,
    No,
    /// They want it otherwise.
    Change,
    /// It wasn't one for a yes or a no, and they answered it.
    Answer,
    /// None of these, or nobody could say: nothing is done, and it stays open.
    Other,
}

/// The model was asked what a line is to a question.
pub struct Judging {
    pub pieces: mpsc::Receiver<Piece>,
    /// What of the question they have to have heard for a yes, and haven't ([`crate::owed::not_heard`]).
    pub missing: Vec<String>,
}

/// What somebody's next line is to the question that waits for them. A question of its own, with nothing
/// else to do, and it goes by the last they heard of the lamp: a yes to something it asked since is none to
/// this (core-loop-m2 on #12964, 26 Dec; Builder 2b's words, 0.312).
pub(crate) const WHAT_THEY_SAID: &str = include_str!("they_said.md");

/// Asks what `words` are to what somebody was `asked`, who heard the lamp say `own` since. None when
/// nobody knows what they heard last: then nobody can say what a yes is to.
pub fn to_judge(asked: &Asked, own: &[crate::Own], words: &str, now_us: u64) -> Option<Ask> {
    let quoted = |words: &str| words.trim().replace('"', "'");
    let heard = asked.heard(own, now_us)?;
    let told = format!(
        "The question: {}\nThey last heard you say: \"{}\"\nThey said next: \"{}\"",
        asked.whether,
        quoted(&heard),
        quoted(words)
    );
    Some(Ask::line(WHAT_THEY_SAID, &told, Vec::new()))
}

/// The model's word for it, by the pieces of [`to_judge`].
pub async fn reply(pieces: mpsc::Receiver<Piece>) -> Reply {
    match crate::for_me::first_word_of(pieces).await {
        Ok(word) => match word.to_ascii_lowercase().as_str() {
            "yes" => Reply::Yes,
            "no" => Reply::No,
            "change" => Reply::Change,
            "answer" => Reply::Answer,
            _ => Reply::Other,
        },
        Err(why) => {
            eprintln!(
                "pai-mind: what they said to the question isn't known: {}",
                why.0
            );
            Reply::Other
        }
    }
}

/// The lamp's lines of its `own` that were `since` then and of which anything was heard, the newest last.
fn said_since(own: &[crate::Own], since: Duration) -> Vec<&crate::Own> {
    let mut said: Vec<_> = (own.iter())
        .filter(|own| own.lamps() && own.ago < since && !own.text.trim().is_empty())
        .collect();
    said.sort_by_key(|own| std::cmp::Reverse(own.ago));
    said
}

/// Whether how much of `own` was heard is known: cut short with nothing told of where, it isn't.
fn known(own: &crate::Own) -> bool {
    !own.cut || !own.unheard.is_empty()
}

/// The lamp's words they heard `since` then, by its lines `own`: none of a line nobody knows it of.
pub(crate) fn surely_heard(own: &[crate::Own], since: Duration) -> String {
    let said = said_since(own, since);
    let said = said.iter().filter(|own| known(own));
    let words: Vec<&str> = said.map(|own| own.text.trim()).collect();
    words.join("\n")
}

/// The last thing they heard the lamp say, by its lines `own`, if that was `since` then: all its lines
/// of the same answer or telling. With the last cut short and nothing told of where, nobody knows what
/// they heard last: none, never the one before it.
pub(crate) fn heard_last(own: &[crate::Own], since: Duration) -> Option<String> {
    let mut heard = said_since(own, since);
    let last = *heard.last().filter(|own| known(own))?;
    heard.retain(|own| *own == last || own.of.iter().any(|of| last.of.contains(of)));
    let words: Vec<&str> = heard.iter().map(|own| own.text.trim()).collect();
    Some(words.join(" "))
}

/// Beside a line, while the question is open. True whatever that line is: an answer made beside the
/// judging is said only when it was no yes.
pub fn note(asked: &Asked, now_us: u64) -> String {
    let (ago, whether) = (crate::ago(asked.ago(now_us)), &asked.whether);
    let forget = |call: &Call| call.name == crate::forget_me::FORGET_ME;
    let more = match asked.call().is_some_and(forget) {
        true => crate::forget_me::MORE,
        false => "",
    };
    format!(
        "(For you to know, not to answer: {ago} you asked them {whether}. A clear yes to that has it done \
         for you, and what came of it stands after their words. With nothing there, what they say now was \
         no yes, and nothing is done yet: they may ask you about it, want it otherwise, or let it go.{more})"
    )
}

/// Beside a line, of a question from before the one it can answer.
pub fn waits(asked: &Asked, now_us: u64) -> String {
    let (ago, whether) = (crate::ago(asked.ago(now_us)), &asked.whether);
    format!(
        "(For you to know, not to answer: {ago} you asked them {whether}, and then something else. That \
         first question isn't answered and nothing is done for it. What they say now isn't to that one. \
         Once the other is settled, ask it again.)"
    )
}

/// What the model is told of a skill's function that waits for a yes: to ask for it.
pub fn ask_first(whether: &str) -> Value {
    json!({"ok": false, "why": crate::tasks::ASK_FIRST,
        "next": format!("Nothing is done yet. If they asked something about it, answer that first. Ask \
                         them shortly {whether}. Then wait.")})
}

/// What the model is told when it calls once more what was just done with their yes.
pub fn done_already() -> Value {
    json!({"ok": true, "now": "Done already, with their yes: once is enough."})
}

/// The same function, as the model is given it: told that it asks first.
pub fn declared(mut function: Value) -> Value {
    let about = function["function"]["description"]
        .as_str()
        .unwrap_or_default();
    let about = format!(
        "{about} Nothing is done when you call it: you are told what to ask them. Once they say yes to \
         that, it is done for you."
    );
    function["function"]["description"] = about.into();
    function
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(ago: u64, text: &str, of: &str) -> crate::Own {
        crate::Own {
            ago: Duration::from_secs(ago),
            theirs: false,
            by: crate::Sayer::default(),
            text: text.to_owned(),
            cut: false,
            as_is: false,
            of: vec![of.to_owned()],
            misnamed: false,
            unheard: String::new(),
        }
    }

    /// Only the last they heard is what they answer: the parts of one telling are one, a line nobody
    /// heard a word of is passed over, and one said since the question is another.
    #[test]
    fn what_they_heard_last_is_one_telling_of_the_lamps() {
        let own = |ago: u64, text: &str, of: &str| crate::Own {
            ago: Duration::from_secs(ago),
            theirs: false,
            by: crate::Sayer::default(),
            text: text.to_owned(),
            cut: false,
            as_is: false,
            of: vec![of.to_owned()],
            misnamed: false,
            unheard: String::new(),
        };
        let since = Duration::from_secs(60);
        let mut lines = vec![
            own(90, "Good morning.", "m-1"),
            own(20, "It's to Ben.", "w-1"),
            own(18, "Shall I send it?", "w-1"),
        ];
        let last = |lines: &[crate::Own]| heard_last(lines, since);
        assert_eq!(last(&lines[..1]), None, "from before it was asked");
        assert_eq!(last(&lines).unwrap(), "It's to Ben. Shall I send it?");
        lines.push(own(5, "", "l-2"));
        lines[3].unheard = "Shall I dim the light?".to_owned();
        assert_eq!(last(&lines).unwrap(), "It's to Ben. Shall I send it?");
        lines.push(own(4, "Shall I dim the light?", "l-2"));
        assert_eq!(last(&lines).unwrap(), "Shall I dim the light?");
        let sure = |lines: &[crate::Own]| surely_heard(lines, since);
        assert!(sure(&lines).ends_with("Shall I dim the light?"));
        // Cut short with nothing told of where: not known, and never the question before it.
        lines[4].cut = true;
        assert_eq!(last(&lines), None);
        assert_eq!(sure(&lines), "It's to Ben.\nShall I send it?");
        // What was cut before it and said after all is told with it.
        lines.truncate(3);
        lines[1].cut = true;
        assert_eq!(last(&lines).unwrap(), "It's to Ben. Shall I send it?");
        // Told where, it is what they heard of it.
        (lines[2].cut, lines[2].text) = (true, "Shall I".to_owned());
        lines[2].unheard = "send it?".to_owned();
        assert_eq!(last(&lines).unwrap(), "It's to Ben. Shall I");
    }

    /// A yes is judged by the last they heard, and by nothing when nobody knows what that was.
    #[test]
    fn a_yes_is_judged_by_the_last_they_heard() {
        let now_us = 100_000_000;
        let asked = Asked {
            of: For::Call(Call {
                id: "c-1".into(),
                name: "prepare_to_unplug".into(),
                args: json!({}),
            }),
            whether: "whether to turn yourself off".into(),
            person: Some("ana".into()),
            line: "l-1".into(),
            at_us: now_us - 60_000_000,
            said: true,
            question: "Shall I turn off?".into(),
        };
        let told =
            |own: &[crate::Own]| json!(to_judge(&asked, own, "Yes.", now_us).unwrap().messages);
        let before = own(90, "Good morning.", "m-1");
        let question = own(50, "Shall I turn off?", "l-1");
        let since = own(10, "Shall I dim the light?", "l-2");
        // The voice hasn't told of it yet.
        assert!(asked.stands(std::slice::from_ref(&before), now_us));
        assert!(told(&[before]).to_string().contains("Shall I turn off?"));
        let mut both = [question, since];
        assert!(asked.stands(&both, now_us));
        let judged = told(&both).to_string();
        assert!(judged.contains("dim the light") && !judged.contains("Shall I turn off?"));
        assert!(judged.contains("whether to turn yourself off"));
        assert!(!asked.stands(&both[1..], now_us), "nobody heard it");
        both[1].cut = true;
        assert!(to_judge(&asked, &both, "Yes.", now_us).is_none());
        assert!(asked.is_for(Some("ana")) && !asked.is_for(Some("ben")) && !asked.is_for(None));
    }

    /// The last they were asked, by when it was said: an agent's question may have waited for its turn.
    #[test]
    fn an_agents_question_is_as_new_as_the_line_that_said_it() {
        let now_us = 100_000_000;
        let asked = Asked::of_work(7, 40_000_000);
        assert_eq!(asked.last_us(&[], now_us), 40_000_000);
        let lines = [
            own(30, "Shall I send it?", "work-01234567-7-40000000-41000000"),
            own(
                9,
                "Shall I send that one?",
                "work-01234567-17-40000000-91000000",
            ),
            own(5, "It's to Ben.", "l-2"),
        ];
        assert_eq!(asked.last_us(&lines, now_us), 70_000_000);
        // With nothing the voice has told of, nobody knows what they heard.
        assert!(to_judge(&asked, &[], "Yes.", now_us).is_none());
    }

    #[tokio::test]
    async fn what_is_none_of_the_words_leaves_it_open() {
        for (says, was) in [
            (vec!["yes"], Reply::Yes),
            (vec!["No", "."], Reply::No),
            (vec!["Change"], Reply::Change),
            (vec!["answer"], Reply::Answer),
            (vec!["other"], Reply::Other),
            (vec![], Reply::Other),
        ] {
            let model = crate::model::Scripted::new(vec![crate::model::Turn::says(&says)]);
            let ask = Ask::line(WHAT_THEY_SAID, "", Vec::new());
            assert_eq!(
                reply(crate::Model::ask(&*model, ask)).await,
                was,
                "{says:?}"
            );
        }
    }
}
