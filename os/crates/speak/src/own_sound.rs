//! The lamp's two sounds with no words: "hm?" to a tap on its head, and the breath it falls asleep
//! with. Made here, the same every time, and played as a recording is.
use pai_msgs::OwnSound;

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
/// How loud while it sounds, as RMS. The lamp-c0a4 hand trial found
/// -30 audible only at the lamp, -25 faint and -20 clear at the product
/// speaker level; the 23 October decision selects -20 (#849). The same
/// default feeds the sleep breath and other hums; that trial heard taps.
pub const DBFS: f64 = -20.0;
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
