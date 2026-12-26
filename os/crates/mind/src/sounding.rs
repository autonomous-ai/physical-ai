//! Where the sentence the lamp is saying ends (contract 0.275). `pai-speak` says where each sentence lies in the sound
//! of its answer (`voice/saying`), and the speaker which of that sound plays when (`speaker/played`). A talk that makes
//! room for something a person asked to be told ends there, and never in the middle of its words.
use pai_msgs::{Audio, SpeakerPlayed, VoiceSaying};
use std::time::Duration;

/// Nothing sounds any more once the newest piece of sound is over for this long.
const JOIN_US: u64 = 100_000;

/// The newest answer the lamp says, by its sound. Its sound and its sentences come on two topics, so each knows the ask
/// it is of: the last sound of the answer before may come after the first sentence of the next.
#[derive(Default)]
pub struct Sounding {
    /// The ask whose sound it is, up to which of its samples it has played, and when the last of those is over, on the
    /// host's clock.
    of: String,
    to: u64,
    end_us: u64,
    /// The sentences of the ask told last.
    sentences: Vec<VoiceSaying>,
}

impl Sounding {
    /// Some of an ask's sound, and when it plays.
    pub fn plays(&mut self, played: SpeakerPlayed) {
        // Only that an ask is over, or read before.
        let Some(of) = played.of.filter(|_| played.to > played.from) else {
            return;
        };
        if of != self.of || played.to > self.to {
            (self.of, self.to, self.end_us) = (of, played.to, played.end_us);
        }
    }

    /// Where a sentence of it lies, told again with its end once all its sound has come.
    pub fn sentence(&mut self, told: VoiceSaying) {
        (self.sentences).retain(|had| had.of == told.of && had.at != told.at);
        let after = self.sentences.partition_point(|had| had.at < told.at);
        self.sentences.insert(after, told);
    }

