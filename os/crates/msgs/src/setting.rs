//! What a person can change by asking the lamp (`set_setting {name, value}`, contract 0.167): each
//! setting's name, the values it takes and whose it is. `pai-mind` offers this table to its model,
//! and `pai-act` asks each one's own program; both read it here, so neither keeps a list.
use crate::Invalid;
use crate::chosen_voice::ELEVENLABS_VOICES;
use crate::computers::{OFFICE, ROBOT, is_word};
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The tool's name.
pub const SET_SETTING: &str = "set_setting";

/// Whose a setting is: the program that changes it and says what it is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingOwner {
    /// `pai-sound`, on `volume/call`: the speaker's volume.
    Volume,
    /// `pai-cloud`, on `reports/request`; `reports/state` says what came of it.
    Cloud,
    /// `pai-setup settings`, on `voice/set` ([`VoiceSetRequest`]).
    Voice,
    /// `pai-tasks`, on `tasks/remote_default` and `tasks/remote_default_clear`.
    Tasks,
    /// `pai-eyes`, on `eyes/who`, for the person who said the line ([`crate::TheirFace`]).
    Eyes,
}

/// One setting.
#[derive(Debug, PartialEq, Eq)]
pub struct Setting {
    pub name: &'static str,
    pub owner: SettingOwner,
    /// The words it takes.
    pub words: &'static [&'static str],
    /// The words it has that only the person may set, by their own tap in the app.
    pub in_app: &'static [&'static str],
    /// It takes a whole number from 0 to 100 too.
    pub level: bool,
    /// The model's line on it.
    pub about: &'static str,
}

/// The lamp's own volume.
pub const VOLUME: &str = "volume";
/// The health and crash reports to the company. They can only be stopped here: turning them on is
/// the app's, by the person's own tap.
pub const REPORTS: &str = "usage_reports";
/// Whether the lamp looks at what the people here do, and at their faces.
pub const WATCHING_DESK: &str = "watching_desk";
/// The language the lamp speaks and hears.
pub const LANGUAGE: &str = "language";
/// Which of its voices the lamp speaks in.
pub const VOICE: &str = "voice";

/// Where work goes that a person asks for with no agent or computer named.
pub const WORK_GOES_TO: &str = "work_goes_to";

/// Whether others may be told that the person who says it came by.
pub const TELL_OTHERS: &str = "tell_others_i_was_here";

/// The languages the lamp speaks: setup's codes, as `setup/language` says them, and their names.
pub const LANGUAGES: [(&str, &str); 8] = [
    ("en", "English"),
    ("vi", "Vietnamese"),
    ("ja", "Japanese"),
    ("zh", "Chinese"),
    ("ko", "Korean"),
    ("fr", "French"),
    ("da", "Danish"),
    ("es", "Spanish"),
];

/// The first of each pair: the values of a setting whose names stand in a list of pairs.
const fn firsts<const N: usize>(of: &[(&'static str, &'static str)]) -> [&'static str; N] {
    let mut names = [""; N];
    let mut at = 0;
    while at < N {
        names[at] = of[at].0;
        at += 1;
    }
    names
}

const CODES: [&str; LANGUAGES.len()] = firsts(&LANGUAGES);
const VOICES: [&str; ELEVENLABS_VOICES.len()] = firsts(ELEVENLABS_VOICES);

/// Pace of synthesized answers. Kept beside the language, independent of the voice.
pub const SPEECH_SPEED: &str = "speech_speed";
pub const SPEECH_SPEED_FILE: &str = "speech-speed";
pub const SPEECH_SPEEDS: [&str; 3] = ["slow", "normal", "fast"];

