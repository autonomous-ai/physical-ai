//! The lamp's words and its moves together (`docs/brain-v3-contract.md`,
//! `voice/phrase`): the writer of the words marks a phrase ([`WordMark`]),
//! apart from the words, and `pai-voice` says when that phrase plays
//! ([`VoicePhrase`]). What a mark stands for, a move or a light, is known to
//! its writer and to `pai-act`, never to the voice.
use crate::brain_v3::check_id;
use crate::{Invalid, invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// A phrase of the lamp's words that something goes with. It is given no
/// later than the first word of its phrase.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordMark {
    /// The writer's own, one of a kind in its answer.
    pub id: String,
    /// How many characters of the whole answer's words come before the
    /// phrase, spaces and speech tags counted.
    pub at: u32,
}

impl WordMark {
    /// The most marks one answer has: past it, the rest are dropped.
    pub const MOST: usize = 32;

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("mark", &self.id)
    }
}

/// How the words a mark was in ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhrasesEnd {
    /// Played to their end.
    Done,
    /// Talked over, stopped, or never played: what still waits is dropped.
    Cut,
}

/// `voice/phrase`: a marked phrase plays at `at_us`, or, with `ended`, no
/// more of `of`'s phrases will. Said for words that had a mark, and no
/// others. Never any words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoicePhrase {
    /// The person's line the words answer, or the `voice/say` ask that had
    /// them said.
    pub of: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    /// When the phrase's sound starts at the speaker, on the host's
    /// monotonic clock, at most [`Self::AHEAD_US`] from now; with `ended`,
    /// when that was known.
    pub at_us: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<PhrasesEnd>,
}

impl VoicePhrase {
    pub const TYPE: &str = "pai_msgs/VoicePhrase";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "voice/phrase";
    /// The longest a phrase is told before it plays, so that a move can be
    /// on its beat.
    pub const AHEAD_US: u64 = 250_000;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("of", &self.of)?;
        match (&self.mark, self.ended) {
            (Some(mark), None) => check_id("mark", mark),
            (None, Some(_)) => Ok(()),
            _ => invalid("a phrase has a mark or an end, and not both".to_owned()),
        }
    }
}

/// `voice/now`: which person's line the voice answers now, from the moment it takes the answer on,
/// before its first word, until it is over. Never any words. `pai-act` gives the voice to nobody
/// else meanwhile. Kept, so a lost message is mended by the next.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceNow {
    /// The line's id, or, for one with none (typed at a computer), an id the voice gave it. None: it
    /// answers nobody, also when an answer was cut unheard and may still be said.
    pub answers: Option<String>,
    /// Since when that has been so, on the lamp's one clock.
    pub since_us: u64,
}

impl VoiceNow {
    pub const TYPE: &str = "pai_msgs/VoiceNow";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "voice/now";
    /// Said at once on a change, and once a second.
    pub const EVERY: Duration = Duration::from_secs(1);
    /// Good for three periods, as `body/now`: a voice gone answers nobody.
    pub const LASTS: Duration = Duration::from_secs(3);
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-voice.service", "root")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        match &self.answers {
            Some(line) => check_id("answers", line),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_phrase_has_a_mark_or_an_end_and_reads_as_the_contract_writes_it() {
        let starts: VoicePhrase =
            serde_json::from_value(json!({"of": "line-7", "mark": "m1", "at_us": 5})).unwrap();
        assert_eq!(starts.check(), Ok(()));
        assert_eq!((starts.mark.as_deref(), starts.ended), (Some("m1"), None));
        let ended = VoicePhrase {
            of: "line-7".into(),
            mark: None,
            at_us: 9,
            ended: Some(PhrasesEnd::Cut),
        };
        assert_eq!(ended.check(), Ok(()));
        assert_eq!(
            serde_json::to_value(&ended).unwrap(),
            json!({"of": "line-7", "at_us": 9, "ended": "cut"})
        );
        for bad in [
            json!({"of": "line-7", "at_us": 5}),
            json!({"of": "line-7", "mark": "m1", "at_us": 5, "ended": "done"}),
            json!({"of": "a line", "mark": "m1", "at_us": 5}),
            json!({"of": "line-7", "mark": "", "at_us": 5}),
        ] {
            let phrase: VoicePhrase = serde_json::from_value(bad.clone()).unwrap();
            assert!(phrase.check().is_err(), "{bad}");
        }
    }
}
