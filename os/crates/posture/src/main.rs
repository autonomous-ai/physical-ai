//! pai-posture: reads `body/joint_states`, `body/limits`, `body/now`, `body/hand` and
//! the kept `body/stand_asked`, and says where the lamp's own body is on
//! `body/posture`, on change and once a second
//! (`docs/brain-v3.md`, `docs/brain-v3-contract.md`). It runs until SIGTERM
//! or SIGINT, and then says that it stops on purpose.
use pai_bus::{Bus, Message, Subscriber, monotonic_us};
use pai_msgs::{BodyLimits, BodyNow, Diagnostic, Hand, JointState, Level, StandAsked};
use pai_posture::{BodyPosture, PUBLISHER, Posture, SUBSCRIBER, Silent};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "posture";
const USAGE: &str = "usage: pai-posture [--bus-root ABSOLUTE_DIR] [--clock-file FILE --boot-id ID]\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --clock-file  with --boot-id: run on another clock, as the virtual lamp's scripted\n\
                desk does (pai-sim scene-clock: DIR/scene-clock and pai-sim-scene): its\n\
                stamps, its judging of others' and its own time are the file's\n\
                (\"MONOTONIC_US WALL_MS\"), read at each use, under that boot id; it\n\
                then reads only body topics stamped as that clock's";
/// Nothing waiting on either topic: rest this long before looking again.
/// The joints come 10 to 25 times a second.
const REST: Duration = Duration::from_millis(20);
/// The most messages taken from one topic before looking at the other.
const MOST_AT_ONCE: usize = 64;
/// How often pai-posture says how it is on `diagnostics`.
const DIAGNOSTIC_US: u64 = 1_000_000;
/// The body's name on the bus: the only sender of `body/hand` taken, as
/// `pai-world` takes it.
const BODY: &str = "body";
/// How often it reads the stand a person asked, which the bus keeps: as
/// often as the posture is said when nothing changes.
const ASKED_US: u64 = 1_000_000;

/// What was read since it started.
#[derive(Debug, Default)]
struct Counts {
    received: u64,
    unreadable: u64,
    failing: u64,
    /// On another clock: messages not stamped as that clock's, passed over.
    elsewhere: u64,
}

/// Whether `message` is one to read: any, on the host's clock; on another
/// clock (`only`, its boot id), only one stamped as that clock's. On the
/// virtual lamp's scene clock the scene says the body (`lamp stands`,
/// `lamp folds`) and the real pai-body, stamped with no clock, says its own
/// servos as well; at the scene's speed 1 the bus can't tell them apart by
/// age, so without this the real body's pose came in between the scene's.
fn ours(message: &Message, only: Option<&str>) -> bool {
    only.is_none_or(|boot| message.header.clock.as_deref() == Some(boot))
}

