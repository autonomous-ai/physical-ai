//! The way to the speaker (`docs/hear-and-speak.md`, contract 0.266): what `pai-sound` is given to play, and what of it
//! was really played. And the microphone's sound with whose it was.
use crate::{Audio, Invalid, brain_v3::check_id, invalid};
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io;

/// A payload under [`Audio::ENCODING`]: `header` as one line, a line end, then `samples`.
pub fn sound_block<T: Serialize>(header: &T, samples: &[u8]) -> io::Result<Vec<u8>> {
    let mut payload = serde_json::to_vec(header)?;
    payload.push(b'\n');
    payload.extend_from_slice(samples);
    Ok(payload)
}

/// The header and the samples of a payload made by [`sound_block`].
pub fn split_sound<T: DeserializeOwned>(payload: &[u8]) -> io::Result<(T, &[u8])> {
    let Some(end) = payload.iter().position(|&byte| byte == b'\n') else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "no line end after the audio header",
        ));
    };
    Ok((
        serde_json::from_slice(&payload[..end])?,
        &payload[end + 1..],
    ))
}

/// The header of a block of `mic2/audio`, with what `pai-sound` alone can tell of it. A reader that doesn't ask reads
/// it as [`Audio`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MicrophoneSound {
    #[serde(flatten)]
    pub audio: Audio,
    /// Whether what is left in the block after the canceller is the lamp's own sound. Absent: not known, as from
    /// `pai-voice`, which never says it. It tells whose a sound would be, never that anybody spoke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<bool>,
}

/// `speaker/play`: a block of sound for the speaker, 24 kHz and one channel, in the order it is to sound; or that what
/// is still in hand of an ask is not to be played.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeakerPlay {
    #[serde(flatten)]
    pub audio: Audio,
    /// The ask whose sound it is. Absent only with `drop`: every ask's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// How many of the ask's samples came before this block. Silence is played in place of a block lost on the way.
    pub from: u64,
    /// Nothing of the ask comes after this block, which may be empty.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub last: bool,
    /// What is in hand of the ask isn't played, nor what still comes of it. No sound with it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drop: bool,
}

impl SpeakerPlay {
    pub const TYPE: &str = "pai_msgs/SpeakerPlay";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "speaker/play";
    /// Its one writer: any other program that spoke here would speak as the lamp.
    pub const WRITERS: &[Writer] = &[Writer::new("pai-speak.service", "pai")];
    /// The most samples of one block, 100 ms.
    pub const MOST: usize = Audio::SPEAKER_SAMPLE_RATE as usize / 10;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// The header and the samples, both within their bounds.
    pub fn read(payload: &[u8]) -> Result<(Self, Vec<i16>), Invalid> {
        let (play, bytes): (Self, _) =
            split_sound(payload).map_err(|error| Invalid(error.to_string()))?;
        play.check(bytes)?;
        let samples = bytes
            .chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        Ok((play, samples))
    }

    fn check(&self, samples: &[u8]) -> Result<(), Invalid> {
        let audio = &self.audio;
        match &self.of {
            Some(of) => check_id("of", of)?,
            None if self.drop => {}
            None => return invalid("sound of no ask".into()),
        }
        if (audio.sample_rate, audio.channels) != (Audio::SPEAKER_SAMPLE_RATE, 1)
            || audio.sample_format != Audio::S16LE
        {
            return invalid("the speaker plays 24 kHz, one channel, S16LE".into());
        }
        if !samples.len().is_multiple_of(2) || samples.len() / 2 > Self::MOST {
            return invalid(format!("{} bytes are no block of sound", samples.len()));
        }
        if self.drop && !samples.is_empty() {
            return invalid("a drop with sound".into());
        }
        Ok(())
    }
}

/// How an ask's sound ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayEnd {
    /// To its last sample.
    Whole,
    /// By a `drop`.
    Dropped,
    /// By the speaker, or `pai-sound` never had its beginning.
    Failed,
}

/// `speaker/played`: which of an ask's samples have sounded, and when; about every 20 ms while it sounds. Said after
/// they have: what isn't on it was not heard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpeakerPlayed {
    /// The ask. Absent only as the answer to a `drop` of every ask's sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// The first of its samples in this stretch, and the one after the last. The same number: only `ended` is told.
    pub from: u64,
    pub to: u64,
    /// When they sounded, on the host's monotonic clock, by how much the card still had to play. How long the
    /// loudspeaker takes after that has never been measured.
    pub start_us: u64,
    pub end_us: u64,
    /// How loud, 0 to 1, on the scale of the ring's face.
    pub level: f32,
    /// The ask is over, and how. Told again for each `last` or `drop` that comes after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<PlayEnd>,
}

