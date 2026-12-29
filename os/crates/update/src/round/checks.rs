//! How often the new voice has been asked, per build, six times at most
//! however the questions end. From the old voice two right answers switch and
//! two wrong ones keep it; for a later build one right answer is enough.
//! Written before anything is asked and before anything acts on an answer.
use crate::records::write_whole;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

const FILE: &str = "voice-checks.json";
pub(super) const NEEDED: u8 = 2;
/// The most questions one build is asked, each of them paid.
pub(super) const MOST: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Checks {
    build: u64,
    #[serde(default)]
    pub(super) asked: u8,
    pub(super) right: u8,
    pub(super) wrong: u8,
}

impl Checks {
    fn none(build: u64) -> Self {
        Self {
            build,
            asked: 0,
            right: 0,
            wrong: 0,
        }
    }

    /// Beside what every other build has had: a build that returns gets no
    /// new questions. A file that cannot be parsed is begun again.
    pub(super) fn save(&self, folder: &Path) -> io::Result<()> {
        let path = folder.join(FILE);
        let mut all: Vec<Checks> = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        all.retain(|other| other.build != self.build);
        all.push(*self);
        write_whole(&path, &serde_json::to_vec(&all)?, 0o600)
    }
}

/// The count for `build`, from nothing for one not asked yet. An error is a
/// count that is there and cannot be read.
pub(super) fn read(folder: &Path, build: u64) -> Result<Checks, Checks> {
    let used_up = Checks {
        asked: MOST,
        wrong: NEEDED,
        ..Checks::none(build)
    };
    match fs::read(folder.join(FILE)) {
        Ok(bytes) => match serde_json::from_slice::<Vec<Checks>>(&bytes) {
            Ok(all) => Ok(all
                .into_iter()
                .find(|checks| checks.build == build)
                .unwrap_or_else(|| Checks::none(build))),
            Err(_) => Err(used_up),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Checks::none(build)),
        Err(_) => Err(used_up),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_earlier_build_that_returns_has_what_it_had() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let mut spent = read(folder, 7).unwrap();
        spent.asked = MOST;
        spent.save(folder).unwrap();
        let mut other = read(folder, 8).unwrap();
        assert_eq!(other.asked, 0);
        other.asked = 1;
        other.save(folder).unwrap();
        assert_eq!(read(folder, 7).unwrap().asked, MOST);
        assert_eq!(read(folder, 8).unwrap().asked, 1);
    }
}
