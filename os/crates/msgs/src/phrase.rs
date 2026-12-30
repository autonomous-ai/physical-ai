//! The lamp's words and its moves together (`docs/brain-v3-contract.md`,
//! `voice/phrase`): the writer of the words marks a phrase ([`WordMark`]),
//! apart from the words, and `pai-speak` says when that phrase plays
//! ([`VoicePhrase`]). What a mark stands for, a move or a light, is known to
//! its writer and to `pai-act`, never to the voice.
use crate::brain_v3::check_id;
use crate::{Invalid, invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// A phrase of the lamp's words that something goes with. It is given no
/// later than the first word of its phrase.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordMark {
    /// The writer's own, one of a kind in its answer.
    pub id: String,
    /// How many characters of the whole answer's words come before the
    /// phrase, spaces and speech tags counted.
    pub at: u32,
    /// How the voice says that phrase, up to the end of its sentence, in plain words: the marked
    /// act's own ([`crate::NamedAct::voice`], contract 0.221). A voice that can't leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    /// It is a feeling, which a phrase isn't over with: the voice says every sentence from here on so, up to the next mark
    /// that holds. One with no `voice` is calm: from there on nothing is told to the voice.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub holds: bool,
}

impl WordMark {
    /// The most marks one answer has: past it, the rest are dropped.
    pub const MOST: usize = 32;

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("mark", &self.id)?;
        self.voice.as_deref().map_or(Ok(()), Self::check_voice)
    }

    /// Words the voice is told in square brackets, so with none of their own.
    pub(crate) fn check_voice(voice: &str) -> Result<(), Invalid> {
        let most = crate::ThoughtStep::TEXT_MOST;
        crate::brain_thought::check_text("how the voice says it", voice, most, false)?;
        if voice.contains(['[', ']']) || voice.trim().is_empty() {
            return Err(Invalid(format!("{voice:?} can't be told to the voice")));
        }
        Ok(())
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

/// `voice/sentence`: a piece of the lamp's own words, most often a sentence, and where its sound lies
/// in the sound of the answer it is part of (contract 0.236). Said as that piece's sound begins to
/// come, and once more with its end as all of it has: speech is made faster than it plays, so mostly
/// before a word of it is heard. By the answer's sound and not by the clock, so a pause in it changes
/// nothing: `voice/playout` tells how much of it has played. Never any words: `voice/said` has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceSentence {
    /// The turn it is said in, as `voice/playout` names it.
    pub request: u64,
    /// How many characters of the whole answer's words come before it, as a [`WordMark`]'s.
    pub at: u32,
    /// How many it has itself.
    pub characters: u32,
    /// Where in the answer's sound its own begins, in milliseconds.
    pub from_ms: u64,
    /// Where it ends; none while its sound is still coming.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_ms: Option<u64>,
}

impl VoiceSentence {
    pub const TYPE: &str = "pai_msgs/VoiceSentence";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "voice/sentence";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.characters == 0 {
            return invalid("a sentence with no words".to_owned());
        }
        match self.to_ms {
            Some(to_ms) if to_ms <= self.from_ms => {
                invalid(format!("it ends at {to_ms}, not after {}", self.from_ms))
            }
            _ => Ok(()),
        }
    }
}

/// `voice/saying`: a piece of what `pai-speak` says, most often a sentence, with its words and where
/// they lie in the ask's sound (contract 0.292). Said as that piece's sound begins to come, before any
/// of it is heard, and once more with its end as all of it has. Counted in the samples that
/// `speaker/played` counts, so with it a listener knows when each of the lamp's own words sounds. A sentence begun
/// once more, as somebody spoke in the middle of it, is said again with the same `at` and its new `from`: the newest
/// holds (contract 0.476).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceSaying {
    /// A private read. Local echo rejection needs these words, but they must not enter a model request.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private_read: bool,
    /// The ask, as `speaker/played` names it.
    pub of: String,
    /// How many characters of the ask's words come before it.
    pub at: u32,
    /// Its own.
    pub words: String,
    /// The sample of the ask's sound that its own begins at.
    pub from: u64,
    /// The sample it ends before; none while its sound is still coming.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<u64>,
}

/// Short forms whose dot ends no sentence, as the first voice has them (`hal` realtime_turn.py).
const SHORT_FORMS: [&str; 12] = [
    "mr", "mrs", "ms", "dr", "prof", "sr", "jr", "st", "vs", "etc", "e.g", "i.e",
];

