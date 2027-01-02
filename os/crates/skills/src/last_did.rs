//! When each skill last ran and which parts were done, told beside its own sentence (`skills/brief`'s `did_ms`,
//! contract 0.326) to whoever picks its moment. Every run ends in this program, whoever asked for it:
//! the thinking, a person, or its set time. So it is kept here, in the part's `--state-dir`, and a
//! restart of either program forgets nothing.
use pai_msgs::{DidWhat, Went};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// The file, in the part's `--state-dir`: the time and outward parts of the last run of each skill.
pub const FILE: &str = "last_did.json";

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum Last {
    Time(u64),
    Run {
        at_ms: u64,
        parts: Vec<(DidWhat, Went)>,
    },
}

#[derive(Debug, Default)]
pub struct LastDid {
    path: Option<PathBuf>,
    runs: BTreeMap<String, Last>,
}

impl LastDid {
    /// As `state` keeps it. None kept, or one that can't be read, begins anew.
    pub fn in_folder(state: &Path) -> Self {
        let path = state.join(FILE);
        let kept = std::fs::read(&path).unwrap_or_default();
        Self {
            runs: serde_json::from_slice(&kept).unwrap_or_default(),
            path: Some(path),
        }
    }

    pub fn at_ms(&self, skill: &str) -> Option<u64> {
        self.runs.get(skill).map(|last| match last {
            Last::Run { at_ms, .. } | Last::Time(at_ms) => *at_ms,
        })
    }

    pub fn parts(&self, skill: &str) -> &[(DidWhat, Went)] {
        match self.runs.get(skill) {
            Some(Last::Run { parts, .. }) => parts,
            _ => &[],
        }
    }

    /// `skill` ran at `now_ms`. Of the others only those `there` are kept on.
    pub fn did(
        &mut self,
        skill: &str,
        now_ms: u64,
        parts: Vec<(DidWhat, Went)>,
        there: impl Fn(&str) -> bool,
    ) -> io::Result<()> {
        self.runs.retain(|kept, _| there(kept));
        self.runs.insert(
            skill.to_owned(),
            Last::Run {
                at_ms: now_ms,
                parts,
            },
        );
        let Some(path) = &self.path else {
            return Ok(());
        };
        let new = path.with_extension("json.new");
        std::fs::write(&new, serde_json::to_vec(&self.runs)?)?;
        std::fs::rename(&new, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_kept_across_a_restart_and_goes_with_its_skill() {
        let state = tempfile::tempdir().unwrap();
        let mut last = LastDid::in_folder(state.path());
        assert_eq!(last.at_ms("sip-of-water"), None);
        last.did(
            "sip-of-water",
            5,
            vec![(DidWhat::Spoke, Went::Did), (DidWhat::Moved, Went::Dropped)],
            |_| true,
        )
        .unwrap();
        last.did("old", 6, vec![], |_| true).unwrap();
        let mut last = LastDid::in_folder(state.path());
        assert_eq!(last.at_ms("sip-of-water"), Some(5));
        last.did("posture", 7, vec![], |skill| skill != "old")
            .unwrap();
        let last = LastDid::in_folder(state.path());
        let kept = ["sip-of-water", "posture", "old"].map(|skill| last.at_ms(skill));
        assert_eq!(kept, [Some(5), Some(7), None]);
        assert_eq!(
            last.parts("sip-of-water"),
            [(DidWhat::Spoke, Went::Did), (DidWhat::Moved, Went::Dropped)]
        );
    }

    #[test]
    fn an_old_time_keeps_its_age_without_inventing_any_steps() {
        let state = tempfile::tempdir().unwrap();
        std::fs::write(state.path().join(FILE), r#"{"hello":9}"#).unwrap();
        let last = LastDid::in_folder(state.path());
        assert_eq!(last.at_ms("hello"), Some(9));
        assert!(last.parts("hello").is_empty());
    }

    #[test]
    fn a_file_that_cannot_be_read_begins_anew() {
        let state = tempfile::tempdir().unwrap();
        std::fs::write(state.path().join(FILE), "not json").unwrap();
        assert_eq!(LastDid::in_folder(state.path()).at_ms("posture"), None);
    }
}
