//! Which robot this is. The lamp speaks from its own files, built in ([`crate::PERSONA`]). Another robot says who it is in
//! `/etc/pai/ROBOT.md` and what it has in `robot.toml` (`docs/robot-file.md`): with the lamp's character it told whoever asked
//! that it is a desk lamp with a camera and an arm (#13336, 31 December).

use crate::{BODY, CHARACTER, PERSONA};
use pai_robot_file::{Part, RobotFile};
use std::sync::OnceLock;

static ANOTHER: OnceLock<String> = OnceLock::new();

/// Read once, before the first line is answered. With files that can't be read it stays the lamp, and says so: a lamp at home isn't to go
/// silent for a file it doesn't need.
pub fn installed() {
    match RobotFile::installed() {
        Ok(robot) => {
            if let Some(persona) = robot.as_ref().and_then(another) {
                ANOTHER.get_or_init(|| persona);
            }
        }
        Err(why) => {
            eprintln!("pai-mind: which robot this is can't be read, so it is the lamp: {why}")
        }
    }
}

/// Who it is and how it is asked to speak.
pub(crate) fn persona() -> &'static str {
    ANOTHER.get().map_or(PERSONA, String::as_str)
}

/// The same for `robot`, by its own words and parts in place of the lamp's character and body. None for the lamp.
fn another(robot: &RobotFile) -> Option<String> {
    if robot.id == "lamp" {
        return None;
    }
    // The pointer is for readers who can open the file.
    let words = robot.words.trim_end();
    let words = words
        .strip_suffix("See robot.toml for my parts.")
        .map_or(words, str::trim_end);
    let parts: Vec<_> = robot.parts().map(Part::as_str).collect();
    let speaking = PERSONA
        .strip_prefix(CHARACTER)
        .and_then(|rest| rest.trim_start().strip_prefix(BODY))
        .unwrap_or_default();
    Some(format!(
        "{words}\nYour name is {}. Your parts are: {}. You have no others.{speaking}",
        robot.name.trim(),
        parts.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each robot that the repository declares: the lamp keeps every letter, and nobody else is told that it is one.
    #[test]
    fn a_robot_is_who_its_own_file_says() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../robots");
        let read = |id: &str| RobotFile::read_robot(&folder.join(id)).unwrap();
        assert_eq!(another(&read("lamp")), None);
        assert_eq!(persona(), PERSONA);
        for (id, begins, parts, not) in [
            (
                "intern",
                "You are [Autonomous Intern 2]",
                "Your name is Autonomous Intern. Your parts are: voice, ears. You have no others.\n",
                "robot.toml",
            ),
            (
                "reachy-mini",
                "You are Reachy Mini, ",
                "Your parts are: voice, ears, eyes, body. You have no others.\n",
                "robot.toml",
            ),
            (
                "unitree-go2w",
                "You are Unitree Go2-W, ",
                "Your parts are: voice. You have no others.\n",
                "robot.toml",
            ),
        ] {
            let told = another(&read(id)).unwrap();
            assert!(told.starts_with(begins), "{id}: {told}");
            assert!(told.contains(parts), "{id}: {told}");
            for not in [CHARACTER, BODY, "You are Lamp", "five motors", not] {
                assert!(!told.contains(not), "{id}: {not}");
            }
            // How it is asked to speak is the same for all of them.
            let speaking = PERSONA.find("You answer what was just said").unwrap();
            assert!(told.ends_with(&PERSONA[speaking..]), "{id}");
        }
    }
}
