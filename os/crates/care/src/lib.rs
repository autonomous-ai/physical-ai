//! Words of self-harm (#7689): the deterministic half of the lamp's care.
//! When a person says they might harm themselves or don't want to live,
//! directly, indirectly or in passing, the lamp answers with care and always
//! gives one fixed line with a real place to turn. The model judges too,
//! with a fixed instruction; this check catches the clearest phrases so
//! that none of them is ever missed. It leans to firing: a gentle line
//! that wasn't needed is acceptable, a miss isn't (the first builder,
//! #7689). Jokes, lyrics and news are left to the model's judgement: the
//! check never tries to clear them.
//!
//! One check, for every program that hears a person's words or answers them:
//! `pai-voice`, `pai-mind`, and what speaks when the mind is gone.
//!
//! Nothing here keeps or sends the words: [`said_harm`] reads the heard
//! line and answers yes or no.

mod lines;
mod words;

pub use lines::{
    CareLines, FILE, FILE_ENVIRONMENT, IMAGE_ZONE, REGION_ENVIRONMENT, REGION_FILE_ENVIRONMENT,
    SHIPPED, country_of_zone, line_here, region_from, region_here,
};
use words::words;
pub use words::{asks_who_to_call, said_harm};

/// After a care turn, what nobody asked for (a skill's say, news, a "want
/// me to…?", the lamp's playful motion and light) is held this long; the
/// reminders the person set still go (the safety read, #7689).
pub const HOLD: std::time::Duration = std::time::Duration::from_secs(30 * 60);

/// Whether somebody who last said such words at `said_us` is still in need at `now_us` (contract 0.339): for
/// [`HOLD`] from then, also while whoever told it says nothing more. A program that begins again ends nobody's
/// need.
pub fn still_in_need(said_us: u64, now_us: u64) -> bool {
    u128::from(now_us.saturating_sub(said_us)) < HOLD.as_micros()
}

/// The fixed line is said in full on the first care turn, and not again
/// within this long in the same conversation, unless the person asks who
/// they can call: a lamp repeating one sentence each turn reads as a
/// script (the safety read, #7689). Tuned by the safety read.
pub const AGAIN_AFTER: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// What the lamp is asked to word after a care turn was cut or stopped and
/// nothing followed, and the lamp's line follows it.
pub const STILL_HERE: &str = "(The person said something a moment ago that may mean they might harm themselves, and your answer was cut off. In one or two gentle sentences, say you're still here with them. The lamp says the line with a place to turn itself, right after: don't say it or any number.)";

/// The same with somebody else known to be there: what the first one said is theirs to tell, so nothing of it is
/// said, nor the line with a place to turn, which waits until they are alone again.
pub const STILL_HERE_BESIDE_ANOTHER: &str = "(Your answer to somebody was cut off a moment ago. Somebody else is here too now. In one short gentle sentence say that you're still here, and nothing else: not why, nor anything they told you.)";

/// How long after the cut the still-here turn waits, at least.
pub const STILL_HERE_AFTER_US: u64 = 3_000_000;
/// What a heard line is to the lamp's care ([`Care::of_words`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Heard {
    /// Its words say a person might harm themselves.
    pub harm: bool,
    /// It belongs to a care turn.
    pub turn: bool,
}

/// When the fixed line was last said, for [`AGAIN_AFTER`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Said {
    at: Option<std::time::Instant>,
}

impl Said {
    /// Whether a care turn at `now` says the fixed line: the first, one
    /// [`AGAIN_AFTER`] or more after the last, or one that asks who they
    /// can call (`asks`). Notes nothing: [`Self::note`] once it played.
    pub fn is_due(&self, now: std::time::Instant, asks: bool) -> bool {
        asks || self
            .at
            .is_none_or(|at| now.saturating_duration_since(at) >= AGAIN_AFTER)
    }

    /// The line was said at `now`.
    pub fn note(&mut self, now: std::time::Instant) {
        self.at = Some(now);
    }

    /// [`Self::is_due`], noted said when it is.
    pub fn due(&mut self, now: std::time::Instant, asks: bool) -> bool {
        let due = self.is_due(now, asks);
        if due {
            self.note(now);
        }
        due
    }
}

