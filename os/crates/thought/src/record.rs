//! Parse the model's complete response before releasing any actions. Only the explicit
//! actions section instructs actors. Quoted words and action selection remain observations.
//! Refusals are static because the caller writes them to the journal.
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
    Skill,
    /// What to say. The talker chooses the words.
    Talk,
    Task,
    Note,
    Intention,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Body,
        Kind::Light,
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
// Contract 0.35 bounds are in UTF-8 bytes. Never truncate an instruction.
const TEXT_BYTES: usize = 480;

fn labelled(line: &str) -> Result<(String, &str), Refused> {
    // Remove presentation only from the label, never from what the lamp is to say.
    let line = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .unwrap_or(line);
    let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let line = if digits.len() < line.len() {
        digits.strip_prefix(['.', ')']).unwrap_or(line).trim_start()
    } else {
        line
    };
    let (label, value) = line
        .split_once([':', '：'])
        .ok_or(Refused("missing label"))?;
    let mut label = label.trim();
    let mut value = value.trim();
    if let Some(bold) = label.strip_prefix("**") {
        if let Some(inner) = bold.strip_suffix("**") {
            label = inner;
        } else {
            label = bold;
            value = value
                .strip_prefix("**")
                .ok_or(Refused("unfinished label"))?
                .trim_start();
        }
    }
    Ok((label.trim().to_ascii_lowercase(), value))
}

fn action(line: &str) -> Result<Action, Refused> {
    let (label, rest) = labelled(line)?;
    let kind = Kind::from_name(&label).ok_or(Refused("an action of a kind not on the list"))?;
    let (what, args) = match rest.find('{') {
        Some(open) => {
            let args = serde_json::from_str::<Map<String, Value>>(&rest[open..])
                .map_err(|_| Refused("invalid action arguments"))?;
            (&rest[..open], args)
        }
        None => (rest, Map::new()),
    };
    let what = what.trim();
    if what.is_empty() || what.len() > TEXT_BYTES || what.chars().any(char::is_control) {
        return Err(Refused("invalid action text"));
    }
    if args.len() > 8
        || args.keys().any(|key| !pai_msgs::is_code(key))
        || serde_json::to_vec(&args).map_or(true, |bytes| bytes.len() > 1024)
    {
        return Err(Refused("invalid action arguments"));
    }
    Ok(Action {
        kind,
        what: what.into(),
        args: Value::Object(args),
    })
}

fn actions<'a>(mut lines: impl Iterator<Item = &'a str>) -> Result<Vec<Action>, Refused> {
    let mut result: Vec<Action> = Vec::new();
    while let Some(line) = lines.next() {
        if ["none", "nothing", "[]"]
            .iter()
            .any(|word| line.eq_ignore_ascii_case(word))
        {
            if !result.is_empty() || lines.next().is_some() {
                return Err(Refused("conflicting actions"));
            }
            break;
        }
        if result.len() == MOST_ACTIONS {
            return Err(Refused("too many actions"));
        }
        let item = action(line)?;
        if matches!(item.kind, Kind::Body | Kind::Light | Kind::Talk)
            && result.iter().any(|prior| prior.kind == item.kind)
        {
            return Err(Refused("duplicate body, light or talk action"));
        }
        result.push(item);
    }
    Ok(result)
}

/// Parse one completed model reply. Older nine-line records have no action list.
pub fn parse(text: &str) -> Result<Record, Refused> {
    if text.len() > 32 * 1024 {
        return Err(Refused("record too large"));
    }
    let mut lines = text
        .trim()
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .peekable();
    // A prose preamble remains in the conversation history. Never skip a
    // labelled line (including an unknown kind), or prose inside the record.
    while lines
        .next_if(|line| !line.contains([':', '：']) && !line.starts_with("```"))
        .is_some()
    {}
    if matches!(lines.peek(), Some(&"```" | &"```text" | &"```markdown")) {
        lines.next();
        if lines.next_back() != Some("```") {
            return Err(Refused("unclosed record"));
        }
    }
    let mut record = Record::default();
    let mut seen = std::collections::BTreeSet::new();
    while let Some(line) = lines.next() {
        let (label, value) = labelled(line)?;
        let answers = &mut record.answers;
        let (key, field) = match label.as_str() {
            "seeing" => ("seeing", &mut answers.seeing),
            "listening" => ("listening", &mut answers.listening),
            "people" | "the people" => ("people", &mut answers.people),
            "mood" | "the mood" => ("mood", &mut answers.mood),
            "awareness" => ("awareness", &mut answers.awareness),
            "thought" => ("thought", &mut answers.thought),
            "habits" => ("habits", &mut answers.habits),
            "action selection" | "action_selection" | "action-selection" | "selection" => {
                ("selection", &mut answers.action_selection)
            }
            "learning" => ("learning", &mut answers.learning),
            "actions" => {
                record.actions = actions(
                    std::iter::once(value)
                        .filter(|s| !s.is_empty())
                        .chain(lines),
                )?;
                break;
            }
            _ => return Err(Refused("unknown record label")),
        };
        if !seen.insert(key) {
            return Err(Refused("duplicate answer"));
        }
        if value.len() > TEXT_BYTES || value.chars().any(char::is_control) {
            return Err(Refused("invalid answer"));
        }
        *field = value.into();
    }
    if seen.is_empty() {
        return Err(Refused("missing answers"));
    }
    Ok(record)
}

#[cfg(test)]
mod tests;
