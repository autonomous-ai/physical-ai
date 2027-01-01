//! COUNT ONLY, never to be joined. How many dB of the lamp's own voice each sound has taken off, where the lamp is
//! alone. Numbers only come out: no sound, no words.
//!
//!     cargo run --release -p pai-stop --example taken_off -- FOLDER...
//!
//! Each FOLDER is one recording, as `word_ears` reads it: `mic.raw` (16 kHz S16LE mono, before anything was taken out),
//! `played.raw` (24 kHz, same start), `words.tsv` (name, TAB, from, TAB, to, in seconds; may be empty).
//!
//! Counted: pieces of 20 ms in which the speaker was given a sound, at least 8 s in, and no word within 2 s before or 3 s
//! behind. For each, the microphone's level less the level of what is left:
//!   - `canceller`: `mic2/over_voice`, what `pai-stop` listens to;
//!   - `cleaning_middle`: `behind`'s cleaning, from 1 s to 3 s of a 4 s piece, with sound on both sides;
//!   - `cleaning_end`: its last 0.5 s, where a word lies that is looked at as it ends.
//!
//! A line per folder and one for all of them: the middle value of the pieces, the tenth and the ninetieth of 100, the
//! whole energy's dB, and how many pieces. A quiet room's noise counts as left over, so a low number may be the room's.
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES, Reference};
use pai_stop::behind;
use std::path::Path;

const RATE: usize = 16_000;
const ON: usize = RATE / 50;
const WHAT: [&str; 3] = ["canceller", "cleaning_middle", "cleaning_end"];

fn samples(path: &Path) -> Vec<i16> {
    let bytes = std::fs::read(path).unwrap_or_default();
    let pairs = bytes.chunks_exact(2);
    pairs.map(|b| i16::from_le_bytes([b[0], b[1]])).collect()
}

fn power(sound: &[i16]) -> f64 {
    let sum: f64 = sound.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    sum / sound.len().max(1) as f64
}

/// Of each piece: the power before and after.
#[derive(Default)]
struct Pieces(Vec<(f64, f64)>);

impl Pieces {
    fn line(&self, folder: &str, what: &str) {
        let mut db: Vec<f64> = (self.0.iter())
            .map(|(before, after)| 10.0 * (before.max(1.0) / after.max(1.0)).log10())
            .collect();
        db.sort_by(f64::total_cmp);
        let at = |tenths: usize| db.get(db.len().saturating_sub(1) * tenths / 10).copied();
        let (before, after) = (self.0.iter()).fold((0.0, 0.0), |(a, b), p| (a + p.0, b + p.1));
        let whole = 10.0 * (f64::max(before, 1.0) / f64::max(after, 1.0)).log10();
        let (Some(middle), Some(low), Some(high)) = (at(5), at(1), at(9)) else {
            println!("{folder}\t{what}\t-\t-\t-\t-\t0");
            return;
        };
        println!(
            "{folder}\t{what}\t{middle:.1}\t{low:.1}\t{high:.1}\t{whole:.1}\t{}",
            db.len()
        );
    }
}

fn main() -> Result<(), String> {
    let mut all: [Pieces; 3] = Default::default();
    println!("folder\twhat\tmiddle_db\ttenth_db\tninetieth_db\tenergy_db\tpieces");
    for folder in std::env::args().skip(1) {
        let path = Path::new(&folder);
        let (mic, played) = (
            samples(&path.join("mic.raw")),
            samples(&path.join("played.raw")),
        );
        let words = std::fs::read_to_string(path.join("words.tsv")).map_err(|e| e.to_string())?;
        let mut near = Vec::new();
        for row in words.lines().filter(|row| !row.is_empty()) {
            let mut fields = row.split('\t').skip(1);
            let mut second = || {
                let field = fields.next().and_then(|f| f.trim().parse::<f64>().ok());
                field
                    .map(|s| (s * RATE as f64) as usize)
                    .ok_or("words.tsv: name, from, to")
            };
            let (from, to) = (second()?, second()?);
            near.push((from.saturating_sub(2 * RATE), to + 3 * RATE));
        }
        let counts = |at: usize| {
            let given =
                (at * 3 / 2..(at + ON) * 3 / 2).any(|n| played.get(n).is_some_and(|s| *s != 0));
            at >= 8 * RATE && given && !near.iter().any(|(from, to)| at + ON > *from && at < *to)
        };

        let mut echo = EchoProcessor::with_reference(false, Reference::Steady).with_over_voice();
        let mut over = Vec::new();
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
            over.extend(echo.over_voice().copied().unwrap_or(left));
        }

        let mut here: [Pieces; 3] = Default::default();
        for at in (0..over.len().saturating_sub(ON - 1)).step_by(ON) {
            if counts(at) {
                let pair = (power(&mic[at..at + ON]), power(&over[at..at + ON]));
                here[0].0.push(pair);
            }
        }
        // 4 s pieces, 2 s apart: their middles lie end to end.
        for from in (0..mic.len().saturating_sub(behind::SAMPLES - 1)).step_by(2 * RATE) {
            let to = from + behind::SAMPLES;
            let end = to * 3 / 2;
            if end > played.len() || !(from..to).step_by(ON).any(counts) {
                continue;
            }
            let left = behind::clean(&mic[from..to], &played[from * 3 / 2..end]);
            let spans = [
                (1, RATE..3 * RATE),
                (2, behind::SAMPLES - RATE / 2..behind::SAMPLES),
            ];
            for (which, span) in spans {
                for at in span.step_by(ON) {
                    if counts(from + at) {
                        let pair = (
                            power(&mic[from + at..from + at + ON]),
                            power(&left[at..at + ON]),
                        );
                        here[which].0.push(pair);
                    }
                }
            }
        }
        for ((what, pieces), all) in WHAT.iter().zip(here).zip(&mut all) {
            pieces.line(&folder, what);
            all.0.extend(pieces.0);
        }
    }
    for (what, pieces) in WHAT.iter().zip(all) {
        pieces.line("all", what);
    }
    Ok(())
}
