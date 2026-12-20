//! `pai-mind-eval --arm NAME=URL [--arm ...]`: play every case in
//! `os/evals/mind/` against each arm and print the report.

use pai_mind_eval::{
    case,
    http::{Endpoint, MomentIn},
    run::{self, Arm, HttpArm},
};

const USAGE: &str = "pai-mind-eval --arm NAME=URL [--arm NAME=URL ...] [--token-file FILE] [--model NAME] [--moment field|system] [--provides NEED,..] [--offers ARM=verb,verb ...]\n  URL is http://127.0.0.1:PORT/v1 (loopback only). --moment field: send the moment as `pai_moment` (pai-mind); system: tell it in words (a plain model).";

fn main() {
    if let Err(why) = go() {
        eprintln!("pai-mind-eval: {why}\n{USAGE}");
        std::process::exit(2);
    }
}

fn go() -> Result<(), String> {
    let mut arms = Vec::new();
    let mut token = None;
    let mut model = "lamp-mind".to_owned();
    let mut moment_in = MomentIn::Field;
    let mut provides = Vec::new();
    let mut offered: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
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
            "--offers" => {
                let spec = value()?;
                let (arm, verbs) = spec.split_once('=').ok_or("--offers ARM=verb,verb")?;
                offered.insert(
                    arm.to_owned(),
                    verbs.split(',').map(str::to_owned).collect(),
                );
            }
            "--provides" => provides = value()?.split(',').map(str::to_owned).collect(),
            _ => return Err(format!("{arg}: unknown")),
        }
    }
    let cases = case::load_default()?;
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
            offered: offered.get(name).cloned(),
        }));
    }
    let rows = run::run(&cases, &mut played);
    print!("{}", run::report(&rows));
    Ok(())
}
