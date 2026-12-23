//! Offline: how often the stop model takes a room's sound for a stop word.
//!
//!     cargo run --release -p pai-stop --example room -- MODELS_DIR ROOM.wav [FROM_S TO_S [times]]
//!
//! The sound (16 kHz, one channel, 16 bits, from the lamp's microphone) goes
//! through the program's own listener, 20 ms at a time, at its own step. It
//! prints the minutes heard and how many words each bar would have taken, by
//! the model alone and, as the program does, with speech beside them: no
//! word and no sound. With `times`, also how far into the file each one at the
//! program's own bar was, to listen to it there.
use pai_name::{
    hear::Hearer,
    quiet::{LEAD, Quiet},
};
use pai_stop::{LEAST, MODEL, Once, STEP_MS, speech::Speech};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const BARS: [f32; 6] = [0.5, 0.7, 0.8, 0.9, 0.95, 0.98];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&args[1]).expect("the sound");
    let second = |at: usize| args.get(at).map(|s| s.parse::<usize>().expect("seconds"));
    let samples: Vec<i16> = bytes[44..]
        .chunks_exact(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    let from = second(2).unwrap_or(0) * 16_000;
    let to = second(3).map_or(samples.len(), |s| (s * 16_000).min(samples.len()));
    let hearer = Hearer::load_stop(Path::new(&args[0]), MODEL)
        .and_then(|hearer| hearer.with_step_ms(STEP_MS))
        .and_then(|hearer| hearer.with_lead(LEAD))
        .expect("the models");
    let mut hearer = Quiet::new(hearer);
    let bars = || BARS.map(|bar| (Once::new(bar), 0u32));
    let (mut alone, mut taken) = (bars(), bars());
    let mut speech = Speech::new();
    let began = Instant::now();
    for (count_of, block) in samples[from..to].chunks(320).enumerate() {
        let at = began + Duration::from_millis(20 * count_of as u64);
        speech.hear(block);
        for score in hearer.hear(block).expect("heard").scores {
            for (once, count) in &mut alone {
                *count += u32::from(once.score(score.name, at));
            }
            let with_speech = if speech.spoke() { score.name } else { 0.0 };
            for (bar, (once, count)) in BARS.iter().zip(&mut taken) {
                let took = once.score(with_speech, at);
                *count += u32::from(took);
                if took && *bar == LEAST && args.len() > 4 {
                    let at_s = (from + (count_of + 1) * 320) as f64 / 16_000.0;
                    println!("heard_at_s={at_s:.2} score={:.3}", score.name);
                }
            }
        }
    }
    print!("minutes={:.1}", (to - from) as f64 / 16_000.0 / 60.0);
    for ((bar, (_, alone)), (_, count)) in BARS.iter().zip(&alone).zip(&taken) {
        print!(" at_{bar}={count}/{alone}");
    }
    println!();
}
