//! pai-call: reads the lines a person begins (`hearing/turn`), the lamp's
//! name heard (`name/heard`), taps of its head and presses of its main
//! button (`controls/touch`), whether it speaks (`voice/state`), how its
//! words ended (`robot/outcome`) and what the stream took a line for
//! (`thought/listening`, from `pai-thought` alone), and says once for each line,
//! on `call/verdict`, whether it was called and why (`docs/call.md`). It
//! runs until SIGTERM or SIGINT, and then says that it stops on purpose.
use pai_bus::{Bus, Message, Subscriber, monotonic_us};
use pai_call::{Call, LEAST_SCORE, PUBLISHER, SUBSCRIBER};
use pai_msgs::{
    Acting, Actor, BodyLease, BodyNow, BodyPosture, CallKind, CallVerdict, Diagnostic, HearingLine,
    HearingTurn, LampsPlan, Level, LineSource, NameHeard, RobotOutcome, SaidLine, SkillEvent,
    StopHeard, StopWord, ThoughtListening, TouchEvent, TouchGesture, TouchSource, VoiceState,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "call";
const USAGE: &str = "usage: pai-call [--bus-root ABSOLUTE_DIR] [--clock-file FILE --boot-id ID]\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --clock-file  with --boot-id: run on another clock, as the virtual lamp's scripted\n\
                desk does (pai-sim scene-clock: DIR/scene-clock and pai-sim-scene): its\n\
                stamps, its judging of others' and its own time are the file's\n\
                (\"MONOTONIC_US WALL_MS\"), read at each use, under that boot id";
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

/// A tap: of the head, or a press of the main button let go under its
/// hold, as the voice takes one. A hold is never a call.
fn a_tap(touch: &TouchEvent) -> bool {
    touch.gesture == TouchGesture::Tap
        && matches!(touch.source, TouchSource::Head | TouchSource::Primary)
}

/// The stop words heard in the sound, taken from `pai-stop` alone, as the kernel names it (Linux,
/// every lamp): one makes the lamp go still at once.
#[cfg(target_os = "linux")]
fn stop_words(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_from(
        StopHeard::TOPIC,
        SUBSCRIBER,
        StopHeard::TYPE,
        StopHeard::WRITERS,
    )
}

/// Off Linux no kernel names a sender: read by its type alone.
#[cfg(not(target_os = "linux"))]
fn stop_words(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(StopHeard::TOPIC, SUBSCRIBER, StopHeard::TYPE)
}

/// What the stream took each line for, taken from `pai-thought` alone, as the kernel names it
/// (Linux, every lamp): it decides that a line is answered.
#[cfg(target_os = "linux")]
fn listening(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_from(
        ThoughtListening::TOPIC,
        SUBSCRIBER,
        ThoughtListening::TYPE,
        ThoughtListening::WRITERS,
    )
}

/// Off Linux no kernel names a sender: read by its type alone.
#[cfg(not(target_os = "linux"))]
fn listening(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(ThoughtListening::TOPIC, SUBSCRIBER, ThoughtListening::TYPE)
}

/// What the body says of itself, taken from `pai-body` alone, as the kernel names it (Linux, every
/// lamp): it decides whether a stop has something to stop.
#[cfg(target_os = "linux")]
fn of_the_body(bus: &Bus, topic: &str, type_name: &str) -> std::io::Result<Subscriber> {
    bus.subscribe_from(topic, SUBSCRIBER, type_name, BodyNow::WRITERS)
}

/// Off Linux no kernel names a sender: read by its type alone.
#[cfg(not(target_os = "linux"))]
fn of_the_body(bus: &Bus, topic: &str, type_name: &str) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(topic, SUBSCRIBER, type_name)
}

/// The plan with other lamps, taken from `pai-lamps` alone, as the kernel names it (Linux, every
/// lamp): one not begun yet is something a stop is for.
#[cfg(target_os = "linux")]
fn lamps_plan(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_from(
        LampsPlan::TOPIC,
        SUBSCRIBER,
        LampsPlan::TYPE,
        LampsPlan::WRITERS,
    )
}

/// Off Linux no kernel names a sender: read by its type alone.
#[cfg(not(target_os = "linux"))]
fn lamps_plan(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(LampsPlan::TOPIC, SUBSCRIBER, LampsPlan::TYPE)
}

/// Another clock to run on: a file of `MONOTONIC_US WALL_MS`, and its boot id.
struct Clock {
    file: PathBuf,
    boot: String,
}

