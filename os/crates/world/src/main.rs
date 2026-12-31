//! pai-world: reads the senses' topics, keeps one snapshot of the moment
//! and says it on `world/state`, at once on a change and once a second
//! (`docs/world.md`, #9154). It runs until SIGTERM or SIGINT, and then says
//! that it stops on purpose.
use pai_bus::{Bus, monotonic_us};
use pai_local_time::{LocalTime, quiet_hours};
use pai_msgs::{
    Diagnostic, Level, MemoryPages, RoomKnown, WorldDoing, WorldKnown, WorldMe, WorldPart,
    WorldState,
};
use pai_world::contract::WorldEvent;
use pai_world::known::Eyes;
use pai_world::parts::{Parts, Says, asked_at};
use pai_world::read::{Counts, Input, look_on, unix_ms};
use pai_world::remembered::{Remembered, asks};
use pai_world::{DoingCadence, PUBLISHER, SUBSCRIBER, ViewCadence, World, happened_same, wire};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "world";
const USAGE: &str = "usage: pai-world [--bus-root ABSOLUTE_DIR] [--zone system|ZONE] [--clock-file FILE --boot-id ID]\n\
  --bus-root  the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --zone      the lamp's zone for its quiet hours (default system)\n\
  --clock-file  with --boot-id: run on another clock, as the virtual lamp's scripted\n\
              desk does (pai-sim scene: DIR/scene-clock, MONOTONIC_US WALL_MS, and\n\
              pai-sim-scene); every stamp and every judging of one is on it\n\
       pai-world replay FILE [--check]\n\
  a recording of the bus (pai-bus record-all) taken through the world view again:\n\
  one line for each world/state pai-world said in it, with what the replay gives\n\
  then; with --check, only those that differ, and status 1 if any does\n\
       pai-world replay FILE --whole\n\
  the recording's world/state lines as this pai-world would have said them, each whole and with its\n\
  own header: the other lines aren't written, and nothing is compared\n\
       pai-world replay FILE --as-said\n\
  the same, without those this pai-world wouldn't have said, as nothing in them was new";
/// The longest wait on the desk's clock (`--clock-file`), which can run many times
/// faster than real time, and moves with no message to wake on: at 30 times, 50 ms is 1.5 s of
/// the desk's time, and the voice's slide reading (a 50 ms lease) would be over before each look.
const DESK_REST: Duration = Duration::from_millis(1);
/// How often pai-world says how it is on `diagnostics`: once a second, as
/// the topic asks. pai-health takes a part not heard from for 5 s as stale.
const DIAGNOSTIC_US: u64 = 1_000_000;

/// This process's clocks now, `(monotonic_us, unix_ms)`.
type Now = Arc<dyn Fn() -> (u64, u64) + Send + Sync>;

/// The clock in a file (`MONOTONIC_US WALL_MS`, as `pai-sim scene` keeps
/// `DIR/scene-clock`), read at each use; the last good reading stands while
/// the file is being replaced.
struct FileClock {
    file: PathBuf,
    last: Mutex<(u64, u64)>,
}

impl FileClock {
    fn read(file: &std::path::Path) -> Option<(u64, u64)> {
        let text = std::fs::read_to_string(file).ok()?;
        let mut words = text.split_whitespace();
        Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
    }

    /// `(monotonic_us, wall_ms)` now.
    fn now(&self) -> (u64, u64) {
        let Ok(mut last) = self.last.lock() else {
            return (0, 0);
        };
        if let Some(read) = Self::read(&self.file) {
            *last = read;
        }
        *last
    }
}

