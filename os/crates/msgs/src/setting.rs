//! What a person can change by asking the lamp (`set_setting {name, value}`, contract 0.167): each
//! setting's name, the values it takes and whose it is. `pai-mind` offers this table to its model,
//! and `pai-act` asks each one's own program; both read it here, so neither keeps a list.
use serde_json::{Value, json};

/// The tool's name.
pub const SET_SETTING: &str = "set_setting";

/// Whose a setting is: the program that changes it and says what it is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingOwner {
    /// `pai-actions`, on `actions/call`.
    Actions,
    /// `pai-cloud`, on `reports/request`; `reports/state` says what came of it.
    Cloud,
    /// `pai-voice`, on `consent/ask`: it keeps the lamp's yeses.
    Voice,
}

/// One setting.
#[derive(Debug, PartialEq, Eq)]
pub struct Setting {
    pub name: &'static str,
    pub owner: SettingOwner,
    /// The words it takes.
    pub words: &'static [&'static str],
    /// It takes a whole number from 0 to 100 too.
    pub level: bool,
    /// The model's line on it.
    pub about: &'static str,
}

/// The lamp's own volume.
pub const VOLUME: &str = "volume";
/// The health and crash reports to the company. They can only be stopped here: turning them on is
/// the app's, by the person's own tap.
pub const REPORTS: &str = "reports";
/// Whether the lamp looks at what the people here do, and at their faces.
pub const WATCHING_DESK: &str = "watching_desk";

pub const SETTINGS: [Setting; 3] = [
    Setting {
        name: VOLUME,
        owner: SettingOwner::Actions,
        words: &["louder", "quieter", "mute", "unmute"],
        level: true,
        about: "your own voice: \"louder\" or \"quieter\" for a step (\"speak up\", \"turn \
                yourself down\"), \"mute\", \"unmute\", or a level from 0 to 100. \"Softer\" alone, \
                and turning the light up or down, are your light",
    },
    Setting {
        name: REPORTS,
        owner: SettingOwner::Cloud,
        words: &["off"],
        level: false,
        about: "the health and crash reports you send to Autonomous: \"off\" stops them and \
                deletes what was waiting. They are turned on in the app alone",
    },
    Setting {
        name: WATCHING_DESK,
        owner: SettingOwner::Voice,
        words: &["on", "off"],
        level: false,
        about: "whether you look at the people here: \"off\" for \"stop looking at me\" or \"stop \
                watching\", and you see no more pictures of the room until someone asks for \"on\". \
                Your head may still turn to a voice. Turning your head away is a move",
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
        (setting.words.contains(&value.as_str()) || level()).then_some((setting, value))
    }

    /// The tool's line for the model.
    pub fn description() -> String {
        let each: Vec<String> = SETTINGS
            .iter()
            .map(|setting| format!("\"{}\": {}.", setting.name, setting.about))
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
            ("volume", json!("louder"), SettingOwner::Actions, "louder"),
            ("volume", json!("40"), SettingOwner::Actions, "40"),
            ("volume", json!(100), SettingOwner::Actions, "100"),
            ("reports", json!("off"), SettingOwner::Cloud, "off"),
            ("watching_desk", json!("on"), SettingOwner::Voice, "on"),
        ] {
            assert_eq!(asked(name, value), Some((owner, word.to_owned())), "{name}");
        }
        for (name, value) in [
            ("volume", json!("101")),
            ("volume", json!("+5")),
            ("volume", json!(-1)),
            ("volume", json!("off")),
            // The bus can stop the reports, never start them.
            ("reports", json!("on")),
            ("reports", json!("0")),
            ("watching_desk", json!("40")),
            ("sleep", json!("on")),
        ] {
            assert_eq!(asked(name, value.clone()), None, "{name} {value}");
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
                           "args": {"name": "reports", "value": value}}});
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
                assert!(told.contains(&format!("\"{word}\"")), "{word}");
            }
        }
    }
}
