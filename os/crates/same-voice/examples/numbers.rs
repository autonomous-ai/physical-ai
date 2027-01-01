//! `numbers MODEL.onnx LIST.tsv`: the numbers `voices/whose` would give, with no bus. Each row of LIST is `id<TAB>us<TAB>path`, 16 kHz
//! mono 16-bit WAV, in the order they were heard; with a fourth column, an id before it, it is held against that one as `against` is
//! (contract 0.618), and `id<TAB>LIKENESS<TAB>same` comes out first, `-` where it can't be told; `forget` alone in a row lets go of all voices, as a mute does. One row for each
//! comes out, `id<TAB>number<TAB>sure`, `-` for none. As `serve` in `whose.rs` has it. Local files only.
use pai_msgs::WhoseVoice;
use pai_same_voice::{RATE, Voice, lately::Lately, read_wav};
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [model, list] = args.as_slice() else {
        return Err("usage: numbers MODEL.onnx LIST.tsv".into());
    };
    let voice = Voice::load(Path::new(model))?;
    let mut lately = Lately::default();
    let rows = std::fs::read_to_string(list).map_err(|error| error.to_string())?;
    for row in rows.lines() {
        if row == "forget" {
            lately.forget();
            continue;
        }
        let parts: Vec<&str> = row.split('\t').collect();
        let (id, us, path, against) = match parts[..] {
            [id, us, path] => (id, us, path, None),
            [id, us, path, against] => (id, us, path, Some(against)),
            _ => return Err("a row is `id<TAB>us<TAB>path[<TAB>against]`".into()),
        };
        let mut sound = read_wav(Path::new(path))?;
        sound.truncate(WhoseVoice::ASKED_SAMPLES);
        let whose = if sound.len() < WhoseVoice::LIKE_SAMPLES {
            Default::default()
        } else {
            let print = voice.embedding(&sound)?;
            let seconds = sound.len() as f64 / RATE as f64;
            if let Some(against) = against {
                let same = lately.same(print.clone(), seconds, against);
                println!(
                    "{id}\t{}\tsame",
                    same.map_or_else(|_| "-".into(), |same| same.to_string())
                );
            }
            if sound.len() < WhoseVoice::LEAST_SAMPLES {
                lately.like(print, seconds)
            } else {
                let us = us.parse().map_err(|_| "a time in microseconds")?;
                lately.hear_surely(id, print, seconds, us)
            }
        };
        let told = |one: Option<String>| one.unwrap_or_else(|| "-".into());
        let number = told(whose.voice.map(|one| one.to_string()));
        println!(
            "{id}\t{number}\t{}",
            told(whose.sure.map(|one| one.to_string()))
        );
        // Who was told another number before is told the one that holds now.
        for (of, voice) in whose.changed {
            println!("{of}\t{}\tanew", told(voice.map(|one| one.to_string())));
        }
    }
    Ok(())
}
