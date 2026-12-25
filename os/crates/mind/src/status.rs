//! `status`: what is set up on this robot, read when a person asks about it (contract 0.188): the
//! computer work goes to, the health and crash reports, the settings. A read, as a search is: it
//! changes nothing, so it is no act of the decision and has no outcome. Each part is told by the
//! program that holds it, and one that doesn't answer is told as not known ([`told`]): the model
//! never guesses it.
//!
//! - `usage_reports`: `pai-cloud`'s kept `reports/state`.
//! - `settings`: the volume (`speaker/volume`, `pai-actions`), the language (`setup/language`,
//!   setup), whether the camera is open (`gate/senses`, `pai-gate`), and the two yeses about
//!   looking (`consent/state`, `pai-voice`), each as what it allows.
//! - `computer`: asked of `pai-tasks` ([`COMPUTERS`]), which knows the sign-in and each computer.
//!
//! The facts alone go to the model, and it words them.
use pai_bus::service::Writer;
use pai_msgs::{ConsentState, ReportsBy, ReportsState, SetupLanguage, SpeakerVolume};
use serde_json::{Value, json};
use std::time::Duration;

/// The function's name, as the model calls it.
pub const NAME: &str = "status";
/// What it can be asked about.
pub const REPORTS: &str = "usage_reports";
pub const SETTINGS: &str = "settings";
pub const COMPUTER: &str = "computer";
pub const OF: [&str; 3] = [COMPUTER, REPORTS, SETTINGS];

/// `pai-tasks`' service for the computers, its messages' type stem, and its unit.
pub const COMPUTERS: &str = "tasks/targets";
pub const COMPUTERS_TYPE: &str = "pai_msgs/TasksTargets";
pub const TASKS: Writer = Writer::new("pai-tasks.service", "pai");
/// The computer's whole wait: `pai-tasks` answers from what it holds.
pub const WITHIN: Duration = crate::acts::ASK_LIMIT;

/// The robot's own target, which is no computer.
const OWN_TARGET: &str = "lamp";
/// The first computer's alias, the one made from no name.
const OFFICE: &str = "office";

/// Why there is nothing to tell, as the journal says it ([`told`] words it for the model).
pub mod why {
    /// The call named none of [`super::OF`].
    pub const UNKNOWN: &str = "unknown_ask";
    /// The program that knows isn't there.
    pub const AWAY: &str = "away";
    /// No answer inside [`super::WITHIN`].
    pub const LATE: &str = "late";
    /// It said it couldn't.
    pub const FAILED: &str = "failed";
}

/// The function as the model is given it.
pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": NAME,
        "description": "Read what is set up, when someone asks about it. \"computer\": whether \
            Harness is signed in, the computers and agents work can go to, and which are on. \
            \"usage_reports\": whether you send health and crash reports to Autonomous. \"settings\": your volume, your language, \
            whether your camera is open, and whether you may notice what people do and read their \
            faces.",
        "parameters": {"type": "object", "properties": {"of": {"type": "string", "enum": OF}},
            "required": ["of"]},
    }})
}

