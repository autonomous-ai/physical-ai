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
//! THREE MORE TABLES (2 Jan):
//!   filter    in the pieces lost and in the others: dB the canceller took off, and dB ONE STRAIGHT FILTER could at best, fitted
//!             afterwards to each 0.5 s (30 ms long, laid where the echo was found) on the raw microphone. No canceller that is
//!             only a straight filter does better than that.
//!   jump      each step of the echo by one or two of the chip's blocks (256 at 48 kHz): its moment against its own beat (ms),
//!             and dB taken off within 0.1 s either side of it against everywhere else
//!   seen      for a block GIVEN: are there 85 samples in the raw microphone that are zeros, or a repeat of the 85 before,
//!             within 30 ms of it? Beside it the same search 1 s later, where nothing jumped.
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

const BLOCK: usize = 85;
const SECOND: usize = RATE;
const TAPS: usize = 1600;
/// The speaker's 24 kHz at 16 kHz, through a short windowed sinc.
fn down(played: &[i16]) -> Vec<f64> {
    let cut = 0.64;
    (0..played.len() * 2 / 3)
        .map(|n| {
            let at = n as f64 * 1.5;
            let first = (at.floor() as isize) - 11;
            let (mut sum, mut all) = (0.0, 0.0);
            for k in first..first + 24 {
                let x = at - k as f64;
                let sinc = if x.abs() < 1e-9 {
                    1.0
                } else {
                    (std::f64::consts::PI * cut * x).sin() / (std::f64::consts::PI * cut * x)
                };
                let weight = sinc * (0.5 + 0.5 * (std::f64::consts::PI * x / 13.0).cos());
                all += weight;
                sum += weight
                    * f64::from(
                        *usize::try_from(k)
                            .ok()
                            .and_then(|k| played.get(k))
                            .unwrap_or(&0),
                    );
            }
            sum / all
        })
        .collect()
}

/// The best straight filter of `TAPS` from `given` to `mic[from..from + SECOND]`, and what it leaves. `given` is the
/// speaker's sound already laid 10 ms before its echo.
fn best(mic: &[i16], given: &[f64], from: usize) -> (Vec<f64>, Vec<f64>) {
    // Fitted over the window and the TAPS before it, the same span on both sides; measured over the window.
    let wanted: Vec<f64> = (0..SECOND + TAPS)
        .map(|n| {
            (from + n)
                .checked_sub(TAPS)
                .and_then(|n| mic.get(n))
                .map_or(0.0, |s| f64::from(*s))
        })
        .collect();
    // The speaker's sound from TAPS before the window.
    let sound: Vec<f64> = (0..SECOND + TAPS)
        .map(|n| {
            (from + n)
                .checked_sub(TAPS)
                .and_then(|n| given.get(n))
                .copied()
                .unwrap_or(0.0)
        })
        .collect();
    let (mut own, mut cross) = (vec![0.0; TAPS], vec![0.0; TAPS]);
    for lag in 0..TAPS {
        own[lag] = sound[lag..].iter().zip(&sound).map(|(a, b)| a * b).sum();
        cross[lag] = wanted[lag..].iter().zip(&sound).map(|(a, b)| a * b).sum();
    }
    // Levinson: the Toeplitz equations own * filter = cross. A little loading on the diagonal keeps them solvable through
    // silence and single tones.
    own[0] = own[0] * (1.0 + 1e-5) + 1.0;
    let mut filter = vec![0.0; TAPS];
    let mut ahead = vec![1.0];
    let mut error = own[0];
    filter[0] = cross[0] / error;
    for m in 1..TAPS {
        let reach: f64 = (0..m).map(|i| ahead[i] * own[m - i]).sum();
        let k = -reach / error;
        ahead.push(0.0);
        let back: Vec<f64> = ahead.iter().rev().copied().collect();
        for (a, b) in ahead.iter_mut().zip(back) {
            *a += k * b;
        }
        error *= 1.0 - k * k;
        let so_far: f64 = (0..m).map(|i| filter[i] * own[m - i]).sum();
        let step = (cross[m] - so_far) / error.max(1e-9);
        for (f, a) in filter.iter_mut().zip(ahead.iter().rev()) {
            *f += step * a;
        }
    }
    // A fit of TAPS numbers to SECOND samples takes a share of any noise with it: given back, so it is not read as copy.
    let back = (SECOND as f64 / (SECOND - TAPS) as f64).sqrt();
    let left = (0..SECOND)
        .map(|n| {
            back * (wanted[TAPS + n]
                - (0..TAPS)
                    .map(|t| filter[t] * sound[TAPS + n - t])
                    .sum::<f64>())
        })
        .collect();
    (filter, left)
}

