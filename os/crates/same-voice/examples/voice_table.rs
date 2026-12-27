//! Play the synthetic tables from tools/brain-counts/voices/table.py. A blank line
//! starts a fresh table. Only the test harness knows which Mac voice made a file.
use pai_msgs::WhoseVoice;
use pai_same_voice::{RATE, Voice, lately::Lately, read_wav};
use std::{
    collections::HashMap,
    io::{self, BufRead},
    path::Path,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("missing CAM++ model")?;
    let model = Voice::load(Path::new(&path))?;
    let mut prints = HashMap::<String, Vec<f32>>::new();
    let mut lately = Lately::default();
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.is_empty() {
            lately = Lately::default();
            continue;
        }
        let (clock, file) = line.split_once('\t').ok_or("expected time and WAV")?;
        let print = match prints.entry(file.to_owned()) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let mut samples = vec![0.0; 300 * RATE as usize / 1000];
                samples.extend(read_wav(Path::new(file))?);
                samples.truncate(WhoseVoice::ASKED_SAMPLES);
                if samples.len() < WhoseVoice::LEAST_SAMPLES {
                    return Err(format!("short sample {file}").into());
                }
                entry.insert(model.embedding(&samples)?)
            }
        };
        println!(
            "{}",
            lately
                .number(print.clone(), clock.parse()?)
                .unwrap_or_default()
        );
    }
    Ok(())
}
