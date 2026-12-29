//! How often the new voice has been asked, per build: two right answers
//! switch, two wrong ones keep the voice that is there, so at most three
//! questions are answered for one build. A question that did not run to its
//! end is not counted. Written before anything acts on an answer.
use crate::records::write_whole;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

const FILE: &str = "voice-checks.json";
pub(super) const NEEDED: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Checks {
    build: u64,
    pub(super) right: u8,
    pub(super) wrong: u8,
}

impl Checks {
    fn none(build: u64) -> Self {
        Self {
            build,
            right: 0,
            wrong: 0,
        }
    }

    pub(super) fn save(&self, folder: &Path) -> io::Result<()> {
        write_whole(&folder.join(FILE), &serde_json::to_vec(self)?, 0o600)
    }
}

/// The count for `build`; a newer build starts from nothing. An error is a
/// count that is there and cannot be read.
pub(super) fn read(folder: &Path, build: u64) -> Result<Checks, Checks> {
    let used_up = Checks {
        wrong: NEEDED,
        ..Checks::none(build)
    };
    match fs::read(folder.join(FILE)) {
        Ok(bytes) => match serde_json::from_slice::<Checks>(&bytes) {
            Ok(checks) if checks.build == build => Ok(checks),
            Ok(_) => Ok(Checks::none(build)),
            Err(_) => Err(used_up),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Checks::none(build)),
        Err(_) => Err(used_up),
    }
}
