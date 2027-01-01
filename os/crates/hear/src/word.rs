//! Microphone 2 where a person over the lamp's voice is kept (`mic2/over_voice`): what they say is read from here.
//!
//! **The sound a word was heard in.** `pai-stop` knows "stop" and "wait" by their sound, also over the lamp's own voice, as it
//! listens where a person over that voice is kept (`mic2/over_voice`). Lines begin by `mic2/audio`, where the person is taken
//! out with the lamp. So the sound such a word was heard in is read by itself (`hearing/word`, contract 0.356): whoever
//! judges the word has the words of the sound that has it.
//!
//! **Since when somebody speaks beside the lamp.** They count as the lamp's own voice at first, so their line opens late: of 320 words over it
//! 137 had lost their beginning (ten on #13392, 1 Jan), and "For potato." was read for "How long for a potato?". When a line begins stays
//! as it is, as the lamp would begin lines of its own by this sound. But one that has begun is read from where speech began here ([`Speaks`]).
use crate::{
    speech::Speech,
    turn::{ASKED_AT, BLOCK, BLOCK_US},
};
use pai_msgs::StopHeard;
use std::collections::VecDeque;

/// Kept, in microseconds: all that one hearing of a word is made from, and as long again as one may take to be told.
pub(crate) const KEPT_US: u64 = StopHeard::HEARD_OF_US + 1_000_000;

/// Since when somebody speaks in this sound, without a pause.
pub struct Speaks {
    speech: Speech,
    since_us: Option<u64>,
    quiet: u16,
    /// Whether the newest block is speech.
    now: bool,
}

impl Default for Speaks {
    fn default() -> Self {
        Self {
            speech: Speech::older(),
            since_us: None,
            quiet: 0,
            now: false,
        }
    }
}

impl Speaks {
    /// The next block, heard at `at_us`.
    pub fn hears(&mut self, at_us: u64, block: &[i16; BLOCK]) {
        self.now = self.speech.of(block).older;
        if self.now {
            self.since_us.get_or_insert(at_us);
            self.quiet = 0;
        } else {
            self.quiet = self.quiet.saturating_add(1);
            if self.quiet >= ASKED_AT {
                self.since_us = None;
            }
        }
    }

    /// Since when, where the lamp itself has sounded until `lamp_us`, after they had begun. Else `mic2/audio` has all of it.
    pub fn beside_the_lamp(&self, lamp_us: u64) -> Option<u64> {
        self.since_us.filter(|since_us| *since_us < lamp_us)
    }

    /// Whether the newest block is speech of somebody who began so.
    pub fn now_beside_the_lamp(&self, lamp_us: u64) -> bool {
        self.now && self.beside_the_lamp(lamp_us).is_some()
    }
}

/// What that microphone heard lately, each piece by when its last sample was heard.
#[derive(Default)]
pub struct OverVoice(VecDeque<(u64, Vec<i16>)>);

/// The sound around a word.
pub struct Around {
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

    /// All of it that a word heard at `word_us` can be in, and since. None when the word isn't in what is kept.
    pub fn around(&self, word_us: u64) -> Option<Around> {
        let from_us = word_us.saturating_sub(StopHeard::HEARD_OF_US);
        let mut since = self
            .0
            .iter()
            .filter(|(end_us, _)| *end_us > from_us)
            .peekable();
        let (end_us, first) = since.peek()?;
        let from_us = end_us - (first.len() / BLOCK) as u64 * BLOCK_US;
        let until_us = self.0.back()?.0;
        (from_us < word_us && word_us <= until_us).then(|| Around {
            from_us,
            until_us,
            sound: since.flat_map(|(_, samples)| samples).copied().collect(),
        })
    }

    /// The block that `mic2/audio`'s of `at_us` was cut from: both microphones' sounds are one, cleaned in two ways, and say
    /// the same time. None if it was lost.
    pub fn block(&self, at_us: u64) -> Option<[i16; BLOCK]> {
        let blocks = |samples: &[i16]| (samples.len() / BLOCK) as u64;
        self.0.iter().rev().find_map(|(end_us, samples)| {
            let behind_us = at_us.checked_sub(end_us - blocks(samples) * BLOCK_US)?;
            let one = (behind_us / BLOCK_US) as usize;
            let same = behind_us.is_multiple_of(BLOCK_US);
            samples.as_chunks().0.get(one).copied().filter(|_| same)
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
        let begins = over.around(100 * S - 300_000).unwrap();
        assert_eq!(begins.until_us, 100 * S);
        // To the piece it begins in.
        let lasts_us = begins.until_us - begins.from_us;
        assert!((2_330_000..2_350_000).contains(&lasts_us), "{lasts_us}");
        assert_eq!(begins.sound.len() as u64 * 1_000 / 16, lasts_us);
        assert_eq!(begins.sound.last(), Some(&499));
    }

    #[test]
    fn a_block_is_found_by_its_time_and_never_one_beside_it() {
        let over = heard(1_000, 100 * S);
        // The last piece, 49, is of 99.98 s to 100 s: two blocks.
        for at_us in [100 * S - 20_000, 100 * S - 10_000] {
            assert_eq!(over.block(at_us), Some([49; BLOCK]));
        }
        assert_eq!(over.block(100 * S - 30_000), Some([48; BLOCK]));
        for not_there in [100 * S, 100 * S - 13_000, 99 * S - 10_000] {
            assert_eq!(over.block(not_there), None);
        }
    }

    #[test]
    fn a_word_that_is_not_in_what_is_kept_has_none_and_nothing_outlives_a_mute() {
        let mut over = heard(10_000, 100 * S);
        // Told too late, or of sound that never came.
        assert!(over.around(96 * S).is_none());
        assert!(over.around(101 * S).is_none());
        assert!(over.around(100 * S).is_some());
        over.shut();
        assert!(over.around(100 * S).is_none());
    }
}
