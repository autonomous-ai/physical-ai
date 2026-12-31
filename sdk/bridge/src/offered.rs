//! Which of the lamp's topics a program is offered: those on [`OFFERED`], and the ends of [`SERVICES`]
//! and [`ACTIONS`]. A new topic of the lamp's is offered once it is on the list. A program that asks for
//! another is told so in a sentence ([`why_not`]), and so is one that asks for a topic nothing says any
//! more ([`GONE`]). A program's own topics need no list.
use crate::channels::{CLIENT_TYPE, UNDECLARED, never_offered};

/// The lamp's topics that programs are offered, in order.
pub const OFFERED: &[&str] = &[
    "account/state",
    "act/now",
    "act/progress",
    "act/turns",
    "actions/coverage",
    "actions/done",
    "air/state",
    "apps/call",
    "apps/called",
    "apps/context",
    "apps/help",
    "apps/installed",
    "apps/took",
    "apps/tools",
    "apps/trigger",
    "apps/triggers",
    "attachments/arrived",
    "attention/focus",
    "board/heat",
    "board/state",
    "body/gaze_command",
    "body/gesture",
    "body/hand",
    "body/joint_states",
    "body/lease",
    "body/limits",
    "body/mood_command",
    "body/motors",
    "body/now",
    "body/posture",
    "body/request",
    "body/stand_asked",
    "body/unplug_cancel",
    "body/unplug_request",
    "body/unplug_state",
    "camera/image",
    "camera/jpeg",
    "character/energy",
    "chat/in",
    "clock/local",
    "consent/state",
    "controls/gesture",
    "controls/pet",
    "controls/state",
    "controls/touch",
    "controls/touch_state",
    "devices/answer",
    "diagnostics",
    "ears/classes",
    "ears/level",
    "ears/sudden",
    "expression/body",
    "expression/rest_request",
    "expression/rest_state",
    "expression/state",
    "expression/unplug_state",
    "eyes/light",
    "eyes/near",
    "gate/hold",
    "gate/muted",
    "gate/senses",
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
    "mind/decision",
    "name/heard",
    "output/caps",
    "policy/decisions",
    "reports/request",
    "reports/state",
    "ring/unplug_state",
    "robot/health",
    "robot/online",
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
    "setup/language",
    "setup/meeting",
    "setup/voice",
    "setup/zone",
    "skills/changed",
    "skills/events",
    "skills/folder",
    "skills/holds",
    "skills/push_kept",
    "skills/tasks",
    "skills/tools",
    "speaker/audio",
    "speaker/played",
    "speaker/state",
    "speaker/volume",
    "speaker1/play",
    "stop/heard",
    "tasks/engines",
    "tasks/status",
    "think/slow/events",
    "update/check",
    "update/engine_install",
    "update/status",
    "voice/heard",
    "voice/line",
    "voice/mute",
    "voice/now",
    "voice/phrase",
    "voice/said",
    "voice/state",
    "world/events",
    "world/state",
];

/// The lamp's services, by name: a program is offered what the bus tells of each, its `/request`,
/// `/reply` and `/done`. Of a private one that is a receipt alone, with no words and no ids.
pub const SERVICES: &[&str] = &[
    "act/ask",
    "actions/call",
    "body/move",
    "camera/glimpse",
    "camera/reauthorize",
    "camera/ring",
    "cloud/day_used",
    "expression/feel",
    "eyes/eval_who",
    "eyes/known",
    "eyes/photo",
    "eyes/who",
    "gate/ask_stop",
    "gate/mute",
    "light/call",
    "memory/forget",
    "memory/note",
    "memory/page",
    "memory/person",
    "memory/recall",
    "memory/record",
    "memory/remember",
    "memory/routines",
    "mind/hear",
    "mind/moment",
    "npu/activity",
    "npu/app",
    "npu/asd",
    "npu/body",
    "npu/look",
    "schedule/call",
    "search/ask",
    "services/linked",
    "skills/brief",
    "skills/call",
    "skills/catalog",
    "skills/open",
    "skills/run",
    "skills/state",
    "skills/turn",
    "tasks/ack_speech",
    "tasks/answer",
    "tasks/app_engine_default",
    "tasks/app_engine_default_state",
    "tasks/cancel",
    "tasks/claim_speech",
    "tasks/confirm",
    "tasks/forget_sessions",
    "tasks/get_observation",
    "tasks/get_progress",
    "tasks/get_task",
    "tasks/list",
    "tasks/observe",
    "tasks/prepare",
    "tasks/remote_default",
    "tasks/remote_default_clear",
    "tasks/session",
    "tasks/sign_in_confirm",
    "tasks/sign_in_start",
    "tasks/sign_in_state",
    "tasks/status",
    "tasks/stop",
    "tasks/targets",
    "tasks/tasks_now",
    "tasks/told",
    "tasks/work",
    "tasks/work_list",
    "tasks/work_told",
    "thought/found",
    "voice/set",
    "volume/call",
];

