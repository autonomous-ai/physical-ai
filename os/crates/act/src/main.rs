//! pai-act: the shared action layer on the bus (`pai_act`). It reads
//! `act/request` from the lamp's own minds, gives each device one turn at a
//! time by rank, and writes the parts' requests. It runs until SIGTERM or
//! SIGINT; a loop that fails starts again after 5 s.
//!
//! On the virtual lamp's scenes it runs on the scene's clock (`--clock-file`
//! with `--boot-id`), as `pai-attention` does: the bus takes the scene's
//! messages as this boot's, and stamps what it says on that clock. Without
//! it the bus passes every scene message over as another boot's, expired,
//! and the layer hears nothing. Every claim it asks of the body and the
//! light stays on the host's clock, as on a scene every claim does.
use pai_act::Act;
use pai_act::acts::{Library, Runner};
use pai_bus::Bus;
use pai_ipc::world_parts::{Me, Setting};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

const USAGE: &str = "usage: pai-act [--bus-root ABSOLUTE_DIR] [--clock-file FILE --boot-id ID]\n\
  \x20             [--acts-in DIR [--acts DIR]... [--acts-socket SOCKET]]\n\
  \x20      pai-act --play-act LIBRARY [DIR]...\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --clock-file  with --boot-id: run on the virtual lamp's scene clock, whose topics it then\n\
                reads and says; every claim on the body and the light stays on the host's\n\
  --acts-in     play the acts of the build's library, laid out in this folder\n\
  --acts        acts added on the lamp; one of the same name counts before the build's\n\
  --acts-socket each act is started by a connection here; without it, by pai-act itself\n\
  --play-act    become the program that plays one act, asked for on its standard input";
/// One turn of the loop at most this long.
const TICK: Duration = Duration::from_millis(10);
/// After a loop that failed to start, the wait before the next.
const AGAIN_AFTER: Duration = Duration::from_secs(5);

/// What the command line says.
#[derive(Debug, Default, PartialEq)]
struct Args {
    root: Option<PathBuf>,
    /// The scene's clock file and its boot id, given together.
    clock: Option<(PathBuf, String)>,
    /// Where the build's library is laid out, the folders of acts added, and the socket that starts one.
    acts_in: Option<PathBuf>,
    acts: Vec<PathBuf>,
    acts_socket: Option<PathBuf>,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let (mut root, mut file, mut boot) = (None, None, None);
    let (mut acts_in, mut acts, mut acts_socket) = (None, Vec::new(), None);
    while let Some(flag) = args.next() {
        let value = args.next();
        let value = || value.clone().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--bus-root" => {
                let dir = PathBuf::from(value()?);
                if !dir.is_absolute() {
                    return Err("--bus-root is an absolute directory".into());
                }
                if root.replace(dir).is_some() {
                    return Err("--bus-root is given twice".into());
                }
            }
            "--clock-file" => {
                if file.replace(PathBuf::from(value()?)).is_some() {
                    return Err("--clock-file is given twice".into());
                }
            }
            "--boot-id" => {
                if boot.replace(value()?).is_some() {
                    return Err("--boot-id is given twice".into());
                }
            }
            "--acts-in" => acts_in = Some(PathBuf::from(value()?)),
            "--acts" => acts.push(PathBuf::from(value()?)),
            "--acts-socket" => acts_socket = Some(PathBuf::from(value()?)),
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    let clock = match (file, boot) {
        (None, None) => None,
        (Some(file), Some(boot)) => Some((file, boot)),
        _ => return Err("--clock-file and --boot-id go together".into()),
    };
    if acts_in.is_none() && (!acts.is_empty() || acts_socket.is_some()) {
        return Err("--acts and --acts-socket go with --acts-in".into());
    }
    Ok(Args {
        root,
        clock,
        acts_in,
        acts,
        acts_socket,
    })
}

/// The library `args` name, laid out; none without `--acts-in`.
fn library(args: &Args) -> Option<Library> {
    let folder = args.acts_in.as_ref()?;
    let own = match pai_act::carried::lay_out(folder) {
        Ok(own) => own,
        Err(error) => {
            eprintln!("pai-act: the acts aren't laid out: {error}");
            return None;
        }
    };
    let runner = match &args.acts_socket {
        Some(socket) => Runner::Socket(socket.clone()),
        None => Runner::Command(pai_act::carried::command(folder)),
    };
    let folders = std::iter::once(own).chain(args.acts.clone());
    Some(Library::new(runner, folders.collect()))
}

/// `(monotonic_us, wall_ms)` from a scene's clock file: two numbers.
fn read_clock(file: &std::path::Path) -> Option<(u64, u64)> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut words = text.split_whitespace();
    Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
}

/// The scene's clock file, read at each use, its last good reading kept: a
/// file gone or half there mid-run holds the time where it was.
struct Reading {
    file: PathBuf,
    last: Mutex<(u64, u64)>,
}

impl Reading {
    fn now(&self) -> (u64, u64) {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(read) = read_clock(&self.file) {
            *last = read;
        }
        *last
    }
}

/// The clock this process's loop runs on.
type Now = Box<dyn Fn() -> u64>;

