//! pai-learn: between conversations, makes the list of what the lamp has learned about the people it
//! talks with, and keeps it as pai-memory's `learned` pages (`docs/learn.md`, contract 0.100).
//! And once a day is over it has it read and written down, for each person who spoke on it
//! ([`by_night`], contract 0.295). `world/state` says when the talk is open, and
//! `gate/senses` whether the privacy slide is open. It runs until SIGTERM or SIGINT,
//! and then says that it stops on purpose.
mod by_night;

use pai_bus::{Bus, Message, Subscriber, monotonic_us};
use pai_learn::{BetweenTalks, PUBLISHER, SUBSCRIBER};
use pai_msgs::{Diagnostic, Level, WorldView};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "learn";
const USAGE: &str = "usage: pai-learn [--bus-root ABSOLUTE_DIR] --second-config FILE [--models FILE]\n\
                 [--clock-file FILE --boot-id BOOT]\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --second-config  the voice's second route's settings: the model the list is asked of,\n\
                made between conversations and kept in pai-memory's learned pages\n\
                (docs/learn.md, \"The list\")\n\
  --models      the owner's door, over the robot's own (default /etc/pai/models): the thinking's\n\
                line says which model is asked what they left there\n\
  --clock-file, --boot-id  a virtual lamp's scene clock, for what it hears on the bus; memory is\n\
                asked on the computer's\n\
       pai-learn list --second-config FILE [--model NAME]\n\
  the list engine once, off the bus: what's new and the current list as JSON on\n\
  stdin, the new list as JSON on stdout, asked of the model the second route's\n\
  settings file reaches (DeepSeek on a lamp; --model over its name)\n\
  (docs/learn.md, \"The list\")";
/// Longest wait with no news, so it still checks the slide, diagnostics and stop flag.
const REST: Duration = Duration::from_millis(100);
/// The most messages taken before it reports.
const MOST_AT_ONCE: usize = 64;
/// How often pai-learn says how it is on `diagnostics`.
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

