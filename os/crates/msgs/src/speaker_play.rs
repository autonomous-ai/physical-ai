//! The way to the speaker (contract 0.252, `docs/hear-and-speak.md`): the sound of an ask that
//! `pai-speak` was given (`speaker/play`), and what of it was heard (`speaker/played`), told by
//! `pai-sound`, which owns the card. Both are private: the sound is the lamp's words.
use crate::{Audio, Invalid, VoicePlayout, expression::identifier};
use pai_bus::{Declaration, Writer};
use serde::{Deserialize, Serialize};
use std::{io, time::Duration};

fn invalid<T>(why: &str) -> Result<T, Invalid> {
    Err(Invalid(why.to_owned()))
}

/// The header of a block of the lamp's sound to play (`speaker/play`): [`Audio::SPEAKER_SAMPLE_RATE`]
/// (24 kHz), one channel, signed 16 bits, low byte first. The payload is this header, a line end, then
/// the samples ([`Audio::ENCODING`]), as a microphone's block is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeakerPlay {
    /// The ask whose sound it is. Absent only with `drop`: everything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// How many samples of that ask came before this block. For a block lost on the way silence of
    /// its length is played, so that all after it sounds at its time.
    pub from: u64,
    /// On a first block, the answer paused between sentences for this scheduled call.
    /// It resumes from its own next sample after the call (contract 0.401).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// Nothing more comes of it: with `from` and this block's samples, its whole length is known.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub last: bool,
    /// What is still in hand of it is not played, nor any block of it that arrives later. No sound
    /// comes with it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drop: bool,
    /// On each block of a skill's warning, that somebody may be hurt (contract 0.529): it sounds as loud as the lamp may ever
    /// be, whatever volume was set, and never through a mute. Not on what the mind warns of by itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub warns: bool,
}

impl SpeakerPlay {
    pub const TYPE: &str = "pai_msgs/SpeakerPlay";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "speaker/play";
    /// Any other program could speak as the lamp.
    pub const WRITERS: &[Writer] = &[Writer::new("pai-speak.service", "pai")];
    /// The most samples in a block: 100 ms.
    pub const SAMPLES_MOST: usize = Audio::SPEAKER_SAMPLE_RATE as usize / 10;

    /// Blocks of 20 ms, while something is to be played.
    pub fn declaration() -> Declaration {
        Declaration {
            type_name: Self::TYPE.into(),
            version: Self::VERSION,
            ..Audio::speaker_declaration()
        }
    }

    /// A message's payload, checked.
    pub fn block(&self, samples: &[u8]) -> io::Result<Vec<u8>> {
        self.check(samples).map_err(refused)?;
        let mut payload = serde_json::to_vec(self)?;
        payload.push(b'\n');
        payload.extend_from_slice(samples);
        Ok(payload)
    }

    /// The header and the samples of a payload made by [`SpeakerPlay::block`], checked.
    pub fn split(payload: &[u8]) -> io::Result<(Self, &[u8])> {
        let end = payload.iter().position(|&byte| byte == b'\n');
        let Some(end) = end else {
            return Err(refused(Invalid("no line end after the header".into())));
        };
        let (header, samples) = (&payload[..end], &payload[end + 1..]);
        let play: Self = serde_json::from_slice(header)?;
        play.check(samples).map_err(refused)?;
        Ok((play, samples))
    }

    pub fn check(&self, samples: &[u8]) -> Result<(), Invalid> {
        match &self.of {
            Some(of) => identifier(of, "of")?,
            None if self.drop => {}
            None => return invalid("sound says whose it is"),
        }
        if let Some(before) = &self.before {
            identifier(before, "before")?;
            if self.drop || self.from != 0 || self.of.as_ref() == Some(before) {
                return invalid("only another ask's first block can go between sentences");
            }
        }
        if self.drop && (self.last || !samples.is_empty()) {
            return invalid("a drop comes alone");
        }
        if !self.drop && !self.last && samples.is_empty() {
            return invalid("a block has sound, or is the last");
        }
        if !samples.len().is_multiple_of(2) || samples.len() / 2 > Self::SAMPLES_MOST {
            return invalid("a block is whole samples, at most 100 ms of them");
        }
        Ok(())
    }
}

