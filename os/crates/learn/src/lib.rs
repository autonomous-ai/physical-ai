//! pai-learn: what happened next (`docs/learn.md`, `docs/brain-v3.md`).
//!
//! Every act ends with one `robot/outcome`. pai-learn watches what the
//! person does in the ten seconds after it, from the lines heard
//! (`hearing/line`, never its words) and the world's events
//! (`world/events`), and says one note for the act on `learn/notes`:
//!
//! - `cut_in`: the act was cut, and a line said to the lamp began while it
//!   ran (or within a second of its end, as a cut is said before the line
//!   that made it);
//! - `left`: the person left within the watch;
//! - `repeated`: the act was dropped or failed, and the person said a line
//!   to the lamp again within the watch;
//! - `went_on`: none of these within the watch.
//!
//! `corrected` and `thanked` need the words, which pai-learn does not read
//! yet: they come with `mind/thread`.
//!
//! Each act is noted once, by the first of these that happens. An act the
//! lamp did of itself with no cause (a body's or a light's reflex) is not
//! watched: nobody asked for it, and nobody answers it.
pub mod learner;
pub mod list;

use pai_msgs::{
    Actor, CallVerdict, HearingLine, LearnNote, NoteWhat, RobotOutcome, Went, WorldEvent,
    WorldEventKind,
};
use std::collections::VecDeque;

/// pai-learn's name as a publisher.
pub const PUBLISHER: &str = "learn";
/// pai-learn's name as a subscriber.
pub const SUBSCRIBER: &str = "learn";
/// Every name pai-learn takes on the bus, for the test that the bus takes
/// each.
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

/// How long after an act ends what the person does is taken as their
/// answer to it.
pub const WATCH_US: u64 = 10_000_000;
/// A line begun this soon after a cut act ended still counts as what cut
/// it: the act's end can be said before the line is.
pub const CUT_GRACE_US: u64 = 1_000_000;
/// The most acts watched at once. Past it the oldest goes unnoted.
pub const WATCHED_MOST: usize = 64;
/// The most lines kept for an outcome that comes after its line.
pub const LINES_KEPT: usize = 16;

/// An act being watched.
#[derive(Clone, Debug)]
struct Watched {
    ask: String,
    outcome: Went,
    /// When it began, by its actor's clock.
    started_us: u64,
    /// When it ended, by its actor's clock.
    ended_us: u64,
    /// When pai-learn took its outcome, by pai-learn's clock: the watch
    /// runs out by this, so a quiet bus still ends it.
    taken_us: u64,
}

/// A line said to the lamp: its id and when it began.
#[derive(Clone, Debug)]
struct Line {
    id: String,
    start_us: u64,
}

/// What pai-learn keeps.
#[derive(Debug, Default)]
pub struct Learn {
    watched: VecDeque<Watched>,
    lines: VecDeque<Line>,
    /// Lines heard and not said to be called yet, and calls whose line was
    /// not read yet: `pai-call` says the one, `pai-voice` the other, and
    /// nothing orders the two (contract 0.114).
    heard: VecDeque<Line>,
    called: VecDeque<String>,
    notes: Vec<LearnNote>,
    /// Acts let go unnoted because too many were watched at once.
    pub let_go: u64,
}

fn ms(us: u64) -> u32 {
    u32::try_from(us / 1_000).unwrap_or(u32::MAX)
}

/// Whether an act is watched: one with a cause, or one of an actor that
/// acts only when asked.
pub fn watched(outcome: &RobotOutcome) -> bool {
    outcome.cause.is_some() || !matches!(outcome.who, Actor::Body | Actor::Light)
}

impl Learn {
    pub fn new() -> Self {
        Self::default()
    }

    fn note(&mut self, ask: String, what: NoteWhat, within_us: u64) {
        self.notes.push(LearnNote {
            after: ask,
            what,
            within_ms: ms(within_us),
        });
    }

    /// An act's outcome, taken at `taken_us` by pai-learn's clock.
    pub fn outcome(&mut self, outcome: &RobotOutcome, taken_us: u64) {
        // An outcome told again while its act is watched is the same act.
        if !watched(outcome) || self.watched.iter().any(|act| act.ask == outcome.ask) {
            return;
        }
        // Nobody saw an act that never began, so nobody's line or leaving answers it: only someone
        // who asked for it can ask again. (`pai-act` tells the ends of the lamp's own ideas too.)
        let asked = |cause: &String| self.lines.iter().any(|line| line.id == *cause);
        if outcome.outcome == Went::Dropped && !outcome.cause.as_ref().is_some_and(asked) {
            return;
        }
        let ended_us = outcome.at_us;
        let started_us = ended_us.saturating_sub(outcome.took_ms.saturating_mul(1_000));
        // A line that came before the outcome did: the cut it made, or the
        // ask said again before the act's end was told.
        let answered = self
            .lines
            .iter()
            .find_map(|line| answer(outcome.outcome, started_us, ended_us, line.start_us));
        if let Some((what, within_us)) = answered {
            self.note(outcome.ask.clone(), what, within_us);
            return;
        }
        if self.watched.len() == WATCHED_MOST {
            self.watched.pop_front();
            self.let_go += 1;
        }
        self.watched.push_back(Watched {
            ask: outcome.ask.clone(),
            outcome: outcome.outcome,
            started_us,
            ended_us,
            taken_us,
        });
    }