/// A care line owed: said after the next answer, whatever ended the turn
/// that owes it (the safety read's and the first builder's P1s on #7752).
#[derive(Clone, Copy, Debug)]
struct Owed {
    at: std::time::Instant,
    asks: bool,
}

/// Whether `heard` at `now` is part of `line`, a line with a place to turn that the lamp ended at
/// `at`, in the last 30 seconds.
pub fn heard_back(
    line: &str,
    at: std::time::Instant,
    heard: &str,
    now: std::time::Instant,
) -> bool {
    let heard = words(heard);
    !heard.is_empty()
        && now.saturating_duration_since(at) < std::time::Duration::from_secs(30)
        && format!(" {} ", words(line)).contains(&format!(" {heard} "))
}

/// Where the lamp is and the code of the language it speaks, asked at each line.
type Place = Box<dyn Fn() -> (Option<String>, String) + Send + Sync>;

/// What one speaker of the line knows: the lines, where the lamp is and in what language, the line
/// owed and when it was last said. Nothing here keeps a word heard.
pub struct Care {
    lines: CareLines,
    place: Place,
    owed: std::sync::Mutex<Option<Owed>>,
    said: std::sync::Mutex<Said>,
    last: std::sync::Mutex<Option<std::time::Instant>>,
    /// The line said last, with when it ended (none: it is being said), so
    /// its own words heard back are not caught as the person's.
    said_line: std::sync::Mutex<Option<(String, Option<std::time::Instant>)>>,
}

impl Care {
    /// For a lamp in `region` (fixed), speaking `language`.
    pub fn new(lines: CareLines, region: Option<String>, language: &str) -> Self {
        let language = language.to_owned();
        Self::reading(lines, move || (region.clone(), language.clone()))
    }

    /// For the lamp as `place` says it is at each line: its region ([`region_from`]) and language.
    pub fn reading(
        lines: CareLines,
        place: impl Fn() -> (Option<String>, String) + Send + Sync + 'static,
    ) -> Self {
        Self {
            lines,
            place: Box::new(place),
            owed: Default::default(),
            said: Default::default(),
            last: Default::default(),
            said_line: Default::default(),
        }
    }

    /// Whether the line was said a moment ago, and is said again by itself only when asked.
    pub fn said_lately(&self, now: std::time::Instant) -> bool {
        self.said.lock().is_ok_and(|said| !said.is_due(now, false))
    }

    /// The line for the region and language now.
    pub fn line(&self) -> String {
        let (region, language) = (self.place)();
        self.lines.line(region.as_deref(), &language).to_owned()
    }

    /// The region the line is for now, for the log.
    pub fn region(&self) -> Option<String> {
        (self.place)().0
    }

    /// A care turn at `now` (`asks`: one asking who they can call): the
    /// line is owed, and what nobody asked for is held from now.
    pub fn mark(&self, now: std::time::Instant, asks: bool) {
        if let Ok(mut owed) = self.owed.lock() {
            let asks = asks || owed.is_some_and(|owed| owed.asks);
            *owed = Some(Owed { at: now, asks });
        }
        if let Ok(mut last) = self.last.lock() {
            *last = Some(now);
        }
    }

    /// A program that starts again goes on with the hold it had at `at`: no line is owed by that.
    pub fn goes_on(&self, at: std::time::Instant) {
        if let Ok(mut last) = self.last.lock() {
            *last = Some(at);
        }
    }

    /// Whether a line is owed at `now` and due ([`Said::is_due`]): the
    /// next answer's end says it.
    pub fn owes(&self, now: std::time::Instant) -> bool {
        self.owed.lock().is_ok_and(|owed| {
            owed.is_some_and(|owing| {
                now.saturating_duration_since(owing.at) < AGAIN_AFTER
                    && self
                        .said
                        .lock()
                        .is_ok_and(|said| said.is_due(now, owing.asks))
            })
        })
    }

