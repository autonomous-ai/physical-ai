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

/// "Speaking" is said again this often while the speaker plays, so that it goes on at the others.
pub const AGAIN: Duration = Duration::from_secs(5);
/// How long each "on" holds, three paces of saying it again: told with it, and the longest the hearing lamp believes any, whatever a frame says. A lost
/// "off", a killed program or a dead voice end by themselves.
pub const LASTS: Duration = AGAIN.saturating_mul(3);
/// Asks a person stopped, kept so that a late sentence of one says nothing.
const MOST_STOPPED: usize = 16;
/// What a frame's `data` says it is, as `act`. The frame has no text, so lite drops it unread.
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
    asks: BTreeMap<String, u64>,
    /// Since when, and when it was last said; none while quiet.
    on: Option<(Instant, Instant)>,
    /// Whether its name sounds in it, as last told.
    name: bool,
    stopped: VecDeque<String>,
    /// Asks let go by a lost message, with when each began: one that goes on sounding is told again.
    let_go: BTreeMap<String, u64>,
    /// When the speaker last played of an ask under way, or one began.
    played: Option<Instant>,
    /// The number of the last frame.
    n: u64,
}

impl Speaking {
    /// A piece of the ask `of` is being said (`voice/saying`).
    pub fn says(&mut self, of: &str, at_us: u64, now: Instant) -> Option<Say> {
        if self.stopped.iter().any(|stopped| stopped == of) {
            return None;
        }
        if !self.asks.contains_key(of) {
            let began = self.let_go.remove(of).unwrap_or(at_us);
            self.asks.insert(of.to_owned(), began);
            self.played = Some(now);
        }
        self.tick(now)
    }

    /// The speaker played of the ask `of` (`speaker/played`).
    ///
    /// Says something only of an ask a lost message had let go: that it sounds brings it back.
    pub fn played(&mut self, of: &str, now: Instant) -> Option<Say> {
        if let Some(began) = self.let_go.remove(of) {
            self.asks.insert(of.to_owned(), began);
            self.played = Some(now);
            return self.tick(now);
        }
        if self.asks.contains_key(of) {
            self.played = Some(now);
        }
        None
    }

    /// The frame's `data` for `say`: numbered, so that one that comes late is known as old, and an "on" with how long it lasts.
    pub fn framed(&mut self, say: Say) -> Value {
        self.n += 1;
        let mut data = say.data();
        data["n"] = self.n.into();
        if matches!(say, Say::On { .. }) {
            data["for_ms"] = u64::try_from(LASTS.as_millis()).unwrap_or(u64::MAX).into();
        }
        data
    }

    /// The ask `of` is over (`speaker/played`'s `ended`).
    pub fn ended(&mut self, of: &str, now: Instant) -> Option<Say> {
        self.asks.remove(of);
        self.let_go.remove(of);
        self.tick(now)
    }

    /// Something of the voice or the speaker was lost, or one of them started again, so an end may
    /// never come: nothing is taken to be under way until the voice says so.
    pub fn lost(&mut self, now: Instant) -> Option<Say> {
        self.let_go.append(&mut self.asks);
        while self.let_go.len() > MOST_STOPPED {
            let first = self.let_go.iter().min_by_key(|(_, began)| **began);
            let Some(first) = first.map(|(of, _)| of.clone()) else {
                break;
            };
            self.let_go.remove(&first);
        }
        self.tick(now)
    }

    /// Whether the ask `of` is being told as speaking.
    pub fn under_way(&self, of: &str) -> bool {
        self.asks.contains_key(of)
    }

    /// A person said stop: it ends what is told as well.
    ///
    /// It ends what began before they said it, on the gate's clock, and nothing that began after.
    pub fn stop(&mut self, said_us: u64, now: Instant) -> Option<Say> {
        // Those under way last: the oldest kept are the first to be dropped.
        for asks in [&mut self.let_go, &mut self.asks] {
            asks.retain(|of, began| {
                let stopped = *began <= said_us;
                if stopped {
                    self.stopped.push_back(of.clone());
                }
                !stopped
            });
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
            (Some((since, said)), false)
                if now.saturating_duration_since(said) >= AGAIN
                    && (self.played)
                        .is_some_and(|played| now.saturating_duration_since(played) < AGAIN) =>
            {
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

/// Which other lamps are speaking. A lamp is its name **and where and as what it started** (its address and boot): two of one
/// name are two, and what one says of itself ends nothing of the other's. What is told on is by name, as the bus has it.
#[derive(Default)]
pub struct Others {
    /// Each until when its last "on" holds, and whether its name sounded then.
    speaking: BTreeMap<(String, String), (Instant, bool)>,
    /// The number of the last frame taken from each.
    /// Kept no longer than an "on" holds: a frame comes late by the few sends of its own, not by more.
    last: BTreeMap<(String, String), (u64, Instant)>,
}

impl Others {
    /// The `data` of a frame from the lamp named `from`, known as `id`: what is new of that name, if anything.
    pub fn hear(&mut self, from: &str, id: &str, data: &Value, now: Instant) -> Option<Say> {
        if data.get("act").and_then(Value::as_str) != Some(TEXT) {
            return None;
        }
        let on = data.get("on").and_then(Value::as_bool)?;
        let lamp = (from.to_owned(), id.to_owned());
        if let Some(n) = data.get("n").and_then(Value::as_u64) {
            if self.last.get(&lamp).is_some_and(|(last, _)| n <= *last) {
                return None;
            }
            self.last.insert(lamp.clone(), (n, now));
        }
        let before = self.of(from);
        if on {
            let name = data.get("name").and_then(Value::as_bool) == Some(true);
            let lasts = (data.get("for_ms").and_then(Value::as_u64))
                .map_or(LASTS, |ms| Duration::from_millis(ms).min(LASTS));
            self.speaking.insert(lamp, (now + lasts, name));
        } else {
            self.speaking.remove(&lamp)?;
        }
        match (before, self.of(from)) {
            // Each renewal too: whoever listens here ends a speaking that is not said again.
            (before, Some(name)) if on || before != Some(name) => Some(Say::On { name }),
            (Some(_), None) => {
                let ms = data.get("ms").and_then(Value::as_u64).unwrap_or(0);
                Some(Say::Off { ms })
            }
            _ => None,
        }
    }

    /// Whether any lamp of this name speaks, and whether the name sounds in what it says.
    fn of(&self, from: &str) -> Option<bool> {
        let its = self.speaking.iter().filter(|((name, _), _)| name == from);
        its.map(|(_, (_, name))| *name).reduce(|a, b| a || b)
    }

    /// The names no longer speaking for all we know: their last "on" has run out, or they are not `here`.
    pub fn over(&mut self, here: &[String], now: Instant) -> Vec<String> {
        let mut gone = Vec::new();
        self.speaking.retain(|(name, _), (until, _)| {
            let over = now >= *until || !here.contains(name);
            if over {
                gone.push(name.clone());
            }
            !over
        });
        gone.dedup();
        gone.retain(|name| self.of(name).is_none());
        self.last.retain(|(name, _), (_, at)| {
            here.contains(name) && now.saturating_duration_since(*at) < LASTS
        });
        gone
    }
}

#[cfg(test)]
#[path = "speaking_tests.rs"]
mod tests;