impl VoiceSaying {
    pub const TYPE: &str = "pai_msgs/VoiceSaying";
    pub const VERSION: u32 = 1;
    /// Stays on the lamp ([`crate::STAYS_ON_THE_LAMP`]).
    pub const TOPIC: &str = "voice/saying";

    /// Whether `mark` can end a sentence, with a space after it: "3.5" is one word.
    pub fn ends_a_sentence(mark: char) -> bool {
        matches!(mark, '.' | '!' | '?' | '。' | '！' | '？')
    }

    /// Whether a sentence is over at the end of `words`, as the first voice judged it (`hal` realtime_turn.py
    /// split_completed_prefix): a dot behind a number, a lone letter or a short form such as "Dr." or "e.g." ends none, so
    /// "Dr. Lan is here." is one sentence and isn't voiced in two halves (#13224).
    pub fn ends_a_sentence_in(words: &str) -> bool {
        let words = words.trim_end();
        let Some(mark) = words.chars().next_back() else {
            return false;
        };
        if mark != '.' {
            return Self::ends_a_sentence(mark);
        }
        let before = &words[..words.len() - 1];
        if before.ends_with(|c: char| c.is_ascii_digit()) {
            return false;
        }
        let token = before.rsplit(char::is_whitespace).next().unwrap_or("");
        let token = token
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        !token.is_empty() && token.chars().count() > 1 && !SHORT_FORMS.contains(&token.as_str())
    }

    /// Where in `words` the sentence begins that is broken off before the byte `at`, at a word's beginning; `at` itself
    /// between two sentences. The voice cuts the words it is given by the same marks, and begins a broken sentence once more
    /// from there (contract 0.476).
    pub fn sentence_begins(words: &str, at: usize) -> usize {
        let mut after =
            (words[..at].char_indices().rev()).map(|(place, c)| (place + c.len_utf8(), c));
        let from = after
            .find(|(after, c)| {
                Self::ends_a_sentence(*c)
                    && words[*after..].starts_with(char::is_whitespace)
                    && Self::ends_a_sentence_in(&words[..*after])
            })
            .map_or(0, |(after, _)| after);
        words.len() - words[from..].trim_start().len()
    }

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("of", &self.of)?;
        if self.words.trim().is_empty() {
            return invalid("a piece with no words".to_owned());
        }
        match self.to {
            Some(to) if to <= self.from => {
                invalid(format!("it ends at {to}, not after {}", self.from))
            }
            _ => Ok(()),
        }
    }
}

/// `voice/now`: which line of a person's the voice is answering now
/// (contract 0.120), kept, so one lost is made good within a second. Never
/// any words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceNow {
    /// The line, from when it is settled as said to the lamp, before its answer
    /// is asked, until that answer is over or cut, or none comes; none while the
    /// voice answers nobody. The id is `hearing/line`'s.
    pub answers: Option<String>,
    /// When it was so, on the host's monotonic clock.
    pub at_us: u64,
    /// The voice has none of that answer yet (contract 0.386): somebody waits for it, and whether it
    /// comes only the mind knows. Absent once the voice has it, and from a writer that doesn't say.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub owed: bool,
    /// That answer stands still, as somebody speaks (contract 0.405). Absent while it sounds, and from a writer that
    /// doesn't say.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silent: bool,
    /// How many of its characters were heard until it stood still (contract 0.405). To the last whole word, spaces left
    /// out, as `act/progress` tells it at the end. Absent when nobody heard any of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<u32>,
}

impl VoiceNow {
    pub const TYPE: &str = "pai_msgs/VoiceNow";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "voice/now";
    /// Why the voice doesn't take a line of the mind's that answers nobody: somebody is owed an answer,
    /// which goes first. The mind asks again after it. What a person set to sound at its time (`rings`) is taken all the same.
    pub const ANSWER_FIRST: &str = "answer_first";
    /// How often it is said, beside on a change.
    pub const EVERY: std::time::Duration = std::time::Duration::from_secs(1);

    /// How long one is good for (contract 0.120): one older is of a voice that is gone.
    pub const GOOD_FOR: std::time::Duration = std::time::Duration::from_secs(3);

    /// When it changes, and once a second.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::GOOD_FOR)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.silent && (self.answers.is_none() || self.owed) {
            return invalid("only an answer the voice has stands still".to_owned());
        }
        if self.heard.is_some() && !self.silent {
            return invalid("how much was heard is told where it stands still".to_owned());
        }
        self.answers
            .as_deref()
            .map_or(Ok(()), |line| check_id("answers", line))
    }
}

