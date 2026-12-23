//! pai-learn: reads `robot/outcome`, `hearing/line` and `world/events`, and
//! says what the person did after each act on `learn/notes`
//! (`docs/learn.md`, `docs/brain-v3.md`). It runs until SIGTERM or SIGINT,
//! and then says that it stops on purpose.
use pai_bus::{Bus, Message, Subscriber, monotonic_us};
use pai_learn::{Learn, PUBLISHER, SUBSCRIBER};
use pai_msgs::{Diagnostic, HearingLine, LearnNote, Level, RobotOutcome, WorldEvent};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "learn";
const USAGE: &str = "usage: pai-learn [--bus-root ABSOLUTE_DIR] [--second-config FILE] [--clock-file FILE --boot-id ID]\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --second-config  the voice's second route's settings: with it, the list of what\n\
                it has learned about the people is made in each quiet and kept in\n\
                pai-memory's learned page (docs/learn.md, \"The list\"); without\n\
                it, the notes alone\n\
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

fn run(root: PathBuf, clock: Option<Clock>, config: Option<PathBuf>) -> std::io::Result<()> {
    let mut bus = Bus::new(&root)?;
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
    // When the last line was heard, on the host's clock, for the learner's quiet.
    let heard_us = Arc::new(AtomicU64::new(0));
    // Never joined: a stop is not held up by a model's answer on its way.
    let _learner = config.map(|config| {
        let (heard_us, stop) = (Arc::clone(&heard_us), Arc::clone(&stop));
        thread::spawn(move || learning(root, config, heard_us, stop))
    });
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
                    heard_us.store(monotonic_us(), Ordering::Relaxed);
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

/// The engine's model, from the second route's settings file, as `pai-mind` reaches its own:
/// `model` over its name, asked at [`pai_learn::list::TEMPERATURE`].
fn chat(config: &Path, model: Option<String>) -> Result<pai_mind::model::ChatModel, String> {
    use pai_mind::model::{ChatModel, Settings};
    let settings = Settings::read(config).map_err(|error| error.to_string())?;
    let mut route = settings.route().map_err(|error| error.to_string())?;
    if let Some(model) = model {
        route.model = model;
    }
    route.extra.insert(
        "temperature".into(),
        serde_json::json!(pai_learn::list::TEMPERATURE),
    );
    Ok(
        ChatModel::new(route, &settings.key().map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?
            .telling_refusals(),
    )
}

/// The new list for `input`, asked of `chat` on `runtime`: its whole answer within
/// [`LIST_WITHIN`], read by [`pai_learn::list::read`].
fn ask_list(
    runtime: &tokio::runtime::Runtime,
    chat: &pai_mind::model::ChatModel,
    input: &serde_json::Value,
) -> Result<Vec<String>, String> {
    use pai_mind::model::{Ask, Model, Piece};
    let messages = pai_learn::list::ask(input)?;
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
    pai_learn::list::read(&answer)
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("runtime: {error}"))
}

fn list_once(config: &Path, model: Option<String>) -> Result<serde_json::Value, String> {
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
    pai_learn::list::ask(&input)?;
    let chat = chat(config, model)?;
    let told = chat.told();
    let started = std::time::Instant::now();
    let list = ask_list(&runtime()?, &chat, &input)?;
    eprintln!(
        "pai-learn: list: {} entries from {told} in {} ms",
        list.len(),
        started.elapsed().as_millis()
    );
    Ok(serde_json::json!({ "list": list }))
}

/// `memory/forgot`, from memory alone, checked by the kernel on a lamp.
#[cfg(target_os = "linux")]
fn subscribe_forgets(bus: &Bus) -> std::io::Result<Subscriber> {
    use pai_msgs::MemoryForgot;
    bus.subscribe_from(
        MemoryForgot::TOPIC,
        SUBSCRIBER,
        MemoryForgot::TYPE,
        &[pai_mind::bus_door::MEMORY],
    )
}

/// Off Linux no kernel names a writer: typed only.
#[cfg(not(target_os = "linux"))]
fn subscribe_forgets(bus: &Bus) -> std::io::Result<Subscriber> {
    use pai_msgs::MemoryForgot;
    bus.subscribe_typed(MemoryForgot::TOPIC, SUBSCRIBER, MemoryForgot::TYPE)
}

/// Counts each `memory/forgot` on a thread of its own, until `stop`.
fn forgot(root: &Path, forgets: Arc<AtomicU64>, stop: Arc<AtomicBool>) -> std::io::Result<()> {
    let bus = Bus::new(root)?;
    let mut heard = subscribe_forgets(&bus)?;
    thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            match heard.recv(LEARN_LOOK) {
                Ok(Some(_)) => {
                    forgets.fetch_add(1, Ordering::Relaxed);
                }
                Ok(None) => {}
                Err(_) => thread::sleep(LEARN_LOOK),
            }
        }
    });
    Ok(())
}

/// How often the learner looks whether it's time for a list.
const LEARN_LOOK: Duration = Duration::from_secs(5);
/// The most a memory ask is waited for.
const MEMORY_WITHIN: Duration = Duration::from_secs(5);

