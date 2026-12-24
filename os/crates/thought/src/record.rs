//! Parse the model's complete response before releasing any actions. Only the explicit
//! actions section instructs actors. Quoted words and action selection remain observations.
//! Refusals are static because the caller writes them to the journal.
use pai_msgs::ThoughtStep;
pub use pai_msgs::{ActionKind as Kind, StepAction as Action, StepAnswers as Answers};
use serde_json::{Map, Value};

/// A step's record.
#[derive(Clone, Debug, Default, PartialEq)]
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

/// The most actions one step carries, as the contract has it.
pub const MOST_ACTIONS: usize = ThoughtStep::ACTIONS_MOST;

/// The kinds by the names the model writes.
pub fn kind(name: &str) -> Option<Kind> {
    serde_json::from_value(Value::String(name.to_owned())).ok()
}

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
    let kind = kind(&label).ok_or(Refused("an action of a kind not on the list"))?;
    let (what, args) = match rest.find('{') {
        Some(open) => {
            let args = serde_json::from_str::<Map<String, Value>>(&rest[open..])
                .map_err(|_| Refused("invalid action arguments"))?;
            (&rest[..open], args)
        }
        None => (rest, Map::new()),
    };
    let what = what.trim();
    let action = Action {
        kind,
        what: what.into(),
        args: args.into_iter().collect(),
    };
    action
        .check()
        .map_err(|_| Refused("an action the contract refuses"))?;
    Ok(action)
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
                ("selection", &mut answers.selection)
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
        if value.chars().any(char::is_control) {
            return Err(Refused("invalid answer"));
        }
        *field = value[..value.floor_char_boundary(ThoughtStep::TEXT_MOST)]
            .trim_end()
            .into();
    }
    if seen.is_empty() {
        return Err(Refused("missing answers"));
    }
    Ok(record)
}

#[cfg(test)]
mod tests;
