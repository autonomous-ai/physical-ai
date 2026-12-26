//! Whose voice goes on in an open line: the one that called the lamp, or another that was there before it.
//!
//! A line ends when it grows quiet, and with a radio on it never does. Here is only which piece of the sound is asked about
//! next, and what an answer means for the line; whose voice a piece is, `pai-same-voice` says (`voices/goes_on`, contract
//! 0.331). Where the asker's voice went is where they stopped, so that is a pause of theirs. Whether they have finished is
//! asked of the mind, as at any other pause: a comparison can be wrong in a long request.
use pai_msgs::{GoesOn, GoesOnAsk, VoiceOf};

/// The sound one print is made of.
const PIECE: usize = GoesOn::PIECE_SAMPLES;
/// From one piece's beginning to the next's: a print takes about 0.24 s of a core on the lamp, one at a time.
const STEP: usize = PIECE / 3;
/// Kept from before the name: two pieces, which make the other voice's print.
pub const BEFORE: usize = 2 * PIECE;

/// What an answer says of the asker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// Their voice is gone: they spoke up to this sample of the line.
    Gone(usize),
    /// They speak again.
    Back,
}

/// What was asked and has no answer yet.
#[derive(Clone, Copy, PartialEq)]
enum Asked {
    Voice,
    Piece(usize),
}

/// A line the lamp was called in.
pub struct Voices {
    line: String,
    /// The pieces before the name, not asked about yet.
    before: Vec<Vec<i16>>,
    /// Where the name begins in the line's sound.
    called: usize,
    asker_told: bool,
    asked: Option<Asked>,
    /// Where the newest piece asked about begins.
    reached: usize,
    /// Where the first piece of the other's begins, since the asker is gone.
    gone: Option<usize>,
    whole: bool,
}

impl Voices {
    /// The lamp's name begins at sample `called` of `line`, and `before` was heard before it. None when that is too short:
    /// then nobody else spoke.
    pub fn new(line: String, before: &[i16], called: usize) -> Option<Self> {
        let before: Vec<_> = before.rchunks_exact(PIECE).map(<[i16]>::to_vec).collect();
        (!before.is_empty()).then_some(Self {
            line,
            before,
            called,
            asker_told: false,
            asked: None,
            reached: called,
            gone: None,
            whole: false,
        })
    }

    pub fn line(&self) -> &str {
        &self.line
    }

    pub fn is_gone(&self) -> bool {
        self.gone.is_some()
    }

    /// What to ask next, of the line's sound up to its last speech. One at a time: the newest piece there is, so that slow
    /// answers never put it further behind.
    pub fn next(&mut self, spoken: &[i16]) -> Option<(GoesOnAsk, Vec<i16>)> {
        if self.asked.is_some() {
            return None;
        }
        let (of, sound, asked) = if let Some(piece) = self.before.pop() {
            (Some(VoiceOf::Other), piece, Asked::Voice)
        } else {
            let newest = spoken.len().checked_sub(self.called + PIECE)?;
            if self.asker_told {
                let from = self.called + newest / STEP * STEP;
                if from <= self.reached {
                    return None;
                }
                self.reached = from;
                let piece = spoken[from..from + PIECE].to_vec();
                (None, piece, Asked::Piece(from))
            } else {
                self.asker_told = true;
                let piece = spoken[self.called..self.called + PIECE].to_vec();
                (Some(VoiceOf::Asker), piece, Asked::Voice)
            }
        };
        self.asked = Some(asked);
        let line = self.line.clone();
        Some((GoesOnAsk { line, of }, sound))
    }

    /// The answer to what was asked last, or none: nobody could say.
    pub fn answered(&mut self, voice: Option<VoiceOf>) -> Option<Asker> {
        let Some(Asked::Piece(at)) = self.asked.take() else {
            return None;
        };
        match voice? {
            VoiceOf::Other if self.gone.is_none() => {
                self.gone = Some(at);
                self.whole = false;
                // More of the piece is the other's: they stopped by its middle.
                Some(Asker::Gone(at + PIECE / 2))
            }
            VoiceOf::Other => None,
            VoiceOf::Asker => self.gone.take().map(|_| Asker::Back),
        }
    }

    /// They haven't finished, by their words up to where they were thought to have stopped: up to that piece's end, the
    /// first time.
    pub fn not_all(&mut self) -> Option<usize> {
        let at = self.gone?;
        (!std::mem::replace(&mut self.whole, true)).then_some(at + PIECE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything there is to ask of `sound`, answered by the first sample of each piece: 1 is the asker's, 2 the other's.
    fn hears(voices: &mut Voices, sound: &[i16]) -> Vec<(Option<VoiceOf>, Option<Asker>)> {
        let mut told = Vec::new();
        while let Some((ask, piece)) = voices.next(sound) {
            assert_eq!((ask.line.as_str(), piece.len()), ("l-1", PIECE));
            assert_eq!(voices.next(sound), None, "one at a time");
            let whose = if piece[0] == 1 {
                VoiceOf::Asker
            } else {
                VoiceOf::Other
            };
            told.push((ask.of, voices.answered(ask.of.is_none().then_some(whose))));
        }
        told
    }

    #[test]
    fn the_asker_is_gone_by_the_middle_of_the_first_piece_of_the_others() {
        let mut voices = Voices::new("l-1".into(), &vec![2; BEFORE + 5], 0).unwrap();
        let mut sound = vec![1; PIECE];
        let known = hears(&mut voices, &sound);
        let of = known.iter().map(|(of, _)| *of).collect::<Vec<_>>();
        let (asker, other) = (Some(VoiceOf::Asker), Some(VoiceOf::Other));
        assert_eq!(of, [other, other, asker]);
        sound.extend(vec![1; STEP]);
        assert_eq!(hears(&mut voices, &sound), [(None, None)]);
        assert!(!voices.is_gone());
        sound.extend(vec![2; PIECE]);
        let spoke = PIECE + STEP + PIECE / 2;
        assert_eq!(
            hears(&mut voices, &sound),
            [(None, Some(Asker::Gone(spoke)))]
        );
        assert!(voices.is_gone());
        assert_eq!(voices.not_all(), Some(PIECE + STEP + PIECE));
        assert_eq!(voices.not_all(), None, "once");
        sound.extend(vec![2; STEP]);
        assert_eq!(hears(&mut voices, &sound), [(None, None)], "still gone");
        sound.extend(vec![1; PIECE]);
        assert_eq!(hears(&mut voices, &sound), [(None, Some(Asker::Back))]);
    }

    #[test]
    fn with_nobody_before_the_name_nothing_is_asked_and_no_answer_stops_nothing() {
        assert!(Voices::new("l-1".into(), &[2; PIECE - 1], 0).is_none());
        let mut voices = Voices::new("l-1".into(), &[2; PIECE], 0).unwrap();
        let sound = vec![1; PIECE + STEP];
        assert_eq!(hears(&mut voices, &sound).len(), 3);
        let sound = vec![2; PIECE + 2 * STEP];
        assert!(voices.next(&sound).is_some());
        assert_eq!(voices.answered(None), None, "nobody there");
        assert!(voices.next(&vec![2; PIECE + 3 * STEP]).is_some());
    }
}
