//! When people have stopped talking to each other (`others_quiet`, the product owner's "only when something has changed", 30 Dec).
//! Each line of a talk that isn't the lamp's is no news by itself: whoever listens politely thinks about it once they pause.
//! What a line was is `pai-mind`'s word (`call/verdict`), and never judged here.
use pai_msgs::{CallVerdict, SaidTo};

/// So long after the last line people said to each other, with nobody in the middle of one, their talk rests. A measure of the
/// ear and no time to think: at 5, 10 and 20 s as good as the same thoughts would have been asked (two hours of records, 30 Dec).
pub const REST_US: u64 = 10_000_000;

#[derive(Debug, Default)]
pub(crate) struct Others {
    /// When the newest line somebody said to somebody else ended, until it is told that they have stopped.
    ended_us: Option<u64>,
    /// The line that was said last and that nobody has judged yet, and when it was last being said: it may go on with their talk.
    said: Option<(String, u64)>,
    /// A line that wasn't theirs ended so long after their last one that they've rested, whatever has begun since. A television whose
    /// next line begins before the last one is judged would hold it up for as long as it talks (Mirror PM).
    rested: bool,
    /// When the last line ended of the talk that was told as over: said again for its second reading, it begins no other.
    told_us: Option<u64>,
}

impl Others {
    /// `line` is being said at `now_us`, whoever it is for.
    pub(crate) fn being_said(&mut self, line: &str, now_us: u64) {
        self.said = Some((line.to_owned(), now_us));
    }

    /// Whom a line was for, once that is settled: a person, a pet or somebody on the phone. One to nobody, to themselves, from a radio
    /// or the lamp's own voice is no talk of theirs, and neither is one of which nobody can say.
    pub(crate) fn judged(&mut self, verdict: &CallVerdict) {
        if !verdict.settled {
            return;
        }
        // Not by the word on another line, as on an older one that was read again.
        self.said.take_if(|(line, _)| *line == verdict.line);
        let theirs = matches!(
            verdict.said_to,
            Some(SaidTo::Person | SaidTo::Phone | SaidTo::Pet)
        );
        let ended = verdict.ended_us.unwrap_or(verdict.at_us);
        if theirs && verdict.to_the_lamp() == Some(false) {
            if Some(ended) > self.told_us && Some(ended) > self.ended_us {
                self.ended_us = Some(ended);
                self.rested = false;
            }
        } else if self
            .ended_us
            .is_some_and(|last| ended.saturating_sub(last) >= REST_US)
        {
            self.rested = true;
        }
    }

    /// Since when they have been quiet, once for each talk that has come to rest by `now_us`.
    pub(crate) fn stopped(&mut self, now_us: u64) -> Option<u64> {
        let ended = self.ended_us?;
        let last = ended.max(self.said.as_ref().map_or(0, |(_, at)| *at));
        if !self.rested && now_us.saturating_sub(last) < REST_US {
            return None;
        }
        (self.ended_us, self.rested) = (None, false);
        self.told_us = Some(ended);
        Some(ended)
    }

    /// Memory forgot: nothing is known of a talk before it.
    pub(crate) fn over(&mut self) {
        (self.ended_us, self.said, self.rested) = (None, None, false);
    }
}
