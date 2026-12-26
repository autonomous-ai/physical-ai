//! Whether anybody is at the lamp: what the eyes see (`room/presence`, sight alone) and what the lamp
//! hears, put together. A voice from out of the picture shows somebody too: they said something to
//! the lamp. Seen then with no face, a sure body holds them, as it holds one whose face was seen.
use pai_msgs::RoomPresence;

const HELD_US: u64 = RoomPresence::SOMEONE_WITHIN_S as u64 * 1_000_000;

/// Somebody the lamp heard.
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    /// When they last said something to it.
    said_us: u64,
    /// Their last sign: that, or their body since.
    last_us: u64,
}

impl Heard {
    pub fn said(at_us: u64) -> Self {
        Self {
            said_us: at_us,
            last_us: at_us,
        }
    }

    /// A sure body in view at `at_us` holds them while they are here, for as long as the eyes let one
    /// hold somebody they saw.
    pub fn body(&mut self, at_us: u64) {
        let since_said = at_us.saturating_sub(self.said_us);
        if self.here(at_us) && since_said < RoomPresence::BODY_HOLDS_AT_MOST.as_micros() as u64 {
            self.last_us = self.last_us.max(at_us);
        }
    }

    pub fn here(&self, now_us: u64) -> bool {
        now_us.saturating_sub(self.last_us) < HELD_US
    }

    pub fn said_us(&self) -> u64 {
        self.said_us
    }

    pub fn last_us(&self) -> u64 {
        self.last_us
    }
}
