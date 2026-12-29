//! What microphone 2 heard, before anything was taken out of it, and what the speaker was given beside it: the last seconds of
//! both, in memory alone, for `pai-stop`, which looks again at what may have been a stop (`sound/pair`, contract 0.551).
//!
//! It is kept while the senses are open for everybody, and gone with them. A word that ends now is asked for within a few
//! tenths of a second, so half a second more than an answer has is enough.
use pai_audio::{CAPTURE_SAMPLES, CaptureBlock, RENDER_SAMPLES, RenderBlock};
use pai_msgs::sound_pair::{HEARD, LASTS_US, PLAYED};
use std::sync::{Mutex, MutexGuard};

/// Blocks of 10 ms in an answer, and those kept behind it.
const BLOCKS: usize = LASTS_US as usize / 10_000;
const BEHIND: usize = 50;
const _: () = assert!(BLOCKS * CAPTURE_SAMPLES == HEARD && BLOCKS * RENDER_SAMPLES == PLAYED);

#[derive(Clone)]
struct Both {
    at_us: u64,
    heard: CaptureBlock,
    played: RenderBlock,
}

const NOTHING: Both = Both {
    at_us: 0,
    heard: [0; CAPTURE_SAMPLES],
    played: [0; RENDER_SAMPLES],
};

/// A ring of just the blocks kept, so that wiping it leaves nothing of them.
struct Ring {
    blocks: Vec<Both>,
    next: usize,
    filled: usize,
}

/// Shared by the microphone's thread, which must never wait long, and the one that answers. Both have the unit's real-time turn,
/// so nothing gets between them with the lock held.
pub struct Pairs(Mutex<Ring>);

impl Default for Pairs {
    /// All its memory at once: the microphone's thread takes none.
    fn default() -> Self {
        Self(Mutex::new(Ring {
            blocks: vec![NOTHING; BLOCKS + BEHIND],
            next: 0,
            filled: 0,
        }))
    }
}

impl Pairs {
    fn ring(&self) -> MutexGuard<'_, Ring> {
        self.0.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// The next block, read at `at_us`. Whoever copies an answer holds it for less than a block; it is waited for.
    pub fn keep(&self, at_us: u64, heard: &CaptureBlock, played: &RenderBlock) {
        let mut ring = self.ring();
        let next = ring.next;
        ring.blocks[next] = Both {
            at_us,
            heard: *heard,
            played: *played,
        };
        ring.next = (next + 1) % ring.blocks.len();
        ring.filled = (ring.filled + 1).min(ring.blocks.len());
    }

    /// What comes next doesn't follow on what is kept, or the senses shut: it is gone. Not only unreachable: the memory holds no word
    /// either.
    pub fn forget(&self) {
        let mut ring = self.ring();
        if ring.filled > 0 {
            ring.blocks.fill(NOTHING);
            (ring.next, ring.filled) = (0, 0);
        }
    }

    /// The four seconds up to the end of the block read at `until_us`.
    pub fn until(&self, until_us: u64) -> Option<(Vec<i16>, Vec<i16>)> {
        let ring = self.ring();
        let all = ring.blocks.len();
        // Oldest first.
        let at = |n: usize| &ring.blocks[(ring.next + all - ring.filled + n) % all];
        let last = (0..ring.filled).rfind(|n| at(*n).at_us == until_us)?;
        let first = (last + 1).checked_sub(BLOCKS)?;
        let mut heard = Vec::with_capacity(HEARD);
        let mut played = Vec::with_capacity(PLAYED);
        for both in (first..=last).map(at) {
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

    #[test]
    fn a_muted_room_leaves_nothing_in_it() {
        let pairs = Pairs::default();
        for blocks in [3, 700, 449, 20] {
            filled(&pairs, 1..blocks);
            pairs.forget();
            let ring = pairs.ring();
            let silent = |both: &Both| {
                both.at_us == 0
                    && both
                        .heard
                        .iter()
                        .chain(&both.played)
                        .all(|sample| *sample == 0)
            };
            assert!(ring.blocks.iter().all(silent) && ring.blocks.capacity() == BLOCKS + BEHIND);
        }
    }
}
