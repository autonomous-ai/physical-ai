//! `pai-mind --bus-root DIR [--listen ADDR] [--second-config FILE [--key-file FILE]] [--models FILE] [--own-keys DIR] [--skills-dir ABSOLUTE_DIR] [--judge stream|talk] [--login-callers]`: Brain v3's mind
//! (`crates/mind/README.md`). The voice hands it a line on the loopback chat door (`--listen`,
//! default 127.0.0.1:18454) or as `call/verdict` settles it; it answers with the fast model the second route's
//! settings name (`--second-config`, the voice's `second.json`), or the person's own when its key is
//! in `--own-keys` (`pai_mind::own`). Without settings it runs, and
//! every line fails at once, saying so. It acts through the actors' asks; the settings it may
//! change are those its owners' catalogs name. On a lamp only the voice's service hands it a
//! line; `--login-callers` opens the door to a caller in no service too, for a test on a host
//! systemd runs (`pai_mind::caller::login_callers`).
//!
//! On a thread of its own it judges whether each line was for the lamp, and whether it was a stop
//! (`docs/call.md`). It asks the stream's model about a line no name and no hand called; without one it
//! still hears its name and a stop. It runs until SIGTERM or SIGINT.
use pai_ipc::near::{Near, Service};
use pai_mind::acts::BusActors;
use pai_mind::bus_door::{BusDecisions, BusSenses};
use pai_mind::call::run::Asking;
use pai_mind::model::{ChatModel, Model, Unset};
use pai_mind::own::OwnFirst;
use pai_mind::{Mind, door, http, route};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const USAGE: &str = "usage: pai-mind --bus-root ABSOLUTE_DIR [--listen 127.0.0.1:PORT] [--second-config FILE [--key-file FILE]] [--models FILE] [--own-keys DIR] [--skills-dir ABSOLUTE_DIR] [--judge stream|talk] [--login-callers] [--clock-file FILE --boot-id ID]\n\
         pai-mind type '{\"text\":…}'   a line typed on the lamp itself, for the mind that runs\n\
  --models      the owner's door (/etc/pai/models): the stream's model, asked whom a line was said to\n\
  --judge       whose model is asked whom a line was said to, and after \"middle\" whether to wait on: the stream's (without this), or the talk's\n\
  --clock-file  with --boot-id: run on another clock, as the virtual lamp's scripted desk does\n\
                (pai-sim scene-clock: DIR/scene-clock and pai-sim-scene): a file of MONOTONIC_US WALL_MS";

#[derive(Debug)]
struct Args {
    bus_root: PathBuf,
    listen: SocketAddr,
    second_config: Option<PathBuf>,
    /// The key in place of the file the settings name (the unit's credential on a lamp).
    key_file: Option<PathBuf>,
    /// The owner's door: which model is asked whom a line was said to (`pai_mind::door`).
    models: PathBuf,
    /// The talk's model is asked that in its place.
    talk_judges: bool,
    /// The folder of the person's own keys (docs/own-keys.md): on a lamp, the unit's credentials.
    own_keys: Option<PathBuf>,
    /// `pai-skills`' folder, whose `tools.json` lists the installed skills.
    skills: PathBuf,
    /// Another clock to run on: its file and its boot id.
    clock: Option<(PathBuf, String)>,
    login_callers: bool,
}

