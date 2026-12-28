//! The classifier's own numbers, for setting two builds side by side.
//!
//!   yamnet_answers answers MODEL.onnx OUT_DIR FILE.wav...
//!   yamnet_answers time MODEL.onnx FILE.wav
//!
//! `answers` writes OUT_DIR/<file>.f32: the 521 logits of every window of the
//! file, a window every half second, as little-endian floats. `time` prints
//! how long one patch takes. Each FILE is 16 kHz mono 16-bit.
use pai_ears::classes::{Frontend, Model, PATCH_HOP, bounds};
use std::{path::Path, time::Duration, time::Instant};

const RATE: usize = 16_000;

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["answers", model, out, files @ ..] if !files.is_empty() => answers(model, out, files),
        ["time", model, file] => time(model, file),
        _ => Err("usage: yamnet_answers answers|time, see the file's head".into()),
    }
}

fn answers(model: &str, out: &str, files: &[&str]) -> Result<(), String> {
    let model = Model::load(Path::new(model))?;
    let frontend = Frontend::new();
    for file in files {
        let pcm = read(file)?;
        let mut bytes = Vec::new();
        let mut first_frame = 0;
        while bounds(first_frame).end_sample <= pcm.len() {
            let features = frontend.features(&pcm, 0, bounds(first_frame))?;
            for logit in model.logits(&features)? {
                bytes.extend_from_slice(&logit.to_le_bytes());
            }
            first_frame += PATCH_HOP;
        }
        let name = Path::new(file).file_name().ok_or("no file name")?;
        let to = Path::new(out).join(name).with_extension("f32");
        std::fs::write(&to, bytes).map_err(|error| format!("{}: {error}", to.display()))?;
    }
    Ok(())
}

/// The CPU time this thread has used, from the kernel's own count.
fn cpu() -> Result<Duration, String> {
    let said = std::fs::read_to_string("/proc/thread-self/schedstat")
        .map_err(|error| format!("schedstat: {error}"))?;
    let ns = said.split(' ').next().and_then(|ns| ns.parse().ok());
    ns.map(Duration::from_nanos)
        .ok_or_else(|| "schedstat".into())
}

fn time(model: &str, file: &str) -> Result<(), String> {
    let started = Instant::now();
    let model = Model::load(Path::new(model))?;
    let load = started.elapsed();
    let frontend = Frontend::new();
    let pcm = read(file)?;
    let mut patches = Vec::new();
    let mut first_frame = 0;
    while bounds(first_frame).end_sample <= pcm.len() && patches.len() < 40 {
        patches.push(bounds(first_frame));
        first_frame += PATCH_HOP;
    }
    if patches.is_empty() {
        return Err(format!("{file}: too short"));
    }
    let features = patches
        .iter()
        .map(|&patch| frontend.features(&pcm, 0, patch))
        .collect::<Result<Vec<_>, _>>()?;
    for patch in &features {
        model.logits(patch)?;
    }
    // Back to back: the network alone, then the features and the network.
    let (mut network, mut whole) = (Vec::new(), Vec::new());
    let before = cpu()?;
    for at in 0..300 {
        let started = Instant::now();
        std::hint::black_box(model.logits(&features[at % features.len()])?);
        network.push(started.elapsed());
    }
    let network_cpu = (cpu()? - before) / 300;
    for at in 0..300 {
        let started = Instant::now();
        let patch = frontend.features(&pcm, 0, patches[at % patches.len()])?;
        std::hint::black_box(model.logits(&patch)?);
        whole.push(started.elapsed());
    }
    // As the ears run it: one patch every half second, the CPU idle between.
    let mut paced = Vec::new();
    for at in 0..30 {
        std::thread::sleep(Duration::from_millis(500));
        let started = Instant::now();
        std::hint::black_box(model.logits(&features[at % features.len()])?);
        paced.push(started.elapsed());
    }
    let half = |times: &mut Vec<Duration>| {
        times.sort_unstable();
        times[times.len() / 2].as_secs_f64() * 1e3
    };
    println!(
        "load {:.0} ms; network p50 {:.3} ms (CPU {:.3} ms a run); features + network p50 {:.3} ms; \
         one every 500 ms p50 {:.3} ms",
        load.as_secs_f64() * 1e3,
        half(&mut network),
        network_cpu.as_secs_f64() * 1e3,
        half(&mut whole),
        half(&mut paced),
    );
    Ok(())
}

fn read(path: &str) -> Result<Vec<f32>, String> {
    let mut reader = hound::WavReader::open(path).map_err(|error| format!("{path}: {error}"))?;
    let spec = reader.spec();
    if spec.sample_rate as usize != RATE || spec.channels != 1 || spec.bits_per_sample != 16 {
        return Err(format!("{path}: not 16 kHz mono 16-bit"));
    }
    reader
        .samples::<i16>()
        .map(|sample| {
            sample
                .map(|x| f32::from(x) / 32768.0)
                .map_err(|error| format!("{path}: {error}"))
        })
        .collect()
}
