//! The lamp's own voice taken out of a piece of its microphone that is over already.
//!
//! The canceller cleans as the sound comes: each 10 ms at once, by what came
//! before. Whoever reads a word that was said over the lamp needn't have it so
//! soon, and a piece that is over can be looked at both ways: what follows a
//! jump of the echo tells where it jumped, and the room just behind a moment
//! is as good a witness as the room just before it. What the speaker was given
//! is known to the sample. In three steps:
//!
//! 1. **Where the echo lies.** Microphone 2 jumps by whole blocks of its own
//!    (`pai_audio::place`). Each tenth of a second is matched with the speaker's
//!    sound, one way is laid through the matches ([`places`]), and then each
//!    jump's own moment is sought: where the echo of before and of behind
//!    leave the least together ([`instants`]).
//! 2. **The room,** anew for each moment, from 0.6 s before and behind it: seven
//!    frames of the speaker's sound fitted to the microphone in every
//!    frequency by least squares. A second time then, less by the frames in
//!    which somebody else is loud ([`echo_of`]).
//! 3. **What no room explains,** a loudspeaker's own distortion: as much as is
//!    usually left of the echo in a frequency is taken off by loudness.
//!
//! No model, nothing learned, no clock and no I/O. It costs a part of a second
//! of one core, and only where it is asked for.
use rustfft::{Fft, FftPlanner, num_complex::Complex64 as C};
use std::sync::Arc;

/// The microphone's rate, and what 10 ms have of it and of the speaker's sound at 24 kHz.
const CAPTURE_RATE: u32 = 16_000;
const CAPTURE_SAMPLES: usize = 160;
const RENDER_SAMPLES: usize = 240;

/// Sound to hand over: a piece of 2 s, and as much before it that the first of it has a room.
pub const SAMPLES: usize = 4 * CAPTURE_RATE as usize;

/// One look for the echo's place: every 100 ms, by 400 ms.
const LOOK: usize = 1_600;
const WIDE: usize = 6_400;
/// The echo is looked for from the moment the speaker was given its sound to 150 ms after it.
const SOONEST: usize = 0;
const LATEST: usize = 2_400;
const SIZE: usize = 1 << 14;
/// What a jump costs a way through the looks, in units of a look's own spread. A true place stands 20 to 40 of them out.
const JUMP_COST: f64 = 14.0;
/// The chip's own block, in capture samples: 256 at 48 kHz.
const STEP: f64 = 256.0 / 3.0;
/// How far around a jump its moment is sought: a look and a half each way.
const AROUND: usize = 4_000;

/// A frame of 64 ms, every 16 ms.
const WIN: usize = 1_024;
const HOP: usize = 256;
const BINS: usize = WIN / 2 + 1;
/// Frames of the speaker's sound fitted to one of the microphone's: five before it, its own, one behind.
const TAPS: usize = 7;
const AHEAD: usize = 1;
/// The first of the echo lies this much before the place found, which is its loudest.
const EARLY: f64 = 32.0;
/// A room is fitted for each eight frames, from 0.6 s before and behind their middle.
const EVERY: usize = 8;
const HALF: f64 = 0.6 * CAPTURE_RATE as f64 / HOP as f64;

/// `microphone` as it was heard, `speaker` what it was given over the same time, in blocks of 10 ms each: the
/// microphone without the lamp's own voice. As long as `microphone`; four seconds ([`SAMPLES`]) that end with the piece
/// are enough. Where the speaker was silent throughout, or the two aren't of one length, the microphone as it is.
pub fn clean(microphone: &[i16], speaker: &[i16]) -> Vec<i16> {
    let blocks = microphone.len() / CAPTURE_SAMPLES;
    let same = speaker.len() / RENDER_SAMPLES == blocks;
    if !same || blocks * CAPTURE_SAMPLES < WIDE || speaker.iter().all(|sample| *sample == 0) {
        return microphone.to_vec();
    }
    let n = blocks * CAPTURE_SAMPLES;
    let heard: Vec<f64> = microphone[..n]
        .iter()
        .map(|&sample| f64::from(sample) / 32_768.0)
        .collect();
    let given = at_the_microphones_rate(&speaker[..blocks * RENDER_SAMPLES]);
    let clean = cleaned(&heard, &given);
    let pcm = |sample: f64| (sample * 32_768.0).round().clamp(-32_768.0, 32_767.0) as i16;
    let mut out: Vec<i16> = clean.into_iter().map(pcm).collect();
    out.extend_from_slice(&microphone[n..]);
    out
}

