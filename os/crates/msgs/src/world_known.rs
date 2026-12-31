//! Three of the parts of what the lamp knows (contract 0.609): whom it knows, today with the days before, and what it can do. What memory and the skills say
//! of it themselves, without what is no news to a reader of the parts: memory's mark of a forget, which the part has as `forgot_us`.
use crate::memory_asked::Asked;
use crate::memory_told::{Chapter, LastLine, MemoryOfPerson, MemoryToday, MemoryWeek, WeekDay};
use crate::{SkillListed, SkillTakes};
use serde::{Deserialize, Serialize};

/// `known/<id>`: one person, as [`MemoryOfPerson`] has them. There is none of somebody of whom nothing is known.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldKnown {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub owner: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub may_have_set_up: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub week: Option<Chapter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last: Vec<LastLine>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asked: Vec<Asked>,
}

impl WorldKnown {
    /// The part of the person memory knows by `id`.
    pub fn part(id: &str) -> String {
        format!("{}{id}", crate::WorldPart::KNOWN)
    }
}

impl From<MemoryOfPerson> for WorldKnown {
    fn from(of: MemoryOfPerson) -> Self {
        let MemoryOfPerson {
            name,
            owner,
            may_have_set_up,
            about,
            week,
            last,
            asked,
            forgot: _,
        } = of;
        Self {
            name,
            owner,
            may_have_set_up,
            about,
            week,
            last,
            asked,
        }
    }
}

/// `today`: the lamp's own page of the day, what the room asked of it, and its pages of the days before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldToday {
    /// The local day, `YYYY-MM-DD`.
    pub day: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asked: Vec<Asked>,
    /// The oldest first, today not among them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub days: Vec<WeekDay>,
}

impl WorldToday {
    pub const PART: &str = "today";

    pub fn of(today: MemoryToday, week: MemoryWeek) -> Self {
        let MemoryToday {
            day,
            text,
            asked,
            forgot: _,
        } = today;
        Self {
            day,
            text,
            asked,
            days: week.days,
        }
    }
}

/// `can`: every skill on the lamp by its author's own words, which stay the same however it stands: whether it is on, waits for the camera or when it last ran
/// is none of this.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldCan {
    pub skills: Vec<CanDo>,
}

/// One skill: the fields of [`SkillListed`] that its author wrote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanDo {
    pub skill: String,
    pub does: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_itself: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub page: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<SkillTakes>,
}

impl WorldCan {
    pub const PART: &str = "can";

    pub fn of(skills: Vec<SkillListed>) -> Self {
        let own = |one: SkillListed| CanDo {
            skill: one.skill,
            does: one.does,
            when: one.when,
            by_itself: one.by_itself,
            asked: one.asked,
            page: one.page,
            takes: one.takes,
        };
        Self {
            skills: skills.into_iter().map(own).collect(),
        }
    }
}
