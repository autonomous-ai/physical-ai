//! When the voice is next asked for a sound made ahead (the wait's sounds,
//! the down lines, the fixed answers, the care line) after it failed one.
//! Each is asked for as the worker starts and again as each line begins
//! until it is kept. With no wait between, a voice that refuses every
//! sentence was asked for every one of them, twice each, at every line the
//! lamp heard: on lamp-a63e on 23 Dec, its usage limit reached until the
//! next morning, 2,124 refused sentences in under half an hour.
use std::{sync::Mutex, time::Duration};
use tokio::time::Instant;

/// The wait after the first failure: a lamp started a moment before its
/// network still has its lines within a few heard lines.
pub(super) const FIRST_WAIT: Duration = Duration::from_secs(10);
/// The longest wait, twice the last at each failure. Never the usage limit's
/// own reset time: a person may raise the limit long before it.
pub(super) const MOST_WAIT: Duration = Duration::from_secs(600);

/// One maker's wait: not before `.0`, and the wait last taken.
#[derive(Default)]
pub(super) struct Pause(Mutex<Option<(Instant, Duration)>>);

impl Pause {
    /// Whether the voice is not to be asked yet.
    pub(super) fn on(&self) -> bool {
        self.0
            .lock()
            .is_ok_and(|wait| wait.is_some_and(|(until, _)| Instant::now() < until))
    }

    /// The voice failed one: how long until it is asked again. One asked
    /// before the wait began and failed within it does not lengthen it.
    pub(super) fn failed(&self) -> Duration {
        let Ok(mut wait) = self.0.lock() else {
            return MOST_WAIT;
        };
        if let Some((until, _)) = *wait
            && Instant::now() < until
        {
            return until - Instant::now();
        }
        let next = wait.map_or(FIRST_WAIT, |(_, last)| (last * 2).min(MOST_WAIT));
        *wait = Some((Instant::now() + next, next));
        next
    }

    /// The voice answered: ask at the next line.
    pub(super) fn end(&self) {
        if let Ok(mut wait) = self.0.lock() {
            *wait = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn each_failure_waits_twice_as_long_up_to_the_most_and_an_answer_ends_it() {
        let pause = Pause::default();
        for seconds in [10, 20, 40, 80, 160, 320, 600, 600] {
            let wait = Duration::from_secs(seconds);
            assert!(!pause.on());
            assert_eq!(pause.failed(), wait);
            tokio::time::advance(wait - Duration::from_secs(1)).await;
            assert!(pause.on());
            // Another asked before the wait: it is no longer for it.
            assert_eq!(pause.failed(), Duration::from_secs(1));
            tokio::time::advance(Duration::from_secs(1)).await;
        }
        pause.failed();
        pause.end();
        assert!(!pause.on());
        assert_eq!(pause.failed(), FIRST_WAIT);
    }
}