fn args(mut given: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut bus_root = None;
    let mut listen = http::DEFAULT_LISTEN.to_owned();
    let mut second_config = None;
    let mut key_file = None;
    let mut models = PathBuf::from(door::OWNER);
    let mut own_keys = None;
    let mut skills = PathBuf::from(pai_mind::acts::SKILLS_FOLDER);
    let (mut clock_file, mut boot_id) = (None, None);
    let mut login_callers = false;
    let mut talk_judges = false;
    while let Some(arg) = given.next() {
        let mut value = || given.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--bus-root" => bus_root = Some(PathBuf::from(value()?)),
            "--listen" => listen = value()?,
            "--second-config" => second_config = Some(PathBuf::from(value()?)),
            "--key-file" => key_file = Some(PathBuf::from(value()?)),
            "--models" => models = PathBuf::from(value()?),
            "--own-keys" => own_keys = Some(PathBuf::from(value()?)),
            "--skills-dir" => skills = PathBuf::from(value()?),
            "--clock-file" => clock_file = Some(PathBuf::from(value()?)),
            "--boot-id" => boot_id = Some(value()?),
            "--judge" => {
                talk_judges = match value()?.as_str() {
                    "talk" => true,
                    "stream" => false,
                    other => return Err(format!("--judge {other}: stream or talk")),
                }
            }
            "--login-callers" => login_callers = true,
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    let bus_root = bus_root.ok_or("--bus-root is required")?;
    if key_file.is_some() && second_config.is_none() {
        return Err("--key-file needs --second-config".into());
    }
    if !bus_root.is_absolute() {
        return Err("--bus-root must be absolute".into());
    }
    if !skills.is_absolute() {
        return Err("--skills-dir must be absolute".into());
    }
    let listen = listen
        .parse::<SocketAddr>()
        .map_err(|_| format!("--listen {listen}: not an address and port"))?;
    let listen = http::check_listen(listen)?;
    let clock = match (clock_file, boot_id) {
        (None, None) => None,
        (Some(file), Some(boot)) if !boot.is_empty() => Some((file, boot)),
        _ => return Err("--clock-file and --boot-id go together".into()),
    };
    Ok(Args {
        bus_root,
        listen,
        second_config,
        key_file,
        models,
        talk_judges,
        own_keys,
        skills,
        clock,
        login_callers,
    })
}

fn main() -> ExitCode {
    let mut given = std::env::args().skip(1);
    if given.next().as_deref() == Some("type") {
        let json = given.next().unwrap_or_default();
        let to = std::path::Path::new(pai_mind::typed::SOCKET);
        println!("{}", pai_mind::typed::ask(to, &json));
        return ExitCode::SUCCESS;
    }
    // A line of its log never holds it up (`pai_ipc::log_relay`).
    let _log = pai_ipc::log_relay::guard();
    // Where a panic happened, never its message, for the crash report.
    pai_ipc::stop_note::on_panic();
    let args = match args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(why) => {
            eprintln!("pai-mind: {why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("pai-mind: {why}");
            ExitCode::from(1)
        }
    }
}

fn run(args: Args) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("runtime: {error}"))?;
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(signal, Arc::clone(&stop))
            .map_err(|error| format!("signal {signal}: {error}"))?;
    }
    let stream = stream_model(&args);
    // The stream's model stands behind the talk's: what the talk's gives no answer to is asked of it.
    let chat = args.second_config.as_deref().map(|path| {
        ChatModel::from_config_keyed(path, args.key_file.as_deref())
            .map(|chat| match &stream {
                Ok(next) => chat.then(next.clone()),
                Err(_) => chat,
            })
            .map_err(|error| error.to_string())
    });
    let talks = match &chat {
        Some(Ok(chat)) if args.talk_judges => {
            eprintln!(
                "pai-mind: {}, the talk's, is asked whom a line was said to (--judge talk)",
                chat.told()
            );
            // Alone: when it gives no answer the judge's own model is asked, in the words counted for that one.
            Some(Arc::new(chat.clone().alone().at_temperature(0.0)) as Arc<dyn Model>)
        }
        _ => None,
    };
    // Its thinking, for what an answer waits for and that wants to be thought about.
    let thinks = (chat.as_ref())
        .and_then(|chat| chat.as_ref().ok())
        .filter(|_| args.talk_judges)
        .and_then(|chat| chat.clone().alone().thinking());
    let mut warmed = None;
    let model: Arc<dyn Model> = match chat {
        Some(Ok(chat)) => {
            eprintln!("pai-mind: the fast model is {}", chat.told());
            let first = OwnFirst::new(args.own_keys.clone(), chat.clone());
            warmed = Some((chat, first.clone()));
            Arc::new(first)
        }
        // A lamp with no key still stops when it is told to.
        Some(Err(why)) => {
            eprintln!("pai-mind: it judges every line and can't answer one: {why}");
            Arc::new(Unset)
        }
        None => {
            eprintln!("pai-mind: no --second-config: every line fails at once");
            Arc::new(Unset)
        }
    };
    let mut bus = pai_bus::Bus::new(&args.bus_root).map_err(|error| format!("bus: {error}"))?;
    // Asks, as caller and as server, and claims stay on the host's clock, the one every actor
    // runs on: a server judges a request's time on its own clock, and drops one stamped on
    // another boot's unseen (`pai_bus::service`). Only the topics follow another clock.
    let asks = bus.clone();
    // On another clock the bus takes the scene's messages as this boot's, and the mind's own
    // times are that clock's (`pai_mind::clock`).
    if let Some((file, boot)) = &args.clock {
        let reading =
            pai_mind::clock::Reading::attach(file).map_err(|error| format!("clock: {error}"))?;
        let (wall, monotonic) = (Arc::clone(&reading), Arc::clone(&reading));
        bus = bus
            .clocks(move || wall.now().1, move || monotonic.now().0)
            .boot_id(Some(boot));
        pai_mind::clock::run_on(reading, boot).map_err(|error| format!("clock: {error}"))?;
        eprintln!("pai-mind: on the clock in {} (boot {boot})", file.display());
    }
    // Who the lamp is, by the world (contract 0.593), beside the settings' own topics for one build: they still decide.
    let _me = {
        use pai_ipc::world_parts::{Me, Setting};
        const BESIDE: &[Setting] = &[
            Setting::Character,
            Setting::Language,
            Setting::Voice,
            Setting::Place,
        ];
        let log = |line: &str| eprintln!("pai-mind: {line}");
        Me::beside(&bus, "mind_me", pai_mind::bus_door::SOURCE, BESIDE, log)
            .map_err(|error| eprintln!("pai-mind: who it is, by the world: {error}"))
    };
    let before = pai_mind::bus_door::talk_before(&bus);
    let harm_lines =
        pai_mind::aloud::harm_lines(&bus).map_err(|error| format!("hearing/line: {error}"))?;
    let decisions =
        Arc::new(BusDecisions::new(&bus).map_err(|error| format!("mind/decision: {error}"))?);
    {
        let decisions = Arc::clone(&decisions);
        std::thread::Builder::new()
            .name("mind-alive".into())
            // A third of the lease the mind's bus keeps (the default), so it stays listed.
            .spawn(move || {
                decisions.keep_alive(pai_bus::DEFAULT_LEASE / 3, &AtomicBool::new(false))
            })
            .map_err(|error| format!("mind/decision thread: {error}"))?;
    }
    // How each ask went: on the clock its actor runs on. On a scene that is the host's for the body,
    // and the scene's for the voice's stand-in: a reader on one clock drops what the other stamps.
    let outcomes = Arc::new(pai_mind::outcomes::Kept::default());
    let scene = args.clock.is_some().then_some(&bus);
    for told_on in [Some(&asks), scene].into_iter().flatten() {
        if let Err(error) = pai_mind::outcomes::read(told_on, Arc::clone(&outcomes)) {
            eprintln!("pai-mind: act/progress not read: {error}");
        }
        if let Err(error) = pai_mind::outcomes::read_works(told_on, Arc::clone(&outcomes)) {
            eprintln!("pai-mind: tasks/progress not read: {error}");
        }
    }
    let tasks = pai_mind::tasks::ActTasks::new(asks.clone(), Arc::clone(&outcomes));
    let mind = Mind::with_tasks(
        model,
        Arc::new(BusSenses::reading(bus.clone(), asks.clone())),
        decisions,
        Arc::new(BusActors::with_outcomes(asks.clone(), outcomes).with_skills(args.skills.clone())),
        Arc::new(tasks),
    );
    mind.waits_for.begin();
    if let Some(before) = before {
        mind.take_up(&before);
    }
    {
        let mind = mind.clone();
        std::thread::Builder::new()
            .name("mind-talk".into())
            .spawn(move || {
                loop {
                    mind.talk_again();
                    std::thread::sleep(pai_msgs::TalkState::EVERY);
                }
            })
            .map_err(|error| format!("{} thread: {error}", pai_msgs::TalkState::TOPIC))?;
    }
    // What it asks, is answered and does, for the day's record (contract 0.124): without it the
    // mind answers as well.
    let log = |line: &str| eprintln!("pai-mind: {line}");
    match pai_ipc::day_record::DayRecord::open(&asks, "mind", log) {
        Ok(record) => mind.recording(record),
        Err(error) => eprintln!("pai-mind: the day's record isn't kept: {error}"),
    }
    match thinks_first(&args) {
        Ok(model) => mind.thinks_first_with(model),
        Err(why) => eprintln!(
            "pai-mind: nobody to ask what a line lets the lamp off or whether an answer is counted on: {why}"
        ),
    }
    let asking = match stream {
        Ok(model) => {
            let model: Arc<dyn Model> = Arc::new(model.at_temperature(0.0));
            mind.at_once_with(at_once(talks.as_ref(), &model));
            if let Some(thinks) = thinks {
                mind.thinks_of_a_rest_with(Arc::new(thinks));
            }
            Some(Asking {
                model,
                talks,
                runtime: runtime.handle().clone(),
                talk: Some(Arc::clone(&mind)),
            })
        }
        Err(why) => {
            eprintln!("pai-mind: nobody to ask whom a line was said to: {why}");
            None
        }
    };
    let judging = judge(
        bus.clone(),
        asking,
        (Arc::clone(&mind), runtime.handle().clone()),
        stop,
    )?;
    if let Some((chat, first)) = warmed {
        if chat.is_the_talks() {
            chat.follow(Near::follow(&asks, "mind_near", Service::Chat));
        }
        // Once at start: whether the model answers at all, in one line, so a lamp (or the B arm's
        // check) says plainly when the mind can't reach it rather than at the first line.
        runtime.spawn(async move {
            let behind = chat.behind().map(|next| ("the model behind it", next));
            for (which, chat) in [("its model", Arc::new(chat))].into_iter().chain(behind) {
                let answer = chat.next_answer();
                match chat.reach().await {
                    Ok(status) if (200..300).contains(&status) => {
                        eprintln!("pai-mind: {which} answers (HTTP {status})");
                        continue;
                    }
                    Ok(status) => eprintln!("pai-mind: {which} can't be reached: HTTP {status}"),
                    Err(why) => eprintln!("pai-mind: {which} can't be reached: {why}"),
                }
                // The check reads the newest of these lines, and nobody asks again: the first line that it answers takes this one back.
                tokio::spawn(async move {
                    answer.await;
                    eprintln!("pai-mind: {which} answers by now");
                });
            }
        });
        if args.own_keys.is_some() {
            report_own_model(&asks, first.clone())?;
        }
        runtime.spawn(warm_ahead(bus.clone(), first));
    }
    // On its own: the judge, which hears a stop, runs here too.
    runtime.spawn(chat_door(
        args.listen,
        Arc::clone(&mind),
        pai_mind::caller::login_callers(args.login_callers),
    ));
    {
        let (mind, handle, asks) = (mind.clone(), runtime.handle().clone(), asks.clone());
        std::thread::Builder::new()
            .name("mind-moment".into())
            .spawn(move || {
                let stop = AtomicBool::new(false);
                if let Err(error) = pai_mind::moment::serve(&asks, mind, handle, &stop) {
                    eprintln!("pai-mind: mind/moment stopped: {error}");
                }
            })
            .map_err(|error| format!("mind/moment thread: {error}"))?;
    }
    // Each ends the program when it stops, so that it is started again and no line goes unheard.
    let notes = {
        let (mind, handle, asks) = (mind.clone(), runtime.handle().clone(), asks.clone());
        std::thread::Builder::new()
            .name("mind-notes".into())
            .spawn(move || {
                let stop = AtomicBool::new(false);
                pai_mind::aloud::serve_notes(&asks, mind, handle, &stop)
            })
            .map_err(|error| format!("mind/hear thread: {error}"))?
    };
    let harm = {
        let (bus, mind, handle) = (bus.clone(), mind.clone(), runtime.handle().clone());
        std::thread::Builder::new()
            .name("mind-harm".into())
            .spawn(move || {
                let stop = AtomicBool::new(false);
                pai_mind::aloud::serve_harm(&bus, harm_lines, mind, handle, &stop)
            })
            .map_err(|error| format!("hearing/line thread: {error}"))?
    };
    let old_turns = std::path::Path::new(pai_mind::old_monitor::FILE);
    if let Err(why) = pai_mind::old_monitor::keep_its_promise(old_turns) {
        eprintln!(
            "pai-mind: what the old monitor kept can't be looked for: {}",
            why.kind()
        );
    }
    {
        let (mind, handle, bus) = (mind.clone(), runtime.handle().clone(), bus.clone());
        std::thread::Builder::new()
            .name("mind-due".into())
            .spawn(move || {
                let stop = AtomicBool::new(false);
                if let Err(error) = pai_mind::owed::serve(&bus, &mind, &handle, &stop) {
                    eprintln!("pai-mind: what is due is not said: {error}");
                }
            })
            .map_err(|error| format!("schedule/due thread: {error}"))?;
    }
    {
        let (mind, handle, bus) = (mind.clone(), runtime.handle().clone(), bus.clone());
        std::thread::Builder::new()
            .name("mind-work".into())
            .spawn(move || {
                let stop = AtomicBool::new(false);
                if let Err(error) = pai_mind::owed::serve_work(&bus, &mind, &handle, &stop) {
                    eprintln!("pai-mind: what came of work is not said: {error}");
                }
            })
            .map_err(|error| format!("tasks/progress thread: {error}"))?;
    }
    // For one release: what the talk is about to take from the world, held against where it takes it now. It decides nothing.
    {
        let bus = bus.clone();
        std::thread::Builder::new()
            .name("mind-beside".into())
            .spawn(move || {
                let stop = AtomicBool::new(false);
                if let Err(error) = pai_mind::from_world::beside(&bus, &stop) {
                    eprintln!("pai-mind: the world isn't held against its sources: {error}");
                }
            })
            .map_err(|error| format!("world/state thread: {error}"))?;
    }
    {
        let bus = bus.clone();
        let senses: Arc<dyn pai_mind::Senses> =
            Arc::new(BusSenses::reading(bus.clone(), asks.clone()));
        std::thread::Builder::new()
            .name("mind-typed".into())
            .spawn(move || {
                if let Err(error) = pai_mind::typed::serve(&bus, &senses) {
                    eprintln!("pai-mind: a typed line can't be taken: {error}");
                }
            })
            .map_err(|error| format!("typed line thread: {error}"))?;
    }
    let hear = {
        let (mind, handle, bus) = (mind.clone(), runtime.handle().clone(), bus.clone());
        std::thread::Builder::new()
            .name("mind-hear".into())
            .spawn(move || {
                let stop = AtomicBool::new(false);
                pai_mind::aloud::serve(&bus, mind, handle, &stop)
            })
            .map_err(|error| format!("call/verdict thread: {error}"))?
    };
    let ended = runtime.block_on(async {
        tokio::select! {
            judged = judging => match judged {
                Ok(judged) => judged.map_err(|error| format!("call/verdict: {error}")),
                Err(_) => Err("call/verdict: it panicked".to_owned()),
            },
            ended = over("call/verdict", hear) => ended,
            ended = over("hearing/line", harm) => ended,
            ended = over("mind/hear", notes) => ended,
        }
    });
    // Dropped, it would wait for `mind/hear`'s thread, which never ends: the program would stay,
    // answering nobody, and systemd would start no other.
    runtime.shutdown_background();
    ended
}