/// Energy by band (0-1, 1-2, 2-4, 4-8 kHz) of one piece, through a plain FFT.
fn bands(piece: &[f64]) -> [f64; 4] {
    const N: usize = 2048;
    let mut re = [0.0; N];
    let mut im = [0.0; N];
    for (n, s) in piece.iter().take(N).enumerate() {
        let window = 0.5 - 0.5 * (std::f64::consts::TAU * n as f64 / piece.len() as f64).cos();
        re[(n as u32).reverse_bits() as usize >> 21] = s * window;
    }
    let mut size = 2;
    while size <= N {
        let turn = -std::f64::consts::TAU / size as f64;
        for first in (0..N).step_by(size) {
            for k in 0..size / 2 {
                let (sin, cos) = (turn * k as f64).sin_cos();
                let (a, b) = (first + k, first + k + size / 2);
                let (tr, ti) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                (re[a], im[a]) = (re[a] + tr, im[a] + ti);
            }
        }
        size *= 2;
    }
    let mut out = [0.0; 4];
    for k in 1..N / 2 {
        let band = match k * RATE / N {
            0..1000 => 0,
            1000..2000 => 1,
            2000..4000 => 2,
            _ => 3,
        };
        out[band] += re[k] * re[k] + im[k] * im[k];
    }
    out
}

/// The moment near `about` where the echo stops lying `old` behind and begins to lie `new` behind.
fn moment(heard: &[f64], given: &[f64], about: usize, old: usize, new: usize) -> usize {
    let frame = RATE / 50;
    let like = |at: usize, lag: usize| {
        let (mut both, mut a, mut b) = (0.0, 0.0, 0.0);
        for (n, &m) in heard.iter().enumerate().skip(at).take(frame) {
            let g = n
                .checked_sub(lag)
                .and_then(|n| given.get(n))
                .copied()
                .unwrap_or(0.0);
            both += m * g;
            a += m * m;
            b += g * g;
        }
        (both / (a * b).sqrt().max(1.0)).abs()
    };
    let (mut sum, mut most, mut at_most) = (0.0, f64::MIN, about);
    let mut at = about.saturating_sub(RATE * 2 / 5);
    while at < about + RATE * 2 / 5 {
        sum += like(at, old) - like(at, new);
        if sum > most {
            (most, at_most) = (sum, at + frame / 2);
        }
        at += 32;
    }
    at_most
}

/// 85 samples of zeros, and 85 that repeat the 85 before, somewhere within 30 ms of `at`.
fn seen(mic: &[i16], at: usize) -> (bool, bool) {
    let (mut zeros, mut repeat) = (false, false);
    let first = at.saturating_sub(RATE * 3 / 100).max(BLOCK + 1);
    for from in first..(at + RATE * 3 / 100).min(mic.len().saturating_sub(BLOCK)) {
        let here = &mic[from..from + BLOCK];
        zeros |= here.iter().all(|s| s.unsigned_abs() <= 2);
        for back in [BLOCK, BLOCK + 1] {
            let before = &mic[from - back..from - back + BLOCK];
            let apart: f64 = here
                .iter()
                .zip(before)
                .map(|(a, b)| (f64::from(*a) - f64::from(*b)).powi(2))
                .sum();
            repeat |= power(here) > 100.0 && apart < 0.05 * power(here) * BLOCK as f64;
        }
    }
    (zeros, repeat)
}

/// The beat near `period` that the moments agree on best: how well (0 to 1), and how far each lies off it in ms.
fn beat(moments: &[usize], period: f64) -> (f64, Vec<f64>) {
    let turn = std::f64::consts::TAU;
    let mut best = (-1.0, period, 0.0);
    for step in -300..=300 {
        let p = period * (1.0 + f64::from(step) * 1e-4);
        let (mut re, mut im) = (0.0, 0.0);
        for &m in moments {
            let a = turn * (m as f64 / p).fract();
            re += a.cos();
            im += a.sin();
        }
        let agree = (re * re + im * im).sqrt() / moments.len().max(1) as f64;
        if agree > best.0 {
            best = (agree, p, f64::atan2(im, re));
        }
    }
    let (agree, p, phase) = best;
    let off = moments
        .iter()
        .map(|&m| {
            let a = turn * (m as f64 / p).fract() - phase;
            let a = f64::atan2(a.sin(), a.cos());
            (a / turn * p).abs() * 1000.0 / RATE as f64
        })
        .collect();
    (agree, off)
}

