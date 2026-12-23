//! The door (`docs/models.md`; the PM's 05:05, 06:36 and 08:23 on #12464): which model each program
//! asks, and where. One line a program, `PROGRAM MODEL [BASE]`, `#` starting a comment: the robot's
//! own lines (`os/deploy/robots/lamp/models`, built in), then the owner's file (`/etc/pai/models`),
//! which goes over them line by line. `pai-models` answers a program's line on `models/route`
//! (`pai_msgs::model_route`) before each of its model calls, reading the files again each time, so
//! one line swaps a model at the next call, and no program holds a rule about model names. The key
//! is never in the door.
use pai_msgs::model_route::{Answer, From, MOST_BYTES, is_program};
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

/// The robot's own lines, built in.
pub const ROBOT: &str = include_str!("../../../deploy/robots/lamp/models");
/// The owner's file, read when it is there.
pub const OWNER: &str = "/etc/pai/models";

/// The units that may ask: every program that calls a model. Each is answered its own line only.
pub const CALLERS: &[pai_bus::service::Writer] = &[
    pai_bus::service::Writer::new("pai-thought.service", "root"),
    pai_bus::service::Writer::new("pai-mind.service", "root"),
];

/// One program's line: its model, and the base it asks it on (none: its settings' own).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub model: String,
    pub base: Option<String>,
}

/// Whether `base` may be asked: https, or plain http on loopback.
pub fn allowed_base(base: &str) -> bool {
    if let Some(rest) = base.strip_prefix("https://") {
        return !rest.is_empty();
    }
    base.strip_prefix("http://").is_some_and(|rest| {
        let host = rest.split(['/', '?']).next().unwrap_or("");
        let host = host.rsplit_once(':').map_or(host, |(host, _)| host);
        matches!(host, "127.0.0.1" | "localhost" | "[::1]")
    })
}

/// Every program's line in `text`. A line that isn't `PROGRAM MODEL [BASE]`, a name that isn't a
/// program's, a program named twice, a word over the message's bound, or a base that isn't https
/// (or plain http on loopback) is refused, with its number.
pub fn parse(text: &str) -> Result<BTreeMap<String, Line>, String> {
    let mut lines = BTreeMap::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let (program, model, base) = match words.as_slice() {
            [program, model] => (*program, *model, None),
            [program, model, base] => (*program, *model, Some(base.trim_end_matches('/'))),
            _ => return Err(format!("line {}: not PROGRAM MODEL [BASE]", n + 1)),
        };
        if !is_program(program) {
            return Err(format!(
                "line {}: {program:?} is not a program's name",
                n + 1
            ));
        }
        if model.len() > MOST_BYTES || base.is_some_and(|base| base.len() > MOST_BYTES) {
            return Err(format!("line {}: a word over {MOST_BYTES} bytes", n + 1));
        }
        if let Some(base) = base
            && !allowed_base(base)
        {
            return Err(format!(
                "line {}: {program}'s base must be https (or plain http on loopback)",
                n + 1
            ));
        }
        let line = Line {
            model: model.to_owned(),
            base: base.map(str::to_owned),
        };
        if lines.insert(program.to_owned(), line).is_some() {
            return Err(format!("line {}: {program} is named twice", n + 1));
        }
    }
    Ok(lines)
}

/// `program`'s answer: the robot's line, the owner's file at `owner` over it when that file is
/// there and names the program. An owner's file that isn't there is the robot's lines alone; one
/// that can't be read or parsed is an error, said as the file and why, and the robot's line is not
/// answered in its place (an owner's broken file is theirs to fix, not to be passed over).
pub fn answer(program: &str, owner: &Path) -> Result<Answer, String> {
    let robot = parse(ROBOT).map_err(|why| format!("the robot's door: {why}"))?;
    let mut found = robot.get(program).cloned().map(|line| (line, From::Robot));
    match std::fs::read_to_string(owner) {
        Ok(text) => {
            let owners = parse(&text).map_err(|why| format!("{}: {why}", owner.display()))?;
            if let Some(line) = owners.get(program) {
                found = Some((line.clone(), From::Owner));
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("{}: {error}", owner.display())),
    }
    Ok(match found {
        Some((line, from)) => Answer {
            program: program.to_owned(),
            model: Some(line.model),
            base: line.base,
            from,
        },
        None => Answer {
            program: program.to_owned(),
            model: None,
            base: None,
            from: From::None,
        },
    })
}

/// Which program a request asks for: the caller's own, by its unit; with no unit named (a host
/// with no systemd, the virtual lamp), the program it names. A unit asking for another program's
/// line is refused.
pub fn asked(unit: Option<&str>, body: &serde_json::Value) -> Result<String, String> {
    let named = body.get("program").and_then(serde_json::Value::as_str);
    match (unit.and_then(|unit| unit.strip_suffix(".service")), named) {
        (Some(own), Some(named)) if own != named => Err(format!("{own} may ask its own line only")),
        (Some(own), _) => Ok(own.to_owned()),
        (None, Some(named)) if is_program(named) => Ok(named.to_owned()),
        _ => Err("no program named".to_owned()),
    }
}

#[cfg(test)]
mod tests;
