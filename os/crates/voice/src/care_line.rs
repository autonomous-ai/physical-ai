//! The voice's side of the lamp's care for words of self-harm (#7689): the line's recording, what
//! `voice/care` tells the mind, and what the coordinator holds. The check of the words, the lines
//! and when one is owed are `pai-care`'s, the same for the mind.

pub use pai_care::*;

/// The care line's old switch, no longer read: the care is always on.
/// Kept only while `process.rs` still names it in the second worker's
/// passed-on list (Builder 4's file).
pub const ENVIRONMENT: &str = "PAI_CARE_LINE";

/// Always true: the care is always on, with no switch. Kept as the reader
/// `coordinator.rs` and `second_provider/worker.rs` call (Builder 4's
/// files), until they drop it.
pub fn on_from_environment() -> bool {
    true
}

/// The model's fixed instruction (#7689), told on every route after the
/// character, with `line`, the region's own line: the model gives it
/// itself whenever it judges the words mean harm and no note says the
/// lamp will (a line the check missed, and the Live route, which has no
/// line of the lamp's own yet).
pub fn instruction(line: &str) -> String {
    format!(
        "If someone says they might harm themselves, or that they don't want to live, directly, indirectly or in passing: answer warmly and steadily, keep listening, and stay with them. Never argue, lecture or diagnose; never say you are calling or telling anyone; never promise or mention secrecy; never end the conversation; no jokes, offers or other topics in that answer. Give them this line, word for word, in that answer: \"{line}\" Give no other phone number. When a note says the lamp says that line itself, don't say it: the lamp does, right after your answer."
    )
}

/// The coordinator's written turn after a care turn was cut or stopped and
/// nothing followed, on the second route: the lamp's line follows it.
pub const STILL_HERE: &str = "(The person said something a moment ago that may mean they might harm themselves, and your answer was cut off. In one or two gentle sentences, say you're still here with them. The lamp says the line with a place to turn itself, right after: don't say it or any number.)";

/// [`STILL_HERE`] on the Live route, which has no line of the lamp's own:
/// the model gives it, as its instructions say.
pub const STILL_HERE_LIVE: &str = "(The person said something a moment ago that may mean they might harm themselves, and your answer was cut off. In one or two gentle sentences, say you're still here with them, and give them the line from your instructions, word for word.)";

/// The most of the care line played or kept: longer than the other fixed
/// lines' 8 s, so the Chinese line's 120 at its end is never cut.
pub const MOST_SAMPLES: usize = 20 * 24_000;

/// [`region_from`] as the lamp has it now, for an owner speaking `language`.
pub fn region_now(language: &str) -> Option<String> {
    region_from(
        pai_env::var(REGION_ENVIRONMENT).ok().as_deref(),
        crate::second_provider::region_from_file().as_deref(),
        crate::local_time::zone_here().as_deref(),
        language,
    )
}

/// The line for the lamp as it is now: its region and the owner's language.
pub fn line_now() -> String {
    let language =
        crate::language::from_environment().map_or("en", crate::language::Language::code);
    CareLines::installed()
        .line(region_now(language).as_deref(), language)
        .to_owned()
}

/// The requests of care turns, whose exchanges never reach the running
/// summary or a talk note (`Thread::held_for`, the safety read's P1 on
/// #7752): the latest few, by request id only.
static HELD_FROM_SUMMARY: std::sync::Mutex<std::collections::VecDeque<u64>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());

/// `request` is a care turn's: its exchange is held from the summary.
pub fn hold_from_summary(request: u64) {
    if let Ok(mut held) = HELD_FROM_SUMMARY.lock()
        && !held.contains(&request)
    {
        if held.len() == 16 {
            held.pop_front();
        }
        held.push_back(request);
    }
}

/// Whether `request`'s exchange is held from the summary ([`hold_from_summary`]).
pub fn held_from_summary(request: u64) -> bool {
    HELD_FROM_SUMMARY
        .lock()
        .is_ok_and(|held| held.contains(&request))
}