/// Where the echo lies, followed from look to look: it stays, slides a sample or two, or steps by whole blocks of the
/// chip, and hardly anywhere else.
#[derive(Default)]
struct Track {
    lag: Option<usize>,
    lost: u32,
    /// A step seen at the last look: taken when the next look says it too.
    step: Option<i64>,
}

impl Track {
    fn look(&mut self, heard: &[f64], given: &[f64], at: usize) -> Option<usize> {
        let Some(held) = self.lag else {
            self.lag = lag(heard, given, at, None);
            return self.lag;
        };
        // The best within 3 samples of that many blocks from where it was.
        let best = |blocks: i32| {
            let middle = held as i64 + (f64::from(blocks) * 256.0 / 3.0).round() as i64;
            (-3..=3)
                .filter_map(|d| usize::try_from(middle + d).ok().filter(|l| *l < LAGS))
                .map(|l| (alike(heard, given, at, l).abs(), l))
                .max_by(|a, b| a.0.total_cmp(&b.0))
        };
        let stayed = best(0)?;
        let stepped = [-2, -1, 1, 2]
            .into_iter()
            .filter_map(best)
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let stepped = stepped.filter(|other| other.0 > 1.3 * stayed.0);
        let blocks = stepped
            .map(|other| ((other.1 as i64 - held as i64) as f64 * 3.0 / 256.0).round() as i64);
        let seen_twice = blocks.is_some() && blocks == self.step;
        self.step = if seen_twice { None } else { blocks };
        let (much, found) = match stepped {
            Some(other) if seen_twice => other,
            Some(other) => (other.0, held),
            None => stayed,
        };
        if much < 0.15 {
            self.lost += 1;
            if self.lost >= 10 {
                (self.lag, self.lost) = (None, 0);
            }
            return None;
        }
        self.lost = 0;
        self.lag = Some(found);
        Some(found)
    }
}

#[derive(Default)]
struct Path_ {
    pieces: u64,
    mic: f64,
    played: f64,
    full: u64,
    rest: f64,
    rest_db: Vec<f64>,
    mic_band: [f64; 4],
    rest_band: [f64; 4],
}

