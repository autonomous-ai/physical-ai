//! Where the sentence the lamp is saying ends (contract 0.275). A talk that makes room for something a
//! person asked to be told ends there, and never in the middle of its words. `pai-speak` says where
//! each piece of its words lies in the ask's sound (`voice/saying`), in the samples that
//! `speaker/played` tells as they sound. The voice before it says where each sentence lies in the sound
//! of its answer (`voice/sentence`), and which of that sound plays when (`voice/playout`).
use pai_msgs::{Audio, SpeakerPlayed, VoicePlayout, VoiceSaying, VoiceSentence};
use std::time::Duration;

/// Nothing sounds any more once the newest piece of sound is over for this long.
const JOIN_US: u64 = 100_000;

/// Whose sound it is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Of {
    /// The old voice's answer, by its request.
    Request(u64),
    /// An ask of `pai-speak`'s.
    Ask(String),
}

/// Where a piece of the words lies in their sound.
struct Lies {
    of: Of,
    /// How many characters of the words come before it, and its own.
    at: u32,
    characters: u32,
    /// When it ends in the sound; none while that is still coming.
    to_us: Option<u64>,
}

/// The newest words the voice says, by their sound. The sound and the sentences come on two topics, so
/// each knows the words it is of: the last sound of the answer before may come after the first
/// sentence of the next.
#[derive(Default)]
pub struct Sounding {
    /// Whose sound it is, how much of it was told, and when the last of that ends, on the host's clock.
    of: Option<Of>,
    told_us: u64,
    until_us: u64,
    /// Where the sentences of the words told last lie.
    sentences: Vec<Lies>,
}

impl Sounding {
    /// A piece of its sound, when it plays, and how many before it were `lost` on their way: those
    /// played too. Any other silence before it is the voice's own, and none of the sound.
    pub fn plays(&mut self, piece: &VoicePlayout, lost: u64) {
        let of = Some(Of::Request(piece.request));
        if self.of != of {
            (self.of, self.told_us, self.until_us) = (of, 0, 0);
        }
        let from_us = if self.told_us > 0 {
            let one_us = piece.end_us.saturating_sub(piece.start_us);
            let lost_us = lost.saturating_mul(one_us);
            piece.start_us.saturating_sub(lost_us).max(self.until_us)
        } else {
            piece.start_us
        };
        if piece.end_us > from_us {
            self.told_us += piece.end_us - from_us;
            self.until_us = piece.end_us;
        }
    }

    /// The same of `pai-speak`'s: each piece says itself how far into the ask's sound it is, so one
    /// lost costs nothing.
    pub fn played(&mut self, piece: &SpeakerPlayed) {
        if let Some(of) = &piece.of
            && piece.to > piece.from
        {
            self.of = Some(Of::Ask(of.clone()));
            self.told_us = in_us(piece.to);
            self.until_us = piece.end_us;
        }
    }

    /// Where a sentence of it lies, told again with its end once all its sound has come.
    pub fn sentence(&mut self, told: &VoiceSentence) {
        self.lies(Lies {
            of: Of::Request(told.request),
            at: told.at,
            characters: told.characters,
            to_us: told.to_ms.map(|to_ms| to_ms * 1_000),
        });
    }

    /// The same of `pai-speak`'s.
    pub fn saying(&mut self, told: &VoiceSaying) {
        self.lies(Lies {
            of: Of::Ask(told.of.clone()),
            at: told.at,
            characters: told.words.chars().count() as u32,
            to_us: told.to.map(in_us),
        });
    }

    fn lies(&mut self, told: Lies) {
        (self.sentences).retain(|had| had.of == told.of && had.at != told.at);
        let after = self.sentences.partition_point(|had| had.at < told.at);
        self.sentences.insert(after, told);
    }

