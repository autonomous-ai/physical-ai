//! The pair over files of sound, as `pai-name` runs it, each answer waited for:
//! `pair_check FOLDER RUNTIME FILE...` (WAV, 16 kHz, one channel, 16 bits). A line for each answer:
//! file, seconds, word, first, second, score, verdict; and how long both models took, on standard error. One second of silence is put before each
//! file and two behind it.
use pai_name::{
    engine,
    pair::{Judge, Pair},
};
use std::{path::Path, time::Instant};

fn main() -> Result<(), String> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    // To time it on another number of threads: PAIR_THREADS=1.
    let threads = std::env::var("PAIR_THREADS").ok();
    let threads = threads.and_then(|threads| threads.parse().ok());
    let threads = threads.unwrap_or(engine::THREADS);
    let [folder, runtime, files @ ..] = given.as_slice() else {
        return Err("usage: pair_check FOLDER RUNTIME FILE...".into());
    };
    let (mut first, second, limits) = engine::load(Path::new(folder), Path::new(runtime), threads)
        .map_err(|why| why.to_string())?;
    let mut pair = Pair::new(&first, &limits, Judge::start(second)?, true)?;
    let (mut small, mut larger) = (Vec::new(), Vec::new());
    for file in files {
        let bytes = std::fs::read(file).map_err(|why| format!("{file}: {why}"))?;
        // The sound of a WAV file: what its "data" part holds.
        let data = bytes.windows(4).position(|name| name == b"data");
        let data = data.map(|at| at + 8).ok_or(format!("{file}: no WAV"))?;
        let mut sound = vec![0i16; 16_000];
        let pairs = bytes.get(data..).unwrap_or_default().chunks_exact(2);
        sound.extend(pairs.map(|pair| i16::from_le_bytes([pair[0], pair[1]])));
        sound.extend([0; 32_000]);
        pair.forget(&first)?;
        for block in sound.chunks(320) {
            let began = Instant::now();
            let judged = pair.hear(&mut first, block)?;
            // A block that made a step whole, with no question in it.
            if judged.is_empty() && began.elapsed().as_micros() > 500 {
                small.push(began.elapsed());
            }
            larger.extend(judged.first().map(|heard| heard.took));
            for heard in judged {
                println!(
                    "{file}\t{:.2}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:?}",
                    heard.at as f64 * 0.08,
                    heard.word,
                    heard.first,
                    heard.second,
                    heard.score,
                    heard.verdict
                );
            }
        }
    }
    for (what, times) in [("small", &mut small), ("larger", &mut larger)] {
        times.sort();
        let at = |part: usize| {
            times
                .get(times.len() * part / 1_000)
                .map(|time| time.as_secs_f64() * 1e3)
        };
        eprintln!(
            "{what}: {} times, ms: middle {:.1?}, 99 of 100 under {:.1?}, longest {:.1?}",
            times.len(),
            at(500),
            at(990),
            times.last().map(|time| time.as_secs_f64() * 1e3)
        );
    }
    Ok(())
}