/// Takes what is waiting on `subscriber`, without waiting, and gives each
/// message that is [`ours`] to `feed`. True if anything was read.
fn take(
    subscriber: &mut Subscriber,
    counts: &mut Counts,
    only: Option<&str>,
    mut feed: impl FnMut(&Message) -> bool,
) -> bool {
    let mut any = false;
    for _ in 0..MOST_AT_ONCE {
        match subscriber.recv(Duration::ZERO) {
            Ok(Some(message)) => {
                any = true;
                if !ours(&message, only) {
                    counts.elsewhere += 1;
                } else if feed(&message) {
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

/// The stand a person asked, as the bus keeps it, and the Unix milliseconds
/// it was said: `Some(None)` when none is kept or it can't be read as one,
/// `None` when the bus could not be read just now (the last one is kept).
/// Any sender's, as `pai-body` takes it (`stand_in.rs`).
fn asked_of(bus: &Bus) -> Option<Option<(StandAsked, u64)>> {
    let kept = bus.latest(StandAsked::TOPIC).ok()?;
    Some(kept.and_then(|message| {
        let asked = message.parse::<StandAsked>().ok()?;
        Some((asked, message.header.at_unix_ms))
    }))
}

fn limits_of(message: &Message) -> Option<BodyLimits> {
    message
        .parse::<BodyLimits>()
        .ok()
        .filter(|limits| limits.check().is_ok())
}

/// Another clock to run on: a file of `MONOTONIC_US WALL_MS`, and its boot id.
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
        let Ok(mut last) = self.last.lock() else {
            return (0, 0);
        };
        if let Some(read) = Clock::read(&self.file) {
            *last = read;
        }
        *last
    }
}

fn run(root: PathBuf, clock: Option<Clock>) -> std::io::Result<()> {
    let mut bus = Bus::new(root)?;
    // This process's time: the host's monotonic clock, or the file's.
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
    let mut joints = bus.subscribe_typed(JointState::TOPIC, SUBSCRIBER, JointState::TYPE)?;
    let mut limits = bus.subscribe_typed(BodyLimits::TOPIC, SUBSCRIBER, BodyLimits::TYPE)?;
    let mut motion = bus.subscribe_typed(BodyNow::TOPIC, SUBSCRIBER, BodyNow::TYPE)?;
    let mut hands = bus.subscribe_typed(Hand::TOPIC, SUBSCRIBER, Hand::TYPE)?;
    let mut out =
        bus.publisher_declared(BodyPosture::TOPIC, &BodyPosture::declaration(), PUBLISHER)?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), PUBLISHER)?;
    if clock.is_some() {
        // Its stamps are that clock's, so a reader on it judges them by it.
        out.stamp_monotonic_clock();
        diagnostics.stamp_monotonic_clock();
    }
    let mut posture = Posture::new();
    let mut counts = Counts::default();
    // The body says its limits every 10 s: the kept one, so a posture is
    // said from the first reading of the joints.
    let only = clock.as_ref().map(|clock| clock.boot.as_str());
    if let Ok(Some(message)) = bus.latest(BodyLimits::TOPIC)
        && ours(&message, only)
        && let Some(kept) = limits_of(&message)
    {
        posture.limits(&kept);
    }
    let mut said_at: Option<u64> = None;
    let mut asked_at: Option<u64> = None;
    let mut trouble_said = 0;
    let mut silent_said: Option<Silent> = None;
    eprintln!("pai-posture: started, body/posture said on change and once a second");
    while !stop.load(Ordering::Relaxed) {
        let mut any = take(&mut limits, &mut counts, only, |message| {
            match limits_of(message) {
                Some(newest) => {
                    posture.limits(&newest);
                    true
                }
                None => false,
            }
        });
        // Of the joints' readings waiting, the newest is where the body is.
        // It is timed by when it is read, on this host's clock: a publisher's
        // stamp may be on another clock (the virtual lamp's), and a reading
        // arrives within milliseconds of being said.
        let mut newest = None;
        any |= take(&mut joints, &mut counts, only, |message| {
            match message.parse::<JointState>() {
                Ok(state) if state.check().is_ok() => {
                    newest = Some(state);
                    true
                }
                _ => false,
            }
        });
        // A hand, before the joints it may have turned.
        any |= take(&mut hands, &mut counts, only, |message| {
            match message.parse::<Hand>() {
                // Another sender's is read and passed over.
                Ok(hand) => {
                    if message.header.source == BODY {
                        posture.hand(hand.pushed, now());
                        posture.wanted(hand.wanted, now());
                    }
                    true
                }
                Err(_) => false,
            }
        });
        any |= take(&mut motion, &mut counts, only, |message| {
            match message.parse::<BodyNow>() {
                Ok(body) if body.check().is_ok() => {
                    if message.header.source == BODY {
                        posture.stand_motion(body.stand_motion, now());
                    }
                    true
                }
                _ => false,
            }
        });
        if let Some(state) = newest {
            posture.joints(&state, now());
        }
        let now = now();
        if asked_at.is_none_or(|at| now.saturating_sub(at) >= ASKED_US) {
            if let Some(asked) = asked_of(&bus) {
                posture.asked(asked);
            }
            asked_at = Some(now);
        }
        if let Some(said) = posture.take(now)
            && said.check().is_ok()
        {
            let _ = out.publish_json(now, &said);
        }
        let silent = posture.silent(now);
        if silent != silent_said {
            match silent {
                Some(why) => eprintln!("pai-posture: says nothing: {}", words(why)),
                None => eprintln!("pai-posture: says the posture"),
            }
            silent_said = silent;
        }
        if said_at.is_none_or(|at| now.saturating_sub(at) >= DIAGNOSTIC_US) {
            let trouble = counts.unreadable + counts.failing;
            let diagnostic = match silent {
                _ if trouble > trouble_said => Diagnostic::new(
                    Level::Warn,
                    HEALTH_NAME,
                    "a message of the body could not be read",
                ),
                Some(why) => Diagnostic::new(Level::Warn, HEALTH_NAME, words(why)),
                None => Diagnostic::ok(HEALTH_NAME),
            }
            .with("received", counts.received)
            .with("unreadable", counts.unreadable)
            .with("failing", counts.failing)
            .with("elsewhere", counts.elsewhere);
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
    let _ = diagnostics.publish_json(now(), &Diagnostic::stopping(HEALTH_NAME));
    eprintln!("pai-posture: stopped on purpose");
    Ok(())
}

fn words(why: Silent) -> &'static str {
    match why {
        Silent::NoLimits => "no body/limits yet",
        Silent::NoPoses => "body/limits has no folded and stand poses for the arm",
        Silent::NoJoints => "no body/joint_states with the arm's joints yet",
        Silent::Stale => "body/joint_states is more than a second old",
    }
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
        eprintln!("pai-posture: --bus-root must be absolute\n{USAGE}");
        return ExitCode::from(2);
    }
    let clock = match (clock_file, boot) {
        (None, None) => None,
        (Some(file), Some(boot)) => Some(Clock { file, boot }),
        _ => {
            eprintln!("pai-posture: --clock-file and --boot-id go together\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(root, clock) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-posture: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
