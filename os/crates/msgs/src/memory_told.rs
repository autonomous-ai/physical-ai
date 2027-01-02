//! What the lamp remembers, as the mind has it before it (#12831): today, the last seven days, and
//! each person memory knows, on a topic of their own ([`crate::person_topic`]). `pai-memory` alone
//! says them, each as it changes. Everything longer stays in memory, and `memory/recall` finds it.
//!
//! They carry people's words and what is known of them, so they stay on the lamp and no skill reads
//! them. A forget empties them; the bus can't take a topic away, so an emptied one keeps its name,
//! which is an id. Each also says the newest forget's mark, since `memory/forgot` is an event and
//! can be missed.
use crate::changed::run_ok;
use crate::memory_asked::Asked;
use crate::{Invalid, invalid};
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};

/// `about` is a person's profile, so it has the profile's bound: this many lines and bytes.
pub const ABOUT_LINES: usize = 60;
pub const ABOUT_BYTES: usize = 2 * 1024;
/// The days `memory/week` goes back from today, today not among them.
pub const WEEK_DAYS: usize = 7;
/// `memory/week`'s pages together: as much as one page asked for.
pub const WEEK_BYTES: usize = crate::memory_page::MOST_BYTES;

/// The one writer of each.
pub const MEMORY_WRITERS: &[Writer] = &[Writer::new("pai-memory.service", "pai-memory")];

/// Today's page, and what the room asked of the lamp.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryToday {
    /// The local day, `YYYY-MM-DD`.
    pub day: String,
    /// The day's page as written, or its newest lines; empty when nothing is on it.
    pub text: String,
    /// What somebody asked of it from then on, when nobody could tell who, until it is taken back.
    #[serde(default)]
    pub asked: Vec<Asked>,
    /// The newest forget's mark, as [`crate::MemoryPages`] has it: this was said after that forget
    /// and is without what went. A reader that kept something made from an earlier one lets it go
    /// when this differs, so a forget it was busy or down for reaches it too.
    pub forgot: String,
}

/// One day of [`MemoryWeek`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeekDay {
    pub day: String,
    pub text: String,
}

/// The lamp's own pages of the [`WEEK_DAYS`] before today that have one, oldest first. When they
/// are longer than [`WEEK_BYTES`] together, the older days give way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryWeek {
    pub days: Vec<WeekDay>,
    /// With none of those days: the newest page from before them, however long ago (contract 0.609), as behind a holiday.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<WeekDay>,
    /// The newest forget's mark, as [`crate::MemoryPages`] has it: this was said after that forget
    /// and is without what went. A reader that kept something made from an earlier one lets it go
    /// when this differs, so a forget it was busy or down for reaches it too.
    pub forgot: String,
}

/// A week of one person's, as the night wrote it: its first and last day, and what it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chapter {
    pub from: String,
    pub to: String,
    pub text: String,
}

/// How many lines [`MemoryOfPerson::last`] has, and the most bytes of each side of one.
pub const LAST_LINES: usize = 6;
pub const LAST_BYTES: usize = 300;

/// `text`, or as much of its beginning as one side of a line of [`MemoryOfPerson::last`] holds.
pub fn as_told(text: &str) -> &str {
    let text = text.trim();
    text[..text.floor_char_boundary(LAST_BYTES)].trim_end()
}

/// One line a person said to the lamp, and what it answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastLine {
    pub at_unix_ms: u64,
    pub heard: String,
    pub said: String,
    /// The lamp asked them something in it, and they left it there (contract 0.527): not brought up as they come back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left: bool,
}

/// What `memory/remember` is told of an exchange that somebody left there (contract 0.527): `pai-learn` alone says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeftThere {
    /// [`Self::OP`].
    pub op: String,
    /// Memory's id of who left it there.
    pub speaker: String,
    /// The exchange, by its number and its time as `said_after` gives them.
    pub number: u64,
    pub at_unix_ms: u64,
}

impl LeftThere {
    pub const OP: &str = "left_there";

    pub fn new(speaker: String, number: u64, at_unix_ms: u64) -> Self {
        Self {
            op: Self::OP.into(),
            speaker,
            number,
            at_unix_ms,
        }
    }
}