/// The lamp's actions, by name, offered as the services are: what the bus tells of each.
pub const ACTIONS: &[&str] = &["tasks/run", "voice/say"];

/// The lamp's topics that somebody has looked at and that programs aren't offered, beside those that
/// stay on the lamp (`pai_msgs::STAYS_ON_THE_LAMP`).
pub const NOT_OFFERED: &[&str] = &[
    // Which asks the lamp's own work has, for the part that takes them up again: a program has the ends of its own.
    "act/holds/tasks",
    // An agent's step names no ask, so whose line it came of can't be told.
    "agent/step",
    // Declared for a part that isn't made yet: nothing on the lamp says it, and no released program knows it.
    "camera/decoded",
    // What an installed skill's owner is asked by the lamp, and their yes or no.
    "control/skill_yes",
    // That a hand is off again: a program has `controls/touch_state` for it.
    "controls/touch_ended",
    // Between the lamp's own parts: whether a person speaks in a sound, whether the lamp may say
    // something, up to where the hearing has decided and the line that is open, the next line for a
    // paired computer, what people said on days that are over, where the lamp's own services are asked,
    // the lamp's words before they are said, what an agent reads or changes in somebody's account, what it
    // asks them and what they said, the words of a piece of work, and whose voice a sound is.
    "ears/somebody",
    "gate/may_say",
    "hearing/heard",
    // What a sleeping lamp heard: for its own ear alone.
    "hearing/its_name",
    "hearing/open",
    // Lamp to lamp: what another lamp said, what this one asks to be said and who had it, and who is here.
    "lamps/ask",
    "lamps/heard",
    "lamps/near",
    "lamps/sent",
    "lamps/speaking",
    // Why the ring shows a sign, and of which ask: with that an answer to a line shows that the line was there.
    "light/sign",
    "memory/night",
    "relay/near",
    "services/change",
    "services/read",
    // Nothing on the lamp says it any more, and no released program knows it.
    "skills/impulses",
    // The last seconds of the microphone and of the speaker, for pai-stop's private call alone.
    "sound/pair",
    "speak/say",
    // How sure the stop model was at a second look: a record, which no program needs. `stop/heard` is offered.
    "stop/looked",
    "tasks/ask_person",
    "tasks/asked",
    "tasks/read",
    // Only the thinking receives the subject of a forget.
    "thought/forget",
    "voice/talk",
    "voices/whose",
    // What the lamp remembers of people is among what it answers with, by name.
    "world/ask",
];

