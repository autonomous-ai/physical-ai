//! Which robot this is. The lamp speaks from its own files, built in ([`crate::PERSONA`]). Another robot says who it is in
//! `/etc/pai/ROBOT.md` and what it has in `robot.toml` (`docs/robot-file.md`): with the lamp's character it told whoever asked
//! that it is a desk lamp with a camera and an arm (#13336, 31 December).

use crate::{BODY, CHARACTER, PERSONA};
use pai_robot_file::{Part, RobotFile};
use std::sync::OnceLock;

static ANOTHER: OnceLock<Another> = OnceLock::new();

/// A robot that isn't the lamp.
struct Another {
    name: String,
    /// Its own words, its name and its parts, in place of the lamp's [`CHARACTER`] and [`BODY`].
    who: String,
    /// The same, and how it is asked to speak.
    persona: String,
}

/// Read once, before the first line is answered or the first thought begun. With files that can't be read it stays the lamp, and says so
/// for `program`: a lamp at home isn't to go silent for a file it doesn't need.
pub fn installed(program: &str) {
    match RobotFile::installed() {
        Ok(robot) => {
            if let Some(another) = robot.as_ref().and_then(another) {
                ANOTHER.get_or_init(|| another);
            }
        }
        Err(why) => {
            eprintln!("{program}: which robot this is can't be read, so it is the lamp: {why}")
        }
    }
}

/// Who it is and how it is asked to speak.
pub(crate) fn persona() -> &'static str {
    ANOTHER.get().map_or(PERSONA, |robot| &robot.persona)
}

/// Who it is alone, ended by a line's end: what the thinking begins with.
pub fn who() -> &'static str {
    ANOTHER.get().map_or(CHARACTER, |robot| &robot.who)
}

/// A question of the thinking's that begins with who it is, for this robot.
pub fn asked(question: &str) -> String {
    called(question, ANOTHER.get().map(|robot| robot.name.as_str()))
}

fn called(question: &str, name: Option<&str>) -> String {
    match (
        name,
        question.strip_prefix("You are a lamp on somebody's desk"),
    ) {
        (Some(name), Some(rest)) => format!("You are {name}{rest}"),
        _ => question.to_owned(),
    }
}

/// `robot`, by its own words and parts. None for the lamp.
fn another(robot: &RobotFile) -> Option<Another> {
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
    let name = robot.name.trim().to_owned();
    let who = format!(
        "{words}\nYour name is {name}. Your parts are: {}. You have no others.\n",
        parts.join(", ")
    );
    let persona = format!("{}{speaking}", who.trim_end());
    Some(Another { name, who, persona })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each robot that the repository declares: the lamp keeps every letter, and nobody else is told that it is one.
    #[test]
    fn a_robot_is_who_its_own_file_says() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../robots");
        let read = |id: &str| RobotFile::read_robot(&folder.join(id)).unwrap();
        assert!(another(&read("lamp")).is_none());
        assert_eq!((persona(), who()), (PERSONA, CHARACTER));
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
            let robot = another(&read(id)).unwrap();
            assert!(robot.persona.starts_with(robot.who.trim_end()), "{id}");
            assert!(robot.who.ends_with("You have no others.\n"), "{id}");
            let told = robot.persona;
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

    /// The thinking's small questions name the robot; for the lamp they are what they were, to the letter.
    #[test]
    fn a_question_that_begins_with_who_it_is_names_it() {
        let thought = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../deploy/robots/lamp/thought");
        for file in ["once.md", "fits.md", "fits-step.md"] {
            let question = std::fs::read_to_string(thought.join(file)).unwrap();
            assert_eq!(asked(&question), question);
            let named = called(&question, Some("Reachy Mini"));
            assert!(named.starts_with("You are Reachy Mini"), "{file}: {named}");
            assert!(!named.contains("You are a lamp"), "{file}");
        }
    }
}
