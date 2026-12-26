//! The old voice's client and this one at the real service, ten sentences each, twice, taking turns
//! at who asks first: when the first sound came, when all of it had, how long it is and how loud.
//!
//! ```sh
//! side_by_side KEY_FILE [NAME] [ADDRESS]
//! ```
//!
//! KEY_FILE holds the relay's key alone, or, with NAME, a line `NAME=key`. ADDRESS is another than the
//! product's, for a try with no key; `-` as NAME is none. It keeps no sound, and prints no key and no address.
use pai_speak::{
    service::{Service, Sound},
    setting::Files,
};
use pai_voice::{second_config, second_provider::net};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
    process::ExitCode,
    time::{Duration, Instant},
};

const SENTENCES: [&str; 10] = [
    "Hello.",
    "Sure, I can do that.",
    "It is a quarter past nine.",
    "The rain stops around noon, so take a coat.",
    "Good morning, did you sleep well?",
    "[whispers] I have a small secret for you.",
    "Your tea has been ready for four minutes.",
    "There are three things on your list today, and the first is at ten.",
    "A long time ago, a little lamp stood on a desk by the sea and counted the ships.",
    "I don't know that yet, but I can look it up for you.",
];
const RELAY: &str = "https://campaign-api.autonomous.ai/api/v1/ai";
/// The product's, `PAI_SECOND_SPEECH_MODEL` in the voice's unit.
const MODEL: &str = "eleven_v4_turbo";
/// The relay counts what it is asked in a minute.
const BETWEEN: Duration = Duration::from_millis(500);

/// What one asking gave.
struct Row {
    first: Duration,
    whole: Duration,
    samples: Vec<i16>,
}

impl Row {
    fn long_ms(&self) -> u64 {
        self.samples.len() as u64 / 24
    }

    fn loud_db(&self) -> f64 {
        let sum: f64 = self.samples.iter().map(|s| f64::from(*s).powi(2)).sum();
        10.0 * (sum / self.samples.len().max(1) as f64 / 32_768_f64.powi(2)).log10()
    }
}

async fn row<S, E: std::fmt::Display>(
    asked: Instant,
    stream: Result<S, E>,
    mut next: impl AsyncFnMut(&mut S) -> Result<Option<Vec<i16>>, E>,
) -> Result<Row, String> {
    let mut stream = stream.map_err(|why| why.to_string())?;
    let (mut first, mut samples) = (None, Vec::new());
    while let Some(some) = next(&mut stream).await.map_err(|why| why.to_string())? {
        first.get_or_insert_with(|| asked.elapsed());
        samples.extend(some);
    }
    let first = first.ok_or("no sound came")?;
    let whole = asked.elapsed();
    Ok(Row {
        first,
        whole,
        samples,
    })
}

async fn asked_of(old: &net::Tts, new: &Service, is_new: bool, text: &str) -> Result<Row, String> {
    let asked = Instant::now();
    if is_new {
        let stream = new.say(text).await.map_err(|why| format!("{why:?}"));
        let next = async |sound: &mut Sound| sound.next().await.map_err(|why| format!("{why:?}"));
        row(asked, stream, next).await
    } else {
        row(asked, old.speak(text).await, async |sound| {
            sound.next().await
        })
        .await
    }
}

fn middle(mut all: Vec<u128>) -> u128 {
    all.sort_unstable();
    all.get(all.len() / 2).copied().unwrap_or_default()
}

