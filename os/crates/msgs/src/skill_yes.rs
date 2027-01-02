//! What an installed skill needs its owner's yes for, and that yes or no (`control/skill_yes`): `pai-control`
//! keeps it, for exactly the files the skill has then, and `pai-mind` alone asks for it, after it has asked the
//! owner. What somebody is told of a skill comes from here and never from the skill's own words.
use crate::{Invalid, invalid};
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};

/// The service, private: its answer is what a grant is given for.
pub const SKILL_YES: &str = "control/skill_yes";
pub const SKILL_YES_TYPE: &str = "pai_msgs/ControlSkillYes";
pub const SKILL_YES_CALLERS: &[Writer] = &[Writer::new("pai-mind.service", "pai")];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum SkillYesAsk {
    /// What stands in the way of a run of `skill` now ([`SkillNeeds`]).
    Needs { skill: String },
    /// What the owner said to it. `sha256` is the one their question was asked by ([`SkillNeeds::sha256`]): with
    /// other files by now nothing is kept, and it is refused `changed`.
    Said {
        skill: String,
        sha256: String,
        yes: bool,
    },
    /// The owner has heard the question about `skill` with these files: it is put to them by itself no more.
    Heard { skill: String, sha256: String },
}

/// A skill that wanted to start by itself and may not yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillWaits {
    pub skill: String,
    /// The files it has now.
    pub sha256: String,
}

/// The skills that wanted to start by themselves, wait for their owner's yes, and whose owner hasn't been asked
/// (`control/skills_waiting`): names alone. Asked for by somebody, a skill is asked about then, and isn't here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsWaiting {
    pub skills: Vec<SkillWaits>,
}

impl SkillsWaiting {
    pub const TYPE: &str = "pai_msgs/SkillsWaiting";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "control/skills_waiting";
    pub const WRITERS: &'static [Writer] = &[Writer::new("pai-control.service", "pai")];

    /// Kept, and said when it changes.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }
}

/// The topic of the skills that wait for a yes.
pub fn skill_yes_topics() -> Vec<(&'static str, Declaration)> {
    vec![(SkillsWaiting::TOPIC, SkillsWaiting::declaration())]
}

impl SkillYesAsk {
    pub fn check(&self) -> Result<(), Invalid> {
        let (Self::Needs { skill } | Self::Said { skill, .. } | Self::Heard { skill, .. }) = self;
        if skill.is_empty() || skill.len() > 64 {
            return invalid("skill: a skill's name".into());
        }
        match self {
            Self::Said { sha256, .. } | Self::Heard { sha256, .. }
                if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) =>
            {
                invalid("sha256: 64 hex digits".into())
            }
            _ => Ok(()),
        }
    }
}

/// How a skill stands with its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillStands {
    /// It needs no yes, or has one for the files it has now.
    Free,
    /// Nobody has said yes to it.
    Waiting,
    /// It had a yes, for other files or for less.
    Changed,
    /// The owner said no to these very files.
    Refused,
}

/// What stands in the way of a skill's run, and all that a yes would give it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillNeeds {
    pub stands: SkillStands,
    /// Each thing it may do then, in words that go on from "it". Empty when it is free, and for one whose script
    /// needs nothing of the lamp.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub may: Vec<String>,
    /// The files it has now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

impl SkillNeeds {
    pub fn free() -> Self {
        Self {
            stands: SkillStands::Free,
            may: Vec::new(),
            sha256: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_ask_names_one_skill_and_its_files() {
        let read = |ask: serde_json::Value| serde_json::from_value::<SkillYesAsk>(ask);
        let sha256 = "a".repeat(64);
        let said = json!({"op": "said", "skill": "photo-booth", "sha256": sha256, "yes": true});
        assert_eq!(read(said).unwrap().check(), Ok(()));
        let needs = read(json!({"op": "needs", "skill": "photo-booth"})).unwrap();
        assert_eq!(needs.check(), Ok(()));
        let short = json!({"op": "said", "skill": "photo-booth", "sha256": "a", "yes": true});
        assert!(read(short).unwrap().check().is_err());
        assert!(
            read(json!({"op": "needs", "skill": ""}))
                .unwrap()
                .check()
                .is_err()
        );
        assert!(read(json!({"op": "needs", "skill": "x", "yes": true})).is_err());
        let free = json!(SkillNeeds::free());
        assert_eq!(free, json!({"stands": "free"}));
    }
}