    /// The sentence that sounds at `now_us`: how many characters of the answer's words there are up
    /// to its end, and how long until then. None while nothing sounds, or its end isn't known yet, as
    /// while its first words sound, which are a piece by themselves.
    pub fn ends(&self, now_us: u64) -> Option<(u32, Duration)> {
        if self.to == 0 || now_us > self.end_us + JOIN_US {
            return None;
        }
        let us = |samples: u64| samples * 1_000_000 / u64::from(Audio::SPEAKER_SAMPLE_RATE);
        // How far into its sound the lamp is now.
        let into_us = us(self.to).saturating_sub(self.end_us.saturating_sub(now_us));
        let this = (self.sentences.iter())
            .filter(|one| one.of == self.of)
            .find(|one| one.to.is_none_or(|to| us(to) > into_us))
            .filter(|one| !one.goes_on)?;
        let left_us = us(this.to?) - into_us;
        let characters = this.at + this.words.chars().count() as u32;
        Some((characters, Duration::from_micros(left_us)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;
    /// Samples in a millisecond.
    const MS: u64 = Audio::SPEAKER_SAMPLE_RATE as u64 / 1_000;

    fn sentence(of: &str, at: u32, characters: usize, ms: (u64, Option<u64>)) -> VoiceSaying {
        VoiceSaying {
            of: of.into(),
            at,
            words: "é".repeat(characters),
            from: ms.0 * MS,
            to: ms.1.map(|ms| ms * MS),
            goes_on: false,
        }
    }

    /// What `of` has played up to `to_ms` of its sound, the last 20 ms of it until `end_us`.
    fn played(of: &str, to_ms: u64, end_us: u64) -> SpeakerPlayed {
        SpeakerPlayed {
            of: Some(of.into()),
            from: (to_ms - 20) * MS,
            to: to_ms * MS,
            start_us: end_us - 20_000,
            end_us,
            level: 0.5,
            coming: Vec::new(),
            ended: None,
        }
    }

    fn ends(at: u32, ms: u64) -> Option<(u32, Duration)> {
        Some((at, Duration::from_millis(ms)))
    }

    /// The sentences are told as they are made, each again with its end, and in any order.
    #[test]
    fn a_sentence_told_again_leaves_the_later_ones() {
        let mut sounding = Sounding::default();
        sounding.plays(played("a-1", 1_500, 101 * S + 500_000));
        sounding.sentence(sentence("a-1", 20, 30, (1_000, Some(4_000))));
        sounding.sentence(sentence("a-1", 0, 20, (0, None)));
        sounding.sentence(sentence("a-1", 0, 20, (0, Some(1_000))));
        assert_eq!(sounding.ends(101 * S + 500_000), ends(50, 2_500));
    }

    #[test]
    fn a_sentence_ends_where_its_sound_does_a_pause_and_sound_told_ahead_included() {
        let mut sounding = Sounding::default();
        assert_eq!(sounding.ends(S), None, "nothing sounds");
        // Two seconds are told, half a second of them ahead.
        sounding.plays(played("a-1", 2_000, 102 * S));
        sounding.sentence(sentence("a-1", 0, 20, (0, None)));
        assert_eq!(sounding.ends(101 * S), None, "its end isn't known yet");
        sounding.sentence(sentence("a-1", 0, 20, (0, Some(1_800))));
        sounding.sentence(sentence("a-1", 20, 30, (1_800, Some(4_000))));
        assert_eq!(sounding.ends(101 * S + 500_000), ends(20, 300));
        assert_eq!(sounding.ends(101 * S + 900_000), ends(50, 2_100));
        // The voice held its breath for three seconds: the sentence ends three seconds later.
        assert_eq!(sounding.ends(103 * S), None);
        sounding.plays(played("a-1", 2_500, 105 * S + 500_000));
        assert_eq!(sounding.ends(105 * S + 500_000), ends(50, 1_500));
        // That it is over, or told again, says nothing of new sound.
        sounding.plays(SpeakerPlayed {
            from: 2_500 * MS,
            end_us: 109 * S,
            ..played("a-1", 2_500, 109 * S)
        });
        assert_eq!(sounding.ends(109 * S), None);
    }

    /// "Okay, I'm watching your" made room for another program's line, and nine seconds later came "desk
    /// again." (the test lamp, 26 Dec 23:30): the first words of a sentence are no end of one.
    #[test]
    fn the_first_words_of_a_sentence_are_no_end_of_it() {
        let mut sounding = Sounding::default();
        sounding.plays(played("a-1", 500, 101 * S));
        sounding.sentence(VoiceSaying {
            goes_on: true,
            ..sentence("a-1", 0, 24, (0, Some(900)))
        });
        sounding.sentence(sentence("a-1", 24, 11, (900, Some(1_700))));
        assert_eq!(sounding.ends(101 * S), None);
        sounding.plays(played("a-1", 1_000, 101 * S + 500_000));
        assert_eq!(sounding.ends(101 * S + 500_000), ends(35, 700));
    }

    #[test]
    fn the_next_answer_has_its_own_sentences() {
        let mut sounding = Sounding::default();
        sounding.plays(played("a-1", 1_000, 101 * S));
        sounding.sentence(sentence("a-1", 0, 20, (0, Some(9_000))));
        sounding.plays(played("a-2", 500, 101 * S + 500_000));
        assert_eq!(sounding.ends(101 * S + 500_000), None);
        sounding.sentence(sentence("a-2", 0, 5, (0, Some(800))));
        assert_eq!(sounding.ends(101 * S + 500_000), ends(5, 300));
        // The next one's first sentence comes before the last sound of this one.
        sounding.sentence(sentence("a-3", 0, 9, (0, Some(700))));
        sounding.plays(played("a-2", 520, 102 * S));
        assert_eq!(sounding.ends(102 * S), None);
        sounding.plays(played("a-3", 100, 103 * S + 100_000));
        assert_eq!(sounding.ends(103 * S + 100_000), ends(9, 600));
    }
}
