//! `pai-mind-eval --cases DIR --arm NAME=URL [--arm ...]`: play every case
//! against each arm and print the report.

use pai_mind_eval::{
    case,
    http::{Endpoint, MomentIn},
    run::{self, Arm, HttpArm},
};
use std::path::PathBuf;

const USAGE: &str = "pai-mind-eval --cases DIR --arm NAME=URL [--arm NAME=URL ...] [--token-file FILE] [--model NAME] [--moment field|system] [--provides NEED,..]\n  URL is http://127.0.0.1:PORT/v1 (loopback only). --moment field: send the moment as `pai_moment` (pai-mind); system: tell it in words (a plain model).";

fn main() {
    if let Err(why) = go() {
        eprintln!("pai-mind-eval: {why}\n{USAGE}");
        std::process::exit(2);
    }
}

fn go() -> Result<(), String> {
    let mut cases_dir = None;
    let mut arms = Vec::new();
    let mut token = None;
    let mut model = "lamp-mind".to_owned();
    let mut moment_in = MomentIn::Field;
    let mut provides = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--cases" => cases_dir = Some(PathBuf::from(value()?)),
            "--arm" => arms.push(value()?),
            "--token-file" => {
                let path = value()?;
                token = Some(
                    std::fs::read_to_string(&path)
                        .map_err(|e| format!("{path}: {e}"))?
                        .trim()
                        .to_owned(),
                );
            }
            "--model" => model = value()?,
            "--moment" => {
                moment_in = match value()?.as_str() {
                    "field" => MomentIn::Field,
                    "system" => MomentIn::System,
                    other => return Err(format!("--moment {other}: field or system")),
                };
            }
            "--provides" => provides = value()?.split(',').map(str::to_owned).collect(),
            _ => return Err(format!("{arg}: unknown")),
        }
    }
    let cases = case::load(&cases_dir.ok_or("--cases DIR")?)?;
    if arms.is_empty() {
        return Err("at least one --arm".into());
    }
    let mut played: Vec<Box<dyn Arm>> = Vec::new();
    for spec in arms {
        let (name, url) = spec
            .split_once('=')
            .ok_or_else(|| format!("{spec}: NAME=URL"))?;
        played.push(Box::new(HttpArm {
            name: name.to_owned(),
            endpoint: Endpoint::parse(url, token.clone(), &model, moment_in)?,
            provides: provides.clone(),
        }));
    }
    let rows = run::run(&cases, &mut played);
    print!("{}", run::report(&rows));
    Ok(())
}
