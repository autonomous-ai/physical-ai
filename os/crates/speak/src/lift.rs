//! A sentence is as loud as it takes to be heard. A voice makes a short one that stands alone up to 12 dB quieter than the
//! same words in a story, and "Good night." came at -25 dBFS, which on a lamp is heard only faintly (#13006, 27 Dec 2026).
//!
//! It only lifts, and by the loudest tenth of a second that is known so far: a little of the sound is held back, so that what
//! gets louder is known before it is heard. What is loud enough already goes through as it came.
use pai_msgs::{Audio, OwnSound};
use std::collections::VecDeque;

/// What is looked at and changed at once: 10 ms.
const STEP: usize = Audio::SPEAKER_SAMPLE_RATE as usize / 100;
/// A tenth of a second, in steps: how loud something is is told of that long.
const TENTH: usize = 10;
/// How much of the sound is held back, in steps. The services make sound some ten times as fast as it is heard.
const AHEAD: usize = 30;
/// Heard clearly on a lamp (#849).
const CLEAR_DBFS: f64 = OwnSound::DBFS;
/// Quieter than this it is the silence around the words, and no voice.
const SILENT_DBFS: f64 = -45.0;

/// The sound of one sentence on its way.
#[derive(Debug)]
pub struct Lift {
    waits: VecDeque<i16>,
    /// The power of each of the last steps that came, and how many of `waits` they reach over.
    powers: VecDeque<f64>,
    seen: usize,
    loudest: f64,
    gain: f64,
}

impl Default for Lift {
    fn default() -> Self {
        Self {
            waits: VecDeque::new(),
            powers: VecDeque::new(),
            seen: 0,
            loudest: 0.0,
            gain: 1.0,
        }
    }
}

fn power(dbfs: f64) -> f64 {
    10f64.powf(dbfs / 10.0) * 32_768.0 * 32_768.0
}

impl Lift {
    /// More of the sound; what may be heard of it by now.
    pub fn more(&mut self, samples: &[i16]) -> Vec<i16> {
        self.waits.extend(samples);
        let mut out = Vec::new();
        while self.waits.len() - self.seen >= STEP {
            self.look(STEP);
            if self.seen > AHEAD * STEP {
                self.gives(STEP, &mut out);
            }
        }
        out
    }

    /// That was all of it: the rest.
    pub fn rest(&mut self) -> Vec<i16> {
        let mut out = Vec::new();
        self.look(self.waits.len() - self.seen);
        while !self.waits.is_empty() {
            self.gives(STEP.min(self.waits.len()), &mut out);
        }
        out
    }

    /// Takes in how loud the next `samples` are.
    fn look(&mut self, samples: usize) {
        if samples == 0 {
            return;
        }
        let step = self.waits.range(self.seen..self.seen + samples);
        let sum: f64 = step.map(|one| f64::from(*one).powi(2)).sum();
        self.seen += samples;
        self.powers.push_back(sum / samples as f64);
        if self.powers.len() > TENTH {
            self.powers.pop_front();
        }
        let tenth = self.powers.iter().sum::<f64>() / self.powers.len() as f64;
        self.loudest = self.loudest.max(tenth);
    }

    fn gives(&mut self, samples: usize, out: &mut Vec<i16>) {
        let clear = power(CLEAR_DBFS);
        let to = match self.loudest > power(SILENT_DBFS) && self.loudest < clear {
            true => (clear / self.loudest).sqrt(),
            false => 1.0,
        };
        let from = std::mem::replace(&mut self.gain, to);
        self.seen -= samples;
        for (n, one) in self.waits.drain(..samples).enumerate() {
            let gain = from + (to - from) * (n + 1) as f64 / samples as f64;
            out.push((f64::from(one) * gain).round() as i16);
        }
    }
}

/// All of a sentence's sound at once.
pub fn lifted(samples: &[i16]) -> Vec<i16> {
    let mut lift = Lift::default();
    let mut all = lift.more(samples);
    all.extend(lift.rest());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tone at `dbfs`, for so many tenths of a second.
    fn tone(dbfs: f64, tenths: usize) -> Vec<i16> {
        let loud = power(dbfs).sqrt() * 2f64.sqrt();
        let samples = 0..tenths * TENTH * STEP;
        samples
            .map(|n| (loud * (n as f64 * std::f64::consts::TAU / 80.0).sin()).round() as i16)
            .collect()
    }

    fn loudest(samples: &[i16]) -> f64 {
        let tenths = samples.windows(TENTH * STEP).step_by(STEP);
        let powers = tenths
            .map(|one| one.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / one.len() as f64);
        10.0 * (powers.fold(0.0, f64::max) / 32_768.0 / 32_768.0).log10()
    }

    /// Whatever pieces it comes in.
    fn in_pieces(samples: &[i16], of: usize) -> Vec<i16> {
        let mut lift = Lift::default();
        let mut all: Vec<i16> = samples.chunks(of).flat_map(|one| lift.more(one)).collect();
        all.extend(lift.rest());
        all
    }

    #[test]
    fn a_quiet_sentence_is_heard_clearly_and_a_loud_one_is_as_it_came() {
        let silence = vec![3; 2 * TENTH * STEP];
        for (dbfs, heard) in [
            (-25.0, -20.0),
            (-30.0, -20.0),
            (-20.0, -20.0),
            (-12.0, -12.0),
        ] {
            let mut sentence = [silence.clone(), tone(dbfs, 9), silence.clone()].concat();
            sentence.truncate(sentence.len() - 77);
            let whole = lifted(&sentence);
            assert_eq!(whole.len(), sentence.len());
            assert!(
                (loudest(&whole) - heard).abs() < 0.2,
                "{dbfs}: {}",
                loudest(&whole)
            );
            assert_eq!(whole == sentence, dbfs >= -20.0, "{dbfs}");
            for of in [1, 100, 240, 5_000] {
                assert_eq!(in_pieces(&sentence, of).len(), sentence.len());
            }
            assert_eq!(in_pieces(&sentence, 100), in_pieces(&sentence, 240));
        }
    }

    /// It begins softly and gets loud: the lift is gone before that is heard, so that nothing is ever too loud.
    #[test]
    fn what_gets_louder_is_known_before_it_is_heard() {
        let sentence = [tone(-30.0, 8), tone(-8.0, 6)].concat();
        for of in [240, 4_800] {
            let told = in_pieces(&sentence, of);
            assert!((loudest(&told) - -8.0).abs() < 0.1, "{}", loudest(&told));
            assert_eq!(told[8 * TENTH * STEP..], sentence[8 * TENTH * STEP..]);
            assert!(loudest(&told[..4 * TENTH * STEP]) > -21.0);
        }
    }

    #[test]
    fn silence_stays_silence_and_little_is_held_back() {
        let silence = vec![20; 10 * TENTH * STEP];
        assert_eq!(lifted(&silence), silence);
        let mut lift = Lift::default();
        let given = lift.more(&tone(-25.0, 5)).len();
        assert_eq!(given, (5 * TENTH - AHEAD) * STEP);
        assert!(lifted(&[]).is_empty());
        assert_eq!(lifted(&[14]), [14]);
    }
}
