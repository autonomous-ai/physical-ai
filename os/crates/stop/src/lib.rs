//! `pai-stop`: "stop", "wait" and "hold on", heard in the sound itself
//! (`docs/stop-word.md`), and said on `stop/heard` at once.
//!
//! - [`Once`]: when a run of scores is one word.
//! - [`speech`]: whether someone speaks as it is heard.
//! - [`own`]: whether the word is one the lamp is saying itself.
//! - [`again`]: over its own voice, a second look at each hint, without that voice ([`behind`]).
//!
//! It keeps the last four seconds of sound in memory while it listens, writes none, and never prints or passes on a word of
//! the lamp's.
#![deny(clippy::print_stderr, clippy::print_stdout, clippy::dbg_macro)]

pub mod again;
pub mod behind;
pub mod own;
pub mod speech;

use pai_msgs::StopOver;
use pai_name::said::HOLD_OFF;
use std::time::Instant;

/// `stop.onnx` itself, so that no lamp has a file more to fetch.
pub const MODEL: &[u8] = include_bytes!("../../../../models/stop/stop.onnx");
/// The bar the model was measured at (`docs/stop-word.md`).
pub const LEAST: f32 = 0.9;
/// The bar over the lamp's own voice. A word under a voice scores lower: a real
/// "stop" over a story reached 0.881 on 24 Dec and the story went on for 11 s
/// (the PM, #12464). Of 263 words under a voice as loud, 81 reach this bar and
/// 50 reach [`LEAST`]. Talk reaches it two to three times as often, which costs
/// something only in the minutes the lamp speaks.
pub const LEAST_OVER_ITS_VOICE: f32 = pai_msgs::StopLooked::OVER_ITS_VOICE;
/// The bar while a skill or an act moves the lamp, as a dance does, and it doesn't speak.
/// With the model before this one, of 72 bare "stop"s by computer voices with
/// room echo, 43 reached it and 27 reached [`LEAST`] (hear-m2, #12464, 24 Dec). Talk reaches it about twice as often, and a wrong
/// one holds the body for 3 s.
pub const LEAST_OVER_A_MOVE: f32 = 0.8;
/// Its voice counts for this long after it: the model looks back over 1.3 s,
/// and the voice falls silent at a person's first sound, before the word is out.
pub const ITS_VOICE_LASTS_US: u64 = 1_500_000;
/// A word's score counts from here in the journal, though it is not said:
/// one played run then shows what every bar would have heard.
pub const NEAR: f32 = 0.5;
/// The same while the lamp speaks. Its voice hides a word: two real "stop"s
/// over a story left no trace from [`NEAR`] (24 Dec, #12464), so the journal
/// couldn't say whether they were faint or not listened to.
pub const NEAR_OVER_ITS_VOICE: f32 = 0.3;
/// Two grids of 80 ms steps, 40 ms apart: over 20 of the Mac's voices a
/// bare "Wait." reached the bar for 12, and for 4 with one grid.
pub const STEP_MS: usize = 40;

/// The models run while the lamp speaks, moves or runs a skill, and this long
/// after: with the lamp still there is nothing to stop, and they would only
/// warm it.
pub const LISTENS_ON_US: u64 = 5_000_000;

/// What the lamp was at as a word was heard at `now_us`, by when it last spoke
/// and last did what somebody or something set going: a word takes most of a
/// second to be heard, and the voice falls silent at a person's first sound.
pub fn over(spoke_us: Option<u64>, acted_us: Option<u64>, now_us: u64) -> StopOver {
    let just = |at: Option<u64>| at.is_some_and(|at| now_us <= at + ITS_VOICE_LASTS_US);
    StopOver {
        words: just(spoke_us),
        r#move: just(acted_us),
    }
}

/// The bar at each step. A run of scores keeps the one it began under: a score
/// left up by talk in the quiet is no stop as the lamp begins to answer it.
#[derive(Default)]
pub struct Bar {
    run: Option<f32>,
}

impl Bar {
    /// The bar for `score` at `now_us`, the lamp last speaking at `spoke_us`,
    /// and `acts` if a skill or an act moves it.
    pub fn at(&mut self, score: f32, spoke_us: Option<u64>, acts: bool, now_us: u64) -> f32 {
        let least = bar(spoke_us, acts, now_us);
        if score < LEAST_OVER_ITS_VOICE {
            self.run = None;
            return least;
        }
        *self.run.get_or_insert(least)
    }