fn run(
    root: PathBuf,
    config: PathBuf,
    models: PathBuf,
    clock: Option<(PathBuf, String)>,
) -> std::io::Result<()> {
    let mut bus = Bus::new(&root)?;
    if let Some((file, boot)) = &clock {
        let reading = pai_mind::clock::Reading::attach(file)?;
        let (wall, monotonic) = (Arc::clone(&reading), Arc::clone(&reading));
        bus = bus
            .clocks(move || wall.now().1, move || monotonic.now().0)
            .boot_id(Some(boot));
        pai_mind::clock::run_on(reading, boot)?;
    }
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let mut world = bus.subscribe_typed(WorldView::TOPIC, SUBSCRIBER, WorldView::TYPE)?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), PUBLISHER)?;
    diagnostics.stamp_monotonic_clock();
    let between = Arc::new(BetweenTalks::default());
    let (mut slide, open) = by_night::Slide::new(&bus)?;
    // Never joined: a stop is not held up by a model's answer on its way.
    let _night = {
        let (root, config) = (root.clone(), config.clone());
        let (between, stop) = (Arc::clone(&between), Arc::clone(&stop));
        thread::spawn(move || by_night::run(root, config, between, open, stop))
    };
    let _learner = {
        let (between, stop) = (Arc::clone(&between), Arc::clone(&stop));
        thread::spawn(move || learning(root, config, models, between, stop))
    };
    let mut counts = Counts::default();
    let mut said_at: Option<u64> = None;
    let mut trouble_said = 0;
    eprintln!("pai-learn: started");
    while !stop.load(Ordering::Relaxed) {
        let any = take(&mut world, &mut counts, |message| between.read(message));
        slide.look();
        let now = monotonic_us();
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
        if !any && pai_bus::wait([&world, &slide.senses], REST).is_err() {
            thread::sleep(REST);
        }
    }
    // Stopped on purpose: pai-health forgets the part rather than count its
    // silence as a part that stopped working.
    let _ = diagnostics.publish_json(monotonic_us(), &Diagnostic::stopping(HEALTH_NAME));
    eprintln!("pai-learn: stopped on purpose");
    Ok(())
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
/// `model` over its name, asked at `temperature`, or with none sent.
fn chat(
    config: &Path,
    model: Option<String>,
    temperature: Option<f64>,
) -> Result<pai_mind::model::ChatModel, String> {
    use pai_mind::model::{ChatModel, Settings};
    let settings = Settings::read(config).map_err(|error| error.to_string())?;
    let mut route = settings.route().map_err(|error| error.to_string())?;
    if let Some(model) = model {
        route.model = model;
    }
    route.extra.remove("temperature");
    if let Some(temperature) = temperature {
        let temperature = serde_json::json!(temperature);
        route.extra.insert("temperature".into(), temperature);
    }
    Ok(
        ChatModel::new(route, &settings.key().map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?
            .telling_refusals(),
    )
}

/// The whole of what `chat` answers to `messages`, within [`LIST_WITHIN`].
async fn whole_answer(
    chat: &pai_mind::model::ChatModel,
    messages: Vec<serde_json::Value>,
    what: &'static str,
) -> Result<String, String> {
    use pai_mind::model::{Ask, Model, Piece};
    let mut pieces = chat.ask(Ask {
        messages,
        what,
        ..Ask::default()
    });
    let mut text = String::new();
    let whole = tokio::time::timeout(LIST_WITHIN, async {
        while let Some(piece) = pieces.recv().await {
            match piece {
                Piece::Text(more) => text.push_str(&more),
                Piece::Done => return Ok(()),
                Piece::Failed(why) => return Err(why),
                Piece::UsageLimit(_) => {
                    return Err(pai_mind::model::USAGE_LIMIT_WHY.to_owned());
                }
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
}

/// The new list for `input`, asked of `chat` on `runtime`, read by [`pai_learn::list::read`].
fn ask_list(
    runtime: &tokio::runtime::Runtime,
    chat: &pai_mind::model::ChatModel,
    input: &serde_json::Value,
) -> Result<Vec<String>, String> {
    let messages = pai_learn::list::ask(input)?;
    let answer = runtime.block_on(whole_answer(chat, messages, "a list to learn from"))?;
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
    let chat = chat(config, model, Some(pai_learn::list::TEMPERATURE))?;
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

/// How often the learner looks whether it's time for a list.
const LEARN_LOOK: Duration = Duration::from_secs(5);
/// The most a memory ask is waited for.
const MEMORY_WITHIN: Duration = Duration::from_secs(5);

/// The learner (contract 0.100), on a thread of its own, so an answer on its way holds up no stop:
/// between conversations ([`pai_learn::learner::due`]) each known speaker's new lines go to the engine
/// with their current list, and the new list replaces that speaker's
/// `learned` page.
fn learning(
    root: PathBuf,
    config: PathBuf,
    models: PathBuf,
    between: Arc<BetweenTalks>,
    stop: Arc<AtomicBool>,
) {
    use pai_bus::service::Client;
    use pai_learn::{learner, left};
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
    let (runtime, recall, remember, page) = match opened {
        Ok(opened) => opened,
        Err(why) => {
            eprintln!("pai-learn: the list is never made: {why}");
            return;
        }
    };
    let mut lamp = Lamp {
        runtime,
        config,
        models,
        recall,
        remember,
        page,
        told: None,
        between: between.clone(),
    };
    let mut learner = learner::Learner::default();
    let mut left = left::Left::default();
    let mut unasked: Option<String> = None;
    let mut tried: Option<u64> = None;
    let mut said: Option<String> = None;
    eprintln!(
        "pai-learn: the list is made between conversations, at least {:?} apart",
        Duration::from_micros(learner::EVERY_US)
    );
    while !stop.load(Ordering::Relaxed) {
        thread::sleep(LEARN_LOOK);
        let now = monotonic_us();
        if !learner::due(now, &between, tried) {
            continue;
        }
        tried = Some(now);
        let started = std::time::Instant::now();
        lamp.told = pai_mind::time::zone_now().map(|(zone, _)| {
            Box::new(move |at| pai_mind::time::told(&zone, at)) as Box<dyn Fn(u64) -> String>
        });
        let lists = learner.round(&mut lamp);
        // Whatever became of the lists: it is another model that is asked this.
        let (marked, why) = left.round(&mut lamp);
        if marked > 0 {
            eprintln!("pai-learn: {marked} exchanges that they left there");
        }
        if let Some(why) = why.as_ref().filter(|why| unasked.as_ref() != Some(why)) {
            eprintln!("pai-learn: whether they left it there isn't known of all: {why}");
        }
        unasked = why;
        match lists {
            Ok(Some(made)) => {
                said = None;
                eprintln!(
                    "pai-learn: the list: {} entries, from {} lines ({} passed over) in {} ms",
                    made.entries,
                    made.lines,
                    made.passed,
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

/// The learner's memory and engine on a lamp.
struct Lamp {
    runtime: tokio::runtime::Runtime,
    config: PathBuf,
    /// The owner's door.
    models: PathBuf,
    recall: pai_bus::service::Client,
    remember: pai_bus::service::Client,
    page: pai_bus::service::Client,
    /// A time told where the lamp stands; none while that isn't known.
    told: Option<Box<dyn Fn(u64) -> String>>,
    between: Arc<BetweenTalks>,
}

/// One private ask of memory.
fn memory(
    client: &mut pai_bus::service::Client,
    body: serde_json::Value,
) -> Result<serde_json::Value, String> {
    client
        .call(&pai_mind::new_id("learn"), &body, MEMORY_WITHIN)
        .map_err(|error| format!("memory: {error}"))
}

impl pai_learn::learner::World for Lamp {
    fn recall(&mut self, body: serde_json::Value) -> Result<serde_json::Value, String> {
        memory(&mut self.recall, body)
    }
    fn remember(&mut self, body: serde_json::Value) -> Result<serde_json::Value, String> {
        memory(&mut self.remember, body)
    }
    fn page(&mut self, body: serde_json::Value) -> Result<serde_json::Value, String> {
        memory(&mut self.page, body)
    }
    fn engine(&mut self, input: &serde_json::Value) -> Result<Vec<String>, String> {
        let chat = chat(&self.config, None, Some(pai_learn::list::TEMPERATURE))?;
        ask_list(&self.runtime, &chat, input)
    }
    fn told(&self, at_unix_ms: Option<u64>) -> Option<String> {
        match at_unix_ms {
            None => pai_mind::time::told_now(),
            Some(at) => self.told.as_ref().map(|told| told(at)),
        }
    }
}

impl pai_learn::left::Asks for Lamp {
    fn answer(&mut self, messages: Vec<serde_json::Value>) -> Result<String, String> {
        use pai_mind::{door, route};
        // The thinking's own model, and thinking first: without that it took 7 of 8 plans it had wished them luck with for
        // something they had left there (#13038, 28 Dec). Nobody waits for it.
        let (line, _) = door::line(door::PROGRAM, &self.models)?
            .ok_or("the door has no line for the thinking")?;
        let chat = route::thinking_first(&self.config, None, &line).map_err(|no| no.to_string())?;
        self.runtime
            .block_on(whole_answer(&chat, messages, "whether they left it there"))
    }
    fn between_talks(&self) -> bool {
        self.between.now(monotonic_us())
    }
}

fn main() -> ExitCode {
    // A line of its log never holds it up (`pai_ipc::log_relay`).
    let _log = pai_ipc::log_relay::guard();
    let given: Vec<String> = std::env::args().skip(1).collect();
    if given.first().map(String::as_str) == Some("list") {
        return list(&given[1..]);
    }
    let mut root = pai_env::var_os("PAI_BUS_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/pai-bus"));
    let mut config = None;
    let mut models = PathBuf::from(pai_mind::door::OWNER);
    let (mut clock_file, mut boot_id) = (None, None);
    let mut args = given.into_iter();
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--bus-root", Some(value)) => root = PathBuf::from(value),
            ("--second-config", Some(value)) => config = Some(PathBuf::from(value)),
            ("--models", Some(value)) => models = PathBuf::from(value),
            ("--clock-file", Some(value)) => clock_file = Some(PathBuf::from(value)),
            ("--boot-id", Some(value)) if !value.is_empty() => boot_id = Some(value),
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
    let Some(config) = config else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if clock_file.is_some() != boot_id.is_some() {
        eprintln!("pai-learn: --clock-file and --boot-id go together\n{USAGE}");
        return ExitCode::from(2);
    }
    match run(root, config, models, clock_file.zip(boot_id)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-learn: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