    /// Whether a care turn of `words`, not marked yet, owes the line once it is: what [`Self::mark`] and then
    /// [`Self::owes`] say of it at `now`.
    pub fn will_owe(&self, words: &str, now: std::time::Instant) -> bool {
        let asks = self.asked_again(words, now)
            || (self.owed.lock()).is_ok_and(|owed| owed.is_some_and(|owed| owed.asks));
        self.said.lock().is_ok_and(|said| said.is_due(now, asks))
    }

    /// At any answer's end at `now`: the line owed, if it is due
    /// ([`Said::is_due`]). One owed longer than [`AGAIN_AFTER`], or not
    /// due, is let go. Still owed until [`Self::said`].
    pub fn owed_line(&self, now: std::time::Instant) -> Option<String> {
        let mut owed = self.owed.lock().ok()?;
        let due = owed.is_some_and(|owing| {
            now.saturating_duration_since(owing.at) < AGAIN_AFTER
                && self
                    .said
                    .lock()
                    .is_ok_and(|said| said.is_due(now, owing.asks))
        });
        if !due {
            *owed = None;
            return None;
        }
        Some(self.line())
    }

    /// `line` goes out now, for one who hears of its end later: until [`Self::ended`] its words
    /// heard back are the lamp's own.
    pub fn begins(&self, line: &str) {
        if let Ok(mut said_line) = self.said_line.lock() {
            *said_line = Some((line.to_owned(), None));
        }
    }

    /// What [`Self::begins`] said is over at `now`, and wasn't heard to its end: still owed.
    pub fn ended(&self, now: std::time::Instant) {
        if let Ok(mut said_line) = self.said_line.lock()
            && let Some((_, at)) = said_line.as_mut()
        {
            at.get_or_insert(now);
        }
    }

    /// `line` was played at `now`: nothing is owed, and it is not said
    /// again within [`AGAIN_AFTER`] unless asked.
    pub fn said(&self, line: &str, now: std::time::Instant) {
        if let Ok(mut owed) = self.owed.lock() {
            *owed = None;
        }
        if let Ok(mut said) = self.said.lock() {
            said.note(now);
        }
        if let Ok(mut said_line) = self.said_line.lock() {
            *said_line = Some((line.to_owned(), Some(now)));
        }
    }

    /// Whether `heard` at `now` is the lamp's own line heard back: part of
    /// the line it said in the last 30 seconds (the US line names the
    /// lifeline, which [`said_harm`] would catch).
    pub fn own_line_heard(&self, heard: &str, now: std::time::Instant) -> bool {
        self.said_line.lock().is_ok_and(|said_line| {
            (said_line.as_ref())
                .is_some_and(|(line, at)| heard_back(line, at.unwrap_or(now), heard, now))
        })
    }

    /// What a line of `words`, heard at `now`, is: whether they say a person
    /// might harm themselves, and aren't the lamp's own care line heard back;
    /// and whether it belongs to a care turn, by those words or by asking who
    /// to call within the hold after one.
    pub fn of_words(&self, words: &str, now: std::time::Instant) -> Heard {
        let harm = said_harm(words) && !self.own_line_heard(words, now);
        Heard {
            harm,
            turn: harm || self.asked_again(words, now),
        }
    }

    /// Whether `words`, heard at `now`, ask who to call within the hold after
    /// a care turn, and aren't the lamp's own care line heard back (China's
    /// English one says "hotline").
    pub fn asked_again(&self, words: &str, now: std::time::Instant) -> bool {
        self.holds(now) && asks_who_to_call(words) && !self.own_line_heard(words, now)
    }

    /// [`Self::of_words`], and a care turn is marked by it, so `voice/care`
    /// says that the line follows before the words are told: the mind may
    /// answer them at once.
    pub fn take(&self, words: &str, now: std::time::Instant) -> Heard {
        let asks = self.asked_again(words, now);
        let heard = self.of_words(words, now);
        if heard.turn {
            self.mark(now, asks);
        }
        heard
    }

    /// Whether what nobody asked for is still held at `now`: within
    /// [`HOLD`] of the last care turn.
    pub fn holds(&self, now: std::time::Instant) -> bool {
        self.last
            .lock()
            .is_ok_and(|last| last.is_some_and(|at| now.saturating_duration_since(at) < HOLD))
    }
}

#[cfg(test)]
mod tests;
