//! pai-learn: reads `robot/outcome`, `hearing/line` and `world/events`, and
//! says what the person did after each act on `learn/notes`
//! (`docs/learn.md`, `docs/brain-v3.md`). It runs until SIGTERM or SIGINT,
//! and then says that it stops on purpose.
use pai_bus::{Bus, Message, Subscriber, monotonic_us};
use pai_learn::{Learn, PUBLISHER, SUBSCRIBER};
use pai_msgs::{Diagnostic, HearingLine, LearnNote, Level, RobotOutcome, WorldEvent};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "learn";
const USAGE: &str = "usage: pai-learn [--bus-root ABSOLUTE_DIR] [--clock-file FILE --boot-id ID]\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --clock-file  with --boot-id: run on another clock, as the virtual lamp's scripted\n\
                desk does (pai-sim scene-clock: DIR/scene-clock and pai-sim-scene): its\n\
                stamps, its judging of others' and its own time are the file's\n\
                (\"MONOTONIC_US WALL_MS\"), read at each use, under that boot id\n\
       pai-learn replay FILE [--check]\n\
  a recording of the bus (pai-bus record-all) taken through pai-learn: one line\n\
  for each note it would say; with --check, status 1 if the recording holds\n\
  learn/notes and they are not those\n\
       pai-learn list --second-config FILE [--model NAME]\n\
  the list engine once, off the bus: what's new and the current list as JSON on\n\
  stdin, the new list as JSON on stdout, asked of the model the second route's\n\
  settings file reaches (DeepSeek on a lamp; --model over its name)\n\
  (docs/learn.md, \"The list\")";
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

/// Whether `message` is timed on this process's clock: any is on the
/// host's; on another clock (`only`, its boot id), one stamped as that
/// clock's. On the virtual lamp a part not yet on the scene's clock stamps
/// with the host's, and times on two clocks can't be compared.
fn on_this_clock(message: &Message, only: Option<&str>) -> bool {
    only.is_none_or(|boot| message.header.clock.as_deref() == Some(boot))
}

