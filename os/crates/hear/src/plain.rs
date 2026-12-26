//! The plain microphone in the base (`mic1/audio`). It writes a person down better than the voice board's, but the lamp's
//! own voice is loud in it, and it doesn't hear who speaks softly. So a line is read from it when it hears them and the
//! lamp makes no sound, and from microphone 2 otherwise ([`crate::word`]): from there on, if the lamp begins to speak in
//! its middle. Who speaks and until when is told from `mic2/audio` alone ([`crate::turn`]).
//!
//! Both say when their sound was heard, on the lamp's one clock. Its own blocks follow each other by their count, never
//! by those times, which come some milliseconds early or late. The ears lose one now and then (66 in 20 minutes on a
//! lamp): what the other microphone heard in that moment stands in for it.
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
    /// Its sound begins here.
    from_us: u64,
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

/// How long so many samples are, at 16 kHz.
fn lasts_us(samples: &[i16]) -> u64 {
    samples.len() as u64 * 1_000_000 / 16_000
}

impl Block {
    /// Whether it was heard by then. The two microphones' blocks don't meet, so each lies where most of it does.
    fn by(&self, us: u64) -> bool {
        self.end_us <= us + lasts_us(&self.samples) / 2
    }
}

fn all(blocks: Vec<Block>) -> Vec<i16> {
    blocks.into_iter().flat_map(|block| block.samples).collect()
}

impl Plain {
    /// The lamp's own speaker sounded until `end_us`. If that was in the open line, it goes on from the other microphone:
    /// what that one heard since.
    pub fn lamp_sounded(&mut self, end_us: u64) -> Option<Vec<i16>> {
        self.lamp_us = self.lamp_us.max(end_us);
        self.other_from_here(|line| end_us > line.from_us)
    }

