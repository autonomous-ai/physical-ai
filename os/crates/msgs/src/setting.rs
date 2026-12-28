//! What a person can change by asking the lamp (`set_setting {name, value}`, contract 0.167): each
//! setting's name, the values it takes and whose it is. `pai-mind` offers this table to its model,
//! and `pai-act` asks each one's own program; both read it here, so neither keeps a list.
use crate::Invalid;
use crate::chosen_voice::ELEVENLABS_VOICES;
use crate::computers::{ROBOT, place_named};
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
    /// What it is about, as a model is told what it was and is ([`crate::Change`]).
    pub thing: &'static str,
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

/// From when to when the lamp is quiet each night: its owner's quiet hours (`/etc/pai/setup/quiet-hours`).
pub const QUIET_AT_NIGHT: &str = "quiet_at_night";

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

pub const SETTINGS: [Setting; 9] = [
    Setting {
        name: VOLUME,
        thing: "your volume",
        owner: SettingOwner::Volume,
        words: &["louder", "quieter", "mute", "unmute"],
        in_app: &[],
        level: true,
        about: "how loud you speak. Louder and quieter go up and down one step. A number is the final \
                level out of 100. For a change by an amount, go from your current level. With mute or \
                level 0 nobody can hear you at all until somebody unmutes you. \"Softer\" alone, and \
                turning the light up or down, are your light",
    },
    Setting {
        name: REPORTS,
        thing: "your health and crash reports to Autonomous",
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
        thing: "your looking at the people here",
        owner: SettingOwner::Voice,
        words: &["on", "off"],
        in_app: &[],
        level: false,
        about: "whether you look at the people here by yourself: \"off\" for \"stop looking at me\" \
                or \"stop watching\", and you take no pictures of your own until someone asks for \
                \"on\". One that a person asks for, as with \"what is this?\", you still take. None \
                at all are taken while the slide over your camera is shut or you are muted. \
                Your head may still turn to a voice. Turning your head away is a move",
    },
    Setting {
        name: LANGUAGE,
        thing: "the language you speak",
        owner: SettingOwner::Voice,
        words: &CODES,
        in_app: &[],
        level: false,
        about: "the language you speak from now on, only when asked for that. To say one thing in \
                another language, just say it",
    },
    Setting {
        name: SPEECH_SPEED,
        thing: "how fast you speak",
        owner: SettingOwner::Voice,
        words: &SPEECH_SPEEDS,
        in_app: &[],
        level: false,
        about: "how fast you speak. For slower or faster speech set this before answering. Your words alone cannot change the pace",
    },
    Setting {
        name: VOICE,
        thing: "the voice you speak in",
        owner: SettingOwner::Voice,
        words: &VOICES,
        in_app: &[],
        level: false,
        about: "which of your voices you speak in from now on, never how loud or how fast. Asked \
                for another voice and no name, offer two or three of these first",
    },
    Setting {
        name: QUIET_AT_NIGHT,
        thing: "when you are quiet at night",
        owner: SettingOwner::Voice,
        words: &["off"],
        in_app: &[],
        level: false,
        about: "every night from one time to another your light and your voice stay low, and you say nothing by \
                yourself. Also when they tell you when they sleep and want you quiet then: this and not from_now_on. \"off\" for no such night at all, not for tonight alone: for more light or a louder voice \
                tonight change just that. With no times said, ask them, or offer 22:00 to 07:00",
    },
    Setting {
        name: WORK_GOES_TO,
        thing: "who does the work they hand over",
        owner: SettingOwner::Tasks,
        words: &[ROBOT],
        in_app: &[],
        level: false,
        about: "who does the work they hand over from now on, when they name nobody: \"robot\" for \
                yourself, or a computer of theirs. Read your status first for which there are",
    },
    Setting {
        name: TELL_OTHERS,
        thing: "whether you may tell others that they came by",
        owner: SettingOwner::Eyes,
        words: &["yes", "no"],
        in_app: &[],
        level: false,
        about: "whether you may tell others that the person asking came by: \"no\" for \"don't tell \
                anyone I was here\". It is theirs alone, never for somebody else, and only about their \
                having been here: anything else they want kept from others is from_now_on",
    },
];

/// Two different times of the day, `HH:MM-HH:MM`.
fn is_from_to(value: &str) -> bool {
    let time = |at: &str| {
        let two = |part: &str, most: u8| {
            part.len() == 2
                && part.bytes().all(|b| b.is_ascii_digit())
                && part.parse::<u8>().is_ok_and(|n| n <= most)
        };
        at.split_once(':')
            .is_some_and(|(hour, minute)| two(hour, 23) && two(minute, 59))
    };
    (value.split_once('-')).is_some_and(|(from, to)| time(from) && time(to) && from != to)
}

impl Setting {
    /// What the setting `name` was and is, in the words it takes.
    pub fn change(name: &str, was: &str, now: &str) -> Option<crate::Change> {
        let setting = SETTINGS.iter().find(|setting| setting.name == name)?;
        Some(crate::Change::of(setting.thing, was, now))
    }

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
                place_named(&value).map(|place| (setting, place))
            }
            None if setting.name == QUIET_AT_NIGHT => {
                is_from_to(&value).then_some((setting, value))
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
        if self.name == QUIET_AT_NIGHT {
            // "Half past ten to half past six" was kept as 22:30-18:30, 3 times of 6 (28 Dec).
            words.push(
                "the two times as \"22:00-07:00\": when they go to sleep and when they get up, a quarter to six is 05:45 unless \
                 they sleep by day"
                    .to_owned(),
            );
        }
        if self.name == WORK_GOES_TO {
            words.push("a computer as your status names it".to_owned());
            words.push("one agent on it (\"claude on\" and its name)".to_owned());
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
    /// What it was, where its keeper knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// False when it was so already.
    pub changed: bool,
    /// What more the person will notice, in fixed words for the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl VoiceSetReply {
    /// Facts for answering questions about desk watching and pictures.
    pub const DESK_NOTE: &str = "You glance over now and then to notice meals, drinks, \
        how they sit and their expression. With extra noticing on you can also notice \
        breaks, yawns, stretches, celebrations and what they work on. You keep none of the pictures.";

    /// What "off" leaves: whoever asks to be looked at no more is told what is still taken, and what shuts the eyes.
    pub const DESK_OFF_NOTE: &str = "You take no pictures by yourself now. When a person asks \
        about something to be seen, you still take that one. None at all are taken while the slide \
        over your camera is shut or you are muted.";

    /// What it does with pictures once its watching is `on`, or off.
    pub fn desk_note(on: bool) -> &'static str {
        if on {
            Self::DESK_NOTE
        } else {
            Self::DESK_OFF_NOTE
        }
    }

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
            ("quiet_at_night", json!("Off"), SettingOwner::Voice, "off"),
            (
                "quiet_at_night",
                json!("23:00-08:00"),
                SettingOwner::Voice,
                "23:00-08:00",
            ),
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
                json!(" Claude on Ana's Mac"),
                SettingOwner::Tasks,
                "Claude on Ana's Mac",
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
            ("quiet_at_night", json!("on")),
            ("quiet_at_night", json!("22:00-22:00")),
            ("quiet_at_night", json!("10pm-7am")),
            ("quiet_at_night", json!("22:00-24:00")),
            // Which computers there are, `pai-tasks` says; this can be none's name.
            ("work_goes_to", json!(" ")),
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