fn cleaned(heard: &[f64], given: &[f64]) -> Vec<f64> {
    let frames = Frames::new();
    let (steps, usual) = steps(&places(heard, given));
    let mut each = every_sample(&steps, heard.len());
    let microphone = frames.of(heard);
    // The second time by the better echo of the first.
    for _ in 0..2 {
        let echo = echo_of(&microphone, &frames.of(&laid(given, &each, usual)));
        instants(heard, &frames.sound(&echo, heard.len()), &mut each);
    }
    let echo = echo_of(&microphone, &frames.of(&laid(given, &each, usual)));
    let left = without(&microphone, &echo);
    frames.sound(&left, heard.len())
}

/// 24 kHz to 16 kHz: two samples for three, through a filter that lets nothing over 8 kHz by.
fn at_the_microphones_rate(speaker: &[i16]) -> Vec<f64> {
    // On a grid of 48 kHz: the speaker's samples lie at every second of it, the microphone's at every third.
    const REACH: isize = 60;
    let filter: Vec<f64> = (-REACH..=REACH)
        .map(|k| {
            let x = std::f64::consts::PI * k as f64 / 3.0;
            let sinc = if k == 0 { 1.0 } else { x.sin() / x };
            let hann = 0.5 + 0.5 * (std::f64::consts::PI * k as f64 / (REACH + 1) as f64).cos();
            sinc * hann * 2.0 / 3.0
        })
        .collect();
    (0..speaker.len() / 3 * 2)
        .map(|n| {
            let at = n as isize * 3;
            let first = (at - REACH).div_euclid(2) + 1;
            (first..=(at + REACH) / 2)
                .filter_map(|m| {
                    let sample = *speaker.get(usize::try_from(m).ok()?)?;
                    Some(f64::from(sample) / 32_768.0 * filter[(at - 2 * m + REACH) as usize])
                })
                .sum()
        })
        .collect()
}