fn refused(why: Invalid) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.0)
}

/// How an ask's sound ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayedEnd {
    /// Every one of its samples sounded.
    Whole,
    /// [`SpeakerPlay::drop`] ended it.
    Dropped,
    /// The card failed, or a sample was lost on the way, or it knows nothing of it, as after a start of its own.
    Failed,
}

/// What of an ask was heard, and when (`speaker/played`): about every 20 ms while it sounds, and as it
/// ends. It is what left for the loudspeaker, not what was handed over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpeakerPlayed {
    /// The ask. Absent only as the answer to a drop of everything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// Which of its samples these were: from `from`, up to and without `to`. The same twice: none.
    pub from: u64,
    pub to: u64,
    /// When they sounded, on the lamp's clock, by how much the card still had to play.
    pub start_us: u64,
    pub end_us: u64,
    /// How loud, 0 to 1, for the ring and the body.
    pub level: f32,
    /// How loud the ask goes on right after `end_us`, one for each [`SpeakerPlayed::STRETCH`], as far as `pai-sound`
    /// has it in hand (contract 0.291): the head needs a moment to get to a word. A drop takes it back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub coming: Vec<f32>,
    /// Once the ask is over. Said again for each `last` or `drop` of it that comes after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<PlayedEnd>,
}

impl SpeakerPlayed {
    pub const TYPE: &str = "pai_msgs/SpeakerPlayed";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "speaker/played";
    pub const WRITERS: &[Writer] = &[Writer::new("pai-sound.service", "pai")];
    pub const STRETCH: Duration = Duration::from_millis(20);
    /// The most of what is coming in one message: the longest time ahead the old voice told it.
    pub const COMING_MOST: usize = 10;

    /// As often as `voice/playout`, whose place it takes.
    pub fn declaration() -> Declaration {
        Declaration {
            type_name: Self::TYPE.into(),
            version: Self::VERSION,
            ..VoicePlayout::declaration()
        }
    }