fn run(root: PathBuf, zone: &str, clock: Option<(PathBuf, String)>) -> std::io::Result<()> {
    let asked = root.clone();
    let mut bus = Bus::new(root)?;
    // This process's clocks, `(monotonic_us, unix_ms)`: the host's, or the
    // file's, under its boot id (Brain v3's rig, "the loop on the scene
    // clock"). Every stamp, every judging of one and the quiet hours follow
    // them.
    let on_desk = clock.is_some();
    let now: Now = match clock {
        None => Arc::new(|| (monotonic_us(), unix_ms())),
        Some((file, boot)) => {
            let Some(first) = FileClock::read(&file) else {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!(
                        "{} is not a clock: two numbers, MONOTONIC_US WALL_MS",
                        file.display()
                    ),
                ));
            };
            let reading = Arc::new(FileClock {
                file,
                last: Mutex::new(first),
            });
            let (wall, monotonic) = (Arc::clone(&reading), Arc::clone(&reading));
            bus = bus
                .clocks(move || wall.now().1, move || monotonic.now().0)
                .boot_id(Some(&boot));
            Arc::new(move || reading.now())
        }
    };
    let zone = LocalTime::zone(zone)?;
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let mut ears = Input::ALL
        .iter()
        .map(|input| {
            let (topic, type_name) = input.topic_and_type();
            match (type_name, input.writers()) {
                (Some(type_name), Some(writers)) => {
                    bus.subscribe_from(topic, SUBSCRIBER, type_name, writers)
                }
                (Some(type_name), None) => bus.subscribe_typed(topic, SUBSCRIBER, type_name),
                (None, _) => bus.subscribe(topic, SUBSCRIBER),
            }
            .map(|subscriber| (*input, subscriber))
        })
        .collect::<std::io::Result<Vec<_>>>()?;
    // What the start before this one last said, read before the first word of this one takes its place.
    let left = kept::<pai_msgs::WorldView>(&bus, WorldState::TOPIC);
    let left_room = WorldPart::topic("room")
        .and_then(|topic| kept::<WorldPart>(&bus, &topic))
        .and_then(|part| serde_json::from_value(part.body).ok())
        .filter(|room: &RoomKnown| room.check().is_ok());
    let mut out =
        bus.publisher_declared(WorldState::TOPIC, &WorldState::declaration(), PUBLISHER)?;
    // What the person at the desk is doing, for pai-mind and pai-thought (contract
    // 0.5): it stays on the lamp and no skill reads it.
    let mut doing_out =
        bus.publisher_declared(WorldDoing::TOPIC, &WorldDoing::declaration(), PUBLISHER)?;
    let mut doing_cadence = DoingCadence::default();
    let mut events =
        bus.publisher_declared(WorldEvent::TOPIC, &WorldEvent::declaration(), PUBLISHER)?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), PUBLISHER)?;
    // On the desk's clock, every message says so (`clock`, its boot id), so
    // readers on that clock judge pai-world's stamps by it, as they judge
    // the desk's own (the acceptance check's one clock). On a lamp, the
    // headers stay as they are.
    if on_desk {
        for publisher in [&mut out, &mut doing_out, &mut events, &mut diagnostics] {
            publisher.stamp_monotonic_clock();
        }
    }
    let mut world = World::new();
    // What happened is told from this start on: a forget may have come since an earlier one. Its
    // numbers go on from the clock: past any an earlier start gave, since entries come slower
    // than microseconds. This program's own clock, as the next start holds the list's number against it. The kept view can't say it: the bus sends one before it keeps it.
    world.happened_after(now().0);
    // Every topic is listened to by now, the forgets too: one from here on is heard, and one before shows in memory's mark.
    let mark = kept::<MemoryPages>(&bus, MemoryPages::TOPIC);
    let mark = mark.as_ref().map(|pages| pages.forgot.as_str());
    let nothing_forgotten = left.is_some_and(|left| world.takes_up(left, mark, now().0));
    if let Some(room) = left_room {
        world.takes_up_room(room, nothing_forgotten);
    }
    if !nothing_forgotten {
        world.listens_from(now().0);
    }
    let mut cadence = ViewCadence::default();
    let mut counts = Counts::default();
    let mut said_at: Option<u64> = None;
    // Reads that went wrong, as of the report before.
    let mut trouble_said = 0;
    eprintln!(
        "pai-world: started, {} topics read, world/state said on change and once a second; world/events as they come",
        ears.len()
    );
    // What it knows in parts, and whoever missed one is answered on the host's clock.
    let (parts, mut says) = (Parts::new(now().0), Says::default());
    parts.left(persons_left(&bus));
    let mut told: Option<pai_msgs::WorldHappened> = None;
    let door = Bus::new(asked.clone()).and_then(|bus| asked_at(&bus, PUBLISHER));
    if let Err(error) = door.and_then(|server| parts.answers(server)) {
        eprintln!("pai-world: nobody can ask for a part: {error}");
    }
    // Whose a face is, by memory's id: asked of the eyes, never on a topic.
    let mut eyes = Eyes::ask(asked.clone(), bus.looks_every())?;
    // Whom it knows, the days, and what it can do: by memory's word and the skills', asked on the host's clock.
    let mut remembered = Remembered::on(&bus, asks(Bus::new(asked)?))?;
    // Who has a message waiting, by the last wait. All are looked at as often as the bus asks of a
    // reader: that is when each looks for its publishers and at the value kept for it.
    let mut ready: Option<pai_bus::Ready> = None;
    let mut all_at = Instant::now();
    // Every program goes by this one: did it hang, systemd would end it and it would go on from its last word (contract 0.608).
    let notify = pai_keeper::Notify::from_environment();
    while !stop.load(Ordering::Relaxed) {
        notify.alive();
        if ready.is_none() || all_at.elapsed() >= bus.looks_every() {
            (ready, all_at) = (None, Instant::now());
        }
        look_on(&mut world, &mut ears, ready.as_ref(), &mut counts, &*now);
        eyes.tell(&mut world);
        let (now, wall) = now();
        let quiet = quiet_hours(zone.minute_of_day(wall));
        let into_today_s = u64::from(zone.minute_of_day(wall)) * 60 + wall / 1_000 % 60;
        world.today(now.saturating_sub(into_today_s * 1_000_000));
        // The moment, then the news in it: a
        // reader the news wakes (the stream steps at once) finds it in the
        // state already kept.
        remembered.look(now);
        world.skills_stand(remembered.skills());
        let mut view = world.view(now, quiet);
        // The parts first, and then the state that names them.
        let forgot_us = view.happened.as_ref().and_then(|list| list.forgot_us);
        parts.knows(forgot_us);
        if let Ok(me) = serde_json::to_value(world.me.now()) {
            parts.is(WorldMe::PART, me, forgot_us);
        }
        if let Ok(room) = serde_json::to_value(world.room()) {
            parts.is("room", room, forgot_us);
        }
        if let Some(list) = &view.happened {
            // Compared before it is written out: most looks bring nothing new to it.
            if !happened_same(told.as_ref(), Some(list)) {
                parts.happened(list.clone());
                told = Some(list.clone());
            }
        }
        for (name, body) in remembered.parts(forgot_us) {
            // One too long to be sent is none, and not the one before: that is no longer so.
            if !body.is_some_and(|body| parts.is(&name, body, forgot_us)) {
                parts.gone(&name);
            }
        }
        for part in parts.unsaid() {
            let said = says.say(&bus, PUBLISHER, now, &part, |publisher| {
                if on_desk {
                    publisher.stamp_monotonic_clock();
                }
            });
            if let Err(error) = said {
                eprintln!("pai-world: the part {} isn't said: {error}", part.name);
            }
        }
        view.parts = parts.named();
        if let Some(doing) = doing_cadence.take(world.doing_view(now), now)
            && doing.check().is_ok()
        {
            let _ = doing_out.publish_json(now, &doing);
        }
        let news = world.take_events();
        if let Some(view) = cadence.take(view, now, !news.is_empty())
            && view.check().is_ok()
            && let Ok(bytes) = wire(view)
        {
            let _ = out.publish_bytes(now, pai_bus::JSON, &bytes);
        }
        for event in news {
            let _ = events.publish_json(now, &event);
        }
        if said_at.is_none_or(|at| now.saturating_sub(at) >= DIAGNOSTIC_US) {
            // At warn while a read goes wrong: a message not its type, a
            // read that failed or a slide reading refused since the report
            // before. The counts are since it started.
            let trouble = counts.unreadable + counts.failing + counts.refused;
            let diagnostic = if trouble > trouble_said {
                Diagnostic::new(
                    Level::Warn,
                    HEALTH_NAME,
                    "a message could not be read, or a slide reading was refused",
                )
            } else {
                Diagnostic::ok(HEALTH_NAME)
            }
            .with("received", counts.received)
            .with("unreadable", counts.unreadable)
            .with("failing", counts.failing)
            .with("refused", counts.refused)
            .with("late", counts.late);
            trouble_said = trouble;
            let _ = diagnostics.publish_json(now, &diagnostic);
            said_at = Some(now);
        }
        // A message wakes it. With none it looks again as often as the bus asks of a reader, which
        // is also when what is over by the clock alone (someone gone, a window shut) is told.
        let most = if on_desk {
            DESK_REST
        } else {
            bus.looks_every()
        };
        let all = (ears.iter().map(|(_, ear)| ear)).chain(remembered.ears());
        ready = pai_bus::ready_or(all, Some(eyes.news()), most).ok();
        if ready.is_none() {
            thread::sleep(DESK_REST);
        }
    }
    // Stopped on purpose: pai-health forgets the part rather than count
    // its silence as a part that stopped working.
    let _ = diagnostics.publish_json(now().0, &Diagnostic::stopping(HEALTH_NAME));
    eprintln!("pai-world: stopped on purpose");
    Ok(())
}

