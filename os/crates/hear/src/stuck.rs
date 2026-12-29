//! A net under a fault whose cause isn't known: a reading of a line that was begun and never came back, while
//! speech to text answers. pai-hear then ends with an error, and its unit begins it anew. It mends nothing.
//!
//! All of this runs on the main loop, and the look on a thread of its own: what reads the lines is one thread, and
//! it may be the one that is stuck.

use crate::{reading::LAST_WORDS, stream, stream::Service, stream::Stream, whole};
use std::{
    collections::HashMap,
    hash::Hash,
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread,
    time::{Duration, Instant},
};

/// As long as a reading may take once its line is over, by the time limits it has: a connection, its last words, and
/// the whole line at the nearer server and then at the relay.
pub const LIMIT: Duration = Duration::from_secs(
    stream::CONNECT.as_secs()
        + LAST_WORDS.as_secs()
        + 2 * (whole::CONNECT.as_secs() + whole::STALL.as_secs()),
);

pub struct Stuck<Id> {
    /// Since when each reading of a line that is over has been waited for.
    since: HashMap<Id, Instant>,
    /// When a reading last told anything.
    came_back: Option<Instant>,
    /// The look at speech to text that is under way: whether it answered.
    look: Option<Receiver<bool>>,
}

impl<Id> Default for Stuck<Id> {
    fn default() -> Self {
        Self {
            since: HashMap::new(),
            came_back: None,
            look: None,
        }
    }
}

impl<Id: Eq + Hash + Copy> Stuck<Id> {
    pub fn came_back(&mut self, now: Instant) {
        self.came_back = Some(now);
    }

    /// `waiting`: the readings of lines that are over and have not ended. True: end, to be begun anew.
    pub fn ends(
        &mut self,
        waiting: &[Id],
        now: Instant,
        look: impl FnOnce() -> Receiver<bool>,
    ) -> bool {
        self.since.retain(|id, _| waiting.contains(id));
        for id in waiting {
            self.since.entry(*id).or_insert(now);
        }
        let long = |since: &Instant| now.duration_since(*since) >= LIMIT;
        // One behind another is long over while the one before it still tells something: nothing at all must.
        let stuck = self.since.values().any(long) && self.came_back.as_ref().is_none_or(long);
        if !stuck {
            self.look = None;
            return false;
        }
        match self.look.as_ref().map(Receiver::try_recv) {
            Some(Ok(true)) => return true,
            Some(Err(TryRecvError::Empty)) => {}
            // No answer: the net may be away, and then a new start would help nothing.
            Some(Ok(false) | Err(TryRecvError::Disconnected)) => self.look = None,
            None => self.look = Some(look()),
        }
        false
    }
}

/// Whether speech to text opens a connection, asked from a thread that shares nothing with the readings.
pub fn look(service: Service) -> Receiver<bool> {
    let (tells, told) = channel();
    thread::spawn(move || {
        let own = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        let Ok(own) = own else {
            return;
        };
        let answered = own.block_on(async {
            tokio::time::timeout(stream::CONNECT, Stream::open(&service))
                .await
                .is_ok_and(|opened| opened.is_ok())
        });
        let _ = tells.send(answered);
        // A name's lookup that hangs would hold the drop.
        own.shutdown_background();
    });
    told
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(answer: Option<bool>) -> impl FnOnce() -> Receiver<bool> {
        move || {
            let (tells, told) = channel();
            match answer {
                Some(answer) => tells.send(answer).unwrap(),
                // Still under way.
                None => std::mem::forget(tells),
            }
            told
        }
    }

    #[test]
    fn only_a_reading_that_never_came_back_while_the_service_answers_ends_it() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let late = LIMIT.as_secs() + 1;
        let mut stuck = Stuck::default();
        assert!(!stuck.ends(&[1], at(0), says(Some(true))));
        assert!(!stuck.ends(&[1], at(late - 2), says(Some(true))));
        // Long enough: it looks, and ends at the next turn of the loop.
        assert!(!stuck.ends(&[1], at(late), says(Some(true))));
        assert!(stuck.ends(&[1], at(late + 1), says(Some(true))));
    }

    #[test]
    fn a_net_that_is_away_ends_nothing_and_is_looked_at_again() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let mut stuck = Stuck::default();
        assert!(!stuck.ends(&[1], at(0), says(None)));
        for s in 0..20 {
            assert!(!stuck.ends(&[1], at(LIMIT.as_secs() + s), says(Some(false))));
        }
        assert!(!stuck.ends(&[1], at(LIMIT.as_secs() + 30), says(None)));
        assert!(!stuck.ends(&[1], at(LIMIT.as_secs() + 31), says(Some(true))));
    }

    #[test]
    fn a_reading_that_comes_back_or_is_given_up_ends_nothing() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let late = LIMIT.as_secs() + 1;
        let mut stuck = Stuck::default();
        assert!(!stuck.ends(&[1], at(0), says(Some(true))));
        // Given up: a mute, a closed slide and sleep drop every reading.
        assert!(!stuck.ends(&[], at(late), says(Some(true))));
        assert!(!stuck.ends(&[1], at(late + 1), says(Some(true))));
        // Another one told something since.
        stuck.came_back(at(2 * late));
        assert!(!stuck.ends(&[1], at(2 * late + 1), says(Some(true))));
    }
}