    /// Its next block, which the open line gets, if it is read from here. After a lost one, what the other microphone
    /// heard meanwhile comes before it.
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
        self.before.push_back(Block {
            end_us,
            samples: samples.clone(),
        });
        let line = self.line.as_mut()?;
        let began_us = end_us.saturating_sub(lasts_us(&samples));
        let mut sound = Vec::new();
        if !follows {
            sound = all(line
                .other
                .extract_if(.., |block| block.by(began_us))
                .collect());
        }
        sound.extend(samples);
        line.other.retain(|block| !block.by(end_us));
        line.through_us = end_us;
        Some(sound)
    }

    /// A line begins whose sound is wanted from `from_us` on. Its sound from here so far, if it is to be read from here:
    /// `heard` is whether it hears them, and somebody says when the lamp sounds.
    pub fn begins(&mut self, from_us: u64, heard: bool) -> Option<Vec<i16>> {
        self.line = None;
        let whole = (self.before.front()).is_some_and(|block| block.end_us <= from_us);
        if !heard || self.lamp_us > from_us || !whole {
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
            from_us,
            through_us,
            other: Vec::new(),
        });
        Some(sound)
    }

    /// The other microphone's next block. It comes back when the open line is read from there.
    pub fn other(&mut self, end_us: u64, samples: &[i16]) -> Option<Vec<i16>> {
        let samples = samples.to_vec();
        let Some(line) = &mut self.line else {
            return Some(samples);
        };
        let block = Block { end_us, samples };
        if !block.by(line.through_us) {
            line.other.push(block);
        }
        None
    }

    /// They spoke until `spoke_us` and pause now, or are done. What is missing if this microphone hasn't come so far:
    /// from here on the line is read from the other.
    pub fn spoke(&mut self, spoke_us: u64) -> Option<Vec<i16>> {
        self.other_from_here(|line| line.through_us < spoke_us)
    }

    fn other_from_here(&mut self, when: impl Fn(&Follows) -> bool) -> Option<Vec<i16>> {
        self.line
            .take_if(|line| when(line))
            .map(|line| all(line.other))
    }

    /// Until when the lamp itself sounded last; 0 while it hasn't.
    pub fn lamp_us(&self) -> u64 {
        self.lamp_us
    }

    /// Whether the lamp itself sounded after `from_us`.
    pub fn lamp_sounded_since(&self, from_us: u64) -> bool {
        self.lamp_us > from_us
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
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Blocks of 20 ms, one after the other, the first heard until 20 ms: each says its number. Of the other microphone
    /// they are of 10 ms, below nothing, and come a little late, as each does at times.
    fn block(n: u64) -> Vec<i16> {
        vec![n as i16; 320]
    }

    fn heard(plain: &mut Plain, blocks: std::ops::Range<u64>) -> Vec<Option<Vec<i16>>> {
        (blocks.map(|n| plain.heard("a", n, (n + 1) * 20_000, block(n)))).collect()
    }

    fn other(plain: &mut Plain, blocks: std::ops::Range<u64>) {
        for n in blocks {
            for end_us in [n * 20_000 + 10_000, (n + 1) * 20_000] {
                let took = plain.other(end_us + 3_000, &[-(n as i16); 160]);
                assert_eq!(took, None);
            }
        }
    }

    /// Whose each 10 ms are.
    fn told(sound: &[i16]) -> Vec<i16> {
        assert_eq!(sound.len() % 160, 0);
        sound.chunks(160).map(|block| block[0]).collect()
    }

    #[test]
    fn a_line_out_of_the_quiet_is_read_from_here_whole_and_each_piece_once() {
        let mut plain = Plain::default();
        plain.lamp_sounded(100_000);
        assert_eq!(heard(&mut plain, 0..20), vec![None; 20]);
        // From 200 ms on, which block 10 begins.
        let first: Vec<i16> = (10..20).flat_map(block).collect();
        assert_eq!(plain.begins(200_000, true), Some(first));
        other(&mut plain, 20..22);
        let next = heard(&mut plain, 20..22);
        assert_eq!(next, [Some(block(20)), Some(block(21))]);
        // It has come as far as they spoke, and the next block goes on after a pause.
        assert_eq!(plain.spoke(430_000), None);
        assert_eq!(heard(&mut plain, 22..23), [Some(block(22))]);
        plain.over();
        assert_eq!(heard(&mut plain, 23..24), [None]);
        assert_eq!(plain.other(500_000, &[-1]), Some(vec![-1]));
    }

    #[test]
    fn with_the_lamp_sounding_or_nobody_heard_or_too_little_of_it_the_other_is_read() {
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
    fn for_a_lost_block_the_other_stands_in_and_the_line_goes_on_from_here() {
        for boot in ["a", "b"] {
            let mut plain = Plain::default();
            heard(&mut plain, 0..20);
            plain.begins(200_000, true).unwrap();
            other(&mut plain, 20..23);
            heard(&mut plain, 20..21);
            let since = plain.heard(boot, 22, 460_000, block(22)).unwrap();
            assert_eq!(told(&since), [-21, -21, 22, 22]);
            other(&mut plain, 23..24);
            let next = plain.heard(boot, 23, 480_000, block(23));
            assert_eq!(next, Some(block(23)));
        }
    }

    #[test]
    fn once_the_lamp_sounds_in_a_line_the_other_goes_on() {
        let mut plain = Plain::default();
        heard(&mut plain, 0..20);
        plain.begins(200_000, true).unwrap();
        assert_eq!(plain.lamp_sounded(200_000), None, "told late, of before");
        heard(&mut plain, 20..22);
        other(&mut plain, 20..24);
        let since = plain.lamp_sounded(470_000).unwrap();
        assert_eq!(told(&since), [-22, -22, -23, -23]);
        assert_eq!(heard(&mut plain, 22..24), [None, None]);
        assert_eq!(plain.other(500_000, &[-24]), Some(vec![-24]));
        // The next line begins in the quiet again.
        plain.over();
        heard(&mut plain, 24..60);
        assert!(plain.begins(800_000, true).is_some());
    }

    #[test]
    fn it_stops_in_the_middle_of_a_line_and_the_other_goes_on_where_it_stopped() {
        let mut plain = Plain::default();
        heard(&mut plain, 0..20);
        plain.begins(200_000, true).unwrap();
        heard(&mut plain, 20..22);
        other(&mut plain, 22..24);
        let since = plain.spoke(480_000).unwrap();
        assert_eq!(told(&since), [-22, -22, -23, -23]);
        assert_eq!(plain.other(500_000, &[-24]), Some(vec![-24]));
    }
}
