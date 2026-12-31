//! The light goes along with the body as somebody sends the lamp to sleep and as it wakes: down by one level at most while
//! it folds, down as long as it sleeps folded, and up again as it rises, with one blink on the way.
//!
//! The world says when a fold or a rise begins. The way itself is drawn here, over the time the body takes for it
//! ([`pai_body::energy`]), so that it doesn't stutter where a message is late or missing. Whoever is awake has the light as
//! they set it: waking, it goes up from the first frame on, whether the body ever says that it rises or not.
use pai_msgs::Stand;
use std::sync::{Arc, Mutex};

/// Where the light is on its way. Whoever hears the world tells it, and both painters, the sleep's and the loop's, draw by it.
#[derive(Clone, Debug, Default)]
pub struct Way(Arc<Mutex<Goes>>);

/// From where to where: 1 is their light as they set it, 0 one level down.
#[derive(Debug)]
struct Goes {
    stand: Option<Stand>,
    asleep: bool,
    from: f32,
    to: f32,
    since_us: u64,
    blinks: bool,
}

impl Default for Goes {
    fn default() -> Self {
        Self {
            stand: None,
            asleep: false,
            from: 1.0,
            to: 1.0,
            since_us: 0,
            blinks: false,
        }
    }
}

impl Goes {
    fn open(&self, now_us: u64) -> f32 {
        // The body's time for its whole way; what is left of one takes its share of it.
        let whole_us = pai_body::energy::TABLE[0].stand_seconds * 1_000_000.0;
        let long_us = whole_us * (self.to - self.from).abs();
        let gone_us = now_us.saturating_sub(self.since_us) as f32;
        if gone_us >= long_us {
            return self.to;
        }
        let eased = 0.5 - 0.5 * (std::f32::consts::PI * gone_us / long_us).cos();
        let open = self.from + (self.to - self.from) * eased;
        // As long as the eye's own blink at rest, and halfway.
        let blink = (gone_us - long_us / 2.0) / crate::ring_face::BLINK_US as f32 + 0.5;
        if self.blinks && (0.0..1.0).contains(&blink) {
            return open * (1.0 - (std::f32::consts::PI * blink).sin());
        }
        open
    }

    /// From where it is now, so that a way broken off never jumps.
    fn go(&mut self, to: f32, blinks: bool, now_us: u64) {
        (self.from, self.to) = (self.open(now_us), to);
        (self.since_us, self.blinks) = (now_us, blinks);
    }

    fn at(&mut self, open: f32) {
        (self.from, self.to, self.blinks) = (open, open, false);
    }
}

impl Way {
    /// How far up the light is, from 0, one level down, to 1, as they set it.
    pub fn open(&self, now_us: u64) -> f32 {
        self.0.lock().map_or(1.0, |goes| goes.open(now_us))
    }

    /// How much of `lit` shows: never less than one level down.
    pub fn share(&self, lit: crate::ring_face::Lit, now_us: u64) -> f32 {
        let lower = lit.step_down_share();
        lower + (1.0 - lower) * self.open(now_us)
    }

    /// Whether the lamp sleeps because somebody sent it to sleep, or is awake. None as it is muted or shut: that is
    /// shown at once, and no way goes on through it.
    pub fn sleeps(&self, asleep: Option<bool>, now_us: u64) {
        let Ok(mut goes) = self.0.lock() else { return };
        let was = std::mem::replace(&mut goes.asleep, asleep == Some(true));
        match asleep {
            None => goes.at(1.0),
            Some(true) if !was => match goes.stand {
                Some(Stand::Folding) => goes.go(0.0, false, now_us),
                // It lies there already, and goes no way.
                Some(Stand::Folded) => goes.at(0.0),
                _ => {}
            },
            Some(false) if was && goes.to < 1.0 => goes.go(1.0, false, now_us),
            _ => {}
        }
    }

    /// How the body stands, as the world says it. Only a change begins a way.
    pub fn stands(&self, stand: Stand, now_us: u64) {
        let Ok(mut goes) = self.0.lock() else { return };
        let was = goes.stand.replace(stand);
        if was == Some(stand) {
            return;
        }
        match stand {
            Stand::Folding if goes.asleep => goes.go(0.0, false, now_us),
            // Nobody said that it began.
            Stand::Folded if goes.asleep && was != Some(Stand::Folding) => {
                goes.go(0.0, false, now_us);
            }
            Stand::Rising if goes.open(now_us) < 1.0 => goes.go(1.0, true, now_us),
            Stand::Standing if goes.asleep && goes.to < 1.0 => goes.go(1.0, false, now_us),
            _ => {}
        }
    }