/// `outcome` as this process's clock dates it: its own end when it is on
/// this clock, else `now_us`, when it was read, which is within milliseconds
/// of its being said. How long it took is the same on both.
fn dated(mut outcome: RobotOutcome, here: bool, now_us: u64) -> RobotOutcome {
    if !here {
        outcome.at_us = now_us;
    }
    outcome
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

/// Another clock to run on: a file of `MONOTONIC_US WALL_MS`, and its boot id.
struct Clock {
    file: PathBuf,
    boot: String,
}

/// The clock file read at each use, its last good reading kept: a file gone
/// or half there mid-run (the scene's folder removed) holds the time where it
/// was, never sends it back to nothing (as `pai-gate`).
struct Reading {
    file: PathBuf,
    last: Mutex<(u64, u64)>,
}

impl Reading {
    fn read(file: &Path) -> Option<(u64, u64)> {
        let text = std::fs::read_to_string(file).ok()?;
        let mut words = text.split_whitespace();
        Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
    }

    /// `(monotonic_us, wall_ms)` now.
    fn now(&self) -> (u64, u64) {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(read) = Self::read(&self.file) {
            *last = read;
        }
        *last
    }
}

fn run(root: PathBuf, clock: Option<Clock>) -> std::io::Result<()> {
    let mut bus = Bus::new(root)?;
    // This process's time: the host's monotonic clock, or the file's.
    let clock_now: Box<dyn Fn() -> u64> = match &clock {
        None => Box::new(monotonic_us),
        Some(clock) => {
            let Some(first) = Reading::read(&clock.file) else {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!(
                        "{} is not a clock: two numbers, MONOTONIC_US WALL_MS",
                        clock.file.display()
                    ),
                ));
            };
            let reading = Arc::new(Reading {
                file: clock.file.clone(),
                last: Mutex::new(first),
            });
            let (wall, monotonic) = (Arc::clone(&reading), Arc::clone(&reading));
            bus = bus
                .clocks(move || wall.now().1, move || monotonic.now().0)
                .boot_id(Some(&clock.boot));
            Box::new(move || reading.now().0)
        }
    };
    let only = clock.as_ref().map(|clock| clock.boot.as_str());
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let mut outcomes = bus.subscribe_typed(RobotOutcome::TOPIC, SUBSCRIBER, RobotOutcome::TYPE)?;
    let mut lines = bus.subscribe_typed(HearingLine::TOPIC, SUBSCRIBER, HearingLine::TYPE)?;
    let mut events = bus.subscribe_typed(WorldEvent::TOPIC, SUBSCRIBER, WorldEvent::TYPE)?;
    let mut out = bus.publisher_declared(LearnNote::TOPIC, &LearnNote::declaration(), PUBLISHER)?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), PUBLISHER)?;
    if clock.is_some() {
        // Its stamps are that clock's, so a reader on it judges them by it,
        // and the scene's checks see one clock (`one-clock`).
        out.stamp_monotonic_clock();
        diagnostics.stamp_monotonic_clock();
    }
    let mut learn = Learn::new();
    // On another clock: lines and events not stamped as that clock's, passed
    // over.
    let mut other_clock: u64 = 0;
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
                    if on_this_clock(message, only) {
                        learn.line(&line);
                    } else {
                        other_clock += 1;
                    }
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut events, &mut counts, |message| {
            match message.parse::<WorldEvent>() {
                Ok(event) if event.check().is_ok() => {
                    if on_this_clock(message, only) {
                        learn.event(&event);
                    } else {
                        other_clock += 1;
                    }
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut outcomes, &mut counts, |message| {
            match message.parse::<RobotOutcome>() {
                Ok(outcome) if outcome.check().is_ok() => {
                    let now = clock_now();
                    let outcome = dated(outcome, on_this_clock(message, only), now);
                    learn.outcome(&outcome, now);
                    true
                }
                _ => false,
            }
        });
        let now = clock_now();
        learn.tick(now);
        for note in learn.take() {
            if note.check().is_ok() {
                let _ = out.publish_json(now, &note);
                counts.noted += 1;
            }
        }
        if said_at.is_none_or(|at| now.saturating_sub(at) >= DIAGNOSTIC_US) {
            let trouble = counts.unreadable + counts.failing;
            let mut diagnostic = if trouble > trouble_said {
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
            if only.is_some() {
                diagnostic = diagnostic.with("other_clock", other_clock);
            }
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
    let _ = diagnostics.publish_json(clock_now(), &Diagnostic::stopping(HEALTH_NAME));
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

/// The most bytes `pai-learn list` reads from stdin.
const MOST_LIST_INPUT: u64 = 4 << 20;
/// The most a list's whole answer is waited for.
const LIST_WITHIN: Duration = Duration::from_secs(120);

/// `pai-learn list --second-config FILE [--model NAME]`: the list engine once, off the bus
/// (`docs/learn.md`, "The list"). Status 2 for its usage, 1 when the model can't be asked or its
/// answer holds no list.
fn list(args: &[String]) -> ExitCode {
    let mut config = None;
    let mut model = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--second-config", Some(value)) => config = Some(PathBuf::from(value)),
            ("--model", Some(value)) if !value.trim().is_empty() => model = Some(value.clone()),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(config) = config else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match list_once(&config, model) {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("pai-learn: list: {why}");
            ExitCode::FAILURE
        }
    }
}

fn list_once(config: &Path, model: Option<String>) -> Result<serde_json::Value, String> {
    use pai_mind::model::{Ask, ChatModel, Model, Piece, Settings};
    use std::io::Read;
    let mut input = Vec::new();
    std::io::stdin()
        .take(MOST_LIST_INPUT + 1)
        .read_to_end(&mut input)
        .map_err(|error| format!("stdin: {error}"))?;
    if input.len() as u64 > MOST_LIST_INPUT {
        return Err(format!("stdin is past {MOST_LIST_INPUT} bytes"));
    }
    let input: serde_json::Value =
        serde_json::from_slice(&input).map_err(|_| "stdin is not JSON".to_owned())?;
    let messages = pai_learn::list::ask(&input)?;
    let settings = Settings::read(config).map_err(|error| error.to_string())?;
    let mut route = settings.route().map_err(|error| error.to_string())?;
    if let Some(model) = model {
        route.model = model;
    }
    route.extra.insert(
        "temperature".into(),
        serde_json::json!(pai_learn::list::TEMPERATURE),
    );
    let chat = ChatModel::new(route, &settings.key().map_err(|error| error.to_string())?)
        .map_err(|error| error.to_string())?
        .telling_refusals();
    let told = chat.told();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("runtime: {error}"))?;
    let started = std::time::Instant::now();
    let answer = runtime.block_on(async {
        let mut pieces = chat.ask(Ask {
            messages,
            tools: Vec::new(),
        });
        let mut text = String::new();
        let whole = tokio::time::timeout(LIST_WITHIN, async {
            while let Some(piece) = pieces.recv().await {
                match piece {
                    Piece::Text(more) => text.push_str(&more),
                    Piece::Done => return Ok(()),
                    Piece::Failed(why) => return Err(why),
                    Piece::Calls(_) => {}
                }
            }
            Err("the answer was cut".to_owned())
        })
        .await;
        match whole {
            Ok(Ok(())) => Ok(text),
            Ok(Err(why)) => Err(why),
            Err(_) => Err(format!("no whole answer in {} s", LIST_WITHIN.as_secs())),
        }
    })?;
    let list = pai_learn::list::read(&answer)?;
    eprintln!(
        "pai-learn: list: {} entries from {told} in {} ms",
        list.len(),
        started.elapsed().as_millis()
    );
    Ok(serde_json::json!({ "list": list }))
}

fn main() -> ExitCode {
    let given: Vec<String> = std::env::args().skip(1).collect();
    if given.first().map(String::as_str) == Some("replay") {
        return replay(&given[1..]);
    }
    if given.first().map(String::as_str) == Some("list") {
        return list(&given[1..]);
    }
    let mut root = pai_env::var_os("PAI_BUS_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/pai-bus"));
    let (mut clock_file, mut boot) = (None, None);
    let mut args = given.into_iter();
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--bus-root", Some(value)) => root = PathBuf::from(value),
            ("--clock-file", Some(value)) => clock_file = Some(PathBuf::from(value)),
            ("--boot-id", Some(value)) => boot = Some(value),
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
    let clock = match (clock_file, boot) {
        (None, None) => None,
        (Some(file), Some(boot)) => Some(Clock { file, boot }),
        _ => {
            eprintln!("pai-learn: --clock-file and --boot-id go together\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(root, clock) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-learn: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
