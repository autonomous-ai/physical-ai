//! The plain microphone in the base (`mic1/audio`). It writes a person down better than the voice board's, but the lamp's
//! own voice is loud in it. So a line is read from it when the lamp made no sound as the line began, and from
//! `mic2/audio` otherwise. Who speaks and until when is told from `mic2/audio` alone ([`crate::turn`]).
//!
//! Both say when their sound was heard, on the lamp's one clock. Its own blocks follow each other by their count, never
//! by those times, which come some milliseconds early or late.
use std::collections::VecDeque;

/// Kept from before a line, in microseconds: what [`crate::turn`] keeps, and as long again for blocks on their way.
const KEPT_US: u64 = 600_000;

/// A block of either microphone, by when its last sample was heard.
struct Block {
    end_us: u64,
    samples: Vec<i16>,
}

/// The open line's sound comes from here.
struct Follows {
    /// Handed on as far as this.
    through_us: u64,
    /// What the other microphone heard since: the line goes on with it, should this one stop.
    other: Vec<Block>,
}

#[derive(Default)]
pub struct Plain {
    before: VecDeque<Block>,
    /// The writer's start and the count its next block has.
    next: Option<(String, u64)>,
    /// When the lamp last made a sound.
    lamp_us: u64,
    line: Option<Follows>,
}

impl Plain {
    /// The lamp's own speaker sounded until `end_us`.
    pub fn lamp_sounded(&mut self, end_us: u64) {
        self.lamp_us = self.lamp_us.max(end_us);
    }

    /// Its next block. What of it the open line gets: nothing while no line is read from here, and what the other
    /// microphone heard once a block is missing.
    pub fn heard(
        &mut self,
        boot: &str,
        sequence: u64,
        end_us: u64,
        samples: Vec<i16>,
    ) -> Option<Vec<i16>> {
        let follows =
            (self.next.as_ref()).is_some_and(|(of, next)| of == boot && *next == sequence);
        self.next = Some((boot.to_owned(), sequence + 1));
        if !follows {
            self.before.clear();
        }
        let old = |block: &Block| block.end_us + KEPT_US < end_us;
        while self.before.front().is_some_and(old) {
            self.before.pop_front();
        }
        let block = Block {
            end_us,
            samples: samples.clone(),
        };
        self.before.push_back(block);
        if !follows {
            return self.lost();
        }
        let line = self.line.as_mut()?;
        line.through_us = end_us;
        line.other.retain(|block| block.end_us > end_us);
        Some(samples)
    }

    /// A line begins whose sound is wanted from `from_us` on. Its sound from here so far, if it is to be read from here:
    /// `known` is whether anybody says when the lamp sounds.
    pub fn begins(&mut self, from_us: u64, known: bool) -> Option<Vec<i16>> {
        self.line = None;
        let whole = self
            .before
            .front()
            .is_some_and(|block| block.end_us <= from_us);
        if !known || self.lamp_us > from_us || !whole {
            return None;
        }
        let through_us = self.before.back()?.end_us;
        // One that went silent long ago has nothing of this line.
        if through_us <= from_us {
            return None;
        }
        let since = self.before.iter().filter(|block| block.end_us > from_us);
        let sound = since
            .flat_map(|block| block.samples.iter().copied())
            .collect();
        self.line = Some(Follows {
            through_us,
            other: Vec::new(),
        });
        Some(sound)
    }

    /// The other microphone's next block. It comes back when the open line is read from there.
    pub fn other(&mut self, end_us: u64, samples: &[i16]) -> Option<Vec<i16>> {
        let Some(line) = &mut self.line else {
            return Some(samples.to_vec());
        };
        if end_us > line.through_us {
            line.other.push(Block {
                end_us,
                samples: samples.to_vec(),
            });
        }
        None
    }

