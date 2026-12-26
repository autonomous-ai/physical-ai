//! How soon the better reader has a line's words at its pause, live and by one request with the whole recording:
//! `both_ways SETTINGS.json KEY-FILE FILE.raw…` (16 kHz, one channel, signed 16-bit little-endian, one sentence each). The
//! settings are the voice's own (`second.json`). It says each file to the service at the speed of speech and prints times
//! and how many words differ, never a word.
//!
//! For each file, in milliseconds from the moment a pause is noticed (0.2 s after the last word):
//! `whole` one request with all of it, sent then. `kept 0`, `kept 800`, `kept 2000` live, on a connection that was open,
//! begun so long after the line's first sound and given what was said before it at once. `opened 800` the same, but
//! the connection is opened only then.
use pai_hear::{
    settings,
    stream::{Said, Service, Stream},
    turn::{BLOCK, Step, Turn},
    whole::Whole,
    words::Words,
};
use pai_turn_end_wire::{Availability, Classifier, Outcome, Submit, Token};
use std::{path::Path, sync::Arc, time::Duration};
use tokio::time::{Instant, sleep_until, timeout};

/// Files at once.
const AT_ONCE: usize = 3;
/// How long one is waited for, so that a slow one is seen as slow.
const MOST: Duration = Duration::from_secs(5);
/// How the better reader is begun: on a connection that was open, and how long after the line's first sound.
const LIVE: [(bool, u64); 4] = [(true, 0), (true, 800), (true, 2_000), (false, 800)];

struct NoJudge;

impl Classifier for NoJudge {
    fn submit(&mut self, _: Token, _: &[i16]) -> Submit {
        Submit::Unavailable
    }
    fn poll(&mut self) -> Option<Outcome> {
        None
    }
    fn availability(&self) -> Availability {
        Availability::Closed
    }
    fn cancel(&mut self) {}
}

/// A line's sound, how much of it had come as its last pause was noticed, and where its last speech ended.
struct Line {
    sound: Vec<i16>,
    pause: usize,
    spoke: f64,
}

/// The first line of a recording, as `pai-hear` finds it.
fn line(file: &str) -> Option<Line> {
    let bytes = std::fs::read(file).ok()?;
    let mut samples: Vec<i16> = (bytes.chunks_exact(2))
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    samples.resize(samples.len() + 24_000, 0);
    let mut turn = Turn::new(Box::new(NoJudge));
    let (mut sound, mut pause) = (Vec::new(), None);
    for (n, block) in samples.as_chunks::<BLOCK>().0.iter().enumerate() {
        let step = turn.hear(n as u64 * 10_000, block, Some(false));
        match &step {
            Step::Began { sound: before, .. } => sound.clone_from(before),
            _ if turn.open() => sound.extend_from_slice(block),
            _ => {}
        }
        match step {
            Step::Pauses { .. } => pause = Some((sound.len(), turn.spoke())),
            Step::Ended { .. } => break,
            _ => {}
        }
    }
    let (pause, spoke) = pause?;
    Some(Line {
        sound,
        pause,
        spoke,
    })
}

/// When so many samples have been said.
fn said_at(began: Instant, samples: usize) -> Instant {
    began + Duration::from_micros(samples as u64 * 1_000_000 / 16_000)
}

type Read = Option<(u128, String)>;

async fn whole(reader: Whole, line: Arc<Line>, began: Instant) -> Read {
    let at = said_at(began, line.pause);
    sleep_until(at).await;
    let words = timeout(MOST, reader.read(&line.sound[..line.pause])).await;
    let words = words.ok()?.ok()?;
    Some((at.elapsed().as_millis(), words.unwrap_or_default()))
}

