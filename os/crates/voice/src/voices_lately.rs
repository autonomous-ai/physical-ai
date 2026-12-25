//! A number for each voice heard lately (`hearing/line`'s `sound.voice`), so that who said a line
//! can be told apart with no face seen saying it. From the prints `pai-same-voice` makes
//! ([`crate::same_voice`]); the prints stay here, in memory only.
use crate::same_voice::{DIFFERENT_BELOW, SAME_FROM, cosine};
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The prints of the lines a number was given to, newest last: as many as `world/state` tells of
/// what happened, so a number lasts as long as a line anybody can still be told with it.
const KEPT: usize = pai_msgs::WorldHappened::ENTRIES_MOST;

struct Lately {
    prints: VecDeque<(u32, Vec<f32>)>,
    /// The number the next new voice gets. Never used twice.
    next: u32,
    /// How often everything here was forgotten ([`forget`]).
    forgotten: u64,
}

impl Lately {
    const fn new() -> Self {
        Self {
            prints: VecDeque::new(),
            next: 1,
            forgotten: 0,
        }
    }

    /// Whose voice `print` is: one heard lately it is plainly the same as, or, plainly another than
    /// all of them, a new one. None when it is neither: a line nobody can say this of.
    fn number(&mut self, print: Vec<f32>) -> Option<u32> {
        let likest = self
            .prints
            .iter()
            .filter_map(|(voice, kept)| Some((*voice, cosine(kept, &print)?)))
            .max_by(|(_, a), (_, b)| a.total_cmp(b));
        let voice = match likest {
            Some((voice, like)) if like >= SAME_FROM => voice,
            Some((_, like)) if like >= DIFFERENT_BELOW => return None,
            // Prints are kept, and this one can't be held against any.
            None if !self.prints.is_empty() => return None,
            _ => {
                let new = self.next;
                self.next = self.next.saturating_add(1);
                new
            }
        };
        if self.prints.len() == KEPT {
            self.prints.pop_front();
        }
        self.prints.push_back((voice, print));
        Some(voice)
    }
}

static LATELY: Mutex<Lately> = Mutex::new(Lately::new());

fn lately() -> MutexGuard<'static, Lately> {
    LATELY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where a line stands to [`forget`], taken as its print is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked(u64);

pub fn asked() -> Asked {
    Asked(lately().forgotten)
}

/// The number of the voice `print` is of, of a line `asked` for. None too for a line heard before a
/// [`forget`].
pub fn number(asked: Asked, print: &[f32]) -> Option<u32> {
    let mut lately = lately();
    if lately.forgotten != asked.0 {
        return None;
    }
    lately.number(print.to_vec())
}

/// Every voice heard so far is let go (a mute, the camera shut): nobody heard after it is told to
/// be one heard before.
pub fn forget() {
    let mut lately = lately();
    lately.prints.clear();
    lately.forgotten += 1;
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
        let mut lately = Lately::new();
        assert_eq!(lately.number(at(0.0)), Some(1));
        assert_eq!(lately.number(at(90.0)), Some(2));
        assert_eq!(lately.number(at(10.0)), Some(1));
        assert_eq!(lately.number(at(95.0)), Some(2));
    }

    #[test]
    fn a_print_neither_the_same_nor_another_has_no_number_and_teaches_nothing() {
        let mut lately = Lately::new();
        assert_eq!(lately.number(at(0.0)), Some(1));
        // cos 60 = 0.5: between the two bars.
        assert_eq!(lately.number(at(60.0)), None);
        // Held against the unsure one, this would be the same voice as it.
        assert_eq!(lately.number(at(61.0)), None);
        assert_eq!(lately.number(vec![0.0, 0.0]), None);
        assert_eq!(lately.number(at(120.0)), Some(2));
    }

    #[test]
    fn a_number_is_never_used_again_after_a_forget() {
        let mut lately = Lately::new();
        assert_eq!(lately.number(at(0.0)), Some(1));
        lately.prints.clear();
        assert_eq!(lately.number(at(0.0)), Some(2));
    }

    #[test]
    fn a_line_asked_for_before_a_forget_gets_no_number() {
        let before = asked();
        forget();
        assert_eq!(number(before, &at(0.0)), None);
    }
}
