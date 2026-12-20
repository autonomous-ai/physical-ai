//! pai-learn: reads `robot/outcome`, `hearing/line` and `world/events`, and
//! says what the person did after each act on `learn/notes`
//! (`docs/learn.md`, `docs/brain-v3.md`). It runs until SIGTERM or SIGINT,
//! and then says that it stops on purpose.
use pai_bus::{Bus, Message, Subscriber, monotonic_us};
use pai_learn::{Learn, PUBLISHER, SUBSCRIBER};
use pai_msgs::{Diagnostic, HearingLine, LearnNote, Level, RobotOutcome, WorldEvent};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "learn";
const USAGE: &str = "usage: pai-learn [--bus-root ABSOLUTE_DIR]\n\
  --bus-root  the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
       pai-learn replay FILE [--check]\n\
  a recording of the bus (pai-bus record-all) taken through pai-learn: one line\n\
  for each note it would say; with --check, status 1 if the recording holds\n\
  learn/notes and they are not those";
/// Nothing waiting on any topic: rest this long before looking again. A
/// note is about what a person did seconds later: a tenth of a second is
/// nothing to it.
const REST: Duration = Duration::from_millis(100);
/// The most messages taken from one topic before looking at the next.
const MOST_AT_ONCE: usize = 64;
/// How often pai-learn says how it is on `diagnostics`.
const DIAGNOSTIC_US: u64 = 1_000_000;

/// What was read since it started.
#[derive(Debug, Default)]
struct Counts {
    received: u64,
    unreadable: u64,
    failing: u64,
    noted: u64,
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
    let mut outcomes = bus.subscribe_typed(RobotOutcome::TOPIC, SUBSCRIBER, RobotOutcome::TYPE)?;
    let mut lines = bus.subscribe_typed(HearingLine::TOPIC, SUBSCRIBER, HearingLine::TYPE)?;
    let mut events = bus.subscribe_typed(WorldEvent::TOPIC, SUBSCRIBER, WorldEvent::TYPE)?;
    let mut out = bus.publisher_declared(LearnNote::TOPIC, &LearnNote::declaration(), PUBLISHER)?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), PUBLISHER)?;
    let mut learn = Learn::new();
    let mut counts = Counts::default();
    let mut said_at: Option<u64> = None;
    let mut trouble_said = 0;
    eprintln!("pai-learn: started, a note on learn/notes for each act, within 10 s of its end");
    while !stop.load(Ordering::Relaxed) {
        // Lines and the world's events first: an outcome taken after them
        // finds the line that cut it.
        let mut any = take(&mut lines, &mut counts, |message| {
            match message.parse::<HearingLine>() {
                Ok(line) if line.check().is_ok() => {
                    learn.line(&line);
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut events, &mut counts, |message| {
            match message.parse::<WorldEvent>() {
                Ok(event) if event.check().is_ok() => {
                    learn.event(&event);
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut outcomes, &mut counts, |message| {
            match message.parse::<RobotOutcome>() {
                Ok(outcome) if outcome.check().is_ok() => {
                    learn.outcome(&outcome, monotonic_us());
                    true
                }
                _ => false,
            }
        });
        let now = monotonic_us();
        learn.tick(now);
        for note in learn.take() {
            if note.check().is_ok() {
                let _ = out.publish_json(now, &note);
                counts.noted += 1;
            }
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
            .with("failing", counts.failing)
            .with("noted", counts.noted)
            .with("watching", learn.watching())
            .with("let_go", learn.let_go);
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
    eprintln!("pai-learn: stopped on purpose");
    Ok(())
}

/// `pai-learn replay FILE [--check]` (Brain v3's test rig).
fn replay(args: &[String]) -> ExitCode {
    let (file, check) = match args {
        [file] => (file, false),
        [file, flag] if flag == "--check" => (file, true),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let replayed = match std::fs::File::open(file)
        .and_then(|opened| pai_learn::replay::replay(std::io::BufReader::new(opened)))
    {
        Ok(replayed) => replayed,
        Err(error) => {
            eprintln!("pai-learn: replay: {file}: {error}");
            return ExitCode::FAILURE;
        }
    };
    for (n, note) in &replayed.notes {
        println!("{}", serde_json::json!({"n": n, "note": note}));
    }
    let gave: Vec<&LearnNote> = replayed.notes.iter().map(|(_, note)| note).collect();
    let differs = !replayed.said.is_empty() && replayed.said.iter().collect::<Vec<_>>() != gave;
    eprintln!(
        "pai-learn: replay: {} notes; {} messages taken, {} unreadable, {} acts still watched at the end; {}",
        gave.len(),
        replayed.taken,
        replayed.unreadable,
        replayed.watching,
        if replayed.said.is_empty() {
            "the recording holds no learn/notes to compare".to_string()
        } else if differs {
            format!(
                "they differ from the {} learn/notes said live",
                replayed.said.len()
            )
        } else {
            "the same as said live".to_string()
        }
    );
    if check && differs {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn main() -> ExitCode {
    let given: Vec<String> = std::env::args().skip(1).collect();
    if given.first().map(String::as_str) == Some("replay") {
        return replay(&given[1..]);
    }
    let mut root = pai_env::var_os("PAI_BUS_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/pai-bus"));
    let mut args = given.into_iter();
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
        eprintln!("pai-learn: --bus-root must be absolute\n{USAGE}");
        return ExitCode::from(2);
    }
    match run(root) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-learn: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
