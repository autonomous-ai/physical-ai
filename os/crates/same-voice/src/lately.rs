//! A number for each voice heard lately (`hearing/line`'s `sound.voice`), so that who said a line can be told apart with
//! no face seen saying it. The prints stay here, in memory only.
//!
//! At a voice's second line nobody can know yet whose it is, at its eighth it is plain (`docs/same-voice.md`). So all that are
//! held are put in groups anew with each print, and who was told another number before is told the one that holds now.
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// How many prints are kept: as many as `world/state` tells of what happened, so a number lasts as long as a line anybody
/// can still be told with it.
const KEPT: usize = pai_msgs::WorldHappened::ENTRIES_MOST;
/// How far voices lie apart, and how far the lines of one voice lie round it: the variance of each number of a print, which
/// has the length 1. And how many numbers of it there really are, as they go together. Measured on 3,078 lines of six voices
/// on a lamp's `mic2` (27 and 28 Dec 2026, `docs/same-voice.md`); with those of any five of them it comes out alike.
const APART: f64 = 0.001_19;
const AROUND: f64 = 0.000_758;
const FREE: f64 = 78.4;
/// How readily one more voice is taken to be there, before anything is heard of it: a talk of twenty lines has about two.
const ANOTHER: f64 = 0.25;

/// One that a print was made of: what it is called by whoever asked, the number it has now, and the print, of the length 1.
struct Heard {
    of: String,
    voice: Option<u64>,
    print: Vec<f32>,
}

/// Whose voice a print is, and of whom that is known better now.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Whose {
    pub voice: Option<u64>,
    /// It could be held against the others, and is like none of them.
    pub like_nobodys: bool,
    pub changed: Vec<(String, Option<u64>)>,
}

/// What was heard lately, newest last.
#[derive(Default)]
pub struct Lately {
    heard: VecDeque<Heard>,
    /// The number the newest voice got. None is used twice, also not by the next run of this program, for `world/state`
    /// keeps its lines past a restart: a number is when its voice was first told apart, on the host's clock.
    newest: u64,
}

impl Lately {
    /// Whose voice `print` is, of what is called `of`. None while it is like nobody's: from one line nobody can tell a voice
    /// not heard before from a print that went wrong. None too for a print that can't be held against the others.
    pub fn hear(&mut self, of: &str, print: Vec<f32>, now_us: u64) -> Whose {
        let long = print.iter().map(|x| x * x).sum::<f32>().sqrt();
        let fits = (self.heard.front()).is_none_or(|heard| heard.print.len() == print.len());
        if !(long.is_finite() && long > 0.0 && fits) {
            return Whose::default();
        }
        if self.heard.len() == KEPT {
            self.heard.pop_front();
        }
        self.heard.push_back(Heard {
            of: of.to_owned(),
            voice: None,
            print: print.into_iter().map(|x| x / long).collect(),
        });
        let groups = grouped(&self.heard);
        let numbers = self.numbers(&groups, now_us);
        let mut whose = Whose::default();
        let last = self.heard.len() - 1;
        for (group, voice) in groups.iter().zip(numbers) {
            for &at in group {
                let heard = &mut self.heard[at];
                let before = std::mem::replace(&mut heard.voice, voice);
                if at == last {
                    whose.voice = voice;
                } else if before != voice {
                    whose.changed.push((heard.of.clone(), voice));
                }
            }
        }
        whose.like_nobodys = whose.voice.is_none();
        whose
    }

    /// The number of each group: a number stays with the group in which most have it. Two or more together that have none get
    /// a new one, and one alone has none.
    fn numbers(&mut self, groups: &[Vec<usize>], now_us: u64) -> Vec<Option<u64>> {
        let mut claims = Vec::new();
        for (at, group) in groups.iter().enumerate() {
            let mut have: BTreeMap<u64, usize> = BTreeMap::new();
            for voice in group.iter().filter_map(|&one| self.heard[one].voice) {
                *have.entry(voice).or_default() += 1;
            }
            for (voice, many) in have {
                claims.push((Reverse(many), voice, at));
            }
        }
        claims.sort_unstable();
        let mut numbers = vec![None; groups.len()];
        let mut taken = BTreeSet::new();
        for (_, voice, at) in claims {
            if numbers[at].is_none() && taken.insert(voice) {
                numbers[at] = Some(voice);
            }
        }
        for (number, group) in numbers.iter_mut().zip(groups) {
            if number.is_none() && group.len() > 1 {
                self.newest = now_us.max(self.newest.saturating_add(1));
                *number = Some(self.newest);
            }
        }
        numbers
    }

