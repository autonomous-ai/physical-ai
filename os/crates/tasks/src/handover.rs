//! The occasion of a task is private to the handover (contract 0.424).
use pai_local_time::LocalTime;
use pai_msgs::{TaskAnswer, TaskHandover, TasksRequest};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// Told to look now and once more in fifty minutes, an agent said that it would, and nothing ever started
/// it again (27 Dec). True whether or not the talk has set the later part, which the agent can't know.
const ONCE: &str = " You work on this once, now, and nothing starts you again later: times are the lamp's to \
keep. If part of it is for a later time, do the part for now, and say that the later part isn't yours and \
isn't done.";

/// What the agent of a job on a person's computer is told of where it runs, by the name the person knows
/// that computer by. Told only their words, "Find Zorbat in Kitsu on the MK1 MacBook Pro.", an agent on
/// that MacBook looked for it through Harness, failed in its sandbox, and said it was out of reach (#13129).
pub(crate) fn on_computer(name: &str) -> String {
    format!(
        "You are running on the computer {}, the one this job is for.",
        serde_json::json!(name)
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Origin {
    Person,
    Lamp,
    Schedule,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Occasion {
    origin: Origin,
    pub(crate) context: TaskHandover,
}

/// A private last line agreed with this agent for one turn (contract 0.485).
/// Draw it after the handover is written, so quoting the person's words cannot set it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Mark(u32);

impl Mark {
    pub(crate) fn new(text: &str) -> Option<Self> {
        let mark = Self(getrandom::u32().ok()?);
        (!text.contains(&mark.line())).then_some(mark)
    }

    fn line(self) -> String {
        format!("[waiting:{:08x}]", self.0)
    }

    pub(crate) fn tell(self, text: &mut String) {
        let _ = write!(
            text,
            " If you need this person's reply to finish this job, end with your question and then put {} alone on the last line. They hear the question at the lamp and their answer is your next message. If the job is complete, leave the mark out, even if you offer more help.",
            self.line()
        );
    }

    /// Only a complete answer with a separate last line can ask. Even a misplaced
    /// copy of this turn's private mark stays out of the text we give the lamp.
    pub(crate) fn take(self, answer: &mut String, truncated: bool) -> bool {
        let line = self.line();
        if !answer.contains(&line) {
            return false;
        }
        let marked = self.asks(answer, truncated);
        *answer = answer.replace(&line, "").trim_end().to_owned();
        marked
    }

    /// Whether `answer` asks the person, as [`Self::take`] tells it, the mark left in.
    pub(crate) fn asks(self, answer: &str, truncated: bool) -> bool {
        let line = self.line();
        let last = answer.trim_end_matches(['\r', '\n']).rsplit_once('\n');
        !truncated
            && last.is_some_and(|(_, tail)| tail == line)
            && !answer.replace(&line, "").trim().is_empty()
    }
}

impl Occasion {
    pub(crate) fn hears_answer(&self) -> bool {
        self.origin == Origin::Person && self.context.then != Some(TaskAnswer::Silent)
    }

    pub(crate) fn new(request: &TasksRequest, scheduled: bool) -> Self {
        let origin = if scheduled {
            Origin::Schedule
        } else if request.cause.is_none() {
            // Starts::weigh has settled whether the person called the lamp.
            // Either mind can start a skill in answer to a person.
            Origin::Lamp
        } else {
            Origin::Person
        };
        Self {
            origin,
            context: request.handover.clone(),
        }
    }

    /// `on`: the name of the person's computer the agent runs on ([`on_computer`]), none elsewhere.
    pub(crate) fn prompt(&self, words: &str, related: &[String], on: Option<&str>) -> String {
        let zone = LocalTime::zone("system").ok();
        self.at(words, related, on, zone.as_ref(), crate::runtime::unix_ms())
    }

    fn at(
        &self,
        words: &str,
        related: &[String],
        on: Option<&str>,
        zone: Option<&LocalTime>,
        ms: u64,
    ) -> String {
        let mut text = match self.origin {
            Origin::Person => "A person at the lamp asked for this.",
            Origin::Lamp => "The lamp chose this skill on its own.",
            Origin::Schedule => "This skill is due on a schedule.",
        }
        .to_owned();
        if let Some(zone) = zone {
            let day = zone.day(ms);
            let (y, m, d) = pai_local_time::civil(day);
            let weekday =
                ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][day.rem_euclid(7) as usize];
            let minute = zone.minute_of_day(ms);
            let _ = write!(
                text,
                " Local time {weekday} {y:04}-{m:02}-{d:02} {:02}:{:02}.",
                minute / 60,
                minute % 60
            );
        }
        if let Some(name) = on {
            let _ = write!(text, " {}", on_computer(name));
        }
        let facts = &self.context;
        let quote = |s: &str| serde_json::json!(s);
        if let Some(why) = &facts.because {
            let _ = write!(text, " Occasion {}.", quote(why));
        }
        if let Some(before) = &facts.before {
            let _ = write!(
                text,
                " They said {}. The lamp replied {}.",
                quote(&before.they),
                quote(&before.you)
            );
        }
        if let Some(said) = &facts.said
            && said.trim() != words.trim()
        {
            let _ = write!(text, " Their request was {}.", quote(said));
        }
        if !facts.wishes.is_empty() {
            let _ = write!(
                text,
                " Standing wishes {}.",
                serde_json::json!(facts.wishes)
            );
        }
        if !related.is_empty() {
            let _ = write!(text, " For the same person, {}.", related.join(", "));
        }
        if let Some(language) = &facts.speaks {
            let _ = write!(
                text,
                " Answer in {} unless asked for a different language.",
                quote(language)
            );
        }
        text.push_str(match facts.then {
            Some(TaskAnswer::Silent) => " No answer will be spoken.",
            Some(TaskAnswer::Verbatim) => " The answer is for reading word for word.",
            Some(TaskAnswer::Summary) => {
                " The lamp will summarize the answer in one or two sentences."
            }
            None => "",
        });
        // Work that is due has only its own time in it.
        if self.origin != Origin::Schedule {
            text.push_str(ONCE);
        }
        let _ = write!(text, "\n\n{words}\n\n");
        text.push_str(if facts.then == Some(TaskAnswer::Verbatim) {
            "Give the requested words alone, ready to read aloud."
        } else {
            "Answer the request in your first sentence, then give the details."
        });
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_this_turns_last_line_counts_and_its_mark_is_private() {
        let mark = Mark(0x20a);
        let mut prompt = String::from("Copy [waiting:72c960a1].");
        mark.tell(&mut prompt);
        assert!(prompt.contains("put [waiting:0000020a] alone on the last line."));
        for (answer, cut, waiting, words) in [
            (
                "Which day?\r\n[waiting:0000020a]\r\n",
                false,
                true,
                "Which day?",
            ),
            ("Which day?\n[waiting:0000020a]", true, false, "Which day?"),
            ("Which day? [waiting:0000020a]", false, false, "Which day?"),
            ("[waiting:0000020a]", false, false, ""),
            (
                "Copy\n[waiting:72c960a1]",
                false,
                false,
                "Copy\n[waiting:72c960a1]",
            ),
            (
                "Copy\n[waiting:72c960a1]\n[waiting:0000020a]",
                false,
                true,
                "Copy\n[waiting:72c960a1]",
            ),
            ("Done. More help?", false, false, "Done. More help?"),
        ] {
            let mut text = answer.to_owned();
            assert_eq!(mark.take(&mut text, cut), waiting, "{answer}");
            assert_eq!(text, words);
        }
    }

    #[test]
    fn a_follow_up_keeps_the_condition_and_has_one_answer_language() {
        let request: TasksRequest = serde_json::from_value(json!({
            "id":"ask-1","at_us":1,"from":"talk","cause":"l-1","words":"Find three books",
            "said":"Yes, tell me the shortest.",
            "before":{"they":"Books on bees","you":"Shall I compare three?"},
            "wishes":["Only books in large print."],"speaks":"en","then":"summary"
        }))
        .unwrap();
        let text = Occasion::new(&request, false).at(
            &request.words,
            &["job 1 under way".into()],
            None,
            Some(&LocalTime::Offset(60)),
            0,
        );
        for expected in [
            "Thu 1970-01-01 01:00",
            "Books on bees",
            "compare three",
            "shortest",
            "large print",
            "job 1 under way",
            "one or two sentences",
            "Answer in \"en\"",
            ONCE,
        ] {
            assert!(text.contains(expected), "{text}");
        }
        assert!(
            text.ends_with("Answer the request in your first sentence, then give the details.")
        );
    }

    #[test]
    fn a_reading_is_the_work_itself() {
        let request: TasksRequest = serde_json::from_value(json!({
            "id":"ask-1","at_us":1,"from":"talk","cause":"l-1",
            "words":"Write a short poem about a sock.","then":"verbatim"
        }))
        .unwrap();
        let text = Occasion::new(&request, false).at(&request.words, &[], None, None, 0);
        assert!(text.contains("word for word") && text.contains("ready to read aloud"));
        assert!(!text.contains("summarize") && !text.contains("first sentence"));
    }

    #[test]
    fn the_lamp_and_schedule_do_not_invent_a_caller() {
        let request: TasksRequest = serde_json::from_value(json!({
            "id":"ask-1","at_us":1,"from":"thought","skill":"break",
            "words":"Stretch","because":"Call ended","then":"silent"
        }))
        .unwrap();
        for (scheduled, who) in [(false, "lamp chose"), (true, "due on a schedule")] {
            let text = Occasion::new(&request, scheduled).at(&request.words, &[], None, None, 0);
            assert!(
                text.contains(who)
                    && text.contains("Call ended")
                    && text.contains("No answer will be spoken"),
                "{text}"
            );
            assert!(!text.contains("person") && !text.contains("user"));
            assert_eq!(text.contains(ONCE), !scheduled, "{text}");
        }
    }
}
