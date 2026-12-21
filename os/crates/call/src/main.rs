//! pai-call: reads the lines a person begins (`hearing/turn`), the lamp's
//! name heard (`name/heard`), taps on its head (`controls/touch`) and how
//! the lamp's words ended (`robot/outcome`), and says once for each line,
//! on `call/verdict`, whether it was called and why (`docs/call.md`). It
//! runs until SIGTERM or SIGINT, and then says that it stops on purpose.
use pai_bus::{Bus, Message, Subscriber, monotonic_us};
use pai_call::{Call, PUBLISHER, SUBSCRIBER};
use pai_msgs::{
    Actor, CallVerdict, Diagnostic, HearingTurn, Level, NameHeard, RobotOutcome, TouchEvent,
    TouchGesture, TouchSource,
};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "call";
const USAGE: &str = "usage: pai-call [--bus-root ABSOLUTE_DIR]\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)";
/// Nothing waiting on any topic: rest this long before looking again. A
/// verdict is due at most this late after what decides it is read.
const REST: Duration = Duration::from_millis(10);
/// The most messages taken from one topic before looking at the others.
const MOST_AT_ONCE: usize = 64;
/// How often pai-call says how it is on `diagnostics`.
const DIAGNOSTIC_US: u64 = 1_000_000;

/// What was read and said since it started.
#[derive(Debug, Default)]
struct Counts {
    received: u64,
    unreadable: u64,
    failing: u64,
    called: u64,
    not_called: u64,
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

/// A tap on the head, with touch on: what calls the lamp to listen.
fn a_head_tap(touch: &TouchEvent) -> bool {
    touch.enabled && touch.source == TouchSource::Head && touch.gesture == TouchGesture::Tap
}

/// The lamp's own words: the voice's `say`, or a skill's `say.<skill>`.
fn the_lamps_words(outcome: &RobotOutcome) -> bool {
    outcome.who == Actor::Voice
        && (outcome.what == RobotOutcome::SAY
            || outcome
                .what
                .strip_prefix(RobotOutcome::SAY)
                .is_some_and(|rest| rest.starts_with('.')))
}

fn run(root: PathBuf) -> std::io::Result<()> {
    let bus = Bus::new(root)?;
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let mut turns = bus.subscribe_typed(HearingTurn::TOPIC, SUBSCRIBER, HearingTurn::TYPE)?;
    let mut names = bus.subscribe_typed(NameHeard::TOPIC, SUBSCRIBER, NameHeard::TYPE)?;
    let mut touches = bus.subscribe_typed(TouchEvent::TOPIC, SUBSCRIBER, TouchEvent::TYPE)?;
    let mut outcomes = bus.subscribe_typed(RobotOutcome::TOPIC, SUBSCRIBER, RobotOutcome::TYPE)?;
    let mut out =
        bus.publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), PUBLISHER)?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), PUBLISHER)?;
    let mut call = Call::new();
    let mut counts = Counts::default();
    let mut said_at: Option<u64> = None;
    let mut trouble_said = 0;
    eprintln!("pai-call: started, call/verdict said once for each line");
    while !stop.load(Ordering::Relaxed) {
        // A line's start and the words' end are the publishers' own times,
        // on the host's monotonic clock as the contract has them. A hearing
        // and a tap are timed by when they are read, less how long before
        // the name began: each arrives within milliseconds of being said.
        let mut any = take(&mut turns, &mut counts, |message| {
            match message.parse::<HearingTurn>() {
                Ok(turn) if turn.check().is_ok() => {
                    call.turn(&turn.line, turn.state, turn.since_us);
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut names, &mut counts, |message| {
            match message.parse::<NameHeard>() {
                Ok(heard) if heard.check().is_ok() => {
                    let ago_us = u64::from(heard.ago_ms) * 1_000;
                    call.heard(heard.score, monotonic_us().saturating_sub(ago_us));
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut touches, &mut counts, |message| {
            match message.parse::<TouchEvent>() {
                Ok(touch) => {
                    if a_head_tap(&touch) {
                        call.tapped(monotonic_us());
                    }
                    true
                }
                Err(_) => false,
            }
        });
        any |= take(&mut outcomes, &mut counts, |message| {
            match message.parse::<RobotOutcome>() {
                Ok(outcome) => {
                    if the_lamps_words(&outcome) {
                        call.said(outcome.outcome, outcome.at_us);
                    }
                    true
                }
                Err(_) => false,
            }
        });
        let now_us = monotonic_us();
        for verdict in call.take(now_us) {
            if verdict.check().is_err() {
                continue;
            }
            if verdict.called.open {
                counts.called += 1;
            } else {
                counts.not_called += 1;
            }
            eprintln!(
                "pai-call: line {} {} after {} ms (best hearing {})",
                verdict.line,
                match verdict.called.why {
                    Some(why) => format!("called by {why:?}"),
                    None => "not called".to_owned(),
                },
                verdict.waited_ms,
                verdict
                    .score
                    .map_or_else(|| "none".to_owned(), |score| format!("{score:.3}")),
            );
            let _ = out.publish_json(now_us, &verdict);
        }
        if said_at.is_none_or(|at| now_us.saturating_sub(at) >= DIAGNOSTIC_US) {
            let trouble = counts.unreadable + counts.failing;
            let diagnostic = if trouble > trouble_said {
                Diagnostic::new(Level::Warn, HEALTH_NAME, "a message could not be read")
            } else {
                Diagnostic::ok(HEALTH_NAME)
            }
            .with("received", counts.received)
            .with("unreadable", counts.unreadable)
            .with("failing", counts.failing)
            .with("called", counts.called)
            .with("not_called", counts.not_called)
            .with("waiting", call.waiting() as u64);
            trouble_said = trouble;
            let _ = diagnostics.publish_json(now_us, &diagnostic);
            said_at = Some(now_us);
        }
        if !any {
            thread::sleep(REST);
        }
    }
    // Stopped on purpose: pai-health forgets the part rather than count its
    // silence as a part that stopped working.
    let _ = diagnostics.publish_json(monotonic_us(), &Diagnostic::stopping(HEALTH_NAME));
    eprintln!("pai-call: stopped on purpose");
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
        eprintln!("pai-call: --bus-root must be absolute\n{USAGE}");
        return ExitCode::from(2);
    }
    match run(root) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-call: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