#[derive(Default)]
struct More {
    /// lost or not: pieces, energy that came, that the canceller left, that the filter left.
    filter: [(u64, f64, f64, f64); 2],
    /// By the level played.
    path: BTreeMap<&'static str, Path_>,
    /// Share of the fitted filter's energy at 0-5, 5-20, 20-50, 50-100 ms from its peak, by window.
    ring: [Vec<f64>; 4],
    /// The room's own level with the speaker silent, dBFS, by folder.
    room: Vec<f64>,
    /// near a jump or not: energy that came and that the canceller left.
    near: [(f64, f64); 2],
    /// ms off the beat, of the blocks given and of the two taken.
    off: [Vec<f64>; 2],
    agree: [Vec<f64>; 2],
    other: u64,
    /// at a block given, and 1 s later: looked, zeros, repeat.
    seen: [(u64, u64, u64); 2],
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
    let mut more = More::default();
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
        // The pieces counted, and whether each was lost.
        let mut counted: Vec<(usize, bool)> = Vec::new();
        let (mut quiet_blocks, mut since_quiet) = (0_usize, 0_usize);
        let mut track = Track::default();
        let mut lags: Vec<Option<usize>> = Vec::new();
        let mut still: Vec<f64> = (3..over.len() / PIECE)
            .filter(|n| (n - 3..=*n).all(|n| !sounds(n * PIECE)))
            .map(|n| power(&mic[n * PIECE..(n + 1) * PIECE]))
            .collect();
        still.sort_by(f64::total_cmp);
        if let Some(level) = still.get(still.len() / 2) {
            more.room
                .push(10.0 * (level.max(1.0) / (32_768.0 * 32_768.0)).log10());
        }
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
                track.look(&heard, &given, at)
            } else {
                None
            };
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
            counted.push((n, lost));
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

        // The echo's steps, where the tracker moved by a block or two.
        let mut jumps: [Vec<usize>; 2] = Default::default();
        let mut near = vec![false; over.len() / CAPTURE_SAMPLES];
        let mut before: Option<usize> = None;
        let mut steps = Vec::new();
        for (n, &now) in lags.iter().enumerate() {
            let Some(new) = now else {
                continue;
            };
            let Some(old) = before.replace(new) else {
                continue;
            };
            let step = new.abs_diff(old);
            if step < 55 {
                continue;
            }
            let given_one = new > old && step <= 125;
            let took_two = new < old && step > 125 && step <= 215;
            if given_one || took_two {
                let when = moment(
                    &heard,
                    &given,
                    (n * PIECE + OVER / 2).saturating_sub(PIECE),
                    old,
                    new,
                );
                steps.push((when, old, new));
                jumps[usize::from(took_two)].push(when);
                for block in near
                    .iter_mut()
                    .take((when + RATE / 10) / CAPTURE_SAMPLES)
                    .skip(when.saturating_sub(RATE / 10) / CAPTURE_SAMPLES)
                {
                    *block = true;
                }
                if given_one {
                    for (row, at) in [(0, when), (1, when + RATE)] {
                        let (zeros, repeat) = seen(&mic, at);
                        more.seen[row].0 += 1;
                        more.seen[row].1 += u64::from(zeros);
                        more.seen[row].2 += u64::from(repeat);
                    }
                }
            } else {
                more.other += 1;
            }
        }
        for (kind, period) in [(0, 3.328), (1, 5.785)] {
            if jumps[kind].len() >= 4 {
                let (agree, off) = beat(&jumps[kind], period * RATE as f64);
                more.agree[kind].push(agree);
                more.off[kind].extend(off);
            }
        }
        // The speaker's sound laid 10 ms before its echo, the jumps lined up, and the best straight filter of each second.
        let sound = down(&played);
        let mut held = lags.iter().flatten().next().copied().unwrap_or(0);
        let mut place: Vec<usize> = lags
            .iter()
            .flat_map(|lag| {
                held = lag.unwrap_or(held);
                std::iter::repeat_n(held, PIECE)
            })
            .collect();
        for &(when, old, new) in &steps {
            let from = when.saturating_sub(RATE * 2 / 5);
            for (n, lag) in place
                .iter_mut()
                .enumerate()
                .take(when + RATE * 2 / 5)
                .skip(from)
            {
                *lag = if n < when { old } else { new };
            }
        }
        let laid: Vec<f64> = (0..place.len())
            .map(|n| {
                let at = n.checked_sub(place[n].saturating_sub(RATE / 100));
                at.and_then(|at| sound.get(at)).copied().unwrap_or(0.0)
            })
            .collect();
        let mut windows: BTreeMap<usize, Vec<(usize, bool)>> = BTreeMap::new();
        for &(n, lost) in &counted {
            windows.entry(n / 10).or_default().push((n, lost));
        }
        for (second, pieces) in windows {
            let from = second * SECOND;
            if from + SECOND > mic.len().min(over.len()).min(laid.len()) {
                continue;
            }
            let (filter, left) = best(&mic, &laid, from);
            if left.iter().any(|s| !s.is_finite()) {
                return Err(format!(
                    "{folder}: the straight filter came out without a number"
                ));
            }
            let peak = (0..TAPS)
                .max_by(|a, b| filter[*a].abs().total_cmp(&filter[*b].abs()))
                .unwrap_or(0);
            let mut ring = [0.0; 4];
            for (tap, f) in filter.iter().enumerate() {
                let far = match tap.abs_diff(peak) * 1000 / RATE {
                    0..5 => 0,
                    5..20 => 1,
                    20..50 => 2,
                    _ => 3,
                };
                ring[far] += f * f;
            }
            let all: f64 = ring.iter().sum();
            for (kept, here) in more.ring.iter_mut().zip(ring) {
                kept.push(100.0 * here / all.max(1e-30));
            }
            for (n, lost) in pieces {
                let at = n * PIECE;
                let came = &mic[at..at + PIECE];
                let rest = &left[at - from..at - from + PIECE];
                let (came_energy, rest_energy) = (
                    power(came) * PIECE as f64,
                    rest.iter().map(|s| s * s).sum::<f64>(),
                );
                let row = &mut more.filter[usize::from(lost)];
                row.0 += 1;
                row.1 += came_energy;
                row.2 += power(&over[at..at + PIECE]) * PIECE as f64;
                row.3 += rest_energy;
                let spoken = &played[at * 3 / 2..played.len().min((at + PIECE) * 3 / 2)];
                let level = 10.0 * (power(spoken).max(1.0) / (32_768.0 * 32_768.0)).log10();
                let name = match level {
                    l if l < -30.0 => "1_under_-30",
                    l if l < -20.0 => "2_-30_to_-20",
                    l if l < -12.0 => "3_-20_to_-12",
                    _ => "4_over_-12",
                };
                let row = more.path.entry(name).or_default();
                row.pieces += 1;
                row.mic += came_energy;
                row.played += power(spoken) * PIECE as f64;
                row.full += u64::from(came.iter().any(|s| s.unsigned_abs() >= 32_000));
                row.rest += rest_energy;
                row.rest_db
                    .push(10.0 * (came_energy.max(1.0) / rest_energy.max(1.0)).log10());
                let came: Vec<f64> = came.iter().map(|s| f64::from(*s)).collect();
                for (kept, here) in row.mic_band.iter_mut().zip(bands(&came)) {
                    *kept += here;
                }
                for (kept, here) in row.rest_band.iter_mut().zip(bands(rest)) {
                    *kept += here;
                }
            }
        }
        for &(n, _) in &counted {
            for block in n * PIECE / CAPTURE_SAMPLES..(n + 1) * PIECE / CAPTURE_SAMPLES {
                let span = block * CAPTURE_SAMPLES..(block + 1) * CAPTURE_SAMPLES;
                if span.end <= over.len().min(mic.len()) {
                    let row = &mut more.near[usize::from(near.get(block) == Some(&true))];
                    row.0 += power(&mic[span.clone()]) * CAPTURE_SAMPLES as f64;
                    row.1 += power(&over[span]) * CAPTURE_SAMPLES as f64;
                }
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
    let db = |came: f64, left: f64| 10.0 * (came.max(1.0) / left.max(1.0)).log10();
    println!("\npieces\tcount\tcanceller_db\tstraight_filter_best_db");
    for (name, row) in ["not_lost", "lost"].iter().zip(more.filter) {
        println!(
            "{name}\t{}\t{:.1}\t{:.1}",
            row.0,
            db(row.1, row.2),
            db(row.1, row.3)
        );
    }
    let middle = |values: &[f64], part: usize| {
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        sorted.get(sorted.len() * part / 10).copied().unwrap_or(0.0)
    };
    println!(
        "\nplayed\tpieces\tmic_minus_played_db\tmic_full_scale_of_100\tover_rest_middle\tover_rest_tenth\tover_rest_energy\t0-1kHz\t1-2kHz\t2-4kHz\t4-8kHz"
    );
    for (name, row) in &more.path {
        let by_band: Vec<String> = (row.mic_band.iter().zip(row.rest_band))
            .map(|(came, rest)| format!("{:.1}", db(*came, rest)))
            .collect();
        println!(
            "{name}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}",
            row.pieces,
            db(row.mic, row.played),
            100.0 * row.full as f64 / row.pieces.max(1) as f64,
            middle(&row.rest_db, 5),
            middle(&row.rest_db, 1),
            db(row.mic, row.rest),
            by_band.join("\t")
        );
    }
    println!("\nrings_from_its_peak\t0-5ms\t5-20ms\t20-50ms\t50-100ms");
    let shares: Vec<String> = more
        .ring
        .iter()
        .map(|r| format!("{:.0}", middle(r, 5)))
        .collect();
    println!("share_of_100_in_the_middle_window\t{}", shares.join("\t"));
    let room = (!more.room.is_empty()).then(|| format!("{:.1}", middle(&more.room, 5)));
    println!(
        "\nroom_dbfs_speaker_silent\t{}",
        room.unwrap_or("never_silent_long_enough".into())
    );
    println!("\nwithin_0.1s_of_a_jump\tcanceller_db\tshare_of_left_energy");
    let left = more.near[0].1 + more.near[1].1;
    for (name, row) in ["no", "yes"].iter().zip(more.near) {
        println!(
            "{name}\t{:.1}\t{:.0}",
            db(row.0, row.1),
            100.0 * row.1 / left.max(1.0)
        );
    }
    println!(
        "\njump\tcount\tbeat_agrees\toff_beat_ms_middle\toff_beat_ms_9_of_10\twithin_30ms_of_100"
    );
    for (kind, name) in ["one_block_given", "two_blocks_taken"].iter().enumerate() {
        let mut off = more.off[kind].clone();
        off.sort_by(f64::total_cmp);
        let at = |part: usize| off.get(off.len() * part / 10).copied().unwrap_or(-1.0);
        let within = off.iter().filter(|ms| **ms <= 30.0).count();
        let agree = &more.agree[kind];
        println!(
            "{name}\t{}\t{:.2}\t{:.0}\t{:.0}\t{:.0}",
            off.len(),
            agree.iter().sum::<f64>() / agree.len().max(1) as f64,
            at(5),
            at(9),
            100.0 * within as f64 / off.len().max(1) as f64
        );
    }
    println!("other_steps\t{}", more.other);
    println!("\nlooked_for_85_samples\tlooks\tzeros\trepeat");
    for (name, row) in ["at_a_block_given", "1s_later_control"]
        .iter()
        .zip(more.seen)
    {
        println!("{name}\t{}\t{}\t{}", row.0, row.1, row.2);
    }
    Ok(())
}
