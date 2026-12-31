//! `skills/turn` (contract 0.296): a skill turned off, on again, or off until tomorrow for a person who said so, and
//! how it stands. `pai-act` asks it of `pai-skills`, which keeps it.
use crate::{Invalid, invalid};
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// The call on `act/ask` that asks it.
pub const TURN_SKILLS: &str = "turn_skills";

/// How a skill stands, and what it is turned to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillTurn {
    On,
    /// Until somebody turns it on again.
    Off,
    /// None of it until tomorrow morning.
    OffUntilTomorrow,
}

impl SkillTurn {
    /// The words the model may write.
    pub const WORDS: [&'static str; 3] = ["off", "on", "off_until_tomorrow"];
}

/// The skills a person means, and what they want of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillsTurnRequest {
    pub skills: Vec<String>,
    /// Left out, nothing changes: they asked how it stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<SkillTurn>,
}

impl SkillsTurnRequest {
    pub const SERVICE: &str = "skills/turn";
    pub const STEM: &str = "pai_msgs/SkillsTurn";
    pub const TYPE: &str = "pai_msgs/SkillsTurnRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "skills/turn/request";
    /// No app turns a skill: a person says it, or uses the switch in the app.
    pub const PRIVATE: bool = true;
    /// The most skills named in one ask.
    pub const MOST: usize = 64;
    /// Its one asker, as the kernel names it.
    pub const CALLERS: &'static [Writer] = &[Writer::new("pai-act.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// The ask in a call's arguments, if they are one.
    pub fn of(args: &Value) -> Option<Self> {
        let ask: Self = serde_json::from_value(args.clone()).ok()?;
        ask.check().is_ok().then_some(ask)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.skills.is_empty() || self.skills.len() > Self::MOST {
            return invalid(format!("1 to {} skills", Self::MOST));
        }
        self.skills
            .iter()
            .try_for_each(|skill| crate::brain_v3::check_skill(skill))
    }
}

/// A single skill's switch at the time of a person's request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillSwitch {
    pub thing: String,
    pub was: SkillTurn,
    pub now: SkillTurn,
    /// Whether this state was saved or verified. Omitted for a snooze or unknown storage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<bool>,
}

/// How each of them stands now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsTurnReply {
    pub skills: BTreeMap<String, SkillTurn>,
    /// The switch request's outcome. Absent for reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<crate::Effect>,
    /// One entry per switch asked for, including any already in that state. Absent for reads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<SkillSwitch>,
    /// Saving failed. The change holds until restart or a new choice.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub until_restart: bool,
}

impl SkillsTurnReply {
    pub const TYPE: &str = "pai_msgs/SkillsTurnReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "skills/turn/reply";
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &'static [Writer] = &[Writer::new("pai-skills.service", "pai")];
    /// Refused, and nothing is changed: no such skill is loaded.
    pub const NO_SKILL: &str = "no_skill";
    /// Refused, and nothing is changed: one of them is part of the robot itself.
    pub const PART_OF_THE_ROBOT: &str = "part_of_the_robot";
    /// Refused, and nothing is changed: it is a warning, which a passing "stop" must not silence. Whoever wants it off turns
    /// it off in the app. Named with others it stays on, and they are turned.
    pub const ONLY_IN_THE_APP: &str = "a_warning_is_turned_off_only_in_the_app";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_ask_names_skills_and_what_they_want_of_them_or_only_asks() {
        const { assert!(SkillsTurnRequest::PRIVATE) };
        let of = |args: Value| SkillsTurnRequest::of(&args);
        assert_eq!(
            of(json!({"skills": ["sip-of-water"]})).unwrap().to,
            None,
            "asked whether it is on"
        );
        for word in SkillTurn::WORDS {
            let ask = json!({"skills": ["sip-of-water", "sit-back"], "to": word});
            assert_eq!(json!(of(ask.clone()).unwrap()), ask);
        }
        let many = vec!["sit-back"; SkillsTurnRequest::MOST + 1];
        for wrong in [
            json!({}),
            json!({"skills": []}),
            json!({"skills": many}),
            json!({"skills": ["Sip of water"]}),
            json!({"skills": ["sit-back"], "to": "quieter"}),
            json!({"skills": ["sit-back"], "why": "tired of it"}),
        ] {
            assert_eq!(of(wrong.clone()), None, "{wrong}");
        }
    }

    /// As a setting is: for what a person said, never for a program's own wish.
    #[test]
    fn only_a_persons_line_turns_a_skill() {
        let ask = |from: &str, asked_by: Option<&str>, args: Value| {
            let mut ask = json!({"id": "s-1", "at_us": 5, "cause": "l-1", "from": from,
                "action": {"kind": "call", "what": TURN_SKILLS, "args": args}});
            if let Some(line) = asked_by {
                ask["asked_by"] = json!(line);
            }
            serde_json::from_value::<crate::ActRequest>(ask)
                .unwrap()
                .check()
                .is_ok()
        };
        let off = || json!({"skills": ["sip-of-water"], "to": "off"});
        assert!(ask("talk", Some("l-1"), off()));
        assert!(!ask("talk", None, off()));
        assert!(!ask("thought", Some("l-1"), off()));
        assert!(!ask("skill", Some("l-1"), off()));
        assert!(!ask("talk", Some("l-1"), json!({"skills": []})));
    }
}
