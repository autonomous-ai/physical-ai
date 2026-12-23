//! `pai-stop`: "stop", "wait" and "hold on", heard in the sound itself
//! (`docs/stop-word.md`), and said on `stop/heard` at once.
//!
//! - [`Once`]: when a run of scores is one word.
//! - [`own`]: whether the word is one the lamp is saying itself.
//!
//! It keeps no sound, and never prints or passes on a word of the lamp's.
#![deny(clippy::print_stderr, clippy::print_stdout, clippy::dbg_macro)]

pub mod own;

use pai_name::said::HOLD_OFF;
use std::time::Instant;

/// `stop.onnx` itself, so that no lamp has a file more to fetch.
pub const MODEL: &[u8] = include_bytes!("../../../../models/stop/stop.onnx");
/// The bar the model was measured at (`docs/stop-word.md`).
pub const LEAST: f32 = 0.9;
/// A word's score counts from here in the journal, though it is not said:
/// one played run then shows what every bar would have heard.
pub const NEAR: f32 = 0.5;
/// Two grids of 80 ms steps, 40 ms apart: over 20 of the Mac's voices a
/// bare "Wait." reached the bar for 12, and for 4 with one grid.
pub const STEP_MS: usize = 40;

/// The models run from the start of the lamp's sound until this long after
/// its end: `pai-call` takes a stop with no name only while the lamp speaks
/// or in a line begun over its words, so in a silent room they would only
/// warm the lamp.
pub const LISTENS_ON_US: u64 = 5_000_000;

/// The best score of each run that stays from [`NEAR`] to under the bar, for
/// the journal alone.
#[derive(Default)]
pub struct Nears {
    best: f32,
}

impl Nears {
    /// A step's score: a run's best, once it is over and never reached the
    /// bar.
    pub fn score(&mut self, score: f32) -> Option<f32> {
        if score >= NEAR {
            self.best = self.best.max(score);
            return None;
        }
        let best = std::mem::take(&mut self.best);
        (NEAR..LEAST).contains(&best).then_some(best)
    }
}

/// One hearing a word, at the first step that reaches the bar. The model
/// looks back over 1.3 s, so its score can stay up longer than a hold-off:
/// the next word counts once the score has fallen and [`HOLD_OFF`] is over.
pub struct Once {
    least: f32,
    up: bool,
    quiet_until: Option<Instant>,
}

impl Once {
    pub fn new(least: f32) -> Self {
        Self {
            least,
            up: false,
            quiet_until: None,
        }
    }

    /// A step's score: whether a word begins to be heard with it.
    pub fn score(&mut self, score: f32, now: Instant) -> bool {
        let was_up = std::mem::replace(&mut self.up, score >= self.least);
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
        let mut once = Once::new(LEAST);
        (0..scores.len())
            .filter(|&step| {
                once.score(
                    scores[step],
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
        let said: Vec<f32> = scores.iter().filter_map(|&s| nears.score(s)).collect();
        assert_eq!(said, [0.88, 0.5]);
    }

    #[test]
    fn the_model_built_in_is_the_pinned_one() {
        assert_eq!(pai_name::hear::is_the_stop_model(MODEL), Ok(()));
    }
}
