//! pai-choice: the choice on the bus (`docs/choice.md`). It reads
//! `skills/impulses`, `mood/impulses`, `world/state`, the gate and
//! `robot/outcome`, publishes `policy/decisions`, and asks `mind/moment` and
//! `skills/run` ([`pai_choice::run`]). With no impulse raised it only
//! listens. It runs until SIGTERM or SIGINT; a loop that fails is started
//! again after 5 s, so the choice never stops for good while it runs.
use pai_bus::Bus;
use pai_choice::clock::Reading;
use pai_choice::run::Time;
use pai_local_time::LocalTime;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const USAGE: &str = "usage: pai-choice [--bus-root ABSOLUTE_DIR] [--utc-offset-minutes N | --zone system|NAME] [--clock-file FILE --boot-id ID]\n\
  --bus-root            the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --zone                the lamp's own time zone (system: /etc/localtime, as setup writes it) or a\n\
                        zone's name, for the people's kept rules (no hello before nine); a zone that\n\
                        cannot be read ends the start\n\
  --utc-offset-minutes  in place of the zone: minutes east of UTC, -720 to 840\n\
  --clock-file          with --boot-id: run on another clock, as the virtual lamp's scripted desk\n\
                        does (pai-sim scene-clock: DIR/scene-clock and pai-sim-scene): a file of\n\
                        MONOTONIC_US WALL_MS, read at each use. Its topics and its own times follow\n\
                        it; its asks and claims stay on the host's clock";
/// After a loop that failed, the wait before the next.
const AGAIN_AFTER: Duration = Duration::from_secs(5);

/// What the command line says.
#[derive(Debug, Default, PartialEq)]
struct Arguments {
    bus: Option<PathBuf>,
    zone: Option<String>,
    utc_offset_minutes: Option<i32>,
    /// Another clock to run on: its file and its boot id.
    clock: Option<(PathBuf, String)>,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut parsed = Arguments::default();
    let (mut clock_file, mut boot_id) = (None, None);
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or(format!("{flag} needs a value"));
        let twice = match flag.as_str() {
            "--bus-root" => {
                let root = PathBuf::from(value()?);
                if !root.is_absolute() {
                    return Err("--bus-root is an absolute directory".into());
                }
                parsed.bus.replace(root).is_some()
            }
            "--zone" => {
                let zone = value()?;
                if zone.is_empty() {
                    return Err("--zone is system or a time zone's name".into());
                }
                parsed.zone.replace(zone).is_some()
            }
            "--utc-offset-minutes" => {
                let minutes = value()?
                    .parse::<i32>()
                    .ok()
                    .filter(|minutes| (-720..=840).contains(minutes))
                    .ok_or("--utc-offset-minutes is a whole number from -720 to 840")?;
                parsed.utc_offset_minutes.replace(minutes).is_some()
            }
            "--clock-file" => clock_file.replace(PathBuf::from(value()?)).is_some(),
            "--boot-id" => {
                let boot = value()?;
                if boot.is_empty() {
                    return Err("--boot-id is the other clock's boot id".into());
                }
                boot_id.replace(boot).is_some()
            }
            other => return Err(format!("unknown argument: {other}")),
        };
        if twice {
            return Err(format!("{flag} is given twice"));
        }
    }
    if parsed.zone.is_some() && parsed.utc_offset_minutes.is_some() {
        return Err("--zone and --utc-offset-minutes are one or the other".into());
    }
    parsed.clock = match (clock_file, boot_id) {
        (None, None) => None,
        (Some(file), Some(boot)) => Some((file, boot)),
        _ => return Err("--clock-file and --boot-id go together".into()),
    };
    Ok(parsed)
}

