//! pai-attention: reads the eyes' faces, the lamp's name heard and whether a
//! conversation is open, and says one focus on `attention/focus`, on change
//! and once a second (`docs/attention-focus.md`). It runs until SIGTERM or
//! SIGINT, and then says that it stops on purpose.
use pai_attention::{Attention, Focus, PUBLISHER, SUBSCRIBER};
use pai_bus::{Bus, Message, Subscriber, monotonic_us};
use pai_msgs::{CalledWhy, Diagnostic, Faces, HearingLine, Level, WorldState};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "attention";
const USAGE: &str = "usage: pai-attention [--bus-root ABSOLUTE_DIR]\n\
  --bus-root  the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)";
/// Nothing waiting on any topic: rest this long before looking again. The
/// eyes look about ten times a second.
const REST: Duration = Duration::from_millis(20);
/// The most messages taken from one topic before looking at the others.
const MOST_AT_ONCE: usize = 64;
/// How often pai-attention says how it is on `diagnostics`.
const DIAGNOSTIC_US: u64 = 1_000_000;

/// What was read since it started.
#[derive(Debug, Default)]
struct Counts {
    received: u64,
    unreadable: u64,
    failing: u64,
}

/// Takes what is waiting on `subscriber`, without waiting, and gives each
/// message to `feed`. True if anything was read.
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
    let mut faces = bus.subscribe_typed(Faces::TOPIC, SUBSCRIBER, Faces::TYPE)?;
    // Who called, by the contract's name (`hearing/line`, Brain v3): pai-world
    // says it from today's voice topics until the voice says it itself, at
    // once when the name is heard in an open line.
    let mut lines = bus.subscribe_typed(HearingLine::TOPIC, SUBSCRIBER, HearingLine::TYPE)?;
    let mut world = bus.subscribe_typed(WorldState::TOPIC, SUBSCRIBER, WorldState::TYPE)?;
    let mut out = bus.publisher_declared(Focus::TOPIC, &Focus::declaration(), PUBLISHER)?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), PUBLISHER)?;
    let mut attention = Attention::new();
    let mut counts = Counts::default();
    let mut said_at: Option<u64> = None;
    let mut trouble_said = 0;
    eprintln!("pai-attention: started, attention/focus said on change and once a second");
    while !stop.load(Ordering::Relaxed) {
        // Each message is timed by when it is read, on this host's clock: a
        // publisher's stamp may be on another clock (the virtual lamp's), and
        // a message arrives within milliseconds of being said.
        let mut any = take(&mut faces, &mut counts, |message| {
            match message.parse::<Faces>() {
                Ok(seen) => {
                    attention.faces(&seen, monotonic_us());
                    true
                }
                Err(_) => false,
            }
        });
        any |= take(&mut lines, &mut counts, |message| {
            match message.parse::<HearingLine>() {
                Ok(line) if line.check().is_ok() => {
                    // A line called by the lamp's name: who called is the
                    // face seen as the call is read (this part's own clock),
                    // once per line.
                    if line.called.why == Some(CalledWhy::Name) {
                        attention.line_called(&line.line, monotonic_us());
                    }
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut world, &mut counts, |message| {
            match message.parse::<WorldState>() {
                Ok(state) => {
                    attention.conversation(state.conversation_open);
                    true
                }
                Err(_) => false,
            }
        });
        let now = monotonic_us();
        if let Some(focus) = attention.take(now)
            && focus.check().is_ok()
        {
            let _ = out.publish_json(now, &focus);
        }
        if said_at.is_none_or(|at| now.saturating_sub(at) >= DIAGNOSTIC_US) {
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
            said_at = Some(now);
        }
        if !any {
            thread::sleep(REST);
        }
    }
    // Stopped on purpose: pai-health forgets the part rather than count its
    // silence as a part that stopped working.
    let _ = diagnostics.publish_json(monotonic_us(), &Diagnostic::stopping(HEALTH_NAME));
    eprintln!("pai-attention: stopped on purpose");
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
        eprintln!("pai-attention: --bus-root must be absolute\n{USAGE}");
        return ExitCode::from(2);
    }
    match run(root) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-attention: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
