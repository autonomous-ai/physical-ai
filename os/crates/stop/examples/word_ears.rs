//! COUNT ONLY, never to be joined. How far a word said over the lamp lies under its voice, and what `pai-stop`'s own ear makes
//! of it in each sound the lamp has or could have. Numbers only come out: no sound, no words.
//!
//!     cargo run --release -p pai-stop --example word_ears -- MODELS FOLDER...
//!
//! MODELS: `pai-stop`'s `--models` (melspectrogram.onnx, embedding_model.onnx).
//! Each FOLDER is one recording: `mic.raw` (the microphone before anything was taken out, 16 kHz S16LE mono), `played.raw`
//! (what the speaker was given beside it, 24 kHz S16LE mono, from the same moment), `words.tsv` (a line per word:
//! name, TAB, from, TAB, to, in seconds from the recording's start) and, where there is one, `clean.raw` (the person
//! alone, 16 kHz). The first word at least 8 s in: the canceller has to learn the room first.
//!
//! A line per word: folder, name, the lamp before it and the microphone during it (dB), the person against the lamp (dB;
//! from `clean.raw` where given, else from those two, "-" where the word adds nothing), and the ear's score for each sound.
//! Then, over all: how many words each sound has at 0.7 (the ear's bar over its voice) and at 0.524 (the second look's).
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES, Reference};
use pai_name::{
    hear::Hearer,
    quiet::{LEAD, Quiet},
};
use pai_stop::{MODEL, STEP_MS, again, behind};
use std::path::Path;

const SOUNDS: [&str; 6] = ["clean", "mic", "linear", "audio", "over_voice", "behind"];
const RATE: usize = 16_000;

fn samples(path: &Path) -> Vec<i16> {
    let bytes = std::fs::read(path).unwrap_or_default();
    let pairs = bytes.chunks_exact(2);
    pairs.map(|b| i16::from_le_bytes([b[0], b[1]])).collect()
}

/// `sound` from `end - len` to `end`, with silence where it has none.
fn cut(sound: &[i16], end: usize, len: usize) -> Vec<i16> {
    let from = end as isize - len as isize;
    let at = |n: isize| usize::try_from(n).ok().and_then(|n| sound.get(n));
    (from..end as isize)
        .map(|n| at(n).copied().unwrap_or(0))
        .collect()
}

fn power(sound: &[i16]) -> f64 {
    let sum: f64 = sound.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    sum / sound.len().max(1) as f64
}

fn db(power: f64) -> f64 {
    10.0 * power.max(1.0).log10()
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let models = args.next().unwrap_or_default();
    let hearer = Hearer::load_stop(Path::new(&models), MODEL)
        .and_then(|hearer| hearer.with_step_ms(STEP_MS))
        .and_then(|hearer| hearer.with_lead(LEAD))?;
    let mut hearer = Quiet::new(hearer);
    println!(
        "folder\tword\tlamp_db\tmic_db\tperson_db\t{}",
        SOUNDS.join("\t")
    );
    let mut had = [[0_usize; 3]; 6];
    for folder in args {
        let path = Path::new(&folder);
        let (mic, played) = (
            samples(&path.join("mic.raw")),
            samples(&path.join("played.raw")),
        );
        let clean = samples(&path.join("clean.raw"));
        let mut echo = EchoProcessor::with_reference(false, Reference::Steady)
            .with_over_voice()
            .with_linear_output();
        let (mut linear, mut audio, mut over) = (Vec::new(), Vec::new(), Vec::new());
        for (heard, render) in mic
            .chunks_exact(CAPTURE_SAMPLES)
            .zip(played.chunks_exact(RENDER_SAMPLES))
        {
            let bad = |error| format!("{folder}: {error}");
            echo.render(render.try_into().map_err(|_| "a block")?)
                .map_err(bad)?;
            let left = echo
                .capture(heard.try_into().map_err(|_| "a block")?, 0)
                .map_err(bad)?;
            audio.extend_from_slice(&left);
            over.extend(echo.over_voice().copied().unwrap_or(left));
            linear.extend(echo.linear().copied().unwrap_or([0; CAPTURE_SAMPLES]));
        }
        let words = std::fs::read_to_string(path.join("words.tsv")).map_err(|e| e.to_string())?;
        for row in words.lines().filter(|row| !row.is_empty()) {
            let mut fields = row.split('\t');
            let name = fields.next().unwrap_or_default();
            let mut second = || {
                let field = fields.next().and_then(|f| f.trim().parse::<f64>().ok());
                field
                    .map(|s| (s * RATE as f64) as usize)
                    .ok_or("words.tsv: name, from, to")
            };
            let (from, to) = (second()?, second()?);
            let before = cut(&mic, from, RATE);
            let during = cut(&mic, to, to - from);
            let (lamp, both) = (power(&before), power(&during));
            let person = if clean.is_empty() {
                (both > lamp).then(|| db(both - lamp) - db(lamp))
            } else {
                let alone = cut(&clean, to, to - from);
                let rest: Vec<i16> = during
                    .iter()
                    .zip(&alone)
                    .map(|(m, p)| m.saturating_sub(*p))
                    .collect();
                Some(db(power(&alone)) - db(power(&rest)))
            };
            // A score stays up for a while behind its word: the most of three ends.
            let mut most = [None::<f32>; 6];
            for behind_ms in [300, 600, 900] {
                let end = to + behind_ms * RATE / 1_000;
                let four = |sound: &[i16]| cut(sound, end, behind::SAMPLES);
                let without = behind::clean(
                    &four(&mic),
                    &cut(&played, end / 2 * 3, behind::SAMPLES / 2 * 3),
                );
                let sounds = [
                    (!clean.is_empty()).then(|| four(&clean)),
                    Some(four(&mic)),
                    Some(four(&linear)),
                    Some(four(&audio)),
                    Some(four(&over)),
                    Some(without),
                ];
                for (most, sound) in most.iter_mut().zip(sounds) {
                    let Some(sound) = sound else { continue };
                    let score = again::look(&mut hearer, &sound)?;
                    *most = Some(most.map_or(score, |most| most.max(score)));
                }
            }
            for (had, score) in had.iter_mut().zip(most) {
                let Some(score) = score else { continue };
                had[0] += usize::from(score >= 0.7);
                had[1] += usize::from(score >= 0.524);
                had[2] += 1;
            }
            let person = person.map_or("-".to_owned(), |db| format!("{db:.0}"));
            let scores = most.map(|score| score.map_or("-".to_owned(), |s| format!("{s:.3}")));
            println!(
                "{folder}\t{name}\t{:.0}\t{:.0}\t{person}\t{}",
                db(lamp),
                db(both),
                scores.join("\t")
            );
        }
    }
    println!("sound\tat_0.7\tat_0.524\tof");
    for (sound, had) in SOUNDS.iter().zip(had) {
        println!("{sound}\t{}\t{}\t{}", had[0], had[1], had[2]);
    }
    Ok(())
}
