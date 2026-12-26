//! `status`: what is set up on this robot, read when a person asks about it (contract 0.188): the
//! computer work goes to, the linked accounts, the health and crash reports, the settings. A read, as a search is: it
//! changes nothing, so it is no act of the decision and has no outcome. Each part is told by the
//! program that holds it, and one that doesn't answer is told as not known ([`told`]): the model
//! never guesses it.
//!
//! - `usage_reports`: `pai-cloud`'s kept `reports/state`.
//! - `settings`: the volume (`speaker/volume`, `pai-actions`), the language and the voice
//!   (`setup/language`, `setup/voice`, setup), whether the camera is open (`gate/senses`, `pai-gate`), and the two yeses about
//!   looking (`consent/state`, `pai-voice`), each as what it allows. And what it runs on ([`runs_on`]):
//!   the model that answers this talk, which the mind knows itself, and the agent its longer work goes
//!   to on the robot (`tasks/engines`, `pai-tasks`).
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
/// The computer's whole wait: `pai-tasks` answers from what it holds.
pub const WITHIN: Duration = crate::acts::ASK_LIMIT;

/// The function as the model is given it.
pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": NAME,
        "description": "Read what is set up, when someone asks about it. \"accounts\": which of their \
            accounts are linked to you, as mail, calendar or notes; they link one in the app. \"computer\": whether \
            Harness is signed in, the computers and agents work can go to, which are on, and where \
            new work goes now. \
            \"usage_reports\": whether you send health and crash reports to Autonomous. \
            \"settings\": your volume, your language, which voice you speak in, which language model and which agent you \
            run on, whether your camera is open, and whether \
            you may notice what people do and read their faces.",
        "parameters": {"type": "object", "properties": {"of": {"type": "string", "enum": OF}},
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

/// `settings` with what this robot runs on beside them: the `model` that would answer now, whether it
/// is a person's own `by_their_key`, and the robot's own `agent`. One nobody can name joins
/// `not_known_just_now`: the model named a wrong one with nothing to go by (#8729).
pub fn runs_on(
    mut settings: Value,
    model: &str,
    by_their_key: bool,
    agent: Option<String>,
) -> Value {
    if settings["ok"] != true {
        return settings;
    }
    let model = (!model.is_empty()).then(|| match by_their_key {
        true => format!("{model}, with their own key"),
        false => model.to_owned(),
    });
    let mut away = Vec::new();
    for (what, name) in [("language_model", model), ("agent_on_you", agent)] {
        match name {
            Some(name) => settings[what] = json!(name),
            None => away.push(json!(what)),
        }
    }
    if !away.is_empty() {
        let others = settings["not_known_just_now"].as_array();
        away.splice(0..0, others.cloned().unwrap_or_default());
        settings["not_known_just_now"] = json!(away);
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_it_runs_on_is_named_or_told_as_not_known() {
        let settings = || json!({"ok": true, "volume": 40});
        assert_eq!(
            runs_on(settings(), "deepseek-flash", false, Some("hermes".into())),
            json!({"ok": true, "volume": 40, "language_model": "deepseek-flash", "agent_on_you": "hermes"})
        );
        let theirs = runs_on(settings(), "gpt-5-mini", true, None);
        assert_eq!(theirs["language_model"], "gpt-5-mini, with their own key");
        assert_eq!(theirs["not_known_just_now"], json!(["agent_on_you"]));
        let mut quiet = settings();
        quiet["not_known_just_now"] = json!(["voice"]);
        assert_eq!(
            runs_on(quiet, "", false, None)["not_known_just_now"],
            json!(["voice", "language_model", "agent_on_you"])
        );
        assert_eq!(runs_on(none(why::AWAY), "m", false, None), none(why::AWAY));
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