    /// A heard line. Only a line said to the lamp counts, once: by
    /// `pai-call`'s word ([`Self::verdict`]), or by the line's own while it
    /// still carries one.
    pub fn line(&mut self, line: &HearingLine) {
        let (id, start_us) = (&line.line, line.start_us);
        if line.called.open || self.called.contains(id) {
            self.said_to_the_lamp(id, start_us);
        } else if !self.heard.iter().any(|kept| kept.id == *id) {
            if self.heard.len() == LINES_KEPT {
                self.heard.pop_front();
            }
            self.heard.push_back(Line {
                id: id.clone(),
                start_us,
            });
        }
    }

    /// `pai-call`'s verdict on a line (`call/verdict`).
    pub fn verdict(&mut self, verdict: &CallVerdict) {
        if !verdict.called.open {
            return;
        }
        let id = &verdict.line;
        if let Some(start_us) = self
            .heard
            .iter()
            .find(|line| line.id == *id)
            .map(|line| line.start_us)
        {
            self.said_to_the_lamp(id, start_us);
        } else if !self.called.contains(id) {
            if self.called.len() == LINES_KEPT {
                self.called.pop_front();
            }
            self.called.push_back(id.clone());
        }
    }

    fn said_to_the_lamp(&mut self, id: &str, start_us: u64) {
        if self.lines.iter().any(|kept| kept.id == id) {
            return;
        }
        if self.lines.len() == LINES_KEPT {
            self.lines.pop_front();
        }
        self.lines.push_back(Line {
            id: id.to_owned(),
            start_us,
        });
        let mut found = Vec::new();
        self.watched.retain(|act| {
            match answer(act.outcome, act.started_us, act.ended_us, start_us) {
                Some((what, within)) => {
                    found.push((act.ask.clone(), what, within));
                    false
                }
                None => true,
            }
        });
        for (ask, what, within) in found {
            self.note(ask, what, within);
        }
    }

    /// Something the world saw. A person leaving answers every act they
    /// left within its watch.
    pub fn event(&mut self, event: &WorldEvent) {
        if event.kind != WorldEventKind::Left {
            return;
        }
        let at_us = event.at_us;
        let mut found = Vec::new();
        self.watched.retain(|act| {
            if at_us >= act.ended_us && at_us - act.ended_us <= WATCH_US {
                found.push((act.ask.clone(), at_us - act.ended_us));
                false
            } else {
                true
            }
        });
        for (ask, within) in found {
            self.note(ask, NoteWhat::Left, within);
        }
    }

    /// The watches that ran out by `now_us` on pai-learn's clock: the
    /// person went on.
    pub fn tick(&mut self, now_us: u64) {
        let mut found = Vec::new();
        self.watched.retain(|act| {
            if now_us.saturating_sub(act.taken_us) >= WATCH_US {
                found.push(act.ask.clone());
                false
            } else {
                true
            }
        });
        for ask in found {
            self.note(ask, NoteWhat::WentOn, WATCH_US);
        }
    }

    /// The notes made since the last take, in the order made.
    pub fn take(&mut self) -> Vec<LearnNote> {
        std::mem::take(&mut self.notes)
    }

    /// Acts still watched.
    pub fn watching(&self) -> usize {
        self.watched.len()
    }
}

/// What a line said to the lamp, begun at `start_us`, says of an act that
/// ran from `started_us` to `ended_us` and went as `went`: a cut act the
/// line began during (or just after) was cut in on; a dropped or failed
/// act the line came after, within the watch, was asked again. With how
/// long after the act's start (a cut) or end (a repeat) the line began.
fn answer(went: Went, started_us: u64, ended_us: u64, start_us: u64) -> Option<(NoteWhat, u64)> {
    match went {
        Went::Cut
            if start_us >= started_us && start_us <= ended_us.saturating_add(CUT_GRACE_US) =>
        {
            Some((NoteWhat::CutIn, start_us - started_us))
        }
        Went::Dropped | Went::Failed if start_us > ended_us && start_us - ended_us <= WATCH_US => {
            Some((NoteWhat::Repeated, start_us - ended_us))
        }
        _ => None,
    }
}

pub mod replay;

#[cfg(test)]
mod tests;
