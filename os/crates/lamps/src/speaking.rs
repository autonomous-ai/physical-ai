//! "I'm speaking now": what this lamp says of its own voice to the others, and what it takes of
//! theirs. No socket, bus or clock in it.
//!
//! **No words cross.** This side is given the id of what is being said and never its words, so what
//! is private and what isn't leave the lamp alike: that it speaks, and once over, for how long.
//! The other side reads who, on or off, and how long; whatever else a frame holds is left there.
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    time::{Duration, Instant},
};

/// "Speaking" is said again this often while it lasts, so that one lost is made good.
pub const AGAIN: Duration = Duration::from_secs(10);
/// With nothing said or heard of it for this long, an ask's sound is over, its end lost.
pub const QUIET: Duration = Duration::from_secs(5);
/// A lamp that said it was speaking and then nothing for this long isn't any more.
pub const LOST: Duration = Duration::from_secs(25);
/// Asks a person stopped, kept so that a late sentence of one says nothing.
const MOST_STOPPED: usize = 16;
/// The frame's text: lite drops a message without one, and reads `data` for its own code alone.
pub const TEXT: &str = "speaking";

/// What to tell the other lamps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Say {
    On,
    Off { ms: u64 },
}

impl Say {
    /// The frame's `data`.
    pub fn data(self) -> Value {
        match self {
            Self::On => json!({"act": TEXT, "on": true}),
            Self::Off { ms } => json!({"act": TEXT, "on": false, "ms": ms}),
        }
    }
}

/// This lamp's own speaking.
#[derive(Default)]
pub struct Speaking {
    /// The asks under way, each with when something was last heard of it.
    asks: BTreeMap<String, Instant>,
    /// Since when, and when it was last said; none while quiet.
    on: Option<(Instant, Instant)>,
    stopped: VecDeque<String>,
}

impl Speaking {
    /// A piece of the ask `of` is being said (`voice/saying`).
    pub fn says(&mut self, of: &str, now: Instant) -> Option<Say> {
        if self.stopped.iter().any(|stopped| stopped == of) {
            return None;
        }
        self.asks.insert(of.to_owned(), now);
        self.tick(now)
    }

    /// Sound of the ask `of` left the speaker (`speaker/played`), or it is over.
    pub fn played(&mut self, of: &str, over: bool, now: Instant) -> Option<Say> {
        let heard = self.asks.get_mut(of)?;
        *heard = now;
        if over {
            self.asks.remove(of);
        }
        self.tick(now)
    }

    /// A person said stop: it ends what is told as well.
    pub fn stop(&mut self, now: Instant) -> Option<Say> {
        for of in std::mem::take(&mut self.asks).into_keys() {
            self.stopped.push_back(of);
        }
        while self.stopped.len() > MOST_STOPPED {
            self.stopped.pop_front();
        }
        self.tick(now)
    }

    pub fn tick(&mut self, now: Instant) -> Option<Say> {
        self.asks
            .retain(|_, heard| now.saturating_duration_since(*heard) < QUIET);
        match (self.on, self.asks.is_empty()) {
            (None, false) => {
                self.on = Some((now, now));
                Some(Say::On)
            }
            (Some((since, _)), true) => {
                self.on = None;
                let ms = now.saturating_duration_since(since).as_millis();
                Some(Say::Off {
                    ms: u64::try_from(ms).unwrap_or(u64::MAX),
                })
            }
            (Some((since, said)), false) if now.saturating_duration_since(said) >= AGAIN => {
                self.on = Some((since, now));
                Some(Say::On)
            }
            _ => None,
        }
    }
}

/// Which other lamps are speaking.
#[derive(Default)]
pub struct Others {
    /// Each with when it last said so.
    speaking: BTreeMap<String, Instant>,
}

impl Others {
    /// The `data` of a frame from `from`: what is new of it, if anything.
    pub fn hear(&mut self, from: &str, data: &Value, now: Instant) -> Option<Say> {
        if data.get("act").and_then(Value::as_str) != Some(TEXT) {
            return None;
        }
        if data.get("on").and_then(Value::as_bool)? {
            self.speaking
                .insert(from.to_owned(), now)
                .is_none()
                .then_some(Say::On)
        } else {
            self.speaking.remove(from)?;
            let ms = data.get("ms").and_then(Value::as_u64).unwrap_or(0);
            Some(Say::Off { ms })
        }
    }

    /// The lamps no longer speaking for all we know: silent for [`LOST`], or not `here`.
    pub fn over(&mut self, here: &[String], now: Instant) -> Vec<String> {
        let gone: Vec<String> = self
            .speaking
            .iter()
            .filter(|(name, said)| {
                now.saturating_duration_since(**said) >= LOST || !here.contains(name)
            })
            .map(|(name, _)| name.clone())
            .collect();
        for name in &gone {
            self.speaking.remove(name);
        }
        gone
    }
}

#[cfg(test)]
#[path = "speaking_tests.rs"]
mod tests;
