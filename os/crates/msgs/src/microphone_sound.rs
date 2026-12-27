//! `mic2/audio` (contract 0.266) and `mic2/over_voice` (0.276, 0.457) as `pai-sound` writes them: the sound, and whether it was the lamp's own.
use crate::Audio;
use serde::{Deserialize, Serialize};
use std::io;

/// The header of a block of either, with what only the program that has both the microphone and the speaker can
/// tell of it. A reader that doesn't ask reads it as [`Audio`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MicrophoneSound {
    #[serde(flatten)]
    pub audio: Audio,
    /// Whether what is left in the block after the canceller is the lamp's own sound. Absent: not known.
    /// It tells whose a sound would be, never that anybody spoke.
    /// Each topic says it of its own sound. In `mic2/audio` a person under the lamp's voice is gone, and it is asked of what most
    /// of the microphone is; in `mic2/over_voice` they are kept, and it is asked of what is left beside the echo. So a line is
    /// opened by the first, and a word somebody knows is looked for by the second.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<bool>,
}

impl MicrophoneSound {
    /// A message's payload, as [`Audio::block`].
    pub fn block(&self, samples: &[u8]) -> io::Result<Vec<u8>> {
        let mut payload = serde_json::to_vec(self)?;
        payload.push(b'\n');
        payload.extend_from_slice(samples);
        Ok(payload)
    }

    /// The header and the samples of either program's payload.
    pub fn split(payload: &[u8]) -> io::Result<(Self, &[u8])> {
        let (_, samples) = Audio::split(payload)?;
        let header = &payload[..payload.len() - samples.len()];
        Ok((serde_json::from_slice(header)?, samples))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block that says nothing of `own`, as the old voice's `mic2/audio`, reads as "not known", and a block with it reads as `Audio`.
    #[test]
    fn whose_the_sound_was_may_be_not_known() {
        let audio = Audio {
            sample_rate: 16_000,
            channels: 1,
            sample_format: Audio::S16LE.into(),
            sequence: 7,
        };
        let old = audio.block(b"\n\0").unwrap();
        assert_eq!(MicrophoneSound::split(&old).unwrap().0.own, None);
        for own in [None, Some(true), Some(false)] {
            let audio = audio.clone();
            let sound = MicrophoneSound { audio, own };
            let payload = sound.block(b"\n\0").unwrap();
            assert_eq!(payload == old, own.is_none());
            assert_eq!(
                MicrophoneSound::split(&payload).unwrap(),
                (sound.clone(), &b"\n\0"[..])
            );
            assert_eq!(Audio::split(&payload).unwrap(), (sound.audio, &b"\n\0"[..]));
        }
        assert!(MicrophoneSound::split(b"{}").is_err());
    }
}
