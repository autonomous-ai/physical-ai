//! Three of the parts of what the lamp knows (contract 0.609): whom it knows, today with the days before, and what it can do. What memory and the skills say
//! of it themselves, without what is no news to a reader of the parts: memory's mark of a forget, which the part has as `forgot_us`.
use crate::memory_asked::Asked;
use crate::memory_told::{Chapter, LastLine, MemoryOfPerson, MemoryToday, MemoryWeek, WeekDay};
use crate::{SkillListed, SkillRest, SkillStart, SkillTakes, SkillTurn};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

/// One skill: what of [`SkillListed`] stays so however it stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanDo {
    pub skill: String,
    pub does: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_itself: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starts: Vec<SkillStart>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub page: bool,
    /// Whether anybody can turn it off: not one that is part of the lamp itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub turns: bool,
    /// The names `skills/run` takes in `args.on`, by the alphabet, those that are off now among them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    /// Those of its steps with a switch of their own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<CanKind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<SkillTakes>,
}

/// One kind of a skill, as [`crate::SkillKindListed`] has it, without how it stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanKind {
    pub kind: String,
    /// The name that `skills/turn` takes for it alone.
    pub skill: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<String>,
}

impl WorldCan {
    pub const PART: &str = "can";

    pub fn of(skills: &[SkillListed]) -> Self {
        let own = |one: &SkillListed| {
            let mut steps = one.on.clone();
            // One with a single step has nothing to choose and says none.
            steps.extend(one.kinds.iter().map(|kind| kind.kind.clone()));
            steps.sort();
            steps.dedup();
            CanDo {
                skill: one.skill.clone(),
                does: one.does.clone(),
                when: one.when.clone(),
                by_itself: one.by_itself.clone(),
                starts: one.starts.clone(),
                asked: one.asked,
                page: one.page,
                turns: one.turned.is_some(),
                steps,
                kinds: (one.kinds.iter())
                    .map(|kind| CanKind {
                        kind: kind.kind.clone(),
                        skill: kind.skill.clone(),
                        seen: kind.seen.clone(),
                        does: kind.does.clone(),
                    })
                    .collect(),
                takes: one.takes.clone(),
            }
        };
        Self {
            skills: skills.iter().map(own).collect(),
        }
    }
}

/// How a skill stands now (`signals.now.skills`, contract 0.609), as far as there is anything to say of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillNow {
    /// If it isn't on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned: Option<SkillTurn>,
    /// Those of its kinds that aren't on, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kinds: BTreeMap<String, SkillTurn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<SkillRest>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub camera_waits: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub did_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub did_parts: Vec<(crate::DidWhat, crate::Went)>,
}

impl SkillNow {
    /// By name, each that isn't just on, awake and never run.
    pub fn of(skills: &[SkillListed]) -> BTreeMap<String, Self> {
        let off = |turned: SkillTurn| (turned != SkillTurn::On).then_some(turned);
        (skills.iter())
            .map(|one| {
                let kinds = one.kinds.iter();
                let now = Self {
                    turned: one.turned.and_then(off),
                    kinds: kinds
                        .filter_map(|kind| Some((kind.kind.clone(), off(kind.turned)?)))
                        .collect(),
                    rest: one.rest.clone(),
                    camera_waits: one.camera_waits,
                    did_ms: one.did_ms,
                    did_parts: one.did_parts.clone(),
                };
                (one.skill.clone(), now)
            })
            .filter(|(_, now)| *now != Self::default())
            .collect()
    }
}
