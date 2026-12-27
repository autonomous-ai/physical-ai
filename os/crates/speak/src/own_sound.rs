//! The lamp's sounds with no words: "hm?" to a tap on its head, the breath it falls asleep with, and the ring before
//! the words of what somebody set. Made here, the same every time.
use pai_msgs::{OwnSound, Ring};

/// The samples of `sound`, 24 kHz, one channel.
pub fn samples(sound: OwnSound) -> Vec<i16> {
    match sound {
        OwnSound::Hm => hum(DBFS),
        OwnSound::Breath => breath(DBFS),
    }
}

/// Speaker samples a second.
pub const RATE: u32 = 24_000;
/// Samples in one speaker chunk.
pub const CHUNK: usize = 240;
/// The two tones, the second a major third above the first, as a voice
/// rises on a question. Their overtones carry them on a small speaker.
pub const TONES_HZ: [f64; 2] = [330.0, 415.0];
/// How long each tone lasts, and the breath between them.
pub const TONE_MS: [u32; 2] = [110, 160];
pub const BETWEEN_MS: u32 = 30;
/// Each tone glides up this much across its length: a hum, not a beep.
pub const GLIDE: f64 = 0.04;
/// Fade in and out of each tone, so neither starts or ends with a click.
pub const FADE_MS: u32 = 25;
/// How loud while it sounds, as RMS.
pub const DBFS: f64 = OwnSound::DBFS;
/// The hum at `dbfs` RMS while it sounds: a whole number of chunks, zero
/// after the end of the sound.
pub fn hum(dbfs: f64) -> Vec<i16> {
    // A fundamental with two soft overtones, scaled so that a steady stretch
    // of it has the asked-for RMS.
    const OVERTONES: [f64; 3] = [1.0, 0.35, 0.12];
    let power: f64 = OVERTONES.iter().map(|a| a * a / 2.0).sum();
    let amplitude = 32_767.0 * 10f64.powf(dbfs / 20.0) / power.sqrt();
    let samples_of = |ms: u32| (RATE * ms / 1_000) as usize;
    let fade = samples_of(FADE_MS);
    let mut samples = Vec::new();
    for (index, (hertz, ms)) in TONES_HZ.iter().zip(TONE_MS).enumerate() {
        if index > 0 {
            samples.resize(samples.len() + samples_of(BETWEEN_MS), 0);
        }
        let length = samples_of(ms);
        let mut phase = 0.0_f64;
        for n in 0..length {
            let edge = n.min(length - 1 - n);
            let gain = if edge < fade {
                0.5 - 0.5 * (std::f64::consts::PI * edge as f64 / fade as f64).cos()
            } else {
                1.0
            };
            let pitch = hertz * (1.0 + GLIDE * n as f64 / length as f64);
            phase += 2.0 * std::f64::consts::PI * pitch / f64::from(RATE);
            let value: f64 = OVERTONES
                .iter()
                .enumerate()
                .map(|(k, a)| a * ((k + 1) as f64 * phase).sin())
                .sum();
            samples.push((amplitude * gain * value).round() as i16);
        }
    }
    samples.resize(samples.len().div_ceil(CHUNK) * CHUNK, 0);
    samples
}

/// The falling breath as a hand's sleep settles (#1362): a sigh, an exhale
/// whose breathy noise darkens as it fades, with a faint hum under it
/// falling from [`SIGH_HZ`]'s first to its second, so a small speaker
/// carries it as a creature's and not as a hiss. Never a tone that stands
/// alone: a breath, not a beep.
pub const BREATH_MS: u32 = OwnSound::BREATH_MS;
/// It comes in over this, then fades over the rest.
pub const BREATH_IN_MS: u32 = 120;
/// The hum under it, falling a fourth, as a voice falls settling down.
pub const SIGH_HZ: [f64; 2] = [247.0, 185.0];
/// Where the breathy noise is brightest at its start, and its end.
pub const BREATH_BRIGHT_HZ: [f64; 2] = [1_400.0, 350.0];
/// The hum's share of the sound, by amplitude: under the breath.
const SIGH_SHARE: f64 = 0.35;

