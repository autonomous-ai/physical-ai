//! The computers a person's work can go to, as `pai-tasks` answers them on `tasks/targets`, and the
//! name each is called by. `pai-mind` tells the model of them and `pai-act` finds the one a person
//! chose; both read this, so a name is the same one to both.
use serde_json::Value;

/// The robot's own target, which is no computer.
pub const OWN_TARGET: &str = "lamp";
/// The robot itself, as `work_goes_to` names it.
pub const ROBOT: &str = "robot";
/// The first computer's alias, the one made from no name.
pub const OFFICE: &str = "office";

/// No such computer among them.
pub const NO_COMPUTER: &str = "no_such_computer";
/// No agent there that could do the work.
pub const NO_AGENT: &str = "no_agent_there";

/// One computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Computer<'a> {
    /// What the model calls it, and nobody else among them is called: its own name, as its owner gave it
    /// and says it. One with none is `office`, or its number, and so is one called as the robot is.
    pub name: String,
    /// `pai-tasks`' own name for it.
    pub alias: &'a str,
    /// Its own agent first, unless that isn't installed there, then the others known on it.
    pub agents: Vec<&'a str>,
    /// Whether it is on, when that is known.
    pub online: Option<bool>,
}

/// The longest a place can be named ([`place_named`]): an agent's name on a computer's own, which
/// `pai-tasks` keeps to 64 bytes each, and the number of one that shares its name.
const PLACE_MOST: usize = 64 + 4 + 64 + 4;

/// Every computer in a `tasks/targets` answer, `office` first.
pub fn computers(answer: &Value) -> Vec<Computer<'_>> {
    let targets = answer["targets"].as_array().into_iter().flatten();
    let mut targets: Vec<(&str, &Value)> = targets
        .filter_map(|target| Some((target["alias"].as_str()?, target)))
        .filter(|(alias, _)| *alias != OWN_TARGET)
        .collect();
    targets.sort_by_key(|(alias, _)| *alias != OFFICE);
    let mut names: Vec<String> = Vec::new();
    for (at, (alias, target)) in targets.iter().enumerate() {
        let own = target["name"].as_str().map(str::trim);
        let own = own.filter(|name| !name.is_empty() && !same(name, ROBOT));
        let name = match own {
            Some(own) => own.to_owned(),
            None if *alias == OFFICE => OFFICE.to_owned(),
            None => format!("computer {}", at + 1),
        };
        let taken = |name: &str| names.iter().any(|other| same(other, name));
        let numbered = (2..).map(|n| format!("{name} {n}"));
        let mut free = std::iter::once(name.clone()).chain(numbered);
        names.extend(free.find(|name| !taken(name)));
    }
    targets
        .into_iter()
        .zip(names)
        .map(|((alias, target), name)| {
            let first = word(&target["engine"]).filter(|_| target["installed"] != false);
            let others = target["agents"].as_array().into_iter().flatten();
            let mut agents: Vec<&str> = Vec::new();
            for agent in first.into_iter().chain(others.filter_map(word)) {
                if !agents.contains(&agent) {
                    agents.push(agent);
                }
            }
            Computer {
                name,
                alias,
                agents,
                online: match target["status"].as_str() {
                    Some("online") => Some(true),
                    Some("offline") => Some(false),
                    _ => None,
                },
            }
        })
        .collect()
}

/// Where work may be said to go in a `tasks/targets` answer, each as [`computer_for`] finds it: the
/// computers first, then, where a computer has several agents, each of them on it.
pub fn places(computers: &[Computer<'_>]) -> Vec<String> {
    let names = computers.iter().map(|computer| computer.name.clone());
    let with = (computers.iter())
        .filter(|computer| computer.agents.len() > 1)
        .flat_map(|computer| {
            let on = |agent: &&str| format!("{agent} on {}", computer.name);
            computer.agents.iter().map(on)
        });
    names.chain(with).collect()
}

/// A place that work was asked to go to, as it was named: [`ROBOT`], or what may be a computer's name,
/// with an agent before it or not. Which there are only [`computer_for`] can say. None when it can be no
/// name.
pub fn place_named(value: &str) -> Option<String> {
    let value = value.trim();
    if same(value, ROBOT) {
        return Some(ROBOT.to_owned());
    }
    let named = (1..=PLACE_MOST).contains(&value.len()) && !value.chars().any(char::is_control);
    named.then(|| value.to_owned())
}

/// The computer `place` names (`Studio`, or `claude on Studio`), and the agent on it that does the work:
/// the one named, else its own; or why there is none.
pub fn computer_for<'a>(
    answer: &'a Value,
    place: &str,
) -> Result<(Computer<'a>, &'a str), &'static str> {
    let place = place.trim();
    let mut found = Err(NO_COMPUTER);
    for computer in computers(answer) {
        if same(&computer.name, place) {
            let agent = computer.agents.first().copied().ok_or(NO_AGENT)?;
            return Ok((computer, agent));
        }
        let on = |agent: &&&str| same(&format!("{agent} on {}", computer.name), place);
        if let Some(agent) = computer.agents.iter().find(on).copied() {
            return Ok((computer, agent));
        }
        let its = format!(" on {}", computer.name.to_lowercase());
        if place.to_lowercase().ends_with(&its) {
            found = Err(NO_AGENT);
        }
    }
    found
}

