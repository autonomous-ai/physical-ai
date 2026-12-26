//! The lamp's own sounds with no words: "hm?" to a tap on its head, the breath it falls asleep with,
//! and "hm?" again as it is woken. Each follows a fact that is told already, a tap the judge took
//! (`call::run`) or what `gate/muted` says; how a sound is made and heard is `pai-speak`'s.
use crate::acts::BusActors;
use crate::call::SUBSCRIBER;
use pai_bus::{Bus, Subscriber};
use pai_msgs::{MuteReason, OwnSound, VoiceMute};
use std::io;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// Between two looks at `gate/muted`; a tap is taken at once.
const LOOK: Duration = Duration::from_millis(50);

/// What `gate/muted` told last.
#[derive(Debug, Default)]
pub struct Sleep {
    muted: bool,
    /// A person put the lamp to sleep; none before the first word of it.
    asleep: Option<bool>,
    /// When it was last woken.
    woken_us: Option<u64>,
}

impl Sleep {
    /// The sound that goes with `now`, told at `at_us`. None for what was so when the mind started, nor for a mute that
    /// takes the sleep's place: it isn't awake then.
    pub fn told(&mut self, now: &VoiceMute, at_us: u64) -> Option<OwnSound> {
        let asleep = now.muted && now.reason == Some(MuteReason::Sleep);
        self.muted = now.muted;
        match (self.asleep.replace(asleep)?, asleep) {
            (false, true) => Some(OwnSound::Breath),
            (true, false) if !now.muted => {
                self.woken_us = Some(at_us);
                Some(OwnSound::Hm)
            }
            _ => None,
        }
    }

    /// The sound for a tap whose hand came at `began_us`. None while its microphones are off, as it
    /// doesn't listen, nor for the hand that woke it: the waking has its own.
    pub fn tapped(&self, began_us: u64) -> Option<OwnSound> {
        let woke_it = self.woken_us.is_some_and(|woken| woken >= began_us);
        (!self.muted && !woke_it).then_some(OwnSound::Hm)
    }
}

/// `gate/muted`, from `pai-gate` alone, as the kernel names it (Linux, every lamp).
#[cfg(target_os = "linux")]
fn muted(bus: &Bus) -> io::Result<Subscriber> {
    let (topic, of) = (VoiceMute::GATE_TOPIC, VoiceMute::TYPE);
    bus.subscribe_from(topic, SUBSCRIBER, of, VoiceMute::GATE_WRITERS)
}

/// Off Linux no kernel names a sender: read by its type alone.
#[cfg(not(target_os = "linux"))]
fn muted(bus: &Bus) -> io::Result<Subscriber> {
    bus.subscribe_typed(VoiceMute::GATE_TOPIC, SUBSCRIBER, VoiceMute::TYPE)
}

/// Asks for each sound as its fact comes, until nobody tells of `taps`, by when their hand came, any
/// more.
pub fn serve(bus: &Bus, taps: &Receiver<u64>, actors: &BusActors) -> io::Result<()> {
    let (mut mutes, mut sleep) = (muted(bus)?, Sleep::default());
    loop {
        let tap = match taps.recv_timeout(LOOK) {
            Ok(began_us) => Some(began_us),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        while let Some(message) = mutes.recv(Duration::ZERO)? {
            let told = message.parse::<VoiceMute>().ok();
            if let Some(sound) = told.and_then(|now| sleep.told(&now, message.header.at_us)) {
                actors.sound(sound);
            }
        }
        if let Some(sound) = tap.and_then(|began_us| sleep.tapped(began_us)) {
            actors.sound(sound);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_breathes_as_it_is_put_to_sleep_and_hums_as_it_is_woken() {
        let told = |muted, sleep: bool| VoiceMute {
            muted,
            reason: sleep.then_some(MuteReason::Sleep),
            muted_by: None,
            control: false,
            hears_name: false,
        };
        let (awake, asleep, mute) = (told(false, false), told(true, true), told(true, false));
        let mut sleep = Sleep::default();
        // Asleep already as the mind starts: nothing happened.
        assert_eq!(sleep.told(&asleep, 1), None);
        // The hand that wakes it gets one sound, told before the waking or after it; the next its own.
        assert_eq!(sleep.tapped(5), None);
        assert_eq!(sleep.told(&awake, 9), Some(OwnSound::Hm));
        assert_eq!(sleep.tapped(5), None);
        assert_eq!(sleep.tapped(20), Some(OwnSound::Hm));
        assert_eq!(sleep.told(&awake, 21), None);
        assert_eq!(sleep.told(&asleep, 30), Some(OwnSound::Breath));
        assert_eq!(sleep.told(&asleep, 31), None);
        // The microphones off is no sleep, and no waking.
        assert_eq!(sleep.told(&mute, 32), None);
        assert_eq!(sleep.tapped(33), None);
        assert_eq!(sleep.told(&awake, 34), None);
    }
}
