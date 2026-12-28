//! A sound's name by both microphones: what the one in the head and the one in the base each make of the same two seconds, and only
//! what both hear counts (#13080, 29 Dec 2026). **On trial, wired to nothing:** `examples/names_by_both.rs` alone runs it, over
//! recordings, until it has been played beside a lamp.
//!
//! The model is CED small, as `sherpa-onnx` ships it, not in the repository. Of twenty everyday sounds played beside a lamp it named 9
//! right and 2 wrong by the base alone, 7 and 7 by the head alone, 11 and 2 by both (`tools/brain-counts/named_beside`). The whole of it was held against the
//! reference, `sherpa-onnx` 2.0.4 with the same file, over 55 pieces of two seconds: no likelihood differs by more than 0.00005.
use rustfft::{Fft, FftPlanner, num_complex::Complex};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::Arc};
use tract_onnx::prelude::*;

/// The model's own names in its order, one a line.
const NAMES: &str = include_str!("both_kinds.txt");
const BYTES: u64 = 86_829_382;
const SHA256: &str = "75f880efd4a3d3c4ca4011a83d7d35b00397597286f1217f0458342febafa392";
const FFT: usize = 512;
const HOP: usize = 160;
pub const MELS: usize = 64;
/// What it hears at once: two seconds. In one it names hardly anything.
pub const HEARS: usize = 2 * crate::RATE as usize;
const FRAMES: usize = HEARS / HOP;

/// What the model says of the room and the recording, or of any sound at all, and not which it is.
const NO_NAMES: [&str; 22] = [
    "Silence",
    "Inside, small room",
    "Inside, large room or hall",
    "Inside, public space",
    "Outside, urban or manmade",
    "Outside, rural or natural",
    "Reverberation",
    "Echo",
    "Noise",
    "Environmental noise",
    "Static",
    "Mains hum",
    "Distortion",
    "Sidetone",
    "Cacophony",
    "White noise",
    "Pink noise",
    "Throbbing",
    "Vibration",
    "Field recording",
    "Hum",
    "Sound effect",
];

/// Kaldi's filter bank as the reference sets it: windows of 32 ms each 10 ms, centered, a periodic Hann window, power, 64 bands from 0
/// to 8 kHz in steps of 1127 ln(1 + f / 700), and then decibels, none more than 120 under the loudest.
pub struct FrontEnd {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    bands: Vec<[f32; FFT / 2]>,
}

impl Default for FrontEnd {
    fn default() -> Self {
        let mel = |hz: f32| 1127.0 * (1.0 + hz / 700.0).ln();
        let step = mel(8_000.0) / (MELS + 1) as f32;
        let band = |n: usize| {
            let (left, middle, right) = (
                n as f32 * step,
                (n + 1) as f32 * step,
                (n + 2) as f32 * step,
            );
            std::array::from_fn(|bin| {
                let at = mel(bin as f32 * crate::RATE as f32 / FFT as f32);
                ((at - left) / (middle - left))
                    .min((right - at) / (right - middle))
                    .max(0.0)
            })
        };
        Self {
            fft: FftPlanner::new().plan_fft_forward(FFT),
            window: (0..FFT)
                .map(|n| (0.5 - 0.5 * (std::f64::consts::TAU * n as f64 / FFT as f64).cos()) as f32)
                .collect(),
            bands: (0..MELS).map(band).collect(),
        }
    }
}

impl FrontEnd {
    /// The bands of `sound`, one after another, each over all of its frames.
    pub fn features(&self, sound: &[f32]) -> Vec<f32> {
        let frames = (sound.len() + HOP / 2) / HOP;
        let mut out = vec![0.0; MELS * frames];
        let mut spectrum = vec![Complex::default(); FFT];
        let last = sound.len() as i64;
        for frame in 0..frames {
            let from = (frame * HOP + HOP / 2) as i64 - FFT as i64 / 2;
            for (n, (slot, by)) in spectrum.iter_mut().zip(&self.window).enumerate() {
                // Beyond its begin and its end it is mirrored.
                let mut at = from + n as i64;
                while at < 0 || at >= last {
                    at = if at < 0 { -at - 1 } else { 2 * last - 1 - at };
                }
                *slot = Complex::new(sound[at as usize] * by, 0.0);
            }
            self.fft.process(&mut spectrum);
            for (n, band) in self.bands.iter().enumerate() {
                let power = band.iter().zip(&spectrum).map(|(w, x)| w * x.norm_sqr());
                out[n * frames + frame] = 10.0 * power.sum::<f32>().max(1e-10).log10();
            }
        }
        let loudest = out.iter().copied().fold(f32::MIN_POSITIVE, f32::max);
        for band in &mut out {
            *band = band.max(loudest - 120.0);
        }
        out
    }
}

pub struct Model {
    plan: Arc<TypedRunnableModel>,
    front: FrontEnd,
}