/// The sigh at `dbfs` RMS over its loudest tenth of a second: a whole
/// number of chunks, zero after the end of the sound. The same every time.
pub fn breath(dbfs: f64) -> Vec<i16> {
    let length = (RATE * BREATH_MS / 1_000) as usize;
    let rise = (RATE * BREATH_IN_MS / 1_000) as usize;
    // A small fixed noise source (xorshift), so the sound is the same
    // every time and a test can hold it.
    let mut state: u32 = 0x9E37_79B9;
    let mut noise = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f64::from(state) / f64::from(u32::MAX) * 2.0 - 1.0
    };
    let mut shaped = Vec::with_capacity(length);
    let (mut low, mut phase) = (0.0_f64, 0.0_f64);
    for n in 0..length {
        let along = n as f64 / length as f64;
        // In fast, out slowly, as breath leaves.
        let gain = if n < rise {
            0.5 - 0.5 * (std::f64::consts::PI * n as f64 / rise as f64).cos()
        } else {
            let out = (n - rise) as f64 / (length - rise) as f64;
            (1.0 - out).powi(2)
        };
        // The noise through a one-pole low-pass whose corner falls.
        let corner = BREATH_BRIGHT_HZ[0] * (BREATH_BRIGHT_HZ[1] / BREATH_BRIGHT_HZ[0]).powf(along);
        let pole = (-2.0 * std::f64::consts::PI * corner / f64::from(RATE)).exp();
        low = (1.0 - pole) * noise() + pole * low;
        let pitch = SIGH_HZ[0] * (SIGH_HZ[1] / SIGH_HZ[0]).powf(along);
        phase += 2.0 * std::f64::consts::PI * pitch / f64::from(RATE);
        shaped.push(gain * ((1.0 - SIGH_SHARE) * low + SIGH_SHARE * phase.sin()));
    }
    // Scaled so that its loudest tenth of a second has the asked-for RMS.
    let window = (RATE / 10) as usize;
    let loudest = (0..=length - window)
        .step_by(CHUNK)
        .map(|start| {
            let sum: f64 = shaped[start..start + window].iter().map(|v| v * v).sum();
            (sum / window as f64).sqrt()
        })
        .fold(0.0_f64, f64::max);
    let scale = 32_767.0 * 10f64.powf(dbfs / 20.0) / loudest;
    let mut samples: Vec<i16> = shaped
        .iter()
        .map(|value| (value * scale).round() as i16)
        .collect();
    samples.resize(length.div_ceil(CHUNK) * CHUNK, 0);
    samples
}

/// A ring, and where each telling of it ends: it may end early at any of these places, and at no other.
pub struct Rung {
    pub samples: Vec<i16>,
    pub ends: Vec<u64>,
}

/// How soft a wake-up call begins: hardly there.
const WAKES_FROM_DBFS: f64 = -42.0;
/// It has grown to the full after this long, and rings on for as long as one more telling.
const GROWS_S: f64 = 30.0;
/// From one telling to the next, at its beginning and once it has grown.
const APART_S: [f64; 2] = [5.0, 2.4];

/// The samples of `ring`, 24 kHz, one channel.
pub fn ring(ring: Ring) -> Rung {
    let mut rung = Rung {
        samples: Vec::new(),
        ends: Vec::new(),
    };
    let mut at_s = 0.0;
    loop {
        let grown = match ring {
            Ring::Timer => 1.0,
            Ring::WakeUp => (at_s / GROWS_S).min(1.0),
        };
        let dbfs = WAKES_FROM_DBFS + (DBFS - WAKES_FROM_DBFS) * grown;
        rung.samples.extend(as_loud_as(&telling(grown), dbfs));
        rung.ends.push(rung.samples.len() as u64);
        if grown >= 1.0 {
            return rung;
        }
        at_s += APART_S[0] + (APART_S[1] - APART_S[0]) * grown;
        let next = (at_s * f64::from(RATE)) as usize;
        rung.samples.resize(next.div_ceil(CHUNK) * CHUNK, 0);
    }
}