/// The samples from what the speaker was given to its echo, for each look.
fn places(heard: &[f64], given: &[f64]) -> Vec<f64> {
    let mut planner = FftPlanner::new();
    let (forward, back) = (
        planner.plan_fft_forward(SIZE),
        planner.plan_fft_inverse(SIZE),
    );
    let hertz = |bin: usize| bin.min(SIZE - bin) as f64 * f64::from(CAPTURE_RATE) / SIZE as f64;
    let looks: Vec<Vec<f64>> = (0..heard.len() / LOOK)
        .map(|look| {
            let from = (look * LOOK + LOOK / 2).saturating_sub(WIDE / 2);
            let to = heard.len().min(from + WIDE);
            // Both begin at `from - LATEST`, so an echo of `d` samples lies `d` further on in the microphone's.
            let mut a = vec![C::default(); SIZE];
            let mut b = a.clone();
            for at in from..to {
                a[at + LATEST - from].re = heard[at];
            }
            let mut loud = 0.0;
            for at in from.saturating_sub(LATEST)..to {
                b[at + LATEST - from].re = given[at];
                loud += given[at] * given[at];
            }
            if loud / ((to - from + LATEST) as f64) < 1e-6 {
                return vec![0.0; LATEST - SOONEST];
            }
            forward.process(&mut a);
            forward.process(&mut b);
            for (bin, (a, b)) in a.iter_mut().zip(&b).enumerate() {
                // Every tone counts alike, those of a voice alone.
                let cross = *a * b.conj();
                let voice = (200.0..4_000.0).contains(&hertz(bin)) && hertz(bin) > 200.0;
                *a = if voice {
                    cross / (cross.norm() + 1e-12)
                } else {
                    C::default()
                };
            }
            back.process(&mut a);
            let there: Vec<f64> = a[SOONEST..LATEST].iter().map(|x| x.re.abs()).collect();
            let mean = there.iter().sum::<f64>() / there.len() as f64;
            let spread = there.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / there.len() as f64;
            there.iter().map(|x| x / (spread.sqrt() + 1e-12)).collect()
        })
        .collect();
    // The best way through all looks: it slides by two samples a look, or pays for a jump.
    let wide = LATEST - SOONEST;
    let near = |at: usize| at.saturating_sub(2)..wide.min(at + 3);
    let mut best = looks[0].clone();
    let mut ways: Vec<(Vec<bool>, usize)> = Vec::with_capacity(looks.len());
    for look in &looks[1..] {
        let top = highest(&best, 0..wide);
        let jumped = best[top] - JUMP_COST;
        let (stays, next) = (0..wide)
            .map(|at| {
                let stay = best[near(at)].iter().copied().fold(f64::MIN, f64::max);
                (stay >= jumped, look[at] + stay.max(jumped))
            })
            .unzip();
        ways.push((stays, top));
        best = next;
    }
    let mut at = highest(&best, 0..wide);
    let mut path = vec![(SOONEST + at) as f64];
    for (look, (stays, top)) in ways.iter().enumerate().rev() {
        at = if stays[at] {
            highest(&looks[look], near(at))
        } else {
            *top
        };
        path.push((SOONEST + at) as f64);
    }
    path.reverse();
    path
}

/// The first of the highest in `within`.
fn highest(of: &[f64], within: std::ops::Range<usize>) -> usize {
    let first = within.start;
    within.fold(first, |top, at| if of[at] > of[top] { at } else { top })
}

fn median(of: &mut [f64]) -> f64 {
    let middle = of.len() / 2;
    let odd = of.len() % 2 == 1;
    let (below, &mut above, _) = of.select_nth_unstable_by(middle, f64::total_cmp);
    if odd {
        return above;
    }
    let under = below.iter().copied().fold(f64::MIN, f64::max);
    (under + above) / 2.0
}

/// How many of the chip's blocks the echo lies from its usual place, for each look; and that place.
fn steps(places: &[f64]) -> (Vec<f64>, f64) {
    let base = median(&mut places.to_vec());
    let mut steps: Vec<f64> = places
        .iter()
        .map(|at| ((at - base) / STEP).round_ties_even())
        .collect();
    let mut rest: Vec<f64> = places
        .iter()
        .zip(&steps)
        .map(|(at, step)| at - step * STEP)
        .collect();
    let usual = median(&mut rest);
    let mut at = 0;
    while at < steps.len() {
        let end = at
            + steps[at..]
                .iter()
                .take_while(|step| **step == steps[at])
                .count();
        // For two looks it is nowhere: the chip's shortest beat is thirty. It was matched wrongly.
        if at > 0 && end - at < 3 {
            let before = steps[at - 1];
            steps[at..end].fill(before);
        }
        at = end;
    }
    (steps, usual)
}

fn every_sample(steps: &[f64], n: usize) -> Vec<f64> {
    (0..n)
        .map(|at| steps[(at / LOOK).min(steps.len() - 1)])
        .collect()
}

/// The speaker's sound as late as its echo is, between two samples too.
fn laid(given: &[f64], steps: &[f64], usual: f64) -> Vec<f64> {
    let whole = |at: f64| given.get(at as usize).copied();
    (steps.iter().enumerate())
        .map(|(n, step)| {
            let at = n as f64 - (usual - EARLY + step * STEP);
            let (floor, part) = (at.floor(), at - at.floor());
            match (floor >= 0.0)
                .then(|| whole(floor).zip(whole(floor + 1.0)))
                .flatten()
            {
                Some((a, b)) => a * (1.0 - part) + b * part,
                None => 0.0,
            }
        })
        .collect()
}

