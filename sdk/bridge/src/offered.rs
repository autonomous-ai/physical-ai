//! Which of the lamp's topics a program is offered: those on [`OFFERED`]. A new topic of the lamp's is
//! offered once it is on the list. A program that asks for another is told so in a sentence
//! ([`why_not`]); a program's own topics need no list.
use crate::channels::{CLIENT_TYPE, UNDECLARED, never_offered};

/// The lamp's topics that programs are offered, in order.
pub const OFFERED: [&str; 228] = [
    "account/state",
    "act/ask/reply",
    "act/ask/request",
    "act/now",
    "act/progress",
    "act/turns",
    "actions/coverage",
    "actions/done",
    "addon/ask",
    "addon/decision",
    "addon/proposal",
    "air/state",
    "apps/call",
    "apps/called",
    "apps/context",
    "apps/help",
    "apps/installed",
    "apps/remember",
    "apps/remembered",
    "apps/said",
    "apps/took",
    "apps/tools",
    "apps/trigger",
    "apps/triggers",
    "attachments/arrived",
    "attention/addressed",
    "board/heat",
    "board/state",
    "body/early",
    "body/gaze_command",
    "body/gesture",
    "body/hand",
    "body/joint_states",
    "body/lease",
    "body/limits",
    "body/mood_command",
    "body/motors",
    "body/move/reply",
    "body/move/request",
    "body/now",
    "body/posture",
    "body/request",
    "body/stand_asked",
    "body/unplug_cancel",
    "body/unplug_request",
    "body/unplug_state",
    "brain/calls",
    "brain/config",
    "brain/cut",
    "brain/reply",
    "brain/run",
    "brain/turn",
    "camera/decoded",
    "camera/image",
    "camera/jpeg",
    "camera/ring/reply",
    "camera/ring/request",
    "character/energy",
    "chat/in",
    "chat/out",
    "clock/local",
    "cloud/model_calls",
    "consent/state",
    "controls/gesture",
    "controls/pet",
    "controls/state",
    "controls/touch",
    "controls/touch_state",
    "devices/answer",
    "devices/ask",
    "devices/event",
    "diagnostics",
    "ears/classes",
    "ears/level",
    "ears/sudden",
    "expression/body",
    "expression/light",
    "expression/rest_request",
    "expression/rest_state",
    "expression/sleep_claim",
    "expression/state",
    "expression/unplug_state",
    "eyes/light",
    "eyes/near",
    "gate/ask_stop/reply",
    "gate/ask_stop/request",
    "gate/hold",
    "gate/mute/reply",
    "gate/mute/request",
    "gate/muted",
    "gate/senses",
    "goals/set",
    "goals/state",
    "hear2/turn",
    "hearing/turn",
    "humans/bodies/tracked",
    "humans/doing",
    "humans/doing_more",
    "humans/doing_seen",
    "humans/faces/tracked",
    "humans/familiar",
    "humans/gestures",
    "humans/hands/tracked",
    "humans/hands/wanted",
    "humans/posture",
    "light/command",
    "light/drawn",
    "light/mark",
    "light/mark_drawn",
    "light/outranked",
    "light/reached",
    "light/request",
    "light/show",
    "light/state",
    "light/test",
    "logs",
    "memory/ahead",
    "memory/forget_calls",
    "memory/forgot",
    "memory/forgot_one",
    "memory/pages",
    "memory/rules",
    "messages/out",
    "mic1/audio",
    "mic2/audio",
    "mic2/over_voice",
    "mic2/sleep_audio",
    "mind/decision",
    "mind/hear/reply",
    "mind/hear/request",
    "mind/moment/reply",
    "mind/moment/request",
    "mood/nudge",
    "name/heard",
    "name/near",
    "name/nearing",
    "name/rising",
    "output/caps",
    "peek/monitor",
    "policy/decisions",
    "privacy/observation",
    "privacy/state",
    "privacy/switch",
    "reports/request",
    "reports/state",
    "ring/unplug_state",
    "robot/health",
    "robot/online",
    "robot/outcome",
    "robot/pause",
    "robot/selftest",
    "robot/shutdown_request",
    "room/activity",
    "room/presence",
    "room/state",
    "room/stood_up",
    "schedule/due",
    "seen/opt_in",
    "selftest/speaker",
    "selftest/speaker/request",
    "services/linked/reply",
    "services/linked/request",
    "setup/language",
    "setup/meeting",
    "setup/voice",
    "setup/zone",
    "skills/ask",
    "skills/brief/reply",
    "skills/brief/request",
    "skills/changed",
    "skills/events",
    "skills/folder",
    "skills/holds",
    "skills/impulses",
    "skills/open/reply",
    "skills/open/request",
    "skills/push_kept",
    "skills/run/reply",
    "skills/run/request",
    "skills/tasks",
    "skills/tools",
    "skills/turn/reply",
    "skills/turn/request",
    "speaker/audio",
    "speaker/played",
    "speaker/state",
    "speaker/volume",
    "speaker1/play",
    "stop/heard",
    "tasks/approvals",
    "tasks/engines",
    "tasks/status",
    "tasks/step",
    "think/slow/events",
    "update/check",
    "update/engine_install",
    "update/status",
    "voice/activity",
    "voice/arrival",
    "voice/camera_permit",
    "voice/decision",
    "voice/exchange",
    "voice/heard",
    "voice/line",
    "voice/link",
    "voice/mute",
    "voice/now",
    "voice/permission",
    "voice/phrase",
    "voice/playout",
    "voice/privacy",
    "voice/progress",
    "voice/remarked",
    "voice/said",
    "voice/sentence",
    "voice/set/reply",
    "voice/set/request",
    "voice/sound",
    "voice/state",
    "voice/stt",
    "voice/timing",
    "voice/tone",
    "voice/turn",
    "voice/turn_accounting",
    "voice/turn_record",
    "voice/turn_time",
    "world/events",
    "world/state",
];