/// The clock file read at each use, its last good reading kept: a file gone
/// or half there mid-run (the scene's folder removed) holds the time where it
/// was, never sends it back to nothing (as `pai-posture`).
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
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let mut turns = bus.subscribe_typed(HearingTurn::TOPIC, SUBSCRIBER, HearingTurn::TYPE)?;
    let mut names = bus.subscribe_typed(NameHeard::TOPIC, SUBSCRIBER, NameHeard::TYPE)?;
    let mut nears = bus.subscribe_typed(NameHeard::NEAR_TOPIC, SUBSCRIBER, NameHeard::TYPE)?;
    let mut touches = bus.subscribe_typed(TouchEvent::TOPIC, SUBSCRIBER, TouchEvent::TYPE)?;
    let mut outcomes = bus.subscribe_typed(RobotOutcome::TOPIC, SUBSCRIBER, RobotOutcome::TYPE)?;
    let mut voice = bus.subscribe_typed(VoiceState::TOPIC, SUBSCRIBER, VoiceState::TYPE)?;
    let mut said_lines = bus.subscribe_typed(SaidLine::TOPIC, SUBSCRIBER, SaidLine::TYPE)?;
    let mut posture = bus.subscribe_typed(BodyPosture::TOPIC, SUBSCRIBER, BodyPosture::TYPE)?;
    let mut body = of_the_body(&bus, BodyNow::TOPIC, BodyNow::TYPE)?;
    let mut lease = of_the_body(&bus, BodyLease::TOPIC, BodyLease::TYPE)?;
    let mut skills = bus.subscribe_typed(SkillEvent::TOPIC, SUBSCRIBER, SkillEvent::TYPE)?;
    let mut plans = lamps_plan(&bus)?;
    let mut acting = Acting::new();
    let mut stops = stop_words(&bus)?;
    let mut lines = bus.subscribe_typed(HearingLine::TOPIC, SUBSCRIBER, HearingLine::TYPE)?;
    let mut thought = listening(&bus)?;
    let mut out =
        bus.publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), PUBLISHER)?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), PUBLISHER)?;
    if clock.is_some() {
        // The header says whose time it is, so the scene's checks see one clock.
        out.stamp_monotonic_clock();
        diagnostics.stamp_monotonic_clock();
    }
    let mut call = Call::new();
    let mut counts = Counts::default();
    let mut said_at: Option<u64> = None;
    let mut trouble_said = 0;
    eprintln!("pai-call: started, call/verdict said once for each line");
    while !stop.load(Ordering::Relaxed) {
        // A line's start, a tap's times and the words' end are the
        // publishers' own, on the host's monotonic clock as the contract has
        // them. A hearing is timed by when it is read, less how long before
        // the name began. Whether the lamp speaks or acts is read first, so a
        // line or a tap read with it is judged by it.
        let mut any = take(&mut voice, &mut counts, |message| {
            match message.parse::<VoiceState>() {
                Ok(state) => {
                    call.voice(state.state, message.header.at_us);
                    true
                }
                Err(_) => false,
            }
        });
        any |= take(&mut posture, &mut counts, |message| {
            match message.parse::<BodyPosture>() {
                Ok(body) if body.check().is_ok() => {
                    acting.posture(&body, clock_now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut body, &mut counts, |message| {
            match message.parse::<BodyNow>() {
                Ok(now) if now.check().is_ok() => {
                    acting.body(&now, clock_now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut lease, &mut counts, |message| {
            match message.parse::<BodyLease>() {
                Ok(held) if held.check().is_ok() => {
                    acting.lease(&held, clock_now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut skills, &mut counts, |message| {
            match message.parse::<SkillEvent>() {
                Ok(event) if event.check().is_ok() => {
                    acting.skill(&event, clock_now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut plans, &mut counts, |message| {
            match message.parse::<LampsPlan>() {
                Ok(plan) if plan.check().is_ok() => {
                    acting.plan(&plan);
                    true
                }
                _ => false,
            }
        });
        let now_us = clock_now();
        if acting.set_going(now_us) {
            call.acting(now_us);
        }
        any |= take(&mut turns, &mut counts, |message| {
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
                    call.heard(heard.score, clock_now().saturating_sub(ago_us));
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut nears, &mut counts, |message| {
            match message.parse::<NameHeard>() {
                Ok(heard) if heard.check().is_ok() => {
                    // One at the bar is on `name/heard` too, with its own start.
                    if heard.score < LEAST_SCORE {
                        let ago_us = u64::from(heard.ago_ms) * 1_000;
                        call.heard(heard.score, clock_now().saturating_sub(ago_us));
                    }
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut stops, &mut counts, |message| {
            match message.parse::<StopHeard>() {
                Ok(heard) if heard.check().is_ok() => {
                    // With no word it is a pause, unsure until the line's words tell.
                    let word = heard.word.map(|word| match word {
                        StopWord::Stop => CallKind::Stop,
                        StopWord::Pause => CallKind::Pause,
                    });
                    // Said, or a stop word that led to nothing can't be told from one
                    // never read (3 of 18 on a lamp, hear-m2, #12464, 24 Dec).
                    if !call.stop_heard(word, clock_now()) {
                        eprintln!(
                            "pai-call: a stop word heard ({:.3}) asks nothing: the lamp neither speaks, moves nor runs a skill, or is paused already",
                            heard.score
                        );
                    }
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut lines, &mut counts, |message| {
            match message.parse::<HearingLine>() {
                Ok(line) if line.check().is_ok() => {
                    let before = call.stop_stands(&line.line).filter(|_| line.r#final);
                    call.words(&line, clock_now());
                    // Why a near hearing called or didn't: how its words open, by
                    // kind, never which words (hear-m2, #12464, 24 Dec: 0.899 and
                    // 0.843 didn't, and nothing told why).
                    if line.r#final
                        && let Some(score) = call.nearly_named(&line.line)
                    {
                        eprintln!(
                            "pai-call: line {} nearly had its name ({score:.3}), and opens with {}",
                            line.line,
                            pai_call::opens_with(line.words.as_deref().unwrap_or_default())
                        );
                    }
                    // Whether the words came, and lifted the pause: on the test lamp
                    // they didn't in 7 of 7 lines with the name (hear-m2, #12464,
                    // 24 Dec). How many words, never which.
                    if let Some(stood) = before {
                        let stands = call.stop_stands(&line.line) == Some(true);
                        let words = line.words.as_deref().unwrap_or_default();
                        eprintln!(
                            "pai-call: line {} is over with {} words, a stop heard in it: {}",
                            line.line,
                            words.split_whitespace().count(),
                            match (stood, stands) {
                                (_, true) => "it stands",
                                (true, false) => "the words took it back",
                                (false, false) => "taken back before them",
                            }
                        );
                    }
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut touches, &mut counts, |message| {
            match message.parse::<TouchEvent>() {
                Ok(touch) => {
                    if a_tap(&touch) {
                        let released_us = touch.released_us.unwrap_or(touch.observed_us);
                        if !call.tapped(touch.began_us, released_us, clock_now()) {
                            eprintln!(
                                "pai-call: a tap that stopped the lamp's speech, or read too late, is no call"
                            );
                        }
                    }
                    true
                }
                Err(_) => false,
            }
        });
        // Which ask a line is said for, never its words. Read before the outcomes: it is told first.
        any |= take(&mut said_lines, &mut counts, |message| {
            match message.parse::<SaidLine>() {
                Ok(line) => {
                    if line.source != LineSource::Reply {
                        call.unshown(line.ask.as_deref());
                    }
                    true
                }
                Err(_) => false,
            }
        });
        any |= take(&mut outcomes, &mut counts, |message| {
            match message.parse::<RobotOutcome>() {
                Ok(outcome) => {
                    // The voice's acts are its words: answers, fixed lines
                    // and asked lines alike.
                    if outcome.who == Actor::Voice {
                        call.said(&outcome.ask, outcome.outcome, outcome.at_us);
                    }
                    true
                }
                Err(_) => false,
            }
        });
        any |= take(
            &mut thought,
            &mut counts,
            |message| match message.parse::<ThoughtListening>() {
                Ok(heard) if heard.check().is_ok() => {
                    call.thought(&heard);
                    true
                }
                _ => false,
            },
        );
        let now_us = clock_now();
        for verdict in call.take(now_us) {
            if verdict.check().is_err() {
                continue;
            }
            // Each line once, by its settled verdict.
            if verdict.settled && verdict.called.open {
                counts.called += 1;
            } else if verdict.settled {
                counts.not_called += 1;
            }
            let judged = match (verdict.kind, verdict.called.why) {
                (Some(kind @ (CallKind::Stop | CallKind::Pause)), _) => format!("asked: {kind:?}"),
                (_, Some(why)) => format!("called by {why:?}"),
                (_, None) => "not called".to_owned(),
            };
            let best = verdict
                .score
                .map_or_else(|| "none".to_owned(), |score| format!("{score:.3}"));
            eprintln!(
                "pai-call: line {} {}{judged} after {} ms (best hearing {best})",
                if verdict.line.is_empty() {
                    "not begun yet:"
                } else {
                    &verdict.line
                },
                if verdict.settled { "settled: " } else { "" },
                verdict.waited_ms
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
    let _ = diagnostics.publish_json(clock_now(), &Diagnostic::stopping(HEALTH_NAME));
    eprintln!("pai-call: stopped on purpose");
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
        eprintln!("pai-call: --bus-root must be absolute\n{USAGE}");
        return ExitCode::from(2);
    }
    let clock = match (clock_file, boot) {
        (None, None) => None,
        (Some(file), Some(boot)) => Some(Clock { file, boot }),
        _ => {
            eprintln!("pai-call: --clock-file and --boot-id go together\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(root, clock) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-call: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