/// The chat door, for the eval and a developer's machine. Without it the program goes on: it still
/// judges every line, and answers those the voice hands it on the bus.
async fn chat_door(listen: SocketAddr, mind: Arc<Mind>, login_callers: bool) {
    let ended = match tokio::net::TcpListener::bind(listen).await {
        Ok(listener) => {
            eprintln!(
                "pai-mind: the chat door on {listen}, mind/hear on the bus; {}",
                if login_callers {
                    "a caller in no service is taken too"
                } else {
                    "the voice's service only"
                }
            );
            http::serve(listener, mind, login_callers).await
        }
        Err(error) => Err(error),
    };
    if let Err(error) = ended {
        eprintln!("pai-mind: no chat door on {listen}: {error}; mind/hear on the bus goes on");
    }
}

/// Who answers a question that somebody's answer waits for: the talk's model, where whom a line was said to is asked of that.
/// The stream's own has its thoughts and their pictures before it in the same queue (the test lamp, 30 Dec: up to 37 s).
fn at_once(talks: Option<&Arc<dyn Model>>, own: &Arc<dyn Model>) -> Arc<dyn Model> {
    Arc::clone(talks.unwrap_or(own))
}

/// The stream's own model, thinking a little before it answers.
fn thinks_first(args: &Args) -> Result<Arc<dyn Model>, String> {
    let settings = args.second_config.as_deref().ok_or("no --second-config")?;
    let (line, _) = door::line(door::PROGRAM, &args.models)?
        .ok_or_else(|| format!("no line for {} in the door", door::PROGRAM))?;
    let chat = route::thinking_first(settings, args.key_file.as_deref(), &line)
        .map_err(|error| error.to_string())?;
    Ok(Arc::new(chat))
}

