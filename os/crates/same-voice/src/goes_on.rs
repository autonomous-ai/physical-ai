//! Which of two voices goes on in an open line, asked over the bus (`voices/goes_on`, contract 0.331) by `pai-hear` alone:
//! the one that called the lamp, or another that was there before (a radio, a television).
//!
//! The other's prints are of the sound before the lamp's name, the asker's of the sound from the name on. A later piece is
//! the other's once it is more like each of theirs than the asker's voice is like any of them, or like that piece. That is a
//! comparison, with no bar of its own. When it was the asker who spoke before the name, all of it is one voice, and the
//! piece is the asker's.
use crate::cosine;
use pai_msgs::{GoesOn, GoesOnAsk, VoiceOf};

/// A voice's print: the sum of those of its pieces, each as long as the other.
#[derive(Default)]
struct Sum(Vec<f32>);

impl Sum {
    fn add(&mut self, print: &[f32]) {
        let length = print.iter().map(|x| x * x).sum::<f32>().sqrt();
        if length == 0.0 {
            return;
        }
        self.0.resize(print.len(), 0.0);
        for (sum, x) in self.0.iter_mut().zip(print) {
            *sum += x / length;
        }
    }

    fn like(&self, print: &[f32]) -> Option<f32> {
        cosine(&self.0, print)
    }
}

/// The two voices of the newest line asked about. In memory only.
#[derive(Default)]
pub struct Two {
    line: String,
    others: Vec<Vec<f32>>,
    askers: Sum,
    /// The newest piece of the asker's, not among theirs yet: only with one more of theirs after it is it sure to hold
    /// nobody else.
    newest: Option<Vec<f32>>,
    /// The asker's voice is gone, by the last piece.
    gone: bool,
}

impl Two {
    /// The `print` of a piece of `ask`'s line, and whose it is if that is what is asked.
    pub fn told(&mut self, ask: &GoesOnAsk, print: Vec<f32>) -> GoesOn {
        if self.line != ask.line {
            *self = Self {
                line: ask.line.clone(),
                ..Self::default()
            };
        }
        let voice = match ask.of {
            Some(VoiceOf::Other) => {
                self.others.push(print);
                None
            }
            Some(VoiceOf::Asker) => {
                self.askers.add(&print);
                None
            }
            None => self.whose(print),
        };
        GoesOn { voice }
    }

    fn whose(&mut self, print: Vec<f32>) -> Option<VoiceOf> {
        let asker = self.askers.like(&print)?;
        // As near as it is to the least like of the other's pieces, and as near as the asker is to the most like of them.
        let (mut other, mut between) = (None::<f32>, asker);
        for piece in &self.others {
            let like = cosine(piece, &print)?;
            other = Some(other.map_or(like, |least| least.min(like)));
            between = between.max(self.askers.like(piece)?);
        }
        let other = other?;
        if other > between {
            self.newest = None;
            self.gone = true;
            return Some(VoiceOf::Other);
        }
        // Not the other's for sure: the asker's, or while they are gone still not.
        if self.gone && asker < other {
            return Some(VoiceOf::Other);
        }
        if let Some(sure) = self.newest.replace(print) {
            self.askers.add(&sure);
        }
        self.gone = false;
        Some(VoiceOf::Asker)
    }

    /// Both voices are let go.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A print whose cosine with `at(0)` is that of the angle.
    fn at(degrees: f32) -> Vec<f32> {
        let (sin, cos) = degrees.to_radians().sin_cos();
        vec![cos, sin]
    }

    fn told(two: &mut Two, line: &str, of: Option<VoiceOf>, degrees: f32) -> Option<VoiceOf> {
        let ask = GoesOnAsk {
            line: line.into(),
            of,
        };
        two.told(&ask, at(degrees)).voice
    }

    #[test]
    fn the_other_goes_on_once_a_piece_is_more_like_theirs() {
        let mut two = Two::default();
        for degrees in [0.0, 5.0] {
            assert_eq!(told(&mut two, "l-1", Some(VoiceOf::Other), degrees), None);
        }
        assert_eq!(told(&mut two, "l-1", Some(VoiceOf::Asker), 80.0), None);
        let mut whose = |degrees| told(&mut two, "l-1", None, degrees);
        assert_eq!(whose(78.0), Some(VoiceOf::Asker));
        assert_eq!(whose(50.0), Some(VoiceOf::Asker), "both in one piece");
        assert_eq!(whose(4.0), Some(VoiceOf::Other));
        assert_eq!(
            whose(38.0),
            Some(VoiceOf::Other),
            "gone, and not back for sure"
        );
        assert_eq!(whose(80.0), Some(VoiceOf::Asker), "they are back");
    }

    #[test]
    fn with_one_voice_alone_nobody_is_gone() {
        let mut two = Two::default();
        told(&mut two, "l-1", Some(VoiceOf::Other), 10.0);
        told(&mut two, "l-1", Some(VoiceOf::Asker), 0.0);
        for degrees in [0.0, 20.0, 5.0, 30.0] {
            assert_eq!(told(&mut two, "l-1", None, degrees), Some(VoiceOf::Asker));
        }
        assert_eq!(
            told(&mut two, "l-2", None, 0.0),
            None,
            "another line knows neither"
        );
    }
}
