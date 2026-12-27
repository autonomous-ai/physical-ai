//! What is set up on the robot, as its `status` tool tells it (contract 0.188): the talk's and an
//! agent's alike. The programs that hold each part are asked by whoever tells it; here is what is
//! made of their answers. One that doesn't answer is told as not known, never guessed.
use crate::{
    ActLibrary, ConsentState, ReportsBy, ReportsState, ServicesLinkedReply, SetupLanguage,
    SetupVoice, SpeakerVolume,
};
use pai_bus::service::Writer;
use serde_json::{Value, json};
use std::time::Duration;

/// What it can be asked about.
pub const REPORTS: &str = "usage_reports";
pub const SETTINGS: &str = "settings";
pub const COMPUTER: &str = "computer";
pub const ACCOUNTS: &str = "accounts";
pub const OF: [&str; 4] = [ACCOUNTS, COMPUTER, REPORTS, SETTINGS];
/// And by an agent, which isn't told them by themselves: the acts of the library (contract 0.345).
pub const MOVES: &str = "moves";

/// The moves an agent can make: its height, and each act of `library`'s. By their names alone: what one shows can
/// hold what a person said, and stays with the minds.
pub fn moves(library: &ActLibrary) -> Value {
    let height = ["stand", "lower", "sit"].into_iter();
    let names: Vec<&str> = height.chain(library.moves()).collect();
    json!({"ok": true, "moves": names})
}

/// `pai-tasks`' service for the computers, its messages' type stem, and its unit.
pub const COMPUTERS: &str = "tasks/targets";
pub const COMPUTERS_TYPE: &str = "pai_msgs/TasksTargets";
pub const TASKS: Writer = Writer::new("pai-tasks.service", "pai");
/// Why there is nothing to tell, as a short code.
pub mod why {
    /// The call named none of [`super::OF`].
    pub const UNKNOWN: &str = "unknown_ask";
    /// The program that knows isn't there.
    pub const AWAY: &str = "away";
    /// No answer inside [`super::WITHIN`].
    pub const LATE: &str = "late";
    /// It said it couldn't.
    pub const FAILED: &str = "failed";
    /// The accounts are for their owner, and nobody can tell that this is them.
    pub const NOT_THEIRS: &str =
        "for their owner alone, and you can't tell that it is them who asks";
}

/// How long ago, in words, as a model is told it.
pub fn ago(since: Duration) -> String {
    match since.as_secs() {
        s @ 0..60 => format!("{s} s ago"),
        s @ 60..3_600 => format!("{} min ago", s / 60),
        s => format!("{} h ago", s / 3_600),
    }
}

/// Told in place of an answer.
pub fn none(why: &str) -> Value {
    json!({"ok": false, "why": why})
}

/// The linked accounts by name, which have to be linked again, and where nothing can be read or written.
pub fn accounts(answer: Value) -> Value {
    let Ok(answer) = serde_json::from_value::<ServicesLinkedReply>(answer) else {
        return none(why::FAILED);
    };
    let (ended, linked): (Vec<_>, Vec<_>) = answer.linked.into_iter().partition(|one| one.ended);
    let names = |of: Vec<crate::LinkedAccount>| -> Vec<String> {
        of.into_iter().map(|one| one.name).collect()
    };
    let which = |cant: fn(&crate::LinkedAccount) -> bool| {
        names(linked.iter().filter(|one| cant(one)).cloned().collect())
    };
    let (no_read, no_write) = (which(|one| one.cant_read), which(|one| one.cant_write));
    let mut told = json!({"ok": true, "linked": names(linked)});
    for (of, cant) in [("you_cant_read", no_read), ("you_cant_write", no_write)] {
        if !cant.is_empty() {
            told[of] = json!(cant);
        }
    }
    if !ended.is_empty() {
        told["have_to_be_linked_again"] = json!(names(ended));
    }
    told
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
        told["when"] = json!(ago(Duration::from_secs(since)));
    }
    told
}

