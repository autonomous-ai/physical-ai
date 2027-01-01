//! COUNT ONLY, never to be joined. WHEN does `mic2/over_voice`'s canceller lose its hold on the lamp's own voice? Numbers
//! only come out: no sound, no words.
//!
//!     cargo run --release -p pai-stop --example hold_lost -- FOLDER...
//!
//! FOLDER as `taken_off` reads it: `mic.raw` (16 kHz), `played.raw` (24 kHz, same start), `words.tsv` (may be empty).
//! Counted: pieces of 100 ms, the speaker given a sound, at least 8 s in, no word within 2 s before or 3 s behind. A piece
//! is LOST where the canceller took off less than 6 dB. Each piece is sorted by several things at once, and for each class
//! come out: its pieces, how many of them are lost, and its share of ALL the energy the canceller left over, which the few
//! loud pieces make.
//!   jump      the echo's own lag moved 2 ms or more within the last second (found here, by matching mic and speaker)
//!   unclear   no lag could be found: the microphone is not much like what was played
//!   follower  what the canceller itself was given: its steady reference had not found the echo, or moved 2 ms or more
//!   clipped   a sample of the microphone or of the played sound at full scale
//!   played    the level the speaker was given, dBFS
//!   since     how long since the speaker was last silent for 0.3 s
//!   age       how far into the recording
//! NOT here: the canceller's own inner state (it tells none), and what only a live lamp has: its canceller begins anew
//! whenever the card runs dry (`sound/src/card.rs`), and reads the speaker at the card's own rate. A replay does neither.
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES, Reference};
use std::collections::BTreeMap;
use std::path::Path;

const RATE: usize = 16_000;
const PIECE: usize = RATE / 10;
/// The echo is looked for up to 250 ms behind the speaker, over 200 ms of sound.
const LAGS: usize = RATE / 4;
const OVER: usize = RATE / 5;
const NEAR: usize = RATE / 66;

fn samples(path: &Path) -> Vec<i16> {
    let bytes = std::fs::read(path).unwrap_or_default();
    let pairs = bytes.chunks_exact(2);
    pairs.map(|b| i16::from_le_bytes([b[0], b[1]])).collect()
}

fn power(sound: &[i16]) -> f64 {
    let sum: f64 = sound.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    sum / sound.len().max(1) as f64
}

/// How alike `mic` at `at` and `given` `lag` before it are, -1 to 1.
fn alike(mic: &[f64], given: &[f64], at: usize, lag: usize) -> f64 {
    let (mut both, mut a, mut b) = (0.0, 0.0, 0.0);
    for n in at..at + OVER {
        let (m, g) = (mic[n], given[n - lag]);
        both += m * g;
        a += m * m;
        b += g * g;
    }
    both / (a * b).sqrt().max(1.0)
}

/// The lag in samples at which they are most alike, near the last one if that still holds, else anywhere.
fn lag(mic: &[f64], given: &[f64], at: usize, last: Option<usize>) -> Option<usize> {
    let best = |lags: &mut dyn Iterator<Item = usize>| {
        lags.map(|lag| (alike(mic, given, at, lag).abs(), lag))
            .max_by(|a, b| a.0.total_cmp(&b.0))
    };
    if let Some(last) = last {
        let near = last.saturating_sub(NEAR)..(last + NEAR).min(LAGS);
        if let Some((much, lag)) = best(&mut near.into_iter())
            && much >= 0.3
        {
            return Some(lag);
        }
    }
    // Anywhere.
    let (much, lag) = best(&mut (0..LAGS))?;
    (much >= 0.2).then_some(lag)
}

#[derive(Default, Clone, Copy)]
struct Class {
    pieces: u64,
    lost: u64,
    left: f64,
    came: f64,
}