/// Topics released programs know that nothing on this lamp says any more, each with its type and
/// what to read instead. The bridge lists it still, so that a program that asks for it goes on without
/// it and is told in one sentence, whatever the topic's last writer left on the bus ([`left_over`]). sdk/reference/gen.py reads this list
/// to keep the names in the libraries.
pub const GONE: &[(&str, &str, &str)] = &[
    (
        "addon/ask",
        "pai_msgs/AddonAsk",
        "add-ons do not run any more, and nothing replaces this",
    ),
    (
        "addon/decision",
        "pai_msgs/AddonDecision",
        "add-ons do not run any more, and nothing replaces this",
    ),
    (
        "addon/proposal",
        "pai_msgs/AddonProposal",
        "add-ons do not run any more, and nothing replaces this",
    ),
    (
        "apps/remember",
        "pai_msgs/AppRemember",
        "nothing replaces it yet, since a program cannot write into the robot's memory",
    ),
    (
        "apps/remembered",
        "pai_msgs/AppRemembered",
        "it only answered apps/remember, which was always refused",
    ),
    (
        "apps/said",
        "pai_msgs/AppSaid",
        "the answer of your own say tells whether it was spoken, and act/progress how each thing the robot says goes",
    ),
    (
        "attention/addressed",
        "pai_msgs/Addressed",
        "read talking_to in world/state: lamp when the last words were for the robot, each_other when they weren't and two or more people are in view, else unknown",
    ),
    (
        "brain/events",
        "pai_msgs/BrainEvent",
        "read tasks/status, which holds the list of tasks and changes when one of them does",
    ),
    (
        "chat/out",
        "pai_msgs/ChatOut",
        "what the robot writes back in the phone app's chat is not sent any more, and nothing replaces it",
    ),
    (
        "devices/ask",
        "pai_msgs/DevicesAsk",
        "the robot's questions about other devices are not sent any more, and nothing replaces them",
    ),
    (
        "devices/event",
        "pai_msgs/DevicesEvent",
        "nothing on the robot sent it, and nothing replaces it",
    ),
    (
        "expression/light",
        "pai_msgs/ExpressionLight",
        "read light/drawn for the light the ring is showing",
    ),
    (
        "expression/sleep_claim",
        "pai_msgs/ExpressionSleepClaim",
        "nothing replaces the claim; asleep in expression/state says whether the robot is asleep",
    ),
    (
        "eyes/camera_closed",
        "pai_msgs/CameraClosed",
        "nothing replaces this receipt; world/state says in privacy whether the camera may see",
    ),
    (
        "goals/set",
        "pai_msgs/GoalSet",
        "a program cannot set quiet hours on this robot, the owner sets them in the app",
    ),
    (
        "goals/state",
        "pai_msgs/Goals",
        "read quiet_hours (true or false) in world/state; focus windows and the nudge limit are gone",
    ),
    (
        "light/mark",
        "pai_msgs/RingMark",
        "the ring's dot for a computer's camera or microphone is not asked for over this any more, and nothing replaces it",
    ),
    (
        "light/mark_drawn",
        "pai_msgs/RingMarkDrawn",
        "the ring no longer says that it drew such a dot, and nothing replaces it",
    ),
    (
        "mic2/sleep_audio",
        "pai_msgs/Audio",
        "it is the robot's own, for hearing its name while it sleeps; read name/heard, which tells when it was called",
    ),
    (
        "mood/nudge",
        "pai_msgs/MoodNudge",
        "a program cannot push the robot's mood any more",
    ),
    (
        "name/near",
        "pai_msgs/NameHeard",
        "read name/heard, which tells each hearing of the name with how sure it is",
    ),
    (
        "name/rising",
        "pai_msgs/NameHeard",
        "read name/heard, which tells each hearing of the name with how sure it is",
    ),
    (
        "onboarding/pending",
        "pai_msgs/OnboardingPending",
        "no topic says whether the setup walk is under way",
    ),
    (
        "peek/monitor",
        "pai_msgs/PeekMonitor",
        "nothing on the robot says it any more, and nothing replaces it",
    ),
    (
        "privacy/observation",
        "json",
        "nothing on the robot says it, and world/state says in privacy whether the robot may see and hear",
    ),
    ("privacy/state", "json", "read privacy in world/state"),
    ("privacy/switch", "json", "read privacy in world/state"),
    (
        "skills/ask",
        "pai_msgs/SkillAsk",
        "skills do not ask before they act this way any more, and nothing replaces it",
    ),
    (
        "tasks/step",
        "json",
        "read tasks/status for the tasks under way; think_slow tells its own steps to on_step",
    ),
    (
        "voice/activity",
        "pai_msgs/PersonActivity",
        "read voice/state, which says whether the robot is listening, thinking or speaking",
    ),
    (
        "voice/arrival",
        "pai_msgs/VoiceArrival",
        "read world/events and take the events of kind arrived",
    ),
    (
        "voice/camera_permit",
        "pai_msgs/CameraPermit",
        "read gate/senses: open says whether the robot may hear, and it may see too unless why is touched",
    ),
    (
        "voice/decision",
        "pai_msgs/VoiceDecision",
        "what a line led to is not told any more, and nothing replaces it",
    ),
    (
        "voice/exchange",
        "pai_msgs/VoiceExchange",
        "the times of an exchange are not told any more, and nothing replaces them",
    ),
    (
        "voice/link",
        "pai_msgs/VoiceLink",
        "read robot/online to know whether the robot is online",
    ),
    (
        "voice/permission",
        "json",
        "nothing on the robot says it, and nothing replaces it",
    ),
    (
        "voice/playout",
        "pai_msgs/VoicePlayout",
        "read voice/state, which says when the robot is speaking",
    ),
    (
        "voice/privacy",
        "pai_msgs/MicrophonePrivacy",
        "read privacy and muted in world/state",
    ),
    (
        "voice/progress",
        "pai_msgs/VoiceProgress",
        "read voice/state, which says whether the robot is listening, thinking or speaking",
    ),
    (
        "voice/remarked",
        "pai_msgs/VoiceRemarked",
        "nothing on the robot sends it, and nothing replaces it",
    ),
    (
        "voice/sentence",
        "pai_msgs/VoiceSentence",
        "read voice/line, which has the words the robot says",
    ),
    (
        "voice/sound",
        "pai_msgs/VoiceSound",
        "read voice/state, which says when the robot is speaking",
    ),
    (
        "voice/stt",
        "pai_msgs/SttUse",
        "which speech model heard a line is not told any more, and nothing replaces it",
    ),
    (
        "voice/talk/done",
        "pai_msgs/ServiceDone",
        "the old internal speech service has no receipts now. Use voice/say for speech",
    ),
    (
        "voice/timing",
        "pai_msgs/VoiceTiming",
        "read voice/state, which says whether the robot is listening, thinking or speaking",
    ),
    (
        "voice/tone",
        "pai_msgs/VoiceTone",
        "nothing says how a voice sounded, and nothing replaces it",
    ),
    (
        "voice/turn",
        "pai_msgs/VoiceTurn",
        "read voice/heard and voice/said, which have the words of each request",
    ),
    (
        "voice/turn_accounting",
        "pai_msgs/TurnAccounting",
        "the voice's own counts are not told to programs",
    ),
    (
        "voice/turn_record",
        "pai_msgs/TurnRecord",
        "the robot's records of its turns are not told to programs any more",
    ),
    (
        "voice/turn_time",
        "pai_msgs/VoiceTurnTime",
        "take the time from voice/heard to the first speaker/played after it",
    ),
];