/// The lamp's topics that somebody has looked at and that programs aren't offered, beside those that
/// stay on the lamp (`pai_msgs::STAYS_ON_THE_LAMP`).
pub const NOT_OFFERED: [&str; 2] = [
    // An agent's step names no ask, so whose line it came of can't be told.
    "agent/step",
    // Whom the lamp attends to, for its own parts.
    "attention/focus",
];

/// Why no program is offered `topic`, whose declared type is `type_name`, if so. `a_clients`: a program
/// publishes on it, or made it.
pub fn why_not(topic: &str, type_name: &str, a_clients: bool) -> Option<String> {
    let offered = OFFERED.binary_search(&topic).is_ok() && !never_offered(topic);
    let looked_at = NOT_OFFERED.contains(&topic) || never_offered(topic);
    // What says no type on the virtual lamp is a stand-in somebody runs there by hand.
    let by_hand = pai_bus::sim_units::SIM_PATHS && type_name == UNDECLARED;
    let a_programs = type_name == CLIENT_TYPE || (type_name == UNDECLARED && a_clients) || by_hand;
    if offered || (a_programs && !looked_at) {
        return None;
    }
    Some(format!(
        "{topic}: programs aren't offered this topic, so nothing will come on it; the reference \
         (topics.md) has those they are"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::BTreeMap,
        path::{Path, PathBuf},
    };

    fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|kind| kind == "rs") {
                found.push(path);
            }
        }
    }

    /// The names the lamp's own sources give their topics: each `TOPIC` of a type or a part, and each
    /// name a publisher is made with.
    fn the_lamps_topics() -> BTreeMap<String, PathBuf> {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../os/crates");
        let mut files = Vec::new();
        for each in std::fs::read_dir(crates).unwrap() {
            let source = each.unwrap().path().join("src");
            // The stand-ins of the virtual lamp have no topic of their own.
            if source.is_dir() && !source.parent().unwrap().ends_with("sim") {
                sources(&source, &mut files);
            }
        }
        let is_name = |name: &str| {
            let part = |part: &str| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            };
            name.contains('/') && name.split('/').all(part)
        };
        let mut topics = BTreeMap::new();
        for file in files {
            let code = std::fs::read_to_string(&file).unwrap();
            // What a file's tests publish is no topic of the lamp's.
            let code = code.split("\n#[cfg(test)]\nmod ").next().unwrap();
            let tests = file.components().any(|part| part.as_os_str() == "tests");
            if tests || file.ends_with("tests.rs") {
                continue;
            }
            let constants = code.split("const ").skip(1).filter_map(|rest| {
                let (name, value) = rest
                    .split_once(": &str =")
                    .or_else(|| rest.split_once(": &'static str ="))?;
                name.ends_with("TOPIC").then_some(value)
            });
            let made = ["publisher(", "publisher_declared("]
                .into_iter()
                .flat_map(|call| code.split(call).skip(1));
            for value in constants.chain(made) {
                let Some(name) = value.trim_start().strip_prefix('"') else {
                    continue;
                };
                let name = name.split('"').next().unwrap();
                if is_name(name) {
                    topics
                        .entry(name.to_owned())
                        .or_insert_with(|| file.clone());
                }
            }
        }
        topics
    }

    #[test]
    fn every_topic_of_the_lamps_is_on_one_of_the_two_lists() {
        let topics = the_lamps_topics();
        assert!(topics.len() > 150, "the sources were not read: {topics:?}");
        let undecided: Vec<_> = topics
            .iter()
            .filter(|(topic, _)| {
                let topic = topic.as_str();
                !OFFERED.contains(&topic) && !NOT_OFFERED.contains(&topic) && !never_offered(topic)
            })
            .collect();
        assert!(
            undecided.is_empty(),
            "a new topic: put it on OFFERED or on NOT_OFFERED in sdk/bridge/src/offered.rs, after \
             asking: does it hold somebody's words, or show that a line marked `care` or `harm` was \
             there? If either, or if you can't tell, it is NOT_OFFERED: {undecided:#?}"
        );
    }

    #[test]
    fn the_lists_are_in_order_and_no_topic_is_on_both() {
        assert!(OFFERED.is_sorted() && NOT_OFFERED.is_sorted());
        for topic in OFFERED {
            assert!(
                !NOT_OFFERED.contains(&topic) && !never_offered(topic),
                "{topic}"
            );
            assert_eq!(why_not(topic, "pai_msgs/Any", false), None, "{topic}");
        }
    }

    #[test]
    fn what_is_on_no_list_is_not_offered_and_a_programs_own_is() {
        for (topic, type_name) in [
            ("agent/step", "pai_msgs/AgentStep"),
            ("agent/step", CLIENT_TYPE),
            ("mind/hear/done", "pai_msgs/ServiceDone"),
            ("robot/did", "pai_msgs/LampDid"),
        ] {
            for a_clients in [true, false] {
                let why = why_not(topic, type_name, a_clients).expect(topic);
                assert!(why.starts_with(&format!("{topic}: programs aren't offered")));
            }
        }
        // On the virtual lamp it is somebody's stand-in.
        let by_hand = pai_bus::sim_units::SIM_PATHS;
        assert_eq!(why_not("new/thing", UNDECLARED, false).is_none(), by_hand);
        assert_eq!(why_not("my/event", UNDECLARED, true), None);
        assert_eq!(why_not("my/state", CLIENT_TYPE, false), None);
    }
}