/// The stream's own model, by its line in the door: asked whom a line was said to, at temperature 0, as it was counted
/// (`pai_mind::for_me`), and behind the talk's, as the talk's is.
fn stream_model(args: &Args) -> Result<ChatModel, String> {
    let settings = args.second_config.as_deref().ok_or("no --second-config")?;
    let (line, from) = door::line(door::PROGRAM, &args.models)?
        .ok_or_else(|| format!("no line for {} in the door", door::PROGRAM))?;
    let (chat, path) = route::chat(settings, args.key_file.as_deref(), &line)
        .map_err(|error| error.to_string())?;
    eprintln!(
        "pai-mind: {} on {path} is asked whom a line was said to, and what the talk's gives no answer to ({from})",
        chat.told()
    );
    Ok(chat)
}

/// Starts the judge (`docs/call.md`) on a thread of its own, and gives how it ended, once it has:
/// at `stop`, or with an error.
fn judge(
    bus: pai_bus::Bus,
    asking: Option<Asking>,
    answering: pai_mind::call::run::Answering,
    stop: Arc<AtomicBool>,
) -> Result<tokio::sync::oneshot::Receiver<std::io::Result<()>>, String> {
    let (ended, how) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("mind-call".into())
        .spawn(move || {
            let judged = pai_mind::call::run::serve(&bus, asking.as_ref(), Some(&answering), &stop);
            let _ = ended.send(judged);
        })
        .map_err(|error| format!("call/verdict thread: {error}"))?;
    Ok(how)
}