    /// The models began again: the run that was up is of before.
    pub fn forget(&mut self) {
        self.run = None;
    }
}

/// The bar at `now_us`, the lamp last speaking at `spoke_us`.
fn bar(spoke_us: Option<u64>, acts: bool, now_us: u64) -> f32 {
    if spoke_us.is_some_and(|us| now_us.saturating_sub(us) <= ITS_VOICE_LASTS_US) {
        LEAST_OVER_ITS_VOICE
    } else if acts {
        LEAST_OVER_A_MOVE
    } else {
        LEAST
    }
}

/// The best score of each run that stays from [`NEAR`], or over its voice
/// from [`NEAR_OVER_ITS_VOICE`], to under the bar, for the journal alone.
#[derive(Default)]
pub struct Nears {
    best: f32,
    reached: bool,
}

impl Nears {
    /// A step's score, and the bar at that step: a run's best, once it is
    /// over and never reached the bar.
    pub fn score(&mut self, score: f32, least: f32) -> Option<f32> {
        let from = if least <= LEAST_OVER_ITS_VOICE {
            NEAR_OVER_ITS_VOICE
        } else {
            NEAR
        };
        if score >= from {
            self.best = self.best.max(score);
            self.reached |= score >= least;
            return None;
        }
        let run = std::mem::take(self);
        (run.best > 0.0 && !run.reached).then_some(run.best)
    }
}

/// One hearing a word, at the first step that reaches the bar. The model
/// looks back over 1.3 s, so its score can stay up longer than a hold-off:
/// the next word counts once the score has fallen and [`HOLD_OFF`] is over.
#[derive(Default)]
pub struct Once {
    up: bool,
    quiet_until: Option<Instant>,
}

impl Once {
    /// A step's score, and the bar at that step ([`Bar`]): whether a word
    /// begins to be heard with it.
    pub fn score(&mut self, score: f32, least: f32, now: Instant) -> bool {
        let was_up = std::mem::replace(&mut self.up, score >= least);
        if !self.up || was_up || self.quiet_until.is_some_and(|until| now < until) {
            return false;
        }
        self.quiet_until = Some(now + HOLD_OFF);
        true
    }