/// Puts each jump where the echo reckoned before it and the one behind it leave the least of the microphone together.
fn instants(heard: &[f64], echo: &[f64], steps: &mut [f64]) {
    let n = heard.len();
    let was = steps.to_vec();
    let at = |of: isize| {
        usize::try_from(of)
            .ok()
            .and_then(|of| echo.get(of))
            .copied()
            .unwrap_or(0.0)
    };
    for jump in 1..n {
        if was[jump] == was[jump - 1] {
            continue;
        }
        let (from, to) = (jump.saturating_sub(AROUND), n.min(jump + AROUND));
        let by = ((was[jump] - was[jump - 1]) * STEP).round() as isize;
        // `echo` is the place's before up to the jump, and the one's behind from there on: the other half of each is moved.
        let left = |t: usize, before: bool| {
            let moves = if before == (t < jump) {
                0
            } else if before {
                by
            } else {
                -by
            };
            (heard[t] - at(t as isize + moves)).powi(2)
        };
        let behind: f64 = (from..to).map(|t| left(t, false)).sum();
        // Up to and with `t` by the place before, from `t` on by the one behind.
        let (mut before, mut rest, mut best, mut least) = (0.0, behind, from, f64::MAX);
        for t in from..to {
            before += left(t, true);
            if before + rest < least {
                (best, least) = (t, before + rest);
            }
            rest -= left(t, false);
        }
        if best > jump {
            steps[jump..best].fill(was[jump - 1]);
        } else {
            steps[best..jump].fill(was[jump]);
        }
    }
}

/// Sound in overlapping frames and back.
struct Frames {
    window: Vec<f64>,
    forward: Arc<dyn Fft<f64>>,
    back: Arc<dyn Fft<f64>>,
}

/// For each frequency its frames, one behind the other.
struct Spectrum {
    long: usize,
    bins: Vec<C>,
}

impl Spectrum {
    fn tone(&self, bin: usize) -> &[C] {
        &self.bins[bin * self.long..(bin + 1) * self.long]
    }
}

impl Frames {
    fn new() -> Self {
        let mut planner = FftPlanner::new();
        let turn = std::f64::consts::TAU / WIN as f64;
        Self {
            window: (0..WIN)
                .map(|k| 0.5 - 0.5 * (turn * k as f64).cos())
                .collect(),
            forward: planner.plan_fft_forward(WIN),
            back: planner.plan_fft_inverse(WIN),
        }
    }

    /// The first frame's middle is the first sample, and the last frame holds the last.
    fn of(&self, sound: &[f64]) -> Spectrum {
        let long = sound.len().div_ceil(HOP) + 1;
        let mut bins = vec![C::default(); long * BINS];
        let mut frame = vec![C::default(); WIN];
        for t in 0..long {
            for (k, slot) in frame.iter_mut().enumerate() {
                let at = (t * HOP + k)
                    .checked_sub(WIN / 2)
                    .and_then(|at| sound.get(at));
                // A full tone is 1 in its bin, however long the window.
                *slot = C::new(
                    at.map_or(0.0, |x| x * self.window[k] / (WIN / 2) as f64),
                    0.0,
                );
            }
            self.forward.process(&mut frame);
            for bin in 0..BINS {
                bins[bin * long + t] = frame[bin];
            }
        }
        Spectrum { long, bins }
    }

    fn sound(&self, of: &Spectrum, n: usize) -> Vec<f64> {
        let mut out = vec![0.0; n];
        let mut weight = vec![0.0; n];
        let mut frame = vec![C::default(); WIN];
        for t in 0..of.long {
            for bin in 0..BINS {
                let x = of.bins[bin * of.long + t];
                frame[bin] = x;
                if bin > 0 && bin < WIN / 2 {
                    frame[WIN - bin] = x.conj();
                }
            }
            self.back.process(&mut frame);
            for (k, x) in frame.iter().enumerate() {
                if let Some(at) = (t * HOP + k).checked_sub(WIN / 2).filter(|at| *at < n) {
                    out[at] += x.re / 2.0 * self.window[k];
                    weight[at] += self.window[k] * self.window[k];
                }
            }
        }
        out.iter()
            .zip(weight)
            .map(|(x, w)| if w > 1e-10 { x / w } else { 0.0 })
            .collect()
    }
}

