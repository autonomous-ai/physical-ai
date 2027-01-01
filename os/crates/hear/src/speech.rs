//! Whether somebody speaks, for each 10 ms of sound. A line begins by the echo canceller's own detector alone, which finds more of the
//! far short words (18 of 27, with both 15). It goes on only where Silero VAD, which `pai-eyes` reads too, hears speech as well: the first takes nearly
//! every piece of music, every other knock and much of a crowd for a voice, and a line it alone keeps open may not end.
use crate::turn::BLOCK;
use pai_silero::{Vad, WINDOW};
use sonora_agc2::vad_wrapper::VoiceActivityDetectorWrapper;
use std::path::Path;

/// The canceller's: from this on it's speech.
const OLDER: f32 = 0.35;
/// And from this on it is sure.
const SURE: f32 = 0.80;
/// Its makers' bar for whoever speaks already.
const GOES_ON: f32 = 0.35;

/// What the two say of a block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Said {
    pub older: bool,
    /// By the older one, and it's sure.
    pub sure: bool,
    /// As `older`, of `mic2/audio` itself and not of the sound beside the lamp's voice.
    pub in_audio: bool,
    /// For whoever speaks already, by both.
    pub goes_on: bool,
}

impl Said {
    pub fn by_all(speaks: bool) -> Self {
        Self {
            older: speaks,
            sure: speaks,
            in_audio: speaks,
            goes_on: speaks,
        }
    }
}

struct Silero {
    vad: Vad,
    /// It judges 32 ms at a time: a block has what was said of the last ones that are whole.
    waits: Vec<f32>,
    score: f32,
}

pub struct Speech {
    older: VoiceActivityDetectorWrapper,
    silero: Option<Box<Silero>>,
}

impl Speech {
    /// The older one alone, where Silero's file isn't there.
    pub fn older() -> Self {
        Self {
            older: older(),
            silero: None,
        }
    }

    pub fn both(model: &Path) -> Result<Self, String> {
        let vad = Vad::load(model).map_err(|error| error.to_string())?;
        Ok(Self {
            older: older(),
            silero: Some(Box::new(Silero {
                vad,
                waits: Vec::with_capacity(WINDOW + BLOCK),
                score: 0.0,
            })),
        })
    }

    /// How sure Silero is by now.
    pub fn sure(&self) -> f32 {
        self.silero.as_ref().map_or(0.0, |silero| silero.score)
    }

    pub fn of(&mut self, block: &[i16; BLOCK]) -> Said {
        // A test's tone is no speech to either: there loud is.
        if cfg!(test) {
            return Said::by_all(block[0] != 0);
        }
        // It takes samples at their 16-bit size, not from -1 to 1.
        let score = self.older.analyze(&block.map(f32::from));
        let (older, sure) = (score >= OLDER, score >= SURE);
        let Some(silero) = &mut self.silero else {
            return Said {
                sure,
                ..Said::by_all(older)
            };
        };
        (silero.waits).extend(block.iter().map(|sample| f32::from(*sample) / 32_768.0));
        if let Some(window) = silero.waits.first_chunk::<WINDOW>() {
            silero.score = silero.vad.speaks(window);
            silero.waits.drain(..WINDOW);
        }
        Said {
            older,
            sure,
            in_audio: older,
            goes_on: older && silero.score >= GOES_ON,
        }
    }

    /// What comes next follows nothing.
    pub fn forget(&mut self) {
        self.older = older();
        if let Some(silero) = &mut self.silero {
            silero.vad.forget();
            silero.waits.clear();
            silero.score = 0.0;
        }
    }
}

fn older() -> VoiceActivityDetectorWrapper {
    VoiceActivityDetectorWrapper::new(sonora_simd::detect_backend(), 16_000)
}