pub const SETTINGS: [Setting; 8] = [
    Setting {
        name: VOLUME,
        owner: SettingOwner::Volume,
        words: &["louder", "quieter", "mute", "unmute"],
        in_app: &[],
        level: true,
        about: "how loud you speak: a step for \"speak up\" or \"turn yourself down\". \"Softer\" \
                alone, and turning the light up or down, are your light",
    },
    Setting {
        name: REPORTS,
        owner: SettingOwner::Cloud,
        words: &["off"],
        in_app: &["on"],
        level: false,
        about: "whether you send health and crash reports to Autonomous: \"off\" stops them, and what \
                was waiting is deleted. \"on\", for \"send them again\", is the person's own tap in \
                the app, and you are told so",
    },
    Setting {
        name: WATCHING_DESK,
        owner: SettingOwner::Voice,
        words: &["on", "off"],
        in_app: &[],
        level: false,
        about: "whether you look at the people here: \"off\" for \"stop looking at me\" or \"stop \
                watching\", and you see no more pictures of the room until someone asks for \"on\". \
                Your head may still turn to a voice. Turning your head away is a move",
    },
    Setting {
        name: LANGUAGE,
        owner: SettingOwner::Voice,
        words: &CODES,
        in_app: &[],
        level: false,
        about: "the language you speak from now on, only when asked for that. To say one thing in \
                another language, just say it",
    },
    Setting {
        name: SPEECH_SPEED,
        owner: SettingOwner::Voice,
        words: &SPEECH_SPEEDS,
        in_app: &[],
        level: false,
        about: "how fast you speak. For slower or faster speech set this before answering. Your words alone cannot change the pace",
    },
    Setting {
        name: VOICE,
        owner: SettingOwner::Voice,
        words: &VOICES,
        in_app: &[],
        level: false,
        about: "which of your voices you speak in from now on, never how loud or how fast. Asked \
                for another voice and no name, offer two or three of these first",
    },
    Setting {
        name: WORK_GOES_TO,
        owner: SettingOwner::Tasks,
        words: &[ROBOT],
        in_app: &[],
        level: false,
        about: "who does the work they hand over from now on, when they name nobody: \"robot\" for \
                yourself, or a computer of theirs. Read your status first for which there are",
    },
    Setting {
        name: TELL_OTHERS,
        owner: SettingOwner::Eyes,
        words: &["yes", "no"],
        in_app: &[],
        level: false,
        about: "whether you may tell others that the person asking came by: \"no\" for \"don't tell \
                anyone I was here\". It is theirs alone, never for somebody else, and only about their \
                having been here: anything else they want kept from others is from_now_on",
    },
];

impl Setting {
    /// The setting that `args` (`{name, value}`) name, and the value as a word. None for one that
    /// isn't there, a value it doesn't take, or anything more.
    pub fn asked(args: &Value) -> Option<(&'static Self, String)> {
        let args = args.as_object().filter(|args| args.len() == 2)?;
        let name = args.get("name")?.as_str()?;
        let setting = SETTINGS.iter().find(|setting| setting.name == name)?;
        let value = match args.get("value")? {
            Value::String(value) => value.clone(),
            Value::Number(level) => level.to_string(),
            _ => return None,
        };
        let level = || {
            let level = value.parse::<u8>().ok().filter(|level| *level <= 100);
            setting.level && level.is_some_and(|level| level.to_string() == value)
        };
        let named = LANGUAGES
            .iter()
            .find(|(_, language)| setting.name == LANGUAGE && language.eq_ignore_ascii_case(&value))
            .map(|(code, _)| *code);
        let word = (setting.words.iter())
            .find(|word| word.eq_ignore_ascii_case(&value))
            .copied()
            .or(named);
        match word {
            Some(word) => Some((setting, word.to_owned())),
            None if setting.name == WORK_GOES_TO => {
                GoesTo::said(&value).map(|to| (setting, to.to_string()))
            }
            None => level().then_some((setting, value)),
        }
    }

    /// Whether `args` (`{name, value}`) name a value that only the person may set, in the app.
    pub fn is_in_the_app(args: &Value) -> bool {
        let (name, value) = (args["name"].as_str(), args["value"].as_str());
        SETTINGS.iter().any(|setting| {
            Some(setting.name) == name
                && (setting.in_app.iter())
                    .any(|word| value.is_some_and(|value| word.eq_ignore_ascii_case(value)))
        })
    }

    /// Every value it takes, as the model is told them.
    fn takes(&self) -> String {
        let mut words: Vec<String> = match self.name {
            LANGUAGE => LANGUAGES
                .iter()
                .map(|(code, language)| format!("{code} ({language})"))
                .collect(),
            _ => (self.words.iter().chain(self.in_app))
                .map(|word| (*word).to_owned())
                .collect(),
        };
        if self.level {
            words.push("0 to 100".to_owned());
        }
        if self.name == WORK_GOES_TO {
            words
                .push("a computer as your status names it (\"office\", \"computer 2\")".to_owned());
            words.push("one agent on it (\"claude on office\")".to_owned());
        }
        words.join(", ")
    }

