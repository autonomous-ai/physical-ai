//! Whether the microphone's sound on the bus goes on unbroken.
use crate::said::GAP;

/// Whether a block follows on from the last one: by the microphone's own
/// count, and by its owner's monotonic clock when it sent each, never by
/// when this process got to them, nor by a wall clock. Timing by arrival would mistake
/// processing delays for gaps. A lamp with no battery clock has its wall clock
/// set 30 to 70 s after boot (`pai-schedule.service`), which would make a
/// gap of nothing or hide a real one. Times count within one publisher (its
/// name and the boot it picked); a new one is a fresh start.
#[derive(Default)]
pub struct Source {
    /// The publisher's name and boot, its next count, and when it sent the
    /// last block, by its monotonic clock.
    epoch: Option<(String, String)>,
    next: Option<u64>,
    at_us: Option<u64>,
}

#[derive(Debug, PartialEq)]
pub enum Follows {
    On,
    /// The count skipped: sound was lost.
    Lost,
    /// Sent [`GAP`] or more after the last by its owner's clock (the
    /// microphone was closed, or its owner stalled), or by another
    /// publisher, or with that clock gone back.
    Gap,
}

impl Source {
    pub fn block(&mut self, source: &str, boot: &str, sequence: u64, at_us: u64) -> Follows {
        let same = self
            .epoch
            .as_ref()
            .is_some_and(|(name, picked)| name == source && picked == boot);
        let first = self.epoch.is_none();
        if !same {
            self.epoch = Some((source.to_owned(), boot.to_owned()));
        }
        let lost = same && self.next.is_some_and(|next| sequence != next);
        let gap = !first
            && (!same
                || self
                    .at_us
                    .is_some_and(|at| at_us < at || at_us - at >= GAP.as_micros() as u64));
        self.next = Some(sequence + 1);
        self.at_us = Some(at_us);
        if lost {
            Follows::Lost
        } else if gap {
            Follows::Gap
        } else {
            Follows::On
        }
    }
}