fn main() -> Result<(), String> {
    let mut classes: BTreeMap<String, Class> = BTreeMap::new();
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

        let mut echo = EchoProcessor::with_reference(false, Reference::Steady).with_over_voice();
        let mut over = Vec::new();
        // By block of 10 ms: whether the steady reference had the echo, and the delay it gave the canceller.
        let mut held = Vec::new();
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
            held.push(echo.steadiness().map(|s| (s.following, s.delay_ms)));
        }

        // The speaker's sound at the microphone's rate, well enough for finding where the echo lies.
        // Both as the differences of neighbouring samples: a voice is alike itself a period away, its differences much less.
        let sharp = |sound: Vec<f64>| -> Vec<f64> {
            let before = std::iter::once(0.0).chain(sound.iter().copied());
            sound
                .iter()
                .zip(before)
                .map(|(s, b)| s - 0.97 * b)
                .collect()
        };
        let given = sharp(
            (0..played.len() * 2 / 3)
                .map(|n| {
                    let (at, part) = (n * 3 / 2, f64::from(u8::from(n % 2 == 1)) * 0.5);
                    let next = played.get(at + 1).copied().unwrap_or(played[at]);
                    f64::from(played[at]) * (1.0 - part) + f64::from(next) * part
                })
                .collect(),
        );
        let heard = sharp(mic.iter().map(|s| f64::from(*s)).collect());
        let sounds = |at: usize| {
            let from = at * 3 / 2;
            (played.get(from..from + PIECE * 3 / 2)).is_some_and(|p| p.iter().any(|s| *s != 0))
        };
        let (mut last, mut quiet_blocks, mut since_quiet) = (None, 0_usize, 0_usize);
        let mut lags: Vec<Option<usize>> = Vec::new();
        let mut silent: Vec<f64> = (0..over.len() / PIECE)
            .filter(|n| !sounds(n * PIECE))
            .map(|n| power(&mic[n * PIECE..(n + 1) * PIECE]))
            .collect();
        silent.sort_by(f64::total_cmp);
        let room = silent.get(silent.len() / 2).copied().unwrap_or(0.0);
        for n in 0..over.len() / PIECE {
            let at = n * PIECE;
            if sounds(at) {
                quiet_blocks = 0;
                since_quiet += 1;
            } else {
                quiet_blocks += 1;
                if quiet_blocks >= 3 {
                    since_quiet = 0;
                }
            }
            let now = if sounds(at) && at >= LAGS && at + OVER <= heard.len().min(given.len()) {
                lag(&heard, &given, at, last)
            } else {
                None
            };
            last = now.or(last);
            lags.push(now);
            let word = near.iter().any(|(from, to)| at + PIECE > *from && at < *to);
            if at < 8 * RATE || !sounds(at) || word {
                continue;
            }
            let (before, after) = (power(&mic[at..at + PIECE]), power(&over[at..at + PIECE]));
            // A piece as quiet as the room is with the speaker silent says nothing of the canceller.
            let lost =
                after > 4.0 * room && 10.0 * (before.max(1.0) / after.max(1.0)).log10() < 6.0;
            // The lag here against the middle one of the second before: one stray match is no jump.
            let jumped = now.is_some_and(|now| {
                let mut earlier: Vec<usize> = lags[n.saturating_sub(10)..n]
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                earlier.sort_unstable();
                let middle = earlier.get(earlier.len() / 2);
                middle.is_some_and(|then| then.abs_diff(now) >= RATE / 500)
            });
            let blocks = &held[(at / CAPTURE_SAMPLES).saturating_sub(100)
                ..held.len().min((at + PIECE) / CAPTURE_SAMPLES)];
            let unheld = blocks
                .last()
                .is_some_and(|b| b.is_none_or(|(held, _)| !held));
            let delays = blocks.iter().flatten().map(|(_, ms)| *ms);
            let moved =
                delays.clone().fold(f64::MIN, f64::max) - delays.fold(f64::MAX, f64::min) >= 2.0;
            let full = |sound: &[i16]| sound.iter().any(|s| s.unsigned_abs() >= 32_000);
            let spoken = &played[at * 3 / 2..played.len().min((at + PIECE) * 3 / 2)];
            let level = 10.0 * (power(spoken).max(1.0) / (32_768.0 * 32_768.0)).log10();
            let names = [
                "all".to_owned(),
                format!(
                    "jump {}",
                    if jumped {
                        "yes"
                    } else if now.is_none() {
                        "unclear"
                    } else {
                        "no"
                    }
                ),
                format!(
                    "follower {}",
                    if unheld {
                        "not_found"
                    } else if moved {
                        "moved"
                    } else {
                        "steady"
                    }
                ),
                format!(
                    "clipped {}",
                    if full(&mic[at..at + PIECE]) {
                        "mic"
                    } else if full(spoken) {
                        "played"
                    } else {
                        "no"
                    }
                ),
                format!(
                    "played {}",
                    match level {
                        l if l < -30.0 => "1_under_-30",
                        l if l < -20.0 => "2_-30_to_-20",
                        l if l < -12.0 => "3_-20_to_-12",
                        _ => "4_over_-12",
                    }
                ),
                format!(
                    "since_quiet {}",
                    match since_quiet {
                        0..=5 => "1_under_0.5s",
                        6..=30 => "2_0.5_to_3s",
                        _ => "3_over_3s",
                    }
                ),
                format!(
                    "age {}",
                    match at / RATE {
                        0..=29 => "1_under_30s",
                        30..=119 => "2_30_to_120s",
                        _ => "3_over_120s",
                    }
                ),
            ];
            for name in names {
                let class = classes.entry(name).or_default();
                class.pieces += 1;
                class.lost += u64::from(lost);
                class.left += after * PIECE as f64;
                class.came += before * PIECE as f64;
            }
        }
    }
    let all = classes.get("all").copied().unwrap_or_default();
    println!(
        "class\tvalue\tpieces\tlost\tlost_of_100\tshare_of_pieces\tshare_of_left_energy\ttaken_off_db"
    );
    for (name, class) in classes {
        let (what, value) = name.split_once(' ').unwrap_or((&name, "-"));
        println!(
            "{what}\t{value}\t{}\t{}\t{:.1}\t{:.0}\t{:.0}\t{:.1}",
            class.pieces,
            class.lost,
            100.0 * class.lost as f64 / class.pieces.max(1) as f64,
            100.0 * class.pieces as f64 / all.pieces.max(1) as f64,
            100.0 * class.left / all.left.max(1.0),
            10.0 * (class.came.max(1.0) / class.left.max(1.0)).log10(),
        );
    }
    Ok(())
}
