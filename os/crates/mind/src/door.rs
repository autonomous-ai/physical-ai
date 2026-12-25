//! The door: which model each program asks, and where (the PM's 05:05 and 06:36 on #12464). One
//! line a program, `PROGRAM MODEL [BASE]`: the robot's own lines
//! (`os/deploy/robots/lamp/models`, built in), then the owner's file (`/etc/pai/models`, or
//! `--models FILE`), which overrides them line by line. So one line swaps a program's model, and
//! no program holds a rule about model names. The key is never in the door.
use crate::model::allowed_url;
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

/// The robot's own lines, built in.
pub const ROBOT: &str = include_str!("../../../deploy/robots/lamp/models");
/// The owner's file, read when it is there.
pub const OWNER: &str = "/etc/pai/models";
/// The stream's name in the door: its model is asked whom a line was said to as well
/// ([`crate::for_me`]).
pub const PROGRAM: &str = "pai-thought";

/// One program's line: its model, and the base it asks it on (none: its settings' own).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub model: String,
    pub base: Option<String>,
}

/// Every program's line in `text`. A line that isn't `PROGRAM MODEL [BASE]`, a program named
/// twice, or a base that isn't https (or plain http on loopback) is refused, with its number.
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
        let named = program.strip_prefix("pai-").is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        });
        if !named {
            return Err(format!(
                "line {}: {program:?} is not a program's name",
                n + 1
            ));
        }
        if let Some(base) = base
            && !allowed_url(base)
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

/// `program`'s line: the robot's, then the owner's file at `owner` over it when that file is
/// there. With it, where it came from, for the journal. A robot's or an owner's file that can't
/// be read or parsed is an error; an owner's file that isn't there is the robot's lines alone.
pub fn line(program: &str, owner: &Path) -> Result<Option<(Line, String)>, String> {
    let mut found = parse(ROBOT)
        .map_err(|why| format!("the robot's door: {why}"))?
        .remove(program)
        .map(|line| (line, "the robot's door".to_owned()));
    match std::fs::read_to_string(owner) {
        Ok(text) => {
            let mut owners = parse(&text).map_err(|why| format!("{}: {why}", owner.display()))?;
            if let Some(line) = owners.remove(program) {
                found = Some((line, owner.display().to_string()));
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("{}: {error}", owner.display())),
    }
    Ok(found)
}
