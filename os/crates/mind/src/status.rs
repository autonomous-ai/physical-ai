//! `status`: what is set up on this robot, read when a person asks about it (contract 0.188): the
//! computer work goes to, the linked accounts, the health and crash reports, the settings. A read, as a search is: it
//! changes nothing, so it is no act of the decision and has no outcome. Each part is told by the
//! program that holds it, and one that doesn't answer is told as not known ([`told`]): the model
//! never guesses it.
//!
//! - `usage_reports`: `pai-cloud`'s kept `reports/state`.
//! - `settings`: the volume (`speaker/volume`, `pai-actions`), the language and the voice
//!   (`setup/language`, `setup/voice`, setup), whether the camera is open (`gate/senses`, `pai-gate`), and the two yeses about
//!   looking (`consent/state`, `pai-voice`), each as what it allows.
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
            \"settings\": your volume, your language, which voice you speak in, whether your camera is open, and whether \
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

#[cfg(test)]
mod tests {
    use super::*;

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
