//! `pai-same-voice pairs MODEL.onnx LIST.tsv`: each clip of LIST (lines of
//! `id<TAB>path`, 16 kHz mono 16-bit WAV) embedded, then the cosine of
//! every pair, one `a<TAB>b<TAB>cosine` line each, and on standard error
//! each clip's length and how long its embedding took. Local files only.
//!
//! `pai-same-voice serve MODEL.onnx`: the voice's child (#829), a print for
//! each request on standard input, as [`pai_same_voice::serve`] describes.
//!
//! `pai-same-voice whose MODEL.onnx`: a program of its own on the bus (`PAI_BUS_ROOT`, or /run/pai-bus) that tells whose
//! voice said a line ([`pai_same_voice::whose`]).
use pai_bus::{Bus, service::Server};
use pai_msgs::WhoseVoice;
use pai_same_voice::{RATE, Voice, cosine, read_wav, whose};
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

const USAGE: &str = "usage: pai-same-voice pairs MODEL.onnx LIST.tsv\n       pai-same-voice serve MODEL.onnx\n       pai-same-voice whose MODEL.onnx";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // A line of its log never holds it up (`pai_ipc::log_relay`). Not as a child: that leaves its parent's real-time priority
    // before any other thread begins (`ordinary_priority`), and this begins one.
    let child = args.first().is_some_and(|command| command == "serve");
    let _log = (!child).then(pai_ipc::log_relay::guard);
    let done = match args.as_slice() {
        [command, model, list] if command == "pairs" => pairs(Path::new(model), Path::new(list)),
        [command, model] if command == "serve" => serve(Path::new(model)),
        [command, model] if command == "whose" => whose(Path::new(model)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-same-voice: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The model loaded, then each request answered until the voice closes
/// standard input.
fn serve(model: &Path) -> Result<(), String> {
    // Before the model loads: never at the voice's real-time priority
    // (#1445). A child that cannot leave it ends, and the check is off.
    pai_same_voice::ordinary_priority()
        .map_err(|error| format!("the ordinary priority could not be taken: {error}"))?;
    let loaded = Instant::now();
    let voice = Voice::load(model)?;
    let loaded_ms = loaded.elapsed().as_millis();
    pai_same_voice::serve(
        &mut std::io::stdin().lock(),
        &mut std::io::stdout().lock(),
        loaded_ms,
        |samples| voice.embedding(samples),
    )
    .map_err(|error| error.to_string())
}

/// Serves `voices/whose` until it is told to stop.
fn whose(model: &Path) -> Result<(), String> {
    let told = |error: std::io::Error| error.to_string();
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(signal, Arc::clone(&stop)).map_err(told)?;
    }
    let voice = Voice::load(model)?;
    let root = pai_env::var_os("PAI_BUS_ROOT").unwrap_or_else(|| "/run/pai-bus".into());
    let bus = Bus::new(PathBuf::from(root)).map_err(told)?;
    let (service, of) = (WhoseVoice::SERVICE, WhoseVoice::TYPE);
    let asks = Server::bind_private(&bus, service, of, whose::NAME, WhoseVoice::CALLERS);
    let print = |samples: &[f32]| voice.embedding(samples);
    whose::serve(&bus, asks.map_err(told)?, print, &stop).map_err(told)
}

fn pairs(model: &Path, list: &Path) -> Result<(), String> {
    let loaded = Instant::now();
    let voice = Voice::load(model)?;
    eprintln!("loaded in {} ms", loaded.elapsed().as_millis());
    let text =
        std::fs::read_to_string(list).map_err(|error| format!("{}: {error}", list.display()))?;
    let mut clips = Vec::new();
    for line in text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let (id, path) = line
            .split_once('\t')
            .ok_or_else(|| format!("not id<TAB>path: {line}"))?;
        let samples = read_wav(Path::new(path))?;
        let started = Instant::now();
        let embedding = voice.embedding(&samples)?;
        eprintln!(
            "{id}\t{:.2} s\t{} ms",
            samples.len() as f32 / RATE as f32,
            started.elapsed().as_millis()
        );
        clips.push((id.to_owned(), embedding));
    }
    for (i, (a, first)) in clips.iter().enumerate() {
        for (b, second) in &clips[i + 1..] {
            match cosine(first, second) {
                Some(value) => println!("{a}\t{b}\t{value:.4}"),
                None => return Err(format!("{a} and {b}: no cosine between their embeddings")),
            }
        }
    }
    Ok(())
}
