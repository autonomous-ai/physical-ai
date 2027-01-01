//! COUNT ONLY, never to be joined. In the BURSTS, why does the canceller's running linear filter take next to nothing of the
//! lamp's own voice, where a filter fitted afterwards takes much? Numbers only come out: no sound, no words.
//!
//!     cargo run --release -p pai-stop --example hold_lost -- FOLDER...
//!
//! FOLDER: `mic.raw` (16 kHz S16LE, before anything was taken out), `played.raw` (24 kHz, same start), `words.tsv` (name TAB from
//! TAB to, seconds; may be empty). Words are only kept OUT of the count.
//!
//! LAMP ALONE: pieces of 20 ms, the speaker given a sound, at least 8 s in, no word within 2 s before or 3 s behind.
//! LOUD: the microphone above the middle of its folder's such pieces. BURST: loud, with under 6 dB taken off in `over_voice`.
//! START: a burst with no burst in the 100 ms before it. BESIDE IT, for each start, the loud piece of the same folder that is
//! no burst, has none in the 100 ms before it, and is nearest to it in loudness: the bursts are chosen loud, so only a piece
//! as loud tells what is the burst's own.
//!
//!   1  taken off, dB of energy: the two sounds, the running linear filter (`linear`), and one filter fitted by least squares:
//!      100 or 52 ms long, on the SAME second (it has seen what it is asked to take off) or on the 4 s BEFORE it (it has not; what it makes
//!      is slid to where it fits each quarter second, as the clocks slide past each other).
//!      The running filter is 52 ms. The speaker's sound is laid 10 ms before its echo, jumps lined up afterwards, for all four.
//!   2  the running filter before and after a start, beside the same times about the loud pieces; burst pieces not counted
//!      before or after
//!   3  at a start: the played level rose 6 dB, or began after 0.3 s of quiet; the canceller moved its own alignment in the
//!      second before (`internal_alignment_ms`; a restart by an overrun it does not show, and a replay has none); the levels
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES, Reference};
use std::path::Path;