/// The settings as their programs say them; one that isn't said, or not as the contract has it, is
/// named in `not_known_just_now`. `camera` is whether it is open now: the slide or a mute shuts it.
pub fn settings(
    volume: Option<&SpeakerVolume>,
    language: Option<&SetupLanguage>,
    voice: Option<&SetupVoice>,
    camera: impl Into<Option<bool>>,
    consents: Option<&ConsentState>,
) -> Value {
    let mut told = json!({"ok": true});
    let mut away = Vec::new();
    if let Some(open) = camera.into() {
        told["camera"] = json!(if open { "open" } else { "shut" });
    } else {
        away.push("camera");
    }
    match volume.filter(|volume| volume.check().is_ok()) {
        Some(volume) => told["volume"] = json!(volume.volume),
        None => away.push("volume"),
    }
    match language.filter(|language| language.check().is_ok()) {
        // None kept is English, as the voice takes it.
        Some(language) => told["language"] = json!(language.language.as_deref().unwrap_or("en")),
        None => away.push("language"),
    }
    match voice.filter(|voice| voice.check().is_ok()) {
        Some(voice) => {
            if let Some(speed) = &voice.speed {
                told[crate::SPEECH_SPEED] = json!(speed);
            }
            told["voice"] = json!(match (&voice.voice, &voice.own) {
                (Some(name), None) => name.clone(),
                (Some(name), Some(own)) => format!("{name}, their own voice from {own}"),
                (None, own) => format!("their own voice from {}", own.as_deref().unwrap_or("")),
            });
        }
        None => away.push("voice"),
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
/// with the agents on it and whether it is online, when that is known, by the names
/// [`crate::computers`] gives them, and where new work goes.
pub fn computer(answer: &Value) -> Value {
    let mut told = json!({"ok": true, "signed_in": match answer["signed_in"].as_str() {
        Some("yes") => "yes",
        Some("no") => "no",
        Some("offline") => "yes, but Harness can't be reached just now",
        _ => "not known yet",
    }});
    let computers: Vec<Value> = crate::computers(answer)
        .into_iter()
        .map(|computer| {
            let mut told = json!({"computer": computer.name, "agents": computer.agents});
            if let Some(online) = computer.online {
                told["online"] = json!(online);
            }
            told
        })
        .collect();
    told["computers"] = json!(computers);
    told["work_goes_to"] =
        json!(crate::work_goes_to(answer).unwrap_or_else(|| "a computer that is gone".to_owned()));
    told
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Consent;

    #[test]
    fn the_accounts_are_told_by_name_and_which_have_ended() {
        let answer = json!({"linked": [{"name": "Gmail"}, {"name": "Notion", "ended": true}]});
        assert_eq!(
            accounts(answer),
            json!({"ok": true, "linked": ["Gmail"], "have_to_be_linked_again": ["Notion"]})
        );
        assert_eq!(
            accounts(json!({"linked": [{"name": "Gmail", "cant_read": true}]})),
            json!({"ok": true, "linked": ["Gmail"], "you_cant_read": ["Gmail"]})
        );
        assert_eq!(
            accounts(json!({"linked": []})),
            json!({"ok": true, "linked": []})
        );
        assert_eq!(accounts(json!({})), none(why::FAILED));
    }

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
            at_floor: false,
            volume: 40,
            muted: false,
        };
        let vietnamese = SetupLanguage {
            language: Some("vi".into()),
        };
        let voice = |voice: Option<&str>, own: Option<&str>| SetupVoice {
            speed: None,
            voice: voice.map(str::to_owned),
            own: own.map(str::to_owned),
        };
        let ngan = voice(Some("Ngan"), None);
        let mut consents = ConsentState::default();
        assert_eq!(
            settings(
                Some(&volume),
                Some(&vietnamese),
                Some(&ngan),
                true,
                Some(&consents)
            ),
            json!({"ok": true, "volume": 40, "language": "vi", "voice": "Ngan", "camera": "open",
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
                Some(&voice(None, Some("HeyGen"))),
                false,
                Some(&consents)
            ),
            json!({"ok": true, "language": "en", "voice": "their own voice from HeyGen", "camera": "shut",
                "may_notice_what_people_do": false, "may_read_faces": true, "not_known_just_now": ["volume"]})
        );
        // Not as the contract has it: not told.
        let odd = SpeakerVolume {
            at_floor: false,
            volume: 0,
            muted: false,
        };
        assert_eq!(
            settings(Some(&odd), None, None, true, None),
            json!({"ok": true, "camera": "open", "not_known_just_now": ["volume", "language", "voice",
                "may_notice_what_people_do", "may_read_faces"]})
        );
    }

    #[test]
    fn an_absent_camera_report_is_not_a_shut_camera() {
        let out = settings(None, None, None, None, None);
        assert!(out.get("camera").is_none());
        assert_eq!(out["not_known_just_now"][0], "camera");
    }

    #[test]
    fn each_computer_is_told_by_the_name_its_owner_gave_it() {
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
                {"computer": "Studio", "agents": ["codex"]},
                {"computer": "MacBook Air", "agents": ["claude"], "online": false},
                {"computer": "MacBook Air 2", "agents": ["claude", "opencode"], "online": true},
                {"computer": "Sam's MacBook", "agents": ["claude"]},
            ], "work_goes_to": "robot"})
        );
    }

    #[test]
    fn no_sign_in_and_no_computer_are_told_as_they_are() {
        assert_eq!(
            computer(
                &json!({"signed_in": "no", "targets": [{"alias": "lamp", "engine": "hermes"}]})
            ),
            json!({"ok": true, "signed_in": "no", "computers": [], "work_goes_to": "robot"})
        );
        assert_eq!(computer(&json!({}))["signed_in"], "not known yet");
    }
}