impl SpeakerPlayed {
    pub const TYPE: &str = "pai_msgs/SpeakerPlayed";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "speaker/played";
    pub const WRITERS: &[Writer] = &[Writer::new("pai-sound.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        match &self.of {
            Some(of) => check_id("of", of)?,
            None if self.ended == Some(PlayEnd::Dropped) => {}
            None => return invalid("sound of no ask".into()),
        }
        if self.from > self.to || self.start_us > self.end_us {
            return invalid("it ends before it begins".into());
        }
        if self.from == self.to && self.ended.is_none() {
            return invalid("nothing sounded and nothing ended".into());
        }
        if !(0.0..=1.0).contains(&self.level) {
            return invalid("level is not from 0 to 1".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn audio(sample_rate: u32) -> Audio {
        Audio {
            sample_rate,
            channels: 1,
            sample_format: Audio::S16LE.into(),
            sequence: 3,
        }
    }

    fn play() -> SpeakerPlay {
        SpeakerPlay {
            audio: audio(24_000),
            of: Some("say-1".into()),
            from: 480,
            last: false,
            drop: false,
        }
    }

    #[test]
    fn a_block_for_the_speaker_comes_back_as_it_was_given() {
        let given = play();
        let payload = sound_block(&given, &[1, 0, 255, 255]).unwrap();
        assert_eq!(SpeakerPlay::read(&payload).unwrap(), (given, vec![1, -1]));
        // Whoever knows only `Audio` reads it too.
        assert_eq!(Audio::split(&payload).unwrap().0, audio(24_000));
    }

    #[test]
    fn what_is_no_sound_for_the_speaker_is_refused() {
        type Change = fn(&mut SpeakerPlay);
        let refused = |change: Change, samples: &[u8]| {
            let mut play = play();
            change(&mut play);
            SpeakerPlay::read(&sound_block(&play, samples).unwrap()).is_err()
        };
        let most = vec![0; SpeakerPlay::MOST * 2];
        assert!(!refused(|_| {}, &most));
        assert!(!refused(|play| (play.of, play.drop) = (None, true), &[]));
        assert!(refused(|_| {}, &[most.as_slice(), &[0, 0]].concat()));
        assert!(refused(|_| {}, &[0]));
        assert!(refused(|play| play.of = None, &[0, 0]));
        assert!(refused(|play| play.of = Some("two words".into()), &[0, 0]));
        assert!(refused(|play| play.drop = true, &[0, 0]));
        assert!(refused(|play| play.audio.sample_rate = 16_000, &[0, 0]));
        assert!(refused(|play| play.audio.channels = 2, &[0, 0]));
    }

    /// The old voice's block, which says nothing of `own`, reads as "not known", and a block with it reads as `Audio`.
    #[test]
    fn whose_the_sound_was_may_be_not_known() {
        let old = audio(16_000).block(&[0, 0]).unwrap();
        assert_eq!(split_sound::<MicrophoneSound>(&old).unwrap().0.own, None);
        for own in [None, Some(true), Some(false)] {
            let sound = MicrophoneSound {
                audio: audio(16_000),
                own,
            };
            let payload = sound_block(&sound, &[7, 0]).unwrap();
            assert_eq!(split_sound(&payload).unwrap(), (sound, &[7, 0][..]));
            assert_eq!(Audio::split(&payload).unwrap().0, audio(16_000));
        }
        assert_eq!(
            old,
            sound_block(
                &MicrophoneSound {
                    audio: audio(16_000),
                    own: None
                },
                &[0, 0]
            )
            .unwrap()
        );
    }

    #[test]
    fn what_was_played_is_checked() {
        let said = SpeakerPlayed {
            of: Some("say-1".into()),
            from: 0,
            to: 480,
            start_us: 1_000,
            end_us: 21_000,
            level: 0.5,
            ended: None,
        };
        said.check().unwrap();
        let only_ended = SpeakerPlayed {
            to: 0,
            ended: Some(PlayEnd::Whole),
            ..said.clone()
        };
        only_ended.check().unwrap();
        SpeakerPlayed {
            of: None,
            ended: Some(PlayEnd::Dropped),
            ..only_ended.clone()
        }
        .check()
        .unwrap();
        for wrong in [
            SpeakerPlayed {
                of: None,
                ..said.clone()
            },
            SpeakerPlayed {
                of: None,
                ..only_ended.clone()
            },
            SpeakerPlayed {
                ended: None,
                ..only_ended
            },
            SpeakerPlayed {
                from: 481,
                ..said.clone()
            },
            SpeakerPlayed {
                end_us: 999,
                ..said.clone()
            },
            SpeakerPlayed {
                level: f32::NAN,
                ..said
            },
        ] {
            assert!(wrong.check().is_err(), "{wrong:?}");
        }
    }
}