/// None when it was over before this one began, or its words never came.
async fn live(service: Service, line: Arc<Line>, began: Instant, kept: bool, after: u64) -> Read {
    let first = usize::try_from(after).ok()? * 16;
    if first >= line.pause {
        return None;
    }
    let open = Stream::open(&service);
    let mut stream = if kept {
        let stream = open.await.ok()?;
        sleep_until(said_at(began, first)).await;
        stream
    } else {
        sleep_until(said_at(began, first)).await;
        Stream::open(&service).await.ok()?
    };
    let (mut sent, mut words) = (0, Words::default());
    let paused = said_at(began, line.pause);
    let mut asked = false;
    loop {
        let now = Instant::now();
        let said = (now - began).as_micros() * 16 / 1_000;
        let said = usize::try_from(said).ok()? / BLOCK * BLOCK;
        let said = said.min(line.sound.len());
        if said > sent {
            // It goes on hearing the quiet, as in the program.
            let more = stream.hear(&line.sound[sent..said]);
            sent = said;
            if !more {
                return None;
            }
        }
        if !asked && now >= paused {
            asked = stream.ask();
        }
        if asked && words.covers(line.spoke) {
            let words = words.settled().unwrap_or_default().to_owned();
            return Some((paused.elapsed().as_millis(), words));
        }
        if now > paused + MOST {
            return None;
        }
        let next = now + Duration::from_millis(10);
        tokio::select! {
            () = sleep_until(next) => {}
            said = stream.said() => match said? {
                Said::Gone(_) => return None,
                Said::Heard(heard) => {
                    let short = heard.asked_for && heard.to + 0.05 < line.spoke;
                    words.add(heard);
                    // One that stops short is asked again, as in the program.
                    if asked && short {
                        stream.ask();
                    }
                }
            }
        }
    }
}

/// How many words differ, their letters alone.
fn differ(one: &str, other: &str) -> usize {
    let words = |text: &str| -> Vec<String> {
        let plain = |word: &str| -> String {
            let letters = word.chars().filter(|one| one.is_alphanumeric());
            letters.flat_map(char::to_lowercase).collect()
        };
        text.split_whitespace().map(plain).collect()
    };
    let (one, other) = (words(one), words(other));
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (i, a) in one.iter().enumerate() {
        let mut before = std::mem::replace(&mut row[0], i + 1);
        for (j, b) in other.iter().enumerate() {
            let swap = before + usize::from(a != b);
            before = row[j + 1];
            row[j + 1] = swap.min(row[j] + 1).min(before + 1);
        }
    }
    row[other.len()]
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [set, key, files @ ..] = &args[..] else {
        return Err(std::io::Error::other(
            "usage: both_ways SETTINGS.json KEY-FILE FILE.raw…",
        ));
    };
    let set = settings::read(Path::new(set), Some(Path::new(key)), None)?;
    let nova = set.better.unwrap_or(set.live);
    let reader = Whole::new(&set.whole)?;
    // The lamp keeps this connection between lines.
    let _ = reader.read(&[0; 16_000]).await;
    println!(
        "file\tspoke\twhole\tkept 0\tkept 800\tkept 2000\topened 800\twords that differ from whole"
    );
    let mut times: Vec<Vec<u128>> = vec![Vec::new(); 1 + LIVE.len()];
    for some in files.chunks(AT_ONCE) {
        let mut rows = Vec::new();
        for file in some {
            let Some(line) = line(file).map(Arc::new) else {
                println!("{file}\tno line in it");
                continue;
            };
            // Time for the connections that are open before it.
            let began = Instant::now() + Duration::from_secs(1);
            let mut ways = vec![tokio::spawn(whole(reader.clone(), line.clone(), began))];
            for (kept, after) in LIVE {
                ways.push(tokio::spawn(live(
                    nova.clone(),
                    line.clone(),
                    began,
                    kept,
                    after,
                )));
            }
            rows.push((file, line, ways));
        }
        for (file, line, ways) in rows {
            let mut read = Vec::new();
            for way in ways {
                read.push(way.await.ok().flatten());
            }
            let ms = |read: &Read| {
                read.as_ref()
                    .map_or("-".to_owned(), |(ms, _)| ms.to_string())
            };
            let all: Vec<String> = read.iter().map(ms).collect();
            let whole = read[0].as_ref().map(|(_, words)| words.clone());
            let others = read[1..].iter().map(|read| match (read, &whole) {
                (Some((_, words)), Some(whole)) => differ(whole, words).to_string(),
                _ => "-".to_owned(),
            });
            let others: Vec<String> = others.collect();
            for (times, read) in times.iter_mut().zip(&read) {
                times.extend(read.as_ref().map(|(ms, _)| *ms));
            }
            let name = Path::new(file).file_name().unwrap_or_default();
            println!(
                "{}\t{:.1}\t{}\t{}",
                name.display(),
                line.spoke,
                all.join("\t"),
                others.join(" ")
            );
        }
    }
    for (at, name) in [(0.5, "middle"), (0.9, "nine in ten")] {
        let of = times.iter_mut().map(|times| {
            times.sort_unstable();
            let place = ((times.len() as f64) * at) as usize;
            let ms = times.get(place).map_or("-".into(), u128::to_string);
            format!("{ms} ({})", times.len())
        });
        println!("{name}\t\t{}", of.collect::<Vec<_>>().join("\t"));
    }
    Ok(())
}
