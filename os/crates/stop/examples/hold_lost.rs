//! COUNT ONLY, never to be joined. Where `mic2/over_voice` lets the lamp's own voice through in BURSTS: could `own` have shut
//! that door, and did the echo canceller's suppressor open it? Numbers only come out: no sound, no words.
//!
//!     cargo run --release -p pai-stop --example hold_lost -- FOLDER...
//!
//! FOLDER: `mic.raw` (16 kHz S16LE, before anything was taken out), `played.raw` (24 kHz, same start), `words.tsv` (name TAB from
//! TAB to, seconds; may be empty). EVERY row of `words.tsv` is counted as a "Stop": take calls by name out first.
//!
//! LAMP ALONE: pieces of 20 ms, the speaker given a sound, at least 8 s in, no word within 2 s before or 3 s behind.
//! BURST: such a piece, its microphone above the middle of its folder's, with under 6 dB taken off in `over_voice`.
//! INSIDE A "STOP": from its `from` to its `to`. SOFT: the word more than 6 dB under the lamp's own part in the raw microphone
//! (`word_ears`' measure, Sounds' bands), or not to be found there at all.
//!
//! The 20 ms pieces of table 1 and the burst itself compare microphone and output as they are, not shifted, as Sounds did.
//!
//!   1  taken off, dB of energy, in over_voice and in mic2/audio, all, outside bursts and in them; and the most ONE STRAIGHT
//!      FILTER could have (fitted afterwards, jumps lined up; on a plain copy of the speaker it reaches some 26 dB, no more)
//!   2  whose `own` calls the sound, block by block of 10 ms
//!   3  by band: what the canceller's linear filter took off (mic to `linear`), and what its suppressor took off behind that
//!      (`linear` to each sound). The canceller does not tell its echo ESTIMATE. A suppressor that takes next to nothing off
//!      while the lamp is alone has judged the echo far smaller than what is left.
//!   4  bursts within 0.1 s of a jump of the echo by a block or two of the chip, beside the other pieces
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES, Reference};
use pai_stop::behind;
use std::path::Path;

const RATE: usize = 16_000;
/// A piece of the count, and of the tracker's looks.
const PIECE: usize = RATE / 50;
const LOOKS: usize = RATE / 10;
const LAGS: usize = RATE / 4;
const OVER: usize = RATE / 5;
const NEAR: usize = RATE / 66;
const SECOND: usize = RATE;
const TAPS: usize = 1600;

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

