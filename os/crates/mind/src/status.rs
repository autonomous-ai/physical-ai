//! `status`: what is set up on this robot, read when a person asks about it (contract 0.188): the
//! computer work goes to, the linked accounts, the health and crash reports, the settings. A read, as a search is: it
//! changes nothing, so it is no act of the decision and has no outcome. Each part is told by the
//! program that holds it, and one that doesn't answer is told as not known ([`told`]): the model
//! never guesses it.
//!
//! - `usage_reports`: `pai-cloud`'s kept `reports/state`.
//! - `settings`: the volume (`speaker/volume`, `pai-voice`), the language and the voice
//!   (`setup/language`, `setup/voice`, setup), whether the camera is open (`gate/senses`, `pai-gate`), and the two yeses about
//!   looking (`consent/state`, `pai-voice`), each as what it allows.
//! - `yourself` ([`runs_on`]): the model that answers this talk, which the mind knows itself, and the
//!   agent its longer work goes to on the robot (`tasks/engines`, `pai-tasks`), and how long ago its first talk with
//!   anybody was (`setup/meeting`, `pai-setup`). Who asks what it is
//!   doesn't ask for a setting: named among them, it looked for 11 of 22 (26 Dec).
//! - `accounts`: asked of `pai-services` (`services/linked`), which keeps the links and says no when
//!   nobody can tell that it is their owner who asks. For a person's line alone.
//! - `computer`: asked of `pai-tasks` ([`COMPUTERS`]), which knows the sign-in and each computer.
//!
//! The facts alone go to the model, and it words them.
pub use pai_msgs::status::*;
use serde_json::{Value, json};
use std::time::Duration;

/// The function's name, as the model calls it.
pub const NAME: &str = "status";
/// What it runs on itself, which the mind alone can tell: beside [`OF`].
pub const YOURSELF: &str = "yourself";
/// Read by the talk alone on a speaker's own line.
pub const VISITS: &str = "visit_sharing";
pub const PRIVATE: &str = "Only the person asking can hear their own permission, when you know who is speaking and they are alone.";
/// The computer's whole wait: `pai-tasks` answers from what it holds.
pub const WITHIN: Duration = crate::acts::ASK_LIMIT;

/// The function as the model is given it.
pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": NAME,
        "description": "Read what is set up, and what you run on yourself, when someone asks about it. \"accounts\": which of their \
            accounts are linked to you, as mail, calendar or notes; they link one in the app. \"computer\": whether \
            Harness is signed in, the computers and agents work can go to, which are on, and where \
            new work goes now. \
            \"usage_reports\": whether you send health and crash reports to Autonomous. \
            \"settings\": your volume, your language, speaking pace, which voice you speak in, whether your camera is open, and whether \
            you may notice what people do and read their faces. \
            \"visit_sharing\": whether the person asking lets you tell others they came by. Their own permission, read in private. \
            \"yourself\": which language model you think with, which agent (Hermes, OpenClaw) does your longer jobs, and \
            when you first talked with anybody, so how long you have been here.",
        "parameters": {"type": "object", "properties": {"of": {"type": "string",
                "enum": ([&OF[..], &[YOURSELF, VISITS]].concat())}},
            "required": ["of"]},
    }})
}

/// What the model is told in place of a part nobody answered for. It read the code `away` as
/// itself being away, or as something not allowed, and said so.
const NOT_KNOWN: &str = "not known just now: the part of you that knows doesn't answer";

/// `answer` as the model is told it: no answer in words, whichever way it failed to come.
pub fn told(mut answer: Value) -> Value {
    if matches!(
        answer["why"].as_str(),
        Some(why::AWAY | why::LATE | why::FAILED)
    ) {
        answer["why"] = json!(NOT_KNOWN);
    }
    answer
}

/// `yourself`: the `model` that would answer now, whether it is a person's own `by_their_key`, the robot's own `agent`,
/// and how long ago its first `talk` with anybody was, in words. One nobody can name is in `not_known_just_now`: the model named a wrong one with
/// nothing to go by (#8729).
pub fn runs_on(
    model: &str,
    by_their_key: bool,
    agent: Option<String>,
    talk: Option<String>,
) -> Value {
    let model = (!model.is_empty()).then(|| match by_their_key {
        true => format!("{model}, with their own key"),
        false => model.to_owned(),
    });
    let (mut told, mut away) = (json!({"ok": true}), Vec::new());
    for (what, name) in [
        ("language_model", model),
        (AGENT, agent),
        (FIRST_TALK, talk),
    ] {
        match name {
            Some(name) => told[what] = json!(name),
            None => away.push(what),
        }
    }
    if !away.is_empty() {
        told["not_known_just_now"] = json!(away);
    }
    told
}

/// `computer` with the robot's own agent beside it: that is who has the work when it goes to `robot`.
pub fn with_agent(mut computer: Value, agent: Option<String>) -> Value {
    if computer["ok"] == true
        && let Some(agent) = agent
    {
        computer[AGENT] = json!(agent);
    }
    computer
}

/// The robot's own agent, as the model is told it.
const AGENT: &str = "agent_on_you";
/// Since when people talk with it.
const FIRST_TALK: &str = "first_talk_with_anybody";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_it_runs_on_is_named_or_told_as_not_known() {
        assert_eq!(
            runs_on(
                "deepseek-flash",
                false,
                Some("hermes".into()),
                Some("9 days ago".into())
            ),
            json!({"ok": true, "language_model": "deepseek-flash", "agent_on_you": "hermes",
                "first_talk_with_anybody": "9 days ago"})
        );
        assert_eq!(
            runs_on("gpt-5-mini", true, None, None),
            json!({"ok": true, "language_model": "gpt-5-mini, with their own key",
                "not_known_just_now": ["agent_on_you", "first_talk_with_anybody"]})
        );
        assert_eq!(
            runs_on("", false, None, None)["not_known_just_now"],
            json!(["language_model", "agent_on_you", "first_talk_with_anybody"])
        );
        let computer = || json!({"ok": true, "work_goes_to": "robot"});
        assert_eq!(
            with_agent(computer(), Some("hermes".into())),
            json!({"ok": true, "work_goes_to": "robot", "agent_on_you": "hermes"})
        );
        assert_eq!(with_agent(computer(), None), computer());
        assert_eq!(
            with_agent(none(why::AWAY), Some("hermes".into())),
            none(why::AWAY)
        );
    }
    /// The journal's codes never reach the model: it took `away` for itself.
    #[test]
    fn no_answer_is_told_in_words_and_every_other_answer_as_it_is() {
        for why in [why::AWAY, why::LATE, why::FAILED] {
            assert_eq!(told(none(why)), json!({"ok": false, "why": NOT_KNOWN}));
        }
        for answer in [none(why::UNKNOWN), json!({"ok": true, "sending": true})] {
            assert_eq!(told(answer.clone()), answer);
        }
    }
}