    /// They spoke until `spoke_us` and pause now, or are done. What is missing if this microphone hasn't come so far:
    /// from here on the line is read from the other.
    pub fn spoke(&mut self, spoke_us: u64) -> Option<Vec<i16>> {
        let line = self.line.as_ref()?;
        (line.through_us < spoke_us).then(|| self.lost())?
    }

    /// The line is over.
    pub fn over(&mut self) {
        self.line = None;
    }

    /// The senses shut: nothing heard is kept.
    pub fn shut(&mut self) {
        self.before.clear();
        self.next = None;
        self.line = None;
    }

    fn lost(&mut self) -> Option<Vec<i16>> {
        let line = self.line.take()?;
        Some(
            line.other
                .into_iter()
                .flat_map(|block| block.samples)
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Blocks of 20 ms, one after the other, the first heard until 20 ms: each is its number.
    fn heard(plain: &mut Plain, blocks: std::ops::Range<u64>) -> Vec<Option<Vec<i16>>> {
        (blocks.map(|n| plain.heard("a", n, (n + 1) * 20_000, vec![n as i16]))).collect()
    }

    #[test]
    fn a_line_out_of_the_quiet_is_read_from_here_whole_and_each_piece_once() {
        let mut plain = Plain::default();
        plain.lamp_sounded(100_000);
        assert_eq!(heard(&mut plain, 0..20), vec![None; 20]);
        // From 200 ms on, which block 10 begins.
        let first: Vec<i16> = (10..20).collect();
        assert_eq!(plain.begins(200_000, true), Some(first));
        assert_eq!(plain.other(420_000, &[-1]), None);
        assert_eq!(heard(&mut plain, 20..22), [Some(vec![20]), Some(vec![21])]);
        // It has come as far as they spoke, and the next block goes on after a pause.
        assert_eq!(plain.spoke(430_000), None);
        assert_eq!(heard(&mut plain, 22..23), [Some(vec![22])]);
        plain.over();
        assert_eq!(heard(&mut plain, 23..24), [None]);
        assert_eq!(plain.other(500_000, &[-1]), Some(vec![-1]));
    }

    #[test]
    fn with_the_lamp_sounding_or_nobody_to_say_so_or_too_little_of_it_the_other_is_read() {
        let mut plain = Plain::default();
        heard(&mut plain, 0..20);
        assert_eq!(plain.begins(200_000, false), None);
        assert_eq!(plain.begins(10_000, true), None, "it began after that");
        assert_eq!(plain.begins(900_000, true), None, "it stopped before that");
        plain.lamp_sounded(200_001);
        assert_eq!(plain.begins(200_000, true), None);
        assert_eq!(plain.other(420_000, &[-1]), Some(vec![-1]));
        assert!(plain.begins(220_000, true).is_some());
        plain.shut();
        assert_eq!(plain.begins(220_000, true), None);
    }

    #[test]
    fn it_stops_in_the_middle_of_a_line_and_the_other_goes_on_where_it_stopped() {
        let others = |plain: &mut Plain| {
            for n in 18..24 {
                assert_eq!(plain.other((n + 1) * 20_000, &[-(n as i16)]), None);
            }
        };
        // It comes no more: known at the pause.
        let mut plain = Plain::default();
        heard(&mut plain, 0..20);
        plain.begins(200_000, true).unwrap();
        others(&mut plain);
        assert_eq!(heard(&mut plain, 20..22).len(), 2);
        assert_eq!(plain.spoke(480_000), Some(vec![-22, -23]));
        assert_eq!(plain.other(500_000, &[-24]), Some(vec![-24]));
        // A block of it is lost, or it began anew.
        for (boot, n) in [("a", 23), ("b", 0)] {
            let mut plain = Plain::default();
            heard(&mut plain, 0..20);
            plain.begins(200_000, true).unwrap();
            others(&mut plain);
            let since = plain.heard(boot, n, 480_000, vec![9]);
            assert_eq!(since, Some(vec![-20, -21, -22, -23]));
            assert_eq!(plain.other(500_000, &[-24]), Some(vec![-24]));
        }
    }
}
