//! Whether somebody speaks, for each 10 ms of sound. Two are asked, as each is wrong where the other is right: the echo canceller's own
//! detector takes nearly every piece of music and every other knock for a voice, and Silero VAD, which `pai-eyes` reads too, goes on for
//! 0.2 s after a voice, as long as it rings on in the room (`tools/brain-counts/when-speech-begins`).
use crate::turn::BLOCK;
use pai_silero::{Vad, WINDOW};
use sonora_agc2::vad_wrapper::VoiceActivityDetectorWrapper;
use std::path::Path;

/// The canceller's: from this on it's speech.
const OLDER: f32 = 0.35;
/// Silero's: under this there is nobody, the eyes' own lower bar. A short word that comes out of the quiet never makes it sure: with its
/// makers' 0.5 for who begins, 37 of 158 words from across a room were lost ("stop", "okay"), and 11 with this, while 19 of 140 knocks,
/// keys and steps begin a line in place of 54.
const NOBODY: f32 = 0.05;
/// Its makers' bar for whoever speaks already.
const GOES_ON: f32 = 0.35;
/// Its middle, and its makers' bar for who begins: a voice rather than none. All 51 who asked over the lamp's own voice came to it, and 39
/// of 41 stops, nine in ten within 0.1 s of their line's beginning; of 81 lines that knocks, keys and steps began, 15 did
/// (`tools/brain-counts/when-speech-begins/likely.py`).
const LIKELY: f32 = 0.5;

/// What the two say of a block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Said {
    pub older: bool,
    /// Somebody may begin here: Silero doesn't rule it out.
    pub begins: bool,
    /// For whoever speaks already, by both.
    pub goes_on: bool,
    /// A voice is likelier than none.
    pub likely: bool,
}

impl Said {
    pub fn by_all(speaks: bool) -> Self {
        Self {
            older: speaks,
            begins: speaks,
            goes_on: speaks,
            likely: speaks,
        }
    }
}

struct Silero {
    vad: Vad,
    /// It judges 32 ms at a time: a block has what was said of the last ones that are whole.
    waits: Vec<f32>,
    score: f32,
    begins: f32,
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
                begins: NOBODY,
            })),
        })
    }

    /// For counting alone: another bar for who begins.
    pub fn begins_at(mut self, bar: f32) -> Self {
        if let Some(silero) = &mut self.silero {
            silero.begins = bar;
        }
        self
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
        let older = self.older.analyze(&block.map(f32::from)) >= OLDER;
        let Some(silero) = &mut self.silero else {
            return Said::by_all(older);
        };
        (silero.waits).extend(block.iter().map(|sample| f32::from(*sample) / 32_768.0));
        if let Some(window) = silero.waits.first_chunk::<WINDOW>() {
            silero.score = silero.vad.speaks(window);
            silero.waits.drain(..WINDOW);
        }
        Said {
            older,
            begins: silero.score >= silero.begins,
            goes_on: older && silero.score >= GOES_ON,
            likely: silero.score >= LIKELY,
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