    /// How many voices have a number.
    pub fn voices(&self) -> usize {
        let voices: BTreeSet<u64> = self.heard.iter().filter_map(|heard| heard.voice).collect();
        voices.len()
    }

    /// Every voice heard so far is let go: nobody heard after it is told to be one heard before.
    pub fn forget(&mut self) {
        self.heard.clear();
    }
}

/// Which of `heard` are one voice's: two groups are put together as long as they fit one voice better than two, the best
/// fitting first.
fn grouped(heard: &VecDeque<Heard>) -> Vec<Vec<usize>> {
    let numbers = heard.front().map_or(0, |heard| heard.print.len()) as f64;
    let mut groups: Vec<Vec<usize>> = (0..heard.len()).map(|at| vec![at]).collect();
    // Of each two groups: how like all lines of the one are to all of the other, added up.
    let like = |one: &Heard, two: &Heard| {
        let like = one.print.iter().zip(&two.print);
        f64::from(like.map(|(a, b)| a * b).sum::<f32>())
    };
    let mut alike: Vec<Vec<f64>> = (heard.iter())
        .map(|one| heard.iter().map(|two| like(one, two)).collect())
        .collect();
    // In how many ways so many can be put together, as a logarithm.
    let mut ways = vec![0.0_f64; 2];
    for lines in 2..=heard.len() {
        ways.push(ways[lines - 1] + (lines as f64 - 1.0).ln());
    }
    let fits = |lines: usize, sum: f64| ways[lines] + fits(lines as f64, sum, numbers);
    loop {
        let alone: Vec<f64> = (groups.iter().enumerate())
            .map(|(at, group)| fits(group.len(), alike[at][at]))
            .collect();
        let mut best: Option<(f64, usize, usize)> = None;
        for (one, first) in groups.iter().enumerate() {
            for (two, second) in groups.iter().enumerate().skip(one + 1) {
                let sum = alike[one][one] + alike[two][two] + 2.0 * alike[one][two];
                let together = fits(first.len() + second.len(), sum);
                let better = together - alone[one] - alone[two] - ANOTHER.ln();
                if better > best.map_or(0.0, |(best, ..)| best) {
                    best = Some((better, one, two));
                }
            }
        }
        let Some((_, one, two)) = best else {
            return groups;
        };
        // `two` comes after `one`, whose place stays.
        let gone = groups.remove(two);
        groups[one].extend(gone);
        let row = alike.remove(two);
        for (all, more) in alike[one].iter_mut().zip(&row) {
            *all += more;
        }
        for all in &mut alike {
            let more = all.remove(two);
            all[one] += more;
        }
    }
}