/// How much of `microphone` is what the speaker was given, `given` laid where its echo is.
fn echo_of(microphone: &Spectrum, given: &Spectrum) -> Spectrum {
    let long = microphone.long;
    let mut echo = vec![C::default(); long * BINS];
    for (bin, out) in echo.chunks_exact_mut(long).enumerate() {
        let (heard, given) = (microphone.tone(bin), given.tone(bin));
        let beside = |t: usize, tap: usize| {
            (t + AHEAD)
                .checked_sub(tap)
                .and_then(|t| given.get(t))
                .copied()
                .unwrap_or_default()
        };
        let taps: Vec<[C; TAPS]> = (0..long)
            .map(|t| std::array::from_fn(|tap| beside(t, tap)))
            .collect();
        let mut weight = vec![1.0; long];
        // Up to each frame, what the fits of all before it add up to: a fit from `from` to `to` is one less the other.
        let mut sums = vec![Sums::default(); long + 1];
        for _ in 0..2 {
            for t in 0..long {
                let mut sum = sums[t];
                sum.add(&taps[t], heard[t], weight[t]);
                sums[t + 1] = sum;
            }
            for first in (0..long).step_by(EVERY) {
                let middle = first as f64 + EVERY as f64 / 2.0;
                let from = (middle - HALF).min(long as f64 - 2.0 * HALF).max(0.0) as usize;
                let to = ((middle + HALF).max(2.0 * HALF) as usize).min(long);
                let (left, right) = sums[to].less(&sums[from]);
                let room = solved(left, right);
                for t in first..long.min(first + EVERY) {
                    out[t] = taps[t].iter().zip(&room).map(|(x, h)| x * h).sum();
                }
            }
            let rest: Vec<f64> = heard
                .iter()
                .zip(&*out)
                .map(|(m, e)| (m - e).norm_sqr())
                .collect();
            let usual = median(&mut rest.clone());
            for (weight, rest) in weight.iter_mut().zip(rest) {
                *weight = 1.0 / (rest + usual + 1e-10);
            }
        }
    }
    Spectrum { long, bins: echo }
}

/// What a fit is made of: each frame of the speaker's sound with each other, and with the microphone's.
#[derive(Clone, Copy, Default)]
struct Sums {
    pairs: [[C; TAPS]; TAPS],
    heard: [C; TAPS],
}

impl Sums {
    fn add(&mut self, taps: &[C; TAPS], heard: C, weight: f64) {
        for a in 0..TAPS {
            let x = taps[a].conj() * weight;
            self.heard[a] += x * heard;
            for (sum, tap) in self.pairs[a].iter_mut().zip(taps).skip(a) {
                *sum += x * tap;
            }
        }
    }

    /// The two sides of the fit since `before`, a thousandth of its size on the diagonal: a tone that was hardly played has a room too.
    fn less(&self, before: &Self) -> ([[C; TAPS]; TAPS], [C; TAPS]) {
        let pair = |a: usize, b: usize| self.pairs[a][b] - before.pairs[a][b];
        // Only one half was added up: the other is its mirror.
        let both = |a: usize, b: usize| {
            if a <= b {
                pair(a, b)
            } else {
                pair(b, a).conj()
            }
        };
        let mut left: [[C; TAPS]; TAPS] =
            std::array::from_fn(|a| std::array::from_fn(|b| both(a, b)));
        let size = (0..TAPS).map(|a| left[a][a].re).sum::<f64>() / TAPS as f64;
        for (a, row) in left.iter_mut().enumerate() {
            row[a] += 1e-3 * size + 1e-9;
        }
        (
            left,
            std::array::from_fn(|a| self.heard[a] - before.heard[a]),
        )
    }
}

