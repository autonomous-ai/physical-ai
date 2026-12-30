//! What `stop/looked` would say of recorded hints, and how long a look takes here:
//! `looks_again MODELS FOLDER...`, where each FOLDER has the four seconds up to a hint as `heard.pcm` (microphone 2 before
//! anything was taken out, 16 kHz), `played.pcm` (what the speaker was given over the same time, 24 kHz) and `over.pcm` (the same
//! piece of `mic2/over_voice`), 16 bits each. A line for each: the folder, both looks, both together, milliseconds.
use pai_name::{
    hear::Hearer,
    quiet::{LEAD, Quiet},
};
use pai_stop::{
    MODEL, STEP_MS,
    again::{self, Hint},
};
use std::{path::Path, time::Instant};

fn samples(path: &Path) -> std::io::Result<Vec<i16>> {
    let bytes = std::fs::read(path)?;
    let pairs = bytes.chunks_exact(2);
    Ok(pairs.map(|b| i16::from_le_bytes([b[0], b[1]])).collect())
}

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let models = args.next().unwrap_or_default();
    let hearer = Hearer::load_stop(Path::new(&models), MODEL)
        .and_then(|hearer| hearer.with_step_ms(STEP_MS))
        .and_then(|hearer| hearer.with_lead(LEAD))
        .map_err(std::io::Error::other)?;
    let mut hearer = Quiet::new(hearer);
    for folder in args {
        let file = |name: &str| samples(&Path::new(&folder).join(name));
        let hint = Hint {
            word_us: 1,
            until_us: 1,
            sound: file("over.pcm")?,
        };
        let (heard, played) = (file("heard.pcm")?, file("played.pcm")?);
        let began = Instant::now();
        let looked =
            again::both(&mut hearer, &hint, &heard, &played).map_err(std::io::Error::other)?;
        let (sure, ms) = (looked.sure(), began.elapsed().as_millis());
        println!(
            "{folder}\t{:.4}\t{:.4}\t{sure:.3}\t{ms}",
            looked.heard, looked.alone
        );
    }
    Ok(())
}
