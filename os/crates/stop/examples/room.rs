//! Offline: how often the stop model takes a room's sound for a stop word.
//!
//!     cargo run --release -p pai-stop --example room -- MODELS_DIR ROOM.wav [FROM_S TO_S [times|scores]]
//!
//! The sound (16 kHz, one channel, 16 bits, from the lamp's microphone) goes
//! through the program's own listener, 20 ms at a time, at its own step. It
//! prints the minutes heard and how many words each bar would have taken, by
//! the model alone and, as the program does, with speech beside them: no
//! word and no sound. With `times`, also how far into the file each one at the
//! program's own bar was, to listen to it there. With `scores`, instead, one
//! line for each half second: how loud it was (dBFS) and the model's best score
//! in it. With `model=FILE` anywhere, that stop model in place of the one built
//! in, to set two side by side on the same sound.
use pai_name::{
    hear::Hearer,
    quiet::{LEAD, Quiet},
};
use pai_stop::{LEAST, MODEL, Once, STEP_MS, speech::Speech};
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// Blocks of 20 ms.
const HALF_SECOND: usize = 25;
const BARS: [f32; 6] = [0.5, 0.7, 0.8, 0.9, 0.95, 0.98];

fn main() {
    let (given, args): (Vec<String>, Vec<String>) = std::env::args()
        .skip(1)
        .partition(|arg| arg.starts_with("model="));
    let shows = |what: &str| args.get(4).is_some_and(|arg| arg == what);
    let bytes = std::fs::read(&args[1]).expect("the sound");
    let second = |at: usize| args.get(at).map(|s| s.parse::<usize>().expect("seconds"));
    let samples: Vec<i16> = bytes[44..]
        .chunks_exact(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    let from = second(2).unwrap_or(0) * 16_000;
    let to = second(3).map_or(samples.len(), |s| (s * 16_000).min(samples.len()));
    let models = Path::new(&args[0]);
    let hearer = match given.first().and_then(|arg| arg.strip_prefix("model=")) {
        Some(file) => Hearer::load_with_name(models, Some(Path::new(file))),
        None => Hearer::load_stop(models, MODEL),
    };
    let hearer = hearer
        .and_then(|hearer| hearer.with_step_ms(STEP_MS))
        .and_then(|hearer| hearer.with_lead(LEAD))
        .expect("the models");
    let mut hearer = Quiet::new(hearer);
    let bars = || BARS.map(|bar| (bar, Once::default(), 0u32));
    let (mut alone, mut taken) = (bars(), bars());
    let mut speech = Speech::new();
    let began = Instant::now();
    let (mut best, mut power) = (0f32, 0f64);
    for (count_of, block) in samples[from..to].chunks(320).enumerate() {
        let at = began + Duration::from_millis(20 * count_of as u64);
        speech.hear(block, true);
        power += block.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>();
        for score in hearer.hear(block).expect("heard").scores {
            best = best.max(score.name);
            for (bar, once, count) in &mut alone {
                *count += u32::from(once.score(score.name, *bar, at));
            }
            let with_speech = if speech.spoke() { score.name } else { 0.0 };
            for (bar, once, count) in &mut taken {
                let took = once.score(with_speech, *bar, at);
                *count += u32::from(took);
                if took && *bar == LEAST && shows("times") {
                    let at_s = (from + (count_of + 1) * 320) as f64 / 16_000.0;
                    println!("heard_at_s={at_s:.2} score={:.3}", score.name);
                }
            }
        }
        if (count_of + 1) % HALF_SECOND == 0 {
            if shows("scores") {
                let at_s = from as f64 / 16_000.0 + (count_of + 1) as f64 * 0.02;
                let level = 10.0 * (power / 8_000.0 / 32_768f64.powi(2) + 1e-12).log10();
                println!("to_s={at_s:.1} dbfs={level:.0} best={best:.3}");
            }
            (best, power) = (0.0, 0.0);
        }
    }
    if shows("scores") {
        return;
    }
    print!("minutes={:.1}", (to - from) as f64 / 16_000.0 / 60.0);
    for ((bar, _, alone), (_, _, count)) in alone.iter().zip(&taken) {
        print!(" at_{bar}={count}/{alone}");
    }
    println!();
}
