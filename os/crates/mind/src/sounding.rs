//! Where the sentence the lamp is saying ends (contract 0.275). The voice says where each sentence
//! lies in the sound of its answer (`voice/sentence`), and which of that sound plays when
//! (`voice/playout`). A talk that makes room for something a person asked to be told ends there, and
//! never in the middle of its words.
use pai_msgs::{VoicePlayout, VoiceSentence};
use std::time::Duration;

/// Sound this close to the piece before goes on from it, though a piece between was missed.
const JOIN_US: u64 = 100_000;

/// The newest answer the voice says, by its sound.
#[derive(Default)]
pub struct Sounding {
    request: u64,
    /// How much of its sound was told, and when the last of that ends, on the host's clock.
    told_us: u64,
    until_us: u64,
    sentences: Vec<VoiceSentence>,
}

impl Sounding {
    /// The answer `request` is the one said now.
    fn of(&mut self, request: u64) {
        if self.request != request {
            *self = Self {
                request,
                ..Self::default()
            };
        }
    }

    /// A piece of its sound, and when it plays.
    pub fn plays(&mut self, piece: &VoicePlayout) {
        self.of(piece.request);
        let goes_on = self.told_us > 0 && piece.start_us < self.until_us + JOIN_US;
        let from_us = if goes_on {
            self.until_us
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
        self.of(told.request);
        self.sentences.retain(|had| had.at < told.at);
        self.sentences.push(told);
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

    /// Sound of `request` from `from_us`, `ms` of it, in the voice's 20 ms pieces.
    fn play(sounding: &mut Sounding, request: u64, from_us: u64, ms: u64) {
        for piece in 0..ms / 20 {
            let start_us = from_us + piece * 20_000;
            sounding.plays(&VoicePlayout {
                stamp: pai_msgs::ClockStamp {
                    clock_id: "boot".into(),
                    at_us: start_us,
                    sequence: piece,
                },
                session_id: "s".into(),
                turn: request,
                request,
                start_us,
                end_us: start_us + 20_000,
                level: 0.5,
            });
        }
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
    }
}