/// `voice/care`: the line with a place to turn that the voice says to somebody who may mean to
/// harm themselves (#7689), and whether it says it now (contract 0.186). Kept, and said before the
/// line it is about is handed over. The voice's own line, never a word of a person's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceCare {
    /// The line for the lamp's region and language, whole.
    pub line: String,
    /// The voice says it by itself, right after the next answer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follows: bool,
    /// It said it a moment ago, and says it again by itself only when asked who to call.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub said: bool,
    /// The lamp keeps still for somebody, its care hold (contract 0.277): the body makes no move of
    /// its own and plays a plain nod only. True for as long as the voice holds what nobody asked for.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub still: bool,
    /// When it was so, on the host's monotonic clock.
    pub at_us: u64,
}

impl VoiceCare {
    pub const TYPE: &str = "pai_msgs/VoiceCare";
    pub const VERSION: u32 = 1;
    /// Stays on the lamp ([`crate::STAYS_ON_THE_LAMP`]), and no skill reads it.
    pub const TOPIC: &str = "voice/care";
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-voice.service", "root")];
    /// How often it is said, beside on a change.
    pub const EVERY: std::time::Duration = std::time::Duration::from_secs(1);
    /// How long `still` is good for: as every word the voice keeps, one older is of a voice that is gone.
    pub const GOOD_FOR: std::time::Duration = VoiceNow::GOOD_FOR;

    /// When it changes, and once a second.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).every(Self::EVERY)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.line.trim().is_empty() {
            return invalid("the care line has no words".to_owned());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_answer_names_its_line_or_nobodys() {
        let answers: VoiceNow =
            serde_json::from_value(json!({"answers": "line-7", "at_us": 5})).unwrap();
        assert_eq!(answers.check(), Ok(()));
        let nobody = VoiceNow {
            answers: None,
            at_us: 9,
            owed: false,
            silent: false,
            heard: None,
        };
        assert_eq!(nobody.check(), Ok(()));
        assert_eq!(
            serde_json::to_value(&nobody).unwrap(),
            json!({"answers": null, "at_us": 9})
        );
        let owed: VoiceNow =
            serde_json::from_value(json!({"answers": "line-7", "at_us": 5, "owed": true})).unwrap();
        assert!(owed.owed && !answers.owed);
        for (more, good) in [
            (
                json!({"answers": "line-7", "silent": true, "heard": 14}),
                true,
            ),
            (json!({"answers": "line-7", "silent": true}), true),
            (json!({"answers": "line-7", "heard": 3}), false),
            (
                json!({"answers": "line-7", "silent": true, "owed": true}),
                false,
            ),
            (json!({"answers": null, "silent": true}), false),
        ] {
            let mut said = more.clone();
            said["at_us"] = json!(5);
            let now: VoiceNow = serde_json::from_value(said).unwrap();
            assert_eq!(now.check().is_ok(), good, "{more}");
        }
        let bad = VoiceNow {
            answers: Some("a line".into()),
            ..nobody
        };
        assert!(bad.check().is_err());
    }

    #[test]
    fn the_care_line_always_has_its_words() {
        let care: VoiceCare =
            serde_json::from_value(json!({"line": "Call 988.", "at_us": 5})).unwrap();
        assert_eq!(care.check(), Ok(()));
        assert!(!care.follows && !care.said && !care.still);
        let none = VoiceCare {
            line: " ".into(),
            ..care
        };
        assert!(none.check().is_err());
    }

    #[test]
    fn a_sentence_has_words_and_ends_after_it_begins() {
        let coming: VoiceSentence =
            serde_json::from_value(json!({"request": 7, "at": 0, "characters": 11, "from_ms": 0}))
                .unwrap();
        assert_eq!((coming.check(), coming.to_ms), (Ok(()), None));
        let whole = VoiceSentence {
            to_ms: Some(900),
            ..coming
        };
        assert_eq!(whole.check(), Ok(()));
        assert_eq!(
            serde_json::to_value(whole).unwrap(),
            json!({"request": 7, "at": 0, "characters": 11, "from_ms": 0, "to_ms": 900})
        );
        for bad in [
            VoiceSentence {
                characters: 0,
                ..whole
            },
            VoiceSentence {
                from_ms: 900,
                ..whole
            },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }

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
