//! What the lamp remembers, as the mind has it before it (#12831): today, the last seven days, and
//! each person memory knows, on a topic of their own ([`crate::person_topic`]). `pai-memory` alone
//! says them, each as it changes. Everything longer stays in memory, and `memory/recall` finds it.
//!
//! They carry people's words and what is known of them, so they stay on the lamp and no skill reads
//! them. A forget empties them; the bus can't take a topic away, so an emptied one keeps its name,
//! which is an id.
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
}

/// A week of one person's, as the night wrote it: its first and last day, and what it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chapter {
    pub from: String,
    pub to: String,
    pub text: String,
}

/// One person, on their own topic.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryPerson {
    /// Their name, when memory has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What is known of them, at most [`ABOUT_LINES`] and [`ABOUT_BYTES`]; empty for nothing.
    pub about: String,
    /// The newest week the night wrote of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub week: Option<Chapter>,
    /// What they asked of the lamp from then on, until they take it back.
    #[serde(default)]
    pub asked: Vec<Asked>,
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
        for day in &self.days {
            day_ok(&day.day)?;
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

impl MemoryPerson {
    pub const TYPE: &str = "pai_msgs/MemoryPerson";
    pub const VERSION: u32 = 1;
    pub const WRITERS: &'static [Writer] = MEMORY_WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.about.len() > ABOUT_BYTES || self.about.lines().count() > ABOUT_LINES {
            return invalid(format!(
                "about: at most {ABOUT_LINES} lines and {ABOUT_BYTES} bytes"
            ));
        }
        if let Some(week) = &self.week {
            day_ok(&week.from)?;
            day_ok(&week.to)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_told_of_a_person_is_a_profiles_length_at_most() {
        let person = |about: String| MemoryPerson {
            about,
            ..MemoryPerson::default()
        };
        assert_eq!(person(String::new()).check(), Ok(()));
        assert_eq!(person("- a\n".repeat(ABOUT_LINES)).check(), Ok(()));
        assert!(person("- a\n".repeat(ABOUT_LINES + 1)).check().is_err());
        assert!(person("a".repeat(ABOUT_BYTES + 1)).check().is_err());
        assert_eq!(
            serde_json::to_string(&MemoryPerson::default()).unwrap(),
            r#"{"about":"","asked":[]}"#,
            "emptied, it says nobody's name"
        );
    }

    #[test]
    fn a_week_is_whole_days_oldest_first() {
        let week = |days: &[&str]| MemoryWeek {
            days: days
                .iter()
                .map(|day| WeekDay {
                    day: (*day).into(),
                    text: "- 09:00 rain".into(),
                })
                .collect(),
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
