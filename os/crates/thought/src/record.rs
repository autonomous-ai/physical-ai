//! The step's record, read from the model's text: the nine answers and the actions.
//!
//! The seam piece 9 builds on (#11876 c7959509266): [`parse`] alone is called by the stream.
//! This first body takes the plain form the default opening asks for: nine `name: text` lines,
//! then `actions:` and one `- kind: what {args}` line for each action. Small slips are taken:
//! any case, a leading `-`, `*` or number, `action selection` or `action_selection`, and an
//! answer left out (empty). A kind not on the list refuses the whole record, so no act the
//! contract doesn't know reaches an actor.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The nine answers, each a short line of text (empty when the model gave none).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answers {
    pub seeing: String,
    pub listening: String,
    pub people: String,
    pub mood: String,
    pub awareness: String,
    pub thought: String,
    pub habits: String,
    pub action_selection: String,
    pub learning: String,
}

/// What an action asks of, as the contract lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Body,
    Light,
    Voice,
    Skill,
    Talk,
    Task,
    Note,
    Intention,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::Body,
        Kind::Light,
        Kind::Voice,
        Kind::Skill,
        Kind::Talk,
        Kind::Task,
        Kind::Note,
        Kind::Intention,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Body => "body",
            Kind::Light => "light",
            Kind::Voice => "voice",
            Kind::Skill => "skill",
            Kind::Talk => "talk",
            Kind::Task => "task",
            Kind::Note => "note",
            Kind::Intention => "intention",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// One action of a step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Action {
    pub kind: Kind,
    pub what: String,
    /// An object; `{}` when none was given.
    pub args: Value,
}

/// A step's record.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub answers: Answers,
    pub actions: Vec<Action>,
}

/// Why a record was refused: a short reason for the journal, never the model's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub &'static str);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

/// The most actions one step carries.
pub const MOST_ACTIONS: usize = 8;
/// The most characters kept of one answer or one action's `what`.
pub const MOST_CHARS: usize = 240;

fn cut(text: &str) -> String {
    text.trim().chars().take(MOST_CHARS).collect()
}

/// A line's label and the rest, with a leading bullet or number taken off.
fn labelled(line: &str) -> Option<(String, &str)> {
    let line = line
        .trim()
        .trim_start_matches(|c: char| c == '-' || c == '*' || c == '#' || c.is_ascii_digit())
        .trim_start_matches(['.', ')'])
        .trim();
    let (label, rest) = line.split_once(':')?;
    let label = label
        .trim()
        .trim_matches('*')
        .to_ascii_lowercase()
        .replace(['_', '-'], " ");
    Some((label, rest.trim()))
}

fn action(line: &str) -> Result<Option<Action>, Refused> {
    let Some((label, rest)) = labelled(line) else {
        return Ok(None);
    };
    let kind =
        Kind::from_name(label.trim()).ok_or(Refused("an action of a kind not on the list"))?;
    let (what, args) = match rest.find('{') {
        Some(open) => {
            let args = serde_json::from_str::<Map<String, Value>>(rest[open..].trim())
                .map_err(|_| Refused("an action's args are not an object"))?;
            (&rest[..open], Value::Object(args))
        }
        None => (rest, Value::Object(Map::new())),
    };
    let what = cut(what);
    if what.is_empty() {
        return Err(Refused("an action with nothing to do"));
    }
    Ok(Some(Action { kind, what, args }))
}

/// Reads a step's record from the model's whole answer.
pub fn parse(text: &str) -> Result<Record, Refused> {
    let mut record = Record::default();
    let mut any = false;
    let mut in_actions = false;
    for line in text.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with("```") {
            continue;
        }
        if in_actions {
            match action(line)? {
                Some(action) => {
                    if record.actions.len() == MOST_ACTIONS {
                        return Err(Refused("more actions than a step may carry"));
                    }
                    record.actions.push(action);
                }
                None if line.trim().eq_ignore_ascii_case("none") => {}
                None => return Err(Refused("a line under actions that is no action")),
            }
            continue;
        }
        let Some((label, rest)) = labelled(line) else {
            continue;
        };
        let answer = match label.as_str() {
            "seeing" => &mut record.answers.seeing,
            "listening" => &mut record.answers.listening,
            "people" | "the people" => &mut record.answers.people,
            "mood" | "the mood" => &mut record.answers.mood,
            "awareness" => &mut record.answers.awareness,
            "thought" => &mut record.answers.thought,
            "habits" => &mut record.answers.habits,
            "action selection" => &mut record.answers.action_selection,
            "learning" => &mut record.answers.learning,
            "actions" => {
                in_actions = true;
                any = true;
                // `actions: none` on the same line.
                if !rest.is_empty() && !rest.eq_ignore_ascii_case("none") {
                    match action(rest)? {
                        Some(action) => record.actions.push(action),
                        None => return Err(Refused("a line under actions that is no action")),
                    }
                }
                continue;
            }
            _ => continue,
        };
        *answer = cut(rest);
        any = true;
    }
    if !any {
        return Err(Refused("no record in the answer"));
    }
    Ok(record)
}
