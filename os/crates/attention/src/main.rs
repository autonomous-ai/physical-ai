//! pai-attention: reads the eyes' faces, the lamp's name rising and heard in a
//! line, and whether a conversation is open, and says one focus on
//! `attention/focus`, on change
//! and once a second, and after each look of the eyes the head's aim on
//! `body/gaze_command` (`docs/attention-focus.md`). It runs until SIGTERM or
//! SIGINT, and then says that it stops on purpose.
use pai_attention::{Attention, Focus, Gaze, PUBLISHER, SUBSCRIBER};
use pai_bus::{Bus, Message, Subscriber, kernel_boot_id, monotonic_us};
use pai_msgs::{
    ActRequest, Actor, Bodies, CallKind, CallVerdict, Diagnostic, Faces, FacesAged, HearingTurn,
    Level, NameHeard, ThoughtAttends, TurnState, WorldState, WorldView,
};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "attention";
const USAGE: &str = "usage: pai-attention [--bus-root ABSOLUTE_DIR] [--clock-file FILE --boot-id ID]\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --clock-file  with --boot-id: run on another clock, as the virtual lamp's scripted\n\
                desk does (pai-sim scene-clock: DIR/scene-clock and pai-sim-scene): its\n\
                (\"MONOTONIC_US WALL_MS\"), read at each use, under that boot id";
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
    /// Aims said on `body/gaze_command`: one after each look, and one when the
    /// looks stop.
    aimed: u64,
    /// Turns to someone asked on `act/request`.
    asked: u64,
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

/// Another clock to run on: a file of `MONOTONIC_US WALL_MS`, and its boot id
/// (the virtual lamp's scene clock, as `pai-posture` takes it).
struct Clock {
    file: PathBuf,
    boot: String,
}

impl Clock {
    fn read(file: &std::path::Path) -> Option<(u64, u64)> {
        let text = std::fs::read_to_string(file).ok()?;
        let mut words = text.split_whitespace();
        Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
    }
}

/// The clock file read at each use, its last good reading kept: a file
/// gone or half there mid-run (the scene's folder removed) holds the time
/// where it was, never sends it back to nothing.
struct Reading {
    file: PathBuf,
    last: std::sync::Mutex<(u64, u64)>,
}

impl Reading {
    /// `(monotonic_us, wall_ms)` now.
    fn now(&self) -> (u64, u64) {
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(read) = Clock::read(&self.file) {
            *last = read;
        }
        *last
    }
}