    /// The tool's line for the model.
    pub fn description() -> String {
        let each: Vec<String> = SETTINGS
            .iter()
            .map(|setting| {
                let (name, about) = (setting.name, setting.about);
                format!("\"{name}\": {about}. Values: {}.", setting.takes())
            })
            .collect();
        format!(
            "Change one of your settings, only when a person asks for it. You are told what it is \
             then. {}",
            each.join(" ")
        )
    }

    /// The tool's inputs.
    pub fn parameters() -> Value {
        let names: Vec<&str> = SETTINGS.iter().map(|setting| setting.name).collect();
        json!({"type": "object", "properties": {
                   "name": {"type": "string", "enum": names},
                   "value": {"type": "string"}},
               "required": ["name", "value"]})
    }
}

/// A computer that work is to go to, by the name [`crate::computers()`] gives it, and the agent on it
/// when one was named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoesTo {
    pub agent: Option<String>,
    pub computer: String,
}

impl GoesTo {
    /// Where one piece of work was asked to go, as `status` names it: the robot itself, or one of
    /// the computers. None when it names neither.
    pub fn place(value: &str) -> Option<String> {
        match value.trim().eq_ignore_ascii_case(crate::ROBOT) {
            true => Some(crate::ROBOT.to_owned()),
            false => Self::said(value).map(|to| to.to_string()),
        }
    }

    /// `office`, `computer 2`, or either with an agent before it (`claude on office`).
    pub fn said(value: &str) -> Option<Self> {
        let value = value.trim().to_ascii_lowercase();
        let (agent, computer) = match value.split_once(" on ") {
            Some((agent, computer)) => (Some(agent), computer),
            None => (None, value.as_str()),
        };
        let numbered = |computer: &str| {
            let number = computer.strip_prefix("computer ");
            number.is_some_and(|number| {
                (1..=3).contains(&number.len()) && number.bytes().all(|byte| byte.is_ascii_digit())
            })
        };
        (agent.is_none_or(is_word) && (computer == OFFICE || numbered(computer))).then(|| Self {
            agent: agent.map(str::to_owned),
            computer: computer.to_owned(),
        })
    }
}

impl std::fmt::Display for GoesTo {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.agent {
            Some(agent) => write!(out, "{agent} on {}", self.computer),
            None => out.write_str(&self.computer),
        }
    }
}

/// One of the settings `pai-setup settings` keeps, asked for a person's line (`voice/set`, contract 0.167).
/// Private, as it names who may ask.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceSetRequest {
    /// The line it was asked in.
    pub line: String,
    /// One of [`SETTINGS`] that is [`SettingOwner::Voice`]'s.
    pub name: String,
    /// The value, as the table has it.
    pub value: String,
}

impl VoiceSetRequest {
    pub const SERVICE: &str = "voice/set";
    pub const STEM: &str = "pai_msgs/VoiceSet";
    pub const TYPE: &str = "pai_msgs/VoiceSetRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "voice/set/request";
    /// Its one asker, as the kernel names it.
    pub const CALLERS: &'static [Writer] = &[Writer::new("pai-act.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        crate::brain_v3::check_id("line", &self.line)?;
        match Setting::asked(&json!({"name": self.name, "value": self.value})) {
            Some((setting, value))
                if setting.owner == SettingOwner::Voice && value == self.value =>
            {
                Ok(())
            }
            _ => crate::invalid("no setting it keeps, or not a value it takes".into()),
        }
    }
}