/// Told in place of an answer.
pub fn none(why: &str) -> Value {
    json!({"ok": false, "why": why})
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

/// Whether the reports are sent, and who stopped them and when.
pub fn reports(state: Option<&ReportsState>, now_s: u64) -> Value {
    let Some(state) = state else {
        return none(why::AWAY);
    };
    let mut told = json!({"ok": true, "sending": state.share});
    if state.share {
        return told;
    }
    if let Some(by) = state.by {
        told["stopped"] = json!(match by {
            ReportsBy::Voice => "someone asked you to",
            ReportsBy::App => "in the app",
            ReportsBy::Setup => "left off at setup",
        });
    }
    // None from a clock that was not set yet.
    if let Some(since) = state.at_s.and_then(|at| now_s.checked_sub(at)) {
        told["when"] = json!(crate::ago(Duration::from_secs(since)));
    }
    told
}

/// The settings as their programs say them; one that isn't said, or not as the contract has it, is
/// named in `not_known_just_now`. `camera` is whether it is open now: the slide or a mute shuts it.
pub fn settings(
    volume: Option<&SpeakerVolume>,
    language: Option<&SetupLanguage>,
    camera: bool,
    consents: Option<&ConsentState>,
) -> Value {
    let mut told = json!({"ok": true, "camera": if camera { "open" } else { "shut" }});
    let mut away = Vec::new();
    match volume.filter(|volume| volume.check().is_ok()) {
        Some(volume) => told["volume"] = json!(volume.volume),
        None => away.push("volume"),
    }
    match language.filter(|language| language.check().is_ok()) {
        // None kept is English, as the voice takes it.
        Some(language) => told["language"] = json!(language.language.as_deref().unwrap_or("en")),
        None => away.push("language"),
    }
    match consents.filter(|consents| consents.check().is_ok()) {
        Some(consents) => {
            told["may_notice_what_people_do"] = json!(consents.seen_activity.allowed);
            told["may_read_faces"] = json!(consents.face_expressions.allowed);
        }
        None => away.extend(["may_notice_what_people_do", "may_read_faces"]),
    }
    if !away.is_empty() {
        told["not_known_just_now"] = json!(away);
    }
    told
}

/// `pai-tasks`' targets as the model is told them: whether Harness is signed in, and each computer,
/// with the agents on it and whether it is online, when that is known. The first is `office`; the
/// others are numbered after it. Their aliases are made from their names, and neither is told: a
/// computer's name often holds a person's.
pub fn computer(answer: &Value) -> Value {
    let mut told = json!({"ok": true, "signed_in": match answer["signed_in"].as_str() {
        Some("yes") => "yes",
        Some("no") => "no",
        Some("offline") => "yes, but Harness can't be reached just now",
        _ => "not known yet",
    }});
    let targets = answer["targets"].as_array().into_iter().flatten();
    let mut targets: Vec<&Value> = targets
        .filter(|target| target["alias"] != OWN_TARGET)
        .collect();
    targets.sort_by_key(|target| target["alias"] != OFFICE);
    let mut computers = Vec::new();
    for (at, target) in targets.into_iter().enumerate() {
        // Its default agent, unless it isn't installed there, then the others known on it.
        let first = word(&target["engine"]).filter(|_| target["installed"] != false);
        let others = target["agents"].as_array().into_iter().flatten();
        let mut agents: Vec<&str> = Vec::new();
        for agent in first.into_iter().chain(others.filter_map(word)) {
            if !agents.contains(&agent) {
                agents.push(agent);
            }
        }
        let name = if target["alias"] == OFFICE {
            OFFICE.to_owned()
        } else {
            format!("computer {}", at + 1)
        };
        let mut computer = json!({"computer": name, "agents": agents});
        match target["status"].as_str() {
            Some("online") => computer["online"] = json!(true),
            Some("offline") => computer["online"] = json!(false),
            _ => {}
        }
        computers.push(computer);
    }
    told["computers"] = json!(computers);
    told
}

/// An engine as `pai-tasks` has it: one short word.
fn word(value: &Value) -> Option<&str> {
    value.as_str().filter(|word| {
        (1..=64).contains(&word.len())
            && word
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::Consent;

    #[test]
    fn the_reports_are_told_with_who_stopped_them_and_when() {
        let mut state = ReportsState {
            share: true,
            by: Some(ReportsBy::App),
            at_s: Some(1_000),
            ..ReportsState::default()
        };
        assert_eq!(
            reports(Some(&state), 1_120),
            json!({"ok": true, "sending": true})
        );
        state.share = false;
        assert_eq!(
            reports(Some(&state), 1_120),
            json!({"ok": true, "sending": false, "stopped": "in the app", "when": "2 min ago"})
        );
        // A clock that was not set when they were stopped, or isn't now.
        assert_eq!(reports(Some(&state), 10)["when"], Value::Null);
        assert_eq!(reports(None, 1_120), none(why::AWAY));
    }

    #[test]
    fn a_setting_nobody_says_is_told_as_not_known_and_the_rest_still_told() {
        let volume = SpeakerVolume {
            volume: 40,
            muted: false,
        };
        let vietnamese = SetupLanguage {
            language: Some("vi".into()),
        };
        let mut consents = ConsentState::default();
        assert_eq!(
            settings(Some(&volume), Some(&vietnamese), true, Some(&consents)),
            json!({"ok": true, "volume": 40, "language": "vi", "camera": "open",
                "may_notice_what_people_do": false, "may_read_faces": false})
        );
        consents.face_expressions = Consent {
            allowed: true,
            ..Consent::default()
        };
        // The yes stands with the slide shut, and both are told.
        assert_eq!(
            settings(
                None,
                Some(&SetupLanguage::default()),
                false,
                Some(&consents)
            ),
            json!({"ok": true, "language": "en", "camera": "shut",
                "may_notice_what_people_do": false, "may_read_faces": true, "not_known_just_now": ["volume"]})
        );
        // Not as the contract has it: not told.
        let odd = SpeakerVolume {
            volume: 0,
            muted: false,
        };
        assert_eq!(
            settings(Some(&odd), None, true, None),
            json!({"ok": true, "camera": "open", "not_known_just_now": ["volume", "language",
                "may_notice_what_people_do", "may_read_faces"]})
        );
    }

    #[test]
    fn each_computer_is_told_and_never_by_its_name_or_what_is_made_of_it() {
        let told = computer(&json!({"signed_in": "yes", "targets": [
            {"alias": "lamp", "engine": "hermes"},
            {"alias": "macbook-air", "engine": "claude", "name": "MacBook Air",
             "status": "offline"},
            {"alias": "macbook-air-2", "engine": "claude", "name": "MacBook Air",
             "agents": ["claude", "opencode"], "status": "online"},
            {"alias": "office", "engine": "codex", "name": "Studio"},
            {"alias": "sam-s-macbook", "engine": "codex", "name": "Sam's MacBook",
             "installed": false, "agents": ["claude"]},
        ]}));
        // Two with one name are two computers.
        assert_eq!(
            told,
            json!({"ok": true, "signed_in": "yes", "computers": [
                {"computer": "office", "agents": ["codex"]},
                {"computer": "computer 2", "agents": ["claude"], "online": false},
                {"computer": "computer 3", "agents": ["claude", "opencode"], "online": true},
                {"computer": "computer 4", "agents": ["claude"]},
            ]})
        );
        let told = told.to_string().to_lowercase();
        for name in ["sam", "macbook", "studio"] {
            assert!(!told.contains(name), "{name}");
        }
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

    #[test]
    fn no_sign_in_and_no_computer_are_told_as_they_are() {
        assert_eq!(
            computer(
                &json!({"signed_in": "no", "targets": [{"alias": "lamp", "engine": "hermes"}]})
            ),
            json!({"ok": true, "signed_in": "no", "computers": []})
        );
        assert_eq!(computer(&json!({}))["signed_in"], "not known yet");
    }
}
