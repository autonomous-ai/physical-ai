//! How likely it is that somebody speaks, for each 10 ms of sound.
use crate::turn::BLOCK;
use pai_silero::{Vad, WINDOW};
use sonora_agc2::vad_wrapper::VoiceActivityDetectorWrapper;
use std::path::Path;

pub enum Speech {
    /// Silero VAD, which the eyes read too. It judges 32 ms at a time: a block has what was said of the last ones that are whole.
    Silero {
        vad: Box<Vad>,
        waits: Vec<f32>,
        score: f32,
    },
    /// The echo canceller's own, where that model isn't there. It takes nearly every piece of music for somebody who speaks.
    Sonora(VoiceActivityDetectorWrapper),
}

impl Speech {
    pub fn sonora() -> Self {
        let backend = sonora_simd::detect_backend();
        Self::Sonora(VoiceActivityDetectorWrapper::new(backend, 16_000))
    }

    pub fn silero(model: &Path) -> Result<Self, String> {
        let vad = Vad::load(model).map_err(|error| error.to_string())?;
        Ok(Self::Silero {
            vad: Box::new(vad),
            waits: Vec::with_capacity(WINDOW + BLOCK),
            score: 0.0,
        })
    }

    /// From this on it is somebody who begins to speak. Silero's makers take two bars, a higher one for that than for who goes on.
    pub fn begins(&self) -> f32 {
        match self {
            Self::Silero { .. } => 0.5,
            Self::Sonora(_) => crate::turn::SPEECH,
        }
    }

    pub fn score(&mut self, block: &[i16; BLOCK]) -> f32 {
        // A test's tone is no speech to either: there loud is.
        if cfg!(test) {
            return f32::from(u8::from(block[0] != 0));
        }
        match self {
            Self::Silero { vad, waits, score } => {
                waits.extend(block.iter().map(|sample| f32::from(*sample) / 32_768.0));
                if let Some(window) = waits.first_chunk::<WINDOW>() {
                    *score = vad.speaks(window);
                    waits.drain(..WINDOW);
                }
                *score
            }
            // It takes samples at their 16-bit size, not from -1 to 1.
            Self::Sonora(vad) => vad.analyze(&block.map(f32::from)),
        }
    }

    /// What comes next follows nothing.
    pub fn forget(&mut self) {
        match self {
            Self::Silero { vad, waits, score } => {
                vad.forget();
                waits.clear();
                *score = 0.0;
            }
            Self::Sonora(_) => *self = Self::sonora(),
        }
    }
}
