//! The acts the lamp can do (Brain v3's contract, 0.197), as `pai-act` reads them from its
//! library's files: each name, and the line that says what it shows. Both minds are told this
//! list and no other, so an act added on the lamp is known with no restart.
use crate::Invalid;
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// One act of the library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedAct {
    /// The file's name and its function's: what `act/request` asks for by `kind: "act"`.
    pub name: String,
    /// What the act shows, the first line of its docstring.
    pub line: String,
}

/// Every act the lamp can do now (`act/library`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActLibrary {
    /// In the order of their names, each once.
    pub acts: Vec<NamedAct>,
}

impl ActLibrary {
    pub const TYPE: &str = "pai_msgs/ActLibrary";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "act/library";
    /// Said on a change and once a second: a reader that takes a topic from its writer alone hears
    /// only what is said while it listens (`docs/bus.md`, "Writers checked").
    pub const EVERY: Duration = Duration::from_secs(1);
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &'static [Writer] = &[Writer::new("pai-act.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).every(Self::EVERY)
    }

    /// The act of this name, if the lamp has it.
    pub fn named(&self, name: &str) -> Option<&NamedAct> {
        self.acts.iter().find(|act| act.name == name)
    }

    /// Each act has a name a file and a Python function can both have, once and in order, and one
    /// line that says something.
    pub fn check(&self) -> Result<(), Invalid> {
        for act in &self.acts {
            let named = act.name.starts_with(|c: char| c.is_ascii_lowercase())
                && (act.name.bytes())
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
            if !named {
                return Err(Invalid(
                    "an act's name is lowercase letters, digits and _, a letter first".into(),
                ));
            }
            if act.line.trim().is_empty() || act.line.contains(['\n', '\r']) {
                return Err(Invalid(format!("{} has one line, not empty", act.name)));
            }
        }
        if !self.acts.is_sorted_by(|one, next| one.name < next.name) {
            return Err(Invalid(
                "acts are in the order of their names, each once".into(),
            ));
        }
        Ok(())
    }
}

/// The library's topic, apart from the first topics.
pub fn act_library_topics() -> Vec<(&'static str, Declaration)> {
    vec![(ActLibrary::TOPIC, ActLibrary::declaration())]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(acts: &[(&str, &str)]) -> ActLibrary {
        ActLibrary {
            acts: (acts.iter())
                .map(|(name, line)| NamedAct {
                    name: (*name).into(),
                    line: (*line).into(),
                })
                .collect(),
        }
    }

    #[test]
    fn the_library_is_names_with_their_lines() {
        let two = library(&[("dance_529", "Dances to the 529."), ("shy", "Looks away.")]);
        assert_eq!(two.check(), Ok(()));
        let text = serde_json::to_string(&two).unwrap();
        assert_eq!(
            text,
            r#"{"acts":[{"name":"dance_529","line":"Dances to the 529."},{"name":"shy","line":"Looks away."}]}"#
        );
        assert_eq!(serde_json::from_str::<ActLibrary>(&text).unwrap(), two);
        assert_eq!(two.named("shy").unwrap().line, "Looks away.");
        assert_eq!(two.named("nod"), None);
        assert_eq!(library(&[]).check(), Ok(()));
        assert_eq!(
            crate::declaration_of(ActLibrary::TOPIC).unwrap().kind,
            Kind::Latest
        );
    }

    #[test]
    fn a_name_no_file_could_have_a_line_that_says_nothing_and_a_name_twice_are_refused() {
        for (name, line) in [
            ("", "Nods."),
            ("Nod", "Nods."),
            ("5_nods", "Nods."),
            ("../nod", "Nods."),
            ("nod", " "),
            ("nod", "Nods.\nThen more."),
        ] {
            assert!(
                library(&[(name, line)]).check().is_err(),
                "{name:?} {line:?}"
            );
        }
        assert!(
            library(&[("nod", "Nods."), ("nod", "Nods.")])
                .check()
                .is_err()
        );
        assert!(
            library(&[("shy", "Hides."), ("nod", "Nods.")])
                .check()
                .is_err()
        );
    }
}