/// The persons' parts that the bus keeps from an earlier start.
fn persons_left(bus: &Bus) -> Vec<String> {
    let known = WorldPart::KNOWN.trim_end_matches('/');
    let topics = std::fs::read_dir(bus.root().join(WorldPart::TOPICS).join(known));
    (topics.into_iter().flatten())
        .filter_map(|one| one.ok()?.file_name().into_string().ok())
        .map(|topic| WorldKnown::part(&topic.replace('_', "-")))
        .filter(|name| WorldPart::is_name(name))
        .collect()
}

/// The newest value the bus keeps of `topic`.
fn kept<T: serde::de::DeserializeOwned>(bus: &Bus, topic: &str) -> Option<T> {
    bus.latest(topic).ok().flatten()?.parse().ok()
}

/// `pai-world replay FILE --whole`: each `world/state` of the recording as this program would have said it, one line of a recording each, for whoever
/// plays that hour to a reader of the world (#13331). `as_said`: only those it would have said, by its own rhythm. One before the recording's first line was made of what no line says, and is left out.
fn replay_whole(file: &str, as_said: bool) -> ExitCode {
    use std::io::Write;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let (mut told, mut all) = (0_u64, 0_u64);
    let said = std::fs::File::open(file).and_then(|opened| {
        pai_world::replay::replay_each(std::io::BufReader::new(opened), |one| {
            if one.before {
                return Ok(());
            }
            all += 1;
            if as_said && !one.now {
                return Ok(());
            }
            told += 1;
            writeln!(out, "{}", one.line()?)
        })
    });
    match said.and_then(|done| out.flush().map(|()| done)) {
        Ok(done) => {
            eprintln!(
                "pai-world: replay: {} messages taken, {} unreadable, {} passed over; {told} of {all} moments written",
                done.counts.received, done.counts.unreadable, done.passed_over
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("pai-world: replay: {file}: {error}");
            ExitCode::FAILURE
        }
    }
}

/// `pai-world replay FILE [--check]` (Brain v3's test rig): each moment
/// pai-world said in the recording, beside what the replay gives for it.
fn replay(args: &[String]) -> ExitCode {
    let (file, check) = match args {
        [file, flag] if flag == "--whole" => return replay_whole(file, false),
        [file, flag] if flag == "--as-said" => return replay_whole(file, true),
        [file] => (file, false),
        [file, flag] if flag == "--check" => (file, true),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let replayed = match std::fs::File::open(file)
        .and_then(|opened| pai_world::replay::replay(std::io::BufReader::new(opened)))
    {
        Ok(replayed) => replayed,
        Err(error) => {
            eprintln!("pai-world: replay: {file}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let before = replayed
        .moments
        .iter()
        .filter(|moment| moment.before)
        .count();
    let compared = replayed.moments.len() - before;
    let same = replayed
        .moments
        .iter()
        .filter(|moment| !moment.before && moment.same())
        .count();
    for moment in &replayed.moments {
        if check && moment.holds() {
            continue;
        }
        let line = serde_json::json!({
            "n": moment.n,
            "at_us": moment.at_us,
            "same": moment.same(),
            "before_the_recording": moment.before,
            "differs": moment.differences(),
            "live": moment.live,
            "replayed": moment.replayed,
        });
        println!("{line}");
    }
    let counts = replayed.counts;
    eprintln!(
        "pai-world: replay: {same} of {compared} world views the same ({before} stamped before the recording began, not compared); {} messages taken, {} unreadable, {} slide readings refused, {} late, {} passed over",
        counts.received, counts.unreadable, counts.refused, counts.late, replayed.passed_over
    );
    if check && same < compared {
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
    // A line of its log never holds it up (`pai_ipc::log_relay`).
    let _log = pai_ipc::log_relay::guard();
    let mut root = pai_env::var_os("PAI_BUS_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/pai-bus"));
    let mut zone = String::from("system");
    let (mut clock_file, mut boot) = (None, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--bus-root", Some(value)) => root = PathBuf::from(value),
            ("--zone", Some(value)) => zone = value,
            ("--clock-file", Some(value)) => clock_file = Some(PathBuf::from(value)),
            ("--boot-id", Some(value)) => boot = Some(value),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    if !root.is_absolute() {
        eprintln!("pai-world: --bus-root must be absolute\n{USAGE}");
        return ExitCode::from(2);
    }
    let clock = match (clock_file, boot) {
        (None, None) => None,
        (Some(file), Some(boot)) => Some((file, boot)),
        _ => {
            eprintln!("pai-world: --clock-file and --boot-id go together\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(root, &zone, clock) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-world: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
