//! Which of the stop words the model takes in a recording count, by what `mic2/audio`'s `own` says of the sound.
//!
//! ```text
//! whose MODELS_DIR SOUND.wav OWN.tsv [BAR]
//! ```
//!
//! OWN.tsv is what `pai-sound`'s example `own` prints of the same recording, 20 ms to a line. A line for each word at the
//! BAR, the one over the lamp's own voice without it: when, the score, and whether it counts with the lamp's own sound being nobody speaking.
use pai_name::{
    hear::Hearer,
    quiet::{LEAD, Quiet},
};
use pai_stop::{LEAST_OVER_ITS_VOICE, MODEL, Once, STEP_MS, speech::Speech};
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&args[1]).expect("the sound");
    let samples: Vec<i16> = bytes[44..]
        .chunks_exact(2)
        .map(|two| i16::from_le_bytes([two[0], two[1]]))
        .collect();
    let own = std::fs::read_to_string(&args[2]).expect("what own said");
    let own = own
        .lines()
        .map(|line| line.split('\t').next().unwrap_or(""));
    let hearer = Hearer::load_stop(Path::new(&args[0]), MODEL)
        .and_then(|hearer| hearer.with_step_ms(STEP_MS))
        .and_then(|hearer| hearer.with_lead(LEAD));
    let mut hearer = Quiet::new(hearer.expect("the models"));
    let mut readings = [(); 2].map(|()| Speech::new());
    let mut words = Once::default();
    let bar = args
        .get(3)
        .map_or(LEAST_OVER_ITS_VOICE, |bar| bar.parse().expect("a bar"));
    let began = Instant::now();
    for (at, (block, own)) in samples.chunks_exact(320).zip(own).enumerate() {
        let now = began + Duration::from_millis(20 * at as u64);
        let told = [
            None,
            match own {
                "yes" => Some(true),
                "no" => Some(false),
                _ => None,
            },
        ];
        for (speech, own) in readings.iter_mut().zip(told) {
            speech.hear(block, own);
        }
        for score in hearer.hear(block).expect("heard").scores {
            let spoke = readings.each_ref().map(Speech::spoke);
            let with_speech = if spoke[0] { score.name } else { 0.0 };
            if words.score(with_speech, bar, now) {
                let at_s = (at + 1) as f64 * 0.02;
                println!("{at_s:.2}\t{:.3}\t{}", score.name, spoke[1]);
            }
        }
    }
}
