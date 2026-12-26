//! `pai-speak`: words into sound. See `docs/hear-and-speak.md`. It runs until SIGTERM or SIGINT, and
//! then says that it stops on purpose.
use pai_bus::{Bus, monotonic_us};
use pai_ipc::near::{Near, Service};
use pai_msgs::Diagnostic;
use pai_speak::{
    keep::Keep,
    serve::{Doors, NAME, Serve},
    setting::Files,
};
use std::{
    io,
    path::PathBuf,
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const USAGE: &str = "usage: pai-speak --config FILE [--key FILE] [--model NAME] [--speed 1.0] [--language FILE] [--voice FILE] [--recordings DIR]... [--kept DIR] [--bus-root DIR]\n\
  --config     the voice's configuration: its service, its key's file, its voice\n\
  --key        the service's key, over the file the configuration names\n\
  --model      the model it speaks with, over the configuration's\n\
  --speed      how fast it speaks: 1.0 is the voice's own pace\n\
  --language   the lamp's language, one code (default /etc/pai/setup/language)\n\
  --voice      the voice the owner chose, by name (default where setup keeps it)\n\
  --kept       where it keeps the sound of the lamp's own lines for a time with no voice (none without)\n\
  --bus-root   the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)";
/// How often it says how it is on `diagnostics`.
const REPORT: Duration = Duration::from_millis(950);

fn run(
    root: PathBuf,
    files: Files,
    recordings: Vec<PathBuf>,
    kept: Option<PathBuf>,
) -> io::Result<()> {
    let stopping = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(signal, stopping.clone())?;
    }
    let bus = Bus::new(root)?;
    let mut health = bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), NAME)?;
    let of_language = files.clone();
    let language = files.clone();
    let voices = move || match files.voices() {
        Ok(voices) => voices,
        Err(why) => {
            eprintln!("pai-speak: its voice's setting can't be read ({why})");
            Vec::new()
        }
    };
    let mut serve = Serve::on(&bus, Doors::on(&bus)?, voices)?
        .playing(recordings)
        .speaking(move || language.language())
        .nearer(Near::follow(&bus, NAME, Service::Speech));
    if let Some(folder) = kept {
        serve = serve.keeping(Keep::at(folder), move || of_language.kept_lines());
    }
    eprintln!("pai-speak: ready");
    let mut reported: Option<Instant> = None;
    while !stopping.load(Ordering::Acquire) {
        serve.step()?;
        if reported.is_none_or(|at| at.elapsed() >= REPORT) {
            reported = Some(Instant::now());
            health.publish_json(monotonic_us(), &serve.is())?;
        }
    }
    health.publish_json(monotonic_us(), &Diagnostic::stopping(NAME))?;
    eprintln!("pai-speak: stopped on purpose");
    Ok(())
}

type Arguments = (PathBuf, Files, Vec<PathBuf>, Option<PathBuf>);

fn arguments() -> Option<Arguments> {
    let mut kept = None;
    let mut recordings = Vec::new();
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
            "--kept" => kept = Some(value.into()),
            "--bus-root" => root = value.into(),
            _ => return None,
        }
    }
    files
        .config
        .is_absolute()
        .then_some((root, files, recordings, kept))
}

fn main() -> ExitCode {
    let Some((root, files, recordings, kept)) = arguments() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(root, files, recordings, kept) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-speak: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
