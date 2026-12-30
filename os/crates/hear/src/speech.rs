//! Whether a voice speaks, by a second detector beside the echo canceller's own: Silero VAD, which `pai-eyes` reads too. It is asked where somebody calls the lamp
//! in others' talk ([`crate::turn::Turn::called`]). There the first alone takes the sum of many voices, which never pauses, for somebody who goes on: a line stood
//! open for two minutes, and whoever called waited for as long (30 Dec, `tools/brain-counts/words-right/many_voices.py`).
use crate::turn::BLOCK;
use pai_silero::{Vad, WINDOW};
use std::path::Path;

/// Its makers' bar for whoever speaks already.
const GOES_ON: f32 = 0.35;

pub struct Second {
    vad: Vad,
    /// It judges 32 ms at a time: a block has what was said of the last ones that are whole.
    waits: Vec<f32>,
    score: f32,
}

impl Second {
    pub fn open(model: &Path) -> Result<Self, String> {
        Ok(Self {
            vad: Vad::load(model).map_err(|error| error.to_string())?,
            waits: Vec::with_capacity(WINDOW + BLOCK),
            score: 0.0,
        })
    }

    /// Whether somebody goes on speaking in this block. It is given every block of a line, as it goes by those before.
    pub fn hears(&mut self, block: &[i16; BLOCK]) -> bool {
        (self.waits).extend(block.iter().map(|sample| f32::from(*sample) / 32_768.0));
        if let Some(window) = self.waits.first_chunk::<WINDOW>() {
            self.score = self.vad.speaks(window);
            self.waits.drain(..WINDOW);
        }
        self.score >= GOES_ON
    }

    /// What comes next follows nothing.
    pub fn forget(&mut self) {
        self.vad.forget();
        self.waits.clear();
        self.score = 0.0;
    }
}