    /// The sentence that sounds at `now_us`: how many characters of the words there are up to its end,
    /// and how long until then. None while nothing sounds, or its end isn't known yet.
    pub fn ends(&self, now_us: u64) -> Option<(u32, Duration)> {
        if self.told_us == 0 || now_us > self.until_us + JOIN_US {
            return None;
        }
        // How far into its sound the voice is now.
        let into_us = (self.told_us + now_us).saturating_sub(self.until_us);
        let this = (self.sentences.iter())
            .filter(|one| self.of.as_ref() == Some(&one.of))
            .find(|one| one.to_us.is_none_or(|to_us| to_us > into_us))?;
        let left_us = this.to_us? - into_us;
        let characters = this.at.saturating_add(this.characters);
        Some((characters, Duration::from_micros(left_us)))
    }
}

fn in_us(samples: u64) -> u64 {
    samples * 1_000_000 / u64::from(Audio::SPEAKER_SAMPLE_RATE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    fn sentence(request: u64, at: u32, characters: u32, ms: (u64, Option<u64>)) -> VoiceSentence {
        VoiceSentence {
            request,
            at,
            characters,
            from_ms: ms.0,
            to_ms: ms.1,
        }
    }

    /// The voice's 20 ms piece of `request` that plays at `start_us`.
    fn piece(request: u64, start_us: u64) -> VoicePlayout {
        VoicePlayout {
            stamp: pai_msgs::ClockStamp {
                clock_id: "boot".into(),
                at_us: start_us,
                sequence: 1,
            },
            session_id: "s".into(),
            turn: request,
            request,
            start_us,
            end_us: start_us + 20_000,
            level: 0.5,
        }
    }

    /// Sound of `request` from `from_us`, `ms` of it.
    fn play(sounding: &mut Sounding, request: u64, from_us: u64, ms: u64) {
        for at in 0..ms / 20 {
            sounding.plays(&piece(request, from_us + at * 20_000), 0);
        }
    }

    /// By `pai-speak`'s samples: the end of the sentence that sounds, though most of the telling was
    /// lost, and nothing by another ask's sentences or once its sound is over.
    #[test]
    fn what_pai_speak_says_ends_where_its_samples_do() {
        let rate = u64::from(Audio::SPEAKER_SAMPLE_RATE);
        let saying = |of: &str, at: u32, words: &str, s: (u64, Option<u64>)| VoiceSaying {
            of: of.into(),
            at,
            words: words.into(),
            from: s.0 * rate,
            to: s.1.map(|to| to * rate),
        };
        // The 20 ms up to `to_ms` into the ask's sound, over at `end_us`.
        let played = |of: &str, to_ms: u64, end_us: u64| SpeakerPlayed {
            of: Some(of.into()),
            from: (to_ms - 20) * rate / 1_000,
            to: to_ms * rate / 1_000,
            start_us: end_us - 20_000,
            end_us,
            level: 0.5,
            ended: None,
        };
        let mut sounding = Sounding::default();
        sounding.saying(&saying("d-1-s1", 0, "One day. ", (0, None)));
        sounding.played(&played("d-1-s1", 500, 100 * S));
        assert_eq!(sounding.ends(100 * S), None, "its end isn't known yet");
        sounding.saying(&saying("d-1-s1", 0, "One day. ", (0, Some(2))));
        sounding.saying(&saying("d-1-s1", 9, "A whale came.", (2, Some(5))));
        let ends = |at: u32, ms: u64| Some((at, Duration::from_millis(ms)));
        assert_eq!(sounding.ends(100 * S), ends(9, 1_500));
        // Two seconds and a half of its sound went by untold.
        sounding.played(&played("d-1-s1", 3_000, 102 * S + 500_000));
        assert_eq!(sounding.ends(102 * S + 500_000), ends(22, 2_000));
        assert_eq!(sounding.ends(103 * S), None, "nothing sounds any more");
        sounding.played(&played("d-2-s1", 500, 104 * S));
        assert_eq!(sounding.ends(104 * S), None, "another's");
    }

    /// Three pieces of four are lost on their way: the sound they were of played all the same. With a
    /// pause of the voice's among them, only what was lost is counted.
    #[test]
    fn sound_whose_telling_was_lost_has_played_too() {
        let mut sounding = Sounding::default();
        sounding.sentence(&sentence(7, 0, 20, (0, Some(3_000))));
        for at in 0..25 {
            let lost = if at == 0 { 0 } else { 3 };
            sounding.plays(&piece(7, 100 * S + at * 80_000), lost);
        }
        // The last piece plays from 1.92 s to 1.94 s into the sound.
        let ends = |ms: u64| Some((20, Duration::from_millis(ms)));
        assert_eq!(sounding.ends(101 * S + 940_000), ends(1_060));
        // Two lost, and half a second of silence.
        sounding.plays(&piece(7, 102 * S + 480_000), 2);
        assert_eq!(sounding.ends(102 * S + 500_000), ends(1_000));
    }

    /// The sentences are told as they are made, each again with its end, and in any order.
    #[test]
    fn a_sentence_told_again_leaves_the_later_ones() {
        let mut sounding = Sounding::default();
        play(&mut sounding, 7, 100 * S, 2_000);
        sounding.sentence(&sentence(7, 20, 30, (1_000, Some(4_000))));
        sounding.sentence(&sentence(7, 0, 20, (0, None)));
        sounding.sentence(&sentence(7, 0, 20, (0, Some(1_000))));
        let ends = sounding.ends(101 * S + 500_000);
        assert_eq!(ends, Some((50, Duration::from_millis(2_500))));
    }

    #[test]
    fn a_sentence_ends_where_its_sound_does_a_pause_and_sound_told_ahead_included() {
        let mut sounding = Sounding::default();
        assert_eq!(sounding.ends(S), None, "nothing sounds");
        // Two seconds are told, half a second of them ahead.
        play(&mut sounding, 7, 100 * S, 2_000);
        sounding.sentence(&sentence(7, 0, 20, (0, None)));
        assert_eq!(sounding.ends(101 * S), None, "its end isn't known yet");
        sounding.sentence(&sentence(7, 0, 20, (0, Some(1_800))));
        sounding.sentence(&sentence(7, 20, 30, (1_800, Some(4_000))));
        let ends = |at: u32, ms: u64| Some((at, Duration::from_millis(ms)));
        assert_eq!(sounding.ends(101 * S + 500_000), ends(20, 300));
        assert_eq!(sounding.ends(101 * S + 900_000), ends(50, 2_100));
        // The voice held its breath for three seconds: the sentence ends three seconds later.
        assert_eq!(sounding.ends(103 * S), None);
        play(&mut sounding, 7, 105 * S, 1_000);
        assert_eq!(sounding.ends(105 * S + 500_000), ends(50, 1_500));
    }

    #[test]
    fn the_next_answer_has_its_own_sentences() {
        let mut sounding = Sounding::default();
        play(&mut sounding, 7, 100 * S, 1_000);
        sounding.sentence(&sentence(7, 0, 20, (0, Some(9_000))));
        play(&mut sounding, 8, 101 * S, 1_000);
        assert_eq!(sounding.ends(101 * S + 500_000), None);
        sounding.sentence(&sentence(8, 0, 5, (0, Some(800))));
        let ends = sounding.ends(101 * S + 500_000);
        assert_eq!(ends, Some((5, Duration::from_millis(300))));
        // The next one's first sentence comes before the last sound of this one.
        sounding.sentence(&sentence(9, 0, 9, (0, Some(700))));
        play(&mut sounding, 8, 102 * S, 20);
        assert_eq!(sounding.ends(102 * S), None);
        play(&mut sounding, 9, 103 * S, 200);
        let ends = sounding.ends(103 * S + 100_000);
        assert_eq!(ends, Some((9, Duration::from_millis(600))));
    }
}