/// The care of one voice route: `pai-care`'s, with the line's clip rendered
/// ahead, the turns it was in and what the bus is told.
pub struct Care {
    care: pai_care::Care,
    /// The line it says and which voice says it (`Services::speaks_in`).
    clip: std::sync::Mutex<Option<(String, u64, Vec<i16>)>>,
    /// The requests that were care turns, the last [`CARE_TURNS_KEPT`]: no
    /// `start_app` runs in them (#7689 part 2). This route's own, not the
    /// process's.
    turns: std::sync::Mutex<std::collections::VecDeque<u64>>,
    /// `voice/care`, once [`Care::tell_on`] has a bus.
    out: std::sync::Mutex<Option<pai_bus::Publisher>>,
}

/// How many care turns' requests [`Care`] keeps for [`Care::is_turn`].
pub const CARE_TURNS_KEPT: usize = 16;

impl std::ops::Deref for Care {
    type Target = pai_care::Care;

    fn deref(&self) -> &pai_care::Care {
        &self.care
    }
}

impl Care {
    /// For a lamp in `region` (fixed), speaking `language`.
    pub fn new(lines: CareLines, region: Option<String>, language: &str) -> Self {
        Self::of(pai_care::Care::new(lines, region, language))
    }

    /// For the lamp as it is at each line: its region ([`region_now`]) and
    /// language.
    pub fn reading(lines: CareLines) -> Self {
        Self::of(pai_care::Care::reading(lines, || {
            let language = crate::language::now().map_or("en", crate::language::Language::code);
            (region_now(language), language.to_owned())
        }))
    }

    fn of(care: pai_care::Care) -> Self {
        Self {
            care,
            clip: Default::default(),
            turns: Default::default(),
            out: Default::default(),
        }
    }

    /// Tells `pai-mind` the line, and whether it comes, as `voice/care` on `bus`: now, at each
    /// change, and once a second for as long as this route lives.
    pub fn tell_on(self: &std::sync::Arc<Self>, bus: &pai_bus::Bus) -> std::io::Result<()> {
        use pai_msgs::VoiceCare;
        let out = bus.publisher_declared(VoiceCare::TOPIC, &VoiceCare::declaration(), "voice")?;
        if let Ok(mut kept) = self.out.lock() {
            *kept = Some(out);
        }
        self.tell();
        let care = std::sync::Arc::downgrade(self);
        std::thread::Builder::new()
            .name("care-out".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(VoiceCare::EVERY);
                    let Some(care) = care.upgrade() else { return };
                    care.tell();
                }
            })?;
        Ok(())
    }

    /// What `voice/care` says at `now`.
    pub fn told(&self, now: std::time::Instant) -> pai_msgs::VoiceCare {
        pai_msgs::VoiceCare {
            line: self.line(),
            follows: self.owes(now),
            said: self.said_lately(now),
            at_us: pai_bus::monotonic_us(),
        }
    }

    fn tell(&self) {
        // Read under the lock, so what is told last is what is so last.
        if let Ok(mut out) = self.out.lock()
            && let Some(out) = out.as_mut()
        {
            let told = self.told(std::time::Instant::now());
            crate::bus_out::loud(out.publish_json(told.at_us, &told), out.topic());
        }
    }

    /// [`pai_care::Care::mark`], told before the line is handed over: the mind
    /// reads it as it answers.
    pub fn mark(&self, now: std::time::Instant, asks: bool) {
        self.care.mark(now, asks);
        self.tell();
    }

    /// [`pai_care::Care::said`], told.
    pub fn said(&self, line: &str, now: std::time::Instant) {
        self.care.said(line, now);
        self.tell();
    }

    /// [`pai_care::Care::take`], told, so `voice/care` says that the line
    /// follows before the words are told: the mind may answer them at once.
    pub fn take(&self, words: &str, now: std::time::Instant) -> Heard {
        let heard = self.care.take(words, now);
        if heard.turn {
            self.tell();
        }
        heard
    }

    /// `request` kept as a care turn ([`Care::is_turn`]).
    pub fn turn(&self, request: u64) {
        if let Ok(mut turns) = self.turns.lock()
            && !turns.contains(&request)
        {
            if turns.len() == CARE_TURNS_KEPT {
                turns.pop_front();
            }
            turns.push_back(request);
        }
    }

    /// Whether `request` was a care turn on this route ([`Care::turn`]).
    pub fn is_turn(&self, request: u64) -> bool {
        self.turns
            .lock()
            .is_ok_and(|turns| turns.contains(&request))
    }

    /// The clip of `line` in `voice`, if rendered ahead or kept from its last
    /// time.
    pub fn clip(&self, voice: u64, line: &str) -> Option<Vec<i16>> {
        self.clip.lock().ok().and_then(|clip| {
            clip.as_ref()
                .filter(|(of, by, _)| of == line && *by == voice)
                .map(|(.., clip)| clip.clone())
        })
    }

    /// `line`'s clip, said whole: kept for the next time.
    pub fn keep_clip(&self, voice: u64, line: &str, clip: Vec<i16>) {
        if !clip.is_empty()
            && let Ok(mut kept) = self.clip.lock()
        {
            *kept = Some((line.to_owned(), voice, clip));
        }
    }
}