    /// They set another light: it is theirs at once, and this way is over.
    pub fn theirs(&self) {
        if let Ok(mut goes) = self.0.lock() {
            goes.at(1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ring_face::{LEVELS, Lit};

    const S: u64 = 1_000_000;
    /// The body's own time, as its unit has it.
    const WAY: u64 = 6 * S;

    fn asleep(stand: Stand) -> Way {
        let way = Way::default();
        way.stands(stand, S);
        way.sleeps(Some(true), S);
        way
    }

    /// Every level, down with the fold, through the sleep and up again: never under the level below, and there at its end.
    #[test]
    fn no_light_goes_further_than_one_level_down() {
        for level in 1..=LEVELS {
            let lit = Lit::of(true, "warm", level).unwrap();
            let lower = lit.step_down_share();
            let way = asleep(Stand::Standing);
            let mut last = 1.0;
            for ms in 0..30_000 {
                let now = S + ms * 1_000;
                match ms {
                    250 => way.stands(Stand::Folding, now),
                    6_500 => way.stands(Stand::Folded, now),
                    15_000 => way.sleeps(Some(false), now),
                    15_250 => way.stands(Stand::Rising, now),
                    21_500 => way.stands(Stand::Standing, now),
                    _ => {}
                }
                let share = way.share(lit, now);
                assert!((lower..=1.0).contains(&share), "{level} at {ms}: {share}");
                assert!((share - last).abs() < 0.02, "{level} at {ms}: a jump");
                last = share;
                if (6_500..15_000).contains(&ms) {
                    assert_eq!(share, lower, "{level} at {ms}: folded");
                }
            }
            assert_eq!(last, 1.0, "{level}: theirs again");
        }
    }

    #[test]
    fn it_begins_with_the_worlds_word_and_needs_no_other() {
        let way = asleep(Stand::Standing);
        assert_eq!(way.open(9 * S), 1.0, "it still stands");
        way.stands(Stand::Folding, 10 * S);
        assert_eq!(way.open(10 * S), 1.0);
        assert!((0.45..0.55).contains(&way.open(10 * S + WAY / 2)));
        // The same said again begins nothing.
        way.stands(Stand::Folding, 12 * S);
        assert_eq!(way.open(10 * S + WAY), 0.0);
        way.sleeps(Some(false), 20 * S);
        way.stands(Stand::Rising, 20 * S);
        assert_eq!(way.open(20 * S + WAY), 1.0);
    }

    /// One blink, halfway up, and none on the way down.
    #[test]
    fn it_blinks_once_as_it_rises() {
        let turns = |way: &Way, from: u64| {
            let opens: Vec<f32> = (0..=600).map(|n| way.open(from + n * 10_000)).collect();
            let steps: Vec<bool> = opens.windows(2).map(|two| two[1] < two[0]).collect();
            let falls = steps.windows(2).filter(|two| !two[0] && two[1]).count();
            (falls + usize::from(steps[0]), opens[300])
        };
        let way = asleep(Stand::Standing);
        way.stands(Stand::Folding, 10 * S);
        assert_eq!(turns(&way, 10 * S).0, 1, "down once");
        way.sleeps(Some(false), 20 * S);
        way.stands(Stand::Rising, 20 * S);
        let (falls, middle) = turns(&way, 20 * S);
        assert_eq!(falls, 1);
        assert!(middle < 0.05, "shut in the middle: {middle}");
    }

    /// Woken in the middle of its fold: from there, in the time that is left of the way.
    #[test]
    fn a_way_broken_off_goes_back_from_where_it_is() {
        let way = asleep(Stand::Standing);
        way.stands(Stand::Folding, 10 * S);
        let now = 10 * S + WAY / 2;
        let half = way.open(now);
        way.sleeps(Some(false), now);
        assert_eq!(way.open(now), half);
        way.stands(Stand::Rising, now);
        assert_eq!(way.open(now), half);
        assert!(way.open(now + WAY / 4) < 1.0);
        assert_eq!(way.open(now + WAY * 6 / 10), 1.0);
        // And sent to sleep again before it stood.
        let way = asleep(Stand::Folded);
        way.sleeps(Some(false), 10 * S);
        way.stands(Stand::Rising, 10 * S);
        way.sleeps(Some(true), 12 * S);
        let there = way.open(12 * S);
        way.stands(Stand::Folding, 12 * S);
        assert_eq!(way.open(12 * S), there);
        assert_eq!(way.open(12 * S + WAY), 0.0);
    }

    /// It lay folded as it was sent to sleep: down from the first frame on, and up as it rises.
    #[test]
    fn a_lamp_that_lies_folded_goes_no_way_down() {
        let way = asleep(Stand::Folded);
        assert_eq!(way.open(S), 0.0);
        way.sleeps(Some(false), 9 * S);
        assert_eq!(way.open(9 * S), 0.0);
        assert_eq!(way.open(9 * S + WAY), 1.0, "also if it never rises");
    }

    /// With no word of the body their light stays as they set it, and folding awake is nobody's sleep.
    #[test]
    fn without_a_word_or_a_sleep_the_light_stays() {
        let way = Way::default();
        way.sleeps(Some(true), S);
        way.sleeps(Some(false), 9 * S);
        for now in 1..20 {
            assert_eq!(way.open(now * S), 1.0);
        }
        for stand in [Stand::Folding, Stand::Folded, Stand::Rising] {
            way.stands(stand, 20 * S);
            assert_eq!(way.open(22 * S), 1.0, "{stand:?}");
        }
    }

    /// Another light of theirs, a mute or the slide ends it at once, and the end of the fold begins it no more.
    #[test]
    fn what_a_person_does_wins_at_once() {
        let way = asleep(Stand::Standing);
        way.stands(Stand::Folding, 10 * S);
        way.theirs();
        assert_eq!(way.open(11 * S), 1.0);
        way.stands(Stand::Folded, 16 * S);
        assert_eq!(way.open(30 * S), 1.0);
        let way = asleep(Stand::Folded);
        way.sleeps(None, 2 * S);
        assert_eq!(way.open(2 * S), 1.0);
    }
}
