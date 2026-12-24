//! The executive as a process: `pai-actions --dir ABSOLUTE_DIR ...`.
//!
//! It runs until it is killed. The standard library cannot catch a signal
//! and this crate takes in nothing that can, so SIGTERM ends it where it
//! stands, between calls or in one; a call it was in is not answered and
//! the voice tells its model so. The directory is the unit's runtime
//! directory, which systemd removes, and with it the list of what the lamp
//! can do: the voice then offers its model none of it.

use pai_actions::{Executive, light::BusLight};
use std::{path::PathBuf, process::ExitCode, sync::atomic::AtomicBool};

const USAGE: &str = "usage: pai-actions --dir ABSOLUTE_DIR [--bus-root ABSOLUTE_DIR]";
const HELP: &str = "The lamp's executive: carries out what the voice's model asks the lamp to do to itself.\n\
  --dir        where tools.json, call.sock and ready are kept (the unit's runtime directory)\n\
  --bus-root   the bus's directory for private actions/call; with it the light functions are offered while the ring's owner says what it shows\n\
  PAI_SCHEDULE_TOOLS=on enables six reminder tools, asked of Schedule on the bus's schedule/call with --bus-root, else on PAI_SCHEDULE_SOCKET, an absolute socket path (default /run/pai-schedule/call.sock). Other switch values leave the old tool list unchanged.";

#[derive(Debug, Default, Eq, PartialEq)]
struct Arguments {
    dir: PathBuf,
    bus: Option<PathBuf>,
}

fn parse(arguments: impl Iterator<Item = String>) -> Result<Option<Arguments>, String> {
    let mut parsed = Arguments::default();
    let mut dir = None;
    let mut arguments = arguments;
    while let Some(option) = arguments.next() {
        if option == "--help" || option == "-h" {
            return Ok(None);
        }
        let value = arguments
            .next()
            .ok_or_else(|| format!("{option} needs a value"))?;
        let absolute = |value: &str| -> Result<PathBuf, String> {
            let path = PathBuf::from(value);
            path.is_absolute()
                .then_some(path)
                .ok_or_else(|| format!("{option} must be an absolute path"))
        };
        match option.as_str() {
            "--dir" => dir = Some(absolute(&value)?),
            "--bus-root" => parsed.bus = Some(absolute(&value)?),
            // A unit from before the volume was the voice's still passes these: taken and ignored.
            "--mixer-card" | "--mixer-control" | "--volume-ceiling" | "--caps-dir" => {}
            other => return Err(format!("unknown option {other}")),
        }
    }
    parsed.dir = dir.ok_or("--dir is required")?;
    Ok(Some(parsed))
}

fn main() -> ExitCode {
    // Its log lines never block it or end it, and its last ones reach the
    // journal (`pai_ipc::log_relay`).
    let _log = pai_ipc::log_relay::guard();
    let arguments = match parse(std::env::args().skip(1)) {
        Ok(Some(arguments)) => arguments,
        Ok(None) => {
            println!("{USAGE}\n\n{HELP}");
            return ExitCode::SUCCESS;
        }
        Err(why) => {
            eprintln!("pai-actions: {why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let schedule = match pai_actions::schedule::Adapter::from_environment() {
        Ok(adapter) => adapter,
        Err(error) => {
            eprintln!("pai-actions: invalid Schedule configuration: {error}");
            return ExitCode::from(2);
        }
    };
    // With a bus, the reminder tools ask Schedule on its bus service, never
    // its socket (#10152); a bus root that can't be used leaves them on the
    // socket, said once.
    let schedule = match (schedule, arguments.bus.as_deref()) {
        (Some(adapter), Some(root)) => match pai_bus::Bus::new(root) {
            Ok(bus) => Some(adapter.on_bus(&bus)),
            Err(error) => {
                eprintln!(
                    "pai-actions: Schedule stays on its socket: the bus root cannot be used: {error}"
                );
                Some(adapter)
            }
        },
        (schedule, _) => schedule,
    };
    // The lamp's health hears from this part on the same bus.
    let health = arguments.bus.as_ref().and_then(|root| {
        pai_bus::Bus::new(root)
            .and_then(|bus| {
                bus.publisher_declared(
                    pai_msgs::Diagnostic::TOPIC,
                    &pai_msgs::Diagnostic::declaration(),
                    "actions",
                )
            })
            .inspect_err(|error| eprintln!("pai-actions: its health is not said: {error}"))
            .ok()
    });
    let bus = arguments.bus.map(pai_bus::Bus::new);
    // Brain v3: each act ends with this actor's own robot/outcome.
    if let Some(Ok(bus)) = &bus
        && let Err(error) = pai_ipc::robot_outcome::start(bus, pai_msgs::Actor::Actions, "actions")
    {
        eprintln!("pai-actions: robot/outcome is not said: {error}");
    }
    // Brain v3: an act `gate/hold` holds is not started.
    if let Some(Ok(bus)) = &bus {
        pai_actions::gate::start(bus);
    }
    let calls = match &bus {
        Some(Ok(bus)) => match pai_actions::server::bind_calls(bus) {
            Ok(server) => Some(server),
            Err(error) => {
                eprintln!("pai-actions: cannot bind actions/call: {error}");
                return ExitCode::FAILURE;
            }
        },
        _ => None,
    };
    let light = match bus {
        Some(Ok(bus)) => match BusLight::new(bus) {
            Ok(light) => Some(light),
            Err(error) => {
                eprintln!("pai-actions: no light: {error}");
                None
            }
        },
        Some(Err(error)) => {
            eprintln!("pai-actions: no light: the bus root cannot be used: {error}");
            None
        }
        None => None,
    };
    let mut executive = Executive { light };
    match pai_actions::server::serve_with_calls(
        &arguments.dir,
        &mut executive,
        &AtomicBool::new(false),
        health,
        schedule.as_ref(),
        calls,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-actions: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> Result<Option<Arguments>, String> {
        parse(text.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn the_options_are_read_and_anything_else_is_refused_with_the_reason() {
        let all = of("--dir /run/pai-actions --bus-root /run/pai-bus")
            .unwrap()
            .unwrap();
        assert_eq!(
            all,
            Arguments {
                dir: "/run/pai-actions".into(),
                bus: Some("/run/pai-bus".into()),
            }
        );
        assert_eq!(of("--dir /run/x").unwrap().unwrap().bus, None);
        let before = of(
            "--dir /run/pai-actions --mixer-card allwinnerhdmi --mixer-control Speaker --volume-ceiling 100 --bus-root /run/pai-bus",
        );
        assert_eq!(before.unwrap().unwrap(), all);
        assert_eq!(of("--help").unwrap(), None);
        for refused in [
            "",
            "--dir relative",
            "--dir /run/x --bus-root relative",
            "--dir /run/x --loud yes",
            "--dir",
        ] {
            assert!(of(refused).is_err(), "{refused:?}");
        }
    }
}
