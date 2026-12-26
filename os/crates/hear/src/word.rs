//! The sound a word was heard in. `pai-stop` knows "stop" and "wait" by their sound, also over the lamp's own voice, as it
//! listens where a person over that voice is kept (`mic2/over_voice`). Lines begin by `mic2/audio`, where the person is taken
//! out with the lamp. So such a word begins a line of its own (contract 0.355), with this for its beginning: whoever reads
//! the words is asked about the sound the word is in.
use crate::turn::BLOCK;
use pai_msgs::StopHeard;
use std::collections::VecDeque;

/// Kept, in microseconds: all that one hearing of a word is made from, and as long again as one may take to be told.
const KEPT_US: u64 = StopHeard::HEARD_OF_US + 1_000_000;

/// What that microphone heard lately, each piece by when its last sample was heard.
#[derive(Default)]
pub struct OverVoice(VecDeque<(u64, Vec<i16>)>);

/// The beginning of a line.
pub struct Beginning {
    pub from_us: u64,
    pub until_us: u64,
    pub sound: Vec<i16>,
}

impl OverVoice {
    pub fn heard(&mut self, end_us: u64, samples: Vec<i16>) {
        self.0.push_back((end_us, samples));
        while (self.0.front()).is_some_and(|(at_us, _)| at_us + KEPT_US < end_us) {
            self.0.pop_front();
        }
    }

    /// All of it that a word heard at `word_us` can be in, and since; nothing from before `after_us`, where another line had
    /// it. None when the word isn't in what is kept.
    pub fn around(&self, word_us: u64, after_us: u64) -> Option<Beginning> {
        let from_us = word_us.saturating_sub(StopHeard::HEARD_OF_US).max(after_us);
        let mut since = self
            .0
            .iter()
            .filter(|(end_us, _)| *end_us > from_us)
            .peekable();
        let (end_us, first) = since.peek()?;
        let from_us = end_us - (first.len() / BLOCK) as u64 * crate::turn::BLOCK_US;
        let until_us = self.0.back()?.0;
        (from_us < word_us && word_us <= until_us).then(|| Beginning {
            from_us,
            until_us,
            sound: since.flat_map(|(_, samples)| samples).copied().collect(),
        })
    }

    /// The senses shut: nothing heard is kept.
    pub fn shut(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    /// `ms` of sound that ends at `end_us`, 20 ms a piece, each with its number.
    fn heard(ms: u64, end_us: u64) -> OverVoice {
        let mut over = OverVoice::default();
        for n in 0..ms / 20 {
            over.heard(end_us - ms * 1_000 + (n + 1) * 20_000, vec![n as i16; 320]);
        }
        over
    }

    #[test]
    fn a_word_has_all_the_sound_it_can_be_in_and_what_came_since() {
        let over = heard(10_000, 100 * S);
        let begins = over.around(100 * S - 300_000, 0).unwrap();
        assert_eq!(begins.until_us, 100 * S);
        // To the piece it begins in.
        let lasts_us = begins.until_us - begins.from_us;
        assert!((2_330_000..2_350_000).contains(&lasts_us), "{lasts_us}");
        assert_eq!(begins.sound.len() as u64 * 1_000 / 16, lasts_us);
        assert_eq!(begins.sound.last(), Some(&499));
    }

    #[test]
    fn what_another_line_had_is_not_in_it_and_nothing_outlives_a_mute() {
        let mut over = heard(10_000, 100 * S);
        let begins = over.around(100 * S, 99 * S).unwrap();
        assert_eq!((begins.from_us, begins.sound.len()), (99 * S, 16_000));
        assert!(over.around(100 * S, 100 * S).is_none());
        // Told too late, or of sound that never came.
        assert!(over.around(96 * S, 0).is_none());
        assert!(over.around(101 * S, 0).is_none());
        over.shut();
        assert!(over.around(100 * S, 0).is_none());
    }
}