/// How well so many `lines` fit one voice, as a logarithm: they lie round it, and it lies somewhere among all voices. `sum`
/// is how like each of their prints is to each, added up.
fn fits(lines: f64, sum: f64, numbers: f64) -> f64 {
    let wide = AROUND + lines * APART;
    let spread = (lines - 1.0) * AROUND.ln() + wide.ln();
    let far = lines / AROUND - APART * sum / (AROUND * wide);
    -0.5 * FREE * (spread + far / numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many numbers a print has here, as many as on the lamp.
    const LONG: usize = 512;

    /// A line of the voice `whose`, `like` to its other lines and to nobody else's: what is its own is in the number `line`.
    fn said(whose: usize, line: usize, like: f32) -> Vec<f32> {
        let mut print = vec![0.0; LONG];
        print[whose] = like.sqrt();
        print[100 + line] = (1.0 - like).sqrt();
        print
    }

    /// The number each has at last, by what was told of it: with its own line, or later.
    fn told(lately: &mut Lately, prints: Vec<Vec<f32>>) -> Vec<Option<u64>> {
        let mut told: Vec<Option<u64>> = Vec::new();
        for print in prints {
            let at = told.len();
            let whose = lately.hear(&at.to_string(), print, 100 * (at as u64 + 1));
            told.push(whose.voice);
            for (of, voice) in whose.changed {
                told[of.parse::<usize>().unwrap()] = voice;
            }
        }
        told
    }

    #[test]
    fn a_voice_has_its_number_from_its_second_line_and_the_first_is_told_it_then() {
        let mut lately = Lately::default();
        let (one, two) = (|n| said(1, n, 0.6), |n| said(2, n, 0.6));
        let alone = Whose {
            like_nobodys: true,
            ..Whose::default()
        };
        assert_eq!(lately.hear("a", one(1), 100), alone);
        assert_eq!(lately.hear("b", two(2), 200), alone);
        assert_eq!(lately.voices(), 0, "a line alone is nobody's yet");
        let again = lately.hear("c", one(3), 300);
        assert_eq!(again.voice, Some(300));
        assert_eq!(again.changed, [("a".to_owned(), Some(300))]);
        let again = lately.hear("d", two(4), 400);
        assert_eq!(again.voice, Some(400));
        assert_eq!(again.changed, [("b".to_owned(), Some(400))]);
        let known = lately.hear("e", one(5), 500);
        assert_eq!((known.voice, known.changed), (Some(300), Vec::new()));
        assert_eq!(lately.voices(), 2);
    }

    /// One person says many lines, and a few of them are little like the others.
    #[test]
    fn one_person_alone_is_never_told_as_two() {
        let likes = [0.6, 0.6, 0.2, 0.7, 0.5, 0.6, 0.15, 0.6, 0.5, 0.7, 0.3, 0.6];
        let print = |(line, like): (usize, &f32)| said(1, line, *like);
        let prints = likes.iter().enumerate().map(print).collect();
        let told = told(&mut Lately::default(), prints);
        let numbers: BTreeSet<u64> = told.iter().flatten().copied().collect();
        assert_eq!(numbers.len(), 1, "{told:?}");
        assert!(told.iter().flatten().count() >= 9, "{told:?}");
    }

    /// The first line of somebody else is much like the first voice too, and taken for it. It draws none of theirs along
    /// (Rooms 16's case): what comes after tells the two apart, and that line is told so.
    #[test]
    fn what_comes_later_puts_right_what_was_told_before() {
        let mut between = said(1, 2, 0.3);
        between[2] = 0.45_f32.sqrt();
        between[102] = 0.25_f32.sqrt();
        let mut prints = vec![said(1, 0, 0.6), said(1, 1, 0.6), between];
        let so_far = told(&mut Lately::default(), prints.clone());
        assert_eq!(so_far, [Some(200); 3]);
        prints.extend((3..13).map(|line| said(2, line, 0.6)));
        let told = told(&mut Lately::default(), prints);
        assert_eq!(told[..2], [Some(200); 2]);
        assert_eq!(told[2..], [Some(400); 11]);
    }

    #[test]
    fn a_print_that_says_nothing_is_nobodys_and_changes_nothing() {
        let mut lately = Lately::default();
        lately.hear("a", said(1, 1, 0.6), 100);
        assert_eq!(lately.hear("b", vec![0.0; LONG], 200), Whose::default());
        assert_eq!(lately.hear("c", vec![1.0; 3], 300), Whose::default());
        assert_eq!(lately.hear("d", said(1, 2, 0.6), 400).voice, Some(400));
    }

    #[test]
    fn as_many_are_kept_as_anybody_can_still_be_told_of() {
        let mut lately = Lately::default();
        for line in 0..KEPT + 20 {
            let whose = lately.hear(&line.to_string(), said(1, line, 0.6), 100 + line as u64);
            assert_eq!(whose.voice, (line > 0).then_some(101));
        }
        assert_eq!((lately.heard.len(), lately.voices()), (KEPT, 1));
    }

    #[test]
    fn a_number_is_never_used_again_after_a_forget_or_a_restart() {
        let mut lately = Lately::default();
        let mut twice = |now_us: u64| {
            lately.forget();
            lately.hear("a", said(1, 1, 0.6), now_us);
            lately.hear("b", said(1, 2, 0.6), now_us).voice
        };
        assert_eq!(twice(100), Some(100));
        // In the same microsecond, too.
        assert_eq!(twice(100), Some(101));
        let two = vec![said(1, 1, 0.6), said(1, 2, 0.6)];
        assert_eq!(told(&mut Lately::default(), two)[1], Some(200));
    }
}