/// How far the person lies over or under the lamp's own voice while they say the word, and that voice's level, both in dB.
/// `behind`'s cleaning parts the microphone in two: what it takes out is the lamp, what is left is the person and what it
/// could not take. The word is the loudest 0.4 s of what is left, from 0.2 s before its `from` to 0.8 s after its `to`;
/// what is left by itself is the middle 0.4 s of the 2 s before. No first: the word is nowhere twice over that, so how far
/// under the lamp it lies is not known, only that it is under what the cleaning leaves.
fn against(mic: &[i16], played: &[i16], from: usize, to: usize) -> (Option<f64>, f64) {
    const WORD: usize = 4 * RATE / 10;
    const ON: usize = RATE / 50;
    let end = to + 8 * RATE / 10;
    let heard = cut(mic, end, behind::SAMPLES);
    let left = behind::clean(&heard, &cut(played, end / 2 * 3, behind::SAMPLES / 2 * 3));
    let lamp: Vec<i16> = heard
        .iter()
        .zip(&left)
        .map(|(mic, left)| mic.saturating_sub(*left))
        .collect();
    // Where the word's `from` lies in the piece.
    let from = (behind::SAMPLES + from).saturating_sub(end);
    let first = from.saturating_sub(RATE / 5);
    let at = |start: &usize| power(&left[*start..*start + WORD]);
    let word = (first..=behind::SAMPLES - WORD)
        .step_by(ON)
        .max_by(|a, b| at(a).total_cmp(&at(b)))
        .unwrap_or(behind::SAMPLES - WORD);
    let mut before: Vec<f64> = (first.saturating_sub(2 * RATE)..first.saturating_sub(WORD))
        .step_by(ON)
        .map(|start| at(&start))
        .collect();
    before.sort_by(f64::total_cmp);
    let floor = before.get(before.len() / 2).copied().unwrap_or(0.0);
    let own = db(power(&lamp[word..word + WORD]));
    let person = (at(&word) > 2.0 * floor).then(|| db(at(&word) - floor) - own);
    (person, own)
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

/// How many samples `late` runs behind `early`, by where they are most alike.
fn behind_by(early: &[i16], late: &[i16]) -> usize {
    let from = (10 * RATE).min(early.len() / 2);
    let to = (from + 20 * RATE).min(early.len().saturating_sub(400));
    (0..320)
        .max_by_key(|k| {
            (from..to)
                .map(|n| i64::from(early[n]) * i64::from(late.get(n + k).copied().unwrap_or(0)))
                .sum::<i64>()
        })
        .unwrap_or(0)
}

fn energy(sound: &[i16]) -> f64 {
    sound.iter().map(|s| f64::from(*s) * f64::from(*s)).sum()
}

#[derive(Default)]
struct Group {
    pieces: u64,
    came: f64,
    over: f64,
    audio: f64,
    filter_came: f64,
    filter_left: f64,
    /// blocks by own: the lamp's, somebody's, not known.
    own: [u64; 3],
    /// by band: microphone, linear, over_voice, mic2/audio, laid on one another.
    band: [[f64; 4]; 4],
    near_jump: u64,
}

const OUTSIDE: usize = 0;
const BURSTS: usize = 1;
const STOP: usize = 2;
const SOFT: usize = 3;

fn main() -> Result<(), String> {
    let mut groups: [Group; 4] = Default::default();
    // words, and those of them that own calls the lamp's in most of their blocks: not soft, soft.
    let mut words_in = [(0_u64, 0_u64); 2];
    for folder in std::env::args().skip(1) {
        let path = Path::new(&folder);
        let (mic, played) = (
            samples(&path.join("mic.raw")),
            samples(&path.join("played.raw")),
        );
        let rows = std::fs::read_to_string(path.join("words.tsv")).map_err(|e| e.to_string())?;
        let mut words = Vec::new();
        for row in rows.lines().filter(|row| !row.is_empty()) {
            let mut fields = row.split('\t').skip(1);
            let mut second = || {
                let field = fields.next().and_then(|f| f.trim().parse::<f64>().ok());
                field
                    .map(|s| (s * RATE as f64) as usize)
                    .ok_or("words.tsv: name, from, to")
            };
            words.push((second()?, second()?));
        }

        let mut echo = EchoProcessor::with_reference(false, Reference::Steady)
            .with_over_voice()
            .with_linear_output();
        let (mut over, mut audio, mut linear, mut own) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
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
            audio.extend(left);
            linear.extend(echo.linear().copied().unwrap_or([0; CAPTURE_SAMPLES]));
            own.push(echo.whose());
        }
        // `linear` is one block of the canceller's behind the microphone, and each output one behind `linear`. The second is
        // measured, as the two are alike; the first is taken to be the same, as the microphone is not much like `linear`.
        let cut_late = behind_by(&linear, &audio);
        let heard_late = cut_late;
        println!(
            "laid_on\t{cut_late}\t{}",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("-")
        );
        let whose = |group: &mut Group, from: usize, to: usize| {
            for own in own
                .iter()
                .take(to.div_ceil(CAPTURE_SAMPLES))
                .skip(from / CAPTURE_SAMPLES)
            {
                group.own[match own {
                    Some(true) => 0,
                    Some(false) => 1,
                    None => 2,
                }] += 1;
            }
        };

        // Inside each "Stop", soft ones apart.
        for &(from, to) in &words {
            let (person, _) = against(&mic, &played, from, to);
            let soft = person.is_none_or(|db| db < -6.0);
            let group = if soft { SOFT } else { STOP };
            groups[group].pieces += 1;
            whose(&mut groups[group], from, to);
            let blocks = &own[from / CAPTURE_SAMPLES..own.len().min(to.div_ceil(CAPTURE_SAMPLES))];
            let lamps = blocks.iter().filter(|own| **own == Some(true)).count();
            words_in[usize::from(soft)].0 += 1;
            words_in[usize::from(soft)].1 += u64::from(2 * lamps > blocks.len());
        }

        // The echo's place, look by look, and its jumps.
        let given: Vec<f64> = down(&played);
        let sharp = |sound: &[f64]| -> Vec<f64> {
            let before = std::iter::once(0.0).chain(sound.iter().copied());
            sound
                .iter()
                .zip(before)
                .map(|(s, b)| s - 0.97 * b)
                .collect()
        };
        let (sharp_given, sharp_heard) = (
            sharp(&given),
            sharp(&mic.iter().map(|s| f64::from(*s)).collect::<Vec<f64>>()),
        );
        let sounds = |at: usize, len: usize| {
            (played.get(at * 3 / 2..(at + len) * 3 / 2)).is_some_and(|p| p.iter().any(|s| *s != 0))
        };
        let mut track = Track::default();
        let mut lags: Vec<Option<usize>> = Vec::new();
        for n in 0..over.len() / LOOKS {
            let at = n * LOOKS;
            let there = sounds(at, LOOKS)
                && at >= LAGS
                && at + OVER <= sharp_heard.len().min(sharp_given.len());
            lags.push(if there {
                track.look(&sharp_heard, &sharp_given, at)
            } else {
                None
            });
        }
        let mut held = lags.iter().flatten().next().copied().unwrap_or(0);
        let mut place: Vec<usize> = lags
            .iter()
            .flat_map(|lag| {
                held = lag.unwrap_or(held);
                std::iter::repeat_n(held, LOOKS)
            })
            .collect();
        let mut near = vec![false; over.len() / PIECE + 1];
        let mut before: Option<usize> = None;
        for (n, &now) in lags.iter().enumerate() {
            let Some(new) = now else {
                continue;
            };
            let Some(old) = before.replace(new) else {
                continue;
            };
            let step = new.abs_diff(old);
            if !(55..=215).contains(&step) {
                continue;
            }
            let about = (n * LOOKS + OVER / 2).saturating_sub(LOOKS);
            let when = moment(&sharp_heard, &sharp_given, about, old, new);
            for (n, lag) in place
                .iter_mut()
                .enumerate()
                .take(when + RATE * 2 / 5)
                .skip(when.saturating_sub(RATE * 2 / 5))
            {
                *lag = if n < when { old } else { new };
            }
            for piece in near
                .iter_mut()
                .take((when + RATE / 10) / PIECE)
                .skip(when.saturating_sub(RATE / 10) / PIECE)
            {
                *piece = true;
            }
        }
        let laid: Vec<f64> = (0..place.len())
            .map(|n| {
                let at = n.checked_sub(place[n].saturating_sub(RATE / 100));
                at.and_then(|at| given.get(at)).copied().unwrap_or(0.0)
            })
            .collect();

        // The lamp alone, second by second.
        let end = over
            .len()
            .min(mic.len())
            .min(laid.len())
            .saturating_sub(640);
        let alone: Vec<usize> = (8 * RATE / PIECE..end / PIECE)
            .filter(|n| {
                let at = n * PIECE;
                sounds(at, PIECE)
                    && !words.iter().any(|(from, to)| {
                        at + PIECE > from.saturating_sub(2 * RATE) && at < to + 3 * RATE
                    })
            })
            .collect();
        let mut loud: Vec<f64> = alone
            .iter()
            .map(|n| energy(&mic[n * PIECE..(n + 1) * PIECE]))
            .collect();
        loud.sort_by(f64::total_cmp);
        let middle = loud.get(loud.len() / 2).copied().unwrap_or(0.0);
        let mut fitted: Option<(usize, Vec<f64>)> = None;
        for &n in &alone {
            let at = n * PIECE;
            let came = energy(&mic[at..at + PIECE]);
            let left = energy(&over[at..at + PIECE]);
            let burst = came > middle && 10.0 * (came.max(1.0) / left.max(1.0)).log10() < 6.0;
            let which = if burst { BURSTS } else { OUTSIDE };
            let group = &mut groups[which];
            group.pieces += 1;
            group.came += came;
            group.over += left;
            group.audio += energy(&audio[at..at + PIECE]);
            group.near_jump += u64::from(near[n]);
            whose(group, at, at + PIECE);
            let second = at / SECOND;
            if fitted.as_ref().is_none_or(|f| f.0 != second)
                && (second + 1) * SECOND <= mic.len().min(laid.len())
            {
                let (_, rest) = best(&mic, &laid, second * SECOND);
                if rest.iter().any(|s| !s.is_finite()) {
                    return Err(format!(
                        "{folder}: the straight filter came out without a number"
                    ));
                }
                fitted = Some((second, rest));
            }
            if let Some((fit, rest)) = &fitted
                && *fit == second
            {
                let from = at - second * SECOND;
                group.filter_came += came;
                group.filter_left += rest[from..from + PIECE].iter().map(|s| s * s).sum::<f64>();
            }
            let float = |sound: &[i16], from: usize| -> Vec<f64> {
                (from..from + PIECE)
                    .map(|n| f64::from(sound.get(n).copied().unwrap_or(0)))
                    .collect()
            };
            let laid_on = [
                float(&mic, at),
                float(&linear, at + heard_late),
                float(&over, at + heard_late + cut_late),
                float(&audio, at + heard_late + cut_late),
            ];
            for (kept, sound) in group.band.iter_mut().zip(laid_on) {
                for (kept, here) in kept.iter_mut().zip(bands(&sound)) {
                    *kept += here;
                }
            }
        }
    }

    let off = |came: f64, left: f64| 10.0 * (came.max(1.0) / left.max(1.0)).log10();
    let (out, burst) = (&groups[OUTSIDE], &groups[BURSTS]);
    let share = |part: f64, rest: f64| 100.0 * part / (part + rest).max(1.0);
    println!(
        "lamp_alone_pieces\t{}\tbursts_of_100\t{:.1}\tof_all_left_in_over_voice\t{:.0}\tin_mic2_audio\t{:.0}",
        out.pieces + burst.pieces,
        share(burst.pieces as f64, out.pieces as f64),
        share(burst.over, out.over),
        share(burst.audio, out.audio)
    );
    println!("\n1_taken_off_db\tall\toutside\tbursts");
    type Of = fn(&Group) -> (f64, f64);
    let sounds: [(&str, Of); 3] = [
        ("over_voice", |g| (g.came, g.over)),
        ("mic2_audio", |g| (g.came, g.audio)),
        ("straight_filter_best", |g| (g.filter_came, g.filter_left)),
    ];
    for (name, of) in sounds {
        let ((a, b), (c, d)) = (of(out), of(burst));
        println!(
            "{name}\t{:.1}\t{:.1}\t{:.1}",
            off(a + c, b + d),
            off(a, b),
            off(c, d)
        );
    }
    println!("\n2_own_says_of_100_blocks\tlamps\tsomebodys\tnot_known\tblocks");
    let names = [
        "lamp_alone_outside",
        "lamp_alone_bursts",
        "inside_stop",
        "inside_soft_stop",
    ];
    for (name, group) in names.iter().zip(&groups) {
        let all: u64 = group.own.iter().sum();
        let part = |n: u64| 100.0 * n as f64 / all.max(1) as f64;
        println!(
            "{name}\t{:.0}\t{:.0}\t{:.0}\t{all}",
            part(group.own[0]),
            part(group.own[1]),
            part(group.own[2])
        );
    }
    println!(
        "stops\t{}\tmostly_the_lamps\t{}\tsoft_stops\t{}\tmostly_the_lamps\t{}",
        words_in[0].0, words_in[0].1, words_in[1].0, words_in[1].1
    );
    println!("\n3_taken_off_db_by_band\t0-1kHz\t1-2kHz\t2-4kHz\t4-8kHz");
    for (what, from, to) in [
        ("linear_filter", 0, 1),
        ("suppressor_over_voice", 1, 2),
        ("suppressor_mic2_audio", 1, 3),
    ] {
        for (where_, group) in [("outside", out), ("bursts", burst)] {
            let by: Vec<String> = (group.band[from].iter().zip(group.band[to]))
                .map(|(came, left)| format!("{:.1}", off(*came, left)))
                .collect();
            println!("{what}_{where_}\t{}", by.join("\t"));
        }
    }
    println!(
        "\n4_within_0.1s_of_a_jump_of_100\tbursts\t{:.0}\toutside\t{:.0}",
        100.0 * burst.near_jump as f64 / burst.pieces.max(1) as f64,
        100.0 * out.near_jump as f64 / out.pieces.max(1) as f64
    );
    Ok(())
}
