//! `models/route` (the Dec 22 build, the PM's 08:23 item 6 on #12464): which model a program asks,
//! and where. `pai-models`, the door, keeps one table from program to model and route: the robot's
//! own lines and the owner's `/etc/pai/models` over them, one line a program. Every model call asks
//! it first, so a model is one line to swap and no program holds a rule about model names. The key
//! is never here: each program keeps its own credential.
//!
//! The ask is `{"program": NAME}`, the asking program's own name (`pai-thought`). The answer is
//! `{"program", "model", "base", "from"}`: `base` is the model's OpenAI-compatible base, or null for
//! the caller's own settings' base; `from` says which file gave the line (`robot` or `owner`). With
//! no line for the program, `model` is null and nothing is to be asked.
use serde::{Deserialize, Serialize};

/// The service's name on the bus.
pub const SERVICE: &str = "models/route";
/// Its message type.
pub const TYPE: &str = "pai_msgs/ModelRoute";
/// The most bytes in a model's name or a base.
pub const MOST_BYTES: usize = 256;

/// Whether `name` is a program's name: `pai-` and lowercase letters, digits or hyphens.
pub fn is_program(name: &str) -> bool {
    name.len() <= 64
        && name.strip_prefix("pai-").is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// The ask: which program's line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub program: String,
}

/// Where a line came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum From {
    /// The robot's own lines, built into `pai-models`.
    Robot,
    /// The owner's file over them.
    Owner,
    /// No line for the program.
    None,
}

/// The answer: the program's model and base, or no model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub program: String,
    pub model: Option<String>,
    pub base: Option<String>,
    pub from: From,
}

impl Answer {
    /// The answer for `program` is well made: its model and base one word each and within
    /// [`MOST_BYTES`], a base only with a model, and `from` none exactly when there's no model.
    pub fn check(&self) -> Result<(), crate::Invalid> {
        if !is_program(&self.program) {
            return crate::invalid(format!("{:?} is not a program's name", self.program));
        }
        let word = |what: &str, text: &str| -> Result<(), crate::Invalid> {
            if text.is_empty()
                || text.len() > MOST_BYTES
                || text.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                return crate::invalid(format!(
                    "{what} is not one word of at most {MOST_BYTES} bytes"
                ));
            }
            Ok(())
        };
        match (&self.model, &self.base) {
            (Some(model), base) => {
                word("model", model)?;
                if let Some(base) = base {
                    word("base", base)?;
                }
                if self.from == From::None {
                    return crate::invalid("a model with no line it came from".into());
                }
            }
            (None, Some(_)) => return crate::invalid("a base with no model".into()),
            (None, None) if self.from != From::None => {
                return crate::invalid("no model, but a line it came from".into());
            }
            (None, None) => {}
        }
        Ok(())
    }
}