/// The learner (contract 0.100), on a thread of its own and the host's clock, as every ask is:
/// in each quiet ([`pai_learn::learner::due`]) the talk journalled since the last list and
/// today's new notes go to the engine with the list as it is, and the new list replaces memory's
/// `learned` page. It never holds up the notes. `heard_us` is when the last line was heard, 0 for
/// none yet.
fn learning(root: PathBuf, config: PathBuf, heard_us: Arc<AtomicU64>, stop: Arc<AtomicBool>) {
    use pai_bus::service::Client;
    use pai_learn::learner::{self, Seen};
    let opened = (|| -> Result<_, String> {
        let bus = Bus::new(&root).map_err(|error| format!("bus: {error}"))?;
        let client = |name: &str, ty: &str| {
            Client::new_private(&bus, name, ty, PUBLISHER)
                .map_err(|error| format!("{name}: {error}"))
        };
        Ok((
            runtime()?,
            client("memory/recall", "pai_msgs/Recall")?,
            client("memory/remember", "pai_msgs/Remember")?,
            client(pai_msgs::memory_page::SERVICE, pai_msgs::memory_page::TYPE)?,
        ))
    })();
    let (runtime, mut recall, mut remember, mut page) = match opened {
        Ok(opened) => opened,
        Err(why) => {
            eprintln!("pai-learn: the list is never made: {why}");
            return;
        }
    };
    let mut seen = Seen::default();
    let mut first = true;
    let mut tried: Option<u64> = None;
    // Each `memory/forgot` heard: a list made across one is never written (Reviewer 4 on #12783).
    let forgets = Arc::new(AtomicU64::new(0));
    if let Err(why) = forgot(&root, Arc::clone(&forgets), Arc::clone(&stop)) {
        eprintln!("pai-learn: the list is never made: memory/forgot: {why}");
        return;
    }
    let mut said: Option<String> = None;
    eprintln!("pai-learn: the list is made in each quiet of 60 s, at most every 5 min");
    while !stop.load(Ordering::Relaxed) {
        thread::sleep(LEARN_LOOK);
        let now = monotonic_us();
        let heard = heard_us.load(Ordering::Relaxed);
        if !learner::due(now, (heard != 0).then_some(heard), tried) {
            continue;
        }
        tried = Some(now);
        let started = std::time::Instant::now();
        let ask = |client: &mut Client, body: serde_json::Value| {
            client
                .call(&pai_mind::new_id("learn"), &body, MEMORY_WITHIN)
                .map_err(|error| format!("memory: {error}"))
        };
        let forgets_before = forgets.load(Ordering::Relaxed);
        let made = (|| -> Result<Option<(usize, usize, usize, Seen)>, String> {
            let keep = if first {
                learner::FIRST_LINES
            } else {
                learner::MOST_LINES
            };
            let mut talk = learner::Talk::after(seen.after, keep);
            for _ in 0..learner::MOST_PAGES {
                let answer = ask(
                    &mut recall,
                    serde_json::json!({"op": "exchanges_after", "after": talk.newest,
                                       "limit": learner::PAGE_LIMIT}),
                )?;
                if !talk.take(&answer)? {
                    break;
                }
            }
            let today = ask(&mut page, serde_json::json!({"page": "today"}))?;
            let day = today["day"].as_str().unwrap_or_default().to_owned();
            let notes = learner::noted(&day, today["text"].as_str().unwrap_or_default());
            let count = notes.len();
            let new_notes = seen.new_notes(&day, notes);
            if talk.lines.is_empty() && new_notes.is_empty() {
                return Ok(None);
            }
            let learned = ask(&mut page, serde_json::json!({"page": "learned"}))?;
            let old = learner::listed(learned["text"].as_str().unwrap_or_default());
            let zone = pai_mind::time::zone_now().map(|(zone, _)| zone);
            let chat = chat(&config, None)?;
            // Each batch with the list the one before made; the notes with the last.
            let mut batches = talk.batches();
            if batches.is_empty() {
                batches.push(Vec::new());
            }
            let last = batches.len() - 1;
            let mut list = old.clone();
            for (n, batch) in batches.iter().enumerate() {
                let input = learner::input(
                    pai_mind::time::told_now(),
                    &list,
                    batch,
                    |at| zone.as_ref().map(|zone| pai_mind::time::told(zone, at)),
                    if n == last {
                        new_notes.clone()
                    } else {
                        Vec::new()
                    },
                );
                let new = ask_list(&runtime, &chat, &input)?;
                if !learner::taken(&list, &new) {
                    return Err("the model gave an empty list: the list as it was is kept".into());
                }
                list = new;
            }
            // A forget while the list was made: what it read may hold what was forgotten.
            if forgets.load(Ordering::Relaxed) != forgets_before {
                return Err("memory forgot while the list was made: made again next time".into());
            }
            ask(
                &mut remember,
                serde_json::json!({"op": "learned", "list": list}),
            )?;
            Ok(Some((
                list.len(),
                talk.lines.len(),
                new_notes.len(),
                Seen {
                    after: talk.newest,
                    day: Some(day),
                    notes: count,
                },
            )))
        })();
        match made {
            Ok(Some((entries, lines, notes, next))) => {
                seen = next;
                first = false;
                said = None;
                eprintln!(
                    "pai-learn: the list: {entries} entries, from {lines} lines and {notes} notes, in {} ms",
                    started.elapsed().as_millis()
                );
            }
            Ok(None) => {}
            Err(why) => {
                if said.as_deref() != Some(why.as_str()) {
                    eprintln!("pai-learn: the list not made: {why}; tried again in 5 min");
                    said = Some(why);
                }
            }
        }
    }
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
    let (mut clock_file, mut boot, mut config) = (None, None, None);
    let mut args = given.into_iter();
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--bus-root", Some(value)) => root = PathBuf::from(value),
            ("--clock-file", Some(value)) => clock_file = Some(PathBuf::from(value)),
            ("--boot-id", Some(value)) => boot = Some(value),
            ("--second-config", Some(value)) => config = Some(PathBuf::from(value)),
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
    match run(root, clock, config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-learn: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
