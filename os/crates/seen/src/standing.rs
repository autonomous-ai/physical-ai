//! Whether the owner's opt-in stands, as [`crate::serve`] holds it
//! ([`crate::opt_in::OptIn::on`]: the kept yes, taken from `consent/state`
//! and asked at every step, not undone by a forget since), for the part of
//! `pai-eyes` that counts visits (`humans/familiar`, #1670). Nothing of the
//! yes itself: no time, no `by`, no name.
//!
//! One value inside one process: it was the topic `seen/opt_in` while
//! `pai-seen` was a program of its own.
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// Off until a yes is said; a no turns it off at once; and a yes not said
/// again within [`Standing::LASTS`] has run out, so a loop that hangs lets
/// go as one that stops does.
#[derive(Clone, Debug, Default)]
pub struct Standing {
    /// When the yes that stands was last said; none after a no.
    yes_at: Arc<Mutex<Option<Instant>>>,
}

impl Standing {
    /// How long a yes counts after it was said.
    pub const LASTS: Duration = Duration::from_secs(3);

    /// Says whether the opt-in stands now.
    pub fn say(&self, on: bool) {
        self.say_at(on, Instant::now());
    }

    fn say_at(&self, on: bool, now: Instant) {
        *self.yes_at.lock().unwrap_or_else(|p| p.into_inner()) = on.then_some(now);
    }

    /// Whether it stands now. The lock is held for one comparison, so a look
    /// never waits on it.
    pub fn on(&self) -> bool {
        self.on_at(Instant::now())
    }

    fn on_at(&self, now: Instant) -> bool {
        self.yes_at
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some_and(|at| now.saturating_duration_since(at) < Self::LASTS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Off before any yes, on at a yes, off at once at a no, and a yes not
    /// said again runs out.
    #[test]
    fn a_yes_stands_until_a_no_or_until_it_runs_out() {
        let standing = Standing::default();
        let read = standing.clone();
        assert!(!read.on(), "off before any yes");
        let at = Instant::now();
        standing.say_at(true, at);
        assert!(read.on_at(at));
        assert!(read.on_at(at + Standing::LASTS - Duration::from_millis(1)));
        assert!(!read.on_at(at + Standing::LASTS), "it ran out");
        standing.say_at(true, at + Standing::LASTS);
        assert!(read.on_at(at + Standing::LASTS), "said again");
        standing.say_at(false, at + Standing::LASTS);
        assert!(!read.on_at(at + Standing::LASTS), "a no at once");
    }
}