/// One person, on their own topic. Not `pai_msgs/MemoryPerson`, which is the ask
/// [`crate::memory_person`] that gives a skill the owner's name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryOfPerson {
    /// Their name, when memory has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Whether they are the one the lamp lives with, its owner (contract 0.245).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub owner: bool,
    /// Whether it may have been them who set the lamp up: nobody is known to have, and they haven't said
    /// that it wasn't them (contract 0.366). Never of somebody whose face the eyes don't know.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub may_have_set_up: bool,
    /// What is known of them, at most [`ABOUT_LINES`] and [`ABOUT_BYTES`]; empty for nothing.
    pub about: String,
    /// The newest week the night wrote of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub week: Option<Chapter>,
    /// The newest of what they and the lamp said to each other, oldest first, at most
    /// [`LAST_LINES`] (contract 0.245): only lines memory knows were theirs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last: Vec<LastLine>,
    /// What they asked of the lamp from then on, until they take it back.
    #[serde(default)]
    pub asked: Vec<Asked>,
    /// The newest forget's mark, as [`crate::MemoryPages`] has it: this was said after that forget
    /// and is without what went. A reader that kept something made from an earlier one lets it go
    /// when this differs, so a forget it was busy or down for reaches it too.
    pub forgot: String,
}

/// What `memory/remember` is asked once somebody said whether they are the one who set the lamp up
/// (contract 0.366): `pai-mind` alone asks it, after their own yes or no.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaidOfSetUp {
    /// [`Self::OP`].
    pub op: String,
    /// Memory's id of who said it.
    pub person: String,
    pub yes: bool,
}

impl SaidOfSetUp {
    pub const OP: &str = "set_up";

    pub fn of(person: &str, yes: bool) -> Self {
        Self {
            op: Self::OP.to_owned(),
            person: person.to_owned(),
            yes,
        }
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.op != Self::OP || !crate::known::is_person_id(&self.person) {
            return invalid("set_up: of one person, by memory's id".into());
        }
        Ok(())
    }
}

fn day_ok(day: &str) -> Result<(), Invalid> {
    let digits = |at: std::ops::Range<usize>| {
        day.get(at)
            .is_some_and(|part| part.bytes().all(|b| b.is_ascii_digit()))
    };
    let whole = day.len() == 10
        && digits(0..4)
        && digits(5..7)
        && digits(8..10)
        && day.as_bytes()[4] == b'-'
        && day.as_bytes()[7] == b'-';
    whole
        .then_some(())
        .ok_or_else(|| Invalid("day: YYYY-MM-DD".into()))
}

impl MemoryToday {
    pub const TYPE: &str = "pai_msgs/MemoryToday";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "memory/today";
    pub const WRITERS: &'static [Writer] = MEMORY_WRITERS;

    /// Kept: a reader that comes later has it at once. Said when it changes.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        run_ok(&self.forgot)?;
        day_ok(&self.day)?;
        if self.text.len() > crate::memory_page::MOST_BYTES {
            return invalid("text: a page's answer at most".into());
        }
        Ok(())
    }
}

impl MemoryWeek {
    pub const TYPE: &str = "pai_msgs/MemoryWeek";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "memory/week";
    pub const WRITERS: &'static [Writer] = MEMORY_WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        run_ok(&self.forgot)?;
        for day in self.days.iter().chain(&self.earlier) {
            day_ok(&day.day)?;
        }
        if (self.earlier.as_ref())
            .is_some_and(|day| !self.days.is_empty() || day.text.len() > WEEK_BYTES)
        {
            return invalid("earlier: one page, where the week has none".into());
        }
        if self.days.len() > WEEK_DAYS || !self.days.is_sorted_by(|a, b| a.day < b.day) {
            return invalid(format!("days: at most {WEEK_DAYS}, oldest first"));
        }
        if self.days.iter().map(|day| day.text.len()).sum::<usize>() > WEEK_BYTES {
            return invalid(format!("days: at most {WEEK_BYTES} bytes together"));
        }
        Ok(())
    }
}

impl MemoryOfPerson {
    pub const TYPE: &str = "pai_msgs/MemoryOfPerson";
    pub const VERSION: u32 = 1;
    pub const WRITERS: &'static [Writer] = MEMORY_WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    /// Whether nothing is known of them, or all of it was forgotten.
    pub fn nothing_known(&self) -> bool {
        self.name.is_none()
            && self.about.is_empty()
            && self.week.is_none()
            && self.last.is_empty()
            && self.asked.is_empty()
    }

    pub fn check(&self) -> Result<(), Invalid> {
        run_ok(&self.forgot)?;
        if self.about.len() > ABOUT_BYTES || self.about.lines().count() > ABOUT_LINES {
            return invalid(format!(
                "about: at most {ABOUT_LINES} lines and {ABOUT_BYTES} bytes"
            ));
        }
        if let Some(week) = &self.week {
            day_ok(&week.from)?;
            day_ok(&week.to)?;
        }
        let long = |line: &LastLine| line.heard.len().max(line.said.len()) > LAST_BYTES;
        if self.last.len() > LAST_LINES || self.last.iter().any(long) {
            return invalid(format!(
                "last: at most {LAST_LINES} lines, {LAST_BYTES} bytes a side"
            ));
        }
        Ok(())
    }
}

