//! `pai-speak`: words into sound. See `docs/hear-and-speak.md`. It runs until SIGTERM or SIGINT, and
//! then says that it stops on purpose.
use pai_bus::Bus;
use pai_ipc::near::{Near, Service};
use pai_msgs::Diagnostic;
use pai_speak::{
    keep::Keep,
    serve::{Doors, NAME, Serve},
    setting::Files,
};
use std::{
    io,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const USAGE: &str = "usage: pai-speak --config FILE [--key FILE] [--model NAME] [--speed 1.0] [--language FILE] [--voice FILE] [--recordings DIR]... [--notices DIR]... [--kept DIR] [--bus-root DIR] [--clock-file FILE --boot-id ID]\n\
  --config     the voice's configuration: its service, its key's file, its voice\n\
  --key        the service's key, over the file the configuration names\n\
  --model      the model it speaks with, over the configuration's\n\
  --speed      how fast it speaks: 1.0 is the voice's own pace\n\
  --language   the lamp's language, one code (default /etc/pai/setup/language)\n\
  --voice      the voice the owner chose, by name (default where setup keeps it)\n\
  --recordings where other programs' clips lie: as loud as they are for a person who asked, else no louder than its own sounds\n\
  --notices    where its own recorded words lie, as loud as it speaks\n\
  --kept       where it keeps the sound of the lamp's own lines for a time with no voice (none without)\n\
  --bus-root   the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --clock-file with --boot-id: run on another clock, as the virtual lamp's scenes do (\"MONOTONIC_US WALL_MS\")";
/// How often it says how it is on `diagnostics`.
const REPORT: Duration = Duration::from_millis(950);

/// HAT v2's ReSpeaker Lite, as the USB names it, as `pai-sound` finds it.
const RESPEAKER_LITE: (&str, &str) = ("2886", "0019");

/// Whether the lamp hears by the ReSpeaker Lite, which takes the lamp's own voice out on its chip (#13224).
fn respeaker_lite_here() -> bool {
    let Ok(devices) = std::fs::read_dir("/sys/bus/usb/devices") else {
        return false;
    };
    devices.flatten().any(|device| {
        let is = |name: &str, id: &str| {
            std::fs::read_to_string(device.path().join(name)).is_ok_and(|text| text.trim() == id)
        };
        is("idVendor", RESPEAKER_LITE.0) && is("idProduct", RESPEAKER_LITE.1)
    })
}

/// `(monotonic_us, wall_ms)` from a scene's clock file: two numbers.
fn read_clock(file: &Path) -> Option<(u64, u64)> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut words = text.split_whitespace();
    Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
}

/// `bus` on the clock in `file`, read at each use, under `boot`. A file gone or half there holds the time where it was.
fn on_clock(bus: Bus, file: PathBuf, boot: &str) -> io::Result<Bus> {
    let first = read_clock(&file).ok_or_else(|| {
        let why = format!("{} is not a clock: MONOTONIC_US WALL_MS", file.display());
        io::Error::new(io::ErrorKind::InvalidInput, why)
    })?;
    let last = Arc::new(Mutex::new(first));
    let now = Arc::new(move || {
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        *last = read_clock(&file).unwrap_or(*last);
        *last
    });
    let wall = Arc::clone(&now);
    Ok(bus
        .clocks(move || wall().1, move || now().0)
        .boot_id(Some(boot)))
}

fn run(
    root: PathBuf,
    files: Files,
    (recordings, notices): (Vec<PathBuf>, Vec<PathBuf>),
    kept: Option<PathBuf>,
    clock: Option<(PathBuf, String)>,
) -> io::Result<()> {
    let stopping = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(signal, stopping.clone())?;
    }
    let on_a_scene = clock.is_some();
    let asks = Bus::new(root)?;
    let mut bus = asks.clone();
    if let Some((file, boot)) = clock {
        bus = on_clock(bus, file, &boot)?;
    }
    let mut health = bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), NAME)?;
    let of_language = files.clone();
    let voices = move || match files.voices() {
        Ok(voices) => voices,
        Err(why) => {
            eprintln!("pai-speak: its voice's setting can't be read ({why})");
            Vec::new()
        }
    };
    let mut serve = Serve::on(&bus, Doors::on(&bus, &asks)?, voices)?
        .playing(recordings)
        .with_notices(notices)
        .nearer(Near::follow(&bus, NAME, Service::Speech));
    if !on_a_scene && respeaker_lite_here() {
        eprintln!("pai-speak: it hears by the ReSpeaker Lite (#13224)");
        serve = serve.on_a_lite();
    }
    if on_a_scene {
        serve = serve.on_a_scene();
        health.stamp_monotonic_clock();
    }
    if let Some(folder) = kept {
        serve = serve.keeping(Keep::at(folder), move || of_language.kept_lines());
    }
    eprintln!("pai-speak: ready");
    let mut reported: Option<Instant> = None;
    while !stopping.load(Ordering::Acquire) {
        serve.step()?;
        if reported.is_none_or(|at| at.elapsed() >= REPORT) {
            reported = Some(Instant::now());
            // Nobody learns from it for now how it is; it goes on all the same.
            if let Err(error) = health.publish_json(bus.now().monotonic_us, &serve.is()) {
                eprintln!("pai-speak: how it is isn't told: {error}");
            }
        }
    }
    health.publish_json(bus.now().monotonic_us, &Diagnostic::stopping(NAME))?;
    eprintln!("pai-speak: stopped on purpose");
    Ok(())
}

type Arguments = (
    PathBuf,
    Files,
    (Vec<PathBuf>, Vec<PathBuf>),
    Option<PathBuf>,
    Option<(PathBuf, String)>,
);

fn arguments() -> Option<Arguments> {
    let (mut clock_file, mut boot) = (None, None);
    let mut kept = None;
    let (mut recordings, mut notices) = (Vec::new(), Vec::new());
    let mut root = pai_env::var_os("PAI_BUS_ROOT").map_or("/run/pai-bus".into(), PathBuf::from);
    let mut files = Files {
        config: PathBuf::new(),
        key: None,
        language: "/etc/pai/setup/language".into(),
        voice: pai_msgs::chosen_voice::VOICE_FILE.into(),
        own: pai_env::var_os("CREDENTIALS_DIRECTORY").map(PathBuf::from),
        model: None,
        speed: 1.0,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next()?;
        match arg.as_str() {
            "--config" => files.config = value.into(),
            "--key" => files.key = Some(value.into()),
            "--model" => files.model = Some(value),
            "--speed" => files.speed = value.parse().ok().filter(|speed: &f64| *speed > 0.0)?,
            "--language" => files.language = value.into(),
            "--voice" => files.voice = value.into(),
            "--recordings" => recordings.push(value.into()),
            "--notices" => notices.push(value.into()),
            "--kept" => kept = Some(value.into()),
            "--bus-root" => root = value.into(),
            "--clock-file" => clock_file = Some(PathBuf::from(value)),
            "--boot-id" => boot = Some(value),
            _ => return None,
        }
    }
    let clock = match (clock_file, boot) {
        (None, None) => None,
        (Some(file), Some(boot)) => Some((file, boot)),
        _ => return None,
    };
    files
        .config
        .is_absolute()
        .then_some((root, files, (recordings, notices), kept, clock))
}

fn main() -> ExitCode {
    // A line of its log never holds it up (`pai_ipc::log_relay`).
    let _log = pai_ipc::log_relay::guard();
    // Where a panic happened, never its message, for the crash report.
    pai_ipc::stop_note::on_panic();
    let Some((root, files, recordings, kept, clock)) = arguments() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(root, files, recordings, kept, clock) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-speak: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
