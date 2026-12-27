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

/// The way to the person that an agent on a computer has: a prompt on its screen is seen by nobody at the lamp.
const ASK_AT_THE_END: &str = " If you can't go on without a decision or a yes from the person, end your turn \
with that question. They hear it at the lamp, and their answer is your next message.";

impl Occasion {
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

    /// `answered`: an answer to the last word of its turn reaches this agent.
    pub(crate) fn prompt(&self, words: &str, related: &[String], answered: bool) -> String {
        let zone = LocalTime::zone("system").ok();
        let mut text = self.at(words, related, zone.as_ref(), crate::runtime::unix_ms());
        // Whoever hears no answer hears no question either.
        if answered
            && self.origin == Origin::Person
            && self.context.then != Some(TaskAnswer::Silent)
        {
            text.push_str(ASK_AT_THE_END);
        }
        text
    }

    fn at(&self, words: &str, related: &[String], zone: Option<&LocalTime>, ms: u64) -> String {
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

    /// An agent is told the way to the person where there is one.
    #[test]
    fn an_agent_that_can_be_answered_knows_how_to_ask() {
        let request = |cause: Option<&str>, then: &str| -> TasksRequest {
            serde_json::from_value(json!({"id":"ask-1","at_us":1,"from":"talk","cause":cause,
                "words":"Delete my old invoices","then":then}))
            .unwrap()
        };
        for (cause, then, answered, told) in [
            (Some("l-1"), "summary", true, true),
            (Some("l-1"), "verbatim", true, true),
            (Some("l-1"), "summary", false, false),
            (Some("l-1"), "silent", true, false),
            (None, "summary", true, false),
        ] {
            let request = request(cause, then);
            let text = Occasion::new(&request, false).prompt(&request.words, &[], answered);
            assert_eq!(text.ends_with(ASK_AT_THE_END), told, "{text}");
        }
    }

    #[test]
    fn a_reading_is_the_work_itself() {
        let request: TasksRequest = serde_json::from_value(json!({
            "id":"ask-1","at_us":1,"from":"talk","cause":"l-1",
            "words":"Write a short poem about a sock.","then":"verbatim"
        }))
        .unwrap();
        let text = Occasion::new(&request, false).at(&request.words, &[], None, 0);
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
            let text = Occasion::new(&request, scheduled).at(&request.words, &[], None, 0);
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
