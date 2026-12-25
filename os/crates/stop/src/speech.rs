//! Whether someone speaks as a stop word is heard. In an hour of office sound
//! the model alone took 20 sounds for one, 13 of them with little or no speech
//! in them (`docs/stop-word.md`): a word counts only with speech beside it.
//!
//! The detector is the voice's own (`pai_voice::activity`), on 10 ms of sound
//! at a time. It is asked at the step that hears the word, so it adds no wait.
use sonora_agc2::vad_wrapper::VoiceActivityDetectorWrapper;
use std::collections::VecDeque;

/// 10 ms at 16 kHz.
const FRAME: usize = 160;
/// A frame scored this or more is speech.
const LEAST: f32 = 0.5;
/// This many frames of it on end are someone speaking: 30 ms.
const RUN: usize = 3;
/// How far back it may be: 0.8 s, a word and the model's own delay.
const BACK: usize = 80;

pub struct Speech {
    vad: VoiceActivityDetectorWrapper,
    /// Sound short of a frame.
    rest: Vec<f32>,
    /// Whether each of the last [`BACK`] frames was speech.
    frames: VecDeque<bool>,
}

impl Default for Speech {
    fn default() -> Self {
        Self {
            vad: VoiceActivityDetectorWrapper::new(sonora_simd::detect_backend(), 16_000),
            rest: Vec::with_capacity(2 * FRAME),
            frames: VecDeque::with_capacity(BACK + 1),
        }
    }
}

impl Speech {
    pub fn new() -> Self {
        Self::default()
    }

    /// The next of the microphone's sound, and whether it may be somebody's: the lamp's own is nobody speaking.
    pub fn hear(&mut self, samples: &[i16], somebodys: bool) {
        // The detector takes samples at their 16-bit size, not from -1 to 1.
        self.rest.extend(samples.iter().map(|&s| f32::from(s)));
        let whole = self.rest.len() / FRAME * FRAME;
        for frame in self.rest[..whole].chunks_exact(FRAME) {
            // The detector hears all of it, as it goes by what came before.
            let speech = self.vad.analyze(frame) >= LEAST;
            self.frames.push_back(speech && somebodys);
            if self.frames.len() > BACK {
                self.frames.pop_front();
            }
        }
        self.rest.drain(..whole);
    }

    /// Whether someone spoke just now.
    pub fn spoke(&self) -> bool {
        let mut run = 0;
        self.frames.iter().any(|&speech| {
            run = if speech { run + 1 } else { 0 };
            run >= RUN
        })
    }

    /// Sound was lost, or the program rested: what it held is of before.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(frames: &[bool]) -> Speech {
        Speech {
            frames: frames.iter().copied().collect(),
            ..Speech::default()
        }
    }

    #[test]
    fn three_frames_on_end_are_speech_and_two_are_a_knock() {
        assert!(with(&[false, true, true, true, false, false]).spoke());
        assert!(!with(&[true, true, false, true, true]).spoke());
        assert!(!Speech::new().spoke());
    }

    #[test]
    fn silence_and_a_click_are_not_speech_and_it_looks_back_so_far_only() {
        let mut speech = Speech::new();
        speech.frames.extend([true; RUN]);
        let mut click = vec![0i16; 320];
        click[100..110].fill(20_000);
        speech.hear(&click, true);
        assert!(speech.spoke());
        // In pieces that are no whole frame, as long as it looks back.
        for _ in 0..BACK {
            speech.hear(&[0; 100], true);
            speech.hear(&[0; 60], true);
        }
        assert_eq!((speech.frames.len(), speech.rest.len()), (BACK, 0));
        assert!(!speech.spoke());
    }

    /// A voice's buzz through a mouth's two lowest tones, for `ms`: the detector takes it for speech.
    fn voice(ms: usize) -> Vec<i16> {
        let (mut low, mut high) = ([0f32; 2], [0f32; 2]);
        let through = |held: &mut [f32; 2], x: f32, hz: f32| {
            let round = 2.0 * std::f32::consts::PI * hz / 16_000.0;
            let y = x + 2.0 * 0.97 * round.cos() * held[0] - 0.97 * 0.97 * held[1];
            *held = [y, held[0]];
            y
        };
        (0..16 * ms)
            .map(|at| {
                let buzz = if at % 130 == 0 { 2_000.0 } else { 0.0 };
                let said = through(&mut low, buzz, 600.0) + through(&mut high, buzz, 1_200.0);
                said as i16
            })
            .collect()
    }

    #[test]
    fn the_lamps_own_sound_is_nobody_speaking() {
        let heard = |own: bool| {
            let mut speech = Speech::new();
            for block in voice(600).chunks(320) {
                speech.hear(block, !own);
            }
            speech.spoke()
        };
        assert!(heard(false));
        assert!(!heard(true));
    }
}