    /// The models began again: the score that was up is of before.
    pub fn forget(&mut self) {
        self.up = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn heard(scores: &[f32]) -> Vec<usize> {
        let start = Instant::now();
        let mut once = Once::default();
        (0..scores.len())
            .filter(|&step| {
                once.score(
                    scores[step],
                    LEAST,
                    start + Duration::from_millis(80 * step as u64),
                )
            })
            .collect()
    }

    #[test]
    fn a_word_is_heard_once_at_the_step_that_reaches_the_bar() {
        assert_eq!(heard(&[0.1, 0.89, 0.9, 0.99, 0.95, 0.2]), [2]);
        // Up for longer than the hold-off, as the model's look back leaves it.
        let mut long = vec![0.1];
        long.extend([0.97; 18]);
        assert_eq!(heard(&long), [1]);
    }

    #[test]
    fn a_dip_is_the_same_word_and_a_later_one_is_another() {
        assert_eq!(heard(&[0.95, 0.5, 0.95]), [0]);
        let mut twice = vec![0.95, 0.95];
        twice.extend([0.1; 12]);
        twice.push(0.95);
        assert_eq!(heard(&twice), [0, 14]);
    }

    #[test]
    fn a_run_under_the_bar_is_one_near_word() {
        let mut nears = Nears::default();
        let scores = [0.4, 0.6, 0.88, 0.7, 0.3, 0.2, 0.6, 0.95, 0.1, 0.5, 0.0];
        let said: Vec<f32> = scores
            .iter()
            .filter_map(|&s| nears.score(s, LEAST))
            .collect();
        assert_eq!(said, [0.88, 0.5]);
    }

    #[test]
    fn a_word_is_over_what_the_lamp_was_at_a_moment_ago() {
        let was = |over: StopOver| (over.words, over.r#move);
        assert_eq!(was(over(None, None, 9_000_000)), (false, false));
        assert_eq!(was(over(Some(9_000_000), None, 10_500_000)), (true, false));
        assert_eq!(was(over(Some(9_000_000), None, 10_500_001)), (false, false));
        assert_eq!(was(over(None, Some(9_000_000), 9_100_000)), (false, true));
    }

    #[test]
    fn the_bar_is_lower_over_the_lamps_voice_and_a_moment_after_it() {
        assert_eq!(bar(None, false, 9_000_000), LEAST);
        assert_eq!(bar(None, true, 9_000_000), LEAST_OVER_A_MOVE);
        assert_eq!(bar(Some(9_000_000), true, 9_000_000), LEAST_OVER_ITS_VOICE);
        assert_eq!(bar(Some(9_000_000), false, 9_000_000), LEAST_OVER_ITS_VOICE);
        assert_eq!(
            bar(Some(9_000_000), false, 10_500_000),
            LEAST_OVER_ITS_VOICE
        );
        assert_eq!(bar(Some(9_000_000), false, 10_500_001), LEAST);
    }

    #[test]
    fn a_word_over_a_move_counts_from_its_own_bar() {
        let (mut bar, mut once, now) = (Bar::default(), Once::default(), Instant::now());
        let mut heard = |score, acts| {
            let least = bar.at(score, None, acts, 9_000_000);
            once.score(score, least, now)
        };
        assert!(!heard(0.75, true), "its voice's bar is not a move's");
        assert!(heard(0.82, true));
        assert!(!heard(0.1, false));
        assert!(!heard(0.82, false), "begun in the quiet");
        assert!(!heard(0.82, true), "the same word, as a move begins");
    }

    #[test]
    fn a_score_up_since_the_quiet_is_no_stop_as_the_lamp_begins_to_speak() {
        let (mut bar, mut once, now) = (Bar::default(), Once::default(), Instant::now());
        let mut heard = |score, spoke_us| {
            let least = bar.at(score, spoke_us, false, 9_000_000);
            once.score(score, least, now)
        };
        assert!(!heard(0.8, None));
        assert!(!heard(0.8, Some(9_000_000)), "of before its voice");
        assert!(!heard(0.6, Some(9_000_000)));
        assert!(heard(0.8, Some(9_000_000)), "a word over its voice");
        // A run begun over its voice keeps its bar too.
        let mut bar = Bar::default();
        assert_eq!(bar.at(0.75, Some(1), false, 1), LEAST_OVER_ITS_VOICE);
        assert_eq!(
            bar.at(0.75, Some(1), false, 9_000_000),
            LEAST_OVER_ITS_VOICE
        );
        bar.forget();
        assert_eq!(bar.at(0.75, Some(1), false, 9_000_000), LEAST);
    }

    #[test]
    fn a_stop_under_the_lamps_voice_is_heard_and_is_no_near_word() {
        let (now, scores) = (Instant::now(), [0.2, 0.55, 0.78, 0.6, 0.1]);
        for (least, heard, near) in [(LEAST_OVER_ITS_VOICE, 1, None), (LEAST, 0, Some(0.78))] {
            let (mut once, mut nears) = (Once::default(), Nears::default());
            let begun = scores.iter().filter(|&&s| once.score(s, least, now));
            assert_eq!(begun.count(), heard);
            let said = scores.iter().find_map(|&s| nears.score(s, least));
            assert_eq!(said, near);
        }
        // One heard over its voice whose tail comes after it is still that word.
        let (mut once, mut nears) = (Once::default(), Nears::default());
        assert!(once.score(0.8, LEAST_OVER_ITS_VOICE, now));
        assert!(!once.score(0.8, LEAST, now));
        assert_eq!(nears.score(0.8, LEAST_OVER_ITS_VOICE), None);
        assert_eq!(nears.score(0.8, LEAST), None);
        assert_eq!(nears.score(0.1, LEAST), None);
    }

    #[test]
    fn a_faint_word_is_near_only_over_the_lamps_voice() {
        for (least, near) in [(LEAST_OVER_ITS_VOICE, Some(0.35)), (LEAST, None)] {
            let mut nears = Nears::default();
            let said = [0.1, 0.35, 0.32, 0.1]
                .iter()
                .find_map(|&s| nears.score(s, least));
            assert_eq!(said, near);
        }
    }

    #[test]
    fn the_model_built_in_is_the_pinned_one() {
        assert_eq!(pai_name::hear::is_the_stop_model(MODEL), Ok(()));
    }

    /// The contract tells all the sound one hearing is made from, for whoever looks for the word there.
    #[test]
    fn a_hearing_is_made_from_as_much_as_is_told() {
        let window_us = pai_name::hear::WINDOW as u64 * 1_000_000 / 16_000;
        assert_eq!(pai_msgs::StopHeard::HEARD_OF_US, window_us);
    }
}
