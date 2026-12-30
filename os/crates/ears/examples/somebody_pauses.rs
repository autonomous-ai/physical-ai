//! Off the lamp: "is somebody speaking" at every pause of a line, hearing the line whole each time
//! beside hearing only what is new ([`Lately`]).
//!
//!   cargo run --release -p pai-ears --example somebody_pauses -- MODEL.onnx FILE.raw...
//!
//! Each FILE is 16 kHz, one channel, 16 bits, raw; FILE with `.pauses` for its ending holds the
//! sample each pause is asked at, one a row. A verdict flips when the two answers fall on two sides
//! of 50 of 100 (`pai-mind`'s "nobody spoke is likelier").
use pai_ears::{
    classes::{Frontend, Model},
    somebody::{Lately, surest},
};
use std::{path::Path, time::Instant};

fn main() -> Result<(), String> {
    let mut arguments = std::env::args().skip(1);
    let model = arguments
        .next()
        .ok_or("usage: somebody_pauses MODEL FILE...")?;
    let model = Model::load(Path::new(&model))?;
    let frontend = Frontend::new();
    let (mut asks, mut unequal, mut told_unequal, mut flips, mut most) = (0, 0, 0, 0, 0.0_f32);
    let (mut whole_patches, mut new_patches, mut whole_ms, mut new_ms) = (0, 0, 0.0, 0.0);
    let mut waits: Vec<(f64, f64)> = Vec::new();
    // Which file and pause each of those was.
    let mut asked: Vec<(String, usize)> = Vec::new();
    println!(
        "file\tpauses\twhole_patches\tnew_patches\twhole_ms\tnew_ms\tlargest_difference\tflips"
    );
    for file in arguments {
        let bytes = std::fs::read(&file).map_err(|error| format!("{file}: {error}"))?;
        let sound: Vec<i16> = bytes
            .chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let pauses = std::fs::read_to_string(Path::new(&file).with_extension("pauses"))
            .map_err(|error| format!("{file}: {error}"))?;
        let mut lately = Lately::default();
        let mut line = (0, 0, 0, 0.0, 0.0, 0.0_f32, 0);
        for at in pauses.lines() {
            let at: usize = at.parse().map_err(|error| format!("{file}: {error}"))?;
            let heard = &sound[..at.min(sound.len())];
            let began = Instant::now();
            let whole = surest(&frontend, heard, |features| {
                line.1 += 1;
                model.somebody(features)
            })?;
            let whole_took = began.elapsed().as_secs_f64() * 1e3;
            line.3 += whole_took;
            let began = Instant::now();
            let new = lately.surest(&frontend, heard, |features| {
                line.2 += 1;
                model.somebody(features)
            })?;
            let new_took = began.elapsed().as_secs_f64() * 1e3;
            line.4 += new_took;
            // What the person waits on is one ask, at the pause where they stopped.
            waits.push((whole_took, new_took));
            asked.push((file.clone(), line.0 as usize));
            line.0 += 1;
            line.5 = line.5.max((whole - new).abs());
            unequal += u32::from(whole.to_bits() != new.to_bits());
            told_unequal += u32::from((whole * 100.0).round() != (new * 100.0).round());
            line.6 += u32::from(((whole * 100.0).round() < 50.0) != ((new * 100.0).round() < 50.0));
        }
        let (pauses, whole, new, ms, new_time, difference, flipped) = line;
        let name = Path::new(&file)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        println!(
            "{name}\t{pauses}\t{whole}\t{new}\t{ms:.0}\t{new_time:.0}\t{difference:.6}\t{flipped}"
        );
        (asks, flips, most) = (asks + pauses, flips + flipped, most.max(difference));
        (whole_patches, new_patches) = (whole_patches + whole, new_patches + new);
        (whole_ms, new_ms) = (whole_ms + ms, new_ms + new_time);
    }
    println!(
        "all: {asks} pauses; scores not equal to the bit {unequal}, not equal in hundredths {told_unequal}, verdicts flipped {flips}, largest difference {most:.6}; patches {whole_patches} whole, {new_patches} new; {whole_ms:.0} ms whole, {new_ms:.0} ms new"
    );
    let slower = waits
        .iter()
        .map(|(whole, new)| new - whole)
        .fold(f64::MIN, f64::max);
    let sorted = |pick: fn(&(f64, f64)) -> f64| {
        let mut all: Vec<f64> = waits.iter().map(pick).collect();
        all.sort_by(f64::total_cmp);
        format!(
            "p50 {:.1} p90 {:.1} most {:.1} ms",
            all[all.len() / 2],
            all[all.len() * 9 / 10],
            all[all.len() - 1]
        )
    };
    println!("one ask, whole: {}", sorted(|ask| ask.0));
    println!("one ask, new: {}", sorted(|ask| ask.1));
    println!("the most one ask is slower than hearing the line whole: {slower:.1} ms");
    for over in [5.0, 20.0, 100.0] {
        let many = waits
            .iter()
            .filter(|(whole, new)| new - whole > over)
            .count();
        println!(
            "asks slower by more than {over} ms: {many} of {}",
            waits.len()
        );
    }
    // The ask slowest beside the whole, and the longest ask of each way, each heard ten times over.
    let most = |by: fn(&(f64, f64)) -> f64| {
        (0..waits.len())
            .max_by(|&a, &b| by(&waits[a]).total_cmp(&by(&waits[b])))
            .unwrap_or(0)
    };
    for (what, at) in [
        ("slowest beside the whole", most(|ask| ask.1 - ask.0)),
        ("longest, new", most(|ask| ask.1)),
        ("longest, whole", most(|ask| ask.0)),
    ] {
        let (file, pause) = &asked[at];
        println!(
            "{what}: {file} pause {}, whole {:.1} ms, new {:.1} ms",
            pause + 1,
            waits[at].0,
            waits[at].1
        );
        let bytes = std::fs::read(file).map_err(|error| format!("{file}: {error}"))?;
        let sound: Vec<i16> = bytes
            .chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let pauses: Vec<usize> = std::fs::read_to_string(Path::new(file).with_extension("pauses"))
            .map_err(|error| format!("{file}: {error}"))?
            .lines()
            .filter_map(|at| at.parse().ok())
            .collect();
        for again in 1..=10 {
            let mut lately = Lately::default();
            for &end in pauses.iter().take(*pause) {
                lately.surest(&frontend, &sound[..end.min(sound.len())], |features| {
                    model.somebody(features)
                })?;
            }
            let heard = &sound[..pauses[*pause].min(sound.len())];
            let began = Instant::now();
            surest(&frontend, heard, |features| model.somebody(features))?;
            let whole = began.elapsed().as_secs_f64() * 1e3;
            let began = Instant::now();
            lately.surest(&frontend, heard, |features| model.somebody(features))?;
            println!(
                "  again {again}: whole {whole:.1} ms, new {:.1} ms",
                began.elapsed().as_secs_f64() * 1e3
            );
        }
    }
    Ok(())
}