/// The two that have fixed names; a person's is found by [`crate::person_of_topic`].
pub fn memory_told_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (MemoryToday::TOPIC, MemoryToday::declaration()),
        (MemoryWeek::TOPIC, MemoryWeek::declaration()),
    ]
}

/// All of it as it is now, in one answer: what the talk asks before a line, a moment and a talk of
/// its own (contract 0.239). One part that can't be read fails the whole.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MemoryTold {
    pub week: MemoryWeek,
    /// The one asked for; none when nobody was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<MemoryOfPerson>,
    pub today: MemoryToday,
}

impl MemoryTold {
    /// The ask's word on `memory/page`.
    pub const PAGE: &str = "told";

    /// The ask, of `person` too when there is one.
    pub fn ask(person: Option<&str>) -> serde_json::Value {
        let mut ask = serde_json::json!({"page": Self::PAGE});
        if let Some(person) = person {
            ask["who"] = person.into();
        }
        ask
    }

    /// Whom `body` asks for beside the days, if it is exactly this ask.
    pub fn asked(body: &serde_json::Value) -> Option<Option<String>> {
        let ask = body.as_object()?;
        if ask.get("page")?.as_str()? != Self::PAGE {
            return None;
        }
        match (ask.get("who"), ask.len()) {
            (None, 1) => Some(None),
            (Some(who), 2) => {
                let who = who.as_str()?;
                crate::known::is_person_id(who).then(|| Some(who.to_owned()))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_of_it_is_asked_for_exactly_and_a_person_by_memorys_id() {
        use serde_json::json;
        const ANA: &str = "p-0123456789abcdef";
        for who in [None, Some(ANA)] {
            let asked = MemoryTold::asked(&MemoryTold::ask(who));
            assert_eq!(asked, Some(who.map(str::to_owned)));
        }
        for wrong in [
            json!({"page": "today"}),
            json!({"page": "told", "who": "ana"}),
            json!({"page": "told", "who": null}),
            json!({"page": "told", "all": true}),
            json!("told"),
        ] {
            assert_eq!(MemoryTold::asked(&wrong), None, "{wrong}");
        }
    }

    #[test]
    fn what_is_told_of_a_person_is_a_profiles_length_at_most() {
        let person = |about: String| MemoryOfPerson {
            about,
            forgot: "17f".into(),
            ..MemoryOfPerson::default()
        };
        assert_eq!(person(String::new()).check(), Ok(()));
        assert_eq!(person("- a\n".repeat(ABOUT_LINES)).check(), Ok(()));
        assert!(person("- a\n".repeat(ABOUT_LINES + 1)).check().is_err());
        assert!(person("a".repeat(ABOUT_BYTES + 1)).check().is_err());
        let emptied = person(String::new());
        assert!(emptied.nothing_known());
        assert_eq!(
            serde_json::to_string(&emptied).unwrap(),
            r#"{"about":"","asked":[],"forgot":"17f"}"#,
            "emptied, it says nobody's name"
        );
        assert!(
            MemoryOfPerson::default().check().is_err(),
            "always with the newest forget's mark"
        );
    }

    /// A reader takes a message by its type's name, so no two shapes of memory's share one.
    #[test]
    fn each_shape_of_memorys_has_a_type_name_of_its_own() {
        let types = [
            MemoryToday::TYPE,
            MemoryWeek::TYPE,
            MemoryOfPerson::TYPE,
            crate::MemoryPages::TYPE,
            crate::MemoryForgot::TYPE,
            crate::MemoryForgotOne::TYPE,
            crate::memory_person::TYPE,
            crate::memory_page::TYPE,
        ];
        let names: std::collections::BTreeSet<_> = types.iter().collect();
        assert_eq!(names.len(), types.len(), "{types:?}");
    }

    #[test]
    fn a_week_is_whole_days_oldest_first() {
        let week = |days: &[&str]| MemoryWeek {
            earlier: None,
            days: days
                .iter()
                .map(|day| WeekDay {
                    day: (*day).into(),
                    text: "- 09:00 rain".into(),
                })
                .collect(),
            forgot: "17f".into(),
        };
        assert_eq!(week(&["2026-12-21", "2026-12-23"]).check(), Ok(()));
        for bad in [
            &["2026-12-23", "2026-12-21"][..],
            &["2026-12-21", "2026-12-21"],
            &["yesterday"],
        ] {
            assert!(week(bad).check().is_err(), "{bad:?}");
        }
    }
}
