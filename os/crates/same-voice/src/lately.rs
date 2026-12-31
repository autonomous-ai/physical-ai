//! A number for each voice heard lately (`hearing/line`'s `sound.voice`), so that who said a line can be told apart with
//! no face seen saying it. The prints stay here, in memory only.
//!
//! At a voice's second line nobody can know yet whose it is, at its eighth it is plain (`docs/same-voice.md`). So all that are
//! held are put in groups anew with each print, and who was told another number before is told the one that holds now.
use pai_msgs::SameUnknown;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// How many prints are kept: as many as `world/state` tells of what happened, so a number lasts as long as a line anybody
/// can still be told with it.
const KEPT: usize = pai_msgs::WorldHappened::ENTRIES_MOST;
/// How far voices lie apart, and how far the lines of one voice lie round it: the variance of each number of a print, which
/// has the length 1. And how many numbers of it there really are, as they go together. Measured on people at 135 meetings, 20 dB
/// over a lamp's quiet room, and moved by the one step at which those meetings, as loud as that room, had at most 10 of 100
/// mixed up (29 Dec 2026, `docs/same-voice.md`). They are the model's own: another one needs its own.
const APART: f64 = 0.002_63;
const AROUND: f64 = 0.002_79;
const FREE: f64 = 103.0;
/// The less speech a print is of, the further it lies from its voice, and the less of that voice is in it: seconds of speech, how
/// much of the voice, and how far the print lies round that. Measured as [`AROUND`], on lines of 0.3 s and more.
const BY_LENGTH: [[f64; 3]; 5] = [
    [0.39, 0.40, 0.004_81],
    [0.64, 0.58, 0.004_38],
    [0.97, 0.77, 0.003_71],
    [1.38, 0.92, 0.003_11],
    [1.78, 1.03, 0.002_51],
];
/// How readily one more voice is taken to be there, before anything is heard of it: at [`KEPT`] lines about four have been heard then,
/// as many as sat at those meetings.
const ANOTHER: f64 = 1.0;
/// Two people at once give a print, too, and it is no muddled one of either: it lies between their two voices, and is shorter
/// than one of a voice alone. Measured on 5,304 pairs of people laid over each other, with one piece in four taken to have two in
/// it (`docs/same-voice.md`): how the odds of that go with the print's length, as a logarithm; which part of each voice is in
/// it, where they are as loud and where one is 6 dB softer, either way round; and how far such prints lie round that, as many times
/// [`AROUND`] as it was with those people.
const TWO: [f64; 2] = [11.099, -1.625];
const PARTS: [[f64; 2]; 4] = [[0.46, 0.46], [0.46, 0.46], [0.78, 0.17], [0.17, 0.78]];
const ROUND_TWO: f64 = 0.003_51;

/// One that a print was made of: what it is called by whoever asked, the number it has now, who else is in it, and the print,
/// of the length 1, with the length it had.
struct Heard {
    of: String,
    voice: Option<u64>,
    beside: Option<Vec<u64>>,
    print: Vec<f32>,
    long: f64,
}