/// The bus on `root` (or the environment's), on the scene's clock when one
/// is given; the same bus on the host's clock, for the asks; and the clock
/// the loop runs on.
fn open_bus(args: &Args) -> std::io::Result<(Bus, Bus, Now)> {
    let bus = match &args.root {
        Some(root) => Bus::new(root)?,
        None => Bus::from_environment()?,
    };
    let Some((file, boot)) = &args.clock else {
        return Ok((bus.clone(), bus, Box::new(pai_ipc::monotonic_us)));
    };
    let first = read_clock(file).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!(
                "{} is not a clock: two numbers, MONOTONIC_US WALL_MS",
                file.display()
            ),
        )
    })?;
    let reading = Arc::new(Reading {
        file: file.clone(),
        last: Mutex::new(first),
    });
    let (wall, monotonic) = (Arc::clone(&reading), Arc::clone(&reading));
    let asks = bus.clone();
    let bus = bus
        .clocks(move || wall.now().1, move || monotonic.now().0)
        .boot_id(Some(boot));
    Ok((bus, asks, Box::new(move || reading.now().0)))
}

/// `act` with the day's record (contract 0.124) kept of what it does; without it, it acts as well.
fn recording(mut act: Act, asks: &Bus) -> Act {
    let log = |line: &str| eprintln!("pai-act: {line}");
    match pai_ipc::day_record::DayRecord::open(asks, "act", log) {
        Ok(hand) => act.recording(hand),
        Err(error) => eprintln!("pai-act: the day's record isn't kept: {error}"),
    }
    act
}

/// Who the lamp is, by the world (contract 0.593), beside the settings' own topics for one build: they still decide.
fn who_it_is(bus: &Bus) -> Option<Me> {
    const BESIDE: &[Setting] = &[Setting::Language, Setting::Voice];
    let log = |line: &str| eprintln!("pai-act: {line}");
    Me::beside(bus, "act_me", pai_act::BUS_NAME, BESIDE, log)
        .map_err(|error| log(&format!("who it is, by the world: {error}")))
        .ok()
}

fn main() -> ExitCode {
    let mut said = std::env::args().skip(1).peekable();
    if said.next_if(|flag| flag == "--play-act").is_some() {
        let error = pai_act::carried::play(&said.collect::<Vec<_>>());
        eprintln!("pai-act: the act isn't played: {error}");
        return ExitCode::FAILURE;
    }
    // A line of its log never holds up the loop, which the body takes for gone after 3 s without `act/now`.
    let _log = pai_ipc::log_relay::guard();
    // Where a panic happened, never its message, for the crash report.
    pai_ipc::stop_note::on_panic();
    let args = match parse(said) {
        Ok(args) => args,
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
    let mut stalls = pai_ipc::stalls::Stalls::from_environment("act");
    while !stop.load(Ordering::Relaxed) {
        let opened = open_bus(&args).and_then(|(bus, asks, now)| {
            Act::open_on(&bus, &asks, Box::new(|line| eprintln!("pai-act: {line}"))).and_then(
                |act| {
                    let well = pai_ipc::well::Well::on(&asks, pai_act::BUS_NAME)?;
                    Ok((recording(act, &asks), now, well, who_it_is(&bus)))
                },
            )
        });
        let (mut act, now, mut well, _me) = match opened {
            Ok((mut act, now, well, me)) => {
                if args.clock.is_some() {
                    act.stamp_on_scene_clock();
                }
                if let Some(library) = library(&args) {
                    act.library(library);
                }
                (act, now, well, me)
            }
            Err(error) => {
                eprintln!("pai-act: the bus didn't open: {error}; again in 5 s");
                thread::sleep(AGAIN_AFTER);
                continue;
            }
        };
        while !stop.load(Ordering::Relaxed) {
            let pass = stalls.begin();
            act.poll(now());
            pass.done();
            well.turn();
            act.wait(TICK);
        }
        well.stops();
    }
    eprintln!("pai-act: stopped on purpose");
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_takes_the_bus_root_and_a_scenes_clock() {
        let args = |list: &[&str]| parse(list.iter().map(|arg| arg.to_string()));
        assert_eq!(args(&[]), Ok(Args::default()));
        assert_eq!(
            args(&["--bus-root", "/run/pai-bus"]).map(|args| args.root),
            Ok(Some(PathBuf::from("/run/pai-bus")))
        );
        assert!(args(&["--bus-root", "relative"]).is_err());
        assert!(args(&["--bus-root", "/a", "--bus-root", "/b"]).is_err());
        assert!(args(&["--bus-root"]).is_err());
        assert!(args(&["--other"]).is_err());
        let acts = args(&["--acts-in", "/r", "--acts", "/a", "--acts-socket", "/s"]).unwrap();
        assert_eq!(acts.acts, [PathBuf::from("/a")]);
        assert_eq!(acts.acts_socket, Some(PathBuf::from("/s")));
        assert!(args(&["--acts", "/a"]).is_err());
        assert_eq!(
            args(&["--clock-file", "/s/clock", "--boot-id", "pai-sim-scene"])
                .map(|args| args.clock),
            Ok(Some((
                PathBuf::from("/s/clock"),
                "pai-sim-scene".to_owned()
            )))
        );
        assert!(
            args(&["--clock-file", "/s/clock"]).is_err(),
            "a clock needs its boot"
        );
        assert!(args(&["--boot-id", "x"]).is_err(), "a boot needs its clock");
    }

    /// The clock file's two numbers, and nothing for a file that isn't one.
    #[test]
    fn a_scenes_clock_is_two_numbers() {
        let dir = std::env::temp_dir().join(format!("pact-clock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("clock");
        std::fs::write(&file, "1500000 1700000000000\n").unwrap();
        assert_eq!(read_clock(&file), Some((1_500_000, 1_700_000_000_000)));
        std::fs::write(&file, "half").unwrap();
        assert_eq!(read_clock(&file), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
