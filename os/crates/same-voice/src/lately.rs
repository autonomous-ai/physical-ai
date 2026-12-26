//! A number for each voice heard lately (`hearing/line`'s `sound.voice`), so that who said a line can be told apart with
//! no face seen saying it. The prints stay here, in memory only.
use crate::cosine;
use std::collections::VecDeque;

/// Two prints with a cosine under this are two voices' (`docs/same-voice.md`, on lamp-4ace's recordings).
pub const DIFFERENT_BELOW: f32 = 0.30;
/// How many prints are kept: as many as `world/state` tells of what happened, so a number lasts as long as a line anybody
/// can still be told with it.
const KEPT: usize = pai_msgs::WorldHappened::ENTRIES_MOST;

/// The prints of the lines a number was given to, newest last.
#[derive(Default)]
pub struct Lately {
    prints: VecDeque<(u64, Vec<f32>)>,
    /// The number the newest voice got. None is used twice, also not by the next run of this program, for `world/state`
    /// keeps its lines past a restart: a number is when its voice was first heard, on the host's clock.
    newest: u64,
}

impl Lately {
    /// Whose voice `print` is: the likest of those heard lately, or, plainly another than all of them, a new one. A
    /// stricter bar for the same voice left 4 of 5 lines in a room without a number. None for a print that can't be held
    /// against them.
    pub fn number(&mut self, print: Vec<f32>, now_us: u64) -> Option<u64> {
        let likest = (self.prints.iter())
            .filter_map(|(voice, kept)| Some((*voice, cosine(kept, &print)?)))
            .max_by(|(_, a), (_, b)| a.total_cmp(b));
        let voice = match likest {
            Some((voice, like)) if like >= DIFFERENT_BELOW => voice,
            None if !self.prints.is_empty() => return None,
            _ => {
                self.newest = now_us.max(self.newest.saturating_add(1));
                self.newest
            }
        };
        if self.prints.len() == KEPT {
            self.prints.pop_front();
        }
        self.prints.push_back((voice, print));
        Some(voice)
    }

    /// Every voice heard so far is let go: nobody heard after it is told to be one heard before.
    pub fn forget(&mut self) {
        self.prints.clear();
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

    #[test]
    fn a_voice_heard_again_has_its_number_and_another_gets_its_own() {
        let mut lately = Lately::default();
        assert_eq!(lately.number(at(0.0), 100), Some(100));
        assert_eq!(lately.number(at(90.0), 200), Some(200));
        assert_eq!(lately.number(at(10.0), 300), Some(100));
        assert_eq!(lately.number(at(95.0), 400), Some(200));
    }

    #[test]
    fn a_print_like_two_voices_is_the_likest_ones() {
        let mut lately = Lately::default();
        assert_eq!(lately.number(at(0.0), 100), Some(100));
        assert_eq!(lately.number(at(80.0), 200), Some(200));
        assert_eq!(lately.number(at(35.0), 300), Some(100));
        assert_eq!(lately.number(at(65.0), 400), Some(200));
        assert_eq!(lately.number(vec![0.0, 0.0], 500), None);
    }

    #[test]
    fn a_number_is_never_used_again_after_a_forget_or_a_restart() {
        let mut lately = Lately::default();
        assert_eq!(lately.number(at(0.0), 100), Some(100));
        lately.forget();
        // In the same microsecond, too.
        assert_eq!(lately.number(at(0.0), 100), Some(101));
        let mut restarted = Lately::default();
        assert_eq!(restarted.number(at(90.0), 200), Some(200));
    }
}
