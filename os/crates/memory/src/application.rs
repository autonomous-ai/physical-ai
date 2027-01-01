// Shared application body; the ordinary binary supplies Reporter::start.
use pai_memory::{
    health::{CountSource, Reporter, State},
    server::Server,
    store::{LocalTime, Options, Store, private_dir},
    tiers,
};
use std::{
    ffi::OsString,
    io::{self, Write},
    panic::Location,
    path::PathBuf,
    process::ExitCode,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const USAGE: &str = "usage: pai-memory --dir ABSOLUTE_DIR --socket ABSOLUTE_SOCKET_PATH [--keep-days N] [--utc-offset-minutes M | --zone system|NAME] [--memory-days] [--bus-root ABSOLUTE_DIR] [--forget-socket ABSOLUTE_SOCKET_PATH --forget-group NAME] [--clock-file FILE --boot-id ID] [--owner-file ABSOLUTE_FILE]";

const HELP: &str = "Keeps what the lamp remembers under --dir, a directory only its owner can enter (made\nwith mode 0700 if it is not there; refused if its group or everyone can enter it).\nThe default stores a journal file for each local day and a kept file per person.\n--memory-days opts into SQLite, ranked search and linked observations, importing and\nremoving the old files before serving. That directory then requires --memory-days;\nno model is configured or called. See docs/memory-days.md before enabling it.\nAnswers one JSON object per line on --socket (mode 0600), with ready beside the\nsocket while taking requests. --keep-days N (default 30, at least 1): delete journal\ndays more than N days before today. --utc-offset-minutes M (default 0, -720 to 840):\nminutes east of UTC for day boundaries, the same all year. --zone system takes the\nlamp's own time zone (/etc/localtime, written at setup) at each moment, across daylight\nsaving and a zone setup changes while it runs; --zone NAME names one. Not both.\n--bus-root ABSOLUTE_DIR also serves memory/remember and memory/recall privately\nand memory/forget by ID, reports health once a second and publishes full\nforgets on memory/forgot. Without it the sockets work on their own.\n--forget-socket ABSOLUTE_SOCKET_PATH --forget-group NAME (both or neither) opens a\nsecond socket, mode 0660 and owned by group NAME from /etc/group, that takes only\n{\"op\":\"forget_person\",\"person\":ID}: the app's removal of a person, and\n{\"op\":\"forget_app_facts\",\"source\":\"app:NAME\"}: pai-control's removal of an app.\n--clock-file FILE --boot-id ID (both or neither, with --bus-root) runs memory/ahead and\nthe forgets told (memory/forgot, memory/forgot_one, their mark on memory/pages) on another clock, as the virtual lamp's scripted desk does (pai-sim scene-clock:\nDIR/scene-clock and pai-sim-scene); all else stays on the lamp's.\n--owner-file ABSOLUTE_FILE (with --bus-root) answers memory/person, the owner's name\nfrom that file read at each ask, to pai-skills alone; without it the answer is no name.\nWith --bus-root it also keeps plain pages under DIR/Pages: each note of the stream's\n(memory/note, from pai-act alone) on today's page, read by pai-thought through the\nprivate memory/page; day pages older than --keep-days go.\nSee docs/memory.md.";

#[derive(Debug, Eq, PartialEq)]
struct Arguments {
    dir: PathBuf,
    socket: PathBuf,
    keep_days: u32,
    utc_offset_minutes: i32,
    zone: Option<String>,
    memory_days: bool,
    bus_root: Option<PathBuf>,
    /// The app's narrow socket and the group it is for: both or neither.
    forget: Option<(PathBuf, String)>,
    /// A scene's clock file and its boot id: both or neither.
    scene_clock: Option<(PathBuf, String)>,
    /// The owner's name file for `memory/person` (#10709's A42): memory's
    /// own systemd credential, an absolute path.
    owner_file: Option<PathBuf>,
}

fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Option<Arguments>, &'static str> {
    let mut args = args.into_iter();
    let (mut dir, mut socket, mut keep_days, mut utc_offset_minutes) = (None, None, None, None);
    let mut memory_days = false;
    let (mut bus_root, mut zone) = (None, None);
    let (mut forget_socket, mut forget_group) = (None::<PathBuf>, None::<String>);
    let (mut clock_file, mut boot_id) = (None::<PathBuf>, None::<String>);
    let mut owner_file = None::<PathBuf>;
    while let Some(key) = args.next() {
        if key == "--help" {
            let alone = dir.is_none()
                && socket.is_none()
                && keep_days.is_none()
                && utc_offset_minutes.is_none()
                && zone.is_none()
                && !memory_days
                && bus_root.is_none()
                && forget_socket.is_none()
                && forget_group.is_none()
                && clock_file.is_none()
                && boot_id.is_none()
                && owner_file.is_none()
                && args.next().is_none();
            return if alone {
                Ok(None)
            } else {
                Err("--help must be used alone")
            };
        }
        if key == "--memory-days" {
            if memory_days {
                return Err("an option was given twice");
            }
            memory_days = true;
            continue;
        }
        let known = matches!(
            key.to_str(),
            Some(
                "--dir"
                    | "--socket"
                    | "--keep-days"
                    | "--utc-offset-minutes"
                    | "--zone"
                    | "--bus-root"
                    | "--forget-socket"
                    | "--forget-group"
                    | "--clock-file"
                    | "--boot-id"
                    | "--owner-file"
            )
        );
        if !known {
            return Err("unknown option");
        }
        let value = args.next().ok_or("every option requires a value")?;
        match key.to_str() {
            Some("--dir") if dir.is_none() => dir = Some(PathBuf::from(value)),
            Some("--socket") if socket.is_none() => socket = Some(PathBuf::from(value)),
            Some("--bus-root") if bus_root.is_none() => bus_root = Some(PathBuf::from(value)),
            Some("--forget-socket") if forget_socket.is_none() => {
                forget_socket = Some(PathBuf::from(value));
            }
            Some("--forget-group") if forget_group.is_none() => {
                let name = value.to_str().filter(|name| {
                    !name.is_empty() && !name.contains([':', '\n']) && !name.trim().is_empty()
                });
                forget_group = Some(name.ok_or("--forget-group is a group's name")?.to_owned());
            }
            Some("--clock-file") if clock_file.is_none() => {
                clock_file = Some(PathBuf::from(value));
            }
            Some("--owner-file") if owner_file.is_none() => {
                let file = PathBuf::from(value);
                if !file.is_absolute() {
                    return Err("--owner-file is an absolute path");
                }
                owner_file = Some(file);
            }
            Some("--boot-id") if boot_id.is_none() => {
                let id = value.to_str().filter(|id| !id.is_empty());
                boot_id = Some(id.ok_or("--boot-id is the clock's boot id")?.to_owned());
            }
            Some("--zone") if zone.is_none() => {
                let name = value.to_str().filter(|name| !name.is_empty());
                zone = Some(
                    name.ok_or("--zone is system or a time zone's name")?
                        .to_owned(),
                );
            }
            Some("--keep-days") if keep_days.is_none() => {
                let days = value.to_str().and_then(|value| value.parse::<u32>().ok());
                keep_days = Some(
                    days.filter(|days| *days >= 1)
                        .ok_or("--keep-days is a whole number of days, at least 1")?,
                );
            }
            Some("--utc-offset-minutes") if utc_offset_minutes.is_none() => {
                let minutes = value.to_str().and_then(|value| value.parse::<i32>().ok());
                utc_offset_minutes = Some(
                    minutes
                        .filter(|minutes| (-720..=840).contains(minutes))
                        .ok_or("--utc-offset-minutes is a whole number from -720 to 840")?,
                );
            }
            _ => return Err("an option was given twice"),
        }
    }
    let forget = match (forget_socket, forget_group) {
        (Some(socket), Some(group)) => Some((socket, group)),
        (None, None) => None,
        _ => return Err("--forget-socket and --forget-group are both given or neither"),
    };
    let scene_clock = match (clock_file, boot_id) {
        (Some(file), Some(boot)) => Some((file, boot)),
        (None, None) => None,
        _ => return Err("--clock-file and --boot-id go together"),
    };
    if scene_clock.is_some() && bus_root.is_none() {
        return Err("--clock-file needs --bus-root");
    }
    if zone.is_some() && utc_offset_minutes.is_some() {
        return Err("--zone and --utc-offset-minutes are one or the other");
    }
    let arguments = Arguments {
        dir: dir.ok_or("--dir is required")?,
        socket: socket.ok_or("--socket is required")?,
        keep_days: keep_days.unwrap_or(30),
        utc_offset_minutes: utc_offset_minutes.unwrap_or(0),
        zone,
        memory_days,
        bus_root,
        forget,
        scene_clock,
        owner_file,
    };
    if !arguments.dir.is_absolute() || !arguments.socket.is_absolute() {
        return Err("--dir and --socket are absolute paths");
    }
    if arguments.socket.file_name().is_none() {
        return Err("--socket is the path of a socket file");
    }
    if let Some((socket, _)) = &arguments.forget {
        if !socket.is_absolute() || socket.file_name().is_none() {
            return Err("--forget-socket is the absolute path of a socket file");
        }
        if *socket == arguments.socket {
            return Err("--forget-socket is not the --socket path");
        }
    }
    if arguments
        .bus_root
        .as_ref()
        .is_some_and(|root| !root.is_absolute())
    {
        return Err("--bus-root is an absolute path");
    }
    Ok(Some(arguments))
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// One line to the journal. A journal that has gone away is no reason for
/// the memory to stop.
fn log(line: &str) {
    let _ = writeln!(io::stderr(), "pai-memory: {line}");
}

fn run(
    arguments: &Arguments,
    start_reporter: impl FnOnce(PathBuf, CountSource) -> io::Result<Reporter>,
) -> io::Result<()> {
    // The socket first, so that a second process started by mistake stops
    // here, before it has touched the store; the store before `ready`.
    let mut server = Server::bind(&arguments.socket)?;
    // The narrow socket, for one group: `forget_person` and an app's
    // `forget_app_facts` only. One
    // that can't be made (no such group, or a group memory's user can't
    // give, EPERM) is said and left out: memory itself still serves, and
    // the app's removal answers that memory was kept (the reviewer-lead's
    // P3 on #2563).
    if let Some((socket, group)) = &arguments.forget
        && let Err(error) = pai_memory::server::group_named(group)
            .and_then(|gid| server.open_forget_socket(socket, gid))
    {
        eprintln!("pai-memory: the forget socket is not open: {error}");
    }
    let mut reporter = arguments.bus_root.as_ref().and_then(|root| {
        start_reporter(
            root.clone(),
            if arguments.memory_days {
                CountSource::Days
            } else {
                CountSource::Legacy(arguments.dir.clone())
            },
        )
        .inspect_err(|_| log("health worker could not start; serving without reports"))
        .ok()
    });
    if reporter.is_none() && arguments.bus_root.is_none() {
        // Said once, from what was made, so that the journal, and a test,
        // can tell that reports are off rather than wait to see none.
        log("health reports off: no --bus-root");
    }
    let result = serve(arguments, server, reporter.as_ref().map(Reporter::state));
    if let Some(reporter) = &mut reporter {
        reporter.finish(result.is_err());
    }
    result
}

/// The zone, or the offset (0 unless given): an unknown zone ends the start,
/// never a silent UTC (#820).
fn local(arguments: &Arguments) -> io::Result<LocalTime> {
    match &arguments.zone {
        Some(zone) => LocalTime::zone(zone),
        None => Ok(LocalTime::Offset(arguments.utc_offset_minutes)),
    }
}

/// The start line with `--memory-days`: it names the zone when `--zone` is
/// given, and is the same as before otherwise (#820).
fn days_start_line(arguments: &Arguments) -> String {
    let zone = arguments
        .zone
        .as_ref()
        .map_or_else(String::new, |zone| format!(" zone={zone}"));
    format!("started memory_days=true{zone}; the model adapter is not configured")
}

/// Claim the bus only after the selected store opens and before readiness.
fn bind_bus(arguments: &Arguments, mut server: Server) -> io::Result<Server> {
    if let Some(file) = &arguments.owner_file {
        server = server.owner_file(file.clone());
    }
    // A scene's clock that can't be read ends the start, never a silent real
    // time, and before the bus is touched.
    let clock = match &arguments.scene_clock {
        Some((file, boot)) => pai_memory::ahead::Clock::scene(file, boot)?,
        None => pai_memory::ahead::Clock::Host,
    };
    // A second live owner must not start. Other bus failures leave the
    // sockets serving, as with the health and forget publishers.
    if let Some(root) = arguments.bus_root.as_ref() {
        if server.report_forget_calls(root).is_err() {
            log("forget call reporting could not start");
        }
        match pai_memory::forgot::ForgotOut::on_clock(root, clock.clone()) {
            Ok(out) => server = server.telling_forgets(out),
            Err(_) => log("forgets are not told: the bus could not be opened"),
        }
        if let Err(error) = server.bind_services(root) {
            if error.kind() == io::ErrorKind::AddrInUse {
                return Err(error);
            }
            log("memory bus services unavailable; serving sockets");
        }
        let told_clock = clock.clone();
        // Brain v3: recall when a person's line opens, kept for the mind.
        if server.recalling_ahead(root, clock).is_err() {
            log("recall ahead of the turn could not start; serving without it");
        }
        // The Dec 22 build (piece 13): the plain pages, written from the
        // stream's notes and read for its opening, in memory's own directory.
        let pages = local(arguments)
            .and_then(|local| {
                pai_memory::pages::Pages::open(&arguments.dir, local, arguments.keep_days)
                    .map(|pages| pages.owner_file(arguments.owner_file.clone()))
            })
            .map(|pages| server.keeping_pages(pages));
        if pages.is_err() {
            log("the pages could not start; serving without them");
        }
        // Today, the week and the people as the mind has them (#12831), from the pages and the store.
        match pai_memory::told::ToldOut::on_clock(root, told_clock.clone()) {
            Ok(out) => server.telling(out),
            Err(_) => log("what is remembered is not told: the bus could not be opened"),
        }
        // What the lamp did today and why (contract 0.124), in memory's own directory.
        match pai_memory::day_record::DayRecord::open(&arguments.dir, log) {
            Ok(record) => server.keeping_record(record),
            Err(_) => log("the day's record could not start; serving without it"),
        }
        // Not said, a reader keeps what it has.
        if server.telling_pages(root, &told_clock, log).is_err() {
            log("changed pages are not told: memory/pages could not be opened");
        }
    }
    Ok(server)
}

fn serve(arguments: &Arguments, server: Server, health: Option<&State>) -> io::Result<()> {
    if arguments.memory_days {
        let mut store = pai_memory::days::Days::open(
            Options {
                dir: arguments.dir.clone(),
                keep_days: arguments.keep_days,
                local: local(arguments)?,
            },
            now_unix_ms(),
        )
        .map_err(io::Error::other)?;
        let server = bind_bus(arguments, server)?;
        // #9388: about_me answers up to 24 lines, off unless exactly `on`.
        if pai_memory::summaries::about_me_more_set(
            pai_env::var(pai_memory::summaries::ABOUT_ME_MORE_SWITCH)
                .ok()
                .as_deref(),
        ) {
            store.enable_about_me_more();
            log("about_me_more=on");
        }
        // #9774: about_me answers fact and thread lines too, off unless exactly `on`
        // (`about_me_more_set` is the shared exactly-`on` check, not MORE's).
        if pai_memory::summaries::about_me_more_set(
            pai_env::var(pai_memory::summaries::ABOUT_ME_THREADS_SWITCH)
                .ok()
                .as_deref(),
        ) {
            store.enable_about_me_threads();
            log("about_me_threads=on");
        }
        // Meaning search (#9388), off unless PAI_MEMORY_SEMANTIC=on. One
        // that can't start is said, and memory serves on without it.
        match pai_memory::semantic::from_env(|key| pai_env::var(key).ok()) {
            Ok(None) => {}
            Ok(Some(backend)) => {
                let name = backend.name();
                match store.enable_semantic(backend) {
                    Ok(()) => log(&format!("semantic backend={name}")),
                    Err(error) => log(&format!("semantic search is off: {error}")),
                }
            }
            Err(why) => log(&format!("semantic search is off: {why}")),
        }
        // Keyword, meaning and names ranked together (#9681).
        store.enable_recall_fused();
        // A found line's later change joins the answer.
        store.enable_correction_pull();
        if let Some(health) = health {
            health.set_aside(store.set_aside());
            let counts = store
                .enable_health_counts()
                .and_then(|()| store.health_counts());
            health.counts(counts.map_err(io::Error::other));
        }
        log(&days_start_line(arguments));
        // The tiered store beside Days, off unless PAI_MEMORY_TIERS is set
        // (#4746, docs/memory-design.md). An unknown value is said and the
        // tiers stay off: memory itself starts as always.
        let switch = pai_env::var(tiers::SWITCH).ok();
        match tiers::Mode::parse(switch.as_deref()) {
            Ok(Some(mode)) => {
                let options = tiers::Options::new(arguments.dir.clone(), mode, local(arguments)?);
                let mut tiered = tiers::Tiered::start(store, options);
                log(&format!("tiers mode={}", mode.name()));
                return server.run_reporting(&mut tiered, &mut now_unix_ms, &mut log, health);
            }
            Ok(None) => {}
            Err(tiers::UnknownMode) => {
                log("PAI_MEMORY_TIERS is not off, shadow or on; the tiers stay off")
            }
        }
        // Off: a forget can't reach a tiered copy an earlier run left.
        if let Some(line) = tiers::clear_left(&arguments.dir, health) {
            log(&line);
        }
        return server.run_reporting(&mut store, &mut now_unix_ms, &mut log, health);
    }
    if pai_env::var_os(tiers::SWITCH).is_some_and(|value| value != "off" && !value.is_empty()) {
        log("PAI_MEMORY_TIERS needs --memory-days; the tiers stay off");
    }
    let mut store = Store::open(
        Options {
            dir: arguments.dir.clone(),
            keep_days: arguments.keep_days,
            local: local(arguments)?,
        },
        now_unix_ms(),
    )?;
    let server = bind_bus(arguments, server)?;
    let found = store.found();
    log(&format!(
        "started dir={} socket={} keep_days={} {} people={} skipped_lines={} expired_days={} unfinished_files={}",
        arguments.dir.display(),
        arguments.socket.display(),
        arguments.keep_days,
        match &arguments.zone {
            Some(zone) => format!("zone={zone}"),
            None => format!("utc_offset_minutes={}", arguments.utc_offset_minutes),
        },
        found.people,
        found.skipped_lines,
        found.expired_days,
        found.unfinished_files,
    ));
    server.run_reporting(&mut store, &mut now_unix_ms, &mut log, health)
}

/// A panic's line in the journal: where, and on which thread, never what
/// it said. A panic's message may carry a person's words (third-party code
/// in an embed included), and the journal is no place for them.
fn panic_line(location: Option<&Location<'_>>, thread: Option<&str>) -> String {
    let place = location.map_or_else(
        || "an unknown place".to_owned(),
        |at| format!("{}:{}", at.file(), at.line()),
    );
    format!(
        "pai-memory: panicked at {place} (thread {})",
        thread.unwrap_or("<unnamed>")
    )
}

/// Replaces the hook `log_relay` chained onto the standard one, which
/// prints the message: this one prints only [`panic_line`], then gives the
/// relay the moment `log_relay`'s own hook gave it.
fn quiet_panics() {
    std::panic::set_hook(Box::new(|info| {
        let line = panic_line(info.location(), std::thread::current().name());
        let _ = writeln!(io::stderr(), "{line}");
        pai_ipc::log_relay::finish(Duration::from_millis(300));
    }));
}

fn entrypoint(
    start_reporter: impl FnOnce(PathBuf, CountSource) -> io::Result<Reporter>,
) -> ExitCode {
    // Its log lines never block it or end it, and its last ones reach the
    // journal (`pai_ipc::log_relay`).
    let _log = pai_ipc::log_relay::guard();
    quiet_panics();
    // After `quiet_panics`, which replaces the hook before it: this one
    // chains to it.
    pai_ipc::stop_note::on_panic();
    let arguments = match parse(std::env::args_os().skip(1)) {
        Ok(Some(arguments)) => arguments,
        Ok(None) => {
            println!("{USAGE}\n\n{HELP}");
            return ExitCode::SUCCESS;
        }
        Err(why) => {
            eprintln!("pai-memory: {why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    // Before anything else is made: a directory others can enter is the
    // caller's mistake, like a wrong option.
    if let Err(error) = private_dir(&arguments.dir) {
        eprintln!("pai-memory: {error}");
        return ExitCode::from(2);
    }
    match run(&arguments, start_reporter) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-memory: {error}");
            ExitCode::FAILURE
        }
    }
}