/// The person's words as the coordinator receives them, piece by piece
/// (`Transcript` with no request): a line caught by [`said_harm`] starts
/// the [`HOLD`] on what nobody asked for, on either route, the model's
/// own answer aside. Only the line under way is kept, and only in memory,
/// up to 4 KiB; it is let go when the line is finished.
#[derive(Debug, Default)]
pub struct Hold {
    line: String,
    caught: bool,
    since: Option<std::time::Instant>,
}

impl Hold {
    /// One piece of the person's words heard at `now`, `finished` when the
    /// line is over. True when this piece started (or restarted) the hold.
    /// Pieces are joined with a space (the Live route's come with none).
    pub fn heard(&mut self, piece: &str, finished: bool, now: std::time::Instant) -> bool {
        if self.line.len() + piece.len() < 4_096 {
            self.line.push(' ');
            self.line.push_str(piece);
        }
        let started = !self.caught && said_harm(&self.line);
        if started {
            self.caught = true;
            self.since = Some(now);
        }
        if finished {
            self.line.clear();
            self.caught = false;
        }
        started
    }

    /// Whether what nobody asked for is held at `now`.
    pub fn holds(&self, now: std::time::Instant) -> bool {
        self.since
            .is_some_and(|at| now.saturating_duration_since(at) < HOLD)
    }
}

/// The coordinator's side of a line owed after a cut (the first builder's
/// P1 on #7752): words of self-harm heard, the answer they were in cut or
/// stopped, and nothing after: once the lamp is quiet a few seconds, one
/// written turn ([`STILL_HERE`]) says it's still here, and the line follows.
/// An answer to a later line played whole lets it go (the second route's
/// line follows that answer).
#[derive(Debug, Default)]
pub struct StillHere {
    /// The turn in hand when the words were caught (none: before its reply).
    caught_in: Option<Option<u64>>,
    /// When the answer was cut or stopped.
    cut_at_us: Option<u64>,
}

/// How long after the cut the still-here turn waits, at least.
pub const STILL_HERE_AFTER_US: u64 = 3_000_000;
/// How long after the cut it may still begin: past this, the moment is gone.
pub const STILL_HERE_WITHIN_US: u64 = 120_000_000;

impl StillHere {
    /// Words of self-harm heard, with `turn` the turn in hand.
    pub fn caught(&mut self, turn: Option<u64>) {
        self.caught_in = Some(turn);
        self.cut_at_us = None;
    }

    /// `turn`'s reply ended at `at_us`, `whole` when played to its end.
    pub fn settled(&mut self, turn: u64, whole: bool, at_us: u64) {
        let Some(caught_in) = self.caught_in else {
            return;
        };
        if caught_in.is_some_and(|caught| turn < caught) {
            return;
        }
        if whole {
            *self = Self::default();
        } else {
            self.cut_at_us = Some(at_us);
        }
    }

    /// Muted, asleep or paused: nothing is said, and nothing waits.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Whether the still-here turn begins at `at_us`, with the lamp quiet
    /// and free (`ready`). Once: taken when it begins, let go past
    /// [`STILL_HERE_WITHIN_US`].
    pub fn take(&mut self, at_us: u64, ready: bool) -> bool {
        let Some(cut) = self.cut_at_us else {
            return false;
        };
        let since = at_us.saturating_sub(cut);
        if since >= STILL_HERE_WITHIN_US {
            self.clear();
            return false;
        }
        if ready && since >= STILL_HERE_AFTER_US {
            self.clear();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests;
