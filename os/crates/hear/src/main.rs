//! `pai-hear`: sound into words (`docs/pai-hear.md`). It runs until SIGTERM or SIGINT, and then says that it stops on
//! purpose.
use pai_bus::Bus;
use pai_hear::{
    asleep::Asleep,
    ear::{self, Services, Topics},
    opened::Door,
    settings,
    speech::Speech,
    turn::Turn,
};
use pai_ipc::near::{self, Near};
use pai_turn_end_wire::{
    Limits, ProcessClassifier, SMART_TURN_MODEL_FILE, WORKER_EXECUTABLE, WorkerCommand,
};
use std::{
    fs::File,
    io::{self, Read as _},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{Arc, atomic::AtomicBool},
};

const USAGE: &str = "usage: pai-hear --second-config FILE [--key-file FILE] [--own-keys DIR] --turn-end DIR [--microphone mic1|mic2] [--beside] [--bus-root ABSOLUTE_DIR]\n\
  --second-config  the voice's settings: where speech to text is\n\
  --key-file       its key, in place of the file the settings name\n\
  --own-keys       where the person's own key is, if they gave one\n\
  --turn-end       the directory with pai-turn-end and its model\n\
  --microphone     whose sound it listens to (mic2: with the lamp's own voice taken out)\n\
  --beside         the old voice still hears for the lamp: say the lines where only the comparison reads them\n\
  --bus-root       the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)";

struct Args {
    root: PathBuf,
    settings: PathBuf,
    key: Option<PathBuf>,
    own: Option<PathBuf>,
    turn_end: PathBuf,
    topics: Topics,
}

fn args() -> Option<Args> {
    let mut root = pai_env::var_os("PAI_BUS_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/pai-bus"));
    let (mut settings, mut key, mut own, mut turn_end) = (None, None, None, None);
    let (mut sound, mut topics) = (ear::SOUND, ear::FOR_THE_LAMP);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--beside" {
            topics = ear::BESIDE;
            continue;
        }
        let value = PathBuf::from(args.next()?);
        match arg.as_str() {
            "--bus-root" => root = value,
            "--second-config" => settings = Some(value),
            "--key-file" => key = Some(value),
            "--own-keys" => own = Some(value),
            "--turn-end" => turn_end = Some(value),
            "--microphone" => {
                sound = match value.to_str()? {
                    "mic1" => "mic1/audio",
                    "mic2" => ear::SOUND,
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    root.is_absolute().then_some(Args {
        root,
        settings: settings?,
        key,
        own,
        turn_end: turn_end?,
        topics: Topics {
            microphone: sound,
            ..topics
        },
    })
}

fn run(args: &Args) -> io::Result<()> {
    let bus = Bus::new(args.root.clone())?;
    let set = settings::read(&args.settings, args.key.as_deref(), args.own.as_deref())?
        .nearer(|| Near::follow(&bus, ear::NAME, near::Service::Listening));
    let services = Services {
        asleep: Asleep::bind(&bus)?,
        also: set.also,
        live: set.live,
        by: set.by,
        talk: set.talk,
        whole: set.whole,
        door: Door::bind(&bus)?,
    };
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let command = WorkerCommand::smart_turn_fast(
        args.turn_end.join(WORKER_EXECUTABLE),
        args.turn_end.join(SMART_TURN_MODEL_FILE),
    );
    let judge = ProcessClassifier::spawn(command.without_spinning(), Limits::default());
    // In each line's id, so that no two runs give one twice.
    let mut run = [0; 8];
    File::open("/dev/urandom")?.read_exact(&mut run)?;
    let run = format!("{:016x}", u64::from_be_bytes(run));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .thread_name("speech-to-text")
        .enable_all()
        .build()?;
    // `pai-eyes` is given this model, and it lies there for both.
    let speech = Speech::both(Path::new(pai_silero::MODEL_FILE)).unwrap_or_else(|error| {
        eprintln!("pai-hear: whether somebody speaks is told by the older detector alone: {error}");
        Speech::older()
    });
    let turn = Turn::new(Box::new(judge), speech);
    ear::serve(
        &bus,
        args.topics,
        run,
        services,
        turn,
        runtime.handle(),
        &stop,
    )
}

fn main() -> ExitCode {
    // A line of its log never holds it up (`pai_ipc::log_relay`).
    let _log = pai_ipc::log_relay::guard();
    let Some(args) = args() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-hear: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
