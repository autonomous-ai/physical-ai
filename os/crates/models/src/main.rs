//! `pai-models --bus-root DIR [--owner FILE]`: the door (`docs/models.md`). It answers each program
//! its line on the bus's `models/route`, read from the robot's lines and the owner's file at each
//! ask, until SIGTERM.
use pai_bus::Bus;
use pai_bus::service::Server;
use pai_msgs::model_route::{SERVICE, TYPE};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const USAGE: &str = "usage: pai-models --bus-root ABSOLUTE_DIR [--owner FILE]\n\
  --owner  the owner's lines over the robot's (default /etc/pai/models)";
/// Its name on the bus.
const SOURCE: &str = "models";
/// How long a wait for an ask is, between looks at the stop.
const TICK: Duration = Duration::from_millis(200);

struct Args {
    bus_root: PathBuf,
    owner: PathBuf,
}

fn args(mut given: impl Iterator<Item = String>) -> Result<Args, String> {
    let (mut bus_root, mut owner) = (None, PathBuf::from(pai_models::OWNER));
    while let Some(arg) = given.next() {
        let mut value = || given.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--bus-root" => bus_root = Some(PathBuf::from(value()?)),
            "--owner" => owner = PathBuf::from(value()?),
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    let bus_root: PathBuf = bus_root.ok_or("--bus-root is required")?;
    if !bus_root.is_absolute() {
        return Err("--bus-root must be absolute".into());
    }
    Ok(Args { bus_root, owner })
}

fn run(args: Args) -> Result<(), String> {
    // The robot's lines are checked once at start: a broken built-in door is no door.
    let robot =
        pai_models::parse(pai_models::ROBOT).map_err(|why| format!("the robot's door: {why}"))?;
    let bus = Bus::new(&args.bus_root).map_err(|error| format!("bus: {error}"))?;
    let mut server = Server::bind_private(&bus, SERVICE, TYPE, SOURCE, pai_models::CALLERS)
        .map_err(|error| format!("{SERVICE}: {error}"))?;
    eprintln!(
        "pai-models: started, {SERVICE} answered for {} from the robot's lines and {} over them",
        robot.keys().cloned().collect::<Vec<_>>().join(", "),
        args.owner.display()
    );
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(signal, Arc::clone(&stop))
            .map_err(|error| format!("signal: {error}"))?;
    }
    while !stop.load(Ordering::Acquire) {
        match server.recv(TICK) {
            Ok(Some(request)) => {
                let unit = request.caller.unit.clone();
                let result = pai_models::asked(unit.as_deref(), &request.body)
                    .and_then(|program| pai_models::answer(&program, &args.owner))
                    .and_then(|answer| {
                        serde_json::to_value(answer).map_err(|error| error.to_string())
                    });
                if let Err(why) = &result {
                    eprintln!(
                        "pai-models: {}: refused: {why}",
                        unit.as_deref().unwrap_or("a caller")
                    );
                }
                let _ = server.reply(request, result);
            }
            Ok(None) => {}
            Err(_) => std::thread::sleep(TICK),
        }
    }
    eprintln!("pai-models: stopped on purpose");
    Ok(())
}

fn main() -> ExitCode {
    match args(std::env::args().skip(1)).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("pai-models: {why}\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}