fn run(root: PathBuf, clock: Option<Clock>) -> std::io::Result<()> {
    let mut bus = Bus::new(root)?;
    // This process's time: the host's monotonic clock, or the file's. On the
    // scene's clock the bus takes the scene's messages as this boot's, and
    // what is said is stamped on it.
    let now: Box<dyn Fn() -> u64> = match &clock {
        None => Box::new(monotonic_us),
        Some(clock) => {
            let Some(first) = Clock::read(&clock.file) else {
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
                last: std::sync::Mutex::new(first),
            });
            let (wall, monotonic) = (Arc::clone(&reading), Arc::clone(&reading));
            bus = bus
                .clocks(move || wall.now().1, move || monotonic.now().0)
                .boot_id(Some(&clock.boot));
            Box::new(move || reading.now().0)
        }
    };
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let mut faces = bus.subscribe_typed(Faces::TOPIC, SUBSCRIBER, Faces::TYPE)?;
    // A person's body points (`humans/bodies/tracked`): where the head of
    // someone whose face is out of the picture must be, to look up at.
    let mut bodies = bus.subscribe_typed(Bodies::TOPIC, SUBSCRIBER, Bodies::TYPE)?;
    // A line called by the lamp's name, as `pai-call` judged it, at once when
    // the name is heard in an open line (contract 0.114).
    let mut verdicts = bus.subscribe_typed(CallVerdict::TOPIC, SUBSCRIBER, CallVerdict::TYPE)?;
    // The lamp's name rising (`name/rising`, pai-name's first sign while the
    // name is still being said): the caller is glanced at before the line is.
    let mut rising = bus.subscribe_typed(NameHeard::RISING_TOPIC, SUBSCRIBER, NameHeard::TYPE)?;
    // A line as it begins (`hearing/turn`), before any word of it is known: who
    // says it is looked at, which shows them the lamp heard.
    let mut lines = bus.subscribe_typed(HearingTurn::TOPIC, SUBSCRIBER, HearingTurn::TYPE)?;
    let mut world = bus.subscribe_typed(WorldState::TOPIC, SUBSCRIBER, WorldState::TYPE)?;
    // What the stream attends to when nothing asks for its head (contract 0.143).
    let mut attends =
        bus.subscribe_typed(ThoughtAttends::TOPIC, SUBSCRIBER, ThoughtAttends::TYPE)?;
    let mut out = bus.publisher_declared(Focus::TOPIC, &Focus::declaration(), PUBLISHER)?;
    // The head's aim: pai-body takes it from pai-attention.service as pai
    // (`pai_body::targets::GAZE`), within its 250 ms.
    let mut aim = bus.publisher_declared(Gaze::TOPIC, &Gaze::declaration(), PUBLISHER)?;
    // Turning to someone, asked of the shared action layer (`pai-act`, rank 3).
    let mut turns =
        bus.publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), PUBLISHER)?;
    let boot = clock
        .as_ref()
        .map(|clock| clock.boot.clone())
        .or_else(|| kernel_boot_id().map(str::to_owned))
        .unwrap_or_default();
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), PUBLISHER)?;
    if clock.is_some() {
        // Its stamps are that clock's, so a reader on it judges them by it.
        out.stamp_monotonic_clock();
        aim.stamp_monotonic_clock();
        turns.stamp_monotonic_clock();
        diagnostics.stamp_monotonic_clock();
    }
    let mut attention = Attention::new();
    let mut counts = Counts::default();
    let mut said_at: Option<u64> = None;
    let mut trouble_said = 0;
    eprintln!(
        "pai-attention: started, attention/focus said on change and once a second, body/gaze_command after each look"
    );
    while !stop.load(Ordering::Relaxed) {
        // Each message is timed by when it is read, on this part's clock: a
        // publisher's stamp may be on another clock (the virtual lamp's), and
        // a message arrives within milliseconds of being said.
        let mut looked = false;
        let mut any = take(&mut faces, &mut counts, |message| {
            match message.parse::<FacesAged>() {
                Ok(seen) => {
                    attention.faces_aged(&seen, now());
                    looked = true;
                    true
                }
                Err(_) => false,
            }
        });
        any |= take(&mut bodies, &mut counts, |message| {
            match message.parse::<Bodies>() {
                Ok(seen) if seen.check().is_ok() => {
                    attention.bodies(&seen, now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut verdicts, &mut counts, |message| {
            match message.parse::<CallVerdict>() {
                Ok(verdict) if verdict.check().is_ok() => {
                    // A line called by the lamp's name: who called is the
                    // face seen as the call is read (this part's own clock),
                    // once per line.
                    if verdict.kind == Some(CallKind::Start) {
                        attention.line_called(&verdict.line, now());
                    }
                    if verdict.settled {
                        attention.line_settled(&verdict.line);
                    }
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut rising, &mut counts, |message| {
            match message.parse::<NameHeard>() {
                Ok(heard) if heard.check().is_ok() => {
                    attention.name_rising(heard.ago_ms, now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut lines, &mut counts, |message| {
            match message.parse::<HearingTurn>() {
                Ok(turn) if turn.check().is_ok() => {
                    if turn.state != TurnState::Ended {
                        attention.line_heard(&turn.line, now());
                    } else if turn.words == Some(false) {
                        // Room sound, no words: nobody said a line.
                        attention.line_settled(&turn.line);
                    }
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut world, &mut counts, |message| {
            match message.parse::<WorldView>() {
                Ok(view) => {
                    attention.conversation(view.state.conversation_open);
                    attention.lamp_speaks(view.lamp.as_ref().is_some_and(|lamp| {
                        lamp.doing
                            .iter()
                            .any(|act| act.who == Actor::Voice && act.what == "speaking")
                    }));
                    true
                }
                Err(_) => false,
            }
        });
        any |= take(&mut attends, &mut counts, |message| {
            match message.parse::<ThoughtAttends>() {
                Ok(said) if said.check().is_ok() => {
                    // Both on the stream's own clock, so the age is right on
                    // any other.
                    let ago = |at: u64| message.header.at_us.saturating_sub(at);
                    let chosen = ago(said.said_at_us.unwrap_or(said.since_us));
                    attention.attends_aged(&said, said.seen_at_us.map(ago), Some(chosen), now());
                    true
                }
                _ => false,
            }
        });
        let now_us = now();
        // The head is aimed once a look, from the newest look read, the focus
        // as it stands after it; and once more, at nobody, when the looks stop.
        let gaze = if looked {
            Some(attention.aim(now_us))
        } else {
            attention.looks_stopped(now_us).then_some(Gaze {
                face: None,
                age_ms: None,
                let_go: false,
                thing: None,
            })
        };
        if gaze.is_some_and(|gaze| aim.publish_json(now_us, &gaze).is_ok()) {
            counts.aimed += 1;
        }
        if let Some(turn) = attention.ask(now_us, &boot)
            && turn.check().is_ok()
            && turns.publish_json(now_us, &turn).is_ok()
        {
            counts.asked += 1;
        }
        if let Some(focus) = attention.take(now_us)
            && focus.check().is_ok()
        {
            let _ = out.publish_json(now_us, &focus);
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
            .with("aimed", counts.aimed)
            .with("asked", counts.asked);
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
    let _ = diagnostics.publish_json(now(), &Diagnostic::stopping(HEALTH_NAME));
    eprintln!("pai-attention: stopped on purpose");
    Ok(())
}

fn main() -> ExitCode {
    let mut root = pai_env::var_os("PAI_BUS_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/pai-bus"));
    let (mut clock_file, mut boot) = (None, None);
    let mut args = std::env::args().skip(1);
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
        eprintln!("pai-attention: --bus-root must be absolute\n{USAGE}");
        return ExitCode::from(2);
    }
    let clock = match (clock_file, boot) {
        (None, None) => None,
        (Some(file), Some(boot)) => Some(Clock { file, boot }),
        _ => {
            eprintln!("pai-attention: --clock-file and --boot-id go together\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(root, clock) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-attention: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
