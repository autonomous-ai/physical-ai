//! What changed (Brain v3's contract, 0.115): a count for each thing a part answers for, so a
//! reader asks again when it changed and never on a clock. No word, no name: a reader asks the
//! part itself, by its private service.
use crate::Invalid;
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Said on a change and once a second: a reader that takes a topic from its writer alone hears
/// only what is said while it listens (`docs/bus.md`, "Writers checked").
const EVERY: Duration = Duration::from_secs(1);

pub(crate) fn run_ok(run: &str) -> Result<(), Invalid> {
    let fits = !run.is_empty() && run.len() <= 32 && run.bytes().all(|b| b.is_ascii_alphanumeric());
    fits.then_some(())
        .ok_or_else(|| Invalid("run is 1 to 32 letters and digits".into()))
}

/// How often each page of memory's (`memory/page`) was written since memory started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageCounts {
    /// Any person's page.
    pub person: u64,
    pub yesterday: u64,
    pub today: u64,
    pub place: u64,
    #[serde(rename = "self")]
    pub myself: u64,
    pub learned: u64,
    pub moments: u64,
    /// What was asked of the lamp from then on ([`crate::memory_asked`], contract 0.263).
    #[serde(default)]
    pub asked: u64,
}

/// Which of memory's pages changed (`memory/pages`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryPages {
    /// This start of memory: the counts begin again with it.
    pub run: String,
    pub pages: PageCounts,
    /// Another one after each forget, and the same after a restart: a program that keeps what
    /// people said or did writes it beside what it keeps, and lets that go when this differs, so a
    /// forget it was down for reaches it too. Compared alone: it says nothing of who or what.
    pub forgot: String,
    /// When a page last changed, on the host's monotonic clock.
    pub at_us: u64,
}

impl MemoryPages {
    pub const TYPE: &str = "pai_msgs/MemoryPages";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "memory/pages";
    pub const EVERY: Duration = EVERY;
    pub const WRITERS: &'static [Writer] = &[Writer::new("pai-memory.service", "pai-memory")];

    /// The newest replaces the last; said on a change and each second.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).every(Self::EVERY)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        run_ok(&self.run)?;
        run_ok(&self.forgot)
    }
}

/// Whether the skills on the lamp changed (`skills/changed`): one was added, changed, removed, or
/// turned on or off, so what `skills/brief` answers did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsChanged {
    /// This start of `pai-skills`: the count begins again with it.
    pub run: String,
    pub n: u64,
    /// When they last changed, on the host's monotonic clock.
    pub at_us: u64,
    /// A person turned the startle off, for good or until tomorrow. It answers a sound within 200 ms, so
    /// `pai-expression` has no time to ask. Left out while it is on, and by an older `pai-skills`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub startle_off: bool,
}

impl SkillsChanged {
    pub const TYPE: &str = "pai_msgs/SkillsChanged";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "skills/changed";
    pub const EVERY: Duration = EVERY;
    pub const WRITERS: &'static [Writer] = &[Writer::new("pai-skills.service", "pai")];

    /// The newest replaces the last; said on a change and each second.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).every(Self::EVERY)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        run_ok(&self.run)
    }
}

/// The counts' topics, apart from the first topics.
pub fn changed_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (MemoryPages::TOPIC, MemoryPages::declaration()),
        (SkillsChanged::TOPIC, SkillsChanged::declaration()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_names_no_page_owner_and_no_skill() {
        let pages = MemoryPages {
            run: "18a".into(),
            pages: PageCounts {
                person: 2,
                ..PageCounts::default()
            },
            forgot: "17f".into(),
            at_us: 5,
        };
        assert_eq!(pages.check(), Ok(()));
        let text = serde_json::to_string(&pages).unwrap();
        assert_eq!(
            text,
            r#"{"run":"18a","pages":{"person":2,"yesterday":0,"today":0,"place":0,"self":0,"learned":0,"moments":0,"asked":0},"forgot":"17f","at_us":5}"#
        );
        assert_eq!(serde_json::from_str::<MemoryPages>(&text).unwrap(), pages);
        let skills = SkillsChanged {
            run: "18b".into(),
            n: 1,
            at_us: 5,
            startle_off: false,
        };
        assert_eq!(skills.check(), Ok(()));
        // As an older one said it, and read so.
        let text = r#"{"run":"18b","n":1,"at_us":5}"#;
        assert_eq!(serde_json::to_string(&skills).unwrap(), text);
        assert_eq!(serde_json::from_str::<SkillsChanged>(text).unwrap(), skills);
        let unnamed = SkillsChanged {
            run: String::new(),
            ..skills
        };
        assert!(unnamed.check().is_err());
        for (_, declaration) in changed_topics() {
            assert_eq!(declaration.kind, Kind::Latest);
        }
    }
}
