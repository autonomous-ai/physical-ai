//! Three of the parts of what the lamp knows (contract 0.609): whom it knows, today with the days before, and what it can do. What memory and the skills say
//! of it themselves, without what is no news to a reader of the parts: memory's mark of a forget, which the part has as `forgot_us`.
use crate::memory_asked::Asked;
use crate::memory_told::{Chapter, LastLine, MemoryOfPerson, MemoryToday, MemoryWeek, WeekDay};
use crate::{SkillListed, SkillRest, SkillStart, SkillTakes, SkillTurn};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `known/<id>`: one person, as [`MemoryOfPerson`] has them. None means that the world can't say, and memory is asked.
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

impl From<WorldKnown> for MemoryOfPerson {
    fn from(of: WorldKnown) -> Self {
        let WorldKnown {
            name,
            owner,
            may_have_set_up,
            about,
            week,
            last,
            asked,
        } = of;
        Self {
            name,
            owner,
            may_have_set_up,
            about,
            week,
            last,
            asked,
            forgot: String::new(),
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
    /// As [`MemoryWeek::earlier`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<WeekDay>,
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
            earlier: week.earlier,
        }
    }

    /// Memory's two pages again, without its mark of a forget.
    pub fn pages(self) -> (MemoryToday, MemoryWeek) {
        let forgot = String::new;
        let today = MemoryToday {
            day: self.day,
            text: self.text,
            asked: self.asked,
            forgot: forgot(),
        };
        let week = MemoryWeek {
            days: self.days,
            earlier: self.earlier,
            forgot: forgot(),
        };
        (today, week)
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
    /// It reaches one of the owner's linked accounts (contract 0.578, and here with it): the talk's to start, for what somebody said, and never the thinking's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub account: bool,
    /// Whether anybody can turn it off: not one that is part of the lamp itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub turns: bool,
    /// The names `skills/run` takes in `args.on`, in its author's order, those that are off now among them.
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
        let own = |one: &SkillListed| CanDo {
            skill: one.skill.clone(),
            does: one.does.clone(),
            when: one.when.clone(),
            by_itself: one.by_itself.clone(),
            starts: one.starts.clone(),
            asked: one.asked,
            page: one.page,
            account: one.account,
            turns: one.turned.is_some(),
            steps: one.steps.clone(),
            kinds: (one.kinds.iter())
                .map(|kind| CanKind {
                    kind: kind.kind.clone(),
                    skill: kind.skill.clone(),
                    seen: kind.seen.clone(),
                    does: kind.does.clone(),
                })
                .collect(),
            takes: one.takes.clone(),
        };
        Self {
            skills: skills.iter().map(own).collect(),
        }
    }

    /// The skills as `skills/brief` lists them, put together again from this and how each stands `now`. What neither says stays out: where a page shows
    /// it and its set time.
    pub fn listed(&self, now: &BTreeMap<String, SkillNow>) -> Vec<SkillListed> {
        let one = |can: &CanDo| {
            let stands = now.get(&can.skill).cloned().unwrap_or_default();
            // Which steps may come now, as `pai-skills` has it: each but those whose own switch is off.
            let off = |step: &&String| {
                (stands.kinds.get(*step)).is_some_and(|turned| *turned != SkillTurn::On)
            };
            let on = can.steps.iter().filter(|step| !off(step)).cloned();
            let kinds = can.kinds.iter().map(|kind| crate::SkillKindListed {
                kind: kind.kind.clone(),
                skill: kind.skill.clone(),
                turned: (stands.kinds.get(&kind.kind).copied()).unwrap_or(SkillTurn::On),
                seen: kind.seen.clone(),
                does: kind.does.clone(),
            });
            SkillListed {
                skill: can.skill.clone(),
                section: None,
                does: can.does.clone(),
                when: can.when.clone(),
                by_itself: can.by_itself.clone(),
                starts: can.starts.clone(),
                asked: can.asked,
                page: can.page,
                account: can.account,
                did_ms: stands.did_ms,
                did_parts: stands.did_parts.clone(),
                schedule: None,
                camera_waits: stands.camera_waits,
                turned: can.turns.then(|| stands.turned.unwrap_or(SkillTurn::On)),
                rest: stands.rest.clone(),
                steps: can.steps.clone(),
                on: on.collect(),
                kinds: kinds.collect(),
                takes: can.takes.clone(),
            }
        };
        self.skills.iter().map(one).collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_it_can_do_and_how_each_stands_are_the_list_again() {
        let listed: Vec<SkillListed> = serde_json::from_value(json!([
            {"skill": "stand-up", "does": "Tells you to stand up.", "by_itself": "I tell you to stretch.", "turned": "on",
                "camera_waits": true, "did_ms": 5, "steps": ["breathe", "stretch", "walk"], "on": ["breathe", "walk"],
                "kinds": [{"kind": "stretch", "skill": "stretch-alone", "turned": "off", "seen": "self.sat"},
                    {"kind": "walk", "skill": "stand-up-alone", "turned": "on"}]},
            {"skill": "water", "does": "Reminds you to drink.", "turned": "off_until_tomorrow", "when": "it is dry",
                "rest": {"until_us": 9, "reason": "snoozed"}},
            {"skill": "warning", "does": "Warns you.", "steps": ["smoke", "water"], "on": ["smoke", "water"]},
            {"skill": "mail", "does": "Writes a mail.", "turned": "on", "page": true, "account": true, "asked": true}
        ]))
        .unwrap();
        let (can, now) = (WorldCan::of(&listed), SkillNow::of(&listed));
        assert_eq!(can.listed(&now), listed);
        assert_eq!(now.len(), 2, "the others are just on, awake and never run");
    }
}
