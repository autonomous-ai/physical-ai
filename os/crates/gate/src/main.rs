//! pai-gate: reads `controls/state` and `mood/state` and says `gate/senses`
//! and `gate/hold`, on change and once a second (`docs/brain-v3.md`,
//! `docs/brain-v3-contract.md`). It only closes: it has no camera,
//! microphone, speaker or motor of its own. It runs until SIGTERM or
//! SIGINT, and then says that it stops on purpose.
use pai_bus::{Bus, Message, Subscriber, monotonic_us};
use pai_gate::Gate;
use pai_msgs::{ControlsState, Diagnostic, GateHold, GateSenses, Level, MoodState};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// The name pai-gate gives the bus, as publisher and as reader.
const NAME: &str = "gate";
/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "gate";
const USAGE: &str = "usage: pai-gate [--bus-root ABSOLUTE_DIR]\n\
  --bus-root  the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)";
/// Nothing waiting: rest this long before looking again. The slide's
/// reading comes ten times a second.
const REST: Duration = Duration::from_millis(20);
/// The most messages taken from one topic before looking at the other.
const MOST_AT_ONCE: usize = 64;
/// Both topics are said again this often, and pai-gate says how it is.
const EVERY_US: u64 = 1_000_000;

/// What was read since it started.
#[derive(Debug, Default)]
struct Counts {
    received: u64,
    unreadable: u64,
    failing: u64,
}

/// Takes what is waiting on `subscriber`, without waiting, and gives each
/// message to `feed`, which says whether it could be read.
fn take(
    subscriber: &mut Subscriber,
    counts: &mut Counts,
    mut feed: impl FnMut(&Message) -> bool,
) -> bool {
    let mut any = false;
    for _ in 0..MOST_AT_ONCE {
        match subscriber.recv(Duration::ZERO) {
            Ok(Some(message)) => {
                any = true;
                if feed(&message) {
                    counts.received += 1;
                } else {
                    counts.unreadable += 1;
                }
            }
            Ok(None) => break,
            Err(_) => {
                counts.failing += 1;
                break;
            }
        }
    }
    any
}

fn run(root: PathBuf) -> std::io::Result<()> {
    let bus = Bus::new(root)?;
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let mut controls = bus.subscribe_typed(ControlsState::TOPIC, NAME, ControlsState::TYPE)?;
    let mut mood = bus.subscribe_typed(MoodState::TOPIC, NAME, MoodState::TYPE)?;
    let mut senses_out =
        bus.publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), NAME)?;
    let mut hold_out = bus.publisher_declared(GateHold::TOPIC, &GateHold::declaration(), NAME)?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), NAME)?;
    let mut gate = Gate::new();
    let mut counts = Counts::default();
    let mut said: Option<(GateSenses, GateHold, u64)> = None;
    let mut trouble_said = 0;
    eprintln!("pai-gate: started, gate/senses and gate/hold said on change and once a second");
    while !stop.load(Ordering::Relaxed) {
        // Each input is timed by when it is read, on this host's clock: a
        // publisher's stamp may be on another clock (the virtual lamp's),
        // and a state arrives within milliseconds of being said.
        let mut any = take(&mut controls, &mut counts, |message| {
            match message.parse::<ControlsState>() {
                Ok(state) if state.check().is_ok() => {
                    gate.controls(&state, monotonic_us());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut mood, &mut counts, |message| {
            match message.parse::<MoodState>() {
                Ok(state) if state.check().is_ok() => {
                    gate.mood(&state, monotonic_us());
                    true
                }
                _ => false,
            }
        });
        let now = monotonic_us();
        let senses = gate.senses(now);
        let hold = gate.hold(now);
        let due = match &said {
            None => true,
            Some((was_senses, was_hold, at)) => {
                *was_senses != senses || *was_hold != hold || now.saturating_sub(*at) >= EVERY_US
            }
        };
        if due {
            let changed = said
                .as_ref()
                .is_none_or(|(was_senses, was_hold, _)| *was_senses != senses || *was_hold != hold);
            if changed {
                eprintln!(
                    "pai-gate: senses {}, hold [{}]{}",
                    match (&senses.open, &senses.why) {
                        (true, _) => "open".to_owned(),
                        (false, why) => format!("shut ({})", why.as_deref().unwrap_or("")),
                    },
                    hold.scopes.join(", "),
                    hold.why
                        .as_deref()
                        .map(|why| format!(" ({why})"))
                        .unwrap_or_default()
                );
            }
            if senses.check().is_ok() {
                let _ = senses_out.publish_json(now, &senses);
            }
            if hold.check().is_ok() {
                let _ = hold_out.publish_json(now, &hold);
            }
            let trouble = counts.unreadable + counts.failing;
            let diagnostic = if trouble > trouble_said {
                Diagnostic::new(Level::Warn, HEALTH_NAME, "a message could not be read")
            } else {
                Diagnostic::ok(HEALTH_NAME)
            }
            .with("received", counts.received)
            .with("unreadable", counts.unreadable)
            .with("failing", counts.failing);
            trouble_said = trouble;
            let _ = diagnostics.publish_json(now, &diagnostic);
            said = Some((senses, hold, now));
        }
        if !any {
            thread::sleep(REST);
        }
    }
    // Stopped on purpose: pai-health forgets the part rather than count its
    // silence as a part that stopped working.
    let _ = diagnostics.publish_json(monotonic_us(), &Diagnostic::stopping(HEALTH_NAME));
    eprintln!("pai-gate: stopped on purpose");
    Ok(())
}

fn main() -> ExitCode {
    let mut root = pai_env::var_os("PAI_BUS_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/pai-bus"));
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--bus-root", Some(value)) => root = PathBuf::from(value),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    if !root.is_absolute() {
        eprintln!("pai-gate: --bus-root must be absolute\n{USAGE}");
        return ExitCode::from(2);
    }
    match run(root) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-gate: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
