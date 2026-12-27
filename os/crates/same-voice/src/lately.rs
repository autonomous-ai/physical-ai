//! A number for each voice heard lately (`hearing/line`'s `sound.voice`), so that who said a line can be told apart with
//! no face seen saying it. The prints stay here, in memory only.
use crate::cosine;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Two prints with a cosine under this are two voices' (`docs/same-voice.md`, on lamp-4ace's recordings).
pub const DIFFERENT_BELOW: f32 = 0.30;
/// And from this one on they are one voice's. Between the two the model can't tell, and nothing is said. On a lamp's `mic2`
/// (26 Dec 2026, 34 lines, 11 computer voices) two voices were 0.44 alike or less in 95 of 100 pairs, one voice 0.37 or
/// more in 90.
pub const SAME_FROM: f32 = 0.45;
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
    /// How like the last print was to the voice it was likest to: that is what its number, or none, came from.
    likest: Option<f32>,
}

impl Lately {
    /// Whose voice `print` is: the likest of those heard lately, or, plainly another than all of them, a new one. A voice
    /// is as like as all its lines are, on average: held against its likest line, the next person is taken for it more
    /// often the longer somebody talks (Reviewer 4 on #12964, 26 Dec). None where that isn't plain either way, and for a
    /// print that can't be held against them.
    pub fn number(&mut self, print: Vec<f32>, now_us: u64) -> Option<u64> {
        let mut voices: BTreeMap<u64, (f32, f32)> = BTreeMap::new();
        for (voice, kept) in &self.prints {
            if let Some(like) = cosine(kept, &print) {
                let (sum, lines) = voices.entry(*voice).or_default();
                (*sum, *lines) = (*sum + like, *lines + 1.0);
            }
        }
        let likest = (voices.into_iter())
            .map(|(voice, (sum, lines))| (voice, sum / lines))
            .max_by(|(_, a), (_, b)| a.total_cmp(b));
        self.likest = likest.map(|(_, like)| like);
        let voice = match likest {
            Some((voice, like)) if like >= SAME_FROM => voice,
            Some((_, like)) if like >= DIFFERENT_BELOW => return None,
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

    /// How many voices are held.
    pub fn voices(&self) -> usize {
        let voices: BTreeSet<u64> = self.prints.iter().map(|(voice, _)| *voice).collect();
        voices.len()
    }

    /// How like the last print was to the likest voice held then, in hundredths; none when there was none to hold it against.
    pub fn likest(&self) -> Option<i32> {
        self.likest.map(|like| (like * 100.0).round() as i32)
    }

    /// Every voice heard so far is let go: nobody heard after it is told to be one heard before.
    pub fn forget(&mut self) {
        self.prints.clear();
        self.likest = None;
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

    /// 0.30 is 72.5 degrees here, and 0.45 is 63.3.
    #[test]
    fn a_print_neither_plainly_the_voice_nor_plainly_another_has_no_number() {
        let mut lately = Lately::default();
        assert_eq!(lately.number(at(0.0), 100), Some(100));
        assert_eq!(
            (lately.voices(), lately.likest()),
            (1, None),
            "nobody to hold it against"
        );
        assert_eq!(lately.number(at(68.0), 200), None);
        assert_eq!((lately.voices(), lately.likest()), (1, Some(37)));
        assert_eq!(lately.number(at(62.0), 300), Some(100));
        assert_eq!(lately.number(at(-75.0), 400), Some(400));
        assert_eq!(lately.voices(), 2);
        lately.forget();
        assert_eq!((lately.voices(), lately.likest()), (0, None));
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

    /// One person says ten lines, each a little otherwise, and one of them is much like the other person's voice.
    #[test]
    fn a_long_talk_makes_the_next_person_no_more_alike() {
        let mut lately = Lately::default();
        for degrees in [0.0, 5.0, -10.0, 10.0, -5.0, 60.0, 0.0, -10.0, 5.0, 10.0] {
            assert_eq!(lately.number(at(degrees), 100), Some(100), "{degrees}");
        }
        assert_eq!(lately.number(at(90.0), 200), Some(200));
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
