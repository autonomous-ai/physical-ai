//! What microphone 2 heard, before anything was taken out of it, and what the speaker was given beside it: the last seconds of
//! both, in memory alone, for `pai-stop`, which looks again at what may have been a stop (`sound/pair`, contract 0.551).
//!
//! It is kept while the senses are open for everybody, and gone with them. A word that ends now is asked for within a few
//! tenths of a second, so half a second more than an answer has is enough.
use pai_audio::{CAPTURE_SAMPLES, CaptureBlock, RENDER_SAMPLES, RenderBlock};
use pai_msgs::sound_pair::{HEARD, LASTS_US, PLAYED};
use std::{collections::VecDeque, sync::Mutex};

/// Blocks of 10 ms in an answer, and those kept behind it.
const BLOCKS: usize = LASTS_US as usize / 10_000;
const BEHIND: usize = 50;
const _: () = assert!(BLOCKS * CAPTURE_SAMPLES == HEARD && BLOCKS * RENDER_SAMPLES == PLAYED);

struct Both {
    at_us: u64,
    heard: CaptureBlock,
    played: RenderBlock,
}

/// Shared by the microphone's thread, which must never wait long, and the one that answers.
pub struct Pairs(Mutex<VecDeque<Both>>);

impl Default for Pairs {
    /// All its memory at once: the microphone's thread takes none.
    fn default() -> Self {
        Self(Mutex::new(VecDeque::with_capacity(BLOCKS + BEHIND)))
    }
}

impl Pairs {
    /// The next block, read at `at_us`. Whoever copies an answer holds it for less than a block; it is waited for.
    pub fn keep(&self, at_us: u64, heard: &CaptureBlock, played: &RenderBlock) {
        let mut kept = self.0.lock().unwrap_or_else(|broken| broken.into_inner());
        if kept.len() == BLOCKS + BEHIND {
            kept.pop_front();
        }
        kept.push_back(Both {
            at_us,
            heard: *heard,
            played: *played,
        });
    }

    /// What comes next doesn't follow on what is kept, or the senses shut: it is gone.
    pub fn forget(&self) {
        let mut kept = self.0.lock().unwrap_or_else(|broken| broken.into_inner());
        // Not only unreachable: once the senses are shut the memory holds no word either.
        for both in kept.iter_mut() {
            both.heard.fill(0);
            both.played.fill(0);
        }
        kept.clear();
    }

    /// The four seconds up to the end of the block read at `until_us`.
    pub fn until(&self, until_us: u64) -> Option<(Vec<i16>, Vec<i16>)> {
        let kept = self.0.lock().unwrap_or_else(|broken| broken.into_inner());
        let last = kept.iter().rposition(|both| both.at_us == until_us)?;
        let piece = (last + 1)
            .checked_sub(BLOCKS)
            .map(|first| kept.range(first..=last))?;
        let mut heard = Vec::with_capacity(HEARD);
        let mut played = Vec::with_capacity(PLAYED);
        for both in piece {
            heard.extend_from_slice(&both.heard);
            played.extend_from_slice(&both.played);
        }
        Some((heard, played))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(pairs: &Pairs, blocks: std::ops::Range<u64>) {
        for n in blocks {
            pairs.keep(
                n * 10_000,
                &[n as i16; CAPTURE_SAMPLES],
                &[-(n as i16); RENDER_SAMPLES],
            );
        }
    }

    #[test]
    fn it_gives_the_four_seconds_up_to_a_block_and_no_other() {
        let pairs = Pairs::default();
        filled(&pairs, 1..400);
        assert!(pairs.until(3_990_000).is_none(), "a block too few");
        filled(&pairs, 400..1_000);
        let (heard, played) = pairs.until(9_800_000).expect("it is kept");
        assert_eq!((heard.len(), played.len()), (HEARD, PLAYED));
        assert_eq!((heard[0], heard[HEARD - 1]), (581, 980));
        assert_eq!((played[0], played[PLAYED - 1]), (-581, -980));
        assert!(pairs.until(9_800_001).is_none() && pairs.until(9_000_000).is_none());
        assert!(pairs.until(9_490_000).is_some(), "half a second ago");
    }

    #[test]
    fn nothing_is_given_across_a_break_or_once_the_senses_shut() {
        let pairs = Pairs::default();
        filled(&pairs, 1..450);
        pairs.forget();
        assert!(pairs.until(4_490_000).is_none());
        filled(&pairs, 460..600);
        assert!(pairs.until(5_990_000).is_none());
    }
}
