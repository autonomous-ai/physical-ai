//! `status`: what is set up on this robot, read when a person asks about it (contract 0.188): the
//! computer work goes to, the health and crash reports, the settings. A read, as a search is: it
//! changes nothing, so it is no act of the decision and has no outcome. Each part is told by the
//! program that holds it, and one that is away is told as away: the model never guesses it.
//!
//! - `reports`: `pai-cloud`'s kept `reports/state`.
//! - `settings`: the volume (`speaker/volume`, `pai-actions`), the language (`setup/language`,
//!   setup) and whether it looks at people (`consent/state`, `pai-voice`), all kept.
//! - `computer`: asked of `pai-tasks` ([`COMPUTERS`]), which knows the sign-in and each computer.
//!
//! The facts alone go to the model, and it words them.
use pai_bus::service::Writer;
use pai_msgs::{ConsentState, ReportsBy, ReportsState, SetupLanguage, SpeakerVolume};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// The function's name, as the model calls it.
pub const NAME: &str = "status";
/// What it can be asked about.
pub const REPORTS: &str = "reports";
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
/// Computers told at most; how many more there are is told beside them.
const COMPUTERS_TOLD: usize = 3;

/// Why there is nothing to tell.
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
            Harness is signed in, and the computers work can go to. \"reports\": whether you send \
            health and crash reports to Autonomous. \"settings\": your volume, your language, and \
            whether you look at the people here.",
        "parameters": {"type": "object", "properties": {"of": {"type": "string", "enum": OF}},
            "required": ["of"]},
    }})
}

/// Told in place of an answer.
pub fn none(why: &str) -> Value {
    json!({"ok": false, "why": why})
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
/// named in `away`.
pub fn settings(
    volume: Option<&SpeakerVolume>,
    language: Option<&SetupLanguage>,
    consents: Option<&ConsentState>,
) -> Value {
    let mut told = json!({"ok": true});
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
            told["looks_at_people"] =
                json!(consents.seen_activity.allowed || consents.face_expressions.allowed);
        }
        None => away.push("looks_at_people"),
    }
    if away.len() == 3 {
        return none(why::AWAY);
    }
    if !away.is_empty() {
        told["away"] = json!(away);
    }
    told
}

/// `pai-tasks`' targets as the model is told them: whether Harness is signed in, and each computer
/// once, with the agents on it and whether it is online, when that is known. A computer is told by the first of its aliases, never by its own
/// name, which often holds a person's name.
pub fn computer(answer: &Value) -> Value {
    let mut told = json!({"ok": true, "signed_in": match answer["signed_in"].as_str() {
        Some("yes") => "yes",
        Some("no") => "no",
        Some("offline") => "yes, but Harness can't be reached just now",
        _ => "not known yet",
    }});
    let mut computers: Vec<(&str, Vec<&str>, Option<bool>)> = Vec::new();
    // Where each computer is in `computers`, by its own name, or by its alias when it has none.
    let mut at = BTreeMap::new();
    let targets = answer["targets"].as_array().into_iter().flatten();
    for target in targets.filter(|target| target["installed"] != false) {
        let (Some(alias), Some(agent)) = (word(&target["alias"]), word(&target["engine"])) else {
            continue;
        };
        if alias == OWN_TARGET {
            continue;
        }
        let name = target["name"].as_str().map(str::trim);
        let name = name.filter(|name| !name.is_empty()).unwrap_or(alias);
        let known = *at.entry(name).or_insert_with(|| {
            computers.push((alias, Vec::new(), None));
            computers.len() - 1
        });
        let (_, agents, online) = &mut computers[known];
        let others = target["agents"].as_array().into_iter().flatten();
        for agent in [agent].into_iter().chain(others.filter_map(word)) {
            if !agents.contains(&agent) {
                agents.push(agent);
            }
        }
        *online = online.or(match target["status"].as_str() {
            Some("online") => Some(true),
            Some("offline") => Some(false),
            _ => None,
        });
    }
    let more = computers.len().saturating_sub(COMPUTERS_TOLD);
    computers.truncate(COMPUTERS_TOLD);
    told["computers"] = computers
        .into_iter()
        .map(|(computer, agents, online)| {
            let mut told = json!({"computer": computer, "agents": agents});
            if let Some(online) = online {
                told["online"] = json!(online);
            }
            told
        })
        .collect();
    if more > 0 {
        told["more_computers"] = json!(more);
    }
    told
}

/// An alias or an engine as `pai-tasks` has them: one short word.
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
    fn a_setting_nobody_says_is_told_as_away_and_the_rest_still_told() {
        let volume = SpeakerVolume {
            volume: 40,
            muted: false,
        };
        let vietnamese = SetupLanguage {
            language: Some("vi".into()),
        };
        let mut consents = ConsentState::default();
        assert_eq!(
            settings(Some(&volume), Some(&vietnamese), Some(&consents)),
            json!({"ok": true, "volume": 40, "language": "vi", "looks_at_people": false})
        );
        consents.face_expressions = Consent {
            allowed: true,
            ..Consent::default()
        };
        assert_eq!(
            settings(None, Some(&SetupLanguage::default()), Some(&consents)),
            json!({"ok": true, "language": "en", "looks_at_people": true, "away": ["volume"]})
        );
        // Not as the contract has it: not told.
        let odd = SpeakerVolume {
            volume: 0,
            muted: false,
        };
        assert_eq!(settings(Some(&odd), None, None), none(why::AWAY));
    }

    #[test]
    fn a_computer_is_told_once_by_its_alias_and_never_by_its_own_name() {
        let told = computer(&json!({"signed_in": "yes", "targets": [
            {"alias": "office", "engine": "claude", "name": "Sam's MacBook"},
            {"alias": "office-codex", "engine": "codex", "name": "Sam's MacBook"},
            {"alias": "office-devin", "engine": "devin", "name": "Sam's MacBook",
             "installed": false},
            {"alias": "lamp", "engine": "hermes"},
            {"alias": "studio", "engine": "claude", "agents": ["claude", "opencode"],
             "status": "offline"},
            {"alias": "Bad Alias!", "engine": "claude"},
            {"alias": "third", "engine": "claude"},
            {"alias": "fourth", "engine": "claude"},
        ]}));
        assert_eq!(
            told,
            json!({"ok": true, "signed_in": "yes", "more_computers": 1, "computers": [
                {"computer": "office", "agents": ["claude", "codex"]},
                {"computer": "studio", "agents": ["claude", "opencode"], "online": false},
                {"computer": "third", "agents": ["claude"]},
            ]})
        );
        assert!(!told.to_string().contains("Sam"));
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
