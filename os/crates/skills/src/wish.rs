//! One request from the lamp's voice transport. The agent's answer is
//! untrusted. Only the installed packer and manage helper put bytes on.
use pai_msgs::ActRequest;
use pai_skills::package;
use pai_voice::{
    made_skill::{self, Keeping},
    make_skill_agent::Agent,
};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

/// Bound the helper call even if the installer stops answering.
const CHANGE_WAIT: Duration = Duration::from_secs(10);

pub fn requested(args: &[String]) -> ExitCode {
    let [directory, installed, manage] = args else {
        return ExitCode::FAILURE;
    };
    let Ok(program) = std::env::current_exe() else {
        return ExitCode::FAILURE;
    };
    let keeping = Keeping {
        program,
        directory: PathBuf::from(directory),
        installed: PathBuf::from(installed),
        manage: PathBuf::from(manage),
    };
    let Ok(request) = serde_json::from_reader::<_, Value>(io::stdin().take(128 * 1024)) else {
        return ExitCode::FAILURE;
    };
    let Some(work) = request["work"].as_str().filter(|s| !s.trim().is_empty()) else {
        return ExitCode::FAILURE;
    };
    let reply = match request["op"].as_str() {
        Some(ActRequest::MAKE_SKILL) => {
            let Some(from) = request["from"].as_str() else {
                return ExitCode::FAILURE;
            };
            match make(&keeping, work, from) {
                Ok(made) => json!({"line":made_skill::on_line(&made),"name":made.name,"on":true}),
                Err(line) => json!({"line":line,"on":false}),
            }
        }
        Some(op @ (ActRequest::OFF_SKILL | ActRequest::REMOVE_SKILL)) => {
            let remove = op == ActRequest::REMOVE_SKILL;
            match change(&keeping, work, remove) {
                Ok(()) => {
                    let name = work.replace('-', " ");
                    let line = if remove {
                        format!("I removed {name}.")
                    } else {
                        format!("I turned off {name}.")
                    };
                    json!({"line":line,"changed":true})
                }
                Err(_) => {
                    json!({"line":"I couldn't change that skill. Check its name in the app.","changed":false})
                }
            }
        }
        _ => return ExitCode::FAILURE,
    };
    println!("{reply}");
    ExitCode::SUCCESS
}

fn make(keeping: &Keeping, words: &str, from: &str) -> Result<made_skill::Made, String> {
    let brief = made_skill::brief(words).map_err(str::to_owned)?;
    let unavailable = || "I couldn't reach my agent to make that skill.".to_owned();
    let agent = Agent::for_app().ok_or_else(unavailable)?;
    let (answer, asked) = pai_voice::make_skill_local::agent_candidate(&agent, &brief, from)
        .map_err(|_| unavailable())?;
    let made = made_skill::keep_asked(&answer, false, from, keeping, &asked)
        .map_err(|why| made_skill::not_made_line(&why.0))?;
    // The owner's request covers this package only. The manage helper
    // rechecks these exact bytes and atomically publishes the folder.
    if made.uses.code {
        made_skill::put_on_agreed(keeping, &made.sha256)
            .map_err(|why| made_skill::not_on_line(&why))?;
    } else {
        made_skill::put_on(keeping, &made).map_err(|why| made_skill::not_on_line(&why))?;
    }
    Ok(made)
}

fn change(keeping: &Keeping, name: &str, remove: bool) -> io::Result<()> {
    let missing = || io::Error::other("no such made skill");
    if !package::skill_name_ok(name) {
        return Err(missing());
    }
    let made = made_skill::kept_on_named(&keeping.directory, name)
        .filter(|m| m.name == name)
        .ok_or_else(missing)?;
    let mut stream = UnixStream::connect(&keeping.manage)?;
    let within = Some(CHANGE_WAIT);
    stream.set_read_timeout(within)?;
    stream.set_write_timeout(within)?;
    let body = json!({"change_made":{"name": name,"sha256":made.sha256,"remove":remove}});
    writeln!(stream, "{body}")?;
    let mut line = String::new();
    BufReader::new(stream.take(4096)).read_line(&mut line)?;
    let reply: Value = serde_json::from_str(&line)?;
    if reply["done"].is_null() {
        return Err(missing());
    }
    Ok(())
}