/// `left * x = right`, where `left` is its own mirror and its diagonal is over nothing, so no row need be changed for another.
fn solved(mut left: [[C; TAPS]; TAPS], mut right: [C; TAPS]) -> [C; TAPS] {
    for row in 0..TAPS {
        let (known, known_right) = (left[row], right[row]);
        for under in row + 1..TAPS {
            let by = left[under][row] / known[row];
            for (cell, above) in left[under].iter_mut().zip(known).skip(row) {
                *cell -= by * above;
            }
            right[under] -= by * known_right;
        }
    }
    for row in (0..TAPS).rev() {
        let known: C = (row + 1..TAPS)
            .map(|column| left[row][column] * right[column])
            .sum();
        right[row] = (right[row] - known) / left[row][row];
    }
    right
}

/// The microphone less the echo, and less what is usually left of an echo as loud: a twentieth of it stays at the least, so
/// that nothing rings.
fn without(microphone: &Spectrum, echo: &Spectrum) -> Spectrum {
    let long = microphone.long;
    let mut bins = Vec::with_capacity(microphone.bins.len());
    for bin in 0..BINS {
        let pairs = microphone.tone(bin).iter().zip(echo.tone(bin));
        let rest: Vec<(C, f64)> = pairs.map(|(m, e)| (m - e, e.norm_sqr())).collect();
        let stays = median(
            &mut rest
                .iter()
                .map(|(r, e)| r.norm_sqr() / (e + 1e-9))
                .collect::<Vec<_>>(),
        );
        bins.extend(rest.iter().map(|(r, e)| {
            r * (1.0 - stays * e / (r.norm_sqr() + 1e-10))
                .clamp(0.05, 1.0)
                .sqrt()
        }));
    }
    Spectrum { long, bins }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noise of its own making, the same each time.
    struct Chance(u64);

    impl Chance {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as f64 / f64::from(1u32 << 31) * 2.0 - 1.0
        }
    }

    fn power(of: &[f64]) -> f64 {
        of.iter().map(|x| x * x).sum::<f64>() / of.len() as f64
    }

    fn floats(of: &[i16]) -> Vec<f64> {
        of.iter().map(|x| f64::from(*x) / 32_768.0).collect()
    }

    /// Four seconds: what the speaker was given; its echo in a room, `late` samples later, 5.3 ms later still from 1.55 s on and 10.6 ms
    /// sooner from 2.95 s on; and somebody a quarter as loud at 3.3 s.
    fn scene(late: f64) -> (Vec<i16>, Vec<f64>, Vec<f64>) {
        let mut chance = Chance(7);
        // Loud and soft in turns as a voice is, a new sound every tenth of a second.
        let mut speaker = Vec::new();
        for _ in 0..40 {
            let loud = 2_000.0 + 5_000.0 * (chance.next() + 1.0);
            speaker.extend((0..2_400).map(|_| (chance.next() * loud) as i16));
        }
        let given = at_the_microphones_rate(&speaker);
        let mut room: Vec<f64> = (0..400)
            .map(|k| chance.next() * (-f64::from(k) / 90.0).exp())
            .collect();
        let size = power(&room).sqrt() * 20.0;
        room.iter_mut().for_each(|x| *x /= size);
        let step = |n: usize| {
            if n < 24_800 {
                0.0
            } else if n < 47_200 {
                1.0
            } else {
                -1.0
            }
        };
        let steps: Vec<f64> = (0..SAMPLES).map(step).collect();
        let late = laid(&given, &steps, late + EARLY);
        let echo: Vec<f64> = (0..SAMPLES)
            .map(|n| {
                room.iter()
                    .take(n + 1)
                    .enumerate()
                    .map(|(k, h)| h * late[n - k])
                    .sum()
            })
            .collect();
        let at = 52_800..57_600;
        let loud = (power(&echo[at.clone()]) / 6.0).sqrt();
        let theirs = |n: usize| {
            let t = n as f64 / f64::from(CAPTURE_RATE) * std::f64::consts::TAU;
            if at.contains(&n) {
                loud * ((210.0 * t).sin() + 0.5 * (630.0 * t).sin())
            } else {
                0.0
            }
        };
        (speaker, echo, (0..SAMPLES).map(theirs).collect())
    }

    fn pcm(of: impl Iterator<Item = f64>) -> Vec<i16> {
        of.map(|x| (x * 32_768.0).round() as i16).collect()
    }

    #[test]
    fn the_lamps_voice_goes_and_who_spoke_over_it_stays() {
        // How the two lie beside each other is the ring's and the card's to say: 106 ms, and 25.
        for late in [1_700.0, 400.0] {
            let (speaker, echo, theirs) = scene(late);
            let microphone = pcm(echo.iter().zip(&theirs).map(|(a, b)| a + b));
            let left = floats(&clean(&microphone, &speaker));
            assert_eq!(left.len(), microphone.len());
            // Through both jumps, too.
            let out = 10.0 * (power(&echo[8_000..52_000]) / power(&left[8_000..52_000])).log10();
            assert!(out > 15.0, "{out} dB");
            let at = 52_800..57_600;
            let wrong: Vec<f64> = left[at.clone()]
                .iter()
                .zip(&theirs[at.clone()])
                .map(|(a, b)| a - b)
                .collect();
            let theirs_over_it = 10.0 * (power(&theirs[at.clone()]) / power(&wrong)).log10();
            let before = 10.0 * (power(&theirs[at.clone()]) / power(&echo[at])).log10();
            assert!(
                theirs_over_it > 8.0 && before < -5.0,
                "{before} dB, and then {theirs_over_it}"
            );
        }
    }

    #[test]
    fn a_jump_is_found_to_the_hundredth_of_a_second() {
        let (speaker, echo, _) = scene(1_700.0);
        let given = at_the_microphones_rate(&speaker);
        let (steps, usual) = steps(&places(&echo, &given));
        let mut each = every_sample(&steps, echo.len());
        let frames = Frames::new();
        let microphone = frames.of(&echo);
        for _ in 0..2 {
            let reckoned = echo_of(&microphone, &frames.of(&laid(&given, &each, usual)));
            instants(&echo, &frames.sound(&reckoned, echo.len()), &mut each);
        }
        let jumps: Vec<(usize, f64)> = (1..each.len())
            .filter(|n| each[*n] != each[*n - 1])
            .map(|n| (n, each[n] - each[n - 1]))
            .collect();
        assert_eq!(
            jumps.iter().map(|jump| jump.1).collect::<Vec<_>>(),
            [1.0, -2.0]
        );
        assert!(
            jumps[0].0.abs_diff(24_800) < 160 && jumps[1].0.abs_diff(47_200) < 160,
            "{jumps:?}"
        );
    }

    /// Nothing to take out: not a sample is touched. So where the two don't belong together.
    #[test]
    fn where_the_lamp_was_silent_the_sound_stays_as_it_is() {
        let mut chance = Chance(3);
        let heard: Vec<i16> = (0..SAMPLES)
            .map(|_| (chance.next() * 3_000.0) as i16)
            .collect();
        assert_eq!(clean(&heard, &vec![0; SAMPLES / 2 * 3]), heard);
        assert_eq!(clean(&heard, &vec![900; SAMPLES]), heard);
        assert_eq!(clean(&heard[..800], &[900; 1_200]), heard[..800]);
        assert!(clean(&[], &[]).is_empty());
    }

    /// Sound that has nothing of the speaker's in it keeps what it was, but for a little.
    #[test]
    fn somebody_alone_is_left_alone() {
        let (speaker, _, theirs) = scene(1_700.0);
        let mut chance = Chance(9);
        let heard = pcm(theirs.iter().map(|x| x + chance.next() * 1e-3));
        let left = floats(&clean(&heard, &speaker));
        let at = 53_200..57_200;
        let kept = 10.0 * (power(&left[at.clone()]) / power(&theirs[at])).log10();
        assert!(kept > -1.5, "{kept} dB");
    }
}
