//! `sound/pair` and `stop/looked` (contract 0.551): a second look at what may have been a stop word over the lamp's own voice.
//!
//! Only `pai-sound` has both what the microphone heard, before anything was taken out of it, and what the speaker was given
//! beside it. For a piece that is over, `pai-stop` takes the lamp's voice out far better from these two than the canceller
//! could as it came. So it asks for the last four seconds of both: a private call (`docs/bus.md`, "Private calls"), its answer
//! sealed memory to that one caller, never on a topic, so that no recording and nothing that carries the bus off the lamp has it.
use crate::{Declaration, Invalid, Kind, invalid};
use pai_bus::Writer;
use serde::{Deserialize, Serialize};

/// The service's name on the bus, and its message type.
pub const SERVICE: &str = "sound/pair";
pub const TYPE: &str = "pai_msgs/SoundPair";
/// Who may ask, and whose answer is taken.
pub const CALLERS: &[Writer] = &[Writer::new("pai-stop.service", "pai")];
pub const SERVER: &[Writer] = &[Writer::new("pai-sound.service", "pai")];

/// What an answer has of each: four seconds. A word takes one at the most, and for the rest the lamp alone is heard, which
/// tells how its voice reaches the microphone.
pub const LASTS_US: u64 = 4_000_000;
/// The microphone's samples in it, at 16 kHz, and the speaker's, at 24 kHz.
pub const HEARD: usize = 64_000;
pub const PLAYED: usize = 96_000;
/// The attachment's bytes: first the microphone's samples, then the speaker's, 16 bits each, little-endian.
pub const BYTES: usize = (HEARD + PLAYED) * 2;

/// The refusal: it hasn't four seconds in one piece up to then. The microphone was opened since, or closed, or nobody knew
/// what the speaker played; or it is too long ago.
pub const NONE: &str = "not that sound";

/// The ask: the four seconds up to the end of the block of `mic2/over_voice` stamped so.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundPair {
    pub until_us: u64,
}

/// The attachment of an answer.
pub fn attached(heard: &[i16], played: &[i16]) -> Vec<u8> {
    let samples = heard.iter().chain(played);
    samples.flat_map(|sample| sample.to_le_bytes()).collect()
}

/// What the microphone heard and what the speaker was given beside it, from an answer's attachment. None: it isn't one.
pub fn both(attached: &[u8]) -> Option<(Vec<i16>, Vec<i16>)> {
    if attached.len() != BYTES {
        return None;
    }
    let (heard, played) = attached.split_at(HEARD * 2);
    let samples = |bytes: &[u8]| {
        (bytes.chunks_exact(2))
            .map(|sample| i16::from_le_bytes([sample[0], sample[1]]))
            .collect()
    };
    Some((samples(heard), samples(played)))
}

/// `stop/looked`: what `pai-stop`'s model makes of a hint of a stop word over the lamp's own voice, a part of a second later. Said
/// once for each hint, the ones that reached no bar too, so `stop/heard` may have come before it or never. It is what the sound
/// tells, no verdict: a word like it, as "stopped" or "shop", sounds nearly the same.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StopLooked {
    /// When the hint came, on the clock of the sound: the end of the block in which the score first reached
    /// [`StopLooked::HINT`]. The `word_us` of a `stop/heard` of the same word is this or a little later.
    pub word_us: u64,
    /// How sure the model is of a stop word in the second before it, from 0 to 1, in the sound as it was heard.
    pub heard: f32,
    /// The same, from 0 to 1, in the same sound without what the speaker was given.
    pub alone: f32,
}

impl StopLooked {
    pub const TYPE: &str = "pai_msgs/StopLooked";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "stop/looked";
    pub const WRITERS: &[Writer] = &[Writer::new("pai-stop.service", "pai")];
    /// From this score on, over its own voice, a hint is looked at again.
    pub const HINT: f32 = 0.3;
    /// The bar `pai-stop` hears a word at over the lamp's own voice (`pai_stop::LEAST_OVER_ITS_VOICE` is this). A word
    /// nobody could read stands as a stop only if its look without that voice keeps it at this or more (`pai-mind`).
    pub const OVER_ITS_VOICE: f32 = 0.7;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// Both looks together, from 0 to 1: in the middle between them, as odds.
    pub fn sure(&self) -> f32 {
        let odds = |share: f32| {
            let share = share.clamp(0.001, 0.999);
            (share / (1.0 - share)).ln()
        };
        1.0 / (1.0 + (-(odds(self.heard) + odds(self.alone)) / 2.0).exp())
    }

    pub fn check(&self) -> Result<(), Invalid> {
        for share in [self.heard, self.alone] {
            if !(0.0..=1.0).contains(&share) {
                return invalid(format!("a look is {share}: from 0 to 1"));
            }
        }
        if self.word_us == 0 {
            return invalid("a hint came at some time".into());
        }
        Ok(())
    }
}

/// `stop/looked`, separate from the original seventeen.
pub fn stop_looked_topics() -> Vec<(&'static str, Declaration)> {
    vec![(StopLooked::TOPIC, StopLooked::declaration())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_sounds_come_back_as_they_were() {
        let heard: Vec<i16> = (0..HEARD).map(|n| n as i16).collect();
        let played: Vec<i16> = (0..PLAYED).map(|n| -(n as i16 / 3)).collect();
        let bytes = attached(&heard, &played);
        assert_eq!(bytes.len(), BYTES);
        assert_eq!(both(&bytes[..BYTES - 2]), None);
        assert_eq!(both(&bytes), Some((heard, played)));
    }

    #[test]
    fn one_look_that_is_sure_of_nothing_leaves_the_other_half() {
        let sure = |heard, alone| {
            let looked = StopLooked {
                word_us: 1,
                heard,
                alone,
            };
            looked.check().unwrap();
            looked.sure()
        };
        assert!((sure(0.5, 0.5) - 0.5).abs() < 1e-6);
        assert!((sure(0.9, 0.1) - 0.5).abs() < 1e-6);
        assert!(sure(0.6, 0.9) > 0.75 && sure(0.6, 0.01) < 0.15);
        assert!(sure(1.0, 1.0) < 1.0 && sure(0.0, 0.0) > 0.0);
    }

    #[test]
    fn a_look_is_a_share_at_some_time() {
        let looked = |word_us, heard| StopLooked {
            word_us,
            heard,
            alone: 0.5,
        };
        assert!(looked(0, 0.5).check().is_err() && looked(1, 1.2).check().is_err());
        assert!(looked(1, f32::NAN).check().is_err() && looked(1, 1.0).check().is_ok());
    }
}