impl Model {
    pub fn load(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let digest = Sha256::digest(&bytes);
        let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        if bytes.len() as u64 != BYTES || digest != SHA256 {
            return Err(format!("{} is another file", path.display()));
        }
        let plan = tract_onnx::onnx()
            .model_for_read(&mut bytes.as_slice())
            .and_then(|model| {
                model
                    .with_input_fact(0, f32::fact([1, MELS, FRAMES]).into())?
                    .into_optimized()?
                    .into_runnable()
            })
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Self {
            plan,
            front: FrontEnd::default(),
        })
    }

    /// How likely each kind is in `sound`, [`HEARS`] samples of it.
    pub fn hears(&self, sound: &[f32]) -> Result<Vec<f32>, String> {
        let features = self.front.features(sound);
        let input = Tensor::from_shape(&[1, MELS, FRAMES], &features).map_err(|e| e.to_string())?;
        let out = self
            .plan
            .run(tvec!(input.into()))
            .map_err(|error| error.to_string())?;
        let view = out[0]
            .to_plain_array_view::<f32>()
            .map_err(|error| error.to_string())?;
        if !view.iter().all(|x| x.is_finite()) {
            return Err("invalid classifier output".into());
        }
        Ok(view.iter().copied().collect())
    }
}

/// `sound` as loud as another: the model hears how loud a thing is, too.
pub fn lifted(sound: &[f32]) -> Vec<f32> {
    let peak = sound.iter().fold(0.0_f32, |peak, x| peak.max(x.abs()));
    let gain = (0.5 / peak.max(1e-6)).min(30.0);
    sound.iter().map(|x| x * gain).collect()
}

/// The kinds that both hear, likeliest first, each with how likely by both: the root of the one times the other. What one hears alone
/// is the lamp's motor in the base or what the head's board makes of a noise.
pub fn names(base: &[f32], head: &[f32]) -> Vec<(&'static str, f32)> {
    let both = base.iter().zip(head).map(|(a, b)| (a * b).sqrt());
    let mut named: Vec<_> = (NAMES.lines().zip(both))
        .filter(|(name, _)| !NO_NAMES.contains(name))
        .collect();
    named.sort_by(|a, b| b.1.total_cmp(&a.1));
    named
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, loud: f32) -> Vec<f32> {
        let turn = std::f32::consts::TAU * hz / crate::RATE as f32;
        (0..HEARS).map(|n| loud * (n as f32 * turn).sin()).collect()
    }

    #[test]
    fn a_tone_lies_in_its_own_band_in_every_frame() {
        let front = FrontEnd::default();
        for hz in [300.0, 1_000.0, 4_000.0] {
            let features = front.features(&tone(hz, 0.5));
            assert_eq!(features.len(), MELS * FRAMES);
            let mel = |hz: f32| 1127.0 * (1.0 + hz / 700.0).ln();
            let band = (mel(hz) / (mel(8_000.0) / (MELS + 1) as f32)) as usize;
            for frame in [0, 1, FRAMES / 2, FRAMES - 1] {
                let at = |n: usize| features[n * FRAMES + frame];
                let loudest = (0..MELS).max_by(|a, b| at(*a).total_cmp(&at(*b))).unwrap();
                assert!(
                    loudest.abs_diff(band) <= 1,
                    "{hz} {frame}: {loudest} for {band}"
                );
                assert!((0..MELS).all(|n| at(n) >= at(loudest) - 121.0));
            }
        }
        assert!(
            front
                .features(&vec![0.0; HEARS])
                .iter()
                .all(|x| *x == -100.0)
        );
    }

    #[test]
    fn a_soft_sound_is_heard_as_loud_as_another_and_silence_stays() {
        let peak = |sound: &[f32]| sound.iter().fold(0.0_f32, |peak, x| peak.max(x.abs()));
        for loud in [0.02, 0.2, 0.9] {
            assert!((peak(&lifted(&tone(400.0, loud))) - 0.5).abs() < 0.01);
        }
        assert!(
            peak(&lifted(&tone(400.0, 1e-4))) < 0.01,
            "thirty times at most"
        );
        assert_eq!(peak(&lifted(&[0.0; 9])), 0.0);
    }

    #[test]
    fn only_what_both_hear_has_a_name_and_the_room_has_none() {
        assert_eq!(NAMES.lines().count(), 527);
        let kinds = |of: &[(&str, f32)]| -> Vec<f32> {
            let sure = |name| {
                of.iter()
                    .find(|(kind, _)| *kind == name)
                    .map_or(0.001, |(_, sure)| *sure)
            };
            NAMES.lines().map(sure).collect()
        };
        let base = kinds(&[("Vehicle", 0.9), ("Knock", 0.4), ("Silence", 0.9)]);
        let head = kinds(&[("Frog", 0.9), ("Knock", 0.9), ("Silence", 0.9)]);
        let named = names(&base, &head);
        assert_eq!(named[0].0, "Knock");
        assert!(
            (named[0].1 - 0.6).abs() < 1e-6 && named[1].1 < 0.05,
            "{:?}",
            &named[..3]
        );
        for name in NO_NAMES {
            assert!(NAMES.lines().any(|kind| kind == name), "{name}");
            assert!(named.iter().all(|(kind, _)| *kind != name));
        }
    }
}