    pub fn check(&self) -> Result<(), Invalid> {
        match &self.of {
            Some(of) => identifier(of, "of")?,
            None if self.ended == Some(PlayedEnd::Dropped) && self.from == self.to => {}
            None => return invalid("what was heard says whose it was"),
        }
        if self.from > self.to || self.start_us > self.end_us {
            return invalid("what was heard ends after it began");
        }
        if (self.from == self.to) != (self.start_us == self.end_us) {
            return invalid("sound takes time, and no sound takes none");
        }
        if self.from == self.to && self.ended.is_none() {
            return invalid("it says what was heard, or how it ended");
        }
        if !(0.0..=1.0).contains(&self.level) {
            return invalid("the level is within 0 and 1");
        }
        if self.coming.len() > Self::COMING_MOST
            || self.coming.iter().any(|level| !(0.0..=1.0).contains(level))
        {
            return invalid("what is coming is a few levels, each within 0 and 1");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(of: Option<&str>, last: bool, drop: bool) -> SpeakerPlay {
        SpeakerPlay {
            before: None,
            of: of.map(str::to_owned),
            from: 480,
            last,
            drop,
            warns: false,
        }
    }

    #[test]
    fn a_block_comes_back_as_it_was_sent_a_line_end_in_its_sound_too() {
        let sound: Vec<u8> = (0..960)
            .map(|n| if n % 7 == 0 { b'\n' } else { 3 })
            .collect();
        let sent = play(Some("say-1"), false, false);
        let payload = sent.block(&sound).unwrap();
        assert_eq!(SpeakerPlay::split(&payload).unwrap(), (sent, &sound[..]));
        let header = serde_json::to_string(&play(Some("say-1"), false, false)).unwrap();
        assert_eq!(header, r#"{"of":"say-1","from":480}"#);
    }

    #[test]
    fn a_block_says_whose_it_is_and_a_drop_comes_alone() {
        let sound = [0u8; 4];
        let long = vec![0u8; 2 * SpeakerPlay::SAMPLES_MOST + 2];
        for (of, last, drop, samples, good) in [
            (Some("say-1"), false, false, &sound[..], true),
            (Some("say-1"), true, false, &sound[..], true),
            (Some("say-1"), true, false, &[], true),
            (Some("say-1"), false, true, &[], true),
            (None, false, true, &[], true),
            (None, false, false, &sound[..], false),
            (Some(""), false, false, &sound[..], false),
            (Some("say-1"), false, false, &[], false),
            (Some("say-1"), false, true, &sound[..], false),
            (Some("say-1"), true, true, &[], false),
            (Some("say-1"), false, false, &sound[..3], false),
            (Some("say-1"), false, false, &long[..], false),
        ] {
            let block = play(of, last, drop);
            assert_eq!(block.block(samples).is_ok(), good, "{block:?}");
            let mut raw = serde_json::to_vec(&block).unwrap();
            raw.push(b'\n');
            raw.extend_from_slice(samples);
            assert_eq!(SpeakerPlay::split(&raw).is_ok(), good, "read: {block:?}");
        }
        assert!(SpeakerPlay::split(b"{}").is_err());
    }

    #[test]
    fn what_was_heard_says_whose_and_which_and_when() {
        let heard = SpeakerPlayed {
            of: Some("say-1".into()),
            from: 480,
            to: 960,
            start_us: 1_000,
            end_us: 21_000,
            level: 0.4,
            coming: Vec::new(),
            ended: None,
        };
        let good = |change: fn(&mut SpeakerPlayed)| {
            let mut heard = heard.clone();
            change(&mut heard);
            heard.check().is_ok()
        };
        let none = |heard: &mut SpeakerPlayed| (heard.to, heard.end_us) = (480, 1_000);
        assert!(good(|_| {}));
        assert!(good(|heard| heard.ended = Some(PlayedEnd::Whole)));
        assert!(good(|heard| heard.coming = vec![0.5; 10]));
        assert!(!good(|heard| heard.coming = vec![0.5; 11]));
        assert!(!good(|heard| heard.coming = vec![1.5]));
        for ended in [PlayedEnd::Whole, PlayedEnd::Dropped, PlayedEnd::Failed] {
            let mut over = heard.clone();
            none(&mut over);
            assert!(over.check().is_err(), "nothing said");
            over.ended = Some(ended);
            assert!(over.check().is_ok(), "{ended:?}");
            over.of = None;
            let everything = ended == PlayedEnd::Dropped;
            assert_eq!(over.check().is_ok(), everything, "{ended:?}");
        }
        assert!(!good(|heard| heard.of = None));
        assert!(!good(|heard| heard.to = 0));
        assert!(!good(|heard| heard.end_us = 0));
        assert!(!good(|heard| heard.end_us = heard.start_us));
        assert!(!good(|heard| heard.level = f32::NAN));
        assert!(!good(|heard| heard.level = 1.1));
    }

    /// Each is taken from one program alone, and neither is one of the microphones.
    #[test]
    fn both_topics_are_declared_with_their_writers() {
        for (topic, kind, writers, unit) in [
            (
                SpeakerPlay::TOPIC,
                SpeakerPlay::TYPE,
                SpeakerPlay::WRITERS,
                "pai-speak.service",
            ),
            (
                SpeakerPlayed::TOPIC,
                SpeakerPlayed::TYPE,
                SpeakerPlayed::WRITERS,
                "pai-sound.service",
            ),
        ] {
            let declared = crate::declaration_of(topic).unwrap();
            assert_eq!(declared.type_name, kind);
            assert_eq!(declared.kind, pai_bus::Kind::Event);
            assert_eq!(writers, [Writer::new(unit, "pai")]);
            assert!(!Audio::TOPICS.contains(&topic));
        }
    }
}