/// One telling of the ring: two warm notes, the second lower, as one calls somebody by name. `grown`, from 0 to 1: soft
/// ones have fewer overtones, as a voice has. Another ring is another function in its place.
fn telling(grown: f64) -> Vec<f64> {
    use std::f64::consts::{PI, TAU};
    /// When each begins, in seconds, how long it lasts, from what pitch to what, and how much it wavers.
    const NOTES: [[f64; 5]; 2] = [
        [0.0, 0.20, 587.0, 580.0, 0.0],
        [0.24, 0.42, 494.0, 488.0, 0.006],
    ];
    let rate = f64::from(RATE);
    let bright = 0.4 + 0.6 * grown;
    let mut told = vec![0.0; (RATE as usize * 4 / 5).div_ceil(CHUNK) * CHUNK];
    for [begins_s, lasts_s, from_hz, to_hz, wavers] in NOTES {
        let (first, length) = ((begins_s * rate) as usize, (lasts_s * rate) as usize);
        let edge = |within_s: f64, n: usize| {
            let share = n as f64 / (within_s * rate);
            0.5 - 0.5 * (PI * share.min(1.0)).cos()
        };
        let mut phase = 0.0_f64;
        for (n, sample) in told[first..first + length].iter_mut().enumerate() {
            let along = n as f64 / length as f64;
            let waver = 1.0 + wavers * along * (TAU * 5.2 * n as f64 / rate).sin();
            phase += TAU * from_hz * (to_hz / from_hz).powf(along) * waver / rate;
            let gain = edge(0.04, n) * edge(0.11, length - 1 - n);
            for (k, loud) in [1.0, 0.35 * bright, 0.12 * bright, 0.05 * bright]
                .into_iter()
                .enumerate()
            {
                *sample += gain * loud * ((k + 1) as f64 * phase).sin();
            }
        }
    }
    told
}

/// `sound` with `dbfs` RMS over its loudest tenth of a second.
fn as_loud_as(sound: &[f64], dbfs: f64) -> Vec<i16> {
    let window = (RATE / 10) as usize;
    let power = |start: usize| {
        let sum: f64 = sound[start..start + window].iter().map(|v| v * v).sum();
        sum / window as f64
    };
    let starts = (0..=sound.len() - window).step_by(CHUNK);
    let loudest = starts.map(power).fold(0.0_f64, f64::max).sqrt();
    let scale = 32_767.0 * 10f64.powf(dbfs / 20.0) / loudest;
    (sound.iter().map(|value| (value * scale).round() as i16)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudest_dbfs(samples: &[i16]) -> f64 {
        let power = |part: &[i16]| {
            part.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / part.len() as f64
        };
        let parts = samples.windows((RATE / 10) as usize).step_by(CHUNK);
        20.0 * (parts.map(power).fold(0.0, f64::max).sqrt() / 32_767.0).log10()
    }

    /// Who waits for the end of the words counts on this.
    #[test]
    fn no_ring_is_longer_than_it_says() {
        for one in [Ring::Timer, Ring::WakeUp] {
            let most = one.at_most_s() * u64::from(RATE);
            assert!(ring(one).samples.len() as u64 <= most, "{one:?}");
        }
    }

    /// Short, as loud as its other sounds, and with no click at either end.
    #[test]
    fn a_timer_rings_once() {
        let rung = ring(Ring::Timer);
        assert_eq!(rung.ends, [rung.samples.len() as u64]);
        assert_eq!(rung.samples.len(), RATE as usize * 4 / 5);
        assert!((loudest_dbfs(&rung.samples) - DBFS).abs() < 0.1);
        assert_eq!((rung.samples[0], rung.samples.last()), (0, Some(&0)));
    }

    /// Each telling is louder than the one before and comes sooner, and each ends in silence.
    #[test]
    fn a_wake_up_call_grows_to_the_full() {
        let rung = ring(Ring::WakeUp);
        let mut from = 0;
        let mut told = Vec::new();
        for end in &rung.ends {
            let part = &rung.samples[from..*end as usize];
            assert_eq!(part.last(), Some(&0));
            told.push(loudest_dbfs(part));
            from = *end as usize;
        }
        assert!(told.is_sorted(), "{told:?}");
        assert!(
            (told[0] - WAKES_FROM_DBFS).abs() < 0.5 && (told.last().unwrap() - DBFS).abs() < 0.1
        );
        let apart: Vec<u64> = rung.ends.windows(2).map(|two| two[1] - two[0]).collect();
        assert!(apart.is_sorted_by(|a, b| a >= b), "{apart:?}");
        let lasts_s = rung.samples.len() as f64 / f64::from(RATE);
        assert!((GROWS_S..GROWS_S + 5.0).contains(&lasts_s), "{lasts_s}");
    }
}
