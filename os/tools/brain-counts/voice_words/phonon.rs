// Standalone evaluation harness, compiled with the lamp's unchanged engine.rs.
mod engine;
use engine::{Phonon, Speaker};
use std::{io::Write, path::Path, time::Instant};

fn main() {
    let folder = std::env::args_os()
        .nth(1)
        .expect("path to the verified q8 model");
    let out = std::env::args_os().nth(2).expect("output folder");
    let model = Phonon::load(Path::new(&folder), 1).unwrap();
    assert!(model.voices().iter().any(|n| n == "Freya"));
    for row in std::io::stdin().lines() {
        let line = row.unwrap();
        let mut fields = line.split('\t');
        let id = fields.next().unwrap();
        assert!(id.len() == 2 && id.bytes().all(|b| b.is_ascii_digit()));
        let text = fields.nth(1).unwrap();
        let file = Path::new(&out).join(format!("{id}.pcm"));
        if file.exists() {
            continue;
        }
        let mut audio = Vec::new();
        let mut first = None;
        let start = Instant::now();
        model
            .speak(text, "Freya", &mut |samples| {
                first.get_or_insert(start.elapsed().as_millis());
                for &x in samples {
                    audio.extend_from_slice(&((x.clamp(-1.0, 1.0) * 32767.) as i16).to_le_bytes());
                }
                true
            })
            .unwrap();
        let elapsed = start.elapsed().as_millis();
        let mut stream = std::fs::File::create_new(file).unwrap();
        stream.write_all(&audio).unwrap();
        println!(
            "{}\t{}\t{}\t{}",
            id,
            first.unwrap(),
            elapsed,
            audio.len() / 2
        );
    }
}
