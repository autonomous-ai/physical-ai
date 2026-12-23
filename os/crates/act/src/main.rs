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

const USAGE: &str = "usage: pai-act [--bus-root ABSOLUTE_DIR]\n\
  --bus-root  the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)";
/// One turn of the loop at most this long.
const TICK: Duration = Duration::from_millis(10);
/// After a loop that failed to start, the wait before the next.
const AGAIN_AFTER: Duration = Duration::from_secs(5);

fn parse(mut args: impl Iterator<Item = String>) -> Result<Option<PathBuf>, String> {
    let mut bus = None;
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
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(bus)
}

fn main() -> ExitCode {
    let root = match parse(std::env::args().skip(1)) {
        Ok(root) => root,
        Err(why) => {
            eprintln!("pai-act: {why}\n{USAGE}");
            return ExitCode::from(2);
        }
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
        let bus = match &root {
            Some(root) => Bus::new(root),
            None => Bus::from_environment(),
        };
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
            act.poll(pai_ipc::monotonic_us());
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
    fn the_command_line_takes_the_bus_root_alone() {
        let args = |list: &[&str]| parse(list.iter().map(|arg| arg.to_string()));
        assert_eq!(args(&[]), Ok(None));
        assert_eq!(
            args(&["--bus-root", "/run/pai-bus"]),
            Ok(Some(PathBuf::from("/run/pai-bus")))
        );
        assert!(args(&["--bus-root", "relative"]).is_err());
        assert!(args(&["--bus-root", "/a", "--bus-root", "/b"]).is_err());
        assert!(args(&["--other"]).is_err());
    }
}