/// `voice/set`'s answer, once the setting is kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceSetReply {
    /// What it is now.
    pub value: String,
    /// False when it was so already.
    pub changed: bool,
    /// What more the person will notice, in fixed words for the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl VoiceSetReply {
    pub const TYPE: &str = "pai_msgs/VoiceSetReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "voice/set/reply";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_takes_its_own_values_alone() {
        let asked = |name: &str, value: Value| {
            Setting::asked(&json!({"name": name, "value": value}))
                .map(|(setting, value)| (setting.owner, value))
        };
        for (name, value, owner, word) in [
            ("volume", json!("louder"), SettingOwner::Volume, "louder"),
            ("volume", json!("40"), SettingOwner::Volume, "40"),
            ("volume", json!(100), SettingOwner::Volume, "100"),
            ("usage_reports", json!("off"), SettingOwner::Cloud, "off"),
            ("watching_desk", json!("on"), SettingOwner::Voice, "on"),
            // A language by its code, or as a person says it.
            ("language", json!("es"), SettingOwner::Voice, "es"),
            ("language", json!("Spanish"), SettingOwner::Voice, "es"),
            ("voice", json!("brian"), SettingOwner::Voice, "Brian"),
            ("speech_speed", json!("slow"), SettingOwner::Voice, "slow"),
            (
                "speech_speed",
                json!("normal"),
                SettingOwner::Voice,
                "normal",
            ),
            ("speech_speed", json!("fast"), SettingOwner::Voice, "fast"),
            ("work_goes_to", json!("robot"), SettingOwner::Tasks, "robot"),
            (
                "tell_others_i_was_here",
                json!("no"),
                SettingOwner::Eyes,
                "no",
            ),
            (
                "work_goes_to",
                json!("office"),
                SettingOwner::Tasks,
                "office",
            ),
            (
                "work_goes_to",
                json!("Claude on computer 2"),
                SettingOwner::Tasks,
                "claude on computer 2",
            ),
        ] {
            assert_eq!(asked(name, value), Some((owner, word.to_owned())), "{name}");
        }
        for (name, value) in [
            ("volume", json!("101")),
            ("volume", json!("+5")),
            ("volume", json!(-1)),
            ("volume", json!("off")),
            // The bus can stop the reports, never start them.
            ("usage_reports", json!("on")),
            ("usage_reports", json!("0")),
            ("watching_desk", json!("40")),
            ("language", json!("Klingon")),
            ("voice", json!("a woman's")),
            ("speech_speed", json!(100)),
            ("speech_speed", json!("louder")),
            // A computer is never named by its own name, which status doesn't tell.
            ("work_goes_to", json!("Ana's Mac")),
            ("work_goes_to", json!("claude on robot")),
            ("work_goes_to", json!("computer ")),
            ("tell_others_i_was_here", json!("off")),
            ("sleep", json!("on")),
        ] {
            assert_eq!(asked(name, value.clone()), None, "{name} {value}");
        }
        // Asked for all the same, it is told whose it is ([`Setting::is_in_the_app`]).
        for (name, value, in_app) in [
            ("usage_reports", json!("on"), true),
            ("usage_reports", json!("off"), false),
            ("usage_reports", json!("maybe"), false),
            ("usage_reports", json!(1), false),
            ("watching_desk", json!("on"), false),
        ] {
            let args = json!({"name": name, "value": value});
            assert_eq!(Setting::is_in_the_app(&args), in_app, "{args}");
        }
        let more = json!({"name": "volume", "value": "louder", "by": "3"});
        assert_eq!(Setting::asked(&more), None);
    }

    /// A setting is changed for a person's line alone: never by the thinking, a skill's run, or a
    /// talk nobody asked for.
    #[test]
    fn only_a_persons_line_changes_a_setting() {
        let ask = |from: &str, asked_by: Option<&str>, value: &str| {
            let mut ask = json!({"id": "s-1", "at_us": 5, "cause": "l-1", "from": from,
                "action": {"kind": "call", "what": SET_SETTING,
                           "args": {"name": "usage_reports", "value": value}}});
            if let Some(line) = asked_by {
                ask["asked_by"] = json!(line);
            }
            let ask: crate::ActRequest = serde_json::from_value(ask).unwrap();
            ask.check().is_ok()
        };
        assert!(ask("talk", Some("l-1"), "off"));
        assert!(!ask("talk", None, "off"));
        assert!(!ask("thought", Some("l-1"), "off"));
        assert!(!ask("skill", Some("l-1"), "off"));
        assert!(!ask("talk", Some("l-1"), "on"));
    }

    #[test]
    fn the_model_is_told_of_each_setting() {
        let told = Setting::description();
        for setting in &SETTINGS {
            assert!(told.contains(&format!("\"{}\": ", setting.name)));
            for word in setting.words {
                assert!(told.contains(word), "{word}");
            }
        }
    }
}