/// Whose voice a print is, and of whom that is known better now.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Whose {
    pub voice: Option<u64>,
    /// How sure that is, in hundredths, of a voice that had its number before.
    pub sure: Option<u8>,
    pub changed: Vec<(String, Option<u64>)>,
    /// Which other voices are likelier in something than not, too, none if it is the one voice's alone: of this one and of those
    /// before, where it isn't as it was told. Nothing is said of one that is nobody's.
    pub beside: Vec<(String, Vec<u64>)>,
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
            beside: None,
            print: print.into_iter().map(|x| x / long).collect(),
            long: f64::from(long),
        });
        let groups = grouped(&self.heard);
        let numbers = self.numbers(&groups, now_us);
        let voices: Vec<Voice> = groups.iter().map(|group| self.voice_of(group)).collect();
        // As they were told until now: a number that is only given up for another is still somebody's here.
        let held: BTreeSet<u64> = self.heard.iter().filter_map(|heard| heard.voice).collect();
        let mut whose = Whose::default();
        let last = self.heard.len() - 1;
        for (own, group) in groups.iter().enumerate() {
            let voice = numbers[own];
            for &at in group {
                let beside = self.beside(at, own, &voices, &numbers, &held);
                let heard = &mut self.heard[at];
                let before = std::mem::replace(&mut heard.voice, voice);
                if at == last {
                    whose.voice = voice;
                } else if before != voice {
                    whose.changed.push((heard.of.clone(), voice));
                }
                if heard.beside != beside {
                    let told = beside.clone().map(|beside| (heard.of.clone(), beside));
                    whose.beside.extend(told);
                    heard.beside = beside;
                }
            }
        }
        whose
    }

    /// As [`Self::hear`], and how sure the number is, of so many `seconds` of speech.
    pub fn hear_surely(&mut self, of: &str, print: Vec<f32>, seconds: f64, now_us: u64) -> Whose {
        let before = self.likest(print.clone(), seconds);
        let whose = self.hear(of, print, now_us);
        // Its own print may have put the groups together anew: then what was sure before says nothing of the number it has now.
        let sure = before.filter(|(voice, _)| whose.voice == Some(*voice));
        Whose {
            sure: sure.map(|(_, sure)| hundredths(sure)),
            ..whose
        }
    }

    /// The number of the voice that `print`, of only so many `seconds` of speech, is likelier of than of all others held and of
    /// somebody new. It is kept for nobody: put in groups with the others, prints like it bring two people together.
    pub fn like(&self, print: Vec<f32>, seconds: f64) -> Whose {
        let likest = self.likest(print, seconds).filter(|(_, sure)| *sure > 0.5);
        Whose {
            voice: likest.map(|(voice, _)| voice),
            sure: likest.map(|(_, sure)| hundredths(sure)),
            ..Whose::default()
        }
    }

    /// How likely `print` is the voice of what is called `against`, among all others held and somebody new, in hundredths.
    /// Nothing is kept of it.
    pub fn same(&self, print: Vec<f32>, seconds: f64, against: &str) -> Result<u8, SameUnknown> {
        let held = self.heard.iter().rposition(|heard| heard.of == against);
        let held = held.ok_or(SameUnknown::NothingToCompare)?;
        if (self.heard[held].beside.as_ref()).is_some_and(|beside| !beside.is_empty()) {
            return Err(SameUnknown::TwoVoices);
        }
        let odds = self.odds(print, seconds);
        let (groups, odds, new) = odds.ok_or(SameUnknown::NothingToCompare)?;
        let at = groups.iter().position(|group| group.contains(&held));
        let at = at.ok_or(SameUnknown::NothingToCompare)?;
        Ok(hundredths(share(&odds, new, at)))
    }

    /// The voice with a number that `print` is likest, and how likely it is that one's, among all others held and somebody new.
    fn likest(&self, print: Vec<f32>, seconds: f64) -> Option<(u64, f64)> {
        let (groups, odds, new) = self.odds(print, seconds)?;
        let (at, _) =
            (odds.iter().copied().enumerate()).max_by(|one, two| one.1.total_cmp(&two.1))?;
        let voice = self.heard[groups[at][0]].voice?;
        Some((voice, share(&odds, new, at)))
    }

    /// The voices held, and how well `print` fits each and somebody new, as logarithms.
    fn odds(&self, mut print: Vec<f32>, seconds: f64) -> Option<(Vec<Vec<usize>>, Vec<f64>, f64)> {
        let long = print.iter().map(|x| x * x).sum::<f32>().sqrt();
        let first = self.heard.front()?;
        if !(long.is_finite() && long > 0.0 && first.print.len() == print.len()) {
            return None;
        }
        print.iter_mut().for_each(|x| *x /= long);
        let (part, around) = by_length(seconds);
        let likely = |lies: f64, sum: &[f64], sure: f64, ways: f64| {
            let wide = around + part * part * sure;
            let far = (print.iter().zip(sum))
                .map(|(one, all)| (f64::from(*one) - part * lies * all).powi(2));
            ways.ln() - 0.5 * FREE * (wide.ln() + far.sum::<f64>() / wide / print.len() as f64)
        };
        let groups = grouped(&self.heard);
        let odds: Vec<f64> = (groups.iter())
            .map(|group| {
                let voice = self.voice_of(group);
                let (lies, sure) = voice.lies();
                likely(lies, &voice.sum, sure, voice.lines)
            })
            .collect();
        let new = likely(0.0, &vec![0.0; print.len()], APART, ANOTHER);
        Some((groups, odds, new))
    }

    /// The numbers of those of `voices` that are in the line `at`, too, which is of the voice `own`. None if that has none.
    fn beside(
        &self,
        at: usize,
        own: usize,
        voices: &[Voice],
        numbers: &[Option<u64>],
        held: &BTreeSet<u64>,
    ) -> Option<Vec<u64>> {
        numbers[own]?;
        let heard = &self.heard[at];
        let alone = voices[own].without(&heard.print);
        let others = numbers.iter().zip(voices).enumerate();
        let others = others.filter(|(other, _)| *other != own);
        let known = others.filter_map(|(_, (number, voice))| number.map(|number| (number, voice)));
        let both = known.filter(|(_, voice)| heard.is_of_both(&alone, voice));
        // A voice none of whose lines is held any more takes nothing back: that it isn't in this one is no longer known.
        let gone = heard.beside.iter().flatten().copied();
        let gone = gone.filter(|before| !held.contains(before));
        Some(gone.chain(both.map(|(number, _)| number)).collect())
    }

    fn voice_of(&self, group: &[usize]) -> Voice {
        let mut sum = vec![0.0; self.heard[group[0]].print.len()];
        for &at in group {
            for (all, one) in sum.iter_mut().zip(&self.heard[at].print) {
                *all += f64::from(*one);
            }
        }
        Voice {
            lines: group.len() as f64,
            sum,
        }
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

/// A voice by its lines: how many, and their prints added up.
struct Voice {
    lines: f64,
    sum: Vec<f64>,
}

impl Voice {
    fn without(&self, print: &[f32]) -> Self {
        let less = self.sum.iter().zip(print);
        Self {
            lines: self.lines - 1.0,
            sum: less.map(|(all, one)| all - f64::from(*one)).collect(),
        }
    }

    /// Where it lies, as a part of [`Self::sum`], and how surely.
    fn lies(&self) -> (f64, f64) {
        let wide = AROUND + self.lines * APART;
        (APART / wide, APART * AROUND / wide)
    }
}

impl Heard {
    /// Whether two people are likelier in it than one: `own`, whose it is by its other lines, and `other`.
    fn is_of_both(&self, own: &Voice, other: &Voice) -> bool {
        let ((mine, sure), (theirs, as_sure)) = (own.lies(), other.lies());
        let likely = |mine: f64, theirs: f64, wide: f64| {
            let voices = own.sum.iter().zip(&other.sum);
            let far =
                self.print.iter().zip(voices).map(|(one, (own, other))| {
                    (f64::from(*one) - mine * own - theirs * other).powi(2)
                });
            -0.5 * FREE * (wide.ln() + far.sum::<f64>() / wide / self.print.len() as f64)
        };
        let alone = likely(mine, 0.0, AROUND + sure);
        let both = PARTS.map(|[a, b]| {
            let wide = ROUND_TWO + a * a * sure + b * b * as_sure;
            likely(a * mine, b * theirs, wide) - alone
        });
        // Added up from the best on, as each alone may be too much for a number.
        let best = both.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let all: f64 = both.iter().map(|one| (one - best).exp()).sum();
        TWO[0] + TWO[1] * self.long + best + (all / PARTS.len() as f64).ln() > 0.0
    }
}

/// How much of all the odds is the voice `at`'s.
fn share(odds: &[f64], new: f64, at: usize) -> f64 {
    // Added up from the best on, as each alone may be too much for a number: that one is 1.
    let best = odds.iter().copied().fold(new, f64::max);
    let all: f64 = odds
        .iter()
        .chain([&new])
        .map(|one| (one - best).exp())
        .sum();
    (odds[at] - best).exp() / all
}

/// Of what is as good as sure it says 99: nobody can know more.
fn hundredths(sure: f64) -> u8 {
    (sure * 100.0).clamp(0.0, 99.0) as u8
}

/// How much of its voice is in a print of so many `seconds` of speech, and how far it lies round that.
fn by_length(seconds: f64) -> (f64, f64) {
    let [least, .., most] = BY_LENGTH;
    let seconds = seconds.clamp(least[0], most[0]);
    let between = BY_LENGTH.windows(2).find(|two| seconds <= two[1][0]);
    let [one, two] = between.map_or([most, most], |two| [two[0], two[1]]);
    let on = if two[0] > one[0] {
        (seconds - one[0]) / (two[0] - one[0])
    } else {
        0.0
    };
    (
        one[1] + on * (two[1] - one[1]),
        one[2] + on * (two[2] - one[2]),
    )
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
    const LONG: usize = 192;

    /// How long a print is of one voice alone, in the middle.
    const ALONE: f32 = 7.8;

    /// A line of the voice `whose`, `like` to its other lines and to nobody else's: what is its own is in the number `line`.
    fn said(whose: usize, line: usize, like: f32) -> Vec<f32> {
        let mut print = vec![0.0; LONG];
        print[whose] = ALONE * like.sqrt();
        print[100 + line] = ALONE * (1.0 - like).sqrt();
        print
    }

    /// The voices 1 and 2 at once, the second 6 dB the louder, and as `long` a print: by [`PARTS`], of voices that are 0.6 of their
    /// lines.
    fn both(line: usize, long: f32) -> Vec<f32> {
        let mut print = vec![0.0; LONG];
        (print[1], print[2]) = (long * 0.025_f32.sqrt(), long * 0.277_f32.sqrt());
        print[100 + line] = long * 0.698_f32.sqrt();
        print
    }

    /// "Eight." has too little speech to begin a voice by. Of one that is known it has the number, and nobody is told anew by it.
    /// Like nobody, or as like the one as the other, it has none.
    #[test]
    fn a_short_word_has_the_number_of_a_voice_that_is_known() {
        let mut lately = Lately::default();
        assert_eq!(
            lately.like(said(1, 50, 0.3), 0.6).voice,
            None,
            "nobody was heard"
        );
        for line in 0..6 {
            let at = 100 + line as u64;
            lately.hear(&line.to_string(), said(1 + line % 2, line, 0.45), at);
        }
        let told = |lately: &Lately| -> Vec<Option<u64>> {
            lately.heard.iter().map(|one| one.voice).collect()
        };
        let before = told(&lately);
        assert_eq!(lately.like(said(1, 50, 0.16), 0.6).voice, Some(102));
        assert_eq!(lately.like(said(2, 50, 0.16), 0.6).voice, Some(103));
        assert_eq!(
            lately.like(said(3, 50, 0.16), 0.6).voice,
            None,
            "somebody new"
        );
        let mut both = said(1, 50, 0.1);
        both[2] = both[1];
        assert_eq!(lately.like(both, 0.6).voice, None, "either's");
        // Twice the same somebody new begins no voice: that takes a line that is long enough.
        assert_eq!(lately.like(said(3, 51, 0.16), 0.6).voice, None);
        assert_eq!((told(&lately), lately.voices()), (before, 2));
        assert_eq!(lately.like(vec![1.0; 3], 0.6).voice, None);
        assert_eq!(lately.like(vec![0.0; LONG], 0.6).voice, None);
    }

    /// A number says how sure it is, once its voice had it before: nothing of a voice's first and second line, nearly all of one that is
    /// plainly theirs, and less of one that somebody else could have said as well.
    #[test]
    fn a_number_says_how_sure_it_is() {
        let mut lately = Lately::default();
        let hear = |lately: &mut Lately, line: usize, print| {
            let whose = lately.hear_surely(&line.to_string(), print, 1.8, 100 + line as u64);
            (whose.voice, whose.sure)
        };
        assert_eq!(hear(&mut lately, 0, said(1, 0, 0.45)), (None, None));
        assert_eq!(hear(&mut lately, 1, said(1, 1, 0.45)), (Some(101), None));
        assert_eq!(
            hear(&mut lately, 2, said(1, 2, 0.45)),
            (Some(101), Some(99))
        );
        for line in 3..6 {
            hear(&mut lately, line, said(2, line, 0.45));
        }
        let plain = lately.like(said(1, 50, 0.3), 0.6);
        assert_eq!((plain.voice, plain.sure), (Some(101), Some(99)));
        let mut either = said(1, 50, 0.12);
        either[2] = either[1] * 0.9;
        let either = lately.like(either, 0.6);
        assert_eq!(either.voice, Some(101));
        assert!((50..90).contains(&either.sure.unwrap()), "{either:?}");
        assert_eq!(lately.like(said(3, 50, 0.16), 0.6).sure, None);
    }

    #[test]
    fn how_far_a_print_lies_goes_by_how_much_was_said() {
        assert_eq!(by_length(0.1), (0.40, 0.004_81));
        assert_eq!(by_length(1.78), (1.03, 0.002_51));
        assert_eq!(by_length(9.0), (1.03, 0.002_51));
        let (part, around) = by_length(0.805);
        assert!(
            (part - 0.675).abs() < 1e-6 && (around - 0.004_045).abs() < 1e-9,
            "{part} {around}"
        );
    }

    /// A caller known for some lines, somebody else known for some, and then the two at once: the line has the other's number,
    /// and that the caller is in it is told beside.
    #[test]
    fn two_at_once_are_told_as_two() {
        let known = || {
            let mut lately = Lately::default();
            for line in 0..6 {
                lately.hear(
                    &line.to_string(),
                    said(1 + line % 2, line, 0.6),
                    100 + line as u64,
                );
            }
            lately
        };
        let mut lately = known();
        let (first, second) = (Some(102), Some(103));
        let two = lately.hear("two", both(6, 5.6), 200);
        assert_eq!((two.voice, two.changed), (second, Vec::new()));
        assert_eq!(two.beside, [("two".to_owned(), vec![102])]);
        // Said once, and none of the others is.
        let more = lately.hear("more", said(1, 7, 0.6), 300);
        let more = (more.voice, more.beside);
        assert_eq!(more, (first, vec![("more".to_owned(), Vec::new())]));
        // The same print and as long as one of a voice alone: somebody with a little of the other in the voice.
        let alone = known().hear("alone", both(6, 9.0), 200);
        let alone = (alone.voice, alone.beside);
        assert_eq!(alone, (second, vec![("alone".to_owned(), Vec::new())]));
        // However short its print is, somebody who is like nobody else is alone.
        let short = said(2, 6, 0.6).iter().map(|one| one * 0.7).collect();
        let short = known().hear("short", short, 200).beside;
        assert_eq!(short, [("short".to_owned(), Vec::new())]);
    }

    /// Two numbers turn out to be one person's, whose lines are all still held: the piece is theirs alone then, and that is told.
    /// The number they gave up isn't a voice that has dropped off.
    #[test]
    fn a_number_given_up_for_another_is_taken_back() {
        let mut lately = Lately::default();
        for line in 0..12 {
            lately.hear(
                &line.to_string(),
                said(1 + line % 2, line, 0.6),
                100 + line as u64,
            );
        }
        // As while two of the second voice's lines still stood apart, under a number of their own.
        for at in [1, 3] {
            lately.heard[at].voice = Some(999);
        }
        lately.heard[5].beside = Some(vec![999]);
        let more = lately.hear("more", said(2, 40, 0.6), 300);
        assert!(more.beside.contains(&("5".to_owned(), vec![])), "{more:?}");
        assert_eq!(lately.heard[5].beside, Some(vec![]));
    }

    /// The caller's lines drop off the list as the other talks on. That theirs was in it, too, isn't taken back by that, nor told
    /// again (Brain Loop's case).
    #[test]
    fn a_voice_that_is_heard_no_more_takes_nothing_back() {
        let mut lately = Lately::default();
        for line in 0..6 {
            lately.hear(
                &line.to_string(),
                said(1 + line % 2, line, 0.6),
                100 + line as u64,
            );
        }
        let two = lately.hear("two", both(6, 5.6), 200);
        assert_eq!(two.beside, [("two".to_owned(), vec![102])]);
        for line in 7..KEPT + 5 {
            let more = lately.hear(&line.to_string(), said(2, line, 0.6), 200 + line as u64);
            assert!(
                more.beside.iter().all(|(of, _)| of != "two"),
                "{line}: {more:?}"
            );
        }
        let held = |of: &str| lately.heard.iter().find(|heard| heard.of == of);
        assert_eq!(lately.voices(), 1, "the caller's are gone");
        assert_eq!(held("two").unwrap().beside, Some(vec![102]));
    }

    /// Of a line that was told before, too: the second voice has its number only later.
    #[test]
    fn who_else_was_in_a_line_may_be_known_later() {
        let mut lately = Lately::default();
        for line in 0..3 {
            lately.hear(&line.to_string(), said(2, line, 0.6), 100 + line as u64);
        }
        let two = lately.hear("two", both(3, 5.6), 200);
        let two = (two.voice, two.beside);
        assert_eq!(two, (Some(101), vec![("two".to_owned(), Vec::new())]));
        assert_eq!(lately.hear("a", said(1, 4, 0.6), 300).beside, []);
        let later = lately.hear("b", said(1, 5, 0.6), 400);
        assert_eq!(later.voice, Some(400));
        let mut beside = later.beside;
        beside.sort_unstable();
        let alone = |of: &str| (of.to_owned(), Vec::new());
        assert_eq!(
            beside,
            [alone("a"), alone("b"), ("two".to_owned(), vec![400])]
        );
        lately.forget();
        assert_eq!(lately.hear("c", both(6, 5.6), 500), Whose::default());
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
        assert_eq!(lately.hear("a", one(1), 100), Whose::default());
        assert_eq!(lately.hear("b", two(2), 200), Whose::default());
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
        between[2] = ALONE * 0.45_f32.sqrt();
        between[102] = ALONE * 0.25_f32.sqrt();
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
    fn whether_two_are_one_voice_is_told_of_a_voice_heard_once() {
        let mut lately = Lately::default();
        let none = Err(SameUnknown::NothingToCompare);
        assert_eq!(lately.same(said(1, 9, 0.6), 1.8, "caller"), none);
        assert_eq!(lately.hear("caller", said(1, 1, 0.6), 100).voice, None);
        let same = lately.same(said(1, 2, 0.6), 1.8, "caller").unwrap();
        let other = lately.same(said(2, 3, 0.6), 1.8, "caller").unwrap();
        assert!(same > 50 && other < 5, "{same} {other}");
        assert_eq!(lately.heard.len(), 1, "asking keeps nothing");
        assert_eq!(lately.same(said(1, 2, 0.6), 1.8, "nobody"), none);
    }

    #[test]
    fn a_print_that_is_gone_is_nothing_to_compare_with() {
        let mut lately = Lately::default();
        let gone = Err(SameUnknown::NothingToCompare);
        lately.hear("caller", said(1, 1, 0.6), 100);
        lately.forget();
        lately.hear("another", said(2, 2, 0.6), 101);
        assert_eq!(lately.same(said(1, 3, 0.6), 1.8, "caller"), gone);
        lately.forget();
        lately.hear("caller", said(1, 1, 0.6), 102);
        for line in 0..KEPT {
            lately.hear(&line.to_string(), said(2, 2 + line % 80, 0.6), 103);
        }
        assert_eq!(lately.same(said(1, 3, 0.6), 1.8, "caller"), gone);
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