const RATE: usize = 16_000;
/// A piece of the count, and of the tracker's looks.
const PIECE: usize = RATE / 50;
const LOOKS: usize = RATE / 10;
const LAGS: usize = RATE / 4;
const OVER: usize = RATE / 5;
const NEAR: usize = RATE / 66;
const SECOND: usize = RATE;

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
#[allow(clippy::needless_range_loop)]
fn best(mic: &[i16], given: &[f64], from: usize, long: usize, taps: usize) -> Vec<f64> {
    // Fitted over the window and the taps before it, the same span on both sides; measured over the window.
    let wanted: Vec<f64> = (0..long + taps)
        .map(|n| {
            (from + n)
                .checked_sub(taps)
                .and_then(|n| mic.get(n))
                .map_or(0.0, |s| f64::from(*s))
        })
        .collect();
    // The speaker's sound from taps before the window.
    let sound: Vec<f64> = (0..long + taps)
        .map(|n| {
            (from + n)
                .checked_sub(taps)
                .and_then(|n| given.get(n))
                .copied()
                .unwrap_or(0.0)
        })
        .collect();
    let (mut own, mut cross) = (vec![0.0; taps], vec![0.0; taps]);
    for lag in 0..taps {
        own[lag] = sound[lag..].iter().zip(&sound).map(|(a, b)| a * b).sum();
        cross[lag] = wanted[lag..].iter().zip(&sound).map(|(a, b)| a * b).sum();
    }
    // Levinson: the Toeplitz equations own * filter = cross. A little loading on the diagonal keeps them solvable through
    // silence and single tones.
    own[0] = own[0] * (1.0 + 1e-5) + 1.0;
    let mut filter = vec![0.0; taps];
    let mut ahead = vec![1.0];
    let mut error = own[0];
    filter[0] = cross[0] / error;
    for m in 1..taps {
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
    filter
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

/// What `filter` leaves of `mic[from..from + SECOND]`. With `slide`, what it makes is first slid by up to 8 samples, in
/// quarters, to where it fits each quarter second best: the speaker's and the microphone's clocks slide past each other, and a
/// filter fitted before knows nothing of it.
fn left_by(mic: &[i16], given: &[f64], from: usize, filter: &[f64], slide: bool) -> Vec<f64> {
    const MOST: usize = 9;
    let made: Vec<f64> = (0..SECOND + 2 * MOST)
        .map(|n| {
            let Some(n) = (from + n).checked_sub(MOST) else {
                return 0.0;
            };
            filter
                .iter()
                .enumerate()
                .map(|(t, f)| {
                    f * n
                        .checked_sub(t)
                        .and_then(|n| given.get(n))
                        .copied()
                        .unwrap_or(0.0)
                })
                .sum()
        })
        .collect();
    let wanted = |n: usize| mic.get(from + n).map_or(0.0, |s| f64::from(*s));
    let quarter = SECOND / 4;
    let mut left = Vec::with_capacity(SECOND);
    for first in (0..SECOND).step_by(quarter) {
        let at = |slid: f64| -> Vec<f64> {
            (first..first + quarter)
                .map(|n| {
                    let x = (n + MOST) as f64 - slid;
                    let (low, part) = (x.floor() as usize, x - x.floor());
                    wanted(n) - (made[low] * (1.0 - part) + made[low + 1] * part)
                })
                .collect()
        };
        let energy = |rest: &[f64]| rest.iter().map(|s| s * s).sum::<f64>();
        let best = if slide {
            (-32..=32)
                .map(|k| at(f64::from(k) / 4.0))
                .min_by(|a, b| energy(a).total_cmp(&energy(b)))
        } else {
            None
        };
        left.extend(best.unwrap_or_else(|| at(0.0)));
    }
    left
}

/// What a filter that has not seen the second is fitted on: the 4 s up to it. On 1 s alone a plain copy of the speaker
/// scored 16 dB where it scores 26: one second of a voice does not hold every frequency.
const PAST: usize = 4 * SECOND;
const TAPS_100: usize = 1600;
const TAPS_52: usize = 832;
const ROWS: [&str; 7] = [
    "over_voice",
    "mic2_audio",
    "linear_running",
    "fitted_100ms_same_second",
    "fitted_52ms_same_second",
    "fitted_100ms_4s_before",
    "fitted_52ms_4s_before",
];
/// Where the running filter is looked at about a start, in ms.
const ABOUT: [(isize, isize); 5] = [(-500, -300), (-300, -100), (0, 20), (100, 300), (300, 500)];

#[derive(Default)]
struct Sums {
    pieces: u64,
    /// for each row: what came and what was left.
    rows: [(f64, f64); 7],
}

#[derive(Default)]
struct Starts {
    count: u64,
    about: [(f64, f64); 5],
    rose: u64,
    moved: u64,
    played: Vec<f64>,
    peak: Vec<f64>,
}

fn main() -> Result<(), String> {
    // lamp alone: outside bursts, in bursts.
    let mut sums: [Sums; 2] = Default::default();
    // about the bursts' starts, and about the loud pieces beside them.
    let mut starts: [Starts; 2] = Default::default();
    let mut loud_pieces = 0_u64;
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
        let (mut over, mut audio, mut linear, mut aligned) =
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
            aligned.push(echo.internal_alignment_ms());
        }
        // `linear` is one block of the canceller's behind the microphone, and each output one behind `linear`.
        let heard_late = behind_by(&linear, &audio);
        println!(
            "laid_on\t{heard_late}\t{}",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("-")
        );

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
        }
        let laid: Vec<f64> = (0..place.len())
            .map(|n| {
                let at = n.checked_sub(place[n].saturating_sub(RATE / 100));
                at.and_then(|at| given.get(at)).copied().unwrap_or(0.0)
            })
            .collect();

        // The lamp alone: which pieces are loud, and which are bursts.
        let end = over
            .len()
            .min(mic.len())
            .min(laid.len())
            .saturating_sub(640)
            / PIECE;
        let alone: Vec<usize> = (8 * RATE / PIECE..end)
            .filter(|n| {
                let at = n * PIECE;
                sounds(at, PIECE)
                    && !words.iter().any(|(from, to)| {
                        at + PIECE > from.saturating_sub(2 * RATE) && at < to + 3 * RATE
                    })
            })
            .collect();
        let came = |n: usize| energy(&mic[n * PIECE..(n + 1) * PIECE]);
        let mut loud: Vec<f64> = alone.iter().map(|n| came(*n)).collect();
        loud.sort_by(f64::total_cmp);
        let middle = loud.get(loud.len() / 2).copied().unwrap_or(0.0);
        let mut burst = vec![false; end];
        for &n in &alone {
            let left = energy(&over[n * PIECE..(n + 1) * PIECE]);
            burst[n] = came(n) > middle && 10.0 * (came(n).max(1.0) / left.max(1.0)).log10() < 6.0;
        }
        let quiet_before = |n: usize| !burst[n.saturating_sub(5)..n].iter().any(|b| *b);
        let running = |n: usize| {
            let at = n * PIECE + heard_late;
            energy(linear.get(at..at + PIECE).unwrap_or(&[]))
        };

        // 1: second by second, each filter fitted on this second and on the one before.
        let mut second = usize::MAX;
        let mut rests: Vec<Option<Vec<f64>>> = Vec::new();
        for &n in &alone {
            let at = n * PIECE;
            if at / SECOND != second {
                second = at / SECOND;
                rests.clear();
                if second >= 4 && (second + 1) * SECOND <= mic.len().min(laid.len()) {
                    for (of, taps) in [
                        (second, TAPS_100),
                        (second, TAPS_52),
                        (second - 1, TAPS_100),
                        (second - 1, TAPS_52),
                    ] {
                        let long = if of == second { SECOND } else { PAST };
                        let filter = best(
                            &mic,
                            &laid,
                            (of * SECOND + SECOND).saturating_sub(long),
                            long,
                            taps,
                        );
                        let mut rest = left_by(&mic, &laid, second * SECOND, &filter, of != second);
                        if rest.iter().any(|s| !s.is_finite()) {
                            return Err(format!("{folder}: a filter came out without a number"));
                        }
                        // A fit takes a share of any noise of its own second with it: given back.
                        if of == second {
                            let back = (SECOND as f64 / (SECOND - taps) as f64).sqrt();
                            rest.iter_mut().for_each(|s| *s *= back);
                        }
                        rests.push(Some(rest));
                    }
                }
            }
            // Only where all four are there, so that all seven rows are of the same pieces.
            if rests.len() < 4 {
                continue;
            }
            let group = &mut sums[usize::from(burst[n])];
            group.pieces += 1;
            let from = at - second * SECOND;
            let left = [
                energy(&over[at..at + PIECE]),
                energy(&audio[at..at + PIECE]),
                running(n),
            ];
            let fitted = rests
                .iter()
                .flatten()
                .map(|rest| rest[from..from + PIECE].iter().map(|s| s * s).sum());
            for (row, left) in group.rows.iter_mut().zip(left.into_iter().chain(fitted)) {
                row.0 += came(n);
                row.1 += left;
            }
        }

        // 2 and 3: the bursts' starts, and beside each the loud piece that is nearest to it in loudness.
        let mut beside: Vec<(f64, usize)> = alone
            .iter()
            .filter(|n| !burst[**n] && came(**n) > middle && quiet_before(**n))
            .map(|n| (came(*n), *n))
            .collect();
        beside.sort_by(|a, b| a.0.total_cmp(&b.0));
        loud_pieces += beside.len() as u64;
        for &n in alone.iter().filter(|n| burst[**n] && quiet_before(**n)) {
            let above = beside
                .partition_point(|b| b.0 < came(n))
                .min(beside.len().saturating_sub(1));
            let below = above.saturating_sub(1);
            let Some(other) = [below, above]
                .iter()
                .filter_map(|k| beside.get(*k))
                .min_by(|a, b| (a.0 - came(n)).abs().total_cmp(&(b.0 - came(n)).abs()))
            else {
                continue;
            };
            for (kind, n) in [(0, n), (1, other.1)] {
                let row = &mut starts[kind];
                row.count += 1;
                for (kept, (from, to)) in row.about.iter_mut().zip(ABOUT) {
                    let piece = |ms: isize| n as isize + ms / 20;
                    for k in piece(from)..piece(to) {
                        let Ok(k) = usize::try_from(k) else {
                            continue;
                        };
                        // Before and after, what is a burst of its own is not counted.
                        if k >= end || (k != n && burst[k]) {
                            continue;
                        }
                        kept.0 += came(k);
                        kept.1 += running(k);
                    }
                }
                let at = n * PIECE;
                let level = |from: usize, to: usize| {
                    let part = &played[from * 3 / 2..played.len().min(to * 3 / 2)];
                    10.0 * (power(part).max(1.0) / (32_768.0 * 32_768.0)).log10()
                };
                let (now, then) = (
                    level(at - RATE / 10, at + PIECE),
                    level(at - 2 * RATE / 5, at - RATE / 10),
                );
                let began = (at - 2 * RATE / 5..at - RATE / 10)
                    .step_by(PIECE)
                    .any(|from| (0..15).all(|k| !sounds(from.saturating_sub(k * PIECE), PIECE)));
                row.rose += u64::from(now - then >= 6.0 || began);
                let block = at / CAPTURE_SAMPLES;
                let moved = aligned[block.saturating_sub(100)..=block.min(aligned.len() - 1)]
                    .windows(2)
                    .any(|w| w[0] != w[1]);
                row.moved += u64::from(moved);
                row.played.push(level(at, at + PIECE));
                let peak = mic[at..at + PIECE]
                    .iter()
                    .map(|s| s.unsigned_abs())
                    .max()
                    .unwrap_or(0);
                row.peak
                    .push(20.0 * (f64::from(peak).max(1.0) / 32_768.0).log10());
            }
        }
    }

    let off = |(came, left): (f64, f64)| 10.0 * (came.max(1.0) / left.max(1.0)).log10();
    let [out, burst] = &sums;
    let share = |part: f64, rest: f64| 100.0 * part / (part + rest).max(1.0);
    println!(
        "lamp_alone_pieces\t{}\tbursts_of_100\t{:.1}\tof_all_left_in_over_voice\t{:.0}\tloud_pieces_to_choose_beside\t{loud_pieces}",
        out.pieces + burst.pieces,
        share(burst.pieces as f64, out.pieces as f64),
        share(burst.rows[0].1, out.rows[0].1),
    );
    println!("\n1_taken_off_db\toutside\tbursts");
    for (n, name) in ROWS.iter().enumerate() {
        println!("{name}\t{:.1}\t{:.1}", off(out.rows[n]), off(burst.rows[n]));
    }
    println!(
        "\n2_running_filter_db_about_a_start\t-500..-300ms\t-300..-100ms\tat_it\t+100..300ms\t+300..500ms"
    );
    for (name, row) in ["burst_start", "loud_beside"].iter().zip(&starts) {
        let about: Vec<String> = row
            .about
            .iter()
            .map(|a| format!("{:.1}", off(*a)))
            .collect();
        println!("{name}\t{}", about.join("\t"));
    }
    println!(
        "\n3_at_a_start\tcount\trose_or_began_of_100\talignment_moved_of_100\tplayed_dbfs_middle\tmic_peak_dbfs_middle"
    );
    for (name, row) in ["burst_start", "loud_beside"].iter().zip(&mut starts) {
        row.played.sort_by(f64::total_cmp);
        row.peak.sort_by(f64::total_cmp);
        let part = |n: u64| 100.0 * n as f64 / row.count.max(1) as f64;
        println!(
            "{name}\t{}\t{:.0}\t{:.0}\t{:.1}\t{:.1}",
            row.count,
            part(row.rose),
            part(row.moved),
            row.played.get(row.played.len() / 2).copied().unwrap_or(0.0),
            row.peak.get(row.peak.len() / 2).copied().unwrap_or(0.0)
        );
    }
    Ok(())
}
