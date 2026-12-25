//! Where the sentence the lamp is saying ends (contract 0.275). The voice says where each sentence
//! lies in the sound of its answer (`voice/sentence`), and which of that sound plays when
//! (`voice/playout`). A talk that makes room for something a person asked to be told ends there, and
//! never in the middle of its words.
use pai_msgs::{VoicePlayout, VoiceSentence};
use std::time::Duration;

/// Nothing sounds any more once the newest piece of sound is over for this long.
const JOIN_US: u64 = 100_000;

/// The newest answer the voice says, by its sound. Its sound and its sentences come on two topics, so
/// each knows the answer it is of: the last sound of the answer before may come after the first
/// sentence of the next.
#[derive(Default)]
pub struct Sounding {
    /// The answer whose sound it is, how much of it was told, and when the last of that ends, on the
    /// host's clock.
    request: u64,
    told_us: u64,
    until_us: u64,
    /// Where the sentences of the answer told last lie.
    sentences: Vec<VoiceSentence>,
}

impl Sounding {
    /// A piece of its sound, when it plays, and how many before it were `lost` on their way: those
    /// played too. Any other silence before it is the voice's own, and none of the sound.
    pub fn plays(&mut self, piece: &VoicePlayout, lost: u64) {
        if self.request != piece.request {
            (self.request, self.told_us, self.until_us) = (piece.request, 0, 0);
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

    /// Where a sentence of it lies, told again with its end once all its sound has come.
    pub fn sentence(&mut self, told: VoiceSentence) {
        (self.sentences).retain(|had| had.request == told.request && had.at != told.at);
        let after = self.sentences.partition_point(|had| had.at < told.at);
        self.sentences.insert(after, told);
    }

    /// The sentence that sounds at `now_us`: how many characters of the answer's words there are up
    /// to its end, and how long until then. None while nothing sounds, or its end isn't known yet.
    pub fn ends(&self, now_us: u64) -> Option<(u32, Duration)> {
        if self.told_us == 0 || now_us > self.until_us + JOIN_US {
            return None;
        }
        // How far into its sound the voice is now.
        let into_us = (self.told_us + now_us).saturating_sub(self.until_us);
        let this = (self.sentences.iter())
            .filter(|one| one.request == self.request)
            .find(|one| one.to_ms.is_none_or(|to_ms| to_ms * 1_000 > into_us))?;
        let left_us = this.to_ms? * 1_000 - into_us;
        let characters = this.at.saturating_add(this.characters);
        Some((characters, Duration::from_micros(left_us)))
    }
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

    /// Three pieces of four are lost on their way: the sound they were of played all the same. With a
    /// pause of the voice's among them, only what was lost is counted.
    #[test]
    fn sound_whose_telling_was_lost_has_played_too() {
        let mut sounding = Sounding::default();
        sounding.sentence(sentence(7, 0, 20, (0, Some(3_000))));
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
        sounding.sentence(sentence(7, 20, 30, (1_000, Some(4_000))));
        sounding.sentence(sentence(7, 0, 20, (0, None)));
        sounding.sentence(sentence(7, 0, 20, (0, Some(1_000))));
        let ends = sounding.ends(101 * S + 500_000);
        assert_eq!(ends, Some((50, Duration::from_millis(2_500))));
    }

    #[test]
    fn a_sentence_ends_where_its_sound_does_a_pause_and_sound_told_ahead_included() {
        let mut sounding = Sounding::default();
        assert_eq!(sounding.ends(S), None, "nothing sounds");
        // Two seconds are told, half a second of them ahead.
        play(&mut sounding, 7, 100 * S, 2_000);
        sounding.sentence(sentence(7, 0, 20, (0, None)));
        assert_eq!(sounding.ends(101 * S), None, "its end isn't known yet");
        sounding.sentence(sentence(7, 0, 20, (0, Some(1_800))));
        sounding.sentence(sentence(7, 20, 30, (1_800, Some(4_000))));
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
        sounding.sentence(sentence(7, 0, 20, (0, Some(9_000))));
        play(&mut sounding, 8, 101 * S, 1_000);
        assert_eq!(sounding.ends(101 * S + 500_000), None);
        sounding.sentence(sentence(8, 0, 5, (0, Some(800))));
        let ends = sounding.ends(101 * S + 500_000);
        assert_eq!(ends, Some((5, Duration::from_millis(300))));
        // The next one's first sentence comes before the last sound of this one.
        sounding.sentence(sentence(9, 0, 9, (0, Some(700))));
        play(&mut sounding, 8, 102 * S, 20);
        assert_eq!(sounding.ends(102 * S), None);
        play(&mut sounding, 9, 103 * S, 200);
        let ends = sounding.ends(103 * S + 100_000);
        assert_eq!(ends, Some((9, Duration::from_millis(600))));
    }
}
