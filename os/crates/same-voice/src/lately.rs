//! A number for each voice heard lately (`hearing/line`'s `sound.voice`), so that who said a line can be told apart with
//! no face seen saying it. The prints stay here, in memory only.
use crate::cosine;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Two prints with a cosine under this are two voices' (`docs/same-voice.md`, on lamp-4ace's recordings).
pub const DIFFERENT_BELOW: f32 = 0.30;
/// From here a match is possible. Between the bars one line alone cannot tell. On a lamp's `mic2`
/// (26 Dec 2026, 34 lines, 11 computer voices) two voices were 0.44 alike or less in 95 of 100 pairs, one voice 0.37 or
/// more in 90.
pub const SAME_FROM: f32 = 0.45;
/// How many prints are kept: as many as `world/state` tells of what happened, so a number lasts as long as a line anybody
/// can still be told with it.
const KEPT: usize = pai_msgs::WorldHappened::ENTRIES_MOST;

/// The width of the model's uncertain interval. Use the same separation for a comparison
/// between two similarities as for the distinction between different and same.
const BAND: f32 = SAME_FROM - DIFFERENT_BELOW;

struct Line {
    print: Vec<f32>,
    place: Place,
}

#[derive(Clone, Copy)]
enum Place {
    Known { id: u64, matched: Option<f32> },
    Unsure { first: u64, nearest: f32 },
}

impl Place {
    fn number(self) -> Option<u64> {
        match self {
            Self::Known { id, .. } => Some(id),
            Self::Unsure { .. } => None,
        }
    }
}

#[derive(Default)]
struct Evidence {
    sum: f32,
    lines: f32,
    disagrees: bool,
    past_sum: f32,
    past_matches: f32,
}

impl Evidence {
    fn add(&mut self, like: f32, past: Option<f32>) {
        self.sum += like;
        self.lines += 1.0;
        self.disagrees |= like < SAME_FROM;
        if let Some(score) = past {
            self.past_sum += score;
            self.past_matches += 1.0;
        }
    }

    fn mean(&self) -> f32 {
        self.sum / self.lines
    }

    // An average can clear SAME_FROM even when the lines disagree. If it also falls a
    // whole band short of this voice's own previous matches, keep the doubt.
    fn clear_match(&self) -> bool {
        self.mean() >= SAME_FROM
            && (!self.disagrees || (self.mean() + BAND) * self.past_matches >= self.past_sum)
    }
}

/// The last lines, newest last. Uncertain lines share the same bound and the same lifetime.
#[derive(Default)]
pub struct Lately {
    prints: VecDeque<Line>,
    /// Reserve the first line's clock value even before confirmation. A number must survive a
    /// restart without reuse because `world/state` can still have the earlier lines.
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
        self.likest = None;
        if self
            .prints
            .front()
            .is_some_and(|line| line.print.len() != print.len())
            || cosine(&print, &print).is_none()
        {
            return None;
        }
        let mut voices = BTreeMap::<u64, Evidence>::new();
        let mut partner = None;
        for (index, line) in self.prints.iter().enumerate() {
            let like = cosine(&line.print, &print)?;
            match line.place {
                Place::Known { id, matched } => voices.entry(id).or_default().add(like, matched),
                Place::Unsure { first, nearest }
                    if like >= nearest + BAND && partner.is_none_or(|(_, _, best)| like > best) =>
                {
                    partner = Some((index, first, like));
                }
                Place::Unsure { .. } => {}
            }
        }
        let known = voices
            .into_iter()
            .max_by(|(_, a), (_, b)| a.mean().total_cmp(&b.mean()));
        self.likest = known.as_ref().map(|(_, evidence)| evidence.mean());