/// Why nothing comes on `topic`, one of [`GONE`].
pub fn gone(topic: &str) -> String {
    let instead = GONE.iter().find(|(gone, ..)| *gone == topic);
    let instead = instead.map_or("nothing replaces it", |(.., instead)| instead);
    format!("{topic} is no longer sent: {instead}.")
}

/// Whether what the bus has of `topic`, whose declared type is `type_name`, is only left of one of
/// [`GONE`]: its folder and its last value stay until the lamp restarts, and an update can end without
/// that. On the virtual lamp a program may say such a topic itself.
pub fn left_over(topic: &str, type_name: &str) -> bool {
    let a_programs = pai_bus::sim_units::SIM_PATHS && type_name == CLIENT_TYPE;
    !a_programs && GONE.iter().any(|(gone, ..)| *gone == topic)
}

/// Whether `end` is what the bus tells of a service, after its name.
fn of_an_ask(end: &str) -> bool {
    matches!(end, "/request" | "/reply" | "/done")
}

/// Whether `end` is what the bus tells of an action, after its name.
fn of_an_action(end: &str) -> bool {
    matches!(end, "/feedback" | "/result" | "/status")
        || (end.strip_prefix("/goal"))
            .or_else(|| end.strip_prefix("/cancel"))
            .is_some_and(of_an_ask)
}

/// Whether `topic` is what the bus tells of a service or an action of the lamp's.
fn of_a_service(topic: &str) -> bool {
    let ends = |name: &&str| topic.strip_prefix(*name);
    SERVICES.iter().filter_map(ends).any(of_an_ask)
        || ACTIONS.iter().filter_map(ends).any(of_an_action)
}