fn private(dir: &Path, name: &str, text: &str) -> std::io::Result<std::path::PathBuf> {
    let path = dir.join(name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    file.write_all(text.as_bytes())?;
    Ok(path)
}

fn key_of(file: &str, name: Option<&str>) -> Result<String, String> {
    // The error names the kind alone, never what the file holds.
    let text = fs::read_to_string(file).map_err(|why| format!("the key's file: {}", why.kind()))?;
    let key = match name {
        None => Some(text.trim()),
        Some(name) => text.lines().find_map(|line| {
            let (is, key) = line.trim().trim_start_matches("export ").split_once('=')?;
            (is.trim() == name).then(|| key.trim().trim_matches(['"', '\'']))
        }),
    };
    key.filter(|key| !key.is_empty() && !key.contains(char::is_whitespace))
        .map(str::to_owned)
        .ok_or_else(|| "the key's file has no such key alone on a line".to_owned())
}

fn count(dir: &Path, key: &str, address: Option<&str>) -> Result<(), String> {
    let told = |why: std::io::Error| format!("a private file: {}", why.kind());
    let key = private(dir, "key", key).map_err(told)?;
    let config = serde_json::json!({
        "llm_base_url": RELAY, "tts_base_url": address, "llm_model": "unused", "llm_credential_file": key,
        "tts_provider": "elevenlabs", "tts_model": MODEL,
    });
    let config = private(dir, "second.json", &config.to_string()).map_err(told)?;
    let old = second_config::load_from_path(&config).map_err(|why| why.to_string())?;
    let old = net::Tts::new(&old).map_err(|why| why.to_string())?;
    let files = Files {
        config,
        key: None,
        language: dir.join("none"),
        voice: dir.join("none"),
        own: None,
        model: None,
        speed: 1.0,
    };
    let new = Service::new(files.voices().map_err(|why| why.to_string())?.remove(0));
    let new = new.map_err(|why| format!("{why:?}"))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(told)?;
    println!("round  sentence  who  first_ms  whole_ms  sound_ms  loud_db");
    // Round 0 opens the connections and counts for nothing.
    let mut rows: Vec<(bool, Row)> = Vec::new();
    let mut failed = 0;
    for round in 0..=2 {
        let some = if round == 0 { 1 } else { SENTENCES.len() };
        for (nth, text) in SENTENCES.iter().take(some).enumerate() {
            for turn in [false, true] {
                let is_new = turn ^ ((round + nth) % 2 == 1);
                std::thread::sleep(BETWEEN);
                let who = if is_new { "new" } else { "old" };
                match runtime.block_on(asked_of(&old, &new, is_new, text)) {
                    Ok(row) => {
                        println!(
                            "{round}      {:2}        {who}  {:6}    {:6}    {:6}    {:6.1}",
                            nth + 1,
                            row.first.as_millis(),
                            row.whole.as_millis(),
                            row.long_ms(),
                            row.loud_db()
                        );
                        if round > 0 {
                            rows.push((is_new, row));
                        }
                    }
                    Err(why) => {
                        failed += 1;
                        println!("{round}      {:2}        {who}  failed: {why}", nth + 1);
                    }
                }
            }
        }
    }
    for is_new in [false, true] {
        let of = |what: fn(&Row) -> u128| {
            let mine = rows.iter().filter(|(who, _)| *who == is_new);
            mine.map(|(_, row)| what(row)).collect::<Vec<_>>()
        };
        let first = of(|row| row.first.as_millis());
        println!(
            "{}: {} of 20, first sound: middle {} ms, slowest {} ms; all of it: middle {} ms; sound in all {} ms",
            if is_new { "new" } else { "old" },
            first.len(),
            middle(first.clone()),
            first.iter().max().unwrap_or(&0),
            middle(of(|row| row.whole.as_millis())),
            of(|row| u128::from(row.long_ms())).iter().sum::<u128>(),
        );
    }
    println!("failed: {failed}");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, more @ ..] = &args[..] else {
        eprintln!("usage: side_by_side KEY_FILE [NAME|-] [ADDRESS]");
        return ExitCode::from(2);
    };
    let name = more.first().map(String::as_str).filter(|name| *name != "-");
    let address = more.get(1).map(String::as_str);
    let dir = std::env::temp_dir().join(format!("side-by-side-{}", std::process::id()));
    let ran = key_of(file, name).and_then(|key| {
        let made = fs::DirBuilder::new().mode(0o700).create(&dir);
        made.map_err(|why| format!("a private folder: {}", why.kind()))?;
        let ran = count(&dir, &key, address);
        let gone = fs::remove_dir_all(&dir);
        ran.and(gone.map_err(|why| format!("the key's copy is still there: {}", why.kind())))
    });
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("side_by_side: {why}");
            ExitCode::FAILURE
        }
    }
}