        let place = match known {
            Some((id, evidence)) if evidence.clear_match() => Place::Known {
                id,
                matched: self.likest,
            },
            Some((id, evidence)) if evidence.mean() >= DIFFERENT_BELOW => {
                // Each print must prefer the other to its closest known voice. No earlier
                // reply changes. The first print now contributes to the new voice's mean.
                if let Some((index, first, like)) =
                    partner.filter(|&(_, _, like)| like >= evidence.mean() + BAND)
                {
                    self.prints[index].place = Place::Known {
                        id: first,
                        matched: None,
                    };
                    Place::Known {
                        id: first,
                        matched: Some(like),
                    }
                } else if evidence.mean() >= SAME_FROM {
                    // Keep the existing answer for an outlier, but don't teach it to
                    // that voice or let it seed a new one.
                    return Some(id);
                } else {
                    Place::Unsure {
                        first: self.reserve(now_us),
                        nearest: evidence.mean(),
                    }
                }
            }
            _ => Place::Known {
                id: self.reserve(now_us),
                matched: None,
            },
        };
        if self.prints.len() == KEPT {
            self.prints.pop_front();
        }
        self.prints.push_back(Line { print, place });
        place.number()
    }

    fn reserve(&mut self, now_us: u64) -> u64 {
        self.newest = now_us.max(self.newest.saturating_add(1));
        self.newest
    }

    /// How many voices are held.
    pub fn voices(&self) -> usize {
        let voices: BTreeSet<u64> = self
            .prints
            .iter()
            .filter_map(|line| line.place.number())
            .collect();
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
    fn a_returning_uncertain_voice_has_its_own_first_number() {
        let mut lately = Lately::default();
        assert_eq!(lately.number(at(0.0), 100), Some(100));
        assert_eq!(lately.number(at(68.0), 200), None);
        assert_eq!(lately.voices(), 1);
        assert_eq!(lately.number(at(-90.0), 300), Some(300));
        assert_eq!(lately.number(at(69.0), 400), Some(200));
        assert_eq!(lately.number(at(67.0), 500), Some(200));
        assert_eq!(lately.number(at(0.0), 600), Some(100));
        assert_eq!(lately.voices(), 3);
    }

    #[test]
    fn two_similar_but_distinct_voices_do_not_become_one_by_repetition() {
        let mut lately = Lately::default();
        assert_eq!(lately.number(at(0.0), 10), Some(10));
        assert_eq!(lately.number(at(15.0), 20), Some(10));
        assert_eq!(lately.number(at(72.0), 30), None);
        // Mean 0.458, yet the two known lines disagree and were 0.966 alike.
        assert_eq!(lately.number(at(70.0), 40), Some(30));
        assert_eq!(lately.likest(), Some(46));
        assert_eq!(lately.number(at(8.0), 50), Some(10));
        assert_eq!(lately.number(at(68.0), 60), Some(30));
    }

    #[test]
    fn uncertain_lines_must_be_much_closer_to_each_other_than_to_a_known_voice() {
        let mut lately = Lately::default();
        let print = |x: f32, y: f32| vec![x, y, (1.0 - x * x - y * y).sqrt()];
        assert_eq!(lately.number(print(1.0, 0.0), 10), Some(10));
        assert_eq!(lately.number(print(0.4, 0.0), 20), None);
        // Both 0.40 like the known voice, about 0.49 like one another.
        assert_eq!(lately.number(print(0.4, 0.84), 30), None);
        assert_eq!(lately.voices(), 1);
    }

    #[test]
    fn weak_numbered_matches_do_not_seed_a_second_number() {
        let mut lately = Lately::default();
        assert_eq!(lately.number(at(0.0), 10), Some(10));
        assert_eq!(lately.number(at(15.0), 20), Some(10));
        assert_eq!(lately.number(at(70.0), 30), Some(10));
        assert_eq!(lately.number(at(70.0), 40), Some(10));
        assert_eq!(lately.voices(), 1);
        assert_eq!(lately.number(at(72.0), 50), None);
    }

    #[test]
    fn uncertain_prints_expire_and_are_forgotten_on_mute() {
        let mut lately = Lately::default();
        assert_eq!(lately.number(at(0.0), 10), Some(10));
        assert_eq!(lately.number(at(68.0), 20), None);
        for _ in 0..KEPT {
            assert_eq!(lately.number(at(0.0), 30), Some(10));
        }
        assert_eq!(lately.prints.len(), KEPT);
        assert_eq!(lately.number(at(68.0), 40), None);
        lately.forget();
        assert_eq!(lately.number(at(0.0), 50), Some(50));
        assert_eq!(lately.number(at(68.0), 60), None);
    }

    #[test]
    fn invalid_prints_never_seed_a_voice() {
        let mut lately = Lately::default();
        for bad in [vec![], vec![0.0; 2], vec![f32::NAN, 0.0]] {
            assert_eq!(lately.number(bad, 10), None);
        }
        assert_eq!(lately.number(at(0.0), 20), Some(20));
        assert_eq!(lately.number(vec![1.0], 30), None);
        assert_eq!(lately.prints.len(), 1);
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