/// Whether `topic` is one of [`NOT_OFFERED`], or what the bus tells of a service or an action that is.
pub fn not_offered(topic: &str) -> bool {
    (NOT_OFFERED.iter())
        .filter_map(|name| topic.strip_prefix(name))
        .any(|end| end.is_empty() || of_an_ask(end) || of_an_action(end))
}

/// Whether `topic` is on a list of those programs are offered.
fn is_offered(topic: &str) -> bool {
    OFFERED.contains(&topic) || GONE.iter().any(|(gone, ..)| *gone == topic) || of_a_service(topic)
}

/// Why no program is offered `topic`, whose declared type is `type_name`, if so. `a_clients`: a program
/// publishes on it, or made it.
pub fn why_not(topic: &str, type_name: &str, a_clients: bool) -> Option<String> {
    let offered = is_offered(topic) && !never_offered(topic);
    let looked_at = not_offered(topic) || never_offered(topic);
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
        collections::{BTreeMap, BTreeSet},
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

    /// The code of the lamp's own parts, by file, without its tests.
    fn the_lamps_code() -> Vec<(PathBuf, String)> {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../os/crates");
        let mut files = Vec::new();
        for each in std::fs::read_dir(crates).unwrap() {
            let part = each.unwrap().path();
            // The virtual lamp's stand-ins have no topic of their own, and the updater's names with a
            // slash are files.
            if part.join("src").is_dir() && !part.ends_with("sim") && !part.ends_with("update") {
                sources(&part.join("src"), &mut files);
            }
        }
        files
            .into_iter()
            .filter(|file| {
                !file.ends_with("tests.rs") && !file.components().any(|c| c.as_os_str() == "tests")
            })
            .map(|file| {
                let code = std::fs::read_to_string(&file).unwrap();
                (file, without_tests(&code))
            })
            .collect()
    }

    /// `code` without its test modules, wherever they stand: what follows one is the lamp's own again.
    fn without_tests(code: &str) -> String {
        let mut parts = code.split("\n#[cfg(test)]\nmod ");
        let mut own = parts.next().unwrap().to_owned();
        for part in parts {
            let name = part.lines().next().unwrap_or_default();
            let end = if name.ends_with(';') { "\n" } else { "\n}\n" };
            own.push('\n');
            own.push_str(part.split_once(end).map_or("", |(_, after)| after));
        }
        own
    }

    #[test]
    fn a_test_module_ends_where_it_ends() {
        let code = "a\n#[cfg(test)]\nmod x;\nb\n#[cfg(test)]\nmod y {\n    c\n}\nd\n";
        assert_eq!(without_tests(code), "a\nb\nd\n");
    }

    /// The names the lamp's own code gives its topics and services: each constant that is such a name,
    /// each a publisher is made with, and each that stands with its type.
    fn the_lamps_names() -> BTreeMap<String, PathBuf> {
        let is_name = |name: &str| {
            let part = |part: &str| {
                let of_a_name = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
                !part.is_empty() && part.bytes().all(of_a_name)
            };
            name.contains('/') && name.split('/').all(part)
        };
        let mut names = BTreeMap::new();
        for (file, code) in the_lamps_code() {
            let constants = code.split("const ").skip(1).filter_map(|rest| {
                let line = rest.split(';').next()?;
                let (_, value) = (line.split_once(": &str ="))
                    .or_else(|| line.split_once(": &'static str ="))?;
                Some(value)
            });
            let made = ["publisher(", "publisher_declared("]
                .into_iter()
                .flat_map(|call| code.split(call).skip(1));
            let typed = code.match_indices("\"pai_msgs/").filter_map(|(at, _)| {
                let before = code[..at].trim_end().strip_suffix(',')?.strip_suffix('"')?;
                Some(&code[before.rfind('"')?..])
            });
            for value in constants.chain(made).chain(typed) {
                let Some(name) = value.trim_start().strip_prefix('"') else {
                    continue;
                };
                let name = name.split('"').next().unwrap();
                if is_name(name) {
                    let file = || file.clone();
                    names.entry(name.to_owned()).or_insert_with(file);
                }
            }
        }
        names
    }

    /// One file's code and each name in it: a quoted one, a constant by its bare name and with its type.
    struct Named {
        file: String,
        code: String,
        names: BTreeSet<String>,
    }

    /// The lamp's own parts and this bridge, but for its lists.
    fn named_in_the_code() -> Vec<Named> {
        let mut code = the_lamps_code();
        let mut own = Vec::new();
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut own);
        own.retain(|file| !file.ends_with("offered.rs"));
        for file in own {
            let text = std::fs::read_to_string(&file).unwrap();
            code.push((file, without_tests(&text)));
        }
        let of_a_name = |c: char| c.is_ascii_alphanumeric() || "_:/\"".contains(c);
        (code.into_iter())
            .filter(|(file, _)| !file.to_str().unwrap().ends_with("_tests.rs"))
            .map(|(file, code)| {
                let file = file.to_str().unwrap();
                let file = (file.rsplit_once("/crates/"))
                    .or_else(|| file.rsplit_once("/sdk/"))
                    .map_or(file, |(_, file)| file);
                let mut names = BTreeSet::new();
                for line in code
                    .lines()
                    .filter(|line| !line.trim_start().starts_with("//"))
                {
                    let mut at = 0;
                    for word in line.split(|c| !of_a_name(c)) {
                        // One of many has its number: `Speech::TOPICS[0]`.
                        let number = (line[at + word.len()..].strip_prefix('['))
                            .and_then(|rest| rest.split_once(']'))
                            .filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                            .map_or(String::new(), |(n, _)| format!("[{n}]"));
                        let mut parts = word.rsplitn(3, "::");
                        let (name, of) = (parts.next().unwrap(), parts.next());
                        names.insert(format!("{name}{number}"));
                        if let Some(of) = of {
                            names.insert(format!("{of}::{name}{number}"));
                        }
                        at += word.len();
                        at += line[at..].chars().next().map_or(0, char::len_utf8);
                    }
                }
                let file = file.to_owned();
                Named { file, code, names }
            })
            .collect()
    }

    /// The names that stand for `topic` in the lamp's code: itself, and each constant that is it, with
    /// the type it belongs to.
    fn spelled(topic: &str, code: &[Named]) -> Vec<String> {
        let literal = format!("\"{topic}\"");
        let mut names = vec![literal.clone()];
        for Named { file, code, .. } in code.iter().filter(|in_it| in_it.names.contains(&literal)) {
            for (at, _) in code.match_indices(&literal) {
                let Some(from) = code[..at].rfind("const ") else {
                    continue;
                };
                let constant = code[from + 6..at].split_once('=');
                let Some((name, value)) = constant
                    .and_then(|(name, value)| Some((name.split_once(':')?.0, value)))
                    // Its value has no end of a statement before the name.
                    .filter(|(_, value)| !value.contains([';', '{']))
                else {
                    continue;
                };
                let of_a_type = code[..from].rsplit('\n').next().unwrap().starts_with(' ');
                // One that belongs to no type is known by its bare name: in `pai-msgs` alone, as the
                // quoted name finds any other file already.
                if !of_a_type && !file.starts_with("msgs/") {
                    continue;
                }
                // The type or the module it stands in.
                let owner = (["\nimpl ", "\npub mod "].iter())
                    .filter_map(|opens| Some(code[..from].rfind(opens)? + opens.len()))
                    .max()
                    .filter(|_| of_a_type)
                    .and_then(|at| code[at..].split([' ', '\n']).next())
                    .map_or(String::new(), |owner| format!("{owner}::"));
                let number = if value.contains('[') {
                    format!("[{}]", value.matches(',').count())
                } else {
                    String::new()
                };
                names.push(format!("{owner}{name}{number}"));
            }
        }
        names
    }

    /// The files, beside `pai-msgs` where every topic is declared, whose code names `topic`.
    fn named_by<'a>(topic: &str, code: &'a [Named]) -> Vec<&'a str> {
        let names = spelled(topic, code);
        (code.iter())
            .filter(|in_it| !in_it.file.starts_with("msgs/"))
            .filter(|in_it| names.iter().any(|name| in_it.names.contains(name)))
            .map(|in_it| in_it.file.as_str())
            .collect()
    }

    /// The parts of the lamp that still name a topic of [`GONE`], and none says it: each was looked at.
    const NAMED_STILL: [(&str, &[&str]); 11] = [
        ("chat/out", &["cloud/src/lamp.rs"]),
        ("devices/ask", &["cloud/src/devices.rs"]),
        (
            "voice/activity",
            &["expression/src/engine.rs", "expression/src/replay.rs"],
        ),
        ("voice/decision", &["skills/src/lib.rs"]),
        ("voice/exchange", &["skills/src/lib.rs"]),
        ("voice/playout", OLD_VOICES_READER),
        (
            "voice/privacy",
            &[
                "bus/src/privacy_recording.rs",
                "bus/src/subscribe.rs",
                "skills/src/lib.rs",
            ],
        ),
        ("voice/progress", OLD_VOICES_READER),
        ("voice/sound", OLD_VOICES_READER),
        ("voice/stt", &["bridge/src/talk_lines.rs"]),
        ("voice/timing", OLD_VOICES_READER),
    ];
    const OLD_VOICES_READER: &[&str] = &[
        "expression/src/engine.rs",
        "expression/src/replay.rs",
        "expression/src/runtime.rs",
    ];

    /// A name is on [`GONE`] only while no part of the lamp says it: the bridge doesn't look for a writer
    /// ([`left_over`]), so a row too many would shut a living topic. One that no program is to get any more
    /// ([`never_offered`]) may live on there.
    #[test]
    fn no_part_of_the_lamp_says_a_topic_that_is_gone() {
        let code = named_in_the_code();
        let looked_at: BTreeMap<_, _> = NAMED_STILL.into_iter().collect();
        let mut found = Vec::new();
        for (gone, ..) in GONE.iter().filter(|(gone, ..)| !never_offered(gone)) {
            let known = looked_at.get(gone).copied().unwrap_or_default();
            let files = named_by(gone, &code);
            found.extend(
                files
                    .into_iter()
                    .filter(|file| !known.contains(file))
                    .map(|file| (gone, file)),
            );
        }
        assert!(
            found.is_empty(),
            "a part of the lamp names a topic of GONE. If it says it, the topic isn't gone: put it back on \
             OFFERED, or no program gets it. If it only reads it, put the file on NAMED_STILL: {found:#?}"
        );
        // Whoever says one declares it by its type.
        for (gone, files) in NAMED_STILL {
            for name in spelled(gone, &code) {
                let Some((of, _)) = name.split_once("::") else {
                    continue;
                };
                let declares = format!("{of}::declaration");
                for in_it in code
                    .iter()
                    .filter(|in_it| files.contains(&in_it.file.as_str()))
                {
                    let says = in_it.names.contains(&declares);
                    assert!(!says, "{} says {gone}, a topic of GONE", in_it.file);
                }
            }
        }
        // What this finds of the living ones: a row moved from OFFERED to GONE is seen here.
        let unseen: Vec<_> = (OFFERED.iter())
            .filter(|topic| named_by(topic, &code).is_empty())
            .collect();
        assert!(
            unseen.is_empty(),
            "named by no part of the lamp: {unseen:?}"
        );
    }

    fn is_a_service(name: &str) -> bool {
        SERVICES.contains(&name) || ACTIONS.contains(&name)
    }

    #[test]
    fn every_topic_of_the_lamps_is_on_a_list() {
        let names = the_lamps_names();
        assert!(names.len() > 150, "the sources were not read: {names:?}");
        let undecided: Vec<_> = names
            .iter()
            .filter(|(name, _)| {
                let name = name.as_str();
                !is_offered(name)
                    && !is_a_service(name)
                    && !not_offered(name)
                    && !never_offered(name)
            })
            .collect();
        assert!(
            undecided.is_empty(),
            "a new topic or service: put it on OFFERED (a service: SERVICES) or on NOT_OFFERED in \
             sdk/bridge/src/offered.rs, after asking: does it hold somebody's words, or show that a \
             line marked `care` or `harm` was there? If either, or if you can't tell, it is \
             NOT_OFFERED: {undecided:#?}"
        );
    }

    #[test]
    fn every_offered_topic_is_still_the_lamps() {
        let mut code = the_lamps_code();
        let mut own = Vec::new();
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut own);
        own.retain(|file| !file.ends_with("offered.rs"));
        code.extend(own.into_iter().map(|file| {
            let text = std::fs::read_to_string(&file).unwrap();
            (file, text)
        }));
        let says = |word: &str, part: &str| {
            let word = format!("\"{word}\"");
            (code.iter()).any(|(file, code)| {
                code.contains(&word)
                    && (part.is_empty()
                        || file.to_string_lossy().contains(&format!("/crates/{part}/")))
            })
        };
        // `tasks/list` is named `list` in the part that serves it.
        let in_its_part = |name: &str| {
            let (part, last) = name.split_once('/').unwrap();
            is_a_service(name) && says(last, part)
        };
        let gone: Vec<_> = (OFFERED.iter().chain(SERVICES).chain(ACTIONS))
            .filter(|name| !says(name, "") && !in_its_part(name))
            .collect();
        assert!(
            gone.is_empty(),
            "no part of the lamp has these any more, and a released program that asks for one would \
             end with UnknownTopic: move each, with its type, to GONE in sdk/bridge/src/offered.rs: \
             {gone:#?}"
        );
    }

    #[test]
    fn every_released_name_is_offered_or_says_what_to_read() {
        let released: serde_json::Value =
            serde_json::from_str(include_str!("../../reference/released.json")).unwrap();
        let of = |kind: &str| {
            let names = released[kind].as_array().unwrap().iter();
            names
                .map(|name| name.as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let answered = |topic: &str| {
            is_offered(pai_bus::compat::topic_for(topic, true))
                || never_offered(topic)
                || topic == crate::channels::MOOD_STATE_TOPIC
        };
        let unanswered: Vec<_> = of("topics").into_iter().filter(|t| !answered(t)).collect();
        assert!(
            unanswered.is_empty(),
            "say what to read in GONE: {unanswered:#?}"
        );
        // A `lamp/` name of an old program is its `robot/` one here: the wire translates both ways.
        let gone: Vec<_> = (of("services").into_iter())
            .filter(|name| {
                let ours = pai_bus::compat::topic_for(name, true);
                !(crate::services::Service::ALL.iter()).any(|service| service.name() == ours)
            })
            .collect();
        assert!(
            gone.is_empty(),
            "a released service is not offered: {gone:#?}"
        );
    }

    #[test]
    fn the_lists_are_in_order_and_no_topic_is_on_two() {
        assert!(OFFERED.is_sorted() && NOT_OFFERED.is_sorted());
        assert!(SERVICES.is_sorted() && ACTIONS.is_sorted());
        for topic in OFFERED {
            assert!(
                !NOT_OFFERED.contains(topic) && !never_offered(topic) && !of_a_service(topic),
                "{topic}"
            );
            assert_eq!(why_not(topic, "pai_msgs/Any", false), None, "{topic}");
        }
    }

    #[test]
    fn what_the_bus_tells_of_a_service_is_offered_by_its_name() {
        for topic in [
            "mind/hear/done",
            "volume/call/request",
            "tasks/list/reply",
            "voice/say/status",
            "voice/say/goal/done",
            "tasks/run/cancel/reply",
            "tasks/run/feedback",
        ] {
            assert_eq!(why_not(topic, "pai_msgs/Any", false), None, "{topic}");
        }
        for topic in ["new/service/done", "volume/call/status", "tasks/run/done"] {
            assert!(why_not(topic, "pai_msgs/Any", false).is_some(), "{topic}");
        }
    }

    #[test]
    fn what_is_on_no_list_is_not_offered_and_a_programs_own_is() {
        for (topic, type_name) in [
            ("agent/step", "pai_msgs/AgentStep"),
            ("agent/step", CLIENT_TYPE),
            (pai_msgs::STAYS_ON_THE_LAMP[0], "pai_msgs/Any"),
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
