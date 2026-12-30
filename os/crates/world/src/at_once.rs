//! How many people are at the lamp, by how many faces it saw in one look together (`here.people`). Two faces in one look are two people,
//! whatever numbers they have. Whom it loses and finds again as its head turns had begun 150 visits an hour at a desk of two (30 Dec,
//! #13196), and each was somebody who came: this number doesn't move by it.
use crate::changes::GONE_US;
use crate::view::STAY_US;

#[derive(Debug, Default)]
pub(crate) struct AtOnce {
    /// For one, for two, and so on: since when at least so many have been in view in every look, and when that had last held.
    of: Vec<(Option<u64>, Option<u64>)>,
    looked_us: u64,
}

impl AtOnce {
    /// `near` of them were in view together in the look at `at_us`, near enough to be at the lamp.
    pub(crate) fn look(&mut self, near: usize, at_us: u64) {
        // Looks as far apart as a face is gone in: nobody watched in between, so nothing held.
        let watched = at_us.saturating_sub(self.looked_us) <= GONE_US && at_us >= self.looked_us;
        self.looked_us = at_us;
        self.of.resize(self.of.len().max(near), (None, None));
        for (n, (since, held)) in self.of.iter_mut().enumerate() {
            *since = (n < near).then(|| since.filter(|_| watched).unwrap_or(at_us));
            // As long as it takes for a face to be gone: one that passes behind them, or that the eyes see where there is none, is nobody.
            if since.is_some_and(|since| at_us.saturating_sub(since) >= GONE_US) {
                *held = Some(at_us);
            }
        }
    }

    /// How many there are: the most that held within the time a stay goes on with nobody in view.
    pub(crate) fn people(&self, now_us: u64) -> Option<u16> {
        let here = |held: &Option<u64>| held.is_some_and(|at| now_us.saturating_sub(at) < STAY_US);
        let most = self.of.iter().rposition(|(_, held)| here(held))?;
        u16::try_from(most + 1).ok()
    }

    /// The camera was shut, or nobody is here any more: whoever comes is counted anew.
    pub(crate) fn over(&mut self) {
        self.of.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: u64 = 1_000_000;
    const LOOK: u64 = S / 5;

    /// Five looks a second from `from` to `to`, `near` of them in each; how many there are then.
    fn sit(at_once: &mut AtOnce, from: u64, to: u64, near: impl Fn(u64) -> usize) -> Vec<u16> {
        let mut told = Vec::new();
        for at in (from * S..to * S).step_by(LOOK as usize) {
            at_once.look(near(at / S), at);
            let people = at_once.people(at).unwrap_or(0);
            if told.last() != Some(&people) {
                told.push(people);
            }
        }
        told
    }

    #[test]
    fn a_head_that_turns_away_from_two_leaves_them_two() {
        let mut at_once = AtOnce::default();
        // It looks elsewhere for five seconds in twenty, and sees but one of them for as long.
        let turns = |s: u64| match s % 20 {
            0..5 => 0,
            5..10 => 1,
            _ => 2,
        };
        assert_eq!(sit(&mut at_once, 100, 700, turns), [0, 1, 2]);
    }

    #[test]
    fn one_more_who_sits_down_is_one_more_and_one_who_passes_is_not() {
        let mut at_once = AtOnce::default();
        assert_eq!(sit(&mut at_once, 100, 200, |_| 1), [0, 1]);
        assert_eq!(
            sit(&mut at_once, 200, 300, |s| 1 + usize::from(s == 250)),
            [1]
        );
        assert_eq!(sit(&mut at_once, 300, 400, |_| 2), [1, 2]);
        // They go: two, until they haven't been seen together for as long as a stay holds.
        assert_eq!(sit(&mut at_once, 400, 455, |_| 1), [2]);
        assert_eq!(sit(&mut at_once, 455, 500, |_| 1), [2, 1]);
        assert_eq!(sit(&mut at_once, 500, 600, |_| 0), [1, 0]);
    }

    #[test]
    fn what_nobody_watched_holds_nothing() {
        let mut at_once = AtOnce::default();
        for at in [100, 103, 106, 109] {
            at_once.look(2, at * S);
        }
        assert_eq!(at_once.people(109 * S), None);
        sit(&mut at_once, 110, 115, |_| 2);
        assert_eq!(at_once.people(115 * S), Some(2));
        at_once.over();
        assert_eq!(at_once.people(115 * S), None);
    }
}