fn note(line: String) {
    eprintln!("pai-choice: {line}");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let arguments = match parse(args.into_iter()) {
        Ok(arguments) => arguments,
        Err(error) => {
            eprintln!("pai-choice: {error}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match start(&arguments) {
        Ok(()) => {
            note("stopped on purpose".into());
            ExitCode::SUCCESS
        }
        Err(error) => {
            note(format!("not started: {error}"));
            ExitCode::FAILURE
        }
    }
}

fn start(arguments: &Arguments) -> std::io::Result<()> {
    // The zone first: one that cannot be read ends the start, never a
    // silent UTC (#820).
    let local = match (&arguments.zone, arguments.utc_offset_minutes) {
        (Some(zone), _) => Some(Arc::new(LocalTime::zone(zone)?)),
        (None, Some(minutes)) => Some(Arc::new(LocalTime::Offset(minutes))),
        (None, None) => None,
    };
    // Asks and claims stay on the host's clock, the one every actor runs
    // on: a server judges a request's time on its own clock and drops one
    // stamped on another boot unseen. Only the topics follow another clock.
    let asks = match &arguments.bus {
        Some(root) => Bus::new(root)?,
        None => Bus::from_environment()?,
    };
    let (bus, time) = match &arguments.clock {
        None => (asks.clone(), Time::host()),
        Some((file, boot)) => {
            let reading = Reading::attach(file)?;
            let (wall, monotonic) = (Arc::clone(&reading), Arc::clone(&reading));
            let bus = asks
                .clone()
                .clocks(move || wall.now().1, move || monotonic.now().0)
                .boot_id(Some(boot));
            let (wall, monotonic) = (Arc::clone(&reading), reading);
            note(format!("on the clock in {} (boot {boot})", file.display()));
            let time = Time {
                monotonic_us: Box::new(move || monotonic.now().0),
                wall_ms: Box::new(move || wall.now().1),
                other: true,
            };
            (bus, time)
        }
    };
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    note(format!(
        "started bus_root={}{}",
        bus.root().display(),
        arguments
            .zone
            .as_ref()
            .map_or_else(String::new, |zone| format!(" zone={zone}"))
    ));
    let stopped = || stop.load(Ordering::Relaxed);
    while !stopped() {
        if let Err(error) =
            pai_choice::run::run_on(&bus, &asks, local.as_deref(), &note, &stopped, &time)
        {
            note(format!(
                "the choice stopped, starting again in 5 s: {error}"
            ));
            let again = Instant::now() + AGAIN_AFTER;
            while !stopped() && Instant::now() < again {
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Result<Arguments, String> {
        parse(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn the_units_line_is_read_and_a_wrong_one_refused() {
        assert_eq!(
            parsed(&["--zone", "system", "--bus-root", "/run/pai-bus"]),
            Ok(Arguments {
                bus: Some("/run/pai-bus".into()),
                zone: Some("system".into()),
                utc_offset_minutes: None,
                clock: None,
            })
        );
        assert_eq!(
            parsed(&["--utc-offset-minutes", "420"])
                .unwrap()
                .utc_offset_minutes,
            Some(420)
        );
        assert!(parsed(&["--bus-root", "run/pai-bus"]).is_err());
        assert!(parsed(&["--zone", "system", "--utc-offset-minutes", "0"]).is_err());
        assert!(parsed(&["--utc-offset-minutes", "900"]).is_err());
        assert!(parsed(&["--zone", "system", "--zone", "UTC"]).is_err());
        assert!(parsed(&["--zone"]).is_err());
        assert!(parsed(&["--hello"]).is_err());
        // The virtual lamp's scene clock: both or neither.
        assert_eq!(
            parsed(&[
                "--clock-file",
                "/d/scene-clock",
                "--boot-id",
                "pai-sim-scene"
            ])
            .unwrap()
            .clock,
            Some(("/d/scene-clock".into(), "pai-sim-scene".into()))
        );
        assert!(parsed(&["--clock-file", "/d/scene-clock"]).is_err());
        assert!(parsed(&["--boot-id", "pai-sim-scene"]).is_err());
    }
}
