//! pai-light: reads `light/command` and `light/request` and says which light
//! the ring shows at rest on `light/show`, when it changes and once a second,
//! on `light/outranked` whose light is not shown, and on `act/progress` how
//! each ask with an `id` ended (`docs/light.md`). It answers `light/call`,
//! what a person asks of the light by name. It draws nothing. It runs
//! until SIGTERM or SIGINT, and then says that it stops on purpose.
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use pai_bus::{Bus, kernel_boot_id, monotonic_us};
use pai_light::ring::Drawing;
use pai_light::{Asks, Calls, SOURCE, SceneClock};
use pai_msgs::{Diagnostic, Level};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "light";
const USAGE: &str = "usage: pai-light [--bus-root ABSOLUTE_DIR] [--draws CEILING] [--clock-file FILE --boot-id ID]\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --draws       draw the ring itself, each channel at most CEILING (0 to 120), once\n\
                the voice that did is gone; without it the voice draws it\n\
  --clock-file  with --boot-id: the virtual lamp's scene clock, which act/progress\n\
                and a stop alone follow; every claim on a light stays on the host's";
/// It looks at least this often with nothing asked: a value the bus only
/// keeps wakes nobody.
const LOOK_AT_LEAST: Duration = Duration::from_millis(250);
/// How often pai-light says how it is on `diagnostics`.
const DIAGNOSTIC_US: u64 = 1_000_000;

fn run(root: PathBuf, scene: Option<SceneClock>, draws: Option<u16>) -> std::io::Result<()> {
    let bus = Bus::new(root)?;
    // The clock every claim on a light is on, the virtual lamp's scenes too.
    let boot = kernel_boot_id().ok_or_else(|| std::io::Error::other("this host names no boot"))?;
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let mut asks = match &scene {
        Some(scene) => Asks::on_scene(&bus, boot, scene)?,
        None => Asks::on(&bus, boot)?,
    };
    let mut calls = Calls::on(&bus, scene.as_ref())?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), SOURCE)?;
    let ring = draws
        .map(|ceiling| drawing(&bus, ceiling, &stop))
        .transpose()?;
    eprintln!("pai-light: started, light/show said on change and once a second");
    let mut said_at: Option<u64> = None;
    let mut trouble_said = 0;
    while !stop.load(Ordering::Relaxed) {
        let now_us = monotonic_us();
        calls.look(now_us, asks.above(now_us));
        if let Some(lit) = calls.for_a_while() {
            asks.light_for(lit, now_us);
        }
        calls.taken_back(|source, of| asks.take_back(source, of));
        asks.more_at_ms = calls.more_at_ms;
        // After it: a light just asked for by name is settled in this look.
        asks.look(now_us);
        // Dead, it takes this program along, which systemd starts again.
        let drawn = match ring.as_ref().map_or(Ok(true), Drawing::draws) {
            // It ended because it was told to.
            Err(_) if stop.load(Ordering::Relaxed) => break,
            drawn => drawn?,
        };
        if said_at.is_none_or(|at| now_us.saturating_sub(at) >= DIAGNOSTIC_US) {
            let counts = asks.counts;
            let trouble = counts.unreadable + counts.unsaid + counts.not_theirs;
            let diagnostic = if !drawn {
                Diagnostic::new(Level::Warn, HEALTH_NAME, "the ring is not drawn").cannot_work()
            } else if trouble > trouble_said {
                Diagnostic::new(
                    Level::Warn,
                    HEALTH_NAME,
                    "a message could not be read or said, or named a paired computer from another part",
                )
            } else {
                Diagnostic::ok(HEALTH_NAME)
            }
            .with("commands", counts.commands)
            .with("requests", counts.requests)
            .with("answered", calls.answered)
            .with("unreadable", counts.unreadable)
            .with("unsaid", counts.unsaid)
            .with("not_theirs", counts.not_theirs);
            trouble_said = trouble;
            let _ = diagnostics.publish_json(now_us, &diagnostic);
            said_at = Some(now_us);
        }
        // Until something is asked, or due. A signal ends the wait early.
        let now_us = monotonic_us();
        let rest = asks.rest(now_us).min(calls.rest(now_us)).min(LOOK_AT_LEAST);
        let rest = u16::try_from(rest.as_micros().div_ceil(1_000)).unwrap_or(u16::MAX);
        let [commands, asked, reached, stops, holds, world] = asks.sockets();
        let mut sockets = [
            commands,
            asked,
            reached,
            stops,
            holds,
            world,
            calls.socket(),
        ]
        .map(|socket| PollFd::new(socket, PollFlags::POLLIN));
        let _ = poll(&mut sockets, PollTimeout::from(rest));
    }
    asks.stop(monotonic_us());
    if let Some(ring) = ring {
        ring.end();
    }
    // Stopped on purpose: pai-health forgets the part rather than count its
    // silence as a part that stopped working.
    let _ = diagnostics.publish_json(monotonic_us(), &Diagnostic::stopping(HEALTH_NAME));
    eprintln!("pai-light: stopped on purpose");
    Ok(())
}

#[cfg(target_os = "linux")]
fn drawing(bus: &Bus, ceiling: u16, stop: &Arc<AtomicBool>) -> std::io::Result<Drawing> {
    eprintln!("pai-light: draws the ring, at most {ceiling}");
    pai_light::ring::start(bus, ceiling, Arc::clone(stop))
}

#[cfg(not(target_os = "linux"))]
fn drawing(_: &Bus, _: u16, _: &Arc<AtomicBool>) -> std::io::Result<Drawing> {
    Err(std::io::Error::other("only the lamp has a ring to draw"))
}

fn main() -> ExitCode {
    // A line of its log never holds it up (`pai_ipc::log_relay`).
    let _log = pai_ipc::log_relay::guard();
    let mut root = pai_env::var_os("PAI_BUS_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/pai-bus"));
    let (mut clock_file, mut boot, mut draws) = (None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--bus-root", Some(value)) => root = PathBuf::from(value),
            ("--draws", Some(value)) if value.parse::<u16>().is_ok_and(|most| most <= 120) => {
                draws = value.parse().ok();
            }
            ("--clock-file", Some(value)) => clock_file = Some(PathBuf::from(value)),
            ("--boot-id", Some(value)) => boot = Some(value),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    if !root.is_absolute() {
        eprintln!("pai-light: --bus-root must be absolute\n{USAGE}");
        return ExitCode::from(2);
    }
    let scene = match (clock_file, boot) {
        (None, None) => Ok(None),
        (Some(file), Some(boot)) => SceneClock::new(&file, &boot).map(Some),
        _ => {
            eprintln!("pai-light: --clock-file and --boot-id go together\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match scene.and_then(|scene| run(root, scene, draws)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-light: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
