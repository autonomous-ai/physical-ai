//! "I'm speaking now": what this lamp says of its own voice to the others, and what it takes of
//! theirs. No socket, bus or clock in it.
//!
//! **No words cross.** This side is given the id of what is being said and never its words, so what
//! is private and what isn't leave the lamp alike: that it speaks, and once over, for how long.
//! The other side reads who, on or off, and how long; whatever else a frame holds is left there.
use crate::link::{HELLO, STAYS};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::{Duration, Instant},
};

/// "Speaking" is said again as often as "I am here" while it lasts, so that one lost is made good.
pub const AGAIN: Duration = HELLO;
/// A lamp that said it was speaking and then nothing for as long as forgets a lamp isn't any more.
pub const LOST: Duration = STAYS;
/// Asks a person stopped, kept so that a late sentence of one says nothing.
const MOST_STOPPED: usize = 16;
/// The frame's text: lite drops a message without one, and reads `data` for its own code alone.
pub const TEXT: &str = "speaking";

/// What to tell the other lamps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Say {
    /// Speaking; `name`: its own name is sounding in what it says just now.
    On {
        name: bool,
    },
    Off {
        ms: u64,
    },
}

impl Say {
    /// The frame's `data`.
    pub fn data(self) -> Value {
        match self {
            Self::On { name: false } => json!({"act": TEXT, "on": true}),
            Self::On { name: true } => json!({"act": TEXT, "on": true, "name": true}),
            Self::Off { ms } => json!({"act": TEXT, "on": false, "ms": ms}),
        }
    }
}

/// This lamp's own speaking.
#[derive(Default)]
pub struct Speaking {
    /// The asks under way. Each ends when the speaker says so (`speaker/played`'s `ended`, for one
    /// played out, dropped or failed), by a stop, or with [`Speaking::lost`].
    asks: BTreeSet<String>,
    /// Since when, and when it was last said; none while quiet.
    on: Option<(Instant, Instant)>,
    /// Whether its name sounds in it, as last told.
    name: bool,
    stopped: VecDeque<String>,
}

impl Speaking {
    /// A piece of the ask `of` is being said (`voice/saying`).
    pub fn says(&mut self, of: &str, now: Instant) -> Option<Say> {
        if self.stopped.iter().any(|stopped| stopped == of) {
            return None;
        }
        self.asks.insert(of.to_owned());
        self.tick(now)
    }

    /// The ask `of` is over (`speaker/played`'s `ended`).
    pub fn ended(&mut self, of: &str, now: Instant) -> Option<Say> {
        self.asks.remove(of);
        self.tick(now)
    }

    /// Something of the voice or the speaker was lost, or one of them started again, so an end may
    /// never come: nothing is taken to be under way until the voice says so.
    pub fn lost(&mut self, now: Instant) -> Option<Say> {
        self.asks.clear();
        self.tick(now)
    }

    /// Whether the ask `of` is being told as speaking.
    pub fn under_way(&self, of: &str) -> bool {
        self.asks.contains(of)
    }

    /// A person said stop: it ends what is told as well.
    pub fn stop(&mut self, now: Instant) -> Option<Say> {
        for of in std::mem::take(&mut self.asks) {
            self.stopped.push_back(of);
        }
        while self.stopped.len() > MOST_STOPPED {
            self.stopped.pop_front();
        }
        self.tick(now)
    }

    /// Its own name began or stopped sounding in what it says: told at once, while it speaks.
    pub fn name(&mut self, sounds: bool, now: Instant) -> Option<Say> {
        let (since, _) = self.on?;
        if sounds == self.name {
            return None;
        }
        self.name = sounds;
        self.on = Some((since, now));
        Some(Say::On { name: sounds })
    }

    pub fn tick(&mut self, now: Instant) -> Option<Say> {
        match (self.on, self.asks.is_empty()) {
            (None, false) => {
                self.on = Some((now, now));
                Some(Say::On { name: self.name })
            }
            (Some((since, _)), true) => {
                (self.on, self.name) = (None, false);
                let ms = now.saturating_duration_since(since).as_millis();
                Some(Say::Off {
                    ms: u64::try_from(ms).unwrap_or(u64::MAX),
                })
            }
            (Some((since, said)), false) if now.saturating_duration_since(said) >= AGAIN => {
                self.on = Some((since, now));
                Some(Say::On { name: self.name })
            }
            _ => None,
        }
    }
}

/// The words beside a frame: **the comparison's build alone** (`compare-words`), which no lamp has.
#[cfg(feature = "compare-words")]
pub fn words(data: &Value) -> Option<String> {
    if data.get("act").and_then(Value::as_str) != Some(TEXT) {
        return None;
    }
    let words = data.get("words").and_then(Value::as_str)?;
    let words = pai_msgs::lamps_line(words, WORDS_MOST);
    (!words.is_empty()).then_some(words)
}

/// The most characters of a piece's words: with them the frame's data stays within the link's.
#[cfg(feature = "compare-words")]
pub const WORDS_MOST: usize = 300;

/// Which other lamps are speaking.
#[derive(Default)]
pub struct Others {
    /// Each with when it last said so, and whether its name sounded then.
    speaking: BTreeMap<String, (Instant, bool)>,
}

impl Others {
    /// The `data` of a frame from `from`: what is new of it, if anything.
    pub fn hear(&mut self, from: &str, data: &Value, now: Instant) -> Option<Say> {
        if data.get("act").and_then(Value::as_str) != Some(TEXT) {
            return None;
        }
        if data.get("on").and_then(Value::as_bool)? {
            let name = data.get("name").and_then(Value::as_bool) == Some(true);
            let before = self.speaking.insert(from.to_owned(), (now, name));
            (before.map(|(_, had)| had) != Some(name)).then_some(Say::On { name })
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
            .filter(|(name, (said, _))| {
                now.saturating_duration_since(*said) >= LOST || !here.contains(name)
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
