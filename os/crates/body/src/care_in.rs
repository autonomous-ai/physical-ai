//! Whether the lamp keeps still for somebody (`voice/care`'s `still`, contract
//! 0.277): the voice's care hold after words that may mean somebody might harm
//! themselves (#7689). Looked at once a step and never waited for, from
//! `pai-voice` alone. The body takes the one fact and keeps nothing else of the
//! message, and says of it no more than that it was held.

use pai_bus::{Bus, Subscriber};
use pai_msgs::VoiceCare;
use std::{io, time::Duration};

/// The last word of it, and when it came, on the body's own clock.
#[derive(Debug, Default)]
pub struct Kept {
    still_us: Option<u64>,
}

impl Kept {
    pub fn take(&mut self, care: &VoiceCare, now_us: u64) {
        if care.check().is_ok() {
            self.still_us = care.still.then_some(now_us);
        }
    }

    /// Kept still now. A voice that is gone lets it go.
    pub fn still(&self, now_us: u64) -> bool {
        self.still_us
            .is_some_and(|at| now_us.saturating_sub(at) < VoiceCare::GOOD_FOR.as_micros() as u64)
    }
}

/// The body's end of `voice/care`.
pub struct CareIn {
    /// On a lamp one; on a virtual lamp's scene also the scene's clock.
    inputs: Vec<Subscriber>,
    kept: Kept,
}

impl CareIn {
    pub fn on(host: &Bus, scene: Option<&Bus>) -> io::Result<Self> {
        let inputs = std::iter::once(host)
            .chain(scene)
            .map(|bus| {
                let (topic, kind) = (VoiceCare::TOPIC, VoiceCare::TYPE);
                bus.subscribe_from(topic, crate::bus_out::SOURCE, kind, VoiceCare::WRITERS)
            })
            .collect::<io::Result<_>>()?;
        Ok(Self {
            inputs,
            kept: Kept::default(),
        })
    }

    /// Whether the lamp keeps still now. Never waits.
    pub fn still(&mut self, now_us: u64) -> bool {
        for input in &mut self.inputs {
            for _ in 0..8 {
                let Ok(Some(message)) = input.recv(Duration::ZERO) else {
                    break;
                };
                if let Ok(care) = message.parse() {
                    self.kept.take(&care, now_us);
                }
            }
        }
        self.kept.still(now_us)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_keeps_still_as_long_as_the_voice_says_so_and_no_longer_than_the_voice_lives() {
        let care = |still| VoiceCare {
            line: "You can call or text 988.".into(),
            follows: false,
            said: true,
            still,
            at_us: 1,
        };
        let good_for = VoiceCare::GOOD_FOR.as_micros() as u64;
        let mut kept = Kept::default();
        assert!(!kept.still(0), "nothing heard yet");
        kept.take(&care(true), 10);
        assert!(kept.still(10) && kept.still(9 + good_for));
        assert!(!kept.still(10 + good_for), "the voice is gone");
        kept.take(&care(true), 10 + good_for);
        kept.take(&care(false), 11 + good_for);
        assert!(!kept.still(11 + good_for), "it is over at once");
        // One that doesn't check changes nothing.
        kept.take(&care(true), 20 + good_for);
        let none = VoiceCare {
            line: String::new(),
            ..care(false)
        };
        kept.take(&none, 21 + good_for);
        assert!(kept.still(21 + good_for));
    }
}
