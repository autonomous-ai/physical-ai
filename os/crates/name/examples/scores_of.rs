//! `scores_of MODELS_DIR FILE...`: the name's score at each 80 ms of a recording (16 kHz, one channel, S16LE, raw), as
//! `pai-name --step-ms 10` works it out: `SECONDS<TAB>SCORE`, into `FILE.scores`.
use pai_name::{
    hear::Hearer,
    quiet::{self, Quiet},
};
use std::{fmt::Write as _, io, path::Path};

fn main() -> io::Result<()> {
    let mut arguments = std::env::args().skip(1);
    let models = arguments
        .next()
        .ok_or_else(|| io::Error::other("scores_of MODELS_DIR FILE..."))?;
    let models = Hearer::load_with_name(Path::new(&models), None)
        .and_then(|models| models.with_step_ms(10))
        .and_then(|models| models.with_lead(quiet::LEAD))
        .map_err(io::Error::other)?;
    let mut hearer = Quiet::new(models);
    for file in arguments {
        hearer.forget();
        let bytes = std::fs::read(&file)?;
        let sound: Vec<i16> = bytes
            .chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let mut told = String::new();
        for block in sound.chunks(320) {
            let heard = hearer.hear(block).map_err(io::Error::other)?;
            let newest = hearer.steps() as u64;
            let first = newest + 1 - heard.scores.len() as u64;
            for (step, score) in (first..).zip(heard.scores) {
                let _ = writeln!(told, "{:.2}\t{:.4}", step as f64 * 0.08, score.name);
            }
        }
        std::fs::write(format!("{file}.scores"), told)?;
    }
    Ok(())
}