/// The reader of `topic` is over: with its error, or as one that broke.
async fn over(
    topic: &str,
    reader: std::thread::JoinHandle<std::io::Result<()>>,
) -> Result<(), String> {
    match tokio::task::spawn_blocking(move || reader.join()).await {
        Ok(Ok(Ok(()))) => Ok(()),
        Ok(Ok(Err(error))) => Err(format!("{topic}: {error}")),
        _ => Err(format!("{topic} stopped")),
    }
}

/// Says how the person's own model is, once a second while they have one, for the lamp's health
/// (`mind-model`): the app shows its warning. With none it says once that it stops, so its silence
/// isn't taken for a fault.
fn report_own_model(bus: &pai_bus::Bus, model: OwnFirst) -> Result<(), String> {
    let mut out = bus
        .publisher_declared(
            pai_msgs::Diagnostic::TOPIC,
            &pai_msgs::Diagnostic::declaration(),
            pai_mind::own::HEALTH_PUBLISHER,
        )
        .map_err(|error| format!("diagnostics: {error}"))?;
    std::thread::Builder::new()
        .name("mind-model".into())
        .spawn(move || {
            let mut said = true;
            loop {
                let health = model.health();
                if health.is_some() || said {
                    said = health.is_some();
                    let report = health
                        .unwrap_or_else(|| pai_msgs::Diagnostic::stopping(pai_mind::own::HEALTH));
                    if let Err(error) = out.publish_json(pai_bus::monotonic_us(), &report) {
                        eprintln!("pai-mind: diagnostics: {error}");
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        })
        .map_err(|error| format!("mind-model thread: {error}"))?;
    Ok(())
}

/// How often the world view is looked at for a talk beginning. A short line ("Hey Lamp, what time
/// is it?") is over in under two seconds, and the connection takes part of that to open.
const LOOK_EVERY: std::time::Duration = std::time::Duration::from_millis(200);

/// Someone who came this recently may speak next.
const CAME_US: u64 = 10_000_000;

/// Whether a talk with the lamp is under way or may begin: someone just came, a conversation is
/// open, or a line is being said (the view keeps no `turn` once it has ended). Whom the line is to
/// isn't known until it's over, so any line counts. Only for warming the connection.
fn talk_near(world: &serde_json::Value) -> bool {
    let came = world["here"]["someone"] == true
        && world["here"]["since_us"]
            .as_u64()
            .zip(world["at_ms"].as_u64())
            .is_some_and(|(since, at)| (at * 1_000).saturating_sub(since) <= CAME_US);
    came || world["conversation_open"] == true
        || world["talking_to"] == "lamp"
        || world["turn"].is_object()
}

/// Warms the model's connection as a talk begins, as the voice warms its chat at a line's start:
/// while the world view has someone just come, a talk with the lamp or a line being said, whenever
/// the connection has been idle past `WARM_AFTER`, so at most once in that time. The answer's first
/// word then waits for no TLS.
async fn warm_ahead(bus: pai_bus::Bus, model: OwnFirst) {
    loop {
        tokio::time::sleep(LOOK_EVERY).await;
        // A file read: off the runtime that streams the answers.
        let reading = bus.clone();
        let talk = tokio::task::spawn_blocking(move || {
            reading
                .latest(pai_mind::WORLD_TOPIC)
                .ok()
                .flatten()
                .filter(|message| !message.expired)
                .and_then(|message| message.json().ok())
                .is_some_and(|world: serde_json::Value| talk_near(&world))
        })
        .await
        .unwrap_or(false);
        if talk {
            let chat = model.next();
            if chat.cold() {
                chat.warm().await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What an answer waits for isn't asked where the thinking stands in the queue.
    #[test]
    fn a_question_that_an_answer_waits_for_goes_where_the_answers_go() {
        let model = |name: &str| -> Arc<dyn Model> {
            let route = pai_mind::model::Route {
                url: "http://127.0.0.1:9/v1/chat/completions".to_owned(),
                model: name.to_owned(),
                extra: serde_json::Map::new(),
                deepseek: false,
            };
            Arc::new(ChatModel::new(route, "k").unwrap())
        };
        let (talks, own) = (model("talk"), model("stream"));
        assert!(Arc::ptr_eq(&at_once(Some(&talks), &own), &talks));
        assert!(Arc::ptr_eq(&at_once(None, &own), &own));
    }

    #[test]
    fn the_connection_warms_as_someone_comes_or_a_talk_is_open() {
        use serde_json::json;
        let here = |since_us: u64| json!({"at_ms": 60_000, "here": {"someone": true, "since_us": since_us}});
        assert!(talk_near(&here(55_000_000)), "just came");
        assert!(!talk_near(&here(1)), "here a while");
        assert!(!talk_near(
            &json!({"at_ms": 60_000, "here": {"someone": false, "since_us": 55_000_000}})
        ));
        assert!(talk_near(&json!({"conversation_open": true})));
        // Someone here a while says a line: as it begins, not only at its pause.
        for state in ["speaking", "pausing", "resumed"] {
            let mut line = here(1);
            line["turn"] = json!({"state": state, "since_us": 1});
            assert!(talk_near(&line), "{state}");
        }
        assert!(!talk_near(&json!({"conversation_open": false})));
    }

    /// The model's connection is opened while the line is still being said, so the answer, asked
    /// once it has ended, doesn't wait for it.
    #[tokio::test]
    async fn a_line_begun_out_of_the_quiet_opens_the_connection() {
        use serde_json::json;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let dir = tempfile::tempdir().unwrap();
        let bus = pai_bus::Bus::new(dir.path()).unwrap();
        let mut world = bus
            .publisher(pai_mind::WORLD_TOPIC, pai_bus::Kind::Latest, "world")
            .unwrap();
        let door = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let chat = ChatModel::new(
            pai_mind::model::Route {
                url: format!("http://{}/v1/chat/completions", door.local_addr().unwrap()),
                model: "m".to_owned(),
                extra: serde_json::Map::new(),
                deepseek: false,
            },
            "k",
        )
        .unwrap();
        // Here for a minute, nothing said: nothing is opened.
        let quiet = json!({"at_ms": 60_000, "here": {"someone": true, "since_us": 1}});
        world.publish_json(pai_bus::monotonic_us(), &quiet).unwrap();
        let warming = tokio::spawn(warm_ahead(bus.clone(), OwnFirst::new(None, chat)));
        let opened = tokio::time::timeout(LOOK_EVERY * 4, door.accept()).await;
        assert!(opened.is_err(), "opened with nothing said");
        let mut line = quiet;
        line["turn"] = json!({"state": "speaking", "since_us": 60_000_000});
        world.publish_json(pai_bus::monotonic_us(), &line).unwrap();
        let (mut stream, _) =
            tokio::time::timeout(std::time::Duration::from_secs(5), door.accept())
                .await
                .expect("opened as the line begins")
                .unwrap();
        let mut head = [0; 14];
        stream.read_exact(&mut head).await.unwrap();
        assert_eq!(&head, b"GET /v1/models");
        stream
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n")
            .await
            .unwrap();
        // The line goes on: the connection is warm, and isn't asked again.
        let again = tokio::time::timeout(LOOK_EVERY * 4, door.accept()).await;
        assert!(again.is_err(), "opened twice for one line");
        warming.abort();
    }

    fn given(words: &[&str]) -> Result<Args, String> {
        args(words.iter().map(|word| (*word).to_owned()))
    }

    #[test]
    fn the_options_are_checked_before_anything_starts() {
        let args = given(&["--bus-root", "/run/pai-bus"]).unwrap();
        assert_eq!(args.listen.to_string(), http::DEFAULT_LISTEN);
        assert!(args.second_config.is_none());
        assert!(args.key_file.is_none());
        let keyed = given(&[
            "--bus-root",
            "/b",
            "--second-config",
            "/c/second",
            "--key-file",
            "/c/key",
        ])
        .unwrap();
        assert_eq!(keyed.key_file, Some(PathBuf::from("/c/key")));
        assert!(
            given(&["--bus-root", "/b", "--key-file", "/c/key"])
                .unwrap_err()
                .contains("--second-config")
        );
        // The door is the voice's alone unless opened by hand.
        assert!(!args.login_callers);
        assert!(
            given(&["--bus-root", "/b", "--login-callers"])
                .unwrap()
                .login_callers
        );
        assert!(given(&[]).unwrap_err().contains("--bus-root"));
        assert_eq!(args.skills, PathBuf::from("/run/pai-skills"));
        let skills = given(&["--bus-root", "/b", "--skills-dir", "/d/skills-tools"]).unwrap();
        assert_eq!(skills.skills, PathBuf::from("/d/skills-tools"));
        assert!(given(&["--bus-root", "/b", "--skills-dir", "rel"]).is_err());
        assert!(
            given(&["--bus-root", "rel"])
                .unwrap_err()
                .contains("absolute")
        );
        let off = given(&["--bus-root", "/b", "--listen", "0.0.0.0:18454"]).unwrap_err();
        assert!(off.contains("loopback"), "{off}");
        assert!(given(&["--bus-root", "/b", "--listen", "127.0.0.1:0"]).is_err());
        assert!(
            given(&["--bus-root", "/b", "--what"])
                .unwrap_err()
                .contains("unknown")
        );
        let scene = given(&[
            "--bus-root",
            "/b",
            "--clock-file",
            "/d/scene-clock",
            "--boot-id",
            "pai-sim-scene",
        ])
        .unwrap();
        assert_eq!(
            scene.clock,
            Some((PathBuf::from("/d/scene-clock"), "pai-sim-scene".to_owned()))
        );
        assert!(
            given(&["--bus-root", "/b", "--clock-file", "/d/c"])
                .unwrap_err()
                .contains("together")
        );
        assert!(
            given(&["--bus-root", "/b", "--boot-id", "x"])
                .unwrap_err()
                .contains("together")
        );
        assert!(given(&["--bus-root", "/b"]).unwrap().clock.is_none());
        let v6 = given(&["--bus-root", "/b", "--listen", "[::1]:7"]).unwrap();
        assert_eq!(v6.listen.port(), 7);
    }
}
