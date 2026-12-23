//! pai-act: the shared action layer on the bus (`pai_act`). It reads
//! `act/request` from the lamp's own minds, gives each device one turn at a
//! time by rank, and writes the parts' requests. It runs until SIGTERM or
//! SIGINT; a loop that fails starts again after 5 s.
use pai_act::Act;
use pai_bus::Bus;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

const USAGE: &str = "usage: pai-act [--bus-root ABSOLUTE_DIR] [--clock-file FILE --boot-id ID]\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --clock-file  with --boot-id: run on another clock, as the virtual lamp's scripted desk does";
/// One turn of the loop at most this long.
const TICK: Duration = Duration::from_millis(10);
/// After a loop that failed to start, the wait before the next.
const AGAIN_AFTER: Duration = Duration::from_secs(5);

#[derive(Debug, Default, PartialEq)]
struct Args {
    bus: Option<PathBuf>,
    clock: Option<(PathBuf, String)>,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let (mut bus, mut clock_file, mut boot_id) = (None, None, None);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--bus-root" => {
                let root = PathBuf::from(args.next().ok_or("--bus-root needs a value")?);
                if !root.is_absolute() {
                    return Err("--bus-root is an absolute directory".into());
                }
                if bus.replace(root).is_some() {
                    return Err("--bus-root is given twice".into());
                }
            }
            "--clock-file" => {
                clock_file = Some(PathBuf::from(
                    args.next().ok_or("--clock-file needs a value")?,
                ));
            }
            "--boot-id" => boot_id = Some(args.next().ok_or("--boot-id needs a value")?),
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    let clock = match (clock_file, boot_id) {
        (Some(file), Some(boot)) => Some((file, boot)),
        (None, None) => None,
        _ => return Err("--clock-file and --boot-id go together".into()),
    };
    Ok(Args { bus, clock })
}

fn main() -> ExitCode {
    let args = match parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(why) => {
            eprintln!("pai-act: {why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    // On another clock, the bus stamps and expires by it and the turns are timed by it.
    let clock = match &args.clock {
        Some((file, boot)) => {
            let attached = pai_mind::clock::Reading::attach(file).and_then(|reading| {
                pai_mind::clock::run_on(Arc::clone(&reading), boot).map(|()| reading)
            });
            match attached {
                Ok(reading) => Some((reading, boot)),
                Err(error) => {
                    eprintln!("pai-act: clock: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        None => None,
    };
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        if let Err(error) = signal_hook::flag::register(signal, Arc::clone(&stop)) {
            eprintln!("pai-act: signal {signal} not taken: {error}");
            return ExitCode::FAILURE;
        }
    }
    eprintln!("pai-act: started, one turn per device by rank");
    while !stop.load(Ordering::Relaxed) {
        let bus = match &args.bus {
            Some(root) => Bus::new(root),
            None => Bus::from_environment(),
        };
        let bus = bus.map(|bus| match &clock {
            Some((reading, boot)) => {
                let (wall, monotonic) = (Arc::clone(reading), Arc::clone(reading));
                bus.clocks(move || wall.now().1, move || monotonic.now().0)
                    .boot_id(Some(boot))
            }
            None => bus,
        });
        let act =
            bus.and_then(|bus| Act::open(&bus, Box::new(|line| eprintln!("pai-act: {line}"))));
        let mut act = match act {
            Ok(act) => act,
            Err(error) => {
                eprintln!("pai-act: the bus didn't open: {error}; again in 5 s");
                thread::sleep(AGAIN_AFTER);
                continue;
            }
        };
        while !stop.load(Ordering::Relaxed) {
            act.poll(match &clock {
                Some(_) => pai_mind::clock::now_us(),
                None => pai_ipc::monotonic_us(),
            });
            thread::sleep(TICK);
        }
    }
    eprintln!("pai-act: stopped on purpose");
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_takes_the_bus_root_and_a_clock_with_its_boot() {
        let args = |list: &[&str]| parse(list.iter().map(|arg| arg.to_string()));
        assert_eq!(args(&[]), Ok(Args::default()));
        assert_eq!(
            args(&["--bus-root", "/run/pai-bus"]).map(|args| args.bus),
            Ok(Some(PathBuf::from("/run/pai-bus")))
        );
        assert_eq!(
            args(&["--clock-file", "/d/clock", "--boot-id", "b"]).map(|args| args.clock),
            Ok(Some((PathBuf::from("/d/clock"), "b".to_owned())))
        );
        assert!(args(&["--clock-file", "/d/clock"]).is_err());
        assert!(args(&["--boot-id", "b"]).is_err());
        assert!(args(&["--bus-root", "relative"]).is_err());
        assert!(args(&["--bus-root", "/a", "--bus-root", "/b"]).is_err());
        assert!(args(&["--other"]).is_err());
    }
}