/// The same name, however it is written.
fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

/// Where new work goes now, as [`crate::Setting`]'s `work_goes_to` names it: the agent and computer a
/// person chose, or the robot itself. None when the one chosen is no longer among the computers.
pub fn work_goes_to(answer: &Value) -> Option<String> {
    let chosen = &answer["remote_default"];
    let Some(alias) = chosen["computer"].as_str() else {
        return Some(ROBOT.to_owned());
    };
    let computers = computers(answer);
    let computer = computers.iter().find(|computer| computer.alias == alias)?;
    Some(match word(&chosen["agent"]) {
        Some(agent) => format!("{agent} on {}", computer.name),
        None => computer.name.clone(),
    })
}

/// An agent as `pai-tasks` has it: one short word.
fn word(value: &Value) -> Option<&str> {
    value.as_str().filter(|word| is_word(word))
}

/// Whether `word` could be an agent's name: one short word.
fn is_word(word: &str) -> bool {
    (1..=64).contains(&word.len())
        && word
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn where_work_goes_is_told_by_the_name_the_computer_is_listed_under() {
        let mut answer = json!({"targets": [
            {"alias": "lamp", "engine": "hermes"},
            {"alias": "ana-s-mac", "engine": "codex", "agents": ["codex", "claude"]},
            {"alias": "office", "engine": "codex", "status": "online"},
        ]});
        let listed = computers(&answer);
        assert_eq!(listed[0].name, OFFICE);
        assert_eq!(listed[1].name, "computer 2");
        assert_eq!(listed[1].alias, "ana-s-mac");
        let places = places(&listed);
        let there = [
            "office",
            "computer 2",
            "codex on computer 2",
            "claude on computer 2",
        ];
        assert_eq!(places, there);
        // Each is one that work can be sent to.
        for place in &places {
            assert_eq!(place_named(place).as_deref(), Some(place.as_str()));
            assert!(computer_for(&answer, place).is_ok(), "{place}");
        }
        assert_eq!(work_goes_to(&answer).as_deref(), Some(ROBOT));
        answer["remote_default"] = json!({"computer": "ana-s-mac", "agent": "claude"});
        assert_eq!(
            work_goes_to(&answer).as_deref(),
            Some("claude on computer 2")
        );
        // One that is paired no more is not told as another.
        answer["remote_default"]["computer"] = json!("gone");
        assert_eq!(work_goes_to(&answer), None);
    }

    /// Its owner says "on the Studio": that is what it is called, and each name is one computer's alone.
    #[test]
    fn a_computer_is_called_as_its_owner_calls_it() {
        let answer = json!({"targets": [
            {"alias": "lamp", "engine": "hermes", "name": "Lamp"},
            {"alias": "macbook-air", "engine": "codex", "name": "MacBook Air"},
            {"alias": "macbook-air-2", "engine": "claude", "name": "macbook air"},
            {"alias": "office", "engine": "claude", "agents": ["codex"], "name": "Work on the go"},
            {"alias": "robot", "engine": "claude", "name": "Robot"},
            {"alias": "bare", "engine": "claude", "installed": false},
        ]});
        let listed = computers(&answer);
        let names: Vec<&str> = listed.iter().map(|one| one.name.as_str()).collect();
        let called = [
            "Work on the go",
            "MacBook Air",
            "macbook air 2",
            "computer 4",
            "computer 5",
        ];
        assert_eq!(names, called);
        for (place, found) in [
            ("macbook AIR", Ok(("macbook-air", "codex"))),
            ("MacBook Air 2", Ok(("macbook-air-2", "claude"))),
            ("Work on the go", Ok(("office", "claude"))),
            ("Codex on work on the go", Ok(("office", "codex"))),
            ("computer 4", Ok(("robot", "claude"))),
            ("codex on computer 4", Err(NO_AGENT)),
            ("computer 5", Err(NO_AGENT)),
            ("the go", Err(NO_COMPUTER)),
            ("Lamp", Err(NO_COMPUTER)),
        ] {
            let went =
                computer_for(&answer, place).map(|(computer, agent)| (computer.alias, agent));
            assert_eq!(went, found, "{place}");
        }
        assert_eq!(place_named(" Robot ").as_deref(), Some(ROBOT));
        for none in ["", "  ", "Stu\ndio", &"a".repeat(PLACE_MOST + 1)] {
            assert_eq!(place_named(none), None, "{none:?}");
        }
    }
}
